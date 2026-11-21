use crate::dungeon_text::is_english;
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt, Tok};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;
use crate::staging::Out;

pub const SETTING: &str = "prize_text";
pub const NUM: u16 = 160;
pub const NOTE: &str = "Talon's Cucco game names the real prize in his lines instead of Lon Lon milk (English text only).";
const MSG_FILE: &str = "EventFlowMsg/Npc_Hylia_Talon_Child.msbt";
const LOCATION: &str = "LLR Talons Chickens";
const VANILLA: &str = "Bottle with Milk";
const PROMISE: &str = "Talk_29";
const REFILL: &str = "Talk_28";
const BOTTLE: &str = "Talk_30";
const MILK_CODE: u16 = 201;

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

pub fn prize(seed: &SeedFile) -> Option<String> {
    seed.placements.get(LOCATION).filter(|i| i.as_str() != VANILLA).map(|i| crate::npc_hints::item_phrase(i))
}

fn before_milk(t: &[Tok]) -> Vec<Tok> {
    t.iter().take_while(|x| !matches!(x, Tok::Code { grp, .. } if *grp == MILK_CODE)).cloned().collect()
}

fn lines(old: &[Tok], key: &str, phrase: &str) -> Res<Vec<Tok>> {
    let lead: Vec<Tok> = old.iter().take_while(|x| !matches!(x, Tok::Text(_))).cloned().collect();
    let body: String = match key {
        PROMISE => format!("{}{phrase}!", msbt::to_markup(&before_milk(old)[lead.len()..])),
        REFILL => "That's the best prize I've got.{5.0} Come on back for another game anytime!".to_string(),
        BOTTLE => format!("I'm so confident in the quality of this prize,{{5.0}} I'm handing over {phrase} to anyone who wins!"),
        _ => return Err(E::Msg(format!("prize text: {key} is not a line this feature rewrites"))),
    };
    let prefix: String = msbt::to_markup(&lead);
    msbt::from_markup(&crate::npc_hints::layout(&body.replace('\n', " "), &prefix))
}

fn text_file(raw: &[u8], phrase: &str) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let e: &sarc::Entry = sarc::get(&es, MSG_FILE).ok_or_else(|| E::Msg(format!("the language archive has no {MSG_FILE}")))?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    for key in [PROMISE, REFILL, BOTTLE] {
        let old: Vec<Tok> = m.text(key)?;
        m.put_tokens(key, &lines(&old, key, phrase)?)?;
    }
    sarc::set(&mut es, MSG_FILE, m.write()?);
    sarc::write(&es)
}

pub fn stage_text(rf: &mut Romfs, on: bool, seed: &SeedFile, more: &mut Vec<Out>) -> Res<()> {
    let Some(phrase) = prize(seed).filter(|_| on) else {
        return Ok(());
    };
    for l in crate::hints::languages(rf)? {
        if is_english(&l) {
            crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| text_file(raw, &phrase))?;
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

    fn markup(raw: &[u8], key: &str) -> String {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, MSG_FILE).unwrap().data).unwrap();
        msbt::to_markup(&m.text(key).unwrap())
    }

    #[test]
    fn the_milk_stays_when_the_prize_is_the_milk() {
        let mut s: SeedFile = SeedFile { seed: String::new(), settings_string: String::new(), game: String::new(), generator: String::new(), placements: Default::default(), shops: Default::default(), entrances: Default::default() };
        assert_eq!(prize(&s), None);
        s.placements.insert(LOCATION.to_string(), VANILLA.to_string());
        assert_eq!(prize(&s), None);
        s.placements.insert(LOCATION.to_string(), "Progressive Hookshot".to_string());
        assert_eq!(prize(&s), Some("a Progressive Hookshot".to_string()));
    }

    #[test]
    fn the_promise_line_keeps_its_voice_and_drops_the_milk() {
        let old: Vec<Tok> = msbt::from_markup("{3.0:000000}Find 'em all, and I'll give you the best prize I've\ngot—{5.0}some of the good stuff: {201.15}{201.13}Lon {201.13}Lon milk!").unwrap();
        let out: String = msbt::to_markup(&lines(&old, PROMISE, "a Piece of Heart").unwrap()).replace('\n', " ");
        assert!(out.starts_with("{3.0:000000}"), "{out}");
        assert!(out.contains("a Piece of Heart!") && !out.contains("milk"), "{out}");
        assert!(lines(&old, "Talk_01", "x").is_err());
    }

    fn fits(t: &str) -> bool {
        t.split(crate::npc_hints::PAGE).all(|p| p.split('\n').count() <= crate::npc_hints::LINES && p.split('\n').all(|l| crate::npc_hints::visible(l) <= crate::npc_hints::WIDTH))
    }

    #[test]
    fn rewritten_lines_break_like_the_game_text() {
        let old: Vec<Tok> = msbt::from_markup("{3.0:000000}Find 'em all, and I'll give you the best prize I've\ngot—{5.0}some of the good stuff: {201.15}{201.13}Lon {201.13}Lon milk!").unwrap();
        let pitch: Vec<Tok> = msbt::from_markup("{3.0:100100}One swig of this is sure to cure whatever ails ya!").unwrap();
        for phrase in ["a Piece of Heart", "a Progressive Strength Upgrade", "the Gerudo Membership Card"] {
            for (k, o) in [(PROMISE, &old), (REFILL, &pitch), (BOTTLE, &pitch)] {
                let t: String = msbt::to_markup(&lines(o, k, phrase).unwrap());
                assert!(t.contains('\n') && fits(&t), "{k} {t}");
            }
        }
        let t: String = msbt::to_markup(&lines(&pitch, BOTTLE, "the Lens of Truth").unwrap());
        assert!(t.starts_with("{3.0:100100}I'm so confident"), "{t}");
    }

    #[test]
    fn every_english_talon_prize_line_names_the_real_prize_and_no_milk() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let out: Vec<u8> = text_file(&raw, "the Lens of Truth").unwrap();
            assert!(markup(&out, PROMISE).replace('\n', " ").contains("the Lens of Truth"), "{l}");
            for k in [PROMISE, REFILL, BOTTLE] {
                assert!(!markup(&out, k).to_lowercase().contains("milk"), "{l} {k}");
                assert!(fits(&markup(&out, k)), "{l} {k}: {}", markup(&out, k));
            }
            assert!(markup(&out, BOTTLE).replace('\n', " ").contains("the Lens of Truth"), "{l}");
            assert_eq!(markup(&out, "Talk_11"), markup(&raw, "Talk_11"), "{l}");
            seen += 1;
        }
        assert!(seen > 0);
    }
}
