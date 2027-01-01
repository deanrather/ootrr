use ootrr_core::difficulty::ground::Ground;
use ootrr_core::enemy_rando::data::{Anchor, Kind};
use ootrr_core::enemy_rando::point_spot::{self as ps, Around};
use ootrr_core::json::Json as J;

use crate::mat::V3;
use crate::solid::Solid;
use crate::sound;

fn is_underwater_only(sp: Option<&J>) -> bool {
    let Some(offers) = sp.and_then(|s| s.get("offers")).and_then(J::as_arr) else {
        return false;
    };
    let mut has_uw: bool = false;
    for o in offers {
        match o.get("anchor").and_then(J::as_str) {
            Some("underwater") => has_uw = true,
            Some("floor" | "air" | "wall" | "ceiling") => return false,
            _ => {}
        }
    }
    has_uw
}

fn roof_over(s: &Solid, at: [f32; 3], drop: f64) -> Option<f64> {
    let [x, y, z]: V3 = at.map(f64::from);
    if s.gap(x, z, 0.0).is_some() {
        return None;
    }
    let low: f64 = sound::head_of(s, [x, y - drop, z]);
    Some(if low < drop.min(sound::ROOF) { 0.0 } else { sound::head_of(s, [x, y, z]) })
}

pub fn alt_spot_for(at: [f32; 3], g: Option<&Ground>, s: &Solid, parent_spot: Option<&J>) -> J {
    let a: Around = ps::around(at, g);
    let head: Option<f64> = roof_over(s, at, a.drop).map(|h| h.min(a.over.unwrap_or(h)));
    if !is_underwater_only(parent_spot) {
        return ps::row(&[Anchor::Floor, Anchor::Air], &a, head);
    }
    let of = |key: &str| -> Option<&J> { parent_spot.and_then(|p| p.get(key)) };
    ps::row(&[Anchor::Underwater], &a, head)
        .with("water_depth", of("water_depth").cloned().unwrap_or(J::Null))
        .with("has_voids", J::Bool(of("has_voids").and_then(J::as_bool).unwrap_or(false)))
        .with("water_near", J::Bool(of("water_near").and_then(J::as_bool).unwrap_or(true)))
}

pub fn spot_for(k: &Kind, at: [f32; 3], g: Option<&Ground>, s: &Solid) -> Option<J> {
    let a: Around = ps::around(at, g);
    ps::spot_for(k, &a, roof_over(s, at, a.drop))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::YES;
    use crate::rules::made::{floor, roof};
    use ootrr_core::enemy_rando::data::data;

    fn hall(top: f32) -> Solid {
        let mut s: Solid = Solid::default();
        floor(&mut s, 10.0, 0.0, YES);
        roof(&mut s, 10.0, top);
        s
    }

    fn heads(s: &J) -> Vec<Option<f64>> {
        s.get("offers").and_then(J::as_arr).unwrap().iter().map(|o| o.get("headroom").and_then(J::as_f64)).collect()
    }

    #[test]
    fn a_spot_without_a_walk_mesh_is_the_standard_one_and_names_the_kinds_anchors() {
        let k: &Kind = data().unwrap().kind("Enemy_Keese").unwrap();
        let s: J = spot_for(k, [0.0, 0.0, 0.0], None, &Solid::default()).unwrap();
        assert_eq!(s.get("offers_from").and_then(J::as_str), Some("point"));
        let offers: &[J] = s.get("offers").and_then(J::as_arr).unwrap();
        assert_eq!(offers.len(), k.anchors.len().max(1));
        assert_eq!(offers[0].get("clear_radius").and_then(J::as_f64), Some(1.5));
        assert_eq!(heads(&s), [Some(12.0)]);
        assert_eq!(s.get("floor_drop").and_then(J::as_f64), Some(0.0));
    }

    #[test]
    fn bug_an_enemy_placed_by_hand_stands_under_a_ceiling_too_low_for_it() {
        let k: &Kind = data().unwrap().kind("Enemy_Peahat_AircraftCarrier").unwrap();
        assert_eq!(spot_for(k, [0.0; 3], None, &hall(6.0)), None);
        assert!(spot_for(k, [0.0; 3], None, &hall(12.5)).is_some());
        assert_eq!(heads(&alt_spot_for([0.0; 3], None, &hall(6.0), None)), [Some(6.0); 2]);
        assert_eq!(roof_over(&hall(2.5), [0.0, 3.0, 0.0], 3.0), Some(0.0));
        assert_eq!(roof_over(&hall(6.0), [0.0, 3.0, 0.0], 3.0), Some(3.0));
        let mut lost: Solid = Solid::default();
        lost.lost.push(None);
        assert_eq!(spot_for(k, [0.0; 3], None, &lost), None);
        assert_eq!(heads(&alt_spot_for([0.0; 3], None, &lost, None)), [None; 2]);
    }

    #[test]
    fn an_alt_spot_offers_floor_and_air_and_underwater_parent_inherits_underwater() {
        let open: Solid = Solid::default();
        let s: J = alt_spot_for([0.0, 0.0, 0.0], None, &open, None);
        assert_eq!(s.get("offers_from").and_then(J::as_str), Some("point"));
        let offers: &[J] = s.get("offers").and_then(J::as_arr).unwrap();
        assert_eq!(offers.len(), 2);
        assert_eq!(offers[0].get("anchor").and_then(J::as_str), Some("floor"));
        assert_eq!(offers[1].get("anchor").and_then(J::as_str), Some("air"));

        let uw_parent: J = J::obj()
            .with("offers", J::Arr(vec![J::obj().with("anchor", J::Str("underwater".to_string()))]))
            .with("water_near", J::Bool(true));
        let uw: J = alt_spot_for([0.0, 0.0, 0.0], None, &open, Some(&uw_parent));
        let uw_offers: &[J] = uw.get("offers").and_then(J::as_arr).unwrap();
        assert_eq!(uw_offers.len(), 1);
        assert_eq!(uw_offers[0].get("anchor").and_then(J::as_str), Some("underwater"));
        assert_eq!(uw.get("water_near").and_then(J::as_bool), Some(true));
    }
}
