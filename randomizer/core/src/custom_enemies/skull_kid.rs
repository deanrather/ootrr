use super::gerudo;
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::difficulty::respawn;
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BASE: &str = "Enemy_SkullKid";
pub const CLASS: &str = "Enemy_C_SkullKid";
pub const KIND: &str = CLASS;
pub const DEATH: &str = "Component/DeathParam/Enemy_SkullKid.game__component__DeathParam.bgyml";
pub const DEATH_NEW: &str = "Component/DeathParam/Enemy_C_SkullKid.game__component__DeathParam.bgyml";
pub const DEATH_PROC: &str = "System/CombinationDataTableData/SkullKid_game__death__DeathReasonProcedures.pp__CombinationDataTableData.bgyml";
pub const DEATH_PROC_NEW: &str = "System/CombinationDataTableData/Enemy_C_SkullKid_game__death__DeathReasonProcedures.pp__CombinationDataTableData.bgyml";
pub const EXIT_DONOR: &str = "Enemy_BabyDodongo";
const IGNORE_DEATH: &str = "IsIgnoreThisDeathReason";
const ENABLE_DEATHS: [&str; 4] = ["FallIntoAbyss___Data", "Exploded___Data", "Burned___Data", "Crushed___Data"];
const RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_SkullKid.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

fn patch_death_proc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let cells: &mut Nd = y.root.get_mut(respawn::CELLS).ok_or(E::Format("skull kid fix: DeathReasonProcedures lacks CellList"))?;
    for k in ENABLE_DEATHS {
        let c: &mut Nd = cells.get_mut(k).ok_or_else(|| E::Msg(format!("skull kid fix: DeathReasonProcedures lacks {k}")))?;
        if c.get(IGNORE_DEATH) != Some(&Nd::Bool(true)) {
            return Err(E::Msg(format!("skull kid fix: DeathReasonProcedures {k} {IGNORE_DEATH} is not true")));
        }
        c.set(IGNORE_DEATH, Nd::Bool(false));
    }
    y.write()
}

pub fn stage_with(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, layers: &Layers) -> Res<Made> {
    let r: Recipe = parse(RECIPE).map_err(|e| E::Msg(format!("skull kid recipe: {e}")))?;
    let r: Recipe = layers.resolve(&r).map_err(|e| E::Msg(e.to_string()))?;
    let (mut m, _notes): (Made, Vec<fa::Note>) = fa::stage_layers(rf, have, rst, &r, layers).map_err(|f| E::Msg(f.to_string()))?;
    if let Some(out_pack) = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)) {
        let raw: Vec<u8> = rf.zs.decompress(&out_pack.z)?;
        let es: Vec<Entry> = sarc::parse(&raw)?;
        if let Some(de) = es.iter().find(|e| e.name == DEATH_NEW) {
            let floor: u32 = rst.get(DEATH).map_or(0, |n| n.saturating_add(rsizetable::align(de.data.len() as u64) as u32));
            if let Some(slot) = m.sizes.iter_mut().find(|(p, _)| p == DEATH_NEW) {
                slot.1 = slot.1.max(floor);
            }
        }
    }
    let peer: Vec<u8> = rf.read(DEATH_PROC)?;
    let dsrc: Vec<u8> = match have(DEATH_PROC) {
        Some(b) => b,
        None => peer.clone(),
    };
    let dt: Vec<u8> = patch_death_proc(&dsrc)?;
    m.sizes.push((DEATH_PROC_NEW.to_string(), gerudo::table_size(rst, DEATH_PROC, &peer, &dt)?));
    m.outs.push(Out { path: DEATH_PROC_NEW.to_string(), old: 0, new: dt.len(), z: dt });
    Ok(m)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    stage_with(rf, have, rst, &Layers::default())
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if classes.is_empty() {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pack, rst, "skull kid copy: no size table", |rf, have, t| stage_with(rf, have, t, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::difficulty::size_shapes::unwork;
    use std::path::PathBuf as PB;

    const DISAPPEAR_ACTION: u32 = 3114405272;
    const DISAPPEAR_BRAIN: i32 = 39;
    const BATTLE_BRAIN: i32 = 12;
    const VERB_SETTER: &str = "OneShotBSABrainVerbSetter";
    const TARGET_SEARCH: &str = "EnemyCommon.TargetSearchAndSet.module";
    const SET_BOOL: &str = "ExecuteBlackboardSetBool";
    const ACT_DODGE_KEY: &str = "SkullKid_IsActDodge";
    const BOOL_SEL: u16 = 7;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    fn ain_to_path(ain: &str) -> String {
        let f: &str = ain.rsplit('/').next().unwrap();
        let st: &str = f.strip_suffix(".ain").unwrap_or(f);
        format!("AI/{st}.ainb")
    }

    fn reaches_el(a: &Ainb, from: usize, target: usize, seen: &mut Vec<usize>) -> bool {
        if from == target {
            return true;
        }
        if seen.contains(&from) {
            return false;
        }
        seen.push(from);
        let kids: Vec<usize> = a.params.get(from).map(|p| p.group(2).iter().map(|pl| pl.a as usize).collect()).unwrap_or_default();
        kids.into_iter().any(|k| reaches_el(a, k, target, seen))
    }

    #[test]
    fn feat_skull_kid_copy_vanishes_only_on_his_leash_and_passes_audit() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m1: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        let m2: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        let p1: &Out = m1.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let p2: &Out = m2.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        assert_eq!(p1.z, p2.z);
        assert!(m1.grown.is_empty(), "unexpected grown vanilla files: {:?}", m1.grown);

        let raw: Vec<u8> = rf.zs.decompress(&p1.z).unwrap();
        let made: Vec<Entry> = sarc::parse(&raw).unwrap();
        let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap();
        for b in vanilla.iter().filter(|b| b.name != pk::actor_file(BASE)) {
            let got: &Entry = made.iter().find(|e| e.name == b.name).unwrap();
            assert_eq!(got.data, b.data, "{CLASS} mutated vanilla path {}", b.name);
        }

        let act: By = By::parse(&made.iter().find(|e| e.name == pk::actor_file(CLASS)).unwrap().data).unwrap();
        let comps: &Nd = act.root.get("Components").unwrap();
        let perc_path: &str = comps.get("PerceptionReceiverRef").and_then(Nd::as_str).unwrap().strip_prefix('?').unwrap();
        let bsa_path: &str = comps.get("BSARef").and_then(Nd::as_str).unwrap().strip_prefix('?').unwrap();
        let death_path: &str = comps.get("DeathRef").and_then(Nd::as_str).unwrap().strip_prefix('?').unwrap();
        let gpt_path: &str = comps.get("GameParameterTableRef").and_then(Nd::as_str).unwrap().strip_prefix('?').unwrap();
        let bb_info_path: &str = comps.get("BlackboardRef").and_then(Nd::as_str).unwrap().strip_prefix('?').unwrap();

        let bb_info: By = By::parse(&made.iter().find(|e| e.name == bb_info_path).unwrap().data).unwrap();
        let Nd::Arr(tables) = bb_info.root.get("BlackboardParamTables").unwrap() else {
            panic!("missing BlackboardParamTables");
        };
        let bb_tbl_path: String = tables.iter().filter_map(Nd::as_str).filter_map(unwork).find(|p| p.contains(CLASS)).unwrap();
        let bb: By = By::parse(&made.iter().find(|e| e.name == bb_tbl_path).unwrap().data).unwrap();
        let Nd::Arr(items) = bb.root.get("BlackboardParamBoolArray").unwrap() else {
            panic!("missing bool array");
        };
        let row: &Nd = items.iter().find(|i| i.get("BBKey") == Some(&Nd::Str("SkullKid_IsForceNotDisappear".to_string()))).unwrap();
        assert_eq!(row.get("InitVal"), Some(&Nd::Bool(true)));

        let bsa: By = By::parse(&made.iter().find(|e| e.name == bsa_path).unwrap().data).unwrap();
        let action_root_path: String = ain_to_path(bsa.root.get("ActionSlotMainAin").and_then(Nd::as_str).unwrap());
        let brain_root_path: String = ain_to_path(bsa.root.get("BrainAinPath").and_then(Nd::as_str).unwrap());
        let util_root_path: String = ain_to_path(bsa.root.get("UtilityAinPath").and_then(Nd::as_str).unwrap());
        let sched_path: String = unwork(bsa.root.get("SchedulerParamPath").and_then(Nd::as_str).unwrap()).unwrap();

        let sched: By = By::parse(&made.iter().find(|e| e.name == sched_path).unwrap().data).unwrap();
        let Nd::Arr(verbs) = sched.root.get("BrainVerbs").unwrap() else {
            panic!("missing BrainVerbs");
        };
        let bu_path: String = verbs
            .iter()
            .filter_map(|v| v.get("ActionSeqContainer").and_then(Nd::as_str))
            .filter_map(unwork)
            .find(|p| p.contains("BreakingUp"))
            .unwrap();
        let bu: By = By::parse(&made.iter().find(|e| e.name == bu_path).unwrap().data).unwrap();
        let Nd::Arr(seqs) = bu.root.get("ActionSeqs").unwrap() else {
            panic!("missing ActionSeqs");
        };
        assert_eq!(seqs[0].get("ActionVerb"), Some(&Nd::U32(DISAPPEAR_ACTION)));

        let dp: By = By::parse(&made.iter().find(|e| e.name == death_path).unwrap().data).unwrap();
        assert_eq!(dp.root.get("DeathProcedures").and_then(Nd::as_str), Some(pk::work(DEATH_PROC_NEW).as_str()));
        let dpo: &Out = m1.outs.iter().find(|o| o.path == DEATH_PROC_NEW).unwrap();
        let dt: By = By::parse(&dpo.z).unwrap();
        let dcells: &Nd = dt.root.get(respawn::CELLS).unwrap();
        for k in ENABLE_DEATHS {
            assert_eq!(dcells.get(k).and_then(|c| c.get(IGNORE_DEATH)), Some(&Nd::Bool(false)), "{k}");
        }

        let gpt: By = By::parse(&made.iter().find(|e| e.name == gpt_path).unwrap().data).unwrap();
        let common_path: &str = gpt.root.get("Components").and_then(|c| c.get("EnemyCommonParam")).and_then(Nd::as_str).unwrap().strip_prefix('?').unwrap();
        let common: By = By::parse(&made.iter().find(|e| e.name == common_path).unwrap().data).unwrap();
        assert_eq!(common.root.get("IsEnableOutRoomHomePos"), Some(&Nd::Bool(true)));
        assert_eq!(common.root.get("IsReturnToHomePosition"), Some(&Nd::Bool(true)));

        let perc: By = By::parse(&made.iter().find(|e| e.name == perc_path).unwrap().data).unwrap();
        assert_eq!(perc.root.get("DisableIfInsideEnemyForbidArea"), Some(&Nd::Bool(false)));
        assert_eq!(perc.root.get("NoReceiveEmitInEnemyForbidArea"), Some(&Nd::Bool(false)));
        assert_eq!(perc.root.get("UseIntuition"), Some(&Nd::Bool(false)));
        assert_eq!(perc.root.get("IsForceSystemRange"), Some(&Nd::Bool(false)));
        let sight: &Nd = perc.root.get("SightParam").unwrap();
        assert_eq!(sight.get("IsCastRayForSightOcclusion"), Some(&Nd::Bool(true)));
        assert_eq!(sight.get("DiscoverHorizontalRange"), Some(&Nd::F32(12.0)));
        assert_eq!(sight.get("DiscoverVerticalRangeMin"), Some(&Nd::F32(-30.0)));
        assert_eq!(sight.get("DiscoverVerticalCloseRangeMin"), Some(&Nd::F32(-30.0)));
        let ret_sight: &Nd = perc.root.get("CustomSightParam").and_then(|c| c.get("ReturnFromDamage")).unwrap();
        assert_eq!(ret_sight.get("IsCastRayForSightOcclusion"), Some(&Nd::Bool(true)));
        assert_eq!(ret_sight.get("DiscoverHorizontalRange"), Some(&Nd::F32(12.0)));
        assert_eq!(ret_sight.get("DiscoverVerticalRangeMin"), Some(&Nd::F32(-30.0)));
        assert_eq!(ret_sight.get("DiscoverVerticalCloseRangeMin"), Some(&Nd::F32(-30.0)));

        let br: Ainb = Ainb::parse(&made.iter().find(|e| e.name == brain_root_path).unwrap().data).unwrap();
        assert!(audit(&br).is_empty(), "{:?}", audit(&br));
        let br_files: Vec<&str> = super::super::floormaster_mini::files(&br);
        let battle_file: &str = br_files.iter().copied().find(|f| f.ends_with(".brain.landbattle.module.ainb")).unwrap();
        let dmg_file: &str = br_files.iter().copied().find(|f| f.ends_with(".brain.returnfromdamage.module.ainb")).unwrap();
        let wait_file: &str = br_files.iter().copied().find(|f| f.ends_with(".brain.wait.module.ainb")).unwrap();
        let battle_stem: &str = battle_file.strip_suffix(".ainb").unwrap();
        let bm: usize = br.find_els(battle_stem)[0];
        assert_eq!(br.prop_s32(bm, "LostSightOfEnemyBrainVerb"), Some(BATTLE_BRAIN));
        assert_eq!(br.prop_s32(bm, "TerritoryOutSideSetBrainVerb"), Some(BATTLE_BRAIN));

        let bw: Ainb = Ainb::parse(&made.iter().find(|e| e.name == format!("AI/{wait_file}")).unwrap().data).unwrap();
        let bw_ts: usize = bw.find_els(TARGET_SEARCH)[0];
        assert_eq!(bw.in_s32(bw_ts, "SenseType"), Some(1));

        let ar: Ainb = Ainb::parse(&made.iter().find(|e| e.name == action_root_path).unwrap().data).unwrap();
        assert!(audit(&ar).is_empty(), "{:?}", audit(&ar));
        let ar_files: Vec<&str> = super::super::floormaster_mini::files(&ar);
        let hit_file: &str = ar_files.iter().copied().find(|f| f.ends_with(".action.interruptsmallhit.module.ainb")).unwrap();
        let ah: Ainb = Ainb::parse(&made.iter().find(|e| e.name == format!("AI/{hit_file}")).unwrap().data).unwrap();
        let dodge_el: usize = ah.find_els(SET_BOOL).into_iter().find(|&i| ah.prop_str(i, "BlackboardKey") == Some(ACT_DODGE_KEY)).unwrap();
        let dodge_g: usize = ah.find_in(dodge_el, 1, "Bool").unwrap();
        assert_eq!(ah.input(1, dodge_g).map(|x| x.val[0]), Some(0));
        let sel_el: usize = (0..ah.els.len())
            .find(|&i| ah.el_type(i) == BOOL_SEL && ah.params[i].group(2).iter().any(|pl| ah.s(pl.b) == "True" && reaches_el(&ah, pl.a as usize, dodge_el, &mut Vec::new())))
            .unwrap();
        let sel_g: usize = ah.find_in(sel_el, 1, "Input").unwrap();
        assert_eq!(ah.input(1, sel_g).map(|x| (x.src, x.val[0])), Some((-1, 0)));

        for (f, vanishes) in [(battle_file, 2), (dmg_file, 0)] {
            let a: Ainb = Ainb::parse(&made.iter().find(|e| e.name == format!("AI/{f}")).unwrap().data).unwrap();
            let n: usize = a.find_els(VERB_SETTER).into_iter().filter(|&i| a.prop_s32(i, "BrainVerb") == Some(DISAPPEAR_BRAIN)).count();
            assert_eq!(n, vanishes, "{f}");
        }
        let ut: Ainb = Ainb::parse(&made.iter().find(|e| e.name == util_root_path).unwrap().data).unwrap();
        let anch_el: usize = ut.find_els("ExecuteSetHomePosFromRoomAnchor")[0];
        assert!(!(0..ut.els.len()).filter(|&i| ut.el_type(i) == 3).any(|i| ut.params.get(i).is_some_and(|p| p.group(2).iter().any(|pl| pl.a as usize == anch_el))));

        for e in made.iter().filter(|e: &&Entry| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{CLASS} {}: {:?}", e.name, audit(&a));
        }

        assert!(m1.sizes.iter().any(|(k, _)| k == DEATH_PROC_NEW));
        assert!(pk::sized(&mut rf, &mut rst, &m1).unwrap() >= m1.sizes.len());
        for (p, sz) in &m1.sizes {
            assert_eq!(rst.get(p), Some(*sz), "missing rsize for {p}");
        }
    }

    fn base_recipe(on: bool) -> Recipe {
        let (_, raw): &(&str, &str) = crate::custom_enemies::IN_PLACE_RECIPES.iter().find(|(e, _)| *e == BASE).unwrap();
        Layers::enhanced(on).resolve(&parse(raw).unwrap()).unwrap()
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn walk(a: &Ainb, i: usize, above: &mut Vec<usize>, seen: &mut Vec<usize>) {
        assert!(!above.contains(&i), "node {i} {} calls itself", a.el_name(i));
        if !seen.contains(&i) {
            seen.push(i);
            above.push(i);
            for kid in kids(a, i) {
                walk(a, kid, above, seen);
            }
            above.pop();
        }
    }

    fn reached(a: &Ainb, command: &str) -> Vec<usize> {
        let mut seen: Vec<usize> = Vec::new();
        walk(a, a.cmd_root(command).unwrap(), &mut Vec::new(), &mut seen);
        seen
    }

    fn own_entry<'a>(es: &'a [Entry], vanilla: &[Entry], part: &str) -> &'a Entry {
        let hits: Vec<&Entry> = es.iter().filter(|e| e.name.contains(part) && !vanilla.iter().any(|v| v.name == e.name)).collect();
        assert_eq!(hits.len(), 1, "{part}: {:?}", hits.iter().map(|e| &e.name).collect::<Vec<&String>>());
        hits[0]
    }

    fn assert_moves(es: &[Entry], vanilla: &[Entry], who: &str) {
        let was: Ainb = vanilla
            .iter()
            .filter(|e| e.name.ends_with(".action.root.ainb"))
            .map(|e| Ainb::parse(&e.data).unwrap())
            .find(|a| a.cmd_root("BasicAttack:thrice").is_some())
            .unwrap();
        let old = |command: &str| -> usize { was.cmd_root(command).unwrap() };
        let root: Ainb = Ainb::parse(&own_entry(es, vanilla, ".action.root.").data).unwrap();
        let wave: usize = root.cmd_root("BasicAttack:SpinDart").unwrap();
        let nut: usize = root.cmd_root("BasicAttack:ForestNut").unwrap();
        assert_eq!(root.cmd_root("BackFlip"), Some(old("BackFlip")), "{who}");

        let thrice: Vec<usize> = reached(&root, "BasicAttack:thrice");
        assert!(thrice.contains(&wave) && thrice.contains(&old("BackFlip")) && thrice.contains(&old("BasicAttack:thrice")), "{who}");
        assert!(!thrice.contains(&nut), "{who}");

        let twice: Vec<usize> = reached(&root, "BasicAttack:twice");
        assert!(twice.contains(&nut) && twice.contains(&old("BasicAttack:twice")) && !twice.contains(&wave), "{who}");
        let once: Vec<usize> = reached(&root, "BasicAttack:once");
        for step in ["BasicAttack:once", "SideStep", "BasicAttack:twice"] {
            assert!(once.contains(&old(step)), "{who} {step}");
        }
        assert!(!once.contains(&nut) && !once.contains(&wave), "{who}");
        for (command, frames) in [("Wait:TauntLure", 96.0), ("Wait:TauntLureHold", 36.0)] {
            let timer: usize = kids(&root, root.cmd_root(command).unwrap())[0];
            assert_eq!(root.prop_f32(timer, "BaseFrameTime"), Some(frames), "{who} {command}");
        }

        let picks: By = By::parse(&own_entry(es, vanilla, "ActionVerbContainerSelector.bgyml").data).unwrap();
        let rows: &[Nd] = picks.root.get("ActionVerbContainers").and_then(Nd::as_arr).unwrap();
        let named = |row: &Nd| -> Vec<String> {
            row.get("ActionList")
                .and_then(Nd::as_arr)
                .unwrap()
                .iter()
                .map(|x| x.get("ActionVerbVariation").and_then(Nd::as_str).unwrap().to_string())
                .collect()
        };
        for dart in ["once", "twice", "thrice"] {
            let row: &Nd = rows.iter().find(|r| named(r) == [dart]).unwrap();
            assert_eq!(row.get("PickConditions"), Some(&Nd::Arr(Vec::new())), "{who} {dart}");
            assert_eq!(row.get("RandomWeight"), Some(&Nd::F32(1.0)), "{who} {dart}");
        }
        let lure: &Nd = rows.last().unwrap();
        assert_eq!(named(lure), ["TauntLure", "TauntLureHold"], "{who}");
        assert_eq!(lure.get("RandomWeight"), Some(&Nd::F32(1.5)), "{who}");

        let shots: By = By::parse(&own_entry(es, vanilla, "ShooterParam.bgyml").data).unwrap();
        let slots: &[Nd] = shots.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
        assert_eq!(slots.len(), 3, "{who}");
        assert!(slots[0].get("Actor").and_then(Nd::as_str).unwrap().contains("SkullKid_Bullet"), "{who}");
    }

    #[test]
    fn feat_enhanced_skull_kids_reach_every_move_without_a_loop() {
        let Some(mut rf) = game() else {
            return;
        };
        let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap();
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let layers: Layers = Layers::enhanced(true);
        let (plain, notes): (Made, Vec<fa::Note>) = fa::stage_layers(&mut rf, &|_| None, &rst, &base_recipe(true), &layers).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        let custom: Made = stage_with(&mut rf, &|_| None, &rst, &layers).unwrap();
        for (who, made) in [(BASE, &plain), (CLASS, &custom)] {
            pk::sized(&mut rf, &mut rst, made).unwrap();
            let packs: Vec<&Out> = made.outs.iter().filter(|o| o.path.starts_with("Pack/Actor/")).collect();
            assert_eq!(packs.len(), 3, "{who}");
            for out in packs {
                let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
                for e in &es {
                    assert!(e.name.len() <= 159, "{who}: {} is too long", e.name);
                    if !e.name.starts_with("Debug/") {
                        assert!(rst.get(&e.name).is_some(), "{who}: {} has no size", e.name);
                    }
                    if e.name.ends_with(".ainb") {
                        let a: Ainb = Ainb::parse(&e.data).unwrap();
                        assert!(audit(&a).is_empty(), "{who} {}: {:?}", e.name, audit(&a));
                    }
                }
                if out.path == pk::pack_of(who) {
                    for v in vanilla.iter().filter(|v| v.name != pk::actor_file(who) && v.name != pk::actor_file(BASE)) {
                        assert_eq!(es.iter().find(|e| e.name == v.name).unwrap().data, v.data, "{who} {}", v.name);
                    }
                    assert_moves(&es, &vanilla, who);
                }
            }
        }
    }

    #[test]
    fn feat_skull_kid_without_enhanced_keeps_the_games_own_pack() {
        let Some(mut rf) = game() else {
            return;
        };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap();
        let r: Recipe = base_recipe(false);
        assert!(r.changes.is_empty());
        let ap: fa::Applied = fa::apply(&es, &r, &mut rf).unwrap();
        assert!(ap.own.is_empty() && ap.extra_packs.is_empty());
        assert_eq!(ap.entries.len(), es.len());
        for e in &es {
            assert_eq!(ap.entries.iter().find(|x| x.name == e.name).unwrap().data, e.data, "{}", e.name);
        }
    }
}
