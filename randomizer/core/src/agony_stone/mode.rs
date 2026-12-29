use crate::agony_stone::MODE;
use crate::ainb::build::Spec as Sp;
use crate::ainb::{audit, Ainb as Ai};
use crate::difficulty::saved_flags as sf;
use crate::error::{Error as E, Res};
use crate::pickup_pack::pack_of;
use crate::qol::{edit_zs, Have as Hv};
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::staging::Out as Ot;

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

fn no() -> Vec<u8> {
    vec![0; 4]
}

fn int(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn seed(s: &str) -> String {
    format!("{TAG}#{s}")
}

fn pick(a: &mut Ai, tag: &str, from: usize, on: usize, off: usize) -> Res<usize> {
    let s: String = seed(tag);
    let mut n: Sp = Sp::composite(SELECTOR, &s)
        .prop(S32, "CalculateTiming", int(0))
        .prop(BOOL, "ChildFrameSync", no())
        .prop(BOOL, "InputValue", no())
        .prop(BOOL, "IsNoSelectWhenChildBusy", no())
        .linked(BOOL, "Input", from, 0)
        .kid(on, "True")
        .kid(off, "False");
    n.link_extra = 8;
    a.add_node(&n)
}

pub fn gem_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ai = Ai::parse(raw)?;
    let ids: Vec<usize> = a.find_els(PAINT);
    let [old] = ids[..] else {
        return Err(bad(format!("{GEM_AI} has {} {PAINT} nodes, not one", ids.len())));
    };
    let (up, plug): (usize, usize) = a.parent_of(old)?;
    let key: Vec<u8> = a.pool.add(PAINT_KEY).to_le_bytes().to_vec();
    let s: String = seed("green");
    let green: usize = a.add_node(
        &Sp::node(PAINT, &s)
            .prop(S32, "BlackboardType", int(1))
            .prop(BOOL, "ExecuteOnce", no())
            .prop(BOOL, "IsIgnoreNotExistsError", no())
            .prop(STR, "BlackboardKey", key)
            .constant(S32, "S32", int(GREEN)),
    )?;
    let mode: usize = sf::read(&mut a, MODE, &seed("mode"))?;
    let sel: usize = pick(&mut a, "paint", mode, green, old)?;
    a.params[up].plugs[plug].a = u32::try_from(sel).map_err(|_| bad(format!("{GEM_AI} is too large")))?;
    let faults: Vec<String> = audit(&a);
    if !faults.is_empty() {
        return Err(bad(format!("{GEM_AI} no longer checks out: {}", faults.join(", "))));
    }
    a.write()
}

pub fn gem(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<En> = sarc::parse(raw)?;
    let b: Vec<u8> = gem_graph(&sarc::get(&es, GEM_AI).ok_or_else(|| bad(format!("a worn gem has no {GEM_AI}")))?.data)?;
    sarc::set(&mut es, GEM_AI, b);
    sarc::write(&es)
}

pub fn sources() -> Vec<String> {
    GEMS.iter().map(|g| pack_of(g)).collect()
}

pub fn stage(rf: &mut Rf, have: Hv) -> Res<Vec<Ot>> {
    let mut outs: Vec<Ot> = Vec::new();
    for g in GEMS {
        outs.push(edit_zs(rf, have, &pack_of(g), gem)?);
    }
    Ok(outs)
}
