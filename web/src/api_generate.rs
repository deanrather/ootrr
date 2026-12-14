use std::sync::Arc;
use std::path::Path as P;
use std::sync::OnceLock as Once;
use std::time::SystemTime;

use ootrr_core::json::Json;
use ootrr_core::progression_places::page::{self as pg, PagePlaces as PP};
use ootrr_core::progression_places::{self as pp, Opts};
use ootrr_core::settings::{Loaded, Settings};
use ootrr_core::slice::data::Data;
use ootrr_core::slice::plando::Entry;
use ootrr_core::slice::support::plan;
use ootrr_core::slice::generate::LIMIT;
use ootrr_core::slice::{self, GenOpts, Generated};

use crate::api_seed;
use crate::api_settings;
use crate::body;
use crate::error::{Fail, Hr};
use crate::gen_live::{Gens, Slot};
use crate::seed_log;
use crate::token;

pub fn slug(seed: &str) -> String {
    let s: String = seed
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .take(32)
        .collect();
    let t: &str = s.trim_matches('-');
    if t.is_empty() { "seed".to_string() } else { t.to_string() }
}

pub fn run_in(gens: &Gens, log: Option<&P>, b: &Json) -> Hr<Json> {
    let l: Loaded = api_settings::from_body(b)?;
    let seed: String = match body::opt_text(b, "seed")? {
        Some(s) if !s.trim().is_empty() => s.to_string(),
        _ => token::seed_text(12),
    };
    let race: bool = b.get("race").and_then(|x| x.as_bool()).unwrap_or(false);
    let want_spoiler: bool = b.get("spoiler").and_then(|x| x.as_bool()).unwrap_or(true) && !race;
    let want_text: bool = b.get("spoiler_text").and_then(|x| x.as_bool()).unwrap_or(false) && !race;
    let plando: Vec<Entry> = plando_of(b)?;
    if race && !plando.is_empty() {
        return Err(Fail::new(422, ootrr_core::race::NO_PLANDO));
    }
    let slot: Slot = gens.begin(body::opt_text(b, "ticket")?)?;
    let run: Option<seed_log::Run> = match log.filter(|_| !cfg!(target_os = "wasi")) {
        Some(_) => Some(seed_log::Run {
            at: SystemTime::now(),
            seed: seed.clone(),
            settings_string: l.settings.encode().unwrap_or_default(),
            settings: l.settings.to_json(),
            plando: Json::Arr(plando.iter().map(|x| Json::obj().with("location", x.location.as_str().into()).with("item", x.item.as_str().into())).collect()),
            race,
            spoiler: want_spoiler,
        }),
        None => None,
    };
    let opts: GenOpts = GenOpts { spoiler: want_spoiler || want_text, plando, limit: Some(LIMIT), live: Some(Arc::clone(&slot.live)), extras: true, ..GenOpts::default() };
    let out: Hr<(Json, Option<String>)> = made(&l, &seed, race, want_spoiler, &opts);
    drop(slot);
    if let (Some(d), Some(r)) = (log, &run) {
        let kept: std::io::Result<String> = match &out {
            Ok((j, sp)) => {
                let s = |k: &str| j.get(k).and_then(|x| x.as_str()).unwrap_or("");
                seed_log::keep(d, r, Ok(&seed_log::Made { seed_text: s("seed_text"), checksum: s("checksum"), generator: s("generator"), spoiler: sp.as_deref() }))
            }
            Err(e) => seed_log::keep(d, r, Err(e.msg.as_str())),
        };
        if let Err(e) = kept {
            eprintln!("The seed log in {} could not be written: {e}", d.display());
        }
    }
    out.map(|(mut j, sp)| {
        if want_text {
            j.put("spoiler_text", sp.map_or(Json::Null, Json::Str));
        }
        j
    })
}

fn made(l: &Loaded, seed: &str, race: bool, want_spoiler: bool, opts: &GenOpts) -> Hr<(Json, Option<String>)> {
    if race {
        let (g, rf) = ootrr_core::race::generate(&l.settings, seed, opts)?;
        let mut out: Json = api_seed::describe_race(&rf)?;
        out.put("warnings", Json::strs(l.warnings.iter().map(|x| x.as_str())));
        out.put("ok", true.into());
        out.put("report", g.report.replace(&g.seed_file.seed, &rf.seed).into());
        out.put("notes", Json::strs(notes(&g.seed_file.settings()?.settings).iter().map(|x| x.as_str())));
        out.put("file_name", format!("ootrr-race-{}.ootrr", slug(seed)).into());
        out.put("seed_text", rf.to_text().into());
        out.put("spoiler", spoiler(&g, false)?);
        return Ok((out, None));
    }
    let g: Generated = slice::generate_with(&l.settings, seed, opts)?;
    let mut out: Json = api_seed::describe(&g.seed_file)?;
    let w: Json = Json::strs(l.warnings.iter().map(|x| x.as_str()));
    out.put("warnings", w);
    out.put("ok", true.into());
    out.put("report", g.report.as_str().into());
    out.put("notes", Json::strs(notes(&g.seed_file.settings()?.settings).iter().map(|x| x.as_str())));
    out.put("file_name", format!("ootrr-{}.ootrr", slug(seed)).into());
    out.put("seed_text", g.seed_file.to_text().into());
    out.put("spoiler", spoiler(&g, want_spoiler)?);
    Ok((out, if opts.spoiler { g.spoiler } else { None }))
}

pub fn progress(gens: &Gens, ticket: Option<&str>) -> Hr<Json> {
    let t: &str = ticket.ok_or_else(|| Fail::bad("the ticket is missing"))?;
    Ok(gens.progress(t))
}

pub fn cancel(gens: &Gens, b: &Json) -> Hr<Json> {
    let t: &str = body::text(b, "ticket")?;
    Ok(Json::obj().with("cancelled", gens.cancel(t).into()))
}

fn notes(s: &Settings) -> Vec<String> {
    match plan(s) {
        Ok(p) => p.notes.into_iter().filter(|n| !n.starts_with("Not applied")).collect(),
        Err(_) => Vec::new(),
    }
}

fn plando_of(b: &Json) -> Hr<Vec<Entry>> {
    let Some(v) = b.get("plando") else {
        return Ok(Vec::new());
    };
    let list: &[Json] = v.as_arr().ok_or_else(|| Fail::bad("plando must be a list"))?;
    let mut out: Vec<Entry> = Vec::with_capacity(list.len());
    for x in list {
        let l: &str = x.get("location").and_then(|y| y.as_str()).ok_or_else(|| Fail::bad("each plando entry needs a location"))?;
        let i: &str = x.get("item").and_then(|y| y.as_str()).ok_or_else(|| Fail::bad("each plando entry needs an item"))?;
        if l.len() > body::MAX_STRING || i.len() > body::MAX_STRING {
            return Err(Fail::bad("a plando name is too long"));
        }
        out.push(Entry { location: l.to_string(), item: i.to_string() });
    }
    Ok(out)
}

pub fn options(b: &Json) -> Hr<Json> {
    let l: Loaded = api_settings::from_body(b)?;
    let d: Data = Data::load()?;
    let (locs, items): (Vec<String>, Vec<String>) = slice::plando_options(&d, &l.settings)?;
    Ok(Json::obj().with("locations", Json::strs(locs.iter().map(|x| x.as_str()))).with("items", Json::strs(items.iter().map(|x| ootrr_core::spoiler::shown(x)))))
}

static PLACES_DATA: Once<Data> = Once::new();

fn places_data() -> Hr<&'static Data> {
    if let Some(d) = PLACES_DATA.get() {
        return Ok(d);
    }
    let d: Data = Data::load()?;
    Ok(PLACES_DATA.get_or_init(|| d))
}

pub fn places(b: &Json) -> Hr<Json> {
    let l: Loaded = api_settings::from_body(b)?;
    let plando: Vec<Entry> = plando_of(b)?;
    let got: PP = pg::places(places_data()?, &l.settings, &plando);
    let boxes: Vec<Json> = got
        .boxes
        .iter()
        .map(|x| Json::obj().with("id", x.id.into()).with("count", x.count.map_or(Json::Null, |n| (n as i64).into())).with("counts", Json::Arr(x.counts.iter().map(|n| (*n as i64).into()).collect())).with("tip", x.tip.as_str().into()).with("goto", x.goto.map_or(Json::Null, |g| g.into())))
        .collect();
    Ok(Json::obj().with("boxes", Json::Arr(boxes)).with("warning", got.warning.as_str().into()))
}

fn row(d: &Data, o: &Opts, l: &str, i: &str) -> Json {
    Json::Arr(vec![l.into(), ootrr_core::spoiler::shown(i).into(), pp::place_label(d, l).into(), pp::item_kind(o, l).into()])
}

fn spoiler(g: &Generated, wanted: bool) -> Hr<Json> {
    if !wanted {
        return Ok(Json::obj()
            .with("available", false.into())
            .with("reason", if ootrr_core::race::is_race(&g.seed_file) { ootrr_core::race::NO_SPOILER } else { "The spoiler was not requested for this seed." }.into())
            .with("locations", Json::Arr(Vec::new()))
            .with("playthrough", Json::Arr(Vec::new())));
    }
    let d: &Data = places_data()?;
    let locs: Vec<Json> = g.seed_file.placements.iter().map(|(k, v)| row(d, &g.places, k, v)).collect();
    let steps: Vec<Json> = g
        .spheres
        .iter()
        .map(|sp| Json::Arr(sp.iter().map(|(l, i)| row(d, &g.places, l, i)).collect()))
        .collect();
    let mut out: Json = Json::obj()
        .with("available", true.into())
        .with("locations", Json::Arr(locs))
        .with("playthrough", Json::Arr(steps));
    if let Some(summary) = &g.loot_pool {
        out.put("loot_pool", summary.as_str().into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ootrr_core::json;
    use ootrr_core::settings::seed::SeedFile;

    fn run(b: &Json) -> Hr<Json> {
        run_in(&Gens::default(), None, b)
    }

    fn j(t: &str) -> Json {
        json::parse(t).unwrap()
    }

    #[test]
    fn a_generated_seed_has_placements_and_a_spoiler() {
        let r: Json = run(&j(r#"{"seed":"frozen seed","settings":{}}"#)).unwrap();
        assert_eq!(r.get("placements_ready").and_then(|x| x.as_bool()), Some(true));
        assert!(r.get("placement_count").and_then(|x| x.as_i64()).unwrap() > 0);
        assert_eq!(r.get("seed").and_then(|x| x.as_str()), Some("frozen seed"));
        assert_eq!(r.get("file_name").and_then(|x| x.as_str()), Some("ootrr-frozen-seed.ootrr"));
        let t: &str = r.get("seed_text").and_then(|x| x.as_str()).unwrap();
        let sf: SeedFile = SeedFile::parse(t).unwrap();
        assert!(!sf.placements.is_empty());
        assert_eq!(sf.checksum(), r.get("checksum").and_then(|x| x.as_str()).unwrap());
        assert!(t.ends_with("}
"));
        let sp: &Json = r.get("spoiler").unwrap();
        assert_eq!(sp.get("available").and_then(|x| x.as_bool()), Some(true));
        assert_eq!(sp.get("locations").and_then(|x| x.as_arr()).unwrap().len(), sf.placements.len());
        assert!(!sp.get("playthrough").and_then(|x| x.as_arr()).unwrap().is_empty());
        let summary: &str = sp.get("loot_pool").and_then(|x| x.as_str()).unwrap();
        let pieces: usize = sf.placements.values().filter(|v| matches!(v.as_str(), "Piece of Heart" | "Piece of Heart (Out of Logic)" | "Piece of Heart (Treasure Chest Game)")).count();
        let containers: usize = sf.placements.values().filter(|v| v.as_str() == "Heart Container").count();
        assert!(summary.contains(&format!("Pieces of Heart in shuffled locations: {pieces}")));
        assert!(summary.contains(&format!("Heart Containers in shuffled locations: {containers}")));
        assert!(r.get("report").and_then(|x| x.as_str()).unwrap().contains("Randomized"));
    }

    fn cells(r: &Json) -> Vec<Vec<String>> {
        r.as_arr().unwrap().iter().map(|x| x.as_arr().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect()).collect()
    }

    #[test]
    fn every_spoiler_row_has_a_place_type_and_a_key_or_junk_after_the_old_pair() {
        let body: &str = r#"{"open_forest":"open","shuffle_smallkeys":"keysanity","shuffle_songs":"anywhere","shuffle_pots":"all","shuffle_crates":"all","shuffle_rocks":"all","shuffle_grass":"all","shuffle_freestanding_items":"all","shuffle_dungeon_rewards":"anywhere","shuffle_merchants":"all","shuffle_shops":"deals_4","shuffle_skulltulas":"all","shuffle_scrubs_a":true,"shuffle_cows":true,"shuffle_beehives":true,"progression_places":["chests","hearts","givers"]}"#;
        let r: Json = run(&j(&format!(r#"{{"seed":"cols","settings":{body}}}"#))).unwrap();
        let sf: SeedFile = SeedFile::parse(r.get("seed_text").and_then(|x| x.as_str()).unwrap()).unwrap();
        let sp: &Json = r.get("spoiler").unwrap();
        let locs: Vec<Vec<String>> = cells(sp.get("locations").unwrap());
        assert_eq!(locs.len(), sf.placements.len());
        let labels: Vec<&str> = ootrr_core::progression_places::BOXES.iter().map(|b| b.1).collect();
        let mut seen: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let mut loose: Vec<String> = Vec::new();
        for (row, (k, v)) in locs.iter().zip(sf.placements.iter()) {
            assert_eq!(row.len(), 4, "{row:?}");
            assert_eq!((row[0].as_str(), row[1].as_str()), (k.as_str(), ootrr_core::spoiler::shown(v)));
            assert!(row[3] == "Key" || row[3] == "Junk", "{row:?}");
            match labels.iter().find(|l| **l == row[2]) {
                Some(l) => *seen.entry(l).or_insert(0) += 1,
                None => loose.push(format!("{}: {} ({})", row[0], row[1], row[2])),
            }
        }
        println!("rows outside every box: {loose:?}");
        assert!(loose.iter().all(|x| x.ends_with("(Not shuffled)")) && loose.len() <= 3, "{loose:?}");
        assert!(locs.iter().any(|x| x[3] == "Key") && locs.iter().any(|x| x[3] == "Junk"));
        let steps: Vec<Vec<Vec<String>>> = sp.get("playthrough").and_then(|x| x.as_arr()).unwrap().iter().map(cells).collect();
        assert!(!steps.is_empty());
        for row in steps.iter().flatten() {
            assert_eq!(row.len(), 4, "{row:?}");
            assert!(labels.contains(&row[2].as_str()) || row[2] == "Not shuffled", "{row:?}");
            assert_eq!(row[3], "Key", "{row:?}");
        }
        let ps: Json = places(&j(&format!(r#"{{"settings":{body}}}"#))).unwrap();
        for b in ps.get("boxes").and_then(|x| x.as_arr()).unwrap() {
            let id: &str = b.get("id").and_then(|x| x.as_str()).unwrap();
            let label: &str = ootrr_core::progression_places::BOXES.iter().find(|x| x.0 == id).unwrap().1;
            if let Some(n) = b.get("count").and_then(|x| x.as_i64()) {
                assert_eq!(seen.get(label).copied().unwrap_or(0) as i64, n, "{id}");
            }
        }
    }

    #[test]
    fn a_key_item_reads_key_and_a_deku_stick_upgrade_reads_junk_in_the_spoiler() {
        let r: Json = run(&j(r#"{"seed":"cols","settings":{"shuffle_chests":"all"},"plando":[{"location":"KF Midos Top Left Chest","item":"Bomb Bag"},{"location":"KF Midos Top Right Chest","item":"Deku Stick Capacity"}]}"#)).unwrap();
        let locs: Vec<Vec<String>> = cells(r.get("spoiler").and_then(|x| x.get("locations")).unwrap());
        let at = |n: &str| locs.iter().find(|x| x[0] == n).unwrap().clone();
        assert_eq!(at("KF Midos Top Left Chest")[2..], ["Chests".to_string(), "Key".to_string()]);
        assert_eq!(at("KF Midos Top Right Chest")[3], "Junk");
    }

    #[test]
    fn plando_entries_are_honoured_and_bad_ones_say_why() {
        let t: &str = r#"{"seed":"p","settings":{"shuffle_chests":"all"},"plando":[{"location":"KF Midos Top Left Chest","item":"Boomerang"}]}"#;
        let r: Json = run(&j(t)).unwrap();
        let sf: SeedFile = SeedFile::parse(r.get("seed_text").and_then(|x| x.as_str()).unwrap()).unwrap();
        assert_eq!(sf.placements.get("KF Midos Top Left Chest").map(|s| s.as_str()), Some("Boomerang"));
        let bad: &str = r#"{"seed":"p","settings":{"shuffle_chests":"all"},"plando":[{"location":"Nowhere Chest","item":"Boomerang"}]}"#;
        assert!(run(&j(bad)).is_err());
        let shape: &str = r#"{"seed":"p","settings":{},"plando":"x"}"#;
        assert!(run(&j(shape)).is_err());
        let o: Json = options(&j(r#"{"settings":{"shuffle_chests":"all"}}"#)).unwrap();
        let locs: &[Json] = o.get("locations").and_then(|x| x.as_arr()).unwrap();
        assert!(locs.iter().any(|x| x.as_str() == Some("KF Midos Top Left Chest")));
        assert!(o.get("items").and_then(|x| x.as_arr()).unwrap().iter().any(|x| x.as_str() == Some("Boomerang")));
    }

    #[test]
    fn the_places_endpoint_lists_every_box_with_its_count_tip_and_target() {
        let r: Json = places(&j(r#"{"settings":{}}"#)).unwrap();
        assert_eq!(r.get("warning").and_then(|x| x.as_str()), Some(""));
        let boxes: &[Json] = r.get("boxes").and_then(|x| x.as_arr()).unwrap();
        let ids: Vec<&str> = boxes.iter().map(|b| b.get("id").and_then(|x| x.as_str()).unwrap()).collect();
        let want: Vec<&str> = ootrr_core::progression_places::BOXES.iter().map(|b| b.0).collect();
        assert_eq!(ids, want);
        assert_eq!(boxes[0].get("count").and_then(|x| x.as_i64()), Some(173));
        assert_eq!(boxes[0].get("goto"), Some(&Json::Null));
        assert_eq!(boxes[13].get("count").and_then(|x| x.as_i64()), Some(0));
        assert_eq!(boxes[13].get("goto").and_then(|x| x.as_str()), Some("shuffle_pots"));
        assert_eq!(boxes[0].get("counts").and_then(|x| x.as_arr()).map(|a| a.len()), Some(0));
        assert!(boxes[13].get("counts").and_then(|x| x.as_arr()).is_some_and(|a| a.len() > 1));
        assert!(boxes.iter().all(|b| b.get("tip").and_then(|x| x.as_str()).is_some_and(|t| !t.is_empty())));
        let none: Json = places(&j(r#"{"settings":{"progression_places":[]}}"#)).unwrap();
        let w: &str = none.get("warning").and_then(|x| x.as_str()).unwrap();
        assert!(w.starts_with("Needs at least ") && w.ends_with(" more locations"), "{w}");
        assert!(places(&j(r#"{"settings":{},"plando":"x"}"#)).is_err());
    }

    #[test]
    #[ignore]
    fn the_places_endpoint_timing() {
        let everything: &str = r#"{"settings":{"open_forest":"open","shuffle_smallkeys":"keysanity","shuffle_bosskeys":"keysanity","shuffle_mapcompass":"keysanity","shuffle_ganon_bosskey":"keysanity","shuffle_songs":"anywhere","shuffle_pots":"all","shuffle_crates":"all","shuffle_rocks":"all","shuffle_grass":"all","shuffle_freestanding_items":"all","shuffle_dungeon_rewards":"anywhere","shuffle_merchants":"all","shuffle_shops":"random","shuffle_skulltulas":"all","shuffle_scrubs_a":true,"shuffle_cows":true,"shuffle_beehives":true,"shuffle_silver_rupees":true,"progression_places":["chests"]}}"#;
        let entrances: &str = r#"{"settings":{"shuffle_entrances":"dungeons","progression_places":["chests","givers"]}}"#;
        for (name, body) in [("default", r#"{"settings":{}}"#), ("everything", everything), ("entrances", entrances)] {
            for run in 0..3 {
                let at: std::time::Instant = std::time::Instant::now();
                let r: Json = places(&j(body)).unwrap();
                let ms: u128 = at.elapsed().as_millis();
                let at: std::time::Instant = std::time::Instant::now();
                Data::load().unwrap();
                let load: u128 = at.elapsed().as_millis();
                let shuffled: i64 = r.get("boxes").and_then(|x| x.as_arr()).unwrap().iter().filter_map(|b| b.get("count").and_then(|x| x.as_i64())).sum();
                println!("{name} run {run}: {ms} ms with the data kept (one load is about {load} ms), {shuffled} places, warning {:?}", r.get("warning").and_then(|x| x.as_str()));
            }
        }
        println!("{}", places(&j(r#"{"settings":{}}"#)).unwrap());
    }

    #[test]
    fn a_race_seed_hands_out_no_items() {
        let r: Json = run(&j(r#"{"seed":"race day","settings":{"shuffle_mapcompass":"vanilla"},"race":true,"spoiler":true}"#)).unwrap();
        assert_eq!(r.get("race").and_then(|x| x.as_bool()), Some(true));
        assert_eq!(r.get("placement_count").and_then(|x| x.as_i64()), Some(0));
        assert_eq!(r.get("placements").and_then(|x| x.as_arr()).map(|x| x.len()), Some(0));
        let sp: &Json = r.get("spoiler").unwrap();
        assert_eq!(sp.get("available").and_then(|x| x.as_bool()), Some(false));
        assert_eq!(sp.get("locations").and_then(|x| x.as_arr()).map(|x| x.len()), Some(0));
        assert_eq!(r.get("hash").and_then(|x| x.as_arr()).map(|x| x.len()), Some(ootrr_core::hash_art::SLOTS));
        let t: &str = r.get("seed_text").and_then(|x| x.as_str()).unwrap();
        assert!(ootrr_core::race::is_race_text(t) && SeedFile::parse(t).is_err());
        assert!(!t.contains("Kokiri Sword\"") && !t.contains("placements"), "{t}");
        let report: &str = r.get("report").and_then(|x| x.as_str()).unwrap();
        assert!(!report.contains("Changed chests") && !report.contains(&ootrr_core::race::rolled("race day")), "{report}");
        assert!(!report.contains("KF Midos Top Left Chest: "), "{report}");
        let back: Json = api_seed::read(&Json::obj().with("seed_text", t.into())).unwrap();
        assert_eq!(back.get("hash"), r.get("hash"));
        assert_eq!(back.get("checksum"), r.get("checksum"));
        let plando: &str = r#"{"seed":"p","settings":{"shuffle_chests":"all"},"race":true,"plando":[{"location":"KF Midos Top Left Chest","item":"Boomerang"}]}"#;
        assert_eq!(run(&j(plando)).unwrap_err().status, 422);
        let plain: Json = run(&j(r#"{"seed":"race day","settings":{"shuffle_mapcompass":"vanilla"}}"#)).unwrap();
        assert_ne!(plain.get("checksum"), r.get("checksum"));
        assert_eq!(run(&j(r#"{"seed":"race:0123","settings":{}}"#)).unwrap_err().status, 422);
    }

    #[test]
    fn the_spoiler_can_be_left_out() {
        let r: Json = run(&j(r#"{"seed":"s","settings":{},"spoiler":false}"#)).unwrap();
        let sp: &Json = r.get("spoiler").unwrap();
        assert_eq!(sp.get("available").and_then(|x| x.as_bool()), Some(false));
        assert!(sp.get("loot_pool").is_none());
        assert_eq!(r.get("placements_ready").and_then(|x| x.as_bool()), Some(true));
    }

    #[test]
    fn same_inputs_give_the_same_bytes() {
        let a: Json = run(&j(r#"{"seed":"s1","settings":{"shuffle_mapcompass":"vanilla"}}"#)).unwrap();
        let b: Json = run(&j(r#"{"seed":"s1","settings":{"shuffle_mapcompass":"vanilla"}}"#)).unwrap();
        assert_eq!(a.get("seed_text"), b.get("seed_text"));
        let c: Json = run(&j(r#"{"seed":"s2","settings":{"shuffle_mapcompass":"vanilla"}}"#)).unwrap();
        assert_ne!(a.get("checksum"), c.get("checksum"));
    }

    #[test]
    fn a_blank_seed_is_replaced_by_a_random_one() {
        let a: Json = run(&j(r#"{"seed":"  ","settings":{}}"#)).unwrap();
        let b: Json = run(&j(r#"{"settings":{}}"#)).unwrap();
        let sa: &str = a.get("seed").and_then(|x| x.as_str()).unwrap();
        let sb: &str = b.get("seed").and_then(|x| x.as_str()).unwrap();
        assert_eq!(sa.len(), 12);
        assert_ne!(sa, sb);
    }

    #[test]
    fn the_settings_string_route_gives_the_same_seed_as_the_object_route() {
        let a: Json = run(&j(r#"{"seed":"x","settings":{"shuffle_mapcompass":"vanilla","shuffle_smallkeys":"vanilla"}}"#)).unwrap();
        let s: &str = a.get("settings_string").and_then(|x| x.as_str()).unwrap();
        let b: Json = run(&j(&format!("{{\"seed\":\"x\",\"settings_string\":\"{s}\"}}"))).unwrap();
        assert_eq!(a.get("checksum"), b.get("checksum"));
    }

    #[test]
    fn bad_input_is_refused() {
        assert_eq!(run(&j(r#"{"seed":"a\u0001b","settings":{}}"#)).unwrap_err().status, 422);
        let long: String = format!("{{\"seed\":\"{}\",\"settings\":{{}}}}", "a".repeat(129));
        assert_eq!(run(&j(&long)).unwrap_err().status, 422);
        assert_eq!(run(&j(r#"{"seed":"x","settings":{"bridge":"nope"}}"#)).unwrap_err().status, 422);
        assert_eq!(run(&j(r#"{"seed":5,"settings":{}}"#)).unwrap_err().status, 400);
    }

    #[test]
    fn each_run_is_kept_in_the_seed_log_and_its_record_makes_the_same_seed_again() {
        let d: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr-gen-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let g: Gens = Gens::default();
        let a: Json = run_in(&g, Some(&d), &j(r#"{"settings":{"shuffle_mapcompass":"vanilla"}}"#)).unwrap();
        let e: Vec<Json> = seed_log::list(&d);
        assert_eq!(e.len(), 1);
        let r: &Json = &e[0];
        let s = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap().to_string();
        assert_eq!(Some(s("seed").as_str()), a.get("seed").and_then(|x| x.as_str()));
        assert_eq!(Some(s("checksum").as_str()), a.get("checksum").and_then(|x| x.as_str()));
        assert_eq!(Some(s("settings_string").as_str()), a.get("settings_string").and_then(|x| x.as_str()));
        assert_eq!(Some(std::fs::read_to_string(d.join(s("seed_file"))).unwrap().as_str()), a.get("seed_text").and_then(|x| x.as_str()));
        assert!(std::fs::read_to_string(d.join(s("spoiler_file"))).unwrap().len() > 100);
        let again: Json = run(&j(&format!(r#"{{"seed":{},"settings_string":"{}"}}"#, Json::Str(s("seed")), s("settings_string")))).unwrap();
        assert_eq!(again.get("seed_text"), a.get("seed_text"));
        let bad: &str = r#"{"seed":"p","settings":{"shuffle_chests":"all"},"plando":[{"location":"Nowhere Chest","item":"Boomerang"}]}"#;
        let msg: String = run_in(&g, Some(&d), &j(bad)).unwrap_err().msg;
        run_in(&g, Some(&d), &j(r#"{"seed":"race day","settings":{"shuffle_mapcompass":"vanilla"},"race":true}"#)).unwrap();
        let e: Vec<Json> = seed_log::list(&d);
        assert_eq!(e.len(), 3);
        let race: &Json = &e[0];
        assert_eq!(race.get("race").and_then(|x| x.as_bool()), Some(true));
        assert_eq!(race.get("spoiler_file"), Some(&Json::Null));
        let rt: String = std::fs::read_to_string(d.join(race.get("seed_file").and_then(|x| x.as_str()).unwrap())).unwrap();
        assert!(ootrr_core::race::is_race_text(&rt) && !rt.contains("placements"));
        let failed: &Json = &e[1];
        assert_eq!(failed.get("ok").and_then(|x| x.as_bool()), Some(false));
        assert_eq!(failed.get("error").and_then(|x| x.as_str()), Some(msg.as_str()));
        assert_eq!(failed.get("plando").and_then(|x| x.as_arr()).map(|x| x.len()), Some(1));
        assert!(failed.get("seed_file").is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_spoiler_text_comes_only_when_asked_and_never_changes_the_seed_or_the_spoiler_shown() {
        let on: Json = run(&j(r#"{"seed":"t","settings":{},"spoiler":true,"spoiler_text":true}"#)).unwrap();
        let hid: Json = run(&j(r#"{"seed":"t","settings":{},"spoiler":false,"spoiler_text":true}"#)).unwrap();
        let off: Json = run(&j(r#"{"seed":"t","settings":{},"spoiler":false}"#)).unwrap();
        let plain: Json = run(&j(r#"{"seed":"t","settings":{}}"#)).unwrap();
        let race: Json = run(&j(r#"{"seed":"t","settings":{},"race":true,"spoiler_text":true}"#)).unwrap();
        for r in [&hid, &off, &plain] {
            assert_eq!(on.get("seed_text"), r.get("seed_text"));
        }
        let text: Option<&str> = on.get("spoiler_text").and_then(|x| x.as_str());
        assert!(text.is_some_and(|t| t.len() > 100));
        assert_eq!(hid.get("spoiler_text").and_then(|x| x.as_str()), text);
        assert_eq!(hid.get("spoiler"), off.get("spoiler"));
        assert_eq!(off.get("spoiler_text"), None);
        assert_eq!(plain.get("spoiler_text"), None);
        assert_eq!(race.get("spoiler_text"), None);
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(slug("../../etc/passwd"), "etc-passwd");
        assert_eq!(slug(r"a b\c:d"), "a-b-c-d");
        assert_eq!(slug("???"), "seed");
        assert!(slug(&"x".repeat(100)).len() <= 32);
    }
}
