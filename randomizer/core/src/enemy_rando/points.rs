use std::collections::HashMap as Map;
use std::sync::OnceLock as Once;

use crate::error::{Error as E, Res};
use crate::json::{self as js, Json as J};

const POINTS: &str = include_str!(concat!(env!("OUT_DIR"), "/enemy_points.min.json"));
const POINTS_FILE: &str = "data/enemy_points.json";
const ROOF_RANGE: f64 = 30.0;
const COLUMNS: [&str; 12] = ["x", "y", "z", "drop", "head", "up", "clear", "clear_spot", "slope", "reach", "hazard", "hazard_y"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hazard {
    Lava,
    HurtFloor,
    Water,
    Pit,
}

const HAZARDS: [(&str, Hazard); 4] = [("lava", Hazard::Lava), ("hurt_floor", Hazard::HurtFloor), ("water", Hazard::Water), ("pit", Hazard::Pit)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: Option<f64>,
    pub z: f64,
    pub drop: Option<f64>,
    pub head: Option<f64>,
    pub up: Option<f64>,
    pub clear: Option<f64>,
    pub clear_spot: Option<f64>,
    pub slope: Option<f64>,
    pub reach: bool,
    pub hazard: Option<Hazard>,
    pub hazard_y: Option<f64>,
}

impl Point {
    pub fn roof(&self) -> f64 {
        let up: Option<f64> = match (self.drop, self.head) {
            (Some(d), Some(h)) if d < 0.0 => (h < ROOF_RANGE).then_some(h - d),
            _ => self.up,
        };
        up.unwrap_or(f64::INFINITY)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    pub x: f64,
    pub z: f64,
    pub room: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub map: String,
    pub spot: Point,
    pub wall: bool,
    pub front: Option<Front>,
    pub ring: Vec<Point>,
}

fn bad(w: &str, what: &str) -> E {
    E::Msg(format!("enemy points: {POINTS_FILE}: {w}: {what}"))
}

fn list<'a>(v: &'a J, w: &str, n: usize) -> Res<&'a [J]> {
    v.as_arr().filter(|a| a.len() == n).ok_or_else(|| bad(w, &format!("not an array of {n} values")))
}

fn num(v: &J, w: &str) -> Res<Option<f64>> {
    match v {
        J::Null => Ok(None),
        v => v.as_f64().map(Some).ok_or_else(|| bad(w, "a value is not a number or null")),
    }
}

fn hazard(v: &J, w: &str) -> Res<Option<Hazard>> {
    match v {
        J::Null => Ok(None),
        v => HAZARDS.iter().find(|(n, _)| v.as_str() == Some(*n)).map(|(_, h)| Some(*h)).ok_or_else(|| bad(w, "an unknown hazard")),
    }
}

fn point(v: &J, w: &str) -> Res<Point> {
    let a: &[J] = list(v, w, COLUMNS.len())?;
    let (Some(x), Some(z)) = (num(&a[0], w)?, num(&a[2], w)?) else {
        return Err(bad(w, "a point has no x or no z"));
    };
    Ok(Point {
        x,
        y: num(&a[1], w)?,
        z,
        drop: num(&a[3], w)?,
        head: num(&a[4], w)?,
        up: num(&a[5], w)?,
        clear: num(&a[6], w)?,
        clear_spot: num(&a[7], w)?,
        slope: num(&a[8], w)?,
        reach: a[9].as_bool().ok_or_else(|| bad(w, "reach is not true or false"))?,
        hazard: hazard(&a[10], w)?,
        hazard_y: num(&a[11], w)?,
    })
}

fn front(v: &J, w: &str) -> Res<Front> {
    let a: &[J] = list(v, w, 5)?;
    let (Some(x), Some(z)) = (num(&a[0], w)?, num(&a[1], w)?) else {
        return Err(bad(w, "front has no x or no z"));
    };
    let room: Point = Point { x, y: None, z, drop: num(&a[2], w)?, head: num(&a[3], w)?, up: num(&a[4], w)?, clear: None, clear_spot: None, slope: None, reach: false, hazard: None, hazard_y: None };
    Ok(Front { x, z, room })
}

fn parse(text: &str) -> Res<Map<String, Row>> {
    let j: J = js::parse(text).map_err(|e| E::Msg(format!("enemy points: {POINTS_FILE}: {e}")))?;
    let cols: Option<Vec<&str>> = j.get("header").and_then(|h| h.get("columns")).and_then(J::as_arr).and_then(|a| a.iter().map(J::as_str).collect());
    if cols.as_deref() != Some(&COLUMNS[..]) {
        return Err(bad("header", &format!("columns are not {COLUMNS:?}")));
    }
    let rows: &[(String, J)] = j.get("rows").and_then(J::as_obj).ok_or_else(|| bad("rows", "is not an object"))?;
    let mut out: Map<String, Row> = Map::with_capacity(rows.len());
    for (id, r) in rows {
        let map: String = r.get("map").and_then(J::as_str).filter(|m| !m.is_empty()).ok_or_else(|| bad(id, "map is missing or empty"))?.to_string();
        let spot: Point = point(r.get("spot").ok_or_else(|| bad(id, "spot is missing"))?, id)?;
        let wall: Option<&J> = r.get("front");
        let front: Option<Front> = wall.filter(|v| **v != J::Null).map(|v| front(v, id)).transpose()?;
        let ring: Vec<Point> = r.get("ring").and_then(J::as_arr).ok_or_else(|| bad(id, "ring is missing"))?.iter().map(|q| point(q, id)).collect::<Res<Vec<Point>>>()?;
        out.insert(id.clone(), Row { map, spot, wall: wall.is_some(), front, ring });
    }
    Ok(out)
}

pub fn points() -> Res<&'static Map<String, Row>> {
    static P: Once<Result<Map<String, Row>, String>> = Once::new();
    P.get_or_init(|| parse(POINTS).map_err(|e| e.to_string())).as_ref().map_err(|e| E::Msg(e.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data::data;
    use std::collections::BTreeSet as Set;

    #[test]
    fn every_swappable_placement_has_a_row_and_no_row_is_without_one() {
        let want: Set<&String> = data().unwrap().placements.iter().filter(|x| x.can_be_swapped).map(|x| &x.id).collect();
        let have: Set<&String> = points().unwrap().keys().collect();
        let (missing, extra): (Vec<&&String>, Vec<&&String>) = (want.difference(&have).collect(), have.difference(&want).collect());
        assert!(
            missing.is_empty() && extra.is_empty(),
            "{POINTS_FILE} needs one row per placement with can_be_swapped true, with its points measured (CONTRIBUTING.md, Enemy data): no row for {missing:?}; a row and no swappable placement for {extra:?}"
        );
        println!("ROWS {} swappable placements, {} rows", want.len(), have.len());
    }

    #[test]
    fn the_embedded_copy_is_the_file_without_whitespace() {
        let file: &str = include_str!("../../../../data/enemy_points.json");
        assert!(js::parse(POINTS).unwrap() == js::parse(file).unwrap());
        assert!(!POINTS.contains('\n'));
        println!("EMBED points: file {} bytes, embedded {} bytes", file.len(), POINTS.len());
    }

    #[test]
    fn a_floor_is_measured_with_all_its_values_or_not_at_all() {
        let rows: &Map<String, Row> = points().unwrap();
        let mut ring: usize = 0;
        for (id, r) in rows {
            let s: &Point = &r.spot;
            for v in [s.drop, s.head, s.clear, s.slope] {
                assert_eq!(v.is_some(), s.y.is_some(), "{id}: {s:?}");
            }
            assert!(s.y.is_some() || (!s.reach && r.ring.is_empty()), "{id}: no floor, and reach or ring points");
            if let Some(f) = &r.front {
                assert_eq!(f.room.drop.is_some(), f.room.head.is_some(), "{id}: {f:?}");
            }
            let mut last: f64 = 0.0;
            for q in &r.ring {
                ring += 1;
                assert!([q.y, q.drop, q.head, q.clear, q.slope].iter().all(Option::is_some), "{id}: a blank in {q:?}");
                let d: f64 = (q.x - s.x).hypot(q.z - s.z);
                assert!(d + 0.01 >= last, "{id}: ring points not nearest first");
                last = d;
            }
            for q in std::iter::once(s).chain(&r.ring) {
                assert_eq!(q.hazard.is_some(), q.hazard_y.is_some(), "{id}: {q:?}");
            }
        }
        assert!(ring > 0 && rows.values().any(|r| r.spot.y.is_none()));
    }

    #[test]
    fn the_header_counts_are_the_counts_of_the_rows() {
        let rows: &Map<String, Row> = points().unwrap();
        let h: J = js::parse(POINTS).unwrap();
        let c: &J = h.get("header").and_then(|x| x.get("counts")).unwrap();
        let n = |c: &J, k: &str| c.get(k).and_then(J::as_i64).unwrap_or(0) as usize;
        let ring: Vec<&Point> = rows.values().flat_map(|r| &r.ring).collect();
        let spots: Vec<&Point> = rows.values().map(|r| &r.spot).collect();
        assert_eq!((n(c, "rows"), n(c, "ring_points"), n(c, "points")), (rows.len(), ring.len(), rows.len() + ring.len()));
        assert_eq!(n(c, "reach_true"), ring.iter().chain(&spots).filter(|q| q.reach).count());
        assert_eq!(n(c, "spots_no_floor"), spots.iter().filter(|q| q.y.is_none()).count());
        assert_eq!(n(c, "front"), rows.values().filter(|r| r.wall).count());
        for (name, v) in HAZARDS {
            assert_eq!(n(c.get("spot_hazards").unwrap(), name), spots.iter().filter(|q| q.hazard == Some(v)).count(), "{name}");
            assert_eq!(n(c.get("ring_hazards").unwrap(), name), ring.iter().filter(|q| q.hazard == Some(v)).count(), "{name}");
        }
    }

    #[test]
    fn the_royal_family_tomb_spot_has_the_measured_room_over_it_and_drop_under_it() {
        let r: &Row = &points().unwrap()["9b68efc6a861c030"];
        assert_eq!((r.map.as_str(), r.spot.up, r.spot.drop), ("Graveyard_Child", Some(0.27), Some(2.44)));
    }

    #[test]
    fn a_malformed_file_is_refused_by_name() {
        let ok: &str = r#"{"header":{"columns":["x","y","z","drop","head","up","clear","clear_spot","slope","reach","hazard","hazard_y"]},"rows":{"a":{"map":"M","spot":[0,1,5,0,2,null,3,4,6,true,"lava",1.5],"front":[1,2,0,3,null],"ring":[[2,1,5,0,2,null,3,4,6,false,null,null]]},"b":{"map":"M","spot":[0,null,0,null,null,4,null,null,null,false,null,null],"front":null,"ring":[]},"c":{"map":"M","spot":[0,1,0,1,2,1,3,4,6,true,"pit",0],"ring":[]}}}"#;
        let r: Map<String, Row> = parse(ok).unwrap();
        let a: Point = Point { x: 0.0, y: Some(1.0), z: 5.0, drop: Some(0.0), head: Some(2.0), up: None, clear: Some(3.0), clear_spot: Some(4.0), slope: Some(6.0), reach: true, hazard: Some(Hazard::Lava), hazard_y: Some(1.5) };
        assert_eq!(r["a"].spot, a);
        assert_eq!(r["a"].ring, [Point { x: 2.0, reach: false, hazard: None, hazard_y: None, ..a }]);
        let f: &Front = r["a"].front.as_ref().unwrap();
        assert_eq!((f.x, f.z, f.room.drop, f.room.head, f.room.up), (1.0, 2.0, Some(0.0), Some(3.0), None));
        assert_eq!(["a", "b", "c"].map(|i| (r[i].wall, r[i].front.is_some())), [(true, true), (true, false), (false, false)]);
        for (from, to, why) in [
            (r#""clear_spot","#, "", "\"hazard_y\"]"),
            ("[0,1,5,0,2,null,3,4,6,true,\"lava\",1.5]", "[0,1,5]", "a: not an array of 12 values"),
            ("[0,1,5", "[0,\"a\",5", "a: a value is not a number or null"),
            ("[0,1,5", "[null,1,5", "a: a point has no x or no z"),
            ("true,\"lava\"", "1,\"lava\"", "a: reach is not true or false"),
            ("\"lava\"", "\"acid\"", "a: an unknown hazard"),
            ("[1,2,0,3,null]", "[1,2,0,3]", "a: not an array of 5 values"),
            ("[1,2,0,3,null]", "[1,null,0,3,null]", "a: front has no x or no z"),
            (r#""map":"M""#, r#""map":"""#, "a: map is missing or empty"),
            (r#""spot""#, r#""spots""#, "a: spot is missing"),
            (r#""ring""#, r#""rings""#, "a: ring is missing"),
        ] {
            let e: String = parse(&ok.replacen(from, to, 1)).unwrap_err().to_string();
            assert!(e.contains(POINTS_FILE) && e.ends_with(why), "{to}: {e}");
        }
        let e: String = parse(&ok.replacen(r#""b""#, r#""a""#, 1)).unwrap_err().to_string();
        assert!(e.contains(POINTS_FILE) && e.contains("duplicate key \"a\""), "{e}");
    }
}
