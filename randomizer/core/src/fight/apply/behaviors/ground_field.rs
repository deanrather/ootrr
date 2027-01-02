use super::chains::pose;
use super::combat::{append_shooter_slot, clone_projectile, derived_projectile_name, Conversion};
use super::feints::{build_play, counter, dispatch_in_root, patch_dispatch, timed, IDLE};
use super::projectile::{halt, HAS_PREPARED, OVERWRITE, SLEEP_PREPARED, STATE};
use super::steer::{f32_le, live_target, s32_le, MAT33, U32_PTR, VEC3};
use super::*;
use crate::ainb::build::{CONST, QUERY};
use crate::ainb::graft::{add_command, valid_command_name};

const PREPARE: &str = "ExecuteShooterPrepareWithTarget";
const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const SET_VERB: &str = "ExecuteBSASetActionVerb";
const MIN_TELL: i32 = 22;
const FLOOR: &str = "QueryFloatingGroundBasePos";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "ground_field",
    name: "Ground Field",
    summary: "Give an enemy a close-range elemental ground hazard (such as Kotake's IceField) spawned at its own position after a readable charge tell.",
    params: &[
        ParamDef { key: "trigger", title: "Trigger action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PreLaunch"), tried: Tried::No, choices: &[], note: "Action command whose pool the ground field joins." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("FrostNova"), tried: Tried::No, choices: &[], note: "Variation suffix of the new command (<verb>:<variation>)." },
        ParamDef { key: "chance", title: "Cast chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(35), tried: Tried::No, choices: &[], note: "1 to 100 chance to cast instead of the trigger action." },
        ParamDef { key: "donor_actor", title: "Shooter donor actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Twinrova_Bullet_IceBeam"), tried: Tried::No, choices: &[], note: "Actor whose shooter setting for the donor field is copied onto this enemy." },
        ParamDef { key: "donor_projectile", title: "Donor field actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Twinrova_Bullet_IceField"), tried: Tried::No, choices: &[], note: "Ground field actor cloned for this enemy with shortened lifetime." },
        ParamDef { key: "slot", title: "Shooter slot name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("ChemicalArea"), tried: Tried::No, choices: &[], note: "Name of the new shooter slot. It must differ from every slot the enemy already has." },
        ParamDef { key: "charge", title: "Charge length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "22 to 120 frames of wind-up before the field erupts." },
        ParamDef { key: "charge_as", title: "Charge AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Attack"), tried: Tried::No, choices: &[], note: "ASCommand played during the wind-up." },
        ParamDef { key: "life", title: "Field lifetime", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(90), tried: Tried::No, choices: &[], note: "30 to 300 frames the ground field remains active." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(60), tried: Tried::No, choices: &[], note: "12 to 120 frames after casting." },
        ParamDef { key: "recover_as", title: "Opening AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the opening." },
        ParamDef { key: "recover_verb", title: "Opening action verb", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional separate ActionVerb for the opening (for example Wait) so verb-driven effects stop after casting." },
        ParamDef { key: "damage", title: "Field damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(2), tried: Tried::No, choices: &[], note: "0 to keep the donor's damage, or 1 to 16. 4 is one heart." },
        ParamDef { key: "max_range", title: "Maximum trigger range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 for any range, or 1.0 to 20.0 metres to gate casting to close range." },
        ParamDef { key: "spare_enemies", title: "Spare other enemies", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Stop the field from hitting other enemies." },
        ParamDef { key: "in_action_root", title: "Dispatch in ActionRoot", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Pick the cast inside ActionRoot instead of editing LandBattle." },
        ParamDef { key: "on_floor", title: "Put the field on the floor", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "For enemies that hover high up: put the field on the floor below the enemy. With no floor below, it stays at the enemy's own position." },
    ],
    heap_extra: 0x28000,
};

struct FieldCast {
    trigger: String,
    variation: String,
    command: String,
    chance: i32,
    donor_actor: String,
    donor_projectile: String,
    slot: String,
    charge: i32,
    charge_as: String,
    life: i32,
    recovery: i32,
    recover_as: String,
    recover_verb: String,
    damage: i32,
    max_range: f32,
    spare_enemies: bool,
    in_action_root: bool,
    on_floor: bool,
}

fn read(values: &[(String, J)], at: usize) -> Result<FieldCast, Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", CARD.id)).at_change(at).at_card(CARD.id);
    let trigger: String = param_str(&CARD, values, "trigger", at)?;
    let variation: String = param_str(&CARD, values, "variation", at)?;
    let verb: &str = trigger.split_once(':').map_or(trigger.as_str(), |(v, _)| v);
    let command: String = format!("{verb}:{variation}");
    let f: FieldCast = FieldCast {
        command,
        chance: param_s32(&CARD, values, "chance", at)?,
        donor_actor: param_str(&CARD, values, "donor_actor", at)?,
        donor_projectile: param_str(&CARD, values, "donor_projectile", at)?,
        slot: param_str(&CARD, values, "slot", at)?,
        charge: param_s32(&CARD, values, "charge", at)?,
        charge_as: param_str(&CARD, values, "charge_as", at)?,
        life: param_s32(&CARD, values, "life", at)?,
        recovery: param_s32(&CARD, values, "recovery", at)?,
        recover_as: param_str(&CARD, values, "recover_as", at)?,
        recover_verb: param_str(&CARD, values, "recover_verb", at)?,
        damage: param_s32(&CARD, values, "damage", at)?,
        max_range: param_f32(&CARD, values, "max_range", at)?,
        spare_enemies: param_bool(&CARD, values, "spare_enemies", at)?,
        in_action_root: param_bool(&CARD, values, "in_action_root", at)?,
        on_floor: param_bool(&CARD, values, "on_floor", at)?,
        trigger,
        variation,
    };
    for (name, v) in [("trigger", &f.trigger), ("variation", &f.variation), ("slot", &f.slot), ("charge_as", &f.charge_as), ("recover_as", &f.recover_as)] {
        if v.is_empty() || v.len() > 64 || !v.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refuse(format!("invalid or missing {name} {v:?}")).into());
        }
    }
    if f.variation.contains(':') || !valid_command_name(&f.command) {
        return Err(refuse(format!("invalid variation {:?}", f.variation)).into());
    }
    if !(1..=100).contains(&f.chance) {
        return Err(refuse("use 1 to 100 for chance".into()).into());
    }
    if !(MIN_TELL..=120).contains(&f.charge) || !(30..=300).contains(&f.life) || !(12..=120).contains(&f.recovery) {
        return Err(refuse(format!("use {MIN_TELL} to 120 for charge, 30 to 300 for life, and 12 to 120 for recovery")).into());
    }
    if !(0..=16).contains(&f.damage) {
        return Err(refuse("use 0 to 16 for damage".into()).into());
    }
    if !f.max_range.is_finite() || (f.max_range != 0.0 && !(1.0..=20.0).contains(&f.max_range)) {
        return Err(refuse("use 0 or 1.0 to 20.0 for max_range".into()).into());
    }
    if !f.recover_verb.is_empty() {
        if f.in_action_root {
            return Err(refuse("recover_verb cannot be combined with in_action_root".into()).into());
        }
        if super::feints::verb_id(&f.recover_verb).is_none() {
            return Err(refuse(format!("unsupported recover_verb {:?}", f.recover_verb)).into());
        }
    }
    if f.max_range > 0.0 && f.in_action_root {
        return Err(refuse("max_range cannot be combined with in_action_root".into()).into());
    }
    Ok(f)
}

fn self_pos(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::query("QueryActorGetPosition", seed).spare(VEC3, "Position"))
}

fn floor_pos(a: &mut Ainb, seed: &str, me: usize) -> Res<usize> {
    let floor: usize = a.add_node(
        &Spec::query(FLOOR, &format!("{seed} floor"))
            .idle(VEC3, "RayCastStartPos", vec![0; 12])
            .spare(1, "IsGetGroundBasePos")
            .spare(VEC3, "GroundBasePos"),
    )?;
    a.feed(floor, VEC3, "RayCastStartPos", me, "Position")?;
    let pick: usize = a.add_node(
        &Spec::query("QuerySelectVector3fByBool", &format!("{seed} floor or self"))
            .idle(1, "Bool", hook::flag(false))
            .idle(VEC3, "A", vec![0; 12])
            .idle(VEC3, "B", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(pick, 1, "Bool", floor, "IsGetGroundBasePos")?;
    a.feed(pick, VEC3, "A", floor, "GroundBasePos")?;
    a.feed(pick, VEC3, "B", me, "Position")?;
    Ok(pick)
}

fn prepare(a: &mut Ainb, seed: &str, slot: &[u8], (spot, pin): (usize, &str)) -> Res<usize> {
    let world: Vec<u8> = gohma::key(a, "");
    let n: usize = a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", hook::flag(true))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(0, "TargetSlot", s32_le(0))
            .idle(1, "IsEnabledAttention", hook::flag(false))
            .idle(1, "IsSetParentChildDependency", hook::flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot.to_vec())
            .constant(3, "TrackBoneName", world)
            .idle(VEC3, "PreparePos", vec![0; 12])
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )?;
    a.feed(n, VEC3, "PreparePos", spot, pin)?;
    Ok(n)
}

fn release_zero(a: &mut Ainb, seed: &str, slot: &[u8]) -> Res<usize> {
    let n: usize = gohma::shoot_beam(a, seed, slot)?;
    let g: usize = a.find_in(n, VEC3, "InitVel").ok_or(E::Format("ground_field: the shot has no InitVel"))?;
    a.set_in_val(VEC3, g, &gohma::xyz(0.0, 0.0, 0.0))?;
    a.set_in_flags(VEC3, g, CONST)?;
    Ok(n)
}

fn sleep_unfired(a: &mut Ainb, seed: &str, slot: &[u8]) -> Res<usize> {
    let held: usize = a.add_node(&Spec::query(HAS_PREPARED, &format!("{seed} held")).out(1, "HasPreparedActor").spare_ptr("ActorNameHash", U32_PTR))?;
    let named: usize = gohma::sleep_beam(a, &format!("{seed} named"), slot)?;
    let rest: usize = a.add_node(&Spec::node(SLEEP_PREPARED, &format!("{seed} prepared")).prop(1, "ExecuteEveryFrame", hook::flag(false)))?;
    let sleep: usize = a.add_node(&hook::both(&format!("{seed} sleep"), named, rest))?;
    let none: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} none")))?;
    a.add_node(&hook::switch(seed, held, sleep, none))
}

fn build(a: &mut Ainb, seed: &str, f: &FieldCast) -> Res<usize> {
    let slot: Vec<u8> = gohma::key(a, &f.slot);
    let enter: usize = halt(a, seed)?;
    let timer: usize = a.add_node(&counter(&format!("{seed} timer"), f.charge as f32))?;
    let cmd: u32 = a.pool.add(&f.charge_as);
    let empty: u32 = a.pool.add("");
    let play: usize = a.add_node(&build_play(&format!("{seed} anim"), cmd, empty, false))?;
    let me: usize = self_pos(a, &format!("{seed} pos"))?;
    let (spot, pin): (usize, &str) = if f.on_floor { (floor_pos(a, seed, me)?, "Vector") } else { (me, "Position") };
    let ready: usize = prepare(a, &format!("{seed} prepare"), &slot, (spot, pin))?;
    let hold: usize = gohma::hold_start(a, &format!("{seed} hold"), &slot, spot, pin)?;
    let charge: usize = a.add_node(&timed(&format!("{seed} charge"), &[timer, play, ready, hold]))?;
    let fire: usize = release_zero(a, &format!("{seed} shoot"), &slot)?;
    let mut steps: Vec<usize> = vec![charge, fire];
    if f.recover_verb.is_empty() {
        steps.push(pose(a, &format!("{seed} opening"), f.recovery, &f.recover_as)?);
    }
    let update: usize = hook::sequence(a, &format!("{seed} steps"), &steps)?;
    let leave: usize = sleep_unfired(a, &format!("{seed} leave"), &slot)?;
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(enter, "Enter")
            .kid(update, "Update")
            .kid(leave, "Leave"),
    )
}

fn tune_field_pack(st: &mut State, projectile: &str, life: i32) -> Result<(), Fail> {
    let pack: &mut super::super::ExtraPack = st
        .extra_packs
        .iter_mut()
        .find(|p| p.actor == projectile)
        .ok_or(E::Format("ground_field: cloned field pack is missing"))?;
    let actor_path: String = pk::actor_file(projectile);
    let gpt_ref: String = refd_opt(&pack.entries, &actor_path, "Components/GameParameterTableRef")
        .ok_or(E::Format("ground_field: cloned field has no GameParameterTableRef"))?;
    let df_ref: String = refd_opt(&pack.entries, &gpt_ref, "Components/DungeonBossTwinrovaDamageFieldParam")
        .ok_or(E::Format("ground_field: cloned field has no DungeonBossTwinrovaDamageFieldParam"))?;
    let sh_ref: String = refd_opt(&pack.entries, &actor_path, "Components/ShootableRef")
        .ok_or(E::Format("ground_field: cloned field has no ShootableRef"))?;

    let mut gpt_by: By = By::parse(&find_entry(&pack.entries, &gpt_ref)?.data)?;
    let mut df_by: By = By::parse(&find_entry(&pack.entries, &df_ref)?.data)?;
    let mut sh_by: By = By::parse(&find_entry(&pack.entries, &sh_ref)?.data)?;

    df_by.root.set("FieldKeepTime", Nd::F32(life as f32));
    df_by.root.set("ShootAfterFieldDeletelTime", Nd::F32(30.0));
    df_by.root.set("InnerFieldSpreadMinRandTime", Nd::F32(10.0));
    df_by.root.set("InnerFieldSpreadMaxRandTime", Nd::F32(15.0));
    df_by.root.set("OuterFieldSpreadMinRandTime", Nd::F32(20.0));
    df_by.root.set("OuterFieldSpreadMaxRandTime", Nd::F32(30.0));

    let new_df: String = format!("GameParameter/DungeonBossTwinrovaDamageFieldParam/{projectile}.game__enemy__DungeonBossTwinrovaDamageFieldParam.bgyml");
    let new_gpt: String = format!("GameParameter/GameParameterTable/{projectile}.engine__actor__GameParameterTable.bgyml");
    let new_sh: String = format!("Component/ShootableParam/{projectile}.game__component__ShootableParam.bgyml");

    gpt_by
        .root
        .get_mut("Components")
        .ok_or(E::Format("ground_field: GameParameterTable has no Components"))?
        .set("DungeonBossTwinrovaDamageFieldParam", Nd::Str(format!("?{new_df}")));
    sh_by.root.set("TimeKeepStationary", Nd::F32((life + 60) as f32));

    let actor_bytes: Vec<u8> = find_entry(&pack.entries, &actor_path)?.data.clone();
    let mut actor_by: By = By::parse(&actor_bytes)?;
    let comps: &mut Nd = actor_by.root.get_mut("Components").ok_or(E::Format("ground_field: ActorParam has no Components"))?;
    comps.set("GameParameterTableRef", Nd::Str(format!("?{new_gpt}")));
    comps.set("ShootableRef", Nd::Str(format!("?{new_sh}")));

    let df_data: Vec<u8> = df_by.write()?;
    let gpt_data: Vec<u8> = gpt_by.write()?;
    let sh_data: Vec<u8> = sh_by.write()?;
    let actor_data: Vec<u8> = actor_by.write()?;

    pack.entries.retain(|e| e.name != new_df && e.name != new_gpt && e.name != new_sh);
    pack.entries.push(Entry { name: new_df, data: df_data });
    pack.entries.push(Entry { name: new_gpt, data: gpt_data });
    pack.entries.push(Entry { name: new_sh, data: sh_data });
    if let Some(ae) = pack.entries.iter_mut().find(|e| e.name == actor_path) {
        ae.data = actor_data;
    }
    Ok(())
}

fn gate_by_range(st: &mut State, action_path: &str, trigger: &str, variation: &str, label: &str, max_range: f32) -> Result<bool, Fail> {
    let (base_verb, base_var): (&str, &str) = trigger.split_once(':').unwrap_or((trigger, ""));
    let base_vid: i32 = super::feints::verb_id(base_verb).ok_or(E::Format("ground_field: unsupported trigger verb for max_range"))?;
    let mut wired: bool = false;
    for (seq_key, (_, sa)) in st.ainbs.iter_mut() {
        if seq_key == action_path {
            continue;
        }
        let invs: Vec<usize> = [INVOKE, SET_VERB]
            .into_iter()
            .flat_map(|cls| sa.find_els(cls))
            .filter(|&i| sa.in_str(i, "ActionVerbVariation") == Some(variation))
            .collect();
        for (idx, inv) in invs.into_iter().enumerate() {
            let mut branch_root: usize = inv;
            let mut parents: Vec<(usize, usize)> = sa.parents_of(inv);
            if parents.len() == 1 && sa.el_name(parents[0].0) == "Element_Sequential" {
                let seq_id: usize = parents[0].0;
                let seq_parents: Vec<(usize, usize)> = sa.parents_of(seq_id);
                if !seq_parents.is_empty() {
                    branch_root = seq_id;
                    parents = seq_parents;
                }
            }
            if parents.is_empty() {
                continue;
            }
            let fallback: usize = if sa.params[inv].group(2).is_empty() {
                crate::ainb::graft::clone_leaf(sa, inv, &format!("{label} far {idx}"))?
            } else {
                crate::ainb::graft::copy_sharing_sources(sa, inv, &format!("{label} far {idx}"))?
            };
            sa.force_s32(fallback, "ActionVerb", base_vid)?;
            sa.force_str_const(fallback, "ActionVerbVariation", base_var)?;
            let me: usize = sa.add_node(&Spec::query("QueryActorGetPosition", &format!("{label} me {idx}")).spare(VEC3, "Position"))?;
            let target: usize = live_target(sa, &format!("{label} tgt {idx}"))?;
            let dist_seed: String = format!("{label} dist {idx}");
            let mut dist_spec: Spec = Spec::node("QueryMathCalcVectorDistance", &dist_seed);
            dist_spec.role = QUERY;
            let dist: usize = sa.add_node(
                &dist_spec
                    .prop(1, "IsCalcSquareDistance", hook::flag(false))
                    .prop(1, "IsCalcXZDistance", hook::flag(true))
                    .prop(1, "OutputOnlyOnEnter", hook::flag(true))
                    .idle(VEC3, "FromVector", vec![0; 12])
                    .idle(VEC3, "ToVector", vec![0; 12])
                    .out(2, "F32"),
            )?;
            sa.feed(dist, VEC3, "FromVector", me, "Position")?;
            sa.feed(dist, VEC3, "ToVector", target, "LastUpdatedPos")?;
            let close: usize = sa.add_node(
                &Spec::query("QueryMathLessOrEqualF32", &format!("{label} close {idx}"))
                    .linked(2, "F32", dist, 0)
                    .constant(2, "F32Base", f32_le(max_range))
                    .out(1, "Bool"),
            )?;
            let gate: usize = super::feints::sticky_switch(sa, &format!("{label} range gate {idx}"), close, branch_root, fallback)?;
            for (parent, plug_idx) in parents {
                sa.params[parent].plugs[plug_idx].a = gate as u32;
            }
            wired = true;
        }
    }
    Ok(wired)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let f: FieldCast = read(values, at)?;
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing action root graph"))?;
    if a.cmd_root(&f.trigger).is_none() {
        return Err(refuse(format!("no {} action", f.trigger)).into());
    }
    if a.cmd_root(&f.command).is_some() {
        return Err(refuse(format!("{} already exists in ActionRoot", f.command)).into());
    }
    let seed: String = format!("{} field {}", n.enemy, f.command);
    let state: usize = build(a, &seed, &f)?;
    add_command(a, &f.command, state, &format!("{seed} cmd"))?;
    let cool_info: Option<(i32, String)> = if !f.recover_verb.is_empty() {
        let vid: i32 = super::feints::verb_id(&f.recover_verb).ok_or_else(|| refuse(format!("unsupported recover_verb {:?}", f.recover_verb)))?;
        let rvar: String = format!("{}Cool", f.variation);
        let rcmd: String = format!("{}:{rvar}", f.recover_verb);
        if a.cmd_root(&rcmd).is_some() {
            return Err(refuse(format!("{rcmd} already exists in ActionRoot")).into());
        }
        let open: usize = pose(a, &format!("{seed} opening"), f.recovery, &f.recover_as)?;
        let rentry: usize = hook::sequence(a, &format!("{seed} cool seq"), &[open])?;
        add_command(a, &rcmd, rentry, &format!("{seed} cool cmd"))?;
        Some((vid, rvar))
    } else {
        None
    };
    if f.in_action_root {
        dispatch_in_root(a, &f.trigger, &format!("{seed} root"), &[state], f.chance, None)?;
    }
    let projectile: String = derived_projectile_name(&f.donor_projectile, &n.enemy, "");
    let convert: Conversion = Conversion { damage: f.damage, spare_enemies: f.spare_enemies, ignore_water: true, ..Conversion::default() };
    clone_projectile(&CARD, rf, st, at, &f.donor_projectile, &projectile, 1.0, 1.0, 1.0, 1, &convert)?;
    tune_field_pack(st, &projectile, f.life)?;
    append_shooter_slot(&CARD, es, rf, n, st, at, &f.donor_actor, &f.donor_projectile, &projectile, Some(&f.slot))?;
    if f.in_action_root {
        return Ok(());
    }
    let specs: Vec<(String, i32, f32)> = vec![(f.variation.clone(), 0, 1.0)];
    if !patch_dispatch(es, rf, n, st, &f.trigger, &f.variation, &specs, f.chance, None, false, None, None)? {
        return Err(refuse(format!("LandBattle has no {} invoke or ActionVerbContainerSelector entry", f.trigger)).into());
    }
    if let Some((vid, ref rvar)) = cool_info
        && !super::spin::chain_land_battle_verbs(st, &path, &f.variation, &seed, &[], &[(vid, rvar.as_str())])?
    {
        return Err(refuse(format!("Could not wire {}:{rvar} after {} in LandBattle", f.recover_verb, f.command)).into());
    }
    if f.max_range > 0.0 && !gate_by_range(st, &path, &f.trigger, &f.variation, &seed, f.max_range)? {
        return Err(refuse(format!("Could not wire max_range gate for {} in LandBattle", f.command)).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::audit;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Recipe};
    use crate::sarc;

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    #[test]
    fn feat_ground_field_validates_bounds() {
        let ok: Vec<(String, J)> = vec![("trigger".to_string(), J::from("PreLaunch")), ("variation".to_string(), J::from("FrostNova"))];
        assert!(read(&ok, 0).is_ok());
        let bad_charge: Vec<(String, J)> = vec![("charge".to_string(), J::Int(10))];
        assert!(read(&bad_charge, 0).is_err());
        let bad_life: Vec<(String, J)> = vec![("life".to_string(), J::Int(10))];
        assert!(read(&bad_life, 0).is_err());
    }

    #[test]
    fn feat_ground_field_builds_audited_frost_nova_on_freezard() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Freezard")).unwrap()).unwrap();
        let raw: &str = r#"{
            "format": 2,
            "enemy": "Enemy_Freezard",
            "base": "Enemy_Freezard",
            "changes": [
                {
                    "op": "behavior",
                    "id": "frost_nova",
                    "card": "ground_field",
                    "values": {
                        "trigger": "PreLaunch",
                        "variation": "FrostNova",
                        "chance": 45,
                        "charge": 45,
                        "life": 90,
                        "recovery": 60,
                        "recover_verb": "Wait",
                        "max_range": 4.5,
                        "damage": 2
                    }
                }
            ]
        }"#;
        let r: Recipe = parse(raw).unwrap();
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert_eq!(ap.extra_packs.len(), 1);
        let field_pack: &crate::fight::apply::ExtraPack = &ap.extra_packs[0];
        let proj: &str = &field_pack.actor;
        let df_path: String = format!("GameParameter/DungeonBossTwinrovaDamageFieldParam/{proj}.game__enemy__DungeonBossTwinrovaDamageFieldParam.bgyml");
        let sh_path: String = format!("Component/ShootableParam/{proj}.game__component__ShootableParam.bgyml");
        let df_by: By = By::parse(&find_entry(&field_pack.entries, &df_path).unwrap().data).unwrap();
        assert!(matches!(df_by.root.get("FieldKeepTime"), Some(Nd::F32(v)) if (*v - 90.0).abs() < 1e-4));
        let sh_by: By = By::parse(&find_entry(&field_pack.entries, &sh_path).unwrap().data).unwrap();
        assert!(matches!(sh_by.root.get("TimeKeepStationary"), Some(Nd::F32(v)) if (*v - 150.0).abs() < 1e-4));
        let actor_path: String = pk::actor_file(proj);
        assert_eq!(refd_opt(&field_pack.entries, &actor_path, "Components/ShootableRef").as_deref(), Some(sh_path.as_str()));
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {:?}", e.name, errs);
        }
    }

    #[test]
    fn feat_torch_slug_moveset_applies_and_audits_clean() {
        let Some(mut rf) = romfs() else { return };
        let shipped: Recipe = parse(include_str!("../../../../../../data/behaviors/Enemy_TorchSlug.json")).unwrap();
        let off: crate::fight::recipe::Layers = crate::fight::recipe::Layers::enhanced(false);
        assert!(off.resolve(&shipped).unwrap().changes.is_empty());
        let on: crate::fight::recipe::Layers = crate::fight::recipe::Layers::enhanced(true);
        let r: Recipe = on.resolve(&shipped).unwrap();
        assert_eq!(r.changes.len(), 5);
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_TorchSlug")).unwrap()).unwrap();
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert_eq!(ap.extra_packs.len(), 3);
        let field_pack: &crate::fight::apply::ExtraPack = &ap.extra_packs[0];
        let df_path: String = format!(
            "GameParameter/DungeonBossTwinrovaDamageFieldParam/{}.game__enemy__DungeonBossTwinrovaDamageFieldParam.bgyml",
            field_pack.actor
        );
        let df_by: By = By::parse(&find_entry(&field_pack.entries, &df_path).unwrap().data).unwrap();
        assert!(matches!(df_by.root.get("FieldKeepTime"), Some(Nd::F32(v)) if (*v - 120.0).abs() < 1e-4));
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {:?}", e.name, errs);
        }
    }
}
