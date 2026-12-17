//! A boss behind another dungeon's door fights in its own room on flags of its own.
//!
//! Each boss room reads and writes its home dungeon's quest: the room logic modules, the boss's
//! appear and defeat events and (Jabu-Jabu) the map presences ask the quest's steps around the
//! fight, and the fight moves the quest to them. With boss shuffle that moved the home dungeon
//! along wherever the boss was met: Barinade behind the Deku Tree's door wrote Get_StoneOfWater
//! Step13_01 and Step14, so Ruto, who leaves Jabu-Jabu once the quest is past Step11, was gone
//! before the player ever entered Jabu-Jabu, and the Zora world moved on with it.
//!
//! The dungeon whose door leads to a boss is the one that boss clears (user rule, 2026-12-09): the
//! blue warp writes that dungeon's ending (crate::entr::blue_warp). So the room of a boss behind
//! another door no longer touches its home quest. Four flags of its own stand in for the quest
//! around the fight, in the order of [`Arena::steps`]: [`STATES`] Entered (the step before the
//! fight), Met (the fight), Dead (the kill) and Done (its blue warp ran). Every room read of the
//! home quest becomes an expression over them ([`read`]), every room write sets one of them.
//! Steps before the fight read as passed, since the room was only ever reached past them.
//!
//! Only rooms of a boss that moved change. Readers outside the room (the Kokiri, the Zoras, Ruto)
//! keep the home quest, which now moves only through its own dungeon and its own door.

use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::Ainb;
use crate::bfevfl::{Bf, Case, Cont, Flow, Kind, Val};
use crate::bool_exp::{tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::gerudo_card::{give_queries, qpos, queries, rewire, BOOL};
use crate::romfs::Romfs;

pub const PREFIX: &str = "OOTRRArena";
pub const STATES: [&str; 4] = ["Entered", "Met", "Dead", "Done"];
pub const CHALLENGES: &str = "RSDB/Challenge.Product.111.rstbl.byml.zs";
pub const STEP_CHECK: &str = "HoldChallengeCurrentStepCheckOrder";
pub const SET_STEP: &str = "TriggerChallengeSetStep";
pub const READ_EXP: &str = "HoldGameDataGetBoolExpSimple";
pub const EXP_IN: &str = "GameDataNameBoolExp";
pub const SET_BOOL: &str = "TriggerGameDataSetBoolTrue";
const COMPLETE: &str = "Complete";
const INT: usize = 0;
const STR: usize = 3;
const DATA: &str = "GameDataActor";
const SET_FLAG: &str = "EventTriggerSetGameDataBool";
const STEPS: &str = "ChallengeSystemActor";
const PROGRESS: &str = "EventExecuteProgressChallengeStep";
const ROLLBACK: &str = "EventExecuteRollbackChallengeStep";
const TRUE: u32 = 0x8000_0001;
const SCENE: &str = "EventSystemActor";
const TRANSITION: &str = "EventTransition";
const FLAG_IN: &str = "GameDataNameBool";
const DEAD: usize = 2;

pub struct Arena {
    pub tag: &'static str,
    pub quest: &'static str,
    /// The step before the fight, the fight's own step and the step the kill moves to.
    pub steps: [&'static str; 3],
    pub flow: &'static str,
    /// The flow entries that play the boss's appearance and defeat.
    pub entries: &'static [&'static str],
    /// The room's logic modules.
    pub modules: &'static [&'static str],
    /// Maps whose presences read the room's steps.
    pub maps: &'static [&'static str],
    /// The flags the boss's appearance (and Twinrova's change of form) sets that keep the fight
    /// from starting again on a later visit ([`undo_fight`]).
    pub fight: &'static [&'static str],
}

/// In the order of super::BOSSES.
pub const ARENAS: [Arena; 8] = [
    Arena {
        tag: "Gohma",
        quest: "Get_StoneOfForest",
        steps: ["GoToBossRoom", "DefeatBoss", "GoToWarpPoint"],
        flow: "Get_StoneOfForest",
        entries: &["Boss_Appear", "Boss_Win"],
        modules: &["Logic/InsideTheDekuTree_Level_Room_L_Common_865f.logic.module.ainb"],
        maps: &[],
        fight: &["Gohma_IsLightingForBattle", "InsideTheDekuTree_BossArea_ChangeENVForBoss"],
    },
    Arena {
        tag: "Dodongo",
        quest: "Get_StoneOfFire",
        steps: ["DungeonStart", "BossBattle", "EscapeDungeon"],
        flow: "Get_StoneOfFire",
        entries: &["Get_StoneOfFire_AppearBoss", "Get_StoneOfFire_DefeatBoss"],
        modules: &[
            "Logic/DodongoCavern_Level_Room_22_Prefab_22c0.logic.module.ainb",
            "Logic/Gimmick_DodongoCavern_CrackFloor_64ab.logic.module.ainb",
            "Logic/Gimmick_DodongoCavern_BossBattle_75a7.logic.module.ainb",
        ],
        maps: &[],
        fight: &["Enemy_DungeonBoss_Dodongo_BossAppear"],
    },
    Arena {
        tag: "Barinade",
        quest: "Get_StoneOfWater",
        steps: ["Step13", "Step13_01", "Step14"],
        flow: "Get_StoneOfWater",
        entries: &["StoneOfWater_BossAppear", "StoneOfWater_DestroyBoss"],
        modules: &["Logic/InsideJabuJabuBelly_Level_Room_15_Prefab_39e3.logic.module.ainb"],
        maps: &["Banc/InsideJabuJabuBelly/InsideJabuJabuBelly_Static.bcett.byml.zs", "Banc/InsideJabuJabuBelly/InsideJabuJabuBelly_Dynamic.bcett.byml.zs"],
        fight: &["Barrinade_ChageEnvPallet", "Barrinade_doorFlag"],
    },
    Arena {
        tag: "PhantomGanon",
        quest: "SageOfForest",
        steps: ["Step07", "Step08", "Step09"],
        flow: "SageOfForest",
        entries: &["ForestTemple_SageOfForest_PhantomGanonAppearance", "ForestTemple_SageOfForest_PhantomGanonDefeat"],
        modules: &[
            "Logic/ForestTemple_Level_Room_22_Prefab_4d67.logic.module.ainb",
            "Logic/ForestTemple_Level_Room_22_Prefab_be60.logic.module.ainb",
            "Logic/ForestTemple_Level_Room_22_Prefab_c724.logic.module.ainb",
        ],
        maps: &[],
        fight: &["ForestTemple_SageOfForest_BossAppearance"],
    },
    Arena {
        tag: "Volvagia",
        quest: "SageOfFire",
        steps: ["MeetBoss", "DefeatBoss", "GoToWarpPoint"],
        flow: "SageOfFire",
        entries: &["SageOfFire_MeetBoss", "SageOfFire_DefeatBoss"],
        modules: &["Logic/FireTemple_Level_Room_26_Prefab_80f5.logic.module.ainb"],
        maps: &[],
        fight: &["Enemy_DungeonBoss_Volvagia_BossAppear", "FireTemple_BossGroundChange"],
    },
    Arena {
        tag: "Morpha",
        quest: "SageOfWater",
        steps: ["Step07_1_Safety", "Step07_2", "Step08"],
        flow: "SageOfWater",
        entries: &["SageOfWater_BossAppears", "SageOfWater_BossDefeat"],
        modules: &["Logic/WaterTemple_Level_Room_23_Prefab_eb85.logic.module.ainb", "Logic/WaterTemple_Map_Room_23_Prefab_5d42.logic.module.ainb"],
        maps: &[],
        fight: &[],
    },
    Arena {
        tag: "BongoBongo",
        quest: "SageOfShadow",
        steps: ["BeforeBossRoom", "DefeatBoss", "GoToWarpPoint"],
        flow: "SageOfShadow",
        entries: &["Boss_Appear", "Boss_Win"],
        modules: &["Logic/ShadowTemple_Level_Room_B3FB4F_P_Prefab_8f09.logic.module.ainb", "Logic/ShadowTemple_Level_Room_B3FB4F_Q_Prefab_f38f.logic.module.ainb"],
        maps: &[],
        fight: &["ShadowTemple_Level_StartBossBattle"],
    },
    Arena {
        tag: "Twinrova",
        quest: "SageOfSpirit",
        steps: ["Step09", "Step09_01", "Step10"],
        flow: "SageOfSpirit",
        entries: &["SageOfSpirit_BossStart", "SageOfSpirit_BossEnd"],
        modules: &[
            "Logic/SpiritTemple_Level_Room_34_Prefab_10d5.logic.module.ainb",
            "Logic/SpiritTemple_Level_Room_34_Prefab_89b5.logic.module.ainb",
            "Logic/SpiritTemple_Level_Room_34_Prefab_90de.logic.module.ainb",
            "Logic/SpiritTemple_Map_Room_34_Prefab_ac5c.logic.module.ainb",
        ],
        maps: &[],
        fight: &["SageOfSpirit_BossIn", "SageOfSpirit_DungeonBoss_KotakeKoume_Off"],
    },
];

pub const HOME: [(usize, &str, bool); 4] = [
    (0, "Gohma_DefeatBoss", true),
    (1, "HavePlayedEvent.Dm_DodongoCave_BossOut", true),
    (3, "SageOfForest_IsBefore_Step08", false),
    (5, "WaterTemple_Room23_Cleared", true),
];

fn home(a: &Arena) -> Vec<&'static str> {
    HOME.iter().filter(|h| ARENAS[h.0].tag == a.tag).map(|h| h.1).collect()
}

/// What a quest step check asks, in the order of the step check's outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    After,
    Before,
    Equal,
}

const ASKS: [Ask; 3] = [Ask::After, Ask::Before, Ask::Equal];

impl Ask {
    fn word(self) -> &'static str {
        match self {
            Ask::After => "After",
            Ask::Before => "Before",
            Ask::Equal => "Equal",
        }
    }
}

pub fn flag(tag: &str, state: usize) -> String {
    format!("OOTRR_Boss{tag}_{}", STATES[state])
}

pub fn exp(tag: &str, ask: Ask, k: usize) -> String {
    format!("OOTRR_Boss{tag}_{}{k}_Exp", ask.word())
}

pub fn always(tag: &str, v: bool) -> String {
    format!("OOTRR_Boss{tag}_{}_Exp", if v { "True" } else { "False" })
}

/// The flag set when the blue warp of the boss ran.
pub fn done(tag: &str) -> String {
    flag(tag, 3)
}

/// True once the boss's blue warp ran, for the warp's own first visit switch.
pub fn done_exp(tag: &str) -> String {
    exp(tag, Ask::Equal, 3)
}

/// Events that undo boss `b`'s fight when it is underway, then go on to `next`: its quest goes
/// back to the step before the fight (with `moved`, the arena's Met flag is cleared instead) and
/// the fight's flags are cleared, so the room starts it again. A boss fight shuts its room, but
/// Navi's trip leaves the game's safety section, so Link can leave before the kill; the quest
/// then stayed on the fight's step with the appearance's flags set, which keep the boss from
/// showing again (Twinrova). A beaten boss is past the fight's step (or, moved, has its Dead
/// flag) and is left alone. Returns the first event.
pub fn undo_fight(f: &mut Flow, b: usize, moved: bool, next: u16) -> Res<u16> {
    use crate::start_state::{query_slot, slot};
    let a: &Arena = &ARENAS[b];
    let set: (u16, u16) = slot(f, DATA, SET_FLAG)?;
    let clear = |n: &str| Some(cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(n.to_string())), ("Value", Val::Bool(0))]));
    let mut tail: u16 = next;
    for n in a.fight.iter().rev() {
        tail = add(f, Kind::Action { next: tail, actor: set.0, act: set.1, params: clear(n) })?;
    }
    let (ask, params): ((u16, u16), Cont) = if moved {
        tail = add(f, Kind::Action { next: tail, actor: set.0, act: set.1, params: clear(&flag(a.tag, 1)) })?;
        let is: (u16, u16) = query_slot(f, DATA, "EventQueryIsGameDataBool")?;
        let read = |k: usize| cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(flag(a.tag, k)))]);
        tail = add(f, Kind::Switch { actor: is.0, query: is.1, cases: vec![Case { val: 0, ev: next }, Case { val: 1, ev: tail }], params: Some(read(2)) })?;
        (is, read(1))
    } else {
        let back: (u16, u16) = slot(f, STEPS, ROLLBACK)?;
        let p: Cont = cont(vec![
            ("ChallengeName", Val::Str(a.quest.to_string())),
            ("ChallengeStep", Val::Str(a.steps[0].to_string())),
            ("IsIgnoreChallengeProgressUI", Val::Bool(1)),
            ("IsWaitEnd", Val::Bool(1)),
            ("IsIgnoreCompletedChallenge", Val::Bool(0)),
        ]);
        tail = add(f, Kind::Action { next: tail, actor: back.0, act: back.1, params: Some(p) })?;
        let q: Cont = cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(format!("Step_{}", a.quest))), ("Value", Val::Str(a.steps[1].to_string()))]);
        (query_slot(f, DATA, "EventQueryIsGameDataEnum")?, q)
    };
    // A game data query answers 0 for true and 1 for false.
    add(f, Kind::Switch { actor: ask.0, query: ask.1, cases: vec![Case { val: 0, ev: tail }, Case { val: 1, ev: next }], params: Some(params) })
}

fn add(f: &mut Flow, kind: Kind) -> Res<u16> {
    let i: u16 = u16::try_from(f.events.len()).ok().filter(|v| *v != crate::bfevfl::flow::NONE).ok_or(E::Format("boss arena: the flow has too many events"))?;
    f.events.push(crate::bfevfl::Event { name: format!("OOTRRFight{i}"), kind });
    Ok(i)
}

fn cont(items: Vec<(&str, Val)>) -> Cont {
    Cont { items: items.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
}

/// The bosses whose door is another dungeon's.
pub fn moved(p: &super::Pairing) -> Vec<usize> {
    (0..8).filter(|&b| p.from(b) != b).collect()
}

fn term(f: &str) -> Node {
    tok(OP_BOOL, Some(u64::from(hash_name(f))))
}

fn op(o: u64) -> Node {
    tok(o, None)
}

/// The room is at least at state `k`: one of the flags from `k` on is set.
fn level(tag: &str, k: usize) -> Vec<Node> {
    let mut v: Vec<Node> = vec![term(&flag(tag, k))];
    for s in k + 1..STATES.len() {
        v.push(term(&flag(tag, s)));
        v.push(op(OP_OR));
    }
    v
}

/// The flags of a boss.
pub fn flags(tag: &str) -> Vec<String> {
    (0..STATES.len()).map(|k| flag(tag, k)).collect()
}

/// The expressions of a boss: for each of its three steps and Complete, after, before and equal,
/// then always true and always false.
pub fn formulas(tag: &str) -> Vec<(String, Vec<Node>)> {
    let mut out: Vec<(String, Vec<Node>)> = Vec::new();
    let f0: String = flag(tag, 0);
    let yes: Vec<Node> = vec![term(&f0), term(&f0), op(OP_NOT), op(OP_OR)];
    let no: Vec<Node> = vec![term(&f0), term(&f0), op(OP_NOT), op(OP_AND)];
    for k in 0..4 {
        let after: Vec<Node> = if k < 3 { level(tag, k + 1) } else { no.clone() };
        let equal: Vec<Node> = if k < 3 { [level(tag, k), level(tag, k + 1), vec![op(OP_NOT), op(OP_AND)]].concat() } else { level(tag, 3) };
        let before: Vec<Node> = [level(tag, k), vec![op(OP_NOT)]].concat();
        out.push((exp(tag, Ask::After, k), after));
        out.push((exp(tag, Ask::Before, k), before));
        out.push((exp(tag, Ask::Equal, k), equal));
    }
    out.push((always(tag, true), yes));
    out.push((always(tag, false), no));
    out
}

/// The step order of every quest, from the game's challenge table.
pub fn orders(rf: &mut Romfs) -> Res<BM<String, Vec<String>>> {
    let y: Byml = Byml::parse(&rf.read_zs(CHALLENGES)?)?;
    let mut out: BM<String, Vec<String>> = BM::new();
    for row in y.root.as_arr().ok_or(E::Format("boss arena: the challenge table is not a list"))? {
        let Some(id) = row.get("__RowId").and_then(|v| v.as_str()) else { continue };
        let Some(name) = id.strip_prefix("Work/Challenge/").and_then(|s| s.strip_suffix(".game__challenge__Challenge.gyml")) else { continue };
        let steps: Vec<String> = row.get("Steps").and_then(|v| v.as_arr()).unwrap_or(&[]).iter().filter_map(|s| s.get("Name").and_then(|v| v.as_str()).map(str::to_string)).collect();
        out.insert(name.to_string(), steps);
    }
    for a in &ARENAS {
        let o: &Vec<String> = out.get(a.quest).ok_or_else(|| E::Msg(format!("boss arena: the challenge table has no {}", a.quest)))?;
        let at: Vec<Option<usize>> = a.steps.iter().map(|s| o.iter().position(|x| x == s)).collect();
        if at.iter().any(Option::is_none) || at.windows(2).any(|w| w[0].map(|x| x + 1) != w[1]) || at[2].map(|x| x + 1) != Some(o.len()) {
            return Err(E::Msg(format!("boss arena: the {} steps {:?} are not the last three of {}, the game files differ", a.tag, a.steps, a.quest)));
        }
    }
    Ok(out)
}

/// The expression a room read of `step` of the boss quest becomes.
pub fn read(a: &Arena, order: &[String], step: &str, ask: Ask) -> Res<String> {
    let k: Option<usize> = if step == COMPLETE { Some(3) } else { a.steps.iter().position(|s| *s == step) };
    if let Some(k) = k {
        return Ok(exp(a.tag, ask, k));
    }
    let at: usize = order.iter().position(|s| s == step).ok_or_else(|| E::Msg(format!("boss arena: {} has no step {step}", a.quest)))?;
    let p: usize = order.iter().position(|s| s == a.steps[0]).ok_or_else(|| E::Msg(format!("boss arena: {} has no step {}", a.quest, a.steps[0])))?;
    if at >= p {
        return Err(E::Msg(format!("boss arena: {step} of {} is not before the boss steps", a.quest)));
    }
    Ok(always(a.tag, ask == Ask::After))
}

/// The expression a room read of the game expression `name` becomes, or None when `name` is not
/// one of the boss quest's step expressions.
pub fn read_exp(a: &Arena, order: &[String], name: &str) -> Res<Option<String>> {
    let Some(rest) = name.strip_prefix(&format!("{}_Is", a.quest)).and_then(|r| r.strip_suffix("_Exp")) else {
        return Ok(None);
    };
    if rest == "Completed" {
        return read(a, order, COMPLETE, Ask::Equal).map(Some);
    }
    for ask in ASKS {
        if let Some(step) = rest.strip_prefix(&format!("{}_", ask.word())) {
            return read(a, order, step, ask).map(Some);
        }
    }
    Err(E::Msg(format!("boss arena: the room reads {name}, which this edit does not know")))
}

fn state_of(a: &Arena, step: &str) -> Res<usize> {
    a.steps.iter().position(|s| *s == step).ok_or_else(|| E::Msg(format!("boss arena: the {} room moves {} to {step}, which is not one of its steps", a.tag, a.quest)))
}

fn who(f: &Flow, i: usize) -> Option<(&str, &str)> {
    match &f.events.get(i)?.kind {
        Kind::Action { actor, act, .. } => {
            let x = f.actors.get(*actor as usize)?;
            Some((x.name.as_str(), x.actions.get(*act as usize)?.as_str()))
        }
        Kind::Switch { actor, query, .. } => {
            let x = f.actors.get(*actor as usize)?;
            Some((x.name.as_str(), x.queries.get(*query as usize)?.as_str()))
        }
        _ => None,
    }
}

fn reach(f: &Flow, from: u16) -> Vec<usize> {
    f.reach([from]).into_iter().map(usize::from).collect()
}

fn text(f: &Flow, i: usize, k: &str) -> Option<String> {
    match f.events.get(i)?.kind.params()?.get(k)? {
        Val::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// The boss's appearance and defeat events set its own flags instead of moving the quest, and
/// ask its own expressions. Returns how many events changed.
pub fn patch_flow(b: &mut Bf, a: &Arena, order: &[String]) -> Res<usize> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == a.flow).ok_or_else(|| E::Msg(format!("boss arena: {} holds no flow of its name", a.flow)))?;
    if f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Err(E::Msg(format!("boss arena: {} was already edited", a.flow)));
    }
    let mut at: BS<usize> = BS::new();
    for name in a.entries {
        let e = f.entries.iter().find(|e| e.name == *name).ok_or_else(|| E::Msg(format!("boss arena: {} has no entry {name}, the game files differ", a.flow)))?;
        at.extend(reach(f, e.main));
    }
    let set: (u16, u16) = crate::start_state::slot(f, DATA, SET_FLAG)?;
    let mine: Vec<&str> = home(a);
    let (mut writes, mut reads): (usize, usize) = (0, 0);
    let (mut cuts, mut scenes): (Vec<usize>, Vec<(usize, String)>) = (Vec::new(), Vec::new());
    for i in at {
        let named: Option<(String, String)> = who(f, i).map(|(x, y)| (x.to_string(), y.to_string()));
        let Some((actor, act)) = named else { continue };
        if actor == DATA && act == SET_FLAG && text(f, i, "GameDataName").is_some_and(|n| mine.contains(&n.as_str())) {
            cuts.push(i);
            continue;
        }
        if actor == SCENE && act == TRANSITION {
            let played: String = format!("HavePlayedEvent.{}", text(f, i, "EventName").unwrap_or_default());
            if mine.contains(&played.as_str()) {
                scenes.push((i, played));
            }
            continue;
        }
        if actor == STEPS && act == PROGRESS && text(f, i, "ChallengeName").as_deref() == Some(a.quest) {
            let step: String = text(f, i, "StepName").ok_or_else(|| E::Msg(format!("boss arena: a {} step write names no step", a.quest)))?;
            let k: usize = state_of(a, &step)?;
            let Kind::Action { next, .. } = f.events[i].kind else {
                return Err(E::Format("boss arena: a step write is not an action"));
            };
            let items: Vec<(String, Val)> =
                vec![("Index".to_string(), Val::Int(-1)), ("GameDataName".to_string(), Val::Str(flag(a.tag, k))), ("Value".to_string(), Val::Bool(TRUE))];
            f.events[i].kind = Kind::Action { next, actor: set.0, act: set.1, params: Some(Cont { items }) };
            f.events[i].name = format!("{PREFIX}{i}");
            writes += 1;
            continue;
        }
        let Some(name) = text(f, i, "GameDataName") else { continue };
        if let Some(new) = read_exp(a, order, &name)? {
            if actor != DATA || !act.contains("BoolExp") {
                return Err(E::Msg(format!("boss arena: {}.{} asks {name}, which this edit does not know", actor, act)));
            }
            let p: &mut Cont = f.events[i].kind.params_mut().ok_or(E::Format("boss arena: a switch has no parameters"))?;
            for (k, v) in p.items.iter_mut() {
                if k == "GameDataName" {
                    *v = Val::Str(new.clone());
                }
            }
            f.events[i].name = format!("{PREFIX}{i}");
            reads += 1;
        }
    }
    for i in &cuts {
        let Kind::Action { next, .. } = f.events[*i].kind else {
            return Err(E::Format("boss arena: a flag write is not an action"));
        };
        crate::entr::blue_warp::repoint(f, crate::bfevfl::idx(*i)?, next);
    }
    for (i, played) in &scenes {
        keep_played(f, *i, played, set)?;
    }
    if writes == 0 {
        return Err(E::Msg(format!("boss arena: the {} entries write no {} step, the game files differ", a.tag, a.quest)));
    }
    Ok(writes + reads + cuts.len() + scenes.len())
}

fn keep_played(f: &mut Flow, i: usize, played: &str, set: (u16, u16)) -> Res<()> {
    let scene: Kind = f.events[i].kind.clone();
    let Kind::Action { next, .. } = scene else {
        return Err(E::Format("boss arena: a scene is not an action"));
    };
    let name = || ("GameDataName", Val::Str(played.to_string()));
    let clear: u16 = add(f, Kind::Action { next, actor: set.0, act: set.1, params: Some(cont(vec![("Index", Val::Int(-1)), name(), ("Value", Val::Bool(0))])) })?;
    let mut quiet: Kind = scene.clone();
    if let Kind::Action { next, .. } = &mut quiet {
        *next = clear;
    }
    let unset: u16 = add(f, quiet)?;
    let kept: u16 = add(f, scene)?;
    let is: (u16, u16) = crate::start_state::query_slot(f, DATA, "EventQueryIsGameDataBool")?;
    f.events[i].kind = Kind::Switch { actor: is.0, query: is.1, cases: vec![Case { val: 0, ev: kept }, Case { val: 1, ev: unset }], params: Some(cont(vec![("Index", Val::Int(-1)), name()])) };
    f.events[i].name = format!("{PREFIX}{i}");
    Ok(())
}

fn set_str(m: &mut Ainb, i: usize, name: &str, v: &str) -> Res<()> {
    let g: usize = m.find_in(i, STR, name).ok_or_else(|| E::Msg(format!("boss arena: node {i} has no {name} input")))?;
    let o: u32 = m.pool.add(v);
    m.set_in_val(STR, g, &o.to_le_bytes())
}

fn exp_node(m: &mut Ainb, name: &str, seed: &str) -> Res<usize> {
    let v: Vec<u8> = m.pool.add(name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(READ_EXP, seed).constant(STR, EXP_IN, v).out(BOOL, "Bool");
    s.role = QUERY;
    m.add_node(&s)
}

fn set_node(m: &mut Ainb, flag: &str, src: usize, plug: i16, seed: &str) -> Res<usize> {
    let v: Vec<u8> = m.pool.add(flag).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(SET_BOOL, seed).idle(INT, "GameDataArrayIndex", (-1i32).to_le_bytes().to_vec()).linked(BOOL, "IsDrive", src, plug).constant(STR, FLAG_IN, v);
    s.role = QUERY;
    m.add_node(&s)
}

fn set_entry(m: &mut Ainb, j: usize, el: usize, out: u16) -> Res<()> {
    let e: u16 = u16::try_from(el).map_err(|_| E::Format("boss arena: element index out of range"))?;
    if m.multi.len() < 8 * j + 4 {
        return Err(E::Format("boss arena: the multi link table is too short"));
    }
    m.multi[8 * j..8 * j + 2].copy_from_slice(&e.to_le_bytes());
    m.multi[8 * j + 2..8 * j + 4].copy_from_slice(&out.to_le_bytes());
    Ok(())
}

/// Points every reader of the room's quest step checks at the expression its output stands for.
fn relink(m: &mut Ainb, a: &Arena, order: &[String], path: &str, seed: &str) -> Res<usize> {
    let checks: Vec<usize> = m.find_els(STEP_CHECK).into_iter().filter(|&i| m.in_str(i, "ChallengeName") == Some(path)).collect();
    if checks.is_empty() {
        return Ok(0);
    }
    let first_new: usize = m.els.len();
    let mut nodes: BM<String, usize> = BM::new();
    let mut target = |m: &mut Ainb, src: usize, plug: i64| -> Res<usize> {
        let ask: Ask = *ASKS.get(usize::try_from(plug).map_err(|_| E::Format("boss arena: a step check output the game does not have"))?).ok_or(E::Format("boss arena: a step check output the game does not have"))?;
        let step: String = m.in_str(src, "ChallengeStepName").ok_or(E::Format("boss arena: a step check names no step"))?.to_string();
        let name: String = read(a, order, &step, ask)?;
        if let Some(n) = nodes.get(&name) {
            return Ok(*n);
        }
        let n: usize = exp_node(m, &name, &format!("{seed} {name}"))?;
        nodes.insert(name, n);
        Ok(n)
    };
    let mut moved: usize = 0;
    for i in 0..first_new {
        if checks.contains(&i) {
            continue;
        }
        for g in m.input_ids(i, BOOL) {
            let x = m.input(BOOL, g).ok_or(E::Format("boss arena: input out of range"))?;
            if x.src >= 0 {
                if checks.contains(&(x.src as usize)) {
                    let n: usize = target(m, x.src as usize, i64::from(x.plug))?;
                    rewire(m, i, g, x.src, x.name, n, 0)?;
                    moved += 1;
                }
                continue;
            }
            if x.src > -100 || x.plug < 1 {
                continue;
            }
            let start: usize = (-100 - i32::from(x.src)) as usize;
            let n: usize = x.plug as usize;
            let mut hit: Vec<(usize, u16, usize)> = Vec::new();
            for j in start..start + n {
                let (src, out) = crate::door_open::multi_entry(m, j).ok_or(E::Format("boss arena: the multi link table is too short"))?;
                if checks.contains(&usize::from(src)) {
                    let t: usize = target(m, usize::from(src), i64::from(out))?;
                    set_entry(m, j, t, 0)?;
                    hit.push((j, src, t));
                    moved += 1;
                }
            }
            if hit.is_empty() {
                continue;
            }
            let mut done: Vec<usize> = Vec::new();
            let p = &mut m.params[i];
            let (n0, s0): (usize, usize) = (p.pl[0][0] as usize, p.pl[0][1] as usize);
            for (_, src, t) in &hit {
                if let Some(k) = (s0..s0 + n0).find(|k| !done.contains(k) && p.plugs[*k].b == x.name && p.plugs[*k].a == u32::from(*src)) {
                    p.plugs[k].a = *t as u32;
                    done.push(k);
                }
            }
            let mut want: Vec<u16> = queries(m, i);
            if want.len() == n {
                for (j, _, t) in &hit {
                    want[j - start] = qpos(m, *t)?;
                }
            } else {
                let old: Vec<u16> = hit.iter().filter_map(|(_, s, _)| m.query_pos(usize::from(*s)).and_then(|p| u16::try_from(p).ok())).collect();
                want.retain(|w| !old.contains(w));
                for (_, _, t) in &hit {
                    let q: u16 = qpos(m, *t)?;
                    if !want.contains(&q) {
                        want.push(q);
                    }
                }
            }
            give_queries(m, i, &want)?;
        }
    }
    Ok(moved)
}

/// The room module asks the boss's own expressions and sets its own flags. Returns how many reads
/// and writes moved.
pub fn patch_module(m: &mut Ainb, a: &Arena, order: &[String], seed: &str) -> Res<usize> {
    let path: String = crate::open_world::ainb_edit::path(a.quest);
    let mut n: usize = 0;
    let mine: Vec<&str> = home(a);
    for i in 0..m.els.len() {
        if !m.in_str(i, FLAG_IN).is_some_and(|x| mine.contains(&x)) {
            continue;
        }
        let kind: String = m.el_name(i).to_string();
        if kind.starts_with("TriggerGameDataSetBool") {
            if !m.force_bool(i, "IsDrive", false)? {
                return Err(E::Msg(format!("boss arena: the {} room's {kind} write was already cut", a.tag)));
            }
        } else if kind.starts_with("HoldGameDataGetBool") {
            set_str(m, i, FLAG_IN, &flag(a.tag, DEAD))?;
        } else {
            return Err(E::Msg(format!("boss arena: the {} room's {kind} names a home flag, which this edit does not know", a.tag)));
        }
        n += 1;
    }
    for i in m.find_els(READ_EXP) {
        let Some(old) = m.in_str(i, EXP_IN).map(str::to_string) else { continue };
        if let Some(new) = read_exp(a, order, &old)? {
            set_str(m, i, EXP_IN, &new)?;
            n += 1;
        }
    }
    let sets: Vec<usize> = (0..m.els.len()).filter(|&i| m.el_name(i).starts_with(SET_STEP) && m.in_str(i, "ChallengeName") == Some(path.as_str())).collect();
    for i in sets {
        let step: String = m.in_str(i, "StepName").ok_or(E::Format("boss arena: a step write names no step"))?.to_string();
        let k: usize = state_of(a, &step)?;
        let g: usize = m.find_in(i, BOOL, "IsDrive").ok_or(E::Format("boss arena: a step write has no IsDrive"))?;
        let x = m.input(BOOL, g).ok_or(E::Format("boss arena: input out of range"))?;
        if x.src < 0 {
            return Err(E::Msg(format!("boss arena: the {} room's {step} write is not driven by one node, the game files differ", a.tag)));
        }
        set_node(m, &flag(a.tag, k), x.src as usize, x.plug, &format!("{seed} set {step}"))?;
        if !m.force_bool(i, "IsDrive", false)? {
            return Err(E::Msg(format!("boss arena: the {} room's {step} write was already cut", a.tag)));
        }
        n += 1;
    }
    n += relink(m, a, order, &path, seed)?;
    Ok(n)
}

pub fn module_bytes(raw: &[u8], a: &Arena, order: &[String], path: &str) -> Res<Vec<u8>> {
    let mut m: Ainb = Ainb::parse(raw)?;
    if patch_module(&mut m, a, order, &format!("ootrr arena {path}"))? == 0 {
        return Err(E::Msg(format!("boss arena: {path} reads nothing of {}, the game files differ", a.quest)));
    }
    let out: Vec<u8> = m.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || !crate::ainb::audit(&back).is_empty() {
        return Err(E::Msg(format!("boss arena: {path} does not read back")));
    }
    Ok(out)
}

fn swap(n: &mut Node, key: &str, a: &Arena, order: &[String], hit: &mut usize) -> Res<()> {
    match n {
        Node::Map(m) => {
            for (k, v) in m.iter_mut() {
                swap(v, k, a, order, hit)?;
            }
        }
        Node::Arr(v) => {
            for x in v.iter_mut() {
                swap(x, key, a, order, hit)?;
            }
        }
        Node::Str(s) => {
            if let Some(new) = read_exp(a, order, s)? {
                if key != "FlagName" {
                    return Err(E::Msg(format!("boss arena: {key} reads {s}, which this edit does not know")));
                }
                *s = new;
                *hit += 1;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The map's presences that read the boss quest's room steps read the boss's own expressions.
pub fn patch_map(y: &mut Byml, a: &Arena, order: &[String]) -> Res<usize> {
    let mut hit: usize = 0;
    swap(&mut y.root, "", a, order, &mut hit)?;
    Ok(hit)
}

/// Adds the flags and expressions of the moved bosses to the game data list.
pub fn add_rows(y: &mut Byml, moved: &[usize]) -> Res<usize> {
    let names: Vec<String> = moved.iter().flat_map(|b| flags(ARENAS[*b].tag)).collect();
    let mut n: usize = crate::ap::saved::add_bools(y, &names)?;
    let rows: Vec<(String, Vec<Node>)> = moved.iter().flat_map(|b| formulas(ARENAS[*b].tag)).collect();
    n += crate::bool_exp::add(y, &rows, "boss arena")?;
    Ok(n)
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<crate::staging::Out>, work: &std::path::Path, p: &super::Pairing) -> Res<()> {
    let order: BM<String, Vec<String>> = orders(rf)?;
    for b in moved(p) {
        let a: &Arena = &ARENAS[b];
        let o: &[String] = order.get(a.quest).ok_or_else(|| E::Msg(format!("boss arena: no step order for {}", a.quest)))?;
        crate::story_skip::stage_late(rf, late, work, a.flow, |f| patch_flow(f, a, o).map(|_| ()))?;
        for m in a.modules {
            crate::staging::edit_staged(rf, late, work, m, false, |raw| module_bytes(raw, a, o, m))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss_shuffle::{Boss, Pairing};
    use crate::staging::Out;
    use std::path::PathBuf as PB;

    fn real() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(Romfs::open(&p).unwrap())
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn eval(terms: &[Node], set: &BS<u64>) -> bool {
        let mut st: Vec<bool> = Vec::new();
        for t in terms {
            let v: &[Node] = t.as_arr().unwrap();
            let Node::U64(o) = v[0] else { panic!("{t:?}") };
            match o {
                OP_BOOL => {
                    let Node::U64(h) = v[1] else { panic!() };
                    st.push(set.contains(&h));
                }
                OP_NOT => {
                    let x: bool = st.pop().unwrap();
                    st.push(!x);
                }
                OP_AND | OP_OR => {
                    let (y, x): (bool, bool) = (st.pop().unwrap(), st.pop().unwrap());
                    st.push(if o == OP_AND { x && y } else { x || y });
                }
                _ => panic!("{o}"),
            }
        }
        assert_eq!(st.len(), 1);
        st[0]
    }

    /// At each point of the fight (before the room, then each state reached in order, every
    /// earlier flag set as the game would have them), every expression answers as the quest step
    /// check would at the step the vanilla room had reached.
    #[test]
    fn the_expressions_answer_as_the_quest_did_at_every_point_of_the_fight() {
        let tag: &str = "Test";
        let f: BM<String, Vec<Node>> = formulas(tag).into_iter().collect();
        assert_eq!(f.len(), 14);
        // The vanilla step at each point: 0 the step before the room's own steps, 1..=3 the three
        // steps, 4 Complete.
        for at in 0..=4usize {
            for only_last in [false, true] {
                let set: BS<u64> = (0..at).filter(|k| !only_last || *k + 1 == at).map(|k| u64::from(hash_name(&flag(tag, k)))).collect();
                for k in 0..4 {
                    let step: usize = k + 1;
                    let got = |ask: Ask| eval(&f[&exp(tag, ask, k)], &set);
                    assert_eq!(got(Ask::After), at > step, "after {k} at {at}");
                    assert_eq!(got(Ask::Equal), at == step, "equal {k} at {at}");
                    assert_eq!(got(Ask::Before), at < step, "before {k} at {at}");
                }
                assert!(eval(&f[&always(tag, true)], &set));
                assert!(!eval(&f[&always(tag, false)], &set));
            }
        }
    }

    #[test]
    fn every_room_name_fits_the_game_data_list() {
        for a in &ARENAS {
            for n in flags(a.tag).into_iter().chain(formulas(a.tag).into_iter().map(|x| x.0)) {
                assert!(n.len() <= crate::ap::saved::MAX_NAME, "{n}");
            }
        }
    }

    fn live_sets(m: &Ainb, a: &Arena) -> Vec<String> {
        let path: String = crate::open_world::ainb_edit::path(a.quest);
        let mut out: Vec<String> = Vec::new();
        for i in 0..m.els.len() {
            if m.el_name(i).starts_with(SET_STEP) && m.in_str(i, "ChallengeName") == Some(path.as_str()) {
                let g: usize = m.find_in(i, BOOL, "IsDrive").unwrap();
                let x = m.input(BOOL, g).unwrap();
                if x.src >= 0 || x.val[0] != 0 {
                    out.push(format!("{i} still sets {}", m.in_str(i, "StepName").unwrap()));
                }
            }
        }
        out
    }

    fn quest_refs(m: &Ainb, a: &Arena, order: &[String]) -> Vec<String> {
        let path: String = crate::open_world::ainb_edit::path(a.quest);
        let mut out: Vec<String> = Vec::new();
        for i in 0..m.els.len() {
            if let Some(x) = m.in_str(i, EXP_IN) {
                if read_exp(a, order, x).unwrap().is_some() {
                    out.push(format!("{i} reads {x}"));
                }
            }
        }
        out.extend(live_sets(m, a));
        let checks: Vec<usize> = m.find_els(STEP_CHECK).into_iter().filter(|&i| m.in_str(i, "ChallengeName") == Some(path.as_str())).collect();
        for i in 0..m.els.len() {
            for g in m.input_ids(i, BOOL) {
                let x = m.input(BOOL, g).unwrap();
                if x.src >= 0 && checks.contains(&(x.src as usize)) {
                    out.push(format!("{i} links a step check"));
                }
                if x.src <= -100 && x.plug > 0 {
                    let s: usize = (-100 - i32::from(x.src)) as usize;
                    for j in s..s + x.plug as usize {
                        if checks.contains(&usize::from(crate::door_open::multi_entry(m, j).unwrap().0)) {
                            out.push(format!("{i} multi-links a step check"));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_room_module_flow_and_map_lets_go_of_its_home_quest() {
        let Some(mut rf) = real() else {
            return;
        };
        let order: BM<String, Vec<String>> = orders(&mut rf).unwrap();
        let mut moved_links: usize = 0;
        for a in &ARENAS {
            let o: &[String] = &order[a.quest];
            for path in a.modules {
                let raw: Vec<u8> = rf.read(path).unwrap();
                let before: Ainb = Ainb::parse(&raw).unwrap();
                assert!(!quest_refs(&before, a, o).is_empty(), "{path}");
                let out: Vec<u8> = module_bytes(&raw, a, o, path).unwrap();
                let after: Ainb = Ainb::parse(&out).unwrap();
                assert_eq!(quest_refs(&after, a, o), Vec::<String>::new(), "{path}");
                let sets: usize = after.find_els(SET_BOOL).into_iter().filter(|&i| after.in_str(i, "GameDataNameBool").is_some_and(|f| f.starts_with(&format!("OOTRR_Boss{}_", a.tag)))).count();
                let had: usize = (0..before.els.len()).filter(|&i| before.el_name(i).starts_with(SET_STEP) && before.in_str(i, "ChallengeName") == Some(crate::open_world::ainb_edit::path(a.quest).as_str())).count();
                assert_eq!(sets, had, "{path}");
                moved_links += 1;
            }
            let mut b: Bf = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{}.bfevfl.zs", a.flow)).unwrap()).unwrap();
            let n: usize = patch_flow(&mut b, a, o).unwrap();
            assert!(n >= 2, "{} {n}", a.tag);
            assert!(patch_flow(&mut b.clone(), a, o).is_err(), "a second edit is refused");
            let f: &Flow = b.flows.iter().find(|f| f.name == a.flow).unwrap();
            for name in a.entries {
                let e = f.entries.iter().find(|e| e.name == *name).unwrap();
                for i in reach(f, e.main) {
                    assert!(!(text(f, i, "ChallengeName").as_deref() == Some(a.quest) && text(f, i, "StepName").is_some()), "{} {name} event {i} still moves the quest", a.tag);
                    if let Some(g) = text(f, i, "GameDataName") {
                        assert!(read_exp(a, o, &g).unwrap().is_none(), "{} {name} event {i} still asks {g}", a.tag);
                    }
                }
            }
            assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
            for m in a.maps {
                let mut y: Byml = Byml::parse(&rf.read_zs(m).unwrap()).unwrap();
                assert!(patch_map(&mut y, a, o).unwrap() > 0, "{m}");
                assert_eq!(patch_map(&mut y, a, o).unwrap(), 0, "{m}");
            }
        }
        assert!(moved_links >= 14, "{moved_links}");
    }

    /// The rooms also hold the boss soul gates; the room edit goes on top of them.
    #[test]
    fn a_room_with_its_boss_soul_gate_still_lets_go_of_its_home_quest() {
        let Some(mut rf) = real() else {
            return;
        };
        let order: BM<String, Vec<String>> = orders(&mut rf).unwrap();
        let mut seen: usize = 0;
        for b in crate::boss_souls::BOSSES.iter() {
            let Some(a) = ARENAS.iter().find(|a| a.modules.contains(&b.module)) else { continue };
            let raw: Vec<u8> = crate::boss_souls::room::patch(&rf.read(b.module).unwrap(), b).unwrap();
            let out: Vec<u8> = module_bytes(&raw, a, &order[a.quest], b.module).unwrap();
            assert_eq!(quest_refs(&Ainb::parse(&out).unwrap(), a, &order[a.quest]), Vec::<String>::new(), "{}", b.module);
            seen += 1;
        }
        assert!(seen >= 6, "{seen}");
        let mut f: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Get_StoneOfWater.bfevfl.zs").unwrap()).unwrap();
        crate::boss_souls::door::gate(&mut f).unwrap();
        patch_flow(&mut f, &ARENAS[2], &order["Get_StoneOfWater"]).unwrap();
    }

    #[test]
    fn the_module_that_holds_a_boss_lets_go_of_its_home_quest() {
        let Some(mut rf) = real() else {
            return;
        };
        let order: BM<String, Vec<String>> = orders(&mut rf).unwrap();
        let mut read: usize = 0;
        for (i, a) in ARENAS.iter().enumerate() {
            let b: &crate::boss_souls::Boss = &crate::boss_souls::BOSSES[i];
            assert_eq!(b.name, crate::boss_shuffle::BOSSES[i].name);
            let m: Ainb = Ainb::parse(&rf.read(b.module).unwrap()).unwrap();
            let refs: Vec<String> = quest_refs(&m, a, &order[a.quest]);
            if refs.is_empty() {
                continue;
            }
            read += 1;
            assert!(a.modules.contains(&b.module), "{} is not a room module of {} but {refs:?}", b.module, a.tag);
        }
        assert!(read >= 7, "{read}");
    }

    #[test]
    fn the_rows_go_into_the_real_flag_list_once() {
        let Some(mut rf) = real() else {
            return;
        };
        let mut y: Byml = Byml::parse(&rf.read_zs(crate::chest_slot::LIST).unwrap()).unwrap();
        let all: Vec<usize> = (0..8).collect();
        assert_eq!(add_rows(&mut y, &all).unwrap(), 8 * (4 + 14));
        assert!(add_rows(&mut y, &[0]).is_err());
        let back: Byml = Byml::parse(&y.write().unwrap()).unwrap();
        assert_eq!(back.root, y.root);
    }

    const ALL_MOVED: Pairing = Pairing { to: [1, 2, 0, 4, 5, 6, 7, 3] };

    fn stage_all(rf: &mut Romfs, name: &str, more: impl FnOnce(&mut Romfs, &mut Vec<Out>, &PB)) -> Vec<Out> {
        let work: PB = std::env::temp_dir().join(format!("ootrr-arena-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let mut late: Vec<Out> = Vec::new();
        crate::boss_souls::door::stage(rf, &mut late, &work).unwrap();
        crate::story_skip::stage_late_file(rf, &mut late, &work, crate::chest_slot::LIST, |raw| {
            let mut y: Byml = Byml::parse(raw)?;
            crate::start_defaults::apply(&mut y, &crate::boss_kills::edits())?;
            y.write()
        })
        .unwrap();
        assert_eq!(moved(&ALL_MOVED).len(), ARENAS.len());
        crate::boss_shuffle::stage(rf, &mut late, &work, &ALL_MOVED, false).unwrap();
        more(rf, &mut late, &work);
        std::fs::remove_dir_all(&work).unwrap();
        late
    }

    #[test]
    fn every_moved_boss_is_met_and_beaten_on_its_own_flags_whatever_else_the_scene_asks() {
        let Some(mut rf) = real() else {
            return;
        };
        let late: Vec<Out> = stage_all(&mut rf, "stage", |_, _, _| {});
        let mut bad: Vec<String> = Vec::new();
        for a in &ARENAS {
            let path: String = format!("Event/EventFlow/{}.bfevfl.zs", a.flow);
            let old: Bf = Bf::parse(&rf.read_zs(&path).unwrap()).unwrap();
            let z: Vec<u8> = late.iter().find(|o| o.path == path).unwrap().z.clone();
            let new: Bf = Bf::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
            let f: &Flow = old.flows.iter().find(|f| f.name == a.flow).unwrap();
            let g: &Flow = new.flows.iter().find(|f| f.name == a.flow).unwrap();
            let mut seen: usize = 0;
            for name in a.entries {
                let main: u16 = f.entries.iter().find(|e| e.name == *name).unwrap().main;
                for i in reach(f, main) {
                    if who(f, i) != Some((STEPS, PROGRESS)) || text(f, i, "ChallengeName").as_deref() != Some(a.quest) {
                        continue;
                    }
                    let want: String = flag(a.tag, state_of(a, &text(f, i, "StepName").unwrap()).unwrap());
                    seen += 1;
                    if who(g, i) != Some((DATA, SET_FLAG)) || text(g, i, "GameDataName").as_deref() != Some(want.as_str()) {
                        bad.push(format!("{} {name} event {i} is {:?} {:?} and not a plain set of {want}", a.tag, who(g, i), text(g, i, "GameDataName")));
                    }
                }
            }
            assert!(seen >= 2, "{} {seen}", a.tag);
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    fn home_ends(f: &Flow, from: u16, flag: &str) -> BS<(Option<bool>, Option<bool>, u8)> {
        let mut seen: BS<(u16, Option<bool>, Option<bool>, u8)> = BS::new();
        let mut ends: BS<(Option<bool>, Option<bool>, u8)> = BS::new();
        let mut todo: Vec<(u16, Option<bool>, Option<bool>, u8)> = vec![(from, None, None, 0)];
        while let Some((i, start, cur, n)) = todo.pop() {
            if i == crate::bfevfl::flow::NONE {
                ends.insert((start, cur, n));
                continue;
            }
            if !seen.insert((i, start, cur, n)) {
                continue;
            }
            let at: usize = usize::from(i);
            let w: Option<(&str, &str)> = who(f, at);
            let name: Option<String> = text(f, at, "GameDataName");
            let scene: Option<String> = text(f, at, "EventName").map(|s| format!("HavePlayedEvent.{s}"));
            match &f.events[at].kind {
                Kind::Action { next, params, .. } => {
                    let set: Option<bool> = if w == Some((DATA, SET_FLAG)) && name.as_deref() == Some(flag) {
                        match params.as_ref().and_then(|p| p.get("Value")) {
                            Some(Val::Bool(v)) => Some(*v != 0),
                            x => panic!("{flag} {x:?}"),
                        }
                    } else if w == Some((SCENE, TRANSITION)) && scene.as_deref() == Some(flag) {
                        Some(true)
                    } else {
                        None
                    };
                    match set {
                        Some(v) => todo.push((*next, start, Some(v), n.saturating_add(1).min(9))),
                        None => todo.push((*next, start, cur, n)),
                    }
                }
                Kind::Switch { cases, .. } if w == Some((DATA, "EventQueryIsGameDataBool")) && name.as_deref() == Some(flag) => {
                    for c in cases {
                        let v: bool = c.val == 0;
                        match cur {
                            Some(x) if x != v => {}
                            Some(_) => todo.push((c.ev, start, cur, n)),
                            None if start.is_some_and(|s| s != v) => {}
                            None => todo.push((c.ev, Some(v), cur, n)),
                        }
                    }
                }
                k => todo.extend(k.nexts().into_iter().map(|x| (x, start, cur, n))),
            }
        }
        ends
    }

    #[test]
    fn bug_a_moved_boss_moves_its_home_dungeon_on_and_the_door_dungeon_never_does() {
        let Some(mut rf) = real() else {
            return;
        };
        let src: [usize; 8] = std::array::from_fn(|b| ALL_MOVED.from(b));
        let late: Vec<Out> = stage_all(&mut rf, "home", |rf, late, work| {
            crate::entr::blue_warp::stage(rf, &crate::entr::data::load().unwrap(), &crate::entr::layout::Layout::vanilla(), &src, late, work).unwrap();
        });
        let staged = |rf: &mut Romfs, path: &str| -> Vec<u8> {
            let z: &[u8] = &late.iter().find(|o| o.path == path).unwrap().z;
            if path.ends_with(".zs") {
                rf.zs.decompress(z).unwrap()
            } else {
                z.to_vec()
            }
        };
        let mut bad: Vec<String> = Vec::new();
        let mut cut: usize = 0;
        for a in &ARENAS {
            let path: String = format!("Event/EventFlow/{}.bfevfl.zs", a.flow);
            let b: Bf = Bf::parse(&staged(&mut rf, &path)).unwrap();
            let f: &Flow = b.flows.iter().find(|f| f.name == a.flow).unwrap();
            let mods: Vec<(&str, Ainb)> = a.modules.iter().map(|m| (*m, Ainb::parse(&staged(&mut rf, m)).unwrap())).collect();
            for (_, flag, _) in HOME {
                for name in a.entries {
                    let main: u16 = f.entries.iter().find(|e| e.name == *name).unwrap().main;
                    for (start, cur, n) in home_ends(f, main, flag) {
                        if cur.is_some() && cur != start {
                            bad.push(format!("{} {name} ends with {flag} {cur:?} from {start:?}", a.tag));
                        }
                        cut += usize::from(n > 0);
                    }
                }
                for (m, g) in &mods {
                    for i in 0..g.els.len() {
                        let scene: Option<String> = g.in_str(i, "EventName").map(|s| format!("HavePlayedEvent.{s}"));
                        if g.in_str(i, FLAG_IN) != Some(flag) && scene.as_deref() != Some(flag) {
                            continue;
                        }
                        let live: bool = g.find_in(i, BOOL, "IsDrive").and_then(|x| g.input(BOOL, x)).is_some_and(|x| x.src >= 0 || x.val[0] != 0);
                        if !g.el_name(i).starts_with("TriggerGameDataSetBool") || live {
                            bad.push(format!("{} {m} node {i} {} {flag}", a.tag, g.el_name(i)));
                        }
                    }
                }
            }
        }
        assert!(cut >= 2, "{cut}");
        let b: Bf = Bf::parse(&staged(&mut rf, crate::story_skip::ENDING_FILE)).unwrap();
        let f: &Flow = b.flows.iter().find(|f| f.name == crate::story_skip::ENDING_FLOW).unwrap();
        for (boss, (_, name)) in crate::story_skip::BOSS_WARPS.iter().enumerate() {
            let main: u16 = f.entries.iter().find(|e| e.name == *name).unwrap().main;
            let ran: BS<u8> = home_ends(f, main, &done(ARENAS[boss].tag)).iter().map(|x| x.2).collect();
            assert!(ran.contains(&1), "{name} {ran:?}");
            for (d, flag, v) in HOME {
                let ends: BS<(Option<bool>, Option<bool>, u8)> = home_ends(f, main, flag);
                let n: BS<u8> = ends.iter().map(|x| x.2).collect();
                let want: BS<u8> = if src[boss] == d { ran.clone() } else { [0].into() };
                let wrong: bool = ends.iter().any(|x| x.2 > 0 && x.1 != Some(v));
                if n != want || wrong {
                    bad.push(format!("the warp of {} behind door {} writes {flag} {n:?} times, {ends:?}", ARENAS[boss].tag, src[boss]));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    const LANDING_ROOM: f32 = 20.0;

    fn landing_rooms(rf: &mut Romfs, b: &Boss) -> BS<String> {
        let ys: Vec<Byml> = ["Static", "Dynamic"].iter().map(|k| Byml::parse(&rf.read_zs(&format!("Banc/{0}/{0}_{k}.bcett.byml.zs", b.map)).unwrap()).unwrap()).collect();
        let list = |k: &'static str| ys.iter().flat_map(move |y| y.root.get(k).and_then(|v| v.as_arr()).unwrap_or(&[]));
        let mut at: BM<u64, [f32; 3]> = BM::new();
        for a in list("Actors") {
            if let (Some(h), Some([Node::F32(x), Node::F32(y), Node::F32(z)])) = (crate::placement::hash_of(a), a.get("Translate").and_then(|t| t.as_arr())) {
                at.insert(h, [*x, *y, *z]);
            }
        }
        let near = |r: &Node| -> bool {
            let h: Option<u64> = match r.get("Reference") {
                Some(Node::U64(h)) => Some(*h),
                Some(Node::I64(h)) => Some(*h as u64),
                _ => None,
            };
            h.and_then(|h| at.get(&h)).is_some_and(|p| (0..3).map(|i| (p[i] - b.land.pos[i]).powi(2)).sum::<f32>().sqrt() <= LANDING_ROOM)
        };
        let mut out: BS<String> = BS::new();
        for g in list("AiGroups") {
            let Some(l) = g.get("Logic").and_then(|v| v.as_str()).filter(|l| !l.is_empty()) else { continue };
            if g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().any(near) {
                out.insert(crate::difficulty::minibosses::logic_file(l).unwrap());
            }
        }
        out
    }

    #[test]
    fn bug_the_landing_room_of_a_moved_boss_moves_its_home_quest() {
        let Some(mut rf) = real() else {
            return;
        };
        let late: Vec<Out> = stage_all(&mut rf, "landing", |_, _, _| {});
        let (mut found, mut bad): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for (i, a) in ARENAS.iter().enumerate() {
            let mut rooms: BS<String> = landing_rooms(&mut rf, &crate::boss_shuffle::BOSSES[i]);
            assert!(!rooms.is_empty(), "{}", a.tag);
            rooms.insert(crate::boss_souls::BOSSES[i].module.to_string());
            for m in rooms {
                if live_sets(&Ainb::parse(&rf.read(&m).unwrap()).unwrap(), a).is_empty() {
                    continue;
                }
                found.push(format!("{} {m}", a.tag));
                let Some(o) = late.iter().find(|o| o.path == m) else {
                    bad.push(format!("{} {m} is left as the game has it", a.tag));
                    continue;
                };
                let left: Vec<String> = live_sets(&Ainb::parse(&o.z).unwrap(), a);
                if !left.is_empty() {
                    bad.push(format!("{} {m} {left:?}", a.tag));
                }
            }
        }
        eprintln!("rooms between a landing and its fight that move the home quest: {found:#?}");
        assert!(found.len() >= 6, "{found:#?}");
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
