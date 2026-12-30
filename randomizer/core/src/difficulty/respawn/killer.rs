use std::collections::BTreeSet as BS;

use crate::ainb::build::Spec;
use crate::ainb::graft::{self, SEQUENTIAL};
use crate::ainb::{audit, Ainb, Plug};
use crate::difficulty::hook::{actor_of, flag, grow_heap, switch_out, PARALLEL};
use crate::error::{Error as E, Res};
use crate::sarc::{self, Entry};

pub const PLAYER_PACKS: [&str; 3] = [
    "Pack/Actor/Player_Child.pack.zs",
    "Pack/Actor/Player_Adult.pack.zs",
    "Pack/Actor/Player_Base.pack.zs",
];
pub const REACTION_GRAPHS: [&str; 8] = [
    "AI/Player.action.reactionpredie.module.ainb",
    "AI/Player.action.reactionhugehit.module.ainb",
    "AI/Player.action.reactionmediumhit.module.ainb",
    "AI/Player.action.reactionsmallhit.module.ainb",
    "AI/Player.action.reactionlanddamage.module.ainb",
    "AI/Player.action.reactioncombust.module.ainb",
    "AI/Player.action.reactionfrozen.module.ainb",
    "AI/Player.action.reactionparalyze.module.ainb",
];
pub const PLAYER_HEAP: i32 = 0x8000;
pub const RETRY_AINB: &str = "Sequence/Retry.module.ainb";
pub const PENDING_KILLER: &str = "Ootrr_PendingKiller";
pub const FAMILY_PREFIX: &str = "Ootrr_FamilyOf_";
pub const GEN_PREFIX: &str = "Ootrr_RespawnGen_";
pub const DEAD_PREFIX: &str = "Ootrr_DeadGen_";

const ACTOR_LINK: &str = "game::actor::ActorLinkBase";
const DMG_QUERY: &str = "QueryGetLastExternalDamageData";
const ACTOR_NAME: &str = "QueryGenericGetActorName";
const SET_STR: &str = "OneShotSetNonStructGameDataString64";
const AFTER_DESTROY: &str = "DoAfterDestroyBanc";
const SEQ_GET_STR: &str = "SeqQueryGetNonStructGameDataString64";
const SEQ_SET_STR: &str = "SeqOneShotSetNonStructGameDataString64";
const SEQ_CONCAT: &str = "SeqQueryGenericConcatString";
const SEQ_ADD_INT: &str = "SeqOneShotAddNonStructGameDataInt";
const FULL_NAME: &str = "GameDataFullName";
const S32: usize = 0;
const BOOL: usize = 1;
const STR: usize = 3;

fn check_and_write(a: &Ainb, label: &str) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("respawn {label}: patched graph fails audit: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out {
        return Err(E::Msg(format!("respawn {label}: patched graph does not read back")));
    }
    Ok(out)
}

pub fn patch_predie(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.find_els(SET_STR).into_iter().any(|i| a.in_str(i, FULL_NAME) == Some(PENDING_KILLER)) {
        return Err(E::Format("respawn killer: hit reaction already patched"));
    }
    let root: usize = graft::root(&a)
        .filter(|&i| a.el_type(i) == PARALLEL)
        .ok_or(E::Format("respawn killer: hit reaction lacks Simultaneous root"))?;
    let dmg: usize = a.add_node(
        &Spec::query(DMG_QUERY, "ootrr respawn killer dmg")
            .idle(0, "DamageAttr", 0i32.to_le_bytes().to_vec())
            .spare(0, "AttackerAffiliation")
            .spare(0, "DamageIntensity")
            .spare(0, "DamageRepresentativeActorLastAffiliation")
            .spare(0, "KnockbackIntensity")
            .spare(1, "IsDamagedFromShootable")
            .spare(1, "IsOnDamageAttribute")
            .out(1, "IsValidAttackerActorLink")
            .spare(1, "IsValidAttackerPos")
            .spare(1, "IsValidDamagePos")
            .spare(1, "IsValidKnockbackIntensity")
            .spare(4, "AttackerPos")
            .spare(4, "DamagePos")
            .out_ptr("AttackerActorLink", ACTOR_LINK),
    )?;
    let info: usize = a.add_node(
        &Spec::query(ACTOR_NAME, "ootrr respawn killer name")
            .linked_ptr("Actor", ACTOR_LINK, dmg)
            .spare(3, "ActorFileName")
            .spare(3, "ActorInstanceName")
            .out(3, "ActorName"),
    )?;
    let key: Vec<u8> = a.pool.add(PENDING_KILLER).to_le_bytes().to_vec();
    let empty: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    let set_name: usize = a.add_node(
        &Spec::node(SET_STR, "ootrr respawn killer set")
            .prop(1, "ExecuteEveryFrame", flag(false))
            .constant(0, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .constant(3, FULL_NAME, key.clone())
            .linked(3, "Value", info, 2),
    )?;
    let clear_name: usize = a.add_node(
        &Spec::node(SET_STR, "ootrr respawn killer clear")
            .prop(1, "ExecuteEveryFrame", flag(false))
            .constant(0, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .constant(3, FULL_NAME, key)
            .constant(3, "Value", empty),
    )?;
    let gate: usize = a.add_node(&switch_out("ootrr respawn killer valid", dmg, 2, set_name, clear_name))?;
    let blank: u32 = a.pool.add("");
    let pos: usize = a.params[root].group(2).len();
    a.params[root].add_plug(2, pos, Plug { a: gate as u32, b: blank, extra: Vec::new() })?;
    check_and_write(&a, "hit reaction")
}

pub fn patch_player_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    for graph in REACTION_GRAPHS {
        let e: &mut Entry = es
            .iter_mut()
            .find(|e| e.name == graph)
            .ok_or_else(|| E::Msg(format!("respawn killer: player pack lacks {graph}")))?;
        e.data = patch_predie(&e.data).map_err(|x| E::Msg(format!("{graph}: {x}")))?;
    }
    sarc::write(&es)
}

pub fn grow_player_heap(raw: &[u8]) -> Res<Vec<u8>> {
    let players: BS<String> = PLAYER_PACKS.iter().filter_map(|p| actor_of(p)).map(str::to_string).collect();
    grow_heap(raw, &players, PLAYER_HEAP, "respawn killer")
}

fn after_destroy(a: &Ainb) -> Res<usize> {
    let hits: Vec<usize> = a
        .params
        .iter()
        .flat_map(|p| p.group(2).iter().filter(|g| a.s(g.b) == AFTER_DESTROY).map(|g| g.a as usize))
        .collect();
    match hits.as_slice() {
        [seq] if *seq < a.els.len() && a.el_type(*seq) == SEQUENTIAL => Ok(*seq),
        [_] => Err(E::Format("respawn retry: DoAfterDestroyBanc is not a Sequential node")),
        [] => Err(E::Format("respawn retry: the Retry graph has no DoAfterDestroyBanc plug")),
        _ => Err(E::Format("respawn retry: the Retry graph has more than one DoAfterDestroyBanc plug")),
    }
}

fn seq_get_str_const(a: &mut Ainb, flag_name: &str, seed: &str) -> Res<usize> {
    let nm: Vec<u8> = a.pool.add(flag_name).to_le_bytes().to_vec();
    a.add_node(
        &Spec::query(SEQ_GET_STR, seed)
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .constant(BOOL, "IsDirect", vec![0; 4])
            .constant(STR, FULL_NAME, nm)
            .out(STR, "Value"),
    )
}

fn seq_get_str_linked(a: &mut Ainb, from: usize, seed: &str) -> Res<usize> {
    a.add_node(
        &Spec::query(SEQ_GET_STR, seed)
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .constant(BOOL, "IsDirect", vec![0; 4])
            .linked(STR, FULL_NAME, from, 0)
            .out(STR, "Value"),
    )
}

fn seq_concat(a: &mut Ainb, prefix: &str, from: usize, seed: &str) -> Res<usize> {
    let p: Vec<u8> = a.pool.add(prefix).to_le_bytes().to_vec();
    let empty: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    a.add_node(
        &Spec::query(SEQ_CONCAT, seed)
            .constant(STR, "Input0", p)
            .linked(STR, "Input1", from, 0)
            .constant(STR, "Input2", empty)
            .out(STR, "Output"),
    )
}

pub fn patch_retry(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.find_els(SEQ_GET_STR).into_iter().any(|i| a.in_str(i, FULL_NAME) == Some(PENDING_KILLER)) {
        return Err(E::Format("respawn retry: Retry graph already patched"));
    }
    let seq: usize = after_destroy(&a)?;
    let get_killer: usize = seq_get_str_const(&mut a, PENDING_KILLER, "ootrr respawn retry get killer")?;
    let fam_key: usize = seq_concat(&mut a, FAMILY_PREFIX, get_killer, "ootrr respawn retry fam key")?;
    let get_fam: usize = seq_get_str_linked(&mut a, fam_key, "ootrr respawn retry get fam")?;
    let gen_key: usize = seq_concat(&mut a, GEN_PREFIX, get_fam, "ootrr respawn retry gen key")?;
    let inc_gen: usize = a.add_node(
        &Spec::node(SEQ_ADD_INT, "ootrr respawn retry inc gen")
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .constant(S32, "Value", 1i32.to_le_bytes().to_vec())
            .linked(STR, FULL_NAME, gen_key, 0),
    )?;
    let key: Vec<u8> = a.pool.add(PENDING_KILLER).to_le_bytes().to_vec();
    let empty: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    let clear: usize = a.add_node(
        &Spec::node(SEQ_SET_STR, "ootrr respawn retry clear killer")
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .constant(STR, FULL_NAME, key)
            .constant(STR, "Value", empty),
    )?;
    let blank: u32 = a.pool.add("");
    for child in [inc_gen, clear] {
        let pos: usize = a.params[seq].group(2).len();
        a.params[seq].add_plug(2, pos, Plug { a: child as u32, b: blank, extra: Vec::new() })?;
    }
    check_and_write(&a, "retry")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Input;
    use crate::difficulty::hook::SWITCH;
    use crate::romfs::Romfs;
    use std::path::PathBuf as PB;

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn all_24_hit_reactions_store_the_attacker_when_the_damage_query_has_one() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut seen: usize = 0;
        for p in PLAYER_PACKS {
            let es: Vec<Entry> = sarc::parse(&patch_player_pack(&rf.read_zs(p).unwrap()).unwrap()).unwrap();
            for graph in REACTION_GRAPHS {
                let raw: &[u8] = &es.iter().find(|e| e.name == graph).unwrap().data;
                let a: Ainb = Ainb::parse(raw).unwrap();
                assert!(audit(&a).is_empty(), "{p} {graph}");
                let set: usize = a
                    .find_els(SET_STR)
                    .into_iter()
                    .find(|&i| a.in_str(i, FULL_NAME) == Some(PENDING_KILLER) && a.find_in(i, STR, "Value").and_then(|g| a.input(STR, g)).is_some_and(|x| x.src >= 0))
                    .unwrap();
                let gates: Vec<usize> = (0..a.els.len()).filter(|&i| a.params[i].group(2).iter().any(|k| k.a as usize == set && a.s(k.b) == "True")).collect();
                assert_eq!(gates.len(), 1, "{p} {graph}");
                let gate: usize = gates[0];
                assert_eq!(a.el_type(gate), SWITCH, "{p} {graph}");
                assert!(a.find_in(gate, BOOL, "Condition").is_none(), "{p} {graph}");
                let x: Input = a.input(BOOL, a.find_in(gate, BOOL, "Input").unwrap()).unwrap();
                assert_eq!((a.el_name(x.src as usize), x.plug), (DMG_QUERY, 2), "{p} {graph}");
                let top: usize = graft::root(&a).unwrap();
                assert!(a.params[top].group(2).iter().any(|k| k.a as usize == gate), "{p} {graph}");
                seen += 1;
            }
        }
        assert_eq!(seen, 24);
    }

    #[test]
    fn a_player_pack_without_one_of_the_hit_reactions_is_refused() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(PLAYER_PACKS[0]).unwrap()).unwrap();
        for graph in REACTION_GRAPHS {
            let mut cut: Vec<Entry> = es.clone();
            cut.retain(|e| e.name != graph);
            let bad: String = patch_player_pack(&sarc::write(&cut).unwrap()).unwrap_err().to_string();
            assert!(bad.contains(graph), "{bad}");
        }
    }

    #[test]
    fn predie_and_retry_patch_real_romfs_and_compose_with_flair() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for p in PLAYER_PACKS {
            let raw: Vec<u8> = rf.read_zs(p).unwrap();
            let patched: Vec<u8> = patch_player_pack(&raw).unwrap();
            assert!(patch_player_pack(&patched).is_err(), "{p} must refuse second patch");
        }
        let retry_raw: Vec<u8> = rf.read(RETRY_AINB).unwrap();
        let retry_out: Vec<u8> = patch_retry(&retry_raw).unwrap();
        assert!(patch_retry(&retry_out).is_err(), "Retry must refuse second patch");
        let mut with_flair: Ainb = Ainb::parse(&retry_raw).unwrap();
        crate::flair::gameover::add_retry_count(&mut with_flair).unwrap();
        let combined: Vec<u8> = patch_retry(&with_flair.write().unwrap()).unwrap();
        let back: Ainb = Ainb::parse(&combined).unwrap();
        assert!(audit(&back).is_empty());
    }
}
