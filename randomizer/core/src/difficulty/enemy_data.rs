use std::collections::{BTreeMap as Tree, HashMap as Map};
use std::sync::OnceLock as Once;

use crate::error::{Error as E, Res};
use crate::json::{self as js, Json as J};

pub const KINDS: &str = include_str!("../../../../data/enemy_kinds.json");
pub const PLACEMENTS: &str = include_str!("../../../../data/enemy_placements.json");
pub const GATES: &str = include_str!("../../../../data/gates.json");
pub const RANKS: &str = include_str!("../../../../data/enemy_difficulty_ranks.json");
pub const KINDS_FILE: &str = "data/enemy_kinds.json";
pub const PLACEMENTS_FILE: &str = "data/enemy_placements.json";
pub const GATES_FILE: &str = "data/gates.json";
pub const RANKS_FILE: &str = "data/enemy_difficulty_ranks.json";
pub const RANK_MIN: u8 = 1;
pub const RANK_MAX: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Floor,
    Ceiling,
    Wall,
    Air,
    WaterSurface,
    Underwater,
    Sand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    Walks,
    Hops,
    Flies,
    Swims,
    Hangs,
    Burrows,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Vanilla,
    Custom,
    Extra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Child,
    Adult,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Enemy,
    Boss,
    Scrub,
    GoldSkulltula,
    DreamWorld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Gate,
    Counter,
    FlowName,
    SaveFlag,
    ActorLink,
    Event,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    KillAll,
    Counter,
    Timed,
    Event,
    SilverRupees,
}

pub const ANCHORS: &[(&str, Anchor)] = &[
    ("floor", Anchor::Floor),
    ("ceiling", Anchor::Ceiling),
    ("wall", Anchor::Wall),
    ("air", Anchor::Air),
    ("water_surface", Anchor::WaterSurface),
    ("underwater", Anchor::Underwater),
    ("sand", Anchor::Sand),
];
pub const MOVES: &[(&str, Movement)] = &[
    ("walks", Movement::Walks),
    ("hops", Movement::Hops),
    ("flies", Movement::Flies),
    ("swims", Movement::Swims),
    ("hangs", Movement::Hangs),
    ("burrows", Movement::Burrows),
    ("fixed", Movement::Fixed),
];
pub const KIND_SOURCES: &[(&str, Source)] = &[("vanilla", Source::Vanilla), ("custom", Source::Custom)];
pub const PLACE_SOURCES: &[(&str, Source)] = &[("vanilla", Source::Vanilla), ("extra", Source::Extra)];
pub const AGES: &[(&str, Age)] = &[("child", Age::Child), ("adult", Age::Adult), ("both", Age::Both)];
pub const SCOPES: &[(&str, Scope)] = &[
    ("enemy", Scope::Enemy),
    ("boss", Scope::Boss),
    ("scrub", Scope::Scrub),
    ("gold_skulltula", Scope::GoldSkulltula),
    ("dream_world", Scope::DreamWorld),
];
pub const LINKS: &[(&str, Link)] = &[
    ("gate", Link::Gate),
    ("counter", Link::Counter),
    ("flow_name", Link::FlowName),
    ("save_flag", Link::SaveFlag),
    ("actor_link", Link::ActorLink),
    ("event", Link::Event),
];
pub const WAITS: &[(&str, Wait)] = &[
    ("kill_all", Wait::KillAll),
    ("counter", Wait::Counter),
    ("timed", Wait::Timed),
    ("event", Wait::Event),
    ("silver_rupees", Wait::SilverRupees),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub clear_radius: Option<f64>,
    pub headroom: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub radius: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bag {
    pub is_in: bool,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub id: String,
    pub name: String,
    pub source: Source,
    pub base: Option<String>,
    pub family: String,
    pub soul: Option<String>,
    pub can_kill: Option<String>,
    pub movement: Option<Movement>,
    pub anchors: Vec<Anchor>,
    pub body: Option<Body>,
    pub scale: Option<Sizes>,
    pub needs: Option<Space>,
    pub spawns_alone: Option<bool>,
    pub companions: Vec<String>,
    pub max_per_room: Option<u32>,
    pub drops: Option<String>,
    pub outputs: Option<Vec<String>>,
    pub bag: Bag,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub anchor: Anchor,
    pub space: Space,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub pos: [f64; 3],
    pub anchor: Anchor,
    pub distance: f64,
    pub space: Space,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub offers: Vec<Offer>,
    pub floor_drop: Option<f64>,
    pub water_depth: Option<f64>,
    pub nearest_open: Option<Open>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub link: Link,
    pub target: String,
    pub reads: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Keep {
    pub why: String,
    pub by: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub id: String,
    pub hash: Option<u64>,
    pub source: Source,
    pub setting: Option<String>,
    pub shuffle: bool,
    pub map: String,
    pub room: Option<i64>,
    pub age: Age,
    pub kind: String,
    pub scale: Option<f64>,
    pub scope: Scope,
    pub pos: [f64; 3],
    pub rot_y: f64,
    pub spot: Option<Spot>,
    pub attachments: Vec<Attachment>,
    pub drop: Option<String>,
    pub keep: Option<Keep>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opens {
    pub locations: Vec<String>,
    pub exits: Vec<String>,
    pub entries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Watch {
    pub placement: String,
    pub reads: Vec<String>,
    pub counted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub id: String,
    pub map: String,
    pub room: Option<i64>,
    pub wait: Wait,
    pub module: Option<String>,
    pub locks_player_in: Option<bool>,
    pub timed: bool,
    pub opens: Option<Opens>,
    pub watches: Vec<Watch>,
    pub requires: Option<String>,
    pub pattern: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rank {
    pub name: String,
    pub rank: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Data {
    pub kinds: Tree<String, Kind>,
    pub placements: Vec<Placement>,
    pub gates: Tree<String, Gate>,
    pub ranks: Tree<String, Rank>,
    ids: Map<String, usize>,
    keeps: Map<u64, usize>,
}

fn bad(w: &str, f: &str, what: &str) -> E {
    E::Msg(format!("enemy data: {w}: field {f} {what}"))
}

fn field<'a>(j: &'a J, w: &str, f: &str) -> Res<&'a J> {
    j.get(f).ok_or_else(|| bad(w, f, "is missing"))
}

fn maybe<T>(j: &J, w: &str, f: &str, p: impl Fn(&J) -> Option<T>, want: &str) -> Res<Option<T>> {
    let v: &J = field(j, w, f)?;
    if matches!(v, J::Null) {
        return Ok(None);
    }
    p(v).map(Some).ok_or_else(|| bad(w, f, &format!("is not {want}")))
}

fn must<T>(j: &J, w: &str, f: &str, p: impl Fn(&J) -> Option<T>, want: &str) -> Res<T> {
    maybe(j, w, f, p, want)?.ok_or_else(|| bad(w, f, &format!("is null, wanted {want}")))
}

fn text(v: &J) -> Option<String> {
    v.as_str().map(|s| s.to_string())
}

fn num(v: &J) -> Option<f64> {
    v.as_f64()
}

fn or_null<T>(v: &J, p: impl Fn(&J) -> Option<T>) -> Option<Option<T>> {
    if matches!(v, J::Null) { Some(None) } else { p(v).map(Some) }
}

fn texts(v: &J) -> Option<Vec<String>> {
    v.as_arr()?.iter().map(text).collect()
}

fn word<T: Copy>(t: &'static [(&'static str, T)]) -> impl Fn(&J) -> Option<T> {
    move |v: &J| -> Option<T> {
        let s: &str = v.as_str()?;
        t.iter().find(|(n, _)| *n == s).map(|(_, x)| *x)
    }
}

fn vec3(v: &J) -> Option<[f64; 3]> {
    match v.as_arr()? {
        [x, y, z] => Some([x.as_f64()?, y.as_f64()?, z.as_f64()?]),
        _ => None,
    }
}

fn space(v: &J) -> Option<Space> {
    Some(Space { clear_radius: or_null(v.get("clear_radius")?, num)?, headroom: or_null(v.get("headroom")?, num)? })
}

fn offer(v: &J) -> Option<Offer> {
    Some(Offer { anchor: word(ANCHORS)(v.get("anchor")?)?, space: space(v)? })
}

fn open(v: &J) -> Option<Open> {
    Some(Open { pos: vec3(v.get("pos")?)?, anchor: word(ANCHORS)(v.get("anchor")?)?, distance: v.get("distance")?.as_f64()?, space: space(v)? })
}

fn spot(v: &J) -> Option<Spot> {
    let offers: Vec<Offer> = v.get("offers")?.as_arr()?.iter().map(offer).collect::<Option<Vec<Offer>>>()?;
    Some(Spot { offers, floor_drop: or_null(v.get("floor_drop")?, num)?, water_depth: or_null(v.get("water_depth")?, num)?, nearest_open: or_null(v.get("nearest_open")?, open)? })
}

fn attachment(v: &J) -> Option<Attachment> {
    Some(Attachment { link: word(LINKS)(v.get("type")?)?, target: text(v.get("ref")?)?, reads: texts(v.get("reads")?)? })
}

fn watch(v: &J) -> Option<Watch> {
    Some(Watch { placement: text(v.get("placement")?)?, reads: texts(v.get("reads")?)?, counted: v.get("counted")?.as_bool()? })
}

fn bag(v: &J) -> Option<Bag> {
    let why: Option<String> = match v.get("why") {
        None => None,
        Some(x) => or_null(x, text)?,
    };
    Some(Bag { is_in: v.get("in")?.as_bool()?, why })
}

fn entries<'a>(j: &'a J, file: &str) -> Res<&'a [(String, J)]> {
    j.as_obj().ok_or_else(|| E::Msg(format!("enemy data: {file}: the top level is not an object")))
}

fn parsed(t: &str, file: &str) -> Res<J> {
    js::parse(t).map_err(|e| E::Msg(format!("enemy data: {file}: {e}")))
}

fn kind(id: &str, j: &J) -> Res<Kind> {
    let w: String = format!("{KINDS_FILE} {id}");
    let w: &str = &w;
    let bag: Bag = must(j, w, "bag", bag, "an object with in (true or false) and why")?;
    if !bag.is_in && bag.why.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(bad(w, "bag", "is out with no why"));
    }
    Ok(Kind {
        id: id.to_string(),
        name: must(j, w, "name", text, "text")?,
        source: must(j, w, "source", word(KIND_SOURCES), "vanilla or custom")?,
        base: maybe(j, w, "base", text, "text")?,
        family: must(j, w, "family", text, "text")?,
        soul: maybe(j, w, "soul", text, "text")?,
        can_kill: maybe(j, w, "can_kill", text, "text")?,
        movement: maybe(j, w, "movement", word(MOVES), "a movement")?,
        anchors: must(j, w, "anchors", |v: &J| v.as_arr()?.iter().map(word(ANCHORS)).collect(), "a list of anchors")?,
        body: maybe(j, w, "body", |v: &J| Some(Body { radius: v.get("radius")?.as_f64()?, height: v.get("height")?.as_f64()? }), "an object with radius and height")?,
        scale: maybe(j, w, "scale", |v: &J| Some(Sizes { min: v.get("min")?.as_f64()?, max: v.get("max")?.as_f64()? }), "an object with min and max")?,
        needs: maybe(j, w, "needs", space, "an object with clear_radius and headroom")?,
        spawns_alone: maybe(j, w, "spawns_alone", J::as_bool, "true or false")?,
        companions: must(j, w, "companions", texts, "a list of text")?,
        max_per_room: maybe(j, w, "max_per_room", |v: &J| v.as_i64().and_then(|n| u32::try_from(n).ok()), "a whole number")?,
        drops: maybe(j, w, "drops", text, "text")?,
        outputs: maybe(j, w, "outputs", texts, "a list of text")?,
        bag,
    })
}

fn placement(i: usize, j: &J) -> Res<Placement> {
    let id: String = must(j, &format!("{PLACEMENTS_FILE} entry {i}"), "id", text, "text")?;
    let w: String = format!("{PLACEMENTS_FILE} {id}");
    let w: &str = &w;
    Ok(Placement {
        hash: maybe(j, w, "hash", |v: &J| u64::from_str_radix(v.as_str()?, 16).ok(), "a hex hash")?,
        source: must(j, w, "source", word(PLACE_SOURCES), "vanilla or extra")?,
        setting: maybe(j, w, "setting", text, "text")?,
        shuffle: must(j, w, "shuffle", J::as_bool, "true or false")?,
        map: must(j, w, "map", text, "text")?,
        room: maybe(j, w, "room", J::as_i64, "a whole number")?,
        age: must(j, w, "age", word(AGES), "child, adult or both")?,
        kind: must(j, w, "kind", text, "text")?,
        scale: maybe(j, w, "scale", num, "a number")?,
        scope: must(j, w, "scope", word(SCOPES), "a scope")?,
        pos: must(j, w, "pos", vec3, "three numbers")?,
        rot_y: must(j, w, "rot_y", num, "a number")?,
        spot: maybe(j, w, "spot", spot, "a spot (offers, floor_drop, water_depth, nearest_open)")?,
        attachments: must(j, w, "attachments", |v: &J| v.as_arr()?.iter().map(attachment).collect(), "a list of attachments")?,
        drop: must(j, w, "drop", |v: &J| or_null(v.get("location")?, text), "an object with location")?,
        keep: keep(j, w)?,
        id,
    })
}

fn keep(j: &J, w: &str) -> Res<Option<Keep>> {
    let Some(v) = j.get("keep") else {
        return Ok(None);
    };
    let line = |f: &str| -> Option<String> { v.get(f)?.as_str().map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| s.to_string()) };
    match (line("why"), line("by")) {
        (Some(why), Some(by)) => Ok(Some(Keep { why, by })),
        _ => Err(bad(w, "keep", "is not an object with a why and a by, both text")),
    }
}

fn gate(id: &str, j: &J) -> Res<Gate> {
    let w: String = format!("{GATES_FILE} {id}");
    let w: &str = &w;
    Ok(Gate {
        id: id.to_string(),
        map: must(j, w, "map", text, "text")?,
        room: maybe(j, w, "room", J::as_i64, "a whole number")?,
        wait: must(j, w, "type", word(WAITS), "a gate type")?,
        module: maybe(j, w, "module", text, "text")?,
        locks_player_in: maybe(j, w, "locks_player_in", J::as_bool, "true or false")?,
        timed: must(j, w, "timed", J::as_bool, "true or false")?,
        opens: maybe(j, w, "opens", |v: &J| Some(Opens { locations: texts(v.get("locations")?)?, exits: texts(v.get("exits")?)?, entries: texts(v.get("entries")?)? }), "null (not traced) or an object with locations, exits and entries")?,
        watches: must(j, w, "watches", |v: &J| v.as_arr()?.iter().map(watch).collect(), "a list of watched placements")?,
        requires: maybe(j, w, "requires", text, "text")?,
        pattern: maybe(j, w, "pattern", text, "text")?,
    })
}

fn rank(id: &str, j: &J) -> Res<Rank> {
    let w: String = format!("{RANKS_FILE} {id}");
    let w: &str = &w;
    let want: String = format!("a whole number from {RANK_MIN} to {RANK_MAX}");
    let r: u8 = must(j, w, "rank", |v: &J| v.as_i64().and_then(|n| u8::try_from(n).ok()).filter(|n| (RANK_MIN..=RANK_MAX).contains(n)), &want)?;
    Ok(Rank { name: must(j, w, "name", text, "text")?, rank: r })
}

fn roomy(s: &Space, n: &Space, scale: f64) -> bool {
    let ok = |a: Option<f64>, b: Option<f64>| -> bool { matches!((a, b), (Some(a), Some(b)) if a >= b * scale) };
    ok(s.clear_radius, n.clear_radius) && ok(s.headroom, n.headroom)
}

pub fn fits_at(k: &Kind, s: Option<&Spot>, scale: f64) -> bool {
    let (Some(n), Some(s)) = (k.needs.as_ref(), s) else {
        return false;
    };
    let takes = |a: Anchor, sp: &Space| -> bool { k.anchors.contains(&a) && roomy(sp, n, scale) };
    s.offers.iter().any(|o| takes(o.anchor, &o.space)) || s.nearest_open.as_ref().is_some_and(|o| takes(o.anchor, &o.space))
}

pub fn fits(k: &Kind, p: &Placement) -> bool {
    fits_at(k, p.spot.as_ref(), 1.0)
}

pub const FLOW_WHY: &str = "an event flow or a logic module names the old kind or its placed name";
pub const OWN_EVENT_WHY: &str = "a key of the old kind's own starts an event";
pub const OWN_FLAG_WHY: &str = "a saved flag with no read: the old kind's own key or the placement's Presence, and nothing says it is the Presence";

pub fn reads_met(k: &Kind, p: &Placement) -> Result<(), String> {
    let has: &[String] = k.outputs.as_deref().unwrap_or(&[]);
    for a in p.attachments.iter().filter(|a| matches!(a.link, Link::Event | Link::SaveFlag | Link::ActorLink)) {
        let miss: Vec<&str> = a.reads.iter().filter(|r| !has.contains(r)).map(|r| r.as_str()).collect();
        if !miss.is_empty() {
            return Err(format!("{} reads {} from {}, which {} does not give", a.target, miss.join(", "), p.kind, k.id));
        }
    }
    Ok(())
}

pub fn stands_in(k: &Kind, p: &Placement) -> Result<(), String> {
    stands_in_with(k, p, &|_: &str| false)
}

pub fn stands_in_with(k: &Kind, p: &Placement, presence: &dyn Fn(&str) -> bool) -> Result<(), String> {
    for a in &p.attachments {
        let plain: bool = a.reads.is_empty() && !a.target.contains('/');
        let why: Option<&str> = match a.link {
            Link::FlowName => Some(FLOW_WHY),
            Link::Event if plain => Some(OWN_EVENT_WHY),
            Link::SaveFlag if a.reads.is_empty() && !presence(&a.target) => Some(OWN_FLAG_WHY),
            _ => None,
        };
        if let Some(w) = why {
            return Err(format!("{}: {w}", a.target));
        }
    }
    reads_met(k, p)
}

pub fn data() -> Res<&'static Data> {
    static D: Once<Result<Data, String>> = Once::new();
    match D.get_or_init(|| Data::parse(KINDS, PLACEMENTS, GATES, RANKS).map_err(|e| e.to_string())) {
        Ok(d) => Ok(d),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

impl Data {
    pub fn parse(kinds: &str, placements: &str, gates: &str, ranks: &str) -> Res<Data> {
        let mut d: Data = Data::default();
        let kj: J = parsed(kinds, KINDS_FILE)?;
        for (id, j) in entries(&kj, KINDS_FILE)? {
            d.kinds.insert(id.clone(), kind(id, j)?);
        }
        let pj: J = parsed(placements, PLACEMENTS_FILE)?;
        let list: &[J] = pj.as_arr().ok_or_else(|| E::Msg(format!("enemy data: {PLACEMENTS_FILE}: the top level is not a list")))?;
        for (i, j) in list.iter().enumerate() {
            let p: Placement = placement(i, j)?;
            if !d.kinds.contains_key(&p.kind) {
                return Err(bad(&format!("{PLACEMENTS_FILE} {}", p.id), "kind", &format!("{} is not in {KINDS_FILE}", p.kind)));
            }
            if d.ids.insert(p.id.clone(), d.placements.len()).is_some() {
                return Err(bad(&format!("{PLACEMENTS_FILE} {}", p.id), "id", "occurs twice"));
            }
            if p.keep.is_some() {
                let h: u64 = p.hash.ok_or_else(|| bad(&format!("{PLACEMENTS_FILE} {}", p.id), "keep", "is on a placement with no hash"))?;
                if d.keeps.insert(h, d.placements.len()).is_some() {
                    return Err(bad(&format!("{PLACEMENTS_FILE} {}", p.id), "keep", "is on a hash another kept placement has"));
                }
            }
            d.placements.push(p);
        }
        let gj: J = parsed(gates, GATES_FILE)?;
        for (id, j) in entries(&gj, GATES_FILE)? {
            let g: Gate = gate(id, j)?;
            if let Some(m) = g.watches.iter().find(|m| !d.ids.contains_key(&m.placement)) {
                return Err(bad(&format!("{GATES_FILE} {id}"), "watches", &format!("names {}, not in {PLACEMENTS_FILE}", m.placement)));
            }
            d.gates.insert(id.clone(), g);
        }
        let rj: J = parsed(ranks, RANKS_FILE)?;
        for (id, j) in entries(&rj, RANKS_FILE)? {
            d.ranks.insert(id.clone(), rank(id, j)?);
        }
        Ok(d)
    }

    pub fn kind(&self, id: &str) -> Option<&Kind> {
        self.kinds.get(id)
    }

    pub fn placement(&self, id: &str) -> Option<&Placement> {
        self.ids.get(id).map(|i| &self.placements[*i])
    }

    pub fn keep(&self, h: u64) -> Option<&Keep> {
        self.keeps.get(&h).and_then(|i| self.placements[*i].keep.as_ref())
    }

    pub fn kept(&self) -> Vec<&Placement> {
        self.placements.iter().filter(|p| p.keep.is_some()).collect()
    }

    pub fn gate(&self, id: &str) -> Option<&Gate> {
        self.gates.get(id)
    }

    pub fn fits(&self, kind: &str, placement: &str) -> bool {
        self.kind(kind).zip(self.placement(placement)).is_some_and(|(k, p)| fits(k, p))
    }

    pub fn in_bag(&self, kind: &str) -> bool {
        self.kind(kind).is_some_and(|k| k.bag.is_in)
    }

    pub fn bag(&self) -> Vec<&Kind> {
        self.kinds.values().filter(|k| k.bag.is_in).collect()
    }

    pub fn rank(&self, kind: &str) -> Option<u8> {
        self.ranks.get(kind).map(|r| r.rank)
    }

    pub fn unmatched_ranks(&self) -> Vec<&str> {
        self.ranks.keys().filter(|k| !self.kinds.contains_key(*k)).map(|k| k.as_str()).collect()
    }

    pub fn self_misfits(&self) -> Vec<&Placement> {
        self.placements
            .iter()
            .filter(|p| p.scope == Scope::Enemy)
            .filter(|p| self.kind(&p.kind).is_some_and(|k| !fits_at(k, p.spot.as_ref(), p.scale.unwrap_or(1.0))))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::swap_fit as sf;

    use crate::difficulty::{gate_kills as gk, gate_scan as gs};

    const USER_WHY: &str = "linked parts (rail, chair) are not carried yet (the user, 3 Dec 2026)";
    const BAG: &[&str] = &[
        "Enemy_Amos",
        "Enemy_BabyDodongo",
        "Enemy_Beamos",
        "Enemy_Biri",
        "Enemy_Bubble_Green",
        "Enemy_Bubble_Red",
        "Enemy_Dekubaba",
        "Enemy_Dinolfos",
        "Enemy_Dodongo",
        "Enemy_Floormaster",
        "Enemy_Guay_Fixed",
        "Enemy_Keese",
        "Enemy_Keese_Fire",
        "Enemy_Keese_Ice",
        "Enemy_Leever_Fixed",
        "Enemy_Leever_Gate",
        "Enemy_LikeLike",
        "Enemy_Lizalfos",
        "Enemy_Octorok",
        "Enemy_Poe",
        "Enemy_ReDead",
        "Enemy_Shabom_AlwaysRespawn",
        "Enemy_Skulltula",
        "Enemy_Stalfos",
        "Enemy_Tektite_Blue",
        "Enemy_Tektite_Red",
        "Enemy_TorchSlug",
        "Enemy_Wallmaster",
        "Enemy_Wolfos",
    ];
    const KIND: &str = r#"{"name": "K", "source": "vanilla", "base": null, "family": "K", "soul": null, "can_kill": null, "movement": "walks", "anchors": ["floor"], "body": null, "scale": null, "needs": {"clear_radius": 1.0, "headroom": 2.0}, "spawns_alone": true, "companions": [], "max_per_room": null, "drops": null, "outputs": null, "bag": BAG}"#;

    fn one_kind(bag: &str) -> String {
        format!("{{\"Enemy_K\": {}}}", KIND.replace("BAG", bag))
    }

    fn spot_of(anchor: Anchor, c: Option<f64>, h: Option<f64>, near: Option<Open>) -> Spot {
        Spot { offers: vec![Offer { anchor, space: Space { clear_radius: c, headroom: h } }], floor_drop: None, water_depth: None, nearest_open: near }
    }

    fn drawn_today(id: &str) -> bool {
        let swapped: bool = sf::target(id).is_ok_and(|k| k.gyaml == id);
        let gated: bool = gk::pool_in(true).contains(&id) && gs::target(id).is_some_and(|k| k.gyaml == id);
        swapped || gated
    }

    #[test]
    fn every_data_file_loads_and_ids_are_found() {
        let d: &Data = data().unwrap();
        println!("kinds {} placements {} gates {} ranks {}", d.kinds.len(), d.placements.len(), d.gates.len(), d.ranks.len());
        assert_eq!((d.kinds.len(), d.placements.len(), d.gates.len()), (331, 1503, 140));
        assert!(!d.ranks.is_empty());
        let split: Vec<&Placement> = d.placements.iter().filter(|p| p.source == Source::Vanilla && p.id.contains('/')).collect();
        assert_eq!(split.len(), 28);
        for p in &split {
            assert_eq!(d.placement(&p.id).map(|x| &x.id), Some(&p.id));
            assert_eq!(p.hash.map(|h| format!("{h:x}")), p.id.split('/').next().map(|s| s.trim_start_matches('0').to_string()));
        }
        let first: &Placement = &d.placements[0];
        assert_eq!(d.placement(&first.id), Some(first));
        assert_eq!(d.kind("Enemy_Keese").map(|k| k.name.as_str()), Some(d.kinds["Enemy_Keese"].name.as_str()));
        assert!(d.kind("Enemy_Nobody").is_none() && d.placement("nobody").is_none());
        assert!(d.gates.values().all(|g| g.watches.iter().all(|w| d.placement(&w.placement).is_some())));
    }

    #[test]
    fn the_fit_rule_gives_the_checkers_self_fit_count() {
        let d: &Data = data().unwrap();
        let scoped: usize = d.placements.iter().filter(|p| p.scope == Scope::Enemy).count();
        let misfits: Vec<&Placement> = d.self_misfits();
        for p in &misfits {
            println!("MISFIT {} {} ({} room {:?})", p.id, p.kind, p.map, p.room);
        }
        assert_eq!((scoped, misfits.len()), (981, 14));
        let fit: &Placement = d.placements.iter().find(|p| p.scope == Scope::Enemy && !misfits.contains(p)).unwrap();
        assert!(d.fits(&fit.kind, &fit.id));
        assert!(!d.fits(&misfits[0].kind, &misfits[0].id));
        assert!(!d.fits("Enemy_Nobody", &fit.id) && !d.fits(&fit.kind, "nobody"));
    }

    #[test]
    fn a_spot_fits_at_the_needs_and_not_below_and_never_on_an_unknown() {
        let d: Data = Data::parse(&one_kind(r#"{"in": true}"#), "[]", "{}", "{}").unwrap();
        let k: &Kind = d.kind("Enemy_K").unwrap();
        assert!(fits_at(k, Some(&spot_of(Anchor::Floor, Some(1.0), Some(2.0), None)), 1.0));
        assert!(!fits_at(k, Some(&spot_of(Anchor::Floor, Some(0.99), Some(2.0), None)), 1.0));
        assert!(!fits_at(k, Some(&spot_of(Anchor::Floor, Some(1.0), Some(2.0), None)), 1.5));
        assert!(!fits_at(k, Some(&spot_of(Anchor::Floor, None, Some(9.0), None)), 1.0));
        assert!(!fits_at(k, Some(&spot_of(Anchor::Air, Some(9.0), Some(9.0), None)), 1.0));
        assert!(!fits_at(k, None, 1.0));
        let near: Open = Open { pos: [0.0; 3], anchor: Anchor::Floor, distance: 2.0, space: Space { clear_radius: Some(3.0), headroom: Some(3.0) } };
        assert!(fits_at(k, Some(&spot_of(Anchor::Air, Some(9.0), Some(9.0), Some(near))), 1.0));
        let blind: Kind = Kind { needs: None, ..k.clone() };
        assert!(!fits_at(&blind, Some(&spot_of(Anchor::Floor, Some(9.0), Some(9.0), None)), 1.0));
    }

    #[test]
    fn the_bag_keeps_moblins_iron_knuckles_bosses_scrubs_and_gold_skulltulas_out_and_holds_the_first_kinds() {
        let d: &Data = data().unwrap();
        let names: Vec<&str> = d.bag().iter().map(|k| k.id.as_str()).collect();
        let linked: usize = d.kinds.values().filter(|k| k.bag.why.as_deref() == Some(crate::difficulty::swap_wide::LINKED_WHY)).count();
        println!("BAG {} in, {} out, {linked} out for their linked parts", names.len(), d.kinds.len() - names.len());
        assert!(BAG.iter().all(|g| names.contains(g)), "{names:?}");
        assert!(!d.in_bag("Enemy_Nobody"));
        for k in d.kinds.values() {
            if k.id.contains("Moblin") || k.id.contains("IronKnuckle") {
                assert!(!k.bag.is_in, "{}", k.id);
                assert_eq!(k.bag.why.as_deref(), Some(USER_WHY), "{}", k.id);
            }
            let held: bool = ["Scrub", "Skulltula_Gold", "Enemy_DungeonBoss", "Enemy_MiddleBoss"].iter().any(|x| k.id.contains(x));
            assert!(!(held && k.bag.is_in), "{}", k.id);
            assert!(k.bag.is_in || k.bag.why.is_some(), "{}", k.id);
        }
        assert!(drawn_today("Enemy_IronKnuckle_Silver"), "the bag no longer takes anything out the code could draw");
    }

    #[test]
    fn ranks_join_by_kind_id_and_a_kind_without_one_has_none() {
        let d: &Data = data().unwrap();
        assert_eq!(d.rank("Enemy_Amos"), Some(4));
        let bare: &Kind = d.kinds.values().find(|k| !d.ranks.contains_key(&k.id)).unwrap();
        assert_eq!(d.rank(&bare.id), None);
        assert_eq!(d.rank("Enemy_Nobody"), None);
        let stray: Vec<&str> = d.unmatched_ranks();
        println!("UNMATCHED RANKS {} {}", stray.len(), stray.join(" "));
        assert!(d.ranks.values().all(|r| (RANK_MIN..=RANK_MAX).contains(&r.rank)));
    }

    #[test]
    fn a_bad_file_is_an_error_naming_the_file_and_the_field() {
        let no_bag: String = format!("{{\"Enemy_K\": {}}}", KIND.replace(", \"bag\": BAG", ""));
        let e: String = Data::parse(&no_bag, "[]", "{}", "{}").unwrap_err().to_string();
        assert!(e.contains(KINDS_FILE) && e.contains("Enemy_K") && e.contains("field bag is missing"), "{e}");
        let e: String = Data::parse(&one_kind(r#"{"in": false}"#), "[]", "{}", "{}").unwrap_err().to_string();
        assert!(e.contains("field bag is out with no why"), "{e}");
        let e: String = Data::parse(&one_kind(r#"{"in": "yes"}"#), "[]", "{}", "{}").unwrap_err().to_string();
        assert!(e.contains("field bag is not"), "{e}");
        let ok: String = one_kind(r#"{"in": true}"#);
        let e: String = Data::parse(&ok, "[]", "{}", r#"{"Enemy_K": {"name": "K", "rank": 11}}"#).unwrap_err().to_string();
        assert!(e.contains(RANKS_FILE) && e.contains("field rank"), "{e}");
        let e: String = Data::parse(&ok, r#"[{"id": "a"}]"#, "{}", "{}").unwrap_err().to_string();
        assert!(e.contains(PLACEMENTS_FILE) && e.contains(" a: field hash is missing"), "{e}");
        let e: String = Data::parse(&ok, "[", "{}", "{}").unwrap_err().to_string();
        assert!(e.contains(PLACEMENTS_FILE), "{e}");
        let e: String = Data::parse(&ok, "[]", r#"{"M/1": {"map": "M"}}"#, "{}").unwrap_err().to_string();
        assert!(e.contains(GATES_FILE) && e.contains("field room is missing"), "{e}");
    }

    const GATE: &str = r#"{"M/1": {"map": "M", "room": null, "type": "kill_all", "module": null, "locks_player_in": null, "timed": false, "opens": OPENS, "watches": [], "requires": null, "pattern": null}}"#;

    #[test]
    fn a_gate_opens_null_when_not_traced_and_an_empty_object_when_it_guards_nothing() {
        let ok: String = one_kind(r#"{"in": true}"#);
        let with = |o: &str| -> Res<Data> { Data::parse(&ok, "[]", &GATE.replace("OPENS", o), "{}") };
        assert_eq!(with("null").unwrap().gate("M/1").unwrap().opens, None);
        let none: Opens = Opens { locations: Vec::new(), exits: Vec::new(), entries: Vec::new() };
        assert_eq!(with(r#"{"locations": [], "exits": [], "entries": []}"#).unwrap().gate("M/1").unwrap().opens, Some(none));
        for bad in [r#""unknown""#, r#"{"locations": []}"#] {
            let e: String = with(bad).unwrap_err().to_string();
            assert!(e.contains(GATES_FILE) && e.contains("field opens is not null (not traced)"), "{bad}: {e}");
        }
        let e: String = Data::parse(&ok, "[]", &GATE.replace("\"opens\": OPENS, ", ""), "{}").unwrap_err().to_string();
        assert!(e.contains("field opens is missing"), "{e}");
        let schema: J = parsed(include_str!("../../../../data/schemas/gates.schema.json"), "schema").unwrap();
        let o: &J = schema.get("$defs").and_then(|x| x.get("gate")).and_then(|x| x.get("properties")).and_then(|x| x.get("opens")).unwrap();
        assert_eq!(texts(o.get("type").unwrap()).unwrap(), ["object", "null"]);
        assert_eq!(texts(o.get("required").unwrap()).unwrap(), ["locations", "exits", "entries"]);
        let d: &Data = data().unwrap();
        let untraced: usize = d.gates.values().filter(|g| g.opens.is_none()).count();
        let nothing: usize = d.gates.values().filter(|g| g.opens.as_ref().is_some_and(|o| o.locations.is_empty() && o.exits.is_empty() && o.entries.is_empty())).count();
        println!("GATES {} in the data: {untraced} not traced, {nothing} traced as guarding nothing", d.gates.len());
    }

    const PLACE: &str = r#"[{"id": "1", "hash": "1", "source": "vanilla", "setting": null, "shuffle": true, "map": "M", "room": null, "age": "both", "kind": "Enemy_K", "scale": null, "scope": "enemy", "pos": [0, 0, 0], "rot_y": 0, "spot": null, "attachments": [], "drop": {"location": null}KEEP}]"#;

    fn kept_by(keep: &str) -> Res<Data> {
        Data::parse(&one_kind(r#"{"in": true}"#), &PLACE.replace("KEEP", keep), "{}", "{}")
    }

    #[test]
    fn a_keep_needs_a_why_and_a_by_and_is_found_by_its_hash() {
        let d: Data = kept_by(r#", "keep": {"why": "W", "by": "B"}"#).unwrap();
        assert_eq!(d.keep(1), Some(&Keep { why: "W".to_string(), by: "B".to_string() }));
        assert!(d.keep(2).is_none() && kept_by("").unwrap().keep(1).is_none());
        for bad in [r#", "keep": {"by": "B"}"#, r#", "keep": {"why": " ", "by": "B"}"#, r#", "keep": {"why": "W"}"#, r#", "keep": true"#] {
            let e: String = kept_by(bad).unwrap_err().to_string();
            assert!(e.contains(PLACEMENTS_FILE) && e.contains("field keep"), "{bad}: {e}");
        }
        let schema: J = parsed(include_str!("../../../../data/schemas/enemy_placements.schema.json"), "schema").unwrap();
        let p: &J = schema.get("$defs").and_then(|x| x.get("placement")).unwrap();
        let k: &J = p.get("properties").and_then(|x| x.get("keep")).unwrap();
        let need: Vec<String> = texts(k.get("required").unwrap()).unwrap();
        assert_eq!(need, ["why", "by"]);
        assert!(!texts(p.get("required").unwrap()).unwrap().iter().any(|f| f == "keep"));
    }

    #[test]
    fn the_kept_placements_load_once_each_with_their_reasons() {
        let d: &Data = data().unwrap();
        let kept: Vec<&Placement> = d.kept();
        let mut by: Tree<&str, usize> = Tree::new();
        for p in &kept {
            let h: u64 = p.hash.unwrap();
            assert_eq!(d.keep(h), p.keep.as_ref(), "{}", p.id);
            assert_eq!(d.placements.iter().filter(|x| x.hash == Some(h)).count(), 1, "{}", p.id);
            *by.entry(p.keep.as_ref().unwrap().why.as_str()).or_insert(0) += 1;
        }
        println!("KEEP {} placements: {by:?}", kept.len());
        assert_eq!(kept.len(), 151);
    }

    #[test]
    fn every_kind_in_the_bag_gives_the_two_reads_a_safe_kill_room_node_takes() {
        let d: &Data = data().unwrap();
        let bag: Vec<&Kind> = d.bag();
        for k in &bag {
            let o: &[String] = k.outputs.as_deref().unwrap_or(&[]);
            for r in [crate::difficulty::gate_reads::DEAD, crate::difficulty::gate_reads::ALIVE] {
                assert!(o.iter().any(|x| x == r), "{} lacks {r}: {o:?}", k.id);
            }
        }
        println!("{} bag kinds give Dead and Logic_Alive", bag.len());
        assert!(!bag.is_empty());
    }
}
