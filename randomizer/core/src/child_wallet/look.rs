use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::child_wallet::{CAPS, TIERS};
use crate::dungeon_text::NAMES;
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt};
use crate::pickup_pack::closure::{actor_file, is_byml, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, HEAP};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::{edit_staged, Out};
use crate::zs;

pub const SMALL: &str = TIERS[0];
pub const FROM: &str = TIERS[1];
pub const EXPANSION: &str = "GameParameter/ExpansionMaxNumActor/";
pub const MAX_NUM: &str = "MaxNum";
pub const ROW_KEYS: [&str; 8] = ["AnimationResources", "CalcRadius", "CreateRadiusOffset", "DisplayRadius", "LoadRadius", "ModelAabbMax", "ModelAabbMin", "PreActorRenderInfoHeapSize"];
pub const TEXTS: [(&str, &str); 2] = [("GetMessage", "Name"), ("GetCaption", "Caption")];

fn bad(m: String) -> E {
    E::Msg(format!("child wallet: {m}"))
}

pub fn model_file() -> String {
    format!("Model/{SMALL}.{SMALL}.bfres.zs")
}

pub fn is_pack(path: &str) -> bool {
    path == pack_of(SMALL)
}

pub fn inner_peer(name: &str) -> Option<String> {
    name.contains(SMALL).then(|| name.replace(SMALL, FROM))
}

pub fn size_peer(path: &str) -> Option<String> {
    is_pack(path).then(|| pack_of(FROM))
}

fn rename(n: &mut Node) {
    match n {
        Node::Str(s) if s.contains(FROM) => *s = s.replace(FROM, SMALL),
        Node::Arr(v) => v.iter_mut().for_each(rename),
        Node::Map(m) => m.iter_mut().for_each(|(_, v)| rename(v)),
        _ => {}
    }
}

fn byml(es: &[Entry], path: &str) -> Res<Byml> {
    let e: &Entry = sarc::get(es, path).ok_or_else(|| bad(format!("the {FROM} pack has no {path}")))?;
    Byml::parse(&e.data)
}

fn actor(es: &[Entry]) -> Res<Byml> {
    let mut a: Byml = byml(es, &actor_file(SMALL))?;
    let mut m: Byml = byml(es, &actor_file(FROM))?;
    rename(&mut m.root);
    let over: Vec<(String, Node)> = match m.root.get(COMPONENTS) {
        Some(Node::Map(c)) => c.clone(),
        _ => return Err(bad(format!("the {FROM} actor has no components"))),
    };
    let c: &mut Node = a.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("the {SMALL} actor has no components")))?;
    for (k, v) in over {
        c.set(&k, v);
    }
    Ok(a)
}

pub fn pack(medium: &[Entry]) -> Res<Vec<Entry>> {
    let gone: [String; 2] = [actor_file(SMALL), actor_file(FROM)];
    let mut out: Vec<Entry> = Vec::new();
    for e in medium.iter().filter(|e| !gone.contains(&e.name)) {
        let name: String = e.name.replace(FROM, SMALL);
        if !is_byml(&e.data) {
            out.push(Entry { name, data: e.data.clone() });
            continue;
        }
        let mut y: Byml = Byml::parse(&e.data)?;
        rename(&mut y.root);
        if name.starts_with(EXPANSION) && !y.root.set(MAX_NUM, Node::I32(CAPS[0])) {
            return Err(bad(format!("{name} is not a map")));
        }
        out.push(Entry { name, data: y.write()? });
    }
    out.push(Entry { name: actor_file(SMALL), data: actor(medium)?.write()? });
    Ok(out)
}

pub fn row(y: &mut Byml) -> Res<()> {
    let m: Node = rows::need(y, FROM, ACTOR_INFO)?.clone();
    let heap: i32 = rows::heap(y, FROM)?;
    let Node::Arr(rs) = &mut y.root else {
        return Err(bad(format!("{ACTOR_INFO} is not a row list")));
    };
    let r: &mut Node = rs.iter_mut().find(|r| rows::id(r) == Some(SMALL)).ok_or_else(|| bad(format!("{SMALL} has no row in {ACTOR_INFO}")))?;
    for k in ROW_KEYS {
        if let Some(v) = m.get(k) {
            let mut v: Node = v.clone();
            rename(&mut v);
            r.set(k, v);
        }
    }
    r.set(HEAP, Node::I32(heap));
    Ok(())
}

pub fn texts(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &Entry = sarc::get(&es, NAMES).ok_or_else(|| bad(format!("the language archive has no {NAMES}")))?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    for (to, from) in TEXTS {
        let key: String = format!("{SMALL}_{to}");
        if m.raw(&key).is_some() {
            continue;
        }
        let v: Vec<u8> = m.raw(&format!("{SMALL}_{from}")).map(|b| b.to_vec()).ok_or_else(|| bad(format!("the text has no {SMALL}_{from}")))?;
        m.add_raw(&key, v)?;
    }
    sarc::set(&mut es, NAMES, m.write()?);
    sarc::write(&es)
}

pub fn need_model(has: bool) -> Res<()> {
    if has {
        return Ok(());
    }
    Err(bad(format!("the game folder has no {}", model_file())))
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>) -> Res<()> {
    let p: String = pack_of(SMALL);
    if rf.has(&p)? || outs.iter().any(|o| o.path == p) {
        return Err(bad(format!("{p} exists already")));
    }
    need_model(rf.has(&model_file())?)?;
    let src: Vec<u8> = rf.read(&pack_of(FROM))?;
    let raw: Vec<u8> = sarc::write(&pack(&sarc::parse(&rf.zs.decompress(&src)?)?)?)?;
    let id: u32 = crate::flow_locations::dict_id(&src).unwrap_or(PACK_DICT);
    outs.push(Out { path: p, z: zs::compress_raw(&raw, Some(id))?, old: 0, new: raw.len() });
    edit_staged(rf, outs, work, ACTOR_INFO, true, |b| {
        let mut y: Byml = Byml::parse(b)?;
        row(&mut y)?;
        y.write()
    })?;
    for l in crate::hints::languages(rf)? {
        edit_staged(rf, outs, work, &l, true, texts)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{inner_peer, need_model, pack, size_peer, stage};
    use crate::child_wallet::{CAPS, SETTING, TIERS};
    use crate::ainb::{start, Ainb};
    use crate::byml::{Byml, Node};
    use crate::dungeon_text::NAMES;
    use crate::modpack::Host;
    use crate::msbt::{self, Msbt};
    use crate::pickup_pack::build::pool_of;
    use crate::pickup_pack::closure::{actor_file, chain, is_byml, norm, texts, Chain, Pool, COMPONENTS};
    use crate::pickup_pack::pack_of;
    use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO};
    use crate::pickup_pack::sizes::{file_size, pack_size};
    use crate::romfs::Romfs;
    use crate::rsizetable::{self, Rst};
    use crate::sarc::{self, Entry};
    use crate::settings::Settings;
    use crate::slice::data::Data;
    use crate::slice::edit::{build_for, Built};
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::staging::{edit_staged, grow_out, Out};
    use std::collections::BTreeSet as BS;
    use std::path::{Path as P, PathBuf as PB};

    const SMALL: &str = TIERS[0];
    const MEDIUM: &str = TIERS[1];
    const ANIM: &str = "Item_Wallet_Small_Animation";
    const MARK: &str = "OotrrTest_ChainMark";

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    fn game() -> Option<Romfs> {
        root().map(|p| Romfs::open(&p).unwrap())
    }

    fn scratch(tag: &str) -> PB {
        let p: PB = std::env::temp_dir().join(format!("ocw-{tag}"));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn medium(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pack_of(MEDIUM)).unwrap()).unwrap()
    }

    fn staged(rf: &mut Romfs, tag: &str) -> Vec<Out> {
        let w: PB = scratch(tag);
        let mut outs: Vec<Out> = Vec::new();
        stage(rf, &w, &mut outs).unwrap();
        outs
    }

    fn one<'a>(outs: &'a [Out], path: &str) -> &'a Out {
        let v: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
        assert_eq!(v.len(), 1, "{path} staged {} times", v.len());
        v[0]
    }

    fn table(rf: &mut Romfs, outs: &[Out], path: &str) -> Byml {
        match outs.iter().find(|o| o.path == path) {
            Some(o) => Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap(),
            None => rf.read_byml(path).unwrap(),
        }
    }

    fn rows_named<'a>(y: &'a Byml, name: &str) -> Vec<&'a Node> {
        y.root.as_arr().unwrap().iter().filter(|r| rows::id(r) == Some(name)).collect()
    }

    fn text<'a>(n: &'a Node, k: &str) -> Option<&'a str> {
        n.get(k).and_then(Node::as_str)
    }

    fn anims(n: &Node) -> Vec<String> {
        n.get("AnimationResources").and_then(Node::as_arr).unwrap_or(&[]).iter().filter_map(|r| text(r, "ModelProjectName").map(str::to_string)).collect()
    }

    fn file_of(c: &Chain, k: &str) -> String {
        norm(c.comps.get(k).unwrap_or_else(|| panic!("the actor has no {k}"))).unwrap()
    }

    fn names(rf: &mut Romfs, o: &Out) -> Msbt {
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        msbt::parse(&sarc::get(&es, NAMES).unwrap().data).unwrap()
    }

    #[test]
    fn the_pack_is_the_medium_pack_as_the_small_wallet_with_its_own_model_animation_and_a_200_rupee_cap() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack(&medium(&mut rf)).unwrap();
        assert!(sarc::get(&es, &actor_file(SMALL)).is_some());
        assert!(sarc::get(&es, &actor_file(MEDIUM)).is_none());
        for e in &es {
            assert!(!e.name.contains(MEDIUM), "{}", e.name);
            if is_byml(&e.data) {
                let t: Vec<String> = texts(&e.data).unwrap();
                assert!(t.iter().all(|s| !s.contains(MEDIUM)), "{} still names the medium wallet: {t:?}", e.name);
            }
        }
        let p: Pool = pool_of(&[es.clone()]).unwrap();
        let c: Chain = chain(&p, SMALL).unwrap();
        for k in ["ModelInfoRef", "AnimationRef", "GameParameterTableRef"] {
            let f: String = file_of(&c, k);
            assert!(f.contains(SMALL), "{k} points at {f}");
            assert!(p.get(&f).is_some(), "{k} points at {f}, which is not in the pack");
        }
        let mi: Byml = p.byml(&file_of(&c, "ModelInfoRef")).unwrap();
        assert_eq!(text(&mi.root, "FmdbName"), Some(SMALL));
        assert_eq!(text(&mi.root, "ModelProjectName"), Some(SMALL));
        let a: Vec<String> = anims(&p.byml(&file_of(&c, "AnimationRef")).unwrap().root);
        assert!(a.iter().any(|x| x == ANIM), "{a:?}");
        let pouch: String = file_of(&c, "PouchContentRef");
        assert!(p.get(&pouch).is_some(), "{pouch} is not in the pack");
        let gt: Byml = p.byml(&file_of(&c, "GameParameterTableRef")).unwrap();
        let ex: String = gt.root.get(COMPONENTS).and_then(|x| text(x, "ExpansionMaxNumActor")).and_then(norm).unwrap();
        assert_eq!(p.byml(&ex).unwrap().root.get("MaxNum"), Some(&Node::I32(CAPS[0])), "{ex}");
    }

    #[test]
    fn stage_pushes_the_small_wallet_pack_and_writes_no_model_or_texture() {
        let Some(mut rf) = game() else { return };
        assert!(!rf.has(&pack_of(SMALL)).unwrap());
        let outs: Vec<Out> = staged(&mut rf, "s2");
        let o: &Out = one(&outs, &pack_of(SMALL));
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        assert!(sarc::get(&es, &actor_file(SMALL)).is_some());
        let bad: Vec<&str> = outs.iter().map(|o| o.path.as_str()).filter(|p| p.starts_with("Model/") || p.starts_with("Tex/")).collect();
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn stage_gives_the_small_wallet_one_actor_row_with_its_model_heaps_and_animation_and_keeps_its_pouch_row() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, "s3");
        one(&outs, ACTOR_INFO);
        let ai: Byml = table(&mut rf, &outs, ACTOR_INFO);
        let r: Vec<&Node> = rows_named(&ai, SMALL);
        assert_eq!(r.len(), 1);
        assert_eq!(text(r[0], "ModelProjectName"), Some(SMALL));
        for k in [rows::HEAP, "PreActorRenderInfoHeapSize"] {
            let n: i64 = crate::shelf::actor::int(r[0], k).unwrap_or(0);
            assert!(n > 0, "{k} is {n}");
        }
        let a: Vec<String> = anims(r[0]);
        assert!(a.iter().any(|x| x == ANIM), "{a:?}");
        let ga: Byml = table(&mut rf, &outs, GAME_ACTOR_INFO);
        assert_eq!(rows_named(&ga, SMALL).len(), 1);
        let pi: Byml = table(&mut rf, &outs, POUCH_INFO);
        let pr: Vec<&Node> = rows_named(&pi, SMALL);
        assert_eq!(pr.len(), 1);
        assert_eq!(text(pr[0], "MaxNumGameData"), Some("Rupee"));
        assert_eq!(pr[0].get("AfterExpansionMaxNum"), Some(&Node::I32(CAPS[0])));
    }

    #[test]
    fn stage_chains_its_row_and_text_edits_onto_outs_already_staged_for_the_same_files() {
        let Some(mut rf) = game() else { return };
        let w: PB = scratch("s3c");
        let l: String = crate::hints::languages(&rf).unwrap()[0].clone();
        let mut outs: Vec<Out> = Vec::new();
        edit_staged(&mut rf, &mut outs, &w, ACTOR_INFO, true, |raw| {
            let mut y: Byml = Byml::parse(raw)?;
            let r: &mut Node = y.root.as_arr_mut().unwrap().iter_mut().find(|r| rows::id(r) == Some(TIERS[2])).unwrap();
            r.set("CalcRadius", Node::F32(77.0));
            y.write()
        })
        .unwrap();
        edit_staged(&mut rf, &mut outs, &w, &l, true, |raw| {
            let mut es: Vec<Entry> = sarc::parse(raw)?;
            let mut m: Msbt = msbt::parse(&sarc::get(&es, NAMES).unwrap().data)?;
            m.add_raw(MARK, b"m\0".to_vec())?;
            sarc::set(&mut es, NAMES, m.write()?);
            sarc::write(&es)
        })
        .unwrap();
        stage(&mut rf, &w, &mut outs).unwrap();
        one(&outs, ACTOR_INFO);
        let ai: Byml = table(&mut rf, &outs, ACTOR_INFO);
        assert_eq!(rows_named(&ai, TIERS[2])[0].get("CalcRadius"), Some(&Node::F32(77.0)));
        let r: Vec<&Node> = rows_named(&ai, SMALL);
        assert_eq!(r.len(), 1);
        assert!(crate::shelf::actor::int(r[0], rows::HEAP).unwrap_or(0) > 0);
        let o: Out = one(&outs, &l).clone();
        let m: Msbt = names(&mut rf, &o);
        assert!(m.raw(MARK).is_some(), "{l}");
        assert!(m.raw(&format!("{SMALL}_GetMessage")).is_some(), "{l}");
    }

    #[test]
    fn stage_gives_every_language_a_small_wallet_get_message_and_caption_unlike_the_medium_wallet() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, "s4");
        let ls: Vec<String> = crate::hints::languages(&rf).unwrap();
        assert!(!ls.is_empty());
        for l in &ls {
            let o: Out = one(&outs, l).clone();
            let m: Msbt = names(&mut rf, &o);
            for t in ["GetMessage", "GetCaption"] {
                let s: Option<&[u8]> = m.raw(&format!("{SMALL}_{t}"));
                assert!(s.is_some(), "{l} has no {SMALL}_{t}");
                assert_ne!(s, m.raw(&format!("{MEDIUM}_{t}")), "{l}: {t} is the medium wallet's");
            }
        }
    }

    #[test]
    fn the_size_pass_sizes_the_new_pack_and_every_file_in_it_at_least_as_a_new_file_needs() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, "s6");
        let base: Rst = rsizetable::load(&mut rf).unwrap();
        let mut t: Rst = base.clone();
        for o in &outs {
            grow_out(&mut rf, &mut t, o).unwrap();
        }
        let o: &Out = one(&outs, &pack_of(SMALL));
        let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let have: Option<u32> = t.get(&pack_of(SMALL));
        assert!(have.is_some_and(|s| s >= pack_size(raw.len()).unwrap()), "the pack has {have:?}");
        assert!(sarc::get(&es, &actor_file(SMALL)).is_some());
        let m: Vec<Entry> = medium(&mut rf);
        let mut peers: Vec<(String, usize)> = es.iter().filter(|e| base.get(&e.name).is_some()).map(|e| (e.name.clone(), e.data.len())).collect();
        peers.extend(es.iter().filter_map(|e| inner_peer(&e.name)).filter(|p| base.get(p).is_some()).map(|p| {
            let n: usize = sarc::get(&m, &p).unwrap_or_else(|| panic!("{p} is not in the medium pack")).data.len();
            (p, n)
        }));
        let mut short: Vec<String> = Vec::new();
        for e in &es {
            let need: u32 = file_size(&base, &peers, &e.name, e.data.len()).unwrap();
            let got: Option<u32> = t.get(&e.name);
            if got.is_none_or(|g| g < need) {
                short.push(format!("{} has {got:?}, needs {need}", e.name));
            }
        }
        assert!(short.is_empty(), "{short:?}");
    }

    #[test]
    fn the_size_peer_of_the_small_wallet_pack_is_the_medium_wallet_pack() {
        assert_eq!(size_peer(&pack_of(SMALL)), Some(pack_of(MEDIUM)));
        assert_eq!(size_peer(&pack_of(MEDIUM)), None);
        assert_eq!(size_peer(&pack_of(TIERS[2])), None);
        assert_eq!(size_peer(&actor_file(SMALL)), None);
    }

    #[test]
    fn the_stage_refuses_a_game_without_the_small_wallet_model_and_names_the_file() {
        let e: String = need_model(false).unwrap_err().to_string();
        assert!(e.contains("Model/Item_Wallet_Small.Item_Wallet_Small.bfres.zs"), "{e}");
        assert!(need_model(true).is_ok());
    }

    #[test]
    fn the_inner_peer_of_a_small_wallet_file_is_the_medium_wallet_file() {
        assert_eq!(inner_peer("Component/ModelInfo/Item_Wallet_Small.engine__component__ModelInfo.bgyml").as_deref(), Some("Component/ModelInfo/Item_Wallet_Medium.engine__component__ModelInfo.bgyml"));
        assert_eq!(inner_peer("Component/Physics/Dummy.engine__component__PhysicsParam.bgyml"), None);
    }

    fn heavy() -> bool {
        let want: Option<String> = std::env::var(ootrr_game::test_romfs::TESTS).ok();
        let on: bool = want.is_some_and(|v| v.split(',').any(|g| matches!(g.trim(), "all" | "child_wallet")));
        if !on {
            eprintln!("skipped: heavy child wallet build, set OOTRR_TESTS=all");
        }
        on
    }

    fn files(dir: &P, at: &str, out: &mut BS<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd {
            let e: std::fs::DirEntry = e.unwrap();
            let n: String = format!("{at}{}", e.file_name().to_string_lossy());
            if e.file_type().unwrap().is_dir() {
                files(&e.path(), &format!("{n}/"), out);
            } else {
                out.insert(n);
            }
        }
    }

    fn art(b: &Built) -> BS<String> {
        let mut out: BS<String> = BS::new();
        for d in ["Model", "Tex"] {
            files(&b.root.join("romfs").join(d), &format!("{d}/"), &mut out);
        }
        out
    }

    fn plugged(a: &Ainb) -> Vec<String> {
        start::tests::plugged(a).into_iter().map(|x| x.0).collect()
    }

    fn built(r: &P, s: &Settings, tag: &str) -> Built {
        let d: Data = Data::load().unwrap();
        let g: Generated = generate_data(&d, s, "child wallet look", &GenOpts::default()).unwrap();
        let load: PB = scratch(tag);
        build_for(&g.seed_file, r, &load, "cw", Host::Eden).unwrap()
    }

    #[test]
    fn a_built_mod_with_the_child_wallet_ships_its_pack_and_no_new_art_and_without_it_ships_no_pack() {
        if !heavy() {
            return;
        }
        let Some(r) = root() else { return };
        let mut s: Settings = Settings::default();
        s.set(SETTING, crate::settings::Value::Bool(true)).unwrap();
        s.set("shuffle_chests", crate::settings::Value::s("all")).unwrap();
        let mut off: Settings = s.clone();
        off.set(SETTING, crate::settings::Value::Bool(false)).unwrap();
        let yes: Built = built(&r, &s, "b7on");
        let no: Built = built(&r, &off, "b7off");
        let rel: PB = pack_of(SMALL).split('/').fold(PB::new(), |a, x| a.join(x));
        assert!(yes.root.join("romfs").join(&rel).is_file());
        assert!(!no.root.join("romfs").join(&rel).is_file());
        let extra: Vec<String> = art(&yes).difference(&art(&no)).cloned().collect();
        assert!(extra.is_empty(), "{extra:?}");
        let m: PB = start::MODULE.split('/').fold(yes.root.join("romfs"), |a, x| a.join(x));
        let a: Ainb = Ainb::parse(&std::fs::read(&m).unwrap()).unwrap();
        let p: Vec<String> = plugged(&a);
        assert!(p.iter().all(|x| !x.contains(&format!("/{SMALL}."))), "{p:?}");
        let _ = std::fs::remove_dir_all(yes.root.parent().unwrap());
        let _ = std::fs::remove_dir_all(no.root.parent().unwrap());
    }
}
