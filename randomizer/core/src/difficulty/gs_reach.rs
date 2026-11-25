use crate::difficulty::ground::Ground;
use crate::error::{Error as E, Res};

pub const NEAR: f32 = 1.5;
pub const AROUND: f32 = 3.0;
pub const SWORD: f32 = 2.0;
pub const TOOL: f32 = 3.5;
pub const HIGHER: f32 = 1.0;
pub const STEP: f32 = 0.25;
pub const RAYS: i32 = 16;
pub const UP: f32 = 0.5;
pub const DOWN: f32 = 30.0;
pub const TOOLS: [&str; 4] = ["hookshot", "boomerang", "longshot", "ranged"];
pub const FREE: [&str; 4] = ["none", "night", "bombable", "hammer"];

pub fn lowest(g: &Ground, at: [f32; 3], r: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for k in 0..=(r / STEP) as i32 {
        let d: f32 = k as f32 * STEP;
        for j in 0..RAYS {
            let t: f32 = j as f32 * std::f32::consts::TAU / RAYS as f32;
            if let Some(f) = g.floor_near(at[0] + d * t.sin(), at[1], at[2] + d * t.cos(), UP, DOWN) {
                let h: f32 = at[1] - f.0;
                best = Some(best.map_or(h, |b: f32| b.min(h)));
            }
        }
    }
    best
}

pub fn check(g: &Ground, name: &str, needs: &[String], from: [f32; 3], to: [f32; 3]) -> Res<()> {
    let tool: bool = needs.iter().any(|n| TOOLS.contains(&n.as_str()));
    let free: bool = needs.iter().all(|n| FREE.contains(&n.as_str()));
    if tool {
        let h: Option<f32> = lowest(g, to, AROUND);
        if h.is_none() {
            return Err(E::Msg(format!("gold skulltula positions: {name} needs a tool to reach ({}), but there is no floor within {AROUND} m of its new spot to measure from", needs.join(", "))));
        }
        if let Some(h) = h.filter(|h| *h < TOOL) {
            return Err(E::Msg(format!("gold skulltula positions: {name} needs a tool to reach ({}), but its new spot is only {h:.1} m above a floor within {AROUND} m (at least {TOOL} m)", needs.join(", "))));
        }
        let was: Option<f32> = lowest(g, from, AROUND);
        if let (Some(h), Some(w)) = (h, was) {
            if h > w + HIGHER {
                return Err(E::Msg(format!("gold skulltula positions: {name}'s new spot is {h:.1} m above the floor, its old one {w:.1} m: a new spot may not be harder to reach than {HIGHER} m above the old")));
            }
        }
        return Ok(());
    }
    if free {
        let h: Option<f32> = lowest(g, to, NEAR);
        match h {
            Some(h) if h <= SWORD => {}
            Some(h) => return Err(E::Msg(format!("gold skulltula positions: {name} needs no tool to reach, but its new spot is {h:.1} m above the nearest floor within {NEAR} m (at most {SWORD} m)"))),
            None => return Err(E::Msg(format!("gold skulltula positions: {name} needs no tool to reach, but there is no floor within {NEAR} m of its new spot"))),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::ground::Mesh;

    fn flat() -> Ground {
        let verts: Vec<[f32; 3]> = vec![[-20.0, 0.0, -20.0], [20.0, 0.0, -20.0], [20.0, 0.0, 20.0], [-20.0, 0.0, 20.0]];
        Ground::build(&[Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }])
    }

    fn n(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_free_spot_must_be_within_sword_reach_of_a_floor() {
        let g: Ground = flat();
        assert!(check(&g, "a", &n(&["none"]), [0.0, 5.0, 0.0], [1.0, 1.0, 1.0]).is_ok());
        assert!(check(&g, "a", &n(&["night"]), [0.0, 5.0, 0.0], [1.0, 1.9, 1.0]).is_ok());
        assert!(check(&g, "a", &n(&["bombable"]), [0.0, 5.0, 0.0], [1.0, 2.6, 1.0]).unwrap_err().to_string().contains("at most"));
        assert!(check(&g, "a", &n(&["none"]), [0.0, 5.0, 0.0], [50.0, 1.0, 1.0]).unwrap_err().to_string().contains("no floor"));
    }

    #[test]
    fn a_tool_spot_must_be_out_of_reach_and_no_higher_than_the_old_one() {
        let g: Ground = flat();
        assert!(check(&g, "b", &n(&["hookshot", "boomerang"]), [0.0, 5.0, 0.0], [1.0, 5.5, 1.0]).is_ok());
        assert!(check(&g, "b", &n(&["hookshot"]), [0.0, 5.0, 0.0], [1.0, 2.0, 1.0]).unwrap_err().to_string().contains("at least"));
        assert!(check(&g, "b", &n(&["boomerang"]), [0.0, 5.0, 0.0], [1.0, 7.5, 1.0]).unwrap_err().to_string().contains("harder"));
        assert!(check(&g, "b", &n(&["boomerang", "night"]), [0.0, 5.0, 0.0], [50.0, 5.0, 1.0]).unwrap_err().to_string().contains("no floor"));
    }

    #[test]
    fn gimmick_classes_are_left_to_their_own_rules() {
        let g: Ground = flat();
        assert!(check(&g, "c", &n(&["soil-and-bugs"]), [0.0, 0.2, 0.0], [1.0, 9.0, 1.0]).is_ok());
    }
}
