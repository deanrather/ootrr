use super::feints::{counter, fight_graphs, matching_invokes, run_of, timed, verb_id};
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
        ParamDef { key: "loop_in_land_battle", title: "Loop verb in LandBattle", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Wrap LandBattle invokes of this command, with every enhanced move picked in its place, in a looping Sequential so each finished move rolls the next one and one-shot intros like Appear do not replay." },
    ],
    heap_extra: 0x4000,
};

fn kids(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(2).iter().map(|p| p.a as usize).collect()
}

fn is_variation_branch(a: &Ainb, root: usize, verb_num: i32, base_var: &str) -> bool {
    let mut seen: BS<usize> = BS::new();
    let mut todo: Vec<usize> = vec![root];
    let mut found: bool = false;
    while let Some(i) = todo.pop() {
        if !seen.insert(i) {
            continue;
        }
        if a.in_s32(i, "ActionVerb") == Some(verb_num) {
            if a.in_str(i, "ActionVerbVariation") == Some(base_var) {
                return false;
            }
            found = true;
        }
        todo.extend(kids(a, i));
    }
    found
}

fn dispatch_region(a: &Ainb, inv: usize, verb_num: i32, base_var: &str) -> BS<usize> {
    let mut region: BS<usize> = BS::from([inv]);
    let mut todo: Vec<usize> = vec![inv];
    while let Some(i) = todo.pop() {
        for (p, _) in a.parents_of(i) {
            let joins: bool = !region.contains(&p)
                && a.el_type(p) == hook::SWITCH
                && kids(a, p).into_iter().all(|k| region.contains(&k) || is_variation_branch(a, k, verb_num, base_var));
            if joins {
                region.insert(p);
                todo.extend(region.iter().copied());
            }
        }
    }
    region
}

fn loop_verb_in_land_battle(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, command: &str, seed: &str) -> Result<bool, Fail> {
    let (base_verb, base_var): (&str, &str) = command.split_once(':').unwrap_or((command, ""));
    let Some(verb_num) = verb_id(base_verb) else {
        return Ok(false);
    };
    let mut patched: bool = false;
    for seq_path in fight_graphs(es, n, st) {
        let seq_dst: String = ensure_global_or_pack_ainb(es, rf, n, st, &seq_path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&seq_path).ok_or(E::Format("action_cap: missing LandBattle graph"))?;
        let invokes: Vec<usize> = matching_invokes(a, verb_num, base_var);
        if invokes.is_empty() {
            continue;
        }
        let mut touched: bool = false;
        for (idx, inv) in invokes.into_iter().enumerate() {
            let region: BS<usize> = dispatch_region(a, inv, verb_num, base_var);
            let tops: Vec<(usize, Vec<(usize, usize)>)> = region
                .iter()
                .map(|&i| (i, a.parents_of(i).into_iter().filter(|(p, _)| !region.contains(p)).collect::<Vec<(usize, usize)>>()))
                .filter(|(_, parents)| !parents.is_empty())
                .collect();
            if tops.len() > 1 {
                return Err(E::Format("action_cap: the LandBattle dispatch tree has more than one entry").into());
            }
            for (top, parents) in tops {
                let loop_seed: String = format!("{seed} loop {idx}");
                let mut seq: Spec = run_of(&loop_seed, &[top], true);
                for p in &mut seq.props {
                    if p.1 == "IsUpdateNextInFrame" {
                        p.2 = hook::flag(false);
                    }
                }
                let loop_node: usize = a.add_node(&seq)?;
                for (parent, plug_idx) in parents {
                    a.params[parent].plugs[plug_idx].a = loop_node as u32;
                }
                touched = true;
            }
        }
        if touched {
            st.repoint_ainb(es, n, &seq_path, &seq_dst, &mut BS::new())?;
            patched = true;
        }
    }
    Ok(patched)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", CARD.id)).at_change(at).at_card(CARD.id);
    let command: String = param_str(&CARD, values, "command", at)?;
    let frames: i32 = param_s32(&CARD, values, "frames", at)?;
    let random_frames: i32 = param_s32(&CARD, values, "random_frames", at)?;
    let loop_lb: bool = param_bool(&CARD, values, "loop_in_land_battle", at)?;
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
    if loop_lb && !loop_verb_in_land_battle(es, rf, n, st, &command, &seed)? {
        return Err(refuse(format!("command {command:?} not found in LandBattle")).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Recipe};

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    #[test]
    fn feat_action_cap_wraps_bari_basic_attack_and_loops_land_battle_cleanly() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Bari")).unwrap()).unwrap();
        let text: &str = r#"{"format":2,"enemy":"Enemy_Bari","base":"Enemy_Bari","changes":[{"op":"behavior","id":"cap","card":"action_cap","values":{"command":"BasicAttack","frames":150,"random_frames":30,"loop_in_land_battle":true}}]}"#;
        let r: Recipe = parse(text).unwrap();
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        let root_e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".action.root.ainb")).unwrap();
        let a: Ainb = Ainb::parse(&root_e.data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let cmd_root: usize = a.cmd_root("BasicAttack").unwrap();
        assert_eq!(a.el_type(cmd_root), crate::ainb::graft::SIMULTANEOUS);
        let lb_e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".actionseq.root.ainb")).unwrap();
        let lb: Ainb = Ainb::parse(&lb_e.data).unwrap();
        assert!(audit(&lb).is_empty(), "{:?}", audit(&lb));
        let inv: usize = matching_invokes(&lb, 112, "")[0];
        let (loop_node, _): (usize, usize) = lb.parent_of(inv).unwrap();
        assert_eq!(lb.prop_bool(loop_node, "IsLoop"), Some(true));
        assert_eq!(lb.prop_bool(loop_node, "IsUpdateNextInFrame"), Some(false));
        assert_eq!(lb.parents_of(loop_node).len(), 2);
    }
}
