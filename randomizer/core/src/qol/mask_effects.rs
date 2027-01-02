use crate::ageless::utility::selector;
use crate::ainb::build::{Spec, QUERY};
use crate::ainb::graft::clone_leaf;
use crate::ainb::{audit, root, Ainb, Plug};
use crate::difficulty::battle_bgm::THEME;
use crate::difficulty::enhance_enemies::{add_int_flags, get_int};
use crate::difficulty::flows::{BOSS_FLAG, MAX_LIFE, MINIBOSS_BGM};
use crate::difficulty::regen::{counter, ADD, HEAL as SET_LIFE, IDLE};
use crate::difficulty::spawn::{ADD_S32, CREATE, LESS_S32, PARALLEL, PICK_S32, ROOT as SCHEDULER};
use crate::enemy_health_bars::move_int_plug_to_group5 as int_link;
use crate::error::{Error as E, Res};
use crate::full_wallet::COUNT as RUPEES;
use crate::no_knockback::{FILES as REACTIONS, INPUT, SETTERS, WAIT_VERB};
use crate::qol::bunny::{Mode, ADULT_SCALE, IS_CHILD, JUMP, MASK as BUNNY, OPEN, WALK, WORN};
use crate::qol::truth_jar::{add_create, add_wake, NAME as JAR};
use crate::sarc;
use crate::settings::Setting;

pub const NUM: u16 = 774;
pub const SETTING: &str = "mask_effects";
pub const LABEL: &str = "Mask effects";
pub const TIP: &str = "Every wearable mask grants an effect while worn. Bunny Hood: sprint faster out of combat, but take double damage. Goron Mask: auto-roll while running, but being frozen costs an extra heart. Zora Mask: swim faster, but catching fire costs an extra heart. Mask of Truth: restore 10 magic every 10 seconds, but lose a quarter heart each time. Spooky Mask: float softly through jumps and falls with no fall damage, but run slower. Skull Mask: hurt enemies that strike you. Keaton Mask: earn an extra rupee whenever you collect rupees, but lose 20 when hit. Gerudo Mask: resist knockback and evade farther, but swim at half speed. Fairy-Kid Mask: restore a quarter heart every 10 seconds for 5 rupees. Princess Mask: undo the damage of any hit Link survives for 5 rupees per quarter heart.";
pub const NOTE_SPEED: &str = "Wearing the Bunny Hood makes Link run 1.5 times as fast out of combat, but take double damage. Leevers and Moblins now trigger battle music.";
pub const NOTE_JUMP: &str = "Wearing the Bunny Hood makes Link run 1.5 times as fast and jump 1.5 times as far out of combat, but take double damage. Leevers and Moblins now trigger battle music.";
pub const NOTE_ROLL: &str = "Wearing the Goron Mask automatically chains rolls while Link runs. Being frozen costs an extra heart.";
pub const NOTE_SWIM: &str = "Wearing the Zora Mask makes Link swim and dive up to 1.75 times as fast. Catching fire costs an extra heart.";
pub const NOTE_MAGIC: &str = "Wearing the Mask of Truth restores 10 magic every 10 seconds at the cost of a quarter heart, while Link's magic is below full and he has more than a quarter heart left.";
pub const NOTE_SPOOKY: &str = "Wearing the Spooky Mask makes Link float through jumps and falls with no fall damage, but run at 0.8 times his usual speed.";
pub const NOTE_SKULL: &str = "Wearing the Skull Mask deals retaliation damage to any enemy that hits Link.";
pub const NOTE_KEATON: &str = "Wearing the Keaton Mask grants Link an extra rupee whenever he collects rupees. Each hit costs him up to 20 rupees.";
pub const NOTE_GERUDO: &str = "Wearing the Gerudo Mask prevents hit knockback and boosts backflips and sidehops by 1.5 times. Link swims at 0.5 times his usual speed.";
pub const NOTE_FAIRY_KID: &str = "Wearing the Fairy-Kid Mask restores a quarter heart every 10 seconds at the cost of 5 rupees, while Link is hurt and can pay.";
pub const NOTE_PRINCESS: &str = "Wearing the Princess Mask undoes the damage of any hit Link survives, at the cost of 5 rupees per quarter heart. If he cannot pay for the whole hit, he takes it in full.";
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
pub const MAGIC_FRAMES: f32 = 600.0;
pub const MAGIC_COST: i32 = 1;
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
pub const BONUS: i32 = 1;
pub const FINE: i32 = 20;
pub const GIVE_RUPEE: &str = "OneshotIncreaseRupee";
pub const RUPEE_MAX: &str = "QueryIsRupeeMax";

pub const LAST_LIFE: &str = "Ootrr_MaskLastLife";
pub const LAST_RUPEE: &str = "Ootrr_MaskLastRupee";
pub const UNKNOWN: i32 = -1;
pub const TRACKERS: [(&str, i32); 2] = [(LAST_LIFE, 0), (LAST_RUPEE, UNKNOWN)];
pub const GET_LIFE: &str = "QueryGetLife";
pub const SUB_S32: &str = "QueryMathSubS32";
pub const SET_INT: &str = "OneShotSetNonStructGameDataInt";

pub const GERUDO: &str = "Armor_Child_Mask_Gerudo";
pub const EVADE_RATE: f32 = 1.5;
pub const GERUDO_SWIM_RATE: f32 = 0.5;
pub const EVASIONS: [(&str, &str, f32); 2] = [
    ("AI/Player.action.backflip.module.ainb", "ExecutePlayerBackFlip", 6.8),
    ("AI/Player.action.sidestep.module.ainb", "ExecutePlayerSideStep", 6.6),
];

pub const FAIRY_KID: &str = "Armor_Child_Mask_Amiibo0";
pub const FAIRY_FRAMES: f32 = 600.0;
pub const FAIRY_HEAL: i32 = 1;
pub const FAIRY_COST: i32 = -5;
pub const FAIRY_MIN_RUPEES: i32 = 5;

pub const PRINCESS: &str = "Armor_Child_Mask_Amiibo1";
pub const PRINCESS_RATE: i32 = 5;
pub const MUL_S32: &str = "QueryMathMulS32";

pub const HEAD: &str ="QueryEquipmentUserGetStaticEquipmentGameActorLink";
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

#[derive(Clone, Copy)]
enum Int {
    Fixed(i32),
    From(usize),
}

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

pub fn magic_graph(raw: &[u8], god: bool) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.find_els(CREATE).into_iter().any(|i| a.in_str(i, "ActorFileName") == Some(JAR)) {
        return Err(E::Format("mask of truth: the graph already makes the magic jar"));
    }
    let prefix: &str = "ootrr mask of truth";
    let worn: usize = add_mask_worn_check(&mut a, TRUTH, prefix)?;
    let room: usize = add_missing_magic(&mut a, prefix)?;
    let life: usize = a.add_node(&Spec::query(GET_LIFE, &format!("{prefix} life")).out(S32, "Life"))?;
    let spare: usize = add_less(&mut a, &format!("{prefix} spare"), Int::Fixed(MAGIC_COST), Int::From(life))?;
    let able: usize = join(&mut a, BOTH, &format!("{prefix} able"), room, spare)?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), worn, able)?;
    let jar: usize = add_create(&mut a, prefix)?;
    let effect: usize = if god {
        jar
    } else {
        let cost: usize = add_life(&mut a, &format!("{prefix} cost"), Int::Fixed(-MAGIC_COST))?;
        add_all(&mut a, &format!("{prefix} trade"), &[jar, cost])?
    };
    add_ticking_branch(&mut a, "mask of truth", prefix, MAGIC_FRAMES, gate, effect)?;
    let show: usize = add_wake(&mut a, prefix)?;
    add_scheduler_branch(&mut a, "mask of truth", show)?;
    checked(&a, "mask of truth")
}

pub fn fairy_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.find_els(IS_ACTOR).into_iter().any(|i| a.in_str(i, "ActorFileName") == Some(FAIRY_KID)) {
        return Err(E::Format("fairy-kid mask: the graph already checks for the mask"));
    }
    let prefix: &str = "ootrr fairy-kid mask";
    let worn: usize = add_mask_worn_check(&mut a, FAIRY_KID, prefix)?;
    let life: usize = a.add_node(&Spec::query(GET_LIFE, &format!("{prefix} life")).out(S32, "Life"))?;
    let max: usize = get_int(&mut a, &format!("{prefix} max"), MAX_LIFE)?;
    let hurt: usize = add_less(&mut a, &format!("{prefix} hurt"), Int::From(life), Int::From(max))?;
    let alive: usize = add_less(&mut a, &format!("{prefix} alive"), Int::Fixed(0), Int::From(life))?;
    let rupees: usize = get_int(&mut a, &format!("{prefix} rupees"), RUPEES)?;
    let rich: usize = add_covers(&mut a, &format!("{prefix} rich"), rupees, Int::Fixed(FAIRY_MIN_RUPEES))?;
    let needy: usize = join(&mut a, BOTH, &format!("{prefix} needy"), alive, hurt)?;
    let able: usize = join(&mut a, BOTH, &format!("{prefix} able"), needy, rich)?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), worn, able)?;
    let heal: usize = add_life(&mut a, &format!("{prefix} heal"), Int::Fixed(FAIRY_HEAL))?;
    let pay: usize = add_rupees(&mut a, &format!("{prefix} pay"), Int::Fixed(FAIRY_COST))?;
    let trade: usize = add_all(&mut a, &format!("{prefix} trade"), &[heal, pay])?;
    add_ticking_branch(&mut a, "fairy-kid mask", prefix, FAIRY_FRAMES, gate, trade)?;
    checked(&a, "fairy-kid mask")
}

fn add_all(a: &mut Ainb, seed: &str, steps: &[usize]) -> Res<usize> {
    let all: Spec = Spec::composite(PARALLEL, seed).prop(S32, "EndPolicy", vec![0; 4]).prop(S32, "ResultPolicy", vec![0; 4]);
    a.add_node(&steps.iter().fold(all, |s, n| s.kid(*n, "")))
}

fn add_life(a: &mut Ainb, seed: &str, value: Int) -> Res<usize> {
    let s: Spec = Spec::node(SET_LIFE, seed).prop(BOOL, "ExecuteEveryFrame", vec![0; 4]);
    add_with_ints(a, s, &[("SetType", Int::Fixed(ADD)), ("SetValue", value)])
}

fn add_rupees(a: &mut Ainb, seed: &str, value: Int) -> Res<usize> {
    let s: Spec = Spec::node(GIVE_RUPEE, seed).prop(BOOL, "ExecuteEveryFrame", vec![0; 4]);
    add_with_ints(a, s, &[("Value", value)])
}

fn add_covers(a: &mut Ainb, seed: &str, rupees: usize, cost: Int) -> Res<usize> {
    let short: usize = add_less(a, &format!("{seed} short"), Int::From(rupees), cost)?;
    a.add_node(&Spec::query(NOT, seed).linked(BOOL, "Bool", short, 0).out(BOOL, "Bool"))
}

fn add_ticking_branch(a: &mut Ainb, who: &str, prefix: &str, frames: f32, gate: usize, effect: usize) -> Res<()> {
    let wait: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} wait")))?;
    let tick: usize = a.add_node(&counter(&format!("{prefix} tick"), frames, true, wait, effect))?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{prefix} rest")))?;
    let pick: usize = selector(a, &format!("{prefix} pick"), gate, tick, rest)?;
    add_scheduler_branch(a, who, pick)
}

fn add_scheduler_branch(a: &mut Ainb, who: &str, pick: usize) -> Res<()> {
    let top: usize = root(a).filter(|i| a.el_type(*i) == PARALLEL).ok_or_else(|| E::Msg(format!("{who}: {SCHEDULER} does not start with a parallel")))?;
    let name: u32 = a.pool.add("");
    let end: usize = a.params[top].group(2).len();
    a.params[top].add_plug(2, end, Plug { a: pick as u32, b: name, extra: Vec::new() })
}

pub fn data_list(raw: &[u8]) -> Res<Vec<u8>> {
    add_int_flags(raw, &TRACKERS, SETTING)
}

fn with_int<'a>(s: Spec<'a>, pin: &'a str, v: Int) -> Spec<'a> {
    match v {
        Int::Fixed(n) => s.constant(S32, pin, n.to_le_bytes().to_vec()),
        Int::From(node) => s.linked(S32, pin, node, 0),
    }
}

fn add_with_ints(a: &mut Ainb, s: Spec, ints: &[(&str, Int)]) -> Res<usize> {
    let full: Spec = ints.iter().fold(s, |s, (pin, v)| with_int(s, pin, *v));
    let node: usize = a.add_node(&full)?;
    for (pin, v) in ints {
        if let Int::From(from) = v {
            int_link(a, node, *from, pin)?;
        }
    }
    Ok(node)
}

fn add_math(a: &mut Ainb, name: &str, seed: &str, x: Int, y: Int) -> Res<usize> {
    add_with_ints(a, Spec::query(name, seed).out(S32, "Result"), &[("InputA", x), ("InputB", y)])
}

fn add_less(a: &mut Ainb, seed: &str, x: Int, y: Int) -> Res<usize> {
    add_with_ints(a, Spec::query(LESS_S32, seed).out(BOOL, "Bool"), &[("S32", x), ("S32Base", y)])
}

fn add_store(a: &mut Ainb, seed: &str, name: &str, value: usize) -> Res<usize> {
    let key: Vec<u8> = text(a, name);
    let s: Spec = Spec::node(SET_INT, seed)
        .prop(BOOL, "ExecuteEveryFrame", vec![1, 0, 0, 0])
        .constant(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
        .constant(STR, "GameDataFullName", key);
    add_with_ints(a, s, &[("Value", Int::From(value))])
}

fn add_reaction(a: &mut Ainb, prefix: &str, changed: usize, steps: &[usize], other: usize) -> Res<usize> {
    let react: usize = add_all(a, &format!("{prefix} react"), steps)?;
    selector(a, &format!("{prefix} pick"), changed, react, other)
}

fn add_refund(a: &mut Ainb, now: usize, last: usize, hit: usize, other: usize) -> Res<usize> {
    let prefix: &str = "ootrr princess mask";
    let worn: usize = add_mask_worn_check(a, PRINCESS, prefix)?;
    let alive: usize = add_less(a, &format!("{prefix} alive"), Int::Fixed(0), Int::From(now))?;
    let survived: usize = join(a, BOTH, &format!("{prefix} survived"), hit, alive)?;
    let lost: usize = add_math(a, SUB_S32, &format!("{prefix} lost"), Int::From(last), Int::From(now))?;
    let cost: usize = add_math(a, MUL_S32, &format!("{prefix} cost"), Int::From(lost), Int::Fixed(PRINCESS_RATE))?;
    let rupees: usize = get_int(a, &format!("{prefix} rupees"), RUPEES)?;
    let rich: usize = add_covers(a, &format!("{prefix} rich"), rupees, Int::From(cost))?;
    let able: usize = join(a, BOTH, &format!("{prefix} able"), survived, rich)?;
    let gate: usize = join(a, BOTH, &format!("{prefix} gate"), worn, able)?;
    let price: usize = add_math(a, MUL_S32, &format!("{prefix} price"), Int::From(lost), Int::Fixed(-PRINCESS_RATE))?;
    let pay: usize = add_rupees(a, &format!("{prefix} pay"), Int::From(price))?;
    let heal: usize = add_life(a, &format!("{prefix} heal"), Int::From(lost))?;
    let keep: usize = add_store(a, &format!("{prefix} keep"), LAST_LIFE, last)?;
    add_reaction(a, prefix, gate, &[pay, heal, keep], other)
}

pub fn life_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.find_els(SET_INT).into_iter().any(|i| a.in_str(i, "GameDataFullName") == Some(LAST_LIFE)) {
        return Err(E::Format("mask effects: the scheduler already follows Link's life"));
    }
    let prefix: &str = "ootrr bunny hood";
    let now: usize = a.add_node(&Spec::query(GET_LIFE, &format!("{prefix} life")).out(S32, "Life"))?;
    let last: usize = get_int(&mut a, &format!("{prefix} last"), LAST_LIFE)?;
    let known: usize = add_less(&mut a, &format!("{prefix} known"), Int::Fixed(0), Int::From(last))?;
    let lost: usize = add_less(&mut a, &format!("{prefix} lost"), Int::From(now), Int::From(last))?;
    let hit: usize = join(&mut a, BOTH, &format!("{prefix} hit"), known, lost)?;
    let worn: usize = add_mask_worn_check(&mut a, BUNNY, prefix)?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), worn, hit)?;
    let delta: usize = add_math(&mut a, SUB_S32, &format!("{prefix} delta"), Int::From(now), Int::From(last))?;
    let next: usize = add_math(&mut a, ADD_S32, &format!("{prefix} next"), Int::From(now), Int::From(delta))?;
    let hurt: usize = add_life(&mut a, &format!("{prefix} hurt"), Int::From(delta))?;
    let after: usize = add_store(&mut a, &format!("{prefix} after"), LAST_LIFE, next)?;
    let same: usize = add_store(&mut a, &format!("{prefix} same"), LAST_LIFE, now)?;
    let refund: usize = add_refund(&mut a, now, last, hit, same)?;
    let pick: usize = add_reaction(&mut a, prefix, gate, &[hurt, after], refund)?;
    add_scheduler_branch(&mut a, "bunny hood", pick)?;
    checked(&a, "bunny hood and princess mask")
}

pub fn rupee_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(GIVE_RUPEE).is_empty() {
        return Err(E::Format("keaton mask: the graph already gives rupees"));
    }
    let prefix: &str = "ootrr keaton mask";
    let now: usize = get_int(&mut a, &format!("{prefix} now"), RUPEES)?;
    let last: usize = get_int(&mut a, &format!("{prefix} last"), LAST_RUPEE)?;
    let known: usize = add_less(&mut a, &format!("{prefix} known"), Int::Fixed(UNKNOWN), Int::From(last))?;
    let more: usize = add_less(&mut a, &format!("{prefix} more"), Int::From(last), Int::From(now))?;
    let gained: usize = join(&mut a, BOTH, &format!("{prefix} gained"), known, more)?;
    let worn: usize = add_mask_worn_check(&mut a, KEATON, prefix)?;
    let full: usize = a.add_node(&Spec::query(RUPEE_MAX, &format!("{prefix} full")).out(BOOL, "Bool"))?;
    let room: usize = a.add_node(&Spec::query(NOT, &format!("{prefix} room")).linked(BOOL, "Bool", full, 0).out(BOOL, "Bool"))?;
    let able: usize = join(&mut a, BOTH, &format!("{prefix} able"), worn, room)?;
    let gate: usize = join(&mut a, BOTH, &format!("{prefix} gate"), able, gained)?;
    let next: usize = add_math(&mut a, ADD_S32, &format!("{prefix} next"), Int::From(now), Int::Fixed(BONUS))?;
    let give: usize = add_rupees(&mut a, &format!("{prefix} give"), Int::Fixed(BONUS))?;
    let after: usize = add_store(&mut a, &format!("{prefix} after"), LAST_RUPEE, next)?;
    let same: usize = add_store(&mut a, &format!("{prefix} same"), LAST_RUPEE, now)?;
    let pick: usize = add_reaction(&mut a, prefix, gate, &[give, after], same)?;
    add_scheduler_branch(&mut a, "keaton mask", pick)?;
    checked(&a, "keaton mask")
}

pub fn fine_graph(raw: &[u8], action: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if !a.find_els(GIVE_RUPEE).is_empty() {
        return Err(E::Msg(format!("keaton mask: the graph of {action} already changes the rupees")));
    }
    let prefix: &str = "ootrr keaton mask";
    let now: usize = get_int(&mut a, &format!("{prefix} now"), RUPEES)?;
    let poor: usize = add_less(&mut a, &format!("{prefix} poor"), Int::From(now), Int::Fixed(FINE))?;
    let all: usize = add_math(&mut a, SUB_S32, &format!("{prefix} all"), Int::Fixed(0), Int::From(now))?;
    let cost_seed: String = format!("{prefix} cost");
    let cost_node: Spec = Spec::query(PICK_S32, &cost_seed).linked(BOOL, "Bool", poor, 0).out(S32, "S32");
    let cost: usize = add_with_ints(&mut a, cost_node, &[("FalseValue", Int::Fixed(-FINE)), ("TrueValue", Int::From(all))])?;
    let pay: usize = add_rupees(&mut a, &format!("{prefix} pay"), Int::From(cost))?;
    let pick: usize = add_while_worn(&mut a, KEATON, prefix, pay)?;
    run_after(&mut a, "keaton mask", action, pick)?;
    checked(&a, "keaton mask")
}

pub fn fine_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    for (file, action) in HITS {
        let g: Vec<u8> = fine_graph(&sarc::get(&es, file).ok_or_else(|| E::Msg(format!("keaton mask: the player pack has no {file}")))?.data, action)?;
        sarc::set(&mut es, file, g);
    }
    sarc::write(&es)
}

pub fn scheduler_pack(raw: &[u8], god: bool) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let magic: Vec<u8> = magic_graph(&sarc::get(&es, SCHEDULER).ok_or(E::Format("mask effects: the player pack has no root scheduler"))?.data, god)?;
    let rupees: Vec<u8> = rupee_graph(&magic)?;
    let fairy: Vec<u8> = fairy_graph(&rupees)?;
    let g: Vec<u8> = if god { fairy } else { life_graph(&fairy)? };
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
    use crate::qol::mask_shelf::SHELVES;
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
        assert!(o.notes().contains(&NOTE_FAIRY_KID.to_string()));
        assert!(o.notes().contains(&NOTE_PRINCESS.to_string()));
        assert!(NOTE_FAIRY_KID.contains(&format!("every {} seconds at the cost of {} rupees", FAIRY_FRAMES / 60.0, -FAIRY_COST)));
        assert!(NOTE_PRINCESS.contains(&format!("{PRINCESS_RATE} rupees per quarter heart")));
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
            assert_eq!(off.seed_file.drops, on.seed_file.drops, "{seed}");
            assert!(SHELVES.iter().all(|s| !on.seed_file.placements.keys().any(|l| l.contains(s.item) || l.contains(s.flow))), "{seed}: the shelf is no check");
        }
        let mut bad: Vec<String> = Vec::new();
        let (off, on): (qol::Opts, qol::Opts) = (qol::read(&Settings::default(), &mut bad), qol::read(&with(&[(SETTING, Value::Bool(true))]), &mut bad));
        assert!(bad.is_empty());
        assert_eq!(off.logic(), on.logic());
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
    fn the_mask_of_truth_trades_one_life_for_a_magic_jar_every_ten_seconds_while_worn() {
        use crate::difficulty::backup::{PLACE, READY, SPLIT, WAKE};
        use crate::qol::truth_jar::KEY;
        let Some(mut rf) = game() else { return };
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
            assert_eq!((kids.len(), &kids[..was.len()]), (was.len() + 5, &was[..]), "{actor} keeps the three schedulers");
            let pick: usize = kids[was.len()] as usize;
            let (tick, rest): (usize, usize) = (kid(&a, pick, "True"), kid(&a, pick, "False"));
            assert_eq!((a.el_type(pick), a.el_name(tick), a.el_name(rest)), (7, crate::difficulty::regen::TIMER, IDLE));
            assert_eq!((a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (Some(0), Some(false)), "the mask is looked at every frame");
            assert_eq!((a.prop_f32(tick, "CountFrames"), a.prop_bool(tick, "IsLoop"), a.prop_bool(tick, "NoChangeWhenChildIsBusy")), (Some(600.0), Some(true), Some(false)));
            assert_eq!(a.el_name(kid(&a, tick, "NotFinish")), IDLE);
            let trade: usize = kid(&a, tick, "Finish");
            assert_eq!((a.el_type(trade), self::kids(&a, trade)), (PARALLEL, vec![CREATE, SET_LIFE]));
            let [jar, cost]: [usize; 2] = [0, 1].map(|i| a.params[trade].group(2)[i].a as usize);
            let spawn: Ainb = Ainb::parse(&difficulty::spawn::patch_graph(&vanilla).unwrap()).unwrap();
            for (node, mine) in [(CREATE, jar), (WAKE, a.find_els(WAKE)[0])] {
                let theirs: usize = spawn.find_els(node)[0];
                assert_eq!((pins(&a, mine), a.prop_bool(mine, "ExecuteEveryFrame")), (pins(&spawn, theirs), spawn.prop_bool(theirs, "ExecuteEveryFrame")), "{node} has the pins of the spawn combo's");
            }
            assert_eq!((a.in_str(jar, "ActorFileName"), a.in_str(jar, "Key"), a.in_s32(jar, "Index")), (Some("Obj_C_TruthMagic"), Some(KEY), Some(0)));
            assert_eq!((a.in_s32(cost, "SetType"), a.in_s32(cost, "SetValue"), a.prop_bool(cost, "ExecuteEveryFrame")), (Some(ADD), Some(-1), Some(false)));

            let show: usize = kids[was.len() + 1] as usize;
            let (wake, ready): (usize, usize) = (kid(&a, show, "True"), source(&a, show, "Input"));
            assert_eq!([wake, ready, kid(&a, show, "False")].map(|i| a.el_name(i)), [WAKE, READY, IDLE]);
            assert_eq!([wake, ready].map(|i| a.in_str(i, "Key")), [Some(KEY); 2]);
            let at: usize = usize::try_from(a.input(VEC, a.find_in(wake, VEC, "Pos").unwrap()).unwrap().src).unwrap();
            assert_eq!((a.el_name(at), a.find_els(PLACE).len()), (SPLIT, 1), "the jar wakes right at Link");

            let gate: usize = source(&a, pick, "Input");
            for (w, due) in [
                (start(TRUTH), true),
                (World { life: 2, ..start(TRUTH) }, true),
                (World { life: 1, ..start(TRUTH) }, false),
                (World { life: 0, ..start(TRUTH) }, false),
                (World { magic: 479, ..start(TRUTH) }, true),
                (World { magic: 480, ..start(TRUTH) }, false),
                (start(KEATON), false),
                (start(""), false),
            ] {
                assert_eq!(truth(&a, gate, &w), due, "{actor} {w:?}");
            }
            let god: Ainb = Ainb::parse(&magic_graph(&vanilla, true).unwrap()).unwrap();
            let [free] = god.find_els(CREATE)[..] else { panic!("{actor} God mode makes one jar") };
            assert_eq!(god.el_name(god.parent_of(free).unwrap().0), crate::difficulty::regen::TIMER);
            assert!(god.find_els(SET_LIFE).is_empty(), "{actor} God mode pays nothing");

            let (worn, able): (usize, usize) = (source(&a, gate, "ValueA"), source(&a, gate, "ValueB"));
            let room: usize = source(&a, able, "ValueA");
            assert_eq!([gate, worn, able, room].map(|i| a.el_name(i)), [BOTH, BOTH, BOTH, LESS_S32]);
            let flags: [Option<&str>; 2] = ["S32", "S32Base"].map(|p| a.in_str(a.input(S32, a.find_in(room, S32, p).unwrap()).unwrap().src as usize, "GameDataFullName"));
            assert_eq!(flags, [Some(MAGIC), Some(MAGIC_MAX)], "a full or missing meter is left alone");
            assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(TRUTH));
            assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));

            assert!(magic_graph(&data, false).is_err(), "a second patch is refused");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = [path, SCHEDULER].map(|p| t.get(p).unwrap());
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let after: [u32; 2] = [path, SCHEDULER].map(|p| t.get(p).unwrap());
            assert!(after[0] > before[0] && after[1] > before[1], "{actor} {before:?} {after:?}");
            copies.push(data);
        }
        assert_eq!(copies[0], copies[1], "both packs carry the same scheduler");
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct World<'a> {
        mask: &'a str,
        life: i32,
        full: i32,
        rupees: i32,
        cap: i32,
        magic: i32,
        last_life: i32,
        last_rupee: i32,
    }

    fn start(mask: &str) -> World<'_> {
        World { mask, life: 12, full: 12, rupees: 30, cap: 99, magic: 40, last_life: 0, last_rupee: UNKNOWN }
    }

    fn whole(a: &Ainb, node: usize, pin: &str, w: &World) -> i32 {
        let x: crate::ainb::Input = a.input(S32, a.find_in(node, S32, pin).unwrap()).unwrap();
        let Ok(from) = usize::try_from(x.src) else { return i32::from_le_bytes(x.val[..4].try_into().unwrap()) };
        assert!(a.params[node].group(5).iter().any(|p| p.a as usize == from && a.pool.get(p.b) == Some(pin)), "{} {pin} is linked the way the game links whole numbers", a.el_name(node));
        match a.el_name(from) {
            GET_LIFE => w.life,
            ADD_S32 => whole(a, from, "InputA", w) + whole(a, from, "InputB", w),
            SUB_S32 => whole(a, from, "InputA", w) - whole(a, from, "InputB", w),
            MUL_S32 => whole(a, from, "InputA", w) * whole(a, from, "InputB", w),
            PICK_S32 => whole(a, from, if truth(a, source(a, from, "Bool"), w) { "TrueValue" } else { "FalseValue" }, w),
            _ => match a.in_str(from, "GameDataFullName") {
                Some(RUPEES) => w.rupees,
                Some(MAGIC) => w.magic,
                Some(MAGIC_MAX) => 480,
                Some(MAX_LIFE) => w.full,
                Some(LAST_LIFE) => w.last_life,
                Some(LAST_RUPEE) => w.last_rupee,
                other => panic!("{} {other:?} gives no number", a.el_name(from)),
            },
        }
    }

    fn truth(a: &Ainb, node: usize, w: &World) -> bool {
        match a.el_name(node) {
            BOTH => truth(a, source(a, node, "ValueA"), w) && truth(a, source(a, node, "ValueB"), w),
            NOT => !truth(a, source(a, node, "Bool"), w),
            LESS_S32 => whole(a, node, "S32", w) < whole(a, node, "S32Base", w),
            RUPEE_MAX => w.rupees >= w.cap,
            IS_ACTOR => a.in_str(node, "ActorFileName") == Some(w.mask),
            GET_BOOL => a.in_str(node, "GameDataFullName") == Some(WORN) && !w.mask.is_empty(),
            other => panic!("{other} gives no answer"),
        }
    }

    fn frame<'a>(a: &Ainb, pick: usize, was: World<'a>) -> World<'a> {
        let mut taken: usize = pick;
        while a.el_type(taken) == 7 {
            taken = kid(a, taken, if truth(a, source(a, taken, "Input"), &was) { "True" } else { "False" });
        }
        let steps: Vec<usize> = if a.el_type(taken) == PARALLEL { a.params[taken].group(2).iter().map(|p| p.a as usize).collect() } else { vec![taken] };
        let mut w: World = was;
        for n in steps {
            match (a.el_name(n), a.in_str(n, "GameDataFullName")) {
                (SET_LIFE, _) => {
                    assert_eq!((a.in_s32(n, "SetType"), a.prop_bool(n, "ExecuteEveryFrame")), (Some(ADD), Some(false)));
                    w.life += whole(a, n, "SetValue", &was);
                }
                (GIVE_RUPEE, _) => {
                    assert_eq!(a.prop_bool(n, "ExecuteEveryFrame"), Some(false));
                    w.rupees += whole(a, n, "Value", &was);
                }
                (SET_INT, Some(name)) => {
                    assert_eq!(a.prop_bool(n, "ExecuteEveryFrame"), Some(true), "{name} follows every frame");
                    let value: i32 = whole(a, n, "Value", &was);
                    if name == LAST_LIFE { w.last_life = value } else { w.last_rupee = value }
                }
                (IDLE, _) => {}
                other => panic!("{other:?}"),
            }
        }
        w
    }

    fn settled<'a>(a: &Ainb, pick: usize, w: World<'a>) -> World<'a> {
        let once: World = frame(a, pick, w);
        let twice: World = frame(a, pick, once);
        assert_eq!(once, twice, "one change is answered once");
        once
    }

    #[test]
    fn both_trackers_are_memory_only_numbers_next_to_every_other_game_data_edit() {
        use crate::byml::Node;
        use crate::chest_slot::LIST;
        let Some(mut rf) = game() else { return };
        let plain: qol::Opts = qol::Opts { navi: qol::navi_return::Mode::Everywhere, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        let outs: Vec<Out> = qol::stage(&mut rf, &qol::Opts { mask_effects: true, ..plain }, &|_: &str| None).unwrap();
        let mut list = |all: &[Out]| -> Byml {
            let hits: Vec<&Out> = all.iter().filter(|x| x.path == LIST).collect();
            assert_eq!(hits.len(), 1, "the list is staged once");
            Byml::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap()
        };
        let (was, now): (Byml, Byml) = (list(&off), list(&outs));
        let (Node::Map(old), Node::Map(new)) = (was.root.get("Data").unwrap(), now.root.get("Data").unwrap()) else { panic!("the list holds tables") };
        assert_eq!(old.len(), new.len());
        for ((kind, a), (_, b)) in old.iter().zip(new) {
            if kind != "Int" {
                assert!(a == b, "{kind} keeps the other edits");
                continue;
            }
            let (a, b): (&[Node], &[Node]) = (a.as_arr().unwrap(), b.as_arr().unwrap());
            assert!(b[..a.len()] == *a);
            let rows: Vec<Node> = [("Ootrr_MaskLastLife", 0), ("Ootrr_MaskLastRupee", -1)]
                .map(|(name, first): (&str, i32)| {
                    Node::Map(vec![
                        ("DefaultValue".to_string(), Node::I32(first)),
                        ("Hash".to_string(), Node::U32(crate::murmur::murmur3_32(name.as_bytes(), 0))),
                        ("ResetTypeValue".to_string(), Node::I32(0)),
                        ("SaveFileIndex".to_string(), Node::I32(-1)),
                    ])
                })
                .to_vec();
            assert!(b[a.len()..] == rows[..]);
        }
    }

    #[test]
    fn the_bunny_hood_doubles_every_loss_of_life_once_but_not_in_god_mode() {
        let Some(mut rf) = game() else { return };
        let on: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &on, &|_: &str| None).unwrap();
        let gods: Vec<Out> = qol::stage(&mut rf, &qol::Opts { god: true, ..on }, &|_: &str| None).unwrap();
        for path in [bunny::FILE, bunny::ADULT_FILE, BASE_FILE] {
            let mut graph = |all: &[Out]| -> Vec<u8> {
                let out: &Out = all.iter().find(|x| x.path == path).unwrap();
                sarc::get(&sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone()
            };
            let (data, safe): (Vec<u8>, Vec<u8>) = (graph(&outs), graph(&gods));
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&rf.read_zs(path).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            assert_eq!(safe, fairy_graph(&rupee_graph(&magic_graph(&vanilla, true).unwrap()).unwrap()).unwrap(), "{path} has no life tracker in God mode");
            let a: Ainb = Ainb::parse(&data).unwrap();
            assert!(audit(&a).is_empty(), "{path}");
            assert_eq!(a.write().unwrap(), data, "{path} round trip");
            let pick: usize = a.params[root(&a).unwrap()].group(2).last().unwrap().a as usize;
            assert_eq!((a.el_type(pick), a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (7, Some(0), Some(false)));
            assert_eq!(kids(&a, kid(&a, pick, "True")), [SET_LIFE, SET_INT], "the life changes before the tracker");

            let hooded: World = settled(&a, pick, start("Armor_Child_Mask_Bunny"));
            assert_eq!((hooded.life, hooded.last_life), (12, 12), "{path} spawning costs nothing");
            let hit: World = settled(&a, pick, World { life: 9, ..hooded });
            assert_eq!((hit.life, hit.last_life), (6, 6), "{path} a loss of 3 costs 6");
            let healed: World = settled(&a, pick, World { life: 10, ..hit });
            assert_eq!((healed.life, healed.last_life), (10, 10), "{path} healing is left alone");
            let bare: World = settled(&a, pick, World { life: 7, mask: KEATON, ..healed });
            assert_eq!((bare.life, bare.last_life), (7, 7), "{path} other masks take the plain hit");
            let swapped: World = settled(&a, pick, World { mask: "Armor_Child_Mask_Bunny", ..bare });
            assert_eq!(swapped.life, 7, "{path} putting the hood on costs nothing");
            assert!(life_graph(&data).is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn the_princess_mask_buys_back_every_loss_link_survives_and_can_pay_for() {
        let Some(mut rf) = game() else { return };
        let user: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/GameDataActor.pack.zs").unwrap()).unwrap();
        let sums: Ainb = Ainb::parse(&sarc::get(&user, "AI/GameDataActor.event.root.ainb").unwrap().data).unwrap();
        let theirs: usize = sums.find_els(MUL_S32)[0];
        let on: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &on, &|_: &str| None).unwrap();
        let gods: Vec<Out> = qol::stage(&mut rf, &qol::Opts { god: true, ..on }, &|_: &str| None).unwrap();
        for path in [bunny::FILE, bunny::ADULT_FILE, BASE_FILE] {
            let mut graph = |all: &[Out]| -> Vec<u8> {
                let out: &Out = all.iter().find(|x| x.path == path).unwrap();
                sarc::get(&sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone()
            };
            let (data, safe): (Vec<u8>, Vec<u8>) = (graph(&outs), graph(&gods));
            let god: Ainb = Ainb::parse(&safe).unwrap();
            assert!(god.find_els(MUL_S32).is_empty(), "{path} God mode buys nothing back");
            assert!(!god.find_els(IS_ACTOR).into_iter().any(|i| god.in_str(i, "ActorFileName") == Some("Armor_Child_Mask_Amiibo1")));
            let a: Ainb = Ainb::parse(&data).unwrap();
            assert!(audit(&a).is_empty(), "{path}");
            assert_eq!(a.write().unwrap(), data, "{path} round trip");
            for mine in a.find_els(MUL_S32) {
                for pin in ["InputA", "InputB"] {
                    assert!(a.find_in(mine, S32, pin).is_some() && sums.find_in(theirs, S32, pin).is_some(), "{pin} is a pin of the game's own multiplication");
                }
            }
            let writers: usize = a.find_els(SET_INT).into_iter().filter(|i| a.in_str(*i, "GameDataFullName") == Some(LAST_LIFE)).count();
            let pick: usize = a.params[root(&a).unwrap()].group(2).last().unwrap().a as usize;
            let refund: usize = kid(&a, pick, "False");
            assert_eq!((a.el_type(refund), a.prop_s32(refund, "CalculateTiming"), a.prop_bool(refund, "IsNoSelectWhenChildBusy")), (7, Some(0), Some(false)));
            assert_eq!(kids(&a, kid(&a, refund, "True")), [GIVE_RUPEE, SET_LIFE, SET_INT], "the price is taken before the life comes back");
            assert_eq!((a.el_name(kid(&a, refund, "False")), writers), (SET_INT, 3), "{path} one of three writers runs each frame");

            let masked: World = settled(&a, pick, start("Armor_Child_Mask_Amiibo1"));
            assert_eq!((masked.life, masked.last_life, masked.rupees), (12, 12, 30), "{path} a loaded save costs nothing");
            for (life, had, left, rupees) in [(9, 30, 12, 15), (9, 15, 12, 0), (9, 14, 9, 14), (11, 5, 12, 0), (11, 4, 11, 4), (1, 99, 12, 44), (0, 99, 0, 99), (-3, 99, -3, 99)] {
                let hit: World = settled(&a, pick, World { life, rupees: had, ..masked });
                assert_eq!((hit.life, hit.last_life, hit.rupees), (left, left, rupees), "{path} falling to {life} with {had} rupees");
            }
            let again: World = settled(&a, pick, World { life: 10, ..settled(&a, pick, World { life: 9, ..masked }) });
            assert_eq!((again.life, again.rupees), (12, 5), "{path} the next hit is paid for too");
            let healed: World = settled(&a, pick, World { life: 8, last_life: 6, ..masked });
            assert_eq!((healed.life, healed.last_life, healed.rupees), (8, 8, 30), "{path} healing costs nothing");
            let bare: World = settled(&a, pick, World { life: 9, mask: SKULL, ..masked });
            assert_eq!((bare.life, bare.rupees), (9, 30), "{path} other masks take the plain hit");
            let swapped: World = settled(&a, pick, World { mask: "Armor_Child_Mask_Amiibo1", ..bare });
            assert_eq!((swapped.life, swapped.rupees), (9, 30), "{path} putting the mask on buys nothing back");
            let hooded: World = settled(&a, pick, World { life: 9, mask: "Armor_Child_Mask_Bunny", ..masked });
            assert_eq!((hooded.life, hooded.last_life, hooded.rupees), (6, 6, 30), "{path} the hood still doubles the hit for free");
        }
    }

    #[test]
    fn the_fairy_kid_mask_sells_one_life_for_five_rupees_every_ten_seconds() {
        use crate::byml::Node;
        let Some(mut rf) = game() else { return };
        let flags: Byml = Byml::parse(&rf.read_zs(crate::chest_slot::LIST).unwrap()).unwrap();
        let hash: Node = Node::U32(crate::murmur::murmur3_32(MAX_LIFE.as_bytes(), 0));
        assert!(flags.root.get("Data").unwrap().get("Int").unwrap().as_arr().unwrap().iter().any(|f| f.get("Hash") == Some(&hash)), "the game counts {MAX_LIFE}");
        let on: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &on, &|_: &str| None).unwrap();
        for path in [bunny::FILE, bunny::ADULT_FILE, BASE_FILE] {
            let out: &Out = outs.iter().find(|x| x.path == path).unwrap();
            let data: Vec<u8> = sarc::get(&sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            let a: Ainb = Ainb::parse(&data).unwrap();
            assert!(audit(&a).is_empty(), "{path}");
            assert_eq!(a.write().unwrap(), data, "{path} round trip");

            let top: &[Plug] = a.params[root(&a).unwrap()].group(2);
            let pick: usize = top[top.len() - 2].a as usize;
            let tick: usize = kid(&a, pick, "True");
            assert_eq!((a.el_type(pick), a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (7, Some(0), Some(false)));
            assert_eq!((a.el_name(tick), a.prop_f32(tick, "CountFrames"), a.prop_bool(tick, "IsLoop")), (crate::difficulty::regen::TIMER, Some(600.0), Some(true)));
            assert_eq!([kid(&a, pick, "False"), kid(&a, tick, "NotFinish")].map(|i| a.el_name(i)), [IDLE; 2]);
            let trade: usize = kid(&a, tick, "Finish");
            assert_eq!((a.el_type(trade), kids(&a, trade)), (PARALLEL, vec![SET_LIFE, GIVE_RUPEE]));
            let [heal, pay]: [usize; 2] = [0, 1].map(|i| a.params[trade].group(2)[i].a as usize);
            assert_eq!((a.in_s32(heal, "SetType"), a.in_s32(heal, "SetValue"), a.prop_bool(heal, "ExecuteEveryFrame")), (Some(ADD), Some(1), Some(false)));
            assert_eq!((a.in_s32(pay, "Value"), a.prop_bool(pay, "ExecuteEveryFrame")), (Some(-5), Some(false)));

            let gate: usize = source(&a, pick, "Input");
            let hurt: World = World { life: 11, ..start("Armor_Child_Mask_Amiibo0") };
            for (w, due) in [
                (hurt, true),
                (World { life: 1, ..hurt }, true),
                (World { life: 0, ..hurt }, false),
                (World { life: 12, ..hurt }, false),
                (World { life: 12, full: 16, ..hurt }, true),
                (World { rupees: 5, ..hurt }, true),
                (World { rupees: 4, ..hurt }, false),
                (World { rupees: 0, ..hurt }, false),
                (World { mask: PRINCESS, ..hurt }, false),
                (World { mask: "", ..hurt }, false),
            ] {
                assert_eq!(truth(&a, gate, &w), due, "{path} {w:?}");
            }
            assert!(fairy_graph(&data).is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn every_hit_costs_up_to_twenty_rupees_with_the_keaton_mask() {
        let Some(mut rf) = game() else { return };
        let on: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &on, &|_: &str| None).unwrap();
        for (path, actor) in bunny::PACKS {
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&outs.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            for (file, action) in HITS {
                let data: &[u8] = &sarc::get(&es, file).unwrap().data;
                let a: Ainb = Ainb::parse(data).unwrap();
                assert!(audit(&a).is_empty(), "{actor} {file}");
                assert_eq!(a.write().unwrap(), data, "{actor} {file} round trip");
                let [pay] = a.find_els(GIVE_RUPEE)[..] else { panic!("{actor} {file} pays in one place") };
                let (pick, _): (usize, usize) = a.parent_of(pay).unwrap();
                assert_eq!(a.parent_of(pick).unwrap().0, a.parent_of(a.find_els(action)[0]).unwrap().0, "{file} pays beside the hit");
                for (had, left) in [(99, 79), (21, 1), (20, 0), (19, 0), (1, 0), (0, 0)] {
                    assert_eq!(frame(&a, pick, World { rupees: had, ..start(KEATON) }).rupees, left, "{actor} {file} with {had}");
                }
                assert_eq!(frame(&a, pick, start(SKULL)), start(SKULL), "{actor} {file} is free with another mask");
                assert!(fine_graph(data, action).is_err(), "a second patch is refused");
            }
        }
    }

    #[test]
    fn the_keaton_mask_adds_one_rupee_to_every_gain_while_worn() {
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
            let truth: Ainb = Ainb::parse(&magic_graph(&vanilla, false).unwrap()).unwrap();
            let data: Vec<u8> = sarc::get(&sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap(), SCHEDULER).unwrap().data.clone();
            let a: Ainb = Ainb::parse(&data).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            assert_eq!(a.write().unwrap(), data, "{actor} round trip");

            let top: usize = root(&a).unwrap();
            let all: Vec<u32> = a.params[top].group(2).iter().map(|p| p.a).collect();
            let was: Vec<u32> = truth.params[root(&truth).unwrap()].group(2).iter().map(|p| p.a).collect();
            assert_eq!((all.len(), &all[..was.len()]), (was.len() + 3, &was[..]), "{actor} adds the fairy-kid mask and both trackers after the mask of truth");
            let pick: usize = all[was.len()] as usize;
            assert_eq!((a.el_type(pick), a.prop_s32(pick, "CalculateTiming"), a.prop_bool(pick, "IsNoSelectWhenChildBusy")), (7, Some(0), Some(false)), "the rupees are looked at every frame");
            assert_eq!(kids(&a, kid(&a, pick, "True")), [GIVE_RUPEE, SET_INT]);

            let ready: World = settled(&a, pick, start(KEATON));
            assert_eq!((ready.rupees, ready.last_rupee), (30, 30), "{actor} a loaded save pays nothing");
            let richer: World = settled(&a, pick, World { rupees: 35, ..ready });
            assert_eq!((richer.rupees, richer.last_rupee), (36, 36), "{actor} five rupees become six");
            let spent: World = settled(&a, pick, World { rupees: 16, ..richer });
            assert_eq!((spent.rupees, spent.last_rupee), (16, 16), "{actor} spending pays nothing");
            let empty: World = settled(&a, pick, World { rupees: 0, ..spent });
            assert_eq!(settled(&a, pick, World { rupees: 1, ..empty }).rupees, 2, "{actor} an empty wallet counts too");
            let capped: World = settled(&a, pick, World { rupees: 99, ..richer });
            assert_eq!((capped.rupees, capped.last_rupee), (99, 99), "{actor} a full wallet stays full");
            let other: World = settled(&a, pick, World { rupees: 41, mask: SKULL, ..richer });
            assert_eq!(other.rupees, 41, "{actor} other masks pay nothing");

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
                let fined: Vec<u8> = fine_graph(&sarc::get(&vanilla, file).unwrap().data, action).unwrap();
                assert_eq!(safe, thorns_graph(&fined, action).unwrap(), "{actor} {file} has only the Keaton and Skull Mask edits in God mode");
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
                assert_eq!((Some(parent), a.params[parent].group(2).len()), (root(&a), 4 + weak), "{file}");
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
                    assert_eq!((fairy.find_els(SEND_LIFE).len(), fairy.params[root(&fairy).unwrap()].group(2).len()), (1, 5 + weak), "{file} keeps both edits");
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
            let masks: Vec<u8> = life_graph(&fairy_graph(&rupee_graph(&magic_graph(&vanilla, false).unwrap()).unwrap()).unwrap()).unwrap();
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
