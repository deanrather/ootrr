use crate::bfevfl::{Bf, Kind};
use crate::error::{Error, Res};
use crate::msbt;
use crate::npc_hints::{visible, HI as RED, LO as OFF};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::staging::{rewrite, Out};

pub mod area;
pub mod got;
pub mod jokes;
pub mod mix;
mod prereq;
pub mod tiers;
pub mod wording;

pub use area::{area_in, area_of};
use got::GREEN;
pub use mix::{pick, spread, Said};

pub const FILE: &str = "EventFlowMsg/GossipStone.msbt";
pub const FLOW: &str = "Event/EventFlow/GossipStone.bfevfl.zs";
pub const GATES: [&str; 2] = ["Event112", "Event25"];
pub const TALK_GATE: &str = "Event90";
pub const TALK_SEEN: &str = "Event89";
pub const BALLOON_GATE: &str = "Event241";
pub const BALLOON: &str = "Event240";
pub const LABEL: &str = "GOSSIP_";
pub const COMMON: &str = "RumorCommon";
pub const FIRST: &str = "{0.3:0100}{0.2:5000}{3.0:0f0000}";
pub const NEXT: &str = "{0.2:5000}{0.3:0100}";
pub const PAGE: &str = "{0.4}";
pub const WIDTH: usize = 56;
pub const LINES: usize = 2;
pub const PAGES: usize = 3;
/// The GOSSIP_ labels of the game: one per stone.
pub const STONES: usize = 40;
/// Item kinds no hint names: dungeon items and tokens.
pub const SKIP: [&str; 12] = [
    "SmallKey",
    "BossKey",
    "GanonBossKey",
    "Map",
    "Compass",
    "Token",
    "SmallKeyRing",
    "SilverRupee",
    "HideoutSmallKey",
    "HideoutSmallKeyRing",
    "TCGSmallKey",
    "TCGSmallKeyRing",
];
pub const MINOR: [&str; 4] = ["Piece of Heart", "Piece of Heart (Out of Logic)", "Piece of Heart (Treasure Chest Game)", "Heart Container"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hint {
    pub item: String,
    pub place: String,
    pub family: Option<&'static str>,
}

impl Hint {
    pub fn own(item: &str, place: String, child: bool) -> Hint {
        Hint { item: item_text(item), place, family: tiers::family_of(item, child) }
    }

    pub fn away(item: &str, place: String) -> Hint {
        Hint { item: item_text(item), place, family: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintKind {
    Important,
    Soul,
    Junk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub hint: Hint,
    pub kind: HintKind,
    pub raw: String,
    pub locations: Vec<String>,
}

impl std::ops::Deref for Told {
    type Target = Hint;

    fn deref(&self) -> &Hint {
        &self.hint
    }
}

impl Told {
    pub fn new(kind: HintKind, raw: &str, hint: Hint, loc: Option<&str>) -> Told {
        Told { hint, kind, raw: raw.to_string(), locations: loc.into_iter().map(str::to_string).collect() }
    }

    pub fn wanted(raw: &str, hint: Hint, loc: Option<&str>) -> Told {
        let soul: bool = crate::enemy_souls::is_item(raw) || crate::boss_souls::is_item(raw);
        Told::new(if soul { HintKind::Soul } else { HintKind::Important }, raw, hint, loc)
    }

    pub fn same_item(&self, t: &Told) -> bool {
        self.raw == t.raw && self.hint.place == t.hint.place
    }

    pub fn same_text(&self, t: &Told) -> bool {
        self.hint == t.hint
    }
}

pub fn put(v: &mut Vec<Told>, t: Told, same: fn(&Told, &Told) -> bool) {
    match v.iter_mut().find(|o| same(o, &t)) {
        Some(o) => o.locations.extend(t.locations),
        None => v.push(t),
    }
}

pub fn item_text(name: &str) -> String {
    if let Some(t) = crate::slice::data::away().shown.get(name) {
        return t.clone();
    }
    if let Some(b) = crate::enemy_souls::of_item(name) {
        return format!("the {}", b.shown());
    }
    if let Some(t) = tiers::vague(name) {
        return t.to_string();
    }
    let ring: Option<String> = crate::key_rings::shown(name);
    let name: &str = ring.as_deref().unwrap_or(name);
    wording::of(crate::spoiler::hinted(name))
}

pub fn at_altar(item: &str) -> bool {
    crate::npc_hints::MEDALLIONS.iter().any(|(m, _)| *m == item)
}

pub fn candidates(d: &Data, seed: &SeedFile) -> Vec<Hint> {
    sourced(d, seed).into_iter().map(|t| t.hint).collect()
}

pub fn sourced(d: &Data, seed: &SeedFile) -> Vec<Told> {
    let mut out: Vec<Told> = Vec::new();
    let child: bool = tiers::child_wallet(seed);
    let told = |item: &str| !at_altar(item) && d.item(item).is_some_and(|i| i.adv && !SKIP.contains(&i.kind.as_str()) && !MINOR.contains(&item));
    for (loc, item) in &seed.placements {
        if !told(item) || crate::enemy_insanity::check::is_check(loc) {
            continue;
        }
        let Some(place) = area_in(d, seed, loc) else {
            continue;
        };
        put(&mut out, Told::wanted(item, Hint::own(item, place, child), Some(loc)), Told::same_item);
    }
    // Archipelago: this slot's items in the other worlds.
    for (item, place) in crate::slice::data::away().items {
        if told(&item) {
            put(&mut out, Told::wanted(&item, Hint::away(&item, place), None), Told::same_item);
        }
    }
    out
}

pub fn sentence(h: &Hint) -> String {
    format!("They say that {} lies in {}.", h.item, h.place)
}

pub fn wrap(text: &str) -> Vec<String> {
    wrap_to(text, WIDTH)
}

pub fn wrap_to(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur: String = String::new();
    for w in text.split_whitespace() {
        if !cur.is_empty() && visible(&cur) + 1 + visible(w) > width {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

pub fn check(text: &str) -> Res<()> {
    if text.contains(['{', '}', '\\']) {
        return Err(Error::Format("hints: a hint holds a markup character"));
    }
    Ok(())
}

pub fn markup(text: &str) -> Res<String> {
    check(text)?;
    pages(text)
}

fn tint(s: &str, color: &str) -> String {
    let t: &str = s.trim();
    if t.is_empty() {
        return String::new();
    }
    format!("{color}{t}{OFF}")
}

pub fn red(s: &str) -> String {
    tint(s, RED)
}

pub fn green(s: &str) -> String {
    tint(s, GREEN)
}

pub fn pages(text: &str) -> Res<String> {
    let lines: Vec<String> = wrap(text);
    let pages: Vec<String> = lines.chunks(LINES).map(|c| c.join("\n")).collect();
    if pages.len() > PAGES {
        return Err(Error::Format("hints: a hint needs more pages than the message box allows"));
    }
    let mut out: String = String::new();
    let mut open: &str = "";
    for (i, p) in pages.iter().enumerate() {
        out.push_str(if i == 0 { FIRST } else { NEXT });
        out.push_str(open);
        out.push_str(p);
        let last: Option<(usize, &str)> = [RED, GREEN, OFF].into_iter().filter_map(|c| p.rfind(c).map(|at| (at, c))).max();
        if let Some((_, c)) = last {
            open = if c == OFF { "" } else { c };
        }
        if i + 1 < pages.len() {
            out.push_str(PAGE);
        }
    }
    Ok(out)
}

pub fn labels(m: &msbt::Msbt) -> Vec<String> {
    let mut v: Vec<String> = m
        .names()
        .into_iter()
        .map(|x| x.0.to_string())
        .filter(|n| n.starts_with(LABEL) && !n.contains(COMMON))
        .collect();
    v.sort();
    v
}

fn text_of(es: &[sarc::Entry]) -> Res<msbt::Msbt> {
    let e: &sarc::Entry = sarc::get(es, FILE).ok_or(Error::Format("hints: the language archive has no gossip stone text"))?;
    msbt::parse(&e.data)
}

pub fn stones(rf: &mut Romfs) -> Res<Vec<String>> {
    let f: String = languages(rf)?.into_iter().next().ok_or(Error::Format("hints: the game has no language archive"))?;
    let raw: Vec<u8> = rf.read_zs(&f)?;
    let ls: Vec<String> = labels(&text_of(&sarc::parse(&raw)?)?);
    if ls.is_empty() {
        return Err(Error::Format("hints: no gossip stone labels found"));
    }
    Ok(ls)
}

pub fn assign(d: &Data, seed: &SeedFile, labels: &[String]) -> Res<Vec<(String, Said)>> {
    let plain: SeedFile = crate::frost::plain(seed);
    let hints: Vec<Said> = pick(d, &plain, STONES)?;
    let blocked: prereq::Blocks = prereq::blocks(d, &plain, &hints);
    Ok(labels.iter().cloned().zip(prereq::assign(labels, &hints, &blocked)).collect())
}

pub fn hero_spots(d: &Data, seed: &SeedFile) -> std::collections::BTreeMap<String, mix::Spots> {
    mix::hero_spots(d, &crate::frost::plain(seed))
}

pub type Stones = Vec<(String, Vec<String>)>;

pub fn apply(raw: &[u8], said: &[(String, Said)], flags: &dyn Fn(&Told) -> Vec<String>) -> Res<(Vec<u8>, Stones)> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let mut m: msbt::Msbt = text_of(&es)?;
    if !labels(&m).iter().eq(said.iter().map(|s| &s.0)) {
        return Err(Error::Format("hints: the gossip stones of a language archive differ"));
    }
    let mut stones: Stones = Vec::new();
    for (l, h) in said {
        m.set_markup(l, &h.markup()?)?;
        let f: Vec<String> = if let Said::Item(t) = h { flags(t) } else { Vec::new() };
        if !f.is_empty() {
            m.put_markup(&format!("{}{l}", got::LABEL), &h.markup_got()?)?;
        }
        stones.push((l.clone(), f));
    }
    sarc::set(&mut es, FILE, m.write()?);
    tiers::put_names(&mut es, &tiers::told(said.iter().map(|s| &s.1)))?;
    Ok((sarc::write(&es)?, stones))
}

pub fn unmask(raw: &[u8]) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let mut done: usize = 0;
    let mut talk: usize = 0;
    for f in b.flows.iter_mut() {
        let seen: Option<u16> = f.events.iter().position(|e| e.name == TALK_SEEN).map(|i| i as u16);
        let skip: Option<u16> = f.events.iter().find(|e| e.name == BALLOON).and_then(|e| match &e.kind {
            Kind::Action { next, .. } => Some(*next),
            _ => None,
        });
        for e in f.events.iter_mut() {
            if e.name == TALK_GATE || e.name == BALLOON_GATE {
                let to: Option<u16> = if e.name == TALK_GATE { seen } else { skip };
                if let (Kind::Switch { cases, .. }, Some(to)) = (&mut e.kind, to) {
                    for c in cases.iter_mut() {
                        c.ev = to;
                    }
                    talk += 1;
                }
                continue;
            }
            if !GATES.contains(&e.name.as_str()) {
                continue;
            }
            if let Kind::Switch { cases, .. } = &mut e.kind {
                let to: u16 = cases.iter().find(|c| c.val == 0).map(|c| c.ev).ok_or(Error::Format("hints: a mask check has no true case"))?;
                for c in cases.iter_mut() {
                    c.ev = to;
                }
                done += 1;
            }
        }
    }
    if done != GATES.len() || talk != 2 {
        return Err(Error::Format("hints: the mask checks of the gossip stone flow were not found, the game files differ"));
    }
    let out: Vec<u8> = b.write_checked()?;
    Ok(out)
}

pub fn languages(rf: &Romfs) -> Res<Vec<String>> {
    let mut v: Vec<String> = rf.list("Mals")?.into_iter().filter(|f| f.ends_with(".Product.110.sarc.zs")).collect();
    v.sort();
    Ok(v)
}

pub fn chosen(rf: &mut Romfs, d: &Data, seed: &SeedFile, on: bool) -> Res<Vec<(String, Said)>> {
    if on { assign(d, seed, &stones(rf)?) } else { Ok(Vec::new()) }
}

pub fn stage(rf: &mut Romfs, d: &Data, seed: &SeedFile, hints: &[(String, Said)],keys: &[&'static str], npc: &crate::npc_hints::Opts, ganon_soul: bool) -> Res<Vec<Out>> {
    let plain: SeedFile = crate::frost::plain(seed);
    let shown: std::collections::BTreeMap<String, String> = crate::frost::shown_names(rf, d, seed)?;
    let mut told: Vec<crate::npc_hints::Edit> = crate::npc_hints::edits_shown(d, &plain, npc, &shown);
    if ganon_soul {
        told.extend(crate::npc_hints::ganon_soul_edits(d, &plain));
    }
    if hints.is_empty() && keys.is_empty() && told.is_empty() {
        return Ok(Vec::new());
    }
    let held: got::Held = if hints.is_empty() { got::Held::default() } else { got::Held::read(d, &plain) };
    let flags = |t: &Told| held.flags(d, &t.raw);
    let mut stones: Stones = Vec::new();
    let mut outs: Vec<Out> = Vec::new();
    let counted: std::collections::BTreeSet<&str> = keys.iter().copied().collect();
    for f in languages(rf)? {
        let english: bool = crate::dungeon_text::is_english(&f);
        outs.push(rewrite(rf, &f, |raw| {
            let mut b: Vec<u8> = raw.to_vec();
            if !hints.is_empty() {
                (b, stones) = apply(&b, hints, &flags)?;
            }
            if !keys.is_empty() {
                b = crate::dungeon_text::apply_rings(&b, keys, &counted, english, &crate::key_rings::amount)?;
            }
            if !told.is_empty() {
                b = crate::npc_hints::apply(&b, &told)?;
            }
            Ok(b)
        })?);
    }
    if !hints.is_empty() {
        let fams: Vec<&'static str> = tiers::told(hints.iter().map(|s| &s.1));
        outs.push(rewrite(rf, FLOW, |raw| got::patch_stones(&tiers::branch(&unmask(raw)?, &fams)?, &stones))?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_hint_is_one_page_with_the_game_prefix() {
        let h: Hint = Hint { item: "the Hookshot".to_string(), place: "Goron City".to_string(), family: None };
        let m: String = markup(&sentence(&h)).unwrap();
        assert!(m.starts_with(FIRST));
        assert!(m.ends_with("They say that the Hookshot lies in Goron City."));
        assert!(!m.contains(PAGE));
    }

    #[test]
    fn a_long_hint_breaks_into_lines_and_pages() {
        let h: Hint = Hint {
            item: "a Progressive Strength Upgrade".to_string(),
            place: "the Haunted Wasteland near the Desert Colossus".to_string(),
            family: None,
        };
        let t: String = sentence(&h);
        let lines: Vec<String> = wrap(&t);
        assert!(lines.iter().all(|l| l.len() <= WIDTH));
        let m: String = markup(&t).unwrap();
        assert_eq!(m.matches('\n').count() + m.matches(PAGE).count() + 1, lines.len());
    }

    #[test]
    fn markup_characters_are_refused() {
        assert!(markup("a {0.4} b").is_err());
        let long: String = "word ".repeat(120);
        assert!(markup(&long).is_err());
    }

    fn item(item: &str, place: &str) -> Said {
        Said::Item(told("Bow", item, place))
    }

    fn told(raw: &str, item: &str, place: &str) -> Told {
        Told::wanted(raw, Hint { item: item.to_string(), place: place.to_string(), ..Hint::default() }, None)
    }

    #[test]
    fn feat_a_found_item_is_green_on_every_page_and_its_place_stays_red() {
        let m: String = item("the Hookshot", "Goron City").markup_got().unwrap();
        assert_eq!(flat(&m), format!("{FIRST}They say that {GREEN}the Hookshot{OFF} lies in {RED}Goron City{OFF}."));
        let name: String = vec!["Hookshot"; 20].join(" ");
        let s: Said = item(&name, "Goron City");
        let m: String = s.markup_got().unwrap();
        assert!(m.contains(&format!("{PAGE}{NEXT}{GREEN}Hookshot")), "{m}");
        assert!(flat(&m).ends_with(&format!("Hookshot{OFF} lies in {RED}Goron City{OFF}.")), "{m}");
        assert_eq!(m.replace(GREEN, RED), s.markup().unwrap());
    }

    #[test]
    fn feat_the_raw_item_name_does_not_tell_two_hints_apart() {
        let a: Told = told("Bow", "the Bow", "Goron City");
        assert!(a.same_text(&told("Other", "the Bow", "Goron City")));
        assert!(!a.same_text(&told("Bow", "the Bow", "Hyrule Field")));
    }

    #[test]
    fn feat_a_progressive_name_is_red_until_link_has_it_and_then_green() {
        let s: Said = Said::Item(Told::wanted("Progressive Hookshot", Hint::own("Progressive Hookshot", "Goron City".to_string(), false), None));
        let tag: String = tiers::tag("Hookshot").unwrap();
        assert_eq!(flat(&s.markup().unwrap()), format!("{FIRST}They say that {RED}{tag}{OFF} lies in {RED}Goron City{OFF}."));
        assert_eq!(flat(&s.markup_got().unwrap()), format!("{FIRST}They say that {GREEN}{tag}{OFF} lies in {RED}Goron City{OFF}."));
        assert_eq!(s.colored(), format!("They say that {RED}a grappling tool{OFF} lies in {RED}Goron City{OFF}."));
    }

    fn flat(s: &str) -> String {
        s.replace('\n', " ")
    }

    #[test]
    fn feat_items_and_places_are_red_and_jokes_are_not() {
        let hook: Said = item("the Hookshot", "Goron City");
        let hero: Said = Said::Hero("the Lost Woods".to_string());
        let fool: Said = Said::Fool("Kokiri Forest".to_string());
        for (s, want) in [
            (&hook, "They say that {0.3:0000}the Hookshot{0.3:ffff} lies in {0.3:0000}Goron City{0.3:ffff}."),
            (&hero, "They say that {0.3:0000}the Lost Woods{0.3:ffff} is on the way of the hero."),
            (&fool, "They say that clearing {0.3:0000}Kokiri Forest{0.3:ffff} is a foolish choice."),
            (&Said::Joke("Behind you."), "Behind you."),
        ] {
            let m: String = s.markup().unwrap();
            assert_eq!(flat(&m), format!("{FIRST}{want}"));
            assert_eq!(msbt::to_markup(&msbt::from_markup(&m).unwrap()), m);
            assert!(!s.text().contains(['{', '}']), "{}", s.text());
        }
    }

    #[test]
    fn feat_color_tags_do_not_change_where_lines_and_pages_break() {
        for n in 1..40 {
            let s: Said = item(&vec!["Key"; n].join(" "), &vec!["Far"; 40 - n].join(" "));
            let m: String = s.markup().unwrap();
            let bare: String = m.replace(&format!("{NEXT}{RED}"), NEXT).replace(FIRST, "<1>").replace(NEXT, "<2>").replace(RED, "").replace(OFF, "");
            let plain: String = markup(&s.text()).unwrap().replace(FIRST, "<1>").replace(NEXT, "<2>");
            assert_eq!(bare, plain);
        }
        assert_eq!(item(" the Hookshot ", "Goron City ").markup().unwrap(), item("the Hookshot", "Goron City").markup().unwrap());
        assert_eq!(red(""), "");
        assert_eq!(red("   "), "");
        assert_eq!(item("", "Goron City").markup().unwrap(), format!("{FIRST}They say that lies in {{0.3:0000}}Goron City{{0.3:ffff}}."));
    }

    #[test]
    fn feat_a_red_name_across_a_page_break_stays_red() {
        let name: String = vec!["Hookshot"; 20].join(" ");
        let m: String = item(&name, "Goron City").markup().unwrap();
        let ps: Vec<&str> = m.split(PAGE).collect();
        assert_eq!(ps.len(), 2, "{m}");
        assert!(ps[1].starts_with(&format!("{NEXT}{RED}Hookshot")), "{m}");
        assert!(flat(ps[1]).ends_with("Hookshot{0.3:ffff} lies in {0.3:0000}Goron City{0.3:ffff}."), "{m}");
        assert_eq!(msbt::to_markup(&msbt::from_markup(&m).unwrap()), m);
        let long: String = vec!["Hookshot"; 30].join(" ");
        let m: String = item(&long, "Goron City").markup().unwrap();
        let ps: Vec<&str> = m.split(PAGE).collect();
        assert_eq!(ps.len(), PAGES, "{m}");
        assert!(ps[1..].iter().all(|p| p.starts_with(&format!("{NEXT}{RED}Hookshot"))), "{m}");
        let m: String = item("the Hookshot", &name).markup().unwrap();
        assert!(m.contains(&format!("{PAGE}{NEXT}{RED}Hookshot")), "{m}");
        let m: String = pages(&format!("{} {}", red("Bow"), "word ".repeat(30))).unwrap();
        assert!(m.contains(&format!("{PAGE}{NEXT}word")), "{m}");
    }

    #[test]
    fn feat_markup_characters_in_a_name_are_refused() {
        for c in ["{", "}", "\\", "{0.3:0000}"] {
            let n: String = format!("a {c} b");
            for s in [item(&n, "Goron City"), item("the Hookshot", &n), Said::Hero(n.clone()), Said::Fool(n.clone())] {
                assert!(s.markup().is_err(), "{s:?}");
            }
        }
        assert!(Said::Joke("a {0.4} b").markup().is_err());
    }

    #[test]
    fn the_first_talk_skips_the_mask_introduction() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let z: Vec<u8> = rf.read(FLOW).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&z).unwrap();
        let out: Vec<u8> = unmask(&raw).unwrap();
        let b: Bf = Bf::parse(&out).unwrap();
        let f = &b.flows[0];
        let at = |n: &str| f.events.iter().position(|e| e.name == n).unwrap() as u16;
        let cases = |n: &str| match &f.events[at(n) as usize].kind {
            Kind::Switch { cases, .. } => cases.iter().map(|c| c.ev).collect::<Vec<u16>>(),
            _ => Vec::new(),
        };
        assert_eq!(cases(TALK_GATE), vec![at(TALK_SEEN); 2]);
        let skip: u16 = match &f.events[at(BALLOON) as usize].kind {
            Kind::Action { next, .. } => *next,
            _ => 0,
        };
        assert_eq!(cases(BALLOON_GATE), vec![skip]);
    }

    #[test]
    fn every_stone_gets_a_hint_and_copies_stand_apart() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS");
            return;
        }
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.read_zs("Mals/USen.Product.110.sarc.zs").unwrap();
        let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
        let m: msbt::Msbt = msbt::parse(&sarc::get(&es, FILE).unwrap().data).unwrap();
        let ls: Vec<String> = labels(&m);
        assert_eq!(ls.len(), STONES);
        let hs: Vec<Said> = (0..STONES / 2).flat_map(|n| [Said::Hero(format!("Area {n}")), Said::Hero(format!("Area {n}"))]).collect();
        let told: Vec<(String, Said)> = ls.iter().cloned().zip(spread(&ls, &hs)).collect();
        let out: Vec<u8> = apply(&raw, &told, &|_| Vec::new()).unwrap().0;
        let es: Vec<sarc::Entry> = sarc::parse(&out).unwrap();
        let m: msbt::Msbt = msbt::parse(&sarc::get(&es, FILE).unwrap().data).unwrap();
        let said: Vec<String> = ls.iter().map(|l| msbt::to_markup(&m.text(l).unwrap())).collect();
        for (i, a) in said.iter().enumerate() {
            assert!(a.contains("on the way of the hero"), "{a}");
            for (k, b) in said.iter().enumerate() {
                if i != k && a == b {
                    assert_ne!(mix::stone_area(&ls[i]), mix::stone_area(&ls[k]), "{a}");
                }
            }
        }
    }

    #[test]
    fn feat_the_shared_assignment_is_what_every_language_writes() {
        use crate::settings::{Settings, Value};
        use crate::slice::generate::{generate_data, GenOpts};
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS");
            return;
        }
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        s.set("shuffle_chests", Value::s("all")).unwrap();
        let mut seed: SeedFile = SeedFile::parse(&generate_data(&d, &s, "shared stones", &GenOpts::default()).unwrap().seed_file.to_text()).unwrap();
        let fake: (String, String) = seed.placements.iter().find(|(_, i)| d.item(i).is_some_and(|i| !i.adv)).map(|(l, _)| (l.clone(), "Progressive Hookshot".to_string())).unwrap();
        seed.placements.insert(fake.0.clone(), fake.1.clone());
        seed.cold.insert(fake.0.clone(), fake.1);
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let ls: Vec<String> = stones(&mut rf).unwrap();
        let said: Vec<(String, Said)> = assign(&d, &seed, &ls).unwrap();
        assert_eq!(said.len(), STONES);
        assert!(said.iter().map(|s| &s.0).eq(ls.iter()));
        assert_eq!(said, assign(&d, &seed, &ls).unwrap());
        for (_, s) in &said {
            if let Said::Item(t) = s {
                assert!(!t.locations.is_empty() && !t.locations.contains(&fake.0), "{t:?}");
            }
        }
        let outs: Vec<Out> = stage(&mut rf, &d, &seed, &said, &[], &crate::npc_hints::Opts::default(), false).unwrap();
        assert_eq!(outs.iter().filter(|o| o.path == FLOW).count(), 1);
        let langs: Vec<String> = languages(&rf).unwrap();
        assert!(!langs.is_empty());
        for f in &langs {
            let o: &Out = outs.iter().find(|o| o.path == *f).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
            let m: msbt::Msbt = text_of(&sarc::parse(&raw).unwrap()).unwrap();
            assert_eq!(labels(&m), ls, "{f}");
            for (l, h) in &said {
                assert_eq!(msbt::to_markup(&m.text(l).unwrap()), h.markup().unwrap(), "{f} {l}");
            }
            assert!(m.names().iter().any(|n| n.0.starts_with(got::LABEL)), "{f}");
        }
    }

    #[test]
    fn the_item_article_follows_the_progressive_name() {
        assert_eq!(item_text("Hookshot"), "the Hookshot");
        assert_eq!(item_text("Progressive Hookshot"), "a grappling tool");
        assert_eq!(item_text("Rupees (Treasure Chest Game) (20)"), "a red rupee");
        assert_eq!(item_text("Piece of Heart (Out of Logic)"), "a Piece of Heart");
    }

    #[test]
    fn medallions_are_left_to_the_altar_and_stones_are_still_told() {
        let d: Data = Data::load().unwrap();
        for (i, (m, _)) in crate::npc_hints::MEDALLIONS.iter().enumerate() {
            assert!(at_altar(m) && d.item(m).is_some_and(|x| x.adv), "{m}");
            let put: std::collections::BTreeMap<String, String> = [
                ("KF Midos Top Left Chest".to_string(), m.to_string()),
                ("HF Southeast Grotto Chest".to_string(), ["Kokiri Emerald", "Goron Ruby", "Zora Sapphire"][i % 3].to_string()),
            ]
            .into();
            let seed: SeedFile = SeedFile::new("altar", &crate::settings::Settings::default(), &d.scan.game, put).unwrap();
            let got: Vec<String> = candidates(&d, &seed).into_iter().map(|h| h.item).collect();
            assert_eq!(got, vec![item_text(["Kokiri Emerald", "Goron Ruby", "Zora Sapphire"][i % 3])], "{m}");
        }
    }

    #[test]
    fn the_new_menu_scrubs_hint_their_dungeon_or_area_like_their_neighbours() {
        let d: Data = Data::load().unwrap();
        for (n, near) in [
            ("Dodongos Cavern Business Scrub", "Dodongos Cavern Map Chest"),
            ("Bottom of the Well Business Scrub", "Bottom of the Well Map Chest"),
            ("Shadow Temple Business Scrub", "Shadow Temple Map Chest"),
            ("HF Grotto South of LLR Wall Business Scrub Seeds", "HF Cow Grotto Cow"),
            ("HF Grotto South of LLR Wall Business Scrub Nuts", "HF Cow Grotto Cow"),
            ("HF Grotto South of LLR Wall Business Scrub Bombs", "HF Cow Grotto Cow"),
            ("LW Theater Business Scrub Potion", "LW Deku Scrub Near Bridge"),
            ("LW Theater Business Scrub Bug", "LW Deku Scrub Near Bridge"),
        ] {
            let want: Option<String> = area_of(&d, near);
            assert!(want.is_some(), "{near}");
            assert_eq!(area_of(&d, n), want, "{n}");
        }
    }

    #[test]
    fn a_location_nothing_else_knows_is_placed_by_its_name() {
        let d: Data = Data::load().unwrap();
        for l in &d.cat.locs {
            assert!(area_of(&d, &l.name).is_some(), "{}", l.name);
        }
        for (n, want) in [
            ("HF Made Up Spot", "Hyrule Field"),
            ("LW Made Up Spot", "the Lost Woods"),
            ("GF Made Up Spot", "the Gerudo Fortress"),
            ("Hideout Made Up Spot", "the Gerudo Fortress"),
            ("DMT Made Up Spot", "Death Mountain Trail"),
            ("OGC Made Up Spot", "the area outside Ganon's Castle"),
            ("Dodongos Cavern Made Up Spot", "Dodongo's Cavern"),
            ("Bottom of the Well Made Up Spot", "the Bottom of the Well"),
            ("Shadow Temple Made Up Spot", "the Shadow Temple"),
            ("Ganons Castle Made Up Spot", "Ganon's Castle"),
        ] {
            assert_eq!(area_of(&d, n).as_deref(), Some(want), "{n}");
        }
        for n in ["Nowhere", "Business Scrub"] {
            assert_eq!(area_of(&d, n), None, "{n}");
        }
    }

    #[test]
    fn feat_stage_writes_bearded_man_hint_only_when_ganon_soul_on() {
        let Some(root) = ootrr_game::test_romfs::env_os() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let d: Data = Data::load().unwrap();
        let mut placements: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        placements.insert("KF Midos Top Left Chest".into(), "Ganondorf Soul".into());
        let s: SeedFile = SeedFile {
            seed: "s".into(),
            settings_string: String::new(),
            game: String::new(),
            generator: String::new(),
            placements,
            shops: Default::default(),
            entrances: Default::default(),
            spawns: Default::default(),
            copies: Default::default(),
            named: Default::default(),
            tiers: Default::default(),
            drops: Default::default(),
            kits: Default::default(),
            giver_test: None,
            enemies: Vec::new(),
            plando: false,
            asked: None,
            regates: Default::default(),
            cold: Default::default(),
        };
        let none: crate::npc_hints::Opts = crate::npc_hints::Opts::default();
        let off: Vec<Out> = stage(&mut rf, &d, &s, &[], &[], &none, false).unwrap();
        assert!(off.is_empty());
        let on: Vec<Out> = stage(&mut rf, &d, &s, &[], &[], &none, true).unwrap();
        assert!(!on.is_empty());
        let us: &Out = on.iter().find(|o| o.path == "Mals/USen.Product.110.sarc.zs").unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&us.z).unwrap();
        let files: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
        let e: &sarc::Entry = sarc::get(&files, crate::npc_hints::BEARDED_CHILD_FILE).unwrap();
        let m: msbt::Msbt = msbt::parse(&e.data).unwrap();
        let t: String = msbt::to_markup(&m.text("Talk_200").unwrap()).replace('\n', " ");
        assert!(t.contains("Ganondorf's soul") && t.contains("Kokiri Forest"), "{t}");
    }
}
