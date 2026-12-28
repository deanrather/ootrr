use std::collections::BTreeSet as BS;
use std::path::PathBuf as PB;

use crate::boss_shuffle::Pairing as Pg;
use crate::boss_souls::{said, Boss, BOSSES, DUNGEON_BOSSES};
use crate::dungeon_packs::{shop_text, Kind, Pack};
use crate::dungeon_text::{is_english, NAMES};
use crate::msbt::{self, Msbt};
use crate::romfs::Romfs;
use crate::sarc;

const DOORS: [&str; DUNGEON_BOSSES] = ["Deku Tree", "Dodongo's Cavern", "Jabu-Jabu's Belly", "Forest Temple", "Fire Temple", "Water Temple", "Shadow Temple", "Spirit Temple"];

fn turned(k: usize) -> Pg {
    Pg { to: std::array::from_fn(|d| (d + k) % DUNGEON_BOSSES) }
}

fn swapped() -> Pg {
    Pg { to: [1, 0, 2, 3, 4, 5, 6, 7] }
}

fn pairings() -> Vec<Pg> {
    let mut out: Vec<Pg> = (0..DUNGEON_BOSSES).map(turned).collect();
    out.push(swapped());
    out
}

fn door_of(p: &Pg, boss: usize) -> usize {
    (0..DUNGEON_BOSSES).find(|d| p.to[*d] == boss).unwrap()
}

fn judge(what: &str, text: &str, boss: usize, door: usize, plain: &str, lead: &str) -> Option<String> {
    let b: &Boss = &BOSSES[boss];
    let ok: bool = if door == boss {
        text == plain
    } else {
        (text.starts_with(&format!("{lead} {}.", b.name)) || text.starts_with(&format!("{lead} {}!", b.name)))
            && DOORS.iter().enumerate().all(|(n, d)| text.contains(d) == (n == door))
            && text.split_whitespace().count() <= 20
    };
    (!ok).then(|| format!("{what} {} behind door {door}: {text}", b.tag))
}

fn real() -> Option<Romfs> {
    let p: PB = ootrr_game::test_romfs::path();
    if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Romfs::open(&p).ok()
}

fn names_of(raw: &[u8]) -> Msbt {
    let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
    msbt::parse(&sarc::get(&es, NAMES).unwrap().data).unwrap()
}

fn read_text(m: &Msbt, label: &str) -> String {
    msbt::to_markup(&m.text(label).unwrap_or_else(|e| panic!("{label}: {e}")))
}

fn tags() -> BS<&'static str> {
    BOSSES[..DUNGEON_BOSSES].iter().map(|b| b.tag).collect()
}

fn souls() -> BS<Pack> {
    BOSSES[..DUNGEON_BOSSES].iter().map(|b| Pack { kind: Kind::Soul, dungeon: b.tag }).collect()
}

fn sink<F: Fn(&Msbt, &'static str) -> String>(raw_of: &dyn Fn(&mut Romfs, &str, &Pg) -> Vec<u8>, read: F, plain: &dyn Fn(&Boss) -> String, lead: &str, what: &str) {
    let Some(mut rf) = real() else { return };
    let mut bad: Vec<String> = Vec::new();
    let mut seen: usize = 0;
    for l in crate::hints::languages(&rf).unwrap() {
        for p in pairings() {
            let m: Msbt = names_of(&raw_of(&mut rf, &l, &p));
            for (i, b) in BOSSES[..DUNGEON_BOSSES].iter().enumerate() {
                seen += 1;
                bad.extend(judge(&format!("{l} {what}"), &read(&m, b.tag), i, door_of(&p, i), &plain(b), lead));
            }
        }
    }
    assert!(seen > 0);
    assert!(bad.is_empty(), "{} of {seen}: {bad:#?}", bad.len());
}

#[test]
fn feat_a_soul_text_names_the_dungeon_whose_door_leads_to_the_boss_for_all_64_pairs() {
    let mut bad: Vec<String> = Vec::new();
    for k in 0..DUNGEON_BOSSES {
        let p: Pg = turned(k);
        for (i, b) in BOSSES[..DUNGEON_BOSSES].iter().enumerate() {
            let t: String = said(b, Some(&p));
            bad.extend(judge("said", &t, i, door_of(&p, i), b.text, "You found the soul of"));
            assert_eq!(said(b, None), b.text);
            assert_eq!(said(b, Some(&Pg::vanilla())), b.text);
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    let all: BS<(usize, usize)> = (0..DUNGEON_BOSSES).flat_map(|k| (0..DUNGEON_BOSSES).map(move |i| (i, (i + DUNGEON_BOSSES - k) % DUNGEON_BOSSES))).collect();
    assert_eq!(all.len(), 64);
}

#[test]
fn feat_the_soul_table_and_the_door_table_list_the_bosses_in_one_order() {
    for (i, b) in BOSSES[..DUNGEON_BOSSES].iter().enumerate() {
        assert_eq!(crate::boss_shuffle::BOSSES[i].name, b.name);
        assert!(b.text.contains(crate::boss_souls::HOMES[i]), "{}", b.text);
    }
}

#[test]
fn feat_ganondorf_and_the_enemy_souls_keep_their_text_when_every_boss_moves() {
    let p: Pg = turned(3);
    assert_eq!(said(&BOSSES[DUNGEON_BOSSES], Some(&p)), BOSSES[DUNGEON_BOSSES].text);
    for b in crate::enemy_souls::souls::all() {
        assert_eq!(said(b, Some(&p)), b.text, "{}", b.tag);
    }
}

#[test]
fn bug_a_chest_or_gift_soul_text_names_the_home_dungeon_not_the_door() {
    sink(
        &|rf: &mut Romfs, l: &str, p: &Pg| crate::boss_souls::chest::text_file(&rf.read_zs(l).unwrap(), &tags(), Some(p)).unwrap(),
        |m: &Msbt, tag: &str| read_text(m, &format!("{}_GetMessage", crate::boss_souls::tbox::name(tag))),
        &|b: &Boss| b.text.to_string(),
        "You found the soul of",
        "chest text",
    );
}

#[test]
fn bug_a_soul_pack_text_names_the_home_dungeon_not_the_door() {
    sink(
        &|rf: &mut Romfs, l: &str, p: &Pg| crate::dungeon_packs::text_file(&rf.read_zs(l).unwrap(), &souls(), is_english(l), Some(p)).unwrap(),
        |m: &Msbt, tag: &'static str| read_text(m, &format!("{}_GetMessage", Pack { kind: Kind::Soul, dungeon: tag }.name())),
        &|b: &Boss| b.text.to_string(),
        "You found the soul of",
        "pack text",
    );
}

#[test]
fn bug_a_soul_shop_caption_names_the_home_dungeon_not_the_door() {
    sink(
        &|rf: &mut Romfs, l: &str, p: &Pg| crate::dungeon_packs::text_file(&rf.read_zs(l).unwrap(), &souls(), is_english(l), Some(p)).unwrap(),
        |m: &Msbt, tag: &'static str| read_text(m, &crate::shelf::text::caption(&Pack { kind: Kind::Soul, dungeon: tag }.name())),
        &|b: &Boss| shop_text(b.text),
        "The soul of",
        "shop caption",
    );
}

#[test]
fn feat_a_built_mod_with_every_boss_moved_names_the_door_of_each_soul_in_every_language() {
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    let r: PB = ootrr_game::test_romfs::path();
    if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
        return;
    }
    let d: Data = Data::load().unwrap();
    let mut s: Settings = crate::boss_souls::seeds::tests::plando_settings();
    s.set(crate::boss_shuffle::SETTING, Value::s(crate::boss_shuffle::FULL)).unwrap();
    let mut found: Option<(Generated, Pg)> = None;
    for n in 0..40 {
        let Ok(g) = generate_data(&d, &s, &format!("souls moved {n}"), &GenOpts { plando: crate::boss_souls::seeds::tests::plando_entries(), ..GenOpts::default() }) else { continue };
        let p: Pg = Pg::from_map(&g.seed_file.entrances).unwrap().unwrap();
        if p.to.iter().enumerate().all(|(i, t)| i != *t) {
            found = Some((g, p));
            break;
        }
    }
    let (g, p): (Generated, Pg) = found.expect("a seed text that moves every boss");
    let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/boss_souls_moved_mods");
    let _ = std::fs::remove_dir_all(&load);
    let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-souls-moved", crate::modpack::Host::Longshot).unwrap();
    let mut rf: Romfs = Romfs::open(&r).unwrap();
    let req: BS<&'static str> = crate::boss_souls::required_tags(&d, &g.seed_file);
    let mut bad: Vec<String> = Vec::new();
    let mut judged: usize = 0;
    for l in crate::hints::languages(&rf).unwrap() {
        let raw: Vec<u8> = rf.zs.decompress(&std::fs::read(b.root.join("romfs").join(&l)).unwrap()).unwrap();
        let m: Msbt = names_of(&raw);
        for (i, bs) in BOSSES[..DUNGEON_BOSSES].iter().enumerate() {
            let door: usize = door_of(&p, i);
            let want_plain: String = if req.contains(bs.tag) { crate::boss_souls::said_with(bs, None, true) } else { bs.text.to_string() };
            let chest: String = format!("{}_GetMessage", crate::boss_souls::tbox::name(bs.tag));
            let pack: String = Pack { kind: Kind::Soul, dungeon: bs.tag }.name();
            let mut here: usize = 0;
            if m.find(&chest).is_some() {
                bad.extend(judge(&format!("{l} chest text"), &read_text(&m, &chest), i, door, &want_plain, "You found the soul of"));
                here += 1;
            }
            let hung: Vec<String> = crate::dungeon_credit::gets::key_credits(&d, &g.seed_file).into_iter().filter(|c| c.pack == Some(Pack { kind: Kind::Soul, dungeon: bs.tag })).flat_map(|c| c.names).collect();
            for n in std::iter::once(&pack).chain(&hung) {
                if m.find(&format!("{n}_GetMessage")).is_some() {
                    bad.extend(judge(&format!("{l} pack text {n}"), &read_text(&m, &format!("{n}_GetMessage")), i, door, &want_plain, "You found the soul of"));
                    here += 1;
                }
            }
            if m.find(&crate::shelf::text::caption(&pack)).is_some() {
                bad.extend(judge(&format!("{l} shop caption"), &read_text(&m, &crate::shelf::text::caption(&pack)), i, door, &shop_text(bs.text), "The soul of"));
                here += 1;
            }
            if here == 0 {
                bad.push(format!("{l} {}: the build wrote no text for this soul", bs.tag));
            }
            judged += here;
        }
    }
    let _ = std::fs::remove_dir_all(&load);
    assert!(judged >= DUNGEON_BOSSES, "{judged}");
    assert!(bad.is_empty(), "{} of {judged}: {bad:#?}", bad.len());
}
