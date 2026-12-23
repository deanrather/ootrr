use super::*;
use crate::difficulty::enhance_enemies::feint::{self as ft, graph::Tuning as Tune};

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "feint",
    name: "Attack feint",
    summary: "Delay a swing during its wind-up. Each supported opening gets its own roll.",
    params: &[
        ParamDef { key: "chance", title: "Feint chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(ft::PCT), tried: Tried::No, choices: &[], note: "0 to 100 per opening." },
        ParamDef { key: "hold", title: "Minimum delay", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(ft::HOLD_BASE), tried: Tried::No, choices: &[], note: "1 to 60 frames." },
        ParamDef { key: "extra", title: "Extra random delay", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(ft::HOLD_EXTRA), tried: Tried::No, choices: &[], note: "0 to 60 frames." },
        ParamDef { key: "reaction", title: "Reaction chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(ft::REACT_PCT), tried: Tried::No, choices: &[], note: "0 to 100 when Link swings during a feint. Only affects attacks with a counter." },
    ],
    heap_extra: 0x18000,
};

pub(crate) fn targets(es: &[Entry]) -> Vec<&'static ft::Target> {
    let mut targets: Vec<&ft::Target> = Vec::new();
    for e in es.iter().filter(|e| e.name.ends_with(".action.root.ainb")) {
        for t in &ft::TARGETS {
            if hook::has(&e.data, stem(t.graph)) && !targets.iter().any(|x| x.graph == t.graph) {
                targets.push(t);
            }
        }
    }
    targets
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: &str| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let read = |key| param_s32(&CARD, values, key, at);
    let t: Tune = Tune { chance: read("chance")?, reaction: read("reaction")?, hold: read("hold")?, extra: read("extra")? };
    if !(0..=100).contains(&t.chance) || !(0..=100).contains(&t.reaction) || !(1..=60).contains(&t.hold) || !(0..=60).contains(&t.extra) {
        return Err(refuse("Use 0 to 100 percent, 1 to 60 frames of delay and 0 to 60 extra frames").into());
    }
    let attacks: Vec<&ft::Target> = targets(es);
    if attacks.is_empty() {
        return Err(refuse("No supported attack to feint").into());
    }
    for target in attacks {
        let path: &str = target.graph;
        let dst: String = ensure_global_or_pack_ainb(es, rf, n, st, path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(path).ok_or(E::Format("Missing feint graph"))?;
        if ft::taken(a) {
            let original: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&n.base))?)?;
            let raw: &[u8] = &find_entry(&original, path)?.data;
            if ft::patch(raw, &target.shape, ft::Hold::Sway, target.kind)? != a.write()? {
                return Err(refuse("Another edit changed the shared feint").into());
            }
            *a = Ainb::parse(raw)?;
        }
        ft::graph::build(a, &target.shape, ft::Hold::Sway, target.kind, Some(t))?;
        st.repoint_ainb(es, n, path, &dst, &mut BS::new())?;
    }
    Ok(())
}
