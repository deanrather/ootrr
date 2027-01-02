use ootrr_core::enemy_rando::data::{self as ed, Anchor, Kind};
use ootrr_core::enemy_rando::point_spot::r3;
use ootrr_core::json::Json;

use crate::body::{HIDDEN, MOVES, VOID};
use crate::mat::{V3, add, dot, mul};
use crate::rules::{STEP, around};
use crate::solid::{Hit, Solid, stops};
use crate::sound::{self, FLAT, Found, Site, Stand};

pub const SNAP: f64 = 0.5;
pub const POOL_LEAST: f64 = 0.8;
pub const BLADE_LEAST: f64 = 1.0;
pub const STINGER_LEAST: f64 = 1.2;
pub const STINGER_DEEP: f64 = 3.0;
pub const STINGER_SINK: f64 = 1.5;
pub const SWIM: f64 = 1.0;
pub const AIR_LEAST: f64 = 0.5;
pub const OVER_WATER: f64 = 1.0;
pub const ROOF_MOST: f64 = 10.0;
pub const ROOF_FLAT: f64 = 0.7;
pub const WALL_REACH: f64 = 4.0;
pub const WALL_LOW: f64 = 1.2;
pub const WALL_SPAN: f64 = 1.3;
pub const WALL_SIDE: f64 = 0.35;
pub const WALL_EVEN: f64 = 0.15;
pub const WALL_UPRIGHT: f64 = 0.3;
pub const WALL_OUT: f64 = 0.02;
pub const GAP_NEAR: f64 = 2.0;
pub const HEADS: [f64; 3] = [12.0, 4.2, 2.2];
pub const WIDER: f64 = 0.1;
pub const NARROW: f64 = 0.1;

pub const UNREAD: &str = "the collision there can't be read";
pub const NO_SIZE: &str = "the kind has no size in the data";
pub const OFF_MESH: &str = "no collision floor lies at the walk mesh there";
pub const LOW_AIR: &str = "the ceiling leaves it no room to fly";
pub const NO_ROOF: &str = "no ceiling lies over the floor there within reach";
pub const LOW_ROOF: &str = "the ceiling is lower than the kind needs";
pub const NO_WALL: &str = "no upright wall is within reach of the floor there";
pub const NO_POOL: &str = "no water surface lies there";
pub const NO_BED: &str = "no floor lies under the water there";
pub const SHALLOW: &str = "the water is too shallow for the kind";
pub const CHILD_WET: &str = "a child can't fight it under water";
pub const DROWNED: &str = "the floor there is deep under water";
pub const MOVING: &str = "the floor there is a thing that moves";
pub const TIGHT: &str = "the space measured there is less than the kind needs";

#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
    pub at: V3,
    pub floor: f64,
    pub drop: f64,
    pub yaw: Option<f64>,
    pub stand: Stand,
    pub found: Found,
    pub offers: Vec<(Anchor, f64, f64)>,
}

pub fn stand_for(k: &Kind, water: bool) -> Stand {
    let has = |a: Anchor| -> bool { k.anchors.contains(&a) };
    if water && has(Anchor::Underwater) {
        Stand::Under
    } else if water && has(Anchor::WaterSurface) {
        Stand::Surface
    } else if has(Anchor::Floor) || has(Anchor::Sand) {
        Stand::Floor
    } else if has(Anchor::Wall) {
        Stand::Wall
    } else if has(Anchor::Ceiling) {
        Stand::Roof
    } else {
        Stand::Air
    }
}

pub fn size_of(k: &Kind) -> Option<(f64, f64)> {
    let n: Option<(f64, f64)> = k.needs.and_then(|n| n.clear_radius.zip(n.headroom));
    k.body.map(|b| (b.radius, b.height + b.rise)).or(n)
}

fn firm(h: &Hit) -> bool {
    stops(h.flags) && h.flags & (HIDDEN | MOVES | VOID) == 0
}

fn ground(s: &Solid, x: f64, z: f64, y: f64) -> Result<f64, &'static str> {
    s.floors(x, z).into_iter().filter(|h| (h.at[1] - y).abs() <= SNAP).min_by(|a, b| (a.at[1] - y).abs().total_cmp(&(b.at[1] - y).abs())).map(|h| h.at[1]).ok_or(OFF_MESH)
}

fn roof_over(s: &Solid, x: f64, z: f64, floor: f64) -> Option<f64> {
    s.ray_but([x, floor + STEP, z], [0.0, 1.0, 0.0], ROOF_MOST, 0).filter(|h| firm(h) && h.normal[1] < -ROOF_FLAT).map(|h| h.at[1])
}

fn mix(x: f64, z: f64) -> f64 {
    (x * 7.31 + z * 3.17).rem_euclid(1.0)
}

pub fn wall_from(s: &Solid, x: f64, z: f64, floor: f64) -> Option<(V3, V3)> {
    let y: f64 = floor + WALL_LOW + mix(x, z) * WALL_SPAN;
    let mut best: Option<(f64, V3, V3)> = None;
    for k in 0..sound::RAYS {
        let d: V3 = around(k, sound::RAYS);
        let face = |up: f64| -> Option<Hit> { s.ray_but([x, y + up, z], d, WALL_REACH, 0).filter(|h| firm(h) && dot(h.normal, d) < 0.0 && h.normal[1].abs() < WALL_UPRIGHT) };
        let Some(h) = face(0.0) else {
            continue;
        };
        let even: bool = [-WALL_SIDE, WALL_SIDE].iter().all(|up| face(*up).is_some_and(|o| (o.far - h.far).abs() <= WALL_EVEN));
        if even && h.far > WALL_SIDE && best.is_none_or(|b| h.far < b.0) {
            best = Some((h.far, h.at, h.normal));
        }
    }
    best.map(|b| (add(b.1, mul(b.2, WALL_OUT)), b.2))
}

fn anchors_of(k: &Kind, stand: Stand) -> Vec<Anchor> {
    match stand {
        Stand::Floor => k.anchors.iter().copied().filter(|a| matches!(a, Anchor::Floor | Anchor::Sand)).collect(),
        Stand::Air => vec![Anchor::Air],
        Stand::Roof => vec![Anchor::Ceiling],
        Stand::Wall => vec![Anchor::Wall],
        Stand::Surface => vec![Anchor::WaterSurface],
        Stand::Under => vec![Anchor::Underwater],
    }
}

pub fn spaces(s: &Solid, stand: Stand, f: &Found, need: (f64, f64)) -> Vec<(f64, f64)> {
    let low: bool = stand == Stand::Floor || f.foot.is_some_and(|b| f.on[1] - b[1] <= STEP);
    match stand {
        Stand::Wall => vec![need],
        Stand::Roof => {
            let gap: f64 = f.hang.zip(f.foot).map_or(0.0, |(h, b)| h - b[1]);
            let tall: f64 = (gap - STEP).clamp(FLAT, sound::TALLEST);
            let from: V3 = [f.on[0], f.hang.unwrap_or(f.on[1]) - tall - FLAT, f.on[2]];
            vec![(sound::clear_at(s, from, tall, false), gap)]
        }
        _ => {
            let top: f64 = if f.head >= sound::ROOF { sound::ROOF } else { f.head - FLAT };
            let mut out: Vec<(f64, f64)> = Vec::new();
            for h in HEADS {
                let tall: f64 = h.min(top);
                let wide: f64 = sound::clear_at(s, f.on, tall, low);
                if tall > FLAT && wide > NARROW && out.last().is_none_or(|l| tall < l.1 && wide > l.0 + WIDER) {
                    out.push((wide, tall));
                }
            }
            out
        }
    }
}

fn fits(k: &Kind, offers: &[(Anchor, f64, f64)]) -> bool {
    let Some(n) = k.room() else {
        return false;
    };
    let (r, h): (f64, f64) = (n.clear_radius.unwrap_or(0.0), n.headroom.unwrap_or(0.0));
    offers.iter().any(|o| k.anchors.contains(&o.0) && r3(o.1) >= r && r3(o.2) >= h)
}

pub fn settle(site: &Site, k: &Kind, water: bool, at: V3, floor: f64, child: bool) -> Result<Settled, &'static str> {
    let s: &Solid = site.solid;
    let (x, z): (f64, f64) = (r3(at[0]), r3(at[2]));
    if s.gap(x, z, GAP_NEAR).is_some() {
        return Err(UNREAD);
    }
    let size: (f64, f64) = size_of(k).ok_or(NO_SIZE)?;
    let need: (f64, f64) = k.room().map_or(size, |n| (n.clear_radius.unwrap_or(size.0), n.headroom.unwrap_or(size.1)));
    let stand: Stand = stand_for(k, water);
    let mut yaw: Option<f64> = None;
    let (place, base): (V3, f64) = match stand {
        Stand::Floor => {
            let f: f64 = ground(s, x, z, floor)?;
            ([x, f, z], f)
        }
        Stand::Air if water => {
            let top: f64 = sound::surface(site.pool, [x, floor, z]).ok_or(NO_POOL)?;
            let room: f64 = sound::head_of(s, [x, top, z]) - need.1 - 2.0 * FLAT;
            let lift: f64 = (at[1] - floor).max(OVER_WATER).min(room);
            if lift < AIR_LEAST {
                return Err(LOW_AIR);
            }
            ([x, top + lift, z], top)
        }
        Stand::Air => {
            let f: f64 = ground(s, x, z, floor)?;
            let room: f64 = sound::head_of(s, [x, f, z]) - need.1 - 2.0 * FLAT;
            let want: f64 = (at[1] - floor).max(0.0);
            let lift: f64 = want.min(room);
            if lift < want.min(AIR_LEAST) {
                return Err(LOW_AIR);
            }
            ([x, f + lift, z], f)
        }
        Stand::Roof => {
            let f: f64 = ground(s, x, z, floor)?;
            let top: f64 = roof_over(s, x, z, f).ok_or(NO_ROOF)?;
            if top - f < need.1 {
                return Err(LOW_ROOF);
            }
            ([x, top, z], f)
        }
        Stand::Wall => {
            let f: f64 = ground(s, x, z, floor)?;
            let (p, n): (V3, V3) = wall_from(s, x, z, f).ok_or(NO_WALL)?;
            yaw = Some(crate::attach::yaw_out(n));
            (p, f)
        }
        Stand::Surface => {
            let top: f64 = sound::surface(site.pool, at).ok_or(NO_POOL)?;
            ([x, top, z], top)
        }
        Stand::Under => {
            if child {
                return Err(CHILD_WET);
            }
            let top: f64 = sound::surface(site.pool, at).ok_or(NO_POOL)?;
            let bed: f64 = s.floors(x, z).into_iter().filter(|h| h.at[1] < top).map(|h| h.at[1]).reduce(f64::max).ok_or(NO_BED)?;
            let deep: f64 = top - bed;
            let sits: bool = k.anchors.contains(&Anchor::Floor);
            if deep < if sits { BLADE_LEAST } else { STINGER_LEAST } {
                return Err(SHALLOW);
            }
            let y: f64 = if sits {
                bed
            } else if deep >= STINGER_DEEP {
                top - STINGER_SINK
            } else {
                bed + deep * 0.5
            };
            ([x, y, z], bed)
        }
    };
    let place: V3 = place.map(r3);
    let found: Found = sound::judge(site, place, stand, 0.0, Some(size));
    let base: f64 = if stand == Stand::Wall { found.foot.map_or(base, |f| f[1]) } else { base };
    if let Some(f) = found.faults.first() {
        return Err(f.code);
    }
    if let Some(code) = sound::footing(site, place, stand, &found) {
        return Err(code);
    }
    if found.moves {
        return Err(MOVING);
    }
    if stand == Stand::Surface && found.depth.is_none_or(|d| d < POOL_LEAST) {
        return Err(SHALLOW);
    }
    if stand == Stand::Floor && found.foot.and_then(|f| sound::depth_at(site, f)).is_some_and(|w| w >= SWIM) {
        return Err(DROWNED);
    }
    if stand == Stand::Roof && found.hang.is_none() {
        return Err(NO_ROOF);
    }
    if stand == Stand::Wall && !found.wall {
        return Err(NO_WALL);
    }
    let offers: Vec<(Anchor, f64, f64)> = anchors_of(k, stand).into_iter().flat_map(|a| spaces(s, stand, &found, need).into_iter().map(move |(r, h)| (a, r, h))).collect();
    if !fits(k, &offers) {
        return Err(TIGHT);
    }
    let lifted: f64 = k.ground_lift.map_or(0.0, |l| (l - (place[1] - base)).max(0.0));
    if stand == Stand::Air && sound::clips(&found.touches, size.0, lifted + size.1).is_some() {
        return Err(sound::IN_WALL);
    }
    let drop: f64 = if stand == Stand::Air && water { place[1] - base } else { found.foot.map_or(0.0, |f| (place[1] - f[1]).max(0.0)) };
    Ok(Settled { at: place, floor: base, drop, yaw, stand, found, offers })
}

fn anchor_name(a: Anchor) -> &'static str {
    ed::ANCHORS.iter().find(|x| x.1 == a).map_or("floor", |x| x.0)
}

pub fn line_of(id: &str, map: &str, room: Option<i32>, age: &str, kind: &str, s: &Settled) -> String {
    let offers: Vec<String> = s.offers.iter().map(|o| format!("{},{},{}", anchor_name(o.0), r3(o.1), r3(o.2))).collect();
    let drop: f64 = s.drop;
    format!("{id}\t{map}\t{}\t{age}\t{kind}\t{}\t{}\t{}\t0\t{}\t{}", room.map_or(String::new(), |r| r.to_string()), s.at[0], s.at[1], s.at[2], r3(drop), offers.join(";"))
}

pub fn spot_of(s: &Settled) -> Json {
    let offers: Vec<Json> = s.offers.iter().map(|o| Json::obj().with("anchor", anchor_name(o.0).into()).with("clear_radius", Json::Num(r3(o.1))).with("headroom", Json::Num(r3(o.2)))).collect();
    let wet: bool = matches!(s.stand, Stand::Surface | Stand::Under);
    let drop: f64 = s.drop;
    Json::obj()
        .with("offers", Json::Arr(offers))
        .with("floor_drop", Json::Num(r3(drop)))
        .with("water_depth", if wet { s.found.depth.map_or(Json::Null, |d| Json::Num(r3(d))) } else { Json::Null })
        .with("nearest_open", Json::Null)
        .with("has_voids", Json::Bool(false))
        .with("offers_from", "point".into())
        .with("water_near", Json::Bool(wet))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::YES;
    use crate::reach::{CELL, Reach};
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

    fn kind(id: &str) -> &'static Kind {
        ed::data().unwrap().kind(id).unwrap()
    }

    #[test]
    fn settle_puts_a_floor_kind_on_the_collision_floor_and_refuses_one_behind_the_wall_or_in_it() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        let k: &Kind = kind("Enemy_Wolfos");
        let ok: Settled = settle(&site, k, false, [2.0, 0.2, 3.0], 0.2, false).unwrap();
        assert_eq!((ok.at, ok.stand, ok.floor), ([2.0, 0.0, 3.0], Stand::Floor, 0.0));
        assert!(ok.offers.iter().all(|o| o.0 == Anchor::Floor) && fits(k, &ok.offers), "{:?}", ok.offers);
        assert!(ok.offers.iter().all(|o| o.2 <= 6.0 && o.1 <= 8.0));
        assert_eq!(settle(&site, k, false, [12.0, 0.0, 3.0], 0.0, false).unwrap_err(), OFF_MESH);
        assert_eq!(settle(&site, k, false, [9.6, 0.0, 3.0], 0.0, false).unwrap_err(), sound::IN_WALL);
        assert_eq!(settle(&site, k, false, [2.0, 2.0, 3.0], 2.0, false).unwrap_err(), OFF_MESH);
    }

    #[test]
    fn settle_lowers_a_flier_under_the_ceiling_hangs_a_ceiling_kind_on_it_and_a_wall_kind_on_a_wall() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        let keese: Settled = settle(&site, kind("Enemy_Keese"), false, [0.0, 3.5, 0.0], 0.0, false).unwrap();
        assert!(keese.stand == Stand::Air && keese.at[1] < 2.1 && keese.at[1] >= AIR_LEAST, "{:?}", keese.at);
        assert!(keese.offers.iter().all(|o| o.0 == Anchor::Air) && fits(kind("Enemy_Keese"), &keese.offers));
        assert_eq!(settle(&site, kind("Enemy_Bari"), false, [0.0, 3.0, 0.0], 0.0, false).unwrap_err(), LOW_AIR);
        let hung: Settled = settle(&site, kind("Enemy_Skulltula"), false, [0.0, 4.5, 0.0], 0.0, false).unwrap();
        assert_eq!((hung.at, hung.stand), ([0.0, 6.0, 0.0], Stand::Roof));
        assert_eq!(hung.offers.len(), 1);
        assert!(hung.offers[0].0 == Anchor::Ceiling && (hung.offers[0].2 - 6.0).abs() < 1e-6);
        let clung: Settled = settle(&site, kind("Enemy_Skullwalltula"), false, [8.0, 0.0, 0.0], 0.0, false).unwrap();
        assert!(clung.stand == Stand::Wall && (clung.at[0] - 9.98).abs() < 1e-6 && clung.at[1] >= WALL_LOW, "{:?}", clung.at);
        assert!((clung.yaw.unwrap() + std::f64::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(settle(&site, kind("Enemy_Skullwalltula"), false, [0.0, 0.0, 0.0], 0.0, false).unwrap_err(), NO_WALL);
    }

    #[test]
    fn bug_a_wall_kind_hangs_on_no_wall_across_a_pit() {
        let hung = |deep: f32, flags: u16| -> Result<Settled, &'static str> {
            let mut s: Solid = Solid::default();
            quad(&mut s, [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [0.0, 0.0, 10.0], [0.0, 0.0, -10.0]], YES, 1);
            quad(&mut s, [[0.0, deep, -10.0], [0.0, deep, 10.0], [3.0, deep, 10.0], [3.0, deep, -10.0]], flags, 2);
            quad(&mut s, [[3.0, -9.0, -10.0], [3.0, -9.0, 10.0], [3.0, 6.0, 10.0], [3.0, 6.0, -10.0]], YES, 3);
            let r: Reach = Reach::of(&s, None, &[[-5.0, 0.0, 0.0]], CELL);
            settle(&Site { solid: &s, pool: None, reach: &r }, kind("Enemy_Skullwalltula"), false, [-0.3, 0.0, 0.0], 0.0, false)
        };
        assert!(hung(0.0, YES).is_ok(), "{:?}", hung(0.0, YES));
        assert_eq!(hung(-4.0, YES).unwrap_err(), sound::OVER_DROP);
        assert_eq!(hung(-0.2, YES | crate::body::LAVA).unwrap_err(), sound::OVER_LAVA);
        assert_eq!(hung(0.0, YES | VOID).unwrap_err(), sound::VOID_FLOOR);
        assert_eq!(hung(0.0, YES | HIDDEN).unwrap_err(), sound::NO_WALK);
    }

    #[test]
    fn settle_gives_no_water_kind_a_place_with_no_water() {
        let s: Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        assert_eq!(settle(&site, kind("Enemy_Octorok"), true, [0.0, 1.0, 0.0], 1.0, false).unwrap_err(), NO_POOL);
        assert_eq!(settle(&site, kind("Enemy_ShellBlade"), true, [0.0, 1.0, 0.0], 1.0, true).unwrap_err(), CHILD_WET);
        assert_eq!(settle(&site, kind("Enemy_ShellBlade"), true, [0.0, 1.0, 0.0], 1.0, false).unwrap_err(), NO_POOL);
    }
}
