use crate::ainb::build::{Slot, Spec};
use crate::ainb::graft::{root, set_root};
use crate::ainb::{Ainb, Plug};
use crate::compass_tracker::layout::LOCAL_ANIM;
use crate::compass_tracker::menu::{Net, Op, Sig, BOOL_NODE};
use crate::compass_tracker::pins::live::{idle, stay};
use crate::error::{Error as E, Res};
use crate::flair::gameover::{check_and_write, str_val, MASTER_NODE, VISIBLE_NODE};
use crate::map_tracker::menu::{add_gate, OPEN_NODE, SCREEN};
use crate::progressive_compasses::{of_group, AreaItem};

pub const HUDS: [&str; 4] = ["Sequence/CloseHUD.module.ainb", "Sequence/OpenCloseUnuseUIForMenu.module.ainb", "Sequence/OpenCloseUnuseUIForEvent.module.ainb", "Sequence/Event.module.ainb"];
pub const PRO_NODE: &str = "SeqQueryIsProMode";
const WHO: &str = "region minimap";
const BOOL: usize = 1;
const STR: usize = 3;

pub const GATES: [(&str, &[&str]); 6] = [
    ("forest", &["KokiriForest_Child", "KokiriForest_Adult", "LostWood_Child", "LostWood_Adult", "SacredForestMeadow_Child", "SacredForestMeadow_Adult"]),
    ("mountain", &["DeathMountainTrail_Child", "DeathMountainTrail_Adult", "DeathMountainCrater_Child", "DeathMountainCrater_Adult", "GoronCity_Child", "GoronCity_Adult"]),
    ("water", &["ZoraRiver_Child", "ZoraRiver_Adult", "ZoraDomain_Child", "ZoraDomain_Adult", "ZoraDomain_Adult_Alternative", "ZoraFountain_Child", "ZoraFountain_Adult"]),
    ("kakariko", &["KakarikoVillage_Child", "KakarikoVillage_Adult", "KakarikoVillage_Adult_Alternative", "Graveyard_Child", "Graveyard_Adult"]),
    ("gerudo", &["GerudoValley_Child", "GerudoValley_Adult", "GerudoFortress_Adult", "HountedWasteland_Child", "HountedWasteland_Adult", "DesertColossus_Child", "DesertColossus_Adult"]),
    ("castle", &["HyruleField_Child", "HyruleField_Adult", "Market_Child", "Market_Adult", "HyruleCastle"]),
];

struct Gate {
    here: Sig,
    free: Sig,
}

fn map_flag(group: &str) -> Res<&'static str> {
    of_group(group, true).map(|a: &AreaItem| a.flag).ok_or_else(|| E::Msg(format!("{WHO}: no Map covers {group}")))
}

fn gate(n: &mut Net) -> Res<Gate> {
    let banc: usize = n.banc()?;
    let mut all: Vec<Sig> = Vec::new();
    let mut open: Vec<Sig> = Vec::new();
    for (group, bancs) in GATES {
        let scenes: Vec<Sig> = bancs.iter().map(|b| n.inside(banc, b)).collect::<Res<Vec<Sig>>>()?;
        let (here, map): (Sig, Sig) = (n.fold(Op::Or, scenes)?, n.flag(map_flag(group)?)?);
        let away: Sig = n.not(here)?;
        open.push(n.join(Op::Or, away, map)?);
        all.push(here);
    }
    Ok(Gate { here: n.fold(Op::Or, all)?, free: n.fold(Op::And, open)? })
}

fn see(n: &mut Net, v: Sig) -> Res<usize> {
    let (seed, screen): (String, Vec<u8>) = (n.seed(), str_val(&mut n.a, SCREEN));
    let s: Spec = Spec::node(VISIBLE_NODE, &seed).prop(BOOL, "ExecuteEveryFrame", vec![0; 4]);
    let s: Spec = match v {
        Sig::Is(b) => s.constant(BOOL, "IsVisible", u32::from(b).to_le_bytes().to_vec()),
        Sig::At(i) => s.linked(BOOL, "IsVisible", i, 0),
    };
    n.add(&s.constant(STR, "ScreenName", screen))
}

fn screens(a: &Ainb) -> Vec<usize> {
    a.find_els(VISIBLE_NODE).into_iter().filter(|i| a.in_str(*i, "ScreenName") == Some(SCREEN)).collect()
}

fn asked(a: &Ainb, i: usize) -> Res<Sig> {
    let all: [Vec<Slot>; 3] = a.slots(i);
    let s: &Slot = all[1].iter().find(|s| s.name == "IsVisible").ok_or_else(|| E::Msg(format!("{WHO}: a screen node has no answer")))?;
    Ok(usize::try_from(s.src).map_or_else(|_| Sig::Is(s.val.first() == Some(&1)), Sig::At))
}

fn gated(a: &Ainb) -> bool {
    let flags: Vec<&str> = GATES.iter().filter_map(|(g, _)| map_flag(g).ok()).collect();
    a.find_els(BOOL_NODE).into_iter().filter_map(|i| a.in_str(i, "GameDataFullName")).any(|f| flags.contains(&f))
}

pub fn hud(raw: &[u8]) -> Res<Vec<u8>> {
    let a: Ainb = Ainb::parse(raw)?;
    if gated(&a) {
        return Ok(raw.to_vec());
    }
    let old: Vec<usize> = screens(&a);
    if old.is_empty() {
        return Err(E::Msg(format!("{WHO}: no node shows {SCREEN}")));
    }
    let mut n: Net = Net::new(a);
    let free: Sig = gate(&mut n)?.free;
    for i in old {
        let was: Sig = asked(&n.a, i)?;
        let now: Sig = n.join(Op::And, was, free)?;
        let node: usize = see(&mut n, now)?;
        let users: Vec<(usize, usize)> = n.a.parents_of(i);
        if users.is_empty() {
            return Err(E::Msg(format!("{WHO}: nothing runs the screen node {i}")));
        }
        for (p, at) in users {
            n.a.params[p].plugs[at].a = node as u32;
        }
    }
    check_and_write(&n.a, WHO)
}

pub fn menu_show(raw: &[u8]) -> Res<Vec<u8>> {
    let a: Ainb = Ainb::parse(raw)?;
    if !screens(&a).is_empty() {
        return Ok(raw.to_vec());
    }
    let open: usize = a.find_els(OPEN_NODE).first().copied().ok_or_else(|| E::Msg(format!("{WHO}: nothing opens the map")))?;
    let (top, plug): (usize, usize) = a.parent_of(open)?;
    let at: usize = plug + 1 - usize::from(a.params[top].pl[2][1]);
    let mut n: Net = Net::new(a);
    let show: usize = see(&mut n, Sig::Is(true))?;
    let free: Sig = gate(&mut n)?.free;
    let local: usize = n.drive(LOCAL_ANIM.0, free)?;
    let b: u32 = n.a.pool.add("");
    for (i, node) in [show, local].into_iter().enumerate() {
        n.a.params[top].add_plug(2, at + i, Plug { a: node as u32, b, extra: Vec::new() })?;
    }
    check_and_write(&n.a, WHO)
}

fn mode(n: &mut Net, node: &str, out: &str) -> Res<Sig> {
    let seed: String = n.seed();
    Ok(Sig::At(n.add(&Spec::query(node, &seed).out(BOOL, out))?))
}

pub fn play(raw: &[u8]) -> Res<Vec<u8>> {
    let a: Ainb = Ainb::parse(raw)?;
    if !screens(&a).is_empty() {
        return Ok(raw.to_vec());
    }
    let old: usize = root(&a).ok_or_else(|| E::Msg(format!("{WHO}: the play graph has no root")))?;
    let mut n: Net = Net::new(a);
    let g: Gate = gate(&mut n)?;
    let (pro, master): (Sig, Sig) = (mode(&mut n, PRO_NODE, "IsProMode")?, mode(&mut n, MASTER_NODE, "IsProMasterMode")?);
    let bare: Sig = n.join(Op::Or, pro, master)?;
    let full: Sig = n.not(bare)?;
    let (Sig::At(here), Sig::At(free), Sig::At(show)) = (g.here, g.free, n.join(Op::And, g.free, full)?) else {
        return Err(E::Msg(format!("{WHO}: the overworld cannot be told from other maps")));
    };
    let (yes, no): (usize, usize) = (see(&mut n, Sig::Is(true))?, see(&mut n, Sig::Is(false))?);
    let seed: String = n.seed();
    let pick: usize = add_gate(&mut n.a, &seed, show, yes, no)?;
    let hold: usize = stay(&mut n)?;
    let (own, rest): (usize, usize) = (n.together(&[pick, hold])?, idle(&mut n)?);
    let seed: String = n.seed();
    let live: usize = add_gate(&mut n.a, &seed, here, own, rest)?;
    let (icons, hold): (usize, usize) = (n.stop(LOCAL_ANIM.0, true)?, stay(&mut n)?);
    let (back, rest): (usize, usize) = (n.together(&[icons, hold])?, idle(&mut n)?);
    let seed: String = n.seed();
    let local: usize = add_gate(&mut n.a, &seed, free, back, rest)?;
    let top: usize = n.together(&[old, live, local])?;
    set_root(&mut n.a, top)?;
    check_and_write(&n.a, WHO)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap as BM, BTreeSet as BS};

    use super::*;
    use crate::ageless::hook_wheel::{patch_event, EVENT_FILE};
    use crate::ainb::audit;
    use crate::ainb::graft::{SEQUENTIAL, SIMULTANEOUS};
    use crate::ainb::start::SET_FLAG;
    use crate::ap::watch::{add_dispatch, MAIN};
    use crate::compass_tracker::menu::tests::{romfs, slot, src, value, State};
    use crate::compass_tracker::menu::{BOTH_NODE, TEXT_NODE};
    use crate::compass_tracker::pins::live::{self, IDLE};
    use crate::compass_tracker::pins::places::{FIELD, IN_FIELD};
    use crate::compass_tracker::pins::{hide_flag, Job, Pin};
    use crate::compass_tracker::plan::CheckFlag as Cf;
    use crate::flair::gameover::{patch_hud_toggle_ainb, patch_main_update_ainb, HUD_AINBS};
    use crate::map_tracker::menu::{BOOL_SELECTOR, MAP_AINB, STOP_NODE};
    use crate::map_tracker::{visits_of, Badge, PINS};
    use crate::progressive_compasses::folder_group;
    use crate::slice::dungeon_items::MAP_DUNGEONS;

    const ELSEWHERE: [&str; 5] = ["InsideTheDekuTree", "GerudoTrainingGround", "InsideGanonCastle", "GanonCastle", "SageRoom"];

    fn state(scene: &str, on: &[&str], modes: &[&'static str]) -> State {
        let mut st: State = State::default();
        st.scene = scene.to_string();
        st.save.on.extend(on.iter().map(|s| s.to_string()));
        st.modes.extend(modes);
        st
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|k| k.a as usize).collect()
    }

    fn reached(a: &Ainb) -> BS<usize> {
        let mut at: Vec<usize> = (0..a.cmds.len() / 0x18).map(|c| u32::from_le_bytes(a.cmds[c * 0x18 + 0x14..c * 0x18 + 0x18].try_into().unwrap()) as usize).collect();
        let mut seen: BS<usize> = BS::new();
        while let Some(i) = at.pop() {
            if seen.insert(i) {
                at.extend(kids(a, i));
            }
        }
        seen
    }

    fn live_screens(a: &Ainb) -> Vec<usize> {
        let seen: BS<usize> = reached(a);
        screens(a).into_iter().filter(|i| seen.contains(i)).collect()
    }

    fn cases() -> Vec<(&'static str, Vec<&'static str>, bool)> {
        let flags: Vec<&'static str> = GATES.iter().map(|(g, _)| map_flag(g).unwrap()).collect();
        let mut out: Vec<(&'static str, Vec<&'static str>, bool)> = ELSEWHERE.iter().map(|s| (*s, vec![], true)).collect();
        for (i, (_, bancs)) in GATES.iter().enumerate() {
            let others: Vec<&'static str> = flags.iter().copied().filter(|f| *f != flags[i]).collect();
            for b in *bancs {
                out.extend([(*b, vec![], false), (*b, others.clone(), false), (*b, vec![flags[i]], true), (*b, flags.clone(), true)]);
            }
        }
        out
    }

    fn shown(a: &Ainb, st: &State) -> Option<bool> {
        let yes: usize = live_screens(a)[0];
        let pick: usize = a.parent_of(yes).unwrap().0;
        let own: usize = a.parent_of(pick).unwrap().0;
        let gate: usize = a.parent_of(own).unwrap().0;
        assert_eq!([pick, own, gate].map(|i| a.el_type(i)), [BOOL_SELECTOR, SIMULTANEOUS, BOOL_SELECTOR]);
        let hold: usize = kids(a, own)[1];
        assert_eq!((a.el_type(hold), a.prop_bool(hold, "IsLoop")), (SEQUENTIAL, Some(true)));
        let mut memo: BM<usize, bool> = BM::new();
        let mut take = |i: usize| -> usize { kids(a, i)[usize::from(!value(a, src(a, i, "Input"), st, &mut memo))] };
        let on: usize = take(gate);
        if a.el_name(on) == IDLE {
            return None;
        }
        assert_eq!(on, own);
        Some(slot(a, take(pick), "IsVisible").val[0] == 1)
    }

    #[test]
    fn feat_real_romfs_the_gates_name_every_map_of_the_twenty_overworld_pins() {
        let Some(rf) = romfs() else { return };
        let of: BM<&str, &str> = GATES.iter().flat_map(|(g, v)| v.iter().map(move |b| (*b, *g))).collect();
        assert_eq!(of.len(), GATES.iter().map(|(_, v)| v.len()).sum::<usize>());
        let mut met: BS<&str> = BS::new();
        let mut pins: usize = 0;
        for (_, pin) in PINS {
            let area: &str = visits_of(pin).unwrap()[0];
            if MAP_DUNGEONS.contains(&area) {
                continue;
            }
            pins += 1;
            let folder: &str = if IN_FIELD.contains(&area) { FIELD } else { area };
            let files: BS<String> = rf
                .list(&format!("Banc/{folder}"))
                .unwrap()
                .iter()
                .filter_map(|p| p.rsplit('/').next().unwrap().strip_suffix("_Static.bcett.byml.zs").map(str::to_string))
                .filter(|b| !b.starts_with("Demo_"))
                .collect();
            assert!(!files.is_empty(), "{area} has no map in {folder}");
            for b in &files {
                let (own, group): (&&str, &&str) = of.get_key_value(b.as_str()).unwrap_or_else(|| panic!("{b} of {area} has no gate"));
                assert_eq!(Some(*group), folder_group(folder), "{b}");
                met.insert(own);
            }
        }
        assert_eq!(pins, 20);
        assert_eq!(met, of.keys().copied().collect::<BS<&str>>(), "a gate names a map the game does not have");
    }

    #[test]
    fn feat_real_romfs_every_screen_node_waits_for_the_map_of_its_region() {
        let Some(rf) = romfs() else { return };
        for (path, nodes) in HUDS.into_iter().zip([1usize, 2, 2, 1]) {
            let raw: Vec<u8> = rf.read(path).unwrap();
            let was: usize = Ainb::parse(&raw).unwrap().els.len();
            let out: Vec<u8> = hud(&raw).unwrap();
            let a: Ainb = Ainb::parse(&out).unwrap();
            println!("MINIMAP {path} {was} -> {} nodes, {} -> {} bytes", a.els.len(), raw.len(), out.len());
            assert!(audit(&a).is_empty(), "{path} {:?}", audit(&a));
            assert!(hud(&out).unwrap() == out, "a second patch changed {path}");
            assert_eq!(a.find_els(TEXT_NODE).into_iter().filter(|i| *i >= was).count(), 1, "{path}");
            let live: Vec<usize> = live_screens(&a);
            assert_eq!((live.len(), live.iter().all(|i| *i >= was)), (nodes, true), "{path}");
            for i in live {
                let mut at: usize = src(&a, i, "IsVisible");
                let own: Option<usize> = ["ValueA", "ValueB"].map(|n| slot(&a, at, n).src).into_iter().filter_map(|k| usize::try_from(k).ok()).find(|k| *k < was);
                if own.is_some() {
                    assert_eq!(a.el_name(at), BOTH_NODE);
                    at = ["ValueA", "ValueB"].map(|n| src(&a, at, n)).into_iter().find(|k| *k >= was).unwrap();
                }
                for (scene, on, want) in cases() {
                    assert_eq!(value(&a, at, &state(scene, &on, &[]), &mut BM::new()), want, "{path} {scene} {on:?}");
                }
            }
        }
    }

    #[test]
    fn feat_real_romfs_the_games_own_answer_still_hides_the_minimap() {
        let Some(rf) = romfs() else { return };
        for path in HUDS {
            let raw: Vec<u8> = rf.read(path).unwrap();
            let (old, new): (Ainb, Ainb) = (Ainb::parse(&raw).unwrap(), Ainb::parse(&hud(&raw).unwrap()).unwrap());
            let own = |v: Sig| -> Option<usize> { if let Sig::At(i) = v { Some(i) } else { None } };
            let was: BS<usize> = screens(&old).into_iter().filter_map(|i| own(asked(&old, i).unwrap())).collect();
            let kept: BS<usize> = live_screens(&new).into_iter().map(|i| src(&new, i, "IsVisible")).flat_map(|at| ["ValueA", "ValueB"].map(|n| src(&new, at, n))).filter(|k| *k < old.els.len()).collect();
            assert!(!was.is_empty(), "{path}");
            assert_eq!(kept, was, "{path}");
        }
    }

    #[test]
    fn feat_real_romfs_the_pause_map_is_shown_right_after_it_opens() {
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let out: Vec<u8> = menu_show(&raw).unwrap();
        assert!(menu_show(&out).unwrap() == out, "a second patch changed the graph");
        let a: Ainb = Ainb::parse(&out).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let open: usize = a.find_els(OPEN_NODE)[0];
        let all: Vec<usize> = kids(&a, a.parent_of(open).unwrap().0);
        let next: usize = all[all.iter().position(|k| *k == open).unwrap() + 1];
        assert_eq!((a.el_name(next), a.in_str(next, "ScreenName"), slot(&a, next, "IsVisible").val[0]), (VISIBLE_NODE, Some(SCREEN), 1));
    }

    fn local_stops(a: &Ainb) -> Vec<usize> {
        let seen: BS<usize> = reached(a);
        a.find_els(STOP_NODE).into_iter().filter(|i| seen.contains(i) && a.in_str(*i, "AnimationName") == Some(LOCAL_ANIM.0)).collect()
    }

    fn frame(a: &Ainb, i: usize) -> f32 {
        assert_eq!((a.el_name(i), a.in_str(i, "ScreenName"), a.in_str(i, "AnimationName")), (STOP_NODE, Some(SCREEN), Some(LOCAL_ANIM.0)));
        let f: Slot = slot(a, i, "Frame");
        assert_eq!(f.src, -1);
        f32::from_le_bytes(f.val.try_into().unwrap())
    }

    #[test]
    fn feat_real_romfs_the_pause_map_draws_a_region_only_with_its_map() {
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let hints: BM<&'static str, Badge> = PINS.iter().map(|(_, p)| (*p, Badge::Hero)).collect();
        let hinted: Vec<u8> = crate::map_tracker::menu::patch(&raw, &hints).unwrap();
        for old in [raw, hinted] {
            let out: Vec<u8> = menu_show(&old).unwrap();
            assert!(menu_show(&out).unwrap() == out, "a second patch changed the graph");
            let a: Ainb = Ainb::parse(&out).unwrap();
            println!("MINIMAP {MAP_AINB} {} -> {} bytes", old.len(), out.len());
            assert!(audit(&a).is_empty(), "{:?}", audit(&a));
            let open: usize = a.find_els(OPEN_NODE)[0];
            let all: Vec<usize> = kids(&a, a.parent_of(open).unwrap().0);
            let pick: usize = all[all.iter().position(|k| *k == open).unwrap() + 2];
            assert_eq!((a.el_type(pick), kids(&a, pick)), (BOOL_SELECTOR, local_stops(&a)));
            for (scene, on, want) in cases() {
                let yes: bool = value(&a, src(&a, pick, "Input"), &state(scene, &on, &[]), &mut BM::new());
                assert_eq!(frame(&a, kids(&a, pick)[usize::from(!yes)]), f32::from(u8::from(want)), "{scene} {on:?}");
            }
        }
    }

    #[test]
    fn feat_real_romfs_play_shows_the_map_icons_again_wherever_the_minimap_may_show() {
        let Some(rf) = romfs() else { return };
        let a: Ainb = Ainb::parse(&play(&rf.read(MAIN).unwrap()).unwrap()).unwrap();
        let [icons]: [usize; 1] = local_stops(&a).try_into().unwrap();
        let back: usize = a.parent_of(icons).unwrap().0;
        let pick: usize = a.parent_of(back).unwrap().0;
        assert_eq!((frame(&a, icons), a.el_type(back), a.el_type(pick)), (1.0, SIMULTANEOUS, BOOL_SELECTOR));
        assert_eq!(a.prop_bool(kids(&a, back)[1], "IsLoop"), Some(true));
        assert_eq!(kids(&a, pick)[0], back);
        assert_eq!(a.el_name(kids(&a, pick)[1]), IDLE);
        for (scene, on, want) in cases() {
            for modes in [vec![], vec![PRO_NODE], vec![MASTER_NODE]] {
                assert_eq!(value(&a, src(&a, pick, "Input"), &state(scene, &on, &modes), &mut BM::new()), want, "{scene} {on:?} {modes:?}");
            }
        }
    }

    #[test]
    fn feat_real_romfs_a_map_shows_the_minimap_while_playing_but_never_in_pro_or_master() {
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAIN).unwrap();
        let out: Vec<u8> = play(&raw).unwrap();
        assert!(play(&out).unwrap() == out, "a second patch changed the graph");
        let a: Ainb = Ainb::parse(&out).unwrap();
        println!("MINIMAP {MAIN} {} -> {} bytes", raw.len(), out.len());
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        for (scene, on, want) in cases() {
            let over: bool = !ELSEWHERE.contains(&scene);
            assert_eq!(shown(&a, &state(scene, &on, &[])), over.then_some(want), "{scene} {on:?}");
            for modes in [vec![PRO_NODE], vec![MASTER_NODE], vec![PRO_NODE, MASTER_NODE]] {
                assert_eq!(shown(&a, &state(scene, &on, &modes)), over.then_some(false), "{scene} {on:?} {modes:?}");
            }
        }
    }

    #[test]
    fn feat_real_romfs_the_mode_queries_have_the_parts_of_the_games_own() {
        let Some(rf) = romfs() else { return };
        let game: Ainb = Ainb::parse(&rf.read(HUDS[0]).unwrap()).unwrap();
        let raw: Vec<u8> = rf.read(MAIN).unwrap();
        let first: usize = Ainb::parse(&raw).unwrap().els.len();
        let a: Ainb = Ainb::parse(&play(&raw).unwrap()).unwrap();
        let parts = |g: &Ainb, i: usize| -> (u8, Option<bool>, Vec<(usize, usize, String, u32)>) {
            (g.role(i), g.prop_bool(i, "OutputOnlyOnEnter"), g.slots(i).iter().enumerate().flat_map(|(k, v)| v.iter().map(move |x| (k, x.k, x.name.to_string(), x.flags))).collect())
        };
        for node in [PRO_NODE, MASTER_NODE] {
            let own: Vec<usize> = a.find_els(node).into_iter().filter(|i| *i >= first).collect();
            assert_eq!(own.len(), 1, "{node}");
            assert_eq!(parts(&a, own[0]), parts(&game, game.find_els(node)[0]), "{node}");
        }
    }

    #[test]
    fn feat_real_romfs_the_play_gate_works_in_every_order_with_pins_archipelago_and_flair() {
        let Some(rf) = romfs() else { return };
        let pin: Pin = Pin { id: 7, loc: "x".to_string(), compass: "C".to_string(), map_flag: "M".to_string(), flag: Cf::Bool("A".to_string()), souls: Vec::new(), key: false, chest: false };
        let rooms: BM<String, Vec<Job>> = BM::from([("FireTemple".to_string(), vec![Job::Hide(&pin)])]);
        let step = |k: usize, raw: Vec<u8>| -> Vec<u8> {
            match k {
                0 => play(&raw).unwrap(),
                1 => live::patch(&raw, &rooms).unwrap(),
                2 => {
                    let mut a: Ainb = Ainb::parse(&raw).unwrap();
                    add_dispatch(&mut a).unwrap();
                    a.write().unwrap()
                }
                _ => patch_main_update_ainb(&raw).unwrap(),
            }
        };
        let raw: Vec<u8> = rf.read(MAIN).unwrap();
        let mut orders: usize = 0;
        for code in 0..256usize {
            let order: [usize; 4] = [code & 3, code >> 2 & 3, code >> 4 & 3, code >> 6];
            if order.iter().collect::<BS<&usize>>().len() < 4 {
                continue;
            }
            orders += 1;
            let a: Ainb = Ainb::parse(&order.iter().fold(raw.clone(), |b, k| step(*k, b))).unwrap();
            assert!(audit(&a).is_empty(), "{order:?} {:?}", audit(&a));
            let seen: BS<usize> = reached(&a);
            assert!(seen.contains(&0), "{order:?}");
            assert_eq!(live_screens(&a).len(), 2, "{order:?}");
            assert_eq!(a.find_els(SET_FLAG).into_iter().filter(|i| seen.contains(i) && a.in_str(*i, "GameDataFullName") == Some(hide_flag(7).as_str())).count(), 2, "{order:?}");
            for node in ["SeqOneShotRequestEvent", "SeqExecuteAddNonStructGameDataInt"] {
                assert!(a.find_els(node).iter().any(|i| seen.contains(i)), "{order:?} {node}");
            }
            for (scene, on, want) in [("HyruleField_Child", vec![], Some(false)), ("HyruleField_Child", vec!["Ootrr_AreaMap_Castle"], Some(true)), ("FireTemple", vec![], None)] {
                assert_eq!(shown(&a, &state(scene, &on, &[])), want, "{order:?} {scene}");
            }
        }
        assert_eq!(orders, 24);
    }

    #[test]
    fn feat_real_romfs_the_gate_shares_its_graphs_with_flair_and_the_hook_wheel_in_both_orders() {
        let Some(rf) = romfs() else { return };
        type Edit = fn(&[u8]) -> Res<Vec<u8>>;
        let others: Vec<(&str, Edit)> = HUD_AINBS.into_iter().map(|p| (p, patch_hud_toggle_ainb as Edit)).chain([(EVENT_FILE, patch_event as Edit)]).collect();
        assert_eq!(others.iter().map(|x| x.0).collect::<Vec<&str>>(), HUDS);
        for (path, other) in others {
            let raw: Vec<u8> = rf.read(path).unwrap();
            let nodes: usize = live_screens(&Ainb::parse(&raw).unwrap()).len();
            for out in [hud(&other(&raw).unwrap()).unwrap(), other(&hud(&raw).unwrap()).unwrap()] {
                let a: Ainb = Ainb::parse(&out).unwrap();
                assert!(audit(&a).is_empty() && gated(&a), "{path} {:?}", audit(&a));
                assert_eq!(live_screens(&a).len(), nodes, "{path}");
            }
        }
    }
}
