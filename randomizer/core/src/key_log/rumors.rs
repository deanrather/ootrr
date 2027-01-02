use std::collections::{BTreeMap as BM, BTreeSet as BS};

use super::any_of::AnyOf;
use super::at_least::AtLeast;
use super::card::{Card, Kind as Ck, Rule, LINE_CHARS, OURS, STEP};
use super::{mark, progress, CHALLENGE, GAME_DATA, PREFIX};
use crate::ap::export::Detect;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Actor, Bf, Case, Cont, Entry, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::flags::{hash_name, FlagList};
use crate::hints::mix::stone_area;
use crate::hints::{wrap, HintKind, Said, Told, STONES};
use crate::logic_items::ItemId;
use crate::slice::data::{Data, Item};
use crate::world::{Placement, World};

pub const HEADER: &str = "OOTRR_Hints";
pub const UPDATE: &str = "OOTRRHintUpdate";
pub const STONE_FLOW: &str = "GossipStone";
const SEEN: &str = "OOTRR_HintSeen_";
const ANY_SEEN: &str = "OOTRR_Hints_AnySeen_Exp";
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

pub struct Source<'a> {
    d: &'a Data,
    flags: &'a FlagList,
    detect: Detect,
    shared: BS<String>,
    copies: BM<String, usize>,
    start: BM<String, usize>,
}

impl<'a> Source<'a> {
    pub fn new(d: &'a Data, flags: &'a FlagList, w: &World, pl: &Placement) -> Res<Source<'a>> {
        let detect: Detect = Detect::load()?;
        let shared: BS<String> = detect.shared(d)?;
        let name = |i: ItemId| -> String { w.items.names[i].clone() };
        let mut copies: BM<String, usize> = BM::new();
        let away = crate::slice::data::away().items.into_iter().map(|(i, _)| i);
        for i in w.real.iter().filter_map(|l| pl.get(*l)).map(name).chain(away) {
            *copies.entry(i).or_default() += 1;
        }
        let mut start: BM<String, usize> = BM::new();
        for (i, n) in &w.start {
            *start.entry(name(*i)).or_default() += *n as usize;
        }
        Ok(Source { d, flags, detect, shared, copies, start })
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
    c.id == HEADER || c.unlock.as_deref().is_some_and(|u| u.starts_with(SEEN))
}

pub fn flags(cards: &[Card]) -> Vec<String> {
    let all: BS<String> = cards.iter().filter_map(|c| c.unlock.clone()).filter(|u| u.starts_with(SEEN)).collect();
    all.into_iter().collect()
}

fn area(label: &str) -> Res<&'static str> {
    let key: &str = stone_area(label);
    AREAS.iter().find(|(k, _)| *k == key).map(|(_, name)| *name).ok_or_else(|| E::Msg(format!("key log: no area name for the gossip stone {label}")))
}

fn title(area: &str) -> String {
    area.strip_prefix("the ").unwrap_or(area).to_string()
}

fn within(place: &str) -> String {
    let word: &str = if place == TRAIL { "on" } else { "in" };
    format!(" {word} {place}")
}

fn body(place: Option<&str>, text: &str) -> String {
    let at: String = place.map(within).unwrap_or_default();
    format!("A {STONE}{at} whispered:\n{}", wrap(&format!("\"{text}\"")).join("\n"))
}

fn heading(t: &Told) -> String {
    let at: String = match t.place.strip_prefix(OUTSIDE) {
        Some(x) => format!(" outside {x}"),
        None => within(&t.place),
    };
    let item: String = if t.item.contains("Link") { "a hidden soul".to_string() } else { t.item.clone() };
    let short: String = item.replace("Progressive ", "");
    let fits = |s: &String| -> bool { s.chars().count() <= LINE_CHARS };
    [format!("Find {item}{at}"), format!("Find {short}{at}")].into_iter().find(fits).unwrap_or_else(|| format!("Find {short}"))
}

fn blank(id: String, kind: Ck, unlock: String) -> Card {
    Card {
        id,
        kind,
        title: String::new(),
        body: String::new(),
        heading: String::new(),
        lines: Vec::new(),
        step: STEP,
        intro: false,
        done: None,
        unlock: Some(unlock),
        quiet_done: true,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
    }
}

fn watch(c: &mut Card, t: &Told, src: &Source) -> Res<bool> {
    let mut wants: Vec<(String, bool)> = Vec::new();
    for (n, loc) in t.locations.iter().enumerate() {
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
            [] => match src.held(&t.raw) {
                Some(f) => f,
                None => return Ok(false),
            },
            [one] => one.clone(),
            many => {
                let name: String = format!("{}_Spot_{n}_Exp", c.id);
                c.any.push(AnyOf::new(&name, &many.iter().map(String::as_str).collect::<Vec<&str>>()));
                name
            }
        };
        wants.push((want, true));
    }
    c.done = Rule::all(wants);
    Ok(c.done.is_some())
}

fn told(said: &[(String, Said)]) -> Vec<(&Told, Vec<usize>)> {
    let mut out: Vec<(&Told, Vec<usize>)> = Vec::new();
    for (n, (_, s)) in said.iter().enumerate() {
        let Said::Item(t) = s else { continue };
        if !matches!(t.kind, HintKind::Important | HintKind::Soul) {
            continue;
        }
        match out.iter_mut().find(|(o, _)| *o == t) {
            Some((_, at)) => at.push(n),
            None => out.push((t, vec![n])),
        }
    }
    out
}

pub fn cards(said: &[(String, Said)], src: &Source) -> Res<Made> {
    if said.len() > STONES {
        return Err(E::Format("key log: the game has more gossip stones than the stone question knows"));
    }
    let mut kids: Vec<Card> = Vec::new();
    let mut stones: BM<u32, String> = BM::new();
    for (t, at) in told(said) {
        let n: usize = kids.len() + 1;
        let seen: String = format!("{SEEN}{n:02}");
        let mut c: Card = blank(format!("{OURS}Hint_{n:02}"), Ck::Child, seen.clone());
        if !watch(&mut c, t, src)? {
            continue;
        }
        let place: Option<&str> = match at.as_slice() {
            [one] => Some(area(&said[*one].0)?),
            _ => None,
        };
        c.title = place.map_or_else(|| STONE.to_string(), title);
        c.body = body(place, &Said::Item(t.clone()).text());
        c.heading = heading(t);
        for i in at {
            stones.insert(u32::try_from(i).map_err(|_| E::Format("key log: too many gossip stones"))?, seen.clone());
        }
        kids.push(c);
    }
    if kids.is_empty() {
        return Ok(Made::default());
    }
    let seen: Vec<String> = flags(&kids);
    let any: Option<AnyOf> = (seen.len() > 1).then(|| AnyOf::new(ANY_SEEN, &seen.iter().map(String::as_str).collect::<Vec<&str>>()));
    let unlock: String = any.as_ref().map_or_else(|| seen[0].clone(), |a| a.name.clone());
    let got = kids.iter().filter_map(|c| c.done.as_ref()).flat_map(|r| r.wants.iter().cloned());
    let head: Card = Card {
        title: "Hints".to_string(),
        body: "Whispers and rumors gathered across Hyrule.\nEach reveals a treasure waiting to be claimed.".to_string(),
        heading: "Follow rumors heard across Hyrule".to_string(),
        done: Rule::all(seen.iter().map(|f| (f.clone(), true)).chain(got)),
        any: any.into_iter().collect(),
        ..blank(HEADER.to_string(), Ck::Header, unlock)
    };
    Ok(Made { cards: std::iter::once(head).chain(kids).collect(), stones })
}

fn add_quest_actor(f: &mut Flow) -> Res<()> {
    if f.actors.iter().any(|a| a.name == CHALLENGE && a.sub.is_empty()) {
        return Ok(());
    }
    let data: Actor = f.actors.iter().find(|a| a.name == GAME_DATA && a.sub.is_empty()).cloned().ok_or(E::Format("key log: the gossip stone flow has no game data actor"))?;
    f.actors.push(Actor { name: CHALLENGE.to_string(), actions: Vec::new(), queries: Vec::new(), ..data });
    Ok(())
}

fn add_update(f: &mut Flow, cards: &[Card]) -> Res<()> {
    add_quest_actor(f)?;
    let pad: u16 = f.entries.first().map(|e| e.pad).unwrap_or(0);
    let mut main: u16 = NONE;
    for c in cards.iter().filter(|c| is_hint(c)).rev() {
        main = progress(f, c, false, main)?;
    }
    f.entries.push(Entry { name: UPDATE.to_string(), subs: Vec::new(), vars: Vec::new(), main, pad });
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
    add_update(f, cards)?;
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
    if let Kind::Action { next, .. } = &mut f.events[*at].kind {
        *next = ask;
    }
    let calls: Vec<usize> = (0..f.entries.len()).filter(|&e| f.reach([f.entries[e].main]).contains(&call)).collect();
    for e in calls {
        f.entries[e].subs.push(call);
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::super::card::{check_all, BODY_CHARS, BODY_ROWS, TITLE_CHARS};
    use super::*;
    use crate::hints::SKIP;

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
        Source { d, flags, detect, shared, copies: of(copies), start: of(start) }
    }

    pub fn hint(kind: HintKind, raw: &str, place: &str, locs: &[&str]) -> Said {
        let mut t: Told = Told::new(kind, raw, place.to_string(), None);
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
        c.done.as_ref().unwrap().wants.iter().map(|w| w.0.clone()).collect()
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
            ("GOSSIP_ZORA_DOMAIN_01", Said::Hero("Kokiri Forest".to_string())),
            ("GOSSIP_ZORA_RIVER_01", Said::Fool("Lake Hylia".to_string())),
            ("GOSSIP_ZORA_RIVER_02", hint(Important, "Megaton Hammer", "Lake Hylia", &[])),
        ]);
        let m: Made = cards(&said, &src).unwrap();
        check_all(&m.cards).unwrap();
        let seen = |n: u32| -> String { format!("OOTRR_HintSeen_{n:02}") };
        assert_eq!(m.stones, BM::from([(1, seen(1)), (3, seen(1)), (4, seen(2))]));
        assert_eq!(flags(&m.cards), [seen(1), seen(2)]);
        let [head, one, two] = m.cards.as_slice() else { panic!("{} cards", m.cards.len()) };
        assert!(m.cards.iter().all(|c| c.quiet_done && is_hint(c) && c.lines.is_empty()));
        assert_eq!((head.id.as_str(), head.kind, head.title.as_str(), head.unlock.as_deref()), (HEADER, Ck::Header, "Hints", Some("OOTRR_Hints_AnySeen_Exp")));
        assert_eq!(head.body, "Whispers and rumors gathered across Hyrule.\nEach reveals a treasure waiting to be claimed.");
        assert_eq!(head.heading, "Follow rumors heard across Hyrule");
        assert_eq!(head.any, [AnyOf::new("OOTRR_Hints_AnySeen_Exp", &[&seen(1), &seen(2)])]);
        assert_eq!(wants(head), [seen(1), seen(2), chest_flag(&d, CHESTS[0]), chest_flag(&d, CHESTS[2])]);
        assert_eq!((one.id.as_str(), one.kind, one.title.as_str(), one.unlock.clone()), ("OOTRR_Hint_01", Ck::Child, "Gossip Stone", Some(seen(1))));
        assert_eq!(one.body, "A Gossip Stone whispered:\n\"They say that a Progressive Hookshot lies in Kokiri\nForest.\"");
        assert_eq!(one.heading, "Find a Hookshot in Kokiri Forest");
        assert_eq!(two.title, "Sacred Forest Meadow");
        assert!(two.body.starts_with("A Gossip Stone in the Sacred Forest Meadow whispered:\n\"They say that "), "{}", two.body);
        assert_eq!((wants(one), wants(two)), (vec![chest_flag(&d, CHESTS[0])], vec![chest_flag(&d, CHESTS[2])]));
    }

    #[test]
    fn feat_a_seed_with_no_hint_to_follow_has_no_card_and_one_hint_unlocks_the_header_itself() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let none: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", Said::Joke("Behind you."))]), &src).unwrap();
        assert!(none.cards.is_empty() && none.stones.is_empty());
        let one: Made = cards(&on(vec![("GOSSIP_GORON_CITY_01", hint(HintKind::Important, "Bow", "Kokiri Forest", &[CHESTS[0]]))]), &src).unwrap();
        check_all(&one.cards).unwrap();
        assert_eq!(one.cards.len(), 2);
        assert_eq!(one.cards[0].unlock.as_deref(), Some("OOTRR_HintSeen_01"));
        assert!(one.cards[0].any.is_empty());
        assert!(cards(&on(vec![("GOSSIP_NOWHERE_01", hint(HintKind::Important, "Bow", "Kokiri Forest", &[CHESTS[0]]))]), &src).is_err());
    }

    #[test]
    fn feat_every_hint_text_fits_its_pane_and_keeps_the_quest_voice() {
        let d: Data = Data::load().unwrap();
        let names = d.items.iter().filter(|i| i.adv && !SKIP.contains(&i.kind.as_str())).map(|i| i.name.as_str());
        let souls = crate::enemy_souls::souls::all().chain(crate::boss_souls::all()).map(|b| b.item);
        let items: BS<&str> = names.chain(souls).collect();
        assert!(items.len() > 100);
        for (_, a) in AREAS {
            assert!(title(a).chars().count() <= TITLE_CHARS, "{a}");
        }
        for raw in items {
            for (place, _) in crate::hints::area::AREAS {
                let t: Told = Told::wanted(raw, place.to_string(), None);
                let h: String = heading(&t);
                assert!(h.chars().count() <= LINE_CHARS && h.starts_with("Find "), "{h}");
                assert!(!h.contains("Link") && !h.to_lowercase().contains("forge") && !h.contains('/') && !h.contains("in the area"), "{h}");
                for (_, at) in AREAS {
                    let text: String = Said::Item(t.clone()).text();
                    let b: String = body(Some(at), &text);
                    assert!(b.lines().count() <= BODY_ROWS && b.lines().all(|r| r.chars().count() <= BODY_CHARS), "{b}");
                    assert_eq!(b.split_once('\n').unwrap().1.replace('\n', " "), format!("\"{text}\""));
                }
            }
        }
    }

    #[test]
    fn feat_a_hint_is_on_death_mountain_trail_and_in_every_other_area() {
        for (key, a) in AREAS {
            let word: &str = if key == "DEATH_MOUNTAIN_TRAIL" { "on" } else { "in" };
            assert!(body(Some(a), "x").starts_with(&format!("A Gossip Stone {word} {a} whispered:\n")), "{a}");
        }
        let find = |place: &str| -> String { heading(&Told::wanted("Bow", place.to_string(), None)) };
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
            m.cards.into_iter().nth(1)
        };
        let src: Source = source(&d, &l, &[("Progressive Hookshot", 2), ("Bottle", 3)], &[]);
        assert_eq!(wants(&made(&src, "Megaton Hammer", &CHESTS[..2]).unwrap()), [chest_flag(&d, CHESTS[0]), chest_flag(&d, CHESTS[1])]);
        assert!(src.exact(POT).unwrap().is_empty());
        assert_eq!(wants(&made(&src, "Megaton Hammer", &[POT]).unwrap()), ["IsGet.Item_Hammer"]);
        assert_eq!(wants(&made(&src, "Megaton Hammer", &[CHESTS[0], POT]).unwrap()), [chest_flag(&d, CHESTS[0]), "IsGet.Item_Hammer".to_string()]);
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
            let c: &Card = &m.cards[1];
            assert_eq!(c.least.len(), *n);
            assert!(c.least.iter().all(|a| a.n == 1 && a.int.starts_with(SOLD)));
            assert_eq!(wants(c), [if many { "OOTRR_Hint_01_Spot_0_Exp" } else { "OOTRR_Hint_01_Sold_0_0_Exp" }]);
            assert_eq!(c.any.len(), usize::from(many));
        }
    }

    #[test]
    fn feat_only_an_item_found_once_is_read_as_held() {
        let (d, l): (Data, FlagList) = (Data::load().unwrap(), list());
        let src: Source = source(&d, &l, &[], &[]);
        let kinds = d.items.iter().filter(|i| UNIQUE_KINDS.contains(&i.kind.as_str())).map(|i| i.name.as_str());
        for raw in UNIQUE.into_iter().chain(WORN.map(|w| w.0)).chain(kinds) {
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
        let foes = crate::enemy_rando::data::data().unwrap();
        let loc: &str = foes.placements.iter().filter_map(|p| p.drop.as_deref()).find(|n| !src.exact(n).unwrap().is_empty()).unwrap();
        let got: Vec<String> = src.exact(loc).unwrap();
        assert!(got.iter().all(|f| f.starts_with(crate::enemy_insanity::check::FLAG_HEAD) && !src.is(f, "Bool")), "{got:?}");
    }
}
