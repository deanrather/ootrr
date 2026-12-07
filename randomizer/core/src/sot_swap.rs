use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::start_state::{query_slot, slot};

pub const SETTING: &str = "song_of_time_age_swap";
pub const NUM: u16 = 216;
pub const FLOW: &str = "Dm_SY_Ocarina";
pub const PREFIX: &str = "OOTRRSotSwap";
pub const SWAP: &str = "ReplaceEquipmentForEraChange";
pub const CURRENT: &str = "Sequence_CurrentBanc";
pub const CHILDHOOD: &str = "Sequence_IsChildhood";
pub const TIME: u32 = 4;
/// Set by the swap just before its map change; the banc change sequence then takes Link's
/// live position as the arrival spot and clears it.
pub const HERE: &str = "OOTRR_SotSwapHere";
/// The sequence that runs a reserved map change once the event that reserved it ends
/// (ChangeBancOnMain and ChangeBancOnEvent are other paths; probes showed neither runs here).
pub const SEQ: &str = "Sequence/EventToMain.module.ainb";
pub const RESERVED: &str = "Sequence_ReservedNextPosition";
/// The reserved arrival facing. The Retry sequence fills it from SeqCalcSavePlayerForward
/// of PlayerStatus.SavePosRadY, Link's yaw in radians, which follows him live (seen in
/// memory as he turned). Copying PlayerStatus.CurrentDir there left him facing ahead.
pub const RESERVED_ROT: &str = "Sequence_ReservedNextCancelSleepRot";
pub const FACING: &str = "PlayerStatus.SavePosRadY";
const SELECTOR: u16 = 7;
/// The sequence query for Link's live position. PlayerStatus.CurrentPos is not it: it read
/// (0, 0, 0) in memory while Link stood in a map.
pub const LIVE: &str = "SeqGetPlayerPos";
pub const NOTE: &str = "Song of Time Age Swap: once the Door of Time is open, playing the Song of Time away from a Song of Time block swaps Link's age where he stands: the swap sets OOTRR_SotSwapHere and changes map with no start position, and the sequence that runs a reserved map change as an event ends (Sequence/EventToMain) copies Link's position (SeqGetPlayerPos) into Sequence_ReservedNextPosition and his facing (SeqCalcSavePlayerForward of PlayerStatus.SavePosRadY, as the Retry sequence does) into Sequence_ReservedNextCancelSleepRot while that flag is set, then clears the flag. The two maps differ in places, so Link can land in a wall or in the air. The door is checked as the song starts, so the song that opens the door at the altar never swaps. Gerudo's Fortress, the Haunted Wasteland and boss and miniboss rooms do nothing, nor does a running minigame timer or anywhere a warp song is refused. Adult Link has no Master Sword until the pedestal gives it. The logic does not use it. Played in game.";

const RECOMMENDED: &str = "EventQueryIsRecommendedMelody";
const MELODY: &str = "EventQueryMelodyTypeForNormal";
const WAIT: &str = "EventWaitFrameOrSkip";
const CLOSE: &str = "EventCloseMessageDialog";
const FADE: &str = "EventTriggerShortFadeOcarinaMelodyHandle";
const NOT_RECOMMENDED: u32 = 1;
const TRUE: u32 = 0;
const FALSE: u32 = 1;

/// A map pair. Kakariko and Zora's Domain have an adult alternative picked by a flag.
pub struct Area {
    pub child: &'static str,
    pub adult: &'static str,
    /// The game data flag that picks the adult alternative map, and that map.
    pub alt: Option<(&'static str, &'static str)>,
}

const fn field(child: &'static str, adult: &'static str) -> Area {
    Area { child, adult, alt: None }
}

const fn dungeon(map: &'static str) -> Area {
    Area { child: map, adult: map, alt: None }
}

pub const AREAS: [Area; 28] = [
    field("HyruleField_Child", "HyruleField_Adult"),
    field("KokiriForest_Child", "KokiriForest_Adult"),
    field("LostWood_Child", "LostWood_Adult"),
    field("SacredForestMeadow_Child", "SacredForestMeadow_Adult"),
    field("Market_Child", "Market_Adult"),
    Area { child: "KakarikoVillage_Child", adult: "KakarikoVillage_Adult", alt: Some(("Sequence_IsAlternative_KakarikoAdult", "KakarikoVillage_Adult_Alternative")) },
    field("Graveyard_Child", "Graveyard_Adult"),
    field("DeathMountainTrail_Child", "DeathMountainTrail_Adult"),
    field("GoronCity_Child", "GoronCity_Adult"),
    field("DeathMountainCrater_Child", "DeathMountainCrater_Adult"),
    field("ZoraRiver_Child", "ZoraRiver_Adult"),
    Area { child: "ZoraDomain_Child", adult: "ZoraDomain_Adult", alt: Some(("Sequence_IsAlternative_ZoraDomainAdult", "ZoraDomain_Adult_Alternative")) },
    field("ZoraFountain_Child", "ZoraFountain_Adult"),
    field("GerudoValley_Child", "GerudoValley_Adult"),
    field("DesertColossus_Child", "DesertColossus_Adult"),
    field("HyruleCastle", "GanonCastle"),
    dungeon("InsideTheDekuTree"),
    dungeon("DodongoCavern"),
    dungeon("InsideJabuJabuBelly"),
    dungeon("ForestTemple"),
    dungeon("FireTemple"),
    dungeon("WaterTemple"),
    dungeon("ShadowTemple"),
    dungeon("SpiritTemple"),
    dungeon("BottomOfTheWell"),
    dungeon("IceCavern"),
    dungeon("GerudoTrainingGround"),
    dungeon("InsideGanonCastle"),
];

/// One game data check: a plain flag, or a flag expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    pub exp: bool,
    pub name: &'static str,
}

/// When child Link may swap: any one group whose checks all hold. No groups means always.
pub fn gate(d: &crate::door_gate::Opts) -> Vec<Vec<Check>> {
    if d.open {
        return Vec::new();
    }
    let flag = |name: &'static str| Check { exp: false, name };
    let exp = |name: &'static str| Check { exp: true, name };
    let mut v: Vec<Vec<Check>> = vec![vec![flag(crate::door_gate::OPENED)]];
    if !d.song {
        v.push(match d.need {
            crate::door_gate::Need::Vanilla => vec![exp(crate::door_gate::FIRE_EXP), exp(crate::door_gate::WATER_EXP)],
            crate::door_gate::Need::Stones => vec![exp(crate::door_gate::REQ_EXP)],
        });
    }
    v
}

struct Slots {
    timer: (u16, u16),
    able: (u16, u16),
    exp: (u16, u16),
    child: (u16, u16),
    flag: (u16, u16),
    map: (u16, u16),
    set: (u16, u16),
    leave: (u16, u16),
    warp: (u16, u16),
}

fn idx(n: usize) -> Res<u16> {
    u16::try_from(n).ok().filter(|v| *v != NONE).ok_or(Error::Format("sot swap: the flow has too many events"))
}

fn push(f: &mut Flow, kind: Kind) -> Res<u16> {
    let i: u16 = idx(f.events.len())?;
    f.events.push(Event { name: format!("{PREFIX}{i}"), kind });
    Ok(i)
}

fn cont(items: Vec<(&str, Val)>) -> Cont {
    Cont { items: items.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
}

fn two(yes: u16, no: u16) -> Vec<Case> {
    vec![Case { val: TRUE, ev: yes }, Case { val: FALSE, ev: no }]
}

fn named(f: &Flow, actor: u16, member: u16, query: bool) -> &str {
    f.actors.get(usize::from(actor)).and_then(|a| if query { a.queries.get(usize::from(member)) } else { a.actions.get(usize::from(member)) }).map(String::as_str).unwrap_or("")
}

fn target(cases: &[Case], val: u32) -> Option<u16> {
    cases.iter().find(|c| c.val == val).map(|c| c.ev)
}

fn action_next(f: &Flow, i: u16, want: &str) -> Option<u16> {
    match &f.events.get(usize::from(i))?.kind {
        Kind::Action { next, actor, act, .. } if named(f, *actor, *act, false) == want => Some(*next),
        _ => None,
    }
}

/// The Song of Time's ending when no block or altar answered it: the melody switch, then a
/// wait, the dialog close and the melody fade, which goes on to the song's cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub melody: u16,
    pub wait: u16,
    pub close: u16,
    pub fade: u16,
}

pub fn hook(f: &Flow) -> Res<Spot> {
    let mut found: Vec<Spot> = Vec::new();
    for e in &f.events {
        let Kind::Switch { actor, query, cases, .. } = &e.kind else { continue };
        if named(f, *actor, *query, true) != RECOMMENDED {
            continue;
        }
        let Some(melody) = target(cases, NOT_RECOMMENDED) else { continue };
        let Some(Kind::Switch { actor: ma, query: mq, cases: mc, .. }) = f.events.get(usize::from(melody)).map(|e| &e.kind) else { continue };
        if named(f, *ma, *mq, true) != MELODY {
            continue;
        }
        let Some(wait) = target(mc, TIME) else { continue };
        let Some(close) = action_next(f, wait, WAIT) else { continue };
        let Some(fade) = action_next(f, close, CLOSE) else { continue };
        let s: Spot = Spot { melody, wait, close, fade };
        if action_next(f, fade, FADE).is_some() && !found.contains(&s) {
            found.push(s);
        }
    }
    match found.as_slice() {
        [s] => Ok(*s),
        _ => Err(Error::Msg(format!("sot swap: expected one Song of Time end with no recommended melody, found {}", found.len()))),
    }
}

fn bool_data(name: &str) -> Cont {
    cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(name.to_string()))])
}

/// A map change with no start position, which arrives at `NextPosition`; the patched
/// sequence swaps that for Link's live position while `HERE` is set.
fn warp(banc: &str) -> Cont {
    cont(vec![
        ("IsWaitEnd", Val::Bool(1)),
        ("IsStartOnEvent", Val::Bool(0)),
        ("NextBanc", Val::Str(banc.to_string())),
        ("NextStartPos", Val::Str(String::new())),
        ("FadePattern", Val::Int(2)),
        ("BootEventName", Val::Str(String::new())),
        ("EventStarterName", Val::Str(String::new())),
        ("IsItemWarp", Val::Bool(0)),
        ("NextPosition", Val::Floats(vec![0.0, 0.0, 0.0])),
        ("NextStartRot", Val::Floats(vec![0.0, 0.0, 0.0])),
    ])
}

fn set_bool(name: &str, v: bool) -> Cont {
    cont(vec![("Index", Val::Int(-1)), ("Value", Val::Bool(u32::from(v))), ("GameDataName", Val::Str(name.to_string()))])
}

/// Gear swap, age flag, the keep-my-spot flag, leaving the safety section (as Return with
/// Navi does before its map change), the map change, then on to `then`.
fn swap(f: &mut Flow, s: &Slots, banc: &str, child: bool, then: u16) -> Res<u16> {
    let go: u16 = push(f, Kind::Action { next: then, actor: s.warp.0, act: s.warp.1, params: Some(warp(banc)) })?;
    let leave: u16 = push(f, Kind::Action { next: go, actor: s.leave.0, act: s.leave.1, params: None })?;
    let here: u16 = push(f, Kind::Action { next: leave, actor: s.set.0, act: s.set.1, params: Some(set_bool(HERE, true)) })?;
    let set: u16 = push(f, Kind::Action { next: here, actor: s.set.0, act: s.set.1, params: Some(set_bool(CHILDHOOD, child)) })?;
    push(f, Kind::Sub { next: set, params: None, flow: SWAP.to_string(), entry: SWAP.to_string() })
}

fn is_map(f: &mut Flow, s: &Slots, map: &str, yes: u16, no: u16) -> Res<u16> {
    let c: Cont = cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(CURRENT.to_string())), ("Value", Val::Str(map.to_string()))]);
    push(f, Kind::Switch { actor: s.map.0, query: s.map.1, cases: two(yes, no), params: Some(c) })
}

fn check(f: &mut Flow, s: &Slots, c: Check, yes: u16, no: u16) -> Res<u16> {
    let (actor, query): (u16, u16) = if c.exp { s.exp } else { s.flag };
    let params: Cont = if c.exp { cont(vec![("GameDataName", Val::Str(c.name.to_string()))]) } else { bool_data(c.name) };
    push(f, Kind::Switch { actor, query, cases: two(yes, no), params: Some(params) })
}

fn gated(f: &mut Flow, s: &Slots, groups: &[Vec<Check>], yes: u16, no: u16) -> Res<u16> {
    if groups.is_empty() {
        return Ok(yes);
    }
    let mut other: u16 = no;
    for g in groups.iter().rev() {
        let mut at: u16 = yes;
        for c in g.iter().rev() {
            at = check(f, s, *c, at, other)?;
        }
        other = at;
    }
    Ok(other)
}

/// Every entry that now reaches one of the added sub calls lists it, as the game resolves a
/// sub call only through its entry's list.
fn declare_subs(f: &mut Flow) {
    for n in 0..f.entries.len() {
        let calls: Vec<u16> = crate::boss_souls::ganon_door::reach(f, f.entries[n].main)
            .into_iter()
            .filter(|&i| matches!(f.events[usize::from(i)].kind, Kind::Sub { .. }) && f.events[usize::from(i)].name.starts_with(PREFIX))
            .collect();
        let e = &mut f.entries[n];
        for c in calls {
            if !e.subs.contains(&c) {
                e.subs.push(c);
            }
        }
    }
}

/// A copy of the wait, dialog close and fade that skips the swap: taken when the song started
/// with the door still shut, so the song that opens it at the altar cannot swap.
fn plain_end(f: &mut Flow, at: Spot, stay: u16) -> Res<u16> {
    let copy = |f: &Flow, i: u16| -> Res<Kind> { f.events.get(usize::from(i)).map(|e| e.kind.clone()).ok_or(Error::Format("sot swap: the hook event is gone")) };
    let mut fade: Kind = copy(f, at.fade)?;
    let mut close: Kind = copy(f, at.close)?;
    let mut wait: Kind = copy(f, at.wait)?;
    if let Kind::Action { next, .. } = &mut fade {
        *next = stay;
    }
    let fade: u16 = push(f, fade)?;
    if let Kind::Action { next, .. } = &mut close {
        *next = fade;
    }
    let close: u16 = push(f, close)?;
    if let Kind::Action { next, .. } = &mut wait {
        *next = close;
    }
    push(f, wait)
}

pub fn patch_flow(b: &mut Bf, groups: &[Vec<Check>]) -> Res<usize> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FLOW).ok_or(Error::Format("sot swap: Dm_SY_Ocarina has no flow"))?;
    if f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Err(Error::Format("sot swap: the ocarina flow already carries the age swap"));
    }
    let at: Spot = hook(f)?;
    let Kind::Action { next: stay, .. } = f.events[usize::from(at.fade)].kind else {
        return Err(Error::Format("sot swap: the hook point is not an action"));
    };
    let before: usize = f.events.len();
    let s: Slots = Slots {
        timer: query_slot(f, "ChallengeSystemActor", "EventQueryMiniGameTimerIsCounting")?,
        able: query_slot(f, "Player_Event", "EventQueryPlayerIsAbleWarp")?,
        exp: query_slot(f, "GameDataActor", "EventQueryIsGameDataBoolExp")?,
        child: query_slot(f, "Player_Event", "EventQueryPlayerIsChild")?,
        flag: query_slot(f, "GameDataActor", "EventQueryIsGameDataBool")?,
        map: query_slot(f, "GameDataActor", "EventQueryIsGameDataString64")?,
        set: slot(f, "GameDataActor", "EventTriggerSetGameDataBool")?,
        leave: slot(f, "GameSystemActor", "EventTriggerLeaveGameSafetySection")?,
        warp: slot(f, "GameSystemActor", "EventReserveBancChange")?,
    };
    let mut kid: u16 = stay;
    let mut grown: u16 = stay;
    for a in AREAS.iter().rev() {
        let to_adult: u16 = swap(f, &s, a.adult, false, stay)?;
        let up: u16 = match a.alt {
            Some((flag, other)) => {
                let to_other: u16 = swap(f, &s, other, false, stay)?;
                push(f, Kind::Switch { actor: s.flag.0, query: s.flag.1, cases: two(to_other, to_adult), params: Some(bool_data(flag)) })?
            }
            None => to_adult,
        };
        kid = is_map(f, &s, a.child, up, kid)?;
        let to_child: u16 = swap(f, &s, a.child, true, stay)?;
        grown = is_map(f, &s, a.adult, to_child, grown)?;
        if let Some((_, other)) = a.alt {
            grown = is_map(f, &s, other, to_child, grown)?;
        }
    }
    let age: u16 = push(f, Kind::Switch { actor: s.child.0, query: s.child.1, cases: two(kid, grown), params: None })?;
    let able: u16 = push(f, Kind::Switch { actor: s.able.0, query: s.able.1, cases: two(age, stay), params: None })?;
    let head: u16 = push(f, Kind::Switch { actor: s.timer.0, query: s.timer.1, cases: two(stay, able), params: None })?;
    if let Kind::Action { next, .. } = &mut f.events[usize::from(at.fade)].kind {
        *next = head;
    }
    if !groups.is_empty() {
        let plain: u16 = plain_end(f, at, stay)?;
        let door: u16 = gated(f, &s, groups, at.wait, plain)?;
        let start: u16 = push(f, Kind::Switch { actor: s.child.0, query: s.child.1, cases: two(door, at.wait), params: None })?;
        if let Kind::Switch { cases, .. } = &mut f.events[usize::from(at.melody)].kind {
            for c in cases.iter_mut().filter(|c| c.val == TIME) {
                c.ev = start;
            }
        }
    }
    declare_subs(f);
    Ok(f.events.len() - before)
}

const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;
const VEC3: usize = 4;
const SEED: &str = "ootrr-sotswap";
const CALL: &str = "ChangeBanc.module";

fn s32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn b(v: bool) -> Vec<u8> {
    u32::from(v).to_le_bytes().to_vec()
}

/// The sequence that runs an event's reserved map change as the event ends. Its ChangeBanc
/// call always lands on `Sequence_ReservedNextPosition` when no start name is reserved; this
/// puts a check in front of it that, while `HERE` is set, copies Link's live position there
/// and clears `HERE`. With `HERE` unset every other map change runs as before.
pub fn patch_to_main(raw: &[u8]) -> Res<Vec<u8>> {
    use crate::ainb::build::Spec;
    use crate::ainb::graft::SIMULTANEOUS;
    use crate::ainb::{audit, Ainb, Plug};
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.pool.find(HERE).is_some() {
        return Err(Error::Format("sot swap: the map change sequence already carries the swap"));
    }
    let calls: Vec<usize> = a.find_els(CALL);
    let [cb] = calls.as_slice() else {
        return Err(Error::Msg(format!("sot swap: expected one {CALL} call in the map change sequence, found {}", calls.len())));
    };
    let cb: usize = *cb;
    if a.pool.find(RESERVED).is_none() {
        return Err(Error::Format("sot swap: the map change sequence does not read the reserved position"));
    }
    let (parent, at): (usize, usize) = a.parent_of(cb)?;
    let seed = |n: &str| format!("{SEED}#{n}");
    let (s1, s2, s3, s4, s5, s6, s7) = (seed("flag"), seed("live"), seed("copy"), seed("clear"), seed("both"), seed("end"), seed("select"));
    let here: Vec<u8> = a.pool.add(HERE).to_le_bytes().to_vec();
    let reserved: Vec<u8> = a.pool.add(RESERVED).to_le_bytes().to_vec();
    let flag: usize = a.add_node(
        &Spec::query("SeqQueryGetNonStructGameDataBool", &s1)
            .idle(S32, "GameDataIndex", s32(-1))
            .idle(BOOL, "IsDirect", b(false))
            .constant(STR, "GameDataFullName", here.clone())
            .out(BOOL, "Value"),
    )?;
    let pos: usize = a.add_node(&Spec::query(LIVE, &s2).out(VEC3, "Pos"))?;
    let copy: usize = a.add_node(
        &Spec::node("SeqOneShotSetNonStructGameDataVector3", &s3)
            .prop(BOOL, "ExecuteEveryFrame", b(false))
            .constant(S32, "GameDataIndex", s32(-1))
            .constant(STR, "GameDataFullName", reserved)
            .linked(VEC3, "Value", pos, 0),
    )?;
    source_side(&mut a, pos, copy, "Pos")?;
    let facing: Vec<u8> = a.pool.add(FACING).to_le_bytes().to_vec();
    let reserved_rot: Vec<u8> = a.pool.add(RESERVED_ROT).to_le_bytes().to_vec();
    let (s8, s9) = (seed("facing"), seed("turn"));
    let yaw: usize = a.add_node(
        &Spec::query("SeqQueryGetNonStructGameDataFloat", &s8)
            .constant(S32, "GameDataIndex", s32(-1))
            .idle(BOOL, "IsDirect", b(false))
            .constant(STR, "GameDataFullName", facing)
            .out(F32, "Value"),
    )?;
    let s10: String = seed("forward");
    let dir: usize = a.add_node(&Spec::query("SeqCalcSavePlayerForward", &s10).linked(F32, "rad", yaw, 0).out(VEC3, "forwad"))?;
    let turn: usize = a.add_node(
        &Spec::node("SeqOneShotSetNonStructGameDataVector3", &s9)
            .prop(BOOL, "ExecuteEveryFrame", b(false))
            .constant(S32, "GameDataIndex", s32(-1))
            .constant(STR, "GameDataFullName", reserved_rot)
            .linked(VEC3, "Value", dir, 0),
    )?;
    source_side(&mut a, dir, turn, "forwad")?;
    let clear: usize = a.add_node(
        &Spec::node("SeqOneShotSetNonStructGameDataBool", &s4)
            .prop(BOOL, "ExecuteEveryFrame", b(false))
            .idle(S32, "GameDataIndex", s32(-1))
            .constant(BOOL, "Value", b(false))
            .constant(STR, "GameDataFullName", here),
    )?;
    let both: usize = a.add_node(&Spec::composite(SIMULTANEOUS, &s5).prop(S32, "EndPolicy", s32(0)).prop(S32, "ResultPolicy", s32(0)).kid(copy, "").kid(turn, "").kid(clear, ""))?;
    let end: usize = a.add_node(&Spec::node("SeqOneShotEnd", &s6).prop(BOOL, "ExecuteEveryFrame", b(false)))?;
    let mut sel: Spec = Spec::composite(SELECTOR, &s7)
        .prop(S32, "CalculateTiming", s32(0))
        .prop(BOOL, "ChildFrameSync", b(false))
        .prop(BOOL, "InputValue", b(false))
        .prop(BOOL, "IsNoSelectWhenChildBusy", b(false))
        .linked(BOOL, "Input", flag, 0)
        .kid(both, "True")
        .kid(end, "False");
    sel.link_extra = 8;
    let sel: usize = a.add_node(&sel)?;
    let nothing: u32 = a.pool.add("");
    let rel: usize = at - a.params[parent].pl[2][1] as usize;
    a.params[parent].add_plug(2, rel, Plug { a: sel as u32, b: nothing, extra: Vec::new() })?;
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    let bad: Vec<String> = audit(&back);
    let kids: Vec<usize> = back.params[parent].group(2).iter().map(|p| p.a as usize).collect();
    let placed: bool = kids.windows(2).any(|w| w == [sel, cb]);
    if back.write()? != out || !bad.is_empty() || !placed {
        return Err(Error::Msg(format!("sot swap: the patched map change sequence does not read back: {}", bad.join(", "))));
    }
    Ok(out)
}

/// Moves the link of reader `r` from query `q` to the query's side, named after its output,
/// as the game stores a Vector3 link (SeqGetPlayerPos into SeqExecuteDeleteActorByResetGimmick).
fn source_side(a: &mut crate::ainb::Ainb, q: usize, r: usize, out: &str) -> Res<()> {
    let i: usize = a.params[r].group(0).iter().position(|p| p.a as usize == q).ok_or(Error::Format("sot swap: a copy does not link its query"))?;
    a.params[r].remove_plug(0, i)?;
    let n: usize = a.params[q].group(0).len();
    let pn: u32 = a.pool.add(out);
    a.params[q].add_plug(0, n, crate::ainb::Plug { a: r as u32, b: pn, extra: Vec::new() })
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path, door: &crate::door_gate::Opts) -> Res<()> {
    let groups: Vec<Vec<Check>> = gate(door);
    crate::story_skip::stage_late(rf, late, work, FLOW, |b| patch_flow(b, &groups).map(|_| ()))?;
    crate::story_skip::stage_late_file(rf, late, work, crate::chest_slot::LIST, |raw: &[u8]| {
        let mut y: crate::byml::Byml = crate::byml::Byml::parse(raw)?;
        crate::ap::saved::add_bools(&mut y, &[HERE.to_string()])?;
        y.write()
    })?;
    crate::staging::edit_staged(rf, late, work, SEQ, false, patch_to_main)
}
