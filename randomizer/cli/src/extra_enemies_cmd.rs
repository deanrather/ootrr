use std::collections::{BTreeMap as Tree, HashSet as Set};
use std::fs;
use std::path::Path as P;

use ootrr_core::byml::{Byml, Node as Nd};
use ootrr_core::difficulty::ambush::vec3 as v3;
use ootrr_core::difficulty::enemy_data as ed;
use ootrr_core::difficulty::extras::{gyaml, pos, room};
use ootrr_core::difficulty::ground::{self, Ground};
use ootrr_core::difficulty::horde;
use ootrr_core::difficulty::moving_ground::{self as mg, Movers as Mv};
use ootrr_core::difficulty::one_spot::{r3, spot_for};
use ootrr_core::error::{Error as E, Res};
use ootrr_core::json::Json as J;
use ootrr_core::json::{self as jp, Limits as Lim};
use ootrr_core::placement::hash_of;
use ootrr_core::romfs::Romfs;
use ootrr_core::staging::Out;

const MOVERS_LIMIT: Lim = Lim { depth: 64, bytes: 1 << 30 };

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
    if args.len() < 2 || args.len() > 4 {
        return Err(E::Format("usage: ootrr gen-extra-enemies <romfs_root> <out_json> [generated-YYYY-MM-DD] [moving_surfaces_json]"));
    }
    let stamp: String = args.get(2).cloned().unwrap_or_else(|| "generated-2026-12-09".to_string());
    let movers: Option<Tree<String, Mv>> = match args.get(3) {
        Some(f) => Some(mg::read_all(&jp::parse_with(&fs::read_to_string(f)?, &MOVERS_LIMIT)?)?),
        None => None,
    };
    let mut rf: Romfs = Romfs::open(P::new(&args[0]))?;
    let d: &ed::Data = ed::data()?;
    let none = |_: &str| -> Option<Vec<u8>> { None };
    let mut unknown: Vec<String> = Vec::new();
    let mut asked: usize = 0;
    let mut of = |m: &str| -> Res<Option<Mv>> {
        let Some(all) = &movers else {
            return Ok(None);
        };
        asked += 1;
        let got: Option<Mv> = all.get(m).cloned();
        if got.is_none() {
            unknown.push(m.to_string());
        }
        Ok(got)
    };
    let (outs, refused): (Vec<Out>, usize) = horde::stage_with(&mut rf, &none, "extra-pool-v1", 900, true, &mut of)?;
    match &movers {
        Some(_) if unknown.is_empty() => println!("gen-extra-enemies: {refused} tries refused by the moving-surface rule on the {} maps checked", asked),
        Some(_) => println!("gen-extra-enemies: {refused} tries refused by the moving-surface rule on the {} maps checked. Not checked, no entry in the moving-surfaces file (its collision can't be read): {}", asked - unknown.len(), unknown.join(", ")),
        None => println!("gen-extra-enemies: moving surfaces not checked, no moving-surfaces file given (the map tool's `movers` command writes one)"),
    }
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
