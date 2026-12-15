use std::collections::HashMap as Map;
use std::sync::OnceLock as Once;

use crate::error::{Error as E, Res};
use crate::json::{self as js, Json as J};

pub const POINTS: &str = include_str!(concat!(env!("OUT_DIR"), "/enemy_points.min.json"));
pub const POINTS_FILE: &str = "data/enemy_points.json";
const COLUMNS: [&str; 9] = ["x", "y", "z", "drop", "head", "up", "clear", "slope", "reach"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: Option<f64>,
    pub z: f64,
    pub drop: Option<f64>,
    pub head: Option<f64>,
    pub up: Option<f64>,
    pub clear: Option<f64>,
    pub slope: Option<f64>,
    pub reach: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub map: String,
    pub spot: Point,
    pub ring: Vec<Point>,
}

#[derive(Debug)]
pub struct Points {
    rows: Map<String, Row>,
}

fn bad(w: &str, what: &str) -> E {
    E::Msg(format!("enemy points: {POINTS_FILE}: {w}: {what}"))
}

fn at(a: &[J], w: &str, i: usize) -> Res<Option<f64>> {
    match &a[i] {
        J::Null => Ok(None),
        v => v.as_f64().map(Some).ok_or_else(|| bad(w, &format!("column {} is not a number or null", COLUMNS[i]))),
    }
}

fn point(v: &J, w: &str) -> Res<Point> {
    let a: &[J] = v.as_arr().filter(|a| a.len() == COLUMNS.len()).ok_or_else(|| bad(w, "a point is not an array of 9 values"))?;
    let x: f64 = at(a, w, 0)?.ok_or_else(|| bad(w, "x is null"))?;
    let z: f64 = at(a, w, 2)?.ok_or_else(|| bad(w, "z is null"))?;
    let reach: bool = a[8].as_bool().ok_or_else(|| bad(w, "reach is not true or false"))?;
    Ok(Point { x, y: at(a, w, 1)?, z, drop: at(a, w, 3)?, head: at(a, w, 4)?, up: at(a, w, 5)?, clear: at(a, w, 6)?, slope: at(a, w, 7)?, reach })
}

impl Points {
    pub fn parse(text: &str) -> Res<Points> {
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
            let ring: Vec<Point> = r.get("ring").and_then(J::as_arr).ok_or_else(|| bad(id, "ring is missing"))?.iter().map(|p| point(p, id)).collect::<Res<Vec<Point>>>()?;
            if out.insert(id.clone(), Row { map, spot, ring }).is_some() {
                return Err(bad(id, "listed twice"));
            }
        }
        Ok(Points { rows: out })
    }

    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.get(id)
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.rows.keys().map(String::as_str)
    }
}

pub fn points() -> Res<&'static Points> {
    static P: Once<Result<Points, String>> = Once::new();
    match P.get_or_init(|| Points::parse(POINTS).map_err(|e| e.to_string())) {
        Ok(p) => Ok(p),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data::{data, tests as dt};

    fn file() -> &'static str {
        include_str!("../../../../data/enemy_points.json")
    }

    fn col(p: &Point, i: usize) -> Option<f64> {
        [Some(p.x), p.y, Some(p.z), p.drop, p.head, p.up, p.clear, p.slope][i]
    }

    #[test]
    fn the_file_matches_its_schema_and_the_embedded_copy_is_the_file_without_whitespace() {
        let schema: J = js::parse(include_str!("../../../../data/schemas/enemy_points.schema.json")).unwrap();
        let doc: J = js::parse(file()).unwrap();
        let mut errs: Vec<String> = Vec::new();
        dt::validate_schema(&doc, &schema, &schema, POINTS_FILE, &mut errs);
        assert!(errs.is_empty(), "{} schema errors, first 20: {:#?}", errs.len(), &errs[..errs.len().min(20)]);
        for (id, r) in doc.get("rows").and_then(J::as_obj).unwrap() {
            for p in std::iter::once(r.get("spot").unwrap()).chain(r.get("ring").and_then(J::as_arr).unwrap().iter()) {
                let a: &[J] = p.as_arr().unwrap();
                assert!(a[8].as_bool().is_some() && (0..8).all(|i| matches!(a[i], J::Null) || a[i].as_f64().is_some()), "{id}: {p:?}");
            }
        }
        assert!(js::parse(POINTS).unwrap() == doc);
        assert!(!POINTS.contains('\n'));
        let bare: usize = file().bytes().filter(|b| *b != b'\r').count();
        assert!(POINTS.len() <= bare);
        println!("EMBED points: file {} bytes, embedded {} bytes", file().len(), POINTS.len());
    }

    #[test]
    fn every_swappable_placement_has_a_row_and_no_row_is_without_one() {
        let p: &Points = points().unwrap();
        let want: Vec<&str> = data().unwrap().placements.iter().filter(|x| x.can_be_swapped).map(|x| x.id.as_str()).collect();
        let mut have: Vec<&str> = p.ids().collect();
        have.sort();
        let mut sorted: Vec<&str> = want.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), want.len());
        let missing: Vec<&&str> = sorted.iter().filter(|i| p.row(i).is_none()).collect();
        let extra: Vec<&&str> = have.iter().filter(|i| sorted.binary_search(i).is_err()).collect();
        assert!(missing.is_empty() && extra.is_empty(), "no row: {missing:?}; row without a swappable placement: {extra:?}");
        assert_eq!(p.len(), want.len());
        println!("ROWS {} swappable placements, {} rows", want.len(), p.len());
    }

    #[test]
    fn a_blank_that_the_ground_and_air_rules_read_is_null_only_where_the_spot_has_no_floor() {
        let p: &Points = points().unwrap();
        let mut nofloor: usize = 0;
        let mut ring: usize = 0;
        for id in p.ids() {
            let r: &Row = p.row(id).unwrap();
            let floor: bool = r.spot.y.is_some();
            for (i, name) in ["y", "drop", "head", "clear", "slope"].iter().enumerate() {
                let c: usize = [1, 3, 4, 6, 7][i];
                assert_eq!(col(&r.spot, c).is_some(), floor, "{id}: spot {name} is {:?} with floor {floor}", col(&r.spot, c));
            }
            assert!(floor || !r.spot.reach, "{id}: reach without a floor");
            nofloor += usize::from(!floor);
            assert!(floor || r.ring.is_empty(), "{id}: ring points on a spot with no floor");
            let mut last: f64 = 0.0;
            for q in &r.ring {
                ring += 1;
                for c in [1, 3, 4, 6, 7] {
                    assert!(col(q, c).is_some(), "{id}: a ring point has a blank in column {c}");
                }
                let d: f64 = ((q.x - r.spot.x).powi(2) + (q.z - r.spot.z).powi(2)).sqrt();
                assert!(d + 0.01 >= last, "{id}: ring points not nearest first");
                last = d;
            }
        }
        println!("BLANKS {nofloor} spots with no floor, {ring} ring points, none blank");
        assert!(nofloor > 0 && ring > 0);
    }

    #[test]
    fn the_header_counts_are_the_counts_of_the_rows() {
        let p: &Points = points().unwrap();
        let h: J = js::parse(POINTS).unwrap();
        let c: &J = h.get("header").and_then(|x| x.get("counts")).unwrap();
        let n = |k: &str| c.get(k).and_then(J::as_i64).unwrap() as usize;
        let all: Vec<&Point> = p.ids().flat_map(|i| std::iter::once(&p.row(i).unwrap().spot).chain(p.row(i).unwrap().ring.iter())).collect();
        assert_eq!(n("rows"), p.len());
        assert_eq!(n("points"), all.len());
        assert_eq!(n("ring_points"), p.ids().map(|i| p.row(i).unwrap().ring.len()).sum::<usize>());
        assert_eq!(n("reach_true"), all.iter().filter(|q| q.reach).count());
        assert_eq!(n("reach_false"), all.iter().filter(|q| !q.reach).count());
        assert_eq!(n("spots_no_floor"), p.ids().filter(|i| p.row(i).unwrap().spot.y.is_none()).count());
        let none: usize = p.ids().filter(|i| !p.row(i).unwrap().spot.reach && !p.row(i).unwrap().ring.iter().any(|q| q.reach)).count();
        assert_eq!(n("rows_no_reachable_point"), none);
    }

    #[test]
    fn the_royal_family_tomb_spot_has_the_measured_room_over_it_and_drop_under_it() {
        let r: &Row = points().unwrap().row("9b68efc6a861c030").unwrap();
        assert_eq!(r.map, "Graveyard_Child");
        assert_eq!(r.spot.up, Some(0.27));
        assert_eq!(r.spot.drop, Some(2.44));
        assert!(!r.spot.reach);
    }

    #[test]
    fn a_malformed_file_is_refused_by_name() {
        let ok: &str = r#"{"header":{"columns":["x","y","z","drop","head","up","clear","slope","reach"]},"rows":{"a":{"map":"M","spot":[0,1,0,0,2,null,1,0,true],"ring":[]}}}"#;
        let r: Row = Points::parse(ok).unwrap().row("a").unwrap().clone();
        assert_eq!((r.spot.up, r.spot.reach, r.spot.y), (None, true, Some(1.0)));
        for (from, to) in [(r#""reach""#, r#""reached""#), ("true", "1"), ("[0,1,0,0,2,null,1,0,true]", "[0,1,0]"), (r#""map":"M""#, r#""map":"""#), ("[0,1,0,0,2,null", "[0,\"a\",0,0,2,null")] {
            let e: String = Points::parse(&ok.replacen(from, to, 1)).unwrap_err().to_string();
            assert!(e.contains(POINTS_FILE), "{from}: {e}");
        }
    }
}
