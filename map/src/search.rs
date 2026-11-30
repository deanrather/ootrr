use std::collections::{BTreeMap as BM, BTreeSet as BS};

use ootrr_core::byml::Node;
use ootrr_core::error::Res;
use ootrr_core::json::{Json, parse};
use ootrr_core::slice::data::VANILLA_JSON;

use crate::diff::KINDS;
use crate::library::Library;
use crate::names::{Entry, Names, TREE};

const KEPT: usize = 400;

fn label(e: &Entry, n: &Names) -> String {
    let l: &str = e.label(&n.logic);
    if l.is_empty() { e.name.clone() } else { l.to_string() }
}

fn map_of(rel: &str) -> &str {
    let f: &str = rel.rsplit('/').next().unwrap_or(rel).split('.').next().unwrap_or("");
    f.strip_suffix("_Static").or_else(|| f.strip_suffix("_Dynamic")).unwrap_or(f)
}

fn given() -> BM<String, String> {
    let j: Json = parse(VANILLA_JSON).unwrap_or(Json::Null);
    let Some(Json::Obj(o)) = j.get("locations") else {
        return BM::new();
    };
    o.iter().filter_map(|(k, v)| Some((k.to_string(), v.as_str()?.to_string()))).collect()
}

pub fn all(n: &Names) -> Json {
    let mut found: BM<String, (BS<String>, BS<String>, BS<String>, BS<String>)> = BM::new();
    for e in n.entries.iter().filter(|e| !e.unmatched) {
        let f: &mut (BS<String>, BS<String>, BS<String>, BS<String>) = found.entry(label(e, n)).or_default();
        f.0.extend(e.hashes.iter().cloned());
        f.1.extend(e.files.iter().map(|r| map_of(r).to_string()).chain((!e.map.is_empty()).then(|| e.map.clone())));
        f.2.extend([e.name.clone(), e.vanilla.clone()].into_iter().filter(|s| !s.is_empty()));
        f.3.insert(e.kind.clone());
    }
    for l in n.logic.names() {
        found.entry(l.clone()).or_default();
    }
    for (k, v) in given() {
        if let Some(f) = found.get_mut(&k) {
            f.2.insert(v);
        }
    }
    let rows: Vec<Json> = found
        .iter()
        .map(|(k, (hashes, maps, more, kinds))| {
            Json::obj()
                .with("n", k.as_str().into())
                .with("area", n.logic.area(k).unwrap_or("").into())
                .with("h", Json::strs(hashes.iter().map(String::as_str)))
                .with("maps", Json::strs(maps.iter().map(String::as_str)))
                .with("more", Json::strs(more.iter().map(String::as_str)))
                .with("k", Json::strs(kinds.iter().map(String::as_str)))
        })
        .collect();
    Json::obj().with("checks", Json::Arr(rows))
}

pub fn card(n: &Names, name: &str) -> Json {
    let rows: Vec<Json> = n.entries.iter().enumerate().filter(|(_, e)| label(e, n) == name).map(|(i, e)| e.json(i, &n.logic)).collect();
    Json::obj().with("n", name.into()).with("src", Json::Arr(rows)).with("l", Json::Arr(n.logic.paths(name)))
}

fn cut(v: Vec<Json>) -> Json {
    let total: usize = v.len();
    Json::obj().with("total", Json::Int(total as i64)).with("rows", Json::Arr(v.into_iter().take(KEPT).collect()))
}

pub fn mismatch(lib: &mut Library, n: &Names) -> Res<Json> {
    let mut placed: BM<String, (String, String)> = BM::new();
    let mut keepers: BS<String> = BS::new();
    let mut unread: Vec<String> = Vec::new();
    for d in lib.defs.clone().iter().filter(|d| !d.variant) {
        for k in KINDS {
            let doc: Node = match lib.fs.view(&d.banc_rel(k)) {
                Ok(v) => v,
                Err(e) => {
                    unread.push(format!("{}: {e}", d.banc_rel(k)));
                    continue;
                }
            };
            for a in doc.get("Actors").and_then(Node::as_arr).unwrap_or(&[]) {
                let name: &str = a.get("Gyaml").and_then(Node::as_str).unwrap_or("");
                keepers.insert(name.to_string());
                if let Some(Node::U64(h)) = a.get("Hash") {
                    placed.entry(h.to_string()).or_insert_with(|| (d.base.clone(), name.to_string()));
                }
            }
        }
    }
    let row = |e: &Entry| Json::obj().with("n", label(e, n).into()).with("f", e.file.into()).with("k", e.kind.as_str().into()).with("h", Json::strs(e.hashes.iter().take(3).map(String::as_str)));
    let real: Vec<&Entry> = n.entries.iter().filter(|e| !e.unmatched).collect();
    let mut seen: BS<String> = BS::new();
    let no_logic: Vec<Json> = real.iter().filter(|e| e.file != "tracker_targets.json" && e.known(&n.logic).is_none() && e.kind != "shop" && seen.insert(label(e, n))).map(|e| row(e)).collect();
    let no_actor: Vec<Json> = real.iter().filter(|e| !e.hashes.iter().any(|h| placed.contains_key(h)) && !e.keepers.iter().any(|k| keepers.contains(k))).map(|e| row(e)).collect();
    let kinds: BS<&str> = real.iter().flat_map(|e| &e.hashes).filter_map(|h| placed.get(h)).map(|p| p.1.as_str()).filter(|a| a.starts_with("Obj_") && !a.starts_with(TREE)).collect();
    let no_check: Vec<Json> = placed
        .iter()
        .filter(|(h, p)| kinds.contains(p.1.as_str()) && n.of_hash(h).iter().all(|k| n.entries[*k].unmatched))
        .map(|(h, p)| Json::obj().with("h", h.as_str().into()).with("map", p.0.as_str().into()).with("a", p.1.as_str().into()))
        .collect();
    let mut twice: Vec<Json> = Vec::new();
    for (h, p) in &placed {
        let l: BS<&str> = n.of_hash(h).iter().map(|k| n.entries[*k].label(&n.logic)).filter(|l| !l.is_empty()).collect();
        if l.len() > 1 {
            twice.push(Json::obj().with("h", h.as_str().into()).with("map", p.0.as_str().into()).with("a", p.1.as_str().into()).with("names", Json::strs(l)));
        }
    }
    Ok(Json::obj()
        .with("no_logic", cut(no_logic))
        .with("no_actor", cut(no_actor))
        .with("no_check", cut(no_check))
        .with("two_names", cut(twice))
        .with("unread", Json::strs(unread.iter().map(String::as_str))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_is_found_with_its_hash_and_map() {
        let n: Names = Names::load().unwrap();
        let j: Json = all(&n);
        let rows: &[Json] = j.get("checks").and_then(Json::as_arr).unwrap();
        let of = |name: &str| rows.iter().find(|r| r.get("n").and_then(Json::as_str) == Some(name)).unwrap();
        let chest: &Json = of("KF Midos Top Left Chest");
        assert!(!chest.get("h").and_then(Json::as_arr).unwrap().is_empty());
        assert!(chest.get("maps").and_then(Json::as_arr).unwrap().iter().any(|m| m.as_str() == Some("KokiriForest_Child")));
        assert!(n.logic.names().all(|l| rows.iter().any(|r| r.get("n").and_then(Json::as_str) == Some(l))));
    }

    #[test]
    fn a_song_and_a_gift_are_found_by_their_item() {
        let j: Json = all(&Names::load().unwrap());
        let rows: &[Json] = j.get("checks").and_then(Json::as_arr).unwrap();
        for item in ["Song of Storms", "Zeldas Letter"] {
            assert!(rows.iter().any(|r| r.get("more").and_then(Json::as_arr).unwrap().iter().any(|m| m.as_str() == Some(item))), "{item}");
        }
    }

    #[test]
    fn a_check_with_no_actor_still_has_its_card() {
        let n: Names = Names::load().unwrap();
        let j: Json = card(&n, "Song from Ocarina of Time");
        assert!(!j.get("l").and_then(Json::as_arr).unwrap().is_empty());
    }

    #[test]
    fn a_placement_file_names_its_map() {
        assert_eq!(map_of("Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs"), "KokiriForest_Child");
        assert_eq!(map_of("Banc/A/B_Dynamic.bcett.byml.zs"), "B");
    }
}
