use super::feints;
use super::*;

const F32: usize = 2;
const ROT_AXIS: &str = "QueryPhysicsCctCalcDirAxisRotateToTarget";
const ROT_PLAIN: &str = "QueryPhysicsCctCalcDirRotateToTarget";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "turn_tuning",
    name: "Turn rate and quick-turn",
    summary: "Scale an enemy's base turn speed across Turn, Walk, and BasicAttack, and optionally give Turn a chance to snap into Turn:Quick.",
    params: &[
        ParamDef { key: "scale", title: "Turn rate scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.5), tried: Tried::No, choices: &[], note: "0.5 to 4.0 multiplier on base turn angular speed and lerp ratio." },
        ParamDef { key: "quick_chance", title: "Quick-turn chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 100 chance for Turn to dispatch to Turn:Quick." },
        ParamDef { key: "quick_speed", title: "Quick-turn angular speed", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(9.0), tried: Tried::No, choices: &[], note: "1.0 to 20.0 rad/s angular speed for Turn:Quick." },
        ParamDef { key: "quick_lerp", title: "Quick-turn lerp ratio", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.85), tried: Tried::No, choices: &[], note: "0.1 to 1.0 lerp ratio for Turn:Quick." },
    ],
    heap_extra: 0x2000,
};

pub(super) fn check_values(values: &[(String, J)]) -> Result<(), Refusal> {
    let num = |key: &str, default: f64| -> f64 {
        match raw_val(values, key) {
            Some(J::Int(i)) => *i as f64,
            Some(J::Num(f)) => *f,
            _ => default,
        }
    };
    let ranges: [(&str, f64, f64, f64); 4] = [
        ("scale", 1.5, 0.5, 4.0),
        ("quick_chance", 0.0, 0.0, 100.0),
        ("quick_speed", 9.0, 1.0, 20.0),
        ("quick_lerp", 0.85, 0.1, 1.0),
    ];
    for (key, default, lo, hi) in ranges {
        if !(lo..=hi).contains(&num(key, default)) {
            return Err(Refusal::new(Kind::BadValue, format!("Use {lo} to {hi} for {key}")).at_card(CARD.id));
        }
    }
    Ok(())
}

fn read_in_f32(a: &Ainb, i: usize, name: &str) -> Option<f32> {
    let g: usize = a.find_in(i, F32, name)?;
    let x: crate::ainb::Input = a.input(F32, g)?;
    Some(f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]))
}

fn scale_rotate_nodes(a: &mut Ainb, scale: f32) -> Res<usize> {
    let mut touched: usize = 0;
    for cls in [ROT_AXIS, ROT_PLAIN] {
        for i in a.find_els(cls) {
            if let Some(sp) = read_in_f32(a, i, "RotateAngularSpeed") {
                a.force_f32(i, "RotateAngularSpeed", sp * scale)?;
                touched += 1;
            }
            if let Some(lr) = read_in_f32(a, i, "RotateBaseLerpRate") {
                a.force_f32(i, "RotateBaseLerpRate", (lr * scale).min(0.95))?;
            }
        }
    }
    Ok(touched)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_change(at).at_card(CARD.id);
    let scale: f32 = param_f32(&CARD, values, "scale", at)?;
    let quick_chance: i32 = param_s32(&CARD, values, "quick_chance", at)?;
    let quick_speed: f32 = param_f32(&CARD, values, "quick_speed", at)?;
    let quick_lerp: f32 = param_f32(&CARD, values, "quick_lerp", at)?;
    let (root, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&root).ok_or(E::Format("turn_tuning: action root missing"))?;
    let turn_root: usize = a.cmd_root("Turn").ok_or_else(|| refuse(format!("{} has no Turn command", n.base)))?;
    if let Some(sp) = a.prop_f32(turn_root, "RotateAngularSpeedRad") {
        a.set_prop_f32(turn_root, "RotateAngularSpeedRad", sp * scale)?;
    }
    if let Some(lr) = a.prop_f32(turn_root, "RotateLerpRatio") {
        a.set_prop_f32(turn_root, "RotateLerpRatio", (lr * scale).min(0.95))?;
    }
    if quick_chance > 0 {
        let quick_root: usize = a.cmd_root("Turn:Quick").ok_or_else(|| refuse(format!("{} has no Turn:Quick command", n.base)))?;
        if a.prop_f32(quick_root, "RotateAngularSpeedRad").is_some() {
            a.set_prop_f32(quick_root, "RotateAngularSpeedRad", quick_speed)?;
        }
        if a.prop_f32(quick_root, "RotateLerpRatio").is_some() {
            a.set_prop_f32(quick_root, "RotateLerpRatio", quick_lerp.min(1.0))?;
        }
        feints::dispatch_in_root(a, "Turn", &format!("{} quick turn", n.enemy), &[quick_root], quick_chance, None)?;
    }
    if (scale - 1.0).abs() > 1e-4 {
        let mods: Vec<String> = es
            .iter()
            .filter(|e| e.name.starts_with("AI/") && (e.name.contains(".action.Walk.") || e.name.contains(".action.BasicAttack.")) && e.name.ends_with(".ainb"))
            .map(|e| e.name.clone())
            .collect();
        for old_path in mods {
            let new_path: String = ensure_global_or_pack_ainb(es, rf, n, st, &old_path, CARD.id)?;
            let (_, m): &mut (String, Ainb) = st.ainbs.get_mut(&old_path).ok_or(E::Format("turn_tuning: module missing"))?;
            let n_touched: usize = scale_rotate_nodes(m, scale)?;
            if n_touched > 0 {
                st.repoint_ainb(es, n, &old_path, &new_path, &mut BS::new())?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_turn_tuning_refuses_out_of_range_values() {
        for (key, bad) in [
            ("scale", J::Num(0.2)),
            ("scale", J::Num(5.0)),
            ("quick_chance", J::Int(101)),
            ("quick_speed", J::Num(0.5)),
            ("quick_lerp", J::Num(1.5)),
        ] {
            let values: Vec<(String, J)> = vec![(key.to_string(), bad)];
            assert_eq!(check_card(CARD.id, &values).unwrap_err().kind, Kind::BadValue, "{key}");
        }
        check_card(CARD.id, &[]).unwrap();
    }
}
