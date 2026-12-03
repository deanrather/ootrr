use std::collections::BTreeMap as BM;

use crate::bfevfl::{Actor, Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::prize_ammo::Bags;
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::slice::key_spots::Pick;
use crate::staging::Out;

pub const TOUR: &str = "Graveyard Dampe Gravedigging Tour";
pub const FLOWS: [&str; 2] = ["Npc_Hylia_Dampe_001", "Npc_Hylia_Dampe_001.110"];
pub const PACK: &str = "Pack/Actor/Npc_Hylia_Dampe_001.pack.zs";
pub const HOLDER: &str = "Component/ActorHolderParam/Npc_Hylia_Dampe_001.game__component__ActorHolderParam.bgyml";
pub const SLOTS: &str = "ActorHoldSettings";
pub const SLOT: &str = "HeartPiece";
pub const VANILLA: &str = "Obj_Heart_Piece_Digging_Hole";
pub const SHOWN: &str = "Obj_DampeDigPrize";
pub const HEART: &str = "Obj_Heart_Piece";
const NAME: &str = "Npc_Hylia_Dampe_001";
const DEMO: &str = "Event291";
const RISE: &str = "Event82";
const ADVENT: &str = "EventMiniGameDiggingHoleAdventActor";
const EVENT: &str = "OOTRR_DigShow";
const PRESS: &str = "--press";

#[derive(Clone, Debug, PartialEq)]
pub enum Show {
    Heart,
    Shipped(&'static str),
    Built(Pick),
    Nothing(String),
}

impl Show {
    pub fn actor(&self) -> Option<&str> {
        match self {
            Show::Shipped(a) => Some(a),
            Show::Built(_) => Some(SHOWN),
            _ => None,
        }
    }
}

pub fn actor_path(actor: &str) -> String {
    format!("Work/Actor/{actor}.engine__actor__ActorParam.gyml")
}

fn tier(d: &Data, item: &str, fixed: Option<&str>) -> Option<String> {
    if let Some(t) = fixed {
        return Some(t.to_string());
    }
    if crate::slice::key_spots::top_only(d, item) {
        return None;
    }
    d.item(item).and_then(|i| i.tiers.first().cloned())
}

fn shipped(d: &Data, item: &str) -> Option<&'static str> {
    if let Some(a) = crate::pot_slice::pickup::of(item) {
        return Some(a);
    }
    let rupee: &str = d.item(item)?.actor.as_deref()?.strip_prefix("TBox_Rupee_")?;
    crate::pot_slice::pickup::PICKUPS.iter().map(|(_, a)| *a).find(|a| a.strip_prefix("Obj_Rupee_") == Some(rupee))
}

pub fn show(d: &Data, item: &str, fixed: Option<&str>) -> Show {
    if d.item(item).is_none() {
        return Show::Nothing(format!("{item} is not an item this build knows"));
    }
    if crate::ap::item::foreign_actor(d, item).is_some() {
        return Show::Nothing(format!("{item} belongs to another world, and the pickup it has elsewhere is not written for this spot"));
    }
    match shipped(d, item) {
        Some(HEART) => return Show::Heart,
        Some(a) => return Show::Shipped(a),
        None => {}
    }
    let t: Option<String> = tier(d, item, fixed);
    let mut p: Pick = match crate::slice::key_spots::resolve(d, item, t.as_deref()) {
        Ok(p) => p,
        Err(e) => return Show::Nothing(e.to_string()),
    };
    if !p.args.iter().any(|a| a == PRESS) {
        p.args.push(PRESS.to_string());
    }
    match p.spec() {
        Ok(_) => Show::Built(p),
        Err(e) => Show::Nothing(e.to_string()),
    }
}

pub fn on(seed: &SeedFile) -> Res<bool> {
    Ok(crate::slice::support::plan(&seed.settings()?.settings)?.rewards.prize_text)
}

pub fn reveal(seed: &SeedFile) -> Res<bool> {
    let r: crate::flow_extra::Rewards = crate::slice::support::plan(&seed.settings()?.settings)?.rewards;
    Ok(r.prize_text && r.prize_reveal)
}

pub fn shown(d: &Data, seed: &SeedFile, fixed: &BM<String, String>) -> Option<(String, Show)> {
    let item: &String = seed.placements.get(TOUR)?;
    let s: Show = show(d, item, fixed.get(TOUR).map(|x| x.as_str()));
    (s != Show::Heart).then(|| (item.clone(), s))
}

pub fn wanted(d: &Data, seed: &SeedFile, fixed: &BM<String, String>) -> Res<Option<Pick>> {
    if !on(seed)? {
        return Ok(None);
    }
    Ok(match shown(d, seed, fixed) {
        Some((_, Show::Built(p))) => Some(p),
        _ => None,
    })
}

pub fn holder(raw: &[u8], actor: &str) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let e: &mut sarc::Entry = es.iter_mut().find(|e| e.name == HOLDER).ok_or_else(|| E::Msg(format!("dig prize: Dampé's pack has no {HOLDER}")))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    let slot: &mut Node = y.root.get_mut(SLOTS).and_then(|s| s.get_mut(SLOT)).ok_or(E::Format("dig prize: Dampé's actor holder has no HeartPiece slot"))?;
    if slot.get("Actor").and_then(|v| v.as_str()) != Some(actor_path(VANILLA).as_str()) {
        return Err(E::Format("dig prize: Dampé's HeartPiece slot no longer holds the digging hole Piece of Heart"));
    }
    slot.set("Actor", Node::Str(actor_path(actor)));
    e.data = y.write()?;
    sarc::write(&es)
}

fn named(f: &Flow, name: &str) -> Res<usize> {
    let hits: Vec<usize> = (0..f.events.len()).filter(|&i| f.events[i].name == name).collect();
    match hits.as_slice() {
        [i] => Ok(*i),
        _ => Err(E::Msg(format!("dig prize: expected one {name} in {NAME}, found {}", hits.len()))),
    }
}

fn rises(f: &Flow, i: usize) -> Option<u16> {
    match &f.events[i].kind {
        Kind::Action { next, actor, act, params } => {
            let a: &Actor = f.actors.get(*actor as usize)?;
            let ok: bool = a.name == NAME && a.actions.get(*act as usize).is_some_and(|x| x == ADVENT) && params.as_ref().and_then(|c| c.get("ActorName")) == Some(&Val::Str(HEART.to_string()));
            ok.then_some(*next)
        }
        _ => None,
    }
}

fn push(f: &mut Flow, kind: Kind) -> Res<u16> {
    let i: u16 = u16::try_from(f.events.len()).map_err(|_| E::Format("dig prize: the flow is full"))?;
    f.events.push(Event { name: format!("{EVENT}{i}"), kind });
    Ok(i)
}

pub fn patch(b: &mut Bf, show: &Show, bags: Option<Bags>) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == NAME).ok_or(E::Format("dig prize: the Dampé flow file has no Npc_Hylia_Dampe_001 flow"))?;
    if f.events.iter().any(|e| e.name.starts_with(EVENT)) {
        return Err(E::Format("dig prize: the flow is already patched"));
    }
    let demo: usize = named(f, DEMO)?;
    let rise: usize = named(f, RISE)?;
    let after: u16 = rises(f, rise).ok_or(E::Format("dig prize: Event82 no longer raises the Piece of Heart from the hole"))?;
    let to: u16 = crate::dungeon_credit::idx(rise)?;
    match &f.events[demo].kind {
        Kind::Sub { next, entry, .. } if *next == to && entry == "DiggingHoleTour_Demo" => {}
        _ => return Err(E::Format("dig prize: Event291 no longer leads into Event82 after the dig scene")),
    }
    let start: u16 = match (show, bags) {
        (Show::Heart, _) => return Ok(()),
        (Show::Nothing(_), _) => after,
        (_, None) => return Ok(()),
        (_, Some(bs)) => {
            let ask: (u16, u16) = crate::progressive::ensure_query(f)?;
            let mut other: u16 = after;
            for bag in bs.iter().rev() {
                let c: Cont = Cont { items: vec![("ActorName".to_string(), Val::Str((*bag).to_string()))] };
                let cases: Vec<Case> = vec![Case { val: 0, ev: to }, Case { val: 1, ev: other }];
                other = push(f, Kind::Switch { actor: ask.0, query: ask.1, cases, params: Some(c) })?;
            }
            other
        }
    };
    if let Kind::Sub { next, .. } = &mut f.events[demo].kind {
        *next = start;
    }
    Ok(())
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path, d: &Data, seed: &SeedFile, fixed: &BM<String, String>) -> Res<()> {
    let Some((item, s)) = shown(d, seed, fixed) else {
        return Ok(());
    };
    if let Some(a) = s.actor() {
        let a: String = a.to_string();
        crate::story_skip::stage_late_file(rf, late, work, PACK, |raw: &[u8]| holder(raw, &a))?;
    }
    let bags: Option<Bags> = crate::prize_ammo::bags(d, TOUR, &item);
    if matches!(s, Show::Nothing(_)) || bags.is_some() {
        for flow in FLOWS {
            crate::story_skip::stage_late(rf, late, work, flow, |b| patch(b, &s, bags))?;
        }
    }
    Ok(())
}

pub fn note(d: &Data, seed: &SeedFile, fixed: &BM<String, String>) -> Option<String> {
    let (item, s): (String, Show) = shown(d, seed, fixed)?;
    let ammo: &str = if crate::prize_ammo::bags(d, TOUR, &item).is_some() { ", and nothing while Link has no bag for it (he gets rupees then)" } else { "" };
    Some(match s {
        Show::Shipped(a) => format!("Dampé's digging tour: {item} ({a}) rises from the hole at the big win{ammo}."),
        Show::Built(_) => format!("Dampé's digging tour: {item} rises from the hole at the big win as {SHOWN}, a pickup pack of this mod{ammo}."),
        Show::Nothing(why) => format!("Dampé's digging tour: nothing rises from the hole at the big win, because {item} has no pickup model the hole can show ({why})."),
        Show::Heart => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const AMMO: [&str; 3] = ["Bombs (10)", "Arrows (30)", "Deku Seeds (30)"];

    fn romfs() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn flows(rf: &mut Romfs) -> Vec<Bf> {
        FLOWS.iter().map(|n| Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{n}.bfevfl.zs")).unwrap()).unwrap()).collect()
    }

    fn main(b: &Bf) -> &Flow {
        b.flows.iter().find(|f| f.name == NAME).unwrap()
    }

    fn slots(raw: &[u8]) -> Vec<(String, String)> {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let y: Byml = Byml::parse(&sarc::get(&es, HOLDER).unwrap().data).unwrap();
        let Some(Node::Map(m)) = y.root.get(SLOTS) else {
            panic!("no slots");
        };
        m.iter().map(|(k, v)| (k.clone(), v.get("Actor").and_then(|a| a.as_str()).unwrap_or("").to_string())).collect()
    }

    fn walk(f: &Flow, from: usize, owned: &[&str]) -> usize {
        let mut at: usize = from;
        for _ in 0..20 {
            let Kind::Switch { cases, params, .. } = &f.events[at].kind else {
                return at;
            };
            let bag: &str = match params.as_ref().and_then(|c| c.get("ActorName")) {
                Some(Val::Str(s)) => s,
                _ => return at,
            };
            let way: u32 = u32::from(!owned.contains(&bag));
            at = usize::from(cases.iter().find(|c| c.val == way).unwrap().ev);
        }
        panic!("{} loops from {from}", f.name);
    }

    fn after_demo(f: &Flow) -> usize {
        match &f.events[named(f, DEMO).unwrap()].kind {
            Kind::Sub { next, .. } => usize::from(*next),
            _ => panic!("Event291 is not a sub flow call"),
        }
    }

    #[test]
    fn the_holder_has_seven_slots_and_only_the_heart_piece_slot_moves() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(PACK).unwrap();
        let before: Vec<(String, String)> = slots(&raw);
        let keys: Vec<&str> = before.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["HeartPiece", "Rock", "RupeeBlue", "RupeeGold", "RupeeGreen", "RupeePurple", "RupeeRed"]);
        assert_eq!(before[0].1, actor_path(VANILLA));
        let other: Vec<u8> = rf.read_zs("Pack/Actor/Npc_Hylia_Dampe_002.pack.zs").unwrap();
        assert!(sarc::get(&sarc::parse(&other).unwrap(), HOLDER).is_none());
        let out: Vec<u8> = holder(&raw, SHOWN).unwrap();
        let after: Vec<(String, String)> = slots(&out);
        assert_eq!(after[0], (SLOT.to_string(), actor_path(SHOWN)));
        assert_eq!(after[1..], before[1..]);
        let (a, b): (Vec<sarc::Entry>, Vec<sarc::Entry>) = (sarc::parse(&raw).unwrap(), sarc::parse(&out).unwrap());
        assert_eq!(a.len(), b.len());
        let changed: Vec<&str> = a.iter().zip(&b).filter(|(x, y)| x.name != y.name || x.data != y.data).map(|(x, _)| x.name.as_str()).collect();
        assert_eq!(changed, [HOLDER]);
        assert!(holder(&out, "Obj_Bomb").is_err());
    }

    #[test]
    fn every_item_the_tour_can_hold_shows_its_model_or_nothing() {
        let d: Data = Data::load().unwrap();
        let mut rf: Option<Romfs> = romfs();
        let info: Option<Byml> = rf.as_mut().map(|r| r.read_byml(crate::pickup_pack::rows::ACTOR_INFO).unwrap());
        let mut heart: Vec<String> = Vec::new();
        let mut shipped: Vec<String> = Vec::new();
        let mut built: Vec<String> = Vec::new();
        let mut nothing: Vec<String> = Vec::new();
        for i in d.items.iter().filter(|i| crate::slice::flow_rules::allows(&d, TOUR, i) || i.dungeon.is_some()) {
            match show(&d, &i.name, None) {
                Show::Heart => heart.push(i.name.clone()),
                Show::Shipped(a) => {
                    if let (Some(r), Some(t)) = (rf.as_ref(), info.as_ref()) {
                        assert!(r.has(&crate::pickup_pack::pack_of(a)).unwrap(), "{} shows {a}, which the game does not ship", i.name);
                        assert!(crate::pickup_pack::rows::find(t, a).is_some(), "{a} has no actor row");
                    }
                    shipped.push(format!("{} as {a}", i.name));
                }
                Show::Built(p) => {
                    let (s, _): (crate::pickup_pack::Spec, crate::pickup_pack::Layers) = p.spec().unwrap();
                    assert_eq!(s.style, crate::pickup_pack::Style::Press, "{}", i.name);
                    if let Some(t) = info.as_ref() {
                        assert!(crate::pickup_pack::rows::find(t, &s.item).is_some(), "{} builds on {}, which has no actor row", i.name, s.item);
                    }
                    built.push(format!("{} as {}", i.name, p.content));
                }
                Show::Nothing(why) => nothing.push(format!("{}: {why}", i.name)),
            }
        }
        eprintln!("heart {}: {heart:?}", heart.len());
        eprintln!("shipped {}: {shipped:#?}", shipped.len());
        eprintln!("built {}: {built:#?}", built.len());
        eprintln!("nothing {}: {nothing:#?}", nothing.len());
        assert!(heart.iter().all(|n| n.starts_with("Piece of Heart")), "{heart:?}");
        assert!(heart.iter().any(|n| n == "Piece of Heart"));
        for want in ["Progressive Hookshot", "Minuet of Forest", "Bomb Bag", "Slingshot", "Kokiri Sword", "Ocarina", "Zeldas Lullaby", "Forest Medallion"] {
            assert!(built.iter().any(|b| b.starts_with(&format!("{want} as "))), "{want} has no model: {nothing:#?}");
        }
        let keys: Vec<&crate::slice::data::Item> = d.items.iter().filter(|i| i.dungeon.is_some() && matches!(i.kind.as_str(), "SmallKey" | "BossKey" | "Map" | "Compass")).collect();
        assert!(keys.len() > 30, "{}", keys.len());
        for k in keys {
            assert!(built.iter().any(|b| b.starts_with(&format!("{} as ", k.name))), "{} has no model: {nothing:#?}", k.name);
        }
        for want in ["Rupees (50)", "Heart Container", "Bombs (10)", "Deku Shield", "Gold Skulltula Token", "Rupees (Treasure Chest Game) (20)"] {
            assert!(shipped.iter().any(|b| b.starts_with(&format!("{want} as "))), "{want}");
        }
        let missing: BTreeSet<&str> = nothing.iter().map(|n| n.split(':').next().unwrap_or("")).collect();
        assert_eq!(missing, NO_MODEL.iter().copied().collect::<BTreeSet<&str>>(), "{nothing:#?}");
    }

    const NO_MODEL: [&str; 55] = [
        "Broken Sword", "Bunny Hood", "Buy Arrows (10)", "Buy Arrows (30)", "Buy Arrows (50)", "Buy Blue Fire", "Buy Bombchu (10)", "Buy Bombchu (20)", "Buy Bombchu (5)", "Buy Bombs (10)", "Buy Bombs (20)",
        "Buy Bombs (30)", "Buy Bombs (5) for 25 Rupees", "Buy Bombs (5) for 35 Rupees", "Buy Bottle Bug", "Buy Deku Nut (10)", "Buy Deku Nut (5)", "Buy Deku Seeds (30)", "Buy Deku Shield", "Buy Deku Stick (1)",
        "Buy Fairy's Spirit", "Buy Fish", "Buy Goron Tunic", "Buy Green Potion", "Buy Heart", "Buy Hylian Shield", "Buy Magic Bean", "Buy Poe", "Buy Red Potion for 30 Rupees", "Buy Red Potion for 40 Rupees",
        "Buy Red Potion for 50 Rupees", "Buy Zora Tunic", "Chicken", "Claim Check", "Cojiro", "Eyeball Frog", "Eyedrops", "Gerudo Mask", "Goron Mask", "Keaton Mask", "Mask of Truth", "Milk", "Odd Mushroom",
        "Odd Potion", "Poachers Saw", "Pocket Cucco", "Pocket Egg", "Prescription", "Scarecrow Song", "Skull Mask", "Small Key (Thieves Hideout)", "Small Key (Treasure Chest Game)", "Sold Out", "Spooky Mask", "Zora Mask",
    ];

    #[test]
    fn an_ice_trap_shows_the_item_it_looks_like() {
        let d: Data = Data::load().unwrap();
        let mut s: SeedFile = SeedFile::new("dig trap", &crate::settings::Settings::default(), "g", BM::new()).unwrap();
        s.placements.insert(TOUR.to_string(), crate::frost::TRAP.to_string());
        assert!(matches!(show(&d, crate::frost::TRAP, None), Show::Nothing(_)));
        let (out, traps): (SeedFile, Vec<crate::frost::Trap>) = crate::frost::prepare(&s).unwrap();
        let t: &crate::frost::Trap = traps.iter().find(|t| t.loc == TOUR).unwrap();
        let says: &str = &out.placements[TOUR];
        assert_ne!(says, crate::frost::TRAP);
        let looks: Show = show(&d, says, None);
        assert!(!matches!(looks, Show::Heart) || t.look.starts_with("Piece of Heart"), "{looks:?}");
        eprintln!("trap looks like {} and shows {looks:?}", t.look);
    }

    #[test]
    fn an_item_for_another_world_shows_nothing() {
        let mut d: Data = Data::load().unwrap();
        let f: crate::ap::item::Foreign = crate::ap::item::Foreign { label: "Hammer (dig test)".to_string(), item: "Hammer".to_string(), player: "dig test".to_string(), progression: true };
        crate::ap::item::register(&mut d, &[f]).unwrap();
        assert!(matches!(show(&d, "Hammer (dig test)", None), Show::Nothing(_)));
    }

    #[test]
    fn an_upgrade_shows_its_first_tier_unless_the_tier_order_names_one() {
        let d: Data = Data::load().unwrap();
        let hook: &crate::slice::data::Item = d.item("Progressive Hookshot").unwrap();
        let Show::Built(p) = show(&d, &hook.name, None) else {
            panic!("no model for the Progressive Hookshot");
        };
        assert_eq!(Some(&p.content), hook.tiers.first());
        let last: &str = hook.tiers.last().unwrap();
        let Show::Built(q) = show(&d, &hook.name, Some(last)) else {
            panic!("no model for the fixed tier");
        };
        assert_eq!(q.content, last);
    }

    #[test]
    fn nothing_rises_when_the_prize_has_no_model_and_the_scene_goes_on() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for mut b in flows(&mut rf) {
            let before: Flow = main(&b).clone();
            let rise: usize = named(&before, RISE).unwrap();
            let next: usize = usize::from(rises(&before, rise).unwrap());
            assert_eq!(after_demo(&before), rise);
            patch(&mut b, &Show::Nothing("test".to_string()), None).unwrap();
            let f: &Flow = main(&b);
            assert_eq!(after_demo(f), next);
            assert_eq!(f.events.len(), before.events.len());
            let changed: Vec<&str> = f.events.iter().zip(&before.events).filter(|(x, y)| x != y).map(|(x, _)| x.name.as_str()).collect();
            assert_eq!(changed, [DEMO]);
            assert!(patch(&mut b, &Show::Nothing("again".to_string()), None).is_err());
        }
    }

    #[test]
    fn ammo_rises_only_while_link_has_its_bag() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        for item in AMMO {
            let bags: Bags = crate::prize_ammo::bags(&d, TOUR, item).unwrap();
            let s: Show = show(&d, item, None);
            assert!(matches!(s, Show::Shipped(_)), "{item}: {s:?}");
            for mut b in flows(&mut rf) {
                let n: usize = main(&b).events.len();
                patch(&mut b, &s, Some(bags)).unwrap();
                let f: &Flow = main(&b);
                let rise: usize = named(f, RISE).unwrap();
                let next: usize = usize::from(rises(f, rise).unwrap());
                assert_eq!(f.events.len(), n + bags.len());
                assert_eq!(walk(f, after_demo(f), &[]), next, "{item} without a bag");
                for bag in bags {
                    assert_eq!(walk(f, after_demo(f), &[bag]), rise, "{item} with {bag}");
                }
                assert!(patch(&mut b, &s, Some(bags)).is_err());
            }
        }
    }

    #[test]
    fn a_model_without_a_bag_question_leaves_the_flow_alone() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        for item in ["Boomerang", "Heart Container"] {
            let s: Show = show(&d, item, None);
            assert!(s.actor().is_some(), "{item}");
            for mut b in flows(&mut rf) {
                let before: Bf = b.clone();
                patch(&mut b, &s, None).unwrap();
                assert_eq!(b, before);
            }
        }
    }

    fn built(seed: &SeedFile, tag: &str) -> std::path::PathBuf {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        let load: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_dig_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&load);
        crate::slice::edit::build(seed, &root, &load, tag).unwrap().root.join("romfs")
    }

    fn file(out: &std::path::Path, rel: &str) -> std::path::PathBuf {
        rel.split('/').fold(out.to_path_buf(), |a, s| a.join(s))
    }

    #[test]
    fn a_build_raises_the_real_prize_and_the_setting_off_build_keeps_the_heart_piece() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set(crate::prize_text::SETTING, crate::settings::Value::Bool(true)).unwrap();
        let mut g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &st, "dig prize", &crate::slice::GenOpts::default()).unwrap();
        let at: String = g.seed_file.placements.iter().find(|(l, i)| d.cat.by_name(l).is_some_and(|c| c.kind == "chest") && d.item(i).is_some_and(|x| x.tiers.is_empty()) && matches!(show(&d, i, None), Show::Built(_))).map(|(l, _)| l.clone()).unwrap();
        let item: String = g.seed_file.placements[&at].clone();
        let was: Option<String> = g.seed_file.placements.insert(TOUR.to_string(), item.clone());
        match was {
            Some(w) => g.seed_file.placements.insert(at, w),
            None => g.seed_file.placements.remove(&at),
        };
        let on: std::path::PathBuf = built(&g.seed_file, "on");
        let mut off_seed: SeedFile = g.seed_file.clone();
        off_seed.settings_string = crate::settings::Settings::default().encode().unwrap();
        let off: std::path::PathBuf = built(&off_seed, "off");
        let shown_pack: String = crate::pickup_pack::pack_of(SHOWN);
        assert!(file(&on, PACK).is_file(), "the on build leaves Dampé's pack alone, so the Piece of Heart rises for {item}");
        let held: Vec<(String, String)> = slots(&rf.zs.decompress(&std::fs::read(file(&on, PACK)).unwrap()).unwrap());
        eprintln!("{item} at the tour, the on build holds {held:?}");
        assert_eq!(held[0], (SLOT.to_string(), actor_path(SHOWN)), "{item}");
        assert!(file(&on, &shown_pack).is_file());
        for t in [crate::pickup_pack::rows::ACTOR_INFO, crate::pickup_pack::rows::GAME_ACTOR_INFO, crate::pickup_pack::rows::POUCH_INFO] {
            let y: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(file(&on, t)).unwrap()).unwrap()).unwrap();
            assert!(crate::pickup_pack::rows::find(&y, SHOWN).is_some(), "{t}");
        }
        assert!(!file(&off, PACK).exists(), "the setting off build edits Dampé's pack");
        assert!(!file(&off, &shown_pack).exists());
        if file(&off, crate::pickup_pack::rows::ACTOR_INFO).is_file() {
            let y: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(file(&off, crate::pickup_pack::rows::ACTOR_INFO)).unwrap()).unwrap()).unwrap();
            assert!(crate::pickup_pack::rows::find(&y, SHOWN).is_none());
        }
        for f in FLOWS {
            let rel: String = format!("Event/EventFlow/{f}.bfevfl.zs");
            if let Ok(z) = std::fs::read(file(&on, &rel)) {
                let b: Bf = Bf::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
                assert_eq!(after_demo(main(&b)), named(main(&b), RISE).unwrap(), "{f}");
            }
        }
        for dir in [&on, &off] {
            let _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
        }
    }

    #[test]
    fn a_song_at_the_tour_rises_as_the_harp_in_its_song_colour() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set(crate::prize_text::SETTING, crate::settings::Value::Bool(true)).unwrap();
        st.set("shuffle_songs", crate::settings::Value::s("anywhere")).unwrap();
        st.set(crate::song_models::SETTING, crate::settings::Value::Bool(true)).unwrap();
        st.set("shuffle_rewards", crate::settings::Value::s("supported")).unwrap();
        let item: &str = "Minuet of Forest";
        let o: crate::slice::GenOpts = crate::slice::GenOpts { plando: vec![crate::slice::plando::parse(&format!("{TOUR}={item}")).unwrap()], ..crate::slice::GenOpts::default() };
        let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &st, "dig song", &o).unwrap();
        let song: &str = crate::song_models::song_of_item(d.item(item).unwrap().actor.as_deref().unwrap()).unwrap();
        let wants: BM<String, crate::slice::seed_packs::Want> = crate::slice::seed_packs::need(&d, &g.seed_file, &crate::slice::tier_order::fixed_actors(&d, &g.seed_file).unwrap().assign).unwrap();
        assert!(crate::slice::seed_packs::song_packs(&wants).contains(&(SHOWN.to_string(), song)), "{item}");
        let out: std::path::PathBuf = built(&g.seed_file, "song");
        let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(file(&out, &crate::pickup_pack::pack_of(SHOWN))).unwrap()).unwrap()).unwrap();
        let y: Byml = Byml::parse(&sarc::get(&es, &crate::song_models::actor_of(SHOWN)).unwrap().data).unwrap();
        let shows: Option<&str> = y.root.get("Components").and_then(|c| c.get("ModelInfoRef")).and_then(|v| v.as_str());
        eprintln!("{item} at the tour shows {shows:?}");
        assert_eq!(shows, Some(format!("?{}", crate::song_models::info_of(song)).as_str()), "{item}");
        let _ = std::fs::remove_dir_all(out.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn the_ammo_stage_and_the_dig_stage_combine_on_dampe_s_flow() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let work: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_dig_work_{}", std::process::id()));
        let s: SeedFile = SeedFile::new("dig ammo", &crate::settings::Settings::default(), "g", [(TOUR.to_string(), "Bombs (10)".to_string())].into_iter().collect()).unwrap();
        let mut late: Vec<Out> = Vec::new();
        crate::prize_ammo::stage(&mut rf, &mut late, &work, &d, &s, false, true).unwrap();
        stage(&mut rf, &mut late, &work, &d, &s, &BM::new()).unwrap();
        let paths: BTreeSet<&str> = late.iter().map(|o| o.path.as_str()).collect();
        assert_eq!(late.len(), paths.len());
        assert!(paths.contains(PACK));
        let bags: Bags = crate::prize_ammo::bags(&d, TOUR, "Bombs (10)").unwrap();
        for f in FLOWS {
            let o: &Out = late.iter().find(|o| o.path == format!("Event/EventFlow/{f}.bfevfl.zs")).unwrap();
            let b: Bf = Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let fl: &Flow = main(&b);
            assert!(fl.events.iter().any(|e| e.name.starts_with("OOTRR_PrizeBag")), "{f}");
            let rise: usize = named(fl, RISE).unwrap();
            assert_eq!(walk(fl, after_demo(fl), &[bags[0]]), rise, "{f}");
            assert_eq!(walk(fl, after_demo(fl), &[]), usize::from(rises(fl, rise).unwrap()), "{f}");
        }
        let o: &Out = late.iter().find(|o| o.path == PACK).unwrap();
        assert_eq!(slots(&rf.zs.decompress(&o.z).unwrap())[0].1, actor_path("Obj_Bomb"));
    }

    #[test]
    fn the_setting_off_wants_no_pack_and_on_wants_one_for_a_built_model() {
        let d: Data = Data::load().unwrap();
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        let place: BM<String, String> = [(TOUR.to_string(), "Boomerang".to_string())].into_iter().collect();
        let off: SeedFile = SeedFile::new("dig off", &st, "g", place.clone()).unwrap();
        assert_eq!(wanted(&d, &off, &BM::new()).unwrap(), None);
        st.set(crate::prize_text::SETTING, crate::settings::Value::Bool(true)).unwrap();
        let on: SeedFile = SeedFile::new("dig on", &st, "g", place).unwrap();
        assert!(wanted(&d, &on, &BM::new()).unwrap().is_some());
        let heart: SeedFile = SeedFile::new("dig heart", &st, "g", [(TOUR.to_string(), "Piece of Heart".to_string())].into_iter().collect()).unwrap();
        assert_eq!(wanted(&d, &heart, &BM::new()).unwrap(), None);
        assert_eq!(shown(&d, &heart, &BM::new()), None);
    }
}
