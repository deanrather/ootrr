use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::Rst;
use crate::staging::Out;

pub const WHITE_BASE: &str = "Enemy_Bubble_White";
pub const WHITE: &str = "Enemy_C_BubbleWhite";
pub const GREEN_BIG_BASE: &str = "Enemy_Bubble_Green_Big";
pub const GREEN_BIG: &str = "Enemy_C_BubbleGreenBig";
pub const BLUE_BASE: &str = "Enemy_Bubble_Blue";
pub const BLUE: &str = "Enemy_C_BubbleBlue";
pub const PAIRS: [(&str, &str); 3] = [(WHITE_BASE, WHITE), (GREEN_BIG_BASE, GREEN_BIG), (BLUE_BASE, BLUE)];

const WHITE_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_BubbleWhite.json");
const GREEN_BIG_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_BubbleGreenBig.json");
const BLUE_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_BubbleBlue.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[WHITE, GREEN_BIG, BLUE])
}

fn recipe_for(class: &str) -> Res<Recipe> {
    let raw: &str = match class {
        WHITE => WHITE_RECIPE,
        GREEN_BIG => GREEN_BIG_RECIPE,
        BLUE => BLUE_RECIPE,
        _ => return Err(E::Msg(format!("bubble copy: unknown class {class}"))),
    };
    parse(raw).map_err(|e| E::Msg(format!("bubble recipe for {class}: {e}")))
}

pub fn stage_with(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str], layers: &Layers) -> Res<Made> {
    let parsed: Vec<Recipe> = classes.iter().map(|c| {
        let r: Recipe = recipe_for(c)?;
        layers.resolve(&r).map_err(|e| E::Msg(e.to_string()))
    }).collect::<Res<Vec<Recipe>>>()?;
    let refs: Vec<&Recipe> = parsed.iter().collect();
    let (m, _notes): (Made, Vec<fa::Note>) = fa::stage_many_layers(rf, have, rst, &refs, layers).map_err(|f| E::Msg(f.to_string()))?;
    Ok(m)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    stage_with(rf, have, rst, classes, &Layers::default())
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if classes.is_empty() {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pack, rst, "bubble copy: no size table", |rf, have, t| stage_with(rf, have, t, classes, layers))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::byml::{Byml as By, Node as Nd};
    use crate::custom_enemies::floormaster_mini::{file, stem};
    use crate::custom_enemies::pack::{bsa_file, common_file, land_asc_file, sched_file, table_file as gpt_file, verb_id};
    use crate::rsizetable;
    use crate::sarc::{self, Entry};

    const VOL_STATS_REF: &str = "VolumeStatsUserRef";
    const SRC_VOL_STATS: &str = "Component/VolumeStatsUserParam/Enemy.game__component__VolumeStatsUserParam.bgyml";
    const SRC_BASE_BUBBLE: &str = "Game/Bubble/Enemy_BubbleBase.game__enemy__Bubble.bgyml";
    const GREEN_BIG_LAND_AINB: &str = "AI/Enemy_C_BubbleGreenBig_LandBattle.actionseq.root.ainb";
    const GREEN_BIG_ACTION_AINB: &str = "AI/Enemy_C_BubbleGreenBig.action.root.ainb";
    const GREEN_BIG_LAND_AIN: &str = "Work/AI/Root/Enemy/Enemy_C_BubbleGreenBig_LandBattle.actionseq.root.ain";
    const GREEN_BIG_ACTION_AIN: &str = "Work/AI/Root/Enemy/Enemy_C_BubbleGreenBig.action.root.ain";
    const AS_QUERY: &str = "QueryASIsPlayingSame";
    const STR_KIND: usize = 3;
    const DISCOVER_RANGE: f32 = 12.0;
    const SUB_DISCOVER_RANGE: f32 = 12.0;
    const INTUITION_RANGE: f32 = 4.0;
    const FULL_ANGLE: f32 = 180.0;
    const VERT_CLOSE_MIN: f32 = -15.0;
    const APPROACH_DIST: f32 = 12.0;
    const FLOAT_HEIGHT: f32 = 1.0;
    const CHANCE_TIME: f32 = 60.0;
    const TOO_FAR_DIST: f32 = 28.0;
    const MOVE_CIRCLE_RADIUS: f32 = 3.5;
    const MOVE_ROT_ANGLE: f32 = 80.0;
    const FLOATING_CHASE_SPEED: f32 = 2.75;
    const WANDER_VERB: i64 = 696_969_026;
    const PATROL_VERB: i64 = 318_599_566;
    const RETURN_HOME_VERB: i64 = 3_340_390_354;
    const BLUE_WANDER_AIN: &str = "AI/Enemy_Bubble_Blue_Wander.actionseq.root.ainb";
    const SRC_WHITE_WANDER_AIN: &str = "Work/AI/Root/Enemy/Enemy_Bubble_White_Wander.actionseq.root.ain";
    const SRC_BLUE_WANDER_AIN: &str = "Work/AI/Root/Enemy/Enemy_Bubble_Blue_Wander.actionseq.root.ain";
    const BLUE_BOMB_COND: &str = "BSA/ConditionContainer/Enemy_Bubble_LandBattle_MoveToBombAndAction.game__bsa__ConditionContainer.bgyml";
    const BLUE_WANDER_FILES: [&str; 2] = [BLUE_WANDER_AIN, BLUE_BOMB_COND];
    const BASIC_ATTACK_MOD: &str = "AI/Bubble.action.basicattack.module.ainb";
    const FLY_MOD: &str = "AI/Bubble.action.fly.module.ainb";
    const REPELLED_MOD: &str = "AI/Bubble.action.interruptrepelled.module.ainb";
    const SMALL_DMG_MOD: &str = "AI/BubbleBase.action.interrutptsmalldamage.module.ainb";
    const GREEN_BIG_BASIC_ATTACK_MOD: &str = "AI/BubbleGreenBig.action.basicattack.module.ainb";
    const GREEN_BIG_FLY_MOD: &str = "AI/BubbleGreenBig.action.fly.module.ainb";
    const GREEN_BIG_HOP_MOVE_MOD: &str = "AI/BubbleGreenBig.action.HopMove.module.ainb";
    const GREEN_BIG_HOVER_WAIT_MOD: &str = "AI/BubbleGreenBig.action.hoverwait.module.ainb";
    const GREEN_BIG_REPELLED_MOD: &str = "AI/BubbleGreenBig.action.interruptrepelled.module.ainb";
    const GREEN_BIG_SMALL_DMG_MOD: &str = "AI/BubbleGreenBig.action.interrutptsmalldamage.module.ainb";
    const AS_PLAY: &str = "ExecuteASPlay";
    const STOP_PLAY_AS: &str = "Common.ExecuteStopAndPlayAS.module";
    const ONE_SHOT_AS: &str = "OneShotASPlay";
    const AS_CMD: &str = "ASCommand";

    fn bubble_file(name: &str) -> String {
        format!("Game/Bubble/{name}.game__enemy__Bubble.bgyml")
    }

    fn wander_asc_file(name: &str) -> String {
        format!("Game/BSA/ActionSeqContainer/{name}_Wander.game__bsa__ActionSeqContainer.bgyml")
    }

    fn cct_file(name: &str) -> String {
        format!("Phive/CharacterControllerParam/{name}.phive__CharacterControllerParam.bgyml")
    }

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    #[test]
    fn bubble_pack_patches_update_perception_on_custom_copies() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst, &[WHITE, GREEN_BIG, BLUE]).unwrap();

        let w_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(WHITE)).unwrap();
        let w_es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&w_out.z).unwrap()).unwrap();
        let w_by: By = By::parse(&w_es.iter().find(|e| e.name == pk::perception_file(WHITE)).unwrap().data).unwrap();
        assert_eq!(w_by.root.get("DefaultFilter"), Some(&Nd::Str("PerceptionFilterEnemy".to_string())));
        assert_eq!(w_by.root.get("DisableIfInsideEnemyForbidArea"), Some(&Nd::Bool(false)));
        assert_eq!(w_by.root.get("NoReceiveEmitInEnemyForbidArea"), Some(&Nd::Bool(false)));
        assert_eq!(w_by.root.get("SightParam").and_then(|n| n.get("DiscoverHorizontalRange")), Some(&Nd::F32(DISCOVER_RANGE)));
        assert_eq!(w_by.root.get("SightParam").and_then(|n| n.get("DiscoverVerticalCloseRangeMin")), Some(&Nd::F32(VERT_CLOSE_MIN)));
        assert_eq!(w_by.root.get("CustomSightParam").and_then(|n| n.get("Sub")).and_then(|n| n.get("DiscoverAngle")), Some(&Nd::F32(FULL_ANGLE)));
        assert_eq!(w_by.root.get("CustomSightParam").and_then(|n| n.get("Sub")).and_then(|n| n.get("DiscoverHorizontalRange")), Some(&Nd::F32(SUB_DISCOVER_RANGE)));
        assert_eq!(w_by.root.get("CustomSightParam").and_then(|n| n.get("Sub")).and_then(|n| n.get("DiscoverVerticalCloseRangeMin")), Some(&Nd::F32(VERT_CLOSE_MIN)));
        assert_eq!(w_by.root.get("IntuitionParam").and_then(|n| n.get("Range")), Some(&Nd::F32(INTUITION_RANGE)));
        let w_bub: By = By::parse(&w_es.iter().find(|e| e.name == bubble_file(WHITE)).unwrap().data).unwrap();
        assert_eq!(w_bub.root.get("BubbleType"), Some(&Nd::U32(514_191_206)));
        assert_eq!(w_bub.root.get("FloatHeight"), Some(&Nd::F32(FLOAT_HEIGHT)));
        assert_eq!(w_bub.root.get("WanderApproachDistance"), Some(&Nd::F32(APPROACH_DIST)));
        let w_com: By = By::parse(&w_es.iter().find(|e| e.name == common_file(WHITE)).unwrap().data).unwrap();
        assert_eq!(w_com.root.get("SelectIdleBrainVerbDefault"), Some(&Nd::U32(WANDER_VERB as u32)));
        assert_eq!(w_com.root.get("IsEnableOutRoomHomePos"), Some(&Nd::Bool(true)));
        let w_gpt: By = By::parse(&w_es.iter().find(|e| e.name == gpt_file(WHITE)).unwrap().data).unwrap();
        assert_eq!(w_gpt.root.get("Components").and_then(|n| n.get("BubbleBaseParam")), Some(&Nd::Str(format!("?{}", bubble_file(WHITE)))));
        assert_eq!(w_gpt.root.get("Components").and_then(|n| n.get("EnemyCommonParam")), Some(&Nd::Str(format!("?{}", common_file(WHITE)))));

        let g_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(GREEN_BIG)).unwrap();
        let g_es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&g_out.z).unwrap()).unwrap();
        let g_by: By = By::parse(&g_es.iter().find(|e| e.name == pk::perception_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(g_by.root.get("DefaultFilter"), Some(&Nd::Str("PerceptionFilterEnemy".to_string())));
        assert_eq!(g_by.root.get("DisableIfInsideEnemyForbidArea"), Some(&Nd::Bool(false)));
        assert_eq!(g_by.root.get("SightParam").and_then(|n| n.get("DiscoverAngle")), Some(&Nd::F32(FULL_ANGLE)));
        assert_eq!(g_by.root.get("CustomSightParam").and_then(|n| n.get("Sub")).and_then(|n| n.get("DiscoverAngle")), Some(&Nd::F32(FULL_ANGLE)));
        assert_eq!(g_by.root.get("CustomSightParam").and_then(|n| n.get("Sub")).and_then(|n| n.get("DiscoverHorizontalRange")), Some(&Nd::F32(SUB_DISCOVER_RANGE)));
        assert_eq!(g_by.root.get("IntuitionParam").and_then(|n| n.get("Range")), Some(&Nd::F32(INTUITION_RANGE)));
        assert_eq!(g_by.root.get("UseIntuition"), Some(&Nd::Bool(true)));
        let g_com: By = By::parse(&g_es.iter().find(|e| e.name == common_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(g_com.root.get("SelectIdleBrainVerbDefault"), Some(&Nd::U32(WANDER_VERB as u32)));
        let g_bub: By = By::parse(&g_es.iter().find(|e| e.name == bubble_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(g_bub.root.get("$parent"), Some(&Nd::Str(pk::work(SRC_BASE_BUBBLE))));
        assert_eq!(g_bub.root.get("BubbleType"), Some(&Nd::U32(4_207_945_946)));
        assert_eq!(g_bub.root.get("FloatHeight"), Some(&Nd::F32(FLOAT_HEIGHT)));
        assert_eq!(g_bub.root.get("WanderApproachDistance"), Some(&Nd::F32(APPROACH_DIST)));
        assert_eq!(g_bub.root.get("MoveCircleRadius"), Some(&Nd::F32(MOVE_CIRCLE_RADIUS)));
        assert_eq!(g_bub.root.get("MoveTargetDirRotMaxAngle"), Some(&Nd::F32(MOVE_ROT_ANGLE)));
        assert_eq!(g_bub.root.get("MoveTargetDirRotMinAngle"), Some(&Nd::F32(MOVE_ROT_ANGLE)));
        let g_actor: By = By::parse(&g_es.iter().find(|e| e.name == pk::actor_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(g_actor.root.get("Components").and_then(|n| n.get(VOL_STATS_REF)), Some(&Nd::Str(format!("?{SRC_VOL_STATS}"))));
        let b_base: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BLUE_BASE)).unwrap()).unwrap();
        assert_eq!(
            g_es.iter().find(|e| e.name == SRC_VOL_STATS).unwrap().data,
            b_base.iter().find(|e| e.name == SRC_VOL_STATS).unwrap().data
        );
        let g_asc: By = By::parse(&g_es.iter().find(|e| e.name == land_asc_file(GREEN_BIG)).unwrap().data).unwrap();
        let Nd::Arr(g_lseqs) = g_asc.root.get("ActionSeqs").unwrap() else {
            panic!("ActionSeqs is not an array");
        };
        assert!(g_lseqs.iter().any(|s| s.get("AinPath") == Some(&Nd::Str(GREEN_BIG_LAND_AIN.to_string()))));
        for s in g_lseqs {
            assert_eq!(s.get("SuccessForbidFrames"), Some(&Nd::F32(0.0)));
            assert_eq!(s.get("FailureForbidFrames"), Some(&Nd::F32(0.0)));
        }
        let g_wasc: By = By::parse(&g_es.iter().find(|e| e.name == wander_asc_file(GREEN_BIG)).unwrap().data).unwrap();
        let Nd::Arr(g_wseqs) = g_wasc.root.get("ActionSeqs").unwrap() else {
            panic!("Wander ActionSeqs is not an array");
        };
        for s in g_wseqs {
            assert_eq!(s.get("SuccessForbidFrames"), Some(&Nd::F32(0.0)));
            assert_eq!(s.get("FailureForbidFrames"), Some(&Nd::F32(0.0)));
        }
        let g_bsa: By = By::parse(&g_es.iter().find(|e| e.name == bsa_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(g_bsa.root.get("ActionSlotMainAin"), Some(&Nd::Str(GREEN_BIG_ACTION_AIN.to_string())));
        let g_land: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == GREEN_BIG_LAND_AINB).unwrap().data).unwrap();
        assert!(audit(&g_land).is_empty());
        assert!(!g_land.find_els(AS_QUERY).into_iter().any(|i| g_land.in_str(i, AS_CMD) == Some("AppearOneTime")));
        assert!(!g_land.find_els(AS_QUERY).into_iter().any(|i| g_land.in_str(i, AS_CMD) == Some("Attack")));
        assert!(g_land.find_els(AS_QUERY).into_iter().any(|i| g_land.in_str(i, AS_CMD) == Some("Walk")));
        assert!(g_land.find_els(AS_QUERY).into_iter().any(|i| g_land.in_str(i, AS_CMD) == Some("Run")));
        let g_act: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == GREEN_BIG_ACTION_AINB).unwrap().data).unwrap();
        assert!(audit(&g_act).is_empty());
        assert!(!g_act.find_els(AS_PLAY).into_iter().any(|i| g_act.prop_str(i, AS_CMD) == Some("Find")));
        for i in 0..g_act.els.len() {
            assert_ne!(g_act.prop_str(i, AS_CMD), Some("AppearOneTime"), "el {i} still plays AppearOneTime");
            assert_ne!(g_act.prop_str(i, AS_CMD), Some("Appear"), "el {i} still plays Appear");
            for g in g_act.input_ids(i, STR_KIND) {
                if let Some(inp) = g_act.input(STR_KIND, g) {
                    let k: &str = g_act.s(inp.name);
                    assert_ne!(g_act.in_str(i, k), Some("AppearOneTime"), "el {i} input {k} still has AppearOneTime");
                    assert_ne!(g_act.in_str(i, k), Some("Appear"), "el {i} input {k} still has Appear");
                }
            }
        }
        assert!(g_act.find_els(stem(BASIC_ATTACK_MOD)).is_empty());
        assert!(g_act.find_els(stem(FLY_MOD)).is_empty());
        assert!(g_act.find_els(stem(REPELLED_MOD)).is_empty());
        assert!(g_act.find_els(stem(SMALL_DMG_MOD)).is_empty());
        assert!(!g_act.find_els(stem(GREEN_BIG_BASIC_ATTACK_MOD)).is_empty());
        assert!(!g_act.find_els(stem(GREEN_BIG_FLY_MOD)).is_empty());
        assert!(!g_act.find_els(stem(GREEN_BIG_REPELLED_MOD)).is_empty());
        assert!(!g_act.find_els(stem(GREEN_BIG_SMALL_DMG_MOD)).is_empty());
        let g_act_files: Vec<&str> = super::super::floormaster_mini::files(&g_act);
        assert!(g_act_files.contains(&file(GREEN_BIG_BASIC_ATTACK_MOD)));
        assert!(g_act_files.contains(&file(GREEN_BIG_FLY_MOD)));
        assert!(g_act_files.contains(&file(GREEN_BIG_REPELLED_MOD)));
        assert!(g_act_files.contains(&file(GREEN_BIG_SMALL_DMG_MOD)));
        assert!(!g_act_files.contains(&file(BASIC_ATTACK_MOD)));
        assert!(!g_act_files.contains(&file(FLY_MOD)));
        assert!(!g_act_files.contains(&file(REPELLED_MOD)));
        assert!(!g_act_files.contains(&file(SMALL_DMG_MOD)));
        let g_atk: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == GREEN_BIG_BASIC_ATTACK_MOD).unwrap().data).unwrap();
        assert!(audit(&g_atk).is_empty());
        assert!(!g_atk.find_els(AS_PLAY).into_iter().any(|i| g_atk.prop_str(i, AS_CMD) == Some("Attack_St")));
        assert!(!g_atk.find_els(AS_PLAY).into_iter().any(|i| g_atk.prop_str(i, AS_CMD) == Some("Attack")));
        assert!(!g_atk.find_els(ONE_SHOT_AS).into_iter().any(|i| g_atk.prop_str(i, AS_CMD) == Some("Attack")));
        assert!(g_atk.find_els(AS_PLAY).into_iter().any(|i| g_atk.prop_str(i, AS_CMD) == Some("Run")));
        assert!(g_atk.find_els(ONE_SHOT_AS).into_iter().any(|i| g_atk.prop_str(i, AS_CMD) == Some("Run")));
        assert!(g_atk.find_els(stem(REPELLED_MOD)).is_empty());
        assert!(!g_atk.find_els(stem(GREEN_BIG_REPELLED_MOD)).is_empty());
        let g_atk_files: Vec<&str> = super::super::floormaster_mini::files(&g_atk);
        assert!(g_atk_files.contains(&file(GREEN_BIG_REPELLED_MOD)));
        assert!(!g_atk_files.contains(&file(REPELLED_MOD)));
        let g_smd: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == GREEN_BIG_SMALL_DMG_MOD).unwrap().data).unwrap();
        assert!(audit(&g_smd).is_empty());
        assert!(g_smd.find_els(stem(REPELLED_MOD)).is_empty());
        assert!(!g_smd.find_els(stem(GREEN_BIG_REPELLED_MOD)).is_empty());
        let g_smd_files: Vec<&str> = super::super::floormaster_mini::files(&g_smd);
        assert!(g_smd_files.contains(&file(GREEN_BIG_REPELLED_MOD)));
        assert!(!g_smd_files.contains(&file(REPELLED_MOD)));
        let g_rep: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == GREEN_BIG_REPELLED_MOD).unwrap().data).unwrap();
        assert!(audit(&g_rep).is_empty());
        assert!(!g_rep.find_els(ONE_SHOT_AS).into_iter().any(|i| g_rep.prop_str(i, AS_CMD) == Some("Escape")));
        assert!(!g_rep.find_els(AS_PLAY).into_iter().any(|i| g_rep.prop_str(i, AS_CMD) == Some("Escape_Ed")));
        assert!(!g_rep.find_els(AS_PLAY).into_iter().any(|i| g_rep.prop_str(i, AS_CMD) == Some("Miss_St")));
        assert!(!g_rep.find_els(ONE_SHOT_AS).into_iter().any(|i| g_rep.prop_str(i, AS_CMD) == Some("Miss_Lp")));
        for i in g_act.find_els(stem(GREEN_BIG_BASIC_ATTACK_MOD)) {
            assert_eq!(g_act.prop_f32(i, "ChanceTime"), Some(CHANCE_TIME));
        }
        let g_com: By = By::parse(&g_es.iter().find(|e| e.name == common_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(g_com.root.get("ReturnToHomeTooFarDistance"), Some(&Nd::F32(TOO_FAR_DIST)));
        let g_cct: By = By::parse(&g_es.iter().find(|e| e.name == cct_file(GREEN_BIG)).unwrap().data).unwrap();
        assert_eq!(
            g_cct.root.get("UpdateComponentParam").and_then(|n| n.get("Rotate")).and_then(|n| n.get("DefaultRotateType")),
            Some(&Nd::Str("AlignForwarDirGivenY".to_string()))
        );
        let g_fly: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == GREEN_BIG_FLY_MOD).unwrap().data).unwrap();
        assert!(audit(&g_fly).is_empty());
        assert!(!g_fly.find_els(AS_PLAY).into_iter().any(|i| g_fly.prop_str(i, AS_CMD) == Some("AppearOneTime")));
        assert!(!g_fly.find_els(AS_QUERY).into_iter().any(|i| g_fly.in_str(i, AS_CMD) == Some("Attack")));
        assert!(g_fly.find_els(AS_QUERY).into_iter().any(|i| g_fly.in_str(i, AS_CMD) == Some("Run")));
        let g_base: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(GREEN_BIG_BASE)).unwrap()).unwrap();
        for b in g_base.iter().filter(|b| !b.name.ends_with(ACTOR_EXT)) {
            let got: &Entry = g_es.iter().find(|e| e.name == b.name).unwrap();
            assert_eq!(got.data, b.data, "vanilla shared path mutated: {}", b.name);
        }
        assert!(m.grown.is_empty(), "unexpected grown vanilla files: {:?}", m.grown);
        assert!(m.sizes.iter().any(|(k, _)| k == &wander_asc_file(GREEN_BIG)));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_BASIC_ATTACK_MOD));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_FLY_MOD));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_REPELLED_MOD));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_SMALL_DMG_MOD));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_LAND_AINB));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_ACTION_AINB));
        let g_sched: By = By::parse(&g_es.iter().find(|e| e.name == sched_file(GREEN_BIG)).unwrap().data).unwrap();
        let g_wander: Option<&Nd> = g_sched.root.get("BrainVerbs").and_then(|n| match n {
            Nd::Arr(v) => v.iter().find(|b| verb_id(b) == Some(WANDER_VERB)),
            _ => None,
        });
        let g_home: Option<&Nd> = g_sched.root.get("BrainVerbs").and_then(|n| match n {
            Nd::Arr(v) => v.iter().find(|b| verb_id(b) == Some(RETURN_HOME_VERB)),
            _ => None,
        });
        let g_patrol: Option<&Nd> = g_sched.root.get("BrainVerbs").and_then(|n| match n {
            Nd::Arr(v) => v.iter().find(|b| verb_id(b) == Some(PATROL_VERB)),
            _ => None,
        });
        let w_work: String = pk::work(&wander_asc_file(GREEN_BIG));
        let rh_work: String = "Work/Game/BSA/ActionSeqContainer/EnemyBase_ReturnToHomePosition.game__bsa__ActionSeqContainer.gyml".to_string();
        assert_eq!(g_wander.and_then(|n| n.get("ActionSeqContainer")), Some(&Nd::Str(w_work.clone())));
        assert_eq!(g_patrol.and_then(|n| n.get("ActionSeqContainer")), Some(&Nd::Str(w_work)));
        assert_eq!(g_home.and_then(|n| n.get("ActionSeqContainer")), Some(&Nd::Str(rh_work)));
        assert!(BLUE_WANDER_FILES.iter().all(|p| g_es.iter().any(|e| e.name == *p)));
        assert!(g_wseqs.iter().any(|s| s.get("AinPath").and_then(Nd::as_str) == Some(SRC_BLUE_WANDER_AIN)));
        let bw_ain: Ainb = Ainb::parse(&g_es.iter().find(|e| e.name == BLUE_WANDER_AIN).unwrap().data).unwrap();
        assert!(audit(&bw_ain).is_empty());
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_HOP_MOVE_MOD));
        assert!(m.sizes.iter().any(|(k, _)| k == GREEN_BIG_HOVER_WAIT_MOD));
        assert_eq!(g_bub.root.get("FloatingMoveTargetPosChaseSpeed"), Some(&Nd::F32(FLOATING_CHASE_SPEED)));
        for i in g_fly.find_els(AS_PLAY) {
            if g_fly.prop_str(i, AS_CMD) == Some("Walk") {
                assert_eq!(g_fly.prop_bool(i, "BusyUntilFinished"), Some(false));
            }
        }
        for i in g_act.find_els(STOP_PLAY_AS) {
            if g_act.prop_str(i, AS_CMD) == Some("Walk") {
                assert_eq!(g_act.prop_bool(i, "BusyUntilFinish"), Some(false));
            }
        }

        let b_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(BLUE)).unwrap();
        let b_es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&b_out.z).unwrap()).unwrap();
        let b_perc: By = By::parse(&b_es.iter().find(|e| e.name == pk::perception_file(BLUE)).unwrap().data).unwrap();
        assert_eq!(b_perc.root.get("DefaultFilter"), Some(&Nd::Str("PerceptionFilterEnemy".to_string())));
        assert_eq!(b_perc.root.get("SightParam").and_then(|n| n.get("DiscoverVerticalCloseRangeMin")), Some(&Nd::F32(VERT_CLOSE_MIN)));
        assert_eq!(b_perc.root.get("CustomSightParam").and_then(|n| n.get("Sub")).and_then(|n| n.get("DiscoverAngle")), Some(&Nd::F32(FULL_ANGLE)));
        assert_eq!(b_perc.root.get("IntuitionParam").and_then(|n| n.get("Range")), Some(&Nd::F32(INTUITION_RANGE)));
        let b_bub: By = By::parse(&b_es.iter().find(|e| e.name == bubble_file(BLUE)).unwrap().data).unwrap();
        assert_eq!(b_bub.root.get("FloatHeight"), Some(&Nd::F32(FLOAT_HEIGHT)));
        assert_eq!(b_bub.root.get("WanderApproachDistance"), Some(&Nd::F32(APPROACH_DIST)));

        assert!(pk::sized(&mut rf, &mut rst, &m).unwrap() >= m.sizes.len());
        for (p, sz) in &m.sizes {
            assert_eq!(rst.get(p), Some(*sz), "missing rsize for {p}");
        }
    }

    const ACTOR_EXT: &str = ".engine__actor__ActorParam.bgyml";
    const RED_BASE: &str = "Enemy_Bubble_Red";
    const GREEN_BASE: &str = "Enemy_Bubble_Green";
    const GLOBAL_PACK: &str = "Pack/AI.Global.Product.111.pack.zs";
    const SHARED_ACTION: &str = "AI/Enemy_BubbleBase.action.root.ainb";
    const SHARED_LAND: &str = "AI/Enemy_Bubble_Blue_LandBattle.actionseq.root.ainb";
    const INVOKES: [&str; 2] = ["ExecuteBSAInvokeActionVerbWithArgs", "ExecuteBSASetActionVerb"];
    const BLUE_MOVES: &[&str] = &["FrostfireSpit", "FrostfireNova"];
    const GREEN_MOVES: &[&str] = &["TwinRush", "TwinRushLongTell", "PhantomFeint", "PaleWard"];
    const WHITE_MOVES: &[&str] = &["PhantomBolt", "TwinRush"];
    const FAMILY: [(&str, &str, i32, &[&str]); 6] = [
        (RED_BASE, "JumpAttack", 114, &["MagmaSpit"]),
        (BLUE_BASE, "BasicAttack", 112, BLUE_MOVES),
        (GREEN_BASE, "BasicAttack", 112, GREEN_MOVES),
        (WHITE_BASE, "BasicAttack", 112, WHITE_MOVES),
        (BLUE, "BasicAttack", 112, BLUE_MOVES),
        (WHITE, "BasicAttack", 112, WHITE_MOVES),
    ];

    fn shipped(enemy: &str) -> Recipe {
        match crate::custom_enemies::IN_PLACE_RECIPES.iter().find(|(e, _)| *e == enemy) {
            Some((_, raw)) => parse(raw).unwrap(),
            None => recipe_for(enemy).unwrap(),
        }
    }

    fn entry<'a>(es: &'a [Entry], name: &str) -> &'a Entry {
        es.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("no {name}"))
    }

    fn graph_of(ain: &str) -> String {
        format!("AI/{}b", ain.rsplit('/').next().unwrap())
    }

    fn file_of(r: &str) -> String {
        match r.strip_prefix('?') {
            Some(path) => path.to_string(),
            None => format!("{}.bgyml", r.strip_prefix("Work/").and_then(|p| p.strip_suffix(".gyml")).unwrap()),
        }
    }

    fn live_graphs(es: &[Entry], enemy: &str) -> (String, Vec<String>) {
        let actor: By = By::parse(&entry(es, &pk::actor_file(enemy)).data).unwrap();
        let bsa: String = file_of(actor.root.get("Components").and_then(|c| c.get("BSARef")).and_then(Nd::as_str).unwrap());
        let bsa_by: By = By::parse(&entry(es, &bsa).data).unwrap();
        let action: String = graph_of(bsa_by.root.get("ActionSlotMainAin").and_then(Nd::as_str).unwrap());
        let sched: String = file_of(bsa_by.root.get("SchedulerParamPath").and_then(Nd::as_str).unwrap());
        let sched_by: By = By::parse(&entry(es, &sched).data).unwrap();
        let mut lands: Vec<String> = Vec::new();
        for verb in sched_by.root.get("BrainVerbs").and_then(Nd::as_arr).unwrap() {
            let asc: String = file_of(verb.get("ActionSeqContainer").and_then(Nd::as_str).unwrap());
            if !asc.contains("_LandBattle.") {
                continue;
            }
            let asc_by: By = By::parse(&entry(es, &asc).data).unwrap();
            for seq in asc_by.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap() {
                if let Some(ain) = seq.get("AinPath").and_then(Nd::as_str).filter(|a| a.contains("_LandBattle")) {
                    lands.push(graph_of(ain));
                }
            }
        }
        (action, lands)
    }

    fn runs_from(a: &Ainb, top: usize, el: usize) -> bool {
        let mut open: Vec<usize> = vec![el];
        let mut seen: Vec<usize> = Vec::new();
        while let Some(cur) = open.pop() {
            if cur == top {
                return true;
            }
            if !seen.contains(&cur) {
                seen.push(cur);
                open.extend(a.parents_of(cur).into_iter().map(|(p, _)| p));
            }
        }
        false
    }

    fn live_variations(a: &Ainb, verb: i32) -> Vec<String> {
        let top: usize = a.cmd_root("Root").unwrap();
        let mut out: Vec<String> = INVOKES
            .iter()
            .flat_map(|c| a.find_els(c))
            .filter(|&i| a.in_s32(i, "ActionVerb") == Some(verb) && runs_from(a, top, i))
            .filter_map(|i| a.in_str(i, "ActionVerbVariation").map(str::to_string))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn feat_enhanced_bubbles_change_nothing_when_enhanced_is_off() {
        let off: Layers = Layers::enhanced(false);
        for (enemy, _, _, _) in FAMILY {
            let r: Recipe = shipped(enemy);
            assert_eq!(off.resolve(&r).unwrap().changes, r.changes, "{enemy}");
            assert_eq!(r.changes.is_empty(), [BLUE_BASE, WHITE_BASE].contains(&enemy), "{enemy}");
        }
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let plain: Vec<Recipe> = [WHITE, GREEN_BIG, BLUE].iter().map(|c| recipe_for(c).unwrap()).collect();
        let refs: Vec<&Recipe> = plain.iter().collect();
        let (want, _): (Made, Vec<fa::Note>) = fa::stage_many_layers(&mut rf, &|_| None, &rst, &refs, &Layers::default()).unwrap();
        let got: Made = stage_with(&mut rf, &|_| None, &rst, &[WHITE, GREEN_BIG, BLUE], &off).unwrap();
        assert_eq!(got.sizes, want.sizes);
        assert_eq!(got.outs.len(), want.outs.len());
        for (g, w) in got.outs.iter().zip(&want.outs) {
            assert_eq!((&g.path, &g.z), (&w.path, &w.z));
        }
    }

    #[test]
    fn feat_enhanced_bubbles_own_private_graphs_and_clones_inherit_the_base_moves() {
        let Some(mut rf) = game() else { return };
        let on: Layers = Layers::enhanced(true);
        let mut owned: Vec<String> = Vec::new();
        for (enemy, trigger, verb, moves) in FAMILY {
            let own: Recipe = shipped(enemy);
            let r: Recipe = on.resolve(&own).unwrap();
            assert_eq!(&r.changes[..own.changes.len()], own.changes.as_slice(), "{enemy} lost a baseline change");
            assert_eq!(r.changes.len(), own.changes.len() + shipped(&r.base).enhanced.len(), "{enemy}");
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&r.base)).unwrap()).unwrap();
            let ap: fa::Applied = fa::apply(&es, &r, &mut rf).unwrap();
            for path in ap.own.iter().filter(|p| p.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&entry(&ap.entries, path).data).unwrap();
                assert!(audit(&a).is_empty(), "{enemy} {path}: {:?}", audit(&a));
            }
            for b in es.iter().filter(|b| !b.name.ends_with(ACTOR_EXT)) {
                assert_eq!(entry(&ap.entries, &b.name).data, b.data, "{enemy} mutated {}", b.name);
            }
            let (action, lands): (String, Vec<String>) = live_graphs(&ap.entries, enemy);
            let [land] = lands.as_slice() else { panic!("{enemy} runs {lands:?}") };
            for path in [&action, land] {
                assert!(ap.own.contains(path), "{enemy} does not own {path}");
                assert!(path != SHARED_ACTION && path != SHARED_LAND, "{enemy} still runs {path}");
                assert!(!owned.contains(path), "{enemy} shares {path}");
                owned.push(path.clone());
            }
            let aa: Ainb = Ainb::parse(&entry(&ap.entries, &action).data).unwrap();
            let la: Ainb = Ainb::parse(&entry(&ap.entries, land).data).unwrap();
            assert!(aa.cmd_root(trigger).is_some(), "{enemy} lost {trigger}");
            for m in moves {
                assert!(aa.cmd_root(&format!("{trigger}:{m}")).is_some(), "{enemy} missing {trigger}:{m}");
            }
            let mut want: Vec<String> = moves.iter().map(|m| m.to_string()).collect();
            want.push(String::new());
            want.sort();
            assert_eq!(live_variations(&la, verb), want, "{enemy}");
        }
        assert_eq!(owned.len(), 2 * FAMILY.len());
    }

    #[test]
    fn feat_enhanced_bubbles_stage_together_without_touching_the_global_ai_pack() {
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let on: Layers = Layers::enhanced(true);
        let recipes: Vec<Recipe> = FAMILY.iter().map(|(e, _, _, _)| on.resolve(&shipped(e)).unwrap()).collect();
        let refs: Vec<&Recipe> = recipes.iter().collect();
        let (m, _): (Made, Vec<fa::Note>) = fa::stage_many_layers(&mut rf, &|_| None, &rst, &refs, &on).unwrap();
        assert!(!m.outs.iter().any(|o| o.path == GLOBAL_PACK));
        for (enemy, _, _, _) in FAMILY {
            assert_eq!(m.outs.iter().filter(|o| o.path == pk::pack_of(enemy)).count(), 1, "{enemy}");
        }
        let global: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL_PACK).unwrap()).unwrap();
        for path in [SHARED_ACTION, SHARED_LAND] {
            assert!(global.iter().any(|e| e.name == path), "{path} is not in the global pack");
            assert!(!m.sizes.iter().any(|(p, _)| p == path), "{path} was resized");
        }
    }

    #[test]
    fn bug_enhanced_bubbles_hold_no_copy_of_the_blue_bubble_actor_file() {
        let Some(mut rf) = game() else { return };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let blue_path: String = pk::actor_file(BLUE_BASE);
        let blue_es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BLUE_BASE)).unwrap()).unwrap();
        let blue_raw: &[u8] = &entry(&blue_es, &blue_path).data;
        let blue: By = By::parse(blue_raw).unwrap();
        let over: u32 = rst.get(&blue_path).unwrap() - blue_raw.len() as u32;
        let on: Layers = Layers::enhanced(true);
        let recipes: Vec<Recipe> = FAMILY.iter().map(|(e, _, _, _)| on.resolve(&shipped(e)).unwrap()).collect();
        let refs: Vec<&Recipe> = recipes.iter().collect();
        let (m, _): (Made, Vec<fa::Note>) = fa::stage_many_layers(&mut rf, &|_| None, &rst, &refs, &on).unwrap();
        pk::sized(&mut rf, &mut rst, &m).unwrap();
        for enemy in [GREEN_BASE, WHITE_BASE, BLUE, WHITE] {
            let own: String = pk::actor_file(enemy);
            let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(enemy)).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
            let actors: Vec<&str> = es.iter().map(|e| e.name.as_str()).filter(|n| n.ends_with(ACTOR_EXT)).collect();
            assert_eq!(actors, [own.as_str()], "{enemy}");
            let raw: &[u8] = &entry(&es, &own).data;
            let actor: By = By::parse(raw).unwrap();
            assert_eq!(actor.root.get("$parent"), None, "{enemy}");
            let comps: &Nd = actor.root.get("Components").unwrap();
            let Some(Nd::Map(rows)) = blue.root.get("Components") else { panic!("no Components in {blue_path}") };
            for (k, _) in rows {
                assert!(comps.get(k).is_some(), "{enemy} lost {k}");
            }
            for k in ["ASRef", "AnimationRef", "PhysicsRef"] {
                assert!(comps.get(k).is_some(), "{enemy} has no {k}");
            }
            let size: u32 = rst.get(&own).unwrap();
            println!("{enemy}: file {} size {size} blue overhead {over}", raw.len());
            assert!(size >= raw.len() as u32 + over, "{enemy}: {size} for {} bytes", raw.len());
        }
    }

    #[test]
    fn bug_custom_bubbles_use_blue_wander_instead_of_white_hover_spin() {
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        for layers in [Layers::default(), Layers::enhanced(true)] {
            let m: Made = stage_with(&mut rf, &|_| None, &rst, &[WHITE, GREEN_BIG], &layers).unwrap();
            assert!(m.grown.is_empty(), "unexpected grown vanilla files: {:?}", m.grown);
            for (base, enemy) in [(WHITE_BASE, WHITE), (GREEN_BIG_BASE, GREEN_BIG)] {
                let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(enemy)).unwrap();
                let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
                let asc: String = wander_asc_file(enemy);
                let sched: By = By::parse(&entry(&es, &sched_file(enemy)).data).unwrap();
                let verbs: &[Nd] = sched.root.get("BrainVerbs").and_then(Nd::as_arr).unwrap();
                let wander: &Nd = verbs.iter().find(|v| verb_id(v) == Some(WANDER_VERB)).unwrap();
                assert_eq!(wander.get("ActionSeqContainer").and_then(Nd::as_str), Some(pk::work(&asc).as_str()), "{enemy}");
                let asc_by: By = By::parse(&entry(&es, &asc).data).unwrap();
                let seqs: &[Nd] = asc_by.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap();
                let ains: Vec<&str> = seqs.iter().filter_map(|s| s.get("AinPath").and_then(Nd::as_str)).collect();
                assert!(ains.contains(&SRC_BLUE_WANDER_AIN), "{enemy} runs {ains:?}");
                assert!(!ains.contains(&SRC_WHITE_WANDER_AIN), "{enemy} runs {ains:?}");
                let a: Ainb = Ainb::parse(&entry(&es, BLUE_WANDER_AIN).data).unwrap();
                assert!(audit(&a).is_empty(), "{enemy}: {:?}", audit(&a));
                assert!(m.sizes.iter().any(|(p, _)| p == &asc), "{enemy} has no size for {asc}");
                let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(base)).unwrap()).unwrap();
                for b in vanilla.iter().filter(|b| !b.name.ends_with(ACTOR_EXT)) {
                    assert_eq!(entry(&es, &b.name).data, b.data, "{enemy} mutated {}", b.name);
                }
            }
        }
    }

    fn held_poses(a: &Ainb, command: &str) -> Vec<(String, f32)> {
        a.params[a.cmd_root(command).unwrap()]
            .group(2)
            .iter()
            .filter_map(|p| {
                let kids: Vec<usize> = a.params[p.a as usize].group(2).iter().map(|k| k.a as usize).collect();
                let &[timer, play] = kids.as_slice() else {
                    return None;
                };
                (a.el_name(timer) == "ExecuteGenericCounter" && a.el_name(play) == AS_PLAY)
                    .then(|| (a.prop_str(play, AS_CMD).unwrap().to_string(), a.prop_f32(timer, "BaseFrameTime").unwrap()))
            })
            .collect()
    }

    #[test]
    fn feat_green_bubble_keeps_twin_rush_and_wards_only_the_pale_ward_rush() {
        let Some(mut rf) = game() else { return };
        let r: Recipe = Layers::enhanced(true).resolve(&shipped(GREEN_BASE)).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(GREEN_BASE)).unwrap()).unwrap();
        let ap: fa::Applied = fa::apply(&es, &r, &mut rf).unwrap();
        let (action, _): (String, Vec<String>) = live_graphs(&ap.entries, GREEN_BASE);
        let a: Ainb = Ainb::parse(&entry(&ap.entries, &action).data).unwrap();
        let want: [(&str, &[(&str, f32)]); 3] = [
            ("BasicAttack:TwinRush", &[("Attack_St", 24.0), ("Wait", 60.0)]),
            ("BasicAttack:TwinRushLongTell", &[("Find", 45.0), ("Attack_St", 48.0), ("Wait", 90.0)]),
            ("BasicAttack:PhantomFeint", &[("Miss_Lp", 54.0), ("Wait", 60.0)]),
        ];
        for (command, poses) in want {
            let exact: Vec<(String, f32)> = poses.iter().map(|(c, f)| (c.to_string(), *f)).collect();
            assert_eq!(held_poses(&a, command), exact, "{command}");
        }
        let shields: Vec<usize> = a.find_els("ExecuteInvincible").into_iter().filter(|&i| a.prop_str(i, "InvincibleFlagName") == Some("OotrrAttackWard")).collect();
        let &[shield] = shields.as_slice() else { panic!("{shields:?}") };
        assert!(runs_from(&a, a.cmd_root("BasicAttack:PaleWard").unwrap(), shield));
        for command in ["BasicAttack", "BasicAttack:TwinRush", "BasicAttack:TwinRushLongTell", "BasicAttack:PhantomFeint"] {
            assert!(!runs_from(&a, a.cmd_root(command).unwrap(), shield), "{command} is warded");
        }
        assert_eq!(ap.wards.len(), 1);
    }

    #[test]
    fn feat_enhanced_bubbles_only_name_animations_the_bubbles_have() {
        let Some(mut rf) = game() else { return };
        for asb in ["AS/Enemy_BubbleBase.root.asb.zs", "AS/Enemy_Bubble_Green.root.asb.zs"] {
            let raw: Vec<u8> = rf.read_zs(asb).unwrap();
            for enemy in [RED_BASE, BLUE_BASE, GREEN_BASE, WHITE_BASE] {
                for card in &shipped(enemy).enhanced {
                    for key in ["charge_as", "tell_as", "lead_as", "gap_as", "recover_as"] {
                        let Some(clip) = card.get("values").and_then(|v| v.get(key)).and_then(crate::json::Json::as_str) else {
                            continue;
                        };
                        let name: Vec<u8> = format!("\0{clip}\0").into_bytes();
                        assert!(raw.windows(name.len()).any(|w| w == name.as_slice()), "{enemy} {key} {clip} is not in {asb}");
                    }
                }
            }
        }
    }
}
