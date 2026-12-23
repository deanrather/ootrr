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
        ParamDef { key: "gap", title: "Between actions", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(6), tried: Tried::No, choices: &[], note: "0 to 30 frames after each action except the last." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "12 to 120 extra frames after the last action." },
    ],
    heap_extra: 0,
};

pub(super) fn apply(es: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_change(at).at_card(CARD.id);
    let name: String = param_str(&CARD, values, "move", at)?;
    let m: &Chain = MOVES.iter().find(|m| m.name == name).ok_or_else(|| refuse(format!("Unknown attack chain: {name}")))?;
    if !m.fits(&n.base) {
        return Err(refuse(format!("{name} does not fit {}", n.base)).into());
    }
    let gap: i32 = param_s32(&CARD, values, "gap", at)?;
    let recovery: i32 = param_s32(&CARD, values, "recovery", at)?;
    if !(0..=30).contains(&gap) || !(12..=120).contains(&recovery) {
        return Err(refuse("Use 0 to 30 frames between actions and 12 to 120 for the opening".into()).into());
    }
    let path: String = resolve_graph(es, n, &Graph::ActionRoot)?;
    let original: Ainb = Ainb::parse(&find_entry(es, &path)?.data)?;
    let dst: String = st.ensure_ainb(es, n, &path)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing attack graph"))?;
    let root = |cmd: &str| original.cmd_root(cmd).ok_or_else(|| refuse(format!("{} has no {cmd} action", n.base)));
    if a.cmd_root(m.trigger) != Some(root(m.trigger)?) {
        return Err(refuse(format!("{} already has a different sequence", m.trigger)).into());
    }
    let mut steps: Vec<usize> = Vec::new();
    for (i, cmd) in m.steps.iter().enumerate() {
        if i > 0 && gap > 0 {
            steps.push(hook::counter_node(a, &format!("{name} gap {i}"), gap as f32)?);
        }
        steps.push(root(cmd)?);
    }
    steps.push(hook::counter_node(a, &format!("{name} opening"), recovery as f32)?);
    let entry: usize = hook::sequence(a, &name, &steps)?;
    crate::ainb::graft::set_command(a, m.trigger, entry)?;
    st.repoint_ainb(es, n, &path, &dst, &mut BS::new())
}
