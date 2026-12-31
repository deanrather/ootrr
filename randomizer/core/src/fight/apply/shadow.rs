use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::sync::Arc;

use super::flatten_actor;
use crate::byml::Byml as By;
use crate::custom_enemies::pack::{self as pk, Made, Tables};
use crate::error::{Error as E, Res};
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub(super) fn changed(before: &[Entry], after: &[Entry], path: &str) -> Res<bool> {
    let of = |es: &[Entry]| -> Res<Option<By>> { es.iter().find(|e| e.name == path).map(|e| By::parse(&e.data)).transpose() };
    Ok(of(before)? != of(after)?)
}

pub(super) fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, m: &mut Made, t: &mut Tables, edited: &BS<String>) -> Res<()> {
    if edited.is_empty() {
        return Ok(());
    }
    let index: Arc<BM<String, Vec<String>>> = rf.actor_parents()?;
    let actors: BS<&String> = edited.iter().filter_map(|p| index.get(p)).flatten().collect();
    for actor in actors {
        flatten_pack(rf, have, rst, m, t, actor, edited)?;
    }
    Ok(())
}

fn flatten_pack(
    rf: &mut Romfs,
    have: &dyn Fn(&str) -> Option<Vec<u8>>,
    rst: &Rst,
    m: &mut Made,
    t: &mut Tables,
    actor: &str,
    edited: &BS<String>,
) -> Res<()> {
    let own: String = pk::actor_file(actor);
    let pack: String = pk::pack_of(actor);
    let at: Option<usize> = m.outs.iter().position(|o| o.path == pack);
    let z: Vec<u8> = match at {
        Some(i) => m.outs[i].z.clone(),
        None => pk::read_z(rf, have, &pack)?,
    };
    let mut es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&z)?)?;
    let stale = |es: &[Entry]| -> bool { es.iter().any(|e| e.name != own && edited.contains(&e.name)) };
    if !stale(&es) {
        return Ok(());
    }
    flatten_actor(&mut es, &own)?;
    if stale(&es) {
        return Err(E::Msg(format!("fight editor: {pack} still holds an old copy of an edited enemy")));
    }
    let prior: Option<Out> = at.map(|i| m.outs.remove(i));
    let floor: u32 = m.sizes.iter().filter(|s| s.0 == pack).map(|s| s.1).max().unwrap_or(0);
    m.sizes.retain(|s| s.0 != pack);
    let near = |p: &str| -> Option<Vec<u8>> { if p == pack { Some(z.clone()) } else { have(p) } };
    pk::stage_in_place_with_peers_heap(rf, &near, rst, m, t, actor, &[], 0, |_, _| Ok(es))?;
    if let (Some(old), Some(o)) = (prior, m.outs.iter_mut().find(|o| o.path == pack)) {
        o.old = old.old;
    }
    if let Some(s) = m.sizes.iter_mut().find(|s| s.0 == pack) {
        s.1 = s.1.max(floor);
    }
    m.grown.retain(|g| g.0 != own);
    pk::size_new(rf, &near, rst, m, actor, actor, &[&own])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::Node as Nd;
    use crate::fight::apply::{stage_many, Note};
    use crate::fight::recipe::Recipe;
    use crate::pickup_pack::rows;
    use crate::rsizetable;

    const KEESE: &str = "Enemy_Keese";
    const HOLDERS: [&str; 7] =
        ["Enemy_Guay", "Enemy_Guay_Boss", "Enemy_Guay_Fixed", "Enemy_Guay_Flock", "Enemy_Keese_Fire", "Enemy_Keese_Ice", "Enemy_Keese_Truth"];

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").is_dir() {
            eprintln!("skipped: no game folder at {}", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn shipped(enemy: &str) -> Recipe {
        let r: Recipe = crate::custom_enemies::shipped_in_place().unwrap().into_iter().find(|r| r.enemy == enemy).unwrap();
        r.resolve_layers(None, true, false, &[]).unwrap()
    }

    fn unpack(rf: &mut Romfs, z: &[u8]) -> Vec<Entry> {
        sarc::parse(&rf.zs.decompress(z).unwrap()).unwrap()
    }

    fn vanilla(rf: &mut Romfs, actor: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap()
    }

    fn root(es: &[Entry], path: &str) -> Nd {
        By::parse(&es.iter().find(|e| e.name == path).unwrap().data).unwrap().root
    }

    fn component(es: &[Entry], actor: &str, key: &str) -> Option<Nd> {
        let mut path: String = pk::actor_file(actor);
        while let Some(e) = es.iter().find(|e| e.name == path) {
            let r: Nd = By::parse(&e.data).unwrap().root;
            if let Some(v) = r.get("Components").and_then(|c| c.get(key)) {
                return Some(v.clone());
            }
            path = super::super::resolve_ref(r.get("$parent").and_then(Nd::as_str)?)?;
        }
        None
    }

    fn assert_flat(rf: &mut Romfs, rst: &Rst, made: &Made, actor: &str) {
        let pack: String = pk::pack_of(actor);
        let own: String = pk::actor_file(actor);
        let outs: Vec<&Out> = made.outs.iter().filter(|o| o.path == pack).collect();
        assert_eq!(outs.len(), 1, "{actor}: staged packs");
        let es: Vec<Entry> = unpack(rf, &outs[0].z);
        assert!(!es.iter().any(|e| e.name == pk::actor_file(KEESE)), "{actor}: still holds the Keese actor file");
        let parent: Option<String> = root(&es, &own).get("$parent").and_then(Nd::as_str).map(str::to_string);
        assert!(!parent.as_deref().is_some_and(|p| p.contains(KEESE)), "{actor}: {parent:?}");
        let after: Rst = sized(rf, rst, made);
        let len: usize = es.iter().find(|e| e.name == own).unwrap().data.len();
        for (p, n) in [(&pack, outs[0].new), (&own, len)] {
            let got: u32 = after.get(p).unwrap();
            assert!(got >= rst.get(p).unwrap_or(0) && got as usize > n, "{actor}: {p} size {got} for {n} bytes");
        }
    }

    fn sized(rf: &mut Romfs, rst: &Rst, made: &Made) -> Rst {
        let mut t: Rst = rst.clone();
        pk::sized(rf, &mut t, made).unwrap();
        t
    }

    #[test]
    fn bug_shadow_a_staged_keese_leaves_no_old_copy_of_its_actor_file_in_any_other_pack() {
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let index: Arc<BM<String, Vec<String>>> = rf.actor_parents().unwrap();
        assert_eq!(index[&pk::actor_file(KEESE)], HOLDERS);
        let keese: Recipe = shipped(KEESE);
        let (made, _): (Made, Vec<Note>) = stage_many(&mut rf, &none, &rst, &[&keese]).unwrap();
        let info: &Out = made.outs.iter().find(|o| o.path == rows::ACTOR_INFO).unwrap();
        let info: By = By::parse(&rf.zs.decompress(&info.z).unwrap()).unwrap();
        let was: By = By::parse(&rf.read_zs(rows::ACTOR_INFO).unwrap()).unwrap();
        for actor in HOLDERS {
            assert_flat(&mut rf, &rst, &made, actor);
            let before: Vec<Entry> = vanilla(&mut rf, actor);
            let out: &Out = made.outs.iter().find(|o| o.path == pk::pack_of(actor)).unwrap();
            let after: Vec<Entry> = unpack(&mut rf, &out.z);
            let own: String = pk::actor_file(actor);
            for e in &after {
                assert!(e.name == own || before.iter().any(|b| b.name == e.name && b.data == e.data), "{actor}: {} changed", e.name);
            }
            for b in before.iter().filter(|b| !after.iter().any(|e| e.name == b.name)) {
                assert!(b.name.starts_with("Actor/"), "{actor}: lost {}", b.name);
            }
            let flat: Nd = root(&after, &own);
            let Some(Nd::Map(comps)) = flat.get("Components") else { panic!("{actor}: no Components") };
            for (k, v) in comps {
                assert_eq!(component(&before, actor, k).as_ref(), Some(v), "{actor}: {k}");
            }
            for key in ["ModelProjectName", "FmdbName"] {
                assert_eq!(rows::find(&info, actor).unwrap().get(key), rows::find(&was, actor).unwrap().get(key), "{actor}: {key}");
            }
            assert!(rows::own_heap(&info, actor).unwrap() >= rows::own_heap(&was, actor).unwrap(), "{actor}: heap");
        }
    }

    #[test]
    fn bug_shadow_siblings_edited_before_with_or_after_the_keese_keep_their_own_edits() {
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (keese, fire): (Recipe, Recipe) = (shipped(KEESE), shipped("Enemy_Keese_Fire"));
        let (one, _): (Made, Vec<Note>) = stage_many(&mut rf, &none, &rst, &[&fire]).unwrap();
        let had = |p: &str| -> Option<Vec<u8>> { one.outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        let (after, _): (Made, Vec<Note>) = stage_many(&mut rf, &had, &rst, &[&keese]).unwrap();
        let fire_pack: String = pk::pack_of("Enemy_Keese_Fire");
        assert!(!after.outs.iter().any(|o| o.path == fire_pack));
        let (both, _): (Made, Vec<Note>) = stage_many(&mut rf, &none, &rst, &[&keese, &fire]).unwrap();
        let (first, _): (Made, Vec<Note>) = stage_many(&mut rf, &none, &rst, &[&keese]).unwrap();
        let seen = |p: &str| -> Option<Vec<u8>> { first.outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        let next: Rst = sized(&mut rf, &rst, &first);
        let (last, _): (Made, Vec<Note>) = stage_many(&mut rf, &seen, &next, &[&fire]).unwrap();
        let own: String = pk::actor_file("Enemy_Keese_Fire");
        let alone: u32 = sized(&mut rf, &rst, &one).get(&own).unwrap();
        let want: Nd = root(&unpack(&mut rf, &one.outs.iter().find(|o| o.path == fire_pack).unwrap().z), &own);
        for (made, table) in [(&both, &rst), (&last, &next)] {
            assert_flat(&mut rf, table, made, "Enemy_Keese_Fire");
            assert!(sized(&mut rf, table, made).get(&own).unwrap() >= alone);
            let es: Vec<Entry> = unpack(&mut rf, &made.outs.iter().find(|o| o.path == fire_pack).unwrap().z);
            assert_eq!(root(&es, &own), want);
        }
    }

    #[test]
    fn bug_shadow_a_pack_staged_unflattened_in_the_same_call_is_replaced_once() {
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let mut bare: Recipe = shipped("Enemy_Keese_Fire");
        bare.changes.clear();
        let keese: Recipe = shipped(KEESE);
        let (made, _): (Made, Vec<Note>) = stage_many(&mut rf, &none, &rst, &[&bare, &keese]).unwrap();
        assert_flat(&mut rf, &rst, &made, "Enemy_Keese_Fire");
        let out: &Out = made.outs.iter().find(|o| o.path == pk::pack_of("Enemy_Keese_Fire")).unwrap();
        assert_eq!(out.old, rf.read_zs(&out.path).unwrap().len());
    }

    #[test]
    fn shadow_every_pack_that_holds_an_enemy_parent_can_drop_it() {
        let Some(mut rf) = game() else { return };
        let index: Arc<BM<String, Vec<String>>> = rf.actor_parents().unwrap();
        let mut n: usize = 0;
        for (parent, actors) in index.iter().filter(|(p, _)| p.starts_with("Actor/Enemy_")) {
            for actor in actors {
                let mut es: Vec<Entry> = vanilla(&mut rf, actor);
                flatten_actor(&mut es, &pk::actor_file(actor)).unwrap();
                assert!(!es.iter().any(|e| e.name == *parent), "{actor} keeps {parent}");
                n += 1;
            }
        }
        assert!(n > 50, "{n}");
    }
}
