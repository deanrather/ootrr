use crate::ageless::utility::selector;
use crate::ainb::build::{Spec, QUERY};
use crate::ainb::graft::clone_leaf;
use crate::ainb::{audit, root, Ainb, Plug};
use crate::difficulty::battle_bgm::THEME;
use crate::difficulty::enhance_enemies::get_int;
use crate::difficulty::flows::{BOSS_FLAG, MINIBOSS_BGM};
use crate::difficulty::regen::{counter, ADD, HEAL as SET_LIFE, IDLE};
use crate::difficulty::spawn::{LESS_S32, PARALLEL, ROOT as SCHEDULER};
use crate::enemy_health_bars::move_int_plug_to_group5 as int_link;
use crate::error::{Error as E, Res};
use crate::no_knockback::{FILES as REACTIONS, INPUT, SETTERS, WAIT_VERB};
use crate::qol::bunny::{Mode, ADULT_SCALE, IS_CHILD, JUMP, OPEN, WALK, WORN};
use crate::sarc;
use crate::settings::Setting;

pub const NUM: u16 = 774;
pub const SETTING: &str = "mask_effects";
pub const LABEL: &str = "Mask effects";
pub const TIP: &str = "Every wearable mask grants an effect while worn. Bunny Hood: sprint faster out of combat. Goron Mask: auto-roll while running, but being frozen costs an extra heart. Zora Mask: swim faster, but catching fire costs an extra heart. Mask of Truth: refill your magic meter every few seconds. Spooky Mask: float softly through jumps and falls with no fall damage, but run slower. Skull Mask: hurt enemies that strike you. Keaton Mask: earn a rupee every second while moving. Gerudo Mask: resist knockback and evade farther, but swim at half speed.";
pub const NOTE_SPEED: &str = "Wearing the Bunny Hood makes Link run 1.5 times as fast out of combat. Leevers and Moblins now trigger battle music.";
pub const NOTE_JUMP: &str = "Wearing the Bunny Hood makes Link run 1.5 times as fast and jump 1.5 times as far out of combat. Leevers and Moblins now trigger battle music.";
pub const NOTE_ROLL: &str = "Wearing the Goron Mask automatically chains rolls while Link runs. Being frozen costs an extra heart.";
pub const NOTE_SWIM: &str = "Wearing the Zora Mask makes Link swim and dive up to 1.75 times as fast. Catching fire costs an extra heart.";
pub const NOTE_MAGIC: &str = "Wearing the Mask of Truth refills Link's magic meter every few seconds while it is below full.";
pub const NOTE_SPOOKY: &str = "Wearing the Spooky Mask makes Link float through jumps and falls with no fall damage, but run at 0.8 times his usual speed.";
pub const NOTE_SKULL: &str = "Wearing the Skull Mask deals retaliation damage to any enemy that hits Link.";
pub const NOTE_KEATON: &str = "Wearing the Keaton Mask grants Link a rupee every second while moving.";
pub const NOTE_GERUDO: &str = "Wearing the Gerudo Mask prevents hit knockback and boosts backflips and sidehops by 1.5 times. Link swims at 0.5 times his usual speed.";
pub const HEAP_EXTRA: i32 = 0x40000;
pub const BASE_FILE: &str = "Pack/Actor/Player_Base.pack.zs";

pub const GORON: &str = "Armor_Child_Mask_Goron";
pub const WALK_SCHEDULER: &str = "AI/Player.scheduler.walk.module.ainb";
pub const WALK_SELECTOR: &str = "SelectorPlayerSchedulerWalk";
pub const SET_VERB: &str = "ExecuteBSASetActionVerb";
pub const WALK_VERB: i32 = 1;
pub const ROLL_VERB: i32 = 99;
pub const STICK: &str = "QueryPlayerCheckLeftStickLength";
pub const STICK_MIN: f32 = 0.75;
pub const SPEED: &str = "QueryPhysicsCctGetForwardSpeedMps";
pub const SPEED_MIN: f32 = 2.5;
pub const LESS: &str = "QueryMathLessF32";
pub const WALL: &str = "QueryPhysicsCctCheckWallHit";
pub const WALL_ANGLE: f32 = 70.0;

pub const ZORA: &str = "Armor_Child_Mask_Zora";
pub const SWIM: &str = "AI/Player.action.swim.module.ainb";
pub const SWIM_RATE: f32 = 1.75;
pub const STROKES: [(&str, f32); 3] = [("ExecutePlayerSwimMove", 3.3), ("ExecutePlayerSwimDash", 5.0), ("ExecutePlayerSwimDive", 3.0)];
pub const SET_SPEED: &str = "ExecutePhysicsCctSetForwardSpeedMps";
pub const MUL: &str = "QueryMathMulF32";
pub const MIN: &str = "QueryMathF32Min2";
pub const SELECT: &str = "QuerySelectF32ByBool";

pub const TRUTH: &str = "Armor_Child_Mask_Truth";
pub const MAGIC_FRAMES: f32 = 180.0;
pub const FILL_MAGIC: &str = "OneShotPlayerHealMPMax";
pub const MAGIC: &str = "PlayerStatus.MP";
pub const MAGIC_MAX: &str = "PlayerStatus.MPMax";

pub const SPOOKY: &str = "Armor_Child_Mask_Spooky";
pub const FALL: &str = "AI/Player.action.fall.module.ainb";
pub const FALL_NODE: &str = "ExecutePlayerFall";
pub const FALL_FLOAT: f32 = 0.11;
pub const JUMP_GRAVITY: f32 = 0.55;
pub const JUMP_FLOAT: f32 = JUMP_GRAVITY * 0.42;
pub const GRAVITY: &str = "OneShotPhysicsCctSetGravityScale";
pub const NO_FALL_DAMAGE: &str = "ExecuteBSAForbidInterruptFallAndFallDamage";
pub const FALL_START: &str = "OneshotEventPlayerRequestUpdateFallDistancePos";
pub const SPOOKY_RUN_RATE: f32 = 0.8;

pub const SKULL: &str = "Armor_Child_Mask_Skull";
pub const HITS: [(&str, &str); 7] = [
    ("AI/Player.action.reactionsmallhit.module.ainb", "ExecutePlayerReactionSmallHit"),
    ("AI/Player.action.reactionmediumhit.module.ainb", "ExecutePlayerReactionMediumHit"),
    ("AI/Player.action.reactionhugehit.module.ainb", "ExecutePlayerReactionHugeHit"),
    ("AI/Player.action.reactioncombust.module.ainb", "ExecutePlayerReactionBurning"),
    ("AI/Player.action.reactionfrozen.module.ainb", "ExecutePlayerReactionFrozen"),
    ("AI/Player.action.reactionparalyze.module.ainb", "ExecutePlayerReactionParalyze"),
    ("AI/Player.sp.action.noreactionhit.module.ainb", "ExecutePlayerNoReactionHit"),
];
pub const THORNS: i32 = -4;
pub const WEAKNESS: i32 = -4;
pub const WEAKNESSES: [(&str, &str, &str); 2] = [
    ("AI/Player.action.reactionfrozen.module.ainb", "ExecutePlayerReactionFrozen", GORON),
    ("AI/Player.action.reactioncombust.module.ainb", "ExecutePlayerReactionBurning", ZORA),
];
pub const LAST_HIT: &str = "QueryGetLastExternalDamageData";
pub const IS_ENEMY: &str = "QueryAffiliationIsTargetAffiliation";
pub const SEND_LIFE: &str = "OneShotGenericSendLifeMessage";

pub const KEATON: &str = "Armor_Child_Mask_Keaton";
pub const MOVE_MIN: f32 = 1.0;
pub const RUPEE_FRAMES: f32 = 60.0;
pub const RUPEES: i32 = 1;
pub const GIVE_RUPEE: &str = "OneshotIncreaseRupee";

pub const GERUDO: &str = "Armor_Child_Mask_Gerudo";
pub const EVADE_RATE: f32 = 1.5;
pub const GERUDO_SWIM_RATE: f32 = 0.5;
pub const EVASIONS: [(&str, &str, f32); 2] = [
    ("AI/Player.action.backflip.module.ainb", "ExecutePlayerBackFlip", 6.8),
    ("AI/Player.action.sidestep.module.ainb", "ExecutePlayerSideStep", 6.6),
];

pub const HEAD: &str = "QueryEquipmentUserGetStaticEquipmentGameActorLink";
pub const IS_ACTOR: &str = "QueryCheckActorFileName";
pub const GET_BOOL: &str = "QueryGetNonStructGameDataBool";
pub const ACTIVE_BGM: &str = "QuerySoundIsActiveBgm";
pub const EITHER: &str = "QueryLogicalDisjunction";
pub const BOTH: &str = "QueryLogicalConjunction";
pub const NOT: &str = "QueryInvertBool";

const LINK: &str = "game::actor::ActorLinkBase";
const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;
const VEC: usize = 4;

pub fn setting() -> Setting {
    Setting::toggle(NUM, SETTING, "world", LABEL, false).tip(TIP)
}

pub fn hood(m: Mode) -> Mode {
    match m {
        Mode::Jump => Mode::Jump,
        Mode::Off | Mode::Speed => Mode::Speed,
    }
}

pub fn note(m: Mode) -> &'static str {
    match hood(m) {
        Mode::Jump => NOTE_JUMP,
        Mode::Off | Mode::Speed => NOTE_SPEED,
    }
}

fn text(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn join(a: &mut Ainb, name: &str, seed: &str, x: usize, y: usize) -> Res<usize> {
    a.add_node(&Spec::query(name, seed).linked(BOOL, "ValueA", x, 0).linked(BOOL, "ValueB", y, 0).out(BOOL, "Result"))
}

fn flag(a: &mut Ainb, name: &str, seed: &str) -> Res<usize> {
    let key: Vec<u8> = text(a, name);
    let mut get: Spec = Spec::node(GET_BOOL, seed)
        .prop(BOOL, "DispError", vec![0; 4])
        .prop(BOOL, "OutputOnlyOnEnter", vec![0; 4])
        .constant(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
        .constant(BOOL, "IsDirect", vec![0; 4])
        .constant(STR, "GameDataFullName", key)
        .out(BOOL, "Value");
    get.role = QUERY;
    a.add_node(&get)
}

fn playing(a: &mut Ainb, bgm: &str, seed: &str) -> Res<usize> {
    let name: Vec<u8> = text(a, bgm);
    a.add_node(&Spec::query(ACTIVE_BGM, seed).constant(STR, "BgmName", name).out(BOOL, "IsPlaying"))
}

pub fn add_mask_worn_check(a: &mut Ainb, mask_actor: &str, seed_prefix: &str) -> Res<usize> {
    let s1: String = format!("{seed_prefix} head");
    let s2: String = format!("{seed_prefix} check");
    let head: usize = a.add_node(&Spec::query(HEAD, &s1).constant(S32, "Slot", vec![0; 4]).out_ptr("Actor", LINK))?;
    let name: Vec<u8> = text(a, mask_actor);
    let check: usize = a.add_node(&Spec::query(IS_ACTOR, &s2).constant(STR, "ActorFileName", name).linked_ptr("Actor", LINK, head).out(BOOL, "Bool"))?;
    let worn: usize = flag(a, WORN, &format!("{seed_prefix} worn"))?;
    join(a, BOTH, &format!("{seed_prefix} mask worn"), check, worn)
}

pub fn add_calm_gate(a: &mut Ainb, seed_prefix: &str) -> Res<usize> {
    let fight: usize = playing(a, THEME, &format!("{seed_prefix} fight"))?;
    let miniboss: usize = playing(a, MINIBOSS_BGM, &format!("{seed_prefix} miniboss"))?;
    let boss: usize = flag(a, BOSS_FLAG, &format!("{seed_prefix} boss"))?;
    let music: usize = join(a, EITHER, &format!("{seed_prefix} music"), fight, miniboss)?;
    let combat: usize = join(a, EITHER, &format!("{seed_prefix} combat"), music, boss)?;
    a.add_node(&Spec::query(NOT, &format!("{seed_prefix} calm")).linked(BOOL, "Bool", combat, 0).out(BOOL, "Bool"))
}

fn add_roll_gate(a: &mut Ainb, seed_prefix: &str) -> Res<usize> {
    let worn: usize = add_mask_worn_check(a, GORON, seed_prefix)?;
    let stick: usize = a.add_node(&Spec::query(STICK, &format!("{seed_prefix} stick")).constant(F32, "Threshold", STICK_MIN.to_le_bytes().to_vec()).out(BOOL, "Bool"))?;
    let speed: usize = a.add_node(&Spec::query(SPEED, &format!("{seed_prefix} speed")).out(F32, "SpeedMps"))?;
    let fast: usize = a.add_node(&Spec::query(LESS, &format!("{seed_prefix} fast")).constant(F32, "F32", SPEED_MIN.to_le_bytes().to_vec()).linked(F32, "F32Base", speed, 0).out(BOOL, "Bool"))?;
    let wall: usize = a.add_node(
        &Spec::query(WALL, &format!("{seed_prefix} wall"))
            .prop(F32, "WallAngleThreshold", WALL_ANGLE.to_le_bytes().to_vec())
            .out(BOOL, "IsHit")
            .spare(VEC, "ContactWallNormal")
            .spare(VEC, "ContactWallPoint"),
    )?;
    let open: usize = a.add_node(&Spec::query(NOT, &format!("{seed_prefix} open")).linked(BOOL, "Bool", wall, 0).out(BOOL, "Bool"))?;
    let running: usize = join(a, BOTH, &format!("{seed_prefix} running"), stick, fast)?;
    let free: usize = join(a, BOTH, &format!("{seed_prefix} free"), running, open)?;
    join(a, BOTH, &format!("{seed_prefix} gate"), worn, free)
}

fn checked(a: &Ainb, who: &str) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("{who}: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids {
        return Err(E::Msg(format!("{who}: the written graph does not read back")));
    }
    Ok(out)
}

fn branch(a: &Ainb,top: usize, name: &str, verb: i32) -> Res<(usize, usize)> {
    let b: usize = a.params[top].pl[2][1] as usize;
    let at: usize = a.params[top].group(2).iter().position(|p| a.pool.get(p.b) == Some(name)).ok_or_else(|| E::Msg(format!("goron mask: {WALK_SCHEDULER} has no {name} branch")))?;
    let el: usize = a.params[top].plugs[b + at].a as usize;
    if a.el_name(el) != SET_VERB || a.in_s32(el, "ActionVerb") != Some(verb) {
        return Err(E::Msg(format!("goron mask: the {name} branch no longer sets action {verb}")));
    }
    Ok((b + at, el))
}

pub fn roll_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let top: usize = match a.find_els(WALK_SELECTOR).as_slice() {
        [one] => *one,
        _ => return Err(E::Msg(format!("goron mask: {WALK_SCHEDULER} does not have exactly one {WALK_SELECTOR}"))),
    };
    let (plug, walk): (usize, usize) = branch(&a, top, "Walk", WALK_VERB)?;
    let (_, manual): (usize, usize) = branch(&a, top, "Rolling", ROLL_VERB)?;
    let prefix: &str = "ootrr goron mask";
    let gate: usize = add_roll_gate(&mut a, prefix)?;
    let roll: usize = clone_leaf(&mut a, manual, &format!("{prefix} roll"))?;
    let pick: usize = selector(&mut a, &format!("{prefix} pick"), gate, roll, walk)?;
    a.params[top].plugs[plug].a = pick as u32;
    checked(&a, "goron mask")
}

pub fn roll_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let g: Vec<u8> = roll_graph(&sarc::get(&es, WALK_SCHEDULER).ok_or(E::Format("goron mask: the player pack has no walk scheduler"))?.data)?;
    sarc::set(&mut es, WALK_SCHEDULER, g);
    sarc::write(&es)
}

fn run_after(a: &mut Ainb, who: &str, name: &str, add: usize) -> Res<()> {
    let node: usize = match a.find_els(name).as_slice() {
        [one] => *one,
        _ => return Err(E::Msg(format!("{who}: the graph does not have exactly one {name}"))),
    };
    insert_after(a, who, node, add)
}

fn insert_after(a: &mut Ainb, who: &str, node: usize, add: usize) -> Res<()> {
    let (parent, plug): (usize, usize) = a.parent_of(node)?;
    if a.el_type(parent) != PARALLEL {
        return Err(E::Msg(format!("{who}: {} no longer sits in a parallel", a.el_name(node))));
    }
    let b: usize = a.params[parent].pl[2][1] as usize;
    let label: u32 = a.params[parent].plugs[plug].b;
    a.params[parent].add_plug(2, plug - b + 1, Plug { a: add as u32, b: label, extra: Vec::new() })
}

pub fn swim_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(SET_SPEED).is_empty() {
        return Err(E::Format("zora mask: the graph already sets the swim speed"));
    }
    let prefix: &str = "ootrr zora mask";
    let worn: usize = add_mask_worn_check(&mut a, ZORA, prefix)?;
    let child: usize = a.add_node(&Spec::query(IS_CHILD, &format!("{prefix} is child")).out(BOOL, "IsChild"))?;
    let desert: usize = add_mask_worn_check(&mut a, GERUDO, "ootrr gerudo mask swim")?;
    let slow: usize = a.add_node(
        &Spec::query(SELECT, "ootrr gerudo mask swim rate")
            .linked(BOOL, "Bool", desert, 0)
            .constant(F32, "A", GERUDO_SWIM_RATE.to_le_bytes().to_vec())
            .constant(F32, "B", 1f32.to_le_bytes().to_vec())
            .out(F32, "F32"),
    )?;
    let rate: usize = a.add_node(
        &Spec::query(SELECT, &format!("{prefix} rate"))
            .linked(BOOL, "Bool", worn, 0)
            .constant(F32, "A", SWIM_RATE.to_le_bytes().to_vec())
            .linked(F32, "B", slow, 0)
            .out(F32, "F32"),
    )?;
    let speed: usize = a.add_node(&Spec::query(SPEED, &format!("{prefix} speed")).out(F32, "SpeedMps"))?;
    let fast: usize = a.add_node(&Spec::query(MUL, &format!("{prefix} fast")).linked(F32, "InputA", speed, 0).linked(F32, "InputB", rate, 0).out(F32, "Result"))?;
    for (name, max) in STROKES {
        let top: f32 = max * SWIM_RATE;
        let form: usize = a.add_node(
            &Spec::query(SELECT, &format!("{prefix} {name} form cap"))
                .linked(BOOL, "Bool", child, 0)
                .constant(F32, "A", top.to_le_bytes().to_vec())
                .constant(F32, "B", (top * ADULT_SCALE).to_le_bytes().to_vec())
                .out(F32, "F32"),
        )?;
        let limit: usize = a.add_node(
            &Spec::query(SELECT, &format!("{prefix} {name} limit"))
                .linked(BOOL, "Bool", worn, 0)
                .linked(F32, "A", form, 0)
                .constant(F32, "B", OPEN.to_le_bytes().to_vec())
                .out(F32, "F32"),
        )?;
        let cap: usize = a.add_node(&Spec::query(MIN, &format!("{prefix} {name} cap")).linked(F32, "a", fast, 0).linked(F32, "b", limit, 0).out(F32, "F32"))?;
        let set: usize = a.add_node(&Spec::node(SET_SPEED, &format!("{prefix} {name} set")).linked(F32, "SpeedMps", cap, 0))?;
        run_after(&mut a, "zora mask", name, set)?;
    }
    checked(&a, "zora mask")
}

pub fn swim_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let g: Vec<u8> = swim_graph(&sarc::get(&es, SWIM).ok_or(E::Format("zora mask: the player pack has no swim graph"))?.data)?;
    sarc::set(&mut es, SWIM, g);
    sarc::write(&es)
}

fn add_float(a: &mut Ainb, seed: &str, scale: f32) -> Res<usize> {
    a.add_node(&Spec::node(GRAVITY, seed).prop(BOOL, "ExecuteEveryFrame", vec![1, 0, 0, 0]).constant(F32, "GravityScale", scale.to_le_bytes().to_vec()))
}

fn add_while_worn(a: &mut Ainb, mask: &str, prefix: &str, effect: usize) -> Res<usize> {
    let worn: usize = add_mask_worn_check(a, mask, prefix)?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} rest")))?;
    selector(a, &format!("{prefix} pick"), worn, effect, rest)
}

pub fn drift_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let hood: usize = match a.find_els(SET_SPEED).as_slice() {
        [one] => *one,
        found => return Err(E::Msg(format!("spooky mask: {} has {} speed nodes, expected the Bunny Hood's one", WALK.file, found.len()))),
    };
    let prefix: &str = "ootrr spooky mask walk";
    let now: usize = a.add_node(&Spec::query(SPEED, &format!("{prefix} speed")).out(F32, "SpeedMps"))?;
    let slow: usize = a.add_node(&Spec::query(MUL, &format!("{prefix} slow")).linked(F32, "InputA", now, 0).constant(F32, "InputB", SPOOKY_RUN_RATE.to_le_bytes().to_vec()).out(F32, "Result"))?;
    let set: usize = a.add_node(&Spec::node(SET_SPEED, &format!("{prefix} set")).linked(F32, "SpeedMps", slow, 0))?;
    let pick: usize = add_while_worn(&mut a, SPOOKY, prefix, set)?;
    insert_after(&mut a, "spooky mask", hood, pick)?;
    checked(&a, "spooky mask")
}

pub fn drift_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let g: Vec<u8> = drift_graph(&sarc::get(&es, WALK.file).ok_or(E::Format("spooky mask: the player pack has no walk graph"))?.data)?;
    sarc::set(&mut es, WALK.file, g);
    sarc::write(&es)
}

fn unfloated(raw: &[u8]) -> Res<Ainb> {
    let a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(GRAVITY).is_empty() {
        return Err(E::Format("spooky mask: the graph already sets the gravity"));
    }
    Ok(a)
}

pub fn jump_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = unfloated(raw)?;
    let prefix: &str = "ootrr spooky mask jump";
    let float: usize = add_float(&mut a, &format!("{prefix} float"), JUMP_FLOAT)?;
    let pick: usize = add_while_worn(&mut a, SPOOKY, prefix, float)?;
    run_after(&mut a, "spooky mask", JUMP.node, pick)?;
    checked(&a, "spooky mask")
}

pub fn fall_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = unfloated(raw)?;
    let prefix: &str = "ootrr spooky mask fall";
    let float: usize = add_float(&mut a, &format!("{prefix} float"), FALL_FLOAT)?;
    let safe: usize = a.add_node(&Spec::node(NO_FALL_DAMAGE, &format!("{prefix} safe")))?;
    let start: usize = a.add_node(&Spec::node(FALL_START, &format!("{prefix} start")).prop(BOOL, "ExecuteEveryFrame", vec![1, 0, 0, 0]))?;
    let effect: usize = a.add_node(
        &Spec::composite(PARALLEL, &format!("{prefix} effect"))
            .prop(S32, "EndPolicy", vec![0; 4])
            .prop(S32, "ResultPolicy", vec![0; 4])
            .kid(float, "")
            .kid(safe, "")
            .kid(start, ""),
    )?;
    let pick: usize = add_while_worn(&mut a, SPOOKY, prefix, effect)?;
    run_after(&mut a, "spooky mask", FALL_NODE, pick)?;
    checked(&a, "spooky mask")
}

pub fn float_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let jump: Vec<u8> = jump_graph(&sarc::get(&es, JUMP.file).ok_or(E::Format("spooky mask: the player pack has no jump graph"))?.data)?;
    let fall: Vec<u8> = fall_graph(&sarc::get(&es, FALL).ok_or(E::Format("spooky mask: the player pack has no fall graph"))?.data)?;
    sarc::set(&mut es, JUMP.file, jump);
    sarc::set(&mut es, FALL, fall);
    sarc::write(&es)
}

pub fn weakness_graph(raw: &[u8], action: &str, mask: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(SET_LIFE).is_empty() {
        return Err(E::Msg(format!("mask weakness: the graph of {action} already changes Link's life")));
    }
    let prefix: String = format!("ootrr {mask} weakness");
    let hurt: usize = a.add_node(
        &Spec::node(SET_LIFE, &format!("{prefix} hurt"))
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .constant(S32, "SetType", ADD.to_le_bytes().to_vec())
            .constant(S32, "SetValue", WEAKNESS.to_le_bytes().to_vec()),
    )?;
    let pick: usize = add_while_worn(&mut a, mask, &prefix, hurt)?;
    run_after(&mut a, "mask weakness", action, pick)?;
    checked(&a, "mask weakness")
}

pub fn weakness_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    for (file, action, mask) in WEAKNESSES {
        let g: Vec<u8> = weakness_graph(&sarc::get(&es, file).ok_or_else(|| E::Msg(format!("mask weakness: the player pack has no {file}")))?.data, action, mask)?;
        sarc::set(&mut es, file, g);
    }
    sarc::write(&es)
}

pub fn thorns_graph(raw: &[u8], action: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(SEND_LIFE).is_empty() {
        return Err(E::Format("skull mask: the graph already sends damage"));
    }
    let prefix: &str = "ootrr skull mask";
    let worn: usize = add_mask_worn_check(&mut a, SKULL, prefix)?;
    let hit: usize = a.add_node(
        &Spec::query(LAST_HIT, &format!("{prefix} hit"))
            .idle(S32, "DamageAttr", vec![0; 4])
            .out(S32, "AttackerAffiliation")
            .spare(S32, "DamageIntensity")
            .spare(S32, "DamageRepresentativeActorLastAffiliation")
            .spare(S32, "KnockbackIntensity")
            .spare(BOOL, "IsDamagedFromShootable")
            .spare(BOOL, "IsOnDamageAttribute")
            .out(BOOL, "IsValidAttackerActorLink")
            .spare(BOOL, "IsValidAttackerPos")
            .spare(BOOL, "IsValidDamagePos")
            .spare(BOOL, "IsValidKnockbackIntensity")
            .spare(VEC, "AttackerPos")
            .spare(VEC, "DamagePos")
            .out_ptr("AttackerActorLink", LINK),
    )?;
    let enemy: usize = a.add_node(&Spec::query(IS_ENEMY, &format!("{prefix} enemy")).linked(S32, "Affiliation", hit, 0).out(BOOL, "IsTarget"))?;
    let known: usize = a.add_node(&Spec::query(BOTH, &format!("{prefix} known")).linked(BOOL, "ValueA", hit, 2).linked(BOOL, "ValueB", enemy, 0).out(BOOL, "Result"))?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), worn, known)?;
    let send: usize = a.add_node(
        &Spec::node(SEND_LIFE, &format!("{prefix} thorns"))
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .constant(S32, "SetType", ADD.to_le_bytes().to_vec())
            .constant(S32, "SetValue", THORNS.to_le_bytes().to_vec())
            .linked_ptr("Actor", LINK, hit),
    )?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} rest")))?;
    let pick: usize = selector(&mut a, &format!("{prefix} pick"), gate, send, rest)?;
    run_after(&mut a, "skull mask", action, pick)?;
    checked(&a, "skull mask")
}

pub fn thorns_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    for (file, action) in HITS {
        let g: Vec<u8> = thorns_graph(&sarc::get(&es, file).ok_or_else(|| E::Msg(format!("skull mask: the player pack has no {file}")))?.data, action)?;
        sarc::set(&mut es, file, g);
    }
    sarc::write(&es)
}

fn add_missing_magic(a: &mut Ainb, prefix: &str) -> Res<usize> {
    let now: usize = get_int(a, &format!("{prefix} now"), MAGIC)?;
    let max: usize = get_int(a, &format!("{prefix} max"), MAGIC_MAX)?;
    let room: usize = a.add_node(&Spec::query(LESS_S32, &format!("{prefix} room")).linked(S32, "S32", now, 0).linked(S32, "S32Base", max, 0).out(BOOL, "Bool"))?;
    int_link(a, room, now, "S32")?;
    int_link(a, room, max, "S32Base")?;
    Ok(room)
}

pub fn magic_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(FILL_MAGIC).is_empty() {
        return Err(E::Format("mask of truth: the graph already refills the magic"));
    }
    let prefix: &str = "ootrr mask of truth";
    let worn: usize = add_mask_worn_check(&mut a, TRUTH, prefix)?;
    let room: usize = add_missing_magic(&mut a, prefix)?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), worn, room)?;
    let fill: usize = a.add_node(&Spec::node(FILL_MAGIC, &format!("{prefix} fill")).prop(BOOL, "ExecuteEveryFrame", vec![0; 4]))?;
    add_ticking_branch(&mut a, "mask of truth", prefix, MAGIC_FRAMES, gate, fill)?;
    checked(&a, "mask of truth")
}

fn add_ticking_branch(a: &mut Ainb, who: &str, prefix: &str, frames: f32, gate: usize, effect: usize) -> Res<()> {
    let top: usize = root(a).filter(|i| a.el_type(*i) == PARALLEL).ok_or_else(|| E::Msg(format!("{who}: {SCHEDULER} does not start with a parallel")))?;
    let wait: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} wait")))?;
    let tick: usize = a.add_node(&counter(&format!("{prefix} tick"), frames, true, wait, effect))?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} rest")))?;
    let pick: usize = selector(a, &format!("{prefix} pick"), gate, tick, rest)?;
    let name: u32 = a.pool.add("");
    let end: usize = a.params[top].group(2).len();
    a.params[top].add_plug(2, end, Plug { a: pick as u32, b: name, extra: Vec::new() })
}

pub fn rupee_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(GIVE_RUPEE).is_empty() {
        return Err(E::Format("keaton mask: the graph already gives rupees"));
    }
    let prefix: &str = "ootrr keaton mask";
    let worn: usize = add_mask_worn_check(&mut a, KEATON, prefix)?;
    let speed: usize = a.add_node(&Spec::query(SPEED, &format!("{prefix} speed")).out(F32, "SpeedMps"))?;
    let moving: usize = a.add_node(&Spec::query(LESS, &format!("{prefix} moving")).constant(F32, "F32", MOVE_MIN.to_le_bytes().to_vec()).linked(F32, "F32Base", speed, 0).out(BOOL, "Bool"))?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), worn, moving)?;
    let give: usize = a.add_node(
        &Spec::node(GIVE_RUPEE, &format!("{prefix} give"))
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .constant(S32, "Value", RUPEES.to_le_bytes().to_vec()),
    )?;
    add_ticking_branch(&mut a, "keaton mask", prefix, RUPEE_FRAMES, gate, give)?;
    checked(&a, "keaton mask")
}

pub fn scheduler_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let magic: Vec<u8> = magic_graph(&sarc::get(&es, SCHEDULER).ok_or(E::Format("mask effects: the player pack has no root scheduler"))?.data)?;
    let g: Vec<u8> = rupee_graph(&magic)?;
    sarc::set(&mut es, SCHEDULER, g);
    sarc::write(&es)
}

pub fn poise_graph(raw: &[u8], file: &str, verb: i32) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(IS_ACTOR).is_empty() {
        return Err(E::Msg(format!("gerudo mask: {file} already checks for a mask")));
    }
    let hits: Vec<usize> = SETTERS.iter().flat_map(|s| a.find_els(s)).filter(|i| a.in_s32(*i, INPUT) == Some(verb)).collect();
    let [hit] = hits.as_slice() else {
        return Err(E::Msg(format!("gerudo mask: {file} has {} verb setters with {INPUT} {verb}, expected one", hits.len())));
    };
    let (parent, plug): (usize, usize) = a.parent_of(*hit)?;
    let prefix: &str = "ootrr gerudo mask";
    let worn: usize = add_mask_worn_check(&mut a, GERUDO, prefix)?;
    let stand: usize = clone_leaf(&mut a, *hit, &format!("{prefix} stand"))?;
    let pin: usize = a.find_in(stand, S32, INPUT).ok_or(E::Format("gerudo mask: the verb setter lost its input"))?;
    a.set_in_val(S32, pin, &WAIT_VERB.to_le_bytes())?;
    let pick: usize = selector(&mut a, &format!("{prefix} pick"), worn, stand, *hit)?;
    a.params[parent].plugs[plug].a = pick as u32;
    checked(&a, "gerudo mask")
}

pub fn evade_graph(raw: &[u8], action: &str, speed: f32) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(SET_SPEED).is_empty() {
        return Err(E::Msg(format!("gerudo mask: the graph of {action} already sets the speed")));
    }
    let node: usize = match a.find_els(action).as_slice() {
        [one] => *one,
        _ => return Err(E::Msg(format!("gerudo mask: the graph does not have exactly one {action}"))),
    };
    let (parent, plug): (usize, usize) = a.parent_of(node)?;
    let prefix: &str = "ootrr gerudo mask";
    let worn: usize = add_mask_worn_check(&mut a, GERUDO, prefix)?;
    let mut by_mask = |name: &str, on: f32, off: f32| -> Res<usize> {
        a.add_node(
            &Spec::query(SELECT, &format!("{prefix} {name}"))
                .linked(BOOL, "Bool", worn, 0)
                .constant(F32, "A", on.to_le_bytes().to_vec())
                .constant(F32, "B", off.to_le_bytes().to_vec())
                .out(F32, "F32"),
        )
    };
    let rate: usize = by_mask("rate", EVADE_RATE, 1.0)?;
    let limit: usize = by_mask("limit", speed * EVADE_RATE, OPEN)?;
    let now: usize = a.add_node(&Spec::query(SPEED, &format!("{prefix} speed")).out(F32, "SpeedMps"))?;
    let fast: usize = a.add_node(&Spec::query(MUL, &format!("{prefix} fast")).linked(F32, "InputA", now, 0).linked(F32, "InputB", rate, 0).out(F32, "Result"))?;
    let cap: usize = a.add_node(&Spec::query(MIN, &format!("{prefix} cap")).linked(F32, "a", fast, 0).linked(F32, "b", limit, 0).out(F32, "F32"))?;
    let set: usize = a.add_node(&Spec::node(SET_SPEED, &format!("{prefix} set")).linked(F32, "SpeedMps", cap, 0))?;
    let both: usize = a.add_node(
        &Spec::composite(PARALLEL, &format!("{prefix} both"))
            .prop(S32, "EndPolicy", vec![0; 4])
            .prop(S32, "ResultPolicy", vec![0; 4])
            .kid(node, "")
            .kid(set, ""),
    )?;
    a.params[parent].plugs[plug].a = both as u32;
    checked(&a, "gerudo mask")
}

pub fn warrior_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let missing = |file: &str| -> E { E::Msg(format!("gerudo mask: the player pack has no {file}")) };
    for (file, verb) in REACTIONS {
        let g: Vec<u8> = poise_graph(&sarc::get(&es, file).ok_or_else(|| missing(file))?.data, file, verb)?;
        sarc::set(&mut es, file, g);
    }
    for (file, action, speed) in EVASIONS {
        let g: Vec<u8> = evade_graph(&sarc::get(&es, file).ok_or_else(|| missing(file))?.data, action, speed)?;
        sarc::set(&mut es, file, g);
    }
    sarc::write(&es)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::Byml;
    use crate::difficulty;
    use crate::qol::{self, bunny};
    use crate::romfs::Romfs;
    use crate::rsizetable::{self, Rst};
    use crate::sarc::Entry;
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::staging::{self, Out};

    fn with(rows: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in rows {
            s.set(k, v.clone()).unwrap();
        }
        s
    }

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn source(a: &Ainb, node: usize, pin: &str) -> usize {
        usize::try_from(a.input(BOOL, a.find_in(node, BOOL, pin).unwrap()).unwrap().src).unwrap()
    }

    fn is_rate(a: &Ainb, node: usize) -> bool {
        a.find_in(node, 2, "A").and_then(|g| a.input(2, g)).is_some_and(|x| x.src == -1 && x.val[..4] == bunny::RATE.to_le_bytes())
    }

    #[test]
    fn the_toggle_is_read_and_picks_the_hood_mode() {
        let mut bad: Vec<String> = Vec::new();
        assert!(!qol::read(&Settings::default(), &mut bad).mask_effects);
        assert!(!difficulty::read(&Settings::default(), &mut bad).battle_bgm);
        let on: Settings = with(&[(SETTING, Value::Bool(true))]);
        let o: qol::Opts = qol::read(&on, &mut bad);
        assert!(o.mask_effects && o.any());
        assert!(o.notes().contains(&NOTE_SPEED.to_string()));
        assert!(o.notes().contains(&NOTE_ROLL.to_string()));
        assert!(o.notes().contains(&NOTE_SWIM.to_string()));
        assert!(o.notes().contains(&NOTE_MAGIC.to_string()));
        assert!(o.notes().contains(&NOTE_SPOOKY.to_string()));
        assert!(o.notes().contains(&NOTE_SKULL.to_string()));
        assert!(o.notes().contains(&NOTE_KEATON.to_string()));
        assert!(o.notes().contains(&NOTE_GERUDO.to_string()));
        assert!(NOTE_GERUDO.contains(&format!("{EVADE_RATE} times")));
        assert!(NOTE_SWIM.contains(&format!("{SWIM_RATE} times")));
        assert!(NOTE_SPOOKY.contains(&format!("{SPOOKY_RUN_RATE} times")));
        assert!(NOTE_GERUDO.contains(&format!("{GERUDO_SWIM_RATE} times")));
        for (choice, god) in [("normal", false), ("one_hit", false), ("god", true)] {
            assert_eq!(qol::read(&with(&[(difficulty::HURT, Value::s(choice))]), &mut bad).god, god, "{choice}");
        }
        let d: difficulty::Opts = difficulty::read(&on, &mut bad);
        assert!(d.battle_bgm && d.packs() && !d.no_bottles);
        assert!(bad.is_empty());
        assert_eq!([Mode::Off, Mode::Speed, Mode::Jump].map(hood), [Mode::Speed, Mode::Speed, Mode::Jump]);
    }

    #[test]
    fn mask_effects_never_move_an_item() {
        let d: Data = Data::load().unwrap();
        for seed in ["mask a", "mask b", "mask c"] {
            let off: Generated = generate_data(&d, &Settings::default(), seed, &GenOpts::default()).unwrap();
            let on: Generated = generate_data(&d, &with(&[(SETTING, Value::Bool(true))]), seed, &GenOpts::default()).unwrap();
            assert_eq!(off.seed_file.placements, on.seed_file.placements, "{seed}");
            assert_eq!(off.seed_file.enemies, on.seed_file.enemies, "{seed}");
        }
    }

    #[test]
    fn the_hood_runs_fast_only_while_worn_and_calm() {
        let Some(mut rf) = game() else { return };
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, bunny: Mode::Jump, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            for s in [bunny::WALK, bunny::JUMP] {
                let a: Ainb = Ainb::parse(&sarc::get(&es, s.file).unwrap().data).unwrap();
                assert!(audit(&a).is_empty(), "{} {actor}", s.file);
                let rate: usize = a.find_els("QuerySelectF32ByBool").into_iter().find(|i| is_rate(&a, *i)).unwrap();
                let gate: usize = source(&a, rate, "Bool");
                assert_eq!(a.el_name(gate), BOTH);
                let worn: usize = source(&a, gate, "ValueA");
                let calm: usize = source(&a, gate, "ValueB");
                assert_eq!((a.el_name(worn), a.el_name(calm)), (BOTH, NOT));
                assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(bunny::MASK));
                assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                let combat: usize = source(&a, calm, "Bool");
                let music: usize = source(&a, combat, "ValueA");
                assert_eq!((a.el_name(combat), a.el_name(music)), (EITHER, EITHER));
                assert_eq!(a.in_str(source(&a, combat, "ValueB"), "GameDataFullName"), Some("IsBossBattle"));
                assert_eq!(a.in_str(source(&a, music, "ValueA"), "BgmName"), Some("BGM_EnemyBattle"));
                assert_eq!(a.in_str(source(&a, music, "ValueB"), "BgmName"), Some("BGM_MiddleBoss"));
                assert!(bunny::patch_graph_gated(&sarc::get(&es, s.file).unwrap().data, &s, true).is_err(), "a second patch is refused");
            }
        }
        let table: Byml = rf.read_byml(bunny::ACTOR_INFO).unwrap();
        let info: &Out = outs.iter().find(|x| x.path == bunny::ACTOR_INFO).unwrap();
        let grown: Byml = Byml::parse(&rf.zs.decompress(&info.z).unwrap()).unwrap();
        for (_, actor) in bunny::PACKS {
            assert_eq!(bunny::heap_of(&grown, actor), Some(bunny::heap_of(&table, actor).unwrap() + HEAP_EXTRA), "{actor}");
        }
    }

    fn kid(a: &Ainb, node: usize, name: &str) -> usize {
        a.params[node].group(2).iter().find(|p| a.pool.get(p.b) == Some(name)).unwrap().a as usize
    }

    fn number(a: &Ainb, node: usize, pin: &str) -> (i16, f32) {
        let x: crate::ainb::Input = a.input(F32, a.find_in(node, F32, pin).unwrap()).unwrap();
        (x.src, f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]))
    }

    #[test]
    fn the_goron_mask_rolls_while_worn_running_and_clear_of_walls() {
        let Some(mut rf) = game() else { return };
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, bunny: Mode::Jump, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let raw: Vec<u8> = rf.read_zs(path).unwrap();
            assert_eq!(hits[0].old, raw.len(), "{actor} keeps the game size for the size table");
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&raw).unwrap(), WALK_SCHEDULER).unwrap().data.clone();
            let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            assert_eq!(sarc::get(&without, WALK_SCHEDULER).unwrap().data, vanilla, "{actor} without the setting");
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            let data: &[u8] = &sarc::get(&es, WALK_SCHEDULER).unwrap().data;
            let a: Ainb = Ainb::parse(data).unwrap();
            let v: Ainb = Ainb::parse(&vanilla).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            assert_eq!(a.write().unwrap(), data, "{actor} round trip");

            let top: usize = a.find_els(WALK_SELECTOR)[0];
            let moved: Vec<&str> = a.params[top].group(2).iter().zip(v.params[top].group(2)).filter(|(x, y)| x.a != y.a).map(|(x, _)| a.s(x.b)).collect();
            assert_eq!(moved, ["Walk"], "{actor} changes one branch");
            let pick: usize = kid(&a, top, "Walk");
            assert_eq!(a.el_type(pick), 7);
            assert!(a.params[pick].group(0).iter().all(|p| p.extra.len() == 8));
            let (roll, walk): (usize, usize) = (kid(&a, pick, "True"), kid(&a, pick, "False"));
            assert_eq!((a.el_name(roll), a.in_s32(roll, "ActionVerb"), a.prop_s32(roll, "ActionSlot")), (SET_VERB, Some(ROLL_VERB), Some(0)));
            assert_eq!((a.el_name(walk), a.in_s32(walk, "ActionVerb")), (SET_VERB, Some(WALK_VERB)));
            assert_eq!(walk, kid(&v, top, "Walk"), "{actor} keeps the game's walk node");
            assert_ne!(roll, kid(&a, top, "Rolling"));

            let gate: usize = source(&a, pick, "Input");
            let (worn, free): (usize, usize) = (source(&a, gate, "ValueA"), source(&a, gate, "ValueB"));
            assert_eq!([gate, worn, free].map(|i| a.el_name(i)), [BOTH; 3]);
            assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(GORON));
            assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
            let (running, open): (usize, usize) = (source(&a, free, "ValueA"), source(&a, free, "ValueB"));
            let wall: usize = source(&a, open, "Bool");
            assert_eq!((a.el_name(open), a.el_name(wall), a.prop_f32(wall, "WallAngleThreshold")), (NOT, WALL, Some(WALL_ANGLE)));
            let (stick, fast): (usize, usize) = (source(&a, running, "ValueA"), source(&a, running, "ValueB"));
            assert_eq!((a.el_name(stick), number(&a, stick, "Threshold")), (STICK, (-1, STICK_MIN)));
            assert_eq!((a.el_name(fast), number(&a, fast, "F32")), (LESS, (-1, SPEED_MIN)));
            assert_eq!(a.el_name(number(&a, fast, "F32Base").0 as usize), SPEED);

            assert!(roll_graph(data).is_err(), "a second patch is refused");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = [path, WALK_SCHEDULER].map(|p| t.get(p).unwrap());
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let after: [u32; 2] = [path, WALK_SCHEDULER].map(|p| t.get(p).unwrap());
            assert!(after[0] > before[0] && after[1] > before[1], "{actor} {before:?} {after:?}");
        }
    }

    #[test]
    fn the_zora_mask_speeds_up_every_swim_stroke_while_worn() {
        let Some(mut rf) = game() else { return };
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, bunny: Mode::Jump, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        let mut copies: Vec<Vec<u8>> = Vec::new();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let raw: Vec<u8> = rf.read_zs(path).unwrap();
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&raw).unwrap(), SWIM).unwrap().data.clone();
            let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            assert_eq!(sarc::get(&without, SWIM).unwrap().data, vanilla, "{actor} without the setting");
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            let data: Vec<u8> = sarc::get(&es, SWIM).unwrap().data.clone();
            let a: Ainb = Ainb::parse(&data).unwrap();
            let v: Ainb = Ainb::parse(&vanilla).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            assert_eq!(a.write().unwrap(), data, "{actor} round trip");
            assert!(v.find_els(SET_SPEED).is_empty());
            assert_eq!([SET_SPEED, IS_ACTOR, GET_BOOL, SPEED, MUL, MIN, SELECT].map(|n| a.find_els(n).len() - v.find_els(n).len()), [3, 2, 2, 1, 1, 3, 8], "{actor}");

            let mut parents: Vec<usize> = Vec::new();
            for (name, max) in STROKES {
                let node: usize = a.find_els(name)[0];
                let (parent, at): (usize, usize) = a.parent_of(node).unwrap();
                assert_eq!(a.parent_of(node).unwrap().0, v.parent_of(v.find_els(name)[0]).unwrap().0, "{name}");
                assert_eq!(a.params[parent].group(2).len(), 3, "{name}");
                let set: usize = a.params[parent].plugs[at + 1].a as usize;
                assert_eq!(a.el_name(set), SET_SPEED, "the speed is set right after {name}");
                let cap: usize = number(&a, set, "SpeedMps").0 as usize;
                let (fast, limit): (usize, usize) = (number(&a, cap, "a").0 as usize, number(&a, cap, "b").0 as usize);
                assert_eq!([cap, fast, limit].map(|i| a.el_name(i)), [MIN, MUL, SELECT]);
                let rate: usize = number(&a, fast, "InputB").0 as usize;
                assert_eq!(a.el_name(number(&a, fast, "InputA").0 as usize), SPEED);
                assert_eq!(number(&a, rate, "A"), (-1, SWIM_RATE));
                let slow: usize = number(&a, rate, "B").0 as usize;
                assert_eq!((a.el_name(slow), number(&a, slow, "A"), number(&a, slow, "B")), (SELECT, (-1, 0.5), (-1, 1.0)), "{name}");
                let desert: usize = source(&a, slow, "Bool");
                assert_eq!(a.in_str(source(&a, desert, "ValueA"), "ActorFileName"), Some(GERUDO));
                assert_eq!(a.in_str(source(&a, desert, "ValueB"), "GameDataFullName"), Some(WORN));
                assert_eq!(number(&a, limit, "B"), (-1, OPEN));
                let form: usize = number(&a, limit, "A").0 as usize;
                assert_eq!(a.el_name(source(&a, form, "Bool")), IS_CHILD);
                assert_eq!((number(&a, form, "A"), number(&a, form, "B")), ((-1, max * SWIM_RATE), (-1, max * SWIM_RATE * ADULT_SCALE)));
                let worn: usize = source(&a, rate, "Bool");
                assert_eq!(source(&a, limit, "Bool"), worn, "{name}");
                assert_eq!(a.el_name(worn), BOTH);
                assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(ZORA));
                assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                parents.push(parent);
            }
            let grown: Vec<usize> = (0..v.params.len()).filter(|i| a.params[*i].group(2).len() != v.params[*i].group(2).len()).collect();
            parents.sort_unstable();
            assert_eq!(grown, parents, "{actor} changes only the three strokes");

            assert!(swim_graph(&data).is_err(), "a second patch is refused");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = [path, SWIM].map(|p| t.get(p).unwrap());
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let after: [u32; 2] = [path, SWIM].map(|p| t.get(p).unwrap());
            assert!(after[0] > before[0] && after[1] > before[1], "{actor} {before:?} {after:?}");
            copies.push(data);
        }
        assert_eq!(copies[0], copies[1], "both packs carry the same swim graph");
    }

    fn pins(a: &Ainb, node: usize) -> [usize; 6] {
        [0, 1, 2, 3, 4, 5].map(|k| a.input_ids(node, k).len())
    }

    #[test]
    fn the_mask_of_truth_fills_the_magic_every_three_seconds_while_worn() {
        let Some(mut rf) = game() else { return };
        let global: Vec<Entry> = sarc::parse(&rf.read_zs(difficulty::hook::GLOBAL).unwrap()).unwrap();
        let events: Ainb = Ainb::parse(&sarc::get(&global, "AI/Player.event.root.ainb").unwrap().data).unwrap();
        let own: usize = events.find_els(FILL_MAGIC)[0];
        assert_eq!((events.prop_bool(own, "ExecuteEveryFrame"), pins(&events, own)), (Some(false), [0; 6]));
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, bunny: Mode::Jump, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        let mut copies: Vec<Vec<u8>> = Vec::new();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&rf.read_zs(path).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            assert_eq!(sarc::get(&without, SCHEDULER).unwrap().data, vanilla, "{actor} without the setting");
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            for file in [crate::qol::gear_cycle::SCHEDULER, "Player/PlayerGameParam/Player.game__player__PlayerGameParam.bgyml"] {
                assert_eq!(sarc::get(&es, file).unwrap().data, sarc::get(&without, file).unwrap().data, "{actor} keeps the other edit of {file}");
            }
            let data: Vec<u8> = sarc::get(&es, SCHEDULER).unwrap().data.clone();
            let a: Ainb = Ainb::parse(&data).unwrap();
            let v: Ainb = Ainb::parse(&vanilla).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            assert_eq!(a.write().unwrap(), data, "{actor} round trip");

            let top: usize = root(&a).unwrap();
            assert_eq!(Some(top), root(&v));
            let kids: Vec<u32> = a.params[top].group(2).iter().map(|p| p.a).collect();
            let was: Vec<u32> = v.params[top].group(2).iter().map(|p| p.a).collect();
            assert_eq!((kids.len(), &kids[..was.len()]), (was.len() + 2, &was[..]), "{actor} keeps the three schedulers");
            let pick: usize = kids[was.len()] as usize;
            let (tick, rest): (usize, usize) = (kid(&a, pick, "True"), kid(&a, pick, "False"));
            assert_eq!((a.el_type(pick), a.el_name(tick), a.el_name(rest)), (7, crate::difficulty::regen::TIMER, IDLE));
            assert_eq!((a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (Some(0), Some(false)), "the mask is looked at every frame");
            assert_eq!((a.prop_f32(tick, "CountFrames"), a.prop_bool(tick, "IsLoop"), a.prop_bool(tick, "NoChangeWhenChildIsBusy")), (Some(180.0), Some(true), Some(false)));
            assert_eq!(a.el_name(kid(&a, tick, "NotFinish")), IDLE);
            let fill: usize = kid(&a, tick, "Finish");
            assert_eq!((a.el_name(fill), a.prop_bool(fill, "ExecuteEveryFrame"), pins(&a, fill)), (FILL_MAGIC, Some(false), [0; 6]));

            let gate: usize = source(&a, pick, "Input");
            let (worn, room): (usize, usize) = (source(&a, gate, "ValueA"), source(&a, gate, "ValueB"));
            assert_eq!([gate, worn, room].map(|i| a.el_name(i)), [BOTH, BOTH, LESS_S32]);
            let flags: [Option<&str>; 2] = ["S32", "S32Base"].map(|p| a.in_str(a.input(S32, a.find_in(room, S32, p).unwrap()).unwrap().src as usize, "GameDataFullName"));
            assert_eq!(flags, [Some(MAGIC), Some(MAGIC_MAX)], "a full or missing meter is left alone");
            assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(TRUTH));
            assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));

            assert!(magic_graph(&data).is_err(), "a second patch is refused");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = [path, SCHEDULER].map(|p| t.get(p).unwrap());
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let after: [u32; 2] = [path, SCHEDULER].map(|p| t.get(p).unwrap());
            assert!(after[0] > before[0] && after[1] > before[1], "{actor} {before:?} {after:?}");
            copies.push(data);
        }
        assert_eq!(copies[0], copies[1], "both packs carry the same scheduler");
    }

    #[test]
    fn the_keaton_mask_gives_a_rupee_a_second_while_worn_and_moving() {
        let Some(mut rf) = game() else { return };
        let pouch: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/PouchSystemActor.pack.zs").unwrap()).unwrap();
        let events: Ainb = Ainb::parse(&sarc::get(&pouch, "AI/PouchSystemActor.event.root.ainb").unwrap().data).unwrap();
        let own: Vec<usize> = events.find_els(GIVE_RUPEE);
        assert_eq!(own.len(), 3);
        for n in own {
            assert_eq!((events.prop_bool(n, "ExecuteEveryFrame"), pins(&events, n)), (Some(false), [1, 0, 0, 0, 0, 0]));
            assert!(events.find_in(n, S32, "Value").is_some());
        }
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        let mut copies: Vec<Vec<u8>> = Vec::new();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&rf.read_zs(path).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            let truth: Ainb = Ainb::parse(&magic_graph(&vanilla).unwrap()).unwrap();
            let data: Vec<u8> = sarc::get(&sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            let a: Ainb = Ainb::parse(&data).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            assert_eq!(a.write().unwrap(), data, "{actor} round trip");

            let top: usize = root(&a).unwrap();
            let all: Vec<u32> = a.params[top].group(2).iter().map(|p| p.a).collect();
            let was: Vec<u32> = truth.params[root(&truth).unwrap()].group(2).iter().map(|p| p.a).collect();
            assert_eq!((all.len(), &all[..was.len()]), (was.len() + 1, &was[..]), "{actor} adds one branch after the mask of truth");
            let pick: usize = all[was.len()] as usize;
            let (tick, rest): (usize, usize) = (kid(&a, pick, "True"), kid(&a, pick, "False"));
            assert_eq!((a.el_type(pick), a.el_name(tick), a.el_name(rest)), (7, crate::difficulty::regen::TIMER, IDLE));
            assert_eq!((a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (Some(0), Some(false)), "mask and speed are looked at every frame");
            assert_eq!((a.prop_f32(tick, "CountFrames"), a.prop_bool(tick, "IsLoop"), a.prop_bool(tick, "NoChangeWhenChildIsBusy")), (Some(60.0), Some(true), Some(false)));
            assert_eq!(a.el_name(kid(&a, tick, "NotFinish")), IDLE);
            let give: usize = kid(&a, tick, "Finish");
            assert_eq!((a.el_name(give), a.prop_bool(give, "ExecuteEveryFrame"), pins(&a, give)), (GIVE_RUPEE, Some(false), [1, 0, 0, 0, 0, 0]));
            assert_eq!(a.in_s32(give, "Value"), Some(1));

            let gate: usize = source(&a, pick, "Input");
            let (worn, moving): (usize, usize) = (source(&a, gate, "ValueA"), source(&a, gate, "ValueB"));
            assert_eq!([gate, worn, moving].map(|i| a.el_name(i)), [BOTH, BOTH, LESS]);
            assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(KEATON));
            assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
            assert_eq!(number(&a, moving, "F32"), (-1, 1.0));
            assert_eq!(a.el_name(usize::try_from(number(&a, moving, "F32Base").0).unwrap()), SPEED);

            assert!(rupee_graph(&data).is_err(), "a second patch is refused");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = [path, SCHEDULER].map(|p| t.get(p).unwrap());
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let after: [u32; 2] = [path, SCHEDULER].map(|p| t.get(p).unwrap());
            assert!(after[0] > before[0] && after[1] > before[1], "{actor} {before:?} {after:?}");
            copies.push(data);
        }
        assert_eq!(copies[0], copies[1], "both packs carry the same scheduler");
    }

    fn kids(a: &Ainb, node: usize) -> Vec<&str> {
        a.params[node].group(2).iter().map(|p| a.el_name(p.a as usize)).collect()
    }

    fn player_gravity(rf: &mut Romfs) -> f32 {
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(bunny::FILE).unwrap()).unwrap();
        let y: Byml = Byml::parse(&sarc::get(&es, "Player/PlayerGameParam/Player.game__player__PlayerGameParam.bgyml").unwrap().data).unwrap();
        match y.root.get("JumpGravityScale") {
            Some(crate::byml::Node::F32(v)) => *v,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_spooky_mask_floats_jumps_and_falls_with_every_bunny_hood_choice() {
        let Some(mut rf) = game() else { return };
        assert_eq!(player_gravity(&mut rf), JUMP_GRAVITY, "the float is a share of the game's own jump gravity");
        let insect: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/Animal_Insect.pack.zs").unwrap()).unwrap();
        let bug: Ainb = Ainb::parse(&sarc::get(&insect, "AI/Animal_Insect.root.ainb").unwrap().data).unwrap();
        let own: usize = bug.find_els(GRAVITY)[0];
        assert_eq!((bug.prop_bool(own, "ExecuteEveryFrame"), pins(&bug, own), number(&bug, own, "GravityScale")), (Some(false), [0, 0, 1, 0, 0, 0], (-1, 1.0)));
        for mode in [Mode::Off, Mode::Speed, Mode::Jump] {
            let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, bunny: mode, ..qol::Opts::default() };
            let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
            let outs: Vec<Out> = qol::stage(&mut rf, &qol::Opts { mask_effects: true, ..plain }, &|_: &str| None).unwrap();
            let mut copies: Vec<[Vec<u8>; 2]> = Vec::new();
            for (path, actor) in bunny::PACKS {
                let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
                assert_eq!(hits.len(), 1, "{path} is staged once");
                let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
                let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(path).unwrap()).unwrap();
                assert_eq!(sarc::get(&without, FALL).unwrap().data, sarc::get(&vanilla, FALL).unwrap().data, "{actor} without the setting");
                let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
                let files: [Vec<u8>; 2] = [JUMP.file, FALL].map(|f| sarc::get(&es, f).unwrap().data.clone());
                for (file, node, scale, data) in [(JUMP.file, JUMP.node, JUMP_FLOAT, &files[0]), (FALL, FALL_NODE, FALL_FLOAT, &files[1])] {
                    let a: Ainb = Ainb::parse(data).unwrap();
                    assert!(audit(&a).is_empty(), "{actor} {file} {mode:?}");
                    assert_eq!(&a.write().unwrap(), data, "{actor} {file} round trip");
                    let (parent, at): (usize, usize) = a.parent_of(a.find_els(node)[0]).unwrap();
                    let hooded: bool = file == JUMP.file && mode == Mode::Jump;
                    assert_eq!(a.params[parent].group(2).len(), 3 + usize::from(hooded), "{file} {mode:?}");
                    assert_eq!((a.find_els(SET_SPEED).len(), a.find_els(IS_ACTOR).len()), (usize::from(hooded), 1 + usize::from(hooded)), "{file} {mode:?}");
                    let pick: usize = a.params[parent].plugs[at + 1].a as usize;
                    assert_eq!((a.el_type(pick), a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (7, Some(0), Some(false)));
                    assert_eq!(a.el_name(kid(&a, pick, "False")), IDLE, "the game's own gravity is left alone without the mask");
                    let float: usize = a.find_els(GRAVITY)[0];
                    assert_eq!(a.find_els(GRAVITY).len(), 1);
                    assert_eq!(a.prop_bool(float, "ExecuteEveryFrame"), Some(true), "{node} writes its own gravity every frame, so a single write is lost");
                    assert_eq!((pins(&a, float), number(&a, float, "GravityScale")), ([0, 0, 1, 0, 0, 0], (-1, scale)));
                    let effect: usize = kid(&a, pick, "True");
                    if file == FALL {
                        assert_eq!((a.el_type(effect), kids(&a, effect)), (PARALLEL, vec![GRAVITY, NO_FALL_DAMAGE, FALL_START]));
                        assert_eq!(a.prop_bool(a.find_els(FALL_START)[0], "ExecuteEveryFrame"), Some(true));
                    } else {
                        assert_eq!(effect, float);
                    }
                    let worn: usize = source(&a, pick, "Input");
                    assert_eq!(a.el_name(worn), BOTH);
                    assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(SPOOKY));
                    assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                }
                assert!(jump_graph(&files[0]).is_err() && fall_graph(&files[1]).is_err(), "a second patch is refused");
                let mut t: Rst = rsizetable::load(&mut rf).unwrap();
                let before: [u32; 3] = [path, JUMP.file, FALL].map(|p| t.get(p).unwrap());
                staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
                let after: [u32; 3] = [path, JUMP.file, FALL].map(|p| t.get(p).unwrap());
                assert!(after.iter().zip(before).all(|(x, y)| *x > y), "{actor} {before:?} {after:?}");
                copies.push(files);
            }
            assert_eq!(copies[0], copies[1], "both packs carry the same jump and fall graphs");
        }
    }

    #[test]
    fn the_spooky_mask_slows_the_run_after_the_bunny_hood_in_every_player_pack() {
        let Some(mut rf) = game() else { return };
        for mode in [Mode::Off, Mode::Speed, Mode::Jump] {
            let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, bunny: mode, ..qol::Opts::default() };
            let outs: Vec<Out> = qol::stage(&mut rf, &qol::Opts { mask_effects: true, ..plain }, &|_: &str| None).unwrap();
            let mut copies: Vec<Vec<u8>> = Vec::new();
            for path in [bunny::FILE, bunny::ADULT_FILE, BASE_FILE] {
                let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
                assert_eq!(hits.len(), 1, "{path} is staged once");
                let data: Vec<u8> = sarc::get(&sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap(), WALK.file).unwrap().data.clone();
                let a: Ainb = Ainb::parse(&data).unwrap();
                assert!(audit(&a).is_empty(), "{path} {mode:?}");
                assert_eq!(a.write().unwrap(), data, "{path} round trip");
                let (parent, at): (usize, usize) = a.parent_of(a.find_els(WALK.node)[0]).unwrap();
                assert_eq!(a.params[parent].group(2).len(), 4, "{path} {mode:?}");
                let hood: usize = a.params[parent].plugs[at + 1].a as usize;
                let pick: usize = a.params[parent].plugs[at + 2].a as usize;
                assert_eq!((a.el_name(hood), a.el_type(pick)), (SET_SPEED, 7), "the mask reads the speed the hood leaves");
                assert_eq!((a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (Some(0), Some(false)));
                assert_eq!(a.el_name(kid(&a, pick, "False")), IDLE, "the hood's speed is kept without the mask");
                let set: usize = kid(&a, pick, "True");
                assert_eq!(a.el_name(set), SET_SPEED);
                assert_ne!(set, hood);
                let slow: usize = number(&a, set, "SpeedMps").0 as usize;
                assert_eq!((a.el_name(slow), number(&a, slow, "InputB")), (MUL, (-1, 0.8)));
                assert_eq!(a.el_name(number(&a, slow, "InputA").0 as usize), SPEED);
                let worn: usize = source(&a, pick, "Input");
                assert_eq!(a.el_name(worn), BOTH);
                assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(SPOOKY));
                assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                assert!(drift_graph(&data).is_err(), "a second patch is refused");
                let mut t: Rst = rsizetable::load(&mut rf).unwrap();
                let before: [u32; 2] = [path, WALK.file].map(|p| t.get(p).unwrap());
                staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
                let after: [u32; 2] = [path, WALK.file].map(|p| t.get(p).unwrap());
                assert!(after[0] > before[0] && after[1] > before[1], "{path} {before:?} {after:?}");
                copies.push(data);
            }
            assert!(copies.windows(2).all(|w| w[0] == w[1]), "all three packs carry the same walk graph");
        }
    }

    #[test]
    fn ice_and_fire_cost_a_heart_more_with_the_goron_and_zora_masks_but_not_in_god_mode() {
        let Some(mut rf) = game() else { return };
        let on: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &on, &|_: &str| None).unwrap();
        let gods: Vec<Out> = qol::stage(&mut rf, &qol::Opts { god: true, ..on }, &|_: &str| None).unwrap();
        for (path, actor) in bunny::PACKS {
            let hit: &Out = outs.iter().find(|x| x.path == path).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hit.z).unwrap()).unwrap();
            let god: Vec<Entry> = sarc::parse(&rf.zs.decompress(&gods.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(path).unwrap()).unwrap();
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = WEAKNESSES.map(|w| t.get(w.0).unwrap());
            staging::grow_out(&mut rf, &mut t, hit).unwrap();
            for ((file, action, mask), size) in WEAKNESSES.into_iter().zip(before) {
                assert!(HITS.contains(&(file, action)), "{file}");
                assert!(t.get(file).unwrap() > size, "{actor} {file}");
                let data: &[u8] = &sarc::get(&es, file).unwrap().data;
                let a: Ainb = Ainb::parse(data).unwrap();
                assert!(audit(&a).is_empty(), "{actor} {file}");
                assert_eq!(a.write().unwrap(), data, "{actor} {file} round trip");
                let (parent, at): (usize, usize) = a.parent_of(a.find_els(action)[0]).unwrap();
                let thorns: usize = a.params[parent].plugs[at + 1].a as usize;
                let pick: usize = a.params[parent].plugs[at + 2].a as usize;
                assert_eq!(a.el_name(kid(&a, thorns, "True")), SEND_LIFE, "{file} keeps the Skull Mask");
                let hurt: usize = kid(&a, pick, "True");
                assert_eq!((a.el_type(pick), a.el_name(hurt), a.el_name(kid(&a, pick, "False"))), (7, SET_LIFE, IDLE), "{file}");
                assert_eq!((a.prop_bool(hurt, "ExecuteEveryFrame"), pins(&a, hurt)), (Some(false), [2, 0, 0, 0, 0, 0]), "{file}");
                assert_eq!((a.in_s32(hurt, "SetType"), a.in_s32(hurt, "SetValue")), (Some(0), Some(-4)), "{file}");
                let worn: usize = source(&a, pick, "Input");
                assert_eq!(a.el_name(worn), BOTH);
                assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(mask));
                assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                assert!(weakness_graph(data, action, mask).is_err(), "a second patch is refused");

                let safe: &[u8] = &sarc::get(&god, file).unwrap().data;
                assert!(Ainb::parse(safe).unwrap().find_els(SET_LIFE).is_empty(), "{actor} {file} in God mode");
                assert_eq!(safe, thorns_graph(&sarc::get(&vanilla, file).unwrap().data, action).unwrap(), "{actor} {file} has only the Skull Mask edit in God mode");
            }
        }
    }

    #[test]
    fn the_skull_mask_hurts_the_enemy_behind_every_hit_once() {
        use crate::difficulty::fairy_cutscene::{patch_predie, REACTION_GRAPHS};
        let Some(mut rf) = game() else { return };
        let system: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/GameSystemActor.pack.zs").unwrap()).unwrap();
        let heal: Ainb = Ainb::parse(&sarc::get(&system, "AI/GameSystemActor.event.root.ainb").unwrap().data).unwrap();
        let own: usize = heal.find_els(SEND_LIFE)[0];
        assert_eq!((heal.prop_bool(own, "ExecuteEveryFrame"), pins(&heal, own)), (Some(false), [2, 0, 0, 0, 0, 1]));
        let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        let outs: Vec<Out> = qol::stage(&mut rf, &qol::Opts { mask_effects: true, ..plain }, &|_: &str| None).unwrap();
        let mut copies: Vec<Vec<Vec<u8>>> = Vec::new();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(path).unwrap()).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            let landing: &str = "AI/Player.action.reactionlanddamage.module.ainb";
            assert_eq!(sarc::get(&es, landing).unwrap().data, sarc::get(&vanilla, landing).unwrap().data, "a hard landing is not a hit");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: Vec<u32> = HITS.iter().map(|(f, _)| t.get(f).unwrap()).collect();
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let mut files: Vec<Vec<u8>> = Vec::new();
            for ((file, action), size) in HITS.into_iter().zip(before) {
                assert!(t.get(file).unwrap() > size, "{actor} {file}");
                assert_eq!(sarc::get(&without, file).unwrap().data, sarc::get(&vanilla, file).unwrap().data, "{actor} {file} without the setting");
                let data: Vec<u8> = sarc::get(&es, file).unwrap().data.clone();
                let a: Ainb = Ainb::parse(&data).unwrap();
                assert!(audit(&a).is_empty(), "{actor} {file}");
                assert_eq!(a.write().unwrap(), data, "{actor} {file} round trip");
                let (parent, at): (usize, usize) = a.parent_of(a.find_els(action)[0]).unwrap();
                let weak: usize = usize::from(WEAKNESSES.iter().any(|w| w.0 == file));
                assert_eq!((Some(parent), a.params[parent].group(2).len()), (root(&a), 3 + weak), "{file}");
                let pick: usize = a.params[parent].plugs[at + 1].a as usize;
                let send: usize = kid(&a, pick, "True");
                assert_eq!((a.el_type(pick), a.el_name(send), a.el_name(kid(&a, pick, "False"))), (7, SEND_LIFE, IDLE));
                assert_eq!((a.prop_bool(send, "ExecuteEveryFrame"), pins(&a, send)), (Some(false), pins(&heal, own)), "one hit back for each hit taken");
                assert_eq!((a.in_s32(send, "SetType"), a.in_s32(send, "SetValue")), (Some(0), Some(-4)), "{file}");
                let last: usize = a.find_els(LAST_HIT)[0];
                assert_eq!(a.input(5, a.find_in(send, 5, "Actor").unwrap()).unwrap().src as usize, last, "{file} hurts the attacker");
                let gate: usize = source(&a, pick, "Input");
                let (worn, known): (usize, usize) = (source(&a, gate, "ValueA"), source(&a, gate, "ValueB"));
                assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(SKULL));
                assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                assert_eq!((source(&a, known, "ValueA"), a.el_name(source(&a, known, "ValueB"))), (last, IS_ENEMY));
                assert!(thorns_graph(&data, action).is_err(), "a second patch is refused");
                if REACTION_GRAPHS.contains(&file) {
                    let fairy: Ainb = Ainb::parse(&patch_predie(&data).unwrap()).unwrap();
                    assert_eq!((fairy.find_els(SEND_LIFE).len(), fairy.params[root(&fairy).unwrap()].group(2).len()), (1, 4 + weak), "{file} keeps both edits");
                }
                files.push(data);
            }
            copies.push(files);
        }
        assert_eq!(copies[0], copies[1], "both packs carry the same hit graphs");
    }

    #[test]
    fn the_gerudo_mask_stands_through_hits_and_evades_faster_only_while_worn() {
        let Some(mut rf) = game() else { return };
        let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        let outs: Vec<Out> = qol::stage(&mut rf, &qol::Opts { mask_effects: true, ..plain }, &|_: &str| None).unwrap();
        let worn = |a: &Ainb, gate: usize| {
            assert_eq!(a.el_name(gate), BOTH);
            assert_eq!(a.in_str(source(a, gate, "ValueA"), "ActorFileName"), Some(GERUDO));
            assert_eq!(a.in_str(source(a, gate, "ValueB"), "GameDataFullName"), Some(WORN));
        };
        let link = |a: &Ainb, node: usize, pin: &str| -> usize { usize::try_from(number(a, node, pin).0).unwrap() };
        let files: Vec<&str> = REACTIONS.iter().map(|x| x.0).chain(EVASIONS.iter().map(|x| x.0)).collect();
        let mut copies: Vec<Vec<Vec<u8>>> = Vec::new();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(path).unwrap()).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: Vec<u32> = files.iter().map(|f| t.get(f).unwrap()).collect();
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            for (file, size) in files.iter().zip(before) {
                assert!(t.get(file).unwrap() > size, "{actor} {file}");
                assert_eq!(sarc::get(&without, file).unwrap().data, sarc::get(&vanilla, file).unwrap().data, "{actor} {file} without the setting");
            }
            let data: Vec<Vec<u8>> = files.iter().map(|f| sarc::get(&es, f).unwrap().data.clone()).collect();
            for ((file, verb), new) in REACTIONS.into_iter().zip(&data) {
                let old: Ainb = Ainb::parse(&sarc::get(&vanilla, file).unwrap().data).unwrap();
                let a: Ainb = Ainb::parse(new).unwrap();
                assert!(audit(&a).is_empty(), "{actor} {file}");
                let setter = |g: &Ainb| -> usize { SETTERS.iter().flat_map(|s| g.find_els(s)).find(|i| g.in_s32(*i, INPUT) == Some(verb)).unwrap() };
                let hit: usize = setter(&a);
                let (parent, plug): (usize, usize) = old.parent_of(setter(&old)).unwrap();
                let pick: usize = a.params[parent].plugs[plug].a as usize;
                assert_eq!((a.el_type(pick), a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (7, Some(0), Some(false)));
                let stand: usize = kid(&a, pick, "True");
                assert_eq!((kid(&a, pick, "False"), a.in_s32(stand, INPUT)), (hit, Some(WAIT_VERB)), "{file}");
                assert_eq!((a.el_name(stand), pins(&a, stand)), (a.el_name(hit), pins(&a, hit)), "{file}");
                worn(&a, source(&a, pick, "Input"));
                assert!(poise_graph(new, file, verb).is_err(), "a second patch is refused");
                let god: Ainb = Ainb::parse(&crate::no_knockback::patch_graph(new, file, verb, WAIT_VERB).unwrap()).unwrap();
                assert_eq!((god.in_s32(hit, INPUT), god.in_s32(stand, INPUT)), (Some(WAIT_VERB), Some(WAIT_VERB)), "{file} with God mode");
            }
            for ((file, action, speed), new) in EVASIONS.into_iter().zip(&data[REACTIONS.len()..]) {
                let old: Ainb = Ainb::parse(&sarc::get(&vanilla, file).unwrap().data).unwrap();
                let a: Ainb = Ainb::parse(new).unwrap();
                assert!(audit(&a).is_empty(), "{actor} {file}");
                let (parent, plug): (usize, usize) = old.parent_of(old.find_els(action)[0]).unwrap();
                assert_eq!(old.pool.get(old.params[parent].plugs[plug].b), Some("Jump"), "{file}");
                let both: usize = a.params[parent].plugs[plug].a as usize;
                assert_eq!((a.el_type(both), kids(&a, both)), (PARALLEL, vec![action, SET_SPEED]), "{file}");
                assert_eq!((a.prop_s32(both, "EndPolicy"), a.prop_s32(both, "ResultPolicy")), (Some(0), Some(0)));
                let cap: usize = link(&a, a.find_els(SET_SPEED)[0], "SpeedMps");
                let (fast, limit): (usize, usize) = (link(&a, cap, "a"), link(&a, cap, "b"));
                let rate: usize = link(&a, fast, "InputB");
                assert_eq!((a.el_name(cap), a.el_name(fast), a.el_name(link(&a, fast, "InputA"))), (MIN, MUL, SPEED), "{file}");
                assert_eq!((number(&a, rate, "A").1, number(&a, rate, "B").1), (1.5, 1.0), "{file}");
                assert_eq!((number(&a, limit, "A").1, number(&a, limit, "B").1), (speed * 1.5, OPEN), "{file}");
                for node in [rate, limit] {
                    worn(&a, source(&a, node, "Bool"));
                }
                assert!(evade_graph(new, action, speed).is_err(), "a second patch is refused");
            }
            copies.push(data);
        }
        assert_eq!(copies[0], copies[1], "both packs carry the same graphs");
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(bunny::FILE).unwrap()).unwrap();
        let speeds: Vec<(String, f32)> = es
            .iter()
            .filter(|e| e.name.ends_with("PlayerGameParam.bgyml"))
            .flat_map(|e| {
                let y: Byml = Byml::parse(&e.data).unwrap();
                ["BackFlipSpeed", "SideStepSpeed"].into_iter().filter_map(move |k| match y.root.get(k) {
                    Some(crate::byml::Node::F32(v)) => Some((k.to_string(), *v)),
                    _ => None,
                })
            })
            .collect();
        for (key, want) in [("BackFlipSpeed", EVASIONS[0].2), ("SideStepSpeed", EVASIONS[1].2)] {
            let found: Vec<f32> = speeds.iter().filter(|x| x.0 == key).map(|x| x.1).collect();
            assert!(!found.is_empty() && found.iter().all(|v| *v == want), "{key} {found:?}");
        }
    }

    #[test]
    fn later_edits_of_the_root_scheduler_still_fit_on_the_mask_branches() {
        let Some(mut rf) = game() else { return };
        for (path, actor) in bunny::PACKS {
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&rf.read_zs(path).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            let masks: Vec<u8> = rupee_graph(&magic_graph(&vanilla).unwrap()).unwrap();
            let combo: Vec<u8> = crate::difficulty::spawn::patch_graph(&masks).unwrap();
            let wheel: Vec<u8> = crate::ageless::hook_wheel::patch_scheduler(&combo).unwrap();
            let heard: Vec<crate::cosmetic::Heard> = vec![crate::cosmetic::Heard { event: "BGM_KokiriForest".to_string(), title: "Goron City".to_string() }];
            let song: Vec<u8> = crate::now_playing::graft(&wheel, &crate::now_playing::cards(&heard)).unwrap();
            let a: Ainb = Ainb::parse(&song).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            let t: Ainb = Ainb::parse(&masks).unwrap();
            let top: usize = root(&t).unwrap();
            let want: Vec<u32> = t.params[top].group(2).iter().map(|p| p.a).collect();
            let got: Vec<u32> = a.params[top].group(2).iter().map(|p| p.a).collect();
            assert_eq!((got.len(), &got[..want.len()]), (want.len() + 1, &want[..]), "{actor}");
        }
    }

    #[test]
    fn mask_effects_and_no_bottles_make_the_same_battle_music_edit() {
        let Some(mut rf) = game() else { return };
        for name in ["Enemy_Leever", "Enemy_Moblin"] {
            let raw: Vec<u8> = rf.read_zs(&format!("Pack/Actor/{name}.pack.zs")).unwrap();
            let edit = |no_bottles: bool, battle_bgm: bool| -> Option<Vec<u8>> { difficulty::edit_pack(&raw, &difficulty::Opts { no_bottles, battle_bgm, ..difficulty::Opts::default() }).unwrap() };
            let bottles: Option<Vec<u8>> = edit(true, false);
            assert!(bottles.is_some(), "{name}");
            assert_eq!(edit(false, true), bottles, "{name}");
            assert_eq!(edit(true, true), bottles, "{name}");
            assert_eq!(edit(false, false), None, "{name}");
        }
    }

    #[test]
    fn battle_music_has_to_stay_on() {
        use crate::difficulty::battle_bgm::refusal;
        assert_eq!(refusal(&Settings::default()), None);
        assert!(refusal(&with(&[(SETTING, Value::Bool(true))])).unwrap().contains(LABEL));
        assert!(refusal(&with(&[(difficulty::NO_BOTTLES, Value::Bool(true))])).unwrap().contains("No bottles in combat"));
    }
}
