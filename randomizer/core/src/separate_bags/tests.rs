use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::PathBuf as PB;

use super::*;
use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::modpack::Host;
use crate::msbt::{self, Msbt};
use crate::pickup_pack::rows::{self, POUCH_INFO};
use crate::romfs::Romfs;
use crate::sarc;
use crate::search::{explore, Search};
use crate::settings::{Loaded, Value};
use crate::slice::edit::{build_for, Built};
use crate::slice::generate::{generate_data, GenOpts, Generated};
use crate::slice::logic::world_with;
use crate::slice::support::plan;
use crate::start_items::give::Set;

fn of(more: &[(&str, Value)]) -> Settings {
    let mut s: Settings = Settings::default();
    s.set(SETTING, Value::Bool(true)).unwrap();
    for (k, v) in more {
        s.set(k, v.clone()).unwrap();
    }
    s
}

fn roll(s: &Settings, n: usize) -> Generated {
    let d: Data = Data::load().unwrap();
    let o: GenOpts = GenOpts { spoiler: true, ..GenOpts::default() };
    generate_data(&d, s, &format!("separate bags {n}"), &o).unwrap_or_else(|e| panic!("seed {n}: {e}"))
}

fn count(g: &Generated, item: &str) -> usize {
    g.seed_file.placements.values().filter(|i| i.as_str() == item).count()
}

fn reached(w: &World, gone: &[&str]) -> BS<String> {
    let have: Vec<ItemId> = (0..w.items.len()).filter(|i| !w.items.event[*i] && !gone.contains(&w.items.names[*i].as_str())).flat_map(|i| std::iter::repeat_n(i, 100)).collect();
    let s: Search = explore(w, &Placement::new(w.locs.len()), &have);
    (0..w.locs.len()).filter(|l| s.loc_access(*l)).map(|l| w.locs[l].name.clone()).collect()
}

fn root() -> Option<PB> {
    let p: PB = ootrr_game::test_romfs::path();
    p.join("Pack").join("ZsDic.pack.zs").is_file().then_some(p)
}

#[test]
fn both_settings_are_off_by_default_and_survive_a_settings_string() {
    let plain: Settings = Settings::default();
    let bottomless: &str = crate::bottomless_bags::SETTING;
    assert!(!plain.flag(SETTING).unwrap() && !plain.flag(bottomless).unwrap());
    let code: String = plain.encode().unwrap();
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(a)).unwrap();
        s.set(bottomless, Value::Bool(b)).unwrap();
        let text: String = s.encode().unwrap();
        assert_eq!(text == code, !a && !b);
        let l: Loaded = Settings::decode(&text).unwrap();
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
        assert_eq!((l.settings.flag(SETTING).unwrap(), l.settings.flag(bottomless).unwrap()), (a, b));
    }
}

#[test]
fn bottomless_bags_alone_changes_no_placement_yet() {
    let mut s: Settings = Settings::default();
    s.set(crate::bottomless_bags::SETTING, Value::Bool(true)).unwrap();
    assert_eq!(roll(&s, 0).seed_file.placements, roll(&Settings::default(), 0).seed_file.placements);
}

#[test]
fn the_data_splits_the_weapons_from_their_bags_only_when_on() {
    let off: Data = with(Data::load().unwrap(), false);
    assert_eq!((off.family(BOW), off.family(SLINGSHOT)), (Some("Bow"), Some("Slingshot")));
    assert!(!split(&off));
    let on: Data = with(Data::load().unwrap(), true);
    assert_eq!((on.family(BOW), on.family(SLINGSHOT)), (None, None));
    assert_eq!((on.family(QUIVER), on.family(SEED_BAG)), (Some(QUIVER_FAMILY), Some(SEED_BAG_FAMILY)));
    for (loc, item) in HOMES {
        assert_eq!(on.pool_item(loc), Some(item));
        assert_eq!(off.vanilla_of(loc), on.vanilla_of(loc), "{loc}");
    }
}

#[test]
fn a_weapon_without_its_bag_reaches_what_no_weapon_reaches() {
    let d: Data = Data::load().unwrap();
    for more in [vec![], vec![("ageless_bow", "true"), ("ageless_slingshot", "true")]] {
        let mut over: Vec<(&str, &str)> = more;
        let plain: World = world_with(&d, &over).unwrap();
        over.push((LOGIC, "true"));
        let apart: World = world_with(&with(d.clone(), true), &over).unwrap();
        assert_eq!(reached(&plain, &[]), reached(&apart, &[]));
        for (weapon, bag) in PAIRS {
            let none: BS<String> = reached(&plain, &[weapon]);
            assert_eq!(none, reached(&apart, &[weapon]), "{weapon}");
            assert_eq!(none, reached(&apart, &[bag]), "{bag}");
        }
        let neither: BS<String> = reached(&plain, &[BOW, SLINGSHOT]);
        assert_eq!(neither, reached(&apart, &[QUIVER, SEED_BAG]));
        assert_eq!(neither, reached(&apart, &[BOW, SEED_BAG]));
        assert!(neither.len() < reached(&plain, &[]).len());
    }
}

fn seeds(part: usize) {
    for n in (0..12).filter(|n| n % 4 == part) {
        let g: Generated = roll(&of(&[]), n);
        for (weapon, bag) in PAIRS {
            assert_eq!((count(&g, weapon), count(&g, bag)), (1, COPIES), "seed {n} {weapon}");
        }
        let t: String = g.spoiler.unwrap();
        assert!(t.contains("Progressive Quiver") && !t.contains("Progressive Bow") && !t.contains("Progressive Slingshot"));
    }
}

parts!(
    seeds,
    a_seed_places_one_of_each_weapon_and_three_of_each_bag_part_0 = 0,
    a_seed_places_one_of_each_weapon_and_three_of_each_bag_part_1 = 1,
    a_seed_places_one_of_each_weapon_and_three_of_each_bag_part_2 = 2,
    a_seed_places_one_of_each_weapon_and_three_of_each_bag_part_3 = 3,
);

#[test]
fn a_seed_with_only_dungeon_chests_still_holds_a_bag_for_each_weapon() {
    let g: Generated = roll(&of(&[("shuffle_chests", Value::s("dungeons"))]), 0);
    for (_, bag) in PAIRS {
        assert!(count(&g, bag) >= 1, "{bag}");
    }
}

#[test]
fn without_a_junk_item_the_error_names_the_setting() {
    let d: Data = with(Data::load().unwrap(), true);
    let p: Plan = plan(&of(&[])).unwrap();
    let w: World = world_with(&d, &p.logic()).unwrap();
    let e: String = pool(&d, &w, &p, &[], &mut Placement::new(w.locs.len())).unwrap_err().to_string();
    assert!(e.contains(LABEL), "{e}");
}

#[test]
fn a_start_with_a_weapon_or_a_bag_gives_that_one_empty() {
    let start = |ids: &[&str]| -> Plan { plan(&of(&[(crate::start_items::give::ITEMS, Value::set(ids))])).unwrap() };
    let bow: Plan = start(&["bow"]);
    assert_eq!(bow.kit.logic(), vec![(BOW, 1)]);
    assert!(bow.kit.sets.iter().all(|s| !format!("{s:?}").contains("Quiver") && !format!("{s:?}").contains("Arrow")), "{:?}", bow.kit.sets);
    let bag: Plan = start(&["big_quiver"]);
    assert_eq!(bag.kit.logic(), vec![(QUIVER, 2)]);
    assert!(bag.kit.sets.contains(&Set::Bool("IsGet.Item_Quiver_Small".to_string(), true)));
    assert!(bag.kit.sets.iter().all(|s| !format!("{s:?}").contains("Weapon_Range_Bow") && !format!("{s:?}").contains("PouchData.Item_Arrow_Normal")));
    let seeds: Plan = start(&["big_bullet_bag"]);
    assert_eq!((seeds.kit.logic(), seeds.start.pouch.len()), (vec![(SEED_BAG, 2)], 0));
    let both: Plan = start(&["slingshot", "biggest_bullet_bag"]);
    assert_eq!(both.start.pouch, ["Weapon_Range_SlingShot"]);
    assert_eq!(both.kit.logic(), vec![(SLINGSHOT, 1), (SEED_BAG, 3)]);
    let g: Generated = roll(&of(&[(crate::start_items::give::ITEMS, Value::set(&["slingshot", "biggest_quiver"]))]), 0);
    assert_eq!((count(&g, SLINGSHOT), count(&g, SEED_BAG), count(&g, BOW), count(&g, QUIVER)), (0, 3, 1, 0));
}

#[test]
fn the_scope_turns_the_starting_bags_off_and_asks_for_the_quiver_at_ganon() {
    let names = || -> Vec<&'static str> { crate::ganon_door::needs(false, true, false).iter().map(|n| n.name).collect() };
    let ammo = || -> bool { crate::slice::key_spots::pick("Item_Range_Bow").unwrap().args.iter().any(|a| a == crate::slice::key_spots::AMMO) };
    assert!(crate::starter_bags::bag_for("Item_Range_Bow").is_some() && ammo());
    assert_eq!(names(), ["Light Arrows", "Bow", "Magic"]);
    {
        let _on: Scope = enter(true);
        assert!(crate::starter_bags::bag_for("Item_Range_Bow").is_none() && crate::starter_bags::bag_for("Item_Range_SlingShot").is_none());
        assert!(!ammo());
        assert_eq!(names(), ["Light Arrows", "Bow", "Quiver", "Magic"]);
    }
    assert!(crate::starter_bags::bag_for("Item_Range_Bow").is_some() && ammo());
}

#[test]
fn an_unshuffled_shooting_gallery_guards_the_seed_bag_and_not_the_slingshot() {
    let d: Data = Data::load().unwrap();
    assert_eq!(prize_family(&d, "Slingshot"), "Slingshot");
    let on: Data = with(d, true);
    assert_eq!((prize_family(&on, "Slingshot"), prize_family(&on, "BombBag")), (SEED_BAG_FAMILY, "BombBag"));
}

#[test]
fn the_chest_graph_stops_adding_the_small_bags_and_keeps_the_other_three() {
    let Some(p) = root() else { return };
    let mut rf: Romfs = Romfs::open(&p).unwrap();
    let raw: Vec<u8> = rf.read_zs(stage::GLOBAL).unwrap();
    let out: Vec<u8> = stage::no_pregrant(&raw).unwrap();
    let load = |b: &[u8]| -> Ainb { Ainb::parse(&sarc::get(&sarc::parse(b).unwrap(), crate::pregrant::MODULE).unwrap().data).unwrap() };
    let live = |a: &Ainb| -> BS<String> {
        let mut seen: BS<usize> = BS::new();
        let mut todo: Vec<usize> = vec![1];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(a.params[i].plugs.iter().map(|g| g.a as usize));
            }
        }
        seen.into_iter().filter_map(|i| a.in_str(i, "Actor")).filter_map(|x| x.strip_prefix("Work/Actor/")).filter_map(|x| x.split('.').next()).map(str::to_string).collect()
    };
    let gone: BS<String> = live(&load(&raw)).difference(&live(&load(&out))).cloned().collect();
    assert_eq!(gone, ["Item_Arrow_Normal", "Item_BulletBag_Small", "Item_DekuSeed", "Item_Quiver_Small"].iter().map(|x| x.to_string()).collect());
    assert_eq!(live(&load(&out)).len(), 4);
    assert_eq!(raw.len(), out.len());
    assert!(stage::no_pregrant(&out).is_err());
}

#[test]
fn the_bags_of_the_game_fill_themselves_until_the_edit_and_no_other_row_changes() {
    let Some(p) = root() else { return };
    let mut rf: Romfs = Romfs::open(&p).unwrap();
    let raw: Vec<u8> = rf.read_zs(POUCH_INFO).unwrap();
    let was: Byml = Byml::parse(&raw).unwrap();
    let now: Byml = Byml::parse(&stage::empty_rows(&raw).unwrap()).unwrap();
    let mut changed: usize = 0;
    for (a, b) in was.root.as_arr().unwrap().iter().zip(now.root.as_arr().unwrap()) {
        if a == b {
            continue;
        }
        changed += 1;
        assert_eq!(a.get(stage::FULL), Some(&Node::Bool(true)), "{:?}", rows::id(a));
        let mut want: Node = a.clone();
        want.remove(stage::FULL);
        assert_eq!(&want, b);
    }
    assert_eq!(changed, 12);
    let small: Vec<u8> = rf.read_zs("Pack/Actor/Item_StickBag_Small.pack.zs").unwrap();
    let file: &str = "GameParameter/ExpansionMaxNumActor/Item_StickBag_Small.game__actor__ExpansionMaxNumActor.bgyml";
    let stick: Byml = Byml::parse(&sarc::get(&sarc::parse(&small).unwrap(), file).unwrap().data).unwrap();
    assert_eq!(stick.root.get(stage::FILL), Some(&Node::Bool(false)));
    assert!(rows::find(&was, "Item_StickBag_Small").unwrap().get(stage::FULL).is_none());
}

#[test]
fn every_language_says_which_bag_was_found() {
    let Some(p) = root() else { return };
    let mut rf: Romfs = Romfs::open(&p).unwrap();
    let all: Vec<String> = crate::hints::languages(&rf).unwrap();
    assert!(all.len() > 10);
    for l in all {
        let english: bool = l.contains("USen") || l.contains("EUen");
        let out: Vec<u8> = stage::texts(&rf.read_zs(&l).unwrap(), english).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&sarc::parse(&out).unwrap(), "ActorMsg/PouchContent.msbt").unwrap().data).unwrap();
        for (k, t) in stage::TEXTS {
            let got: String = msbt::to_markup(&m.text(k).unwrap());
            assert!(!got.is_empty(), "{l} {k}");
            assert_eq!(got == t, english, "{l} {k}: {got}");
        }
    }
}

fn read(b: &Built, path: &str) -> Vec<u8> {
    std::fs::read(path.split('/').fold(b.root.join("romfs"), |a, x| a.join(x))).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn a_built_mod_gives_both_weapons_and_both_bags_at_every_kind_of_spot() {
    let Some(r) = root() else { return };
    let mut s: Settings = of(&[("shuffle_pots", Value::s("all")), ("shuffle_freestanding_items", Value::s("all")), (crate::slice::skulls::SETTING, Value::s(crate::slice::skulls::ALL)), ("shuffle_shops", Value::s("deals_4"))]);
    s.set("shuffle_chests", Value::s("all")).unwrap();
    let mut g: Generated = roll(&s, 0);
    let d: Data = with(Data::load().unwrap(), true);
    let kind = |l: &str| -> &'static str {
        match d.cat.by_name(l).map(|c| c.kind.as_str()) {
            Some("chest") => "chest",
            Some("freestanding") => "ground",
            Some("gs") => "skull",
            _ if crate::shops::is_loc(l) => "shop",
            _ if crate::pot_slice::targets::is_loc(&d, l) => "pot",
            _ if d.flow_ok(l) => "gift",
            _ => "other",
        }
    };
    let mut homes: BM<&'static str, Vec<String>> = BM::new();
    for l in g.seed_file.placements.keys() {
        homes.entry(kind(l)).or_default().push(l.clone());
    }
    let mut held: BM<String, String> = g.seed_file.placements.clone();
    let mut put: BM<&'static str, BS<&'static str>> = BM::new();
    let spots: [(&str, &[&str]); 4] = [(BOW, &["gift"]), (SLINGSHOT, &["ground"]), (QUIVER, &["chest", "pot", "shop"]), (SEED_BAG, &["skull", "ground", "chest"])];
    for (item, kinds) in spots {
        let mut mine: Vec<String> = held.iter().filter(|(_, i)| i.as_str() == item).map(|(l, _)| l.clone()).collect();
        for k in kinds.iter().copied() {
            let from: String = mine.pop().unwrap();
            let free = |l: &&String| -> bool { held[*l].starts_with("Rupee") || (k == "shop" && !held[*l].starts_with("Buy ") && spots.iter().all(|x| x.0 != held[*l])) };
            let to: String = homes[k].iter().find(free).unwrap_or_else(|| panic!("no free {k}")).clone();
            let junk: String = held.insert(to.clone(), item.to_string()).unwrap();
            held.insert(from.clone(), junk.clone());
            if let Some(e) = g.seed_file.shops.get_mut(&to) {
                e.item = item.to_string();
            }
            if let Some(e) = g.seed_file.shops.get_mut(&from) {
                e.item = junk;
            }
            put.entry(k).or_default().insert(item);
        }
    }
    g.seed_file.placements = held;
    assert_eq!(put.keys().copied().collect::<Vec<&str>>(), ["chest", "gift", "ground", "pot", "shop", "skull"]);
    let load: PB = std::env::temp_dir().join("ootrr-separate-bags");
    let _ = std::fs::remove_dir_all(&load);
    std::fs::create_dir_all(&load).unwrap();
    let b: Built = build_for(&g.seed_file, &r, &load, "sb", Host::Eden).unwrap();
    let mut rf: Romfs = Romfs::open(&r).unwrap();
    let table: Byml = Byml::parse(&rf.zs.decompress(&read(&b, POUCH_INFO)).unwrap()).unwrap();
    let mut seen: usize = 0;
    for row in table.root.as_arr().unwrap() {
        let id: &str = rows::id(row).unwrap();
        if id.contains("_Quiver_") || id.contains("_BulletBag_") {
            seen += 1;
            assert!(row.get(stage::FULL).is_none(), "{id} fills itself");
        }
    }
    assert!(seen >= 12);
    for w in ["Weapon_Range_Bow", "Weapon_Range_SlingShot"] {
        assert!(rows::find(&table, w).unwrap().get(crate::pickup_pack::ammo::MAX).is_none(), "{w} raises a maximum");
    }
    for e in std::fs::read_dir(b.root.join("romfs").join("Event").join("EventFlow")).unwrap() {
        let f: PB = e.unwrap().path();
        let raw: Vec<u8> = rf.zs.decompress(&std::fs::read(&f).unwrap()).unwrap();
        let bag: &[u8] = b"OOTRRBag";
        let give: &[u8] = b"OOTRRGiveBag";
        assert!(!raw.windows(bag.len()).any(|x| x == bag) && !raw.windows(give.len()).any(|x| x == give), "{} adds a starting bag", f.display());
    }
    for e in std::fs::read_dir(b.root.join("romfs").join("Pack").join("Actor")).unwrap() {
        let f: PB = e.unwrap().path();
        let n: String = f.file_name().unwrap().to_string_lossy().to_string();
        if !(n.contains("Quiver_") || n.contains("BulletBag_")) {
            continue;
        }
        let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(&f).unwrap()).unwrap()).unwrap();
        for x in es.iter().filter(|x| x.name.starts_with("GameParameter/ExpansionMaxNumActor/")) {
            assert_eq!(Byml::parse(&x.data).unwrap().root.get(stage::FILL), Some(&Node::Bool(false)), "{n} {}", x.name);
        }
    }
    let _ = std::fs::remove_dir_all(&load);
}
