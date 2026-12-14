use std::sync::OnceLock as Once;

use crate::json::{self as js, Json};

const SCORES: &str = include_str!("../../../../data/setting_scores.json");

fn table() -> &'static Json {
    static T: Once<Json> = Once::new();
    T.get_or_init(|| js::parse(SCORES).unwrap_or_else(|_| Json::obj()))
}

pub fn of(id: &str) -> Option<&'static Json> {
    table().get(id)
}

#[cfg(test)]
mod tests {
    use super::super::model::{Kind, Setting};
    use super::super::schema;
    use super::*;

    fn check_delta(id: &str, d: &Json, extra: &[&str]) {
        let rows: &[(String, Json)] = d.as_obj().unwrap();
        assert!(rows.iter().any(|(k, _)| k == "randomness" || k == "difficulty") || !extra.is_empty(), "{id} has an empty score");
        for (k, v) in rows {
            assert!(k == "randomness" || k == "difficulty" || extra.contains(&k.as_str()), "{id}: {k}");
            assert!(v.as_i64().is_some(), "{id}: {k}");
        }
    }

    #[test]
    fn every_score_names_a_real_setting_and_option() {
        let rows: Vec<(String, Json)> = js::parse(SCORES).unwrap().as_obj().unwrap().to_vec();
        assert!(!rows.is_empty());
        for (id, v) in &rows {
            let s: &Setting = schema().get(id).unwrap_or_else(|| panic!("{id} is not a setting"));
            match s.kind {
                Kind::Number => {
                    let at: Vec<i64> = v.as_arr().unwrap().iter().map(|p| p.get("at").and_then(Json::as_i64).unwrap()).collect();
                    assert!(at.windows(2).all(|w| w[0] < w[1]), "{id}: {at:?}");
                    v.as_arr().unwrap().iter().for_each(|p| check_delta(id, p, &["at"]));
                }
                Kind::Multi | Kind::List => {
                    assert_eq!(v.as_obj().unwrap().len(), 1, "{id}");
                    check_delta(id, v.get("each").unwrap(), &[]);
                }
                Kind::Toggle | Kind::Choice => {
                    for (k, d) in v.as_obj().unwrap() {
                        let known: bool = if s.kind == Kind::Toggle { k == "true" || k == "false" } else { s.choices.iter().any(|c| c.id == *k) };
                        assert!(known, "{id} has no option {k}");
                        check_delta(id, d, &[]);
                    }
                }
            }
        }
    }
}
