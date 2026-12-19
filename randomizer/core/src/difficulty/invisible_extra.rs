use std::collections::{BTreeMap as Map, BTreeSet as Set};
use std::path::PathBuf as PB;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::current;
use crate::difficulty::backup::{self, BOOLS, TABLE};
use crate::difficulty::extras::{files, EXT};
use crate::difficulty::hook::{self, flag, switch, ACTOR_INFO, GLOBAL, SWITCH};
use crate::difficulty::invisible::{BIT, FLAG};
use crate::enemy_rando::data::KINDS;
use crate::error::{Error as E, Res};
use crate::json::{self, Json};
use crate::modpack::Pack;
use crate::pickup_pack::rows::{self, GAME_ACTOR_INFO};
use crate::pickup_pack::tag::{Table, TAG};
use crate::qol::{edit_zs, Have};
use crate::rng::Rng;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const FILE: &str = "AI/EnemyCommon.common.enableglasstruth.module.ainb";
pub const MODULE: &str = "EnemyCommon.common.enableglasstruth.module";
pub const KEY: &str = "OotrrInvisible";
pub const LENS: &str = "IsGet.Armor_GlassTruth";
pub const MAGIC: [&str; 2] = ["IsGet.Item_FairyBless_MP", "IsGet.Item_FairyBless_MPDouble"];
pub const GET: &str = "QueryGetNonStructGameDataBool";
pub const SHOW: &str = "OneShotGameModelControllerEnableGlassTruthTarget";
pub const ON: &str = "IsEnable";
pub const IS_DEAD: &str = "QueryDeathIsDead";
pub const IDLE: &str = "ExecuteGenericDummyAction";
pub const NAME_KEY: &str = "GameDataFullName";
pub const NO: &str = "False";
pub const HEAP_EXTRA: i32 = 0x4000;
pub const SALT: &str = "invisible-enemies-extra";
pub const LABEL: &str = "invisible enemies extra";
pub const ACTORS: &str = "Pack/Actor";

const SKIP_MAPS: [&str; 2] = ["SageRoom", "FinalBattleField"];
const SKIP_DYN: [&str; 5] = ["Event", "RecordingDeath", "FenceID", "IsCleared", "OotrrGate"];

fn read_flag(a: &mut Ainb, name: &str, seed: &str) -> Res<usize> {
    let k: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let mut g: Spec = Spec::node(GET, seed)
        .prop(1, "DispError", flag(false))
        .prop(1, "OutputOnlyOnEnter", flag(false))
        .constant(0, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
        .constant(1, "IsDirect", flag(false))
        .constant(3, NAME_KEY, k)
        .out(1, "Value");
    g.role = QUERY;
    a.add_node(&g)
}

fn shown(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::node(SHOW, seed).prop(1, "ExecuteEveryFrame", flag(true)).idle(1, ON, flag(false)))
}

pub fn taken(a: &Ainb) -> bool {
    a.find_els(GET).into_iter().any(|i| a.in_str(i, NAME_KEY) == Some(LENS))
}

fn one(a: &Ainb, name: &str) -> Res<usize> {
    match a.find_els(name).as_slice() {
        [i] => Ok(*i),
        _ => Err(E::Msg(format!("{LABEL}: the lens module no longer has exactly one {name}"))),
    }
}

pub fn patch_module(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if taken(&a) {
        return Err(E::Msg(format!("{LABEL}: the lens module is already patched")));
    }
    one(&a, IS_DEAD)?;
    one(&a, SHOW)?;
    let idle: usize = one(&a, IDLE)?;
    let (sw, at): (usize, usize) = a.parent_of(idle)?;
    if a.el_type(sw) != SWITCH || a.s(a.params[sw].plugs[at].b) != NO {
        return Err(E::Msg(format!("{LABEL}: the lens module no longer leaves a living enemy alone on its false branch")));
    }
    let s = |n: &str| -> String { format!("ootrr {LABEL} {n}") };
    let key: Vec<u8> = a.pool.add(KEY).to_le_bytes().to_vec();
    let picked: usize = a.add_node(&backup::flag_query(&s("picked"), key))?;
    let lens: usize = read_flag(&mut a, LENS, &s("lens"))?;
    let mp: usize = read_flag(&mut a, MAGIC[0], &s("magic"))?;
    let mp2: usize = read_flag(&mut a, MAGIC[1], &s("double magic"))?;
    let not_picked: usize = shown(&mut a, &s("shown not picked"))?;
    let no_lens: usize = shown(&mut a, &s("shown without lens"))?;
    let no_magic: usize = shown(&mut a, &s("shown without magic"))?;
    let keep: usize = a.add_node(&Spec::node(IDLE, &s("hidden with double magic")))?;
    let by_double: usize = a.add_node(&switch(&s("double magic owned"), mp2, keep, no_magic))?;
    let by_magic: usize = a.add_node(&switch(&s("magic owned"), mp, idle, by_double))?;
    let by_lens: usize = a.add_node(&switch(&s("lens owned"), lens, by_magic, no_lens))?;
    let by_picked: usize = a.add_node(&switch(&s("placement picked"), picked, by_lens, not_picked))?;
    a.params[sw].plugs[at].a = by_picked as u32;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("{LABEL}: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids {
        return Err(E::Msg(format!("{LABEL}: the written lens module does not read back")));
    }
    Ok(out)
}

pub fn add_bb_key(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let list: &mut Vec<Node> = y.root.get_mut(BOOLS).and_then(Node::as_arr_mut).ok_or(E::Format("invisible enemies extra: EnemyCommon blackboard has no bool list"))?;
    if list.iter().any(|r| r.get("BBKey").and_then(Node::as_str) == Some(KEY)) {
        return Err(E::Msg(format!("{LABEL}: EnemyCommon blackboard already holds {KEY}")));
    }
    list.push(backup::flag_row(KEY, false));
    y.write()
}

fn calls_module(e: &Entry) -> bool {
    e.name.ends_with(".ainb") && e.name != FILE && hook::has(&e.data, MODULE)
}

fn runs_module(es: &[Entry], shared: &Set<String>) -> bool {
    es.iter().any(calls_module) || !hook::shared_of(es, shared).is_empty()
}

pub fn allowed_kinds() -> Res<Set<String>> {
    let doc: Json = json::parse(KINDS)?;
    let entries: &[(String, Json)] = doc.as_obj().ok_or(E::Format("invisible enemies extra: enemy_kinds.json is not an object"))?;
    let mut out: Set<String> = Set::new();
    for (k, v) in entries {
        if v.get("can_be_invisible").and_then(Json::as_bool) == Some(true) {
            out.insert(k.clone());
        }
    }
    Ok(out)
}

pub fn picked(seed: &str, hash: u64, percent: u64) -> bool {
    Rng::from_text(&format!("{seed}|{SALT}|{hash}")).below(100) < percent
}

fn u64_of(n: &Node) -> Option<u64> {
    match n {
        Node::U64(v) => Some(*v),
        Node::I64(v) => u64::try_from(*v).ok(),
        _ => None,
    }
}

fn linked_hashes(list: &[Node]) -> Set<u64> {
    let mut out: Set<u64> = Set::new();
    for a in list {
        let own: Option<u64> = a.get("Hash").and_then(u64_of);
        let has_links: bool = a.get("Links").and_then(Node::as_arr).is_some_and(|v| !v.is_empty());
        let has_rails: bool = a.get("Rails").and_then(Node::as_arr).is_some_and(|v| !v.is_empty());
        if has_links || has_rails {
            if let Some(h) = own {
                out.insert(h);
            }
        }
        if let Some(ls) = a.get("Links").and_then(Node::as_arr) {
            for l in ls {
                if let Some(dst) = l.get("Dst").and_then(u64_of) {
                    out.insert(dst);
                }
            }
        }
    }
    out
}

fn set_dyn_bool(a: &mut Node, key: &str, val: bool) {
    if let Some(d) = a.get_mut("Dynamic") {
        d.set(key, Node::Bool(val));
    } else {
        a.set("Dynamic", Node::Map(vec![(key.to_string(), Node::Bool(val))]));
    }
}

fn map_wanted(map: &str) -> bool {
    !SKIP_MAPS.contains(&map) && !map.starts_with("Demo_")
}

fn patch_map_actors(list: &mut [Node], taggable: &Set<String>, vanilla_truth: &Set<String>, seed: &str, percent: u64) -> usize {
    let links: Set<u64> = linked_hashes(list);
    let mut count: usize = 0;
    for a in list.iter_mut() {
        let Some(gyaml) = a.get("Gyaml").and_then(Node::as_str).map(str::to_string) else {
            continue;
        };
        if vanilla_truth.contains(&gyaml) {
            set_dyn_bool(a, KEY, true);
            count += 1;
            continue;
        }
        if !taggable.contains(&gyaml) {
            continue;
        }
        let Some(h) = a.get("Hash").and_then(u64_of) else {
            continue;
        };
        if links.contains(&h) {
            continue;
        }
        let blocked_dyn: bool = a.get("Dynamic").is_some_and(|d| SKIP_DYN.iter().any(|k| d.get(k).is_some()));
        if blocked_dyn {
            continue;
        }
        if picked(seed, h, percent) {
            set_dyn_bool(a, KEY, true);
            count += 1;
        }
    }
    count
}

fn tag_enemies(game: &mut Byml, tag: &mut Table, names: &Set<String>) -> Res<usize> {
    let rs: &mut Vec<Node> = game.root.as_arr_mut().ok_or(E::Format("invisible enemies extra: GameActorInfo is not a row list"))?;
    let mut n: usize = 0;
    for r in rs.iter_mut() {
        let Some(id) = rows::id(r).map(str::to_string) else {
            continue;
        };
        if !names.contains(&id) {
            continue;
        }
        r.set(FLAG, Node::Bool(true));
        let mut own: Vec<String> = tag.tags_of(&id);
        if !own.iter().any(|t| t == BIT) {
            own.push(BIT.to_string());
            tag.insert(&id, &own)?;
        }
        n += 1;
    }
    Ok(n)
}

pub fn stage(rf: &mut Romfs, have: Have, seed: &str, percent: u64) -> Res<(Vec<Out>, usize, usize)> {
    let allowed: Set<String> = allowed_kinds()?;
    let mut outs: Vec<Out> = Vec::new();
    let (gz, gold, mut ges): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, GLOBAL)?;
    let shared: Set<String> = ges.iter().filter(|e| calls_module(e)).map(|e| e.name.clone()).collect();
    let me: &mut Entry = ges.iter_mut().find(|e| e.name == FILE).ok_or_else(|| E::Msg(format!("{LABEL}: AI.Global has no lens module")))?;
    me.data = patch_module(&me.data)?;
    let gout: Vec<u8> = sarc::write(&ges)?;
    outs.push(Out { path: GLOBAL.to_string(), old: gold, new: gout.len(), z: zs::compress_raw(&gout, zs::dict_of(&gz))? });

    let mut users: Set<String> = Set::new();
    let mut tabled: Set<String> = Set::new();
    let mut taggable: Set<String> = Set::new();
    let mut vanilla_truth: Set<String> = Set::new();
    let (graw, gid): (Vec<u8>, u32) = current(rf, have, GAME_ACTOR_INFO)?;
    let (traw, tid): (Vec<u8>, u32) = current(rf, have, TAG)?;
    let mut game: Byml = Byml::parse(&graw)?;
    let mut tag: Table = Table::parse(&traw)?;
    let already_truth: Set<String> = crate::difficulty::invisible::lens_only_enemies(&game).into_iter().collect();

    let mut bb_patched: Option<Vec<u8>> = None;
    for f in rf.list(ACTORS)? {
        let Some(name) = hook::actor_of(&f).map(str::to_string) else {
            continue;
        };
        let (pz, pold, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, &f)?;
        let uses: bool = runs_module(&es, &shared);
        if uses {
            users.insert(name.clone());
            if already_truth.contains(&name) {
                vanilla_truth.insert(name.clone());
            } else if allowed.contains(&name) {
                taggable.insert(name.clone());
            }
        }
        if let Some(te) = es.iter_mut().find(|e| e.name == TABLE) {
            let patched: Vec<u8> = match &bb_patched {
                Some(b) => b.clone(),
                None => {
                    let b: Vec<u8> = add_bb_key(&te.data)?;
                    bb_patched = Some(b.clone());
                    b
                }
            };
            te.data = patched;
            let pout: Vec<u8> = sarc::write(&es)?;
            outs.push(Out { path: f.clone(), old: pold, new: pout.len(), z: zs::compress_raw(&pout, zs::dict_of(&pz))? });
            tabled.insert(name);
        }
    }

    let tagged_count: usize = tag_enemies(&mut game, &mut tag, &taggable)?;
    let gy_out: Vec<u8> = game.write()?;
    let tg_out: Vec<u8> = tag.write()?;
    outs.push(Out { path: GAME_ACTOR_INFO.to_string(), z: zs::compress_raw(&gy_out, Some(gid))?, old: graw.len(), new: gy_out.len() });
    outs.push(Out { path: TAG.to_string(), z: zs::compress_raw(&tg_out, Some(tid))?, old: traw.len(), new: tg_out.len() });

    let grow: Set<String> = users.union(&tabled).cloned().collect();
    outs.push(edit_zs(rf, have, ACTOR_INFO, |raw| hook::grow_heap(raw, &grow, HEAP_EXTRA, LABEL))?);

    let mut by_map: Map<String, Vec<String>> = Map::new();
    for p in files(rf)? {
        let Some(file_name) = p.rsplit('/').next() else {
            continue;
        };
        let Some(stem) = file_name.strip_suffix(EXT) else {
            continue;
        };
        let Some(map) = stem.strip_suffix("_Static").or_else(|| stem.strip_suffix("_Dynamic")) else {
            continue;
        };
        if map_wanted(map) {
            by_map.entry(map.to_string()).or_default().push(p);
        }
    }

    let mut hidden_count: usize = 0;
    for (_map, paths) in by_map {
        for path in paths {
            let (raw, dict): (Vec<u8>, u32) = current(rf, have, &path)?;
            let mut y: Byml = Byml::parse(&raw)?;
            let Some(actors) = y.root.get_mut("Actors").and_then(Node::as_arr_mut) else {
                continue;
            };
            let n: usize = patch_map_actors(actors, &taggable, &vanilla_truth, seed, percent);
            if n > 0 {
                hidden_count += n;
                let out: Vec<u8> = y.write()?;
                let d: Option<u32> = if dict != 0 { Some(dict) } else { Some(BANC_DICT) };
                outs.push(Out { path, z: zs::compress_raw(&out, d)?, old: raw.len(), new: out.len() });
            }
        }
    }

    Ok((outs, tagged_count, hidden_count))
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, seed: &str, percent: u64) -> Res<usize> {
    let root: PB = pk.work.join("romfs");
    let (outs, _tagged, _hidden): (Vec<Out>, usize, usize) = crate::staging::with_staged(&root, |have| stage(rf, have, seed, percent))?;
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("invisible enemies extra: no size table"))?;
    for o in &outs {
        pk.write_romfs(&o.path, &o.z)?;
        crate::staging::grow_out(rf, t, o)?;
    }
    Ok(outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn feat_extra_patches_lens_module_and_tags_base_kinds_without_clones() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (outs, tagged, hidden): (Vec<Out>, usize, usize) = stage(&mut rf, &none, "probe-extra-1", crate::difficulty::invisible::PCT_UNCOMMONLY).unwrap();
        println!("extra: {} files, {} tagged base kinds, {} hidden placements", outs.len(), tagged, hidden);
        assert!(tagged >= 50, "expected >= 50 tagged base kinds, got {tagged}");
        assert!(hidden >= 100, "expected >= 100 hidden placements, got {hidden}");
        assert!(!outs.iter().any(|o| o.path.contains("Enemy_C_")), "no Enemy_C_ clones created");
        let global: &Out = outs.iter().find(|o| o.path == GLOBAL).unwrap();
        let ges: Vec<Entry> = sarc::parse(&rf.zs.decompress(&global.z).unwrap()).unwrap();
        let me: &Entry = sarc::get(&ges, FILE).unwrap();
        let a: Ainb = Ainb::parse(&me.data).unwrap();
        assert!(taken(&a));
        assert!(audit(&a).is_empty());
        assert!(patch_module(&me.data).is_err());
        let mut table_bytes: Option<Vec<u8>> = None;
        for o in outs.iter().filter(|o| o.path.starts_with("Pack/Actor/")) {
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let te: &Entry = sarc::get(&es, TABLE).unwrap();
            match &table_bytes {
                Some(prev) => assert_eq!(prev, &te.data, "every pack holds the identical EnemyCommon blackboard"),
                None => table_bytes = Some(te.data.clone()),
            }
        }
        assert!(table_bytes.is_some());
    }

    #[test]
    fn feat_extra_excludes_bosses_linked_and_keeps_vanilla_truth_marked() {
        let taggable: Set<String> = ["Enemy_Keese", "Enemy_BabyDodongo"].into_iter().map(str::to_string).collect();
        let vanilla_truth: Set<String> = ["Enemy_Keese_Truth", "Enemy_Skulltula_Truth"].into_iter().map(str::to_string).collect();
        let mut actors: Vec<Node> = vec![
            Node::Map(vec![
                ("Gyaml".to_string(), Node::Str("Enemy_Keese_Truth".to_string())),
                ("Hash".to_string(), Node::U64(1)),
                ("Links".to_string(), Node::Arr(vec![Node::Map(vec![("Dst".to_string(), Node::U64(2))])])),
            ]),
            Node::Map(vec![
                ("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())),
                ("Hash".to_string(), Node::U64(2)),
            ]),
            Node::Map(vec![
                ("Gyaml".to_string(), Node::Str("Enemy_DungeonBoss_Gohma".to_string())),
                ("Hash".to_string(), Node::U64(3)),
            ]),
            Node::Map(vec![
                ("Gyaml".to_string(), Node::Str("Enemy_Skulltula_Gold".to_string())),
                ("Hash".to_string(), Node::U64(4)),
            ]),
        ];
        let n: usize = patch_map_actors(&mut actors, &taggable, &vanilla_truth, "seed", 100);
        assert_eq!(n, 1);
        assert_eq!(actors[0].get("Dynamic").and_then(|d| d.get(KEY)), Some(&Node::Bool(true)));
        assert!(actors[1].get("Dynamic").is_none(), "linked destination must not be hidden");
        assert!(actors[2].get("Dynamic").is_none(), "boss must not be hidden");
        assert!(actors[3].get("Dynamic").is_none(), "gold skulltula must not be hidden");
        let allowed: Set<String> = allowed_kinds().unwrap();
        assert!(!allowed.contains("Enemy_DungeonBoss_Gohma"));
        assert!(!allowed.contains("Enemy_MiddleBoss_DarkLink"));
        assert!(!allowed.contains("Enemy_Skulltula_Gold"));
        assert!(!allowed.contains("Enemy_Scrub_Business"));
        assert!(allowed.contains("Enemy_Keese"));
        assert!(allowed.contains("Enemy_BabyDodongo"));
        assert!(allowed.contains("Enemy_Stalfos"));
    }

    #[test]
    fn feat_extra_combines_with_enemy_backup_in_common_blackboard() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut s: crate::settings::Settings = crate::settings::Settings::default();
        s.set(crate::difficulty::INVISIBLE, crate::settings::Value::s(crate::difficulty::invisible::UNCOMMONLY)).unwrap();
        s.set(crate::difficulty::BACKUP, crate::settings::Value::Bool(true)).unwrap();
        let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &s, "extra-plus-backup", &crate::slice::generate::GenOpts::default()).unwrap();
        let load: PB = std::env::temp_dir().join("oie-extra-backup");
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &root, &load, "ootrr-invis-extra", crate::modpack::Host::Longshot).unwrap();
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let keese_pack: PB = b.root.join("romfs").join("Pack").join("Actor").join("Enemy_Keese.pack.zs");
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(&keese_pack).unwrap()).unwrap()).unwrap();
        let te: &Entry = sarc::get(&es, TABLE).unwrap();
        let bb: Byml = Byml::parse(&te.data).unwrap();
        let rows: &[Node] = bb.root.get(BOOLS).and_then(Node::as_arr).unwrap();
        let has_key = |k: &str| -> bool { rows.iter().any(|r| r.get("BBKey").and_then(Node::as_str) == Some(k)) };
        assert!(has_key(KEY), "OotrrInvisible present");
        assert!(has_key(backup::ELIGIBLE), "OotrrBackupEligible present");
        assert!(has_key(backup::USED), "OotrrBackupUsed present");
        let _ = std::fs::remove_dir_all(&load);
    }
}
