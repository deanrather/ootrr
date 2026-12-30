use super::super::{named, IN_PLACE_SUFFIX};
use super::*;
use crate::custom_enemies::kit::Graph as Kit;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "ride_moving_floor",
    name: "Ride Moving Floor",
    summary: "Keep the speed of a moving deck while in the air, stop sliding off its rim, and stop jumps from falling back to a spot that has moved on.",
    params: &[],
    heap_extra: 0x4000,
};

const DONOR_BRAIN: &str = "AI/Enemy_Stalfos.brain.root.ainb";
const FOLLOW: &str = "OneshotCctFollowSurfaceSetLinearKeepType";
const JUMPS: [&str; 2] = ["AI/Dinolfos.action.Jump.module.ainb", "AI/Lizalfos.action.Jump.module.ainb"];
const FALLBACK: &str = "IsFallbackToTargetPos";
const ENTER: &str = "Enter";
const KIDS: usize = 2;
const UPDATE: &str = "UpdateComponentParam";
const UNSTUCKER: &str = "GroundEdgeUnstucker";
const UNSTUCKER_TYPE: &str = "UnstuckerType";
const UNSTUCKER_CLASS: &str = "phive__CharacterUpdateGroundEdgeUnstuckerParam";
const CONTROLLERS: &str = "ControllerSetPath";
const CHARACTER: &str = "PathCharacterController";

fn bad(why: String) -> Fail {
    E::Msg(format!("{}: {why}", CARD.id)).into()
}

fn enter_slot(a: &Ainb) -> Option<(usize, usize)> {
    let root: usize = crate::ainb::root(a)?;
    let at: usize = a.params.get(root)?.group(KIDS).iter().position(|p| a.s(p.b) == ENTER)?;
    Some((root, at))
}

fn follow_deck(a: &mut Ainb, donor: &Ainb) -> Result<(), Fail> {
    if !a.find_els(FOLLOW).is_empty() {
        return Ok(());
    }
    let found: Vec<usize> = donor.find_els(FOLLOW);
    let [node] = found.as_slice() else {
        return Err(bad(format!("{DONOR_BRAIN} does not have one {FOLLOW}")));
    };
    let (root, at): (usize, usize) = enter_slot(a).ok_or_else(|| bad(format!("the brain has no {ENTER} plug")))?;
    let new: usize = *crate::ainb::graft::graft(a, donor, &[*node], CARD.id)?.first().ok_or(E::Format("ride_moving_floor: nothing was copied"))?;
    let old: usize = a.params[root].group(KIDS)[at].a as usize;
    let mut g: Kit = Kit::from_ainb(a.clone());
    let top: usize = if a.el_type(old) == SIM_TY {
        g.append_kid(old, new, "")?;
        old
    } else {
        g.parallel(CARD.id, 0, 0, &[old, new])?
    };
    *a = g.into_ainb();
    let base: usize = a.params[root].pl[KIDS][1] as usize;
    a.params[root].plugs[base + at].a = top as u32;
    let faults: Vec<String> = audit(a);
    if faults.is_empty() { Ok(()) } else { Err(bad(format!("the brain is broken: {}", faults.join(", ")))) }
}

fn child<'a>(n: &'a mut Nd, key: &str) -> Result<&'a mut Nd, Fail> {
    if n.get(key).is_none() {
        n.set(key, Nd::Map(Vec::new()));
    }
    n.get_mut(key).ok_or_else(|| bad(format!("{key} is not a map")))
}

fn stay_at_the_rim(base_pack: &[Entry], n: &Names, st: &mut State) -> Result<(), Fail> {
    let actor: String = pk::actor_file(&n.base);
    let Some(phys) = refd_opt(base_pack, &actor, &format!("Components/{PHYSICS_REF}")) else {
        return Ok(());
    };
    let Some(ctrl) = refd_opt(base_pack, &phys, CONTROLLERS) else {
        return Ok(());
    };
    let Some(cct) = refd_opt(base_pack, &ctrl, CHARACTER) else {
        return Ok(());
    };
    let who: String = if n.in_place { format!("{}{IN_PLACE_SUFFIX}", n.enemy) } else { n.enemy.clone() };
    let own = |p: &str| -> String { named(p, &n.base, &who) };
    let cct_new: String = st.ensure_byml(base_pack, &cct, own(&cct))?;
    let ctrl_new: String = st.ensure_byml(base_pack, &ctrl, own(&ctrl))?;
    let phys_new: String = st.ensure_byml(base_pack, &phys, own(&phys))?;
    if let Some((_, by)) = st.bymls.get_mut(&cct) {
        let u: &mut Nd = child(child(&mut by.root, UPDATE)?, UNSTUCKER)?;
        if u.get("$type").is_none() {
            u.set("$type", Nd::Str(UNSTUCKER_CLASS.to_string()));
        }
        u.set(UNSTUCKER_TYPE, Nd::U32(murmur3_32(b"None", 0)));
    }
    if let Some((_, by)) = st.bymls.get_mut(&ctrl) {
        by.root.set(CHARACTER, Nd::Str(pk::work(&cct_new)));
    }
    if let Some((_, by)) = st.bymls.get_mut(&phys) {
        by.root.set(CONTROLLERS, Nd::Str(pk::work(&ctrl_new)));
    }
    st.set_actor_ref(PHYSICS_REF, &phys_new);
    Ok(())
}

fn names_module(base_pack: &[Entry], st: &State, path: &str) -> Res<bool> {
    let want: &str = file(path);
    if st.ainbs.values().any(|(_, a)| files(a).contains(&want)) {
        return Ok(true);
    }
    for e in base_pack.iter().filter(|e| e.name.ends_with(".ainb")) {
        if files(&Ainb::parse(&e.data)?).contains(&want) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn land_on_deck(a: &mut Ainb, path: &str) -> Result<(), Fail> {
    let at: Vec<usize> = (0..a.els.len()).filter(|&i| a.prop_bool(i, FALLBACK).is_some()).collect();
    if at.is_empty() {
        return Err(bad(format!("{path} has no {FALLBACK}")));
    }
    for i in at {
        a.set_prop_bool(i, FALLBACK, false)?;
    }
    Ok(())
}

pub(super) fn apply(base_pack: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize) -> Result<(), Fail> {
    let global: Vec<Entry> = read_global(rf, st)?;
    let donor: Ainb = Ainb::parse(&find_entry(&global, DONOR_BRAIN)?.data)?;
    let (key, _): (String, String) = ensure_bsa_slot_ainb(base_pack, rf, n, st, "BrainAinPath", at, CARD.id)?;
    let (_, brain): &mut (String, Ainb) = st.ainbs.get_mut(&key).ok_or(E::Format("ride_moving_floor: brain graph missing"))?;
    follow_deck(brain, &donor)?;
    stay_at_the_rim(base_pack, n, st)?;
    for path in JUMPS {
        if !names_module(base_pack, st, path)? {
            continue;
        }
        let new: String = ensure_global_or_pack_ainb(base_pack, rf, n, st, path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(path).ok_or(E::Format("ride_moving_floor: jump graph missing"))?;
        land_on_deck(a, path)?;
        repoint_module_including_global_brain(base_pack, rf, n, st, path, &new, at, CARD.id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::moving_floor as mf;
    use crate::fight::recipe::{Change, Layers, Recipe, FORMAT_V2};

    fn game() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn plain(enemy: &str, base: &str) -> Recipe {
        Recipe { format: FORMAT_V2, enemy: enemy.to_string(), base: base.to_string(), changes: Vec::new(), enhanced: Vec::new(), multiplayer: Vec::new(), inherit_base_layers: true, layout: None }
    }

    fn check(es: &[Entry], ap: &Applied, enemy: &str, base: &str, changes: &[Change]) {
        for p in ap.own.iter().filter(|p| p.ends_with(".ainb")) {
            let g: Ainb = Ainb::parse(&find_entry(&ap.entries, p).unwrap().data).unwrap();
            assert!(audit(&g).is_empty(), "{enemy} {p}: {:?}", audit(&g));
        }
        let has = |id: &str| changes.iter().any(|c| matches!(c, Change::Behavior { card, .. } if card == id));
        let actor: String = pk::actor_file(enemy);
        if has("free_roam_home") {
            let table: String = refd_opt(&ap.entries, &actor, &format!("Components/{}", super::super::super::GPT_REF)).unwrap();
            let common: Vec<&Entry> = ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.contains("/EnemyCommonParam/")).collect();
            assert_eq!(common.len(), 1, "{enemy}");
            let raw: By = By::parse(&common[0].data).unwrap();
            assert_eq!(raw.root.get("IsReturnToHomePosition"), Some(&Nd::Bool(false)), "{enemy}");
            assert_eq!(raw.root.get("IsEnableOutRoomHomePos"), Some(&Nd::Bool(false)), "{enemy}");
            let t: By = By::parse(&find_entry(&ap.entries, &table).unwrap().data).unwrap();
            let shown: String = format!("{:?}", t.root);
            assert!(shown.contains(common[0].name.as_str()), "{enemy}: {} is not wired", common[0].name);
        }
        if !has(CARD.id) {
            return;
        }
        let brains: Vec<Ainb> = ap.own.iter().filter(|p| p.contains("brain.root")).map(|p| Ainb::parse(&find_entry(&ap.entries, p).unwrap().data).unwrap()).filter(|a| !a.find_els(FOLLOW).is_empty()).collect();
        assert_eq!(brains.len(), 1, "{enemy}");
        let b: &Ainb = &brains[0];
        let node: usize = b.find_els(FOLLOW)[0];
        let ints: Vec<Option<i32>> = ["LinearAttnType", "LinearKeepType", "UsingVelocityType"].iter().map(|k| b.in_s32(node, k).or(b.prop_s32(node, k))).collect();
        assert_eq!(ints, vec![Some(2), Some(1), Some(1)], "{enemy}");
        let (root, slot): (usize, usize) = enter_slot(b).unwrap();
        let top: usize = b.params[root].group(KIDS)[slot].a as usize;
        assert_eq!(b.el_type(top), SIM_TY, "{enemy}");
        assert!(b.params[top].group(KIDS).iter().any(|p| p.a as usize == node), "{enemy}");
        println!("{enemy} enter {:?} {:?}", b.prop_s32(top, "EndPolicy"), b.prop_s32(top, "ResultPolicy"));
        let phys: String = refd_opt(&ap.entries, &actor, &format!("Components/{PHYSICS_REF}")).unwrap();
        let ctrl: String = refd_opt(&ap.entries, &phys, CONTROLLERS).unwrap();
        let cct: String = refd_opt(&ap.entries, &ctrl, CHARACTER).unwrap();
        for p in [&phys, &ctrl, &cct] {
            assert!(ap.own.contains(p) && !es.iter().any(|e| e.name == *p), "{enemy}: {p} is a file of the game");
        }
        let y: By = By::parse(&find_entry(&ap.entries, &cct).unwrap().data).unwrap();
        let kind: Option<&Nd> = y.root.get(UPDATE).and_then(|u| u.get(UNSTUCKER)).and_then(|u| u.get(UNSTUCKER_TYPE));
        assert_eq!(kind, Some(&Nd::U32(3_069_107_721)), "{enemy}");
        let jump: Option<&str> = match base {
            "Enemy_Dinolfos" => Some("AI/Dinolfos_"),
            "Enemy_Lizalfos" => Some("AI/Lizalfos_"),
            _ => None,
        };
        if let Some(j) = jump {
            let own: Vec<&String> = ap.own.iter().filter(|p| p.starts_with(j) && p.contains(".action.Jump.")).collect();
            assert_eq!(own.len(), 1, "{enemy}: {own:?}");
            let g: Ainb = Ainb::parse(&find_entry(&ap.entries, own[0]).unwrap().data).unwrap();
            let flags: Vec<bool> = (0..g.els.len()).filter_map(|i| g.prop_bool(i, FALLBACK)).collect();
            assert!(!flags.is_empty() && flags.iter().all(|f| !f), "{enemy}: {flags:?}");
            let used: bool = ap.entries.iter().filter(|e| e.name.ends_with(".ainb")).any(|e| files(&Ainb::parse(&e.data).unwrap()).contains(&file(own[0])));
            assert!(used, "{enemy}: nothing calls {}", own[0]);
        }
    }

    #[test]
    fn feat_every_ship_patch_builds_and_audits_clean_with_enhanced_enemies_on_and_off() {
        let Some(mut rf) = game() else { return };
        let mut n: usize = 0;
        for enemy in mf::patched() {
            let base: &str = crate::custom_enemies::base_of(enemy).unwrap_or(enemy);
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(base)).unwrap()).unwrap();
            let changes: Vec<Change> = mf::changes_for(enemy);
            assert!(!changes.is_empty(), "{enemy}");
            for on in [false, true] {
                let mut layers: Layers = Layers::enhanced(on);
                layers.riding.insert(enemy.to_string(), changes.clone());
                let start: Recipe = crate::custom_enemies::shipped_in_place().unwrap().into_iter().find(|r| r.enemy == enemy).unwrap_or_else(|| plain(enemy, base));
                let r: Recipe = layers.resolve(&start).unwrap();
                assert!(r.changes.ends_with(&changes), "{enemy}");
                let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap_or_else(|e| panic!("{enemy} enhanced {on}: {e}"));
                check(&es, &ap, enemy, base, &changes);
                n += 1;
            }
        }
        assert_eq!(n, 20);
    }
}
