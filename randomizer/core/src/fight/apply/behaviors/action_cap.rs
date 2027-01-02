use super::feints::{container_paths, container_verb_invokes, counter, fight_graphs, matching_invokes, point_simple_rows, run_of, seq_graph_paths, simple_rows, timed, verb_id};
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

fn fed_graphs(es: &[Entry], st: &State, verb_hash: u32, base_var: &str) -> Result<Vec<(String, bool)>, Fail> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for asc in container_paths(es) {
        let e: &Entry = find_entry(es, &asc)?;
        if seq_graph_paths(std::slice::from_ref(e)).is_empty() {
            continue;
        }
        let y: By = match st.bymls.get(&asc) {
            Some((_, y)) => y.clone(),
            None => By::parse(&e.data)?,
        };
        let rows: Vec<(usize, String)> = simple_rows(&y, verb_hash, base_var);
        for (_, cur) in &rows {
            let tail: String = format!("/{}.ain", stem(cur));
            let users: usize = y
                .root
                .get("ActionSeqs")
                .and_then(Nd::as_arr)
                .into_iter()
                .flatten()
                .filter(|s| s.get("AinPath").and_then(Nd::as_str).is_some_and(|p| p.ends_with(&tail)))
                .count();
            let shared: bool = users > rows.iter().filter(|(_, p)| p == cur).count();
            let key: String = st.ainbs.iter().find(|(_, (np, _))| np == cur).map(|(k, _)| k.clone()).unwrap_or_else(|| cur.clone());
            match out.iter_mut().find(|(p, _)| *p == key) {
                Some((_, s)) => *s |= shared,
                None => out.push((key, shared)),
            }
        }
    }
    Ok(out)
}

fn peek_graph<T>(es: &[Entry], rf: &mut Romfs, st: &State, path: &str, pick: &dyn Fn(&Ainb) -> T) -> Result<T, Fail> {
    if let Some((_, a)) = st.ainbs.get(path) {
        return Ok(pick(a));
    }
    if let Some(e) = es.iter().find(|e| e.name == path) {
        return Ok(pick(&Ainb::parse(&e.data)?));
    }
    let global: Vec<Entry> = read_global(rf, st)?;
    Ok(pick(&Ainb::parse(&find_entry(&global, path)?.data)?))
}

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
    let fight: Vec<String> = fight_graphs(es, n, st);
    let verb_hash: u32 = murmur3_32(base_verb.as_bytes(), 0);
    let fed: Vec<(String, bool)> = fed_graphs(es, st, verb_hash, base_var)?;
    let mut paths: Vec<String> = fight.clone();
    paths.extend(fed.iter().map(|(p, _)| p.clone()).filter(|p| !fight.contains(p)));
    let mut patched: bool = false;
    for seq_path in paths {
        let row: Option<bool> = fed.iter().find(|(p, _)| *p == seq_path).map(|(_, shared)| *shared);
        let pick = |a: &Ainb| -> (Vec<usize>, Vec<usize>) {
            let own: Vec<usize> = if fight.contains(&seq_path) { matching_invokes(a, verb_num, base_var) } else { Vec::new() };
            let by_row: Vec<usize> = if row.is_some() { container_verb_invokes(a, base_var) } else { Vec::new() };
            let live = |v: Vec<usize>| -> Vec<usize> { v.into_iter().filter(|&i| !a.parents_of(i).is_empty()).collect() };
            (live(own), live(by_row))
        };
        let (mut invokes, by_row): (Vec<usize>, Vec<usize>) = peek_graph(es, rf, st, &seq_path, &pick)?;
        let split: bool = !by_row.is_empty() && row == Some(true);
        if split && (!invokes.is_empty() || st.ainbs.contains_key(&seq_path)) {
            return Err(Refusal::new(Kind::Graph, format!("{}: {seq_path} already serves another action, so {command} cannot loop in it", n.enemy)).into());
        }
        invokes.extend(by_row);
        if invokes.is_empty() {
            continue;
        }
        let seq_dst: String = ensure_global_or_pack_ainb(es, rf, n, st, &seq_path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&seq_path).ok_or(E::Format("action_cap: missing LandBattle graph"))?;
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
            if split {
                point_simple_rows(es, n, st, verb_hash, base_var, &seq_path, &seq_dst)?;
            } else {
                st.repoint_ainb(es, n, &seq_path, &seq_dst, &mut BS::new())?;
            }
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
    use crate::fight::recipe::{parse, Change, Recipe};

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

    #[test]
    fn feat_biri_and_bari_enhanced_recipes_audit_clean() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, raw) in [
            ("Enemy_Biri", include_str!("../../../../../../data/behaviors/Enemy_Biri.json")),
            ("Enemy_Bari", include_str!("../../../../../../data/behaviors/Enemy_Bari.json")),
        ] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            let r: Recipe = crate::fight::recipe::Layers::enhanced(true).resolve(&parse(raw).unwrap()).unwrap();
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
            }
        }
    }

    fn beats(a: &Ainb, command: &str, shot: &str) -> Vec<String> {
        let shot_root: usize = a.cmd_root(shot).unwrap();
        kids(a, a.cmd_root(command).unwrap())
            .into_iter()
            .map(|i| {
                if i == shot_root {
                    return "shot".to_string();
                }
                let parts: Vec<usize> = kids(a, i);
                if let Some(frames) = a.prop_f32(parts[0], "BaseFrameTime") {
                    let inner: Vec<usize> = kids(a, parts[1]);
                    return format!("{} {frames}", a.el_name(inner[0]));
                }
                let &[wait, stop, turn] = parts.as_slice() else { panic!("{command} {i} does not hold still") };
                let still: Vec<u8> = a.input(4, a.find_in(stop, 4, "Velocity").unwrap()).unwrap().val;
                let yaw: Vec<u8> = a.input(4, a.find_in(turn, 4, "AngularVelocity").unwrap()).unwrap().val;
                assert_eq!((a.el_name(stop), a.el_name(turn)), ("OneShotPhysicsSetLinearVelocity", "ExecutePhysicsCctSetAngularVelocityMps"));
                assert!(still.iter().chain(&yaw).all(|&b| b == 0), "{command} still moves");
                let &[timer, play] = kids(a, wait).as_slice() else { panic!("{command} {i} has no pose") };
                format!("hold {} {}", a.prop_str(play, "ASCommand").unwrap(), a.prop_f32(timer, "BaseFrameTime").unwrap())
            })
            .collect()
    }

    #[test]
    fn feat_peahat_family_extra_moves_hold_still_between_chases_and_keep_the_first_shot() {
        const RUN: &str = "Enemy_Peahat.action.Run.module";
        const DART: &str = "Enemy_Peahat_Larva_LandBattle.module";
        let (run, dart): (fn(u32) -> String, fn(u32) -> String) = (|n| format!("{RUN} {n}"), |n| format!("{DART} {n}"));
        let hold = |clip: &str, n: u32| -> String { format!("hold {clip} {n}") };
        let shot: String = "shot".to_string();
        let want: [(&str, &str, &str, usize, Vec<(&str, Vec<String>)>); 3] = [
            ("Enemy_Peahat", "Enemy_Peahat", "Run:SeedBarrage", 2, vec![("Run:RotorFeint", vec![run(36), hold("Hit", 48), run(110), hold("Fly", 60)])]),
            (
                "Enemy_Peahat_AircraftCarrier",
                "Enemy_Peahat",
                "Jump:SeedBarrage",
                1,
                vec![
                    ("Jump:TwinSeedBarrage", vec![shot.clone(), shot.clone(), hold("FlyAir", 60)]),
                    ("Jump:LarvaBluff", vec![hold("SpawnAir", 48), shot.clone(), hold("FlyAir", 36)]),
                ],
            ),
            (
                "Enemy_Peahat_Larva_Independent",
                "Enemy_Peahat_Larva",
                "BasicAttack:LarvaSeedShot",
                1,
                vec![
                    ("BasicAttack:DoubleDart", vec![dart(60), hold("Fly", 30), dart(60), hold("Fly", 54)]),
                    ("BasicAttack:DartAndShoot", vec![dart(48), hold("Fly", 12), shot, hold("Fly", 24)]),
                ],
            ),
        ];
        let Some(mut rf) = romfs() else { return };
        for (enemy, asb, first, shots, moves) in want {
            let raw: &str = crate::custom_enemies::IN_PLACE_RECIPES.iter().find(|(e, _)| *e == enemy).unwrap().1;
            let r: Recipe = crate::fight::recipe::Layers::enhanced(true).resolve(&parse(raw).unwrap()).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                let g: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&g).is_empty(), "{enemy} {}: {:?}", e.name, audit(&g));
            }
            let root_e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".action.root.ainb")).unwrap();
            let a: Ainb = Ainb::parse(&root_e.data).unwrap();
            assert_eq!(a.find_els("OneShotShooterShoot").len(), shots, "{enemy}");
            let verb: &str = first.split(':').next().unwrap();
            let mut reach: BS<usize> = BS::new();
            let mut todo: Vec<usize> = vec![a.cmd_root(verb).unwrap()];
            while let Some(i) = todo.pop() {
                if reach.insert(i) && a.el_type(i) == hook::SWITCH {
                    todo.extend(kids(&a, i));
                }
            }
            assert!(reach.contains(&a.cmd_root(first).unwrap()), "{enemy} never picks {first}");
            for (command, steps) in moves {
                assert!(reach.contains(&a.cmd_root(command).unwrap()), "{enemy} never picks {command}");
                assert_eq!(beats(&a, command, first), steps, "{command}");
            }
            if shots == 2 {
                assert!(reach.contains(&a.cmd_root("Run:SeedBarrageLongTell").unwrap()));
            }
            let clips: Vec<u8> = rf.read_zs(&format!("AS/{asb}.root.asb.zs")).unwrap();
            for card in &parse(raw).unwrap().enhanced {
                for key in ["charge_as", "spin_as", "spin_end_as", "lead_as", "gap_as", "recover_as"] {
                    let Some(clip) = card.get("values").and_then(|v| v.get(key)).and_then(J::as_str) else { continue };
                    assert!(crate::fight::cards::has_clip(&clips, clip), "{enemy} {key} {clip}");
                }
            }
        }
    }

    #[test]
    fn feat_peahat_family_recipes_apply_cleanly_and_keep_default_off_parity() {
        let off: crate::fight::recipe::Layers = crate::fight::recipe::Layers::enhanced(false);
        let on: crate::fight::recipe::Layers = crate::fight::recipe::Layers::enhanced(true);
        let shipped: [(&str, &str, f32, &str, f32); 3] = [
            ("Enemy_Peahat", "Run:SeedBarrage", 4.0 / 3.0, "RootsRotate", 2.0),
            ("Enemy_Peahat_Larva_Independent", "BasicAttack:LarvaSeedShot", 2.0, "RootsRotate", 2.0),
            ("Enemy_Peahat_AircraftCarrier", "Jump:SeedBarrage", 2.0, "Hit", 1.0),
        ];
        for (enemy, cmd, turns_per_sec, spin_as, spin_rate) in shipped {
            let raw: &str = crate::custom_enemies::IN_PLACE_RECIPES
                .iter()
                .find(|(e, _)| *e == enemy)
                .map(|(_, s)| *s)
                .expect("peahat family recipe registered");
            let mut recipe: Recipe = parse(raw).unwrap();
            recipe.enhanced.truncate(2);
            let cards: Vec<&str> = recipe.enhanced.iter().filter_map(|c| c.get("card").and_then(J::as_str)).collect();
            assert_eq!(cards, ["action_cap", "projectile_attack"], "{enemy}");
            let donors: usize = raw.matches("\"donor_projectile\"").count();
            assert_eq!(raw.matches("\"donor_projectile\": \"SkullKid_Bullet\"").count(), donors, "{enemy} only shoots spikes");
            let plain: Recipe = off.resolve(&recipe).unwrap();
            assert!(matches!(plain.changes.as_slice(), [Change::Behavior { card, .. }] if card == "perception_tuning"), "{enemy} default-off parity");
            let Some(mut rf) = romfs() else { continue };
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            let resolved: Recipe = on.resolve(&recipe).unwrap();
            let ap: Applied = apply_recipe(&es, &resolved, &mut rf).unwrap();
            let root_e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".action.root.ainb")).unwrap();
            let a: Ainb = Ainb::parse(&root_e.data).unwrap();
            assert!(audit(&a).is_empty(), "{enemy}: {:?}", audit(&a));
            assert!(a.cmd_root(cmd).is_some(), "{enemy} missing command {cmd}");
            let verb: &str = cmd.split(':').next().unwrap();
            for gone in ["StormDrop", "PollenBlaze", "LarvaEmberSpit"] {
                assert!(a.cmd_root(&format!("{verb}:{gone}")).is_none(), "{enemy} still has {gone}");
            }
            assert_eq!(a.find_els("OneShotShooterShoot").len(), 1, "{enemy}");
            assert_eq!(a.find_els("OneShotPhysicsSetLinearVelocity").len(), 1, "{enemy}");
            let yaw: Vec<f32> = a
                .find_els("ExecutePhysicsCctSetAngularVelocityMps")
                .into_iter()
                .map(|i| {
                    let val: Vec<u8> = a.input(4, a.find_in(i, 4, "AngularVelocity").unwrap()).unwrap().val.to_vec();
                    f32::from_le_bytes(val[4..8].try_into().unwrap())
                })
                .collect();
            assert_eq!(yaw.iter().filter(|&&v| v == 0.0).count(), 2, "{enemy}: {yaw:?}");
            let turning: Vec<f32> = yaw.iter().copied().filter(|&v| v != 0.0).collect();
            assert_eq!(turning.len(), 1, "{enemy}: {yaw:?}");
            assert!((turning[0] - std::f32::consts::TAU * turns_per_sec).abs() < 1e-3, "{enemy}: {yaw:?}");
            let mut plays: Vec<(&str, f32)> = a
                .find_els("OneShotASPlay")
                .into_iter()
                .filter(|&i| a.prop_str(i, "Partial") == Some("Leaf"))
                .filter_map(|i| Some((a.prop_str(i, "ASCommand")?, a.prop_f32(i, "PlayRate")?)))
                .filter(|(c, _)| ["Hit", "RootsRotate"].contains(c))
                .collect();
            plays.sort_by(|x, y| x.0.cmp(y.0).then(x.1.total_cmp(&y.1)));
            let mut want: Vec<(&str, f32)> = vec![(spin_as, spin_rate), ("RootsRotate", 1.0), ("RootsRotate", 1.0)];
            want.sort_by(|x, y| x.0.cmp(y.0).then(x.1.total_cmp(&y.1)));
            assert_eq!(plays, want, "{enemy}");
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                let g: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&g).is_empty(), "{enemy} {}: {:?}", e.name, audit(&g));
                assert!(!file(&e.name).starts_with("Simple"), "{enemy} ships {}", e.name);
            }
            if enemy == "Enemy_Peahat_Larva_Independent" {
                continue;
            }
            const SEQ: &str = "AI/Enemy_Peahat_LandBattle.actionseq.root.ainb";
            const SIMPLE: &str = "AI/Simple.actionseq.root.ainb";
            let bsa: String = refd_opt(&ap.entries, &pk::actor_file(enemy), "Components/BSARef").unwrap();
            let sched: String = refd_opt(&ap.entries, &bsa, "SchedulerParamPath").unwrap();
            let sched_by: By = By::parse(&find_entry(&ap.entries, &sched).unwrap().data).unwrap();
            let ascs: Vec<String> = sched_by
                .root
                .get("BrainVerbs")
                .and_then(Nd::as_arr)
                .unwrap()
                .iter()
                .filter_map(|v| v.get("ActionSeqContainer").and_then(Nd::as_str).and_then(crate::fight::apply::resolve_ref))
                .filter(|p| p.contains("LandBattle"))
                .collect();
            assert_eq!(ascs.len(), 1, "{enemy} {ascs:?}");
            assert!(ap.own.contains(&ascs[0]), "{enemy} {ascs:?}");
            let old_asc: &Entry = es.iter().find(|e| e.name.contains("ActionSeqContainer/") && e.name.contains("_LandBattle.")).unwrap();
            let old_seqs: Vec<String> = seq_graph_paths(std::slice::from_ref(old_asc));
            let new_seqs: Vec<String> = seq_graph_paths(std::slice::from_ref(find_entry(&ap.entries, &ascs[0]).unwrap()));
            assert!(old_seqs.iter().any(|p| p == SEQ), "{enemy} {old_seqs:?}");
            assert_eq!(old_seqs.iter().any(|p| p == SIMPLE), new_seqs.iter().any(|p| p == SIMPLE), "{enemy} {new_seqs:?}");
            assert_eq!(old_seqs.len(), new_seqs.len(), "{enemy}");
            let own_seqs: Vec<&String> = new_seqs.iter().filter(|p| ap.own.contains(p)).collect();
            assert_eq!(own_seqs.len(), 1, "{enemy} {new_seqs:?}");
            let lb: Ainb = Ainb::parse(&find_entry(&ap.entries, own_seqs[0]).unwrap().data).unwrap();
            let invokes: Vec<usize> = container_verb_invokes(&lb, "");
            assert_eq!(invokes.len(), 1, "{enemy}");
            let parents: Vec<(usize, usize)> = lb.parents_of(invokes[0]);
            assert_eq!(parents.len(), 1, "{enemy}");
            assert_eq!(lb.prop_bool(parents[0].0, "IsLoop"), Some(true), "{enemy}");
            assert_eq!(lb.prop_bool(parents[0].0, "IsUpdateNextInFrame"), Some(false), "{enemy}");
        }
    }
}
