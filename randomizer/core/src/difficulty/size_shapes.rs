use crate::byml::{Byml, Node};
use crate::custom_enemies::pack as pk;
use crate::error::{Error as E, Res};
use crate::pickup_pack::sizes::file_size;
use crate::rsizetable::{self, Rst};
use crate::sarc::Entry;

pub const SHAPE_DIR: &str = "Phive/ShapeParam/";
pub const SHAPE_EXT: &str = ".phive__ShapeParam.bgyml";
pub const SET_DIR: &str = "Phive/ControllerSetParam/";
pub const SET_EXT: &str = ".phive__ControllerSetParam.bgyml";
pub const PHYSICS_DIR: &str = "Component/Physics/";
pub const PHYSICS_EXT: &str = ".engine__component__PhysicsParam.bgyml";
pub const PARENT: &str = "$parent";
pub const SET_KEY: &str = "ControllerSetPath";
pub const SHAPES_KEY: &str = "ShapeNamePathAry";
pub const PARTS: &[&str] = &["Box", "Capsule", "Cone", "Cylinder", "Polytope", "Prism", "Sphere"];
pub const LENGTHS: &[&str] = &["Radius", "HeightHead", "HeightShoulder", "HalfExtents", "Center", "CenterA", "CenterB", "Min", "Max", "Top", "Bottom", "OffsetTranslation", "ConvexRadius", "Vertices"];
pub const KEEP: &[&str] = &["Axis", "MaterialPresets", "MassDistributionFactor", "NameHash", "NumSides", "OffsetRotation"];
pub const MAX_DEPTH: usize = 8;

pub fn physics_file(class: &str) -> String {
    format!("{PHYSICS_DIR}{class}{PHYSICS_EXT}")
}

pub fn set_file(class: &str) -> String {
    format!("{SET_DIR}{class}{SET_EXT}")
}

pub fn unwork(p: &str) -> Option<String> {
    let s: &str = p.strip_prefix("Work/")?.strip_suffix(".gyml")?;
    Some(format!("{s}.bgyml"))
}

pub fn entry<'a>(es: &'a [Entry], p: &str) -> Option<&'a Entry> {
    es.iter().find(|e| e.name == p)
}

pub fn parent_path(y: &Byml) -> Option<String> {
    y.root.get(PARENT).and_then(Node::as_str).and_then(unwork)
}

pub fn merge(under: &mut Node, over: &Node) {
    match (under, over) {
        (Node::Map(u), Node::Map(o)) => {
            for (k, v) in o.iter().filter(|(k, _)| k != PARENT) {
                match u.iter_mut().find(|(uk, _)| uk == k) {
                    Some((_, uv)) => merge(uv, v),
                    None => u.push((k.clone(), v.clone())),
                }
            }
        }
        (u, o) => *u = o.clone(),
    }
}

pub fn parse(raw: &[u8], what: &str) -> Res<Byml> {
    Byml::parse(raw).map_err(|e| E::Msg(format!("enemy sizes: {what}: {e}")))
}

pub fn flat(es: &[Entry], raw: &[u8], what: &str) -> Res<Byml> {
    let child: Byml = parse(raw, what)?;
    let (version, big): (u16, bool) = (child.version, child.big);
    let mut chain: Vec<Byml> = vec![child];
    for _ in 0..MAX_DEPTH {
        let Some(up) = chain.last().and_then(parent_path) else {
            let mut root: Node = Node::Map(Vec::new());
            for y in chain.iter().rev() {
                merge(&mut root, &y.root);
            }
            return Ok(Byml { root, version, big });
        };
        let p: &Entry = entry(es, &up).ok_or_else(|| E::Msg(format!("enemy sizes: the parent {up} of {what} is not in the pack")))?;
        chain.push(parse(&p.data, &up)?);
    }
    Err(E::Msg(format!("enemy sizes: {what} has more than {MAX_DEPTH} parents")))
}

fn vec3(x: f32, y: f32, z: f32) -> Node {
    Node::Map(vec![("X".to_string(), Node::F32(x)), ("Y".to_string(), Node::F32(y)), ("Z".to_string(), Node::F32(z))])
}

pub fn default_of(part: &str, key: &str) -> Option<Node> {
    match (part, key) {
        ("Sphere" | "Capsule" | "Cylinder", "Radius") => Some(Node::F32(1.0)),
        ("Capsule" | "Cylinder", "CenterA") => Some(vec3(0.0, 0.5, 0.0)),
        ("Capsule" | "Cylinder", "CenterB") => Some(vec3(0.0, -0.5, 0.0)),
        ("Prism", "Radius") => Some(Node::F32(0.5)),
        ("Prism", "HeightHead") => Some(Node::F32(2.0)),
        _ => None,
    }
}

pub fn required(part: &str) -> &'static [&'static str] {
    match part {
        "Sphere" => &["Radius"],
        "Capsule" | "Cylinder" => &["CenterA", "CenterB", "Radius"],
        "Prism" => &["HeightHead", "HeightShoulder", "Radius"],
        "Box" => &["HalfExtents"],
        "Cone" => &["Top", "Radius"],
        "Polytope" => &["Vertices"],
        _ => &[],
    }
}

fn length(n: &mut Node, s: f32, what: &str) -> Res<()> {
    match n {
        Node::F32(v) => *v *= s,
        Node::F64(v) => *v *= s as f64,
        Node::Map(m) => {
            for (_, v) in m.iter_mut() {
                length(v, s, what)?;
            }
        }
        Node::Arr(a) => {
            for v in a.iter_mut() {
                length(v, s, what)?;
            }
        }
        _ => return Err(E::Msg(format!("enemy sizes: {what} holds a length that is not a number"))),
    }
    Ok(())
}

fn auto(n: &mut Node, s: f32, what: &str) -> Res<()> {
    let Node::Map(m) = n else {
        return Err(E::Msg(format!("enemy sizes: {what} AutoCalc is not a map")));
    };
    for (k, v) in m.iter_mut() {
        match k.as_str() {
            "Axis" => {}
            "Center" | "Min" | "Max" => length(v, s, what)?,
            "Tensor" => length(v, s * s, what)?,
            "Volume" => length(v, s * s * s, what)?,
            other => return Err(E::Msg(format!("enemy sizes: {what} AutoCalc holds the unknown key {other}"))),
        }
    }
    Ok(())
}

fn part(kind: &str, n: &mut Node, s: f32, what: &str) -> Res<()> {
    let Node::Map(m) = n else {
        return Err(E::Msg(format!("enemy sizes: a {kind} part of {what} is not a map")));
    };
    for need in required(kind) {
        if m.iter().any(|(k, _)| k.as_str() == *need) {
            continue;
        }
        let d: Node = default_of(kind, need).ok_or_else(|| E::Msg(format!("enemy sizes: a {kind} part of {what} leaves {need} to an engine default the mod does not know")))?;
        m.push((need.to_string(), d));
    }
    for (k, v) in m.iter_mut() {
        let key: &str = k.as_str();
        if LENGTHS.contains(&key) {
            length(v, s, what)?;
        } else if key == "HeightStep" {
            match v {
                Node::F32(h) if *h > 0.0 => *h *= s,
                Node::F32(_) => {}
                _ => return Err(E::Msg(format!("enemy sizes: a {kind} part of {what} has a HeightStep that is not a number"))),
            }
        } else if key == "AutoCalc" {
            auto(v, s, what)?;
        } else if !KEEP.contains(&key) {
            return Err(E::Msg(format!("enemy sizes: a {kind} part of {what} holds the unknown key {key}")));
        }
    }
    Ok(())
}

pub fn scale_shape(y: &mut Byml, s: f32, what: &str) -> Res<()> {
    let Node::Map(m) = &mut y.root else {
        return Err(E::Msg(format!("enemy sizes: {what} is not a map")));
    };
    for (k, v) in m.iter_mut() {
        match k.as_str() {
            PARENT => return Err(E::Msg(format!("enemy sizes: {what} still has a parent"))),
            "AutoCalc" => auto(v, s, what)?,
            "EnableBreakableShapeCompound" => {
                if !matches!(v, Node::Bool(_)) {
                    return Err(E::Msg(format!("enemy sizes: {what} EnableBreakableShapeCompound is not a flag")));
                }
            }
            "InstancingCompound" => {
                let Node::Map(c) = v else {
                    return Err(E::Msg(format!("enemy sizes: {what} InstancingCompound is not a map")));
                };
                if c.iter().any(|(_, x)| !matches!(x, Node::Arr(a) if a.is_empty())) {
                    return Err(E::Msg(format!("enemy sizes: {what} holds instanced parts")));
                }
            }
            p if PARTS.contains(&p) => {
                let Node::Arr(list) = v else {
                    return Err(E::Msg(format!("enemy sizes: {what} {p} is not a list")));
                };
                for x in list.iter_mut() {
                    part(p, x, s, what)?;
                }
            }
            other => return Err(E::Msg(format!("enemy sizes: {what} holds the unknown or unsupported shape {other}"))),
        }
    }
    Ok(())
}

pub fn scaled_shape(es: &[Entry], path: &str, raw: &[u8], s: f32) -> Res<Vec<u8>> {
    let mut y: Byml = flat(es, raw, path)?;
    scale_shape(&mut y, s, path)?;
    y.write()
}

pub fn shape_name(class: &str, base: &str, path: &str) -> Option<String> {
    let stem: &str = path.strip_prefix(SHAPE_DIR)?.strip_suffix(SHAPE_EXT)?;
    let tail: &str = stem.strip_prefix(base).unwrap_or(stem).trim_start_matches('_');
    if tail.is_empty() {
        return Some(format!("{SHAPE_DIR}{class}{SHAPE_EXT}"));
    }
    Some(format!("{SHAPE_DIR}{class}_{tail}{SHAPE_EXT}"))
}

pub fn lookup(es: &[Entry], path: &str, key: &str) -> Option<Node> {
    let mut at: String = path.to_string();
    for _ in 0..MAX_DEPTH {
        let y: Byml = Byml::parse(&entry(es, &at)?.data).ok()?;
        if let Some(v) = y.root.get(key) {
            return Some(v.clone());
        }
        at = parent_path(&y)?;
    }
    None
}

pub fn physics_entries(es: &[Entry], base: &str, class: &str, physics: &str, s: f32) -> Res<Vec<Entry>> {
    let pe: &Entry = entry(es, physics).ok_or_else(|| E::Msg(format!("enemy sizes: {base} has no physics file {physics} in its pack")))?;
    let mut phys: Byml = parse(&pe.data, physics)?;
    let set_path: String = lookup(es, physics, SET_KEY).as_ref().and_then(Node::as_str).and_then(unwork).ok_or_else(|| E::Msg(format!("enemy sizes: the physics file of {base} names no controller set")))?;
    let se: &Entry = entry(es, &set_path).ok_or_else(|| E::Msg(format!("enemy sizes: the controller set {set_path} of {base} is not in its pack")))?;
    let mut set: Byml = flat(es, &se.data, &set_path)?;
    let mut out: Vec<Entry> = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    let Some(Node::Arr(shapes)) = set.root.get_mut(SHAPES_KEY) else {
        return Err(E::Msg(format!("enemy sizes: the controller set of {base} lists no shapes")));
    };
    if shapes.is_empty() {
        return Err(E::Msg(format!("enemy sizes: the controller set of {base} lists no shapes")));
    }
    for sh in shapes.iter_mut() {
        let raw_path: String = sh.get("FilePath").and_then(Node::as_str).ok_or_else(|| E::Msg(format!("enemy sizes: a shape of {base} has no file path")))?.to_string();
        if raw_path.is_empty() {
            continue;
        }
        let at: String = unwork(&raw_path).ok_or_else(|| E::Msg(format!("enemy sizes: the shape path {raw_path} of {base} is not a file path")))?;
        let to: String = shape_name(class, base, &at).ok_or_else(|| E::Msg(format!("enemy sizes: {at} is not a shape file")))?;
        match seen.iter().find(|(t, _)| *t == to) {
            Some((_, src)) if *src != at => return Err(E::Msg(format!("enemy sizes: {src} and {at} of {base} would both become {to}"))),
            Some(_) => {}
            None => {
                let src: &Entry = entry(es, &at).ok_or_else(|| E::Msg(format!("enemy sizes: the shape {at} of {base} is not in its pack")))?;
                out.push(Entry { name: to.clone(), data: scaled_shape(es, &at, &src.data, s)? });
                seen.push((to.clone(), at.clone()));
            }
        }
        sh.set("FilePath", Node::Str(pk::work(&to)));
    }
    let set_name: String = set_file(class);
    phys.root.set(SET_KEY, Node::Str(pk::work(&set_name)));
    out.push(Entry { name: set_name, data: set.write()? });
    out.push(Entry { name: physics_file(class), data: phys.write()? });
    Ok(out)
}

pub fn parent_of(e: &Entry) -> Option<String> {
    Byml::parse(&e.data).ok().as_ref().and_then(parent_path)
}

pub fn chain_size(rst: &Rst, near: &[(String, usize)], made: &[(String, u32)], e: &Entry) -> Res<u32> {
    let own: u32 = file_size(rst, near, &e.name, e.data.len())?;
    let parent: Option<u32> = parent_of(e).and_then(|p| made.iter().find(|(k, _)| *k == p).map(|(_, v)| *v).or_else(|| rst.get(&p)));
    let up: u64 = parent.map(|p| p as u64 + rsizetable::align(e.data.len() as u64)).unwrap_or(0);
    u32::try_from(up.max(own as u64)).map_err(|_| E::Format("enemy sizes: a size entry does not fit in 32 bits"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xyz(x: f32, y: f32, z: f32) -> Node {
        vec3(x, y, z)
    }

    fn bytes(n: Node) -> Vec<u8> {
        Byml { root: n, version: 7, big: false }.write().unwrap()
    }

    fn map(pairs: Vec<(&str, Node)>) -> Node {
        Node::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn calc() -> Node {
        map(vec![("Axis", xyz(0.0, 0.0, 0.0)), ("Center", xyz(0.4, 0.0, 0.0)), ("Max", xyz(1.0, 0.5, 0.5)), ("Min", xyz(-0.2, -0.5, -0.5)), ("Tensor", xyz(0.125, 0.5, 0.5)), ("Volume", Node::F32(2.0))])
    }

    fn capsule() -> Vec<u8> {
        let p: Node = map(vec![("CenterA", xyz(0.6, 0.0, 0.0)), ("CenterB", xyz(0.2, 0.0, 0.0)), ("MaterialPresets", Node::Arr(vec![Node::Str("Material_Undefined".to_string())])), ("OffsetRotation", xyz(90.0, 0.0, 0.0)), ("Radius", Node::F32(0.5))]);
        bytes(map(vec![("AutoCalc", calc()), ("Capsule", Node::Arr(vec![p]))]))
    }

    fn first(y: &Byml, k: &str) -> Node {
        y.root.get(k).and_then(Node::as_arr).unwrap()[0].clone()
    }

    fn scaled(raw: &[u8], s: f32) -> Byml {
        Byml::parse(&scaled_shape(&[], "t", raw, s).unwrap()).unwrap()
    }

    #[test]
    fn a_capsule_scales_lengths_volume_by_the_cube_and_tensor_by_the_square() {
        let back: Byml = scaled(&capsule(), 2.0);
        let c: Node = first(&back, "Capsule");
        assert_eq!(c.get("Radius"), Some(&Node::F32(1.0)));
        assert_eq!(c.get("CenterA").and_then(|v| v.get("X")), Some(&Node::F32(1.2)));
        assert_eq!(c.get("OffsetRotation").and_then(|v| v.get("X")), Some(&Node::F32(90.0)));
        let a: &Node = back.root.get("AutoCalc").unwrap();
        assert_eq!(a.get("Volume"), Some(&Node::F32(16.0)));
        assert_eq!(a.get("Tensor").and_then(|v| v.get("Y")), Some(&Node::F32(2.0)));
        assert_eq!(a.get("Min").and_then(|v| v.get("Z")), Some(&Node::F32(-1.0)));
        assert_eq!(a.get("Axis").and_then(|v| v.get("X")), Some(&Node::F32(0.0)));
    }

    #[test]
    fn a_sphere_and_a_box_scale_and_missing_known_defaults_are_written_scaled() {
        let sp: Vec<u8> = bytes(map(vec![("Sphere", Node::Arr(vec![map(vec![("Center", xyz(0.0, 1.0, 0.0)), ("Radius", Node::F32(0.4))]), map(vec![("MaterialPresets", Node::Arr(Vec::new()))])]))]));
        let y: Byml = scaled(&sp, 0.5);
        let list: &[Node] = y.root.get("Sphere").and_then(Node::as_arr).unwrap();
        assert_eq!(list[0].get("Radius"), Some(&Node::F32(0.2)));
        assert_eq!(list[0].get("Center").and_then(|v| v.get("Y")), Some(&Node::F32(0.5)));
        assert_eq!(list[1].get("Radius"), Some(&Node::F32(0.5)));
        let bx: Vec<u8> = bytes(map(vec![("Box", Node::Arr(vec![map(vec![("HalfExtents", xyz(1.0, 2.0, 3.0)), ("OffsetTranslation", xyz(0.0, 1.0, 0.0))])]))]));
        let b: Node = first(&scaled(&bx, 1.5), "Box");
        assert_eq!(b.get("HalfExtents").and_then(|v| v.get("Z")), Some(&Node::F32(4.5)));
        assert_eq!(b.get("OffsetTranslation").and_then(|v| v.get("Y")), Some(&Node::F32(1.5)));
        let cap: Vec<u8> = bytes(map(vec![("Capsule", Node::Arr(vec![map(vec![("CenterA", xyz(0.0, 0.6, 0.0)), ("Radius", Node::F32(0.5))])]))]));
        let c: Node = first(&scaled(&cap, 2.0), "Capsule");
        assert_eq!(c.get("CenterB").and_then(|v| v.get("Y")), Some(&Node::F32(-1.0)));
        assert_eq!(c.get("CenterA").and_then(|v| v.get("Y")), Some(&Node::F32(1.2)));
    }

    #[test]
    fn a_prism_keeps_a_non_positive_step_scales_a_real_one_and_needs_its_shoulder() {
        let p: Node = map(vec![("HeightHead", Node::F32(2.0)), ("HeightShoulder", Node::F32(1.5)), ("HeightStep", Node::F32(0.5)), ("Radius", Node::F32(0.4)), ("OffsetTranslation", xyz(0.0, 0.2, 0.0))]);
        let y: Vec<u8> = bytes(map(vec![("Prism", Node::Arr(vec![p.clone()]))]));
        let out: Node = first(&scaled(&y, 0.5), "Prism");
        assert_eq!(out.get("HeightHead"), Some(&Node::F32(1.0)));
        assert_eq!(out.get("HeightShoulder"), Some(&Node::F32(0.75)));
        assert_eq!(out.get("HeightStep"), Some(&Node::F32(0.25)));
        assert_eq!(out.get("Radius"), Some(&Node::F32(0.2)));
        let mut neg: Node = p.clone();
        neg.set("HeightStep", Node::F32(-1.0));
        let n: Node = first(&scaled(&bytes(map(vec![("Prism", Node::Arr(vec![neg]))])), 2.0), "Prism");
        assert_eq!(n.get("HeightStep"), Some(&Node::F32(-1.0)));
        let mut zero: Node = p.clone();
        zero.set("HeightStep", Node::F32(0.0));
        assert_eq!(first(&scaled(&bytes(map(vec![("Prism", Node::Arr(vec![zero]))])), 2.0), "Prism").get("HeightStep"), Some(&Node::F32(0.0)));
        let mut no_step: Node = p.clone();
        no_step.remove("HeightStep");
        assert_eq!(first(&scaled(&bytes(map(vec![("Prism", Node::Arr(vec![no_step]))])), 2.0), "Prism").get("HeightStep"), None);
        let mut no_head: Node = p.clone();
        no_head.remove("HeightHead");
        assert_eq!(first(&scaled(&bytes(map(vec![("Prism", Node::Arr(vec![no_head]))])), 2.0), "Prism").get("HeightHead"), Some(&Node::F32(4.0)));
        let mut no_shoulder: Node = p;
        no_shoulder.remove("HeightShoulder");
        let err: String = scaled_shape(&[], "t", &bytes(map(vec![("Prism", Node::Arr(vec![no_shoulder]))])), 2.0).unwrap_err().to_string();
        assert!(err.contains("HeightShoulder"), "{err}");
    }

    #[test]
    fn a_polytope_scales_every_vertex_and_its_own_auto_calc() {
        let poly: Node = map(vec![
            ("AutoCalc", calc()),
            ("MassDistributionFactor", Node::F32(1.0)),
            ("NameHash", Node::U32(7)),
            ("OffsetTranslation", xyz(0.0, 0.0, 1.0)),
            ("Vertices", Node::Arr(vec![xyz(1.0, 0.0, 0.0), xyz(0.0, 2.0, 0.0), xyz(0.0, 0.0, -3.0)])),
        ]);
        let out: Node = first(&scaled(&bytes(map(vec![("Polytope", Node::Arr(vec![poly]))])), 2.0), "Polytope");
        let v: &[Node] = out.get("Vertices").and_then(Node::as_arr).unwrap();
        assert_eq!(v[1].get("Y"), Some(&Node::F32(4.0)));
        assert_eq!(v[2].get("Z"), Some(&Node::F32(-6.0)));
        assert_eq!(out.get("MassDistributionFactor"), Some(&Node::F32(1.0)));
        assert_eq!(out.get("NameHash"), Some(&Node::U32(7)));
        assert_eq!(out.get("AutoCalc").and_then(|a| a.get("Volume")), Some(&Node::F32(16.0)));
        assert!(scaled_shape(&[], "t", &bytes(map(vec![("Polytope", Node::Arr(vec![map(vec![("ConvexRadius", Node::F32(0.1))])]))])), 2.0).is_err());
    }

    #[test]
    fn unknown_mesh_and_instanced_shapes_are_refused() {
        for bad in [
            map(vec![("Mesh", Node::Arr(Vec::new()))]),
            map(vec![("Capsule", Node::Arr(vec![map(vec![("Radius", Node::F32(1.0)), ("CenterA", xyz(0.0, 0.0, 0.0)), ("CenterB", xyz(0.0, 0.0, 0.0)), ("Banana", Node::F32(3.0))])]))]),
            map(vec![("InstancingCompound", map(vec![("Placements", Node::Arr(vec![map(Vec::new())]))]))]),
            map(vec![("AutoCalc", map(vec![("Weird", Node::F32(1.0))]))]),
            map(vec![("Sphere", Node::Arr(vec![map(vec![("Radius", Node::Str("x".to_string()))])]))]),
            map(vec![("Box", Node::Arr(vec![map(vec![("OffsetTranslation", xyz(0.0, 0.0, 0.0))])]))]),
        ] {
            assert!(scaled_shape(&[], "t", &bytes(bad.clone()), 1.5).is_err(), "{bad:?}");
        }
        let ok: Vec<u8> = bytes(map(vec![("EnableBreakableShapeCompound", Node::Bool(false)), ("InstancingCompound", map(vec![("Placements", Node::Arr(Vec::new()))])), ("AutoCalc", calc())]));
        assert!(scaled_shape(&[], "t", &ok, 1.5).is_ok());
    }

    #[test]
    fn parents_are_flattened_before_scaling_and_a_missing_parent_is_refused() {
        let base: String = format!("{SHAPE_DIR}Enemy_A_Tgt_1{SHAPE_EXT}");
        let mid: String = format!("{SHAPE_DIR}Enemy_A_Tgt_2{SHAPE_EXT}");
        let child: Node = map(vec![(PARENT, Node::Str(pk::work(&mid))), ("Capsule", Node::Arr(vec![map(vec![("CenterA", xyz(0.0, 1.0, 0.0)), ("CenterB", xyz(0.0, 0.0, 0.0)), ("Radius", Node::F32(0.3))])]))]);
        let midn: Node = map(vec![(PARENT, Node::Str(pk::work(&base))), ("AutoCalc", map(vec![("Volume", Node::F32(1.0))]))]);
        let es: Vec<Entry> = vec![Entry { name: base.clone(), data: capsule() }, Entry { name: mid.clone(), data: bytes(midn) }];
        let y: Byml = Byml::parse(&scaled_shape(&es, "child", &bytes(child.clone()), 2.0).unwrap()).unwrap();
        assert!(y.root.get(PARENT).is_none());
        assert_eq!(first(&y, "Capsule").get("Radius"), Some(&Node::F32(0.6)));
        assert_eq!(first(&y, "Capsule").get("CenterA").and_then(|v| v.get("Y")), Some(&Node::F32(2.0)));
        let a: &Node = y.root.get("AutoCalc").unwrap();
        assert_eq!(a.get("Volume"), Some(&Node::F32(8.0)));
        assert_eq!(a.get("Max").and_then(|v| v.get("X")), Some(&Node::F32(2.0)));
        let err: String = scaled_shape(&es[1..], "child", &bytes(child), 2.0).unwrap_err().to_string();
        assert!(err.contains("not in the pack"), "{err}");
        let mut lo: Node = map(vec![("A", map(vec![("X", Node::F32(1.0)), ("Y", Node::F32(2.0))])), ("L", Node::Arr(vec![Node::F32(1.0), Node::F32(2.0)]))]);
        merge(&mut lo, &map(vec![("A", map(vec![("Y", Node::F32(5.0))])), ("L", Node::Arr(vec![Node::F32(9.0)])), ("N", Node::Bool(true))]));
        assert_eq!(lo, map(vec![("A", map(vec![("X", Node::F32(1.0)), ("Y", Node::F32(5.0))])), ("L", Node::Arr(vec![Node::F32(9.0)])), ("N", Node::Bool(true))]));
    }

    #[test]
    fn shape_names_replace_the_kind_with_the_copy() {
        let p: String = format!("{SHAPE_DIR}Enemy_Stalfos_Tgt_0{SHAPE_EXT}");
        assert_eq!(shape_name("Enemy_C_XS_Stalfos", "Enemy_Stalfos", &p), Some(format!("{SHAPE_DIR}Enemy_C_XS_Stalfos_Tgt_0{SHAPE_EXT}")));
        assert_eq!(shape_name("Enemy_C_L_X", "Enemy_Y", &format!("{SHAPE_DIR}Enemy_Dummy_Body{SHAPE_EXT}")), Some(format!("{SHAPE_DIR}Enemy_C_L_X_Enemy_Dummy_Body{SHAPE_EXT}")));
        assert_eq!(shape_name("Enemy_C_L_X", "Enemy_X", &format!("{SHAPE_DIR}Enemy_X{SHAPE_EXT}")), Some(format!("{SHAPE_DIR}Enemy_C_L_X{SHAPE_EXT}")));
        assert_eq!(shape_name("X", "Y", "Phive/Other/A.bgyml"), None);
    }

    #[test]
    fn the_physics_chain_is_flattened_and_rewritten_to_scaled_copies() {
        let shape: String = format!("{SHAPE_DIR}Enemy_A_Tgt_0{SHAPE_EXT}");
        let common: String = set_file("Enemy_Common");
        let set: Node = map(vec![(PARENT, Node::Str(pk::work(&common))), (SHAPES_KEY, Node::Arr(vec![map(vec![("FilePath", Node::Str(pk::work(&shape))), ("Name", Node::Str("Tgt".to_string()))]), map(vec![("FilePath", Node::Str(pk::work(&shape))), ("Name", Node::Str("Tgt2".to_string()))])]))]);
        let phys: Node = map(vec![(PARENT, Node::Str("Work/Component/Physics/ProjectBase.engine__component__PhysicsParam.gyml".to_string())), (SET_KEY, Node::Str(pk::work(&set_file("Enemy_A"))))]);
        let es: Vec<Entry> = vec![
            Entry { name: shape.clone(), data: capsule() },
            Entry { name: common.clone(), data: bytes(map(vec![("ClothReactionDefault", Node::Str("Work/x.gyml".to_string()))])) },
            Entry { name: set_file("Enemy_A"), data: bytes(set) },
            Entry { name: physics_file("Enemy_A"), data: bytes(phys) },
        ];
        let out: Vec<Entry> = physics_entries(&es, "Enemy_A", "Enemy_C_XL_A", &physics_file("Enemy_A"), 2.0).unwrap();
        assert_eq!(out.iter().map(|e| e.name.as_str()).collect::<Vec<&str>>(), vec![format!("{SHAPE_DIR}Enemy_C_XL_A_Tgt_0{SHAPE_EXT}").as_str(), set_file("Enemy_C_XL_A").as_str(), physics_file("Enemy_C_XL_A").as_str()]);
        let s: Byml = Byml::parse(&entry(&out, &set_file("Enemy_C_XL_A")).unwrap().data).unwrap();
        assert!(s.root.get(PARENT).is_none());
        assert_eq!(s.root.get("ClothReactionDefault").and_then(Node::as_str), Some("Work/x.gyml"));
        for sh in s.root.get(SHAPES_KEY).and_then(Node::as_arr).unwrap() {
            let at: String = sh.get("FilePath").and_then(Node::as_str).and_then(unwork).unwrap();
            assert!(entry(&out, &at).is_some());
        }
        let p: Byml = Byml::parse(&entry(&out, &physics_file("Enemy_C_XL_A")).unwrap().data).unwrap();
        assert_eq!(p.root.get(SET_KEY).and_then(Node::as_str).and_then(unwork), Some(set_file("Enemy_C_XL_A")));
        assert!(p.root.get(PARENT).is_some());
        assert!(physics_entries(&es[1..], "Enemy_A", "C", &physics_file("Enemy_A"), 2.0).is_err());
        assert!(physics_entries(&[es[0].clone(), es[2].clone(), es[3].clone()], "Enemy_A", "C", &physics_file("Enemy_A"), 2.0).is_err());
    }

    #[test]
    fn a_new_file_with_a_parent_gets_at_least_the_parent_entry_plus_its_own_length() {
        let mut r: Rst = Rst { version: 1, name_len: 160, crc: Vec::new(), names: Vec::new() };
        r.set_size("Actor/A.engine__actor__ActorParam.bgyml", 12456).unwrap();
        let near: Vec<(String, usize)> = vec![("Actor/A.engine__actor__ActorParam.bgyml".to_string(), 5028)];
        let child: Byml = Byml { root: map(vec![(PARENT, Node::Str(pk::work("Actor/A.engine__actor__ActorParam.bgyml")))]), version: 7, big: false };
        let e: Entry = Entry { name: "Actor/Enemy_C_XL_A.engine__actor__ActorParam.bgyml".to_string(), data: child.write().unwrap() };
        assert_eq!(parent_of(&e).as_deref(), Some("Actor/A.engine__actor__ActorParam.bgyml"));
        let own: u32 = file_size(&r, &near, &e.name, e.data.len()).unwrap();
        let got: u32 = chain_size(&r, &near, &[], &e).unwrap();
        assert!(own < 12456);
        assert_eq!(got as u64, 12456 + rsizetable::align(e.data.len() as u64));
        let made: Vec<(String, u32)> = vec![("Actor/A.engine__actor__ActorParam.bgyml".to_string(), 40000)];
        assert_eq!(chain_size(&r, &near, &made, &e).unwrap() as u64, 40000 + rsizetable::align(e.data.len() as u64));
        let lone: Byml = Byml { root: map(vec![("Components", Node::Map(Vec::new()))]), version: 7, big: false };
        let f: Entry = Entry { name: "Actor/B.engine__actor__ActorParam.bgyml".to_string(), data: lone.write().unwrap() };
        assert_eq!(chain_size(&r, &near, &[], &f).unwrap(), file_size(&r, &near, &f.name, f.data.len()).unwrap());
        let orphan: Byml = Byml { root: map(vec![(PARENT, Node::Str(pk::work("Actor/Nowhere.engine__actor__ActorParam.bgyml")))]), version: 7, big: false };
        let o: Entry = Entry { name: "Actor/C.engine__actor__ActorParam.bgyml".to_string(), data: orphan.write().unwrap() };
        assert_eq!(chain_size(&r, &near, &[], &o).unwrap(), file_size(&r, &near, &o.name, o.data.len()).unwrap());
    }
}
