use crate::byml::Node;
use crate::pickup_pack::rows::VARIATION;
use crate::soul_model::FMAB_ROW;
use crate::tex::shift::luma;

pub const FMAB: &str = "Fmab";
pub const ANIMATION_RESOURCES: &str = "AnimationResources";
pub const MODEL_PROJECT: &str = "ModelProjectName";
pub const LARGE_CHEST: &str = "Obj_TBox_A_02";
pub const LARGE_CHEST_ANIM: &str = "Obj_TBox_A_02_Animation";
pub const LARGE_CHEST_CLIP: &str = "Obj_TBox_A_02_Color";
pub const FLYING_POT: &str = "Enemy_FlyingPot";
pub const FLYING_POT_CLIP: &str = "Enemy_FlyingPot_Color";
pub const ATLAS_SIDE: f32 = 512.0;
const SHADE: f32 = 0.35;
const SHINE: f32 = 1.10;
const WOOD_FROM: f32 = 26.0;
const WOOD_SPAN: f32 = 36.0;

pub const CROSSBEAM_ISLANDS: &[&[(f32, f32)]] = &[
    &[(309., 370.), (310., 256.), (316., 246.), (331., 247.), (345., 252.), (351., 375.), (340., 379.), (316., 379.)],
    &[(425., 392.), (429., 277.), (438., 272.), (450., 273.), (466., 280.), (473., 396.), (468., 401.), (436., 401.)],
];

pub fn on_crossbeam(u: f32, v: f32) -> bool {
    let (x, y): (f32, f32) = (u * ATLAS_SIDE, v * ATLAS_SIDE);
    CROSSBEAM_ISLANDS.iter().any(|polygon| polygon.iter().zip(polygon.iter().cycle().skip(1)).all(|(&(ax, ay), &(bx, by))| (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0))
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct Finish {
    pub colors: [Option<[u8; 3]>; 2],
}

impl Finish {
    pub fn painted(self) -> bool {
        self.colors.iter().any(Option::is_some)
    }

    pub fn paint(self, pixel: [u8; 3], accent: bool) -> [u8; 3] {
        let Some(rgb) = self.colors[usize::from(accent)] else {
            return pixel;
        };
        let light: f32 = luma(pixel.map(|v| f32::from(v) / 255.0));
        rgb.map(|channel| (f32::from(channel) * (SHADE + SHINE * light)).min(255.0) as u8)
    }

    pub fn chest(self, pixel: [u8; 3]) -> [u8; 3] {
        let [r, _, b]: [u8; 3] = pixel;
        let wood: f32 = ((f32::from(r.saturating_sub(b)) - WOOD_FROM) / WOOD_SPAN).clamp(0.0, 1.0);
        let (body, trim): ([u8; 3], [u8; 3]) = (self.paint(pixel, false), self.paint(pixel, true));
        std::array::from_fn(|i| (wood * f32::from(body[i]) + (1.0 - wood) * f32::from(trim[i])) as u8)
    }
}

pub fn material_animation(fmdb: &str) -> Option<(&'static str, &'static str)> {
    match fmdb {
        LARGE_CHEST => Some((LARGE_CHEST_ANIM, LARGE_CHEST_CLIP)),
        FLYING_POT => Some((FLYING_POT, FLYING_POT_CLIP)),
        _ => None,
    }
}

pub fn remap_material_animation(node: &mut Node, project: (&str, &str), clip: (&str, &str)) -> usize {
    let remap = |path: &str| -> String { path.replace(project.0, project.1).replace(clip.0, clip.1) };
    let mut changed: usize = 0;
    if let Some(name) = node.get(FMAB_ROW).and_then(Node::as_str).map(remap) {
        changed += usize::from(node.get(FMAB_ROW).and_then(Node::as_str) != Some(name.as_str()));
        node.set(FMAB_ROW, Node::Str(name));
    }
    if let Some(variants) = node.get_mut(VARIATION).and_then(Node::as_arr_mut) {
        for variant in variants {
            if let Some(path) = variant.get(FMAB).and_then(Node::as_str).map(remap) {
                changed += usize::from(variant.get(FMAB).and_then(Node::as_str) != Some(path.as_str()));
                variant.set(FMAB, Node::Str(path));
            }
        }
    }
    changed
}

pub fn remap_animation_resource(node: &mut Node, source: &str, target: &str) -> usize {
    let mut changed: usize = 0;
    if let Some(resources) = node.get_mut(ANIMATION_RESOURCES).and_then(Node::as_arr_mut) {
        for resource in resources {
            if resource.get(MODEL_PROJECT).and_then(Node::as_str) == Some(source) {
                resource.set(MODEL_PROJECT, Node::Str(target.to_string()));
                changed += 1;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Node {
        Node::Str(s.to_string())
    }

    fn map(rows: &[(&str, Node)]) -> Node {
        Node::Map(rows.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())
    }

    #[test]
    fn finish_clamps_highlights_and_blends_between_chest_tones() {
        let finish: Finish = Finish { colors: [Some([255, 0, 0]), Some([0, 0, 255])] };
        assert!(finish.painted() && !Finish::default().painted());
        assert_eq!(finish.paint([255; 3], false), [255, 0, 0]);
        assert_eq!(finish.paint([0; 3], false), [89, 0, 0]);
        assert_eq!(Finish::default().paint([7, 8, 9], true), [7, 8, 9]);
        assert_eq!(Finish { colors: [Some([1, 2, 3]), None] }.paint([7, 8, 9], true), [7, 8, 9]);
        for pixel in [[0; 3], [255; 3], [26, 0, 0], [0, 0, 255]] {
            assert_eq!(finish.chest(pixel), finish.paint(pixel, true));
        }
        for pixel in [[62, 0, 0], [255, 0, 0]] {
            assert_eq!(finish.chest(pixel), finish.paint(pixel, false));
        }
        let pixel: [u8; 3] = [44, 0, 0];
        assert_eq!(finish.chest(pixel), [finish.paint(pixel, false)[0] / 2, 0, finish.paint(pixel, true)[2] / 2]);
    }

    #[test]
    fn the_crossbeam_islands_hold_their_middles_and_nothing_between_or_outside() {
        for polygon in CROSSBEAM_ISLANDS {
            let n: f32 = polygon.len() as f32;
            let (x, y): (f32, f32) = (polygon.iter().map(|p| p.0).sum::<f32>() / n, polygon.iter().map(|p| p.1).sum::<f32>() / n);
            assert!(on_crossbeam(x / ATLAS_SIDE, y / ATLAS_SIDE), "{x} {y}");
            assert!(polygon.iter().all(|p| p.0 < ATLAS_SIDE && p.1 < ATLAS_SIDE));
        }
        for (x, y) in [(0.0, 0.0), (390.0, 320.0), (330.0, 240.0), (511.0, 511.0), (300.0, 320.0)] {
            assert!(!on_crossbeam(x / ATLAS_SIDE, y / ATLAS_SIDE), "{x} {y}");
        }
    }

    #[test]
    fn material_animations_follow_the_new_project_and_clip_and_leave_other_rows_alone() {
        let fmab = |project: &str, clip: &str| -> String { format!("Work/Model/{project}/{clip}.fmab") };
        let mut row: Node = map(&[
            (FMAB_ROW, text(&fmab(LARGE_CHEST_ANIM, LARGE_CHEST_CLIP))),
            (VARIATION, Node::Arr(vec![map(&[(FMAB, text(&fmab(LARGE_CHEST_ANIM, LARGE_CHEST_CLIP)))]), map(&[(FMAB, text("Work/Model/Other/Other_Color.fmab"))]), map(&[("Name", text("plain"))])])),
            ("Kept", text(LARGE_CHEST_CLIP)),
        ]);
        let (project, clip): (&str, &str) = ("Obj_TBox_K_02_Animation", "Obj_TBox_K_02_Color");
        assert_eq!(material_animation(LARGE_CHEST), Some((LARGE_CHEST_ANIM, LARGE_CHEST_CLIP)));
        assert_eq!(material_animation(FLYING_POT), Some((FLYING_POT, FLYING_POT_CLIP)));
        assert_eq!(material_animation("Obj_Pot_A_01"), None);
        assert_eq!(remap_material_animation(&mut row, (LARGE_CHEST_ANIM, project), (LARGE_CHEST_CLIP, clip)), 2);
        assert_eq!(row.get(FMAB_ROW).and_then(Node::as_str), Some(fmab(project, clip).as_str()));
        let variants: &[Node] = row.get(VARIATION).and_then(Node::as_arr).unwrap();
        assert_eq!(variants[0].get(FMAB).and_then(Node::as_str), Some(fmab(project, clip).as_str()));
        assert_eq!(variants[1].get(FMAB).and_then(Node::as_str), Some("Work/Model/Other/Other_Color.fmab"));
        assert!(variants[2].get(FMAB).is_none());
        assert_eq!(row.get("Kept").and_then(Node::as_str), Some(LARGE_CHEST_CLIP));
        assert_eq!(remap_material_animation(&mut row, (LARGE_CHEST_ANIM, project), (LARGE_CHEST_CLIP, clip)), 0);
        assert_eq!(remap_material_animation(&mut map(&[("Kept", text("x"))]), (LARGE_CHEST_ANIM, project), (LARGE_CHEST_CLIP, clip)), 0);
        let mut pot: Node = map(&[(VARIATION, Node::Arr(vec![map(&[(FMAB, text(&fmab(FLYING_POT, FLYING_POT_CLIP)))])]))]);
        assert_eq!(remap_material_animation(&mut pot, (FLYING_POT, "Enemy_FlyinKPot"), (FLYING_POT_CLIP, "Enemy_FlyinKPot_Color")), 1);
        assert_eq!(pot.get(VARIATION).and_then(Node::as_arr).unwrap()[0].get(FMAB).and_then(Node::as_str), Some(fmab("Enemy_FlyinKPot", "Enemy_FlyinKPot_Color").as_str()));
    }

    #[test]
    fn animation_resources_move_to_the_new_project_only_where_they_named_the_old_one() {
        let resource = |project: &str| -> Node { map(&[(MODEL_PROJECT, text(project)), ("IsRetarget", Node::Bool(false))]) };
        let mut row: Node = map(&[(ANIMATION_RESOURCES, Node::Arr(vec![resource(LARGE_CHEST_ANIM), resource("Obj_TBox_A"), resource(LARGE_CHEST_ANIM), map(&[("IsRetarget", Node::Bool(true))])])), (MODEL_PROJECT, text(LARGE_CHEST_ANIM))]);
        assert_eq!(remap_animation_resource(&mut row, LARGE_CHEST_ANIM, "Obj_TBox_K_02_Animation"), 2);
        let names: Vec<Option<&str>> = row.get(ANIMATION_RESOURCES).and_then(Node::as_arr).unwrap().iter().map(|r| r.get(MODEL_PROJECT).and_then(Node::as_str)).collect();
        assert_eq!(names, [Some("Obj_TBox_K_02_Animation"), Some("Obj_TBox_A"), Some("Obj_TBox_K_02_Animation"), None]);
        assert_eq!(row.get(MODEL_PROJECT).and_then(Node::as_str), Some(LARGE_CHEST_ANIM));
        assert_eq!(remap_animation_resource(&mut row, LARGE_CHEST_ANIM, "Obj_TBox_K_02_Animation"), 0);
        assert_eq!(remap_animation_resource(&mut text("x"), "a", "b"), 0);
    }
}
