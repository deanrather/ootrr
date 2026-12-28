use crate::agony_stone::{FLAG, MODE, WAS};
use crate::ainb::build::Spec as Sp;
use crate::ainb::graft::{root, set_root, SIMULTANEOUS};
use crate::ainb::{audit, Ainb as Ai};
use crate::difficulty::saved_flags as sf;
use crate::error::{Error as E, Res};
use crate::pickup_pack::pack_of;
use crate::qol::gear_cycle::COUNTER_FILE;
use crate::qol::{edit_plain, edit_zs, Have as Hv};
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::staging::Out as Ot;

pub const WORN: &str = "PlayerStatus.IsEquipAgonyStone";
pub const GET: &str = "SeqQueryGetNonStructGameDataBool";
pub const PUT: &str = "SeqOneShotSetNonStructGameDataBool";
pub const IDLE: &str = "SeqExecuteGenericDummyAction";
pub const GEMS: [&str; 2] = ["Armor_Child_AgonyStone", "Armor_Adult_AgonyStone"];
pub const GEM_AI: &str = "AI/Armor_Child_AgonyStone.root.ainb";
pub const PAINT: &str = "ExecuteBlackboardSetS32";
pub const PAINT_KEY: &str = "AgonyStoneTargetType";
pub const GREEN: i32 = 0;
const SELECTOR: u16 = 7;
const S32: usize = 0;
const BOOL: usize = 1;
const STR: usize = 3;
const TAG: &str = "OOTRRAgonyMode";

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

fn yes(b: bool) -> Vec<u8> {
    vec![u8::from(b), 0, 0, 0]
}

fn int(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn text(a: &mut Ai, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn seed(s: &str) -> String {
    format!("{TAG}#{s}")
}

fn get(a: &mut Ai, name: &str, tag: &str) -> Res<usize> {
    let k: Vec<u8> = text(a, name);
    let s: String = seed(tag);
    a.add_node(&Sp::query(GET, &s).idle(S32, "GameDataIndex", int(-1)).idle(BOOL, "IsDirect", yes(false)).constant(STR, "GameDataFullName", k).out(BOOL, "Value"))
}

fn put(a: &mut Ai, name: &str, tag: &str, v: bool) -> Res<usize> {
    let k: Vec<u8> = text(a, name);
    let s: String = seed(tag);
    a.add_node(&Sp::node(PUT, &s).prop(BOOL, "ExecuteEveryFrame", yes(false)).idle(S32, "GameDataIndex", int(-1)).constant(BOOL, "Value", yes(v)).constant(STR, "GameDataFullName", k))
}

fn pick(a: &mut Ai, tag: &str, from: usize, on: usize, off: usize) -> Res<usize> {
    let s: String = seed(tag);
    let mut n: Sp = Sp::composite(SELECTOR, &s)
        .prop(S32, "CalculateTiming", int(0))
        .prop(BOOL, "ChildFrameSync", yes(false))
        .prop(BOOL, "InputValue", yes(false))
        .prop(BOOL, "IsNoSelectWhenChildBusy", yes(false))
        .linked(BOOL, "Input", from, 0)
        .kid(on, "True")
        .kid(off, "False");
    n.link_extra = 8;
    a.add_node(&n)
}

fn both(a: &mut Ai, tag: &str, x: usize, y: usize) -> Res<usize> {
    let s: String = seed(tag);
    a.add_node(&Sp::composite(SIMULTANEOUS, &s).prop(S32, "EndPolicy", int(0)).prop(S32, "ResultPolicy", int(0)).kid(x, "").kid(y, ""))
}

fn idle(a: &mut Ai, tag: &str) -> Res<usize> {
    let s: String = seed(tag);
    a.add_node(&Sp::node(IDLE, &s))
}

fn written(a: &Ai, what: &str) -> Res<Vec<u8>> {
    let faults: Vec<String> = audit(a);
    if !faults.is_empty() {
        return Err(bad(format!("{what} no longer checks out: {}", faults.join(", "))));
    }
    a.write()
}

fn turn(a: &mut Ai, tag: &str, to: bool) -> Res<usize> {
    let mode: usize = put(a, MODE, &format!("{tag}_mode"), to)?;
    let was: usize = put(a, WAS, &format!("{tag}_was"), true)?;
    both(a, tag, mode, was)
}

pub fn toggle(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ai = Ai::parse(raw)?;
    if a.find_els(PUT).into_iter().any(|i| a.in_str(i, "GameDataFullName") == Some(MODE)) {
        return Err(bad(format!("{COUNTER_FILE} already switches the mode")));
    }
    let old: usize = root(&a).ok_or_else(|| bad(format!("{COUNTER_FILE} has no root")))?;
    let worn: usize = get(&mut a, WORN, "worn")?;
    let was: usize = get(&mut a, WAS, "was")?;
    let owned: usize = get(&mut a, FLAG, "owned")?;
    let mode: usize = get(&mut a, MODE, "mode")?;
    let to_skulls: usize = turn(&mut a, "skulls", false)?;
    let to_items: usize = turn(&mut a, "items", true)?;
    let flip: usize = pick(&mut a, "flip", mode, to_skulls, to_items)?;
    let note: usize = put(&mut a, WAS, "note", true)?;
    let fresh: usize = pick(&mut a, "fresh", owned, flip, note)?;
    let still: usize = idle(&mut a, "still_on")?;
    let on: usize = pick(&mut a, "on", was, still, fresh)?;
    let clear: usize = put(&mut a, WAS, "clear", false)?;
    let rest: usize = idle(&mut a, "still_off")?;
    let off: usize = pick(&mut a, "off", was, clear, rest)?;
    let top: usize = pick(&mut a, "top", worn, on, off)?;
    let all: usize = both(&mut a, "root", old, top)?;
    set_root(&mut a, all)?;
    written(&a, COUNTER_FILE)
}

pub fn paint(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ai = Ai::parse(raw)?;
    let ids: Vec<usize> = a.find_els(PAINT);
    let [old] = ids[..] else {
        return Err(bad(format!("{GEM_AI} has {} {PAINT} nodes, not one", ids.len())));
    };
    let (up, plug): (usize, usize) = a.parent_of(old)?;
    let key: Vec<u8> = text(&mut a, PAINT_KEY);
    let s: String = seed("green");
    let green: usize = a.add_node(
        &Sp::node(PAINT, &s)
            .prop(S32, "BlackboardType", int(1))
            .prop(BOOL, "ExecuteOnce", yes(false))
            .prop(BOOL, "IsIgnoreNotExistsError", yes(false))
            .prop(STR, "BlackboardKey", key)
            .constant(S32, "S32", int(GREEN)),
    )?;
    let mode: usize = sf::read(&mut a, MODE, &seed("mode"))?;
    let sel: usize = pick(&mut a, "paint", mode, green, old)?;
    a.params[up].plugs[plug].a = u32::try_from(sel).map_err(|_| bad(format!("{GEM_AI} is too large")))?;
    written(&a, GEM_AI)
}

pub fn gem(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<En> = sarc::parse(raw)?;
    let b: Vec<u8> = paint(&sarc::get(&es, GEM_AI).ok_or_else(|| bad(format!("a worn gem has no {GEM_AI}")))?.data)?;
    sarc::set(&mut es, GEM_AI, b);
    sarc::write(&es)
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = vec![COUNTER_FILE.to_string()];
    out.extend(GEMS.iter().map(|g| pack_of(g)));
    out
}

pub fn stage(rf: &mut Rf, have: Hv) -> Res<Vec<Ot>> {
    let mut outs: Vec<Ot> = vec![edit_plain(rf, have, COUNTER_FILE, toggle)?];
    for g in GEMS {
        outs.push(edit_zs(rf, have, &pack_of(g), gem)?);
    }
    Ok(outs)
}
