use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::difficulty::ambush::list;
use crate::difficulty::extras::{raw, EXT};
use crate::enemy_insanity::give::node_named;
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::pot_slice::twin::logic::{BOOL, CREATE};
use crate::pot_slice::twin::place::{ref_hash, GROUPS as AI_GROUPS, PRESENCE};
use crate::pot_slice::twin::steer::file_of;
use crate::qol::{edit_plain, Have};
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

const SET_CREATE: &str = "PrefabAllCreate";
const SFM_CHILD: &str = "SacredForestMeadow/SacredForestMeadow_Child";
const SFM_ADULT: &str = "SacredForestMeadow/SacredForestMeadow_Adult";
const RIVER: &str = "ZoraRiver/ZoraRiver_Child";
const DMT_CHILD: &str = "DeathMountainTrail/DeathMountainTrail_Child";
const DMT_ADULT: &str = "DeathMountainTrail/DeathMountainTrail_Adult";

struct Gate {
    map: &'static str,
    flag: &'static str,
    keep: &'static [u64],
}

struct Group {
    map: &'static str,
    hash: u64,
    module: &'static str,
    input: &'static str,
    keep: &'static [u64],
    drop: &'static [u64],
}

const GATES: &[Gate] = &[
    Gate { map: SFM_ADULT, flag: "SacredForestMeadow_Enemy_Moblin_Club_DefaultPos", keep: &[0x551c6e33c0f3bc87] },
    Gate { map: RIVER, flag: "ZoraRiver_ArriveFromZoraDomain", keep: &[0x93cf7332a641d6f7, 0x981c4346c28025ac] },
    Gate { map: DMT_ADULT, flag: "MountainTrail_ArriveFromGoronCity", keep: &[0xbe46b91d041bcf4d] },
];

const GROUPS: &[Group] = &[
    Group { map: SFM_CHILD, hash: 0x76dcda320bfaa498, module: "SacredForestMeadow_Child_Prefab_7c48", input: SET_CREATE, keep: &[0xc2c71864ecfc6a66], drop: &[0x56045c495e33517a] },
    Group { map: SFM_ADULT, hash: 0xfb3cde7da1aeb3a3, module: "SacredForestMeadow_Adult_Prefab_3b74", input: CREATE, keep: &[], drop: &[0x4c269f430bf0ff99] },
    Group { map: RIVER, hash: 0x2a027dee2283b2df, module: "ZoraRiver_Child_Prefab_61ca", input: CREATE, keep: &[], drop: &[0x4bd78821b2c29a99, 0xe3cd1b69d3e09e35] },
    Group {
        map: DMT_CHILD,
        hash: 0x9eefa05eb4c09974,
        module: "DeathMountainTrail_Child_Prefab_84f0",
        input: CREATE,
        keep: &[0x1c14d73d90a28b79, 0x8add6f0553f419f3, 0xb831e8ff4281c5bb],
        drop: &[0xba54d3d381b69858, 0xfb001650712f186a, 0x498f0c196db7b2d2],
    },
    Group { map: DMT_CHILD, hash: 0x37ad6e5b4d5821a8, module: "DeathMountainTrail_Child_Prefab_37f2", input: CREATE, keep: &[0x949ba17bbf33e0f6], drop: &[0xd11af6a7136a7ebc] },
    Group { map: DMT_ADULT, hash: 0xe2b9ad1357ac30eb, module: "DeathMountainTrail_Adult_Prefab_8339", input: CREATE, keep: &[], drop: &[0xebeb99f63bd06c13] },
];

pub(crate) fn sources() -> Vec<String> {
    GROUPS.iter().map(|g| format!("Logic/{}.logic.module.ainb", g.module)).collect()
}

fn banc(map: &str, layer: &str) -> String {
    format!("Banc/{map}_{layer}{EXT}")
}

fn open_gate(rf: &mut Romfs, have: Have, g: &Gate, layer: &str) -> Res<Option<Out>> {
    let path: String = banc(g.map, layer);
    let (old, dict): (Vec<u8>, Option<u32>) = raw(rf, have, &path)?;
    let mut y: Byml = Byml::parse(&old)?;
    let mut cut: bool = false;
    for a in list(&mut y, "Actors")?.iter_mut().filter(|a| hash_of(a).is_some_and(|h| g.keep.contains(&h))) {
        if a.get(PRESENCE).and_then(|p| p.get("FlagName")).and_then(Node::as_str) == Some(g.flag) {
            cut |= a.remove(PRESENCE);
        }
    }
    if !cut {
        return Ok(None);
    }
    let new: Vec<u8> = y.write()?;
    Ok(Some(Out { path, old: old.len(), new: new.len(), z: zs::compress_raw(&new, Some(dict.unwrap_or(BANC_DICT)))? }))
}

fn live_graph(rf: &mut Romfs, have: Have, g: &Group) -> Res<(String, Vec<(String, bool)>)> {
    let bad = || -> E { E::Msg(format!("arrival twins: the logic group {:016x} of {} differs from the game's", g.hash, g.map)) };
    let y: Byml = Byml::parse(&raw(rf, have, &banc(g.map, "Static"))?.0)?;
    let groups: &[Node] = y.root.get(AI_GROUPS).and_then(Node::as_arr).unwrap_or(&[]);
    let live: &Node = groups.iter().find(|x| hash_of(x) == Some(g.hash)).ok_or_else(bad)?;
    let path: String = live.get("Logic").and_then(Node::as_str).and_then(file_of).ok_or_else(bad)?;
    let refs: &[Node] = live.get("References").and_then(Node::as_arr).unwrap_or(&[]);
    let mut nodes: Vec<(String, bool)> = Vec::new();
    for (hashes, on) in [(g.keep, true), (g.drop, false)] {
        for h in hashes {
            let r: &Node = refs.iter().find(|r| r.get("Reference").and_then(ref_hash) == Some(*h)).ok_or_else(bad)?;
            let id: &str = r.get("InstanceName").or(r.get("Id")).and_then(Node::as_str).ok_or_else(bad)?;
            nodes.push((id.to_string(), on));
        }
    }
    Ok((path, nodes))
}

fn patch(bytes: &[u8], g: &Group, nodes: &[(String, bool)]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(bytes)?;
    for (id, on) in nodes {
        let i: usize = node_named(&a, id)?;
        let done: bool = a.find_in(i, BOOL, g.input).and_then(|k| a.input(BOOL, k)).is_some_and(|x| x.src == -1 && x.val == u32::from(*on).to_le_bytes());
        if !done {
            a.force_bool(i, g.input, *on)?;
            a.sync_queries(i)?;
        }
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("arrival twins: {} no longer checks out: {}", g.module, bad.join(", "))));
    }
    a.write()
}

pub(crate) fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    for g in GATES {
        for layer in ["Static", "Dynamic"] {
            outs.extend(open_gate(rf, have, g, layer)?);
        }
    }
    for g in GROUPS {
        let (path, nodes): (String, Vec<(String, bool)>) = live_graph(rf, have, g)?;
        outs.push(edit_plain(rf, have, &path, |b| patch(b, g, &nodes))?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::Input;
    use crate::difficulty::respawn::Mode;
    use crate::difficulty::{merge, stage_planned, Opts};
    use crate::door_open::multi_entry;
    use crate::enemy_insanity::credit::Item;
    use crate::enemy_insanity::give;
    use crate::enemy_rando::{swap_mix::Mix, swap_plando as sp};
    use crate::pickup_persist::Extra;
    use crate::slice::edit::Edited;

    const SFM: &str = "SacredForestMeadow_Enemy_Moblin_Club_DefaultPos";
    const ZORA: &str = "ZoraRiver_ArriveFromZoraDomain";
    const GORON: &str = "MountainTrail_ArriveFromGoronCity";
    const STONE: &str = "Get_StoneOfFire_TektiteDelete";
    const TRAIL: &[&str] = &["MountainTrail_ArriveFromKakarikoVillage", "MountainTrail_ArriveFromDodongoCavern", "MountainTrail_ArriveFromMountainCrater", GORON];
    const PAIRS: &[(&str, &[&str], &[(u64, u64)])] = &[
        (
            SFM_CHILD,
            &["", SFM],
            &[
                (0xfd28f541e45d1407, 0x8d3cf72e76449973),
                (0x10a52589516ead3b, 0xaf6b9735aa20305f),
                (0x382a1526c27a22a5, 0xa86190c278339ea5),
                (0xa1c69c80db0ff055, 0x317513dca107ff06),
                (0x4cd1a6a866b41ca8, 0xdc0706d4fb6a8761),
                (0xdd8b173dd2990084, 0x55f595b17492b7c5),
            ],
        ),
        (SFM_ADULT, &["", SFM], &[(0x551c6e33c0f3bc87, 0x4c269f430bf0ff99)]),
        (RIVER, &["", ZORA], &[(0x93cf7332a641d6f7, 0x4bd78821b2c29a99), (0x981c4346c28025ac, 0xe3cd1b69d3e09e35)]),
        (
            DMT_CHILD,
            TRAIL,
            &[
                (0x1c14d73d90a28b79, 0xba54d3d381b69858),
                (0x8add6f0553f419f3, 0xfb001650712f186a),
                (0xb831e8ff4281c5bb, 0x498f0c196db7b2d2),
                (0x949ba17bbf33e0f6, 0xd11af6a7136a7ebc),
            ],
        ),
        (DMT_ADULT, &["", GORON], &[(0xbe46b91d041bcf4d, 0xebeb99f63bd06c13)]),
    ];

    fn real() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: set OOTRR_ROMFS");
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn held(outs: &[Out]) -> impl Fn(&str) -> Option<Vec<u8>> + '_ {
        |p: &str| outs.iter().find(|o| o.path == p).map(|o| o.z.clone())
    }

    fn lit(a: &Ainb, n: usize, plug: usize, up: &str) -> bool {
        if let Some(f) = a.in_str(n, "GameDataNameBool") {
            return f == up;
        }
        assert_eq!(a.el_name(n), "OperateOR");
        let any: bool = fed(a, n, "BoolMulti", up);
        let out: u32 = a.out_word(n, BOOL, plug).unwrap();
        any == (a.s(out & 0x3fff_ffff) == "True")
    }

    fn fed(a: &Ainb, n: usize, name: &str, up: &str) -> bool {
        let x: Input = a.input(BOOL, a.find_in(n, BOOL, name).unwrap()).unwrap();
        if x.src == -1 {
            return x.val[0] != 0;
        }
        if x.src >= 0 {
            return lit(a, x.src as usize, x.plug as usize, up);
        }
        let at: usize = (-100 - i32::from(x.src)) as usize;
        (at..at + x.plug as usize).any(|j| multi_entry(a, j).is_some_and(|(s, p)| lit(a, usize::from(s), usize::from(p), up)))
    }

    fn shown(rf: &mut Romfs, have: Have, map: &str, h: u64, up: &str) -> bool {
        let layers: Vec<Byml> = ["Static", "Dynamic"].iter().map(|l| Byml::parse(&raw(rf, have, &banc(map, l)).unwrap().0).unwrap()).collect();
        let here: Vec<&Node> = layers.iter().flat_map(|y| y.root.get("Actors").unwrap().as_arr().unwrap()).filter(|a| hash_of(a) == Some(h)).collect();
        assert_eq!(here.len(), 1, "{map} {h:016x}");
        if let Some(p) = here[0].get(PRESENCE) {
            let on: bool = p.get("FlagName").unwrap().as_str() == Some(up);
            if on == (p.get("IsNegation") == Some(&Node::Bool(true))) {
                return false;
            }
        }
        for g in layers[0].root.get(AI_GROUPS).unwrap().as_arr().unwrap() {
            let refs: &[Node] = g.get("References").unwrap().as_arr().unwrap();
            let text = |r: &Node, k: &str| -> String { r.get(k).and_then(Node::as_str).unwrap_or("").to_string() };
            let Some(r) = refs.iter().find(|r| r.get("Reference").and_then(ref_hash) == Some(h)) else { continue };
            let file: String = file_of(g.get("Logic").unwrap().as_str().unwrap()).unwrap();
            let bytes: Vec<u8> = have(&file).unwrap_or_else(|| rf.read(&file).unwrap());
            let a: Ainb = Ainb::parse(&bytes).unwrap();
            assert!(audit(&a).is_empty(), "{file}");
            let (id, input): (String, &str) = match text(r, "Path").split_once('/') {
                Some((top, _)) => (text(refs.iter().find(|x| text(x, "Path") == format!("{top}/AiGroup")).unwrap(), "InstanceName"), SET_CREATE),
                None => (text(r, "Id"), CREATE),
            };
            let n: usize = node_named(&a, &id).unwrap();
            let (mut listed, mut read): (Vec<u16>, Vec<u16>) = (a.queries_listed(n), a.queries_read(n));
            listed.sort_unstable();
            read.sort_unstable();
            assert_eq!(listed, read, "{file} {id}");
            return fed(&a, n, input, up);
        }
        true
    }

    fn faults(rf: &mut Romfs, have: Have) -> Vec<String> {
        let mut bad: Vec<String> = Vec::new();
        for (map, ups, pairs) in PAIRS {
            for (keep, twin) in *pairs {
                for up in *ups {
                    let now: (bool, bool) = (shown(rf, have, map, *keep, up), shown(rf, have, map, *twin, up));
                    if now != (true, false) {
                        bad.push(format!("{map} {keep:016x}/{twin:016x} with {up:?}: {now:?}"));
                    }
                }
            }
        }
        bad
    }

    fn built(rf: &mut Romfs, o: &Opts, plando: &[sp::Entry], souls: bool) -> Vec<Out> {
        stage_planned(rf, o, &|_| None, "twins", plando, &mut Vec::new(), &mut false, souls).unwrap()
    }

    #[test]
    fn bug_beaten_enemy_met_again_when_arriving_from_the_other_side_under_never() {
        let Some(mut rf) = real() else { return };
        let vanilla: Vec<String> = faults(&mut rf, &|_| None);
        assert_eq!(PAIRS.iter().map(|p| p.2.len()).sum::<usize>(), 14);
        for (_, _, pairs) in PAIRS {
            for (keep, _) in *pairs {
                assert!(vanilla.iter().any(|f| f.contains(&format!("{keep:016x}"))), "{keep:016x} has no twin in the game");
            }
        }
        for mode in [Mode::Never, Mode::OnDefeat] {
            let outs: Vec<Out> = built(&mut rf, &Opts { respawn: mode, ..Opts::default() }, &[], false);
            let bad: Vec<String> = faults(&mut rf, &held(&outs));
            assert!(bad.is_empty(), "{mode:?}: {} twins still trade places: {bad:#?}", bad.len());
            let y: Byml = Byml::parse(&raw(&mut rf, &held(&outs), &banc(DMT_CHILD, "Static")).unwrap().0).unwrap();
            let kept: &Node = y.root.get("Actors").unwrap().as_arr().unwrap().iter().find(|a| hash_of(a) == Some(0x949ba17bbf33e0f6)).unwrap();
            assert_eq!(kept.get(PRESENCE).unwrap().get("FlagName").unwrap().as_str(), Some(STONE));
        }
    }

    #[test]
    fn bug_randomized_twins_trade_places_by_arrival_side() {
        let Some(mut rf) = real() else { return };
        let one: sp::Entry = sp::parse("SacredForestMeadow:fd28f541e45d1407=Enemy_Peahat").unwrap();
        for (mix, plando) in [(Mix::Hard, vec![]), (Mix::Vanilla, vec![one])] {
            let outs: Vec<Out> = built(&mut rf, &Opts { mix, ..Opts::default() }, &plando, false);
            let bad: Vec<String> = faults(&mut rf, &held(&outs));
            assert!(bad.is_empty(), "{mix:?}: {} twins still trade places: {bad:#?}", bad.len());
        }
        let off: Vec<Out> = built(&mut rf, &Opts { regen: true, ..Opts::default() }, &[], false);
        assert!(sources().iter().all(|p| off.iter().all(|o| o.path != *p)));
    }

    #[test]
    fn bug_kept_twin_with_enemy_souls_still_waited_for_the_arrival_side() {
        let Some(mut rf) = real() else { return };
        let outs: Vec<Out> = built(&mut rf, &Opts { respawn: Mode::Never, ..Opts::default() }, &[], true);
        for g in GATES {
            let mut seen: usize = 0;
            for layer in ["Static", "Dynamic"] {
                let y: Byml = Byml::parse(&raw(&mut rf, &held(&outs), &banc(g.map, layer)).unwrap().0).unwrap();
                for a in y.root.get("Actors").unwrap().as_arr().unwrap().iter().filter(|a| hash_of(a).is_some_and(|h| g.keep.contains(&h))) {
                    let flag: &str = a.get(PRESENCE).unwrap().get("FlagName").unwrap().as_str().unwrap();
                    assert!(flag.starts_with(crate::enemy_souls::souls::FLAG_PREFIX) && !flag.contains(g.flag), "{} {flag}", g.map);
                    seen += 1;
                }
            }
            assert_eq!(seen, g.keep.len(), "{}", g.map);
        }
    }

    #[test]
    fn bug_enemy_insanity_left_twins_trading_places() {
        let Some(mut rf) = real() else { return };
        let locs: [&str; 7] = ["Sacred Forest Meadow Enemy 2", "Zora River Enemy 1", "Zora River Enemy 2", "Death Mountain Enemy 1", "Death Mountain Enemy 3", "Death Mountain Enemy 4", "Death Mountain Enemy 6"];
        let items: Vec<Item> = locs.iter().map(|n| Item { loc: n.to_string(), item: "Rupees (5)".to_string(), actor: "Obj_Rupee_Blue".to_string(), key: false, junk: true }).collect();
        let mut edits: Vec<Edited> = Vec::new();
        let plan: give::Plan = give::apply(&mut rf, &items, &[], &mut edits, &Extra::default()).unwrap();
        let work: PB = std::env::temp_dir().join(format!("ootrr_arrival_twins_{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let mut outs: Vec<Out> = Vec::new();
        give::stage(&mut rf, &work, &mut outs, &plan).unwrap();
        std::fs::remove_dir_all(&work).unwrap();
        for e in edits {
            outs.push(Out { path: e.file, old: e.old_len, new: e.bytes.len(), z: zs::compress_raw(&e.bytes, Some(BANC_DICT)).unwrap() });
        }
        assert!(!faults(&mut rf, &held(&outs)).is_empty());
        let moved: String = live_graph(&mut rf, &held(&outs), &GROUPS[2]).unwrap().0;
        assert!(!sources().contains(&moved), "{moved}");
        let holders: std::collections::BTreeMap<String, bool> = locs.iter().map(|n| ((*n).to_string(), true)).collect();
        let more: Vec<Out> = crate::difficulty::stage_planned_holders(&mut rf, &Opts::default(), &held(&outs), "twins", &[], &mut Vec::new(), &mut false, crate::enemy_souls::Mode::Off, &holders).unwrap();
        merge(&mut outs, more);
        let bad: Vec<String> = faults(&mut rf, &held(&outs));
        assert!(bad.is_empty(), "{} twins still trade places: {bad:#?}", bad.len());
        for o in stage(&mut rf, &held(&outs)).unwrap() {
            assert_eq!(Some(o.z), held(&outs)(&o.path), "a second run changes {}", o.path);
        }
    }

    #[test]
    fn the_twin_graphs_are_the_ones_the_game_runs() {
        let Some(mut rf) = real() else { return };
        for (g, path) in GROUPS.iter().zip(sources()) {
            assert_eq!(live_graph(&mut rf, &|_| None, g).unwrap().0, path);
        }
        let need: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        assert!(sources().iter().all(|p| need.contains(p)));
    }
}
