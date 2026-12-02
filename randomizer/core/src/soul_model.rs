use std::collections::BTreeMap as BM;
use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::pickup_pack::rows::{self, ACTOR_INFO};
use crate::romfs::Romfs;
use crate::rsizetable::{Rst, TABLE_PATH};
use crate::sarc;
use crate::tex::bntx;
use crate::tex::image::Img;
use crate::tex::shift::{lin, luma, srgb};
use crate::tex::surface;
use crate::zs;

pub const TOKEN: &str = "Obj_Token_Gold";
pub const ALBEDO: &str = "Mt_Obj_Token_Gold_Alb";
pub const ALBEDO_WORD: &str = "Gold";
pub const GLINT: &str = "CmnTex_Chara_Fake_Specular_Obj_Rupee_Metal_Emc";
pub const GLINT_WORD: &str = "Metal";
pub const MODEL_FILE: &str = "Model/Obj_Token_Gold.Obj_Token_Gold.bfres.zs";
pub const POSE_FILE: &str = "Model/Obj_Token_Gold.anim.bfres.zs";
pub const TOKEN_INFO: &str = "?Component/ModelInfo/Obj_Token_Gold.engine__component__ModelInfo.bgyml";
pub const PREFIXES: [&str; 2] = ["Obj_Soul_", "Obj_OOTRR_Soul_"];
pub const MODEL_REF: &str = "ModelInfoRef";
pub const ELINK_REF: &str = "ELinkRef";
pub const ELINK_ROW: &str = "ELinkUserName";
pub const PROJECT_ROW: &str = "ModelProjectName";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Look {
    Gold,
    Crimson,
    Blood,
    Small,
    Figure,
}

#[derive(Debug, PartialEq)]
pub struct Recipe {
    pub look: Look,
    pub id: &'static str,
    pub label: &'static str,
    pub project: &'static str,
    pub albedo: Option<(&'static str, [u8; 3])>,
    pub glint: Option<(&'static str, [u8; 3])>,
    pub scale: f32,
}

pub const CRIMSON: [u8; 3] = [215, 22, 30];
pub const BIG: f32 = 1.5;
pub const CONTRAST: f32 = 1.4;
pub const TOKEN_AS: &str = "?AS/Obj_Token_Gold.root.asb";
pub const AS_REF: &str = "ASRef";
pub const ROOT_BONE: &str = "Root";
pub const COMMON_ANIM: &str = "Item_Common_Animation";
pub const ANIM_REF: &str = "AnimationRef";
pub const ANIM_LIST: &str = "AnimationResources";
pub const LIFT: f32 = 0.35;
pub const HEART_BOTTOM: f32 = 0.06;
pub const SPIN_Y: f32 = 0.05;
pub const LIFTED: [&str; 2] = ["Rotate_Obj", "Rotate_Stoped"];
pub const SHELF_LIFTED: [&str; 0] = [];
pub const FSKA_AT: usize = 0x58;
pub const FSKA_SIZE: usize = 0x50;
pub const BONE_ANIM: usize = 0x38;
pub const BASE_ALL: u32 = 0x38;
pub const SCALE_ONE: u32 = 1 << 25;
pub const TRANSLATE_ZERO: u32 = 1 << 27;
pub const BLOOD: [u8; 3] = [64, 3, 6];
pub const BLOOD_GLINT: [u8; 3] = [255, 36, 24];

pub const RECIPES: [Recipe; 5] = [
    Recipe { look: Look::Gold, id: "gold", label: "Gold Skulltula token, unchanged", project: TOKEN, albedo: None, glint: None, scale: 1.0 },
    Recipe { look: Look::Crimson, id: "crimson", label: "Crimson token, half as big again", project: "Obj_Token_SoulCrimson", albedo: Some(("Crim", CRIMSON)), glint: None, scale: BIG },
    Recipe { look: Look::Blood, id: "blood", label: "Near black blood red metal with red glints", project: "Obj_Token_SoulBlood", albedo: Some(("Blod", BLOOD)), glint: Some(("Blood", BLOOD_GLINT)), scale: BIG },
    Recipe { look: Look::Small, id: "small", label: "Crimson token at the Gold Skulltula token's own size", project: "Obj_Token_SoulCrimsonSmall", albedo: Some(("Crim", CRIMSON)), glint: None, scale: 1.0 },
    Recipe { look: Look::Figure, id: "figure", label: "A small figure of the boss, as posed in the hall of figures", project: TOKEN, albedo: None, glint: None, scale: 1.0 },
];

pub const FIGURE_SIZE: f32 = 0.6;
pub const POSES: &str = "EnemyDictionary";
pub const SKL_ROOT: &str = "Skl_Root";
pub const VARIATIONS: &str = "ModelVariationAnims";
pub const POSE_BITS: u32 = 0x0F00_0000;
pub const HEAPS: [&str; 2] = ["InstanceHeapSize", "PreActorRenderInfoHeapSize"];
pub const FMAB_ROW: &str = "ModelVariationFmabName";

pub struct Figure {
    pub tag: &'static str,
    pub actor: &'static str,
    pub poses: &'static str,
    pub below: f32,
}

pub const FIGURES: [Figure; 9] = [
    Figure { tag: "Gohma", actor: "Enemy_DungeonBoss_Gohma_Dictionary", poses: POSES, below: 0.206 },
    Figure { tag: "Dodongo", actor: "Enemy_DungeonBoss_Dodongo_Dictionary", poses: POSES, below: 0.0 },
    Figure { tag: "Barinade", actor: "Enemy_DungeonBoss_Barinade_Dictionary", poses: "Enemy_DungeonBoss_Barinade_Animation", below: 0.0 },
    Figure { tag: "Phantom", actor: "Enemy_DungeonBoss_PhantomGanon_Dictionary", poses: POSES, below: 0.219 },
    Figure { tag: "Volvagia", actor: "Enemy_DungeonBoss_Volvagia_Dictionary", poses: POSES, below: 0.0 },
    Figure { tag: "Morpha", actor: "Enemy_DungeonBoss_Morpha_Dictionary", poses: POSES, below: 0.0 },
    Figure { tag: "Bongo", actor: "Enemy_DungeonBoss_BongoBongo_Dictionary", poses: POSES, below: 0.122 },
    Figure { tag: "Twinrova", actor: "Enemy_DungeonBoss_Twinrova_Dictionary", poses: POSES, below: 0.407 },
    Figure { tag: "Ganon", actor: "Enemy_DungeonBoss_Ganondorf_Dictionary", poses: POSES, below: 0.242 },
];

pub fn figure_of(tag: &str) -> Option<&'static Figure> {
    FIGURES.iter().find(|f| f.tag == tag)
}

pub fn figure_anim(tag: &str) -> String {
    format!("Obj_SoulFig_{tag}")
}

pub fn ground_anim(tag: &str) -> String {
    format!("Obj_SoulGnd_{tag}")
}

pub fn pose_copy(f: &Figure) -> String {
    format!("Obj_SoulPose_{}", if f.poses == POSES { "Dict" } else { f.tag })
}

pub fn dict_pack(actor: &str) -> String {
    format!("Pack/Actor/{actor}.pack.zs")
}

pub const DEFAULT: Look = Look::Crimson;

pub const SHOWROOM: [(&str, Look); 4] = [("Gohma", Look::Crimson), ("Barinade", Look::Blood), ("Morpha", Look::Gold), ("Bongo", Look::Small)];

pub fn recipe(l: Look) -> &'static Recipe {
    RECIPES.iter().find(|r| r.look == l).unwrap_or(&RECIPES[0])
}

pub fn by_id(id: &str) -> Option<Look> {
    RECIPES.iter().find(|r| r.id == id).map(|r| r.look)
}

pub fn tag_of(pack: &str) -> Option<&'static str> {
    let rest: &str = PREFIXES.iter().find_map(|p| pack.strip_prefix(p))?;
    let boss: &str = crate::pickup_pack::kit::parent_of(rest).unwrap_or(rest);
    crate::boss_souls::of_tag(boss).map(|b| b.tag)
}

pub fn looks(choice: Option<&str>) -> Res<BM<&'static str, Look>> {
    let all = |l: Look| crate::boss_souls::BOSSES.iter().map(|b| (b.tag, l)).collect::<BM<&'static str, Look>>();
    match choice {
        None => {
            let mut m: BM<&'static str, Look> = all(DEFAULT);
            m.extend(FIGURES.iter().map(|f| (f.tag, Look::Figure)));
            Ok(m)
        }
        Some("showroom") => {
            let mut m: BM<&'static str, Look> = all(DEFAULT);
            m.extend(SHOWROOM.iter().copied());
            Ok(m)
        }
        Some(id) => by_id(id).map(all).ok_or_else(|| E::Msg(format!("soul model: {id} is not a soul look"))),
    }
}

pub fn swap(name: &str, word: &str, code: &str) -> Res<String> {
    if code.len() != word.len() || !name.contains(word) {
        return Err(E::Msg(format!("soul model: {code} cannot stand in for {word} in {name}")));
    }
    Ok(name.replacen(word, code, 1))
}

pub fn albedo_of(r: &Recipe) -> Res<Option<String>> {
    r.albedo.map(|(c, _)| swap(ALBEDO, ALBEDO_WORD, c)).transpose()
}

pub fn glint_of(r: &Recipe) -> Res<Option<String>> {
    r.glint.map(|(c, _)| swap(GLINT, GLINT_WORD, c)).transpose()
}

pub fn model_file(project: &str) -> String {
    format!("Model/{project}.{TOKEN}.bfres.zs")
}

pub fn pose_file(project: &str) -> String {
    format!("Model/{project}.anim.bfres.zs")
}

pub fn anim_project(r: &Recipe) -> Option<String> {
    (r.project != TOKEN).then(|| format!("Obj_Token_Soul{}_Animation", if r.scale == 1.0 { "Small" } else { "Big" }))
}

pub fn tex_file(name: &str) -> String {
    format!("Tex/{name}.bntx.zs")
}

pub fn info_file(name: &str) -> String {
    format!("Component/ModelInfo/{name}.engine__component__ModelInfo.bgyml")
}

pub fn elink_file(name: &str) -> String {
    format!("Component/ELink/{name}.engine__component__ELinkParam.bgyml")
}

pub fn actor_file(name: &str) -> String {
    format!("Actor/{name}.engine__actor__ActorParam.bgyml")
}

pub fn mean_luma(raw: &[u8]) -> Res<f32> {
    let mut sum: f64 = 0.0;
    let mut n: f64 = 0.0;
    for t in bntx::parse(raw)? {
        let im: Img = surface::decode(raw, &t)?;
        for p in im.px.chunks_exact(4) {
            sum += luma(lin([p[0], p[1], p[2]])) as f64;
            n += 1.0;
        }
    }
    if n == 0.0 {
        return Err(E::Format("soul model: the texture holds no pixels"));
    }
    Ok((sum / n).max(1e-4) as f32)
}

pub fn paint(px: [u8; 3], to: [u8; 3], mean: f32) -> [u8; 3] {
    let l: f32 = (luma(lin(px)) / mean).powf(CONTRAST);
    srgb(lin(to).map(|v| (v * l).min(1.0)))
}

fn rd(b: &[u8], at: usize) -> Res<u64> {
    let s: &[u8] = b.get(at..at + 8).ok_or(E::Format("soul model: the model file ends inside a field"))?;
    Ok(u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

fn text_at(b: &[u8], at: usize) -> Res<&[u8]> {
    let len: usize = b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).ok_or(E::Format("soul model: a name leaves the animation file"))?;
    b.get(at + 2..at + 2 + len).ok_or(E::Format("soul model: a name leaves the animation file"))
}

fn f32_at(b: &[u8], at: usize) -> Res<f32> {
    let s: &[u8] = b.get(at..at + 4).ok_or(E::Format("soul model: a value leaves the animation file"))?;
    Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn put_f32(b: &mut [u8], at: usize, v: f32) -> Res<()> {
    b.get_mut(at..at + 4).ok_or(E::Format("soul model: a value leaves the animation file"))?.copy_from_slice(&v.to_le_bytes());
    Ok(())
}

pub fn root_bases(b: &[u8]) -> Res<Vec<(String, usize, usize)>> {
    if b.get(0..4) != Some(b"FRES".as_slice()) {
        return Err(E::Format("soul model: the item animation is not a model resource"));
    }
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    let mut f: usize = rd(b, FSKA_AT)? as usize;
    while b.get(f..f + 4) == Some(b"FSKA".as_slice()) {
        let name: String = String::from_utf8_lossy(text_at(b, rd(b, f + 0x08)? as usize)?).to_string();
        let bones: usize = rd(b, f + 0x28)? as usize;
        let n: usize = b.get(f + 0x4C..f + 0x4E).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).ok_or(E::Format("soul model: an animation header leaves the file"))?;
        let mut found: bool = false;
        for i in 0..n {
            let e: usize = bones + i * BONE_ANIM;
            if text_at(b, rd(b, e)? as usize)? != ROOT_BONE.as_bytes() {
                continue;
            }
            let flags: u32 = b.get(e + 0x28..e + 0x2C).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or(E::Format("soul model: a bone animation leaves the file"))?;
            if flags & BASE_ALL != BASE_ALL {
                return Err(E::Msg(format!("soul model: the Root bone of {name} has no full base pose, the game files differ")));
            }
            out.push((name.clone(), rd(b, e + 0x10)? as usize, e + 0x28));
            found = true;
        }
        if !found {
            return Err(E::Msg(format!("soul model: {name} does not move the Root bone, the game files differ")));
        }
        f += FSKA_SIZE;
    }
    if out.is_empty() {
        return Err(E::Format("soul model: the item animation holds no skeletal animation"));
    }
    Ok(out)
}

pub fn anim(raw: &[u8], scale: f32, lift: f32, which: &[&str]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    for (name, base, flags) in root_bases(raw)? {
        let lifted: bool = which.contains(&name.as_str());
        let f: u32 = u32::from_le_bytes([b[flags], b[flags + 1], b[flags + 2], b[flags + 3]]);
        let clear: u32 = SCALE_ONE | if lifted { TRANSLATE_ZERO } else { 0 };
        b[flags..flags + 4].copy_from_slice(&(f & !clear).to_le_bytes());
        for i in 0..3 {
            if f32_at(&b, base + 4 * i)? != 1.0 {
                return Err(E::Msg(format!("soul model: the Root bone of {name} is not at scale 1, the game files differ")));
            }
            put_f32(&mut b, base + 4 * i, scale)?;
        }
        if lifted {
            let y: usize = base + 32;
            let v: f32 = f32_at(&b, y)?;
            put_f32(&mut b, y, v + lift)?;
        }
    }
    Ok(b)
}

pub fn model(raw: &[u8], r: &Recipe) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    if let Some(n) = albedo_of(r)? {
        if crate::song_models::rename(&mut b, ALBEDO, &n)? == 0 {
            return Err(E::Format("soul model: the token model does not name its albedo, the game files differ"));
        }
    }
    if let Some(n) = glint_of(r)? {
        if crate::song_models::rename(&mut b, GLINT, &n)? == 0 {
            return Err(E::Format("soul model: the token model does not name its glint texture, the game files differ"));
        }
    }
    Ok(b)
}

pub fn texture(raw: &[u8], from: &str, to: &str, color: [u8; 3], keep_light: bool) -> Res<Vec<u8>> {
    let mut t: Vec<u8> = raw.to_vec();
    let mean: f32 = mean_luma(raw)?;
    let n: crate::tex::repaint::Count = if keep_light { crate::tex::repaint::repaint(&mut t, &|px| crate::song_models::recolor(px, color))? } else { crate::tex::repaint::repaint(&mut t, &|px| paint(px, color, mean))? };
    if n.changed == 0 {
        return Err(E::Msg(format!("soul model: {from} could not be recoloured")));
    }
    if crate::song_models::rename(&mut t, from, to)? == 0 {
        return Err(E::Msg(format!("soul model: the texture file {from} does not carry its name")));
    }
    Ok(t)
}

pub struct File {
    pub path: String,
    pub peer: String,
    pub raw: Vec<u8>,
    pub dict: Option<u32>,
}

pub fn files(rf: &mut Romfs, r: &Recipe) -> Res<Vec<File>> {
    if r.project == TOKEN {
        return Ok(Vec::new());
    }
    let z: Vec<u8> = rf.read(MODEL_FILE)?;
    let raw: Vec<u8> = rf.zs.decompress(&z)?;
    let mut out: Vec<File> = vec![File { path: model_file(r.project), peer: MODEL_FILE.to_string(), raw: model(&raw, r)?, dict: zs::dict_of(&z) }];
    let pz: Vec<u8> = rf.read(POSE_FILE)?;
    out.push(File { path: pose_file(r.project), peer: POSE_FILE.to_string(), raw: rf.zs.decompress(&pz)?, dict: zs::dict_of(&pz) });
    if let Some(a) = anim_project(r) {
        let common: String = pose_file(COMMON_ANIM);
        let az: Vec<u8> = rf.read(&common)?;
        out.push(File { path: pose_file(&a), peer: common, raw: anim(&rf.zs.decompress(&az)?, r.scale, LIFT, &LIFTED)?, dict: zs::dict_of(&az) });
    }
    let texs: [(Option<String>, &str, Option<[u8; 3]>, bool); 2] = [(albedo_of(r)?, ALBEDO, r.albedo.map(|a| a.1), false), (glint_of(r)?, GLINT, r.glint.map(|g| g.1), true)];
    for (to, from, color, keep) in texs {
        let (Some(to), Some(c)) = (to, color) else {
            continue;
        };
        let tz: Vec<u8> = rf.read(&tex_file(from))?;
        let t: Vec<u8> = texture(&rf.zs.decompress(&tz)?, from, &to, c, keep)?;
        out.push(File { path: tex_file(&to), peer: tex_file(from), raw: t, dict: zs::dict_of(&tz) });
    }
    Ok(out)
}

fn put(es: &mut Vec<sarc::Entry>, path: &str, root: Node, version: u16) -> Res<()> {
    sarc::set(es, path, Byml { root, version, big: false }.write()?);
    Ok(())
}

pub fn dress_pack(raw: &[u8], name: &str, r: &Recipe) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let a: String = actor_file(name);
    let e: &sarc::Entry = sarc::get(&es, &a).ok_or_else(|| E::Msg(format!("soul model: {name} has no actor parameter file")))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    let version: u16 = y.version;
    let c: &mut Node = y.root.get_mut("Components").ok_or_else(|| E::Msg(format!("soul model: {name} has no components")))?;
    if c.get(MODEL_REF).and_then(|v| v.as_str()) != Some(TOKEN_INFO) {
        return Err(E::Msg(format!("soul model: {name} does not wear the token model")));
    }
    let src: String = TOKEN_INFO.trim_start_matches('?').to_string();
    let info: Vec<u8> = sarc::get(&es, &src).ok_or_else(|| E::Msg(format!("soul model: {name} lacks the token model info")))?.data.clone();
    let mut iy: Byml = Byml::parse(&info)?;
    if !iy.root.set(PROJECT_ROW, Node::Str(r.project.to_string())) {
        return Err(E::Format("soul model: the token model info is not a map"));
    }
    c.set(MODEL_REF, Node::Str(format!("?{}", info_file(name))));
    if crate::pickup_pack::kit::parent_of(name).is_none() {
        c.set(AS_REF, Node::Str(TOKEN_AS.to_string()));
    }
    c.set(ELINK_REF, Node::Str(format!("?{}", elink_file(name))));
    let anims: Option<(String, Node, u16)> = match anim_project(r) {
        Some(p) => {
            let at: String = c.get(ANIM_REF).and_then(|v| v.as_str()).map(|v| v.trim_start_matches('?').to_string()).ok_or_else(|| E::Msg(format!("soul model: {name} names no animation list")))?;
            let mut ay: Byml = Byml::parse(&sarc::get(&es, &at).ok_or_else(|| E::Msg(format!("soul model: {name} lacks its animation list")))?.data)?;
            let list: &mut Vec<Node> = ay.root.get_mut(ANIM_LIST).and_then(|l| l.as_arr_mut()).ok_or_else(|| E::Msg(format!("soul model: the animation list of {name} is not a list")))?;
            let mut hit: bool = false;
            for e in list.iter_mut() {
                if e.get(PROJECT_ROW).and_then(|v| v.as_str()) == Some(COMMON_ANIM) {
                    e.set(PROJECT_ROW, Node::Str(p.clone()));
                    hit = true;
                }
            }
            if !hit {
                return Err(E::Msg(format!("soul model: the animation list of {name} lacks {COMMON_ANIM}")));
            }
            Some((at, ay.root, ay.version))
        }
        None => None,
    };
    let mut el: Node = Node::Map(Vec::new());
    el.set("UserName", Node::Str(TOKEN.to_string()));
    put(&mut es, &info_file(name), iy.root, iy.version)?;
    put(&mut es, &elink_file(name), el, version)?;
    if let Some((at, root, v)) = anims {
        put(&mut es, &at, root, v)?;
    }
    sarc::set(&mut es, &a, y.write()?);
    sarc::write(&es)
}

pub fn dress_row(raw: &[u8], name: &str, r: &Recipe) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let list: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("soul model: the actor table is not a row list"))?;
    let row: &mut Node = list.iter_mut().find(|x| rows::id(x) == Some(name)).ok_or_else(|| E::Msg(format!("soul model: {name} has no actor row")))?;
    if row.get("FmdbName").and_then(|v| v.as_str()) != Some(TOKEN) {
        return Err(E::Msg(format!("soul model: the actor row of {name} names another model")));
    }
    row.set(PROJECT_ROW, Node::Str(r.project.to_string()));
    for k in ["ModelAabbMax", "ModelAabbMin"] {
        if let Some(Node::Map(m)) = row.get_mut(k) {
            for (_, v) in m.iter_mut() {
                if let Node::F32(x) = v {
                    *x *= r.scale;
                }
            }
        }
    }
    row.set(ELINK_ROW, Node::Str(TOKEN.to_string()));
    y.write()
}

pub fn dress(rf: &mut Romfs, base: &P, names: &[String], looks: &BM<&'static str, Look>) -> Res<Vec<(String, Look)>> {
    let mut done: Vec<(String, Look)> = Vec::new();
    let todo: Vec<(&String, Look)> = names.iter().filter_map(|n| tag_of(n).and_then(|t| looks.get(t)).map(|l| (n, *l))).collect();
    if todo.is_empty() {
        return Ok(done);
    }
    let tp: std::path::PathBuf = base.join(TABLE_PATH);
    let mut rst: Rst = Rst::parse(&rf.zs.decompress(&std::fs::read(&tp)?)?)?;
    let ap: std::path::PathBuf = base.join(ACTOR_INFO);
    let az: Vec<u8> = std::fs::read(&ap)?;
    let mut table: Vec<u8> = rf.zs.decompress(&az)?;
    let mut made: Vec<&'static str> = Vec::new();
    let mut poses: BM<&'static str, Pose> = BM::new();
    for (n, l) in todo {
        let fig: Option<&'static Figure> = if l == Look::Figure { tag_of(n).and_then(figure_of) } else { None };
        if let Some(f) = fig {
            if !poses.contains_key(f.tag) {
                let p: Pose = figure_pose(rf, base, &mut rst, &table, f)?;
                poses.insert(f.tag, p);
            }
            let p: &Pose = poses.get(f.tag).ok_or(E::Format("soul model: a figure pose went missing"))?;
            let pk: String = crate::pickup_pack::pack_of(n);
            let pp: std::path::PathBuf = base.join(&pk);
            let z: Vec<u8> = std::fs::read(&pp)?;
            let out: Vec<u8> = dress_figure_pack(&rf.zs.decompress(&z)?, n, f.tag, p, &TOKEN_WEAR)?;
            rst.set_size(&pk, crate::pickup_pack::sizes::pack_size(out.len())?)?;
            std::fs::write(&pp, zs::compress_raw(&out, zs::dict_of(&z))?)?;
            table = dress_figure_row(&table, n, f.tag, p, &TOKEN_WEAR)?;
            done.push((n.clone(), l));
            continue;
        }
        let l: Look = if l == Look::Figure { DEFAULT } else { l };
        let r: &Recipe = recipe(l);
        if !made.contains(&r.project) {
            for f in files(rf, r)? {
                let size: u32 = rst.get(&f.peer).ok_or_else(|| E::Msg(format!("soul model: the size table has no entry for {}", f.peer)))?;
                rst.set_size(&f.path, size)?;
                let out: std::path::PathBuf = base.join(&f.path);
                if let Some(d) = out.parent() {
                    std::fs::create_dir_all(d)?;
                }
                std::fs::write(&out, zs::compress_raw(&f.raw, f.dict)?)?;
            }
            made.push(r.project);
        }
        let pk: String = crate::pickup_pack::pack_of(n);
        let pp: std::path::PathBuf = base.join(&pk);
        let z: Vec<u8> = std::fs::read(&pp)?;
        let out: Vec<u8> = dress_pack(&rf.zs.decompress(&z)?, n, r)?;
        rst.set_size(&pk, crate::pickup_pack::sizes::pack_size(out.len())?)?;
        std::fs::write(&pp, zs::compress_raw(&out, zs::dict_of(&z))?)?;
        table = dress_row(&table, n, r)?;
        done.push((n.clone(), l));
    }
    std::fs::write(&ap, zs::compress_raw(&table, zs::dict_of(&az))?)?;
    std::fs::write(&tp, rst.to_zs()?)?;
    Ok(done)
}

pub fn figure_pose(rf: &mut Romfs, base: &P, rst: &mut Rst, table: &[u8], f: &Figure) -> Res<Pose> {
    let p: Pose = read_pose(&rf.zs.decompress(&rf.read(&dict_pack(f.actor))?)?, table, f)?;
    let path: String = pose_file(&figure_anim(f.tag));
    let out: std::path::PathBuf = base.join(&path);
    if out.is_file() {
        return Ok(p);
    }
    let common: String = pose_file(COMMON_ANIM);
    let cz: Vec<u8> = rf.read(&common)?;
    let pz: Vec<u8> = rf.read(&pose_file(f.poses))?;
    let size: u32 = rst.get(&common).ok_or_else(|| E::Msg(format!("soul model: the size table has no entry for {common}")))?;
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d)?;
    }
    for (to, lift, which) in [(path, 0.0, SHELF_LIFTED.as_slice()), (pose_file(&ground_anim(f.tag)), p.ground_lift()?, LIFTED.as_slice())] {
        let raw: Vec<u8> = figure_anim_file(&rf.zs.decompress(&cz)?, &rf.zs.decompress(&pz)?, &p, lift, which)?;
        rst.set_size(&to, size)?;
        std::fs::write(base.join(&to), zs::compress_raw(&raw, zs::dict_of(&cz))?)?;
    }
    let copy: String = pose_file(&pose_copy(f));
    let cp: std::path::PathBuf = base.join(&copy);
    if !cp.is_file() {
        let src: String = pose_file(f.poses);
        let size: u32 = rst.get(&src).ok_or_else(|| E::Msg(format!("soul model: the size table has no entry for {src}")))?;
        rst.set_size(&copy, size)?;
        std::fs::write(&cp, zs::compress_raw(&unroot(&rf.zs.decompress(&pz)?)?, zs::dict_of(&pz))?)?;
    }
    Ok(p)
}

pub fn unroot(raw: &[u8]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    if b.get(0..4) != Some(b"FRES".as_slice()) {
        return Err(E::Format("soul model: the pose file is not a model resource"));
    }
    let mut hit: usize = 0;
    let mut f: usize = rd(raw, FSKA_AT)? as usize;
    while raw.get(f..f + 4) == Some(b"FSKA".as_slice()) {
        let own: u64 = rd(raw, f + 0x08)?;
        let bones: usize = rd(raw, f + 0x28)? as usize;
        let n: usize = raw.get(f + 0x4C..f + 0x4E).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).ok_or(E::Format("soul model: an animation header leaves the file"))?;
        for i in 0..n {
            let e: usize = bones + i * BONE_ANIM;
            if text_at(raw, rd(raw, e)? as usize)? == ROOT_BONE.as_bytes() {
                b[e..e + 8].copy_from_slice(&own.to_le_bytes());
                hit += 1;
            }
        }
        f += FSKA_SIZE;
    }
    if hit == 0 {
        return Err(E::Format("soul model: the pose file never moves the Root bone, the game files differ"));
    }
    Ok(b)
}

pub fn sources() -> Vec<String> {
    let mut v: Vec<String> = vec![MODEL_FILE.to_string(), POSE_FILE.to_string(), pose_file(COMMON_ANIM), tex_file(ALBEDO), tex_file(GLINT), pose_file(POSES)];
    v.extend(FIGURES.iter().map(|f| dict_pack(f.actor)));
    for f in &FIGURES {
        let p: String = pose_file(f.poses);
        if !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub project: String,
    pub fmdb: String,
    pub variations: Node,
    pub anims: Vec<String>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub heaps: [u32; 2],
    pub pose: String,
    pub below: f32,
}

impl Pose {
    pub fn scale(&self) -> Res<f32> {
        let big: f32 = (0..3).map(|i| self.max[i] - self.min[i]).fold(0.0, f32::max);
        if !(big > 0.0) {
            return Err(E::Msg(format!("soul model: the figure {} has no size", self.fmdb)));
        }
        Ok(FIGURE_SIZE / big)
    }

    pub fn ground_lift(&self) -> Res<f32> {
        Ok(HEART_BOTTOM - SPIN_Y - self.min[1] * self.scale()? + self.below)
    }
}

fn unpacked(path: &str) -> String {
    let p: &str = path.strip_prefix("Work/").unwrap_or(path);
    match p.strip_suffix(".gyml") {
        Some(x) => format!("{x}.bgyml"),
        None => p.to_string(),
    }
}

fn xyz(n: Option<&Node>) -> Option<[f32; 3]> {
    let f = |k: &str| -> Option<f32> {
        match n?.get(k)? {
            Node::F32(v) => Some(*v),
            _ => None,
        }
    };
    Some([f("X")?, f("Y")?, f("Z")?])
}

fn heap(n: Option<&Node>) -> Option<u32> {
    match n? {
        Node::U32(v) => Some(*v),
        Node::I32(v) => u32::try_from(*v).ok(),
        _ => None,
    }
}

fn projects(n: Option<&Node>) -> Vec<String> {
    n.and_then(Node::as_arr).unwrap_or(&[]).iter().filter_map(|e| e.get(PROJECT_ROW).and_then(Node::as_str)).map(str::to_string).collect()
}

pub fn read_pose(pack: &[u8], table: &[u8], f: &Figure) -> Res<Pose> {
    let es: Vec<sarc::Entry> = sarc::parse(pack)?;
    let own: Byml = Byml::parse(&sarc::get(&es, &info_file(f.actor)).ok_or_else(|| E::Msg(format!("soul model: {} has no model info", f.actor)))?.data)?;
    let mut variations: Node = own.root.get(VARIATIONS).cloned().ok_or_else(|| E::Msg(format!("soul model: {} has no pose", f.actor)))?;
    let from: String = format!("/{}/output/", f.poses);
    let to: String = format!("/{}/output/", pose_copy(f));
    let mut moved: usize = 0;
    if let Some(l) = variations.as_arr_mut() {
        for v in l.iter_mut() {
            let Some(s) = v.get("Fmab").and_then(Node::as_str).filter(|s| s.contains(&from)).map(|s| s.replacen(&from, &to, 1)) else {
                continue;
            };
            v.set("Fmab", Node::Str(s));
            moved += 1;
        }
    }
    if moved == 0 {
        return Err(E::Msg(format!("soul model: {} takes no pose from {}", f.actor, f.poses)));
    }
    let pose: String = variations
        .as_arr()
        .and_then(|v| v.iter().find_map(|x| x.get("Fmab").and_then(Node::as_str).filter(|s| s.ends_with(".fskb"))))
        .ok_or_else(|| E::Msg(format!("soul model: {} has no skeletal pose", f.actor)))?
        .to_string();
    let parts: Vec<&str> = pose.rsplit('/').collect();
    if parts.len() < 3 || parts[1] != "output" || parts[2] != pose_copy(f) {
        return Err(E::Msg(format!("soul model: the pose of {} is not in {}", f.actor, f.poses)));
    }
    let pose: String = parts[0].strip_suffix(".fskb").map(str::to_string).ok_or_else(|| E::Msg(format!("soul model: {} has no skeletal pose", f.actor)))?;
    let mut info: Node = own.root.clone();
    let mut hops: usize = 0;
    while info.get("FmdbName").is_none() {
        let up: String = info.get("$parent").and_then(Node::as_str).map(unpacked).ok_or_else(|| E::Msg(format!("soul model: {} names no model", f.actor)))?;
        info = Byml::parse(&sarc::get(&es, &up).ok_or_else(|| E::Msg(format!("soul model: {} lacks {up}", f.actor)))?.data)?.root;
        hops += 1;
        if hops > 4 {
            return Err(E::Msg(format!("soul model: the model info of {} goes too deep", f.actor)));
        }
    }
    let name = |k: &str| -> Res<String> { info.get(k).and_then(Node::as_str).map(str::to_string).ok_or_else(|| E::Msg(format!("soul model: {} has no {k}", f.actor))) };
    let (project, fmdb): (String, String) = (name(PROJECT_ROW)?, name("FmdbName")?);
    let y: Byml = Byml::parse(table)?;
    let row: &Node = y.root.as_arr().and_then(|l| l.iter().find(|x| rows::id(x) == Some(f.actor))).ok_or_else(|| E::Msg(format!("soul model: {} has no actor row", f.actor)))?;
    if row.get(PROJECT_ROW).and_then(Node::as_str) != Some(project.as_str()) {
        return Err(E::Msg(format!("soul model: the actor row of {} names another model", f.actor)));
    }
    let min: [f32; 3] = xyz(row.get("ModelAabbMin")).ok_or_else(|| E::Msg(format!("soul model: {} has no size", f.actor)))?;
    let max: [f32; 3] = xyz(row.get("ModelAabbMax")).ok_or_else(|| E::Msg(format!("soul model: {} has no size", f.actor)))?;
    let heaps: [u32; 2] = [heap(row.get(HEAPS[0])).unwrap_or(0), heap(row.get(HEAPS[1])).unwrap_or(0)];
    let mut anims: Vec<String> = projects(row.get(ANIM_LIST));
    if !anims.iter().any(|a| a == POSES) {
        return Err(E::Msg(format!("soul model: {} does not load the figure poses", f.actor)));
    }
    if !anims.iter().any(|a| a == f.poses) {
        return Err(E::Msg(format!("soul model: {} does not load {}", f.actor, f.poses)));
    }
    for a in anims.iter_mut() {
        if a == f.poses {
            *a = pose_copy(f);
        }
    }
    Ok(Pose { project, fmdb, variations, anims, min, max, heaps, pose, below: f.below })
}

fn bone_base(b: &[u8], fska: &str, bone: &str) -> Res<(usize, usize)> {
    if b.get(0..4) != Some(b"FRES".as_slice()) {
        return Err(E::Format("soul model: the pose file is not a model resource"));
    }
    let mut f: usize = rd(b, FSKA_AT)? as usize;
    while b.get(f..f + 4) == Some(b"FSKA".as_slice()) {
        if text_at(b, rd(b, f + 0x08)? as usize)? == fska.as_bytes() {
            let bones: usize = rd(b, f + 0x28)? as usize;
            let n: usize = b.get(f + 0x4C..f + 0x4E).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).ok_or(E::Format("soul model: an animation header leaves the file"))?;
            for i in 0..n {
                let e: usize = bones + i * BONE_ANIM;
                if text_at(b, rd(b, e)? as usize)? == bone.as_bytes() {
                    return Ok((rd(b, e + 0x10)? as usize, e + 0x28));
                }
            }
            return Err(E::Msg(format!("soul model: {fska} does not hold {bone}")));
        }
        f += FSKA_SIZE;
    }
    Err(E::Msg(format!("soul model: no animation {fska}")))
}

fn u32_at(b: &[u8], at: usize) -> Res<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or(E::Format("soul model: a bone animation leaves the file"))
}

pub fn figure_anim_file(common: &[u8], poses: &[u8], p: &Pose, lift: f32, which: &[&str]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = anim(common, p.scale()?, lift, which)?;
    let (from, from_flags): (usize, usize) = bone_base(poses, &p.pose, SKL_ROOT)?;
    let pf: u32 = u32_at(poses, from_flags)?;
    if pf & BASE_ALL != BASE_ALL {
        return Err(E::Msg(format!("soul model: the {SKL_ROOT} pose of {} has no full base", p.pose)));
    }
    let vals: Vec<u8> = poses.get(from..from + 40).map(|s| s.to_vec()).ok_or(E::Format("soul model: the pose leaves the file"))?;
    let names: Vec<String> = root_bases(common)?.into_iter().map(|(n, _, _)| n).collect();
    for n in names {
        let (to, to_flags): (usize, usize) = bone_base(&b, &n, SKL_ROOT)?;
        let f: u32 = u32_at(&b, to_flags)?;
        if f & BASE_ALL != BASE_ALL || b.get(to_flags + 6).copied() != Some(0) {
            return Err(E::Msg(format!("soul model: the {SKL_ROOT} track of {n} moves, the game files differ")));
        }
        b[to..to + 40].copy_from_slice(&vals);
        b[to_flags..to_flags + 4].copy_from_slice(&((f & !POSE_BITS) | (pf & POSE_BITS)).to_le_bytes());
    }
    Ok(b)
}

fn swap_anims(list: &mut Vec<Node>, own: &str, extra: &[String]) -> Res<()> {
    let mut hit: bool = false;
    for e in list.iter_mut() {
        if e.get(PROJECT_ROW).and_then(Node::as_str) == Some(COMMON_ANIM) {
            e.set(PROJECT_ROW, Node::Str(own.to_string()));
            hit = true;
        }
    }
    if !hit {
        return Err(E::Msg(format!("soul model: the animation list lacks {COMMON_ANIM}")));
    }
    for a in extra {
        if !projects(Some(&Node::Arr(list.clone()))).contains(a) {
            let mut n: Node = Node::Map(Vec::new());
            n.set(PROJECT_ROW, Node::Str(a.clone()));
            list.push(n);
        }
    }
    Ok(())
}

pub struct Wear {
    pub info: &'static str,
    pub model: &'static str,
    pub token: bool,
}

pub const TOKEN_WEAR: Wear = Wear { info: TOKEN_INFO, model: TOKEN, token: true };

pub fn shelf_anims(list: &mut [Node]) -> bool {
    let mut hit: bool = false;
    for e in list.iter_mut() {
        let tag: Option<String> = FIGURES.iter().map(|f| f.tag).find(|t| e.get(PROJECT_ROW).and_then(Node::as_str) == Some(ground_anim(t).as_str())).map(str::to_string);
        if let Some(t) = tag {
            e.set(PROJECT_ROW, Node::Str(figure_anim(&t)));
            hit = true;
        }
    }
    hit
}

fn worn_anim(tag: &str, w: &Wear) -> String {
    if w.token {
        ground_anim(tag)
    } else {
        figure_anim(tag)
    }
}

pub fn dress_figure_pack(raw: &[u8], name: &str, tag: &str, p: &Pose, w: &Wear) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let a: String = actor_file(name);
    let e: &sarc::Entry = sarc::get(&es, &a).ok_or_else(|| E::Msg(format!("soul model: {name} has no actor parameter file")))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    let version: u16 = y.version;
    let c: &mut Node = y.root.get_mut("Components").ok_or_else(|| E::Msg(format!("soul model: {name} has no components")))?;
    if c.get(MODEL_REF).and_then(|v| v.as_str()) != Some(w.info) {
        return Err(E::Msg(format!("soul model: {name} does not wear the {} model", w.model)));
    }
    let src: String = w.info.trim_start_matches('?').to_string();
    let info: Vec<u8> = sarc::get(&es, &src).ok_or_else(|| E::Msg(format!("soul model: {name} lacks the {} model info", w.model)))?.data.clone();
    let mut iy: Byml = Byml::parse(&info)?;
    if !iy.root.set(PROJECT_ROW, Node::Str(p.project.clone())) || !iy.root.set("FmdbName", Node::Str(p.fmdb.clone())) || !iy.root.set(VARIATIONS, p.variations.clone()) {
        return Err(E::Msg(format!("soul model: the {} model info is not a map", w.model)));
    }
    c.set(MODEL_REF, Node::Str(format!("?{}", info_file(name))));
    if w.token && crate::pickup_pack::kit::parent_of(name).is_none() {
        c.set(AS_REF, Node::Str(TOKEN_AS.to_string()));
    }
    if w.token {
        c.set(ELINK_REF, Node::Str(format!("?{}", elink_file(name))));
    }
    let at: String = c.get(ANIM_REF).and_then(|v| v.as_str()).map(|v| v.trim_start_matches('?').to_string()).ok_or_else(|| E::Msg(format!("soul model: {name} names no animation list")))?;
    let mut ay: Byml = Byml::parse(&sarc::get(&es, &at).ok_or_else(|| E::Msg(format!("soul model: {name} lacks its animation list")))?.data)?;
    let list: &mut Vec<Node> = ay.root.get_mut(ANIM_LIST).and_then(|l| l.as_arr_mut()).ok_or_else(|| E::Msg(format!("soul model: the animation list of {name} is not a list")))?;
    swap_anims(list, &worn_anim(tag, w), &p.anims)?;
    put(&mut es, &info_file(name), iy.root, iy.version)?;
    if w.token {
        let mut el: Node = Node::Map(Vec::new());
        el.set("UserName", Node::Str(TOKEN.to_string()));
        put(&mut es, &elink_file(name), el, version)?;
    }
    put(&mut es, &at, ay.root, ay.version)?;
    sarc::set(&mut es, &a, y.write()?);
    sarc::write(&es)
}

pub fn dress_figure_row(raw: &[u8], name: &str, tag: &str, p: &Pose, w: &Wear) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let k: f32 = p.scale()?;
    let list: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("soul model: the actor table is not a row list"))?;
    let row: &mut Node = list.iter_mut().find(|x| rows::id(x) == Some(name)).ok_or_else(|| E::Msg(format!("soul model: {name} has no actor row")))?;
    if row.get("FmdbName").and_then(|v| v.as_str()) != Some(w.model) {
        return Err(E::Msg(format!("soul model: the actor row of {name} names another model")));
    }
    row.set(PROJECT_ROW, Node::Str(p.project.clone()));
    row.set("FmdbName", Node::Str(p.fmdb.clone()));
    for (key, v) in [("ModelAabbMin", p.min), ("ModelAabbMax", p.max)] {
        let mut m: Node = Node::Map(Vec::new());
        for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
            m.set(axis, Node::F32(v[i] * k));
        }
        row.set(key, m);
    }
    for (i, key) in HEAPS.iter().enumerate() {
        let have: u32 = heap(row.get(key)).unwrap_or(0);
        row.set(key, Node::U32(have.max(p.heaps[i])));
    }
    if let Some(l) = row.get_mut(ANIM_LIST).and_then(Node::as_arr_mut) {
        swap_anims(l, &worn_anim(tag, w), &p.anims)?;
    }
    if w.token {
        row.set(ELINK_ROW, Node::Str(TOKEN.to_string()));
    } else {
        row.remove(FMAB_ROW);
    }
    y.write()
}

pub fn report(done: &[(String, Look)]) -> String {
    let parts: Vec<String> = done.iter().map(|(n, l)| format!("{n} ({})", recipe(*l).id)).collect();
    format!("Boss souls on the ground, on shelves and on Gold Skulltulas wear their soul look (figure: a small figure of the boss from the hall of figures, otherwise the soul token): {}.", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfres;

    #[test]
    fn every_look_has_one_recipe_and_its_names_keep_their_length() {
        for l in [Look::Gold, Look::Crimson, Look::Blood, Look::Small] {
            assert_eq!(recipe(l).look, l);
            assert_eq!(by_id(recipe(l).id), Some(l));
        }
        for r in &RECIPES {
            if let Some(a) = albedo_of(r).unwrap() {
                assert_eq!(a.len(), ALBEDO.len());
                assert!(a.ends_with("_Alb"), "{a}");
            }
            if let Some(g) = glint_of(r).unwrap() {
                assert_eq!(g.len(), GLINT.len());
                assert!(g.ends_with("_Emc"), "{g}");
            }
            assert!(r.project == TOKEN || r.albedo.is_some(), "{}", r.id);
            assert_eq!(anim_project(r).is_some(), r.project != TOKEN, "{}", r.id);
        }
        assert!(swap(ALBEDO, ALBEDO_WORD, "Long").is_ok());
        assert!(swap(ALBEDO, ALBEDO_WORD, "Longer").is_err());
        assert!(swap(ALBEDO, "Silver", "Golden").is_err());
    }

    #[test]
    fn looks_name_every_boss_and_the_showroom_varies_them() {
        let d: BM<&'static str, Look> = looks(None).unwrap();
        assert_eq!(d.len(), crate::boss_souls::BOSSES.len());
        assert!(d.iter().all(|(t, l)| *l == if figure_of(t).is_some() { Look::Figure } else { DEFAULT }));
        let s: BM<&'static str, Look> = looks(Some("showroom")).unwrap();
        assert_eq!(s.get("Barinade"), Some(&Look::Blood));
        assert_eq!(s.get("Ganon"), Some(&DEFAULT));
        let distinct: std::collections::BTreeSet<Look> = s.values().copied().filter(|l| *l != Look::Figure).collect();
        assert_eq!(distinct.len(), RECIPES.len() - 1);
        assert!(looks(Some("blood")).unwrap().values().all(|l| *l == Look::Blood));
        assert!(looks(Some("pink")).is_err());
        assert_eq!(tag_of("Obj_Soul_Gohma"), Some("Gohma"));
        assert_eq!(tag_of("Obj_OOTRR_Soul_Ganon"), Some("Ganon"));
        assert_eq!(tag_of("Obj_OOTRR_Soul_Volvagia_GH"), Some("Volvagia"));
        assert_eq!(tag_of("Obj_OOTRR_Soul_Bongo_GS"), Some("Bongo"));
        assert_eq!(tag_of("Obj_OOTRR_Soul__GS"), None);
        assert_eq!(tag_of("Obj_Soul_Nobody"), None);
        assert_eq!(tag_of("Obj_Token_Gold"), None);
    }

    #[test]
    fn paint_maps_the_mean_to_the_colour_and_keeps_order() {
        let m: f32 = luma(lin([180, 140, 40]));
        let at: [u8; 3] = paint([180, 140, 40], CRIMSON, m);
        assert!(at[0].abs_diff(CRIMSON[0]) <= 2 && at[1].abs_diff(CRIMSON[1]) <= 2 && at[2].abs_diff(CRIMSON[2]) <= 2, "{at:?}");
        let dark: [u8; 3] = paint([60, 40, 10], CRIMSON, m);
        let light: [u8; 3] = paint([250, 230, 120], CRIMSON, m);
        assert!(dark[0] < at[0] && at[0] <= light[0]);
        assert!(light[1] < light[0]);
    }

    const ANIMS: &str = "Component/AnimationParam/Obj_Soul_Gohma.engine__component__AnimationParam.bgyml";

    const KIT_AS: &str = "?AS/Item_Common.root.asb";

    fn pack(model: &str) -> Vec<u8> {
        pack_named("Obj_Soul_Gohma", model)
    }

    fn pack_named(name: &str, model: &str) -> Vec<u8> {
        let mut c: Node = Node::Map(Vec::new());
        c.set(MODEL_REF, Node::Str(model.to_string()));
        c.set(AS_REF, Node::Str(KIT_AS.to_string()));
        c.set(ANIM_REF, Node::Str(format!("?{ANIMS}")));
        let pr = |n: &str| Node::Map(vec![(PROJECT_ROW.to_string(), Node::Str(n.to_string()))]);
        let mut an: Node = Node::Map(Vec::new());
        an.set(ANIM_LIST, Node::Arr(vec![pr(COMMON_ANIM), pr("Obj_Token_Gold_Animation")]));
        let mut a: Node = Node::Map(Vec::new());
        a.set("Components", c);
        let mut info: Node = Node::Map(Vec::new());
        info.set("FmdbName", Node::Str(TOKEN.to_string()));
        info.set(PROJECT_ROW, Node::Str(TOKEN.to_string()));
        let es: Vec<sarc::Entry> = vec![
            sarc::Entry { name: actor_file(name), data: Byml { root: a, version: 7, big: false }.write().unwrap() },
            sarc::Entry { name: TOKEN_INFO.trim_start_matches('?').to_string(), data: Byml { root: info, version: 7, big: false }.write().unwrap() },
            sarc::Entry { name: ANIMS.to_string(), data: Byml { root: an, version: 7, big: false }.write().unwrap() },
        ];
        sarc::write(&es).unwrap()
    }

    #[test]
    fn the_pack_points_at_its_own_model_info_and_effect_user() {
        let out: Vec<u8> = dress_pack(&pack(TOKEN_INFO), "Obj_Soul_Gohma", recipe(Look::Blood)).unwrap();
        let es: Vec<sarc::Entry> = sarc::parse(&out).unwrap();
        let a: Byml = Byml::parse(&sarc::get(&es, &actor_file("Obj_Soul_Gohma")).unwrap().data).unwrap();
        let c: &Node = a.root.get("Components").unwrap();
        assert_eq!(c.get(MODEL_REF).and_then(|v| v.as_str()), Some(format!("?{}", info_file("Obj_Soul_Gohma")).as_str()));
        assert_eq!(c.get(ELINK_REF).and_then(|v| v.as_str()), Some(format!("?{}", elink_file("Obj_Soul_Gohma")).as_str()));
        assert_eq!(c.get(AS_REF).and_then(|v| v.as_str()), Some(TOKEN_AS));
        let i: Byml = Byml::parse(&sarc::get(&es, &info_file("Obj_Soul_Gohma")).unwrap().data).unwrap();
        assert_eq!(i.root.get("FmdbName").and_then(|v| v.as_str()), Some(TOKEN));
        assert_eq!(i.root.get(PROJECT_ROW).and_then(|v| v.as_str()), Some("Obj_Token_SoulBlood"));
        let el: Byml = Byml::parse(&sarc::get(&es, &elink_file("Obj_Soul_Gohma")).unwrap().data).unwrap();
        assert_eq!(el.root.get("UserName").and_then(|v| v.as_str()), Some(TOKEN));
        assert!(sarc::get(&es, TOKEN_INFO.trim_start_matches('?')).is_some());
        let an: Byml = Byml::parse(&sarc::get(&es, ANIMS).unwrap().data).unwrap();
        let names: Vec<&str> = an.root.get(ANIM_LIST).and_then(|l| l.as_arr()).unwrap().iter().filter_map(|e| e.get(PROJECT_ROW).and_then(|v| v.as_str())).collect();
        assert_eq!(names, vec![anim_project(recipe(Look::Blood)).unwrap().as_str(), "Obj_Token_Gold_Animation"]);
        assert!(c.get("AIInfoRef").is_none());
        assert!(dress_pack(&pack("?Component/ModelInfo/Item_Dungeon_Compass.engine__component__ModelInfo.bgyml"), "Obj_Soul_Gohma", recipe(Look::Crimson)).is_err());
        assert!(dress_pack(&pack(TOKEN_INFO), "Obj_Soul_Morpha", recipe(Look::Crimson)).is_err());
    }

    #[test]
    fn a_skulltula_drop_keeps_its_own_motion_set() {
        for name in ["Obj_OOTRR_Soul_Volvagia_GH", "Obj_OOTRR_Soul_Volvagia_GS"] {
            let out: Vec<u8> = dress_pack(&pack_named(name, TOKEN_INFO), name, recipe(Look::Crimson)).unwrap();
            let es: Vec<sarc::Entry> = sarc::parse(&out).unwrap();
            let a: Byml = Byml::parse(&sarc::get(&es, &actor_file(name)).unwrap().data).unwrap();
            let c: &Node = a.root.get("Components").unwrap();
            assert_eq!(c.get(AS_REF).and_then(|v| v.as_str()), Some(KIT_AS), "{name}");
            assert_eq!(c.get(MODEL_REF).and_then(|v| v.as_str()), Some(format!("?{}", info_file(name)).as_str()), "{name}");
        }
        let out: Vec<u8> = dress_pack(&pack_named("Obj_OOTRR_Soul_Ganon", TOKEN_INFO), "Obj_OOTRR_Soul_Ganon", recipe(Look::Crimson)).unwrap();
        let a: Byml = Byml::parse(&sarc::get(&sarc::parse(&out).unwrap(), &actor_file("Obj_OOTRR_Soul_Ganon")).unwrap().data).unwrap();
        assert_eq!(a.root.get("Components").and_then(|c| c.get(AS_REF)).and_then(|v| v.as_str()), Some(TOKEN_AS));
    }

    #[test]
    fn the_row_takes_the_project_and_the_effect_user() {
        let mut r: Node = Node::Map(Vec::new());
        r.set(rows::ROW_ID, Node::Str("Obj_Soul_Gohma".to_string()));
        r.set("FmdbName", Node::Str(TOKEN.to_string()));
        r.set(PROJECT_ROW, Node::Str(TOKEN.to_string()));
        r.set("ModelAabbMax", Node::Map(vec![("X".to_string(), Node::F32(0.2))]));
        let mut other: Node = r.clone();
        other.set(rows::ROW_ID, Node::Str(TOKEN.to_string()));
        let raw: Vec<u8> = Byml { root: Node::Arr(vec![other.clone(), r]), version: 7, big: false }.write().unwrap();
        let out: Byml = Byml::parse(&dress_row(&raw, "Obj_Soul_Gohma", recipe(Look::Crimson)).unwrap()).unwrap();
        let list: &[Node] = out.root.as_arr().unwrap();
        assert_eq!(list[0], other);
        assert_eq!(list[1].get(PROJECT_ROW).and_then(|v| v.as_str()), Some("Obj_Token_SoulCrimson"));
        assert_eq!(list[1].get(ELINK_ROW).and_then(|v| v.as_str()), Some(TOKEN));
        assert_eq!(list[1].get("ModelAabbMax").and_then(|m| m.get("X")), Some(&Node::F32(0.2 * BIG)));
        assert_eq!(list[0].get("ModelAabbMax").and_then(|m| m.get("X")), Some(&Node::F32(0.2)));
        assert!(dress_row(&raw, "Obj_Soul_Bongo", recipe(Look::Crimson)).is_err());
    }

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Romfs::open(&p).ok()
    }

    #[test]
    fn every_recipe_builds_files_that_read_back_and_leave_the_token_alone() {
        let Some(mut rf) = real() else { return };
        let token: Vec<u8> = rf.read_zs(MODEL_FILE).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        for r in &RECIPES {
            let fs: Vec<File> = files(&mut rf, r).unwrap();
            if r.project == TOKEN {
                assert!(fs.is_empty());
                continue;
            }
            for f in &fs {
                assert_ne!(f.path, f.peer);
                assert!(rf.has(&f.path).ok() == Some(false), "{} is a game file", f.path);
                assert!(rst.get(&f.peer).is_some(), "{}", f.peer);
                assert_eq!(f.raw.len(), rf.read_zs(&f.peer).unwrap().len(), "{}", f.path);
            }
            let m: &File = fs.iter().find(|f| f.path == model_file(r.project)).unwrap();
            let ms: Vec<bfres::Mat> = bfres::mats(&m.raw).unwrap();
            assert_eq!(ms.len(), bfres::mats(&token).unwrap().len());
            let has = |n: &str| m.raw.windows(n.len()).any(|w| w == n.as_bytes());
            assert_eq!(has(ALBEDO), r.albedo.is_none(), "{}", r.id);
            assert_eq!(has(GLINT), r.glint.is_none(), "{}", r.id);
            let an: &File = fs.iter().find(|f| Some(f.path.clone()) == anim_project(r).map(|a| pose_file(&a))).unwrap();
            let common: Vec<u8> = rf.read_zs(&pose_file(COMMON_ANIM)).unwrap();
            let bases: Vec<(String, usize, usize)> = root_bases(&an.raw).unwrap();
            assert_eq!(bases, root_bases(&common).unwrap());
            for (name, at, fl) in &bases {
                let flags: u32 = u32::from_le_bytes(an.raw[*fl..fl + 4].try_into().unwrap());
                let was: u32 = u32::from_le_bytes(common[*fl..fl + 4].try_into().unwrap());
                assert_eq!(flags & SCALE_ONE, 0, "{name}");
                assert_eq!(flags & TRANSLATE_ZERO == 0, LIFTED.contains(&name.as_str()) || was & TRANSLATE_ZERO == 0, "{name}");
                assert_eq!(flags | SCALE_ONE | TRANSLATE_ZERO, was | SCALE_ONE | TRANSLATE_ZERO, "{name}");
                for i in 0..3 {
                    assert_eq!(f32_at(&an.raw, at + 4 * i).unwrap(), r.scale, "{name}");
                    assert_eq!(f32_at(&common, at + 4 * i).unwrap(), 1.0, "{name}");
                }
                let lift: f32 = f32_at(&an.raw, at + 32).unwrap() - f32_at(&common, at + 32).unwrap();
                assert_eq!(lift, if LIFTED.contains(&name.as_str()) { LIFT } else { 0.0 }, "{name}");
            }
            for name in [albedo_of(r).unwrap(), glint_of(r).unwrap()].into_iter().flatten() {
                assert!(has(&name), "{name}");
                let t: &File = fs.iter().find(|f| f.path == tex_file(&name)).unwrap();
                let tex: Vec<bntx::Tex> = bntx::parse(&t.raw).unwrap();
                assert!(tex.iter().all(|x| x.name == name), "{name}");
                let im: Img = surface::decode(&t.raw, &tex[0]).unwrap();
                let (mut red, mut n): (u64, u64) = (0, 0);
                for p in im.px.chunks_exact(4) {
                    n += 1;
                    if p[0] as u32 + 8 >= p[1] as u32 + p[2] as u32 / 2 {
                        red += 1;
                    }
                }
                assert!(red * 10 >= n * 9, "{name}: {red} of {n} pixels lean red");
            }
        }
        assert_eq!(rf.read_zs(MODEL_FILE).unwrap(), token);
    }

    #[test]
    fn the_token_pack_still_wears_its_own_model_and_sparkle() {
        let Some(mut rf) = real() else { return };
        let t: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let row: &Node = rows::find(&t, TOKEN).unwrap();
        assert_eq!(row.get(PROJECT_ROW).and_then(|v| v.as_str()), Some(TOKEN));
        assert_eq!(row.get(ELINK_ROW).and_then(|v| v.as_str()), Some(TOKEN));
        assert!(rf.has(&format!("{}.zs", TOKEN_AS.trim_start_matches('?'))).unwrap());
    }

    fn pose_of(rf: &mut Romfs, f: &Figure) -> Pose {
        let pack: Vec<u8> = rf.zs.decompress(&rf.read(&dict_pack(f.actor)).unwrap()).unwrap();
        let table: Vec<u8> = rf.zs.decompress(&rf.read(ACTOR_INFO).unwrap()).unwrap();
        read_pose(&pack, &table, f).unwrap()
    }

    #[test]
    fn every_figure_reads_its_boss_model_pose_and_size_from_the_hall() {
        let Some(mut rf) = real() else { return };
        assert_eq!(FIGURES.iter().map(|f| f.tag).collect::<Vec<&str>>(), crate::boss_souls::BOSSES.iter().map(|b| b.tag).collect::<Vec<&str>>());
        for f in &FIGURES {
            assert!(crate::boss_souls::of_tag(f.tag).is_some(), "{}", f.tag);
            let p: Pose = pose_of(&mut rf, f);
            assert!(rf.read(&format!("Model/{}.{}.bfres.zs", p.project, p.fmdb)).is_ok(), "{} model", f.tag);
            assert!(p.anims.iter().any(|a| *a == pose_copy(f)) && !p.anims.iter().any(|a| a == f.poses), "{} {:?}", f.tag, p.anims);
            let k: f32 = p.scale().unwrap();
            let big: f32 = (0..3).map(|i| (p.max[i] - p.min[i]) * k).fold(0.0, f32::max);
            assert!((big - FIGURE_SIZE).abs() < 1e-4, "{} {big}", f.tag);
            assert!(p.pose.starts_with(&p.project) || p.pose == "DictionaryPose" || p.project.contains("PhantomGanon") || p.project.contains("Ganondorf"), "{} {}", f.tag, p.pose);
            assert!(figure_anim(f.tag).len() <= 25);
        }
        let g: Pose = pose_of(&mut rf, &FIGURES[0]);
        assert_eq!((g.project.as_str(), g.fmdb.as_str(), g.pose.as_str()), ("Enemy_DungeonBoss_Gohma", "Enemy_DungeonBoss_Gohma", "Enemy_DungeonBoss_Gohma_EnemyDictionary"));
        assert!((g.scale().unwrap() - 0.075).abs() < 0.002, "{}", g.scale().unwrap());
    }

    #[test]
    fn the_figure_spin_takes_the_hall_pose_on_skl_root_and_changes_nothing_else() {
        let Some(mut rf) = real() else { return };
        let common: Vec<u8> = rf.zs.decompress(&rf.read(&pose_file(COMMON_ANIM)).unwrap()).unwrap();
        for f in &FIGURES {
            let poses: Vec<u8> = rf.zs.decompress(&rf.read(&pose_file(f.poses)).unwrap()).unwrap();
            let p: Pose = pose_of(&mut rf, f);
            let scaled: Vec<u8> = anim(&common, p.scale().unwrap(), 0.0, &SHELF_LIFTED).unwrap();
            let out: Vec<u8> = figure_anim_file(&common, &poses, &p, 0.0, &SHELF_LIFTED).unwrap();
            assert_eq!(out.len(), common.len());
            let (pb, pf): (usize, usize) = bone_base(&poses, &p.pose, SKL_ROOT).unwrap();
            let mut allowed: Vec<std::ops::Range<usize>> = Vec::new();
            for (n, _, _) in root_bases(&common).unwrap() {
                let (b, fl): (usize, usize) = bone_base(&out, &n, SKL_ROOT).unwrap();
                assert_eq!(out[b..b + 40], poses[pb..pb + 40], "{n}");
                assert_eq!(u32_at(&out, fl).unwrap() & POSE_BITS, u32_at(&poses, pf).unwrap() & POSE_BITS, "{n}");
                assert_eq!(u32_at(&out, fl).unwrap() & !POSE_BITS, u32_at(&scaled, fl).unwrap() & !POSE_BITS, "{n}");
                allowed.push(b..b + 40);
                allowed.push(fl..fl + 4);
            }
            for (i, (x, y)) in scaled.iter().zip(&out).enumerate() {
                if x != y {
                    assert!(allowed.iter().any(|r| r.contains(&i)), "{} byte {i:#x} changed", f.tag);
                }
            }
        }
    }

    #[test]
    fn a_shelf_figure_stands_on_the_board_in_every_clip_the_shop_plays_and_the_ground_file_is_untouched() {
        let Some(mut rf) = real() else { return };
        let common: Vec<u8> = rf.zs.decompress(&rf.read(&pose_file(COMMON_ANIM)).unwrap()).unwrap();
        for f in &FIGURES {
            let poses: Vec<u8> = rf.zs.decompress(&rf.read(&pose_file(f.poses)).unwrap()).unwrap();
            let p: Pose = pose_of(&mut rf, f);
            let shelf: Vec<u8> = figure_anim_file(&common, &poses, &p, 0.0, &SHELF_LIFTED).unwrap();
            let ground: Vec<u8> = figure_anim_file(&common, &poses, &p, p.ground_lift().unwrap(), &LIFTED).unwrap();
            let y = |b: &[u8], n: &str| -> (f32, u32) {
                let (_, at, fl): (String, usize, usize) = root_bases(b).unwrap().into_iter().find(|x| x.0 == n).unwrap();
                (f32_at(b, at + 32).unwrap(), u32_at(b, fl).unwrap() & TRANSLATE_ZERO)
            };
            let height = |b: &[u8], n: &str| -> f32 {
                let (v, z): (f32, u32) = y(b, n);
                if z == 0 { v } else { 0.0 }
            };
            for n in ["Rotate_Obj", "Rotate_Stoped", "Rotate_GetDemo"] {
                assert_eq!(y(&shelf, n), y(&common, n), "{} {n} keeps the game's own height and zero flag", f.tag);
            }
            assert_eq!(height(&shelf, "Rotate_Stoped"), 0.0, "{}", f.tag);
            assert_eq!(height(&shelf, "Rotate_GetDemo"), 0.0, "{}", f.tag);
            let demo: (f32, u32) = y(&ground, "Rotate_GetDemo");
            assert_eq!(demo, y(&common, "Rotate_GetDemo"), "{} the ground file keeps the game's own GetDemo", f.tag);
            assert_ne!(demo.1, 0, "{}", f.tag);
        }
    }

    fn tracks(b: &[u8], fska: &str) -> Vec<String> {
        let mut f: usize = rd(b, FSKA_AT).unwrap() as usize;
        while b.get(f..f + 4) == Some(b"FSKA".as_slice()) {
            if text_at(b, rd(b, f + 0x08).unwrap() as usize).unwrap() == fska.as_bytes() {
                let bones: usize = rd(b, f + 0x28).unwrap() as usize;
                let n: usize = u16::from_le_bytes([b[f + 0x4C], b[f + 0x4D]]) as usize;
                return (0..n).map(|i| String::from_utf8_lossy(text_at(b, rd(b, bones + i * BONE_ANIM).unwrap() as usize).unwrap()).to_string()).collect();
            }
            f += FSKA_SIZE;
        }
        panic!("no {fska}");
    }

    #[test]
    fn the_hall_pose_a_figure_wears_leaves_the_root_bone_to_the_spin() {
        let Some(mut rf) = real() else { return };
        let common: Vec<u8> = rf.read_zs(&pose_file(COMMON_ANIM)).unwrap();
        let spin: Vec<String> = tracks(&common, "Rotate_Obj");
        assert!(spin.contains(&ROOT_BONE.to_string()), "{spin:?}");
        let mut held: usize = 0;
        for f in &FIGURES {
            let p: Pose = pose_of(&mut rf, f);
            let raw: Vec<u8> = rf.read_zs(&pose_file(f.poses)).unwrap();
            if tracks(&raw, &p.pose).iter().any(|t| t == ROOT_BONE) {
                held += 1;
            }
            let fskb: Vec<&str> = p.variations.as_arr().unwrap().iter().filter_map(|x| x.get("Fmab").and_then(Node::as_str)).filter(|s| s.ends_with(".fskb")).collect();
            assert_eq!(fskb.len(), 1, "{}", f.tag);
            assert!(fskb[0].contains(&format!("/{}/output/", pose_copy(f))), "{} {}", f.tag, fskb[0]);
            assert!(p.variations.as_arr().unwrap().iter().filter_map(|x| x.get("Fmab").and_then(Node::as_str)).all(|s| !s.contains(&format!("/{}/output/", f.poses))), "{}", f.tag);
            let out: Vec<u8> = unroot(&raw).unwrap();
            assert_eq!(out.len(), raw.len());
            let had: Vec<String> = tracks(&raw, &p.pose);
            let has: Vec<String> = tracks(&out, &p.pose);
            assert!(!has.iter().any(|t| t == ROOT_BONE), "{}", f.tag);
            for (a, b) in had.iter().zip(&has) {
                assert!(a == b || (a == ROOT_BONE && *b == p.pose), "{} {a} {b}", f.tag);
            }
            assert_eq!(bone_base(&out, &p.pose, SKL_ROOT).unwrap(), bone_base(&raw, &p.pose, SKL_ROOT).unwrap());
        }
        eprintln!("hall poses that hold the Root bone still: {held} of {}", FIGURES.len());
        assert_eq!(held, FIGURES.len());
    }

    #[test]
    fn a_figure_soul_wears_the_boss_model_pose_and_scaled_spin_in_its_pack_and_row() {
        let Some(mut rf) = real() else { return };
        let f: &Figure = &FIGURES[0];
        let p: Pose = pose_of(&mut rf, f);
        let name: &str = "Obj_Soul_Gohma";
        let out: Vec<sarc::Entry> = sarc::parse(&dress_figure_pack(&pack(TOKEN_INFO), name, f.tag, &p, &TOKEN_WEAR).unwrap()).unwrap();
        let ac: Byml = Byml::parse(&sarc::get(&out, &actor_file(name)).unwrap().data).unwrap();
        let c: &Node = ac.root.get("Components").unwrap();
        assert_eq!(c.get(MODEL_REF).and_then(|v| v.as_str()), Some(format!("?{}", info_file(name)).as_str()));
        assert_eq!(c.get(AS_REF).and_then(|v| v.as_str()), Some(TOKEN_AS));
        let an: Byml = Byml::parse(&sarc::get(&out, ANIMS).unwrap().data).unwrap();
        let names: Vec<String> = projects(an.root.get(ANIM_LIST));
        assert_eq!(names[0], ground_anim(f.tag));
        assert!(names.contains(&pose_copy(f)) && !names.iter().any(|x| x == COMMON_ANIM), "{names:?}");
        assert!(sarc::get(&out, TOKEN_INFO.trim_start_matches('?')).is_some());
        assert!(dress_figure_pack(&pack("?Component/ModelInfo/Item_Dungeon_Compass.engine__component__ModelInfo.bgyml"), name, f.tag, &p, &TOKEN_WEAR).is_err());
        let info: Byml = Byml::parse(&sarc::get(&out, &info_file(name)).unwrap().data).unwrap();
        assert_eq!(info.root.get(PROJECT_ROW).and_then(Node::as_str), Some(p.project.as_str()));
        assert_eq!(info.root.get("FmdbName").and_then(Node::as_str), Some(p.fmdb.as_str()));
        assert_eq!(info.root.get(VARIATIONS), Some(&p.variations));
    }

    #[test]
    fn a_ground_figure_has_its_lowest_point_where_a_heart_piece_has_it() {
        let Some(mut rf) = real() else { return };
        let t: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let heart: [f32; 3] = xyz(rows::find(&t, "Obj_Heart_Piece").unwrap().get("ModelAabbMin")).unwrap();
        let common: Vec<u8> = rf.read_zs(&pose_file(COMMON_ANIM)).unwrap();
        let spin: usize = root_bases(&common).unwrap().into_iter().find(|b| b.0 == "Rotate_Obj").unwrap().1;
        let y: f32 = f32_at(&common, spin + 32).unwrap();
        assert!((y - SPIN_Y).abs() < 1e-4, "{y}");
        assert!((y + heart[1] - HEART_BOTTOM).abs() < 0.005, "{}", y + heart[1]);
        for f in &FIGURES {
            let p: Pose = pose_of(&mut rf, f);
            let low: f32 = p.min[1] * p.scale().unwrap();
            let bottom: f32 = y + p.ground_lift().unwrap() + low;
            eprintln!("{} lowest point: raised pickup was {:.3} m, now {bottom:.3} m", f.tag, 0.244 + y + LIFT + low);
            assert!((bottom - HEART_BOTTOM - f.below).abs() < 1e-4, "{} {bottom}", f.tag);
        }
    }

    #[test]
    fn a_figure_whose_posed_mesh_leaves_its_box_is_raised_by_what_was_measured() {
        let Some(mut rf) = real() else { return };
        let measured: [(&str, f32); 5] = [("Gohma", -0.146), ("Phantom", -0.159), ("Bongo", -0.062), ("Twinrova", -0.347), ("Ganon", -0.182)];
        for f in &FIGURES {
            let p: Pose = pose_of(&mut rf, f);
            let boxed: f32 = HEART_BOTTOM - SPIN_Y - p.min[1] * p.scale().unwrap();
            let raised: f32 = p.ground_lift().unwrap() - boxed;
            match measured.iter().find(|m| m.0 == f.tag) {
                Some(m) => assert!((m.1 + raised - HEART_BOTTOM).abs() < 0.001, "{} {raised}", f.tag),
                None => assert!(raised.abs() < 1e-4, "{} {raised}", f.tag),
            }
        }
    }

    #[test]
    fn a_shelf_keeps_the_figure_spin_and_not_the_ground_one() {
        let row = |n: String| Node::Map(vec![(PROJECT_ROW.to_string(), Node::Str(n))]);
        let mut l: Vec<Node> = vec![row(ground_anim("Morpha")), row(POSES.to_string())];
        assert!(shelf_anims(&mut l));
        assert_eq!(projects(Some(&Node::Arr(l.clone()))), vec![figure_anim("Morpha"), POSES.to_string()]);
        assert!(!shelf_anims(&mut l));
    }

    #[test]
    fn a_figure_row_is_the_boss_model_at_pickup_size_with_the_pose_projects() {
        let Some(mut rf) = real() else { return };
        let f: &Figure = &FIGURES[0];
        let p: Pose = pose_of(&mut rf, f);
        let table: Vec<u8> = rf.zs.decompress(&rf.read(ACTOR_INFO).unwrap()).unwrap();
        let mut y: Byml = Byml::parse(&table).unwrap();
        let mut row: Node = y.root.as_arr().unwrap().iter().find(|x| rows::id(x) == Some(TOKEN)).cloned().unwrap();
        row.set("__RowId", Node::Str("Obj_Soul_Gohma".to_string()));
        y.root.as_arr_mut().unwrap().push(row);
        let raw: Vec<u8> = y.write().unwrap();
        let out: Byml = Byml::parse(&dress_figure_row(&raw, "Obj_Soul_Gohma", f.tag, &p, &TOKEN_WEAR).unwrap()).unwrap();
        let r: &Node = out.root.as_arr().unwrap().iter().find(|x| rows::id(x) == Some("Obj_Soul_Gohma")).unwrap();
        assert_eq!(r.get("FmdbName").and_then(Node::as_str), Some("Enemy_DungeonBoss_Gohma"));
        let mx: [f32; 3] = xyz(r.get("ModelAabbMax")).unwrap();
        let mn: [f32; 3] = xyz(r.get("ModelAabbMin")).unwrap();
        let big: f32 = (0..3).map(|i| mx[i] - mn[i]).fold(0.0, f32::max);
        assert!((big - FIGURE_SIZE).abs() < 1e-4, "{big}");
        let ps: Vec<String> = projects(r.get(ANIM_LIST));
        assert!(ps.contains(&ground_anim(f.tag)) && ps.contains(&pose_copy(f)) && !ps.iter().any(|x| x == COMMON_ANIM), "{ps:?}");
        assert!(heap(r.get(HEAPS[0])).unwrap() >= p.heaps[0]);
        let other: &Node = out.root.as_arr().unwrap().iter().find(|x| rows::id(x) == Some(TOKEN)).unwrap();
        assert_eq!(other.get("FmdbName").and_then(Node::as_str), Some(TOKEN));
    }
}
