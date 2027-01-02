use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::Ainb;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Entry, Event, Flow, Kind, Val};
use crate::bool_exp::row_hash;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::error::{Error, Res};
use crate::flags::{hash_name, FlagList};
use crate::hints::mix::Spots;
use crate::hints::Said;
use crate::msbt::{self, Msbt};
use crate::npc_hints::Tale;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::staging::Out;
use crate::world::{Placement, World};

mod any_of;
mod at_least;
mod card;
mod content;
mod quest;
mod quests;
mod rumors;
mod tally;
mod visits;

pub use any_of::AnyOf;
pub use at_least::AtLeast;
pub use card::Card;
pub use content::{cards, Plan, PLACES};
pub use quest::{Objective, Quest, Task};
pub use rumors::{npc_files, patch_owl, Line};
pub use tally::{tag as tally_tag, Tally};

use card::{done_exp, Kind as Ck, Rule, ANY_FLAG, DONE, OURS, READY, START, STEP};

pub const MENU_PACK: &str = "Pack/Bootup.Nin_Ounce_NVN2.pack.zs";
pub const MENU_FILE: &str = "Game/UI/ChallengeMenu/ChallengeMenuTable/ChallengeMenuTable.game__ui__ChallengeMenuTable.bgyml";
pub const TABLE: &str = "RSDB/Challenge.Product.111.rstbl.byml.zs";
pub const MENU_OPEN: &str = "UI_IsFinishChallengeMenuOpenEvent";
pub const BOOT_FLOW: &str = "DefaultBootEvent";
pub const UPDATE: &str = "OOTRRKeyUpdate";
pub const INTRO: &str = "OOTRRKeyIntro";
pub const GET_FLOW: &str = "GetPouchContent";
pub const GET_CHECK: &str = "OOTRREventCheck";
const WINDOW_PREFIX: &str = "OpenGetWindow";
const BOSS_WARP: (&str, &str, &str) = ("Common_Dungeon_WarpFromBossArea", "DungeonWarp_Choices", "Event27");
const ARRIVE_FLOW: &str = "Dm_SY_BancChangeArrive";
const ARRIVE_ENTRY: &str = "EntryPoint0";
const ROW_ID: &str = "__RowId";
const TEMPLATE_ROW: &str = "Work/Challenge/SubEvent_GetMelodySun.game__challenge__Challenge.gyml";
const TEMPLATE_FLAG: &str = "Step_SubEvent_GetMelodySun";
const TEMPLATE_TEXT: &str = "ChallengeMsg/Info_Meet_DekuTree.msbt";
const MAIN: u32 = 460_120_899;
const DROPPED: [&str; 6] = ["DependFlagName", "GameSafetySetting", "RequestActor", "RequestLocation", "IsCompleteTarget", "IsListAdventureLog"];
const HEADER_PANEL: &str = "DoorOfTime";
const CHILD_PANEL: &str = "Get_StoneOfFire";
const SINGLE_PANEL: &str = "Meet_DekuTree";
const QUIET: &str = "IsNotChangeAdventureLog";
const PREFIX: &str = "OOTRRKeys";
const CHALLENGE: &str = "ChallengeSystemActor";
const GAME_DATA: &str = "GameDataActor";
const SHOWS_FALSE: &str = "IsDisplayGameDataFalse";
const CHECKLIST_KEYS: [&str; 3] = ["NextActionContent", "UseNextActionContentStep", SHOWS_FALSE];
const TRUE: u32 = 0;
const FALSE: u32 = 1;
pub const PARSE_ROOM: u64 = 0x400;
pub const CHALLENGE_ACTOR_PACK: &str = "Pack/Actor/ChallengeSystemActor.pack.zs";
const CHALLENGE_ACTOR_EVENT: &str = "AI/ChallangeSystemActor.event.root.ainb";
const SHOW_EVENT: &str = "EventTriggerShowChallengeProgressUI";
const SHOW_ACTION: &str = "OneShotShowChallengeProgressUI";
const IDLE_ACTION: &str = "OneshotDoNothing";
const EXECUTE: &str = "Execute";
const CHILD: usize = 2;

#[derive(Default)]
pub struct Log {
    pub cards: Vec<Card>,
    pub stones: BM<u32, String>,
    pub npcs: Vec<Line>,
}

pub fn start_ops() -> crate::start_state::Ops {
    crate::start_state::Ops { flags: vec![(MENU_OPEN.to_string(), true)], ..Default::default() }
}

pub fn log(d: &Data, seed: &SeedFile, p: &crate::slice::support::Plan) -> Res<Log> {
    let (w, pl): (World, Placement) = crate::slice::starts::rebuild(d, seed)?;
    let mut all: Vec<Card> = quest_list(seed, p, &w, &pl)?;
    all.extend(owl_list(d, seed, p)?);
    card::check_all(&all)?;
    Ok(Log { cards: all, ..Log::default() })
}

pub fn has_hints(p: &crate::slice::support::Plan) -> bool {
    p.hints || p.npc.any() || p.souls.ganon()
}

fn owl_list(d: &Data, seed: &SeedFile, p: &crate::slice::support::Plan) -> Res<Vec<Card>> {
    if p.kaepora { rumors::owl_cards(&crate::kaepora::chain(d, seed)) } else { Ok(Vec::new()) }
}

pub fn log_with_hints(d: &Data, seed: &SeedFile, p: &crate::slice::support::Plan, said: &[(String, Said)], flags: &FlagList, shown: &BM<String, String>) -> Res<Log> {
    let (w, pl): (World, Placement) = crate::slice::starts::rebuild(d, seed)?;
    let mut all: Vec<Card> = quest_list(seed, p, &w, &pl)?;
    let heroes: BM<String, Spots> = if said.iter().any(|(_, s)| matches!(s, Said::Hero(_))) { crate::hints::hero_spots(d, seed) } else { BM::new() };
    let src: rumors::Source = rumors::Source::new(d, flags, &w, &pl, heroes)?;
    let hints: rumors::Made = rumors::cards(said, &src)?;
    let tales: Vec<Tale> = crate::npc_hints::tales(d, &crate::frost::plain(seed), &p.npc, p.souls.ganon(), shown);
    let (told, npcs): (Vec<Card>, Vec<Line>) = rumors::npc_cards(&tales, &src)?;
    all.extend(hints.cards);
    all.extend(told);
    all.extend(owl_list(d, seed, p)?);
    card::check_all(&all)?;
    Ok(Log { cards: all, stones: hints.stones, npcs })
}

fn quest_list(seed: &SeedFile, p: &crate::slice::support::Plan, w: &World, pl: &Placement) -> Res<Vec<Card>> {
    let away: Vec<(crate::gift_keys::Item, &'static str)> = crate::slice::data::extra_dungeon_items();
    let cap = |data: &str, logic: &str| -> u32 {
        let here: usize = match w.item(&format!("Small Key ({logic})")) {
            Some(k) => w.real.iter().filter(|l| pl.get(**l) == Some(k)).count() * crate::key_rings::amount(data) as usize,
            None => 0,
        };
        let n: usize = here + away.iter().filter(|(i, g)| *i == crate::gift_keys::Item::Small && *g == data).count();
        u32::try_from(n).unwrap_or(u32::MAX)
    };
    let caps: BM<&'static str, u32> = PLACES.iter().filter_map(|x| x.logic.map(|l| (x.data, cap(x.data, l)))).collect();
    let silver: bool = !crate::slice::silver_rooms::swapped(seed).is_empty();
    cards(&chosen(&seed.settings()?.settings, p, caps, silver)?)
}

fn chosen(s: &crate::settings::Settings, p: &crate::slice::support::Plan, mut caps: BM<&'static str, u32>, silver: bool) -> Res<Plan> {
    caps.extend([quests::keys::hideout_cap(p.open.fortress)]);
    Ok(Plan {
        caps,
        souls: p.souls,
        lacs: p.lacs,
        bridge: p.rainbow,
        silver,
        tcg: p.tcg_keys,
        hideout_keys: quests::keys::hideout_shuffled(s)?,
        triforce: p.triforce.as_ref().map(|h| (h.goal, h.ganon)),
        trials: p.trials.required,
        time_door: p.door,
        master_sword: p.master_sword,
        rewards: p.rewards.on,
        skip_epona_race: p.open.epona,
        cows: p.rewards.cows,
        cows_other: p.rewards.cows_other,
        adult_trade_shuffle: p.rewards.trade,
        skip_mask_quest: p.open.masks,
        shuffle_frog_songs: p.rewards.frog_songs,
        free_scarecrow: p.qol.free_scarecrow,
        enemy_souls: p.enemy_souls_mode,
    })
}

pub fn row_id(q: &str) -> String {
    format!("Work/Challenge/{q}.game__challenge__Challenge.gyml")
}

pub fn flag(q: &str) -> String {
    format!("Step_{q}")
}

pub fn text_file(q: &str) -> String {
    format!("ChallengeMsg/Info_{q}.msbt")
}

fn id_of(r: &Node) -> &str {
    r.get(ROW_ID).and_then(Node::as_str).unwrap_or("")
}

fn hash_of(r: &Node) -> Option<u32> {
    match r.get("Hash") {
        Some(Node::U32(h)) => Some(*h),
        _ => None,
    }
}

pub fn edit_table(y: &mut Byml, cards: &[Card]) -> Res<usize> {
    let rows: &mut Vec<Node> = y.root.as_arr_mut().ok_or(Error::Format("key log: the quest table is not a list"))?;
    if cards.iter().any(|c| rows.iter().any(|r| id_of(r) == row_id(&c.id))) {
        return Err(Error::Format("key log: the quest table already has the key quests"));
    }
    let base: Node = rows.iter().find(|r| id_of(r) == TEMPLATE_ROW).cloned().ok_or(Error::Format("key log: no template quest row"))?;
    let step: Node = base.get("Steps").and_then(Node::as_arr).and_then(|s| s.first()).cloned().ok_or(Error::Format("key log: the template quest has no steps"))?;
    for c in cards {
        let mut r: Node = base.clone();
        for k in DROPPED {
            r.remove(k);
        }
        r.set(ROW_ID, Node::Str(row_id(&c.id)));
        r.set("Category", Node::U32(MAIN));
        if c.kind == Ck::Child || c.unlock.is_some() {
            r.set("IsListAdventureLog", Node::Bool(false));
        }
        let steps: Vec<Node> = c
            .steps()
            .into_iter()
            .map(|s| {
                let mut x: Node = step.clone();
                x.set("Name", Node::Str(s.to_string()));
                x
            })
            .collect();
        r.set("Steps", Node::Arr(steps));
        rows.push(r);
    }
    Ok(cards.len())
}

pub fn quiet_steps(y: &mut Byml) -> Res<usize> {
    let rows: &mut Vec<Node> = y.root.as_arr_mut().ok_or(Error::Format("key log: the quest table is not a list"))?;
    let ours: String = format!("Work/Challenge/{OURS}");
    let mut seen: usize = 0;
    let mut n: usize = 0;
    for r in rows.iter_mut() {
        let mine: bool = id_of(r).starts_with(&ours);
        let Some(steps) = r.get_mut("Steps").and_then(Node::as_arr_mut) else { continue };
        for st in steps.iter_mut().filter(|st| !mine || st.get("Name").and_then(Node::as_str) == Some(READY)) {
            match st.get(QUIET) {
                Some(Node::Bool(true)) => seen += 1,
                Some(Node::Bool(false)) => {
                    st.set(QUIET, Node::Bool(true));
                    n += 1;
                }
                _ => return Err(Error::Format("key log: a quest step has no adventure log mark, the game files differ")),
            }
        }
    }
    if seen + n == 0 {
        return Err(Error::Format("key log: the quest table has no steps"));
    }
    Ok(n)
}

fn formulas(cards: &[Card]) -> Vec<(String, Vec<Node>)> {
    let mut seen: BS<String> = BS::new();
    cards.iter().flat_map(Card::exps).filter(|(n, _)| seen.insert(n.clone())).collect()
}

#[cfg(test)]
pub fn added_hashes(cards: &[Card]) -> Vec<u32> {
    let mut out: Vec<u32> = cards.iter().map(|c| hash_name(&flag(&c.id))).collect();
    out.extend(tallies(cards).map(|t| hash_name(&tally::flag_name(t))));
    out.extend(saved_flags(cards).iter().map(|f| hash_name(f)));
    out.extend(formulas(cards).iter().map(|(n, _)| hash_name(n)));
    out.extend(ruled(cards).map(|(c, _)| hash_name(&done_exp(&c.id))));
    out
}

fn ruled(cards: &[Card]) -> impl Iterator<Item = (&Card, &Rule)> {
    cards.iter().filter_map(|c| c.done.as_ref().map(|r| (c, r)))
}

fn moves(c: &Card) -> bool {
    c.done.is_some() || c.unlock.is_some()
}

fn tallies(cards: &[Card]) -> impl Iterator<Item = &Tally> {
    cards.iter().flat_map(|c| &c.tallies)
}

fn saved_flags(cards: &[Card]) -> Vec<String> {
    visits::flags(cards).into_iter().chain(rumors::flags(cards)).collect()
}

pub fn add_flags(y: &mut Byml, cards: &[Card]) -> Res<usize> {
    let list: &mut Vec<Node> = y.root.get_mut("Data").and_then(|d| d.get_mut("Enum")).and_then(Node::as_arr_mut).ok_or(Error::Format("key log: the game data list has no Enum table"))?;
    let k: u32 = hash_name(TEMPLATE_FLAG);
    let base: Node = list.iter().find(|r| hash_of(r) == Some(k)).cloned().ok_or(Error::Format("key log: no template step flag"))?;
    for c in cards {
        let values: Vec<&str> = ["NotReady"].into_iter().chain(c.steps()).chain([DONE]).collect();
        let name: String = flag(&c.id);
        let h: u32 = hash_name(&name);
        if list.iter().any(|r| hash_of(r) == Some(h)) {
            return Err(Error::Msg(format!("key log: {name} clashes with a game flag")));
        }
        let mut r: Node = base.clone();
        r.set("Hash", Node::U32(h));
        r.set("DefaultValue", Node::U32(hash_name(c.first_step())));
        r.set("RawValues", Node::Arr(values.iter().map(|v| Node::Str((*v).to_string())).collect()));
        r.set("Values", Node::Arr(values.iter().map(|v| Node::U64(hash_name(v) as u64)).collect()));
        r.set("SaveFileIndex", Node::I32(-1));
        list.push(r);
    }
    let ints: usize = tally::add(y, tallies(cards))?;
    let bools: usize = crate::ap::saved::add_bools(y, &saved_flags(cards))?;
    let mut exps: Vec<(String, Vec<Node>)> = formulas(cards);
    let game: &[Node] = y.root.get("Data").and_then(|d| d.get("BoolExp")).and_then(Node::as_arr).unwrap_or(&[]);
    let known: BS<u64> = game.iter().filter_map(row_hash).chain(exps.iter().map(|(n, _)| u64::from(hash_name(n)))).collect();
    exps.extend(ruled(cards).map(|(c, r)| (done_exp(&c.id), r.terms(|h| known.contains(&h)))));
    crate::bool_exp::add(y, &exps, "key log")?;
    Ok(cards.len() + ints + bools + exps.len())
}

fn check_flags(y: &Byml, cards: &[Card]) -> Res<()> {
    let l: FlagList = FlagList::from_byml(y)?;
    let mut need: BS<String> = BS::from([ANY_FLAG.to_string()]);
    for c in cards {
        need.extend(c.gates());
        need.extend(c.ints()?);
        tally::check(&l, &c.id, c.unlock.as_slice())?;
        need.extend(c.unlock.clone());
    }
    for (c, r) in ruled(cards) {
        need.insert(done_exp(&c.id));
        need.extend(r.wants.iter().map(|(f, _)| f.clone()));
    }
    for t in tallies(cards) {
        tally::check(&l, &tally::flag_name(t), &t.flags)?;
        need.insert(tally::flag_name(t));
        need.extend(tally::goal_name(t).into_iter().chain(t.flags.iter().cloned()));
    }
    for a in cards.iter().flat_map(|c| &c.any) {
        tally::check(&l, &a.name, &a.reads())?;
        need.extend(a.reads().into_iter().chain([a.name.clone()]));
    }
    for a in cards.iter().flat_map(|c| &c.least) {
        tally::typed(&l, &a.name, &a.int, "Int")?;
        need.extend([a.name.clone(), a.int.clone()]);
    }
    need.retain(|f| !f.starts_with(crate::enemy_insanity::check::FLAG_HEAD));
    let missing: Vec<String> = need.into_iter().filter(|f| l.by_hash(hash_name(f) as u64).is_none()).collect();
    if !missing.is_empty() {
        return Err(Error::Msg(format!("key log: the game has no flag {}", missing.join(", "))));
    }
    Ok(())
}

pub fn add_text(raw: &[u8], cards: &[Card]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let base: Vec<u8> = sarc::get(&es, TEMPLATE_TEXT).map(|e| e.data.clone()).ok_or(Error::Format("key log: no template quest text"))?;
    for c in cards {
        let mut m: Msbt = msbt::parse(&base)?;
        for (l, s) in &c.labels() {
            m.put_markup(l, s)?;
        }
        sarc::set(&mut es, &text_file(&c.id), m.write()?);
    }
    sarc::write(&es)
}

fn panel_name(r: &Node) -> &str {
    r.get("ChallengeShort").and_then(Node::as_str).unwrap_or("")
}

fn panel(rows: &[Node], name: &str) -> Res<Node> {
    let mut x: Node = rows.iter().find(|r| panel_name(r) == name).cloned().ok_or_else(|| Error::Msg(format!("key log: the menu table has no {name} panel")))?;
    for k in CHECKLIST_KEYS {
        x.remove(k);
    }
    Ok(x)
}

pub fn edit_menu(y: &mut Byml, cards: &[Card]) -> Res<usize> {
    let rows: &mut Vec<Node> = y.root.get_mut("ChallengeMenuParamArray").and_then(Node::as_arr_mut).ok_or(Error::Format("key log: the menu table has no panel list"))?;
    let header: Node = panel(rows, HEADER_PANEL)?;
    let child: Node = panel(rows, CHILD_PANEL)?;
    let single: Node = panel(rows, SINGLE_PANEL)?;
    *rows = cards
        .iter()
        .map(|c| {
            let mut x: Node = match c.kind {
                Ck::Single => single.clone(),
                Ck::Header => header.clone(),
                Ck::Child => child.clone(),
            };
            x.set("ChallengeShort", Node::Str(c.id.clone()));
            let gates: Vec<Node> = c.gates().into_iter().map(Node::Str).collect();
            if c.shows_false() {
                x.set(SHOWS_FALSE, Node::Bool(true));
            }
            if !gates.is_empty() {
                x.set("NextActionContent", Node::Arr(gates));
                x.set("UseNextActionContentStep", Node::Arr(vec![Node::Str(STEP.to_string())]));
            }
            x
        })
        .collect();
    Ok(rows.len())
}

pub fn stage_menu(rf: &mut Romfs, more: &mut Vec<Out>, cards: &[Card]) -> Res<()> {
    let zc: Vec<u8> = rf.read(MENU_PACK)?;
    let dict: Option<u32> = crate::zs::dict_of(&zc);
    let raw: Vec<u8> = rf.zs.decompress(&zc)?;
    let mut es: Vec<sarc::Entry> = sarc::parse(&raw)?;
    let e: &sarc::Entry = sarc::get(&es, MENU_FILE).ok_or(Error::Format("key log: the boot pack has no menu table"))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    edit_menu(&mut y, cards)?;
    sarc::set(&mut es, MENU_FILE, y.write()?);
    let out: Vec<u8> = sarc::write(&es)?;
    more.push(Out { path: MENU_PACK.to_string(), z: crate::zs::compress_raw(&out, dict)?, old: raw.len(), new: out.len() });
    Ok(())
}

pub fn menu_entry(cur: u32, was: usize, now: usize) -> u32 {
    let grown: u64 = rsizetable::align(u64::from(cur) + now.saturating_sub(was) as u64 + PARSE_ROOM);
    u32::try_from(grown.max(2 * u64::from(cur))).unwrap_or(u32::MAX)
}

pub fn grow_menu(rf: &mut Romfs, t: &mut Rst, o: &Out) -> Res<bool> {
    if o.path != MENU_PACK {
        return Ok(false);
    }
    let old: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(MENU_PACK)?)?;
    let new: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&o.z)?)?;
    let was: usize = sarc::get(&old, MENU_FILE).map(|e| e.data.len()).ok_or(Error::Format("key log: the boot pack has no menu table"))?;
    let now: usize = sarc::get(&new, MENU_FILE).map(|e| e.data.len()).ok_or(Error::Format("key log: the staged boot pack has no menu table"))?;
    let cur: u32 = t.get(MENU_FILE).ok_or(Error::Format("key log: the size table has no entry for the menu table"))?;
    t.set_size(MENU_FILE, menu_entry(cur, was, now))?;
    Ok(true)
}

fn only_node(a: &Ainb, name: &str) -> Res<usize> {
    match a.find_els(name).as_slice() {
        [i] => Ok(*i),
        _ => Err(Error::Format("key log: the challenge actor graph does not have each pop-up node exactly once")),
    }
}

fn silence_progress_ui(a: &mut Ainb) -> Res<usize> {
    let event: usize = only_node(a, SHOW_EVENT)?;
    let show: usize = only_node(a, SHOW_ACTION)?;
    let idle: usize = only_node(a, IDLE_ACTION)?;
    let first: usize = usize::from(a.params[event].pl[CHILD][1]);
    let links: Vec<(usize, usize)> = a.params[event].group(CHILD).iter().enumerate().filter(|(_, p)| a.s(p.b) == EXECUTE).map(|(j, p)| (first + j, p.a as usize)).collect();
    let [(at, to)] = links.as_slice() else {
        return Err(Error::Format("key log: the pop-up event does not have exactly one Execute link"));
    };
    if *to == idle {
        return Ok(0);
    }
    if *to != show {
        return Err(Error::Format("key log: the pop-up event does not run the pop-up action"));
    }
    a.params[event].plugs[*at].a = idle as u32;
    if !crate::ainb::audit(a).is_empty() {
        return Err(Error::Format("key log: the challenge actor graph fails the table audit"));
    }
    Ok(1)
}

fn stage_quiet_popups(rf: &mut Romfs, more: &mut Vec<Out>) -> Res<()> {
    crate::dungeon_grant::merge(rf, more, CHALLENGE_ACTOR_PACK, |raw| {
        let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
        let e: &mut sarc::Entry = es.iter_mut().find(|e| e.name == CHALLENGE_ACTOR_EVENT).ok_or(Error::Format("key log: the challenge actor pack has no event graph"))?;
        let mut a: Ainb = Ainb::parse(&e.data)?;
        silence_progress_ui(&mut a)?;
        e.data = a.write()?;
        sarc::write(&es)
    })
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, log: &Log) -> Res<()> {
    stage_menu(rf, more, &log.cards)?;
    stage_quiet_popups(rf, more)?;
    crate::dungeon_grant::merge(rf, more, LIST, |raw| {
        let mut y: Byml = Byml::parse(raw)?;
        add_flags(&mut y, &log.cards)?;
        check_flags(&y, &log.cards)?;
        y.write()
    })?;
    for lang in crate::hints::languages(rf)? {
        crate::dungeon_grant::merge(rf, more, &lang, |raw| add_text(raw, &log.cards))?;
    }
    Ok(())
}

pub fn stage_table(rf: &mut Romfs, outs: &mut Vec<Out>, log: &Log) -> Res<()> {
    crate::dungeon_grant::merge(rf, outs, TABLE, |raw| {
        let mut y: Byml = Byml::parse(raw)?;
        edit_table(&mut y, &log.cards)?;
        quiet_steps(&mut y)?;
        y.write()
    })
}

fn ask_step_ui(q: &str, s: &str, card: bool) -> Cont {
    Cont {
        items: vec![
            ("ChallengeName".to_string(), Val::Str(q.to_string())),
            ("StepName".to_string(), Val::Str(s.to_string())),
            ("IsIgnoreCompletedChallenge".to_string(), Val::Bool(1)),
            ("IsIgnoreChallengeProgressUI".to_string(), Val::Bool(if card { 0 } else { 1 })),
            ("IsWaitEnd".to_string(), Val::Bool(1)),
        ],
    }
}

fn game_data(name: String) -> Cont {
    Cont { items: vec![("GameDataName".to_string(), Val::Str(name)), ("Index".to_string(), Val::Int(-1))] }
}

fn has_check(cards: &[Card]) -> bool {
    cards.iter().any(moves) || tallies(cards).next().is_some()
}

pub fn add_get_check(b: &mut Bf, cards: &[Card]) -> Res<usize> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == GET_FLOW).ok_or(Error::Format("key log: GetPouchContent has no flow"))?;
    if !has_check(cards) || f.entries.iter().any(|e| e.name == GET_CHECK) {
        return Ok(0);
    }
    let base: usize = f.events.len();
    let pad: u16 = f.entries.first().map(|e| e.pad).unwrap_or(0);
    let starts: Vec<u16> = f.entries.iter().filter(|e| e.name.starts_with(WINDOW_PREFIX)).map(|e| e.main).collect();
    if starts.is_empty() {
        return Err(Error::Format("key log: GetPouchContent has no OpenGetWindow entry"));
    }
    let mut seen: std::collections::BTreeSet<u16> = std::collections::BTreeSet::new();
    let mut todo: Vec<u16> = starts;
    let mut ends: Vec<u16> = Vec::new();
    while let Some(i) = todo.pop() {
        if i == NONE || usize::from(i) >= base || !seen.insert(i) {
            continue;
        }
        let k: &Kind = &f.events[usize::from(i)].kind;
        let nx: Vec<u16> = k.nexts();
        if !matches!(k, Kind::Fork { .. } | Kind::Label { .. }) && nx.contains(&NONE) {
            ends.push(i);
        }
        todo.extend(nx);
    }
    let mut next: u16 = NONE;
    for c in cards.iter().rev() {
        next = progress(f, c, true, next)?;
    }
    for t in tallies(cards) {
        next = tally::recompute(f, t, next)?;
    }
    f.entries.push(Entry { name: GET_CHECK.to_string(), subs: Vec::new(), vars: Vec::new(), main: next, pad });
    let mut n: usize = 0;
    for i in ends {
        let call: u16 = f.push_as(PREFIX, Kind::Sub { next: NONE, params: None, flow: String::new(), entry: GET_CHECK.to_string() })?;
        for e in f.entries.iter_mut().filter(|e| e.name.starts_with(WINDOW_PREFIX)) {
            if !e.subs.contains(&call) {
                e.subs.push(call);
            }
        }
        match &mut f.events[usize::from(i)].kind {
            Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => *next = call,
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => {
                for c in cases.iter_mut().filter(|c| c.ev == NONE) {
                    c.ev = call;
                }
            }
            _ => {}
        }
        n += 1;
    }
    Ok(n)
}

fn add_hook(b: &mut Bf, flow: &str, entry: &str, before: &str) -> Res<bool> {
    let miss = |what: &str| -> Error { Error::Msg(format!("key log: {flow} has no {what}, the game files differ")) };
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == flow).ok_or_else(|| miss("flow"))?;
    let e: usize = f.entries.iter().position(|e| e.name == entry).ok_or_else(|| miss(entry))?;
    let seen: BS<u16> = f.reach([f.entries[e].main]);
    if seen.iter().any(|&i| matches!(&f.events[usize::from(i)].kind, Kind::Sub { entry, .. } if entry == GET_CHECK)) {
        return Ok(false);
    }
    let at: u16 = seen.into_iter().find(|&i| f.events[usize::from(i)].name == before).ok_or_else(|| miss(before))?;
    let call: u16 = f.push_as(PREFIX, Kind::Sub { next: NONE, params: None, flow: GET_FLOW.to_string(), entry: GET_CHECK.to_string() })?;
    crate::entr::blue_warp::repoint(f, at, call);
    if let Kind::Sub { next, .. } = &mut f.events[usize::from(call)].kind {
        *next = at;
    }
    f.entries[e].subs.push(call);
    Ok(true)
}

fn arrival_entries(events: &Byml) -> Res<BS<String>> {
    let rows: &[Node] = events.root.as_arr().ok_or(Error::Format("key log: the event table is not a list"))?;
    let file: String = format!("/{ARRIVE_FLOW}.evfc");
    let ours = |r: &&Node| -> bool { r.get("FlowchartFileName").and_then(Node::as_str).is_some_and(|p| p.ends_with(&file)) };
    let out: BS<String> = rows.iter().filter(ours).map(|r| r.get("EntryPointName").and_then(Node::as_str).unwrap_or(ARRIVE_ENTRY).to_string()).collect();
    if out.is_empty() {
        return Err(Error::Format("key log: no event plays the map arrival flow"));
    }
    Ok(out)
}

fn add_arrivals(b: &mut Bf, entries: &BS<String>, seen: &[String]) -> Res<usize> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == ARRIVE_FLOW).ok_or(Error::Format("key log: the map arrival file has no flow"))?;
    if f.events.iter().any(|e| matches!(&e.kind, Kind::Sub { flow, entry, .. } if flow == BOOT_FLOW && entry == UPDATE)) {
        return Ok(0);
    }
    let marks: Vec<(&str, &str)> = visits::entries(seen);
    if let Some((name, _)) = marks.iter().find(|(name, _)| !entries.contains(*name)) {
        return Err(Error::Msg(format!("key log: no event plays the map arrival entry {name}")));
    }
    for name in entries {
        let at: usize = f.entries.iter().position(|e| e.name == *name).ok_or_else(|| Error::Msg(format!("key log: the map arrival flow has no entry {name}")))?;
        let next: u16 = f.entries[at].main;
        let call: u16 = f.push_as(PREFIX, Kind::Sub { next, params: None, flow: BOOT_FLOW.to_string(), entry: UPDATE.to_string() })?;
        f.entries[at].main = match marks.iter().find(|(n, _)| n == name) {
            Some((_, flag)) => mark(f, flag, call)?,
            None => call,
        };
        f.entries[at].subs.push(call);
    }
    Ok(entries.len())
}

fn mark(f: &mut Flow, flag: &str, then: u16) -> Res<u16> {
    let mut k: Kind = crate::area_intros::set_bool(f, flag)?;
    if let Kind::Action { next, .. } = &mut k {
        *next = then;
    }
    f.push_as(PREFIX, k)
}

fn progress(f: &mut Flow, c: &Card, ui: bool, end: u16) -> Res<u16> {
    let mut next: u16 = end;
    if c.unlock.is_some() {
        let track: u16 = ask(f, &c.id, STEP, false, end)?;
        next = step_switch(f, &c.id, READY, track, end)?;
    }
    if c.done.is_some() {
        let done: u16 = ask(f, &c.id, DONE, ui && !c.quiet_done, end)?;
        let open: u16 = step_switch(f, &c.id, DONE, end, done)?;
        next = flag_switch(f, done_exp(&c.id), true, open, next)?;
    }
    let Some(u) = &c.unlock else { return Ok(next) };
    let mut shut: u16 = end;
    if c.done.is_none() {
        let hide: u16 = ask(f, &c.id, READY, false, end)?;
        shut = step_switch(f, &c.id, STEP, hide, end)?;
    }
    flag_switch(f, u.clone(), tally::is_exp(u), next, shut)
}

fn ask(f: &mut Flow, id: &str, step: &str, ui: bool, next: u16) -> Res<u16> {
    let (a, x): (u16, u16) = crate::start_state::slot(f, CHALLENGE, "EventExecuteProgressChallengeStep")?;
    f.push_as(PREFIX, Kind::Action { next, actor: a, act: x, params: Some(ask_step_ui(id, step, ui)) })
}

fn step_switch(f: &mut Flow, id: &str, step: &str, yes: u16, no: u16) -> Res<u16> {
    let mut params: Cont = game_data(flag(id));
    params.items.push(("Value".to_string(), Val::Str(step.to_string())));
    data_switch(f, "EventQueryIsGameDataEnum", params, yes, no)
}

fn flag_switch(f: &mut Flow, name: String, exp: bool, yes: u16, no: u16) -> Res<u16> {
    let params: Cont = if exp { Cont { items: vec![("GameDataName".to_string(), Val::Str(name))] } } else { game_data(name) };
    data_switch(f, if exp { "EventQueryIsGameDataBoolExp" } else { "EventQueryIsGameDataBool" }, params, yes, no)
}

fn data_switch(f: &mut Flow, query: &str, params: Cont, yes: u16, no: u16) -> Res<u16> {
    let (a, q): (u16, u16) = crate::start_state::query_slot(f, GAME_DATA, query)?;
    f.push_as(PREFIX, Kind::Switch { actor: a, query: q, cases: vec![Case { val: TRUE, ev: yes }, Case { val: FALSE, ev: no }], params: Some(params) })
}

pub fn add_update(b: &mut Bf, cards: &[Card]) -> Res<u16> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == BOOT_FLOW).ok_or(Error::Format("key log: DefaultBootEvent has no flow"))?;
    if f.entries.iter().any(|e| e.name == UPDATE) {
        return Err(Error::Format("key log: DefaultBootEvent already has the update"));
    }
    let pad: u16 = f.entries.first().map(|e| e.pad).unwrap_or(0);
    let (last, first): (Vec<&Card>, Vec<&Card>) = cards.iter().filter(|c| c.step == STEP).partition(|c| c.intro);
    let mut main: u16 = NONE;
    for name in [INTRO, UPDATE] {
        let mut next: u16 = NONE;
        for c in first.iter().chain(&last).rev() {
            next = progress(f, c, false, next)?;
            if c.intro {
                let track: u16 = ask(f, &c.id, STEP, false, next)?;
                next = step_switch(f, &c.id, START, track, next)?;
            }
        }
        for t in tallies(cards) {
            next = tally::recompute(f, t, next)?;
        }
        f.entries.push(Entry { name: name.to_string(), subs: Vec::new(), vars: Vec::new(), main: next, pad });
        main = next;
    }
    let boot: usize = f.entries.iter().position(|e| e.name == BOOT_FLOW).ok_or(Error::Format("key log: DefaultBootEvent has no boot entry"))?;
    let old: u16 = f.entries[boot].main;
    let call: u16 = f.push_as(PREFIX, Kind::Sub { next: old, params: None, flow: String::new(), entry: UPDATE.to_string() })?;
    f.entries[boot].main = call;
    f.entries[boot].subs.push(call);
    Ok(main)
}

pub fn hook_opening(b: &mut Bf) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == crate::start_state::FLOW).ok_or(Error::Format("key log: no OpeningEvent flow"))?;
    let asks = |e: &Event| -> bool { matches!(&e.kind, Kind::Action { params: Some(p), .. } if p.items.iter().any(|(k, v)| k == "ChallengeName" && *v == Val::Str(crate::start_state::ANCHOR_CHALLENGE.to_string()))) };
    let mine: Vec<usize> = (0..f.events.len()).filter(|&i| !f.events[i].name.starts_with(crate::start_state::PREFIX) && asks(&f.events[i])).collect();
    let [anchor] = mine.as_slice() else {
        return Err(Error::Msg(format!("key log: expected one Deku Tree quest request in the opening, found {}", mine.len())));
    };
    let mut at: usize = *anchor;
    let mut seen: usize = 0;
    while let Kind::Action { next, .. } = &f.events[at].kind {
        let n: usize = usize::from(*next);
        if *next == NONE || n >= f.events.len() || !f.events[n].name.starts_with(crate::start_state::PREFIX) || seen > f.events.len() {
            break;
        }
        at = n;
        seen += 1;
    }
    let Kind::Action { next: old, .. } = f.events[at].kind else {
        return Err(Error::Format("key log: the opening hook point is not an action"));
    };
    let call: u16 = f.push_as(PREFIX, Kind::Sub { next: old, params: None, flow: BOOT_FLOW.to_string(), entry: INTRO.to_string() })?;
    if let Kind::Action { next, .. } = &mut f.events[at].kind {
        *next = call;
    }
    for e in f.entries.iter_mut() {
        if !e.subs.contains(&call) {
            e.subs.push(call);
        }
    }
    Ok(())
}

pub fn stage_flows(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path, log: &Log) -> Res<()> {
    crate::story_skip::stage_late(rf, late, work, BOOT_FLOW, |b| add_update(b, &log.cards).map(|_| ()))?;
    if has_check(&log.cards) {
        crate::story_skip::stage_late(rf, late, work, GET_FLOW, |b| add_get_check(b, &log.cards).map(|_| ()))?;
    }
    if log.cards.iter().any(moves) {
        let (flow, entry, before): (&str, &str, &str) = BOSS_WARP;
        crate::story_skip::stage_late(rf, late, work, flow, |b| add_hook(b, flow, entry, before).map(|_| ()))?;
        let entries: BS<String> = arrival_entries(&rf.read_byml(crate::progressive::SETTING_TABLE)?)?;
        crate::story_skip::stage_late(rf, late, work, ARRIVE_FLOW, |b| add_arrivals(b, &entries, &visits::flags(&log.cards)).map(|_| ()))?;
    }
    if !log.stones.is_empty() {
        crate::story_skip::stage_late(rf, late, work, rumors::STONE_FLOW, |b| rumors::patch(b, &log.cards, &log.stones))?;
    }
    crate::story_skip::stage_late(rf, late, work, crate::start_state::FLOW, hook_opening)?;
    Ok(())
}

pub fn stage_npcs(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path, log: &Log) -> Res<()> {
    for flow in log.npcs.iter().map(|l| l.flow).collect::<BS<&str>>() {
        crate::story_skip::stage_late(rf, late, work, flow, |b| rumors::patch_npc(b, flow, &log.cards, &log.npcs))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::boss_souls::{Mode, MODES};
    use crate::medal_gate::Goal;
    use crate::slice::silver;
    use crate::triforce::Hunt;

    const HUNT: Hunt = Hunt { count: 30, goal: 20, ganon: true, key: false, bridge: None, lacs: None };

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn souls(m: Mode) -> Vec<Card> {
        cards(&Plan { souls: m, ..Plan::default() }).unwrap()
    }

    fn everything() -> Vec<Card> {
        cards(&Plan { souls: Mode::All, enemy_souls: crate::enemy_souls::Mode::Regional, lacs: Some(Goal::TriforceLacs(12)), bridge: Some(Goal::Medallions(6)), silver: true, tcg: true, hideout_keys: true, triforce: Some((HUNT.goal, HUNT.ganon)), trials: 6, rewards: true, cows: true, cows_other: true, adult_trade_shuffle: true, shuffle_frog_songs: true, ..Plan::default() }).unwrap()
    }

    #[test]
    fn feat_every_quest_at_once_fills_56_rows() {
        let v: Vec<Card> = everything();
        let mut n: std::collections::BTreeMap<&str, usize> = Default::default();
        for c in &v {
            let id: &str = c.id.strip_prefix(OURS).unwrap();
            *n.entry(id.split('_').next().unwrap()).or_default() += 1;
        }
        assert_eq!(v.len(), 56, "{n:?}");
        assert_eq!(n["Foes"], 8, "{n:?}");
        assert_eq!(["RainbowBridge", "Trading", "Beans", "GreatFairies", "GanonTrials"].map(|q| n[q]), [1; 5], "{n:?}");
    }

    #[test]
    fn feat_each_goal_quest_is_done_with_its_own_scene_and_not_at_its_count() {
        use crate::flow_sim::{db::Db, expr, load::Mem, run::{End, Fin, Mach, Opts, Sim}, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = staged_list(&rf.read_zs(LIST).unwrap());
        let (boot, get): (Bf, Bf) = (game_flow(&mut rf, BOOT_FLOW), game_flow(&mut rf, GET_FLOW));
        let pairs: [(Goal, Goal); 4] = [
            (Goal::Medallions(6), Goal::Medallions(4)),
            (Goal::Rewards(7), Goal::Medallions(6)),
            (Goal::Medallions(1), Goal::Rewards(5)),
            (Goal::TriforceLacs(12), Goal::TriforceBridge(15)),
        ];
        for (lacs, bridge) in pairs {
            let v: Vec<Card> = cards(&Plan { lacs: Some(lacs), bridge: Some(bridge), ..Plan::default() }).unwrap();
            let mut y: Byml = Byml::parse(&raw).unwrap();
            add_flags(&mut y, &v).unwrap();
            check_flags(&y, &v).unwrap();
            let (mut b, mut g): (Bf, Bf) = (boot.clone(), get.clone());
            add_update(&mut b, &v).unwrap();
            add_get_check(&mut g, &v).unwrap();
            let mut mem: Mem = Mem::default();
            mem.flows.insert(BOOT_FLOW.to_string(), flow_of(&b, BOOT_FLOW).clone());
            mem.flows.insert(GET_FLOW.to_string(), flow_of(&g, GET_FLOW).clone());
            let mut sim: Sim = Sim::new(Db::from_list(&y).unwrap(), Box::new(mem), Opts::default());
            let need: usize = usize::from(bridge.n());
            for n in [0, need - 1, need] {
                for (crossed, played) in [(false, false), (true, false), (false, true), (true, true)] {
                    let mut st: State = State::new();
                    if bridge.is_triforce() {
                        st.v.insert(hash_name(crate::triforce::COUNTER), V::I(n as i64));
                    } else {
                        st.v.extend(bridge.flags().iter().take(n).map(|f| (hash_name(f), V::B(true))));
                    }
                    st.v.insert(hash_name("OOTRR_Visited_GanonCastle"), V::B(true));
                    st.v.insert(hash_name(crate::rainbow_bridge::PLAYED), V::B(crossed));
                    st.v.insert(hash_name(crate::medal_gate::LACS_PLAYED), V::B(played));
                    let ids: [&str; 2] = ["OOTRR_RainbowBridge", "OOTRR_LightArrows"];
                    st.v.extend(ids.map(|id| (hash_name(&flag(id)), V::E(hash_name(STEP)))));
                    for (flow, entry) in [(GET_FLOW, GET_CHECK), (BOOT_FLOW, UPDATE)] {
                        let m: Mach = sim.start(flow, entry, st.clone(), Default::default()).unwrap();
                        let fins: Vec<Fin> = sim.explore(m);
                        let [fin] = fins.as_slice() else { panic!("{entry} has {} ways", fins.len()) };
                        assert_eq!(fin.end, End::Done, "{entry}");
                        for (id, done) in ids.into_iter().zip([crossed, played]) {
                            let want: V = V::E(hash_name(if done { DONE } else { STEP }));
                            assert_eq!(sim.db.get(&fin.m.st, hash_name(&flag(id))), Some(want), "{id} {bridge:?} {n} {crossed} {entry}");
                        }
                        let card: &Card = v.iter().find(|c| c.id == ids[0]).unwrap();
                        let shown: Vec<bool> = card.gates().iter().map(|g| expr::truth(&sim.db, &fin.m.st, hash_name(g), 0).unwrap()).collect();
                        assert_eq!(shown, [true], "{bridge:?} {n} {entry}");
                        let goal: &str = if bridge.is_triforce() { "OOTRR_Pieces_Bridge_Goal_Exp" } else { "OOTRR_Tally_Bridge_Goal_Exp" };
                        assert_eq!(expr::truth(&sim.db, &fin.m.st, hash_name(goal), 0), Some(n >= need), "{bridge:?} {n} {entry}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_threshold_on_a_missing_flag_or_on_a_bool_stops_the_build() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        for (int, what) in [("Nope_Count", "no flag Nope_Count"), (ANY_FLAG, "it is not a Int")] {
            let mut v: Vec<Card> = quest_cards();
            v[0].least = vec![AtLeast::new("OOTRR_Enough_Exp", int, 2)];
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            let e: String = check_flags(&y, &v).unwrap_err().to_string();
            assert!(e.ends_with(what), "{e}");
        }
    }

    fn unruled(v: Vec<Card>) -> Vec<Card> {
        v.into_iter().filter(|c| !moves(c)).collect()
    }

    fn mixes() -> Vec<Vec<Card>> {
        MODES.map(souls).into_iter().chain([everything(), [everything(), quest_cards()].concat()]).collect()
    }

    fn quest_cards() -> Vec<Card> {
        let task = |f: &str| -> Task { Task::Counter { done: Some(f.to_string()), text: "Found: 1".to_string() } };
        let quest = |id: &str, flags: &[&str]| -> Quest {
            Quest {
                id: format!("{OURS}{id}"),
                name: id.to_string(),
                description: "Body.".to_string(),
                heading: None,
                intro: false,
                unlock: None,
                done_override: None,
                tallies: Vec::new(),
                any: Vec::new(),
                least: Vec::new(),
                objectives: flags.iter().enumerate().map(|(i, f)| Objective { id: format!("{OURS}{id}_{i}"), name: format!("Part {i}"), heading: None, tasks: vec![task(f)] }).collect(),
            }
        };
        quest::lower(&[quest("One", &[ANY_FLAG]), quest("Three", &[ANY_FLAG, crate::bool_exp::TEMPLATE, "IsGet.Item_Melody_TimeSong"])]).unwrap()
    }

    #[test]
    fn feat_each_ruled_card_has_one_formula_and_a_rule_naming_a_missing_flag_stops_the_build() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        let mut v: Vec<Card> = quest_cards();
        let mut y: Byml = base.clone();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let exps: Vec<Node> = rows(&y, "BoolExp");
        let terms = |id: &str| -> Vec<Node> { exps.iter().find(|r| hash_of(r) == Some(hash_name(&done_exp(id)))).and_then(|r| r.get("Values")).and_then(Node::as_arr).unwrap().to_vec() };
        let read = |op: u64, f: &str| -> Node { crate::bool_exp::tok(op, Some(u64::from(hash_name(f)))) };
        let and: Node = crate::bool_exp::tok(crate::bool_exp::OP_AND, None);
        let (sword, sage, song): (Node, Node, Node) = (read(0, ANY_FLAG), read(10, crate::bool_exp::TEMPLATE), read(0, "IsGet.Item_Melody_TimeSong"));
        assert_eq!(terms("OOTRR_One"), [sword.clone()]);
        assert_eq!(terms("OOTRR_Three"), [sword.clone(), sage.clone(), and.clone(), song.clone(), and]);
        assert_eq!([terms("OOTRR_Three_0"), terms("OOTRR_Three_1"), terms("OOTRR_Three_2")], [[sword], [sage], [song]]);
        v[0].done = Rule::all([(ANY_FLAG.to_string(), true), ("Nope_Done".to_string(), false)]);
        let mut y: Byml = base;
        add_flags(&mut y, &v).unwrap();
        assert!(check_flags(&y, &v).unwrap_err().to_string().ends_with("no flag Nope_Done"));
    }

    fn staged_list(raw: &[u8]) -> Vec<u8> {
        let a: Vec<u8> = crate::boss_souls::room::add_flags(raw, Mode::All).unwrap();
        let b: Vec<u8> = silver::add_flags(&a).unwrap();
        let mut y: Byml = Byml::parse(&crate::triforce::list_file(&b, HUNT).unwrap()).unwrap();
        crate::start_defaults::apply(&mut y, &crate::boss_kills::edits()).unwrap();
        crate::ap::saved::add_bools(&mut y, &crate::open_world::trade_shuffle::hand_in::flags()).unwrap();
        crate::ap::saved::add_bools(&mut y, &crate::bean_gold::flags()).unwrap();
        crate::enemy_souls::flags::add_flags_mode(&y.write().unwrap(), crate::enemy_souls::Mode::Regional, &[]).unwrap()
    }

    #[test]
    fn feat_either_ocarina_ticks_the_ocarina_task_and_a_classic_door_is_done_with_all_five() {
        use crate::door_gate::{Need, Opts};
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let mut y: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        let v: Vec<Card> = cards(&Plan { time_door: Opts { need: Need::Stones, ..Opts::default() }, ..Plan::default() }).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let db: Db = Db::from_list(&y).unwrap();
        let flags: [&str; 6] = ["Item_Ocarina_Fairy", "Item_Ocarina_Time", "Item_Melody_TimeSong", "Item_Stone_Forest", "Item_Stone_Fire", "Item_Stone_Water"];
        for bits in 0..1usize << flags.len() {
            let on: [bool; 6] = std::array::from_fn(|i| bits >> i & 1 == 1);
            let mut st: State = State::new();
            st.v.extend(flags.iter().zip(on).map(|(f, b)| (hash_name(&format!("IsGet.{f}")), V::B(b))));
            let ocarina: bool = on[0] || on[1];
            assert_eq!(expr::truth(&db, &st, hash_name("OOTRR_HasOcarina_Exp"), 0), Some(ocarina), "{on:?}");
            let done: Option<bool> = expr::truth(&db, &st, hash_name("OOTRR_Done_OOTRR_MasterSword_Exp"), 0);
            assert_eq!(done, Some(ocarina && on[2..].iter().all(|b| *b)), "{on:?}");
        }
    }

    #[test]
    fn feat_the_solved_rooms_and_not_the_counts_complete_the_silver_rupees() {
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = rf.read_zs(LIST).unwrap();
        let game: Vec<u32> = hashes(&Byml::parse(&raw).unwrap(), "Bool");
        let all: Vec<Card> = cards(&Plan { silver: true, ..Plan::default() }).unwrap();
        let v: Vec<Card> = all.into_iter().filter(|c| c.id.starts_with("OOTRR_Silver")).collect();
        let mut y: Byml = Byml::parse(&silver::add_flags(&raw).unwrap()).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let wants = |c: &Card| -> Vec<String> { c.done.as_ref().unwrap().wants.iter().map(|w| w.0.clone()).collect() };
        let solved: Vec<String> = wants(&v[0]);
        assert_eq!((v.len(), solved.len()), (7, 16));
        assert!(solved.iter().all(|f| game.contains(&hash_name(f))));
        let counts: Vec<String> = silver::rooms().unwrap().iter().map(|r| silver::count_flag(r.tag).unwrap()).collect();
        assert_eq!(v.iter().flat_map(|c| c.ints().unwrap()).collect::<BS<String>>(), counts.iter().cloned().collect::<BS<String>>());
        let db: Db = Db::from_list(&y).unwrap();
        let mut st: State = State::new();
        st.v.extend(counts.iter().map(|f| (hash_name(f), V::I(5))));
        st.v.extend(solved.iter().map(|f| (hash_name(f), V::B(false))));
        for n in 0..=solved.len() {
            if n > 0 {
                st.v.insert(hash_name(&solved[n - 1]), V::B(true));
            }
            for c in &v {
                let want: bool = wants(c).iter().all(|f| solved[..n].contains(f));
                assert_eq!(expr::truth(&db, &st, hash_name(&done_exp(&c.id)), 0), Some(want), "{} with {n} rooms", c.id);
            }
        }
    }

    #[test]
    fn feat_either_volvagia_flag_counts_and_all_nine_defeats_complete_mighty_foes() {
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = rf.read_zs(LIST).unwrap();
        let state = |f: &str, on: bool| -> (u32, V) {
            if let Some((tag, _)) = crate::boss_kills::ALL.iter().find(|(_, n)| *n == f) {
                let a: &crate::boss_shuffle::arena::Arena = crate::boss_shuffle::arena::ARENAS.iter().find(|a| a.tag == *tag).unwrap();
                return (hash_name(&format!("Step_{}", a.quest)), V::E(hash_name(a.steps[if on { 2 } else { 1 }])));
            }
            let f: &str = if f == "OOTRR_DefeatedVolvagia_Exp" { "HaveDefeatedEnemy_Enemy_DungeonBoss_Volvagia" } else { f };
            match f.strip_prefix("HaveDefeatedEnemy_") {
                Some(boss) => (hash_name(&format!("DefeatedEnemyNum.{boss}")), V::I(i64::from(on))),
                None => (hash_name(f), V::B(on)),
            }
        };
        for souls in MODES {
            let all: Vec<Card> = cards(&Plan { souls, ..Plan::default() }).unwrap();
            let v: Vec<Card> = all.into_iter().filter(|c| c.id.starts_with("OOTRR_MightyFoes")).collect();
            assert_eq!(v.len(), 10);
            let mut y: Byml = Byml::parse(&crate::boss_souls::room::add_flags(&raw, souls).unwrap()).unwrap();
            crate::start_defaults::apply(&mut y, &crate::boss_kills::edits()).unwrap();
            add_flags(&mut y, &v).unwrap();
            check_flags(&y, &v).unwrap();
            let db: Db = Db::from_list(&y).unwrap();
            let volvagia: u32 = hash_name("OOTRR_DefeatedVolvagia_Exp");
            for (enemy, dm) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut st: State = State::new();
                st.v.insert(hash_name("DefeatedEnemyNum.Enemy_DungeonBoss_Volvagia"), V::I(i64::from(enemy)));
                st.v.insert(hash_name("DefeatedEnemyNum.Dm_Enemy_DungeonBoss_Volvagia"), V::I(i64::from(dm)));
                assert_eq!(expr::truth(&db, &st, volvagia, 0), Some(enemy || dm), "{enemy} {dm}");
            }
            let wants = |c: &Card| -> Vec<String> { c.done.as_ref().unwrap().wants.iter().map(|w| w.0.clone()).collect() };
            let need: Vec<String> = wants(&v[0]);
            assert_eq!(need.len(), 9 + souls.bosses().len());
            for open in need.iter().map(Some).chain([None]) {
                let mut st: State = State::new();
                st.v.extend(need.iter().map(|f| state(f, Some(f) != open)));
                for c in &v {
                    let want: bool = open.is_none_or(|f| !wants(c).contains(f));
                    assert_eq!(expr::truth(&db, &st, hash_name(&done_exp(&c.id)), 0), Some(want), "{} without {open:?}", c.id);
                }
            }
        }
    }

    #[test]
    fn feat_all_five_token_rewards_and_every_cow_in_play_complete_their_quests() {
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        let menu: Byml = game_menu(&mut rf);
        for (cows, cows_other, n) in [(false, false, 0), (true, false, 2), (false, true, 6), (true, true, 8)] {
            let all: Vec<Card> = cards(&Plan { cows, cows_other, ..Plan::default() }).unwrap();
            let v: Vec<Card> = all.into_iter().filter(|c| c.id == "OOTRR_SkulltulasCurse" || c.id == "OOTRR_Cows").collect();
            assert_eq!(v.len(), 1 + usize::from(n > 0));
            let mut m: Byml = menu.clone();
            edit_menu(&mut m, &v).unwrap();
            let r: Node = menu_rows(&m).remove(0);
            assert_eq!(r.get(SHOWS_FALSE), Some(&Node::Bool(true)));
            assert_eq!(r.get("NextActionContent").and_then(Node::as_arr).map(|a| a.len()), Some(5));
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            check_flags(&y, &v).unwrap();
            let db: Db = Db::from_list(&y).unwrap();
            let rewards: [&str; 5] = crate::skull_dad::REWARDS.map(|r| r.1);
            for open in rewards.iter().map(Some).chain([None]) {
                let mut st: State = State::new();
                st.v.extend(rewards.iter().map(|f| (hash_name(f), V::B(Some(f) != open))));
                assert_eq!(expr::truth(&db, &st, hash_name(&done_exp("OOTRR_SkulltulasCurse")), 0), Some(open.is_none()), "{open:?}");
            }
            for count in (0..=n).filter(|_| n > 0) {
                let mut st: State = State::new();
                st.v.insert(hash_name("OOTRR_Tally_Cows"), V::I(count));
                assert_eq!(expr::truth(&db, &st, hash_name(&done_exp("OOTRR_Cows")), 0), Some(count == n), "{count} of {n}");
            }
        }
    }

    #[test]
    fn feat_the_game_has_every_minigame_flag_and_each_open_game_keeps_its_region_and_the_quest_open() {
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        const INGO: &str = "Get_Epona_IsAfter_AfterWonGambleRace_Exp";
        const FROGS: &str = "OOTRR_Tally_MinigamesFrogs_Goal_Exp";
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        let state = |f: &str, on: bool| -> (u32, V) {
            match f {
                INGO => (hash_name("Step_Get_Epona"), V::E(hash_name(if on { "Complete" } else { "AfterWonGambleRace" }))),
                FROGS => (hash_name("OOTRR_Tally_MinigamesFrogs"), V::I(if on { 2 } else { 1 })),
                _ => (hash_name(f), V::B(on)),
            }
        };
        for (skip_epona_race, n) in [(false, 24), (true, 23)] {
            let all: Vec<Card> = cards(&Plan { rewards: true, skip_epona_race, ..Plan::default() }).unwrap();
            let v: Vec<Card> = all.into_iter().filter(|c| c.id.starts_with("OOTRR_Minigames")).collect();
            assert_eq!(v.len(), 6);
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            check_flags(&y, &v).unwrap();
            let db: Db = Db::from_list(&y).unwrap();
            let wants = |c: &Card| -> Vec<String> { c.done.as_ref().unwrap().wants.iter().map(|w| w.0.clone()).collect() };
            let need: Vec<String> = wants(&v[0]);
            assert_eq!(need.iter().collect::<BS<&String>>().len(), n);
            let bools: Vec<u32> = hashes(&base, "Bool");
            let counted: Vec<&String> = v[0].tallies.iter().flat_map(|t| &t.flags).collect();
            assert!(need.iter().filter(|f| *f != FROGS).chain(counted).all(|f| f == INGO || bools.contains(&hash_name(f))));
            for open in need.iter().map(Some).chain([None]) {
                let mut st: State = State::new();
                st.v.extend(need.iter().map(|f| state(f, Some(f) != open)));
                for c in &v {
                    let want: bool = open.is_none_or(|f| !wants(c).contains(f));
                    assert_eq!(expr::truth(&db, &st, hash_name(&done_exp(&c.id)), 0), Some(want), "{} without {open:?}", c.id);
                }
            }
        }
    }

    #[test]
    fn without_npc_rewards_the_minigames_add_no_row_flag_or_text() {
        let made = |rewards: bool| -> Vec<Card> { cards(&Plan { rewards, ..Plan::default() }).unwrap() };
        let (off, on): (Vec<Card>, Vec<Card>) = (made(false), made(true));
        let ours: Vec<Card> = on.iter().filter(|c| c.id.starts_with("OOTRR_Minigames")).cloned().collect();
        let files = |v: &[Card]| -> Vec<String> { v.iter().flat_map(|c| [row_id(&c.id), text_file(&c.id)]).collect() };
        assert_eq!((ours.len(), on.len()), (6, off.len() + 6));
        assert!(files(&ours).iter().all(|f| !files(&off).contains(f)));
        let shared: BS<u32> = added_hashes(&ours).into_iter().filter(|h| added_hashes(&off).contains(h)).collect();
        assert_eq!(shared, BS::from([hash_name(card::ALWAYS)]));
    }

    #[test]
    fn feat_an_item_handed_in_and_gone_stays_discovered_and_all_ten_hand_ins_complete_trading() {
        use crate::flow_sim::{run::Sim, state::{State, V}};
        use crate::open_world::trade_shuffle::hand_in::flags;
        let Some(mut rf) = real() else { return };
        let mut y: Byml = rf.read_byml(LIST).unwrap();
        let all: Vec<Card> = cards(&Plan { adult_trade_shuffle: true, ..Plan::default() }).unwrap();
        let v: Vec<Card> = all.into_iter().filter(|c| c.id.starts_with("OOTRR_Trading")).collect();
        assert_eq!(v.len(), 1);
        let mut bare: Byml = y.clone();
        add_flags(&mut bare, &v).unwrap();
        assert!(check_flags(&bare, &v).is_err());
        crate::ap::saved::add_bools(&mut y, &flags()).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let bools: Vec<Node> = rows(&y, "Bool");
        assert!(flags().iter().all(|f| bools.contains(&crate::ap::saved::row(f))));
        let given: Vec<String> = flags();
        let held: Vec<String> = given.iter().map(|f| f.replace("OOTRR_TradeGiven_", "IsGet.Item_")).collect();
        let mut sims: Vec<Sim> = counting(&mut rf, &y, &v);
        for (has, gave) in [(0, 0), (1, 0), (0, 1), (4, 2), (10, 0), (10, 9), (0, 10), (10, 10)] {
            let mut st: State = State::new();
            st.v.extend(held.iter().take(has).chain(given.iter().take(gave)).map(|f| (hash_name(f), V::B(true))));
            let want: [(&str, i64); 2] = [("OOTRR_Tally_TradeFound", has.max(gave) as i64), ("OOTRR_Tally_TradeGiven", gave as i64)];
            check_counts(&mut sims, "OOTRR_Trading", &st, &want, gave == 10);
        }
        for f in held.iter().chain(&given) {
            let mut st: State = State::new();
            st.v.insert(hash_name(f), V::B(true));
            check_counts(&mut sims, "OOTRR_Trading", &st, &[("OOTRR_Tally_TradeFound", 1), ("OOTRR_Tally_TradeGiven", i64::from(given.contains(f)))], false);
        }
    }

    fn counting(rf: &mut Romfs, y: &Byml, v: &[Card]) -> Vec<crate::flow_sim::run::Sim> {
        use crate::flow_sim::{db::Db, load::Mem, run::{Opts, Sim}};
        let (mut boot, mut get): (Bf, Bf) = (game_flow(rf, BOOT_FLOW), game_flow(rf, GET_FLOW));
        add_update(&mut boot, v).unwrap();
        add_get_check(&mut get, v).unwrap();
        [(boot, BOOT_FLOW), (get, GET_FLOW)]
            .into_iter()
            .map(|(b, flow)| {
                let mut mem: Mem = Mem::default();
                mem.flows.insert(flow.to_string(), flow_of(&b, flow).clone());
                Sim::new(Db::from_list(y).unwrap(), Box::new(mem), Opts::default())
            })
            .collect()
    }

    fn check_counts(sims: &mut [crate::flow_sim::run::Sim], id: &str, st: &crate::flow_sim::state::State, want: &[(&str, i64)], done: bool) {
        use crate::flow_sim::{run::{End, Fin, Mach}, state::{State, V}};
        let step: u32 = hash_name(&flag(id));
        for (sim, (flow, entry)) in sims.iter_mut().zip([(BOOT_FLOW, UPDATE), (GET_FLOW, GET_CHECK)]) {
            let mut now: State = st.clone();
            now.v.insert(step, V::E(hash_name(STEP)));
            let m: Mach = sim.start(flow, entry, now, Default::default()).unwrap();
            let fins: Vec<Fin> = sim.explore(m);
            let [fin] = fins.as_slice() else { panic!("{entry} has {} ways", fins.len()) };
            assert_eq!(fin.end, End::Done, "{entry}");
            for (int, n) in want {
                assert_eq!(sim.db.int(&fin.m.st, hash_name(int)), Some(*n), "{int} {entry}");
            }
            assert_eq!(sim.db.get(&fin.m.st, step), Some(V::E(hash_name(if done { DONE } else { STEP }))), "{id} {want:?} {entry}");
        }
    }

    #[test]
    fn feat_six_blessings_complete_great_fairies_and_the_trials_wait_for_the_barriers_of_the_game() {
        use crate::flow_sim::{run::Sim, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let mut y: Byml = rf.read_byml(LIST).unwrap();
        let all: Vec<Card> = cards(&Plan { trials: 4, ..Plan::default() }).unwrap();
        let v: Vec<Card> = all.into_iter().filter(|c| c.id == "OOTRR_GreatFairies" || c.id == "OOTRR_GanonTrials").collect();
        assert_eq!(v.len(), 2);
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let mut sims: Vec<Sim> = counting(&mut rf, &y, &v);
        for n in 0..=6 {
            for clear in [false, true] {
                let mut st: State = State::new();
                st.v.extend(v.iter().flat_map(|c| c.tallies[0].flags.iter().take(n)).map(|f| (hash_name(f), V::B(true))));
                st.v.insert(hash_name("InsideGanonCastle_IsAllBarrierClear"), V::B(clear));
                st.v.insert(hash_name("OOTRR_Visited_InsideGanonCastle"), V::B(true));
                check_counts(&mut sims, "OOTRR_GreatFairies", &st, &[("OOTRR_Tally_Fairies", n as i64)], n == 6);
                check_counts(&mut sims, "OOTRR_GanonTrials", &st, &[("OOTRR_Tally_Trials", n as i64)], clear);
            }
        }
    }

    #[test]
    fn feat_beans_is_done_with_ten_planted_and_ten_bugged_whatever_was_purchased() {
        use crate::bean_gold::flags;
        use crate::flow_sim::{run::Sim, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let mut y: Byml = rf.read_byml(LIST).unwrap();
        let v: Vec<Card> = cards(&Plan::default()).unwrap().into_iter().filter(|c| c.id.starts_with("OOTRR_Beans")).collect();
        assert_eq!(v.len(), 1);
        let mut bare: Byml = y.clone();
        add_flags(&mut bare, &v).unwrap();
        assert!(check_flags(&bare, &v).is_err());
        crate::ap::saved::add_bools(&mut y, &flags()).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let [planted, bugged] = v[0].tallies.as_slice() else { panic!("{} tallies", v[0].tallies.len()) };
        let mut sims: Vec<Sim> = counting(&mut rf, &y, &v);
        for (bought, plants, bugs) in [(0, 0, 0), (3, 2, 1), (10, 10, 0), (10, 0, 10), (10, 10, 9), (10, 9, 10), (9, 10, 10), (0, 10, 10), (10, 10, 10)] {
            let mut st: State = State::new();
            st.v.insert(hash_name("Get_MagicBeans"), V::I(bought));
            st.v.extend(planted.flags.iter().take(plants).chain(bugged.flags.iter().take(bugs)).map(|f| (hash_name(f), V::B(true))));
            let want: [(&str, i64); 3] = [("Get_MagicBeans", bought), ("OOTRR_Tally_BeansPlanted", plants as i64), ("OOTRR_Tally_BeansBugged", bugs as i64)];
            check_counts(&mut sims, "OOTRR_Beans", &st, &want, plants == 10 && bugs == 10);
        }
    }

    #[test]
    fn feat_each_setting_the_quests_read_changes_the_cards() {
        use crate::settings::{Settings, Value};
        type Sets = Vec<(&'static str, Value)>;
        let on = |k: &'static str| -> (&'static str, Value) { (k, Value::Bool(true)) };
        let pick = |k: &'static str, v: &str| -> (&'static str, Value) { (k, Value::s(v)) };
        let num = |k: &'static str, n: i64| -> (&'static str, Value) { (k, Value::Int(n)) };
        let made = |sets: &Sets| -> Vec<Card> {
            let (mut all, mut world): (Settings, Settings) = (Settings::default(), Settings::default());
            for (k, v) in sets {
                all.set(k, v.clone()).unwrap();
                if *k != "shuffle_hideoutkeys" {
                    world.set(k, v.clone()).unwrap();
                }
            }
            let p: crate::slice::support::Plan = crate::slice::support::plan(&world).unwrap_or_else(|e| panic!("{sets:?}: {e}"));
            cards(&chosen(&all, &p, BM::new(), p.silver).unwrap()).unwrap()
        };
        let lacs = |v: &str| -> (&'static str, Value) { pick("shuffle_ganon_bosskey", v) };
        let hunt: Sets = vec![on("triforce_hunt"), num("triforce_count_per_world", 30), num("triforce_goal_per_world", 20)];
        let rows: Vec<(Sets, (&'static str, Value))> = vec![
            (vec![], pick("shuffle_boss_souls", "dungeons")),
            (vec![], lacs("lacs_medallions")),
            (vec![lacs("lacs_medallions")], num("lacs_medallions", 3)),
            (vec![lacs(crate::lacs_key::VALUE)], num("lacs_rewards", 3)),
            (vec![], pick("bridge", "medallions")),
            (vec![pick("bridge", "medallions")], num("bridge_medallions", 3)),
            (vec![pick("bridge", "dungeons")], num("bridge_rewards", 3)),
            (vec![], on("shuffle_silver_rupees")),
            (vec![], pick("shuffle_treasure_reward", crate::slice::treasure::KEYS)),
            (vec![], pick("shuffle_hideoutkeys", "keysanity")),
            (vec![pick("shuffle_hideoutkeys", "keysanity")], pick("gerudo_fortress", "fast")),
            (vec![], on("triforce_hunt")),
            (hunt.clone(), num("triforce_goal_per_world", 10)),
            (hunt, on("triforce_hunt_ganon")),
            (vec![], num("trials", 3)),
            (vec![], on("skip_ganon_trials")),
            (vec![], pick("door_of_time_condition", "open")),
            (vec![pick("door_of_time_condition", "open")], on("shuffle_master_sword")),
            (vec![], pick("shuffle_rewards", "off")),
            (vec![], ("skip_epona_race", Value::Bool(false))),
            (vec![], on("shuffle_cows")),
            (vec![], on("adult_trade_shuffle")),
            (vec![], on("skip_mask_quest")),
            (vec![], on("shuffle_frog_songs")),
            (vec![], on("free_scarecrow")),
            (vec![], on("shuffle_enemy_souls")),
            (vec![on("shuffle_enemy_souls")], pick("enemy_souls_mode", "regional")),
        ];
        let mut same: Vec<&str> = Vec::new();
        for (base, set) in rows {
            let name: &str = set.0;
            if made(&base) == made(&[base.clone(), vec![set]].concat()) {
                same.push(name);
            }
        }
        assert!(same.is_empty(), "no quest changes with {same:?}");
    }

    const UNLOCKS: [(&str, &[&str]); 9] = [
        ("MaskQuest", &["IsGet.Item_ZeldaLetter", "Market_HappyMaskShop_FirstTalk"]),
        ("BigPoes", &["Market_Child_Firsttime_GotoAdult"]),
        ("ZoraFrogs", &["OOTRR_Visited_ZoraRiver"]),
        ("GanonTrials", &["OOTRR_Visited_InsideGanonCastle"]),
        ("MasterSword", &["OOTRR_Visited_TimeTemple"]),
        ("RainbowBridge", &["OOTRR_Visited_GanonCastle"]),
        ("SkulltulasCurse", &["GatheringTokenGold_FirstTalk"]),
        ("Trading", &["IsGet.Item_PocketCucco", "IsGet.Item_ClaimCheck", "OOTRR_TradeGiven_PocketCucco"]),
        ("Beans", &["Get_MagicBeans", "IsPlantedMagicBean_SmallFarm.176409868210268833", "OOTRR_BeanGold_ZoraRiver", "Gimmick_MagicBeanSoil_KokiriForest", "Gimmick_MagicBeanSoil_ZoraRiver02"]),
    ];

    #[test]
    fn feat_only_ten_quests_hide_and_each_shows_with_its_first_visit_talk_or_find() {
        use crate::flow_sim::{run::{End, Fin, Mach, Sim}, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let v: Vec<Card> = everything();
        let mut y: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let hidden: BS<&str> = v.iter().filter(|c| c.unlock.is_some()).map(|c| c.id.strip_prefix(OURS).unwrap()).collect();
        let mut want_hidden: BS<&str> = UNLOCKS.iter().map(|u| u.0).collect();
        want_hidden.insert("Cows");
        assert_eq!(hidden, want_hidden);
        let mut sims: Vec<Sim> = counting(&mut rf, &y, &v);
        for (sim, (flow, entry)) in sims.iter_mut().zip([(BOOT_FLOW, UPDATE), (GET_FLOW, GET_CHECK)]) {
            let mut run = |st: State| -> (State, BS<&str>) {
                let m: Mach = sim.start(flow, entry, st, Default::default()).unwrap();
                let fins: Vec<Fin> = sim.explore(m);
                let [fin] = fins.as_slice() else { panic!("{entry} has {} ways", fins.len()) };
                assert_eq!(fin.end, End::Done, "{entry}");
                let shown: BS<&str> = hidden.iter().filter(|id| sim.db.get(&fin.m.st, hash_name(&flag(&format!("{OURS}{id}")))) != Some(V::E(hash_name(READY)))).copied().collect();
                (fin.m.st.clone(), shown)
            };
            assert_eq!(run(State::new()).1, BS::new(), "{entry}: a fresh save");
            for (id, name) in UNLOCKS.iter().flat_map(|(id, finds)| finds.iter().map(move |f| (*id, *f))) {
                let mut st: State = State::new();
                let one: V = if hashes(&y, "Int").contains(&hash_name(name)) { V::I(1) } else { V::B(true) };
                st.v.insert(hash_name(name), one);
                let (after, shown): (State, BS<&str>) = run(st);
                assert_eq!(shown, BS::from([id]), "{name} {entry}");
                assert_eq!(run(after.clone()).0.v, after.v, "{name} {entry}: a second run changes nothing");
            }
            for only in ["IsGet.Item_Melody_EponaSong", "IsGet.Item_Ocarina_Fairy", "IsGet.Item_Ocarina_Time"] {
                let mut st: State = State::new();
                st.v.insert(hash_name(only), V::B(true));
                assert_eq!(run(st).1, BS::new(), "{only} alone must not unlock Cows ({entry})");
            }
            for ocarina in ["IsGet.Item_Ocarina_Fairy", "IsGet.Item_Ocarina_Time"] {
                let mut st: State = State::new();
                st.v.insert(hash_name("IsGet.Item_Melody_EponaSong"), V::B(true));
                st.v.insert(hash_name(ocarina), V::B(true));
                assert_eq!(run(st).1, BS::from(["Cows"]), "{ocarina} + Epona's Song unlocks Cows ({entry})");
            }
        }
    }

    #[test]
    fn bug_a_child_row_is_never_marked_as_a_single_row_so_it_stays_indented() {
        let Some(mut rf) = real() else { return };
        let mut y: Byml = game_menu(&mut rf);
        let v: Vec<Card> = everything();
        edit_menu(&mut y, &v).unwrap();
        let on = |r: &Node, k: &str| -> bool { r.get(k) == Some(&Node::Bool(true)) };
        for (r, c) in menu_rows(&y).iter().zip(&v) {
            assert_eq!(on(r, "IsChildChallenge"), c.kind == Ck::Child, "{}", c.id);
            assert_eq!(on(r, "IsSingleChallenge"), c.kind == Ck::Single, "{}", c.id);
        }
    }

    #[test]
    fn feat_a_card_done_while_hidden_goes_straight_to_complete() {
        use crate::flow_sim::{run::{Fin, Mach, Sim}, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let v: Vec<Card> = everything();
        let mut y: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        add_flags(&mut y, &v).unwrap();
        let mut sims: Vec<Sim> = counting(&mut rf, &y, &v);
        let c: &Card = v.iter().find(|c| c.id == "OOTRR_Trading").unwrap();
        let mut st: State = State::new();
        st.v.extend(crate::open_world::trade_shuffle::hand_in::flags().iter().map(|f| (hash_name(f), V::B(true))));
        for (sim, (flow, entry)) in sims.iter_mut().zip([(BOOT_FLOW, UPDATE), (GET_FLOW, GET_CHECK)]) {
            let m: Mach = sim.start(flow, entry, st.clone(), Default::default()).unwrap();
            let fins: Vec<Fin> = sim.explore(m);
            assert_eq!(sim.db.get(&fins[0].m.st, hash_name(&flag(&c.id))), Some(V::E(hash_name(DONE))), "{entry}");
        }
    }

    #[test]
    fn an_unlock_that_reads_a_missing_flag_or_a_number_stops_the_build() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        for (name, what) in [("OOTRR_Nothing", "no flag"), ("Get_MagicBeans", "not a Bool")] {
            let mut v: Vec<Card> = quest_cards();
            v[0].unlock = Some(name.to_string());
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            let e: String = check_flags(&y, &v).unwrap_err().to_string();
            assert!(e.contains(what) && e.contains(name), "{e}");
        }
    }

    #[test]
    fn feat_the_salesman_adds_one_to_the_purchases_with_each_bean() {
        let Some(mut rf) = real() else { return };
        let b: Bf = game_flow(&mut rf, "SimpleShop");
        let adds: Vec<&Cont> = b.flows.iter().flat_map(|f| &f.events).filter_map(|e| match &e.kind {
            Kind::Action { params: Some(p), .. } if p.get("GameDataName") == Some(&Val::Str("Get_MagicBeans".to_string())) => Some(p),
            _ => None,
        }).collect();
        let [add] = adds.as_slice() else { panic!("{} writes", adds.len()) };
        assert_eq!(add.get("Value"), Some(&Val::Int(1)));
    }

    #[test]
    fn without_the_trade_shuffle_trading_adds_no_row_flag_or_text() {
        let made = |adult_trade_shuffle: bool| -> Vec<Card> { cards(&Plan { adult_trade_shuffle, ..Plan::default() }).unwrap() };
        let (off, on): (Vec<Card>, Vec<Card>) = (made(false), made(true));
        let ours: Vec<Card> = on.iter().filter(|c| c.id.starts_with("OOTRR_Trading")).cloned().collect();
        let files = |v: &[Card]| -> Vec<String> { v.iter().flat_map(|c| [row_id(&c.id), text_file(&c.id)]).collect() };
        assert_eq!((ours.len(), on.len()), (1, off.len() + 1));
        assert!(files(&ours).iter().all(|f| !files(&off).contains(f)));
        let shared: Vec<u32> = added_hashes(&ours).into_iter().filter(|h| added_hashes(&off).contains(h)).collect();
        assert_eq!(shared, [hash_name(card::ALWAYS)]);
        assert!(off.iter().flat_map(Card::gates).all(|g| !g.contains("Trade")));
    }

    #[test]
    fn feat_the_side_quests_read_the_steps_and_points_of_the_game() {
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        const MASKS: &str = "Step_SubEvent_MaskSalesman";
        const SCARECROW: &str = "Step_SubEvent_GetScarecrow";
        let Some(mut rf) = real() else { return };
        let mut y: Byml = rf.read_byml(LIST).unwrap();
        let ids: [&str; 4] = ["OOTRR_MaskQuest", "OOTRR_BigPoes", "OOTRR_ZoraFrogs", "OOTRR_ScarecrowsSong"];
        let all: Vec<Card> = cards(&Plan { shuffle_frog_songs: true, ..Plan::default() }).unwrap();
        let v: Vec<Card> = all.into_iter().filter(|c| ids.contains(&c.id.as_str())).collect();
        assert_eq!(v.iter().map(|c| c.id.as_str()).collect::<Vec<&str>>(), ids);
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let db: Db = Db::from_list(&y).unwrap();
        let enums: Vec<Node> = rows(&y, "Enum");
        let steps = |f: &str| -> Vec<String> {
            let r: &Node = enums.iter().find(|r| hash_of(r) == Some(hash_name(f))).unwrap();
            r.get("RawValues").and_then(Node::as_arr).unwrap().iter().filter_map(|s| s.as_str().map(str::to_string)).collect()
        };
        let is = |st: &State, f: &str| -> bool { expr::truth(&db, st, hash_name(f), 0).unwrap() };
        for (step, exp, first) in [
            (MASKS, "SubEvent_MaskSalesman_IsAfter_Step02_Exp", "UntilRentMaskOfSkull"),
            (MASKS, "SubEvent_MaskSalesman_IsAfter_Step04_Exp", "UntilRentMaskOfSpooky"),
            (MASKS, "SubEvent_MaskSalesman_IsAfter_Step06_Exp", "UntilRentMaskOfBunny"),
            (MASKS, "SubEvent_MaskSalesman_IsAfter_Step08_Exp", "Complete"),
            (SCARECROW, "SubEvent_GetScarecrow_IsAfter_PlayScarecrowSong_Exp", "IntoTheFuture"),
            (SCARECROW, "SubEvent_GetScarecrow_IsCompleted_Exp", "Complete"),
        ] {
            let names: Vec<String> = steps(step);
            let from: usize = names.iter().position(|s| s == first).unwrap();
            for (i, s) in names.iter().enumerate() {
                let mut st: State = State::new();
                st.v.insert(hash_name(step), V::E(hash_name(s)));
                assert_eq!(is(&st, exp), i >= from, "{exp} at {s}");
            }
        }
        let done = |st: &State, id: &str| -> bool { is(st, &done_exp(id)) };
        for (masks, want) in [("Complete", true), ("Step08", false)] {
            let mut st: State = State::new();
            st.v.insert(hash_name(MASKS), V::E(hash_name(masks)));
            assert_eq!(done(&st, ids[0]), want, "{masks}");
        }
        for (points, want) in [(0, false), (900, false), (999, false), (1000, true), (1100, true)] {
            let mut st: State = State::new();
            st.v.insert(hash_name("GhostShop_CouponNum"), V::I(points));
            assert_eq!(done(&st, ids[1]), want, "{points}");
        }
        let songs: Vec<String> = v[2].gates();
        for open in songs.iter().map(Some).chain([None]) {
            let mut st: State = State::new();
            st.v.extend(songs.iter().map(|f| (hash_name(f), V::B(Some(f) != open))));
            assert_eq!(done(&st, ids[2]), open.is_none(), "{open:?}");
        }
        for (s, want) in [("IntoTheFuture", false), (DONE, true)] {
            let mut st: State = State::new();
            st.v.insert(hash_name(SCARECROW), V::E(hash_name(s)));
            assert_eq!(done(&st, ids[3]), want, "Scarecrow at {s}");
        }
    }

    #[test]
    fn a_side_quest_that_is_not_shown_adds_no_row_flag_or_text() {
        let on: Plan = Plan { shuffle_frog_songs: true, ..Plan::default() };
        let all: Vec<Card> = cards(&on).unwrap();
        let files = |v: &[Card]| -> Vec<String> { v.iter().flat_map(|c| [row_id(&c.id), text_file(&c.id)]).collect() };
        for (p, id) in [
            (Plan { skip_mask_quest: true, ..on.clone() }, "OOTRR_MaskQuest"),
            (Plan { shuffle_frog_songs: false, ..on.clone() }, "OOTRR_ZoraFrogs"),
            (Plan { free_scarecrow: true, ..on }, "OOTRR_ScarecrowsSong"),
        ] {
            let off: Vec<Card> = cards(&p).unwrap();
            let ours: Vec<Card> = all.iter().filter(|c| c.id == id).cloned().collect();
            assert_eq!((ours.len(), all.len()), (1, off.len() + 1), "{id}");
            assert!(files(&ours).iter().all(|f| !files(&off).contains(f)), "{id}");
            let shared: Vec<u32> = added_hashes(&ours).into_iter().filter(|h| *h != hash_name(card::ALWAYS) && added_hashes(&off).contains(h)).collect();
            assert!(shared.is_empty(), "{id}");
            assert!(off.iter().flat_map(Card::gates).all(|g| g == card::ALWAYS || !ours[0].gates().contains(&g)), "{id}");
        }
    }

    #[test]
    fn feat_the_side_quests_follow_the_settings_of_the_seed() {
        use crate::settings::{Settings, Value};
        use crate::slice::generate::{generate_data, GenOpts, Generated};
        let d: Data = Data::load().unwrap();
        let shown = |set: &[(&str, bool)]| -> Vec<String> {
            let mut s: Settings = Settings::default();
            for (k, v) in set {
                s.set(k, Value::Bool(*v)).unwrap();
            }
            let g: Generated = generate_data(&d, &s, "side", &GenOpts::default()).unwrap();
            let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
            let ids: [&str; 4] = ["OOTRR_MaskQuest", "OOTRR_BigPoes", "OOTRR_ZoraFrogs", "OOTRR_ScarecrowsSong"];
            log(&d, &g.seed_file, &p).unwrap().cards.into_iter().map(|c| c.id).filter(|id| ids.contains(&id.as_str())).collect()
        };
        assert_eq!(shown(&[]), ["OOTRR_MaskQuest", "OOTRR_BigPoes", "OOTRR_ScarecrowsSong"]);
        let turned: [(&str, bool); 3] = [("skip_mask_quest", true), ("shuffle_frog_songs", true), ("free_scarecrow", true)];
        assert_eq!(shown(&turned), ["OOTRR_BigPoes", "OOTRR_ZoraFrogs"]);
    }

    #[test]
    fn feat_foes_follows_the_enemy_souls_settings_of_the_seed() {
        use crate::enemy_souls::{MODE_ENEMIES, MODE_REGIONAL, MODE_SETTING, SETTING};
        use crate::settings::{Settings, Value};
        use crate::slice::generate::{generate_data, GenOpts, Generated};
        let d: Data = Data::load().unwrap();
        for (on, mode, n) in [(false, MODE_REGIONAL, 0), (true, MODE_ENEMIES, 1), (true, MODE_REGIONAL, 8)] {
            let mut s: Settings = Settings::default();
            s.set(crate::qol::NAVI, Value::s("everywhere")).unwrap();
            s.set(SETTING, Value::Bool(on)).unwrap();
            s.set(MODE_SETTING, Value::s(mode)).unwrap();
            let g: Generated = generate_data(&d, &s, "foes", &GenOpts::default()).unwrap();
            let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
            let v: Vec<Card> = log(&d, &g.seed_file, &p).unwrap().cards;
            assert_eq!(v.iter().filter(|c| c.id.starts_with("OOTRR_Foes")).count(), n, "{on} {mode}");
        }
    }

    #[test]
    fn feat_foes_reads_the_staged_souls_and_is_done_only_with_all_of_them() {
        use crate::enemy_souls::{flags::stage_mode, Mode as Foes};
        use crate::flow_sim::{db::Db, expr, state::{State, V}};
        let Some(mut rf) = real() else { return };
        for (mode, missing) in [(Foes::Enemies, "Ootrr_EnemySoul_Anubis"), (Foes::Regional, "Ootrr_EnemySoul_Region_Kokiri")] {
            let all: Vec<Card> = cards(&Plan { enemy_souls: mode, ..Plan::default() }).unwrap();
            let v: Vec<Card> = all.into_iter().filter(|c| c.id.starts_with("OOTRR_Foes")).collect();
            let log: Log = Log { cards: v.clone(), ..Log::default() };
            let e: String = stage(&mut rf, &mut Vec::new(), &log).unwrap_err().to_string();
            assert!(e.contains(missing), "{mode:?}: {e}");
            let mut more: Vec<Out> = Vec::new();
            stage_mode(&mut rf, &mut more, mode, &[]).unwrap();
            stage(&mut rf, &mut more, &log).unwrap();
            let o: &Out = more.iter().find(|o| o.path == LIST).unwrap();
            let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            check_flags(&y, &v).unwrap();
            let db: Db = Db::from_list(&y).unwrap();
            let done = |st: &State, c: &Card| -> Option<bool> { expr::truth(&db, st, hash_name(&done_exp(&c.id)), 0) };
            if mode == Foes::Enemies {
                for n in 0..=43 {
                    let mut st: State = State::new();
                    st.v.insert(hash_name("OOTRR_Tally_Foes"), V::I(n));
                    assert_eq!(done(&st, &v[0]), Some(n == 43), "{n}");
                }
                continue;
            }
            let wants = |c: &Card| -> Vec<String> { c.done.as_ref().unwrap().wants.iter().map(|w| w.0.clone()).collect() };
            let need: Vec<String> = wants(&v[0]);
            assert_eq!(need.len(), 32);
            for open in need.iter().map(Some).chain([None]) {
                let mut st: State = State::new();
                st.v.extend(need.iter().map(|f| (hash_name(f), V::B(Some(f) != open))));
                for c in &v {
                    assert_eq!(done(&st, c), Some(open.is_none_or(|f| !wants(c).contains(f))), "{} without {open:?}", c.id);
                }
            }
        }
    }

    #[test]
    fn a_formula_that_reads_a_missing_flag_or_a_number_stops_the_build() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        for (flag, what) in [("Nope_Bool", "no flag Nope_Bool"), ("PlayerStatus.MaxLife", "it is not a Bool")] {
            let mut v: Vec<Card> = quest_cards();
            v[0].any = vec![AnyOf::new("OOTRR_Two_Exp", &[ANY_FLAG, flag])];
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            let e: String = check_flags(&y, &v).unwrap_err().to_string();
            assert!(e.contains(flag) && e.ends_with(what), "{e}");
        }
    }

    fn quiet(r: &Node) -> Vec<bool> {
        r.get("Steps").and_then(Node::as_arr).unwrap_or(&[]).iter().map(|s| s.get(QUIET) == Some(&Node::Bool(true))).collect()
    }

    fn rows(y: &Byml, table: &str) -> Vec<Node> {
        y.root.get("Data").and_then(|d| d.get(table)).and_then(Node::as_arr).unwrap().to_vec()
    }

    fn hashes(y: &Byml, table: &str) -> Vec<u32> {
        rows(y, table).iter().filter_map(hash_of).collect()
    }

    fn game_menu(rf: &mut Romfs) -> Byml {
        let raw: Vec<u8> = rf.read_zs(MENU_PACK).unwrap();
        let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
        Byml::parse(&sarc::get(&es, MENU_FILE).unwrap().data).unwrap()
    }

    fn menu_rows(y: &Byml) -> Vec<Node> {
        y.root.get("ChallengeMenuParamArray").and_then(Node::as_arr).unwrap().to_vec()
    }

    const PROGRESS: &str = "EventExecuteProgressChallengeStep";
    const SET_STEP: &str = "OneShotChallengeSetStep";

    fn child(a: &mut Ainb, from: usize, to: usize) {
        let b: u32 = a.pool.add(EXECUTE);
        a.params[from].add_plug(CHILD, 0, crate::ainb::Plug { a: to as u32, b, extra: Vec::new() }).unwrap();
    }

    fn popup_graph() -> Ainb {
        use crate::ainb::tests::{node, synth};
        let mut a: Ainb = synth();
        let [idle, event, show, progress, set]: [usize; 5] = [IDLE_ACTION, SHOW_EVENT, SHOW_ACTION, PROGRESS, SET_STEP].map(|n| node(&mut a, n, 0, &[]));
        child(&mut a, event, show);
        child(&mut a, progress, set);
        assert!(idle < event);
        a
    }

    fn runs(a: &Ainb, name: &str) -> Vec<String> {
        a.params[only_node(a, name).unwrap()].group(CHILD).iter().map(|p| a.el_name(p.a as usize).to_string()).collect()
    }

    #[test]
    fn bug_the_game_quest_pop_up_event_runs_nothing_and_the_steps_still_run() {
        let old: Ainb = popup_graph();
        let mut a: Ainb = old.clone();
        assert_eq!(runs(&a, SHOW_EVENT), [SHOW_ACTION]);
        assert_eq!(silence_progress_ui(&mut a).unwrap(), 1);
        assert_eq!(runs(&a, SHOW_EVENT), [IDLE_ACTION]);
        let (event, step): (usize, usize) = (only_node(&a, SHOW_EVENT).unwrap(), only_node(&a, PROGRESS).unwrap());
        assert_eq!(a.params[step], old.params[step]);
        let once: Ainb = a.clone();
        assert_eq!(silence_progress_ui(&mut a).unwrap(), 0);
        assert_eq!(a, once, "a second patch changes nothing");
        a.params[event] = old.params[event].clone();
        assert_eq!(a, old, "only the link of the pop-up event moves");
    }

    #[test]
    fn a_challenge_graph_without_the_pop_up_nodes_or_their_link_stops_the_build() {
        use crate::ainb::tests::{node, synth};
        assert!(silence_progress_ui(&mut synth()).is_err());
        let mut twice: Ainb = popup_graph();
        node(&mut twice, IDLE_ACTION, 0, &[]);
        assert!(silence_progress_ui(&mut twice).is_err());
        let mut bare: Ainb = popup_graph();
        let event: usize = only_node(&bare, SHOW_EVENT).unwrap();
        bare.params[event].remove_plug(CHILD, 0).unwrap();
        assert!(silence_progress_ui(&mut bare).is_err());
        let mut other: Ainb = popup_graph();
        let set: usize = only_node(&other, SET_STEP).unwrap();
        other.params[event].plugs[0].a = set as u32;
        assert!(silence_progress_ui(&mut other).is_err());
    }

    #[test]
    fn bug_every_build_stages_the_challenge_actor_with_its_quest_pop_up_off() {
        let Some(mut rf) = real() else { return };
        let old: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(CHALLENGE_ACTOR_PACK).unwrap()).unwrap();
        let was: Ainb = Ainb::parse(&sarc::get(&old, CHALLENGE_ACTOR_EVENT).unwrap().data).unwrap();
        assert_eq!(runs(&was, SHOW_EVENT), [SHOW_ACTION]);
        let mut more: Vec<Out> = Vec::new();
        stage(&mut rf, &mut more, &Log { cards: quest_cards(), ..Log::default() }).unwrap();
        let o: &Out = more.iter().find(|o| o.path == CHALLENGE_ACTOR_PACK).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
        assert_eq!((o.old, o.new), (raw.len(), raw.len()), "the pack does not grow");
        let new: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
        assert_eq!(new.len(), old.len());
        for (x, y) in old.iter().zip(&new) {
            assert_eq!(x.name, y.name);
            assert_eq!(x.data == y.data, x.name != CHALLENGE_ACTOR_EVENT, "{}", x.name);
        }
        let data: &[u8] = &sarc::get(&new, CHALLENGE_ACTOR_EVENT).unwrap().data;
        let mut a: Ainb = Ainb::parse(data).unwrap();
        assert_eq!(a.write().unwrap(), data);
        assert_eq!(runs(&a, SHOW_EVENT), [IDLE_ACTION]);
        let event: usize = only_node(&a, SHOW_EVENT).unwrap();
        a.params[event] = was.params[event].clone();
        assert_eq!(a, was, "only the link of the pop-up event moves");
        let first: Vec<u8> = raw.clone();
        stage_quiet_popups(&mut rf, &mut more).unwrap();
        let again: Vec<&Out> = more.iter().filter(|o| o.path == CHALLENGE_ACTOR_PACK).collect();
        assert_eq!(again.len(), 1);
        assert_eq!(rf.zs.decompress(&again[0].z).unwrap(), first, "a second patch changes nothing");
        assert!(crate::required::list(&Data::load().unwrap()).iter().any(|p| p == CHALLENGE_ACTOR_PACK));
    }

    #[test]
    fn bug_only_the_steps_with_their_own_text_change_the_adventure_log() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(TABLE).unwrap();
        let before: usize = base.root.as_arr().unwrap().len();
        for v in mixes() {
            let mut y: Byml = base.clone();
            edit_table(&mut y, &v).unwrap();
            assert!(quiet_steps(&mut y).unwrap() > 100);
            let rows: &[Node] = y.root.as_arr().unwrap();
            assert_eq!(rows.len(), before + v.len());
            for r in &rows[..before] {
                let q: Vec<bool> = quiet(r);
                assert!(!q.is_empty() && q.iter().all(|b| *b), "{} still changes the log: {q:?}", id_of(r));
            }
            for (r, c) in rows[before..].iter().zip(&v) {
                let names: Vec<&str> = r.get("Steps").and_then(Node::as_arr).unwrap().iter().filter_map(|s| s.get("Name").and_then(Node::as_str)).collect();
                let want: (Vec<&str>, Vec<bool>) = if c.intro { (vec![READY, START, STEP], vec![true, false, false]) } else { (vec![READY, STEP], vec![true, false]) };
                assert_eq!((names.clone(), quiet(r)), want, "{}: a quiet step shows the text of the step before it", c.id);
                let texts: BS<String> = c.labels().into_iter().map(|(l, _)| l).collect();
                for s in &names[1..] {
                    assert!(texts.contains(*s) && texts.contains(&format!("{s}_NextAction")), "{} has no text for {s}", c.id);
                }
            }
            assert_eq!(quiet_steps(&mut y).unwrap(), 0);
        }
        let kinds: Vec<Ck> = mixes().concat().iter().map(|c| c.kind).collect();
        assert!(kinds.contains(&Ck::Header) && kinds.contains(&Ck::Single));
    }

    #[test]
    fn the_quest_rows_follow_the_cards_and_only_child_and_hidden_cards_stay_out_of_the_adventure_log() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(TABLE).unwrap();
        for v in mixes() {
            let mut y: Byml = base.clone();
            assert_eq!(edit_table(&mut y, &v).unwrap(), v.len());
            let ours: Vec<&Node> = y.root.as_arr().unwrap().iter().filter(|r| id_of(r).starts_with(&format!("Work/Challenge/{OURS}"))).collect();
            assert_eq!(ours.iter().map(|r| id_of(r).to_string()).collect::<Vec<String>>(), v.iter().map(|c| row_id(&c.id)).collect::<Vec<String>>());
            for (r, c) in ours.iter().zip(&v) {
                assert_eq!(r.get("IsListAdventureLog"), (c.kind == Ck::Child || c.unlock.is_some()).then_some(&Node::Bool(false)), "{}", c.id);
            }
            assert!(edit_table(&mut y, &v).is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn the_game_menu_never_has_more_than_five_lines_and_has_the_count_flags() {
        let Some(mut rf) = real() else { return };
        let most: usize = menu_rows(&game_menu(&mut rf)).iter().filter_map(|r| r.get("NextActionContent").and_then(Node::as_arr)).map(|a| a.len()).max().unwrap();
        assert_eq!(most, card::BOX_SLOTS);
        let raw: Vec<u8> = rf.read_zs(LIST).unwrap();
        let game: Vec<u32> = hashes(&Byml::parse(&raw).unwrap(), "Int");
        let built: Vec<u32> = hashes(&Byml::parse(&silver::add_flags(&raw).unwrap()).unwrap(), "Int");
        for r in silver::rooms().unwrap() {
            let f: String = silver::count_flag(r.tag).unwrap();
            assert_eq!(game.contains(&hash_name(&f)), !silver::is_saved(r.tag), "{f}");
            assert!(built.contains(&hash_name(&f)), "the build has no flag {f}");
        }
    }

    #[test]
    fn the_game_has_the_field_key_count_flag() {
        let Some(mut rf) = real() else { return };
        let l: FlagList = crate::flags_build::load(&mut rf).unwrap();
        let f: &str = "DungeonInfo.FinalBattleField.SmallKeyNum";
        assert!(l.by_hash(u64::from(hash_name(f))).is_some(), "the game has no flag {f}");
    }

    #[test]
    fn every_menu_row_is_a_card_with_its_lines_in_order_and_no_game_row_is_left() {
        let Some(mut rf) = real() else { return };
        let base: Byml = game_menu(&mut rf);
        for v in mixes() {
            let mut y: Byml = base.clone();
            assert_eq!(edit_menu(&mut y, &v).unwrap(), v.len());
            let rows: Vec<Node> = menu_rows(&y);
            assert_eq!(rows.iter().map(panel_name).collect::<Vec<&str>>(), v.iter().map(|c| c.id.as_str()).collect::<Vec<&str>>());
            for (r, c) in rows.iter().zip(&v) {
                let kind: (Option<&Node>, Option<&Node>) = (r.get("IsSingleChallenge"), r.get("IsChildChallenge"));
                let yes: Node = Node::Bool(true);
                match c.kind {
                    Ck::Single => assert_eq!(kind.0, Some(&yes), "{}", c.id),
                    Ck::Header => assert_eq!(kind, (None, None), "{}", c.id),
                    Ck::Child => assert_eq!(kind.1, Some(&yes), "{}", c.id),
                }
                let mut gates: Vec<Node> = c.slots().into_iter().map(|s| Node::Str(s.gate)).collect();
                let left: bool = c.lines.iter().any(|l| matches!(l, card::Line::Left { .. }));
                if left {
                    gates.resize(card::BOX_SLOTS, Node::Str(card::ALWAYS.to_string()));
                }
                let shown: bool = !gates.is_empty();
                assert_eq!(r.get("NextActionContent"), shown.then_some(&Node::Arr(gates)), "{}", c.id);
                assert_eq!(r.get("UseNextActionContentStep"), shown.then_some(&Node::Arr(vec![Node::Str(STEP.to_string())])), "{}", c.id);
                assert_eq!(r.get("IsDisplayGameDataFalse"), left.then_some(&yes), "{}", c.id);
            }
        }
    }

    #[test]
    fn feat_a_card_with_a_left_line_has_the_polarity_field_five_gates_and_every_gate_in_the_flag_list() {
        let Some(mut rf) = real() else { return };
        let mut c: Card = souls(Mode::Off)[0].clone();
        c.kind = Ck::Single;
        c.lines = vec![card::Line::Shown("Found: 1".to_string()), card::Line::Left { done: ANY_FLAG.to_string(), text: "Find the sword".to_string() }];
        c.check().unwrap();
        let v: Vec<Card> = vec![c];
        let mut y: Byml = game_menu(&mut rf);
        edit_menu(&mut y, &v).unwrap();
        let back: Byml = Byml::parse(&y.write().unwrap()).unwrap();
        let r: Node = menu_rows(&back).remove(0);
        let want: Vec<Node> = [card::NEVER, ANY_FLAG, card::ALWAYS, card::ALWAYS, card::ALWAYS].iter().map(|g| Node::Str(g.to_string())).collect();
        assert_eq!(r.get("NextActionContent"), Some(&Node::Arr(want)));
        assert_eq!(r.get("IsDisplayGameDataFalse"), Some(&Node::Bool(true)));
        let mut list: Byml = rf.read_byml(LIST).unwrap();
        assert!(check_flags(&list, &v).unwrap_err().to_string().contains(card::NEVER));
        add_flags(&mut list, &v).unwrap();
        check_flags(&list, &v).unwrap();
        for g in [card::NEVER, card::ALWAYS] {
            assert!(added_hashes(&v).contains(&hash_name(g)) && hashes(&list, "BoolExp").contains(&hash_name(g)), "{g}");
        }
    }

    #[test]
    fn every_flag_a_card_reads_is_in_the_staged_list_and_a_missing_one_stops_the_build() {
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = rf.read_zs(LIST).unwrap();
        let v: Vec<Card> = everything();
        let mut y: Byml = Byml::parse(&staged_list(&raw)).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let mut gate: Card = v[0].clone();
        gate.lines = vec![card::Line::Either { flag: "Nope_Flag".to_string(), yes: "a".to_string(), no: "b".to_string() }];
        let mut count: Card = v[0].clone();
        count.lines = vec![card::Line::Shown(card::number_tag("Nope_Count").unwrap())];
        for (c, name) in [(gate, "Nope_Flag"), (count, "Nope_Count")] {
            assert!(check_flags(&y, &[c]).unwrap_err().to_string().contains(name), "{name}");
        }
        let mut plain: Byml = Byml::parse(&raw).unwrap();
        add_flags(&mut plain, &v).unwrap();
        let e: String = check_flags(&plain, &v).unwrap_err().to_string();
        for name in [crate::triforce::COUNTER, "Ootrr_Silver_Fire_Count", "Ootrr_BossSoul_Gohma"] {
            assert!(e.contains(name), "{name}: {e}");
        }
    }

    #[test]
    fn bug_every_shown_card_starts_past_ready_and_a_hidden_one_on_it() {
        let Some(mut rf) = real() else { return };
        let base: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        for v in mixes() {
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            let enums: Vec<Node> = rows(&y, "Enum");
            for (r, c) in enums[enums.len() - v.len()..].iter().zip(&v) {
                let start: &str = match (c.intro, &c.unlock) {
                    (_, Some(_)) => READY,
                    (true, None) => START,
                    (false, None) => STEP,
                };
                assert_eq!(r.get("DefaultValue"), Some(&Node::U32(hash_name(start))), "{}", c.id);
                assert_eq!(r.get("ResetTypeValue"), Some(&Node::I32(8)), "{} takes its default on each save load", c.id);
            }
            assert_eq!(v.iter().filter(|c| c.intro).count(), 1, "the menu opens on the one card whose step changes last");
        }
    }

    #[test]
    fn the_added_hashes_are_the_new_step_flags_and_formulas_and_each_step_flag_is_unsaved() {
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = staged_list(&rf.read_zs(LIST).unwrap());
        let base: Byml = Byml::parse(&raw).unwrap();
        let listed = |y: &Byml| -> Vec<u32> { ["Enum", "Int", "Bool", "BoolExp"].iter().flat_map(|t| hashes(y, t)).collect() };
        let old: BS<u32> = listed(&base).into_iter().collect();
        for v in mixes() {
            let mut y: Byml = base.clone();
            let n: usize = add_flags(&mut y, &v).unwrap();
            let new: Vec<u32> = listed(&y).into_iter().filter(|h| !old.contains(h)).collect();
            assert_eq!(new, added_hashes(&v));
            assert_eq!(new.len(), n);
            assert_eq!(new.iter().collect::<BS<&u32>>().len(), n);
            let enums: Vec<Node> = rows(&y, "Enum");
            for (r, c) in enums[enums.len() - v.len()..].iter().zip(&v) {
                let steps: Vec<&str> = if c.intro { vec!["NotReady", "Ready", "Opening", "Tracking", "Complete"] } else { vec!["NotReady", "Ready", "Tracking", "Complete"] };
                assert_eq!(r.get("RawValues"), Some(&Node::Arr(steps.iter().map(|s| Node::Str(s.to_string())).collect())));
                assert_eq!(r.get("Values"), Some(&Node::Arr(steps.iter().map(|s| Node::U64(hash_name(s) as u64)).collect())));
                assert_eq!(r.get("SaveFileIndex"), Some(&Node::I32(-1)));
            }
            assert!(add_flags(&mut y, &v).is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn feat_a_triforce_hunt_build_has_the_piece_counter_before_its_card_reads_it() {
        let order: Vec<&str> = crate::slice::stages::STAGES.iter().map(|s| s.0).collect();
        let at = |n: &str| -> usize { order.iter().position(|x| *x == n).unwrap() };
        for before in ["boss souls", "silver rupee rooms", "triforce hunt", "start defaults", "bean patch flags"] {
            assert!(at(before) < at("threads of time keys"), "{before}");
        }
        let Some(mut rf) = real() else { return };
        let time_door: crate::door_gate::Opts = crate::door_gate::Opts { open: true, ..Default::default() };
        let v: Vec<Card> = cards(&Plan { triforce: Some((HUNT.goal, HUNT.ganon)), trials: 6, time_door, ..Plan::default() }).unwrap();
        let log: Log = Log { cards: v, ..Log::default() };
        let mut bare: Vec<Out> = Vec::new();
        assert!(stage(&mut rf, &mut bare, &log).unwrap_err().to_string().contains(crate::triforce::COUNTER));
        let mut more: Vec<Out> = Vec::new();
        crate::triforce::stage(&mut rf, HUNT, std::path::Path::new("no staged folder"), &mut more).unwrap();
        crate::start_defaults::stage(&mut rf, &mut more, &crate::boss_kills::edits()).unwrap();
        crate::bean_gold::stage_flags(&mut rf, &mut more).unwrap();
        stage(&mut rf, &mut more, &log).unwrap();
        for lang in crate::hints::languages(&rf).unwrap() {
            let o: &Out = more.iter().find(|o| o.path == lang).unwrap();
            let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            for c in &log.cards {
                let m: Msbt = msbt::parse(&sarc::get(&es, &text_file(&c.id)).unwrap().data).unwrap();
                for (k, s) in c.labels() {
                    assert_eq!(msbt::to_markup(&m.text(&k).unwrap()), s, "{lang} {} {k}", c.id);
                }
            }
        }
    }

    fn opening() -> Bf {
        let actor = |n: &str, acts: &[&str]| crate::bfevfl::Actor {
            name: n.to_string(),
            sub: String::new(),
            arg: String::new(),
            actions: acts.iter().map(|s| s.to_string()).collect(),
            queries: Vec::new(),
            params: Some(Cont { items: vec![("EventMemberCreateMethod".to_string(), Val::Int(0))] }),
            ep: 0xFFFF,
            cut: 1,
        };
        let plain = |n: &str, next: u16| Event { name: n.to_string(), kind: Kind::Action { next, actor: 0, act: 0, params: None } };
        let anchor: Event = Event {
            name: "E1".to_string(),
            kind: Kind::Action {
                next: 2,
                actor: 1,
                act: 0,
                params: Some(Cont {
                    items: vec![
                        ("ChallengeName".to_string(), Val::Str(crate::start_state::ANCHOR_CHALLENGE.to_string())),
                        ("StepName".to_string(), Val::Str(crate::start_state::ANCHOR_STEP.to_string())),
                    ],
                }),
            },
        };
        let f: Flow = Flow {
            name: crate::start_state::FLOW.to_string(),
            actors: vec![actor("EventSystemActor", &["EventWait"]), actor("ChallengeSystemActor", &["EventExecuteProgressChallengeStep"])],
            events: vec![plain("E0", 1), anchor, plain("E2", NONE), plain(crate::start_state::TAIL, NONE)],
            entries: vec![Entry { name: "Opening_Introduction".to_string(), subs: Vec::new(), vars: Vec::new(), main: 0, pad: 0 }],
        };
        Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: crate::start_state::FLOW.to_string(), flows: vec![f], tls: Vec::new() }
    }

    #[test]
    fn the_opening_hook_goes_after_the_state_writes_and_before_the_map_change() {
        let mut b: Bf = opening();
        let ops: crate::start_state::Ops = crate::start_state::Ops {
            flags: vec![("HavePlayedEvent.Dm_Kokiri_0045".to_string(), true)],
            strs: vec![("PlayerStatus.EquipWeapon".to_string(), "Weapon_Sword_Master".to_string())],
            warp: Some(("Market_Adult".to_string(), "LightPrelude".to_string())),
            ..crate::start_state::Ops::default()
        };
        crate::start_state::patch(&mut b.flows[0], &ops).unwrap();
        hook_opening(&mut b).unwrap();
        let f: &Flow = &b.flows[0];
        let only = |v: Vec<usize>, what: &str| -> usize {
            assert_eq!(v.len(), 1, "{what}: {v:?}");
            v[0]
        };
        let sub: usize = only((0..f.events.len()).filter(|&i| matches!(&f.events[i].kind, Kind::Sub { entry, .. } if entry == INTRO)).collect(), "sub");
        let change: usize = only((0..f.events.len()).filter(|&i| f.events[i].name.starts_with(crate::start_state::WARP_PREFIX)).collect(), "change");
        let before: usize = only((0..f.events.len()).filter(|&i| f.events[i].kind.nexts() == vec![sub as u16]).collect(), "before");
        assert!(f.events[before].name.starts_with(crate::start_state::PREFIX), "{}", f.events[before].name);
        assert_eq!(f.events[sub].kind.nexts(), vec![change as u16]);
        assert_eq!(f.events[change].kind.nexts(), vec![3]);
        assert_eq!(f.events[3].name, crate::start_state::TAIL);
        let into: Vec<usize> = (0..f.events.len()).filter(|&i| f.events[i].kind.nexts() == vec![change as u16]).collect();
        assert_eq!(into, vec![sub]);
    }

    #[test]
    fn the_menu_table_always_gets_at_least_twice_its_load_room() {
        for now in [3036, 4564, 4784] {
            assert_eq!(menu_entry(14992, 4564, now), 29984, "{now}");
        }
        let big: u32 = menu_entry(14992, 4564, 4564 + 40000);
        assert!(u64::from(big) >= 14992 + 40000 + PARSE_ROOM && big % 32 == 0, "{big}");
    }

    #[test]
    fn feat_every_menu_raises_its_size_entry_and_another_pack_does_not() {
        let Some(mut rf) = real() else { return };
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let vanilla: u32 = t.get(MENU_FILE).unwrap();
        assert!(!souls(Mode::Off).is_empty(), "the default build has a quest");
        for v in MODES.map(souls).into_iter().chain([everything()]) {
            let mut more: Vec<Out> = Vec::new();
            stage_menu(&mut rf, &mut more, &v).unwrap();
            let mut tt: Rst = rsizetable::load(&mut rf).unwrap();
            assert!(grow_menu(&mut rf, &mut tt, &more[0]).unwrap(), "{} cards", v.len());
            let n: u32 = tt.get(MENU_FILE).unwrap();
            assert!(n >= 2 * vanilla, "{} cards {n}", v.len());
        }
        let other: Out = Out { path: "Pack/Other.pack.zs".to_string(), z: Vec::new(), old: 0, new: 0 };
        assert!(!grow_menu(&mut rf, &mut t, &other).unwrap());
        assert_eq!(t.get(MENU_FILE), Some(vanilla));
    }

    type Ask = (String, String, u32);

    fn ask_at(f: &Flow, at: u16) -> Option<(Ask, u16)> {
        let Kind::Action { next, params: Some(p), .. } = &f.events.get(usize::from(at))?.kind else { return None };
        match (p.get("ChallengeName"), p.get("StepName"), p.get("IsIgnoreChallengeProgressUI")) {
            (Some(Val::Str(q)), Some(Val::Str(s)), Some(Val::Bool(ui))) => Some(((q.clone(), s.clone(), *ui), *next)),
            _ => None,
        }
    }

    fn rule_at(f: &Flow, at: u16) -> Option<(String, u16, u16)> {
        let Kind::Switch { actor, query, cases, params: Some(p) } = &f.events.get(usize::from(at))?.kind else { return None };
        if f.actors[usize::from(*actor)].queries[usize::from(*query)] != "EventQueryIsGameDataBoolExp" {
            return None;
        }
        let Some(Val::Str(name)) = p.get("GameDataName") else { panic!("a rule switch with no name") };
        let to = |val: u32| -> u16 { cases.iter().find(|c| c.val == val).unwrap().ev };
        assert_eq!(cases.len(), 2, "{name}");
        Some((name.clone(), to(TRUE), to(FALSE)))
    }

    fn step_at(f: &Flow, at: u16) -> Option<(String, String, u16, u16)> {
        let Kind::Switch { actor, query, cases, params: Some(p) } = &f.events.get(usize::from(at))?.kind else { return None };
        if f.actors[usize::from(*actor)].queries[usize::from(*query)] != "EventQueryIsGameDataEnum" {
            return None;
        }
        let (Some(Val::Str(name)), Some(Val::Str(step)), Some(Val::Int(-1))) = (p.get("GameDataName"), p.get("Value"), p.get("Index")) else { panic!("a step switch in another shape") };
        let to = |val: u32| -> u16 { cases.iter().find(|c| c.val == val).unwrap().ev };
        Some((name.clone(), step.clone(), to(TRUE), to(FALSE)))
    }

    fn first_steps(v: &[Card]) -> BM<String, String> {
        v.iter().map(|c| (flag(&c.id), c.first_step().to_string())).collect()
    }

    fn done_names<'a>(v: impl IntoIterator<Item = &'a Card>) -> BS<String> {
        v.into_iter().map(|c| done_exp(&c.id)).collect()
    }

    fn unlock_names(v: &[Card]) -> BS<String> {
        v.iter().filter_map(|c| c.unlock.clone()).collect()
    }

    fn play(f: &Flow, entry: &str, done: &BS<String>, steps: &mut BM<String, String>) -> (Vec<Ask>, Vec<String>) {
        let mut asks: Vec<Ask> = Vec::new();
        let mut rules: Vec<String> = Vec::new();
        let mut at: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
        while at != NONE {
            if let Some((ask, next)) = ask_at(f, at) {
                assert_eq!(f.events[usize::from(at)].kind.params().and_then(|p| p.get("IsIgnoreCompletedChallenge")), Some(&Val::Bool(1)), "{ask:?}");
                assert!(steps.insert(flag(&ask.0), ask.1.clone()).is_some(), "{ask:?}");
                asks.push(ask);
                at = next;
            } else if let Some((name, step, yes, no)) = step_at(f, at) {
                at = if steps[&name] == step { yes } else { no };
            } else if let Some((name, yes, no)) = rule_at(f, at) {
                at = if done.contains(&name) { yes } else { no };
                rules.extend(name.starts_with("OOTRR_Done_").then_some(name));
            } else {
                at = match &f.events[usize::from(at)].kind {
                    Kind::Action { next, .. } => *next,
                    Kind::Switch { cases, params, .. } => {
                        let on: bool = matches!(params.as_ref().and_then(|p| p.get("GameDataName")), Some(Val::Str(n)) if done.contains(n));
                        cases.iter().find(|c| c.val == if on { TRUE } else { FALSE }).unwrap().ev
                    }
                    k => panic!("{entry} has {k:?}"),
                };
            }
        }
        (asks, rules)
    }

    #[test]
    fn bug_an_update_asks_only_for_a_newly_done_card_and_moves_keys_on_once() {
        let Some(mut rf) = real() else { return };
        let raw: Vec<u8> = rf.read_zs(&format!("Event/EventFlow/{BOOT_FLOW}.bfevfl.zs")).unwrap();
        for v in mixes() {
            let mut b: Bf = Bf::parse(&raw).unwrap();
            add_update(&mut b, &v).unwrap();
            let marked: Vec<&Card> = ruled(&v).map(|(c, _)| c).collect();
            let rules: Vec<String> = marked.iter().map(|c| done_exp(&c.id)).collect();
            let ask = |c: &Card| -> Ask { (c.id.clone(), DONE.to_string(), 1) };
            let keys: Ask = ("OOTRR_Keys".to_string(), STEP.to_string(), 1);
            let track = |c: &Card| -> Ask { (c.id.clone(), STEP.to_string(), 1) };
            let (none, done): (BS<String>, BS<String>) = (unlock_names(&v), done_names(marked.iter().copied()));
            let all: BS<String> = &none | &done;
            for entry in [INTRO, UPDATE] {
                let f: &Flow = flow_of(&b, BOOT_FLOW);
                let mut steps: BM<String, String> = first_steps(&v);
                let shown: Vec<String> = marked.iter().filter(|c| c.unlock.is_none()).map(|c| done_exp(&c.id)).collect();
                assert_eq!(play(f, entry, &BS::new(), &mut steps), (vec![keys.clone()], shown.clone()), "{entry}: the first load moves only Keys");
                assert_eq!(play(f, entry, &BS::new(), &mut steps), (Vec::new(), shown.clone()), "{entry}: a hidden card asks nothing");
                assert_eq!(play(f, entry, &(&done - &shown.into_iter().collect()), &mut steps).0, Vec::new(), "{entry}: a hidden card stays hidden when it is done");
                let opened: Vec<Ask> = v.iter().filter(|c| c.unlock.is_some()).map(track).collect();
                assert_eq!(play(f, entry, &none, &mut steps), (opened, rules.clone()), "{entry}: each unlocked card shows once");
                assert_eq!(play(f, entry, &none, &mut steps), (Vec::new(), rules.clone()), "{entry}: an open card asks nothing");
                if let Some(c) = marked.first() {
                    let one: BS<String> = &none | &done_names([*c]);
                    assert_eq!(play(f, entry, &one, &mut steps).0, [ask(c)], "{entry}");
                    assert_eq!(steps[&flag(&c.id)], DONE);
                    assert!(play(f, entry, &one, &mut steps).0.is_empty(), "{entry}: a done card asks nothing");
                }
                let rest: Vec<Ask> = marked.iter().skip(1).map(|c| ask(c)).collect();
                assert_eq!(play(f, entry, &all, &mut steps).0, rest, "{entry}");
                assert!(play(f, entry, &all, &mut steps).0.is_empty(), "{entry}: all cards done asks nothing");
                let load: Vec<Ask> = v.iter().filter(|c| moves(c)).map(|c| if c.done.is_some() { ask(c) } else { track(c) }).chain([keys.clone()]).collect();
                assert_eq!(play(f, entry, &all, &mut first_steps(&v)).0, load, "{entry}: Keys moves last");
            }
            let f: &Flow = b.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap();
            let switches: usize = (0..f.events.len()).filter(|i| rule_at(f, *i as u16).is_some_and(|r| r.0.starts_with("OOTRR_Done_"))).count();
            assert_eq!(switches, 2 * ruled(&v).count(), "one switch for each ruled card in each entry");
            assert!(add_update(&mut b, &v).is_err(), "a second patch is refused");
        }
    }

    fn game_flow(rf: &mut Romfs, name: &str) -> Bf {
        Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{name}.bfevfl.zs")).unwrap()).unwrap()
    }

    fn flow_of<'a>(b: &'a Bf, name: &str) -> &'a Flow {
        b.flows.iter().find(|f| f.name == name).unwrap()
    }

    fn check_calls(f: &Flow) -> Vec<u16> {
        (0..f.events.len()).filter(|&i| matches!(&f.events[i].kind, Kind::Sub { entry, .. } if entry == GET_CHECK)).map(|i| i as u16).collect()
    }

    fn many(n: usize) -> Vec<Card> {
        let base: Card = quest_cards().remove(0);
        (0..n).map(|i| Card { id: format!("OOTRR_Many_{i}"), ..base.clone() }).collect()
    }

    #[test]
    fn feat_the_get_check_has_one_switch_for_each_ruled_card_and_every_window_ends_in_it() {
        let Some(mut rf) = real() else { return };
        let old: Bf = game_flow(&mut rf, GET_FLOW);
        for v in [quest_cards(), [everything(), quest_cards()].concat(), many(100)] {
            let mut b: Bf = old.clone();
            let n: usize = add_get_check(&mut b, &v).unwrap();
            let f: &Flow = flow_of(&b, GET_FLOW);
            let marked: Vec<&Card> = ruled(&v).map(|(c, _)| c).collect();
            let rules: Vec<String> = marked.iter().map(|c| done_exp(&c.id)).collect();
            let ask = |c: &Card| -> Ask { (c.id.clone(), DONE.to_string(), 0) };
            let open: BS<String> = unlock_names(&v);
            let (one, all): (BS<String>, BS<String>) = (&open | &done_names([marked[0]]), &open | &done_names(marked.iter().copied()));
            let mut steps: BM<String, String> = first_steps(&v);
            assert!(play(f, GET_CHECK, &BS::new(), &mut steps).0.is_empty(), "a hidden card asks nothing");
            let opened: Vec<Ask> = v.iter().filter(|c| c.unlock.is_some()).map(|c| (c.id.clone(), STEP.to_string(), 1)).collect();
            assert_eq!(play(f, GET_CHECK, &open, &mut steps), (opened, rules.clone()), "each unlocked card shows once and quietly");
            assert_eq!(play(f, GET_CHECK, &open, &mut steps), (Vec::new(), rules), "an open card asks nothing");
            assert_eq!(play(f, GET_CHECK, &one, &mut steps).0, [ask(marked[0])]);
            assert!(play(f, GET_CHECK, &one, &mut steps).0.is_empty(), "a done card asks nothing");
            assert_eq!(play(f, GET_CHECK, &all, &mut steps).0, marked.iter().skip(1).map(|c| ask(c)).collect::<Vec<Ask>>());
            assert!(play(f, GET_CHECK, &all, &mut steps).0.is_empty(), "all cards done asks nothing");
            let calls: Vec<u16> = check_calls(f);
            assert_eq!(calls.len(), n);
            for e in f.entries.iter().filter(|e| e.name.starts_with(WINDOW_PREFIX)) {
                let ends: Vec<u16> = f.reach([e.main]).into_iter().filter(|&i| f.events[usize::from(i)].kind.nexts().contains(&NONE)).collect();
                assert!(!ends.is_empty(), "{}", e.name);
                assert!(ends.iter().all(|i| calls.contains(i) && e.subs.contains(i)), "{}: {ends:?}", e.name);
            }
            let was: usize = flow_of(&old, GET_FLOW).events.len();
            let recount: usize = tallies(&v).map(|t| 1 + 2 * t.flags.len()).sum();
            assert_eq!(f.events.len(), was + 3 * (ruled(&v).count() + open.len()) + recount + n);
            assert!(f.events.len() < 1000, "{} events", f.events.len());
            b.write_checked().unwrap();
            let once: Bf = b.clone();
            assert_eq!(add_get_check(&mut b, &v).unwrap(), 0);
            assert_eq!(b, once, "a second patch adds nothing");
        }
        let mut b: Bf = old.clone();
        assert_eq!(add_get_check(&mut b, &unruled(everything())).unwrap(), 0);
        assert_eq!(b, old, "no rule adds nothing");
    }

    #[test]
    fn feat_the_boss_warp_runs_the_get_check_once_before_its_question() {
        let Some(mut rf) = real() else { return };
        let (flow, entry, before): (&str, &str, &str) = BOSS_WARP;
        let index: u16 = 22;
        let old: Bf = game_flow(&mut rf, flow);
        let was: &Flow = flow_of(&old, flow);
        assert_eq!(was.events[usize::from(index)].name, before);
        let main = |f: &Flow| -> u16 { f.entries.iter().find(|e| e.name == entry).unwrap().main };
        let into = |f: &Flow, to: u16| -> BS<u16> { (0..f.events.len()).filter(|&i| f.events[i].kind.nexts().contains(&to)).map(|i| i as u16).collect() };
        assert_eq!((main(was), into(was, index)), (index, BS::new()), "only {entry} leads to the hook");
        let mut b: Bf = old.clone();
        assert!(add_hook(&mut b, flow, entry, before).unwrap());
        let f: &Flow = flow_of(&b, flow);
        let calls: Vec<u16> = check_calls(f);
        let [call] = calls.as_slice() else { panic!("{calls:?}") };
        assert_eq!(f.events[usize::from(*call)].kind, Kind::Sub { next: index, params: None, flow: GET_FLOW.to_string(), entry: GET_CHECK.to_string() });
        assert_eq!((main(f), into(f, index)), (*call, BS::from([*call])));
        for (e, o) in f.entries.iter().zip(&was.entries) {
            let mut subs: Vec<u16> = o.subs.clone();
            subs.extend((e.name == entry).then_some(*call));
            assert_eq!(e.subs, subs, "{}", e.name);
        }
        assert_eq!(f.events.len(), was.events.len() + 1);
        b.write_checked().unwrap();
        let once: Bf = b.clone();
        assert!(!add_hook(&mut b, flow, entry, before).unwrap());
        assert_eq!(b, once, "a second patch adds nothing");
        assert!(add_hook(&mut old.clone(), flow, entry, "Nope").unwrap_err().to_string().contains("Nope"));
    }

    #[test]
    fn bug_every_map_arrival_runs_the_quest_update_before_its_own_events() {
        let Some(mut rf) = real() else { return };
        let entries: BS<String> = arrival_entries(&rf.read_byml(crate::progressive::SETTING_TABLE).unwrap()).unwrap();
        for name in [ARRIVE_ENTRY, "Dm_SY_BancChangeArrive_HyruleCastle_01", "Dm_SY_BancChangeArrive_KokiriForest_01"] {
            assert!(entries.contains(name), "{name}");
        }
        let old: Bf = game_flow(&mut rf, ARRIVE_FLOW);
        let mut b: Bf = old.clone();
        let seen: Vec<String> = visits::flags(&everything());
        assert_eq!(seen, ["OOTRR_Visited_TimeTemple", "OOTRR_Visited_GanonCastle", "OOTRR_Visited_ZoraRiver", "OOTRR_Visited_InsideGanonCastle"]);
        assert_eq!(add_arrivals(&mut b, &entries, &seen).unwrap(), entries.len());
        let temple: [&str; 4] = ["Dm_SY_BancChangeArrive_Market", "Dm_SY_BancChangeArrive_Market_01", "Dm_SY_BancChangeArrive_Market_02", "Dm_SY_BancChangeArrive_Market_03"];
        let castle: [&str; 3] = ["Dm_SY_BancChangeArrive_GanonCastle_01", "Dm_SY_BancChangeArrive_GanonCastle_02", "GanonCastle_Adult_Field_Entry"];
        let river: [&str; 5] =
            ["Dm_SY_BancChangeArrive_ZoraRiver_01_Under", "ZoraRiver_ArriveFromLostWood", "ZoraRiver_ArriveFromZoraDomain", "Dm_SY_BancChangeArrive_HyruleField_03_Land", "Dm_SY_BancChangeArrive_LostWood_01"];
        let inside: [&str; 1] = ["Dm_SY_BancChangeArrive_InsideGanonCastle_01"];
        let groups: [(&str, &[&str]); 4] =
            [("OOTRR_Visited_TimeTemple", &temple), ("OOTRR_Visited_GanonCastle", &castle), ("OOTRR_Visited_ZoraRiver", &river), ("OOTRR_Visited_InsideGanonCastle", &inside)];
        let mut marked: BS<&str> = BS::new();
        let (f, was): (&Flow, &Flow) = (flow_of(&b, ARRIVE_FLOW), flow_of(&old, ARRIVE_FLOW));
        for (e, o) in f.entries.iter().zip(&was.entries) {
            if !entries.contains(&e.name) {
                assert_eq!(e, o);
                continue;
            }
            let want: Kind = Kind::Sub { next: o.main, params: None, flow: BOOT_FLOW.to_string(), entry: UPDATE.to_string() };
            let mut call: u16 = e.main;
            if let Kind::Action { next, actor, act, params: Some(p) } = &f.events[usize::from(e.main)].kind {
                let a: &crate::bfevfl::Actor = &f.actors[usize::from(*actor)];
                assert_eq!((a.name.as_str(), a.actions[usize::from(*act)].as_str()), ("GameDataActor", "EventTriggerSetGameDataBool"), "{}", e.name);
                let name: &str = groups.iter().find(|(_, g)| g.contains(&e.name.as_str())).unwrap().0;
                assert_eq!(p.get("GameDataName"), Some(&Val::Str(name.to_string())), "{}", e.name);
                assert_eq!(p.get("Value"), Some(&Val::Bool(0x8000_0001)), "{}", e.name);
                marked.insert(&e.name);
                call = *next;
            }
            assert_eq!(f.events[usize::from(call)].kind, want, "{}", e.name);
            assert_eq!(e.subs, [o.subs.clone(), vec![call]].concat(), "{}", e.name);
        }
        assert_eq!(marked, groups.iter().flat_map(|(_, g)| g.iter().copied()).collect::<BS<&str>>());
        b.write_checked().unwrap();
        let once: Bf = b.clone();
        assert_eq!(add_arrivals(&mut b, &entries, &seen).unwrap(), 0);
        assert_eq!(b, once, "a second patch adds nothing");
        assert!(add_arrivals(&mut old.clone(), &BS::from(["Nope".to_string()]), &[]).unwrap_err().to_string().contains("Nope"));
        assert!(add_arrivals(&mut old.clone(), &BS::from([ARRIVE_ENTRY.to_string()]), &seen).unwrap_err().to_string().contains(temple[0]));
    }

    #[test]
    fn bug_the_visit_flags_are_saved_start_false_and_no_intro_skip_sets_them() {
        use crate::settings::{Settings, Value};
        use crate::start_state::Ops;
        let ours: [&str; 4] = ["OOTRR_Visited_TimeTemple", "OOTRR_Visited_GanonCastle", "OOTRR_Visited_ZoraRiver", "OOTRR_Visited_InsideGanonCastle"];
        let mut s: Settings = Settings::default();
        s.set("skip_intro", Value::Bool(true)).unwrap();
        s.set("skip_area_intros", Value::Bool(true)).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        assert!(p.intro);
        let mut ops: Ops = crate::start_state::first_visit();
        ops.flags.extend(p.start_flags());
        assert!(!ops.flags.iter().any(|(n, _)| n.starts_with("IsVisitLocation.")));
        assert!(!ops.flags.iter().any(|(n, _)| ours.contains(&n.as_str())));
        let Some(mut rf) = real() else { return };
        let mut y: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        add_flags(&mut y, &everything()).unwrap();
        let bools: Vec<Node> = rows(&y, "Bool");
        for f in ours {
            assert!(bools.contains(&crate::ap::saved::row(f)), "{f}");
        }
    }

    fn warp_calls(b: &Bf) -> BS<(String, String)> {
        use crate::story_skip::ENDING_FLOW;
        let f: &Flow = flow_of(b, ENDING_FLOW);
        let mut out: BS<(String, String)> = BS::new();
        for e in &f.entries {
            for i in f.reach([e.main]) {
                match &f.events[usize::from(i)].kind {
                    Kind::Sub { flow, entry, .. } | Kind::SubSwitch { flow, entry, .. } if flow == BOSS_WARP.0 => {
                        out.insert((e.name.clone(), entry.clone()));
                    }
                    _ => {}
                }
            }
        }
        out
    }

    #[test]
    fn feat_the_boss_warp_hook_is_still_reached_after_the_earlier_build_edits() {
        use crate::story_skip::{patch_endings, patch_fire_ending, patch_reward_gives, stage_late, SceneGive, ENDING_FILE, ENDING_FLOW, REWARD_SCENES};
        let Some(mut rf) = real() else { return };
        let work: &std::path::Path = std::path::Path::new("no staged folder");
        let mut late: Vec<Out> = Vec::new();
        let gives: Vec<(&str, &[&str], SceneGive)> = REWARD_SCENES.iter().map(|(_, scene, extra)| (*scene, *extra, SceneGive { actor: "Item_Bottle".to_string(), family: None, key: None, line: None, mark: None, bag: crate::bombchu_bag::Bag::One })).collect();
        stage_late(&mut rf, &mut late, work, ENDING_FLOW, |b| {
            patch_endings(b)?;
            patch_fire_ending(b)?;
            patch_reward_gives(b, &gives)
        })
        .unwrap();
        crate::entr::blue_warp::stage(&mut rf, &crate::entr::data::load().unwrap(), &crate::entr::layout::Layout::vanilla(), &crate::entr::blue_warp::SAME, &mut late, work).unwrap();
        stage_flows(&mut rf, &mut late, work, &Log { cards: quest_cards(), ..Log::default() }).unwrap();
        let mut built = |p: &str| -> Bf { Bf::parse(&rf.zs.decompress(&late.iter().find(|o| o.path == p).unwrap().z).unwrap()).unwrap() };
        let ending: Bf = built(ENDING_FILE);
        let warp: Bf = built(&format!("Event/EventFlow/{}.bfevfl.zs", BOSS_WARP.0));
        let calls: BS<(String, String)> = warp_calls(&ending);
        assert_eq!(calls, warp_calls(&game_flow(&mut rf, ENDING_FLOW)), "a build edit cut a boss scene off from the warp question");
        assert!(!calls.is_empty());
        let f: &Flow = flow_of(&warp, BOSS_WARP.0);
        let main = |name: &str| -> u16 { f.entries.iter().find(|e| e.name == name).unwrap().main };
        let check: BS<u16> = check_calls(f).into_iter().collect();
        assert!(!f.reach([main(BOSS_WARP.1)]).is_disjoint(&check));
        for (scene, entry) in &calls {
            let asks: bool = f.reach([main(entry)]).iter().any(|&i| matches!(&f.events[usize::from(i)].kind, Kind::SubSwitch { flow, entry, .. } if flow.is_empty() && entry == BOSS_WARP.1));
            assert!(asks || entry == BOSS_WARP.1, "{scene} asks {entry}, which skips the hook");
        }
    }

    fn medals(goal: Option<u16>) -> Tally {
        Tally { name: "Test".to_string(), flags: ["Forest", "Fire", "Water", "Spirit", "Shadow", "Light"].map(|m| format!("IsGet.Item_Medal_{m}")).to_vec(), goal }
    }

    fn tally_card(t: &Tally) -> Vec<Card> {
        let task: Task = Task::Counter { done: tally::goal_name(t), text: format!("Medallions: {}/4", tally::tag(t).unwrap()) };
        let objectives: Vec<Objective> = vec![Objective { id: format!("{OURS}Tallied_0"), name: "Medallions".to_string(), heading: None, tasks: vec![task] }];
        quest::lower(&[Quest { id: format!("{OURS}Tallied"), name: "Tallied".to_string(), description: "Body.".to_string(), heading: None, intro: false, unlock: None, done_override: None, tallies: vec![t.clone()], any: Vec::new(), least: Vec::new(), objectives }]).unwrap()
    }

    #[test]
    fn feat_a_tally_of_six_flags_adds_one_unsaved_number_and_its_goal_formula_in_the_shape_of_the_game() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        let v: Vec<Card> = tally_card(&medals(Some(4)));
        let mut y: Byml = base.clone();
        assert_eq!(add_flags(&mut y, &v).unwrap(), added_hashes(&v).len());
        check_flags(&y, &v).unwrap();
        let (old, new): (Vec<Node>, Vec<Node>) = (rows(&base, "Int"), rows(&y, "Int"));
        assert_eq!(new.len(), old.len() + 1);
        let r: &Node = new.last().unwrap();
        assert_eq!(hash_of(r), Some(hash_name("OOTRR_Tally_Test")));
        assert_eq!((r.get("SaveFileIndex"), r.get("DefaultValue")), (Some(&Node::I32(-1)), Some(&Node::I32(0))));
        assert_eq!(y.root.get("MetaData"), base.root.get("MetaData"));
        let pair = |r: &Node| -> bool {
            matches!(r.get("Values").and_then(Node::as_arr), Some([Node::Arr(a), Node::Arr(b)]) if matches!((a.as_slice(), b.as_slice()), ([Node::U64(19), Node::U64(_)], [Node::U64(16), Node::I32(_)])))
        };
        assert!(rows(&base, "BoolExp").iter().any(pair), "the game compares a number in another shape");
        assert_eq!(rows(&y, "BoolExp").iter().filter(|r| pair(r)).count(), rows(&base, "BoolExp").iter().filter(|r| pair(r)).count() + 1);
        assert!(add_flags(&mut y.clone(), &v).is_err(), "a second patch is refused");
    }

    #[test]
    fn a_line_with_an_unlisted_tally_and_a_tally_of_the_wrong_flags_stop_the_build() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        let fails = |v: &[Card]| -> String {
            let mut y: Byml = base.clone();
            add_flags(&mut y, v).unwrap();
            check_flags(&y, v).unwrap_err().to_string()
        };
        let mut v: Vec<Card> = tally_card(&medals(None));
        v[0].tallies.clear();
        assert!(fails(&v).ends_with("no flag OOTRR_Tally_Test"));
        for (flag, what) in [("Nope_Bool", "no flag Nope_Bool"), ("DodongoCavern_OpenedDodongoMouth", "it is not a Bool"), ("PlayerStatus.MaxLife", "it is not a Bool")] {
            let e: String = fails(&tally_card(&Tally { flags: vec![flag.to_string()], ..medals(None) }));
            assert!(e.contains(flag) && e.ends_with(what), "{e}");
        }
    }

    #[test]
    fn feat_every_entry_counts_a_tally_again_from_zero_before_the_card_asks_its_goal() {
        use crate::flow_sim::{db::Db, expr, load::Mem, run::{End, Fin, Mach, Opts, Sim}, state::{State, V}};
        let Some(mut rf) = real() else { return };
        let t: Tally = medals(Some(4));
        let v: Vec<Card> = tally_card(&t);
        let mut y: Byml = rf.read_byml(LIST).unwrap();
        add_flags(&mut y, &v).unwrap();
        let (mut boot, mut get): (Bf, Bf) = (game_flow(&mut rf, BOOT_FLOW), game_flow(&mut rf, GET_FLOW));
        add_update(&mut boot, &v).unwrap();
        add_get_check(&mut get, &v).unwrap();
        boot.write_checked().unwrap();
        get.write_checked().unwrap();
        let mut mem: Mem = Mem::default();
        mem.flows.insert(BOOT_FLOW.to_string(), flow_of(&boot, BOOT_FLOW).clone());
        mem.flows.insert(GET_FLOW.to_string(), flow_of(&get, GET_FLOW).clone());
        let mut sim: Sim = Sim::new(Db::from_list(&y).unwrap(), Box::new(mem), Opts::default());
        let (count, goal, step): (u32, u32, u32) = (hash_name("OOTRR_Tally_Test"), hash_name("OOTRR_Tally_Test_Goal_Exp"), hash_name("Step_OOTRR_Tallied"));
        for (b, flow, entry) in [(&boot, BOOT_FLOW, UPDATE), (&boot, BOOT_FLOW, INTRO), (&get, GET_FLOW, GET_CHECK)] {
            let f: &Flow = flow_of(b, flow);
            let seen: BS<u16> = f.reach([f.entries.iter().find(|e| e.name == entry).unwrap().main]);
            for flag in &t.flags {
                let reads: usize = seen.iter().filter(|&&i| matches!(&f.events[usize::from(i)].kind, Kind::Switch { params: Some(p), .. } if p.get("GameDataName") == Some(&Val::Str(flag.clone())))).count();
                assert_eq!(reads, 1, "{entry} {flag}");
            }
            for n in 0..=t.flags.len() {
                let mut st: State = State::new();
                st.v.extend(t.flags.iter().take(n).map(|x| (hash_name(x), V::B(true))));
                st.v.insert(step, V::E(hash_name(STEP)));
                for run in 0..2 {
                    let m: Mach = sim.start(flow, entry, st, Default::default()).unwrap();
                    let fins: Vec<Fin> = sim.explore(m);
                    let [fin] = fins.as_slice() else { panic!("{entry} has {} ways", fins.len()) };
                    assert_eq!(fin.end, End::Done, "{entry} {n}");
                    st = fin.m.st.clone();
                    assert_eq!(sim.db.int(&st, count), Some(n as i64), "{entry} run {run}");
                    assert_eq!(expr::truth(&sim.db, &st, goal, 0), Some(n >= 4), "{entry} {n}");
                    assert_eq!(sim.db.get(&st, step), Some(V::E(hash_name(if n >= 4 { DONE } else { STEP }))), "{entry} {n}");
                }
            }
        }
    }

    #[test]
    fn a_tally_reads_a_formula_with_the_formula_question() {
        let Some(mut rf) = real() else { return };
        let v: Vec<Card> = tally_card(&Tally { flags: vec![ANY_FLAG.to_string(), crate::bool_exp::TEMPLATE.to_string()], ..medals(None) });
        let mut y: Byml = rf.read_byml(LIST).unwrap();
        add_flags(&mut y, &v).unwrap();
        check_flags(&y, &v).unwrap();
        let mut b: Bf = game_flow(&mut rf, GET_FLOW);
        add_get_check(&mut b, &v).unwrap();
        let f: &Flow = flow_of(&b, GET_FLOW);
        let asked: Vec<String> = (0..f.events.len()).filter_map(|i| rule_at(f, i as u16)).map(|r| r.0).collect();
        assert!(asked.iter().any(|n| n == crate::bool_exp::TEMPLATE) && !asked.iter().any(|n| n == ANY_FLAG), "{asked:?}");
    }

    #[test]
    fn feat_only_a_ruled_or_counted_card_stages_the_get_check_and_every_event_can_load_it() {
        let Some(mut rf) = real() else { return };
        let path = |n: &str| -> String { format!("Event/EventFlow/{n}.bfevfl.zs") };
        let hook: String = path(BOSS_WARP.0);
        let plain: Vec<Card> = unruled(everything());
        let mut counted: Vec<Card> = plain.clone();
        counted[0].tallies = vec![medals(None)];
        let goal_cards: Vec<Card> = cards(&Plan { lacs: Some(Goal::Rewards(7)), bridge: Some(Goal::Medallions(4)), ..Plan::default() }).unwrap();
        for (cards, get, extra) in [(goal_cards, true, true), (plain, false, false), (counted, true, false), (souls(Mode::Off), true, true), (quest_cards(), true, true)] {
            let log: Log = Log { cards, ..Log::default() };
            let mut late: Vec<Out> = Vec::new();
            stage_flows(&mut rf, &mut late, std::path::Path::new("no staged folder"), &log).unwrap();
            let has = |p: &str| -> bool { late.iter().any(|o| o.path == p) };
            assert_eq!(has(&path(GET_FLOW)), get);
            assert_eq!((has(&hook), has(&path(ARRIVE_FLOW))), (extra, extra));
            assert!(!has(&path("Dm_FairyFountain_Din")));
            if !extra {
                continue;
            }
            let files: Vec<(String, Vec<u8>)> = late.iter().map(|o| (o.path.clone(), o.z.clone())).collect();
            let mut flows = || crate::flow_extra::analyzed::flows_of(&mut rf, &files).unwrap();
            let (first, second) = (flows(), flows());
            let (table, added) = crate::flow_extra::analyzed::stage(&mut rf, &|_: &str| None, first).unwrap().unwrap();
            for want in [GET_FLOW, BOOT_FLOW] {
                assert!(added.values().any(|(subs, _)| subs.iter().any(|s| s == want)), "{want}: {added:?}");
            }
            let have = |p: &str| -> Option<Vec<u8>> { (p == table.path).then(|| table.z.clone()) };
            assert!(crate::flow_extra::analyzed::stage(&mut rf, &have, second).unwrap().is_none(), "an event calls a flow its row does not load");
        }
    }

    const DOUBLE: [u32; 2] = [0, 5];
    const LONE: u32 = 9;

    fn hinted(rf: &mut Romfs, d: &Data) -> Log {
        use crate::hints::HintKind::{Important, Junk, Soul};
        use rumors::tests::{hint, list, source, CHESTS};
        let labels: Vec<String> = crate::hints::stones(rf).unwrap();
        let said: Vec<(String, Said)> = labels
            .into_iter()
            .zip(0..)
            .map(|(l, n)| {
                let s: Said = match n {
                    0 | 5 => hint(Important, "Progressive Hookshot", "Kokiri Forest", &CHESTS[..1]),
                    9 => hint(Soul, "Queen Gohma Soul", "Kokiri Forest", &CHESTS[1..2]),
                    12 => hint(Junk, "Rupees (5)", "Kokiri Forest", &CHESTS[2..3]),
                    _ => Said::Joke("Behind you."),
                };
                (l, s)
            })
            .collect();
        let l: FlagList = list();
        let m: rumors::Made = rumors::cards(&said, &source(d, &l, &[], &[])).unwrap();
        Log { cards: [everything(), m.cards].concat(), stones: m.stones, ..Log::default() }
    }

    fn stone_flow(rf: &mut Romfs) -> Bf {
        Bf::parse(&crate::hints::unmask(&rf.read_zs(crate::hints::FLOW).unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn feat_reading_a_stone_shows_its_hint_and_its_own_chest_hides_it() {
        use crate::flow_sim::{db::Db, load::Mem, run::{End, Fin, Mach, Opts, Sim}, state::{State, V}};
        use rumors::tests::{chest_flag, CHESTS};
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = hinted(&mut rf, &d);
        let mut y: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        add_flags(&mut y, &log.cards).unwrap();
        check_flags(&y, &log.cards).unwrap();
        for f in ["OOTRR_HintSeen_01", "OOTRR_HintSeen_02"] {
            assert!(rows(&y, "Bool").contains(&crate::ap::saved::row(f)), "{f}");
        }
        let (mut stone, mut boot, mut get): (Bf, Bf, Bf) = (stone_flow(&mut rf), game_flow(&mut rf, BOOT_FLOW), game_flow(&mut rf, GET_FLOW));
        rumors::patch(&mut stone, &log.cards, &log.stones).unwrap();
        assert!(rumors::patch(&mut stone.clone(), &log.cards, &log.stones).is_err(), "a second patch is refused");
        stone.write_checked().unwrap();
        add_update(&mut boot, &log.cards).unwrap();
        add_get_check(&mut get, &log.cards).unwrap();
        let mut run = |flow: &str, entry: &str, at: u32, st: &State| -> State {
            let mut mem: Mem = Mem::default();
            let all: [(&Bf, &str); 3] = [(&stone, rumors::STONE_FLOW), (&boot, BOOT_FLOW), (&get, GET_FLOW)];
            for (b, name) in all.into_iter().filter(|(_, name)| *name == flow) {
                mem.flows.insert(name.to_string(), flow_of(b, name).clone());
            }
            let start = |name: &str| -> Entry { Entry { name: name.to_string(), subs: Vec::new(), vars: Vec::new(), main: NONE, pad: 0 } };
            let init: Flow = Flow { name: "InitTalk".to_string(), actors: Vec::new(), events: Vec::new(), entries: vec![start("InitTalk_GossipStone"), start("InitTalk_GossipStone_NaviTalk")] };
            mem.flows.insert(init.name.clone(), init);
            let answers: BM<String, u32> = BM::from([("EventQueryGossipStoneCheckInstanceName".to_string(), at), ("EventQueryRandomChoice2".to_string(), 0)]);
            let mut sim: Sim = Sim::new(Db::from_list(&y).unwrap(), Box::new(mem), Opts { answers, ..Opts::default() });
            let m: Mach = sim.start(flow, entry, st.clone(), Default::default()).unwrap();
            let fins: Vec<Fin> = sim.explore(m);
            assert!(!fins.is_empty());
            assert!(fins.iter().all(|x| x.end == End::Done), "{entry} {at}: {:?}", fins.iter().map(|x| &x.end).collect::<Vec<&End>>());
            let steps = |s: &State| -> Vec<Option<V>> { log.cards.iter().map(|c| sim.db.get(s, hash_name(&flag(&c.id)))).collect() };
            assert!(fins.iter().all(|x| steps(&x.m.st) == steps(&fins[0].m.st)), "{entry} {at}: the ways end on different steps");
            fins[0].m.st.clone()
        };
        let db: Db = Db::from_list(&y).unwrap();
        let steps = |st: &State| -> [String; 2] {
            ["OOTRR_Hint_01", "OOTRR_Hint_02"].map(|id| {
                let now: Option<V> = db.get(st, hash_name(&flag(id)));
                [READY, STEP, DONE].into_iter().find(|s| now == Some(V::E(hash_name(s)))).unwrap().to_string()
            })
        };
        let seen = |st: &State| -> [bool; 2] { ["OOTRR_HintSeen_01", "OOTRR_HintSeen_02"].map(|f| db.get(st, hash_name(f)) == Some(V::B(true))) };
        let got = |st: &State, n: usize| -> State {
            let mut out: State = st.clone();
            out.v.insert(hash_name(&chest_flag(&d, CHESTS[n])), V::B(true));
            out
        };
        let talk = |run: &mut dyn FnMut(&str, &str, u32, &State) -> State, at: u32, st: &State| -> State { run(rumors::STONE_FLOW, "Talk", at, st) };
        for at in 0..=crate::hints::STONES as u32 {
            let st: State = talk(&mut run, at, &State::new());
            assert_eq!(seen(&st), [DOUBLE.contains(&at), at == LONE], "stone {at}");
            let want: [&str; 2] = match at {
                0 | 5 => [STEP, READY],
                9 => [READY, STEP],
                _ => [READY; 2],
            };
            assert_eq!(steps(&st), want, "stone {at}");
        }
        for first in DOUBLE {
            let one: State = talk(&mut run, first, &State::new());
            for (flow, entry) in [(GET_FLOW, GET_CHECK), (BOOT_FLOW, UPDATE)] {
                assert_eq!(steps(&run(flow, entry, 0, &one)), [STEP, READY], "{entry}: a hint not found yet stays");
                let taken: State = run(flow, entry, 0, &got(&one, 0));
                assert_eq!(steps(&taken), [READY; 2], "{entry}: the found hint is gone");
                assert_eq!(steps(&talk(&mut run, first, &taken)), [READY; 2], "a stone read again does not bring its hint back");
                assert_eq!(steps(&talk(&mut run, LONE, &taken)), [READY, STEP], "read but not found");
                let both: State = got(&taken, 1);
                assert_eq!(steps(&run(flow, entry, 0, &both)), [READY; 2], "{entry}: a chest opened before its stone is read shows nothing");
                assert_eq!(steps(&talk(&mut run, LONE, &both)), [READY; 2], "a chest opened first keeps its hint hidden at the stone");
            }
        }
    }

    #[test]
    fn feat_a_card_may_read_an_enemy_drop_flag_the_build_adds_later() {
        let Some(mut rf) = real() else { return };
        let base: Byml = rf.read_byml(LIST).unwrap();
        for (name, ok) in [("RandoEnm.0000000000000005", true), ("RandoOther.5", false)] {
            let mut v: Vec<Card> = quest_cards();
            v[0].done = Rule::all([(name.to_string(), true)]);
            let mut y: Byml = base.clone();
            add_flags(&mut y, &v).unwrap();
            assert_eq!(check_flags(&y, &v).is_ok(), ok, "{name}");
        }
    }

    #[test]
    fn feat_hints_come_and_go_without_a_pop_up_and_the_stone_update_moves_only_them() {
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = hinted(&mut rf, &d);
        let hints: Vec<Card> = log.cards.iter().filter(|c| rumors::is_hint(c)).cloned().collect();
        assert_eq!(hints.iter().map(|c| (c.id.as_str(), c.kind)).collect::<Vec<(&str, Ck)>>(), [("OOTRR_Hint_01", Ck::Single), ("OOTRR_Hint_02", Ck::Single)]);
        assert!(!log.cards.iter().any(|c| c.id == "OOTRR_Hints"));
        assert!(has_check(&hints));
        assert!(log.cards.iter().all(|c| (c.unlock.is_some() && c.done.is_none()) == rumors::is_hint(c)), "only a hint goes away again");
        let (mut stone, mut boot, mut get): (Bf, Bf, Bf) = (stone_flow(&mut rf), game_flow(&mut rf, BOOT_FLOW), game_flow(&mut rf, GET_FLOW));
        rumors::patch(&mut stone, &log.cards, &log.stones).unwrap();
        add_update(&mut boot, &log.cards).unwrap();
        add_get_check(&mut get, &log.cards).unwrap();
        assert!(!flow_of(&boot, BOOT_FLOW).entries.iter().any(|e| e.name == rumors::UPDATE));
        let to = |step: &str| -> Vec<Ask> { hints.iter().map(|c| (c.id.clone(), step.to_string(), 1)).collect() };
        let open: BS<String> = unlock_names(&log.cards);
        let shut: BS<String> = &open - &unlock_names(&hints);
        for (b, flow, entry) in [(&stone, rumors::STONE_FLOW, rumors::UPDATE), (&boot, BOOT_FLOW, UPDATE), (&get, GET_FLOW, GET_CHECK)] {
            let f: &Flow = flow_of(b, flow);
            let mut steps: BM<String, String> = first_steps(&log.cards);
            let first: Vec<Ask> = play(f, entry, &open, &mut steps).0;
            assert_eq!(first.iter().filter(|a| hints.iter().any(|c| c.id == a.0)).cloned().collect::<Vec<Ask>>(), to(STEP), "{entry}");
            assert!(entry != rumors::UPDATE || first.len() == hints.len(), "{first:?}");
            assert!(play(f, entry, &open, &mut steps).0.is_empty(), "{entry}: a shown hint asks nothing");
            assert_eq!(play(f, entry, &shut, &mut steps).0, to(READY), "{entry}: each found hint goes quietly");
            assert!(play(f, entry, &shut, &mut steps).0.is_empty(), "{entry}: a hidden hint asks nothing");
        }
    }

    #[test]
    fn feat_a_stone_read_in_green_notes_its_hint_like_a_red_one() {
        use crate::hints::{got, tiers};
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = hinted(&mut rf, &d);
        let held = |n: u32| -> Vec<String> { if DOUBLE.contains(&n) { vec!["IsGet.Item_Longshot".to_string()] } else { Vec::new() } };
        let stones: crate::hints::Stones = crate::hints::stones(&mut rf).unwrap().into_iter().zip(0..).map(|(l, n)| (l, held(n))).collect();
        let raw: Vec<u8> = tiers::branch(&stone_flow(&mut rf).write_checked().unwrap(), &["Hookshot"]).unwrap();
        let mut b: Bf = Bf::parse(&got::patch_stones(&raw, &stones).unwrap()).unwrap();
        rumors::patch(&mut b, &log.cards, &log.stones).unwrap();
        let b: Bf = Bf::parse(&b.write_checked().unwrap()).unwrap();
        let f: &Flow = flow_of(&b, rumors::STONE_FLOW);
        let red: &crate::bfevfl::Event = f.events.iter().find(|e| e.name == tiers::HINT_TALK).unwrap();
        let green: Vec<&crate::bfevfl::Event> = f.events.iter().filter(|e| got::is_green_stone(e)).collect();
        assert_eq!(green.len(), DOUBLE.len());
        assert!(green.iter().all(|e| e.kind.nexts() == red.kind.nexts()));
        let Kind::Switch { cases, .. } = &f.events[usize::from(red.kind.nexts()[0])].kind else { panic!("no stone question after the hint") };
        assert_eq!(cases.len(), crate::hints::STONES + 1);
    }

    #[test]
    fn bug_a_read_stone_waits_a_frame_then_updates_its_hints_inside_its_own_flow() {
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = hinted(&mut rf, &d);
        let old: Bf = stone_flow(&mut rf);
        let mut b: Bf = old.clone();
        rumors::patch(&mut b, &log.cards, &log.stones).unwrap();
        let f: &Flow = flow_of(&b, rumors::STONE_FLOW);
        let act = |at: u16| -> (&str, &str, u16, &Cont) {
            let Kind::Action { next, actor, act, params: Some(p) } = &f.events[usize::from(at)].kind else { panic!("event {at} is no action") };
            let a: &crate::bfevfl::Actor = &f.actors[usize::from(*actor)];
            (&a.name, &a.actions[usize::from(*act)], *next, p)
        };
        let sets: Vec<u16> = (0..f.events.len() as u16).filter(|&i| matches!(f.events[usize::from(i)].kind.params().and_then(|p| p.get("GameDataName")), Some(Val::Str(n)) if n.starts_with("OOTRR_HintSeen_")) && matches!(f.events[usize::from(i)].kind, Kind::Action { .. })).collect();
        assert_eq!(sets.len(), 2);
        let talk: &Entry = f.entries.iter().find(|e| e.name == "Talk").unwrap();
        for at in sets {
            let (_, name, wait, _): (&str, &str, u16, &Cont) = act(at);
            assert_eq!(name, "EventTriggerSetGameDataBool");
            let (who, name, call, p): (&str, &str, u16, &Cont) = act(wait);
            assert_eq!((who, name, p.get("Frames")), ("EventSystemActor", "EventWait", Some(&Val::Int(1))), "the flag is set only after its frame");
            let Kind::Sub { flow, entry, .. } = &f.events[usize::from(call)].kind else { panic!("no update after the wait") };
            assert_eq!((flow.as_str(), entry.as_str()), ("", rumors::UPDATE));
            assert!(talk.subs.contains(&call));
        }
        assert!(!f.events.iter().any(|e| matches!(&e.kind, Kind::Sub { flow, .. } if flow == BOOT_FLOW)));
        let quest: &crate::bfevfl::Actor = f.actors.iter().find(|a| a.name == CHALLENGE).unwrap();
        let data: &crate::bfevfl::Actor = f.actors.iter().find(|a| a.name == GAME_DATA).unwrap();
        assert_eq!(quest.actions, ["EventExecuteProgressChallengeStep"]);
        assert_eq!(quest.params, data.params, "the quest actor binds to nobody, as in the game's own flows");
        assert!(!flow_of(&old, rumors::STONE_FLOW).actors.iter().any(|a| a.name == CHALLENGE));
    }

    #[test]
    fn feat_the_stone_flow_is_staged_only_with_hints_and_needs_no_other_flow() {
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = hinted(&mut rf, &d);
        let work: &std::path::Path = std::path::Path::new("no staged folder");
        let mut late: Vec<Out> = Vec::new();
        stage_flows(&mut rf, &mut late, work, &log).unwrap();
        let files: Vec<(String, Vec<u8>)> = late.iter().filter(|o| o.path == crate::hints::FLOW).map(|o| (o.path.clone(), o.z.clone())).collect();
        assert_eq!(files.len(), 1);
        let flows: std::collections::HashMap<String, Flow> = crate::flow_extra::analyzed::flows_of(&mut rf, &files).unwrap();
        assert!(crate::flow_extra::analyzed::stage(&mut rf, &|_: &str| None, flows).unwrap().is_none(), "a stone calls a flow its row does not load");
        let mut plain: Vec<Out> = Vec::new();
        stage_flows(&mut rf, &mut plain, work, &Log { cards: everything(), ..Log::default() }).unwrap();
        assert!(!plain.iter().any(|o| o.path == crate::hints::FLOW));
    }

    struct Play {
        db: crate::flow_sim::db::Db,
        y: Byml,
        flows: Vec<(String, Flow)>,
        ids: Vec<String>,
    }

    impl Play {
        fn run(&self, flow: &str, entry: &str, at: u32, st: &crate::flow_sim::state::State) -> crate::flow_sim::state::State {
            use crate::flow_sim::{load::Mem, run::{End, Fin, Mach, Opts, Sim}};
            let mut mem: Mem = Mem::default();
            for (name, f) in self.flows.iter().filter(|(name, _)| name == flow || name == "InitTalk") {
                mem.flows.insert(name.clone(), f.clone());
            }
            let answers: BM<String, u32> = BM::from([("EventQueryGossipStoneCheckInstanceName".to_string(), at), ("EventQueryRandomChoice2".to_string(), 0)]);
            let mut sim: Sim = Sim::new(self.db.clone(), Box::new(mem), Opts { answers, ..Opts::default() });
            let m: Mach = sim.start(flow, entry, st.clone(), Default::default()).unwrap();
            let fins: Vec<Fin> = sim.explore(m);
            assert!(!fins.is_empty() && fins.iter().all(|x| x.end == End::Done), "{entry}: {:?}", fins.iter().map(|x| &x.end).collect::<Vec<&End>>());
            assert!(fins.iter().all(|x| self.shown(&x.m.st) == self.shown(&fins[0].m.st)), "{entry}: the ways end on different steps");
            fins[0].m.st.clone()
        }

        fn shown(&self, st: &crate::flow_sim::state::State) -> Vec<&str> {
            use crate::flow_sim::state::V;
            self.ids.iter().filter(|id| self.db.get(st, hash_name(&flag(id))) == Some(V::E(hash_name(STEP)))).map(String::as_str).collect()
        }
    }

    fn with_flag(st: &crate::flow_sim::state::State, name: &str) -> crate::flow_sim::state::State {
        let mut out: crate::flow_sim::state::State = st.clone();
        out.v.insert(hash_name(name), crate::flow_sim::state::V::B(true));
        out
    }

    fn owl_flow(rf: &mut Romfs, cards: &[Card]) -> Vec<u8> {
        let raw: Vec<u8> = rf.read_zs(&crate::kaepora_pack::flow_file(crate::kaepora::BASE)).unwrap();
        crate::kaepora_pack::flow(&raw, &rumors::tests::links(), cards).unwrap()
    }

    #[test]
    fn feat_hero_foolish_and_owl_cards_show_when_told_and_go_with_their_own_rule() {
        use crate::flow_sim::state::State;
        use crate::kaepora::OWL;
        use rumors::tests::{chest_flag, heroes, links, list, source, with, CHESTS};
        let Some(mut rf) = real() else { return };
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let said: Vec<(String, Said)> = crate::hints::stones(&mut rf)
            .unwrap()
            .into_iter()
            .zip(0..)
            .map(|(l, n)| match n {
                0 | 5 => (l, Said::Hero("Kokiri Forest".to_string())),
                9 => (l, Said::Fool("Lake Hylia".to_string())),
                _ => (l, Said::Joke("Behind you.")),
            })
            .collect();
        let m: rumors::Made = rumors::cards(&said, &with(source(&d, &l, &[], &[]), heroes("Kokiri Forest", &[(CHESTS[0], "Bow"), (CHESTS[1], "Boomerang")]))).unwrap();
        let log: Log = Log { cards: [everything(), m.cards, rumors::owl_cards(&links()).unwrap()].concat(), stones: m.stones, ..Log::default() };
        card::check_all(&log.cards).unwrap();
        let mut y: Byml = Byml::parse(&staged_list(&rf.read_zs(LIST).unwrap())).unwrap();
        add_flags(&mut y, &log.cards).unwrap();
        check_flags(&y, &log.cards).unwrap();
        for f in ["OOTRR_HintSeen_02", "OOTRR_KaeporaSeen_00", "OOTRR_KaeporaSeen_02"] {
            assert!(rows(&y, "Bool").contains(&crate::ap::saved::row(f)), "{f}");
        }
        let (mut stone, mut boot, mut get): (Bf, Bf, Bf) = (stone_flow(&mut rf), game_flow(&mut rf, BOOT_FLOW), game_flow(&mut rf, GET_FLOW));
        rumors::patch(&mut stone, &log.cards, &log.stones).unwrap();
        add_update(&mut boot, &log.cards).unwrap();
        add_get_check(&mut get, &log.cards).unwrap();
        let owl: Bf = Bf::parse(&owl_flow(&mut rf, &log.cards)).unwrap();
        let start = |name: &str| -> Entry { Entry { name: name.to_string(), subs: Vec::new(), vars: Vec::new(), main: NONE, pad: 0 } };
        let init: Flow = Flow { name: "InitTalk".to_string(), actors: Vec::new(), events: Vec::new(), entries: vec![start("InitTalk_GossipStone"), start("InitTalk_GossipStone_NaviTalk")] };
        let mut flows: Vec<(String, Flow)> = [(&stone, rumors::STONE_FLOW), (&boot, BOOT_FLOW), (&get, GET_FLOW), (&owl, OWL)].into_iter().map(|(b, n)| (n.to_string(), flow_of(b, n).clone())).collect();
        flows.push(("InitTalk".to_string(), init));
        let ids: Vec<String> = log.cards.iter().filter(|c| rumors::is_hint(c) || rumors::is_owl(c)).map(|c| c.id.clone()).collect();
        assert_eq!(ids.len(), 5);
        let g: Play = Play { db: crate::flow_sim::db::Db::from_list(&y).unwrap(), y, flows, ids };
        let (hero, fool): (&str, &str) = ("OOTRR_Hint_01", "OOTRR_Hint_02");
        for first in [0, 5] {
            let st: State = g.run(rumors::STONE_FLOW, "Talk", first, &State::new());
            assert_eq!(g.shown(&st), [hero]);
            for (flow, entry) in [(GET_FLOW, GET_CHECK), (BOOT_FLOW, UPDATE)] {
                let one: State = g.run(flow, entry, 0, &with_flag(&st, &chest_flag(&d, CHESTS[0])));
                assert_eq!(g.shown(&one), [hero], "{entry}: one of two pivotal spots is left");
                let all: State = g.run(flow, entry, 0, &with_flag(&one, &chest_flag(&d, CHESTS[1])));
                assert!(g.shown(&all).is_empty(), "{entry}");
                let both: State = g.run(rumors::STONE_FLOW, "Talk", 9, &all);
                assert_eq!(g.shown(&g.run(flow, entry, 0, &both)), [fool], "{entry}: a foolish area stays");
            }
        }
        for (flow, entry) in [(GET_FLOW, GET_CHECK), (BOOT_FLOW, UPDATE)] {
            let mut st: State = State::new();
            for (i, l) in links().iter().enumerate() {
                let id: String = format!("OOTRR_Kaepora_{i:02}");
                assert!(g.shown(&g.run(flow, entry, 0, &st)).is_empty(), "{entry}: nothing shows before the owl speaks");
                st = g.run(OWL, crate::kaepora::TALK, 0, &st);
                assert_eq!(g.shown(&st), [id.as_str()], "{entry}: one owl hint at a time, with no map change");
                assert_eq!(g.shown(&g.run(OWL, crate::kaepora::TALK, 0, &st)), [id.as_str()], "the same hint told again");
                st = g.run(flow, entry, 0, &with_flag(&st, &l.flag));
                assert!(g.shown(&st).is_empty(), "{entry}: {} is found", l.item);
            }
            assert!(g.shown(&g.run(OWL, crate::kaepora::TALK, 0, &st)).is_empty(), "his closing line has no card");
        }
    }

    #[test]
    fn feat_the_owl_notes_each_hint_waits_a_frame_and_updates_inside_his_own_flow() {
        use crate::kaepora::{label, BASE, OWL};
        use rumors::tests::links;
        let Some(mut rf) = real() else { return };
        let cards: Vec<Card> = rumors::owl_cards(&links()).unwrap();
        let raw: Vec<u8> = owl_flow(&mut rf, &cards);
        let b: Bf = Bf::parse(&raw).unwrap();
        assert!(patch_owl(&mut b.clone(), &cards).is_err(), "a second patch is refused");
        let f: &Flow = flow_of(&b, OWL);
        let act = |at: u16| -> (&str, &str, u16, &Cont) {
            let Kind::Action { next, actor, act, params: Some(p) } = &f.events[usize::from(at)].kind else { panic!("event {at} is no action") };
            let a: &crate::bfevfl::Actor = &f.actors[usize::from(*actor)];
            (&a.name, &a.actions[usize::from(*act)], *next, p)
        };
        for i in 0..links().len() {
            let line: u16 = f.events.iter().position(|e| e.name == label(i)).unwrap() as u16;
            let (_, name, wait, p): (&str, &str, u16, &Cont) = act(act(line).2);
            assert_eq!((name, p.get("GameDataName")), ("EventTriggerSetGameDataBool", Some(&Val::Str(format!("OOTRR_KaeporaSeen_{i:02}")))));
            let (who, name, call, p): (&str, &str, u16, &Cont) = act(wait);
            assert_eq!((who, name, p.get("Frames")), ("EventSystemActor", "EventWait", Some(&Val::Int(1))));
            assert!(matches!(&f.events[usize::from(call)].kind, Kind::Sub { next: NONE, flow, entry, .. } if flow.is_empty() && entry == rumors::OWL_UPDATE));
            assert!(f.entries.iter().any(|e| e.name == crate::kaepora::TALK && e.subs.contains(&call)));
        }
        let of = |n: &str| -> &crate::bfevfl::Actor { f.actors.iter().find(|a| a.name == n).unwrap() };
        assert_eq!((&of(CHALLENGE).actions[..], &of(CHALLENGE).params), (&["EventExecuteProgressChallengeStep".to_string()][..], &of(GAME_DATA).params));
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        let made: crate::kaepora_pack::Made = crate::kaepora_pack::stage(&mut rf, &|_: &str| None, &t, &links(), &cards).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { made.outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        let path: String = crate::kaepora_pack::flow_file(OWL);
        let flows: std::collections::HashMap<String, Flow> = crate::flow_extra::analyzed::flows_of(&mut rf, &[(path.clone(), have(&path).unwrap())]).unwrap();
        assert_eq!(flows.keys().collect::<Vec<&String>>(), [OWL]);
        assert!(crate::flow_extra::analyzed::stage(&mut rf, &have, flows).unwrap().is_none(), "the owl calls a flow his row does not load");
        assert!(have(&crate::kaepora_pack::flow_file(BASE)).is_none(), "the Trail owl keeps his own flow");
        let plain: Bf = Bf::parse(&owl_flow(&mut rf, &everything())).unwrap();
        let old: &Flow = flow_of(&plain, OWL);
        assert!(!old.entries.iter().any(|e| e.name == rumors::OWL_UPDATE) && !old.actors.iter().any(|a| a.name == CHALLENGE));
        assert!(!old.events.iter().any(|e| e.name.starts_with(PREFIX)), "without owl cards his flow gains no quest step");
    }

    fn npc_log(d: &Data) -> Log {
        use rumors::tests::{list, npc_opts, npc_seed, source};
        let l: FlagList = list();
        let tales: Vec<Tale> = crate::npc_hints::tales(d, &npc_seed(), &npc_opts(), true, &BM::new());
        let (told, npcs): (Vec<Card>, Vec<Line>) = rumors::npc_cards(&tales, &source(d, &l, &[], &[])).unwrap();
        Log { cards: [everything(), told].concat(), npcs, ..Log::default() }
    }

    fn npc_late(rf: &mut Romfs, d: &Data, log: &Log, green: bool) -> Vec<(String, Vec<u8>)> {
        use rumors::tests::{npc_opts, npc_seed};
        let work: &std::path::Path = std::path::Path::new("no staged folder");
        let mut late: Vec<Out> = Vec::new();
        if log.npcs.iter().any(|l| l.flow == crate::skull_dad::FLOW) {
            crate::skull_dad::stage(rf, &mut late, work, 100).unwrap();
        }
        if green {
            crate::hints::got::stage(rf, &mut late, work, d, &npc_seed(), &npc_opts()).unwrap();
        }
        stage_npcs(rf, &mut late, work, log).unwrap();
        assert!(stage_npcs(rf, &mut late, work, log).is_err(), "a second patch is refused");
        late.into_iter().filter(|o| o.path.starts_with("Event/")).map(|o| (o.path, o.z)).collect()
    }

    #[test]
    fn feat_every_character_line_red_or_green_notes_its_hint_waits_a_frame_and_updates_in_its_own_flow() {
        use crate::hints::got::{message, said, ALTAR_FLOW, ALTAR_LABEL, LABEL, TALKS};
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = npc_log(&d);
        for green in [false, true] {
            let files: Vec<(String, Vec<u8>)> = npc_late(&mut rf, &d, &log, green);
            let flows: std::collections::HashMap<String, Flow> = crate::flow_extra::analyzed::flows_of(&mut rf, &files).unwrap();
            assert_eq!(flows.len(), npc_files().len());
            for (name, f) in &flows {
                let mut old: Bf = game_flow(&mut rf, name);
                if name == crate::skull_dad::FLOW {
                    crate::skull_dad::patch(&mut old).unwrap();
                }
                let was: &Flow = flow_of(&old, name);
                let act = |at: u16| -> (&str, &str, u16, &Cont) {
                    let Kind::Action { next, actor, act, params: Some(p) } = &f.events[usize::from(at)].kind else { panic!("{name} {at} is no action") };
                    let a: &crate::bfevfl::Actor = &f.actors[usize::from(*actor)];
                    (&a.name, &a.actions[usize::from(*act)], *next, p)
                };
                let update: usize = f.entries.iter().position(|e| e.name == rumors::NPC_UPDATE).unwrap();
                for l in log.npcs.iter().filter(|l| l.flow == name) {
                    let red: String = message(l.file, &l.label);
                    let ends: BS<u16> = was.events.iter().filter(|e| said(e) == Some(red.as_str())).flat_map(|e| e.kind.nexts()).collect();
                    let after = |ms: &[String]| -> Vec<u16> { (0..f.events.len()).filter(|&i| said(&f.events[i]).is_some_and(|m| ms.iter().any(|x| x == m))).map(|i| act(i as u16).2).collect() };
                    let altar: bool = name == ALTAR_FLOW;
                    let names: Vec<String> = if altar { (0..64).map(|n| message(l.file, &format!("{ALTAR_LABEL}{n:02}"))).collect() } else { vec![message(l.file, &format!("{LABEL}{}", l.label))] };
                    let (reds, greens): (Vec<u16>, Vec<u16>) = (after(std::slice::from_ref(&red)), after(&names));
                    let colored: bool = green && (altar || TALKS.iter().any(|t| t.file == l.file));
                    assert!(!reds.is_empty() && greens.len() == if colored { reds.len() * names.len() } else { 0 }, "{red}");
                    for mut at in reds.into_iter().chain(greens) {
                        let mut told: Vec<Val> = Vec::new();
                        while let (GAME_DATA, "EventTriggerSetGameDataBool", next, p) = act(at) {
                            assert!(matches!(p.get("Value"), Some(Val::Bool(v)) if *v != 0), "{red}");
                            told.push(p.get("GameDataName").unwrap().clone());
                            at = next;
                        }
                        let want: BS<&str> = log.npcs.iter().filter(|x| (x.flow, x.file, &x.label) == (l.flow, l.file, &l.label)).map(|x| x.seen.as_str()).collect();
                        assert_eq!(told, want.into_iter().map(|s| Val::Str(s.to_string())).collect::<Vec<Val>>(), "{red}");
                        let (who, set, call, p): (&str, &str, u16, &Cont) = act(at);
                        assert_eq!((who, set, p.get("Frames")), ("EventSystemActor", "EventWait", Some(&Val::Int(1))), "{red}");
                        let Kind::Sub { next, flow, entry, .. } = &f.events[usize::from(call)].kind else { panic!("{red}: no update after the wait") };
                        assert_eq!((flow.as_str(), entry.as_str()), ("", rumors::NPC_UPDATE));
                        let old_end = |x: u16| -> bool { ends.contains(&x) || (green && x != NONE && f.events[usize::from(x)].name.starts_with("OOTRRGot")) };
                        assert!(old_end(*next), "{red}: the talk goes on somewhere else");
                        assert!(f.entries.iter().all(|e| e.subs.contains(&call) == f.reach([e.main]).contains(&call)), "{red}");
                    }
                }
                let mut steps: BM<String, String> = first_steps(&log.cards);
                let asks: Vec<Ask> = play(f, &f.entries[update].name, &unlock_names(&log.cards), &mut steps).0;
                let seen: BS<&str> = log.npcs.iter().filter(|l| l.flow == name).map(|l| l.seen.as_str()).collect();
                let mine: Vec<Ask> = seen.iter().map(|s| (s.replace("Seen", ""), STEP.to_string(), 1)).collect();
                assert_eq!(asks, mine, "{name}: only its own card, with no pop-up");
                let of = |n: &str| -> &crate::bfevfl::Actor { f.actors.iter().find(|a| a.name == n).unwrap() };
                if !was.actors.iter().any(|a| a.name == CHALLENGE) {
                    assert_eq!(of(CHALLENGE).params, of(GAME_DATA).params, "{name}");
                }
            }
            assert!(crate::flow_extra::analyzed::stage(&mut rf, &|_: &str| None, flows).unwrap().is_none(), "green {green}: a character calls a flow its row does not load");
        }
    }

    #[test]
    fn feat_a_character_card_shows_once_told_and_goes_with_its_own_spot() {
        use crate::flow_sim::state::State;
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let log: Log = npc_log(&d);
        let told: Vec<&Card> = log.cards.iter().filter(|c| c.id.starts_with("OOTRR_NpcHint_")).collect();
        assert_eq!(told.len(), rumors::tests::NPC_CARDS);
        let souls: Vec<u8> = crate::enemy_souls::flags::add_flags_mode(&staged_list(&rf.read_zs(LIST).unwrap()), crate::enemy_souls::Mode::Enemies, &[]).unwrap();
        let mut y: Byml = Byml::parse(&souls).unwrap();
        add_flags(&mut y, &log.cards).unwrap();
        check_flags(&y, &log.cards).unwrap();
        let (mut boot, mut get): (Bf, Bf) = (game_flow(&mut rf, BOOT_FLOW), game_flow(&mut rf, GET_FLOW));
        add_update(&mut boot, &log.cards).unwrap();
        add_get_check(&mut get, &log.cards).unwrap();
        let files: Vec<(String, Vec<u8>)> = npc_late(&mut rf, &d, &log, true);
        let mut flows: Vec<(String, Flow)> = crate::flow_extra::analyzed::flows_of(&mut rf, &files).unwrap().into_iter().collect();
        flows.extend([(&boot, BOOT_FLOW), (&get, GET_FLOW)].map(|(b, n)| (n.to_string(), flow_of(b, n).clone())));
        let g: Play = Play { db: crate::flow_sim::db::Db::from_list(&y).unwrap(), y, flows, ids: told.iter().map(|c| c.id.clone()).collect() };
        for (c, n) in told.iter().zip(1..) {
            let seen: String = format!("OOTRR_NpcHintSeen_{n:02}");
            assert!(rows(&g.y, "Bool").contains(&crate::ap::saved::row(&seen)), "{seen}");
            let got: &str = &c.any[0].unset[0];
            for flow in log.npcs.iter().filter(|l| l.seen == seen).map(|l| l.flow).collect::<BS<&str>>() {
                assert!(g.shown(&g.run(flow, rumors::NPC_UPDATE, 0, &State::new())).is_empty(), "{flow}: not told yet");
                let st: State = g.run(flow, rumors::NPC_UPDATE, 0, &with_flag(&State::new(), &seen));
                assert_eq!(g.shown(&st), [c.id.as_str()], "{flow}");
                let early: State = with_flag(&with_flag(&State::new(), got), &seen);
                assert!(g.shown(&g.run(flow, rumors::NPC_UPDATE, 0, &early)).is_empty(), "{flow}: found before it is told");
                for (flow, entry) in [(GET_FLOW, GET_CHECK), (BOOT_FLOW, UPDATE)] {
                    assert_eq!(g.shown(&g.run(flow, entry, 0, &st)), [c.id.as_str()], "{entry}");
                    assert!(g.shown(&g.run(flow, entry, 0, &with_flag(&st, got))).is_empty(), "{entry}: {} is found", c.title);
                }
            }
        }
    }

    #[test]
    fn feat_no_other_flow_of_the_game_says_a_hint_line() {
        use crate::hints::got::{message, said};
        let Some(mut rf) = real() else { return };
        let log: Log = npc_log(&Data::load().unwrap());
        let mut want: BS<(String, String)> = log.npcs.iter().map(|l| (l.flow.to_string(), message(l.file, &l.label))).collect();
        assert!(want.remove(&(crate::skull_dad::FLOW.to_string(), crate::skull_dad::LINE.to_string())), "the build adds this line");
        let lines: BS<String> = want.iter().map(|w| w.1.clone()).collect();
        let files: BS<&str> = log.npcs.iter().map(|l| l.file.trim_end_matches(".msbt")).collect();
        let mut have: BS<(String, String)> = BS::new();
        for f in rf.list("Event/EventFlow").unwrap().into_iter().filter(|f| f.ends_with(".bfevfl.zs")) {
            let raw: Vec<u8> = rf.read_zs(&f).unwrap();
            if !files.iter().any(|x| raw.windows(x.len()).any(|w| w == x.as_bytes())) {
                continue;
            }
            for flow in Bf::parse(&raw).unwrap().flows {
                have.extend(flow.events.iter().filter_map(said).filter(|m| lines.contains(*m)).map(|m| (flow.name.clone(), m.to_string())));
            }
        }
        assert_eq!(have, want);
    }

    #[test]
    fn feat_only_told_characters_change_their_flow() {
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let mut late: Vec<Out> = Vec::new();
        let work: &std::path::Path = std::path::Path::new("no staged folder");
        stage_npcs(&mut rf, &mut late, work, &Log { cards: everything(), ..Log::default() }).unwrap();
        assert!(late.is_empty());
        let all: Log = npc_log(&d);
        let npcs: Vec<Line> = all.npcs.iter().filter(|l| l.flow == "Npc_Kokiri_Mido_Child").cloned().collect();
        stage_npcs(&mut rf, &mut late, work, &Log { npcs, ..all }).unwrap();
        assert_eq!(late.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), ["Event/EventFlow/Npc_Kokiri_Mido_Child.bfevfl.zs"]);
        let mut b: Bf = game_flow(&mut rf, "Npc_Kokiri_Mido_Child");
        let odd: Line = Line { flow: "Npc_Kokiri_Mido_Child", file: crate::npc_hints::MIDO_FILE, label: "Talk_9999".to_string(), seen: "OOTRR_NpcHintSeen_01".to_string() };
        assert!(rumors::patch_npc(&mut b, odd.flow, &[], std::slice::from_ref(&odd)).is_err(), "a line the game never says stops the build");
    }

    #[test]
    fn feat_a_generated_seed_lists_its_own_stone_hints_after_every_quest() {
        use crate::settings::{Settings, Value};
        use crate::slice::generate::{generate_data, GenOpts};
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let labels: Vec<String> = crate::hints::stones(&mut rf).unwrap();
        let flags: FlagList = crate::flags_build::load(&mut rf).unwrap();
        for souls in [false, true] {
            let mut s: Settings = Settings::default();
            s.set("shuffle_chests", Value::s("all")).unwrap();
            s.set(crate::enemy_souls::SETTING, Value::Bool(souls)).unwrap();
            s.set(crate::kaepora::SETTING, Value::Bool(souls)).unwrap();
            let s: Settings = s.finish().unwrap();
            let seed: SeedFile = SeedFile::parse(&generate_data(&d, &s, "quest hints", &GenOpts::default()).unwrap().seed_file.to_text()).unwrap();
            let p: crate::slice::support::Plan = crate::slice::support::plan(&seed.settings().unwrap().settings).unwrap();
            let said: Vec<(String, Said)> = crate::hints::assign(&d, &seed, &labels).unwrap();
            let plain: Log = log(&d, &seed, &p).unwrap();
            let with: Log = log_with_hints(&d, &seed, &p, &said, &flags, &BM::new()).unwrap();
            assert!(plain.stones.is_empty());
            let links: Vec<crate::kaepora::Link> = if souls { crate::kaepora::chain(&d, &seed) } else { Vec::new() };
            assert_eq!(links.len() > 5, souls);
            let (quests, owls): (&[Card], &[Card]) = plain.cards.split_at(plain.cards.len() - links.len());
            assert!(!quests.iter().any(|c| rumors::is_owl(c) || rumors::is_hint(c)));
            assert_eq!(owls, rumors::owl_cards(&links).unwrap());
            assert_eq!(with.cards[..quests.len()], *quests);
            let (hints, last): (&[Card], &[Card]) = with.cards[quests.len()..].split_at(with.cards.len() - plain.cards.len());
            assert_eq!(last, owls);
            assert!(with.npcs.is_empty() && !with.cards.iter().any(|c| c.id.starts_with("OOTRR_NpcHint_")), "no character hint is on");
            let stones: usize = said.iter().filter(|(_, s)| !matches!(s, Said::Joke(_)) && !matches!(s, Said::Item(t) if t.kind == crate::hints::HintKind::Junk)).count();
            assert!(hints.len() > 5 && hints.iter().all(rumors::is_hint), "{} cards", hints.len());
            assert!(with.stones.len() <= stones, "{} of {stones} stones", with.stones.len());
            for (head, all) in [("way of the hero", said.iter().filter_map(|(_, s)| if let Said::Hero(a) = s { Some(a) } else { None }).collect::<BS<&String>>()), ("foolish choice", said.iter().filter_map(|(_, s)| if let Said::Fool(a) = s { Some(a) } else { None }).collect())] {
                let cards: Vec<&Card> = hints.iter().filter(|c| c.heading.replace('\n', " ").contains(head)).collect();
                assert_eq!(cards.len(), all.len(), "{head}: {all:?}");
                let leaving: usize = cards.iter().filter(|c| !c.any.is_empty()).count();
                assert!(if head == "foolish choice" { leaving == 0 } else { leaving > 0 }, "{head}: {leaving} of {}", cards.len());
            }
            let base: Vec<u8> = staged_list(&rf.read_zs(LIST).unwrap());
            let mut y: Byml = Byml::parse(&if souls { crate::enemy_souls::flags::add_flags_mode(&base, p.enemy_souls_mode, &[]).unwrap() } else { base }).unwrap();
            add_flags(&mut y, &with.cards).unwrap();
            check_flags(&y, &with.cards).unwrap();
        }
    }
}
