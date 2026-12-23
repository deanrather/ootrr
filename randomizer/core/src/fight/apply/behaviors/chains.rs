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
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional variation suffix (<trigger>:<variation>) so the vanilla attack stays in the move pool." },
        ParamDef { key: "chance", title: "Variation chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(100), tried: Tried::No, choices: &[], note: "0 to 100 chance to pick the variation when Variation name is set." },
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

pub(super) fn check_values(values: &[(String, J)]) -> Result<(), Refusal> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_card(CARD.id);
    let gap: i32 = read_s32_or(values, "gap", 6);
    let recovery: i32 = read_s32_or(values, "recovery", 36);
    let chance: i32 = read_s32_or(values, "chance", 100);
    if !(0..=30).contains(&gap) || !(12..=120).contains(&recovery) || !(0..=100).contains(&chance) {
        return Err(refuse("Use 0 to 30 frames between actions, 12 to 120 for the opening, and 0 to 100 for chance".into()));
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
    let variation: String = param_str(&CARD, values, "variation", at)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at)?;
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
    let path: String = resolve_graph(es, n, &Graph::ActionRoot)?;
    let original: Ainb = Ainb::parse(&find_entry(es, &path)?.data)?;
    let dst: String = st.ensure_ainb(es, n, &path)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing attack graph"))?;
    let root = |cmd: &str| original.cmd_root(cmd).ok_or_else(|| refuse(format!("{} has no {cmd} action", n.base)));
    if variation.is_empty() && a.cmd_root(&trigger) != Some(root(&trigger)?) {
        return Err(refuse(format!("{trigger} already has a different sequence")).into());
    }
    let mut steps: Vec<usize> = Vec::new();
    for (i, cmd) in step_cmds.iter().enumerate() {
        if i > 0 && gap > 0 {
            steps.push(hook::counter_node(a, &format!("{label} gap {i}"), gap as f32)?);
        }
        steps.push(root(cmd)?);
    }
    steps.push(hook::counter_node(a, &format!("{label} opening"), recovery as f32)?);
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
        let specs: Vec<(String, i32, f32)> = vec![(variation.clone(), 0, 1.0)];
        if !super::feints::patch_dispatch(es, n, st, &trigger, &variation, &specs, chance)? {
            return Err(refuse(format!("LandBattle has no {trigger} invoke or ActionVerbContainerSelector entry")).into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::recipe::{check, parse, Recipe};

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
}
