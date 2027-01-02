use std::collections::{BTreeMap as BM, HashMap as HM};

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::vec3;
use crate::difficulty::extras::{gyaml, pos};
use crate::error::Res;
use crate::geom::mat::V3;
use crate::geom::mesh::{self, height, Sheet, Tri};
use crate::romfs::Romfs;

const WATERS: [&str; 5] = ["WaterPlane", "HrlField_Swamp", "HrlField_ZoraRiver", "RiverRail", "PoisonBog"];
const EFFECT: &str = "EftLoc_";

struct Pool {
    tris: Vec<Tri>,
    lo: [f64; 2],
    hi: [f64; 2],
}

#[derive(Default)]
pub(crate) struct Pools(Vec<Pool>);

fn wide(v: [f32; 3]) -> V3 {
    v.map(f64::from)
}

fn model(row: &Node) -> Option<String> {
    let text = |k: &str| row.get(k).and_then(Node::as_str).filter(|s| !s.is_empty());
    Some(format!("Model/{}.{}.bfres.zs", text("ModelProjectName")?, text("FmdbName")?))
}

impl Pools {
    pub(crate) fn read(rf: &mut Romfs, info: &HM<&str, &Node>, files: &[Byml]) -> Res<Pools> {
        let mut sheets: BM<String, Option<Sheet>> = BM::new();
        let mut out: Pools = Pools::default();
        for a in files.iter().filter_map(|y| y.root.get("Actors").and_then(Node::as_arr)).flatten() {
            let n: &str = gyaml(a);
            if n.starts_with(EFFECT) || !WATERS.iter().any(|w| n.contains(w)) {
                continue;
            }
            let (Some(at), Some(path)) = (pos(a), info.get(n).and_then(|r| model(r))) else {
                continue;
            };
            if !sheets.contains_key(&path) {
                let s: Option<Sheet> = match rf.read_opt(&path)? {
                    Some(z) => Some(mesh::sheet(&rf.zs.decompress(&z)?)?),
                    None => None,
                };
                sheets.insert(path.clone(), s);
            }
            if let Some(Some(s)) = sheets.get(&path) {
                let turn: V3 = vec3(a, "Rotate").map_or([0.0; 3], wide);
                let size: V3 = vec3(a, "Scale").map_or([1.0; 3], wide);
                out.push(mesh::world(wide(at), turn, size, s));
            }
        }
        Ok(out)
    }

    fn push(&mut self, tris: Vec<Tri>) {
        let lo: [f64; 2] = [0, 2].map(|k| tris.iter().flatten().map(|p| p[k]).fold(f64::MAX, f64::min));
        let hi: [f64; 2] = [0, 2].map(|k| tris.iter().flatten().map(|p| p[k]).fold(f64::MIN, f64::max));
        self.0.push(Pool { tris, lo, hi });
    }

    pub(crate) fn depth(&self, p: [f32; 3]) -> f64 {
        let [x, y, z]: V3 = wide(p);
        self.0
            .iter()
            .filter(|w| x >= w.lo[0] && x <= w.hi[0] && z >= w.lo[1] && z <= w.hi[1])
            .flat_map(|w| w.tris.iter().filter_map(|t| height(t, x, z)))
            .map(|top| top - y)
            .fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_floor_below_a_water_surface_is_wet_and_floor_beside_or_above_it_is_dry() {
        let mut w: Pools = Pools::default();
        w.push(vec![[[0.0, 5.0, 0.0], [10.0, 5.0, 0.0], [0.0, 5.0, 10.0]]]);
        assert!((w.depth([2.0, 3.0, 2.0]) - 2.0).abs() < 1e-6);
        assert_eq!(w.depth([2.0, 6.0, 2.0]), 0.0);
        assert_eq!(w.depth([9.0, 3.0, 9.0]), 0.0);
        assert_eq!(w.depth([-1.0, 3.0, 2.0]), 0.0);
        assert_eq!(Pools::default().depth([0.0; 3]), 0.0);
    }
}
