use crate::error::{Error as E, Res};
use crate::heat::hud::{NAME_PANE, NUM_PANE, TOTAL_PANE};
use crate::heat::state::GAME_OVER_COUNT;
use crate::msbt::{self, Msbt, Tok};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub use crate::heat::score::format_hud_line;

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
pub const LAYOUT_FILES: [&str; 4] = [PLAYER_STATUS_FILE, MENU_OVERLAY_FILE, GAME_OVER_FILE, STAFF_ROLL_END_FILE];

pub fn number_tag(flag_name: &str) -> Res<String> {
    let n: u16 = u16::try_from(flag_name.len()).map_err(|_| E::Format("heat ui: flag name is too long for number tag"))?;
    let mut b: Vec<u8> = Vec::with_capacity(flag_name.len() + 5);
    b.extend_from_slice(&n.to_le_bytes());
    b.extend_from_slice(flag_name.as_bytes());
    b.extend_from_slice(&[0xff, 0xff, 0x00]);
    let hex: String = b.iter().map(|v| format!("{v:02x}")).collect();
    Ok(format!("{{2.1:{hex}}}"))
}

pub fn add_labels(raw: &[u8], pairs: &[(&str, &str)]) -> Res<Vec<u8>> {
    let mut m: Msbt = msbt::parse(raw)?;
    for (label, markup) in pairs {
        if m.find(label).is_some() {
            return Err(E::Msg(format!("heat ui: label {label} already exists")));
        }
        let toks: Vec<Tok> = msbt::from_markup(markup)?;
        let encoded: Vec<u8> = m.encode(&toks)?;
        m.add_raw(label, encoded)?;
    }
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

pub fn edit_language_sarc(raw: &[u8], heat: u32, entropy: u32) -> Res<Vec<u8>> {
    let count_tag: String = number_tag(GAME_OVER_COUNT)?;
    let entropy_s: String = entropy.to_string();
    let heat_s: String = heat.to_string();
    let pairs: [(&str, &str); 3] = [(NUM_PANE.0, entropy_s.as_str()), (TOTAL_PANE.0, heat_s.as_str()), (NAME_PANE.0, count_tag.as_str())];
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    for path in LAYOUT_FILES {
        edit_member(&mut es, path, |b| add_labels(b, &pairs))?;
    }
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

    fn raw_of(raw: &[u8], label: &str) -> Vec<u8> {
        msbt::parse(raw).unwrap().raw(label).unwrap().to_vec()
    }

    fn names_of(raw: &[u8]) -> Vec<String> {
        msbt::parse(raw).unwrap().names().into_iter().map(|(n, _)| n.to_string()).collect()
    }

    #[test]
    fn number_tag_matches_msbt_encoding() {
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
        assert_eq!(format_hud_line(16, 49), "Entropy: 49  Heat: 16");
    }

    #[test]
    fn add_labels_appends_new_labels_and_keeps_existing_ones() {
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        let src: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "{0.0:01000600e38282e381a9}戻る"), (MENU_OVERLAY_BTN_R, "R")], false);
        let out: Vec<u8> = add_labels(&src, &[("T_Num_00", "49"), ("T_Name_00", tag.as_str())]).unwrap();
        assert_eq!(raw_of(&out, GUIDE_BACK), raw_of(&src, GUIDE_BACK));
        assert_eq!(raw_of(&out, MENU_OVERLAY_BTN_R), raw_of(&src, MENU_OVERLAY_BTN_R));
        assert_eq!(markup_of(&out, "T_Num_00"), "49");
        assert_eq!(markup_of(&out, "T_Name_00"), tag);
        let m: Msbt = msbt::parse(&out).unwrap();
        assert_eq!(m.find(GUIDE_BACK), Some(0));
        assert_eq!(m.find(MENU_OVERLAY_BTN_R), Some(1));
        assert_eq!(m.find("T_Num_00"), Some(2));
        assert_eq!(m.find("T_Name_00"), Some(3));

        let be_src: Vec<u8> = sample_msbt(&[(PLAYER_STATUS_SHORTCUT, "Button")], true);
        let be_out: Vec<u8> = add_labels(&be_src, &[("T_Total_00", "16")]).unwrap();
        assert_eq!(markup_of(&be_out, "T_Total_00"), "16");
        assert_eq!(raw_of(&be_out, PLAYER_STATUS_SHORTCUT), raw_of(&be_src, PLAYER_STATUS_SHORTCUT));

        assert!(add_labels(&src, &[(MENU_OVERLAY_BTN_R, "x")]).is_err());
        assert!(add_labels(&out, &[("T_Num_00", "1")]).is_err());
        assert!(add_labels(&src, &[("T_Num_00", "1"), ("T_Num_00", "2")]).is_err());
        assert_eq!(add_labels(&src, &[]).unwrap(), src);
    }

    #[test]
    fn edit_language_sarc_adds_counters_to_all_four_layouts_and_preserves_siblings() {
        let ps: Vec<u8> = sample_msbt(&[(PLAYER_STATUS_SHORTCUT, "Button")], false);
        let mo: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "Back"), (MENU_OVERLAY_BTN_R, "R")], false);
        let so: Vec<u8> = sample_msbt(&[(GUIDE_BACK, "Back")], false);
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
        let input: Vec<Entry> = vec![
            Entry { name: PLAYER_STATUS_FILE.to_string(), data: ps },
            Entry { name: MENU_OVERLAY_FILE.to_string(), data: mo },
            Entry { name: "LayoutMsg/SystemOverlay_00.msbt".to_string(), data: so.clone() },
            Entry { name: GAME_OVER_FILE.to_string(), data: go },
            Entry { name: STAFF_ROLL_END_FILE.to_string(), data: sr },
            Entry { name: "LayoutMsg/Other_00.msbt".to_string(), data: other.clone() },
        ];
        let archive: Vec<u8> = sarc::write(&input).unwrap();

        let edited: Vec<u8> = edit_language_sarc(&archive, 16, 49).unwrap();
        let es: Vec<Entry> = sarc::parse(&edited).unwrap();
        assert_eq!(sarc::get(&es, "LayoutMsg/Other_00.msbt").unwrap().data, other);
        assert_eq!(sarc::get(&es, "LayoutMsg/SystemOverlay_00.msbt").unwrap().data, so);
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        for path in LAYOUT_FILES {
            let was: &[u8] = &sarc::get(&input, path).unwrap().data;
            let now: &[u8] = &sarc::get(&es, path).unwrap().data;
            for name in names_of(was) {
                assert_eq!(raw_of(now, &name), raw_of(was, &name), "{path} {name}");
            }
            assert_eq!(markup_of(now, NUM_PANE.0), "49", "{path}");
            assert_eq!(markup_of(now, TOTAL_PANE.0), "16", "{path}");
            assert_eq!(markup_of(now, NAME_PANE.0), tag, "{path}");
            assert_eq!(names_of(now).len(), names_of(was).len() + 3, "{path}");
        }
        assert!(edit_language_sarc(&edited, 16, 49).is_err());
    }

    #[test]
    fn real_romfs_every_language_adds_counters_and_keeps_every_vanilla_label() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let langs: Vec<String> = languages(&rf).unwrap();
        assert!(!langs.is_empty());
        let rst: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        let tag: String = number_tag(GAME_OVER_COUNT).unwrap();
        let watched: [(&str, &[&str]); 4] = [
            (PLAYER_STATUS_FILE, &[PLAYER_STATUS_SHORTCUT]),
            (MENU_OVERLAY_FILE, &[MENU_OVERLAY_BTN_R, GUIDE_BACK]),
            (GAME_OVER_FILE, &[GAME_OVER_TITLE, GAME_OVER_CAPTIONS[0], GAME_OVER_CAPTIONS[1]]),
            (STAFF_ROLL_END_FILE, &[STAFF_ROLL_THE_END]),
        ];
        for lang in langs {
            assert!(rst.get(&lang).is_some(), "{lang} has no ResourceSizeTable entry");
            let raw: Vec<u8> = rf.read_zs(&lang).unwrap();
            let before: Vec<Entry> = sarc::parse(&raw).unwrap();
            let edited: Vec<u8> = edit_language_sarc(&raw, 16, 49).unwrap();
            let after: Vec<Entry> = sarc::parse(&edited).unwrap();
            assert_eq!(before.len(), after.len(), "{lang}");
            for (b, a) in before.iter().zip(&after) {
                assert_eq!(b.name, a.name, "{lang}");
                if !LAYOUT_FILES.contains(&b.name.as_str()) {
                    assert!(b.data == a.data, "{lang} {} changed", b.name);
                }
            }
            for (path, labels) in watched {
                let was: &[u8] = &sarc::get(&before, path).unwrap().data;
                let now: &[u8] = &sarc::get(&after, path).unwrap().data;
                for label in labels {
                    assert_eq!(raw_of(now, label), raw_of(was, label), "{lang} {path} {label}");
                }
                for name in names_of(was) {
                    assert_eq!(raw_of(now, &name), raw_of(was, &name), "{lang} {path} {name}");
                }
                assert_eq!(markup_of(now, NUM_PANE.0), "49", "{lang} {path}");
                assert_eq!(markup_of(now, TOTAL_PANE.0), "16", "{lang} {path}");
                assert_eq!(markup_of(now, NAME_PANE.0), tag, "{lang} {path}");
            }
        }
    }
}
