use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::search::Search;
use crate::settings::{Setting, Settings as St};
use crate::slice::data::{Data, Item};
use crate::slice::dungeon_items::group;
use crate::slice::support::{Keep, Plan};
use crate::spoiler::{playthrough, Spoiler};
use crate::world::{LocId, Placement, World};

pub const SETTING: &str = "map_compass_behavior";
pub const VANILLA: &str = "vanilla";
pub const ENHANCED: &str = "enhanced";
pub const NUM: u16 = 795;
pub const LOGIC: &str = "ootrr_enhanced_maps";
pub const TITLE: &str = "Map & Compass Behavior";
pub const TIP: &str = "What Maps and Compasses do, and whether the overworld has them too.";
pub const VANILLA_TIP: &str = "They work as in the original game, in dungeons only.";
pub const ENHANCED_TIP: &str = "Adds a Map and a Compass for each of 6 overworld regions.\n\nA region's Map clears its fog and turns on its minimap.\n\nA Compass shows if an area has treasure you can reach now, and how many checks remain.\n\nWith both, every remaining check is marked on the map.";

pub struct AreaItem {
    pub item: &'static str,
    pub map: bool,
    pub group: &'static str,
    pub tag: &'static str,
    pub flag: &'static str,
    pub place: &'static str,
    pub visits: &'static [&'static str],
}

impl AreaItem {
    pub fn kind(&self) -> &'static str {
        if self.map { "Map" } else { "Compass" }
    }

    pub fn actor(&self) -> &'static str {
        if self.map { "Item_Dungeon_Map" } else { "Item_Dungeon_Compass" }
    }

    pub fn sets(&self) -> Vec<String> {
        std::iter::once(self.flag.to_string()).chain(self.visits.iter().map(|v| visit_flag(v))).collect()
    }
}

const FOREST: &[&str] = &["KokiriForest", "LostWood", "SacredForestMeadow"];
const MOUNTAIN: &[&str] = &["DeathMountainTrail", "DeathMountainCrater", "GoronCity"];
const WATER: &[&str] = &["ZoraRiver", "ZoraDomain", "ZoraFountain", "LakeHylia"];
const KAKARIKO: &[&str] = &["KakarikoVillage", "Graveyard"];
const GERUDO: &[&str] = &["GerudoValley", "GerudoFortress", "HountedWasteland", "DesertColossus"];
const CASTLE: &[&str] = &["HyruleField", "LonLonRanch", "IngoRanch", "Market", "HyruleCastle"];

const fn compass(item: &'static str, group: &'static str, tag: &'static str, flag: &'static str, place: &'static str) -> AreaItem {
    AreaItem { item, map: false, group, tag, flag, place, visits: &[] }
}

const fn map(item: &'static str, group: &'static str, tag: &'static str, flag: &'static str, place: &'static str, visits: &'static [&'static str]) -> AreaItem {
    AreaItem { item, map: true, group, tag, flag, place, visits }
}

pub const AREAS: [AreaItem; 12] = [
    map("Map (Forest)", "forest", "Map_Forest", "Ootrr_AreaMap_Forest", "the Forest", FOREST),
    map("Map (Death Mountain)", "mountain", "Map_Mountain", "Ootrr_AreaMap_Mountain", "Death Mountain", MOUNTAIN),
    map("Map (Water)", "water", "Map_Water", "Ootrr_AreaMap_Water", "the Water region", WATER),
    map("Map (Kakariko)", "kakariko", "Map_Kakariko", "Ootrr_AreaMap_Kakariko", "Kakariko", KAKARIKO),
    map("Map (Gerudo)", "gerudo", "Map_Gerudo", "Ootrr_AreaMap_Gerudo", "the Gerudo region", GERUDO),
    map("Map (Central Hyrule)", "castle", "Map_Castle", "Ootrr_AreaMap_Castle", "Central Hyrule", CASTLE),
    compass("Compass (Forest)", "forest", "Compass_Forest", "Ootrr_AreaCompass_Forest", "the Forest"),
    compass("Compass (Death Mountain)", "mountain", "Compass_Mountain", "Ootrr_AreaCompass_Mountain", "Death Mountain"),
    compass("Compass (Water)", "water", "Compass_Water", "Ootrr_AreaCompass_Water", "the Water region"),
    compass("Compass (Kakariko)", "kakariko", "Compass_Kakariko", "Ootrr_AreaCompass_Kakariko", "Kakariko"),
    compass("Compass (Gerudo)", "gerudo", "Compass_Gerudo", "Ootrr_AreaCompass_Gerudo", "the Gerudo region"),
    compass("Compass (Central Hyrule)", "castle", "Compass_Castle", "Ootrr_AreaCompass_Castle", "Central Hyrule"),
];

pub const EXTRA: [(&str, &str); 2] = [("LakeHylia", "water"), ("LonLonRanch", "castle")];
const OUTSIDE_GANON: &str = "the area outside Ganon's Castle";

pub fn visit_flag(folder: &str) -> String {
    format!("{}.{folder}", crate::map_tracker::menu::VISIT)
}

pub fn area_of_item(item: &str) -> Option<&'static AreaItem> {
    AREAS.iter().find(|a| a.item == item)
}

pub fn area_of_tag(tag: &str) -> Option<&'static AreaItem> {
    AREAS.iter().find(|a| a.tag == tag)
}

pub fn of_group(group: &str, map: bool) -> Option<&'static AreaItem> {
    AREAS.iter().find(|a| a.group == group && a.map == map)
}

pub fn start_flags(p: &Plan) -> Vec<(String, bool)> {
    if !p.compasses || p.keys.map != Keep::Start {
        return Vec::new();
    }
    AREAS.iter().flat_map(|a| a.visits).map(|v| (visit_flag(v), true)).collect()
}

pub fn setting() -> Setting {
    Setting::choice(NUM, SETTING, "keys", TITLE, VANILLA).tip(TIP).opt(VANILLA, "Vanilla", VANILLA_TIP).opt(ENHANCED, "Enhanced", ENHANCED_TIP)
}

pub fn read(s: &St, bad: &mut Vec<String>) -> bool {
    match s.text(SETTING) {
        Ok(v) => v == ENHANCED,
        Err(e) => {
            bad.push(e.to_string());
            false
        }
    }
}

pub fn wanted(over: &[(&str, &str)]) -> bool {
    over.iter().any(|(k, v)| *k == LOGIC && *v == "true")
}

pub fn ours(kind: &str) -> bool {
    matches!(kind, "Map" | "Compass")
}

pub fn region_of(item: &str) -> Option<&'static str> {
    area_of_item(item).map(|a| a.group)
}

pub fn is_region(item: &str) -> bool {
    area_of_item(item).is_some()
}

pub fn folder_group(folder: &str) -> Option<&'static str> {
    group(folder).or_else(|| EXTRA.iter().find(|(f, _)| *f == folder).map(|(_, g)| *g))
}

fn named_group(area: &str) -> Option<&'static str> {
    if area == OUTSIDE_GANON {
        return group(crate::slice::dungeon_items::GANON);
    }
    let pin: &str = crate::map_tracker::pin_of(area)?;
    let folders: &[&str] = crate::map_tracker::visits_of(pin).ok()?;
    folders.first().and_then(|f| folder_group(f))
}

pub fn area_group(d: &Data, loc: &str) -> Option<&'static str> {
    if let Some(c) = d.cat.by_name(loc) {
        return folder_group(&c.folder);
    }
    named_group(&crate::hints::area::area_of(d, loc)?)
}

pub fn dungeon_group(w: &World, dungeon: &str) -> Option<&'static str> {
    w.exits
        .iter()
        .filter(|e| w.regions[e.to].dungeon.as_deref() == Some(dungeon) && w.regions[e.from].dungeon.is_none())
        .find_map(|e| crate::hints::area::own(w, e.from).and_then(named_group))
}

pub fn home_group(d: &Data, w: &World, l: LocId) -> Option<&'static str> {
    match w.regions[w.locs[l].region].dungeon.as_deref() {
        Some(dungeon) => dungeon_group(w, dungeon),
        None => area_group(d, &w.locs[l].name),
    }
}

pub fn spot_ok(d: &Data, w: &World, p: &Plan, i: &Item, l: LocId) -> bool {
    let inside: bool = w.regions[w.locs[l].region].dungeon.is_some();
    p.compasses
        && match p.keys.map {
            Keep::Vanilla | Keep::Dungeon | Keep::Regional => region_of(&i.name).is_some_and(|g| home_group(d, w, l) == Some(g)),
            Keep::AnyDungeon => inside,
            Keep::Overworld => !inside,
            _ => true,
        }
}

pub fn add(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    if p.keys.map == Keep::Start {
        return Ok(Vec::new());
    }
    let spots: Vec<LocId> = crate::boss_souls::pool::spots(d, w, free, base);
    if spots.len() < AREAS.len() {
        return Err(E::Msg(format!(
            "{TITLE}: the pool holds {} junk items and the {} region Maps and Compasses need one each. Shuffle chests, freestanding items or more checks",
            spots.len(),
            AREAS.len()
        )));
    }
    let mut picked: Vec<(LocId, ItemId)> = Vec::new();
    for (a, l) in AREAS.iter().zip(spots) {
        let n: &str = a.item;
        let it: ItemId = w.item(n).ok_or_else(|| E::Msg(format!("{TITLE}: {n} is not a logic item")))?;
        let homes: usize = free.iter().filter(|x| crate::slice::generate::allowed(d, w, p, it, **x)).take(2).count();
        if homes < 2 {
            return Err(E::Msg(format!("{TITLE}: too few shuffled spots can hold {n}. Shuffle more chests, or let Maps and Compasses appear in more places")));
        }
        picked.push((l, it));
    }
    for (l, it) in &picked {
        base.put(*l, *it);
    }
    Ok(vec![format!("{TITLE}: {} low rupees or other junk items of the pool became region Maps and Compasses.", picked.len())])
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
    d.item(name).is_some_and(|i| !ours(&i.kind)) && d.family(name).is_none() && !crate::progression_places::progression(d, &p.places, name)
}

struct Firsts<'a> {
    dungeons: BM<&'a str, usize>,
    groups: BM<&'static str, usize>,
}

impl<'a> Firsts<'a> {
    fn new(d: &Data, w: &'a World, sp: &Spoiler) -> Firsts<'a> {
        let mut out: Firsts<'a> = Firsts { dungeons: BM::new(), groups: BM::new() };
        for (k, row) in sp.spheres.iter().enumerate() {
            for &(l, _) in row {
                if let Some(dungeon) = w.regions[w.locs[l].region].dungeon.as_deref() {
                    out.dungeons.entry(dungeon).or_insert(k);
                } else if let Some(g) = area_group(d, &w.locs[l].name) {
                    out.groups.entry(g).or_insert(k);
                }
            }
        }
        out
    }

    fn of(&self, i: &Item) -> Option<usize> {
        match i.dungeon.as_deref() {
            Some(x) => self.dungeons.get(x).copied(),
            None => region_of(&i.name).and_then(|g| self.groups.get(g).copied()),
        }
    }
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
    let firsts: Firsts = Firsts::new(d, w, &sp);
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
        let Some(t) = d.item(&w.items.names[it]).filter(|i| ours(&i.kind)).and_then(|i| firsts.of(i)) else {
            continue;
        };
        if avail[l].is_some_and(|s| s <= t) {
            claimed.insert(l);
        } else {
            moves.push((t, l, it));
        }
    }
    moves.sort_unstable_by_key(|&(t, l, _)| (t, l));
    for (target, cur, item) in moves {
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
            if !swappable_junk(d, w, p, other) || !ok(item, cand) || !ok(other, cur) {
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
            got.put(dest, item);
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
    use crate::slice::dungeon_items::{near, GROUPS, MAP_DUNGEONS, MAP_OK};
    use crate::slice::generate::{generate_data, prepare, GenOpts, Generated, Prep};

    fn with(pairs: &[(&str, &str)]) -> St {
        let mut s: St = St::default();
        for (k, v) in pairs {
            s.set(k, Value::s(v)).unwrap();
        }
        s
    }

    fn on(mode: &str) -> St {
        with(&[("shuffle_mapcompass", mode), (SETTING, ENHANCED)])
    }

    fn held(d: &Data, g: &Generated) -> BM<String, usize> {
        let mut out: BM<String, usize> = BM::new();
        for i in g.seed_file.placements.values().filter(|i| d.item(i).is_some_and(|x| ours(&x.kind))) {
            *out.entry(i.clone()).or_insert(0) += 1;
        }
        out
    }

    fn names(d: &Data) -> Vec<&str> {
        d.items.iter().filter(|i| ours(&i.kind) && (i.dungeon.is_some() || is_region(&i.name))).map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn the_setting_is_vanilla_by_default_with_its_number_and_words() {
        let s: St = St::default();
        assert_eq!(s.text(SETTING).unwrap(), VANILLA);
        assert_eq!((NUM, setting().tip.as_str()), (795, TIP));
        let d: Data = Data::load().unwrap();
        let p: Prep = prepare(&d, &s, "off items", &[]).unwrap();
        assert!(AREAS.iter().all(|a| p.w.item(a.item).is_none()));
        let q: Prep = prepare(&d, &on("dungeon"), "on items", &[]).unwrap();
        assert!(AREAS.iter().all(|a| q.w.item(a.item).is_some_and(|i| !q.w.items.adv[i])));
    }

    #[test]
    fn the_regions_cover_the_twenty_overworld_pins_and_never_a_dungeon() {
        let d: Data = Data::load().unwrap();
        assert!(AREAS.iter().all(|a| d.item(a.item).is_some_and(|i| i.kind == a.kind() && i.dungeon.is_none() && i.actor.is_none())));
        assert_eq!(names(&d).len(), 32);
        let listed: BS<&str> = AREAS.iter().flat_map(|a| a.visits).copied().collect();
        let mut pinned: BS<&str> = BS::new();
        let mut pins: usize = 0;
        for (_, pin) in crate::map_tracker::PINS {
            let v: &[&str] = crate::map_tracker::visits_of(pin).unwrap();
            if MAP_DUNGEONS.contains(&v[0]) {
                continue;
            }
            pins += 1;
            pinned.extend(v);
        }
        assert_eq!(pins, 20);
        assert_eq!(listed, pinned);
        assert!(!listed.contains("GanonCastle") && !listed.contains("InsideGanonCastle"));
        for a in &AREAS {
            assert_eq!(a.visits.is_empty(), !a.map, "{}", a.item);
            assert!(GROUPS.iter().any(|(g, _)| *g == a.group), "{}", a.item);
            for v in a.visits.iter().filter(|v| **v != "IngoRanch") {
                assert_eq!(folder_group(v), Some(a.group), "{v}");
            }
        }
    }

    #[test]
    fn start_with_clears_the_overworld_fog_and_no_other_choice_does() {
        for m in MAP_OK {
            let p: Plan = crate::slice::support::plan(&on(m)).unwrap();
            let off: Plan = crate::slice::support::plan(&with(&[("shuffle_mapcompass", m)])).unwrap();
            let seen: Vec<(String, bool)> = p.start_flags().into_iter().filter(|(f, _)| f.starts_with("IsVisitLocation.")).collect();
            assert!(off.start_flags().iter().all(|(f, _)| !f.starts_with("IsVisitLocation.")), "{m}");
            assert_eq!(seen.len(), if p.keys.map == Keep::Start { 21 } else { 0 }, "{m}");
            assert_eq!(p.keys.map == Keep::Start, matches!(m, "remove" | "startwith"), "{m}");
        }
    }

    #[test]
    fn every_dungeon_sits_in_the_region_of_its_own_doors_in_the_plain_world() {
        let d: Data = Data::load().unwrap();
        let p: Prep = prepare(&d, &on("dungeon"), "plain doors", &[]).unwrap();
        let mut n: usize = 0;
        for dungeon in p.w.regions.iter().filter_map(|r| r.dungeon.as_deref()).collect::<BS<&str>>() {
            let want: Option<&str> = crate::dungeon_grant::struct_of(dungeon).and_then(group);
            if want.is_some() {
                assert_eq!(dungeon_group(&p.w, dungeon), want, "{dungeon}");
                n += 1;
            }
        }
        assert!(n >= 12, "{n}");
    }

    fn check(d: &Data, w: &World, m: &str, loc: &str, item: &str, seed: &str) {
        let i: &Item = d.item(item).unwrap();
        let l: LocId = w.loc(loc).unwrap();
        let here: Option<&str> = w.regions[w.locs[l].region].dungeon.as_deref();
        let at: String = format!("{seed}: {item} at {loc}");
        match (m, i.dungeon.as_deref()) {
            ("dungeon" | "vanilla", Some(x)) => assert_eq!(here, Some(x), "{at}"),
            ("dungeon" | "vanilla" | "regional", None) => assert_eq!(home_group(d, w, l), region_of(item), "{at}"),
            ("any_dungeon", _) => assert!(here.is_some(), "{at}"),
            ("regional", Some(x)) => {
                let home: Option<&str> = crate::dungeon_grant::struct_of(x).and_then(group);
                assert!(home.is_some() && (here == Some(x) || area_group(d, loc) == home), "{at}");
            }
            _ => {}
        }
    }

    #[test]
    fn every_mode_places_one_of_each_where_it_says() {
        let d: Data = Data::load().unwrap();
        for m in MAP_OK {
            let s: St = on(m);
            for k in 0..3 {
                let seed: String = format!("enhanced {m} {k}");
                let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap_or_else(|e| panic!("{seed}: {e}"));
                let plain: Generated = generate_data(&d, &with(&[("shuffle_mapcompass", m)]), &seed, &GenOpts::default()).unwrap();
                assert_eq!(g.seed_file.placements.len(), plain.seed_file.placements.len(), "{seed}");
                let have: BM<String, usize> = held(&d, &g);
                let start: bool = matches!(m, "remove" | "startwith");
                for n in names(&d) {
                    let want: usize = usize::from(!start && (is_region(n) || m != "vanilla"));
                    assert_eq!(have.get(n).copied().unwrap_or(0), want, "{seed}: {n}");
                }
                let pr: Prep = prepare(&d, &s, &seed, &[]).unwrap();
                for (loc, item) in g.seed_file.placements.iter().filter(|(_, i)| have.contains_key(*i)) {
                    check(&d, &pr.w, m, loc, item, &seed);
                }
            }
        }
    }

    #[test]
    fn own_area_follows_a_shuffled_dungeon_to_the_region_it_sits_in() {
        let d: Data = Data::load().unwrap();
        let mut s: St = on("dungeon");
        s.set(crate::entr::mode::SETTING, Value::s("dungeons")).unwrap();
        let mut moved: usize = 0;
        let mut inside: usize = 0;
        for k in 0..8 {
            let seed: String = format!("enhanced doors {k}");
            let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap_or_else(|e| panic!("{seed}: {e}"));
            let (w, _): (World, _) = crate::slice::starts::rebuild(&d, &g.seed_file).unwrap();
            for dungeon in MAP_DUNGEONS {
                let named: Option<&str> = w.regions.iter().filter_map(|r| r.dungeon.as_deref()).find(|x| crate::dungeon_grant::struct_of(x) == Some(dungeon));
                let sits: Option<&str> = named.and_then(|x| dungeon_group(&w, x));
                assert!(sits.is_some(), "{seed}: {dungeon}");
                moved += usize::from(sits != group(dungeon));
            }
            for (loc, item) in g.seed_file.placements.iter().filter(|(_, i)| d.item(i).is_some_and(|x| ours(&x.kind))) {
                check(&d, &w, "dungeon", loc, item, &seed);
                inside += usize::from(is_region(item) && w.regions[w.locs[w.loc(loc).unwrap()].region].dungeon.is_some());
            }
        }
        assert!(moved > 0 && inside > 0, "moved {moved} inside {inside}");
    }

    #[test]
    fn lake_hylia_and_lon_lon_ranch_join_a_region_only_when_enhanced() {
        let d: Data = Data::load().unwrap();
        assert_eq!((folder_group("LakeHylia"), folder_group("LonLonRanch")), (Some("water"), Some("castle")));
        assert_eq!((group("LakeHylia"), group("LonLonRanch")), (None, None));
        let p: Plan = crate::slice::support::plan(&on("regional")).unwrap();
        let q: Plan = crate::slice::support::plan(&with(&[("shuffle_mapcompass", "regional")])).unwrap();
        for item in ["Compass (Water Temple)", "Map (Water Temple)"] {
            assert!(near(&d, &p, d.item(item).unwrap(), "LH Underwater Item"), "{item}");
            assert!(!near(&d, &q, d.item(item).unwrap(), "LH Underwater Item"), "{item}");
        }
        assert!(!near(&d, &p, d.item("Boss Key (Ganons Castle)").unwrap(), "LLR Talons Chickens"));
    }

    #[test]
    fn a_pool_without_room_for_the_region_items_says_so() {
        let d: Data = Data::load().unwrap();
        let mut s: St = on("dungeon");
        s.set("shuffle_chests", Value::s("off")).unwrap();
        let e: String = generate_data(&d, &s, "no room", &GenOpts::default()).err().unwrap().to_string();
        assert!(e.contains(TITLE), "{e}");
    }

    #[test]
    fn no_map_or_compass_is_major_valuable_or_on_the_way_of_the_hero() {
        let d: Data = Data::load().unwrap();
        let c: crate::chest_size::Ctx = crate::chest_size::Ctx::default();
        for n in names(&d) {
            let i: &Item = d.item(n).unwrap();
            assert!(!i.adv, "{n}");
            for at in ["Kokiri Forest", "the Water Temple", "Lake Hylia", "the Market"] {
                assert!(!crate::chest_size::major(i, at, &c), "{n} at {at}");
                assert!(!mix::valuable(&d, n, at) && !mix::leads(&d, n, at), "{n} at {at}");
            }
        }
    }

    #[test]
    fn swapping_every_map_and_compass_for_junk_leaves_the_hero_and_foolish_areas() {
        let d: Data = Data::load().unwrap();
        let mut fools: usize = 0;
        for k in 0..3 {
            let g: Generated = generate_data(&d, &on("keysanity"), &format!("fool {k}"), &GenOpts::default()).unwrap();
            let with_them: mix::Areas = mix::areas(&d, &g.seed_file);
            let mut bare: crate::settings::seed::SeedFile = g.seed_file.clone();
            let mut n: usize = 0;
            for i in bare.placements.values_mut().filter(|i| d.item(i).is_some_and(|x| ours(&x.kind))) {
                *i = "Rupee (1)".to_string();
                n += 1;
            }
            assert_eq!(n, 32);
            assert_eq!(with_them, mix::areas(&d, &bare), "fool {k}");
            assert!(!with_them.hero.is_empty());
            fools += with_them.fool.len();
        }
        assert!(fools > 0);
    }

    fn digest(t: &str) -> u64 {
        t.bytes().fold(0xCBF2_9CE4_8422_2325, |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3))
    }

    fn whole(g: &Generated) -> String {
        let text: String = format!("{:?}\n{}\n{:?}\n{:?}", g.seed_file.placements, g.report, g.spoiler, g.spheres);
        format!("{} {:016x}", g.seed_file.placements.len(), digest(&text))
    }

    #[test]
    fn seeds_on_vanilla_match_the_code_before_it() {
        let d: Data = Data::load().unwrap();
        let mut cases: Vec<(String, St)> = MAP_OK.iter().map(|m| (format!("compasses off {m}"), with(&[("shuffle_mapcompass", m)]))).collect();
        cases.push(("compasses off all regional".to_string(), with(&[("shuffle_mapcompass", "regional"), ("shuffle_bosskeys", "regional"), ("shuffle_ganon_bosskey", "regional")])));
        let mut got: BM<String, String> = BM::new();
        for (seed, s) in cases {
            let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap();
            got.insert(seed, whole(&g));
        }
        crate::slice::pins::verify("map_compass_behavior_vanilla", &got);
    }

    fn placed_of(pr: &Prep, g: &Generated) -> Placement {
        let mut placed: Placement = pr.base.clone();
        for (loc, item) in &g.seed_file.placements {
            if let (Some(l), Some(it)) = (pr.w.loc(loc), pr.w.item(item)) {
                placed.put(l, it);
            }
        }
        placed
    }

    #[test]
    fn early_sphere_fill_places_them_at_or_before_their_area_sphere_when_room_exists() {
        let d: Data = Data::load().unwrap();
        let mut checked: usize = 0;
        for m in ["keysanity", "regional", "vanilla"] {
            let s: St = on(m);
            for k in 0..3 {
                let seed: String = format!("early sphere {m} {k}");
                let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap();
                let pr: Prep = prepare(&d, &s, &seed, &[]).unwrap();
                let placed: Placement = placed_of(&pr, &g);
                let sp: Spoiler = playthrough(&pr.w, &placed).unwrap();
                for &(_, it) in sp.spheres.iter().flatten() {
                    let name: &str = &pr.w.items.names[it];
                    assert!(d.item(name).is_none_or(|i| !ours(&i.kind)), "{seed}: {name} entered playthrough");
                }
                let avail: Vec<Option<usize>> = reach_spheres(&pr.w, &pr.pk.free, &placed, &sp);
                let firsts: Firsts = Firsts::new(&d, &pr.w, &sp);
                for &l in &pr.pk.free {
                    let Some(it) = placed.get(l) else { continue };
                    let Some(t) = d.item(&pr.w.items.names[it]).filter(|i| ours(&i.kind)).and_then(|i| firsts.of(i)) else { continue };
                    if avail[l].is_some_and(|x| x <= t) {
                        checked += 1;
                    } else if m == "keysanity" {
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
                        assert!(!missed, "{seed}: {} at {} could come earlier", pr.w.items.names[it], pr.w.locs[l].name);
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
        let seed: &str = "early sphere full fallback";
        let pr: Prep = prepare(&d, &s, seed, &[]).unwrap();
        let g: Generated = generate_data(&d, &s, seed, &GenOpts::default()).unwrap();
        let mut placed: Placement = placed_of(&pr, &g);
        let before: Placement = placed.clone();
        let mut rng: Rng = Rng::from_text("fallback test");
        place_early(&d, &pr.w, &pr.p, &pr.pk.free, &pr.pk.free, &|_, _| true, &mut placed, &mut rng);
        assert_eq!(placed.item, before.item);
    }
}
