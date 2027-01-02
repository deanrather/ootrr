use crate::body::{HIDDEN, MOVES, VOID};
use crate::mat::{V3, add, dot, mul};
use crate::reach::{LOOK, Reach, SWIM_SINK};
use crate::rules::{STEP, around, slope_of};
use crate::solid::{Hit, Solid, Touch, Tube, burns, stops};
use crate::water::Pool;

pub const RAYS: usize = 16;
pub const FAR: f64 = 24.0;
pub const BACK_MOST: usize = 3;
pub const CHEST: f64 = 0.8;
pub const FLAT: f64 = 0.05;
pub const ON_UP: f64 = 1.0;
pub const ON_DOWN: f64 = 1.5;
pub const STEEP: f64 = 55.0;
pub const SURFACE: f64 = 0.6;
pub const SLOPE: f64 = 30.0;
pub const WIDEST: f64 = 4.0;
pub const OFFERED: f64 = 8.0;
pub const TALLEST: f64 = 6.0;
pub const ROOF: f64 = 12.0;
pub const TIGHT: f64 = 0.85;
pub const LEAST: f64 = 0.25;
pub const HANG_UP: f64 = 2.0;
pub const HANG_DOWN: f64 = 1.0;
pub const WALL_OFF: f64 = 0.3;
pub const WALL_NEAR: f64 = 0.7;
pub const WALL_DROP: f64 = 3.0;
pub const WALL_BESIDE: f64 = 2.5;

pub const SUNK: f64 = 0.5;

pub const NO_FLOOR: &str = "no_floor_below";
pub const BELOW_FLOOR: &str = "below_its_floor";
pub const FLOATS: &str = "floats_above_floor";
pub const VOID_FLOOR: &str = "void_floor";
pub const UNSEEN_FLOOR: &str = "invisible_floor";
pub const STEEP_FLOOR: &str = "steep_floor";
pub const MOVING_FLOOR: &str = "moving_floor";
pub const NO_WATER: &str = "no_water_here";
pub const UNDER_FLOOR: &str = "under_a_floor";
pub const OVER_ROOF: &str = "above_a_ceiling_back";
pub const BEHIND: &str = "behind_a_wall";
pub const CUT_OFF: &str = "cut_off_from_play";
pub const NO_WALK: &str = "not_walkable_from_play";
pub const IN_WALL: &str = "body_in_collision";
pub const OVER_LAVA: &str = "over_lava";
pub const OVER_DROP: &str = "wall_over_a_drop";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Floor,
    Air,
    Roof,
    Wall,
    Surface,
    Under,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub code: &'static str,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub faults: Vec<Fault>,
    pub foot: Option<V3>,
    pub touches: Vec<Touch>,
    pub on: V3,
    pub head: f64,
    pub back: usize,
    pub lost: usize,
    pub walked: bool,
    pub seen: bool,
    pub top: Option<f64>,
    pub depth: Option<f64>,
    pub hang: Option<f64>,
    pub wall: bool,
    pub moves: bool,
}

pub struct Site<'a> {
    pub solid: &'a Solid,
    pub pool: Option<&'a Pool>,
    pub reach: &'a Reach,
}

fn fault(code: &'static str, note: String) -> Fault {
    Fault { code, note }
}

fn firm(h: &Hit) -> bool {
    stops(h.flags) && h.flags & (HIDDEN | MOVES) == 0
}

fn floor_under(s: &Solid, x: f64, z: f64, y: f64) -> Option<Hit> {
    s.floors(x, z).into_iter().filter(|h| h.at[1] <= y).max_by(|a, b| a.at[1].total_cmp(&b.at[1]))
}

fn floor_at(s: &Solid, x: f64, z: f64, y: f64) -> Option<Hit> {
    let all: Vec<Hit> = s.floors(x, z);
    all.iter().filter(|h| h.at[1] <= y + ON_UP && h.at[1] >= y - ON_DOWN).min_by(|a, b| (a.at[1] - y).abs().total_cmp(&(b.at[1] - y).abs())).copied()
}

pub fn surface(pool: Option<&Pool>, at: V3) -> Option<f64> {
    let p: &Pool = pool?;
    let near: Option<f64> = p.surfaces(at[0], at[2]).into_iter().map(|h| h.surface).filter(|w| (w - at[1]).abs() <= SURFACE).min_by(|a, b| (a - at[1]).abs().total_cmp(&(b - at[1]).abs()));
    near.or_else(|| p.at([at[0], at[1] + FLAT, at[2]]).filter(|h| h.1).map(|h| h.0.surface))
}

pub fn depth_at(site: &Site, at: V3) -> Option<f64> {
    let top: f64 = site.pool?.surfaces(at[0], at[2]).into_iter().map(|h| h.surface).filter(|s| *s > at[1]).reduce(f64::min)?;
    Some(top - at[1])
}

pub fn hang_of(s: &Solid, at: V3) -> Option<f64> {
    let all: Vec<Hit> = s.line(at[0], at[2]);
    all.iter().filter(|h| firm(h) && h.normal[1] < -FLAT && h.at[1] >= at[1] - HANG_DOWN && h.at[1] <= at[1] + HANG_UP).map(|h| h.at[1]).min_by(|a, b| (a - at[1]).abs().total_cmp(&(b - at[1]).abs()))
}

pub fn wall_of(s: &Solid, at: V3) -> Option<V3> {
    let mut best: Option<(f64, V3)> = None;
    for k in 0..RAYS {
        let d: V3 = around(k, RAYS);
        let from: V3 = add(at, mul(d, WALL_OFF));
        let back: V3 = mul(d, -1.0);
        if let Some(h) = s.ray_but(from, back, WALL_OFF + WALL_NEAR, HIDDEN | MOVES).filter(|h| dot(h.normal, back) < 0.0 && h.normal[1].abs() < 0.7)
            && best.is_none_or(|b| h.far < b.0)
        {
            best = Some((h.far, add(h.at, mul(d, WALL_OFF))));
        }
    }
    best.map(|b| b.1)
}

fn tube(at: V3, radius: f64, height: f64, floor: bool) -> Tube {
    let rise: f64 = if floor { radius * SLOPE.to_radians().tan() } else { 0.0 };
    Tube { at, radius, height, step: if floor { STEP } else { 0.0 }, rise, level: SLOPE.to_radians().cos() - 1e-6, skip: 0, free: 0 }
}

pub fn clips(touches: &[Touch], radius: f64, height: f64) -> Option<f64> {
    touches.iter().filter(|t| t.side < radius * TIGHT && t.up < height).map(|t| t.side).reduce(f64::min)
}

#[cfg(test)]
pub fn clear_of(touches: &[Touch], height: f64) -> f64 {
    touches.iter().filter(|t| t.up < height).map(|t| t.side).fold(WIDEST, f64::min)
}

pub fn clear_at(s: &Solid, on: V3, tall: f64, floor: bool) -> f64 {
    let mut t: Tube = tube(on, OFFERED, tall, floor);
    t.rise = tube(on, WIDEST, tall, floor).rise;
    s.touches(&t).iter().map(|t| t.side).fold(OFFERED, f64::min)
}

pub fn head_of(s: &Solid, foot: V3) -> f64 {
    let from: V3 = [foot[0], foot[1] + STEP, foot[2]];
    s.ray_but(from, [0.0, 1.0, 0.0], ROOF, MOVES).map_or(ROOF, |h| h.far + STEP)
}

pub fn footing(site: &Site, at: V3, stand: Stand, f: &Found) -> Option<&'static str> {
    let foot: V3 = f.foot?;
    let line: Vec<Hit> = site.solid.line(foot[0], foot[2]);
    if burns(&line, foot[1]) {
        Some(OVER_LAVA)
    } else if stand != Stand::Wall {
        None
    } else if line.iter().any(|h| h.at[1] == foot[1] && h.flags & VOID != 0) {
        Some(VOID_FLOOR)
    } else if at[1] - foot[1] > WALL_DROP {
        Some(OVER_DROP)
    } else {
        (!f.walked && !site.reach.sees(site.solid, f.on, WALL_BESIDE)).then_some(NO_WALK)
    }
}

pub fn judge(site: &Site, at: V3, stand: Stand, drop: f64, body: Option<(f64, f64)>) -> Found {
    let s: &Solid = site.solid;
    let mut out: Found = Found::default();
    let off: Option<V3> = if stand == Stand::Wall { wall_of(s, at) } else { None };
    out.wall = off.is_some();
    let at: V3 = off.unwrap_or(at);
    let (x, z): (f64, f64) = (at[0], at[2]);
    out.top = match stand {
        Stand::Surface | Stand::Under => surface(site.pool, at),
        _ => None,
    };
    let top: Option<f64> = out.top;
    if matches!(stand, Stand::Surface | Stand::Under) && top.is_none() {
        out.faults.push(fault(NO_WATER, "no water surface of the map lies at or over this place".to_string()));
    }
    out.hang = if stand == Stand::Roof { hang_of(s, at) } else { None };
    let tall: f64 = body.map_or(CHEST, |b| b.1);
    let foot: Option<Hit> = match stand {
        Stand::Floor => floor_at(s, x, z, at[1] - drop),
        Stand::Air | Stand::Wall => floor_under(s, x, z, at[1] + FLAT),
        Stand::Roof => floor_under(s, x, z, out.hang.unwrap_or(at[1]) - FLAT),
        Stand::Surface => floor_under(s, x, z, top.unwrap_or(at[1]) + FLAT),
        Stand::Under => floor_under(s, x, z, at[1] + ON_UP.min(tall)),
    };
    match (&foot, stand) {
        (None, Stand::Floor) if floor_under(s, x, z, at[1] + ON_UP).is_some() => out.faults.push(fault(FLOATS, "the nearest floor is more than 1.5 below".to_string())),
        (None, _) => out.faults.push(fault(NO_FLOOR, "no collision floor lies anywhere below".to_string())),
        (Some(h), Stand::Floor) if h.flags & VOID != 0 => out.faults.push(fault(VOID_FLOOR, "the floor is marked as a void".to_string())),
        (Some(h), Stand::Floor) if h.flags & HIDDEN != 0 => out.faults.push(fault(UNSEEN_FLOOR, "the floor is an invisible wall".to_string())),
        (Some(h), Stand::Floor) if slope_of(h.normal) > STEEP => out.faults.push(fault(STEEP_FLOOR, format!("the floor slopes {:.0} degrees", slope_of(h.normal)))),
        (Some(h), Stand::Floor) if h.at[1] - (at[1] - drop) > SUNK => out.faults.push(fault(BELOW_FLOOR, format!("its floor lies {:.2} above the place written down", h.at[1] - (at[1] - drop)))),
        _ => {}
    }
    out.moves = stand == Stand::Floor && foot.is_some_and(|h| h.flags & MOVES != 0);
    let base: V3 = foot.map_or(at, |h| h.at);
    out.foot = foot.map(|h| h.at);
    let on: V3 = match stand {
        Stand::Floor => base,
        Stand::Air | Stand::Wall | Stand::Under => [x, at[1].max(base[1]), z],
        Stand::Roof => [x, (out.hang.unwrap_or(at[1]) - tall - FLAT).max(base[1]), z],
        Stand::Surface => [x, (top.unwrap_or(at[1]) - LEAST).max(base[1]), z],
    };
    out.on = on;
    let low: bool = foot.is_some() && on[1] - base[1] <= STEP;
    let chest: V3 = match stand {
        Stand::Floor => [x, base[1] + CHEST, z],
        Stand::Surface => [x, top.unwrap_or(at[1]) + STEP, z],
        _ => [x, on[1] + if low { CHEST.min(tall) } else { (tall * 0.5).min(CHEST) }, z],
    };
    let line: Vec<Hit> = s.line(x, z).into_iter().filter(firm).collect();
    if line.iter().find(|h| h.at[1] > chest[1]).is_some_and(|h| h.normal[1] > FLAT) {
        out.faults.push(fault(UNDER_FLOOR, "the first face above it is the top of a floor".to_string()));
    }
    if line.iter().rev().find(|h| h.at[1] < chest[1]).is_some_and(|h| h.normal[1] < -FLAT) {
        out.faults.push(fault(OVER_ROOF, "the first face below it is the underside of a ceiling".to_string()));
    }
    for k in 0..RAYS {
        let d: V3 = around(k, RAYS);
        match s.ray_but(chest, d, FAR, HIDDEN | MOVES) {
            Some(h) if dot(h.normal, d) > 0.0 => out.back += 1,
            Some(_) => {}
            None => out.lost += 1,
        }
    }
    if out.back > BACK_MOST {
        out.faults.push(fault(BEHIND, format!("{} of {RAYS} level rays out of it meet the back of a face", out.back)));
    }
    out.walked = match stand {
        Stand::Surface => foot.is_some() && (top.is_some_and(|w| site.reach.holds(s, [x, w - SWIM_SINK, z])) || site.reach.holds(s, base)),
        _ => foot.is_some() && site.reach.holds(s, base),
    };
    out.seen = out.walked || site.reach.sees(s, chest, LOOK);
    if !out.seen {
        out.faults.push(fault(CUT_OFF, "no ground Link can reach holds it or has a clear line to it within 10".to_string()));
    } else if !out.walked && stand == Stand::Floor && foot.is_some() {
        out.faults.push(fault(NO_WALK, "Link can see its floor from ground he can reach, but no way leads onto it".to_string()));
    }
    out.depth = top.zip(foot).map(|(w, h)| w - h.at[1]);
    out.head = head_of(s, on);
    out.touches = s.touches(&tube(on, WIDEST, TALLEST, stand == Stand::Floor || low));
    if stand != Stand::Wall
        && let Some((r, h)) = body
        && let Some(side) = clips(&out.touches, r, h)
    {
        out.faults.push(fault(IN_WALL, format!("collision lies {side:.2} from its centre, inside its radius of {r:.2}")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::YES;
    use crate::reach::CELL;
    use crate::rules::made::{floor, quad, roof};

    fn room() -> Solid {
        let mut s: Solid = Solid::default();
        floor(&mut s, 10.0, 0.0, YES);
        roof(&mut s, 10.0, 6.0);
        quad(&mut s, [[10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 6.0, 10.0], [10.0, 6.0, -10.0]], YES, 3);
        quad(&mut s, [[-10.0, 0.0, 10.0], [-10.0, 0.0, -10.0], [-10.0, 6.0, -10.0], [-10.0, 6.0, 10.0]], YES, 3);
        quad(&mut s, [[-10.0, 0.0, -10.0], [10.0, 0.0, -10.0], [10.0, 6.0, -10.0], [-10.0, 6.0, -10.0]], YES, 3);
        quad(&mut s, [[10.0, 0.0, 10.0], [-10.0, 0.0, 10.0], [-10.0, 6.0, 10.0], [10.0, 6.0, 10.0]], YES, 3);
        s
    }

    fn codes(f: &Found) -> Vec<&'static str> {
        f.faults.iter().map(|x| x.code).collect()
    }

    #[test]
    fn sound_passes_a_place_in_the_room_and_fails_one_behind_its_wall() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        let inside: Found = judge(&site, [3.0, 0.0, 2.0], Stand::Floor, 0.0, Some((0.5, 1.0)));
        assert!(inside.faults.is_empty(), "{:?}", inside.faults);
        assert!(inside.walked && inside.back == 0 && (inside.head - 6.0).abs() < 1e-6);
        let outside: Found = judge(&site, [10.2, 1.0, 2.0], Stand::Air, 0.0, None);
        let c: Vec<&str> = codes(&outside);
        assert!(c.contains(&NO_FLOOR) && c.contains(&BEHIND) && c.contains(&CUT_OFF), "{c:?}");
    }

    #[test]
    fn sound_fails_a_body_wider_than_its_gap_to_the_wall() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        let tight: Found = judge(&site, [9.5, 0.0, 0.0], Stand::Floor, 0.0, Some((1.0, 1.5)));
        assert_eq!(codes(&tight), vec![IN_WALL]);
        assert!((clear_of(&tight.touches, 1.5) - 0.5).abs() < 1e-6);
        let small: Found = judge(&site, [9.5, 0.0, 0.0], Stand::Floor, 0.0, Some((0.4, 1.5)));
        assert!(small.faults.is_empty(), "{:?}", small.faults);
    }

    #[test]
    fn sound_fails_a_floor_place_that_hangs_in_the_air_or_has_no_floor() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        assert_eq!(codes(&judge(&site, [0.0, 3.0, 0.0], Stand::Floor, 0.0, None)), vec![FLOATS]);
        assert!(codes(&judge(&site, [30.0, 0.0, 0.0], Stand::Floor, 0.0, None)).contains(&NO_FLOOR));
        assert!(codes(&judge(&site, [0.0, 0.0, 0.0], Stand::Surface, 0.0, None)).contains(&NO_WATER));
        assert_eq!(codes(&judge(&site, [0.0, -0.7, 0.0], Stand::Floor, 0.0, None)), vec![BELOW_FLOOR]);
        assert!(judge(&site, [0.0, -0.3, 0.0], Stand::Floor, 0.0, None).faults.is_empty());
    }

    #[test]
    fn sound_hangs_a_ceiling_body_under_the_roof_and_finds_the_wall_of_a_wall_kind() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        let hung: Found = judge(&site, [0.0, 6.0, 0.0], Stand::Roof, 0.0, Some((0.5, 1.0)));
        assert!(hung.faults.is_empty() && hung.hang == Some(6.0), "{:?}", hung.faults);
        let loose: Found = judge(&site, [0.0, 2.0, 0.0], Stand::Roof, 0.0, Some((0.5, 1.0)));
        assert!(loose.hang.is_none() && loose.faults.is_empty(), "{:?}", loose.faults);
        let clung: Found = judge(&site, [9.95, 2.0, 0.0], Stand::Wall, 0.0, Some((0.4, 0.3)));
        assert!(clung.wall && clung.faults.is_empty(), "{:?}", clung.faults);
        let open: Found = judge(&site, [0.0, 2.0, 0.0], Stand::Wall, 0.0, Some((0.4, 0.3)));
        assert!(!open.wall);
    }
}
