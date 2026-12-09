use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::attach::Put;
use crate::land::Land;
use crate::library::Library;
use crate::place::{self, Click};

pub const REACH: f32 = 2.0;
const TURN: f64 = 360.0;
const DEGREES: f64 = 6.5;

pub struct Plan {
    pub from: String,
    pub to: String,
    pub base: String,
    pub age: &'static str,
    pub kind: String,
    pub at: [f64; 3],
    pub rot: f64,
    pub scale: Json,
}

pub fn other_variant(v: &str) -> Option<String> {
    if let Some(i) = v.find("_Child") {
        Some(format!("{}_Adult{}", &v[..i], &v[i + 6..]))
    } else {
        v.find("_Adult").map(|i| format!("{}_Child{}", &v[..i], &v[i + 6..]))
    }
}

pub fn radians(origin: &str, rot: f64) -> f64 {
    let r: f64 = if origin == "vanilla" || rot.abs() > DEGREES { (rot % TURN).to_radians() } else { rot };
    let mut v: f64 = r % (2.0 * std::f64::consts::PI);
    if v > std::f64::consts::PI {
        v -= 2.0 * std::f64::consts::PI;
    }
    if v <= -std::f64::consts::PI {
        v += 2.0 * std::f64::consts::PI;
    }
    (v * 1000.0).round() / 1000.0
}

pub fn plan(rows: &[Json], j: &Json) -> Hr<Plan> {
    let from: &str = body::text(j, "map")?;
    let id: &str = body::text(j, "id")?;
    let to: String = other_variant(from).ok_or_else(|| Fail::new(404, &format!("{from} has no other age: it is one map for both ages")))?;
    let r: &Json = rows.iter().find(|r| r.get("id").and_then(Json::as_str) == Some(id)).ok_or_else(|| Fail::new(404, &format!("no placement has id {id}")))?;
    let base: &str = place::base_of(from);
    let age: &str = place::age_of(&to);
    let own: &str = r.get("age").and_then(Json::as_str).unwrap_or("both");
    if r.get("map").and_then(Json::as_str) != Some(base) {
        return Err(Fail::bad(&format!("placement {id} is not on {base}")));
    }
    if own == "both" {
        return Err(Fail::new(409, "this enemy is already there in both ages"));
    }
    if own != place::age_of(from) {
        return Err(Fail::new(409, &format!("this enemy belongs to the {own} map, not to {from}")));
    }
    let list: &[Json] = r.get("pos").and_then(Json::as_arr).filter(|l| l.len() == 3).ok_or_else(|| Fail::bad("the placement has no position"))?;
    let mut at: [f64; 3] = [0.0; 3];
    for (i, v) in list.iter().enumerate() {
        at[i] = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| Fail::bad("the placement has no position"))?;
    }
    let origin: &str = r.get("origin").and_then(Json::as_str).unwrap_or("");
    Ok(Plan {
        from: from.to_string(),
        to,
        base: base.to_string(),
        age,
        kind: body::text(r, "kind")?.to_string(),
        at,
        rot: radians(origin, r.get("rot_y").and_then(Json::as_f64).unwrap_or(0.0)),
        scale: r.get("scale").cloned().unwrap_or(Json::Null),
    })
}

pub fn snap(lib: &mut Library, to: &str, at: [f64; 3]) -> Res<Option<f64>> {
    let land: Land = Land::of(lib, to)?;
    Ok(land.nav.as_ref().and_then(|n| n.floor_near(at[0] as f32, at[1] as f32, at[2] as f32, REACH, REACH)).map(|f| f.0 as f64))
}

pub fn no_variant(p: &Plan) -> Fail {
    Fail::new(404, &format!("{} has no {} variant", p.base, p.age))
}

pub fn no_ground(p: &Plan) -> Fail {
    Fail::new(409, &format!("no ground there: {} has no floor within {REACH} units of this spot", p.to))
}

pub fn finish(p: &Plan, at: [f64; 3], spot: Json, room: Option<i32>) -> Json {
    let c: Click = Click { variant: p.to.clone(), kind: p.kind.clone(), at, normal: None };
    let mut rec: Json = place::record(&c, &Put { at, rot_y: p.rot }, &p.base, p.age, spot, room);
    rec.put("rot_y", Json::Num(p.rot));
    rec.put("scale", p.scale.clone());
    Json::obj().with("record", rec).with("map", p.to.as_str().into()).with("from", p.from.as_str().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Json> {
        let t: &str = r#"[{"id":"a","map":"KokiriForest","age":"child","kind":"Enemy_Keese","origin":"vanilla","pos":[1,2,3],"rot_y":90.0,"scale":null},
        {"id":"b","map":"KokiriForest","age":"both","kind":"Enemy_Keese","origin":"hand","pos":[1,2,3],"rot_y":1.0},
        {"id":"c","map":"KokiriForest","age":"adult","kind":"Enemy_Keese","origin":"hand","pos":[1,2,3],"rot_y":-1.5}]"#;
        ootrr_core::json::parse(t).unwrap().as_arr().unwrap().to_vec()
    }

    fn ask(map: &str, id: &str) -> Hr<Plan> {
        plan(&rows(), &ootrr_core::json::parse(&format!(r#"{{"map":"{map}","id":"{id}"}}"#)).unwrap())
    }

    #[test]
    fn the_other_age_swaps_the_suffix_and_keeps_the_rest() {
        assert_eq!(other_variant("KokiriForest_Child").as_deref(), Some("KokiriForest_Adult"));
        assert_eq!(other_variant("HyruleField_Adult_Alternative").as_deref(), Some("HyruleField_Child_Alternative"));
        assert_eq!(other_variant("DodongoCavern"), None);
    }

    #[test]
    fn a_vanilla_facing_in_degrees_becomes_radians_and_a_hand_one_stays() {
        assert_eq!(radians("vanilla", 90.0), 1.571);
        assert_eq!(radians("vanilla", 270.0), -1.571);
        assert_eq!(radians("special", 340.0), -0.349);
        assert_eq!(radians("hand", 1.234), 1.234);
        assert_eq!(radians("generated", -3.0), -3.0);
    }

    #[test]
    fn a_copy_is_planned_for_the_other_age_with_the_same_spot_kind_and_facing() {
        let p: Plan = ask("KokiriForest_Child", "a").unwrap();
        assert_eq!((p.to.as_str(), p.base.as_str(), p.age, p.kind.as_str(), p.at, p.rot), ("KokiriForest_Adult", "KokiriForest", "adult", "Enemy_Keese", [1.0, 2.0, 3.0], 1.571));
        let q: Plan = ask("KokiriForest_Adult", "c").unwrap();
        assert_eq!((q.to.as_str(), q.age, q.rot), ("KokiriForest_Child", "child", -1.5));
    }

    #[test]
    fn the_refusals_say_why() {
        assert_eq!(ask("DodongoCavern", "a").err().map(|f| f.status), Some(404));
        assert_eq!(ask("KokiriForest_Child", "zz").err().map(|f| f.status), Some(404));
        assert_eq!(ask("KokiriForest_Child", "b").err().map(|f| f.status), Some(409));
        assert_eq!(ask("KokiriForest_Adult", "a").err().map(|f| f.status), Some(409));
        assert_eq!(ask("Market_Child", "a").err().map(|f| f.status), Some(400));
    }
}
