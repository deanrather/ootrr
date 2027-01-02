use std::path::PathBuf as PB;

use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::murmur::murmur3_32 as mm3;
use crate::pickup_pack::sizes::file_size;
use crate::qol::{edit_plain, Have};
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::{staged, Out};

pub const GROUP_FILE: &str = "System/GameGraphics/LocationalLightRigGroupSetting/Npc.game__gfx__LocationalLightRigGroupSetting.bgyml";
pub const LIGHT_FILE: &str = "System/GameGraphics/LocationalLightRigPointSetting/Ootrr_Navi_Warm.game__gfx__LocationalLightRigPointSetting.bgyml";
const LIGHT_REF: &str = "Work/System/GameGraphics/LocationalLightRigPointSetting/Ootrr_Navi_Warm.game__gfx__LocationalLightRigPointSetting.gyml";
pub(super) const LIGHT_PEER:&str = "System/GameGraphics/LocationalLightRigPointSetting/25112814_RYF2BXWG.game__gfx__LocationalLightRigPointSetting.bgyml";
pub const LIGHT_NAME: &str = "Ootrr_Navi_Warm";
const NAVI: &str = "Work/Actor/Npc_Navi.engine__actor__ActorParam.gyml";
const BONE: &str = "Root";
const LIST: &str = "LightRigSettingList";
const REFINE_BY_ACTOR: &str = "Actor";
pub const COLOR: [f32; 3] = [1.0, 0.80, 0.65];
pub const ON_INTENSITY: f32 = 2.5;
pub const OFF_INTENSITY: f32 = 0.0;
const SOURCE_RADIUS: f32 = 1.2;
const ENTRY_ROOM: u32 = 0x200;

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness Navi light: {m}"))
}

pub fn sources() -> Vec<String> {
    vec![GROUP_FILE.to_string(), LIGHT_PEER.to_string()]
}

fn light(version: u16) -> Res<Vec<u8>> {
    let mut color: Node = Node::Map(Vec::new());
    for (k, v) in [("A", 1.0), ("B", COLOR[2]), ("G", COLOR[1]), ("R", COLOR[0])] {
        color.set(k, Node::F32(v));
    }
    let mut root: Node = Node::Map(Vec::new());
    root.set("Color", color);
    root.set("Intensity", Node::F32(OFF_INTENSITY));
    root.set("IsEnableExposure", Node::Bool(false));
    root.set("IsUseColorTemperature", Node::Bool(false));
    root.set("IsValidVolumeFog", Node::Bool(false));
    root.set("Name", Node::Str(LIGHT_NAME.to_string()));
    root.set("SourceRadius", Node::F32(SOURCE_RADIUS));
    Byml { root, version, big: false }.write()
}

pub(super) fn rig_entry(actor: &str, light_ref: &str) -> Node {
    let mut e: Node = Node::Map(Vec::new());
    e.set("Actor", Node::Str(actor.to_string()));
    e.set("BonePrefix", Node::Str(BONE.to_string()));
    e.set("IsExactMatchBoneName", Node::Bool(true));
    e.set("PointLightRigHash", Node::U32(mm3(light_ref.as_bytes(), 0)));
    e.set("PointLightRigSetting", Node::Str(light_ref.to_string()));
    e.set("RefineType", Node::U32(mm3(REFINE_BY_ACTOR.as_bytes(), 0)));
    e
}

fn add_navi(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(Node::Arr(list)) = y.root.get_mut(LIST) else {
        return Err(bad("the actor light list is missing"));
    };
    if list.iter().any(|e| e.get("Actor").and_then(Node::as_str) == Some(NAVI)) {
        return Err(bad("Navi already has an attached light"));
    }
    list.push(rig_entry(NAVI, LIGHT_REF));
    y.write()
}

pub fn stage(rf: &Romfs, have: Have) -> Res<Vec<Out>> {
    let version: u16 = Byml::parse(&rf.read(LIGHT_PEER)?)?.version;
    let z: Vec<u8> = light(version)?;
    Ok(vec![
        edit_plain(rf, have, GROUP_FILE, add_navi)?,
        Out { path: LIGHT_FILE.to_string(), old: 0, new: z.len(), z },
    ])
}

pub(super) fn staged_len(pack: &Pack, path: &str) -> Res<usize> {
    let root: PB = pack.work.join("romfs");
    staged(&root, path)?.map(|b| b.len()).ok_or_else(|| E::Msg(format!("extra darkness lights: {path} was not staged")))
}

pub(super) fn raise(rf: &Romfs, t: &mut Rst, peer: &str, path: &str, len: usize, room: u32) -> Res<()> {
    let peers: Vec<(String, usize)> = vec![(peer.to_string(), rf.read(peer)?.len())];
    let sz: u32 = file_size(t, &peers, path, len)?.saturating_add(room);
    if t.get(path).is_none_or(|cur| cur < sz) {
        t.set_size(path, sz)?;
    }
    Ok(())
}

pub fn size_with(rf: &Romfs, t: &mut Rst, len_of: &dyn Fn(&str) -> Res<usize>) -> Res<()> {
    for (path, peer, room) in [(GROUP_FILE, GROUP_FILE, ENTRY_ROOM), (LIGHT_FILE, LIGHT_PEER, 0)] {
        raise(rf, t, peer, path, len_of(path)?, room)?;
    }
    Ok(())
}

pub fn size(rf: &Romfs, pack: &Pack, t: &mut Rst) -> Res<()> {
    size_with(rf, t, &|path| staged_len(pack, path))
}
