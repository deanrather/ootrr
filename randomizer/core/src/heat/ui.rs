use crate::error::{Error as E, Res};
use crate::heat::state::GAME_OVER_COUNT;
use crate::msbt::{self, Msbt, Tok};
use crate::sarc::{self, Entry};

pub use crate::heat::score::format_hud_line;

pub const OVERLAY_FILES: [&str; 2] = ["LayoutMsg/MenuOverlay_00.msbt", "LayoutMsg/SystemOverlay_00.msbt"];
pub const GUIDE_BACK: &str = "Guide_Back";
pub const GAME_OVER_FILE: &str = "LayoutMsg/GameOver_00.msbt";
pub const GAME_OVER_TITLE: &str = "T_GameOver_00";
pub const STAFF_ROLL_END_FILE: &str = "LayoutMsg/StaffRollEnd_00.msbt";
pub const STAFF_ROLL_SUBTITLE: &str = "T_SubTitle_00";
pub const SYSTEM_OPTION_FILE: &str = "LayoutMsg/SystemOption_00.msbt";
pub const ZELDA_NOTE_TITLE: &str = "Pa_AmiiboBtn_00-T_BtnTitle_00";
pub const ZELDA_NOTE_OFF: &str = "ZeldaNote_00";
pub const ZELDA_NOTE_ON: &str = "ZeldaNote_01";
pub const ZELDA_NOTE_CAPTION: &str = "ZeldaNoteState_Caption";

pub const HUD_TOGGLE_TITLE: &str = "Score Display";
pub const HUD_TOGGLE_OFF: &str = "Score display hidden";
pub const HUD_TOGGLE_ON: &str = "Score display shown";
pub const HUD_TOGGLE_CAPTION: &str = "Show or hide your Heat and Entropy score during play.";

const SMALL_TEXT_SIZE: u16 = 80;

pub fn number_tag(flag_name: &str) -> Res<String> {
    let n: u16 = u16::try_from(flag_name.len()).map_err(|_| E::Format("heat ui: flag name is too long for number tag"))?;
    let mut b: Vec<u8> = Vec::with_capacity(flag_name.len() + 5);
    b.extend_from_slice(&n.to_le_bytes());
    b.extend_from_slice(flag_name.as_bytes());
    b.extend_from_slice(&[0xff, 0xff, 0x00]);
    let hex: String = b.iter().map(|v| format!("{v:02x}")).collect();
    Ok(format!("{{2.1:{hex}}}"))
}

pub fn small_text_prefix() -> &'static str {
    "{0.2:5000}"
}

pub fn heat_summary_line(heat: u32, entropy: u32, count_tag: &str) -> String {
    let hud: String = format_hud_line(heat, entropy);
    if count_tag.is_empty() {
        hud
    } else {
        format!("{hud}  Game Overs: {count_tag}")
    }
}

fn small_args(be: bool) -> Vec<u8> {
    if be {
        SMALL_TEXT_SIZE.to_be_bytes()
    } else {
        SMALL_TEXT_SIZE.to_le_bytes()
    }
    .to_vec()
}

fn append_small(raw: &[u8], label: &str, before: &str, markup: &str) -> Res<Vec<u8>> {
    let mut m: Msbt = msbt::parse(raw)?;
    let mut v: Vec<u8> = m.raw(label).ok_or_else(|| E::Msg(format!("heat ui: missing label {label}")))?.to_vec();
    let mut tail: Vec<Tok> = Vec::new();
    if !before.is_empty() {
        tail.push(Tok::Text(before.to_string()));
    }
    tail.push(Tok::Code { grp: 0, kind: 2, args: small_args(m.be) });
    tail.extend(msbt::from_markup(markup)?);
    v.extend(m.encode(&tail)?);
    m.set_raw(label, v)?;
    m.write()
}

pub fn edit_guide_back(raw: &[u8], hud_line: &str) -> Res<Vec<u8>> {
    append_small(raw, GUIDE_BACK, "", &format!("  {hud_line}"))
}

pub fn edit_game_over(raw: &[u8], summary: &str) -> Res<Vec<u8>> {
    append_small(raw, GAME_OVER_TITLE, "\n", summary)
}

pub fn edit_staff_roll_end(raw: &[u8], summary: &str) -> Res<Vec<u8>> {
    append_small(raw, STAFF_ROLL_SUBTITLE, "\n", summary)
}

pub fn edit_system_option(raw: &[u8]) -> Res<Vec<u8>> {
    let mut m: Msbt = msbt::parse(raw)?;
    m.set_markup(ZELDA_NOTE_TITLE, HUD_TOGGLE_TITLE)?;
    m.set_markup(ZELDA_NOTE_OFF, HUD_TOGGLE_OFF)?;
    m.set_markup(ZELDA_NOTE_ON, HUD_TOGGLE_ON)?;
    m.set_markup(ZELDA_NOTE_CAPTION, HUD_TOGGLE_CAPTION)?;
    m.write()
}

fn edit_member(es: &mut Vec<Entry>, name: &str, f: impl FnOnce(&[u8]) -> Res<Vec<u8>>) -> Res<()> {
    let data: Vec<u8> = sarc::get(es, name).ok_or_else(|| E::Msg(format!("heat ui: {name} missing from language archive")))?.data.clone();
    let updated: Vec<u8> = f(&data)?;
    if !sarc::set(es, name, updated) {
        return Err(E::Msg(format!("heat ui: failed to update {name} in language archive")));
    }
    Ok(())
}

pub fn edit_guide_back_in_sarc(raw: &[u8], hud_line: &str) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    for path in OVERLAY_FILES {
        edit_member(&mut es, path, |b| edit_guide_back(b, hud_line))?;
    }
    sarc::write(&es)
}

pub fn edit_game_over_in_sarc(raw: &[u8], summary: &str) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    edit_member(&mut es, GAME_OVER_FILE, |b| edit_game_over(b, summary))?;
    sarc::write(&es)
}

pub fn edit_staff_roll_end_in_sarc(raw: &[u8], summary: &str) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    edit_member(&mut es, STAFF_ROLL_END_FILE, |b| edit_staff_roll_end(b, summary))?;
    sarc::write(&es)
}

pub fn edit_system_option_in_sarc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    edit_member(&mut es, SYSTEM_OPTION_FILE, edit_system_option)?;
    sarc::write(&es)
}

pub fn edit_language_sarc(raw: &[u8], heat: u32, entropy: u32, with_hud_toggle: bool) -> Res<Vec<u8>> {
    let hud: String = format_hud_line(heat, entropy);
    let count_tag: String = number_tag(GAME_OVER_COUNT)?;
    let summary: String = heat_summary_line(heat, entropy, &count_tag);
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    for path in OVERLAY_FILES {
        edit_member(&mut es, path, |b| edit_guide_back(b, &hud))?;
    }
    edit_member(&mut es, GAME_OVER_FILE, |b| edit_game_over(b, &summary))?;
    edit_member(&mut es, STAFF_ROLL_END_FILE, |b| edit_staff_roll_end(b, &summary))?;
    if with_hud_toggle {
        edit_member(&mut es, SYSTEM_OPTION_FILE, edit_system_option)?;
    }
    sarc::write(&es)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::languages;
    use crate::msbt::{label_group, Label, Sec};
    use crate::romfs::Romfs;
    use std::path::PathBuf as PB;

    fn sample_msbt(pairs: &[(&str, &str)], be: bool) -> Vec<u8> {
        let groups: usize = 3;
        let mut g: Vec<Vec<Label>> = vec![Vec::new(); groups];
        let mut t: Vec<Vec<u8>> = Vec::with_capacity(pairs.len());
        for (i, (name, text)) in pairs.iter().enumerate() {
            g[label_group(name, groups)].push(Label { name: (*name).to_string(), idx: i as u32 });
            let toks: Vec<Tok> = msbt::from_markup(text).unwrap();
            t.push(msbt::encode(&toks, be).unwrap());
        }
        let m: Msbt = Msbt {
            be,
            unk_a: [0, 0],
            enc: 0,
            ver: 3,
            unk_b: [0, 0],
            pad: [0; 10],
            secs: vec![Sec::Lbl(g), Sec::Txt(t)],
        };
        m.write().unwrap()
    }

    fn markup_of(raw: &[u8], label: &str) -> String {
        let m: Msbt = msbt::parse(raw).unwrap();
        msbt::to_markup(&m.text(label).unwrap())
    }

    #[test]
    fn number_tag_and_small_text_prefix_match_msbt_encoding() {
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        assert!(tag.starts_with("{2.1:") && tag.ends_with("ffff00}"));
        let toks: Vec<Tok> = msbt::from_markup(&tag).unwrap();
        assert_eq!(toks.len(), 1);
        match &toks[0] {
            Tok::Code { grp, kind, args } => {
                assert_eq!((*grp, *kind), (2, 1));
                let n: usize = u16::from_le_bytes([args[0], args[1]]) as usize;
                assert_eq!(n, GAME_OVER_COUNT.len());
                assert_eq!(&args[2..2 + n], GAME_OVER_COUNT.as_bytes());
                assert_eq!(&args[2 + n..], &[0xff, 0xff, 0x00]);
            }
            other => panic!("unexpected token {other:?}"),
        }

        assert_eq!(small_text_prefix(), "{0.2:5000}");
        let pfx: Vec<Tok> = msbt::from_markup(small_text_prefix()).unwrap();
        assert_eq!(pfx, vec![Tok::Code { grp: 0, kind: 2, args: SMALL_TEXT_SIZE.to_le_bytes().to_vec() }]);
    }

    #[test]
    fn hud_and_summary_lines_omit_heat_only_when_zero() {
        assert_eq!(format_hud_line(0, 49), "Entropy 49");
        assert_eq!(format_hud_line(16, 49), "Heat 16  Entropy 49");

        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        assert_eq!(heat_summary_line(0, 49, &tag), format!("Entropy 49  Game Overs: {tag}"));
        assert_eq!(heat_summary_line(16, 49, &tag), format!("Heat 16  Entropy 49  Game Overs: {tag}"));
        assert_eq!(heat_summary_line(16, 49, ""), "Heat 16  Entropy 49");
    }

    #[test]
    fn guide_back_game_over_staff_roll_and_system_option_edit_synthetic_msbts() {
        let back_in: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "{0.0:01000600e38282e381a9}戻る")], false);
        let back_out: Vec<u8> = edit_guide_back(&back_in, "Entropy 49").unwrap();
        assert_eq!(markup_of(&back_out, GUIDE_BACK), "{0.0:01000600e38282e381a9}戻る{0.2:5000}  Entropy 49");

        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        let sum: String = heat_summary_line(16, 49, &tag);
        let go_in: Vec<u8> = sample_msbt(&[(GAME_OVER_TITLE, "Game Over")], false);
        let go_out: Vec<u8> = edit_game_over(&go_in, &sum).unwrap();
        assert_eq!(markup_of(&go_out, GAME_OVER_TITLE), format!("Game Over\n{{0.2:5000}}{sum}"));

        let sr_in: Vec<u8> = sample_msbt(&[(STAFF_ROLL_SUBTITLE, "Ocarina of Time")], false);
        let sr_out: Vec<u8> = edit_staff_roll_end(&sr_in, &sum).unwrap();
        assert_eq!(markup_of(&sr_out, STAFF_ROLL_SUBTITLE), format!("Ocarina of Time\n{{0.2:5000}}{sum}"));

        let sys_in: Vec<u8> = sample_msbt(
            &[
                (ZELDA_NOTE_TITLE, "Zelda Notes"),
                (ZELDA_NOTE_OFF, "ZELDA NOTES disabled"),
                (ZELDA_NOTE_ON, "ZELDA NOTES enabled"),
                (ZELDA_NOTE_CAPTION, "Enable or disable {1.4:2d} ZELDA NOTES."),
            ],
            false,
        );
        let sys_out: Vec<u8> = edit_system_option(&sys_in).unwrap();
        assert_eq!(markup_of(&sys_out, ZELDA_NOTE_TITLE), HUD_TOGGLE_TITLE);
        assert_eq!(markup_of(&sys_out, ZELDA_NOTE_OFF), HUD_TOGGLE_OFF);
        assert_eq!(markup_of(&sys_out, ZELDA_NOTE_ON), HUD_TOGGLE_ON);
        assert_eq!(markup_of(&sys_out, ZELDA_NOTE_CAPTION), HUD_TOGGLE_CAPTION);

        assert!(edit_guide_back(&go_in, "Heat 16").is_err());
    }

    #[test]
    fn sarc_helpers_update_only_target_msbts_and_preserve_siblings() {
        let back_a: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "Back")], false);
        let back_b: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "Back")], false);
        let go: Vec<u8> = sample_msbt(&[(GAME_OVER_TITLE, "Game Over")], false);
        let sr: Vec<u8> = sample_msbt(&[(STAFF_ROLL_SUBTITLE, "Ocarina of Time")], false);
        let sys: Vec<u8> = sample_msbt(
            &[
                (ZELDA_NOTE_TITLE, "Zelda Notes"),
                (ZELDA_NOTE_OFF, "ZELDA NOTES disabled"),
                (ZELDA_NOTE_ON, "ZELDA NOTES enabled"),
                (ZELDA_NOTE_CAPTION, "Enable or disable {1.4:2d} ZELDA NOTES."),
            ],
            false,
        );
        let other: Vec<u8> = b"unchanged".to_vec();
        let archive: Vec<u8> = sarc::write(&[
            Entry { name: OVERLAY_FILES[0].to_string(), data: back_a },
            Entry { name: OVERLAY_FILES[1].to_string(), data: back_b },
            Entry { name: GAME_OVER_FILE.to_string(), data: go },
            Entry { name: STAFF_ROLL_END_FILE.to_string(), data: sr },
            Entry { name: SYSTEM_OPTION_FILE.to_string(), data: sys },
            Entry { name: "LayoutMsg/Other_00.msbt".to_string(), data: other.clone() },
        ])
        .unwrap();

        let edited_no_toggle: Vec<u8> = edit_language_sarc(&archive, 0, 49, false).unwrap();
        let es_no_toggle: Vec<Entry> = sarc::parse(&edited_no_toggle).unwrap();
        assert_eq!(markup_of(&sarc::get(&es_no_toggle, SYSTEM_OPTION_FILE).unwrap().data, ZELDA_NOTE_TITLE), "Zelda Notes");

        let edited: Vec<u8> = edit_language_sarc(&archive, 0, 49, true).unwrap();
        let es: Vec<Entry> = sarc::parse(&edited).unwrap();
        assert_eq!(sarc::get(&es, "LayoutMsg/Other_00.msbt").unwrap().data, other);
        for path in OVERLAY_FILES {
            assert_eq!(markup_of(&sarc::get(&es, path).unwrap().data, GUIDE_BACK), "Back{0.2:5000}  Entropy 49");
        }
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        assert_eq!(
            markup_of(&sarc::get(&es, GAME_OVER_FILE).unwrap().data, GAME_OVER_TITLE),
            format!("Game Over\n{{0.2:5000}}Entropy 49  Game Overs: {tag}")
        );
        assert_eq!(
            markup_of(&sarc::get(&es, STAFF_ROLL_END_FILE).unwrap().data, STAFF_ROLL_SUBTITLE),
            format!("Ocarina of Time\n{{0.2:5000}}Entropy 49  Game Overs: {tag}")
        );
        assert_eq!(markup_of(&sarc::get(&es, SYSTEM_OPTION_FILE).unwrap().data, ZELDA_NOTE_TITLE), HUD_TOGGLE_TITLE);
    }

    #[test]
    fn real_romfs_every_language_edits_guide_back_game_over_staff_roll_and_system_option() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let langs: Vec<String> = languages(&rf).unwrap();
        assert!(!langs.is_empty());
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        for lang in langs {
            let raw: Vec<u8> = rf.read_zs(&lang).unwrap();
            let before: Vec<Entry> = sarc::parse(&raw).unwrap();
            let edited: Vec<u8> = edit_language_sarc(&raw, 16, 49, true).unwrap();
            let after: Vec<Entry> = sarc::parse(&edited).unwrap();
            assert_eq!(before.len(), after.len(), "{lang}");
            for path in OVERLAY_FILES {
                let was: String = markup_of(&sarc::get(&before, path).unwrap().data, GUIDE_BACK);
                let now: String = markup_of(&sarc::get(&after, path).unwrap().data, GUIDE_BACK);
                assert_eq!(now, format!("{was}{{0.2:5000}}  Heat 16  Entropy 49"), "{lang} {path}");
            }
            let go_was: String = markup_of(&sarc::get(&before, GAME_OVER_FILE).unwrap().data, GAME_OVER_TITLE);
            let go_now: String = markup_of(&sarc::get(&after, GAME_OVER_FILE).unwrap().data, GAME_OVER_TITLE);
            assert_eq!(go_now, format!("{go_was}\n{{0.2:5000}}Heat 16  Entropy 49  Game Overs: {tag}"), "{lang}");

            let sr_was: String = markup_of(&sarc::get(&before, STAFF_ROLL_END_FILE).unwrap().data, STAFF_ROLL_SUBTITLE);
            let sr_now: String = markup_of(&sarc::get(&after, STAFF_ROLL_END_FILE).unwrap().data, STAFF_ROLL_SUBTITLE);
            assert_eq!(sr_now, format!("{sr_was}\n{{0.2:5000}}Heat 16  Entropy 49  Game Overs: {tag}"), "{lang}");

            let sys_now: &[u8] = &sarc::get(&after, SYSTEM_OPTION_FILE).unwrap().data;
            assert_eq!(markup_of(sys_now, ZELDA_NOTE_TITLE), HUD_TOGGLE_TITLE, "{lang}");
            assert_eq!(markup_of(sys_now, ZELDA_NOTE_OFF), HUD_TOGGLE_OFF, "{lang}");
            assert_eq!(markup_of(sys_now, ZELDA_NOTE_ON), HUD_TOGGLE_ON, "{lang}");
            assert_eq!(markup_of(sys_now, ZELDA_NOTE_CAPTION), HUD_TOGGLE_CAPTION, "{lang}");
        }
    }
}
