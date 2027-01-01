use std::collections::BTreeSet as BS;
use std::path::PathBuf as PB;

use super::layout::{FOOL_PANE, GROUP_PANE, HERO_PANE, LOCATION_BUIL};
use super::*;
use crate::ainb::build::Slot;
use crate::ainb::{audit, Ainb};
use crate::bfevfl::{Bf, Event, Flow, Kind, Val};
use crate::byml::{Byml, Node};
use crate::flair::{buil, hud};
use crate::hints::area::AREAS;
use crate::sarc::{self, Entry};

const STONE_LABELS: [&str; 40] = [
    "GOSSIP_DEATH_MOUNTAIN_CRATER_01",
    "GOSSIP_DEATH_MOUNTAIN_CRATER_02",
    "GOSSIP_DEATH_MOUNTAIN_TRAIL_01",
    "GOSSIP_DEATH_MOUNTAIN_TRAIL_02",
    "GOSSIP_DESERT_COLOSSUS_01",
    "GOSSIP_DODONGO_CAVERN_01",
    "GOSSIP_GERUDO_VALLEY_01",
    "GOSSIP_GORON_CITY_01",
    "GOSSIP_GORON_CITY_02",
    "GOSSIP_GRAVEYARD_01",
    "GOSSIP_HYRULE_CASTLE_01",
    "GOSSIP_HYRULE_CASTLE_02",
    "GOSSIP_HYRULE_CASTLE_03",
    "GOSSIP_HYRULE_FIELD_01",
    "GOSSIP_HYRULE_FIELD_02",
    "GOSSIP_HYRULE_FIELD_03",
    "GOSSIP_HYRULE_FIELD_04",
    "GOSSIP_HYRULE_MARKET_01",
    "GOSSIP_HYRULE_MARKET_02",
    "GOSSIP_HYRULE_MARKET_03",
    "GOSSIP_HYRULE_MARKET_04",
    "GOSSIP_KAKARIKO_VILLAGE_01",
    "GOSSIP_KOKIRI_FOREST_01",
    "GOSSIP_KOKIRI_FOREST_02",
    "GOSSIP_KOKIRI_FOREST_03",
    "GOSSIP_KOKIRI_FOREST_04",
    "GOSSIP_LAKE_HYLIA_01",
    "GOSSIP_LAKE_HYLIA_02",
    "GOSSIP_LAKE_HYLIA_03",
    "GOSSIP_LOST_WOOD_01",
    "GOSSIP_LOST_WOOD_02",
    "GOSSIP_SACRED_FOREST_MEADOW_01",
    "GOSSIP_SACRED_FOREST_MEADOW_02",
    "GOSSIP_SACRED_FOREST_MEADOW_03",
    "GOSSIP_ZORA_DOMAIN_01",
    "GOSSIP_ZORA_FOUNTAIN_01",
    "GOSSIP_ZORA_FOUNTAIN_02",
    "GOSSIP_ZORA_RIVER_01",
    "GOSSIP_ZORA_RIVER_02",
    "GOSSIP_ZORA_RIVER_03",
];

pub(super) fn romfs() -> Option<Romfs> {
    let p: PB = ootrr_game::test_romfs::path();
    if !p.join("Pack/ZsDic.pack.zs").is_file() {
        eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(Romfs::open(&p).unwrap())
}

fn told(list: &[(usize, Said)]) -> Vec<(String, Said)> {
    let mut out: Vec<(String, Said)> = STONE_LABELS.iter().map(|l| (l.to_string(), Said::Joke("They say nothing."))).collect();
    for (i, s) in list {
        out[*i].1 = s.clone();
    }
    out
}

fn sample() -> Vec<(String, Said)> {
    told(&[
        (0, Said::Hero("Hyrule Castle".to_string())),
        (7, Said::Fool("the Deku Tree".to_string())),
        (22, Said::Hero("the Temple of Time".to_string())),
        (39, Said::Hero("Hyrule Castle".to_string())),
    ])
}

fn all_pins() -> BM<&'static str, Badge> {
    PINS.iter().enumerate().map(|(i, (_, p))| (*p, if i % 2 == 0 { Badge::Hero } else { Badge::Fool })).collect()
}

fn read_zs(rf: &mut Romfs, outs: &[Out], path: &str) -> Vec<u8> {
    let hits: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
    assert_eq!(hits.len(), 1, "{path}");
    let raw: Vec<u8> = rf.zs.decompress(&hits[0].z).unwrap();
    assert_eq!(raw.len(), hits[0].new, "{path}");
    raw
}

#[test]
fn feat_every_hint_area_has_a_pin_but_the_four_the_map_does_not_show() {
    let bare: Vec<&str> = AREAS.iter().map(|a| a.0).filter(|a| pin_of(a).is_none()).collect();
    assert_eq!(bare, ["the Temple of Time", "the area outside Ganon's Castle", "the Gerudo Training Ground", "Ganon's Castle"]);
    let areas: BS<&str> = AREAS.iter().map(|a| a.0).collect();
    assert!(PINS.iter().all(|(a, _)| areas.contains(a)));
    assert_eq!(PINS.iter().map(|p| p.1).collect::<BS<&str>>().len(), PINS.len());
    assert_eq!(flag_name("Pa_Castle_00"), "Ootrr_MapHint_Pa_Castle_00");
    assert!(PINS.iter().all(|p| flag_name(p.1).len() <= crate::ap::saved::MAX_NAME));
}

#[test]
fn feat_only_hero_and_foolish_hints_of_pinned_areas_mark_the_map() {
    let ms: Vec<Mark> = marks(&sample()).unwrap();
    let want: [Mark; 3] = [
        Mark { stone: 0, pin: "Pa_Castle_00", badge: Badge::Hero },
        Mark { stone: 7, pin: "Pa_DekuTree_00", badge: Badge::Fool },
        Mark { stone: 39, pin: "Pa_Castle_00", badge: Badge::Hero },
    ];
    assert_eq!(ms, want);
    assert_eq!(badges(&ms).unwrap().len(), 2);
    assert!(marks(&told(&[])).unwrap().is_empty());
    assert!(marks(&sample()[..39]).is_err());
    let both: Vec<(String, Said)> = told(&[(1, Said::Hero("Lake Hylia".to_string())), (2, Said::Fool("Lake Hylia".to_string()))]);
    assert!(badges(&marks(&both).unwrap()).is_err());
}

#[test]
fn feat_real_romfs_the_stones_are_numbered_as_the_game_numbers_them() {
    let Some(mut rf) = romfs() else { return };
    let f: String = crate::hints::languages(&rf).unwrap().into_iter().next().unwrap();
    let es: Vec<Entry> = sarc::parse(&rf.read_zs(&f).unwrap()).unwrap();
    let text: &Entry = sarc::get(&es, "EventFlowMsg/GossipStone.msbt").unwrap();
    assert_eq!(crate::hints::labels(&crate::msbt::parse(&text.data).unwrap()), STONE_LABELS);

    let pack: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/Npc_EventStarter.pack.zs").unwrap()).unwrap();
    let root: &Entry = sarc::get(&pack, "AI/Npc_EventStarter.event.root.ainb").unwrap();
    let a: Ainb = Ainb::parse(&root.data).unwrap();
    let sp: usize = u32::from_le_bytes(root.data[0x24..0x28].try_into().unwrap()) as usize;
    let mut seen: BM<String, u32> = BM::new();
    for label in STONE_LABELS {
        let needle: Vec<u8> = label.bytes().chain([0]).collect();
        let pos: usize = root.data[sp..].windows(needle.len()).position(|w| w == needle.as_slice()).unwrap();
        let rel: [u8; 4] = (pos as u32).to_le_bytes();
        let at: usize = root.data[..sp]
            .windows(16)
            .position(|w| {
                if w[12..16] != rel {
                    return false;
                }
                let c: usize = u32::from_le_bytes(w[0..4].try_into().unwrap()) as usize;
                c < a.els.len() && a.el_name(c) == "ExecuteEventSetQueryValue"
            })
            .unwrap();
        let child: usize = u32::from_le_bytes(root.data[at..at + 4].try_into().unwrap()) as usize;
        let slots: [Vec<Slot>; 3] = a.slots(child);
        let slot: &Slot = slots[0].iter().chain(slots[1].iter()).find(|s| s.name == "Value").unwrap();
        seen.insert(label.to_string(), u32::from_le_bytes(slot.val.clone().try_into().unwrap()));
    }
    let want: BM<String, u32> = STONE_LABELS.iter().enumerate().map(|(i, l)| (l.to_string(), i as u32)).collect();
    assert_eq!(seen, want);
}

#[test]
fn feat_real_romfs_the_region_box_holds_two_hidden_icons_pinned_below_the_ribbon() {
    let Some(mut rf) = romfs() else { return };
    let raw: Vec<u8> = rf.read_zs(hud::BLARC_PATH).unwrap();
    let old: Vec<Entry> = sarc::parse(&raw).unwrap();
    let new: Vec<Entry> = sarc::parse(&layout::patch_blarc(&raw).unwrap()).unwrap();
    assert_eq!(old.len(), new.len());
    let mut n: usize = 0;
    for (o, e) in old.iter().zip(&new) {
        assert_eq!(o.name, e.name);
        if e.name != LOCATION_BUIL {
            assert!(o.data == e.data || e.name == hud::BUIL_NAME, "{}", e.name);
            continue;
        }
        n += 1;
        let first: usize = buil::pane_names(&o.data).unwrap().len();
        let group: buil::PaneView = buil::pane_view(&e.data, GROUP_PANE.0).unwrap();
        assert_eq!((group.idx, group.parent, group.pos, group.end as usize), (first, 1, (0.0, -92.0), first + 3));
        assert_eq!(buil::pane_view(&e.data, "N_All_00").unwrap().end as usize, first + 3);
        let collect: usize = buil::pane_view(&o.data, "N_Collect_00").unwrap().idx;
        let moved: Vec<Option<(usize, u8)>> = buil::anim_targets(&e.data, "Variation").unwrap().iter().map(|t| buil::pane_of_target(t)).collect();
        assert!(moved.contains(&Some((collect, buil::MOVE_Y_TARGET))) && !moved.contains(&Some((first, buil::MOVE_Y_TARGET))));
        for (k, (pane, badge, cy)) in [(HERO_PANE.0, Badge::Hero, hud::MAP_WOTH_CY), (FOOL_PANE.0, Badge::Fool, hud::MAP_FOOL_CY)].into_iter().enumerate() {
            let v: buil::PictureView = buil::picture_view(&e.data, pane).unwrap();
            assert_eq!((v.pane.idx, v.pane.parent as usize, v.pane.pos, v.pane.wh), (first + 1 + k, first, (195.0, 0.0), (135.0, 135.0)));
            assert_eq!(v.tex, hud::TEX_NAME);
            let (_, at): ((f32, f32), (f32, f32)) = hud::icon_uv(hud::MAP_BADGE_X, cy);
            assert!((v.uv_offset.0 - at.0).abs() < 1e-4 && (v.uv_offset.1 - at.1).abs() < 1e-4);
            assert!(!buil::pane_visible(&e.data, pane).unwrap(), "{pane} shows before a hint is read");
            let anim: &str = layout::anim_of(badge);
            assert_eq!(buil::anim_targets(&e.data, anim).unwrap(), vec![buil::pane_anim_target(first + 1 + k, buil::VIS_TARGET).unwrap().to_vec()]);
            let keys: Vec<(f32, f32)> = buil::visibility_keys(&e.data, anim).unwrap();
            assert_eq!((keys.first(), keys.last()), (Some(&(0.0, 0.0)), Some(&(1.0, 1.0))));
        }
        for p in buil::pane_names(&o.data).unwrap() {
            assert_eq!(buil::pane_visible(&o.data, &p).unwrap(), buil::pane_visible(&e.data, &p).unwrap(), "{p}");
        }
        assert!(layout::patch_location(&e.data).is_err());
    }
    assert_eq!(n, 4);
    let world: &Entry = old.iter().find(|e| e.name == "PaMapWorld_00.buil").unwrap();
    let parts: Vec<String> = buil::pane_names(&world.data).unwrap();
    for (_, p) in PINS {
        assert!(parts.iter().any(|n| n == p), "the world map has no {p}");
    }
    let menu: &Entry = old.iter().find(|e| e.name == "MapMenu_00.buil").unwrap();
    assert!(buil::pane_names(&menu.data).unwrap().iter().any(|n| n == menu::WORLD_PART));
}

fn flow_of(b: &Bf) -> &Flow {
    b.flows.iter().find(|f| f.name == flow::FLOW_NAME).unwrap()
}

fn talk_next(f: &Flow) -> u16 {
    match f.events.iter().find(|e| e.name == "Event18").unwrap().kind {
        Kind::Action { next, .. } => next,
        _ => panic!("the talk is not an action"),
    }
}

#[test]
fn feat_real_romfs_reading_a_stone_sets_only_the_flag_its_hint_names() {
    let Some(mut rf) = romfs() else { return };
    let vanilla: Vec<u8> = rf.read_zs(crate::hints::FLOW).unwrap();
    let raw: Vec<u8> = crate::hints::unmask(&vanilla).unwrap();
    let ms: Vec<Mark> = marks(&sample()).unwrap();
    let (before, after): (Bf, Bf) = (Bf::parse(&raw).unwrap(), Bf::parse(&flow::patch(&raw, &ms).unwrap()).unwrap());
    let (o, f): (&Flow, &Flow) = (flow_of(&before), flow_of(&after));
    let leave: u16 = talk_next(o);
    assert_eq!(f.events.len(), o.events.len() + 3);
    let sw: &Event = &f.events[talk_next(f) as usize];
    assert_eq!(sw.name, flow::SWITCH_NAME);
    let Kind::Switch { actor, query, cases, params: None } = &sw.kind else { panic!("no switch after the talk") };
    assert_eq!((f.actors[*actor as usize].name.as_str(), f.actors[*actor as usize].queries[*query as usize].as_str()), (flow::TALK_ACTOR, flow::STONE_QUERY));
    assert_eq!(cases.iter().map(|c| c.val).collect::<Vec<u32>>(), (0..=40).collect::<Vec<u32>>());
    for c in cases {
        let want: Option<&Mark> = ms.iter().find(|m| m.stone == c.val);
        let Some(m) = want else {
            assert_eq!(c.ev, leave, "stone {}", c.val);
            continue;
        };
        let Kind::Action { next, actor, act, params: Some(p) } = &f.events[c.ev as usize].kind else { panic!("stone {} sets nothing", c.val) };
        assert_eq!(*next, leave);
        assert_eq!((f.actors[*actor as usize].name.as_str(), f.actors[*actor as usize].actions[*act as usize].as_str()), ("GameDataActor", flow::SET_FLOAT));
        assert_eq!((p.get("GameDataName"), p.get("Index"), p.get("Value")), (Some(&Val::Str(flag_name(m.pin))), Some(&Val::Int(-1)), Some(&Val::Float(1.0))));
    }
    assert!(flow::patch(&after.write().unwrap(), &ms).is_err());

    let race: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/MiniGame_HorseRace.bfevfl.zs").unwrap()).unwrap();
    let mut vanilla_sets: usize = 0;
    for f in &race.flows {
        for e in &f.events {
            let Kind::Action { actor, act, params: Some(p), .. } = &e.kind else { continue };
            if f.actors[*actor as usize].actions[*act as usize] == flow::SET_FLOAT {
                assert!(matches!((p.get("GameDataName"), p.get("Index"), p.get("Value")), (Some(Val::Str(_)), Some(Val::Int(-1)), Some(Val::Float(_)))), "{p:?}");
                assert_eq!(p.items.len(), 3);
                vanilla_sets += 1;
            }
        }
    }
    assert!(vanilla_sets > 0);
}

type Shape = Vec<(usize, usize, String, bool, u32)>;

fn shape(a: &Ainb, i: usize) -> Shape {
    let s: [Vec<Slot>; 3] = a.slots(i);
    s.iter().enumerate().flat_map(|(g, v)| v.iter().map(move |x| (g, x.k, x.name.to_string(), x.src >= 0, x.flags))).collect()
}

#[test]
fn feat_real_romfs_every_badge_is_set_where_the_map_opens() {
    let Some(rf) = romfs() else { return };
    let raw: Vec<u8> = rf.read(menu::MAP_AINB).unwrap();
    let pins: BM<&'static str, Badge> = all_pins();
    let old: Ainb = Ainb::parse(&raw).unwrap();
    let a: Ainb = Ainb::parse(&menu::patch(&raw, &pins).unwrap()).unwrap();
    assert!(audit(&a).is_empty(), "{:?}", audit(&a));
    let first: usize = old.els.len();
    let members: usize = pins.keys().map(|p| visits_of(p).unwrap().len()).sum();
    let eithers: usize = pins.keys().filter(|p| visits_of(p).unwrap().len() == 2).count();
    assert_eq!((members, eithers), (31, 1));
    assert_eq!(a.els.len(), first + 1 + members + eithers + pins.len() * 4);

    let open: usize = a.find_els(menu::OPEN_NODE)[0];
    let root: usize = a.parent_of(open).unwrap().0;
    assert_eq!(a.el_type(root), crate::ainb::graft::SIMULTANEOUS);
    let kids: Vec<usize> = a.params[root].group(2).iter().map(|g| g.a as usize).collect();
    let was: Vec<usize> = old.params[root].group(2).iter().map(|g| g.a as usize).collect();
    assert_eq!(kids.iter().copied().filter(|k| *k < first).collect::<Vec<usize>>(), was);
    let at = |k: usize| -> usize { kids.iter().position(|x| *x == k).unwrap() };
    let stop: usize = old.find_els(menu::STOP_NODE)[0];
    let pick: usize = old.parent_of(old.parent_of(stop).unwrap().0).unwrap().0;
    assert!(at(open) < at(pick));
    let gates: Vec<usize> = kids[at(pick) + 1..at(pick) + 1 + pins.len()].to_vec();
    assert!(gates.iter().all(|k| *k >= first));
    let label = |k: usize| -> &str { a.s(a.params[root].group(2)[at(k)].b) };
    assert!(gates.iter().all(|k| label(*k) == label(pick)));

    let frame = |g: &Ainb, i: usize| -> (i16, Vec<u8>) { g.slots(i)[1].iter().find(|s| s.name == "Frame").map(|s| (s.src, s.val.clone())).unwrap() };
    let source = |i: usize, name: &str| -> usize { a.slots(i)[1].iter().find(|s| s.name == name).unwrap().src as usize };
    let zero: Vec<u8> = 0.0f32.to_le_bytes().to_vec();
    let counter: Ainb = Ainb::parse(&rf.read("Sequence/UpdateShortCutOpenHoldFrameCounter.module.ainb").unwrap()).unwrap();
    let get_like: Shape = shape(&counter, counter.find_els(menu::GET_NODE)[0]);
    let stops: Vec<usize> = old.find_els(menu::STOP_NODE);
    let linked: usize = stops.iter().copied().find(|&i| frame(&old, i).0 >= 0).unwrap();
    let still: usize = stops.iter().copied().find(|&i| frame(&old, i) == (-1, zero.clone())).unwrap();
    assert_eq!(old.el_type(pick), menu::BOOL_SELECTOR);

    let plus: Ainb = Ainb::parse(&rf.read(crate::flair::gameover::PLUS_MENU_AINB).unwrap()).unwrap();
    let either_like: usize = plus.find_els(menu::EITHER_NODE)[0];
    let member_like: usize = plus.slots(either_like)[1].iter().find(|s| s.name == "ValueA").unwrap().src as usize;
    let struct_like: usize = plus.slots(member_like)[1].iter().find(|s| s.name == "ParentStruct").unwrap().src as usize;
    let visits: usize = a.find_els(menu::STRUCT_NODE).into_iter().find(|&i| a.in_str(i, "GameDataFullName") == Some("IsVisitLocation")).unwrap();
    assert_eq!(shape(&a, visits), shape(&plus, struct_like));
    let mut read: Vec<usize> = Vec::new();

    for ((pin, badge), gate) in pins.iter().zip(gates) {
        assert_eq!(a.el_type(gate), menu::BOOL_SELECTOR, "{pin}");
        assert_eq!(shape(&a, gate), shape(&old, pick));
        assert_eq!(a.params[gate].pl, old.params[pick].pl);
        assert_eq!(a.params[gate].plugs[0].extra, old.params[pick].plugs[0].extra);

        let input: usize = source(gate, "Input");
        assert_eq!(a.params[gate].group(0)[0].a as usize, input);
        let want: &[&str] = visits_of(pin).unwrap();
        let found: Vec<usize> = match want.len() {
            1 => vec![input],
            _ => {
                assert_eq!(a.el_name(input), menu::EITHER_NODE);
                assert_eq!(shape(&a, input), shape(&plus, either_like));
                assert_eq!(a.params[input].pl, plus.params[either_like].pl);
                vec![source(input, "ValueA"), source(input, "ValueB")]
            }
        };
        assert_eq!(found.iter().map(|&i| a.in_str(i, "GameDataName").unwrap()).collect::<Vec<&str>>(), want);
        for m in found {
            assert_eq!(a.el_name(m), menu::MEMBER_NODE);
            assert_eq!(source(m, "ParentStruct"), visits);
            assert_eq!(shape(&a, m), shape(&plus, member_like));
            assert_eq!(a.params[m].pl, plus.params[member_like].pl);
            read.push(m);
        }

        let arms: Vec<(&str, usize)> = a.params[gate].group(2).iter().map(|g| (a.s(g.b), g.a as usize)).collect();
        let [("True", show), ("False", hide)] = arms[..] else { panic!("{pin}: {arms:?}") };
        let anim: &str = if *badge == Badge::Hero { "IsTitleMenu" } else { "IsVisibleInfo" };
        for (node, like) in [(show, linked), (hide, still)] {
            assert_eq!(a.el_name(node), menu::STOP_NODE);
            assert_eq!(a.in_str(node, "ScreenName"), Some("MapMenu_00"));
            assert_eq!(a.in_str(node, "AnimationName"), Some(format!("Pa_WorldMap_00/{pin}/{anim}").as_str()));
            assert_eq!(shape(&a, node), shape(&old, like));
            assert_eq!(a.params[node].pl, old.params[like].pl);
        }
        assert_eq!(frame(&a, hide), (-1, zero.clone()));
        let get: usize = source(show, "Frame");
        assert_eq!(a.in_str(get, "GameDataFullName"), Some(flag_name(pin).as_str()));
        assert_eq!(shape(&a, get), get_like);
    }
    let back: Vec<(usize, &str)> = a.params[visits].group(0).iter().map(|g| (g.a as usize, a.s(g.b))).collect();
    assert_eq!(back, read.into_iter().map(|m| (m, "Value")).collect::<Vec<(usize, &str)>>());
}

#[test]
fn feat_real_romfs_every_pin_waits_for_a_visited_flag_the_game_has() {
    assert!(visits_of("Pa_Nowhere_00").is_err());
    let all: Vec<&str> = PINS.iter().flat_map(|(_, p)| visits_of(p).unwrap().iter().copied()).collect();
    assert_eq!((all.len(), all.iter().copied().collect::<BS<&str>>().len()), (31, 31));

    let Some(mut rf) = romfs() else { return };
    let list: Byml = Byml::parse(&rf.read_zs(crate::chest_slot::LIST).unwrap()).unwrap();
    let rows = |kind: &str| -> Vec<Node> { list.root.get("Data").unwrap().get(kind).unwrap().as_arr().unwrap().to_vec() };
    let hash = |s: &str| -> Node { Node::U32(crate::ap::saved::hash(s)) };
    let bools: Vec<Node> = rows("Bool");
    let row: Node = rows("Struct").into_iter().find(|r| r.get("Hash") == Some(&hash(menu::VISIT))).unwrap();
    let members: &[Node] = row.get("DefaultValue").unwrap().as_arr().unwrap();
    for m in all {
        let full: Node = hash(&format!("{}.{m}", menu::VISIT));
        let member: &Node = members.iter().find(|x| x.get("Hash") == Some(&hash(m))).unwrap_or_else(|| panic!("no member {m}"));
        assert_eq!(member.get("Value"), Some(&full), "{m}");
        assert!(bools.iter().any(|b| b.get("Hash") == Some(&full)), "no saved flag {m}");
    }
}

#[test]
fn feat_real_romfs_a_seed_with_no_pinned_hint_changes_no_file() {
    let Some(mut rf) = romfs() else { return };
    let mut outs: Vec<Out> = Vec::new();
    stage(&mut rf, P::new("no work folder"), &mut outs, &[]).unwrap();
    stage(&mut rf, P::new("no work folder"), &mut outs, &told(&[(3, Said::Fool("Ganon's Castle".to_string()))])).unwrap();
    assert!(outs.is_empty());
}

#[test]
fn feat_real_romfs_the_badges_and_flair_share_their_files() {
    let Some(mut rf) = romfs() else { return };
    let work: &P = P::new("no work folder");
    let mut outs: Vec<Out> = vec![crate::staging::rewrite(&mut rf, crate::hints::FLOW, crate::hints::unmask).unwrap()];
    stage(&mut rf, work, &mut outs, &sample()).unwrap();
    assert_eq!(outs.iter().map(|o| o.path.clone()).collect::<BS<String>>(), sources().into_iter().collect::<BS<String>>());
    assert_eq!(outs.len(), 5);
    let sheet: Vec<u8> = outs.iter().find(|o| o.path == hud::BNTX_PATH).unwrap().z.clone();

    crate::flair::stage_tracking(&mut rf, work, &mut outs).unwrap();
    crate::flair::stage(&mut rf, work, &mut outs, 1, 2, &crate::flair::layout::shipped().unwrap()).unwrap();
    hud::stage_bntx(&mut rf, work, &mut outs).unwrap();
    assert!(outs.iter().find(|o| o.path == hud::BNTX_PATH).unwrap().z == sheet, "the sheet was drawn twice");
    crate::staging::once("staged", outs.iter().map(|o| o.path.as_str())).unwrap();

    let list: Byml = Byml::parse(&read_zs(&mut rf, &outs, crate::chest_slot::LIST)).unwrap();
    let game: Byml = Byml::parse(&rf.read_zs(crate::chest_slot::LIST).unwrap()).unwrap();
    let floats = |y: &Byml| -> Vec<Node> { y.root.get("Data").unwrap().get("Float").unwrap().as_arr().unwrap().to_vec() };
    let (now, was): (Vec<Node>, Vec<Node>) = (floats(&list), floats(&game));
    assert_eq!(now.len(), was.len() + 2);
    let keys = |n: &Node| -> Vec<String> {
        let Node::Map(m) = n else { panic!("a flag row is not a map") };
        m.iter().map(|x| x.0.clone()).collect()
    };
    let saved: &Node = was.iter().find(|r| r.get("SaveFileIndex") == Some(&Node::I32(0)) && r.get("ResetTypeValue") == Some(&Node::I32(8))).unwrap();
    for pin in ["Pa_Castle_00", "Pa_DekuTree_00"] {
        let row: &Node = now.iter().find(|r| r.get("Hash") == Some(&Node::U32(crate::ap::saved::hash(&flag_name(pin))))).unwrap();
        assert_eq!(row.get("DefaultValue"), Some(&Node::F32(0.0)));
        assert_eq!(keys(row), keys(saved));
    }

    let es: Vec<Entry> = sarc::parse(&read_zs(&mut rf, &outs, hud::BLARC_PATH)).unwrap();
    assert_eq!(es.iter().filter(|e| e.name == LOCATION_BUIL && buil::pane_view(&e.data, HERO_PANE.0).is_ok()).count(), 4);
    assert_eq!(es.iter().filter(|e| e.name == hud::PLAYER_STATUS_BUIL && buil::pane_view(&e.data, HERO_PANE.0).is_ok()).count(), 4);
}
