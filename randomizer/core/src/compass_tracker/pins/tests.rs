use std::collections::HashMap as HM;
use std::path::PathBuf as PB;

use super::table::{door_ids, floor_of, id_of, maps, room, rows, tallies, COLLECT_POOL, DOOR, DOOR_POOL, FLOOR, HEART, SIGN};
use super::*;
use crate::ainb::Ainb;
use crate::bool_exp::{row_hash, tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::chest_slot::{member, LIST};
use crate::compass_tracker::logic::tests::{real, spread, widest, Real, Save};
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

fn pooled<'a>(m: &'a Node, k: &str) -> Vec<&'a Node> {
    rows(m, k).iter().chain(rows(m, FLOOR).iter().flat_map(|f| rows(f, k))).collect()
}

pub(crate) fn opens(j: Job, save: &Save) -> bool {
    !save.shows(&j.pin().flag) && j.needs().into_iter().all(|n| save.on.contains(n))
}

struct Look {
    map: Byml,
    exps: HM<u64, Vec<Node>>,
    hides: HM<u64, String>,
}

impl Look {
    fn new(rf: &mut Romfs, p: &Plan) -> Look {
        let doors: Vec<u64> = door_ids(&rf.read_byml(MAP_PARAM).unwrap()).unwrap();
        let map: Byml = Byml::parse(&table::patch(&rf.read_zs(MAP_PARAM).unwrap(), p).unwrap()).unwrap();
        let list: Byml = Byml::parse(&flags::patch(&rf.read_zs(LIST).unwrap(), p, &doors).unwrap()).unwrap();
        let exps: HM<u64, Vec<Node>> = table(&list, "BoolExp").iter().map(|e| (row_hash(e).unwrap(), rows(e, "Values").to_vec())).collect();
        let names: HM<u32, String> = p.hides().map(|x| (hash_name(&hide_flag(x.id)), hide_flag(x.id))).collect();
        let hides: HM<u64, String> = p.spots.iter().filter(|s| s.floor.is_some()).map(|s| (instance(s), names[&slot::flag_in(&list, flags::DOOR_OPEN, instance(s)).unwrap()].clone())).collect();
        Look { map, exps, hides }
    }

    fn of(&self, p: &Plan, save: &Save) -> BM<String, (usize, usize)> {
        let driven: BM<String, bool> = p.jobs().into_iter().map(|j| (j.name(), opens(j, save) == j.when_open())).collect();
        let on: BS<u64> = save.on.iter().chain(driven.iter().filter(|x| *x.1).map(|x| x.0)).map(|n| u64::from(hash_name(n))).collect();
        let lit = |r: &Node| -> bool { run(&self.exps[&u64::from(hash_name(r.get("GameDataHashName").and_then(Node::as_str).unwrap()))], &on) };
        let mut out: BM<String, (usize, usize)> = BM::new();
        for (k, m) in maps(&self.map).unwrap() {
            let hearts: Vec<&Node> = pooled(m, HEART).into_iter().filter(|r| lit(r)).collect();
            let doors: usize = pooled(m, DOOR).into_iter().filter_map(|r| self.hides.get(&id_of(r).unwrap())).filter(|n| !driven[*n]).count();
            let chests: usize = if table::converted(k) { pooled(m, table::CHEST).len() } else { 0 };
            out.insert(k.clone(), (chests + doors + hearts.iter().filter(|r| !is(r, "IsInvisible")).count(), hearts.len()));
        }
        out
    }
}

fn run(v: &[Node], on: &BS<u64>) -> bool {
    let mut st: Vec<bool> = Vec::new();
    for t in v {
        match t.as_arr().unwrap() {
            [Node::U64(OP_BOOL), Node::U64(h)] => st.push(on.contains(h)),
            [Node::U64(OP_NOT)] => {
                let x: bool = st.pop().unwrap();
                st.push(!x);
            }
            [Node::U64(op)] if [OP_AND, OP_OR].contains(op) => {
                let (x, z): (bool, bool) = (st.pop().unwrap(), st.pop().unwrap());
                st.push(if *op == OP_AND { x && z } else { x || z });
            }
            _ => panic!("{t:?}"),
        }
    }
    assert_eq!(st.len(), 1);
    st[0]
}

fn owned(p: &Plan, compass: bool, map: bool) -> Save {
    let mut out: Save = Save::default();
    for x in &p.pins {
        out.on.extend(x.souls.iter().cloned());
        out.on.extend([(&x.compass, compass), (&x.map_flag, map)].into_iter().filter(|f| f.1).map(|f| f.0.clone()));
    }
    out
}

pub(crate) fn sound(map: &Byml, list: &Byml, vanilla: &Byml, whole: bool) -> (BM<String, usize>, BM<String, usize>) {
    let (bools, exps): (BS<u64>, &[Node]) = (hashes(list, "Bool"), table(list, "BoolExp"));
    let open: &Node = table(list, "Struct").iter().find(|s| row_hash(s) == Some(u64::from(hash_name(flags::DOOR_OPEN)))).unwrap();
    let was: BS<u64> = door_ids(vanilla).unwrap().into_iter().collect();
    let kept: Vec<(u64, table::Place)> = table::chests(vanilla).unwrap().into_iter().filter(|c| !table::converted(&c.1.0)).collect();
    assert_eq!(table::chests(map).unwrap(), kept, "a converted map still lists a chest of the game");
    for (k, m) in maps(map).unwrap() {
        let n: usize = rows(m, FLOOR).iter().map(|f| rows(f, DOOR).len()).sum();
        let hearts: usize = pooled(m, HEART).len();
        assert!(n <= DOOR_POOL && hearts + pooled(m, SIGN).len() <= COLLECT_POOL, "{k}");
        let unseen: Vec<bool> = rows(m, HEART).iter().map(|r| is(r, "IsInvisible")).collect();
        assert!(unseen.windows(2).all(|w| w[0] <= w[1]), "{k} lists a counter row before a pin");
        assert!(rows(m, FLOOR).iter().flat_map(|f| rows(f, HEART)).all(|r| is(r, "IsInvisible")), "{k}");
        let was: usize = maps(vanilla).unwrap().iter().filter(|x| x.0 == *k).map(|x| pooled(&x.1, SIGN).len()).sum();
        assert_eq!(pooled(m, SIGN).len(), was, "{k} lost a Skulltula sign");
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
        for r in pooled(m, HEART) {
            assert!(seen.insert(id_of(r).unwrap()), "a row number of {k} is used twice");
            let Some(name) = r.get("GameDataHashName").and_then(Node::as_str).filter(|n| n.starts_with("Ootrr_")) else { continue };
            assert_eq!(is(r, "IsInvisible"), name.starts_with("Ootrr_Tally"), "{name}");
            let hit: Vec<&Node> = exps.iter().filter(|e| row_hash(e) == Some(u64::from(hash_name(name)))).collect();
            assert_eq!((hit.len(), r.get("Type")), (1, Some(&Node::I32(2))), "{name}");
            for t in hit[0].get("Values").and_then(Node::as_arr).unwrap() {
                let Some([op, Node::U64(h)]) = t.as_arr() else { continue };
                assert!(tok(OP_BOOL, Some(*h)) == *t && *op == Node::U64(OP_BOOL));
                assert!(!whole || bools.contains(h), "{name} reads {h:#x}, which is not in the flag list");
            }
            *outside.entry(k.clone()).or_default() += usize::from(!is(r, "IsInvisible"));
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
    let all: BM<&str, &Node> = maps(&vanilla).unwrap().iter().map(|(k, m)| (k.as_str(), m)).collect();
    let by_id: BM<usize, &Pin> = p.pins.iter().map(|x| (x.id, x)).collect();
    let tracked: usize = r.areas.values().map(Vec::len).sum();
    println!("PINS {tracked} tracked, {} pinned on {} spots, {} vanilla chest pins, {} moved, cut {:?}", p.pins.len(), p.spots.len(), p.pins.iter().filter(|x| x.chest).count(), p.moved.len(), p.cut);
    for (map, m) in &all {
        let own: Vec<&Spot> = p.spots.iter().filter(|s| s.map == *map).collect();
        println!("PINS {map}: {} pins of {}, {} counted of {}", own.len(), room(m), own.iter().filter(|s| s.counted).count(), tallies(m));
    }
    println!("PINS no place: {:?}", p.unplaced);
    for (map, n) in &p.cut {
        let own: Vec<&Spot> = p.spots.iter().filter(|s| s.map == *map).collect();
        assert!(*n > 0 && own.len() == room(all[map.as_str()]), "{map}");
        let keys: Vec<bool> = own.iter().map(|s| by_id[&s.pin].key).collect();
        assert!(keys.windows(2).all(|w| w[0] >= w[1]), "{map} puts junk before a key item");
    }
    assert!(!p.cut.is_empty() && p.pins.iter().any(|x| x.key) && p.pins.iter().any(|x| !x.key));
    let mut opened: BS<&str> = BS::new();
    for x in &p.pins {
        if let Cf::Bool(f) = &x.flag
            && f.starts_with("IsTreasureBoxOpen.")
        {
            assert!(opened.insert(f), "{} has two pins", x.loc);
        }
    }
    let mut once: BS<(usize, &str)> = BS::new();
    assert!(p.spots.iter().all(|s| once.insert((s.pin, s.map.as_str()))));
    assert!(p.unplaced.len() * 20 < tracked, "{} of {tracked} checks have no place", p.unplaced.len());
}

#[test]
fn feat_real_romfs_pins_need_the_map_and_the_compass_and_the_counter_only_the_compass() {
    let Some(mut rf) = romfs() else { return };
    let mut plain: Vec<(&str, V)> = full();
    plain.extend([("shuffle_chests", V::s("overworld")), (crate::enemy_souls::SETTING, V::Bool(false))]);
    for (sets, seed, least) in [(full(), "PINSFULL", 0), (plain, "PINSPLAIN", 80)] {
        let r: Real = real(&sets, seed);
        let p: Plan = Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
        let still: usize = p.pins.iter().filter(|x| x.loc.starts_with(slot::OPEN)).count();
        assert!(still >= least, "{seed}: {still} chests are no check");
        let look: Look = Look::new(&mut rf, &p);
        let sum = |save: &Save| -> (usize, usize) { look.of(&p, save).values().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)) };
        let (compass, both): (Save, Save) = (owned(&p, true, false), owned(&p, true, true));
        assert_eq!([sum(&owned(&p, false, false)), sum(&owned(&p, false, true))], [(0, 0); 2], "{seed}");
        let (one, all): (BM<String, (usize, usize)>, BM<String, (usize, usize)>) = (look.of(&p, &compass), look.of(&p, &both));
        let mut short: Vec<String> = Vec::new();
        for (map, (pins, count)) in &all {
            let own: Vec<&Spot> = p.spots.iter().filter(|s| s.map == *map).collect();
            assert_eq!((*pins, *count), (own.len(), own.iter().filter(|s| s.counted).count()), "{seed} {map}");
            assert_eq!(one[map], (0, *count), "{seed} {map}");
            if pins != count {
                short.push(format!("{map} {count} of {pins}"));
            }
        }
        println!("PINS {seed}: {} on all maps with both, counter short on {short:?}", sum(&both).0);
        assert!(sum(&both).0 > 50);
        assert!(short.len() < 8 && short.iter().all(|s| !s.contains("_Child") && !s.contains("_Adult")), "{short:?}");
        for (at, s) in p.spots.iter().enumerate().filter(|(i, _)| i % 37 == 0) {
            let x: &Pin = p.pins.iter().find(|x| x.id == s.pin).unwrap();
            for start in [&compass, &both] {
                let mut save: Save = start.clone();
                spread(&x.flag, &mut save.on, &mut save.num);
                let (was, now): ((usize, usize), (usize, usize)) = (look.of(&p, start)[&s.map], look.of(&p, &save)[&s.map]);
                let gone: usize = p.spots.iter().filter(|o| o.map == s.map && p.pins.iter().any(|y| y.id == o.pin && save.shows(&y.flag))).count();
                let counted: usize = p.spots.iter().filter(|o| o.map == s.map && o.counted && p.pins.iter().any(|y| y.id == o.pin && save.shows(&y.flag))).count();
                assert!(gone > 0 && (!x.chest || gone == 1), "{at} {}", x.loc);
                assert_eq!(now, (was.0.saturating_sub(gone), was.1 - counted), "{} on {}", x.loc, s.map);
            }
        }
    }
}

#[test]
fn feat_real_romfs_every_chest_of_a_converted_map_becomes_one_pin_on_its_own_floor() {
    let Some(mut rf) = romfs() else { return };
    let (vanilla, list): (Byml, Byml) = (rf.read_byml(MAP_PARAM).unwrap(), rf.read_byml(LIST).unwrap());
    let was: Vec<(u64, table::Place)> = table::chests(&vanilla).unwrap().into_iter().filter(|c| table::converted(&c.1.0)).collect();
    assert_eq!(was.iter().map(|c| c.1.0.as_str()).collect::<BS<&str>>().len(), 12);
    assert!(was.iter().all(|(id, _)| slot::flag_of(&list, *id) == Some(hash_name(&slot::flag_name(*id)))), "a chest keeps its opened state under another name");
    let r: Real = real(&full(), "PINSFULL");
    let p: Plan = Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
    for (id, (map, floor, at)) in &was {
        let own: Vec<&Pin> = p.spots.iter().filter(|s| s.map == *map && s.floor == *floor && s.at == *at).filter_map(|s| p.pins.iter().find(|x| x.id == s.pin && x.chest)).collect();
        assert_eq!(own.len(), 1, "{map} {id}");
        assert_eq!(own[0].flag, Cf::Bool(slot::flag_name(*id)), "{}", own[0].loc);
        let need: [String; 2] = if floor.is_some() { ["IsGetCompass", "IsGetMap"].map(|m| format!("DungeonInfo.{map}.{m}")) } else { ["Compass", "Map"].map(|m| format!("Ootrr_Area{m}_Gerudo")) };
        assert_eq!([own[0].compass.clone(), own[0].map_flag.clone()], need, "{map} {id}");
    }
    assert_eq!(p.spots.iter().filter(|s| p.pins.iter().any(|x| x.id == s.pin && x.chest)).count(), was.len());
    println!("PINS {} chest rows converted, no tracked check: {:?}", was.len(), p.pins.iter().filter(|x| x.loc.starts_with(slot::OPEN)).map(|x| (&x.loc, &x.compass)).collect::<Vec<(&String, &String)>>());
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
    assert!((0..2000).all(|i| [hide_flag(i), show_flag(i), count_flag(i), tally_flag(i, true), tally_flag(i, false)].iter().all(|n| !have.contains(&u64::from(hash_name(n))))));
}
