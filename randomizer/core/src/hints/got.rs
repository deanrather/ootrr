use std::collections::BTreeMap as BM;
use std::path::Path as P;

use super::{languages, FILE, STONES};
use crate::bfevfl::{idx, Bf, Case, Cont, Event, Flow, Kind as Ev, Val};
use crate::error::{Error, Res};
use crate::logic_items::ItemId;
use crate::msbt::{self, Msbt};
use crate::npc_hints::{self as npc, Edit, Kind, HI as RED, LO as OFF, MEDALLIONS, PAGE};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::{Data, Item};
use crate::staging::Out;
use crate::start_state::{query_slot, slot};
use crate::story_skip::{stage_late, stage_late_file};

pub const GREEN: &str = "{0.3:0300}";
pub const LABEL: &str = "OOTRR_Got_";
pub const ALTAR_LABEL: &str = "OOTRR_Altar_";
pub const ALTAR_FLOW: &str = crate::door_fix::FLOW;
pub const STONE_FLOW: &str = "GossipStone";
pub const STONE_QUERY: &str = "EventQueryGossipStoneCheckInstanceName";
const PREFIX: &str = "OOTRRGot";
const STARTER: &str = "Npc_EventStarter";
const STONE_TALK: &str = "EventTalkWithInstanceNameLabel";
const STONE_LIKE: &str = "GOSSIP_RumorCommon_01";
const MESSAGE: &str = "MessageId";
const LIGHT: &[&str] = crate::ganon_door::LIGHT.flags;

const OWNERS: [(&str, &[&str]); 14] = [
    ("Kokiri Sword", &["IsGet.Weapon_Sword_Kokiri"]),
    ("Master Sword", &[crate::master_sword::GOT]),
    ("Giants Knife", &["IsGet.Weapon_Sword_Giant"]),
    ("Biggoron Sword", &["IsGet.Weapon_Sword_Biggoron"]),
    ("Mirror Shield", &["IsGet.Weapon_Shield_Mirror"]),
    ("Lens of Truth", &["IsGet.Armor_GlassTruth"]),
    ("Iron Boots", &["IsGet.Armor_Adult_HeavyBoot"]),
    ("Hover Boots", &["IsGet.Armor_Adult_HoverBoot"]),
    ("Keaton Mask", &["IsGet.Armor_Child_Mask_Keaton"]),
    ("Skull Mask", &["IsGet.Armor_Child_Mask_Skull"]),
    ("Spooky Mask", &["IsGet.Armor_Child_Mask_Spooky"]),
    ("Bunny Hood", &["IsGet.Armor_Child_Mask_Bunny"]),
    ("Mask of Truth", &["IsGet.Armor_Child_Mask_Truth"]),
    ("Light Arrows", LIGHT),
];

const PLAIN: [&str; 22] = [
    "Boomerang",
    "Megaton Hammer",
    "Dins Fire",
    "Farores Wind",
    "Nayrus Love",
    "Fire Arrows",
    "Ice Arrows",
    "Stone of Agony",
    "Gerudo Membership Card",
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
const PLAIN_KINDS: [&str; 2] = ["Song", "DungeonReward"];
const AMMO_FAMILIES: [&str; 2] = ["NutBag", "StickBag"];

pub struct Talks {
    pub kind: Kind,
    pub flow: &'static str,
    pub file: &'static str,
    pub labels: &'static [&'static str],
    pub name: &'static str,
    pub flags: &'static [&'static str],
}

pub const TALKS: [Talks; 4] = [
    Talks { kind: Kind::Sheik, flow: "Npc_Hylia_Sheik_Adult", file: npc::SHEIK_FILE, labels: &npc::SHEIK_TALKS, name: "Light Arrows", flags: LIGHT },
    Talks { kind: Kind::Malon, flow: "Goto_HyruleCastle", file: npc::MALON_FILE, labels: &npc::MALON_TALKS, name: "weird egg", flags: &["IsGet.Item_WeirdEgg"] },
    Talks { kind: Kind::Mido, flow: "Npc_Kokiri_Mido_Child", file: npc::MIDO_FILE, labels: &npc::MIDO_TALKS, name: "Kokiri Sword", flags: &["IsGet.Weapon_Sword_Kokiri"] },
    Talks { kind: Kind::Saria, flow: "Npc_Kokiri_Saria_Child_SacredForestMeadow", file: npc::SARIA_FILE, labels: &npc::SARIA_TALKS, name: "magic power", flags: &["IsGet.Item_FairyBless_MP"] },
];

pub const MEDAL_FLAGS: [&[&str]; 6] = [
    &["IsGet.Item_Medal_Forest"],
    &["IsGet.Item_Medal_Fire"],
    &["IsGet.Item_Medal_Water"],
    &["IsGet.Item_Medal_Shadow"],
    &["IsGet.Item_Medal_Spirit"],
    &["IsGet.Item_Medal_Light"],
];

pub fn files() -> Vec<String> {
    TALKS.iter().map(|t| t.flow).chain([ALTAR_FLOW]).map(|f| format!("Event/EventFlow/{f}.bfevfl.zs")).collect()
}

#[derive(Clone, Debug, Default)]
pub struct Held {
    copies: BM<String, usize>,
    start: BM<String, usize>,
}

impl Held {
    pub fn read(d: &Data, seed: &SeedFile) -> Held {
        let seed: &SeedFile = &crate::key_rings::whole(seed);
        let Ok((w, place)) = crate::slice::starts::rebuild(d, seed) else {
            return Held::default();
        };
        let name = |i: ItemId| -> String { w.items.names[i].clone() };
        let mut h: Held = Held::default();
        for i in seed
            .placements
            .values()
            .cloned()
            .chain(w.real.iter().filter(|l| !seed.placements.contains_key(&w.locs[**l].name)).filter_map(|l| place.get(*l)).map(name))
            .chain(crate::slice::data::away().items.into_iter().map(|(i, _)| i))
        {
            *h.copies.entry(i).or_default() += 1;
        }
        for (i, n) in &w.start {
            *h.start.entry(name(*i)).or_default() += *n as usize;
        }
        h
    }

    pub fn flags(&self, d: &Data, raw: &str) -> Vec<String> {
        let copies: usize = self.copies.get(raw).copied().unwrap_or(0);
        let start: usize = self.start.get(raw).copied().unwrap_or(0);
        if copies == 0 {
            return Vec::new();
        }
        if let Some(f) = d.family(raw) {
            if AMMO_FAMILIES.contains(&f) {
                return Vec::new();
            }
            let tiers: &[&str] = crate::progressive::owners(f).unwrap_or_default();
            return tiers.get(start + copies - 1).map(|t| format!("IsGet.{t}")).into_iter().collect();
        }
        if copies > 1 || start > 0 {
            return Vec::new();
        }
        unique(d, raw)
    }
}

fn unique(d: &Data, raw: &str) -> Vec<String> {
    if let Some(b) = crate::enemy_souls::of_item(raw).or_else(|| crate::boss_souls::of_item(raw)) {
        return vec![b.flag.to_string()];
    }
    if let Some((_, f)) = OWNERS.iter().find(|(n, _)| *n == raw) {
        return f.iter().map(|x| x.to_string()).collect();
    }
    let Some(i): Option<&Item> = d.item(raw).filter(|i| PLAIN.contains(&raw) || PLAIN_KINDS.contains(&i.kind.as_str())) else {
        return Vec::new();
    };
    i.actor.iter().map(|a| format!("IsGet.{a}")).collect()
}

pub fn paint(markup: &str, name: &str) -> String {
    let mut out: String = String::new();
    let mut rest: &str = markup;
    while let Some(i) = rest.find(RED) {
        let body: &str = &rest[i + RED.len()..];
        let inner: Option<String> = body.find(OFF).map(|j| body[..j].replace(PAGE, " ").split_whitespace().collect::<Vec<&str>>().join(" "));
        out.push_str(&rest[..i]);
        out.push_str(if inner.as_deref() == Some(name) { GREEN } else { RED });
        rest = body;
    }
    out.push_str(rest);
    out
}

pub fn altar_text(red: &str, have: u32) -> String {
    MEDALLIONS.iter().enumerate().filter(|(i, _)| have & (1 << i) != 0).fold(red.to_string(), |t, (_, (m, _))| paint(&t, m))
}

fn altar_label(have: u32) -> String {
    format!("{ALTAR_LABEL}{have:02}")
}

pub fn message(file: &str, label: &str) -> String {
    format!("{}:{label}", file.trim_end_matches(".msbt"))
}

fn flow_mut<'a>(b: &'a mut Bf, name: &str) -> Res<&'a mut Flow> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == name).ok_or_else(|| Error::Msg(format!("got hints: no flow {name}, the game files differ")))?;
    if f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Err(Error::Msg(format!("got hints: {name} was already patched")));
    }
    Ok(f)
}

pub fn said(e: &Event) -> Option<&str> {
    match (&e.kind, e.kind.params()?.get(MESSAGE)?) {
        (Ev::Action { .. }, Val::Str(s)) => Some(s),
        _ => None,
    }
}

pub fn is_green_stone(e: &Event) -> bool {
    said(e).is_some_and(|m| m.starts_with(&message(FILE, LABEL)))
}

fn talks(f: &Flow, msg: &str) -> Vec<usize> {
    (0..f.events.len()).filter(|i| said(&f.events[*i]) == Some(msg)).collect()
}

fn retell(f: &mut Flow, at: usize, msg: String) -> Res<u16> {
    let mut k: Ev = f.events[at].kind.clone();
    let to: &mut Val = k.params_mut().and_then(|c| c.items.iter_mut().find(|(n, _)| n == MESSAGE)).map(|(_, v)| v).ok_or(Error::Format("got hints: the talk event names no message"))?;
    *to = Val::Str(msg);
    f.push_as(PREFIX, k)
}

fn ask<S: AsRef<str>>(f: &mut Flow, flags: &[S], yes: u16, no: u16) -> Res<u16> {
    let (actor, query): (u16, u16) = query_slot(f, "GameDataActor", "EventQueryIsGameDataBool")?;
    let mut at: u16 = no;
    for flag in flags.iter().rev() {
        let c: Cont = Cont { items: vec![("GameDataName".to_string(), Val::Str(flag.as_ref().to_string())), ("Index".to_string(), Val::Int(-1))] };
        at = f.push_as(PREFIX, Ev::Switch { actor, query, cases: vec![Case { val: 0, ev: yes }, Case { val: 1, ev: at }], params: Some(c) })?;
    }
    Ok(at)
}

fn divert(f: &mut Flow, from: u16, to: u16, upto: usize) {
    let turn = |x: &mut u16| {
        if *x == from {
            *x = to;
        }
    };
    for e in f.events[..upto].iter_mut() {
        match &mut e.kind {
            Ev::Action { next, .. } | Ev::Sub { next, .. } | Ev::Join { next } => turn(next),
            Ev::Switch { cases, .. } | Ev::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| turn(&mut c.ev)),
            Ev::Fork { join, forks } => {
                turn(join);
                forks.iter_mut().for_each(turn);
            }
            Ev::Label { .. } => {}
        }
    }
    f.entries.iter_mut().for_each(|e| turn(&mut e.main));
}

fn tree(f: &mut Flow, at: usize, needs: &[&[&str]], msg: &dyn Fn(u32) -> Option<String>, i: usize, have: u32) -> Res<u16> {
    if i == needs.len() {
        return match msg(have) {
            Some(m) => retell(f, at, m),
            None => idx(at),
        };
    }
    let yes: u16 = tree(f, at, needs, msg, i + 1, have | (1 << i))?;
    let no: u16 = tree(f, at, needs, msg, i + 1, have)?;
    ask(f, needs[i], yes, no)
}

fn split(f: &mut Flow, from: &str, needs: &[&[&str]], msg: &dyn Fn(u32) -> Option<String>) -> Res<()> {
    let found: Vec<usize> = talks(f, from);
    if found.is_empty() {
        return Err(Error::Msg(format!("got hints: {} never says {from}, the game files differ", f.name)));
    }
    for at in found {
        let upto: usize = f.events.len();
        let head: u16 = tree(f, at, needs, msg, 0, 0)?;
        divert(f, idx(at)?, head, upto);
    }
    Ok(())
}

pub fn patch_talks(b: &mut Bf, t: &Talks) -> Res<()> {
    let f: &mut Flow = flow_mut(b, t.flow)?;
    for l in t.labels {
        split(f, &message(t.file, l), &[t.flags], &|have| (have != 0).then(|| message(t.file, &format!("{LABEL}{l}"))))?;
    }
    Ok(())
}

pub fn patch_altar(b: &mut Bf) -> Res<()> {
    let f: &mut Flow = flow_mut(b, ALTAR_FLOW)?;
    split(f, &message(npc::ALTAR_FILE, npc::ALTAR_LABEL), &MEDAL_FLAGS, &|have| Some(message(npc::ALTAR_FILE, &altar_label(have))))
}

pub fn patch_stones(raw: &[u8], stones: &[(String, Vec<String>)]) -> Res<Vec<u8>> {
    if stones.iter().all(|(_, flags)| flags.is_empty()) {
        return Ok(raw.to_vec());
    }
    if stones.len() != STONES {
        return Err(Error::Format("got hints: the stone query needs every gossip stone, the game files differ"));
    }
    let mut b: Bf = Bf::parse(raw)?;
    let f: &mut Flow = flow_mut(&mut b, STONE_FLOW)?;
    let (actor, act): (u16, u16) = slot(f, STARTER, STONE_TALK)?;
    let old: Vec<(usize, u16)> = f.events.iter().enumerate().filter_map(|(i, e)| match &e.kind {
        Ev::Action { next, actor: a, act: x, .. } if (*a, *x) == (actor, act) => Some((i, *next)),
        _ => None,
    }).collect();
    let like: Vec<usize> = talks(f, &message(FILE, STONE_LIKE));
    let (&[(red, after)], &[like]) = (old.as_slice(), like.as_slice()) else {
        return Err(Error::Format("got hints: the gossip stone talk events were not found, the game files differ"));
    };
    let red: u16 = idx(red)?;
    let upto: usize = f.events.len();
    let mut cases: Vec<Case> = Vec::new();
    for (n, (label, flags)) in stones.iter().enumerate() {
        let mut ev: u16 = red;
        if !flags.is_empty() {
            let green: u16 = retell(f, like, message(FILE, &format!("{LABEL}{label}")))?;
            if let Ev::Action { next, .. } = &mut f.events[usize::from(green)].kind {
                *next = after;
            }
            ev = ask(f, flags, green, red)?;
        }
        cases.push(Case { val: n as u32, ev });
    }
    cases.push(Case { val: STONES as u32, ev: red });
    let (actor, query): (u16, u16) = query_slot(f, STARTER, STONE_QUERY)?;
    let head: u16 = f.push_as(PREFIX, Ev::Switch { actor, query, cases, params: None })?;
    divert(f, red, head, upto);
    b.write_checked()
}

fn edit_file(es: &mut Vec<Entry>, file: &str, edit: impl FnOnce(&mut Msbt) -> Res<()>) -> Res<()> {
    let mut m: Msbt = msbt::parse(&sarc::get(es, file).ok_or_else(|| Error::Msg(format!("got hints: the language archive has no {file}")))?.data)?;
    edit(&mut m)?;
    sarc::set(es, file, m.write()?);
    Ok(())
}

pub fn apply_text(raw: &[u8], on: &[&Talks], altar: bool) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    for t in on {
        edit_file(&mut es, t.file, |m| {
            for l in t.labels {
                let red: String = msbt::to_markup(&m.text(l)?);
                m.put_markup(&format!("{LABEL}{l}"), &paint(&red, t.name))?;
            }
            Ok(())
        })?;
    }
    if altar {
        edit_file(&mut es, npc::ALTAR_FILE, |m| {
            let red: String = msbt::to_markup(&m.text(npc::ALTAR_LABEL)?);
            for have in 0..1u32 << MEDALLIONS.len() {
                m.put_markup(&altar_label(have), &altar_text(&red, have))?;
            }
            Ok(())
        })?;
    }
    sarc::write(&es)
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P, d: &Data, seed: &SeedFile, o: &npc::Opts) -> Res<()> {
    let told: Vec<Edit> = npc::edits(d, &crate::frost::plain(seed), o);
    let has = |k: Kind| told.iter().any(|e| e.kind == k);
    let on: Vec<&Talks> = TALKS.iter().filter(|t| has(t.kind)).collect();
    let altar: bool = has(Kind::Altar);
    if on.is_empty() && !altar {
        return Ok(());
    }
    for t in &on {
        stage_late(rf, late, work, t.flow, |b| patch_talks(b, t))?;
    }
    if altar {
        stage_late(rf, late, work, ALTAR_FLOW, patch_altar)?;
    }
    for l in languages(rf)? {
        stage_late_file(rf, late, work, &l, |raw| apply_text(raw, &on, altar))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::flow::NONE;
    use crate::flags::{hash_name, FlagList};
    use crate::hints::{apply, labels, unmask, Hint, Said, Told};
    use crate::settings::Settings;
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    fn romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(Romfs::open(&p).unwrap())
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn held(copies: &[(&str, usize)], start: &[(&str, usize)]) -> Held {
        let map = |v: &[(&str, usize)]| -> BM<String, usize> { v.iter().map(|(k, n)| (k.to_string(), *n)).collect() };
        Held { copies: map(copies), start: map(start) }
    }

    fn one(d: &Data, item: &str) -> Vec<String> {
        held(&[(item, 1)], &[]).flags(d, item)
    }

    fn seed(pairs: &[(&str, &str)]) -> SeedFile {
        let m: BM<String, String> = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        SeedFile::new("s", &Settings::default(), "g", m).unwrap()
    }

    fn param<'a>(e: &'a Event, k: &str) -> Option<&'a str> {
        match e.kind.params()?.get(k)? {
            Val::Str(s) => Some(s),
            _ => None,
        }
    }

    fn walk(f: &Flow, mut at: u16, stone: u32, on: &BS<&str>) -> u16 {
        while at != NONE && f.events[usize::from(at)].name.starts_with(PREFIX) {
            let e: &Event = &f.events[usize::from(at)];
            let Ev::Switch { cases, .. } = &e.kind else {
                return at;
            };
            let val: u32 = param(e, "GameDataName").map_or(stone, |g| u32::from(!on.contains(g)));
            at = cases.iter().find(|c| c.val == val).unwrap().ev;
        }
        at
    }

    fn next(f: &Flow, at: u16) -> u16 {
        match &f.events[usize::from(at)].kind {
            Ev::Action { next, .. } => *next,
            _ => panic!("event {at} is no action"),
        }
    }

    fn back(b: &Bf) -> Bf {
        Bf::parse(&b.write_checked().unwrap()).unwrap()
    }

    fn vanilla(rf: &mut Romfs, flow: &str) -> Bf {
        Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap()).unwrap()
    }

    fn leads(f: &Flow, upto: usize) -> Vec<u16> {
        let mut out: Vec<u16> = f.entries.iter().map(|e| e.main).collect();
        out.extend(f.events[..upto].iter().flat_map(|e| e.kind.nexts()));
        out
    }

    fn text_of(raw: &[u8], file: &str, label: &str) -> String {
        let es: Vec<Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
        msbt::to_markup(&m.text(label).unwrap())
    }

    #[test]
    fn feat_unique_items_read_the_flag_of_what_link_holds() {
        let d: Data = Data::load().unwrap();
        for (item, want) in [
            ("Kokiri Sword", "IsGet.Weapon_Sword_Kokiri"),
            ("Master Sword", "IsGet.Weapon_Sword_Master"),
            ("Lens of Truth", "IsGet.Armor_GlassTruth"),
            ("Mirror Shield", "IsGet.Weapon_Shield_Mirror"),
            ("Boomerang", "IsGet.Item_Boomerang"),
            ("Zeldas Letter", "IsGet.Item_ZeldaLetter"),
            ("Song of Storms", "IsGet.Item_Melody_StormSong"),
            ("Kokiri Emerald", "IsGet.Item_Stone_Forest"),
            ("Shadow Medallion", "IsGet.Item_Medal_Shadow"),
            ("Ganondorf Soul", crate::boss_souls::GANON_FLAG),
        ] {
            assert_eq!(one(&d, item), vec![want.to_string()], "{item}");
        }
        assert_eq!(one(&d, "Light Arrows"), vec!["IsGet.Item_Arrow_Light".to_string(), "IsGet.Pouch_Range_BowAndArrow_Light".to_string()]);
        for i in d.items.iter().filter(|i| i.kind == "EnemySoul" || i.kind == "BossSoul") {
            let f: Vec<String> = one(&d, &i.name);
            assert!(f.len() == 1 && f[0].starts_with("Ootrr_"), "{} {f:?}", i.name);
        }
        for name in PLAIN {
            assert_eq!(one(&d, name).len(), 1, "{name}");
        }
    }

    #[test]
    fn feat_a_progressive_item_reads_the_tier_that_needs_every_copy() {
        let d: Data = Data::load().unwrap();
        for (item, copies, start, want) in [
            ("Progressive Hookshot", 2, 0, Some("IsGet.Item_Longshot")),
            ("Progressive Hookshot", 1, 1, Some("IsGet.Item_Longshot")),
            ("Progressive Hookshot", 1, 0, Some("IsGet.Item_Hookshot")),
            ("Progressive Hookshot", 2, 1, None),
            ("Progressive Strength Upgrade", 3, 0, Some("IsGet.Armor_Adult_Gauntlet_Gold")),
            ("Bow", 1, 0, Some("IsGet.Weapon_Range_Bow")),
            ("Slingshot", 2, 0, Some("IsGet.Item_BulletBag_Medium")),
            ("Bomb Bag", 3, 0, Some("IsGet.Item_BombBag_Large")),
            ("Progressive Wallet", 2, 0, Some("IsGet.Item_Wallet_Large")),
            ("Progressive Scale", 2, 0, Some("IsGet.Item_Scale_Gold")),
            ("Magic Meter", 2, 0, Some("IsGet.Item_FairyBless_MPDouble")),
            ("Ocarina", 2, 0, Some("IsGet.Item_Ocarina_Time")),
        ] {
            let got: Vec<String> = held(&[(item, copies)], &[(item, start)]).flags(&d, item);
            assert_eq!(got.first().map(String::as_str), want, "{item} {copies} {start}");
        }
        let child: Data = crate::child_wallet::with(d, true);
        for (n, want) in [(1, "Small"), (3, "Large")] {
            assert_eq!(held(&[("Progressive Wallet", n)], &[]).flags(&child, "Progressive Wallet"), vec![format!("IsGet.Item_Wallet_{want}")]);
        }
    }

    #[test]
    fn feat_items_link_can_hold_without_the_hinted_copy_stay_red() {
        let d: Data = Data::load().unwrap();
        for item in [
            "Bottle",
            "Bottle with Milk",
            "Rutos Letter",
            "Bombchus (10)",
            "Bombchu Bag",
            "Magic Bean",
            "Rupees (200)",
            "Piece of Heart",
            "Deku Shield",
            "Hylian Shield",
            "Goron Tunic",
            "Zora Tunic",
            "Deku Nut Capacity",
            "Deku Stick Capacity",
            "Triforce Piece",
            "Nobody's Item",
        ] {
            assert!(one(&d, item).is_empty(), "{item}");
        }
        assert!(held(&[("Boomerang", 2)], &[]).flags(&d, "Boomerang").is_empty());
        assert!(held(&[("Boomerang", 1)], &[("Boomerang", 1)]).flags(&d, "Boomerang").is_empty());
        assert!(held(&[], &[]).flags(&d, "Boomerang").is_empty());
    }

    #[test]
    fn feat_a_seed_counts_its_placed_and_its_unshuffled_copies() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[("KF Midos Top Left Chest", "Boomerang"), ("KF Midos Top Right Chest", "Boomerang")]);
        let h: Held = Held::read(&d, &s);
        assert!(h.copies["Boomerang"] >= 2, "{:?}", h.copies);
        assert!(h.flags(&d, "Boomerang").is_empty());
        assert_eq!(h.copies.get("Progressive Hookshot"), Some(&2));
        assert_eq!(h.flags(&d, "Progressive Hookshot"), vec!["IsGet.Item_Longshot".to_string()]);
    }

    #[test]
    fn feat_every_flag_is_a_bool_of_the_game() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let l: FlagList = crate::flags_build::load(&mut rf).unwrap();
        let d: Data = Data::load().unwrap();
        let child: Data = crate::child_wallet::with(Data::load().unwrap(), true);
        let mut all: BS<String> = BS::new();
        for data in [&d, &child] {
            for i in &data.items {
                for n in 1..=3 {
                    all.extend(held(&[(&i.name, n)], &[]).flags(data, &i.name));
                }
            }
        }
        all.extend(TALKS.iter().flat_map(|t| t.flags).chain(MEDAL_FLAGS.iter().copied().flatten()).map(|f| f.to_string()));
        let game: Vec<&String> = all.iter().filter(|f| !f.starts_with("Ootrr_")).collect();
        assert!(game.len() > 70, "{}", game.len());
        for f in game {
            assert_eq!(l.by_hash(u64::from(hash_name(f))).map(|x| x.ty.as_str()), Some("Bool"), "{f}");
        }
        assert!(l.by_hash(u64::from(hash_name("IsGet.Item_Boomerangg"))).is_none());
    }

    #[test]
    fn feat_only_the_named_item_turns_green_even_over_a_line_or_page_break() {
        let t: String = format!("{RED}Fire\nMedallion{OFF} in {RED}the Fire Temple{OFF}{PAGE}{RED}Water{PAGE}Medallion{OFF}");
        let want: String = format!("{GREEN}Fire\nMedallion{OFF} in {RED}the Fire Temple{OFF}{PAGE}{RED}Water{PAGE}Medallion{OFF}");
        assert_eq!(paint(&t, "Fire Medallion"), want);
        assert!(paint(&t, "Water Medallion").contains(&format!("{GREEN}Water{PAGE}Medallion")));
        assert_eq!(paint(&t, "Boomerang"), t);
        assert_eq!(paint("", "Boomerang"), "");
    }

    #[test]
    fn feat_the_altar_turns_each_held_medallion_green_and_keeps_places_red() {
        let d: Data = Data::load().unwrap();
        let o: npc::Opts = npc::Opts { on: [Kind::Altar].into_iter().collect() };
        let e: Edit = npc::edits(&d, &seed(&[]), &o).remove(0);
        let red: String = npc::rewrite("Old words.", &e).unwrap();
        let bare = |t: &str| -> String { t.replace(['\n'], " ").replace(PAGE, " ") };
        for have in [0, 1, 0b100100, 0b111111] {
            let t: String = bare(&altar_text(&red, have));
            for (i, (m, _)) in MEDALLIONS.iter().enumerate() {
                let color: &str = if have & (1 << i) != 0 { GREEN } else { RED };
                assert!(t.contains(&format!("{color}{m}{OFF} rests in {RED}")), "{have} {m} {t}");
            }
            assert_eq!(t.matches(GREEN).count() as u32, have.count_ones(), "{t}");
            assert_eq!(t.matches(RED).count() as u32, 12 - have.count_ones(), "{t}");
        }
        assert_eq!(altar_text(&red, 0), red);
    }

    #[test]
    fn feat_each_character_talk_asks_the_flags_first_and_keeps_its_way_on() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for t in &TALKS {
            let old: Bf = vanilla(&mut rf, t.flow);
            let mut b: Bf = old.clone();
            patch_talks(&mut b, t).unwrap();
            assert!(patch_talks(&mut b, t).is_err());
            let b: Bf = back(&b);
            let was: &Flow = old.flows.iter().find(|f| f.name == t.flow).unwrap();
            let f: &Flow = b.flows.iter().find(|f| f.name == t.flow).unwrap();
            let (before, after): (Vec<u16>, Vec<u16>) = (leads(was, was.events.len()), leads(f, was.events.len()));
            assert_eq!(before.len(), after.len());
            let mut turned: BS<u16> = BS::new();
            for (x, y) in before.iter().zip(&after) {
                assert_eq!(walk(f, *y, 0, &BS::new()), *x, "{}", t.flow);
                let hint: Option<&str> = (*x != NONE).then(|| said(&was.events[usize::from(*x)])).flatten().filter(|m| t.labels.iter().any(|l| *m == message(t.file, l)));
                let Some(m) = hint else {
                    assert_eq!(x, y);
                    continue;
                };
                turned.insert(*x);
                for flag in t.flags {
                    let g: u16 = walk(f, *y, 0, &[*flag].into_iter().collect());
                    let green: String = m.replace(":", &format!(":{LABEL}"));
                    assert_eq!(said(&f.events[usize::from(g)]), Some(green.as_str()));
                    assert_eq!(walk(f, next(f, g), 0, &BS::new()), next(was, *x));
                }
            }
            let all: usize = t.labels.iter().map(|l| talks(was, &message(t.file, l)).len()).sum();
            assert_eq!(turned.len(), all, "{}", t.flow);
        }
    }

    #[test]
    fn feat_the_altar_flow_picks_the_text_of_the_held_medallions() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let old: Bf = vanilla(&mut rf, ALTAR_FLOW);
        let mut b: Bf = old.clone();
        patch_altar(&mut b).unwrap();
        let b: Bf = back(&b);
        let (was, f): (&Flow, &Flow) = (&old.flows[0], &b.flows[0]);
        let n: usize = was.events.len();
        let msg: String = message(npc::ALTAR_FILE, npc::ALTAR_LABEL);
        assert_eq!(talks(was, &msg).len(), 2);
        assert_eq!(f.events.len(), n + 2 * (63 + 64));
        let mut seen: usize = 0;
        for (x, y) in leads(was, n).iter().zip(leads(f, n)) {
            if *x == NONE || said(&was.events[usize::from(*x)]) != Some(msg.as_str()) {
                assert_eq!(*x, y);
                continue;
            }
            seen += 1;
            for have in 0..64u32 {
                let on: BS<&str> = MEDAL_FLAGS.iter().enumerate().filter(|(i, _)| have & (1 << i) != 0).flat_map(|(_, m)| m.iter().copied()).collect();
                let g: u16 = walk(f, y, 0, &on);
                assert_eq!(said(&f.events[usize::from(g)]), Some(message(npc::ALTAR_FILE, &altar_label(have)).as_str()));
                assert_eq!(next(f, g), next(was, *x));
            }
        }
        assert_eq!(seen, 4);
    }

    #[test]
    fn feat_a_found_item_turns_its_stone_green_and_leaves_the_others() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let lang: Vec<u8> = rf.read_zs(crate::required::LANGUAGE).unwrap();
        let hint = |raw: &str| -> Said { Said::Item(Told::wanted(raw, Hint { item: format!("the {raw}"), place: "Goron City".to_string(), family: None }, None)) };
        let ls: Vec<String> = crate::hints::stones(&mut rf).unwrap();
        let said_by: Vec<(String, Said)> = ls.into_iter().zip(0..).map(|(l, n)| (l, if n % 2 == 0 { hint("Boomerang") } else { hint("Bottle") })).collect();
        let d: Data = Data::load().unwrap();
        let flags = |t: &Told| one(&d, &t.raw);
        let (text, stones): (Vec<u8>, Vec<(String, Vec<String>)>) = apply(&lang, &said_by, &flags).unwrap();
        assert_eq!(stones.len(), STONES);
        let es: Vec<Entry> = sarc::parse(&text).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, FILE).unwrap().data).unwrap();
        assert_eq!(labels(&m), stones.iter().map(|s| s.0.clone()).collect::<Vec<String>>());
        for (l, f) in &stones {
            let red: String = text_of(&text, FILE, l);
            assert_eq!(m.find(&format!("{LABEL}{l}")).is_some(), !f.is_empty(), "{l}");
            if !f.is_empty() {
                assert_eq!(text_of(&text, FILE, &format!("{LABEL}{l}")), paint(&red, "the Boomerang"));
                assert!(paint(&red, "the Boomerang").contains(GREEN));
            }
        }
        let raw: Vec<u8> = unmask(&rf.read_zs(crate::hints::FLOW).unwrap()).unwrap();
        let old: Bf = Bf::parse(&raw).unwrap();
        let out: Vec<u8> = patch_stones(&raw, &stones).unwrap();
        assert!(patch_stones(&out, &stones).is_err());
        let b: Bf = Bf::parse(&out).unwrap();
        let (was, f): (&Flow, &Flow) = (&old.flows[0], &b.flows[0]);
        let n: usize = was.events.len();
        let moved: Vec<(u16, u16)> = leads(was, n).into_iter().zip(leads(f, n)).filter(|(x, y)| x != y).collect();
        assert_eq!(moved.len(), 2);
        let on: BS<&str> = ["IsGet.Item_Boomerang"].into_iter().collect();
        for (x, y) in moved {
            for s in 0..=STONES as u32 {
                assert_eq!(walk(f, y, s, &BS::new()), x);
                let g: u16 = walk(f, y, s, &on);
                let green: Option<&(String, Vec<String>)> = stones.get(s as usize).filter(|t| !t.1.is_empty());
                match green {
                    Some((l, _)) => assert_eq!(said(&f.events[usize::from(g)]), Some(message(FILE, &format!("{LABEL}{l}")).as_str())),
                    None => assert_eq!(g, x),
                }
                assert_eq!(next(f, g), next(was, x));
            }
        }
        let none: Vec<(String, Vec<String>)> = stones.iter().map(|s| (s.0.clone(), Vec::new())).collect();
        assert_eq!(patch_stones(&raw, &none).unwrap(), raw);
    }

    #[test]
    fn feat_green_lines_keep_the_prize_words_in_every_language() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[("KF Kokiri Sword Chest", "Bombs (5)"), ("ZR Frogs Ocarina Game", "Kokiri Sword"), ("HC Malon Egg", "Bombs (5)"), ("LH Sun", "Weird Egg")]);
        let o: npc::Opts = npc::Opts { on: npc::KINDS.iter().map(|k| k.0).collect() };
        let told: Vec<Edit> = npc::edits(&d, &s, &o);
        let on: Vec<&Talks> = TALKS.iter().filter(|t| told.iter().any(|e| e.kind == t.kind)).collect();
        assert_eq!(on.len(), TALKS.len());
        let prizes: Vec<crate::prize_text::plan::Edit> = crate::prize_text::plan::edits(&d, &s, false, &o, true);
        for l in languages(&rf).unwrap() {
            let raw: Vec<u8> = npc::apply(&rf.read_zs(&l).unwrap(), &told).unwrap();
            let raw: Vec<u8> = crate::prize_text::apply_archive(&raw, &prizes).unwrap();
            let out: Vec<u8> = apply_text(&raw, &on, true).unwrap();
            for t in &on {
                for x in t.labels {
                    let red: String = text_of(&raw, t.file, x);
                    let green: String = text_of(&out, t.file, &format!("{LABEL}{x}"));
                    assert_eq!(text_of(&out, t.file, x), red);
                    assert!(green.contains(GREEN), "{l} {x} {green}");
                    assert_eq!(green.replace(GREEN, RED), red, "{l} {x}");
                }
            }
            let red: String = text_of(&raw, npc::ALTAR_FILE, npc::ALTAR_LABEL);
            for have in [0, 63] {
                let t: String = text_of(&out, npc::ALTAR_FILE, &altar_label(have));
                assert_eq!(t.matches(GREEN).count() as u32, have.count_ones(), "{l}");
                assert_eq!(t.replace(GREEN, RED), red, "{l}");
            }
        }
    }
}
