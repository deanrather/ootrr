use crate::difficulty::ground::Ground;
use crate::enemy_rando::data::{Anchor, Kind, Space, ANCHORS, OFFERS_FROM};
use crate::json::Json as J;

const SURE: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub clear: f64,
    pub drop: f64,
    pub over: Option<f64>,
}

pub fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

pub fn around(at: [f32; 3], g: Option<&Ground>) -> Around {
    Around {
        clear: g.map_or(1.5, |m| f64::from(m.clear(at))).max(0.25),
        drop: g.and_then(|m| m.floor_near(at[0], at[1], at[2], 0.5, 30.0)).map_or(0.0, |(y, _)| f64::from((at[1] - y).max(0.0))),
        over: g.and_then(|m| m.floors(at[0], at[2]).into_iter().filter(|(y, _)| *y > at[1] + 0.5).map(|(y, _)| f64::from(y - at[1])).reduce(f64::min)),
    }
}

pub fn row(anchors: &[Anchor], a: &Around, head: Option<f64>) -> J {
    let offer = |x: &Anchor| -> J {
        let name: &str = ANCHORS.iter().find(|n| n.1 == *x).map_or("floor", |n| n.0);
        J::obj().with("anchor", J::Str(name.to_string())).with("clear_radius", J::Num(r3(a.clear))).with("headroom", head.map_or(J::Null, |h| J::Num(r3(h))))
    };
    J::obj()
        .with("offers", J::Arr(anchors.iter().map(offer).collect()))
        .with("floor_drop", J::Num(r3(a.drop)))
        .with("water_depth", J::Null)
        .with("nearest_open", J::Null)
        .with("has_voids", J::Bool(false))
        .with("offers_from", J::Str(OFFERS_FROM[2].to_string()))
        .with("water_near", J::Bool(false))
}

pub fn spot_for(k: &Kind, a: &Around, roof: Option<f64>) -> Option<J> {
    let n: Space = k.room().unwrap_or(Space { clear_radius: None, headroom: None });
    let need: f64 = n.headroom.unwrap_or(0.0);
    if k.climbs() && roof.is_none() {
        return None;
    }
    let head: f64 = roof.filter(|_| !k.hangs()).unwrap_or(need).min(a.over.unwrap_or(f64::INFINITY));
    if n.clear_radius.is_some_and(|r| a.clear + SURE < r) || head + SURE < need {
        return None;
    }
    Some(row(if k.anchors.is_empty() { &[Anchor::Floor] } else { &k.anchors }, a, Some(head)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data::data;

    fn head(s: &J) -> Option<f64> {
        s.get("offers").and_then(J::as_arr).and_then(|o| o[0].get("headroom")).and_then(J::as_f64)
    }

    #[test]
    fn bug_a_place_with_no_measured_ceiling_offers_twelve_metres() {
        let open: Around = around([0.0; 3], None);
        let kind = |id: &str| -> &Kind { data().unwrap().kind(id).unwrap() };
        for id in ["Enemy_Peahat_AircraftCarrier", "Enemy_Stalfos"] {
            assert_eq!(spot_for(kind(id), &open, None), None, "{id}");
        }
        assert_eq!(head(&spot_for(kind("Enemy_Keese"), &open, None).unwrap()), Some(3.95));
        assert_eq!(spot_for(kind("Enemy_Stalfos"), &open, Some(4.1)), None);
        assert_eq!(head(&spot_for(kind("Enemy_Stalfos"), &open, Some(4.2)).unwrap()), Some(4.2));
        let under: Around = Around { over: Some(3.0), ..open };
        assert_eq!(spot_for(kind("Enemy_Stalfos"), &under, Some(9.0)), None);
        assert_eq!(head(&spot_for(kind("Enemy_Skulltula"), &open, Some(0.4)).unwrap()), Some(3.1));
    }
}
