use std::collections::BTreeMap as BM;
use std::fmt::Write as W;
use std::sync::OnceLock as Once;

use crate::error::{Error as E, Res};
use crate::json::{self as js, Json};
use crate::progression_places::page::{pool, Pool};
use crate::progression_places::{box_of, progression, reserved, BOXES, NOT_SHUFFLED};
use crate::settings::scores::score_of;
use crate::settings::{schema, Setting, Settings, Value as Va};
use crate::slice::data::Data;
use crate::slice::generate::is_song;
use crate::slice::plando::Entry;
use crate::slice::support::{Plan, Songs};
use crate::start_items::table::Strip;

const TABLE: &str = include_str!("../../../data/time_estimate.json");
const LEAST_MINUTES: i32 = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Driver {
    pub label: String,
    pub minutes: i32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoxCount {
    pub id: &'static str,
    pub label: &'static str,
    pub eligible: usize,
    pub total: usize,
    pub minutes: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeEstimate {
    pub low_hours: u32,
    pub high_hours: u32,
    pub mid_minutes: i32,
    pub key_items: usize,
    pub eligible_checks: usize,
    pub total_shuffled_checks: usize,
    pub hit_rate_pct: f64,
    pub drivers: Vec<Driver>,
    pub boxes: Vec<BoxCount>,
    pub search_fraction: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaythroughStats {
    pub required_checks: usize,
    pub sphere_count: usize,
    pub playthrough_key_items: usize,
    pub adjusted_low_hours: u32,
    pub adjusted_high_hours: u32,
    pub adjusted_minutes: i32,
    pub by_box: Vec<(&'static str, &'static str, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpoilerEstimate {
    pub settings: TimeEstimate,
    pub playthrough: PlaythroughStats,
}

fn table() -> Res<&'static Json> {
    static T: Once<Option<Json>> = Once::new();
    T.get_or_init(|| js::parse(TABLE).ok()).as_ref().ok_or(E::Format("data/time_estimate.json is not valid json"))
}

fn part<'a>(t: &'a Json, k: &str) -> Res<&'a Json> {
    t.get(k).ok_or_else(|| E::Msg(format!("data/time_estimate.json has no {k}")))
}

fn num(t: &Json, k: &str) -> Res<f64> {
    part(t, k)?.as_f64().ok_or_else(|| E::Msg(format!("data/time_estimate.json: {k} is not a number")))
}

fn hours(minutes: i32) -> Res<(u32, u32)> {
    let r: &Json = part(table()?, "range")?;
    let at = |pct: f64| (f64::from(minutes) * pct / 6000.0).round().max(0.0) as u32;
    let low: u32 = at(num(r, "low")?);
    Ok((low, at(num(r, "high")?).max(low + 1)))
}

fn pill_text(low: u32, high: u32) -> String {
    format!("⏰{low}-{high}h")
}

fn clock(minutes: i32) -> String {
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

fn share(part: usize, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 }
}

fn chosen(s: &Setting, v: &Va) -> String {
    match v {
        Va::Bool(b) => if *b { "On" } else { "Off" }.to_string(),
        Va::Int(n) => n.to_string(),
        Va::Set(xs) => format!("{} chosen", xs.len()),
        Va::Str(x) => s.choices.iter().find(|c| c.id == *x).map_or_else(|| x.clone(), |c| c.label.clone()),
    }
}

fn still_shuffled(d: &Data, p: &Plan, counts: &BM<&str, usize>) -> usize {
    p.kit
        .take
        .iter()
        .filter(|t| t.strip == Strip::Keep || (p.songs == Songs::Own && d.item(t.logic).and_then(|i| i.actor.as_deref()).is_some_and(is_song)))
        .map(|t| counts.get(t.logic).map_or(0, |n| (*n).min(t.count as usize)))
        .sum()
}

pub fn estimate(d: &Data, s: &Settings, plando: &[Entry]) -> Res<TimeEstimate> {
    let t: &Json = table()?;
    let forced: Vec<String> = plando.iter().map(|e| e.location.clone()).collect();
    let Pool { p, owned, w, pk, base } = pool(d, s, None, &forced)?;
    let d: &Data = owned.as_ref().unwrap_or(d);
    let mut keys: BM<&str, usize> = BM::new();
    let mut seen: BM<&'static str, (usize, usize)> = BM::new();
    for l in &pk.free {
        let name: &str = &w.locs[*l].name;
        if let Some(i) = base.get(*l)
            && progression(d, &p.places, &w.items.names[i])
        {
            *keys.entry(&w.items.names[i]).or_insert(0) += 1;
        }
        let n: &mut (usize, usize) = seen.entry(box_of(d, name)?).or_insert((0, 0));
        n.0 += usize::from(reserved(d, &p, name) || !(p.places.is_off(d, name) || p.excluded.iter().any(|e| e == name)));
        n.1 += 1;
    }
    let key_items: usize = keys.values().sum::<usize>() - still_shuffled(d, &p, &keys);
    let eligible_checks: usize = seen.values().map(|n| n.0).sum();
    let hit_rate_pct: f64 = share(key_items, eligible_checks);

    let sr: &Json = part(t, "search")?;
    let (least, most): (f64, f64) = (num(sr, "least")?, num(sr, "most")?);
    let dense: f64 = most - (most - least) * hit_rate_pct.min(100.0) / 100.0;
    let costs: &Json = part(t, "places")?;
    let mut drivers: Vec<Driver> = Vec::new();
    let mut boxes: Vec<BoxCount> = Vec::with_capacity(BOXES.len());
    let mut looking: f64 = 0.0;
    for (id, label, _) in BOXES {
        let (eligible, total): (usize, usize) = seen.get(id).copied().unwrap_or((0, 0));
        let cost: f64 = eligible as f64 * num(costs, id)?;
        looking += cost;
        let minutes: i32 = (cost * dense / 100.0).round() as i32;
        if minutes != 0 {
            drivers.push(Driver { label: label.to_string(), minutes, detail: format!("{eligible} of {total} places can hold Key Items") });
        }
        boxes.push(BoxCount { id, label, eligible, total, minutes });
    }

    let mut rows: Vec<(&Setting, &Va, i64, f64)> = Vec::new();
    let mut search: i64 = 0;
    for (id, row) in part(t, "settings")?.as_obj().unwrap_or_default() {
        let (Some(x), Some(v)) = (schema().get(id), s.get(id)) else {
            return Err(E::Msg(format!("data/time_estimate.json: no setting named {id}")));
        };
        if !s.is_enabled(id) {
            continue;
        }
        let found: i64 = score_of(x, row, v, "search");
        search += found;
        rows.push((x, v, score_of(x, row, v, "percent"), score_of(x, row, v, "minutes") as f64 + looking * found as f64 / 100.0));
    }
    let base_minutes: f64 = num(t, "base_minutes")?;
    let flat: f64 = base_minutes + looking * dense / 100.0 + rows.iter().map(|r| r.3).sum::<f64>();
    for (x, v, percent, minutes) in rows {
        let minutes: i32 = (minutes + flat.max(0.0) * percent as f64 / 100.0).round() as i32;
        if minutes != 0 {
            drivers.push(Driver { label: x.label.clone(), minutes, detail: chosen(x, v) });
        }
    }
    drivers.sort_by_key(|x| std::cmp::Reverse(x.minutes.abs()));
    let mid_minutes: i32 = (base_minutes as i32 + drivers.iter().map(|x| x.minutes).sum::<i32>()).max(LEAST_MINUTES);
    let (low_hours, high_hours): (u32, u32) = hours(mid_minutes)?;
    Ok(TimeEstimate {
        low_hours,
        high_hours,
        mid_minutes,
        key_items,
        eligible_checks,
        total_shuffled_checks: pk.free.len(),
        hit_rate_pct,
        drivers,
        boxes,
        search_fraction: (dense + search as f64) / 100.0,
    })
}

impl TimeEstimate {
    fn pill(&self) -> String {
        pill_text(self.low_hours, self.high_hours)
    }

    fn ratio(&self) -> String {
        format!("{} Key Items in {} places ({:.0}%), {} places shuffled", self.key_items, self.eligible_checks, self.hit_rate_pct, self.total_shuffled_checks)
    }

    pub(crate) fn cli_line(&self) -> String {
        format!("Time estimate: {}, {}.", self.pill(), self.ratio())
    }

    pub fn to_json(&self) -> Json {
        let drivers: Vec<Json> = self
            .drivers
            .iter()
            .map(|x| Json::obj().with("label", Json::Str(x.label.clone())).with("minutes", Json::Int(x.minutes.into())).with("detail", Json::Str(x.detail.clone())))
            .collect();
        let boxes: Vec<Json> = self
            .boxes
            .iter()
            .map(|b| {
                Json::obj()
                    .with("id", b.id.into())
                    .with("label", b.label.into())
                    .with("eligible", Json::Int(b.eligible as i64))
                    .with("total", Json::Int(b.total as i64))
                    .with("minutes", Json::Int(b.minutes.into()))
            })
            .collect();
        Json::obj()
            .with("pill", Json::Str(self.pill()))
            .with("low_hours", Json::Int(self.low_hours.into()))
            .with("high_hours", Json::Int(self.high_hours.into()))
            .with("mid_minutes", Json::Int(self.mid_minutes.into()))
            .with("key_items", Json::Int(self.key_items as i64))
            .with("eligible_checks", Json::Int(self.eligible_checks as i64))
            .with("total_shuffled_checks", Json::Int(self.total_shuffled_checks as i64))
            .with("hit_rate_pct", Json::Num(self.hit_rate_pct))
            .with("search_fraction", Json::Num(self.search_fraction))
            .with("drivers", Json::Arr(drivers))
            .with("boxes", Json::Arr(boxes))
    }
}

pub(crate) fn playthrough_stats(d: &Data, est: &TimeEstimate, spheres: &[Vec<(String, String)>]) -> Res<PlaythroughStats> {
    let t: &Json = part(table()?, "playthrough")?;
    let required_checks: usize = spheres.iter().map(Vec::len).sum();
    let playthrough_key_items: usize = spheres.iter().flatten().filter(|x| d.item(&x.1).is_some_and(|i| i.adv)).count();
    let mut seen: BM<&'static str, usize> = BM::new();
    for (l, _) in spheres.iter().flatten() {
        *seen.entry(box_of(d, l).unwrap_or(NOT_SHUFFLED)).or_insert(0) += 1;
    }
    let by_box: Vec<(&'static str, &'static str, usize)> = BOXES
        .iter()
        .map(|b| (b.0, b.1))
        .chain([(NOT_SHUFFLED, NOT_SHUFFLED)])
        .filter_map(|(id, label)| seen.get(id).map(|n| (id, label, *n)))
        .collect();
    let by_checks: f64 = (required_checks as f64 / num(t, "usual_checks")? - 1.0) * num(t, "check_percent")?;
    let by_spheres: f64 = (spheres.len() as f64 / num(t, "usual_spheres")? - 1.0) * num(t, "sphere_percent")?;
    let pct: f64 = (100.0 + by_checks + by_spheres).max(num(t, "least")?).min(num(t, "most")?);
    let adjusted_minutes: i32 = (f64::from(est.mid_minutes) * pct / 100.0).round() as i32;
    let (adjusted_low_hours, adjusted_high_hours): (u32, u32) = hours(adjusted_minutes)?;
    Ok(PlaythroughStats { required_checks, sphere_count: spheres.len(), playthrough_key_items, adjusted_low_hours, adjusted_high_hours, adjusted_minutes, by_box })
}

impl SpoilerEstimate {
    pub(crate) fn spoiler_text(&self) -> String {
        let (e, g): (&TimeEstimate, &PlaythroughStats) = (&self.settings, &self.playthrough);
        let mut out: String = String::new();
        let _ = writeln!(out, "Time estimate");
        let _ = writeln!(out, "  From the settings: {} (middle {})", e.pill(), clock(e.mid_minutes));
        let _ = writeln!(out, "  {}", e.ratio());
        let _ = writeln!(out, "  Share of the places to search: {:.0}%", e.search_fraction * 100.0);
        let _ = writeln!(out, "  Base game: {:+} min", e.mid_minutes - e.drivers.iter().map(|x| x.minutes).sum::<i32>());
        for x in &e.drivers {
            let _ = writeln!(out, "  {}: {:+} min ({})", x.label, x.minutes, x.detail);
        }
        let _ = writeln!(out, "  This seed: {} (middle {})", pill_text(g.adjusted_low_hours, g.adjusted_high_hours), clock(g.adjusted_minutes));
        let _ = writeln!(out, "  {} required locations in {} spheres, {} of them with Key Items", g.required_checks, g.sphere_count, g.playthrough_key_items);
        for (_, label, n) in &g.by_box {
            let _ = writeln!(out, "  Required in {label}: {n}");
        }
        out
    }

    pub fn to_json(&self) -> Json {
        let g: &PlaythroughStats = &self.playthrough;
        let by_box: Vec<Json> = g.by_box.iter().map(|(id, label, n)| Json::obj().with("id", (*id).into()).with("label", (*label).into()).with("count", Json::Int(*n as i64))).collect();
        let played: Json = Json::obj()
            .with("required_checks", Json::Int(g.required_checks as i64))
            .with("sphere_count", Json::Int(g.sphere_count as i64))
            .with("playthrough_key_items", Json::Int(g.playthrough_key_items as i64))
            .with("adjusted_low_hours", Json::Int(g.adjusted_low_hours.into()))
            .with("adjusted_high_hours", Json::Int(g.adjusted_high_hours.into()))
            .with("adjusted_minutes", Json::Int(g.adjusted_minutes.into()))
            .with("by_box", Json::Arr(by_box));
        Json::obj().with("settings", self.settings.to_json()).with("playthrough", played)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::presets::{builtin, Preset};
    use crate::settings::Kind as K;
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    fn with(pairs: &[(&str, Va)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in pairs {
            s.set(k, v.clone()).unwrap();
        }
        s.finish().unwrap()
    }

    fn of(d: &Data, pairs: &[(&str, Va)]) -> TimeEstimate {
        estimate(d, &with(pairs), &[]).unwrap()
    }

    fn texts(d: &Data, e: &TimeEstimate) -> String {
        let playthrough: PlaythroughStats = playthrough_stats(d, e, &[]).unwrap();
        let both: SpoilerEstimate = SpoilerEstimate { settings: e.clone(), playthrough };
        format!("{}\n{}\n{}", e.cli_line(), both.spoiler_text(), both.to_json().pretty())
    }

    #[test]
    fn feat_time_estimate_pill_has_whole_hours_floor_and_no_cap() {
        let mut e: TimeEstimate = of(&Data::load().unwrap(), &[]);
        for (minutes, want) in [(0, "⏰0-1h"), (20, "⏰0-1h"), (450, "⏰6-9h"), (6000, "⏰82-120h")] {
            (e.low_hours, e.high_hours) = hours(minutes).unwrap();
            assert_eq!(e.pill(), want, "{minutes}");
        }
        for m in 0..5000 {
            let (low, high): (u32, u32) = hours(m).unwrap();
            assert!(low < high, "{m}");
        }
    }

    #[test]
    fn feat_time_estimate_moves_with_souls_insanity_places_and_hints() {
        let d: Data = Data::load().unwrap();
        let on: Va = Va::Bool(true);
        let plain: TimeEstimate = of(&d, &[]);
        let souls: TimeEstimate = of(&d, &[("shuffle_enemy_souls", on.clone())]);
        let foes: TimeEstimate = of(&d, &[("shuffle_enemy_items", Va::s("all"))]);
        let both: TimeEstimate = of(&d, &[("shuffle_enemy_souls", on.clone()), ("shuffle_enemy_items", Va::s("all"))]);
        let few: TimeEstimate = of(&d, &[("progression_places", Va::set(&["chests", "givers"]))]);
        let hints: TimeEstimate = of(&d, &[("gossip_hints", on)]);
        assert!(souls.key_items > plain.key_items);
        assert!(souls.mid_minutes >= plain.mid_minutes + 40, "{} {}", souls.mid_minutes, plain.mid_minutes);
        assert!(foes.eligible_checks > plain.eligible_checks && foes.hit_rate_pct < plain.hit_rate_pct);
        assert!(foes.mid_minutes >= plain.mid_minutes + 60, "{} {}", foes.mid_minutes, plain.mid_minutes);
        assert!(both.mid_minutes - foes.mid_minutes > souls.mid_minutes - plain.mid_minutes);
        assert!(few.eligible_checks < plain.eligible_checks && few.total_shuffled_checks == plain.total_shuffled_checks);
        assert!(few.mid_minutes <= plain.mid_minutes - 20, "{} {}", few.mid_minutes, plain.mid_minutes);
        assert!(hints.mid_minutes <= plain.mid_minutes - 10, "{} {}", hints.mid_minutes, plain.mid_minutes);
        assert!(hints.search_fraction < plain.search_fraction);
    }

    #[test]
    fn feat_time_estimate_counts_key_items_without_the_starting_ones() {
        let d: Data = Data::load().unwrap();
        for songs in ["own", "anywhere"] {
            let plain: TimeEstimate = of(&d, &[("shuffle_songs", Va::s(songs))]);
            let given: TimeEstimate = of(&d, &[("shuffle_songs", Va::s(songs)), ("starting_songs", Va::set(&["sarias_song"])), ("starting_items", Va::set(&["hookshot"]))]);
            assert_eq!(given.key_items + 2, plain.key_items, "{songs}");
        }
    }

    #[test]
    fn feat_time_estimate_never_mentions_skill_level_prose() {
        let d: Data = Data::load().unwrap();
        for p in builtin().unwrap() {
            let t: String = texts(&d, &estimate(&d, &p.apply(&Settings::default()).unwrap(), &[]).unwrap()).to_lowercase();
            for bad in ["average", "experienced", "expert", "beginner", "casual", "skill", "veteran", "player", "~"] {
                assert!(!t.contains(bad), "{}: {bad}", p.id);
            }
        }
    }

    #[test]
    fn feat_time_estimate_is_seed_safe_and_omits_playthrough_on_race() {
        let d: Data = Data::load().unwrap();
        let s: Settings = Settings::default();
        let roll = |spoiler: bool, race: bool| -> Generated { generate_data(&d, &s, "time estimate", &GenOpts { spoiler, race, ..GenOpts::default() }).unwrap() };
        let (open, shut, race): (Generated, Generated, Generated) = (roll(true, false), roll(false, false), roll(true, true));
        let line: String = estimate(&d, &s, &[]).unwrap().cli_line();
        assert_eq!(open.seed_file, shut.seed_file);
        for g in [&open, &shut, &race] {
            assert_eq!(g.report.matches("Time estimate").count(), 1);
            assert!(g.report.contains(&line) && !g.report.contains("This seed:"));
        }
        assert!(shut.time_estimate.is_none() && race.time_estimate.is_none() && race.spoiler.is_none() && shut.spoiler.is_none());
        let e: SpoilerEstimate = open.time_estimate.unwrap();
        assert!(open.spoiler.unwrap().contains(&e.spoiler_text()));
        assert_eq!(e.playthrough.sphere_count, open.spheres.len());
        assert_eq!(e.playthrough.by_box.iter().map(|b| b.2).sum::<usize>(), e.playthrough.required_checks);
    }

    #[test]
    fn feat_time_estimate_playthrough_moves_with_the_required_checks() {
        let d: Data = Data::load().unwrap();
        let o: GenOpts = GenOpts { spoiler: true, ..GenOpts::default() };
        for p in builtin().unwrap().iter().filter(|p| ["default", "easy", "keysanity", "full_shuffle"].contains(&p.id.as_str())) {
            let g: Generated = generate_data(&d, &p.apply(&Settings::default()).unwrap(), "time estimate", &o).unwrap();
            let e: SpoilerEstimate = g.time_estimate.unwrap();
            let (mid, now): (i32, i32) = (e.settings.mid_minutes, e.playthrough.adjusted_minutes);
            println!("{} | {} required, {} spheres, {} keys of {} | {mid} to {now}", p.id, e.playthrough.required_checks, e.playthrough.sphere_count, e.playthrough.playthrough_key_items, e.settings.key_items);
            assert!(now * 10 >= mid * 6 - 10 && now * 10 <= mid * 15 + 10 && e.playthrough.adjusted_low_hours < e.playthrough.adjusted_high_hours, "{}", p.id);
            let longer: Vec<Vec<(String, String)>> = g.spheres.iter().chain(&g.spheres).cloned().collect();
            assert!(playthrough_stats(&d, &e.settings, &longer).unwrap().adjusted_minutes > now, "{}", p.id);
        }
    }

    #[test]
    fn feat_time_estimate_covers_all_builtin_presets() {
        let d: Data = Data::load().unwrap();
        let all: Vec<Preset> = builtin().unwrap();
        assert_eq!(all.len(), 10);
        let mut mids: BM<String, i32> = BM::new();
        for p in all {
            let e: TimeEstimate = estimate(&d, &p.apply(&Settings::default()).unwrap(), &[]).unwrap();
            let top: Vec<String> = e.drivers.iter().take(5).map(|x| format!("{} {:+}", x.label, x.minutes)).collect();
            println!("{} | {} | {} | {}/{} of {} | {:.0}% | {:.2} | {}", p.id, e.pill(), e.mid_minutes, e.key_items, e.eligible_checks, e.total_shuffled_checks, e.hit_rate_pct, e.search_fraction, top.join(", "));
            assert!(e.low_hours < e.high_hours && e.key_items > 0 && e.eligible_checks <= e.total_shuffled_checks, "{}", p.id);
            assert_eq!(e.boxes.len(), BOXES.len());
            assert!(e.drivers.windows(2).all(|x| x[0].minutes.abs() >= x[1].minutes.abs()));
            assert!(e.search_fraction > 0.0 && e.search_fraction <= 1.0);
            mids.insert(p.id, e.mid_minutes);
        }
        for (less, more) in [("open_world", "default"), ("easy", "default"), ("default", "keysanity"), ("keysanity", "full_shuffle"), ("full_shuffle", "max_rando"), ("max_rando", "max_rando_and_difficulty")] {
            assert!(mids[less] < mids[more], "{less} {more}");
        }
    }

    #[test]
    fn feat_time_estimate_table_names_only_live_settings_and_choices() {
        for (id, row) in table().unwrap().get("settings").unwrap().as_obj().unwrap() {
            let s: &Setting = schema().get(id).unwrap_or_else(|| panic!("{id}"));
            let cells: Vec<&Json> = match s.kind {
                K::Number => row.as_arr().unwrap().iter().collect(),
                _ => row.as_obj().unwrap().iter().map(|x| &x.1).collect(),
            };
            assert!(cells.iter().flat_map(|c| c.as_obj().unwrap()).all(|(k, v)| ["at", "minutes", "percent", "search"].contains(&k.as_str()) && v.as_i64().is_some()), "{id}");
            for (k, _) in row.as_obj().unwrap_or_default() {
                let ok: bool = match s.kind {
                    K::Toggle => ["true", "false"].contains(&k.as_str()),
                    K::Choice => s.choices.iter().any(|c| c.id == *k),
                    _ => k == "each",
                };
                assert!(ok, "{id} {k}");
            }
        }
    }
}
