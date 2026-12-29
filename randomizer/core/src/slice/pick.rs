use std::collections::BTreeMap as BM;

use crate::error::{Error as E, Res};
use crate::settings::Settings;
use crate::slice::data::{Data, Row, State};
use crate::slice::dungeon_items as di;
use crate::slice::pickups as pu;
use crate::slice::support::{Keep, Mode, Plan, Songs};
use crate::world::{LocId, World};

#[derive(Debug, Clone)]
pub struct Pick {
    pub free: Vec<LocId>,
    pub left: BM<String, usize>,
    pub flow: usize,
}

const COUNTED: [(&str, &str); 3] = [("Small Key (Fire Temple)", "fire_key_layout"), ("Small Key (Water Temple)", "water_key_layout"), ("Small Key (Spirit Temple)", "spirit_key_layout")];

pub fn key_of(layout: &str) -> Option<&'static str> {
    COUNTED.iter().find(|(_, l)| *l == layout).map(|(k, _)| *k)
}

pub fn own_strict_kept(d: &Data, w: &World, p: &Plan, free: &[LocId]) -> Vec<(&'static str, &'static str)> {
    p.own_strict
        .iter()
        .copied()
        .filter(|(lay, _)| {
            key_of(lay).is_some_and(|k| w.real.iter().filter(|l| d.vanilla_of(&w.locs[**l].name) == Some(k)).all(|l| free.contains(l)))
        })
        .collect()
}

pub const OCARINAS: &str = "shuffle_ocarinas";
pub const OCARINAS_NUM: u16 = 105;
pub const SWORD: &str = "shuffle_kokiri_sword";
pub const SWORD_NUM: u16 = 135;
pub const SWORD_CHEST: &str = "KF Kokiri Sword Chest";

/// Turns Ocarina and Kokiri Sword shuffle on, the behaviour before the two settings existed.
#[cfg(test)]
pub fn shuffle_both(s: &mut crate::settings::Settings) {
    for k in [OCARINAS, SWORD] {
        s.set(k, crate::settings::Value::Bool(true)).unwrap();
    }
}

fn class(kind: &str) -> u8 {
    match kind {
        "SmallKey" | crate::key_rings::KIND => 1,
        "BossKey" => 2,
        "GanonBossKey" => 3,
        "Map" | "Compass" => 4,
        _ => 0,
    }
}

pub fn scoped(p: &Plan, kind: &str) -> bool {
    match class(kind) {
        1 => p.keys.small == Keep::Dungeon,
        2 => p.keys.boss == Keep::Dungeon,
        3 => p.keys.ganon == Keep::Dungeon,
        4 => p.keys.map == Keep::Dungeon,
        _ => false,
    }
}

fn pinned_vanilla_keys(keys: di::Keys, kind: &str) -> bool {
    match class(kind) {
        1 => keys.small == Keep::Vanilla,
        2 => keys.boss == Keep::Vanilla,
        3 => keys.ganon == Keep::Vanilla,
        4 => keys.map == Keep::Vanilla,
        _ => false,
    }
}

#[derive(Debug, Clone)]
struct ChestOpts<'a> {
    chests: Mode,
    keys: di::Keys,
    remake: bool,
    treasure: bool,
    tcg_keys: bool,
    trap_chests: bool,
    kokiri_sword: bool,
    excluded: &'a [String],
}

impl<'a> ChestOpts<'a> {
    fn from_plan(p: &'a Plan) -> ChestOpts<'a> {
        ChestOpts {
            chests: p.chests,
            keys: p.keys,
            remake: p.remake,
            treasure: p.treasure,
            tcg_keys: p.tcg_keys,
            trap_chests: p.trap_chests,
            kokiri_sword: p.kokiri_sword,
            excluded: &p.excluded,
        }
    }

    fn from_settings(s: &'a Settings) -> Res<ChestOpts<'a>> {
        let mut bad: Vec<String> = Vec::new();
        let chests: Mode = match s.text("shuffle_chests") {
            Ok("off") => Mode::Off,
            Ok("overworld") => Mode::Overworld,
            Ok("dungeons") => Mode::Dungeons,
            Ok("all") => Mode::All,
            Ok(v) => {
                bad.push(format!("shuffle_chests is {v}, which is not a known choice"));
                Mode::Off
            }
            Err(e) => {
                bad.push(e.to_string());
                Mode::Off
            }
        };
        let keys: di::Keys = di::Keys::read(s, &mut bad);
        let (treasure, tcg_keys): (bool, bool) = crate::slice::treasure::mode(s, &mut bad);
        if !bad.is_empty() {
            return Err(E::Msg(bad.join("\n")));
        }
        let trap_chests: bool = s.flag(crate::frost::SETTING)?;
        let kokiri_sword: bool = s.flag(SWORD)?;
        let excluded: &[String] = s.items("disabled_locations")?;
        Ok(ChestOpts {
            chests,
            keys,
            remake: chests != Mode::Off,
            treasure,
            tcg_keys,
            trap_chests,
            kokiri_sword,
            excluded,
        })
    }
}

fn excluded(p: &Plan, name: &str) -> bool {
    p.excluded.iter().any(|e| e == name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowPick {
    Skip,
    Left(&'static str, bool),
    Take,
}

pub fn flow_pick(d: &Data, p: &Plan, l: &crate::flow_locations::Loc) -> FlowPick {
    if p.skull_repeat.is_some_and(|r| !r.shuffled) && l.name == crate::skull_repeat::LOC {
        return FlowPick::Left("Shuffle 100 GS Reward is off", false);
    }
    let ex: bool = excluded(p, &l.name);
    if !p.rewards.on && !ex {
        return FlowPick::Skip;
    }
    if l.cat == "song" && p.songs != Songs::Off {
        return FlowPick::Skip;
    }
    if l.cat == crate::slice::support::DUNGEON_REWARD_CAT && !p.rewards.dungeon_rewards && !ex {
        return FlowPick::Skip;
    }
    if crate::scrubs_a::is_a(l) && !p.rewards.scrubs && !ex {
        return FlowPick::Skip;
    }
    if crate::scrubs_b::is_b(l) && !p.rewards.scrubs_b && !ex {
        return FlowPick::Skip;
    }
    if !d.flow_ok(&l.name) || !crate::flow_extra::open(l, p) {
        return FlowPick::Left("reward event is not supported yet", false);
    }
    if [crate::slice::flow_rules::SARIA, crate::slice::flow_rules::OCARINA_OF_TIME].contains(&l.name.as_str()) && !p.ocarinas && !ex {
        return FlowPick::Left("Ocarina shuffle is off", true);
    }
    if p.gates.zelda && crate::start_state::KAKARIKO_EXCLUDED.contains(&l.name.as_str()) {
        return FlowPick::Left("the castle visit is skipped, so the check cannot be reached", true);
    }
    if l.name == crate::open_world::zelda::EGG_LOC && !p.gates.egg && !ex {
        return FlowPick::Left("Weird Egg shuffle is off", true);
    }
    if l.name == crate::flow_extra::GERUDO_CARD_LOC && !p.rewards.gerudo_card && !ex {
        return FlowPick::Left("Gerudo Membership Card shuffle is off", true);
    }
    FlowPick::Take
}

fn is_dungeon(c: &crate::catalog::Loc) -> bool {
    di::MAP_DUNGEONS.contains(&c.folder.as_str())
        || c.folder == "GerudoTrainingGround"
        || c.folder == di::GANON
        || c.area == "Spirit Temple"
}

fn row_open(d: &Data, o: &ChestOpts, r: &Row) -> bool {
    r.state == State::Eligible
        || (r.state == State::Event
            && (d.event_ok(&r.name)
                || crate::slice::treasure::opens(o.treasure, &r.name)
                || crate::slice::tcg_keys::opens(o.tcg_keys, &r.name)))
}

fn reason_for(d: &Data, o: &ChestOpts, name: &str, dungeon: bool) -> Option<String> {
    if o.tcg_keys && crate::slice::tcg_keys::is_room(name) {
        return None;
    }
    if crate::qol::dampe_race::RUPEE_CHESTS.contains(&name) {
        return Some(crate::qol::dampe_race::RUPEE_WHY.to_string());
    }
    if !o.remake && crate::slice::remake_chests::gated(name) {
        return Some(crate::slice::remake_chests::OFF.to_string());
    }
    if !o.remake && crate::slice::held_chests::gated(name) {
        return Some(crate::slice::remake_chests::OFF.to_string());
    }
    if !o.trap_chests && crate::slice::trap_chests::gated(name) {
        return Some(crate::slice::trap_chests::OFF.to_string());
    }
    if d.keeps_event(name) && !d.special(name) && d.vanilla_of(name).is_some_and(|v| d.family(v).is_some()) {
        return Some("it holds an upgrade item behind a story event".to_string());
    }
    if o.excluded.iter().any(|e| e.eq_ignore_ascii_case(name)) {
        return None;
    }
    match (o.chests, dungeon) {
        (Mode::Off, _) => return Some("chest shuffle is off".to_string()),
        (Mode::Overworld, true) => return Some("chest shuffle is overworld only".to_string()),
        (Mode::Dungeons, false) => return Some("chest shuffle is dungeons only".to_string()),
        _ => {}
    }
    if name == SWORD_CHEST && !o.kokiri_sword {
        return Some("Kokiri Sword shuffle is off".to_string());
    }
    let kind: &str = d.vanilla_of(name).and_then(|v| d.item(v)).map(|i| i.kind.as_str()).unwrap_or("");
    if pinned_vanilla_keys(o.keys, kind) {
        return Some("its dungeon item setting is vanilla".to_string());
    }
    None
}

fn reason(d: &Data, w: &World, p: &Plan, name: &str) -> Option<String> {
    let Some(l) = w.loc(name) else {
        return Some("location is not in the logic world".to_string());
    };
    let o: ChestOpts = ChestOpts::from_plan(p);
    reason_for(d, &o, name, w.regions[w.locs[l].region].dungeon.is_some())
}

fn row_why(d: &Data, w: &World, p: &Plan, r: &Row) -> Option<String> {
    let o: ChestOpts = ChestOpts::from_plan(p);
    if !row_open(d, &o, r) {
        return Some(r.state.why().to_string());
    }
    reason(d, w, p, &r.name)
}

pub fn chest_reason(d: &Data, s: &Settings, name: &str) -> Res<Option<String>> {
    let o: ChestOpts = ChestOpts::from_settings(s)?;
    let Some(r) = d.scan.rows.iter().find(|r| r.name == name) else {
        return Ok(Some("location is not in the chest shuffle slice".to_string()));
    };
    if !row_open(d, &o, r) {
        return Ok(Some(r.state.why().to_string()));
    }
    let Some(c) = d.cat.by_name(name) else {
        return Ok(Some("location is not in the catalog".to_string()));
    };
    Ok(reason_for(d, &o, name, is_dungeon(c)))
}

pub fn world_chest_reason(d: &Data, w: &World, p: &Plan, name: &str) -> Option<String> {
    let Some(r) = d.scan.rows.iter().find(|r| r.name == name) else {
        return Some("location is not in the chest shuffle slice".to_string());
    };
    row_why(d, w, p, r)
}

pub fn pick(d: &Data, w: &World, p: &Plan) -> Pick {
    let mut free: Vec<LocId> = Vec::new();
    let mut left: BM<String, usize> = BM::new();
    for r in &d.scan.rows {
        match row_why(d, w, p, r) {
            None => {
                if let Some(l) = w.loc(&r.name) {
                    free.push(l);
                }
            }
            Some(m) => *left.entry(m).or_insert(0) += 1,
        }
    }
    let mut flow: usize = 0;
    for l in &d.flow.locs {
        if p.tcg_keys && l.name == crate::slice::tcg_keys::SALESMAN {
            flow += 1;
            if let Some(x) = w.loc(&l.name) {
                free.push(x);
            }
            continue;
        }
        match flow_pick(d, p, l) {
            FlowPick::Skip => continue,
            FlowPick::Left(m, counted) => {
                flow += usize::from(counted);
                *left.entry(m.to_string()).or_insert(0) += 1;
                continue;
            }
            FlowPick::Take => flow += 1,
        }
        let ex: bool = excluded(p, &l.name);
        if !p.rewards.on && !ex {
            continue;
        }
        if l.cat == "song" && p.songs != Songs::Off {
            continue;
        }
        if l.cat == crate::slice::support::DUNGEON_REWARD_CAT && !p.rewards.dungeon_rewards && !ex {
            continue;
        }
        if crate::scrubs_a::is_a(l) && !p.rewards.scrubs && !ex {
            continue;
        }
        if crate::scrubs_b::is_b(l) && !p.rewards.scrubs_b && !ex {
            continue;
        }
        if !d.flow_ok(&l.name) || !crate::flow_extra::open(l, p) {
            *left.entry("reward event is not supported yet".to_string()).or_insert(0) += 1;
            continue;
        }
        flow += 1;
        if [crate::slice::flow_rules::SARIA, crate::slice::flow_rules::OCARINA_OF_TIME].contains(&l.name.as_str()) && !p.ocarinas && !ex {
            *left.entry("Ocarina shuffle is off".to_string()).or_insert(0) += 1;
            continue;
        }
        if p.gates.zelda && crate::start_state::KAKARIKO_EXCLUDED.contains(&l.name.as_str()) {
            *left.entry("the castle visit is skipped, so the check cannot be reached".to_string()).or_insert(0) += 1;
            continue;
        }
        if l.name == crate::open_world::zelda::EGG_LOC && !p.gates.egg && !ex {
            *left.entry("Weird Egg shuffle is off".to_string()).or_insert(0) += 1;
            continue;
        }
        if l.name == crate::flow_extra::GERUDO_CARD_LOC && !p.rewards.gerudo_card && !ex {
            *left.entry("Gerudo Membership Card shuffle is off".to_string()).or_insert(0) += 1;
            continue;
        }
        match w.loc(&l.name) {
            Some(x) => free.push(x),
            None => *left.entry("location is not in the logic world".to_string()).or_insert(0) += 1,
        }
    }
    if p.songs != Songs::Off {
        for l in d.flow.locs.iter().filter(|l| l.cat == "song") {
            flow += 1;
            if !d.song_ok(&l.name) {
                *left.entry("this song lesson cannot hand out another item safely yet".to_string()).or_insert(0) += 1;
            } else {
                match w.loc(&l.name) {
                    Some(x) => free.push(x),
                    None => *left.entry("location is not in the logic world".to_string()).or_insert(0) += 1,
                }
            }
        }
    }
    for l in d.cat.locs.iter().filter(|l| l.kind == "bossheart" && (p.hearts || excluded(p, &l.name))) {
        flow += 1;
        match w.loc(&l.name) {
            Some(x) => free.push(x),
            None => *left.entry("location is not in the logic world".to_string()).or_insert(0) += 1,
        }
    }
    pu::select(d, w, p, &mut free, &mut left, &mut flow);
    flow += crate::pot_slice::pick::add(d, w, p, &mut free, &mut left);
    crate::enemy_insanity::credit::add(w, &mut free);
    let (sk, n): (Vec<LocId>, usize) = crate::slice::skulls::pick(d, w, p, &mut left);
    free.extend(sk);
    flow += n;
    flow += crate::slice::silver::select(w, p, &mut free, &mut left);
    free.sort_unstable();
    free.dedup();
    Pick { free, left, flow }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, Value};

    const HF: &str = "HF Paradox Deku Scrub Grotto";
    const DMC: &str = "DMC Deku Scrub";

    fn rewards_off(disabled: &[&str]) -> Settings {
        let mut s: Settings = Settings::default();
        s.set("shuffle_rewards", Value::s("off")).unwrap();
        s.set("disabled_locations", Value::set(disabled)).unwrap();
        s
    }

    fn of(d: &Data, s: &Settings, name: &str) -> FlowPick {
        let p: Plan = crate::slice::support::plan(s).unwrap();
        flow_pick(d, &p, d.flow.by_name(name).unwrap())
    }

    #[test]
    fn with_rewards_off_flow_pick_takes_a_disabled_scrub_named_exactly_and_skips_the_rest() {
        let d: Data = Data::load().unwrap();
        assert_eq!(of(&d, &rewards_off(&[]), HF), FlowPick::Skip);
        assert_eq!(of(&d, &rewards_off(&[HF]), HF), FlowPick::Take);
        assert_eq!(of(&d, &rewards_off(&[HF]), DMC), FlowPick::Skip);
        assert_eq!(of(&d, &Settings::default(), HF), FlowPick::Take);
        assert_eq!(of(&d, &Settings::default(), DMC), FlowPick::Skip);
    }

    #[test]
    fn pick_frees_each_flow_location_that_flow_pick_takes() {
        let d: Data = Data::load().unwrap();
        for s in [Settings::default(), rewards_off(&[HF])] {
            let p: Plan = crate::slice::support::plan(&s).unwrap();
            let w: World = crate::slice::logic::world_with(&d, &p.logic()).unwrap();
            let pk: Pick = pick(&d, &w, &p);
            let mut taken: usize = 0;
            for l in d.flow.locs.iter().filter(|l| l.cat != "song") {
                let Some(x) = w.loc(&l.name) else { continue };
                if flow_pick(&d, &p, l) == FlowPick::Take {
                    taken += 1;
                    assert!(pk.free.contains(&x), "{} is taken but not free", l.name);
                }
            }
            assert!(taken > 0);
        }
    }

    #[test]
    fn chest_reason_matches_pick_free_for_every_slice_chest() {
        let d: Data = Data::load().unwrap();
        let set_s = |pairs: &[(&str, Value)]| -> Settings {
            let mut s: Settings = Settings::default();
            for (k, v) in pairs {
                s.set(k, v.clone()).unwrap();
            }
            s
        };
        let cases: Vec<Settings> = vec![
            Settings::default(),
            set_s(&[(SWORD, Value::Bool(true))]),
            set_s(&[("shuffle_chests", Value::s("off"))]),
            set_s(&[("shuffle_chests", Value::s("overworld")), (SWORD, Value::Bool(true))]),
            set_s(&[("shuffle_chests", Value::s("dungeons")), (SWORD, Value::Bool(true))]),
            set_s(&[("shuffle_smallkeys", Value::s("vanilla")), ("shuffle_mapcompass", Value::s("vanilla"))]),
            set_s(&[(crate::slice::treasure::SETTING, Value::s("reward"))]),
            set_s(&[(crate::slice::treasure::SETTING, Value::s("keys"))]),
            set_s(&[(crate::frost::SETTING, Value::Bool(true))]),
            set_s(&[("disabled_locations", Value::set(&["kf kokiri sword chest"]))]),
        ];
        for s in &cases {
            let p: Plan = crate::slice::support::plan(s).unwrap();
            let w: World = crate::slice::logic::world_with(&d, &p.logic()).unwrap();
            let pk: Pick = pick(&d, &w, &p);
            for r in &d.scan.rows {
                let l: LocId = w.loc(&r.name).unwrap();
                assert_eq!(chest_reason(&d, s, &r.name).unwrap().is_none(), pk.free.contains(&l), "{}", r.name);
            }
        }
        assert_eq!(chest_reason(&d, &Settings::default(), SWORD_CHEST).unwrap().as_deref(), Some("Kokiri Sword shuffle is off"));
        assert_eq!(chest_reason(&d, &set_s(&[("shuffle_chests", Value::s("dungeons")), (SWORD, Value::Bool(true))]), SWORD_CHEST).unwrap().as_deref(), Some("chest shuffle is dungeons only"));
        assert_eq!(chest_reason(&d, &set_s(&[("shuffle_chests", Value::s("off")), (SWORD, Value::Bool(true))]), SWORD_CHEST).unwrap().as_deref(), Some("chest shuffle is off"));
        assert_eq!(chest_reason(&d, &set_s(&[("shuffle_chests", Value::s("overworld"))]), "Deku Tree Map Chest").unwrap().as_deref(), Some("chest shuffle is overworld only"));
        assert_eq!(chest_reason(&d, &set_s(&[("shuffle_chests", Value::s("overworld"))]), "Spirit Temple Mirror Shield Chest").unwrap().as_deref(), Some("chest shuffle is overworld only"));
        assert_eq!(chest_reason(&d, &set_s(&[("shuffle_chests", Value::s("overworld"))]), "Spirit Temple Silver Gauntlets Chest").unwrap().as_deref(), Some("chest shuffle is overworld only"));
        assert_eq!(chest_reason(&d, &set_s(&[("shuffle_mapcompass", Value::s("vanilla"))]), "Deku Tree Map Chest").unwrap().as_deref(), Some("its dungeon item setting is vanilla"));
        assert_eq!(chest_reason(&d, &Settings::default(), crate::slice::treasure::LOC).unwrap().as_deref(), Some(State::Event.why()));
        assert_eq!(chest_reason(&d, &set_s(&[(crate::slice::treasure::SETTING, Value::s("reward"))]), crate::slice::treasure::LOC).unwrap(), None);
        assert!(chest_reason(&d, &Settings::default(), "HF Paradox Chest").unwrap().is_some());
    }
}
