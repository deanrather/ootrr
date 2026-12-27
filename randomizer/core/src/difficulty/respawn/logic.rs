use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb, Input};
use crate::difficulty::respawn::killer::{DEAD_PREFIX, GEN_PREFIX};
use crate::error::{Error as E, Res};
use crate::gerudo_card::{multi_node, BOOL, OR, TRUE_OUT};

pub const SIMPLE_ACTOR: &str = "ActorLogicSimpleActor";
pub const GET_INT: &str = "HoldGameDataGetIntSimple";
pub const SET_INT_SUM: &str = "TriggerGameDataSetIntSum";
pub const EQ_S32: &str = "OperateMathEqualS32";
pub const CREATE: &str = "Logic_Create";
pub const DELETE: &str = "Logic_Delete";
pub const RESPAWN: &str = "RespawnTrigger";
pub const DEAD: &str = "Dead";
pub const ALIVE: &str = "Logic_Alive";
pub const INST: &str = "InstanceName";
const INT: usize = 0;
const STR: usize = 3;

pub fn get_int(a: &mut Ainb, name: &str, index: i32, seed: &str) -> Res<usize> {
    let n: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(GET_INT, seed)
        .idle(INT, "GameDataArrayIndex", index.to_le_bytes().to_vec())
        .constant(STR, "GameDataNameInt", n)
        .out(INT, "Int");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn eq_s32(a: &mut Ainb, left: usize, right: usize, seed: &str) -> Res<usize> {
    let mut s: Spec = Spec::node(EQ_S32, seed)
        .linked(INT, "Int", left, 0)
        .linked(INT, "IntBase", right, 0)
        .out(BOOL, "Bool")
        .spare(INT, "Int");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn set_int_sum(a: &mut Ainb, name: &str, index: i32, val_src: usize, drive_src: usize, drive_plug: i16, seed: &str) -> Res<usize> {
    let n: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(SET_INT_SUM, seed)
        .idle(INT, "GameDataArrayIndex", index.to_le_bytes().to_vec())
        .linked(INT, "SetValue", val_src, 0)
        .linked(BOOL, "IsDrive", drive_src, drive_plug)
        .constant(STR, "GameDataNameInt", n)
        .spare(BOOL, "IsDrive")
        .spare(INT, "SetValue");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn add_simple_actor(a: &mut Ainb, inst: &str, seed: &str) -> Res<usize> {
    let nm: Vec<u8> = a.pool.add(inst).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(SIMPLE_ACTOR, seed)
        .prop(STR, INST, nm)
        .idle(BOOL, CREATE, 1u32.to_le_bytes().to_vec())
        .idle(BOOL, DELETE, 0u32.to_le_bytes().to_vec())
        .idle(BOOL, RESPAWN, 0u32.to_le_bytes().to_vec())
        .out(BOOL, DEAD)
        .spare(BOOL, ALIVE);
    s.role = QUERY;
    a.add_node(&s)
}

fn retarget_dead_consumers(a: &mut Ainb, actor_el: usize, dead_plug: i16, eq_el: usize, skip_el: usize, seed: &str) -> Res<usize> {
    let mut hits: Vec<(usize, String)> = Vec::new();
    for el in 0..a.els.len() {
        if el == skip_el || el == actor_el {
            continue;
        }
        let n: usize = a.params[el].ioe[BOOL][1] as usize;
        let base: usize = a.params[el].ioe[BOOL][0] as usize;
        for j in 0..n {
            if let Some(inp) = a.input(BOOL, base + j)
                && inp.src == actor_el as i16
                && inp.plug == dead_plug
                && a.s(inp.name) != crate::gerudo_card::MULTI
            {
                hits.push((el, a.s(inp.name).to_string()));
            }
        }
    }
    let target_el: u16 = actor_el as u16;
    let target_plug: u16 = dead_plug as u16;
    let multi_before: usize = a.multi.len();
    let multi_hits: usize = (0..multi_before / 8)
        .filter(|&i| {
            let o: usize = i * 8;
            u16::from_le_bytes([a.multi[o], a.multi[o + 1]]) == target_el
                && u16::from_le_bytes([a.multi[o + 2], a.multi[o + 3]]) == target_plug
        })
        .count();
    if hits.is_empty() && multi_hits == 0 {
        return Ok(0);
    }
    let or_el: usize = multi_node(a, OR, &format!("{seed} dead or"), &[(actor_el, target_plug), (eq_el, 0)])?;
    for (el, name) in &hits {
        a.force_bool(*el, name, false)?;
        a.link_bool(*el, name, or_el as i16, TRUE_OUT)?;
    }
    let new_el: [u8; 2] = (or_el as u16).to_le_bytes();
    let new_plug: [u8; 2] = (TRUE_OUT as u16).to_le_bytes();
    for i in 0..multi_before / 8 {
        let o: usize = i * 8;
        if u16::from_le_bytes([a.multi[o], a.multi[o + 1]]) == target_el
            && u16::from_le_bytes([a.multi[o + 2], a.multi[o + 3]]) == target_plug
        {
            a.multi[o..o + 2].copy_from_slice(&new_el);
            a.multi[o + 2..o + 4].copy_from_slice(&new_plug);
        }
    }
    Ok(hits.len() + multi_hits)
}

pub fn wire_actor(a: &mut Ainb, actor_el: usize, family: &str, slot: i32, seed: &str) -> Res<usize> {
    let gen_flag: String = format!("{GEN_PREFIX}{family}");
    let dead_flag: String = format!("{DEAD_PREFIX}{family}");
    let gen_el: usize = get_int(a, &gen_flag, -1, &format!("{seed} gen"))?;
    let dead_el: usize = get_int(a, &dead_flag, slot, &format!("{seed} dead"))?;
    let eq_el: usize = eq_s32(a, dead_el, gen_el, &format!("{seed} eq"))?;
    let dead_plug: i16 = a.read_out(actor_el, BOOL, DEAD)?;
    let set_el: usize = set_int_sum(a, &dead_flag, slot, gen_el, actor_el, dead_plug, &format!("{seed} set"))?;
    let del_in: usize = a.find_in(actor_el, BOOL, DELETE).ok_or(E::Format("respawn logic: actor lacks Logic_Delete"))?;
    let inp: Input = a.input(BOOL, del_in).ok_or(E::Format("respawn logic: Logic_Delete out of range"))?;
    if inp.src >= 0 {
        let old: (usize, u16) = (inp.src as usize, u16::try_from(inp.plug).map_err(|_| E::Format("respawn logic: negative delete plug"))?);
        let or_el: usize = multi_node(a, OR, &format!("{seed} del or"), &[old, (eq_el, 0)])?;
        a.force_bool(actor_el, DELETE, false)?;
        a.link_bool(actor_el, DELETE, or_el as i16, TRUE_OUT)?;
    } else {
        a.force_bool(actor_el, DELETE, false)?;
        a.link_bool(actor_el, DELETE, eq_el as i16, 0)?;
    }
    retarget_dead_consumers(a, actor_el, dead_plug, eq_el, set_el, seed)?;
    Ok(eq_el)
}

pub fn build_ungrouped_module(base_raw: &[u8], actors: &[(String, String, i32)], map_tag: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(base_raw)?;
    for (idx, (inst, family, slot)) in actors.iter().enumerate() {
        let seed: String = format!("ootrr respawn {map_tag} {idx}");
        let el: usize = add_simple_actor(&mut a, inst, &format!("{seed} actor"))?;
        wire_actor(&mut a, el, family, *slot, &seed)?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("respawn logic {map_tag}: failed audit: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out {
        return Err(E::Msg(format!("respawn logic {map_tag}: does not read back")));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::romfs::Romfs;
    use std::path::PathBuf as PB;

    const ROOM: &str = "Logic/FireTemple_Level_Room_15_Prefab_e334.logic.module.ainb";

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn wire_actor_preserves_kill_room_delete_and_dead_consumers_and_audits_clean() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let mut a: Ainb = Ainb::parse(&rf.read(ROOM).unwrap()).unwrap();
        let slugs: Vec<usize> = a.find_els(SIMPLE_ACTOR);
        assert!(!slugs.is_empty());
        for (i, &el) in slugs.iter().enumerate() {
            wire_actor(&mut a, el, "TorchSlug", i as i32, &format!("test slug {i}")).unwrap();
        }
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let bytes: Vec<u8> = a.write().unwrap();
        let back: Ainb = Ainb::parse(&bytes).unwrap();
        assert_eq!(back.write().unwrap(), bytes);
    }

    #[test]
    fn build_ungrouped_module_wires_multiple_families_and_audits_clean() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let base: Vec<u8> = rf.read(crate::difficulty::gates::GRAPH).unwrap();
        let actors: Vec<(String, String, i32)> = vec![
            ("Enemy_Keese_0001".to_string(), "Keese".to_string(), 0),
            ("Enemy_Keese_0002".to_string(), "Keese".to_string(), 1),
            ("Enemy_Stalfos_0001".to_string(), "Stalfos".to_string(), 0),
        ];
        let out: Vec<u8> = build_ungrouped_module(&base, &actors, "test_map").unwrap();
        let back: Ainb = Ainb::parse(&out).unwrap();
        assert!(audit(&back).is_empty());
        assert_eq!(back.find_els(SET_INT_SUM).len(), 3);
        assert_eq!(back.find_els(EQ_S32).len(), 3);
    }
}
