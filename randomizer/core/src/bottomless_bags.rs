pub mod pool;
#[cfg(test)]
mod seeds;
pub mod window;

use std::collections::BTreeSet as Set;
use std::path::Path as P;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::graft::{root, set_root};
use crate::ainb::start::actor_path;
use crate::ainb::{Ainb, Plug};
use crate::ap::saved::add_bools_with;
use crate::byml::Byml;
use crate::chest_slot::LIST;
use crate::custom_enemies::likelike_storage::{COUNT, GET_STRUCT, POUCH};
use crate::custom_enemies::readback as rb;
use crate::difficulty::hook::{both, flag, grow_heap, switch, ACTOR_INFO};
use crate::difficulty::regen::{counter, IDLE};
use crate::difficulty::spawn::LESS_S32;
use crate::error::{Error as E, Res};
use crate::now_playing::{PACKS, SCHEDULER};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::story_skip::stage_late_file;
use crate::start_items::table::{Bag, BOMBS, BOW, NUTS, SLING, STICKS};

pub const SETTING: &str = "bottomless_bags";
pub const NUM: u16 = 781;
pub const LABEL: &str = "bottomless bags";
pub const PLAYERS: [&str; 3] = ["Player_Adult", "Player_Base", "Player_Child"];
pub const HEAP_EXTRA: i32 = 0x20000;
pub const RETRY_FRAMES: f32 = 10.0;
pub const CAPACITY: &str = "PouchContentMaxNum";
const GET_BOOL: &str = "QueryGetNonStructGameDataBool";
const GET_INT: &str = "QueryGetGameDataInt";
const SUB_S32: &str = "QueryMathSubS32";
const FLAG_INPUT: &str = "GameDataFullName";
const VOID: &str = "const void";
const S32: usize = 0;
const BOOL: usize = 1;
const STR: usize = 3;
const PTR: usize = 5;
const PLAIN_LINKS: usize = 0;
const STR_LINKS: usize = 4;
const S32_LINKS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refill {
    pub flag: &'static str,
    pub ammo: &'static str,
    pub kind: Option<&'static str>,
}

const fn of(flag: &'static str, b: Bag) -> Refill {
    Refill { flag, ammo: b.ammo, kind: Some(b.kind) }
}

pub const REFILLS: [Refill; 6] = [
    of("OOTRR_Bottomless_Quiver", BOW),
    of("OOTRR_Bottomless_SeedBag", SLING),
    of("OOTRR_Bottomless_BombBag", BOMBS),
    of("OOTRR_Bottomless_StickBag", STICKS),
    of("OOTRR_Bottomless_NutBag", NUTS),
    Refill { flag: "OOTRR_Bottomless_BombchuBag", ammo: crate::bombchu_bag::CHU, kind: None },
];

fn text(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn no_index() -> Vec<u8> {
    (-1i32).to_le_bytes().to_vec()
}

fn reader<'a>(name: &'a str, seed: &'a str) -> Spec<'a> {
    let mut s: Spec = Spec::node(name, seed).prop(BOOL, "DispError", flag(false)).prop(BOOL, "OutputOnlyOnEnter", flag(false));
    s.role = QUERY;
    s
}

fn wired(a: &mut Ainb, s: &Spec) -> Res<usize> {
    let id: usize = a.add_node(s)?;
    for x in &s.ins {
        let name: u32 = a.pool.add(x.name);
        let Some(at) = a.params[id].group(PLAIN_LINKS).iter().position(|p| p.b == name) else {
            continue;
        };
        let to: usize = match x.k {
            S32 => S32_LINKS,
            STR => STR_LINKS,
            PTR => PLAIN_LINKS,
            _ => continue,
        };
        let link: Plug = a.params[id].remove_plug(PLAIN_LINKS, at)?;
        if x.k == PTR {
            let src: usize = link.a as usize;
            let out: u32 = a.pool.add("Value");
            let n: usize = a.params[src].group(to).len();
            a.params[src].add_plug(to, n, Plug { a: id as u32, b: out, extra: Vec::new() })?;
        } else {
            let n: usize = a.params[id].group(to).len();
            a.params[id].add_plug(to, n, link)?;
        }
    }
    Ok(id)
}

fn capacities(a: &mut Ainb) -> Res<usize> {
    let name: Vec<u8> = text(a, CAPACITY);
    let s: Spec = reader(GET_STRUCT, "ootrr bottomless capacities")
        .idle(S32, "GameDataIndex", no_index())
        .idle(BOOL, "IsDirect", flag(false))
        .constant(STR, FLAG_INPUT, name)
        .out_ptr("Value", VOID);
    wired(a, &s)
}

fn capped<'a>(s: Spec<'a>, name: &'a str, max: Option<usize>) -> Spec<'a> {
    match max {
        Some(m) => s.linked(S32, name, m, 0),
        None => s.constant(S32, name, crate::bombchu_bag::CAPACITY.to_le_bytes().to_vec()),
    }
}

fn refill(a: &mut Ainb, r: &Refill, caps: usize) -> Res<usize> {
    let seed = |n: &str| -> String { format!("{} {n}", r.flag) };
    let key: Vec<u8> = text(a, r.flag);
    let has: usize = wired(
        a,
        &reader(GET_BOOL, &seed("owned"))
            .constant(S32, "GameDataIndex", no_index())
            .idle(BOOL, "IsDirect", flag(false))
            .constant(STR, FLAG_INPUT, key)
            .out(BOOL, "Value"),
    )?;
    let max: Option<usize> = match r.kind {
        Some(k) => {
            let kind: Vec<u8> = text(a, k);
            let s: String = seed("capacity");
            let spec: Spec = reader(GET_INT, &s)
                .idle(S32, "GameDataIndex", no_index())
                .constant(STR, "GameDataName", kind)
                .linked_ptr("ParentStruct", VOID, caps)
                .out(S32, "Value");
            Some(wired(a, &spec)?)
        }
        None => None,
    };
    let ammo: Vec<u8> = text(a, r.ammo);
    let num: usize = wired(a, &Spec::query(COUNT, &seed("count")).idle(STR, "ActorName", ammo).out(S32, "Num"))?;
    let low: usize = wired(a, &capped(Spec::query(LESS_S32, &seed("low")).linked(S32, "S32", num, 0), "S32Base", max).out(BOOL, "Bool"))?;
    let gap: usize = wired(a, &capped(Spec::query(SUB_S32, &seed("missing")), "InputA", max).linked(S32, "InputB", num, 0).out(S32, "Result"))?;
    let actor: Vec<u8> = text(a, &actor_path(r.ammo));
    let reason: Vec<u8> = text(a, "Put");
    let add: usize = wired(
        a,
        &Spec::node(POUCH, &seed("add"))
            .prop(BOOL, "ExecuteEveryFrame", flag(false))
            .linked(S32, "Num", gap, 0)
            .idle(BOOL, "IsEquipDirect", flag(false))
            .idle(BOOL, "IsGetEvent", flag(false))
            .constant(STR, "Actor", actor)
            .constant(STR, "Reason", reason),
    )?;
    let wait: usize = a.add_node(&Spec::node(IDLE, &seed("wait")))?;
    let timer: usize = a.add_node(&counter(&seed("timer"), RETRY_FRAMES, true, wait, add))?;
    let full: usize = a.add_node(&Spec::node(IDLE, &seed("full")))?;
    let top_up: usize = a.add_node(&switch(&seed("top up"), low, timer, full))?;
    let off: usize = a.add_node(&Spec::node(IDLE, &seed("off")))?;
    a.add_node(&switch(&seed("gate"), has, top_up, off))
}

pub fn patch_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.find_els(GET_BOOL).into_iter().any(|i| REFILLS.iter().any(|r| a.in_str(i, FLAG_INPUT) == Some(r.flag))) {
        return Err(E::Format("bottomless bags: the player graph already refills ammo"));
    }
    let mut top: usize = root(&a).ok_or(E::Format("bottomless bags: the player graph has no root"))?;
    let caps: usize = capacities(&mut a)?;
    for r in &REFILLS {
        let one: usize = refill(&mut a, r, caps)?;
        top = a.add_node(&both(&format!("{} root", r.flag), top, one))?;
    }
    set_root(&mut a, top)?;
    rb::sound(&a, format_args!("{LABEL}: "), "; ")?;
    rb::graph(&a, rb::Keep::Links, E::Format("bottomless bags: the written graph does not read back"))
}

pub fn patch_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let old: &Entry = sarc::get(&es, SCHEDULER).ok_or(E::Format("bottomless bags: a player pack has no scheduler graph"))?;
    let new: Vec<u8> = patch_graph(&old.data)?;
    sarc::set(&mut es, SCHEDULER, new);
    sarc::write(&es)
}

pub fn patch_list(raw: &[u8], flags: &[(String, bool)]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    add_bools_with(&mut y, flags)?;
    y.write()
}

pub fn files() -> Vec<String> {
    let mut out: Vec<String> = PACKS.iter().map(|p| p.to_string()).collect();
    out.extend([ACTOR_INFO.to_string(), LIST.to_string(), crate::ap::WINDOW_FILE.to_string()]);
    out
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P, flags: &[(String, bool)]) -> Res<()> {
    for p in PACKS {
        stage_late_file(rf, late, work, p, patch_pack)?;
    }
    let who: Set<String> = PLAYERS.iter().map(|p| p.to_string()).collect();
    stage_late_file(rf, late, work, ACTOR_INFO, |raw| grow_heap(raw, &who, HEAP_EXTRA, LABEL))?;
    stage_late_file(rf, late, work, LIST, |raw| patch_list(raw, flags))?;
    for l in crate::hints::languages(rf)? {
        stage_late_file(rf, late, work, &l, window::texts)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Input};
    use crate::ap::saved::{hash, row};
    use crate::byml::Node;
    use std::path::PathBuf as PB;

    fn real() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(Romfs::open(&p).unwrap());
        }
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        None
    }

    fn source(a: &Ainb, i: usize, k: usize, name: &str) -> usize {
        usize::try_from(a.input(k, a.find_in(i, k, name).unwrap()).unwrap().src).unwrap()
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn check_refill(a: &Ainb, r: &Refill, gate: usize) {
        let has: usize = source(a, gate, BOOL, "Input");
        assert_eq!((a.el_name(has), a.in_str(has, FLAG_INPUT)), (GET_BOOL, Some(r.flag)));
        let [top_up, off]: [usize; 2] = kids(a, gate).try_into().unwrap();
        let low: usize = source(a, top_up, BOOL, "Input");
        let [timer, full]: [usize; 2] = kids(a, top_up).try_into().unwrap();
        let [wait, add]: [usize; 2] = kids(a, timer).try_into().unwrap();
        assert_eq!([off, full, wait].map(|i| a.el_name(i)), [IDLE; 3]);
        assert_eq!((a.prop_bool(timer, "IsLoop"), a.prop_f32(timer, "CountFrames")), (Some(true), Some(RETRY_FRAMES)));
        let num: usize = source(a, low, S32, "S32");
        assert_eq!((a.el_name(num), a.in_str(num, "ActorName")), (COUNT, Some(r.ammo)));
        let gap: usize = source(a, add, S32, "Num");
        assert_eq!((a.el_name(gap), source(a, gap, S32, "InputB")), (SUB_S32, num));
        let input = |i: usize, name: &str| -> Input { a.input(S32, a.find_in(i, S32, name).unwrap()).unwrap() };
        let (limit, from): (Input, Input) = (input(low, "S32Base"), input(gap, "InputA"));
        assert_eq!(limit.src, from.src);
        match r.kind {
            Some(k) => {
                let max: usize = source(a, low, S32, "S32Base");
                assert_eq!((a.el_name(max), a.in_str(max, "GameDataName")), (GET_INT, Some(k)));
                assert_eq!(a.in_str(source(a, max, PTR, "ParentStruct"), FLAG_INPUT), Some(CAPACITY));
            }
            None => {
                assert!(limit.src < 0, "Bombchus have a fixed limit");
                let fixed: Vec<u8> = crate::bombchu_bag::CAPACITY.to_le_bytes().to_vec();
                assert_eq!((limit.val, from.val), (fixed.clone(), fixed));
            }
        }
        assert_eq!((a.el_name(add), a.in_str(add, "Actor")), (POUCH, Some(actor_path(r.ammo).as_str())));
        assert_eq!(a.prop_bool(add, "ExecuteEveryFrame"), Some(false));
        let event: Vec<u8> = a.input(BOOL, a.find_in(add, BOOL, "IsGetEvent").unwrap()).unwrap().val;
        assert_eq!(event, flag(false), "no get window");
    }

    fn check_links(a: &Ainb, from: usize) {
        for i in from..a.els.len() {
            for k in 0..6 {
                for g in a.input_ids(i, k) {
                    let x: Input = a.input(k, g).unwrap();
                    let Ok(src) = usize::try_from(x.src) else {
                        continue;
                    };
                    let ahead: Vec<usize> = (0..10).filter(|&n| a.params[i].group(n).iter().any(|p| p.a as usize == src && p.b == x.name)).collect();
                    let back: bool = a.params[src].group(PLAIN_LINKS).iter().any(|p| p.a as usize == i);
                    let want: (Vec<usize>, bool) = match k {
                        S32 => (vec![S32_LINKS], false),
                        STR => (vec![STR_LINKS], false),
                        PTR => (Vec::new(), true),
                        _ => (vec![PLAIN_LINKS], false),
                    };
                    assert_eq!((ahead, back), want, "element {i} {} input {}", a.el_name(i), a.s(x.name));
                }
            }
        }
    }

    #[test]
    fn the_capacity_names_are_the_flags_the_starting_items_already_write() {
        for b in [BOW, SLING, BOMBS, STICKS, NUTS] {
            assert_eq!(format!("{:#010x}", hash(&format!("{CAPACITY}.{}", b.kind))), b.max, "{}", b.kind);
        }
        let flags: Set<&str> = REFILLS.iter().map(|r| r.flag).collect();
        assert_eq!(flags.len(), REFILLS.len());
    }

    #[test]
    fn every_player_pack_gets_the_same_sound_refill_graph_beside_the_old_root() {
        let Some(mut rf) = real() else {
            return;
        };
        let mut graphs: Vec<Vec<u8>> = Vec::new();
        for p in PACKS {
            let raw: Vec<u8> = rf.read_zs(p).unwrap();
            let old: Vec<Entry> = sarc::parse(&raw).unwrap();
            let new: Vec<Entry> = sarc::parse(&patch_pack(&raw).unwrap()).unwrap();
            assert_eq!(old.len(), new.len());
            for e in old.iter().filter(|e| e.name != SCHEDULER) {
                assert!(sarc::get(&new, &e.name).unwrap().data == e.data, "{p}: {} changed", e.name);
            }
            graphs.push(sarc::get(&new, SCHEDULER).unwrap().data.clone());
        }
        assert!(graphs.iter().all(|g| *g == graphs[0]), "the copies must stay the same");
        let raw: Vec<u8> = sarc::get(&sarc::parse(&rf.read_zs(PACKS[0]).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
        let was: Ainb = Ainb::parse(&raw).unwrap();
        let a: Ainb = Ainb::parse(&graphs[0]).unwrap();
        assert_eq!(audit(&a), Vec::<String>::new());
        assert_eq!(a.write().unwrap(), graphs[0]);
        assert_eq!(a.els[..was.els.len()].iter().map(|e| &e[0x2c..0x3c]).collect::<Vec<&[u8]>>(), was.els.iter().map(|e| &e[0x2c..0x3c]).collect::<Vec<&[u8]>>());
        let mut top: usize = root(&a).unwrap();
        for r in REFILLS.iter().rev() {
            let [before, gate]: [usize; 2] = kids(&a, top).try_into().unwrap();
            check_refill(&a, r, gate);
            top = before;
        }
        assert_eq!(top, root(&was).unwrap(), "the game's own root still runs");
        check_links(&a, was.els.len());
        assert!(patch_graph(&graphs[0]).is_err(), "a second patch is refused");
    }

    #[test]
    fn the_flags_are_saved_and_every_player_gets_heap_room() {
        let Some(mut rf) = real() else {
            return;
        };
        let before: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let work: PB = std::env::temp_dir().join("ootrr-bottomless-stage");
        let flags: Vec<(String, bool)> = REFILLS.iter().map(|r| (r.flag.to_string(), false)).collect();
        let mut outs: Vec<Out> = Vec::new();
        stage(&mut rf, &mut outs, &work, &flags).unwrap();
        assert_eq!(outs[..5].iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), [PACKS[0], PACKS[1], PACKS[2], ACTOR_INFO, LIST]);
        assert_eq!(outs.len(), 5 + crate::hints::languages(&rf).unwrap().len());
        let list: Byml = Byml::parse(&rf.zs.decompress(&outs[4].z).unwrap()).unwrap();
        let bools: &[Node] = list.root.get("Data").unwrap().get("Bool").unwrap().as_arr().unwrap();
        let ours: Vec<Node> = REFILLS.iter().map(|r| row(r.flag)).collect();
        assert_eq!(&bools[bools.len() - REFILLS.len()..], ours.as_slice());
        let after: Byml = Byml::parse(&rf.zs.decompress(&outs[3].z).unwrap()).unwrap();
        for p in PLAYERS {
            let heap = |y: &Byml| -> i32 { crate::qol::bunny::heap_of(y, p).unwrap() };
            assert_eq!(heap(&after), heap(&before) + HEAP_EXTRA, "{p}");
        }
    }
}
