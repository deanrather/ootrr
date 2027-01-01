use std::collections::BTreeSet as BS;
use std::path::Path as P;

use super::Look;
use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, graft, Ainb, Plug};
use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::difficulty::fairy_cutscene::{has_hash, ram_bool_row, ram_vec3_row};
use crate::difficulty::hook::{flag, grow_heap, switch, GLOBAL, PARALLEL};
use crate::error::{Error as E, Res};
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::ACTOR_INFO;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::{edit_staged, Out};

pub const SMASH_POS: &str = "Ootrr_SmashPos";
pub const SMASH_HOME: &str = "Ootrr_SmashHome";
pub const SMASH_VALID: &str = "Ootrr_SmashValid";
pub const POT_GRAPH: &str = "AI/Obj_Pot.root.ainb";
pub const DROP_GRAPH: &str = "AI/DropItem.root.ainb";
pub const HEAP_EXTRA: i32 = 0x4000;
pub const DROP_HEAP_EXTRA: i32 = 0xC000;

pub const HOLDERS: [&str; 21] = [
    "Obj_LiftRock_A_01",
    "Obj_LiftRock_A_03",
    "Obj_Plant_Grass_A_01",
    "Obj_Plant_Grass_A_01_Respawn",
    "Obj_Plant_Grass_A_03",
    "Obj_Pot_A_01",
    "Obj_Pot_A_02",
    "Obj_Pot_A_02_Respawn",
    "Obj_Pot_A_03",
    "Obj_Pot_A_03_Dream",
    "Obj_Pot_A_04",
    "Obj_Pot_A_05",
    "Obj_Pot_A_05_Dream",
    "Obj_Pot_A_05_Respawn",
    "Obj_Pot_A_06",
    "Obj_Pot_A_06_Dream",
    "Obj_Pot_A_07",
    "Obj_Pot_A_07_Respawn",
    "Obj_Pot_A_08",
    "Obj_Pot_A_08_Respawn",
    "Pot",
];

pub const DROPS: [&str; 44] = [
    "Obj_Armor_Goron",
    "Obj_Armor_Zora",
    "Obj_ArrowBundle_Large",
    "Obj_ArrowBundle_Medium",
    "Obj_ArrowBundle_Small",
    "Obj_Arrow_Fire",
    "Obj_Bomb",
    "Obj_Bombchu",
    "Obj_Bottle_Letter",
    "Obj_DekuNut",
    "Obj_DekuSeed",
    "Obj_DekuStick",
    "Obj_Dungeon_SmallKey",
    "Obj_Dungeon_SmallKey_GerudoFortress_01",
    "Obj_Dungeon_SmallKey_GerudoFortress_02",
    "Obj_Dungeon_SmallKey_GerudoFortress_03",
    "Obj_Dungeon_SmallKey_GerudoFortress_04",
    "Obj_GerudoValley_Heart_Piece",
    "Obj_Heart",
    "Obj_Heart_Container",
    "Obj_Heart_InWater",
    "Obj_Heart_Piece",
    "Obj_Heart_Piece_Digging_Hole",
    "Obj_Heart_Piece_MiniGame",
    "Obj_Heart_Shootable",
    "Obj_Item_Base",
    "Obj_MagicJar_Large",
    "Obj_MagicJar_Small",
    "Obj_Mask_Amiibo0",
    "Obj_Mask_Amiibo1",
    "Obj_MiniGame_SmallKey",
    "Obj_Ocarina_Time",
    "Obj_Rupee_Blue",
    "Obj_Rupee_Gold",
    "Obj_Rupee_Green",
    "Obj_Rupee_Purple",
    "Obj_Rupee_Red",
    "Obj_Rupee_Silver",
    "Obj_ScrubBusinessSeed",
    "Obj_Shield_Deku",
    "Obj_Shield_Hylian",
    "Obj_SinkingLure",
    "Obj_Token_Gold",
    "Obj_ZoraDomain_DivingGame_A_01",
];

const SET_BOOL: &str = "OneShotSetNonStructGameDataBool";
const GET_BOOL: &str = "QueryGetNonStructGameDataBool";
const SET_VEC3: &str = "OneShotSetNonStructGameDataVector3";
const GET_VEC3: &str = "QueryGetNonStructGameDataVector3";
const FORCE_POS: &str = "ExecuteActorForceSetPos";
const OWN_POS: &str = "QueryActorGetPosition";
const HOME_POS: &str = "QueryActorGetHomePosition";
const ANY: &str = "QueryGenericMultiBool";
const ANY_MODE: i32 = 0;
const IS_FALL: &str = "QueryLiftableIsFall";
const IS_THROWN: &str = "QueryLiftableIsThrownState";
const DISTANCE: &str = "QueryMathCalcVectorDistance";
const LESS: &str = "QueryMathLessF32";
const ADD: &str = "QueryMathAddVector3f";
const TIMER: &str = "SelectorGenericFrameCounter";
const BUSY: &str = "ExecuteGenericSetResultBusy";
const NOTHING: &str = "OneshotDoNothing";
const DROP_BOUND: &str = "ExecuteDropBound";
const POT_RUN: &str = "ExecutePot";
const BOTH: &str = "QueryLogicalConjunction";
const DIFFERS: &str = "QueryMathNotEqualS32";
const RAY: &str = "QueryPhysicsRayCastDistanceToGroundFromPosition";
const TOKEN_RUN: &str = "ExecuteKeepStandingPosture";

const INT: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const VEC3: usize = 4;
const RADIUS: f32 = 3.0;
const RAISE: [f32; 3] = [0.0, 0.35, 0.0];
const RAY_RAISE: [f32; 3] = [0.0, 0.5, 0.0];
const RAY_LENGTH: f32 = 3.5;
const REACH: f32 = 15.0;
const WATER: i32 = 28;
const WINDOW: f32 = 3.0;
const HIT_AT: i16 = 1;

const OWN_ROOTS: [(&str, &str, &str); 4] = [
    ("Obj_GerudoValley_Heart_Piece", "AI/Obj_Heart_Piece.root.ainb", DROP_BOUND),
    ("Obj_Heart_Piece", "AI/Obj_Heart_Piece.root.ainb", DROP_BOUND),
    ("Obj_Heart_Piece_Digging_Hole", "AI/Obj_Heart_Piece.root.ainb", DROP_BOUND),
    ("Obj_Token_Gold", "AI/Item_Token_Gold.root.ainb", TOKEN_RUN),
];

pub fn sources() -> Vec<String> {
    HOLDERS.iter().copied().chain(OWN_ROOTS.iter().map(|r| r.0)).map(pack_of).chain([GLOBAL.to_string()]).collect()
}

fn bad(what: &str) -> E {
    E::Msg(format!("smash spot: {what}, the game files differ"))
}

fn index() -> Vec<u8> {
    (-1i32).to_le_bytes().to_vec()
}

fn open(raw: &[u8], what: &str, runs: &str) -> Res<(Ainb, usize)> {
    let a: Ainb = Ainb::parse(raw)?;
    if a.find_els(SET_BOOL).into_iter().any(|i| a.in_str(i, "GameDataFullName") == Some(SMASH_VALID)) {
        return Err(E::Msg(format!("smash spot: the {what} graph is already patched")));
    }
    let root: usize = graft::root(&a).filter(|&i| a.el_type(i) == PARALLEL).ok_or_else(|| bad(&format!("the {what} graph has no parallel root")))?;
    if a.find_els(runs).is_empty() {
        return Err(bad(&format!("the {what} graph does not run {runs}")));
    }
    Ok((a, root))
}

fn close(mut a: Ainb, root: usize, child: usize, what: &str) -> Res<Vec<u8>> {
    let at: usize = a.params[root].group(2).len();
    let empty: u32 = a.pool.add("");
    a.params[root].add_plug(2, at, Plug { a: child as u32, b: empty, extra: Vec::new() })?;
    let faults: Vec<String> = audit(&a);
    if !faults.is_empty() {
        return Err(E::Msg(format!("smash spot: {what}: {}", faults.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Msg(format!("smash spot: the {what} graph does not round-trip")));
    }
    Ok(out)
}

fn nothing(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::node(NOTHING, seed).prop(1, "ExecuteEveryFrame", flag(false)))
}

fn group(a: &mut Ainb, seed: &str, kids: &[usize]) -> Res<usize> {
    let s: Spec = Spec::composite(PARALLEL, seed).prop(0, "EndPolicy", vec![0; 4]).prop(0, "ResultPolicy", vec![0; 4]);
    a.add_node(&kids.iter().fold(s, |s, &k| s.kid(k, "")))
}

fn set_valid(a: &mut Ainb, seed: &str, v: bool, every: bool) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(SMASH_VALID).to_le_bytes().to_vec();
    a.add_node(
        &Spec::node(SET_BOOL, seed)
            .prop(1, "ExecuteEveryFrame", flag(every))
            .constant(0, "GameDataIndex", index())
            .constant(1, "Value", flag(v))
            .constant(3, "GameDataFullName", key),
    )
}

fn set_spot(a: &mut Ainb, seed: &str, name: &str, from: usize, out: &str) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let i: usize = a.add_node(
        &Spec::node(SET_VEC3, seed)
            .prop(1, "ExecuteEveryFrame", flag(true))
            .constant(0, "GameDataIndex", index())
            .constant(3, "GameDataFullName", key)
            .idle(VEC3, "Value", vec![0; 12]),
    )?;
    a.feed(i, VEC3, "Value", from, out)?;
    Ok(i)
}

fn read(a: &mut Ainb, node: &str, seed: &str, name: &str, k: usize) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(node, seed)
        .prop(1, "DispError", flag(false))
        .prop(1, "OutputOnlyOnEnter", flag(false))
        .idle(0, "GameDataIndex", index())
        .idle(1, "IsDirect", flag(false))
        .constant(3, "GameDataFullName", key)
        .spare(k, "Value");
    s.role = QUERY;
    a.add_node(&s)
}

fn in_flight(a: &Ainb) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(ANY).into_iter().filter(|&i| a.prop_s32(i, "Mode") == Some(ANY_MODE)).collect();
    let [one] = hits[..] else {
        return Err(bad("the pot graph does not ask once whether the pot is in flight"));
    };
    let asked: BS<&str> = (0..a.els.len()).filter(|&q| a.query_pos(q).is_some_and(|p| a.queries_listed(one).contains(&(p as u16)))).map(|q| a.el_name(q)).collect();
    if asked != BS::from([IS_FALL, IS_THROWN]) {
        return Err(bad("the pot graph asks for its flight another way"));
    }
    Ok(one)
}

pub fn patch_pot(raw: &[u8]) -> Res<Vec<u8>> {
    let (mut a, root): (Ainb, usize) = open(raw, "pot", POT_RUN)?;
    let flying: usize = in_flight(&a)?;
    let own: usize = a.add_node(&Spec::query(OWN_POS, "ootrr smash pot position").spare(VEC3, "Position"))?;
    let home: usize = a.add_node(&Spec::query(HOME_POS, "ootrr smash pot home").spare(VEC3, "HomePosition"))?;
    let set_pos: usize = set_spot(&mut a, "ootrr smash write position", SMASH_POS, own, "Position")?;
    let set_home: usize = set_spot(&mut a, "ootrr smash write home", SMASH_HOME, home, "HomePosition")?;
    let valid: usize = set_valid(&mut a, "ootrr smash write valid", true, true)?;
    let hold: usize = a.add_node(&Spec::node(BUSY, "ootrr smash write hold"))?;
    let write: usize = group(&mut a, "ootrr smash write", &[set_pos, set_home, valid, hold])?;
    let rest: usize = nothing(&mut a, "ootrr smash pot rest")?;
    let pick: usize = a.add_node(&switch("ootrr smash pot in flight", flying, write, rest))?;
    close(a, root, pick, "pot")
}

fn bytes(v: [f32; 3]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn both(a: &mut Ainb, seed: &str, x: (usize, i16), y: (usize, i16)) -> Res<usize> {
    a.add_node(&Spec::query(BOTH, seed).linked(BOOL, "ValueA", x.0, x.1).linked(BOOL, "ValueB", y.0, y.1).out(BOOL, "Result"))
}

fn raised(a: &mut Ainb, seed: &str, from: usize, out: &str, by: [f32; 3]) -> Res<usize> {
    let i: usize = a.add_node(&Spec::query(ADD, seed).idle(VEC3, "InputA", vec![0; 12]).constant(VEC3, "InputB", bytes(by)).spare(VEC3, "Result"))?;
    a.feed(i, VEC3, "InputA", from, out)?;
    Ok(i)
}

fn within(a: &mut Ainb, seed: &str, from: (usize, &str), to: (usize, &str), most: f32) -> Res<usize> {
    let far_seed: String = format!("{seed} distance");
    let mut s: Spec = Spec::node(DISTANCE, &far_seed)
        .prop(BOOL, "IsCalcSquareDistance", flag(false))
        .prop(BOOL, "IsCalcXZDistance", flag(false))
        .prop(BOOL, "OutputOnlyOnEnter", flag(false))
        .idle(VEC3, "FromVector", vec![0; 12])
        .idle(VEC3, "ToVector", vec![0; 12])
        .out(F32, "F32");
    s.role = QUERY;
    let apart: usize = a.add_node(&s)?;
    a.feed(apart, VEC3, "FromVector", from.0, from.1)?;
    a.feed(apart, VEC3, "ToVector", to.0, to.1)?;
    a.add_node(&Spec::query(LESS, seed).linked(F32, "F32", apart, 0).constant(F32, "F32Base", most.to_le_bytes().to_vec()).out(BOOL, "Bool"))
}

fn safe(a: &mut Ainb, home: usize, goal: usize) -> Res<usize> {
    let near: usize = within(a, "ootrr smash in reach", (home, "HomePosition"), (goal, "Result"), REACH)?;
    let top: usize = raised(a, "ootrr smash ray start", goal, "Result", RAY_RAISE)?;
    let mut s: Spec = Spec::node(RAY, "ootrr smash ray")
        .prop(BOOL, "CalcOnce", flag(false))
        .prop(BOOL, "OutputOnlyOnEnter", flag(false))
        .idle(BOOL, "IsIncludeWater", flag(false))
        .idle(BOOL, "IsNoHitGroundObject", flag(false))
        .idle(BOOL, "IsOnlyGroundAndObjectAndWater", flag(false))
        .constant(F32, "RayLength", RAY_LENGTH.to_le_bytes().to_vec())
        .idle(F32, "YOffset", vec![0; 4])
        .idle(VEC3, "Position", vec![0; 12])
        .out(INT, "HitMaterial")
        .spare(BOOL, "IsLastMotionStatic")
        .out(BOOL, "IsRayHitGround")
        .spare(F32, "DistanceToGround")
        .spare(F32, "GroundHeight")
        .spare(VEC3, "GroundHitNormal")
        .spare(VEC3, "GroundHitPos");
    s.role = QUERY;
    let ray: usize = a.add_node(&s)?;
    a.feed(ray, VEC3, "Position", top, "Result")?;
    let dry: usize = a.add_node(&Spec::query(DIFFERS, "ootrr smash dry").linked(INT, "S32", ray, 0).constant(INT, "S32Base", WATER.to_le_bytes().to_vec()).out(BOOL, "Bool"))?;
    let floor: usize = both(a, "ootrr smash floor", (ray, HIT_AT), (near, 0))?;
    both(a, "ootrr smash safe", (floor, 0), (dry, 0))
}

fn go_if_safe(a: &mut Ainb, home: usize, goal: usize) -> Res<usize> {
    let sure: usize = safe(a, home, goal)?;
    let step: usize = a.add_node(&Spec::node(FORCE_POS, "ootrr smash move").idle(VEC3, "Destination", vec![0; 12]))?;
    a.feed(step, VEC3, "Destination", goal, "Result")?;
    let hold: usize = a.add_node(&Spec::node(BUSY, "ootrr smash move hold"))?;
    let go: usize = group(a, "ootrr smash go", &[step, hold])?;
    let stay: usize = a.add_node(&Spec::node(BUSY, "ootrr smash stay"))?;
    a.add_node(&switch("ootrr smash is safe", sure, go, stay))
}

pub fn patch_drop(raw: &[u8]) -> Res<Vec<u8>> {
    patch_pickup(raw, DROP_BOUND)
}

fn patch_pickup(raw: &[u8], runs: &str) -> Res<Vec<u8>> {
    let (mut a, root): (Ainb, usize) = open(raw, "pickup", runs)?;
    let valid: usize = read(&mut a, GET_BOOL, "ootrr smash read valid", SMASH_VALID, 1)?;
    a.read_out(valid, 1, "Value")?;
    let spot: usize = read(&mut a, GET_VEC3, "ootrr smash read position", SMASH_POS, VEC3)?;
    let from: usize = read(&mut a, GET_VEC3, "ootrr smash read home", SMASH_HOME, VEC3)?;
    let home: usize = a.add_node(&Spec::query(HOME_POS, "ootrr smash pickup home").spare(VEC3, "HomePosition"))?;
    let near: usize = within(&mut a, "ootrr smash near", (from, "Value"), (home, "HomePosition"), RADIUS)?;
    let mine: usize = both(&mut a, "ootrr smash is mine", (valid, 0), (near, 0))?;
    let goal: usize = raised(&mut a, "ootrr smash goal", spot, "Value", RAISE)?;
    let go: usize = go_if_safe(&mut a, home, goal)?;
    let other: usize = a.add_node(&Spec::node(BUSY, "ootrr smash no message"))?;
    let ask: usize = a.add_node(&switch("ootrr smash has message", mine, go, other))?;
    let clear: usize = set_valid(&mut a, "ootrr smash clear", false, false)?;
    let timer: usize = a.add_node(
        &Spec::node(TIMER, "ootrr smash window")
            .prop(1, "IsCountUpdateOnReset", flag(false))
            .prop(1, "IsLoop", flag(false))
            .prop(1, "NoChangeWhenChildIsBusy", flag(false))
            .prop(1, "SelectChildOnEnterOnly", flag(false))
            .prop(2, "CountFrames", WINDOW.to_le_bytes().to_vec())
            .prop(2, "RandomAddCountFrames", 0f32.to_le_bytes().to_vec())
            .spare(2, "CurrentFrame")
            .spare(2, "FinishFrame")
            .kid(ask, "NotFinish")
            .kid(clear, "Finish"),
    )?;
    close(a, root, timer, "pickup")
}

pub fn patch_game_data(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for (name, table, row) in [
        (SMASH_POS, "Vector3", ram_vec3_row(SMASH_POS)),
        (SMASH_HOME, "Vector3", ram_vec3_row(SMASH_HOME)),
        (SMASH_VALID, "Bool", ram_bool_row(SMASH_VALID)),
    ] {
        if has_hash(&y, saved::hash(name)) {
            return Err(E::Msg(format!("smash spot: {name} already has a game data row")));
        }
        let rows: &mut Vec<Node> = y.root.get_mut("Data").and_then(|d| d.get_mut(table)).and_then(|t| t.as_arr_mut()).ok_or_else(|| bad(&format!("the game data has no {table} table")))?;
        rows.push(row);
    }
    y.write()
}

fn patch_entry(raw: &[u8], name: &str, f: impl Fn(&[u8]) -> Res<Vec<u8>>) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &mut Entry = es.iter_mut().find(|e| e.name == name).ok_or_else(|| bad(&format!("a pack has no {name}")))?;
    e.data = f(&e.data)?;
    sarc::write(&es)
}

pub fn patch_twin(es: &mut [Entry]) -> Res<()> {
    if let Some(e) = es.iter_mut().find(|e| e.name == POT_GRAPH) {
        e.data = patch_pot(&e.data)?;
    }
    Ok(())
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, looks: &[Look]) -> Res<()> {
    for name in HOLDERS {
        edit_staged(rf, outs, work, &pack_of(name), true, |raw| patch_entry(raw, POT_GRAPH, patch_pot))?;
    }
    for (name, graph, runs) in OWN_ROOTS {
        edit_staged(rf, outs, work, &pack_of(name), true, |raw| patch_entry(raw, graph, |g| patch_pickup(g, runs)))?;
    }
    edit_staged(rf, outs, work, GLOBAL, true, |raw| patch_entry(raw, DROP_GRAPH, patch_drop))?;
    edit_staged(rf, outs, work, LIST, true, patch_game_data)?;
    let twins: Vec<String> = looks.iter().filter(|l| HOLDERS.contains(&l.kind.from)).map(|l| l.name()).collect();
    let pots: BS<String> = HOLDERS.iter().map(|n| n.to_string()).chain(twins).collect();
    let drops: BS<String> = DROPS.iter().map(|n| n.to_string()).collect();
    edit_staged(rf, outs, work, ACTOR_INFO, true, |raw| grow_heap(&grow_heap(raw, &pots, HEAP_EXTRA, "smash spot")?, &drops, DROP_HEAP_EXTRA, "smash spot"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pickup_pack::rows;
    use crate::pot_slice::twin::{looks, pack};

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn graph(rf: &mut Romfs, pack: &str, name: &str) -> Vec<u8> {
        sarc::get(&sarc::parse(&rf.read_zs(pack).unwrap()).unwrap(), name).unwrap().data.clone()
    }

    fn kid(a: &Ainb, i: usize, name: &str) -> usize {
        a.params[i].group(2).iter().find(|p| a.pool.get(p.b) == Some(name)).unwrap().a as usize
    }

    fn last(a: &Ainb) -> usize {
        a.params[graft::root(a).unwrap()].group(2).last().unwrap().a as usize
    }

    fn src(a: &Ainb, i: usize, k: usize, name: &str) -> (usize, bool) {
        let x: crate::ainb::Input = a.input(k, a.find_in(i, k, name).unwrap()).unwrap();
        let from: usize = usize::try_from(x.src).unwrap();
        (from, a.out_word(from, k, x.plug as usize).unwrap() & crate::ainb::build::LINKED != 0)
    }

    fn names(a: &Ainb, i: usize) -> Vec<&str> {
        a.params[i].group(2).iter().map(|p| a.el_name(p.a as usize)).collect()
    }

    #[test]
    fn feat_a_pot_in_flight_writes_its_place_and_its_home_every_frame() {
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = graph(&mut rf, &pack_of("Obj_Pot_A_01"), POT_GRAPH);
        let out: Vec<u8> = patch_pot(&raw).unwrap();
        let (was, a): (Ainb, Ainb) = (Ainb::parse(&raw).unwrap(), Ainb::parse(&out).unwrap());
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let root: usize = graft::root(&a).unwrap();
        assert_eq!(a.params[root].group(2).len(), was.params[root].group(2).len() + 1);
        let pick: usize = last(&a);
        assert_eq!(src(&a, pick, 1, "Input"), (in_flight(&a).unwrap(), true));
        assert_eq!(a.el_name(kid(&a, pick, "False")), NOTHING);
        let write: usize = kid(&a, pick, "True");
        assert_eq!(names(&a, write), [SET_VEC3, SET_VEC3, SET_BOOL, BUSY]);
        let kids: Vec<usize> = a.params[write].group(2).iter().map(|p| p.a as usize).collect();
        for (i, flag, from) in [(kids[0], SMASH_POS, OWN_POS), (kids[1], SMASH_HOME, HOME_POS)] {
            assert_eq!(a.in_str(i, "GameDataFullName"), Some(flag));
            assert_eq!(a.prop_bool(i, "ExecuteEveryFrame"), Some(true));
            let (q, read): (usize, bool) = src(&a, i, VEC3, "Value");
            assert_eq!((a.el_name(q), read), (from, true));
            assert!(a.queries_listed(i).contains(&(a.query_pos(q).unwrap() as u16)));
        }
        assert_eq!((a.in_str(kids[2], "GameDataFullName"), a.prop_bool(kids[2], "ExecuteEveryFrame")), (Some(SMASH_VALID), Some(true)));
        assert!(patch_pot(&out).is_err());
    }

    #[test]
    fn feat_a_fresh_pickup_moves_to_the_smash_spot_of_its_own_pot_and_clears_the_message() {
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = graph(&mut rf, GLOBAL, DROP_GRAPH);
        let out: Vec<u8> = patch_drop(&raw).unwrap();
        let a: Ainb = Ainb::parse(&out).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let timer: usize = last(&a);
        assert_eq!((a.el_name(timer), a.prop_f32(timer, "CountFrames")), (TIMER, Some(WINDOW)));
        let clear: usize = kid(&a, timer, "Finish");
        assert_eq!((a.el_name(clear), a.in_str(clear, "GameDataFullName")), (SET_BOOL, Some(SMASH_VALID)));
        assert_eq!(a.input(1, a.find_in(clear, 1, "Value").unwrap()).unwrap().val, flag(false));
        let ask: usize = kid(&a, timer, "NotFinish");
        assert_eq!(a.el_name(kid(&a, ask, "False")), BUSY);
        let (mine, read): (usize, bool) = src(&a, ask, 1, "Input");
        assert_eq!((a.el_name(mine), read), (BOTH, true));
        let (valid, read): (usize, bool) = src(&a, mine, 1, "ValueA");
        assert_eq!((a.el_name(valid), a.in_str(valid, "GameDataFullName"), read), (GET_BOOL, Some(SMASH_VALID), true));
        let (near, read): (usize, bool) = src(&a, mine, 1, "ValueB");
        assert_eq!((a.el_name(near), number(&a, near, F32, "F32Base"), read), (LESS, RADIUS.to_le_bytes().to_vec(), true));
        let (apart, read): (usize, bool) = src(&a, near, 2, "F32");
        assert_eq!((a.el_name(apart), read), (DISTANCE, true));
        let (from, read_from): (usize, bool) = src(&a, apart, VEC3, "FromVector");
        let (to, read_to): (usize, bool) = src(&a, apart, VEC3, "ToVector");
        assert_eq!((a.in_str(from, "GameDataFullName"), a.el_name(to), read_from && read_to), (Some(SMASH_HOME), HOME_POS, true));
        let (spot, read): (usize, bool) = src(&a, guarded(&a, kid(&a, ask, "True")), VEC3, "InputA");
        assert_eq!((a.in_str(spot, "GameDataFullName"), read), (Some(SMASH_POS), true));
        eprintln!("pickup graph: {} bytes, was {}", out.len(), raw.len());
        assert_eq!(a.write().unwrap(), out);
        assert!(patch_drop(&out).is_err());
    }

    fn number(a: &Ainb, i: usize, k: usize, name: &str) -> Vec<u8> {
        a.input(k, a.find_in(i, k, name).unwrap()).unwrap().val
    }

    fn guarded(a: &Ainb, gate: usize) -> usize {
        assert_eq!(a.el_name(kid(a, gate, "False")), BUSY);
        let go: usize = kid(a, gate, "True");
        assert_eq!(names(a, go), [FORCE_POS, BUSY]);
        let goal: usize = src(a, a.params[go].group(2)[0].a as usize, VEC3, "Destination").0;
        let sure: usize = src(a, gate, BOOL, "Input").0;
        let (floor, dry): (usize, usize) = (src(a, sure, BOOL, "ValueA").0, src(a, sure, BOOL, "ValueB").0);
        assert!([sure, floor].iter().all(|&i| a.el_name(i) == BOTH));
        let (ray, near): (usize, usize) = (src(a, floor, BOOL, "ValueA").0, src(a, floor, BOOL, "ValueB").0);
        let hit: crate::ainb::Input = a.input(BOOL, a.find_in(floor, BOOL, "ValueA").unwrap()).unwrap();
        let word: u32 = a.out_word(ray, BOOL, hit.plug as usize).unwrap();
        assert_eq!((a.el_name(ray), a.pool.get(word & !crate::ainb::build::LINKED)), (RAY, Some("IsRayHitGround")));
        assert_eq!((number(a, ray, BOOL, "IsIncludeWater"), number(a, ray, F32, "RayLength")), (flag(false), RAY_LENGTH.to_le_bytes().to_vec()));
        assert_eq!(a.input(BOOL, a.find_in(ray, BOOL, "IsIncludeWater").unwrap()).unwrap().flags, crate::ainb::build::IDLE);
        let top: usize = src(a, ray, VEC3, "Position").0;
        assert_eq!((src(a, top, VEC3, "InputA"), number(a, top, VEC3, "InputB")), ((goal, true), bytes(RAY_RAISE)));
        assert_eq!((a.el_name(dry), src(a, dry, INT, "S32"), number(a, dry, INT, "S32Base")), (DIFFERS, (ray, true), WATER.to_le_bytes().to_vec()));
        assert_eq!((a.el_name(near), number(a, near, F32, "F32Base")), (LESS, REACH.to_le_bytes().to_vec()));
        let apart: usize = src(a, near, F32, "F32").0;
        assert_eq!((a.el_name(src(a, apart, VEC3, "FromVector").0), src(a, apart, VEC3, "ToVector")), (HOME_POS, (goal, true)));
        goal
    }

    #[test]
    fn feat_heart_pieces_and_gold_tokens_follow_the_smash_spot_too() {
        let Some(mut rf) = real() else { return };
        for (name, path, runs) in OWN_ROOTS {
            let raw: Vec<u8> = graph(&mut rf, &pack_of(name), path);
            let out: Vec<u8> = patch_pickup(&raw, runs).unwrap();
            let (was, a): (Ainb, Ainb) = (Ainb::parse(&raw).unwrap(), Ainb::parse(&out).unwrap());
            assert!(audit(&a).is_empty(), "{name} {:?}", audit(&a));
            let root: usize = graft::root(&a).unwrap();
            assert_eq!(a.params[root].group(2).len(), was.params[root].group(2).len() + 1, "{name}");
            let ask: usize = kid(&a, last(&a), "NotFinish");
            let (spot, read): (usize, bool) = src(&a, guarded(&a, kid(&a, ask, "True")), VEC3, "InputA");
            assert_eq!((a.in_str(spot, "GameDataFullName"), read), (Some(SMASH_POS), true), "{name}");
        }
    }

    #[test]
    fn feat_every_copy_of_the_pot_graph_is_patched_alike_and_every_file_has_room() {
        let Some(mut rf) = real() else { return };
        let all: Vec<Look> = looks().collect();
        let work: std::path::PathBuf = std::env::temp_dir().join("ootrr-smash-spot-none");
        let mut outs: Vec<Out> = Vec::new();
        pack::stage(&mut rf, &work, &mut outs, &all).unwrap();
        stage(&mut rf, &work, &mut outs, &all).unwrap();
        let mut copies: BS<Vec<u8>> = BS::new();
        let mut count: usize = 0;
        for o in outs.iter().filter(|o| o.path.starts_with("Pack/Actor/")) {
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            if let Some(e) = sarc::get(&es, POT_GRAPH) {
                copies.insert(e.data.clone());
                count += 1;
            }
        }
        let twins: usize = all.iter().filter(|l| HOLDERS.contains(&l.kind.from)).count();
        assert_eq!((copies.len(), count), (1, HOLDERS.len() + twins));
        let base: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        let mut table: crate::rsizetable::Rst = base.clone();
        for o in &outs {
            crate::staging::grow_out(&mut rf, &mut table, o).unwrap();
        }
        for path in [POT_GRAPH, DROP_GRAPH, OWN_ROOTS[0].1, OWN_ROOTS[3].1, GLOBAL, LIST] {
            assert!(table.get(path).unwrap() > base.get(path).unwrap(), "{path}");
        }
        let was: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let info: &Out = outs.iter().find(|o| o.path == ACTOR_INFO).unwrap();
        let now: Byml = Byml::parse(&rf.zs.decompress(&info.z).unwrap()).unwrap();
        let heap = |y: &Byml, n: &str| -> Option<i64> {
            match rows::find(y, n)?.get(rows::HEAP)? {
                Node::I32(v) => Some(*v as i64),
                Node::U32(v) => Some(*v as i64),
                _ => None,
            }
        };
        for (n, more) in HOLDERS.iter().map(|n| (n, HEAP_EXTRA)).chain(DROPS.iter().map(|n| (n, DROP_HEAP_EXTRA))) {
            if let Some(h) = heap(&was, n).filter(|h| *h > 0) {
                assert_eq!(heap(&now, n), Some(h + more as i64), "{n}");
            }
        }
        let list: &Out = outs.iter().find(|o| o.path == LIST).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&list.z).unwrap()).unwrap();
        for (table, name) in [("Vector3", SMASH_POS), ("Vector3", SMASH_HOME), ("Bool", SMASH_VALID)] {
            let rows: &[Node] = y.root.get("Data").and_then(|d| d.get(table)).and_then(|t| t.as_arr()).unwrap();
            let row: &Node = rows.iter().find(|r| r.get("Hash") == Some(&Node::U32(saved::hash(name)))).unwrap();
            assert_eq!(row.get("SaveFileIndex"), Some(&Node::I32(-1)), "{name}");
        }
    }
}
