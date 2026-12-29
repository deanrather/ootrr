use std::collections::BTreeSet as BS;
use std::path::PathBuf as PB;

use crate::ap::saved::{hash, row_with};
use crate::ap::WINDOW_FILE;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Flow, Kind, Val};
use crate::bottomless_bags::pool::{enter, flags, sale_flag, Tier, NAME, TIERS};
use crate::bottomless_bags::window::{label, names, patch, patch_file, texts, ENTRY, MESSAGES, PARTS, PREFIX, SAY, TEXTS};
use crate::bottomless_bags::{PLAYERS, REFILLS, SETTING};
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::difficulty::hook::ACTOR_INFO;
use crate::logic_items::ItemId;
use crate::modpack::Host;
use crate::msbt::{self, Msbt};
use crate::now_playing::{PACKS, SCHEDULER};
use crate::pickup_tiers::next_of;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc;
use crate::search::{explore, Search};
use crate::settings::{Settings, Value};
use crate::shelf::hook::{edit, Sold, DEEP, FLOW, GRANTS, NAME as SELECTED};
use crate::slice::data::Data;
use crate::slice::edit::{build_for, Built};
use crate::slice::generate::{generate_data, GenOpts, Generated};
use crate::slice::logic::world_with;
use crate::slice::support::{plan, Plan};
use crate::start_items::give::Kit;
use crate::world::{Placement, World};

fn of(separate: bool, chus: bool, more: &[(&str, Value)]) -> Settings {
    let mut s: Settings = Settings::default();
    s.set(SETTING, Value::Bool(true)).unwrap();
    s.set(crate::separate_bags::SETTING, Value::Bool(separate)).unwrap();
    s.set(crate::bombchu_bag::SETTING, Value::s(if chus { "one" } else { "off" })).unwrap();
    for (k, v) in more {
        s.set(k, v.clone()).unwrap();
    }
    s
}

fn roll(s: &Settings, n: usize) -> Generated {
    let d: Data = Data::load().unwrap();
    generate_data(&d, s, &format!("bottomless bags {n}"), &GenOpts::default()).unwrap_or_else(|e| panic!("seed {n}: {e}"))
}

fn count(g: &Generated, item: &str) -> usize {
    g.seed_file.placements.values().filter(|i| i.as_str() == item).count()
}

fn root() -> Option<PB> {
    let p: PB = ootrr_game::test_romfs::path();
    p.join("Pack").join("ZsDic.pack.zs").is_file().then_some(p)
}

fn all() -> Vec<&'static Tier> {
    TIERS.iter().collect()
}

#[test]
fn each_tier_has_the_refill_and_text_of_its_own_bag() {
    assert_eq!(TIERS.map(|t| t.flag), REFILLS.map(|r| r.flag));
    let used: BS<&str> = TIERS.iter().flat_map(|t| [t.flag, t.seen]).collect();
    assert_eq!(used.len(), 2 * TIERS.len());
    let d: Data = Data::load().unwrap();
    let apart: Data = crate::separate_bags::with(d.clone(), true);
    for (t, [say, caption]) in TIERS.iter().zip(TEXTS) {
        assert_eq!((d.family(t.item(false)), apart.family(t.item(true))), (t.family(false), t.family(true)), "{}", t.flag);
        assert!(say.starts_with("You found a Bottomless ") && caption.contains("without") && !caption.contains(';'));
    }
}

fn pools(part: usize) {
    let (separate, chus): (bool, bool) = (part & 1 == 1, part & 2 == 2);
    let s: Settings = of(separate, chus, &[]);
    let mut off: Settings = s.clone();
    off.set(SETTING, Value::Bool(false)).unwrap();
    let (on, off): (Generated, Generated) = (roll(&s, part), roll(&off, part));
    assert_eq!(on.seed_file.placements.len(), off.seed_file.placements.len());
    let mut more: usize = 0;
    for t in &TIERS {
        let want: usize = usize::from(t.family.is_some() || chus);
        let item: &str = t.item(separate);
        assert_eq!(count(&on, item), count(&off, item) + want, "{item} separate {separate} bombchu bag {chus}");
        more += want;
    }
    assert_eq!(more, if chus { 6 } else { 5 });
}

parts!(
    pools,
    every_bag_gets_one_more_copy_part_0 = 0,
    every_bag_gets_one_more_copy_part_1 = 1,
    every_bag_gets_one_more_copy_part_2 = 2,
    every_bag_gets_one_more_copy_part_3 = 3,
);

#[test]
fn with_the_setting_off_nothing_of_it_is_planned() {
    let p: Plan = plan(&Settings::default()).unwrap();
    assert!(!p.bottomless_bags && crate::bottomless_bags::pool::wanted(&p).is_empty());
    assert!(p.logic().iter().all(|(k, _)| *k != crate::bottomless_bags::pool::LOGIC));
    assert_eq!(sale_flag("BombBag"), None);
    let _on: crate::bottomless_bags::pool::Scope = enter(true);
    assert_eq!((sale_flag("BombBag"), sale_flag("Quiver"), sale_flag("Bow")), (Some(TIERS[2].flag), Some(TIERS[0].flag), Some(TIERS[0].flag)));
    assert_eq!(sale_flag("Wallet"), None);
}

fn reached(s: &Settings, bags: usize) -> BS<String> {
    let d: Data = Data::load().unwrap();
    let w: World = world_with(&d, &plan(s).unwrap().logic()).unwrap();
    let bag: ItemId = w.item(crate::bombchu_bag::ITEM).unwrap();
    let mut have: Vec<ItemId> = (0..w.items.len()).filter(|i| !w.items.names[*i].contains("Bombchu")).flat_map(|i| std::iter::repeat_n(i, 100)).collect();
    have.extend(std::iter::repeat_n(bag, bags));
    let e: Search = explore(&w, &Placement::new(w.locs.len()), &have);
    (0..w.locs.len()).filter(|l| e.loc_access(*l)).map(|l| w.locs[l].name.clone()).collect()
}

#[test]
fn a_bottomless_bombchu_bag_is_a_bombchu_supply_without_a_shop() {
    let spot: &str = "Ganons Castle Spirit Trial Invisible Chest";
    let on: Settings = of(false, true, &[(crate::chu_drops::SETTING, Value::Bool(false))]);
    let mut off: Settings = on.clone();
    off.set(SETTING, Value::Bool(false)).unwrap();
    let (one, two): (BS<String>, BS<String>) = (reached(&on, 1), reached(&on, 2));
    assert!(!one.contains(spot), "one bag without a shop is no supply");
    assert!(two.contains(spot) && two.is_superset(&one), "two bags are a supply");
    assert_eq!(reached(&off, 2), one, "without the setting a second bag is no supply");
}

#[test]
fn bags_owned_at_the_start_count_toward_the_bottomless_one() {
    let lit = |s: &Settings, skipped: &[&str], put: &[(&str, &str)]| -> Vec<String> {
        let mut g: Generated = roll(s, 0);
        for (l, i) in put {
            g.seed_file.placements.insert(l.to_string(), i.to_string());
        }
        let kit: Kit = crate::start_items::give::read(s, &mut Vec::new());
        flags(&g.seed_file, &plan(s).unwrap(), &kit, skipped).unwrap().into_iter().filter(|x| x.1).map(|x| x.0).collect()
    };
    assert!(lit(&of(false, true, &[]), &[], &[]).is_empty());
    let big: Settings = of(false, true, &[("starting_items", Value::set(&["biggest_quiver"]))]);
    assert_eq!(lit(&big, &[], &[]), [TIERS[0].seen]);
    let spot: &str = "LW Gift from Saria";
    assert_eq!(lit(&big, &[spot], &[(spot, "Bow")]), [TIERS[0].flag, TIERS[0].seen]);
    let apart: Settings = of(true, true, &[("starting_items", Value::set(&["biggest_quiver"]))]);
    assert_eq!(lit(&apart, &[], &[]), [TIERS[0].seen]);
    assert_eq!(lit(&of(false, true, &[]), &[spot], &[(spot, crate::bombchu_bag::ITEM)]), [TIERS[5].seen]);
}

fn text(k: &Kind, key: &str) -> String {
    match k.params().and_then(|c| c.get(key)) {
        Some(Val::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

fn window(f: &Flow, name: &str, lit: &mut BS<String>) -> Vec<String> {
    let mut at: u16 = f.entries.iter().find(|e| e.name == ENTRY).unwrap().main;
    let mut out: Vec<String> = Vec::new();
    for _ in 0..500 {
        if at == NONE {
            return out;
        }
        let k: &Kind = &f.events[usize::from(at)].kind;
        at = match k {
            Kind::Switch { actor, query, cases, .. } => {
                let yes: bool = match f.actors[usize::from(*actor)].queries[usize::from(*query)].as_str() {
                    "EventQueryIsGameDataString64" => text(k, "Value") == name,
                    "EventQueryIsGameDataBool" => lit.contains(&text(k, "GameDataName")),
                    _ => true,
                };
                cases.iter().find(|c| c.val == u32::from(!yes)).unwrap().ev
            }
            Kind::Action { next, .. } => {
                if !text(k, "MessageId").is_empty() {
                    out.push(text(k, "MessageId"));
                }
                if !text(k, "GameDataName").is_empty() {
                    lit.insert(text(k, "GameDataName"));
                }
                *next
            }
            Kind::Sub { next, entry, .. } => {
                if entry == crate::bottomless_bags::window::DEFAULT {
                    out.push("default".to_string());
                }
                *next
            }
            _ => panic!("unexpected event"),
        };
    }
    panic!("the get window loops")
}

fn check_window(f: &Flow, parts: &[&str], tiers: &[&Tier]) {
    for t in tiers {
        for n in names(t).unwrap() {
            let mut lit: BS<String> = BS::new();
            assert_eq!(window(f, &n, &mut lit), ["default"], "{n}: the largest bag keeps its own text");
            assert_eq!(lit, BS::from([t.seen.to_string()]), "{n}");
            let want: Vec<String> = parts.iter().map(|p| format!("{SAY}:{}", label(t, p))).collect();
            assert_eq!(window(f, &n, &mut lit), want, "{n}: the next one is bottomless");
            assert_eq!(lit, BS::from([t.seen.to_string(), t.flag.to_string()]), "{n}");
        }
    }
    for n in ["Item_BombBag_Medium", "Item_Hookshot", "Item_BombchuBundle_Large", ""] {
        let mut lit: BS<String> = BS::new();
        assert_eq!(window(f, n, &mut lit), ["default"], "{n}");
        assert!(lit.is_empty(), "{n}");
    }
}

#[test]
fn the_second_largest_bag_shows_the_bottomless_text_and_sets_its_flag() {
    let Some(r) = root() else { return };
    let mut rf: Romfs = Romfs::open(&r).unwrap();
    let raw: Vec<u8> = rf.read_zs(WINDOW_FILE).unwrap();
    for short in [false, true] {
        let mut b: Bf = Bf::parse(&raw).unwrap();
        if short {
            crate::short_get::patch(&mut b, &[]).unwrap();
        }
        let before: Flow = b.flows[0].clone();
        assert!(!patch(&mut b.flows[0], &[]).unwrap() && b.flows[0] == before, "no bag, no edit");
        patch_file(&mut b, &all()).unwrap();
        assert!(patch_file(&mut b, &all()).is_err(), "a second patch is refused");
        let back: Bf = Bf::parse(&b.write().unwrap()).unwrap();
        check_window(&back.flows[0], if short { &PARTS[..1] } else { &PARTS }, &all());
    }
}

fn after_grant(shop: &Flow, get: &Flow, grant: usize, name: &str, lit: &mut BS<String>) -> Vec<String> {
    let end: u16 = GRANTS[grant].2;
    let mut at: u16 = next_of(&shop.events[GRANTS[grant].0].kind).unwrap();
    let mut back: Vec<u16> = Vec::new();
    let mut target: String = String::new();
    let mut out: Vec<String> = Vec::new();
    for _ in 0..500 {
        if at == end {
            return out;
        }
        if at == NONE {
            at = back.pop().unwrap();
            continue;
        }
        let k: &Kind = &shop.events[usize::from(at)].kind;
        at = match k {
            Kind::Switch { cases, .. } => {
                let yes: bool = text(k, "GameDataName") == SELECTED && text(k, "Value") == name;
                cases.iter().find(|c| c.val == u32::from(!yes)).unwrap().ev
            }
            Kind::Action { next, .. } => {
                if text(k, "SrcGameDataName") == SELECTED {
                    assert_eq!(text(k, "DstGameDataName"), crate::pickup_tiers::NAME);
                    target = name.to_string();
                }
                *next
            }
            Kind::Sub { next, flow, entry, .. } if flow.is_empty() => {
                back.push(*next);
                shop.entries.iter().find(|e| e.name == *entry).unwrap().main
            }
            Kind::Sub { next, flow, entry, .. } => {
                assert_eq!((flow.as_str(), entry.as_str()), (crate::bottomless_bags::window::FLOW, ENTRY));
                out.extend(window(get, &target, lit));
                *next
            }
            _ => panic!("unexpected event"),
        };
    }
    panic!("the grant does not end")
}

#[test]
fn each_shop_purchase_of_a_largest_bag_counts_once() {
    let Some(r) = root() else { return };
    let mut rf: Romfs = Romfs::open(&r).unwrap();
    let mut b: Bf = Bf::parse(&rf.read_zs(WINDOW_FILE).unwrap()).unwrap();
    patch_file(&mut b, &all()).unwrap();
    let get: &Flow = &b.flows[0];
    let raw: Vec<u8> = rf.read_zs(FLOW).unwrap();
    let _on: crate::bottomless_bags::pool::Scope = enter(true);
    for separate in [false, true] {
        let sold: Vec<Sold> = TIERS.iter().enumerate().map(|(i, t)| Sold { family: t.family(separate).unwrap_or(t.item), shelves: vec![vec![format!("S.{i}")]] }).collect();
        let shop: Flow = Bf::parse(&edit(&raw, &sold, &[], false).unwrap()).unwrap().flows[0].clone();
        for t in &TIERS {
            let name: &str = match t.family(separate) {
                Some(f) => crate::progressive::owners(f).unwrap().last().unwrap(),
                None => crate::bombchu_bag::ACTOR,
            };
            let (seen, both): (BS<String>, BS<String>) = (BS::from([t.seen.to_string()]), BS::from([t.seen.to_string(), t.flag.to_string()]));
            let deep: Vec<String> = PARTS.iter().map(|p| format!("{SAY}:{}", label(t, p))).collect();
            for first in 1..GRANTS.len() {
                let mut lit: BS<String> = BS::new();
                assert_eq!(window(get, name, &mut lit), ["default"], "{name}: the first purchase scene opens the window");
                assert!(after_grant(&shop, get, first, name, &mut lit).is_empty(), "{name}: its grant does not open it again");
                assert_eq!(lit, seen, "{name}");
                assert_eq!(after_grant(&shop, get, 0, name, &mut lit), deep, "{name}: the repeat purchase is bottomless");
                assert_eq!(lit, both, "{name}");
            }
            let mut lit: BS<String> = BS::new();
            assert_eq!(after_grant(&shop, get, 0, name, &mut lit), ["default"], "{name}");
            assert_eq!(lit, seen, "{name}: a repeat purchase can be the first largest bag");
        }
        let mut lit: BS<String> = BS::new();
        assert!(after_grant(&shop, get, 0, "Item_BombBag_Medium", &mut lit).is_empty() && lit.is_empty());
    }
}

#[test]
fn every_language_gets_both_lines_of_every_bag() {
    let Some(r) = root() else { return };
    let mut rf: Romfs = Romfs::open(&r).unwrap();
    for l in crate::hints::languages(&rf).unwrap() {
        let out: Vec<u8> = texts(&rf.read_zs(&l).unwrap()).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&sarc::parse(&out).unwrap(), MESSAGES).unwrap().data).unwrap();
        for t in &TIERS {
            for p in PARTS {
                assert!(m.find(&label(t, p)).is_some(), "{l} {}", label(t, p));
            }
        }
    }
}

#[test]
fn a_built_mod_carries_every_bottomless_bag() {
    let Some(r) = root() else { return };
    let more: [(&str, Value); 5] = [
        ("shuffle_chests", Value::s("all")),
        ("shuffle_pots", Value::s("all")),
        ("shuffle_freestanding_items", Value::s("all")),
        (crate::slice::skulls::SETTING, Value::s(crate::slice::skulls::ALL)),
        ("shuffle_shops", Value::s("deals_4")),
    ];
    let mut g: Generated = roll(&of(true, true, &more), 0);
    let mut cost: i32 = 0;
    for item in ["Bomb Bag", crate::bombchu_bag::ITEM] {
        let shelf: String = g.seed_file.placements.iter().find(|(l, i)| crate::shops::is_loc(l) && !i.starts_with("Buy ") && TIERS.iter().all(|t| t.item(true) != i.as_str())).map(|x| x.0.clone()).unwrap();
        let from: String = g.seed_file.placements.iter().find(|(l, i)| !crate::shops::is_loc(l) && i.as_str() == item).map(|x| x.0.clone()).unwrap();
        let was: String = g.seed_file.placements.insert(shelf.clone(), item.to_string()).unwrap();
        g.seed_file.placements.insert(from, was);
        g.seed_file.shops.get_mut(&shelf).unwrap().item = item.to_string();
        cost = i32::try_from(g.seed_file.shops[&shelf].price).unwrap();
    }
    let load: PB = std::env::temp_dir().join("ootrr-bottomless-bags");
    let _ = std::fs::remove_dir_all(&load);
    std::fs::create_dir_all(&load).unwrap();
    let b: Built = build_for(&g.seed_file, &r, &load, "bb", Host::Eden).unwrap();
    let mut rf: Romfs = Romfs::open(&r).unwrap();
    let file = |rf: &mut Romfs, path: &str| -> Vec<u8> {
        let at: PB = path.split('/').fold(b.root.join("romfs"), |a, x| a.join(x));
        rf.zs.decompress(&std::fs::read(&at).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
    };
    let list: Byml = Byml::parse(&file(&mut rf, LIST)).unwrap();
    let bools: &[Node] = list.root.get("Data").unwrap().get("Bool").unwrap().as_arr().unwrap();
    for t in &TIERS {
        for f in [t.flag, t.seen] {
            assert_eq!(bools.iter().filter(|n| n.get("Hash") == Some(&Node::U32(hash(f)))).collect::<Vec<&Node>>(), [&row_with(f, false)], "{f}");
        }
    }
    let info: Byml = Byml::parse(&file(&mut rf, ACTOR_INFO)).unwrap();
    let old: Byml = rf.read_byml(ACTOR_INFO).unwrap();
    for p in PLAYERS {
        assert!(crate::qol::bunny::heap_of(&info, p).unwrap() >= crate::qol::bunny::heap_of(&old, p).unwrap() + crate::bottomless_bags::HEAP_EXTRA, "{p}");
    }
    for p in PACKS {
        let raw: Vec<u8> = file(&mut rf, p);
        let graph: Vec<u8> = sarc::get(&sarc::parse(&raw).unwrap(), SCHEDULER).unwrap().data.clone();
        assert!(crate::bottomless_bags::patch_graph(&graph).is_err(), "{p} has no refill graph");
    }
    let flow: Bf = Bf::parse(&file(&mut rf, WINDOW_FILE)).unwrap();
    assert!(flow.flows[0].events.iter().any(|e| e.name.starts_with(PREFIX)));
    let shown: usize = flow.flows[0].events.iter().filter(|e| text(&e.kind, "MessageId").contains("OOTRR_Bottomless_")).count();
    assert!(shown >= TIERS.len(), "{shown} bottomless lines");
    let shop: Bf = Bf::parse(&file(&mut rf, crate::shelf::hook::FLOW)).unwrap();
    assert!(shop.flows[0].events.iter().any(|e| text(&e.kind, "GameDataName") == TIERS[2].flag), "the shelf stays open for the bottomless bag");
    assert!(shop.flows[0].events.iter().any(|e| text(&e.kind, "GameDataName") == TIERS[5].flag), "so does the shelf of the Bombchu Bag");
    assert!(shop.flows[0].entries.iter().any(|e| e.name == DEEP));
    assert!(crate::flow_extra::analyzed::worked(&mut rf, &b.root.join("romfs")).unwrap().is_none(), "the shop loads the get window it calls");
    let chus: String = crate::shelf::shelf_name(crate::bombchu_bag::ACTOR, cost);
    let pack: Vec<u8> = file(&mut rf, &crate::pickup_pack::pack_of(&chus));
    let pouch: Byml = Byml::parse(&sarc::get(&sarc::parse(&pack).unwrap(), &crate::pickup_pack::actor::pouch_file(&chus)).unwrap().data).unwrap();
    assert!(format!("{:?}", pouch.root).contains(&format!("/{}.engine__actor__ActorParam", crate::bombchu_bag::ACTOR)), "the shop names the shelf by the bag: {:?}", pouch.root);
    for l in crate::hints::languages(&rf).unwrap() {
        let raw: Vec<u8> = file(&mut rf, &l);
        let m: Msbt = msbt::parse(&sarc::get(&sarc::parse(&raw).unwrap(), MESSAGES).unwrap().data).unwrap();
        assert!(TIERS.iter().all(|t| m.find(&label(t, PARTS[0])).is_some()), "{l}");
    }
    let table: Rst = Rst::parse(&file(&mut rf, rsizetable::TABLE_PATH)).unwrap();
    let vanilla: Rst = rsizetable::load(&mut rf).unwrap();
    for p in PACKS.iter().map(|p| p.to_string()).chain([LIST.to_string(), WINDOW_FILE.to_string()]) {
        let k: &str = p.trim_end_matches(".zs");
        let (new, was): (Option<u32>, Option<u32>) = (table.get(&p).or(table.get(k)), vanilla.get(&p).or(vanilla.get(k)));
        assert!(new.is_some() && new > was, "{p}: {was:?} -> {new:?}");
    }
    assert!(g.report.contains(NAME), "the report says which copies were added");
    let _ = std::fs::remove_dir_all(&load);
}
