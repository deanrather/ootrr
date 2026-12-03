use std::collections::BTreeSet;

use crate::bfevfl::{Bf, Case, Event, Flow, Kind};
use crate::dungeon_text::is_english;
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt, Tok};
use crate::prize_ammo::{self, Bags, Fork};
use crate::prize_fish::{self, Swap};
use crate::prize_games::{self, Line};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;
use crate::slice::data::Data;
use crate::staging::Out;

pub const SETTING: &str = "prize_text";
pub const NUM: u16 = 620;
pub const REVEAL: &str = "prize_reveal";
pub const REVEAL_NUM: u16 = 750;
pub const MYSTERY: &str = "a mystery item";
pub const NOTE: &str = "Dampé offers the first race until its chest is opened, then the second. Minigame hosts and a few others say a mystery item until the reward is earned, then name it. The fishing lines say any fish wins.";
pub const NOTE_REVEAL: &str = "Dampé offers the first race until its chest is opened, then the second. Minigame hosts name the real prizes from the start, and 10 rupees for ammo while Link has no bag for it. The fishing lines say any fish wins. Nine other characters and signs name the item placed at their spot (English text only). The counters at Talon's and the Potion Shop show the real prize.";
pub const FLOW: &str = crate::qol::dampe_race::FLOW;
pub const RACE_GATES: [(usize, &str); 11] = [(39, "Event61"), (74, "Event0"), (75, "Event18"), (90, "Event129"), (95, "Event98"), (108, "Event157"), (165, "Event260"), (167, "Event262"), (422, "Event442"), (423, "Event443"), (424, "Event444")];
const MASK: (usize, &str) = (193, "Event144");
const ASK_SHOT: u16 = 38;
const HOLDS: [(usize, &str); 2] = [(74, "OOTRR_AsksHookshot"), (75, "OOTRR_AsksLongshot")];
pub(crate) const TALON: &str = "EventFlowMsg/Npc_Hylia_Talon_Child.msbt";
pub(crate) const DAMPE: &str = "EventFlowMsg/Npc_Hylia_Dampe_002.msbt";
const MILK_CODE: u16 = 201;
const THINK: &str = "I think";
const BIG: &str = "{0.2:7d00}";
const LATER_PRIZE: &str = "some rupees";

struct Prize {
    file: &'static str,
    location: &'static str,
    keep: Option<&'static str>,
    keys: &'static [&'static str],
    names: &'static [&'static str],
    after: &'static [&'static str],
    before: &'static [&'static str],
    told: &'static [&'static str],
}

const PRIZES: [Prize; 3] = [
    Prize { file: TALON, location: "LLR Talons Chickens", keep: Some("Bottle with Milk"), keys: &["Talk_29", "Talk_09_2", "Talk_28", "Talk_30"], names: &["Talk_29", "Talk_09_2", "Talk_30"], after: &["Talk_09_2"], before: &["Talk_29", "Talk_28", "Talk_30"], told: &["Talk_29", "Talk_30"] },
    Prize { file: DAMPE, location: "Graveyard Dampe Race Hookshot Chest", keep: Some("Progressive Hookshot"), keys: &["Talk_14", "Talk_15", "Talk_16", "Talk_17", "Talk_22", "Talk_03", "Talk_55", "Talk_10", "Talk_58"], names: &["Talk_17", "Talk_03", "Talk_10"], after: &["Talk_03", "Talk_10"], before: &["Talk_14", "Talk_15", "Talk_16", "Talk_17", "Talk_22", "Talk_55", "Talk_58"], told: &["Talk_17"] },
    Prize { file: DAMPE, location: "Graveyard Dampe Race High Rupee Chest", keep: None, keys: &["Talk_42", "Talk_49"], names: &[], after: &[], before: &["Talk_42", "Talk_49"], told: &["Talk_42", "Talk_49"] },
];

pub struct Job {
    pub file: &'static str,
    pub keys: &'static [&'static str],
    pub phrase: String,
    pub names: &'static [&'static str],
    pub bags: Option<Bags>,
}

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

pub fn read_reveal(s: &Settings, bad: &mut Vec<String>) -> bool {
    s.flag(REVEAL).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

pub fn jobs(d: &Data, seed: &SeedFile, reveal: bool) -> Vec<Job> {
    let mut out: Vec<Job> = Vec::new();
    for p in &PRIZES {
        if crate::qol::dampe_race::RUPEE_CHESTS.contains(&p.location) {
            out.push(Job { file: p.file, keys: p.keys, phrase: LATER_PRIZE.to_string(), names: p.names, bags: None });
            continue;
        }
        let item: Option<&String> = seed.placements.get(p.location).filter(|i| Some(i.as_str()) != p.keep);
        if reveal {
            if let Some(i) = item {
                out.push(Job { file: p.file, keys: p.keys, phrase: crate::npc_hints::item_phrase(i), names: p.names, bags: prize_ammo::bags(d, p.location, i) });
            }
            continue;
        }
        let keys: &'static [&'static str] = if item.is_some() { p.before } else { p.told };
        out.push(Job { file: p.file, keys, phrase: MYSTERY.to_string(), names: &[], bags: None });
        if let Some(i) = item.filter(|_| !p.after.is_empty()) {
            out.push(Job { file: p.file, keys: p.after, phrase: crate::npc_hints::item_phrase(i), names: p.after, bags: prize_ammo::bags(d, p.location, i) });
        }
    }
    out
}

fn ask_only_a_holder(f: &mut Flow) -> Res<()> {
    let at: u16 = u16::try_from(f.events.len()).map_err(|_| E::Format("prize text: the race flow is full"))?;
    let mask: &Event = f.events.get(MASK.0).filter(|e| e.name == MASK.1).ok_or(E::Format("prize text: Dampé's mask check moved, the game files differ"))?;
    let Kind::SubSwitch { cases, .. } = &mask.kind else {
        return Err(E::Format("prize text: Dampé's mask check is not a branch"));
    };
    let skip: u16 = cases.iter().map(|c| c.ev).find(|&e| e != ASK_SHOT).ok_or(E::Format("prize text: Dampé's mask check has one way only"))?;
    if !cases.iter().any(|c| c.ev == ASK_SHOT) {
        return Err(E::Format("prize text: Dampé's mask check no longer leads to the Hookshot question"));
    }
    for ((from, name), other) in HOLDS.iter().zip([at + 1, skip]) {
        let mut kind: Kind = f.events.get(*from).ok_or(E::Format("prize text: no pouch check to copy"))?.kind.clone();
        let Kind::Switch { cases, .. } = &mut kind else {
            return Err(E::Format("prize text: the pouch check is not a switch"));
        };
        *cases = vec![Case { val: 0, ev: ASK_SHOT }, Case { val: 1, ev: other }];
        f.events.push(Event { name: (*name).to_string(), kind });
    }
    if let Kind::SubSwitch { cases, .. } = &mut f.events[MASK.0].kind {
        for c in cases.iter_mut().filter(|c: &&mut Case| c.ev == ASK_SHOT) {
            c.ev = at;
        }
    }
    Ok(())
}

pub fn patch_race(b: &mut Bf) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FLOW).ok_or(E::Format("prize text: MiniGame_DampeRace has no flow of its name"))?;
    if f.events.iter().any(|e| e.name == HOLDS[0].1) {
        return Err(E::Format("prize text: the race flow is already patched"));
    }
    ask_only_a_holder(f)?;
    crate::special::open_gate_at(f, crate::special::DAMPE_HOOK, &RACE_GATES)?;
    Ok(())
}

fn before_milk(t: &[Tok]) -> Vec<Tok> {
    t.iter().take_while(|x| !matches!(x, Tok::Code { grp, .. } if *grp == MILK_CODE)).cloned().collect()
}

fn named(phrase: &str) -> String {
    format!("{{0.3:0000}}{phrase}{{0.3:ffff}}")
}

fn lines(old: &[Tok], file: &str, key: &str, phrase: &str) -> Res<Vec<Tok>> {
    let lead: Vec<Tok> = old.iter().take_while(|x| !matches!(x, Tok::Text(_))).cloned().collect();
    let prefix: String = msbt::to_markup(&lead);
    let item: String = named(phrase);
    let body: String = match (file, key) {
        (TALON, "Talk_29") => format!("{}{phrase}!|After your first win, it's Lon Lon milk!", msbt::to_markup(&before_milk(old)[lead.len()..])),
        (TALON, "Talk_09_2") => format!("It's {item}!{{5.1}} Cheers."),
        (TALON, "Talk_28") => "That's the best prize I've got.{5.0} Come on back for another game anytime!".to_string(),
        (TALON, "Talk_30") => format!("I'm so confident in the quality of this prize,{{5.0}} I'm handing over {phrase} to every first-time winner!"),
        (DAMPE, "Talk_14") => "It's a real beauty...".to_string(),
        (DAMPE, "Talk_15") => "one of a kind...".to_string(),
        (DAMPE, "Talk_16") => "and WHOOSH! What a find!".to_string(),
        (DAMPE, "Talk_17") => format!("It's {item}.|I dug it up around here, so it's mine now.|It's Ol' Dampé's finest treasure!|So? You up for the challenge?"),
        (DAMPE, "Talk_22") => "What, you really don't want my treasure?|I dug it up around here myself, yanno!|Come on back if ya change your mind.".to_string(),
        (DAMPE, "Talk_58") => "The exit's at the end of this room.|If ya got a Hookshot, there's a target up there ya can grab.|Aim there and shoot!".to_string(),
        (DAMPE, "Talk_03") => format!("You did it, bucko!|Keepin' up with me is no small feat.|Heh heh heh! As promised, I'll be givin' ya my pride and joy.|It's {item}!"),
        (DAMPE, "Talk_55") => "I don't really have much use for it, so have at it.|Bein' a ghost an' all, what would I do with it?".to_string(),
        (DAMPE, "Talk_10") => format!("Somethin' the matter?|That treasure chest holds {item}.|Never mind me. Just take it and go."),
        (DAMPE, "Talk_42") | (DAMPE, "Talk_49") => return promise(old, &item),
        _ => return Err(E::Msg(format!("prize text: {key} of {file} is not a line this feature rewrites"))),
    };
    let laid: String = crate::npc_hints::layout(&body.replace('\n', " "), &prefix);
    msbt::from_markup(&once(&laid, BIG))
}

fn later(lead: &[Tok]) -> Vec<Tok> {
    lead.iter().filter(|x| !matches!(x, Tok::Code { grp, kind, .. } if *grp == 4 || (*grp == 0 && *kind == 2))).cloned().collect()
}

fn game_line(old: &[Tok], body: &str) -> Res<Vec<Tok>> {
    let lead: Vec<Tok> = old.iter().take_while(|x| !matches!(x, Tok::Text(_))).cloned().collect();
    let first: String = msbt::to_markup(&lead);
    let rest: String = msbt::to_markup(&later(&lead));
    let laid: String = crate::npc_hints::layout(body, &rest);
    let tail: &str = laid.strip_prefix(&rest).ok_or(E::Format("prize text: a rewritten line has no text"))?;
    msbt::from_markup(&format!("{first}{tail}"))
}

fn once(text: &str, code: &str) -> String {
    match text.split_once(code) {
        Some((a, b)) => format!("{a}{code}{}", b.replace(code, "")),
        None => text.to_string(),
    }
}

fn promise(old: &[Tok], item: &str) -> Res<Vec<Tok>> {
    let text: String = msbt::to_markup(old);
    let at: usize = text.rfind(THINK).ok_or(E::Format("prize text: Dampé's race line no longer ends with its prize"))?;
    let tail: String = crate::npc_hints::layout(&format!("{THINK} I still had {item} layin' around..."), "");
    msbt::from_markup(&format!("{}{tail}", &text[..at]))
}

pub(crate) fn swapped(old: &[Tok], s: &Swap) -> Res<Vec<Tok>> {
    let text: String = msbt::to_markup(old);
    if text.matches(s.from).count() != 1 {
        return Err(E::Msg(format!("prize text: {} no longer says \"{}\" once, the game files differ", s.key, s.from)));
    }
    msbt::from_markup(&text.replacen(s.from, s.to, 1))
}

pub(crate) fn text_file(raw: &[u8], jobs: &[Job], games: &[Line], swaps: &[Swap]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let pond: Option<&str> = Some(prize_games::FISHING).filter(|_| !swaps.is_empty());
    let files: BTreeSet<&str> = jobs.iter().map(|j| j.file).chain(games.iter().map(|g| g.file)).chain(pond).collect();
    for file in files {
        let e: &sarc::Entry = sarc::get(&es, file).ok_or_else(|| E::Msg(format!("the language archive has no {file}")))?;
        let mut m: Msbt = msbt::parse(&e.data)?;
        for g in games.iter().filter(|g| g.file == file) {
            let old: Vec<Tok> = m.text(g.key)?;
            m.put_tokens(g.key, &game_line(&old, &g.body)?)?;
            for (n, body) in g.short.iter().enumerate() {
                m.put_tokens(&prize_ammo::short_key(g.key, n + 1), &game_line(&old, body)?)?;
            }
        }
        for j in jobs.iter().filter(|j| j.file == file) {
            for key in j.keys {
                let old: Vec<Tok> = m.text(key)?;
                m.put_tokens(key, &lines(&old, file, key, &j.phrase)?)?;
                if j.bags.is_some() && j.names.contains(key) {
                    m.put_tokens(&prize_ammo::short_key(key, 1), &lines(&old, file, key, prize_ammo::SHORT)?)?;
                }
            }
        }
        for s in swaps.iter().filter(|_| pond == Some(file)) {
            let old: Vec<Tok> = m.text(s.key)?;
            m.put_tokens(s.key, &swapped(&old, s)?)?;
        }
        sarc::set(&mut es, file, m.write()?);
    }
    sarc::write(&es)
}

pub fn stage_text(rf: &mut Romfs, d: &Data, on: bool, reveal: bool, any_fish: bool, seed: &SeedFile, more: &mut Vec<Out>) -> Res<()> {
    if !on {
        return Ok(());
    }
    crate::prize_lines::stage_text(rf, d, seed, reveal, more)?;
    let jobs: Vec<Job> = jobs(d, seed, reveal);
    let games: Vec<Line> = prize_games::lines(d, seed, any_fish, reveal);
    let swaps: &[Swap] = if any_fish { &prize_fish::SWAPS } else { &[] };
    if jobs.is_empty() && games.is_empty() {
        return Ok(());
    }
    let forks: Vec<Fork> = prize_ammo::forks(&jobs, &games);
    for l in crate::hints::languages(rf)? {
        if is_english(&l) {
            crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| text_file(raw, &jobs, &games, swaps))?;
        } else if !forks.is_empty() {
            crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| prize_ammo::copies(raw, &forks))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::Val;

    fn romfs() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn markup(raw: &[u8], file: &str, key: &str) -> String {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
        msbt::to_markup(&m.text(key).unwrap())
    }

    fn seed(p: &[(&str, &str)]) -> SeedFile {
        let mut s: SeedFile = SeedFile { seed: String::new(), settings_string: String::new(), game: String::new(), generator: String::new(), placements: Default::default(), shops: Default::default(), entrances: Default::default(), copies: Default::default(), named: Default::default(), tiers: Default::default(), drops: Default::default(), kits: Default::default(), cold: Default::default(), giver_test: None };
        for (a, b) in p {
            s.placements.insert(a.to_string(), b.to_string());
        }
        s
    }

    const MILK: &str = "{3.0:000000}Find 'em all, and I'll give you the best prize I've\ngot\u{2014}{5.0}some of the good stuff: {201.15}{201.13}Lon {201.13}Lon milk!";

    fn fits(t: &str) -> bool {
        t.split(crate::npc_hints::PAGE).all(|p| p.split('\n').count() <= crate::npc_hints::LINES && p.split('\n').all(|l| crate::npc_hints::visible(l) <= crate::npc_hints::WIDTH))
    }

    #[test]
    fn a_prize_left_in_place_changes_no_line() {
        let only_rupees = |j: Vec<Job>| j.iter().map(|x| (x.keys, x.phrase.clone())).collect::<Vec<(&[&str], String)>>() == vec![(PRIZES[2].keys, LATER_PRIZE.to_string())];
        let d: Data = Data::load().unwrap();
        assert!(only_rupees(jobs(&d, &seed(&[]), true)));
        assert!(only_rupees(jobs(&d, &seed(&[("LLR Talons Chickens", "Bottle with Milk"), ("Graveyard Dampe Race Hookshot Chest", "Progressive Hookshot")]), true)));
        let j: Vec<Job> = jobs(&d, &seed(&[("Graveyard Dampe Race Hookshot Chest", "Progressive Bomb Bag"), ("Graveyard Dampe Race High Rupee Chest", "Megaton Hammer")]), true);
        assert_eq!(j.iter().map(|x| x.phrase.as_str()).collect::<Vec<&str>>(), vec!["a Progressive Bomb Bag", "some rupees"]);
    }

    #[test]
    fn by_default_the_chicken_and_race_lines_say_a_mystery_item_and_only_the_line_after_names_it() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[("LLR Talons Chickens", "Lens of Truth"), ("Graveyard Dampe Race Hookshot Chest", "Progressive Bomb Bag")]);
        let hidden: Vec<Job> = jobs(&d, &s, false);
        let named: Vec<&Job> = hidden.iter().filter(|j| j.phrase.contains("Lens of Truth")).collect();
        assert_eq!(named.len(), 1);
        assert_eq!(named[0].keys, ["Talk_09_2"]);
        assert!(hidden.iter().all(|j| j.phrase.contains("Lens of Truth") || j.phrase.contains("Bomb Bag") || j.phrase == MYSTERY || j.phrase == LATER_PRIZE));
        assert!(hidden.iter().filter(|j| j.phrase == MYSTERY).all(|j| j.names.is_empty() && j.bags.is_none()));
        let dampe: Vec<&Job> = hidden.iter().filter(|j| j.phrase.contains("Bomb Bag")).collect();
        assert_eq!(dampe.len(), 1);
        assert_eq!(dampe[0].keys, ["Talk_03", "Talk_10"]);
        assert!(!hidden.iter().any(|j| j.phrase == MYSTERY && (j.keys.contains(&"Talk_03") || j.keys.contains(&"Talk_09_2"))));
        let told: Vec<Job> = jobs(&d, &s, true);
        assert!(told.iter().any(|j| j.phrase.contains("Lens of Truth") && j.keys == PRIZES[0].keys));
        assert!(told.iter().any(|j| j.phrase.contains("Bomb Bag") && j.keys == PRIZES[1].keys));
        assert!(!told.iter().any(|j| j.phrase == MYSTERY));
        for p in &PRIZES {
            let mut all: Vec<&str> = p.before.iter().chain(p.after.iter()).copied().collect();
            all.sort();
            all.dedup();
            let mut keys: Vec<&str> = p.keys.to_vec();
            keys.sort();
            assert_eq!(all, keys, "{}", p.location);
        }
    }

    fn said_keys(j: &[Job], file: &str) -> Vec<&'static str> {
        j.iter().filter(|x| x.file == file).flat_map(|x| x.keys.iter().copied()).collect()
    }

    #[test]
    fn talon_s_refill_line_is_left_alone_while_the_milk_bottle_stays_home() {
        let d: Data = Data::load().unwrap();
        for s in [seed(&[]), seed(&[("LLR Talons Chickens", "Bottle with Milk")])] {
            let k: Vec<&str> = said_keys(&jobs(&d, &s, false), TALON);
            assert!(!k.contains(&"Talk_28") && k.contains(&"Talk_29") && k.contains(&"Talk_30"), "{k:?}");
        }
        let k: Vec<&str> = said_keys(&jobs(&d, &seed(&[("LLR Talons Chickens", "Lens of Truth")]), false), TALON);
        assert!(k.contains(&"Talk_28"), "{k:?}");
    }

    #[test]
    fn dampe_s_item_free_lines_are_left_alone_while_the_hookshot_stays_home() {
        let d: Data = Data::load().unwrap();
        let free: [&str; 6] = ["Talk_14", "Talk_15", "Talk_16", "Talk_22", "Talk_55", "Talk_58"];
        for s in [seed(&[]), seed(&[("Graveyard Dampe Race Hookshot Chest", "Progressive Hookshot")])] {
            let k: Vec<&str> = said_keys(&jobs(&d, &s, false), DAMPE);
            assert!(free.iter().all(|f| !k.contains(f)) && k.contains(&"Talk_17"), "{k:?}");
        }
        let k: Vec<&str> = said_keys(&jobs(&d, &seed(&[("Graveyard Dampe Race Hookshot Chest", "Progressive Bomb Bag")]), false), DAMPE);
        assert!(free.iter().all(|f| k.contains(f)), "{k:?}");
        for p in &PRIZES {
            let mut both: Vec<&str> = p.before.iter().filter(|k| !p.told.contains(k)).chain(p.told.iter()).copied().collect();
            both.sort();
            let mut before: Vec<&str> = p.before.to_vec();
            before.sort();
            assert_eq!(both, before, "{}", p.location);
            let rest: Vec<&str> = p.before.iter().filter(|k| !p.told.contains(k)).copied().collect();
            let want: &[&str] = if p.file == DAMPE && p.keep.is_some() { &free } else if p.file == TALON { &["Talk_28"] } else { &[] };
            assert_eq!(rest, want, "{}", p.location);
        }
    }

    #[test]
    fn the_reveal_setting_is_number_750_unique_tipped_and_needs_the_honest_prizes() {
        let sc: &crate::settings::model::Schema = crate::settings::schema();
        let x: &crate::settings::model::Setting = sc.get(REVEAL).unwrap();
        assert_eq!(x.num, REVEAL_NUM);
        assert_eq!(REVEAL_NUM, 750);
        assert_eq!(sc.settings.iter().filter(|s| s.num == REVEAL_NUM).count(), 1);
        assert!(x.tip.ends_with("Untested in game.") && x.tip.chars().count() < 90, "{}", x.tip);
        assert_eq!(x.deps.len(), 1);
        assert_eq!(x.deps[0].on, SETTING);
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set(REVEAL, crate::settings::Value::Bool(true)).unwrap();
        if let Ok(p) = crate::slice::support::plan(&st) {
            assert!(!p.rewards.prize_reveal && !p.rewards.prize_text);
        }
        st.set(SETTING, crate::settings::Value::Bool(true)).unwrap();
        assert!(crate::slice::support::plan(&st).unwrap().rewards.prize_reveal);
        st.set(REVEAL, crate::settings::Value::Bool(false)).unwrap();
        let p: crate::flow_extra::Rewards = crate::slice::support::plan(&st).unwrap().rewards;
        assert!(p.prize_text && !p.prize_reveal);
    }

    #[test]
    fn the_milk_promise_names_the_first_prize_and_keeps_the_milk_for_later_wins() {
        let old: Vec<Tok> = msbt::from_markup(MILK).unwrap();
        let out: String = msbt::to_markup(&lines(&old, TALON, "Talk_29", "a Piece of Heart").unwrap()).replace('\n', " ");
        assert!(out.starts_with("{3.0:000000}"), "{out}");
        let (first, later): (&str, &str) = out.split_once(crate::npc_hints::PAGE).unwrap();
        assert!(first.contains("a Piece of Heart!") && !first.contains("milk"), "{out}");
        assert!(later.contains("After your first win, it's Lon Lon milk!"), "{out}");
        assert!(lines(&old, TALON, "Talk_01", "x").is_err());
        assert!(promise(&old, "x").is_err());
    }

    #[derive(Clone, Copy)]
    struct Link {
        won: bool,
        carries: &'static str,
        ever: bool,
    }

    fn word<'a>(e: &'a Event, k: &str) -> &'a str {
        match e.kind.params().and_then(|c| c.get(k)) {
            Some(Val::Str(s)) => s,
            _ => "",
        }
    }

    fn walk(f: &Flow, from: usize, l: Link) -> Vec<String> {
        let mut said: Vec<String> = Vec::new();
        let mut at: usize = from;
        for _ in 0..200 {
            let Some(e) = f.events.get(at) else {
                break;
            };
            for k in ["MessageId", "MessageID"] {
                if let Some((_, key)) = word(e, k).split_once(':') {
                    said.push(key.to_string());
                }
            }
            at = usize::from(match &e.kind {
                Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => *next,
                Kind::Switch { actor, query, cases, .. } => {
                    let q: &str = &f.actors[usize::from(*actor)].queries[usize::from(*query)];
                    let yes: bool = match q {
                        "EventQueryIsExistInPouch" => word(e, "Actor") == l.carries,
                        "EventQueryCheckIsGet" => l.ever,
                        "EventQueryIsGameDataBool" => l.won && word(e, "GameDataName") == crate::special::open_flag(crate::special::DAMPE_HOOK),
                        _ => false,
                    };
                    cases.iter().find(|c| c.val == u32::from(!yes)).map_or(u16::MAX, |c| c.ev)
                }
                Kind::SubSwitch { cases, .. } => cases[0].ev,
                _ => u16::MAX,
            });
        }
        said
    }

    fn entry(f: &Flow, name: &str) -> usize {
        usize::from(f.entries.iter().find(|e| e.name == name).unwrap().main)
    }

    fn pitch(f: &Flow, l: Link) -> (bool, bool, Vec<String>) {
        let said: Vec<String> = walk(f, entry(f, "Ready_Npc_Hylia_Dampe_002_Talk"), l);
        let has = |k: &[&str]| said.iter().any(|s| k.contains(&s.as_str()));
        (has(&["Talk_00"]), has(&["Talk_42", "Talk_49", "Talk_06"]), said)
    }

    const STATES: [Link; 6] = [
        Link { won: false, carries: "", ever: false },
        Link { won: false, carries: "Item_Hookshot", ever: true },
        Link { won: false, carries: "Item_Longshot", ever: true },
        Link { won: true, carries: "", ever: false },
        Link { won: true, carries: "Item_Hookshot", ever: true },
        Link { won: true, carries: "Item_Longshot", ever: true },
    ];

    #[test]
    fn dampe_race_pitch_and_run_follow_the_first_chest_not_the_hookshot() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let was: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/MiniGame_DampeRace.bfevfl.zs").unwrap()).unwrap();
        let wrong: usize = STATES.iter().filter(|l| pitch(&was.flows[0], **l).1 != l.won).count();
        println!("pitches the wrong race in {wrong} of {} states without the change", STATES.len());
        assert_eq!(wrong, 3);
        let mut gated: Bf = was.clone();
        crate::special::open_gate(&mut gated.flows[0], crate::special::DAMPE_HOOK).unwrap();
        for base in [was.clone(), gated] {
            for one_race in [false, true] {
                let mut b: Bf = base.clone();
                if one_race {
                    crate::qol::dampe_race::patch(&mut b).unwrap();
                }
                patch_race(&mut b).unwrap();
                assert!(patch_race(&mut b).is_err());
                assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
                let f: &Flow = &b.flows[0];
                for l in STATES {
                    let (first, second, said): (bool, bool, Vec<String>) = pitch(f, l);
                    assert_eq!((first, second), (!l.won, l.won), "won {} carries {} {said:?}", l.won, l.carries);
                    assert_eq!(said.iter().any(|s| s == "Talk_06"), l.won && !l.carries.is_empty(), "{said:?}");
                    let near: usize = entry(f, "Ready_Npc_Hylia_Dampe_002_Near");
                    let like: Link = Link { won: l.won, carries: if l.won { "Item_Hookshot" } else { "" }, ever: l.won };
                    assert_eq!(walk(f, near, l), walk(&was.flows[0], near, like));
                    for (i, name) in RACE_GATES {
                        let Kind::Switch { cases: before, .. } = &was.flows[0].events[i].kind else { panic!("{name}") };
                        let Kind::Switch { cases, params, query, actor } = &f.events[i].kind else { panic!("{name}") };
                        assert_eq!(f.actors[usize::from(*actor)].queries[usize::from(*query)], "EventQueryIsGameDataBool", "{name}");
                        assert_eq!(params.as_ref().and_then(|c| c.get("GameDataName")), Some(&Val::Str(crate::special::open_flag(crate::special::DAMPE_HOOK))), "{name}");
                        assert_eq!(cases, before, "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn dampe_race_keeps_the_ammo_guard_of_the_first_chest() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let path: &str = crate::special::SPOTS[0].flow;
        let raw: Vec<u8> = rf.read_zs(path).unwrap();
        let chest: u64 = crate::special::DAMPE_HOOK;
        let family: String = crate::progressive::guard_family("Item_BombBundle_Small");
        let guard: String = crate::special::target(Some(&family), crate::progressive::Size::Big);
        let guarded: Vec<u8> = crate::special::edit_raw(path, &raw, &[(chest, family)], &[], &[chest]).unwrap();
        for one_race in [false, true] {
            let mut b: Bf = Bf::parse(&guarded).unwrap();
            if one_race {
                crate::qol::dampe_race::patch(&mut b).unwrap();
            }
            patch_race(&mut b).unwrap();
            assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
            let f: &Flow = &b.flows[0];
            let wrap: usize = f.events.iter().position(|e| e.name == format!("OOTRR_Wrap_{chest}")).unwrap();
            assert_eq!(f.events[wrap].kind.params().and_then(|c| c.get(crate::special::PARAM)), Some(&Val::Str(guard.clone())));
            let crate::special::Hook::Clone { switch, name }: crate::special::Hook = crate::special::SPOTS[0].hook else { panic!("hook") };
            assert_eq!(f.events[switch].name, name);
            let Kind::Switch { cases, .. } = &f.events[switch].kind else { panic!("{name}") };
            assert_eq!(cases.iter().find(|c| c.val == 0).map(|c| usize::from(c.ev)), Some(wrap));
            for l in STATES {
                let (first, second, said): (bool, bool, Vec<String>) = pitch(f, l);
                assert_eq!((first, second), (!l.won, l.won), "won {} carries {} {said:?}", l.won, l.carries);
            }
        }
    }

    #[test]
    fn dampe_race_has_no_other_check_that_reads_the_hookshot() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut b: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/MiniGame_DampeRace.bfevfl.zs").unwrap()).unwrap();
        patch_race(&mut b).unwrap();
        let left: Vec<&str> = b.flows[0]
            .events
            .iter()
            .filter(|e| ["Actor", "ActorName"].iter().any(|k| matches!(word(e, k), "Item_Hookshot" | "Item_Longshot")))
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(left, vec!["OOTRR_AsksHookshot", "OOTRR_AsksLongshot"]);
    }

    #[test]
    fn every_english_prize_line_names_the_real_prize_fits_its_box_and_nothing_else_changes() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let item: &str = "the Lens of Truth";
        let all: Vec<Job> = PRIZES.iter().map(|p| Job { file: p.file, keys: p.keys, phrase: item.to_string(), names: p.names, bags: None }).collect();
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let out: Vec<u8> = text_file(&raw, &all, &[], &[]).unwrap();
            for file in [TALON, DAMPE] {
                let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
                let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
                let changed: Vec<&str> = PRIZES.iter().filter(|p| p.file == file).flat_map(|p| p.keys.iter().copied()).collect();
                for (key, _) in m.names() {
                    if !changed.contains(&key) {
                        assert_eq!(markup(&out, file, key), markup(&raw, file, key), "{l} {file} {key}");
                        continue;
                    }
                    let new: String = markup(&out, file, key);
                    println!("LINE {file} {key}: {}", new.replace('\n', " / "));
                    let still_true: &str = match (file, key) {
                        (TALON, "Talk_29") => "after your first win, it's lon lon milk",
                        (DAMPE, "Talk_58") => "if ya got a hookshot",
                        _ => "",
                    };
                    let mut low: String = new.replace('\n', " ").to_lowercase();
                    if !still_true.is_empty() {
                        assert!(low.contains(still_true), "{l} {key} {new}");
                        low = low.replace(still_true, "");
                    }
                    assert!(!low.contains("milk") && !low.contains("hookshot") && !low.contains("sheikah") && !low.contains("heart-shaped"), "{l} {key} {new}");
                    let ours: &str = new.rfind(THINK).filter(|_| matches!(key, "Talk_42" | "Talk_49") && file == DAMPE).map_or(new.as_str(), |i| &new[i..]);
                    assert!(fits(ours), "{l} {key} {new}");
                    if key == "Talk_03" {
                        assert_eq!(new.matches(BIG).count(), 1, "{l} {new}");
                    }
                }
            }
            for k in ["Talk_17", "Talk_03", "Talk_10", "Talk_42", "Talk_49"] {
                assert!(markup(&out, DAMPE, k).replace('\n', " ").contains(item), "{l} {k}");
            }
            for k in ["Talk_29", "Talk_09_2", "Talk_30"] {
                assert!(markup(&out, TALON, k).replace('\n', " ").contains(item), "{l} {k}");
            }
            for p in &PRIZES {
                let naming: Vec<&str> = p.keys.iter().copied().filter(|k| markup(&out, p.file, k).replace('\n', " ").contains(item)).collect();
                if p.keep.is_some() {
                    assert_eq!(naming.iter().collect::<BTreeSet<&&str>>(), p.names.iter().collect::<BTreeSet<&&str>>(), "{l} {}", p.location);
                }
            }
            assert!(markup(&out, TALON, "Talk_30").replace('\n', " ").contains("first-time winner"), "{l}");
            seen += 1;
        }
        assert!(seen > 0);
    }

    const OLD: [(&str, &[&str]); 22] = [
        ("Npc_Hylia_067_Shop_Child", &["bombchu", "bombchus", "bomb bag", "bag", "bombs", "heart"]),
        ("Npc_Hylia_019_Shop_Child", &["seed", "seeds", "bag"]),
        ("Npc_Hylia_019_Shop_Adult", &["quiver", "arrows", "bow"]),
        ("Npc_Hylia_022_Shop_Child", &["heart"]),
        ("Npc_Gerudo_008", &["heart", "quiver", "arrows"]),
        ("MiniGame_Fishing", &["heart", "gold", "golden", "scale"]),
        ("MiniGame_FrogTenors", &["heart"]),
        ("MiniGame_Diving", &["scale", "scales", "silver", "dive deep", "deep", "underwater", "one of these"]),
        ("Npc_Hylia_048_BottleShop", &["bottle", "catching poes"]),
        ("Npc_Hylia_049_Child", &["bottle", "handle it with care"]),
        ("Npc_Goron_006_Child", &["bomb bag", "bag", "bombs"]),
        ("SageOfFire", &["tunic", "heat"]),
        ("Npc_Goron_DaruniaJr_Adult", &["tunic", "tunics", "heat"]),
        ("Npc_Hylia_Dampe_001", &["shiny", "rock", "heart"]),
        ("Npc_Hylia_029", &["wallet", "rupees", "buy"]),
        ("Npc_Hylia_028", &["echo", "gem", "equip", "with it", "use it"]),
        ("Npc_Hylia_027", &["wallet", "rupees", "money", "finance", "shopping"]),
        ("Npc_Hylia_026", &["bombchu", "bombchus", "use it", "use them", "hang of them"]),
        ("Npc_Gerudo_009", &["ice arrows", "arrows", "heirloom"]),
        ("Npc_Gerudo_004", &["ice arrows", "arrows", "treasure"]),
        ("Npc_Hylia_Talon_Child", &["milk", "bottle", "bottles"]),
        ("Npc_Hylia_Dampe_002", &["hookshot", "longshot", "sheikah", "grab", "latch", "whoosh", "heart", "stone", "shiny", "one of a kind"]),
    ];

    const LEFT: &[(&str, &[&str], &str)] = &[
        ("Npc_Hylia_067_Shop_Child", &["0009", "Talk_02", "Talk_13", "Talk_23", "Talk_43", "Talk_45", "Talk_46", "Talk_71"], "the game itself: Bombchus are what Link bowls with"),
        ("Npc_Hylia_067_Shop_Child", &["Talk_61", "Talk_62", "Talk_64", "Talk_66"], "the closed alley has no Bombchus to bowl with"),
        ("Npc_Hylia_019_Shop_Child", &["Talk_14", "Talk_45", "Talk_46", "Talk_50"], "the seeds lent for the game"),
        ("Npc_Hylia_019_Shop_Adult", &["Talk_06", "Talk_07", "Talk_14", "Talk_16"], "the arrows lent for the game"),
        ("Npc_Hylia_019_Shop_Adult", &["Talk_70", "Talk_71"], "the game needs a bow"),
        ("Npc_Hylia_022_Shop_Child", &["Talk_50"], "a figure of speech"),
        ("Npc_Gerudo_008", &["Talk_15", "Talk_50", "Talk_51", "Talk_93"], "the arrows lent for the game"),
        ("MiniGame_Diving", &["Talk_03", "Talk_15", "Talk_62"], "the scales thrown in the water to be picked up"),
        ("MiniGame_Diving", &["Talk_25"], "praise for Link's swimming"),
        ("MiniGame_Diving", &["Talk_30_2"], "a remark at the hand over that names no item, a known limit"),
        ("Npc_Hylia_049_Child", &["Talk_28"], "a remark at the hand over that names no item, a known limit"),
        ("Npc_Goron_006_Child", &["Talk_05"], "never said: the randomizer removes the bomb bag refusal"),
        ("Npc_Goron_006_Child", &["Talk_16"], "praise for stopping him with bombs"),
        ("Npc_Goron_DaruniaJr_Adult", &["0002", "Talk_0006"], "Link asks what a Goron Tunic is and is told, no tunic is promised"),
        ("Npc_Hylia_Dampe_001", &["Mask_09", "Talk_06", "Talk_07", "Talk_25", "Talk_35", "Talk_49", "Talk_76", "Talk_83"], "the tour's name"),
        ("Npc_Hylia_Dampe_001", &["Talk_23", "Talk_52", "Mask_06"], "an ordinary rock"),
        ("Npc_Hylia_Dampe_001", &["OcarinaMelodySpiritRequiem_00"], "about a song"),
        ("Npc_Hylia_029", &["GlassTruth", "Mask_01", "Mask_02", "Mask_03", "Mask_04", "Mask_05", "Mask_06", "Mask_07", "Mask_08", "Mask_10", "Mask_101", "Mask_102", "Mask_103"], "about buying masks and goggles, not about the reward"),
        ("Npc_Hylia_027", &["0000", "Talk_03"], "the money lesson, which is offered whatever the reward is"),
        ("Npc_Hylia_027", &["Talk_11", "Mask_05"], "about shopping once the curse is broken"),
        ("Npc_Gerudo_009", &["Talk_11"], "the ice arrows he says are his own, as in Talk_09"),
        ("Npc_Gerudo_004", &["Talk_16", "Mask_17"], "the treasure of the Gerudo, which names no item"),
        ("Npc_Hylia_Talon_Child", &["0003", "Talk_12", "Talk_57"], "buying milk, which gives milk"),
        ("Npc_Hylia_Talon_Child", &["Talk_11", "Talk_56"], "a later win, which gives milk"),
        ("Npc_Hylia_Talon_Child", &["Talk_54", "Talk_55", "Talk_58"], "said once the first prize is won, when the milk needs an empty bottle"),
        ("Npc_Hylia_Dampe_002", &["Talk_00", "Talk_35"], "the old tour's name and a figure of speech"),
        ("Npc_Hylia_Dampe_002", &["Talk_05"], "true as written: it speaks of the Hookshot only as long as Link has one"),
        ("Npc_Hylia_Dampe_002", &["Talk_06"], "said only while a Hookshot or Longshot is carried"),
    ];

    fn spoken(raw: &str) -> String {
        let mut out: String = String::new();
        let mut code: bool = false;
        for c in raw.replace(crate::npc_hints::PAGE, " ").chars() {
            match c {
                '{' => code = true,
                '}' => code = false,
                _ if code => {}
                _ if c.is_alphanumeric() || c == '\'' => out.extend(c.to_lowercase()),
                _ => out.push(' '),
            }
        }
        format!(" {} ", out.split_whitespace().collect::<Vec<&str>>().join(" "))
    }

    #[test]
    fn no_line_left_alone_still_speaks_of_the_old_prize() {
        let ours: BTreeSet<(String, &str)> = prize_games::GAMES
            .iter()
            .flat_map(|g| g.lines.iter().map(|(k, _)| (g.file.to_string(), *k)))
            .chain(PRIZES.iter().flat_map(|p| p.keys.iter().map(|k| (p.file.to_string(), *k))))
            .collect();
        let path = |f: &str| format!("EventFlowMsg/{f}.msbt");
        let files: BTreeSet<String> = ours.iter().map(|(f, _)| f.clone()).collect();
        assert_eq!(files, OLD.iter().map(|(f, _)| path(f)).collect::<BTreeSet<String>>());
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let es: Vec<sarc::Entry> = sarc::parse(&rf.read_zs(&l).unwrap()).unwrap();
            let mut unlisted: Vec<String> = Vec::new();
            let mut used: BTreeSet<(&str, &str)> = BTreeSet::new();
            for (file, words) in OLD {
                let m: Msbt = msbt::parse(&sarc::get(&es, &path(file)).unwrap().data).unwrap();
                for (key, _) in m.names() {
                    if ours.contains(&(path(file), key)) {
                        continue;
                    }
                    let text: String = spoken(&msbt::to_markup(&m.text(key).unwrap()));
                    let hits: Vec<&&str> = words.iter().filter(|w| text.contains(&format!(" {w} "))).collect();
                    if hits.is_empty() {
                        continue;
                    }
                    match LEFT.iter().find(|(f, keys, _)| *f == file && keys.contains(&key)) {
                        Some((_, keys, why)) => {
                            println!("LEFT {file} {key} {hits:?} {why}");
                            used.extend(keys.iter().filter(|k| **k == key).map(|k| (file, *k)));
                        }
                        None => unlisted.push(format!("{file} {key} {hits:?} {text}")),
                    }
                }
            }
            assert!(unlisted.is_empty(), "{l}: rewrite these or allow them with a reason\n{}", unlisted.join("\n"));
            let listed: usize = LEFT.iter().map(|(_, keys, _)| keys.len()).sum();
            assert_eq!(used.len(), listed, "{l}: an allowed line no longer matches {used:?}");
            seen += 1;
        }
        assert!(seen > 0);
    }
}
