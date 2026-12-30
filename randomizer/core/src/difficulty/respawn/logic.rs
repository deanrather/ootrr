use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb, Input, Param};
use crate::difficulty::respawn::killer::{DEAD_PREFIX, GEN_PREFIX};
use crate::error::{Error as E, Res};
use crate::gerudo_card::{multi_node, BOOL, MULTI, OR, TRUE_OUT};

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

pub fn eq_s32(a: &mut Ainb, left: usize, right: Option<usize>, seed: &str) -> Res<usize> {
    let s: Spec = Spec::node(EQ_S32, seed).linked(INT, "Int", left, 0);
    let mut s: Spec = match right {
        Some(r) => s.linked(INT, "IntBase", r, 0),
        None => s.idle(INT, "IntBase", 0i32.to_le_bytes().to_vec()),
    }
    .out(BOOL, "Bool")
    .spare(INT, "Int");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn set_int_sum(a: &mut Ainb, name: &str, index: i32, val_src: Option<usize>, drive_src: usize, drive_plug: i16, seed: &str) -> Res<usize> {
    let n: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let s: Spec = Spec::node(SET_INT_SUM, seed).idle(INT, "GameDataArrayIndex", index.to_le_bytes().to_vec());
    let mut s: Spec = match val_src {
        Some(v) => s.linked(INT, "SetValue", v, 0),
        None => s.constant(INT, "SetValue", 0i32.to_le_bytes().to_vec()),
    }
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

fn reads_multi(a: &Ainb, el: usize, src: usize) -> bool {
    a.input_ids(el, BOOL).into_iter().filter_map(|g| a.input(BOOL, g)).filter(|x| x.src <= -100 && x.plug > 0).any(|x| {
        let first: usize = (-100 - i32::from(x.src)) as usize;
        (first..first + x.plug as usize).filter_map(|m| a.multi.get(m * 8..m * 8 + 2)).any(|b| usize::from(u16::from_le_bytes([b[0], b[1]])) == src)
    })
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
    for el in 0..a.els.len() {
        let gate: bool = el != or_el && reads_multi(a, el, or_el);
        if gate && !reads_multi(a, el, actor_el) {
            let p: &mut Param = &mut a.params[el];
            let (n, first): (usize, usize) = (p.pl[0][0] as usize, p.pl[0][1] as usize);
            for plug in p.plugs[first..first + n].iter_mut().filter(|q| q.a as usize == actor_el && a.pool.get(q.b) == Some(MULTI)) {
                plug.a = or_el as u32;
            }
        }
        if gate || hits.iter().any(|h| h.0 == el) {
            a.sync_queries(el)?;
        }
    }
    Ok(hits.len() + multi_hits)
}

pub fn wire_actor(a: &mut Ainb, actor_el: usize, family: &str, slot: i32, seed: &str) -> Res<usize> {
    let gen_flag: String = format!("{GEN_PREFIX}{family}");
    let dead_flag: String = format!("{DEAD_PREFIX}{family}");
    let gen_el: usize = get_int(a, &gen_flag, -1, &format!("{seed} gen"))?;
    let dead_el: usize = get_int(a, &dead_flag, slot, &format!("{seed} dead"))?;
    let eq_el: usize = eq_s32(a, dead_el, Some(gen_el),&format!("{seed} eq"))?;
    let dead_plug: i16 = a.read_out(actor_el, BOOL, DEAD)?;
    let set_el: usize = set_int_sum(a, &dead_flag, slot, Some(gen_el), actor_el, dead_plug, &format!("{seed} set"))?;
    let del_in: usize = a.find_in(actor_el, BOOL, DELETE).ok_or(E::Format("respawn logic: actor lacks Logic_Delete"))?;
    let inp: Input = a.input(BOOL, del_in).ok_or(E::Format("respawn logic: Logic_Delete out of range"))?;
    if inp.src >= 0 {
        let old: (usize, u16) = (inp.src as usize, u16::try_from(inp.plug).map_err(|_| E::Format("respawn logic: negative delete plug"))?);
        let or_el: usize = multi_node(a, OR, &format!("{seed} del or"), &[old, (eq_el, 0)])?;
        a.force_bool(actor_el, DELETE, false)?;
        a.link_bool(actor_el, DELETE, or_el as i16, TRUE_OUT)?;
    } else if inp.src < -1 {
        return Err(E::Format("respawn logic: Logic_Delete has several sources"));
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
    fn a_reader_of_dead_through_a_gate_lists_the_new_source() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let mut a: Ainb = Ainb::parse(&rf.read(crate::difficulty::gates::GRAPH).unwrap()).unwrap();
        let first: usize = add_simple_actor(&mut a, "One", "one").unwrap();
        let second: usize = add_simple_actor(&mut a, "Two", "two").unwrap();
        let gate: usize = multi_node(&mut a, crate::gerudo_card::AND, "gate", &[(first, 0), (second, 0)]).unwrap();
        let mut one: Spec = Spec::node(OR, "one").linked(BOOL, MULTI, first, 0).idle(BOOL, "UpdateOnce", vec![0; 4]).out(BOOL, "False").out(BOOL, "True");
        one.role = QUERY;
        let single: usize = a.add_node(&one).unwrap();
        let old: u16 = a.query_pos(first).unwrap() as u16;
        assert!(a.queries_listed(gate).contains(&old));
        wire_actor(&mut a, first, "Keese", 0, "wired").unwrap();
        let from: (u16, u16) = crate::gerudo_card::multi_of(&a, gate)[0];
        assert_eq!((a.el_name(from.0 as usize), from.1), (OR, TRUE_OUT as u16));
        let mut listed: Vec<u16> = a.queries_listed(gate);
        let mut read: Vec<u16> = a.queries_read(gate);
        listed.sort_unstable();
        read.sort_unstable();
        assert_eq!(listed, read);
        assert!(!listed.contains(&old));
        assert!(!a.params[gate].group(0).iter().any(|p| p.a as usize == first));
        let x: Input = a.input(BOOL, a.find_in(single, BOOL, MULTI).unwrap()).unwrap();
        assert_eq!((x.src as u16, x.plug), (from.0, TRUE_OUT));
        assert_eq!(a.queries_listed(single), a.queries_read(single));
        assert!(audit(&a).is_empty());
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
