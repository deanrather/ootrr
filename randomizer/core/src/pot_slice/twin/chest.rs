use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::{Path as P, PathBuf as PB};

use super::finish::{material_animation, remap_animation_resource, remap_material_animation, Finish, Paints, LARGE_CHEST, LARGE_CHEST_ANIM, LARGE_CHEST_CLIP};
use super::look::{attached, model_file};
use super::pack::{info_path, FMDB, PROJECT};
use crate::byml::{Byml, Node};
use crate::colors::containers::Tier;
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::loot_hints::Hints;
use crate::pickup_pack::actor::MODEL_REF;
use crate::pickup_pack::build::pool_of;
use crate::pickup_pack::closure::{actor_file, chain, local, norm, Pool, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::write::start;
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::placement::hash_of;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::song_models::{rename, tex_file};
use crate::staging::{banc_out, banc_raw, edit_staged, Out};
use crate::tex::repaint;
use crate::zs;

pub const GROUP: &str = "chest";
pub const SOURCES: [&str; 4] = ["Obj_TBox_A_01", "Obj_TBox_A_02", "Obj_TBox_A_01_NoBake", "Obj_TBox_A_02_NoBake"];
pub const STEM: &str = "TBox_A";
pub const CHEST_PROJECT: &str = "Obj_TBox_A";
pub const SMALL_CHEST: &str = "Obj_TBox_A_01";
pub const SMALL_ALBEDO: &str = "Mt_Obj_TBox_A_01_Alb";
pub const LARGE_ALBEDOS: [&str; 2] = ["Mt_Obj_TBox_A_02_Alb.00", "Mt_Obj_TBox_A_02_Alb.01"];
pub const SMALL_ANIMATION: &str = "TBox_Stone";
pub const ANIMATION_REF: &str = "AnimationRef";
pub const PRIMITIVE: &str = "BancPrimitiveModelComponentRef";
pub const BAKE_CASTER: &str = "IsBakeCaster";
pub const PARENT: &str = "$parent";
pub const STORY: &str = "GetEventName";

pub type Wanted = BM<String, BM<u64, Tier>>;
pub type Made = BS<(String, Tier)>;

pub fn swap(name: &str, tier: Tier) -> String {
    name.replacen(STEM, &format!("TBox_{}", tier.code()), 1)
}

pub fn large(source: &str) -> bool {
    source.starts_with(LARGE_CHEST)
}

fn fmdb_of(source: &str) -> &'static str {
    if large(source) { LARGE_CHEST } else { SMALL_CHEST }
}

pub fn animation_path(name: &str) -> String {
    format!("Component/AnimationParam/{name}.engine__component__AnimationParam.bgyml")
}

pub fn files(tier: Tier, big: bool) -> Vec<(String, String)> {
    let project: String = swap(CHEST_PROJECT, tier);
    let fmdb: &str = if big { LARGE_CHEST } else { SMALL_CHEST };
    let albedos: &[&str] = if big { &LARGE_ALBEDOS } else { &[SMALL_ALBEDO] };
    let mut out: Vec<(String, String)> = vec![(model_file(&project, fmdb), model_file(CHEST_PROJECT, fmdb)), (attached(&project), attached(CHEST_PROJECT))];
    out.extend(albedos.iter().map(|a| (tex_file(&swap(a, tier)), tex_file(a))));
    if big {
        out.push((attached(&swap(LARGE_CHEST_ANIM, tier)), attached(LARGE_CHEST_ANIM)));
    }
    out
}

pub fn size_peer(path: &str) -> Option<String> {
    Tier::ALL.into_iter().flat_map(|tier| [false, true].into_iter().flat_map(move |big| files(tier, big))).find(|(new, _)| new == path).map(|(_, old)| old)
}

pub fn pack_peer(path: &str) -> Option<String> {
    SOURCES.into_iter().flat_map(|source| Tier::ALL.map(move |tier| (source, pack_of(&swap(source, tier))))).find(|(_, new)| new == path).map(|(source, _)| pack_of(source))
}

pub fn inner_peer(path: &str) -> Option<String> {
    SOURCES.into_iter().flat_map(|source| Tier::ALL.map(|tier| (source, swap(source, tier)))).find_map(|(source, name)| {
        if path == actor_file(&name) {
            return Some(actor_file(source));
        }
        if path == info_path(&name) {
            return Some(info_path(source));
        }
        (path == animation_path(&name)).then(|| animation_path(if large(source) { LARGE_CHEST } else { SMALL_ANIMATION }))
    })
}

fn bad(source: &str, what: &str) -> E {
    E::Msg(format!("container colors: {source} {what}, the game files differ"))
}

fn checked(b: &mut [u8], from: &str, tier: Tier) -> Res<()> {
    if rename(b, from, &swap(from, tier))? == 0 {
        return Err(E::Msg(format!("container colors: a chest file does not name {from}, the game files differ")));
    }
    Ok(())
}

pub fn content(raw: &[u8], old: &str, tier: Tier, finish: Finish) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    if let Some(albedo) = LARGE_ALBEDOS.into_iter().chain([SMALL_ALBEDO]).find(|a| tex_file(a) == old) {
        if repaint::repaint(&mut b, &|px| finish.chest(px))?.changed == 0 {
            return Err(E::Msg(format!("container colors: the chest texture {albedo} could not be painted")));
        }
        checked(&mut b, albedo, tier)?;
    } else if old == attached(LARGE_CHEST_ANIM) {
        rename(&mut b, LARGE_CHEST_ANIM, &swap(LARGE_CHEST_ANIM, tier))?;
        checked(&mut b, LARGE_CHEST_CLIP, tier)?;
        for albedo in LARGE_ALBEDOS {
            checked(&mut b, albedo, tier)?;
        }
    } else if old == model_file(CHEST_PROJECT, SMALL_CHEST) {
        checked(&mut b, SMALL_ALBEDO, tier)?;
    } else if old == model_file(CHEST_PROJECT, LARGE_CHEST) {
        checked(&mut b, LARGE_ALBEDOS[0], tier)?;
        rename(&mut b, LARGE_ALBEDOS[1], &swap(LARGE_ALBEDOS[1], tier))?;
    }
    Ok(b)
}

pub fn pack(src: &[Entry], source: &str, tier: Tier) -> Res<Vec<Entry>> {
    let name: String = swap(source, tier);
    let pool: Pool = pool_of(&[src.to_vec()])?;
    let comps: BM<String, String> = chain(&pool, source)?.comps;
    let part = |key: &str| -> Res<String> { comps.get(key).and_then(|r| norm(r)).ok_or_else(|| bad(source, &format!("has no {key}"))) };
    let mut info: Byml = pool.byml(&part(MODEL_REF)?)?;
    if info.root.get(PROJECT).is_none() {
        let parent: String = info.root.get(PARENT).and_then(Node::as_str).and_then(norm).ok_or_else(|| bad(source, "has a model without a project"))?;
        info = pool.byml(&parent)?;
    }
    let fmdb: &str = fmdb_of(source);
    if info.root.get(PROJECT).and_then(Node::as_str) != Some(CHEST_PROJECT) || info.root.get(FMDB).and_then(Node::as_str) != Some(fmdb) {
        return Err(bad(source, "shows another model"));
    }
    let project: String = swap(CHEST_PROJECT, tier);
    info.root.set(PROJECT, Node::Str(project.clone()));
    let mut params: Byml = pool.byml(&part(ANIMATION_REF)?)?;
    let mut moved: usize = remap_animation_resource(&mut params.root, CHEST_PROJECT, &project);
    let animation: Option<(&str, &str)> = material_animation(fmdb);
    if let Some((anim, clip)) = animation {
        if remap_material_animation(&mut info.root, (anim, &swap(anim, tier)), (clip, &swap(clip, tier))) == 0 {
            return Err(bad(source, "has no color animation"));
        }
        moved += remap_animation_resource(&mut params.root, anim, &swap(anim, tier));
    }
    if moved != 1 + usize::from(animation.is_some()) {
        return Err(bad(source, "plays other animations"));
    }
    let (from, to): (String, String) = (actor_file(source), actor_file(&name));
    let mut es: Vec<Entry> = src.to_vec();
    if let Some(taken) = [to.clone(), info_path(&name), animation_path(&name)].into_iter().find(|f| sarc::get(&es, f).is_some()) {
        return Err(bad(source, &format!("already has a colored copy in its pack ({taken})")));
    }
    let e: &mut Entry = es.iter_mut().find(|e| e.name == from).ok_or_else(|| bad(source, "has no actor file in its pack"))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    let c: &mut Node = y.root.get_mut(COMPONENTS).ok_or_else(|| bad(source, "has no components"))?;
    c.set(MODEL_REF, Node::Str(local(&info_path(&name))));
    c.set(ANIMATION_REF, Node::Str(local(&animation_path(&name))));
    c.remove(PRIMITIVE);
    e.name = to;
    e.data = y.write()?;
    sarc::set(&mut es, &info_path(&name), info.write()?);
    sarc::set(&mut es, &animation_path(&name), params.write()?);
    Ok(es)
}

pub fn add_rows(y: &mut Byml, table: &str, made: &Made) -> Res<()> {
    for (source, tier) in made {
        let name: String = swap(source, *tier);
        if rows::find(y, &name).is_some() {
            return Err(E::Msg(format!("container colors: {name} already has a row in {table}")));
        }
        let Some(mut r) = rows::find(y, source).cloned() else {
            if table == GAME_ACTOR_INFO {
                continue;
            }
            return Err(bad(source, "has no actor row"));
        };
        r.set(rows::ROW_ID, Node::Str(name));
        let animation: Option<(&str, &str)> = material_animation(fmdb_of(source));
        if table == ACTOR_INFO {
            if r.get(PROJECT).and_then(Node::as_str) != Some(CHEST_PROJECT) {
                return Err(bad(source, "has an actor row that names another model"));
            }
            let project: String = swap(CHEST_PROJECT, *tier);
            remap_animation_resource(&mut r, CHEST_PROJECT, &project);
            r.set(PROJECT, Node::Str(project));
            if let Some((anim, _)) = animation {
                remap_animation_resource(&mut r, anim, &swap(anim, *tier));
            }
        } else {
            r.remove(BAKE_CASTER);
        }
        if let Some((anim, clip)) = animation {
            remap_material_animation(&mut r, (anim, &swap(anim, *tier)), (clip, &swap(clip, *tier)));
        }
        rows::insert(y, r)?;
    }
    Ok(())
}

pub fn add_tags(t: &mut Table, made: &Made) -> Res<()> {
    for (source, tier) in made {
        let name: String = swap(source, *tier);
        if t.find(&name).is_some() {
            return Err(E::Msg(format!("container colors: the tag table already holds {name}")));
        }
        let own: Vec<String> = t.tags_of(source);
        if !own.is_empty() {
            t.insert(&name, &own)?;
        }
    }
    Ok(())
}

pub fn wanted(d: &Data, seed: &SeedFile, hints: &Hints, paints: &Paints) -> Wanted {
    let mut out: Wanted = Wanted::new();
    for loc in seed.placements.keys() {
        let Some(l) = d.cat.by_name(loc).filter(|l| matches!(l.kind.as_str(), "chest" | "bossheart")) else {
            continue;
        };
        let key: bool = hints.key(loc);
        if !paints.get(GROUP, key).painted() {
            continue;
        }
        for r in l.refs.iter().filter(|r| crate::special::sized(r.hash).is_none()) {
            for file in &r.files {
                out.entry(file.clone()).or_default().insert(r.hash, Tier::of(key));
            }
        }
    }
    out
}

pub fn recolor(y: &mut Byml, want: &BM<u64, Tier>, made: &mut Made) -> usize {
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return 0;
    };
    let mut n: usize = 0;
    for a in list.iter_mut() {
        let Some(tier) = hash_of(a).and_then(|h| want.get(&h)).copied() else {
            continue;
        };
        let Some(source) = a.get("Gyaml").and_then(Node::as_str).and_then(|g| SOURCES.into_iter().find(|s| *s == g)) else {
            continue;
        };
        if a.get("Dynamic").and_then(|d| d.get(STORY)).is_some() {
            continue;
        }
        a.set("Gyaml", Node::Str(swap(source, tier)));
        made.insert((source.to_string(), tier));
        n += 1;
    }
    n
}

fn require_unused_asset(rf: &mut Romfs, outs: &[Out], path: &str) -> Res<()> {
    if rf.has(path)? {
        return Err(E::Msg(format!("container colors: the game already ships {path}")));
    }
    if outs.iter().any(|o| o.path == path) {
        return Err(E::Msg(format!("container colors: {path} would be written twice")));
    }
    Ok(())
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, want: &Wanted, paints: &Paints) -> Res<usize> {
    let base: PB = work.to_path_buf();
    let mut made: Made = Made::new();
    let mut count: usize = 0;
    for (file, hashes) in want {
        let raw: Vec<u8> = banc_raw(rf, file, Some(&base))?;
        let mut y: Byml = Byml::parse(&raw)?;
        let n: usize = recolor(&mut y, hashes, &mut made);
        if n != 0 {
            outs.push(banc_out(rf, file, raw.len(), &y.write()?)?);
            count += n;
        }
    }
    if made.is_empty() {
        return Ok(0);
    }
    let mut copied: BS<String> = BS::new();
    for (source, tier) in &made {
        let finish: Finish = paints.get(GROUP, *tier == Tier::Key);
        for (to, old) in files(*tier, large(source)) {
            if !copied.insert(to.clone()) {
                continue;
            }
            require_unused_asset(rf, outs, &to)?;
            let z: Vec<u8> = rf.read(&old)?;
            let new: Vec<u8> = content(&rf.zs.decompress(&z)?, &old, *tier, finish)?;
            outs.push(Out { path: to, old: 0, new: new.len(), z: zs::compress_raw(&new, zs::dict_of(&z))? });
        }
        let path: String = pack_of(&swap(source, *tier));
        require_unused_asset(rf, outs, &path)?;
        let src: String = pack_of(source);
        let id: u32 = dict_id(&rf.read(&src)?).unwrap_or(PACK_DICT);
        let raw: Vec<u8> = sarc::write(&pack(&sarc::parse(&start(rf, Some(&base), &src)?)?, source, *tier)?)?;
        outs.push(Out { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? });
    }
    for table in [ACTOR_INFO, GAME_ACTOR_INFO] {
        edit_staged(rf, outs, work, table, true, |raw| {
            let mut y: Byml = Byml::parse(raw)?;
            add_rows(&mut y, table, &made)?;
            y.write()
        })?;
    }
    edit_staged(rf, outs, work, TAG, true, |raw| {
        let mut t: Table = Table::parse(raw)?;
        add_tags(&mut t, &made)?;
        t.write()
    })?;
    Ok(count)
}

pub fn note(count: usize) -> Option<String> {
    (count != 0).then(|| format!("{count} chests wear a container color."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chest(gyaml: &str, hash: u64, story: bool) -> Node {
        let mut rows: Vec<(String, Node)> = vec![("Gyaml".to_string(), Node::Str(gyaml.to_string())), ("Hash".to_string(), Node::U64(hash))];
        if story {
            rows.insert(0, ("Dynamic".to_string(), Node::Map(vec![(STORY.to_string(), Node::Str("Open".to_string()))])));
        }
        Node::Map(rows)
    }

    #[test]
    fn feat_every_colored_chest_name_keeps_its_length_and_has_a_game_file_to_take_its_size_from() {
        for tier in Tier::ALL {
            for name in SOURCES.into_iter().chain([CHEST_PROJECT, SMALL_ALBEDO, LARGE_CHEST_ANIM, LARGE_CHEST_CLIP]).chain(LARGE_ALBEDOS) {
                let new: String = swap(name, tier);
                assert!(new != name && new.len() == name.len() && new.contains(tier.code()), "{new}");
            }
            for big in [false, true] {
                for (new, old) in files(tier, big) {
                    assert_eq!(size_peer(&new), Some(old.clone()), "{new}");
                    assert_eq!(size_peer(&old), None, "{old}");
                }
                assert_eq!(files(tier, big).len(), if big { 5 } else { 3 });
            }
            for source in SOURCES {
                let name: String = swap(source, tier);
                assert_eq!(pack_peer(&pack_of(&name)), Some(pack_of(source)));
                assert_eq!(pack_peer(&pack_of(source)), None);
                assert_eq!(inner_peer(&actor_file(&name)), Some(actor_file(source)));
                assert_eq!(inner_peer(&info_path(&name)), Some(info_path(source)));
                assert_eq!(inner_peer(&animation_path(&name)), Some(animation_path(if large(source) { "Obj_TBox_A_02" } else { "TBox_Stone" })));
                assert_eq!(inner_peer(&actor_file(source)), None);
            }
        }
        assert_eq!(swap("Obj_TBox_A_02_NoBake", Tier::Key), "Obj_TBox_K_02_NoBake");
        assert_eq!(swap("Mt_Obj_TBox_A_02_Alb.01", Tier::Junk), "Mt_Obj_TBox_J_02_Alb.01");
    }

    #[test]
    fn feat_only_plain_wanted_chests_without_a_story_event_change_class_and_keep_their_size() {
        let actors: Vec<Node> = vec![
            chest("Obj_TBox_A_01", 1, false),
            chest("Obj_TBox_A_02_NoBake", 2, false),
            chest("Obj_TBox_A_02", 3, true),
            chest("Obj_TBox_A_04", 4, false),
            chest("Obj_TBox_A_01", 5, false),
            chest("Obj_Pot_A_01", 6, false),
        ];
        let mut y: Byml = Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(actors))]), version: 7, big: false };
        let want: BM<u64, Tier> = [(1, Tier::Key), (2, Tier::Junk), (3, Tier::Key), (4, Tier::Key), (6, Tier::Key)].into_iter().collect();
        let mut made: Made = Made::new();
        assert_eq!(recolor(&mut y, &want, &mut made), 2);
        let names: Vec<&str> = y.root.get("Actors").and_then(Node::as_arr).unwrap().iter().map(|a| a.get("Gyaml").and_then(Node::as_str).unwrap()).collect();
        assert_eq!(names, ["Obj_TBox_K_01", "Obj_TBox_J_02_NoBake", "Obj_TBox_A_02", "Obj_TBox_A_04", "Obj_TBox_A_01", "Obj_Pot_A_01"]);
        assert_eq!(made, [("Obj_TBox_A_01".to_string(), Tier::Key), ("Obj_TBox_A_02_NoBake".to_string(), Tier::Junk)].into_iter().collect());
        assert!(note(0).is_none() && note(2).is_some());
    }

    #[test]
    fn feat_each_real_chest_gets_a_colored_pack_model_textures_and_rows() {
        let root: PB = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", root.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut rst: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&rf.read_zs(crate::rsizetable::TABLE_PATH).unwrap()).unwrap();
        let finish: Finish = Finish { colors: [Some([40, 80, 200]), Some([250, 250, 250])] };
        for tier in Tier::ALL {
            for source in SOURCES {
                let name: String = swap(source, tier);
                let es: Vec<Entry> = pack(&sarc::parse(&rf.read_zs(&pack_of(source)).unwrap()).unwrap(), source, tier).unwrap();
                let pool: Pool = pool_of(&[es.clone()]).unwrap();
                let comps: BM<String, String> = chain(&pool, &name).unwrap().comps;
                assert_eq!(comps.get(MODEL_REF), Some(&local(&info_path(&name))), "{name}");
                assert_eq!(comps.get(ANIMATION_REF), Some(&local(&animation_path(&name))), "{name}");
                let info: Byml = pool.byml(&info_path(&name)).unwrap();
                assert_eq!(info.root.get(PROJECT).and_then(Node::as_str), Some(swap(CHEST_PROJECT, tier).as_str()), "{name}");
                assert_eq!(info.root.get(FMDB).and_then(Node::as_str), Some(fmdb_of(source)), "{name}");
                assert!(sarc::get(&es, &actor_file(source)).is_none() && pack(&es, source, tier).is_err(), "{name}");
                assert!(!rf.has(&pack_of(&name)).unwrap(), "{name}");
                let raw: Vec<u8> = sarc::write(&es).unwrap();
                let out: Out = Out { path: pack_of(&name), old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(PACK_DICT)).unwrap() };
                assert!(crate::staging::grow_packed(&mut rf, &mut rst, &out).unwrap() >= 3, "{name}");
            }
            for big in [false, true] {
                for (new, old) in files(tier, big) {
                    assert!(rf.has(&old).unwrap() && !rf.has(&new).unwrap(), "{new}");
                    let raw: Vec<u8> = rf.read_zs(&old).unwrap();
                    let out: Vec<u8> = content(&raw, &old, tier, finish).unwrap();
                    assert_eq!(out.len(), raw.len(), "{new}");
                    assert_eq!(out != raw, old != attached(CHEST_PROJECT), "{new}");
                }
            }
            let made: Made = SOURCES.into_iter().map(|s| (s.to_string(), tier)).collect();
            for table in [ACTOR_INFO, GAME_ACTOR_INFO] {
                let mut y: Byml = Byml::parse(&rf.read_zs(table).unwrap()).unwrap();
                add_rows(&mut y, table, &made).unwrap();
                assert!(add_rows(&mut y, table, &made).is_err(), "{table}");
                if table == ACTOR_INFO {
                    for source in SOURCES {
                        assert_eq!(rows::find(&y, &swap(source, tier)).and_then(|r| r.get(PROJECT)).and_then(Node::as_str), Some(swap(CHEST_PROJECT, tier).as_str()));
                    }
                }
            }
            let mut tags: Table = Table::parse(&rf.read_zs(TAG).unwrap()).unwrap();
            add_tags(&mut tags, &made).unwrap();
            assert!(add_tags(&mut tags, &made).is_err());
            for source in SOURCES {
                assert_eq!(tags.tags_of(&swap(source, tier)), tags.tags_of(source), "{source}");
            }
        }
    }
}
