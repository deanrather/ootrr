use crate::byml::Node;
use crate::colors::containers::{part_id, Tier, GROUPS};
use crate::colors::{Pick, Picks};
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

pub const POT_ALBEDOS: &str = "Rock_Pot_A_";
pub const STONE_CRATE_ALBEDO: &str = "Stone_BrokenBox_A_Alb";
pub const WOOD_CRATE_ALBEDO: &str = "Obj_BrokenBox_A_04_Alb";
pub const SHOULDER: std::ops::Range<f32> = 0.26..0.40;
pub const STONE_EDGE: f32 = 0.08;

pub fn accent(albedo: &str, u: f32, v: f32) -> bool {
    if albedo.starts_with(POT_ALBEDOS) {
        return SHOULDER.contains(&v);
    }
    match albedo {
        STONE_CRATE_ALBEDO => u.min(1.0 - u).min(v.min(1.0 - v)) < STONE_EDGE,
        WOOD_CRATE_ALBEDO => on_crossbeam(u, v),
        _ => false,
    }
}

pub fn group_of(project: &str) -> Option<&'static str> {
    match project {
        "Obj_Pot_A" => Some("pot"),
        "Obj_BrokenBox_A" => Some("crate"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Paints {
    pub groups: [[Finish; 2]; 3],
}

impl Paints {
    pub fn of(picks: &Picks) -> Paints {
        let rgb = |id: String| -> Option<[u8; 3]> {
            match picks.get(&id) {
                Some(Pick::Rgb(c)) => Some(*c),
                _ => None,
            }
        };
        Paints { groups: GROUPS.map(|(group, _, _)| Tier::ALL.map(|tier| Finish { colors: [false, true].map(|accent| rgb(part_id(group, tier, accent))) })) }
    }

    pub fn get(&self, group: &str, key: bool) -> Finish {
        GROUPS.iter().position(|g| g.0 == group).map_or(Finish::default(), |i| self.groups[i][usize::from(!key)])
    }

    pub fn of_project(&self, project: &str, key: bool) -> Finish {
        group_of(project).map_or(Finish::default(), |group| self.get(group, key))
    }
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
    fn feat_container_paints_read_only_set_colors_of_their_own_group_and_tier() {
        let mut picks: Picks = Picks::new();
        picks.insert(part_id("pot", Tier::Key, false), Pick::Rgb([1, 2, 3]));
        picks.insert(part_id("crate", Tier::Junk, true), Pick::Rgb([4, 5, 6]));
        picks.insert(part_id("chest", Tier::Key, true), Pick::Original);
        picks.insert("hair".to_string(), Pick::Rgb([7, 8, 9]));
        let paints: Paints = Paints::of(&picks);
        assert_eq!(paints.get("pot", true).colors, [Some([1, 2, 3]), None]);
        assert_eq!(paints.of_project("Obj_Pot_A", true), paints.get("pot", true));
        assert_eq!(paints.of_project("Obj_BrokenBox_A", false).colors, [None, Some([4, 5, 6])]);
        for unset in [paints.get("pot", false), paints.get("crate", true), paints.get("chest", true), paints.get("chest", false), paints.of_project("Obj_Plant_A", true), paints.get("bush", true)] {
            assert!(!unset.painted());
        }
        assert_eq!(Paints::of(&Picks::new()), Paints::default());
    }

    #[test]
    fn feat_the_accent_is_the_pot_shoulder_the_stone_rim_and_the_wood_crossbeam() {
        assert!(accent("Rock_Pot_A_Alb", 0.5, 0.3) && accent("Rock_Pot_A_05_Alb", 0.1, 0.39));
        assert!(!accent("Rock_Pot_A_Alb", 0.5, 0.25) && !accent("Rock_Pot_A_Alb", 0.5, 0.4));
        assert!(accent(STONE_CRATE_ALBEDO, 0.05, 0.5) && accent(STONE_CRATE_ALBEDO, 0.5, 0.95) && !accent(STONE_CRATE_ALBEDO, 0.5, 0.5));
        assert!(accent(WOOD_CRATE_ALBEDO, 330.0 / ATLAS_SIDE, 300.0 / ATLAS_SIDE) && !accent(WOOD_CRATE_ALBEDO, 0.1, 0.1));
        assert!(!accent("MT_Rock_LiftRock_A_01_Alb", 0.5, 0.3));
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
