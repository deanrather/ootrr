use std::fs;
use std::path::Path as P;

use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;

const KEEP: [&str; 10] = ["id", "hash", "origin", "gate", "kind", "pos", "rot_y", "age", "room", "scope"];

pub fn placements(modkit: Option<&P>, map: &str) -> Res<Json> {
    let mk: &P = modkit.ok_or(Error::Format("the viewer was not started with --modkit, so it has no enemy placements"))?;
    let text: String = fs::read_to_string(mk.join("data").join("enemy_placements.json"))?;
    let all: Json = ootrr_core::json::parse(&text)?;
    let rows: &[Json] = all.as_arr().ok_or(Error::Format("enemy_placements.json is not a list"))?;
    let mut out: Vec<Json> = Vec::new();
    for r in rows {
        if r.get("map").and_then(Json::as_str) != Some(map) {
            continue;
        }
        let mut o: Json = Json::obj();
        for k in KEEP {
            if let Some(v) = r.get(k) {
                o.put(k, v.clone());
            }
        }
        out.push(o);
    }
    Ok(Json::obj().with("map", map.into()).with("rows", Json::Arr(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_asked_map_comes_back_with_the_fields_the_page_reads() {
        let d: std::path::PathBuf = std::env::temp_dir().join(format!("em02_{}", std::process::id()));
        fs::create_dir_all(d.join("data")).unwrap();
        fs::write(
            d.join("data").join("enemy_placements.json"),
            r#"[{"id":"a","map":"M1","origin":"hand","gate":"extra/gate_01","pos":[1,2,3],"spot":{"x":1}},{"id":"b","map":"M2","origin":"vanilla","pos":[0,0,0]}]"#,
        )
        .unwrap();
        let j: Json = placements(Some(&d), "M1").unwrap();
        let rows: &[Json] = j.get("rows").and_then(Json::as_arr).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get("origin").and_then(Json::as_str), Some("hand"));
        assert!(rows[0].get("spot").is_none());
        assert!(rows[0].get("map").is_none());
        assert_eq!(placements(Some(&d), "M3").unwrap().get("rows").and_then(Json::as_arr).map(<[Json]>::len), Some(0));
        assert!(placements(None, "M1").is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
