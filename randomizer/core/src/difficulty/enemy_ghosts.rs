use std::collections::{BTreeMap as Tree, BTreeSet as Set};

use crate::bool_exp::{self as bx, row_hash, tok, OP_AND, OP_NOT};
use crate::byml::{Byml as By, Node as Nd};
use crate::chest_slot::LIST;
use crate::difficulty::ambush::{actor, euler, floats, fresh, list, vec3, ROW};
use crate::difficulty::elink::{self, Link, Param};
use crate::difficulty::encounters::FINGERS;
use crate::difficulty::enemy_bound::{Row, Verdict as Vd};
use crate::difficulty::enemy_presence::{in_soil, presence, soul_terms, table, wants, Want, JOIN, KEY, KEYS};
use crate::difficulty::enemy_seals::{self as seals, clone_byml_entry as clone_entry, neg_presence, traced, Check};
use crate::difficulty::extras::{gyaml, raw};
use crate::difficulty::gates::{self, Gate};
use crate::enemy_rando::data as ed;
use crate::enemy_rando::write::{Put, MAX_BANC_ACTORS as MAX};
use crate::error::{Error as E, Res};
use crate::flags::hash_name as hn;
use crate::fres::merge::{blank, check as sound};
use crate::pickup_pack::closure::actor_file;
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::{id, ACTOR_INFO, GAME_ACTOR_INFO, VARIATION};
use crate::placement::hash_of as hof;
use crate::pot_slice::twin::pack::info_path;
use crate::progressive::ANALYZED_TABLE;
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry as Se};
use crate::slice::enemy_rules::watched;
use crate::song_models::rename;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub(crate) const GHOST_ACTOR: &str = "Obj_OOTRR_SoulGhost";
const GHOST_CHECK_ACTOR: &str = "CheckAttentionActor_Ghost";
const GHOST_CHECK_PACK: &str = "Pack/Actor/CheckAttentionActor_Ghost.pack.zs";
const CHECK_PREFIX: &str = "Ootrr_GhostCheck_";
const CHECK_NEAR: f32 = 0.55;
const CHECK_DOWN: f32 = 0.5;
const CHECK_UP: f32 = 2.0;
const CHECK_SLACK: f32 = 0.1;
const DYNAMIC: &str = "_Dynamic.bcett.byml.zs";
const STATIC: &str = "_Static.bcett.byml.zs";
const FLOAT_Y: f32 = 0.90;
const ON_FLOOR: f64 = 0.5;
const WISP_INNER: f32 = 0.98;
const WISP_OUTER: f32 = 1.60;
const WISP_WARM: f32 = 5.0;
const KEEP_NEAR: f32 = 6.0;
const KEEP_LEAVE: f32 = 1.0;
const SIZE: f32 = 0.16;
const ALPHA: u32 = 23;
const SCALE: u32 = 13;
const WISP: &str = "Wait";
const WISP_CALL: &str = "WaitNear";
const EFFECTS: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
const BASE_MODEL: &str = "Model/Obj_Spirit_Poe.Obj_Spirit_Poe.bfres.zs";
const MODEL: &str = "Model/Obj_OOTRR_SoulGhost.Obj_Spirit_Poe.bfres.zs";
const BASE_ANIM: &str = "Model/Obj_Spirit_Poe.anim.bfres.zs";
const ANIM: &str = "Model/Obj_OOTRR_SoulGhost.anim.bfres.zs";
const PROJECT: &str = "ModelProjectName";
const USER: &str = "UserName";
const SEED: &str = "ootrr enemy soul ghosts";
const PREFIX: &str = "Ootrr_SoulGhost_";
const TGT: &str = "Tgt";
const NO_HIT: &str = "NoHit";
const PARENT_PARAM: &str = "Actor/Obj_Spirit_Poe_Imprisoned_DefaultActor.engine__actor__ActorParam.bgyml";
const BASE_LOOK: &str = "Component/ModelInfo/Obj_Spirit_Poe.engine__component__ModelInfo.bgyml";
const LOOK: &str = "Component/ModelInfo/Obj_OOTRR_SoulGhost.engine__component__ModelInfo.bgyml";
const SLINK: &str = "Component/SLink/Obj_OOTRR_SoulGhost.engine__component__SLinkParam.bgyml";
const BASE_PHYSICS: &str = "Component/Physics/Obj_Spirit_Poe_Imprisoned_DefaultActor.engine__component__PhysicsParam.bgyml";
const BASE_SET: &str = "Phive/ControllerSetParam/Obj_Spirit_Poe_Imprisoned_DefaultActor.phive__ControllerSetParam.bgyml";
const BASE_SENSOR: &str = "Phive/RigidBodySensorParam/Obj_Spirit_Poe_Imprisoned_DefaultActor.phive__RigidBodySensorParam.bgyml";
const PHYSICS: &str = "Component/Physics/Obj_OOTRR_SoulGhost.engine__component__PhysicsParam.bgyml";
const SET: &str = "Phive/ControllerSetParam/Obj_OOTRR_SoulGhost.phive__ControllerSetParam.bgyml";
const SENSOR: &str = "Phive/RigidBodySensorParam/Obj_OOTRR_SoulGhost.phive__RigidBodySensorParam.bgyml";

struct Shade {
    actor: &'static str,
    user: &'static str,
    base: &'static str,
    look: &'static str,
    sound: &'static str,
    opacity: f32,
    size: f32,
}

static JUNK: Shade = Shade {
    actor: GHOST_ACTOR,
    user: "Obj_OOTRR_SoulGhost_Spirit01",
    base: "Obj_Spirit_Poe_Imprisoned_01",
    look: "Obj_Spirit_Poe",
    sound: "Obj_Spirit_Poe_Imprisoned_DefaultActor",
    opacity: 0.22,
    size: 1.0,
};
static GOLD: Shade = Shade {
    actor: "Obj_OOTRR_SoulGhost_Key",
    user: "Obj_OOTRR_SoulGhost_Spirit02",
    base: "Obj_Spirit_Poe_Imprisoned_02",
    look: "Obj_Spirit_Poe_Imprisoned_02",
    sound: "Obj_Spirit_Poe_Imprisoned_02",
    opacity: 0.35,
    size: 0.38,
};
static SHADES: [&Shade; 2] = [&JUNK, &GOLD];

fn bundle_file(name: &str) -> String {
    format!("Effect/{name}.Nin_Ounce_NVN2.vsetb.byml.zs")
}

fn elink_file(name: &str) -> String {
    format!("Component/ELink/{name}.engine__component__ELinkParam.bgyml")
}

fn slink_file(name: &str) -> String {
    format!("Component/SLink/{name}.engine__component__SLinkParam.bgyml")
}

#[cfg(test)]
pub(crate) fn is_ghost(actor: &str) -> bool {
    SHADES.iter().any(|s| s.actor == actor)
}

fn copies() -> Vec<(String, String)> {
    let same: [(&str, &str); 2] = [(MODEL, BASE_MODEL), (ANIM, BASE_ANIM)];
    same.iter().map(|(a, b)| (a.to_string(), b.to_string())).chain(SHADES.iter().map(|s| (bundle_file(s.user), bundle_file(s.base)))).collect()
}

pub(crate) fn pack_peer(path: &str) -> Option<String> {
    if path == GHOST_CHECK_PACK {
        return Some(seals::CHECK_PACK.to_string());
    }
    SHADES.iter().find(|s| pack_of(s.actor) == path).map(|s| pack_of(s.base))
}

pub(crate) fn size_peer(path: &str) -> Option<String> {
    copies().into_iter().find(|c| c.0 == path).map(|c| c.1)
}

pub(crate) fn sources() -> Vec<String> {
    let own: [&str; 6] = [elink::FILE, EFFECTS, seals::CHECK_PACK, seals::TEMPLATE_LOGIC, seals::EVENT_TABLE, ANALYZED_TABLE];
    let packs: Vec<String> = SHADES.iter().map(|s| pack_of(s.base)).collect();
    own.into_iter().map(str::to_string).chain(packs).chain(copies().into_iter().map(|c| c.1)).chain([seals::template_flow_file()]).collect()
}

#[cfg(test)]
pub(crate) fn writes(path: &str) -> bool {
    [elink::FILE, EFFECTS].contains(&path) || pack_peer(path).is_some() || size_peer(path).is_some() || path.contains(CHECK_PREFIX)
}

fn bundle(raw: &[u8], s: &Shade) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    if rename(&mut b, s.base, s.user)? != 2 {
        return Err(E::Msg(format!("enemy ghosts: the wisp {} is named in other places, the game files differ", s.base)));
    }
    Ok(b)
}

fn faceless(raw: &[u8]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    blank(&mut b)?;
    sound(&b)?;
    Ok(b)
}

fn wisp(raw: &[u8]) -> Res<Vec<u8>> {
    let mut l: Link = Link::parse(raw)?;
    for s in SHADES {
        let bad = || -> E { E::Msg(format!("enemy ghosts: the wisp {} has another effect user, the game files differ", s.base)) };
        let base: usize = l.user(s.base).ok_or_else(bad)?;
        let call: usize = l.find_key(base, WISP).ok_or_else(bad)?;
        let fade: u32 = l.add_player_distance_curve(&[(WISP_INNER, s.opacity), (WISP_OUTER, 0.0)])?;
        let mut param: Param = l.param_at(l.users[base].calls[call].param_pos()).ok_or_else(bad)?.with(ALPHA, fade)?;
        if s.size != 1.0 {
            param = param.with(SCALE, l.nearest_f32(s.size, s.size * 0.95, s.size * 1.05).ok_or_else(bad)?)?;
        }
        l.add_near_user(s.user, base, call, WISP_CALL, param, WISP_WARM)?;
    }
    l.write()
}

fn register(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    for s in SHADES {
        let name = || -> Nd { Nd::Str(s.user.to_string()) };
        let dict: &mut Nd = y.root.get_mut("BinaryDict").ok_or(E::Format("enemy ghosts: the effect list lacks BinaryDict"))?;
        if dict.get(s.base).and_then(Nd::as_str) != Some(s.base) || dict.get(s.user).is_some() {
            return Err(E::Format("enemy ghosts: the effect list differs from the game's"));
        }
        dict.set(s.user, name());
        let sets: &mut Vec<Nd> = y.root.get_mut("EsetbList").and_then(Nd::as_arr_mut).ok_or(E::Format("enemy ghosts: the effect list lacks EsetbList"))?;
        let low: String = s.user.to_lowercase();
        let at: usize = sets.iter().position(|s| s.as_str().is_some_and(|s| s.to_lowercase() > low)).unwrap_or(sets.len());
        sets.insert(at, name());
    }
    y.write()
}

fn stage_look(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = vec![edit_zs(rf, have, elink::FILE, wisp)?, edit_zs(rf, have, EFFECTS, register)?];
    for (path, base) in copies() {
        if have(&path).is_some() || rf.has(&path)? {
            return Err(E::Msg(format!("enemy ghosts: {path} is already there (a second patch)")));
        }
        let z: Vec<u8> = rf.read(&base)?;
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let new: Vec<u8> = match SHADES.iter().find(|s| bundle_file(s.user) == path) {
            Some(s) => bundle(&raw, s)?,
            None if path == MODEL => faceless(&raw)?,
            None => raw,
        };
        outs.push(Out { path, old: 0, new: new.len(), z: zs::compress_raw(&new, zs::dict_of(&z))? });
    }
    Ok(outs)
}

fn row_edit(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    for s in SHADES {
        let r: &mut Nd = y.root.as_arr_mut().and_then(|v| v.iter_mut().find(|r| id(r) == Some(s.actor))).ok_or(E::Format("enemy ghosts: the ghost has no actor row"))?;
        for k in ["ModelVariationFmabName", "ModelVariationFmabFrame", "ASInfoAutoPlayMaterials", VARIATION] {
            r.remove(k);
        }
        for (k, v) in [(PROJECT, GHOST_ACTOR), ("ELinkUserName", s.user), ("SLinkUserName", GHOST_ACTOR)] {
            if r.get(k).is_some() {
                r.set(k, Nd::Str(v.to_string()));
            }
        }
        if r.get("DisplayRadius").is_some() {
            for (k, v) in [("DisplayRadius", KEEP_NEAR), ("CalcRadius", KEEP_NEAR), ("CreateRadiusOffset", 0.0), ("DeleteRadiusOffset", KEEP_LEAVE)] {
                r.set(k, Nd::F32(v / SIZE));
            }
            for k in ["DisplayRadiusDistanceType", "CalcRadiusDistanceType"] {
                r.set(k, Nd::Str("EuclideanXZ".to_string()));
            }
        }
    }
    y.write()
}

fn work(path: &str) -> Nd {
    Nd::Str(format!("Work/{}.gyml", path.trim_end_matches(".bgyml")))
}

pub(crate) fn floor_y(d: &ed::Data, id: &str, y: f32) -> f32 {
    let Some(p) = d.placement(id) else {
        return y;
    };
    let drop: Option<f64> = p.spot.as_ref().and_then(|s| s.floor_drop);
    match (p.item_spot.filter(|_| drop.is_none_or(|f| f > ON_FLOOR)), drop) {
        (Some(s), _) => s[1] as f32,
        (None, Some(f)) if f > 0.0 => (p.pos[1] - f) as f32,
        _ => y,
    }
}

fn shade_pack(rf: &mut Romfs, have: Have, shade: &Shade) -> Res<(Out, usize)> {
    let path: String = pack_of(shade.actor);
    if have(&path).is_some() || rf.has(&path)? {
        return Err(E::Msg(format!("enemy ghosts: {} is already there (a second patch)", shade.actor)));
    }
    let (base_param, base_look, base_elink, base_slink): (String, String, String, String) = (actor_file(shade.base), info_path(shade.look), elink_file(shade.base), slink_file(shade.sound));
    let elink: String = elink_file(shade.actor);
    let (old, dict): (Vec<u8>, Option<u32>) = gates::read_zs(rf, have, &pack_of(shade.base))?;
    let mut es: Vec<Se> = sarc::parse(&old)?;
    let parent: By = By::parse(&sarc::get(&es, PARENT_PARAM).ok_or(E::Format("enemy ghosts: the base pack lacks the parent actor file"))?.data)?;
    let shared: &Nd = parent.root.get("Components").ok_or(E::Format("enemy ghosts: the parent actor file lacks Components"))?;
    let param: Vec<u8> = clone_entry(&es, &base_param, |r| {
        if r.get("$parent") != Some(&work(PARENT_PARAM)) {
            return Err(E::Format("enemy ghosts: the base actor has another parent, the game files differ"));
        }
        let c: &mut Nd = r.get_mut("Components").ok_or(E::Format("enemy ghosts: the actor file lacks Components"))?;
        if c.get("AttentionSenderRef").or(shared.get("AttentionSenderRef")).is_some() {
            return Err(E::Format("enemy ghosts: the base actor can be targeted, the game files differ"));
        }
        for (k, old, new) in [("ModelInfoRef", base_look.as_str(), LOOK), ("ELinkRef", &base_elink, &elink), ("SLinkRef", &base_slink, SLINK), ("PhysicsRef", BASE_PHYSICS, PHYSICS)] {
            let was: Option<&str> = c.get(k).or(shared.get(k)).and_then(Nd::as_str).and_then(|s| s.strip_prefix('?'));
            if was != Some(old) {
                return Err(E::Msg(format!("enemy ghosts: the base actor has another {k}, the game files differ")));
            }
            c.set(k, Nd::Str(format!("?{new}")));
        }
        Ok(())
    })?;
    let look: Vec<u8> = clone_entry(&es, BASE_LOOK, |r| {
        r.remove(VARIATION);
        if r.get(PROJECT).is_none() || r.get("$parent").is_some() {
            return Err(E::Format("enemy ghosts: the base model info differs from the game's"));
        }
        r.set(PROJECT, Nd::Str(GHOST_ACTOR.to_string()));
        Ok(())
    })?;
    let named = |base: &str, user: &str| -> Res<Vec<u8>> {
        clone_entry(&es, base, |r| {
            r.set(USER, Nd::Str(user.to_string()));
            Ok(())
        })
    };
    let effects: Vec<u8> = named(&base_elink, shade.user)?;
    let sounds: Vec<u8> = named(&base_slink, GHOST_ACTOR)?;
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
    es.retain(|e| e.name != base_param);
    for (name, data) in [(actor_file(shade.actor).as_str(), param), (PHYSICS, physics), (SET, set), (SENSOR, sensor), (LOOK, look), (&elink, effects), (SLINK, sounds)] {
        es.push(Se { name: name.to_string(), data });
    }
    let new: Vec<u8> = sarc::write(&es)?;
    Ok((Out { path, old: 0, new: new.len(), z: zs::compress_raw(&new, dict)? }, old.len()))
}

fn stage_pack(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    let mut rows: Vec<(&str, &str, usize, usize)> = Vec::new();
    for s in SHADES {
        let (o, old): (Out, usize) = shade_pack(rf, have, s)?;
        rows.push((s.base, s.actor, old, o.new));
        outs.push(o);
    }
    for mut o in gates::clone_many_actor_rsdb(rf, have, &rows)? {
        if [ACTOR_INFO, GAME_ACTOR_INFO].contains(&o.path.as_str()) {
            let raw: Vec<u8> = row_edit(&rf.zs.decompress(&o.z)?)?;
            o = Out { new: raw.len(), z: zs::compress_raw(&raw, zs::dict_of(&o.z))?, ..o };
        }
        outs.push(o);
    }
    outs.extend(stage_look(rf, have)?);
    Ok(outs)
}

fn haunted<'a>(d: &ed::Data, rows: &'a [Row], active: &[Gate], holders: &Tree<String, bool>) -> Vec<&'a Row> {
    let mut ids: Set<String> = holders.keys().cloned().collect();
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

fn prompt_client(root: &mut Nd) -> Res<()> {
    let checks: &mut Vec<Nd> = root.get_mut("CheckList").and_then(Nd::as_arr_mut).ok_or(E::Format("enemy ghosts: the prompt file lacks CheckList"))?;
    let kind = |c: &Nd, k: &str| -> bool { c.get("CheckType") == Some(&Nd::U32(hn(k))) };
    checks.retain(|c| !kind(c, "Angle"));
    let [only] = checks.as_mut_slice() else {
        return Err(E::Format("enemy ghosts: the prompt has other checks than an angle and an area, the game files differ"));
    };
    if !kind(only, "AreaFan") {
        return Err(E::Format("enemy ghosts: the prompt area is no fan, the game files differ"));
    }
    let fan: &mut Nd = only.get_mut("CheckTypeAreaFan").ok_or(E::Format("enemy ghosts: the prompt area lacks its fan"))?;
    for (k, v) in [("AttentionFanAngle", 360.0), ("AttentionFanRadius", CHECK_NEAR), ("AttentionFanBottom", CHECK_DOWN), ("AttentionFanTop", CHECK_UP)] {
        fan.set(k, Nd::F32(v));
    }
    fan.set("IsAreaExpandFromPlayer", Nd::Bool(false));
    if let Some(slack) = fan.get_mut("AutoMarginPickup") {
        for k in ["X", "Y", "Z"] {
            if slack.get(k).is_some() {
                slack.set(k, Nd::F32(CHECK_SLACK));
            }
        }
    }
    Ok(())
}

struct Map {
    old: Vec<u8>,
    dict: Option<u32>,
    y: By,
    used: Set<u64>,
}

struct Prompt {
    seed: String,
    pos: [f32; 3],
    presence: Nd,
    souls: Vec<String>,
}

fn open(rf: &mut Romfs, have: Have, file: &str) -> Res<Map> {
    let (old, dict): (Vec<u8>, Option<u32>) = raw(rf, have, file)?;
    let y: By = By::parse(&old)?;
    let used: Set<u64> = y.root.get("Actors").and_then(Nd::as_arr).map(|v| v.iter().filter_map(hof).collect()).unwrap_or_default();
    Ok(Map { old, dict, y, used })
}

fn grouped(m: &Map) -> bool {
    m.y.root.get("Actors").is_some() && m.y.root.get("AiGroups").is_some()
}

fn prompt_file(file: &str) -> String {
    file.strip_suffix(DYNAMIC).map_or_else(|| file.to_string(), |s| format!("{s}{STATIC}"))
}

fn place_prompts(rf: &mut Romfs, have: Have, maps: &mut Tree<String, Map>, prompts: Tree<String, Vec<Prompt>>) -> Res<Tree<String, String>> {
    let mut texts: Tree<String, String> = Tree::new();
    for (file, ps) in prompts {
        if !maps.contains_key(&file) {
            if have(&file).is_none() && !rf.has(&file)? {
                continue;
            }
            let m: Map = open(rf, have, &file)?;
            if grouped(&m) {
                maps.insert(file.clone(), m);
            }
        }
        let Some(m) = maps.get_mut(&file).filter(|m| grouped(m)) else {
            continue;
        };
        for p in ps {
            if list(&mut m.y, "Actors")?.len() + 2 > MAX {
                break;
            }
            let event: String = format!("{CHECK_PREFIX}{}", seals::seal_key(&p.souls));
            texts.entry(event.clone()).or_insert_with(|| seals::ghost_text(&p.souls));
            let c: Check = Check { kind: GHOST_CHECK_ACTOR, seed: p.seed, pos: p.pos, yaw: 0.0, presence: p.presence, event };
            seals::place_check(&mut m.y, &m.old, &mut m.used, c)?;
        }
    }
    Ok(texts)
}

pub(crate) fn stage(rf: &mut Romfs, have: Have, d: &ed::Data, rows: &[Row], puts: &[Put], active_gates: &[Gate], holders: &Tree<String, bool>) -> Res<(Vec<Out>, usize)> {
    let bound: Vec<&Row> = haunted(d, rows, active_gates, holders);
    if bound.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let want: Want = wants(rf, d, &bound, puts)?.0;
    let game: By = By::parse(&raw(rf, have, LIST)?.0)?;
    let mut exps: Tree<String, Vec<Nd>> = Tree::new();
    let souls: Tree<&str, Vec<String>> = bound.iter().map(|r| (r.id.as_str(), r.souls(d))).collect();
    let mut maps: Tree<String, Map> = Tree::new();
    let mut prompts: Tree<String, Vec<Prompt>> = Tree::new();
    let mut placed: usize = 0;
    for (file, hs) in &want {
        let mut m: Map = open(rf, have, file)?;
        let Some(acts) = m.y.root.get("Actors").and_then(Nd::as_arr) else {
            continue;
        };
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
            let seed: String = format!("{SEED} {file} {h:016x}");
            let mut gh: u64 = fresh(&[&m.old], &seed);
            while !m.used.insert(gh) {
                gh = gh.wrapping_add(1);
            }
            let floor: f32 = floor_y(d, id, at[1]);
            let shade: &Shade = if holders.get(id) == Some(&true) { &GOLD } else { &JUNK };
            let mut g: Nd = actor(shade.actor, gh, [at[0], floor + FLOAT_Y, at[2]], euler(0.0, 0.0));
            g.set("Scale", floats([SIZE; 3]));
            g.set(KEY, p.clone());
            add.push(g);
            let souls: Vec<String> = souls.get(id.as_str()).cloned().unwrap_or_default();
            prompts.entry(prompt_file(file)).or_default().push(Prompt { seed, pos: [at[0], floor, at[2]], presence: p, souls });
        }
        if add.is_empty() {
            continue;
        }
        placed += add.len();
        list(&mut m.y, "Actors")?.extend(add);
        maps.insert(file.clone(), m);
    }
    if placed == 0 {
        return Ok((Vec::new(), 0));
    }
    let texts: Tree<String, String> = place_prompts(rf, have, &mut maps, prompts)?;
    let mut outs: Vec<Out> = Vec::new();
    for (path, m) in maps {
        let new: Vec<u8> = m.y.write()?;
        outs.push(Out { path, old: m.old.len(), new: new.len(), z: zs::compress_raw(&new, Some(m.dict.unwrap_or(BANC_DICT)))? });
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
    if texts.is_empty() {
        return Ok((outs, placed));
    }
    let more: Vec<Out> = {
        let seen = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()).or_else(|| have(p)) };
        let mut more: Vec<Out> = seals::stage_check_pack(rf, &seen, GHOST_CHECK_ACTOR, prompt_client)?;
        if have(seals::SEAL_LOGIC).is_none() {
            more.push(seals::build_logic(rf, have)?);
        }
        more.extend(seals::stage_events(rf, &seen, texts, &Tree::new())?);
        more
    };
    crate::difficulty::merge(&mut outs, more);
    Ok((outs, placed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bool_exp::OP_BOOL;
    use crate::difficulty::enemy_bound::bound_mode;
    use crate::difficulty::extras::EXT;
    use crate::difficulty::fx::RUNTIME_NAME;
    use crate::difficulty::{worked_holders, Opts};
    use crate::enemy_souls::souls::FLAG_PREFIX as FP;
    use crate::enemy_souls::Mode;
    use crate::flow_sim::db::Db;
    use crate::flow_sim::expr::truth;
    use crate::flow_sim::state::{State, V};
    use crate::fres::model::{read, Mesh, Model};
    use crate::modpack::Pack;
    use crate::msbt;
    use crate::pickup_pack::rows::find;
    use crate::rsizetable::{self as rst, Rst};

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
        built_with(rf, name, o, mode, &Tree::new())
    }

    fn built_with(rf: &mut Romfs, name: &str, o: &Opts, mode: Mode, holders: &Tree<String, bool>) -> Vec<Out> {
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
        super::is_ghost(gyaml(a))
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
        let stands = |p: &&ed::Placement| -> bool { p.hash.is_none() && p.pos.iter().zip(at).all(|(a, b)| (a - f64::from(b)).abs() < 1e-3) };
        let p: Option<&ed::Placement> = hof(foe).and_then(|h| d.by_hash(h)).or_else(|| d.placements.iter().find(stands));
        let id: &str = p.map_or("an unknown enemy", |p| p.id.as_str());
        let drop: Option<f64> = p.and_then(|p| p.spot.as_ref()).and_then(|s| s.floor_drop);
        let base: f64 = match (p.and_then(|p| p.item_spot), drop) {
            (Some(spot), f) if f.is_none_or(|f| f > 0.5) => {
                s.spots += 1;
                spot[1]
            }
            (_, Some(f)) if f > 0.0 => f64::from(at[1]) - f,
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
                assert_eq!(vec3(g, "Scale"), Some([0.16; 3]));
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

    fn check_prompts(rf: &mut Romfs, outs: &[Out], mode: Mode) {
        let mut ghosts: Vec<(String, Nd)> = Vec::new();
        let mut maps: Tree<String, By> = Tree::new();
        for o in outs.iter().filter(|o| o.path.ends_with(EXT)) {
            let y: By = yaml(rf, o);
            ghosts.extend(acts(&y).iter().filter(|a| is_ghost(a)).map(|a| (o.path.clone(), a.clone())));
            maps.insert(o.path.clone(), y);
        }
        assert!(!ghosts.is_empty());
        let is_check = |a: &Nd| -> bool { gyaml(a) == "CheckAttentionActor_Ghost" };
        let total: usize = maps.values().map(|y| acts(y).iter().filter(|a| is_check(a)).count()).sum();
        assert_eq!(total, ghosts.len(), "one prompt per ghost");
        assert!(maps.iter().all(|(f, y)| f.ends_with("_Static.bcett.byml.zs") || !acts(y).iter().any(is_check)), "prompts stand in the static files only");
        let mut texts: Tree<String, String> = Tree::new();
        for (file, g) in &ghosts {
            let home: String = file.replace("_Dynamic.", "_Static.");
            let y: &By = maps.get(&home).unwrap_or_else(|| panic!("{home} is not written"));
            let up: [f32; 3] = vec3(g, "Translate").unwrap();
            let stands = |a: &Nd| -> bool { vec3(a, "Translate").is_some_and(|v| v[0] == up[0] && v[2] == up[2] && (up[1] - v[1] - 0.9).abs() < 1e-3) };
            let chk: &Nd = acts(y).iter().find(|a| is_check(a) && stands(a) && a.get(KEY) == g.get(KEY)).unwrap_or_else(|| panic!("{home}: no prompt under the ghost at {up:?}"));
            let named = |grp: &Nd, id: &str| -> Option<u64> {
                let refs: &[Nd] = grp.get("References")?.as_arr()?;
                match refs.iter().find(|r| r.get("Id").and_then(Nd::as_str) == Some(id))?.get("Reference") {
                    Some(Nd::U64(h)) => Some(*h),
                    _ => None,
                }
            };
            let groups: Vec<&Nd> = y.root.get("AiGroups").and_then(Nd::as_arr).unwrap().iter().filter(|x| named(x, seals::CHECK_ID).is_some_and(|h| Some(h) == hof(chk))).collect();
            assert_eq!(groups.len(), 1, "{home}: one logic group per prompt");
            assert_eq!(groups[0].get("Logic").and_then(Nd::as_str), Some(seals::SEAL_MODULE));
            let req: &Nd = acts(y).iter().find(|a| hof(a) == named(groups[0], seals::REQ_ID)).unwrap();
            assert_eq!(gyaml(req), "EventRequestActor");
            assert_eq!(req.get("Translate"), chk.get("Translate"));
            let flag: &str = flag_of(g).unwrap().0;
            let souls: Vec<String> = flag.strip_prefix(PREFIX).unwrap_or(flag).split(JOIN).map_while(|p| p.strip_prefix(FP)).map(str::to_string).collect();
            assert!(!souls.is_empty() && souls.iter().all(|s| s.starts_with("Region_") == mode.regional()), "{flag}");
            let event: String = format!("Ootrr_GhostCheck_{}", seals::seal_key(&souls));
            assert_eq!(req.get("Dynamic").and_then(|v| v.get("RequestEventName")).and_then(Nd::as_str), Some(event.as_str()));
            texts.insert(event, seals::ghost_text(&souls));
        }
        let out = |p: &str| -> &Out { outs.iter().find(|o| o.path == p).unwrap_or_else(|| panic!("{p} is not written")) };
        assert!(outs.iter().any(|o| o.path == seals::SEAL_LOGIC));
        let flows: usize = outs.iter().filter(|o| o.path.starts_with("Event/EventFlow/Ootrr_GhostCheck_")).count();
        assert_eq!(flows, texts.len());
        for event in texts.keys() {
            let flow: Vec<u8> = rf.zs.decompress(&out(&format!("Event/EventFlow/{event}.bfevfl.zs")).z).unwrap();
            let line: String = format!("EventFlowMsg/AllSage:{event}");
            assert!(flow.windows(line.len()).any(|w| w == line.as_bytes()), "{event} says its own line");
        }
        for t in [seals::EVENT_TABLE, ANALYZED_TABLE] {
            let y: By = yaml(rf, out(t));
            let ids: Set<&str> = y.root.as_arr().unwrap().iter().filter_map(id).collect();
            assert!(texts.keys().all(|e| ids.contains(e.as_str())), "{t}");
        }
        for l in crate::hints::languages(rf).unwrap() {
            let es: Vec<Se> = sarc::parse(&rf.zs.decompress(&out(&l).z).unwrap()).unwrap();
            let m: msbt::Msbt = msbt::parse(&sarc::get(&es, seals::MSG_FILE).unwrap().data).unwrap();
            for (event, text) in &texts {
                assert_eq!(&msbt::to_markup(&m.text(event).unwrap()), text, "{l}");
            }
        }
        println!("PROMPTS {mode:?}: {} prompts, {} texts", ghosts.len(), texts.len());
    }

    #[test]
    fn feat_every_map_with_a_swappable_enemy_can_hold_a_prompt() {
        let Some(mut rf) = game() else {
            return;
        };
        let placed: &[ed::Placement] = &ed::data().unwrap().placements;
        let maps: Set<&str> = placed.iter().map(|p| p.map.as_str()).collect();
        let foes: Set<u64> = placed.iter().filter(|p| p.source == ed::Source::Vanilla).filter_map(|p| p.hash).collect();
        let all: Vec<String> = crate::difficulty::extras::files(&rf).unwrap();
        let mut bad: Vec<String> = Vec::new();
        let mut seen: usize = 0;
        for file in all.iter().filter(|f| f.ends_with(EXT) && maps.iter().any(|m| f.starts_with(&format!("Banc/{m}/")))) {
            if open(&mut rf, &none, file).unwrap().used.is_disjoint(&foes) {
                continue;
            }
            seen += 1;
            let home: String = prompt_file(file);
            if !rf.has(&home).unwrap() || !grouped(&open(&mut rf, &none, &home).unwrap()) {
                bad.push(file.clone());
            }
        }
        assert!(seen > 20 && bad.is_empty(), "{seen} {bad:?}");
    }

    #[test]
    fn feat_the_prompt_stage_names_no_file_twice_after_the_door_seals() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let mode: Mode = Mode::Enemies;
        let rows: Vec<Row> = bound_mode(d, mode, &[], &[]);
        let mut late: Vec<Out> = crate::difficulty::enemy_presence::stage(&mut rf, &none, d, &rows, &[]).unwrap().0;
        let sealed: Vec<Out> = {
            let have = |p: &str| -> Option<Vec<u8>> { late.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
            seals::stage_mode(&mut rf, &have, d, &rows, &[], mode).unwrap().0
        };
        crate::difficulty::merge(&mut late, sealed);
        let have = |p: &str| -> Option<Vec<u8>> { late.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        let outs: Vec<Out> = stage(&mut rf, &have, d, &rows, &[], &[], &Tree::new()).unwrap().0;
        crate::staging::once("ghosts", outs.iter().map(|o| o.path.as_str())).unwrap();
        assert!(outs.iter().all(|o| o.path != seals::SEAL_LOGIC), "the door seals wrote the logic already");
        for t in [ACTOR_INFO, GAME_ACTOR_INFO] {
            let y: By = yaml(&mut rf, outs.iter().find(|o| o.path == t).unwrap());
            for name in [GHOST_ACTOR, GOLD.actor, "CheckAttentionActor_Ghost", "CheckAttentionActor_Soul"] {
                assert!(find(&y, name).is_some(), "{t} {name}");
            }
        }
        let pack: &Out = outs.iter().find(|o| o.path == GHOST_CHECK_PACK).unwrap();
        let es: Vec<Se> = sarc::parse(&rf.zs.decompress(&pack.z).unwrap()).unwrap();
        let files: [String; 3] = seals::check_files("CheckAttentionActor_Ghost");
        let client: By = By::parse(&sarc::get(&es, &files[2]).unwrap().data).unwrap();
        let checks: &[Nd] = client.root.get("CheckList").and_then(Nd::as_arr).unwrap();
        assert_eq!(checks.len(), 1, "the angle check is gone");
        assert_eq!(checks[0].get("CheckType"), Some(&Nd::U32(2867159376)));
        let fan: &Nd = checks[0].get("CheckTypeAreaFan").unwrap();
        for (k, v) in [("AttentionFanAngle", 360.0), ("AttentionFanRadius", 0.55), ("AttentionFanBottom", 0.5), ("AttentionFanTop", 2.0)] {
            assert_eq!(fan.get(k), Some(&Nd::F32(v)), "{k}");
        }
        assert_eq!(fan.get("IsAreaExpandFromPlayer"), Some(&Nd::Bool(false)));
        let Some(Nd::Map(slack)) = fan.get("AutoMarginPickup") else {
            panic!("the fan has no pickup margin");
        };
        assert!(!slack.is_empty() && slack.iter().all(|(_, v)| *v == Nd::F32(0.1)), "{slack:?}");
        let mut sizes: Rst = rst::load(&mut rf).unwrap();
        for o in &outs {
            crate::staging::grow_out(&mut rf, &mut sizes, o).unwrap();
        }
        for n in files.iter().map(String::as_str).chain([GHOST_CHECK_PACK]) {
            assert!(sizes.get(n).is_some(), "{n} has a size table entry");
        }
        let base: [String; 3] = seals::check_files("CheckAttentionActor");
        for (n, b) in files.iter().zip(&base) {
            assert!(sizes.get(b).is_none_or(|s| sizes.get(n).is_some_and(|x| x + 0x100 >= s)), "{n} is sized like {b}");
        }
    }

    #[test]
    fn feat_the_floor_under_a_spot_does_not_move_with_a_swapped_enemy() {
        let d: &ed::Data = ed::data().unwrap();
        let mut raised: usize = 0;
        for p in &d.placements {
            let Some(f) = p.spot.as_ref().and_then(|s| s.floor_drop).filter(|f| *f > 0.0) else {
                continue;
            };
            let floor: f32 = floor_y(d, &p.id, p.pos[1] as f32);
            assert_eq!(floor_y(d, &p.id, p.pos[1] as f32 + 3.0), floor, "{}", p.id);
            if p.item_spot.is_none() {
                assert!((f64::from(floor) - p.pos[1] + f).abs() < 1e-3, "{}", p.id);
                raised += usize::from(f > 0.5);
            }
        }
        assert!(raised > 100, "{raised}");
        assert_eq!(floor_y(d, "no such enemy", 7.0), 7.0);
    }

    fn doors_and_gates(mode: Mode) {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let mut o: Opts = Opts::default();
        let outs: Vec<Out> = built(&mut rf, &format!("doors_{mode:?}"), &o, mode);
        let doors: Seen = check(&mut rf, d, &outs, mode);
        check_prompts(&mut rf, &outs, mode);
        println!("HEIGHTS {mode:?}: {} of {} ghosts lowered to an item spot, {} more than 1.4 above the floor {:?}", doors.spots, doors.ghosts, doors.high.len(), doors.high);
        assert!(doors.spots > 0, "some ghosts float over the item spot of a raised enemy");
        assert!(doors.high.is_empty(), "no ghost is out of reach over the floor: {:?}", doors.high);
        println!("GHOSTS {mode:?} soul doors: {} ghosts, {} with an old condition, {:?}", doors.ghosts, doors.old, doors.maps);
        let rows: Vec<Row> = bound_mode(d, mode, &[], &[]);
        assert_eq!(doors.ghosts, haunted(d, &rows, &[], &Tree::new()).iter().filter(|r| r.kind != FINGERS).count(), "one ghost per watched enemy, none for the hands of Dead Hand");
        for m in ["Banc/DodongoCavern/", "Banc/InsideJabuJabuBelly/"] {
            assert!(doors.maps.keys().any(|f| f.starts_with(m)), "{m}: {:?}", doors.maps);
        }
        assert!(SHADES.iter().all(|s| outs.iter().any(|x| x.path == pack_of(s.actor))));
        o.gates = true;
        let outs: Vec<Out> = built(&mut rf, &format!("gates_{mode:?}"), &o, mode);
        let gated: Seen = check(&mut rf, d, &outs, mode);
        check_prompts(&mut rf, &outs, mode);
        println!("GHOSTS {mode:?} with custom gates: {} ghosts, {} with an old condition, {:?}", gated.ghosts, gated.old, gated.maps);
        assert!(gated.high.is_empty(), "no gate ghost is out of reach over the floor: {:?}", gated.high);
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
        let doors: Set<&str> = haunted(d, &rows, &[], &Tree::new()).iter().map(|r| r.id.as_str()).collect();
        let holds = |r: &&Row| -> bool { d.placement(&r.id).is_some_and(|p| p.source == ed::Source::Vanilla && p.hash.is_some() && p.drop.is_some()) };
        let bound: &Row = rows.iter().filter(holds).find(|r| matches!(r.verdict, Vd::Bound(_)) && !doors.contains(r.id.as_str())).unwrap();
        let free: &Row = rows.iter().filter(|r| d.placement(&r.id).is_some_and(|p| p.source == ed::Source::Vanilla && p.hash.is_some())).find(|r| !matches!(r.verdict, Vd::Bound(_))).unwrap();
        println!("HOLDERS bound {} unbound {}", bound.id, free.id);
        let o: Opts = Opts::default();
        let count = |rf: &mut Romfs, name: &str, ids: &[&Row], key: bool| -> (usize, Vec<Out>) {
            let holders: Tree<String, bool> = ids.iter().map(|r| (r.id.clone(), key)).collect();
            let outs: Vec<Out> = built_with(rf, name, &o, mode, &holders);
            check_prompts(rf, &outs, mode);
            (check(rf, d, &outs, mode).ghosts, outs)
        };
        let plain: usize = count(&mut rf, "holders_none", &[], true).0;
        assert_eq!(count(&mut rf, "holders_free", &[free], true).0, plain, "{}: no ghost for an enemy without a soul", free.id);
        let h: u64 = d.placement(&bound.id).unwrap().hash.unwrap();
        let Vd::Bound(soul) = &bound.verdict else {
            panic!("{} is not bound", bound.id);
        };
        for (name, key, want) in [("holders_gold", true, "Obj_OOTRR_SoulGhost_Key"), ("holders_purple", false, "Obj_OOTRR_SoulGhost")] {
            let (n, outs): (usize, Vec<Out>) = count(&mut rf, name, &[bound, free], key);
            assert_eq!(n, plain + 1, "{}: one ghost for the holder", bound.id);
            let mut near: Vec<String> = Vec::new();
            let mut gold: usize = 0;
            for x in outs.iter().filter(|x| x.path.ends_with(EXT)) {
                let y: By = yaml(&mut rf, x);
                gold += acts(&y).iter().filter(|a| gyaml(a) == GOLD.actor).count();
                let Some(foe) = acts(&y).iter().find(|a| hof(a) == Some(h)) else {
                    continue;
                };
                let at: [f32; 3] = vec3(foe, "Translate").unwrap();
                let over = |a: &&Nd| -> bool { is_ghost(a) && vec3(a, "Translate").is_some_and(|v| (v[0], v[2]) == (at[0], at[2])) && flag_of(a).is_some_and(|f| f.0.contains(soul.as_str())) };
                near.extend(acts(&y).iter().filter(over).map(|a| gyaml(a).to_string()));
            }
            assert_eq!(near, [want], "{}: the ghost floats over the holder in its look and waits for its soul", bound.id);
            assert_eq!(gold, usize::from(key), "an enemy that only guards a door or gate stays purple");
        }
        let all: Tree<String, bool> = [(bound.id.clone(), true), (free.id.clone(), false)].into();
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
        assert!(built(&mut rf, "off_plain", &o, Mode::Off).is_empty());
        o.gates = true;
        let outs: Vec<Out> = built(&mut rf, "off_gates", &o, Mode::Off);
        assert!(outs.iter().any(|x| x.path.ends_with(EXT)), "the gates write maps, so there is something to look at");
        assert!(outs.iter().all(|x| !writes(&x.path)));
        for x in outs.iter().filter(|x| x.path.ends_with(EXT)) {
            assert!(!acts(&yaml(&mut rf, x)).iter().any(is_ghost), "{}", x.path);
        }
    }

    #[test]
    fn feat_the_ghosts_are_the_purple_and_the_gold_wisp_with_no_face() {
        let Some(mut rf) = game() else {
            return;
        };
        let taken = |p: &str| -> Option<Vec<u8>> { (p == MODEL).then(Vec::new) };
        assert!(matches!(stage_look(&mut rf, &taken), Err(E::Msg(m)) if m.contains(MODEL) && m.contains("already there")));
        let outs: Vec<Out> = stage_look(&mut rf, &none).unwrap();
        let mut bytes =|p: &str| -> Vec<u8> { rf.zs.decompress(&outs.iter().find(|o| o.path == p).unwrap().z).unwrap() };
        let (model, anim, link, effects): (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) = (bytes(MODEL), bytes(ANIM), bytes(elink::FILE), bytes(EFFECTS));
        let flames: Vec<Vec<u8>> = SHADES.iter().map(|s| bytes(&bundle_file(s.user))).collect();

        assert_eq!(anim, rf.read_zs(BASE_ANIM).unwrap());
        let was: Vec<u8> = rf.read_zs(BASE_MODEL).unwrap();
        let (m, old): (Model, Model) = (read(&model).unwrap(), read(&was).unwrap());
        let meshes = |m: &Model| -> Vec<(usize, usize)> { m.shapes.iter().flat_map(|s| &s.meshes).map(|x: &Mesh| (m.gpu + x.offset, x.size)).collect() };
        assert_eq!(meshes(&m), meshes(&old));
        assert!(!meshes(&m).is_empty());
        for (at, n) in meshes(&m) {
            assert!(was[at..at + n].iter().any(|x| *x != 0) && model[at..at + n].iter().all(|x| *x == 0), "a triangle list at {at:#x} is blank");
        }
        assert!(m.bone("Spine_1").is_some() && m.bone("Head").is_some(), "the bones the actor and its wisp use are there");

        let spots = |b: &[u8], n: &str| -> Vec<usize> { b.windows(n.len()).enumerate().filter(|(_, w)| *w == n.as_bytes()).map(|(i, _)| i).collect() };
        for (s, flame) in SHADES.iter().zip(&flames) {
            let stock: Vec<u8> = rf.read_zs(&bundle_file(s.base)).unwrap();
            assert_eq!(flame.len(), stock.len());
            let named: Vec<usize> = spots(&stock, s.base);
            assert_eq!(named.len(), 2);
            assert_eq!(spots(flame, s.user), named);
            assert_eq!(spots(flame, &format!("{}.bvres", s.user)).len(), 1, "the bundle holds its own name");
            let mut undone: Vec<u8> = flame.clone();
            for at in named {
                undone[at..at + s.base.len()].copy_from_slice(s.base.as_bytes());
            }
            assert!(undone == stock, "nothing but the two names changes, so the colours stay the game's");
            assert!(bundle(flame, s).is_err(), "a second patch is refused");
        }

        let y: By = By::parse(&effects).unwrap();
        let before: By = By::parse(&rf.read_zs(EFFECTS).unwrap()).unwrap();
        let sets = |y: &By| -> Vec<String> { y.root.get("EsetbList").and_then(Nd::as_arr).unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect() };
        let now: Vec<String> = sets(&y);
        for s in SHADES {
            assert_eq!(y.root.get("BinaryDict").unwrap().get(s.user).and_then(Nd::as_str), Some(s.user));
            let at: usize = now.iter().position(|n| n == s.user).unwrap();
            assert!(now[at - 1].to_lowercase() < s.user.to_lowercase() && s.user.to_lowercase() < now[at + 1].to_lowercase());
        }
        assert_eq!(now.into_iter().filter(|n| SHADES.iter().all(|s| s.user != n)).collect::<Vec<String>>(), sets(&before));

        let l: Link = Link::parse(&link).unwrap();
        let call = |u: usize| -> &Param { l.param_at(l.users[u].calls.iter().find(|c| c.asset() == 0).unwrap().param_pos()).unwrap() };
        for (user, stock, curve, effect, size) in [
            ("Obj_OOTRR_SoulGhost_Spirit01", "Obj_Spirit_Poe_Imprisoned_01", 0x0200_00EE, Some("Obj_PoeSpirit_Shop_00"), None),
            ("Obj_OOTRR_SoulGhost_Spirit02", "Obj_Spirit_Poe_Imprisoned_02", 0x0200_00EF, None, Some(0.38f32)),
        ] {
            let (u, base): (usize, usize) = (l.user(user).unwrap(), l.user(stock).unwrap());
            assert_eq!((l.users[u].calls.len(), l.key(u, 0), l.key(u, 1)), (2, Some("Wait"), Some("WaitNear")), "{user}");
            assert_eq!(l.users[u].head[8..=10], [0, 0, 1], "{user} starts by itself and by nothing else");
            assert_eq!(call(u).get(23), Some(curve), "{user}: the opacity follows its new distance curve");
            assert_eq!(call(u).get(RUNTIME_NAME), call(base).get(RUNTIME_NAME), "{user}");
            if effect.is_some() {
                assert_eq!(call(u).get(RUNTIME_NAME).and_then(|v| l.text(v)), effect);
            }
            assert_eq!(call(u).get(0).and_then(|v| l.text(v)), Some("WaitNear"));
            assert_eq!(call(u).get(54), None, "{user}: the flame is not cut off when the switch turns off");
            match size {
                Some(want) => {
                    let got: f32 = f32::from_bits(l.direct(call(u).get(13).unwrap() as usize).unwrap());
                    println!("WISP {user}: size {got}, the game's {:?}", call(base).get(13).and_then(|v| l.direct(v as usize)).map(f32::from_bits));
                    assert!((got - want).abs() < 0.01, "{user}: {got}");
                }
                None => assert_eq!(call(u).get(13), call(base).get(13), "{user} keeps its size"),
            }
            let same = |u: usize| -> Vec<(u32, u32)> { call(u).pairs().into_iter().filter(|p| ![0, 13, 23].contains(&p.0)).collect() };
            assert_eq!(same(u), same(base), "{user}: only the name, the size and the opacity differ from the game's call");
        }
        assert_eq!(l.cond[l.cond.len() - 4..], 5.0f32.to_le_bytes(), "the wisps burn unseen from 5.0 of the player");
        let points: Vec<u8> = [0.98f32, 0.22, 1.6, 0.0, 0.98, 0.35, 1.6, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert!(l.mid.ends_with(&points), "full at 0.98 and gone at 1.60");
        let need: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        assert!(sources().iter().all(|f| need.contains(f)));
    }

    #[test]
    fn feat_ghost_pack_clones_cleanly_with_nohit_sensor() {
        let Some(mut rf) = game() else {
            return;
        };
        let outs: Vec<Out> = stage_pack(&mut rf, &none).unwrap();
        let mut sizes: Rst = rst::load(&mut rf).unwrap();
        for o in &outs {
            crate::staging::grow_out(&mut rf, &mut sizes, o).unwrap();
        }
        for s in SHADES {
            let out: &Out = outs.iter().find(|o| o.path == pack_of(s.actor)).unwrap();
            let es: Vec<Se> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
            let old: Vec<Se> = sarc::parse(&rf.read_zs(&pack_of(s.base)).unwrap()).unwrap();
            let parse = |n: &str| -> Nd { By::parse(&sarc::get(&es, n).unwrap().data).unwrap().root };
            let (param_file, elink): (String, String) = (actor_file(s.actor), elink_file(s.actor));
            let added: [&str; 7] = [&param_file, PHYSICS, SET, SENSOR, LOOK, &elink, SLINK];
            for n in added {
                assert!(sarc::get(&old, n).is_none(), "{n} is a new file");
                assert_eq!(es.iter().filter(|e| e.name == n).count(), 1, "{n}");
            }
            for e in es.iter().filter(|e| !added.contains(&e.name.as_str())) {
                assert_eq!(sarc::get(&old, &e.name).unwrap().data, e.data, "{}: a shared file keeps the game's bytes", e.name);
            }
            assert!(sarc::get(&es, &actor_file(s.base)).is_none());
            assert_eq!(es.len(), old.len() + added.len() - 1);
            let param: Nd = parse(&param_file);
            for (k, n) in [("ModelInfoRef", LOOK), ("ELinkRef", &elink), ("SLinkRef", SLINK), ("PhysicsRef", PHYSICS)] {
                assert_eq!(param.get("Components").unwrap().get(k), Some(&Nd::Str(format!("?{n}"))));
            }
            assert_eq!(parse(LOOK).get(PROJECT).and_then(Nd::as_str), Some(GHOST_ACTOR));
            let shape: Nd = parse(LOOK).get("FmdbName").unwrap().clone();
            assert_eq!(MODEL, format!("Model/{GHOST_ACTOR}.{}.bfres.zs", shape.as_str().unwrap()));
            assert!(parse(LOOK).get(VARIATION).is_none() && parse(LOOK).get("$parent").is_none());
            assert_eq!(parse(&elink).get(USER).and_then(Nd::as_str), Some(s.user));
            assert_eq!(parse(SLINK).get(USER).and_then(Nd::as_str), Some(GHOST_ACTOR));
            assert_eq!(parse(PHYSICS).get("ControllerSetPath"), Some(&work(SET)));
            assert_eq!(parse(SET).get("RigidBodySensorNamePathAry").and_then(Nd::as_arr).unwrap()[0].get("FilePath"), Some(&work(SENSOR)));
            assert_eq!(parse(SENSOR).get("EnableLayerHitMask").and_then(Nd::as_str), Some("NoHit"));
            for e in es.iter().filter(|e| e.name.starts_with("Actor/")) {
                assert!(parse(&e.name).get("Components").unwrap().get("AttentionSenderRef").is_none(), "{}", e.name);
            }
            for t in [ACTOR_INFO, GAME_ACTOR_INFO] {
                let y: By = yaml(&mut rf, outs.iter().find(|o| o.path == t).unwrap());
                let was: By = By::parse(&rf.read_zs(t).unwrap()).unwrap();
                assert_eq!(find(&y, s.base).unwrap(), find(&was, s.base).unwrap(), "{t}");
                let row: &Nd = find(&y, s.actor).unwrap();
                for k in ["ModelVariationFmabName", "ModelVariationFmabFrame", "ASInfoAutoPlayMaterials", VARIATION] {
                    assert!(row.get(k).is_none(), "{t} {k}");
                }
                if t == ACTOR_INFO {
                    for (k, v) in [(PROJECT, GHOST_ACTOR), ("FmdbName", "Obj_Spirit_Poe"), ("ELinkUserName", s.user), ("SLinkUserName", GHOST_ACTOR), ("DisplayRadiusDistanceType", "EuclideanXZ"), ("CalcRadiusDistanceType", "EuclideanXZ")] {
                        assert_eq!(row.get(k).and_then(Nd::as_str), Some(v), "{k}");
                    }
                    let far = |k: &str| -> f32 {
                        let Some(Nd::F32(v)) = row.get(k) else {
                            panic!("{k} is no number");
                        };
                        v * 0.16
                    };
                    assert!(row.get("ApplyScaleType").is_none(), "the game multiplies the distances by the size of the actor");
                    for (a, b, want) in [("DisplayRadius", "CreateRadiusOffset", 6.0), ("CalcRadius", "CreateRadiusOffset", 6.0), ("DisplayRadius", "DeleteRadiusOffset", 7.0)] {
                        assert!((far(a) + far(b) - want).abs() < 1e-4, "{a} and {b}: {}", far(a) + far(b));
                    }
                    assert!(far("LoadRadius") > 7.0, "the files are loaded before the ghost shows");
                }
            }
            let flame: String = bundle_file(s.user);
            for n in added.into_iter().chain([pack_of(s.actor).as_str(), MODEL, ANIM, &flame, flame.trim_end_matches(".zs")]) {
                assert!(sizes.get(n).is_some(), "{n} has a size table entry");
            }
        }
        for (n, base) in copies() {
            assert!(sizes.get(&base).is_none_or(|s| sizes.get(&n) == Some(s)), "{n} is sized like {base}");
        }
        let have = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        assert!(stage_pack(&mut rf, &have).is_err(), "a second patch is refused");
    }
}
