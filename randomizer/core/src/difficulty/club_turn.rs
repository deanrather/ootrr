use crate::ainb::build::Spec;
use crate::ainb::{audit, Ainb};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::zs;

pub const PACK: &str = "Pack/Actor/Enemy_Moblin_Club.pack.zs";
pub const SEQ: &str = "AI/Enemy_Moblin_Club_LandBattle.actionseq.root.ainb";
pub const SET_VERB: &str = "ExecuteBSASetActionVerb";
pub const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
pub const VERB: &str = "ActionVerb";
pub const TARGET: &str = "TargetPos";
pub const SWING: i32 = 112;
pub const WAIT: i32 = 40;
pub const TURN: i32 = 22;

fn unique(a: &Ainb, class: &str, verb: i32) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(class).into_iter().filter(|i| a.in_s32(*i, VERB) == Some(verb)).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(Error::Format("club turn: the land battle graph does not have exactly one such verb node")),
    }
}

pub fn retarget(raw: &[u8], class: &str, from: i32, to: i32) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let i: usize = unique(&a, class, from)?;
    let g: usize = a.find_in(i, 0, VERB).ok_or(Error::Format("club turn: no verb input"))?;
    a.set_in_val(0, g, &to.to_le_bytes())?;
    check(&a)?;
    a.write()
}

fn check(a: &Ainb) -> Res<()> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(Error::Msg(format!("club turn: {}", bad.join("; "))));
    }
    Ok(())
}

pub fn turn(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let swing: usize = unique(&a, INVOKE, SWING)?;
    let last: usize = unique(&a, SET_VERB, WAIT)?;
    let t: usize = a.find_in(swing, 4, TARGET).ok_or(Error::Format("club turn: the swing has no target input"))?;
    let (src, at): (usize, i16) = match a.input(4, t) {
        Some(x) if x.src >= 0 => (x.src as usize, x.plug),
        _ => return Err(Error::Format("club turn: the swing target is not linked")),
    };
    let (parent, at_plug): (usize, usize) = a.parent_of(last)?;
    let none: u32 = a.pool.add("");
    let inf: Vec<u8> = 999999.0f32.to_le_bytes().to_vec();
    let far: Vec<u8> = [inf.clone(), inf.clone(), inf.clone()].concat();
    let spec: Spec = Spec::node(INVOKE, "club-turn")
        .prop(0, "ActionSlot", vec![0; 4])
        .prop(0, "ResultPolicy", vec![0; 4])
        .constant(0, VERB, TURN.to_le_bytes().to_vec())
        .idle(0, "TargetSlot", vec![0; 4])
        .idle(1, "NotUseMoveControlSequence", vec![0; 4])
        .idle(1, "UseNavMeshCharacterAvoidance", vec![0; 4])
        .idle(1, "UsePathfinding", vec![0; 4])
        .idle(1, "UsePerceptionAvoidance", vec![0; 4])
        .idle(2, "DesiredDistanceFromTarget", (-1.0f32).to_le_bytes().to_vec())
        .idle(3, "ActionVerbVariation", none.to_le_bytes().to_vec())
        .idle(4, "AttackPos", far.clone())
        .idle(4, "DesiredVelocity", far)
        .linked(4, TARGET, src, at);
    let n: usize = a.add_node(&spec)?;
    a.params[parent].plugs[at_plug].a = n as u32;
    check(&a)?;
    a.write()
}

pub fn patch_entries(es: &mut [Entry], f: &dyn Fn(&[u8]) -> Res<Vec<u8>>) -> Res<()> {
    let e: &mut Entry = es.iter_mut().find(|e| e.name == SEQ).ok_or(Error::Format("club turn: the pack has no land battle graph"))?;
    e.data = f(&e.data)?;
    Ok(())
}

pub fn pack(rf: &mut Romfs, f: &dyn Fn(&[u8]) -> Res<Vec<u8>>) -> Res<Vec<u8>> {
    let z: Vec<u8> = rf.read(PACK)?;
    let raw: Vec<u8> = rf.zs.decompress(&z)?;
    let mut es: Vec<Entry> = sarc::parse(&raw)?;
    super::club::patch_entries(&mut es)?;
    patch_entries(&mut es, f)?;
    zs::compress_raw(&sarc::write(&es)?, zs::dict_of(&z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn experiment_pack() {
        let root: String = std::env::var("OOTRR_ROMFS").unwrap();
        let out: String = std::env::var("CLUB_OUT").unwrap();
        let mode: String = std::env::var("CLUB_MODE").unwrap();
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let f = |b: &[u8]| -> Res<Vec<u8>> {
            match mode.as_str() {
                "turn" => turn(b),
                _ => Ok(b.to_vec()),
            }
        };
        std::fs::write(out, pack(&mut rf, &f).unwrap()).unwrap();
    }
}
