use std::collections::HashMap as Map;
use std::sync::OnceLock as Once;

use crate::json::{self as jn, Json as J};

const TEXT: &str = include_str!("../../../../../data/enemy_fight_stats.json");

struct Data {
    stats: Map<String, String>,
    classes: Map<String, (String, String)>,
    verbs: Map<u32, (String, String)>,
}

fn data() -> &'static Data {
    static CACHE: Once<Data> = Once::new();
    CACHE.get_or_init(|| {
        let mut stats: Map<String, String> = Map::new();
        let mut classes: Map<String, (String, String)> = Map::new();
        let mut verbs: Map<u32, (String, String)> = Map::new();
        let Ok(root) = jn::parse(TEXT) else {
            return Data { stats, classes, verbs };
        };
        if let Some(J::Obj(entries)) = root.get("stats") {
            for (k, v) in entries {
                if let Some(s) = v.as_str() {
                    stats.insert(k.clone(), s.to_string());
                }
            }
        }
        if let Some(J::Obj(entries)) = root.get("classes") {
            for (k, v) in entries {
                if let Some(arr) = v.as_arr()
                    && let (Some(t), Some(s)) = (arr.first().and_then(J::as_str), arr.get(1).and_then(J::as_str))
                {
                    classes.insert(k.clone(), (t.to_string(), s.to_string()));
                }
            }
        }
        if let Some(J::Obj(entries)) = root.get("verbs") {
            for (k, v) in entries {
                if let Ok(id) = k.parse::<u32>()
                    && let Some(arr) = v.as_arr()
                    && let (Some(t), Some(s)) = (arr.first().and_then(J::as_str), arr.get(1).and_then(J::as_str))
                {
                    verbs.insert(id, (t.to_string(), s.to_string()));
                }
            }
        }
        Data { stats, classes, verbs }
    })
}

pub fn bgyml(file: &str, path: &str) -> Option<&'static str> {
    let key: String = format!("bgyml:{file}/{path}");
    data().stats.get(&key).map(String::as_str)
}

pub fn ainb(class: &str, key: &str) -> Option<&'static str> {
    let full: String = format!("ainb:{class}/{key}");
    data().stats.get(&full).map(String::as_str)
}

pub fn class_display(class: &str) -> Option<(&'static str, &'static str)> {
    data().classes.get(class).map(|(t, s)| (t.as_str(), s.as_str()))
}

pub fn verb_display(verb: u32) -> Option<(&'static str, &'static str)> {
    data().verbs.get(&verb).map(|(t, s)| (t.as_str(), s.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_embedded_fight_stats_parse_complete() {
        let d: &Data = data();
        assert_eq!(d.stats.len(), 709);
        assert_eq!(d.classes.len(), 100);
        assert_eq!(d.verbs.len(), 282);
        for id in 0..=281u32 {
            assert!(verb_display(id).is_some(), "missing verb {id}");
        }
        let (v72, _): (&str, &str) = verb_display(72).unwrap();
        let (v73, _): (&str, &str) = verb_display(73).unwrap();
        assert_ne!(v72, "Look around");
        assert_eq!(v73, "Search");
        assert!(class_display("ActorCommon.SetActionByActionVerbContainerSelectorCommon.module").is_some());
    }
}
