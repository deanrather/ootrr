use crate::ainb::build::Spec as Sp;
use crate::ainb::Ainb as Ai;
use crate::error::Res;

pub const GEMS: [&str; 2] = ["Armor_Child_AgonyStone", "Armor_Adult_AgonyStone"];
pub const GEM_AI: &str = "AI/Armor_Child_AgonyStone.root.ainb";
const SELECTOR: u16 = 7;
const S32: usize = 0;
const BOOL: usize = 1;
const TAG: &str = "OOTRRAgonyMode";

fn no() -> Vec<u8> {
    vec![0; 4]
}

pub fn pick(a: &mut Ai, tag: &str, from: usize, on: usize, off: usize) -> Res<usize> {
    let s: String = format!("{TAG}#{tag}");
    let mut n: Sp = Sp::composite(SELECTOR, &s)
        .prop(S32, "CalculateTiming", no())
        .prop(BOOL, "ChildFrameSync", no())
        .prop(BOOL, "InputValue", no())
        .prop(BOOL, "IsNoSelectWhenChildBusy", no())
        .linked(BOOL, "Input", from, 0)
        .kid(on, "True")
        .kid(off, "False");
    n.link_extra = 8;
    a.add_node(&n)
}
