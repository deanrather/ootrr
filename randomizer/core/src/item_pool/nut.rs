use std::path::Path as P;

use crate::bombchu_bag::actor::COUNT;
use crate::bombchu_bag::text::MESSAGES;
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt, Tok};
use crate::pickup_pack::actor::{own_name_ref, pouch_file, NAME_REF, POUCH_REF};
use crate::pickup_pack::closure::{actor_file, chain, local, norm, Chain, Pool, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, ACTOR_NAME, GAME_ACTOR_INFO, POUCH_INFO};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::staging::Out;
use crate::zs;

pub const ITEM: &str = "Deku Nut (1)";
pub const ACTOR: &str = "OOTRR_Item_DekuNut_One";
pub const BASE: &str = "TBox_DekuNutBundle";
const SINGLE: &str = "Item_DekuNut";
const TABLES: [&str; 3] = [ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO];
const TEXTS: [(&str, &str); 5] = [("Name", "Name"), ("Caption", "Caption"), ("ShopCaption", "Caption"), ("GetMessage", "GetMessage"), ("GetCaption", "GetCaption")];

fn bad(m: String) -> E {
    E::Msg(format!("single nut: {m}"))
}

pub fn wanted(seed: &SeedFile, received: &[String]) -> bool {
    [&seed.placements, &seed.named, &seed.kits].into_iter().flat_map(|m| m.values()).chain(received).any(|i| i == ITEM)
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = vec![pack_of(BASE)];
    out.extend(TABLES.iter().map(|t| t.to_string()));
    out
}

pub fn pack_peer(path: &str) -> Option<String> {
    (path == pack_of(ACTOR)).then(|| pack_of(BASE))
}

fn single(r: &mut Node) -> Res<()> {
    if !matches!(r.get(COUNT), Some(Node::I32(_))) {
        return Err(bad(format!("{BASE} has no {COUNT}, the game files differ")));
    }
    r.set(COUNT, Node::I32(1));
    Ok(())
}

fn pack(base: &[Entry]) -> Res<Vec<Entry>> {
    let mut p: Pool = Pool::default();
    p.add_pack(base)?;
    let own: Chain = chain(&p, BASE)?;
    let old: String = own.comps.get(POUCH_REF).and_then(|r| norm(r)).ok_or_else(|| bad(format!("{BASE} has no {POUCH_REF}")))?;
    let mut pouch: Byml = p.byml(&old)?;
    single(&mut pouch.root)?;
    let mut actor: Byml = p.byml(&actor_file(BASE))?;
    let m: &mut Node = actor.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{BASE} has no components")))?;
    m.set(NAME_REF, Node::Str(own_name_ref(ACTOR)));
    m.set(POUCH_REF, Node::Str(local(&pouch_file(ACTOR))));
    let gone: [String; 2] = [old, actor_file(BASE)];
    let mut out: Vec<Entry> = base.iter().filter(|e| !gone.contains(&e.name)).cloned().collect();
    out.push(Entry { name: pouch_file(ACTOR), data: pouch.write()? });
    out.push(Entry { name: actor_file(ACTOR), data: actor.write()? });
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn row(t: &mut Byml, table: &str) -> Res<()> {
    let mut r: Node = rows::pouch_row(rows::need(t, BASE, table)?, ACTOR);
    if table == ACTOR_INFO {
        r.set(ACTOR_NAME, Node::Str(ACTOR.to_string()));
    }
    if table == POUCH_INFO {
        single(&mut r)?;
    }
    rows::insert(t, r)?;
    Ok(())
}

fn words(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let b: Vec<u8> = sarc::get(&es, MESSAGES).ok_or_else(|| bad(format!("a message archive has no {MESSAGES}")))?.data.clone();
    let mut m: Msbt = msbt::parse(&b)?;
    for (to, from) in TEXTS {
        let t: Vec<Tok> = m.text(&format!("{SINGLE}_{from}"))?;
        m.put_tokens(&format!("{ACTOR}_{to}"), &t)?;
    }
    sarc::set(&mut es, MESSAGES, m.write()?);
    sarc::write(&es)
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    let path: String = pack_of(ACTOR);
    if rf.has(&path)? || late.iter().any(|o| o.path == path) {
        return Err(bad(format!("{path} exists already")));
    }
    let z: Vec<u8> = rf.read(&pack_of(BASE))?;
    let id: u32 = crate::flow_locations::dict_id(&z).unwrap_or(PACK_DICT);
    let raw: Vec<u8> = sarc::write(&pack(&sarc::parse(&rf.zs.decompress(&z)?)?)?)?;
    late.push(Out { path, z: zs::compress_raw(&raw, Some(id))?, old: 0, new: raw.len() });
    for t in TABLES {
        crate::story_skip::stage_late_file(rf, late, work, t, |b| {
            let mut y: Byml = Byml::parse(b)?;
            row(&mut y, t)?;
            y.write()
        })?;
    }
    for l in crate::hints::languages(rf)? {
        crate::story_skip::stage_late_file(rf, late, work, &l, words)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pickup_pack::actor::AS_INFO_REF;

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn count(r: &Node) -> Option<&Node> {
        r.get(COUNT)
    }

    #[test]
    fn feat_only_a_seed_with_a_single_nut_stages_it() {
        let mut seed: SeedFile = SeedFile::new("s", &crate::settings::Settings::default(), "g", Default::default()).unwrap();
        assert!(!wanted(&seed, &["Deku Nuts (5)".to_string()]) && wanted(&seed, &[ITEM.to_string()]));
        seed.placements.insert("KF Midos Top Left Chest".to_string(), ITEM.to_string());
        assert!(wanted(&seed, &[]));
    }

    #[test]
    fn feat_a_single_nut_and_five_seeds_hand_out_their_exact_counts() {
        let Some(mut rf) = real() else { return };
        let mut late: Vec<Out> = Vec::new();
        stage(&mut rf, &mut late, &std::env::temp_dir().join("ootrr_nut_no_work")).unwrap();
        let mut get = |path: &str| -> Vec<u8> { rf.zs.decompress(&late.iter().find(|o| o.path == path).unwrap().z).unwrap() };
        let pouches: Byml = Byml::parse(&get(POUCH_INFO)).unwrap();
        for (actor, n, of) in [(ACTOR, 1, SINGLE), ("TBox_DekuSeedBundle", 5, "Item_DekuSeed")] {
            let r: &Node = rows::need(&pouches, actor, POUCH_INFO).unwrap();
            assert_eq!(count(r), Some(&Node::I32(n)), "{actor}");
            assert_eq!(r.get("BundleActor").and_then(Node::as_str), Some(crate::bombchu_bag::actor_path(of).as_str()), "{actor}");
        }
        assert_eq!(count(rows::need(&pouches, "Obj_DekuNut", POUCH_INFO).unwrap()), Some(&Node::I32(1)));
        assert_eq!(count(rows::need(&pouches, BASE, POUCH_INFO).unwrap()), Some(&Node::I32(3)));
        assert!(TABLES.iter().all(|t| rows::sorted(&Byml::parse(&get(t)).unwrap()).unwrap()));
        let es: Vec<Entry> = sarc::parse(&get(&pack_of(ACTOR))).unwrap();
        let mut p: Pool = Pool::default();
        p.add_pack(&es).unwrap();
        let ch: Chain = chain(&p, ACTOR).unwrap();
        assert_eq!(ch.comps[NAME_REF], own_name_ref(ACTOR));
        assert_eq!(ch.comps[AS_INFO_REF], "?Component/ASInfo/Item_GetDemo.engine__component__ASInfo.bgyml");
        assert_eq!(count(&p.byml(&norm(&ch.comps[POUCH_REF]).unwrap()).unwrap().root), Some(&Node::I32(1)));
        assert!(es.iter().all(|e| e.name.len() <= crate::item_pool::cures::MAX_PATH));
    }

    #[test]
    fn feat_a_shop_sells_the_single_nut_from_its_staged_pack() {
        let Some(mut rf) = real() else { return };
        let mut late: Vec<Out> = Vec::new();
        stage(&mut rf, &mut late, &std::env::temp_dir().join("ootrr_nut_no_work")).unwrap();
        let base: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_nut_shelf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for o in &late {
            let p: std::path::PathBuf = base.join(&o.path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, &o.z).unwrap();
        }
        let n: String = crate::shelf::shelf_name(ACTOR, 10);
        let sh: crate::shelf::actor::Shelf = crate::shelf::actor::make(&mut rf, Some(&base), ACTOR, None, &n, 10).unwrap();
        assert_eq!(sh.who, ACTOR);
        let l: String = crate::hints::languages(&rf).unwrap().remove(0);
        let mals: Vec<u8> = rf.zs.decompress(&late.iter().find(|o| o.path == l).unwrap().z).unwrap();
        crate::shelf::text::archive(&mals, &[sh.who]).unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn feat_every_language_names_the_single_nut_as_the_game_does() {
        let Some(mut rf) = real() else { return };
        for l in crate::hints::languages(&rf).unwrap() {
            let es: Vec<Entry> = sarc::parse(&words(&rf.read_zs(&l).unwrap()).unwrap()).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, MESSAGES).unwrap().data).unwrap();
            for (to, from) in TEXTS {
                let t: Vec<Tok> = m.text(&format!("{ACTOR}_{to}")).unwrap();
                assert!(!t.is_empty() && t == m.text(&format!("{SINGLE}_{from}")).unwrap(), "{l} {to}");
            }
        }
    }
}
