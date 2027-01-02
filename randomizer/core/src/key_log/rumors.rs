use std::collections::{BTreeMap as BM, BTreeSet as BS};

use super::any_of::AnyOf;
use super::at_least::AtLeast;
use super::card::{Card, Kind as Ck, BODY_CHARS, BODY_ROWS, HEADING_CHARS, LINE_CHARS, OURS, STEP};
use super::{mark, progress, CHALLENGE, GAME_DATA, PREFIX};
use crate::ap::export::Detect;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Actor, Bf, Case, Cont, Entry, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::flags::{hash_name, FlagList};
use crate::hints::mix::{stone_area, Spots};
use crate::hints::got::{message, said, ALTAR_FLOW, ALTAR_LABEL as GOT_ALTAR, LABEL, TALKS};
use crate::hints::{red, wrap_to, Hint, HintKind, Said, Told, STONES, WIDTH};
use crate::kaepora::{label, Link, OWL};
use crate::logic_items::ItemId;
use crate::msbt::{from_markup, to_markup, Tok};
use crate::npc_hints::{fountain, visible, Tale, FAIRIES, FROG_INVITES, HI as RED, LO as OFF, PAGE, SKULL_KIDS};
use crate::npc_hints::{ALTAR_FILE, ALTAR_NAME, BEARDED_ADULT_FILE, BEARDED_CHILD_FILE, DIARY_ADULT, DIARY_CHILD, FAIRY_FILE, FROG_FILE, SARIA_SCENE_FILE, SKULL_FILE, SKULL_NAME, SON_FILE};
use crate::slice::data::{Data, Item};
use crate::world::{Placement, World};

pub const UPDATE: &str = "OOTRRHintUpdate";
pub const STONE_FLOW: &str = "GossipStone";
const SEEN: &str = "OOTRR_HintSeen_";
const ACTIVE: &str = "OOTRR_HintActive_";
pub const OWL_UPDATE: &str = "OOTRRKaeporaUpdate";
const OWL_SEEN: &str = "OOTRR_KaeporaSeen_";
const OWL_ACTIVE: &str = "OOTRR_KaeporaActive_";
const OWL_NAME: &str = "Kaepora";
pub const NPC_UPDATE: &str = "OOTRRNpcHintUpdate";
const NPC_SEEN: &str = "OOTRR_NpcHintSeen_";
const NPC_ACTIVE: &str = "OOTRR_NpcHintActive_";
const TEXTS: &str = "EventFlowMsg/";
const FROG_FLOW: &str = "Animal_Frog_Blue";
const STARTER: &str = "Npc_EventStarter";
const TALK: &str = "EventTalkWithInstanceNameLabel";
const WHICH: &str = "EventQueryGossipStoneCheckInstanceName";
const SOLD: &str = "Shop_SoldNum.";
const STONE: &str = "Gossip Stone";
const OUTSIDE: &str = "the area outside ";
const TRAIL: &str = "Death Mountain Trail";

const AREAS: [(&str, &str); 18] = [
    ("DEATH_MOUNTAIN_CRATER", "Death Mountain Crater"),
    ("DEATH_MOUNTAIN_TRAIL", TRAIL),
    ("DESERT_COLOSSUS", "the Desert Colossus"),
    ("DODONGO_CAVERN", "Dodongo's Cavern"),
    ("GERUDO_VALLEY", "Gerudo Valley"),
    ("GORON_CITY", "Goron City"),
    ("GRAVEYARD", "the Graveyard"),
    ("HYRULE_CASTLE", "Hyrule Castle"),
    ("HYRULE_FIELD", "Hyrule Field"),
    ("HYRULE_MARKET", "Hyrule Market"),
    ("KAKARIKO_VILLAGE", "Kakariko Village"),
    ("KOKIRI_FOREST", "Kokiri Forest"),
    ("LAKE_HYLIA", "Lake Hylia"),
    ("LOST_WOOD", "the Lost Woods"),
    ("SACRED_FOREST_MEADOW", "the Sacred Forest Meadow"),
    ("ZORA_DOMAIN", "Zora's Domain"),
    ("ZORA_FOUNTAIN", "Zora's Fountain"),
    ("ZORA_RIVER", "Zora's River"),
];

const SHORT: [(&str, &str); 9] = [
    ("Death Mountain Crater", "Death Mtn Crater"),
    (TRAIL, "Death Mtn Trail"),
    ("Dodongo's Cavern", "Dodongo Cavern"),
    ("Jabu Jabu's Belly", "Jabu Jabu"),
    ("the area outside Ganon's Castle", "Outside Ganon's"),
    ("the Bottom of the Well", "Bottom of Well"),
    ("the Gerudo Training Ground", "Training Ground"),
    ("the Haunted Wasteland", "Wasteland"),
    ("the Sacred Forest Meadow", "Sacred Meadow"),
];

const WORN: [(&str, &str); 13] = [
    ("Kokiri Sword", "IsGet.Weapon_Sword_Kokiri"),
    ("Master Sword", crate::master_sword::GOT),
    ("Giants Knife", "IsGet.Weapon_Sword_Giant"),
    ("Biggoron Sword", "IsGet.Weapon_Sword_Biggoron"),
    ("Mirror Shield", "IsGet.Weapon_Shield_Mirror"),
    ("Lens of Truth", "IsGet.Armor_GlassTruth"),
    ("Iron Boots", "IsGet.Armor_Adult_HeavyBoot"),
    ("Hover Boots", "IsGet.Armor_Adult_HoverBoot"),
    ("Keaton Mask", "IsGet.Armor_Child_Mask_Keaton"),
    ("Skull Mask", "IsGet.Armor_Child_Mask_Skull"),
    ("Spooky Mask", "IsGet.Armor_Child_Mask_Spooky"),
    ("Bunny Hood", "IsGet.Armor_Child_Mask_Bunny"),
    ("Mask of Truth", "IsGet.Armor_Child_Mask_Truth"),
];

const UNIQUE: [&str; 24] = [
    "Boomerang",
    "Megaton Hammer",
    "Dins Fire",
    "Farores Wind",
    "Nayrus Love",
    "Fire Arrows",
    "Ice Arrows",
    "Light Arrows",
    "Stone of Agony",
    "Gerudo Membership Card",
    "Rutos Letter",
    "Weird Egg",
    "Zeldas Letter",
    "Pocket Egg",
    "Pocket Cucco",
    "Cojiro",
    "Odd Mushroom",
    "Odd Potion",
    "Poachers Saw",
    "Broken Sword",
    "Prescription",
    "Eyeball Frog",
    "Eyedrops",
    "Claim Check",
];
const UNIQUE_KINDS: [&str; 2] = ["Song", "DungeonReward"];

#[derive(Default)]
pub struct Made {
    pub cards: Vec<Card>,
    pub stones: BM<u32, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub flow: &'static str,
    pub file: &'static str,
    pub label: String,
    pub seen: String,
}

pub struct Source<'a> {
    d: &'a Data,
    flags: &'a FlagList,
    detect: Detect,
    shared: BS<String>,
    copies: BM<String, usize>,
    start: BM<String, usize>,
    heroes: BM<String, Spots>,
}

impl<'a> Source<'a> {
    pub fn new(d: &'a Data, flags: &'a FlagList, w: &World, pl: &Placement, heroes: BM<String, Spots>) -> Res<Source<'a>> {
        let detect: Detect = Detect::load()?;
        let shared: BS<String> = detect.shared(d)?;
        let name = |i: ItemId| -> String { w.items.names[i].clone() };
        let mut copies: BM<String, usize> = BM::new();
        for i in w.real.iter().filter_map(|l| pl.get(*l)).map(name).chain(crate::slice::data::away().items.into_iter().map(|(i, _)| i)) {
            *copies.entry(i).or_default() += 1;
        }
        let mut start: BM<String, usize> = BM::new();
        for (i, n) in &w.start {
            *start.entry(name(*i)).or_default() += *n as usize;
        }
        Ok(Source { d, flags, detect, shared, copies, start, heroes })
    }

    fn is(&self, flag: &str, ty: &str) -> bool {
        self.flags.by_hash(u64::from(hash_name(flag))).is_some_and(|f| f.ty == ty)
    }

    fn exact(&self, loc: &str) -> Res<Vec<String>> {
        let (found, _): (BS<String>, BS<String>) = self.detect.of(self.d, loc)?;
        if crate::enemy_insanity::check::is_check(loc) {
            return Ok(found.into_iter().collect());
        }
        let reads = |f: &String| -> bool { !self.shared.contains(f) && self.is(f, if f.starts_with(SOLD) { "Int" } else { "Bool" }) };
        Ok(found.into_iter().filter(reads).collect())
    }

    fn held(&self, raw: &str) -> Option<String> {
        let had: usize = self.start.get(raw).copied().unwrap_or(0);
        let all: usize = had + self.copies.get(raw).copied().unwrap_or(0).max(1);
        if let Some(family) = self.d.family(raw) {
            let tier: &str = crate::progressive::owners(family).ok()?.get(all - 1)?;
            return Some(format!("IsGet.{tier}")).filter(|f| self.is(f, "Bool"));
        }
        if all > 1 {
            return None;
        }
        if let Some(b) = crate::enemy_souls::of_item(raw).or_else(|| crate::boss_souls::of_item(raw)) {
            return Some(b.flag.to_string());
        }
        let i: &Item = self.d.item(raw)?;
        let own = || -> Option<String> { i.actor.as_ref().filter(|_| UNIQUE.contains(&raw) || UNIQUE_KINDS.contains(&i.kind.as_str())).map(|a| format!("IsGet.{a}")) };
        WORN.iter().find(|(n, _)| *n == raw).map(|(_, f)| f.to_string()).or_else(own).filter(|f| self.is(f, "Bool"))
    }
}

pub fn is_hint(c: &Card) -> bool {
    c.unlock.as_deref().is_some_and(|u| u.starts_with(ACTIVE) || u.starts_with(SEEN))
}

pub fn is_owl(c: &Card) -> bool {
    c.unlock.as_deref().is_some_and(|u| u.starts_with(OWL_ACTIVE))
}

pub fn flags(cards: &[Card]) -> Vec<String> {
    let reads = |c: &Card| -> Vec<String> { c.any.iter().flat_map(AnyOf::reads).chain(c.unlock.clone()).collect() };
    let all: BS<String> = cards.iter().flat_map(reads).filter(|f| [SEEN, OWL_SEEN, NPC_SEEN].iter().any(|s| f.starts_with(s))).collect();
    all.into_iter().collect()
}

fn area(label: &str) -> Res<&'static str> {
    let key: &str = stone_area(label);
    AREAS.iter().find(|(k, _)| *k == key).map(|(_, name)| *name).ok_or_else(|| E::Msg(format!("key log: no area name for the gossip stone {label}")))
}

fn title(place: Option<&str>) -> String {
    let at: &str = place.map_or(STONE, |a| SHORT.iter().find(|(n, _)| *n == a).map_or_else(|| a.strip_prefix("the ").unwrap_or(a), |(_, s)| *s));
    format!("Hint: {at}")
}

fn within(place: &str) -> &'static str {
    if place == TRAIL { "on" } else { "in" }
}

fn intro(place: Option<&str>) -> String {
    let at: String = place.map(|p| format!(" {} {p}", within(p))).unwrap_or_default();
    format!("A {STONE}{at} whispered:")
}

fn keep_red(rows: &[String]) -> String {
    let mut open: bool = false;
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        let head: &str = if open { RED } else { "" };
        open = match (r.rfind(RED), r.rfind(OFF)) {
            (None, None) => open,
            (on, off) => on > off,
        };
        out.push(format!("{head}{r}{}", if open { OFF } else { "" }));
    }
    out.join("\n")
}

fn quote(text: &str, width: usize) -> String {
    keep_red(&wrap_to(&format!("\"{text}\""), width))
}

fn heading(t: &Told) -> String {
    let (word, place): (&str, &str) = match t.place.strip_prefix(OUTSIDE) {
        Some(x) => ("outside", x),
        None => (within(&t.place), &t.place),
    };
    let at: String = format!(" {word} {}", red(place));
    let name: &str = if t.item.contains("Link") { "a hidden soul" } else { &t.item };
    let (item, short): (String, String) = (red(name), red(&name.replace("Progressive ", "")));
    let fits = |s: &String| -> bool { visible(s) <= LINE_CHARS };
    [format!("Find {item}{at}"), format!("Find {short}{at}"), format!("Find {short}")].into_iter().find(fits).unwrap_or_else(|| format!("Find an item{at}"))
}

fn blank(id: String) -> Card {
    Card {
        id,
        kind: Ck::Single,
        title: String::new(),
        body: String::new(),
        heading: String::new(),
        lines: Vec::new(),
        step: STEP,
        intro: false,
        done: None,
        unlock: None,
        quiet_done: true,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
    }
}

fn watch<'a>(c: &mut Card, spots: impl IntoIterator<Item = (&'a String, &'a String)>, src: &Source) -> Res<Option<String>> {
    let mut wants: BS<String> = BS::new();
    for (n, (loc, raw)) in spots.into_iter().enumerate() {
        let mut reads: Vec<String> = Vec::new();
        for (i, f) in src.exact(loc)?.into_iter().enumerate() {
            if f.starts_with(SOLD) {
                let name: String = format!("{}_Sold_{n}_{i}_Exp", c.id);
                c.least.push(AtLeast::new(&name, &f, 1));
                reads.push(name);
            } else {
                reads.push(f);
            }
        }
        let want: String = match reads.as_slice() {
            [] => match src.held(raw) {
                Some(f) => f,
                None => return Ok(None),
            },
            [one] => one.clone(),
            many => {
                let name: String = format!("{}_Spot_{n}_Exp", c.id);
                c.any.push(AnyOf::new(&name, &many.iter().map(String::as_str).collect::<Vec<&str>>()));
                name
            }
        };
        wants.insert(want);
    }
    if wants.len() < 2 {
        return Ok(wants.pop_first());
    }
    let name: String = format!("{}_Got_Exp", c.id);
    c.any.push(AnyOf::all(&name, &wants.iter().map(String::as_str).collect::<Vec<&str>>()));
    Ok(Some(name))
}

fn rank(s: &Said) -> Option<u8> {
    match s {
        Said::Item(t) if matches!(t.kind, HintKind::Important | HintKind::Soul) => Some(0),
        Said::Hero(_) => Some(1),
        Said::Fool(_) => Some(2),
        Said::Item(_) | Said::Joke(_) => None,
    }
}

fn told(said: &[(String, Said)]) -> Vec<(&Said, Vec<usize>)> {
    let mut out: Vec<(&Said, Vec<usize>)> = Vec::new();
    for (n, (_, s)) in said.iter().enumerate().filter(|(_, (_, s))| rank(s).is_some()) {
        match out.iter_mut().find(|(o, _)| *o == s) {
            Some((_, at)) => at.push(n),
            None => out.push((s, vec![n])),
        }
    }
    out.sort_by_key(|(s, _)| rank(s));
    out
}

fn watch_hero(c: &mut Card, area: &str, src: &Source) -> Res<Option<String>> {
    let Some(spots) = src.heroes.get(area) else { return Ok(None) };
    let got: Option<String> = watch(c, spots.iter().map(|(loc, raw)| (loc, raw)), src)?;
    if got.is_none() {
        c.any.clear();
        c.least.clear();
    }
    Ok(got)
}

fn show_until(c: &mut Card, active: String, seen: &str, got: String) {
    c.any.push(AnyOf { unset: vec![got], ..AnyOf::all(&active, &[seen]) });
    c.unlock = Some(active);
}

fn only_colors(text: &str) -> Res<String> {
    let kept: Vec<Tok> = from_markup(text)?.into_iter().filter(|t| matches!(t, Tok::Text(_) | Tok::Code { grp: 0, kind: 3, .. })).collect();
    Ok(to_markup(&kept))
}

fn owl_body(text: &str) -> Res<String> {
    told_body(&format!("{OWL_NAME} Gaebora"), text, WIDTH)
}

fn told_lead(who: &str) -> String {
    match who {
        ALTAR_NAME => "The Temple Altar reads:".to_string(),
        "Dampé's Diary" => "Dampé's Diary reads:".to_string(),
        SKULL_NAME => "The Skulltula family said:".to_string(),
        _ => format!("{who} said:"),
    }
}

fn told_body(who: &str, text: &str, width: usize) -> Res<String> {
    let text: String = only_colors(&text.replace(PAGE, "|"))?;
    let pages: Vec<&str> = text.split('|').collect();
    let room: usize = BODY_ROWS - 1;
    let rows_of = |p: &[&str]| -> Vec<String> { wrap_to(&format!("\"{}\"", p.join(" ")), width) };
    let told: &[&str] = pages.get(1..).filter(|p| !p.is_empty()).unwrap_or(&pages);
    let fits = |r: &Vec<String>| -> bool { r.len() <= room };
    let rows: Vec<String> = [rows_of(&pages), rows_of(told)].into_iter().find(fits).unwrap_or_else(|| rows_of(&told[..1]).into_iter().take(room).collect());
    Ok(format!("{}\n{}", told_lead(who), keep_red(&rows)))
}

fn same_flow(file: &'static str) -> &'static str {
    file.trim_start_matches(TEXTS).trim_end_matches(".msbt")
}

fn npc_flows(file: &'static str, label: &str) -> Vec<&'static str> {
    if let Some(t) = TALKS.iter().find(|t| t.file == file) {
        return vec![t.flow];
    }
    match file {
        ALTAR_FILE => vec![ALTAR_FLOW],
        SKULL_FILE => vec![crate::skull_dad::FLOW, crate::skull_repeat::FLOW],
        FROG_FILE if label == FROG_INVITES[0] => vec![FROG_FLOW],
        FAIRY_FILE => FAIRIES.iter().filter(|(_, price, first)| label == *first || label.contains(price)).map(|(loc, _, _)| fountain(loc)).collect(),
        _ => vec![same_flow(file)],
    }
}

pub fn npc_files() -> Vec<String> {
    let own: [&'static str; 7] = [BEARDED_CHILD_FILE, BEARDED_ADULT_FILE, SON_FILE, SARIA_SCENE_FILE, DIARY_ADULT, DIARY_CHILD, FROG_FILE];
    let mut flows: BS<&str> = own.into_iter().chain(SKULL_KIDS.iter().map(|k| k.0)).map(same_flow).collect();
    flows.extend(TALKS.iter().map(|t| t.flow));
    flows.extend([ALTAR_FLOW, crate::skull_dad::FLOW, crate::skull_repeat::FLOW, FROG_FLOW]);
    flows.extend(FAIRIES.iter().map(|(loc, _, _)| fountain(loc)));
    flows.into_iter().map(|f| format!("Event/EventFlow/{f}.bfevfl.zs")).collect()
}

fn says(m: &str, l: &Line) -> bool {
    m == message(l.file, &l.label) || m == message(l.file, &format!("{LABEL}{}", l.label)) || (l.file == ALTAR_FILE && m.starts_with(&message(ALTAR_FILE, GOT_ALTAR)))
}

pub fn npc_cards(tales: &[Tale], src: &Source) -> Res<(Vec<Card>, Vec<Line>)> {
    let (mut cards, mut lines): (Vec<Card>, Vec<Line>) = (Vec::new(), Vec::new());
    for t in tales {
        let n: usize = cards.len() + 1;
        let seen: String = format!("{NPC_SEEN}{n:02}");
        let mut c: Card = blank(format!("{OURS}NpcHint_{n:02}"));
        let got: Option<String> = match &t.done {
            Some(flag) => Some(flag.clone()),
            None => watch(&mut c, t.told.locations.iter().map(|l| (l, &t.told.raw)), src)?,
        };
        let Some(got) = got else { continue };
        c.title = title(Some(t.giver));
        c.body = told_body(t.giver, &t.text, BODY_CHARS)?;
        c.heading = heading(&t.told);
        show_until(&mut c, format!("{NPC_ACTIVE}{n:02}_Exp"), &seen, got);
        for (file, label) in &t.lines {
            lines.extend(npc_flows(file, label).into_iter().map(|flow| Line { flow, file, label: label.clone(), seen: seen.clone() }));
        }
        cards.push(c);
    }
    Ok((cards, lines))
}

pub fn owl_cards(links: &[Link]) -> Res<Vec<Card>> {
    let mut out: Vec<Card> = Vec::new();
    for (i, l) in links.iter().enumerate() {
        let mut c: Card = blank(format!("{OURS}Kaepora_{i:02}"));
        let hint: Hint = Hint { item: crate::npc_hints::item_phrase(&l.item), place: l.place.clone(), family: None };
        c.title = title(Some(OWL_NAME));
        c.body = owl_body(&l.text)?;
        c.heading = heading(&Told::wanted(&l.item, hint, None));
        show_until(&mut c, format!("{OWL_ACTIVE}{i:02}_Exp"), &format!("{OWL_SEEN}{i:02}"), l.flag.clone());
        out.push(c);
    }
    Ok(out)
}

pub fn cards(said: &[(String, Said)], src: &Source) -> Res<Made> {
    if said.len() > STONES {
        return Err(E::Format("key log: the game has more gossip stones than the stone question knows"));
    }
    let mut made: Made = Made::default();
    for (s, at) in told(said) {
        let n: usize = made.cards.len() + 1;
        let seen: String = format!("{SEEN}{n:02}");
        let mut c: Card = blank(format!("{OURS}Hint_{n:02}"));
        let place: Option<&str> = match at.as_slice() {
            [one] => Some(area(&said[*one].0)?),
            _ => None,
        };
        c.body = intro(place);
        let got: Option<String> = match s {
            Said::Item(t) => {
                let got: Option<String> = watch(&mut c, t.locations.iter().map(|l| (l, &t.raw)), src)?;
                if got.is_none() {
                    continue;
                }
                (c.title, c.heading) = (title(place), heading(t));
                c.body = format!("{}\n{}", c.body, quote(&s.colored(), WIDTH));
                got
            }
            Said::Hero(a) => {
                (c.title, c.heading) = (title(Some(a)), quote(&s.colored(), HEADING_CHARS));
                watch_hero(&mut c, a, src)?
            }
            Said::Fool(a) => {
                (c.title, c.heading) = (title(Some(a)), quote(&s.colored(), HEADING_CHARS));
                None
            }
            Said::Joke(_) => continue,
        };
        match got {
            Some(got) => show_until(&mut c, format!("{ACTIVE}{n:02}_Exp"), &seen, got),
            None => c.unlock = Some(seen.clone()),
        }
        for i in at {
            made.stones.insert(u32::try_from(i).map_err(|_| E::Format("key log: too many gossip stones"))?, seen.clone());
        }
        made.cards.push(c);
    }
    Ok(made)
}

fn add_quest_actor(f: &mut Flow) -> Res<()> {
    if f.actors.iter().any(|a| a.name == CHALLENGE && a.sub.is_empty()) {
        return Ok(());
    }
    let data: Actor = f.actors.iter().find(|a| a.name == GAME_DATA && a.sub.is_empty()).cloned().ok_or_else(|| E::Msg(format!("key log: the flow {} has no game data actor", f.name)))?;
    f.actors.push(Actor { name: CHALLENGE.to_string(), actions: Vec::new(), queries: Vec::new(), ..data });
    Ok(())
}

fn add_update(f: &mut Flow, name: &str, cards: &[&Card]) -> Res<()> {
    add_quest_actor(f)?;
    let pad: u16 = f.entries.first().map(|e| e.pad).unwrap_or(0);
    let mut main: u16 = NONE;
    for c in cards.iter().rev() {
        main = progress(f, c, false, main)?;
    }
    f.entries.push(Entry { name: name.to_string(), subs: Vec::new(), vars: Vec::new(), main, pad });
    Ok(())
}

fn list_call(f: &mut Flow, call: u16) {
    let calls: Vec<usize> = (0..f.entries.len()).filter(|&e| f.reach([f.entries[e].main]).contains(&call)).collect();
    for e in calls {
        f.entries[e].subs.push(call);
    }
}

pub fn patch_owl(b: &mut Bf, cards: &[Card]) -> Res<()> {
    let owls: Vec<&Card> = cards.iter().filter(|c| is_owl(c)).collect();
    if owls.is_empty() {
        return Ok(());
    }
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == OWL).ok_or(E::Format("key log: the owl file has no flow"))?;
    if f.entries.iter().any(|e| e.name == OWL_UPDATE) {
        return Err(E::Format("key log: the owl already updates his hints"));
    }
    add_update(f, OWL_UPDATE, &owls)?;
    let call: u16 = f.push_as(PREFIX, Kind::Sub { next: NONE, params: None, flow: String::new(), entry: OWL_UPDATE.to_string() })?;
    let wait: u16 = settle(f, call)?;
    for i in 0..owls.len() {
        let set: u16 = mark(f, &format!("{OWL_SEEN}{i:02}"), wait)?;
        let line: Option<&mut Kind> = f.events.iter_mut().find(|e| e.name == label(i)).map(|e| &mut e.kind);
        let Some(Kind::Action { next, .. }) = line else {
            return Err(E::Msg(format!("key log: the owl has no line {}", label(i))));
        };
        if *next != NONE {
            return Err(E::Msg(format!("key log: the owl line {} does not end his talk", label(i))));
        }
        *next = set;
    }
    list_call(f, call);
    Ok(())
}

pub fn patch_npc(b: &mut Bf, flow: &str, cards: &[Card], lines: &[Line]) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == flow).ok_or_else(|| E::Msg(format!("key log: no flow {flow}")))?;
    if f.entries.iter().any(|e| e.name == NPC_UPDATE) {
        return Err(E::Msg(format!("key log: {flow} already updates its hints")));
    }
    let lines: Vec<&Line> = lines.iter().filter(|l| l.flow == flow).collect();
    let mut hits: Vec<(usize, (u16, Vec<&str>))> = Vec::new();
    for (i, e) in f.events.iter().enumerate() {
        let (Some(m), Kind::Action { next, .. }) = (said(e), &e.kind) else { continue };
        let seen: BS<&str> = lines.iter().filter(|l| says(m, l)).map(|l| l.seen.as_str()).collect();
        if !seen.is_empty() {
            hits.push((i, (*next, seen.into_iter().collect())));
        }
    }
    for l in &lines {
        let m: String = message(l.file, &l.label);
        if !hits.iter().any(|(i, _)| said(&f.events[*i]) == Some(m.as_str())) {
            return Err(E::Msg(format!("key log: {flow} never says {m}")));
        }
    }
    crate::start_state::slot(f, GAME_DATA, "EventTriggerSetGameDataBool")?;
    let mine: Vec<&Card> = cards.iter().filter(|c| flags(std::slice::from_ref(c)).iter().any(|s| lines.iter().any(|l| l.seen == *s))).collect();
    add_update(f, NPC_UPDATE, &mine)?;
    let mut ways: BM<(u16, Vec<&str>), u16> = BM::new();
    let mut calls: Vec<u16> = Vec::new();
    for (i, key) in hits {
        let to: u16 = match ways.get(&key) {
            Some(to) => *to,
            None => {
                let call: u16 = f.push_as(PREFIX, Kind::Sub { next: key.0, params: None, flow: String::new(), entry: NPC_UPDATE.to_string() })?;
                let mut to: u16 = settle(f, call)?;
                for flag in key.1.iter().rev() {
                    to = mark(f, flag, to)?;
                }
                calls.push(call);
                ways.insert(key, to);
                to
            }
        };
        if let Kind::Action { next, .. } = &mut f.events[i].kind {
            *next = to;
        }
    }
    for call in calls {
        list_call(f, call);
    }
    Ok(())
}

fn settle(f: &mut Flow, next: u16) -> Res<u16> {
    let (actor, act): (u16, u16) = crate::start_state::slot(f, "EventSystemActor", "EventWait")?;
    let items: Vec<(String, Val)> = vec![("IsWaitEnd".to_string(), Val::Bool(1)), ("Frames".to_string(), Val::Int(1))];
    f.push_as(PREFIX, Kind::Action { next, actor, act, params: Some(Cont { items }) })
}

pub fn patch(b: &mut Bf, cards: &[Card], stones: &BM<u32, String>) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == STONE_FLOW).ok_or(E::Format("key log: the gossip stone file has no flow"))?;
    if f.entries.iter().any(|e| e.name == UPDATE) {
        return Err(E::Format("key log: the gossip stones already update the hints"));
    }
    let talks = |k: &Kind| -> bool { matches!(k, Kind::Action { actor, act, .. } if f.actors.get(usize::from(*actor)).is_some_and(|a| a.name == STARTER && a.actions.get(usize::from(*act)).is_some_and(|x| x == TALK))) };
    let hits: Vec<usize> = (0..f.events.len()).filter(|&i| talks(&f.events[i].kind)).collect();
    let [at] = hits.as_slice() else {
        return Err(E::Msg(format!("key log: expected one gossip stone hint talk, found {}", hits.len())));
    };
    let Kind::Action { next: after, .. } = f.events[*at].kind else {
        return Err(E::Format("key log: the gossip stone hint talk is not an action"));
    };
    add_update(f, UPDATE, &cards.iter().filter(|c| is_hint(c)).collect::<Vec<&Card>>())?;
    let call: u16 = f.push_as(PREFIX, Kind::Sub { next: after, params: None, flow: String::new(), entry: UPDATE.to_string() })?;
    let wait: u16 = settle(f, call)?;
    let mut sets: BM<&str, u16> = BM::new();
    for flag in stones.values().collect::<BS<&String>>() {
        sets.insert(flag, mark(f, flag, wait)?);
    }
    let to = |n: &u32| -> u16 { stones.get(n).and_then(|flag| sets.get(flag.as_str())).copied().unwrap_or(after) };
    let cases: Vec<Case> = (0..=STONES as u32).map(|val| Case { val, ev: to(&val) }).collect();
    let (actor, query): (u16, u16) = crate::start_state::query_slot(f, STARTER, WHICH)?;
    let ask: u16 = f.push_as(PREFIX, Kind::Switch { actor, query, cases, params: None })?;
    for (i, e) in f.events.iter_mut().enumerate() {
        let told: bool = i == *at || crate::hints::got::is_green_stone(e);
        if let Kind::Action { next, .. } = &mut e.kind
            && told
        {
            *next = ask;
        }
    }
    list_call(f, call);
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::super::card::{check_all, HEADING_ROWS, TITLE_CHARS};
    use super::*;
    use crate::hints::SKIP;
    use crate::npc_hints::{tales, Kind as Npc, Opts, GIVERS};
    use crate::settings::seed::SeedFile;

    fn bare(text: &str) -> String {
        text.replace(RED, "").replace(OFF, "").replace('\n', " ")
    }

    fn assert_fits(text: &str, rows: usize, chars: usize) {
        assert!(text.lines().count() <= rows && text.lines().all(|r| visible(r) <= chars), "{text}");
        assert!(text.contains(RED) && text.lines().all(|r| r.matches(RED).count() == r.matches(OFF).count() && r.rfind(RED) <= r.rfind(OFF)), "{text}");
        assert_eq!(to_markup(&from_markup(text).unwrap()), text);
        assert!(!bare(text).contains(['{', '}', '|']), "{text}");
    }

    pub const CHESTS: [&str; 4] = ["KF Midos Top Left Chest", "KF Midos Top Right Chest", "KF Midos Bottom Left Chest", "KF Midos Bottom Right Chest"];
    const POT: &str = "LLR Talons House Pot 1";

    pub fn list() -> FlagList {
        let p: std::path::PathBuf = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/flags.json");
        crate::flags::from_json(&crate::json::parse(&std::fs::read_to_string(p).unwrap()).unwrap()).unwrap()
    }

    pub fn source<'a>(d: &'a Data, flags: &'a FlagList, copies: &[(&str, usize)], start: &[(&str, usize)]) -> Source<'a> {
        let detect: Detect = Detect::load().unwrap();
        let shared: BS<String> = detect.shared(d).unwrap();
        let of = |v: &[(&str, usize)]| -> BM<String, usize> { v.iter().map(|(k, n)| (k.to_string(), *n)).collect() };
        Source { d, flags, detect, shared, copies: of(copies), start: of(start), heroes: BM::new() }
    }

    pub fn heroes(area: &str, spots: &[(&str, &str)]) -> BM<String, Spots> {
        BM::from([(area.to_string(), spots.iter().map(|(l, i)| (l.to_string(), i.to_string())).collect())])
    }

    pub fn with<'a>(src: Source<'a>, heroes: BM<String, Spots>) -> Source<'a> {
        Source { heroes, ..src }
    }

    pub fn links() -> Vec<Link> {
        let link = |item: &str, flag: &str| -> Link { Link { item: item.to_string(), place: "Zora's Domain".to_string(), flag: flag.to_string(), text: crate::kaepora::told(item, "Zora's Domain") } };
        vec![link("Boomerang", "IsGet.Item_Boomerang"), link("Megaton Hammer", "IsGet.Item_Hammer"), link("Progressive Hookshot", "IsGet.Item_Hookshot")]
    }

    pub fn hint(kind: HintKind, raw: &str, place: &str, locs: &[&str]) -> Said {
        let mut t: Told = Told::new(kind, raw, Hint::own(raw, place.to_string(), false), None);
        t.locations = locs.iter().map(|l| l.to_string()).collect();
        Said::Item(t)
    }

    pub fn on(v: Vec<(&str, Said)>) -> Vec<(String, Said)> {
        v.into_iter().map(|(l, s)| (l.to_string(), s)).collect()
    }

    pub fn chest_flag(d: &Data, loc: &str) -> String {
        let f: BS<String> = Detect::load().unwrap().of(d, loc).unwrap().0;
        assert_eq!(f.len(), 1, "{loc}");
        f.into_iter().next().unwrap()
    }

    fn wants(c: &Card) -> Vec<String> {
        let (active, rest): (&AnyOf, &[AnyOf]) = c.any.split_last().unwrap();
        assert_eq!(c.unlock.as_ref(), Some(&active.name));
        assert!(active.and && active.flags.len() == 1 && active.flags[0].starts_with(SEEN), "{active:?}");
        let [got] = active.unset.as_slice() else { panic!("{active:?}") };
        rest.iter().find(|a| a.and && a.name == *got).map_or_else(|| vec![got.clone()], |a| a.flags.clone())
    }

    #[test]
    fn feat_only_important_and_soul_hints_become_cards_and_a_doubled_hint_is_one() {
        use HintKind::{Important, Junk, Soul};
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let bow: Said = hint(Important, "Progressive Hookshot", "Kokiri Forest", &[CHESTS[0]]);
        let said: Vec<(String, Said)> = on(vec![
            ("GOSSIP_GORON_CITY_01", Said::Joke("Behind you.")),
            ("GOSSIP_HYRULE_MARKET_01", bow.clone()),
            ("GOSSIP_KOKIRI_FOREST_01", hint(Junk, "Rupees (5)", "Kokiri Forest", &[CHESTS[1]])),
            ("GOSSIP_LAKE_HYLIA_01", bow),
            ("GOSSIP_SACRED_FOREST_MEADOW_01", hint(Soul, "Queen Gohma Soul", "Kokiri Forest", &[CHESTS[2]])),
            ("GOSSIP_ZORA_RIVER_02", hint(Important, "Megaton Hammer", "Lake Hylia", &[])),
        ]);
        let m: Made = cards(&said, &src).unwrap();
        check_all(&m.cards).unwrap();
        let seen = |n: u32| -> String { format!("OOTRR_HintSeen_{n:02}") };
        assert_eq!(m.stones, BM::from([(1, seen(1)), (3, seen(1)), (4, seen(2))]));
        assert_eq!(flags(&m.cards), [seen(1), seen(2)]);
        let [one, two] = m.cards.as_slice() else { panic!("{} cards", m.cards.len()) };
        assert!(m.cards.iter().all(|c| c.kind == Ck::Single && c.done.is_none() && c.quiet_done && is_hint(c) && c.lines.is_empty()));
        assert_eq!((one.id.as_str(), one.title.as_str(), one.unlock.as_deref()), ("OOTRR_Hint_01", "Hint: Gossip Stone", Some("OOTRR_HintActive_01_Exp")));
        assert_eq!(one.any, [AnyOf { unset: vec![chest_flag(&d, CHESTS[0])], ..AnyOf::all("OOTRR_HintActive_01_Exp", &[&seen(1)]) }]);
        assert_eq!(one.body, "A Gossip Stone whispered:\n\"They say that {0.3:0000}a grappling tool{0.3:ffff} lies in {0.3:0000}Kokiri Forest{0.3:ffff}.\"");
        assert_eq!(one.heading, "Find {0.3:0000}a grappling tool{0.3:ffff} in {0.3:0000}Kokiri Forest{0.3:ffff}");
        assert_eq!((two.id.as_str(), two.title.as_str()), ("OOTRR_Hint_02", "Hint: Sacred Meadow"));
        assert!(two.body.starts_with("A Gossip Stone in the Sacred Forest Meadow whispered:\n\"They say that "), "{}", two.body);
        assert_eq!((wants(one), wants(two)), (vec![chest_flag(&d, CHESTS[0])], vec![chest_flag(&d, CHESTS[2])]));
    }

    #[test]
    fn feat_a_way_of_the_hero_area_is_one_card_until_every_pivotal_spot_is_done() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let hero = || -> Said { Said::Hero("the Lost Woods".to_string()) };
        let said: Vec<(String, Said)> = on(vec![
            ("GOSSIP_GORON_CITY_01", hero()),
            ("GOSSIP_LAKE_HYLIA_01", hero()),
            ("GOSSIP_ZORA_RIVER_01", hint(HintKind::Important, "Bow", "Kokiri Forest", &CHESTS[3..])),
        ]);
        let made = |spots: &[(&str, &str)]| -> Made {
            let m: Made = cards(&said, &with(source(&d, &l, &[("Bottle", 3)], &[]), heroes("the Lost Woods", spots))).unwrap();
            check_all(&m.cards).unwrap();
            m
        };
        let m: Made = made(&[(CHESTS[0], "Bow"), (CHESTS[1], "Bottle"), (POT, "Megaton Hammer")]);
        let seen = |n: u32| -> String { format!("OOTRR_HintSeen_{n:02}") };
        assert_eq!(m.stones, BM::from([(0, seen(2)), (1, seen(2)), (2, seen(1))]), "an item hint keeps its number");
        let [_, c] = m.cards.as_slice() else { panic!("{} cards", m.cards.len()) };
        assert_eq!((c.title.as_str(), c.body.as_str(), c.unlock.as_deref()), ("Hint: Lost Woods", "A Gossip Stone whispered:", Some("OOTRR_HintActive_02_Exp")));
        assert_eq!(c.heading, "\"They say that {0.3:0000}the Lost Woods{0.3:ffff} is on the way of the\nhero.\"");
        assert_eq!(wants(c), ["IsGet.Item_Hammer".to_string(), chest_flag(&d, CHESTS[0]), chest_flag(&d, CHESTS[1])]);
        for spots in [&[][..], &[(CHESTS[0], "Bow"), (POT, "Bottle")]] {
            let c: Card = made(spots).cards.remove(1);
            assert_eq!(c.unlock, Some(seen(2)), "a spot nothing shows keeps the card up");
            assert!(c.any.is_empty() && c.least.is_empty() && is_hint(&c));
        }
        assert_eq!(flags(&made(&[]).cards), [seen(1), seen(2)]);
        let one: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", hero())]), &source(&d, &l, &[], &[])).unwrap();
        assert_eq!(one.cards[0].body, "A Gossip Stone in Goron City whispered:");
        assert_eq!(one.cards[0].title, "Hint: Lost Woods");
    }

    #[test]
    fn feat_a_foolish_area_is_one_card_that_stays_once_read() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let fool = || -> Said { Said::Fool("the Gerudo Training Ground".to_string()) };
        let said: Vec<(String, Said)> = on(vec![("GOSSIP_GORON_CITY_01", fool()), ("GOSSIP_LAKE_HYLIA_01", fool()), ("GOSSIP_ZORA_RIVER_01", Said::Fool("Lake Hylia".to_string()))]);
        let m: Made = cards(&said, &source(&d, &l, &[], &[])).unwrap();
        check_all(&m.cards).unwrap();
        let seen = |n: u32| -> String { format!("OOTRR_HintSeen_{n:02}") };
        assert_eq!(m.stones, BM::from([(0, seen(1)), (1, seen(1)), (2, seen(2))]));
        assert_eq!(flags(&m.cards), [seen(1), seen(2)]);
        for (c, n) in m.cards.iter().zip(1..) {
            assert_eq!((&c.unlock, &c.done), (&Some(seen(n)), &None));
            assert!(c.any.is_empty() && is_hint(c));
        }
        assert_eq!(m.cards.iter().map(|c| c.title.as_str()).collect::<Vec<&str>>(), ["Hint: Training Ground", "Hint: Lake Hylia"]);
        assert_eq!(m.cards.iter().map(|c| c.body.as_str()).collect::<Vec<&str>>(), ["A Gossip Stone whispered:", "A Gossip Stone in Zora's River whispered:"]);
        assert_eq!(m.cards[1].heading, "\"They say that clearing {0.3:0000}Lake Hylia{0.3:ffff} is a foolish\nchoice.\"");
    }

    #[test]
    fn feat_every_hinted_area_has_its_own_short_title_and_its_text_fits() {
        let areas: Vec<&str> = crate::hints::area::AREAS.iter().map(|(a, _)| *a).collect();
        let titles: BS<String> = areas.iter().map(|a| title(Some(a))).collect();
        assert_eq!(titles.len(), areas.len());
        assert!(titles.iter().all(|t| t.chars().count() <= TITLE_CHARS), "{titles:?}");
        for a in areas {
            for s in [Said::Hero(a.to_string()), Said::Fool(a.to_string())] {
                let h: String = quote(&s.colored(), HEADING_CHARS);
                assert_fits(&h, HEADING_ROWS, HEADING_CHARS);
                assert_eq!(bare(&h), format!("\"{}\"", s.text()));
            }
        }
    }

    #[test]
    fn feat_a_name_broken_over_two_rows_is_red_on_both() {
        let s: Said = Said::Hero("the area outside Ganon's Castle and its moat".to_string());
        assert_eq!(quote(&s.colored(), HEADING_CHARS), "\"They say that {0.3:0000}the area outside Ganon's Castle and its{0.3:ffff}\n{0.3:0000}moat{0.3:ffff} is on the way of the hero.\"");
        let b: String = owl_body("Hoo!{5.0}|Know this: {0.3:0000}the Hover Boots{0.3:ffff} awaits you in {0.3:0000}the area outside Ganon's Castle{0.3:ffff}.").unwrap();
        assert_fits(b.split_once('\n').unwrap().1,BODY_ROWS - 1, BODY_CHARS);
        assert!(b.contains("{0.3:ffff}\n{0.3:0000}"), "{b}");
    }

    #[test]
    fn feat_each_owl_hint_is_a_card_from_his_word_until_its_item_is_held() {
        let v: Vec<Card> = owl_cards(&links()).unwrap();
        check_all(&v).unwrap();
        assert_eq!(flags(&v), ["OOTRR_KaeporaSeen_00", "OOTRR_KaeporaSeen_01", "OOTRR_KaeporaSeen_02"]);
        for (i, (c, l)) in v.iter().zip(links()).enumerate() {
            let active: String = format!("OOTRR_KaeporaActive_{i:02}_Exp");
            assert_eq!((c.id.clone(), c.title.as_str(), &c.unlock, &c.done), (format!("OOTRR_Kaepora_{i:02}"), "Hint: Kaepora", &Some(active.clone()), &None));
            assert_eq!(c.any, [AnyOf { unset: vec![l.flag], ..AnyOf::all(&active, &[&format!("OOTRR_KaeporaSeen_{i:02}")]) }]);
            assert!(c.kind == Ck::Single && c.quiet_done && is_owl(c) && !is_hint(c));
        }
        assert_eq!(v[0].heading, "Find {0.3:0000}the Boomerang{0.3:ffff} in {0.3:0000}Zora's Domain{0.3:ffff}");
        assert!(v[0].body.contains("{0.3:0000}the Boomerang{0.3:ffff}"), "{}", v[0].body);
        assert_eq!(bare(&v[0].body), "Kaepora Gaebora said: \"Hoo hoo! Heed my words, Link! Know this: the Boomerang awaits you in Zora's Domain. You will need it on your journey. Hoo hoo!\"");
        assert!(owl_cards(&[]).unwrap().is_empty());
    }

    #[test]
    fn feat_every_owl_text_fits_its_pane_and_keeps_its_red_names() {
        use crate::kaepora::{guarded, told_for, FLAGS, REWARDS};
        let items: Vec<&str> = FLAGS.iter().map(|(i, _)| *i).chain(crate::enemy_souls::souls::all().chain(crate::boss_souls::all()).map(|b| b.item)).chain([crate::bombchu_bag::ITEM, crate::child_wallet::ITEM]).collect();
        let areas: Vec<&str> = crate::hints::area::AREAS.iter().map(|(a, _)| *a).collect();
        for item in items {
            for place in &areas {
                let texts: Vec<String> = areas.iter().map(|to| told_for(item, place, to)).chain(REWARDS.iter().map(|r| guarded(item, place, r.2))).chain([crate::kaepora::told(item, place)]).collect();
                for text in texts {
                    let b: String = owl_body(&text).unwrap();
                    assert_fits(&b, BODY_ROWS, BODY_CHARS);
                    assert!(b.ends_with('"') && bare(&b).contains("Know this: "), "{b}");
                    assert!(bare(&b).contains(&format!("awaits you in {place}")), "{b}");
                }
                let c: Card = owl_cards(&[Link { item: item.to_string(), place: place.to_string(), flag: "IsGet.Item_Hammer".to_string(), text: crate::kaepora::told(item, place) }]).unwrap().remove(0);
                assert_fits(&c.heading, 1, LINE_CHARS);
                assert!(c.heading.starts_with("Find {0.3:0000}") && !c.heading.contains("Link"), "{}", c.heading);
            }
        }
    }

    pub const SWORD_CHEST: &str = "KF Kokiri Sword Chest";

    const HOOK_CHEST: &str = "KF Storms Grotto Chest";
    pub const NPC_CARDS: usize = 27;

    pub fn npc_opts() -> Opts {
        Opts { on: crate::npc_hints::KINDS.iter().map(|k| k.0).chain([Npc::KakarikoSon]).collect() }
    }

    pub fn npc_seed() -> SeedFile {
        let spots: [(&str, &str); 7] = [
            (CHESTS[0], "Ganondorf Soul"),
            (CHESTS[1], "Dead Hand Soul"),
            (CHESTS[2], "Weird Egg"),
            (CHESTS[3], "Kokiri Sword"),
            (SWORD_CHEST, "Magic Meter"),
            (POT, "Light Arrows"),
            (HOOK_CHEST, "Progressive Hookshot"),
        ];
        let m: BM<String, String> = spots.iter().map(|(l, i)| (l.to_string(), i.to_string())).collect();
        SeedFile::new("s", &crate::settings::Settings::default(), "g", m).unwrap()
    }

    fn npc_tales(d: &Data) -> Vec<Tale> {
        tales(d, &npc_seed(), &npc_opts(), true, &BM::new())
    }

    fn placed(pairs: &[(&str, &str)]) -> SeedFile {
        let mut s: SeedFile = npc_seed();
        s.placements.extend(pairs.iter().map(|(l, i)| (l.to_string(), i.to_string())));
        s
    }

    #[test]
    fn feat_the_altar_has_a_card_for_each_medallion_with_its_own_sentence() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let on: Opts = Opts { on: [Npc::Altar].into() };
        let src: Source = source(&d, &l, &[], &[]);
        let made = |s: &SeedFile| -> (Vec<Card>, Vec<Line>) { npc_cards(&tales(&d, s, &on, false, &BM::new()), &src).unwrap() };
        let (v, lines): (Vec<Card>, Vec<Line>) = made(&npc_seed());
        check_all(&v).unwrap();
        let want: [(&str, &str); 6] = [
            ("Forest", "the Forest Temple"),
            ("Fire", "the Fire Temple"),
            ("Water", "the Water Temple"),
            ("Shadow", "the Shadow Temple"),
            ("Spirit", "the Spirit Temple"),
            ("Light", "the Temple of Time"),
        ];
        assert_eq!((v.len(), lines.len()), (6, 6));
        for (c, (m, place)) in v.iter().zip(want) {
            assert_eq!((c.title.as_str(), c.any[0].unset[0].clone()), ("Hint: Temple Altar", format!("IsGet.Item_Medal_{m}")));
            assert_eq!(c.body, format!("The Temple Altar reads:\n\"The {RED}{m} Medallion{OFF} rests in {RED}{place}{OFF}.\""));
            assert!(bare(&c.heading).starts_with(&format!("Find the {m} Medallion")), "{}", c.heading);
        }
        assert!(lines.iter().all(|x| (x.flow, x.label.as_str()) == ("DoorOfTime", "TempleOfTime_000")));
        let moved: Vec<Card> = made(&placed(&[(HOOK_CHEST, "Fire Medallion")])).0;
        assert!(moved[1].body.contains(&red("Kokiri Forest")), "{}", moved[1].body);
        assert_eq!(moved[1].any[0].unset, [chest_flag(&d, HOOK_CHEST)]);
        let given: Source = source(&d, &l, &[], &[("Light Medallion", 1)]);
        assert_eq!(npc_cards(&tales(&d, &npc_seed(), &on, false, &BM::new()), &given).unwrap().0.len(), 5, "a medallion from the start has no card");
    }

    #[test]
    fn feat_each_fixed_reward_is_a_card_with_the_item_at_its_own_spot() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let token = |n: u8| -> String { format!("KakarikoVillage_GatheringTokenGold_GetReward{n}") };
        let fairy = |f: &str| -> String { format!("HavePlayedEvent.Dm_FairyFountain_{f}") };
        let kid = |n: u8| -> Vec<String> { vec![format!("Npc_SkullChild_00{n}")] };
        let flow = |f: &[&str]| -> Vec<String> { f.iter().map(|x| x.to_string()).collect() };
        let fountain = |f: &str| -> Vec<String> { vec![format!("Dm_FairyFountain_{f}"); 4] };
        let want: [(&str, &str, &str, String, Vec<String>); 14] = [
            ("Kak 10 Gold Skulltula Reward", "Skulltula House", "10 tokens, we", token(10), kid(5)),
            ("Kak 20 Gold Skulltula Reward", "Skulltula House", "20 tokens, we", token(20), kid(4)),
            ("Kak 30 Gold Skulltula Reward", "Skulltula House", "30 tokens, we", token(30), kid(3)),
            ("Kak 40 Gold Skulltula Reward", "Skulltula House", "40 tokens, we", token(40), kid(2)),
            ("Kak 50 Gold Skulltula Reward", "Skulltula House", "50 tokens, we", token(50), kid(1)),
            ("Kak 100 Gold Skulltula Reward", "Skulltula House", "100 tokens, I", "GatheringTokenGold_Father_BacktoHuman".to_string(), flow(&["Npc_SkullDad", "GatheringTokenGold"])),
            ("ZR Frogs Bug Game", "Zora Frogs", "Once we're full", "MiniGame_FrogTenors_InsectRepellent".to_string(), flow(&["MiniGame_FrogTenors"])),
            ("ZR Frogs Ocarina Game", "Zora Frogs", "Play us a stormy tune", "MiniGame_FrogTenors_StormSong".to_string(), flow(&["Animal_Frog_Blue", "MiniGame_FrogTenors", "MiniGame_FrogTenors"])),
            ("DMT Great Fairy Reward", "Great Fairy", "An offering of rupees will suffice.", fairy("Din"), fountain("Din")),
            ("HC Great Fairy Reward", "Great Fairy", "An offering of rupees will suffice.", fairy("Power"), fountain("Power")),
            ("ZF Great Fairy Reward", "Great Fairy", "An offering of rupees will suffice.", fairy("Frore"), fountain("Frore")),
            ("DMC Great Fairy Reward", "Great Fairy", "An offering of rupees will suffice.", fairy("Wisdom"), fountain("Wisdom")),
            ("Colossus Great Fairy Reward", "Great Fairy", "An offering of rupees will suffice.", fairy("Nayru"), fountain("Nayru")),
            ("OGC Great Fairy Reward", "Great Fairy", "An offering of rupees will suffice.", fairy("Courage"), fountain("Courage")),
        ];
        let on: Opts = Opts { on: [Npc::Skulltulas, Npc::Frogs, Npc::Fairies].into() };
        let src: Source = source(&d, &l, &[], &[]);
        let all: Vec<Tale> = tales(&d, &npc_seed(), &on, false, &BM::new());
        assert_eq!(all.iter().map(|t| t.told.locations[0].as_str()).collect::<Vec<&str>>(), want.each_ref().map(|w| w.0));
        let (v, lines): (Vec<Card>, Vec<Line>) = npc_cards(&all, &src).unwrap();
        check_all(&v).unwrap();
        for ((c, (loc, who, quote, got, flows)), n) in v.iter().zip(want).zip(1..) {
            assert!(src.is(&got, "Bool"), "{got}");
            assert_eq!((c.title.clone(), &c.any[0].unset), (format!("Hint: {who}"), &vec![got]), "{loc}");
            assert!(bare(&c.body).contains(quote) && !c.body.contains('$'), "{}", c.body);
            let said: Vec<&str> = lines.iter().filter(|x| x.seen == format!("{NPC_SEEN}{n:02}")).map(|x| x.flow).collect();
            assert_eq!(said, flows, "{loc}");
            let one: Vec<Tale> = tales(&d, &placed(&[(loc, "Boomerang"), (CHESTS[0], "Boomerang")]), &on, false, &BM::new());
            let mine: Vec<&Tale> = one.iter().filter(|t| t.told.item == "the Boomerang").collect();
            assert!(matches!(mine.as_slice(), [t] if t.told.locations == [loc] && t.text.contains(&red("the Boomerang"))), "{loc}");
        }
    }

    #[test]
    fn feat_a_disguised_trap_keeps_the_name_the_character_says() {
        let d: Data = Data::load().unwrap();
        let loc: &str = "DMT Great Fairy Reward";
        let mut s: SeedFile = placed(&[(loc, "Ice Trap")]);
        s.cold.insert(loc.to_string(), "Lens of Truth".to_string());
        let shown: BM<String, String> = BM::from([(loc.to_string(), "Lens of Thruth".to_string())]);
        let on: Opts = Opts { on: [Npc::Fairies].into() };
        let t: Tale = tales(&d, &crate::frost::plain(&s), &on, false, &shown).remove(0);
        assert_eq!(t.told.item, "the Lens of Thruth");
        assert!(t.text.contains(&red("the Lens of Thruth")) && !t.text.contains("Ice Trap"), "{}", t.text);
    }

    #[test]
    fn feat_each_character_hint_is_a_card_from_their_word_until_its_spot_is_done() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let (v, lines): (Vec<Card>, Vec<Line>) = npc_cards(&npc_tales(&d), &source(&d, &l, &[], &[])).unwrap();
        check_all(&v).unwrap();
        let chest = |n: usize| -> String { chest_flag(&d, CHESTS[n]) };
        let want: [(&str, &str, &str, String, usize); GIVERS.len()] = [
            ("Bearded Man", "Ganondorf's soul", "Kokiri Forest", chest(0), 39),
            ("Kakariko Son", "the Dead Hand Soul", "Kokiri Forest", chest(1), 6),
            ("Malon", "the weird egg", "Kokiri Forest", chest(2), 3),
            ("Mido", "the Kokiri Sword", "Kokiri Forest", chest(3), 5),
            ("Saria", "magic power", "Kokiri Forest", chest_flag(&d, SWORD_CHEST), 5),
            ("Sheik", "the Light Arrows", "Lon Lon Ranch", "IsGet.Item_Arrow_Light".to_string(), 11),
            ("Dampé's Diary", "a Hookshot", "Kokiri Forest", chest_flag(&d, HOOK_CHEST), 3),
        ];
        assert_eq!(v.len(), NPC_CARDS);
        for ((c, (who, item, place, got, said)), n) in v.iter().zip(want).zip(1..) {
            let (seen, active): (String, String) = (format!("OOTRR_NpcHintSeen_{n:02}"), format!("OOTRR_NpcHintActive_{n:02}_Exp"));
            assert_eq!((c.id.clone(), c.title.clone(), &c.unlock, &c.done), (format!("OOTRR_NpcHint_{n:02}"), format!("Hint: {who}"), &Some(active.clone()), &None));
            assert_eq!(c.any, [AnyOf { unset: vec![got], ..AnyOf::all(&active, &[&seen]) }]);
            assert!(c.kind == Ck::Single && c.quiet_done && !is_hint(c) && !is_owl(c));
            assert_eq!(c.heading, format!("Find {RED}{item}{OFF} in {RED}{place}{OFF}"));
            assert!(c.body.starts_with(&format!("{}\n\"", told_lead(who))) && c.body.ends_with('"'), "{}", c.body);
            assert_eq!(lines.iter().filter(|x| x.seen == seen).count(), said, "{who}");
        }
        assert_eq!(bare(&v[6].body), "Dampé's Diary reads: \"Dug up a real treasure today, one that stretches out real long! Hid it away in Kokiri Forest for safekeeping. Nobody'll find it there. Heh heh!\"");
        assert_eq!(flags(&v), (1..=NPC_CARDS).map(|n| format!("OOTRR_NpcHintSeen_{n:02}")).collect::<Vec<String>>());
        assert_eq!(bare(&v[3].body), "Mido said: \"Not that someone like you could ever find the Kokiri Sword anyway. Everybody knows it's hidden in Kokiri Forest! ...Wait, forget I said that!\"");
    }

    #[test]
    fn feat_every_character_text_fits_its_pane_whole_and_keeps_its_red_names() {
        let d: Data = Data::load().unwrap();
        for t in npc_tales(&d) {
            assert!(title(Some(t.giver)).chars().count() <= TITLE_CHARS);
            if t.done.is_some() {
                for i in &d.items {
                    let item: String = crate::npc_hints::item_phrase(&i.name);
                    let b: String = told_body(t.giver, &t.text.replace(&red(&t.told.item), &red(&item)), BODY_CHARS).unwrap();
                    assert_fits(&b, BODY_ROWS, BODY_CHARS);
                    assert!(bare(&b).contains(&item) && !b.contains('$') && b.ends_with('"'), "{b}");
                    let hint: Hint = Hint { item, ..t.told.hint.clone() };
                    let h: String = heading(&Told { hint, ..t.told.clone() });
                    assert_fits(&h, 1, LINE_CHARS);
                    assert!(!h.contains("Link"), "{h}");
                }
                let far: Hint = Hint { item: "Ami's Progressive Mining Laser of the Deep Caves".to_string(), ..t.told.hint.clone() };
                let h: String = heading(&Told { hint: far, ..t.told.clone() });
                assert_fits(&h, 1, LINE_CHARS);
                assert!(h.starts_with("Find an item ") && h.contains(t.told.place.trim_start_matches(OUTSIDE)), "{h}");
                continue;
            }
            for (place, _) in crate::hints::area::AREAS {
                let text: String = t.text.replace(&red(&t.told.place), &red(place));
                assert!(text.contains(place), "{text}");
                let b: String = told_body(t.giver, &text, BODY_CHARS).unwrap();
                assert_fits(&b, BODY_ROWS, BODY_CHARS);
                assert_eq!(bare(&b), format!("{} \"{}\"", told_lead(t.giver), bare(&text).replace('|', " ")));
                let mut told: Told = t.told.clone();
                told.hint.place = place.to_string();
                let h: String = heading(&told);
                assert_fits(&h, 1, LINE_CHARS);
                assert!(h.starts_with("Find {0.3:0000}") && !h.contains("Link"), "{h}");
            }
        }
        assert_eq!(told_body("Mido", "One{0.4}{1.2}two", BODY_CHARS).unwrap(), "Mido said:\n\"One two\"");
    }

    #[test]
    fn feat_a_character_with_no_hint_this_seed_has_no_card() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let made = |on: &[Npc], ganon: bool, seed: &SeedFile| -> Vec<String> { npc_cards(&tales(&d, seed, &Opts { on: on.iter().copied().collect() }, ganon, &BM::new()), &src).unwrap().0.into_iter().map(|c| c.title).collect() };
        assert!(made(&[], false, &npc_seed()).is_empty());
        assert_eq!(made(&[], true, &npc_seed()), ["Hint: Bearded Man"]);
        assert_eq!(made(&[Npc::Mido], false, &npc_seed()), ["Hint: Mido"]);
        let plain: SeedFile = SeedFile { placements: BM::new(), ..npc_seed() };
        assert!(made(&[Npc::KakarikoSon, Npc::Malon], true, &plain).is_empty(), "no soul is placed and the egg is Malon's own gift");
        let given: Source = source(&d, &l, &[], &[("Light Arrows", 1)]);
        let (cards, lines): (Vec<Card>, Vec<Line>) = npc_cards(&tales(&d, &npc_seed(), &npc_opts(), false, &BM::new()), &given).unwrap();
        assert!(!cards.iter().any(|c| c.title == "Hint: Sheik") && !lines.iter().any(|x| x.flow == "Npc_Hylia_Sheik_Adult"), "nothing shows when this spot is done");
    }

    #[test]
    fn feat_every_character_line_has_its_flow_in_the_list_of_game_files() {
        let d: Data = Data::load().unwrap();
        let need: BS<String> = npc_tales(&d).iter().flat_map(|t| &t.lines).flat_map(|(f, l)| npc_flows(f, l)).map(|f| format!("Event/EventFlow/{f}.bfevfl.zs")).collect();
        assert_eq!(need, npc_files().into_iter().collect());
        let all: Vec<String> = crate::required::list(&d);
        assert!(need.iter().all(|f| all.contains(f)), "{need:?}");
    }

    #[test]
    fn feat_a_seed_with_no_hint_to_follow_has_no_card_and_one_hint_has_one() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let none: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", Said::Joke("Behind you."))]), &src).unwrap();
        assert!(none.cards.is_empty() && none.stones.is_empty());
        let one: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", hint(HintKind::Important, "Bow", "Kokiri Forest", &[CHESTS[0]]))]), &src).unwrap();
        check_all(&one.cards).unwrap();
        assert_eq!(one.cards.iter().map(|c| c.title.as_str()).collect::<Vec<&str>>(), ["Hint: Goron City"]);
        assert!(cards(&on(vec![("GOSSIP_NOWHERE_01", hint(HintKind::Important, "Bow", "Kokiri Forest", &[CHESTS[0]]))]), &src).is_err());
    }

    #[test]
    fn feat_every_hint_text_fits_its_pane_and_keeps_the_quest_voice() {
        let d: Data = Data::load().unwrap();
        let items: BS<&str> = d.items.iter().filter(|i| i.adv && !SKIP.contains(&i.kind.as_str())).map(|i| i.name.as_str()).chain(crate::enemy_souls::souls::all().chain(crate::boss_souls::all()).map(|b| b.item)).collect();
        assert!(items.len() > 100);
        let titles: BS<String> = AREAS.iter().map(|(_, a)| title(Some(a))).chain([title(None)]).collect();
        assert_eq!(titles.len(), AREAS.len() + 1);
        assert!(titles.iter().all(|t| t.starts_with("Hint: ") && t.chars().count() <= TITLE_CHARS), "{titles:?}");
        for want in ["Death Mtn Crater", "Death Mtn Trail", "Desert Colossus", "Dodongo Cavern", "Gossip Stone", "Hyrule Market", "Kokiri Forest", "Sacred Meadow", "Zora's Domain", "Zora's Fountain"] {
            assert!(titles.contains(&format!("Hint: {want}")), "{want}: {titles:?}");
        }
        for raw in items {
            for (place, _) in crate::hints::area::AREAS {
                let t: Told = Told::wanted(raw, Hint::own(raw, place.to_string(), false), None);
                let h: String = heading(&t);
                assert_fits(&h, 1, LINE_CHARS);
                let words: String = bare(&h);
                assert!(h.starts_with("Find {0.3:0000}"), "{h}");
                assert!(!words.contains("Link") && !words.to_lowercase().contains("forge") && !words.contains('/') && !words.contains("in the area"), "{h}");
                let s: Said = Said::Item(t);
                let q: String = quote(&s.colored(), WIDTH);
                assert_fits(&q, BODY_ROWS - 1, BODY_CHARS);
                assert_eq!(bare(&q), format!("\"{}\"", s.text()));
            }
        }
        assert!(AREAS.iter().all(|(_, a)| intro(Some(a)).chars().count() <= BODY_CHARS));
    }

    #[test]
    fn feat_a_hint_is_on_death_mountain_trail_and_in_every_other_area() {
        for (key, a) in AREAS {
            let word: &str = if key == "DEATH_MOUNTAIN_TRAIL" { "on" } else { "in" };
            assert_eq!(intro(Some(a)), format!("A Gossip Stone {word} {a} whispered:"));
        }
        let find = |place: &str| -> String { bare(&heading(&Told::wanted("Bow", Hint { item: "the Bow".to_string(), place: place.to_string(), family: None }, None))) };
        assert!(find("Death Mountain Trail").ends_with(" on Death Mountain Trail"));
        assert!(find("Death Mountain Crater").ends_with(" in Death Mountain Crater"));
    }

    #[test]
    fn feat_every_game_stone_has_an_area_name() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS");
            return;
        }
        let labels: Vec<String> = crate::hints::stones(&mut crate::romfs::Romfs::open(&root).unwrap()).unwrap();
        assert_eq!(labels.len(), STONES);
        let used: BS<&str> = labels.iter().map(|l| area(l).unwrap()).collect();
        assert_eq!(used.len(), AREAS.len());
    }

    #[test]
    fn feat_a_hint_is_done_by_its_own_spots_first_and_by_the_held_item_only_without_them() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let made = |src: &Source, raw: &str, locs: &[&str]| -> Option<Card> {
            let m: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", hint(HintKind::Important, raw, "Kokiri Forest", locs))]), src).unwrap();
            check_all(&m.cards).unwrap();
            m.cards.into_iter().next()
        };
        let src: Source = source(&d, &l, &[("Progressive Hookshot", 2), ("Bottle", 3)], &[]);
        assert_eq!(wants(&made(&src, "Megaton Hammer", &CHESTS[..2]).unwrap()), [chest_flag(&d, CHESTS[0]), chest_flag(&d, CHESTS[1])]);
        assert!(src.exact(POT).unwrap().is_empty());
        assert_eq!(wants(&made(&src, "Megaton Hammer", &[POT]).unwrap()), ["IsGet.Item_Hammer"]);
        assert_eq!(wants(&made(&src, "Megaton Hammer", &[CHESTS[0], POT]).unwrap()), ["IsGet.Item_Hammer".to_string(), chest_flag(&d, CHESTS[0])]);
        assert_eq!(wants(&made(&src, "Progressive Hookshot", &[POT]).unwrap()), ["IsGet.Item_Longshot"]);
        assert!(made(&src, "Bottle", &[POT]).is_none(), "holding one of three bottles does not show which one it is");
        assert!(made(&src, "Bottle", &[CHESTS[0]]).is_some());
        let soul: &crate::boss_souls::Boss = crate::boss_souls::of_item("Queen Gohma Soul").unwrap();
        assert_eq!(wants(&made(&src, soul.item, &[POT]).unwrap()), [soul.flag]);
        let given: Source = source(&d, &l, &[("Megaton Hammer", 1)], &[("Megaton Hammer", 1)]);
        assert!(made(&given, "Megaton Hammer", &[POT]).is_none(), "an item held from the start shows nothing");
    }

    #[test]
    fn feat_a_shop_slot_is_done_with_its_first_sale_and_several_counters_join() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let slots: Vec<(&str, usize)> = crate::shops::table().unwrap().slots.iter().map(|s| (s.name.as_str(), s.counters.len())).collect();
        for many in [false, true] {
            let Some((name, n)) = slots.iter().find(|(s, n)| (*n > 1) == many && src.exact(s).unwrap().len() == *n) else { panic!("no slot, many {many}") };
            let m: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", hint(HintKind::Important, "Bow", "Goron City", &[name]))]), &src).unwrap();
            check_all(&m.cards).unwrap();
            let c: &Card = &m.cards[0];
            assert_eq!(c.least.len(), *n);
            assert!(c.least.iter().all(|a| a.n == 1 && a.int.starts_with(SOLD)));
            assert_eq!(wants(c), [if many { "OOTRR_Hint_01_Spot_0_Exp" } else { "OOTRR_Hint_01_Sold_0_0_Exp" }]);
            assert_eq!(c.any.len(), 1 + usize::from(many));
        }
    }

    #[test]
    fn feat_only_an_item_found_once_is_read_as_held() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        for raw in UNIQUE.into_iter().chain(WORN.map(|w| w.0)).chain(d.items.iter().filter(|i| UNIQUE_KINDS.contains(&i.kind.as_str())).map(|i| i.name.as_str())) {
            assert!(src.held(raw).is_some(), "{raw}");
        }
        for raw in ["Bottle with Milk", "Bombchus (10)", "Hylian Shield", "Magic Bean", "Buy Deku Nut (5)", "Triforce Piece"] {
            assert_eq!(src.held(raw), None, "{raw}");
        }
    }

    #[test]
    fn feat_an_enemy_check_reads_the_flag_of_its_drop_before_the_build_adds_it() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let loc: &str = crate::enemy_rando::data::data().unwrap().placements.iter().filter_map(|p| p.drop.as_deref()).find(|n| !src.exact(n).unwrap().is_empty()).unwrap();
        let got: Vec<String> = src.exact(loc).unwrap();
        assert!(got.iter().all(|f| f.starts_with(crate::enemy_insanity::check::FLAG_HEAD) && !src.is(f, "Bool")), "{got:?}");
    }
}
