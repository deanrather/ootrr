use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::byml::Node;
use crate::difficulty::enemy_data as ed;
use crate::difficulty::extras::{gyaml, pos, room};
use crate::difficulty::ground::Ground;
use crate::difficulty::horde::{self, lift_of, limits, Class, Kind};
use crate::difficulty::swap::{self, Guard, Pool};
use crate::difficulty::swap_fit as sf;
use crate::difficulty::swap_mix::{Deal, Mix};
use crate::difficulty::swap_plando_stage as ps;
use crate::difficulty::swap_refs as sr;
use crate::difficulty::swap_rules;
use crate::difficulty::swap_skull as sk;
use crate::difficulty::swap_why::Why as W;
use crate::difficulty::swap_wide::Wide as Wd;
use crate::placement::hash_of;
use crate::rng::Rng;

pub const SALT: &str = "enemy-randomizer-any";
pub const LOCK_KEY: &str = "IsDisableSaveAndWarp";
pub const LOCK_REACH: f32 = 30.0;
pub const LAVA: &str = "Lava";
pub const FALLING: &str = "FallingCeiling";
pub const FLOOR_BAND: f32 = 1.0;
pub const PERCH_DROP: f32 = 6.0;
pub const BIG_CLEAR: f32 = 4.0;
pub const CEILING_REACH: f32 = 11.0;
pub const LIKE_LIKE: &str = "Enemy_LikeLike";
pub const TUNIC_MAPS: &[&str] = &["FireTemple", "DeathMountainCrater", "InsideGanonCastle", "GerudoTrainingGround", "WaterTemple"];
pub const NOTE: &str = "Enemy randomizer (any kind): about four in five ordinary enemies that the enemy data lets change and that no door, counter, group, link or event is tied to become another kind from anywhere in the game. Walkers can become fliers, and walkers of another kind where the navigation mesh shows enough flat floor and room; fliers that do not perch can come down to walk where there is floor right below, never in a map with lava (Dodongo's Cavern, the Fire Temple, Death Mountain Trail and Crater, Gerudo Training Ground, Ganon's Castle); ceiling, water and sand enemies keep their medium. Every enemy in a room that locks its doors until its enemies are beaten, or that holds an enemy counter, keeps its kind, and so do the Deku Babas the logic counts on for sticks and nuts. Near an arrival point a swap keeps the ground class and never brings a big kind. No new Like Like comes to a map where the logic can ask for a tunic (Fire Temple, Death Mountain Crater, Water Temple, Gerudo Training Ground, Ganon's Castle): it can take a tunic. A big kind only replaces a small one with room around it and no other big enemy within 25 units. Child areas only get kinds the Kokiri Sword alone can beat. The item logic is unchanged. Each enemy's choice comes from the seed and its own placement. Experimental, untested in the game.";

#[derive(Clone, Debug, Default)]
pub struct Site<'a> {
    pub ground: Option<&'a Ground>,
    pub arrivals: Vec<[f32; 3]>,
    pub bigs: Vec<[f32; 3]>,
    pub locked: Set<i32>,
    pub locks: Vec<[f32; 3]>,
    pub lava: bool,
    pub falling: Set<i32>,
    pub fit: Option<&'a sf::Table>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub y: Option<f32>,
    pub big: bool,
}

pub fn rank(c: Class) -> Option<u8> {
    match c {
        Class::Flat => Some(0),
        Class::Gentle => Some(1),
        Class::Any => Some(2),
        _ => None,
    }
}

pub fn arrival(a: &Node) -> Option<[f32; 3]> {
    let n: &str = gyaml(a);
    let p: [f32; 3] = pos(a)?;
    if p[0].abs() < 0.01 && p[2].abs() < 0.01 {
        return None;
    }
    let named: bool = n == horde::ARRIVAL_ANCHOR && a.get("Name").and_then(|v| v.as_str()).is_some_and(|t| horde::ARRIVAL_NAMES.iter().any(|x| t.starts_with(x)));
    if horde::ARRIVALS.contains(&n) || named { Some(p) } else { None }
}

pub fn locking(a: &Node) -> bool {
    a.get("Dynamic").and_then(|d| d.get(LOCK_KEY)) == Some(&Node::Bool(true))
}

pub fn site<'a>(acts: &[Node], ground: Option<&'a Ground>) -> Site<'a> {
    site_with(acts, ground, &Set::new())
}

pub fn site_with<'a>(acts: &[Node], ground: Option<&'a Ground>, free: &Set<u64>) -> Site<'a> {
    let mut s: Site = Site { ground, ..Site::default() };
    for a in acts {
        s.lava |= gyaml(a).contains(LAVA);
        if gyaml(a).contains(FALLING)
            && let Some(r) = room(a)
        {
            s.falling.insert(r);
        }
        if let Some(p) = arrival(a) {
            s.arrivals.push(p);
        }
        if horde::big(gyaml(a))
            && let Some(p) = pos(a)
        {
            s.bigs.push(p);
        }
        if locking(a) && !hash_of(a).is_some_and(|h| free.contains(&h)) {
            match (room(a), pos(a)) {
                (Some(r), _) => {
                    s.locked.insert(r);
                }
                (None, Some(p)) => s.locks.push(p),
                _ => {}
            }
        }
    }
    s
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

impl Site<'_> {
    pub fn shut_why(&self, a: &Node, g: &Guard) -> Option<W> {
        let Some(p) = pos(a) else {
            return Some(W::NoPos);
        };
        let r: Option<i32> = room(a);
        let counted: bool = self.fit.is_none()
            && match r {
                Some(r) if g.dungeon => g.counted.contains(&r),
                _ => g.counters.iter().any(|c| flat(*c, p) < swap::COUNTED_REACH),
            };
        if counted {
            Some(W::Counted)
        } else if self.no_save(r, p) {
            Some(W::Locked)
        } else {
            None
        }
    }

    pub fn no_save(&self, r: Option<i32>, p: [f32; 3]) -> bool {
        r.is_some_and(|r| self.locked.contains(&r)) || self.locks.iter().any(|l| flat(*l, p) < LOCK_REACH)
    }

    pub fn under(&self, a: &Node) -> bool {
        match (self.ground, pos(a)) {
            (Some(g), Some(p)) => !self.no_save(room(a), p) && g.floor_near(p[0], p[1], p[2], 0.0, CEILING_REACH).is_some(),
            _ => false,
        }
    }

    pub fn crushed(&self, a: &Node) -> bool {
        room(a).is_some_and(|r| self.falling.contains(&r))
    }

    pub fn below(&self, a: &Node, p: [f32; 3], to: &Kind) -> Option<f32> {
        let g: &Ground = self.ground?;
        if !self.under(a) || self.crushed(a) {
            return None;
        }
        let (y, face): (f32, u32) = g.floor_near(p[0], p[1], p[2], 0.0, CEILING_REACH)?;
        (g.patch_of(face) >= horde::MIN_PATCH && self.stands([p[0], y, p[2]], face, to)).then_some(y)
    }

    pub fn hover(&self, p: [f32; 3], from: &Kind, to: &Kind, dungeon: bool) -> f32 {
        let y: f32 = p[1] - lift_of(from, dungeon) + lift_of(to, dungeon);
        match self.ground.and_then(|g| g.floor_near(p[0], p[1], p[2], 0.0, CEILING_REACH)) {
            Some((f, _)) => y.max(f + lift_of(to, dungeon)),
            None => y,
        }
        .min(p[1])
    }

    pub fn shut(&self, a: &Node, g: &Guard) -> bool {
        self.shut_why(a, g).is_some()
    }

    pub fn aloft(&self, from: &Kind, to: &Kind) -> bool {
        self.fit.is_some() && from.class != Class::Fly && to.class == Class::Fly
    }

    pub fn calm(&self, p: [f32; 3]) -> bool {
        horde::nearest_arrival(&self.arrivals, p) < horde::SAFE_WIDE
    }

    pub fn floor(&self, p: [f32; 3], from: &Kind, dungeon: bool) -> Option<(f32, u32)> {
        let g: &Ground = self.ground?;
        g.floor_near(p[0], p[1] - lift_of(from, dungeon), p[2], FLOOR_BAND, FLOOR_BAND)
    }

    pub fn stands(&self, at: [f32; 3], face: u32, to: &Kind) -> bool {
        let Some(g) = self.ground else {
            return false;
        };
        let (slope, ring, clear): (f32, f32, f32) = limits(to.class);
        let need: f32 = if horde::big(to.gyaml) { clear.max(BIG_CLEAR) } else { clear };
        g.faces.get(face as usize).is_some_and(|f| f.slope <= slope) && g.clear(at) >= need && g.steep(at, ring).is_some_and(|s| s <= slope)
    }

    pub fn crowded(&self, p: [f32; 3], placed: &[[f32; 3]]) -> bool {
        self.bigs.iter().chain(placed.iter()).any(|b| flat(*b, p) < horde::BIG_GAP)
    }

    pub fn wall_floor(&self, a: &Node, p: [f32; 3], from: &Kind, to: &Kind, dungeon: bool) -> Option<f32> {
        let Some((swap::Mount::Wall, yaw)) = swap::perch(a, from, to) else {
            return None;
        };
        let g: &Ground = self.ground?;
        let out: [f32; 2] = swap::wall_out(yaw);
        g.floor_near(p[0] + out[0], p[1], p[2] + out[1], FLOOR_BAND, PERCH_DROP).map(|(y, _)| y + lift_of(to, dungeon))
    }

    pub fn off_wall(&self, a: &Node, p: [f32; 3], from: &Kind, to: &Kind, dungeon: bool, grow: bool) -> Option<Fit> {
        if self.calm(p) && !self.aloft(from, to) {
            return None;
        }
        if to.class == Class::Fly {
            return Some(Fit { y: Some(p[1] - lift_of(from, dungeon) + lift_of(to, dungeon)), big: false });
        }
        rank(to.class)?;
        let Some((swap::Mount::Wall, yaw)) = swap::perch(a, from, to) else {
            return None;
        };
        let g: &Ground = self.ground?;
        let out: [f32; 2] = swap::wall_out(yaw);
        let at: [f32; 2] = [p[0] + out[0], p[2] + out[1]];
        let (y, face): (f32, u32) = g.floor_near(at[0], p[1], at[1], FLOOR_BAND, PERCH_DROP)?;
        self.stands([at[0], y, at[1]], face, to).then_some(Fit { y: Some(y), big: grow })
    }

    pub fn fit(&self, a: &Node, from: &Kind, to: &Kind, dungeon: bool, placed: &[[f32; 3]]) -> Option<Fit> {
        let p: [f32; 3] = pos(a)?;
        let grow: bool = horde::big(to.gyaml) && !horde::big(from.gyaml);
        if grow && (self.crowded(p, placed) || self.calm(p)) {
            return None;
        }
        if self.fit.is_some() && walled(a, from) && to.gyaml != sk::WALL {
            return self.off_wall(a, p, from, to, dungeon, grow);
        }
        if from.class == to.class {
            return Some(Fit { y: self.wall_floor(a, p, from, to, dungeon), big: grow });
        }
        if self.calm(p) && !self.aloft(from, to) {
            return None;
        }
        let here: Option<(f32, u32)> = self.floor(p, from, dungeon);
        let ground: Option<f32> = here.filter(|(y, f)| self.stands([p[0], *y, p[2]], *f, to)).map(|(y, _)| y);
        match (rank(from.class), rank(to.class), to.class) {
            (Some(_), _, Class::Fly) => Some(Fit { y: Some(p[1] - lift_of(from, dungeon) + lift_of(to, dungeon)), big: false }),
            (None, _, Class::Fly) if self.fit.is_some() && matches!(from.class, Class::Water | Class::Sand) => Some(Fit { y: Some(p[1] - lift_of(from, dungeon) + lift_of(to, dungeon)), big: false }),
            (Some(a), Some(b), _) => match ground {
                Some(y) => Some(Fit { y: Some(y), big: grow }),
                None if b >= a && !grow => Some(Fit { y: None, big: false }),
                None => None,
            },
            (None, _, Class::Fly) if self.fit.is_some() && from.class == Class::Ceiling => Some(Fit { y: Some(self.hover(p, from, to, dungeon)), big: false }),
            (None, Some(_), _) if from.class == Class::Fly && !horde::percher(from.gyaml) && !self.lava => ground.map(|y| Fit { y: Some(y), big: grow }),
            (None, Some(_), _) if self.fit.is_some() && from.class == Class::Ceiling && !self.lava => self.below(a, p, to).map(|y| Fit { y: Some(y), big: grow }),
            _ => None,
        }
    }
}

pub const BEAMOS: Kind = Kind { gyaml: "Enemy_Beamos", class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false };

pub fn walled(a: &Node, from: &Kind) -> bool {
    from.gyaml == sk::WALL && matches!(swap::perch(a, from, &BEAMOS), Some((swap::Mount::Wall, _)))
}

pub fn target_why(g: &str, wide: bool) -> Result<&'static Kind, W> {
    if wide && g == BEAMOS.gyaml {
        return Ok(&BEAMOS);
    }
    swap::sourced(g)
}

pub fn target(g: &str, wide: bool) -> Option<&'static Kind> {
    target_why(g, wide).ok()
}

#[allow(clippy::too_many_arguments)]
pub fn why_kept(map: &str, a: &Node, n: &str, vanilla: &Set<u64>, g: &Guard, s: &Site, seen: &Map<u64, u32>, held: Option<&Map<u64, W>>) -> Option<W> {
    let room: Option<W> = s.fit.zip(hash_of(a)).filter(|(t, h)| t.kept_room(map, *h)).map(|_| W::KeptRoom);
    room.or_else(|| swap::why_kept(map, a, n, vanilla, g, seen, held)).or_else(|| s.shut_why(a, g))
}

#[allow(clippy::too_many_arguments)]
pub fn choices(map: &str, a: &Node, k: &Kind, pool: &Pool, g: &Guard, s: &Site, placed: &[[f32; 3]], wide: bool) -> Vec<(&'static Kind, Fit)> {
    let mut opts: Vec<(&'static Kind, Fit)> = if gyaml(a) == sk::WALL { wall_options(map, a, pool, g, s) } else { options(map, a, k, pool, g, s, placed, wide) };
    if s.fit.is_some() && walled(a, k) {
        opts.extend(options(map, a, k, pool, g, s, placed, wide));
    }
    if !opts.iter().any(|o| o.0.gyaml == sk::CEILING)
        && let Ok(c) = ceiling_why(map, a, k, g, s, placed)
    {
        opts.push(c);
    }
    if let Some((t, sp)) = s.fit.and_then(|t| measured(map, a, t).map(|sp| (t, sp))) {
        opts.retain(|o| t.why(o.0.gyaml, sp).is_ok());
    }
    opts
}

pub fn measured<'a>(map: &str, a: &Node, t: &'a sf::Table) -> Option<&'a sf::Spot> {
    hash_of(a).and_then(|h| t.measured(map, h))
}

pub fn ceiling_why(map: &str, a: &Node, k: &Kind, g: &Guard, s: &Site, placed: &[[f32; 3]]) -> Result<(&'static Kind, Fit), W> {
    let up: bool = !g.timed(a) && if s.fit.is_some() { !swap_rules::tight(g, a) && s.under(a) && !s.crushed(a) } else { sk::open(g, a) };
    let c: &'static Kind = sk::ceiling_if(map, a, g, &[], up).ok_or(if up && sk::over_arrival(a, g) { W::Arrival } else { W::Tight })?;
    s.fit(a, k, c, g.dungeon, placed).map(|f| (c, f)).ok_or(W::NoFloor)
}

pub fn stand_why(a: &Node, k: &Kind, t: &Kind, s: &Site) -> W {
    let Some(p) = pos(a) else {
        return W::NoFloor;
    };
    let grow: bool = horde::big(t.gyaml) && !horde::big(k.gyaml);
    if grow && s.crowded(p, &[]) {
        W::FitNeighbour
    } else if (grow || (k.class != t.class && !s.aloft(k, t))) && s.calm(p) {
        W::Arrival
    } else {
        W::NoFloor
    }
}

pub fn hangs(k: &Kind, t: &Kind, spot: Option<&sf::Spot>) -> bool {
    spot.is_some() && k.class == Class::Ceiling && t.class == Class::Ceiling && t.gyaml != sk::CEILING
}

#[allow(clippy::too_many_arguments)]
pub fn option_why(map: &str, a: &Node, k: &Kind, o: &str, g: &Guard, s: &Site, placed: &[[f32; 3]], wide: bool) -> Result<(&'static Kind, Fit), W> {
    let spot: Option<&sf::Spot> = s.fit.and_then(|t| measured(map, a, t));
    let t: &'static Kind = if s.fit.is_some() { sf::target(o)? } else { target_why(o, wide)? };
    let w: Option<W> = if swap::NO_TARGET.contains(&t.gyaml) {
        Some(W::NoTarget)
    } else if t.gyaml == k.gyaml {
        Some(W::SameKind)
    } else if swap::kept_target(map, t.gyaml, g.every) {
        Some(W::KeptKind)
    } else if sk::refused(a, g, k.gyaml, t.gyaml) {
        Some(W::Arrival)
    } else if !swap::fits_in(map, t, g, g.dungeon || hangs(k, t, spot)) {
        Some(W::MapRule)
    } else if horde::percher(t.gyaml) && !horde::percher(k.gyaml) {
        Some(W::Percher)
    } else if s.fit.is_some() && t.gyaml == sk::CEILING && s.crushed(a) {
        Some(W::Tight)
    } else if g.blade(a) && !sk::beaten(g, a, k.gyaml, t.gyaml) {
        Some(W::Blade)
    } else if g.timed(a) && swap::TIMED_NOT.contains(&t.gyaml) {
        Some(W::Timed)
    } else if spot.is_none() && matches!(t.class, Class::Water | Class::Sand | Class::Ceiling) && t.class != k.class {
        Some(W::FitMedium)
    } else if t.gyaml == LIKE_LIKE && TUNIC_MAPS.iter().any(|m| map.starts_with(m)) {
        Some(W::Tunic)
    } else {
        None
    };
    if let Some(w) = w {
        return Err(w);
    }
    if let (Some(tb), Some(sp)) = (s.fit, spot) {
        tb.why(t.gyaml, sp)?;
    }
    if !swap_rules::allowed(g, a, t.gyaml) {
        return Err(W::RoomRule);
    }
    s.fit(a, k, t, g.dungeon, placed).map(|f| (t, f)).ok_or_else(|| stand_why(a, k, t, s))
}

#[allow(clippy::too_many_arguments)]
pub fn options(map: &str, a: &Node, k: &Kind, pool: &Pool, g: &Guard, s: &Site, placed: &[[f32; 3]], wide: bool) -> Vec<(&'static Kind, Fit)> {
    pool.kinds().into_iter().filter_map(|o| option_why(map, a, k, o, g, s, placed, wide).ok()).collect()
}

pub fn wall_why(map: &str, a: &Node, o: &str, g: &Guard, s: &Site) -> Result<&'static Kind, W> {
    let Some(p) = pos(a) else {
        return Err(W::Arrival);
    };
    if s.calm(p) && s.fit.is_none() {
        return Err(W::Arrival);
    }
    let up: bool = if s.fit.is_some() { !s.no_save(room(a), p) } else { sk::open(g, a) };
    if !up {
        return Err(W::Tight);
    }
    sk::wall_why(map, a, o, g)
}

pub fn wall_options(map: &str, a: &Node, pool: &Pool, g: &Guard, s: &Site) -> Vec<(&'static Kind, Fit)> {
    pool.kinds().into_iter().filter_map(|o| wall_why(map, a, o, g, s).ok()).map(|o| (o, Fit { y: None, big: false })).collect()
}

#[allow(clippy::too_many_arguments)]
pub fn choice_why(map: &str, a: &Node, k: &Kind, o: &str, g: &Guard, s: &Site, placed: &[[f32; 3]], wide: bool) -> Result<(), W> {
    let r: Result<&'static Kind, W> = if gyaml(a) == sk::WALL {
        wall_why(map, a, o, g, s).or_else(|e| if s.fit.is_some() && walled(a, k) && !horde::percher(o) { option_why(map, a, k, o, g, s, placed, wide).map(|x| x.0) } else { Err(e) })
    } else {
        option_why(map, a, k, o, g, s, placed, wide).map(|x| x.0).or_else(|e| if o == sk::CEILING { ceiling_why(map, a, k, g, s, placed).map(|x| x.0).map_err(|_| e) } else { Err(e) })
    };
    let t: &'static Kind = r?;
    match s.fit.and_then(|tb| measured(map, a, tb).map(|sp| (tb, sp))) {
        Some((tb, sp)) => tb.why(t.gyaml, sp),
        None => Ok(()),
    }
}

pub fn count(m: Option<&Map<String, u32>>, g: &str) -> u32 {
    m.and_then(|m| m.get(g)).copied().unwrap_or(0)
}

pub const KNIGHT: &str = "_IronKnuckle";

pub fn kin(a: &str, b: &str) -> bool {
    a == b || (a.contains(KNIGHT) && b.contains(KNIGHT))
}

pub fn map_cap(map: &str) -> u32 {
    if map.starts_with("HyruleField") { 2 } else { 1 }
}

pub fn under_map_cap(mixed: &Map<i64, Map<String, u32>>, map: &str, g: &str) -> bool {
    if crate::difficulty::gerudo::base_of(g).is_some() {
        return !crate::difficulty::gerudo::among_thieves(map);
    }
    if crate::difficulty::knuckles::base_of(g).is_none() {
        return true;
    }
    mixed.values().flat_map(|m| m.iter()).filter(|e| kin(e.0, g)).map(|e| *e.1).sum::<u32>() < map_cap(map)
}

pub fn under_cap(m: Option<&Map<String, u32>>, g: &str) -> bool {
    let n: u32 = m.map_or(0, |m| m.iter().filter(|e| kin(e.0, g)).map(|e| *e.1).sum());
    ed::data().ok().and_then(|d| d.kind(g)).and_then(|k| k.max_per_room).is_none_or(|c| n < c)
}

pub fn rng_for(seed: &str, map: &str, h: u64) -> Rng {
    Rng::from_text(&format!("{seed}|{SALT}|{map}|{h:x}"))
}

pub fn wide_why(map: &str, p: [f32; 3], k: &Kind, t: &Kind, g: &Guard, s: &Site, placed: &[[f32; 3]]) -> Result<Fit, W> {
    wide_why_at(map, p, k, t, g, s, placed, false)
}

pub fn small_flier(t: &Kind) -> bool {
    t.class == Class::Fly && !horde::big(t.gyaml)
}

#[allow(clippy::too_many_arguments)]
pub fn wide_why_at(map: &str, p: [f32; 3], k: &Kind, t: &Kind, g: &Guard, s: &Site, placed: &[[f32; 3]], fliers: bool) -> Result<Fit, W> {
    let grow: bool = horde::big(t.gyaml) && !horde::big(k.gyaml);
    if swap::kept_target(map, t.gyaml, g.every) {
        Err(W::KeptKind)
    } else if s.calm(p) && !(fliers && small_flier(t)) {
        Err(W::Arrival)
    } else if horde::percher(t.gyaml) && !horde::percher(k.gyaml) {
        Err(W::Percher)
    } else if !swap::fits_in(map, t, g, g.dungeon) {
        Err(W::MapRule)
    } else if grow && s.crowded(p, placed) {
        Err(W::FitNeighbour)
    } else {
        Ok(Fit { y: None, big: grow })
    }
}

#[allow(clippy::too_many_arguments)]
pub fn wide_of(map: &str, a: &Node, h: u64, k: &Kind, g: &Guard, s: &Site, placed: &[[f32; 3]], bag: Option<&Wd>) -> Vec<(&'static Kind, Fit)> {
    let (Some(w), Some(p)) = (bag, pos(a)) else {
        return Vec::new();
    };
    if g.timed(a) {
        return Vec::new();
    }
    let blade: bool = g.blade(a);
    w.cands(map, h).into_iter().filter(|t| !blade || w.sword(t.gyaml)).filter_map(|t| wide_why(map, p, k, t, g, s, placed).ok().map(|f| (t, f))).collect()
}

#[allow(clippy::too_many_arguments)]
pub fn swap_list(map: &str, list: &mut [Node], vanilla: &Set<u64>, pool: &Pool, g: &Guard, s: &Site, seen: &Map<u64, u32>, held: Option<&Map<u64, W>>, mixed: &mut Map<i64, Map<String, u32>>, placed: &mut Vec<[f32; 3]>, share: u64, seed: &str, wide: bool, deal: &mut Deal, bag: Option<&Wd>) -> Vec<(u64, String, String)> {
    let mut out: Vec<(u64, String, String)> = Vec::new();
    for a in list.iter_mut() {
        let Some(h) = hash_of(a) else {
            continue;
        };
        let n: String = gyaml(a).to_string();
        let Ok(k) = (if s.fit.is_some() { sf::source(&n) } else { swap::source(&n) }) else {
            continue;
        };
        if why_kept(map, a, &n, vanilla, g, s, seen, held).is_some() {
            continue;
        }
        let mut rng: Rng = rng_for(seed, map, h);
        if deal.mix != Mix::Shuffle && rng.below(100) >= share {
            continue;
        }
        let on_wall: bool = n == sk::WALL;
        let key: i64 = swap::spot(a, g.dungeon);
        let mut opts: Vec<(&'static Kind, Fit)> = choices(map, a, k, pool, g, s, placed, wide);
        opts.extend(wide_of(map, a, h, k, g, s, placed, bag));
        if let Some(w) = bag {
            opts.retain(|o| w.allows(h, o.0.gyaml));
        }
        if let Some(t) = s.fit {
            opts.retain(|o| t.body(o.0.gyaml).is_none_or(|b| !sf::capped(b, count(mixed.get(&key), o.0.gyaml), mixed.values().map(|m| count(Some(m), o.0.gyaml)).sum())));
        }
        opts.retain(|o| deal.bagged(o.0.gyaml) && under_cap(mixed.get(&key), o.0.gyaml) && under_map_cap(mixed, map, o.0.gyaml));
        if opts.is_empty() {
            continue;
        }
        let kinds: Vec<&'static Kind> = opts.iter().map(|o| o.0).collect();
        let Some(to) = swap::drawn(&kinds, h, mixed.get(&key), &mut rng, deal) else {
            continue;
        };
        let Some(fit) = opts.iter().find(|o| o.0.gyaml == to.gyaml).map(|o| o.1) else {
            continue;
        };
        let far: Option<&Vec<(String, Node)>> = bag.and_then(|w| w.shape(to.gyaml));
        let Some(sh) = pool.shape(to.gyaml).or(far) else {
            continue;
        };
        let here: &mut Map<String, u32> = mixed.entry(key).or_default();
        if let Some(c) = here.get_mut(&n) {
            *c = c.saturating_sub(1);
        }
        *here.entry(to.gyaml.to_string()).or_insert(0) += 1;
        let mut new: Node = if far.is_some() && pool.shape(to.gyaml).is_none() {
            ps::generic(a, to.gyaml, sh, g.dungeon)
        } else if on_wall && horde::percher(to.gyaml) {
            sk::onto_wall(a, k, to, sh, g.dungeon)
        } else {
            swap::swapped(a, k, to, sh, g.dungeon)
        };
        swap::place(a, &mut new, fit.y, fit.y.is_some());
        if held.is_some() {
            sr::carry(a, &mut new);
        }
        if fit.big
            && let Some(p) = pos(a)
        {
            placed.push(p);
        }
        *a = new;
        out.push((h, n, to.gyaml.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::extras::{tally, ROOM};
    use crate::difficulty::ground::Mesh;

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

    fn floor() -> Ground {
        let verts: Vec<[f32; 3]> = vec![[-500.0, 0.0, -500.0], [500.0, 0.0, -500.0], [500.0, 0.0, 500.0], [-500.0, 0.0, 500.0]];
        Ground::build(&[Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }])
    }

    fn donors() -> Vec<Node> {
        ["Enemy_Wolfos", "Enemy_LikeLike", "Enemy_Tektite_Red", "Enemy_Poe", "Enemy_Bubble_Green", "Enemy_Biri", "Enemy_Keese", "Enemy_ReDead", "Enemy_TorchSlug", "Enemy_Floormaster", "Enemy_Skulltula", "Enemy_Wallmaster"]
            .iter()
            .enumerate()
            .map(|(i, g)| foe(g, 0x8_0000_0000 + i as u64, [900.0, 50.0, 900.0], Some(99), vec![("Far", Node::Bool(true))]))
            .collect()
    }

    fn run(map: &str, list: &[Node], ground: Option<&Ground>, seed: &str) -> (Vec<Node>, Vec<(u64, String, String)>) {
        let both: Vec<Node> = list.iter().chain(donors().iter()).cloned().collect();
        let mut seen: Map<u64, u32> = Map::new();
        for a in &both {
            tally(a, &mut seen);
        }
        let pool: Pool = Pool { here: swap::donors(list, &seen), all: swap::donors(&both, &seen) };
        let g: Guard = swap::guard(map, list, &seen);
        let s: Site = site(list, ground);
        let vanilla: Set<u64> = list.iter().filter_map(hash_of).collect();
        let mut out: Vec<Node> = list.to_vec();
        let mut mixed: Map<i64, Map<String, u32>> = swap::mix(list, g.dungeon);
        let mut placed: Vec<[f32; 3]> = Vec::new();
        let sw: Vec<(u64, String, String)> = swap_list(map, &mut out, &vanilla, &pool, &g, &s, &seen, None, &mut mixed, &mut placed, 100, seed, false, &mut Deal::plain(), None);
        (out, sw)
    }

    fn row(g: &str, n: u64, room: Option<i32>, y: f32) -> Vec<Node> {
        (0..n).map(|i| foe(g, 0x9_0000_0000 + (i << 8), [i as f32 * 30.0, y, 0.0], room, Vec::new())).collect()
    }

    #[test]
    fn a_wide_kind_the_map_keeps_only_where_the_game_put_it_is_refused_as_all_kinds_refuses_it() {
        let k: Kind = Kind { gyaml: "Enemy_Keese", class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false };
        let g: Guard = Guard::default();
        let s: Site = Site::default();
        let at: [f32; 3] = [0.0, 0.0, 0.0];
        for (map, t, other) in [("ShadowTemple", "Enemy_Gibdo", "BottomOfTheWell"), ("SacredForestMeadow", "Enemy_Wolfos_White", "HyruleField")] {
            let tk: Kind = Kind { gyaml: t, class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false };
            assert!(swap::kept(map, t), "{map} {t}");
            assert!(matches!(wide_why(map, at, &k, &tk, &g, &s, &[]), Err(W::KeptKind)), "{map} {t}");
            assert!(!matches!(wide_why(other, at, &k, &tk, &g, &s, &[]), Err(W::KeptKind)), "{other} {t}");
        }
    }

    #[test]
    fn in_all_kinds_a_water_enemy_can_become_a_flier_and_a_ceiling_kind_needs_a_floor_within_reach_and_saving() {
        let g: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let octo: &Kind = horde::kind("Enemy_Octorok").unwrap();
        let keese: &Kind = horde::kind("Enemy_Keese").unwrap();
        let a: Node = foe("Enemy_Octorok", 1, [0.0, 0.5, 0.0], None, Vec::new());
        let old: Site = Site { ground: Some(&g), ..Site::default() };
        assert_eq!(old.fit(&a, octo, keese, false, &[]), None);
        let all: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        let f: Fit = all.fit(&a, octo, keese, false, &[]).unwrap();
        assert!(f.y.is_some() && !f.big);
        let low: Node = foe("Enemy_Skulltula", 2, [0.0, CEILING_REACH - 1.0, 0.0], Some(3), Vec::new());
        let high: Node = foe("Enemy_Skulltula", 3, [0.0, CEILING_REACH + 1.0, 0.0], Some(3), Vec::new());
        assert!(all.under(&low) && !all.under(&high));
        let mut shut: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        shut.locked.insert(3);
        assert!(!shut.under(&low));
        assert!(!Site::default().under(&low));
    }

    #[test]
    fn a_hanging_spot_in_a_room_with_a_falling_ceiling_takes_no_walker_but_keeps_its_fliers() {
        let g: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let skull: &Kind = horde::kind(sk::HANGING).unwrap();
        let bubble: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let wolfos: &Kind = horde::kind("Enemy_Wolfos").unwrap();
        let low: Node = foe(sk::HANGING, 2, [0.0, 6.0, 0.0], Some(3), Vec::new());
        let other: Node = foe(sk::HANGING, 3, [0.0, 6.0, 0.0], Some(4), Vec::new());
        let ceil: Node = foe("Obj_ForestTemple_FallingCeiling_A_01", 4, [50.0, 9.0, 0.0], Some(3), Vec::new());
        let bare: Node = foe("Obj_ForestTemple_FallingCeiling_A_01", 5, [50.0, 9.0, 0.0], None, Vec::new());
        let mut s: Site = site(&[ceil, bare], Some(&g));
        s.fit = Some(&t);
        assert_eq!(s.falling, Set::from([3]));
        assert!(s.crushed(&low) && !s.crushed(&other));
        assert_eq!(s.fit(&low, skull, wolfos, false, &[]), None);
        assert_eq!(s.below(&low, [0.0, 6.0, 0.0], wolfos), None);
        assert!(s.fit(&low, skull, bubble, false, &[]).is_some());
        assert_eq!(s.fit(&other, skull, wolfos, false, &[]), Some(Fit { y: Some(0.0), big: true }));
        assert!(site(&[foe("Obj_Pot_A_02", 6, [0.0, 0.0, 0.0], Some(3), Vec::new())], Some(&g)).falling.is_empty());
        let gd: Guard = Guard { dungeon: true, ..Guard::default() };
        assert_eq!(ceiling_why("ForestTemple", &low, skull, &gd, &s, &[]).err(), Some(W::Tight));
        assert_eq!(option_why("ForestTemple", &low, skull, sk::CEILING, &gd, &s, &[], true).err(), Some(W::Tight));
        assert!(ceiling_why("ForestTemple", &other, skull, &gd, &s, &[]).is_ok());
    }

    #[test]
    fn in_all_kinds_a_spot_near_an_arrival_takes_a_flier_from_any_class_but_no_walker_and_no_big_kind() {
        let g: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let octo: &Kind = horde::kind("Enemy_Octorok").unwrap();
        let leever: &Kind = horde::kind("Enemy_Leever_Fixed").unwrap();
        let slug: &Kind = horde::kind("Enemy_TorchSlug").unwrap();
        let bubble: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let wolfos: &Kind = horde::kind("Enemy_Wolfos").unwrap();
        let mut all: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        all.arrivals.push([5.0, 0.0, 5.0]);
        let mut old: Site = Site { ground: Some(&g), ..Site::default() };
        old.arrivals.push([5.0, 0.0, 5.0]);
        let water: Node = foe("Enemy_Octorok", 1, [0.0, 0.5, 0.0], None, Vec::new());
        let sand: Node = foe("Enemy_Leever_Fixed", 2, [0.0, 0.0, 0.0], None, Vec::new());
        let ground: Node = foe("Enemy_TorchSlug", 3, [0.0, 0.0, 0.0], None, Vec::new());
        for (a, from, y) in [(&water, octo, 0.5_f32), (&sand, leever, 0.0), (&ground, slug, 0.0)] {
            let f: Fit = all.fit(a, from, bubble, false, &[]).unwrap();
            assert!(f.y.is_some_and(|v| v >= y) && !f.big, "{}: {:?}", from.gyaml, f.y);
            assert_eq!(all.fit(a, from, wolfos, false, &[]), None, "{}", from.gyaml);
            assert_eq!(old.fit(a, from, bubble, false, &[]), None, "{}", from.gyaml);
            assert_eq!(old.fit(a, from, wolfos, false, &[]), None, "{}", from.gyaml);
            assert_eq!(stand_why(a, from, bubble, &old), W::Arrival);
        }
        assert_eq!(all.fit(&water, octo, slug, false, &[]), None);
        assert_eq!(all.fit(&sand, leever, slug, false, &[]), None);
        assert_eq!(stand_why(&water, octo, slug, &all), W::Arrival);
        assert_eq!(stand_why(&water, octo, bubble, &all), W::NoFloor);
        let far: Node = foe("Enemy_Octorok", 4, [200.0, 0.5, 0.0], None, Vec::new());
        assert!(all.fit(&far, octo, bubble, false, &[]).is_some());
    }

    #[test]
    fn a_wall_skullwalltula_near_an_arrival_takes_a_keese_in_all_kinds_only() {
        let g: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let wall: Node = foe(sk::WALL, 7, [0.0, 4.0, 0.0], Some(3), Vec::new());
        let gd: Guard = Guard { dungeon: true, ..Guard::default() };
        let mut all: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        all.arrivals.push([5.0, 0.0, 5.0]);
        let mut old: Site = Site { ground: Some(&g), ..Site::default() };
        old.arrivals.push([5.0, 0.0, 5.0]);
        assert_eq!(wall_why("ForestTemple", &wall, "Enemy_Keese", &gd, &all).map(|k| k.gyaml), Ok("Enemy_Keese"));
        assert_eq!(wall_why("ForestTemple", &wall, "Enemy_Keese", &gd, &old).err(), Some(W::Arrival));
        assert_eq!(wall_why("ForestTemple", &wall, "Enemy_Wolfos", &gd, &all).err(), Some(W::Percher));
    }

    #[test]
    fn in_all_kinds_a_hanging_spot_takes_a_flier_at_its_height_and_a_walker_on_the_floor_within_reach() {
        let g: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let skull: &Kind = horde::kind(sk::HANGING).unwrap();
        let truth: &Kind = sf::source("Enemy_Skulltula_Truth").unwrap();
        let bubble: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let poe: &Kind = horde::kind("Enemy_Poe").unwrap();
        let slug: &Kind = horde::kind("Enemy_TorchSlug").unwrap();
        let wolfos: &Kind = horde::kind("Enemy_Wolfos").unwrap();
        let keese: &Kind = horde::kind("Enemy_Keese").unwrap();
        let low: Node = foe(sk::HANGING, 2, [0.0, 6.0, 0.0], Some(3), Vec::new());
        let high: Node = foe(sk::HANGING, 3, [0.0, CEILING_REACH + 1.0, 0.0], Some(3), Vec::new());
        let old: Site = Site { ground: Some(&g), ..Site::default() };
        let all: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        for k in [bubble, wolfos] {
            assert_eq!(old.fit(&low, skull, k, false, &[]), None);
            assert_eq!(old.fit(&low, truth, k, false, &[]), None);
        }
        assert_eq!(all.fit(&low, skull, bubble, false, &[]), Some(Fit { y: Some(6.0 - 4.5 + 1.5), big: false }));
        assert_eq!(all.fit(&low, skull, poe, false, &[]), Some(Fit { y: Some(1.5), big: false }));
        assert_eq!(all.fit(&low, truth, slug, false, &[]), Some(Fit { y: Some(0.0), big: false }));
        assert_eq!(all.fit(&low, skull, wolfos, false, &[]), Some(Fit { y: Some(0.0), big: true }));
        assert_eq!(all.fit(&high, skull, wolfos, false, &[]), None);
        assert!(all.fit(&high, skull, bubble, false, &[]).is_some());
        let mut shut: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        shut.locked.insert(3);
        assert_eq!(shut.fit(&low, skull, wolfos, false, &[]), None);
        let mut lava: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        lava.lava = true;
        assert_eq!(lava.fit(&low, skull, wolfos, false, &[]), None);
        let mut calm: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        calm.arrivals.push([5.0, 0.0, 5.0]);
        assert!(calm.fit(&low, skull, bubble, false, &[]).is_some());
        assert_eq!(calm.fit(&low, skull, slug, false, &[]), None);
        assert_eq!(calm.fit(&low, skull, wolfos, false, &[]), None);
        let near: Site = Site { ground: Some(&g), arrivals: calm.arrivals.clone(), ..Site::default() };
        assert_eq!(near.fit(&low, skull, bubble, false, &[]), None);
        let sp: sf::Spot = sf::Spot { map: "BottomOfTheWell".to_string(), hash: 2, kind: sk::HANGING.to_string(), medium: "hanging".to_string(), clear: Some(3.0), width: None, ceiling: Some(9.0), roof: Some(2.0), nearest: None, measured: true };
        let mut tb: sf::Table = sf::table().unwrap();
        tb.spots.insert(("BottomOfTheWell".to_string(), 2), sp);
        let s: Site = Site { ground: Some(&g), fit: Some(&tb), ..Site::default() };
        let gd: Guard = Guard { dungeon: true, ..Guard::default() };
        assert_eq!(option_why("BottomOfTheWell", &low, skull, keese.gyaml, &gd, &s, &[], true).err(), Some(W::Percher));
        assert!(option_why("BottomOfTheWell", &low, skull, bubble.gyaml, &gd, &s, &[], true).is_ok());
    }

    #[test]
    fn in_all_kinds_a_hanging_spot_over_a_tiny_floor_patch_takes_no_walker_and_no_flier_goes_above_the_spot() {
        let verts: Vec<[f32; 3]> = vec![[-5.0, 0.0, -5.0], [5.0, 0.0, -5.0], [5.0, 0.0, 5.0], [-5.0, 0.0, 5.0]];
        let tiny: Ground = Ground::build(&[Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }]);
        let big: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let skull: &Kind = horde::kind(sk::HANGING).unwrap();
        let slug: &Kind = horde::kind("Enemy_TorchSlug").unwrap();
        let bubble: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let guay: &Kind = horde::kind("Enemy_Guay_Fixed").unwrap();
        let low: Node = foe(sk::HANGING, 2, [0.0, 6.0, 0.0], Some(3), Vec::new());
        let on_tiny: Site = Site { ground: Some(&tiny), fit: Some(&t), ..Site::default() };
        let on_big: Site = Site { ground: Some(&big), fit: Some(&t), ..Site::default() };
        assert!(tiny.patch_of(tiny.floor_near(0.0, 6.0, 0.0, 0.0, CEILING_REACH).unwrap().1) < horde::MIN_PATCH);
        assert_eq!(on_tiny.fit(&low, skull, slug, false, &[]), None);
        assert!(on_big.fit(&low, skull, slug, false, &[]).is_some());
        assert!(on_tiny.fit(&low, skull, bubble, false, &[]).is_some());
        for s in [&on_tiny, &on_big] {
            let f: Fit = s.fit(&low, skull, guay, false, &[]).unwrap();
            assert_eq!(f.y, Some(6.0));
        }
    }

    #[test]
    fn in_all_kinds_a_free_enemy_in_a_counted_room_can_change_and_a_locked_room_still_holds() {
        let t: sf::Table = sf::Table::default();
        let free: Node = foe("Enemy_Wolfos", 1, [0.0, 0.0, 0.0], Some(6), Vec::new());
        let held: Node = foe("Enemy_Wolfos", 2, [0.0, 0.0, 0.0], Some(7), Vec::new());
        let field: Node = foe("Enemy_Wolfos", 3, [5.0, 0.0, 0.0], None, Vec::new());
        let mut g: Guard = Guard { dungeon: true, ..Guard::default() };
        g.counted.insert(6);
        g.counters.push([0.0, 0.0, 0.0]);
        let old: Site = Site::default();
        assert_eq!(old.shut_why(&free, &g), Some(W::Counted));
        let wild: Guard = Guard { dungeon: false, ..g.clone() };
        assert_eq!(old.shut_why(&field, &wild), Some(W::Counted));
        let mut all: Site = Site { fit: Some(&t), ..Site::default() };
        assert_eq!(all.shut_why(&free, &g), None);
        assert_eq!(all.shut_why(&field, &wild), None);
        all.locked.insert(7);
        assert_eq!(all.shut_why(&held, &g), Some(W::Locked));
        assert!(g.blade(&free));
    }

    fn group(refs: &[u64]) -> Node {
        let r: Vec<Node> = refs.iter().map(|h| Node::Map(vec![("Id".to_string(), Node::Str("x".to_string())), ("Reference".to_string(), Node::U64(*h))])).collect();
        Node::Map(vec![("References".to_string(), Node::Arr(r))])
    }

    #[test]
    fn a_locking_door_owned_by_a_counter_group_frees_its_neighbours_in_all_kinds_only() {
        let t: sf::Table = sf::Table::default();
        let lock: Vec<(&str, Node)> = vec![(LOCK_KEY, Node::Bool(true))];
        let owned: Node = foe("Obj_Door_Shutter", 10, [0.0, 0.0, 0.0], None, lock.clone());
        let plain: Node = foe("Obj_Door_Shutter", 11, [500.0, 0.0, 0.0], None, lock);
        let counter: Node = foe("Obj_EnemyCounter", 12, [0.0, 0.0, 0.0], None, Vec::new());
        let near_owned: Node = foe("Enemy_Keese", 13, [10.0, 0.0, 0.0], Some(4), Vec::new());
        let near_plain: Node = foe("Enemy_Keese", 14, [510.0, 0.0, 0.0], Some(4), Vec::new());
        let acts: Vec<Node> = vec![owned, plain, counter, near_owned.clone(), near_plain.clone()];
        let got: Set<u64> = crate::difficulty::gate_scan::counter_doors(&acts, &[group(&[10, 12, 13]), group(&[11, 14])]);
        assert_eq!(got, Set::from([10]));
        let g: Guard = Guard::default();
        let old: Site = site(&acts, None);
        assert_eq!(old.shut_why(&near_owned, &g), Some(W::Locked));
        assert_eq!(old.shut_why(&near_plain, &g), Some(W::Locked));
        let mut all: Site = site_with(&acts, None, &got);
        all.fit = Some(&t);
        assert_eq!(all.shut_why(&near_owned, &g), None);
        assert_eq!(all.shut_why(&near_plain, &g), Some(W::Locked));
        assert!(all.locks.len() == 1 && old.locks.len() == 2);
        let room_door: Node = foe("Obj_Door_Shutter", 20, [0.0, 0.0, 0.0], Some(9), vec![(LOCK_KEY, Node::Bool(true))]);
        let inside: Node = foe("Enemy_Keese", 21, [300.0, 0.0, 0.0], Some(9), Vec::new());
        let by_room: Site = site_with(&[room_door.clone(), inside.clone()], None, &Set::from([20]));
        assert!(by_room.locked.is_empty());
        assert!(site(&[room_door, inside], None).locked.contains(&9));
    }

    #[test]
    fn in_all_kinds_timed_rooms_take_only_sword_kinds_and_never_a_bari_or_a_lizalfos() {
        let list: Vec<Node> = vec![foe("Enemy_Wolfos", 1, [0.0, 0.0, 0.0], Some(1), Vec::new()), foe("Enemy_Wolfos", 2, [200.0, 0.0, 200.0], Some(2), Vec::new())];
        let kinds: Vec<Node> = ["Enemy_Bari", "Enemy_Lizalfos", "Enemy_Beamos", "Enemy_Keese", "Enemy_Tektite_Red", "Enemy_Poe", "Enemy_Octorok", "Enemy_Wallmaster"]
            .iter()
            .enumerate()
            .map(|(i, g)| foe(g, 0x8_0000_0000 + i as u64, [900.0, 50.0, 900.0], Some(99), vec![("Far", Node::Bool(true))]))
            .collect();
        let both: Vec<Node> = list.iter().chain(kinds.iter()).cloned().collect();
        let mut seen: Map<u64, u32> = Map::new();
        for a in &both {
            tally(a, &mut seen);
        }
        let pool: Pool = Pool { here: Default::default(), all: swap::donors_with(&both, &seen, &swap::pick_all) };
        let t: sf::Table = sf::table().unwrap();
        let fl: Ground = floor();
        let mut s: Site = site(&list, Some(&fl));
        s.fit = Some(&t);
        let k: &Kind = sf::source("Enemy_Wolfos").unwrap();
        let names = |g: &Guard, a: &Node| -> Vec<&'static str> { options("GerudoTrainingGround", a, k, &pool, g, &s, &[], true).into_iter().map(|o| o.0.gyaml).collect() };
        let g: Guard = swap::guard("GerudoTrainingGround", &list, &seen);
        assert!(g.timed(&list[0]) && g.blade(&list[0]) && !g.timed(&list[1]));
        let open: Vec<&'static str> = names(&g, &list[1]);
        let timed: Vec<&'static str> = names(&g, &list[0]);
        eprintln!("room 2 {open:?} room 1 {timed:?}");
        assert!(open.iter().any(|n| swap::TIMED_NOT.contains(n) || swap::HARD.contains(n)), "{open:?}");
        assert!(!timed.is_empty() && timed.iter().all(|n| !swap::TIMED_NOT.contains(n) && !swap::HARD.contains(n)), "{timed:?}");
        assert!(swap::guard("CrumblingGanonCastle", &list, &seen).timed(&list[1]));
        assert!(!swap::guard("ForestTemple", &list, &seen).timed(&list[0]));
    }

    #[test]
    fn no_enemy_becomes_a_red_bubble_in_any_kind_mode() {
        let g: Ground = floor();
        let mut moved: usize = 0;
        for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            for from in ["Enemy_Wolfos", "Enemy_Keese", "Enemy_Poe", "Enemy_Bubble_Red"] {
                let mut list: Vec<Node> = row(from, 12, Some(3), if from == "Enemy_Wolfos" { 0.0 } else { 3.5 });
                list.push(foe("Enemy_Bubble_Red", 0x8_0000_0100, [900.0, 50.0, 900.0], Some(99), vec![("Far", Node::Bool(true))]));
                let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), seed);
                moved += sw.len();
                assert!(sw.iter().all(|s| s.2 != "Enemy_Bubble_Red"), "{from} {sw:?}");
            }
        }
        assert!(moved > 0);
    }

    #[test]
    fn an_ordinary_room_is_under_the_cap_only_below_its_kinds_max_per_room() {
        let mut m: Map<String, u32> = Map::new();
        assert!(under_cap(Some(&m), "Enemy_MiddleBoss_DarkLink") && under_cap(None, "Enemy_Wolfos"));
        m.insert("Enemy_MiddleBoss_DarkLink".to_string(), 1);
        assert!(!under_cap(Some(&m), "Enemy_MiddleBoss_DarkLink"));
        m.insert("Enemy_Wolfos".to_string(), 50);
        assert!(under_cap(Some(&m), "Enemy_Wolfos"));
    }

    #[test]
    fn one_iron_knuckle_of_any_colour_fills_a_room_for_every_awake_copy() {
        let copies: Vec<&str> = crate::difficulty::knuckles::copies();
        for held in ["Enemy_IronKnuckle_Silver", "Enemy_MiddleBoss_IronKnuckle_Nabooru", copies[0]] {
            let m: Map<String, u32> = [(held.to_string(), 1)].into_iter().collect();
            for c in &copies {
                assert!(under_cap(None, c), "{c}");
                assert!(!under_cap(Some(&m), c), "{held} {c}");
            }
            assert!(under_cap(Some(&m), "Enemy_MiddleBoss_DarkLink"));
        }
        let one: Map<i64, Map<String, u32>> = [(7, [(copies[1].to_string(), 1)].into_iter().collect())].into_iter().collect();
        assert!(!under_map_cap(&one, "ForestTemple", copies[0]) && under_map_cap(&one, "HyruleField_Adult", copies[0]));
        assert!(under_map_cap(&one, "ForestTemple", "Enemy_Wolfos") && under_map_cap(&Map::new(), "ForestTemple", copies[2]));
    }

    #[test]
    fn a_gerudo_fighter_never_joins_a_map_with_the_vanilla_thieves_and_has_no_map_cap() {
        let f: &str = crate::difficulty::gerudo::CLASS;
        let empty: Map<i64, Map<String, u32>> = Map::new();
        assert!(!under_map_cap(&empty, "GerudoFortress_Adult", f));
        assert!(under_map_cap(&empty, "HyruleField_Adult", f) && under_map_cap(&empty, "ForestTemple", f));
        let many: Map<i64, Map<String, u32>> = (0..5).map(|i| (i, [(f.to_string(), 1)].into_iter().collect())).collect();
        assert!(under_map_cap(&many, "ForestTemple", f) && !under_map_cap(&many, "GerudoFortress_Adult", f));
        let m: Map<String, u32> = [(f.to_string(), 1)].into_iter().collect();
        assert!(!under_cap(Some(&m), f) && under_cap(None, f));
    }

    #[test]
    fn walkers_can_become_fliers_or_other_walkers_on_open_floor() {
        let g: Ground = floor();
        let mut kinds: Set<String> = Set::new();
        for seed in ["a", "b", "c", "d"] {
            let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &row("Enemy_Wolfos", 12, Some(3), 0.0), Some(&g), seed);
            for (h, _, to) in &sw {
                kinds.insert(to.clone());
                let n: &Node = out.iter().find(|a| hash_of(a) == Some(*h)).unwrap();
                let k: &Kind = horde::kind(to).unwrap();
                let y: f32 = pos(n).unwrap()[1];
                if k.class == Class::Fly {
                    assert!((y - lift_of(k, true)).abs() < 1e-3, "{to} at {y}");
                } else {
                    assert!(y.abs() < 1e-3, "{to} at {y}");
                }
                assert!(!horde::percher(to));
            }
        }
        let classes: Set<String> = kinds.iter().map(|k| format!("{:?}", horde::kind(k).unwrap().class)).collect();
        assert!(classes.len() >= 3, "{kinds:?}");
    }

    #[test]
    fn a_wall_keese_that_becomes_another_flier_stands_on_the_floor_beneath_it() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let g: Ground = floor();
        let list: Vec<Node> = (0..12u64)
            .map(|i| {
                let mut n: Node = foe("Enemy_Keese", 0x9_0000_0000 + (i << 8), [i as f32 * 30.0, 1.0, 0.0], Some(3), Vec::new());
                n.set("Rotate", Node::Arr(vec![Node::F32(-FRAC_PI_2), Node::F32(0.0), Node::F32(PI)]));
                n
            })
            .collect();
        let mut away: usize = 0;
        for seed in ["a", "b", "c", "d"] {
            let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), seed);
            for (h, _, to) in &sw {
                let n: &Node = out.iter().find(|a| hash_of(a) == Some(*h)).unwrap();
                if horde::percher(to) {
                    continue;
                }
                away += 1;
                let k: &Kind = horde::kind(to).unwrap();
                assert!((pos(n).unwrap()[1] - lift_of(k, true)).abs() < 1e-3, "{to} at {}", pos(n).unwrap()[1]);
                assert_eq!(n.get("Rotate").and_then(|r| r.as_arr()).map(|r| r.len()), Some(3));
            }
        }
        assert!(away >= 10, "{away}");
    }

    #[test]
    fn without_a_floor_a_walker_only_takes_a_looser_walker_or_a_flier() {
        for seed in ["a", "b", "c", "d", "e", "f"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &row("Enemy_TorchSlug", 10, Some(3), 0.0), None, seed);
            for (_, _, to) in &sw {
                let k: &Kind = horde::kind(to).unwrap();
                assert!(k.class == Class::Fly || rank(k.class) >= Some(1), "{to}");
                assert!(k.class == Class::Gentle || !horde::big(to), "{to}");
            }
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &row("Enemy_Poe", 10, Some(3), 0.0), None, seed);
            assert!(sw.iter().all(|s| horde::kind(&s.2).unwrap().class == Class::Fly), "{sw:?}");
        }
    }

    #[test]
    fn a_flier_comes_down_to_walk_only_over_a_floor_and_never_over_lava() {
        let g: Ground = floor();
        let mut walked: usize = 0;
        for seed in ["a", "b", "c", "d"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &row("Enemy_Poe", 10, Some(3), 0.0), Some(&g), seed);
            walked += sw.iter().filter(|s| horde::kind(&s.2).unwrap().class != Class::Fly).count();
            let mut hot: Vec<Node> = row("Enemy_Poe", 10, Some(3), 0.0);
            hot.push(foe("DodongoCaven_LavaSet", 0x6_0000_0001, [0.0, -5.0, 0.0], None, Vec::new()));
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &hot, Some(&g), seed);
            assert!(sw.iter().all(|s| horde::kind(&s.2).unwrap().class == Class::Fly), "{sw:?}");
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &row("Enemy_Keese", 10, Some(3), 3.5), Some(&g), seed);
            assert!(sw.iter().all(|s| horde::kind(&s.2).unwrap().class == Class::Fly), "{sw:?}");
        }
        assert!(walked > 0);
    }

    #[test]
    fn locked_and_counted_rooms_keep_every_enemy() {
        let g: Ground = floor();
        let mut list: Vec<Node> = row("Enemy_Wolfos", 6, Some(5), 0.0);
        list.push(foe("Obj_DodongoCave_SwitchShutter_A_01", 0x7_0000_0001, [0.0, 0.0, 50.0], Some(5), vec![(LOCK_KEY, Node::Bool(true))]));
        list.extend(row("Enemy_Wolfos", 6, Some(6), 0.0).into_iter().enumerate().map(|(i, mut a)| {
            a.set("Hash", Node::U64(0xA_0000_0000 + i as u64));
            a.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(0xA_0000_0000 + i as u64))]))]));
            a
        }));
        list.push(foe("Obj_EnemyCounter_A_09", 0x7_0000_0002, [0.0, 0.0, 50.0], Some(6), Vec::new()));
        list.extend(row("Enemy_ReDead", 6, Some(7), 0.0).into_iter().enumerate().map(|(i, mut a)| {
            a.set("Hash", Node::U64(0xB_0000_0000 + i as u64));
            a.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(0xB_0000_0000 + i as u64))]))]));
            a
        }));
        for seed in ["a", "b", "c", "d", "e"] {
            let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("DodongoCavern", &list, Some(&g), seed);
            assert!(!sw.is_empty());
            for (p, q) in list.iter().zip(out.iter()) {
                if matches!(room(p), Some(5) | Some(6)) {
                    assert_eq!(p, q);
                }
            }
        }
        let mut field: Vec<Node> = row("Enemy_Wolfos", 4, None, 0.0);
        field.push(foe("Obj_UnderTheGrave_SwitchShutter_A_01", 0x7_0000_0003, [10.0, 0.0, 0.0], None, vec![(LOCK_KEY, Node::Bool(true))]));
        for seed in ["a", "b", "c"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("Graveyard_Adult", &field, Some(&g), seed);
            assert!(sw.iter().all(|s| s.0 >= 0x9_0000_0000 + (2 << 8)), "{sw:?}");
        }
    }

    #[test]
    fn a_big_kind_needs_room_and_distance_from_other_big_ones() {
        let g: Ground = floor();
        let close: Vec<Node> = (0..8).map(|i| foe("Enemy_TorchSlug", 0x9_0000_0000 + (i << 8), [i as f32 * 3.0, 0.0, 0.0], Some(2), Vec::new())).collect();
        for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            let (out, _): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &close, Some(&g), seed);
            let bigs: Vec<[f32; 3]> = out.iter().filter(|a| horde::big(gyaml(a))).filter_map(pos).collect();
            assert!(bigs.len() <= 1, "{bigs:?}");
        }
    }

    #[test]
    fn near_an_arrival_a_swap_keeps_the_ground_class() {
        let g: Ground = floor();
        let mut list: Vec<Node> = [[25.0, 0.0, 0.0], [30.0, 0.0, 10.0], [35.0, 0.0, 0.0]].iter().enumerate().map(|(i, p)| foe("Enemy_Wolfos", 0x9_0000_0000 + i as u64, *p, Some(1), Vec::new())).collect();
        list.push(foe("StartPos", 0x7_0000_0004, [30.0, 0.0, 0.0], Some(1), Vec::new()));
        for seed in ["a", "b", "c", "d", "e", "f"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), seed);
            assert!(sw.iter().all(|s| horde::kind(&s.2).unwrap().class == Class::Flat), "{sw:?}");
        }
    }

    #[test]
    fn near_an_arrival_a_small_walker_never_becomes_a_big_one() {
        let g: Ground = floor();
        let mut list: Vec<Node> = (0..6).map(|i| foe("Enemy_TorchSlug", 0x9_0000_0000 + i as u64, [20.0 + i as f32 * 1.5, 0.0, 0.0], Some(1), Vec::new())).collect();
        list.push(foe("StartPos", 0x7_0000_0004, [20.0, 0.0, 0.0], Some(1), Vec::new()));
        let far: Vec<Node> = (0..6).map(|i| foe("Enemy_TorchSlug", 0x9_0000_0000 + i as u64, [i as f32 * 30.0, 0.0, 0.0], Some(1), Vec::new())).collect();
        let mut grown: usize = 0;
        for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), seed);
            assert!(sw.iter().all(|s| !horde::big(&s.2)), "{sw:?}");
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &far, Some(&g), seed);
            grown += sw.iter().filter(|s| horde::big(&s.2)).count();
        }
        assert!(grown > 0, "away from an arrival a small walker can still grow");
    }

    #[test]
    fn near_an_arrival_a_kill_room_spot_takes_a_small_flier_and_no_other_kind() {
        let g: Ground = floor();
        let list: Vec<Node> = vec![foe("Enemy_Wolfos", 0x9_0000_0001, [25.0, 0.0, 0.0], Some(1), Vec::new()), foe("StartPos", 0x7_0000_0004, [25.0, 0.0, 0.0], Some(1), Vec::new())];
        let mut seen: Map<u64, u32> = Map::new();
        for a in &list {
            tally(a, &mut seen);
        }
        let gd: Guard = swap::guard("ForestTemple", &list, &seen);
        let s: Site = site(&list, Some(&g));
        let p: [f32; 3] = [25.0, 0.0, 0.0];
        assert!(s.calm(p));
        let k: &Kind = horde::kind("Enemy_Wolfos").unwrap();
        let keese: &Kind = horde::kind("Enemy_Keese").unwrap();
        let walker: &Kind = horde::kind("Enemy_TorchSlug").unwrap();
        assert!(small_flier(keese) && !small_flier(walker));
        assert_eq!(wide_why("ForestTemple", p, k, keese, &gd, &s, &[]).err(), Some(W::Arrival), "outside kill rooms the arrival rule stands");
        assert_eq!(wide_why_at("ForestTemple", p, k, walker, &gd, &s, &[], true).err(), Some(W::Arrival));
        assert_eq!(wide_why_at("ForestTemple", p, k, keese, &gd, &s, &[], true).err(), Some(W::Percher), "a Keese still needs a perch");
        let biri: &Kind = horde::kind("Enemy_Biri").unwrap();
        assert_eq!(wide_why("ForestTemple", p, k, biri, &gd, &s, &[]).err(), Some(W::Arrival));
        assert!(wide_why_at("ForestTemple", p, k, biri, &gd, &s, &[], true).is_ok());
    }

    #[test]
    fn an_outdoor_hanging_spot_takes_another_hanging_kind_but_never_a_wallmaster() {
        let sp: sf::Spot = sf::Spot { map: "ZoraFountain_Child".to_string(), hash: 1, kind: "Enemy_Skulltula_Truth".to_string(), medium: "hanging".to_string(), clear: Some(3.0), width: Some(6.0), ceiling: Some(6.0), roof: Some(4.0), nearest: None, measured: true };
        let truth: &Kind = sf::source("Enemy_Skulltula_Truth").unwrap();
        let skull: &Kind = horde::kind(sk::HANGING).unwrap();
        let wall: &Kind = horde::kind(sk::CEILING).unwrap();
        let g: Guard = Guard::default();
        assert!(!swap::fits("ZoraFountain_Child", skull, &g));
        assert!(hangs(truth, skull, Some(&sp)));
        assert!(swap::fits_in("ZoraFountain_Child", skull, &g, true));
        assert!(!hangs(truth, wall, Some(&sp)));
        assert!(!hangs(truth, skull, None));
        let walker: &Kind = horde::kind("Enemy_Wolfos").unwrap();
        assert!(!hangs(walker, skull, Some(&sp)));
    }

    #[test]
    fn no_new_like_like_where_the_logic_can_ask_for_a_tunic() {
        let g: Ground = floor();
        let mut liked: usize = 0;
        for seed in ["a", "b", "c", "d", "e", "f", "g", "h"] {
            for m in TUNIC_MAPS {
                let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run(m, &row("Enemy_TorchSlug", 10, Some(3), 0.0), Some(&g), seed);
                assert!(sw.iter().all(|s| s.2 != LIKE_LIKE), "{m} {sw:?}");
            }
            let (_, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("SpiritTemple", &row("Enemy_TorchSlug", 10, Some(3), 0.0), Some(&g), seed);
            liked += sw.iter().filter(|s| s.2 == LIKE_LIKE).count();
        }
        assert!(liked > 0, "the Spirit Temple can get a Like Like again");
    }

    #[test]
    fn a_measured_spot_still_keeps_tektites_out_of_indoor_boxes_and_the_leever_gate_out_of_tight_rooms() {
        let fl: Ground = floor();
        let mut t: sf::Table = sf::table().unwrap();
        let wide: sf::Body = t.body("Enemy_Wolfos").unwrap().clone();
        t.bodies.insert(swap_rules::GATE.gyaml.to_string(), sf::Body { kind: swap_rules::GATE.gyaml.to_string(), ..wide });
        let map: &str = "HyruleField_Adult";
        let a: Node = foe("Enemy_Wolfos", 0x77, [0.0, 0.0, 0.0], Some(5), Vec::new());
        let sp: sf::Spot = sf::Spot { map: map.to_string(), hash: 0x77, kind: "Enemy_Wolfos".to_string(), medium: "floor".to_string(), clear: Some(8.0), width: Some(20.0), ceiling: None, roof: None, nearest: None, measured: true };
        t.spots.insert((map.to_string(), 0x77), sp);
        let s: Site = Site { ground: Some(&fl), fit: Some(&t), ..Site::default() };
        let k: &Kind = sf::source("Enemy_Wolfos").unwrap();
        let open: Guard = Guard::default();
        let mut indoor: Guard = Guard::default();
        indoor.spots.zones.push(swap_rules::Zone { c: [0.0, 0.0, 0.0], half: [10.0, 10.0, 10.0], yaw: 0.0 });
        let mut shut: Guard = Guard::default();
        shut.spots.locked.insert(5);
        assert!(measured(map, &a, &t).is_some());
        for (to, g) in [("Enemy_Tektite_Red", &indoor), ("Enemy_Tektite_Blue", &indoor), (swap_rules::GATE.gyaml, &shut)] {
            assert!(option_why(map, &a, k, to, &open, &s, &[], true).is_ok(), "{to} fits the open spot");
            assert_eq!(option_why(map, &a, k, to, g, &s, &[], true).err(), Some(W::RoomRule), "{to}");
            assert_eq!(choice_why(map, &a, k, to, g, &s, &[], true), Err(W::RoomRule), "{to}");
        }
    }

    #[test]
    fn each_placement_draws_from_its_own_stream() {
        let g: Ground = floor();
        let list: Vec<Node> = row("Enemy_Wolfos", 12, Some(3), 0.0);
        let (_, a): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), "x");
        assert_eq!(a, run("ForestTemple", &list, Some(&g), "x").1);
        assert_ne!(a, run("ForestTemple", &list, Some(&g), "y").1);
        let mut r1: Rng = rng_for("x", "ForestTemple", 5);
        let mut r2: Rng = rng_for("x", "ForestTemple", 6);
        assert_ne!((0..4).map(|_| r1.below(1000)).collect::<Vec<u64>>(), (0..4).map(|_| r2.below(1000)).collect::<Vec<u64>>());
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    struct Scan {
        maps: std::collections::BTreeMap<String, Vec<Node>>,
        seen: Map<u64, u32>,
    }

    fn scan(rf: &mut crate::romfs::Romfs) -> Scan {
        let mut sc: Scan = Scan { maps: std::collections::BTreeMap::new(), seen: Map::new() };
        for f in crate::difficulty::extras::files(rf).unwrap() {
            let y: crate::byml::Byml = rf.read_byml(&f).unwrap();
            tally(&y.root, &mut sc.seen);
            if !f.ends_with(crate::difficulty::extras::EXT) || !f.starts_with(swap::SCENES) || f.starts_with(crate::difficulty::extras::SKIP_DIR) {
                continue;
            }
            let Some(m) = horde::map_of(&f) else {
                continue;
            };
            sc.maps.entry(m).or_default().extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
        }
        sc
    }

    fn dungeon(map: &str) -> &str {
        map.split('_').next().unwrap_or(map)
    }

    #[test]
    fn no_locked_or_counted_room_changes_and_every_new_kind_has_its_pack_in_twenty_seeds() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let sc: Scan = scan(&mut rf);
        let mut doors: usize = 0;
        let mut why: std::collections::BTreeMap<String, [usize; 6]> = std::collections::BTreeMap::new();
        for (map, van) in &sc.maps {
            if !horde::wanted(map) || horde::SKIP_PREFIX.iter().any(|p| map.starts_with(p)) {
                continue;
            }
            let g: Guard = swap::guard(map, van, &sc.seen);
            let s: Site = site(van, None);
            doors += van.iter().filter(|a| locking(a)).count();
            let row: &mut [usize; 6] = why.entry(dungeon(map).to_string()).or_default();
            for a in van.iter().filter(|a| swap::class(gyaml(a)).is_some()) {
                let i: usize = if !swap::free(a, &sc.seen) {
                    1
                } else if g.barred(a) {
                    2
                } else if s.shut(a, &g) {
                    3
                } else if swap::SOURCES.contains(&gyaml(a)) || (swap::kept(map, gyaml(a)) && gyaml(a) != swap::BABY) {
                    4
                } else {
                    5
                };
                row[0] += 1;
                row[i] += 1;
            }
        }
        for (d, r) in &why {
            eprintln!("exclusions|{d}|pool kinds {}|referenced {}|boss or miniboss {}|locked or counted room {}|kept or logic source {}|free {}", r[0], r[1], r[2], r[3], r[4], r[5]);
        }
        assert!(doors >= 30, "{doors} locking doors");
        let hot: Vec<&String> = sc.maps.iter().filter(|(m, v)| horde::wanted(m) && site(v, None).lava).map(|(m, _)| m).collect();
        eprintln!("maps with lava: {hot:?}");
        for m in ["FireTemple", "DodongoCavern", "InsideGanonCastle", "DeathMountainCrater_Adult", "DeathMountainCrater_Child"] {
            assert!(hot.iter().any(|h| h.as_str() == m), "{m} has lava");
        }
        assert!(!hot.iter().any(|h| h.starts_with("ForestTemple") || h.starts_with("HyruleField")), "{hot:?}");
        assert!(TUNIC_MAPS.iter().all(|m| rf.has_dir(&format!("Banc/{m}")).unwrap()));
        let mut total: usize = 0;
        let mut crossed: usize = 0;
        let mut to: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for i in 0..20 {
            let seed: String = format!("any-{i}");
            let all: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made_as(&mut rf, &none, &seed, swap::SHARE, swap::Mode::Any).unwrap();
            for (o, ss) in &all {
                let map: String = horde::map_of(&o.path).unwrap();
                let van: &[Node] = &sc.maps[&map];
                let g: Guard = swap::guard(&map, van, &sc.seen);
                let s: Site = site(van, None);
                let now: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                let was: crate::byml::Byml = rf.read_byml(&o.path).unwrap();
                let b: &[Node] = now.root.get("Actors").unwrap().as_arr().unwrap();
                let a: &[Node] = was.root.get("Actors").unwrap().as_arr().unwrap();
                assert_eq!(a.len(), b.len());
                assert_eq!(a.iter().zip(b.iter()).filter(|(p, q)| p != q).count(), ss.len(), "{}", o.path);
                for w in ss {
                    let p: &Node = van.iter().find(|x| hash_of(x) == Some(w.hash)).unwrap();
                    assert!(!s.shut(p, &g), "seed {seed}: {map} {} {:x} in a locked or counted room became {}", w.from, w.hash, w.to);
                    assert!(swap::free(p, &sc.seen) && !g.barred(p) && !swap::SOURCES.contains(&w.from.as_str()));
                    let (kf, kt): (&Kind, &Kind) = (swap::class(&w.from).or_else(|| sk::wall(&w.from)).unwrap(), swap::class(&w.to).unwrap());
                    let on_wall: bool = kf.gyaml == sk::WALL;
                    assert!(!on_wall || (swap::child(&map) && horde::percher(kt.gyaml)), "{map}: a wall Skulltula became a {}", kt.gyaml);
                    assert!(kt.gyaml == swap_rules::GATE.gyaml || rf.has(&format!("Pack/Actor/{}.pack.zs", kt.gyaml)).unwrap(), "{} has no pack", kt.gyaml);
                    assert!(swap::fits(&map, kt, &g), "{} does not fit {map}", kt.gyaml);
                    assert!(!matches!(kt.class, Class::Water | Class::Sand | Class::Ceiling) || kt.class == kf.class, "{map}: {} -> {}", kf.gyaml, kt.gyaml);
                    assert!(!matches!(kf.class, Class::Water | Class::Sand | Class::Ceiling) || kt.class == kf.class, "{map}: {} -> {}", kf.gyaml, kt.gyaml);
                    assert!(!horde::percher(kt.gyaml) || horde::percher(kf.gyaml) || on_wall);
                    assert!(!(kf.class == Class::Fly && kt.class != Class::Fly && (horde::percher(kf.gyaml) || s.lava)), "{map}: {} -> {}", kf.gyaml, kt.gyaml);
                    assert!(kt.gyaml != LIKE_LIKE || !TUNIC_MAPS.iter().any(|m| map.starts_with(m)), "{map} got a {}", kt.gyaml);
                    if horde::big(kt.gyaml) && !horde::big(kf.gyaml) {
                        assert!(!s.calm(pos(p).unwrap()), "{map}: a big {} next to an arrival", kt.gyaml);
                    }
                    if swap::child(&map) {
                        assert!(swap::beat(kt.gyaml) == swap::Beat::Blade || (kf.gyaml == sk::HANGING && kt.gyaml == sk::CEILING && !swap_rules::tight(&g, p)), "{map} got {}", kt.gyaml);
                    }
                    let q: &Node = b.iter().find(|x| hash_of(x) == Some(w.hash)).unwrap();
                    assert_eq!(crate::difficulty::tektites::plain(gyaml(q)), kt.gyaml);
                    assert_eq!(room(p), room(q));
                    let (pp, pq): ([f32; 3], [f32; 3]) = (pos(p).unwrap(), pos(q).unwrap());
                    let slide: f32 = if horde::percher(kf.gyaml) && !horde::percher(kt.gyaml) { swap::WALL_OUT + 1e-3 } else { 0.0 };
                    assert!((pp[0] - pq[0]).hypot(pp[2] - pq[2]) <= slide && (pp[1] - pq[1]).abs() <= 7.0, "{map} {:?} -> {:?}", pp, pq);
                    if kf.class != kt.class {
                        crossed += 1;
                    }
                    *to.entry(kt.gyaml.to_string()).or_insert(0) += 1;
                    total += 1;
                }
            }
        }
        eprintln!("{total} swaps over 20 seeds, {crossed} across ground classes; kinds used {to:?}");
        assert!(total > 1000 && crossed * 10 > total && to.len() >= 5, "{total} {crossed} {to:?}");
        let ground: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made(&mut rf, &none, "any-0").unwrap();
        let mut old: usize = 0;
        for w in ground.iter().flat_map(|x| x.1.iter()) {
            let van: &[Node] = &sc.maps[&w.map];
            let p: &Node = van.iter().find(|x| hash_of(x) == Some(w.hash)).unwrap();
            if site(van, None).locked.iter().any(|r| room(p) == Some(*r)) {
                old += 1;
            }
        }
        eprintln!("the Same ground option changes {old} enemies in rooms with a locking door for seed any-0 (unchanged behaviour)");
    }

    #[test]
    fn the_report_lists_every_changed_room_with_its_enemies_and_rule() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let all: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made_as(&mut rf, &none, "game", swap::SHARE, swap::Mode::Any).unwrap();
        let sc: Scan = scan(&mut rf);
        let mut rooms: std::collections::BTreeMap<(String, String), Vec<String>> = std::collections::BTreeMap::new();
        for w in all.iter().flat_map(|x| x.1.iter()) {
            let p: &Node = sc.maps[&w.map].iter().find(|x| hash_of(x) == Some(w.hash)).unwrap();
            let r: String = match (room(p), pos(p)) {
                (Some(r), _) => format!("room {r}"),
                (None, Some(q)) => format!("near {:.0} {:.0} {:.0}", q[0], q[1], q[2]),
                _ => "?".to_string(),
            };
            rooms.entry((w.map.clone(), r)).or_default().push(format!("{} -> {}", w.from.trim_start_matches("Enemy_"), w.to.trim_start_matches("Enemy_")));
        }
        for ((m, r), v) in &rooms {
            eprintln!("room|{m}|{r}|{}|rule unchanged: no locking door, counter, group or link waits on these enemies", v.join(", "));
        }
        assert!(!rooms.is_empty());
        assert_eq!(rooms.values().map(|v| v.len()).sum::<usize>(), all.iter().map(|x| x.1.len()).sum::<usize>());
    }

    #[test]
    fn every_built_in_preset_generates_the_same_seed_with_the_option_on() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        for p in crate::settings::presets::builtin().unwrap() {
            let base: crate::settings::Settings = p.apply(&crate::settings::Settings::default()).unwrap();
            let mut on: crate::settings::Settings = base.clone();
            on.set(crate::difficulty::RANDOMIZER, crate::settings::Value::s("any")).unwrap();
            for seed in ["er-0", "er-1"] {
                let a: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &base, seed, &crate::slice::generate::GenOpts::default()).unwrap();
                let b: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &on, seed, &crate::slice::generate::GenOpts::default()).unwrap();
                assert_eq!(a.seed_file.placements, b.seed_file.placements, "{} {seed}", p.id);
                assert_eq!(a.seed_file.entrances, b.seed_file.entrances, "{} {seed}", p.id);
                assert_eq!(a.spheres, b.spheres, "{} {seed}", p.id);
                assert_ne!(a.seed_file.settings_string, b.seed_file.settings_string);
            }
        }
    }

    #[test]
    fn beamos_is_a_target_only_with_logic_and_never_a_source() {
        assert!(target(BEAMOS.gyaml, false).is_none());
        assert_eq!(target(BEAMOS.gyaml, true).map(|k| k.gyaml), Some(BEAMOS.gyaml));
        assert!(swap::class(BEAMOS.gyaml).is_none());
        assert_eq!(swap::beat(BEAMOS.gyaml), swap::Beat::More);
        assert_eq!(target("Enemy_Wolfos", true).map(|k| k.gyaml), swap::class("Enemy_Wolfos").map(|k| k.gyaml));
    }

    fn tilted(g: &str, h: u64, p: [f32; 3], r: [f32; 3]) -> Node {
        let mut n: Node = foe(g, h, p, Some(3), Vec::new());
        n.set("Rotate", Node::Arr(r.iter().map(|v| Node::F32(*v)).collect()));
        n
    }

    const WALL_KEESE: [f32; 3] = [-std::f32::consts::FRAC_PI_2, 0.0, std::f32::consts::PI];

    #[test]
    fn a_wall_keeses_replacement_moves_out_from_the_wall_by_the_margin() {
        let a: Node = tilted("Enemy_Keese", 0x7_0000_0001, [10.0, 1.0, 30.0], WALL_KEESE);
        let from: &Kind = horde::kind("Enemy_Keese").unwrap();
        for to in ["Enemy_Bubble_Red", "Enemy_Poe", "Enemy_Biri"] {
            let p: [f32; 3] = pos(&swap::swapped(&a, from, horde::kind(to).unwrap(), &[], true)).unwrap();
            assert!((p[0] - 10.0).abs() < 1e-3 && (p[2] - (30.0 - swap::WALL_OUT)).abs() < 1e-3 && p[1] == 1.0 && (30.0 - p[2]) >= 1.0, "{to}: {p:?}");
        }
        let b: Node = tilted("Enemy_Keese", 0x7_0000_0002, [10.0, 1.0, 30.0], [0.0, 0.0, std::f32::consts::FRAC_PI_2]);
        let q: [f32; 3] = pos(&swap::swapped(&b, from, horde::kind("Enemy_Bubble_Red").unwrap(), &[], true)).unwrap();
        assert!((q[0] - (10.0 - swap::WALL_OUT)).abs() < 1e-3 && (q[2] - 30.0).abs() < 1e-3, "{q:?}");
    }

    #[test]
    fn the_new_height_is_read_where_the_replacement_now_stands() {
        let verts: Vec<[f32; 3]> = vec![[-500.0, 0.0, -500.0], [500.0, 0.0, -500.0], [500.0, 0.0, 29.0], [-500.0, 0.0, 29.0]];
        let g: Ground = Ground::build(&[Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }]);
        let a: Node = tilted("Enemy_Keese", 0x7_0000_0001, [10.0, 1.0, 30.0], WALL_KEESE);
        let s: Site = site(std::slice::from_ref(&a), Some(&g));
        let from: &Kind = horde::kind("Enemy_Keese").unwrap();
        let to: &Kind = horde::kind("Enemy_Bubble_Red").unwrap();
        assert!(g.floor_near(10.0, 1.0, 30.0, FLOOR_BAND, PERCH_DROP).is_none());
        let y: Option<f32> = s.wall_floor(&a, [10.0, 1.0, 30.0], from, to, true);
        assert!(y.is_some_and(|y| (y - lift_of(to, true)).abs() < 1e-4), "{y:?}");
    }

    #[test]
    fn the_any_kind_swap_keeps_the_pushed_out_spot() {
        let verts: Vec<[f32; 3]> = vec![[-500.0, 0.0, -500.0], [500.0, 0.0, -500.0], [500.0, 0.0, 29.0], [-500.0, 0.0, 29.0]];
        let g: Ground = Ground::build(&[Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }]);
        let list: Vec<Node> = (0..40u64).map(|i| tilted("Enemy_Keese", 0x7_2000_0000 + (i << 8), [10.0 + 6.0 * i as f32, 1.0, 30.0], WALL_KEESE)).collect();
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), "wall");
        let mut away: usize = 0;
        for (a, b) in list.iter().zip(out.iter()) {
            let Some(s) = sw.iter().find(|s| Some(s.0) == hash_of(a)) else {
                continue;
            };
            let (p, q): ([f32; 3], [f32; 3]) = (pos(a).unwrap(), pos(b).unwrap());
            if horde::percher(&s.2) {
                assert!(p == q, "{}", s.2);
                continue;
            }
            away += 1;
            assert!((q[0] - p[0]).abs() < 1e-3 && (q[2] - (p[2] - swap::WALL_OUT)).abs() < 1e-3, "{} {q:?}", s.2);
        }
        assert!(away >= 10, "{away}");
    }

    #[test]
    fn a_wall_keese_with_no_floor_at_the_pushed_spot_stays_on_its_wall_spot() {
        let verts: Vec<[f32; 3]> = vec![[-500.0, 0.0, -500.0], [500.0, 0.0, -500.0], [500.0, 0.0, 20.0], [-500.0, 0.0, 20.0]];
        let g: Ground = Ground::build(&[Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }]);
        let list: Vec<Node> = (0..40u64).map(|i| tilted("Enemy_Keese", 0x7_3000_0000 + (i << 8), [10.0 + 6.0 * i as f32, 1.0, 30.0], WALL_KEESE)).collect();
        let (out, sw): (Vec<Node>, Vec<(u64, String, String)>) = run("ForestTemple", &list, Some(&g), "wall-pit");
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
    fn only_a_wall_keese_is_pushed_out() {
        let from: &Kind = horde::kind("Enemy_Keese").unwrap();
        let to: &Kind = horde::kind("Enemy_Bubble_Red").unwrap();
        for (h, rot) in [(1u64, [0.0, 1.0, 0.0]), (2, [std::f32::consts::PI, 0.4, 0.0]), (3, [0.0, 0.3, 0.0])] {
            let a: Node = tilted("Enemy_Keese", 0x7_1000_0000 + h, [10.0, 20.0, 30.0], rot);
            let p: [f32; 3] = pos(&swap::swapped(&a, from, to, &[], true)).unwrap();
            assert!(p[0] == 10.0 && p[2] == 30.0, "{h}: {p:?}");
        }
        let b: Node = tilted("Enemy_Poe", 0x7_1000_0010, [10.0, 20.0, 30.0], WALL_KEESE);
        let w: [f32; 3] = pos(&swap::swapped(&b, horde::kind("Enemy_Poe").unwrap(), to, &[], true)).unwrap();
        assert!(w[0] == 10.0 && w[2] == 30.0, "{w:?}");
        let c: Node = tilted("Enemy_Keese", 0x7_1000_0011, [10.0, 20.0, 30.0], WALL_KEESE);
        assert_eq!(pos(&swap::swapped(&c, from, horde::kind("Enemy_Keese_Ice").unwrap(), &[], true)), pos(&c));
    }

    const MESH_CLEAR: f32 = 0.43;

    #[test]
    fn the_wall_keeses_in_the_games_maps_reach_the_walk_mesh_only_once_pushed_out() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let m: crate::difficulty::gate_scan::Maps = crate::difficulty::gate_scan::maps(&mut rf).unwrap();
        let from: &Kind = horde::kind("Enemy_Keese").unwrap();
        let to: &Kind = horde::kind("Enemy_Bubble_Red").unwrap();
        let (mut all, mut before, mut after): (usize, usize, usize) = (0, 0, 0);
        let (mut moved, mut stayed): (usize, usize) = (0, 0);
        for (map, acts) in &m.acts {
            let Some(g) = crate::difficulty::ground::load(&mut rf, map).unwrap() else {
                continue;
            };
            for a in acts.iter().filter(|a| gyaml(a) == from.gyaml && matches!(swap::perch(a, from, to), Some((swap::Mount::Wall, _)))) {
                let n: Node = swap::swapped(a, from, to, &[], true);
                let (Some(p), Some(q)) = (pos(a), pos(&n)) else {
                    continue;
                };
                all += 1;
                let reach = |at: [f32; 3]| g.floor_near(at[0], p[1], at[2], 1.0, 8.0).is_some_and(|(y, _)| g.clear([at[0], y, at[2]]) >= MESH_CLEAR);
                before += usize::from(reach(p));
                after += usize::from(reach(q));
                let s: Site = site(acts, Some(&g));
                let y: Option<f32> = s.wall_floor(a, p, from, to, true);
                let mut placed: Node = n.clone();
                swap::place(a, &mut placed, y, y.is_some());
                let r: [f32; 3] = pos(&placed).unwrap();
                if y.is_some() {
                    moved += 1;
                    assert!(g.floor_near(r[0], r[1], r[2], 1.0, 8.0).is_some(), "{map}: moved onto no floor {r:?}");
                } else {
                    stayed += 1;
                    assert!(r[0] == p[0] && r[2] == p[2], "{map}: {p:?} -> {r:?}");
                }
            }
        }
        println!("wall Keese {all}: over the walk mesh with clearance {MESH_CLEAR} before the push {before}, after {after}; with a floor at the pushed spot {moved} move, {stayed} stay");
        assert!(all >= 36 && before == 0 && after >= 25 && moved >= after && moved + stayed == all, "{all} {before} {after} {moved} {stayed}");
    }

    #[test]
    fn a_wall_skullwalltula_takes_a_flier_off_the_wall_and_a_walker_only_onto_floor_within_reach_in_all_kinds() {
        let g: Ground = floor();
        let t: sf::Table = sf::Table::default();
        let wk: &Kind = horde::kind(sk::WALL).unwrap();
        let bubble: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let wolfos: &Kind = horde::kind("Enemy_Wolfos").unwrap();
        let low: Node = tilted(sk::WALL, 0x7_0000_0011, [10.0, 4.0, 30.0], WALL_KEESE);
        let high: Node = tilted(sk::WALL, 0x7_0000_0012, [10.0, 10.0, 30.0], WALL_KEESE);
        let flat: Node = foe(sk::WALL, 0x7_0000_0013, [10.0, 4.0, 30.0], Some(3), Vec::new());
        assert!(walled(&low, wk) && walled(&high, wk) && !walled(&flat, wk));
        let all: Site = Site { ground: Some(&g), fit: Some(&t), ..Site::default() };
        let old: Site = Site { ground: Some(&g), ..Site::default() };
        let lifted: Option<Fit> = all.fit(&low, wk, bubble, false, &[]);
        assert!(lifted.is_some_and(|f| f.y.is_some_and(|y| y >= 4.0) && !f.big), "{lifted:?}");
        assert_eq!(all.fit(&low, wk, wolfos, false, &[]).map(|f| f.y), Some(Some(0.0)));
        assert_eq!(all.fit(&high, wk, wolfos, false, &[]), None);
        assert!(all.fit(&high, wk, bubble, false, &[]).is_some());
        assert_eq!(old.fit(&low, wk, wolfos, false, &[]), None);
        let gd: Guard = Guard::default();
        assert_eq!(choice_why("Test", &low, wk, "Enemy_Bubble_Green", &gd, &all, &[], false), Ok(()));
        assert!(choice_why("Test", &low, wk, "Enemy_Bubble_Green", &gd, &old, &[], false).is_err());
        assert_eq!(choice_why("Test", &low, wk, "Enemy_Keese", &gd, &all, &[], false), Ok(()));
        let moved: Node = swap::swapped(&low, wk, bubble, &[], false);
        let (p, q): ([f32; 3], [f32; 3]) = (pos(&low).unwrap(), pos(&moved).unwrap());
        assert!((q[2] - (p[2] - swap::WALL_OUT)).abs() < 1e-3 && (q[0] - p[0]).abs() < 1e-3);
        let keese: &Kind = horde::kind("Enemy_Keese").unwrap();
        let to_keese: Node = sk::onto_wall(&low, wk, keese, &[], false);
        assert_eq!(pos(&to_keese), Some(p));
    }

    #[test]
    fn a_wall_skullwalltula_beside_a_counter_owned_lock_is_free_in_all_kinds_and_beside_any_other_lock_is_not() {
        let t: sf::Table = sf::Table::default();
        let lock: Vec<(&str, Node)> = vec![(LOCK_KEY, Node::Bool(true))];
        let door: Node = foe("Obj_Door_Shutter", 10, [0.0, 0.0, 0.0], Some(3), lock);
        let wall: Node = tilted(sk::WALL, 0x7_0000_0014, [10.0, 4.0, 30.0], WALL_KEESE);
        let acts: Vec<Node> = vec![door, wall.clone()];
        let gd: Guard = Guard::default();
        let mut owned: Site = site_with(&acts, None, &Set::from([10]));
        owned.fit = Some(&t);
        let mut other: Site = site(&acts, None);
        other.fit = Some(&t);
        assert_eq!(wall_why("Test", &wall, "Enemy_Keese", &gd, &owned).map(|k| k.gyaml), Ok("Enemy_Keese"));
        assert_eq!(wall_why("Test", &wall, "Enemy_Keese", &gd, &other).err(), Some(W::Tight));
    }

    #[test]
    fn the_wall_skullwalltulas_in_the_games_maps_move_out_from_the_wall_like_the_wall_keese() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let m: crate::difficulty::gate_scan::Maps = crate::difficulty::gate_scan::maps(&mut rf).unwrap();
        let from: &Kind = horde::kind(sk::WALL).unwrap();
        let to: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let (mut all, mut before, mut after, mut mapped): (usize, usize, usize, usize) = (0, 0, 0, 0);
        for (map, acts) in &m.acts {
            let Some(g) = crate::difficulty::ground::load(&mut rf, map).unwrap() else {
                continue;
            };
            mapped += 1;
            for a in acts.iter().filter(|a| gyaml(a) == sk::WALL && walled(a, from)) {
                let n: Node = swap::swapped(a, from, to, &[], true);
                let (Some(p), Some(q)) = (pos(a), pos(&n)) else {
                    continue;
                };
                all += 1;
                let reach = |at: [f32; 3]| g.floor_near(at[0], p[1], at[2], 1.0, 8.0).is_some_and(|(y, _)| g.clear([at[0], y, at[2]]) >= MESH_CLEAR);
                before += usize::from(reach(p));
                after += usize::from(reach(q));
            }
        }
        println!("wall Skullwalltulas {all} in {mapped} maps: over the walk mesh with clearance {MESH_CLEAR} before the push {before}, after {after}");
        assert!(all >= 30 && before == 0 && after >= 10, "{all} {before} {after}");
    }
}
