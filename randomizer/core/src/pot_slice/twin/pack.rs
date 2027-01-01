//! The actor class of a gold twin: the game's pack with the actor file under the twin's name and
//! a model info that names the gold project, plus a copy of each table row of the game's actor.
//! The twin respawns like the `_Respawn` pots of the game, which differ from the plain pots in
//! three things: the game data setting, the death parameter and the missing `IsRespawn`.

use std::path::Path as P;

use super::{Kind, Look};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::pickup_pack::actor::MODEL_REF;
use crate::pickup_pack::build::pool_of;
use crate::pickup_pack::closure::{actor_file, chain, local, norm, Pool, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::write::start;
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::{edit_staged, Out};
use crate::zs;

pub const PROJECT: &str = "ModelProjectName";
pub const FMDB: &str = "FmdbName";
pub const SETTING: &str = "ActorGameDataSetting";
pub const ALWAYS: &str = "?Component/ActorGameDataSetting/AlwaysRespawn.game__component__ActorGameDataSetting.bgyml";
pub const DEATH: &str = "DeathRef";
pub const DESTRUCTION: &str = "DestructionRef";
/// The pot the respawning setup is taken from, and the two death files it carries for it.
pub const DONOR: &str = "Obj_Pot_A_02_Respawn";
pub const DEATHS: [&str; 2] = [
    "Component/DeathParam/Obj_AllowDeathDuringEventIfNotAffiliationAIGroup_AlwaysRespawn.game__component__DeathParam.bgyml",
    "Component/DeathParam/Obj_AllowDeathDuringEventIfNotAffiliationAIGroup.game__component__DeathParam.bgyml",
];
pub const TABLES: [&str; 2] = [ACTOR_INFO, GAME_ACTOR_INFO];

pub fn info_path(name: &str) -> String {
    format!("Component/ModelInfo/{name}.engine__component__ModelInfo.bgyml")
}

/// The game file whose size-table entry the twin's actor file is sized from.
pub fn inner_peer(path: &str) -> Option<String> {
    super::looks().find_map(|l| {
        if actor_file(&l.name()) == path {
            return Some(actor_file(l.kind.from));
        }
        l.kind.debris.filter(|_| debris_path(&l.name()) == path).map(|d| debris_path(d.param))
    })
    .or_else(|| super::chest::inner_peer(path))
}

pub fn debris_path(name: &str) -> String {
    format!("Destruction/{name}.engine__component__DestructionParam.bgyml")
}

fn debris(p: &Pool, l: &Look, comps: &std::collections::BTreeMap<String, String>) -> Res<Option<Vec<u8>>> {
    let k: &Kind = l.kind;
    let Some(d) = k.debris else { return Ok(None) };
    let file: String = comps.get(DESTRUCTION).and_then(|r| norm(r)).ok_or_else(|| bad(k, "has no debris"))?;
    if file != debris_path(d.param) {
        return Err(bad(k, "breaks by another debris file"));
    }
    let mut y: Byml = p.byml(&file)?;
    if y.root.get(PROJECT).and_then(|v| v.as_str()) != Some(k.project) || y.root.get(FMDB).and_then(|v| v.as_str()) != Some(d.fmdb) {
        return Err(bad(k, "breaks into another model"));
    }
    y.root.set(PROJECT, Node::Str(l.project()));
    Ok(Some(y.write()?))
}

fn bad(k: &Kind, what: &str) -> E {
    E::Msg(format!("gold twins: {} {what}, the game files differ", k.from))
}

/// The death files of the respawning pot, after a check that it is set up as expected.
pub fn deaths(rf: &mut Romfs) -> Res<Vec<Entry>> {
    let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(DONOR))?)?;
    let c = chain(&pool_of(&[es.clone()])?, DONOR)?.comps;
    if c.get(SETTING).map(|s| s.as_str()) != Some(ALWAYS) || c.get(DEATH).map(|s| s.as_str()) != Some(local(DEATHS[0]).as_str()) {
        return Err(E::Msg(format!("gold twins: {DONOR} is not set up to always respawn, the game files differ")));
    }
    DEATHS.iter().map(|d| sarc::get(&es, d).cloned().ok_or_else(|| E::Msg(format!("gold twins: {DONOR} has no {d}, the game files differ")))).collect()
}

/// The twin's pack, made from the pack of the game's actor and the death files of `deaths`.
pub fn twin(src: &[Entry], l: &Look, deaths: &[Entry]) -> Res<Vec<Entry>> {
    let (k, name): (&Kind, String) = (l.kind, l.name());
    let p: Pool = pool_of(&[src.to_vec()])?;
    let comps: std::collections::BTreeMap<String, String> = chain(&p, k.from)?.comps;
    let file: String = comps.get(MODEL_REF).and_then(|r| norm(r)).ok_or_else(|| bad(k, "has no model"))?;
    let shards: Option<Vec<u8>> = debris(&p, l, &comps)?;
    let mut info: Byml = p.byml(&file)?;
    if info.root.get(PROJECT).and_then(|v| v.as_str()) != Some(k.project) || info.root.get(FMDB).and_then(|v| v.as_str()) != Some(k.fmdb) {
        return Err(bad(k, "shows another model"));
    }
    info.root.set(PROJECT, Node::Str(l.project()));
    let (from, to): (String, String) = (actor_file(k.from), actor_file(&name));
    let mut es: Vec<Entry> = src.to_vec();
    if let Some(taken) = [to.clone(), info_path(&name), debris_path(&name)].into_iter().find(|f| sarc::get(&es, f).is_some()) {
        return Err(bad(k, &format!("already has a gold twin in its pack ({taken})")));
    }
    let e: &mut Entry = es.iter_mut().find(|e| e.name == from).ok_or_else(|| bad(k, "has no actor file in its pack"))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    let c: &mut Node = y.root.get_mut(COMPONENTS).ok_or_else(|| bad(k, "has no components"))?;
    c.set(MODEL_REF, Node::Str(local(&info_path(&name))));
    if k.breaks() {
        c.set(SETTING, Node::Str(ALWAYS.to_string()));
        c.set(DEATH, Node::Str(local(DEATHS[0])));
    }
    if shards.is_some() {
        c.set(DESTRUCTION, Node::Str(local(&debris_path(&name))));
    }
    e.name = to;
    e.data = y.write()?;
    sarc::set(&mut es, &info_path(&name), info.write()?);
    if let Some(b) = shards {
        sarc::set(&mut es, &debris_path(&name), b);
    }
    for d in deaths.iter().filter(|_| k.breaks()) {
        sarc::set(&mut es, &d.name, d.data.clone());
    }
    Ok(es)
}

pub fn add_rows(y: &mut Byml, table: &str, looks: &[Look]) -> Res<()> {
    for l in looks {
        let (k, name): (&Kind, String) = (l.kind, l.name());
        if rows::find(y, &name).is_some() {
            return Err(E::Msg(format!("gold twins: {name} already has a row in {table}")));
        }
        let mut r: Node = rows::pouch_row(rows::need(y, k.from, table)?, &name);
        if table == ACTOR_INFO {
            if r.get(PROJECT).and_then(|v| v.as_str()) != Some(k.project) {
                return Err(bad(k, "has an actor row that names another model"));
            }
            r.set(PROJECT, Node::Str(l.project()));
        } else if k.breaks() {
            r.remove(rows::RESPAWN);
        }
        rows::insert(y, r)?;
    }
    Ok(())
}

pub fn add_tags(t: &mut Table, looks: &[Look]) -> Res<()> {
    for l in looks {
        let name: String = l.name();
        if t.find(&name).is_some() {
            return Err(E::Msg(format!("gold twins: the tag table already holds {name}")));
        }
        let own: Vec<String> = t.tags_of(l.kind.from);
        if !own.is_empty() {
            t.insert(&name, &own)?;
        }
    }
    Ok(())
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, looks: &[Look]) -> Res<()> {
    let ds: Vec<Entry> = if looks.iter().any(|l| l.kind.breaks()) { deaths(rf)? } else { Vec::new() };
    for l in looks {
        let path: String = pack_of(&l.name());
        if rf.has(&path)? {
            return Err(E::Msg(format!("gold twins: the game already ships {}", l.name())));
        }
        if outs.iter().any(|o| o.path == path) {
            return Err(E::Msg(format!("gold twins: the pack of {} would be written twice", l.name())));
        }
        let src: String = pack_of(l.kind.from);
        let id: u32 = dict_id(&rf.read(&src)?).unwrap_or(PACK_DICT);
        let mut es: Vec<Entry> = twin(&sarc::parse(&start(rf, Some(&work.to_path_buf()), &src)?)?, l, &ds)?;
        super::smash::patch_twin(&mut es)?;
        let raw: Vec<u8> = sarc::write(&es)?;
        outs.push(Out { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? });
    }
    for table in TABLES {
        edit_staged(rf, outs, work, table, true, |raw| {
            let mut y: Byml = Byml::parse(raw)?;
            add_rows(&mut y, table, looks)?;
            y.write()
        })?;
    }
    edit_staged(rf, outs, work, TAG, true, |raw| {
        let mut t: Table = Table::parse(raw)?;
        add_tags(&mut t, looks)?;
        t.write()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pickup_pack::closure::Chain;
    use crate::pot_slice::twin::{looks, KINDS};

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn src_again(rf: &mut Romfs, k: &Kind) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pack_of(k.from)).unwrap()).unwrap()
    }

    #[test]
    fn every_twin_class_but_the_tall_grass_has_an_empty_drop_table_named_none() {
        let Some(mut rf) = real() else { return };
        let list = |y: &Byml, k: &str| -> Vec<String> { y.root.get(k).and_then(|v| v.as_arr()).unwrap_or(&[]).iter().filter_map(|v| v.as_str()).filter_map(norm).collect() };
        let mut packs: usize = 0;
        for name in KINDS.iter().flat_map(|k| [k.from.to_string(), format!("{}{}", k.from, crate::pot_slice::data::RESPAWN)]) {
            if !rf.has(&pack_of(&name)).unwrap() {
                assert!(name.ends_with(crate::pot_slice::data::RESPAWN), "{name}");
                continue;
            }
            packs += 1;
            let pool: Pool = pool_of(&[sarc::parse(&rf.read_zs(&pack_of(&name)).unwrap()).unwrap()]).unwrap();
            let mut param: Byml = pool.byml(&norm(&chain(&pool, &name).unwrap().comps["DropRef"]).unwrap()).unwrap();
            while param.root.get("DropTableResourceList").is_none() {
                param = pool.byml(&norm(param.root.get("$parent").and_then(|v| v.as_str()).unwrap()).unwrap()).unwrap();
            }
            let tables: Vec<Byml> = list(&param, "DropTableResourceList").iter().map(|t| pool.byml(t).unwrap()).collect();
            let none: Vec<&Byml> = tables.iter().filter(|t| t.root.get("DropTableName").and_then(|v| v.as_str()) == Some(crate::enemy_insanity::give::NO_DROP)).collect();
            if name == crate::pot_slice::rocks::TALL_GRASS {
                let held: Vec<&str> = tables.iter().filter_map(|t| t.root.get("DropTableName").and_then(|v| v.as_str())).collect();
                assert!(none.is_empty() && !held.is_empty() && held.iter().all(|t| t.starts_with("DropTable_Bug")), "{name} {held:?}");
                continue;
            }
            assert_eq!(none.len(), 1, "{name}");
            let subs: Vec<String> = list(none[0], "SubTableList");
            assert!(!subs.is_empty(), "{name}");
            for s in subs {
                assert_eq!(pool.byml(&s).unwrap().root.get("Items").and_then(|v| v.as_arr()).map(|v| v.len()), Some(0), "{name} {s}");
            }
        }
        assert_eq!(packs, 19);
    }

    #[test]
    fn feat_a_moth_is_the_butterfly_with_another_model_project() {
        let Some(mut rf) = real() else { return };
        for l in looks().filter(|l| !l.kind.breaks()) {
            let k: &Kind = l.kind;
            let src: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(k.from)).unwrap()).unwrap();
            let es: Vec<Entry> = twin(&src, &l, &[]).unwrap();
            assert_eq!(es.len(), src.len() + 1, "{}", l.name());
            let (old, new): (Chain, Chain) = (chain(&pool_of(&[src]).unwrap(), k.from).unwrap(), chain(&pool_of(&[es.clone()]).unwrap(), &l.name()).unwrap());
            let diff: Vec<&String> = new.comps.iter().filter(|(c, v)| old.comps.get(*c) != Some(*v)).map(|(c, _)| c).collect();
            assert_eq!(diff, [MODEL_REF], "{}", l.name());
            let y: Byml = Byml::parse(&sarc::get(&es, &info_path(&l.name())).unwrap().data).unwrap();
            assert_eq!(y.root.get(PROJECT).and_then(|v| v.as_str()), Some(l.project().as_str()));
        }
    }

    #[test]
    fn each_twin_is_the_game_s_actor_with_another_model_project_that_always_respawns() {
        let Some(mut rf) = real() else { return };
        let ds: Vec<Entry> = deaths(&mut rf).unwrap();
        assert_eq!(ds.len(), DEATHS.len());
        for l in looks().filter(|l| l.kind.breaks()) {
            let k: &Kind = l.kind;
            let src: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(k.from)).unwrap()).unwrap();
            let es: Vec<Entry> = twin(&src, &l, &ds).unwrap();
            let fresh: usize = ds.iter().filter(|e| sarc::get(&src, &e.name).is_none()).count();
            assert_eq!(es.len(), src.len() + 2 + fresh, "{}", k.from);
            assert!(ds.iter().all(|e| sarc::get(&es, &e.name).unwrap().data == e.data), "{}", k.from);
            assert!(sarc::get(&es, &actor_file(k.from)).is_none());
            for e in src.iter().filter(|e| e.name != actor_file(k.from)) {
                assert_eq!(sarc::get(&es, &e.name).unwrap().data, e.data, "{} {}", k.from, e.name);
            }
            let (old, new): (Chain, Chain) = (chain(&pool_of(&[src]).unwrap(), k.from).unwrap(), chain(&pool_of(&[es.clone()]).unwrap(), &l.name()).unwrap());
            let diff: Vec<&String> = new.comps.iter().filter(|(c, v)| old.comps.get(*c) != Some(*v)).map(|(c, _)| c).collect();
            assert_eq!(diff, [SETTING, DEATH, DESTRUCTION, MODEL_REF], "{}", k.from);
            let d: crate::pot_slice::twin::Debris = k.debris.unwrap();
            assert_eq!(new.comps[DESTRUCTION], local(&debris_path(&l.name())), "{}", k.from);
            assert_eq!(inner_peer(&debris_path(&l.name())), Some(debris_path(d.param)), "{}", k.from);
            let (was, now): (Byml, Byml) = (Byml::parse(&sarc::get(&es, &debris_path(d.param)).unwrap().data).unwrap(), Byml::parse(&sarc::get(&es, &debris_path(&l.name())).unwrap().data).unwrap());
            assert_eq!(now.root.get(PROJECT).and_then(|v| v.as_str()), Some(l.project().as_str()), "{}", k.from);
            assert_eq!(now.root.get(FMDB).and_then(|v| v.as_str()), Some(d.fmdb), "{}", k.from);
            let mut back: Byml = now.clone();
            back.root.set(PROJECT, Node::Str(k.project.to_string()));
            assert!(back.root == was.root, "{} debris differs from the game's in more than its model project", k.from);
            assert_eq!((new.comps[SETTING].as_str(), new.comps[DEATH].clone()), (ALWAYS, local(DEATHS[0])));
            let mut x: crate::pickup_persist::Extra = crate::pickup_persist::Extra::default();
            x.add_pack(&l.name(), &sarc::write(&es).unwrap()).unwrap();
            let v: crate::pickup_persist::Verdict = crate::pickup_persist::verdict_with(&mut rf, &std::collections::HashMap::new(), &x, &l.name()).unwrap();
            assert_eq!((v.respawn, v.setting.as_str(), v.table.as_str()), (false, crate::pickup_persist::ALWAYS, "Default_AlwaysRespawn"), "{}", k.from);
            let ch: Vec<Byml> = crate::pickup_persist::chain(&mut rf, &v.table).unwrap();
            for r in ["LifeDepleted", "Burned", "Exploded", "Frozen", "PickedUp"] {
                assert!(!crate::pickup_persist::cell_of(&ch, r).dead, "{} {r}", k.from);
            }
            assert_eq!(old.comps.len(), new.comps.len());
            let y: Byml = Byml::parse(&sarc::get(&es, &info_path(&l.name())).unwrap().data).unwrap();
            assert_eq!(y.root.get(PROJECT).and_then(|v| v.as_str()), Some(l.project().as_str()));
            assert_eq!(y.root.get(FMDB).and_then(|v| v.as_str()), Some(k.fmdb));
            assert!(twin(&es, &l, &ds).is_err());
            let mut both: Vec<Entry> = src_again(&mut rf, k);
            sarc::set(&mut both, &debris_path(&l.name()), Vec::new());
            assert!(matches!(twin(&both, &l, &ds), Err(E::Msg(m)) if m.contains("already has a gold twin") && m.contains(&debris_path(&l.name()))));
        }
    }

    #[test]
    fn a_twin_pack_is_refused_when_it_is_staged_twice_and_every_packed_file_gets_a_size() {
        let Some(mut rf) = real() else { return };
        let all: Vec<Look> = looks().collect();
        let work: std::path::PathBuf = std::env::temp_dir().join("ootrr-twin-pack-guard-none");
        let mut outs: Vec<Out> = Vec::new();
        stage(&mut rf, &work, &mut outs, &all).unwrap();
        let paths: std::collections::BTreeSet<&str> = outs.iter().map(|o| o.path.as_str()).collect();
        assert_eq!(paths.len(), outs.len(), "a file is written twice");
        let mut table: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        for o in &outs {
            crate::staging::grow_out(&mut rf, &mut table, o).unwrap();
        }
        for l in &all {
            let name: String = l.name();
            assert!(table.get(&pack_of(&name)).is_some() && table.get(&actor_file(&name)).is_some() && table.get(&info_path(&name)).is_some(), "{name}");
            if l.kind.debris.is_some() {
                assert!(inner_peer(&debris_path(&name)).is_some_and(|p| table.get(&p).is_some()), "{name} has no debris peer");
                assert!(table.get(&debris_path(&name)).is_some(), "{name} has no debris size");
            }
        }
        let first: String = all[0].name();
        assert!(matches!(stage(&mut rf, &work, &mut outs, &all[..1]), Err(E::Msg(m)) if m.contains("written twice") && m.contains(&first)));
        let mut y: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        add_rows(&mut y, ACTOR_INFO, &all[..1]).unwrap();
        assert!(matches!(add_rows(&mut y, ACTOR_INFO, &all[..1]), Err(E::Msg(m)) if m.contains("already has a row") && m.contains(&first)));
    }

    #[test]
    fn the_tables_gain_one_row_per_twin_and_keep_every_other_row() {
        let Some(mut rf) = real() else { return };
        let all: Vec<Look> = looks().collect();
        let mut at: Vec<Vec<usize>> = Vec::new();
        for table in TABLES {
            let was: Byml = rf.read_byml(table).unwrap();
            let mut y: Byml = was.clone();
            add_rows(&mut y, table, &all).unwrap();
            assert!(rows::sorted(&y).unwrap());
            let (a, b): (&[Node], &[Node]) = (was.root.as_arr().unwrap(), y.root.as_arr().unwrap());
            assert_eq!(b.len(), a.len() + all.len());
            let names: Vec<String> = all.iter().map(|l| l.name()).collect();
            let kept: Vec<&Node> = b.iter().filter(|r| !rows::id(r).is_some_and(|i| names.iter().any(|n| n == i))).collect();
            assert!(kept.iter().zip(a.iter()).all(|(x, z)| *x == z));
            for l in &all {
                let k: &Kind = l.kind;
                let (mut mine, theirs): (Node, &Node) = (rows::find(&y, &l.name()).unwrap().clone(), rows::find(&y, k.from).unwrap());
                mine.set(rows::ROW_ID, Node::Str(k.from.to_string()));
                if table == ACTOR_INFO {
                    assert_eq!(mine.get(PROJECT).and_then(|v| v.as_str()), Some(l.project().as_str()));
                    mine.set(PROJECT, Node::Str(k.project.to_string()));
                } else if k.breaks() {
                    assert!(mine.get(rows::RESPAWN).is_none() && theirs.get(rows::RESPAWN) == Some(&Node::Bool(true)), "{}", k.from);
                    mine.set(rows::RESPAWN, Node::Bool(true));
                }
                assert_eq!(&mine, theirs, "{}", k.from);
            }
            at.push(names.iter().map(|n| b.iter().position(|r| rows::id(r) == Some(n.as_str())).unwrap()).collect());
            assert!(add_rows(&mut y, table, &all).is_err());
        }
        assert_eq!(at[0], at[1], "the two actor tables must stay row for row");
        let mut t: Table = Table::parse(&rf.read_zs(TAG).unwrap()).unwrap();
        let before: Table = t.clone();
        add_tags(&mut t, &all).unwrap();
        for l in &all {
            assert_eq!(t.tags_of(&l.name()), before.tags_of(l.kind.from), "{}", l.name());
        }
        assert!(Table::parse(&t.write().unwrap()).unwrap() == t);
    }
}
