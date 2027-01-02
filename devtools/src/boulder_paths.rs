use std::collections::HashMap as Map;

use ootrr_core::byml::Node;
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::sarc::{self, Entry};

use crate::actors::{Actors, pack_of, text};
use crate::files::Files;
use crate::library::Library;
use crate::maps::{Def, num, vec3};

const ROCK: &str = "RollingRock";
const SMALL: f64 = 1.875;
const LARGE: f64 = 2.25;

#[derive(Clone, Debug, PartialEq)]
struct Path {
    actor: String,
    rail: u64,
    radius: f64,
    points: Vec<[f64; 3]>,
}

fn list<'a>(n: &'a Node, k: &str) -> &'a [Node] {
    n.get(k).and_then(Node::as_arr).unwrap_or(&[])
}

fn radius_in(fs: &mut Files, actors: &mut Actors, actor: &str) -> Res<f64> {
    let missing = |what: &str| Error::Msg(format!("{actor} has no {what}"));
    let raw: Vec<u8> = fs.read_zs(&pack_of(actor))?;
    let pack: Vec<Entry> = sarc::parse(&raw)?;
    let top: Node = actors.file(fs, &pack, &format!("Actor/{actor}.engine__actor__ActorParam.bgyml"), 0)?;
    let comp: &Node = top.get("Components").ok_or_else(|| missing("components"))?;
    if let Some(h) = text(comp, "ActorHolderRef") {
        let holder: Node = actors.file(fs, &pack, h, 0)?;
        let held: &str = holder.get("ActorHoldSettings").and_then(|s| s.get(ROCK)).and_then(|r| text(r, "Actor")).ok_or_else(|| missing("held rock"))?;
        let rock: &str = held.rsplit('/').next().and_then(|s| s.split('.').next()).filter(|r| *r != actor && r.starts_with("Obj_")).ok_or_else(|| missing("held rock"))?;
        return radius_in(fs, actors, rock);
    }
    let physics: Node = actors.file(fs, &pack, text(comp, "PhysicsRef").ok_or_else(|| missing("physics"))?, 0)?;
    let set: Node = actors.file(fs, &pack, text(&physics, "ControllerSetPath").ok_or_else(|| missing("controller set"))?, 0)?;
    let shape: &str = list(&set, "ShapeNamePathAry").iter().find(|s| text(s, "Name") == Some("Physical")).and_then(|s| text(s, "FilePath")).ok_or_else(|| missing("physical shape"))?;
    let shape: Node = actors.file(fs, &pack, shape, 0)?;
    list(&shape, "Sphere").first().and_then(|s| s.get("Radius")).and_then(num).ok_or_else(|| missing("sphere"))
}

fn paths(lib: &mut Library, map: &str) -> Res<Vec<Path>> {
    let def: Def = lib.def(map)?;
    let mut rails: Map<u64, Vec<[f64; 3]>> = Map::new();
    let mut uses: Vec<(String, u64)> = Vec::new();
    for kind in ["Static", "Dynamic"] {
        let doc: Node = lib.fs.view(&def.banc_rel(kind))?;
        for r in list(&doc, "Rails") {
            let Some(Node::U64(h)) = r.get("Hash") else {
                continue;
            };
            let mut points: Vec<[f64; 3]> = list(r, "Points").iter().filter_map(|p| vec3(p.get("Translate"))).collect();
            if matches!(r.get("IsClosed"), Some(Node::Bool(true))) {
                points.extend(points.first().copied());
            }
            rails.insert(*h, points);
        }
        for a in list(&doc, "Actors") {
            let Some(g) = text(a, "Gyaml").filter(|g| g.contains(ROCK)) else {
                continue;
            };
            for r in list(a, "Rails") {
                if let Some(Node::U64(h)) = r.get("Dst")
                    && !uses.iter().any(|u| u.0 == g && u.1 == *h)
                {
                    uses.push((g.to_string(), *h));
                }
            }
        }
    }
    let mut out: Vec<Path> = Vec::new();
    for (actor, rail) in uses {
        let Some(points) = rails.get(&rail).filter(|p| !p.is_empty()) else {
            continue;
        };
        let radius: f64 = radius_in(&mut lib.fs, &mut lib.actors, &actor).unwrap_or(if actor.contains("Large") { LARGE } else { SMALL });
        out.push(Path { actor, rail, radius, points: points.clone() });
    }
    Ok(out)
}

pub fn json(lib: &mut Library, map: &str) -> Res<Json> {
    let rows: Vec<Json> = paths(lib, map)?
        .into_iter()
        .map(|p| {
            let points: Vec<Json> = p.points.iter().map(|q| Json::Arr(q.map(Json::Num).to_vec())).collect();
            Json::obj().with("actor", p.actor.as_str().into()).with("rail", p.rail.to_string().as_str().into()).with("radius", Json::Num(p.radius)).with("points", Json::Arr(points))
        })
        .collect();
    Ok(Json::obj().with("paths", Json::Arr(rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Option<Library> {
        let root: String = std::env::var("OOTRR_ROMFS").ok()?;
        Some(Library::open(Files::folder(std::path::Path::new(&root)).unwrap(), Vec::new()).unwrap())
    }

    #[test]
    fn feat_boulder_paths_reads_dmt_adult_rails_and_radii() {
        let Some(mut lib): Option<Library> = lib() else {
            return;
        };
        let got: Vec<Path> = paths(&mut lib, "DeathMountainTrail_Adult").unwrap();
        let rows: Vec<(u64, f64, usize)> = got.iter().map(|p| (p.rail, p.radius, p.points.len())).collect();
        assert_eq!(rows, [(1528390190069266174, 1.875, 26), (14887380156790631190, 1.875, 27), (4021693629312991454, 2.25, 14)]);
        let j: Json = json(&mut lib, "DeathMountainTrail_Adult").unwrap();
        let first: &Json = &j.get("paths").and_then(Json::as_arr).unwrap()[0];
        assert_eq!(first.get("rail").and_then(Json::as_str), Some("1528390190069266174"));
        assert!(paths(&mut lib, "DeathMountainTrail_Child").unwrap().is_empty());
    }

    #[test]
    fn feat_boulder_paths_reads_each_rock_s_own_size_and_closes_loops() {
        let Some(mut lib): Option<Library> = lib() else {
            return;
        };
        for (map, count, radius) in [("KokiriForest_Child", 1, 2.048), ("FireTemple", 10, 1.639), ("SpiritTemple", 3, 1.639), ("WaterTemple", 2, 0.938), ("GerudoTrainingGround", 2, 1.639)] {
            let got: Vec<Path> = paths(&mut lib, map).unwrap();
            assert_eq!(got.len(), count, "{map}");
            assert!(got.iter().all(|p| (p.radius - radius).abs() < 0.001), "{map}: {got:?}");
        }
        let ring: Path = paths(&mut lib, "KokiriForest_Child").unwrap().remove(0);
        assert_eq!((ring.points.len(), ring.points.first()), (9, ring.points.last()));
    }
}
