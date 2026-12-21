use std::collections::BTreeSet as BS;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::dead_hand::{HAND_CLASS, MOB_CLASS, MOB_HAND_CLASS};
use crate::custom_enemies::pack::{self as pk, Made, Tables};
use crate::difficulty::ambush::{actor, euler, fresh, link, list, Frame};
use crate::difficulty::darkness::{DarknessPlan, HandsConfig, MapPlan, Tier, STORM};
use crate::difficulty::encounters::{APPEAR, RING};
use crate::difficulty::gates::{
    id_for, map_file, BOOL, CREATE, DELETE, DELAY_NODE, F32, GRAPH, INT, NAME, NODE, RESPAWN,
    SHARED, STR,
};
use crate::difficulty::saved_flags;
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::gerudo_card::{multi_node, AND, OR};
use crate::modpack::Pack;
use crate::murmur::murmur3_32;
use crate::pickup_pack::sizes::file_size;
use crate::pickup_pack::PACK_DICT;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const BGM_BASE: &str = "AreaBgmOverrideActor_BgmDungeon";
pub const BGM_PREFIX: &str = "AreaBgmOverrideActor_OotrrDark_";
pub const STALCHILD_AUTO: &str =
    "Scene/Component/AutoPlacementMgrParam/Enemy_Stalchild.game__scene__AutoPlacementMgrParam.bgyml";
pub const LOGIC_PREFIX: &str = "Ootrr_Darkness_";
const SEED: &str = "ootrr extra darkness";
const SETTLE_FRAMES: f32 = 60.0;
const ENV_HOLD: &str = "HoldWmSetEnvPalette";
const ENV_DEFAULT: &str = "HoldWmSetForceDefaultEnvPalette";
const WEATHER_HOLD: &str = "HoldWmSetWeather";
const WEATHER_DEFAULT: &str = "HoldWmSetWeatherDefault";
const RIDDLE: &str = "TriggerGeneralStartReadRiddle";
const ROOM_KEY: &str = "DefaultDungeonRoomIndex";

#[derive(Clone, Copy)]
pub struct MobSpot {
    pub pos: [f32; 3],
    pub rot_deg: f32,
    pub room: Option<i32>,
}

#[derive(Clone, Copy)]
pub struct PocMap {
    pub map: &'static str,
    pub bgm_pos: [f32; 3],
    pub mobs: &'static [MobSpot],
    pub auto_hands: bool,
}

const GRAVEYARD_MOBS: [MobSpot; 1] = [MobSpot {
    pos: [33.987, 104.5, 9.943],
    rot_deg: 315.0,
    room: None,
}];

const DEKU_MOBS: [MobSpot; 2] = [
    MobSpot { pos: [2.87, 100.037, -6.567], rot_deg: 272.621, room: Some(0) },
    MobSpot { pos: [-39.379, 120.289, 1.688], rot_deg: 0.0, room: Some(3) },
];

pub const POC_MAPS: [PocMap; 3] = [
    PocMap {
        map: "Graveyard_Child",
        bgm_pos: [33.987, 104.5, 9.943],
        mobs: &GRAVEYARD_MOBS,
        auto_hands: true,
    },
    PocMap {
        map: "KakarikoVillage_Child",
        bgm_pos: [0.0, 100.0, 0.0],
        mobs: &[],
        auto_hands: false,
    },
    PocMap {
        map: "InsideTheDekuTree",
        bgm_pos: [2.87, 100.037, -6.567],
        mobs: &DEKU_MOBS,
        auto_hands: true,
    },
];

pub fn bgm_actor_name(track: &str) -> String {
    format!("{BGM_PREFIX}{track}")
}

pub fn auto_param_path(map: &str) -> String {
    format!("Scene/Component/AutoPlacementMgrParam/Ootrr_DeadHandHand_{map}.game__scene__AutoPlacementMgrParam.bgyml")
}

pub fn game_banc_param_path(map: &str) -> String {
    format!("Banc/GameBancParam/{map}.game__banc__GameBancParam.bgyml")
}

pub fn logic_paths(map: &str) -> (String, String) {
    let tag: u32 = murmur3_32(format!("{SEED} {map} module").as_bytes(), 0) & 0xffff;
    let name: String = format!("{LOGIC_PREFIX}{map}_{tag:04x}");
    (
        format!("Logic/Module/{LOGIC_PREFIX}{map}/{name}.logic.module.ain"),
        format!("Logic/{name}.logic.module.ainb"),
    )
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = vec![
        GRAPH.to_string(),
        pk::pack_of(BGM_BASE),
        STALCHILD_AUTO.to_string(),
    ];
    for pm in &POC_MAPS {
        if pm.auto_hands {
            out.push(game_banc_param_path(pm.map));
        }
    }
    out
}

fn read_src(rf: &mut Romfs, have: Have, p: &str) -> Res<Vec<u8>> {
    match have(p) {
        Some(b) => Ok(b),
        None => rf.read(p),
    }
}

fn next_hash(raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str) -> u64 {
    let mut n: u32 = 0;
    loop {
        let h: u64 = fresh(raws, &format!("{seed} {n}"));
        if !taken.contains(&h) {
            taken.push(h);
            return h;
        }
        n += 1;
    }
}

fn ref_link(src: u64, dst: u64) -> Node {
    let mut l: Node = Node::Map(Vec::new());
    l.set("Dst", Node::U64(dst));
    l.set("Gyaml", Node::Str("Reference".to_string()));
    l.set("Name", Node::Str("Reference".to_string()));
    l.set("Src", Node::U64(src));
    l
}

fn mob_nodes(spot: &MobSpot, raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str) -> (Node, Vec<Node>) {
    let yaw: f32 = spot.rot_deg.to_radians();
    let body_h: u64 = next_hash(raws, taken, &format!("{seed} body"));
    let ring: Frame = Frame { at: spot.pos, yaw };
    let offsets: [([f32; 3], f32, (&str, Node)); 4] = [
        ([0.0, 0.0, -RING], 0.0, ("DeadHandHand_IsEnableAppearDelay", Node::Bool(false))),
        ([0.0, 0.0, RING], std::f32::consts::PI, ("DeadHandHand_AppearOrderNum", Node::I32(2))),
        ([-RING, 0.0, 0.0], std::f32::consts::FRAC_PI_2, ("DeadHandHand_AppearOrderNum", Node::I32(3))),
        ([RING, 0.0, 0.0], -std::f32::consts::FRAC_PI_2, ("DeadHandHand_AppearOrderNum", Node::I32(3))),
    ];
    let mut hands: Vec<Node> = Vec::with_capacity(4);
    let mut ids: Vec<u64> = Vec::with_capacity(4);
    for (i, (off, face, (k, v))) in offsets.into_iter().enumerate() {
        let hh: u64 = next_hash(raws, taken, &format!("{seed} hand {i}"));
        let mut h: Node = actor(MOB_HAND_CLASS, hh, ring.point(off), euler(0.0, ring.turn(face)));
        let mut dyn_map: Vec<(String, Node)> = vec![(k.to_string(), v)];
        if let Some(rm) = spot.room {
            dyn_map.push((ROOM_KEY.to_string(), Node::I32(rm)));
        }
        dyn_map.sort_by(|a, b| a.0.cmp(&b.0));
        h.set("Dynamic", Node::Map(dyn_map));
        hands.push(h);
        ids.push(hh);
    }
    let mut body: Node = actor(MOB_CLASS, body_h, spot.pos, euler(0.0, yaw));
    let mut dyn_map: Vec<(String, Node)> = vec![
        ("DeadHand_HoldActorCancelSleepFrame".to_string(), Node::F32(1800.0)),
        ("DeadHand_IsManageHandNumByLife".to_string(), Node::Bool(true)),
        ("DeadHand_RangeOfAppearArea".to_string(), Node::F32(APPEAR)),
        ("Drop__DropTable".to_string(), Node::Str("None".to_string())),
    ];
    if let Some(rm) = spot.room {
        dyn_map.push((ROOM_KEY.to_string(), Node::I32(rm)));
    }
    dyn_map.sort_by(|a, b| a.0.cmp(&b.0));
    body.set("Dynamic", Node::Map(dyn_map));
    body.set("Links", Node::Arr(ids.iter().map(|i| ref_link(body_h, *i)).collect()));
    body.set("Name", Node::Str("DeadHand".to_string()));
    (body, hands)
}

fn delay_node(a: &mut Ainb, seed: &str, from: usize, plug: i16, frames: f32) -> Res<usize> {
    let mut s: Spec = Spec::node(DELAY_NODE, seed)
        .prop(BOOL, "NoEventPause", 0u32.to_le_bytes().to_vec())
        .idle(INT, "DelayBoolValue", 1u32.to_le_bytes().to_vec())
        .linked(BOOL, "Bool", from, plug)
        .constant(F32, "Frame", frames.to_le_bytes().to_vec())
        .out(BOOL, "Bool");
    s.role = QUERY;
    a.add_node(&s)
}

fn simple_actor_node(
    a: &mut Ainb,
    id: &str,
    seed: &str,
    create: (usize, i16),
    delete: Option<(usize, i16)>,
    read_dead: bool,
) -> Res<usize> {
    let name_bytes: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(NODE, seed)
        .prop(STR, NAME, name_bytes)
        .linked(BOOL, CREATE, create.0, create.1);
    s = match delete {
        Some((el, pl)) => s.linked(BOOL, DELETE, el, pl),
        None => s.idle(BOOL, DELETE, zero.clone()),
    };
    s = s.idle(BOOL, RESPAWN, zero);
    s = if read_dead { s.out(BOOL, "Dead") } else { s.spare(BOOL, "Dead") };
    s = s.spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_env_palette(a: &mut Ainb, seed: &str, pal_name: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let pal_res: String = format!("Work/WorldMgr/ResEnvPalette/{pal_name}.game__wm__ResEnvPalette.gyml");
    let pal_bytes: Vec<u8> = a.pool.add(&pal_res).to_le_bytes().to_vec();
    let empty_bytes: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(ENV_HOLD, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .idle(INT, "Priority", 0i32.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug)
        .constant(STR, "EnvPaletteResName", pal_bytes)
        .idle(STR, "EnvTimeTableResName", empty_bytes);
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_force_default_env(a: &mut Ainb, seed: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(ENV_DEFAULT, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug);
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_weather(a: &mut Ainb, seed: &str, res_name: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let res_bytes: Vec<u8> = a.pool.add(res_name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(WEATHER_HOLD, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug)
        .constant(STR, "WeatherResName", res_bytes);
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_weather_default(a: &mut Ainb, seed: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(WEATHER_DEFAULT, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug);
    s.role = QUERY;
    a.add_node(&s)
}

fn trigger_riddle(a: &mut Ainb, seed: &str, riddle_type: i32, from: usize, plug: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(RIDDLE, seed);
    s = if riddle_type == 0 {
        s.idle(INT, "BgmReadRiddleType", riddle_type.to_le_bytes().to_vec())
    } else {
        s.constant(INT, "BgmReadRiddleType", riddle_type.to_le_bytes().to_vec())
    };
    s = s.linked(BOOL, "IsDrive", from, plug);
    s.role = QUERY;
    a.add_node(&s)
}

struct WiredIds {
    mobs: Vec<(String, Vec<String>)>,
    bgm: String,
}

fn wire_logic(a: &mut Ainb, mp: &MapPlan, ids: &WiredIds) -> Res<()> {
    let map: &str = &mp.map;
    if mp.flags.is_empty() || mp.flags.len() > 2 {
        return Err(E::Msg(format!("extra darkness poc: unsupported flag count {} for {map}", mp.flags.len())));
    }
    let mut gets: Vec<usize> = Vec::with_capacity(mp.flags.len());
    let mut nots: Vec<usize> = Vec::with_capacity(mp.flags.len());
    for (i, fl) in mp.flags.iter().enumerate() {
        let g: usize = saved_flags::logic_get(a, fl, &format!("{SEED} {map} get {i}"))?;
        let n: usize = multi_node(a, OR, &format!("{SEED} {map} not {i}"), &[(g, 0)])?;
        gets.push(g);
        nots.push(n);
    }
    let mut newly_dead: Vec<usize> = Vec::with_capacity(ids.mobs.len());
    for (i, (mob_id, hand_ids)) in ids.mobs.iter().enumerate() {
        let not_i: usize = nots[i];
        let mob_el: usize = simple_actor_node(
            a,
            mob_id,
            &format!("{SEED} {map} mob {i}"),
            (not_i, 0),
            None,
            true,
        )?;
        for (j, hid) in hand_ids.iter().enumerate() {
            simple_actor_node(
                a,
                hid,
                &format!("{SEED} {map} mob {i} hand {j}"),
                (not_i, 0),
                None,
                false,
            )?;
        }
        let settled: usize = delay_node(a, &format!("{SEED} {map} settled {i}"), not_i, 0, SETTLE_FRAMES)?;
        let dead_now: usize = multi_node(
            a,
            AND,
            &format!("{SEED} {map} dead {i}"),
            &[(mob_el, 0), (not_i, 0), (settled, 0)],
        )?;
        saved_flags::logic_set(a, &mp.flags[i], &format!("{SEED} {map} set {i}"), dead_now, 1)?;
        newly_dead.push(dead_now);
    }
    let (cursed, cleared): ((usize, i16), (usize, i16)) = if mp.flags.len() == 1 {
        let n0: usize = nots[0];
        let super_pal: &str = mp
            .palettes
            .get(&Tier::Super)
            .ok_or_else(|| E::Msg(format!("extra darkness: missing Super palette for {map}")))?;
        hold_env_palette(a, &format!("{SEED} {map} env super"), super_pal, 5, n0, 0)?;
        hold_force_default_env(a, &format!("{SEED} {map} env def"), 2, n0, 1)?;
        if let Some(&d0) = newly_dead.first() {
            trigger_riddle(a, &format!("{SEED} {map} riddle final"), 1, d0, 1)?;
        }
        ((n0, 0), (n0, 1))
    } else {
        let both_alive: usize = multi_node(
            a,
            AND,
            &format!("{SEED} {map} both alive"),
            &[(nots[0], 0), (nots[1], 0)],
        )?;
        let all_cleared: usize = multi_node(
            a,
            AND,
            &format!("{SEED} {map} all cleared"),
            &[(gets[0], 0), (gets[1], 0)],
        )?;
        let one_cleared: usize = multi_node(
            a,
            AND,
            &format!("{SEED} {map} one cleared"),
            &[(both_alive, 0), (all_cleared, 0)],
        )?;
        let super_pal: &str = mp
            .palettes
            .get(&Tier::Super)
            .ok_or_else(|| E::Msg(format!("extra darkness: missing Super palette for {map}")))?;
        let med_pal: &str = mp
            .palettes
            .get(&Tier::Medium)
            .ok_or_else(|| E::Msg(format!("extra darkness: missing Medium palette for {map}")))?;
        hold_env_palette(a, &format!("{SEED} {map} env super"), super_pal, 5, both_alive, 1)?;
        hold_env_palette(a, &format!("{SEED} {map} env med"), med_pal, 5, one_cleared, 1)?;
        hold_force_default_env(a, &format!("{SEED} {map} env def"), 2, all_cleared, 1)?;
        if newly_dead.len() == 2 {
            let p0: usize = multi_node(a, AND, &format!("{SEED} {map} partial 0"), &[(newly_dead[0], 1), (nots[1], 0)])?;
            let p1: usize = multi_node(a, AND, &format!("{SEED} {map} partial 1"), &[(newly_dead[1], 1), (nots[0], 0)])?;
            let any_p: usize = multi_node(a, OR, &format!("{SEED} {map} any partial"), &[(p0, 1), (p1, 1)])?;
            trigger_riddle(a, &format!("{SEED} {map} riddle partial"), 0, any_p, 1)?;
            let f0: usize = multi_node(a, AND, &format!("{SEED} {map} final 0"), &[(newly_dead[0], 1), (gets[1], 0)])?;
            let f1: usize = multi_node(a, AND, &format!("{SEED} {map} final 1"), &[(newly_dead[1], 1), (gets[0], 0)])?;
            let any_f: usize = multi_node(a, OR, &format!("{SEED} {map} any final"), &[(f0, 1), (f1, 1)])?;
            trigger_riddle(a, &format!("{SEED} {map} riddle final"), 1, any_f, 1)?;
        }
        ((all_cleared, 0), (all_cleared, 1))
    };
    if mp.storm {
        hold_weather(a, &format!("{SEED} {map} storm"), STORM, 3, cursed.0, cursed.1)?;
        hold_weather_default(a, &format!("{SEED} {map} weather def"), 1, cleared.0, cleared.1)?;
    }
    simple_actor_node(
        a,
        &ids.bgm,
        &format!("{SEED} {map} bgm"),
        cursed,
        Some(cleared),
        false,
    )?;
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("extra darkness: logic graph for {map} failed audit: {}", bad.join(", "))));
    }
    Ok(())
}

fn stage_auto_hands(
    rf: &mut Romfs,
    have: Have,
    map: &str,
    hands: &HandsConfig,
    outs: &mut Vec<Out>,
) -> Res<()> {
    let gbp_path: String = game_banc_param_path(map);
    let gbp_opt: Option<Vec<u8>> = match have(&gbp_path) {
        Some(b) => Some(b),
        None => rf.read_opt(&gbp_path)?,
    };
    let Some(gbp_raw) = gbp_opt else {
        return Ok(());
    };
    let stal_raw: Vec<u8> = read_src(rf, have, STALCHILD_AUTO)?;
    let mut ap: Byml = Byml::parse(&stal_raw)?;
    let hand_ref: String = pk::work(&pk::actor_file(HAND_CLASS));
    ap.root.set("ActorName", Node::Str(hand_ref.clone()));
    ap.root.set("StrongActorName", Node::Str(hand_ref));
    ap.root.set("CreateActorCountMaxAtOnce", Node::I32(hands.max_active as i32));
    ap.root.set("IntervalToCreateFrame", Node::F32(hands.interval_frames as f32));
    let ap_bytes: Vec<u8> = ap.write()?;
    let ap_path: String = auto_param_path(map);
    outs.push(Out { path: ap_path.clone(), old: 0, new: ap_bytes.len(), z: ap_bytes });

    let mut gbp: Byml = Byml::parse(&gbp_raw)?;
    let work_ref: String = pk::work(&ap_path);
    let mut list_arr: Vec<Node> = match gbp.root.get("EnemyAutoPlacementParams").and_then(Node::as_arr) {
        Some(arr) => arr.to_vec(),
        None => Vec::new(),
    };
    if !list_arr.iter().any(|n| n.as_str() == Some(work_ref.as_str())) {
        list_arr.push(Node::Str(work_ref));
    }
    gbp.root.set("EnemyAutoPlacementParams", Node::Arr(list_arr));
    let gbp_next: Vec<u8> = gbp.write()?;
    outs.push(Out { path: gbp_path, old: gbp_raw.len(), new: gbp_next.len(), z: gbp_next });
    Ok(())
}

pub fn stage_poc(rf: &mut Romfs, have: Have, plan: &DarknessPlan) -> Res<Vec<Out>> {
    let base_graph: Vec<u8> = read_src(rf, have, GRAPH)?;
    let mut outs: Vec<Out> = Vec::new();
    for pm in &POC_MAPS {
        let Some(mp) = plan.maps.get(pm.map) else {
            continue;
        };
        let path_s: String = map_file(pm.map, "Static");
        let path_d: String = map_file(pm.map, "Dynamic");
        let zs_s: Vec<u8> = read_src(rf, have, &path_s)?;
        let zs_d: Vec<u8> = read_src(rf, have, &path_d)?;
        let dict_s: u32 = dict_id(&zs_s).unwrap_or(BANC_DICT);
        let raw_s: Vec<u8> = rf.zs.decompress(&zs_s)?;
        let raw_d: Vec<u8> = rf.zs.decompress(&zs_d)?;
        let raws: [&[u8]; 2] = [&raw_s, &raw_d];
        let mut ys: Byml = Byml::parse(&raw_s)?;
        let mut taken_h: Vec<u64> = Vec::new();
        let mut taken_id: Vec<String> = Vec::new();
        let mut refs: Vec<Node> = Vec::new();
        let mut mob_ids: Vec<(String, Vec<String>)> = Vec::new();

        for (i, spot) in pm.mobs.iter().enumerate() {
            let (body, hands): (Node, Vec<Node>) =
                mob_nodes(spot, &raws, &mut taken_h, &format!("{SEED} {} mob {i}", pm.map));
            let bh: u64 = hash_of(&body).ok_or(E::Format("extra darkness: mob missing hash"))?;
            let bid: String = id_for(MOB_CLASS, &format!("{SEED} {} mob {i} id", pm.map), &taken_id);
            taken_id.push(bid.clone());
            refs.push(link(&bid, bh));
            let mut hids: Vec<String> = Vec::with_capacity(hands.len());
            let mut group_hs: Vec<u64> = vec![bh];
            for (j, h) in hands.iter().enumerate() {
                let hh: u64 = hash_of(h).ok_or(E::Format("extra darkness: mob hand missing hash"))?;
                let hid: String = id_for(MOB_HAND_CLASS, &format!("{SEED} {} mob {i} hand {j} id", pm.map), &taken_id);
                taken_id.push(hid.clone());
                refs.push(link(&hid, hh));
                hids.push(hid);
                group_hs.push(hh);
            }
            group_hs.sort();
            let acts: &mut Vec<Node> = list(&mut ys, "Actors")?;
            acts.push(body);
            acts.extend(hands);
            for shared_name in SHARED {
                if ys.root.get(shared_name).is_some() {
                    list(&mut ys, shared_name)?.push(Node::Arr(group_hs.iter().map(|h| Node::U64(*h)).collect()));
                }
            }
            mob_ids.push((bid, hids));
        }

        let bgm_gyaml: String = bgm_actor_name(&mp.bgm);
        let bgm_h: u64 = next_hash(&raws, &mut taken_h, &format!("{SEED} {} bgm", pm.map));
        let bgm_id: String = id_for(&bgm_gyaml, &format!("{SEED} {} bgm id", pm.map), &taken_id);
        taken_id.push(bgm_id.clone());
        let bgm_node: Node = actor(&bgm_gyaml, bgm_h, pm.bgm_pos, [0.0; 3]);
        list(&mut ys, "Actors")?.push(bgm_node);
        refs.push(link(&bgm_id, bgm_h));

        let (module_path, graph_path): (String, String) = logic_paths(pm.map);
        let grp_h: u64 = next_hash(&raws, &mut taken_h, &format!("{SEED} {} group", pm.map));
        let mut grp: Node = Node::Map(Vec::new());
        grp.set("Hash", Node::U64(grp_h));
        grp.set("Logic", Node::Str(module_path));
        grp.set("References", Node::Arr(refs));
        let gs: &mut Vec<Node> = list(&mut ys, "AiGroups")?;
        let pos: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > grp_h)).unwrap_or(gs.len());
        gs.insert(pos, grp);

        let bs: Vec<u8> = ys.write()?;
        outs.push(Out {
            path: path_s,
            old: raw_s.len(),
            new: bs.len(),
            z: zs::compress_raw(&bs, Some(dict_s))?,
        });

        let mut a: Ainb = Ainb::parse(&base_graph)?;
        let ids: WiredIds = WiredIds { mobs: mob_ids, bgm: bgm_id };
        wire_logic(&mut a, mp, &ids)?;
        let graph_bytes: Vec<u8> = a.write()?;
        outs.push(Out { path: graph_path, old: 0, new: graph_bytes.len(), z: graph_bytes });

        if pm.auto_hands {
            stage_auto_hands(rf, have, pm.map, &mp.hands, &mut outs)?;
        }
    }
    Ok(outs)
}

fn build_bgm_pack(base: &[Entry], _from: &str, class: &str, track: &str) -> Res<Vec<Entry>> {
    let mut es: Vec<Entry> = Vec::with_capacity(base.len());
    let bgm_param_path: String =
        format!("Sound/Bgm/Game/AreaBgmOverrideParam/{class}.game__sound__AreaBgmOverrideParam.bgyml");
    let gpt_path: String = pk::table_file(class);
    let actor_path: String = pk::actor_file(class);
    for e in base {
        if e.name.contains(BGM_BASE) {
            continue;
        }
        es.push(e.clone());
    }
    let bgm_param: Vec<u8> = Byml {
        root: Node::Map(vec![
            ("AreaBgmId".to_string(), Node::Str(format!("Work/Sound/Bgm/Root/{track}.root.bgm"))),
            ("AreaBgmName".to_string(), Node::Str(track.to_string())),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    let gpt: Vec<u8> = Byml {
        root: Node::Map(vec![
            ("Category".to_string(), Node::Str("GameParameterTableAreaBgm".to_string())),
            (
                "Components".to_string(),
                Node::Map(vec![("AreaBgmOverrideParam".to_string(), Node::Str(format!("?{bgm_param_path}")))]),
            ),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    let ap: Vec<u8> = Byml {
        root: Node::Map(vec![
            ("$parent".to_string(), Node::Str("Work/Actor/AreaBgmOverrideActor.engine__actor__ActorParam.gyml".to_string())),
            (
                "Components".to_string(),
                Node::Map(vec![("GameParameterTableRef".to_string(), Node::Str(format!("?{gpt_path}")))]),
            ),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    es.push(Entry { name: bgm_param_path, data: bgm_param });
    es.push(Entry { name: gpt_path, data: gpt });
    es.push(Entry { name: actor_path, data: ap });
    Ok(es)
}

fn stage_bgm_actor(
    rf: &mut Romfs,
    have: &dyn Fn(&str) -> Option<Vec<u8>>,
    rst: &Rst,
    m: &mut Made,
    tables: &mut Tables,
    track: &str,
) -> Res<()> {
    let class: String = bgm_actor_name(track);
    if rf.has(&pk::pack_of(&class))? {
        return Err(E::Msg(format!("extra darkness: game already ships {class}")));
    }
    let bz: Vec<u8> = pk::read_z(rf, have, &pk::pack_of(BGM_BASE))?;
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let es: Vec<Entry> = build_bgm_pack(&base, BGM_BASE, &class, track)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    for e in es.iter().filter(|e| !base.iter().any(|b| b.name == e.name)) {
        match file_size(rst, &near, &e.name, e.data.len()) {
            Ok(sz) => m.sizes.push((e.name.clone(), sz)),
            Err(_) if rst.get(&e.name).is_some_and(|sz| sz as usize >= e.data.len()) => {}
            Err(err) => return Err(err),
        }
    }
    pk::grown(m, rst, &es, &[&base]);
    pk::packed(m, &class, &raw, pid)?;
    pk::rows_as("extra darkness", &mut tables.info, &mut tables.game, BGM_BASE, &class, braw.len(), raw.len())?;
    Ok(())
}

pub fn write_poc_packs(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, plan: &DarknessPlan) -> Res<usize> {
    let mut tracks: BS<String> = BS::new();
    let mut auto_maps: Vec<String> = Vec::new();
    for pm in &POC_MAPS {
        let Some(mp) = plan.maps.get(pm.map) else {
            continue;
        };
        if !mp.bgm.is_empty() {
            tracks.insert(mp.bgm.clone());
        }
        if pm.auto_hands {
            auto_maps.push(pm.map.to_string());
        }
    }
    let mut written: usize = 0;
    if !tracks.is_empty() {
        written += pk::write_staged(rf, pack, rst, "extra darkness: no size table", |rf, have, t| {
            let mut m: Made = Made::default();
            let mut tables: Tables = Tables::load(rf, have)?;
            for track in &tracks {
                stage_bgm_actor(rf, have, t, &mut m, &mut tables, track)?;
            }
            tables.outs(&mut m.outs)?;
            Ok(m)
        })?;
    }
    if !auto_maps.is_empty() {
        let hand_path: std::path::PathBuf = pack.work.join("romfs").join(pk::pack_of(HAND_CLASS));
        if !hand_path.is_file() {
            written += crate::custom_enemies::dead_hand::write(rf, pack, rst, &[HAND_CLASS])?;
        }
        if let Some(t) = rst.as_mut()
            && t.get(STALCHILD_AUTO).is_some()
        {
            let stal_len: usize = rf.read(STALCHILD_AUTO)?.len();
            let peers: Vec<(String, usize)> = vec![(STALCHILD_AUTO.to_string(), stal_len)];
            for map in &auto_maps {
                let ap_path: String = auto_param_path(map);
                if let Some(raw) = crate::staging::staged(&pack.work.join("romfs"), &ap_path)? {
                    let sz: u32 = file_size(t, &peers, &ap_path, raw.len())?;
                    t.set_size(&ap_path, sz)?;
                }
            }
        }
    }
    Ok(written)
}
