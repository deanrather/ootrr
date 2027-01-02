use super::super::{resolve_ref, COUNTER};
use super::chains::read_s32_or;
use super::feints::{build_draw, counter, fight_graphs, sticky_switch, timed};
use super::steer::{f32_le, live_target, s32_le, VEC3};
use super::*;

const S32_KIND: usize = 0;
const F32_KIND: usize = 2;
const CHILD_PLUGS: usize = 2;
const DEPTH: usize = 8;
const PERMISSION: &str = "SelectorGameBalanceAttackPermission";
const DENIED: &str = "AttackPermissionDenied";
const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const COUNTER_END: &str = "QueryIsGeneralCounterEnd";
const SET_COUNTER: &str = "SetGeneralCounter";
const BOTH: &str = "QueryLogicalConjunction";
const FORCE: &str = "SelectorGenericForceResultOneToOne";
const HURT_LAYER: &str = "Enemy";
const HURT_MASK: &str = "EnemyReceipt";
const HURT_FILE: &str = "/EnemyReceipt.phive__ContactCollectionSensorParam.gyml";
const NO_POINT: f32 = 999_999.0;
const SKIP_FRAMES: f32 = 2.0;
const DEFAULT_COMMAND: &str = "StepJump";
const DEFAULT_CHANCE: i32 = 50;
const DEFAULT_COOLDOWN: i32 = 180;
const MAX_WAIT: i32 = 600;
const WAIT_NUM: &str = "Default";
pub(super) const TRIGGER: &str = "SelectorBoolTrigger";
pub(super) const AIMED_AT: &str = "QueryPhysicsIsSensorHitToAimTerror";
pub(super) const WAIT_KEY: &str = "Ootrr_ArrowDodge";
pub(super) const MIN_WAIT: i32 = 60;

struct Step {
    command: &'static str,
    verb: i32,
    in_place: bool,
}

const STEPS: [Step; 4] = [
    Step { command: "StepJump", verb: 31, in_place: true },
    Step { command: "BackFlip", verb: 10, in_place: false },
    Step { command: "BackStep", verb: 9, in_place: true },
    Step { command: "Jump", verb: 13, in_place: true },
];

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "arrow_dodge",
    name: "Arrow Dodge",
    summary: "Jump away when the player aims a ranged weapon at the enemy while it moves or waits between its own attacks.",
    params: &[
        ParamDef { key: "command", title: "Dodge action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(DEFAULT_COMMAND), tried: Tried::No, choices: &[ParamDefault::Str("StepJump"), ParamDefault::Str("BackFlip"), ParamDefault::Str("BackStep"), ParamDefault::Str("Jump")], note: "ActionRoot command to dodge with. The enemy must already have it." },
        ParamDef { key: "chance", title: "Dodge chance", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(DEFAULT_CHANCE), tried: Tried::No, choices: &[], note: "1 to 100 percent, drawn once per cooldown." },
        ParamDef { key: "cooldown", title: "Cooldown", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_COOLDOWN), tried: Tried::No, choices: &[], note: "0 to 600 frames from one draw to the next. Values under 60 count as 60." },
    ],
    heap_extra: 0x18000,
};

fn step_of(command: &str) -> Option<&'static Step> {
    STEPS.iter().find(|s| s.command == command)
}

pub(super) fn check_values(values: &[(String, J)]) -> Result<(), Refusal> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_card(CARD.id);
    let command: &str = match raw_val(values, "command") {
        Some(J::Str(s)) => s.as_str(),
        _ => DEFAULT_COMMAND,
    };
    if step_of(command).is_none() {
        return Err(refuse(format!("Use StepJump, BackFlip, BackStep or Jump for command, not {command:?}")));
    }
    if !(1..=100).contains(&read_s32_or(values, "chance", DEFAULT_CHANCE)) {
        return Err(refuse("Use 1 to 100 for chance".to_string()));
    }
    if !(0..=MAX_WAIT).contains(&read_s32_or(values, "cooldown", DEFAULT_COOLDOWN)) {
        return Err(refuse(format!("Use 0 to {MAX_WAIT} frames for cooldown")));
    }
    Ok(())
}

fn inherited(es: &[Entry], from: &str, key: &str) -> Option<Nd> {
    let mut cur: String = from.to_string();
    for _ in 0..DEPTH {
        let y: By = By::parse(&es.iter().find(|e| e.name == cur)?.data).ok()?;
        if let Some(v) = y.root.get(key) {
            return Some(v.clone());
        }
        cur = resolve_ref(y.root.get("$parent").and_then(Nd::as_str)?)?;
    }
    None
}

fn named_file(rows: &Nd, name: &str) -> Option<String> {
    let row: &Nd = rows.as_arr()?.iter().find(|r| r.get("Name").and_then(Nd::as_str) == Some(name))?;
    row.get("FilePath").and_then(Nd::as_str).map(str::to_string)
}

pub(super) fn hurt_sensor(es: &[Entry], base: &str) -> Option<(String, String)> {
    let physics: String = refd_opt(es, &pk::actor_file(base), "Components/PhysicsRef")?;
    let set: String = refd_opt(es, &physics, "ControllerSetPath")?;
    let controllers: Nd = inherited(es, &set, "ControllerSensorNamePathAry")?;
    let bodies: Nd = inherited(es, &set, "RigidBodySensorNamePathAry")?;
    let contacts: Nd = inherited(es, &set, "CColSensorNamePathAry")?;
    for row in controllers.as_arr()? {
        let Some(controller): Option<&str> = row.get("Name").and_then(Nd::as_str) else { continue };
        let Some(units): Option<Nd> = row.get("FilePath").and_then(Nd::as_str).and_then(resolve_ref).and_then(|p| inherited(es, &p, "RigidBodyControllerUnitAry")) else { continue };
        for unit in units.as_arr()? {
            let Some(body): Option<&str> = unit.get("Name").and_then(Nd::as_str) else { continue };
            let Some(file): Option<String> = named_file(&bodies, body).and_then(|p| resolve_ref(&p)) else { continue };
            let is = |key: &str, want: &str| inherited(es, &file, key).as_ref().and_then(Nd::as_str) == Some(want);
            let heard: bool = unit
                .get("ContactCollectionName")
                .and_then(Nd::as_str)
                .and_then(|c| named_file(&contacts, c))
                .is_some_and(|p| p.ends_with(HURT_FILE));
            if heard && unit.get("IsAddToWorldOnReset") == Some(&Nd::Bool(true)) && is("LayerSensor", HURT_LAYER) && is("EnableLayerHitMask", HURT_MASK) {
                return Some((controller.to_string(), body.to_string()));
            }
        }
    }
    None
}

pub(super) fn waiting_branches(a: &Ainb) -> BS<usize> {
    a.find_els(PERMISSION)
        .into_iter()
        .flat_map(|i| a.params[i].group(CHILD_PLUGS))
        .filter(|p| a.pool.get(p.b) == Some(DENIED))
        .map(|p| p.a as usize)
        .filter(|&i| !a.params[i].group(CHILD_PLUGS).is_empty())
        .collect()
}

fn text(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn set_wait(a: &mut Ainb, seed: &str) -> Res<usize> {
    let key: Vec<u8> = text(a, WAIT_KEY);
    let num: Vec<u8> = text(a, WAIT_NUM);
    a.add_node(
        &Spec::node(SET_COUNTER, seed)
            .prop(1, "ExecuteEveryFrame", hook::flag(false))
            .constant(STR_KIND, "CounterKey", key)
            .constant(STR_KIND, "NumKey", num),
    )
}

fn invoke(a: &mut Ainb, seed: &str, step: &Step) -> Res<usize> {
    let none: Vec<u8> = text(a, "");
    let point: Vec<u8> = f32_le(NO_POINT).repeat(3);
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let node: usize = a.add_node(
        &Spec::node(INVOKE, seed)
            .prop(0, "ActionSlot", s32_le(0))
            .prop(0, "ResultPolicy", s32_le(0))
            .constant(S32_KIND, "ActionVerb", s32_le(step.verb))
            .idle(S32_KIND, "TargetSlot", s32_le(0))
            .constant(BOOL, "NotUseMoveControlSequence", hook::flag(step.in_place))
            .idle(BOOL, "UseNavMeshCharacterAvoidance", hook::flag(false))
            .idle(BOOL, "UsePathfinding", hook::flag(false))
            .idle(BOOL, "UsePerceptionAvoidance", hook::flag(false))
            .idle(F32_KIND, "DesiredDistanceFromTarget", f32_le(-1.0))
            .idle(STR_KIND, "ActionVerbVariation", none)
            .idle(VEC3, "AttackPos", point.clone())
            .idle(VEC3, "DesiredVelocity", point.clone())
            .idle(VEC3, "TargetPos", point),
    )?;
    a.feed(node, VEC3, "TargetPos", target, "LastUpdatedPos")?;
    Ok(node)
}

fn dodge_run(a: &mut Ainb, seed: &str, step: &Step) -> Res<usize> {
    let act: usize = invoke(a, &format!("{seed} dodge"), step)?;
    let done: usize = a.add_node(
        &Spec::node(FORCE, &format!("{seed} dodge done"))
            .prop(0, "ForceResultFromBusy", s32_le(1))
            .prop(0, "ForceResultFromFailure", s32_le(2))
            .prop(0, "ForceResultFromNone", s32_le(0))
            .prop(0, "ForceResultFromSuccess", s32_le(2))
            .prop(1, "NoChangeWhenChildIsBusy", hook::flag(false))
            .prop(1, "SelectChildOnEnterOnly", hook::flag(false))
            .kid(act, "Execute"),
    )?;
    let wait: usize = set_wait(a, &format!("{seed} dodge wait"))?;
    a.add_node(&timed(&format!("{seed} dodge run"), &[done, wait]))
}

fn skip_run(a: &mut Ainb, seed: &str) -> Res<usize> {
    let pause: usize = a.add_node(&counter(&format!("{seed} skip"), SKIP_FRAMES))?;
    let wait: usize = set_wait(a, &format!("{seed} skip wait"))?;
    a.add_node(&timed(&format!("{seed} skip run"), &[pause, wait]))
}

fn aimed_and_ready(a: &mut Ainb, seed: &str, sensor: &(String, String)) -> Res<usize> {
    let controller: Vec<u8> = text(a, &sensor.0);
    let body: Vec<u8> = text(a, &sensor.1);
    let key: Vec<u8> = text(a, WAIT_KEY);
    let aimed: usize = a.add_node(
        &Spec::query(AIMED_AT, &format!("{seed} aimed at"))
            .constant(STR_KIND, "SensorBodyName", body)
            .constant(STR_KIND, "SensorControllerName", controller)
            .out(BOOL, "IsHit")
            .spare(VEC3, "OtherBodyPos"),
    )?;
    let ready: usize = a.add_node(&Spec::query(COUNTER_END, &format!("{seed} ready")).constant(STR_KIND, "Key", key).out(BOOL, "IsEnd"))?;
    a.add_node(
        &Spec::query(BOTH, &format!("{seed} aimed at and ready"))
            .linked(BOOL, "ValueA", aimed, 0)
            .linked(BOOL, "ValueB", ready, 0)
            .out(BOOL, "Result"),
    )
}

fn wire(a: &mut Ainb, label: &str, step: &Step, chance: i32, sensor: &(String, String), branches: BS<usize>) -> Res<()> {
    for (at, branch) in branches.into_iter().enumerate() {
        let seed: String = format!("{label} {at}");
        let parents: Vec<(usize, usize)> = a.parents_of(branch);
        let input: usize = aimed_and_ready(a, &seed, sensor)?;
        let dodge: usize = dodge_run(a, &seed, step)?;
        let skip: usize = skip_run(a, &seed)?;
        let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
        let pick: usize = sticky_switch(a, &format!("{seed} pick"), roll, dodge, skip)?;
        let trigger: usize = a.add_node(
            &Spec::node(TRIGGER, &format!("{seed} trigger"))
                .prop(1, "ExecuteTriggeredChildOnEveryTrigger", hook::flag(true))
                .prop(1, "NoChangeWhenChildIsBusy", hook::flag(true))
                .prop(1, "ResetWhenChildResultSuccess", hook::flag(true))
                .prop(1, "SelectChildOnEnterOnly", hook::flag(false))
                .linked(BOOL, "Input", input, 0)
                .kid(pick, "Triggered")
                .kid(branch, "NotTriggered"),
        )?;
        for (parent, plug) in parents {
            a.params[parent].plugs[plug].a = trigger as u32;
        }
    }
    Ok(())
}

fn branches_of(es: &[Entry], rf: &mut Romfs, st: &State, path: &str) -> Result<BS<usize>, Fail> {
    if let Some((_, a)) = st.ainbs.get(path) {
        return Ok(waiting_branches(a));
    }
    if let Some(e) = es.iter().find(|e| e.name == path) {
        return Ok(waiting_branches(&Ainb::parse(&e.data)?));
    }
    let shared: Vec<Entry> = read_global(rf, st)?;
    Ok(waiting_branches(&Ainb::parse(&find_entry(&shared, path)?.data)?))
}

fn add_counter(es: &[Entry], n: &Names, st: &mut State, at: usize, cooldown: i32) -> Result<(), Fail> {
    let file: String = st.resolve_and_wire_data(es, n, COUNTER, at)?;
    let (_, y): &mut (String, By) = st.bymls.get_mut(&file).ok_or(E::Format("Missing counter table"))?;
    if y.root.get("CounterDefine").is_none() {
        y.root.set("CounterDefine", Nd::Map(Vec::new()));
    }
    let table: &mut Nd = y.root.get_mut("CounterDefine").ok_or(E::Format("Missing counter list"))?;
    if table.get(WAIT_KEY).is_some() {
        return Err(Refusal::new(Kind::BadValue, format!("{} already has an arrow dodge", n.enemy)).at_change(at).at_card(CARD.id).into());
    }
    let frames: Nd = Nd::Map(vec![("Counter".to_string(), Nd::I32(cooldown.max(MIN_WAIT)))]);
    let setting: Nd = Nd::Map(vec![(WAIT_NUM.to_string(), frames)]);
    table.set(WAIT_KEY, Nd::Map(vec![("Setting".to_string(), setting)]));
    Ok(())
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let command: String = param_str(&CARD, values, "command", at)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at)?;
    let cooldown: i32 = param_s32(&CARD, values, "cooldown", at)?;
    let step: &Step = step_of(&command).ok_or_else(|| refuse(format!("no dodge action is named {command:?}")))?;
    let sensor: (String, String) = hurt_sensor(es, &n.base).ok_or_else(|| refuse("no body sensor feels the player's aim".to_string()))?;
    let mut fights: Vec<(String, BS<usize>)> = Vec::new();
    for path in fight_graphs(es, n, st) {
        let branches: BS<usize> = branches_of(es, rf, st, &path)?;
        if !branches.is_empty() {
            fights.push((path, branches));
        }
    }
    if fights.is_empty() {
        return Err(refuse("the fight graph has no moves between attacks to dodge from".to_string()).into());
    }
    let (root, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    if !st.ainbs.get(&root).is_some_and(|(_, a)| a.cmd_root(&command).is_some()) {
        return Err(refuse(format!("ActionRoot has no {command}")).into());
    }
    add_counter(es, n, st, at, cooldown)?;
    for (path, branches) in fights {
        let own: String = ensure_global_or_pack_ainb(es, rf, n, st, &path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing fight graph"))?;
        wire(a, &format!("{} arrow dodge", n.enemy), step, chance, &sensor, branches)?;
        st.repoint_ainb(es, n, &path, &own, &mut BS::new())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::super::Applied;
    use super::*;
    use crate::fight::recipe::{Change, Recipe, FORMAT_V2};

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        Romfs::open(&dir).ok()
    }

    fn pack(rf: &mut Romfs, actor: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap()
    }

    fn inline_recipe(enemy: &str, values: Vec<(String, J)>) -> Recipe {
        Recipe {
            format: FORMAT_V2,
            enemy: enemy.to_string(),
            base: enemy.to_string(),
            changes: vec![Change::Behavior { id: "arrow_dodge".to_string(), card: CARD.id.to_string(), values }],
            enhanced: Vec::new(),
            multiplayer: Vec::new(),
            inherit_base_layers: true,
            layout: None,
        }
    }

    #[test]
    fn feat_arrow_dodge_wires_aim_trigger_and_private_counter_on_wolfos() {
        assert_eq!(super::super::feints::verb_id("StepJump"), Some(31));
        let Some(mut rf) = romfs() else { return };
        for (enemy, command, verb, in_place) in [("Enemy_Wolfos", "StepJump", 31, true), ("Enemy_Wolfos_White", "BackFlip", 10, false)] {
            let es: Vec<Entry> = pack(&mut rf, enemy);
            let r: Recipe = inline_recipe(enemy, vec![("command".to_string(), J::from(command)), ("chance".to_string(), J::Int(60)), ("cooldown".to_string(), J::Int(180))]);
            let ap: Applied = crate::fight::apply::apply(&es, &r, &mut rf).unwrap();
            let fight_path: &String = ap.own.iter().find(|p| p.ends_with(".ainb") && p.contains("LandBattle")).unwrap();
            let a: Ainb = Ainb::parse(&find_entry(&ap.entries, fight_path).unwrap().data).unwrap();
            assert!(audit(&a).is_empty(), "{enemy}: {:?}", audit(&a));
            assert_eq!(a.find_els(AIMED_AT).len(), 1, "{enemy}");
            let aimed: usize = a.find_els(AIMED_AT)[0];
            assert_eq!((a.in_str(aimed, "SensorControllerName"), a.in_str(aimed, "SensorBodyName")), (Some("Tgt"), Some("Upper")), "{enemy}");
            assert_eq!(waiting_branches(&a).len(), 1, "{enemy}");
            let gate: usize = *waiting_branches(&a).iter().next().unwrap();
            assert_eq!(a.el_name(gate), TRIGGER, "{enemy}");
            let invokes: Vec<usize> = a.find_els(INVOKE).into_iter().filter(|&i| a.in_s32(i, "ActionVerb") == Some(verb)).collect();
            assert!(!invokes.is_empty(), "{enemy}");
            assert!(invokes.iter().any(|&i| (a.input(BOOL, a.find_in(i, BOOL, "NotUseMoveControlSequence").unwrap()).unwrap().val[0] != 0) == in_place), "{enemy}");
            let counter_path: &String = ap.own.iter().find(|p| p.contains("GeneralCounter")).unwrap();
            let counters: By = By::parse(&find_entry(&ap.entries, counter_path).unwrap().data).unwrap();
            let wait: &Nd = counters.root.get("CounterDefine").and_then(|c| c.get(WAIT_KEY)).unwrap();
            assert_eq!(wait.get("Setting").and_then(|s| s.get(WAIT_NUM)).and_then(|d| d.get("Counter")), Some(&Nd::I32(180)), "{enemy}");
        }
    }

    #[test]
    fn feat_arrow_dodge_refuses_bad_values_and_duplicates_and_clamps_cooldown() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, "Enemy_Wolfos");
        for (key, v, why) in [
            ("command", J::from("Teleport"), "Teleport"),
            ("chance", J::Int(0), "1 to 100"),
            ("chance", J::Int(101), "1 to 100"),
            ("cooldown", J::Int(-1), "0 to 600"),
            ("cooldown", J::Int(601), "0 to 600"),
        ] {
            let r: Recipe = inline_recipe("Enemy_Wolfos", vec![(key.to_string(), v)]);
            let Err(Fail::Refused(refusal)) = crate::fight::apply::apply(&es, &r, &mut rf) else { panic!("{key} was not refused") };
            assert!(refusal.text.contains(why), "{key}: {}", refusal.text);
            assert_eq!((refusal.kind, refusal.change, refusal.card.as_deref()), (Kind::BadValue, Some(0), Some(CARD.id)), "{key}");
        }
        for (asked, want) in [(0, MIN_WAIT), (600, 600)] {
            let r: Recipe = inline_recipe("Enemy_Wolfos", vec![("cooldown".to_string(), J::Int(asked))]);
            let ap: Applied = crate::fight::apply::apply(&es, &r, &mut rf).unwrap();
            let counter_path: &String = ap.own.iter().find(|p| p.contains("GeneralCounter")).unwrap();
            let counters: By = By::parse(&find_entry(&ap.entries, counter_path).unwrap().data).unwrap();
            let set: &Nd = counters.root.get("CounterDefine").and_then(|c| c.get(WAIT_KEY)).and_then(|c| c.get("Setting")).unwrap();
            assert_eq!(set.get(WAIT_NUM).and_then(|d| d.get("Counter")), Some(&Nd::I32(want)));
        }
        let mut twice: Recipe = inline_recipe("Enemy_Wolfos", Vec::new());
        twice.changes.push(Change::Behavior { id: "second".to_string(), card: CARD.id.to_string(), values: Vec::new() });
        let e: String = crate::fight::apply::apply(&es, &twice, &mut rf).err().unwrap().to_string();
        assert!(e.contains("already has an arrow dodge"), "{e}");
    }

    #[test]
    fn feat_arrow_dodge_fits_other_enemies_or_says_why_not() {
        let Some(mut rf) = romfs() else { return };
        let mut fits: Vec<String> = Vec::new();
        for enemy in ["Enemy_Dinolfos", "Enemy_Lizalfos", "Enemy_Stalfos", "Enemy_Gerudo_Fighter", "Enemy_Moblin", "Enemy_SkullKid", "Enemy_Keese", "Enemy_Dekubaba"] {
            if !rf.has(&pk::pack_of(enemy)).unwrap_or(false) {
                continue;
            }
            let es: Vec<Entry> = pack(&mut rf, enemy);
            for command in ["StepJump", "BackFlip", "BackStep"] {
                let r: Recipe = inline_recipe(enemy, vec![("command".to_string(), J::from(command))]);
                match crate::fight::apply::apply(&es, &r, &mut rf) {
                    Ok(ap) => {
                        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
                            let a: Ainb = Ainb::parse(&e.data).unwrap();
                            assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
                        }
                        fits.push(format!("{enemy} {command}"));
                    }
                    Err(Fail::Refused(_)) => {}
                    Err(e) => panic!("{enemy} {command}: {e}"),
                }
            }
        }
        assert!(!fits.is_empty());
    }
}
