use std::collections::BTreeSet as BS;
use std::fs;
use std::path::Path as P;

use crate::boss_souls::carrier::{self, Carrier};
use crate::boss_souls::chest::CONTENT;
use crate::boss_souls::{of_item, of_tag};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::msbt::Msbt;
use crate::pickup_pack::actor::{own_name_ref, pouch_file, ANIM_REF, MODEL_REF, NAME_REF, POUCH_ACTOR, POUCH_REF};
use crate::pickup_pack::closure::{local, work};
use crate::pickup_pack::kit::AT_MAX;
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::{self, ACTOR_INFO, ACTOR_NAME, DEAL, GAME_ACTOR_INFO, POUCH_INFO, QUIET_DEAL, ROW_ID, STOCK, VARIATION};
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst, TABLE_PATH};
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::soul_model::{actor_file, dress_figure_pack, dress_figure_row, figure_of, figure_pose, info_file, Figure, Pose, Wear};
use crate::zs;

pub const PREFIX: &str = "TBox_Soul_";
pub const MAX_NAME: usize = 24;
pub const RUPEE_INFO: &str = "?Component/ModelInfo/Obj_Rupee_Green.engine__component__ModelInfo.bgyml";
pub const RUPEE_MODEL: &str = "Obj_Rupee";
pub const WEAR: Wear = Wear { info: RUPEE_INFO, model: RUPEE_MODEL, token: false };
pub const TABLES: [&str; 3] = [ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO];
pub const OUTSIDE: [&str; 2] = [NAME_REF, crate::pickup_pack::actor::AS_REF];
pub const RUPEE_POUCH: &str = "Component/PouchContentParam/RupeeDefault.game__component__PouchContentParam.bgyml";
pub const QUIET: &str = "Item_Dungeon_Compass";
pub const CATEGORY: &str = "PouchCategory";
pub const KEY_ITEM: &str = "KeyItem";
pub const RUPEE_ROW: [&str; 2] = ["MaxNumGameData", "SmallBagActor"];
pub const RUPEE_PARAM: [&str; 4] = ["MaxNumGameData", "SmallBagActor", "PickedUpEmitXlinkKey", "IsAutoSaveAfterPlayGet"];
pub const GET_TYPE: &str = "GetType";
pub const SPECIAL: &str = "SpecialDeal";

pub fn name(tag: &str) -> String {
    format!("{PREFIX}{tag}")
}

pub fn has(tag: &str) -> bool {
    figure_of(tag).is_some()
}

pub fn content(tag: &str) -> String {
    if has(tag) {
        name(tag)
    } else {
        CONTENT.to_string()
    }
}

pub fn is(actor: &str) -> bool {
    actor.strip_prefix(PREFIX).is_some_and(|t| of_tag(t).is_some())
}

pub fn anim_file(name: &str) -> String {
    format!("Component/AnimationParam/{name}.engine__component__AnimationParam.bgyml")
}

pub fn shows(c: Carrier) -> bool {
    c == Carrier::Chest || carrier::shown(c)
}

pub fn wanted(d: &Data, seed: &SeedFile) -> BS<&'static str> {
    seed.placements
        .iter()
        .filter_map(|(loc, item)| {
            let b: &crate::boss_souls::Boss = of_item(item)?;
            carrier::of(d, loc).filter(|c| shows(*c)).map(|_| b.tag)
        })
        .filter(|t| has(t))
        .collect()
}

fn refs(y: &Byml) -> Vec<(String, String)> {
    let Some(Node::Map(c)) = y.root.get("Components") else {
        return Vec::new();
    };
    c.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()
}

fn inner(r: &str) -> Option<&str> {
    r.strip_prefix('?')
}

pub fn quiet_of(raw: &[u8]) -> Res<Vec<u8>> {
    let es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let f: String = pouch_file(QUIET);
    Ok(sarc::get(&es, &f).ok_or_else(|| E::Msg(format!("boss souls: {QUIET} has no pouch parameters")))?.data.clone())
}

pub fn pouch(quiet: &[u8], n: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(quiet)?;
    if y.root.get(SPECIAL) != Some(&Node::U32(crate::flags::hash_name(QUIET_DEAL))) {
        return Err(E::Msg(format!("boss souls: {QUIET} is not {QUIET_DEAL} in its pouch parameters, the game files differ")));
    }
    y.root.remove(GET_TYPE);
    y.root.set(POUCH_ACTOR, Node::Str(work(&actor_file(n))));
    y.root.set(AT_MAX, Node::Bool(true));
    y.write()
}

pub fn clone_pack(raw: &[u8], quiet: &[u8], tag: &str, p: &Pose) -> Res<Vec<u8>> {
    let n: String = name(tag);
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let from: String = actor_file(CONTENT);
    let mut y: Byml = Byml::parse(&sarc::get(&es, &from).ok_or_else(|| E::Msg(format!("boss souls: {CONTENT} has no actor parameter file")))?.data)?;
    let c: &mut Node = y.root.get_mut("Components").ok_or_else(|| E::Msg(format!("boss souls: {CONTENT} has no components")))?;
    let at: String = c.get(ANIM_REF).and_then(Node::as_str).and_then(inner).map(str::to_string).ok_or_else(|| E::Msg(format!("boss souls: {CONTENT} names no animation list")))?;
    let anims: Vec<u8> = sarc::get(&es, &at).ok_or_else(|| E::Msg(format!("boss souls: {CONTENT} lacks its animation list")))?.data.clone();
    c.set(NAME_REF, Node::Str(own_name_ref(&n)));
    c.set(ANIM_REF, Node::Str(format!("?{}", anim_file(&n))));
    c.set(POUCH_REF, Node::Str(local(&pouch_file(&n))));
    es.retain(|e| e.name != from && e.name != at && e.name != RUPEE_POUCH);
    sarc::set(&mut es, &actor_file(&n), y.write()?);
    sarc::set(&mut es, &anim_file(&n), anims);
    sarc::set(&mut es, &pouch_file(&n), pouch(quiet, &n)?);
    let dressed: Vec<u8> = dress_figure_pack(&sarc::write(&es)?, &n, tag, p, &WEAR)?;
    let mut out: Vec<sarc::Entry> = sarc::parse(&dressed)?;
    let old: &str = inner(RUPEE_INFO).unwrap_or(RUPEE_INFO);
    out.retain(|e| e.name != old);
    sarc::write(&out)
}

fn variations(p: &Pose) -> Node {
    let list: Vec<Node> = p
        .variations
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(|v| {
            let mut m: Node = v.clone();
            if m.get("Frame").is_none() {
                m.set("Frame", Node::F32(0.0));
            }
            if m.get("IsPlay").is_none() {
                m.set("IsPlay", Node::Bool(true));
            }
            m
        })
        .collect();
    Node::Arr(list)
}

pub fn add_rows(tables: &mut [Vec<u8>; 3], tag: &str, p: &Pose) -> Res<()> {
    let n: String = name(tag);
    for (i, t) in TABLES.iter().enumerate() {
        let mut y: Byml = Byml::parse(&tables[i])?;
        let mut r: Node = rows::need(&y, CONTENT, t)?.clone();
        r.set(ROW_ID, Node::Str(n.clone()));
        if *t == ACTOR_INFO {
            r.set(ACTOR_NAME, Node::Str(n.clone()));
        }
        if *t == GAME_ACTOR_INFO {
            r.set(VARIATION, variations(p));
        }
        if *t == POUCH_INFO {
            quiet_row(&mut r);
        }
        rows::insert(&mut y, r)?;
        tables[i] = y.write()?;
    }
    tables[0] = dress_figure_row(&tables[0], &n, tag, p, &WEAR)?;
    Ok(())
}

pub fn quiet_row(r: &mut Node) {
    rows::quiet(r);
    r.set(CATEGORY, Node::Str(KEY_ITEM.to_string()));
    for k in RUPEE_ROW {
        r.remove(k);
    }
}

pub fn put_texts(m: &mut Msbt, tag: &str) -> Res<()> {
    let b: &crate::boss_souls::Boss = of_tag(tag).ok_or_else(|| E::Msg(format!("boss souls: {tag} is not a boss soul")))?;
    let n: String = name(tag);
    m.put_markup(&format!("{n}_Name"), b.item)?;
    m.put_markup(&format!("{n}_GetMessage"), b.text)?;
    let cap: Vec<u8> = m.raw(&format!("{QUIET}_GetCaption")).map(|x| x.to_vec()).ok_or_else(|| E::Msg(format!("boss souls: {QUIET} has no get caption")))?;
    let label: String = format!("{n}_GetCaption");
    if m.raw(&label).is_none() {
        m.add_raw(&label, cap)?;
    }
    Ok(())
}

fn load(rf: &mut Romfs, base: &P, path: &str) -> Res<(Vec<u8>, Option<u32>)> {
    let at: std::path::PathBuf = base.join(path);
    let z: Vec<u8> = if at.is_file() { fs::read(&at)? } else { rf.read(path)? };
    Ok((rf.zs.decompress(&z)?, zs::dict_of(&z)))
}

fn write(base: &P, path: &str, raw: &[u8], dict: Option<u32>) -> Res<()> {
    let at: std::path::PathBuf = base.join(path);
    if let Some(d) = at.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(&at, zs::compress_raw(raw, dict)?)?;
    Ok(())
}

pub fn fresh(n: &str) -> [String; 4] {
    [actor_file(n), anim_file(n), info_file(n), pouch_file(n)]
}

pub fn stage(rf: &mut Romfs, base: &P, tags: &BS<&'static str>) -> Res<Vec<String>> {
    if tags.is_empty() {
        return Ok(Vec::new());
    }
    let tp: std::path::PathBuf = base.join(TABLE_PATH);
    let mut rst: Rst = if tp.is_file() { Rst::parse(&rf.zs.decompress(&fs::read(&tp)?)?)? } else { rsizetable::load(rf)? };
    let mut tables: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut dicts: [Option<u32>; 3] = [None; 3];
    for (i, t) in TABLES.iter().enumerate() {
        (tables[i], dicts[i]) = load(rf, base, t)?;
    }
    let vz: Vec<u8> = rf.read(&pack_of(CONTENT))?;
    let vanilla: Vec<u8> = rf.zs.decompress(&vz)?;
    let peers: Vec<(String, usize)> = sarc::parse(&vanilla)?.into_iter().map(|e| (e.name, e.data.len())).collect();
    let quiet: Vec<u8> = quiet_of(&rf.read_zs(&pack_of(QUIET))?)?;
    let mut made: Vec<String> = Vec::new();
    for tag in tags {
        let f: &Figure = figure_of(tag).ok_or_else(|| E::Msg(format!("boss souls: {tag} has no figure")))?;
        let n: String = name(tag);
        if n.len() > MAX_NAME {
            return Err(E::Msg(format!("boss souls: the chest content name {n} is too long")));
        }
        let p: Pose = figure_pose(rf, base, &mut rst, &tables[0], f)?;
        let raw: Vec<u8> = clone_pack(&vanilla, &quiet, tag, &p)?;
        let es: Vec<sarc::Entry> = sarc::parse(&raw)?;
        for path in fresh(&n) {
            let len: usize = sarc::get(&es, &path).map(|e| e.data.len()).ok_or_else(|| E::Msg(format!("boss souls: {n} lacks {path}")))?;
            rst.set_size(&path, file_size(&rst, &peers, &path, len)?)?;
        }
        rst.set_size(&pack_of(&n), pack_size(raw.len())?)?;
        write(base, &pack_of(&n), &raw, zs::dict_of(&vz))?;
        add_rows(&mut tables, tag, &p)?;
        made.push(n);
    }
    for (i, t) in TABLES.iter().enumerate() {
        write(base, t, &tables[i], dicts[i])?;
    }
    if let Some(d) = tp.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(&tp, rst.to_zs()?)?;
    Ok(made)
}

pub fn check(rf: &mut Romfs, base: &P, names: &[String]) -> Res<()> {
    let rst: Rst = Rst::parse(&rf.zs.decompress(&fs::read(base.join(TABLE_PATH))?)?)?;
    let mut ys: Vec<Byml> = Vec::new();
    for t in TABLES {
        ys.push(Byml::parse(&load(rf, base, t)?.0)?);
    }
    for n in names {
        let raw: Vec<u8> = rf.zs.decompress(&fs::read(base.join(pack_of(n)))?)?;
        if rst.get(&pack_of(n)) != Some(pack_size(raw.len())?) {
            return Err(E::Msg(format!("boss souls: {n} has the wrong size table entry")));
        }
        let es: Vec<sarc::Entry> = sarc::parse(&raw)?;
        let y: Byml = Byml::parse(&sarc::get(&es, &actor_file(n)).ok_or_else(|| E::Msg(format!("boss souls: {n} has no actor parameter file")))?.data)?;
        let want: [(&str, String); 4] = [(NAME_REF, own_name_ref(n)), (MODEL_REF, format!("?{}", info_file(n))), (ANIM_REF, format!("?{}", anim_file(n))), (POUCH_REF, local(&pouch_file(n)))];
        let have: Vec<(String, String)> = refs(&y);
        for (k, v) in &want {
            if !have.iter().any(|(hk, hv)| hk == k && hv == v) {
                return Err(E::Msg(format!("boss souls: {n} does not name its own {k}")));
            }
        }
        for (k, v) in &have {
            if let Some(f) = inner(v).filter(|_| !OUTSIDE.contains(&k.as_str())) {
                if sarc::get(&es, f).is_none() {
                    return Err(E::Msg(format!("boss souls: {n} names {f}, which its pack lacks")));
                }
            }
        }
        for path in fresh(n) {
            if rst.get(&path).is_none() {
                return Err(E::Msg(format!("boss souls: {path} has no size table entry")));
            }
        }
        quiet_check(&es, &ys[2], n)?;
        if rows::find(&ys[0], n).and_then(|r| r.get(ACTOR_NAME)).and_then(Node::as_str) != Some(n.as_str()) {
            return Err(E::Msg(format!("boss souls: {n} does not name itself in the actor table, its chest text would be another item's")));
        }
        for (i, t) in TABLES.iter().enumerate() {
            if rows::find(&ys[i], n).is_none() {
                return Err(E::Msg(format!("boss souls: {n} has no row in {t}")));
            }
        }
    }
    for y in &ys {
        if !rows::sorted(y)? {
            return Err(E::Format("boss souls: an actor table is no longer sorted"));
        }
    }
    Ok(())
}

pub fn quiet_check(es: &[sarc::Entry], pouches: &Byml, n: &str) -> Res<()> {
    let f: String = pouch_file(n);
    let y: Byml = Byml::parse(&sarc::get(es, &f).ok_or_else(|| E::Msg(format!("boss souls: {n} lacks {f}")))?.data)?;
    let who: Option<&str> = y.root.get(POUCH_ACTOR).and_then(Node::as_str);
    if who != Some(work(&actor_file(n)).as_str()) || y.root.get(SPECIAL) != Some(&Node::U32(crate::flags::hash_name(QUIET_DEAL))) {
        return Err(E::Msg(format!("boss souls: {n} is not its own quiet pouch item")));
    }
    if RUPEE_PARAM.iter().any(|k| y.root.get(k).is_some()) || sarc::get(es, RUPEE_POUCH).is_some() {
        return Err(E::Msg(format!("boss souls: {n} still carries the green rupee's pouch parameters")));
    }
    let r: &Node = rows::find(pouches, n).ok_or_else(|| E::Msg(format!("boss souls: {n} has no pouch row")))?;
    let text = |k: &str| r.get(k).and_then(Node::as_str);
    if text(DEAL) != Some(QUIET_DEAL) || text(CATEGORY) != Some(KEY_ITEM) || r.get(STOCK).is_some() || RUPEE_ROW.iter().any(|k| r.get(k).is_some()) {
        return Err(E::Msg(format!("boss souls: {n} still has a green rupee's pouch row")));
    }
    Ok(())
}

pub fn report(names: &[String]) -> String {
    format!("Boss souls in chests and at gifts rise and are held up as a small figure of the boss, through their own chest content actors: {}. Each is its own pouch item that adds nothing, and its get window names the soul. Not tested in the game yet.", names.join(", "))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::boss_souls::BOSSES;
    use crate::soul_model::{figure_anim, pose_file, FIGURES, VARIATIONS};

    #[test]
    fn every_figure_gets_a_short_own_chest_content_and_others_keep_the_green_rupee() {
        for b in &BOSSES {
            let c: String = content(b.tag);
            if has(b.tag) {
                assert_eq!(c, format!("TBox_Soul_{}", b.tag));
                assert!(c.len() <= MAX_NAME, "{c}");
                assert!(is(&c));
            } else {
                assert_eq!(c, CONTENT);
            }
        }
        assert_eq!(FIGURES.len(), 9);
        assert_eq!(content("Nobody"), CONTENT);
        assert!(!is("TBox_Soul_Nobody") && !is(CONTENT));
        assert_eq!(crate::slice::treasure::view_of(&name("Gohma")), crate::slice::treasure::view_of(CONTENT));
    }

    #[test]
    fn the_soul_content_is_its_own_quiet_key_item_and_not_a_rupee() {
        let mut q: Node = Node::Map(Vec::new());
        q.set(SPECIAL, Node::U32(crate::flags::hash_name(QUIET_DEAL)));
        q.set(GET_TYPE, Node::U32(1));
        q.set("Category", Node::U32(crate::flags::hash_name(KEY_ITEM)));
        let raw: Vec<u8> = Byml { root: q.clone(), version: 7, big: false }.write().unwrap();
        let y: Byml = Byml::parse(&pouch(&raw, &name("Barinade")).unwrap()).unwrap();
        assert_eq!(y.root.get(POUCH_ACTOR).and_then(Node::as_str), Some("Work/Actor/TBox_Soul_Barinade.engine__actor__ActorParam.gyml"));
        assert_eq!(y.root.get(AT_MAX), Some(&Node::Bool(true)));
        assert!(y.root.get(GET_TYPE).is_none());
        q.set(SPECIAL, Node::U32(0));
        let loud: Vec<u8> = Byml { root: q, version: 7, big: false }.write().unwrap();
        assert!(pouch(&loud, &name("Barinade")).is_err());
        let mut r: Node = rows::tests::row(CONTENT, &[("MaxNumGameData", Node::Str("Rupee".to_string())), (CATEGORY, Node::Str("Rupee".to_string())), ("PouchGetType", Node::Str("Small".to_string())), (DEAL, Node::Str("None".to_string())), (STOCK, Node::Bool(true)), ("SmallBagActor", Node::Str("x".to_string()))]);
        quiet_row(&mut r);
        assert_eq!(r, rows::tests::row(CONTENT, &[(CATEGORY, Node::Str(KEY_ITEM.to_string())), ("PouchGetType", Node::Str("Small".to_string())), (DEAL, Node::Str(QUIET_DEAL.to_string()))]));
    }

    fn text<'a>(y: &'a Byml, k: &str) -> Option<&'a str> {
        y.root.get("Components").and_then(|c| c.get(k)).and_then(Node::as_str)
    }

    fn projects(n: Option<&Node>) -> Vec<String> {
        n.and_then(Node::as_arr).unwrap_or(&[]).iter().filter_map(|e| e.get("ModelProjectName").and_then(Node::as_str)).map(str::to_string).collect()
    }

    #[test]
    fn the_real_clones_read_back_as_figures_and_leave_the_green_rupee_alone() {
        let r: PB = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
            return;
        }
        let base: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/boss_souls_tbox");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let tags: BS<&'static str> = FIGURES.iter().map(|f| f.tag).collect();
        let made: Vec<String> = stage(&mut rf, &base, &tags).unwrap();
        assert_eq!(made.len(), 9);
        check(&mut rf, &base, &made).unwrap();
        let vanilla: Vec<u8> = rf.read_zs(&pack_of(CONTENT)).unwrap();
        let vanilla_es: Vec<sarc::Entry> = sarc::parse(&vanilla).unwrap();
        let table: Vec<u8> = rf.read_zs(ACTOR_INFO).unwrap();
        let built: Vec<Byml> = TABLES.iter().map(|t| Byml::parse(&rf.zs.decompress(&fs::read(base.join(t)).unwrap()).unwrap()).unwrap()).collect();
        let old: Vec<Byml> = TABLES.iter().map(|t| rf.read_byml(t).unwrap()).collect();
        for (i, t) in TABLES.iter().enumerate() {
            assert_eq!(rows::find(&built[i], CONTENT), rows::find(&old[i], CONTENT), "{t}");
            let n: usize = built[i].root.as_arr().unwrap().len();
            assert_eq!(n, old[i].root.as_arr().unwrap().len() + 9, "{t}");
        }
        assert!(!base.join(pack_of(CONTENT)).exists());
        for f in &FIGURES {
            let n: String = name(f.tag);
            let p: Pose = crate::soul_model::read_pose(&rf.read_zs(&crate::soul_model::dict_pack(f.actor)).unwrap(), &table, f).unwrap();
            assert!(base.join(pose_file(&figure_anim(f.tag))).is_file(), "{n}");
            let raw: Vec<u8> = rf.zs.decompress(&fs::read(base.join(pack_of(&n))).unwrap()).unwrap();
            let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
            assert!(sarc::get(&es, &actor_file(CONTENT)).is_none() && sarc::get(&es, RUPEE_INFO.trim_start_matches('?')).is_none(), "{n}");
            let y: Byml = Byml::parse(&sarc::get(&es, &actor_file(&n)).unwrap().data).unwrap();
            let v: Byml = Byml::parse(&sarc::get(&vanilla_es, &actor_file(CONTENT)).unwrap().data).unwrap();
            assert_eq!(y.root.get("$parent"), v.root.get("$parent"), "{n}");
            assert_eq!(text(&y, POUCH_REF), Some(local(&pouch_file(&n)).as_str()), "{n}");
            assert!(sarc::get(&es, RUPEE_POUCH).is_none(), "{n}");
            let q: Byml = Byml::parse(&sarc::get(&es, &pouch_file(&n)).unwrap().data).unwrap();
            assert_eq!(q.root.get(POUCH_ACTOR).and_then(Node::as_str), Some(work(&actor_file(&n)).as_str()), "{n}");
            assert_eq!(q.root.get("Category"), Some(&Node::U32(crate::flags::hash_name(KEY_ITEM))), "{n}");
            assert!(q.root.get(GET_TYPE).is_none(), "{n} keeps the hold up of the green rupee it was seen with");
            for k in ["ASRef", "ASInfoRef"] {
                assert_eq!(text(&y, k), text(&v, k), "{n} {k}");
            }
            assert_eq!(text(&y, NAME_REF), Some(own_name_ref(&n).as_str()));
            let info: Byml = Byml::parse(&sarc::get(&es, &info_file(&n)).unwrap().data).unwrap();
            assert_eq!(info.root.get("FmdbName").and_then(Node::as_str), Some(p.fmdb.as_str()), "{n}");
            assert_eq!(info.root.get("ModelProjectName").and_then(Node::as_str), Some(p.project.as_str()), "{n}");
            assert_eq!(info.root.get(VARIATIONS), Some(&p.variations), "{n}");
            let anim: Byml = Byml::parse(&sarc::get(&es, &anim_file(&n)).unwrap().data).unwrap();
            let list: Vec<String> = projects(anim.root.get("AnimationResources"));
            assert!(list.contains(&figure_anim(f.tag)) && !list.iter().any(|a| a == "Item_Common_Animation"), "{n} {list:?}");
            assert!(p.anims.iter().all(|a| list.contains(a)), "{n} {list:?}");
            for e in &vanilla_es {
                if e.name != actor_file(CONTENT) && !e.name.starts_with("Component/AnimationParam/") && e.name != RUPEE_INFO.trim_start_matches('?') && e.name != RUPEE_POUCH {
                    assert_eq!(sarc::get(&es, &e.name).map(|x| &x.data), Some(&e.data), "{n} {}", e.name);
                }
            }
            let row: &Node = rows::find(&built[0], &n).unwrap();
            assert_eq!(row.get("FmdbName").and_then(Node::as_str), Some(p.fmdb.as_str()), "{n}");
            assert!(row.get(crate::soul_model::FMAB_ROW).is_none() && row.get("ELinkUserName").is_none(), "{n}");
            let shown: Option<&str> = rows::find(&old[0], CONTENT).unwrap().get(ACTOR_NAME).and_then(Node::as_str);
            eprintln!("{CONTENT} names its get text {shown:?}, {n} names {:?}", row.get(ACTOR_NAME).and_then(Node::as_str));
            assert_eq!(shown, Some("Obj_Rupee_Green"));
            assert_eq!(row.get(ACTOR_NAME).and_then(Node::as_str), Some(n.as_str()), "{n} would show the green rupee's get text");
            assert!(projects(row.get("AnimationResources")).contains(&figure_anim(f.tag)), "{n}");
            let game: &Node = rows::find(&built[1], &n).unwrap();
            let fmabs: Vec<&str> = game.get(VARIATION).and_then(Node::as_arr).unwrap().iter().filter_map(|x| x.get("Fmab").and_then(Node::as_str)).collect();
            let want: Vec<&str> = p.variations.as_arr().unwrap().iter().filter_map(|x| x.get("Fmab").and_then(Node::as_str)).collect();
            assert_eq!(fmabs, want, "{n}");
            let mut pouch: Node = rows::find(&built[2], &n).unwrap().clone();
            assert_eq!(pouch.get(DEAL).and_then(Node::as_str), Some(QUIET_DEAL), "{n}");
            assert_eq!(pouch.get(CATEGORY).and_then(Node::as_str), Some(KEY_ITEM), "{n}");
            let mut want: Node = rows::find(&old[2], CONTENT).unwrap().clone();
            quiet_row(&mut want);
            pouch.set(ROW_ID, Node::Str(CONTENT.to_string()));
            assert_eq!(pouch, want, "{n}");
            assert_eq!(want.get("PouchGetType"), rows::find(&old[2], CONTENT).unwrap().get("PouchGetType"), "{n}");
        }
        let again: Vec<String> = stage(&mut rf, &base, &BS::new()).unwrap();
        assert!(again.is_empty());
        let _ = fs::remove_dir_all(&base);
    }
}
