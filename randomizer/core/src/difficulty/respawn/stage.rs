use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};

use crate::ainb::{audit, Ainb};
use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::difficulty::extras::{files, gyaml, raw, EXT, SKIP_DIR};
use crate::difficulty::gates::GRAPH;
use crate::difficulty::respawn::killer::{
    self, DEAD_PREFIX, FAMILY_PREFIX, GEN_PREFIX, PENDING_KILLER, PLAYER_PACKS, RETRY_AINB,
};
use crate::difficulty::respawn::logic::{self, INST};
use crate::difficulty::respawn::{always, files as death_files, is_ordinary};
use crate::enemy_rando::data as ed;
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::qol::{edit_plain, edit_zs, Have};
use crate::romfs::Romfs;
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

fn logic_path(module_ref: &str) -> Option<String> {
    let file: &str = module_ref.rsplit('/').next()?;
    let stem: &str = file.strip_suffix(".logic.module.ain")?;
    Some(format!("Logic/{stem}.logic.module.ainb"))
}

fn module_ref_of(stem: &str) -> String {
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

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let fams: BM<String, String> = family_map()?;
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

    for path in &bancs {
        let (bytes, dict): (Vec<u8>, Option<u32>) = raw(rf, have, path)?;
        let mut y: Byml = Byml::parse(&bytes)?;
        let mut candidates: Vec<(u64, String)> = Vec::new();
        if let Some(acts) = y.root.get("Actors").and_then(Node::as_arr) {
            for a in acts {
                let g: &str = gyaml(a);
                if let (Some(h), Some(fam)) = (hash_of(a), fams.get(g))
                    && wired_hashes.insert(h)
                {
                    candidates.push((h, fam.clone()));
                }
            }
        }
        if candidates.is_empty() {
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
                let src_bytes: Vec<u8> = match staged_logic.get(&src_path) {
                    Some(b) => b.clone(),
                    None => match have(&src_path) {
                        Some(b) => b,
                        None => match rf.read_opt(&src_path)? {
                            Some(b) => b,
                            None => continue,
                        },
                    },
                };
                let mut a: Ainb = Ainb::parse(&src_bytes)?;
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
            banc_dirty = true;
        }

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
    outs.push(edit_plain(rf, have, RETRY_AINB, killer::patch_retry)?);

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
    outs.push(edit_zs(rf, have, LIST, |raw_list| {
        let mut y: Byml = Byml::parse(raw_list)?;
        saved::add_ints_with(&mut y, &gen_rows)?;
        saved::add_int_arrays(&mut y, &dead_arrays)?;
        saved::add_ram_str64s(&mut y, &ram_strs)?;
        y.write()
    })?);

    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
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
    }
}
