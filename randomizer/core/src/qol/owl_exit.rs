use crate::bfevfl::tl::{Clip, Timeline, Trig};
use crate::bfevfl::{idx, Actor, Bf, Cont, Val};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::fres::path::take_off;
use crate::fres::scene::{anchor, flight, write_flight, Flight, View};
use crate::progressive::{add_children, ANALYZED_TABLE, SETTING_TABLE};
use crate::qol::owl::KAKARIKO_SPOT;
use crate::qol::owl_flight::{top_speed, BLEND, EVENT, HOLD, TOP_SPEED};
use crate::qol::{stack, Have};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::zs;

pub const KAKARIKO: &str = "Ootrr_OwlExit_Kak_00";
pub const KAKARIKO_PLAYED: &str = "HavePlayedEvent.Ootrr_OwlExit_Kak_00";
pub const KAKARIKO_EXIT_WAYPOINTS: [[f64; 3]; 9] = [
    [-47.70, 121.71, 21.13],
    [-52.71, 110.42, 58.14],
    [-37.42, 117.91, 85.10],
    [-7.66, 128.51, 79.15],
    [19.55, 133.54, 45.98],
    [-9.47, 135.02, 20.23],
    [-32.96, 140.70, 25.65],
    [-76.79, 127.42, 44.56],
    [-125.89, 110.93, 56.78],
];

pub const BASE_TABLE: &str = "RSDB/GameEventBaseSetting.Product.111.rstbl.byml.zs";
pub const META_TABLE: &str = "RSDB/GameEventMetadata.Product.111.rstbl.byml.zs";
pub const EFFECTS: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
pub const TALK_EVENT: &str = "Npc_Kaepora_DeathMountainTrail_DC0_TT";

const ID: &str = "__RowId";
const SHARED: &str = "Work/AS/";
const TERRAIN: &str = "EventTerrainCalcCenter";
const LEFT_OUT: [&str; 2] = ["Npc_Goron_", "Obj_BombFlower_"];
const LEFT_OUT_COUNT: usize = 4;
const TERRAIN_COUNT: usize = 4;
const FLOW: usize = 0;
const TRAILS: usize = 1;
const OWL: usize = 2;
const LINK: usize = 3;
const CAMERA: usize = 4;
const STEPS: usize = 5;
const PARTICLES: usize = 6;
const BASE: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exit {
    pub name: &'static str,
    pub map: &'static str,
    pub terrain: &'static str,
    pub at: [f32; 3],
    pub way: &'static [[f64; 3]],
}

pub const EXITS: [Exit; 1] = [Exit { name: KAKARIKO, map: "KakarikoVillage_Child", terrain: "KakarikoVillage_01", at: KAKARIKO_SPOT, way: &KAKARIKO_EXIT_WAYPOINTS }];

pub fn paths(e: &str) -> [String; 8] {
    [
        format!("Event/EventFlow/{e}.bfevfl.zs"),
        format!("Event/EventFlow/{e}_Effect.bfevfl.zs"),
        format!("Model/{e}_Npc_U_Kaepora.anim.bfres.zs"),
        format!("Model/{e}_Player_Child.anim.bfres.zs"),
        format!("CameraAnimation/{e}.camera.bfres.zs"),
        format!("AnimationEvent/Animation/{e}_Player_Child.anim.baev.zs"),
        format!("Effect/{e}.Nin_Ounce_NVN2.vsetb.byml.zs"),
        format!("Event/EventSetting/EventSettingComponent/GameEventBaseSetting/{e}.game__event__GameEventBaseSetting.bgyml"),
    ]
}

pub fn sources() -> Vec<String> {
    paths(EVENT).to_vec()
}

pub fn clones() -> Vec<String> {
    EXITS.iter().flat_map(|x| paths(x.name)).collect()
}

pub fn size_peer(path: &str) -> Option<String> {
    EXITS.iter().find_map(|x| paths(x.name).iter().position(|p| p == path)).map(|i| paths(EVENT)[i].clone())
}

pub fn base_id(e: &str) -> String {
    format!("Work/Event/EventSetting/EventSettingComponent/GameEventBaseSetting/{e}.game__event__GameEventBaseSetting.gyml")
}

pub fn meta_id(e: &str) -> String {
    format!("Work/Event/GameEventMetadata/{e}.game__event__GameEventMetadata.gyml")
}

fn banc(map: &str) -> Node {
    Node::Str(format!("Work/Banc/GameBancParam/{map}.game__banc__GameBancParam.gyml"))
}

fn renamed(s: &mut String, to: &str) {
    if !s.starts_with(SHARED) && s.contains(EVENT) {
        *s = s.replace(EVENT, to);
    }
}

fn rename(n: &mut Node, to: &str) {
    match n {
        Node::Str(s) => renamed(s, to),
        Node::Arr(v) => v.iter_mut().for_each(|x| rename(x, to)),
        Node::Map(m) => m.iter_mut().for_each(|x| rename(&mut x.1, to)),
        _ => {}
    }
}

fn need<'a>(n: &'a mut Node, k: &str) -> Res<&'a mut Node> {
    n.get_mut(k).ok_or_else(|| E::Msg(format!("owl exit: the game's owl scene has no {k}")))
}

fn vec3(v: [f64; 3]) -> Node {
    Node::Map(["X", "Y", "Z"].iter().zip(v).map(|(k, x)| (k.to_string(), Node::F32(x as f32))).collect())
}

fn id(n: &Node) -> &str {
    n.get(ID).and_then(|s| s.as_str()).unwrap_or("")
}

fn add_row(y: &mut Byml, from: &str, to: &str, name: &str, f: impl FnOnce(&mut Node) -> Res<()>) -> Res<()> {
    let rows: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("owl exit: a game table is not a list"))?;
    if rows.iter().any(|r| id(r) == to) {
        return Err(E::Msg(format!("owl exit: the table already has {to}")));
    }
    let mut r: Node = rows.iter().find(|r| id(r) == from).cloned().ok_or_else(|| E::Msg(format!("owl exit: the table has no {from}")))?;
    rename(&mut r, name);
    r.set(ID, Node::Str(to.to_string()));
    f(&mut r)?;
    let at: usize = rows.partition_point(|x| id(x) < to);
    rows.insert(at, r);
    Ok(())
}

fn setting_row(r: &mut Node) -> Res<()> {
    let models: &mut Vec<Node> = need(need(r, "ExtraResources")?, "EventModelAnimations")?.as_arr_mut().ok_or(E::Format("owl exit: the scene's animations are not a list"))?;
    models.retain(|m| !m.as_str().is_some_and(|s| s.contains(LEFT_OUT[0])));
    need(r, "EventXLinkSetting")?.set("SLinkUserName", Node::Str(EVENT.to_string()));
    Ok(())
}

pub fn up(v: &View) -> [f64; 3] {
    let d: [f64; 3] = [0, 1, 2].map(|i| v.look[i] - v.pos[i]);
    let flat: f64 = d[0].hypot(d[2]);
    let len: f64 = flat.hypot(d[1]);
    if flat < 1e-9 {
        return [0.0, 0.0, 1.0];
    }
    [-d[0] * d[1] / (flat * len), flat / len, -d[2] * d[1] / (flat * len)]
}

fn frame(n: &Node) -> Option<usize> {
    match n.get("ElapsedFrame") {
        Some(Node::F32(f)) if *f >= 0.0 => Some(*f as usize),
        _ => None,
    }
}

fn analyzed_row(r: &mut Node, camera: &[View]) -> Res<()> {
    let (Some(first), Some(last)) = (camera.first(), camera.last()) else {
        return Err(E::Format("owl exit: the camera has no frames"));
    };
    need(r, "FixedTerrainCalcCenterInfo")?.set("CalcCenter", vec3(first.pos));
    for p in need(r, "AdditionalTraversePosInfo")?.as_arr_mut().ok_or(E::Format("owl exit: the load positions are not a list"))? {
        let c: &View = frame(p).and_then(|f| camera.get(f)).ok_or(E::Format("owl exit: a load position is past the end"))?;
        p.set("TraversePos", vec3(c.pos));
    }
    let end: &mut Node = need(r, "RecordedCameraInfoLastFrame")?;
    end.set("CameraAt", vec3(last.look));
    end.set("CameraPos", vec3(last.pos));
    end.set("CameraUp", vec3(up(last)));
    end.set("Frame", Node::F32((camera.len() - 1) as f32));
    Ok(())
}

fn edited(raw: &[u8], f: impl FnOnce(&mut Byml) -> Res<()>) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    f(&mut y)?;
    y.write()
}

fn base_file(raw: &[u8], x: &Exit) -> Res<Vec<u8>> {
    edited(raw, |y| {
        need(&mut y.root, "EventBaseWorldPos")?;
        y.root.set("EventBaseWorldPos", vec3(x.at.map(f64::from)));
        need(&mut y.root, "MayaLocationParam")?.set("BancParamName", banc(x.map));
        Ok(())
    })
}

fn effect_list(y: &mut Byml, name: &str) -> Res<()> {
    need(&mut y.root, "BinaryDict")?.set(name, Node::Str(name.to_string()));
    let l: &mut Vec<Node> = need(&mut y.root, "EsetbList")?.as_arr_mut().ok_or(E::Format("owl exit: the effect list is not a list"))?;
    let low: String = name.to_lowercase();
    let at: usize = l.iter().position(|n| n.as_str().is_some_and(|s| s.to_lowercase() > low)).unwrap_or(l.len());
    l.insert(at, Node::Str(name.to_string()));
    Ok(())
}

fn only(b: &mut Bf) -> Res<&mut Timeline> {
    match b.tls.as_mut_slice() {
        [t] if t.name.starts_with(EVENT) => Ok(t),
        _ => Err(E::Format("owl exit: the game's owl scene is not one timeline")),
    }
}

fn rename_cont(c: &mut Option<Cont>, to: &str) {
    if let Some(c) = c {
        c.items.iter_mut().flat_map(|x| x.1.strings_mut()).for_each(|s| renamed(s, to));
    }
}

fn drop_actors(t: &mut Timeline) -> Res<()> {
    let out = |a: &Actor| LEFT_OUT.iter().any(|p| a.name.starts_with(p));
    if t.actors.iter().filter(|a| out(a)).count() != LEFT_OUT_COUNT || !t.shots.is_empty() {
        return Err(E::Format("owl exit: the game's owl scene has other actors than expected"));
    }
    let gone: Vec<bool> = t.actors.iter().map(out).collect();
    let actor_at = |i: u16| idx(gone.iter().take(usize::from(i)).filter(|g| !**g).count());
    let lost: Vec<bool> = t.clips.iter().map(|c| gone.get(usize::from(c.actor)).copied().unwrap_or(true)).collect();
    let mut clips: Vec<Clip> = Vec::with_capacity(t.clips.len());
    for (c, _) in t.clips.iter().zip(&lost).filter(|(_, l)| !**l) {
        clips.push(Clip { actor: actor_at(c.actor)?, ..c.clone() });
    }
    let mut trigs: Vec<Trig> = Vec::with_capacity(clips.len() * 2);
    for g in &t.trigs {
        let i: usize = usize::from(g.clip);
        if lost.get(i) == Some(&false) {
            trigs.push(Trig { clip: idx(lost.iter().take(i).filter(|l| !**l).count())?, ..*g });
        }
    }
    t.actors.retain(|a| !out(a));
    t.clips = clips;
    t.trigs = trigs;
    Ok(())
}

fn scene_flow(raw: &[u8], x: &Exit, camera: &[View]) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    renamed(&mut b.name, x.name);
    let t: &mut Timeline = only(&mut b)?;
    renamed(&mut t.name, x.name);
    drop_actors(t)?;
    t.actors.iter_mut().for_each(|a| rename_cont(&mut a.params, x.name));
    let mut n: usize = 0;
    for c in &mut t.clips {
        if t.actors.get(usize::from(c.actor)).and_then(|a| a.actions.get(usize::from(c.act))).is_none_or(|a| a != TERRAIN) {
            continue;
        }
        let v: &View = camera.get((c.start + c.dur / 2.0) as usize).ok_or(E::Format("owl exit: a terrain clip is past the end"))?;
        let p: &mut Cont = c.params.as_mut().ok_or(E::Format("owl exit: a terrain clip has no parameters"))?;
        for (k, val) in &mut p.items {
            match k.as_str() {
                "SceneName" => *val = Val::Str(x.terrain.to_string()),
                "Position" => *val = Val::Floats(v.pos.map(|f| f as f32).to_vec()),
                _ => {}
            }
        }
        n += 1;
    }
    if n != TERRAIN_COUNT {
        return Err(E::Format("owl exit: the game's owl scene has other terrain clips than expected"));
    }
    b.write_checked()
}

fn trail_flow(raw: &[u8], x: &Exit) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    renamed(&mut b.name, x.name);
    renamed(&mut only(&mut b)?.name, x.name);
    b.write_checked()
}

fn rename_inside(b: &mut [u8], to: &str) -> Res<()> {
    let n: usize = EVENT.len();
    let hits: Vec<usize> = b.windows(n).enumerate().filter(|(_, w)| *w == EVENT.as_bytes()).map(|(i, _)| i).collect();
    let ([at], true) = (hits.as_slice(), to.len() == n) else {
        return Err(E::Format("owl exit: an animation file does not hold its name once"));
    };
    b[*at..*at + n].copy_from_slice(to.as_bytes());
    Ok(())
}

pub fn path(old: &Flight, x: &Exit) -> Res<Flight> {
    let v: Flight = take_off(old, x.way, HOLD, BLEND)?;
    let top: f64 = top_speed(&v);
    if top > TOP_SPEED {
        return Err(E::Msg(format!("owl exit: {} flies {top:.3} units a frame, faster than {TOP_SPEED}", x.name)));
    }
    Ok(v)
}

fn stage_one(rf: &mut Romfs, have: Have, outs: &mut Vec<Out>, x: &Exit) -> Res<()> {
    let from: [String; 8] = paths(EVENT);
    let to: [String; 8] = paths(x.name);
    let mut raw: Vec<Vec<u8>> = Vec::with_capacity(from.len());
    let mut ids: Vec<Option<u32>> = Vec::with_capacity(from.len());
    for f in &from {
        let z: Vec<u8> = rf.read(f)?;
        ids.push(zs::dict_of(&z));
        raw.push(if f.ends_with(".zs") { rf.zs.decompress(&z)? } else { z });
    }
    let was: [f32; 3] = anchor(&Byml::parse(&raw[BASE])?.root)?;
    let new: Flight = path(&flight(&raw[OWL], &raw[LINK], &raw[CAMERA], was)?, x)?;
    let [owl, link, camera] = &mut raw[OWL..=CAMERA] else {
        return Err(E::Format("owl exit: a flight file is missing"));
    };
    write_flight(owl, link, camera, x.at, &new)?;
    let now: Flight = flight(owl, link, camera, x.at)?;
    for b in [owl, link, camera] {
        rename_inside(b, x.name)?;
    }
    raw[FLOW] = scene_flow(&raw[FLOW], x, &now.camera)?;
    raw[TRAILS] = trail_flow(&raw[TRAILS], x)?;
    raw[BASE] = base_file(&raw[BASE], x)?;
    for (i, b) in raw.into_iter().enumerate() {
        let n: usize = b.len();
        let z: Vec<u8> = if to[i].ends_with(".zs") { zs::compress_raw(&b, ids[i])? } else { b };
        outs.push(Out { path: to[i].clone(), z, old: 0, new: n });
    }
    stack(rf, outs, have, SETTING_TABLE, |b| edited(b, |y| add_row(y, EVENT, x.name, x.name, setting_row)))?;
    stack(rf, outs, have, ANALYZED_TABLE, |b| {
        edited(b, |y| {
            add_row(y, EVENT, x.name, x.name, |r| analyzed_row(r, &now.camera))?;
            match add_children(y, &[(TALK_EVENT.to_string(), x.name.to_string())]) {
                1 => Ok(()),
                _ => Err(E::Format("owl exit: the owl's talk event lists no scenes")),
            }
        })
    })?;
    stack(rf, outs, have, BASE_TABLE, |b| {
        edited(b, |y| {
            add_row(y, &base_id(EVENT), &base_id(x.name), x.name, |r| {
                need(r, "MayaLocationParam")?.set("BancParamName", banc(x.map));
                Ok(())
            })
        })
    })?;
    stack(rf, outs, have, META_TABLE, |b| edited(b, |y| add_row(y, &meta_id(EVENT), &meta_id(x.name), x.name, |_| Ok(()))))?;
    stack(rf, outs, have, EFFECTS, |b| edited(b, |y| effect_list(y, x.name)))
}

pub fn stage(rf: &mut Romfs, have: Have, outs: &mut Vec<Out>) -> Res<()> {
    for x in &EXITS {
        stage_one(rf, have, outs, x)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fres::path::distance;
    use crate::qol::owl_flight::length;
    use crate::rsizetable::{self, Rst};
    use crate::staging::grow_out;
    use std::path::PathBuf as PB;

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        Some(Romfs::open(&p).unwrap())
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn staged(rf: &mut Romfs) -> Vec<Out> {
        let mut outs: Vec<Out> = Vec::new();
        stage(rf, &none, &mut outs).unwrap();
        outs
    }

    fn open(rf: &mut Romfs, outs: &[Out], p: &str) -> Vec<u8> {
        let o: &Out = outs.iter().find(|o| o.path == p).unwrap();
        if p.ends_with(".zs") { rf.zs.decompress(&o.z).unwrap() } else { o.z.clone() }
    }

    fn row(y: &Byml, k: &str) -> Node {
        let rows: &[Node] = y.root.as_arr().unwrap();
        rows[rows.binary_search_by(|r| id(r).as_bytes().cmp(k.as_bytes())).unwrap()].clone()
    }

    fn loaded(rf: &mut Romfs, outs: Option<&[Out]>, e: &str, at: [f32; 3]) -> Flight {
        let f: Vec<Vec<u8>> = paths(e)[OWL..=CAMERA].iter().map(|p| match outs {
            Some(o) => open(rf, o, p),
            None => rf.read_zs(p).unwrap(),
        }).collect();
        flight(&f[0], &f[1], &f[2], at).unwrap()
    }

    fn vanilla(rf: &mut Romfs) -> Flight {
        let at: [f32; 3] = anchor(&Byml::parse(&rf.read(&paths(EVENT)[BASE]).unwrap()).unwrap().root).unwrap();
        loaded(rf, None, EVENT, at)
    }

    fn at(n: &Node, k: &str) -> [f64; 3] {
        crate::fres::scene::vec3(n.get(k).unwrap()).unwrap().map(f64::from)
    }

    #[test]
    fn feat_the_names_are_as_long_as_the_games_and_the_flag_follows_the_event() {
        for x in EXITS {
            assert_eq!(x.name.len(), EVENT.len());
        }
        assert_eq!(KAKARIKO_PLAYED, format!("HavePlayedEvent.{KAKARIKO}"));
        assert_eq!(size_peer(&paths(KAKARIKO)[LINK]), Some(paths(EVENT)[LINK].clone()));
        assert_eq!(size_peer(&paths(EVENT)[LINK]), None);
    }

    #[test]
    fn feat_the_written_flight_is_the_approved_path() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        let base: Byml = Byml::parse(&open(&mut rf, &outs, &paths(KAKARIKO)[BASE])).unwrap();
        assert_eq!(anchor(&base.root).unwrap(), KAKARIKO_SPOT);
        assert_eq!(base.root.get("MayaLocationParam").unwrap().get("BancParamName"), Some(&banc("KakarikoVillage_Child")));
        let now: Flight = loaded(&mut rf, Some(&outs), KAKARIKO, KAKARIKO_SPOT);
        let old: Flight = vanilla(&mut rf);
        let want: Flight = take_off(&old, &KAKARIKO_EXIT_WAYPOINTS, HOLD, BLEND).unwrap();
        assert_eq!(now.owl.len(), 1100);
        let mut worst: [f64; 5] = [0.0; 5];
        for i in 0..1100 {
            let d: [f64; 5] = [
                distance(now.owl[i].pos, want.owl[i].pos),
                distance(now.link[i].pos, want.link[i].pos),
                distance(now.camera[i].pos, want.camera[i].pos),
                distance(now.camera[i].look, want.camera[i].look),
                distance(now.owl[i].rot, want.owl[i].rot).max(distance(now.link[i].rot, want.link[i].rot)),
            ];
            worst = [0, 1, 2, 3, 4].map(|k| worst[k].max(d[k]));
        }
        println!("worst owl, link, camera, look-at, turn: {worst:?}");
        assert!(worst.iter().all(|w| *w < 0.02), "{worst:?}");
        println!("length {:.1}, top speed {:.3}", length(&now), top_speed(&now));
        assert!((length(&now) - 319.0).abs() < 0.5 && (top_speed(&now) - 0.336).abs() < 0.002);
        assert!(distance(now.owl[0].pos, KAKARIKO_EXIT_WAYPOINTS[0]) < 0.02 && distance(now.owl[1099].pos, KAKARIKO_EXIT_WAYPOINTS[8]) < 0.02);
        for p in &KAKARIKO_EXIT_WAYPOINTS[1..] {
            let near: f64 = now.owl.iter().map(|o| distance(o.pos, *p)).fold(f64::MAX, f64::min);
            assert!(near < 0.25, "{p:?} is passed at {near}");
        }
        for f in [0, 60, 120, 549, 1099] {
            println!("frame {f}: owl {:?} camera {:?} look {:?}", now.owl[f].pos, now.camera[f].pos, now.camera[f].look);
        }
    }

    #[test]
    fn feat_the_scene_keeps_the_owl_and_link_and_loses_the_gorons() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        let p: [String; 8] = paths(KAKARIKO);
        let (a, b): (Bf, Bf) = (Bf::parse(&rf.read_zs(&paths(EVENT)[FLOW]).unwrap()).unwrap(), Bf::parse(&open(&mut rf, &outs, &p[FLOW])).unwrap());
        let (s, t): (&Timeline, &Timeline) = (&a.tls[0], &b.tls[0]);
        assert_eq!((b.name.as_str(), t.name.as_str(), t.dur), (KAKARIKO, KAKARIKO, 1100.0));
        assert_eq!((t.actors.len(), t.clips.len(), t.trigs.len()), (s.actors.len() - 4, s.clips.len() - 4, 2 * (s.clips.len() - 4)));
        let who = |t: &Timeline, c: &Clip| format!("{}.{} {} {}", t.actors[usize::from(c.actor)].name, t.actors[usize::from(c.actor)].actions[usize::from(c.act)], c.start, c.dur);
        let kept: Vec<&Clip> = s.clips.iter().filter(|c| !LEFT_OUT.iter().any(|l| s.actors[usize::from(c.actor)].name.starts_with(l))).collect();
        assert_eq!(kept.iter().map(|c| who(s, c)).collect::<Vec<String>>(), t.clips.iter().map(|c| who(t, c)).collect::<Vec<String>>());
        let ends = |t: &Timeline| t.trigs.iter().map(|g| (who(t, &t.clips[usize::from(g.clip)]), g.kind)).filter(|g| !LEFT_OUT.iter().any(|l| g.0.starts_with(l))).collect::<Vec<(String, u8)>>();
        assert_eq!(ends(s), ends(t));
        let all: Vec<&str> = t.actors.iter().filter_map(|a| a.params.as_ref()).chain(t.clips.iter().filter_map(|c| c.params.as_ref())).flat_map(|c| c.items.iter().flat_map(|x| x.1.strings())).collect();
        assert!(all.iter().all(|s| !s.contains(EVENT) || s.starts_with(SHARED)));
        assert_eq!(all.iter().filter(|s| s.contains(KAKARIKO)).count(), 2);
        assert!(!all.iter().any(|s| s.contains("DeathMountainTrail") || s.contains("Goron")));
        let e: Bf = Bf::parse(&open(&mut rf, &outs, &p[TRAILS])).unwrap();
        assert_eq!(e.tls[0].name, format!("{KAKARIKO}_Effect"));
        assert_eq!(e.tls[0].clips, Bf::parse(&rf.read_zs(&paths(EVENT)[TRAILS]).unwrap()).unwrap().tls[0].clips);
        for i in [STEPS, PARTICLES] {
            assert_eq!(open(&mut rf, &outs, &p[i]), rf.read_zs(&paths(EVENT)[i]).unwrap());
        }
        for i in OWL..=CAMERA {
            let (was, now): (Vec<u8>, Vec<u8>) = (rf.read_zs(&paths(EVENT)[i]).unwrap(), open(&mut rf, &outs, &p[i]));
            assert_eq!(was.len(), now.len());
            assert!(!now.windows(EVENT.len()).any(|w| w == EVENT.as_bytes()));
        }
    }

    #[test]
    fn feat_the_camera_rules_give_the_games_own_row_for_the_games_own_flight() {
        let Some(mut rf) = game() else { return };
        let old: Flight = vanilla(&mut rf);
        let y: Byml = rf.read_byml(ANALYZED_TABLE).unwrap();
        let was: Node = row(&y, EVENT);
        let mut now: Node = was.clone();
        analyzed_row(&mut now, &old.camera).unwrap();
        for k in ["CameraAt", "CameraPos", "CameraUp"] {
            let [a, b]: [[f64; 3]; 2] = [&was, &now].map(|r| at(r.get("RecordedCameraInfoLastFrame").unwrap(), k));
            assert!(distance(a, b) < 0.001, "{k} {a:?} {b:?}");
        }
        let [a, b]: [[f64; 3]; 2] = [&was, &now].map(|r| at(r.get("FixedTerrainCalcCenterInfo").unwrap(), "CalcCenter"));
        assert!(distance(a, b) < 0.001, "{a:?} {b:?}");
        for i in 0..2 {
            let [a, b]: [[f64; 3]; 2] = [&was, &now].map(|r| at(&r.get("AdditionalTraversePosInfo").unwrap().as_arr().unwrap()[i], "TraversePos"));
            assert!(distance(a, b) < 0.01, "{i} {a:?} {b:?}");
        }
    }

    #[test]
    fn feat_every_table_finds_the_new_scene_and_keeps_its_other_rows() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        for (t, k) in [(SETTING_TABLE, KAKARIKO.to_string()), (ANALYZED_TABLE, KAKARIKO.to_string()), (BASE_TABLE, base_id(KAKARIKO)), (META_TABLE, meta_id(KAKARIKO))] {
            let (a, b): (Byml, Byml) = (rf.read_byml(t).unwrap(), Byml::parse(&open(&mut rf, &outs, t)).unwrap());
            let (a, b): (&[Node], &[Node]) = (a.root.as_arr().unwrap(), b.root.as_arr().unwrap());
            assert!(b.windows(2).all(|w| id(&w[0]).as_bytes() < id(&w[1]).as_bytes()), "{t}");
            assert_eq!(b.len(), a.len() + 1);
            let rest: Vec<&Node> = b.iter().filter(|r| id(r) != k).collect();
            let changed: Vec<&str> = a.iter().zip(&rest).filter(|(x, y)| x != *y).map(|(x, _)| id(x)).collect();
            assert_eq!(changed, if t == ANALYZED_TABLE { vec![TALK_EVENT] } else { vec![] });
        }
        let y: Byml = Byml::parse(&open(&mut rf, &outs, SETTING_TABLE)).unwrap();
        let r: Node = row(&y, KAKARIKO);
        assert_eq!(r.get("TimelineFileName"), Some(&Node::Str(format!("Work/Event/EventFlow/{KAKARIKO}.evtm"))));
        assert_eq!(r.get("SubTimelineNames"), Some(&Node::Arr(vec![Node::Str(format!("Work/Event/EventFlow/{KAKARIKO}_Effect.evtm"))])));
        assert_eq!(r.get("EventBaseSetting"), Some(&Node::Str(base_id(KAKARIKO))));
        assert_eq!(r.get("EventXLinkSetting").unwrap().get("SLinkUserName"), Some(&Node::Str(EVENT.to_string())));
        let more: &Node = r.get("ExtraResources").unwrap();
        assert_eq!(more.get("EventAS"), row(&y, EVENT).get("ExtraResources").unwrap().get("EventAS"));
        assert_eq!(more.get("EventModelAnimations").unwrap().as_arr().unwrap().len(), 2);
        assert!(more.get("CameraAnimation").unwrap().as_str().unwrap().contains(KAKARIKO));
        let y: Byml = Byml::parse(&open(&mut rf, &outs, ANALYZED_TABLE)).unwrap();
        assert_eq!(row(&y, TALK_EVENT).get("ChildEventList"), Some(&Node::Arr([EVENT, KAKARIKO].map(|s| Node::Str(s.to_string())).to_vec())));
        let now: Flight = loaded(&mut rf, Some(&outs), KAKARIKO, KAKARIKO_SPOT);
        let r: Node = row(&y, KAKARIKO);
        assert!(distance(at(r.get("FixedTerrainCalcCenterInfo").unwrap(), "CalcCenter"), now.camera[0].pos) < 0.001);
        assert!(distance(at(r.get("RecordedCameraInfoLastFrame").unwrap(), "CameraPos"), now.camera[1099].pos) < 0.001);
        let y: Byml = Byml::parse(&open(&mut rf, &outs, BASE_TABLE)).unwrap();
        assert_eq!(row(&y, &base_id(KAKARIKO)).get("MayaLocationParam").unwrap().get("BancParamName"), Some(&banc("KakarikoVillage_Child")));
        let y: Byml = Byml::parse(&open(&mut rf, &outs, EFFECTS)).unwrap();
        assert!(y.root.get("BinaryDict").unwrap().get(KAKARIKO).is_some());
        assert_eq!(y.root.get("EsetbList").unwrap().as_arr().unwrap().iter().filter(|s| s.as_str() == Some(KAKARIKO)).count(), 1);
    }

    #[test]
    fn feat_every_new_file_gets_the_size_entry_of_the_file_it_copies() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf);
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        for o in &outs {
            let was: Option<u32> = t.get(&o.path);
            grow_out(&mut rf, &mut t, o).unwrap();
            let now: u32 = t.get(&o.path).unwrap();
            println!("{}: {was:?} -> {now} for {} bytes", o.path, o.new);
            match size_peer(&o.path) {
                Some(p) => {
                    let peer: u32 = t.get(&p).unwrap();
                    assert!(was.is_none() && now + 2048 >= peer, "{}", o.path);
                }
                None => assert!(now > was.unwrap(), "{}", o.path),
            }
        }
        assert_eq!(outs.len(), clones().len() + 5);
    }
}
