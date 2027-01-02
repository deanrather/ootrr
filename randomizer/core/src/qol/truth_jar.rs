use crate::ageless::utility::selector;
use crate::ainb::build::Spec;
use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{set_int, tags_as};
use crate::difficulty::backup::{feed, MAT33, MAT34, PLACE, READY, SPLIT, WAKE};
use crate::difficulty::regen::IDLE;
use crate::difficulty::size_spawn::wild_holder_entry;
use crate::difficulty::spawn::{holder_of, CREATE, HELD, OVER};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::pickup_pack::actor::{pouch_file, ANIM_REF, AS_INFO_REF, AS_REF, MODEL_REF, NAME_REF, POUCH_ACTOR, POUCH_REF};
use crate::pickup_pack::closure::{actor_file, norm, work, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, ACTOR_NAME, GAME_ACTOR_INFO, POUCH_INFO, ROW_ID};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::qol::{bunny, source, stack, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const NAME: &str = "Obj_C_TruthMagic";
pub const FROM: &str = "Obj_MagicJar_Small";
pub const KEY: &str = "OotrrTruthMagic";
pub const AMOUNT: &str = "MPRecover";
pub const MAGIC: i32 = 10;
pub const TABLE_REF: &str = "GameParameterTableRef";
pub const CURE: &str = "CureParam";
pub const EMITS: &str = "IsPickedUpEmitXlinkKey";
pub const EMIT_KEY: &str = "PickedUpEmitXlinkKey";
pub const BLANK: [&str; 4] = ["LiftableRef", "LocalDepthShadowRef", "ModelBindRef", MODEL_REF];
pub const GONE: [&str; 6] = [AS_INFO_REF, AS_REF, ANIM_REF, "ELinkRef", "SLinkRef", "XLinkRef"];
pub const LOOKS: [&str; 7] = ["AnimationResources", "ELinkUserName", "FmdbName", "ModelAabbMax", "ModelAabbMin", "ModelProjectName", "SLinkUserName"];
pub const RENDER_HEAP: &str = "PreActorRenderInfoHeapSize";
pub const GET_EVENT: &str = "IsEnableGetEvent";
pub const MANY_EVENTS: &str = "PlayGetEventManyTimes";

fn bad(m: String) -> E {
    E::Msg(format!("mask of truth: {m}"))
}

pub fn cure_file(name: &str) -> String {
    format!("GameParameter/CureParam/{name}.game__pouchcontent__CureParam.bgyml")
}

pub fn table_file(name: &str) -> String {
    format!("GameParameter/GameParameterTable/{name}.engine__actor__GameParameterTable.bgyml")
}

pub fn peer(path: &str) -> Option<String> {
    (path == pack_of(NAME)).then(|| pack_of(FROM))
}

pub fn sources() -> Vec<String> {
    vec![pack_of(FROM), ACTOR_INFO.to_string(), GAME_ACTOR_INFO.to_string(), POUCH_INFO.to_string(), TAG.to_string()]
}

fn file(es: &[Entry], path: &str) -> Res<Byml> {
    Byml::parse(&sarc::get(es, path).ok_or_else(|| bad(format!("the magic jar pack has no {path}")))?.data)
}

fn parts<'a>(y: &'a mut Byml, path: &str) -> Res<&'a mut Node> {
    y.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{path} has no components")))
}

fn rename(n: &mut Node, key: &str) -> Res<()> {
    let to: String = n.get(key).and_then(Node::as_str).filter(|v| v.contains(FROM)).ok_or_else(|| bad(format!("the magic jar has no {key} of its own")))?.replace(FROM, NAME);
    n.set(key, Node::Str(to));
    Ok(())
}

pub fn pack(raw: &[u8]) -> Res<Vec<u8>> {
    let es: Vec<Entry> = sarc::parse(raw)?;
    let olds: [String; 4] = [actor_file(FROM), pouch_file(FROM), cure_file(FROM), table_file(FROM)];
    let mut actor: Byml = file(&es, &olds[0])?;
    let mut pouch: Byml = file(&es, &olds[1])?;
    let mut cure: Byml = file(&es, &olds[2])?;
    let mut table: Byml = file(&es, &olds[3])?;
    let mut drop: Vec<String> = olds.to_vec();
    let c: &mut Node = parts(&mut actor, &olds[0])?;
    for k in BLANK.iter().chain(GONE.iter()) {
        drop.extend(c.get(k).and_then(Node::as_str).and_then(norm));
    }
    for k in GONE {
        c.remove(k);
    }
    for k in BLANK {
        c.set(k, Node::Str(String::new()));
    }
    for k in [NAME_REF, POUCH_REF, TABLE_REF] {
        rename(c, k)?;
    }
    rename(parts(&mut table, &olds[3])?, CURE)?;
    if cure.root.get(AMOUNT).is_none() {
        return Err(bad(format!("{} has no {AMOUNT}", olds[2])));
    }
    set_int(&mut cure.root, AMOUNT, MAGIC);
    pouch.root.remove(EMIT_KEY);
    pouch.root.set(EMITS, Node::Bool(false));
    pouch.root.set(GET_EVENT, Node::Bool(false));
    pouch.root.set(MANY_EVENTS, Node::Bool(false));
    pouch.root.set(POUCH_ACTOR, Node::Str(work(&actor_file(NAME))));
    let mut out: Vec<Entry> = es.into_iter().filter(|e| !drop.contains(&e.name)).collect();
    for (name, y) in [(actor_file(NAME), actor), (pouch_file(NAME), pouch), (cure_file(NAME), cure), (table_file(NAME), table)] {
        out.push(Entry { name, data: y.write()? });
    }
    sarc::write(&out)
}

fn copy_row(raw: &[u8], table: &str, edit: impl FnOnce(&mut Node)) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    if rows::find(&y, NAME).is_some() {
        return Err(bad(format!("{table} already holds {NAME}")));
    }
    let mut r: Node = rows::need(&y, FROM, table)?.clone();
    r.set(ROW_ID, Node::Str(NAME.to_string()));
    edit(&mut r);
    rows::insert(&mut y, r)?;
    y.write()
}

pub fn info_row(raw: &[u8]) -> Res<Vec<u8>> {
    copy_row(raw, ACTOR_INFO, |r| {
        for k in LOOKS {
            r.remove(k);
        }
        set_int(r, RENDER_HEAP, 0);
        r.set(ACTOR_NAME, Node::Str(NAME.to_string()));
    })
}

pub fn game_row(raw: &[u8]) -> Res<Vec<u8>> {
    copy_row(raw, GAME_ACTOR_INFO, |_| {})
}

pub fn pouch_row(raw: &[u8]) -> Res<Vec<u8>> {
    copy_row(raw, POUCH_INFO, |r| set_int(r, AMOUNT, MAGIC))
}

pub fn tag_row(raw: &[u8]) -> Res<Vec<u8>> {
    let mut t: Table = Table::parse(raw)?;
    tags_as("mask of truth", &mut t, FROM, NAME)?;
    t.write()
}

pub fn holder_pack(raw: &[u8], actor: &str) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let path: String = holder_of(actor);
    let mut y: Byml = Byml::parse(&sarc::get(&es, &path).ok_or_else(|| bad(format!("the player pack has no {path}")))?.data)?;
    let held: &mut Node = y.root.get_mut(HELD).ok_or_else(|| bad(format!("{path} has no {HELD}")))?;
    if held.get(KEY).is_some() {
        return Err(bad(format!("{path} already holds {KEY}")));
    }
    held.set(KEY, wild_holder_entry(1, true));
    sarc::set(&mut es, &path, y.write()?);
    sarc::write(&es)
}

fn text(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

pub fn add_create(a: &mut Ainb, prefix: &str) -> Res<usize> {
    let name: Vec<u8> = text(a, NAME);
    let key: Vec<u8> = text(a, KEY);
    a.add_node(&Spec::node(CREATE, &format!("{prefix} create")).prop(1, "ExecuteEveryFrame", vec![0; 4]).constant(3, "ActorFileName", name).constant(0, "Index", vec![0; 4]).constant(3, "Key", key))
}

pub fn add_wake(a: &mut Ainb, prefix: &str) -> Res<usize> {
    let key: Vec<u8> = text(a, KEY);
    let ready: usize = a.add_node(&Spec::query(READY, &format!("{prefix} ready")).constant(3, "Key", key.clone()).out(1, "IsExist"))?;
    let place: usize = a.add_node(&Spec::query(PLACE, &format!("{prefix} place")).out_ptr("Mat34F", MAT34))?;
    let split: usize = a.add_node(&Spec::query(SPLIT, &format!("{prefix} split")).linked_ptr("Matrix34f", MAT34, place).out(4, "Translation").spare_ptr("Rotation", MAT33))?;
    feed(a, place, split, "Mat34F")?;
    let wake: usize = a.add_node(
        &Spec::node(WAKE, &format!("{prefix} wake"))
            .prop(1, "ExecuteEveryFrame", vec![1, 0, 0, 0])
            .prop(1, "IsForeachActor", vec![0; 4])
            .constant(0, "Index", vec![0; 4])
            .constant(3, "Key", key)
            .linked(4, "Pos", split, 0)
            .idle(4, "Scale", 1f32.to_le_bytes().repeat(3))
            .idle_ptr("OverwriteParam", OVER)
            .idle_ptr("Rot", MAT33),
    )?;
    feed(a, split, wake, "Translation")?;
    let asleep: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} asleep")))?;
    selector(a, &format!("{prefix} show"), ready, wake, asleep)
}

pub fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, have: Have) -> Res<()> {
    for (path, actor) in bunny::PACKS {
        stack(rf, outs, have, path, |raw| holder_pack(raw, actor))?;
    }
    stack(rf, outs, have, ACTOR_INFO, info_row)?;
    stack(rf, outs, have, GAME_ACTOR_INFO, game_row)?;
    stack(rf, outs, have, POUCH_INFO, pouch_row)?;
    stack(rf, outs, have, TAG, tag_row)?;
    let z: Vec<u8> = source(rf, have, &pack_of(FROM))?;
    let id: u32 = dict_id(&z).unwrap_or(PACK_DICT);
    let raw: Vec<u8> = pack(&rf.zs.decompress(&z)?)?;
    outs.push(Out { path: pack_of(NAME), z: zs::compress_raw(&raw, Some(id))?, old: 0, new: raw.len() });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pickup_pack::actor::AUTO_GET;
    use crate::qol;
    use crate::rsizetable::{self, Rst};
    use crate::staging;

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn staged(rf: &mut Romfs) -> Vec<Out> {
        qol::stage(rf, &qol::Opts { mask_effects: true, ..qol::Opts::default() }, &|_: &str| None).unwrap()
    }

    fn one<'a>(outs: &'a [Out], path: &str) -> &'a Out {
        let hits: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
        assert_eq!(hits.len(), 1, "{path} is staged once");
        hits[0]
    }

    fn plain(rf: &mut Romfs, outs: &[Out], path: &str) -> Vec<u8> {
        rf.zs.decompress(&one(outs, path).z).unwrap()
    }

    fn number(n: &Node, k: &str) -> Option<i64> {
        match n.get(k) {
            Some(Node::I32(v)) => Some(i64::from(*v)),
            Some(Node::U32(v)) => Some(i64::from(*v)),
            _ => None,
        }
    }

    #[test]
    fn the_jar_pack_gives_ten_magic_and_shows_nothing() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        let es: Vec<Entry> = sarc::parse(&plain(&mut rf, &outs, &pack_of(NAME))).unwrap();
        assert!(es.iter().all(|e| !e.name.ends_with(".bgyml") || Byml::parse(&e.data).is_ok()));
        let cure: Byml = file(&es, &cure_file(NAME)).unwrap();
        assert_eq!(number(&cure.root, AMOUNT), Some(10));
        let actor: Byml = file(&es, &actor_file(NAME)).unwrap();
        let c: &Node = actor.root.get(COMPONENTS).unwrap();
        for k in BLANK {
            assert_eq!(c.get(k).and_then(Node::as_str), Some(""), "{k} is off, or the jar takes the base's own");
        }
        let base: Byml = file(&es, &actor_file(crate::pickup_pack::BASE)).unwrap();
        for k in GONE {
            assert!(c.get(k).is_none() && base.root.get(COMPONENTS).unwrap().get(k).is_none(), "{k}");
        }
        for (k, f) in [(POUCH_REF, pouch_file(NAME)), (TABLE_REF, table_file(NAME)), ("PhysicsRef", "Component/Physics/Obj_MagicJar_Small.engine__component__PhysicsParam.bgyml".to_string())] {
            let r: String = norm(c.get(k).and_then(Node::as_str).unwrap()).unwrap();
            assert_eq!(r, f);
            assert!(sarc::get(&es, &r).is_some(), "{r} is in the pack");
        }
        let table: Byml = file(&es, &table_file(NAME)).unwrap();
        assert_eq!(table.root.get(COMPONENTS).unwrap().get(CURE).and_then(Node::as_str).and_then(norm), Some(cure_file(NAME)));
        let pouch: Byml = file(&es, &pouch_file(NAME)).unwrap();
        assert_eq!(pouch.root.get(AUTO_GET), Some(&Node::Bool(true)));
        assert_eq!(pouch.root.get(EMITS), Some(&Node::Bool(false)));
        assert_eq!(pouch.root.get(GET_EVENT), Some(&Node::Bool(false)));
        assert_eq!(pouch.root.get(MANY_EVENTS), Some(&Node::Bool(false)));
        assert_eq!(pouch.root.get("IsAutoSaveAfterPlayGet"), Some(&Node::Bool(false)));
        assert_eq!(pouch.root.get("IsNotOpenStockNumDisplay"), Some(&Node::Bool(true)));
        assert!(pouch.root.get(EMIT_KEY).is_none());
        for f in [actor_file(FROM), pouch_file(FROM), cure_file(FROM), table_file(FROM)] {
            assert!(sarc::get(&es, &f).is_none(), "{f}");
        }
    }

    #[test]
    fn the_jar_has_one_row_in_every_actor_table_and_the_old_rows_stay() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        let mut at: Vec<usize> = Vec::new();
        for (t, edit) in [(ACTOR_INFO, info_row as fn(&[u8]) -> Res<Vec<u8>>), (GAME_ACTOR_INFO, game_row), (POUCH_INFO, pouch_row)] {
            let raw: Vec<u8> = plain(&mut rf, &outs, t);
            let (was, now): (Byml, Byml) = (rf.read_byml(t).unwrap(), Byml::parse(&raw).unwrap());
            let (old, new): (&[Node], &[Node]) = (was.root.as_arr().unwrap(), now.root.as_arr().unwrap());
            let shelf: usize = new.iter().filter(|r| rows::id(r).is_some_and(|i| i.starts_with("Ootrr_MaskShelf_"))).count();
            assert_eq!(new.len() - shelf, old.len() + 1, "{t}");
            assert!(rows::sorted(&now).unwrap(), "{t}");
            assert_eq!(rows::find(&was, FROM), rows::find(&now, FROM), "{t}");
            at.push(new.iter().position(|r| rows::id(r) == Some(NAME)).unwrap());
            assert!(edit(&raw).is_err(), "{t} refuses a second row");
        }
        assert_eq!(at[0], at[1], "the actor tables stay in step");
        let info: Byml = Byml::parse(&plain(&mut rf, &outs, ACTOR_INFO)).unwrap();
        let r: &Node = rows::find(&info, NAME).unwrap();
        assert!(LOOKS.iter().all(|k| r.get(k).is_none()));
        assert_eq!(number(r, RENDER_HEAP), Some(0));
        let pouch: Byml = Byml::parse(&plain(&mut rf, &outs, POUCH_INFO)).unwrap();
        assert_eq!(number(rows::find(&pouch, NAME).unwrap(), AMOUNT), Some(10));
        let tags: Table = Table::parse(&plain(&mut rf, &outs, TAG)).unwrap();
        assert_eq!(tags.tags_of(NAME), tags.tags_of(FROM));
    }

    #[test]
    fn link_holds_one_jar_that_is_never_made_again_by_itself() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        for (path, actor) in bunny::PACKS {
            let raw: Vec<u8> = plain(&mut rf, &outs, path);
            let es: Vec<Entry> = sarc::parse(&raw).unwrap();
            let old: Vec<Entry> = sarc::parse(&rf.read_zs(path).unwrap()).unwrap();
            let (now, was): (Byml, Byml) = (file(&es, &holder_of(actor)).unwrap(), file(&old, &holder_of(actor)).unwrap());
            let (Node::Map(held), Node::Map(before)) = (now.root.get(HELD).unwrap(), was.root.get(HELD).unwrap()) else { panic!("{actor} holds no actors") };
            assert_eq!(held.len(), before.len() + 1);
            assert!(before.iter().all(|e| held.contains(e)), "{actor} keeps the game's own held actors");
            let e: &Node = now.root.get(HELD).unwrap().get(KEY).unwrap();
            assert_eq!((e.get("IsAutoRecreate"), e.get("IsWildActor")), (Some(&Node::Bool(false)), Some(&Node::Bool(true))));
            assert!(holder_pack(&raw, actor).is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn the_size_table_covers_the_jar_and_its_own_files() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let own: [String; 5] = [pack_of(NAME), actor_file(NAME), pouch_file(NAME), cure_file(NAME), table_file(NAME)];
        assert!(own.iter().all(|p| t.get(p).is_none()));
        let o: &Out = one(&outs, &pack_of(NAME));
        staging::grow_out(&mut rf, &mut t, o).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        assert!(t.get(&own[0]).unwrap() as usize > o.new);
        for p in &own[1..] {
            assert!(t.get(p).unwrap() as usize > sarc::get(&es, p).unwrap().data.len(), "{p}");
        }
    }
}
