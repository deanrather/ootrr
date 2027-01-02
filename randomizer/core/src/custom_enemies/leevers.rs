use crate::byml::{Byml, Node};
use crate::custom_enemies::pack;
pub use crate::custom_enemies::pack::{actor_file, bsa_file, current, pack_of, perception_file, sched_file, sized, table_file, work, Made};
use crate::difficulty::extras::EXT;
use crate::difficulty::size_data::is_sized_of;
use crate::error::{Error, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::Out;

pub const GLOBAL: &str = "Pack/AI.Global.Product.111.pack.zs";
pub const BASE: &str = "Enemy_Leever_Fixed";
pub const GIANT_BASE: &str = "Enemy_Leever_Big";
pub const SMALL_CLASS: &str = "Enemy_C_Leever";
pub const GIANT_CLASS: &str = "Enemy_C_LeeverGiant";
pub const GIANT_LIFE: i32 = 16;
pub const GIANT_ATTACK: i32 = 3;
pub const NOTE: &str = "At Lon Lon Ranch the guards are Leevers: a giant one with eight times the life and five small ones, which come up out of the grass and fight until you beat them. They are two new kinds copied from the Wasteland's fixed Leever with the sand test and the dive away cut out. The game's own Leevers are not touched.";

const SMALL_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_Leever.json");
const GIANT_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_LeeverGiant.json");

pub fn classes(giant: bool, placed: bool) -> Vec<&'static str> {
    match (giant, placed) {
        (true, _) => vec![SMALL_CLASS, GIANT_CLASS],
        (false, true) => vec![SMALL_CLASS],
        (false, false) => Vec::new(),
    }
}

pub fn is_custom(kind: &str) -> bool {
    kind == SMALL_CLASS || kind == GIANT_CLASS
}

pub fn base_of(kind: &str) -> Option<&'static str> {
    match kind {
        SMALL_CLASS => Some(BASE),
        GIANT_CLASS => Some(GIANT_BASE),
        _ => None,
    }
}

fn matches_class(gy: &str, class: &str) -> bool {
    gy == class || gy.strip_prefix(class).is_some_and(|r: &str| r.starts_with("_Size")) || is_sized_of(gy, class)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    let mut small: bool = false;
    let mut giant: bool = false;
    for o in outs.iter().filter(|o: &&Out| o.path.starts_with("Banc/") && o.path.ends_with(EXT)) {
        let raw: Vec<u8> = rf.zs.decompress(&o.z)?;
        let y: Byml = Byml::parse(&raw)?;
        let acts: &[Node] = y.root.get("Actors").and_then(|l: &Node| l.as_arr()).unwrap_or(&[]);
        for a in acts {
            let Some(gy) = a.get("Gyaml").and_then(|v: &Node| v.as_str()) else {
                continue;
            };
            if matches_class(gy, SMALL_CLASS) {
                small = true;
            }
            if matches_class(gy, GIANT_CLASS) {
                giant = true;
            }
        }
        if small && giant {
            break;
        }
    }
    let mut out: Vec<&'static str> = Vec::new();
    if small {
        out.push(SMALL_CLASS);
    }
    if giant {
        out.push(GIANT_CLASS);
    }
    Ok(out)
}

pub fn classes_placed(rf: &mut Romfs, outs: &[Out], giant: bool, swapped: bool) -> Res<Vec<&'static str>> {
    let mut out: Vec<&'static str> = if giant {
        vec![SMALL_CLASS, GIANT_CLASS]
    } else {
        placed(rf, outs)?
    };
    if swapped && out.is_empty() {
        out.push(SMALL_CLASS);
    }
    Ok(out)
}

fn recipe_for(class: &str) -> Res<Recipe> {
    let raw: &str = match class {
        SMALL_CLASS => SMALL_RECIPE,
        GIANT_CLASS => GIANT_RECIPE,
        _ => return Err(Error::Msg(format!("leever gate: {class} is not a custom leever"))),
    };
    parse(raw).map_err(|e| Error::Msg(format!("leever gate recipe for {class}: {e}")))
}

pub fn stage_with(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str], layers: &Layers) -> Res<Made> {
    if classes.is_empty() {
        return Ok(Made::default());
    }
    let parsed: Vec<Recipe> = classes.iter().map(|c| {
        let r: Recipe = recipe_for(c)?;
        layers.resolve(&r).map_err(|e| Error::Msg(e.to_string()))
    }).collect::<Res<Vec<Recipe>>>()?;
    let refs: Vec<&Recipe> = parsed.iter().collect();
    let (m, _notes): (Made, Vec<fa::Note>) = fa::stage_many_layers(rf, have, rst, &refs, layers).map_err(|f| Error::Msg(f.to_string()))?;
    Ok(m)
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    stage_with(rf, have, rst, classes, &Layers::default())
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if classes.is_empty() {
        return Ok((0, Vec::new()));
    }
    pack::write_staged_records(rf, pk, rst, "leever gate: no size table", |rf, have, t| stage_with(rf, have, t, classes, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::custom_enemies::floormaster_mini::stem;
    use crate::difficulty::size_shapes::unwork;
    use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO};
    use crate::pickup_pack::tag::{Table, TAG};
    use crate::rsizetable;
    use crate::sarc::{self, Entry};

    const BOOL: usize = 1;
    const VEC3F: usize = 4;
    const SET_VERB: &str = "ExecuteBSASetActionVerb";
    const WAIT_VERB: i32 = 40;
    const SAND_QUERY: &str = "QueryPhysicsIsMaterialContactToSphere";
    const FORBID_QUERY: &str = "QuerySensorHitIsContactForbidAutoPlacementArea";
    const TARGET_SEARCH: &str = "EnemyCommmon.PerceptionTargetSearchAndSet.module";
    const ANCHOR_HOME: &str = "ExecuteSetHomePosFromRoomAnchor";
    const LIFE_PARAMS_FILE: &str = "Life/LifeParameters/Enemy_Leever.game__life__LifeParameters.bgyml";
    const ATTACK_FILE: &str = "GameBalance/AttackParam/Enemy_Leever.game__gamebalance__AttackParam.bgyml";
    const SIGHT_RANGE: f32 = 12.0;

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn get<'a>(es: &'a [Entry], p: &str) -> &'a Entry {
        es.iter().find(|e| e.name == p).unwrap_or_else(|| panic!("missing {p}"))
    }

    fn ain_to_path(ain: &str) -> String {
        let f: &str = ain.rsplit('/').next().unwrap();
        let st: &str = f.strip_suffix(".ain").unwrap_or(f);
        format!("AI/{st}.ainb")
    }

    fn readers(a: &Ainb, query_cls: &str) -> usize {
        let qs: Vec<i16> = a.find_els(query_cls).into_iter().map(|i| i as i16).collect();
        (0..a.els.len()).map(|i| a.input_ids(i, BOOL).into_iter().filter(|g| a.input(BOOL, *g).is_some_and(|x| qs.contains(&x.src))).count()).sum()
    }

    fn entries(rf: &mut Romfs, path: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(path).unwrap()).unwrap()
    }

    fn made(rf: &mut Romfs) -> Made {
        let t: Rst = rsizetable::load(rf).unwrap();
        stage(rf, &none, &t, &[SMALL_CLASS, GIANT_CLASS]).unwrap()
    }

    fn staged_pack(rf: &mut Romfs, m: &Made, class: &str) -> Vec<Entry> {
        let out: &Out = m.outs.iter().find(|o| o.path == pack_of(class)).unwrap();
        sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap()
    }

    #[test]
    fn a_sized_leever_counts_as_its_base_leever_class() {
        assert!(matches_class("Enemy_C_XL_Leever", SMALL_CLASS));
        assert!(matches_class("Enemy_C_XS_LeeverGiant", GIANT_CLASS));
        assert!(!matches_class("Enemy_C_XS_LeeverGiant", SMALL_CLASS));
        assert!(!matches_class("Enemy_C_M_Leever", SMALL_CLASS));
    }

    #[test]
    fn the_clone_packs_isolate_their_ai_from_global_and_patch_all_graphs() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let base: Vec<Entry> = entries(&mut rf, &pack_of(BASE));
        let big_base: Vec<Entry> = entries(&mut rf, &pack_of(GIANT_BASE));
        let modules: Vec<Entry> = entries(&mut rf, GLOBAL);
        let m: Made = made(&mut rf);
        for class in [SMALL_CLASS, GIANT_CLASS] {
            let es: Vec<Entry> = staged_pack(&mut rf, &m, class);
            let orig: &[Entry] = if class == GIANT_CLASS { &big_base } else { &base };
            for b in orig.iter().filter(|b| !b.name.ends_with(".engine__actor__ActorParam.bgyml")) {
                assert_eq!(get(&es, &b.name).data, b.data, "{}", b.name);
            }
            let act: Byml = Byml::parse(&get(&es, &actor_file(class)).data).unwrap();
            let bsa_ref: &str = act.root.get("Components").and_then(|c| c.get("BSARef")).and_then(Node::as_str).unwrap().trim_start_matches('?');
            let perc_ref: &str = act.root.get("Components").and_then(|c| c.get("PerceptionReceiverRef")).and_then(Node::as_str).unwrap().trim_start_matches('?');
            let bsa: Byml = Byml::parse(&get(&es, bsa_ref).data).unwrap();
            let brain_path: String = ain_to_path(bsa.root.get("BrainAinPath").and_then(Node::as_str).unwrap());
            let util_path: String = ain_to_path(bsa.root.get("UtilityAinPath").and_then(Node::as_str).unwrap());
            let aroot_path: String = ain_to_path(bsa.root.get("ActionSlotMainAin").and_then(Node::as_str).unwrap());
            let sched_path: String = unwork(bsa.root.get("SchedulerParamPath").and_then(Node::as_str).unwrap()).unwrap();
            for p in [&brain_path, &util_path, &aroot_path] {
                assert!(modules.iter().all(|g| g.name != *p), "{class} collides with AI.Global: {p}");
            }
            let sched: Byml = Byml::parse(&get(&es, &sched_path).data).unwrap();
            let seq_path: String = unwork(sched.root.get("BrainVerbs").and_then(Node::as_arr).unwrap()[0].get("ActionSeqContainer").and_then(Node::as_str).unwrap()).unwrap();
            let seq: Byml = Byml::parse(&get(&es, &seq_path).data).unwrap();
            let land_path: String = ain_to_path(seq.root.get("ActionSeqs").and_then(Node::as_arr).unwrap()[1].get("AinPath").and_then(Node::as_str).unwrap());

            let aroot: Ainb = Ainb::parse(&get(&es, &aroot_path).data).unwrap();
            assert!(audit(&aroot).is_empty(), "{class} action root audit: {:?}", audit(&aroot));
            let cloned_mods: Vec<String> = super::super::floormaster_mini::files(&aroot)
                .into_iter()
                .map(|f| format!("AI/{f}"))
                .filter(|p| modules.iter().all(|g| g.name != *p) && orig.iter().all(|o| o.name != *p))
                .collect();
            assert!(cloned_mods.len() >= 4, "{class} expected at least 4 cloned action modules, got {cloned_mods:?}");
            for mp in &cloned_mods {
                let ma: Ainb = Ainb::parse(&get(&es, mp).data).unwrap();
                assert!(audit(&ma).is_empty(), "{class} {mp} audit: {:?}", audit(&ma));
                assert_eq!(readers(&ma, SAND_QUERY), 0, "{class} {mp} still reads sand query");
            }
            let run_path: &String = cloned_mods.iter().find(|p| p.contains("LeeverC_") && p.contains(".action.Run.")).unwrap();
            if class == GIANT_CLASS {
                let ncmd: usize = aroot.cmds.len() / 0x18;
                let run_el: usize = (0..ncmd)
                    .find_map(|c| {
                        let off: usize = c * 0x18;
                        let name_off: u32 = u32::from_le_bytes([aroot.cmds[off], aroot.cmds[off + 1], aroot.cmds[off + 2], aroot.cmds[off + 3]]);
                        (aroot.pool.get(name_off) == Some("Run")).then(|| u16::from_le_bytes([aroot.cmds[off + 0x14], aroot.cmds[off + 0x15]]) as usize)
                    })
                    .unwrap();
                assert_eq!(aroot.el_name(run_el), stem(run_path));
            }
            let perc: Byml = Byml::parse(&get(&es, perc_ref).data).unwrap();
            assert_eq!(perc.root.get("IsForceNormalCalcMethod"), Some(&Node::Bool(true)));
            assert_eq!(perc.root.get("IsForceSystemRange"), Some(&Node::Bool(false)));
            assert_eq!(perc.root.get("SightParam").and_then(|s| s.get("DiscoverHorizontalRange")), Some(&Node::F32(SIGHT_RANGE)));
            assert_eq!(perc.root.get("SightParam").and_then(|s| s.get("IsCastRayForSightOcclusion")), Some(&Node::Bool(true)));
            assert_eq!(perc.root.get("UseSight"), Some(&Node::Bool(true)));
            assert_eq!(perc.root.get("UseIntuition"), Some(&Node::Bool(false)));
            assert_eq!(perc.root.get("DisableIfInsideEnemyForbidArea"), Some(&Node::Bool(false)));
            assert_eq!(perc.root.get("NoReceiveEmitInEnemyForbidArea"), Some(&Node::Bool(false)));

            let brain: Ainb = Ainb::parse(&get(&es, &brain_path).data).unwrap();
            assert!(audit(&brain).is_empty(), "{class} brain audit: {:?}", audit(&brain));
            let ts: usize = brain.find_els(TARGET_SEARCH)[0];
            assert_eq!(brain.in_s32(ts, "SenseType"), Some(1));
            assert_eq!(brain.in_s32(ts, "TargetSlot"), Some(0));

            let util: Ainb = Ainb::parse(&get(&es, &util_path).data).unwrap();
            assert!(audit(&util).is_empty(), "{class} utility audit: {:?}", audit(&util));
            let anch: usize = util.find_els(ANCHOR_HOME)[0];
            assert!(!(0..util.els.len()).filter(|&i| util.el_type(i) == 3).any(|i| util.params.get(i).is_some_and(|p| p.group(2).iter().any(|pl| pl.a as usize == anch))));

            let land: Ainb = Ainb::parse(&get(&es, &land_path).data).unwrap();
            assert!(audit(&land).is_empty(), "{class} land audit: {:?}", audit(&land));
            assert_eq!(readers(&land, SAND_QUERY), 0, "{class} land still reads sand query");
            let v: usize = land.find_els(SET_VERB)[0];
            assert_eq!(land.in_s32(v, "ActionVerb"), Some(WAIT_VERB));
            assert_eq!(land.prop_s32(v, "ResultPolicy"), Some(0));
            let f_el: usize = land.find_els("SelectorGenericBoolForceResult")[0];
            let f_g: usize = land.find_in(f_el, BOOL, "IsForce").unwrap();
            assert_eq!(land.input(BOOL, f_g).map(|x| x.src), Some(-1));
            let sel: usize = (0..land.els.len()).find(|&i| land.el_type(i) == 7).unwrap();
            assert_eq!(land.prop_s32(sel, "CalculateTiming"), Some(1));
            let tgt_el: usize = land.find_els("QueryTargetGetTargetInfoActor").into_iter().find(|&i| land.in_s32(i, "TargetSlot") == Some(0)).unwrap();
            let tgt_in: crate::ainb::Input = land.input(BOOL, land.find_in(sel, BOOL, "Input").unwrap()).unwrap();
            assert_eq!(tgt_in.src, tgt_el as i16);
            let out_off: usize = (land.params[tgt_el].ioe[BOOL][2] as usize + tgt_in.plug as usize) * 4;
            let out_word: u32 = u32::from_le_bytes(land.outs[BOOL][out_off..out_off + 4].try_into().unwrap());
            assert_ne!(out_word & crate::ainb::build::LINKED, 0);

            let run: Ainb = Ainb::parse(&get(&es, run_path).data).unwrap();
            assert!(audit(&run).is_empty(), "{class} run audit: {:?}", audit(&run));
            assert_eq!(readers(&run, FORBID_QUERY), 0, "{class} run still reads forbid query");
            let mv: usize = run.find_els("ExecuteBlackboardSetVec3fToBlackBoard").into_iter().find(|&i| run.prop_bool(i, "ExecuteOnce") == Some(false)).unwrap();
            assert_eq!(run.prop_str(mv, "BlackboardKey"), Some("MoveDir"));
            let g_mv: usize = run.find_in(mv, VEC3F, "Vector").unwrap();
            let dir_q: usize = run.input(VEC3F, g_mv).unwrap().src as usize;
            let sp_q: usize = run.input(VEC3F, run.find_in(dir_q, VEC3F, "StartPosition").unwrap()).unwrap().src as usize;
            assert_eq!(run.el_name(sp_q), "QueryActorGetPosition");
            let hit_q: usize = run.find_els("QuerySensorHitGetAtHitInfo")[0];
            let hit_readers: Vec<usize> = (0..run.els.len())
                .filter(|&i| run.input_ids(i, BOOL).into_iter().any(|g| run.input(BOOL, g).is_some_and(|x| x.src == hit_q as i16)))
                .collect();
            assert_eq!(hit_readers.len(), 1, "{class} expected only bounce selector to read AtHitInfo");
            let b_sel: usize = hit_readers[0];
            assert_eq!(run.el_type(b_sel), 7);
            let b_state: usize = run.params[b_sel].group(2).iter().find(|p| run.pool.get(p.b) == Some("True")).unwrap().a as usize;
            assert_eq!(run.el_type(b_state), 500);
            let b_enter: usize = run.params[b_state].group(2).iter().find(|p| run.pool.get(p.b) == Some("Enter")).unwrap().a as usize;
            assert_eq!(run.el_name(b_enter), "ExecuteBlackboardSetVec3fToBlackBoard");
            assert_eq!(run.prop_str(b_enter, "BlackboardKey"), Some("MoveDir"));
            let b_upd: usize = run.params[b_state].group(2).iter().find(|p| run.pool.get(p.b) == Some("Update")).unwrap().a as usize;
            let upd_names: Vec<&str> = run.params[b_upd].group(2).iter().map(|p| run.el_name(p.a as usize)).collect();
            assert!(upd_names.contains(&"ExecuteSensorHitPauseAlwaysEntityAt"));
            assert!(upd_names.contains(&"ExecuteASPlay"));
            assert!(upd_names.contains(&"OneShotPhysicsCctSetForwardSpeedMps"));
            assert!(upd_names.contains(&"ExecutePhysicsCctReduceVelocityByPlug"));
            assert!(!upd_names.contains(&"ExecuteBlackboardSetS32"));
        }
    }

    #[test]
    fn the_giant_has_eight_times_the_life_and_more_attack_and_the_small_clone_keeps_the_fixed_ones() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let base: Vec<Entry> = entries(&mut rf, &pack_of(BASE));
        let small: f32 = match Byml::parse(&get(&base, LIFE_PARAMS_FILE).data).unwrap().root.get("MaxLife") {
            Some(Node::F32(v)) => *v,
            Some(Node::I32(v)) => *v as f32,
            Some(Node::U32(v)) => *v as f32,
            other => panic!("no life: {other:?}"),
        };
        assert_eq!(GIANT_LIFE as f32, small * 8.0);
        let m: Made = made(&mut rf);
        let es: Vec<Entry> = staged_pack(&mut rf, &m, GIANT_CLASS);
        let act: Byml = Byml::parse(&get(&es, &actor_file(GIANT_CLASS)).data).unwrap();
        assert_eq!(act.root.get("$parent"), None);
        let life_ref: &str = act.root.get("Components").and_then(|c| c.get("LifeRef")).and_then(Node::as_str).unwrap().trim_start_matches('?');
        let life_y: Byml = Byml::parse(&get(&es, life_ref).data).unwrap();
        let lp_path: String = unwork(life_y.root.get("LifeParameters").and_then(Node::as_str).unwrap()).unwrap();
        let l: Byml = Byml::parse(&get(&es, &lp_path).data).unwrap();
        assert_eq!(l.root.get("MaxLife"), Some(&Node::I32(GIANT_LIFE)));
        let gpt_ref: &str = act.root.get("Components").and_then(|c| c.get("GameParameterTableRef")).and_then(Node::as_str).unwrap().trim_start_matches('?');
        let gpt_y: Byml = Byml::parse(&get(&es, gpt_ref).data).unwrap();
        let atk_ref: &str = gpt_y.root.get("Components").and_then(|c| c.get("gamebalance_AttackParam")).and_then(Node::as_str).unwrap().trim_start_matches('?');
        let a: Byml = Byml::parse(&get(&es, atk_ref).data).unwrap();
        let was: Byml = Byml::parse(&get(&base, ATTACK_FILE).data).unwrap();
        assert_eq!(was.root.get("BaseAttackPower").map(|n| format!("{n:?}")), Some("I32(2)".to_string()));
        assert_eq!(a.root.get("BaseAttackPower"), Some(&Node::I32(GIANT_ATTACK)));
        let small_es: Vec<Entry> = staged_pack(&mut rf, &m, SMALL_CLASS);
        let small_act: Byml = Byml::parse(&get(&small_es, &actor_file(SMALL_CLASS)).data).unwrap();
        let small_life: &str = small_act.root.get("Components").and_then(|c| c.get("LifeRef")).and_then(Node::as_str).unwrap().trim_start_matches('?');
        assert_eq!(get(&small_es, small_life).data, get(&base, small_life).data);
    }

    #[test]
    fn the_vanilla_leever_packs_and_the_shared_ai_pack_are_never_written() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let vanilla: Vec<String> = ["Enemy_Leever", "Enemy_Leever_Big", "Enemy_Leever_Fixed"].iter().map(|n| pack_of(n)).chain([GLOBAL.to_string()]).collect();
        let m: Made = made(&mut rf);
        assert!(m.outs.iter().all(|o| !vanilla.contains(&o.path)));
        let paths: Vec<&str> = m.outs.iter().map(|o| o.path.as_str()).collect();
        assert!(paths.contains(&pack_of(SMALL_CLASS).as_str()) && paths.contains(&pack_of(GIANT_CLASS).as_str()));
        let o: crate::difficulty::Opts = crate::difficulty::Opts { gates: true, ..crate::difficulty::Opts::default() };
        let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &o, &none, "seed").unwrap();
        assert!(!outs.is_empty());
        let written: Vec<&str> = outs.iter().map(|x| x.path.as_str()).filter(|p| vanilla.iter().any(|v| v == p)).collect();
        assert!(written.is_empty(), "vanilla packs written: {written:?}");
    }

    #[test]
    fn the_actor_rows_and_tags_of_both_clones_follow_the_fixed_leever() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let m: Made = made(&mut rf);
        let info: Byml = Byml::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == ACTOR_INFO).unwrap().z).unwrap()).unwrap();
        let game: Byml = Byml::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == GAME_ACTOR_INFO).unwrap().z).unwrap()).unwrap();
        for c in [SMALL_CLASS, GIANT_CLASS] {
            assert!(rows::find(&info, c).is_some() && rows::find(&game, c).is_some(), "{c}");
        }
        assert!(rows::find(&info, BASE).is_some());
        let t: Table = Table::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == TAG).unwrap().z).unwrap()).unwrap();
        assert_eq!(t.tags_of(SMALL_CLASS), t.tags_of(BASE));
        assert_eq!(t.tags_of(GIANT_CLASS), t.tags_of(GIANT_BASE));
    }

    #[test]
    fn the_edit_is_the_same_every_time() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let a: Made = made(&mut rf);
        let b: Made = made(&mut rf);
        assert!(a.outs.iter().zip(b.outs.iter()).all(|(x, y)| x.path == y.path && x.z == y.z));
        assert_eq!(a.sizes, b.sizes);
    }

    const RUN_VERB: i32 = 4;
    const MOVES: [&str; 5] = ["BurrowAmbush", "RockFling", "SandCyclone", "SpineDart", "TwinRush"];
    const ALL: [&str; 5] = ["Enemy_Leever", BASE, GIANT_BASE, SMALL_CLASS, GIANT_CLASS];
    const SEQUENCE: u16 = 2;
    const COUNTER: &str = "ExecuteGenericCounter";

    fn recipe_of(layers: &Layers, kind: &str) -> Recipe {
        match layers.bases.get(kind) {
            Some(r) => r.clone(),
            None => recipe_for(kind).unwrap(),
        }
    }

    fn applied(rf: &mut Romfs, kind: &str, layers: &Layers) -> fa::Applied {
        let r: Recipe = layers.resolve(&recipe_of(layers, kind)).unwrap();
        let es: Vec<Entry> = entries(rf, &pack_of(&r.base));
        fa::apply(&es, &r, rf).unwrap_or_else(|e| panic!("{kind}: {e}"))
    }

    fn refd(es: &[Entry], from: &str, key: &str) -> Option<String> {
        let y: Byml = Byml::parse(&get(es, from).data).unwrap();
        let hit: Option<String> = key.split('/').try_fold(&y.root, |n, s| n.get(s)).and_then(Node::as_str).map(str::to_string);
        hit.or_else(|| {
            let up: String = y.root.get("$parent").and_then(Node::as_str).and_then(|p| p.strip_prefix('?').map(str::to_string).or_else(|| unwork(p)))?;
            refd(es, &up, key)
        })
    }

    fn file_of(r: &str) -> String {
        r.strip_prefix('?').map(str::to_string).or_else(|| unwork(r)).unwrap()
    }

    fn live_graphs(es: &[Entry], kind: &str) -> (Ainb, Ainb) {
        let bsa: String = file_of(&refd(es, &actor_file(kind), "Components/BSARef").unwrap());
        let root: Ainb = Ainb::parse(&get(es, &ain_to_path(&refd(es, &bsa, "ActionSlotMainAin").unwrap())).data).unwrap();
        let sched: Byml = Byml::parse(&get(es, &file_of(&refd(es, &bsa, "SchedulerParamPath").unwrap())).data).unwrap();
        let verbs: &[Node] = sched.root.get("BrainVerbs").and_then(Node::as_arr).unwrap();
        let mut lands: Vec<Ainb> = Vec::new();
        for v in verbs {
            let Some(asc) = v.get("ActionSeqContainer").and_then(Node::as_str).map(file_of) else { continue };
            let Some(e) = es.iter().find(|e| e.name == asc) else { continue };
            let y: Byml = Byml::parse(&e.data).unwrap();
            for s in y.root.get("ActionSeqs").and_then(Node::as_arr).unwrap_or(&[]) {
                if s.get("$type").and_then(Node::as_str) == Some("game__bsa__ActionSeq_Simple") {
                    let h: u32 = crate::murmur::murmur3_32(b"Run", 0);
                    let is_run: bool = matches!(s.get("ActionVerb"), Some(Node::U32(v)) if *v == h)
                        || matches!(s.get("ActionVerb"), Some(Node::I32(v)) if *v as u32 == h);
                    if !is_run {
                        continue;
                    }
                }
                let Some(ain) = s.get("AinPath").and_then(Node::as_str) else { continue };
                let Some(g) = es.iter().find(|e| e.name == ain_to_path(ain)) else { continue };
                let a: Ainb = Ainb::parse(&g.data).unwrap();
                if !run_picks(&a, 0..a.els.len()).is_empty() {
                    lands.push(a);
                }
            }
        }
        assert_eq!(lands.len(), 1, "{kind} must run exactly one fight graph that invokes Run");
        (root, lands.remove(0))
    }

    fn run_picks(a: &Ainb, ids: impl IntoIterator<Item = usize>) -> Vec<String> {
        let mut out: Vec<String> = ids
            .into_iter()
            .filter(|&i| {
                a.in_s32(i, "ActionVerb") == Some(RUN_VERB)
                    || (matches!(a.el_name(i), "ExecuteBSAInvokeActionVerbWithArgs" | "ExecuteBSASetActionVerb")
                        && a.find_in(i, 0, "ActionVerb")
                            .and_then(|g| a.input(0, g))
                            .is_some_and(|x| x.src == -1 && x.flags & crate::ainb::build::LINKED != 0))
            })
            .map(|i| a.in_str(i, "ActionVerbVariation").unwrap_or("?").to_string())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn under(a: &Ainb, roots: &[usize], stop: Option<usize>) -> Vec<usize> {
        let mut seen: Vec<usize> = Vec::new();
        let mut todo: Vec<usize> = roots.to_vec();
        while let Some(i) = todo.pop() {
            if seen.contains(&i) || Some(i) == stop {
                continue;
            }
            seen.push(i);
            todo.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
        }
        seen
    }

    fn roots(a: &Ainb) -> Vec<usize> {
        (0..a.els.len()).filter(|&i| !a.params[i].group(2).is_empty() && a.parents_of(i).is_empty()).collect()
    }

    fn all_picks() -> Vec<String> {
        [""].iter().chain(MOVES.iter()).map(|s| s.to_string()).collect()
    }

    #[test]
    fn feat_every_enhanced_leever_builds_audited_graphs_with_all_five_moves() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        for kind in ALL {
            let ap: fa::Applied = applied(&mut rf, kind, &Layers::enhanced(true));
            assert!(ap.notes.is_empty(), "{kind}: {:?}", ap.notes);
            assert_eq!(ap.extra_packs.len(), 2, "{kind}");
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&a).is_empty(), "{kind} {}: {:?}", e.name, audit(&a));
            }
            let (root, land): (Ainb, Ainb) = live_graphs(&ap.entries, kind);
            for i in 0..land.els.len() {
                if land.el_type(i) == 7 {
                    assert!(land.parents_of(i).len() <= 1, "{kind} LandBattle switch {i} has multiple parents: {:?}", land.parents_of(i));
                }
            }
            assert_eq!(run_picks(&land, under(&land, &roots(&land), None)), all_picks(), "{kind}");
            for m in MOVES {
                let at: usize = root.cmd_root(&format!("Run:{m}")).unwrap_or_else(|| panic!("{kind} has no Run:{m}"));
                assert!(under(&root, &[at], None).into_iter().any(|i| root.el_name(i) == COUNTER), "{kind} Run:{m} has no timer");
            }
            let want: f32 = if [GIANT_BASE, GIANT_CLASS].contains(&kind) { 4.0 } else { 3.5 };
            let gates: Vec<f32> = land
                .find_els("QueryMathLessOrEqualF32")
                .into_iter()
                .filter_map(|i| land.input(2, land.find_in(i, 2, "F32Base")?))
                .map(|x| f32::from_le_bytes(x.val[..4].try_into().unwrap()))
                .collect();
            let expected_gates: usize = if kind == GIANT_BASE { 4 } else { 2 };
            assert_eq!(gates.iter().filter(|g| **g == want).count(), expected_gates, "{kind}: {gates:?}");
        }
    }

    #[test]
    fn bug_every_command_of_an_enhanced_leever_is_under_the_element_limit() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        for kind in ALL {
            let ap: fa::Applied = applied(&mut rf, kind, &Layers::enhanced(true));
            let (root, _): (Ainb, Ainb) = live_graphs(&ap.entries, kind);
            assert!(root.els.len() > 39, "{kind} did not grow");
            let back: Ainb = Ainb::parse(&root.write().unwrap()).unwrap();
            assert!(audit(&back).is_empty(), "{kind}: {:?}", audit(&back));
            let limit: usize = back.repl_limit().unwrap_or(usize::MAX);
            let heads: Vec<usize> = back.cmds.chunks_exact(0x18).map(|c| u16::from_le_bytes([c[0x14], c[0x15]]) as usize).collect();
            assert!(heads.len() > MOVES.len(), "{kind}");
            assert!(heads.iter().all(|&i| i < limit), "{kind}: {heads:?} against {limit}");
            let mut stale: Ainb = back.clone();
            stale.repl[4..6].copy_from_slice(&34i16.to_le_bytes());
            assert!(!audit(&stale).is_empty(), "{kind} passes with the game's own limit");
        }
    }

    #[test]
    fn feat_enhanced_leever_clones_loop_the_whole_dispatch_tree() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        for kind in [SMALL_CLASS, GIANT_CLASS] {
            let ap: fa::Applied = applied(&mut rf, kind, &Layers::enhanced(true));
            let (root, land): (Ainb, Ainb) = live_graphs(&ap.entries, kind);
            let loops: Vec<usize> = (0..land.els.len()).filter(|&i| land.el_type(i) == SEQUENCE && land.prop_bool(i, "IsLoop") == Some(true)).collect();
            let [top]: [usize; 1] = loops.try_into().unwrap();
            let heads: Vec<usize> = land.params[top].group(2).iter().map(|p| p.a as usize).collect();
            assert_eq!(heads.len(), 1, "{kind}");
            assert_eq!(land.el_type(heads[0]), crate::difficulty::hook::SWITCH, "{kind} loops a bare Run");
            assert_eq!(run_picks(&land, under(&land, &heads, None)), all_picks(), "{kind}");
            let outside: Vec<usize> = under(&land, &roots(&land), Some(top));
            assert!(run_picks(&land, outside.iter().copied()).is_empty(), "{kind} invokes Run outside the loop");
            assert!(land.parents_of(top).iter().all(|(p, _)| outside.contains(p)), "{kind}");

            let run: usize = root.cmd_root("Run").unwrap();
            let parts: Vec<usize> = root.params[run].group(2).iter().map(|p| p.a as usize).collect();
            assert_eq!((root.prop_f32(parts[0], "BaseFrameTime"), root.prop_f32(parts[0], "RandomTimeMax")), (Some(120.0), Some(60.0)), "{kind}");
            let chase: String = root.el_name(parts[1]).to_string();
            assert!(chase.contains("Run"), "{kind}: {chase}");
            for m in ["BurrowAmbush", "SandCyclone", "TwinRush"] {
                let ids: Vec<usize> = under(&root, &[root.cmd_root(&format!("Run:{m}")).unwrap()], None);
                let names: Vec<&str> = ids.iter().map(|&i| root.el_name(i)).filter(|s| s.contains(".action.Run")).collect();
                assert!(!names.is_empty() && names.iter().all(|s| *s == chase), "{kind} Run:{m} plays {names:?}, not {chase}");
            }
            let cyclone: Vec<usize> = under(&root, &[root.cmd_root("Run:SandCyclone").unwrap()], None);
            let spin: usize = cyclone.iter().copied().find(|&i| root.params[i].group(2).iter().any(|p| root.el_name(p.a as usize) == chase)).unwrap();
            let clock: usize = root.params[spin].group(2)[0].a as usize;
            assert_eq!(root.prop_f32(clock, "BaseFrameTime"), Some(75.0), "{kind} never ends Sand Cyclone");
        }
    }

    #[test]
    fn feat_leevers_without_enhancements_build_the_same_bytes_as_their_plain_recipes() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let off: Layers = Layers::enhanced(false);
        for kind in ALL {
            let mut plain: Recipe = recipe_of(&off, kind);
            plain.enhanced.clear();
            assert_eq!(off.resolve(&recipe_of(&off, kind)).unwrap().changes, plain.changes, "{kind}");
            let es: Vec<Entry> = entries(&mut rf, &pack_of(&plain.base));
            let want: fa::Applied = fa::apply(&es, &plain, &mut rf).unwrap();
            let got: fa::Applied = applied(&mut rf, kind, &off);
            assert!(got.extra_packs.is_empty(), "{kind}");
            assert_eq!(got.entries.len(), want.entries.len(), "{kind}");
            for (x, y) in got.entries.iter().zip(&want.entries) {
                assert_eq!((&x.name, &x.data), (&y.name, &y.data), "{kind}");
            }
            if plain.enemy == plain.base {
                assert!(plain.changes.is_empty(), "{kind}");
                assert!(!crate::fight::apply::behaviors::can_apply_friendly_fire(&es, kind), "{kind}");
                assert_eq!(got.entries.len(), es.len(), "{kind}");
                for (x, y) in got.entries.iter().zip(&es) {
                    assert_eq!((&x.name, &x.data), (&y.name, &y.data), "{kind}");
                }
            }
        }
    }
}
