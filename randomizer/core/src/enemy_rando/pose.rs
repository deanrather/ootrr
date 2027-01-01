use std::collections::HashSet as Set;
use std::sync::OnceLock as Once;

use crate::custom_enemies::moblin_spear as rl;
use crate::enemy_rando::data::{data, fit_why, fits_at, offered, rise, wet, AltSpot, Anchor as A, Kind, Movement as M, Offer, Open, Placement as Pl, Space, Spot, AIR_DROP, REGION, SLACK};
use crate::enemy_rando::points::{points, Hazard as Hz, Point as Pt, Row};
use crate::enemy_rando::swap_why::Why as W;
use crate::enemy_rando::write::{clings, WALL_OUT};

pub const SLOPE_MAX: f64 = 40.0;
pub const DROP_MAX: f64 = 12.0;
pub const NO_CEILING: f64 = 30.0;
pub const HAZARD_GAP: f64 = 1.0;
const CLEAR_TOP: f64 = 1.3;
const RING_ROUND: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Original,
    Today,
    Own,
    Lowered,
    Below,
    BelowRooted,
    Moved,
}

pub const GROUPS: [Group; 7] = [Group::Original, Group::Today, Group::Own, Group::Lowered, Group::Below, Group::BelowRooted, Group::Moved];

impl Group {
    pub fn key(self) -> &'static str {
        match self {
            Group::Original => "original",
            Group::Today => "today",
            Group::Own => "own",
            Group::Lowered => "lowered",
            Group::Below => "below",
            Group::BelowRooted => "below_rooted",
            Group::Moved => "moved",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: [f64; 3],
    pub group: Group,
}

#[derive(Clone, Copy)]
struct Need {
    r: f64,
    h: f64,
    lift: f64,
    body: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Blank,
    Hazard,
    Narrow,
    Low,
    Stand,
    Holds,
}

fn ground_look(q: &Pt, own: bool, n: Need) -> Look {
    if q.hazard.is_some() {
        return Look::Hazard;
    }
    let (Some(_), Some(head), Some(clear), Some(slope), Some(drop)) = (q.y, q.head, q.clear, q.slope, q.drop) else {
        return Look::Blank;
    };
    if clear < n.r {
        Look::Narrow
    } else if head < n.h {
        Look::Low
    } else if slope > SLOPE_MAX || drop > DROP_MAX || !(q.reach || (own && drop <= AIR_DROP)) {
        Look::Stand
    } else {
        Look::Holds
    }
}

fn over_hazard(q: &Pt, lift: f64) -> Result<Option<f64>, W> {
    match q.hazard {
        Some(Hz::Lava | Hz::HurtFloor | Hz::Water) => q.hazard_y.or(q.y).map(|y| Some(y + lift.max(HAZARD_GAP))).ok_or(W::PointHazard),
        Some(Hz::Pit) | None => Ok(None),
    }
}

fn air_look(q: &Pt, spot_y: f64, n: Need) -> Result<f64, Look> {
    let (Some(y), Some(head)) = (q.y, q.head) else {
        return Err(Look::Blank);
    };
    let over: Option<f64> = over_hazard(q, n.lift).map_err(|_| Look::Hazard)?;
    let roof: f64 = if head >= NO_CEILING { f64::INFINITY } else { y + head };
    let low: f64 = over.map_or(y + n.lift, |v| v.max(y + n.lift));
    let want: f64 = spot_y.min(roof - n.h + n.lift).max(low);
    let clear: Option<f64> = if want < spot_y - SLACK { q.clear } else { q.clear_spot.or(q.clear) };
    if clear.ok_or(Look::Blank)? < n.r {
        Err(Look::Narrow)
    } else if head < n.h {
        Err(Look::Low)
    } else if over.is_some() && roof < low + n.h {
        Err(Look::Hazard)
    } else {
        Ok(want)
    }
}

fn refusal(seen: &[Look]) -> W {
    let order: [(Look, W); 4] = [(Look::Blank, W::PointBlank), (Look::Hazard, W::PointHazard), (Look::Stand, W::PointStand), (Look::Low, W::FitTall)];
    order.iter().find(|(l, _)| seen.contains(l)).map_or(W::FitWide, |(_, w)| *w)
}

fn overhung(row: &Row, q: &Pt, n: Need) -> bool {
    let low = |c: &Pt| -> bool { c.y.zip(c.head).zip(q.y).is_some_and(|((y, head), on)| head < NO_CEILING && y + head - on < n.h) };
    n.h > CLEAR_TOP && std::iter::once(&row.spot).chain(row.ring.iter()).any(|c| low(c) && (c.x - q.x).hypot(c.z - q.z) <= 2.0 * n.body + RING_ROUND)
}

fn ground(row: &Row, n: Need, rooted: bool, reached: bool) -> Result<Pose, W> {
    let mut seen: Vec<Look> = Vec::new();
    for (i, q) in std::iter::once(&row.spot).chain(row.ring.iter()).enumerate() {
        match ground_look(q, i == 0 && !reached, n) {
            Look::Holds if overhung(row, q, n) => seen.push(Look::Low),
            Look::Holds => {
                let (Some(y), Some(drop)) = (q.y, q.drop) else {
                    continue;
                };
                let group: Group = if i > 0 {
                    Group::Moved
                } else if drop <= AIR_DROP {
                    Group::Own
                } else if rooted {
                    Group::BelowRooted
                } else {
                    Group::Below
                };
                return Ok(Pose { pos: [q.x, y + n.lift, q.z], group });
            }
            l => seen.push(l),
        }
    }
    Err(refusal(&seen))
}

fn air(p: &Pl, row: &Row, n: Need) -> Result<Pose, W> {
    let mut seen: Vec<Look> = Vec::new();
    for (i, q) in std::iter::once(&row.spot).chain(row.ring.iter()).enumerate() {
        match air_look(q, p.pos[1], n) {
            Ok(want) => {
                let group: Group = if i > 0 {
                    Group::Moved
                } else if want < p.pos[1] - SLACK {
                    Group::Lowered
                } else {
                    Group::Own
                };
                return Ok(Pose { pos: [q.x, want, q.z], group });
            }
            Err(l) => seen.push(l),
        }
    }
    Err(refusal(&seen))
}

fn raised(p: &Pl, at: [f64; 3], q: &Pt, h: f64, lift: f64) -> Result<[f64; 3], W> {
    let y: f64 = over_hazard(q, lift)?.map_or(at[1], |v| v.max(at[1]));
    if y > at[1] && q.up.is_some_and(|u| u < y - p.pos[1] + h) {
        return Err(W::PointHazard);
    }
    Ok([at[0], y, at[2]])
}

fn opening(k: &Kind, s: &Spot) -> Option<Open> {
    s.nearest_open.filter(|o| o.distance <= REGION + SLACK && k.anchors.contains(&o.anchor))
}

fn hold(k: &Kind, p: &Pl, row: &Row, scale: f64) -> [f64; 3] {
    let Some(s) = p.spot.as_ref() else {
        return p.pos;
    };
    if clings(k) {
        let own: bool = data().ok().and_then(|d| d.kind(&p.kind)).is_some_and(|f| f.anchors.iter().any(|a| k.anchors.contains(a)));
        let kept: bool = own || (row.wall && k.anchors.contains(&A::Wall));
        return if kept { p.pos } else { opening(k, s).map_or(p.pos, |o| o.pos) };
    }
    let y: f64 = p.pos[1] + rise(k, s, scale);
    match row.front.as_ref().filter(|_| !k.perches && !k.anchors.contains(&A::Floor)) {
        Some(f) => [f.x, y, f.z],
        None => [p.pos[0], y, p.pos[2]],
    }
}

fn today(k: &Kind, p: &Pl, row: &Row, scale: f64, on_ground: bool) -> Result<Pose, W> {
    let swims: bool = k.anchors.iter().any(|a| matches!(a, A::WaterSurface | A::Underwater));
    let mut pos: [f64; 3] = hold(k, p, row, scale);
    if !swims && on_ground && guarded(p) && !row.spot.reach {
        return Err(W::PointStand);
    }
    if !swims && row.spot.hazard.is_some() {
        if on_ground {
            return Err(W::PointHazard);
        }
        let h: f64 = k.needs.and_then(|n| n.headroom).unwrap_or(0.0) * scale;
        let up: [f64; 3] = raised(p, pos, &row.spot, h, k.ground_lift.unwrap_or(0.0))?;
        if up != pos && !k.anchors.contains(&A::Air) {
            return Err(W::PointHazard);
        }
        pos = up;
    }
    fit_why(k, p.spot.as_ref(), scale).map(|()| Pose { pos, group: Group::Today })
}

fn off_wall(k: &Kind, p: &Pl, row: &Row, s: &Spot, scale: f64, tall: f64) -> Result<Pose, W> {
    let o: Open = opening(k, s).filter(|o| (o.pos[0] - p.pos[0]).hypot(o.pos[2] - p.pos[2]) >= f64::from(WALL_OUT)).ok_or(W::FitWall)?;
    if guarded(p) {
        return Err(W::PointStand);
    }
    if row.spot.hazard.is_some() {
        return Err(W::PointHazard);
    }
    if o.space.headroom.is_none_or(|h| h < tall) {
        return Err(W::FitTall);
    }
    fit_why(k, Some(s), scale).map(|()| Pose { pos: [o.pos[0], o.pos[1] + k.ground_lift.unwrap_or(0.0), o.pos[2]], group: Group::Today })
}

fn guarded(p: &Pl) -> bool {
    static G: Once<Set<&'static str>> = Once::new();
    G.get_or_init(|| data().map(|d| d.gates.values().flat_map(|g| g.watches.iter().map(|w| w.placement.as_str())).collect()).unwrap_or_default()).contains(p.id.as_str())
}

pub fn is_open(g: Group) -> bool {
    !matches!(g, Group::BelowRooted)
}

fn overboard(k: &Kind, p: &Pl) -> bool {
    p.moving_floor && k.id != p.kind && k.rides_moving_floor != Some(true)
}

fn grounded(k: &Kind) -> bool {
    k.anchors.contains(&A::Floor) && !k.anchors.iter().any(|a| matches!(a, A::Air | A::Wall | A::Ceiling))
}

pub fn seat<'a>(k: &Kind, p: &'a Pl, scale: f64) -> Result<(Pose, Option<&'a AltSpot>), W> {
    if overboard(k, p) {
        return Err(W::FitMoving);
    }
    let got: Result<Pose, W> = match points().map_err(|_| W::PointBlank)?.get(&p.id) {
        Some(row) if row.wall && k.id != p.kind && grounded(k) && p.alt_spot.as_ref().is_some_and(|a| fits_at(k, Some(&a.spot), scale)) => Err(W::FitWall),
        None => fit_why(k, p.spot.as_ref(), scale).map(|()| Pose { pos: p.pos, group: Group::Today }),
        Some(row) => pose(k, p, row, scale).and_then(|q| {
            if !is_open(q.group) || (p.alt_spot.is_some() && matches!(q.group, Group::Below | Group::Moved)) {
                Err(W::PointStand)
            } else if rl::walks(k) && matches!(q.group, Group::Below | Group::Moved) {
                Err(W::FitRail)
            } else {
                Ok(q)
            }
        }),
    };
    match p.alt_spot.as_ref().filter(|a| got.is_err() && fits_at(k, Some(&a.spot), scale)) {
        Some(a) => Ok((Pose { pos: [a.pos[0], a.pos[1] + rise(k, &a.spot, scale), a.pos[2]], group: Group::Today }, Some(a))),
        None => got.map(|q| (q, None)),
    }
}

pub fn pose_for(k: &Kind, p: &Pl, scale: f64) -> Result<Pose, W> {
    seat(k, p, scale).map(|(q, _)| q)
}

pub fn stands_on<'a>(k: &Kind, p: &'a Pl) -> Option<&'a Spot> {
    let alt: Option<&'a AltSpot> = seat(k, p, 1.0).or_else(|_| seat(k, p, 0.0)).ok().and_then(|(_, a)| a);
    alt.map(|a| &a.spot).or(p.spot.as_ref())
}

fn hanging(p: &Pl, row: &Row, s: &Spot, n: Need) -> Result<Pose, W> {
    let on: Vec<Offer> = offered(s).into_iter().filter(|o| o.anchor == A::Air).collect();
    if on.is_empty() {
        return Err(W::FitMedium);
    }
    if !on.iter().any(|o| o.space.clear_radius.is_some_and(|c| c >= n.r)) {
        return Err(if on.iter().any(|o| o.space.clear_radius.is_none()) { W::PointBlank } else { W::FitWide });
    }
    if row.spot.up.is_some_and(|u| u < n.h) {
        return Err(W::FitTall);
    }
    raised(p, p.pos, &row.spot, n.h, n.lift).map(|pos| Pose { pos, group: Group::Own })
}

pub fn pose(k: &Kind, p: &Pl, row: &Row, scale: f64) -> Result<Pose, W> {
    if p.kind == k.id {
        return Ok(Pose { pos: p.pos, group: Group::Original });
    }
    if overboard(k, p) {
        return Err(W::FitMoving);
    }
    let on_ground: bool = k.anchors.iter().any(|a| matches!(a, A::Floor | A::Sand));
    let in_air: bool = !on_ground && k.anchors.contains(&A::Air);
    let spot: Option<&Spot> = p.spot.as_ref();
    if spot.is_some_and(wet) || !(on_ground || in_air) || (row.wall && in_air) {
        return today(k, p, row, scale, on_ground);
    }
    let (Some(Space { clear_radius: Some(r), headroom: Some(h) }), Some(s)) = (k.room(), spot) else {
        return Err(if k.needs.is_none_or(|n| n.clear_radius.is_none() || n.headroom.is_none()) { W::FitNoSize } else { W::FitUnmeasured });
    };
    if k.enters_voids == Some(true) && s.has_voids == Some(true) {
        return Err(W::FitVoid);
    }
    if k.enters_water == Some(true) && s.water_near == Some(true) {
        return Err(W::FitWater);
    }
    let n: Need = Need { r: r * scale, h: h * scale, lift: k.ground_lift.unwrap_or(0.0), body: k.body.map_or(0.0, |b| b.radius) * scale };
    if row.wall {
        return off_wall(k, p, row, s, scale, n.h);
    }
    if row.spot.y.is_none() {
        return if on_ground { Err(W::NoFloor) } else { hanging(p, row, s, n) };
    }
    if on_ground {
        ground(row, n, k.movement == Some(M::Fixed), guarded(p) || p.alt_spot.is_some())
    } else {
        air(p, row, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data::{resolve_spot, FightRoom, Offer as Of};
    use std::collections::BTreeMap as Tree;

    fn pt(x: f64, y: f64, drop: f64, head: f64, clear: f64, slope: f64, reach: bool) -> Pt {
        Pt { x, y: Some(y), z: 20.0, drop: Some(drop), head: Some(head), up: None, clear: Some(clear), clear_spot: None, slope: Some(slope), reach, hazard: None, hazard_y: None }
    }

    fn on(q: Pt, h: Hz, y: Option<f64>) -> Pt {
        Pt { hazard: Some(h), hazard_y: y, ..q }
    }

    fn spot_pt(drop: f64, head: f64, clear: f64) -> Pt {
        pt(10.0, 5.0, drop, head, clear, 5.0, true)
    }

    fn blind(up: Option<f64>) -> Pt {
        Pt { x: 10.0, y: None, z: 20.0, drop: None, head: None, up, clear: None, clear_spot: None, slope: None, reach: false, hazard: None, hazard_y: None }
    }

    fn row(spot: Pt, ring: Vec<Pt>) -> Row {
        Row { map: "M".to_string(), spot, wall: false, front: None, ring }
    }

    fn kind(a: A, r: f64, h: f64) -> Kind {
        Kind {
            id: "Enemy_T".to_string(),
            anchors: vec![a],
            needs: Some(Space { clear_radius: Some(r), headroom: Some(h) }),
            movement: Some(M::Walks),
            enters_voids: None,
            enters_water: None,
            ground_lift: None,
            fight_room: None,
            ..data().unwrap().kind("Enemy_Stalfos").unwrap().clone()
        }
    }

    fn place(offers: Vec<Of>) -> Pl {
        let s: Spot = Spot { offers, floor_drop: Some(0.0), water_depth: None, nearest_open: None, has_voids: None, offers_from: "region".to_string(), water_near: None, measured: None };
        Pl { id: "made-up".to_string(), kind: "Enemy_Keese".to_string(), pos: [10.0, 8.0, 20.0], spot: Some(s), alt_spot: None, ..data().unwrap().placement("9b68efc6a861c030").unwrap().clone() }
    }

    fn offer(a: A, r: f64, h: f64) -> Of {
        Of { anchor: a, space: Space { clear_radius: Some(r), headroom: Some(h) } }
    }

    fn go(k: &Kind, p: &Pl, r: &Row) -> Result<Pose, W> {
        pose(k, p, r, 1.0)
    }

    #[test]
    fn the_placements_own_kind_is_back_at_its_own_position_with_no_fit_check() {
        let p: Pl = place(vec![]);
        let mut k: Kind = kind(A::Air, 50.0, 50.0);
        k.id = p.kind.clone();
        let r: Row = row(blind(None), vec![]);
        assert_eq!(go(&k, &p, &r), Ok(Pose { pos: p.pos, group: Group::Original }));
    }

    #[test]
    fn feat_the_ship_takes_nineteen_kinds_at_the_stalfos_own_spot_and_says_why_it_refuses_the_rest() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        for id in ["333a59b46b74422f", "74d22224d4c1f770"] {
            let p: &Pl = d.placement(id).unwrap();
            let bag: Vec<&Kind> = d.placeable();
            let fits: Vec<&Kind> = bag.iter().copied().filter(|k| seat(k, p, 1.0).is_ok()).collect();
            assert_eq!(fits.len(), 19, "{:?}", fits.iter().map(|k| k.id.as_str()).collect::<Vec<_>>());
            for k in bag {
                let row: Result<Pose, W> = pose(k, p, &points().unwrap()[id], 1.0);
                if k.rides_moving_floor == Some(true) {
                    assert_eq!(row.map(|q| q.pos), Ok(p.pos), "{}", k.id);
                } else {
                    assert_eq!((seat(k, p, 1.0).map(|_| ()), row.map(|_| ())), (Err(W::FitMoving), Err(W::FitMoving)), "{}", k.id);
                }
            }
        }
    }

    fn swappable() -> Vec<&'static Pl> {
        data().unwrap().placements.iter().filter(|p| p.can_be_swapped && p.source == crate::enemy_rando::data::Source::Vanilla).collect()
    }

    #[test]
    fn every_swappable_spot_takes_its_own_kind_and_no_closed_group_is_given() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        assert_eq!(GROUPS.iter().filter(|g| !is_open(**g)).collect::<Vec<&Group>>(), [&Group::BelowRooted]);
        let mut shut: usize = 0;
        for p in swappable() {
            assert_eq!(pose_for(d.kind(&p.kind).unwrap(), p, 1.0), Ok(Pose { pos: p.pos, group: Group::Original }), "{}", p.id);
            for k in d.placeable() {
                assert!(pose_for(k, p, 1.0).is_ok_and(|q| is_open(q.group)) || pose_for(k, p, 1.0).is_err(), "{} {}", p.id, k.id);
                if p.alt_spot.is_none() && pose(k, p, &points().unwrap()[&p.id], 1.0).is_ok_and(|q| q.group == Group::BelowRooted) {
                    assert_eq!(pose_for(k, p, 1.0), Err(W::PointStand), "{} {}", p.id, k.id);
                    shut += 1;
                }
            }
        }
        assert!(shut > 0);
    }

    #[test]
    fn a_gate_guard_stands_only_where_the_walk_mesh_reaches() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        let mut n: usize = 0;
        for p in swappable().into_iter().filter(|p| guarded(p)) {
            let r: &Row = &points().unwrap()[&p.id];
            for k in d.placeable().into_iter().filter(|k| k.anchors.contains(&A::Floor) && !k.anchors.iter().any(|a| matches!(a, A::WaterSurface | A::Underwater))) {
                let Ok(q) = pose(k, p, r, 1.0) else {
                    continue;
                };
                if q.group == Group::Original {
                    continue;
                }
                let c: &Pt = std::iter::once(&r.spot).chain(r.ring.iter()).find(|c| (c.x - q.pos[0]).abs() < 1e-3 && (c.z - q.pos[2]).abs() < 1e-3).unwrap();
                assert!(c.reach, "{} at {}: {q:?}", k.id, p.id);
                n += 1;
            }
        }
        println!("GUARDS {n} ground poses, all on the walk mesh");
        assert!(n > 100);
    }

    #[test]
    fn a_wall_kind_and_a_wet_spot_keep_todays_rule_and_todays_position() {
        let r: Row = row(spot_pt(0.0, 9.0, 9.0), vec![]);
        let wall: Kind = kind(A::Wall, 1.0, 2.0);
        let p: Pl = place(vec![offer(A::Wall, 2.0, 3.0)]);
        assert_eq!(go(&wall, &p, &r), Ok(Pose { pos: p.pos, group: Group::Today }));
        let narrow: Pl = place(vec![offer(A::Wall, 0.5, 3.0)]);
        assert_eq!(go(&wall, &narrow, &r), Err(W::FitWide));
        let wet: Pl = place(vec![offer(A::WaterSurface, 5.0, 5.0)]);
        assert_eq!(go(&kind(A::Floor, 1.0, 2.0), &wet, &r), Err(W::FitMedium));
        assert_eq!(go(&kind(A::WaterSurface, 1.0, 2.0), &wet, &r), Ok(Pose { pos: wet.pos, group: Group::Today }));
    }

    #[test]
    fn a_ground_kind_never_stands_on_a_hazard_and_moves_to_a_safe_point() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Floor, 1.0, 2.0);
        let safe: Pt = pt(12.0, 5.0, 0.0, 3.0, 2.0, 5.0, true);
        for h in [Hz::Lava, Hz::HurtFloor, Hz::Water, Hz::Pit] {
            let s: Pt = on(spot_pt(0.0, 9.0, 9.0), h, Some(5.0));
            assert_eq!(go(&k, &p, &row(s, vec![])), Err(W::PointHazard), "{h:?}");
            assert_eq!(go(&k, &p, &row(s, vec![on(safe, h, Some(5.0)), safe])).map(|x| x.group), Ok(Group::Moved), "{h:?}");
            assert_eq!(go(&k, &p, &row(s, vec![on(safe, h, Some(5.0))])), Err(W::PointHazard), "{h:?}");
        }
        let mut own: Kind = k.clone();
        own.id = p.kind.clone();
        assert_eq!(go(&own, &p, &row(on(spot_pt(0.0, 9.0, 9.0), Hz::Lava, Some(5.0)), vec![])).map(|x| x.group), Ok(Group::Original));
    }

    #[test]
    fn a_flier_is_raised_over_lava_a_hurting_floor_and_water_and_not_over_a_pit() {
        let mut p: Pl = place(vec![]);
        p.pos[1] = 4.3;
        let mut k: Kind = kind(A::Air, 1.0, 1.5);
        let s: Pt = spot_pt(-0.7, 9.0, 2.0);
        for h in [Hz::Lava, Hz::HurtFloor, Hz::Water] {
            assert_eq!(go(&k, &p, &row(on(s, h, Some(6.0)), vec![])).map(|x| x.pos[1]), Ok(7.0), "{h:?}");
            assert_eq!(go(&k, &p, &row(on(s, h, None), vec![])).map(|x| x.pos[1]), Ok(6.0), "{h:?}");
        }
        assert_eq!(go(&k, &p, &row(on(s, Hz::Pit, Some(-20.0)), vec![])).map(|x| x.pos[1]), Ok(5.0));
        k.ground_lift = Some(1.5);
        assert_eq!(go(&k, &p, &row(on(s, Hz::Lava, Some(6.0)), vec![])).map(|x| x.pos[1]), Ok(7.5));
        k.ground_lift = None;
        assert!(go(&k, &p, &row(on(spot_pt(-0.7, 3.5, 2.0), Hz::Lava, Some(6.0)), vec![])).is_ok());
        assert_eq!(go(&k, &p, &row(on(spot_pt(-0.7, 3.4, 2.0), Hz::Lava, Some(6.0)), vec![])), Err(W::PointHazard));
        p.pos[1] = 12.0;
        assert_eq!(go(&k, &p, &row(on(spot_pt(7.0, 9.0, 2.0), Hz::Lava, Some(5.0)), vec![])), Ok(Pose { pos: p.pos, group: Group::Own }));
    }

    #[test]
    fn a_flier_at_a_spot_with_no_floor_is_raised_over_the_hazard_or_refused() {
        let p: Pl = place(vec![offer(A::Air, 2.0, 9.0)]);
        let k: Kind = kind(A::Air, 1.5, 2.0);
        let at = |up: Option<f64>, y: Option<f64>| -> Result<f64, W> { go(&k, &p, &row(on(blind(up), Hz::Water, y), vec![])).map(|x| x.pos[1]) };
        assert_eq!(at(None, Some(8.5)), Ok(9.5));
        assert_eq!(at(Some(3.5), Some(8.5)), Ok(9.5));
        assert_eq!(at(Some(3.4), Some(8.5)), Err(W::PointHazard));
        assert_eq!(at(None, Some(2.0)), Ok(8.0));
        assert_eq!(at(None, None), Err(W::PointHazard));
    }

    #[test]
    fn todays_rule_reads_the_hazard_first_except_for_a_kind_that_swims() {
        let deep: Pt = on(spot_pt(4.0, 9.0, 9.0), Hz::Water, Some(8.0));
        let r: Row = row(deep, vec![]);
        let p: Pl = place(vec![offer(A::WaterSurface, 5.0, 5.0), offer(A::Air, 5.0, 5.0), offer(A::Floor, 5.0, 5.0), offer(A::Wall, 5.0, 5.0)]);
        assert_eq!(go(&kind(A::Floor, 1.0, 2.0), &p, &r), Err(W::PointHazard));
        assert_eq!(go(&kind(A::Wall, 1.0, 2.0), &p, &r), Err(W::PointHazard));
        assert_eq!(go(&kind(A::WaterSurface, 1.0, 2.0), &p, &r), Ok(Pose { pos: p.pos, group: Group::Today }));
        assert_eq!(go(&kind(A::Air, 1.0, 2.0), &p, &r), Ok(Pose { pos: [10.0, 9.0, 20.0], group: Group::Today }));
        let far: Row = row(on(spot_pt(4.0, 9.0, 9.0), Hz::Lava, Some(4.0)), vec![]);
        assert_eq!(go(&kind(A::Wall, 1.0, 2.0), &p, &far), Ok(Pose { pos: p.pos, group: Group::Today }));
    }

    #[test]
    fn a_flier_at_the_spots_height_reads_the_room_there_and_a_lowered_one_the_room_near_the_floor() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Air, 1.0, 1.5);
        let at = |head: f64, clear: f64, there: Option<f64>| -> Result<Group, W> { go(&k, &p, &row(Pt { clear_spot: there, ..spot_pt(3.0, head, clear) }, vec![])).map(|x| x.group) };
        assert_eq!(at(9.0, 0.1, Some(2.0)), Ok(Group::Own));
        assert_eq!(at(9.0, 2.0, Some(0.1)), Err(W::FitWide));
        assert_eq!(at(9.0, 2.0, None), Ok(Group::Own));
        assert_eq!(at(4.0, 2.0, Some(0.1)), Ok(Group::Lowered));
        assert_eq!(at(4.0, 0.1, Some(2.0)), Err(W::FitWide));
    }

    #[test]
    fn a_ground_kind_stands_on_the_spots_own_floor_plus_its_lift_and_ignores_reach_there() {
        let p: Pl = place(vec![]);
        let mut k: Kind = kind(A::Floor, 1.0, 2.0);
        k.ground_lift = Some(0.5);
        let mut s: Pt = spot_pt(0.3, 2.0, 1.0);
        s.reach = false;
        assert_eq!(go(&k, &p, &row(s, vec![])), Ok(Pose { pos: [10.0, 5.5, 20.0], group: Group::Own }));
        let mut high: Pt = spot_pt(2.0, 2.0, 1.0);
        high.reach = false;
        assert_eq!(go(&k, &p, &row(high, vec![])), Err(W::PointStand));
        assert_eq!(go(&k, &p, &row(spot_pt(2.0, 2.0, 1.0), vec![])), Ok(Pose { pos: [10.0, 5.5, 20.0], group: Group::Below }));
        k.movement = Some(M::Fixed);
        assert_eq!(go(&k, &p, &row(spot_pt(2.0, 2.0, 1.0), vec![])).map(|x| x.group), Ok(Group::BelowRooted));
    }

    #[test]
    fn a_wall_beside_the_spot_sends_a_ground_kind_to_the_ring_and_a_low_ceiling_refuses_it() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Floor, 1.0, 2.0);
        let ring: Vec<Pt> = vec![pt(12.0, 5.0, 0.0, 3.0, 2.0, 5.0, true)];
        assert_eq!(go(&k, &p, &row(spot_pt(0.0, 3.0, 0.5), ring.clone())), Ok(Pose { pos: [12.0, 5.0, 20.0], group: Group::Moved }));
        assert_eq!(go(&k, &p, &row(spot_pt(0.0, 3.0, 0.5), vec![])), Err(W::FitWide));
        assert_eq!(go(&k, &p, &row(spot_pt(0.0, 1.9, 5.0), vec![])), Err(W::FitTall));
    }

    #[test]
    fn bug_a_wide_enemy_climbs_into_an_overhang_beside_its_spot() {
        let (d, rows): (&crate::enemy_rando::data::Data, &std::collections::HashMap<String, Row>) = (data().unwrap(), points().unwrap());
        let k: &Kind = d.kind("Enemy_Peahat_AircraftCarrier").unwrap();
        let old: [(&str, usize); 8] = [("ea66f974ac4befe9", 2), ("b021ac9a3f867105", 0), ("9184f95e5bf47ddf", 4), ("6fdfdaf6d2d89d79", 0), ("fc0e11f3bbc80a83", 5), ("0d91c16e19a8d11e", 0), ("abf57f930bd44998", 0), ("ac338ad970a45bb5", 5)];
        let mut moved: usize = 0;
        for (id, i) in old {
            let r: &Row = &rows[id];
            let was: &Pt = std::iter::once(&r.spot).chain(r.ring.iter()).nth(i).unwrap();
            let got: Result<Pose, W> = pose(k, d.placement(id).unwrap(), r, 1.0);
            println!("OVERHANG {id}: {got:?}");
            assert!(got.is_err() || got.is_ok_and(|q| (q.pos[0], q.pos[2]) != (was.x, was.z)), "{id} still under its overhang: {got:?}");
            moved += usize::from(got.is_ok());
        }
        assert_eq!(moved, 3);
    }

    #[test]
    fn bug_a_jumping_enemy_sent_off_a_wall_hits_the_ceiling_of_the_opening() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        let p: &Pl = d.placement("282f9be0f907855f").unwrap();
        for id in ["Enemy_Stalfos", "Enemy_Stalfos_Weak", "Enemy_Lizalfos"] {
            assert_eq!(pose_for(d.kind(id).unwrap(), p, 1.0), Err(W::FitTall), "{id}");
        }
        assert!(pose_for(d.kind("Enemy_Gohma_Larva").unwrap(), p, 1.0).is_ok());
    }

    #[test]
    fn bug_an_octorok_has_its_top_in_the_ceiling_of_a_low_pool() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        for id in ["5b4d7f534d24e364", "d38e5ac16ec2ed55"] {
            assert_eq!(pose_for(d.kind("Enemy_Octorok").unwrap(), d.placement(id).unwrap(), 1.0), Err(W::FitTall), "{id}");
        }
    }

    #[test]
    fn a_steep_or_deep_point_is_refused() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Floor, 1.0, 2.0);
        let mut steep: Pt = spot_pt(0.0, 3.0, 2.0);
        steep.slope = Some(40.5);
        assert_eq!(go(&k, &p, &row(steep, vec![])), Err(W::PointStand));
        steep.slope = Some(40.0);
        assert!(go(&k, &p, &row(steep, vec![])).is_ok());
        let mut deep: Pt = spot_pt(12.5, 3.0, 2.0);
        assert_eq!(go(&k, &p, &row(deep, vec![])), Err(W::PointStand));
        deep.drop = Some(12.0);
        assert!(go(&k, &p, &row(deep, vec![])).is_ok());
    }

    #[test]
    fn an_unreachable_ring_point_is_skipped_and_the_next_one_taken() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Floor, 1.0, 2.0);
        let ring: Vec<Pt> = vec![pt(11.0, 5.0, 0.0, 3.0, 2.0, 5.0, false), pt(12.0, 5.0, 0.0, 3.0, 2.0, 5.0, true), pt(13.0, 5.0, 0.0, 3.0, 2.0, 5.0, true)];
        assert_eq!(go(&k, &p, &row(spot_pt(0.0, 3.0, 0.5), ring)), Ok(Pose { pos: [12.0, 5.0, 20.0], group: Group::Moved }));
        let none: Vec<Pt> = vec![pt(11.0, 5.0, 0.0, 3.0, 2.0, 5.0, false)];
        assert_eq!(go(&k, &p, &row(spot_pt(0.0, 3.0, 0.5), none)), Err(W::PointStand));
    }

    #[test]
    fn a_low_ceiling_lowers_a_flier_and_one_too_low_refuses_it() {
        let p: Pl = place(vec![]);
        let mut k: Kind = kind(A::Air, 1.0, 1.5);
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, 4.0, 2.0), vec![])), Ok(Pose { pos: [10.0, 7.5, 20.0], group: Group::Lowered }));
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, 6.0, 2.0), vec![])), Ok(Pose { pos: [10.0, 8.0, 20.0], group: Group::Own }));
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, NO_CEILING, 2.0), vec![])).map(|x| x.pos[1]), Ok(8.0));
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, 1.4, 2.0), vec![])), Err(W::FitTall));
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, 4.0, 0.9), vec![])), Err(W::FitWide));
        k.ground_lift = Some(0.5);
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, 3.5, 2.0), vec![])).map(|x| x.pos[1]), Ok(7.5));
        let mut low: Pl = p.clone();
        low.pos[1] = 5.2;
        assert_eq!(go(&k, &low, &row(spot_pt(0.2, 4.0, 2.0), vec![])), Ok(Pose { pos: [10.0, 5.5, 20.0], group: Group::Own }));
    }

    #[test]
    fn a_flier_with_a_wall_at_the_spot_moves_to_a_ring_point_that_holds_it() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Air, 1.0, 1.5);
        let ring: Vec<Pt> = vec![pt(12.0, 5.0, 0.0, 3.0, 2.0, 5.0, false)];
        assert_eq!(go(&k, &p, &row(spot_pt(3.0, 4.0, 0.5), ring)), Ok(Pose { pos: [12.0, 6.5, 20.0], group: Group::Moved }));
    }

    #[test]
    fn a_spot_with_no_floor_takes_only_kinds_in_the_air_at_its_own_height() {
        let p: Pl = place(vec![offer(A::Air, 2.0, 9.0)]);
        let flier: Kind = kind(A::Air, 1.5, 2.0);
        assert_eq!(go(&flier, &p, &row(blind(None), vec![])), Ok(Pose { pos: p.pos, group: Group::Own }));
        assert_eq!(go(&flier, &p, &row(blind(Some(2.0)), vec![])).map(|x| x.pos), Ok(p.pos));
        assert_eq!(go(&flier, &p, &row(blind(Some(1.9)), vec![])), Err(W::FitTall));
        assert_eq!(go(&kind(A::Air, 2.5, 2.0), &p, &row(blind(None), vec![])), Err(W::FitWide));
        assert_eq!(go(&flier, &place(vec![]), &row(blind(None), vec![])), Err(W::FitMedium));
        assert_eq!(go(&kind(A::Floor, 1.0, 2.0), &p, &row(blind(None), vec![])), Err(W::NoFloor));
    }

    #[test]
    fn the_scale_multiplies_the_needs() {
        let p: Pl = place(vec![]);
        let k: Kind = kind(A::Floor, 1.0, 2.0);
        let r: Row = row(spot_pt(0.0, 2.5, 1.6), vec![]);
        assert!(pose(&k, &p, &r, 1.0).is_ok());
        assert_eq!(pose(&k, &p, &r, 1.5), Err(W::FitTall));
        let wide: Row = row(spot_pt(0.0, 9.0, 1.4), vec![]);
        assert_eq!(pose(&k, &p, &wide, 1.5), Err(W::FitWide));
        assert!(pose(&k, &p, &wide, 1.4).is_ok());
    }

    #[test]
    fn a_fight_room_wider_than_the_needs_is_asked_of_the_point() {
        let fight = |r: f64| -> Option<FightRoom> { Some(FightRoom { clear_radius: r, why: "wide swings".to_string() }) };
        for a in [A::Floor, A::Air] {
            let p: Pl = place(vec![]);
            let mut k: Kind = kind(a, 1.0, 2.0);
            let r: Row = row(spot_pt(0.0, 9.0, 3.9), vec![]);
            assert!(go(&k, &p, &r).is_ok(), "{a:?}");
            k.fight_room = fight(4.0);
            assert_eq!(go(&k, &p, &r), Err(W::FitWide), "{a:?}");
            assert!(go(&k, &p, &row(spot_pt(0.0, 9.0, 4.0), vec![])).is_ok(), "{a:?}");
            assert_eq!(pose(&k, &p, &row(spot_pt(0.0, 9.0, 5.9), vec![]), 1.5), Err(W::FitWide), "{a:?}");
            k.fight_room = fight(0.5);
            assert_eq!(go(&k, &p, &row(spot_pt(0.0, 9.0, 0.9), vec![])), Err(W::FitWide), "{a:?}");
        }
    }

    #[test]
    fn the_fight_rooms_in_the_data_change_no_placeable_kinds_clear_radius() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        let mut n: usize = 0;
        for k in d.placeable() {
            assert_eq!(k.room(), k.needs, "{}", k.id);
            let wide: bool = k.body.zip(k.needs.and_then(|s| s.clear_radius)).is_some_and(|(b, r)| r > b.radius + 0.5);
            assert_eq!(k.fight_room.as_ref().map(|f| f.clear_radius), k.needs.and_then(|s| s.clear_radius).filter(|_| wide), "{}", k.id);
            n += usize::from(wide);
        }
        println!("FIGHT ROOM {n} placeable kinds");
        assert!(n > 0);
    }

    #[test]
    fn voids_and_water_refuse_as_today() {
        let mut p: Pl = place(vec![]);
        let mut k: Kind = kind(A::Floor, 1.0, 2.0);
        let r: Row = row(spot_pt(0.0, 3.0, 2.0), vec![]);
        k.enters_voids = Some(true);
        k.enters_water = Some(true);
        assert!(go(&k, &p, &r).is_ok());
        p.spot.as_mut().unwrap().has_voids = Some(true);
        assert_eq!(go(&k, &p, &r), Err(W::FitVoid));
        p.spot.as_mut().unwrap().has_voids = Some(false);
        p.spot.as_mut().unwrap().water_near = Some(true);
        assert_eq!(go(&k, &p, &r), Err(W::FitWater));
        k.enters_water = Some(false);
        assert!(go(&k, &p, &r).is_ok());
    }

    #[test]
    fn a_blank_that_a_rule_reads_says_the_data_is_missing() {
        let p: Pl = place(vec![offer(A::Air, 2.0, 9.0)]);
        let ground: Kind = kind(A::Floor, 1.0, 2.0);
        let flier: Kind = kind(A::Air, 1.0, 1.5);
        for field in 0..3 {
            let mut s: Pt = spot_pt(0.0, 3.0, 2.0);
            match field {
                0 => s.head = None,
                1 => s.clear = None,
                _ => s.slope = None,
            }
            assert_eq!(go(&ground, &p, &row(s, vec![])), Err(W::PointBlank), "ground {field}");
            if field < 2 {
                assert_eq!(go(&flier, &p, &row(s, vec![])), Err(W::PointBlank), "air {field}");
            }
        }
        let mut s: Pt = spot_pt(0.0, 3.0, 2.0);
        s.slope = None;
        let ring: Vec<Pt> = vec![pt(12.0, 5.0, 0.0, 3.0, 2.0, 5.0, true)];
        assert!(go(&ground, &p, &row(s, ring)).is_ok(), "a blank is no reason when a later point holds");
        let mut open: Pl = p.clone();
        open.spot.as_mut().unwrap().offers = vec![Of { anchor: A::Air, space: Space { clear_radius: None, headroom: Some(9.0) } }];
        assert_eq!(go(&flier, &open, &row(blind(None), vec![])), Err(W::PointBlank));
        let mut none: Kind = kind(A::Floor, 1.0, 2.0);
        none.needs = Some(Space { clear_radius: Some(1.0), headroom: None });
        assert_eq!(go(&none, &p, &row(spot_pt(0.0, 3.0, 2.0), vec![])), Err(W::FitNoSize));
        let mut unseen: Pl = p.clone();
        unseen.spot = None;
        assert_eq!(go(&ground, &unseen, &row(spot_pt(0.0, 3.0, 2.0), vec![])), Err(W::FitUnmeasured));
    }

    struct Table {
        kinds: Vec<&'static Kind>,
        spots: Vec<&'static Pl>,
        rows: Vec<&'static Row>,
        poses: Vec<Vec<Result<Pose, W>>>,
    }

    fn table(scale: f64) -> Table {
        let d: &'static crate::enemy_rando::data::Data = data().unwrap();
        let kinds: Vec<&'static Kind> = d.placeable();
        let spots: Vec<&'static Pl> = d.placements.iter().filter(|p| p.can_be_swapped).collect();
        let rows: Vec<&'static Row> = spots.iter().map(|p| &points().unwrap()[&p.id]).collect();
        let poses: Vec<Vec<Result<Pose, W>>> = kinds.iter().map(|k| spots.iter().zip(&rows).map(|(p, r)| pose(k, p, r, scale)).collect()).collect();
        Table { kinds, spots, rows, poses }
    }

    fn body_error(k: &Kind, p: &Pl, r: &Row, scale: f64, q: &Pose) -> Option<String> {
        let near: f64 = ((q.pos[0] - p.pos[0]).powi(2) + (q.pos[2] - p.pos[2]).powi(2)).sqrt();
        if near > 3.01 {
            return Some(format!("{near:.2} m from the spot"));
        }
        if matches!(q.group, Group::Original | Group::Today) {
            return None;
        }
        let lift: f64 = k.ground_lift.unwrap_or(0.0);
        let h: f64 = k.needs.and_then(|n| n.headroom).unwrap_or(0.0) * scale;
        let top: f64 = q.pos[1] - lift + h;
        let at: Option<&Pt> = std::iter::once(&r.spot).chain(r.ring.iter()).find(|c| (c.x - q.pos[0]).abs() < 1e-9 && (c.z - q.pos[2]).abs() < 1e-9);
        let Some(c) = at else {
            return Some("no measured point under the pose".to_string());
        };
        match (c.y, c.head, c.up) {
            (Some(y), Some(head), _) => {
                if q.pos[1] < y + lift - 1e-9 {
                    Some(format!("body {:.2} under the floor {:.2}", q.pos[1] - lift, y))
                } else if head < NO_CEILING && top > y + head + 1e-9 {
                    Some(format!("body top {top:.2} over the ceiling {:.2}", y + head))
                } else {
                    None
                }
            }
            (None, _, up) => up.filter(|u| top - q.pos[1] > *u + 1e-9).map(|u| format!("body {:.2} over the room {u:.2} above the spot", top - q.pos[1])),
            _ => Some("a point with a floor and no head".to_string()),
        }
    }

    #[test]
    fn the_royal_tomb_keese_spot_gives_no_poe_a_pose_through_the_ceiling_and_the_keese_its_own() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        for id in ["9b68efc6a861c030", "2c5344aa5c222122"] {
            let p: &Pl = d.placement(id).unwrap();
            let r: &Row = &points().unwrap()[id];
            let keese: &Kind = d.kind(&p.kind).unwrap();
            assert_eq!(pose(keese, p, r, 1.0).map(|x| x.group), Ok(Group::Original), "{id}");
            let mut n: usize = 0;
            for k in d.placeable().into_iter().filter(|k| k.family == "Poe") {
                let got: Result<Pose, W> = pose(k, p, r, 1.0);
                println!("TOMB {id} {} {:?}", k.id, got);
                if let Ok(q) = got {
                    n += 1;
                    assert_eq!(body_error(k, p, r, 1.0, &q), None, "{} at {id}", k.id);
                }
            }
            println!("TOMB {id} {n} Poe poses");
        }
    }

    #[test]
    fn no_pose_but_the_original_and_a_swimmer_is_in_a_hazard_or_less_than_a_metre_over_it() {
        for scale in [1.0, 1.5] {
            let t: Table = table(scale);
            let mut bad: Vec<String> = Vec::new();
            let mut over: usize = 0;
            for (ki, k) in t.kinds.iter().enumerate() {
                let swims: bool = k.anchors.iter().any(|a| matches!(a, A::WaterSurface | A::Underwater));
                let stands: bool = k.anchors.iter().any(|a| matches!(a, A::Floor | A::Sand));
                for (si, r) in t.rows.iter().enumerate() {
                    let Ok(q) = &t.poses[ki][si] else {
                        continue;
                    };
                    if q.group == Group::Original || (swims && q.group == Group::Today) {
                        continue;
                    }
                    let c: &Pt = if q.group == Group::Moved { r.ring.iter().find(|c| c.x == q.pos[0] && c.z == q.pos[2]).unwrap() } else { &r.spot };
                    if let Some(h) = c.hazard {
                        over += 1;
                        if stands || (h != Hz::Pit && q.pos[1] + 1e-9 < c.hazard_y.unwrap() + HAZARD_GAP) {
                            bad.push(format!("{} at {}: {h:?} at {:?}, {q:?}", k.id, t.spots[si].id, c.hazard_y));
                        }
                    }
                }
            }
            println!("HAZARDS scale {scale}: {over} poses over a hazard, {} in it", bad.len());
            assert!(bad.is_empty() && over > 0, "first 20: {:#?}", &bad[..bad.len().min(20)]);
        }
    }

    #[test]
    fn every_pose_keeps_the_body_under_the_measured_ceiling_over_the_floor_and_within_three_metres() {
        for scale in [1.0, 1.5] {
            let t: Table = table(scale);
            let mut n: usize = 0;
            let mut bad: Vec<String> = Vec::new();
            let mut today_over: usize = 0;
            for (ki, k) in t.kinds.iter().enumerate() {
                for si in 0..t.spots.len() {
                    if let Ok(q) = &t.poses[ki][si] {
                        n += 1;
                        if let Some(e) = body_error(k, t.spots[si], t.rows[si], scale, q) {
                            bad.push(format!("{} at {}: {e}", k.id, t.spots[si].id));
                        }
                        if q.group == Group::Today {
                            let top: f64 = q.pos[1] + k.needs.and_then(|x| x.headroom).unwrap_or(0.0) * scale;
                            let r: &Row = t.rows[si];
                            today_over += usize::from(r.spot.y.zip(r.spot.head).is_some_and(|(y, h)| h < NO_CEILING && top > y + h));
                        }
                    }
                }
            }
            println!("POSES scale {scale}: {n} checked, {} bad, {today_over} Today poses taller than the ceiling over the spot (today's rule, position unchanged)", bad.len());
            assert!(bad.is_empty(), "first 20: {:#?}", &bad[..bad.len().min(20)]);
            assert!(n > 10000);
        }
    }

    #[test]
    fn the_numbers_of_the_pose_against_today() {
        let t: Table = table(1.0);
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        let (nk, ns): (usize, usize) = (t.kinds.len(), t.spots.len());
        let fits = |k: &Kind, p: &Pl| -> bool { resolve_spot(k, p, 1.0).is_some() };
        let before: Vec<Vec<bool>> = t.kinds.iter().map(|k| t.spots.iter().map(|p| fits(k, p) || p.kind == k.id).collect()).collect();
        let raw: usize = t.kinds.iter().map(|k| t.spots.iter().filter(|p| fits(k, p)).count()).sum();
        let b: usize = before.iter().flatten().filter(|x| **x).count();
        let a: usize = t.poses.iter().flatten().filter(|x| x.is_ok()).count();
        println!("NUMBERS {nk} placeable kinds x {ns} spots = {} pairs", nk * ns);
        println!("NUMBERS allowed today: {raw} by the fit alone, {b} with each kind allowed back at its own place");
        println!("NUMBERS allowed by the pose: {a}");
        let mut by: Tree<Group, usize> = Tree::new();
        let mut why: Tree<&str, usize> = Tree::new();
        for x in t.poses.iter().flatten() {
            match x {
                Ok(q) => *by.entry(q.group).or_default() += 1,
                Err(w) => *why.entry(w.key()).or_default() += 1,
            }
        }
        for g in GROUPS {
            println!("NUMBERS group {}: {}", g.key(), by.get(&g).copied().unwrap_or(0));
        }
        for (w, c) in &why {
            println!("NUMBERS closed {w}: {c}");
        }
        let per: Vec<(usize, usize)> = (0..nk).map(|i| (before[i].iter().filter(|x| **x).count(), t.poses[i].iter().filter(|x| x.is_ok()).count())).collect();
        let mut loss: Vec<usize> = (0..nk).collect();
        loss.sort_by_key(|i| std::cmp::Reverse(per[*i].0 as i64 - per[*i].1 as i64));
        for i in loss.iter().take(15) {
            println!("NUMBERS loses {} ({}): {} -> {}", t.kinds[*i].id, t.kinds[*i].name, per[*i].0, per[*i].1);
        }
        for id in ["Enemy_C_PoeBlue", "Enemy_C_PoeFire", "Enemy_C_PoeGreen", "Enemy_C_PoeMeg", "Enemy_C_PoeRed", "Enemy_C_Anubis", "Enemy_C_BigOcto", "Enemy_C_FlareDancer", "Enemy_ShellBlade"] {
            let i: Option<usize> = t.kinds.iter().position(|k| k.id == id);
            println!("NUMBERS named {id}: {:?}", i.map(|i| per[i]));
            assert!(i.is_some() && d.kind(id).is_some());
        }
        let mut order: Vec<usize> = (0..ns).collect();
        order.sort_by_key(|s| (0..nk).filter(|k| before[*k][*s]).count());
        let poor: &[usize] = &order[..ns / 10];
        let old: [Group; 4] = [Group::Original, Group::Today, Group::Own, Group::Lowered];
        let count = |pick: &dyn Fn(usize, usize) -> bool| -> (usize, usize) {
            let pairs: usize = poor.iter().map(|s| (0..nk).filter(|k| pick(*k, *s)).count()).sum();
            let kinds: usize = (0..nk).filter(|k| poor.iter().any(|s| pick(*k, *s))).count();
            (pairs, kinds)
        };
        let c0: (usize, usize) = count(&|k, s| before[k][s]);
        let c1: (usize, usize) = count(&|k, s| t.poses[k][s].is_ok());
        let c2: (usize, usize) = count(&|k, s| t.poses[k][s].as_ref().is_ok_and(|q| old.contains(&q.group)));
        println!("NUMBERS poorest tenth ({} spots): pairs/kinds before {c0:?}, after all groups {c1:?}, after Original+Today+Own+Lowered {c2:?}", poor.len());
        assert!(a > 0 && b > 0 && !poor.is_empty());
    }
}
