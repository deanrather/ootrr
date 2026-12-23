use super::*;
use crate::ainb::build::Spec;
use crate::ainb::graft::{add_command, graft, valid_command_name};
use crate::difficulty::hook::{self, flag, PARALLEL};
use crate::error::Res;

const SEQUENCE: u16 = 2;
const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const DRAW: &str = "QueryGenericGetRandomBool";
const COUNTER: &str = "ExecuteGenericCounter";
const RATE: &str = "ExecuteSetASRate";
const IDLE: &str = "ExecuteGenericDummyAction";
const ON_FINISH: i32 = 2;
const FIRST_CHILD: i32 = 1;
const MAIN_SLOT: i32 = 0;
const HOLD_RATE: f32 = 0.0;
const SWAY_RATE: f32 = 0.5;
const SWAY_FRAMES: f32 = 8.0;
const DEFAULT_CHANCE: i32 = 30;
const DEFAULT_AT: i32 = 17;
const DEFAULT_HOLD: i32 = 24;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "feint",
    name: "Attack feint",
    summary: "Split an attack into a normal swing and a feint variation with a fixed wind-up hold, chosen before invoking the action verb.",
    params: &[
        ParamDef { key: "command", title: "Attack command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "ActionRoot command to feint (for example BasicAttack or LargeAttack)." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Feint"), tried: Tried::No, choices: &[], note: "Variation suffix appended as <command>:<variation> (<= 32 printable ASCII chars)." },
        ParamDef { key: "chance", title: "Feint chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(DEFAULT_CHANCE), tried: Tried::No, choices: &[], note: "0 to 100 chance to pick the feint variation before invoking the action." },
        ParamDef { key: "at", title: "Wind-up frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_AT), tried: Tried::No, choices: &[], note: "1 to 60 frames into the attack before the hold begins (leave >= 22 frames of tell before hit)." },
        ParamDef { key: "hold", title: "Hold length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_HOLD), tried: Tried::No, choices: &[], note: "1 to 60 fixed hold frames." },
        ParamDef { key: "mode", title: "Hold style", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("sway"), tried: Tried::No, choices: &[ParamDefault::Str("sway"), ParamDefault::Str("freeze")], note: "Use sway for in-place swings or freeze for root-motion swings." },
    ],
    heap_extra: 0x18000,
};

fn verb_id(command: &str) -> Option<i32> {
    match command {
        "BasicAttack" => Some(112),
        "LargeAttack" => Some(118),
        _ => None,
    }
}

fn counter<'a>(seed: &'a str, frames: f32) -> Spec<'a> {
    Spec::node(COUNTER, seed)
        .prop(0, "ResultBeforeFinish", 0i32.to_le_bytes().to_vec())
        .prop(0, "ResultOnFinish", ON_FINISH.to_le_bytes().to_vec())
        .prop(2, "BaseFrameTime", frames.to_le_bytes().to_vec())
        .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
        .spare(2, "ElapsedFrameTime")
        .spare(2, "PercentComplete")
        .spare(2, "RemainingFrameTime")
}

fn rate(seed: &str, v: f32) -> Spec<'_> {
    Spec::node(RATE, seed)
        .prop(1, "IsUndoOnLeave", flag(true))
        .idle(0, "ASSlot", MAIN_SLOT.to_le_bytes().to_vec())
        .constant(2, "ASRate", v.to_le_bytes().to_vec())
}

fn timed<'a>(seed: &'a str, kids: &[usize]) -> Spec<'a> {
    let mut s: Spec = Spec::composite(PARALLEL, seed)
        .prop(0, "EndPolicy", vec![0; 4])
        .prop(0, "ResultPolicy", FIRST_CHILD.to_le_bytes().to_vec());
    for &k in kids {
        s = s.kid(k, "");
    }
    s
}

fn run_of<'a>(seed: &'a str, kids: &[usize], looped: bool) -> Spec<'a> {
    let mut s: Spec = Spec::composite(SEQUENCE, seed)
        .prop(0, "BusyPolicy", vec![0; 4])
        .prop(0, "NumLoop", vec![0; 4])
        .prop(0, "PlayPolicy", vec![0; 4])
        .prop(0, "ResultPolicy", vec![0; 4])
        .prop(1, "IsDelayJudge", flag(false))
        .prop(1, "IsLoop", flag(looped))
        .prop(1, "IsUpdateNextInFrame", flag(looped));
    for &k in kids {
        s = s.kid(k, "");
    }
    s
}

fn sway_step(a: &mut Ainb, seed: &str, v: f32) -> Res<usize> {
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), SWAY_FRAMES))?;
    let r: usize = a.add_node(&rate(&format!("{seed} rate"), v))?;
    a.add_node(&timed(seed, &[t, r]))
}

fn build_pose(a: &mut Ainb, seed: &str, mode: &str) -> Res<usize> {
    if mode == "freeze" {
        return a.add_node(&rate(&format!("{seed} freeze"), HOLD_RATE));
    }
    let back: usize = sway_step(a, &format!("{seed} sway back"), -SWAY_RATE)?;
    let on: usize = sway_step(a, &format!("{seed} sway on"), SWAY_RATE)?;
    a.add_node(&run_of(&format!("{seed} sway"), &[back, on], true))
}

fn build_hold(a: &mut Ainb, seed: &str, base_root: usize, at: i32, hold: i32, mode: &str) -> Res<usize> {
    let wind: usize = a.add_node(&counter(&format!("{seed} wind"), at as f32))?;
    let timer: usize = a.add_node(&counter(&format!("{seed} hold timer"), hold as f32))?;
    let pose: usize = build_pose(a, seed, mode)?;
    let hold_par: usize = a.add_node(&timed(&format!("{seed} hold"), &[timer, pose]))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} after")))?;
    let side: usize = a.add_node(&run_of(&format!("{seed} timing"), &[wind, hold_par, after], false))?;
    a.add_node(&timed(&format!("{seed} attack"), &[base_root, side]))
}

fn build_draw(seed: &str, chance: i32) -> Spec<'_> {
    let p: f32 = chance as f32 / 100.0;
    let mut s: Spec = Spec::query(DRAW, seed)
        .constant(2, "FalseProbability", (1.0 - p).to_le_bytes().to_vec())
        .constant(2, "TrueProbability", p.to_le_bytes().to_vec())
        .out(1, "Bool");
    for x in s.props.iter_mut().filter(|x| x.1 == "OutputOnlyOnEnter") {
        x.2 = flag(true);
    }
    s
}

fn input_closure(a: &Ainb, root: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![root];
    let mut at: usize = 0;
    while at < out.len() {
        let cur: usize = out[at];
        at += 1;
        for k in 0..6 {
            for g in a.input_ids(cur, k) {
                if let Some(inp) = a.input(k, g)
                    && inp.src >= 0
                {
                    let src: usize = inp.src as usize;
                    if !out.contains(&src) {
                        out.push(src);
                    }
                }
            }
        }
        for p in &a.params[cur].plugs {
            let dst: usize = p.a as usize;
            if dst < a.els.len() && !out.contains(&dst) {
                out.push(dst);
            }
        }
    }
    out
}

pub(crate) fn can_feint_pack(es: &[Entry]) -> bool {
    let has_root: bool = es.iter().any(|e| {
        e.name.ends_with(".action.root.ainb")
            && Ainb::parse(&e.data).ok().is_some_and(|a| a.cmd_root("BasicAttack").is_some())
    });
    let has_seq: bool = es.iter().any(|e| {
        e.name.ends_with("_LandBattle.actionseq.root.ainb")
            && Ainb::parse(&e.data).ok().is_some_and(|a| {
                a.find_els(INVOKE)
                    .into_iter()
                    .any(|i| a.in_s32(i, "ActionVerb") == Some(112) && a.in_str(i, "ActionVerbVariation") == Some(""))
            })
    });
    has_root && has_seq
}

pub(super) fn apply(es: &[Entry], n: &Names, st: &mut State, at_idx: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at_idx).at_card(CARD.id);
    let command: String = param_str(&CARD, values, "command", at_idx)?;
    let variation: String = param_str(&CARD, values, "variation", at_idx)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at_idx)?;
    let wind_at: i32 = param_s32(&CARD, values, "at", at_idx)?;
    let hold: i32 = param_s32(&CARD, values, "hold", at_idx)?;
    let mode: String = param_str(&CARD, values, "mode", at_idx)?;
    if !(0..=100).contains(&chance) || !(1..=60).contains(&wind_at) || !(1..=60).contains(&hold) {
        return Err(refuse("Use 0 to 100 percent, 1 to 60 wind-up frames and 1 to 60 hold frames".into()).into());
    }
    if mode != "sway" && mode != "freeze" {
        return Err(refuse(format!("Unknown feint mode {mode}; use sway or freeze")).into());
    }
    if !valid_command_name(&variation) || variation.contains(':') {
        return Err(refuse(format!("Invalid feint variation name {variation:?}")).into());
    }
    let full_cmd: String = format!("{command}:{variation}");
    if !valid_command_name(&full_cmd) {
        return Err(refuse(format!("Feint command name {full_cmd:?} must be 1 to 32 printable ASCII chars")).into());
    }
    let verb: i32 = verb_id(&command).ok_or_else(|| refuse(format!("Unsupported feint command {command}")))?;

    let action_path: String = resolve_graph(es, n, &Graph::ActionRoot)?;
    let original_action: Ainb = Ainb::parse(&find_entry(es, &action_path)?.data)?;
    let base_root: usize = original_action
        .cmd_root(&command)
        .ok_or_else(|| refuse(format!("{} has no {command} action", n.base)))?;
    let action_dst: String = st.ensure_ainb(es, n, &action_path)?;
    {
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&action_path).ok_or(E::Format("Missing action root graph"))?;
        if a.cmd_root(&full_cmd).is_some() {
            return Err(refuse(format!("{full_cmd} already exists in ActionRoot")).into());
        }
        let seed: String = format!("{} feint {}", n.enemy, full_cmd);
        let feint_root: usize = build_hold(a, &seed, base_root, wind_at, hold, &mode)?;
        add_command(a, &full_cmd, feint_root, &format!("{seed} cmd"))?;
    }
    st.repoint_ainb(es, n, &action_path, &action_dst, &mut BS::new())?;

    let seq_path: String = resolve_graph(es, n, &Graph::Fight("LandBattle".to_string()))?;
    let seq_dst: String = st.ensure_ainb(es, n, &seq_path)?;
    {
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&seq_path).ok_or(E::Format("Missing LandBattle graph"))?;
        let invokes: Vec<usize> = a
            .find_els(INVOKE)
            .into_iter()
            .filter(|&i| a.in_s32(i, "ActionVerb") == Some(verb) && a.in_str(i, "ActionVerbVariation") == Some(""))
            .collect();
        if invokes.is_empty() {
            return Err(refuse(format!("LandBattle has no {command} invoke node (ActionVerb={verb})")).into());
        }
        let snap: Ainb = a.clone();
        for (idx, orig_inv) in invokes.into_iter().enumerate() {
            let (parent, plug_idx): (usize, usize) = a.parent_of(orig_inv)?;
            let seed: String = format!("{} feint seq {full_cmd} {idx}", n.enemy);
            let ids: Vec<usize> = input_closure(&snap, orig_inv);
            let copied: Vec<usize> = graft(a, &snap, &ids, &format!("{seed} invoke"))?;
            let feint_inv: usize = copied[0];
            a.force_str(feint_inv, "ActionVerbVariation", &variation)?;
            let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
            let gate_seed: String = format!("{seed} gate");
            let mut sw: Spec = hook::switch(&gate_seed, roll, feint_inv, orig_inv);
            for x in sw.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
                x.2 = flag(true);
            }
            let sel: usize = a.add_node(&sw)?;
            a.params[parent].plugs[plug_idx].a = sel as u32;
        }
    }
    st.repoint_ainb(es, n, &seq_path, &seq_dst, &mut BS::new())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::audit;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{Change, Recipe};

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn make_feint_recipe(enemy: &str, base: &str, values: Vec<(&str, J)>) -> Recipe {
        Recipe {
            format: crate::fight::recipe::FORMAT_V2,
            enemy: enemy.to_string(),
            base: base.to_string(),
            changes: vec![Change::Behavior {
                id: "feint".to_string(),
                card: "feint".to_string(),
                values: values.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            }],
            enhanced: Vec::new(),
            multiplayer: Vec::new(),
            inherit_base_layers: true,
            layout: None,
        }
    }

    #[test]
    fn feat_two_move_feint_iron_knuckle_in_place_and_moblin_club() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, at, hold, mode, expected_invokes) in [
            ("Enemy_IronKnuckle_White", 17i64, 24i64, "sway", 2usize),
            ("Enemy_Moblin_Club", 20i64, 24i64, "sway", 1usize),
        ] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            assert!(can_feint_pack(&es), "{enemy}");
            let r: Recipe = make_feint_recipe(
                enemy,
                enemy,
                vec![
                    ("command", J::from("BasicAttack")),
                    ("variation", J::from("Feint")),
                    ("chance", J::Int(30)),
                    ("at", J::Int(at)),
                    ("hold", J::Int(hold)),
                    ("mode", J::from(mode)),
                ],
            );
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
            let action_a: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
            assert!(audit(&action_a).is_empty(), "{enemy} action audit: {:?}", audit(&action_a));
            assert!(action_a.cmd_root("BasicAttack").is_some());
            assert!(action_a.cmd_root("BasicAttack:Feint").is_some());
            assert!(action_a.find_els(RATE).len() >= 1);
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(hold as f32)));
            let action_raw: Vec<u8> = action_a.write().unwrap();
            assert_eq!(Ainb::parse(&action_raw).unwrap().write().unwrap(), action_raw);

            let seq_path: &String = ap.own.iter().find(|p| p.contains("LandBattle") && p.ends_with(".actionseq.root.ainb")).unwrap();
            let seq_a: Ainb = Ainb::parse(&find_entry(&ap.entries, seq_path).unwrap().data).unwrap();
            assert!(audit(&seq_a).is_empty(), "{enemy} seq audit: {:?}", audit(&seq_a));
            let feint_invokes: usize = seq_a
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| seq_a.in_s32(i, "ActionVerb") == Some(112) && seq_a.in_str(i, "ActionVerbVariation") == Some("Feint"))
                .count();
            let normal_invokes: usize = seq_a
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| seq_a.in_s32(i, "ActionVerb") == Some(112) && seq_a.in_str(i, "ActionVerbVariation") == Some(""))
                .count();
            assert_eq!(feint_invokes, expected_invokes, "{enemy}");
            assert_eq!(normal_invokes, expected_invokes, "{enemy}");
            assert_eq!(seq_a.find_els(DRAW).len(), expected_invokes, "{enemy}");
            let seq_raw: Vec<u8> = seq_a.write().unwrap();
            assert_eq!(Ainb::parse(&seq_raw).unwrap().write().unwrap(), seq_raw);
        }
    }

    #[test]
    fn feat_two_move_feint_refuses_bad_variation_and_out_of_range_params() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_IronKnuckle_White")).unwrap()).unwrap();
        let long_var: String = "F".repeat(25);
        for bad in [
            vec![("chance", J::Int(101))],
            vec![("hold", J::Int(0))],
            vec![("at", J::Int(61))],
            vec![("mode", J::from("teleport"))],
            vec![("variation", J::from(long_var.as_str()))],
            vec![("variation", J::from("Bad\x7f"))],
        ] {
            let r: Recipe = make_feint_recipe("Enemy_IronKnuckle_White", "Enemy_IronKnuckle_White", bad);
            assert!(matches!(apply_recipe(&es, &r, &mut rf), Err(Fail::Refused(_))));
        }
    }

    #[test]
    fn feat_two_move_feint_builds_and_passes_flow_loads_and_inherits() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from).filter(|p| p.is_dir()) else {
            return;
        };
        let load: std::path::PathBuf = std::env::temp_dir().join("ootrr-t08-feint-build");
        let _ = std::fs::remove_dir_all(&load);
        std::fs::create_dir_all(&load).unwrap();
        let opts: crate::fight::standalone::BuildEnemiesOpts = crate::fight::standalone::BuildEnemiesOpts {
            enhanced: true,
            extra_behaviors: None,
            strict_behaviors: true,
            actors: vec!["Enemy_C_KnuckleWhite".to_string()],
            host: crate::modpack::Host::Eden,
        };
        let built: crate::fight::standalone::BuiltEnemies =
            crate::fight::standalone::build_enemies(&dir, &load, "t08-feint", &opts).unwrap();
        assert!(built.manifest.actors.contains_key("Enemy_IronKnuckle_White"));
        assert!(built.manifest.actors.contains_key("Enemy_C_KnuckleWhite"));
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let romfs_out: std::path::PathBuf = built.root.join("romfs");
        for (actor, tag) in [
            ("Enemy_IronKnuckle_White", "_Ootrr"),
            ("Enemy_C_KnuckleWhite", "KnuckleWhite"),
        ] {
            let z: Vec<u8> = std::fs::read(romfs_out.join(pk::pack_of(actor))).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
            let ae: &Entry = es.iter().find(|e| e.name.contains(tag) && e.name.ends_with(".action.root.ainb")).unwrap();
            let aa: Ainb = Ainb::parse(&ae.data).unwrap();
            assert!(audit(&aa).is_empty(), "{actor} action audit: {:?}", audit(&aa));
            assert!(aa.cmd_root("BasicAttack:Feint").is_some(), "{actor} missing BasicAttack:Feint");
            let se: &Entry = es.iter().find(|e| e.name.contains(tag) && e.name.contains("LandBattle") && e.name.ends_with(".actionseq.root.ainb")).unwrap();
            let sa: Ainb = Ainb::parse(&se.data).unwrap();
            assert!(audit(&sa).is_empty(), "{actor} seq audit: {:?}", audit(&sa));
            let feint_inv: usize = sa
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| sa.in_s32(i, "ActionVerb") == Some(112) && sa.in_str(i, "ActionVerbVariation") == Some("Feint"))
                .count();
            assert_eq!(feint_inv, 2, "{actor}");
        }
        let flow_res: Option<(crate::staging::Out, crate::flow_extra::analyzed::Added)> =
            crate::flow_extra::analyzed::worked(&mut rf, &romfs_out).unwrap();
        assert!(flow_res.is_none());
        let _ = std::fs::remove_dir_all(&load);
    }
}
