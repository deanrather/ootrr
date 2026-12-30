use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::search::Search;
use crate::settings::{Setting, Settings as St};
use crate::slice::data::{Data, Item};
use crate::slice::dungeon_items::{group, near};
use crate::slice::support::{Keep, Plan};
use crate::spoiler::{playthrough, Spoiler};
use crate::world::{LocId, Placement, World};

pub const SETTING: &str = "progressive_compasses";
pub const NUM: u16 = 795;
pub const LOGIC: &str = "ootrr_progressive_compasses";
pub const KIND: &str = "Compass";
pub const TITLE: &str = "Progressive Compasses";
pub const TIP: &str = "Add a second Compass upgrade for each dungeon and six regional Compasses for Hyrule. Finding one marks discovered areas on the Map when key-item locations remain, when missing souls block the rest or when all are cleared. Follows Maps and Compasses.";

pub struct AreaCompass {
    pub item: &'static str,
    pub group: &'static str,
    pub tag: &'static str,
    pub flag: &'static str,
    pub place: &'static str,
}

pub const AREAS: [AreaCompass; 6] = [
    AreaCompass { item: "Compass (Forest)", group: "forest", tag: "Forest", flag: "Ootrr_AreaCompass_Forest", place: "the Forest" },
    AreaCompass { item: "Compass (Death Mountain)", group: "mountain", tag: "Mountain", flag: "Ootrr_AreaCompass_Mountain", place: "Death Mountain" },
    AreaCompass { item: "Compass (Water)", group: "water", tag: "Water", flag: "Ootrr_AreaCompass_Water", place: "the Water region" },
    AreaCompass { item: "Compass (Kakariko)", group: "kakariko", tag: "Kakariko", flag: "Ootrr_AreaCompass_Kakariko", place: "Kakariko" },
    AreaCompass { item: "Compass (Gerudo)", group: "gerudo", tag: "Gerudo", flag: "Ootrr_AreaCompass_Gerudo", place: "the Gerudo region" },
    AreaCompass { item: "Compass (Central Hyrule)", group: "castle", tag: "Castle", flag: "Ootrr_AreaCompass_Castle", place: "Central Hyrule" },
];

pub const REGIONS: [(&str, &str); 6] = [
    ("Compass (Forest)", "forest"),
    ("Compass (Death Mountain)", "mountain"),
    ("Compass (Water)", "water"),
    ("Compass (Kakariko)", "kakariko"),
    ("Compass (Gerudo)", "gerudo"),
    ("Compass (Central Hyrule)", "castle"),
];

pub const EXTRA: [(&str, &str); 2] = [("LakeHylia", "water"), ("LonLonRanch", "castle")];

pub fn area_of_item(item: &str) -> Option<&'static AreaCompass> {
    AREAS.iter().find(|a| a.item == item)
}

pub fn area_of_tag(tag: &str) -> Option<&'static AreaCompass> {
    AREAS.iter().find(|a| a.tag == tag)
}

pub fn tier2_flag(dungeon: &str) -> String {
    format!("Ootrr_Compass2_{dungeon}")
}

pub fn all_flags() -> Vec<String> {
    let mut out: Vec<String> = crate::slice::dungeon_items::MAP_DUNGEONS.iter().map(|d| tier2_flag(d)).collect();
    out.extend(AREAS.iter().map(|a| a.flag.to_string()));
    out
}

pub fn start_flags(p: &Plan) -> Vec<(String, bool)> {
    if !p.compasses || p.keys.map != Keep::Start {
        return Vec::new();
    }
    all_flags().into_iter().map(|f| (f, true)).collect()
}

pub fn setting() -> Setting {
    Setting::toggle(NUM, SETTING, "keys", TITLE, false).tip(TIP)
}

pub fn read(s: &St, bad: &mut Vec<String>) -> bool {
    s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

pub fn wanted(over: &[(&str, &str)]) -> bool {
    over.iter().any(|(k, v)| *k == LOGIC && *v == "true")
}

pub fn region_of(item: &str) -> Option<&'static str> {
    REGIONS.iter().find(|(n, _)| *n == item).map(|(_, g)| *g)
}

pub fn is_region(item: &str) -> bool {
    region_of(item).is_some()
}

pub fn folder_group(folder: &str) -> Option<&'static str> {
    group(folder).or_else(|| EXTRA.iter().find(|(f, _)| *f == folder).map(|(_, g)| *g))
}

pub fn area_group(d: &Data, loc: &str) -> Option<&'static str> {
    if let Some(c) = d.cat.by_name(loc) {
        return folder_group(&c.folder);
    }
    let area: String = crate::hints::area::area_of(d, loc)?;
    let pin: &str = crate::map_tracker::pin_of(&area)?;
    let folders: &[&str] = crate::map_tracker::visits_of(pin).ok()?;
    folders.first().and_then(|f| folder_group(f))
}

pub fn spot_ok(d: &Data, p: &Plan, i: &Item, loc: &str) -> bool {
    p.compasses && (p.keys.map != Keep::Regional || near(d, p, i, loc))
}

pub fn pool_items(d: &Data) -> Vec<&str> {
    d.items.iter().filter(|i| i.kind == KIND && (i.dungeon.is_some() || is_region(&i.name))).map(|i| i.name.as_str()).collect()
}

pub fn add(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    if p.keys.map == Keep::Start {
        return Ok(Vec::new());
    }
    let items: Vec<&str> = pool_items(d);
    let spots: Vec<LocId> = crate::boss_souls::pool::spots(d, w, free, base);
    if spots.len() < items.len() {
        return Err(E::Msg(format!(
            "{TITLE}: the pool holds {} junk items and the {} Compasses need one each. Shuffle chests, freestanding items or more checks",
            spots.len(),
            items.len()
        )));
    }
    let mut picked: Vec<(LocId, ItemId)> = Vec::new();
    for (n, l) in items.iter().zip(spots) {
        let it: ItemId = w.item(n).ok_or_else(|| E::Msg(format!("{TITLE}: {n} is not a logic item")))?;
        let need: usize = 1 + free.iter().filter(|x| base.get(**x) == Some(it)).count();
        let homes: usize = free.iter().filter(|x| crate::slice::generate::allowed(d, w, p, it, **x)).take(need).count();
        if homes < need {
            return Err(E::Msg(format!("{TITLE}: too few shuffled spots can hold {n}. Shuffle more chests, or let Maps and Compasses appear in more places")));
        }
        picked.push((l, it));
    }
    for (l, it) in &picked {
        base.put(*l, *it);
    }
    Ok(vec![format!("{TITLE}: {} low rupees or other junk items of the pool became Compasses.", picked.len())])
}

fn reach_spheres(w: &World, free: &[LocId], got: &Placement, sp: &Spoiler) -> Vec<Option<usize>> {
    let mut avail: Vec<Option<usize>> = vec![None; w.locs.len()];
    let mut s: Search = Search::new(w);
    for (k, row) in sp.spheres.iter().enumerate() {
        let _: Vec<LocId> = s.settle(got, false);
        for &l in free {
            if avail[l].is_none() && s.loc_access(l) {
                avail[l] = Some(k);
            }
        }
        for &(l, it) in row {
            if avail[l].is_none() {
                avail[l] = Some(k);
            }
            s.add(it, 1);
        }
    }
    let mut k: usize = sp.spheres.len();
    loop {
        let found: Vec<LocId> = s.settle(got, false);
        for &l in free {
            if avail[l].is_none() && s.loc_access(l) {
                avail[l] = Some(k);
            }
        }
        if found.is_empty() {
            break;
        }
        for l in found {
            if let Some(it) = got.get(l) {
                s.add(it, 1);
            }
        }
        k += 1;
    }
    avail
}

fn swappable_junk(d: &Data, w: &World, p: &Plan, it: ItemId) -> bool {
    if w.items.adv[it] {
        return false;
    }
    let name: &str = &w.items.names[it];
    d.item(name).is_some_and(|i| i.kind != KIND) && d.family(name).is_none() && !crate::progression_places::progression(d, &p.places, name)
}

pub fn place_early(
    d: &Data,
    w: &World,
    p: &Plan,
    free: &[LocId],
    held: &[LocId],
    ok: &dyn Fn(ItemId, LocId) -> bool,
    got: &mut Placement,
    rng: &mut Rng,
) {
    if !p.compasses || p.no_logic || p.keys.map == Keep::Start || free.is_empty() {
        return;
    }
    let Ok(sp) = playthrough(w, got) else {
        return;
    };
    let avail: Vec<Option<usize>> = reach_spheres(w, free, got, &sp);
    let mut dun_sphere: BM<&str, usize> = BM::new();
    let mut grp_sphere: BM<&str, usize> = BM::new();
    for (k, row) in sp.spheres.iter().enumerate() {
        for &(l, _) in row {
            if let Some(dun) = w.regions[w.locs[l].region].dungeon.as_deref() {
                dun_sphere.entry(dun).or_insert(k);
            } else if let Some(grp) = area_group(d, &w.locs[l].name) {
                grp_sphere.entry(grp).or_insert(k);
            }
        }
    }
    let fixed: BS<LocId> = held.iter().copied().collect();
    let mut moves: Vec<(usize, LocId, ItemId)> = Vec::new();
    let mut claimed: BS<LocId> = BS::new();
    for &l in free {
        if fixed.contains(&l) || p.excluded.contains(&w.locs[l].name) {
            continue;
        }
        let Some(it) = got.get(l) else {
            continue;
        };
        let Some(item) = d.item(&w.items.names[it]).filter(|i| i.kind == KIND) else {
            continue;
        };
        let target: Option<usize> = if let Some(dun) = item.dungeon.as_deref() {
            dun_sphere.get(dun).copied()
        } else if let Some(grp) = region_of(&item.name) {
            grp_sphere.get(grp).copied()
        } else {
            None
        };
        let Some(t) = target else {
            continue;
        };
        if avail[l].is_some_and(|s| s <= t) {
            claimed.insert(l);
        } else {
            moves.push((t, l, it));
        }
    }
    moves.sort_unstable_by_key(|&(t, l, _)| (t, l));
    for (target, cur, compass) in moves {
        let cur_sp: usize = avail[cur].unwrap_or(usize::MAX);
        let mut early: Vec<(LocId, ItemId)> = Vec::new();
        let mut best_late: usize = cur_sp;
        let mut late: Vec<(LocId, ItemId)> = Vec::new();
        for &cand in free {
            if cand == cur || fixed.contains(&cand) || claimed.contains(&cand) || p.excluded.contains(&w.locs[cand].name) {
                continue;
            }
            let Some(sp_cand) = avail[cand] else {
                continue;
            };
            let Some(other) = got.get(cand) else {
                continue;
            };
            if !swappable_junk(d, w, p, other) || !ok(compass, cand) || !ok(other, cur) {
                continue;
            }
            if sp_cand <= target {
                early.push((cand, other));
            } else if sp_cand < best_late {
                best_late = sp_cand;
                late.clear();
                late.push((cand, other));
            } else if sp_cand == best_late && sp_cand < cur_sp {
                late.push((cand, other));
            }
        }
        let chosen: Option<(LocId, ItemId)> = if !early.is_empty() {
            Some(early[rng.below(early.len() as u64) as usize])
        } else if !late.is_empty() {
            Some(late[rng.below(late.len() as u64) as usize])
        } else {
            None
        };
        if let Some((dest, other)) = chosen {
            got.put(dest, compass);
            got.put(cur, other);
            claimed.insert(dest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::mix;
    use crate::settings::Value;
    use crate::slice::dungeon_items::{GROUPS, MAP_OK};
    use crate::slice::generate::{generate_data, prepare, GenOpts, Generated, Prep};
    use std::collections::BTreeMap as BM;

    fn on(mode: &str) -> St {
        let mut s: St = with(&[("shuffle_mapcompass", mode)]);
        s.set(SETTING, Value::Bool(true)).unwrap();
        s
    }

    fn compasses(d: &Data, g: &Generated) -> BM<String, usize> {
        let mut out: BM<String, usize> = BM::new();
        for i in g.seed_file.placements.values().filter(|i| d.item(i).is_some_and(|x| x.kind == KIND)) {
            *out.entry(i.clone()).or_insert(0) += 1;
        }
        out
    }

    #[test]
    fn the_setting_is_off_by_default_with_its_number_and_words() {
        let s: St = St::default();
        assert!(!s.flag(SETTING).unwrap());
        assert_eq!(NUM, 795);
        assert_eq!(setting().tip, TIP);
        let d: Data = Data::load().unwrap();
        let p: Prep = prepare(&d, &s, "off items", &[]).unwrap();
        assert!(REGIONS.iter().all(|(n, _)| p.w.item(n).is_none()));
        let q: Prep = prepare(&d, &on("dungeon"), "on items", &[]).unwrap();
        assert!(REGIONS.iter().all(|(n, _)| q.w.item(n).is_some_and(|i| !q.w.items.adv[i])));
    }

    #[test]
    fn every_mode_places_its_sixteen_compasses_where_it_says() {
        let d: Data = Data::load().unwrap();
        let names: Vec<&str> = pool_items(&d);
        assert_eq!(names.len(), 16);
        assert_eq!(MAP_OK.len(), 7);
        for m in MAP_OK {
            let s: St = on(m);
            for k in 0..3 {
                let seed: String = format!("compasses {m} {k}");
                let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap_or_else(|e| panic!("{seed}: {e}"));
                let plain: Generated = generate_data(&d, &with(&[("shuffle_mapcompass", m)]), &seed, &GenOpts::default()).unwrap();
                assert_eq!(g.seed_file.placements.len(), plain.seed_file.placements.len(), "{seed}");
                let have: BM<String, usize> = compasses(&d, &g);
                let start: bool = matches!(m, "remove" | "startwith");
                for n in &names {
                    let want: usize = if start { 0 } else if is_region(n) || m == "vanilla" { 1 } else { 2 };
                    assert_eq!(have.get(*n).copied().unwrap_or(0), want, "{seed}: {n}");
                }
                assert_eq!(have.values().sum::<usize>(), compasses(&d, &plain).values().sum::<usize>() + if start { 0 } else { 16 }, "{seed}");
                let pr: Prep = prepare(&d, &s, &seed, &[]).unwrap();
                for (loc, item) in &g.seed_file.placements {
                    let Some(i) = d.item(item).filter(|i| i.kind == KIND) else { continue };
                    let l: LocId = pr.w.loc(loc).unwrap();
                    let here: Option<&str> = pr.w.regions[pr.w.locs[l].region].dungeon.as_deref();
                    match (m, i.dungeon.as_deref()) {
                        ("dungeon", Some(x)) => assert_eq!(here, Some(x), "{seed}: {item} at {loc}"),
                        ("any_dungeon", Some(_)) => assert!(here.is_some(), "{seed}: {item} at {loc}"),
                        ("regional", x) => {
                            let home: Option<&str> = region_of(item).or_else(|| x.and_then(crate::dungeon_grant::struct_of).and_then(group));
                            assert!(home.is_some());
                            assert!(x.is_some() && here == x || area_group(&d, loc) == home, "{seed}: {item} at {loc}");
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn lake_hylia_and_lon_lon_ranch_join_a_region_for_compasses_only() {
        let d: Data = Data::load().unwrap();
        assert_eq!((folder_group("LakeHylia"), folder_group("LonLonRanch")), (Some("water"), Some("castle")));
        assert_eq!((group("LakeHylia"), group("LonLonRanch")), (None, None));
        for (_, g) in REGIONS {
            assert!(GROUPS.iter().any(|(x, _)| *x == g), "{g}");
        }
        let p: Plan = crate::slice::support::plan(&on("regional")).unwrap();
        let q: Plan = crate::slice::support::plan(&with(&[("shuffle_mapcompass", "regional")])).unwrap();
        let lake: &str = "LH Underwater Item";
        let ranch: &str = "LLR Talons Chickens";
        for (item, loc, map) in [("Compass (Water Temple)", lake, "Map (Water Temple)"), ("Compass (Water)", lake, "Map (Ice Cavern)"), ("Compass (Central Hyrule)", ranch, "Boss Key (Ganons Castle)")] {
            assert!(near(&d, &p, d.item(item).unwrap(), loc), "{item} at {loc}");
            assert!(!near(&d, &q, d.item(item).unwrap(), loc), "{item} at {loc}");
            assert!(!near(&d, &p, d.item(map).unwrap(), loc), "{map} at {loc}");
        }
        assert!(!near(&d, &p, d.item("Compass (Forest)").unwrap(), lake));
    }

    #[test]
    fn a_pool_without_room_for_the_compasses_says_so() {
        let d: Data = Data::load().unwrap();
        let mut s: St = on("dungeon");
        s.set("shuffle_chests", Value::s("off")).unwrap();
        let e: String = generate_data(&d, &s, "no room", &GenOpts::default()).err().unwrap().to_string();
        assert!(e.contains(TITLE), "{e}");
    }

    #[test]
    fn no_compass_is_major_valuable_or_on_the_way_of_the_hero() {
        let d: Data = Data::load().unwrap();
        let c: crate::chest_size::Ctx = crate::chest_size::Ctx::default();
        for n in pool_items(&d) {
            let i: &Item = d.item(n).unwrap();
            assert!(!i.adv, "{n}");
            for at in ["Kokiri Forest", "the Water Temple", "Lake Hylia", "the Market"] {
                assert!(!crate::chest_size::major(i, at, &c), "{n} at {at}");
                assert!(!mix::valuable(&d, n, at) && !mix::leads(&d, n, at), "{n} at {at}");
            }
        }
    }

    #[test]
    fn swapping_each_added_compass_for_junk_leaves_the_hero_and_foolish_areas() {
        let d: Data = Data::load().unwrap();
        let mut fools: usize = 0;
        for k in 0..3 {
            let g: Generated = generate_data(&d, &on("keysanity"), &format!("fool {k}"), &GenOpts::default()).unwrap();
            let with_them: mix::Areas = mix::areas(&d, &g.seed_file);
            let mut bare: crate::settings::seed::SeedFile = g.seed_file.clone();
            let mut n: usize = 0;
            for i in bare.placements.values_mut().filter(|i| d.item(i).is_some_and(|x| x.kind == KIND)) {
                *i = "Rupee (1)".to_string();
                n += 1;
            }
            assert_eq!(n, 26);
            assert_eq!(with_them, mix::areas(&d, &bare), "fool {k}");
            assert!(!with_them.hero.is_empty());
            fools += with_them.fool.len();
        }
        assert!(fools > 0);
    }

    fn with(pairs: &[(&str, &str)]) -> St {
        let mut s: St = St::default();
        for (k, v) in pairs {
            s.set(k, Value::s(v)).unwrap();
        }
        s
    }

    fn digest(t: &str) -> u64 {
        t.bytes().fold(0xCBF2_9CE4_8422_2325, |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3))
    }

    fn whole(g: &Generated) -> String {
        let text: String = format!("{:?}\n{}\n{:?}\n{:?}", g.seed_file.placements, g.report, g.spoiler, g.spheres);
        format!("{} {:016x}", g.seed_file.placements.len(), digest(&text))
    }

    #[test]
    fn seeds_with_the_setting_off_match_the_code_before_it() {
        let d: Data = Data::load().unwrap();
        let mut cases: Vec<(String, St)> = MAP_OK.iter().map(|m| (format!("compasses off {m}"), with(&[("shuffle_mapcompass", m)]))).collect();
        cases.push(("compasses off all regional".to_string(), with(&[("shuffle_mapcompass", "regional"), ("shuffle_bosskeys", "regional"), ("shuffle_ganon_bosskey", "regional")])));
        let mut got: BM<String, String> = BM::new();
        for (seed, s) in cases {
            let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap();
            got.insert(seed, whole(&g));
        }
        crate::slice::pins::verify("progressive_compasses_off", &got);
    }

    #[test]
    fn early_sphere_fill_places_compasses_at_or_before_their_area_sphere_when_room_exists() {
        let d: Data = Data::load().unwrap();
        let mut checked: usize = 0;
        for m in ["keysanity", "regional", "vanilla"] {
            let s: St = on(m);
            for k in 0..3 {
                let seed: String = format!("early sphere {m} {k}");
                let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap();
                let pr: Prep = prepare(&d, &s, &seed, &[]).unwrap();
                let mut placed: Placement = pr.base.clone();
                for (loc, item) in &g.seed_file.placements {
                    if let (Some(l), Some(it)) = (pr.w.loc(loc), pr.w.item(item)) {
                        placed.put(l, it);
                    }
                }
                let sp: Spoiler = playthrough(&pr.w, &placed).unwrap();
                for row in &sp.spheres {
                    for &(_, it) in row {
                        let name: &str = &pr.w.items.names[it];
                        assert!(d.item(name).is_none_or(|i| i.kind != KIND), "{seed}: {name} entered playthrough");
                    }
                }
                let avail: Vec<Option<usize>> = reach_spheres(&pr.w, &pr.pk.free, &placed, &sp);
                let mut dun_sphere: BM<&str, usize> = BM::new();
                let mut grp_sphere: BM<&str, usize> = BM::new();
                for (idx, row) in sp.spheres.iter().enumerate() {
                    for &(l, _) in row {
                        if let Some(dun) = pr.w.regions[pr.w.locs[l].region].dungeon.as_deref() {
                            dun_sphere.entry(dun).or_insert(idx);
                        } else if let Some(grp) = area_group(&d, &pr.w.locs[l].name) {
                            grp_sphere.entry(grp).or_insert(idx);
                        }
                    }
                }
                for &l in &pr.pk.free {
                    let Some(it) = placed.get(l) else { continue };
                    let Some(item) = d.item(&pr.w.items.names[it]).filter(|i| i.kind == KIND) else { continue };
                    let target: Option<usize> = if let Some(dun) = item.dungeon.as_deref() {
                        dun_sphere.get(dun).copied()
                    } else if let Some(grp) = region_of(&item.name) {
                        grp_sphere.get(grp).copied()
                    } else {
                        None
                    };
                    let Some(t) = target else { continue };
                    if m == "keysanity" && avail[l].is_none_or(|x| x > t) {
                        let missed: bool = pr.pk.free.iter().copied().any(|cand| {
                            cand != l
                                && !pr.p.excluded.contains(&pr.w.locs[cand].name)
                                && avail[cand].is_some_and(|x| x <= t)
                                && placed.get(cand).is_some_and(|other| {
                                    swappable_junk(&d, &pr.w, &pr.p, other)
                                        && crate::slice::generate::allowed(&d, &pr.w, &pr.p, it, cand)
                                        && crate::slice::generate::allowed(&d, &pr.w, &pr.p, other, l)
                                })
                        });
                        assert!(!missed, "{seed}: {} at {} sphere {:?} > target {t} with open early slot", item.name, pr.w.locs[l].name, avail[l]);
                    }
                    if avail[l].is_some_and(|x| x <= t) {
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 20);
    }

    #[test]
    fn early_sphere_fill_falls_back_cleanly_when_early_spheres_are_full() {
        let d: Data = Data::load().unwrap();
        let s: St = on("dungeon");
        let seed: String = "early sphere full fallback".to_string();
        let pr: Prep = prepare(&d, &s, &seed, &[]).unwrap();
        let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap();
        let mut placed: Placement = pr.base.clone();
        for (loc, item) in &g.seed_file.placements {
            if let (Some(l), Some(it)) = (pr.w.loc(loc), pr.w.item(item)) {
                placed.put(l, it);
            }
        }
        let before: Placement = placed.clone();
        let mut rng: Rng = Rng::from_text("fallback test");
        place_early(&d, &pr.w, &pr.p, &pr.pk.free, &pr.pk.free, &|_, _| true, &mut placed, &mut rng);
        assert_eq!(placed.item, before.item);
    }
}
