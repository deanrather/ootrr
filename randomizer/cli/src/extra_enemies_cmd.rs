use std::collections::{BTreeMap as Tree, HashSet as Set};
use std::fs;
use std::path::Path as P;

use ootrr_core::byml::{Byml, Node as Nd};
use ootrr_core::difficulty::ambush::vec3 as v3;
use ootrr_core::difficulty::enemy_data::{self as ed, Anchor, Kind};
use ootrr_core::difficulty::extras::{gyaml, pos, room};
use ootrr_core::difficulty::ground::{self, Ground};
use ootrr_core::difficulty::horde;
use ootrr_core::error::{Error as E, Res};
use ootrr_core::json::Json as J;
use ootrr_core::placement::hash_of;
use ootrr_core::romfs::Romfs;
use ootrr_core::staging::Out;

fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn anchor_name(a: Anchor) -> &'static str {
    ed::ANCHORS.iter().find(|x| x.1 == a).map_or("floor", |x| x.0)
}

fn spot_for(k: &Kind, at: [f32; 3], g: Option<&Ground>) -> Option<J> {
    let clear: f64 = g.map_or(1.5, |m| m.clear(at) as f64).max(0.25);
    let head: f64 = g
        .and_then(|m| {
            m.floors(at[0], at[2])
                .into_iter()
                .filter(|(y, _)| *y > at[1] + 0.5)
                .map(|(y, _)| (y - at[1]) as f64)
                .reduce(f64::min)
        })
        .unwrap_or(12.0)
        .max(0.5);
    if let Some(n) = k.needs {
        if n.clear_radius.is_some_and(|r| clear + 1e-4 < r) || n.headroom.is_some_and(|h| head + 1e-4 < h) {
            return None;
        }
    }
    let drop: f64 = g
        .and_then(|m| m.floor_near(at[0], at[1], at[2], 0.5, 30.0).map(|(y, _)| (at[1] - y).max(0.0) as f64))
        .unwrap_or(0.0);
    let mut offers: Vec<J> = Vec::new();
    for a in &k.anchors {
        offers.push(
            J::obj()
                .with("anchor", J::Str(anchor_name(*a).to_string()))
                .with("clear_radius", J::Num(r3(clear)))
                .with("headroom", J::Num(r3(head))),
        );
    }
    if offers.is_empty() {
        offers.push(
            J::obj()
                .with("anchor", J::Str("floor".to_string()))
                .with("clear_radius", J::Num(r3(clear)))
                .with("headroom", J::Num(r3(head))),
        );
    }
    Some(
        J::obj()
            .with("offers", J::Arr(offers))
            .with("floor_drop", J::Num(r3(drop)))
            .with("water_depth", J::Null)
            .with("nearest_open", J::Null)
            .with("has_voids", J::Bool(false))
            .with("offers_from", J::Str("point".to_string()))
            .with("water_near", J::Bool(false)),
    )
}

fn age_of(stem: &str) -> &'static str {
    if stem.ends_with("_Child") {
        "child"
    } else if stem.ends_with("_Adult") || stem.ends_with("_Adult_Alternative") {
        "adult"
    } else {
        "both"
    }
}

fn row(
    id: String,
    map: &str,
    rm: Option<i64>,
    age: &str,
    kind: &str,
    scale: Option<f64>,
    at: [f64; 3],
    yaw: f64,
    spot: J,
    can_swap: bool,
    why: Option<&str>,
    always: bool,
    behavior: Option<&str>,
    generated: Option<&str>,
) -> J {
    let mut o: J = J::obj()
        .with("id", J::Str(id))
        .with("hash", J::Null)
        .with("source", J::Str("extra".to_string()))
        .with("setting", J::Str("more_enemies".to_string()))
        .with("shuffle", J::Bool(true))
        .with("map", J::Str(map.to_string()))
        .with("room", rm.map_or(J::Null, J::Int))
        .with("age", J::Str(age.to_string()))
        .with("kind", J::Str(kind.to_string()))
        .with("scale", scale.map_or(J::Null, J::Num))
        .with("scope", J::Str("enemy".to_string()))
        .with("pos", J::Arr(vec![J::Num(r3(at[0])), J::Num(r3(at[1])), J::Num(r3(at[2]))]))
        .with("rot_y", J::Num(r3(yaw)))
        .with("spot", spot)
        .with("drop", J::obj().with("location", J::Null))
        .with("can_be_swapped", J::Bool(can_swap));
    if let Some(w) = why {
        o = o.with("cannot_be_swapped_reason", J::Str(w.to_string()));
    }
    o = o.with("always", J::Bool(always));
    if let Some(b) = behavior {
        o = o.with("behavior", J::Str(b.to_string()));
    }
    if let Some(g) = generated {
        o = o.with("generated", J::Str(g.to_string()));
    }
    o
}

pub fn run(args: &[String]) -> Res<()> {
    if args.len() < 2 || args.len() > 3 {
        return Err(E::Format("usage: ootrr gen-extra-enemies <romfs_root> <out_json> [generated-YYYY-MM-DD]"));
    }
    let stamp: String = args.get(2).cloned().unwrap_or_else(|| "generated-2026-12-09".to_string());
    let mut rf: Romfs = Romfs::open(P::new(&args[0]))?;
    let d: &ed::Data = ed::data()?;
    let none = |_: &str| -> Option<Vec<u8>> { None };
    let outs: Vec<Out> = horde::stage(&mut rf, &none, "extra-pool-v1", 900, true)?;
    let mut rows: Vec<J> = Vec::new();
    let mut per_map: Tree<String, usize> = Tree::new();
    let mut grounds: Tree<String, Option<Ground>> = Tree::new();
    for o in &outs {
        if !o.path.starts_with("Banc/") || !o.path.ends_with(".bcett.byml.zs") {
            continue;
        }
        let dir: &str = o.path.split('/').nth(1).unwrap_or("");
        let stem: String = horde::map_of(&o.path).unwrap_or_else(|| dir.to_string());
        if !grounds.contains_key(&stem) {
            let loaded: Option<Ground> = ground::load(&mut rf, &stem)?;
            grounds.insert(stem.clone(), loaded);
        }
        let g: Option<&Ground> = grounds.get(&stem).and_then(|x| x.as_ref());
        let age: &str = age_of(&stem);
        let van_raw: Vec<u8> = rf.zs.decompress(&rf.read(&o.path)?)?;
        let van: Byml = Byml::parse(&van_raw)?;
        let old: Set<u64> = van
            .root
            .get("Actors")
            .and_then(Nd::as_arr)
            .unwrap_or(&[])
            .iter()
            .filter_map(hash_of)
            .collect();
        let new_raw: Vec<u8> = rf.zs.decompress(&o.z)?;
        let cur: Byml = Byml::parse(&new_raw)?;
        for a in cur.root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]) {
            let Some(h) = hash_of(a) else {
                continue;
            };
            if old.contains(&h) {
                continue;
            }
            let kind: &str = gyaml(a);
            let Some(k) = d.kind(kind) else {
                continue;
            };
            let Some(at) = pos(a) else {
                continue;
            };
            let yaw: f64 = v3(a, "Rotate").map_or(0.0, |r| r[1] as f64);
            let Some(spot) = spot_for(k, at, g) else {
                continue;
            };
            let idx: &mut usize = per_map.entry(stem.clone()).or_insert(0);
            *idx += 1;
            let id: String = format!("extra/horde/{stem}/{:04}", *idx);
            rows.push(row(
                id,
                dir,
                room(a).map(i64::from),
                age,
                kind,
                None,
                [at[0] as f64, at[1] as f64, at[2] as f64],
                yaw,
                spot,
                true,
                None,
                false,
                None,
                Some(&stamp),
            ));
        }
    }
    let horde_n: usize = rows.len();
    let out: String = format!("{}\n", J::Arr(rows).pretty());
    fs::write(&args[1], out)?;
    println!("gen-extra-enemies: wrote {} generated horde placements to {}", horde_n, args[1]);
    Ok(())
}
