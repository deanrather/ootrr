use crate::ainb::{audit, Ainb};
pub use crate::custom_enemies::pack::{actor_file, actor_param, pack_of, placed_of, write_with};
use crate::error::{Error, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BOOL: usize = 1;
pub const SMALL: &str = "Enemy_Stalchild";
pub const BIG: &str = "Enemy_Stalchild_Big";
pub const SMALL_CLONE: &str = "Enemy_C_Stalchild";
pub const BIG_CLONE: &str = "Enemy_C_StalchildBig";
pub const PAIRS: [(&str, &str); 2] = [(SMALL, SMALL_CLONE), (BIG, BIG_CLONE)];
pub const GRAPH: &str = "AI/Enemy_Stalchild_LandBattle.actionseq.root.ainb";
pub const BIG_GRAPH: &str = "AI/Enemy_Stalchild_Big_LandBattle.actionseq.root.ainb";
pub const TIME_QUERY: &str = "QueryIsCurrentTimeInSpecifiedTimeRange";
pub const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
pub const VERB: &str = "ActionVerb";
pub const DISAPPEAR_VERB: i32 = 96;
pub const WAIT_VERB: i32 = 40;

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    placed_of(rf, outs, &PAIRS.map(|p| p.1))
}

pub fn anytime(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let queries: Vec<usize> = a.find_els(TIME_QUERY);
    if queries.len() != 1 {
        return Err(Error::Format("stalchild: the graph does not have exactly one time-range test"));
    }
    let q: i16 = queries[0] as i16;
    let mut cut: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let Some(x) = a.input(BOOL, g) else {
                continue;
            };
            if x.src == q {
                cut.push((i, a.s(x.name).to_string()));
            }
        }
    }
    for (i, name) in &cut {
        a.force_bool(*i, name, true)?;
    }
    let mut rewrote: usize = 0;
    for i in a.find_els(INVOKE) {
        if a.in_s32(i, VERB) == Some(DISAPPEAR_VERB) {
            a.force_s32(i, VERB, WAIT_VERB)?;
            rewrote += 1;
        }
    }
    if rewrote == 0 {
        return Err(Error::Format("stalchild: no Disappear action verb found to rewrite"));
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(Error::Msg(format!("stalchild: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(Error::Format("stalchild: the written graph does not read back"));
    }
    Ok(out)
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(Error::Msg(format!("stalchild: the {from} pack already holds files named {class}")));
    }
    let need: &str = if from == BIG { BIG_GRAPH } else { GRAPH };
    if !base.iter().any(|e| e.name == need) {
        return Err(Error::Msg(format!("stalchild: the {from} pack has no {need}, the game files differ")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    for g in [GRAPH, BIG_GRAPH] {
        if let Some(e) = out.iter_mut().find(|e| e.name == g) {
            e.data = anytime(&e.data)?;
        }
    }
    out.push(Entry { name: actor_file(class), data: actor_param(from)? });
    Ok(out)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    write_with(rf, pk, rst, classes, base_of, build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sarc;

    #[test]
    fn both_stalchild_packs_patch_cleanly_for_daytime_and_no_disappear() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        for (base, clone) in PAIRS {
            let need: &str = if base == BIG { BIG_GRAPH } else { GRAPH };
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(base)).unwrap()).unwrap();
            let made: Vec<Entry> = build(&es, base, clone).unwrap();
            for p in [GRAPH, BIG_GRAPH] {
                let Some(g) = made.iter().find(|e| e.name == p) else {
                    assert_ne!(p, need, "{clone}");
                    continue;
                };
                let a: Ainb = Ainb::parse(&g.data).unwrap();
                assert!(audit(&a).is_empty(), "{clone} {p}");
                for i in a.find_els(INVOKE) {
                    assert_ne!(a.in_s32(i, VERB), Some(DISAPPEAR_VERB), "{clone} {p} node {i}");
                }
            }
        }
    }
}
