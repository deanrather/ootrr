use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};

use crate::ap::checks as ac;
use crate::ap::export::Detect as De;
use crate::boss_shuffle::BOSSES as ROOMS;
use crate::boss_souls::BOSSES as SOULED;
use crate::difficulty::enemy_bound as eb;
use crate::enemy_insanity::{check as ec, give as eg};
use crate::enemy_rando::data::{data as enemy_data, Data as Ed, Placement as Pl};
use crate::enemy_rando::plan::Pick as Pk;
use crate::enemy_souls::souls::{self as es, FLAG_PREFIX as FP};
use crate::enemy_souls::Mode as Sm;
use crate::error::{Error as E, Res};
use crate::hints::area as ha;
use crate::map_tracker::{pin_of, PINS};
use crate::pot_slice::data::Kind as Bk;
use crate::pot_slice::twin;
use crate::progression_places::box_of;
use crate::settings::seed::SeedFile as Sf;
use crate::slice::data::Data;
use crate::slice::enemy_rules as er;
use crate::slice::soul_rules as sr;
use crate::slice::support::Plan;
use crate::slice::{edit, silver, skull_names, skulls};
use crate::world::{Exit, LocId, RegionId, World};

pub const STAMP_HEAD: &str = "Ootrr_Chk.";
const WIND: &str = "Farores Wind Warp";
const BOSS_BOXES: [&str; 2] = ["rewards", "boss_hearts"];

pub const FLOW_FLAGS: [(&str, &str); 8] = [
    ("ZR Frogs Zeldas Lullaby", "MiniGame_FrogTenors_ZeldaLullaby"),
    ("ZR Frogs Eponas Song", "MiniGame_FrogTenors_EponaSong"),
    ("ZR Frogs Sarias Song", "MiniGame_FrogTenors_SariaSong"),
    ("ZR Frogs Suns Song", "MiniGame_FrogTenors_SunSong"),
    ("ZR Frogs Song of Time", "MiniGame_FrogTenors_TimeSong"),
    ("ZR Frogs Bug Game", "MiniGame_FrogTenors_InsectRepellent"),
    ("GC Medigoron", "HaveTalked_Special.Npc_Goron_Medigoron_Adult_Talk_Event26"),
    ("DMC Deku Scrub", "DeathMountain_Enemy_Scrub_Business_HeartPiece_01"),
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckFlag {
    Bool(String),
    IntPositive(String),
    Any(Vec<CheckFlag>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StampKind {
    Existing,
    ApCheck,
    WorldActor(u64),
    GoldSkulltula(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedCheck {
    pub loc: String,
    pub flag: CheckFlag,
    pub souls: Vec<String>,
    pub needs_stamp: StampKind,
}

pub struct Input<'a> {
    pub d: &'a Data,
    pub p: &'a Plan,
    pub w: &'a World,
    pub seed: &'a Sf,
    pub picks: &'a [Pk],
    pub untwinned: &'a BS<String>,
}

type Souls = BS<String>;

pub fn stamp_flag(h: u64) -> String {
    format!("{STAMP_HEAD}{h:016x}")
}

fn any(mut v: Vec<CheckFlag>, loc: &str) -> Res<CheckFlag> {
    match v.len() {
        0 => Err(E::Msg(format!("compass tracker: nothing shows when {loc} is collected"))),
        1 => Ok(v.remove(0)),
        _ => Ok(CheckFlag::Any(v)),
    }
}

fn stamped(h: Option<u64>, loc: &str, kind: fn(u64) -> StampKind) -> Res<(CheckFlag, StampKind)> {
    let h: u64 = h.ok_or_else(|| E::Msg(format!("compass tracker: {loc} has no placed actor to watch")))?;
    Ok((CheckFlag::Bool(stamp_flag(h)), kind(h)))
}

struct Flags<'a> {
    d: &'a Data,
    det: De,
    shared: BS<String>,
    untwinned: &'a BS<String>,
}

impl<'a> Flags<'a> {
    fn new(d: &'a Data, untwinned: &'a BS<String>) -> Res<Flags<'a>> {
        let det: De = De::load()?;
        let shared: BS<String> = det.shared(d)?;
        Ok(Flags { d, det, shared, untwinned })
    }

    fn of(&self, loc: &str) -> Res<(CheckFlag, StampKind)> {
        if let Some((_, f)) = FLOW_FLAGS.iter().find(|x| x.0 == loc) {
            return Ok((CheckFlag::Bool(f.to_string()), StampKind::Existing));
        }
        if let Some(f) = crate::flow_extra::cows::flag_of(loc) {
            return Ok((CheckFlag::Bool(f), StampKind::Existing));
        }
        if let Some(s) = crate::scrubs_b::book()?.by_location(loc) {
            return Ok((CheckFlag::Bool(s.flag.clone()), StampKind::Existing));
        }
        if ec::is_check(loc) {
            return Ok((any(ec::flags(loc)?.into_iter().map(CheckFlag::Bool).collect(), loc)?, StampKind::Existing));
        }
        if let Some(l) = self.d.pots.get(loc) {
            let low: Option<u64> = l.refs.iter().map(|r| r.hash).min();
            if self.untwinned.contains(loc) {
                return stamped(low, loc, StampKind::WorldActor);
            }
            return Ok((any(twin::flag_of(low.into_iter()).into_iter().map(CheckFlag::Bool).collect(), loc)?, StampKind::Existing));
        }
        if let Some(s) = crate::shops::table()?.slot(loc) {
            return Ok((any(s.counters.iter().cloned().map(CheckFlag::IntPositive).collect(), loc)?, StampKind::Existing));
        }
        if skulls::is_skull(self.d, loc) {
            return stamped(skull_names::hashes(self.d, loc).into_iter().min(), loc, StampKind::GoldSkulltula);
        }
        let (flags, keys): (BS<String>, BS<String>) = self.det.of(self.d, loc)?;
        let own: Vec<CheckFlag> = flags.into_iter().filter(|f| !self.shared.contains(f)).map(CheckFlag::Bool).collect();
        if !own.is_empty() {
            return Ok((any(own, loc)?, StampKind::Existing));
        }
        if ac::markable(self.d, loc) {
            return Ok((CheckFlag::Bool(ac::flag(loc)), StampKind::ApCheck));
        }
        let hung: &[u64] = silver::spot(loc).map_or(&[], |s| s.1);
        let low: Option<u64> = keys.iter().filter(|k| !self.shared.contains(*k)).filter_map(|k| k.parse::<u64>().ok()).chain(hung.iter().copied()).min();
        stamped(low, loc, StampKind::WorldActor)
    }
}

struct Gates {
    by_loc: HM<String, Souls>,
    by_region: Vec<Souls>,
}

fn reached(w: &World, locked: &[Souls], without: Option<&str>) -> BS<RegionId> {
    let mut todo: Vec<RegionId> = vec![w.root];
    let mut seen: BS<RegionId> = BS::from([w.root]);
    while let Some(r) = todo.pop() {
        if w.regions[r].name == WIND {
            continue;
        }
        for x in &w.regions[r].exits {
            let to: RegionId = w.exits[*x].to;
            let shut: bool = without.is_some_and(|f| locked[*x].contains(f));
            if !shut && seen.insert(to) {
                todo.push(to);
            }
        }
    }
    seen
}

fn mandatory(w: &World, asked: &[Souls]) -> Vec<Souls> {
    let area: Vec<Option<&'static str>> = ha::regions(w);
    let inner = |e: &Exit| area[e.from].is_some() && area[e.from] == area[e.to];
    let locked: Vec<Souls> = w.exits.iter().zip(asked).map(|(e, s)| if inner(e) { s.clone() } else { Souls::new() }).collect();
    let all: Souls = locked.iter().flatten().cloned().collect();
    let open: BS<RegionId> = reached(w, &locked, None);
    let mut out: Vec<Souls> = vec![Souls::new(); w.regions.len()];
    for f in all {
        let left: BS<RegionId> = reached(w, &locked, Some(&f));
        for r in open.difference(&left) {
            out[*r].insert(f.clone());
        }
    }
    out
}

fn gates(i: &Input, ed: &Ed, bound: &HM<String, Souls>) -> Res<Gates> {
    let active: Vec<u8> = i.p.difficulty.gate_list().into_iter().map(|g| g.id).collect();
    let mut by_loc: HM<String, Souls> = HM::new();
    let mut by_exit: HM<String, Souls> = HM::new();
    for t in er::terms_mode_for(i.picks, Some(&active), ed, i.p.enemy_souls_mode)? {
        let g = ed.gate(&t.gate).ok_or_else(|| E::Msg(format!("compass tracker: the gate {} is not in the enemy data", t.gate)))?;
        let need: Souls = er::watched(ed, g).iter().filter_map(|id| bound.get(id)).flatten().cloned().collect();
        if need.is_empty() {
            continue;
        }
        for l in t.locations {
            by_loc.entry(l).or_default().extend(need.iter().cloned());
        }
        for (a, b) in t.exits {
            by_exit.entry(format!("{a}{}{b}", er::ARROW)).or_default().extend(need.iter().cloned());
        }
    }
    if let Some(x) = by_exit.keys().find(|x| !i.w.exits.iter().any(|e| e.name == **x)) {
        return Err(E::Msg(format!("compass tracker: the logic has no way {x}")));
    }
    let locked: Vec<Souls> = i.w.exits.iter().map(|e| by_exit.get(&e.name).cloned().unwrap_or_default()).collect();
    Ok(Gates { by_loc, by_region: mandatory(i.w, &locked) })
}

fn token_flag(tok: &str) -> Res<String> {
    es::all().find(|b| es::region_token(b) == tok).map(|b| b.flag.to_string()).ok_or_else(|| E::Msg(format!("compass tracker: no soul is called {tok}")))
}

struct Bound<'a> {
    i: &'a Input<'a>,
    ed: &'static Ed,
    rows: HM<String, Souls>,
    gates: Gates,
}

impl<'a> Bound<'a> {
    fn new(i: &'a Input<'a>) -> Res<Bound<'a>> {
        let ed: &'static Ed = enemy_data()?;
        let rows: HM<String, Souls> = eb::bound_mode(ed, i.p.enemy_souls_mode, i.picks, &er::added(ed, i.picks))
            .into_iter()
            .map(|r| {
                let s: Souls = r.souls(ed).into_iter().map(|x| format!("{FP}{x}")).collect();
                (r.id, s)
            })
            .collect();
        let gates: Gates = gates(i, ed, &rows)?;
        Ok(Bound { i, ed, rows, gates })
    }

    fn flying(&self, loc: &str, need: &mut Souls) -> Res<()> {
        let mode: Sm = self.i.p.enemy_souls_mode;
        let Some(l) = self.i.d.pots.get(loc).filter(|l| mode.on() && Bk::of(&l.kind) == Some(Bk::Flying)) else {
            return Ok(());
        };
        if mode.regional() {
            let b = es::region_for_map(&l.folder).ok_or_else(|| E::Msg(format!("compass tracker: the flying pot {loc} in {} has no region soul", l.folder)))?;
            need.insert(b.flag.to_string());
            return Ok(());
        }
        match self.i.picks.iter().find(|k| k.from != k.to && l.refs.iter().any(|r| r.hash == k.hash)) {
            Some(k) => need.extend(self.rows.get(&k.id).cloned().unwrap_or_default()),
            None => {
                need.insert(format!("{FP}{}", sr::FLYING_POT));
            }
        }
        Ok(())
    }

    fn enemy(&self, loc: &str, need: &mut Souls) -> Res<()> {
        if !ec::is_check(loc) {
            return Ok(());
        }
        let ms: Vec<&Pl> = eg::members(self.ed, loc);
        let [m] = ms.as_slice() else {
            return Err(E::Msg(format!("compass tracker: {loc} is dropped by {} enemies instead of one", ms.len())));
        };
        need.extend(self.rows.get(&m.id).cloned().unwrap_or_default());
        Ok(())
    }

    fn of(&self, loc: &str, l: LocId) -> Res<Vec<String>> {
        let (p, w): (&Plan, &World) = (self.i.p, self.i.w);
        let region: RegionId = w.locs[l].region;
        let mut need: Souls = self.gates.by_region[region].clone();
        need.extend(self.gates.by_loc.get(loc).cloned().unwrap_or_default());
        if p.gold_souls && skulls::is_skull(self.i.d, loc) {
            need.insert(es::GOLD[0].flag.to_string());
        }
        if p.souls.dungeons()
            && BOSS_BOXES.contains(&box_of(self.i.d, loc)?)
            && let Some(r) = ROOMS.iter().find(|b| b.room == w.regions[region].name)
        {
            let b = SOULED.iter().find(|b| b.name == r.name).ok_or_else(|| E::Msg(format!("compass tracker: {} has no soul", r.name)))?;
            need.insert(b.flag.to_string());
        }
        let named: &[(&str, &str, &str)] = match p.enemy_souls_mode {
            Sm::Off => &[],
            Sm::Enemies => &sr::EXTRA_LOCS,
            Sm::Regional => &sr::REGIONAL_LOCS,
        };
        if let Some((_, _, tok)) = named.iter().find(|x| x.1 == loc) {
            need.insert(token_flag(tok)?);
        }
        self.flying(loc, &mut need)?;
        self.enemy(loc, &mut need)?;
        Ok(need.into_iter().collect())
    }
}

fn area_at(i: &Input, own: &BM<String, &'static str>, loc: &str) -> Option<String> {
    ha::area_in(i.d, i.seed, loc).or_else(|| own.get(loc).map(|a| a.to_string()))
}

pub fn plan_areas(i: &Input) -> Res<BM<&'static str, Vec<TrackedCheck>>> {
    let mut out: BM<&'static str, Vec<TrackedCheck>> = PINS.iter().map(|(_, pin)| (*pin, Vec::new())).collect();
    let skipped: Vec<&str> = edit::skipped_locations(i.p);
    let flags: Flags = Flags::new(i.d, i.untwinned)?;
    let bound: Bound = Bound::new(i)?;
    let own: BM<String, &'static str> = ha::atlas(i.w);
    for loc in i.seed.placements.keys().map(String::as_str) {
        let l: LocId = i.w.loc(loc).ok_or_else(|| E::Msg(format!("compass tracker: the logic does not know {loc}")))?;
        if skipped.contains(&loc) {
            continue;
        }
        let Some(pin) = area_at(i, &own, loc).and_then(|a| pin_of(&a)) else {
            continue;
        };
        let (flag, needs_stamp): (CheckFlag, StampKind) = flags.of(loc)?;
        let souls: Vec<String> = bound.of(loc, l)?;
        out.entry(pin).or_default().push(TrackedCheck { loc: loc.to_string(), flag, souls, needs_stamp });
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::settings::model::Value as V;
    use crate::settings::Settings as St;
    use crate::slice::generate::{plan_picks, prepare, Prep};

    const UNPINNED: [&str; 4] = ["the Temple of Time", "the area outside Ganon's Castle", "the Gerudo Training Ground", "Ganon's Castle"];
    const SANITIES: [&str; 4] = ["shuffle_pots", "shuffle_crates", "shuffle_grass", crate::enemy_insanity::plan::SETTING];

    pub(crate) struct Made {
        d: Data,
        pr: Prep,
        seed: Sf,
        picks: Vec<Pk>,
    }

    pub(crate) fn made(sets: &[(&str, V)]) -> Made {
        let d: Data = Data::load().unwrap();
        let mut s: St = St::default();
        for (k, v) in sets {
            s.set(k, v.clone()).unwrap();
        }
        let pr: Prep = prepare(&d, &s, "compass", &[]).unwrap();
        let placed: BM<String, String> = pr.pk.free.iter().map(|l| (pr.w.locs[*l].name.clone(), pr.w.items.names[pr.base.get(*l).unwrap()].clone())).collect();
        let mut seed: Sf = Sf::new("compass", &s, "game", placed).unwrap();
        seed.entrances.extend(pr.bosses.iter().flat_map(|x| x.to_map()));
        seed.entrances.extend(pr.grottos.iter().flat_map(|x| x.to_map()));
        let picks: Vec<Pk> = plan_picks(&pr.p, "compass", &[]).unwrap();
        Made { d, pr, seed, picks }
    }

    impl Made {
        pub(crate) fn data(&self) -> &Data {
            self.pr.owned.as_ref().unwrap_or(&self.d)
        }

        pub(crate) fn plan(&self, untwinned: &BS<String>) -> BM<&'static str, Vec<TrackedCheck>> {
            plan_areas(&Input { d: self.data(), p: &self.pr.p, w: &self.pr.w, seed: &self.seed, picks: &self.picks, untwinned }).unwrap()
        }

        pub(crate) fn prep(&self) -> &Prep {
            &self.pr
        }

        fn area(&self, loc: &str) -> Option<String> {
            let none: BS<String> = BS::new();
            let i: Input = Input { d: self.data(), p: &self.pr.p, w: &self.pr.w, seed: &self.seed, picks: &self.picks, untwinned: &none };
            area_at(&i, &ha::atlas(&self.pr.w), loc)
        }

        fn flat(&self) -> BM<String, (&'static str, TrackedCheck)> {
            self.plan(&BS::new()).into_iter().flat_map(|(pin, v)| v.into_iter().map(move |c| (c.loc.clone(), (pin, c)))).collect()
        }
    }

    pub(crate) fn wide() -> Vec<(&'static str, V)> {
        let mut v: Vec<(&'static str, V)> = SANITIES.iter().map(|k| (*k, V::s("all"))).collect();
        v.push(("shuffle_rewards", V::s("supported")));
        v.push(("shuffle_rocks", V::s("all")));
        v.push(("shuffle_beehives", V::Bool(true)));
        v.push(("shuffle_cows", V::Bool(true)));
        v.push(("shuffle_merchants", V::s("all")));
        v.push(("shuffle_boss_hearts", V::Bool(true)));
        v.push(("shuffle_songs", V::s("anywhere")));
        v.push(("shuffle_dungeon_rewards", V::s("anywhere")));
        v.push(("shuffle_skulltulas", V::s(skulls::ALL)));
        v.push((crate::qol::NAVI, V::s("everywhere")));
        v
    }

    fn ticked(off: &[&str]) -> V {
        V::Set(crate::progression_places::BOXES.iter().map(|b| b.0).filter(|b| !off.contains(b)).map(str::to_string).collect())
    }

    #[test]
    fn every_pinned_location_is_tracked_once_with_its_own_flag_and_the_four_unpinned_areas_are_left_out() {
        let m: Made = made(&wide());
        let all: BM<String, (&'static str, TrackedCheck)> = m.flat();
        assert_eq!(m.plan(&BS::new()).len(), PINS.len());
        let skipped: Vec<&str> = edit::skipped_locations(&m.pr.p);
        let mut left: BM<String, usize> = BM::new();
        for loc in m.seed.placements.keys() {
            let area: Option<String> = m.area(loc);
            let pin: Option<&str> = area.as_deref().and_then(pin_of);
            if skipped.contains(&loc.as_str()) {
                assert!(!all.contains_key(loc), "{loc}");
                continue;
            }
            assert_eq!(all.get(loc).map(|x| x.0), pin, "{loc}");
            if pin.is_none() {
                *left.entry(area.unwrap_or_else(|| format!("no area: {loc}"))).or_default() += 1;
            }
        }
        println!("COMPASS {} tracked, left out {left:?}", all.len());
        for a in UNPINNED {
            assert!(left.contains_key(a), "{a} holds no location in this seed");
        }
        assert!(left.keys().all(|a| UNPINNED.contains(&a.as_str()) || a == "no area: Links Pocket"), "{left:?}");
        let mut seen: BM<CheckFlag, &str> = BM::new();
        let mut kinds: BM<String, usize> = BM::new();
        for (loc, (_, c)) in &all {
            for f in match &c.flag {
                CheckFlag::Any(v) => v.clone(),
                f => vec![f.clone()],
            } {
                assert!(seen.get(&f).is_none(), "{loc} and {:?} share {f:?}", seen.get(&f));
                seen.insert(f.clone(), loc);
                let CheckFlag::Bool(n) = f else { continue };
                let head: &str = n.split('.').next().unwrap();
                *kinds.entry(format!("{head} {}", format!("{:?}", c.needs_stamp).split('(').next().unwrap())).or_default() += 1;
                assert!(n.len() <= 63, "{n}");
            }
        }
        println!("COMPASS {kinds:?}");
    }

    #[test]
    fn the_flag_of_each_kind_of_check_is_the_one_the_build_or_the_game_sets() {
        let d: Data = Data::load().unwrap();
        let none: BS<String> = BS::new();
        let f: Flags = Flags::new(&d, &none).unwrap();
        for (loc, flag) in FLOW_FLAGS {
            assert!(ac::NOT_A_GIVE.contains(&loc));
            assert_eq!(f.of(loc).unwrap(), (CheckFlag::Bool(flag.to_string()), StampKind::Existing));
        }
        assert_eq!(f.of("HC Malon Egg").unwrap(), (CheckFlag::Bool(ac::flag("HC Malon Egg")), StampKind::ApCheck));
        assert_eq!(f.of("Bottom of the Well Back Left Fake Wall Chest").unwrap(), (CheckFlag::Bool("IsTreasureBoxOpen.10905582354954996284".to_string()), StampKind::Existing));
        for loc in crate::flow_extra::cows::LOCS.iter().chain(&crate::flow_extra::cows::OTHER) {
            assert_eq!(f.of(loc).unwrap(), (CheckFlag::Bool(crate::flow_extra::cows::flag_of(loc).unwrap()), StampKind::Existing));
        }
        let sold: &str = "Bottom of the Well Business Scrub";
        let scrub: &crate::scrubs_b::Scrub = crate::scrubs_b::book().unwrap().by_location(sold).unwrap();
        assert_eq!(f.of(sold).unwrap(), (CheckFlag::Bool(scrub.flag.clone()), StampKind::Existing));
        let slot: &str = crate::shops::table().unwrap().names.iter().min().unwrap();
        let shop: (CheckFlag, StampKind) = f.of(slot).unwrap();
        assert!(matches!(&shop.0, CheckFlag::IntPositive(_) | CheckFlag::Any(_)), "{shop:?}");
        assert_eq!(shop.1, StampKind::Existing);
        let poh = d.cat.locs.iter().find(|l| l.kind == "heart").unwrap();
        let h: u64 = poh.refs.iter().map(|r| r.hash).min().unwrap();
        assert_eq!(f.of(&poh.name).unwrap(), (CheckFlag::Bool(stamp_flag(h)), StampKind::WorldActor(h)));
        let gs: u64 = skull_names::hashes(&d, "Bottom of the Well GS East Inner Room").into_iter().min().unwrap();
        assert_eq!(f.of("Bottom of the Well GS East Inner Room").unwrap(), (CheckFlag::Bool(stamp_flag(gs)), StampKind::GoldSkulltula(gs)));
        let pot = d.pots.locs.iter().find(|l| Bk::of(&l.kind) == Some(Bk::Pot)).unwrap();
        let low: u64 = pot.refs.iter().map(|r| r.hash).min().unwrap();
        assert_eq!(f.of(&pot.name).unwrap(), (CheckFlag::Bool(twin::flag_of([low].into_iter()).unwrap()), StampKind::Existing));
        let bare: BS<String> = BS::from([pot.name.clone()]);
        let g: Flags = Flags::new(&d, &bare).unwrap();
        assert_eq!(g.of(&pot.name).unwrap(), (CheckFlag::Bool(stamp_flag(low)), StampKind::WorldActor(low)));
    }

    #[test]
    fn feat_every_shuffled_location_counts_even_in_an_unticked_box_with_junk() {
        const OFF: [&str; 4] = ["pots", "grass", "crates", "loose"];
        let mut sets: Vec<(&str, V)> = wide();
        sets.push((crate::progression_places::SETTING, ticked(&OFF)));
        sets.push(("open_forest", V::s("open")));
        sets.push((crate::open_world::zelda::SKIP, V::Bool(true)));
        let mut m: Made = made(&sets);
        let mut shut: BM<&str, Vec<String>> = BM::new();
        for l in m.seed.placements.keys() {
            let b: &str = box_of(m.data(), l).unwrap();
            if let Some(b) = OFF.iter().find(|x| **x == b) {
                shut.entry(*b).or_default().push(l.clone());
            }
        }
        for l in shut.values().flatten() {
            m.seed.placements.insert(l.clone(), "Rupees (20)".to_string());
        }
        for l in crate::start_state::KAKARIKO_LOCATIONS {
            m.seed.placements.insert(l.to_string(), "Rupees (20)".to_string());
        }
        let all: BM<String, (&'static str, TrackedCheck)> = m.flat();
        for b in OFF {
            let pinned: Vec<&String> = shut[b].iter().filter(|l| m.area(l).as_deref().and_then(pin_of).is_some()).collect();
            println!("COMPASS {b}: {} pinned", pinned.len());
            assert!(!pinned.is_empty(), "{b}");
            assert!(pinned.iter().all(|l| all.contains_key(*l)), "{b}");
        }
        assert_eq!(edit::skipped_locations(&m.pr.p), crate::start_state::KAKARIKO_LOCATIONS);
        for l in crate::start_state::KAKARIKO_LOCATIONS {
            assert!(m.area(l).as_deref().and_then(pin_of).is_some(), "{l}");
            assert!(!all.contains_key(l), "{l} is given at the start");
        }
    }

    fn souled(regional: bool) -> Made {
        let mut sets: Vec<(&str, V)> = wide();
        sets.push((crate::difficulty::RANDOMIZER, V::s("random")));
        sets.push((crate::enemy_souls::SETTING, V::Bool(true)));
        sets.push((crate::enemy_souls::MODE_SETTING, V::s(if regional { crate::enemy_souls::MODE_REGIONAL } else { crate::enemy_souls::MODE_ENEMIES })));
        made(&sets)
    }

    fn drops(m: &Made) -> Vec<(TrackedCheck, Vec<&'static Pl>)> {
        let ed: &'static Ed = enemy_data().unwrap();
        m.flat().into_values().filter(|(_, c)| ec::is_check(&c.loc)).map(|(_, c)| (c.clone(), eg::members(ed, &c.loc))).collect()
    }

    #[test]
    fn an_enemy_drop_asks_for_the_soul_of_the_rolled_enemy_and_not_the_vanilla_one() {
        let m: Made = souled(false);
        assert!(!m.picks.is_empty() && m.pr.p.enemy_souls_mode == Sm::Enemies);
        let ed: &Ed = enemy_data().unwrap();
        let to: HM<&str, &str> = m.picks.iter().map(|k| (k.id.as_str(), k.to.as_str())).collect();
        let rows: HM<String, eb::Row> = eb::bound_mode(ed, Sm::Enemies, &m.picks, &er::added(ed, &m.picks)).into_iter().map(|r| (r.id.clone(), r)).collect();
        let soul = |k: &str| ed.kind(k).and_then(|k| k.soul.clone()).map(|s| format!("{FP}{s}"));
        let (mut rolled, mut free): (usize, usize) = (0, 0);
        for (c, ms) in drops(&m) {
            let [p] = ms.as_slice() else { continue };
            let kind: &str = to.get(p.id.as_str()).copied().unwrap_or(p.kind.as_str());
            if !matches!(rows[&p.id].verdict, eb::Verdict::Bound(_)) {
                free += 1;
                continue;
            }
            assert!(c.souls.contains(&soul(kind).unwrap()), "{} is {kind}: {:?}", c.loc, c.souls);
            if soul(kind) != soul(&p.kind) && c.souls.len() == 1 {
                assert!(!c.souls.contains(&soul(&p.kind).unwrap_or_default()), "{}", c.loc);
                rolled += 1;
            }
        }
        println!("COMPASS {rolled} rolled to another soul, {free} bound to none");
        assert!(rolled > 50, "{rolled}");
    }

    #[test]
    fn with_souls_by_region_an_enemy_drop_asks_for_the_soul_of_its_map() {
        let m: Made = souled(true);
        assert!(m.pr.p.enemy_souls_mode == Sm::Regional);
        let mut n: usize = 0;
        for (c, ms) in drops(&m) {
            assert!(c.souls.iter().all(|s| s.starts_with("Ootrr_EnemySoul_Region_")), "{c:?}");
            let own: BS<&str> = ms.iter().filter_map(|p| es::region_for_map(&p.map)).map(|b| b.flag).collect();
            if !c.souls.is_empty() {
                assert!(own.iter().any(|f| c.souls.iter().any(|s| s == f)), "{c:?} {own:?}");
                n += 1;
            }
        }
        assert!(n > 50, "{n}");
        let all: BM<String, (&'static str, TrackedCheck)> = m.flat();
        assert_eq!(all["LW Skull Kid"].1.souls, vec![es::region_for_map("LostWood").unwrap().flag.to_string()]);
    }

    #[test]
    fn shuffled_grottos_and_bosses_are_tracked_where_the_hints_put_them() {
        let mut sets: Vec<(&str, V)> = wide();
        sets.push((crate::grotto_shuffle::SETTING, V::Bool(true)));
        sets.push((crate::boss_shuffle::SETTING, V::s("full")));
        sets.push((crate::boss_souls::SETTING, V::s("dungeons")));
        let m: Made = made(&sets);
        assert!(m.pr.bosses.is_some() && m.pr.grottos.is_some());
        let all: BM<String, (&'static str, TrackedCheck)> = m.flat();
        let mut moved: usize = 0;
        for (loc, (pin, _)) in &all {
            let hint: Option<String> = ha::area_in(m.data(), &m.seed, loc).or_else(|| ha::atlas(&m.pr.w).get(loc).map(|a| a.to_string()));
            assert_eq!(hint.as_deref().and_then(pin_of), Some(*pin), "{loc}");
            moved += usize::from(ha::area_of(m.data(), loc).as_deref().and_then(pin_of) != Some(*pin));
        }
        println!("COMPASS {moved} checks moved to another area");
        assert!(moved > 10, "{moved}");
        let mut asked: BM<String, usize> = BM::new();
        for r in &ROOMS {
            let b = SOULED.iter().find(|b| b.name == r.name).unwrap();
            let here: Vec<&TrackedCheck> = all.values().map(|x| &x.1).filter(|c| m.pr.w.regions[m.pr.w.locs[m.pr.w.loc(&c.loc).unwrap()].region].name == r.room).collect();
            for c in here {
                let prize: bool = c.loc == r.name || c.loc.ends_with(&format!("{} Heart", r.name));
                let want: Vec<String> = if prize { vec![b.flag.to_string()] } else { Vec::new() };
                assert_eq!(c.souls, want, "{}", c.loc);
                *asked.entry(b.flag.to_string()).or_default() += usize::from(prize);
            }
        }
        assert!(asked.values().all(|n| *n == 2), "{asked:?}");
        assert!(all["Jabu Jabus Belly Barinade Pot 1"].1.souls.is_empty());
        println!("COMPASS {asked:?}");
        assert_eq!(asked.len(), 8);
        assert_eq!(all.values().filter(|x| x.1.souls.iter().any(|s| s.starts_with("Ootrr_BossSoul_"))).count(), asked.values().sum::<usize>());
    }

    #[test]
    fn a_gold_skulltula_asks_for_its_soul_only_with_the_setting_on() {
        let off: BM<String, (&'static str, TrackedCheck)> = made(&wide()).flat();
        assert!(off.values().all(|x| x.1.souls.is_empty()), "no soul setting, no soul");
        let mut sets: Vec<(&str, V)> = wide();
        sets.push((crate::gold_souls::SETTING, V::s(crate::gold_souls::ONE)));
        let m: Made = made(&sets);
        let mut n: usize = 0;
        for (loc, (_, c)) in m.flat() {
            let gs: bool = skulls::is_skull(m.data(), &loc);
            let want: Vec<String> = if gs { vec![es::GOLD[0].flag.to_string()] } else { Vec::new() };
            assert_eq!(c.souls, want, "{loc}");
            n += usize::from(gs);
        }
        assert!(n > 50, "{n}");
    }

    #[test]
    fn gates_ask_for_the_souls_of_their_guards_on_their_chests_and_on_every_check_behind_their_doors() {
        let mut sets: Vec<(&str, V)> = wide();
        sets.push((crate::enemy_souls::SETTING, V::Bool(true)));
        let m: Made = made(&sets);
        let all: BM<String, (&'static str, TrackedCheck)> = m.flat();
        let ed: &Ed = enemy_data().unwrap();
        let input: BS<String> = BS::new();
        let i: Input = Input { d: m.data(), p: &m.pr.p, w: &m.pr.w, seed: &m.seed, picks: &m.picks, untwinned: &input };
        let b: Bound = Bound::new(&i).unwrap();
        let active: Vec<u8> = m.pr.p.difficulty.gate_list().into_iter().map(|g| g.id).collect();
        let mut n: usize = 0;
        for t in er::terms_mode_for(&m.picks, Some(&active), ed, Sm::Enemies).unwrap() {
            let need: Souls = er::watched(ed, ed.gate(&t.gate).unwrap()).iter().filter_map(|x| b.rows.get(x)).flatten().cloned().collect();
            for c in t.locations.iter().filter_map(|l| all.get(l)).map(|x| &x.1) {
                assert!(need.iter().all(|s| c.souls.contains(s)), "{} behind {}: {:?}", c.loc, t.gate, c.souls);
                n += usize::from(!need.is_empty());
            }
        }
        let behind: Vec<&str> = m.pr.w.regions.iter().zip(&b.gates.by_region).filter(|(_, s)| !s.is_empty()).map(|(r, _)| r.name.as_str()).collect();
        println!("COMPASS {n} gated checks, regions behind a guarded door: {behind:?}");
        assert!(n > 10, "{n}");
        for r in ["Jabu Jabus Belly Depths", "Jabu Jabus Belly Past Big Octo"] {
            assert!(behind.contains(&r), "{r}: {behind:?}");
        }
        let boxed: &TrackedCheck = &all["Barinade"].1;
        assert!(boxed.souls.iter().any(|s| s == "Ootrr_EnemySoul_Octorok"), "{boxed:?}");
    }

    #[test]
    fn a_soul_is_mandatory_only_when_no_other_way_leads_round_its_door() {
        let d: Data = Data::load().unwrap();
        let w: World = crate::slice::logic::world(&d).unwrap();
        let at = |n: &str| w.regions.iter().position(|r| r.name == n).unwrap();
        let door = |a: &str, b: &str| w.exits.iter().position(|e| w.regions[e.from].name == a && w.regions[e.to].name == b).unwrap();
        let lock = |doors: &[usize]| {
            let mut v: Vec<Souls> = vec![Souls::new(); w.exits.len()];
            for x in doors {
                v[*x].insert("S".to_string());
            }
            mandatory(&w, &v)
        };
        let upper: RegionId = at("Dodongos Cavern Upper Lizalfos");
        let one: usize = door("Dodongos Cavern Before Upper Lizalfos", "Dodongos Cavern Upper Lizalfos");
        let two: usize = door("Dodongos Cavern Far Bridge", "Dodongos Cavern Upper Lizalfos");
        assert!(lock(&[one])[upper].is_empty(), "the far bridge leads round it");
        assert!(lock(&[one, two])[upper].contains("S"), "both doors ask for it");
        let jabu: Vec<Souls> = lock(&[door("Jabu Jabus Belly Main", "Jabu Jabus Belly Depths")]);
        assert!(jabu[at("Jabu Jabus Belly Depths")].contains("S") && jabu[at("Jabu Jabus Belly Past Big Octo")].contains("S"));
        assert!(jabu[at("Jabu Jabus Belly Main")].is_empty());
        let field: Vec<Souls> = lock(&[door("Hyrule Field", "Lake Hylia")]);
        assert!(field.iter().all(Souls::is_empty), "a way between two areas is no gate inside one");
    }
}
