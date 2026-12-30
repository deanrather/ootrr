use super::*;

const F32: usize = 2;
const VEC3: usize = 4;
const VERB_WAIT: i32 = 1;
const VERB_DISCOVERED: i32 = 6;
const VERB_BATTLE: i32 = 12;
const MOVE_SLOT: i32 = 1;
const NODE_WAIT: usize = 0;
const NODE_SET_DISCOVERED: usize = 2;
const NODE_STAND_UP: usize = 3;
const NODE_SET_BATTLE: usize = 4;
const NODE_FOUND_SEQ: usize = 11;
const NODE_VERB_SEL: usize = 39;
const STATUS_SEL: &str = "SelectorBSACurrentActionSeqStatus";
const VERB_SEL: &str = "SelectorBSABrainVerbUpdater";
const VERB_SETTER: &str = "OneShotBSABrainVerbSetter";
const CLEAR_SLOT: &str = "OneShotTargetClearSlotInfo";
const MANUAL_BGM: &str = "OneShotManualSetBattlePresentation";
const SET_TARGET: &str = "OneShotTargetSetFromPosAndRot";
const ROTATION: &str = "const sead::Matrix33f";
const ACTOR_LINK: &str = "game::actor::ActorLinkBase";
const HIT: &str = "QueryLifeIsExternalDamaged";
const HIT_RETURN: &str = "QueryBSAIsReturnFromInterruptThisFrame";
const ATTACKER: &str = "QueryGetLastExternalDamageData";
const ATTACKER_VALID: i16 = 2;
const SET_ACTOR: &str = "OneShotTargetSetFromActor";
const TRACK_ACTOR: &str = "OneShotPerceptionRequestTrackPerceiveData";
const IS_ACTOR: &str = "QueryCheckActorFileName";
const PLAYERS: [&str; 2] = ["Player_Child", "Player_Adult"];
const BATTLE_SLOT: i32 = 0;
const SENSE_SIGHT: i32 = 1;
const WAIT_ASC: &str = "Game/BSA/ActionSeqContainer/Enemy_IronKnuckle_Wait.game__bsa__ActionSeqContainer.bgyml";
const ASC_WAIT: u32 = 3229853217;
const ASC_SIT: u32 = 2767881933;
const ASC_MOVE_SLOT: u32 = 3356264407;
const ASC_SEQUENTIAL: u32 = 3780030154;
const LABEL_MOVE: u32 = 3426873474;
const LABEL_PAUSE: u32 = 3024116570;
const ARRIVE_DISTANCE: f32 = 1.8;
const RUN_DISTANCE: f32 = 20.0;
const PAUSE_FRAMES: f32 = 60.0;
const PAUSE_RANDOM_FRAMES: f32 = 60.0;
const SIMPLE_ONLY: [&str; 5] = ["ActionVerbVariation", "NotUseMoveControlSequence", "PosOffsetType", "PosOffsetrty", "SetTargetPosOnEnterOnly"];
const VERB_ONLY: [&str; 3] = ["ActionSlot", "ActionVerb", "UsePathfinding"];

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "knuckle_roam",
    name: "Iron Knuckle Standing Roam",
    summary: "Replace the seated Iron Knuckle idle with a standing walk-and-pause loop around home, enter battle immediately on sight or when hit, and disengage past a leash distance.",
    params: &[
        ParamDef { key: "enabled", title: "Roam Instead Of Sitting", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "" },
        ParamDef { key: "roam_radius", title: "Roam Reach On Each Axis", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.0), tried: Tried::No, choices: &[], note: "" },
        ParamDef { key: "leash_distance", title: "Disengage Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(18.0), tried: Tried::No, choices: &[], note: "Keep this above the perception range." },
    ],
    heap_extra: 0x8000,
};

pub(super) fn kid(a: &Ainb, el: usize, at: usize) -> Option<usize> {
    a.params[el].group(2).get(at).map(|p| p.a as usize)
}

pub(super) fn set_kid(a: &mut Ainb, el: usize, at: usize, to: usize) {
    let base: usize = a.params[el].pl[2][1] as usize;
    a.params[el].plugs[base + at].a = to as u32;
}

fn moved() -> E {
    E::Format("knuckle_roam: Iron Knuckle brain nodes moved")
}

fn check_brain(a: &Ainb) -> Res<()> {
    if a.els.len() <= NODE_VERB_SEL
        || a.el_name(NODE_WAIT) != STATUS_SEL
        || a.el_name(NODE_VERB_SEL) != VERB_SEL
        || a.el_name(NODE_SET_DISCOVERED) != VERB_SETTER
        || a.prop_s32(NODE_SET_DISCOVERED, "BrainVerb") != Some(VERB_DISCOVERED)
        || a.el_name(NODE_SET_BATTLE) != VERB_SETTER
        || a.prop_s32(NODE_SET_BATTLE, "BrainVerb") != Some(VERB_BATTLE)
        || kid(a, NODE_VERB_SEL, 0) != Some(NODE_WAIT)
        || kid(a, NODE_VERB_SEL, 1) != Some(KNUCKLE_NODE_BATTLE_PAR)
        || kid(a, NODE_WAIT, 2) != Some(NODE_SET_DISCOVERED)
        || kid(a, NODE_WAIT, 3) != Some(NODE_SET_DISCOVERED)
        || kid(a, NODE_FOUND_SEQ, 1) != Some(NODE_STAND_UP)
        || a.el_name(KNUCKLE_NODE_DUMMY) != "ExecuteGenericDummyAction"
    {
        return Err(moved());
    }
    Ok(())
}

fn room_disengage(a: &Ainb) -> Option<(usize, usize)> {
    let sel: usize = a.params[KNUCKLE_NODE_BATTLE_PAR].group(2).last().map(|p| p.a as usize)?;
    let clears: bool = kid(a, sel, 0).and_then(|seq| kid(a, seq, 0)).is_some_and(|el| a.el_name(el) == CLEAR_SLOT);
    if a.el_type(sel) != BOOL_SEL_TY || !clears {
        return None;
    }
    let src: i16 = a.find_in(sel, BOOL, "Input").and_then(|g| a.input(BOOL, g)).map(|x| x.src)?;
    let blocked: usize = usize::try_from(src).ok()?;
    Some((sel, blocked))
}

fn steps(a: &mut Ainb, seed: &str, kids: &[usize]) -> Res<usize> {
    let mut spec: Spec<'_> = Spec::composite(SEQ_TY, seed)
        .prop(0, "BusyPolicy", i_bytes(0))
        .prop(0, "NumLoop", i_bytes(0))
        .prop(0, "PlayPolicy", i_bytes(0))
        .prop(0, "ResultPolicy", i_bytes(0))
        .prop(1, "IsDelayJudge", b_bytes(false))
        .prop(1, "IsLoop", b_bytes(false))
        .prop(1, "IsUpdateNextInFrame", b_bytes(true));
    for el in kids {
        spec = spec.kid(*el, "");
    }
    a.add_node(&spec)
}

fn force_verb(a: &mut Ainb, seed: &str, verb: i32) -> Res<usize> {
    a.add_node(
        &Spec::node(VERB_SETTER, seed)
            .prop(0, "BrainVerb", i_bytes(verb))
            .prop(1, "ExecuteEveryFrame", b_bytes(false))
            .constant(1, "ForceActionSequenceChange", b_bytes(true)),
    )
}

pub(super) fn disengage(a: &mut Ainb, prefix: &str) -> Res<usize> {
    let clear: usize = a.add_node(
        &Spec::node(CLEAR_SLOT, &format!("{prefix}#clear_slot0"))
            .prop(1, "ExecuteEveryFrame", b_bytes(false))
            .constant(0, "TargetSlot", i_bytes(BATTLE_SLOT)),
    )?;
    let set_wait: usize = force_verb(a, &format!("{prefix}#set_wait"), VERB_WAIT)?;
    steps(a, &format!("{prefix}#disengage"), &[clear, set_wait])
}

fn add_battle_kid(a: &mut Ainb, el: usize) -> Res<()> {
    let empty_name: u32 = a.pool.add("");
    let len: usize = a.params[KNUCKLE_NODE_BATTLE_PAR].group(2).len();
    a.params[KNUCKLE_NODE_BATTLE_PAR].add_plug(2, len, Plug { a: el as u32, b: empty_name, extra: Vec::new() })
}

fn bool_pair(a: &mut Ainb, class: &str, seed: &str, x: (usize, i16), y: (usize, i16)) -> Res<usize> {
    a.add_node(&Spec::query(class, seed).linked(BOOL, "ValueA", x.0, x.1).linked(BOOL, "ValueB", y.0, y.1).out(BOOL, "Result"))
}

fn attacker_is_link(a: &mut Ainb, attacker: usize) -> Res<usize> {
    let mut is: [usize; 2] = [0; 2];
    for (slot, name) in is.iter_mut().zip(PLAYERS) {
        let file: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
        *slot = a.add_node(
            &Spec::query(IS_ACTOR, &format!("knuckle_roam#is_{name}"))
                .constant(STR_KIND, "ActorFileName", file)
                .linked_ptr("Actor", ACTOR_LINK, attacker)
                .out(BOOL, "Bool"),
        )?;
    }
    bool_pair(a, "QueryLogicalDisjunction", "knuckle_roam#by_link", (is[0], 0), (is[1], 0))
}

fn damage_wake(a: &mut Ainb, far: usize) -> Res<usize> {
    let hit: usize = a.add_node(&Spec::query(HIT, "knuckle_roam#hit").out(BOOL, "Bool"))?;
    let mut recovered: Spec<'_> = Spec::node(HIT_RETURN, "knuckle_roam#hit_return")
        .prop(1, "DamageReactionOnly", b_bytes(true))
        .prop(1, "EnableChemicalDamageReaction", b_bytes(false))
        .prop(1, "OutputOnlyOnEnter", b_bytes(false))
        .out(BOOL, "Bool");
    recovered.role = QUERY;
    let hit_return: usize = a.add_node(&recovered)?;
    let hurt: usize = bool_pair(a, "QueryLogicalDisjunction", "knuckle_roam#hurt", (hit, 0), (hit_return, 0))?;
    let attacker: usize = a.add_node(
        &Spec::query(ATTACKER, "knuckle_roam#attacker")
            .idle(0, "DamageAttr", i_bytes(0))
            .out(0, "AttackerAffiliation")
            .spare(0, "DamageIntensity")
            .spare(0, "DamageRepresentativeActorLastAffiliation")
            .spare(0, "KnockbackIntensity")
            .spare(1, "IsDamagedFromShootable")
            .spare(1, "IsOnDamageAttribute")
            .out(1, "IsValidAttackerActorLink")
            .spare(1, "IsValidAttackerPos")
            .spare(1, "IsValidDamagePos")
            .spare(1, "IsValidKnockbackIntensity")
            .spare(VEC3, "AttackerPos")
            .spare(VEC3, "DamagePos")
            .out_ptr("AttackerActorLink", ACTOR_LINK),
    )?;
    let foe: usize = a.add_node(&Spec::query("QueryAffiliationIsTargetAffiliation", "knuckle_roam#foe").linked(0, "Affiliation", attacker, 0).out(BOOL, "IsTarget"))?;
    let near: usize = a.add_node(&Spec::query("QueryInvertBool", "knuckle_roam#near").linked(BOOL, "Bool", far, 0).out(BOOL, "Bool"))?;
    let hurt_by_foe: usize = bool_pair(a, "QueryLogicalConjunction", "knuckle_roam#hurt_by_foe", (hurt, 0), (foe, 0))?;
    let provoked: usize = bool_pair(a, "QueryLogicalConjunction", "knuckle_roam#provoked", (hurt_by_foe, 0), (near, 0))?;

    let set_link: usize = a.add_node(
        &Spec::node(SET_ACTOR, "knuckle_roam#target_attacker")
            .prop(1, "ExecuteEveryFrame", b_bytes(false))
            .constant(0, "SenseType", i_bytes(SENSE_SIGHT))
            .constant(0, "TargetSlot", i_bytes(BATTLE_SLOT))
            .constant(1, "IsUpdateFromActorLink", b_bytes(false))
            .linked_ptr("TargetActor", ACTOR_LINK, attacker),
    )?;
    let track: usize = a.add_node(
        &Spec::node(TRACK_ACTOR, "knuckle_roam#track_attacker")
            .prop(1, "ExecuteEveryFrame", b_bytes(false))
            .linked_ptr("ActorLink", ACTOR_LINK, attacker)
            .idle_ptr("MemoryData", "const game::memory::MemoryData")
            .idle_ptr("PerceiveData", "const game::perception::PerceiveData"),
    )?;
    let set_battle: usize = force_verb(a, "knuckle_roam#wake_battle", VERB_BATTLE)?;
    let fight: usize = steps(a, "knuckle_roam#fight", &[set_link, track, set_battle])?;

    let link_pos: usize = a.add_node(
        &Spec::query("QueryDungeonGetPlayerPos", "knuckle_roam#link_pos")
            .out(VEC3, "Position")
            .spare(VEC3, "Speed")
            .spare_ptr("Rot", ROTATION),
    )?;
    let to_link: usize = set_move_target(a, "knuckle_roam#look_target", link_pos)?;
    let look_restart: usize = force_verb(a, "knuckle_roam#look_restart", VERB_WAIT)?;
    let look: usize = steps(a, "knuckle_roam#look", &[to_link, look_restart])?;

    let by_link: usize = attacker_is_link(a, attacker)?;
    let choose: usize = room_bool_switch(a, "knuckle_roam#choose", by_link, fight, look)?;
    let mut has_attacker: Spec<'_> = Spec::composite(BOOL_SEL_TY, "knuckle_roam#known")
        .prop(0, "CalculateTiming", i_bytes(0))
        .prop(1, "ChildFrameSync", b_bytes(false))
        .prop(1, "InputValue", b_bytes(false))
        .prop(1, "IsNoSelectWhenChildBusy", b_bytes(false))
        .linked(BOOL, "Input", attacker, ATTACKER_VALID)
        .kid(choose, "True")
        .kid(look, "False");
    has_attacker.link_extra = 8;
    let known: usize = a.add_node(&has_attacker)?;
    room_bool_switch(a, "knuckle_roam#wake", provoked, known, KNUCKLE_NODE_DUMMY)
}

pub(super) fn parallel(seed: &str) -> Spec<'_> {
    Spec::composite(SIM_TY, seed).prop(0, "EndPolicy", i_bytes(0)).prop(0, "ResultPolicy", i_bytes(0))
}

pub(super) fn manual_bgm(a: &mut Ainb, seed: &str, on: bool) -> Res<usize> {
    a.add_node(&Spec::node(MANUAL_BGM, seed).prop(1, "ExecuteEveryFrame", b_bytes(false)).constant(1, "Bool", b_bytes(on)))
}

fn roam_point(a: &mut Ainb, roam_radius: f32) -> Res<usize> {
    let side: f32 = roam_radius * 2.0;
    let home: usize = a.add_node(&Spec::query("QueryActorGetHomePosition", "knuckle_roam#home").out(VEC3, "HomePosition"))?;
    let offset: usize = a.add_node(
        &Spec::query("QueryMathCalcRandomPosInBox", "knuckle_roam#offset")
            .constant(VEC3, "ProhibitedArea", v3_bytes([0.0, 0.0, 0.0]))
            .constant(VEC3, "RandArea", v3_bytes([side, 0.0, side]))
            .out(VEC3, "OutPos"),
    )?;
    let goal: usize = a.add_node(
        &Spec::query("QueryMathAddVector3f", "knuckle_roam#goal")
            .linked(VEC3, "InputA", home, 0)
            .linked(VEC3, "InputB", offset, 0)
            .out(VEC3, "Result"),
    )?;
    let reach: usize = a.add_node(
        &Spec::query("QueryPathfindingCheckLineOfSight", "knuckle_roam#reach")
            .constant(1, "UseStartPosition", b_bytes(true))
            .linked(VEC3, "GoalPosition", goal, 0)
            .linked(VEC3, "StartPosition", home, 0)
            .out(1, "HasLineOfSight")
            .spare(1, "IsValidActualGoalPos")
            .spare(1, "IsValidActualStartPos")
            .out(1, "IsValidFinalPos")
            .spare(1, "IsValidHitPos")
            .spare(VEC3, "ActualGoalPos")
            .spare(VEC3, "ActualStartPos")
            .out(VEC3, "FinalPos")
            .spare(VEC3, "HitPos"),
    )?;
    let clear: usize = a.add_node(
        &Spec::query("QueryLogicalConjunction", "knuckle_roam#clear")
            .linked(1, "ValueA", reach, 0)
            .linked(1, "ValueB", reach, 3)
            .out(1, "Result"),
    )?;
    a.add_node(
        &Spec::query("QuerySelectVector3fByBool", "knuckle_roam#point")
            .linked(1, "Bool", clear, 0)
            .linked(VEC3, "A", reach, 2)
            .linked(VEC3, "B", home, 0)
            .out(VEC3, "Vector"),
    )
}

fn set_move_target(a: &mut Ainb, seed: &str, point: usize) -> Res<usize> {
    a.add_node(
        &Spec::node(SET_TARGET, seed)
            .prop(1, "ExecuteEveryFrame", b_bytes(false))
            .constant(0, "TargetSlot", i_bytes(MOVE_SLOT))
            .linked(VEC3, "TargetPos", point, 0)
            .idle(VEC3, "TargetVelocity", v3_bytes([0.0, 0.0, 0.0]))
            .idle_ptr("TargetRot", ROTATION),
    )
}

pub(super) fn beyond_leash(a: &mut Ainb, prefix: &str, leash: f32) -> Res<usize> {
    let own: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{prefix}#own_pos")).out(VEC3, "Position"))?;
    let link: usize = a.add_node(
        &Spec::query("QueryDungeonGetPlayerPos", &format!("{prefix}#player_pos"))
            .out(VEC3, "Position")
            .spare(VEC3, "Speed")
            .spare_ptr("Rot", ROTATION),
    )?;
    let measure_seed: String = format!("{prefix}#distance");
    let mut measure: Spec<'_> = Spec::node("QueryMathCalcVectorDistance", &measure_seed)
        .prop(1, "IsCalcSquareDistance", b_bytes(false))
        .prop(1, "IsCalcXZDistance", b_bytes(false))
        .prop(1, "OutputOnlyOnEnter", b_bytes(false))
        .linked(VEC3, "FromVector", own, 0)
        .linked(VEC3, "ToVector", link, 0)
        .out(F32, "F32");
    measure.role = QUERY;
    let distance: usize = a.add_node(&measure)?;
    a.add_node(
        &Spec::query("QueryMathLessF32", &format!("{prefix}#far"))
            .constant(F32, "F32", f_bytes(leash))
            .linked(F32, "F32Base", distance, 0)
            .out(1, "Bool"),
    )
}

fn patch_brain(a: &mut Ainb, roam_radius: f32, leash: f32) -> Res<()> {
    check_brain(a)?;
    let gated: Option<(usize, usize)> = room_disengage(a);
    let point: usize = roam_point(a, roam_radius)?;
    let enter_target: usize = set_move_target(a, "knuckle_roam#enter_target", point)?;
    let next_target: usize = set_move_target(a, "knuckle_roam#next_target", point)?;
    let restart: usize = force_verb(a, "knuckle_roam#restart", VERB_WAIT)?;
    let roam_next: usize = steps(a, "knuckle_roam#next", &[next_target, restart])?;
    set_kid(a, NODE_WAIT, 2, roam_next);
    set_kid(a, NODE_WAIT, 3, roam_next);
    let quiet: usize = manual_bgm(a, "knuckle_roam#bgm_off", false)?;
    let far: usize = beyond_leash(a, "knuckle_roam", leash)?;
    let wake: usize = damage_wake(a, far)?;
    let idle: usize = a.add_node(
        &parallel("knuckle_roam#idle")
            .kid(enter_target, "")
            .kid(NODE_WAIT, "")
            .kid(KNUCKLE_NODE_SEARCH_SEQ, "")
            .kid(quiet, "")
            .kid(wake, ""),
    )?;
    set_kid(a, NODE_VERB_SEL, 0, idle);
    set_kid(a, NODE_FOUND_SEQ, 1, NODE_SET_BATTLE);
    a.force_bool(NODE_SET_BATTLE, "ForceActionSequenceChange", true)?;

    if let Some((gate, blocked)) = gated {
        let lost: usize = bool_pair(a, "QueryLogicalDisjunction", "knuckle_roam#lost", (blocked, 0), (far, 0))?;
        a.feed(gate, BOOL, "Input", lost, "Result")?;
    } else {
        let give_up: usize = disengage(a, "knuckle_roam")?;
        let leashed: usize = room_bool_switch(a, "knuckle_roam#leash", far, give_up, KNUCKLE_NODE_DUMMY)?;
        add_battle_kid(a, leashed)?;
    }
    let loud: usize = manual_bgm(a, "knuckle_roam#bgm_on", true)?;
    add_battle_kid(a, loud)?;

    check_graph(a, CARD.id)
}

fn without(step: &Nd, drop: &[&str]) -> Nd {
    match step {
        Nd::Map(m) => Nd::Map(m.iter().filter(|(k, _)| !drop.contains(&k.as_str())).cloned().collect()),
        other => other.clone(),
    }
}

fn patch_wait_container(by: &mut By) -> Res<()> {
    let steps: &mut Vec<Nd> = by.root.get_mut("ActionSeqs").and_then(Nd::as_arr_mut).ok_or(E::Format("knuckle_roam: Wait container has no ActionSeqs"))?;
    let [sit] = steps.as_slice() else {
        return Err(E::Format("knuckle_roam: Wait container does not hold one step"));
    };
    if sit.get("ActionVerb") != Some(&Nd::U32(ASC_SIT)) {
        return Err(E::Format("knuckle_roam: Wait container step is not Sit"));
    }
    let mut pause: Nd = without(sit, &SIMPLE_ONLY);
    for (k, v) in [
        ("$type", Nd::Str("game__bsa__ActionSeq_Timer".to_string())),
        ("ActionVerb", Nd::U32(ASC_WAIT)),
        ("AinPath", Nd::Str("Work/AI/Root/Timer.actionseq.root.ain".to_string())),
        ("IsBusyBeforeFinish", Nd::Bool(true)),
        ("LabelHash", Nd::U32(LABEL_PAUSE)),
        ("Time", Nd::F32(PAUSE_FRAMES)),
        ("TimePlay", Nd::F32(PAUSE_RANDOM_FRAMES)),
    ] {
        pause.set(k, v);
    }
    let mut walk: Nd = without(&without(sit, &SIMPLE_ONLY), &VERB_ONLY);
    for (k, v) in [
        ("$type", Nd::Str("game__bsa__ActionSeq_MoveToDefault".to_string())),
        ("AinPath", Nd::Str("Work/AI/Root/MoveToDefault.actionseq.root.ain".to_string())),
        ("CalcDistanceXZ", Nd::Bool(true)),
        ("DistanceEnd", Nd::F32(ARRIVE_DISTANCE)),
        ("DistanceRun", Nd::F32(RUN_DISTANCE)),
        ("LabelHash", Nd::U32(LABEL_MOVE)),
        ("TargetSlot", Nd::U32(ASC_MOVE_SLOT)),
        ("UseNavMeshCharacterAvoidance", Nd::Bool(true)),
    ] {
        walk.set(k, v);
    }
    *steps = vec![pause, walk];
    by.root.set("ExecuteMode", Nd::U32(ASC_SEQUENTIAL));
    Ok(())
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    if !param_bool(&CARD, values, "enabled", at)? {
        return Ok(());
    }
    let roam_radius: f32 = param_f32(&CARD, values, "roam_radius", at)?;
    let leash: f32 = param_f32(&CARD, values, "leash_distance", at)?;
    if roam_radius <= 0.0 || leash <= 0.0 {
        return Err(Refusal::new(Kind::BadValue, "knuckle_roam: roam_radius and leash_distance must be above 0".to_string()).at_change(at).at_card(CARD.id).into());
    }
    let (brain_key, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "BrainAinPath", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain_key).ok_or(E::Format("knuckle_roam: brain graph missing"))?;
    patch_brain(a, roam_radius, leash)?;

    let asc_new: String = format!("Game/BSA/ActionSeqContainer/{}_Wait.game__bsa__ActionSeqContainer.bgyml", n.enemy);
    let asc_path: String = st.ensure_byml(es, WAIT_ASC, asc_new)?;
    let (_, asc): &mut (String, By) = st.bymls.get_mut(WAIT_ASC).ok_or(E::Format("knuckle_roam: Wait container missing"))?;
    patch_wait_container(asc)?;
    let sched: String = st
        .ensure_sched(es, n)?
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no SchedulerParam", n.base)).at_change(at).at_card(CARD.id))?;
    let (_, sby): &mut (String, By) = st.bymls.get_mut(&sched).ok_or(E::Format("knuckle_roam: SchedulerParam missing"))?;
    let wait: &mut Nd = sby
        .root
        .get_mut("BrainVerbs")
        .and_then(Nd::as_arr_mut)
        .and_then(|v| v.iter_mut().find(|x| verb_id(x) == Some(i64::from(ASC_WAIT))))
        .ok_or(E::Format("knuckle_roam: SchedulerParam has no Wait verb"))?;
    wait.set("ActionSeqContainer", Nd::Str(pk::work(&asc_path)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe};

    const ASC_STAND_UP: u32 = 406360864;
    const RECIPES: [&str; 3] = [
        include_str!("../../../../../../data/behaviors/Enemy_C_KnuckleBlack.json"),
        include_str!("../../../../../../data/behaviors/Enemy_C_KnuckleSilver.json"),
        include_str!("../../../../../../data/behaviors/Enemy_C_KnuckleWhite.json"),
    ];

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").is_dir() {
            eprintln!("skipped: no game folder at {}", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn pack_of(rf: &mut Romfs, name: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(name)).unwrap()).unwrap()
    }

    fn unwork(p: &str) -> String {
        p.trim_start_matches('?').trim_start_matches("Work/").replace(".gyml", ".bgyml")
    }

    fn file_of(es: &[Entry], p: &str) -> By {
        By::parse(&find_entry(es, &unwork(p)).unwrap().data).unwrap()
    }

    fn text<'a>(n: &'a Nd, k: &str) -> &'a str {
        n.get(k).and_then(Nd::as_str).unwrap()
    }

    fn bsa_of(es: &[Entry], enemy: &str) -> By {
        let actor: By = By::parse(&find_entry(es, &pk::actor_file(enemy)).unwrap().data).unwrap();
        file_of(es, text(actor.root.get("Components").unwrap(), "BSARef"))
    }

    fn brain_of(es: &[Entry], enemy: &str) -> Ainb {
        let bsa: By = bsa_of(es, enemy);
        let stem: &str = text(&bsa.root, "BrainAinPath").rsplit('/').next().unwrap().trim_end_matches(".ain");
        Ainb::parse(&find_entry(es, &format!("AI/{stem}.ainb")).unwrap().data).unwrap()
    }

    fn reached(a: &Ainb, from: usize) -> BTreeSet<usize> {
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut todo: Vec<usize> = vec![from];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
            }
        }
        seen
    }

    fn verbs(a: &Ainb, els: &BTreeSet<usize>) -> BTreeSet<i32> {
        els.iter().filter(|&&i| a.el_name(i) == VERB_SETTER).filter_map(|&i| a.prop_s32(i, "BrainVerb")).collect()
    }

    fn bgm_values(a: &Ainb, els: &BTreeSet<usize>) -> Vec<bool> {
        els.iter()
            .filter(|&&i| a.el_name(i) == MANUAL_BGM)
            .map(|&i| a.input(BOOL, a.find_in(i, BOOL, "Bool").unwrap()).unwrap().val != vec![0; 4])
            .collect()
    }

    #[test]
    fn bug_knuckle_copies_roam_standing_and_tie_music_to_aggro() {
        let Some(mut rf) = game() else { return };
        for raw in RECIPES {
            let r: Recipe = parse(raw).unwrap();
            let base: Vec<Entry> = pack_of(&mut rf, &r.base);
            for enhanced in [false, true] {
                let resolved: Recipe = Layers::enhanced(enhanced).resolve(&r).unwrap();
                let ap: Applied = apply_recipe(&base, &resolved, &mut rf).unwrap();
                let name: &str = &r.enemy;
                let a: Ainb = brain_of(&ap.entries, name);
                assert!(audit(&a).is_empty(), "{name}: {:?}", audit(&a));
                assert_eq!(a.repl[4..6], (-1i16).to_le_bytes(), "{name}: appended nodes would be skipped");
                for i in 48..a.els.len() {
                    let listed: BTreeSet<u16> = a.queries_listed(i).into_iter().collect();
                    let read: BTreeSet<u16> = a.queries_read(i).into_iter().collect();
                    assert_eq!(listed, read, "{name}: element {i} query list");
                }

                let idle: BTreeSet<usize> = reached(&a, kid(&a, NODE_VERB_SEL, 0).unwrap());
                assert_eq!(verbs(&a, &idle), BTreeSet::from([VERB_WAIT, VERB_BATTLE]), "{name}: idle brain verbs");
                assert_eq!(bgm_values(&a, &idle), vec![false], "{name}: idle music switch");
                assert!(!idle.contains(&NODE_STAND_UP), "{name}: StandUp check still reachable from idle");
                let battle: BTreeSet<usize> = reached(&a, KNUCKLE_NODE_BATTLE_PAR);
                assert_eq!(verbs(&a, &battle), BTreeSet::from([VERB_WAIT]), "{name}: battle brain verbs");
                assert_eq!(bgm_values(&a, &battle), vec![true], "{name}: battle music switch");
                for i in idle.union(&battle).filter(|&&i| a.el_name(i) == VERB_SETTER) {
                    let g: usize = a.find_in(*i, BOOL, "ForceActionSequenceChange").unwrap();
                    assert_eq!(a.input(BOOL, g).unwrap().val, b_bytes(true), "{name}: element {i} must force the change");
                }

                let area: usize = a.find_els("QueryMathCalcRandomPosInBox")[0];
                assert_eq!(a.input(VEC3, a.find_in(area, VEC3, "RandArea").unwrap()).unwrap().val, v3_bytes([8.0, 0.0, 8.0]), "{name}: roam box");
                let feed = |el: usize, kind: usize, input: &str| -> (usize, i16) {
                    let x: crate::ainb::Input = a.input(kind, a.find_in(el, kind, input).unwrap()).unwrap();
                    (usize::try_from(x.src).unwrap(), x.plug as i16)
                };
                let reach: usize = a.find_els("QueryPathfindingCheckLineOfSight")[0];
                let home: usize = a.find_els("QueryActorGetHomePosition")[0];
                let points: Vec<usize> = a.find_els("QuerySelectVector3fByBool").into_iter().filter(|&i| feed(i, VEC3, "A").0 == reach).collect();
                let [point] = points.as_slice() else { panic!("{name}: roam point choices {points:?}") };
                assert_eq!(feed(*point, VEC3, "B"), (home, 0), "{name}: blocked roam falls back to home");
                let (clear, _): (usize, i16) = feed(*point, BOOL, "Bool");
                assert_eq!(a.el_name(clear), "QueryLogicalConjunction", "{name}: roam point check");
                assert_eq!(feed(clear, BOOL, "ValueA"), (reach, 0), "{name}: HasLineOfSight gate");
                assert_eq!(feed(clear, BOOL, "ValueB"), (reach, 3), "{name}: IsValidFinalPos gate");
                let first_out: usize = a.params[reach].ioe[BOOL][2] as usize;
                for (at, label) in [(0, "HasLineOfSight"), (3, "IsValidFinalPos")] {
                    let o: usize = (first_out + at) * 4;
                    let word: u32 = u32::from_le_bytes(a.outs[BOOL][o..o + 4].try_into().unwrap());
                    assert_eq!(a.s(word & 0x3fff_ffff), label, "{name}: reach output {at}");
                    assert_ne!(word & crate::ainb::build::LINKED, 0, "{name}: {label} not linked");
                }

                let gate: usize = kid(&a, KNUCKLE_NODE_BATTLE_PAR, 5).unwrap();
                let (far, _): (usize, i16) = feed(gate, BOOL, "Input");
                assert_eq!(a.el_name(far), "QueryMathLessF32", "{name}: leash compare");
                assert_eq!(a.input(F32, a.find_in(far, F32, "F32").unwrap()).unwrap().val, f_bytes(18.0), "{name}: leash");
                let give_up: usize = kid(&a, gate, 0).unwrap();
                let end: Vec<&str> = a.params[give_up].group(2).iter().map(|p| a.el_name(p.a as usize)).collect();
                assert_eq!(end, [CLEAR_SLOT, VERB_SETTER], "{name}: disengage steps");
                assert_eq!(kid(&a, gate, 1), Some(KNUCKLE_NODE_DUMMY), "{name}: disengage idle side");

                let wake: usize = a.params[kid(&a, NODE_VERB_SEL, 0).unwrap()].group(2).last().unwrap().a as usize;
                assert_eq!(kid(&a, wake, 1), Some(KNUCKLE_NODE_DUMMY), "{name}: unhurt knuckle keeps roaming");
                let (provoked, _): (usize, i16) = feed(wake, BOOL, "Input");
                let (hurt_by_foe, _): (usize, i16) = feed(provoked, BOOL, "ValueA");
                let (near, _): (usize, i16) = feed(provoked, BOOL, "ValueB");
                assert_eq!((a.el_name(near), feed(near, BOOL, "Bool")), ("QueryInvertBool", (far, 0)), "{name}: wake stays inside the leash");
                let (hurt, _): (usize, i16) = feed(hurt_by_foe, BOOL, "ValueA");
                assert_eq!(a.el_name(feed(hurt, BOOL, "ValueA").0), HIT, "{name}: hit this frame");
                assert_eq!(a.el_name(feed(hurt, BOOL, "ValueB").0), HIT_RETURN, "{name}: hit reaction just ended");
                let (foe, _): (usize, i16) = feed(hurt_by_foe, BOOL, "ValueB");
                let (attacker, _): (usize, i16) = feed(foe, 0, "Affiliation");
                assert_eq!(a.el_name(attacker), ATTACKER, "{name}: attacker");
                let known: usize = kid(&a, wake, 0).unwrap();
                assert_eq!(feed(known, BOOL, "Input"), (attacker, ATTACKER_VALID), "{name}: attacker link is checked before it is read");
                let choose: usize = kid(&a, known, 0).unwrap();
                let look: usize = kid(&a, known, 1).unwrap();
                assert_eq!(kid(&a, choose, 1), Some(look), "{name}: a hit without Link as attacker only draws the knuckle over");
                let (by_link, _): (usize, i16) = feed(choose, BOOL, "Input");
                let players: Vec<&str> = ["ValueA", "ValueB"]
                    .into_iter()
                    .map(|v| {
                        let el: usize = feed(by_link, BOOL, v).0;
                        assert_eq!(feed(el, crate::ainb::build::PTR, "Actor").0, attacker, "{name}: {v} attacker");
                        let x: crate::ainb::Input = a.input(STR_KIND, a.find_in(el, STR_KIND, "ActorFileName").unwrap()).unwrap();
                        a.s(u32::from_le_bytes(x.val[..4].try_into().unwrap()))
                    })
                    .collect();
                assert_eq!(players, PLAYERS, "{name}: Link's actors");
                let fight: Vec<usize> = a.params[kid(&a, choose, 0).unwrap()].group(2).iter().map(|p| p.a as usize).collect();
                let names: Vec<&str> = fight.iter().map(|&i| a.el_name(i)).collect();
                assert_eq!(names, [SET_ACTOR, TRACK_ACTOR, VERB_SETTER], "{name}: wake steps");
                assert_eq!(a.in_s32(fight[0], "TargetSlot"), Some(BATTLE_SLOT), "{name}: wake target slot");
                assert_eq!(a.prop_s32(fight[2], "BrainVerb"), Some(VERB_BATTLE), "{name}: wake brain verb");
                let draw: Vec<usize> = a.params[look].group(2).iter().map(|p| p.a as usize).collect();
                assert_eq!(a.in_s32(draw[0], "TargetSlot"), Some(MOVE_SLOT), "{name}: look target slot");
                assert_eq!(a.prop_s32(draw[1], "BrainVerb"), Some(VERB_WAIT), "{name}: look brain verb");

                let bsa: By = bsa_of(&ap.entries, name);
                let sched_path: &str = text(&bsa.root, "SchedulerParamPath");
                assert!(sched_path.contains(name), "{name}: shared SchedulerParam {sched_path}");
                let sched: By = file_of(&ap.entries, sched_path);
                let rows: &[Nd] = sched.root.get("BrainVerbs").and_then(Nd::as_arr).unwrap();
                let wait: &Nd = rows.iter().find(|v| verb_id(v) == Some(i64::from(ASC_WAIT))).unwrap();
                let asc: By = file_of(&ap.entries, text(wait, "ActionSeqContainer"));
                assert_eq!(asc.root.get("ExecuteMode"), Some(&Nd::U32(ASC_SEQUENTIAL)), "{name}");
                let steps: &[Nd] = asc.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap();
                let kinds: Vec<&str> = steps.iter().map(|s| text(s, "$type")).collect();
                assert_eq!(kinds, vec!["game__bsa__ActionSeq_Timer", "game__bsa__ActionSeq_MoveToDefault"], "{name}");
                assert_eq!(steps[1].get("DistanceEnd"), Some(&Nd::F32(1.8)), "{name}: arrive distance");
                for s in steps {
                    assert!(![Some(&Nd::U32(ASC_SIT)), Some(&Nd::U32(ASC_STAND_UP))].contains(&s.get("ActionVerb")), "{name}: seated step left");
                }
                let utility: &str = text(&bsa.root, "UtilityAinPath").rsplit('/').next().unwrap().trim_end_matches(".ain");
                let u: Ainb = Ainb::parse(&find_entry(&ap.entries, &format!("AI/{utility}.ainb")).unwrap().data).unwrap();
                let anchors: Vec<usize> = u.find_els(ANCHOR_HOME_EL);
                assert_eq!(anchors.len(), 1, "{name}: room anchor step");
                let called: bool = u.params.iter().any(|p| p.group(2).iter().any(|pl| pl.a as usize == anchors[0]));
                assert!(!called, "{name}: home still follows the room anchor");
            }
        }
    }

    #[test]
    fn feat_knuckle_roam_steps_match_the_games_own_key_sets_and_value_types() {
        let Some(mut rf) = game() else { return };
        let knuckle: Vec<Entry> = pack_of(&mut rf, "Enemy_IronKnuckle_Silver");
        let mut asc: By = By::parse(&find_entry(&knuckle, WAIT_ASC).unwrap().data).unwrap();
        patch_wait_container(&mut asc).unwrap();
        let steps: &[Nd] = asc.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap();
        let shape = |s: &Nd| -> Vec<(String, std::mem::Discriminant<Nd>)> {
            let Nd::Map(m) = s else { panic!("step is not a map") };
            m.iter().map(|(k, v)| (k.clone(), std::mem::discriminant(v))).collect()
        };
        for (step, pack, stem) in [(&steps[0], "Animal_Fish_Bass", "Animal_Fish_Bass_InvestigateSuspiciousActivity"), (&steps[1], "Enemy_Lizalfos", "Enemy_Lizalfos_ReturnToHomePosition")] {
            let es: Vec<Entry> = pack_of(&mut rf, pack);
            let own: By = By::parse(&find_entry(&es, &format!("Game/BSA/ActionSeqContainer/{stem}.game__bsa__ActionSeqContainer.bgyml")).unwrap().data).unwrap();
            let list: &[Nd] = own.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap();
            let like: &Nd = list.iter().find(|s| s.get("$type") == step.get("$type")).unwrap();
            assert_eq!(shape(step), shape(like), "{stem}");
        }
        assert!(patch_wait_container(&mut asc).is_err());
    }

    #[test]
    fn feat_knuckle_roam_works_without_the_room_gate_and_needs_positive_distances() {
        let Some(mut rf) = game() else { return };
        let r: Recipe = parse(RECIPES[0]).unwrap();
        let base: Vec<Entry> = pack_of(&mut rf, &r.base);
        let plain: Recipe = Layers::default().resolve(&r).unwrap();
        assert!(!plain.changes.iter().any(|c| matches!(c, Change::Behavior { card, .. } if card == "knuckle_room_gate")));
        apply_recipe(&base, &plain, &mut rf).unwrap();
        for key in ["leash_distance", "roam_radius"] {
            let mut bad: Recipe = plain.clone();
            for c in &mut bad.changes {
                if let Change::Behavior { card, values, .. } = c
                    && card == CARD.id
                {
                    *values = vec![(key.to_string(), J::Num(0.0))];
                }
            }
            assert!(apply_recipe(&base, &bad, &mut rf).is_err(), "{key}");
        }
    }

    #[test]
    fn feat_knuckle_roam_keeps_an_earlier_room_gate_and_adds_the_leash() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_IronKnuckle_Silver");
        let mut a: Ainb = Ainb::parse(&find_entry(&es, "AI/Enemy_IronKnuckle.brain.root.ainb").unwrap().data).unwrap();
        patch_knuckle_room_gate(&mut a).unwrap();
        let (gate, blocked): (usize, usize) = room_disengage(&a).unwrap();
        patch_brain(&mut a, 4.0, 18.0).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let source = |el: usize, input: &str| -> usize { a.input(BOOL, a.find_in(el, BOOL, input).unwrap()).unwrap().src as usize };
        let lost: usize = source(gate, "Input");
        assert_eq!(source(lost, "ValueA"), blocked);
        assert_eq!(a.el_name(source(lost, "ValueB")), "QueryMathLessF32");
        assert_eq!(a.params[KNUCKLE_NODE_BATTLE_PAR].group(2).len(), 7);
    }
}
