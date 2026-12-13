use crate::error::{Error as E, Res};
use crate::heat::state::GAME_OVER_COUNT;
use crate::msbt::{self, Msbt, Tok};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub use crate::heat::score::format_hud_line;

pub const OVERLAY_FILES: [&str; 2] = ["LayoutMsg/MenuOverlay_00.msbt", "LayoutMsg/SystemOverlay_00.msbt"];
pub const MENU_OVERLAY_FILE: &str = "LayoutMsg/MenuOverlay_00.msbt";
pub const MENU_OVERLAY_BTN_R: &str = "T_BtnR_00";
pub const PLAYER_STATUS_FILE: &str = "LayoutMsg/PlayerStatus_00.msbt";
pub const PLAYER_STATUS_SHORTCUT: &str = "T_ShortCut_00";
pub const GUIDE_BACK: &str = "Guide_Back";
pub const GAME_OVER_FILE: &str = "LayoutMsg/GameOver_00.msbt";
pub const GAME_OVER_TITLE: &str = "T_GameOver_00";
pub const GAME_OVER_CAPTIONS: [&str; 2] = ["0000", "0001"];
pub const STAFF_ROLL_END_FILE: &str = "LayoutMsg/StaffRollEnd_00.msbt";
pub const STAFF_ROLL_THE_END: &str = "T_TheEnd_00";

const SMALL_TEXT_SIZE: u16 = 80;
const END_TEXT_SIZE: u16 = 40;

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
        format!("{hud}  Deaths: {count_tag}")
    }
}

pub fn end_deaths_line(count_tag: &str) -> String {
    format!("Deaths: {count_tag}")
}

fn size_args(size: u16, be: bool) -> Vec<u8> {
    if be {
        size.to_be_bytes()
    } else {
        size.to_le_bytes()
    }
    .to_vec()
}

fn replace_label(raw: &[u8], label: &str, markup: &str) -> Res<Vec<u8>> {
    let mut m: Msbt = msbt::parse(raw)?;
    if m.raw(label).is_none() {
        return Err(E::Msg(format!("heat ui: missing label {label}")));
    }
    let toks: Vec<Tok> = msbt::from_markup(markup)?;
    let encoded: Vec<u8> = m.encode(&toks)?;
    m.set_raw(label, encoded)?;
    m.write()
}

fn append_small_many(raw: &[u8], labels: &[&str], before: &str, size: u16, markup: &str) -> Res<Vec<u8>> {
    let mut m: Msbt = msbt::parse(raw)?;
    let mut tail: Vec<Tok> = Vec::new();
    if !before.is_empty() {
        tail.push(Tok::Text(before.to_string()));
    }
    tail.push(Tok::Code { grp: 0, kind: 2, args: size_args(size, m.be) });
    tail.extend(msbt::from_markup(markup)?);
    let encoded: Vec<u8> = m.encode(&tail)?;
    for label in labels {
        let mut v: Vec<u8> = m.raw(label).ok_or_else(|| E::Msg(format!("heat ui: missing label {label}")))?.to_vec();
        v.extend_from_slice(&encoded);
        m.set_raw(label, v)?;
    }
    m.write()
}

pub fn edit_player_status(raw: &[u8], count_tag: &str) -> Res<Vec<u8>> {
    replace_label(raw, PLAYER_STATUS_SHORTCUT, count_tag)
}

pub fn edit_menu_overlay(raw: &[u8], count_tag: &str) -> Res<Vec<u8>> {
    replace_label(raw, MENU_OVERLAY_BTN_R, count_tag)
}

pub fn edit_guide_back(raw: &[u8], hud_line: &str) -> Res<Vec<u8>> {
    append_small_many(raw, &[GUIDE_BACK], "", SMALL_TEXT_SIZE, &format!("  {hud_line}"))
}

pub fn edit_game_over(raw: &[u8], summary: &str) -> Res<Vec<u8>> {
    append_small_many(raw, &GAME_OVER_CAPTIONS, "\n\n", SMALL_TEXT_SIZE, summary)
}

pub fn edit_staff_roll_end(raw: &[u8], summary: &str) -> Res<Vec<u8>> {
    append_small_many(raw, &[STAFF_ROLL_THE_END], "\n\n", END_TEXT_SIZE, summary)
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

pub fn edit_language_sarc(raw: &[u8], heat: u32, entropy: u32) -> Res<Vec<u8>> {
    let count_tag: String = number_tag(GAME_OVER_COUNT)?;
    let summary: String = heat_summary_line(heat, entropy, &count_tag);
    let end_line: String = end_deaths_line(&count_tag);
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    edit_member(&mut es, PLAYER_STATUS_FILE, |b| edit_player_status(b, &count_tag))?;
    edit_member(&mut es, MENU_OVERLAY_FILE, |b| edit_menu_overlay(b, &count_tag))?;
    edit_member(&mut es, GAME_OVER_FILE, |b| edit_game_over(b, &summary))?;
    edit_member(&mut es, STAFF_ROLL_END_FILE, |b| edit_staff_roll_end(b, &end_line))?;
    sarc::write(&es)
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, heat: u32, entropy: u32) -> Res<()> {
    for l in crate::hints::languages(rf)? {
        crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| edit_language_sarc(raw, heat, entropy))?;
    }
    Ok(())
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
    fn hud_and_summary_lines_always_include_entropy_and_heat() {
        assert_eq!(format_hud_line(0, 49), "Entropy: 49  Heat: 0");
        assert_eq!(format_hud_line(16, 49), "Entropy: 49  Heat: 16");

        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        assert_eq!(heat_summary_line(0, 49, &tag), format!("Entropy: 49  Heat: 0  Deaths: {tag}"));
        assert_eq!(heat_summary_line(16, 49, &tag), format!("Entropy: 49  Heat: 16  Deaths: {tag}"));
        assert_eq!(heat_summary_line(16, 49, ""), "Entropy: 49  Heat: 16");
        assert_eq!(end_deaths_line(&tag), format!("Deaths: {tag}"));
    }

    #[test]
    fn guide_back_game_over_and_staff_roll_edit_synthetic_msbts() {
        let back_in: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "{0.0:01000600e38282e381a9}戻る"), (MENU_OVERLAY_BTN_R, "R")], false);
        let back_out: Vec<u8> = edit_guide_back(&back_in, "Entropy 49").unwrap();
        assert_eq!(markup_of(&back_out, GUIDE_BACK), "{0.0:01000600e38282e381a9}戻る{0.2:5000}  Entropy 49");

        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        let mo_out: Vec<u8> = edit_menu_overlay(&back_in, &tag).unwrap();
        assert_eq!(markup_of(&mo_out, GUIDE_BACK), "{0.0:01000600e38282e381a9}戻る");
        assert_eq!(markup_of(&mo_out, MENU_OVERLAY_BTN_R), tag);

        let ps_in: Vec<u8> = sample_msbt(&[(PLAYER_STATUS_SHORTCUT, "{1.2:0000}ShortCut")], false);
        let ps_out: Vec<u8> = edit_player_status(&ps_in, &tag).unwrap();
        assert_eq!(markup_of(&ps_out, PLAYER_STATUS_SHORTCUT), tag);

        let sum: String = heat_summary_line(16, 49, &tag);
        let go_in: Vec<u8> = sample_msbt(
            &[
                (GAME_OVER_TITLE, "Game Over"),
                ("0000", "Continue from last save."),
                ("0001", "Quit game and return to the title screen."),
            ],
            false,
        );
        let go_out: Vec<u8> = edit_game_over(&go_in, &sum).unwrap();
        assert_eq!(markup_of(&go_out, GAME_OVER_TITLE), "Game Over");
        assert_eq!(markup_of(&go_out, "0000"), format!("Continue from last save.\n\n{{0.2:5000}}{sum}"));
        assert_eq!(
            markup_of(&go_out, "0001"),
            format!("Quit game and return to the title screen.\n\n{{0.2:5000}}{sum}")
        );

        let end_line: String = end_deaths_line(&tag);
        let sr_in: Vec<u8> = sample_msbt(&[(STAFF_ROLL_THE_END, "The End")], false);
        let sr_out: Vec<u8> = edit_staff_roll_end(&sr_in, &end_line).unwrap();
        assert_eq!(markup_of(&sr_out, STAFF_ROLL_THE_END), format!("The End\n\n{{0.2:2800}}{end_line}"));

        assert!(edit_guide_back(&sr_in, "Heat 16").is_err());
        assert!(edit_game_over(&sr_in, &sum).is_err());
        assert!(edit_player_status(&sr_in, &tag).is_err());
        assert!(edit_menu_overlay(&sr_in, &tag).is_err());
    }

    #[test]
    fn sarc_helpers_update_only_target_msbts_and_preserve_siblings() {
        let ps: Vec<u8> = sample_msbt(&[(PLAYER_STATUS_SHORTCUT, "Button")], false);
        let back_a: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "Back"), (MENU_OVERLAY_BTN_R, "R")], false);
        let back_b: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "Back")], false);
        let go: Vec<u8> = sample_msbt(
            &[
                (GAME_OVER_TITLE, "Game Over"),
                ("0000", "Continue from last save."),
                ("0001", "Quit game and return to the title screen."),
            ],
            false,
        );
        let sr: Vec<u8> = sample_msbt(&[(STAFF_ROLL_THE_END, "The End")], false);
        let other: Vec<u8> = b"unchanged".to_vec();
        let archive: Vec<u8> = sarc::write(&[
            Entry { name: PLAYER_STATUS_FILE.to_string(), data: ps },
            Entry { name: OVERLAY_FILES[0].to_string(), data: back_a },
            Entry { name: OVERLAY_FILES[1].to_string(), data: back_b },
            Entry { name: GAME_OVER_FILE.to_string(), data: go },
            Entry { name: STAFF_ROLL_END_FILE.to_string(), data: sr },
            Entry { name: "LayoutMsg/Other_00.msbt".to_string(), data: other.clone() },
        ])
        .unwrap();

        let edited: Vec<u8> = edit_language_sarc(&archive, 0, 49).unwrap();
        let es: Vec<Entry> = sarc::parse(&edited).unwrap();
        assert_eq!(sarc::get(&es, "LayoutMsg/Other_00.msbt").unwrap().data, other);
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        assert_eq!(markup_of(&sarc::get(&es, PLAYER_STATUS_FILE).unwrap().data, PLAYER_STATUS_SHORTCUT), tag);
        for path in OVERLAY_FILES {
            assert_eq!(markup_of(&sarc::get(&es, path).unwrap().data, GUIDE_BACK), "Back");
        }
        assert_eq!(markup_of(&sarc::get(&es, MENU_OVERLAY_FILE).unwrap().data, MENU_OVERLAY_BTN_R), tag);
        let go_data: &[u8] = &sarc::get(&es, GAME_OVER_FILE).unwrap().data;
        assert_eq!(markup_of(go_data, GAME_OVER_TITLE), "Game Over");
        assert_eq!(
            markup_of(go_data, "0000"),
            format!("Continue from last save.\n\n{{0.2:5000}}Entropy: 49  Heat: 0  Deaths: {tag}")
        );
        assert_eq!(
            markup_of(go_data, "0001"),
            format!("Quit game and return to the title screen.\n\n{{0.2:5000}}Entropy: 49  Heat: 0  Deaths: {tag}")
        );
        assert_eq!(
            markup_of(&sarc::get(&es, STAFF_ROLL_END_FILE).unwrap().data, STAFF_ROLL_THE_END),
            format!("The End\n\n{{0.2:2800}}Deaths: {tag}")
        );
    }

    #[test]
    fn real_romfs_every_language_edits_all_heat_screens_and_keeps_guide_back_vanilla() {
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
            let edited: Vec<u8> = edit_language_sarc(&raw, 16, 49).unwrap();
            let after: Vec<Entry> = sarc::parse(&edited).unwrap();
            assert_eq!(before.len(), after.len(), "{lang}");

            assert_eq!(
                markup_of(&sarc::get(&after, PLAYER_STATUS_FILE).unwrap().data, PLAYER_STATUS_SHORTCUT),
                tag,
                "{lang}"
            );
            let mo_before: &[u8] = &sarc::get(&before, MENU_OVERLAY_FILE).unwrap().data;
            let mo_after: &[u8] = &sarc::get(&after, MENU_OVERLAY_FILE).unwrap().data;
            assert_eq!(markup_of(mo_after, GUIDE_BACK), markup_of(mo_before, GUIDE_BACK), "{lang}");
            assert_eq!(markup_of(mo_after, MENU_OVERLAY_BTN_R), tag, "{lang}");
            assert_eq!(
                sarc::get(&after, OVERLAY_FILES[1]).unwrap().data,
                sarc::get(&before, OVERLAY_FILES[1]).unwrap().data,
                "{lang}"
            );

            let go_before: &[u8] = &sarc::get(&before, GAME_OVER_FILE).unwrap().data;
            let go_after: &[u8] = &sarc::get(&after, GAME_OVER_FILE).unwrap().data;
            assert_eq!(markup_of(go_after, GAME_OVER_TITLE), markup_of(go_before, GAME_OVER_TITLE), "{lang}");
            for cap in GAME_OVER_CAPTIONS {
                let cap_was: String = markup_of(go_before, cap);
                let cap_now: String = markup_of(go_after, cap);
                assert_eq!(cap_now, format!("{cap_was}\n\n{{0.2:5000}}Entropy: 49  Heat: 16  Deaths: {tag}"), "{lang} {cap}");
            }

            let sr_was: String = markup_of(&sarc::get(&before, STAFF_ROLL_END_FILE).unwrap().data, STAFF_ROLL_THE_END);
            let sr_now: String = markup_of(&sarc::get(&after, STAFF_ROLL_END_FILE).unwrap().data, STAFF_ROLL_THE_END);
            assert_eq!(sr_now, format!("{sr_was}\n\n{{0.2:2800}}Deaths: {tag}"), "{lang}");
        }
    }
}
