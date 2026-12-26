use super::feints::{counter, timed};
use super::*;
use crate::ainb::graft::{set_command, valid_command_name};

const MIN_FRAMES: i32 = 12;
const MAX_FRAMES: i32 = 600;
const MAX_RANDOM: i32 = 300;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "action_cap",
    name: "Action Cap",
    summary: "End an ActionRoot command after a bounded frame count so an endless action returns to LandBattle and re-rolls enhanced moves.",
    params: &[
        ParamDef { key: "command", title: "Action command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "ActionRoot command to cap (for example BasicAttack)." },
        ParamDef { key: "frames", title: "Cap length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(150), tried: Tried::No, choices: &[], note: "12 to 600 frames before the command ends." },
        ParamDef { key: "random_frames", title: "Extra random frames", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 300 random extra frames added to the cap." },
    ],
    heap_extra: 0x4000,
};

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", CARD.id)).at_change(at).at_card(CARD.id);
    let command: String = param_str(&CARD, values, "command", at)?;
    let frames: i32 = param_s32(&CARD, values, "frames", at)?;
    let random_frames: i32 = param_s32(&CARD, values, "random_frames", at)?;
    if command.is_empty() || command.len() > 64 || !valid_command_name(&command) {
        return Err(refuse(format!("invalid or missing command {command:?}")).into());
    }
    if !(MIN_FRAMES..=MAX_FRAMES).contains(&frames) {
        return Err(refuse(format!("use {MIN_FRAMES} to {MAX_FRAMES} frames")).into());
    }
    if !(0..=MAX_RANDOM).contains(&random_frames) {
        return Err(refuse(format!("use 0 to {MAX_RANDOM} for random_frames")).into());
    }
    let (root_path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&root_path).ok_or(E::Format("action_cap: missing ActionRoot"))?;
    let orig: usize = a.cmd_root(&command).ok_or_else(|| refuse(format!("command {command:?} not found in ActionRoot")))?;
    let seed: String = format!("{} action_cap {at} {command}", n.enemy);
    let timer_seed: String = format!("{seed} timer");
    let mut c: Spec = counter(&timer_seed, frames as f32);
    if random_frames > 0 {
        for p in &mut c.props {
            if p.1 == "RandomTimeMax" {
                p.2 = (random_frames as f32).to_le_bytes().to_vec();
            }
        }
    }
    let timer: usize = a.add_node(&c)?;
    let wrapped: usize = a.add_node(&timed(&format!("{seed} wrap"), &[timer, orig]))?;
    set_command(a, &command, wrapped)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Layers, Recipe};

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    #[test]
    fn feat_action_cap_wraps_bari_basic_attack_cleanly() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Bari")).unwrap()).unwrap();
        let text: &str = r#"{"format":2,"enemy":"Enemy_Bari","base":"Enemy_Bari","changes":[{"op":"behavior","id":"cap","card":"action_cap","values":{"command":"BasicAttack","frames":150,"random_frames":30}}]}"#;
        let r: Recipe = parse(text).unwrap();
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        let root_e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".action.root.ainb")).unwrap();
        let a: Ainb = Ainb::parse(&root_e.data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let cmd_root: usize = a.cmd_root("BasicAttack").unwrap();
        assert_eq!(a.el_type(cmd_root), crate::ainb::graft::SIMULTANEOUS);
    }

    #[test]
    fn feat_biri_and_bari_enhanced_recipes_audit_clean() {
        let Some(mut rf) = romfs() else { return };
        let layers: Layers = Layers::enhanced(true);
        for (enemy, raw) in [
            ("Enemy_Biri", include_str!("../../../../../../data/behaviors/Enemy_Biri.json")),
            ("Enemy_Bari", include_str!("../../../../../../data/behaviors/Enemy_Bari.json")),
        ] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            let r: Recipe = layers.resolve(&parse(raw).unwrap()).unwrap();
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            for e in &ap.entries {
                if e.name.ends_with(".ainb") {
                    let a: Ainb = Ainb::parse(&e.data).unwrap();
                    assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
                }
            }
        }
    }
}
