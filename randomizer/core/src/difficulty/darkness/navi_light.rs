use std::path::PathBuf as PB;

use crate::agony_stone::worn::GEMS;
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
pub const GEM_FILE: &str = "System/GameGraphics/LocationalLightRigPointSetting/Ootrr_Gem_Cool.game__gfx__LocationalLightRigPointSetting.bgyml";
const GEM_REF: &str = "Work/System/GameGraphics/LocationalLightRigPointSetting/Ootrr_Gem_Cool.game__gfx__LocationalLightRigPointSetting.gyml";
pub(super) const LIGHT_PEER:&str = "System/GameGraphics/LocationalLightRigPointSetting/25112814_RYF2BXWG.game__gfx__LocationalLightRigPointSetting.bgyml";
const NAVI: &str = "Npc_Navi";
const BONE: &str = "Root";
const LIST: &str = "LightRigSettingList";
const REFINE_BY_ACTOR: &str = "Actor";
pub const OFF_INTENSITY: f32 = 0.0;
const ENTRY_ROOM: u32 = 0x200;

pub struct Lamp {
    pub name: &'static str,
    pub color: [f32; 3],
    pub on: f32,
    pub radius: f32,
}

pub const WARM: Lamp = Lamp { name: "Ootrr_Navi_Warm", color: [1.0, 0.80, 0.65], on: 2.5, radius: 1.2 };
pub const COOL: Lamp = Lamp { name: "Ootrr_Gem_Cool", color: [0.70, 0.82, 1.0], on: 0.8, radius: 0.4 };

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness attached lights: {m}"))
}

pub fn sources() -> Vec<String> {
    vec![GROUP_FILE.to_string(), LIGHT_PEER.to_string()]
}

fn light(version: u16, lamp: &Lamp) -> Res<Vec<u8>> {
    let mut color: Node = Node::Map(Vec::new());
    for (k, v) in [("A", 1.0), ("B", lamp.color[2]), ("G", lamp.color[1]), ("R", lamp.color[0])] {
        color.set(k, Node::F32(v));
    }
    let mut root: Node = Node::Map(Vec::new());
    root.set("Color", color);
    root.set("Intensity", Node::F32(OFF_INTENSITY));
    root.set("IsEnableExposure", Node::Bool(false));
    root.set("IsUseColorTemperature", Node::Bool(false));
    root.set("IsValidVolumeFog", Node::Bool(false));
    root.set("Name", Node::Str(lamp.name.to_string()));
    root.set("SourceRadius", Node::F32(lamp.radius));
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

fn carriers(gem: bool) -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = vec![(NAVI, LIGHT_REF)];
    if gem {
        out.extend(GEMS.map(|g| (g, GEM_REF)));
    }
    out
}

fn attach(raw: &[u8], gem: bool) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(Node::Arr(list)) = y.root.get_mut(LIST) else {
        return Err(bad("the actor light list is missing"));
    };
    for (actor, light_ref) in carriers(gem) {
        let param: String = format!("Work/Actor/{actor}.engine__actor__ActorParam.gyml");
        if list.iter().any(|e| e.get("Actor").and_then(Node::as_str) == Some(param.as_str())) {
            return Err(bad(&format!("{actor} already has an attached light")));
        }
        list.push(rig_entry(&param, light_ref));
    }
    y.write()
}

pub fn stage(rf: &Romfs, have: Have, gem: bool) -> Res<Vec<Out>> {
    let version: u16 = Byml::parse(&rf.read(LIGHT_PEER)?)?.version;
    let mut outs: Vec<Out> = vec![edit_plain(rf, have, GROUP_FILE, |raw| attach(raw, gem))?];
    for (path, lamp) in [(LIGHT_FILE, &WARM), (GEM_FILE, &COOL)].into_iter().take(if gem { 2 } else { 1 }) {
        let z: Vec<u8> = light(version, lamp)?;
        outs.push(Out { path: path.to_string(), old: 0, new: z.len(), z });
    }
    Ok(outs)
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

pub fn size_with(rf: &Romfs, t: &mut Rst, gem: bool, len_of: &dyn Fn(&str) -> Res<usize>) -> Res<()> {
    let room: u32 = ENTRY_ROOM * carriers(gem).len() as u32;
    raise(rf, t, GROUP_FILE, GROUP_FILE, len_of(GROUP_FILE)?, room)?;
    raise(rf, t, LIGHT_PEER, LIGHT_FILE, len_of(LIGHT_FILE)?, 0)?;
    if gem {
        raise(rf, t, LIGHT_PEER, GEM_FILE, len_of(GEM_FILE)?, 0)?;
    }
    Ok(())
}

pub fn size(rf: &Romfs, pack: &Pack, t: &mut Rst) -> Res<()> {
    let gem: bool = staged(&pack.work.join("romfs"), GEM_FILE)?.is_some();
    size_with(rf, t, gem, &|path| staged_len(pack, path))
}
