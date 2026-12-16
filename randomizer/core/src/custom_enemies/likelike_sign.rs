use crate::byml::{Byml, Node};
use crate::custom_enemies::likelike_storage::banc;
use crate::difficulty::ambush::{actor, euler, fresh};
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt, Tok};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const SIGN: &str = "Obj_SignBoard_A_01";
pub const LABEL: &str = "OOTRR_ShieldStorage";
pub const FILE: &str = "EventFlowMsg/SignboardWood.msbt";
pub const SEED: &str = "ootrr storage sign";
pub const READ_FROM: f32 = 1.5;
pub const TURN: f32 = 2.094;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub map: &'static str,
    pub name: &'static str,
    pub at: [f32; 3],
    pub turn: f32,
}

pub const POSTS: [Post; 2] = [
    Post { map: "KokiriForest_Child", name: "child_meadow_sign", at: [80.98, 112.79, -7.16], turn: TURN },
    Post { map: "KokiriForest_Adult", name: "adult_meadow_sign", at: [80.98, 112.79, -7.16], turn: TURN },
];

pub const TEXTS: [(&str, &str); 16] = [
    ("CNzh", "无害的盾牌保管处"),
    ("EUde", "Harmlose Schildaufbewahrung"),
    ("EUen", "Harmless shield storage"),
    ("EUes", "Almacén de escudos inofensivo"),
    ("EUfr", "Consigne à boucliers inoffensive"),
    ("EUit", "Deposito scudi innocuo"),
    ("EUnl", "Onschuldige schildopslag"),
    ("EUpl", "Nieszkodliwy magazyn tarcz"),
    ("EUru", "Безобидный склад щитов"),
    ("JPja", "安全な盾あずかり所"),
    ("KRko", "무해한 방패 보관소"),
    ("TWzh", "無害的盾牌保管處"),
    ("USen", "Harmless shield storage"),
    ("USes", "Almacén de escudos inofensivo"),
    ("USfr", "Consigne à boucliers inoffensive"),
    ("USpt", "Armazém de escudos inofensivo"),
];

pub fn language_file(code: &str) -> String {
    format!("Mals/{code}.Product.110.sarc.zs")
}

pub fn code(path: &str) -> &str {
    let name: &str = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name)
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = TEXTS.iter().map(|(c, _)| language_file(c)).collect();
    for m in [POSTS[0].map, POSTS[1].map] {
        out.push(banc(m));
    }
    out
}

pub fn reader(p: &Post) -> [f32; 3] {
    let (s, c): (f32, f32) = p.turn.sin_cos();
    [p.at[0] + s * READ_FROM, p.at[1], p.at[2] + c * READ_FROM]
}

pub fn place(y: &mut Byml, p: &Post, raws: &[&[u8]]) -> Res<u64> {
    let id: u64 = fresh(raws, &format!("{SEED} {} {}", p.map, p.name));
    let mut m: Node = actor(SIGN, id, p.at, euler(0.0, p.turn));
    m.set("Name", Node::Str(LABEL.to_string()));
    let acts: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or(E::Format("storage sign: the map has no actor list"))?;
    acts.push(m);
    Ok(id)
}

pub fn add_label(raw: &[u8], lang: &str) -> Res<Vec<u8>> {
    let text: &str = TEXTS.iter().find(|(c, _)| *c == lang).map(|(_, t)| *t).ok_or_else(|| E::Msg(format!("storage sign: no text for {lang}")))?;
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let mut m: Msbt = msbt::parse(&sarc::get(&es, FILE).ok_or(E::Format("storage sign: the language archive has no SignboardWood"))?.data)?;
    m.put_tokens(LABEL, &[Tok::Text(text.to_string())])?;
    if !sarc::set(&mut es, FILE, m.write()?) {
        return Err(E::Format("storage sign: could not store SignboardWood"));
    }
    sarc::write(&es)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    for l in crate::hints::languages(rf)? {
        let lang: String = code(&l).to_string();
        if !TEXTS.iter().any(|(c, _)| *c == lang) {
            continue;
        }
        outs.push(crate::qol::edit_zs(rf, have, &l, |raw| add_label(raw, &lang))?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom_enemies::likelike_storage::SPOTS;
    use std::path::PathBuf as PB;

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack/Actor").is_dir() { Some(p) } else { None }
    }

    fn text_of(raw: &[u8], label: &str) -> Option<String> {
        let es: Vec<Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, FILE).unwrap().data).unwrap();
        m.find(label)?;
        Some(m.text(label).unwrap().iter().filter_map(|k| if let Tok::Text(s) = k { Some(s.as_str()) } else { None }).collect())
    }

    fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
        (a[0] - b[0]).hypot(a[2] - b[2])
    }

    #[test]
    fn the_english_text_is_the_one_asked_for_and_every_language_has_one() {
        let en: &str = TEXTS.iter().find(|(c, _)| *c == "USen").unwrap().1;
        assert_eq!(en, "Harmless shield storage");
        assert_eq!(TEXTS.iter().find(|(c, _)| *c == "EUen").unwrap().1, en);
        let mut codes: Vec<&str> = TEXTS.iter().map(|(c, _)| *c).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), 16);
        for (c, t) in TEXTS {
            assert!(!t.is_empty() && !t.contains(';') && t.chars().count() < 40, "{c}");
        }
        assert_eq!(code("Mals/USen.Product.110.sarc.zs"), "USen");
        assert_eq!(sources().len(), 18);
    }

    #[test]
    fn a_post_adds_one_sign_named_by_the_label_and_nothing_else() {
        let mut y: Byml = Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(vec![]))]), version: 7, big: false };
        place(&mut y, &POSTS[0], &[]).unwrap();
        let acts: &[Node] = y.root.get("Actors").unwrap().as_arr().unwrap();
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].get("Gyaml").and_then(|v| v.as_str()), Some(SIGN));
        assert_eq!(acts[0].get("Name").and_then(|v| v.as_str()), Some(LABEL));
        assert!(acts[0].get("Dynamic").is_none() && acts[0].get("Scale").is_none());
        assert_ne!(place(&mut y, &POSTS[1], &[]).unwrap(), 0);
    }

    #[test]
    fn each_sign_is_about_three_units_from_the_middle_one_and_a_reader_stands_outside_every_bite() {
        for p in POSTS.iter() {
            let middle: &crate::custom_enemies::likelike_storage::Spot = SPOTS.iter().find(|s| s.map == p.map && s.at[0] == 78.38).unwrap();
            let d: f32 = dist(p.at, middle.at);
            assert!((2.5..=3.5).contains(&d), "{} is {d} from the middle one", p.name);
            let r: [f32; 3] = reader(p);
            for s in SPOTS.iter().filter(|s| s.map == p.map) {
                assert!(dist(r, s.at) > 4.0, "a reader at {} stands {} from {}", p.name, dist(r, s.at), s.name);
                assert!(dist(p.at, s.at) > 2.5, "{} is on {}", p.name, s.name);
            }
        }
    }

    #[test]
    fn each_sign_and_its_reader_stand_on_the_floor_of_the_map() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        for p in POSTS.iter() {
            let g: crate::difficulty::ground::Ground = crate::difficulty::ground::load(&mut rf, p.map).unwrap().unwrap();
            let f: Option<(f32, u32)> = g.floor_near(p.at[0], p.at[1], p.at[2], 0.5, 0.5);
            assert!(f.is_some(), "{} is not on the floor of {}", p.name, p.map);
            assert!(g.clear(p.at) > 0.3, "{} is inside a wall of {}", p.name, p.map);
            let q: [f32; 3] = reader(p);
            let f: Option<(f32, u32)> = g.floor_near(q[0], q[1], q[2], 0.8, 0.8);
            assert!(f.is_some(), "the reader of {} is not on the floor of {}", p.name, p.map);
            assert!(g.clear(q) > 0.3, "the reader of {} is inside a wall of {}", p.name, p.map);
        }
    }

    #[test]
    fn the_sign_pack_is_already_placed_in_both_forest_maps() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        for p in POSTS.iter() {
            let y: Byml = Byml::parse(&rf.read_zs(&banc(p.map)).unwrap()).unwrap();
            let n: usize = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap().iter().filter(|a| a.get("Gyaml").and_then(|v| v.as_str()) == Some(SIGN)).count();
            assert!(n >= 1, "{}", p.map);
            let named: usize = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap().iter().filter(|a| a.get("Gyaml").and_then(|v| v.as_str()) == Some(SIGN) && a.get("Name").and_then(|v| v.as_str()) == Some(LABEL)).count();
            assert_eq!(named, 0, "{}", p.map);
        }
    }

    #[test]
    fn every_language_archive_gets_the_label_and_nothing_else_changes() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let langs: Vec<String> = crate::hints::languages(&rf).unwrap();
        assert_eq!(langs.len(), TEXTS.len());
        for l in langs {
            let lang: &str = code(&l);
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            assert_eq!(text_of(&raw, LABEL), None, "{lang}");
            let out: Vec<u8> = add_label(&raw, lang).unwrap();
            let want: &str = TEXTS.iter().find(|(c, _)| *c == lang).unwrap().1;
            assert_eq!(text_of(&out, LABEL).as_deref(), Some(want), "{lang}");
            let (a, b): (Vec<Entry>, Vec<Entry>) = (sarc::parse(&raw).unwrap(), sarc::parse(&out).unwrap());
            assert_eq!(a.len(), b.len(), "{lang}");
            for (x, y) in a.iter().zip(b.iter()) {
                if x.name != FILE {
                    assert_eq!(x.data, y.data, "{lang} {}", x.name);
                }
            }
            let (ma, mb): (Msbt, Msbt) = (msbt::parse(&sarc::get(&a, FILE).unwrap().data).unwrap(), msbt::parse(&sarc::get(&b, FILE).unwrap().data).unwrap());
            let names: Vec<String> = ma.names().into_iter().map(|(n, _)| n.to_string()).collect();
            assert_eq!(mb.names().len(), names.len() + 1, "{lang}");
            for n in &names {
                assert_eq!(ma.raw(n), mb.raw(n), "{lang} {n}");
            }
            assert_eq!(text_of(&add_label(&out, lang).unwrap(), LABEL).as_deref(), Some(want), "{lang}: a second pass keeps one label");
        }
    }

    #[test]
    fn the_label_and_the_other_edits_of_the_same_message_file_survive_in_either_order() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let raw: Vec<u8> = rf.read_zs(&language_file("USen")).unwrap();
        let other = |raw: &[u8]| -> Vec<u8> {
            let mut es: Vec<Entry> = sarc::parse(raw).unwrap();
            let mut m: Msbt = msbt::parse(&sarc::get(&es, FILE).unwrap().data).unwrap();
            for label in [crate::npc_hints::ALTAR_LABEL, crate::prize_text::data::MIDO_SIGN] {
                m.set_tokens(label, &[Tok::Text(format!("changed {label}"))]).unwrap();
            }
            assert!(sarc::set(&mut es, FILE, m.write().unwrap()));
            sarc::write(&es).unwrap()
        };
        let (one, two): (Vec<u8>, Vec<u8>) = (add_label(&other(&raw), "USen").unwrap(), other(&add_label(&raw, "USen").unwrap()));
        for out in [&one, &two] {
            assert_eq!(text_of(out, LABEL).as_deref(), Some("Harmless shield storage"));
            assert_eq!(text_of(out, crate::npc_hints::ALTAR_LABEL).unwrap(), format!("changed {}", crate::npc_hints::ALTAR_LABEL));
            assert_eq!(text_of(out, crate::prize_text::data::MIDO_SIGN).unwrap(), format!("changed {}", crate::prize_text::data::MIDO_SIGN));
        }
    }
}
