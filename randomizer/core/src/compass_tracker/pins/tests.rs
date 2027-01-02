use std::path::PathBuf as PB;

use super::table::{chest_ids, door_ids, floor_of, id_of, maps, room, rows, COLLECT_POOL, DOOR, DOOR_POOL, FLOOR, HEART, SIGN};
use super::*;
use crate::ainb::Ainb;
use crate::bool_exp::{row_hash, tok, OP_BOOL};
use crate::chest_slot::{member, LIST};
use crate::compass_tracker::logic::tests::{real, widest, Real};
use crate::settings::model::Value as V;
use crate::settings::Settings as St;
use crate::slice::edit::{build, Built};
use crate::slice::generate::generate;
use crate::tex::bntx::{self, Tex};

fn romfs() -> Option<Romfs> {
    let p: PB = ootrr_game::test_romfs::path();
    if !p.join("Pack/ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(Romfs::open(&p).unwrap())
}

pub(crate) fn full() -> Vec<(&'static str, V)> {
    let mut sets: Vec<(&str, V)> = widest();
    sets.push((crate::progressive_compasses::SETTING, V::s(crate::progressive_compasses::ENHANCED)));
    sets.push((crate::difficulty::RANDOMIZER, V::s("random")));
    sets.push((crate::enemy_souls::SETTING, V::Bool(true)));
    sets
}

fn table<'a>(y: &'a Byml, k: &str) -> &'a [Node] {
    y.root.get("Data").and_then(|d| d.get(k)).and_then(Node::as_arr).unwrap()
}

fn hashes(y: &Byml, k: &str) -> BS<u64> {
    table(y, k).iter().filter_map(row_hash).collect()
}

fn doors(y: &Byml) -> Vec<(&str, usize, &Node)> {
    maps(y).unwrap().iter().flat_map(|(k, m)| rows(m, FLOOR).iter().enumerate().flat_map(move |(i, f)| rows(f, DOOR).iter().map(move |r| (k.as_str(), i, r)))).collect()
}

fn is(r: &Node, k: &str) -> bool {
    r.get(k) == Some(&Node::Bool(true))
}

pub(crate) fn sound(map: &Byml, list: &Byml, vanilla: &Byml, whole: bool) -> (BM<String, usize>, BM<String, usize>) {
    let (bools, exps): (BS<u64>, &[Node]) = (hashes(list, "Bool"), table(list, "BoolExp"));
    let open: &Node = table(list, "Struct").iter().find(|s| row_hash(s) == Some(u64::from(hash_name(flags::DOOR_OPEN)))).unwrap();
    let was: BS<u64> = door_ids(vanilla).unwrap().into_iter().collect();
    let chests: BS<u64> = chest_ids(vanilla).unwrap();
    assert_eq!(chest_ids(map).unwrap(), chests);
    for (_, m) in maps(map).unwrap() {
        let n: usize = rows(m, FLOOR).iter().map(|f| rows(f, DOOR).len()).sum();
        assert!(n <= DOOR_POOL && rows(m, HEART).len() + rows(m, SIGN).len() <= COLLECT_POOL);
    }
    let mut seen: BS<u64> = BS::new();
    let (mut inside, mut outside): (BM<String, usize>, BM<String, usize>) = (BM::new(), BM::new());
    for (k, floor, r) in doors(map) {
        let id: u64 = id_of(r).unwrap();
        assert!(seen.insert(id), "door {id} twice");
        if was.contains(&id) {
            assert!(!is(r, "IsBossRoom"), "a boss door of the game still has the chest icon");
            continue;
        }
        assert!(is(r, "IsBossRoom") && is(r, "IsChainLocked"));
        let hit: Vec<&Node> = open.get("DefaultValue").and_then(Node::as_arr).unwrap().iter().filter(|m| m.get("Hash") == Some(&Node::U32(member(id)))).collect();
        assert_eq!(hit.len(), 1, "{id}");
        let Some(Node::U32(flag)) = hit[0].get("Value") else { panic!("{id}") };
        let row: &Node = table(list, "Bool").iter().find(|b| row_hash(b) == Some(u64::from(*flag))).unwrap();
        assert_eq!(row.get("DefaultValue"), Some(&Node::Bool(true)), "a pin starts hidden");
        *inside.entry(format!("{k} {floor}")).or_default() += 1;
    }
    for (k, m) in maps(map).unwrap() {
        for r in rows(m, HEART) {
            let Some(name) = r.get("GameDataHashName").and_then(Node::as_str).filter(|n| n.starts_with("Ootrr_Pin_")) else { continue };
            let hit: Vec<&Node> = exps.iter().filter(|e| row_hash(e) == Some(u64::from(hash_name(name)))).collect();
            assert_eq!((hit.len(), r.get("Type")), (1, Some(&Node::I32(2))), "{name}");
            for t in hit[0].get("Values").and_then(Node::as_arr).unwrap() {
                let Some([op, Node::U64(h)]) = t.as_arr() else { continue };
                assert!(tok(OP_BOOL, Some(*h)) == *t && *op == Node::U64(OP_BOOL));
                assert!(!whole || bools.contains(h), "{name} reads {h:#x}, which is not in the flag list");
            }
            *outside.entry(k.clone()).or_default() += 1;
        }
    }
    (inside, outside)
}

pub(crate) fn built(rf: &mut Romfs, list: &Byml, map: &[u8], pics: &[u8], menu: &[u8]) {
    let (map, pics): (Byml, Vec<u8>) = (Byml::parse(&rf.zs.decompress(map).unwrap()).unwrap(), rf.zs.decompress(pics).unwrap());
    let vanilla: Byml = rf.read_byml(MAP_PARAM).unwrap();
    let (inside, outside): (BM<String, usize>, BM<String, usize>) = sound(&map, list, &vanilla, true);
    assert!(inside.len() > 20 && outside.len() > 20, "{inside:?} {outside:?}");
    let was: Vec<u8> = rf.read_zs(hud::BNTX_PATH).unwrap();
    let (now, old): (Vec<Tex>, Vec<Tex>) = (bntx::parse(&pics).unwrap(), bntx::parse(&was).unwrap());
    for (from, to) in icons::SWAPS {
        let (a, b): (&Tex, &Tex) = (bntx::find(&old, from).unwrap(), bntx::find(&now, to).unwrap());
        assert!(pics[b.off..b.off + b.size] == was[a.off..a.off + a.size], "{to}");
    }
    let mut badges: Vec<u8> = was.clone();
    hud::patch_bntx_raw(&mut badges).unwrap();
    let (s, t): (&Tex, &Tex) = (bntx::find(&now, hud::TEX_NAME).unwrap(), bntx::find(&old, hud::TEX_NAME).unwrap());
    assert!(pics[s.off..s.off + s.size] == badges[t.off..t.off + t.size], "the compass badges lost their sheet");
    assert!(was[t.off..t.off + t.size] != badges[t.off..t.off + t.size]);
    let a: Ainb = Ainb::parse(menu).unwrap();
    assert!(crate::ainb::audit(&a).is_empty());
    let bools: BS<u64> = hashes(list, "Bool");
    let sets: Vec<&str> = a.find_els(crate::ainb::start::SET_FLAG).into_iter().filter_map(|i| a.in_str(i, "GameDataFullName")).filter(|n| n.starts_with("Ootrr_PinHide_")).collect();
    assert!(!sets.is_empty() && sets.iter().all(|n| bools.contains(&u64::from(hash_name(n)))));
}

#[test]
fn feat_real_romfs_every_row_of_the_game_lies_on_the_floor_its_height_picks() {
    let Some(mut rf) = romfs() else { return };
    let y: Byml = rf.read_byml(MAP_PARAM).unwrap();
    let (mut n, mut wrong): (usize, Vec<String>) = (0, Vec::new());
    for (k, m) in maps(&y).unwrap() {
        for (i, f) in rows(m, FLOOR).iter().enumerate() {
            for list in [DOOR, table::CHEST, SIGN] {
                for (j, r) in rows(f, list).iter().enumerate() {
                    let at: At = places::vec3(r.get("Trans")).unwrap();
                    let mut rest: Node = m.clone();
                    let row: &mut Node = &mut rest.get_mut(FLOOR).unwrap().as_arr_mut().unwrap()[i];
                    row.get_mut(list).unwrap().as_arr_mut().unwrap().remove(j);
                    n += 1;
                    if floor_of(&rest, at) != Some(i) {
                        wrong.push(format!("{k} floor {i} {list} at {at:?} went to {:?}", floor_of(&rest, at)));
                    }
                }
            }
        }
    }
    println!("PINS {n} rows, {} on another floor: {wrong:#?}", wrong.len());
    assert!(n > 250 && wrong.len() == 2, "{wrong:#?}");
    assert!(wrong[0].starts_with("InsideGanonCastle floor 3 Door") && wrong[1].starts_with("WaterTemple floor 2 TBox"), "{wrong:#?}");
}

#[test]
fn feat_real_romfs_a_full_seed_fills_every_map_to_its_pool_with_key_items_first() {
    let Some(mut rf) = romfs() else { return };
    let r: Real = real(&full(), "PINSFULL");
    let p: Plan = Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
    let vanilla: Byml = rf.read_byml(MAP_PARAM).unwrap();
    let chests: BS<u64> = chest_ids(&vanilla).unwrap();
    let all: BM<&str, &Node> = maps(&vanilla).unwrap().iter().map(|(k, m)| (k.as_str(), m)).collect();
    let by_id: BM<usize, &Pin> = p.pins.iter().map(|x| (x.id, x)).collect();
    let tracked: usize = r.areas.values().map(Vec::len).sum();
    println!("PINS {tracked} tracked, {} pinned on {} spots, {} vanilla chest pins, {} moved, cut {:?}", p.pins.len(), p.spots.len(), p.chests.len(), p.moved.len(), p.cut);
    println!("PINS no place: {:?}", p.unplaced);
    for (map, n) in &p.cut {
        let own: Vec<&Spot> = p.spots.iter().filter(|s| s.map == *map).collect();
        assert!(*n > 0 && own.len() == room(all[map.as_str()]), "{map}");
        let keys: Vec<bool> = own.iter().map(|s| by_id[&s.pin].key).collect();
        assert!(keys.windows(2).all(|w| w[0] >= w[1]), "{map} puts junk before a key item");
    }
    assert!(!p.cut.is_empty() && p.pins.iter().any(|x| x.key) && p.pins.iter().any(|x| !x.key));
    for x in &p.pins {
        if let Cf::Bool(f) = &x.flag
            && let Some(h) = f.strip_prefix("IsTreasureBoxOpen.")
        {
            assert!(!chests.contains(&h.parse::<u64>().unwrap()), "{} has two pins", x.loc);
        }
    }
    let mut once: BS<(usize, &str)> = BS::new();
    assert!(p.spots.iter().all(|s| once.insert((s.pin, s.map.as_str()))));
    assert!(p.unplaced.len() * 20 < tracked, "{} of {tracked} checks have no place", p.unplaced.len());
}

#[test]
fn bug_real_romfs_boss_room_checks_have_no_pin_and_pit_grass_lies_on_the_floor_of_its_room() {
    let Some(mut rf) = romfs() else { return };
    let r: Real = real(&full(), "PINSFULL");
    let p: Plan = Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
    let tracked: BS<&str> = r.areas.values().flatten().map(|c| c.loc.as_str()).collect();
    let pinned: BS<&str> = p.pins.iter().map(|x| x.loc.as_str()).collect();
    println!("PINS in boss rooms: {:?}", p.boss);
    let mut want: Vec<String> = (1..=8).map(|i| format!("Deku Tree Gohma's Boss Room Grass {i}")).collect();
    want.extend((1..=3).flat_map(|i| [format!("Dodongos Cavern Boss Room Pot {i}"), format!("Shadow Temple Boss Room Pot {i}"), format!("Jabu Jabus Belly Before Barinade Pot {i}")]));
    want.extend((1..=6).map(|i| format!("Jabu Jabus Belly Barinade Pot {i}")));
    want.extend((1..=4).map(|i| format!("Spirit Temple Before Twinrova's Platform Hall Pot {i}")));
    for b in crate::boss_shuffle::BOSSES {
        let heart: String = format!(" {} Heart", b.name);
        want.push(r.d.cat.locs.iter().find(|l| l.name.ends_with(&heart)).unwrap().name.clone());
    }
    for loc in &want {
        assert!(tracked.contains(loc.as_str()), "{loc} left the compass");
        assert!(p.boss.contains(loc), "{loc} is not known as a boss room check");
    }
    assert!(p.boss.iter().all(|l| tracked.contains(l.as_str()) && !pinned.contains(l.as_str())));
    let y: Byml = rf.read_byml(MAP_PARAM).unwrap();
    let deku: &Node = &maps(&y).unwrap().iter().find(|(k, _)| k == "InsideTheDekuTree").unwrap().1;
    let slingshot: usize = rows(deku, FLOOR).iter().position(|f| rows(f, table::CHEST).iter().any(|c| id_of(c) == r.d.cat.by_name("Deku Tree Slingshot Chest").map(|l| l.refs[0].hash))).unwrap();
    for i in 1..=4 {
        let loc: String = format!("Deku Tree Slingshot Room Pit Grass {i}");
        let pin: &Pin = p.pins.iter().find(|x| x.loc == loc).unwrap();
        let on: Vec<Option<usize>> = p.spots.iter().filter(|s| s.pin == pin.id).map(|s| s.floor).collect();
        assert_eq!((on, slingshot), (vec![Some(slingshot)], 3), "{loc}");
    }
}

#[test]
fn feat_real_romfs_the_pin_files_read_back_and_every_pin_reaches_its_flag() {
    let Some(mut rf) = romfs() else { return };
    let r: Real = real(&full(), "PINSFULL");
    let p: Plan = Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
    let mut outs: Vec<Out> = Vec::new();
    let none: PB = PB::from("no work folder");
    hud::stage_bntx(&mut rf, &none, &mut outs).unwrap();
    let before: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
    p.stage(&mut rf, &none, &mut outs).unwrap();
    hud::stage_bntx(&mut rf, &none, &mut outs).unwrap();
    assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<BS<&str>>(), BS::from([hud::BNTX_PATH, LIST, MAP_PARAM]));
    let mut raw = |k: &str| -> Vec<u8> { rf.zs.decompress(&outs.iter().find(|o| o.path == k).unwrap().z).unwrap() };
    let (map, list, pics): (Byml, Byml, Vec<u8>) = (Byml::parse(&raw(MAP_PARAM)).unwrap(), Byml::parse(&raw(LIST)).unwrap(), raw(hud::BNTX_PATH));
    assert_eq!(Byml::parse(&map.write().unwrap()).unwrap(), map);
    let vanilla: Byml = rf.read_byml(MAP_PARAM).unwrap();
    let (inside, outside): (BM<String, usize>, BM<String, usize>) = sound(&map, &list, &vanilla, false);
    println!("PINS doors {inside:?}\nPINS hearts {outside:?}");
    assert_eq!(inside.values().chain(outside.values()).sum::<usize>(), p.spots.len());
    let ts: Vec<Tex> = bntx::parse(&pics).unwrap();
    assert_eq!(bntx::parse(&before).unwrap(), ts);
    let mut same: Vec<u8> = pics.clone();
    for (from, to) in icons::SWAPS {
        let (a, b): (&Tex, &Tex) = (bntx::find(&ts, from).unwrap(), bntx::find(&ts, to).unwrap());
        assert_eq!(pics[b.off..b.off + b.size], before[a.off..a.off + a.size], "{to}");
        assert_ne!(before[b.off..b.off + b.size], before[a.off..a.off + a.size], "{to}");
        same[b.off..b.off + b.size].copy_from_slice(&before[b.off..b.off + b.size]);
    }
    for (name, _, _) in icons::OPENED {
        let t: &Tex = bntx::find(&ts, name).unwrap();
        same[t.off..t.off + t.size].copy_from_slice(&before[t.off..t.off + t.size]);
    }
    assert!(same == before, "another picture than the seven icons changed");
}

#[test]
fn bug_real_romfs_an_opened_chest_leaves_no_icon_even_when_no_other_check_has_a_pin() {
    let Some(mut rf) = romfs() else { return };
    let was: Vec<u8> = rf.read_zs(hud::BNTX_PATH).unwrap();
    let ts: Vec<Tex> = bntx::parse(&was).unwrap();
    let mut outs: Vec<Out> = Vec::new();
    Plan::default().stage(&mut rf, &PB::from("no work folder"), &mut outs).unwrap();
    assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), [hud::BNTX_PATH]);
    let now: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
    let mut again: Vec<u8> = now.clone();
    icons::clear(&mut again).unwrap();
    assert!(again == now, "a second pass changed the icons");
    assert_eq!(bntx::parse(&now).unwrap(), ts);
    let [icon, shade]: [&Tex; 2] = icons::OPENED.map(|x| bntx::find(&ts, x.0).unwrap());
    assert_eq!([(icon.w, icon.h, icon.size), (shade.w, shade.h, shade.size)], [(128, 128, 0x4000), (128, 128, 0x2000)]);
    let alpha = |raw: &[u8]| -> usize {
        let (im, bad): (crate::tex::image::Img, usize) = bntx::decode(raw, icon).unwrap();
        assert_eq!(bad, 0);
        im.px.chunks_exact(4).filter(|p| p[3] != 0).count()
    };
    assert!(alpha(&was) > 1000);
    assert_eq!(alpha(&now), 0);
    assert!(was[icon.off..icon.off + icon.size].chunks_exact(16).any(|b| b == icons::CLEAR_ASTC), "the game has no such clear block in this icon");
    assert_eq!(shade.comp, [1, 1, 1, 2], "the shadow is not read as alpha");
    let mut px: [[u8; 4]; 16] = [[9; 4]; 16];
    assert!(crate::tex::bcn::decode_bc4(&icons::CLEAR_BC4, &mut px) && px.iter().all(|p| p[0] == 0));
    assert!(now[shade.off..shade.off + shade.size].iter().all(|b| *b == 0));
    let mut same: Vec<u8> = now.clone();
    for t in [icon, shade] {
        same[t.off..t.off + t.size].copy_from_slice(&was[t.off..t.off + t.size]);
    }
    assert!(same == was, "another picture than the opened chest changed");
}

#[test]
fn feat_real_romfs_only_dungeon_floors_and_the_desert_colossus_list_chest_pins() {
    let Some(mut rf) = romfs() else { return };
    let y: Byml = rf.read_byml(MAP_PARAM).unwrap();
    let out: Vec<&str> = maps(&y).unwrap().iter().filter(|(_, m)| !rows(m, table::CHEST).is_empty()).map(|(k, _)| k.as_str()).collect();
    assert_eq!(out, ["DesertColossus_Adult", "DesertColossus_Child"]);
    assert!(maps(&y).unwrap().iter().all(|(_, m)| rows(m, FLOOR).is_empty() || rows(m, table::CHEST).is_empty()));
}

fn files(p: &P, out: &mut BM<String, PB>) {
    for e in std::fs::read_dir(p).unwrap().flatten() {
        if e.path().is_dir() {
            files(&e.path(), out);
        } else {
            out.insert(e.file_name().to_string_lossy().to_string(), e.path());
        }
    }
}

#[test]
fn feat_real_romfs_a_build_without_gold_compasses_keeps_the_map_table_and_the_icons() {
    let Some(mut rf) = romfs() else { return };
    let seed: Sf = generate(&St::default(), "PINSOFF").unwrap().seed_file;
    let load: PB = std::env::temp_dir().join(format!("ootrr-pins-off-{}", std::process::id()));
    std::fs::create_dir_all(&load).unwrap();
    let _: Built = build(&seed, &ootrr_game::test_romfs::path(), &load, "pinsoff").unwrap();
    let mut all: BM<String, PB> = BM::new();
    files(&load, &mut all);
    let own = |path: &str| -> Option<Vec<u8>> { all.get(path.rsplit('/').next().unwrap()).map(|p| std::fs::read(p).unwrap()) };
    let (map, pics, list): (Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>) = (own(MAP_PARAM), own(hud::BNTX_PATH), own(LIST));
    std::fs::remove_dir_all(&load).unwrap();
    assert!(map.is_none(), "the map table is in the mod");
    if let Some(z) = pics {
        let (now, was): (Vec<u8>, Vec<u8>) = (rf.zs.decompress(&z).unwrap(), rf.read_zs(hud::BNTX_PATH).unwrap());
        let ts: Vec<Tex> = bntx::parse(&was).unwrap();
        for to in icons::SWAPS.map(|x| x.1).into_iter().chain(icons::OPENED.map(|x| x.0)) {
            let b: &Tex = bntx::find(&ts, to).unwrap();
            assert!(now[b.off..b.off + b.size] == was[b.off..b.off + b.size], "{to}");
        }
    }
    let y: Byml = Byml::parse(&rf.zs.decompress(&list.unwrap()).unwrap()).unwrap();
    let have: BS<u64> = hashes(&y, "Bool").into_iter().chain(hashes(&y, "BoolExp")).collect();
    assert!((0..2000).all(|i| !have.contains(&u64::from(hash_name(&hide_flag(i)))) && !have.contains(&u64::from(hash_name(&show_flag(i))))));
}
