use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};

use crate::ainb::{audit, Ainb};
use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::difficulty::extras::{files, gyaml, raw, EXT, SKIP_DIR};
use crate::difficulty::gates::GRAPH;
use crate::difficulty::hook::ACTOR_INFO;
use crate::difficulty::respawn::gold::{self, Gold};
use crate::difficulty::respawn::killer::{
    self, DEAD_PREFIX, FAMILY_PREFIX, GEN_PREFIX, PENDING_KILLER, PLAYER_PACKS, RETRY_AINB,
};
use crate::difficulty::respawn::logic::{self, INST};
use crate::difficulty::respawn::{always, files as death_files, is_ordinary};
use crate::difficulty::size_data;
use crate::enemy_rando::data as ed;
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::pot_slice::twin::place::sync_load_groups;
use crate::qol::{edit_plain, edit_zs, Have};
use crate::romfs::Romfs;
use crate::slice::skull_edit::SKULL;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

const MAX_GROUP: usize = 120;

pub fn sanitize_family(raw_family: &str) -> String {
    raw_family.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn family_map() -> Res<BM<String, String>> {
    let d: &ed::Data = ed::data()?;
    let mut out: BM<String, String> = BM::new();
    for k in d.kinds.values() {
        if is_ordinary(&k.id) {
            let fam: String = sanitize_family(&k.family);
            if !fam.is_empty() {
                out.insert(k.id.clone(), fam);
            }
        }
    }
    Ok(out)
}

pub fn logic_path(module_ref: &str) -> Option<String> {
    let file: &str = module_ref.rsplit('/').next()?;
    let stem: &str = file.strip_suffix(".logic.module.ain")?;
    Some(format!("Logic/{stem}.logic.module.ainb"))
}

pub fn module_ref_of(stem: &str) -> String {
    format!("Logic/Module/{stem}/{stem}.logic.module.ain")
}

fn group_hash(map_stem: &str, idx: usize) -> u64 {
    let a: u32 = saved::hash(&format!("Ootrr_Respawn_G_{map_stem}_{idx}_a"));
    let b: u32 = saved::hash(&format!("Ootrr_Respawn_G_{map_stem}_{idx}_b"));
    ((a as u64) << 32) | (b as u64) | 1
}

fn ref_node(id: &str, h: u64) -> Node {
    Node::Map(vec![
        ("Id".to_string(), Node::Str(id.to_string())),
        ("Path".to_string(), Node::Str(String::new())),
        ("Reference".to_string(), Node::U64(h)),
    ])
}

fn ai_group_node(h: u64, module: &str, refs: Vec<Node>) -> Node {
    Node::Map(vec![
        ("Hash".to_string(), Node::U64(h)),
        ("Logic".to_string(), Node::Str(module.to_string())),
        ("References".to_string(), Node::Arr(refs)),
    ])
}

fn map_stem(path: &str) -> String {
    let file: &str = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(EXT).unwrap_or(file).to_string()
}

fn group_ref_counts(rf: &mut Romfs, have: Have, bancs: &[String]) -> Res<HM<String, usize>> {
    let mut counts: HM<String, usize> = HM::new();
    for p in bancs {
        let (bytes, _): (Vec<u8>, Option<u32>) = raw(rf, have, p)?;
        let y: Byml = Byml::parse(&bytes)?;
        if let Some(gs) = y.root.get("AiGroups").and_then(Node::as_arr) {
            for g in gs {
                if let Some(m) = g.get("Logic").and_then(Node::as_str).and_then(logic_path) {
                    *counts.entry(m).or_insert(0) += 1;
                }
            }
        }
    }
    Ok(counts)
}

fn find_actor_el(a: &Ainb, inst: &str) -> Option<usize> {
    (0..a.els.len()).find(|&i| {
        a.prop_str(i, INST) == Some(inst)
            && a.find_in(i, crate::gerudo_card::BOOL, logic::DELETE).is_some()
            && a.out_word(i, crate::gerudo_card::BOOL, 0).is_some()
    })
}

fn module_bytes(rf: &Romfs, have: Have, staged_logic: &HM<String, Vec<u8>>, path: &str) -> Res<Vec<u8>> {
    if let Some(b) = staged_logic.get(path) {
        return Ok(b.clone());
    }
    if let Some(b) = have(path) {
        return Ok(b);
    }
    rf.read_opt(path)?.ok_or_else(|| E::Msg(format!("respawn stage: a map names the logic module {path}, which neither the mod nor the game has")))
}

fn sized_map(fams: &BM<String, String>) -> Res<BM<String, String>> {
    let t: &size_data::SizeTable = size_data::table()?;
    let mut out: BM<String, String> = BM::new();
    for (kind, tiers) in &t.kinds {
        if let Some(fam) = fams.get(kind) {
            out.extend(tiers.values().map(|s| (s.actor.clone(), fam.clone())));
        }
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    Ok(stage_with(rf, have)?.0)
}

pub fn stage_with(rf: &mut Romfs, have: Have) -> Res<(Vec<Out>, Gold)> {
    let mut fams: BM<String, String> = family_map()?;
    let sized: BM<String, String> = sized_map(&fams)?;
    let bancs: Vec<String> = files(rf)?
        .into_iter()
        .filter(|p| p.ends_with(EXT) && !p.starts_with(SKIP_DIR) && !p.starts_with("AoC1/"))
        .collect();
    let ref_counts: HM<String, usize> = group_ref_counts(rf, have, &bancs)?;
    let base_logic: Vec<u8> = match have(GRAPH) {
        Some(b) => b,
        None => rf.read(GRAPH)?,
    };

    let mut outs: Vec<Out> = Vec::new();
    let mut family_slots: BM<String, usize> = BM::new();
    let mut staged_logic: HM<String, Vec<u8>> = HM::new();
    let mut wired_hashes: BS<u64> = BS::new();
    let mut golds: Gold = Gold::default();

    for path in &bancs {
        let (bytes, dict): (Vec<u8>, Option<u32>) = raw(rf, have, path)?;
        let mut y: Byml = Byml::parse(&bytes)?;
        let mut candidates: Vec<(u64, String)> = Vec::new();
        let mut has_gold: bool = false;
        if let Some(acts) = y.root.get("Actors").and_then(Node::as_arr) {
            for a in acts {
                let g: &str = gyaml(a);
                has_gold |= g == SKULL;
                if let Some(fam) = sized.get(g) {
                    fams.insert(g.to_string(), fam.clone());
                }
                if let (Some(h), Some(fam)) = (hash_of(a), fams.get(g))
                    && wired_hashes.insert(h)
                {
                    candidates.push((h, fam.clone()));
                }
            }
        }
        if candidates.is_empty() && !has_gold {
            continue;
        }
        let stem: String = map_stem(path);
        let cand_map: HM<u64, String> = candidates.iter().cloned().collect();
        let mut grouped: BS<u64> = BS::new();
        let mut banc_dirty: bool = false;

        if let Some(gs) = y.root.get_mut("AiGroups").and_then(Node::as_arr_mut) {
            for (gidx, g) in gs.iter_mut().enumerate() {
                let Some(logic_ref) = g.get("Logic").and_then(Node::as_str).map(str::to_string) else {
                    continue;
                };
                let Some(src_path) = logic_path(&logic_ref) else {
                    continue;
                };
                let mut hits: Vec<(u64, String, String)> = Vec::new();
                if let Some(refs) = g.get("References").and_then(Node::as_arr) {
                    for r in refs {
                        if let (Some(h), Some(id)) = (
                            r.get("Reference").and_then(|v| match v {
                                Node::U64(x) => Some(*x),
                                Node::I64(x) => Some(*x as u64),
                                _ => None,
                            }),
                            r.get("Id").and_then(Node::as_str),
                        ) && let Some(fam) = cand_map.get(&h)
                        {
                            hits.push((h, id.to_string(), fam.clone()));
                        }
                    }
                }
                if hits.is_empty() {
                    continue;
                }
                let mut a: Ainb = Ainb::parse(&module_bytes(rf, have, &staged_logic, &src_path)?)?;
                let mut wired_any: bool = false;
                for (h, inst, fam) in &hits {
                    if let Some(el) = find_actor_el(&a, inst) {
                        let slot: &mut usize = family_slots.entry(fam.clone()).or_insert(0);
                        let idx: i32 = *slot as i32;
                        *slot += 1;
                        let seed: String = format!("ootrr respawn {stem} g{gidx} {h:016x}");
                        logic::wire_actor(&mut a, el, fam, idx, &seed)?;
                        grouped.insert(*h);
                        wired_any = true;
                    }
                }
                if !wired_any {
                    continue;
                }
                let bad: Vec<String> = audit(&a);
                if !bad.is_empty() {
                    return Err(E::Msg(format!("respawn stage {src_path}: failed audit: {}", bad.join("; "))));
                }
                let out_bytes: Vec<u8> = a.write()?;
                let shared: bool = ref_counts.get(&src_path).copied().unwrap_or(0) > 1;
                if shared {
                    let clone_stem: String = format!("Ootrr_Respawn_{stem}_G{gidx}");
                    let clone_path: String = format!("Logic/{clone_stem}.logic.module.ainb");
                    g.set("Logic", Node::Str(module_ref_of(&clone_stem)));
                    staged_logic.insert(clone_path, out_bytes);
                    banc_dirty = true;
                } else {
                    staged_logic.insert(src_path, out_bytes);
                }
            }
        }

        let ungrouped: Vec<(u64, String)> = candidates.into_iter().filter(|(h, _)| !grouped.contains(h)).collect();
        if !ungrouped.is_empty() {
            let mut new_groups: Vec<Node> = Vec::new();
            for (chunk_idx, chunk) in ungrouped.chunks(MAX_GROUP).enumerate() {
                let mod_stem: String = format!("Ootrr_Respawn_{stem}_{chunk_idx}");
                let mod_path: String = format!("Logic/{mod_stem}.logic.module.ainb");
                let mut spec: Vec<(String, String, i32)> = Vec::with_capacity(chunk.len());
                let mut refs: Vec<Node> = Vec::with_capacity(chunk.len());
                for (i, (h, fam)) in chunk.iter().enumerate() {
                    let inst: String = format!("OotrrRespawn_{i:04}");
                    let slot: &mut usize = family_slots.entry(fam.clone()).or_insert(0);
                    let idx: i32 = *slot as i32;
                    *slot += 1;
                    spec.push((inst.clone(), fam.clone(), idx));
                    refs.push(ref_node(&inst, *h));
                }
                let mod_bytes: Vec<u8> = logic::build_ungrouped_module(&base_logic, &spec, &mod_stem)?;
                staged_logic.insert(mod_path, mod_bytes);
                new_groups.push(ai_group_node(group_hash(&stem, chunk_idx), &module_ref_of(&mod_stem), refs));
            }
            if y.root.get("AiGroups").is_none() {
                y.root.set("AiGroups", Node::Arr(Vec::new()));
            }
            if let Some(gs) = y.root.get_mut("AiGroups").and_then(Node::as_arr_mut) {
                gs.extend(new_groups);
                gs.sort_by_key(|g| hash_of(g).unwrap_or(0));
            }
            for chunk in ungrouped.chunks(MAX_GROUP) {
                let members: Vec<u64> = chunk.iter().map(|(h, _)| *h).collect();
                sync_load_groups(&mut y, &members);
            }
            banc_dirty = true;
        }

        let twins: Vec<(String, Vec<u8>)> = gold::stage_map(&mut golds, &mut y, &bytes, &stem, &mut family_slots, &mut |p: &str| module_bytes(rf, have, &staged_logic, p))?;
        banc_dirty |= !twins.is_empty();
        staged_logic.extend(twins);

        if banc_dirty {
            let out_bytes: Vec<u8> = y.write()?;
            let z: Vec<u8> = zs::compress_raw(&out_bytes, dict.or(Some(BANC_DICT)))?;
            outs.push(Out { path: path.clone(), old: bytes.len(), new: out_bytes.len(), z });
        }
    }

    for (p, data) in staged_logic {
        let old: usize = rf.size(&p)?.unwrap_or(0) as usize;
        outs.push(Out { path: p, old, new: data.len(), z: data });
    }

    for f in death_files() {
        outs.push(edit_plain(rf, have, &f, always)?);
    }
    for p in PLAYER_PACKS {
        outs.push(edit_zs(rf, have, p, killer::patch_player_pack)?);
    }
    outs.push(edit_zs(rf, have, ACTOR_INFO, killer::grow_player_heap)?);
    outs.push(edit_plain(rf, have, RETRY_AINB, killer::patch_retry)?);
    if !golds.slots.is_empty() {
        let donor: Vec<u8> = rf.read_zs(gold::NONE_DONOR)?;
        outs.push(edit_zs(rf, have, gold::PACK, |raw| gold::with_none_table(raw, &donor))?);
    }

    let gen_rows: Vec<(String, i32)> = family_slots.keys().map(|f| (format!("{GEN_PREFIX}{f}"), 1)).collect();
    let dead_arrays: Vec<(String, usize)> = family_slots.iter().map(|(f, &n)| (format!("{DEAD_PREFIX}{f}"), n)).collect();
    let mut ram_strs: Vec<(String, String)> = Vec::with_capacity(fams.len() + 1);
    ram_strs.push((PENDING_KILLER.to_string(), String::new()));
    for (kind, fam) in &fams {
        let key: String = format!("{FAMILY_PREFIX}{kind}");
        if family_slots.contains_key(fam) && key.len() <= saved::MAX_NAME {
            ram_strs.push((key, fam.clone()));
        }
    }
    if family_slots.contains_key(gold::FAMILY) {
        ram_strs.push((format!("{FAMILY_PREFIX}{SKULL}"), gold::FAMILY.to_string()));
    }
    outs.push(edit_zs(rf, have, LIST, |raw_list| {
        let mut y: Byml = Byml::parse(raw_list)?;
        saved::add_ints_with(&mut y, &gen_rows)?;
        saved::add_int_arrays(&mut y, &dead_arrays)?;
        saved::add_ram_str64s(&mut y, &ram_strs)?;
        y.write()
    })?);

    Ok((outs, golds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom_enemies::gerudo::{DROP_SUB_NONE, DROP_TABLE_NONE};
    use crate::difficulty::hook::actor_of;
    use crate::pickup_pack::rows;
    use crate::rsizetable::{self, Rst};
    use std::path::PathBuf as PB;

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn family_map_sanitizes_all_ordinary_kinds() {
        let m: BM<String, String> = family_map().unwrap();
        assert!(m.len() > 40, "ordinary kinds: {}", m.len());
        assert_eq!(m.get("Enemy_Keese_Fire").map(String::as_str), Some("Keese"));
        assert_eq!(m.get("Enemy_Stalfos").map(String::as_str), Some("Stalfos"));
        assert!(m.values().all(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_alphanumeric())));
    }

    #[test]
    fn full_on_defeat_stage_builds_cleanly_on_real_romfs() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        assert!(outs.iter().any(|o| o.path == LIST));
        assert!(outs.iter().any(|o| o.path == RETRY_AINB));
        for p in PLAYER_PACKS {
            assert!(outs.iter().any(|o| o.path == p), "missing {p}");
        }
        let logic_count: usize = outs.iter().filter(|o| o.path.starts_with("Logic/")).count();
        assert!(logic_count > 10, "expected staged logic modules, got {logic_count}");

        let info: &Out = outs.iter().find(|o| o.path == ACTOR_INFO).unwrap();
        let before: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let after: Byml = Byml::parse(&rf.zs.decompress(&info.z).unwrap()).unwrap();
        let heap = |y: &Byml, n: &str| -> i32 {
            match rows::find(y, n).and_then(|r| r.get(rows::HEAP)) {
                Some(Node::I32(v)) => *v,
                other => panic!("{n}: {other:?}"),
            }
        };
        for p in PLAYER_PACKS {
            let n: &str = actor_of(p).unwrap();
            assert_eq!(heap(&after, n), heap(&before, n) + killer::PLAYER_HEAP, "{n}");
        }

        for p in PLAYER_PACKS {
            let o: &Out = outs.iter().find(|o| o.path == p).unwrap();
            let mut table: Rst = rsizetable::load(&mut rf).unwrap();
            let sizes = |t: &Rst| -> Vec<u32> { killer::REACTION_GRAPHS.iter().map(|g| t.get(g).unwrap_or_else(|| panic!("{g} has no size"))).collect() };
            let old: Vec<u32> = sizes(&table);
            let pack: u32 = table.get(p).unwrap();
            assert_eq!(crate::staging::grow_out(&mut rf, &mut table, o).unwrap(), 9, "{p}");
            assert!(table.get(p).unwrap() > pack, "{p}");
            assert!(sizes(&table).iter().zip(&old).all(|(new, was)| new > was), "{p}");
            let raw: usize = o.new - o.old;
            eprintln!("{p}: {raw} bytes larger");
        }

        let o: &Out = outs.iter().find(|o| o.path == gold::PACK).unwrap();
        let mut table: Rst = rsizetable::load(&mut rf).unwrap();
        for f in [DROP_TABLE_NONE, DROP_SUB_NONE] {
            assert!(table.get(f).is_some(), "{f} has no size");
        }
        let (pack, param): (u32, u32) = (table.get(gold::PACK).unwrap(), table.get(gold::DROP_PARAM).unwrap());
        assert_eq!(crate::staging::grow_out(&mut rf, &mut table, o).unwrap(), 2);
        assert!(table.get(gold::PACK).unwrap() > pack && table.get(gold::DROP_PARAM).unwrap() > param);
    }

    #[test]
    fn bug_aigroup_load_groups_game_maps_load_their_respawning_enemies_as_one() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        let maps: Vec<&Out> = outs.iter().filter(|o| o.path.starts_with("Banc/")).collect();
        assert!(maps.iter().any(|o| o.path.ends_with("/ForestTemple_Static.bcett.byml.zs")));
        for o in maps {
            println!("{}", o.path);
            crate::pot_slice::twin::place::assert_aigroup_load_groups(&Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap());
        }
    }

    #[test]
    fn gold_skulltulas_get_76_twins_and_every_original_stays_as_it_was() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (outs, golds): (Vec<Out>, Gold) = stage_with(&mut rf, &none).unwrap();
        let mut why: BM<&str, usize> = BM::new();
        for w in golds.skipped.values() {
            *why.entry(*w).or_insert(0) += 1;
        }
        eprintln!("gold skulltulas: {} twins, skipped {why:?}", golds.slots.len());
        assert_eq!(golds.slots.len(), 76);
        assert_eq!(why, BM::from([(gold::SKIP_SOIL, 10), (gold::SKIP_NESTED, 8), (gold::SKIP_CIRCULAR, 5), (gold::SKIP_WARP, 1)]));
        assert!(!golds.slots.keys().any(|h| golds.skipped.contains_key(h)));
        let twins: BS<u64> = golds.slots.keys().map(|h| gold::twin_hash(*h)).collect();
        let slots: BS<i32> = golds.slots.values().copied().collect();
        assert_eq!((twins.len(), slots.len()), (76, 76));

        let mut kept: usize = 0;
        for o in outs.iter().filter(|o| o.path.starts_with("Banc/")) {
            let old: Byml = Byml::parse(&rf.read_zs(&o.path).unwrap()).unwrap();
            let new: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let before: &[Node] = old.root.get("Actors").and_then(Node::as_arr).unwrap();
            let after: &[Node] = new.root.get("Actors").and_then(Node::as_arr).unwrap();
            assert_eq!(&after[..before.len()], before, "{}: an original actor changed", o.path);
            assert!(!before.iter().any(|a| hash_of(a).is_some_and(|h| twins.contains(&h))), "{}", o.path);
            for t in &after[before.len()..] {
                assert!(twins.contains(&hash_of(t).unwrap()), "{}", o.path);
                assert!(t.get("Dynamic").unwrap().get(crate::pots::DROP).is_none());
                assert_eq!(t.get("Dynamic").unwrap().get("Drop__DropTable").and_then(Node::as_str), Some("None"));
            }
            kept += before.iter().filter(|a| gyaml(a) == SKULL).count();
        }
        eprintln!("gold skulltulas: {kept} original map entries unchanged");
        for o in outs.iter().filter(|o| o.path.starts_with("Logic/")) {
            let a: Ainb = Ainb::parse(&o.z).unwrap();
            assert!(audit(&a).is_empty(), "{}", o.path);
        }
    }

    #[test]
    fn a_missing_logic_module_is_an_error() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let path: &str = "Logic/Ootrr_NotThere.logic.module.ainb";
        assert!(module_bytes(&rf, &none, &HM::new(), path).unwrap_err().to_string().contains(path));
        let held = |p: &str| -> Option<Vec<u8>> { (p == path).then(|| vec![7]) };
        assert_eq!(module_bytes(&rf, &held, &HM::new(), path).unwrap(), vec![7]);
    }

    #[test]
    fn a_sized_enemy_counts_for_the_family_of_its_kind() {
        let fams: BM<String, String> = family_map().unwrap();
        let sized: BM<String, String> = sized_map(&fams).unwrap();
        assert!(!sized.is_empty());
        for (kind, tiers) in &size_data::table().unwrap().kinds {
            for s in tiers.values() {
                assert_eq!(sized.get(&s.actor), fams.get(kind), "{kind}");
            }
        }
    }
}
