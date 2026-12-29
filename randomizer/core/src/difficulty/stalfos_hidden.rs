use std::collections::BTreeSet as Set;

use crate::ainb::build::{Spec, ROLE};
use crate::ainb::graft::{clone_leaf, set_command, ENTRY};
use crate::ainb::{audit, Ainb};
use crate::difficulty::hook::{self, both, flag, switch, ACTOR_INFO, GLOBAL, PARALLEL};
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const FILE: &str = "AI/Enemy_Stalfos.action.root.ainb";
pub const KINDS: [&str; 4] = ["Enemy_Stalfos", "Enemy_Stalfos_Weak", "Enemy_Stalfos_ForChild", "Enemy_Stalfos_AlwaysRespawn"];
pub const HEAP_EXTRA: i32 = 0x4000;
pub const NOTE: &str = "Stalfos stay unseen until they appear in front of you.";

const LABEL: &str = "stalfos hidden";
const ROOT_EXT: &str = ".action.root.ainb";
const WAIT: &str = "Wait";
const APPEAR: &str = "Appear";
const PLAY: &str = "Common.ExecuteStopAndPlayAS.module";
const PLAY_KEY: &str = "ASCommand";
const GET_BOOL: &str = "QueryBlackboardGetBool";
const SET_BOOL: &str = "ExecuteBlackboardSetBool";
const IN_EVENT: &str = "WasAppearInEvent";
const NOT_YET: &str = "IsEnterLandBattleActionseq";
const VISIBLE: &str = "OneShotGameModelControllerSetVisible";
const SHADOW: &str = "OneShotGameModelControllerSetShadowAlpha";
const NO_HIT: &str = "OneshotChangeForceNoHitMode";
const TARGET: &str = "OneShotAttentionSenderChangeValid";
const EVERY: &str = "ExecuteEveryFrame";
const STATE: u16 = 500;

fn key(a: &mut Ainb, name: &str) -> Res<usize> {
    let k: u32 = a.pool.add(name);
    a.add_node(
        &Spec::query(GET_BOOL, &format!("ootrr {LABEL} {name}"))
            .prop(0, "BlackboardType", 1i32.to_le_bytes().to_vec())
            .prop(3, "BlackboardKey", k.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )
}

fn target(a: &mut Ainb, seed: &str, on: bool, every: bool) -> Res<usize> {
    a.add_node(&Spec::node(TARGET, seed).prop(1, EVERY, flag(every)).constant(1, "Bool", flag(on)))
}

fn shown(a: &mut Ainb, seed: &str, on: bool) -> Res<usize> {
    let alpha: f32 = if on { 1.0 } else { 0.0 };
    let model: usize = a.add_node(&Spec::node(VISIBLE, &format!("{seed} model")).prop(1, EVERY, flag(false)).constant(1, "IsVisible", flag(on)))?;
    let shadow: usize = a.add_node(&Spec::node(SHADOW, &format!("{seed} shadow")).prop(1, EVERY, flag(false)).constant(2, "ShadowAlpha", alpha.to_le_bytes().to_vec()))?;
    let hit: usize = a.add_node(
        &Spec::node(NO_HIT, &format!("{seed} hit"))
            .prop(1, EVERY, flag(false))
            .prop(1, "IsChangeEntity", flag(true))
            .prop(1, "IsChangeSensor", flag(true))
            .constant(1, "IgnoreCharactorCtrl", flag(true))
            .idle(1, "IgnoreExternal", flag(false))
            .constant(1, "IsNoHit", flag(!on)),
    )?;
    let aim: usize = target(a, &format!("{seed} target"), on, false)?;
    a.add_node(
        &Spec::composite(PARALLEL, seed)
            .prop(0, "EndPolicy", vec![0; 4])
            .prop(0, "ResultPolicy", vec![0; 4])
            .kid(model, "")
            .kid(shadow, "")
            .kid(hit, "")
            .kid(aim, ""),
    )
}

pub fn taken(a: &Ainb) -> bool {
    a.find_els(GET_BOOL).into_iter().any(|i| a.prop_str(i, "BlackboardKey") == Some(NOT_YET))
}

pub fn patch(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if taken(&a) {
        return Ok(raw.to_vec());
    }
    let wait: usize = a.cmd_root(WAIT).ok_or(E::Format("stalfos hidden: the graph has no Wait command"))?;
    let appear: usize = a.cmd_root(APPEAR).ok_or(E::Format("stalfos hidden: the graph has no Appear command"))?;
    let leaf: usize = a
        .find_els(PLAY)
        .into_iter()
        .find(|&i| a.prop_str(i, PLAY_KEY) == Some(WAIT))
        .ok_or(E::Format("stalfos hidden: the graph has no waiting animation"))?;
    let stand: usize = clone_leaf(&mut a, leaf, "ootrr stalfos hidden wait")?;
    a.els[stand][ROLE] &= !ENTRY;
    let enter: usize = shown(&mut a, "ootrr stalfos hidden enter", false)?;
    let aim: usize = target(&mut a, "ootrr stalfos hidden hold target", false, true)?;
    let update: usize = a.add_node(&both("ootrr stalfos hidden update", stand, aim))?;
    let leave: usize = shown(&mut a, "ootrr stalfos hidden leave", true)?;
    let hidden: usize = a.add_node(
        &Spec::composite(STATE, "ootrr stalfos hidden state")
            .prop(0, "ChildStateSyncPolicy", vec![0; 4])
            .kid(enter, "Enter")
            .kid(update, "Update")
            .kid(leave, "Leave"),
    )?;
    let not_yet: usize = key(&mut a, NOT_YET)?;
    let fresh: usize = a.add_node(&switch("ootrr stalfos hidden fresh", not_yet, hidden, wait))?;
    let in_event: usize = key(&mut a, IN_EVENT)?;
    let top: usize = a.add_node(&switch("ootrr stalfos hidden top", in_event, wait, fresh))?;
    let not_yet_key: u32 = a.pool.add(NOT_YET);
    let mark: usize = a.add_node(
        &Spec::node(SET_BOOL, "ootrr stalfos hidden shown")
            .prop(0, "BlackboardType", 1i32.to_le_bytes().to_vec())
            .prop(1, "ExecuteOnce", flag(true))
            .prop(1, "IsIgnoreNotExistsError", flag(false))
            .prop(3, "BlackboardKey", not_yet_key.to_le_bytes().to_vec())
            .constant(1, "Bool", flag(false)),
    )?;
    let reveal: usize = a.add_node(&both("ootrr stalfos hidden appear", appear, mark))?;
    set_command(&mut a, WAIT, top)?;
    set_command(&mut a, APPEAR, reveal)?;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("{LABEL}: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Format("stalfos hidden: the written graph does not read back"));
    }
    Ok(out)
}

fn pack_of(kind: &str) -> String {
    format!("Pack/Actor/{kind}.pack.zs")
}

pub fn sources() -> Vec<String> {
    [GLOBAL, ACTOR_INFO].iter().map(|s| s.to_string()).chain(KINDS.iter().map(|k| pack_of(k))).collect()
}

fn patch_pack(rf: &mut Romfs, have: Have, path: &str, wanted: &dyn Fn(&str) -> bool) -> Res<(usize, Option<Out>)> {
    let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, path)?;
    let mut seen: usize = 0;
    let mut hit: bool = false;
    for e in es.iter_mut().filter(|e| wanted(&e.name)) {
        let d: Vec<u8> = patch(&e.data)?;
        seen += 1;
        hit |= d != e.data;
        e.data = d;
    }
    if !hit {
        return Ok((seen, None));
    }
    let raw: Vec<u8> = sarc::write(&es)?;
    Ok((seen, Some(Out { path: path.to_string(), old, new: raw.len(), z: zs::compress_raw(&raw, zs::dict_of(&z))? })))
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let (seen, shared): (usize, Option<Out>) = patch_pack(rf, have, GLOBAL, &|n| n == FILE)?;
    if seen != 1 {
        return Err(E::Format("stalfos hidden: the AI pack has no Stalfos action graph"));
    }
    let mut outs: Vec<Out> = shared.into_iter().collect();
    for k in KINDS {
        outs.extend(patch_pack(rf, have, &pack_of(k), &|n| n.ends_with(ROOT_EXT))?.1);
    }
    if !outs.is_empty() {
        let who: Set<String> = KINDS.iter().map(|k| k.to_string()).collect();
        outs.push(edit_zs(rf, have, ACTOR_INFO, |raw| hook::grow_heap(raw, &who, HEAP_EXTRA, LABEL))?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::build::{LINKED, QUERY};
    use crate::byml::{Byml, Node};
    use crate::custom_enemies::pack::Made;
    use crate::difficulty::{self, gates, swap_mix, Opts};
    use crate::fight::apply as fight;
    use crate::fight::recipe::{parse, Recipe};
    use crate::pickup_pack::rows;
    use crate::rsizetable::{self, Rst};

    const RECIPE: &str = r#"{"format": 2, "enemy": "Enemy_Stalfos", "base": "Enemy_Stalfos", "changes": [
        {"op": "behavior", "id": "feint_basic", "card": "feint", "values": {"command": "BasicAttack:Chance", "variation": "Feint", "chance": 35, "at": 12, "hold": 30, "hold_long": 54, "mode": "sway", "react_as": "GuardShock", "react_frames": 36, "react_on": "swing_or_hit"}},
        {"op": "behavior", "id": "shield_bash", "card": "shield_bash", "values": {"trigger": "BasicAttack:Chance", "variation": "ShieldBash", "chance": 35, "as_command": "GuardShock", "windup": 24, "active": 26, "recovery": 30, "recover_as": "Wait", "radius": 1.6, "reach": 4.2, "lifetime": 0.35, "speed": 14.0, "damage": 4, "impulse": 1000.0}}
    ]}"#;

    fn romfs() -> Option<Romfs> {
        let p: String = std::env::var("OOTRR_ROMFS").ok()?;
        let r: std::path::PathBuf = std::path::PathBuf::from(p);
        r.is_dir().then(|| Romfs::open(&r).unwrap())
    }

    fn vanilla(rf: &mut Romfs) -> Vec<u8> {
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        sarc::get(&es, FILE).unwrap().data.clone()
    }

    fn entries(rf: &mut Romfs, o: &Out) -> Vec<Entry> {
        sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap()
    }

    fn commands(a: &Ainb) -> Vec<(String, usize)> {
        a.cmds
            .chunks_exact(0x18)
            .map(|c| {
                let name: String = a.s(u32::from_le_bytes([c[0], c[1], c[2], c[3]])).to_string();
                let i: usize = a.cmd_root(&name).unwrap();
                (name, i)
            })
            .collect()
    }

    fn kid(a: &Ainb, i: usize, name: &str) -> usize {
        a.params[i].group(2).iter().find(|p| a.s(p.b) == name).unwrap().a as usize
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn asked(a: &Ainb, sw: usize) -> String {
        let g: usize = a.find_in(sw, 1, "Input").unwrap();
        let q: usize = usize::try_from(a.input(1, g).unwrap().src).unwrap();
        assert_eq!((a.el_name(q), a.role(q) & QUERY, a.prop_s32(q, "BlackboardType")), (GET_BOOL, QUERY, Some(1)));
        assert_ne!(a.out_word(q, 1, 0).unwrap() & LINKED, 0, "the output is marked as read");
        a.prop_str(q, "BlackboardKey").unwrap().to_string()
    }

    fn word(a: &Ainb, i: usize, k: usize, name: &str) -> Vec<u8> {
        a.input(k, a.find_in(i, k, name).unwrap()).unwrap().val
    }

    fn check_shown(a: &Ainb, par: usize, on: bool) {
        let v: Vec<usize> = kids(a, par);
        assert_eq!(a.el_type(par), PARALLEL);
        assert_eq!(v.iter().map(|&i| a.el_name(i)).collect::<Vec<&str>>(), vec![VISIBLE, SHADOW, NO_HIT, TARGET]);
        assert!(v.iter().all(|&i| a.prop_bool(i, EVERY) == Some(false)));
        assert_eq!(word(a, v[0], 1, "IsVisible"), flag(on));
        assert_eq!(word(a, v[1], 2, "ShadowAlpha"), (if on { 1.0f32 } else { 0.0f32 }).to_le_bytes().to_vec());
        assert_eq!(word(a, v[2], 1, "IsNoHit"), flag(!on));
        assert_eq!((a.prop_bool(v[2], "IsChangeEntity"), a.prop_bool(v[2], "IsChangeSensor")), (Some(true), Some(true)));
        assert_eq!((word(a, v[2], 1, "IgnoreCharactorCtrl"), word(a, v[2], 1, "IgnoreExternal")), (flag(true), flag(false)));
        assert_eq!(word(a, v[3], 1, "Bool"), flag(on));
    }

    fn check_wait(d: &[u8]) {
        let a: Ainb = Ainb::parse(d).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let top: usize = a.cmd_root(WAIT).unwrap();
        assert_eq!(asked(&a, top), IN_EVENT);
        let wait: usize = kid(&a, top, "True");
        let fresh: usize = kid(&a, top, "False");
        assert_eq!(asked(&a, fresh), NOT_YET);
        assert_eq!(kid(&a, fresh, "False"), wait);
        assert_eq!((a.el_name(wait), a.prop_str(wait, PLAY_KEY)), (PLAY, Some(WAIT)));
        let state: usize = kid(&a, fresh, "True");
        assert_eq!((a.el_type(state), a.prop_s32(state, "ChildStateSyncPolicy")), (STATE, Some(0)));
        check_shown(&a, kid(&a, state, "Enter"), false);
        check_shown(&a, kid(&a, state, "Leave"), true);
        let up: Vec<usize> = kids(&a, kid(&a, state, "Update"));
        assert_eq!((up.len(), a.el_name(up[0]), a.prop_str(up[0], PLAY_KEY)), (2, PLAY, Some(WAIT)));
        assert_ne!(up[0], wait);
        assert_eq!((a.el_name(up[1]), a.prop_bool(up[1], EVERY), word(&a, up[1], 1, "Bool")), (TARGET, Some(true), flag(false)));
        let entry = |i: usize| -> bool { a.els[i][ROLE] & ENTRY != 0 };
        assert!(entry(top) && !entry(wait) && !entry(up[0]));
        let reveal: usize = a.cmd_root(APPEAR).unwrap();
        let rev: Vec<usize> = kids(&a, reveal);
        assert_eq!((a.el_type(reveal), rev.len()), (PARALLEL, 2));
        assert!(entry(reveal) && !entry(rev[0]));
        assert_eq!((a.el_name(rev[1]), a.prop_s32(rev[1], "BlackboardType"), a.prop_bool(rev[1], "ExecuteOnce"), a.prop_bool(rev[1], "IsIgnoreNotExistsError"), a.prop_str(rev[1], "BlackboardKey"), word(&a, rev[1], 1, "Bool")), (SET_BOOL, Some(1), Some(true), Some(false), Some(NOT_YET), flag(false)));
    }

    #[test]
    fn the_waiting_stalfos_hides_until_it_appears_and_every_other_command_is_untouched() {
        let Some(mut rf) = romfs() else { return };
        let raw: Vec<u8> = vanilla(&mut rf);
        let out: Vec<u8> = patch(&raw).unwrap();
        check_wait(&out);
        let (a, b): (Ainb, Ainb) = (Ainb::parse(&raw).unwrap(), Ainb::parse(&out).unwrap());
        let (was, now): (Vec<(String, usize)>, Vec<(String, usize)>) = (commands(&a), commands(&b));
        assert_eq!(was.len(), now.len());
        let moved: Vec<&str> = was.iter().zip(&now).filter(|(x, y)| x != y).map(|(x, _)| x.0.as_str()).collect();
        assert_eq!(moved, vec![APPEAR, WAIT]);
        let n: usize = a.els.len();
        for i in 0..n {
            let (mut x, mut y): (Vec<u8>, Vec<u8>) = (a.els[i].to_vec(), b.els[i].to_vec());
            for e in [&mut x, &mut y] {
                e[0x14..0x18].fill(0);
            }
            if Some(i) == a.cmd_root(WAIT) || Some(i) == a.cmd_root(APPEAR) {
                x[ROLE] &= !ENTRY;
                y[ROLE] &= !ENTRY;
            }
            assert_eq!(x, y, "element {i}");
            assert_eq!(a.params[i], b.params[i], "params of {i}");
        }
        assert_eq!(patch(&out).unwrap(), out);
    }

    #[test]
    fn a_graph_without_the_wait_command_is_refused() {
        assert!(patch(b"nope").is_err());
        let a: Ainb = crate::ainb::tests::synth();
        assert!(patch(&a.write().unwrap()).is_err());
    }

    #[test]
    fn every_stalfos_pack_runs_the_shared_graph_and_gets_the_heap_and_size_growth() {
        let Some(mut rf) = romfs() else { return };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let stem: &str = "Enemy_Stalfos.action.root.ain";
        for k in KINDS {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(k)).unwrap()).unwrap();
            assert!(es.iter().any(|e| e.name.starts_with("Component/BSAParam/") && e.data.windows(stem.len()).any(|w| w == stem.as_bytes())), "{k}");
            assert!(es.iter().all(|e| !e.name.ends_with(ROOT_EXT)), "{k}");
        }
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), vec![GLOBAL, ACTOR_INFO]);
        let was: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        let now: Vec<Entry> = entries(&mut rf, &outs[0]);
        let changed: Vec<&str> = was.iter().filter(|e| sarc::get(&now, &e.name).unwrap().data != e.data).map(|e| e.name.as_str()).collect();
        assert_eq!(changed, vec![FILE]);
        let before: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let after: Byml = Byml::parse(&rf.zs.decompress(&outs[1].z).unwrap()).unwrap();
        for k in KINDS {
            let (Some(Node::I32(x)), Some(Node::I32(y))) = (rows::find(&before, k).unwrap().get(rows::HEAP), rows::find(&after, k).unwrap().get(rows::HEAP)) else {
                panic!("{k}")
            };
            assert_eq!(*y, *x + HEAP_EXTRA, "{k}");
        }
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let (pack, inner): (u32, u32) = (t.get(GLOBAL).unwrap(), t.get(FILE).unwrap());
        crate::staging::grow_out(&mut rf, &mut t, &outs[0]).unwrap();
        let grown: usize = sarc::get(&now, FILE).unwrap().data.len() - sarc::get(&was, FILE).unwrap().data.len();
        eprintln!("graph +{grown} bytes, inner entry {inner} -> {}, pack entry {pack} -> {}", t.get(FILE).unwrap(), t.get(GLOBAL).unwrap());
        assert!(t.get(FILE).unwrap() as usize >= inner as usize + grown);
        assert!(t.get(GLOBAL).unwrap() as usize >= pack as usize + grown);
        let have = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        assert!(stage(&mut rf, &have).unwrap().is_empty());
    }

    #[test]
    fn it_composes_with_enhanced_enemies_in_both_orders() {
        let Some(mut rf) = romfs() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let r: Recipe = parse(RECIPE).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let pack: String = pack_of("Enemy_Stalfos");
        let find = |outs: &[Out], p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };

        let first: Vec<Out> = stage(&mut rf, &none).unwrap();
        let (made, _): (Made, Vec<fight::Note>) = fight::stage(&mut rf, &|p| find(&first, p), &rst, &r).unwrap();
        let hidden_first: Vec<Entry> = entries(&mut rf, made.outs.iter().find(|o| o.path == pack).unwrap());

        let (made, _): (Made, Vec<fight::Note>) = fight::stage(&mut rf, &none, &rst, &r).unwrap();
        let plain: Vec<Entry> = entries(&mut rf, made.outs.iter().find(|o| o.path == pack).unwrap());
        let after: Vec<Out> = stage(&mut rf, &|p| find(&made.outs, p)).unwrap();
        let fight_first: Vec<Entry> = entries(&mut rf, after.iter().find(|o| o.path == pack).unwrap());

        let root = |es: &[Entry]| -> Vec<u8> {
            let v: Vec<&Entry> = es.iter().filter(|e| e.name.ends_with(ROOT_EXT)).collect();
            assert_eq!(v.len(), 1);
            v[0].data.clone()
        };
        let names = |d: &[u8]| -> Vec<String> { commands(&Ainb::parse(d).unwrap()).into_iter().map(|c| c.0).collect() };
        for es in [&hidden_first, &fight_first] {
            check_wait(&root(es));
            assert_eq!(names(&root(es)), names(&root(&plain)));
        }
        assert!(names(&root(&plain)).len() > names(&vanilla(&mut rf)).len(), "the recipe adds its own commands");
    }

    #[test]
    fn the_build_hides_stalfos_only_when_enemies_are_placed_or_moved() {
        let Some(mut rf) = romfs() else { return };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let hides = |rf: &mut Romfs, o: &Opts| -> bool {
            let outs: Vec<Out> = difficulty::stage(rf, o, &none, "seed").unwrap();
            outs.iter().find(|x| x.path == GLOBAL).is_some_and(|x| taken(&Ainb::parse(&sarc::get(&entries(rf, x), FILE).unwrap().data).unwrap()))
        };
        assert!(!hides(&mut rf, &Opts::default()));
        assert!(hides(&mut rf, &Opts { gates: true, entrances: gates::Shuffle::Off, ..Opts::default() }));
        assert!(hides(&mut rf, &Opts { mix: swap_mix::Mix::Shuffle, ..Opts::default() }));
    }
}
