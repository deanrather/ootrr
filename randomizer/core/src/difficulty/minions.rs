use std::collections::BTreeSet as Set;
use std::f32::consts::{PI, TAU};

use crate::ainb::{self, Ainb, Param};
use crate::byml::{Byml, Node};
use crate::difficulty::enemy_presence::{presence as pres, KEY as PK};
use crate::difficulty::hook::SWITCH;
use crate::difficulty::minibosses::{self, Start, BARINADE_START, GOHMA_START, MORPHA_START, PHANTOM_START, TWINROVA_START, VOLVAGIA_START};
use crate::enemy_souls::Mode as SM;
use crate::flow_locations::dict_id;
use crate::error::{Error, Res};
use crate::murmur::murmur3_32;
use crate::pickup_pack::sizes;
use crate::placement::hash_of;
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry as SE};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const KEESE: &str = "Enemy_Keese";
pub const FIRE: &str = "Enemy_Keese_Fire";
pub const ICE: &str = "Enemy_Keese_Ice";
pub const BIRI: &str = "Enemy_Biri";
pub const ROOM: &str = "DefaultDungeonRoomIndex";
pub const MUSIC: &str = "BattlePresentation_OverriteBattlePresentation";
pub const QUIET: &str = "EnemyNoBattleBgm";
pub const ROAM: &str = "FlyingUser_WandarMaxRange";
pub const ROAM_RANGE: f32 = 3.0;
pub const NEAR: f32 = 1.0;
pub const DODONGO_PACK: &str = "Pack/Actor/Enemy_DungeonBoss_Dodongo.pack.zs";
pub const DODONGO_PARAM: &str = "GameParameter/DungeonBossDodongoParam/Enemy_DungeonBoss_Dodongo.game__enemy__DungeonBossDodongoParam.bgyml";
pub const STAGES: &str = "SpawnBabyDodongoParams";
pub const AFTER_ROLL: &str = "RollingAfterSpawnNum";
pub const COUNTS: [&str; 4] = [AFTER_ROLL, "RollingHitWallSafeAreaSpawnNum", "RollingHitWallSpawnNum", "VacuumSpawnNum"];
pub const FIRST_BABIES: i32 = 2;
pub const NOTE: &str = "Bosses bring a few weak enemies: Keese with Gohma, Phantom Ganon, Morpha and Bongo Bongo, Fire Keese with Volvagia, Fire and Ice Keese with Twinrova and Biri with Barinade. King Dodongo calls Baby Dodongos from the start and calls more of them. They appear when the fight starts and leave when the boss is beaten, except Bongo Bongo's Keese, which are there from the start and stay after the fight. Ganondorf and Ganon are unchanged.";
pub const SOULS_NOTE: &str = "Bosses bring a few weak enemies, each only once you have its soul, or the dungeon's soul when souls are grouped by region: Keese with Gohma, Phantom Ganon, Morpha and Bongo Bongo, Fire Keese with Volvagia, Fire and Ice Keese with Twinrova and Biri with Barinade. They appear when the fight starts and leave when the boss is beaten, except Bongo Bongo's Keese, which are there from the start and stay after the fight. King Dodongo calls no Baby Dodongos, and Queen Gohma's eggs hatch no larvae. Ganondorf and Ganon are unchanged.";
pub const BARE_NOTE: &str = "With Enemy Souls on, King Dodongo calls no Baby Dodongos, and Queen Gohma's eggs hatch no larvae.";
pub const EGG: &str = "Enemy_DungeonBoss_Gohma_Egg";
pub const EGG_PACK: &str = "Pack/Actor/Enemy_DungeonBoss_Gohma_Egg.pack.zs";
pub const EGG_ACTOR: &str = "Actor/Enemy_DungeonBoss_Gohma_Egg.engine__actor__ActorParam.bgyml";
pub const EGG_SHARED_AI_INFO: &str = "AI/AIInfo/Enemy_Gohma_Egg.engine__actor__AIInfo.bgyml";
pub const EGG_AI_INFO: &str = "AI/AIInfo/Enemy_DungeonBoss_Gohma_Egg.engine__actor__AIInfo.bgyml";
pub const EGG_SHARED_AI: &str = "AI/Enemy_Gohma_Egg.root.ainb";
pub const EGG_AI: &str = "AI/Enemy_DungeonBoss_Gohma_Egg.root.ainb";
pub const EGG_AI_TITLE: &str = "Enemy_DungeonBoss_Gohma_Egg.root";
pub const EGG_AI_REF_OLD: &str = "Work/AI/Root/Enemy_Gohma_Egg.root.ain";
pub const EGG_AI_REF_NEW: &str = "Work/AI/Root/Enemy_DungeonBoss_Gohma_Egg.root.ain";
const EGG_WAKE_NODE: usize = 6;
const EGG_WAKE_CLASS: &str = "OneShotActorHolderTryCancelSleepActor";
const EGG_TRIGGER_SEL: usize = 105;
const EGG_TRIGGER_DUMMY: usize = 106;
const EGG_ATTENTION_OFF: usize = 129;
const EGG_FALLBACK_SEL: usize = 138;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub boss: &'static str,
    pub fixed: &'static str,
    pub free: &'static str,
    pub at: [f32; 3],
    pub mid: [f32; 3],
    pub ring: f32,
    pub foes: &'static [&'static str],
    pub start: Option<Start>,
}

pub const ROOMS: [Room; 7] = [
    Room {
        boss: "Enemy_DungeonBoss_Gohma",
        fixed: "Banc/InsideTheDekuTree/InsideTheDekuTree_Static.bcett.byml.zs",
        free: "Banc/InsideTheDekuTree/InsideTheDekuTree_Dynamic.bcett.byml.zs",
        at: [18.49, 59.97, 67.79],
        mid: [20.0, 50.5, 67.8],
        ring: 5.0,
        foes: &[KEESE, KEESE, KEESE],
        start: Some(GOHMA_START),
    },
    Room {
        boss: "Enemy_DungeonBoss_Barinade",
        fixed: "Banc/InsideJabuJabuBelly/InsideJabuJabuBelly_Static.bcett.byml.zs",
        free: "Banc/InsideJabuJabuBelly/InsideJabuJabuBelly_Dynamic.bcett.byml.zs",
        at: [42.27, 100.65, -112.1],
        mid: [42.3, 103.5, -112.1],
        ring: 8.0,
        foes: &[BIRI, BIRI, BIRI],
        start: Some(BARINADE_START),
    },
    Room {
        boss: "Enemy_DungeonBoss_PhantomGanon",
        fixed: "Banc/ForestTemple/ForestTemple_Static.bcett.byml.zs",
        free: "Banc/ForestTemple/ForestTemple_Dynamic.bcett.byml.zs",
        at: [-0.09, 80.91, -62.58],
        mid: [0.0, 78.2, -62.5],
        ring: 5.0,
        foes: &[KEESE, KEESE, KEESE],
        start: Some(PHANTOM_START),
    },
    Room {
        boss: "Enemy_DungeonBoss_Volvagia",
        fixed: "Banc/FireTemple/FireTemple_Static.bcett.byml.zs",
        free: "Banc/FireTemple/FireTemple_Dynamic.bcett.byml.zs",
        at: [-80.63, 93.33, 16.31],
        mid: [-80.2, 106.0, 0.0],
        ring: 6.0,
        foes: &[FIRE, FIRE, FIRE],
        start: Some(VOLVAGIA_START),
    },
    Room {
        boss: "Enemy_DungeonBoss_Morpha",
        fixed: "Banc/WaterTemple/WaterTemple_Static.bcett.byml.zs",
        free: "Banc/WaterTemple/WaterTemple_Dynamic.bcett.byml.zs",
        at: [-4.5, 129.26, -91.8],
        mid: [-4.5, 133.5, -91.8],
        ring: 6.0,
        foes: &[KEESE, KEESE, KEESE],
        start: Some(MORPHA_START),
    },
    Room {
        boss: "Enemy_DungeonBoss_BongoBongo",
        fixed: "Banc/ShadowTemple/ShadowTemple_Static.bcett.byml.zs",
        free: "Banc/ShadowTemple/ShadowTemple_Dynamic.bcett.byml.zs",
        at: [-138.33, -11.46, 48.1],
        mid: [-138.3, -8.0, 30.1],
        ring: 5.0,
        foes: &[KEESE, KEESE, KEESE],
        start: None,
    },
    Room {
        boss: "Enemy_DungeonBoss_Twinrova",
        fixed: "Banc/SpiritTemple/SpiritTemple_Static.bcett.byml.zs",
        free: "Banc/SpiritTemple/SpiritTemple_Dynamic.bcett.byml.zs",
        at: [12.66, 144.65, -145.25],
        mid: [0.0, 146.0, -157.9],
        ring: 6.0,
        foes: &[FIRE, ICE, FIRE, ICE],
        start: Some(TWINROVA_START),
    },
];

fn actors(y: &Byml) -> &[Node] {
    y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[])
}

fn pos(a: &Node) -> Option<[f32; 3]> {
    match a.get("Translate")?.as_arr()? {
        [Node::F32(x), Node::F32(y), Node::F32(z)] => Some([*x, *y, *z]),
        _ => None,
    }
}

pub fn room_of(y: &Byml, r: &Room) -> Res<i32> {
    let a: &Node = actors(y)
        .iter()
        .find(|a| a.get("Gyaml").and_then(|g| g.as_str()) == Some(r.boss))
        .ok_or_else(|| Error::Msg(format!("{} is not in {}, the game files differ", r.boss, r.fixed)))?;
    let p: [f32; 3] = pos(a).ok_or_else(|| Error::Msg(format!("{} has no place in {}, the game files differ", r.boss, r.fixed)))?;
    if (0..3).any(|i| (p[i] - r.at[i]).abs() > NEAR) {
        return Err(Error::Msg(format!("{} stands at {p:?} and not at {:?}, the game files differ", r.boss, r.at)));
    }
    match a.get("Dynamic").and_then(|d| d.get(ROOM)) {
        Some(Node::I32(n)) => Ok(*n),
        _ => Err(Error::Msg(format!("{} has no dungeon room in {}, the game files differ", r.boss, r.fixed))),
    }
}

pub fn hashes(y: &Byml, used: &mut Set<u64>) {
    used.extend(actors(y).iter().filter_map(hash_of));
}

pub fn fresh(seed: &str, used: &mut Set<u64>) -> u64 {
    let b: &[u8] = seed.as_bytes();
    let mut h: u64 = ((murmur3_32(b, 0x4f4f) as u64) << 32) | murmur3_32(b, 0x5452) as u64;
    while h == 0 || !used.insert(h) {
        h = h.wrapping_add(1);
    }
    h
}

pub fn spots(r: &Room) -> Vec<([f32; 3], f32)> {
    let n: usize = r.foes.len();
    (0..n)
        .map(|i| {
            let t: f32 = TAU * (i as f32 + 0.5) / n as f32;
            ([r.mid[0] + r.ring * t.sin(), r.mid[1], r.mid[2] + r.ring * t.cos()], if t > PI { t - TAU } else { t })
        })
        .collect()
}

pub fn foe(gyaml: &str, hash: u64, room: i32, at: [f32; 3], yaw: f32) -> Node {
    let mut d: Vec<(String, Node)> = vec![(MUSIC.to_string(), Node::Str(QUIET.to_string())), (ROOM.to_string(), Node::I32(room))];
    if gyaml != BIRI {
        d.push((ROAM.to_string(), Node::F32(ROAM_RANGE)));
    }
    let id: Node = Node::Map(vec![("ID".to_string(), Node::U64(hash))]);
    Node::Map(vec![
        ("Dynamic".to_string(), Node::Map(d)),
        ("Gyaml".to_string(), Node::Str(gyaml.to_string())),
        ("Hash".to_string(), Node::U64(hash)),
        ("Phive".to_string(), Node::Map(vec![("Placement".to_string(), id)])),
        ("Rotate".to_string(), Node::Arr(vec![Node::F32(0.0), Node::F32(yaw), Node::F32(0.0)])),
        ("SRTHash".to_string(), Node::U32(murmur3_32(&hash.to_le_bytes(), 0))),
        ("Translate".to_string(), Node::Arr(at.iter().map(|v| Node::F32(*v)).collect())),
    ])
}

pub fn place(y: &mut Byml, r: &Room, room: i32, used: &mut Set<u64>, souls: &[Option<String>]) -> Res<usize> {
    let list: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or_else(|| Error::Msg(format!("{} has no actor list", r.free)))?;
    let at: Vec<([f32; 3], f32)> = spots(r);
    for (i, g) in r.foes.iter().enumerate() {
        let h: u64 = fresh(&format!("ootrr/minion/{}/{i}", r.boss), used);
        let mut a: Node = foe(g, h, room, at[i].0, at[i].1);
        if let Some(Some(s)) = souls.get(i) {
            a.set(PK, pres(s));
        }
        list.push(a);
    }
    Ok(r.foes.len())
}

fn each_stage(raw: &[u8], f: impl Fn(&mut Node) -> Res<()>) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let list: &mut Vec<Node> = y
        .root
        .get_mut(STAGES)
        .and_then(|a| a.as_arr_mut())
        .filter(|a| !a.is_empty())
        .ok_or(Error::Format("King Dodongo has no Baby Dodongo stages, the game files differ"))?;
    for s in list.iter_mut() {
        if !matches!(s, Node::Map(_)) {
            return Err(Error::Format("a Baby Dodongo stage of King Dodongo is not a map, the game files differ"));
        }
        f(s)?;
    }
    y.write()
}

pub fn babies(raw: &[u8]) -> Res<Option<Vec<u8>>> {
    Ok(Some(each_stage(raw, |s| {
        let was: i32 = match s.get(AFTER_ROLL) {
            Some(Node::I32(n)) => *n,
            None => 0,
            Some(_) => return Err(Error::Format("King Dodongo counts his Baby Dodongos in an unknown way, the game files differ")),
        };
        s.set(AFTER_ROLL, Node::I32(if was <= 0 { FIRST_BABIES } else { was + 1 }));
        Ok(())
    })?))
}

pub fn no_babies(raw: &[u8]) -> Res<Vec<u8>> {
    each_stage(raw, |s| {
        for k in COUNTS {
            s.set(k, Node::I32(0));
        }
        Ok(())
    })
}

pub fn bare(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    Ok(vec![
        edit_zs(rf, have, DODONGO_PACK, |raw| {
            let mut es: Vec<SE> = sarc::parse(raw)?;
            let p: &SE = sarc::get(&es, DODONGO_PARAM).ok_or(Error::Format("King Dodongo has no parameter file, the game files differ"))?;
            let d: Vec<u8> = no_babies(&p.data)?;
            sarc::set(&mut es, DODONGO_PARAM, d);
            sarc::write(&es)
        })?,
        edit_zs(rf, have, EGG_PACK, no_larvae)?,
    ])
}

fn child_range(p: &Param) -> Option<std::ops::Range<usize>> {
    let s: usize = p.pl[0][0] as usize + p.pl[1][0] as usize;
    let e: usize = s + p.pl[2][0] as usize;
    (e <= p.plugs.len()).then_some(s..e)
}

fn retarget_child(a: &mut Ainb, from: usize, old: usize, to: usize) -> Res<()> {
    let p: &mut Param = a.params.get_mut(from).ok_or(Error::Format("Queen Gohma's egg AI selector is missing, the game files differ"))?;
    let r: std::ops::Range<usize> = child_range(p).ok_or(Error::Format("Queen Gohma's egg AI plugs are out of range, the game files differ"))?;
    let hits: Vec<usize> = r.filter(|&j| p.plugs[j].a as usize == old).collect();
    if hits.len() != 1 {
        return Err(Error::Format("Queen Gohma's egg AI hatch link changed, the game files differ"));
    }
    p.plugs[hits[0]].a = to as u32;
    Ok(())
}

pub fn larvaless_ai(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.els.len() <= EGG_FALLBACK_SEL {
        return Err(Error::Format("Queen Gohma's egg AI graph is smaller than expected, the game files differ"));
    }
    if a.el_name(EGG_WAKE_NODE) != EGG_WAKE_CLASS
        || a.el_type(EGG_TRIGGER_SEL) != SWITCH
        || a.el_name(EGG_TRIGGER_DUMMY) != "ExecuteGenericDummyAction"
        || a.el_name(EGG_ATTENTION_OFF) != "OneShotAttentionSenderChangeValid"
        || a.el_type(EGG_FALLBACK_SEL) != SWITCH
    {
        return Err(Error::Format("Queen Gohma's egg AI nodes moved, the game files differ"));
    }
    if (0..a.els.len()).filter(|&i| a.el_name(i) == EGG_WAKE_CLASS).count() != 1 {
        return Err(Error::Format("Queen Gohma's egg AI has unexpected hatch nodes, the game files differ"));
    }
    for (i, p) in a.params.iter().enumerate() {
        let Some(r) = child_range(p) else {
            return Err(Error::Format("Queen Gohma's egg AI plugs are out of range, the game files differ"));
        };
        if r.clone().any(|j| p.plugs[j].a as usize == EGG_WAKE_NODE) && i != EGG_TRIGGER_SEL && i != EGG_FALLBACK_SEL {
            return Err(Error::Format("Queen Gohma's egg AI has another hatch caller, the game files differ"));
        }
    }
    retarget_child(&mut a, EGG_TRIGGER_SEL, EGG_WAKE_NODE, EGG_TRIGGER_DUMMY)?;
    retarget_child(&mut a, EGG_FALLBACK_SEL, EGG_WAKE_NODE, EGG_ATTENTION_OFF)?;
    ainb::retitle(&mut a, EGG_AI_TITLE);
    let issues: Vec<String> = ainb::audit(&a);
    if !issues.is_empty() {
        return Err(Error::Msg(format!("Queen Gohma's egg AI audit failed: {}", issues.join("; "))));
    }
    a.write()
}

pub fn egg_ai_info(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    if y.root.get("RootAIRef").and_then(Node::as_str) != Some(EGG_AI_REF_OLD) {
        return Err(Error::Format("Queen Gohma's egg AIInfo points elsewhere, the game files differ"));
    }
    y.root.set("RootAIRef", Node::Str(EGG_AI_REF_NEW.to_string()));
    y.write()
}

fn set_ai_info_ref(raw: &[u8], file: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    if !matches!(y.root, Node::Map(_)) {
        return Err(Error::Format("Queen Gohma's egg actor file is not a map, the game files differ"));
    }
    if !matches!(y.root.get("Components"), Some(Node::Map(_))) {
        y.root.set("Components", Node::Map(Vec::new()));
    }
    let comps: &mut Node = y.root.get_mut("Components").ok_or(Error::Format("Queen Gohma's egg actor has no components"))?;
    comps.set("AIInfoRef", Node::Str(format!("?{file}")));
    y.write()
}

pub fn no_larvae(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<SE> = sarc::parse(raw)?;
    if sarc::get(&es, EGG_AI_INFO).is_some() || sarc::get(&es, EGG_AI).is_some() {
        return Err(Error::Format("Queen Gohma's eggs already have a private AI graph, the game files differ"));
    }
    let shared_info: &SE = sarc::get(&es, EGG_SHARED_AI_INFO).ok_or(Error::Format("Queen Gohma's eggs have no AIInfo file, the game files differ"))?;
    let shared_ai: &SE = sarc::get(&es, EGG_SHARED_AI).ok_or(Error::Format("Queen Gohma's eggs have no AI graph, the game files differ"))?;
    let actor: &SE = sarc::get(&es, EGG_ACTOR).ok_or(Error::Format("Queen Gohma's eggs have no actor file, the game files differ"))?;
    let info: Vec<u8> = egg_ai_info(&shared_info.data)?;
    let ai: Vec<u8> = larvaless_ai(&shared_ai.data)?;
    let a: Vec<u8> = set_ai_info_ref(&actor.data, EGG_AI_INFO)?;
    sarc::set(&mut es, EGG_ACTOR, a);
    sarc::set(&mut es, EGG_AI_INFO, info);
    sarc::set(&mut es, EGG_AI, ai);
    sarc::write(&es)
}

pub fn size(rf: &mut Romfs, t: &mut Rst) -> Res<()> {
    let es: Vec<SE> = sarc::parse(&rf.read_zs(EGG_PACK)?)?;
    let peer_info: &SE = sarc::get(&es, EGG_SHARED_AI_INFO).ok_or(Error::Format("Queen Gohma's eggs have no AIInfo file, the game files differ"))?;
    let peer_ai: &SE = sarc::get(&es, EGG_SHARED_AI).ok_or(Error::Format("Queen Gohma's eggs have no AI graph, the game files differ"))?;
    let info: Vec<u8> = egg_ai_info(&peer_info.data)?;
    let ai: Vec<u8> = larvaless_ai(&peer_ai.data)?;
    let n_info: u32 = sizes::file_size(t, &[(peer_info.name.clone(), peer_info.data.len())], EGG_AI_INFO, info.len())?;
    let n_ai: u32 = sizes::file_size(t, &[(peer_ai.name.clone(), peer_ai.data.len())], EGG_AI, ai.len())?;
    t.set_size(EGG_AI_INFO, n_info)?;
    t.set_size(EGG_AI, n_ai)?;
    Ok(())
}

fn pack_of(g: &str) -> String {
    format!("Pack/Actor/{g}.pack.zs")
}

fn source(rf: &mut Romfs, have: Have, p: &str) -> Res<Vec<u8>> {
    match have(p) {
        Some(b) => Ok(b),
        None => rf.read(p),
    }
}

pub fn signalled(rf: &mut Romfs, have: Have, r: &Room, start: &Start, souls: &[Option<String>]) -> Res<Vec<Out>> {
    let z: Vec<u8> = source(rf, have, r.fixed)?;
    let dict: u32 = dict_id(&z).unwrap_or(BANC_DICT);
    let mut raw: Vec<u8> = rf.zs.decompress(&z)?;
    let mut y: Byml = Byml::parse(&raw)?;
    room_of(&y, r)?;
    let old: usize = raw.len();
    let dz: Vec<u8> = source(rf, have, r.free)?;
    raw.extend(rf.zs.decompress(&dz)?);
    let at: Vec<([f32; 3], f32)> = spots(r);
    let mut plans: Vec<minibosses::Plan> = Vec::new();
    for (i, g) in r.foes.iter().enumerate() {
        let seed: String = format!("ootrr/minion/{}/{i}", r.boss);
        let (p, a): ([f32; 3], f32) = at[i];
        let make = |hash: u64, room: i32| -> Node { foe(g, hash, room, p, a) };
        plans.push(minibosses::attach(&mut y, &raw, r.boss, r.fixed, g, &seed, &make)?);
    }
    let bytes: Vec<u8> = y.write()?;
    let banc: Out = Out { path: r.fixed.to_string(), old, new: bytes.len(), z: zs::compress_raw(&bytes, Some(dict))? };
    let logic: String = plans[0].logic.clone();
    let was: Vec<u8> = source(rf, have, &logic)?;
    let mut a: Ainb = Ainb::parse(&was)?;
    for (i, p) in plans.iter().enumerate() {
        minibosses::wire_soul(&mut a, Some(&p.heart), &p.id, Some(start), souls.get(i).and_then(|s| s.as_deref()))?;
    }
    let g: Vec<u8> = a.write()?;
    Ok(vec![banc, Out { path: logic, old: was.len(), new: g.len(), z: g }])
}

pub fn stage(rf: &mut Romfs, have: Have, mode: SM) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    for r in ROOMS.iter() {
        for g in r.foes {
            rf.read(&pack_of(g)).map_err(|_| Error::Msg(format!("the game has no {g}, the game files differ")))?;
        }
        let souls: Vec<Option<String>> = r.foes.iter().map(|g| minibosses::soul(mode, g, r.fixed, r.boss)).collect::<Res<_>>()?;
        if let Some(start) = &r.start {
            outs.extend(signalled(rf, have, r, start, &souls)?);
            continue;
        }
        let z: Vec<u8> = match have(r.fixed) {
            Some(b) => b,
            None => rf.read(r.fixed)?,
        };
        let fixed: Byml = Byml::parse(&rf.zs.decompress(&z)?)?;
        let room: i32 = room_of(&fixed, r)?;
        let mut used: Set<u64> = Set::new();
        hashes(&fixed, &mut used);
        outs.push(edit_zs(rf, have, r.free, |raw| {
            let mut y: Byml = Byml::parse(raw)?;
            hashes(&y, &mut used);
            place(&mut y, r, room, &mut used, &souls)?;
            y.write()
        })?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boss(r: &Room, at: [f32; 3], room: Option<i32>) -> Node {
        let mut m: Vec<(String, Node)> = vec![("Gyaml".to_string(), Node::Str(r.boss.to_string())), ("Hash".to_string(), Node::U64(7))];
        if let Some(n) = room {
            m.insert(0, ("Dynamic".to_string(), Node::Map(vec![(ROOM.to_string(), Node::I32(n))])));
        }
        m.push(("Translate".to_string(), Node::Arr(at.iter().map(|v| Node::F32(*v)).collect())));
        Node::Map(m)
    }

    fn scene(list: Vec<Node>) -> Byml {
        Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(list))]), version: 7, big: false }
    }

    #[test]
    fn the_room_comes_from_the_boss_and_a_moved_boss_is_refused() {
        let r: &Room = &ROOMS[0];
        assert_eq!(room_of(&scene(vec![boss(r, r.at, Some(10))]), r).unwrap(), 10);
        assert!(room_of(&scene(vec![boss(r, [r.at[0] + 3.0, r.at[1], r.at[2]], Some(10))]), r).is_err());
        assert!(room_of(&scene(vec![boss(r, r.at, None)]), r).is_err());
        assert!(room_of(&scene(Vec::new()), r).is_err());
    }

    #[test]
    fn the_minions_join_the_room_with_fresh_hashes() {
        let r: &Room = &ROOMS[6];
        let mut y: Byml = scene(vec![boss(r, r.at, Some(33))]);
        let mut used: Set<u64> = Set::new();
        hashes(&y, &mut used);
        let first: u64 = fresh(&format!("ootrr/minion/{}/0", r.boss), &mut Set::new());
        used.insert(first);
        assert_eq!(place(&mut y, r, 33, &mut used, &[]).unwrap(), 4);
        let list: &[Node] = actors(&y);
        assert_eq!(list.len(), 5);
        let ids: Set<u64> = list.iter().filter_map(hash_of).collect();
        assert_eq!(ids.len(), 5);
        assert!(!ids.contains(&first));
        for (i, a) in list[1..].iter().enumerate() {
            assert_eq!(a.get("Gyaml").and_then(|g| g.as_str()), Some(r.foes[i]));
            let d: &Node = a.get("Dynamic").unwrap();
            assert_eq!(d.get(ROOM), Some(&Node::I32(33)));
            assert_eq!(d.get(MUSIC).and_then(|v| v.as_str()), Some(QUIET));
            assert_eq!(d.get(ROAM), Some(&Node::F32(ROAM_RANGE)));
            assert_eq!(a.get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), a.get("Hash"));
            assert!(a.get(PK).is_none());
            let p: [f32; 3] = pos(a).unwrap();
            let far: f32 = ((p[0] - r.mid[0]).powi(2) + (p[2] - r.mid[2]).powi(2)).sqrt();
            assert!((far - r.ring).abs() < 0.01 && p[1] == r.mid[1]);
            let Node::Map(m) = a else { panic!() };
            assert!(m.windows(2).all(|w| w[0].0 < w[1].0));
            assert!(matches!(a.get("Rotate").and_then(|v| v.as_arr()), Some([Node::F32(_), Node::F32(yaw), Node::F32(_)]) if yaw.abs() <= PI));
        }
        let back: Byml = Byml::parse(&y.write().unwrap()).unwrap();
        assert_eq!(back.root, y.root);
    }

    #[test]
    fn feat_with_enemy_souls_each_placed_minion_waits_for_its_own_soul() {
        let r: &Room = &ROOMS[6];
        let mut y: Byml = scene(vec![boss(r, r.at, Some(33))]);
        let souls: Vec<Option<String>> = vec![Some("Ootrr_EnemySoul_Keese".to_string()), None, Some("Ootrr_EnemySoul_Region_Spirit".to_string()), Some("Ootrr_EnemySoul_Keese".to_string())];
        assert_eq!(place(&mut y, r, 33, &mut Set::new(), &souls).unwrap(), 4);
        for (a, s) in actors(&y)[1..].iter().zip(souls.iter()) {
            assert_eq!(a.get(PK), s.as_deref().map(pres).as_ref());
            let Node::Map(m) = a else { panic!() };
            assert!(m.windows(2).all(|w| w[0].0 < w[1].0));
        }
    }

    #[test]
    fn a_biri_gets_no_flying_range() {
        let a: Node = foe(BIRI, 5, 15, [1.0, 2.0, 3.0], 0.0);
        assert!(a.get("Dynamic").unwrap().get(ROAM).is_none());
        assert_eq!(a.get("Dynamic").unwrap().get(ROOM), Some(&Node::I32(15)));
    }

    #[test]
    fn every_room_has_its_own_files_and_a_few_minions() {
        let files: Set<&str> = ROOMS.iter().flat_map(|r| [r.fixed, r.free]).collect();
        assert_eq!(files.len(), ROOMS.len() * 2);
        for r in ROOMS.iter() {
            assert!((3..=4).contains(&r.foes.len()));
            assert!(r.fixed.ends_with("_Static.bcett.byml.zs") && r.free == r.fixed.replace("_Static", "_Dynamic"));
        }
    }

    #[test]
    fn every_room_waits_for_the_introduction_of_its_boss() {
        for r in ROOMS.iter().filter(|r| !r.boss.ends_with("BongoBongo")) {
            let st: Start = r.start.unwrap();
            assert!(st.intro.ends_with("_BossIn") && !st.intro.contains("Dodongo"), "{}", r.boss);
        }
        assert_eq!(ROOMS[0].start, Some(GOHMA_START));
        for s in minibosses::SPOTS.iter() {
            let r: &Room = ROOMS.iter().find(|r| r.boss == s.actor).unwrap();
            assert_eq!(r.start, s.start, "{}: the miniboss and the minions come together", s.boss);
            assert_eq!(r.fixed, s.file);
        }
    }

    #[test]
    fn the_shadow_temple_static_map_is_not_edited_by_minions() {
        let r: &Room = ROOMS.iter().find(|r| r.boss.ends_with("BongoBongo")).unwrap();
        assert_eq!(r.start, None);
        assert!(r.fixed.contains("ShadowTemple_Static") && r.free.contains("ShadowTemple_Dynamic"));
        assert!(NOTE.contains("Bongo Bongo's Keese") && NOTE.contains("stay after the fight"));
        assert!(!NOTE.contains(';') && !NOTE.contains("untested"));
    }

    #[test]
    fn king_dodongo_calls_babies_from_the_start() {
        let st = |n: Option<i32>| {
            let mut m: Vec<(String, Node)> = vec![("HPRate".to_string(), Node::F32(1.0))];
            if let Some(v) = n {
                m.push((AFTER_ROLL.to_string(), Node::I32(v)));
            }
            Node::Map(m)
        };
        let y: Byml = Byml { root: Node::Map(vec![(STAGES.to_string(), Node::Arr(vec![st(None), st(Some(2)), st(Some(3))]))]), version: 7, big: false };
        let out: Byml = Byml::parse(&babies(&y.write().unwrap()).unwrap().unwrap()).unwrap();
        let got: Vec<Option<&Node>> = out.root.get(STAGES).unwrap().as_arr().unwrap().iter().map(|s| s.get(AFTER_ROLL)).collect();
        assert_eq!(got, vec![Some(&Node::I32(2)), Some(&Node::I32(3)), Some(&Node::I32(4))]);
        let none: Byml = Byml { root: Node::Map(vec![("Other".to_string(), Node::I32(1))]), version: 7, big: false };
        assert!(babies(&none.write().unwrap()).is_err());
    }

    #[test]
    fn feat_with_enemy_souls_king_dodongo_calls_no_baby_dodongo_at_any_stage() {
        let st = |n: Option<i32>| {
            let mut m: Vec<(String, Node)> = vec![("HPRate".to_string(), Node::F32(1.0)), ("RollingHitWallSafeAreaSpawnNum".to_string(), Node::I32(0))];
            if let Some(v) = n {
                m.push((AFTER_ROLL.to_string(), Node::I32(v)));
                m.push(("VacuumSpawnNum".to_string(), Node::I32(v)));
            }
            Node::Map(m)
        };
        let y: Byml = Byml { root: Node::Map(vec![(STAGES.to_string(), Node::Arr(vec![st(None), st(Some(2)), st(Some(3))]))]), version: 7, big: false };
        let out: Byml = Byml::parse(&no_babies(&y.write().unwrap()).unwrap()).unwrap();
        for s in out.root.get(STAGES).unwrap().as_arr().unwrap() {
            let got: Vec<Option<&Node>> = COUNTS.iter().map(|k| s.get(k)).collect();
            assert_eq!(got, vec![Some(&Node::I32(0)); 4]);
            assert_eq!(s.get("HPRate"), Some(&Node::F32(1.0)));
        }
        let none: Byml = Byml { root: Node::Map(vec![("Other".to_string(), Node::I32(1))]), version: 7, big: false };
        assert!(no_babies(&none.write().unwrap()).is_err());
    }

    fn file(name: &str, root: Vec<(&str, Node)>) -> SE {
        let y: Byml = Byml { root: Node::Map(root.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), version: 7, big: false };
        SE { name: name.to_string(), data: y.write().unwrap() }
    }

    #[test]
    fn feat_with_enemy_souls_the_boss_egg_ai_info_and_actor_ref_switch_to_its_private_ai() {
        let s = |v: &str| Node::Str(v.to_string());
        let shared_info: SE = file(EGG_SHARED_AI_INFO, vec![("RootAIRef", s(EGG_AI_REF_OLD))]);
        let own_info: Byml = Byml::parse(&egg_ai_info(&shared_info.data).unwrap()).unwrap();
        assert_eq!(own_info.root.get("RootAIRef").and_then(Node::as_str), Some(EGG_AI_REF_NEW));
        let wrong_info: SE = file(EGG_SHARED_AI_INFO, vec![("RootAIRef", s("Work/AI/Root/Other.root.ain"))]);
        assert!(egg_ai_info(&wrong_info.data).is_err());
        let actor: SE = file(EGG_ACTOR, vec![("$parent", s("Work/Actor/Enemy_Gohma_Egg.engine__actor__ActorParam.gyml")), ("Components", Node::Map(vec![("LODRef".to_string(), s("?x"))]))]);
        let patched: Byml = Byml::parse(&set_ai_info_ref(&actor.data, EGG_AI_INFO).unwrap()).unwrap();
        assert_eq!(patched.root.get("Components").and_then(|c| c.get("AIInfoRef")).and_then(Node::as_str), Some(format!("?{EGG_AI_INFO}").as_str()));
        assert_eq!(patched.root.get("Components").and_then(|c| c.get("LODRef")), Some(&s("?x")));
        assert!(patched.root.get("Components").and_then(|c| c.get("ActorHolderRef")).is_none());
    }
}
