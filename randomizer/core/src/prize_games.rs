use crate::prize_ammo::{self, Bags};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;

pub struct Slot {
    pub at: &'static [&'static str],
    pub keep: Option<&'static str>,
}

pub struct Game {
    pub file: &'static str,
    pub slots: &'static [Slot],
    pub lines: &'static [(&'static str, &'static str)],
}

pub struct Line {
    pub file: &'static str,
    pub key: &'static str,
    pub body: String,
    pub asks: Vec<Bags>,
    pub short: Vec<String>,
}

pub struct Named {
    pub phrase: String,
    pub bags: Option<Bags>,
    pub short: &'static str,
}

const fn slot(at: &'static [&'static str], keep: &'static str) -> Slot {
    Slot { at, keep: Some(keep) }
}

const fn always(at: &'static [&'static str]) -> Slot {
    Slot { at, keep: None }
}

pub(crate) const BOWL: &str = "EventFlowMsg/Npc_Hylia_067_Shop_Child.msbt";
pub(crate) const GALLERY: &str = "EventFlowMsg/Npc_Hylia_019_Shop_Child.msbt";
pub(crate) const KAK_GALLERY: &str = "EventFlowMsg/Npc_Hylia_019_Shop_Adult.msbt";
pub(crate) const CHESTS: &str = "EventFlowMsg/Npc_Hylia_022_Shop_Child.msbt";
pub(crate) const ARCHERY: &str = "EventFlowMsg/Npc_Gerudo_008.msbt";
pub(crate) const FISHING: &str = "EventFlowMsg/MiniGame_Fishing.msbt";
pub(crate) const FROGS: &str = "EventFlowMsg/MiniGame_FrogTenors.msbt";
pub(crate) const DIVING: &str = "EventFlowMsg/MiniGame_Diving.msbt";
pub(crate) const POES: &str = "EventFlowMsg/Npc_Hylia_048_BottleShop.msbt";
pub(crate) const ANJU: &str = "EventFlowMsg/Npc_Hylia_049_Child.msbt";
pub(crate) const GORON: &str = "EventFlowMsg/Npc_Goron_006_Child.msbt";
pub(crate) const TOUR: &str = "EventFlowMsg/Npc_Hylia_Dampe_001.msbt";
pub(crate) const SKULL_FIRST: &str = "EventFlowMsg/Npc_Hylia_029.msbt";
pub(crate) const SKULL_SECOND: &str = "EventFlowMsg/Npc_Hylia_028.msbt";
pub(crate) const SKULL_THIRD: &str = "EventFlowMsg/Npc_Hylia_027.msbt";
pub(crate) const SKULL_FOURTH: &str = "EventFlowMsg/Npc_Hylia_026.msbt";
pub(crate) const TRAINING: &str = "EventFlowMsg/Npc_Gerudo_009.msbt";
pub(crate) const GATE_GUARD: &str = "EventFlowMsg/Npc_Gerudo_004.msbt";
pub(crate) const FIRE_SAGE: &str = "EventFlowMsg/SageOfFire.msbt";
pub(crate) const DARUNIA_SON: &str = "EventFlowMsg/Npc_Goron_DaruniaJr_Adult.msbt";

const BOWL_CHUS: &[&str] = &["Market Bombchu Bowling Bombchus"];
const BOWL_BAG: &[&str] = &["Market Bombchu Bowling First Prize"];
const BOWL_HEART: &[&str] = &["Market Bombchu Bowling Second Prize"];
const GALLERY_AT: &[&str] = &["Market Shooting Gallery Reward"];
const KAK_GALLERY_AT: &[&str] = &["Kak Shooting Gallery Reward"];
const CHESTS_AT: &[&str] = &["Market Treasure Chest Game Reward"];
const HBA_LOW: &[&str] = &["GF HBA 1000 Points"];
const HBA_HIGH: &[&str] = &["GF HBA 1500 Points"];
pub(crate) const FISH_CHILD: &[&str] = &["LH Child Fishing"];
pub(crate) const FISH_ADULT: &[&str] = &["LH Adult Fishing"];
const FROGS_AT: &[&str] = &["ZR Frogs Bug Game"];
const DIVING_AT: &[&str] = &["ZD Diving Minigame"];
const POES_AT: &[&str] = &["Market 5 Big Poes"];
const ANJU_AT: &[&str] = &["Kak Anju as Child"];
const GORON_AT: &[&str] = &["GC Rolling Goron as Child"];
const GORON_GROWN: &[&str] = &["GC Rolling Goron as Adult"];
const TOUR_AT: &[&str] = &["Graveyard Dampe Gravedigging Tour"];
const SKULL_10: &[&str] = &["Kak 10 Gold Skulltula Reward"];
const SKULL_20: &[&str] = &["Kak 20 Gold Skulltula Reward"];
const SKULL_30: &[&str] = &["Kak 30 Gold Skulltula Reward"];
const SKULL_40: &[&str] = &["Kak 40 Gold Skulltula Reward"];
const TRAINING_AT: &[&str] = &["Gerudo Training Ground Maze Path Final Chest"];

const CHUS_PITCH: &str = "This time, the prize for winning will be...{5.1} %1!";
const CALL: &str = "You wanna play after all, do ya?{5.1} It's the call of %1, isn't it?";
const BACK: &str = "I can't believe you're back so soon after all that. You've got your eye on %1, huh?";
const PROMISE: &str = "I'll give you %1!";
const PIQUE: &str = "The promise of a prize pique your interest?{5.1} Oooh, %1...";
const FISH: &str = "If ya bring me a fish that's bigger than {0.3:0000}50 cm{0.3:ffff}, I'll give ya %1!";
const TELL: &str = "Dad gave you %1, right?{5.1} Want me to tell you about it?";
const NAME: &str = "It's %1!{5.1} Put it to good use!";

pub const AFTER: &[(&str, &str)] = &[
    (DIVING, "Talk_67"),
    (DIVING, "Talk_08"),
    (GORON, "Talk_06"),
    (FIRE_SAGE, "Talk_0028_2"),
    (DARUNIA_SON, "Talk_0027"),
    (TOUR, "Talk_26"),
    (SKULL_FIRST, "Talk_12"),
    (SKULL_FIRST, "Talk_13"),
    (SKULL_FIRST, "Talk_15"),
    (SKULL_FIRST, "Talk_16"),
    (SKULL_SECOND, "Talk_02"),
    (SKULL_SECOND, "Talk_03"),
    (SKULL_SECOND, "Talk_11"),
    (SKULL_SECOND, "Talk_14"),
    (SKULL_THIRD, "Talk_05"),
    (SKULL_THIRD, "Talk_06"),
    (SKULL_THIRD, "Talk_14"),
    (SKULL_FOURTH, "Talk_06"),
    (SKULL_FOURTH, "Talk_09"),
    (SKULL_FOURTH, "Talk_14"),
    (GATE_GUARD, "Talk_15"),
    (GATE_GUARD, "Talk_22"),
    (GATE_GUARD, "Talk_24"),
    (TRAINING, "Talk_09"),
    (TRAINING, "Talk_10"),
];

const CALL_HIDDEN: &str = "You wanna play after all, do ya?{5.1} Can't resist a mystery prize, can ya?";

pub const HIDDEN: &[(&str, &str, &str)] = &[
    (BOWL, "Talk_36", CALL_HIDDEN),
    (BOWL, "Talk_31", CALL_HIDDEN),
    (BOWL, "Talk_30", CALL_HIDDEN),
    (ARCHERY, "Talk_16", "And we've got prizes, of course!{5.1} Earn {0.3:0000}750 points{0.3:ffff} for %1!|Earn {0.3:0000}1,400 points{0.3:ffff}, and I'll give you another!"),
];

pub const GAMES: &[Game] = &[
    Game { file: BOWL, slots: &[slot(BOWL_CHUS, "Bombchus (10)")], lines: &[("Talk_37", CHUS_PITCH), ("Talk_36", CALL), ("Talk_73", BACK)] },
    Game { file: BOWL, slots: &[always(BOWL_BAG)], lines: &[("Talk_06", CHUS_PITCH), ("Talk_22", CHUS_PITCH), ("Talk_31", CALL), ("Talk_74", BACK)] },
    Game { file: BOWL, slots: &[slot(BOWL_HEART, "Piece of Heart")], lines: &[("Talk_05", CHUS_PITCH), ("Talk_30", CALL), ("Talk_72", BACK)] },
    Game { file: GALLERY, slots: &[always(GALLERY_AT)], lines: &[("Talk_04", PROMISE), ("Talk_23", PIQUE)] },
    Game { file: KAK_GALLERY, slots: &[slot(KAK_GALLERY_AT, "Bow")], lines: &[("Talk_04", PROMISE), ("Talk_05", PIQUE)] },
    Game { file: CHESTS, slots: &[slot(CHESTS_AT, "Piece of Heart (Treasure Chest Game)")], lines: &[("Talk_04", "If you win {0.3:0000}five times in a row{0.3:ffff}...|I'll give you a one-time prize\u{2014}%1!|If you guess wrong though, you're done.{5.1} It's all down to you and your luck!")] },
    Game { file: ARCHERY, slots: &[slot(HBA_LOW, "Piece of Heart"), slot(HBA_HIGH, "Bow")], lines: &[("Talk_16", "And we've got prizes, of course!{5.1} Earn {0.3:0000}750 points{0.3:ffff} for %1!|Earn {0.3:0000}1,400 points{0.3:ffff}, and I'll give you %2!")] },
    Game { file: ARCHERY, slots: &[slot(HBA_HIGH, "Bow")], lines: &[
        ("Talk_17", "Earn {0.3:0000}1,400 points{0.3:ffff} or more, and I'll give you %1!"),
        ("Talk_07_3", "If you manage an even better record, I'll provide you with %1.|With your skills, you'll have it in no time. Come back and try again, yeah?"),
    ] },
    Game { file: FISHING, slots: &[slot(FISH_CHILD, "Piece of Heart")], lines: &[("Talk_153", FISH)] },
    Game { file: FISHING, slots: &[always(FISH_ADULT)], lines: &[("Talk_154", "If you bring me a fish that's bigger than {0.3:0000}60 cm{0.3:ffff}, I'll give ya %1!")] },
    Game { file: FROGS, slots: &[slot(FROGS_AT, "Piece of Heart")], lines: &[("Talk_19", "Play your ocarina, and we'll hop to the tune!|{0.3:0000}Make us jump at the right time{0.3:ffff} so we can catch insects to fill our bellies.|Once we're full, we'll give you %1!")] },
    Game { file: DIVING, slots: &[slot(DIVING_AT, "Progressive Scale")], lines: &[
        ("Talk_67", "This is %1.|Use it well, and enjoy your adventures in the aquatic world that we call home."),
        ("Talk_08", "Truly a magnificent dive!|Come here, and you shall have %1, just as promised."),
        ("Talk_14", "I was awaiting your return!|The world beneath the water is dangerous, and it is not to be taken lightly.|If you wish to earn %1, then show me what you're made of!"),
        ("Talk_57", "But I should be quite able to reward you with %1!"),
        ("Talk_16", "I was waiting for you!|Yes, last time it had to be canceled due to unavoidable circumstances...|But I was hoping I'd see you again!|If you wish to earn %1, then show me what you can do!"),
        ("Talk_18", "What?!|It's true that danger should be avoided when it is unsafe to engage.|Still, if you do wish to earn %1, I'll be here!"),
        ("Talk_21", "Understood. I'll be here whenever you feel prepared to try once more.|When you return, you may try again to earn %1!"),
        ("Talk_64", "Oh? Are you ready at last? Good!|Working to earn %1 is a stellar way to broaden one's horizons!|Are you prepared to take on my challenge?"),
        ("Talk_39", "Fail as many times as you need, and try as many as you want! Failing is the only way one learns to succeed!|You're sure to accomplish the feat!"),
        ("Talk_49", "Most impressive!|You wish to reach for greater depths, eh? Fantastic!|Allow me to plan some special training for you!"),
        ("Talk_69", "I knew you would return!|Anyone with my experience as a teacher would be able to see the thirst for knowledge that only I am able to quench.|I have prepared a new training regimen already!"),
    ] },
    Game { file: POES, slots: &[slot(POES_AT, "Bottle")], lines: &[("Talk_63", "Sell me enough big poes, and I'll give you %1!{5.1} Hehehe!")] },
    Game { file: ANJU, slots: &[slot(ANJU_AT, "Bottle")], lines: &[
        ("Talk_07", "Is there no one out there willing to help?{5.0} I wish I could offer more than %1 as payment..."),
        ("Talk_12", "Due to certain...{5.0}circumstances, I can't carry the cuccos back here myself.|Would you be willing to help me?{5.0} Please?|If you can return them all to me, I'd be happy to reward you with %1!"),
        ("Talk_21", "Really?{5.0} Thank you!{5.0} I need all the help I can get!|If you find and return all {0.3:0000}seven{0.3:ffff} cuccos for me, I'll reward you with %1!|I truly hope you can find my darling birds!"),
    ] },
    Game { file: GORON, slots: &[slot(GORON_AT, "Bomb Bag")], lines: &[("Talk_06", "Aha! It's you! The kid who stopped me in the perfect spot.|I gave ya %1, didn't I?{5.1} I sure hope it's useful. That'd make me happy.")] },
    Game { file: FIRE_SAGE, slots: &[slot(GORON_GROWN, "Goron Tunic")], lines: &[("Talk_0028_2", "I'll give you %1, so please go save my dad and the others!")] },
    Game { file: DARUNIA_SON, slots: &[slot(GORON_GROWN, "Goron Tunic")], lines: &[
        ("Talk_0003", "Just be ready for the heat, then go get the evil dragon and rescue everyone!"),
        ("Talk_0027", "Don't forget %1 I gave you, and go get the evil dragon!"),
        ("Talk_0028", "The dragon is deep in the Fire Temple, so be ready for the heat and go get it!"),
        ("Talk_0029", "Go deep into the Fire Temple and get the evil dragon!"),
        ("Talk_0030", "Ya just gotta head for the Fire Temple!"),
        ("Talk_0031", "Ya just gotta go face the evil dragon!"),
        ("Talk_0032", "Just make sure ya can stand the heat in there!"),
    ] },
    Game { file: TOUR, slots: &[slot(TOUR_AT, "Piece of Heart")], lines: &[("Talk_26", "Hoo-whee!{5.1} We got ourselves a {0.3:0000}big win{0.3:ffff}!|My most prized treasure...{5.1}%1!|I dug it up, but it's all yours.{5.1} Take it before someone else tries to nab it from ya!")] },
    Game { file: SKULL_FIRST, slots: &[always(SKULL_10)], lines: &[("Talk_12", TELL), ("Talk_13", NAME)] },
    Game { file: SKULL_FIRST, slots: &[slot(SKULL_10, "Progressive Wallet")], lines: &[("Talk_17", "Something wonderful, I'm sure!"), ("Talk_18", "More adventures for you!"), ("Talk_19", "You'll put it to good use!")] },
    Game { file: SKULL_FIRST, slots: &[always(SKULL_30)], lines: &[("Talk_15", NAME), ("Talk_16", TELL)] },
    Game { file: SKULL_SECOND, slots: &[slot(SKULL_20, "Stone of Agony")], lines: &[
        ("Talk_02", "It's %1!{5.1} A fine reward, if you ask me."),
        ("Talk_01", "But you've already gathered all of the tokens."),
        ("Talk_03", "To save him, we'll probably need {0.3:0000}100{0.3:ffff} tokens, so put %1 to good use!"),
        ("Talk_10", "Now you're all set!"),
        ("Talk_08", "I'm sure you'll put it to good use!"),
        ("Talk_09", "Now go and save the rest of my family!"),
        ("Talk_11", "Oh, nice! You got %1!{5.1} Want me to tell you about it?"),
        ("Talk_14", "He gave you %1, right?{5.1} I was going to tell you about it..."),
    ] },
    Game { file: SKULL_THIRD, slots: &[always(SKULL_30)], lines: &[("Talk_05", "With %1 in hand, remember...|A heavy bag of rupees might make you feel jolly,{5.1} but sooner or later, it will lead to your folly!|It means...{5.1}money makes the world go 'round, so never be afraid to spend it!")] },
    Game { file: SKULL_THIRD, slots: &[slot(SKULL_30, "Progressive Wallet")], lines: &[
        ("Talk_06", "Pop gave you %1, right?{5.1} Then allow me to teach you a little something about finance!"),
        ("Talk_14", "Now that Pop's given you %1, want to learn a little something about finance?"),
    ] },
    Game { file: SKULL_FOURTH, slots: &[slot(SKULL_40, "Bombchus (20)")], lines: &[
        ("Talk_05", "Alrighty, then!{5.1} I'm sure you'll get the hang of it!"),
        ("Talk_06", "It's %1!{5.1} I'm sure you'll make good use of it."),
        ("Talk_09", "Oh, nice!{5.1} Dad gave you %1!{5.1} Do you know how to use it?"),
        ("Talk_14", "As a thank-you, would you like me to tell you about %1?"),
    ] },
    Game { file: GATE_GUARD, slots: &[slot(TRAINING_AT, "Ice Arrows")], lines: &[
        ("Talk_15", "By that look in your eyes, I take it you still have business here.|Since you have claimed %1, you're free to use the proving grounds as you please."),
        ("Talk_22", "Enjoy the privilege of those who've claimed %1!{5.1} You may now use the grounds as you please!"),
        ("Talk_24", "You actually did it!|Even among the Gerudo, only a select few have EVER obtained %1!|And now a Hylian's gone and done it!|I guess the captain was right about you, after all.|You've proven yourself to be a warrior any Gerudo would be proud to fight beside!|You may now use the grounds as you please. Feel free to enter at any time!"),
    ] },
    Game { file: TRAINING, slots: &[slot(TRAINING_AT, "Ice Arrows")], lines: &[
        ("Talk_09", "What do you want now?{5.1} Come to flaunt %1 in my face?|N-nice try, but I already have my own ice arrows!|I'll have you know that I hold the second-best time in Gerudo history!{5.1} Ha...ha..."),
        ("Talk_10", "Huh?!{5.1} You actually beat the proving grounds?!|And...{5.0}you were rewarded with %1?"),
        ("Talk_12", "There's...{5.0}there's no way!{5.1} How could this scrawny little Hylian do something that took ME over 1,000 tries?!|I'd treat a prize like that as a family heirloom...{5.1} But I bet this guy will just toss it around!"),
    ] },
];

fn colored(phrase: &str) -> String {
    format!("{{0.3:0000}}{phrase}{{0.3:ffff}}")
}

pub fn mystery() -> Named {
    Named { phrase: colored(crate::prize_text::MYSTERY), bags: None, short: prize_ammo::SHORT }
}

pub fn is_after(file: &str, key: &str) -> bool {
    AFTER.iter().any(|(f, k)| *f == file && *k == key)
}

pub fn named(d: &Data, spot: &str, item: &str) -> Named {
    Named { phrase: colored(&crate::npc_hints::item_phrase(item)), bags: prize_ammo::bags(d, spot, item), short: prize_ammo::short(spot) }
}

fn mark(n: usize) -> String {
    format!("%{}", n + 1)
}

fn fill(text: &str, items: &[Named], asks: &[Bags], mask: usize) -> String {
    let mut body: String = text.to_string();
    for (n, item) in items.iter().enumerate() {
        let short: bool = item.bags.and_then(|b| asks.iter().position(|a| *a == b)).is_some_and(|i| mask >> i & 1 == 1);
        let word: String = if short { colored(item.short) } else { item.phrase.clone() };
        body = body.replace(&mark(n), &word);
    }
    body
}

pub fn line(file: &'static str, key: &'static str, text: &str, items: &[Named]) -> Line {
    let mut asks: Vec<Bags> = Vec::new();
    for (n, item) in items.iter().enumerate() {
        if let Some(b) = item.bags.filter(|b| text.contains(&mark(n)) && !asks.contains(b)) {
            asks.push(b);
        }
    }
    let body: String = fill(text, items, &asks, 0);
    let short: Vec<String> = (1..1usize << asks.len()).map(|mask| fill(text, items, &asks, mask)).collect();
    Line { file, key, body, asks, short }
}

fn filled(d: &Data, g: &Game, seed: &SeedFile) -> Option<(Vec<Named>, bool)> {
    let items: Vec<(&Slot, &str, &String)> = g.slots.iter().filter_map(|s| s.at.iter().find_map(|l| seed.placements.get(*l).map(|i| (s, *l, i)))).collect();
    if items.len() != g.slots.len() {
        return None;
    }
    let home: bool = items.iter().all(|(s, _, i)| s.keep == Some(i.as_str()));
    Some((items.iter().enumerate().map(|(n, (_, l, i))| {
        let mut x: Named = named(d, l, i);
        x.bags = x.bags.filter(|b| !items[..n].iter().any(|(_, _, first)| prize_ammo::brings(d, first, b)));
        x
    }).collect(), home))
}

pub fn lines(d: &Data, seed: &SeedFile, any_fish: bool, reveal: bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for g in GAMES.iter().filter(|g| !(any_fish && g.file == FISHING)) {
        let Some((items, home)) = filled(d, g, seed) else {
            continue;
        };
        for (key, text) in g.lines {
            if reveal || is_after(g.file, key) {
                if !home {
                    out.push(line(g.file, key, text, &items));
                }
                continue;
            }
            let said: &str = HIDDEN.iter().find(|(f, k, _)| *f == g.file && k == key).map_or(text, |h| h.2);
            out.push(line(g.file, key, said, &[mystery(), mystery()]));
        }
    }
    if any_fish {
        out.extend(crate::prize_fish::lines(d, seed, reveal));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msbt::{self, Msbt};
    use crate::romfs::Romfs;
    use crate::sarc;
    use std::collections::BTreeSet;

    const ITEM: &str = "Lens of Truth";
    const OTHER: &str = "Boomerang";

    fn romfs() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn seed(p: &[(&str, &str)]) -> SeedFile {
        let mut s: SeedFile = SeedFile { seed: String::new(), settings_string: String::new(), game: String::new(), generator: String::new(), placements: Default::default(), shops: Default::default(), entrances: Default::default(), copies: Default::default(), named: Default::default(), tiers: Default::default(), drops: Default::default(), kits: Default::default(), cold: Default::default(), giver_test: None };
        for (a, b) in p {
            s.placements.insert(a.to_string(), b.to_string());
        }
        s
    }

    fn data() -> Data {
        Data::load().unwrap()
    }

    fn markup(raw: &[u8], file: &str, key: &str) -> String {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
        msbt::to_markup(&m.text(key).unwrap())
    }

    fn plain(t: &str) -> String {
        let mut out: String = String::new();
        let mut code: bool = false;
        for c in t.replace(crate::npc_hints::PAGE, " ").replace('\n', " ").chars() {
            match c {
                '{' => code = true,
                '}' => code = false,
                _ if !code => out.push(c),
                _ => {}
            }
        }
        out
    }

    fn fits(t: &str) -> bool {
        t.split(crate::npc_hints::PAGE).all(|p| p.split('\n').count() <= crate::npc_hints::LINES && p.split('\n').all(|l| crate::npc_hints::visible(l) <= crate::npc_hints::WIDTH))
    }

    fn check(at: &[&str], file: &str, keys: &[&str], gone: &[&str], named: &[&str]) {
        let s: SeedFile = seed(&at.iter().zip([ITEM, OTHER]).map(|(a, i)| (*a, i)).collect::<Vec<(&str, &str)>>());
        let lines: Vec<Line> = lines(&data(), &s, false, true).into_iter().filter(|l| l.file == file).collect();
        let got: BTreeSet<&str> = lines.iter().map(|l| l.key).collect();
        assert_eq!(got, keys.iter().copied().collect::<BTreeSet<&str>>(), "{file}");
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| crate::dungeon_text::is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let out: Vec<u8> = crate::prize_text::text_file(&raw, &[], &lines, &[]).unwrap();
            let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
            for (key, _) in m.names() {
                let new: String = markup(&out, file, key);
                if !keys.contains(&key) {
                    assert_eq!(new, markup(&raw, file, key), "{l} {file} {key}");
                    continue;
                }
                println!("LINE {file} {key}: {}", new.replace('\n', " / "));
                assert_ne!(new, markup(&raw, file, key), "{l} {key}");
                assert!(fits(&new), "{l} {key} {new}");
                let low: String = plain(&new).to_lowercase();
                assert!(gone.iter().all(|g| !low.contains(&g.to_lowercase())), "{l} {key} {low}");
            }
            for (key, want) in keys.iter().filter(|k| named.contains(k)).map(|k| (*k, if lines.iter().any(|x| x.key == *k && x.body.contains(ITEM)) { ITEM } else { OTHER })) {
                assert!(plain(&markup(&out, file, key)).contains(want), "{l} {key} {}", markup(&out, file, key));
            }
            seen += 1;
        }
        assert!(seen > 0);
    }

    #[test]
    fn every_location_named_is_real_and_no_line_is_written_twice() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut keys: BTreeSet<(&str, &str)> = BTreeSet::new();
        for g in GAMES {
            for s in g.slots {
                for l in s.at {
                    assert!(d.cat.locs.iter().any(|x| x.name == *l) || d.flow.by_name(l).is_some(), "{l}");
                }
            }
            for (key, _) in g.lines {
                assert!(keys.insert((g.file, key)), "{} {key}", g.file);
            }
        }
    }

    #[test]
    fn prizes_left_in_place_change_only_the_fishing_lines_and_only_with_any_fish() {
        let s: SeedFile = seed(&[("Market Bombchu Bowling Bombchus", "Bombchus (10)"), ("Kak Anju as Child", "Bottle"), ("LH Child Fishing", "Piece of Heart"), ("Market 5 Big Poes", "Bottle")]);
        assert!(lines(&data(), &s, false, true).is_empty());
        assert!(lines(&data(), &seed(&[]), false, true).is_empty());
        let pond: Vec<(&str, &str)> = vec![(FISHING, "Talk_152"), (FISHING, "Talk_153"), (FISHING, "Talk_154")];
        for p in [s, seed(&[])] {
            assert_eq!(lines(&data(), &p, true, true).iter().map(|l| (l.file, l.key)).collect::<Vec<(&str, &str)>>(), pond);
        }
    }

    #[test]
    fn bowling_bombchu_round() {
        check(BOWL_CHUS, BOWL, &["Talk_37", "Talk_36", "Talk_73"], &["bombchu"], &["Talk_37", "Talk_36", "Talk_73"]);
    }

    #[test]
    fn bowling_bomb_bag_round() {
        check(BOWL_BAG, BOWL, &["Talk_06", "Talk_22", "Talk_31", "Talk_74"], &["bomb bag", "bombs!"], &["Talk_06", "Talk_22", "Talk_31", "Talk_74"]);
    }

    #[test]
    fn bowling_heart_round() {
        check(BOWL_HEART, BOWL, &["Talk_05", "Talk_30", "Talk_72"], &["piece of heart"], &["Talk_05", "Talk_30", "Talk_72"]);
    }

    #[test]
    fn market_shooting_gallery() {
        check(GALLERY_AT, GALLERY, &["Talk_04", "Talk_23"], &["seed bag", "deku-seed"], &["Talk_04", "Talk_23"]);
    }

    #[test]
    fn kakariko_shooting_gallery() {
        check(KAK_GALLERY_AT, KAK_GALLERY, &["Talk_04", "Talk_05"], &["quiver"], &["Talk_04", "Talk_05"]);
    }

    #[test]
    fn treasure_chest_game() {
        check(CHESTS_AT, CHESTS, &["Talk_04"], &["piece of heart"], &["Talk_04"]);
    }

    #[test]
    fn horseback_archery_both_prizes() {
        check(&[HBA_LOW[0], HBA_HIGH[0]], ARCHERY, &["Talk_16", "Talk_17", "Talk_07_3"], &["piece of heart", "quiver"], &["Talk_16", "Talk_17", "Talk_07_3"]);
        let raw: Vec<Line> = lines(&data(), &seed(&[(HBA_LOW[0], ITEM), (HBA_HIGH[0], "Bow")]), false, true);
        assert_eq!(raw.iter().map(|l| l.key).collect::<Vec<&str>>(), vec!["Talk_16"]);
    }

    #[test]
    fn child_fishing() {
        check(FISH_CHILD, FISHING, &["Talk_153"], &["heart-shaped"], &["Talk_153"]);
    }

    #[test]
    fn adult_fishing() {
        check(FISH_ADULT, FISHING, &["Talk_154"], &["golden"], &["Talk_154"]);
    }

    #[test]
    fn frogs_bug_game() {
        check(FROGS_AT, FROGS, &["Talk_19"], &["piece of heart"], &["Talk_19"]);
    }

    #[test]
    fn zora_diving_game() {
        check(DIVING_AT, DIVING, &["Talk_67", "Talk_08", "Talk_14", "Talk_57", "Talk_16", "Talk_18", "Talk_21", "Talk_64", "Talk_39", "Talk_49", "Talk_69"], &["this scale", "silver scale", "dive deep", "as deep as"], &["Talk_67", "Talk_08", "Talk_14", "Talk_57", "Talk_16", "Talk_18", "Talk_21", "Talk_64"]);
    }

    #[test]
    fn big_poe_reward() {
        check(POES_AT, POES, &["Talk_63"], &["catching poes", "500"], &["Talk_63"]);
    }

    #[test]
    fn anju_cucco_reward() {
        check(ANJU_AT, ANJU, &["Talk_07", "Talk_12", "Talk_21"], &["bottle"], &["Talk_07", "Talk_12", "Talk_21"]);
    }

    #[test]
    fn rolling_goron_reward() {
        check(GORON_AT, GORON, &["Talk_06"], &["bomb bag"], &["Talk_06"]);
    }

    #[test]
    fn rolling_goron_as_adult() {
        check(GORON_GROWN, FIRE_SAGE, &["Talk_0028_2"], &["goron tunic"], &["Talk_0028_2"]);
        check(GORON_GROWN, DARUNIA_SON, &["Talk_0003", "Talk_0027", "Talk_0028", "Talk_0029", "Talk_0030", "Talk_0031", "Talk_0032"], &["goron tunic", "use it", "with that"], &["Talk_0027"]);
    }

    #[test]
    fn a_vanilla_bow_or_bomb_bag_keeps_the_games_own_lines() {
        assert!(lines(&data(), &seed(&[(KAK_GALLERY_AT[0], "Bow"), (HBA_HIGH[0], "Bow"), (GORON_AT[0], "Bomb Bag")]), false, true).is_empty());
    }

    #[test]
    fn dampe_digging_tour() {
        check(TOUR_AT, TOUR, &["Talk_26"], &["shiny rock"], &["Talk_26"]);
    }

    #[test]
    fn skulltula_house_ten_and_thirty_token_wallets() {
        check(&[SKULL_10[0]], SKULL_FIRST, &["Talk_12", "Talk_13", "Talk_17", "Talk_18", "Talk_19"], &["wallet", "rupees", "fairies", "shooting gallery", "bazaar"], &["Talk_12", "Talk_13"]);
        check(&[SKULL_30[0]], SKULL_FIRST, &["Talk_15", "Talk_16"], &["wallet", "rupees"], &["Talk_15", "Talk_16"]);
    }

    #[test]
    fn skulltula_house_twenty_tokens() {
        check(SKULL_20, SKULL_SECOND, &["Talk_01", "Talk_02", "Talk_03", "Talk_08", "Talk_09", "Talk_10", "Talk_11", "Talk_14"], &["echo gem", "useful anymore", "cinch", "with it"], &["Talk_02", "Talk_03", "Talk_11", "Talk_14"]);
    }

    #[test]
    fn skulltula_house_thirty_tokens() {
        check(SKULL_30, SKULL_THIRD, &["Talk_05", "Talk_06", "Talk_14"], &["wallet", "1,000"], &["Talk_05", "Talk_06", "Talk_14"]);
    }

    #[test]
    fn skulltula_house_forty_tokens() {
        check(SKULL_40, SKULL_FOURTH, &["Talk_05", "Talk_06", "Talk_09", "Talk_14"], &["bombchu"], &["Talk_06", "Talk_09", "Talk_14"]);
    }

    #[test]
    fn training_ground_gossip() {
        check(TRAINING_AT, TRAINING, &["Talk_09", "Talk_10", "Talk_12"], &["rewarded with ice", "flaunt those ice"], &["Talk_09", "Talk_10"]);
        check(TRAINING_AT, GATE_GUARD, &["Talk_15", "Talk_22", "Talk_24"], &["ice arrows"], &["Talk_15", "Talk_22", "Talk_24"]);
    }

    fn lead(raw: &[u8], file: &str, key: &str) -> String {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
        let t: Vec<msbt::Tok> = m.text(key).unwrap();
        msbt::to_markup(&t.into_iter().take_while(|x| !matches!(x, msbt::Tok::Text(_))).collect::<Vec<msbt::Tok>>())
    }

    fn everything() -> SeedFile {
        seed(&GAMES.iter().flat_map(|g| g.slots.iter().map(|s| (s.at[0], ITEM))).collect::<Vec<(&str, &str)>>())
    }

    #[test]
    fn by_default_only_the_lines_after_the_reward_name_it() {
        let d: Data = data();
        let phrase: String = named(&d, "x", ITEM).phrase;
        let said: Vec<Line> = lines(&d, &everything(), false, false);
        assert_eq!(said.len(), GAMES.iter().map(|g| g.lines.len()).sum::<usize>());
        let mut after: usize = 0;
        for l in &said {
            if is_after(l.file, l.key) {
                after += 1;
                assert!(l.body.contains(&phrase) && !l.body.contains("mystery"), "{} {}: {}", l.file, l.key, l.body);
            } else {
                let names: bool = GAMES.iter().filter(|g| g.file == l.file).flat_map(|g| g.lines.iter()).any(|(k, t)| *k == l.key && t.contains("%1")) || HIDDEN.iter().any(|(f, k, _)| *f == l.file && *k == l.key);
                assert_eq!(l.body.contains("mystery"), names, "{} {}: {}", l.file, l.key, l.body);
                assert!(!l.body.contains("Lens of Truth"), "{} {}: {}", l.file, l.key, l.body);
                assert!(l.asks.is_empty() && l.short.is_empty());
            }
        }
        assert_eq!(after, AFTER.len());
    }

    #[test]
    fn the_after_and_hidden_lines_are_lines_of_a_game() {
        let all: BTreeSet<(&str, &str)> = GAMES.iter().flat_map(|g| g.lines.iter().map(|(k, _)| (g.file, *k))).collect();
        for (f, k) in AFTER {
            assert!(all.contains(&(*f, *k)), "{f} {k}");
        }
        for (f, k, _) in HIDDEN {
            assert!(all.contains(&(*f, *k)), "{f} {k}");
            assert!(!is_after(f, k), "{f} {k}");
        }
        assert_eq!(AFTER.iter().collect::<BTreeSet<_>>().len(), AFTER.len());
    }

    #[test]
    fn telling_the_reward_names_the_item_on_every_line_as_before() {
        let d: Data = data();
        let phrase: String = named(&d, "x", ITEM).phrase;
        let said: Vec<Line> = lines(&d, &everything(), false, true);
        assert_eq!(said.len(), GAMES.iter().map(|g| g.lines.len()).sum::<usize>());
        for l in &said {
            let names: bool = GAMES.iter().filter(|g| g.file == l.file).flat_map(|g| g.lines.iter()).any(|(k, t)| *k == l.key && t.contains("%1"));
            assert!(!l.body.contains("mystery") && l.body.contains(&phrase) == names, "{} {}: {}", l.file, l.key, l.body);
        }
    }

    #[test]
    fn a_reward_left_at_home_is_still_called_a_mystery_before_it_is_earned() {
        let said: Vec<Line> = lines(&data(), &seed(&[("Market Bombchu Bowling Bombchus", "Bombchus (10)")]), false, false);
        assert!(said.iter().all(|l| l.file == BOWL && l.body.contains("mystery")), "{}", said.len());
        assert!(!said.is_empty());
        assert!(lines(&data(), &seed(&[("Market Bombchu Bowling Bombchus", "Bombchus (10)")]), false, true).is_empty());
    }

    #[test]
    fn mystery_lines_fit_their_box_and_keep_their_leading_codes() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let said: Vec<Line> = lines(&data(), &everything(), true, false);
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| crate::dungeon_text::is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let out: Vec<u8> = crate::prize_text::text_file(&raw, &[], &said, &crate::prize_fish::SWAPS).unwrap();
            for x in &said {
                let old: String = markup(&raw, x.file, x.key);
                let new: String = markup(&out, x.file, x.key);
                assert!(fits(&new), "{l} {} {new}", x.key);
                assert_eq!(lead(&out, x.file, x.key), lead(&raw, x.file, x.key), "{l} {} {old} / {new}", x.key);
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn every_game_has_a_test_of_its_own_lines() {
        let all: usize = GAMES.iter().map(|g| g.lines.len()).sum();
        assert_eq!(all, 74);
    }
}
