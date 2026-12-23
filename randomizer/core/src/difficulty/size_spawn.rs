use std::collections::BTreeSet as Set;
use std::path::PathBuf as PB;

use crate::ainb::build::Spec as Sp;
use crate::ainb::{self as ai, Ainb as Ab, Plug as Pg};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack as pk;
use crate::difficulty::backup::{flag, switch, IDLE};
use crate::difficulty::minions as mn;
use crate::difficulty::size_data::{sized_actor_name, SizeTable as ST, Tier as Tr};
use crate::difficulty::size_place as sp;
use crate::difficulty::size_shapes::work;
use crate::difficulty::spawn::{CREATE, DEPENDENCY, HELD, PARALLEL, RANDOM};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack as MP;
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self as sa, Entry as En};
use crate::staging::Out as Ot;
use crate::zs;

pub const VALID_LINK: &str = "QueryActorHolderIsValidActorLink";
pub const READY_STATE: &str = "QueryActorHolderIsReadyState";
pub const HOLDER_REF: &str = "ActorHolderRef";
pub const BSA_REF: &str = "BSARef";
pub const UTIL_KEY: &str = "UtilityAinPath";
pub const GOHMA_SUMMON: &str = "AI/DungeonBossGohma_CircleMoveAndSummonLarva.actionseq.root.ainb";
pub const GOHMA_CREATE_NODE: usize = 14;
pub const GOHMA_CREATE_PARENT: usize = 18;
pub const GOHMA_CREATE_CLASS: &str = "OneShotActorHolderTryRequestCreateActor";
pub const EGG_PACK: &str = "Pack/Actor/Enemy_Gohma_Egg.pack.zs";
pub const BOSS_EGG_PACK: &str = "Pack/Actor/Enemy_DungeonBoss_Gohma_Egg.pack.zs";
pub const EGG_HOLDER: &str = "Component/ActorHolderParam/Enemy_Gohma_Egg.game__component__ActorHolderParam.bgyml";
pub const EGG_AI: &str = "AI/Enemy_Gohma_Egg.root.ainb";
pub const FLOOR_TRUTH_PACK: &str = "Pack/Actor/Enemy_Floormaster_Truth.pack.zs";
pub const FLOOR_UTIL_SRC: &str = "AI/Enemy_Floormaster.utility.root.ainb";
pub const FLOOR_TRUTH_UTIL: &str = "AI/Enemy_Floormaster_Truth.utility.root.ainb";
pub const FLOOR_TRUTH_UTIL_TITLE: &str = "Enemy_Floormaster_Truth.utility.root";
pub const FLOOR_TRUTH_UTIL_WORK: &str = "Work/AI/Root/Enemy/Enemy_Floormaster_Truth.utility.root.ain";
pub const FLOOR_BSA_SRC: &str = "Component/BSAParam/Enemy_Floormaster.game__component__BSAParam.bgyml";
pub const FLOOR_TRUTH_BSA: &str = "Component/BSAParam/Enemy_Floormaster_Truth.game__component__BSAParam.bgyml";
pub const FLOOR_TRUTH_HOLDER: &str = "Component/ActorHolderParam/Enemy_Floormaster_Truth.game__component__ActorHolderParam.bgyml";
pub const FLOOR_TRUTH_ACTOR: &str = "Actor/Enemy_Floormaster_Truth.engine__actor__ActorParam.bgyml";
pub const BARINADE_PACK: &str = "Pack/Actor/Enemy_DungeonBoss_Barinade.pack.zs";
pub const BARINADE_HOLDER: &str = "Component/ActorHolderParam/Enemy_DungeonBoss_Barinade.game__component__ActorHolderParam.bgyml";
pub const BARINADE_CHILD: &str = "Enemy_DungeonBoss_Barinade_Jellyfish";
pub const BARINADE_KEYS: [&str; 2] = ["JellyfishFirst", "JellyfishSecond"];
pub const BARINADE_TIERS: [Tr; 3] = [Tr::S, Tr::M, Tr::L];
const CHUNK: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct HolderSpawn {
    pub pack: &'static str,
    pub holder: &'static str,
    pub key: &'static str,
    pub graph: &'static str,
    pub child: &'static str,
    pub max: i32,
}

pub const UTILITY_SPAWNS: [HolderSpawn; 4] = [
    HolderSpawn {
        pack: "Pack/Actor/Enemy_Bari.pack.zs",
        holder: "Component/ActorHolderParam/Enemy_Bari.game__component__ActorHolderParam.bgyml",
        key: "Biri",
        graph: "AI/Enemy_Bari.utility.root.ainb",
        child: "Enemy_Biri",
        max: 3,
    },
    HolderSpawn {
        pack: "Pack/Actor/Enemy_Floormaster.pack.zs",
        holder: "Component/ActorHolderParam/Enemy_Floormaster.game__component__ActorHolderParam.bgyml",
        key: "Little",
        graph: "AI/Enemy_Floormaster.utility.root.ainb",
        child: "Enemy_Floormaster_Little",
        max: 3,
    },
    HolderSpawn {
        pack: "Pack/Actor/Enemy_DungeonBoss_Dodongo.pack.zs",
        holder: "Component/ActorHolderParam/Enemy_DungeonBoss_Dodongo.game__component__ActorHolderParam.bgyml",
        key: "SpawnBabyDodongo",
        graph: "AI/Enemy_DungeonBoss_Dodongo.utility.root.ainb",
        child: "Enemy_DungeonBoss_Dodongo_SpawnBabyDodongo",
        max: 10,
    },
    HolderSpawn {
        pack: "Pack/Actor/Enemy_MiddleBoss_BigOcto.pack.zs",
        holder: "Component/ActorHolderParam/Enemy_MiddleBoss_BigOcto.game__component__ActorHolderParam.bgyml",
        key: "Shabom",
        graph: "AI/Enemy_MiddleBoss_BigOcto.utility.root.ainb",
        child: "Enemy_Shabom_BigOctoChild",
        max: 24,
    },
];

pub const GOHMA_BOSS_PACK: &str = "Pack/Actor/Enemy_DungeonBoss_Gohma.pack.zs";
pub const GOHMA_BOSS_HOLDER: &str = "Component/ActorHolderParam/Enemy_DungeonBoss_Gohma.game__component__ActorHolderParam.bgyml";
pub const GOHMA_BOSS_KEY: &str = "Egg";
pub const GOHMA_BOSS_CHILD: &str = "Enemy_DungeonBoss_Gohma_Egg";
pub const GOHMA_LARVA_CHILD: &str = "Enemy_Gohma_Larva";
pub const FLOOR_TRUTH_CHILD: &str = "Enemy_Floormaster_Little_Truth";
pub const PEAHAT_CHILD: &str = "Enemy_Peahat_Larva";

pub const ALL_CHILDREN: [&str; 9] = [
    "Enemy_Gohma_Larva",
    "Enemy_Biri",
    "Enemy_Floormaster_Little",
    "Enemy_Floormaster_Little_Truth",
    "Enemy_Peahat_Larva",
    "Enemy_DungeonBoss_Gohma_Egg",
    "Enemy_DungeonBoss_Dodongo_SpawnBabyDodongo",
    "Enemy_DungeonBoss_Barinade_Jellyfish",
    "Enemy_Shabom_BigOctoChild",
];

pub fn sources() -> Vec<String> {
    let mut out: Set<String> = Set::new();
    for s in UTILITY_SPAWNS {
        out.insert(s.pack.to_string());
    }
    for p in [EGG_PACK, BOSS_EGG_PACK, GOHMA_BOSS_PACK, FLOOR_TRUTH_PACK, BARINADE_PACK] {
        out.insert(p.to_string());
    }
    out.into_iter().collect()
}

pub fn child_clones(t: &ST) -> Vec<(String, Tr)> {
    let mut out: Vec<(String, Tr)> = Vec::new();
    for child in ALL_CHILDREN {
        for tier in t.tiers(child) {
            if tier != Tr::M {
                out.push((child.to_string(), tier));
            }
        }
    }
    out
}

fn actor_for(child: &str, tier: Tr) -> String {
    if tier == Tr::M {
        child.to_string()
    } else {
        sized_actor_name(child, tier)
    }
}

fn key_bytes(a: &mut Ab, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn par(a: &mut Ab, seed: &str, kids: &[usize]) -> Res<usize> {
    let mut s: Sp = Sp::composite(PARALLEL, seed).prop(0, "EndPolicy", vec![0; 4]).prop(0, "ResultPolicy", vec![0; 4]);
    for k in kids {
        s = s.kid(*k, "");
    }
    a.add_node(&s)
}

fn random_create_tree(a: &mut Ab, prefix: &str, hold_key: &str, index: i32, child: &str, t: &ST) -> Res<usize> {
    let tiers: Vec<Tr> = t.tiers(child);
    let mut weighted: Vec<(Tr, u32)> = tiers.into_iter().map(|tr| (tr, t.weights.get(&tr).copied().unwrap_or(1).max(1))).collect();
    if weighted.is_empty() {
        weighted.push((Tr::M, 1));
    }
    build_weighted(a, prefix, hold_key, index, child, &weighted)
}

fn build_weighted(a: &mut Ab, prefix: &str, hold_key: &str, index: i32, child: &str, items: &[(Tr, u32)]) -> Res<usize> {
    let (tier, w): (Tr, u32) = items[0];
    let actor: String = actor_for(child, tier);
    let name_b: Vec<u8> = key_bytes(a, &actor);
    let key_b: Vec<u8> = key_bytes(a, hold_key);
    let leaf: usize = a.add_node(
        &Sp::node(CREATE, &format!("{prefix} create {index} {actor}"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .constant(0, "Index", index.to_le_bytes().to_vec())
            .constant(3, "ActorFileName", name_b)
            .constant(3, "Key", key_b),
    )?;
    if items.len() == 1 {
        return Ok(leaf);
    }
    let rest: u32 = items[1..].iter().map(|(_, x)| *x).sum();
    let other: usize = build_weighted(a, prefix, hold_key, index, child, &items[1..])?;
    let q: usize = a.add_node(
        &Sp::query(RANDOM, &format!("{prefix} rand {index} {}", tier.key()))
            .constant(2, "FalseProbability", (rest as f32).to_le_bytes().to_vec())
            .constant(2, "TrueProbability", (w as f32).to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    a.add_node(&switch(&format!("{prefix} pick {index} {}", tier.key()), q, leaf, other))
}

fn slot_filler(a: &mut Ab, prefix: &str, hold_key: &str, index: i32, child: &str, t: &ST) -> Res<usize> {
    let key_b: Vec<u8> = key_bytes(a, hold_key);
    let ready: usize = a.add_node(
        &Sp::query(VALID_LINK, &format!("{prefix} valid {index}"))
            .constant(0, "index", index.to_le_bytes().to_vec())
            .constant(3, "key", key_b)
            .out(1, "Bool"),
    )?;
    let idle: usize = a.add_node(&Sp::node(IDLE, &format!("{prefix} idle {index}")))?;
    let make: usize = random_create_tree(a, prefix, hold_key, index, child, t)?;
    a.add_node(&switch(&format!("{prefix} gate {index}"), ready, idle, make))
}

fn multi_slot_filler(a: &mut Ab, prefix: &str, hold_key: &str, max: i32, child: &str, t: &ST) -> Res<usize> {
    let mut slots: Vec<usize> = Vec::new();
    for i in 0..max {
        slots.push(slot_filler(a, prefix, hold_key, i, child, t)?);
    }
    if slots.len() == 1 {
        return Ok(slots[0]);
    }
    if slots.len() <= CHUNK {
        return par(a, &format!("{prefix} all"), &slots);
    }
    let mut groups: Vec<usize> = Vec::new();
    for (g, chunk) in slots.chunks(CHUNK).enumerate() {
        groups.push(par(a, &format!("{prefix} grp {g}"), chunk)?);
    }
    par(a, &format!("{prefix} top"), &groups)
}

fn verify_ainb(a: &Ab, label: &str) -> Res<Vec<u8>> {
    let bad: Vec<String> = ai::audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("enemy sizes {label}: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ab = Ab::parse(&out)?;
    if back.write()? != out {
        return Err(E::Msg(format!("enemy sizes {label}: graph does not round-trip")));
    }
    Ok(out)
}

pub fn patch_utility_graph(raw: &[u8], hold_key: &str, max: i32, child: &str, t: &ST) -> Res<Vec<u8>> {
    let mut a: Ab = Ab::parse(raw)?;
    if !a.find_els(CREATE).is_empty() {
        return Err(E::Msg(format!("enemy sizes: {child} utility graph is already patched")));
    }
    for i in a.find_els(READY_STATE) {
        crate::custom_enemies::floormaster_mini::rename(&mut a, i, VALID_LINK);
    }
    let top: usize = ai::root(&a).ok_or_else(|| E::Msg(format!("enemy sizes: {child} utility graph has no root")))?;
    let filler: usize = multi_slot_filler(&mut a, &format!("ootrr sz {hold_key}"), hold_key, max, child, t)?;
    if a.el_type(top) == PARALLEL {
        let idx: usize = a.params[top].group(2).len();
        let empty: u32 = a.pool.add("");
        a.params[top].add_plug(2, idx, Pg { a: filler as u32, b: empty, extra: Vec::new() })?;
    } else {
        let wrap: usize = par(&mut a, &format!("ootrr sz wrap {hold_key}"), &[top, filler])?;
        ai::set_root(&mut a, wrap)?;
    }
    verify_ainb(&a, child)
}

pub fn patch_gohma_summon(raw: &[u8], t: &ST) -> Res<Vec<u8>> {
    let mut a: Ab = Ab::parse(raw)?;
    if !a.find_els(CREATE).is_empty() {
        return Err(E::Format("enemy sizes: Queen Gohma summon graph is already patched"));
    }
    if a.els.len() <= GOHMA_CREATE_PARENT || a.el_name(GOHMA_CREATE_NODE) != GOHMA_CREATE_CLASS {
        return Err(E::Format("enemy sizes: Queen Gohma egg create node moved, the game files differ"));
    }
    let tree: usize = random_create_tree(&mut a, "ootrr sz gohma egg", GOHMA_BOSS_KEY, 0, GOHMA_BOSS_CHILD, t)?;
    let p: &mut ai::Param = a.params.get_mut(GOHMA_CREATE_PARENT).ok_or(E::Format("enemy sizes: Queen Gohma summon selector missing"))?;
    let s: usize = p.pl[0][0] as usize + p.pl[1][0] as usize;
    let e: usize = s + p.pl[2][0] as usize;
    let hits: Vec<usize> = (s..e).filter(|&j| p.plugs[j].a as usize == GOHMA_CREATE_NODE).collect();
    if hits.len() != 1 {
        return Err(E::Format("enemy sizes: Queen Gohma egg create plug changed, the game files differ"));
    }
    p.plugs[hits[0]].a = tree as u32;
    verify_ainb(&a, "Queen Gohma summon")
}

pub fn wild_holder_entry(max: i32, keep_sleep_delete: bool) -> Nd {
    let mut fields: Vec<(String, Nd)> = vec![
        ("DependencyWithHolder".to_string(), Nd::U32(DEPENDENCY)),
        ("IsAutoRecreate".to_string(), Nd::Bool(false)),
        ("IsCreateFirstWithHolder".to_string(), Nd::Bool(false)),
        ("IsEnableModelAlphaFadeIn".to_string(), Nd::Bool(false)),
        ("IsEnableSleepDeleteWithHolder".to_string(), Nd::Bool(keep_sleep_delete)),
        ("IsEnableWaitCreateAndIgnition".to_string(), Nd::Bool(false)),
        ("IsWildActor".to_string(), Nd::Bool(true)),
    ];
    if max > 1 {
        fields.push(("MaxActors".to_string(), Nd::I32(max)));
    }
    Nd::Map(fields)
}

pub fn patch_holder_wild(raw: &[u8], key: &str, max: i32) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let held: &mut Nd = y.root.get_mut(HELD).ok_or_else(|| E::Msg(format!("enemy sizes: holder for {key} has no {HELD}")))?;
    let sleep_del: bool = match held.get(key).and_then(|e| e.get("IsEnableSleepDeleteWithHolder")) {
        Some(Nd::Bool(b)) => *b,
        _ => true,
    };
    held.set(key, wild_holder_entry(max, sleep_del));
    y.write()
}

pub fn patch_barinade_holder(raw: &[u8], seed: &str, t: &ST) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let held: &mut Nd = y.root.get_mut(HELD).ok_or(E::Format("enemy sizes: Barinade holder has no ActorHoldSettings"))?;
    for key in BARINADE_KEYS {
        let tier: Tr = sp::roll_tier(&BARINADE_TIERS, &t.weights, &format!("enemy-size-spawn|{seed}|barinade|{key}"));
        let actor: String = actor_for(BARINADE_CHILD, tier);
        let entry: &mut Nd = held.get_mut(key).ok_or_else(|| E::Msg(format!("enemy sizes: Barinade holder missing {key}")))?;
        entry.set("Actor", Nd::Str(work(&pk::actor_file(&actor))));
    }
    y.write()
}

fn replace_entry(es: &mut Vec<En>, name: &str, data: Vec<u8>) {
    if let Some(e) = es.iter_mut().find(|e| e.name == name) {
        e.data = data;
    } else {
        es.push(En { name: name.to_string(), data });
    }
}

fn patch_holder_pack(raw: &[u8], s: HolderSpawn, t: &ST) -> Res<(Vec<u8>, Vec<(String, usize, String, usize)>)> {
    let mut es: Vec<En> = sa::parse(raw)?;
    let h_raw: Vec<u8> = sa::get(&es, s.holder).ok_or_else(|| E::Msg(format!("enemy sizes: {} has no {}", s.pack, s.holder)))?.data.clone();
    let g_raw: Vec<u8> = sa::get(&es, s.graph).ok_or_else(|| E::Msg(format!("enemy sizes: {} has no {}", s.pack, s.graph)))?.data.clone();
    let h_new: Vec<u8> = patch_holder_wild(&h_raw, s.key, s.max)?;
    let g_new: Vec<u8> = patch_utility_graph(&g_raw, s.key, s.max, s.child, t)?;
    let grown: Vec<(String, usize, String, usize)> = vec![
        (s.holder.to_string(), h_new.len(), s.holder.to_string(), h_raw.len()),
        (s.graph.to_string(), g_new.len(), s.graph.to_string(), g_raw.len()),
    ];
    replace_entry(&mut es, s.holder, h_new);
    replace_entry(&mut es, s.graph, g_new);
    Ok((sa::write(&es)?, grown))
}

fn patch_egg_pack(raw: &[u8], t: &ST) -> Res<Option<(Vec<u8>, Vec<(String, usize, String, usize)>)>> {
    let mut es: Vec<En> = sa::parse(raw)?;
    if sa::get(&es, mn::EGG_AI).is_some() {
        return Ok(None);
    }
    let h_raw: Vec<u8> = sa::get(&es, EGG_HOLDER).ok_or(E::Format("enemy sizes: egg pack has no holder"))?.data.clone();
    let g_raw: Vec<u8> = sa::get(&es, EGG_AI).ok_or(E::Format("enemy sizes: egg pack has no AI root"))?.data.clone();
    let h_new: Vec<u8> = patch_holder_wild(&h_raw, "Gohma_Larva", 1)?;
    let g_new: Vec<u8> = patch_utility_graph(&g_raw, "Gohma_Larva", 1, GOHMA_LARVA_CHILD, t)?;
    let grown: Vec<(String, usize, String, usize)> = vec![
        (EGG_HOLDER.to_string(), h_new.len(), EGG_HOLDER.to_string(), h_raw.len()),
        (EGG_AI.to_string(), g_new.len(), EGG_AI.to_string(), g_raw.len()),
    ];
    replace_entry(&mut es, EGG_HOLDER, h_new);
    replace_entry(&mut es, EGG_AI, g_new);
    Ok(Some((sa::write(&es)?, grown)))
}

fn patch_gohma_boss_pack(raw: &[u8], t: &ST) -> Res<(Vec<u8>, Vec<(String, usize, String, usize)>)> {
    let mut es: Vec<En> = sa::parse(raw)?;
    let h_raw: Vec<u8> = sa::get(&es, GOHMA_BOSS_HOLDER).ok_or(E::Format("enemy sizes: Queen Gohma has no holder"))?.data.clone();
    let g_raw: Vec<u8> = sa::get(&es, GOHMA_SUMMON).ok_or(E::Format("enemy sizes: Queen Gohma has no summon graph"))?.data.clone();
    let h_new: Vec<u8> = patch_holder_wild(&h_raw, GOHMA_BOSS_KEY, 3)?;
    let g_new: Vec<u8> = patch_gohma_summon(&g_raw, t)?;
    let grown: Vec<(String, usize, String, usize)> = vec![
        (GOHMA_BOSS_HOLDER.to_string(), h_new.len(), GOHMA_BOSS_HOLDER.to_string(), h_raw.len()),
        (GOHMA_SUMMON.to_string(), g_new.len(), GOHMA_SUMMON.to_string(), g_raw.len()),
    ];
    replace_entry(&mut es, GOHMA_BOSS_HOLDER, h_new);
    replace_entry(&mut es, GOHMA_SUMMON, g_new);
    Ok((sa::write(&es)?, grown))
}

fn patch_floormaster_truth_pack(raw: &[u8], t: &ST) -> Res<(Vec<u8>, Vec<(String, usize, String, usize)>)> {
    let mut es: Vec<En> = sa::parse(raw)?;
    let h_raw: Vec<u8> = sa::get(&es, FLOOR_TRUTH_HOLDER).ok_or(E::Format("enemy sizes: Floormaster Truth has no holder"))?.data.clone();
    let u_raw: Vec<u8> = sa::get(&es, FLOOR_UTIL_SRC).ok_or(E::Format("enemy sizes: Floormaster Truth has no utility graph"))?.data.clone();
    let b_raw: Vec<u8> = sa::get(&es, FLOOR_BSA_SRC).ok_or(E::Format("enemy sizes: Floormaster Truth has no BSAParam"))?.data.clone();
    let a_raw: Vec<u8> = sa::get(&es, FLOOR_TRUTH_ACTOR).ok_or(E::Format("enemy sizes: Floormaster Truth has no ActorParam"))?.data.clone();

    let h_new: Vec<u8> = patch_holder_wild(&h_raw, "Little", 3)?;
    let mut u_graph: Ab = Ab::parse(&patch_utility_graph(&u_raw, "Little", 3, FLOOR_TRUTH_CHILD, t)?)?;
    ai::retitle(&mut u_graph, FLOOR_TRUTH_UTIL_TITLE);
    let u_new: Vec<u8> = verify_ainb(&u_graph, "Floormaster Truth utility")?;

    let mut b_byml: By = By::parse(&b_raw)?;
    b_byml.root.set(UTIL_KEY, Nd::Str(FLOOR_TRUTH_UTIL_WORK.to_string()));
    let b_new: Vec<u8> = b_byml.write()?;

    let mut a_byml: By = By::parse(&a_raw)?;
    if !matches!(a_byml.root.get("Components"), Some(Nd::Map(_))) {
        a_byml.root.set("Components", Nd::Map(Vec::new()));
    }
    let comps: &mut Nd = a_byml.root.get_mut("Components").ok_or(E::Format("enemy sizes: Floormaster Truth Components not a map"))?;
    comps.set(BSA_REF, Nd::Str(format!("?{FLOOR_TRUTH_BSA}")));
    let a_new: Vec<u8> = a_byml.write()?;

    let grown: Vec<(String, usize, String, usize)> = vec![
        (FLOOR_TRUTH_HOLDER.to_string(), h_new.len(), FLOOR_TRUTH_HOLDER.to_string(), h_raw.len()),
        (FLOOR_TRUTH_UTIL.to_string(), u_new.len(), FLOOR_UTIL_SRC.to_string(), u_raw.len()),
        (FLOOR_TRUTH_BSA.to_string(), b_new.len(), FLOOR_BSA_SRC.to_string(), b_raw.len()),
        (FLOOR_TRUTH_ACTOR.to_string(), a_new.len(), FLOOR_TRUTH_ACTOR.to_string(), a_raw.len()),
    ];
    replace_entry(&mut es, FLOOR_TRUTH_HOLDER, h_new);
    replace_entry(&mut es, FLOOR_TRUTH_UTIL, u_new);
    replace_entry(&mut es, FLOOR_TRUTH_BSA, b_new);
    replace_entry(&mut es, FLOOR_TRUTH_ACTOR, a_new);
    Ok((sa::write(&es)?, grown))
}

fn patch_barinade_pack(raw: &[u8], seed: &str, t: &ST) -> Res<(Vec<u8>, Vec<(String, usize, String, usize)>)> {
    let mut es: Vec<En> = sa::parse(raw)?;
    let h_raw: Vec<u8> = sa::get(&es, BARINADE_HOLDER).ok_or(E::Format("enemy sizes: Barinade has no holder"))?.data.clone();
    let h_new: Vec<u8> = patch_barinade_holder(&h_raw, seed, t)?;
    let grown: Vec<(String, usize, String, usize)> = vec![(BARINADE_HOLDER.to_string(), h_new.len(), BARINADE_HOLDER.to_string(), h_raw.len())];
    replace_entry(&mut es, BARINADE_HOLDER, h_new);
    Ok((sa::write(&es)?, grown))
}

fn read_pack(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, path: &str) -> Res<(Vec<u8>, u32)> {
    let z: Vec<u8> = match have(path) {
        Some(v) => v,
        None => rf.read(path)?,
    };
    let id: u32 = dict_id(&z).unwrap_or(PACK_DICT);
    let raw: Vec<u8> = rf.zs.decompress(&z)?;
    Ok((raw, id))
}

fn raise(rst: &mut Rst, name: &str, want: u32) -> Res<()> {
    if want > rst.get(name).unwrap_or(0) {
        rst.set_size(name, want)?;
    }
    Ok(())
}

fn emit_pack(pack: &MP, rst: &mut Rst, path: &str, raw: Vec<u8>, id: u32, inner: &[(String, usize, String, usize)]) -> Res<()> {
    for (name, len, peer, peer_len) in inner {
        let want: u32 = file_size(rst, &[(peer.clone(), *peer_len)], name, *len)?;
        raise(rst, name, want)?;
    }
    raise(rst, path, pack_size(raw.len())?)?;
    let z: Vec<u8> = zs::compress_raw(&raw, Some(id))?;
    let out: Ot = Ot { path: path.to_string(), old: 0, new: raw.len(), z };
    pack.write_romfs(&out.path, &out.z)?;
    Ok(())
}

pub fn write(rf: &mut Rf, pack: &MP, rst: &mut Option<Rst>, seed: &str, t: &ST) -> Res<usize> {
    let root: PB = pack.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let tb: &mut Rst = rst.as_mut().ok_or(E::Format("enemy sizes: no size table"))?;
    let mut jobs: Vec<(String, Vec<u8>, u32, Vec<(String, usize, String, usize)>)> = Vec::new();
    crate::staging::with_staged(&root, |have| -> Res<()> {
        for s in UTILITY_SPAWNS {
            let (raw, id): (Vec<u8>, u32) = read_pack(rf, have, s.pack)?;
            let (new_raw, inner): (Vec<u8>, Vec<(String, usize, String, usize)>) = patch_holder_pack(&raw, s, t)?;
            jobs.push((s.pack.to_string(), new_raw, id, inner));
        }
        for ep in [EGG_PACK, BOSS_EGG_PACK] {
            let (raw, id): (Vec<u8>, u32) = read_pack(rf, have, ep)?;
            if let Some((new_raw, inner)) = patch_egg_pack(&raw, t)? {
                jobs.push((ep.to_string(), new_raw, id, inner));
            }
        }
        {
            let (raw, id): (Vec<u8>, u32) = read_pack(rf, have, GOHMA_BOSS_PACK)?;
            let (new_raw, inner): (Vec<u8>, Vec<(String, usize, String, usize)>) = patch_gohma_boss_pack(&raw, t)?;
            jobs.push((GOHMA_BOSS_PACK.to_string(), new_raw, id, inner));
        }
        {
            let (raw, id): (Vec<u8>, u32) = read_pack(rf, have, FLOOR_TRUTH_PACK)?;
            let (new_raw, inner): (Vec<u8>, Vec<(String, usize, String, usize)>) = patch_floormaster_truth_pack(&raw, t)?;
            jobs.push((FLOOR_TRUTH_PACK.to_string(), new_raw, id, inner));
        }
        {
            let (raw, id): (Vec<u8>, u32) = read_pack(rf, have, BARINADE_PACK)?;
            let (new_raw, inner): (Vec<u8>, Vec<(String, usize, String, usize)>) = patch_barinade_pack(&raw, seed, t)?;
            jobs.push((BARINADE_PACK.to_string(), new_raw, id, inner));
        }
        Ok(())
    })?;
    let count: usize = jobs.len();
    for (path, raw, id, inner) in jobs {
        emit_pack(pack, tb, &path, raw, id, &inner)?;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::size_data::table;

    fn dump() -> Option<PB> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        p.exists().then_some(p)
    }

    #[test]
    fn child_clones_cover_all_nine_spawner_children_for_all_four_sized_tiers() {
        let t: &ST = table().unwrap();
        let clones: Vec<(String, Tr)> = child_clones(t);
        assert_eq!(clones.len(), ALL_CHILDREN.len() * 4);
        assert!(clones.iter().all(|(_, tr)| *tr != Tr::M));
    }

    #[test]
    fn barinade_holder_picks_two_deterministic_sizes_in_s_m_l() {
        let t: &ST = table().unwrap();
        let raw: Vec<u8> = By {
            root: Nd::Map(vec![(
                HELD.to_string(),
                Nd::Map(vec![
                    ("JellyfishFirst".to_string(), Nd::Map(vec![("Actor".to_string(), Nd::Str("Work/Actor/Enemy_DungeonBoss_Barinade_Jellyfish.engine__actor__ActorParam.gyml".to_string()))])),
                    ("JellyfishSecond".to_string(), Nd::Map(vec![("Actor".to_string(), Nd::Str("Work/Actor/Enemy_DungeonBoss_Barinade_Jellyfish.engine__actor__ActorParam.gyml".to_string()))])),
                ]),
            )]),
            version: 7,
            big: false,
        }
        .write()
        .unwrap();
        let out: Vec<u8> = patch_barinade_holder(&raw, "seed-42", t).unwrap();
        let y: By = By::parse(&out).unwrap();
        let allowed: Vec<String> = BARINADE_TIERS.iter().map(|tr| work(&pk::actor_file(&actor_for(BARINADE_CHILD, *tr)))).collect();
        for key in BARINADE_KEYS {
            let got: &str = y.root.get(HELD).unwrap().get(key).unwrap().get("Actor").unwrap().as_str().unwrap();
            assert!(allowed.iter().any(|a| a == got), "{key}: {got}");
        }
        assert_eq!(out, patch_barinade_holder(&raw, "seed-42", t).unwrap());
    }

    #[test]
    fn real_romfs_spawner_packs_patch_audit_and_keep_shared_egg_parity() {
        let Some(dir) = dump() else {
            return;
        };
        let t: &ST = table().unwrap();
        let mut rf: Rf = Rf::open(&dir).unwrap();
        for s in UTILITY_SPAWNS {
            let z: Vec<u8> = rf.read(s.pack).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&z).unwrap();
            let (out, inner): (Vec<u8>, Vec<(String, usize, String, usize)>) = patch_holder_pack(&raw, s, t).unwrap();
            assert_eq!(inner.len(), 2);
            let es: Vec<En> = sa::parse(&out).unwrap();
            let g: Ab = Ab::parse(&sa::get(&es, s.graph).unwrap().data).unwrap();
            assert!(ai::audit(&g).is_empty());
            assert_eq!(g.find_els(CREATE).len(), s.max as usize * 5);
        }
        let egg_raw: Vec<u8> = rf.zs.decompress(&rf.read(EGG_PACK).unwrap()).unwrap();
        let boss_egg_raw: Vec<u8> = rf.zs.decompress(&rf.read(BOSS_EGG_PACK).unwrap()).unwrap();
        let (egg_out, _): (Vec<u8>, _) = patch_egg_pack(&egg_raw, t).unwrap().unwrap();
        let (boss_egg_out, _): (Vec<u8>, _) = patch_egg_pack(&boss_egg_raw, t).unwrap().unwrap();
        let egg_es: Vec<En> = sa::parse(&egg_out).unwrap();
        let boss_egg_es: Vec<En> = sa::parse(&boss_egg_out).unwrap();
        assert_eq!(sa::get(&egg_es, EGG_AI).unwrap().data, sa::get(&boss_egg_es, EGG_AI).unwrap().data);
        assert_eq!(sa::get(&egg_es, EGG_HOLDER).unwrap().data, sa::get(&boss_egg_es, EGG_HOLDER).unwrap().data);

        let gohma_raw: Vec<u8> = rf.zs.decompress(&rf.read(GOHMA_BOSS_PACK).unwrap()).unwrap();
        let (gohma_out, _): (Vec<u8>, _) = patch_gohma_boss_pack(&gohma_raw, t).unwrap();
        let gohma_g: Ab = Ab::parse(&sa::get(&sa::parse(&gohma_out).unwrap(), GOHMA_SUMMON).unwrap().data).unwrap();
        assert!(ai::audit(&gohma_g).is_empty());

        let truth_raw: Vec<u8> = rf.zs.decompress(&rf.read(FLOOR_TRUTH_PACK).unwrap()).unwrap();
        let (truth_out, _): (Vec<u8>, _) = patch_floormaster_truth_pack(&truth_raw, t).unwrap();
        let truth_es: Vec<En> = sa::parse(&truth_out).unwrap();
        assert!(sa::get(&truth_es, FLOOR_TRUTH_UTIL).is_some());
        assert!(sa::get(&truth_es, FLOOR_TRUTH_BSA).is_some());

        let bari_raw: Vec<u8> = rf.zs.decompress(&rf.read(BARINADE_PACK).unwrap()).unwrap();
        let (bari_out, _): (Vec<u8>, _) = patch_barinade_pack(&bari_raw, "test-seed", t).unwrap();
        assert!(sa::get(&sa::parse(&bari_out).unwrap(), BARINADE_HOLDER).is_some());
    }
}
