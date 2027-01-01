use std::collections::{BTreeMap as Map, BTreeSet as Set};
use std::path::{Path as P, PathBuf as PB};

use crate::ainb::build::Spec;
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::current;
use crate::difficulty::backup::{self, BOOLS, TABLE};
use crate::difficulty::extras::{files, EXT};
use crate::difficulty::hook::{self, flag, switch, switch_out, ACTOR_INFO, GLOBAL, SWITCH};
use crate::difficulty::invisible::{BIT, FLAG};
use crate::difficulty::size_data::{self, SizeTable};
use crate::enemy_rando::data::{Data as EnemyData, GATES, KINDS, PLACEMENTS};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::pickup_pack::rows::{self, GAME_ACTOR_INFO};
use crate::pickup_pack::tag::{Table, TAG};
use crate::qol::{edit_zs, Have};
use crate::rng::Rng;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data as SliceData;
use crate::spoiler::lens_magic_regions;
use crate::staging::{Out, BANC_DICT};
use crate::world::{Placement, World};
use crate::zs;

const FILE: &str = "AI/EnemyCommon.common.enableglasstruth.module.ainb";
const MODULE: &str = "EnemyCommon.common.enableglasstruth.module";
const KEY: &str = "OotrrInvisible";
const SHOW: &str = "OneShotGameModelControllerEnableGlassTruthTarget";
const ON: &str = "IsEnable";
const IS_DEAD: &str = "QueryDeathIsDead";
const IS_HIDDEN: &str = "QueryIsGlassTruthDisappear";
const ATTN_VALID: &str = "OneShotAttentionSenderChangeValid";
const IDLE: &str = "ExecuteGenericDummyAction";
const NO: &str = "False";
const HEAP_EXTRA: i32 = 0x4000;
const SALT: &str = "invisible-enemies-extra";
const LABEL: &str = "invisible enemies extra";
const ACTORS: &str = "Pack/Actor";

const SKIP_MAPS: [&str; 2] = ["SageRoom", "FinalBattleField"];
const SKIP_DYN: [&str; 5] = ["Event", "RecordingDeath", "FenceID", "IsCleared", "OotrrGate"];

struct Gate {
    threshold: Option<usize>,
    regions: Map<String, [Option<usize>; 2]>,
    by_hash: Map<u64, String>,
    by_map: Map<String, Vec<String>>,
}

impl Gate {
    #[cfg(test)]
    fn allow_all() -> Self {
        Self { threshold: Some(0), regions: Map::new(), by_hash: Map::new(), by_map: Map::new() }
    }

    fn from_seed(d: &SliceData, seed: &SeedFile) -> Res<Self> {
        let (w, place): (World, Placement) = crate::slice::starts::rebuild(d, seed)?;
        let (threshold, regions): (Option<usize>, Map<String, [Option<usize>; 2]>) = lens_magic_regions(&w, &place);
        let mut reg_to_scene: Map<&str, &str> = Map::new();
        let mut scene_to_regs: Map<&str, Vec<String>> = Map::new();
        for r in &w.regions {
            if let Some(sc) = r.scene.as_deref().or(r.dungeon.as_deref()) {
                reg_to_scene.insert(r.name.as_str(), sc);
                scene_to_regs.entry(sc).or_default().push(r.name.clone());
            }
        }
        let ed: EnemyData = EnemyData::parse(KINDS, PLACEMENTS, GATES)?;
        let mut by_hash: Map<u64, String> = Map::new();
        let mut by_map_set: Map<String, Set<String>> = Map::new();
        for p in &ed.placements {
            if let Some(reg) = &p.region {
                if let Some(h) = p.hash {
                    by_hash.insert(h, reg.clone());
                }
                let entry: &mut Set<String> = by_map_set.entry(p.map.clone()).or_default();
                entry.insert(reg.clone());
                if let Some(sc) = reg_to_scene.get(reg.as_str()) {
                    if let Some(all) = scene_to_regs.get(sc) {
                        entry.extend(all.iter().cloned());
                    }
                }
            }
        }
        by_map_set.entry("GanonCastle".to_string()).or_default().insert("Ganons Castle Lobby".to_string());
        by_map_set.entry("ZoraDomain".to_string()).or_default().insert("Zoras Domain".to_string());
        let by_map: Map<String, Vec<String>> = by_map_set.into_iter().map(|(k, v)| (k, v.into_iter().collect())).collect();
        Ok(Self { threshold, regions, by_hash, by_map })
    }

    fn sphere_of(&self, region: &str, age: Option<usize>) -> Option<usize> {
        let pair: [Option<usize>; 2] = *self.regions.get(region)?;
        match age {
            Some(a) => pair[a],
            None => match (pair[0], pair[1]) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            },
        }
    }

    fn allows(&self, map: &str, hash: u64) -> bool {
        let Some(thresh) = self.threshold else {
            return false;
        };
        if self.regions.is_empty() {
            return true;
        }
        let (base, age): (&str, Option<usize>) = if let Some(b) = map.strip_suffix("_Adult") {
            (b, Some(crate::rules::Age::Adult.idx()))
        } else if let Some(b) = map.strip_suffix("_Child") {
            (b, Some(crate::rules::Age::Child.idx()))
        } else {
            (map, None)
        };
        if let Some(reg) = self.by_hash.get(&hash) {
            return self.sphere_of(reg, age).is_some_and(|sp| sp >= thresh);
        }
        let Some(regs) = self.by_map.get(base) else {
            return false;
        };
        let min_sp: Option<usize> = regs.iter().filter_map(|r| self.sphere_of(r, age)).min();
        min_sp.is_some_and(|sp| sp >= thresh)
    }
}

fn shown(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::node(SHOW, seed).prop(1, "ExecuteEveryFrame", flag(true)).idle(1, ON, flag(false)))
}

fn attn_valid(a: &mut Ainb, seed: &str, valid: bool, every_frame: bool) -> Res<usize> {
    let spec: Spec = Spec::node(ATTN_VALID, seed).prop(1, "ExecuteEveryFrame", flag(every_frame));
    let spec: Spec = if valid { spec.constant(1, "Bool", flag(true)) } else { spec.idle(1, "Bool", flag(false)) };
    a.add_node(&spec)
}

fn taken(a: &Ainb) -> bool {
    a.find_els(backup::GETB).into_iter().any(|i| a.prop_str(i, "BlackboardKey") == Some(KEY))
}

fn one(a: &Ainb, name: &str) -> Res<usize> {
    match a.find_els(name).as_slice() {
        [i] => Ok(*i),
        _ => Err(E::Msg(format!("{LABEL}: the lens module no longer has exactly one {name}"))),
    }
}

fn patch_module(raw: &[u8]) -> Res<Vec<u8>> {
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
    let not_picked: usize = shown(&mut a, &s("shown not picked"))?;
    let hidden: usize = a.add_node(&Spec::query(IS_HIDDEN, &s("hidden")).out(1, "IsDisAppear").out(1, "IsNoTag"))?;
    let lock_off: usize = attn_valid(&mut a, &s("lock off"), false, true)?;
    let lock_on: usize = attn_valid(&mut a, &s("lock on"), true, false)?;
    let by_hidden: usize = a.add_node(&switch(&s("hidden without lens"), hidden, lock_off, lock_on))?;
    let by_tag: usize = a.add_node(&switch_out(&s("has lens tag"), hidden, 1, idle, by_hidden))?;
    let by_picked: usize = a.add_node(&switch(&s("placement picked"), picked, by_tag, not_picked))?;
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

fn add_bb_key(raw: &[u8]) -> Res<Vec<u8>> {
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

fn allowed_kinds() -> Res<Set<String>> {
    let ed: EnemyData = EnemyData::parse(KINDS, PLACEMENTS, GATES)?;
    Ok(ed.kinds.values().filter(|k| k.can_be_invisible).map(|k| k.id.clone()).collect())
}

fn picked(seed: &str, hash: u64, percent: u64) -> bool {
    Rng::from_text(&format!("{seed}|{SALT}|{hash}")).below(100) < percent
}

fn u64_of(n: &Node) -> Option<u64> {
    match n {
        Node::U64(v) => Some(*v),
        Node::I64(v) => u64::try_from(*v).ok(),
        _ => None,
    }
}

fn collect_linked(root: &Node, out: &mut Set<u64>) {
    if let Some(list) = root.get("Actors").and_then(Node::as_arr) {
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
    }
    if let Some(groups) = root.get("AiGroups").and_then(Node::as_arr) {
        for g in groups {
            if let Some(refs) = g.get("References").and_then(Node::as_arr) {
                for r in refs {
                    if let Some(h) = r.get("Reference").and_then(u64_of) {
                        out.insert(h);
                    }
                }
            }
        }
    }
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

fn patch_map_actors(map: &str, list: &mut [Node], links: &Set<u64>, taggable: &Set<String>, vanilla_truth: &Set<String>, ungated_truth: &Map<String, String>, gate: &Gate, seed: &str, percent: u64) -> (bool, usize) {
    let mut modified: bool = false;
    let mut hidden: usize = 0;
    for a in list.iter_mut() {
        let Some(gyaml) = a.get("Gyaml").and_then(Node::as_str).map(str::to_string) else {
            continue;
        };
        let Some(h) = a.get("Hash").and_then(u64_of) else {
            continue;
        };
        let blocked: bool = links.contains(&h) || a.get("Dynamic").is_some_and(|d| SKIP_DYN.iter().any(|k| d.get(k).is_some()));
        if let Some(fallback) = ungated_truth.get(&gyaml) {
            if blocked || !gate.allows(map, h) {
                a.set("Gyaml", Node::Str(fallback.clone()));
                modified = true;
            }
            continue;
        }
        if blocked {
            continue;
        }
        if vanilla_truth.contains(&gyaml) {
            if gate.allows(map, h) {
                set_dyn_bool(a, KEY, true);
                modified = true;
                hidden += 1;
            }
            continue;
        }
        if !taggable.contains(&gyaml) || !gate.allows(map, h) {
            continue;
        }
        if picked(seed, h, percent) {
            set_dyn_bool(a, KEY, true);
            modified = true;
            hidden += 1;
        }
    }
    (modified, hidden)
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

fn staged_actor_packs(root: &P) -> Res<Vec<String>> {
    let dir: PB = root.join("Pack").join("Actor");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = Vec::new();
    for entry in entries {
        let entry: std::fs::DirEntry = entry?;
        let name: String = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".pack.zs") {
            out.push(format!("{ACTORS}/{name}"));
        }
    }
    out.sort();
    Ok(out)
}

fn stage(rf: &mut Romfs, have: Have, extra_actors: &[String], gate: &Gate, seed: &str, percent: u64) -> Res<(Vec<Out>, usize, usize)> {
    let allowed: Set<String> = allowed_kinds()?;
    let sizes: &SizeTable = size_data::table()?;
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
    let mut ungated_truth: Map<String, String> = Map::new();
    let (graw, gid): (Vec<u8>, u32) = current(rf, have, GAME_ACTOR_INFO)?;
    let (traw, tid): (Vec<u8>, u32) = current(rf, have, TAG)?;
    let mut game: Byml = Byml::parse(&graw)?;
    let mut tag: Table = Table::parse(&traw)?;
    let already_truth: Set<String> = crate::difficulty::invisible::lens_only_enemies(&game).into_iter().collect();

    let mut all_files: Set<String> = rf.list(ACTORS)?.into_iter().collect();
    all_files.extend(extra_actors.iter().cloned());
    let all_names: Set<String> = all_files.iter().filter_map(|f| hook::actor_of(f).map(str::to_string)).collect();

    let mut bb_cache: Map<Vec<u8>, Vec<u8>> = Map::new();
    for f in &all_files {
        let Some(name) = hook::actor_of(f).map(str::to_string) else {
            continue;
        };
        let base: &str = size_data::base_kind_of(&name, sizes).unwrap_or(&name);
        let (pz, pold, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, f)?;
        let uses: bool = runs_module(&es, &shared);
        if uses {
            users.insert(name.clone());
            if already_truth.contains(&name) {
                vanilla_truth.insert(name.clone());
            } else if allowed.contains(base) {
                taggable.insert(name.clone());
            }
        } else if already_truth.contains(&name) {
            if let Some(cand) = name.strip_suffix("_Truth") {
                let fallback: Option<String> = if all_names.contains(cand) { Some(cand.to_string()) } else { base.strip_suffix("_Truth").map(str::to_string) };
                if let Some(fb) = fallback {
                    ungated_truth.insert(name.clone(), fb);
                }
            }
        }
        if let Some(te) = es.iter_mut().find(|e| e.name == TABLE) {
            let patched: Vec<u8> = match bb_cache.get(&te.data) {
                Some(b) => b.clone(),
                None => {
                    let b: Vec<u8> = add_bb_key(&te.data)?;
                    bb_cache.insert(te.data.clone(), b.clone());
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
    for (map, paths) in by_map {
        let mut docs: Vec<(String, u32, usize, Byml)> = Vec::new();
        let mut links: Set<u64> = Set::new();
        for path in paths {
            let (raw, dict): (Vec<u8>, u32) = current(rf, have, &path)?;
            let old_len: usize = raw.len();
            let y: Byml = Byml::parse(&raw)?;
            collect_linked(&y.root, &mut links);
            docs.push((path, dict, old_len, y));
        }
        for (path, dict, old_len, mut y) in docs {
            let Some(actors) = y.root.get_mut("Actors").and_then(Node::as_arr_mut) else {
                continue;
            };
            let (modified, n): (bool, usize) = patch_map_actors(&map, actors, &links, &taggable, &vanilla_truth, &ungated_truth, gate, seed, percent);
            if modified {
                hidden_count += n;
                let out: Vec<u8> = y.write()?;
                let d: Option<u32> = if dict != 0 { Some(dict) } else { Some(BANC_DICT) };
                outs.push(Out { path, z: zs::compress_raw(&out, d)?, old: old_len, new: out.len() });
            }
        }
    }

    Ok((outs, tagged_count, hidden_count))
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, d: &SliceData, seed: &SeedFile, percent: u64) -> Res<usize> {
    let gate: Gate = Gate::from_seed(d, seed)?;
    let root: PB = pk.work.join("romfs");
    let extra_actors: Vec<String> = staged_actor_packs(&root)?;
    let (outs, _tagged, _hidden): (Vec<Out>, usize, usize) = crate::staging::with_staged(&root, |have| stage(rf, have, &extra_actors, &gate, &seed.seed, percent))?;
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("invisible enemies extra: no size table"))?;
    for o in &outs {
        pk.write_romfs(&o.path, &o.z)?;
        if o.path.ends_with(".pack.zs") && !rf.has(&o.path)? {
            if o.new > o.old {
                t.grow(&o.path, o.old as u64, o.new as u64, crate::staging::MARGIN)?;
            }
        } else {
            crate::staging::grow_out(rf, t, o)?;
        }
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
        let gate: Gate = Gate::allow_all();
        let (outs, tagged, hidden): (Vec<Out>, usize, usize) = stage(&mut rf, &none, &[], &gate, "probe-extra-1", crate::difficulty::invisible::PCT_COMMONLY).unwrap();
        println!("extra: {} files, {} tagged base kinds, {} hidden placements", outs.len(), tagged, hidden);
        assert!(tagged >= 40, "expected >= 40 tagged base kinds, got {tagged}");
        assert!(hidden >= 90, "expected >= 90 hidden placements, got {hidden}");
        assert!(!outs.iter().any(|o| o.path.contains("Enemy_C_")), "no Enemy_C_ clones created");
        let global: &Out = outs.iter().find(|o| o.path == GLOBAL).unwrap();
        let ges: Vec<Entry> = sarc::parse(&rf.zs.decompress(&global.z).unwrap()).unwrap();
        let me: &Entry = sarc::get(&ges, FILE).unwrap();
        let a: Ainb = Ainb::parse(&me.data).unwrap();
        assert!(taken(&a));
        assert_eq!(a.find_els(IS_HIDDEN).len(), 1);
        assert_eq!(a.find_els(ATTN_VALID).len(), 2);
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
    fn bug_invisible_extra_disables_ztarget_while_hidden_without_lens() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (_, _, ges): (Vec<u8>, usize, Vec<Entry>) = hook::opened(&mut rf, &none, GLOBAL).unwrap();
        let raw: &[u8] = &sarc::get(&ges, FILE).unwrap().data;
        let out: Vec<u8> = patch_module(raw).unwrap();
        let a: Ainb = Ainb::parse(&out).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let q: usize = one(&a, IS_HIDDEN).unwrap();
        let q_outs: Vec<crate::ainb::build::Slot> = a.slots(q)[2].drain(..).collect();
        assert_eq!(q_outs.len(), 2);
        assert_eq!(q_outs[0].name, "IsDisAppear");
        assert_eq!(q_outs[0].flags, crate::ainb::build::LINKED);
        assert_eq!(q_outs[1].name, "IsNoTag");
        assert_eq!(q_outs[1].flags, crate::ainb::build::LINKED);
        let locks: Vec<usize> = a.find_els(ATTN_VALID);
        assert_eq!(locks.len(), 2);
        let mut lock_off: Option<usize> = None;
        let mut lock_on: Option<usize> = None;
        for &n in &locks {
            let [props, ins, _]: [Vec<crate::ainb::build::Slot>; 3] = a.slots(n);
            let every: bool = props.iter().find(|s| s.name == "ExecuteEveryFrame").unwrap().val == flag(true);
            let val: bool = ins.iter().find(|s| s.name == "Bool").unwrap().val == flag(true);
            if !val {
                assert!(every, "lock_off should execute every frame while hidden");
                lock_off = Some(n);
            } else {
                assert!(!every, "lock_on should execute once on reveal");
                lock_on = Some(n);
            }
        }
        let off_id: usize = lock_off.unwrap();
        let on_id: usize = lock_on.unwrap();
        let (by_hidden, _): (usize, usize) = a.parent_of(off_id).unwrap();
        assert_eq!(a.parent_of(on_id).unwrap().0, by_hidden);
        let h_in: (i16, i16) = a.input(1, a.find_in(by_hidden, 1, "Input").unwrap()).map(|x| (x.src, x.plug)).unwrap();
        assert_eq!(h_in, (q as i16, 0));
        let (by_tag, _): (usize, usize) = a.parent_of(by_hidden).unwrap();
        let idle: usize = one(&a, IDLE).unwrap();
        assert_eq!(a.parent_of(idle).unwrap().0, by_tag);
        let t_in: (i16, i16) = a.input(1, a.find_in(by_tag, 1, "Input").unwrap()).map(|x| (x.src, x.plug)).unwrap();
        assert_eq!(t_in, (q as i16, 1));
    }

    #[test]
    fn feat_extra_excludes_bosses_linked_early_spheres_and_gates_floormasters() {
        let taggable: Set<String> = ["Enemy_Keese", "Enemy_BabyDodongo"].into_iter().map(str::to_string).collect();
        let vanilla_truth: Set<String> = ["Enemy_Keese_Truth", "Enemy_Skulltula_Truth"].into_iter().map(str::to_string).collect();
        let mut ungated_truth: Map<String, String> = Map::new();
        ungated_truth.insert("Enemy_Floormaster_Truth".to_string(), "Enemy_Floormaster".to_string());
        let mut regions: Map<String, [Option<usize>; 2]> = Map::new();
        regions.insert("Kokiri Forest".to_string(), [Some(0), Some(0)]);
        regions.insert("Gerudo Training Ground Lobby".to_string(), [Some(1), None]);
        let mut by_map: Map<String, Vec<String>> = Map::new();
        by_map.insert("KokiriForest".to_string(), vec!["Kokiri Forest".to_string()]);
        by_map.insert("GerudoTrainingGround".to_string(), vec!["Gerudo Training Ground Lobby".to_string()]);
        let gate: Gate = Gate { threshold: Some(1), regions, by_hash: Map::new(), by_map };
        assert!(!gate.allows("KokiriForest_Child", 10));
        assert!(!gate.allows("KokiriForest_Adult", 10));
        assert!(gate.allows("GerudoTrainingGround", 10));

        let mut kf_actors: Vec<Node> = vec![
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Node::U64(10))]),
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Floormaster_Truth".to_string())), ("Hash".to_string(), Node::U64(11))]),
        ];
        let mut kf_links: Set<u64> = Set::new();
        collect_linked(&Node::Map(vec![("Actors".to_string(), Node::Arr(kf_actors.clone()))]), &mut kf_links);
        let (kf_mod, kf_hid): (bool, usize) = patch_map_actors("KokiriForest_Adult", &mut kf_actors, &kf_links, &taggable, &vanilla_truth, &ungated_truth, &gate, "seed", 100);
        assert!(kf_mod, "sphere 0 Floormaster_Truth must be renamed to visible Enemy_Floormaster");
        assert_eq!(kf_hid, 0);
        assert!(kf_actors[0].get("Dynamic").is_none(), "sphere 0 Kokiri Forest must have 0 invisible enemies when threshold=1");
        assert_eq!(kf_actors[1].get("Gyaml").and_then(Node::as_str), Some("Enemy_Floormaster"));

        let mut gtg_actors: Vec<Node> = vec![
            Node::Map(vec![
                ("Gyaml".to_string(), Node::Str("Enemy_Keese_Truth".to_string())),
                ("Hash".to_string(), Node::U64(1)),
                ("Links".to_string(), Node::Arr(vec![Node::Map(vec![("Dst".to_string(), Node::U64(2))])])),
            ]),
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Node::U64(2))]),
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Node::U64(3))]),
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese_Truth".to_string())), ("Hash".to_string(), Node::U64(4))]),
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Floormaster_Truth".to_string())), ("Hash".to_string(), Node::U64(5))]),
        ];
        let mut gtg_links: Set<u64> = Set::new();
        collect_linked(&Node::Map(vec![("Actors".to_string(), Node::Arr(gtg_actors.clone()))]), &mut gtg_links);
        let (gtg_mod, n): (bool, usize) = patch_map_actors("GerudoTrainingGround", &mut gtg_actors, &gtg_links, &taggable, &vanilla_truth, &ungated_truth, &gate, "seed", 100);
        assert!(gtg_mod);
        assert_eq!(n, 2);
        assert!(gtg_actors[0].get("Dynamic").is_none(), "linked _Truth enemy must stay visible");
        assert!(gtg_actors[1].get("Dynamic").is_none(), "linked destination must not be hidden");
        assert_eq!(gtg_actors[2].get("Dynamic").and_then(|d| d.get(KEY)), Some(&Node::Bool(true)));
        assert_eq!(gtg_actors[3].get("Dynamic").and_then(|d| d.get(KEY)), Some(&Node::Bool(true)));
        assert_eq!(gtg_actors[4].get("Gyaml").and_then(Node::as_str), Some("Enemy_Floormaster_Truth"));
    }

    #[test]
    fn bug_aigroup_referenced_enemies_stay_visible_across_static_and_dynamic() {
        let taggable: Set<String> = ["Enemy_Keese", "Enemy_Stalfos"].into_iter().map(str::to_string).collect();
        let vanilla_truth: Set<String> = Set::new();
        let ungated_truth: Map<String, String> = Map::new();
        let gate: Gate = Gate::allow_all();
        let static_doc: Node = Node::Map(vec![
            (
                "AiGroups".to_string(),
                Node::Arr(vec![Node::Map(vec![
                    ("Logic".to_string(), Node::Str("Logic/Root/GerudoTrainingGround_KillRoom.logic.root.ain".to_string())),
                    (
                        "References".to_string(),
                        Node::Arr(vec![Node::Map(vec![("Reference".to_string(), Node::U64(42))])]),
                    ),
                ])]),
            ),
        ]);
        let mut dyn_actors: Vec<Node> = vec![
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Stalfos".to_string())), ("Hash".to_string(), Node::U64(42))]),
            Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Node::U64(43))]),
        ];
        let mut links: Set<u64> = Set::new();
        collect_linked(&static_doc, &mut links);
        collect_linked(&Node::Map(vec![("Actors".to_string(), Node::Arr(dyn_actors.clone()))]), &mut links);
        let (modified, n): (bool, usize) = patch_map_actors("GerudoTrainingGround", &mut dyn_actors, &links, &taggable, &vanilla_truth, &ungated_truth, &gate, "seed", 100);
        assert!(modified);
        assert_eq!(n, 1);
        assert!(dyn_actors[0].get("Dynamic").is_none(), "AiGroup-referenced door guard must stay visible");
        assert_eq!(dyn_actors[1].get("Dynamic").and_then(|d| d.get(KEY)), Some(&Node::Bool(true)));
    }

    #[test]
    fn feat_extra_wire_codes_preserve_existing_strings() {
        let sch: &crate::settings::Schema = crate::settings::schema();
        let cur: &crate::settings::Setting = sch.get(crate::difficulty::INVISIBLE).unwrap();
        let expected: [(&str, usize); 5] = [
            (crate::difficulty::invisible::DEFAULT, 0),
            (crate::difficulty::invisible::NONE, 1),
            (crate::difficulty::invisible::RARELY, 2),
            (crate::difficulty::invisible::UNCOMMONLY, 3),
            (crate::difficulty::invisible::COMMONLY, 4),
        ];
        for (id, code) in expected {
            assert_eq!(cur.choice_wire(id), Some(code), "{id}");
            assert_eq!(cur.choice_by_wire(code as u32).map(|c| c.id.as_str()), Some(id), "code {code}");
        }
        let mut old: crate::settings::Schema = sch.clone();
        let idx: usize = old.settings.iter().position(|x| x.id == crate::difficulty::INVISIBLE).unwrap();
        old.settings[idx] = crate::settings::Setting::choice(crate::difficulty::INVISIBLE_NUM, crate::difficulty::INVISIBLE, "difficulty", "Invisible Enemies", "default")
            .opt("default", "Default", "")
            .opt("none", "None", "");
        let mut vals: crate::settings::Vals = old.defaults();
        vals.insert(crate::difficulty::INVISIBLE.to_string(), crate::settings::Value::s("none"));
        let encoded: String = old.encode(&vals).unwrap();
        let decoded: crate::settings::Settings = crate::settings::Settings::decode(&encoded).unwrap().settings;
        assert_eq!(decoded.text(crate::difficulty::INVISIBLE).unwrap(), crate::difficulty::invisible::NONE);
    }

    #[test]
    fn feat_extra_gate_from_real_seed_covers_dungeon_lobbies() {
        let d: SliceData = SliceData::load().unwrap();
        let s: crate::settings::Settings = crate::settings::Settings::default();
        let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &s, "gate-real-seed", &crate::slice::generate::GenOpts::default()).unwrap();
        let gate: Gate = Gate::from_seed(&d, &g.seed_file).unwrap();
        assert!(gate.threshold.is_some());
        let water: &Vec<String> = gate.by_map.get("WaterTemple").unwrap();
        assert!(water.iter().any(|r| r == "Water Temple Lobby"), "WaterTemple missing lobby: {water:?}");
        let fire: &Vec<String> = gate.by_map.get("FireTemple").unwrap();
        assert!(fire.iter().any(|r| r == "Fire Temple Lower"), "FireTemple missing lobby: {fire:?}");
    }

    #[test]
    fn feat_extra_handles_random_enemy_sizes_clones() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let d: SliceData = SliceData::load().unwrap();
        let mut s: crate::settings::Settings = crate::settings::Settings::default();
        s.set(crate::difficulty::INVISIBLE, crate::settings::Value::s(crate::difficulty::invisible::COMMONLY)).unwrap();
        s.set(crate::difficulty::RANDOM_SIZES, crate::settings::Value::Bool(true)).unwrap();
        let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &s, "extra-plus-sizes", &crate::slice::generate::GenOpts::default()).unwrap();
        let load: PB = std::env::temp_dir().join("oie-extra-sizes");
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &root, &load, "ootrr-invis-sizes", crate::modpack::Host::Longshot).unwrap();
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let actor_dir: PB = b.root.join("romfs").join("Pack").join("Actor");
        let sizes: &SizeTable = size_data::table().unwrap();
        let allowed: Set<String> = allowed_kinds().unwrap();
        let gy_bytes: Vec<u8> = std::fs::read(b.root.join("romfs").join("RSDB").join("GameActorInfo.Product.111.rstbl.byml.zs")).unwrap();
        let gy: Byml = Byml::parse(&rf.zs.decompress(&gy_bytes).unwrap()).unwrap();
        let mut checked_allowed_clone: usize = 0;
        let mut checked_truth_clone: usize = 0;
        for entry in std::fs::read_dir(&actor_dir).unwrap() {
            let p: PB = entry.unwrap().path();
            let fname: String = p.file_name().unwrap().to_string_lossy().into_owned();
            let Some(name) = fname.strip_suffix(".pack.zs") else {
                continue;
            };
            if !name.starts_with("Enemy_C_") {
                continue;
            }
            let Some(base) = size_data::base_kind_of(name, sizes) else {
                continue;
            };
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(&p).unwrap()).unwrap()).unwrap();
            if let Some(te) = sarc::get(&es, TABLE) {
                let bb: Byml = Byml::parse(&te.data).unwrap();
                let rows_bb: &[Node] = bb.root.get(BOOLS).and_then(Node::as_arr).unwrap();
                assert!(rows_bb.iter().any(|r| r.get("BBKey").and_then(Node::as_str) == Some(KEY)), "{name} missing OotrrInvisible blackboard key");
                if base.ends_with("_Truth") {
                    checked_truth_clone += 1;
                } else if allowed.contains(base) {
                    let row: &Node = rows::find(&gy, name).unwrap();
                    assert_eq!(row.get(FLAG), Some(&Node::Bool(true)), "{name} missing IsAppearWithGlassTruth");
                    checked_allowed_clone += 1;
                }
            }
        }
        let _ = std::fs::remove_dir_all(&load);
        assert!(checked_allowed_clone > 0, "expected at least one resized allowed enemy clone");
        assert!(checked_truth_clone > 0, "expected at least one resized _Truth clone");
    }

    #[test]
    fn feat_extra_combines_with_enemy_backup_in_common_blackboard() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let d: SliceData = SliceData::load().unwrap();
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
