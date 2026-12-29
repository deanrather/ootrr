use std::collections::{BTreeMap as Tree, BTreeSet as Set};

use crate::ainb::{audit, retitle, Ainb as Ai};
use crate::bfres::{self, Mat};
use crate::bool_exp::{self as bx, row_hash, tok, OP_AND, OP_NOT};
use crate::byml::{Byml as By, Node as Nd};
use crate::chest_slot::LIST;
use crate::custom_enemies::kit::{replace_exact, Graph as Kit};
use crate::difficulty::ambush::{actor, euler, fresh, list, vec3, ROW};
use crate::difficulty::encounters::FINGERS;
use crate::difficulty::enemy_bound::{Row, Verdict as Vd};
use crate::difficulty::enemy_presence::{in_soil, presence, soul_terms, table, wants, Want, JOIN, KEY, KEYS};
use crate::difficulty::enemy_seals::{clone_byml_entry as clone_entry, neg_presence, traced};
use crate::difficulty::extras::{gyaml, raw};
use crate::difficulty::gates::{self, Gate};
use crate::enemy_rando::data as ed;
use crate::enemy_rando::write::{Put, MAX_BANC_ACTORS as MAX};
use crate::error::{Error as E, Res};
use crate::flags::hash_name as hn;
use crate::fres::merge::{check as sound, collapse};
use crate::pickup_pack::rows::{find, id, ACTOR_INFO, GAME_ACTOR_INFO, VARIATION};
use crate::placement::hash_of as hof;
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry as Se};
use crate::slice::enemy_rules::watched;
use crate::song_models::{rename, NAMES};
use crate::staging::{Out, BANC_DICT};
use crate::tex::repaint::repaint;
use crate::zs;

const BASE_PACK: &str = "Pack/Actor/Obj_Spirit_Poe_Imprisoned_02.pack.zs";
const GHOST_PACK: &str = "Pack/Actor/Obj_OOTRR_SoulGhost.pack.zs";
pub(crate) const GHOST_ACTOR: &str = "Obj_OOTRR_SoulGhost";
const FLOAT_Y: f32 = 0.90;
const ON_FLOOR: f64 = 0.5;
const NEAR: f32 = 2.2;
const BLOB: &str = "Animal_KokiriForest_Insect_D";
const BLOB_ACTOR: &str = "Animal_Kokiri_Insect_D";
const BLOB_CORE: &str = "Core__Mt_Core";
const BLOB_BODY: &str = "Mt_Body";
const BLOB_ROW_KEYS: [&str; 4] = [FMDB, "ModelAabbMax", "ModelAabbMin", "PreActorRenderInfoHeapSize"];
const GLOWS: [&str; 2] = ["ns_emission_intensity", "p_gohst_direct_intensity_coef"];
const LIGHTS: [&str; 3] = ["p_gohst_directional_light_color", "p_ghost_top_ambient_color", "p_ghost_bottom_ambient_color"];
const BASE_SKIN: &str = "Mt_Body_Animal_KokiriForest_Insect_D_Alb";
const SKIN: &str = "Mt_Body_OOTRR_SoulGhost_Black_Shadow_Alb";
const BASE_TEX: &str = "Tex/Mt_Body_Animal_KokiriForest_Insect_D_Alb.bntx.zs";
const TEX: &str = "Tex/Mt_Body_OOTRR_SoulGhost_Black_Shadow_Alb.bntx.zs";
const BASE_MODEL: &str = "Model/Animal_KokiriForest_Insect_D.Animal_KokiriForest_Insect_D.bfres.zs";
const MODEL: &str = "Model/Obj_OOTRR_SoulGhost.Animal_KokiriForest_Insect_D.bfres.zs";
const FMDB: &str = "FmdbName";
const PROJECT: &str = "ModelProjectName";
const COPIES: [(&str, &str); 2] = [(MODEL, BASE_MODEL), (TEX, BASE_TEX)];
const BASE_BONE: &str = "Spine_1";
const BONE: &str = "Skl_Root";
const BASE_ACTOR: &str = "Obj_Spirit_Poe_Imprisoned_02";
const SEED: &str = "ootrr enemy soul ghosts";
const PREFIX: &str = "Ootrr_SoulGhost_";
const TGT: &str = "Tgt";
const NO_HIT: &str = "NoHit";
const BASE_PARAM: &str = "Actor/Obj_Spirit_Poe_Imprisoned_02.engine__actor__ActorParam.bgyml";
const BASE_LOOK: &str = "Component/ModelInfo/Obj_Spirit_Poe.engine__component__ModelInfo.bgyml";
const LOOK: &str = "Component/ModelInfo/Obj_OOTRR_SoulGhost.engine__component__ModelInfo.bgyml";
const BASE_ELINK: &str = "Component/ELink/Obj_Spirit_Poe_Imprisoned_02.engine__component__ELinkParam.bgyml";
const BASE_CALC: &str = "Component/ActorPositionCalculatorParam/Obj_Spirit_Poe.game__component__ActorPositionCalculatorParam.bgyml";
const CALC: &str = "Component/ActorPositionCalculatorParam/Obj_OOTRR_SoulGhost.game__component__ActorPositionCalculatorParam.bgyml";
const BASE_SLINK: &str = "Component/SLink/Obj_Spirit_Poe_Imprisoned_02.engine__component__SLinkParam.bgyml";
const SLINK: &str = "Component/SLink/Obj_OOTRR_SoulGhost.engine__component__SLinkParam.bgyml";
const BASE_PHYSICS: &str = "Component/Physics/Obj_Spirit_Poe_Imprisoned_DefaultActor.engine__component__PhysicsParam.bgyml";
const BASE_SET: &str = "Phive/ControllerSetParam/Obj_Spirit_Poe_Imprisoned_DefaultActor.phive__ControllerSetParam.bgyml";
const BASE_SENSOR: &str = "Phive/RigidBodySensorParam/Obj_Spirit_Poe_Imprisoned_DefaultActor.phive__RigidBodySensorParam.bgyml";
const PARAM: &str = "Actor/Obj_OOTRR_SoulGhost.engine__actor__ActorParam.bgyml";
const PHYSICS: &str = "Component/Physics/Obj_OOTRR_SoulGhost.engine__component__PhysicsParam.bgyml";
const SET: &str = "Phive/ControllerSetParam/Obj_OOTRR_SoulGhost.phive__ControllerSetParam.bgyml";
const SENSOR: &str = "Phive/RigidBodySensorParam/Obj_OOTRR_SoulGhost.phive__RigidBodySensorParam.bgyml";
const BASE_AI_INFO: &str = "AI/AIInfo/Obj_Spirit_Poe_Imprisoned_DefaultActor.engine__actor__AIInfo.bgyml";
const BASE_ROOT_AI: &str = "AI/Obj_Spirit_Poe_Imprisoned_DefaultActor.root.ainb";
const AI_INFO: &str = "AI/AIInfo/Obj_OOTRR_SoulGhost.engine__actor__AIInfo.bgyml";
const ROOT_AI: &str = "AI/Obj_OOTRR_SoulGhost.root.ainb";
const ROOT_AIN: &str = "Work/AI/Root/Obj_OOTRR_SoulGhost.root.ain";
const AI_TITLE: &str = "Obj_OOTRR_SoulGhost.root";

pub(crate) fn pack_peer(path: &str) -> Option<String> {
    (path == GHOST_PACK).then(|| BASE_PACK.to_string())
}

pub(crate) fn size_peer(path: &str) -> Option<String> {
    COPIES.iter().find(|c| c.0 == path).map(|c| c.1.to_string())
}

pub(crate) fn sources() -> Vec<String> {
    [BASE_PACK, NAMES].into_iter().chain(COPIES.iter().map(|c| c.1)).map(str::to_string).collect()
}

#[cfg(test)]
pub(crate) fn writes(path: &str) -> bool {
    path == GHOST_PACK || size_peer(path).is_some()
}

fn reskin(b: &mut [u8]) -> Res<()> {
    if rename(b, BASE_SKIN, SKIN)? == 0 {
        return Err(E::Format("enemy ghosts: the blob does not name its colour texture, the game files differ"));
    }
    Ok(())
}

fn shadow(raw: &[u8], keys: &Tree<String, u64>) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    let ms: Vec<Mat> = bfres::mats(&b)?;
    let key = |k: &str| -> Res<u64> { keys.get(k).copied().ok_or_else(|| E::Msg(format!("enemy ghosts: the shader names lack {k}"))) };
    let bad = |k: &str| -> E { E::Msg(format!("enemy ghosts: the blob has no {k}, the game files differ")) };
    for k in GLOWS {
        let at: usize = bfres::scalar(&ms, BLOB_BODY, key(k)?).ok_or_else(|| bad(k))?.at;
        bfres::write1(&mut b, at, 0.0)?;
    }
    for k in LIGHTS {
        let at: usize = bfres::find(&ms, BLOB_BODY, key(k)?).ok_or_else(|| bad(k))?.at;
        bfres::write4(&mut b, at, [0.0, 0.0, 0.0, 1.0])?;
    }
    reskin(&mut b)?;
    collapse(&mut b, &[BLOB_CORE])?;
    sound(&b)?;
    Ok(b)
}

fn black(raw: &[u8]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    if repaint(&mut b, &|_| [0, 0, 0])?.changed == 0 {
        return Err(E::Format("enemy ghosts: the blob's colour texture could not be painted"));
    }
    reskin(&mut b)?;
    Ok(b)
}

fn stage_look(rf: &mut Romfs) -> Res<Vec<Out>> {
    let keys: Tree<String, u64> = bfres::keys(&rf.read_zs(NAMES)?)?;
    let mut outs: Vec<Out> = Vec::new();
    for (path, base) in COPIES {
        let z: Vec<u8> = rf.read(base)?;
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let new: Vec<u8> = if path == MODEL { shadow(&raw, &keys)? } else { black(&raw)? };
        outs.push(Out { path: path.to_string(), old: 0, new: new.len(), z: zs::compress_raw(&new, zs::dict_of(&z))? });
    }
    Ok(outs)
}

fn row_edit(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let blob: Nd = find(&y, BLOB_ACTOR).ok_or(E::Format("enemy ghosts: the blob has no actor row"))?.clone();
    let r: &mut Nd = y.root.as_arr_mut().and_then(|v| v.iter_mut().find(|r| id(r) == Some(GHOST_ACTOR))).ok_or(E::Format("enemy ghosts: the ghost has no actor row"))?;
    for k in ["ModelVariationFmabName", "ModelVariationFmabFrame", "ASInfoAutoPlayMaterials", VARIATION, "ELinkUserName"] {
        r.remove(k);
    }
    for (k, v) in [PROJECT, "SLinkUserName"].map(|k| (k, Nd::Str(GHOST_ACTOR.to_string()))).into_iter().chain(BLOB_ROW_KEYS.into_iter().filter_map(|k| Some((k, blob.get(k)?.clone())))) {
        if r.get(k).is_some() {
            r.set(k, v);
        }
    }
    y.write()
}

fn work(path: &str) -> Nd {
    Nd::Str(format!("Work/{}.gyml", path.trim_end_matches(".bgyml")))
}

fn float_y(d: &ed::Data, id: &str, y: f32) -> f32 {
    let raised = |p: &&ed::Placement| -> bool { p.spot.as_ref().and_then(|s| s.floor_drop).is_none_or(|f| f > ON_FLOOR) };
    d.placement(id).filter(raised).and_then(|p| p.item_spot).map_or(y, |s| s[1] as f32) + FLOAT_Y
}

fn ghost_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut g: Kit = Kit::from_ainb(Ai::parse(raw)?);
    let link: usize = g.player_pos("soul ghost player")?;
    let me: usize = g.actor_pos("soul ghost me")?;
    let dist: usize = g.dist_on("soul ghost dist", true, me, (link, 0))?;
    let mut side = |tag: &str, visible: bool| -> Res<usize> {
        let look: usize = g.set_visible(&format!("soul ghost look {tag}"), visible, true)?;
        let hold: usize = g.dummy(&format!("soul ghost hold {tag}"))?;
        g.parallel(&format!("soul ghost {tag}"), 0, 0, &[look, hold])
    };
    let near: usize = side("near", true)?;
    let far: usize = side("far", false)?;
    let show: usize = g.less_or_equal_f32("soul ghost show", (dist, 0), NEAR, false, near, far)?;
    let mut a: Ai = g.set_root(show)?;
    retitle(&mut a, AI_TITLE);
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("enemy ghosts: {}", bad.join(", "))));
    }
    a.write()
}

fn stage_pack(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    if have(GHOST_PACK).is_some() || rf.has(GHOST_PACK)? {
        return Err(E::Msg(format!("enemy ghosts: {GHOST_ACTOR} is already there (a second patch)")));
    }
    let (old, dict): (Vec<u8>, Option<u32>) = gates::read_zs(rf, have, BASE_PACK)?;
    let mut es: Vec<Se> = sarc::parse(&old)?;
    let param: Vec<u8> = clone_entry(&es, BASE_PARAM, |r| {
        let c: &mut Nd = r.get_mut("Components").ok_or(E::Format("enemy ghosts: the actor file lacks Components"))?;
        if c.get("AttentionSenderRef").is_some() {
            return Err(E::Format("enemy ghosts: the base actor can be targeted, the game files differ"));
        }
        c.set("PhysicsRef", Nd::Str(format!("?{PHYSICS}")));
        c.set("AIInfoRef", Nd::Str(format!("?{AI_INFO}")));
        c.set("ActorPositionCalculatorRef", Nd::Str(format!("?{CALC}")));
        for (k, old, new) in [("ModelInfoRef", None, format!("?{LOOK}")), ("ELinkRef", Some(BASE_ELINK), String::new()), ("SLinkRef", Some(BASE_SLINK), format!("?{SLINK}"))] {
            let was: Option<&str> = c.get(k).and_then(Nd::as_str).and_then(|s| s.strip_prefix('?'));
            if was.is_none() || old.is_some_and(|o| was != Some(o)) {
                return Err(E::Msg(format!("enemy ghosts: the base actor has another {k}, the game files differ")));
            }
            c.set(k, Nd::Str(new));
        }
        Ok(())
    })?;
    let look: Vec<u8> = clone_entry(&es, BASE_LOOK, |r| {
        r.remove(VARIATION);
        if r.get(PROJECT).is_none() || r.get("$parent").is_some() {
            return Err(E::Format("enemy ghosts: the base model info differs from the game's"));
        }
        r.set(PROJECT, Nd::Str(GHOST_ACTOR.to_string()));
        r.set(FMDB, Nd::Str(BLOB.to_string()));
        Ok(())
    })?;
    let calc: Vec<u8> = clone_entry(&es, BASE_CALC, |r| match replace_exact(r, BASE_BONE, BONE) {
        0 => Err(E::Format("enemy ghosts: the base actor looks at another bone, the game files differ")),
        _ => Ok(()),
    })?;
    let sounds: Vec<u8> = clone_entry(&es, BASE_SLINK, |r| {
        r.set("UserName", Nd::Str(GHOST_ACTOR.to_string()));
        Ok(())
    })?;
    let info: Vec<u8> = clone_entry(&es, BASE_AI_INFO, |r| {
        r.set("RootAIRef", Nd::Str(ROOT_AIN.to_string()));
        Ok(())
    })?;
    let graph: Vec<u8> = ghost_graph(&sarc::get(&es, BASE_ROOT_AI).ok_or(E::Format("enemy ghosts: the base pack lacks its graph"))?.data)?;
    let physics: Vec<u8> = clone_entry(&es, BASE_PHYSICS, |r| {
        r.set("ControllerSetPath", work(SET));
        Ok(())
    })?;
    let set: Vec<u8> = clone_entry(&es, BASE_SET, |r| {
        let ss: &mut Vec<Nd> = r.get_mut("RigidBodySensorNamePathAry").and_then(Nd::as_arr_mut).ok_or(E::Format("enemy ghosts: the controller set lists no sensors"))?;
        match ss.as_mut_slice() {
            [s] if s.get("Name").and_then(Nd::as_str) == Some(TGT) => {
                s.set("FilePath", work(SENSOR));
                Ok(())
            }
            _ => Err(E::Format("enemy ghosts: the controller set has other sensors than Tgt")),
        }
    })?;
    let sensor: Vec<u8> = clone_entry(&es, BASE_SENSOR, |r| {
        r.set("EnableLayerHitMask", Nd::Str(NO_HIT.to_string()));
        Ok(())
    })?;
    es.retain(|e| e.name != BASE_PARAM);
    for (name, data) in [(PARAM, param), (PHYSICS, physics), (SET, set), (SENSOR, sensor), (AI_INFO, info), (ROOT_AI, graph), (LOOK, look), (CALC, calc), (SLINK, sounds)] {
        es.push(Se { name: name.to_string(), data });
    }
    let new: Vec<u8> = sarc::write(&es)?;
    let mut outs: Vec<Out> = vec![Out { path: GHOST_PACK.to_string(), old: 0, new: new.len(), z: zs::compress_raw(&new, dict)? }];
    for mut o in gates::clone_actor_rsdb(rf, have, BASE_ACTOR, GHOST_ACTOR, old.len(), new.len())? {
        if [ACTOR_INFO, GAME_ACTOR_INFO].contains(&o.path.as_str()) {
            let raw: Vec<u8> = row_edit(&rf.zs.decompress(&o.z)?)?;
            o = Out { new: raw.len(), z: zs::compress_raw(&raw, zs::dict_of(&o.z))?, ..o };
        }
        outs.push(o);
    }
    outs.extend(stage_look(rf)?);
    Ok(outs)
}

fn haunted<'a>(d: &ed::Data, rows: &'a [Row], active: &[Gate], holders: &Set<String>) -> Vec<&'a Row> {
    let mut ids: Set<String> = holders.clone();
    for g in d.gates.values().filter(|g| !g.souls.is_empty()).chain(active.iter().filter_map(|g| traced(d, g))) {
        ids.extend(watched(d, g));
        ids.extend(g.watches.iter().map(|w| w.placement.clone()));
    }
    let guards: Vec<String> = active.iter().filter(|g| traced(d, g).is_some()).map(|g| format!("extra/gate/{:02}/", g.id)).collect();
    rows.iter()
        .filter(|r| matches!(r.verdict, Vd::Bound(_)) && !r.id.starts_with(ROW))
        .filter(|r| ids.contains(&r.id) || guards.iter().any(|p| r.id.starts_with(p)))
        .collect()
}

fn ghost_presence(a: &Nd, soul: &str, game: &By, exps: &mut Tree<String, Vec<Nd>>) -> Res<Nd> {
    let name: &str = a.get(KEY).and_then(|p| p.get(KEYS[0])).and_then(Nd::as_str).ok_or_else(|| E::Msg(format!("enemy ghosts: {} does not wait for {soul}", gyaml(a))))?;
    if name == soul {
        return Ok(neg_presence(soul));
    }
    let bad = || -> E { E::Msg(format!("enemy ghosts: the presence {name} is not {soul} and an old condition")) };
    if !name.starts_with(&format!("{soul}{JOIN}")) {
        return Err(bad());
    }
    let k: u64 = u64::from(hn(name));
    let all: &[Nd] = table(game, "BoolExp")?.iter().find(|r| row_hash(r) == Some(k)).and_then(|r| r.get("Values")).and_then(Nd::as_arr).ok_or_else(bad)?;
    let mut f: Vec<Nd> = soul_terms(soul);
    let and: [Nd; 1] = [tok(OP_AND, None)];
    let old: &[Nd] = all.strip_prefix(f.as_slice()).and_then(|v| v.strip_suffix(and.as_slice())).filter(|v| !v.is_empty()).ok_or_else(bad)?;
    f.push(tok(OP_NOT, None));
    f.extend_from_slice(old);
    f.extend(and);
    let ghost: String = format!("{PREFIX}{name}");
    let p: Nd = presence(&ghost);
    exps.insert(ghost, f);
    Ok(p)
}

pub(crate) fn stage(rf: &mut Romfs, have: Have, d: &ed::Data, rows: &[Row], puts: &[Put], active_gates: &[Gate], holders: &Set<String>) -> Res<(Vec<Out>, usize)> {
    let bound: Vec<&Row> = haunted(d, rows, active_gates, holders);
    if bound.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let want: Want = wants(rf, d, &bound, puts)?.0;
    let game: By = By::parse(&raw(rf, have, LIST)?.0)?;
    let mut exps: Tree<String, Vec<Nd>> = Tree::new();
    let mut outs: Vec<Out> = Vec::new();
    let mut placed: usize = 0;
    for (file, hs) in &want {
        let (b, dict): (Vec<u8>, Option<u32>) = raw(rf, have, file)?;
        let mut y: By = By::parse(&b)?;
        let Some(acts) = y.root.get("Actors").and_then(Nd::as_arr) else {
            continue;
        };
        let mut used: Set<u64> = acts.iter().filter_map(hof).collect();
        let mut add: Vec<Nd> = Vec::new();
        for a in acts.iter().filter(|a| gyaml(a) != FINGERS && !in_soil(a)) {
            let Some((h, (id, soul))) = hof(a).and_then(|h| hs.get(&h).map(|x| (h, x))) else {
                continue;
            };
            if acts.len() + add.len() >= MAX {
                break;
            }
            let at: [f32; 3] = vec3(a, "Translate").ok_or_else(|| E::Msg(format!("enemy ghosts: {id} has no position")))?;
            let p: Nd = ghost_presence(a, soul, &game, &mut exps)?;
            let mut gh: u64 = fresh(&[&b], &format!("{SEED} {file} {h:016x}"));
            while !used.insert(gh) {
                gh = gh.wrapping_add(1);
            }
            let mut g: Nd = actor(GHOST_ACTOR, gh, [at[0], float_y(d, id, at[1]), at[2]], euler(0.0, 0.0));
            g.set(KEY, p);
            add.push(g);
        }
        if add.is_empty() {
            continue;
        }
        placed += add.len();
        list(&mut y, "Actors")?.extend(add);
        let new: Vec<u8> = y.write()?;
        outs.push(Out { path: file.clone(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(dict.unwrap_or(BANC_DICT)))? });
    }
    if placed == 0 {
        return Ok((Vec::new(), 0));
    }
    if !exps.is_empty() {
        let add: Vec<(String, Vec<Nd>)> = exps.into_iter().collect();
        outs.push(edit_zs(rf, have, LIST, |r: &[u8]| {
            let mut y: By = By::parse(r)?;
            bx::add(&mut y, &add, "enemy ghosts")?;
            y.write()
        })?);
    }
    outs.extend(stage_pack(rf, have)?);
    Ok((outs, placed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{root, title};
    use crate::bool_exp::OP_BOOL;
    use crate::difficulty::enemy_bound::bound_mode;
    use crate::difficulty::extras::EXT;
    use crate::difficulty::hook::{graph_of, PARALLEL};
    use crate::difficulty::{worked_holders, Opts};
    use crate::enemy_souls::souls::FLAG_PREFIX as FP;
    use crate::enemy_souls::Mode;
    use crate::flow_sim::db::Db;
    use crate::flow_sim::expr::truth;
    use crate::flow_sim::state::{State, V};
    use crate::fres::model::{read, Model, Shape, Vtx};
    use crate::modpack::Pack;
    use crate::rsizetable::{self as rst, Rst};
    use crate::tex::bntx::{parse as textures, Tex};
    use crate::tex::image::Img;
    use crate::tex::surface::decode;

    const BOOL: usize = 1;
    const F32: usize = 2;
    const VEC3: usize = 4;

    fn game() -> Option<Romfs> {
        let on: bool = std::env::var("OOTRR_TESTS").is_ok_and(|w| w.split(',').any(|x| matches!(x.trim(), "difficulty" | "all")));
        let Some(root) = std::env::var_os("OOTRR_ROMFS").filter(|_| on) else {
            eprintln!("skipped: set OOTRR_TESTS=difficulty and OOTRR_ROMFS");
            return None;
        };
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn built(rf: &mut Romfs, name: &str, o: &Opts, mode: Mode) -> Vec<Out> {
        built_with(rf, name, o, mode, &Set::new())
    }

    fn built_with(rf: &mut Romfs, name: &str, o: &Opts, mode: Mode, holders: &Set<String>) -> Vec<Out> {
        let dir: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_ghosts_{name}_{}", std::process::id()));
        let pk: Pack = Pack::begin(&dir, "0100000000000000", "ghosts").unwrap();
        let mut late: Vec<Out> = Vec::new();
        worked_holders(rf, &pk, o, "ghosts", &[], mode, holders, &mut late).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        late
    }

    fn yaml(rf: &mut Romfs, o: &Out) -> By {
        By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap()
    }

    fn acts(y: &By) -> &[Nd] {
        y.root.get("Actors").and_then(Nd::as_arr).unwrap()
    }

    fn is_ghost(a: &Nd) -> bool {
        gyaml(a) == GHOST_ACTOR
    }

    fn names(n: &Nd, hs: &Set<u64>) -> bool {
        match n {
            Nd::U64(h) => hs.contains(h),
            Nd::Arr(v) => v.iter().any(|x| names(x, hs)),
            Nd::Map(m) => m.iter().any(|(_, x)| names(x, hs)),
            _ => false,
        }
    }

    fn flag_of(a: &Nd) -> Option<(&str, bool)> {
        let p: &Nd = a.get(KEY)?;
        Some((p.get(KEYS[0])?.as_str()?, p.get(KEYS[2]) == Some(&Nd::Bool(true))))
    }

    fn bools_of(l: &By, name: &str) -> Set<u32> {
        let k: u64 = u64::from(hn(name));
        let vs: Vec<Nd> = table(l, "BoolExp").unwrap().iter().find(|r| row_hash(r) == Some(k)).and_then(|r| r.get("Values")).and_then(Nd::as_arr).map(|v| v.to_vec()).unwrap_or_default();
        vs.iter()
            .filter_map(|t| match t.as_arr() {
                Some([Nd::U64(op), Nd::U64(h)]) if *op == OP_BOOL => u32::try_from(*h).ok(),
                _ => None,
            })
            .collect()
    }

    #[derive(Default)]
    struct Seen {
        ghosts: usize,
        old: usize,
        old_true: usize,
        old_false: usize,
        spots: usize,
        high: Vec<String>,
        maps: Tree<String, usize>,
    }

    fn check_pair(db: &Db, l: &By, foe: &Nd, ghost: &Nd, s: &mut Seen) {
        let (fname, fneg): (&str, bool) = flag_of(foe).unwrap();
        let (gname, gneg): (&str, bool) = flag_of(ghost).unwrap();
        assert!(!fneg, "{fname}");
        assert_eq!(ghost.get(KEY).unwrap().get(KEYS[1]), Some(&Nd::Bool(true)), "{gname}: a lazy check");
        let souls: Vec<u32> = fname.split(JOIN).take_while(|p| p.starts_with(FP)).map(hn).collect();
        let plain: bool = fname.split(JOIN).all(|p| p.starts_with(FP));
        assert_eq!(plain, gneg, "{gname}: a negated soul without an old condition, a formula with one");
        let rest: Vec<u32> = bools_of(l, fname).into_iter().filter(|h| !souls.contains(h)).collect();
        assert!(souls.len() + rest.len() < 12, "{fname}: too many flags to try them all");
        for bits in 0u32..1 << rest.len() {
            let mut x: State = State::new();
            for (i, h) in rest.iter().enumerate() {
                x.v.insert(*h, V::B(bits >> i & 1 == 1));
            }
            let full: u32 = (1 << souls.len()) - 1;
            for h in &souls {
                x.v.insert(*h, V::B(true));
            }
            let old: bool = truth(db, &x, hn(fname), 0).unwrap();
            for own in 0..=full {
                for (i, h) in souls.iter().enumerate() {
                    x.v.insert(*h, V::B(own >> i & 1 == 1));
                }
                let foe_on: bool = truth(db, &x, hn(fname), 0).unwrap();
                let ghost_on: bool = truth(db, &x, hn(gname), 0).unwrap() != gneg;
                assert_eq!(foe_on, own == full && old, "{fname} souls {own:b} others {bits:b}");
                assert_eq!(ghost_on, own != full && old, "{gname} souls {own:b} others {bits:b}");
            }
            if !plain {
                s.old_true += usize::from(old);
                s.old_false += usize::from(!old);
            }
        }
        s.old += usize::from(!plain);
    }

    fn check_height(d: &ed::Data, foe: &Nd, ghost: &Nd, s: &mut Seen) {
        let (at, up): ([f32; 3], [f32; 3]) = (vec3(foe, "Translate").unwrap(), vec3(ghost, "Translate").unwrap());
        let p: Option<&ed::Placement> = hof(foe).and_then(|h| d.by_hash(h));
        let id: &str = p.map_or("a custom gate guard", |p| p.id.as_str());
        let drop: Option<f64> = p.and_then(|p| p.spot.as_ref()).and_then(|s| s.floor_drop);
        let base: f64 = match p.and_then(|p| p.item_spot) {
            Some(spot) if drop.is_none_or(|f| f > 0.5) => {
                s.spots += 1;
                spot[1]
            }
            _ => f64::from(at[1]),
        };
        assert!((f64::from(up[1]) - base - 0.9).abs() < 1e-3, "{id}: {at:?} {up:?}");
        let Some(f) = drop else {
            return;
        };
        let above: f64 = f64::from(up[1] - at[1]) + f;
        assert!(above > 0.4, "{id}: the ghost is {above} above the floor");
        if above > 1.4 {
            s.high.push(format!("{} {id} {above:.1}", gyaml(foe)));
        }
    }

    fn check(rf: &mut Romfs, d: &ed::Data, outs: &[Out], mode: Mode) -> Seen {
        let raw_list: Vec<u8> = match outs.iter().find(|o| o.path == LIST) {
            Some(o) => rf.zs.decompress(&o.z).unwrap(),
            None => rf.read_zs(LIST).unwrap(),
        };
        let l: By = By::parse(&crate::enemy_souls::flags::add_flags_mode(&raw_list, mode, &[]).unwrap()).unwrap();
        let db: Db = Db::from_list(&l).unwrap();
        let mut s: Seen = Seen::default();
        for o in outs.iter().filter(|o| o.path.ends_with(EXT)) {
            let y: By = yaml(rf, o);
            let (ghosts, others): (Vec<&Nd>, Vec<&Nd>) = acts(&y).iter().partition(|a| is_ghost(a));
            if ghosts.is_empty() {
                continue;
            }
            assert!(acts(&y).len() <= MAX, "{}", o.path);
            let hs: Set<u64> = ghosts.iter().filter_map(|a| hof(a)).collect();
            assert_eq!(hs.len(), ghosts.len(), "{}: each ghost has its own hash", o.path);
            assert!(!others.iter().any(|a| names(a, &hs)), "{}: an actor names a ghost", o.path);
            let mut root: Nd = y.root.clone();
            root.remove("Actors");
            assert!(!names(&root, &hs), "{}: a group names a ghost", o.path);
            for g in ghosts {
                assert!(g.get("Links").is_none());
                let ghost_flag: &str = flag_of(g).unwrap().0;
                let foe_flag: &str = ghost_flag.strip_prefix(PREFIX).unwrap_or(ghost_flag);
                let flat = |a: &Nd| -> Option<[f32; 2]> { vec3(a, "Translate").map(|v| [v[0], v[2]]) };
                let foe: &Nd = others
                    .iter()
                    .find(|a| gyaml(a).starts_with("Enemy_") && flat(a) == flat(g) && flag_of(a).is_some_and(|f| f.0 == foe_flag))
                    .unwrap_or_else(|| panic!("{}: {ghost_flag} floats over no enemy", o.path));
                check_height(d, foe, g, &mut s);
                check_pair(&db, &l, foe, g, &mut s);
                s.ghosts += 1;
                *s.maps.entry(o.path.clone()).or_default() += 1;
            }
        }
        s
    }

    fn doors_and_gates(mode: Mode) {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let mut o: Opts = Opts::default();
        let outs: Vec<Out> = built(&mut rf, &format!("doors_{mode:?}"), &o, mode);
        let doors: Seen = check(&mut rf, d, &outs, mode);
        println!("HEIGHTS {mode:?}: {} of {} ghosts lowered to an item spot, {} more than 1.4 above the floor {:?}", doors.spots, doors.ghosts, doors.high.len(), doors.high);
        assert!(doors.spots > 0, "some ghosts float over the item spot of a raised enemy");
        println!("GHOSTS {mode:?} soul doors: {} ghosts, {} with an old condition, {:?}", doors.ghosts, doors.old, doors.maps);
        let rows: Vec<Row> = bound_mode(d, mode, &[], &[]);
        assert_eq!(doors.ghosts, haunted(d, &rows, &[], &Set::new()).iter().filter(|r| r.kind != FINGERS).count(), "one ghost per watched enemy, none for the hands of Dead Hand");
        for m in ["Banc/DodongoCavern/", "Banc/InsideJabuJabuBelly/"] {
            assert!(doors.maps.keys().any(|f| f.starts_with(m)), "{m}: {:?}", doors.maps);
        }
        assert!(outs.iter().any(|x| x.path == GHOST_PACK));
        o.gates = true;
        let outs: Vec<Out> = built(&mut rf, &format!("gates_{mode:?}"), &o, mode);
        let gated: Seen = check(&mut rf, d, &outs, mode);
        println!("GHOSTS {mode:?} with custom gates: {} ghosts, {} with an old condition, {:?}", gated.ghosts, gated.old, gated.maps);
        assert!(gated.ghosts > doors.ghosts);
        assert!(gated.maps.keys().any(|f| !doors.maps.contains_key(f)), "a custom gate map has ghosts");
    }

    #[test]
    fn feat_ghosts_emitted_with_inverted_presence_for_soul_doors_and_gates() {
        doors_and_gates(Mode::Enemies);
    }

    #[test]
    fn feat_ghosts_emitted_with_inverted_presence_for_soul_doors_and_gates_by_region() {
        doors_and_gates(Mode::Regional);
    }

    #[test]
    fn feat_ghosts_emitted_for_soul_bound_key_item_holders() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let mode: Mode = Mode::Enemies;
        let rows: Vec<Row> = bound_mode(d, mode, &[], &[]);
        let doors: Set<&str> = haunted(d, &rows, &[], &Set::new()).iter().map(|r| r.id.as_str()).collect();
        let holds = |r: &&Row| -> bool { d.placement(&r.id).is_some_and(|p| p.source == ed::Source::Vanilla && p.hash.is_some() && p.drop.is_some()) };
        let bound: &Row = rows.iter().filter(holds).find(|r| matches!(r.verdict, Vd::Bound(_)) && !doors.contains(r.id.as_str())).unwrap();
        let free: &Row = rows.iter().filter(|r| d.placement(&r.id).is_some_and(|p| p.source == ed::Source::Vanilla && p.hash.is_some())).find(|r| !matches!(r.verdict, Vd::Bound(_))).unwrap();
        println!("HOLDERS bound {} unbound {}", bound.id, free.id);
        let o: Opts = Opts::default();
        let count = |rf: &mut Romfs, name: &str, ids: &[&Row]| -> (usize, Vec<Out>) {
            let holders: Set<String> = ids.iter().map(|r| r.id.clone()).collect();
            let outs: Vec<Out> = built_with(rf, name, &o, mode, &holders);
            (check(rf, d, &outs, mode).ghosts, outs)
        };
        let plain: usize = count(&mut rf, "holders_none", &[]).0;
        assert_eq!(count(&mut rf, "holders_free", &[free]).0, plain, "{}: no ghost for an enemy without a soul", free.id);
        let (n, outs): (usize, Vec<Out>) = count(&mut rf, "holders_bound", &[bound, free]);
        assert_eq!(n, plain + 1, "{}: one ghost for the holder", bound.id);
        let h: u64 = d.placement(&bound.id).unwrap().hash.unwrap();
        let Vd::Bound(soul) = &bound.verdict else {
            panic!("{} is not bound", bound.id);
        };
        let near: usize = outs
            .iter()
            .filter(|x| x.path.ends_with(EXT))
            .map(|x| {
                let y: By = yaml(&mut rf, x);
                let Some(foe) = acts(&y).iter().find(|a| hof(a) == Some(h)) else {
                    return 0;
                };
                let at: [f32; 3] = vec3(foe, "Translate").unwrap();
                acts(&y).iter().filter(|a| is_ghost(a) && vec3(a, "Translate").is_some_and(|v| (v[0], v[2]) == (at[0], at[2])) && flag_of(a).is_some_and(|f| f.0.contains(soul.as_str()))).count()
            })
            .sum();
        assert_eq!(near, 1, "{}: the ghost floats over the holder and waits for its soul", bound.id);
        let all: Set<String> = [bound.id.clone(), free.id.clone()].into();
        assert!(built_with(&mut rf, "holders_off", &o, Mode::Off, &all).iter().all(|x| !writes(&x.path)), "nothing is written with the souls off");
    }

    #[test]
    fn feat_a_ghost_keeps_the_old_condition_of_its_enemy_on_planted_data() {
        let (one, two, old): (&str, &str, &str) = ("Ootrr_EnemySoul_A", "Ootrr_EnemySoul_B", "Old_Flag");
        let row = |n: &str, v: Option<Vec<Nd>>| -> Nd {
            let mut m: Vec<(String, Nd)> = vec![("Hash".to_string(), Nd::U32(hn(n)))];
            match v {
                Some(v) => m.extend([("ResetTypeValue".to_string(), Nd::I32(1)), ("SaveFileIndex".to_string(), Nd::I32(-1)), ("Values".to_string(), Nd::Arr(v))]),
                None => m.push(("DefaultValue".to_string(), Nd::Bool(false))),
            }
            Nd::Map(m)
        };
        let bools: Vec<Nd> = [one, two, old].iter().map(|n| row(n, None)).collect();
        let mut l: By = By { root: Nd::Map(vec![("Data".to_string(), Nd::Map(vec![("Bool".to_string(), Nd::Arr(bools)), ("BoolExp".to_string(), Nd::Arr(vec![row(bx::TEMPLATE, Some(vec![tok(OP_BOOL, Some(u64::from(hn(old))))]))]))]))]), version: 7, big: false };
        let both: String = format!("{one}{JOIN}{two}");
        let mut foes: Vec<(String, Nd)> = Vec::new();
        let mut exps: Tree<String, Vec<Nd>> = Tree::new();
        for soul in [one, both.as_str()] {
            for (had, neg) in [(false, false), (true, false), (true, true)] {
                let mut a: Nd = actor("Enemy_X", 7, [0.0; 3], [0.0; 3]);
                if had {
                    let mut p: Nd = presence(old);
                    p.set(KEYS[2], Nd::Bool(neg));
                    a.set(KEY, p);
                }
                crate::difficulty::enemy_presence::apply(&mut a, soul, &l, &mut exps).unwrap();
                foes.push((soul.to_string(), a));
            }
        }
        bx::add(&mut l, &exps.into_iter().collect::<Vec<(String, Vec<Nd>)>>(), "t").unwrap();
        let mut more: Tree<String, Vec<Nd>> = Tree::new();
        let ghosts: Vec<Nd> = foes
            .iter()
            .map(|(soul, a)| {
                let mut g: Nd = actor(GHOST_ACTOR, 8, [0.0; 3], [0.0; 3]);
                g.set(KEY, ghost_presence(a, soul, &l, &mut more).unwrap());
                g
            })
            .collect();
        assert_eq!(more.len(), 4);
        assert!(ghost_presence(&foes[0].1, two, &l, &mut more).is_err(), "another soul is refused");
        assert!(ghost_presence(&actor("Enemy_X", 7, [0.0; 3], [0.0; 3]), one, &l, &mut more).is_err(), "an enemy without a soul is refused");
        bx::add(&mut l, &more.into_iter().collect::<Vec<(String, Vec<Nd>)>>(), "t").unwrap();
        let db: Db = Db::from_list(&l).unwrap();
        let mut s: Seen = Seen::default();
        for ((_, a), g) in foes.iter().zip(&ghosts) {
            check_pair(&db, &l, a, g, &mut s);
        }
        assert_eq!((s.old, s.old_true, s.old_false), (4, 4, 4));
    }

    #[test]
    fn feat_zero_ghosts_when_enemy_souls_off() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut o: Opts = Opts::default();
        assert!(built(&mut rf, "off_plain", &o, Mode::Off).iter().all(|x| x.path != GHOST_PACK));
        o.gates = true;
        let outs: Vec<Out> = built(&mut rf, "off_gates", &o, Mode::Off);
        assert!(outs.iter().any(|x| x.path.ends_with(EXT)), "the gates write maps, so there is something to look at");
        assert!(outs.iter().all(|x| x.path != GHOST_PACK));
        for x in outs.iter().filter(|x| x.path.ends_with(EXT)) {
            assert!(!acts(&yaml(&mut rf, x)).iter().any(is_ghost), "{}", x.path);
        }
    }

    fn number(a: &Ai, i: usize, name: &str) -> f32 {
        let v: Vec<u8> = a.input(F32, a.find_in(i, F32, name).unwrap()).unwrap().val;
        f32::from_le_bytes(v.as_slice().try_into().unwrap())
    }

    fn check_graph(raw: &[u8]) {
        let a: Ai = Ai::parse(raw).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        assert_eq!(a.write().unwrap(), raw);
        assert_eq!(title(&a), Some(AI_TITLE));
        let kids = |i: usize| -> Vec<usize> { a.params[i].group(2).iter().map(|p| p.a as usize).collect() };
        let show: usize = root(&a).unwrap();
        assert_eq!(a.el_name(show), "SelectorMathLessOrEqualF32");
        assert_eq!((a.prop_bool(show, "NoChangeWhenChildIsBusy"), a.prop_bool(show, "SelectChildOnEnterOnly")), (Some(false), Some(false)), "it switches both ways, at any time");
        assert_eq!(number(&a, show, "F32Base"), 2.2);
        let [near, far]: [usize; 2] = kids(show).try_into().unwrap();
        for (branch, visible) in [(near, 1), (far, 0)] {
            assert_eq!(a.el_type(branch), PARALLEL);
            let [look, hold]: [usize; 2] = kids(branch).try_into().unwrap();
            assert_eq!(a.el_name(look), "OneShotGameModelControllerSetVisible");
            assert_eq!(a.input(BOOL, a.find_in(look, BOOL, "IsVisible").unwrap()).unwrap().val, [visible, 0, 0, 0]);
            assert_eq!(a.prop_bool(look, "ExecuteEveryFrame"), Some(true), "nothing else can leave it in the wrong state");
            assert_eq!(a.el_name(hold), "ExecuteGenericDummyAction", "it keeps the branch running");
        }
        let dist: usize = a.input(F32, a.find_in(show, F32, "F32").unwrap()).unwrap().src as usize;
        assert_eq!(a.prop_bool(dist, "CalcOnXZPlane"), Some(true));
        let ends: Vec<&str> = ["StartPosition", "TargetPosition"].iter().map(|n| a.el_name(a.input(VEC3, a.find_in(dist, VEC3, n).unwrap()).unwrap().src as usize)).collect();
        assert_eq!(ends, ["QueryActorGetPosition", "QueryShopGetPlayerPos"]);
    }

    #[test]
    fn feat_the_ghost_is_a_small_see_through_black_blob_with_no_glow() {
        let Some(mut rf) = game() else {
            return;
        };
        let outs: Vec<Out> = stage_look(&mut rf).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), [MODEL, TEX]);
        let mut bytes = |p: &str| -> Vec<u8> { rf.zs.decompress(&outs.iter().find(|o| o.path == p).unwrap().z).unwrap() };
        let (model, skin): (Vec<u8>, Vec<u8>) = (bytes(MODEL), bytes(TEX));
        let was: Vec<u8> = rf.read_zs(BASE_MODEL).unwrap();
        let keys: Tree<String, u64> = bfres::keys(&rf.read_zs(NAMES).unwrap()).unwrap();
        let ms: Vec<Mat> = bfres::mats(&model).unwrap();
        for k in GLOWS {
            let at: usize = bfres::scalar(&ms, BLOB_BODY, keys[k]).unwrap().at;
            assert!(bfres::read1(&was, at).unwrap() > 0.0 && bfres::read1(&model, at).unwrap() == 0.0, "{k}");
        }
        for k in LIGHTS {
            let at: usize = bfres::find(&ms, BLOB_BODY, keys[k]).unwrap().at;
            assert_eq!(bfres::read4(&model, at).unwrap(), [0.0, 0.0, 0.0, 1.0], "{k}");
        }
        assert!(model.windows(SKIN.len()).any(|w| w == SKIN.as_bytes()) && !model.windows(SKIN.len()).any(|w| w == BASE_SKIN.as_bytes()));
        let m: Model = read(&model).unwrap();
        let old: Model = read(&was).unwrap();
        for s in &m.shapes {
            let points = |b: &[u8], m: &Model| -> Vec<u8> {
                let v: &Vtx = &m.vtx[usize::from(s.vbi)];
                (0..v.count).flat_map(|i| b[m.gpu + v.offset + v.stride * i..][..6].to_vec()).collect()
            };
            let (now, had): (Vec<u8>, Vec<u8>) = (points(&model, &m), points(&was, &old));
            assert!(had.iter().any(|x| *x != 0), "{}", s.name);
            assert!(if s.name == BLOB_CORE { now.iter().all(|x| *x == 0) } else { now == had }, "{}: only the bright core is hidden", s.name);
        }
        let body: &Shape = m.shapes.iter().find(|s| s.name != BLOB_CORE).unwrap();
        let half: [f32; 3] = bfres::read3(&model, body.boxes + 12).unwrap();
        println!("BLOB half size {half:?}");
        assert!(half.iter().all(|h| (0.05..0.1).contains(h)), "about 0.18 wide: {half:?}");
        let ts: Vec<Tex> = textures(&skin).unwrap();
        assert_eq!(ts.iter().map(|t| t.name.as_str()).collect::<Vec<&str>>(), [SKIN]);
        let img: Img = decode(&skin, &ts[0]).unwrap();
        println!("SKIN {}x{} {:?}", ts[0].w, ts[0].h, img.at(0, 0));
        let [r, g, b, a]: [u8; 4] = img.at(0, 0);
        assert_eq!([r, g, b], [0, 0, 0], "black, with no face");
        assert!((60..90).contains(&a), "about a third opaque: {a}");
        let need: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        assert!(sources().iter().all(|f| need.contains(f)));
    }

    #[test]
    fn feat_ghost_pack_clones_cleanly_with_nohit_sensor() {
        let Some(mut rf) = game() else {
            return;
        };
        let outs: Vec<Out> = stage_pack(&mut rf, &none).unwrap();
        let out: &Out = outs.iter().find(|o| o.path == GHOST_PACK).unwrap();
        let es: Vec<Se> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
        let old: Vec<Se> = sarc::parse(&rf.read_zs(BASE_PACK).unwrap()).unwrap();
        let parse = |n: &str| -> Nd { By::parse(&sarc::get(&es, n).unwrap().data).unwrap().root };
        let added: [&str; 9] = [PARAM, PHYSICS, SET, SENSOR, AI_INFO, ROOT_AI, LOOK, CALC, SLINK];
        for n in added {
            assert!(sarc::get(&old, n).is_none(), "{n} is a new file");
            assert_eq!(es.iter().filter(|e| e.name == n).count(), 1, "{n}");
        }
        for e in es.iter().filter(|e| !added.contains(&e.name.as_str())) {
            assert_eq!(sarc::get(&old, &e.name).unwrap().data, e.data, "{}: a shared file keeps the game's bytes", e.name);
        }
        assert!(sarc::get(&es, BASE_PARAM).is_none());
        assert_eq!(es.len(), old.len() + added.len() - 1);
        let param: Nd = parse(PARAM);
        for (k, n) in [("ModelInfoRef", LOOK), ("ActorPositionCalculatorRef", CALC), ("SLinkRef", SLINK)] {
            assert_eq!(param.get("Components").unwrap().get(k), Some(&Nd::Str(format!("?{n}"))));
        }
        assert_eq!(param.get("Components").unwrap().get("ELinkRef"), Some(&Nd::Str(String::new())), "it plays no effect");
        assert!(outs.iter().all(|o| !o.path.starts_with("ELink2/") && !o.path.starts_with("Effect/")));
        assert_eq!(parse(LOOK).get(PROJECT).and_then(Nd::as_str), Some(GHOST_ACTOR));
        assert_eq!(parse(LOOK).get(FMDB).and_then(Nd::as_str), Some(BLOB));
        assert_eq!(MODEL, format!("Model/{GHOST_ACTOR}.{BLOB}.bfres.zs"));
        assert!(parse(LOOK).get(VARIATION).is_none() && parse(LOOK).get("$parent").is_none());
        let blob: Model = read(&rf.read_zs(BASE_MODEL).unwrap()).unwrap();
        assert!(blob.bone(BONE).is_some() && blob.bone(BASE_BONE).is_none());
        assert_eq!(parse(CALC).get("NaviPosBone").and_then(Nd::as_str), Some(BONE));
        assert_eq!(parse(SLINK).get("UserName").and_then(Nd::as_str), Some(GHOST_ACTOR));
        assert_eq!(param.get("Components").unwrap().get("PhysicsRef"), Some(&Nd::Str(format!("?{PHYSICS}"))));
        assert_eq!(param.get("Components").unwrap().get("AIInfoRef"), Some(&Nd::Str(format!("?{AI_INFO}"))));
        assert_eq!(parse(AI_INFO).get("RootAIRef").and_then(Nd::as_str), Some(ROOT_AIN));
        assert_eq!(graph_of(ROOT_AIN).as_deref(), Some(ROOT_AI));
        check_graph(&sarc::get(&es, ROOT_AI).unwrap().data);
        assert_eq!(parse(PHYSICS).get("ControllerSetPath"), Some(&work(SET)));
        assert_eq!(parse(SET).get("RigidBodySensorNamePathAry").and_then(Nd::as_arr).unwrap()[0].get("FilePath"), Some(&work(SENSOR)));
        assert_eq!(parse(SENSOR).get("EnableLayerHitMask").and_then(Nd::as_str), Some("NoHit"));
        for e in es.iter().filter(|e| e.name.starts_with("Actor/")) {
            assert!(parse(&e.name).get("Components").unwrap().get("AttentionSenderRef").is_none(), "{}", e.name);
        }
        for t in [ACTOR_INFO, GAME_ACTOR_INFO] {
            let y: By = yaml(&mut rf, outs.iter().find(|o| o.path == t).unwrap());
            let was: By = By::parse(&rf.read_zs(t).unwrap()).unwrap();
            assert_eq!(find(&y, BASE_ACTOR).unwrap(), find(&was, BASE_ACTOR).unwrap(), "{t}");
            let row: &Nd = find(&y, GHOST_ACTOR).unwrap();
            for k in ["ModelVariationFmabName", "ModelVariationFmabFrame", "ASInfoAutoPlayMaterials", VARIATION, "ELinkUserName"] {
                assert!(row.get(k).is_none(), "{t} {k}");
            }
            if t == ACTOR_INFO {
                for (k, v) in [(PROJECT, GHOST_ACTOR), (FMDB, BLOB), ("SLinkUserName", GHOST_ACTOR)] {
                    assert_eq!(row.get(k).and_then(Nd::as_str), Some(v), "{k}");
                }
                for k in BLOB_ROW_KEYS {
                    assert!(row.get(k).is_some() && row.get(k) == find(&y, BLOB_ACTOR).unwrap().get(k), "{k}");
                }
            }
        }
        let mut sizes: Rst = rst::load(&mut rf).unwrap();
        for o in &outs {
            crate::staging::grow_out(&mut rf, &mut sizes, o).unwrap();
        }
        for n in added.into_iter().chain([GHOST_PACK, MODEL, TEX]) {
            assert!(sizes.get(n).is_some(), "{n} has a size table entry");
        }
        for (n, base) in COPIES {
            assert!(sizes.get(base).is_none_or(|s| sizes.get(n) == Some(s)), "{n} is sized like {base}");
        }
        let have = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        assert!(stage_pack(&mut rf, &have).is_err(), "a second patch is refused");
    }
}
