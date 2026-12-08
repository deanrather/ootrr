use std::collections::BTreeMap;
use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{vec3, yaw_of};
use crate::difficulty::enemy_data as ed;
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::swap_any::{self, Site};
use crate::difficulty::swap_ceiling;
use crate::difficulty::swap_rules::{self, Spots};
use crate::difficulty::swap_skull as sk;
use crate::difficulty::extras::{files, gyaml, own_body, pos, raw, room, tally, tied, EXT, KEYS, OWN, ROOM, SKIP_DIR};
use crate::difficulty::horde::{self, lift_of, Class, Kind};
use crate::difficulty::swap_fit as sf;
use crate::difficulty::swap_mix::{self as mx, Deal, Mix};
use crate::difficulty::swap_refs as sr;
use crate::difficulty::swap_why::{self as wy, Why as W};
use crate::difficulty::swap_wide::Wide as Wd;
use crate::error::{Error, Res};
use crate::placement::hash_of;
use crate::qol::Have;
use crate::rng::Rng;
use crate::romfs::Romfs;
use crate::settings::Value;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const SALT: &str = "enemy-randomizer";
pub const SCENES: &str = "Banc/";
pub const CHILD_SUFFIX: &str = "_Child";
pub const CHILD_MAPS: &[&str] = &["InsideTheDekuTree", "DodongoCavern", "InsideJabuJabuBelly", "BottomOfTheWell", "SpiritTemple"];
pub const HARD: &[&str] = &["Enemy_Amos", "Enemy_Wallmaster", "Enemy_Octorok", "Enemy_Freezard", "Enemy_Beamos", "Enemy_ShellBlade", "Enemy_Spike", "Enemy_Anubis"];
pub const KEEP: &[(&str, &str)] = &[
    ("DodongoCavern", "Enemy_Lizalfos"),
    ("SacredForestMeadow", "Enemy_Wolfos"),
    ("ForestTemple", "Enemy_Stalfos"),
    ("ShadowTemple", "Enemy_Stalfos"),
    ("ShadowTemple", "Enemy_Gibdo"),
    ("WaterTemple", "Enemy_ShellBlade"),
    ("WaterTemple", "Enemy_Spike"),
    ("SpiritTemple", "Enemy_MiddleBoss_IronKnuckle"),
    ("LostWood", "Enemy_SkullKid"),
    ("IceCavern", "Enemy_Dodongo"),
];
pub const FIXED: &[&str] = &["Enemy_Skullwalltula", "Enemy_Tektite_Blue", "Enemy_Amos"];
pub const EXTRA_KEYS: &[&str] = &["Presence", "IsPhysicsStable"];
pub const MOUNT_FLAT: f32 = 0.5;
pub const CEILING_DROP: f32 = 1.5;
pub const WALL_OUT: f32 = 1.5;
pub const COUNTER: &str = "Obj_EnemyCounter";
pub const COUNTED_REACH: f32 = 30.0;
pub const BOSS: &str = "Enemy_DungeonBoss";
pub const MINIBOSS: &str = "Enemy_MiddleBoss";
pub const NOT_READY: &[(&str, &str)] = &[
    ("Enemy_MiddleBoss_Lizalfos", "crashes the game without its Scaffold anchors: its AI looks for the nearest one with no check that any is linked; a copy needs Scaffold anchors written and linked with it"),
    ("Enemy_MiddleBoss_Poe_Meg", "whether her fight starts away from the Forest Temple scene her placement links to is not traced"),
    ("Enemy_MiddleBoss_BigOcto", "its only placement waits for an event to appear and turns Jabu-Jabu's room; a copy needs its own way to appear"),
    ("Enemy_MiddleBoss_GerudoThief", "its death waits on a cutscene signal; the Gerudo fighter copy is used instead"),
    ("Enemy_MiddleBoss_IronKnuckle_Nabooru", "needs its rail and chair links, and her death starts the story scene SageOfSpirit_MiddleBossEnd"),
    ("Enemy_MiddleBoss_FlareDancer", "jumps toward its linked anchor AvoidTargetAnchor with no check that it is linked; a copy needs that anchor placed in its room"),
    ("Enemy_MiddleBoss_DarkLink_", "a part that only appears with Dark Link"),
];

pub fn not_ready(g: &str) -> Option<&'static str> {
    NOT_READY.iter().find(|n| g.starts_with(n.0)).map(|n| n.1)
}

pub const BOSS_REACH: f32 = 40.0;
pub const MINIBOSS_REACH: f32 = 25.0;
pub const SHARE: u64 = 80;
pub const ALL_SHARE: u64 = 100;
pub const CELL: f32 = 40.0;
pub const SPREAD: u32 = 12;
pub const GUAY: &str = "Enemy_Guay_Fixed";
pub const BABY: &str = "Enemy_BabyDodongo";
pub const SOURCES: &[&str] = &["Enemy_Dekubaba"];
pub const ALL_SOURCES: &[&str] = &["Enemy_Dekubaba", "Enemy_Dekubaba_Withered"];
pub const SOURCE_MAPS: &[&str] = &["InsideTheDekuTree", "ForestTemple", "KokiriForest"];
pub const UNDERWATER: (&str, i32, &[&str]) = ("WaterTemple", 2, &["Enemy_ShellBlade", "Enemy_Spike"]);
pub const NO_TARGET: &[&str] = &["Enemy_Bubble_Red"];
pub const SWAP_ONLY: &[&str] = &[
    "Market_Child",
    "HyruleCastle",
    "GerudoFortress_Adult",
    "ZoraDomain_Child",
    "ZoraDomain_Adult",
    "ZoraDomain_Adult_Alternative",
    "GoronCity_Child",
    "GoronCity_Adult",
    "CrumblingGanonCastle",
    "GerudoTrainingGround",
    "HountedWasteland_Child",
    "KokiriForest_Child",
    "KakarikoVillage_Child",
    "KakarikoVillage_Adult",
    "KakarikoVillage_Adult_Alternative",
];
pub const TIMED: &[(&str, Option<&[i32]>)] = &[("GerudoTrainingGround", Some(&[1, 3, 5, 7])), ("CrumblingGanonCastle", None)];
pub const TIMED_NOT: &[&str] = &["Enemy_Bari", "Enemy_Lizalfos", "Enemy_DarkLink_Roam", "Enemy_IronKnuckle_Black_Awake", "Enemy_IronKnuckle_Silver_Awake", "Enemy_IronKnuckle_White_Awake", "Enemy_Gerudo_Fighter", "Enemy_Dinolfos", "Enemy_Moblin", "Enemy_Moblin_Club"];
pub const PLACE_KEYS:&[&str] = &["BottomOfTheWell", "CustomPerceptionRange", "SpJumpOut", "ApperMinHeightLimit", "Territory"];
pub const NOTE: &str = "Enemy randomizer: about four in five ordinary enemies that the enemy data lets change and that no door, counter, group, link or event is tied to become another kind from anywhere in the game that moves on the same kind of ground (walkers on flat ground, walkers on slopes, hoppers, fliers, ceiling enemies; Octoroks and Leevers that need sand keep their kind, and a walker can become a Leever that needs no sand), spread so a room gets a mix. Fire Keese only appear where the game already has them, ceiling enemies only indoors and Guays only outdoors. Deku Babas keep their kind everywhere: the logic counts on them for Deku Sticks and Nuts. Child areas and rooms with an enemy counter only get kinds the Kokiri Sword alone can beat (a Deku Stick breaks after one hit, so sticks are not counted on). Blue Tektites and Armos statues keep their kind. On child maps, outside counted and locked rooms, a wall Skulltula can become a Keese on the same wall and a hanging Skulltula a Wallmaster, and adult maps keep both. Bosses, minibosses, Gold Skulltulas, boss and miniboss rooms, Dodongo's Cavern's Dodongos and the enemies the game uses to open a way are left alone. The same seed gives the same enemies. Experimental, untested in the game.";
pub const ALL_NOTE: &str = "Enemy randomizer (all kinds): as Any kind, with logic, but no enemy that the enemy data lets change is left as it was by chance. Enemies that the map only lists to load or unload together, or that a room group holds without waiting for them to die, can change too and keep their drops. A hanging Skulltula can also become a flier at about its own height, or a walker on the floor right below it when that floor is close enough and not near where Link arrives. Experimental, not yet played in the game.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Off,
    Ground,
    Any,
    Logic,
    All,
}

impl Mode {
    pub fn from_setting(v: &str) -> Mode {
        match v {
            "ground" => Mode::Ground,
            "any" => Mode::Any,
            "logic" => Mode::Logic,
            "all" => Mode::All,
            x if crate::difficulty::swap_mix::of(x).is_some() => Mode::All,
            _ => Mode::Off,
        }
    }

    pub fn any_kind(self) -> bool {
        matches!(self, Mode::Any | Mode::Logic | Mode::All)
    }

    pub fn gated(self) -> bool {
        matches!(self, Mode::Logic | Mode::All)
    }

    pub fn share(self) -> u64 {
        if self == Mode::All { ALL_SHARE } else { SHARE }
    }

    pub fn on(self) -> bool {
        self != Mode::Off
    }
}

pub fn legacy(k: &str, x: Value) -> Value {
    match x {
        Value::Bool(b) if k == super::RANDOMIZER => Value::s(if b { "ground" } else { "off" }),
        x => x,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Blade,
    More,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub map: String,
    pub file: String,
    pub hash: u64,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default)]
pub struct Guard {
    pub dungeon: bool,
    pub child: bool,
    pub banned: Set<i32>,
    pub counted: Set<i32>,
    pub counters: Vec<[f32; 3]>,
    pub bosses: Vec<([f32; 3], f32)>,
    pub blastable: bool,
    pub rising: bool,
    pub local: Set<String>,
    pub spots: Spots,
    pub timed: Vec<i32>,
    pub timed_map: bool,
    pub arrivals: Vec<[f32; 3]>,
    pub every: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Pool {
    pub here: BTreeMap<&'static str, Vec<(String, Node)>>,
    pub all: BTreeMap<&'static str, Vec<(String, Node)>>,
}

impl Pool {
    pub fn shape(&self, g: &str) -> Option<&Vec<(String, Node)>> {
        self.here.get(g).or_else(|| self.all.get(g)).or_else(|| (g == sk::CEILING).then_some(sk::bare()))
    }

    pub fn kinds(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = self.all.keys().chain(self.here.keys()).copied().collect();
        v.sort();
        v.dedup();
        v
    }
}

pub fn beat(g: &str) -> Beat {
    if HARD.contains(&g) { Beat::More } else { Beat::Blade }
}

pub fn sourced(g: &str) -> Result<&'static Kind, W> {
    if g == swap_rules::GATE.gyaml {
        return Ok(&swap_rules::GATE);
    }
    let k: &'static Kind = horde::kind(g).ok_or_else(|| wy::kind(g))?;
    if k.class == Class::Mini {
        return Err(W::Mini);
    }
    if FIXED.contains(&k.gyaml) {
        return Err(W::Fixed);
    }
    Ok(k)
}

pub fn class(g: &str) -> Option<&'static Kind> {
    sourced(g).ok()
}

pub fn source(g: &str) -> Result<&'static Kind, W> {
    sourced(g).or_else(|w| sk::wall(g).ok_or(w))
}

pub fn child(map: &str) -> bool {
    map.ends_with(CHILD_SUFFIX) || CHILD_MAPS.contains(&map)
}

pub fn kept(map: &str, g: &str) -> bool {
    let blaster: bool = horde::NO_BLASTERS.iter().any(|m| map.starts_with(m)) && horde::BLASTERS.contains(&g);
    blaster || KEEP.iter().any(|(m, k)| map.starts_with(m) && g.starts_with(k))
}

pub const ALL_LIFTED: &[(&str, &str)] = &[("ForestTemple", "Enemy_Stalfos"), ("ShadowTemple", "Enemy_Stalfos")];

pub fn kept_in(map: &str, g: &str, all: bool) -> bool {
    kept(map, g) && !(all && ALL_LIFTED.iter().any(|(m, k)| map.starts_with(m) && g.starts_with(k)))
}

pub const EVERY_LIFTED: &[(&str, &str)] = &[("DodongoCavern", "Enemy_Lizalfos"), ("SacredForestMeadow", "Enemy_Wolfos"), ("ShadowTemple", "Enemy_Gibdo"), ("WaterTemple", "Enemy_ShellBlade"), ("WaterTemple", "Enemy_Spike"), ("LostWood", "Enemy_SkullKid")];

pub fn keep(h: u64) -> Option<&'static str> {
    ed::data().ok()?.keep(h)
}

pub fn kept_every(map: &str, g: &str, h: u64) -> bool {
    keep(h).is_some() || (kept_in(map, g, true) && !EVERY_LIFTED.iter().any(|(m, k)| map.starts_with(m) && g.starts_with(k)))
}

pub fn kept_at(map: &str, a: &Node, g: &str, every: bool) -> bool {
    let wet: bool = map.starts_with(UNDERWATER.0) && UNDERWATER.2.iter().any(|k| g.starts_with(k));
    let blaster: bool = horde::NO_BLASTERS.iter().any(|m| map.starts_with(m)) && horde::BLASTERS.contains(&g);
    if wet {
        room(a) == Some(UNDERWATER.1)
    } else if every {
        !blaster && kept_every(map, g, hash_of(a).unwrap_or(0))
    } else {
        !blaster && kept_in(map, g, true)
    }
}

pub fn kept_target(map: &str, g: &str, every: bool) -> bool {
    if every { kept_every(map, g, 0) } else { kept(map, g) }
}

pub fn extra(a: &Node) -> Option<W> {
    let Node::Map(m) = a else {
        return Some(W::NoHash);
    };
    (!m.iter().all(|e| KEYS.contains(&e.0.as_str()) || EXTRA_KEYS.contains(&e.0.as_str()))).then_some(W::ExtraKey)
}

pub fn unfree(a: &Node, seen: &Map<u64, u32>) -> Option<W> {
    unfree_by(a, seen, &extra)
}

pub fn unfree_by(a: &Node, seen: &Map<u64, u32>, keys: &dyn Fn(&Node) -> Option<W>) -> Option<W> {
    let Some(h) = hash_of(a) else {
        return Some(W::NoHash);
    };
    if let Some(w) = keys(a) {
        Some(w)
    } else if !own_body(a, h) {
        Some(W::Phive)
    } else if tied(a) {
        Some(W::Tied)
    } else if seen.get(&h) != Some(&OWN) {
        Some(W::Referenced)
    } else if pos(a).is_none() {
        Some(W::NoPos)
    } else {
        None
    }
}

pub fn free(a: &Node, seen: &Map<u64, u32>) -> bool {
    unfree(a, seen).is_none()
}

pub fn unfree_in(a: &Node, seen: &Map<u64, u32>, held: Option<&Map<u64, W>>) -> Option<W> {
    let Some(why) = held else {
        return unfree(a, seen);
    };
    let b: Node = sr::undropped(a);
    if let Some(h) = hash_of(a).filter(|h| why.get(h) == Some(&W::Tested)) {
        return if !own_body(&b, h) {
            Some(W::Phive)
        } else if pos(&b).is_none() {
            Some(W::NoPos)
        } else {
            None
        };
    }
    match unfree_by(&b, seen, &|x: &Node| sr::extra_why(x, why)) {
        Some(W::Tied) => Some(sr::tied_why(&b)),
        Some(W::Referenced) => Some(hash_of(a).and_then(|h| why.get(&h).copied()).unwrap_or(W::Referenced)),
        w => w,
    }
}

pub fn why_kept(map: &str, a: &Node, n: &str, vanilla: &Set<u64>, g: &Guard, seen: &Map<u64, u32>, held: Option<&Map<u64, W>>) -> Option<W> {
    if hash_of(a).is_none_or(|h| !vanilla.contains(&h)) {
        return Some(W::Added);
    }
    if hash_of(a).and_then(keep).is_some() {
        return Some(W::Keep);
    }
    if let Some(w) = unfree_in(a, seen, held) {
        return Some(w);
    }
    let all: bool = held.is_some();
    if (if all { kept_at(map, a, n, g.every) } else { kept(map, n) }) && n != BABY {
        Some(W::Kept)
    } else if if all { g.boss_room(a) } else { g.barred(a) } {
        Some(W::NearBoss)
    } else if if all { ALL_SOURCES.contains(&n) && SOURCE_MAPS.iter().any(|m| map.starts_with(m)) } else { SOURCES.contains(&n) } {
        Some(W::Source)
    } else {
        None
    }
}

pub fn shape(a: &Node) -> Option<Vec<(String, Node)>> {
    let Node::Map(m) = a else {
        return None;
    };
    if !m.iter().all(|e| horde::TEMPLATE_KEYS.contains(&e.0.as_str())) {
        return None;
    }
    match a.get("Dynamic") {
        None => Some(Vec::new()),
        Some(Node::Map(d)) => Some(d.iter().filter(|e| !horde::DROP_KEYS.iter().any(|x| e.0.contains(x))).cloned().collect()),
        Some(_) => None,
    }
}

pub fn donors(acts: &[Node], seen: &Map<u64, u32>) -> BTreeMap<&'static str, Vec<(String, Node)>> {
    donors_with(acts, seen, &|g: &str| class(g).map(|k| k.gyaml))
}

pub fn donors_with(acts: &[Node], seen: &Map<u64, u32>, pick: &dyn Fn(&str) -> Option<&'static str>) -> BTreeMap<&'static str, Vec<(String, Node)>> {
    let mut best: BTreeMap<&'static str, ((u8, usize), Vec<(String, Node)>)> = BTreeMap::new();
    for a in acts {
        let Some(k) = pick(gyaml(a)) else {
            continue;
        };
        let Some(s) = shape(a) else {
            continue;
        };
        let rank: (u8, usize) = (if free(a, seen) { 0 } else { 1 }, s.len());
        if best.get(k).is_none_or(|b| rank < b.0) {
            best.insert(k, (rank, s));
        }
    }
    best.into_iter().map(|(k, v)| (k, v.1)).collect()
}

pub fn fits(map: &str, o: &Kind, g: &Guard) -> bool {
    fits_in(map, o, g, g.dungeon)
}

pub fn fits_in(map: &str, o: &Kind, g: &Guard, roofed: bool) -> bool {
    let home: bool = g.local.contains(o.gyaml);
    let blaster: bool = horde::BLASTERS.contains(&o.gyaml) && g.blastable && (!home || horde::NO_BLASTERS.iter().any(|m| map.starts_with(m)));
    let away: bool = (horde::HOME_ONLY.contains(&o.gyaml) && !home) || (o.gyaml == GUAY && g.dungeon) || (o.class == Class::Ceiling && !roofed);
    !blaster && !away && !(g.rising && o.class != Class::Fly && !home)
}

pub fn loose(pool: BTreeMap<&'static str, Vec<(String, Node)>>) -> BTreeMap<&'static str, Vec<(String, Node)>> {
    pool.into_iter().map(|(k, s)| (k, s.into_iter().filter(|e| !PLACE_KEYS.iter().any(|x| e.0.contains(x))).collect())).collect()
}

pub fn options(map: &str, a: &Node, k: &Kind, pool: &Pool, g: &Guard) -> Vec<&'static Kind> {
    let blade: bool = g.blade(a);
    pool.kinds().into_iter().filter_map(class).filter(|o| !NO_TARGET.contains(&o.gyaml) && o.class == k.class && o.gyaml != k.gyaml && !kept(map, o.gyaml) && !sk::refused(a, g, k.gyaml, o.gyaml) && fits(map, o, g) && (!horde::percher(o.gyaml) || horde::percher(k.gyaml)) && (!blade || sk::beaten(g, a, k.gyaml, o.gyaml))).collect()
}

pub fn spot(a: &Node, dungeon: bool) -> i64 {
    match (room(a), pos(a)) {
        (Some(r), _) if dungeon => r as i64,
        (_, Some(p)) => horde::OUTDOOR + (((p[0] / CELL).floor() as i64) << 16) + (p[2] / CELL).floor() as i64,
        _ => -1,
    }
}

pub fn mix(acts: &[Node], dungeon: bool) -> Map<i64, Map<String, u32>> {
    let mut m: Map<i64, Map<String, u32>> = Map::new();
    for a in acts.iter().filter(|a| horde::fighting(gyaml(a))) {
        *m.entry(spot(a, dungeon)).or_default().entry(gyaml(a).to_string()).or_insert(0) += 1;
    }
    m
}

pub fn spread(opts: &[&'static Kind], here: Option<&Map<String, u32>>, rng: &mut Rng) -> &'static Kind {
    let w: Vec<u32> = opts.iter().map(|o| (SPREAD / (1 + 2 * here.and_then(|h| h.get(o.gyaml)).copied().unwrap_or(0))).max(1)).collect();
    let mut t: u64 = rng.below(w.iter().map(|x| *x as u64).sum());
    for (o, x) in opts.iter().zip(w.iter()) {
        if t < *x as u64 {
            return o;
        }
        t -= *x as u64;
    }
    opts[opts.len() - 1]
}

pub fn drawn(opts: &[&'static Kind], h: u64, here: Option<&Map<String, u32>>, rng: &mut Rng, deal: &mut Deal) -> Option<&'static Kind> {
    if deal.mix == Mix::PureRandom {
        return (!opts.is_empty()).then(|| spread(opts, here, rng));
    }
    let names: Vec<&str> = opts.iter().map(|o| o.gyaml).collect();
    deal.pick(&names, h, rng).map(|i| opts[i])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Wall,
    Ceiling,
    Open,
}

pub fn up_of(r: [f32; 3]) -> [f32; 3] {
    let (sx, cx): (f32, f32) = r[0].sin_cos();
    let (sy, cy): (f32, f32) = r[1].sin_cos();
    let (sz, cz): (f32, f32) = r[2].sin_cos();
    [sx * sy * cz - cx * sz, sx * sy * sz + cx * cz, sx * cy]
}

pub fn perch(a: &Node, from: &Kind, to: &Kind) -> Option<(Mount, f32)> {
    if !(horde::percher(from.gyaml) || from.gyaml == sk::WALL) || horde::percher(to.gyaml) {
        return None;
    }
    let r: [f32; 3] = vec3(a, "Rotate")?;
    let u: [f32; 3] = up_of(r);
    let yaw: f32 = yaw_of(r).unwrap_or(0.0);
    Some(if u[1] < -MOUNT_FLAT {
        let (sx, cx): (f32, f32) = r[0].sin_cos();
        let (sy, cy): (f32, f32) = r[1].sin_cos();
        let (sz, cz): (f32, f32) = r[2].sin_cos();
        (Mount::Ceiling, (cx * sy * cz + sx * sz).atan2(cx * cy))
    } else if u[1] > MOUNT_FLAT {
        (Mount::Open, yaw)
    } else {
        (Mount::Wall, u[0].atan2(u[2]))
    })
}

pub fn swapped(a: &Node, from: &Kind, to: &Kind, shape: &[(String, Node)], dungeon: bool) -> Node {
    let mut n: Node = a.clone();
    n.set("Gyaml", Node::Str(crate::difficulty::tektites::worn(to.gyaml).to_string()));
    let mut d: Vec<(String, Node)> = shape.iter().filter(|e| e.0 != ROOM).cloned().collect();
    if let Some(r) = room(a) {
        d.push((ROOM.to_string(), Node::I32(r)));
        d.sort_by(|x, y| x.0.cmp(&y.0));
    }
    if d.is_empty() {
        n.remove("Dynamic");
    } else {
        n.set("Dynamic", Node::Map(d));
    }
    let mount: Option<(Mount, f32)> = perch(a, from, to);
    if let Some((_, yaw)) = mount {
        n.set("Rotate", Node::Arr(vec![Node::F32(0.0), Node::F32(yaw), Node::F32(0.0)]));
    }
    let up: f32 = match mount {
        Some((Mount::Ceiling, _)) => -lift_of(to, dungeon).max(CEILING_DROP),
        Some(_) => 0.0,
        None => lift_of(to, dungeon) - lift_of(from, dungeon),
    };
    let out: [f32; 2] = match mount {
        Some((Mount::Wall, yaw)) => wall_out(yaw),
        _ => [0.0, 0.0],
    };
    if let Some(p) = pos(a)
        && (up != 0.0 || out != [0.0, 0.0])
    {
        n.set("Translate", Node::Arr(vec![Node::F32(p[0] + out[0]), Node::F32(p[1] + up), Node::F32(p[2] + out[1])]));
    }
    n
}

pub fn wall_out(yaw: f32) -> [f32; 2] {
    [yaw.sin() * WALL_OUT, yaw.cos() * WALL_OUT]
}

pub fn place(a: &Node, n: &mut Node, y: Option<f32>, pushed: bool) {
    let (Some(p), Some(q)) = (pos(a), pos(n)) else {
        return;
    };
    let (x, z): (f32, f32) = if pushed { (q[0], q[2]) } else { (p[0], p[2]) };
    let h: f32 = y.unwrap_or(q[1]);
    if [x, h, z] != q {
        n.set("Translate", Node::Arr(vec![Node::F32(x), Node::F32(h), Node::F32(z)]));
    }
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

pub fn guard(map: &str, acts: &[Node], seen: &Map<u64, u32>) -> Guard {
    let mut g: Guard = Guard { child: child(map), rising: horde::RISING_WATER.contains(&map), blastable: horde::NO_BLASTERS.iter().any(|m| map.starts_with(m)), spots: Spots::of(acts), ..Guard::default() };
    let t: Option<Option<&[i32]>> = TIMED.iter().find(|x| x.0 == map).map(|x| x.1);
    g.timed_map = t == Some(None);
    g.timed = t.flatten().unwrap_or(&[]).to_vec();
    for a in acts {
        let n: &str = gyaml(a);
        let r: Option<i32> = room(a);
        g.dungeon |= r.is_some();
        g.blastable |= horde::BLASTABLE.iter().any(|b| n.contains(b));
        if class(n).is_some() || horde::kind(n).is_some() {
            g.local.insert(n.to_string());
        }
        let Some(p) = pos(a) else {
            continue;
        };
        if let Some(at) = swap_any::arrival(a) {
            g.arrivals.push(at);
        }
        if n.starts_with(BOSS) || n.starts_with(MINIBOSS) {
            if let Some(r) = r {
                g.banned.insert(r);
            }
            g.bosses.push((p, if n.starts_with(BOSS) { BOSS_REACH } else { MINIBOSS_REACH }));
        }
        let held: bool = horde::fighting(n) && hash_of(a).is_some_and(|h| seen.get(&h) != Some(&OWN));
        if n.starts_with(COUNTER) || held {
            if let Some(r) = r {
                g.counted.insert(r);
            }
            g.counters.push(p);
        }
    }
    if !g.dungeon {
        g.spots.zones = swap_rules::zones(acts);
    }
    g
}

impl Guard {
    pub fn barred(&self, a: &Node) -> bool {
        let Some(p) = pos(a) else {
            return true;
        };
        room(a).is_some_and(|r| self.banned.contains(&r)) || self.bosses.iter().any(|(b, d)| flat(*b, p) < *d)
    }

    pub fn boss_room(&self, a: &Node) -> bool {
        match room(a) {
            Some(r) if self.dungeon => self.banned.contains(&r),
            _ => self.barred(a),
        }
    }

    pub fn timed(&self, a: &Node) -> bool {
        self.timed_map || room(a).is_some_and(|r| self.timed.contains(&r))
    }

    pub fn blade(&self, a: &Node) -> bool {
        if self.child || self.timed(a) {
            return true;
        }
        match (room(a), pos(a)) {
            (Some(r), _) if self.dungeon => self.counted.contains(&r),
            (_, Some(p)) => self.counters.iter().any(|c| flat(*c, p) < COUNTED_REACH),
            _ => true,
        }
    }
}

pub fn choices(map: &str, a: &Node, k: &Kind, pool: &Pool, g: &Guard) -> Vec<&'static Kind> {
    let mut opts: Vec<&'static Kind> = if gyaml(a) == sk::WALL { sk::wall_options(map, a, pool, g) } else { options(map, a, k, pool, g).into_iter().filter(|o| swap_rules::allowed(g, a, o.gyaml)).collect() };
    if let Some(c) = sk::ceiling(map, a, g, &opts) {
        opts.push(c);
    }
    opts
}

#[allow(clippy::too_many_arguments)]
pub fn swap_list(map: &str, list: &mut [Node], vanilla: &Set<u64>, pool: &Pool, g: &Guard, seen: &Map<u64, u32>, mixed: &mut Map<i64, Map<String, u32>>, share: u64, rng: &mut Rng, deal: &mut Deal) -> Vec<(u64, String, String)> {
    let mut out: Vec<(u64, String, String)> = Vec::new();
    for a in list.iter_mut() {
        let Some(h) = hash_of(a) else {
            continue;
        };
        let n: String = gyaml(a).to_string();
        let Ok(k) = source(&n) else {
            continue;
        };
        if why_kept(map, a, &n, vanilla, g, seen, None).is_some() {
            continue;
        }
        let on_wall: bool = n == sk::WALL;
        let mut opts: Vec<&'static Kind> = choices(map, a, k, pool, g);
        opts.retain(|o| deal.bagged(o.gyaml));
        if opts.is_empty() || (deal.mix != Mix::Shuffle && rng.below(100) >= share) {
            continue;
        }
        let key: i64 = spot(a, g.dungeon);
        let Some(to) = drawn(&opts, h, mixed.get(&key), rng, deal) else {
            continue;
        };
        let Some(s) = pool.shape(to.gyaml) else {
            continue;
        };
        let here: &mut Map<String, u32> = mixed.entry(key).or_default();
        if let Some(c) = here.get_mut(&n) {
            *c = c.saturating_sub(1);
        }
        *here.entry(to.gyaml.to_string()).or_insert(0) += 1;
        let mut new: Node = if on_wall { sk::onto_wall(a, k, to, s, g.dungeon) } else { swapped(a, k, to, s, g.dungeon) };
        place(a, &mut new, None, false);
        *a = new;
        out.push((h, n, to.gyaml.to_string()));
    }
    out
}

pub fn made(rf: &mut Romfs, have: Have, seed: &str) -> Res<Vec<(Out, Vec<Swap>)>> {
    made_with(rf, have, seed, SHARE)
}

pub fn made_with(rf: &mut Romfs, have: Have, seed: &str, share: u64) -> Res<Vec<(Out, Vec<Swap>)>> {
    made_as(rf, have, seed, share, Mode::Ground)
}

pub fn need_floor(rf: &Romfs, mode: Mode) -> Res<()> {
    if mode.any_kind() && !ground::DIRS.iter().map(|d| rf.has_dir(d)).collect::<Res<Vec<bool>>>()?.iter().all(|b| *b) {
        return Err(Error::Msg(format!("the enemy randomizer's Any kind needs the navmesh files: {} is missing from the game files", ground::DIRS.join(" or "))));
    }
    Ok(())
}

pub struct Scan {
    pub seen: Map<u64, u32>,
    pub by: BTreeMap<String, Vec<String>>,
    pub vans: BTreeMap<String, Vec<Node>>,
    pub all: BTreeMap<&'static str, Vec<(String, Node)>>,
    pub wide: bool,
    pub held: Option<Map<u64, W>>,
    pub fit: Option<sf::Table>,
    pub owned: BTreeMap<String, Set<u64>>,
    pub links: Map<u64, Vec<String>>,
}

pub struct Local {
    pub vanilla: Set<u64>,
    pub pool: Pool,
    pub guard: Guard,
}

pub fn pick(wide: bool) -> impl Fn(&str) -> Option<&'static str> {
    move |g: &str| -> Option<&'static str> { swap_any::target(g, wide).map(|k| k.gyaml) }
}

pub fn pick_all(g: &str) -> Option<&'static str> {
    sf::target(g).ok().map(|k| k.gyaml)
}

impl Scan {
    pub fn site<'a>(&'a self, map: &str, van: &[Node], floor: Option<&'a Ground>) -> Site<'a> {
        let mut s: Site = swap_any::site_with(van, floor, self.owned.get(map).unwrap_or(&Set::new()));
        s.fit = self.fit.as_ref();
        s
    }

    pub fn local(&self, map: &str) -> Local {
        let van: &[Node] = self.vans.get(map).map(|v| v.as_slice()).unwrap_or(&[]);
        let vanilla: Set<u64> = van.iter().filter_map(hash_of).collect();
        let here: BTreeMap<&'static str, Vec<(String, Node)>> = if self.fit.is_some() { donors_with(van, &self.seen, &pick_all) } else { donors_with(van, &self.seen, &pick(self.wide)) };
        let pool: Pool = Pool { here, all: self.all.clone() };
        Local { vanilla, pool, guard: guard(map, van, &self.seen) }
    }
}

pub fn scan(rf: &mut Romfs, have: Have, mode: Mode) -> Res<Scan> {
    let mut seen: Map<u64, u32> = Map::new();
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut vans: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    let mut refs: sr::Refs = sr::Refs::default();
    let mut groups: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    for f in files(rf)? {
        let y: Byml = Byml::parse(&raw(rf, have, &f)?.0)?;
        tally(&y.root, &mut seen);
        if mode == Mode::All {
            refs.add(&y.root);
        }
        if !f.ends_with(EXT) || !f.starts_with(SCENES) || f.starts_with(SKIP_DIR) {
            continue;
        }
        let Some(m) = horde::map_of(&f).filter(|m| !horde::SKIP_PREFIX.iter().any(|p| m.starts_with(p))) else {
            continue;
        };
        let v: Byml = rf.read_byml(&f)?;
        if mode == Mode::All {
            groups.entry(m.clone()).or_default().extend(v.root.get("AiGroups").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
        }
        vans.entry(m.clone()).or_default().extend(v.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
        if wy::map_as(&m, mode == Mode::All).is_none() {
            by.entry(m).or_default().push(f);
        }
    }
    let every: Vec<Node> = vans.values().flatten().cloned().collect();
    let wide: bool = mode.gated();
    let mut all: BTreeMap<&'static str, Vec<(String, Node)>> = if mode == Mode::All { loose(donors_with(&every, &seen, &pick_all)) } else { loose(donors_with(&every, &seen, &pick(wide))) };
    swap_rules::add_gate(&mut all);
    if mode != Mode::All {
        return Ok(Scan { seen, by, vans, all, wide, held: None, fit: None, owned: BTreeMap::new(), links: Map::new() });
    }
    let (seen, why): (Map<u64, u32>, Map<u64, W>) = sr::held(&seen, &refs, &sr::waited(&crate::difficulty::gate_data::catalog()?));
    let owned: BTreeMap<String, Set<u64>> = groups.iter().map(|(m, g)| (m.clone(), crate::difficulty::gate_scan::counter_doors(vans.get(m).map(|v| v.as_slice()).unwrap_or(&[]), g))).collect();
    Ok(Scan { seen, by, vans, all, wide, held: Some(why), fit: Some(sf::table()?), owned, links: refs.links })
}

pub fn made_as(rf: &mut Romfs, have: Have, seed: &str, share: u64, mode: Mode) -> Res<Vec<(Out, Vec<Swap>)>> {
    made_mixed(rf, have, seed, share, mode, Mix::PureRandom, false)
}

#[allow(clippy::too_many_arguments)]
pub fn dealable(map: &str, a: &Node, any: bool, l: &Local, s: &Site, seen: &Map<u64, u32>, held: Option<&Map<u64, W>>, wide: bool, deal: &Deal, bag: Option<&Wd>) -> Option<(u64, String, Vec<&'static str>)> {
    let h: u64 = hash_of(a)?;
    let n: String = gyaml(a).to_string();
    let cands: Vec<&'static str> = if any {
        let k: &'static Kind = (if s.fit.is_some() { sf::source(&n) } else { source(&n) }).ok()?;
        if swap_any::why_kept(map, a, &n, &l.vanilla, &l.guard, s, seen, held).is_some() {
            return None;
        }
        let mut c: Vec<&'static str> = swap_any::choices(map, a, k, &l.pool, &l.guard, s, &[], wide).into_iter().map(|o| o.0.gyaml).collect();
        c.extend(swap_any::wide_of(map, a, h, k, &l.guard, s, &[], bag).into_iter().map(|o| o.0.gyaml));
        c.retain(|g| bag.is_none_or(|w| w.allows(h, g)));
        c
    } else {
        let k: &'static Kind = source(&n).ok()?;
        if why_kept(map, a, &n, &l.vanilla, &l.guard, seen, None).is_some() {
            return None;
        }
        choices(map, a, k, &l.pool, &l.guard).into_iter().map(|o| o.gyaml).collect()
    };
    Some((h, n, cands.into_iter().filter(|c| deal.bagged(c)).collect()))
}

#[allow(clippy::too_many_arguments)]
pub fn made_mixed(rf: &mut Romfs, have: Have, seed: &str, share: u64, mode: Mode, draw: Mix, every: bool) -> Res<Vec<(Out, Vec<Swap>)>> {
    need_floor(rf, mode)?;
    let sc: Scan = scan(rf, have, mode)?;
    let mut bag: Option<Wd> = if every && mode == Mode::All {
        let all: Vec<Node> = sc.vans.values().flatten().cloned().collect();
        Some(Wd::built(rf, &all, &sc.seen)?)
    } else {
        None
    };
    made_scanned(rf, have, &sc, bag.as_mut(), seed, share, mode, draw)
}

#[allow(clippy::too_many_arguments)]
pub fn made_scanned(rf: &mut Romfs, have: Have, sc: &Scan, mut bag: Option<&mut Wd>, seed: &str, share: u64, mode: Mode, draw: Mix) -> Res<Vec<(Out, Vec<Swap>)>> {
    let wide: bool = sc.wide;
    let mut out: Vec<(Out, Vec<Swap>)> = Vec::new();
    let mut deal: Deal = Deal::new(draw)?;
    let lifted: Option<(Map<u64, u32>, Map<u64, W>)> = match (bag.as_deref_mut(), sc.held.as_ref()) {
        (Some(w), Some(h)) => Some(w.lift(&sc.seen, h, &sc.links)),
        _ => None,
    };
    let (seen, held): (&Map<u64, u32>, Option<&Map<u64, W>>) = match &lifted {
        Some((s, h)) => (s, Some(h)),
        None => (&sc.seen, sc.held.as_ref()),
    };
    for (map, fs) in &sc.by {
        let van: &[Node] = sc.vans.get(map).map(|v| v.as_slice()).unwrap_or(&[]);
        let mut l: Local = sc.local(map);
        l.guard.every = bag.is_some();
        let mut mixed: Map<i64, Map<String, u32>> = mix(van, l.guard.dungeon);
        let mut rng: Rng = Rng::from_text(&format!("{seed}|{SALT}|{map}"));
        let floor: Option<Ground> = if mode.any_kind() { ground::load(rf, map)? } else { None };
        let site: Site = sc.site(map, van, floor.as_ref());
        if deal.mix == Mix::Shuffle {
            let mut spots: Vec<(u64, String, Vec<&'static str>)> = Vec::new();
            for f in fs {
                let y: Byml = Byml::parse(&raw(rf, have, f)?.0)?;
                spots.extend(y.root.get("Actors").and_then(|x| x.as_arr()).unwrap_or(&[]).iter().filter_map(|a| dealable(map, a, mode.any_kind(), &l, &site, seen, held, wide, &deal, bag.as_deref())));
            }
            let sp: Vec<mx::Spot> = spots.iter().map(|(h, f, c)| mx::Spot { hash: *h, from: f, cands: c.clone() }).collect();
            deal.shuffle(&sp, &mut Rng::from_text(&format!("{seed}|{SALT}|{map}|shuffle")));
        }
        let Local { vanilla, pool, guard: g } = l;
        let mut placed: Vec<[f32; 3]> = Vec::new();
        for f in fs {
            let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, f)?;
            let mut y: Byml = Byml::parse(&b)?;
            let Some(list) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) else {
                continue;
            };
            let sw: Vec<(u64, String, String)> = match mode {
                Mode::Any | Mode::Logic | Mode::All => swap_any::swap_list(map, list, &vanilla, &pool, &g, &site, seen, held, &mut mixed, &mut placed, share, seed, wide, &mut deal, bag.as_deref()),
                _ => swap_list(map, list, &vanilla, &pool, &g, seen, &mut mixed, share, &mut rng, &mut deal),
            };
            if sw.is_empty() {
                continue;
            }
            let new: Vec<u8> = y.write()?;
            let ss: Vec<Swap> = sw.into_iter().map(|(hash, from, to)| Swap { map: map.clone(), file: f.clone(), hash, from, to }).collect();
            out.push((Out { path: f.clone(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? }, ss));
        }
    }
    Ok(out)
}

pub fn per_map(all: &[(Out, Vec<Swap>)]) -> BTreeMap<String, usize> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for s in all.iter().flat_map(|x| x.1.iter()) {
        *m.entry(s.map.clone()).or_insert(0) += 1;
    }
    m
}

pub fn summary(all: &[(Out, Vec<Swap>)]) -> String {
    let m: BTreeMap<String, usize> = per_map(all);
    let total: usize = m.values().sum();
    let list: Vec<String> = m.iter().map(|(k, v)| format!("{k} {v}")).collect();
    format!("Enemy randomizer swapped {total} enemies in {} maps: {}.", m.len(), list.join(", "))
}

pub fn gates_placed(all: &[(Out, Vec<Swap>)]) -> bool {
    all.iter().flat_map(|x| x.1.iter()).any(|s| s.to == swap_rules::GATE.gyaml)
}

#[allow(clippy::too_many_arguments)]
pub fn stage(rf: &mut Romfs, have: Have, seed: &str, mode: Mode, draw: Mix, every: bool, notes: &mut Vec<String>, gates: &mut bool) -> Res<Vec<Out>> {
    let all: Vec<(Out, Vec<Swap>)> = made_mixed(rf, have, seed, mode.share(), mode, draw, every)?;
    *gates |= gates_placed(&all);
    notes.push(summary(&all));
    swap_ceiling::fix(rf, have, wrote(all))
}

pub fn wrote(all: Vec<(Out, Vec<Swap>)>) -> Vec<(Out, Vec<swap_ceiling::Wrote>)> {
    all.into_iter().map(|(o, v)| (o, v.iter().map(wrote_one).collect())).collect()
}

pub fn wrote_one(s: &Swap) -> swap_ceiling::Wrote {
    let pick: crate::difficulty::enemy_plan::Pick = crate::difficulty::enemy_plan::Pick { id: format!("{:016x}", s.hash), map: s.map.clone(), hash: s.hash, from: s.from.clone(), to: s.to.clone() };
    swap_ceiling::Wrote { file: s.file.clone(), pick }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn foe(g: &str, h: u64, p: [f32; 3], room: Option<i32>, dynamic: Vec<(&str, Node)>) -> Node {
        let mut d: Vec<(String, Node)> = dynamic.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        if let Some(r) = room {
            d.push((ROOM.to_string(), Node::I32(r)));
        }
        d.sort_by(|a, b| a.0.cmp(&b.0));
        let mut m: Vec<(String, Node)> = Vec::new();
        if !d.is_empty() {
            m.push(("Dynamic".to_string(), Node::Map(d)));
        }
        m.push(("Gyaml".to_string(), Node::Str(g.to_string())));
        m.push(("Hash".to_string(), Node::U64(h)));
        m.push(("Phive".to_string(), Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(h))]))])));
        m.push(("SRTHash".to_string(), Node::U32(h as u32)));
        m.push(("Translate".to_string(), Node::Arr(p.iter().map(|v| Node::F32(*v)).collect())));
        Node::Map(m)
    }

    fn seen(list: &[Node]) -> Map<u64, u32> {
        let mut out: Map<u64, u32> = Map::new();
        for a in list {
            tally(a, &mut out);
        }
        out
    }

    fn run_with(map: &str, list: &[Node], elsewhere: &[Node], share: u64, seed: &str) -> (Vec<Node>, Vec<(u64, String, String)>) {
        let both: Vec<Node> = list.iter().chain(elsewhere.iter()).cloned().collect();
        let s: Map<u64, u32> = seen(&both);
        let pool: Pool = Pool { here: donors(list, &s), all: donors(&both, &s) };
        let g: Guard = guard(map, list, &s);
        let vanilla: Set<u64> = list.iter().filter_map(hash_of).collect();
        let mut out: Vec<Node> = list.to_vec();
        let mut mixed: Map<i64, Map<String, u32>> = mix(list, g.dungeon);
        let sw: Vec<(u64, String, String)> = swap_list(map, &mut out, &vanilla, &pool, &g, &s, &mut mixed, share, &mut Rng::from_text(seed), &mut Deal::plain());
        (out, sw)
    }

    #[test]
    fn any_kind_refuses_game_files_without_the_navmesh() {
        let d: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_need_floor_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(ground::NAV_DIR)).unwrap();
        let rf: Romfs = Romfs::bare(&d);
        let half: Res<()> = need_floor(&rf, Mode::Any);
        let ground_ok: Res<()> = need_floor(&rf, Mode::Ground);
        std::fs::create_dir_all(d.join(ground::STITCHED_DIR)).unwrap();
        let full: Res<()> = need_floor(&rf, Mode::Any);
        let _ = std::fs::remove_dir_all(&d);
        assert!(half.unwrap_err().to_string().contains("navmesh"));
        assert!(ground_ok.is_ok() && full.is_ok());
    }

    fn run(map: &str, list: &[Node], seed: &str) -> (Vec<Node>, Vec<(u64, String, String)>) {
        run_with(map, list, &[], 100, seed)
    }

    fn many(n: u64, g: &str, room: Option<i32>, y: f32) -> Vec<Node> {
        (0..n).map(|i| foe(g, 0x9_0000_0000 + (i << 8) + y as u64, [i as f32 * 3.0, y, 0.0], room, Vec::new())).collect()
    }

    fn others() -> Vec<Node> {
        let mut v: Vec<Node> = Vec::new();
        for (i, g) in ["Enemy_Keese_Ice", "Enemy_Poe", "Enemy_Bubble_Green", "Enemy_Biri", "Enemy_Guay_Fixed", "Enemy_Keese_Fire", "Enemy_Wallmaster", "Enemy_Skulltula", "Enemy_ReDead", "Enemy_LikeLike", "Enemy_Dodongo", "Enemy_BabyDodongo", "Enemy_Dekubaba"].iter().enumerate() {
            v.push(foe(g, 0x8_0000_0000 + i as u64, [900.0, 50.0, 900.0], Some(99), vec![("Far", Node::Bool(true))]));
        }
        v
    }

    #[test]
    fn kinds_from_other_maps_are_offered_and_mixed_in_a_room() {
        let keese: Vec<Node> = many(12, "Enemy_Keese", Some(3), 3.5);
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &keese, &others(), 100, "a");
        assert_eq!(sw.len(), 12);
        let kinds: Set<String> = sw.iter().map(|s| s.2.clone()).collect();
        assert!(kinds.len() >= 3, "{kinds:?}");
        assert!(!kinds.contains("Enemy_Keese_Fire") && !kinds.contains(GUAY), "{kinds:?}");
        for a in &out {
            if let Some(Node::Map(d)) = a.get("Dynamic") {
                assert!(d.iter().any(|e| e.0 == ROOM && e.1 == Node::I32(3)));
            }
        }
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("HyruleField_Adult", &many(12, "Enemy_Keese", None, 3.5), &others(), 100, "a");
        assert!(sw.iter().all(|s| s.2 != "Enemy_Keese_Fire"), "{sw:?}");
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &many(12, "Enemy_Poe", Some(3), 0.0), &others(), 100, "a");
        assert!(sw.len() == 12 && sw.iter().all(|s| !horde::percher(&s.2)), "{sw:?}");
        let mut home: Vec<Node> = many(12, "Enemy_Keese", Some(3), 3.5);
        home.push(foe("Enemy_Keese_Fire", 0x7_0000_0001, [0.0, 3.0, 50.0], Some(3), Vec::new()));
        let got: usize = ["a", "b", "c", "d"].iter().map(|s| run_with("FireTemple", &home, &others(), 100, s).1.iter().filter(|x| x.2 == "Enemy_Keese_Fire").count()).sum();
        assert!(got > 0);
    }

    #[test]
    fn ceiling_kinds_stay_indoors_guays_outdoors_and_blasters_away_from_bomb_walls() {
        let g: Guard = guard("HyruleField_Adult", &many(2, "Enemy_Keese", None, 3.5), &Map::new());
        assert!(!fits("HyruleField_Adult", horde::kind("Enemy_Wallmaster").unwrap(), &g) && fits("HyruleField_Adult", horde::kind(GUAY).unwrap(), &g));
        let d: Guard = guard("ForestTemple", &many(2, "Enemy_Keese", Some(1), 3.5), &Map::new());
        assert!(fits("ForestTemple", horde::kind("Enemy_Wallmaster").unwrap(), &d) && !fits("ForestTemple", horde::kind(GUAY).unwrap(), &d));
        let mut walls: Vec<Node> = many(2, "Enemy_Wolfos", None, 0.0);
        walls.push(foe("Obj_CrackWall_A_01", 0x7_0000_0002, P, None, Vec::new()));
        let b: Guard = guard("DeathMountainTrail_Adult", &walls, &Map::new());
        assert!(!fits("DeathMountainTrail_Adult", horde::kind("Enemy_Dodongo").unwrap(), &b) && fits("DeathMountainTrail_Adult", horde::kind("Enemy_Floormaster").unwrap(), &b));
        let w: Guard = guard("WaterTemple", &many(2, "Enemy_Keese", Some(1), 3.5), &Map::new());
        assert!(!fits("WaterTemple", horde::kind("Enemy_ReDead").unwrap(), &w) && fits("WaterTemple", horde::kind("Enemy_Poe").unwrap(), &w));
    }

    #[test]
    fn parameters_from_another_map_lose_their_place_keys() {
        let mut p: BTreeMap<&'static str, Vec<(String, Node)>> = BTreeMap::new();
        p.insert("Enemy_ReDead", vec![("Enemy_Redead_IsBottomOfTheWell".to_string(), Node::Bool(true)), ("Fierce".to_string(), Node::Bool(true))]);
        p.insert("Enemy_Bubble_Red", vec![("ApperMinHeightLimit".to_string(), Node::F32(2.0)), ("BubbleBase_UseCustomPerceptionRangeName".to_string(), Node::Str("x".to_string()))]);
        p.insert("Enemy_Tektite_Red", vec![("Tektite_CustomTerritoryName".to_string(), Node::Str("HyruleField_NearKakariko".to_string())), ("Fierce".to_string(), Node::Bool(true))]);
        p.insert("Enemy_Dodongo", vec![("Dodongo_CustomTerritoryName".to_string(), Node::Str("HyruleField_NearKakariko".to_string()))]);
        let l: BTreeMap<&'static str, Vec<(String, Node)>> = loose(p);
        assert_eq!(l["Enemy_ReDead"], vec![("Fierce".to_string(), Node::Bool(true))]);
        assert!(l["Enemy_Bubble_Red"].is_empty());
        assert_eq!(l["Enemy_Tektite_Red"], vec![("Fierce".to_string(), Node::Bool(true))]);
        assert!(l.values().all(|s| s.iter().all(|e| !e.0.contains("Territory"))));
    }

    #[test]
    fn no_enemy_becomes_a_red_bubble_but_a_red_bubble_can_still_change() {
        let mut elsewhere: Vec<Node> = others();
        elsewhere.push(foe("Enemy_Bubble_Red", 0x8_0000_0100, [900.0, 50.0, 900.0], Some(99), vec![("Far", Node::Bool(true))]));
        let mut offered: usize = 0;
        let mut left: usize = 0;
        for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &many(12, "Enemy_Keese", Some(3), 3.5), &elsewhere, 100, seed);
            offered += sw.len();
            assert!(sw.iter().all(|s| s.2 != "Enemy_Bubble_Red"), "{sw:?}");
            let own: Vec<Node> = many(12, "Enemy_Bubble_Red", Some(3), 3.5);
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &own, &elsewhere, 100, seed);
            left += sw.len();
            assert!(sw.iter().all(|s| s.2 != "Enemy_Bubble_Red"), "{sw:?}");
        }
        assert!(offered > 0 && left > 0, "{offered} {left}");
    }

    #[test]
    fn about_four_in_five_free_enemies_change() {
        let list: Vec<Node> = many(400, "Enemy_Keese", Some(2), 3.5);
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &list, &others(), SHARE, "a");
        assert!((280..=360).contains(&sw.len()), "{}", sw.len());
        let (out, none): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &list, &others(), 0, "a");
        assert!(none.is_empty() && out == list);
    }

    fn tilted(g: &str, h: u64, p: [f32; 3], r: [f32; 3], room: Option<i32>) -> Node {
        let mut n: Node = foe(g, h, p, room, Vec::new());
        n.set("Rotate", Node::Arr(r.iter().map(|v| Node::F32(*v)).collect()));
        n
    }

    fn turn(n: &Node) -> [f32; 3] {
        vec3(n, "Rotate").unwrap()
    }

    fn kind_of(g: &str) -> &'static Kind {
        horde::kind(g).unwrap()
    }

    #[test]
    fn a_wall_keese_becomes_an_upright_bubble_facing_away_from_the_wall() {
        let a: Node = tilted("Enemy_Keese", 0x7_0000_0001, [10.0, 20.0, 30.0], [-FRAC_PI_2, 0.0, PI], Some(3));
        let n: Node = swapped(&a, kind_of("Enemy_Keese"), kind_of("Enemy_Bubble_Red"), &[], true);
        let r: [f32; 3] = turn(&n);
        assert!(r[0] == 0.0 && r[2] == 0.0, "{r:?}");
        assert!(r[1].sin().abs() < 1e-3 && (r[1].cos() + 1.0).abs() < 1e-3, "{r:?}");
        let (pa, pn): ([f32; 3], [f32; 3]) = (pos(&a).unwrap(), pos(&n).unwrap());
        assert!((pn[0] - pa[0]).abs() < 1e-3 && (pn[1] - pa[1]).abs() < 1e-3 && ((pa[2] - pn[2]) - WALL_OUT).abs() < 1e-3, "{pa:?} {pn:?}");
        let e: Node = tilted("Enemy_Keese", 0x7_0000_0002, [10.0, 20.0, 30.0], [FRAC_PI_2, 0.0, 0.0], None);
        let m: Node = swapped(&e, kind_of("Enemy_Keese"), kind_of("Enemy_Poe"), &[], false);
        let q: [f32; 3] = turn(&m);
        assert!(q[0] == 0.0 && q[2] == 0.0 && q[1].sin().abs() < 1e-3 && (q[1].cos() - 1.0).abs() < 1e-3, "{q:?}");
        let s: Node = tilted("Enemy_Keese", 0x7_0000_0003, [10.0, 20.0, 30.0], [0.0, 0.0, FRAC_PI_2], None);
        let o: [f32; 3] = turn(&swapped(&s, kind_of("Enemy_Keese"), kind_of("Enemy_Biri"), &[], false));
        assert!(o[0] == 0.0 && o[2] == 0.0 && o[1].abs() > FRAC_PI_2 - 1e-3 && o[1].abs() < FRAC_PI_2 + 1e-3, "{o:?}");
    }

    #[test]
    fn a_ceiling_keese_keeps_its_yaw_and_hangs_the_new_kinds_lift_below_the_ceiling() {
        let a: Node = tilted("Enemy_Keese", 0x7_0000_0004, [10.0, 20.0, 30.0], [PI, 0.4, 0.0], Some(1));
        let to: &Kind = kind_of("Enemy_Bubble_Red");
        let n: Node = swapped(&a, kind_of("Enemy_Keese"), to, &[], true);
        let r: [f32; 3] = turn(&n);
        assert!(r[0] == 0.0 && r[2] == 0.0, "{r:?}");
        assert!((r[1] - (0.4 - PI)).abs() < 1e-3, "{r:?}");
        assert!(pos(&n).unwrap()[1] < 20.0 && (pos(&n).unwrap()[1] - (20.0 - lift_of(to, true).max(CEILING_DROP))).abs() < 1e-4);
        let u: Node = tilted("Enemy_Keese", 0x7_0000_0009, [10.0, 20.0, 30.0], [PI, 0.4, PI], Some(1));
        let q: [f32; 3] = turn(&swapped(&u, kind_of("Enemy_Keese"), to, &[], true));
        assert!(q[0] == 0.0 && q[2] == 0.0 && (q[1] - (PI - 0.4)).abs() < 1e-3, "{q:?}");
    }

    #[test]
    fn a_ceiling_keese_that_becomes_a_poe_does_not_sit_on_the_ceiling() {
        let a: Node = tilted("Enemy_Keese", 0x7_0000_000a, [10.0, 20.0, 30.0], [PI, 0.0, 0.0], Some(1));
        let to: &Kind = kind_of("Enemy_Poe");
        assert!(lift_of(to, true) < CEILING_DROP);
        let y: f32 = pos(&swapped(&a, kind_of("Enemy_Keese"), to, &[], true)).unwrap()[1];
        assert!((y - (20.0 - CEILING_DROP)).abs() < 1e-4, "{y}");
    }

    #[test]
    fn same_ground_has_no_floor_data_so_a_wall_keese_stays_on_its_wall_spot() {
        let list: Vec<Node> = (0..40u64).map(|i| tilted("Enemy_Keese", 0x6_1000_0000 + (i << 8), [i as f32 * 3.0, 3.5, 30.0], [-FRAC_PI_2, 0.0, PI], Some(2))).collect();
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &list, &others(), 100, "wall-ground");
        let mut away: usize = 0;
        for (a, b) in list.iter().zip(out.iter()) {
            if sw.iter().any(|s| Some(s.0) == hash_of(a) && !horde::percher(&s.2)) {
                away += 1;
            }
            assert_eq!(pos(a).map(|p| [p[0], p[2]]), pos(b).map(|p| [p[0], p[2]]));
        }
        assert!(away >= 10, "{away}");
    }

    #[test]
    fn a_wall_keese_is_not_lowered_by_the_hover_difference() {
        let a: Node = tilted("Enemy_Keese", 0x7_0000_0005, [10.0, 20.0, 30.0], [-FRAC_PI_2, 0.0, PI], Some(3));
        let from: &Kind = kind_of("Enemy_Keese");
        let to: &Kind = kind_of("Enemy_Bubble_Red");
        assert!(lift_of(to, true) < lift_of(from, true));
        assert_eq!(pos(&swapped(&a, from, to, &[], true)).unwrap()[1], 20.0);
        assert_eq!(pos(&swapped(&a, from, to, &[], true)).unwrap()[0], 10.0);
    }

    #[test]
    fn rotation_stays_for_a_non_percher_and_for_a_percher_to_a_percher() {
        let r: [f32; 3] = [-FRAC_PI_2, 0.0, PI];
        let p: Node = tilted("Enemy_Poe", 0x7_0000_0006, [1.0, 2.0, 3.0], r, None);
        assert_eq!(turn(&swapped(&p, kind_of("Enemy_Poe"), kind_of("Enemy_Bubble_Red"), &[], false)), r);
        let k: Node = tilted("Enemy_Keese", 0x7_0000_0007, [1.0, 2.0, 3.0], r, None);
        assert_eq!(turn(&swapped(&k, kind_of("Enemy_Keese"), kind_of("Enemy_Keese_Ice"), &[], false)), r);
        let f: Node = tilted("Enemy_Keese_Fire", 0x7_0000_0008, [1.0, 2.0, 3.0], r, None);
        assert_eq!(turn(&swapped(&f, kind_of("Enemy_Keese_Fire"), kind_of("Enemy_Keese"), &[], false)), r);
    }

    #[test]
    fn no_kind_swapped_from_a_keese_is_tilted_on_any_seed() {
        let rots: [[f32; 3]; 5] = [[-FRAC_PI_2, 0.0, PI], [FRAC_PI_2, 0.0, 0.0], [0.0, 0.7, FRAC_PI_2], [PI, 1.1, 0.0], [0.0, 0.3, 0.0]];
        let list: Vec<Node> = (0..60u64).map(|i| tilted("Enemy_Keese", 0x6_0000_0000 + (i << 8), [i as f32 * 3.0, 3.5, 0.0], rots[(i % 5) as usize], Some(2))).collect();
        let mut away: usize = 0;
        for i in 0..30 {
            let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run_with("ForestTemple", &list, &others(), 100, &format!("perch-{i}"));
            for (a, b) in list.iter().zip(out.iter()) {
                let Some(s) = sw.iter().find(|s| Some(s.0) == hash_of(a)) else {
                    continue;
                };
                if horde::percher(&s.2) {
                    assert_eq!(turn(a), turn(b));
                    continue;
                }
                away += 1;
                let r: [f32; 3] = turn(b);
                assert!(r[0] == 0.0 && r[2] == 0.0, "{} from {:?}: {r:?}", s.2, turn(a));
            }
        }
        assert!(away >= 200, "{away}");
    }

    const P: [f32; 3] = [100.0, 10.0, 100.0];

    fn field() -> Vec<Node> {
        vec![
            foe("Enemy_Wolfos", 0x1_0000_0001, P, None, vec![("Fierce", Node::Bool(true))]),
            foe("Enemy_Dodongo", 0x1_0000_0002, [120.0, 10.0, 100.0], None, Vec::new()),
            foe("Enemy_Floormaster", 0x1_0000_0003, [140.0, 10.0, 100.0], None, vec![("Wake", Node::I32(2))]),
            foe("Enemy_Keese", 0x1_0000_0004, [100.0, 13.5, 120.0], None, Vec::new()),
            foe("Enemy_Bubble_Green", 0x1_0000_0005, [100.0, 11.5, 140.0], None, Vec::new()),
            foe("Enemy_Octorok", 0x1_0000_0006, [100.0, 0.0, 160.0], None, Vec::new()),
            foe("Enemy_Skulltula_Gold", 0x1_0000_0007, [100.0, 10.0, 180.0], None, Vec::new()),
        ]
    }

    #[test]
    fn a_swap_keeps_the_ground_class_and_takes_the_new_kinds_parameters() {
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("HyruleField", &field(), "a");
        assert!(!sw.is_empty());
        for (h, from, to) in &sw {
            assert_eq!(class(from).unwrap().class, class(to).unwrap().class, "{from} -> {to}");
            assert_ne!(from, to);
            let n: &Node = out.iter().find(|a| hash_of(a) == Some(*h)).unwrap();
            assert_eq!(gyaml(n), to);
            assert!(own_body(n, *h));
        }
        assert!(out.iter().all(|a| gyaml(a) != "Enemy_Octorok" || hash_of(a) == Some(0x1_0000_0006)));
        assert_eq!(gyaml(&out[5]), "Enemy_Octorok");
        assert_eq!(gyaml(&out[6]), "Enemy_Skulltula_Gold");
        assert_eq!(out[6], field()[6]);
        let flier: &Node = &out[3];
        assert_eq!(gyaml(flier), "Enemy_Bubble_Green");
        assert!((pos(flier).unwrap()[1] - (13.5 - 3.5 + 1.5)).abs() < 0.001);
        for a in &out[..3] {
            match gyaml(a) {
                "Enemy_Wolfos" => assert_eq!(a.get("Dynamic").and_then(|d| d.get("Fierce")), Some(&Node::Bool(true))),
                "Enemy_Floormaster" => assert_eq!(a.get("Dynamic").and_then(|d| d.get("Wake")), Some(&Node::I32(2))),
                _ => assert!(a.get("Dynamic").is_none()),
            }
        }
    }

    #[test]
    fn in_all_kinds_only_the_boss_room_itself_keeps_its_enemies() {
        let boss: Node = foe("Enemy_MiddleBoss_FlareDancer", 0x4_0000_0001, P, Some(3), Vec::new());
        let inside: Node = foe("Enemy_Keese", 0x4_0000_0002, [P[0] + 5.0, P[1], P[2]], Some(3), Vec::new());
        let next: Node = foe("Enemy_Keese", 0x4_0000_0003, [P[0] + 5.0, P[1], P[2]], Some(4), Vec::new());
        let acts: Vec<Node> = vec![boss, inside.clone(), next.clone()];
        let seen: Map<u64, u32> = acts.iter().filter_map(hash_of).map(|h| (h, OWN)).collect();
        let vanilla: Set<u64> = seen.keys().copied().collect();
        let g: Guard = guard("FireTemple", &acts, &seen);
        let all: Map<u64, W> = Map::new();
        for (a, old, new) in [(&inside, Some(W::NearBoss), Some(W::NearBoss)), (&next, Some(W::NearBoss), None)] {
            assert_eq!(why_kept("FireTemple", a, "Enemy_Keese", &vanilla, &g, &seen, None), old);
            assert_eq!(why_kept("FireTemple", a, "Enemy_Keese", &vanilla, &g, &seen, Some(&all)), new);
        }
        let field: Vec<Node> = vec![foe("Enemy_MiddleBoss_FlareDancer", 0x4_0000_0004, P, None, Vec::new()), foe("Enemy_Keese", 0x4_0000_0005, [P[0] + 5.0, P[1], P[2]], None, Vec::new())];
        let seen: Map<u64, u32> = field.iter().filter_map(hash_of).map(|h| (h, OWN)).collect();
        let vanilla: Set<u64> = seen.keys().copied().collect();
        let g: Guard = guard("HyruleField", &field, &seen);
        assert_eq!(why_kept("HyruleField", &field[1], "Enemy_Keese", &vanilla, &g, &seen, Some(&all)), Some(W::NearBoss));
    }

    #[test]
    fn in_all_kinds_deku_babas_stay_only_where_the_logic_reads_them_and_the_water_temple_keeps_room_two() {
        let acts: Vec<Node> = vec![
            foe("Enemy_Dekubaba", 0x5_0000_0001, P, None, Vec::new()),
            foe("Enemy_ShellBlade", 0x5_0000_0002, P, Some(2), Vec::new()),
            foe("Enemy_Spike", 0x5_0000_0003, P, Some(18), Vec::new()),
            foe("Enemy_Dodongo", 0x5_0000_0004, P, Some(1), Vec::new()),
            foe("Enemy_Dekubaba_Withered", 0x5_0000_0005, P, None, Vec::new()),
        ];
        let seen: Map<u64, u32> = acts.iter().filter_map(hash_of).map(|h| (h, OWN)).collect();
        let vanilla: Set<u64> = seen.keys().copied().collect();
        let all: Map<u64, W> = Map::new();
        let why = |map: &str, a: &Node, held: Option<&Map<u64, W>>| -> Option<W> { why_kept(map, a, gyaml(a), &vanilla, &guard(map, &acts, &seen), &seen, held) };
        for map in ["InsideTheDekuTree", "ForestTemple", "KokiriForest_Child"] {
            assert_eq!(why(map, &acts[0], Some(&all)), Some(W::Source), "{map}");
            assert_eq!(why(map, &acts[4], Some(&all)), Some(W::Source), "{map}");
        }
        assert_eq!(why("Market_Adult", &acts[4], Some(&all)), None);
        assert_eq!(why("ForestTemple", &acts[4], None), None);
        for map in ["Market_Adult", "BottomOfTheWell"] {
            assert_eq!(why(map, &acts[0], None), Some(W::Source), "{map}");
            assert_eq!(why(map, &acts[0], Some(&all)), None, "{map}");
        }
        assert_eq!(why("WaterTemple", &acts[1], Some(&all)), Some(W::Kept));
        assert_eq!(why("WaterTemple", &acts[2], None), Some(W::Kept));
        assert_eq!(why("WaterTemple", &acts[2], Some(&all)), None);
        assert_eq!(why("DodongoCavern", &acts[3], None), Some(W::Kept));
        assert_eq!(why("DodongoCavern", &acts[3], Some(&all)), None);
        assert!(kept("DodongoCavern", "Enemy_Dodongo"));
    }

    #[test]
    fn linked_counted_evented_and_kept_enemies_are_never_swapped() {
        let mut list: Vec<Node> = field();
        let mut linked: Node = foe("Enemy_Dodongo", 0x2_0000_0001, P, None, Vec::new());
        linked.set("Links", Node::Arr(Vec::new()));
        let counted: Node = foe("Enemy_Wolfos", 0x2_0000_0002, P, None, Vec::new());
        let mut counter: Node = foe("Obj_EnemyCounter_A_09", 0x2_0000_0003, [900.0, 0.0, 900.0], None, Vec::new());
        counter.set("Links", Node::Arr(vec![Node::Map(vec![("Dst".to_string(), Node::U64(0x2_0000_0002))])]));
        let evented: Node = foe("Enemy_Wolfos", 0x2_0000_0004, P, None, vec![("AttackedEventName", Node::Str("x".to_string()))]);
        let dropping: Node = foe("Enemy_Wolfos", 0x2_0000_0005, P, None, vec![("Drop__DropActor", Node::Str("key".to_string()))]);
        list.extend([linked.clone(), counted.clone(), counter, evented.clone(), dropping.clone()]);
        for seed in ["a", "b", "c", "d", "e", "f"] {
            let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("HyruleField", &list, seed);
            for keep in [&linked, &counted, &evented, &dropping] {
                assert!(out.contains(keep));
                assert!(!sw.iter().any(|s| Some(s.0) == hash_of(keep)));
            }
        }
        let dodongos: Vec<Node> = vec![foe("Enemy_Dodongo", 0x3_0000_0001, P, Some(1), Vec::new()), foe("Enemy_Wolfos", 0x3_0000_0002, P, Some(1), Vec::new()), foe("Enemy_Dodongo", 0x3_0000_0003, P, Some(1), Vec::new()), foe("Enemy_LikeLike", 0x3_0000_0004, P, Some(1), Vec::new())];
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("DodongoCavern", &dodongos, "a");
        assert_eq!(out, dodongos);
        assert!(sw.is_empty());
        assert!(kept("SacredForestMeadow_Child", "Enemy_Wolfos") && kept("WaterTemple", "Enemy_ShellBlade") && kept("SpiritTemple", "Enemy_MiddleBoss_IronKnuckle_Nabooru") && !kept("SpiritTemple", "Enemy_IronKnuckle_Silver"));
        assert!(!kept("HyruleField", "Enemy_Wolfos"));
    }

    #[test]
    fn boss_rooms_and_the_ground_near_a_miniboss_are_left_alone() {
        let list: Vec<Node> = vec![
            foe("Enemy_DungeonBoss_Goma", 0x4_0000_0001, [0.0, 0.0, 0.0], Some(7), Vec::new()),
            foe("Enemy_Keese", 0x4_0000_0002, [50.0, 3.5, 0.0], Some(7), Vec::new()),
            foe("Enemy_Bubble_Green", 0x4_0000_0003, [50.0, 1.5, 0.0], Some(7), Vec::new()),
            foe("Enemy_Keese", 0x4_0000_0004, [500.0, 3.5, 0.0], Some(2), Vec::new()),
        ];
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("InsideTheDekuTree", &list, "a");
        assert_eq!(&out[..3], &list[..3]);
        assert_eq!(sw.iter().map(|s| s.0).collect::<Vec<u64>>(), vec![0x4_0000_0004]);
        let outdoors: Vec<Node> = vec![foe("Enemy_MiddleBoss_Lizalfos", 0x5_0000_0001, P, None, Vec::new()), foe("Enemy_Poe", 0x5_0000_0002, [110.0, 0.0, 100.0], None, Vec::new()), foe("Enemy_Bubble_Green", 0x5_0000_0003, [400.0, 1.5, 100.0], None, Vec::new())];
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("HyruleField", &outdoors, "a");
        assert_eq!(sw.iter().map(|s| s.0).collect::<Vec<u64>>(), vec![0x5_0000_0003]);
    }

    #[test]
    fn child_maps_and_counted_rooms_only_get_kinds_a_sword_can_beat() {
        assert!(child("HyruleField_Child") && child("InsideTheDekuTree") && child("SpiritTemple") && !child("ForestTemple") && !child("HyruleField_Adult"));
        assert_eq!(beat("Enemy_Amos"), Beat::More);
        assert_eq!(beat("Enemy_Wallmaster"), Beat::More);
        assert_eq!(beat("Enemy_Wolfos"), Beat::Blade);
        for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("HyruleField_Child", &field(), seed);
            assert!(sw.iter().all(|s| beat(&s.2) == Beat::Blade), "{sw:?}");
        }
        let babas: Vec<Node> = vec![foe("Enemy_Dekubaba", 0x6_0000_0011, P, Some(1), Vec::new()), foe("Enemy_ReDead", 0x6_0000_0012, P, Some(1), Vec::new())];
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("InsideTheDekuTree", &babas, "a");
        assert_eq!(sw, vec![(0x6_0000_0012, "Enemy_ReDead".to_string(), "Enemy_Dekubaba".to_string())]);
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &babas, "a");
        assert_eq!(sw, vec![(0x6_0000_0012, "Enemy_ReDead".to_string(), "Enemy_Dekubaba".to_string())]);
        let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("KokiriForest_Adult", &babas, "a");
        assert!(sw.iter().all(|s| s.1 != "Enemy_Dekubaba"), "{sw:?}");
        let mut room: Vec<Node> = vec![foe("Enemy_Skulltula", 0x6_0000_0001, P, Some(4), Vec::new()), foe("Enemy_Wallmaster", 0x6_0000_0002, P, Some(4), Vec::new())];
        let (_, open): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &room, "a");
        assert_eq!(open.len(), 2);
        room.push(foe("Obj_EnemyCounter_A_09", 0x6_0000_0003, P, Some(4), Vec::new()));
        let (_, shut): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &room, "a");
        assert!(shut.iter().all(|s| beat(&s.2) == Beat::Blade) && shut.len() == 1, "{shut:?}");
    }

    #[test]
    fn the_same_seed_gives_the_same_swaps() {
        let many: Vec<Node> = (0..60).flat_map(|i| field().into_iter().map(move |mut a| {
            let h: u64 = hash_of(&a).unwrap() + (i << 40);
            a.set("Hash", Node::U64(h));
            a.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(h))]))]));
            a
        })).collect();
        assert_eq!(run("HyruleField", &many, "x"), run("HyruleField", &many, "x"));
        assert_ne!(run("HyruleField", &many, "x").1, run("HyruleField", &many, "y").1);
    }

    #[test]
    fn the_pool_has_no_boss_miniboss_or_never_placed_kind() {
        for k in horde::KINDS.iter().filter(|k| class(k.gyaml).is_some()) {
            assert!(k.class != Class::Mini && !horde::NEVER.contains(&k.gyaml), "{}", k.gyaml);
            for bad in ["Boss", "Gold", "Lizalfos", "IronKnuckle", "Stalfos", "Dinolfos", "DeadHand"] {
                assert!(!k.gyaml.contains(bad), "{}", k.gyaml);
            }
        }
        assert!(class("Enemy_Amos").is_none() && class("Enemy_Skullwalltula").is_none() && class("Enemy_Tektite_Blue").is_none() && class("Enemy_Tektite_Red").is_some());
        assert!(class("Enemy_Stalfos").is_none() && class("Enemy_Skulltula_Gold").is_none() && class("Enemy_Keese").is_some());
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn the_game_maps_swap_only_free_enemies_within_their_class() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let all: Vec<(Out, Vec<Swap>)> = made(&mut rf, &none, "game").unwrap();
        eprintln!("{}", summary(&all));
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for s in all.iter().flat_map(|x| x.1.iter()) {
            *kinds.entry(format!("{} -> {}", s.from, s.to)).or_insert(0) += 1;
        }
        eprintln!("{kinds:?}");
        let n: usize = all.iter().map(|x| x.1.len()).sum();
        let full: Vec<(Out, Vec<Swap>)> = made_with(&mut rf, &none, "game", 100).unwrap();
        let (can, got): (BTreeMap<String, usize>, BTreeMap<String, usize>) = (per_map(&full), per_map(&all));
        for (m, c) in &can {
            eprintln!("count|{m}|{}|{c}", got.get(m).copied().unwrap_or(0));
        }
        let mut to: BTreeMap<String, usize> = BTreeMap::new();
        for s in all.iter().flat_map(|x| x.1.iter()) {
            *to.entry(s.to.clone()).or_insert(0) += 1;
        }
        eprintln!("now used: {to:?}");
        let c: usize = can.values().sum();
        assert!(n * 100 >= c * 70 && n * 100 <= c * 90, "{n} of {c}");
        assert!((80..=200).contains(&n), "{n}");
        assert!(to.len() >= 5, "{to:?}");
        let mut keys: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
        assert!(crate::difficulty::stage(&mut rf, &crate::difficulty::Opts::default(), &none, "game").unwrap().is_empty());
        let on: crate::difficulty::Opts = crate::difficulty::Opts { mix: Mix::PureRandom, ..crate::difficulty::Opts::default() };
        let mut notes: Vec<String> = Vec::new();
        let staged: Vec<Out> = crate::difficulty::stage_noted(&mut rf, &on, &none, "game", &mut notes).unwrap();
        let own: Set<&str> = all.iter().map(|x| x.0.path.as_str()).collect();
        assert!(own.iter().all(|p| staged.iter().any(|s| s.path == *p)));
        let fixes: Vec<&Swap> = all.iter().flat_map(|x| x.1.iter()).filter(|s| swap_ceiling::is_fix(&wrote_one(s).pick)).collect();
        let want: Set<String> = fixes.iter().flat_map(|s| [swap_ceiling::static_of(&s.file), swap_ceiling::names(&s.map, s.hash).graph]).filter(|p| !own.contains(p.as_str())).collect();
        let extra: Set<String> = staged.iter().filter(|s| !own.contains(s.path.as_str())).map(|s| s.path.clone()).collect();
        assert_eq!(extra, want);
        assert_eq!(notes, vec![summary(&all)]);
        let mut seen: Map<u64, u32> = Map::new();
        for f in files(&rf).unwrap() {
            tally(&rf.read_byml(&f).unwrap().root, &mut seen);
        }
        for (o, ss) in &all {
            let map: String = horde::map_of(&o.path).unwrap();
            assert!(horde::wanted(&map) && !o.path.starts_with(SKIP_DIR));
            let was: Byml = rf.read_byml(&o.path).unwrap();
            let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let a: &[Node] = was.root.get("Actors").unwrap().as_arr().unwrap();
            let b: &[Node] = now.root.get("Actors").unwrap().as_arr().unwrap();
            assert_eq!(a.len(), b.len());
            let Node::Map(x) = &was.root else { panic!() };
            let Node::Map(y) = &now.root else { panic!() };
            assert!(x.iter().zip(y.iter()).all(|(p, q)| p.0 == q.0 && (p.0 == "Actors" || p.1 == q.1)), "{} changed outside its actors", o.path);
            let mut van: Vec<Node> = Vec::new();
            for f in files(&rf).unwrap().iter().filter(|f| horde::map_of(f).as_deref() == Some(map.as_str())) {
                van.extend(rf.read_byml(f).unwrap().root.get("Actors").unwrap().as_arr().unwrap().iter().cloned());
            }
            let here: Set<String> = van.iter().map(|v| gyaml(v).to_string()).collect();
            let mut changed: usize = 0;
            for (p, q) in a.iter().zip(b.iter()) {
                if p == q {
                    continue;
                }
                changed += 1;
                let h: u64 = hash_of(p).unwrap();
                assert_eq!(hash_of(q), Some(h));
                assert_eq!(seen.get(&h), Some(&OWN), "{} {h:x} is referenced", o.path);
                assert!(free(p, &seen) && (!kept(&map, gyaml(p)) || gyaml(p) == BABY));
                assert!(p.get("Links").is_none() && p.get("Rails").is_none());
                let (kp, kq): (&Kind, &Kind) = (class(gyaml(p)).or_else(|| sk::wall(gyaml(p))).unwrap(), class(gyaml(q)).unwrap());
                let on_wall: bool = kp.gyaml == sk::WALL;
                if on_wall {
                    assert!(child(&map) && horde::percher(kq.gyaml) && p.get("Translate") == q.get("Translate"), "{map}: a wall Skulltula became a {}", kq.gyaml);
                } else {
                    assert_eq!(kp.class, kq.class, "{} -> {}", kp.gyaml, kq.gyaml);
                }
                assert!(!matches!(kp.class, Class::Water | Class::Sand | Class::Mini));
                let g: Guard = guard(&map, &van, &seen);
                assert!(fits(&map, kq, &g), "{} does not fit {map}", kq.gyaml);
                assert!(here.contains(kq.gyaml) || !horde::HOME_ONLY.contains(&kq.gyaml), "{} is new to {map}", kq.gyaml);
                assert!(!horde::NEVER.iter().any(|x| kq.gyaml.starts_with(x)) && class(kq.gyaml).is_some());
                if let Some(Node::Map(d)) = q.get("Dynamic") {
                    keys.entry(kq.gyaml.to_string()).or_default().extend(d.iter().map(|e| e.0.clone()));
                    assert!(here.contains(kq.gyaml) || d.iter().all(|e| !PLACE_KEYS.iter().any(|x| e.0.contains(x))), "{map} {} carries a place key", kq.gyaml);
                }
                assert!(!SOURCES.contains(&kp.gyaml), "{map} lost a {}", kp.gyaml);
                if child(&map) {
                    assert!(beat(kq.gyaml) == Beat::Blade || (kp.gyaml == sk::HANGING && kq.gyaml == sk::CEILING && !swap_rules::tight(&g, p)), "{map} got {}", kq.gyaml);
                }
                assert!(!horde::percher(kq.gyaml) || horde::percher(kp.gyaml) || on_wall, "{map}: a {} became a {}", kp.gyaml, kq.gyaml);
                assert_eq!(room(p), room(q));
                if horde::percher(kp.gyaml) && !horde::percher(kq.gyaml) {
                    let r: [f32; 3] = vec3(q, "Rotate").unwrap_or([0.0; 3]);
                    assert!(r[0] == 0.0 && r[2] == 0.0, "{map}: {} became a tilted {}: {r:?}", kp.gyaml, kq.gyaml);
                } else {
                    assert_eq!(p.get("Rotate"), q.get("Rotate"));
                }
                let (pp, pq): ([f32; 3], [f32; 3]) = (pos(p).unwrap(), pos(q).unwrap());
                assert!(pp[0] == pq[0] && pp[2] == pq[2] && (pp[1] - pq[1]).abs() <= 7.0);
                if let Some(Node::Map(d)) = q.get("Dynamic") {
                    assert!(d.iter().all(|e| (!e.0.contains("Event") || e.0 == sk::BOOT_KEY) && !e.0.contains("GameData") && !e.0.contains("Drop__DropActor")));
                }
                assert!(ss.iter().any(|s| s.hash == h && s.from == gyaml(p) && s.to == gyaml(q)));
                eprintln!("spot|{map}|{}|{}|{:?}|{:.1}, {:.1}, {:.1}", gyaml(p), gyaml(q), room(q), pq[0], pq[1], pq[2]);
            }
            assert_eq!(changed, ss.len(), "{}", o.path);
        }
        eprintln!("keys: {keys:?}");
        let again: Vec<(Out, Vec<Swap>)> = made(&mut rf, &none, "game").unwrap();
        assert!(all.len() == again.len() && all.iter().zip(again.iter()).all(|(p, q)| p.0.z == q.0.z && p.1 == q.1));
        let other: Vec<(Out, Vec<Swap>)> = made(&mut rf, &none, "other").unwrap();
        assert_ne!(all.iter().flat_map(|x| x.1.iter()).collect::<Vec<&Swap>>(), other.iter().flat_map(|x| x.1.iter()).collect::<Vec<&Swap>>());
    }

    #[test]
    fn the_child_dungeons_keep_every_enemy_a_counter_group_link_or_event_needs() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let all: Vec<(Out, Vec<Swap>)> = made(&mut rf, &none, "game").unwrap();
        let mut seen: Map<u64, u32> = Map::new();
        let fs: Vec<String> = files(&rf).unwrap();
        for f in &fs {
            tally(&rf.read_byml(f).unwrap().root, &mut seen);
        }
        let mut held_total: usize = 0;
        for map in ["InsideTheDekuTree", "DodongoCavern", "InsideJabuJabuBelly", "BottomOfTheWell"] {
            let mut counters: BTreeMap<String, usize> = BTreeMap::new();
            let mut held: BTreeMap<String, usize> = BTreeMap::new();
            let mut groups: usize = 0;
            for f in fs.iter().filter(|f| horde::map_of(f).as_deref() == Some(map)) {
                let was: Byml = rf.read_byml(f).unwrap();
                groups += was.root.get("AiGroups").and_then(|g| g.as_arr()).map(|g| g.len()).unwrap_or(0);
                let now: Byml = match all.iter().find(|x| &x.0.path == f) {
                    Some(x) => Byml::parse(&rf.zs.decompress(&x.0.z).unwrap()).unwrap(),
                    None => was.clone(),
                };
                let a: &[Node] = was.root.get("Actors").unwrap().as_arr().unwrap();
                let b: &[Node] = now.root.get("Actors").unwrap().as_arr().unwrap();
                for (p, q) in a.iter().zip(b.iter()) {
                    let n: &str = gyaml(p);
                    if n.contains("Counter") || n.contains("Group") {
                        *counters.entry(n.to_string()).or_insert(0) += 1;
                    }
                    if horde::fighting(n) && !free(p, &seen) {
                        *held.entry(n.to_string()).or_insert(0) += 1;
                        assert_eq!(p, q, "{map}: a needed {n} changed");
                    }
                    if p != q {
                        assert!(beat(gyaml(q)) == Beat::Blade || (gyaml(p) == sk::HANGING && gyaml(q) == sk::CEILING), "{map} got {}", gyaml(q));
                    }
                }
            }
            held_total += held.values().sum::<usize>();
            eprintln!("{map}: {groups} AI groups, counters {counters:?}, enemies kept because something needs them {held:?}");
        }
        assert!(held_total > 0);
    }

    const LOGIC_FOES: &[(&str, &str)] = &[
        ("Deku Baba", "Enemy_Dekubaba"),
        ("Keese", "Enemy_Keese"),
        ("Skulltula", "Enemy_Skulltula"),
        ("Stalfos", "Enemy_Stalfos"),
        ("Stalchild", "Enemy_Stalchild"),
        ("Wolfos", "Enemy_Wolfos"),
        ("Lizalfos", "Enemy_Lizalfos"),
        ("Dinolfos", "Enemy_Dinolfos"),
        ("Dodongo", "Enemy_Dodongo"),
        ("Baby Dodongo", "Enemy_BabyDodongo"),
        ("Octorok", "Enemy_Octorok"),
        ("Tektite", "Enemy_Tektite"),
        ("Leever", "Enemy_Leever"),
        ("ReDead", "Enemy_ReDead"),
        ("Redead", "Enemy_ReDead"),
        ("Gibdo", "Enemy_Gibdo"),
        ("Like Like", "Enemy_LikeLike"),
        ("Floormaster", "Enemy_Floormaster"),
        ("Wallmaster", "Enemy_Wallmaster"),
        ("Poe", "Enemy_Poe"),
        ("Big Poe", "Enemy_Poe_Big"),
        ("Moblin", "Enemy_Moblin"),
        ("Iron Knuckle", "Enemy_IronKnuckle"),
        ("Armos", "Enemy_Amos"),
        ("Beamos", "Enemy_Beamos"),
        ("Biri", "Enemy_Biri"),
        ("Bari", "Enemy_Bari"),
        ("Shell Blade", "Enemy_ShellBlade"),
        ("Spike", "Enemy_Spike"),
        ("Freezard", "Enemy_Freezard"),
        ("Anubis", "Enemy_Anubis"),
        ("Bubble", "Enemy_Bubble"),
        ("Guay", "Enemy_Guay"),
        ("Torch Slug", "Enemy_TorchSlug"),
        ("Shabom", "Enemy_Shabom"),
        ("Mad Scrub", "Enemy_Scrub"),
        ("Peahat", "Enemy_Peahat"),
    ];

    fn logic_keys(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        let mut es: Vec<std::path::PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        es.sort();
        for p in es {
            if p.is_dir() {
                logic_keys(&p, out);
                continue;
            }
            let t: String = std::fs::read_to_string(&p).unwrap();
            let f: String = p.file_name().unwrap().to_string_lossy().to_string();
            let mut block: bool = false;
            for l in t.lines() {
                let s: &str = l.trim();
                if s.starts_with("\"locations\"") || s.starts_with("\"events\"") {
                    block = true;
                    continue;
                }
                if s.starts_with('}') {
                    block = false;
                    continue;
                }
                if !block || !s.starts_with('"') {
                    continue;
                }
                let k: &str = s[1..].split('"').next().unwrap_or("");
                out.push((k.to_string(), f.clone()));
            }
        }
    }

    fn foe_events() -> Vec<(String, String, &'static str)> {
        let dir: std::path::PathBuf = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/logic/World");
        let mut keys: Vec<(String, String)> = Vec::new();
        logic_keys(&dir, &mut keys);
        let mut out: Vec<(String, String, &'static str)> = Vec::new();
        for (k, f) in keys {
            let mut best: Option<(&str, &'static str)> = None;
            for (n, g) in LOGIC_FOES {
                if k.starts_with(&format!("{n} ")) && best.is_none_or(|b| b.0.len() < n.len()) {
                    best = Some((n, g));
                }
            }
            if let Some((_, g)) = best {
                out.push((k, f, g));
            }
        }
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn the_logic_names_only_known_enemy_sources() {
        let found: Vec<(String, String, &'static str)> = foe_events();
        let names: Vec<String> = found.iter().map(|x| format!("{}|{}", x.0, x.1)).collect();
        assert_eq!(names, vec!["Big Poe Kill|Hyrule Field.json", "Deku Baba Nuts|Deku Tree.json", "Deku Baba Nuts|Forest Temple.json", "Deku Baba Nuts|Kokiri Forest.json", "Deku Baba Sticks|Deku Tree.json", "Deku Baba Sticks|Forest Temple.json", "Deku Baba Sticks|Kokiri Forest.json"]);
        for (_, _, g) in &found {
            assert!(SOURCES.contains(g) || horde::KINDS.iter().all(|k| !k.gyaml.starts_with(g) || class(k.gyaml).is_none()), "{g} is a logic source the randomizer may swap");
        }
    }

    #[test]
    fn no_enemy_the_logic_counts_on_changes_in_twenty_seeds() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let kinds: Vec<&'static str> = foe_events().into_iter().map(|x| x.2).collect();
        let mut babas: usize = 0;
        for f in files(&rf).unwrap() {
            if let Some(l) = rf.read_byml(&f).unwrap().root.get("Actors").and_then(|l| l.as_arr()) {
                babas += l.iter().filter(|a| gyaml(a).starts_with(SOURCES[0])).count();
            }
        }
        assert!(babas > 0);
        let mut total: usize = 0;
        for i in 0..20 {
            let seed: String = format!("logic-{i}");
            let all: Vec<(Out, Vec<Swap>)> = made(&mut rf, &none, &seed).unwrap();
            total += all.iter().map(|x| x.1.len()).sum::<usize>();
            for s in all.iter().flat_map(|x| x.1.iter()) {
                assert!(!kinds.iter().any(|g| s.from.starts_with(g)), "seed {seed}: {} {} {:x} became {}", s.map, s.from, s.hash, s.to);
            }
        }
        assert!(total > 0);
        eprintln!("{babas} Deku Babas placed, {total} swaps over 20 seeds, none of {kinds:?}");
    }

    const LOGIC_MAPS: &[(&str, &str)] = &[("Deku Tree.json", "InsideTheDekuTree"), ("Forest Temple.json", "ForestTemple"), ("Kokiri Forest.json", "KokiriForest")];

    #[test]
    fn in_all_kinds_no_deku_baba_changes_on_a_map_whose_logic_counts_on_one_in_twenty_seeds() {
        let found: Vec<(String, String, &'static str)> = foe_events().into_iter().filter(|x| x.2 == SOURCES[0]).collect();
        let mut maps: Vec<&str> = Vec::new();
        for (k, f, _) in &found {
            let m: &str = LOGIC_MAPS.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or_else(|| panic!("{k} in {f}: no map for this logic file"));
            maps.push(m);
        }
        maps.sort();
        maps.dedup();
        let mut want: Vec<&str> = SOURCE_MAPS.to_vec();
        want.sort();
        assert_eq!(maps, want, "the logic's Deku Baba maps and SOURCE_MAPS differ");
        assert!(ALL_SOURCES.iter().all(|g| g.starts_with(SOURCES[0])));
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut babas: usize = 0;
        for f in files(&rf).unwrap() {
            if horde::map_of(&f).is_none_or(|m| !maps.iter().any(|p| m.starts_with(p))) {
                continue;
            }
            if let Some(l) = rf.read_byml(&f).unwrap().root.get("Actors").and_then(|l| l.as_arr()) {
                babas += l.iter().filter(|a| gyaml(a).starts_with(SOURCES[0])).count();
            }
        }
        assert!(babas > 0);
        let (mut total, mut rooms, mut there): (usize, usize, usize) = (0, 0, 0);
        for i in 0..20 {
            let seed: String = format!("logic-all-{i}");
            let all: Vec<(Out, Vec<Swap>)> = made_as(&mut rf, &none, &seed, Mode::All.share(), Mode::All).unwrap();
            for s in all.iter().flat_map(|x| x.1.iter()) {
                total += 1;
                let on: bool = maps.iter().any(|p| s.map.starts_with(p));
                there += usize::from(on);
                assert!(!on || !s.from.starts_with(SOURCES[0]), "seed {seed}: {} {} {:x} became {}", s.map, s.from, s.hash, s.to);
            }
            for c in crate::difficulty::gate_plan::plan_for(&seed, Mode::All).unwrap() {
                rooms += 1;
                assert!(!maps.iter().any(|p| c.map.starts_with(p)) || !c.from.starts_with(SOURCES[0]), "seed {seed}: kill room {} {:x} {} became {}", c.map, c.hash, c.from, c.to);
            }
        }
        assert!(total > 0 && there > 0);
        eprintln!("{babas} Deku Babas placed on {maps:?}; in All over 20 seeds {total} swaps ({there} on those maps) and {rooms} kill-room changes, no Deku Baba among them");
    }
    #[test]
    fn the_staged_forest_temple_keeps_every_deku_baba() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut was: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for f in files(&rf).unwrap() {
            if !f.contains("ForestTemple") {
                continue;
            }
            if let Some(l) = rf.read_byml(&f).unwrap().root.get("Actors").and_then(|l| l.as_arr()) {
                let hs: Vec<u64> = l.iter().filter(|a| gyaml(a).starts_with(SOURCES[0])).filter_map(hash_of).collect();
                was.insert(f, hs);
            }
        }
        let placed: usize = was.values().map(|v| v.len()).sum();
        assert!(placed >= 2, "{placed}");
        let alone: crate::difficulty::Opts = crate::difficulty::Opts { mix: Mix::PureRandom, ..crate::difficulty::Opts::default() };
        let more: crate::difficulty::Opts = crate::difficulty::Opts { mix: Mix::PureRandom, extra: 100, ..crate::difficulty::Opts::default() };
        let (mut read, mut left): (usize, usize) = (0, 0);
        for i in 0..20 {
            let seed: String = format!("logic-{i}");
            let mut notes: Vec<String> = Vec::new();
            let on: &crate::difficulty::Opts = if i < 15 { &alone } else { &more };
            let outs: Vec<Out> = crate::difficulty::stage_noted(&mut rf, on, &none, &seed, &mut notes).unwrap();
            assert!(!outs.is_empty());
            for (f, hs) in &was {
                let Some(o) = outs.iter().find(|o| &o.path == f) else {
                    left += hs.len();
                    continue;
                };
                let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                let l: &[Node] = now.root.get("Actors").unwrap().as_arr().unwrap();
                for h in hs {
                    let a: &Node = l.iter().find(|a| hash_of(a) == Some(*h)).unwrap();
                    assert!(gyaml(a).starts_with(SOURCES[0]), "seed {seed}: {f} {h:x} is now a {}", gyaml(a));
                    read += 1;
                }
            }
        }
        eprintln!("{placed} Deku Babas placed in the Forest Temple; over 20 seeds (15 with the randomizer alone, 5 with More enemies 2x as well) {read} were read back as Deku Babas from a staged map file and {left} were in a file the mod leaves as the game's");
        assert_eq!(read + left, placed * 20);
        assert!(read >= placed, "{read}");
    }

    #[test]
    fn the_same_ground_option_writes_what_it_wrote_before_on_twenty_seeds() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut got: BTreeMap<String, String> = BTreeMap::new();
        for i in 0..20 {
            let seed: String = format!("pin-{i}");
            let all: Vec<(Out, Vec<Swap>)> = made(&mut rf, &none, &seed).unwrap();
            let mut h: u64 = 0xCBF2_9CE4_8422_2325;
            for (o, _) in &all {
                for b in o.path.as_bytes().iter().chain(o.z.iter()) {
                    h ^= *b as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01B3);
                }
            }
            got.insert(seed, format!("{} {} {h:016x}", all.len(), all.iter().map(|x| x.1.len()).sum::<usize>()));
        }
        crate::slice::pins::verify("enemy_randomizer_same_ground", &got);
    }

    #[test]
    fn all_kinds_lifts_the_two_stalfos_rows_and_nothing_else_of_the_keep_list() {
        for m in ["ForestTemple", "ShadowTemple_Level_Room_B3FB4F_J"] {
            assert!(kept_in(m, "Enemy_Stalfos", false) && kept(m, "Enemy_Stalfos"));
            assert!(!kept_in(m, "Enemy_Stalfos", true));
        }
        assert!(kept_in("ShadowTemple", "Enemy_Gibdo", false) && kept_in("ShadowTemple", "Enemy_Gibdo", true));
        for (m, k) in KEEP.iter().filter(|r| !ALL_LIFTED.contains(r)) {
            assert!(kept_in(m, k, true) && kept_in(m, k, false), "{m} {k}");
        }
        assert_eq!(KEEP.iter().filter(|r| ALL_LIFTED.contains(r)).count(), 2);
        assert_eq!(kept_in("FireTemple", "Enemy_Stalfos", true), kept("FireTemple", "Enemy_Stalfos"));
    }

    #[test]
    fn every_enemy_mix_builds_on_the_game_draws_from_the_bag_and_ranks_in_order() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: &crate::difficulty::enemy_data::Data = crate::difficulty::enemy_data::data().unwrap();
        let rank = |g: &str| -> f64 { d.rank(g).unwrap_or(mx::NO_RANK) as f64 };
        let mut means: Vec<(Mix, f64)> = Vec::new();
        for (name, m) in mx::MIXES {
            let (mut n, mut sum, mut off_by): (usize, f64, usize) = (0, 0.0, 0);
            for mode in [Mode::Ground, Mode::All] {
                let all: Vec<(Out, Vec<Swap>)> = made_mixed(&mut rf, &none, "mix-0", mode.share(), mode, *m, false).unwrap();
                let plan: Vec<crate::difficulty::gate_plan::Change> = if mode.gated() { crate::difficulty::gate_plan::plan_with("mix-0", mode, *m).unwrap() } else { Vec::new() };
                let mut per: BTreeMap<String, Map<String, i64>> = BTreeMap::new();
                for (from, to, map) in all.iter().flat_map(|x| x.1.iter()).map(|s| (&s.from, &s.to, &s.map)).chain(plan.iter().map(|c| (&c.from, &c.to, &c.map))) {
                    assert!(d.can_be_placed(to), "{name} {mode:?}: drew {to} on {map}");
                    n += 1;
                    sum += rank(to);
                    let e: &mut Map<String, i64> = per.entry(map.clone()).or_default();
                    *e.entry(from.clone()).or_insert(0) += 1;
                    *e.entry(to.clone()).or_insert(0) -= 1;
                }
                off_by += per.values().flat_map(|e| e.values()).map(|v| v.unsigned_abs() as usize).sum::<usize>();
            }
            println!("MIX {name}: {n} changed, mean rank {:.2}, kinds out of balance {off_by}", sum / n.max(1) as f64);
            assert!(n > 0 || *m == Mix::Shuffle, "{name}");
            if *m == Mix::Shuffle {
                assert!(off_by * 10 <= n, "{name}: {off_by} of {n} out of balance");
            }
            means.push((*m, sum / n.max(1) as f64));
        }
        let at = |m: Mix| -> f64 { means.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or(0.0) };
        assert!(at(Mix::Easier) < at(Mix::PureRandom) && at(Mix::PureRandom) < at(Mix::Harder) && at(Mix::Harder) < at(Mix::Nightmare), "{means:?}");
    }

    #[test]
    #[ignore = "reads the game files and builds the swap plan for 20 seeds and 5 mixes"]
    fn census_twenty_seeds_before() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let seeds: usize = std::env::var("OOTRR_ENEMY_CENSUS_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        let mixes: [(&str, Mix); 5] = [("random", Mix::PureRandom), ("shuffle", Mix::Shuffle), ("easier", Mix::Easier), ("harder", Mix::Harder), ("nightmare", Mix::Nightmare)];
        let mut out: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        for (name, m) in mixes {
            let mut counts: Vec<usize> = Vec::new();
            let mut kinds: Vec<usize> = Vec::new();
            let mut ranks: Vec<f64> = Vec::new();
            let mut off: Vec<usize> = Vec::new();
            let mut unmatched: usize = 0;
            let per: &mut BTreeMap<String, u32> = out.entry(name.to_string()).or_default();
            for i in 0..seeds {
                let seed: String = format!("census-{i}");
                let t: std::time::Instant = std::time::Instant::now();
                let all: Vec<(Out, Vec<Swap>)> = made_mixed(&mut rf, &none, &seed, Mode::All.share(), Mode::All, m, true).unwrap();
                let plan: Vec<crate::difficulty::gate_plan::Change> = crate::difficulty::gate_plan::plan_every(&seed, Mode::All, m, true).unwrap();
                let rows: Vec<(&String, u64, &String, &String)> = all.iter().flat_map(|x| x.1.iter()).map(|s| (&s.map, s.hash, &s.from, &s.to)).chain(plan.iter().map(|c| (&c.map, c.hash, &c.from, &c.to))).collect();
                let mut seen: Set<&str> = Set::new();
                let mut sum: f64 = 0.0;
                let mut bal: BTreeMap<&String, Map<&String, i64>> = BTreeMap::new();
                for (map, h, from, to) in &rows {
                    let id: String = match d.at_hash(*h).into_iter().find(|p| &p.map == *map).or_else(|| d.by_hash(*h)) {
                        Some(p) => p.id.clone(),
                        None => {
                            unmatched += 1;
                            format!("{map}:{h:x}")
                        }
                    };
                    *per.entry(id).or_insert(0) += 1;
                    seen.insert(to.as_str());
                    sum += d.rank(to).unwrap_or(mx::NO_RANK) as f64;
                    let e: &mut Map<&String, i64> = bal.entry(*map).or_default();
                    *e.entry(*from).or_insert(0) += 1;
                    *e.entry(*to).or_insert(0) -= 1;
                }
                counts.push(rows.len());
                kinds.push(seen.len());
                ranks.push(sum / rows.len().max(1) as f64);
                off.push(bal.values().flat_map(|e| e.values()).map(|v| v.unsigned_abs() as usize).sum::<usize>());
                println!("CENSUS {name} {seed}: {} changed, {} kinds, {:.1}s", rows.len(), seen.len(), t.elapsed().as_secs_f64());
            }
            let n: f64 = seeds.max(1) as f64;
            println!(
                "CENSUS-ROW {name}: changed mean {:.1} min {} max {}, distinct kinds mean {:.1}, mean rank {:.2}, shuffle kinds out of balance mean {:.1}, placements ever changed {}, no data placement {unmatched}",
                counts.iter().sum::<usize>() as f64 / n,
                counts.iter().min().copied().unwrap_or(0),
                counts.iter().max().copied().unwrap_or(0),
                kinds.iter().sum::<usize>() as f64 / n,
                ranks.iter().sum::<f64>() / n,
                off.iter().sum::<usize>() as f64 / n,
                per.len()
            );
        }
        if let Ok(dir) = std::env::var("OOTRR_ENEMY_CENSUS_OUT") {
            let body: Vec<String> = out.iter().map(|(m, p)| format!("  {m:?}: {{{}}}", p.iter().map(|(k, v)| format!("{k:?}: {v}")).collect::<Vec<String>>().join(", "))).collect();
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join("before.json"), format!("{{\n{}\n}}\n", body.join(",\n"))).unwrap();
        }
    }

    #[test]
    fn every_miniboss_kind_but_dark_link_is_not_ready_and_says_why() {
        let d: &crate::difficulty::enemy_data::Data = crate::difficulty::enemy_data::data().unwrap();
        let minis: Vec<&str> = d.kinds.keys().map(|k| k.as_str()).filter(|k| k.starts_with(MINIBOSS)).collect();
        println!("{} miniboss kinds: {minis:?}", minis.len());
        assert!(minis.len() >= 10, "{minis:?}");
        for k in &minis {
            let why: Option<&str> = not_ready(k);
            assert_eq!(why.is_none(), *k == "Enemy_MiddleBoss_DarkLink", "{k}");
            assert!(why.is_none_or(|w| !w.is_empty()), "{k}");
            assert_eq!(d.can_be_placed(k), why.is_none() && *k != "Enemy_MiddleBoss_DarkLink", "{k}");
        }
        assert!(NOT_READY.iter().all(|n| n.0.starts_with(MINIBOSS) && minis.iter().any(|k| k.starts_with(n.0))));
        assert!(not_ready("Enemy_Lizalfos").is_none() && not_ready("Enemy_IronKnuckle_Silver").is_none());
    }
}
