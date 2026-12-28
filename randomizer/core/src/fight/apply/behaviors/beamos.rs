use super::combat::{append_shooter_slot, clone_projectile, derived_projectile_name, free_spawned_from_water, Conversion};
use super::feints::{build_draw, build_play, counter, rate, run_of, timed, IDLE};
use super::projectile::{HAS_PREPARED, OVERWRITE, SLEEP_PREPARED};
use super::steer::{bone_matrix, f32_le, live_target, s32_le, toward, MAT33, MAT34, U32_PTR, VEC3};
use super::*;
use crate::ainb::build::CONST;
use crate::ainb::graft::{copy_sharing_sources, graft};
use crate::ainb::retitle;
use crate::difficulty::hook::{self, flag};

const NODE_ATTACK_STATE: usize = 175;
const NODE_ATTACK_SEQ: usize = 177;
const NODE_PREPARE_UPDATE: usize = 186;
const NODE_PREPARE_AS: usize = 187;
const NODE_LOOK_POS: usize = 188;
const NODE_LOOK_IK_ATK: usize = 195;
const NODE_RESET_TARGET: usize = 198;
const NODE_OVERHEAT_AS: usize = 207;
const NODE_BEAM_OFF: usize = 210;
const NODE_BEAM_AS: usize = 213;
const NODE_BEAM_ON: usize = 214;
const NODE_BEAM_POWER: usize = 182;
const NODE_BEAM_HIT: usize = 183;
const NODE_RETIRE_STATE: usize = 184;
const NODE_BEAM_REFLECT: usize = 185;
const NODE_SIGHT_PARAM: usize = 238;
const NODE_LEAVE_ATTACK: usize = 253;
const NODE_STUN_ENTER: usize = 86;
const NODE_DEATH_SEQ: usize = 106;
const CHILDREN: usize = 2;

const PREPARE: &str = "ExecuteShooterPrepare";
const PREPARE_TARGET: &str = "ExecuteShooterPrepareWithTarget";
const SHOOT: &str = "OneShotShooterShoot";
const AND: &str = "QueryLogicalConjunction";
const EYE_BONE: &str = "Eye_1";
const ROOT_BONE: &str = "Root";
const MIN_TELL: i32 = 22;

const BOLT_DONOR: &str = "Enemy_Poe_Hyrule";
const BOLT_PROJ: &str = "PoeHyrule_Bullet_FireBall";
const BOLT_ELINK: &str = "Twinrova_Bullet_FireBullet";
const BOLT_SLOT: &str = "EyeBolt";

const WAVE_DONOR: &str = "Enemy_Moblin_Club";
const WAVE_PROJ: &str = "Enemy_MoblinClub_ShockWave";
const WAVE_SLOT: &str = "ShockWave";

const THUNDER_DONOR: &str = "Enemy_DungeonBoss_PhantomGanon";
const THUNDER_PROJ: &str = "PhantomGanon_Bullet_Thunder";
const THUNDER_SLOT: &str = "SkyStrike";

const VENT_DONOR: &str = "Twinrova_Bullet_FireBeam";
const VENT_PROJ: &str = "Twinrova_Bullet_FireField";
const VENT_SLOT: &str = "ThermalVent";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "beamos_arsenal",
    name: "Beamos Arsenal",
    summary: "Give Beamos an overcharged beam feint, twin plasma orbs, a ground shockwave pulse, an orbital thunder strike, and a close-range thermal vent ring.",
    params: &[
        ParamDef { key: "feint_chance", title: "Beam feint chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "0 to 100 chance to slow-hold PrepareAttack before firing the tracking laser." },
        ParamDef { key: "feint_at", title: "Feint start frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(8), tried: Tried::No, choices: &[], note: "1 to 30 frames into PrepareAttack before entering slow motion." },
        ParamDef { key: "feint_hold", title: "Feint hold length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "22 to 90 frames of slow-motion charge hold." },
        ParamDef { key: "feint_slow_rate", title: "Feint slow rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.10), tried: Tried::No, choices: &[], note: "0.02 to 0.6 playback rate during the charge hold." },
        ParamDef { key: "lock_chance", title: "Lock-on beam chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 100 chance to track Link while blinking then fire a brief directed beam at the locked location." },
        ParamDef { key: "lock_frames", title: "Lock-on track length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(150), tried: Tried::No, choices: &[], note: "30 to 300 frames max blinking lock-on before locking aim; leaving range locks aim early." },
        ParamDef { key: "lock_beam_frames", title: "Lock-on beam length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "15 to 120 frames for the brief directed beam fired at the locked location." },
        ParamDef { key: "bolt_chance", title: "Plasma volley chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(50), tried: Tried::No, choices: &[], note: "0 to 100 chance (after close vent, thunder, and wave rolls) to fire two plasma orbs from the eye." },
        ParamDef { key: "bolt_charge", title: "Plasma first charge", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "22 to 120 frames of PrepareAttack with the glowing orb before shot 1." },
        ParamDef { key: "bolt_gap", title: "Plasma second charge", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(28), tried: Tried::No, choices: &[], note: "22 to 120 frames of re-aim with the second glowing orb before shot 2." },
        ParamDef { key: "bolt_speed", title: "Plasma orb speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(14.0), tried: Tried::No, choices: &[], note: "4 to 30 metres a second toward the target." },
        ParamDef { key: "bolt_damage", title: "Plasma orb damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "1 to 16 damage per orb. 4 is one heart." },
        ParamDef { key: "wave_chance", title: "Seismic pulse chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(33), tried: Tried::No, choices: &[], note: "0 to 100 chance (after close vent and thunder rolls) to launch a ground shockwave." },
        ParamDef { key: "wave_charge", title: "Seismic pulse charge", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "22 to 120 frames of PrepareAttack before launching the shockwave." },
        ParamDef { key: "wave_speed", title: "Seismic pulse speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(12.0), tried: Tried::No, choices: &[], note: "4 to 30 metres a second along the ground." },
        ParamDef { key: "wave_damage", title: "Seismic pulse damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "1 to 16 damage. 4 is one heart." },
        ParamDef { key: "thunder_chance", title: "Sky-strike chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(25), tried: Tried::No, choices: &[], note: "0 to 100 chance (after close vent roll) to drop an overhead lightning strike." },
        ParamDef { key: "thunder_charge", title: "Sky-strike charge", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "22 to 120 frames of PrepareAttack with the thunder orb hovering overhead." },
        ParamDef { key: "thunder_height", title: "Sky-strike height", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.5), tried: Tried::No, choices: &[], note: "1.5 to 8.0 metres above the target." },
        ParamDef { key: "thunder_drop_speed", title: "Sky-strike drop speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(8.0), tried: Tried::No, choices: &[], note: "2 to 25 metres a second straight down." },
        ParamDef { key: "thunder_damage", title: "Sky-strike damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "1 to 16 damage. 4 is one heart." },
        ParamDef { key: "vent_chance", title: "Thermal vent chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "0 to 100 chance to vent a fire ring when the target is within Thermal vent max range." },
        ParamDef { key: "vent_max_range", title: "Thermal vent max range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.0), tried: Tried::No, choices: &[], note: "1.0 to 15.0 metres trigger range for the thermal vent ring." },
        ParamDef { key: "vent_charge", title: "Thermal vent charge", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(40), tried: Tried::No, choices: &[], note: "22 to 120 frames of PrepareAttack with the fire omen ring." },
        ParamDef { key: "vent_life", title: "Thermal vent lifetime", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(90), tried: Tried::No, choices: &[], note: "30 to 300 frames the fire field remains active." },
        ParamDef { key: "vent_damage", title: "Thermal vent damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(2), tried: Tried::No, choices: &[], note: "1 to 16 damage. 4 is one heart." },
        ParamDef { key: "spare_enemies", title: "Spare other enemies", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Stop added projectiles and fire fields from hitting other enemies." },
    ],
    heap_extra: 0x60000,
};

struct Arsenal {
    feint_chance: i32,
    feint_at: i32,
    feint_hold: i32,
    feint_slow_rate: f32,
    lock_chance: i32,
    lock_frames: i32,
    lock_beam_frames: i32,
    bolt_chance: i32,
    bolt_charge: i32,
    bolt_gap: i32,
    bolt_speed: f32,
    bolt_damage: i32,
    wave_chance: i32,
    wave_charge: i32,
    wave_speed: f32,
    wave_damage: i32,
    thunder_chance: i32,
    thunder_charge: i32,
    thunder_height: f32,
    thunder_drop_speed: f32,
    thunder_damage: i32,
    vent_chance: i32,
    vent_max_range: f32,
    vent_charge: i32,
    vent_life: i32,
    vent_damage: i32,
    spare_enemies: bool,
}

fn read(values: &[(String, J)], at: usize) -> Result<Arsenal, Fail> {
    let refuse = |why: &str| Refusal::new(Kind::BadValue, format!("{}: {why}", CARD.id)).at_change(at).at_card(CARD.id);
    let a: Arsenal = Arsenal {
        feint_chance: param_s32(&CARD, values, "feint_chance", at)?,
        feint_at: param_s32(&CARD, values, "feint_at", at)?,
        feint_hold: param_s32(&CARD, values, "feint_hold", at)?,
        feint_slow_rate: param_f32(&CARD, values, "feint_slow_rate", at)?,
        lock_chance: param_s32(&CARD, values, "lock_chance", at)?,
        lock_frames: param_s32(&CARD, values, "lock_frames", at)?,
        lock_beam_frames: param_s32(&CARD, values, "lock_beam_frames", at)?,
        bolt_chance: param_s32(&CARD, values, "bolt_chance", at)?,
        bolt_charge: param_s32(&CARD, values, "bolt_charge", at)?,
        bolt_gap: param_s32(&CARD, values, "bolt_gap", at)?,
        bolt_speed: param_f32(&CARD, values, "bolt_speed", at)?,
        bolt_damage: param_s32(&CARD, values, "bolt_damage", at)?,
        wave_chance: param_s32(&CARD, values, "wave_chance", at)?,
        wave_charge: param_s32(&CARD, values, "wave_charge", at)?,
        wave_speed: param_f32(&CARD, values, "wave_speed", at)?,
        wave_damage: param_s32(&CARD, values, "wave_damage", at)?,
        thunder_chance: param_s32(&CARD, values, "thunder_chance", at)?,
        thunder_charge: param_s32(&CARD, values, "thunder_charge", at)?,
        thunder_height: param_f32(&CARD, values, "thunder_height", at)?,
        thunder_drop_speed: param_f32(&CARD, values, "thunder_drop_speed", at)?,
        thunder_damage: param_s32(&CARD, values, "thunder_damage", at)?,
        vent_chance: param_s32(&CARD, values, "vent_chance", at)?,
        vent_max_range: param_f32(&CARD, values, "vent_max_range", at)?,
        vent_charge: param_s32(&CARD, values, "vent_charge", at)?,
        vent_life: param_s32(&CARD, values, "vent_life", at)?,
        vent_damage: param_s32(&CARD, values, "vent_damage", at)?,
        spare_enemies: param_bool(&CARD, values, "spare_enemies", at)?,
    };
    for c in [a.feint_chance, a.lock_chance, a.bolt_chance, a.wave_chance, a.thunder_chance, a.vent_chance] {
        if !(0..=100).contains(&c) {
            return Err(refuse("use 0 to 100 for every chance").into());
        }
    }
    if !(30..=300).contains(&a.lock_frames) || !(15..=120).contains(&a.lock_beam_frames) {
        return Err(refuse("use lock_frames 30..300 and lock_beam_frames 15..120").into());
    }
    if !(1..=30).contains(&a.feint_at) || !(MIN_TELL..=90).contains(&a.feint_hold) || !(0.02..=0.6).contains(&a.feint_slow_rate) {
        return Err(refuse("use feint_at 1..30, feint_hold 22..90, and feint_slow_rate 0.02..0.6").into());
    }
    for t in [a.bolt_charge, a.bolt_gap, a.wave_charge, a.thunder_charge, a.vent_charge] {
        if !(MIN_TELL..=120).contains(&t) {
            return Err(refuse("use 22 to 120 frames for every charge tell").into());
        }
    }
    if !(4.0..=30.0).contains(&a.bolt_speed) || !(4.0..=30.0).contains(&a.wave_speed) || !(2.0..=25.0).contains(&a.thunder_drop_speed) {
        return Err(refuse("use valid projectile speeds").into());
    }
    if !(1.5..=8.0).contains(&a.thunder_height) || !(1.0..=15.0).contains(&a.vent_max_range) || !(30..=300).contains(&a.vent_life) {
        return Err(refuse("use thunder_height 1.5..8.0, vent_max_range 1.0..15.0, and vent_life 30..300").into());
    }
    for d in [a.bolt_damage, a.wave_damage, a.thunder_damage, a.vent_damage] {
        if !(1..=16).contains(&d) {
            return Err(refuse("use 1 to 16 for every damage value").into());
        }
    }
    Ok(a)
}

fn ensure_beamos_brain(base_pack: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize) -> Result<(), Fail> {
    if st.ainbs.contains_key(BEAMOS_AI_FILE) {
        return Ok(());
    }
    let global: Vec<Entry> = read_global(rf, st)?;
    let ai_raw: &[u8] = &find_entry(&global, BEAMOS_AI_FILE)?.data;
    st.add_peer(BEAMOS_AI_FILE.to_string(), ai_raw.len());
    let mut a: Ainb = Ainb::parse(ai_raw)?;
    let title: String = format!("{}.root", n.enemy);
    retitle(&mut a, &title);
    let ai_dst: String = format!("AI/{}.root.ainb", n.enemy);
    st.ainbs.insert(BEAMOS_AI_FILE.to_string(), (ai_dst, a));

    let actor: String = pk::actor_file(&n.base);
    let ai_info_old: String = refd_opt(base_pack, &actor, &format!("Components/{AI_INFO_REF}"))
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no AIInfo", n.base)).at_change(at).at_card(CARD.id))?;
    let ai_info_new: String = st.ensure_byml(base_pack, &ai_info_old, n.new(&ai_info_old))?;
    if let Some((_, by)) = st.bymls.get_mut(&ai_info_old) {
        by.root.set("RootAIRef", Nd::Str(format!("Work/AI/Root/{}.root.ain", n.enemy)));
    }
    st.set_actor_ref(AI_INFO_REF, &ai_info_new);
    Ok(())
}

fn tune_fire_field(st: &mut State, projectile: &str, life: i32) -> Result<(), Fail> {
    let pack: &mut super::super::ExtraPack = st
        .extra_packs
        .iter_mut()
        .find(|p| p.actor == projectile)
        .ok_or(E::Format("beamos_arsenal: cloned fire field pack missing"))?;
    let actor_path: String = pk::actor_file(projectile);
    let gpt_ref: String = refd_opt(&pack.entries, &actor_path, "Components/GameParameterTableRef")
        .ok_or(E::Format("beamos_arsenal: fire field has no GameParameterTableRef"))?;
    let df_ref: String = refd_opt(&pack.entries, &gpt_ref, "Components/DungeonBossTwinrovaDamageFieldParam")
        .ok_or(E::Format("beamos_arsenal: fire field has no DungeonBossTwinrovaDamageFieldParam"))?;
    let sh_ref: String = refd_opt(&pack.entries, &actor_path, "Components/ShootableRef")
        .ok_or(E::Format("beamos_arsenal: fire field has no ShootableRef"))?;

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
        .ok_or(E::Format("beamos_arsenal: fire field GameParameterTable has no Components"))?
        .set("DungeonBossTwinrovaDamageFieldParam", Nd::Str(format!("?{new_df}")));
    sh_by.root.set("TimeKeepStationary", Nd::F32((life + 60) as f32));

    let actor_bytes: Vec<u8> = find_entry(&pack.entries, &actor_path)?.data.clone();
    let mut actor_by: By = By::parse(&actor_bytes)?;
    let comps: &mut Nd = actor_by.root.get_mut("Components").ok_or(E::Format("beamos_arsenal: fire field ActorParam has no Components"))?;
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

fn drawn(a: &mut Ainb, seed: &str, chance: i32, yes: usize, no: usize) -> Res<usize> {
    let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
    let gate: String = format!("{seed} gate");
    let mut s: Spec = hook::switch(&gate, roll, yes, no);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    a.add_node(&s)
}

fn busy_switch(a: &mut Ainb, seed: &str, cond: usize, yes: usize, no: usize) -> Res<usize> {
    let mut s: Spec = hook::switch(seed, cond, yes, no);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    a.add_node(&s)
}

fn copy_with_children(a: &mut Ainb, node: usize, seed: &str) -> Res<usize> {
    let kids: Vec<Plug> = a.params[node].group(CHILDREN).to_vec();
    let mut lone: Ainb = a.clone();
    for _ in &kids {
        lone.params[node].remove_plug(CHILDREN, 0)?;
    }
    let top: usize = graft(a, &lone, &[node], &format!("{seed} top"))?[0];
    for (at, mut plug) in kids.into_iter().enumerate() {
        let kid: usize = copy_sharing_sources(a, plug.a as usize, &format!("{seed} child {at}"))?;
        plug.a = kid as u32;
        a.params[top].add_plug(CHILDREN, at, plug)?;
    }
    Ok(top)
}

fn track_look(a: &mut Ainb, seed: &str) -> Res<usize> {
    let look: usize = a.twin(NODE_LOOK_POS, &format!("{seed} look"))?;
    let ik: usize = copy_with_children(a, NODE_LOOK_IK_ATK, &format!("{seed} ik"))?;
    a.add_node(&hook::both(seed, look, ik))
}

fn overheat_and_reset(a: &mut Ainb, seed: &str) -> Res<Vec<usize>> {
    let over: usize = a.twin(NODE_OVERHEAT_AS, &format!("{seed} overheat"))?;
    let reset: usize = copy_with_children(a, NODE_RESET_TARGET, &format!("{seed} reset"))?;
    Ok(vec![over, reset])
}

fn prepare_on_bone(a: &mut Ainb, seed: &str, slot: &str, bone: &str, pos: [f32; 3]) -> Res<usize> {
    let slot_k: Vec<u8> = gohma::key(a, slot);
    let bone_k: Vec<u8> = gohma::key(a, bone);
    a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", flag(true))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(1, "IsEnabledAttention", flag(false))
            .constant(1, "IsSetParentChildDependency", flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot_k)
            .constant(3, "TrackBoneName", bone_k)
            .constant(VEC3, "PreparePos", gohma::xyz(pos[0], pos[1], pos[2]))
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )
}

fn prepare_at_world(a: &mut Ainb, seed: &str, slot: &[u8], spot: usize, out_name: &str) -> Res<usize> {
    let world: Vec<u8> = gohma::key(a, "");
    let n: usize = a.add_node(
        &Spec::node(PREPARE_TARGET, seed)
            .prop(1, "IsSuccessOnPrepare", flag(true))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(0, "TargetSlot", s32_le(0))
            .idle(1, "IsEnabledAttention", flag(false))
            .idle(1, "IsSetParentChildDependency", flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot.to_vec())
            .constant(3, "TrackBoneName", world)
            .idle(VEC3, "PreparePos", vec![0; 12])
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )?;
    a.feed(n, VEC3, "PreparePos", spot, out_name)?;
    Ok(n)
}

fn shoot_from_bone(a: &mut Ainb, seed: &str, slot: &str, bone: &str, speed: f32, xz_only: bool) -> Res<usize> {
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = if xz_only {
        let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} pos")).spare(VEC3, "Position"))?;
        toward(a, &format!("{seed} dir"), true, (me, "Position"), (target, "LastUpdatedPos"))?
    } else {
        let bk: Vec<u8> = gohma::key(a, bone);
        let mtx: usize = bone_matrix(a, &format!("{seed} bone"), bk)?;
        let muzzle: usize = a.add_node(
            &Spec::query("QueryMathMtx34fToVec3fMat33f", &format!("{seed} muzzle"))
                .linked_ptr("Matrix34f", MAT34, mtx)
                .spare(VEC3, "Translation")
                .spare_ptr("Rotation", MAT33),
        )?;
        backup::feed(a, mtx, muzzle, "Mat34F")?;
        toward(a, &format!("{seed} dir"), false, (muzzle, "Translation"), (target, "LastUpdatedAttackPos"))?
    };
    let vel: usize = a.add_node(
        &Spec::query("QueryMathMulF32AndVector3f", &format!("{seed} vel"))
            .constant(2, "F32", f32_le(speed))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(vel, VEC3, "Vector", dir, "TargetDirection")?;
    let slot_k: Vec<u8> = gohma::key(a, slot);
    let fire: usize = a.add_node(
        &Spec::node(SHOOT, seed)
            .prop(1, "ExecuteEveryFrame", flag(false))
            .idle(0, "ActorIndex", s32_le(-1))
            .idle(0, "AddDamage", s32_le(0))
            .idle(0, "AttackParamAttackType", s32_le(1))
            .idle(0, "LayerSensor", s32_le(8))
            .idle(1, "IsAddBaseAttack", flag(false))
            .constant(1, "IsSetLayerSensorFromAffiliation", flag(true))
            .idle(2, "DamageRate", f32_le(1.0))
            .constant(3, "ActorName", slot_k)
            .idle(VEC3, "InitAngularVel", vec![0; 12])
            .idle(VEC3, "InitVel", vec![0; 12])
            .idle_ptr("ActorNameHash", U32_PTR)
            .idle_ptr("OverwriteParam", OVERWRITE),
    )?;
    a.feed(fire, VEC3, "InitVel", vel, "Vector")?;
    Ok(fire)
}

fn shoot_const_vel(a: &mut Ainb, seed: &str, slot: &[u8], vel: [f32; 3]) -> Res<usize> {
    let n: usize = gohma::shoot_beam(a, seed, slot)?;
    let g: usize = a.find_in(n, VEC3, "InitVel").ok_or(E::Format("beamos_arsenal: shot has no InitVel"))?;
    a.set_in_val(VEC3, g, &gohma::xyz(vel[0], vel[1], vel[2]))?;
    a.set_in_flags(VEC3, g, CONST)?;
    Ok(n)
}

fn add_feint(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<()> {
    let wind: usize = a.add_node(&counter(&format!("{seed} wind"), cfg.feint_at as f32))?;
    let hold_t: usize = a.add_node(&counter(&format!("{seed} hold"), cfg.feint_hold as f32))?;
    let slow: usize = a.add_node(&rate(&format!("{seed} slow"), cfg.feint_slow_rate))?;
    let held: usize = a.add_node(&timed(&format!("{seed} held"), &[hold_t, slow]))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} after")))?;
    let timing: usize = a.add_node(&run_of(&format!("{seed} timing"), &[wind, held, after], false))?;
    let plain: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} plain")))?;
    let side: usize = drawn(a, seed, cfg.feint_chance, timing, plain)?;
    let wrapped: usize = a.add_node(&timed(&format!("{seed} wrap"), &[NODE_PREPARE_AS, side]))?;
    let slot: usize = a.params[NODE_PREPARE_UPDATE]
        .plugs
        .iter()
        .position(|p| p.a as usize == NODE_PREPARE_AS)
        .ok_or(E::Format("beamos_arsenal: PrepareAttack plug missing in Node 186"))?;
    a.params[NODE_PREPARE_UPDATE].plugs[slot].a = wrapped as u32;
    Ok(())
}

fn build_bolt_branch(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<usize> {
    let prep_cmd: u32 = a.pool.add("PrepareAttack");
    let empty: u32 = a.pool.add("");
    let t1: usize = a.add_node(&counter(&format!("{seed} t1"), cfg.bolt_charge as f32))?;
    let p1: usize = a.add_node(&build_play(&format!("{seed} p1"), prep_cmd, empty, false))?;
    let l1: usize = track_look(a, &format!("{seed} l1"))?;
    let r1: usize = prepare_on_bone(a, &format!("{seed} r1"), BOLT_SLOT, EYE_BONE, [0.0, 0.0, 0.0])?;
    let c1: usize = a.add_node(&timed(&format!("{seed} c1"), &[t1, p1, l1, r1]))?;
    let s1: usize = shoot_from_bone(a, &format!("{seed} s1"), BOLT_SLOT, EYE_BONE, cfg.bolt_speed, false)?;

    let t2: usize = a.add_node(&counter(&format!("{seed} t2"), cfg.bolt_gap as f32))?;
    let p2: usize = a.add_node(&build_play(&format!("{seed} p2"), prep_cmd, empty, false))?;
    let l2: usize = track_look(a, &format!("{seed} l2"))?;
    let r2: usize = prepare_on_bone(a, &format!("{seed} r2"), BOLT_SLOT, EYE_BONE, [0.0, 0.0, 0.0])?;
    let c2: usize = a.add_node(&timed(&format!("{seed} c2"), &[t2, p2, l2, r2]))?;
    let s2: usize = shoot_from_bone(a, &format!("{seed} s2"), BOLT_SLOT, EYE_BONE, cfg.bolt_speed, false)?;

    let mut steps: Vec<usize> = vec![c1, s1, c2, s2];
    steps.extend(overheat_and_reset(a, &format!("{seed} end"))?);
    hook::sequence(a, seed, &steps)
}

fn build_wave_branch(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<usize> {
    let prep_cmd: u32 = a.pool.add("PrepareAttack");
    let empty: u32 = a.pool.add("");
    let t1: usize = a.add_node(&counter(&format!("{seed} t"), cfg.wave_charge as f32))?;
    let p1: usize = a.add_node(&build_play(&format!("{seed} p"), prep_cmd, empty, false))?;
    let l1: usize = track_look(a, &format!("{seed} l"))?;
    let r1: usize = prepare_on_bone(a, &format!("{seed} r"), WAVE_SLOT, ROOT_BONE, [0.0, 0.0, 0.4])?;
    let c1: usize = a.add_node(&timed(&format!("{seed} c"), &[t1, p1, l1, r1]))?;
    let s1: usize = shoot_from_bone(a, &format!("{seed} s"), WAVE_SLOT, ROOT_BONE, cfg.wave_speed, true)?;

    let mut steps: Vec<usize> = vec![c1, s1];
    steps.extend(overheat_and_reset(a, &format!("{seed} end"))?);
    hook::sequence(a, seed, &steps)
}

fn build_thunder_branch(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<usize> {
    let slot: Vec<u8> = gohma::key(a, THUNDER_SLOT);
    let prep_cmd: u32 = a.pool.add("PrepareAttack");
    let empty: u32 = a.pool.add("");
    let t1: usize = a.add_node(&counter(&format!("{seed} t"), cfg.thunder_charge as f32))?;
    let p1: usize = a.add_node(&build_play(&format!("{seed} p"), prep_cmd, empty, false))?;
    let l1: usize = track_look(a, &format!("{seed} l"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    a.set_prop_bool(target, "OutputOnlyOnEnter", true)?;
    let spot: usize = a.add_node(
        &Spec::query("QueryMathAddVector3f", &format!("{seed} spot"))
            .idle(VEC3, "InputA", vec![0; 12])
            .constant(VEC3, "InputB", gohma::xyz(0.0, cfg.thunder_height, 0.0))
            .out(VEC3, "Result"),
    )?;
    a.feed(spot, VEC3, "InputA", target, "LastUpdatedPos")?;
    let r1: usize = prepare_at_world(a, &format!("{seed} r"), &slot, spot, "Result")?;
    let h1: usize = gohma::hold_start(a, &format!("{seed} h"), &slot, spot, "Result")?;
    let c1: usize = a.add_node(&timed(&format!("{seed} c"), &[t1, p1, l1, r1, h1]))?;
    let s1: usize = shoot_const_vel(a, &format!("{seed} s"), &slot, [0.0, -cfg.thunder_drop_speed, 0.0])?;
    let f1: usize = a.add_node(&counter(&format!("{seed} f"), 24.0))?;

    let mut steps: Vec<usize> = vec![c1, s1, f1];
    steps.extend(overheat_and_reset(a, &format!("{seed} end"))?);
    hook::sequence(a, seed, &steps)
}

fn build_vent_branch(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<usize> {
    let slot: Vec<u8> = gohma::key(a, VENT_SLOT);
    let prep_cmd: u32 = a.pool.add("PrepareAttack");
    let empty: u32 = a.pool.add("");
    let t1: usize = a.add_node(&counter(&format!("{seed} t"), cfg.vent_charge as f32))?;
    let p1: usize = a.add_node(&build_play(&format!("{seed} p"), prep_cmd, empty, false))?;
    let l1: usize = track_look(a, &format!("{seed} l"))?;
    let spot: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} pos")).spare(VEC3, "Position"))?;
    let r1: usize = prepare_at_world(a, &format!("{seed} r"), &slot, spot, "Position")?;
    let h1: usize = gohma::hold_start(a, &format!("{seed} h"), &slot, spot, "Position")?;
    let c1: usize = a.add_node(&timed(&format!("{seed} c"), &[t1, p1, l1, r1, h1]))?;
    let s1: usize = shoot_const_vel(a, &format!("{seed} s"), &slot, [0.0, 0.0, 0.0])?;

    let mut steps: Vec<usize> = vec![c1, s1];
    steps.extend(overheat_and_reset(a, &format!("{seed} end"))?);
    hook::sequence(a, seed, &steps)
}

fn close_enough(a: &mut Ainb, seed: &str, max_range: f32) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} self")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} dist"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let cmp: usize = a.add_node(
        &Spec::query("QueryMathLessOrEqualF32", seed)
            .idle(2, "F32", f32_le(0.0))
            .constant(2, "F32Base", f32_le(max_range))
            .out(1, "Bool"),
    )?;
    a.feed(cmp, 2, "F32", dir, "TargetDistance")?;
    Ok(cmp)
}

fn in_sight_range(a: &mut Ainb, seed: &str) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} self")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} dist"), false, (me, "Position"), (target, "LastUpdatedPos"))?;
    let sight: usize = a.twin(NODE_SIGHT_PARAM, &format!("{seed} sight"))?;
    let cmp: usize = a.add_node(
        &Spec::query("QueryMathLessOrEqualF32", seed)
            .idle(2, "F32", f32_le(0.0))
            .idle(2, "F32Base", f32_le(0.0))
            .out(1, "Bool"),
    )?;
    a.feed(cmp, 2, "F32", dir, "TargetDistance")?;
    a.feed(cmp, 2, "F32Base", sight, "DiscoverHorizontalRange")?;
    Ok(cmp)
}

fn sleep_prepared_node(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<usize> {
    let held: usize = a.add_node(&Spec::query(HAS_PREPARED, &format!("{seed} held")).out(1, "HasPreparedActor").spare_ptr("ActorNameHash", U32_PTR))?;
    let mut sleep: usize = a.add_node(&Spec::node(SLEEP_PREPARED, &format!("{seed} sleep")).prop(1, "ExecuteEveryFrame", flag(false)))?;
    for (slot, chance) in [(THUNDER_SLOT, cfg.thunder_chance), (VENT_SLOT, cfg.vent_chance)] {
        if chance > 0 {
            let slot_k: Vec<u8> = gohma::key(a, slot);
            let named: usize = gohma::sleep_beam(a, &format!("{seed} {slot} named"), &slot_k)?;
            sleep = a.add_node(&hook::both(&format!("{seed} {slot} sleep"), named, sleep))?;
        }
    }
    let none: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} none")))?;
    a.add_node(&hook::switch(seed, held, sleep, none))
}

fn build_lock_beam_branch(a: &mut Ainb, seed: &str, cfg: &Arsenal) -> Res<usize> {
    let pwr: usize = a.twin(NODE_BEAM_POWER, &format!("{seed} pwr"))?;
    let hit: usize = a.twin(NODE_BEAM_HIT, &format!("{seed} hit"))?;
    let ret: usize = a.twin(NODE_RETIRE_STATE, &format!("{seed} ret"))?;
    let rfl: usize = a.twin(NODE_BEAM_REFLECT, &format!("{seed} rfl"))?;
    let reset_a: usize = a.add_node(&hook::both(&format!("{seed} ra"), pwr, hit))?;
    let reset_b: usize = a.add_node(&hook::both(&format!("{seed} rb"), ret, rfl))?;
    let reset: usize = a.add_node(&hook::both(&format!("{seed} reset"), reset_a, reset_b))?;

    let cap: usize = a.add_node(&counter(&format!("{seed} cap"), cfg.lock_frames as f32))?;
    let blink_cmd: u32 = a.pool.add("DieBlink");
    let empty: u32 = a.pool.add("");
    let blink_play: usize = a.add_node(&build_play(&format!("{seed} blink play"), blink_cmd, empty, true))?;
    let blink: usize = a.add_node(
        &Spec::node("SelectorGenericRepeatChild", &format!("{seed} blink"))
            .prop(1, "ForceChangeChild", flag(false))
            .prop(1, "NoChangeWhenChildIsBusy", flag(false))
            .prop(1, "SelectChildOnEnterOnly", flag(false))
            .kid(blink_play, "Child"),
    )?;
    let look: usize = track_look(a, &format!("{seed} look"))?;
    let in_range: usize = in_sight_range(a, &format!("{seed} in_range"))?;
    let stay: usize = a.add_node(&counter(&format!("{seed} stay"), 9999.0))?;
    let left: usize = a.add_node(&counter(&format!("{seed} left"), 1.0))?;
    let watch: usize = a.add_node(&hook::switch(&format!("{seed} watch"), in_range, stay, left))?;
    let lock_phase: usize = a.add_node(&timed(&format!("{seed} lock"), &[cap, blink, look, watch]))?;

    let beam_as: usize = a.twin(NODE_BEAM_AS, &format!("{seed} beam_as"))?;
    let beam_on: usize = a.twin(NODE_BEAM_ON, &format!("{seed} beam_on"))?;
    let fire_start: usize = a.add_node(&hook::both(&format!("{seed} start"), beam_as, beam_on))?;
    let hold_t: usize = a.add_node(&counter(&format!("{seed} hold_t"), cfg.lock_beam_frames as f32))?;
    let hold_ik: usize = copy_with_children(a, NODE_LOOK_IK_ATK, &format!("{seed} hold_ik"))?;
    let fire_hold: usize = a.add_node(&timed(&format!("{seed} hold"), &[hold_t, hold_ik]))?;
    let beam_off: usize = a.twin(NODE_BEAM_OFF, &format!("{seed} beam_off"))?;

    let mut steps: Vec<usize> = vec![reset, lock_phase, fire_start, fire_hold, beam_off];
    steps.extend(overheat_and_reset(a, &format!("{seed} end"))?);
    hook::sequence(a, seed, &steps)
}

fn attach_cleanup(a: &mut Ainb, seed: &str, cfg: &Arsenal, any_proj: bool) -> Res<()> {
    let empty: u32 = a.pool.add("");
    if any_proj {
        for (label, parent) in [("leave", NODE_LEAVE_ATTACK), ("stun", NODE_STUN_ENTER)] {
            let clean: usize = sleep_prepared_node(a, &format!("{seed} {label}"), cfg)?;
            let count: usize = a.params[parent].pl[CHILDREN][0] as usize;
            a.params[parent].add_plug(CHILDREN, count, Plug { a: clean as u32, b: empty, extra: Vec::new() })?;
        }
        let death_clean: usize = sleep_prepared_node(a, &format!("{seed} death"), cfg)?;
        a.params[NODE_DEATH_SEQ].add_plug(CHILDREN, 0, Plug { a: death_clean as u32, b: empty, extra: Vec::new() })?;
    }
    if cfg.lock_chance > 0 {
        let leave_off: usize = a.twin(NODE_BEAM_OFF, &format!("{seed} leave_beam_off"))?;
        let count: usize = a.params[NODE_LEAVE_ATTACK].pl[CHILDREN][0] as usize;
        a.params[NODE_LEAVE_ATTACK].add_plug(CHILDREN, count, Plug { a: leave_off as u32, b: empty, extra: Vec::new() })?;
        let death_off: usize = a.twin(NODE_BEAM_OFF, &format!("{seed} death_beam_off"))?;
        a.params[NODE_DEATH_SEQ].add_plug(CHILDREN, 0, Plug { a: death_off as u32, b: empty, extra: Vec::new() })?;
    }
    Ok(())
}

pub(super) fn apply(base_pack: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let cfg: Arsenal = read(values, at)?;
    let any_proj: bool = cfg.bolt_chance > 0 || cfg.wave_chance > 0 || cfg.thunder_chance > 0 || cfg.vent_chance > 0;
    let any_extra: bool = any_proj || cfg.lock_chance > 0;
    if cfg.feint_chance == 0 && !any_extra {
        return Ok(());
    }
    ensure_beamos_brain(base_pack, rf, n, st, at)?;

    if cfg.bolt_chance > 0 {
        let proj: String = derived_projectile_name(BOLT_PROJ, &n.enemy, "");
        let conv: Conversion = Conversion {
            element: "fire",
            damage: cfg.bolt_damage,
            elink_user: BOLT_ELINK,
            spare_enemies: false,
            survive_water: true,
            ..Conversion::default()
        };
        clone_projectile(&CARD, rf, st, at, BOLT_PROJ, &proj, 50.0, 1.0, 1.0, 0, &conv)?;
        append_shooter_slot(&CARD, base_pack, rf, n, st, at, BOLT_DONOR, BOLT_PROJ, &proj, Some(BOLT_SLOT))?;
    }
    if cfg.wave_chance > 0 {
        let proj: String = derived_projectile_name(WAVE_PROJ, &n.enemy, "");
        let conv: Conversion = Conversion {
            damage: cfg.wave_damage,
            spare_enemies: cfg.spare_enemies,
            ..Conversion::default()
        };
        clone_projectile(&CARD, rf, st, at, WAVE_PROJ, &proj, 50.0, 1.0, 1.0, 0, &conv)?;
        append_shooter_slot(&CARD, base_pack, rf, n, st, at, WAVE_DONOR, WAVE_PROJ, &proj, Some(WAVE_SLOT))?;
    }
    if cfg.thunder_chance > 0 {
        let proj: String = derived_projectile_name(THUNDER_PROJ, &n.enemy, "");
        let conv: Conversion = Conversion {
            damage: cfg.thunder_damage,
            spare_enemies: cfg.spare_enemies,
            ignore_water: true,
            ..Conversion::default()
        };
        clone_projectile(&CARD, rf, st, at, THUNDER_PROJ, &proj, 50.0, 1.0, 1.0, 0, &conv)?;
        free_spawned_from_water(&CARD, rf, st, at, THUNDER_PROJ, &proj)?;
        append_shooter_slot(&CARD, base_pack, rf, n, st, at, THUNDER_DONOR, THUNDER_PROJ, &proj, Some(THUNDER_SLOT))?;
    }
    if cfg.vent_chance > 0 {
        let proj: String = derived_projectile_name(VENT_PROJ, &n.enemy, "");
        let conv: Conversion = Conversion {
            damage: cfg.vent_damage,
            spare_enemies: false,
            ..Conversion::default()
        };
        clone_projectile(&CARD, rf, st, at, VENT_PROJ, &proj, 50.0, 1.0, 1.0, 0, &conv)?;
        tune_fire_field(st, &proj, cfg.vent_life)?;
        append_shooter_slot(&CARD, base_pack, rf, n, st, at, VENT_DONOR, VENT_PROJ, &proj, Some(VENT_SLOT))?;
    }

    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(BEAMOS_AI_FILE).ok_or(E::Format("beamos_arsenal: brain missing"))?;
    let seed: String = format!("{} arsenal", n.enemy);
    if cfg.feint_chance > 0 {
        add_feint(a, &format!("{seed} feint"), &cfg)?;
    }
    if any_extra {
        let mut dispatch: usize = NODE_ATTACK_SEQ;
        if cfg.lock_chance > 0 {
            let l: usize = build_lock_beam_branch(a, &format!("{seed} lock"), &cfg)?;
            dispatch = drawn(a, &format!("{seed} lock draw"), cfg.lock_chance, l, dispatch)?;
        }
        if cfg.bolt_chance > 0 {
            let b: usize = build_bolt_branch(a, &format!("{seed} bolt"), &cfg)?;
            dispatch = drawn(a, &format!("{seed} bolt draw"), cfg.bolt_chance, b, dispatch)?;
        }
        if cfg.wave_chance > 0 {
            let w: usize = build_wave_branch(a, &format!("{seed} wave"), &cfg)?;
            dispatch = drawn(a, &format!("{seed} wave draw"), cfg.wave_chance, w, dispatch)?;
        }
        if cfg.thunder_chance > 0 {
            let t: usize = build_thunder_branch(a, &format!("{seed} thunder"), &cfg)?;
            dispatch = drawn(a, &format!("{seed} thunder draw"), cfg.thunder_chance, t, dispatch)?;
        }
        if cfg.vent_chance > 0 {
            let v: usize = build_vent_branch(a, &format!("{seed} vent"), &cfg)?;
            let near: usize = close_enough(a, &format!("{seed} vent near"), cfg.vent_max_range)?;
            let roll: usize = a.add_node(&build_draw(&format!("{seed} vent roll"), cfg.vent_chance))?;
            let near_and_rolled: usize = a.add_node(
                &Spec::query(AND, &format!("{seed} vent near and rolled"))
                    .linked(1, "ValueA", near, 0)
                    .linked(1, "ValueB", roll, 0)
                    .out(1, "Result"),
            )?;
            dispatch = busy_switch(a, &format!("{seed} vent gate"), near_and_rolled, v, dispatch)?;
        }
        a.set_prop_bool(NODE_ATTACK_SEQ, "IsLoop", false)?;
        let looped: usize = a.add_node(&run_of(&format!("{seed} loop"), &[dispatch], true))?;
        let update_slot: usize = a.params[NODE_ATTACK_STATE]
            .plugs
            .iter()
            .position(|p| p.a as usize == NODE_ATTACK_SEQ)
            .ok_or(E::Format("beamos_arsenal: Attack State Update plug missing"))?;
        a.params[NODE_ATTACK_STATE].plugs[update_slot].a = looped as u32;
        attach_cleanup(a, &format!("{seed} clean"), &cfg, any_proj)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::audit;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Recipe};

    const VANILLA_NODES: usize = 256;

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn base_pack(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Beamos")).unwrap()).unwrap()
    }

    #[test]
    fn feat_beamos_arsenal_builds_clean_graph_and_slots_on_vanilla_and_long_range() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = base_pack(&mut rf);
        let r: Recipe = parse(include_str!("../../../../../../data/behaviors/Enemy_Beamos.json")).unwrap();
        let off: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(off.extra_packs.is_empty());

        let mut layers: crate::fight::recipe::Layers = crate::fight::recipe::Layers::default();
        layers.enhanced = true;
        let on_r: Recipe = layers.resolve(&r).unwrap();
        let on: Applied = apply_recipe(&es, &on_r, &mut rf).unwrap();
        assert!(on.extra_packs.is_empty());
        let brain: &Entry = find_entry(&on.entries, "AI/Enemy_Beamos_Ootrr.root.ainb").unwrap();
        let g: Ainb = Ainb::parse(&brain.data).unwrap();
        assert!(audit(&g).is_empty(), "{:?}", audit(&g));
        assert_eq!(g.write().unwrap(), brain.data);
        assert_eq!(g.prop_bool(NODE_ATTACK_SEQ, "IsLoop"), Some(false));
        for i in std::iter::once(NODE_ATTACK_SEQ).chain(VANILLA_NODES..g.els.len()) {
            assert!(g.parents_of(i).len() <= 1, "node {i} {} {:?}", g.el_name(i), g.parents_of(i));
        }

        let lr_r: Recipe = parse(include_str!("../../../../../../data/behaviors/Enemy_C_BeamosLongRange.json")).unwrap();
        let lr_on_r: Recipe = lr_r.resolve_layers(Some(&r), true, false, &[]).unwrap();
        let lr_on: Applied = apply_recipe(&es, &lr_on_r, &mut rf).unwrap();
        assert!(lr_on.extra_packs.is_empty());
        let lr_brain: &Entry = find_entry(&lr_on.entries, "AI/Enemy_C_BeamosLongRange.root.ainb").unwrap();
        let lr_g: Ainb = Ainb::parse(&lr_brain.data).unwrap();
        assert!(audit(&lr_g).is_empty(), "{:?}", audit(&lr_g));
    }

    #[test]
    fn feat_beamos_arsenal_refuses_bad_values_and_allows_zero_noop() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = base_pack(&mut rf);
        let mk = |values: Vec<(&str, J)>| -> Recipe {
            let mut r: Recipe = parse(r#"{"format":2,"enemy":"Enemy_Beamos","base":"Enemy_Beamos","changes":[]}"#).unwrap();
            r.changes = vec![Change::Behavior {
                id: "b".to_string(),
                card: CARD.id.to_string(),
                values: values.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            }];
            r
        };
        for bad in [
            vec![("feint_chance", J::Int(101))],
            vec![("feint_hold", J::Int(10))],
            vec![("bolt_charge", J::Int(21))],
            vec![("vent_life", J::Int(10))],
            vec![("thunder_damage", J::Int(0))],
        ] {
            assert!(matches!(apply_recipe(&es, &mk(bad.clone()), &mut rf), Err(Fail::Refused(_))), "{bad:?}");
        }
        let zero: Vec<(&str, J)> = vec![
            ("feint_chance", J::Int(0)),
            ("bolt_chance", J::Int(0)),
            ("wave_chance", J::Int(0)),
            ("thunder_chance", J::Int(0)),
            ("vent_chance", J::Int(0)),
        ];
        let ap: Applied = apply_recipe(&es, &mk(zero), &mut rf).unwrap();
        assert!(ap.extra_packs.is_empty());
    }
}
