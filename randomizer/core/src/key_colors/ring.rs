use crate::bombchu_bag::actor::{int, put3, same_int, vec3, RENDER_HEAP};
use crate::byml::Node;
use crate::error::{Error as E, Res};
use crate::fres::fill::{fill, rooms, Geo, Room};
use crate::fres::merge::{again, check, shift, squash, Merged};
use crate::fres::model;
use crate::fres::solid::{plate, torus, Mask};
use crate::fres::space::{euler, point, srt, Mat, ID};
use crate::pickup_pack::rows::{HEAP, HEAP_MARGIN};
use crate::romfs::Romfs;
use crate::tex::{bntx, surface};

pub const BONE: &str = "Skl_Root";
pub const KEYS: usize = 4;
pub const SPARE: usize = KEYS + 2;
pub const MIN: [f64; 3] = [-0.38, 0.0, -0.06];
pub const MAX: [f64; 3] = [0.38, 0.66, 0.06];
const ROUND: f64 = 0.2;
const WIRE: f64 = 0.022;
const MIDDLE: [f64; 3] = [0.0, 0.385, 0.0];
const SEAL_HALF: f64 = 0.115;
const SEAL_GAP: f64 = 0.006;
const SEAL_KEY: f64 = 0.5;
const SEAL_INSET: f64 = 0.03;
const SEAL_ANGLE: [f64; KEYS] = [-62.0, -21.0, 21.0, 62.0];
const SEAL_YAW: [f64; KEYS] = [28.0, -28.0, 28.0, -28.0];
const HOOPS: [(usize, usize); 15] = [(40, 10), (36, 8), (32, 8), (28, 8), (24, 8), (24, 6), (20, 6), (16, 6), (14, 5), (12, 5), (12, 4), (10, 4), (8, 4), (8, 3), (6, 3)];
const FINEST: usize = 48;
const COARSEST: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seal {
    pub dungeon: &'static str,
    pub file: &'static str,
    pub alpha: bool,
}

const fn sage(dungeon: &'static str, file: &'static str) -> Seal {
    Seal { dungeon, file, alpha: false }
}

pub const SEALS: [Seal; 7] = [
    sage("ForestTemple", "Tex/Dm_Symbol_SixSages_01_Forest_b_Fi.bntx.zs"),
    sage("FireTemple", "Tex/Dm_Symbol_SixSages_01_Fire_b_Fi.bntx.zs"),
    sage("WaterTemple", "Tex/Dm_Symbol_SixSages_01_Water_b_Fi.bntx.zs"),
    sage("ShadowTemple", "Tex/Dm_Symbol_SixSages_01_Shadow_b_Fi.bntx.zs"),
    sage("SpiritTemple", "Tex/Dm_Symbol_SixSages_01_Spirit_b_Fi.bntx.zs"),
    Seal { dungeon: "BottomOfTheWell", file: "UI/Tex/Icon/Armor_GlassTruth.bntx.zs", alpha: true },
    Seal { dungeon: "GerudoTrainingGround", file: "UI/Tex/Icon/Item_Token_Gerudo.bntx.zs", alpha: true },
];

pub fn seal_of(dungeon: &str) -> Option<&'static Seal> {
    SEALS.iter().find(|s| s.dungeon == dungeon)
}

pub fn mask(rf: &mut Romfs, dungeon: &str) -> Res<Mask> {
    let s: &Seal = seal_of(dungeon).ok_or_else(|| E::Msg(format!("keyrings: {dungeon} has no symbol")))?;
    let b: Vec<u8> = rf.read_zs(s.file)?;
    let ts: Vec<bntx::Tex> = bntx::parse(&b)?;
    let t: &bntx::Tex = ts.first().ok_or_else(|| E::Msg(format!("keyrings: {} holds no texture", s.file)))?;
    let (img, channel): (crate::tex::image::Img, usize) = if s.alpha { (surface::decode(&b, t)?, 3) } else { (surface::mask(&b, t)?, 0) };
    Mask::of(&img, channel).ok_or_else(|| E::Msg(format!("keyrings: the symbol in {} is empty, the game files differ", s.file)))
}
const CUT: f64 = 0.3;
const TIP: [f64; 3] = [0.005, 0.3, 0.0];
const BOW: [f64; 3] = [0.0, 0.44, 0.0];
const HOLE: [f64; 3] = [0.0, 0.445, 0.0];
const RING_SCALE: [f64; 3] = [1.35, 1.35, 1.1];
const RING_AT: [f64; 3] = [0.0, 0.447, 0.0];
const KEY_SCALE: f64 = 0.66;
const HANG: f64 = 0.3;
const SPREAD: [f64; KEYS] = [-0.0945, -0.0315, 0.0315, 0.0945];
const ROLL: [f64; KEYS] = [-30.0, -10.0, 10.0, 30.0];
const YAW: [f64; KEYS] = [30.0, -30.0, 30.0, -30.0];

#[derive(Debug, Clone)]
pub struct Ring {
    pub bytes: Vec<u8>,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

fn about(scale: [f64; 3], turn: [f64; 3], pivot: [f64; 3], to: [f64; 3]) -> Mat {
    let r: [[f64; 3]; 3] = euler(turn);
    let p: [f64; 3] = point(&srt(scale, r, [0.0; 3]), pivot);
    srt(scale, r, [to[0] - p[0], to[1] - p[1], to[2] - p[2]])
}

pub fn hoop() -> Mat {
    about(RING_SCALE, [0.0, 0.0, std::f64::consts::PI], BOW, RING_AT)
}

pub fn hung(i: usize) -> Mat {
    about([KEY_SCALE; 3], [0.0, YAW[i].to_radians(), ROLL[i].to_radians()], HOLE, [SPREAD[i], HANG, 0.0])
}

pub fn model(key: &[u8]) -> Res<Ring> {
    let bad = |what: &str, e: crate::error::Error| E::Msg(format!("keyrings: {what}: {e}"));
    let mut b: Vec<u8> = key.to_vec();
    if squash(&mut b, CUT, TIP).map_err(|e| bad("the key's bow cannot be cut from its shaft", e))? == 0 {
        return Err(E::Msg("keyrings: the key has no shaft below its bow, the game files differ".to_string()));
    }
    let (mut min, mut max): ([f64; 3], [f64; 3]) = shift(&mut b, &hoop(), BONE).map_err(|e| bad("the ring cannot be placed", e))?;
    for i in 0..KEYS {
        let m: Merged = again(&b, key, &hung(i), BONE, &format!("_{}", i + 1)).map_err(|e| bad("a key cannot be hung on the ring", e))?;
        for k in 0..3 {
            min[k] = min[k].min(m.min[k]);
            max[k] = max[k].max(m.max[k]);
        }
        b = m.bytes;
    }
    check(&b).map_err(|e| bad("the model fails its check", e))?;
    Ok(Ring { bytes: b, min, max })
}

pub fn swung(i: usize) -> Mat {
    let a: f64 = SEAL_ANGLE[i].to_radians();
    let reach: f64 = ROUND - SEAL_INSET;
    about([SEAL_KEY; 3], [0.0, SEAL_YAW[i].to_radians(), a], HOLE, [MIDDLE[0] + reach * a.sin(), MIDDLE[1] - reach * a.cos(), MIDDLE[2]])
}

fn levels(rs: &[Room], what: &str, tries: &dyn Fn(usize) -> Option<Geo>) -> Res<Vec<Geo>> {
    rs.iter()
        .map(|r| (0..).map_while(tries).find(|g| g.fits(*r)).ok_or_else(|| E::Msg(format!("keyrings: no {what} fits a level of {} vertices and {} triangles", r.verts, r.tris))))
        .collect()
}

pub fn sealed(key: &[u8], symbol: &Mask) -> Res<Ring> {
    let bad = |what: &str, e: crate::error::Error| E::Msg(format!("keyrings: {what}: {e}"));
    let name: String = model::read(key)?.shapes.first().map(|s| s.name.clone()).ok_or_else(|| E::Msg("keyrings: the key model has no shape".to_string()))?;
    let rs: Vec<Room> = rooms(key, &name).map_err(|e| bad("the key's shape cannot be refilled", e))?;
    let mut b: Vec<u8> = key.to_vec();
    let hoops: Vec<Geo> = levels(&rs, "ring", &|k| HOOPS.get(k).map(|(a, s)| torus(MIDDLE, ROUND, WIRE, *a, *s)))?;
    fill(&mut b, &name, &hoops).map_err(|e| bad("the ring cannot be drawn", e))?;
    for (tag, front) in [("_F", true), ("_B", false)] {
        b = again(&b, key, &ID, BONE, tag).map_err(|e| bad("the symbol cannot be added", e))?.bytes;
        let at: [f64; 3] = [MIDDLE[0], MIDDLE[1], if front { SEAL_GAP } else { -SEAL_GAP }];
        let faces: Vec<Geo> = levels(&rs, "symbol", &|k| (k + COARSEST <= FINEST).then(|| FINEST - k).map(|n| plate(symbol, n, at, SEAL_HALF * n as f64 / (n - 2) as f64, front)))?;
        if faces.iter().any(|g| g.tris.is_empty()) {
            return Err(E::Msg("keyrings: the symbol has no shape, the game files differ".to_string()));
        }
        fill(&mut b, &format!("{name}{tag}"), &faces).map_err(|e| bad("the symbol cannot be drawn", e))?;
    }
    let (mut min, mut max): ([f64; 3], [f64; 3]) = ([0, 1, 2].map(|k| MIDDLE[k] - ROUND - WIRE), [0, 1, 2].map(|k| MIDDLE[k] + ROUND + WIRE));
    (min[2], max[2]) = (MIDDLE[2] - WIRE, MIDDLE[2] + WIRE);
    for i in 0..KEYS {
        let m: Merged = again(&b, key, &swung(i), BONE, &format!("_{}", i + 1)).map_err(|e| bad("a key cannot be hung on the ring", e))?;
        for k in 0..3 {
            min[k] = min[k].min(m.min[k]);
            max[k] = max[k].max(m.max[k]);
        }
        b = m.bytes;
    }
    check(&b).map_err(|e| bad("the model fails its check", e))?;
    Ok(Ring { bytes: b, min, max })
}

pub fn row(r: &mut Node) -> Res<()> {
    let name: String = crate::pickup_pack::rows::id(r).unwrap_or("").to_string();
    let bad = || E::Msg(format!("keyrings: the actor row {name} has no model box"));
    let lo: [f64; 3] = vec3(r.get("ModelAabbMin")).ok_or_else(bad)?;
    let hi: [f64; 3] = vec3(r.get("ModelAabbMax")).ok_or_else(bad)?;
    r.set("ModelAabbMin", put3([0, 1, 2].map(|k| lo[k].min(MIN[k]))));
    r.set("ModelAabbMax", put3([0, 1, 2].map(|k| hi[k].max(MAX[k]))));
    if r.get(RENDER_HEAP).is_some() {
        r.set(RENDER_HEAP, same_int(r.get(RENDER_HEAP), int(r, RENDER_HEAP) * (SPARE as i64 + 1)));
    }
    if r.get(HEAP).is_some() {
        r.set(HEAP, same_int(r.get(HEAP), int(r, HEAP) + 2 * HEAP_MARGIN as i64));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fres::model::Model;
    use crate::key_colors::look::{model_file, SMALL_MATERIAL, SMALL_MODEL};

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    #[test]
    fn the_ring_is_the_key_s_bow_with_four_keys_and_one_material() {
        let Some(mut rf) = real() else { return };
        let key: Vec<u8> = rf.read_zs(&model_file(SMALL_MODEL, SMALL_MODEL)).unwrap();
        let r: Ring = model(&key).unwrap();
        let (old, new): (Model, Model) = (model::read(&key).unwrap(), model::read(&r.bytes).unwrap());
        assert_eq!((old.ns, old.nm, old.na), (1, 1, 1));
        assert_eq!((new.ns, new.nv, new.nm, new.na), (KEYS + 1, KEYS + 1, 1, 1));
        assert_eq!(model::mat_name(&r.bytes, &new, 0).unwrap(), SMALL_MATERIAL);
        let mut names: Vec<String> = new.shapes.iter().map(|s| s.name.clone()).collect();
        assert!(new.shapes.iter().all(|s| s.mat == 0));
        assert_eq!(names[1], format!("{}_1", names[0]));
        names.sort();
        names.dedup();
        assert_eq!(names.len(), KEYS + 1);
        for k in 0..3 {
            assert!(r.min[k] >= MIN[k] && r.max[k] <= MAX[k], "{:?} {:?}", r.min, r.max);
        }
        assert!(r.min[1] > 0.0 && r.max[1] > 0.6, "{:?} {:?}", r.min, r.max);
        assert!(r.bytes.windows(19).any(|w| w == b"LoadAttachAnim.flag"));
    }

    #[test]
    fn every_ring_dungeon_has_a_symbol_and_a_round_ring_around_it() {
        assert!(crate::key_rings::RINGS.iter().all(|r| seal_of(r.data).is_some()));
        assert_eq!(SEALS.len(), crate::key_rings::RINGS.len());
        assert!(seal_of("InsideGanonCastle").is_none());
        let Some(mut rf) = real() else { return };
        let key: Vec<u8> = rf.read_zs(&model_file(SMALL_MODEL, SMALL_MODEL)).unwrap();
        let old: Model = model::read(&key).unwrap();
        let mut sizes: Vec<usize> = Vec::new();
        for s in &SEALS {
            assert!(rf.has(s.file).unwrap(), "{}", s.file);
            let m: Mask = mask(&mut rf, s.dungeon).unwrap();
            let on: usize = m.v.iter().filter(|v| **v >= 0.5).count();
            assert!(m.w >= 100 && on * 10 > m.w * m.w && on * 10 < m.w * m.w * 9, "{} {} {on}", s.dungeon, m.w);
            let r: Ring = sealed(&key, &m).unwrap();
            let new: Model = model::read(&r.bytes).unwrap();
            assert_eq!((new.ns, new.nv, new.nm, new.na), (SPARE + 1, SPARE + 1, 1, 1), "{}", s.dungeon);
            let names: Vec<&str> = new.shapes.iter().map(|x| x.name.as_str()).collect();
            let base: &str = &old.shapes[0].name;
            assert_eq!(names, [base.to_string(), format!("{base}_F"), format!("{base}_B"), format!("{base}_1"), format!("{base}_2"), format!("{base}_3"), format!("{base}_4")]);
            for k in 0..3 {
                assert!(r.min[k] >= MIN[k] && r.max[k] <= MAX[k], "{} {:?} {:?}", s.dungeon, r.min, r.max);
            }
            assert!(r.min[1] > 0.0 && r.max[1] > 0.6, "{:?} {:?}", r.min, r.max);
            sizes.push(r.bytes.len());
        }
        assert!(sizes.iter().all(|n| *n == sizes[0]));
        let (a, b): (Mask, Mask) = (mask(&mut rf, "ForestTemple").unwrap(), mask(&mut rf, "FireTemple").unwrap());
        assert_ne!(sealed(&key, &a).unwrap().bytes, sealed(&key, &b).unwrap().bytes);
        assert!(mask(&mut rf, "InsideGanonCastle").is_err());
    }

    #[test]
    fn a_ring_row_gets_room_for_every_shape() {
        let Some(mut rf) = real() else { return };
        let y: crate::byml::Byml = rf.read_byml(crate::pickup_pack::rows::ACTOR_INFO).unwrap();
        let old: Node = crate::pickup_pack::rows::need(&y, "Item_Dungeon_SmallKey", crate::pickup_pack::rows::ACTOR_INFO).unwrap().clone();
        let mut r: Node = old.clone();
        row(&mut r).unwrap();
        assert_eq!(int(&r, HEAP), int(&old, HEAP) + 2 * HEAP_MARGIN as i64);
        assert!(vec3(r.get("ModelAabbMax")).unwrap()[1] >= MAX[1] as f32 as f64);
        assert!(vec3(r.get("ModelAabbMin")).unwrap()[0] <= MIN[0] as f32 as f64);
    }
}
