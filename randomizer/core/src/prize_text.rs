use crate::dungeon_text::is_english;
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt, Tok};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;
use crate::staging::Out;

pub const SETTING: &str = "prize_text";
pub const NUM: u16 = 620;
pub const NOTE: &str = "Talon's Cucco game and Dampé's race name the real prizes in their lines (English text only).";
const TALON: &str = "EventFlowMsg/Npc_Hylia_Talon_Child.msbt";
const DAMPE: &str = "EventFlowMsg/Npc_Hylia_Dampe_002.msbt";
const MILK_CODE: u16 = 201;
const THINK: &str = "I think";
const BIG: &str = "{0.2:7d00}";

struct Prize {
    file: &'static str,
    location: &'static str,
    keep: Option<&'static str>,
    keys: &'static [&'static str],
}

const PRIZES: [Prize; 3] = [
    Prize { file: TALON, location: "LLR Talons Chickens", keep: Some("Bottle with Milk"), keys: &["Talk_29", "Talk_28", "Talk_30"] },
    Prize { file: DAMPE, location: "Graveyard Dampe Race Hookshot Chest", keep: Some("Progressive Hookshot"), keys: &["Talk_14", "Talk_15", "Talk_16", "Talk_17", "Talk_03", "Talk_55", "Talk_10"] },
    Prize { file: DAMPE, location: "Graveyard Dampe Race High Rupee Chest", keep: None, keys: &["Talk_42", "Talk_49"] },
];

pub struct Job {
    pub file: &'static str,
    pub keys: &'static [&'static str],
    pub phrase: String,
}

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

pub fn jobs(seed: &SeedFile) -> Vec<Job> {
    PRIZES
        .iter()
        .filter_map(|p| {
            let item: &String = seed.placements.get(p.location).filter(|i| Some(i.as_str()) != p.keep)?;
            Some(Job { file: p.file, keys: p.keys, phrase: crate::npc_hints::item_phrase(item) })
        })
        .collect()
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
        (TALON, "Talk_29") => format!("{}{phrase}!", msbt::to_markup(&before_milk(old)[lead.len()..])),
        (TALON, "Talk_28") => "That's the best prize I've got.{5.0} Come on back for another game anytime!".to_string(),
        (TALON, "Talk_30") => format!("I'm so confident in the quality of this prize,{{5.0}} I'm handing over {phrase} to anyone who wins!"),
        (DAMPE, "Talk_14") => "It's a real beauty...".to_string(),
        (DAMPE, "Talk_15") => "one of a kind...".to_string(),
        (DAMPE, "Talk_16") => "and WHOOSH! What a find!".to_string(),
        (DAMPE, "Talk_17") => format!("It's {item}.|I dug it up around here, so it's mine now.|It's Ol' Dampé's finest treasure!|So? You up for the challenge?"),
        (DAMPE, "Talk_03") => format!("You did it, bucko!|Keepin' up with me is no small feat.|Heh heh heh! As promised, I'll be givin' ya my pride and joy.|It's {item}!"),
        (DAMPE, "Talk_55") => "I don't really have much use for it, so have at it.|Bein' a ghost an' all, what would I do with it?".to_string(),
        (DAMPE, "Talk_10") => format!("Somethin' the matter?|That treasure chest holds {item}.|Never mind me. Just take it and go."),
        (DAMPE, "Talk_42") | (DAMPE, "Talk_49") => return promise(old, &item),
        _ => return Err(E::Msg(format!("prize text: {key} of {file} is not a line this feature rewrites"))),
    };
    let laid: String = crate::npc_hints::layout(&body.replace('\n', " "), &prefix);
    msbt::from_markup(&once(&laid, BIG))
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

fn text_file(raw: &[u8], jobs: &[Job]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    for file in [TALON, DAMPE] {
        let here: Vec<&Job> = jobs.iter().filter(|j| j.file == file).collect();
        if here.is_empty() {
            continue;
        }
        let e: &sarc::Entry = sarc::get(&es, file).ok_or_else(|| E::Msg(format!("the language archive has no {file}")))?;
        let mut m: Msbt = msbt::parse(&e.data)?;
        for j in here {
            for key in j.keys {
                let old: Vec<Tok> = m.text(key)?;
                m.put_tokens(key, &lines(&old, file, key, &j.phrase)?)?;
            }
        }
        sarc::set(&mut es, file, m.write()?);
    }
    sarc::write(&es)
}

pub fn stage_text(rf: &mut Romfs, on: bool, seed: &SeedFile, more: &mut Vec<Out>) -> Res<()> {
    let jobs: Vec<Job> = jobs(seed);
    if !on || jobs.is_empty() {
        return Ok(());
    }
    for l in crate::hints::languages(rf)? {
        if is_english(&l) {
            crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| text_file(raw, &jobs))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut s: SeedFile = SeedFile { seed: String::new(), settings_string: String::new(), game: String::new(), generator: String::new(), placements: Default::default(), shops: Default::default(), entrances: Default::default(), copies: Default::default(), named: Default::default(), tiers: Default::default(), drops: Default::default(), kits: Default::default() };
        for (a, b) in p {
            s.placements.insert(a.to_string(), b.to_string());
        }
        s
    }

    const MILK: &str = "{3.0:000000}Find 'em all, and I'll give you the best prize I've\ngot—{5.0}some of the good stuff: {201.15}{201.13}Lon {201.13}Lon milk!";

    fn fits(t: &str) -> bool {
        t.split(crate::npc_hints::PAGE).all(|p| p.split('\n').count() <= crate::npc_hints::LINES && p.split('\n').all(|l| crate::npc_hints::visible(l) <= crate::npc_hints::WIDTH))
    }

    #[test]
    fn a_prize_left_in_place_changes_no_line() {
        assert!(jobs(&seed(&[])).is_empty());
        assert!(jobs(&seed(&[("LLR Talons Chickens", "Bottle with Milk"), ("Graveyard Dampe Race Hookshot Chest", "Progressive Hookshot")])).is_empty());
        let j: Vec<Job> = jobs(&seed(&[("Graveyard Dampe Race Hookshot Chest", "Progressive Bomb Bag"), ("Graveyard Dampe Race High Rupee Chest", "Rupees (20)")]));
        assert_eq!(j.iter().map(|x| x.phrase.as_str()).collect::<Vec<&str>>(), vec!["a Progressive Bomb Bag", "20 rupees"]);
    }

    #[test]
    fn the_milk_promise_keeps_its_voice_and_drops_the_milk() {
        let old: Vec<Tok> = msbt::from_markup(MILK).unwrap();
        let out: String = msbt::to_markup(&lines(&old, TALON, "Talk_29", "a Piece of Heart").unwrap()).replace('\n', " ");
        assert!(out.starts_with("{3.0:000000}"), "{out}");
        assert!(out.contains("a Piece of Heart!") && !out.contains("milk"), "{out}");
        assert!(lines(&old, TALON, "Talk_01", "x").is_err());
        assert!(promise(&old, "x").is_err());
    }

    #[test]
    fn every_english_prize_line_names_the_real_prize_fits_its_box_and_nothing_else_changes() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let item: &str = "the Lens of Truth";
        let all: Vec<Job> = PRIZES.iter().map(|p| Job { file: p.file, keys: p.keys, phrase: item.to_string() }).collect();
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let out: Vec<u8> = text_file(&raw, &all).unwrap();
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
                    let low: String = new.to_lowercase();
                    assert!(!low.contains("milk") && !low.contains("hookshot") && !low.contains("heart-shaped"), "{l} {key} {new}");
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
            for k in ["Talk_29", "Talk_30"] {
                assert!(markup(&out, TALON, k).replace('\n', " ").contains(item), "{l} {k}");
            }
            seen += 1;
        }
        assert!(seen > 0);
    }
}
