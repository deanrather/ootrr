use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::build::{Slot, Spec, QUERY};
use crate::ainb::{audit, retitle, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::dead_hand::{CLASS as SOLO_CLASS, MOB_CLASS};
use crate::difficulty::ambush::{actor, floats, fresh, link};
use crate::difficulty::gates::{
    id_for, map_file, AREA_NODE, BOOL, CREATE, DELETE, GRAPH, HIT_NODE, INT, NAME, NODE, POINTER,
    RESPAWN, STR,
};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::gerudo_card::{multi_node, AND, OR};
use crate::murmur::murmur3_32;
use crate::placement::hash_of;
use crate::pot_slice::twin::place::sync_load_groups;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const PALETTES: &str = "Pack/EnvPalette.pack.zs";
const PAL_DIR: &str = "WorldMgr/ResEnvPalette/";
const PAL_EXT: &str = ".game__wm__ResEnvPalette.bgyml";
const OUTDOOR_FALLBACK: &str = "WorldMgr/ResEnvPalette/FixedField_Bluesky_3_Noon.game__wm__ResEnvPalette.bgyml";
const HYRULE_FIELD_BASE: &str = "WorldMgr/ResEnvPalette/MainField_Bluesky_3_Noon.game__wm__ResEnvPalette.bgyml";
const ENV_HOLD: &str = "HoldWmSetEnvPalette";
const SEED: &str = "ootrr deadhand proximity darkness";
const CHANGE_SPEED: i32 = 2;
const ENV_PRIORITY: i32 = 2;
const HALF_HEIGHT: f32 = 6.0;
const DEAD: &str = "Dead";
const ALIVE: &str = "Logic_Alive";
const MODULE_EXT: &str = ".logic.module.ain";

struct RingSpec {
    radius: f32,
    dungeon_t: f32,
    bgdif: f32,
    hemi: f32,
    fog_rgb: f32,
    fog_start: f32,
    fog_end: f32,
    vf_near: f32,
    vf_far: f32,
}

const RINGS: [RingSpec; 5] = [
    RingSpec { radius: 30.0, dungeon_t: 0.20, bgdif: 0.35, hemi: 0.55, fog_rgb: 0.65, fog_start: 15.0, fog_end: 120.0, vf_near: 0.25, vf_far: 0.60 },
    RingSpec { radius: 22.0, dungeon_t: 0.40, bgdif: 0.15, hemi: 0.38, fog_rgb: 0.48, fog_start: 8.0, fog_end: 65.0, vf_near: 0.60, vf_far: 1.40 },
    RingSpec { radius: 15.0, dungeon_t: 0.60, bgdif: 0.11, hemi: 0.35, fog_rgb: 0.40, fog_start: 5.0, fog_end: 40.0, vf_near: 1.10, vf_far: 2.40 },
    RingSpec { radius: 10.0, dungeon_t: 0.80, bgdif: 0.07, hemi: 0.30, fog_rgb: 0.32, fog_start: 3.5, fog_end: 30.0, vf_near: 1.50, vf_far: 3.00 },
    RingSpec { radius: 5.0, dungeon_t: 1.00, bgdif: 0.04, hemi: 0.26, fog_rgb: 0.24, fog_start: 2.5, fog_end: 22.0, vf_near: 1.90, vf_far: 3.60 },
];

const OUTDOOR_ZERO: [&str; 2] = ["BgDifIntensity", "SkySunColorIntensity"];
const OUTDOOR_DIM: [&str; 5] = [
    "HemiLightIntensity",
    "SubCharaLightIntensity",
    "SkyLightBounceScale",
    "DirectionalLightBounceScale",
    "SkyLightAdhocScale",
];
const OUTDOOR_FOG: [&str; 3] = [
    "VolumeFogMainLightScale",
    "VolumeFogProbeSkyLightScale",
    "VolumeFogProbeBounceLightScale",
];

#[derive(Clone, Debug)]
struct TargetActor {
    hash: u64,
    pos: [f32; 3],
    presence: Option<Node>,
}

enum Body {
    New(String),
    Wired(usize),
}

struct Side<'a> {
    map: &'a str,
    suffix: &'a str,
    path: String,
    dict: u32,
    raw: &'a [u8],
    other_raw: &'a [u8],
}

pub fn is_darkness_target(gyaml: &str) -> bool {
    if gyaml == MOB_CLASS || gyaml == SOLO_CLASS {
        return true;
    }
    for prefix in ["Enemy_C_XS_", "Enemy_C_S_", "Enemy_C_L_", "Enemy_C_XL_"] {
        if let Some(rest) = gyaml.strip_prefix(prefix)
            && (rest == "DeadHandMob" || rest == "DeadHandSolo")
        {
            return true;
        }
    }
    false
}

fn map_name_of_banc(path: &str) -> Option<&str> {
    let fname: &str = path.strip_prefix("Banc/")?.rsplit('/').next()?;
    fname
        .strip_suffix("_Dynamic.bcett.byml.zs")
        .or_else(|| fname.strip_suffix("_Static.bcett.byml.zs"))
}

fn node_f32(n: &Node) -> Option<f32> {
    match n {
        Node::F32(v) => Some(*v),
        _ => None,
    }
}

fn translate_of(n: &Node) -> Option<[f32; 3]> {
    let arr: &[Node] = n.get("Translate")?.as_arr()?;
    if arr.len() < 3 {
        return None;
    }
    Some([node_f32(&arr[0])?, node_f32(&arr[1])?, node_f32(&arr[2])?])
}

fn next_hash(raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str) -> u64 {
    let mut n: u32 = 0;
    loop {
        let s: String = if n == 0 { seed.to_string() } else { format!("{seed} {n}") };
        let h: u64 = fresh(raws, &s);
        if !taken.contains(&h) {
            taken.push(h);
            return h;
        }
        n += 1;
    }
}

fn ref_hashes(refs: &[Node]) -> Vec<u64> {
    refs.iter()
        .filter_map(|r| match r.get("Reference") {
            Some(Node::U64(h)) => Some(*h),
            _ => None,
        })
        .collect()
}

fn collect_bound_hashes(y: &Byml, out: &mut BS<u64>) {
    let Some(groups) = y.root.get("AiGroups").and_then(Node::as_arr) else {
        return;
    };
    for g in groups {
        let Some(refs) = g.get("References").and_then(Node::as_arr) else {
            continue;
        };
        out.extend(ref_hashes(refs));
    }
}

fn collect_targets(y: &Byml, bound: &BS<u64>, free: &mut Vec<TargetActor>, held: &mut Vec<TargetActor>) {
    let Some(acts) = y.root.get("Actors").and_then(Node::as_arr) else {
        return;
    };
    for a in acts {
        let Some(g) = a.get("Gyaml").and_then(Node::as_str) else {
            continue;
        };
        if !is_darkness_target(g) {
            continue;
        }
        let Some(h) = hash_of(a) else {
            continue;
        };
        let Some(pos) = translate_of(a) else {
            continue;
        };
        let list: &mut Vec<TargetActor> = if bound.contains(&h) { &mut *held } else { &mut *free };
        list.push(TargetActor { hash: h, pos, presence: a.get("Presence").cloned() });
    }
}

fn current_opt(rf: &mut Romfs, have: Have, outs: &[Out], path: &str) -> Res<Option<Vec<u8>>> {
    if let Some(o) = outs.iter().rev().find(|x| x.path == path) {
        return Ok(Some(o.z.clone()));
    }
    if let Some(b) = have(path) {
        return Ok(Some(b));
    }
    rf.read_opt(path)
}

fn current(rf: &mut Romfs, have: Have, outs: &[Out], path: &str) -> Res<Vec<u8>> {
    match current_opt(rf, have, outs, path)? {
        Some(b) => Ok(b),
        None => rf.read(path),
    }
}

fn upsert_out(outs: &mut Vec<Out>, mut o: Out) {
    if let Some(slot) = outs.iter_mut().find(|x| x.path == o.path) {
        o.old = slot.old;
        *slot = o;
    } else {
        outs.push(o);
    }
}

fn ensure_list<'a>(y: &'a mut Byml, key: &str) -> Res<&'a mut Vec<Node>> {
    if y.root.get(key).is_none() {
        y.root.set(key, Node::Arr(Vec::new()));
    }
    match y.root.get_mut(key) {
        Some(Node::Arr(v)) => Ok(v),
        _ => Err(E::Format("deadhand darkness: expected array in banc")),
    }
}

fn parent_entry_name(p: &str) -> String {
    let trimmed: &str = p.strip_prefix("Work/").unwrap_or(p);
    match trimmed.strip_suffix(".gyml") {
        Some(base) => format!("{base}.bgyml"),
        None => trimmed.to_string(),
    }
}

fn resolve_field(orig: &BM<String, Byml>, name: &str, key: &str, depth: usize) -> Option<Node> {
    if depth > 16 {
        return None;
    }
    let b: &Byml = orig.get(name)?;
    if let Some(v) = b.root.get(key) {
        return Some(v.clone());
    }
    let p: &str = b.root.get("$parent").and_then(Node::as_str)?;
    resolve_field(orig, &parent_entry_name(p), key, depth + 1)
}

fn scale_fog_color(n: &Node, f: f32) -> Option<Node> {
    let Node::Map(m) = n else {
        return None;
    };
    let mut out: Vec<(String, Node)> = Vec::with_capacity(m.len());
    let mut hit: bool = false;
    for (k, v) in m {
        if matches!(k.as_str(), "R" | "G" | "B")
            && let Node::F32(x) = v
        {
            out.push((k.clone(), Node::F32(*x * f)));
            hit = true;
        } else if k == "A" {
            out.push((k.clone(), Node::F32(1.0)));
        } else {
            out.push((k.clone(), v.clone()));
        }
    }
    if hit { Some(Node::Map(out)) } else { None }
}

fn set_nested_f32(orig: &BM<String, Byml>, base_name: &str, target: &mut Byml, pk: &str, sk: &str, val: f32) {
    if target.root.get(pk).is_none() {
        let base: Node = resolve_field(orig, base_name, pk, 0).unwrap_or_else(|| Node::Map(Vec::new()));
        target.root.set(pk, base);
    }
    if let Some(sub) = target.root.get_mut(pk) {
        sub.set(sk, Node::F32(val));
    }
}

fn pick_base_palette(orig: &BM<String, Byml>, map: &str) -> String {
    if map.starts_with("HyruleField") && orig.contains_key(HYRULE_FIELD_BASE) {
        return HYRULE_FIELD_BASE.to_string();
    }
    let exact: String = format!("{PAL_DIR}{map}{PAL_EXT}");
    if orig.contains_key(&exact) {
        return exact;
    }
    let stripped: &str = map
        .strip_suffix("_Child")
        .or_else(|| map.strip_suffix("_Adult"))
        .unwrap_or(map);
    let base_exact: String = format!("{PAL_DIR}{stripped}{PAL_EXT}");
    if orig.contains_key(&base_exact) {
        return base_exact;
    }
    for suffix in ["_Bluesky_3_Noon", "_BlueSky_3_Noon", "_Noon"] {
        let cand: String = format!("{PAL_DIR}{stripped}{suffix}{PAL_EXT}");
        if orig.contains_key(&cand) {
            return cand;
        }
    }
    OUTDOOR_FALLBACK.to_string()
}

fn build_tier_palette(orig: &BM<String, Byml>, base_name: &str, spec: &RingSpec) -> Res<Vec<u8>> {
    let mut b: Byml = orig
        .get(base_name)
        .ok_or_else(|| E::Msg(format!("deadhand darkness: missing base palette {base_name}")))?
        .clone();
    let bgdif: f32 = resolve_field(orig, base_name, "BgDifIntensity", 0)
        .and_then(|n| node_f32(&n))
        .unwrap_or(0.0);
    let is_dungeon: bool = bgdif.abs() < 1e-4;
    if is_dungeon {
        if let Some(ev) = resolve_field(orig, base_name, "ExposureValue", 0).and_then(|n| node_f32(&n)) {
            b.root.set("ExposureValue", Node::F32(ev * (1.0 + spec.dungeon_t)));
        }
        for k in ["HemiLightIntensity", "AmbientIntensity", "SubCharaLightIntensity"] {
            if let Some(v) = resolve_field(orig, base_name, k, 0).and_then(|n| node_f32(&n)) {
                b.root.set(k, Node::F32(v * spec.hemi));
            }
        }
    } else {
        for k in OUTDOOR_ZERO {
            if let Some(v) = resolve_field(orig, base_name, k, 0).and_then(|n| node_f32(&n)) {
                b.root.set(k, Node::F32(v * spec.bgdif));
            }
        }
        for k in OUTDOOR_DIM {
            if let Some(v) = resolve_field(orig, base_name, k, 0).and_then(|n| node_f32(&n)) {
                b.root.set(k, Node::F32(v * spec.hemi));
            } else {
                b.root.set(k, Node::F32(spec.hemi));
            }
        }
        for k in OUTDOOR_FOG {
            if let Some(v) = resolve_field(orig, base_name, k, 0).and_then(|n| node_f32(&n)) {
                b.root.set(k, Node::F32(v * spec.fog_rgb));
            }
        }
    }
    if let Some(fc) = resolve_field(orig, base_name, "FogColor", 0)
        && let Some(scaled) = scale_fog_color(&fc, spec.fog_rgb)
    {
        b.root.set("FogColor", scaled);
    }
    b.root.set("FogStart", Node::F32(spec.fog_start));
    b.root.set("FogEnd", Node::F32(spec.fog_end));
    b.root.set("VolumeFogIsEnabled", Node::Bool(true));
    b.root.set("VolumeFogEnableFog1", Node::Bool(true));
    b.root.set("VolumeFogEnableFog2", Node::Bool(true));
    set_nested_f32(orig, base_name, &mut b, "VolumeFogParams1", "NearDensity", spec.vf_near);
    set_nested_f32(orig, base_name, &mut b, "VolumeFogParams2", "FarDensity", spec.vf_far);
    b.write()
}

fn tier_pal_name(map: &str, tier_idx: usize) -> String {
    format!("OotrrDH_{map}_T{}", tier_idx + 1)
}

fn logic_paths(map: &str, suffix: &str) -> (String, String) {
    let stem: String = format!("Ootrr_DH_Dark_{map}_{suffix}");
    (format!("Logic/Module/{stem}.logic.module.ain"), format!("Logic/{stem}.logic.module.ainb"))
}

fn wire_ring_group(
    a: &mut Ainb,
    map: &str,
    suffix: &str,
    entries: &[(Body, [String; 5])],
) -> Res<()> {
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let one: Vec<u8> = 1u32.to_le_bytes().to_vec();
    let empty: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    let player: Vec<u8> = a.pool.add("Player").to_le_bytes().to_vec();

    let mut ring_hits: [Vec<(usize, u16)>; 5] = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];

    for (idx, (body, area_ids)) in entries.iter().enumerate() {
        let (body_el, dead, alive): (usize, i16, i16) = match body {
            Body::Wired(el) => (*el, a.read_out(*el, BOOL, DEAD)?, a.read_out(*el, BOOL, ALIVE)?),
            Body::New(eid) => {
                let name_b: Vec<u8> = a.pool.add(eid).to_le_bytes().to_vec();
                let seed_e: String = format!("{SEED} {map} {suffix} enemy {idx}");
                let mut s: Spec = Spec::node(NODE, &seed_e)
                    .prop(STR, NAME, name_b)
                    .idle(BOOL, CREATE, one.clone())
                    .idle(BOOL, DELETE, zero.clone())
                    .idle(BOOL, RESPAWN, zero.clone())
                    .out(BOOL, DEAD)
                    .out(BOOL, ALIVE);
                s.role = QUERY;
                (a.add_node(&s)?, 0, 1)
            }
        };
        let alive_plug: u16 = u16::try_from(alive).map_err(|_| E::Format("deadhand darkness: bad alive output"))?;

        for (k, aid) in area_ids.iter().enumerate() {
            let aname: Vec<u8> = a.pool.add(aid).to_le_bytes().to_vec();
            let seed_a: String = format!("{SEED} {map} {suffix} area {idx} {k}");
            let mut area: Spec = Spec::node(AREA_NODE, &seed_a)
                .prop(STR, "AddLayer", empty.clone())
                .prop(STR, NAME, aname)
                .prop(STR, "Layer", player.clone())
                .idle(BOOL, CREATE, one.clone())
                .linked(BOOL, DELETE, body_el, dead)
                .idle(BOOL, RESPAWN, zero.clone())
                .spare(BOOL, DEAD)
                .spare(BOOL, ALIVE)
                .out_ptr("SensorHitInfo", POINTER);
            area.role = QUERY;
            let area_at: usize = a.add_node(&area)?;

            let seed_h: String = format!("{SEED} {map} {suffix} hit {idx} {k}");
            let mut hit: Spec = Spec::node(HIT_NODE, &seed_h)
                .prop(BOOL, "NoEventPause", one.clone())
                .idle(INT, "ActorNum", one.clone())
                .idle(BOOL, "IsRecordContactActorLink", zero.clone())
                .idle(BOOL, "SendMessage", zero.clone())
                .constant(STR, "ActorName", player.clone())
                .linked_ptr("SensorHitInfoMulti", POINTER, area_at)
                .out(BOOL, "IsHit")
                .spare(BOOL, "IsNotHit")
                .spare_ptr("ContactActorLinkPtr", POINTER);
            hit.role = QUERY;
            let hit_at: usize = a.add_node(&hit)?;
            let seed_l: String = format!("{SEED} {map} {suffix} live {idx} {k}");
            let live_at: usize = multi_node(a, AND, &seed_l, &[(hit_at, 0), (body_el, alive_plug)])?;
            ring_hits[k].push((live_at, 1));
        }
    }

    let mut any_ring: [usize; 5] = [0; 5];
    for (k, hits) in ring_hits.iter().enumerate() {
        let seed_or: String = format!("{SEED} {map} {suffix} any {k}");
        any_ring[k] = multi_node(a, OR, &seed_or, hits)?;
    }

    for k in 0..5 {
        let (from_el, from_plug): (usize, i16) = if k == 4 {
            (any_ring[4], 1)
        } else {
            let mut inputs: Vec<(usize, u16)> = Vec::with_capacity(5 - k);
            inputs.push((any_ring[k], 1));
            for &inner in &any_ring[(k + 1)..5] {
                inputs.push((inner, 0));
            }
            let seed_and: String = format!("{SEED} {map} {suffix} excl {k}");
            let excl: usize = multi_node(a, AND, &seed_and, &inputs)?;
            (excl, 1)
        };

        let pal_name: String = tier_pal_name(map, k);
        let pal_res: String = format!("Work/WorldMgr/ResEnvPalette/{pal_name}.game__wm__ResEnvPalette.gyml");
        let pal_bytes: Vec<u8> = a.pool.add(&pal_res).to_le_bytes().to_vec();
        let seed_p: String = format!("{SEED} {map} {suffix} env {k}");
        let mut hold: Spec = Spec::node(ENV_HOLD, &seed_p)
            .constant(INT, "ChangeSpeed", CHANGE_SPEED.to_le_bytes().to_vec())
            .constant(INT, "Priority", ENV_PRIORITY.to_le_bytes().to_vec())
            .linked(BOOL, "BootUp", from_el, from_plug)
            .constant(STR, "EnvPaletteResName", pal_bytes)
            .idle(STR, "EnvTimeTableResName", empty.clone());
        hold.role = QUERY;
        a.add_node(&hold)?;
    }

    Ok(())
}

fn ring_area(at: [f32; 3], radius: f32, hash: u64) -> Node {
    let half: f32 = radius.min(HALF_HEIGHT);
    let mut an: Node = actor("Area", hash, [at[0], at[1] - half, at[2]], [0.0; 3]);
    an.set("Scale", floats([radius * 2.0, half * 2.0, radius * 2.0]));
    an
}

fn add_areas(y: &mut Byml, raws: &[&[u8]], taken_h: &mut Vec<u64>, taken_id: &mut Vec<String>, refs: &mut Vec<Node>, t: &TargetActor, seed: &str) -> Res<[String; 5]> {
    let mut area_ids: [String; 5] = [String::new(), String::new(), String::new(), String::new(), String::new()];
    let acts: &mut Vec<Node> = ensure_list(y, "Actors")?;
    for (k, spec) in RINGS.iter().enumerate() {
        let s: String = format!("{seed} {k}");
        let ah: u64 = next_hash(raws, taken_h, &s);
        let aid: String = id_for("Area", &s, taken_id);
        taken_id.push(aid.clone());
        let mut area: Node = ring_area(t.pos, spec.radius, ah);
        if let Some(p) = &t.presence {
            area.set("Presence", p.clone());
        }
        acts.push(area);
        refs.push(link(&aid, ah));
        area_ids[k] = aid;
    }
    Ok(area_ids)
}

fn body_node(a: &Ainb, id: &str) -> Option<usize> {
    (0..a.els.len()).find(|&i| {
        let outs: &[Slot] = &a.slots(i)[2];
        a.prop_str(i, NAME) == Some(id) && a.query_pos(i).is_some() && [DEAD, ALIVE].iter().all(|n| outs.iter().any(|o| o.k == BOOL && o.name == *n))
    })
}

fn wire_bound(rf: &mut Romfs, have: Have, side: &Side, y: &mut Byml, taken_h: &mut Vec<u64>, bound: &mut Vec<TargetActor>, outs: &mut Vec<Out>) -> Res<usize> {
    let raws: [&[u8]; 2] = [side.raw, side.other_raw];
    let n: usize = y.root.get("AiGroups").and_then(Node::as_arr).map_or(0, |g| g.len());
    let mut total: usize = 0;
    for gi in 0..n {
        let Some(grp) = y.root.get("AiGroups").and_then(Node::as_arr).and_then(|g| g.get(gi)) else {
            continue;
        };
        let old_refs: Vec<Node> = grp.get("References").and_then(Node::as_arr).unwrap_or(&[]).to_vec();
        let found: Vec<(TargetActor, String)> = bound
            .iter()
            .filter_map(|t| {
                let r: &Node = old_refs.iter().find(|r| r.get("Reference") == Some(&Node::U64(t.hash)))?;
                Some((t.clone(), r.get("Id").and_then(Node::as_str)?.to_string()))
            })
            .collect();
        if found.is_empty() {
            continue;
        }
        let (Some(gh), Some(stem)) = (hash_of(grp), grp.get("Logic").and_then(Node::as_str).and_then(|l| l.rsplit('/').next()).filter(|l| l.ends_with(MODULE_EXT)).map(str::to_string)) else {
            continue;
        };
        let Some(src) = current_opt(rf, have, outs, &format!("Logic/{stem}b"))? else {
            continue;
        };
        let mut a: Ainb = Ainb::parse(&src)?;
        let suffix: String = format!("{}_{:08x}", side.suffix, murmur3_32(&gh.to_le_bytes(), 0));
        let mut taken_id: Vec<String> = old_refs.iter().filter_map(|r| r.get("Id").and_then(Node::as_str)).map(str::to_string).collect();
        let mut refs: Vec<Node> = old_refs;
        let mut wired: Vec<(Body, [String; 5])> = Vec::new();
        let mut done: Vec<u64> = Vec::new();
        for (t, id) in &found {
            let Some(el) = body_node(&a, id) else {
                continue;
            };
            let seed: String = format!("{SEED} {} {suffix} area {:016x}", side.map, t.hash);
            wired.push((Body::Wired(el), add_areas(y, &raws, taken_h, &mut taken_id, &mut refs, t, &seed)?));
            done.push(t.hash);
        }
        if wired.is_empty() {
            continue;
        }
        wire_ring_group(&mut a, side.map, &suffix, &wired)?;
        let (module_path, graph_path): (String, String) = logic_paths(side.map, &suffix);
        retitle(&mut a, &format!("Ootrr_DH_Dark_{}_{suffix}.logic.module", side.map));
        push_graph(outs, &a, graph_path)?;
        let members: Vec<u64> = ref_hashes(&refs);
        if let Some(g) = y.root.get_mut("AiGroups").and_then(|g| g.as_arr_mut()).and_then(|g| g.get_mut(gi)) {
            g.set("Logic", Node::Str(module_path));
            g.set("References", Node::Arr(refs));
        }
        sync_load_groups(y, &members);
        bound.retain(|t| !done.contains(&t.hash));
        total += done.len();
    }
    Ok(total)
}

fn push_graph(outs: &mut Vec<Out>, a: &Ainb, path: String) -> Res<()> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("deadhand darkness: {path} failed audit: {}", bad.join(", "))));
    }
    let bytes: Vec<u8> = a.write()?;
    upsert_out(outs, Out { path, old: 0, new: bytes.len(), z: bytes });
    Ok(())
}

fn wire_free(base_graph: &[u8], side: &Side, y: &mut Byml, taken_h: &mut Vec<u64>, targets: &[TargetActor], outs: &mut Vec<Out>) -> Res<()> {
    let (map, suffix): (&str, &str) = (side.map, side.suffix);
    let raws: [&[u8]; 2] = [side.raw, side.other_raw];
    let mut taken_id: Vec<String> = Vec::new();
    let mut refs: Vec<Node> = Vec::new();
    let mut wired: Vec<(Body, [String; 5])> = Vec::with_capacity(targets.len());

    for (i, t) in targets.iter().enumerate() {
        let eid: String = id_for(MOB_CLASS, &format!("{SEED} {map} {suffix} enemy {i}"), &taken_id);
        taken_id.push(eid.clone());
        refs.push(link(&eid, t.hash));
        let area_ids: [String; 5] = add_areas(y, &raws, taken_h, &mut taken_id, &mut refs, t, &format!("{SEED} {map} {suffix} area {i}"))?;
        wired.push((Body::New(eid), area_ids));
    }

    let mut a: Ainb = Ainb::parse(base_graph)?;
    wire_ring_group(&mut a, map, suffix, &wired)?;
    let (module_path, graph_path): (String, String) = logic_paths(map, suffix);
    push_graph(outs, &a, graph_path)?;
    let grp_h: u64 = next_hash(&raws, taken_h, &format!("{SEED} {map} {suffix} group"));
    let members: Vec<u64> = ref_hashes(&refs);
    let mut grp: Node = Node::Map(Vec::new());
    grp.set("Hash", Node::U64(grp_h));
    grp.set("Logic", Node::Str(module_path));
    grp.set("References", Node::Arr(refs));
    let gs: &mut Vec<Node> = ensure_list(y, "AiGroups")?;
    let pos: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > grp_h)).unwrap_or(gs.len());
    gs.insert(pos, grp);
    sync_load_groups(y, &members);
    Ok(())
}

fn wire_banc_side(rf: &mut Romfs, have: Have, base_graph: &[u8], side: Side, free: &[TargetActor], bound: &mut Vec<TargetActor>, outs: &mut Vec<Out>) -> Res<usize> {
    let mut y: Byml = Byml::parse(side.raw)?;
    let mut taken_h: Vec<u64> = Vec::new();
    let mut total: usize = wire_bound(rf, have, &side, &mut y, &mut taken_h, bound, outs)?;
    if !free.is_empty() {
        wire_free(base_graph, &side, &mut y, &mut taken_h, free, outs)?;
        total += free.len();
    }
    if total == 0 {
        return Ok(0);
    }
    let bs: Vec<u8> = y.write()?;
    let z: Vec<u8> = zs::compress_raw(&bs, Some(side.dict))?;
    upsert_out(outs, Out { path: side.path, old: side.raw.len(), new: bs.len(), z });
    Ok(total)
}

pub fn stage(rf: &mut Romfs, have: Have, outs: &mut Vec<Out>, skip_maps: &BS<String>) -> Res<usize> {
    let mut maps: BS<String> = BS::new();
    for o in outs.iter() {
        if let Some(m) = map_name_of_banc(&o.path)
            && !skip_maps.contains(m)
        {
            maps.insert(m.to_string());
        }
    }
    if maps.is_empty() {
        return Ok(0);
    }

    let mut per_map: BM<String, [Vec<TargetActor>; 3]> = BM::new();
    for map in &maps {
        let ps: String = map_file(map, "Static");
        let pd: String = map_file(map, "Dynamic");
        let Some(zs_s) = current_opt(rf, have, outs, &ps)? else {
            continue;
        };
        let Some(zs_d) = current_opt(rf, have, outs, &pd)? else {
            continue;
        };
        let raw_s: Vec<u8> = rf.zs.decompress(&zs_s)?;
        let raw_d: Vec<u8> = rf.zs.decompress(&zs_d)?;
        let ys: Byml = Byml::parse(&raw_s)?;
        let yd: Byml = Byml::parse(&raw_d)?;
        let mut bound: BS<u64> = BS::new();
        collect_bound_hashes(&ys, &mut bound);
        collect_bound_hashes(&yd, &mut bound);
        let mut ts: Vec<TargetActor> = Vec::new();
        let mut td: Vec<TargetActor> = Vec::new();
        let mut held: Vec<TargetActor> = Vec::new();
        collect_targets(&ys, &bound, &mut ts, &mut held);
        collect_targets(&yd, &bound, &mut td, &mut held);
        if !ts.is_empty() || !td.is_empty() || !held.is_empty() {
            per_map.insert(map.clone(), [ts, td, held]);
        }
    }
    if per_map.is_empty() {
        return Ok(0);
    }

    let pal_zs: Vec<u8> = current(rf, have, outs, PALETTES)?;
    let pal_dict: u32 = dict_id(&pal_zs).unwrap_or(0);
    let pal_raw: Vec<u8> = rf.zs.decompress(&pal_zs)?;
    let mut entries: Vec<Entry> = sarc::parse(&pal_raw)?;
    let mut orig: BM<String, Byml> = BM::new();
    for e in &entries {
        if e.name.starts_with(PAL_DIR)
            && e.name.ends_with(PAL_EXT)
            && let Ok(b) = Byml::parse(&e.data)
        {
            orig.insert(e.name.clone(), b);
        }
    }

    let base_graph: Vec<u8> = rf.read(GRAPH)?;
    let mut total_targets: usize = 0;

    for (map, [ts, td, held]) in &mut per_map {
        let base_pal: String = pick_base_palette(&orig, map);
        for (k, spec) in RINGS.iter().enumerate() {
            let pname: String = tier_pal_name(map, k);
            let entry_name: String = format!("{PAL_DIR}{pname}{PAL_EXT}");
            let data: Vec<u8> = build_tier_palette(&orig, &base_pal, spec)?;
            entries.retain(|e| e.name != entry_name);
            entries.push(Entry { name: entry_name, data });
        }

        let ps: String = map_file(map, "Static");
        let pd: String = map_file(map, "Dynamic");
        let zs_s: Vec<u8> = current(rf, have, outs, &ps)?;
        let zs_d: Vec<u8> = current(rf, have, outs, &pd)?;
        let dict_s: u32 = dict_id(&zs_s).unwrap_or(BANC_DICT);
        let dict_d: u32 = dict_id(&zs_d).unwrap_or(BANC_DICT);
        let raw_s: Vec<u8> = rf.zs.decompress(&zs_s)?;
        let raw_d: Vec<u8> = rf.zs.decompress(&zs_d)?;

        let side_s: Side = Side { map, suffix: "S", path: ps, dict: dict_s, raw: &raw_s, other_raw: &raw_d };
        let side_d: Side = Side { map, suffix: "D", path: pd, dict: dict_d, raw: &raw_d, other_raw: &raw_s };
        total_targets += wire_banc_side(rf, have, &base_graph, side_s, ts, held, outs)?;
        total_targets += wire_banc_side(rf, have, &base_graph, side_d, td, held, outs)?;
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let new_sarc: Vec<u8> = sarc::write(&entries)?;
    let new_pal_zs: Vec<u8> = if pal_dict == 0 {
        zs::compress_raw(&new_sarc, None)?
    } else {
        zs::compress_raw(&new_sarc, Some(pal_dict))?
    };
    upsert_out(
        outs,
        Out {
            path: PALETTES.to_string(),
            old: pal_raw.len(),
            new: new_sarc.len(),
            z: new_pal_zs,
        },
    );

    Ok(total_targets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    use crate::enemy_rando::{data as ed, plan::Pick, swap_plando as sp, write as ew};
    use crate::gerudo_card::multi_of;

    fn game() -> Option<Romfs> {
        let p: PB = PB::from(std::env::var("OOTRR_ROMFS").ok()?);
        p.is_dir().then(|| Romfs::open(&p).unwrap())
    }

    #[test]
    fn feat_dead_hand_darkness_targets_only_mobs_and_solos() {
        assert_eq!(map_name_of_banc("Banc/HyruleField/HyruleField_Child_Dynamic.bcett.byml.zs"), Some("HyruleField_Child"));
        assert_eq!(map_name_of_banc("Banc/DekuTree/DekuTree_Static.bcett.byml.zs"), Some("DekuTree"));
        assert!(is_darkness_target("Enemy_C_DeadHandMob"));
        assert!(is_darkness_target("Enemy_C_DeadHandSolo"));
        assert!(is_darkness_target("Enemy_C_L_DeadHandMob"));
        assert!(is_darkness_target("Enemy_C_XS_DeadHandSolo"));
        assert!(!is_darkness_target("Enemy_C_DeadHandHand"));
        assert!(!is_darkness_target("Enemy_C_DeadHandMobHand"));
        assert!(!is_darkness_target("Enemy_C_S_DeadHandHand"));
        assert!(!is_darkness_target("Enemy_DeadHand"));
        assert!(!is_darkness_target("Enemy_Octorok"));
    }

    #[test]
    fn feat_dead_hand_darkness_logic_graph_passes_audit() {
        let Some(rf) = game() else {
            return;
        };
        let base_graph: Vec<u8> = rf.read(GRAPH).unwrap();
        let mut a: Ainb = Ainb::parse(&base_graph).unwrap();
        let entries: Vec<(Body, [String; 5])> = vec![
            (
                Body::New("Enemy_0".to_string()),
                [
                    "Area_0".to_string(),
                    "Area_1".to_string(),
                    "Area_2".to_string(),
                    "Area_3".to_string(),
                    "Area_4".to_string(),
                ],
            ),
        ];
        wire_ring_group(&mut a, "HyruleField_Child", "D", &entries).unwrap();
        let bad: Vec<String> = audit(&a);
        assert!(bad.is_empty(), "audit failed: {bad:?}");
        let bytes: Vec<u8> = a.write().unwrap();
        assert_eq!(check_rings(&Ainb::parse(&bytes).unwrap()), BS::from(["Enemy_0".to_string()]));
    }

    fn source(a: &Ainb, el: usize, name: &str) -> (usize, String) {
        let i: crate::ainb::Input = a.input(BOOL, a.find_in(el, BOOL, name).unwrap()).unwrap();
        assert!(i.src >= 0, "{name} of element {el} is a constant");
        let src: usize = i.src as usize;
        let out: String = a.slots(src)[2].iter().filter(|o| o.k == BOOL).nth(i.plug as usize).unwrap().name.to_string();
        (src, out)
    }

    fn check_rings(a: &Ainb) -> BS<String> {
        let from: usize = a.els.len() - (0..a.els.len()).rev().position(|i| a.el_name(i) == ENV_HOLD).unwrap();
        let areas: Vec<usize> = (0..from).rev().filter(|&i| a.el_name(i) == AREA_NODE).take(RINGS.len()).collect();
        assert_eq!(areas.len(), RINGS.len());
        let mut bodies: BS<String> = BS::new();
        for i in areas {
            let (src, out): (usize, String) = source(a, i, DELETE);
            assert_eq!(out, DEAD);
            bodies.insert(a.prop_str(src, NAME).unwrap().to_string());
        }
        let holds: Vec<usize> = (0..a.els.len()).filter(|&i| a.el_name(i) == ENV_HOLD && a.in_str(i, "EnvPaletteResName").is_some_and(|s| s.contains("OotrrDH_"))).collect();
        assert_eq!(holds.len(), RINGS.len());
        for h in holds {
            let (gate, out): (usize, String) = source(a, h, "BootUp");
            assert_eq!(out, "True");
            let any: usize = if a.el_name(gate) == OR { gate } else { multi_of(a, gate)[0].0 as usize };
            assert_eq!(a.el_name(any), OR);
            let lives: Vec<(u16, u16)> = multi_of(a, any);
            assert_eq!(lives.len(), bodies.len());
            for (live, plug) in lives {
                assert_eq!((a.el_name(live as usize), plug), (AND, 1));
                let gated: bool = multi_of(a, live as usize).iter().any(|&(el, p)| {
                    let id: Option<&str> = a.prop_str(el as usize, NAME);
                    let outs: &[Slot] = &a.slots(el as usize)[2];
                    id.is_some_and(|n| bodies.contains(n)) && outs.iter().filter(|o| o.k == BOOL).nth(p as usize).is_some_and(|o| o.name == ALIVE)
                });
                assert!(gated, "a ring lights up without reading Logic_Alive");
            }
        }
        bodies
    }

    #[test]
    fn bug_ring_areas_stay_on_their_own_floor() {
        for spec in &RINGS {
            let a: Node = ring_area([1.0, 50.0, 2.0], spec.radius, 7);
            let s: Vec<f32> = a.get("Scale").unwrap().as_arr().unwrap().iter().filter_map(node_f32).collect();
            let at: [f32; 3] = translate_of(&a).unwrap();
            assert!(s[1] <= 12.0, "ring {} is {} m tall", spec.radius, s[1]);
            assert_eq!((s[0], s[2]), (spec.radius * 2.0, spec.radius * 2.0));
            assert_eq!(at, [1.0, 50.0 - s[1] / 2.0, 2.0]);
        }
    }

    #[test]
    fn bug_bound_mob_darkness_lifts_with_the_death_its_own_room_graph_reads() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let mut bound: usize = 0;
        for h in [0x57aa_2b57_6f61_d495_u64, 0x95c6_281c_edf2_6cef] {
            let p: &ed::Placement = d.placements.iter().find(|p| p.hash == Some(h)).unwrap();
            let pick: Pick = Pick { id: p.id.clone(), hash: h, map: p.map.clone(), from: p.kind.clone(), to: MOB_CLASS.to_string() };
            let told: sp::Entry = sp::Entry { map: None, hash: h, kind: MOB_CLASS.to_string(), at: None, yaw: None };
            let mut outs: Vec<Out> = ew::write_forced(&mut rf, &none, &[pick], &[told]).unwrap().outs;
            let before: Vec<Out> = outs.clone();
            assert!(stage(&mut rf, &none, &mut outs, &BS::new()).unwrap() >= 1);
            for o in outs.iter().filter(|o| o.path.starts_with("Banc/") && o.path.ends_with("_Static.bcett.byml.zs")) {
                let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                let acts: &[Node] = y.root.get("Actors").unwrap().as_arr().unwrap();
                if !acts.iter().any(|a| hash_of(a) == Some(h) && a.get("Gyaml").and_then(Node::as_str) == Some(MOB_CLASS)) {
                    continue;
                }
                let was: &Out = before.iter().find(|b| b.path == o.path).unwrap();
                let wy: Byml = Byml::parse(&rf.zs.decompress(&was.z).unwrap()).unwrap();
                let count = |y: &Byml| -> usize { y.root.get("AiGroups").unwrap().as_arr().unwrap().len() };
                assert_eq!(count(&y), count(&wy), "{}: a bound body gets no second controller", o.path);
                let holding: Vec<(&str, &str)> = y.root.get("AiGroups").unwrap().as_arr().unwrap().iter().filter_map(|g| {
                    let r: &Node = g.get("References")?.as_arr()?.iter().find(|r| r.get("Reference") == Some(&Node::U64(h)))?;
                    Some((g.get("Logic")?.as_str()?, r.get("Id")?.as_str()?))
                }).collect();
                let (logic, id): (&str, &str) = *holding.iter().find(|x| x.0.contains("Ootrr_DH_Dark_")).unwrap_or_else(|| panic!("{}: {holding:?}", o.path));
                let path: String = format!("Logic/{}b", logic.rsplit('/').next().unwrap());
                let a: Ainb = Ainb::parse(&outs.iter().find(|x| x.path == path).unwrap().z).unwrap();
                assert!(audit(&a).is_empty());
                assert_eq!(check_rings(&a), BS::from([id.to_string()]));
                bound += 1;
            }
        }
        assert!(bound >= 2, "{bound} bound mobs seen");
    }

    #[test]
    fn bug_upsert_out_preserves_original_old_size_for_rst_growth() {
        let mut outs: Vec<Out> = vec![Out { path: "Banc/Test/Test_Static.bcett.byml.zs".to_string(), old: 1000, new: 2500, z: vec![1] }];
        upsert_out(&mut outs, Out { path: "Banc/Test/Test_Static.bcett.byml.zs".to_string(), old: 2500, new: 4200, z: vec![2] });
        assert_eq!(outs.len(), 1);
        assert_eq!(outs[0].old, 1000);
        assert_eq!(outs[0].new, 4200);
    }

    fn no_files(_: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn bug_collect_bound_hashes_reads_reference_and_copies_presence() {
        let pres: Node = Node::Map(vec![("FlagName".to_string(), Node::Str("Ootrr_EnemySoul_DeadHand".to_string()))]);
        let mut dh: Node = actor(MOB_CLASS, 0x1234, [1.0, 2.0, 3.0], [0.0; 3]);
        dh.set("Presence", pres.clone());
        let grp: Node = Node::Map(vec![
            ("Hash".to_string(), Node::U64(0x9999)),
            ("References".to_string(), Node::Arr(vec![link("DeadHand_0", 0x1234)])),
        ]);
        let mut y: Byml = Byml {
            root: Node::Map(vec![
                ("Actors".to_string(), Node::Arr(vec![dh])),
                ("AiGroups".to_string(), Node::Arr(vec![grp])),
            ]),
            version: 7,
            big: false,
        };
        let mut bound: BS<u64> = BS::new();
        collect_bound_hashes(&y, &mut bound);
        assert!(bound.contains(&0x1234));
        let mut free: Vec<TargetActor> = Vec::new();
        let mut held: Vec<TargetActor> = Vec::new();
        collect_targets(&y, &bound, &mut free, &mut held);
        assert!(free.is_empty());
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].presence, Some(pres.clone()));
        add_areas(&mut y, &[], &mut Vec::new(), &mut Vec::new(), &mut Vec::new(), &held[0], SEED).unwrap();
        let acts: &[Node] = y.root.get("Actors").unwrap().as_arr().unwrap();
        assert_eq!(acts.len(), 1 + RINGS.len());
        assert!(acts.iter().all(|a| a.get("Presence") == Some(&pres)));
    }

    const TEST_MAP: &str = "Banc/Test/Test_Static.bcett.byml.zs";

    fn load_grouped_mob() -> Byml {
        let lists: Node = Node::Arr(vec![Node::Arr(vec![Node::U64(3)]), Node::Arr(vec![Node::U64(5), Node::U64(7)])]);
        let mut root: Node = Node::Map(Vec::new());
        root.set("Actors", Node::Arr(vec![actor("Area", 3, [0.0; 3], [0.0; 3]), actor("Area", 5, [0.0; 3], [0.0; 3]), actor(MOB_CLASS, 7, [1.0, 2.0, 3.0], [0.0; 3])]));
        for k in crate::difficulty::ambush::GROUPS {
            root.set(k, lists.clone());
        }
        Byml { root, version: 7, big: false }
    }

    fn wire(rf: &mut Romfs, y: &Byml, suffix: &str, bound: bool, outs: &mut Vec<Out>) -> Byml {
        let mut hashes: BS<u64> = BS::new();
        collect_bound_hashes(y, &mut hashes);
        let mut free: Vec<TargetActor> = Vec::new();
        let mut held: Vec<TargetActor> = Vec::new();
        collect_targets(y, &hashes, &mut free, &mut held);
        assert_eq!((free.len(), held.len()), if bound { (0, 1) } else { (1, 0) });
        let graph: Vec<u8> = rf.read(GRAPH).unwrap();
        let raw: Vec<u8> = y.write().unwrap();
        let side: Side = Side { map: "Test", suffix, path: TEST_MAP.to_string(), dict: BANC_DICT, raw: &raw, other_raw: &[] };
        let n: usize = wire_banc_side(rf, &no_files, &graph, side, &free, &mut held, outs).unwrap();
        assert_eq!(n, 1);
        let o: &Out = outs.iter().find(|o| o.path == TEST_MAP).unwrap();
        Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap()
    }

    fn assert_rings_load_with_the_mob(y: &Byml, rings: usize) {
        crate::pot_slice::twin::place::assert_aigroup_load_groups(y);
        for k in crate::difficulty::ambush::GROUPS {
            let lists: &[Node] = y.root.get(k).unwrap().as_arr().unwrap();
            assert_eq!(lists.len(), 2, "{k}");
            assert_eq!(lists[0], Node::Arr(vec![Node::U64(3)]), "{k}");
            assert_eq!(lists[1].as_arr().unwrap().len(), 2 + rings, "{k}");
        }
    }

    #[test]
    fn bug_aigroup_load_groups_darkness_rings_load_with_a_free_dead_hand() {
        let Some(mut rf) = game() else {
            return;
        };
        let y: Byml = wire(&mut rf, &load_grouped_mob(), "S", false, &mut Vec::new());
        assert_rings_load_with_the_mob(&y, RINGS.len());
    }

    #[test]
    fn bug_aigroup_load_groups_darkness_rings_load_with_a_dead_hand_of_a_room() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut outs: Vec<Out> = Vec::new();
        let room: Byml = wire(&mut rf, &load_grouped_mob(), "S", false, &mut outs);
        let y: Byml = wire(&mut rf, &room, "D", true, &mut outs);
        assert_rings_load_with_the_mob(&y, 2 * RINGS.len());
    }
}
