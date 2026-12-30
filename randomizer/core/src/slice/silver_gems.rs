use std::collections::BTreeSet as BS;
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::difficulty::hook::{flag, grow_heap, switch, GLOBAL, PARALLEL, SWITCH};
use crate::error::{Error as E, Res};
use crate::pickup_pack::closure::{actor_file, local};
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::ACTOR_INFO;
use crate::romfs::Romfs;
use crate::rsizetable::{self, align, Rst, TABLE_PATH};
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::edit::Built;
use crate::slice::silver::{room, Room};
use crate::slice::silver_box::{load, write};
use crate::slice::silver_rooms::swapped;

pub const GATES: [(&str, &str); 3] = [("IceBlock", "Obj_silverRupeeCounter_05"), ("IceScythe", "Obj_silverRupeeCounter_03"), ("Shortcut", "Obj_silverRupeeCounter_04")];
pub const OLD_AI: &str = "AI/Obj_silverRupeeCounter.root.ainb";
pub const OLD_INFO: &str = "AI/AIInfo/Obj_silverRupeeCounter.engine__actor__AIInfo.bgyml";
pub const ROOT_REF: &str = "RootAIRef";
pub const INFO_REF: &str = "AIInfoRef";
pub const HELD: &str = "QueryGetNonStructGameDataBool";
pub const PLAY: &str = "OneShotASPlay";
pub const PLUG: &str = "QueryLogicGetBool";
pub const IDLE: &str = "ExecuteGenericDummyAction";
pub const VANISH: &str = "Vanish";
pub const HEAP_EXTRA: i32 = 0x8000;
pub const SIZE_EXTRA: u64 = 0x800;
pub const LABEL: &str = "silver gems";
pub const REPORT: &str = "The two Ice Cavern gates and the Shadow Temple scythe shortcut gate light one gem for each Silver Rupee of their room that Link holds.";

pub fn new_ai(gate: &str) -> String {
    format!("AI/{gate}.root.ainb")
}

pub fn new_info(gate: &str) -> String {
    format!("AI/AIInfo/{gate}.engine__actor__AIInfo.bgyml")
}

pub fn new_root(gate: &str) -> String {
    format!("Work/AI/Root/{gate}.root.ain")
}

pub fn flags(r: &Room) -> Vec<&'static str> {
    r.spare.iter().chain(r.solved.first()).copied().collect()
}

pub fn lit(k: usize) -> String {
    format!("SilverRupeeCounter_Loop_{k:02}")
}

pub fn dark(k: usize) -> String {
    format!("SilverRupeeCounter_Empty_{k:02}")
}

pub fn part(k: usize) -> String {
    format!("Count_{k:02}")
}

fn play(a: &mut Ainb, cmd: &str, k: usize) -> Res<usize> {
    let seed: String = format!("ootrr {LABEL} {cmd}");
    let c: Vec<u8> = a.pool.add(cmd).to_le_bytes().to_vec();
    let p: Vec<u8> = a.pool.add(&part(k)).to_le_bytes().to_vec();
    let s: Spec = Spec::node(PLAY, &seed)
        .prop(1, "ExecuteEveryFrame", flag(true))
        .prop(1, "IsIgnoreSameCommand", flag(true))
        .prop(2, "PlayRate", 1.0f32.to_le_bytes().to_vec())
        .prop(3, "ASCommand", c)
        .prop(3, "Partial", p);
    a.add_node(&s)
}

fn gem(a: &mut Ainb, k: usize, name: &str) -> Res<usize> {
    let seed: String = format!("ootrr {LABEL} held {k}");
    let key: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let mut q: Spec = Spec::node(HELD, &seed)
        .prop(1, "DispError", flag(false))
        .prop(1, "OutputOnlyOnEnter", flag(false))
        .constant(0, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
        .constant(1, "IsDirect", flag(false))
        .constant(3, "GameDataFullName", key)
        .out(1, "Value");
    q.role = QUERY;
    let held: usize = a.add_node(&q)?;
    let on: usize = play(a, &lit(k), k)?;
    let off: usize = play(a, &dark(k), k)?;
    a.add_node(&switch(&format!("ootrr {LABEL} switch {k}"), held, on, off))
}

pub fn kid(a: &Ainb, i: usize, name: &str) -> Option<(usize, usize)> {
    a.params[i].plugs.iter().enumerate().find(|(_, p)| a.s(p.b) == name).map(|(at, p)| (at, p.a as usize))
}

pub fn standing(a: &Ainb) -> Res<usize> {
    let hits: Vec<usize> = (0..a.els.len())
        .filter(|&i| a.el_type(i) == SWITCH)
        .filter(|&i| kid(a, i, "Input").is_some_and(|(_, q)| a.el_name(q) == PLUG && a.in_str(q, "PlugName") == Some(VANISH)))
        .collect();
    match hits[..] {
        [i] => Ok(i),
        _ => Err(E::Msg(format!("{LABEL}: the counter's graph should choose by {VANISH} once, found {}", hits.len()))),
    }
}

pub fn graph(raw: &[u8], r: &Room) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let top: usize = standing(&a)?;
    let (at, idle): (usize, usize) = kid(&a, top, "False").ok_or(E::Format("silver gems: the gate has no branch for standing"))?;
    if a.el_name(idle) != IDLE {
        return Err(E::Msg(format!("{LABEL}: the standing gate runs {} where {IDLE} was expected", a.el_name(idle))));
    }
    let mut kids: Vec<usize> = vec![idle];
    for (i, f) in flags(r).iter().enumerate() {
        kids.push(gem(&mut a, i + 1, f)?);
    }
    let seed: String = format!("ootrr {LABEL} all");
    let mut s: Spec = Spec::composite(PARALLEL, &seed).prop(0, "EndPolicy", vec![0; 4]).prop(0, "ResultPolicy", vec![0; 4]);
    for k in &kids {
        s = s.kid(*k, "");
    }
    let all: usize = a.add_node(&s)?;
    a.params[top].plugs[at].a = all as u32;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("{LABEL}: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids {
        return Err(E::Msg(format!("{LABEL}: the written graph does not read back")));
    }
    Ok(out)
}

fn need<'a>(es: &'a [sarc::Entry], path: &str) -> Res<&'a [u8]> {
    sarc::get(es, path).map(|e| e.data.as_slice()).ok_or_else(|| E::Msg(format!("{LABEL}: {path} is missing")))
}

pub fn info(raw: &[u8], gate: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    if y.root.get(ROOT_REF).is_none() {
        return Err(E::Msg(format!("{LABEL}: {OLD_INFO} names no {ROOT_REF}")));
    }
    y.root.set(ROOT_REF, Node::Str(new_root(gate)));
    y.write()
}

pub fn actor(raw: &[u8], gate: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let c: &mut Node = y.root.get_mut("Components").ok_or(E::Format("silver gems: the gate has no components"))?;
    c.set(INFO_REF, Node::Str(local(&new_info(gate))));
    y.write()
}

pub fn pack(raw: &[u8], ai: &[u8], r: &Room, gate: &str) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let who: String = actor_file(gate);
    let info_file: Vec<u8> = info(need(&es, OLD_INFO)?, gate)?;
    let new_actor: Vec<u8> = actor(need(&es, &who)?, gate)?;
    sarc::set(&mut es, &new_ai(gate), graph(ai, r)?);
    sarc::set(&mut es, &new_info(gate), info_file);
    sarc::set(&mut es, &who, new_actor);
    sarc::write(&es)
}

fn size(t: &mut Rst, from: &str, to: &str, old: usize, new: usize) -> Res<()> {
    let was: u32 = t.get(from).ok_or_else(|| E::Msg(format!("{LABEL}: {from} has no size table entry")))?;
    let n: u64 = u64::from(was) + align(new as u64).saturating_sub(align(old as u64)) + SIZE_EXTRA;
    t.set_size(to, u32::try_from(n).map_err(|_| E::Format("silver gems: a size does not fit in 32 bits"))?)?;
    Ok(())
}

pub fn stage(rf: &mut Romfs, base: &P, r: &Room, gate: &str) -> Res<bool> {
    let path: String = pack_of(gate);
    let who: String = actor_file(gate);
    let (ai_to, info_to): (String, String) = (new_ai(gate), new_info(gate));
    let (old, dict): (Vec<u8>, Option<u32>) = load(rf, base, &path)?;
    let olds: Vec<sarc::Entry> = sarc::parse(&old)?;
    if sarc::get(&olds, &ai_to).is_some() {
        return Ok(false);
    }
    let shared: Vec<sarc::Entry> = sarc::parse(&load(rf, base, GLOBAL)?.0)?;
    let ai: &[u8] = need(&shared, OLD_AI)?;
    let new: Vec<u8> = pack(&old, ai, r, gate)?;
    let news: Vec<sarc::Entry> = sarc::parse(&new)?;
    let (table, info_dict): (Vec<u8>, Option<u32>) = load(rf, base, ACTOR_INFO)?;
    let heap: Vec<u8> = grow_heap(&table, &BS::from([gate.to_string()]), HEAP_EXTRA, LABEL)?;
    if heap == table {
        return Err(E::Msg(format!("{LABEL}: {gate} has no heap to grow")));
    }
    let tp: PB = base.join(TABLE_PATH);
    let mut t: Rst = if tp.is_file() { Rst::parse(&rf.zs.decompress(&fs::read(&tp)?)?)? } else { rsizetable::load(rf)? };
    size(&mut t, &path, &path, old.len(), new.len())?;
    size(&mut t, OLD_AI, &ai_to, ai.len(), 2 * need(&news, &ai_to)?.len())?;
    size(&mut t, OLD_INFO, &info_to, need(&olds, OLD_INFO)?.len(), need(&news, &info_to)?.len())?;
    size(&mut t, &who, &who, need(&olds, &who)?.len(), need(&news, &who)?.len())?;
    write(base, ACTOR_INFO, &heap, info_dict)?;
    if let Some(d) = tp.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(&tp, t.to_zs()?)?;
    write(base, &path, &new, dict)?;
    Ok(true)
}

pub fn after(seed: &SeedFile, romfs: &P, mut b: Built) -> Res<Built> {
    let tags: BS<&'static str> = swapped(seed);
    if tags.is_empty() {
        return Ok(b);
    }
    let mut rf: Romfs = Romfs::open(romfs)?;
    let mut made: usize = 0;
    for (tag, gate) in GATES.iter().filter(|g| tags.contains(g.0)) {
        let r: &Room = room(tag).ok_or_else(|| E::Msg(format!("{tag} is not a silver rupee room")))?;
        made += usize::from(stage(&mut rf, &b.root.join("romfs"), r, gate)?);
    }
    if made > 0 {
        b.counts.files += made;
        b.report.push_str(REPORT);
        b.report.push('\n');
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap as BM, HashMap as HM};

    use super::*;
    use crate::pickup_pack::rows;
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::slice::silver::SETTING;

    const LASTS: [&str; 3] = ["IceCavern_Room06_SilverRupeeGet", "IceCavern_Room05_Unlocked", "ShadowTemple_RoomB2FC_Cleared"];
    const PLACED: [usize; 3] = [1, 1, 2];
    const PARTS: usize = 4;

    fn granted(i: usize) -> [&'static str; 5] {
        let [a, b, c, d] = room(GATES[i].0).unwrap().spare;
        [a, b, c, d, LASTS[i]]
    }

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(Romfs::open(&p).unwrap());
        }
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
        None
    }

    fn dir(name: &str) -> PB {
        let p: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target").join(name);
        let _ = fs::remove_dir_all(&p);
        p
    }

    fn files(p: &P) -> BM<String, Vec<u8>> {
        let mut out: BM<String, Vec<u8>> = BM::new();
        let mut todo: Vec<PB> = vec![p.to_path_buf()];
        while let Some(d) = todo.pop() {
            let Ok(l) = fs::read_dir(&d) else { continue };
            for f in l.map(|f| f.unwrap().path()) {
                if f.is_dir() {
                    todo.push(f);
                } else {
                    out.insert(f.strip_prefix(p).unwrap().to_string_lossy().replace('\\', "/"), fs::read(&f).unwrap());
                }
            }
        }
        out
    }

    fn shown(a: &Ainb, held: &BS<&str>) -> Vec<(String, String)> {
        let (_, all): (usize, usize) = kid(a, standing(a).unwrap(), "False").unwrap();
        assert_eq!(a.el_type(all), PARALLEL);
        let mut out: Vec<(String, String)> = Vec::new();
        for p in &a.params[all].plugs {
            let i: usize = p.a as usize;
            if a.el_name(i) == IDLE {
                continue;
            }
            assert_eq!(a.el_type(i), SWITCH);
            let (_, q): (usize, usize) = kid(a, i, "Input").unwrap();
            assert_eq!(a.el_name(q), HELD);
            assert_eq!(a.in_s32(q, "GameDataIndex"), Some(-1));
            assert!(crate::slice::silver_rooms::is_read(a, q, 0));
            let side: &str = if held.contains(a.in_str(q, "GameDataFullName").unwrap()) { "True" } else { "False" };
            let (_, e): (usize, usize) = kid(a, i, side).unwrap();
            assert_eq!(a.el_name(e), PLAY);
            out.push((a.prop_str(e, "ASCommand").unwrap().to_string(), a.prop_str(e, "Partial").unwrap().to_string()));
        }
        out
    }

    fn check_graph(a: &Ainb, gate: usize) {
        assert!(audit(a).is_empty());
        for n in 0..=5 {
            let held: BS<&str> = granted(gate)[..n].iter().copied().collect();
            let want: Vec<(String, String)> = (1..=5).map(|k| (format!("SilverRupeeCounter_{}_{k:02}", if k <= n { "Loop" } else { "Empty" }), format!("Count_{k:02}"))).collect();
            assert_eq!(shown(a, &held), want, "{n} held");
        }
        let (_, all): (usize, usize) = kid(a, standing(a).unwrap(), "False").unwrap();
        assert_eq!(a.params[all].plugs.len(), 6);
        assert_eq!(a.el_name(a.params[all].plugs[0].a as usize), IDLE, "the game's own action stays");
    }

    fn built(rf: &mut Romfs, at: &BM<String, Vec<u8>>, gate: &str) -> Ainb {
        let z: &Vec<u8> = at.get(&pack_of(gate)).expect("the built mod has the gate's pack");
        let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(z).unwrap()).unwrap();
        let y: Byml = Byml::parse(&sarc::get(&es, &actor_file(gate)).unwrap().data).unwrap();
        assert_eq!(y.root.get("Components").and_then(|c| c.get(INFO_REF)).and_then(Node::as_str), Some(local(&new_info(gate)).as_str()));
        let i: Byml = Byml::parse(&sarc::get(&es, &new_info(gate)).unwrap().data).unwrap();
        assert_eq!(i.root.get(ROOT_REF).and_then(Node::as_str), Some(new_root(gate).as_str()));
        Ainb::parse(&sarc::get(&es, &new_ai(gate)).unwrap().data).unwrap()
    }

    fn sizes(t: &Rst) -> HM<String, u32> {
        t.crc.iter().map(|(k, v)| (format!("{k:08x}"), *v)).chain(t.names.iter().map(|(k, v)| (String::from_utf8_lossy(k).to_string(), *v))).collect()
    }

    fn seed(name: &str, on: bool) -> (SeedFile, Built) {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(on)).unwrap();
        s.set("shuffle_freestanding_items", Value::s("all")).unwrap();
        let g: Generated = generate_data(&Data::load().unwrap(), &s, name, &GenOpts::default()).unwrap();
        let load: PB = dir(&name.replace(' ', "_"));
        let b: Built = crate::slice::edit::build_for(&g.seed_file, &ootrr_game::test_romfs::path(), &load, name, crate::modpack::Host::Longshot).unwrap();
        (g.seed_file, b)
    }

    #[test]
    fn the_gem_flags_are_the_ones_the_grants_set_in_order() {
        for (i, (tag, gate)) in GATES.iter().enumerate() {
            let r: &Room = room(tag).unwrap();
            assert_eq!(flags(r), granted(i).to_vec(), "{tag}");
            assert!(r.solved.contains(&LASTS[i]), "{tag}");
            assert!(new_ai(gate) != OLD_AI && new_info(gate) != OLD_INFO, "{gate} keeps the shared files alone");
        }
        let plain: Vec<&str> = crate::slice::silver::rooms().unwrap().iter().filter(|r| matches!(r.hold, crate::slice::silver_rooms::Hold::Gate(..)) && !GATES.iter().any(|g| g.0 == r.tag)).map(|r| r.tag).collect();
        assert_eq!(plain, ["GtgWater"], "its counter is the parent of every other counter pack, so its files stay as they are");
    }

    #[test]
    fn the_games_own_graph_reads_no_held_flag_keeps_its_nodes_and_refuses_a_second_edit() {
        let Some(mut rf) = game() else { return };
        let es: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        let raw: &[u8] = &sarc::get(&es, OLD_AI).unwrap().data;
        let old: Ainb = Ainb::parse(raw).unwrap();
        for (gate, (tag, _)) in GATES.iter().enumerate() {
            let r: &Room = room(tag).unwrap();
            assert!(old.find_els(HELD).iter().all(|&i| !granted(gate).contains(&old.in_str(i, "GameDataFullName").unwrap_or(""))));
            let new: Vec<u8> = graph(raw, r).unwrap();
            check_graph(&Ainb::parse(&new).unwrap(), gate);
            assert!(graph(&new, r).is_err());
            let a: Ainb = Ainb::parse(&new).unwrap();
            for i in 0..old.els.len() {
                let same: bool = old.els[i][..8] == a.els[i][..8];
                assert!(same && old.el_name(i) == a.el_name(i), "{tag}: element {i} of the game's graph is kept");
            }
        }
    }

    #[test]
    fn the_stage_writes_three_files_grows_its_sizes_and_heap_and_a_second_run_changes_nothing() {
        let Some(mut rf) = game() else { return };
        for i in 0..GATES.len() {
            staged(&mut rf, i);
        }
    }

    fn staged(rf: &mut Romfs, i: usize) {
        let (tag, gate): (&str, &str) = GATES[i];
        let (ai, info): (String, String) = (new_ai(gate), new_info(gate));
        let r: &Room = room(tag).unwrap();
        let base: PB = dir("silver_gems_stage");
        assert!(stage(rf, &base, r, gate).unwrap());
        let one: BM<String, Vec<u8>> = files(&base);
        let names: Vec<&str> = one.keys().map(String::as_str).collect();
        let mut want: Vec<String> = vec![pack_of(gate), ACTOR_INFO.to_string(), TABLE_PATH.to_string()];
        want.sort();
        assert_eq!(names, want);
        check_graph(&built(rf, &one, gate), i);
        let olds: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(&pack_of(gate)).unwrap()).unwrap();
        let news: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&one[&pack_of(gate)]).unwrap()).unwrap();
        for e in &olds {
            let same: bool = sarc::get(&news, &e.name).map(|x| &x.data) == Some(&e.data);
            assert_eq!(same, e.name != actor_file(gate), "{}", e.name);
        }
        assert_eq!(news.len(), olds.len() + 2);
        let was: Rst = rsizetable::load(rf).unwrap();
        let now: Rst = Rst::parse(&rf.zs.decompress(&one[TABLE_PATH]).unwrap()).unwrap();
        let (a, b): (HM<String, u32>, HM<String, u32>) = (sizes(&was), sizes(&now));
        assert!(a.keys().all(|k| b.contains_key(k)));
        assert_eq!(b.iter().filter(|(k, v)| a.get(*k) != Some(*v)).count(), 4);
        let pack: u64 = rf.zs.decompress(&one[&pack_of(gate)]).unwrap().len() as u64;
        let base_pack: u64 = rf.read_zs(&pack_of(gate)).unwrap().len() as u64;
        let grew: u64 = u64::from(now.get(&pack_of(gate)).unwrap()) - u64::from(was.get(&pack_of(gate)).unwrap());
        assert!(grew >= pack - base_pack, "the pack's entry");
        for (from, to) in [(OLD_AI, ai.as_str()), (OLD_INFO, info.as_str())] {
            assert_eq!(was.get(to), None, "{to} is new");
            assert!(now.get(to).unwrap() > was.get(from).unwrap(), "{to}");
        }
        assert!(now.get(&actor_file(gate)).unwrap() > was.get(&actor_file(gate)).unwrap());
        assert!(u64::from(now.get(&ai).unwrap()) >= 2 * sarc::get(&news, &ai).unwrap().data.len() as u64);
        let old_rows: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let new_rows: Byml = Byml::parse(&rf.zs.decompress(&one[ACTOR_INFO]).unwrap()).unwrap();
        let diff: Vec<(&Node, &Node)> = old_rows.root.as_arr().unwrap().iter().zip(new_rows.root.as_arr().unwrap()).filter(|(x, y)| x != y).collect();
        let [(x, y)] = diff[..] else { panic!("{} rows changed", diff.len()) };
        assert_eq!(rows::id(y), Some(gate));
        let heap = |n: &Node| match n.get(rows::HEAP) {
            Some(Node::I32(v)) => i64::from(*v),
            Some(Node::U32(v)) => i64::from(*v),
            _ => panic!("no heap"),
        };
        assert_eq!(heap(y), heap(x) + i64::from(HEAP_EXTRA));
        assert!(!stage(rf, &base, r, gate).unwrap());
        assert_eq!(files(&base), one);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_built_mod_plays_the_gems_from_the_gates_own_pack_and_no_other_counter_changes() {
        let Some(mut rf) = game() else { return };
        let (s, made): (SeedFile, Built) = seed("silver gems on", true);
        let at: PB = made.root.join("romfs");
        let b: BM<String, Vec<u8>> = files(&at);
        let counters: BS<String> = b.keys().filter(|f| f.starts_with("Pack/Actor/Obj_silverRupeeCounter")).cloned().collect();
        assert_eq!(counters, GATES.iter().map(|g| pack_of(g.1)).collect::<BS<String>>());
        let t: Rst = Rst::parse(&rf.zs.decompress(&b[TABLE_PATH]).unwrap()).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&b[ACTOR_INFO]).unwrap()).unwrap();
        let game_rows: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        for (i, (_, gate)) in GATES.iter().enumerate() {
            check_graph(&built(&mut rf, &b, gate), i);
            for f in [new_ai(gate), new_info(gate), actor_file(gate), pack_of(gate)] {
                assert!(t.get(&f).is_some(), "{f}");
            }
            let heap = |y: &Byml| rows::find(y, gate).and_then(|r| r.get(rows::HEAP)).cloned();
            assert_ne!(heap(&y), heap(&game_rows), "{gate}");
        }
        let shared: Vec<sarc::Entry> = sarc::parse(&load(&mut rf, &at, GLOBAL).unwrap().0).unwrap();
        let game_ai: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        assert_eq!(sarc::get(&shared, OLD_AI).map(|e| &e.data), sarc::get(&game_ai, OLD_AI).map(|e| &e.data));
        assert!(GATES.iter().all(|g| sarc::get(&shared, &new_ai(g.1)).is_none()));
        assert!(made.report.contains(REPORT));
        let again: Built = after(&s, &ootrr_game::test_romfs::path(), made.clone()).unwrap();
        assert_eq!((again.counts, again.report), (made.counts, made.report));
        assert_eq!(files(&at), b);
        let _ = fs::remove_dir_all(dir("silver_gems_on"));
    }

    #[test]
    fn a_build_without_the_shuffle_leaves_the_gate_alone() {
        let Some(_) = game() else { return };
        let (_, made): (SeedFile, Built) = seed("silver gems off", false);
        let b: BM<String, Vec<u8>> = files(&made.root.join("romfs"));
        assert!(!b.is_empty() && !made.report.contains(REPORT));
        assert!(b.keys().all(|f| !f.contains("silverRupeeCounter")));
        let _ = fs::remove_dir_all(dir("silver_gems_off"));
    }

    fn placed(k: usize) {
        let Some(mut rf) = game() else { return };
        let maps: Vec<String> = rf.list("Banc").unwrap().into_iter().filter(|f| f.ends_with(".bcett.byml.zs")).collect();
        for m in maps.iter().skip(k).step_by(PARTS) {
            let y: Byml = rf.read_byml(m).unwrap();
            let none: Vec<Node> = Vec::new();
            let actors: &[Node] = y.root.get("Actors").and_then(|x| x.as_arr()).unwrap_or(&none);
            for (i, (tag, gate)) in GATES.iter().enumerate() {
                let n: usize = actors.iter().filter(|x| x.get("Gyaml").and_then(Node::as_str) == Some(*gate)).count();
                let want: usize = if room(tag).unwrap().files.contains(&m.as_str()) { PLACED[i] } else { 0 };
                assert_eq!(n, want, "{gate} {m}: the gate, and for the shortcut the huge pit's counter, which the shuffle removes");
            }
        }
    }

    fn shared(k: usize) {
        let Some(mut rf) = game() else { return };
        for f in rf.list("Pack/Actor").unwrap().iter().skip(k).step_by(PARTS) {
            let es: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(f).unwrap()).unwrap();
            for (_, gate) in GATES {
                assert_eq!(sarc::get(&es, &actor_file(gate)).is_some(), *f == pack_of(gate), "{gate} {f}");
                assert!(sarc::get(&es, &new_ai(gate)).is_none() && sarc::get(&es, &new_info(gate)).is_none(), "{gate} {f}");
            }
        }
    }

    parts!(
        placed,
        the_game_places_the_gate_once_0 = 0,
        the_game_places_the_gate_once_1 = 1,
        the_game_places_the_gate_once_2 = 2,
        the_game_places_the_gate_once_3 = 3,
    );

    parts!(
        shared,
        only_the_gates_pack_holds_its_parameters_0 = 0,
        only_the_gates_pack_holds_its_parameters_1 = 1,
        only_the_gates_pack_holds_its_parameters_2 = 2,
        only_the_gates_pack_holds_its_parameters_3 = 3,
    );
}
