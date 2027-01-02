use std::collections::{BTreeMap, BTreeSet};
use std::collections::HashMap as Map;

use ootrr_core::byml::{Byml, Node};
use ootrr_core::difficulty::extras::{gyaml, pos, raw, room, EXT, SKIP_DIR};
use ootrr_core::difficulty::ground::{self, Ground};
use ootrr_core::difficulty::moving_ground::{self as mg, Movers as Mv};
pub use ootrr_core::difficulty::horde::{map_of, wanted};
use ootrr_core::enemy_rando::data::{self as ed, Age, Anchor, Movement};
use ootrr_core::enemy_rando::joint_budget::Joints;
use ootrr_core::enemy_rando::plan::extra_kind_remap;
use ootrr_core::error::Res;
use ootrr_core::qol::Have;
use ootrr_core::rng::Rng;
use ootrr_core::romfs::Romfs;

use crate::air::Wall;
use crate::no_spawn::Zone;
use crate::placement_audit as pa;
use crate::reach::{self, SWIM_SINK};
use crate::settle;
use crate::sound::{self, Site, Stand};

pub const SALT: &str = "horde-v2";
pub const SAFE_CLEAR: f32 = 5.0;
pub const SAFE_WIDE: f32 = 10.0;
pub const SAFE_BAND: f32 = 12.0;
pub const SAFE_FEW: usize = 2;
pub const SAFE_ARC: f32 = 120.0;
pub const ARRIVAL_ANCHOR: &str = "DestinationAnchor";
pub const ARRIVAL_NAMES: &[&str] = &["FieldDungeonEntranceGo", "SwapRestartPosAnchor", "HidingHole_HoleExit", "HidingHole_HoleEntrance", "HidingHole_FieldExitGo", "HidingHole_FieldEntranceGo", "PlayerPos", "ReturnHome", "HidingHoleCoverDisappearStrom_SafePosition", "PlayerWarpPoint", "FallPoint"];
pub const ARRIVALS: &[&str] = &["StartPos", "ChangeBancBeforehandAnchor", "Obj_WarpPoint_A_01", "FieldAndDungeonEntranceEventRequestActor", "MapIconEntranceAnchor"];
pub const CALM: &[&str] = &["Enemy_LikeLike", "Enemy_Dekubaba", "Enemy_Amos", "Enemy_TorchSlug", "Enemy_Skullwalltula", "Enemy_Floormaster"];
pub const SPACING: f32 = 0.5;
pub const GAP_CAP: f32 = 8.0;
pub const GAP_BAND: f32 = 6.0;
pub const BUCKET: f32 = 4.0;
pub const AVOID_BUCKET: f32 = 16.0;
pub const LAND_BUCKET: f32 = 2.0;
pub const SAMPLES: usize = 24;
pub const TRIES: usize = 3;
pub const STRIKE_OUT: u32 = 48;
pub const STRIKE_KIND: u32 = 4;
pub const STRIKE_DEAD: u32 = 1;
pub const JOINT_OUT: u32 = 2;
pub const SWIM_FROM: f64 = 0.8;
pub const OVER_WATER: f32 = 1.0;
pub const SHORE_ROOFED: f32 = 12.0;
pub const SHORE_OPEN: f32 = 24.0;
pub const SHORE_BAND: f32 = 4.0;
pub const MESH_NEAR: f32 = 0.6;
pub const GROUP_SHARE: u64 = 40;
pub const GROUP_FROM: u32 = 3;
pub const GROUP_REACH: (f32, f32) = (1.6, 4.5);
pub const GUARD_SHARE: u64 = 20;
pub const GUARD_REACH: (f32, f32) = (4.0, 10.0);
pub const HOME_TURNS: usize = 2;
pub const LARGE: f64 = 1.9;
pub const SMALL: f64 = 1.0;
pub const RESHUFFLE_VANILLA_WEIGHT: usize = 25;
pub const RESHUFFLE_BASE_WEIGHT: usize = 75;
pub const RESHUFFLE_BASE_SHARES: [usize; 3] = [55, 25, 20];
pub const PROP_REACH: f32 = 30.0;
pub const SCENERY: &[&str] = &["Land_", "Tree_", "EftLoc", "SoundLocator", "Foliage", "Env", "Animal", "EnvironmentalAnimal"];
pub const PROP_BAND: f32 = 12.0;
pub const ROOM_REACH: f32 = 25.0;
pub const ROOM_BAND: f32 = 6.0;
pub const DUNGEON_LIFT: f32 = 2.5;
pub const GRAIN: u64 = 1 << 20;
pub const BIG_GAP: f32 = 8.0;
pub const KNIGHT_SOUL: &str = "Iron_Knuckle";
pub const KNIGHTS_FIELD: usize = 2;
pub const KNIGHTS_ELSEWHERE: usize = 1;
pub const HOME_ONLY: &[&str] = &["Enemy_Keese_Fire"];
pub const OUTDOOR_FAMILIES: &[&str] = &["Guay", "Peahat"];
pub const BLAST_FAMILIES: &[&str] = &["Dodongo", "BabyDodongo"];
pub const NO_BLASTERS: &[&str] = &["DodongoCavern"];
pub const BLASTABLE: &[&str] = &["WallCrack", "CrackWall", "HitOnlyBomb", "HitBomb", "Obj_InsideTheDekuTree_SpiderWeb", "InteractiveSpiderWeb", "BreakableRock", "BombRock"];
pub const SIGHTS: &[&str] = &["Tree", "LookAttentionActor", "InterestSpotActor"];
pub const RISING_WATER: &[&str] = &["WaterTemple"];
pub const NO_MINIBOSS: &[&str] = &["KokiriForest_Child"];
pub const BOSSY: &[&str] = &["Enemy_DungeonBoss", "Enemy_MiddleBoss"];
pub const AVOID: &[(&str, f32)] = &[
    ("StartPos", 5.0),
    ("ChangeBancBeforehandAnchor", 5.0),
    ("AbilityChangeAreaForSceneChange", 5.0),
    ("FieldAndDungeonEntranceEventRequestActor", 5.0),
    ("MapIconEntranceAnchor", 5.0),
    ("EventRequestActor", 4.0),
    ("EventProxyRequestActor", 4.0),
    ("Npc_", 8.0),
    ("Shop_", 6.0),
    ("Obj_TBox", 2.5),
    ("SignBoard", 2.0),
    ("Signboard", 2.0),
    ("GossipStone", 3.0),
    ("Door", 3.0),
    ("Warp", 5.0),
    ("_Inside_", 5.0),
    ("_Interior_", 6.0),
    ("Fishing", 15.0),
    ("Horse", 10.0),
    ("Obj_FairySpirit", 5.0),
    ("Obj_EnemyCounter", 4.0),
    ("Enemy_DungeonBoss", 40.0),
    ("Enemy_MiddleBoss", 25.0),
    ("Enemy_Skulltula_Gold", 3.0),
    ("LonLon", 45.0),
    ("TempleOfTime", 30.0),
    ("Biggoron", 25.0),
    ("FairyFountain", 12.0),
    ("GreatFairyFountain", 8.0),
    ("GreatFairyFountain_Base_A_01", 20.0),
];

pub const FULL: &str = "its 10x target is met";
pub const NO_ROOM: &str = "no kind fits anywhere else in it";
pub const NO_JOINTS: &str = "the joint budget is spent and no kind without joints fits anywhere else in it";
pub const NO_CELLS: &str = "no floor Link can reach in it is free of the keep-clear rules";
pub const KEPT_CLEAR: &str = "most of its floor is kept clear (an entrance, a door, a chest, a person or an event) and no kind fits in the rest";
pub const BOSS_ROOM: &str = "a boss or miniboss fights in it";
pub const KIND_FAULTS: &[&str] = &[settle::TIGHT, settle::LOW_AIR, settle::LOW_ROOF, settle::SHALLOW, settle::CHILD_WET, settle::NO_SIZE, sound::IN_WALL, pa::MISFIT, pa::NO_CHILD, pa::NO_CHILD_WET, pa::NO_ADULT, pa::NO_KIND];
pub const CROWDED: &str = "another enemy's space is in the way";
pub const BIG_NEAR: &str = "another big enemy is within 8";
pub const UNSAFE: &str = "it is too near a place Link arrives at";
pub const JOINTS: &str = "the joint budget there is spent";
pub const NO_PROP: &str = "nothing placed within 30";
pub const ARRIVAL: &str = "an arrival point within 5";
pub const NO_SPAWN: &str = "inside a no-spawn zone";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Flat,
    Gentle,
    Any,
    Fly,
    Water,
    Ceiling,
    Mini,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub of: &'static ed::Kind,
    pub class: Class,
    pub lift: f32,
    pub group: u32,
}

impl Kind {
    pub fn new(of: &'static ed::Kind) -> Kind {
        let class: Class = class_of(of);
        let unset: f64 = match class {
            Class::Fly => 2.0,
            Class::Ceiling => 4.0,
            _ => 0.0,
        };
        let lift: f64 = of.ground_lift.or(of.body.map(|b| b.rise)).unwrap_or(unset);
        let flock: u32 = match band(of) {
            _ if of.is_miniboss() => 1,
            0 => 1,
            1 => 2,
            _ => 4,
        };
        Kind { of, class, lift: lift as f32, group: flock }
    }

    pub fn id(&self) -> &'static str {
        self.of.id.as_str()
    }
}

pub fn kinds_from(d: &'static ed::Data) -> Vec<Kind> {
    d.placeable().into_iter().map(Kind::new).collect()
}

pub fn class_of(k: &ed::Kind) -> Class {
    let has = |a: Anchor| -> bool { k.anchors.contains(&a) };
    let floor: bool = has(Anchor::Floor) || has(Anchor::Sand);
    if has(Anchor::Underwater) || (has(Anchor::WaterSurface) && !floor) {
        Class::Water
    } else if has(Anchor::Ceiling) && !floor {
        Class::Ceiling
    } else if has(Anchor::Air) && !floor {
        Class::Fly
    } else if k.is_miniboss() {
        Class::Mini
    } else if has(Anchor::Wall) || k.movement == Some(Movement::Hops) {
        Class::Any
    } else if band(k) == 0 {
        Class::Flat
    } else {
        Class::Gentle
    }
}

pub fn band(k: &ed::Kind) -> usize {
    let needs: Option<(f64, f64)> = k.needs.map(|n| (n.clear_radius.unwrap_or(0.5), n.headroom.unwrap_or(1.0)));
    k.body.map(|b| (b.radius, b.height)).or(needs).map_or(2, |b| band_of(b.0, b.1))
}

pub fn slope_max(c: Class) -> f32 {
    match c {
        Class::Flat => 10.0,
        Class::Mini => 8.0,
        Class::Gentle => 20.0,
        _ => 32.0,
    }
}

pub fn big(k: &ed::Kind) -> bool {
    band(k) == 0 && share_of(class_of(k)) == 0
}

pub fn knight(k: &ed::Kind) -> bool {
    k.soul.as_deref() == Some(KNIGHT_SOUL)
}

pub fn lives_as(k: &ed::Kind, vanilla: &str) -> bool {
    k.id == extra_kind_remap(vanilla) || k.base.as_deref() == Some(vanilla)
}

pub fn band_of(radius: f64, height: f64) -> usize {
    let bulk: f64 = (2.0 * radius).max(height);
    if bulk >= LARGE {
        0
    } else if bulk >= SMALL {
        1
    } else {
        2
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub gyaml: String,
    pub class: Class,
    pub at: [f32; 3],
    pub yaw: f32,
    pub room: Option<i32>,
    pub floor: f32,
    pub turn: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fixed {
    pub at: [f32; 3],
    pub floor: f32,
    pub turn: Option<f32>,
}

pub type Gate<'a> = dyn Fn(&Kind, [f32; 3], f32, Option<i32>, bool) -> Result<Fixed, &'static str> + 'a;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foe {
    pub at: [f32; 3],
    pub room: Option<i32>,
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub goal: Vec<Foe>,
    pub others: Vec<Foe>,
    pub times: usize,
    pub most: Option<usize>,
    pub zones: Vec<Zone>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mix {
    pub vanilla: [usize; 3],
    pub want: [usize; 3],
    pub placed: [usize; 3],
    pub closed: [bool; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub room: Option<i32>,
    pub vanilla: usize,
    pub others: usize,
    pub want: usize,
    pub placed: usize,
    pub cells: usize,
    pub walk: usize,
    pub swim: usize,
    pub kept_clear: usize,
    pub clear_by: BTreeMap<&'static str, usize>,
    pub refused: BTreeMap<&'static str, usize>,
    pub by_space: usize,
    pub by_joints: usize,
    pub sizes: [usize; 3],
    pub kinds: BTreeMap<&'static str, usize>,
    pub mix: Mix,
    pub why: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub target: usize,
    pub spots: Vec<Spot>,
    pub moving: usize,
    pub refused: BTreeMap<&'static str, usize>,
    pub mix: Mix,
    pub rooms: Vec<Tally>,
}

pub const SHARES: [&str; 3] = ["ground", "air", "water"];

pub fn share_of(c: Class) -> usize {
    match c {
        Class::Fly | Class::Ceiling => 1,
        Class::Water => 2,
        _ => 0,
    }
}

pub fn share_of_kind(d: &ed::Data, g: &str) -> usize {
    d.kind(g).map_or(0, |k| share_of(class_of(k)))
}

pub fn split(n: usize, w: [usize; 3]) -> [usize; 3] {
    let total: usize = w.iter().sum();
    if total == 0 {
        return [n, 0, 0];
    }
    let mut out: [usize; 3] = [0; 3];
    for i in 0..3 {
        out[i] = n * w[i] / total;
    }
    let mut order: Vec<usize> = (0..3).collect();
    order.sort_by_key(|i| (std::cmp::Reverse(n * w[*i] % total), *i));
    let short: usize = n - out.iter().sum::<usize>();
    for i in order.into_iter().take(short) {
        out[i] += 1;
    }
    out
}

pub fn reshuffle_weights(vanilla: [usize; 3], has: [bool; 3]) -> [usize; 3] {
    let base_raw: [usize; 3] = [0, 1, 2].map(|i| if has[i] { RESHUFFLE_BASE_SHARES[i] } else { 0 });
    let base_sum: usize = base_raw.iter().sum();
    let van_raw: [usize; 3] = [0, 1, 2].map(|i| if has[i] { vanilla[i] } else { 0 });
    let van_sum: usize = van_raw.iter().sum();
    if base_sum == 0 {
        return [0; 3];
    }
    if van_sum == 0 {
        return base_raw;
    }
    [0, 1, 2].map(|i| {
        if !has[i] {
            0
        } else {
            let v: usize = van_raw[i] * 1000 / van_sum;
            let b: usize = base_raw[i] * 1000 / base_sum;
            v * RESHUFFLE_VANILLA_WEIGHT + b * RESHUFFLE_BASE_WEIGHT
        }
    })
}

pub struct Shares {
    pub mix: Mix,
}

impl Shares {
    pub fn of(vanilla: [usize; 3], want: usize, has: [bool; 3]) -> Shares {
        let w: [usize; 3] = reshuffle_weights(vanilla, has);
        let mut s: Shares = Shares { mix: Mix { vanilla, want: split(want, w), ..Mix::default() } };
        for (i, h) in has.iter().enumerate() {
            if !h {
                s.close(i);
            }
        }
        s
    }

    pub fn need(&self, s: usize) -> usize {
        self.mix.want[s].saturating_sub(self.mix.placed[s])
    }

    pub fn close(&mut self, s: usize) {
        if self.mix.closed[s] {
            return;
        }
        self.mix.closed[s] = true;
        let left: usize = self.need(s);
        self.mix.want[s] = self.mix.placed[s];
        let open: [bool; 3] = self.mix.closed.map(|c| !c);
        let mut w: [usize; 3] = reshuffle_weights(self.mix.vanilla, open);
        if w.iter().sum::<usize>() == 0 {
            w = open.map(usize::from);
        }
        if w.iter().sum::<usize>() == 0 {
            return;
        }
        let more: [usize; 3] = split(left, w);
        for i in 0..3 {
            self.mix.want[i] += more[i];
        }
    }

    pub fn next(&self) -> Option<usize> {
        (0..3).filter(|i| !self.mix.closed[*i] && self.need(*i) > 0).max_by_key(|i| (self.need(*i) * 1000 / self.mix.want[*i].max(1), std::cmp::Reverse(*i)))
    }
}

pub fn deck(bands: &[Vec<usize>; 3]) -> Vec<usize> {
    let mut keyed: Vec<(f32, usize, usize)> = Vec::new();
    for (b, v) in bands.iter().enumerate() {
        for (j, i) in v.iter().enumerate() {
            keyed.push(((j as f32 + 0.5) / v.len() as f32, b, *i));
        }
    }
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    keyed.into_iter().map(|x| x.2).collect()
}

struct Scene {
    map: String,
    acts: Vec<Node>,
}

pub fn cell(p: [f32; 3]) -> (i32, i32) {
    ((p[0] / PROP_REACH).floor() as i32, (p[2] / PROP_REACH).floor() as i32)
}

pub fn near_prop(props: &Map<(i32, i32), Vec<[f32; 3]>>, p: [f32; 3]) -> bool {
    let c: (i32, i32) = cell(p);
    for x in c.0 - 1..=c.0 + 1 {
        for z in c.1 - 1..=c.1 + 1 {
            if props.get(&(x, z)).is_some_and(|v| v.iter().any(|q| (q[0] - p[0]).hypot(q[2] - p[2]) < PROP_REACH && (q[1] - p[1]).abs() < PROP_BAND)) {
                return true;
            }
        }
    }
    false
}

pub fn flat_gap(a: [f32; 3], p: [f32; 3]) -> Option<f32> {
    if (a[1] - p[1]).abs() >= SAFE_BAND {
        return None;
    }
    Some((a[0] - p[0]).hypot(a[2] - p[2]))
}

pub fn open_arc(angles: &[f32]) -> f32 {
    if angles.is_empty() {
        return 360.0;
    }
    let mut v: Vec<f32> = angles.iter().map(|a| a.rem_euclid(360.0)).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let mut best: f32 = v[0] + 360.0 - v[v.len() - 1];
    for w in v.windows(2) {
        best = best.max(w[1] - w[0]);
    }
    best
}

pub fn bearing(a: [f32; 3], p: [f32; 3]) -> f32 {
    (p[2] - a[2]).atan2(p[0] - a[0]).to_degrees()
}

pub fn nearest_arrival(arrivals: &[[f32; 3]], p: [f32; 3]) -> f32 {
    arrivals.iter().filter_map(|a| flat_gap(*a, p)).fold(f32::MAX, f32::min)
}

fn unit(rng: &mut Rng) -> f32 {
    rng.below(GRAIN) as f32 / GRAIN as f32
}

fn near(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2]).hypot(a[1] - b[1])
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

pub fn room_near(rooms: &[([f32; 3], i32)], p: [f32; 3]) -> Option<i32> {
    rooms.iter().filter(|r| (r.0[1] - p[1]).abs() < ROOM_BAND).map(|r| ((r.0[0] - p[0]).hypot(r.0[2] - p[2]), r.1)).filter(|r| r.0 < ROOM_REACH).min_by(|a, b| a.0.total_cmp(&b.0)).map(|r| r.1)
}

fn bucket(p: [f32; 3], size: f32) -> (i32, i32) {
    ((p[0] / size).floor() as i32, (p[2] / size).floor() as i32)
}

fn avoid_rule(actor: &str) -> Option<&'static (&'static str, f32)> {
    AVOID.iter().filter(|(s, _)| actor.contains(s)).max_by_key(|(s, _)| s.len())
}

#[derive(Default)]
pub struct Avoid {
    close: Map<(i32, i32), Vec<([f32; 3], f32, &'static str)>>,
    wide: Vec<([f32; 3], f32, &'static str)>,
    zones: Vec<Zone>,
    drop_ban: Vec<Wall>,
}

impl Avoid {
    fn outside(zones: &[Zone], drop_ban: &[Wall], map: &str, age: Age) -> Avoid {
        Avoid { zones: zones.iter().filter(|z| z.matches(map, age)).cloned().collect(), drop_ban: drop_ban.to_vec(), ..Avoid::default() }
    }

    fn zoned(&self, p: [f32; 3]) -> bool {
        self.zones.iter().any(|z| z.contains(p.map(f64::from))) || self.drop_ban.iter().any(|w| w.holds(p.map(f64::from)))
    }

    pub fn add(&mut self, p: [f32; 3], r: f32, rule: &'static str) {
        if r > AVOID_BUCKET {
            self.wide.push((p, r, rule));
        } else {
            self.close.entry(bucket(p, AVOID_BUCKET)).or_default().push((p, r, rule));
        }
    }

    pub fn rule(&self, p: [f32; 3]) -> Option<&'static str> {
        if self.zoned(p) {
            return Some(NO_SPAWN);
        }
        if let Some(w) = self.wide.iter().find(|(a, r, _)| near(*a, p) < *r) {
            return Some(w.2);
        }
        let c: (i32, i32) = bucket(p, AVOID_BUCKET);
        for x in c.0 - 1..=c.0 + 1 {
            for z in c.1 - 1..=c.1 + 1 {
                if let Some(hit) = self.close.get(&(x, z)).and_then(|v| v.iter().find(|(a, r, _)| near(*a, p) < *r)) {
                    return Some(hit.2);
                }
            }
        }
        None
    }

    pub fn hits(&self, p: [f32; 3]) -> bool {
        self.rule(p).is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f32; 3],
    pub lo: f32,
    pub hi: f32,
    pub r: f32,
}

pub fn clashes(a: &Body, b: &Body) -> bool {
    a.lo < b.hi && b.lo < a.hi && flat(a.at, b.at) < (a.r + b.r).max(SPACING)
}

pub fn body_of(d: &ed::Data, g: &str, p: [f32; 3]) -> Body {
    let k: Option<&ed::Kind> = d.kind(extra_kind_remap(g));
    let (r, h): (f64, f64) = k.and_then(|k| k.needs).map_or((0.5, 2.0), |n| (n.clear_radius.unwrap_or(0.5), n.headroom.unwrap_or(2.0)));
    let hangs: bool = k.is_some_and(|k| k.anchors == [Anchor::Ceiling]);
    let (lo, hi): (f32, f32) = if hangs { (p[1] - h as f32, p[1]) } else { (p[1] - 1.0, p[1] + h as f32) };
    Body { at: p, lo, hi, r: r as f32 }
}

pub fn column(stand: Stand, at: [f32; 3], floor: f32, r: f32, h: f32, tall: f32) -> Body {
    let (lo, hi): (f32, f32) = match stand {
        Stand::Floor | Stand::Under => (at[1], at[1] + h),
        Stand::Air => (floor, (at[1] + tall).max(floor + h)),
        Stand::Roof => (at[1] - h, at[1]),
        Stand::Wall => (at[1] - 0.5, at[1] + 0.5),
        Stand::Surface => (at[1] - 0.5, at[1] + h),
    };
    Body { at, lo, hi, r }
}

fn bit(s: Stand) -> u8 {
    match s {
        Stand::Floor => 1,
        Stand::Air => 2,
        Stand::Roof => 4,
        Stand::Wall => 8,
        Stand::Surface => 16,
        Stand::Under => 32,
    }
}

pub const DRY: u8 = 0;
pub const SHALLOW: u8 = 1;
pub const SWIM: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cell {
    at: [f32; 3],
    room: u32,
    wet: u8,
    dead: u8,
    slope: f32,
    arr: f32,
    gap: f32,
    shore: f32,
    tried: u128,
}

#[derive(Clone, Copy)]
struct Info {
    k: Kind,
    r: f32,
    h: f32,
    tall: f32,
    cost: u32,
    share: usize,
    band: usize,
    home: bool,
    big: bool,
    calm: bool,
    knight: bool,
    airy: bool,
}

pub fn stand_on(anchors: &[Anchor], class: Class, wet: u8, child: bool) -> Option<(Stand, bool)> {
    let has = |a: Anchor| -> bool { anchors.contains(&a) };
    let airy: bool = anchors == [Anchor::Air];
    match wet {
        SWIM if has(Anchor::Underwater) => (!child).then_some((Stand::Under, true)),
        SWIM if has(Anchor::WaterSurface) => Some((Stand::Surface, true)),
        SWIM | SHALLOW => airy.then_some((Stand::Air, true)),
        _ if class == Class::Water => None,
        _ if has(Anchor::Floor) || has(Anchor::Sand) => Some((Stand::Floor, false)),
        _ if has(Anchor::Wall) => Some((Stand::Wall, false)),
        _ if has(Anchor::Ceiling) => Some((Stand::Roof, false)),
        _ => airy.then_some((Stand::Air, false)),
    }
}

struct Hall {
    key: Option<i32>,
    tally: Tally,
    cells: Vec<u32>,
    sh: Shares,
    decks: [Vec<usize>; 3],
    at: [usize; 3],
    strikes: Vec<u32>,
    jfail: Vec<u32>,
    shut: Vec<u8>,
    last: Vec<Option<[f32; 3]>>,
    sights: Vec<[f32; 3]>,
    done: bool,
}

struct World {
    cells: Vec<Cell>,
    grid: Map<(i32, i32), Vec<u32>>,
    land: Map<(i32, i32), Vec<f32>>,
    bodies: Vec<Body>,
    held: Map<(i32, i32), Vec<u32>>,
    widest: f32,
    arrivals: Vec<[f32; 3]>,
    zone: Vec<Vec<f32>>,
    avoid: Avoid,
    bigs: Vec<[f32; 3]>,
    knights: usize,
    knight_cap: usize,
    shore: f32,
    child: bool,
    dungeon: bool,
}

impl World {
    fn around(&self, p: [f32; 3], r: f32) -> Vec<u32> {
        let (a, b): ((i32, i32), (i32, i32)) = (bucket([p[0] - r, 0.0, p[2] - r], BUCKET), bucket([p[0] + r, 0.0, p[2] + r], BUCKET));
        let mut out: Vec<u32> = Vec::new();
        for x in a.0..=b.0 {
            for z in a.1..=b.1 {
                if let Some(v) = self.grid.get(&(x, z)) {
                    out.extend(v.iter().copied().filter(|c| flat(self.cells[*c as usize].at, p) <= r));
                }
            }
        }
        out
    }

    fn hold(&mut self, b: Body) {
        for c in self.around(b.at, GAP_CAP) {
            let cell: &mut Cell = &mut self.cells[c as usize];
            if cell.at[1] > b.lo - GAP_BAND && cell.at[1] < b.hi + GAP_BAND {
                cell.gap = cell.gap.min(flat(cell.at, b.at));
            }
        }
        self.held.entry(bucket(b.at, BUCKET)).or_default().push(self.bodies.len() as u32);
        self.widest = self.widest.max(b.r);
        self.bodies.push(b);
    }

    fn clash(&self, b: &Body) -> bool {
        let c: (i32, i32) = bucket(b.at, BUCKET);
        let span: i32 = ((b.r + self.widest).max(SPACING) / BUCKET).ceil() as i32;
        (c.0 - span..=c.0 + span).any(|x| (c.1 - span..=c.1 + span).any(|z| self.held.get(&(x, z)).is_some_and(|v| v.iter().any(|i| clashes(&self.bodies[*i as usize], b)))))
    }

    fn safe(&self, calm: bool, p: [f32; 3]) -> bool {
        for (i, a) in self.arrivals.iter().enumerate() {
            let Some(d) = flat_gap(*a, p) else {
                continue;
            };
            if d < SAFE_CLEAR {
                return false;
            }
            if d < SAFE_WIDE {
                if !calm || self.zone[i].len() >= SAFE_FEW {
                    return false;
                }
                let mut v: Vec<f32> = self.zone[i].clone();
                v.push(bearing(*a, p));
                if open_arc(&v) < SAFE_ARC {
                    return false;
                }
            }
        }
        true
    }

    fn arrive(&mut self, p: [f32; 3]) {
        for (i, a) in self.arrivals.iter().enumerate() {
            if flat_gap(*a, p).is_some_and(|d| d < SAFE_WIDE) {
                self.zone[i].push(bearing(*a, p));
            }
        }
    }

    fn shore_of(&mut self, c: u32) -> f32 {
        let cell: Cell = self.cells[c as usize];
        if !cell.shore.is_nan() {
            return cell.shore;
        }
        let k: (i32, i32) = bucket(cell.at, LAND_BUCKET);
        let span: i32 = (self.shore / LAND_BUCKET).ceil() as i32;
        let mut best: f32 = f32::MAX;
        for x in k.0 - span..=k.0 + span {
            for z in k.1 - span..=k.1 + span {
                if self.land.get(&(x, z)).is_some_and(|v| v.iter().any(|y| (y - cell.at[1]).abs() <= SHORE_BAND)) {
                    best = best.min((((x - k.0) * (x - k.0) + (z - k.1) * (z - k.1)) as f32).sqrt() * LAND_BUCKET);
                }
            }
        }
        self.cells[c as usize].shore = best;
        best
    }

    fn ok(&mut self, c: u32, n: usize, i: &Info) -> bool {
        let cell: Cell = self.cells[c as usize];
        let Some((stand, wet)) = stand_on(&i.k.of.anchors, i.k.class, cell.wet, self.child) else {
            return false;
        };
        if cell.dead & bit(stand) != 0 || cell.tried & (1 << n) != 0 || cell.gap < i.r.clamp(SPACING, GAP_CAP) || (cell.arr < SAFE_WIDE && !i.calm) {
            return false;
        }
        if stand == Stand::Floor && cell.slope > slope_max(i.k.class) {
            return false;
        }
        !(wet && stand != Stand::Under) || self.shore_of(c) <= self.shore
    }
}

fn dealt(pool: &[Info], share: usize, rng: &mut Rng) -> Vec<usize> {
    let mut bands: [Vec<usize>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for (n, i) in pool.iter().enumerate().filter(|x| x.1.share == share) {
        for _ in 0..if i.home { HOME_TURNS } else { 1 } {
            bands[i.band].push(n);
        }
    }
    for b in bands.iter_mut() {
        rng.shuffle(b);
    }
    deck(&bands)
}

struct Run<'a> {
    w: World,
    halls: Vec<Hall>,
    pool: Vec<Info>,
    rng: Rng,
    joints: Joints<'static>,
    map: &'static str,
    age: Age,
    mv: Option<&'a Mv>,
    gate: &'a Gate<'a>,
    plan: Plan,
}

impl Run<'_> {
    fn open(&self, h: usize, n: usize) -> bool {
        self.halls[h].shut[n] == 0 && (!self.pool[n].knight || self.w.knights < self.w.knight_cap)
    }

    fn draw(&mut self, h: usize, s: usize) -> Option<usize> {
        for _ in 0..2 {
            while self.halls[h].at[s] < self.halls[h].decks[s].len() {
                let n: usize = self.halls[h].decks[s][self.halls[h].at[s]];
                self.halls[h].at[s] += 1;
                if self.open(h, n) {
                    return Some(n);
                }
            }
            let fresh: Vec<usize> = dealt(&self.pool, s, &mut self.rng);
            if !fresh.iter().any(|n| self.open(h, *n)) {
                return None;
            }
            self.halls[h].decks[s] = fresh;
            self.halls[h].at[s] = 0;
        }
        None
    }

    fn by(&mut self, h: usize, n: usize, from: [f32; 3], reach: (f32, f32)) -> Option<u32> {
        let room: u32 = h as u32;
        let near: Vec<u32> = self.w.around(from, reach.1).into_iter().filter(|c| self.w.cells[*c as usize].room == room && flat(self.w.cells[*c as usize].at, from) >= reach.0).collect();
        if near.is_empty() {
            return None;
        }
        let start: usize = self.rng.below(near.len() as u64) as usize;
        (0..near.len().min(SAMPLES)).map(|j| near[(start + j * 7) % near.len()]).find(|c| self.w.ok(*c, n, &self.pool[n]))
    }

    fn choose(&mut self, h: usize, n: usize) -> Option<u32> {
        let i: Info = self.pool[n];
        if i.big && !self.halls[h].sights.is_empty() && self.rng.below(100) < GUARD_SHARE {
            let s: [f32; 3] = self.halls[h].sights[self.rng.below(self.halls[h].sights.len() as u64) as usize];
            if let Some(c) = self.by(h, n, s, GUARD_REACH) {
                return Some(c);
            }
        }
        if !i.big && i.k.group >= GROUP_FROM && self.rng.below(100) < GROUP_SHARE {
            if let Some(c) = self.halls[h].last[n].and_then(|p| self.by(h, n, p, GROUP_REACH)) {
                return Some(c);
            }
        }
        let len: usize = self.halls[h].cells.len();
        if len == 0 {
            return None;
        }
        let mut best: Option<(f32, u32)> = None;
        for _ in 0..SAMPLES {
            let c: u32 = self.halls[h].cells[self.rng.below(len as u64) as usize];
            if self.w.ok(c, n, &self.pool[n]) && best.is_none_or(|b| self.w.cells[c as usize].gap > b.0) {
                best = Some((self.w.cells[c as usize].gap, c));
            }
        }
        if let Some(b) = best {
            return Some(b.1);
        }
        let start: usize = self.rng.below(len as u64) as usize;
        (0..len).map(|j| self.halls[h].cells[(start + j) % len]).find(|c| self.w.ok(*c, n, &self.pool[n]))
    }

    fn refuse(&mut self, h: usize, c: u32, n: usize, stand: Stand, why: &'static str) -> u32 {
        *self.plan.refused.entry(why).or_insert(0) += 1;
        *self.halls[h].tally.refused.entry(why).or_insert(0) += 1;
        let cell: &mut Cell = &mut self.w.cells[c as usize];
        cell.tried |= 1 << n;
        if why == settle::UNREAD {
            cell.dead = u8::MAX;
            STRIKE_DEAD
        } else if KIND_FAULTS.contains(&why) || [CROWDED, BIG_NEAR, UNSAFE].contains(&why) {
            STRIKE_KIND
        } else {
            cell.dead |= bit(stand);
            STRIKE_DEAD
        }
    }

    fn put(&mut self, h: usize, n: usize, c: u32) -> Result<(), (u32, bool)> {
        let cell: Cell = self.w.cells[c as usize];
        let i: Info = self.pool[n];
        let Some((stand, wet)) = stand_on(&i.k.of.anchors, i.k.class, cell.wet, self.w.child) else {
            return Err((STRIKE_KIND, false));
        };
        let floor: f32 = if cell.wet == SWIM { cell.at[1] + SWIM_SINK as f32 } else { cell.at[1] };
        let lift: f32 = match stand {
            Stand::Air if wet => (if self.w.dungeon { i.k.lift.min(DUNGEON_LIFT) } else { i.k.lift }).max(OVER_WATER),
            Stand::Air => if self.w.dungeon { i.k.lift.min(DUNGEON_LIFT) } else { i.k.lift },
            _ => 0.0,
        };
        let at: [f32; 3] = [cell.at[0], floor + lift, cell.at[2]];
        if !self.joints.fits(self.map, self.age, at.map(|v| v as f64), i.cost) {
            *self.plan.refused.entry(JOINTS).or_insert(0) += 1;
            return Err((0, true));
        }
        let key: Option<i32> = self.halls[h].key;
        let fx: Fixed = match (self.gate)(&i.k, at, floor, key, wet) {
            Ok(f) => f,
            Err(why) => return Err((self.refuse(h, c, n, stand,why), false)),
        };
        if self.mv.is_some_and(|m| mg::moving_surface(m, fx.at, fx.floor).is_some()) {
            self.plan.moving += 1;
            return Err((self.refuse(h, c, n, stand,settle::MOVING), false));
        }
        if self.w.avoid.zoned(fx.at) {
            return Err((self.refuse(h, c, n, stand, NO_SPAWN), false));
        }
        let body: Body = column(stand, fx.at, fx.floor, i.r, i.h, i.tall);
        if self.w.avoid.hits(fx.at) || !self.w.safe(i.calm, fx.at) {
            return Err((self.refuse(h, c, n, stand,UNSAFE), false));
        }
        if self.w.clash(&body) {
            return Err((self.refuse(h, c, n, stand,CROWDED), false));
        }
        if i.big && self.w.bigs.iter().any(|b| near(*b, fx.at) < BIG_GAP) {
            return Err((self.refuse(h, c, n, stand,BIG_NEAR), false));
        }
        if !self.joints.fits(self.map, self.age, fx.at.map(|v| v as f64), i.cost) {
            *self.plan.refused.entry(JOINTS).or_insert(0) += 1;
            return Err((0, true));
        }
        self.joints.put(self.map, self.age, fx.at.map(|v| v as f64), i.cost);
        self.w.hold(body);
        self.w.arrive(fx.at);
        if i.big {
            self.w.bigs.push(fx.at);
        }
        if i.knight {
            self.w.knights += 1;
        }
        let yaw: f32 = unit(&mut self.rng) * std::f32::consts::TAU;
        self.plan.spots.push(Spot { gyaml: i.k.id().to_string(), class: i.k.class, at: fx.at, yaw, room: key, floor: fx.floor, turn: fx.turn });
        let hall: &mut Hall = &mut self.halls[h];
        hall.last[n] = Some(fx.at);
        hall.sh.mix.placed[i.share] += 1;
        hall.tally.placed += 1;
        hall.tally.sizes[i.band] += 1;
        *hall.tally.kinds.entry(i.k.id()).or_insert(0) += 1;
        Ok(())
    }

    fn turn(&mut self, h: usize) {
        let Some(s) = self.halls[h].sh.next() else {
            self.halls[h].done = true;
            return;
        };
        let Some(n) = self.draw(h, s) else {
            self.halls[h].sh.close(s);
            return;
        };
        for _ in 0..TRIES {
            let Some(c) = self.choose(h, n) else {
                self.halls[h].shut[n] = 1;
                return;
            };
            match self.put(h, n, c) {
                Ok(()) => {
                    self.halls[h].strikes[n] = 0;
                    self.halls[h].jfail[n] = 0;
                    return;
                }
                Err((_, true)) => {
                    self.halls[h].jfail[n] += 1;
                    if self.halls[h].jfail[n] >= JOINT_OUT {
                        self.halls[h].shut[n] = 2;
                    }
                    return;
                }
                Err((points, false)) => {
                    self.halls[h].strikes[n] += points;
                    if self.halls[h].strikes[n] >= STRIKE_OUT {
                        self.halls[h].shut[n] = 1;
                        return;
                    }
                }
            }
        }
    }

    fn all(&mut self) {
        loop {
            let next: Option<usize> = (0..self.halls.len()).filter(|h| !self.halls[*h].done).min_by_key(|h| (self.halls[*h].tally.placed * 100_000 / self.halls[*h].tally.want.max(1), *h));
            let Some(h) = next else {
                break;
            };
            self.turn(h);
        }
    }
}

fn depth(site: &Site, p: [f64; 3]) -> Option<f64> {
    sound::depth_at(site, [p[0], p[1] + sound::FLAT, p[2]])
}

fn plan_map(sc: &Scene, g: &Ground, land: &pa::Ground, d: &'static ed::Data, base: &str, age: Age, seed: &str, mv: Option<&Mv>, ask: &Ask, gate: &Gate) -> Res<Plan> {
    let mut avoid: Avoid = Avoid::outside(&ask.zones, &land.drop_ban, &sc.map, age);
    let mut rooms: Vec<([f32; 3], i32)> = Vec::new();
    let mut banned: Vec<i32> = Vec::new();
    let mut homes: BTreeSet<&str> = BTreeSet::new();
    let mut arrivals: Vec<[f32; 3]> = Vec::new();
    let mut props: Map<(i32, i32), Vec<[f32; 3]>> = Map::new();
    let mut sights: Vec<[f32; 3]> = Vec::new();
    let mut bigs: Vec<[f32; 3]> = Vec::new();
    let mut knights: usize = 0;
    let mut blastable: bool = NO_BLASTERS.contains(&sc.map.as_str());
    let mut bodies: Vec<Body> = Vec::new();
    for a in &sc.acts {
        let Some(p) = pos(a) else {
            continue;
        };
        let origin: bool = p[0].abs() < 0.01 && p[2].abs() < 0.01;
        let n: &str = gyaml(a);
        if n.starts_with("Enemy_") && !origin {
            bodies.push(body_of(d, n, p));
        }
        if n.starts_with("Enemy_") {
            homes.insert(n);
        }
        if let Some(k) = d.kind(n) {
            if big(k) {
                bigs.push(p);
            }
            knights += usize::from(knight(k));
        }
        if BLASTABLE.iter().any(|b| n.contains(b)) {
            blastable = true;
        }
        if !origin && SIGHTS.iter().any(|x| n.contains(x)) {
            sights.push(p);
        }
        let named: bool = n == ARRIVAL_ANCHOR && a.get("Name").and_then(|v| v.as_str()).is_some_and(|t| ARRIVAL_NAMES.iter().any(|x| t.starts_with(x)));
        if (ARRIVALS.contains(&n) || named) && !origin {
            arrivals.push(p);
        }
        let lair: bool = room(a).is_some() && BOSSY.iter().any(|b| n.starts_with(b));
        if let Some((s, r)) = avoid_rule(n).filter(|_| !lair) {
            avoid.add(p, *r, s);
        }
        if let Some(r) = room(a) {
            rooms.push((p, r));
            if BOSSY.iter().any(|b| n.starts_with(b)) {
                banned.push(r);
            }
        }
        if origin || n.starts_with("Area") {
            continue;
        }
        if !SCENERY.iter().any(|x| n.starts_with(x)) {
            props.entry(cell(p)).or_default().push(p);
        }
    }
    for o in &ask.others {
        bodies.push(body_of(d, &o.kind, o.at));
        if let Some(k) = d.kind(&o.kind) {
            if big(k) {
                bigs.push(o.at);
            }
            knights += usize::from(knight(k));
        }
    }
    let dungeon: bool = !rooms.is_empty();
    let roomed: bool = ask.goal.iter().any(|f| f.room.is_some());
    let key_of = |tag: Option<i32>, p: [f32; 3]| -> Option<i32> { if roomed { tag.or_else(|| room_near(&rooms, p)) } else { None } };
    let mut halls: Vec<Hall> = Vec::new();
    let mut hall_of: BTreeMap<Option<i32>, usize> = BTreeMap::new();
    for (list, goal) in [(&ask.goal, true), (&ask.others, false)] {
        for f in list {
            let key: Option<i32> = key_of(f.room, f.at);
            let h: usize = *hall_of.entry(key).or_insert_with(|| {
                halls.push(Hall { key, tally: Tally { room: key, ..Tally::default() }, cells: Vec::new(), sh: Shares { mix: Mix::default() }, decks: [Vec::new(), Vec::new(), Vec::new()], at: [0; 3], strikes: Vec::new(), jfail: Vec::new(), shut: Vec::new(), last: Vec::new(), sights: Vec::new(), done: false });
                halls.len() - 1
            });
            if goal {
                halls[h].tally.vanilla += 1;
                halls[h].tally.mix.vanilla[share_of_kind(d, &f.kind)] += 1;
            } else {
                halls[h].tally.others += 1;
            }
        }
    }
    for h in halls.iter_mut() {
        h.tally.want = (ask.times * h.tally.vanilla).saturating_sub(h.tally.vanilla + h.tally.others);
        if h.key.is_some_and(|r| banned.contains(&r)) {
            h.tally.want = 0;
            h.tally.why = BOSS_ROOM;
        }
    }
    let asked: usize = halls.iter().map(|h| h.tally.want).sum();
    if let Some(most) = ask.most.filter(|m| *m < asked) {
        for h in halls.iter_mut() {
            h.tally.want = h.tally.want * most / asked;
        }
    }
    let site: Site = land.site();
    let tagged: Vec<([f64; 3], i32)> = rooms.iter().map(|r| (r.0.map(|v| v as f64), r.1)).collect();
    let nodes: Vec<reach::Node> = land.reach.spots(&land.land.solid, &tagged);
    let mut w: World = World { cells: Vec::new(), grid: Map::new(), land: Map::new(), bodies: Vec::new(), held: Map::new(), widest: 0.0, zone: vec![Vec::new(); arrivals.len()], arrivals, avoid, bigs, knights, knight_cap: if sc.map.starts_with("HyruleField") { KNIGHTS_FIELD } else { KNIGHTS_ELSEWHERE }, shore: if dungeon { SHORE_ROOFED } else { SHORE_OPEN }, child: age != Age::Adult, dungeon };
    for n in &nodes {
        let p: [f32; 3] = n.at.map(|v| v as f32);
        let deep: Option<f64> = if n.swim { None } else { depth(&site, n.at) };
        let wet: u8 = if n.swim {
            SWIM
        } else if deep.is_some() {
            SHALLOW
        } else {
            DRY
        };
        if wet == DRY {
            let v: &mut Vec<f32> = w.land.entry(bucket(p, LAND_BUCKET)).or_default();
            if !v.iter().any(|y| (y - p[1]).abs() < 1.0) {
                v.push(p[1]);
            }
        }
        if deep.is_some_and(|x| x > SWIM_FROM) {
            continue;
        }
        let Some(h) = hall_of.get(&key_of(n.tag, p)).copied().filter(|h| halls[*h].tally.want > 0) else {
            continue;
        };
        halls[h].tally.cells += 1;
        let arr: f32 = nearest_arrival(&w.arrivals, p);
        let rule: Option<&'static str> = if !near_prop(&props, p) {
            Some(NO_PROP)
        } else if arr < SAFE_CLEAR {
            Some(ARRIVAL)
        } else {
            w.avoid.rule(p)
        };
        if let Some(r) = rule {
            halls[h].tally.kept_clear += 1;
            *halls[h].tally.clear_by.entry(r).or_insert(0) += 1;
            continue;
        }
        let slope: f32 = if wet == DRY { g.floor_near(p[0], p[1], p[2], MESH_NEAR, MESH_NEAR).map_or(f32::MAX, |(_, f)| g.faces[f as usize].slope) } else { f32::MAX };
        if wet == SWIM {
            halls[h].tally.swim += 1;
        } else if slope < f32::MAX {
            halls[h].tally.walk += 1;
        }
        let c: u32 = w.cells.len() as u32;
        w.cells.push(Cell { at: p, room: h as u32, wet, dead: 0, slope, arr, gap: GAP_CAP, shore: f32::NAN, tried: 0 });
        w.grid.entry(bucket(p, BUCKET)).or_default().push(c);
        halls[h].cells.push(c);
    }
    drop(nodes);
    for b in bodies {
        w.hold(b);
    }
    let rising: bool = RISING_WATER.contains(&sc.map.as_str());
    let mut pool: Vec<Info> = Vec::new();
    for k in kinds_from(d) {
        let of: &'static ed::Kind = k.of;
        let home: bool = homes.iter().any(|n| lives_as(of, n));
        let fits: bool = match k.class {
            Class::Ceiling => dungeon,
            Class::Fly | Class::Water => true,
            Class::Mini => !rising,
            _ => !rising || home,
        };
        let family: &str = of.family.as_str();
        if !fits || (of.is_miniboss() && NO_MINIBOSS.contains(&sc.map.as_str())) || (OUTDOOR_FAMILIES.contains(&family) && dungeon) || (HOME_ONLY.contains(&k.id()) && !home) || (BLAST_FAMILIES.contains(&family) && blastable && (!home || NO_BLASTERS.contains(&sc.map.as_str()))) {
            continue;
        }
        let Some(need) = of.room() else {
            continue;
        };
        let h: f64 = need.headroom.unwrap_or(2.0);
        pool.push(Info { k, r: need.clear_radius.unwrap_or(0.5) as f32, h: h as f32, tall: of.body.map_or(h, |b| b.height) as f32, cost: of.joint_count, share: share_of(k.class), band: band(of), home, big: big(of), calm: CALM.contains(&k.id()), knight: knight(of), airy: of.anchors == [Anchor::Air] });
    }
    for h in halls.iter_mut() {
        let dry: bool = h.cells.iter().any(|c| w.cells[*c as usize].wet == DRY);
        let swim: bool = h.cells.iter().any(|c| w.cells[*c as usize].wet == SWIM);
        let has: [bool; 3] = [0, 1, 2].map(|s| pool.iter().any(|i| i.share == s && (if s == 2 { swim } else { dry || i.airy })));
        let van: [usize; 3] = h.tally.mix.vanilla;
        h.sh = Shares::of(van, h.tally.want, if h.cells.is_empty() { [false; 3] } else { has });
        h.strikes = vec![0; pool.len()];
        h.jfail = vec![0; pool.len()];
        h.shut = vec![0; pool.len()];
        h.last = vec![None; pool.len()];
        h.done = h.tally.want == 0 || h.cells.is_empty();
    }
    for s in &sights {
        if let Some(h) = w.around(*s, GUARD_REACH.0).first().map(|c| w.cells[*c as usize].room as usize) {
            halls[h].sights.push(*s);
        }
    }
    let map: &'static str = match d.placements.iter().find(|p| p.map == base) {
        Some(p) => p.map.as_str(),
        None => Box::leak(base.to_string().into_boxed_str()),
    };
    let mut joints: Joints<'static> = Joints::of(d)?;
    for p in d.placements.iter().filter(|p| p.source != ed::Source::Vanilla && p.scope == ed::Scope::Enemy) {
        if let Some(k) = d.kind(extra_kind_remap(&p.kind)) {
            joints.put(p.map.as_str(), p.age, p.pos, k.joint_count);
        }
    }
    let mut run: Run = Run { w, halls, pool, rng: Rng::from_text(&format!("{seed}|{SALT}|{}", sc.map)), joints, map, age, mv, gate, plan: Plan::default() };
    run.all();
    let mut plan: Plan = run.plan;
    for mut h in run.halls {
        let pool_n: usize = run.pool.len();
        h.tally.by_space = (0..pool_n).filter(|n| h.shut[*n] == 1).count();
        h.tally.by_joints = (0..pool_n).filter(|n| h.shut[*n] == 2).count();
        let van: [usize; 3] = h.tally.mix.vanilla;
        h.tally.mix = h.sh.mix.clone();
        h.tally.mix.vanilla = van;
        if h.tally.why.is_empty() {
            h.tally.why = if h.tally.placed >= h.tally.want {
                FULL
            } else if h.cells.is_empty() {
                NO_CELLS
            } else if h.tally.by_joints > 0 {
                NO_JOINTS
            } else if h.tally.kept_clear * 2 > h.tally.cells {
                KEPT_CLEAR
            } else {
                NO_ROOM
            };
        }
        plan.target += h.tally.want;
        for i in 0..3 {
            plan.mix.vanilla[i] += h.tally.mix.vanilla[i];
            plan.mix.want[i] += h.tally.mix.want[i];
            plan.mix.placed[i] += h.tally.mix.placed[i];
        }
        plan.rooms.push(h.tally);
    }
    plan.rooms.sort_by_key(|t| t.room);
    Ok(plan)
}

fn scene_of(rf: &mut Romfs, have: Have, map: &str) -> Res<Option<Scene>> {
    let mut sc: Option<Scene> = None;
    for f in ootrr_core::difficulty::extras::files(rf)? {
        if !f.ends_with(EXT) || !f.starts_with("Banc/") || f.starts_with(SKIP_DIR) || map_of(&f).as_deref() != Some(map) {
            continue;
        }
        let y: Byml = Byml::parse(&raw(rf, have, &f)?.0)?;
        let s: &mut Scene = sc.get_or_insert_with(|| Scene { map: map.to_string(), acts: Vec::new() });
        for a in y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]) {
            s.acts.push(a.clone());
        }
    }
    Ok(sc)
}

pub fn runs(rf: &mut Romfs, have: Have, map: &str) -> Res<bool> {
    Ok(wanted(map) && scene_of(rf, have, map)?.is_some() && ground::load(rf, map)?.is_some())
}

pub fn reshuffle(rf: &mut Romfs, have: Have, map: &str, base: &str, age: Age, seed: &str, ask: &Ask, land: &pa::Ground, mv: Option<&Mv>, gate: &Gate) -> Res<Option<Plan>> {
    if !wanted(map) {
        return Ok(None);
    }
    let Some(sc) = scene_of(rf, have, map)? else {
        return Ok(None);
    };
    let Some(g) = ground::load(rf, map)? else {
        return Ok(None);
    };
    let d: &'static ed::Data = ed::data()?;
    Ok(Some(plan_map(&sc, &g, land, d, base, age, seed, mv, ask, gate)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reshuffle_split_keeps_the_count_and_follows_the_shares() {
        assert_eq!(split(10, [70, 25, 5]), [7, 3, 0]);
        assert_eq!(split(100, [70, 25, 5]), [70, 25, 5]);
        assert_eq!(split(7, [0, 0, 0]), [7, 0, 0]);
        assert_eq!(split(0, [3, 2, 1]), [0, 0, 0]);
        assert_eq!((share_of(Class::Fly), share_of(Class::Ceiling), share_of(Class::Water), share_of(Class::Mini), share_of(Class::Any)), (1, 1, 2, 0, 0));
    }

    fn made(id: &str) -> Kind {
        kinds_from(ed::data().unwrap()).into_iter().find(|k| k.id() == id).unwrap_or_else(|| panic!("{id} is not placeable"))
    }

    #[test]
    fn feat_horde_places_every_kind_the_data_calls_placeable_and_no_other() {
        let d: &'static ed::Data = ed::data().unwrap();
        let kinds: Vec<Kind> = kinds_from(d);
        let have: BTreeSet<&str> = kinds.iter().map(|k| k.id()).collect();
        let want: BTreeSet<&str> = d.kinds.values().filter(|k| k.can_be_randomly_placed).map(|k| k.id.as_str()).collect();
        assert_eq!(have, want);
        assert_eq!(kinds.len(), want.len());
        assert!(kinds.len() <= u128::BITS as usize, "Cell::tried has one bit a kind");
        for k in &kinds {
            assert!(k.of.room().is_some(), "{} has no needs, so the horde would skip it", k.id());
        }
        for id in CALM.iter().chain(HOME_ONLY) {
            assert!(have.contains(id), "a rule names {id}, which is not placeable");
        }
        for f in OUTDOOR_FAMILIES.iter().chain(BLAST_FAMILIES) {
            assert!(kinds.iter().any(|k| k.of.family == *f), "a rule names the family {f}, which has no placeable kind");
        }
    }

    #[test]
    fn horde_reads_class_lift_group_size_and_knights_from_the_kind_data() {
        let classes: [(&str, Class); 11] = [
            ("Enemy_C_TektiteRed", Class::Any),
            ("Enemy_C_TektiteBlue", Class::Any),
            ("Enemy_Skullwalltula", Class::Any),
            ("Enemy_Wolfos", Class::Flat),
            ("Enemy_TorchSlug", Class::Gentle),
            ("Enemy_C_KnuckleSilver", Class::Mini),
            ("Enemy_C_PoeBlue", Class::Fly),
            ("Enemy_Keese", Class::Fly),
            ("Enemy_Octorok", Class::Water),
            ("Enemy_ShellBlade", Class::Water),
            ("Enemy_C_Wallmaster", Class::Ceiling),
        ];
        for (id, class) in classes {
            assert_eq!(made(id).class, class, "{id}");
        }
        assert_eq!(["Enemy_Guay", "Enemy_Keese", "Enemy_Poe"].map(|id| made(id).lift), [1.57, 3.5, 0.0]);
        assert_eq!(["Enemy_Keese", "Enemy_C_TektiteRed", "Enemy_Wolfos", "Enemy_C_PoeMeg"].map(|id| made(id).group), [4, 2, 1, 1]);
        let knights: Vec<&str> = kinds_from(ed::data().unwrap()).iter().filter(|k| knight(k.of)).map(|k| k.id()).collect();
        assert_eq!(knights, ["Enemy_C_KnuckleBlack", "Enemy_C_KnuckleSilver", "Enemy_C_KnuckleWhite"]);
        assert!(big(made("Enemy_LikeLike").of) && !big(made("Enemy_Keese").of));
        assert!(!big(made("Enemy_Octorok").of), "the gap between big enemies would keep new Octoroks out of an Octorok pool");
        assert!(lives_as(made("Enemy_C_Dodongo").of, "Enemy_Dodongo") && lives_as(made("Enemy_Guay").of, "Enemy_Guay_Fixed") && !lives_as(made("Enemy_Keese_Fire").of, "Enemy_Keese"));
    }

    #[test]
    fn horde_a_wide_kind_sees_enemies_more_than_one_bucket_away() {
        let mut w: World = World { cells: Vec::new(), grid: Map::new(), land: Map::new(), bodies: Vec::new(), held: Map::new(), widest: 0.0, zone: Vec::new(), arrivals: Vec::new(), avoid: Avoid::default(), bigs: Vec::new(), knights: 0, knight_cap: 0, shore: 0.0, child: false, dungeon: false };
        w.hold(column(Stand::Air, [0.0, 0.0, 0.0], 0.0, 8.0, 2.0, 1.5));
        for (x, hit) in [(9.0, true), (15.0, true), (16.5, false)] {
            assert_eq!(w.clash(&column(Stand::Air, [x, 0.0, 0.0], 0.0, 8.0, 2.0, 1.5)), hit, "{x}");
        }
        assert!(w.clash(&column(Stand::Floor, [8.2, 0.0, 0.0], 0.0, 0.5, 2.0, 2.0)));
    }

    #[test]
    fn horde_a_room_with_only_water_enemies_still_asks_for_ground_and_air() {
        let s: Shares = Shares::of([0, 0, 2], 18, [true, true, true]);
        assert_eq!(s.mix.want.iter().sum::<usize>(), 18);
        assert!(s.mix.want[0] >= 6 && s.mix.want[1] >= 3 && s.mix.want[2] >= 6, "{:?}", s.mix.want);
        let mut dry: Shares = Shares::of([0, 0, 2], 18, [true, true, false]);
        assert_eq!((dry.mix.want[2], dry.mix.want.iter().sum::<usize>()), (0, 18));
        dry.close(0);
        assert_eq!(dry.mix.want, [0, 18, 0]);
        assert_eq!(dry.next(), Some(1));
    }

    #[test]
    fn horde_the_deck_deals_every_kind_once_and_spreads_the_sizes_along_it() {
        let d: Vec<usize> = deck(&[vec![0, 1, 2, 3], vec![10, 11], vec![20]]);
        let mut sorted: Vec<usize> = d.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3, 10, 11, 20]);
        assert_eq!(d, vec![0, 10, 1, 20, 2, 11, 3]);
        assert_eq!((band_of(0.25, 0.45), band_of(0.5, 1.6), band_of(1.35, 2.0), band_of(1.3, 1.1)), (2, 1, 0, 0));
    }

    #[test]
    fn horde_two_enemies_share_no_space_and_stacked_ones_may_overlap_in_plan() {
        let wolf: Body = column(Stand::Floor, [0.0, 0.0, 0.0], 0.0, 1.0, 2.0, 2.0);
        let near_wolf: Body = column(Stand::Floor, [1.2, 0.0, 0.0], 0.0, 0.3, 2.0, 2.0);
        let far_wolf: Body = column(Stand::Floor, [1.4, 0.0, 0.0], 0.0, 0.3, 2.0, 2.0);
        let hung: Body = column(Stand::Roof, [0.0, 8.0, 0.0], 0.0, 0.3, 3.1, 1.5);
        let low_hung: Body = column(Stand::Roof, [0.0, 4.0, 0.0], 0.0, 0.3, 3.1, 1.5);
        let keese: Body = column(Stand::Air, [0.2, 2.0, 0.0], 0.0, 0.25, 3.95, 0.45);
        assert!(clashes(&wolf, &near_wolf) && !clashes(&wolf, &far_wolf));
        assert!(!clashes(&wolf, &hung) && clashes(&wolf, &low_hung));
        assert!(clashes(&wolf, &keese));
        let a: Body = column(Stand::Floor, [0.0, 0.0, 0.0], 0.0, 0.1, 2.0, 2.0);
        let b: Body = column(Stand::Floor, [0.4, 0.0, 0.0], 0.0, 0.1, 2.0, 2.0);
        assert!(clashes(&a, &b), "two thin kinds still keep {SPACING} apart");
    }

    #[test]
    fn bug_the_most_specific_keep_clear_rule_of_an_actor_counts() {
        for (actor, want) in [
            ("Npc_Goron_Biggoron_Adult", Some(25.0)),
            ("Npc_Dampe", Some(8.0)),
            ("Land_GreatFairyFountain_Base_A_01", Some(20.0)),
            ("Land_GreatFairyFountain_Base_A_03", Some(8.0)),
            ("Land_WaterPlaneCircle_FairyFountain_A_01", Some(12.0)),
            ("Land_LonLon_Interior_A_27", Some(6.0)),
            ("Obj_Pot_A_01", None),
        ] {
            assert_eq!(avoid_rule(actor).map(|r| r.1), want, "{actor}");
        }
    }

    #[test]
    fn feat_no_spawn_zone_excludes_horde_cells() {
        let z: Zone = crate::no_spawn::tests::zone("DeathMountainTrail", "adult", [10.0, 0.0, 0.0], [2.0, 3.0, 2.0], 0.0);
        let there: Avoid = Avoid::outside(std::slice::from_ref(&z), &[], "DeathMountainTrail_Adult", Age::Adult);
        assert_eq!(there.rule([11.0, 1.0, 1.0]), Some(NO_SPAWN));
        assert_eq!(there.rule([13.0, 1.0, 1.0]), None);
        assert_eq!(Avoid::outside(&[z], &[], "DeathMountainTrail_Child", Age::Child).rule([11.0, 1.0, 1.0]), None);
        let box_place: crate::body::Place = crate::body::Place { actor: "ForbiddenCreateDropArea".to_string(), at: [10.0, 0.0, 0.0], rotate: [0.0; 3], scale: [4.0, 6.0, 4.0] };
        let ban: Wall = Wall::of(1, &box_place, &[[-0.5; 3], [0.5; 3]]);
        let blocked: Avoid = Avoid::outside(&[], &[ban], "LostWood_Adult", Age::Adult);
        assert_eq!(blocked.rule([11.9, 2.9, 1.9]), Some(NO_SPAWN));
        assert_eq!(blocked.rule([12.1, 0.0, 0.0]), None);
    }

    #[test]
    fn feat_no_spawn_zone_keeps_a_reshuffled_map_s_enemies_out_of_it() {
        let Some(root) = std::env::var("OOTRR_ROMFS").ok().filter(|r| !r.is_empty()) else {
            println!("SKIPPED: a reshuffle needs the game files in OOTRR_ROMFS");
            return;
        };
        let home: &std::path::Path = std::path::Path::new(&root);
        let map: &str = "DeathMountainTrail_Adult";
        let mut lib: crate::library::Library = crate::library::Library::open(crate::files::Files::folder(home).unwrap(), Vec::new()).unwrap();
        let land: pa::Ground = pa::ground_of(&mut lib, &crate::names::Names::load().unwrap(), map).unwrap();
        let mut rf: Romfs = Romfs::open(home).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let gate = |_: &Kind, at: [f32; 3], floor: f32, _: Option<i32>, _: bool| -> Result<Fixed, &'static str> { Ok(Fixed { at: [at[0] + 0.4, at[1], at[2]], floor, turn: None }) };
        let goal: Vec<Foe> = ed::data().unwrap().placements.iter().filter(|p| p.map == "DeathMountainTrail" && p.age != Age::Child).map(|p| Foe { kind: p.kind.clone(), at: p.pos.map(|v| v as f32), room: None }).collect();
        let mut plan = |zones: Vec<Zone>| -> Plan {
            let ask: Ask = Ask { goal: goal.clone(), others: Vec::new(), times: 10, most: None, zones };
            reshuffle(&mut rf, &none, map, "DeathMountainTrail", Age::Adult, "no-spawn", &ask, &land, None, &gate).unwrap().unwrap()
        };
        let free: Plan = plan(Vec::new());
        let at: [f64; 3] = free.spots[0].at.map(f64::from);
        let z: Zone = crate::no_spawn::tests::zone("DeathMountainTrail", "adult", at, [30.0, 30.0, 30.0], 0.4);
        let inside = |p: &Plan| p.spots.iter().filter(|s| z.contains(s.at.map(f64::from))).count();
        let kept: Plan = plan(vec![z.clone()]);
        assert!(inside(&free) > 0 && !kept.spots.is_empty());
        assert_eq!(inside(&kept), 0);
        let thin: Zone = crate::no_spawn::tests::zone("DeathMountainTrail", "adult", at, [0.2, 30.0, 0.2], 0.0);
        assert!(plan(vec![thin]).refused.contains_key(NO_SPAWN), "a place that settles into a zone from a cell outside it is refused too");
    }

    #[test]
    fn horde_a_kind_stands_where_its_anchors_let_it() {
        let air: [Anchor; 1] = [Anchor::Air];
        let floor: [Anchor; 1] = [Anchor::Floor];
        let blue: [Anchor; 2] = [Anchor::Floor, Anchor::WaterSurface];
        let blade: [Anchor; 2] = [Anchor::Underwater, Anchor::Floor];
        assert_eq!(stand_on(&air, Class::Fly, SWIM, true), Some((Stand::Air, true)));
        assert_eq!(stand_on(&air, Class::Fly, SHALLOW, true), Some((Stand::Air, true)));
        assert_eq!(stand_on(&air, Class::Fly, DRY, true), Some((Stand::Air, false)));
        assert_eq!(stand_on(&floor, Class::Flat, SWIM, false), None);
        assert_eq!(stand_on(&floor, Class::Flat, SHALLOW, false), None);
        assert_eq!(stand_on(&blue, Class::Any, SWIM, true), Some((Stand::Surface, true)));
        assert_eq!(stand_on(&blue, Class::Any, DRY, true), Some((Stand::Floor, false)));
        assert_eq!(stand_on(&blade, Class::Water, SWIM, true), None);
        assert_eq!(stand_on(&blade, Class::Water, SWIM, false), Some((Stand::Under, true)));
        assert_eq!(stand_on(&blade, Class::Water, DRY, false), None);
        assert_eq!(stand_on(&[Anchor::WaterSurface], Class::Water, DRY, false), None);
        assert_eq!(stand_on(&[Anchor::Ceiling], Class::Ceiling, DRY, false), Some((Stand::Roof, false)));
        assert_eq!(stand_on(&[Anchor::Wall], Class::Any, DRY, false), Some((Stand::Wall, false)));
    }
}
