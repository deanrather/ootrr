use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::PathBuf as PB;

use crate::ap::saved;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{idx16, Bf, Cont, Entry as FlowEntry, Flow, Kind as Ev, Val};
use crate::byml::{Byml, Node};
use crate::dungeon_credit::{action_slot, push, set_bool, sound, talk, DROP, HOLDER, SET, TALK, TALKER};
use crate::dungeon_grant::{merge, OURS, ROOT_ENTRY};
use crate::dungeon_text::{place_label, FILE, FILE_ID, PLACES};
use crate::error::{Error as E, Res};
use crate::flags_build::LIST_PATH;
use crate::flow_locations::dict_id;
use crate::hints::languages;
use crate::key_colors::actor::{renamed, PROJECT};
use crate::key_colors::look::{mean, metal, model_file};
use crate::modpack::Pack;
use crate::msbt::{self, Msbt, Tok};
use crate::npc_hints::layout;
use crate::pickup_pack::actor::MODEL_REF;
use crate::pickup_pack::closure::{actor_file, local, COMPONENTS};
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO, ROW_ID};
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::placement::hash_of;
use crate::progressive::{add_rows, Size, ANALYZED_TABLE, BIG_FLOW, SETTING_TABLE, SMALL_FLOW};
use crate::progressive_compasses::{all_flags, area_of_item, area_of_tag, AreaCompass, AREAS};
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::slice::dungeon_items::MAP_DUNGEONS;
use crate::slice::edit::Edited;
use crate::slice::support::{Keep, Plan};
use crate::song_models::{rename, tex_file};
use crate::staging::{grow_out, Out};
use crate::tex::repaint::repaint;
use crate::triforce_look::POUCH_MSG;
use crate::zs;

pub const ACTOR: &str = "OOTRR_CompassGold";
pub const SRC_ACTOR: &str = "Item_Dungeon_Compass";
pub const SRC_TEX: &str = "Mt_Item_Dungeon_Compass_Alb";
pub const NEW_TEX: &str = "Mt_Item_Ootrr_CompassGd_Alb";
pub const ENTRY_PREFIX: &str = "Success_AreaCompass_";
const GOLD: [u8; 3] = [245, 200, 58];
const NAME: &str = "Gold Compass";
const GET_MSG: &str = "You found a Gold Compass!";
const CAPTION: &str = "The compass fades if the treasure is not yet obtainable.";
const DUNGEON_TAIL: &str = "Check your Map to see whether treasure awaits you there now.";
const AREA_TAIL: &str = "Check your Map to see whether treasure awaits you across those lands.";

fn found(place: &str, tail: &str) -> String {
    format!("You found the Gold Compass for {place}! {tail}")
}

fn with_caption(line: &str) -> String {
    layout(&format!("{line}|{CAPTION}"), "")
}

pub fn caption() -> String {
    layout(CAPTION, "")
}

pub fn area_line(a: &AreaCompass) -> String {
    layout(&found(a.place, AREA_TAIL), "")
}

pub fn dungeon_line(place: &str) -> String {
    layout(&found(place, DUNGEON_TAIL), "")
}

pub fn stage_house_pickups(rf: &mut Romfs, work: &std::path::Path, outs: &mut Vec<Out>, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    let xs: [f32; 4] = [-45.7, -45.1, -44.5, -43.9];
    let zs: [f32; 4] = [14.1, 14.65, 15.2, 15.75];
    let y: f32 = 118.42;
    let packs: Vec<(crate::dungeon_packs::Pack, String)> = crate::dungeon_packs::house_compass_packs();
    for map in [
        "Banc/KokiriForest/KokiriForest_Child_Dynamic.bcett.byml.zs",
        "Banc/KokiriForest/KokiriForest_Adult_Dynamic.bcett.byml.zs",
    ] {
        crate::staging::edit_staged(rf, outs, work, map, false, |raw: &[u8]| {
            let mut b: Byml = Byml::parse(raw)?;
            let actors: &mut Vec<Node> = b.root.get_mut("Actors").and_then(Node::as_arr_mut).ok_or(E::Format("compass gold: KokiriForest map has no Actors"))?;
            for (idx, (pack, flag)) in packs.iter().enumerate() {
                let x: f32 = xs[idx % 4];
                let z: f32 = zs[idx / 4];
                let gyaml: String = pack.name();
                let h_hi: u64 = u64::from(crate::murmur::murmur3_32(format!("ootrr_house_compass_{map}_{gyaml}").as_bytes(), 0));
                let h_lo: u64 = u64::from(crate::murmur::murmur3_32(format!("ootrr_house_compass_lo_{map}_{gyaml}").as_bytes(), 1));
                let h: u64 = (h_hi << 32) | h_lo;
                let srt: u32 = crate::murmur::murmur3_32(format!("ootrr_house_compass_srt_{map}_{gyaml}").as_bytes(), 0);
                let presence: Node = Node::Map(vec![
                    ("FlagName".to_string(), Node::Str(flag.clone())),
                    ("IsCheckLazy".to_string(), Node::Bool(false)),
                    ("IsNegation".to_string(), Node::Bool(true)),
                ]);
                let actor: Node = Node::Map(vec![
                    ("Gyaml".to_string(), Node::Str(gyaml.clone())),
                    ("Hash".to_string(), Node::U64(h)),
                    ("Name".to_string(), Node::Str(format!("OotrrHouse_{gyaml}"))),
                    ("Presence".to_string(), presence),
                    ("SRTHash".to_string(), Node::U32(srt)),
                    ("Translate".to_string(), Node::Arr(vec![Node::F32(x), Node::F32(y), Node::F32(z)])),
                ]);
                actors.push(actor);
            }
            b.write()
        })?;
    }
    Ok(())
}

pub fn shape(shown: &str) -> &str {
    if shown == ACTOR { SRC_ACTOR } else { shown }
}

pub fn sources() -> Vec<String> {
    vec![model_file(SRC_ACTOR, SRC_ACTOR), tex_file(SRC_TEX), pack_of(SRC_ACTOR)]
}

pub fn gold_label(dungeon: &str) -> String {
    format!("{OURS}CompassGold_{dungeon}")
}

pub fn gold_message_id(dungeon: &str) -> String {
    format!("{FILE_ID}:{}", gold_label(dungeon))
}

pub fn area_label(tag: &str) -> String {
    format!("{OURS}AreaCompass_{tag}")
}

pub fn area_message_id(tag: &str) -> String {
    format!("{FILE_ID}:{}", area_label(tag))
}

pub fn area_entry_name(tag: &str) -> String {
    format!("{ENTRY_PREFIX}{tag}")
}

pub fn area_event_name(tag: &str, size: Size) -> String {
    let s: &str = match size {
        Size::Small => "Small",
        Size::Big => "Big",
    };
    format!("{OURS}AreaCompass_{tag}_{s}")
}

fn info_path(name: &str) -> String {
    format!("Component/ModelInfo/{name}.engine__component__ModelInfo.bgyml")
}

pub fn build_model(src: &[u8]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = src.to_vec();
    match rename(&mut b, SRC_TEX, NEW_TEX)? {
        0 => Err(E::Msg(format!("progressive compasses: {SRC_ACTOR} model does not name {SRC_TEX}"))),
        _ => Ok(b),
    }
}

pub fn build_tex(src: &[u8]) -> Res<Vec<u8>> {
    let m: f32 = mean(src)?;
    let mut b: Vec<u8> = src.to_vec();
    let _: crate::tex::repaint::Count = repaint(&mut b, &|px: [u8; 3]| metal(px, GOLD, m))?;
    let _: usize = rename(&mut b, SRC_TEX, NEW_TEX)?;
    Ok(b)
}

pub fn build_pack(rf: &mut Romfs) -> Res<Vec<Entry>> {
    let src: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(SRC_ACTOR))?)?;
    let mut es: Vec<Entry> = renamed(&src, SRC_ACTOR, ACTOR)?;
    let mi_src: &Entry = sarc::get(&src, &info_path(SRC_ACTOR)).ok_or_else(|| E::Msg(format!("progressive compasses: {SRC_ACTOR} pack has no model info")))?;
    let mut mi: Byml = Byml::parse(&mi_src.data)?;
    mi.root.set(PROJECT, Node::Str(ACTOR.to_string()));
    let mi_name: String = info_path(ACTOR);
    let ap_name: String = actor_file(ACTOR);
    let ap_raw: Vec<u8> = sarc::get(&es, &ap_name).ok_or_else(|| E::Msg(format!("progressive compasses: {ACTOR} pack has no actor param")))?.data.clone();
    let mut ap: Byml = Byml::parse(&ap_raw)?;
    let comps: &mut Node = ap.root.get_mut(COMPONENTS).ok_or(E::Format("progressive compasses: actor param has no Components"))?;
    comps.set(MODEL_REF, Node::Str(local(&mi_name)));
    sarc::set(&mut es, &ap_name, ap.write()?);
    sarc::set(&mut es, &mi_name, mi.write()?);
    Ok(es)
}

fn clone_row(y: &mut Byml, set_project: bool) -> Res<()> {
    if rows::find(y, ACTOR).is_some() {
        return Ok(());
    }
    let mut r: Node = rows::find(y, SRC_ACTOR).ok_or_else(|| E::Msg(format!("progressive compasses: table has no {SRC_ACTOR}")))?.clone();
    r.set(ROW_ID, Node::Str(ACTOR.to_string()));
    if set_project && r.get(PROJECT).is_some() {
        r.set(PROJECT, Node::Str(ACTOR.to_string()));
    }
    let _: usize = rows::insert(y, r)?;
    Ok(())
}

fn current(rf: &mut Romfs, root: &PB, p: &str) -> Res<(Vec<u8>, Option<u32>)> {
    let f: PB = p.split('/').fold(root.clone(), |a, s| a.join(s));
    let z: Vec<u8> = match std::fs::read(&f) {
        Ok(b) => b,
        Err(_) => rf.read(p)?,
    };
    let id: Option<u32> = dict_id(&z);
    Ok((rf.zs.decompress(&z)?, id))
}

fn edited(rf: &mut Romfs, root: &PB, p: &str, f: impl FnOnce(&[u8]) -> Res<Vec<u8>>) -> Res<Out> {
    let (raw, id): (Vec<u8>, Option<u32>) = current(rf, root, p)?;
    let out: Vec<u8> = f(&raw)?;
    Ok(Out { path: p.to_string(), old: raw.len(), new: out.len(), z: zs::compress_raw(&out, id)? })
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, on: bool) -> Res<usize> {
    if !on {
        return Ok(0);
    }
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let Some(t) = rst.as_mut() else {
        return Ok(0);
    };
    let root: PB = pk.work.join("romfs");
    let mut outs: Vec<Out> = Vec::new();
    let mut sizes: Vec<(String, u32)> = Vec::new();
    let src_mpath: String = model_file(SRC_ACTOR, SRC_ACTOR);
    let new_mpath: String = model_file(ACTOR, SRC_ACTOR);
    let mz: Vec<u8> = rf.read(&src_mpath)?;
    let mraw: Vec<u8> = build_model(&rf.zs.decompress(&mz)?)?;
    let msz: u32 = t.get(&src_mpath).ok_or_else(|| E::Msg(format!("progressive compasses: {src_mpath} has no size entry")))?;
    sizes.push((new_mpath.clone(), msz.max(mraw.len() as u32)));
    outs.push(Out { path: new_mpath, old: 0, new: mraw.len(), z: zs::compress_raw(&mraw, dict_id(&mz))? });
    let src_tpath: String = tex_file(SRC_TEX);
    let new_tpath: String = tex_file(NEW_TEX);
    let tz: Vec<u8> = rf.read(&src_tpath)?;
    let traw: Vec<u8> = build_tex(&rf.zs.decompress(&tz)?)?;
    let tsz: u32 = t.get(&src_tpath).ok_or_else(|| E::Msg(format!("progressive compasses: {src_tpath} has no size entry")))?;
    sizes.push((new_tpath.clone(), tsz.max(traw.len() as u32)));
    outs.push(Out { path: new_tpath, old: 0, new: traw.len(), z: zs::compress_raw(&traw, dict_id(&tz))? });
    let es: Vec<Entry> = build_pack(rf)?;
    let src_pack_z: Vec<u8> = rf.read(&pack_of(SRC_ACTOR))?;
    let src_pack_raw: Vec<u8> = rf.zs.decompress(&src_pack_z)?;
    let near: Vec<(String, usize)> = sarc::parse(&src_pack_raw)?.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let pack_raw: Vec<u8> = sarc::write(&es)?;
    for e in es.iter().filter(|e| e.name.contains(ACTOR)) {
        sizes.push((e.name.clone(), file_size(t, &near, &e.name, e.data.len())?));
    }
    let pp: String = pack_of(ACTOR);
    sizes.push((pp.clone(), pack_size(pack_raw.len())?));
    outs.push(Out { path: pp, old: 0, new: pack_raw.len(), z: zs::compress_raw(&pack_raw, dict_id(&src_pack_z))? });
    outs.push(edited(rf, &root, ACTOR_INFO, |raw: &[u8]| {
        let mut y: Byml = Byml::parse(raw)?;
        clone_row(&mut y, true)?;
        y.write()
    })?);
    outs.push(edited(rf, &root, GAME_ACTOR_INFO, |raw: &[u8]| {
        let mut y: Byml = Byml::parse(raw)?;
        clone_row(&mut y, false)?;
        y.write()
    })?);
    outs.push(edited(rf, &root, POUCH_INFO, |raw: &[u8]| {
        let mut y: Byml = Byml::parse(raw)?;
        clone_row(&mut y, false)?;
        y.write()
    })?);
    let n: usize = outs.len();
    for o in outs {
        pk.write_romfs(&o.path, &o.z)?;
        if o.old > 0 {
            let _: usize = grow_out(rf, t, &o)?;
        }
    }
    for (p, s) in sizes {
        t.set_size(&p, s)?;
    }
    Ok(n)
}

pub fn stage_flags(rf: &mut Romfs, more: &mut Vec<Out>, p: &Plan) -> Res<()> {
    if !p.compasses {
        return Ok(());
    }
    let default: bool = p.keys.map == Keep::Start;
    let pairs: Vec<(String, bool)> = all_flags().into_iter().map(|s| (s, default)).collect();
    merge(rf, more, LIST_PATH, |raw: &[u8]| {
        let mut y: Byml = Byml::parse(raw)?;
        let _: usize = saved::add_bools_with(&mut y, &pairs)?;
        y.write()
    })
}

fn msbt_of(es: &[Entry], n: &str) -> Res<Msbt> {
    let e: &Entry = sarc::get(es, n).ok_or_else(|| E::Msg(format!("progressive compasses: language archive has no {n}")))?;
    msbt::parse(&e.data)
}

pub fn text_file(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let places: Msbt = msbt_of(&es, PLACES)?;
    let mut get: Msbt = msbt_of(&es, FILE)?;
    for d in MAP_DUNGEONS {
        let place: Vec<Tok> = crate::dungeon_text::name(&places, place_label(d))?;
        get.put_markup(&gold_label(d), &with_caption(&found(&msbt::to_markup(&place), DUNGEON_TAIL)))?;
    }
    for a in &AREAS {
        get.put_markup(&area_label(a.tag), &with_caption(&found(a.place, AREA_TAIL)))?;
    }
    sarc::set(&mut es, FILE, get.write()?);
    let mut pouch: Msbt = msbt_of(&es, POUCH_MSG)?;
    pouch.put_markup(&format!("{ACTOR}_Name"), NAME)?;
    pouch.put_markup(&format!("{ACTOR}_GetMessage"), GET_MSG)?;
    pouch.put_markup(&format!("{ACTOR}_GetCaption"), &caption())?;
    pouch.put_markup(&format!("{ACTOR}_Caption"), &caption())?;
    sarc::set(&mut es, POUCH_MSG, pouch.write()?);
    sarc::write(&es)
}

pub fn stage_text(rf: &mut Romfs, more: &mut Vec<Out>, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    for l in languages(rf)? {
        merge(rf, more, &l, text_file)?;
    }
    Ok(())
}

pub fn grants(d: &Data, seed: &SeedFile) -> Res<BM<u64, &'static str>> {
    let mut out: BM<u64, &'static str> = BM::new();
    for (loc, item) in &seed.placements {
        let Some(a) = area_of_item(item) else {
            continue;
        };
        let Some(c) = d.cat.by_name(loc) else {
            continue;
        };
        if c.kind != "chest" {
            continue;
        }
        for x in &c.refs {
            out.insert(x.hash, a.tag);
        }
    }
    Ok(out)
}

fn text<'a>(n: &'a Node, k: &str) -> &'a str {
    n.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

pub fn mark(y: &mut Byml, g: &BM<u64, &'static str>, used: &mut BS<&'static str>, hit: &mut BS<u64>) -> Res<usize> {
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return Ok(0);
    };
    let mut n: usize = 0;
    for a in list.iter_mut() {
        let Some((h, tag)) = hash_of(a).and_then(|h| g.get(&h).map(|t| (h, *t))) else {
            continue;
        };
        let size: Size = Size::of_gyaml(text(a, "Gyaml"));
        let Some(dy) = a.get_mut("Dynamic").filter(|d| d.get(DROP).is_some()) else {
            continue;
        };
        let got: &str = text(dy, DROP);
        if got != ACTOR {
            return Err(E::Msg(format!("progressive compasses: chest {h} holds {got} where {ACTOR} was expected")));
        }
        dy.set("GetEventName", Node::Str(area_event_name(tag, size)));
        used.insert(tag);
        hit.insert(h);
        n += 1;
    }
    Ok(n)
}

pub fn apply(file: &str, raw: &[u8], prev: Option<Edited>, g: &BM<u64, &'static str>, used: &mut BS<&'static str>, hit: &mut BS<u64>) -> Res<Option<Edited>> {
    if g.is_empty() {
        return Ok(prev);
    }
    let mut y: Byml = match &prev {
        Some(e) => Byml::parse(&e.bytes)?,
        None => Byml::parse(raw)?,
    };
    if mark(&mut y, g, used, hit)? == 0 {
        return Ok(prev);
    }
    let bytes: Vec<u8> = y.write()?;
    Ok(Some(match prev {
        Some(mut e) => {
            e.bytes = bytes;
            e
        }
        None => Edited { file: file.to_string(), old_len: raw.len(), bytes, hits: Vec::new(), used: Vec::new(), hearts: Vec::new(), wraps: Vec::new(), touched: Vec::new() },
    }))
}

pub fn all_found(g: &BM<u64, &'static str>, hit: &BS<u64>) -> Res<()> {
    match g.keys().find(|h| !hit.contains(h)) {
        Some(h) => Err(E::Msg(format!("chest {h} that holds a regional Compass was not found in the scenes, the game files differ"))),
        None => Ok(()),
    }
}

fn give(next: u16, actor: &str) -> Ev {
    let c: Cont = Cont {
        items: vec![
            ("ContentName".to_string(), Val::Str(actor.to_string())),
            ("IsMiniGame".to_string(), Val::Bool(0)),
        ],
    };
    Ev::Sub { next, params: Some(c), flow: String::new(), entry: ROOT_ENTRY.to_string() }
}

pub fn credit(f: &mut Flow, a: &AreaCompass) -> Res<()> {
    let name: String = area_entry_name(a.tag);
    if f.entries.iter().any(|e| e.name == name) {
        return Ok(());
    }
    let pad: u16 = f
        .entries
        .iter()
        .find(|e| e.name == ROOT_ENTRY)
        .map(|e| e.pad)
        .ok_or(E::Format("progressive compasses: chest flow has no Success_ entry"))?;
    let (h, set): (u16, u16) = action_slot(f, HOLDER, SET)?;
    let (t, say): (u16, u16) = action_slot(f, TALKER, TALK)?;
    let at: u16 = idx16(f.events.len())?;
    push(f, Ev::Action { next: at + 1, actor: h, act: set, params: Some(set_bool(a.flag.to_string())) })?;
    push(f, give(at + 2, ACTOR))?;
    push(f, Ev::Action { next: NONE, actor: t, act: say, params: Some(talk(area_message_id(a.tag))) })?;
    f.entries.push(FlowEntry { name, subs: vec![at + 1], vars: Vec::new(), main: at, pad });
    Ok(())
}

fn flow_file(raw: &[u8], used: &BS<&'static str>) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("progressive compasses: chest flow file has no flow"))?;
    for tag in used {
        let a: &AreaCompass = area_of_tag(tag).ok_or_else(|| E::Msg(format!("progressive compasses: unknown area tag {tag}")))?;
        credit(f, a)?;
    }
    if let Some(m) = sound(f).first() {
        return Err(E::Msg(format!("progressive compasses: chest flow broken after area compass entries, {m}")));
    }
    b.write_checked()
}

pub fn stage_chests(rf: &mut Romfs, outs: &mut Vec<Out>, used: &BS<&'static str>) -> Res<()> {
    if used.is_empty() {
        return Ok(());
    }
    merge(rf, outs, BIG_FLOW, |raw: &[u8]| flow_file(raw, used))?;
    merge(rf, outs, SMALL_FLOW, |raw: &[u8]| flow_file(raw, used))?;
    for table in [SETTING_TABLE, ANALYZED_TABLE] {
        let analyzed: bool = table == ANALYZED_TABLE;
        merge(rf, outs, table, |raw: &[u8]| {
            let mut y: Byml = Byml::parse(raw)?;
            for size in [Size::Small, Size::Big] {
                let rows: Vec<(String, Option<String>)> =
                    used.iter().map(|t| (area_event_name(t, size), if analyzed { None } else { Some(area_entry_name(t)) })).collect();
                add_rows(&mut y, size.template(), &rows)?;
            }
            y.write()
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn real() -> Option<PathBuf> {
        let r: String = std::env::var("OOTRR_ROMFS").ok()?;
        let p: PathBuf = PathBuf::from(r);
        p.exists().then_some(p)
    }

    #[test]
    fn gold_compass_pack_clones_cleanly_without_touching_vanilla() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let msrc: Vec<u8> = rf.read_zs(&model_file(SRC_ACTOR, SRC_ACTOR)).unwrap();
        let mnew: Vec<u8> = build_model(&msrc).unwrap();
        assert_eq!(mnew.len(), msrc.len());
        assert!(mnew.windows(NEW_TEX.len()).any(|w| w == NEW_TEX.as_bytes()));
        assert!(!mnew.windows(SRC_TEX.len()).any(|w| w == SRC_TEX.as_bytes()));
        let tsrc: Vec<u8> = rf.read_zs(&tex_file(SRC_TEX)).unwrap();
        let tnew: Vec<u8> = build_tex(&tsrc).unwrap();
        assert_eq!(tnew.len(), tsrc.len());
        assert_ne!(tnew, tsrc);
        let es: Vec<Entry> = build_pack(&mut rf).unwrap();
        assert!(sarc::get(&es, &actor_file(ACTOR)).is_some());
        assert!(sarc::get(&es, &info_path(ACTOR)).is_some());
        assert!(sarc::get(&es, &actor_file(SRC_ACTOR)).is_none());
    }

    fn boxes(m: &Msbt, label: &str) -> Vec<String> {
        let t: String = msbt::to_markup(&m.text(label).unwrap());
        let out: Vec<String> = t.split(crate::npc_hints::PAGE).map(|p| p.to_string()).collect();
        for p in &out {
            let lines: Vec<&str> = p.split('\n').collect();
            assert!(lines.len() <= crate::npc_hints::LINES && lines.iter().all(|l| crate::npc_hints::visible(l) <= crate::npc_hints::WIDTH), "{label}: {p}");
        }
        out.iter().map(|p| p.replace('\n', " ")).collect()
    }

    #[test]
    fn feat_real_romfs_every_gold_compass_message_fits_two_boxes_with_the_agreed_words() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let l: String = languages(&mut rf).unwrap().into_iter().find(|l| l.contains("USen")).unwrap();
        let raw: Vec<u8> = rf.read_zs(&l).unwrap();
        let es: Vec<Entry> = sarc::parse(&text_file(&raw).unwrap()).unwrap();
        let places: Msbt = msbt_of(&es, PLACES).unwrap();
        let get: Msbt = msbt_of(&es, FILE).unwrap();
        for d in MAP_DUNGEONS {
            let place: String = msbt::to_markup(&places.text(place_label(d)).unwrap());
            let want: String = format!("You found the Gold Compass for {place}! Check your Map to see whether treasure awaits you there now.");
            assert_eq!(boxes(&get, &gold_label(d)), [want, CAPTION.to_string()], "{d}");
        }
        for a in &AREAS {
            let want: String = format!("You found the Gold Compass for {}! Check your Map to see whether treasure awaits you across those lands.", a.place);
            assert_eq!(boxes(&get, &area_label(a.tag)), [want, CAPTION.to_string()], "{}", a.tag);
        }
        let pouch: Msbt = msbt_of(&es, POUCH_MSG).unwrap();
        assert_eq!(boxes(&pouch, &format!("{ACTOR}_GetCaption")), [CAPTION]);
        let packs: BS<crate::dungeon_packs::Pack> = AREAS.iter().map(|a| crate::dungeon_packs::Pack { kind: crate::dungeon_packs::Kind::AreaCompass, dungeon: a.tag }).collect();
        let sold: Vec<Entry> = sarc::parse(&crate::dungeon_packs::text_file(&raw, &packs, true, None).unwrap()).unwrap();
        let names: Msbt = msbt_of(&sold, POUCH_MSG).unwrap();
        for p in &packs {
            assert!(boxes(&names, &format!("{}_GetMessage", p.name()))[0].starts_with("You found the Gold Compass for "));
            for label in [format!("{}_GetCaption", p.name()), crate::shelf::text::caption(&p.name())] {
                assert_eq!(boxes(&names, &label), [CAPTION], "{label}");
            }
        }
    }

    #[test]
    fn progressive_and_regional_chest_and_get_flows_parse_and_remain_sound() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let raw_small: Vec<u8> = rf.read_zs(SMALL_FLOW).unwrap();
        let mut bf: Bf = Bf::parse(&raw_small).unwrap();
        let f: &mut Flow = bf.flows.first_mut().unwrap();
        let used: BS<(crate::dungeon_grant::Kind, &'static str)> = BS::from([(crate::dungeon_grant::Kind::Compass, "InsideTheDekuTree")]);
        crate::dungeon_grant::edit_flow_with(f, &[], &used, true).unwrap();
        credit(f, &AREAS[0]).unwrap();
        assert!(sound(f).is_empty());
        assert!(bf.write_checked().is_ok());
        let raw_shop: Vec<u8> = rf.read_zs(crate::dungeon_packs::SHOP_FLOW).unwrap();
        let packs: BS<crate::dungeon_packs::Pack> = BS::from([
            crate::dungeon_packs::Pack { kind: crate::dungeon_packs::Kind::Compass, dungeon: "InsideTheDekuTree" },
            crate::dungeon_packs::Pack { kind: crate::dungeon_packs::Kind::AreaCompass, dungeon: "Forest" },
        ]);
        let shop_out: Vec<u8> = crate::dungeon_packs::shop_file_with(&raw_shop, &packs, true).unwrap();
        assert!(Bf::parse(&shop_out).is_ok());
    }
}
