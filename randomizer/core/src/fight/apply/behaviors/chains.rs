use super::*;
use crate::fight::recipe::{Change as Op, Recipe as R};

struct Chain {
    name: &'static str,
    bases: &'static [&'static str],
    trigger: &'static str,
    steps: &'static [&'static str],
}

const KNIGHTS: &[&str] = &["IronKnuckle_Black", "IronKnuckle_Silver", "IronKnuckle_White"];
const WOLVES: &[&str] = &["Wolfos", "Wolfos_White"];
const LIZARDS: &[&str] = &["Lizalfos", "MiddleBoss_Lizalfos", "Dinolfos"];
const GERUDO: &[&str] = &["MiddleBoss_GerudoThief"];
const SHADOW: &[&str] = &["MiddleBoss_DarkLink"];
const GANON: &[&str] = &["DungeonBoss_Ganon"];
const WITCH: &[&str] = &["DungeonBoss_Twinrova"];

macro_rules! chains {
    ($($name:literal, $bases:expr, $trigger:literal => [$($step:literal),+];)+) => {
        const MOVES: &[Chain] = &[$(Chain { name: $name, bases: $bases, trigger: $trigger, steps: &[$($step),+] }),+];
        const CHOICES: &[ParamDefault] = &[$(ParamDefault::Str($name)),+];
    };
}

chains! {
    "Any: opening after basic attack", &[], "BasicAttack" => ["BasicAttack"];
    "Biri: leap then shock", &["Biri"], "BasicAttack" => ["Jump", "BasicAttack"];
    "Dark Link: cut and fade", SHADOW, "BasicAttack" => ["BasicAttack", "BackFlip"];
    "Dark Link: left hook", SHADOW, "BasicAttack" => ["SideStep:Left", "BasicAttack"];
    "Dark Link: rolling jump cut", SHADOW, "JumpAttack" => ["Rolling", "JumpAttack"];
    "Dinolfos: cross behind the rush", &["Dinolfos"], "RushAttack" => ["RushAttack", "SideStep:Left", "BasicAttack:Fast"];
    "Dinolfos: retreat into rush", &["Dinolfos"], "RushAttack" => ["BackStep", "RushAttack"];
    "Dinolfos: right flank", &["Dinolfos"], "BasicAttack" => ["SideStep:Right", "BasicAttack"];
    "Dodongo: flame then tail", &["Dodongo"], "BasicAttack" => ["BasicAttack", "SpinAttack"];
    "Dodongo: tail then flame", &["Dodongo"], "SpinAttack" => ["SpinAttack", "BasicAttack"];
    "Ganon: bellow then leap", GANON, "JumpAttack" => ["GetAngry", "JumpAttack"];
    "Ganon: returning blade", GANON, "BasicAttack" => ["BasicAttack", "BasicAttack:CutBack"];
    "Ganon: spin after rush", GANON, "RushAttack" => ["RushAttack", "SpinAttack"];
    "Gerudo: backstep into leap", GERUDO, "JumpAttack" => ["BackStep", "JumpAttack"];
    "Gerudo: cut and vault away", GERUDO, "BasicAttack" => ["BasicAttack", "BackFlip"];
    "Gerudo: rolling flank", GERUDO, "BasicAttack:Side" => ["Rolling", "BasicAttack:Side"];
    "Iron Knuckle: dodge into cleave", KNIGHTS, "DodgeAttack" => ["DodgeAttack", "LargeAttack"];
    "Iron Knuckle: heavy finish", KNIGHTS, "BasicAttack" => ["BasicAttack", "LargeAttack"];
    "Lizalfos or Dinolfos: echo cut", LIZARDS, "BasicAttack" => ["BasicAttack", "BasicAttack:Fast"];
    "Lizalfos or Dinolfos: warning cry", LIZARDS, "BasicAttack:Fast" => ["Uproar", "BasicAttack:Fast"];
    "Moblin: shiver before charging", &["Moblin"], "RushAttack" => ["DodgeAttack", "RushAttack"];
    "Shell Blade: bait and expose", &["ShellBlade"], "BasicAttack" => ["Provoke", "BasicAttack", "GetAngry"];
    "Skull Kid: split volley", &["SkullKid"], "BasicAttack:once" => ["BasicAttack:once", "SideStep", "BasicAttack:twice"];
    "Skull Kid: vault before triple shot", &["SkullKid"], "BasicAttack:thrice" => ["BackFlip", "BasicAttack:thrice"];
    "Twinrova: fire into ice", WITCH, "RangedAttack:Fire" => ["RangedAttack:Fire", "RangedAttack:Ice"];
    "Twinrova: taunt before ice feint", WITCH, "RangedAttack:1FeintIce" => ["Provoke", "RangedAttack:1FeintIce"];
    "Volvagia: rocks then flame", &["DungeonBoss_Volvagia"], "HoverBasicAttack" => ["HoverBasicAttack", "HoverRangedAttack"];
    "Wolfos: howl then pounce", WOLVES, "BasicAttack" => ["Provoke", "BasicAttack"];
    "Wolfos: leap behind and strike", WOLVES, "BasicAttack" => ["Jump:ToBehind", "BasicAttack"];
    "Wolfos: slash and disengage", WOLVES, "BasicAttack" => ["BasicAttack", "BackFlip"];
}

pub const MAX_CHAIN_FRAMES: i32 = 480;
const EST_STEP_FRAMES: i32 = 90;

pub fn estimate_frames(step_count: usize, gap: i32, recovery: i32) -> i32 {
    let n: i32 = i32::try_from(step_count).unwrap_or(i32::MAX);
    let gaps: i32 = n.saturating_sub(1).saturating_mul(gap);
    n.saturating_mul(EST_STEP_FRAMES).saturating_add(gaps).saturating_add(recovery)
}

impl Chain {
    fn fits(&self, base: &str) -> bool {
        self.bases.is_empty() || self.bases.contains(&base.trim_start_matches("Enemy_"))
    }
}

pub(crate) fn available(es: &[Entry], r: &R, editing: Option<&str>) -> Vec<J> {
    let Ok(n): Result<Names, Fail> = Names::of(es, r) else { return Vec::new() };
    let Some(path): Option<String> = n.root else { return Vec::new() };
    let Ok(e): Result<&Entry, Fail> = find_entry(es, &path) else { return Vec::new() };
    let Ok(a): Res<Ainb> = Ainb::parse(&e.data) else { return Vec::new() };
    let taken: BS<&str> = r.changes.iter().filter_map(|op| {
        let Op::Behavior { id, card, values }: &Op = op else { return None };
        if card != CARD.id || Some(id.as_str()) == editing {
            return None;
        }
        if let Some(J::Str(t)) = raw_val(values, "trigger")
            && !t.is_empty()
        {
            return Some(t.as_str());
        }
        let name: &str = match raw_val(values, "move") {
            Some(J::Str(s)) => s,
            _ => MOVES[0].name,
        };
        MOVES.iter().find(|m| m.name == name).map(|m| m.trigger)
    }).collect();
    MOVES.iter().filter(|m| m.fits(&r.base) && !taken.contains(m.trigger) && m.steps.iter().all(|s| a.cmd_root(s).is_some()))
        .map(|m| J::from(m.name)).collect()
}

#[cfg(test)]
pub(super) fn cases() -> impl Iterator<Item = (&'static str, &'static str, &'static str, &'static [&'static str])> {
    MOVES.iter().flat_map(|m| {
        let bases: &[&str] = if m.bases.is_empty() { &["Stalchild"] } else { m.bases };
        bases.iter().map(move |&b| (m.name, b, m.trigger, m.steps))
    })
}

const BB_BOOL_DEFINE_HASH: u32 = 2_007_522_863;
const BB_TABLE_PREFIX: &str = "Component/Blackboard/BlackboardParamTable/";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "attack_chain",
    name: "Attack Chain",
    summary: "Choose a sequence for the base enemy. Its normal attack decision starts the move. Each sequence ends with a chance to retaliate.",
    params: &[
        ParamDef { key: "move", title: "Sequence", unit: Unit::Text, ty: Type::Str, default: CHOICES[0], tried: Tried::No, choices: CHOICES, note: "Use one sequence per attack. Any requires a basic attack." },
        ParamDef { key: "trigger", title: "Trigger action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Action command that starts a custom JSON chain." },
        ParamDef { key: "steps", title: "Chain steps", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "Ordered list of ActionRoot commands to run in sequence." },
        ParamDef { key: "gap", title: "Between actions", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(6), tried: Tried::No, choices: &[], note: "0 to 30 frames after each action except the last." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "12 to 120 extra frames after the last action." },
        ParamDef { key: "recover_as", title: "Opening AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional ASCommand played during the opening instead of holding the last pose (for example Wait)." },
        ParamDef { key: "rush_from", title: "Rush from frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to disable, or 1 to 300 frames into each non-last step before speeding up." },
        ParamDef { key: "rush_rate", title: "Rush rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "0.2 to 4.0 playback rate applied after Rush from on each non-last step." },
        ParamDef { key: "cut", title: "Step cut frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to disable, or 1 to 300 frames to cut each non-last step short." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional variation suffix (<trigger>:<variation>) so the vanilla attack stays in the move pool." },
        ParamDef { key: "chance", title: "Variation chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(100), tried: Tried::No, choices: &[], note: "0 to 100 chance to pick the variation when Variation name is set." },
        ParamDef { key: "weight_mult", title: "Conditional weight multiplier", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "0.1 to 5.0 multiplier on the cloned selector weight when Require blackboard bool is set." },
        ParamDef { key: "require_bool", title: "Require blackboard bool", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional BlackboardParamTable bool key required in the selector (for example HasArmor)." },
        ParamDef { key: "require_value", title: "Required bool value", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Required bool value when Require blackboard bool is set." },
    ],
    heap_extra: 0,
};

fn read_s32_or(values: &[(String, J)], key: &str, default: i32) -> i32 {
    match raw_val(values, key) {
        Some(J::Int(i)) => i32::try_from(*i).unwrap_or(i32::MAX),
        Some(J::Num(f)) if f.fract() == 0.0 && f.abs() < 2e9 => *f as i32,
        _ => default,
    }
}

fn read_f32_or(values: &[(String, J)], key: &str, default: f32) -> f32 {
    match raw_val(values, key) {
        Some(J::Num(f)) => *f as f32,
        Some(J::Int(i)) => *i as f32,
        _ => default,
    }
}

fn find_bb_bool_table(es: &[Entry], st: &State, key: &str) -> Option<String> {
    for e in es {
        if !e.name.starts_with(BB_TABLE_PREFIX) || !e.name.ends_with(".bgyml") {
            continue;
        }
        let Ok(by) = By::parse(&e.data) else {
            continue;
        };
        let has_key: bool = by
            .root
            .get("BlackboardParamBoolArray")
            .and_then(Nd::as_arr)
            .is_some_and(|arr| arr.iter().any(|item| item.get("BBKey").and_then(Nd::as_str) == Some(key)));
        if has_key {
            let path: &str = st.bymls.get(&e.name).map(|(dst, _)| dst.as_str()).unwrap_or(&e.name);
            return Some(pk::work(path));
        }
    }
    None
}

pub(super) fn check_values(values: &[(String, J)]) -> Result<(), Refusal> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_card(CARD.id);
    let gap: i32 = read_s32_or(values, "gap", 6);
    let recovery: i32 = read_s32_or(values, "recovery", 36);
    let chance: i32 = read_s32_or(values, "chance", 100);
    let rush_from: i32 = read_s32_or(values, "rush_from", 0);
    let rush_rate: f32 = read_f32_or(values, "rush_rate", 1.0);
    let weight_mult: f32 = read_f32_or(values, "weight_mult", 1.0);
    let cut: i32 = read_s32_or(values, "cut", 0);
    if !(0..=30).contains(&gap) || !(12..=120).contains(&recovery) || !(0..=100).contains(&chance) {
        return Err(refuse("Use 0 to 30 frames between actions, 12 to 120 for the opening, and 0 to 100 for chance".into()));
    }
    if !(0..=300).contains(&rush_from) || !(0..=300).contains(&cut) || !(0.2..=4.0).contains(&rush_rate) || !(0.1..=5.0).contains(&weight_mult) {
        return Err(refuse("Use 0 to 300 for rush_from and cut, 0.2 to 4.0 for rush_rate, and 0.1 to 5.0 for weight_mult".into()));
    }
    if cut > 0 && rush_from > 0 && rush_from >= cut {
        return Err(refuse("rush_from must be less than cut".into()));
    }
    let recover_as: &str = match raw_val(values, "recover_as") {
        Some(J::Str(s)) => s.as_str(),
        _ => "",
    };
    if !recover_as.is_empty() && (recover_as.len() > 64 || !recover_as.bytes().all(|b| b.is_ascii_graphic())) {
        return Err(refuse(format!("Invalid recover_as command {recover_as:?}")));
    }
    let require_bool: &str = match raw_val(values, "require_bool") {
        Some(J::Str(s)) => s.as_str(),
        _ => "",
    };
    let variation: &str = match raw_val(values, "variation") {
        Some(J::Str(s)) => s.as_str(),
        _ => "",
    };
    if !require_bool.is_empty() {
        if require_bool.len() > 64 || !require_bool.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refuse(format!("Invalid require_bool key {require_bool:?}")));
        }
        if variation.is_empty() {
            return Err(refuse("require_bool requires a non-empty variation name".into()));
        }
    }
    let trigger: &str = match raw_val(values, "trigger") {
        Some(J::Str(s)) => s.as_str(),
        _ => "",
    };
    let steps: Vec<&str> = match raw_val(values, "steps") {
        Some(J::Arr(xs)) => xs.iter().filter_map(J::as_str).collect(),
        _ => Vec::new(),
    };
    let step_count: usize = if !trigger.is_empty() || !steps.is_empty() {
        if trigger.is_empty() {
            return Err(refuse("attack_chain with steps requires a non-empty trigger".into()));
        }
        if steps.is_empty() || steps.iter().any(|s| s.is_empty()) {
            return Err(refuse("attack_chain with trigger requires a non-empty steps list".into()));
        }
        steps.len()
    } else {
        let name: &str = match raw_val(values, "move") {
            Some(J::Str(s)) => s.as_str(),
            _ => MOVES[0].name,
        };
        let Some(m) = MOVES.iter().find(|m| m.name == name) else {
            return Err(refuse(format!("Unknown attack chain: {name}")));
        };
        m.steps.len()
    };
    let total: i32 = estimate_frames(step_count, gap, recovery);
    if total > MAX_CHAIN_FRAMES {
        return Err(refuse(format!("attack_chain estimated {total} frames exceeds {MAX_CHAIN_FRAMES} frame (8 s) cap")));
    }
    Ok(())
}

pub(super) fn apply(es: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_change(at).at_card(CARD.id);
    check_values(values).map_err(|e| e.at_change(at))?;
    let gap: i32 = param_s32(&CARD, values, "gap", at)?;
    let recovery: i32 = param_s32(&CARD, values, "recovery", at)?;
    let recover_as: String = param_str(&CARD, values, "recover_as", at)?;
    let rush_from: i32 = param_s32(&CARD, values, "rush_from", at)?;
    let rush_rate: f32 = param_f32(&CARD, values, "rush_rate", at)?;
    let cut: i32 = param_s32(&CARD, values, "cut", at)?;
    let variation: String = param_str(&CARD, values, "variation", at)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at)?;
    let weight_mult: f32 = param_f32(&CARD, values, "weight_mult", at)?;
    let require_bool: String = param_str(&CARD, values, "require_bool", at)?;
    let require_value: bool = param_bool(&CARD, values, "require_value", at)?;
    let trigger_in: String = param_str(&CARD, values, "trigger", at)?;
    let steps_in: Vec<String> = param_str_list(&CARD, values, "steps", at)?;
    let (label, trigger, step_cmds): (String, String, Vec<String>) = if !trigger_in.is_empty() || !steps_in.is_empty() {
        (format!("chain:{trigger_in}:{variation}"), trigger_in, steps_in)
    } else {
        let name: String = param_str(&CARD, values, "move", at)?;
        let m: &Chain = MOVES.iter().find(|m| m.name == name).ok_or_else(|| refuse(format!("Unknown attack chain: {name}")))?;
        if !m.fits(&n.base) {
            return Err(refuse(format!("{name} does not fit {}", n.base)).into());
        }
        (name, m.trigger.to_string(), m.steps.iter().map(|s| (*s).to_string()).collect())
    };
    let cond: Option<Nd> = if require_bool.is_empty() {
        None
    } else {
        let bb_table: String = find_bb_bool_table(es, st, &require_bool)
            .ok_or_else(|| refuse(format!("{} has no BlackboardParamTable bool {require_bool}", n.base)))?;
        Some(Nd::Map(vec![
            ("$type".to_string(), Nd::Str("game__bsa__ActionVerbPickConditionBBBool".to_string())),
            ("BBCondition".to_string(), Nd::Bool(require_value)),
            ("BBName".to_string(), Nd::Str(require_bool.clone())),
            ("BlackboardParamTable".to_string(), Nd::Str(bb_table)),
            ("DefineNameHash".to_string(), Nd::U32(BB_BOOL_DEFINE_HASH)),
        ]))
    };
    let path: String = resolve_graph(es, n, &Graph::ActionRoot)?;
    let original: Ainb = Ainb::parse(&find_entry(es, &path)?.data)?;
    let dst: String = st.ensure_ainb(es, n, &path)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing attack graph"))?;
    let root = |cmd: &str| original.cmd_root(cmd).ok_or_else(|| refuse(format!("{} has no {cmd} action", n.base)));
    if variation.is_empty() && a.cmd_root(&trigger) != Some(root(&trigger)?) {
        return Err(refuse(format!("{trigger} already has a different sequence")).into());
    }
    let last_idx: usize = step_cmds.len().saturating_sub(1);
    let mut steps: Vec<usize> = Vec::new();
    for (i, cmd) in step_cmds.iter().enumerate() {
        if i > 0 && gap > 0 {
            steps.push(hook::counter_node(a, &format!("{label} gap {i}"), gap as f32)?);
        }
        let step_root: usize = root(cmd)?;
        if i < last_idx && (cut > 0 || rush_from > 0) {
            let mut kids: Vec<usize> = Vec::new();
            if cut > 0 {
                kids.push(a.add_node(&super::feints::counter(&format!("{label} step {i} cut"), cut as f32))?);
            }
            kids.push(step_root);
            if rush_from > 0 {
                let wait_rush: usize = a.add_node(&super::feints::counter(&format!("{label} step {i} rush wait"), rush_from as f32))?;
                let fast: usize = a.add_node(&super::feints::rate(&format!("{label} step {i} rush rate"), rush_rate))?;
                let rush_seq: usize = a.add_node(&super::feints::run_of(&format!("{label} step {i} rush"), &[wait_rush, fast], false))?;
                kids.push(rush_seq);
            }
            steps.push(a.add_node(&super::feints::timed(&format!("{label} step {i} timed"), &kids))?);
        } else {
            steps.push(step_root);
        }
    }
    if recover_as.is_empty() {
        steps.push(hook::counter_node(a, &format!("{label} opening"), recovery as f32)?);
    } else {
        let t: usize = a.add_node(&super::feints::counter(&format!("{label} opening timer"), recovery as f32))?;
        let cmd: u32 = a.pool.add(&recover_as);
        let empty: u32 = a.pool.add("");
        let mv: usize = a.add_node(&super::feints::build_play(&format!("{label} opening anim"), cmd, empty, false))?;
        steps.push(a.add_node(&super::feints::timed(&format!("{label} opening"), &[t, mv]))?);
    }
    let entry: usize = hook::sequence(a, &label, &steps)?;
    if variation.is_empty() {
        crate::ainb::graft::set_command(a, &trigger, entry)?;
        st.repoint_ainb(es, n, &path, &dst, &mut BS::new())
    } else {
        let full_cmd: String = format!("{trigger}:{variation}");
        if !crate::ainb::graft::valid_command_name(&full_cmd) || variation.contains(':') {
            return Err(refuse(format!("Invalid chain variation name {full_cmd:?}")).into());
        }
        if a.cmd_root(&full_cmd).is_some() {
            return Err(refuse(format!("{full_cmd} already exists in ActionRoot")).into());
        }
        crate::ainb::graft::add_command(a, &full_cmd, entry, &format!("{label} cmd"))?;
        st.repoint_ainb(es, n, &path, &dst, &mut BS::new())?;
        let specs: Vec<(String, i32, f32)> = vec![(variation.clone(), 0, if cond.is_some() { weight_mult } else { 1.0 })];
        if !super::feints::patch_dispatch(es, n, st, &trigger, &variation, &specs, chance, cond.as_ref())? {
            return Err(refuse(format!("LandBattle has no {trigger} invoke or ActionVerbContainerSelector entry")).into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{check, parse, Layers, Recipe};

    #[test]
    fn feat_dark_link_enhanced_moves_apply_cleanly_to_vanilla_and_clone() {
        let Some(dir): Option<std::path::PathBuf> = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from).filter(|p| p.is_dir()) else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_MiddleBoss_DarkLink")).unwrap()).unwrap();
        let layers: Layers = Layers::enhanced(true);
        for raw in [
            include_str!("../../../../../../data/behaviors/Enemy_MiddleBoss_DarkLink.json"),
            include_str!("../../../../../../data/behaviors/Enemy_C_DarkLink.json"),
        ] {
            let r: Recipe = layers.resolve(&parse(raw).unwrap()).unwrap();
            let enemy: &str = &r.enemy;
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
            let action: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
            let findings: Vec<String> = audit(&action);
            assert!(findings.is_empty(), "{enemy} action audit: {findings:?}");
            let selectors: Vec<By> = ap
                .entries
                .iter()
                .filter(|e| ap.own.contains(&e.name) && e.name.starts_with("Game/BSA/ActionVerbContainerSelector/"))
                .map(|e| By::parse(&e.data).unwrap())
                .collect();
            for (trigger, variation) in [("BasicAttack", "Spin"), ("Charge", "FlankLeap"), ("Rolling", "JumpCut"), ("BasicAttack", "Fade")] {
                let command: String = format!("{trigger}:{variation}");
                assert!(action.cmd_root(&command).is_some(), "{enemy} missing {command}");
                let hash: u32 = murmur3_32(trigger.as_bytes(), 0);
                let picked: bool = selectors
                    .iter()
                    .filter_map(|y| y.root.get("ActionVerbContainers").and_then(Nd::as_arr))
                    .flatten()
                    .filter_map(|c| c.get("ActionList").and_then(Nd::as_arr))
                    .flatten()
                    .any(|item| {
                        let verb: Option<u32> = match item.get("ActionVerb") {
                            Some(Nd::U32(v)) => Some(*v),
                            Some(Nd::I32(v)) => Some(*v as u32),
                            _ => None,
                        };
                        verb == Some(hash) && item.get("ActionVerbVariation").and_then(Nd::as_str) == Some(variation)
                    });
                assert!(picked, "{enemy} selectors never pick {command}");
            }
        }
    }

    #[test]
    fn feat_json_attack_chain_parses_and_checks_trigger_and_steps() {
        let raw: &str = r#"{
            "format": 2,
            "enemy": "Enemy_IronKnuckle_White",
            "base": "Enemy_IronKnuckle_White",
            "changes": [
                {
                    "op": "behavior",
                    "id": "combo",
                    "card": "attack_chain",
                    "values": {
                        "trigger": "BasicAttack",
                        "steps": ["BasicAttack", "LargeAttack"],
                        "gap": 6,
                        "recovery": 36
                    }
                }
            ]
        }"#;
        let r: Recipe = parse(raw).unwrap();
        check(&r).unwrap();
        assert!(estimate_frames(2, 6, 36) <= MAX_CHAIN_FRAMES);
    }

    #[test]
    fn feat_attack_chain_refuses_chains_over_480_frames() {
        let raw: &str = r#"{
            "format": 2,
            "enemy": "Enemy_IronKnuckle_White",
            "base": "Enemy_IronKnuckle_White",
            "changes": [
                {
                    "op": "behavior",
                    "id": "too_long",
                    "card": "attack_chain",
                    "values": {
                        "trigger": "BasicAttack",
                        "steps": ["BasicAttack", "LargeAttack", "BasicAttack", "LargeAttack", "BasicAttack", "LargeAttack"],
                        "gap": 6,
                        "recovery": 36
                    }
                }
            ]
        }"#;
        let r: Recipe = parse(raw).unwrap();
        let err: Refusal = check(&r).unwrap_err();
        assert_eq!(err.kind, Kind::BadValue);
        assert!(err.text.contains("480") && err.text.contains("8 s"), "{}", err.text);
    }

    #[test]
    fn feat_attack_chain_requires_both_trigger_and_steps_when_custom() {
        let only_steps: Vec<(String, J)> = vec![("steps".to_string(), J::Arr(vec![J::from("BasicAttack")]))];
        assert_eq!(check_values(&only_steps).unwrap_err().kind, Kind::BadValue);
        let only_trigger: Vec<(String, J)> = vec![("trigger".to_string(), J::from("BasicAttack"))];
        assert_eq!(check_values(&only_trigger).unwrap_err().kind, Kind::BadValue);
    }

    #[test]
    fn feat_attack_chain_validates_rush_cut_recover_and_require_bool() {
        let bad_order: Vec<(String, J)> = vec![
            ("rush_from".to_string(), J::Int(100)),
            ("cut".to_string(), J::Int(98)),
        ];
        assert_eq!(check_values(&bad_order).unwrap_err().kind, Kind::BadValue);
        let bad_rate: Vec<(String, J)> = vec![("rush_rate".to_string(), J::Num(5.0))];
        assert_eq!(check_values(&bad_rate).unwrap_err().kind, Kind::BadValue);
        let bad_recover: Vec<(String, J)> = vec![("recover_as".to_string(), J::from("Bad Space"))];
        assert_eq!(check_values(&bad_recover).unwrap_err().kind, Kind::BadValue);
        let bad_req: Vec<(String, J)> = vec![("require_bool".to_string(), J::from("HasArmor"))];
        assert_eq!(check_values(&bad_req).unwrap_err().kind, Kind::BadValue);
        let good: Vec<(String, J)> = vec![
            ("trigger".to_string(), J::from("BasicAttack")),
            ("steps".to_string(), J::Arr(vec![J::from("BasicAttack"), J::from("LargeAttack")])),
            ("variation".to_string(), J::from("Rage")),
            ("rush_from".to_string(), J::Int(115)),
            ("rush_rate".to_string(), J::Num(1.6)),
            ("cut".to_string(), J::Int(155)),
            ("recover_as".to_string(), J::from("Wait")),
            ("require_bool".to_string(), J::from("HasArmor")),
            ("require_value".to_string(), J::Bool(false)),
        ];
        check_values(&good).unwrap();
    }
}
