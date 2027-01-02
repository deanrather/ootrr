use std::fs;
use std::path::{Path as P, PathBuf as PB};

use ootrr_core::difficulty::{self, hazard_data as hd};
use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_core::modpack::{Host, Pack};
use ootrr_core::romfs::Romfs;
use ootrr_core::rsizetable::{self, Rst, TABLE_PATH};
use ootrr_core::staging::{self, Out};
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::hazards;
use crate::mat::V3;

pub const TRY_NAME: &str = "hazard-try";
const TRY_MOD_ID: &str = "local/hazard-try";
const TITLE_ID: &str = "0100000000000000";
const PREVIEW_OFFSET: f64 = 6.0;
const BLADE_SWEEP_RADIUS: f64 = 10.0;
const BLADE_PREVIEW_OFFSET: f64 = BLADE_SWEEP_RADIUS + 2.0;
const PREVIEW_LIFT: f64 = 0.5;
const BANC_HEADROOM: u32 = 512 * 1024;

#[derive(Clone, Debug)]
pub struct BuildResult {
    pub mod_dir: PB,
    pub files_written: usize,
    pub staged_ids: Vec<String>,
}

pub fn preview_spot(h: &hd::Hazard) -> V3 {
    match &h.kind {
        hd::HazardKind::GiantFireball { start, end, .. } => {
            let dx: f64 = f64::from(end[0] - start[0]);
            let dz: f64 = f64::from(end[2] - start[2]);
            let len: f64 = dx.hypot(dz);
            let (ox, oz): (f64, f64) = if len > 1e-4 { (-dz / len, dx / len) } else { (0.0, 1.0) };
            [f64::from(start[0]) + ox * PREVIEW_OFFSET, f64::from(start[1]) + PREVIEW_LIFT, f64::from(start[2]) + oz * PREVIEW_OFFSET]
        }
        hd::HazardKind::SlidingSpike { start, end, .. } => {
            let mx: f64 = (f64::from(start[0]) + f64::from(end[0])) * 0.5;
            let my: f64 = (f64::from(start[1]) + f64::from(end[1])) * 0.5;
            let mz: f64 = (f64::from(start[2]) + f64::from(end[2])) * 0.5;
            let dx: f64 = f64::from(end[0] - start[0]);
            let dz: f64 = f64::from(end[2] - start[2]);
            let len: f64 = dx.hypot(dz);
            let (ox, oz): (f64, f64) = if len > 1e-4 { (-dz / len, dx / len) } else { (0.0, 1.0) };
            [mx + ox * PREVIEW_OFFSET, my + PREVIEW_LIFT, mz + oz * PREVIEW_OFFSET]
        }
        hd::HazardKind::OrbitSpike { center, radius_x, radius_z, .. } => {
            let r: f64 = f64::from(radius_x.max(*radius_z)) + PREVIEW_OFFSET;
            [f64::from(center[0]), f64::from(center[1]) + PREVIEW_LIFT, f64::from(center[2]) + r]
        }
        hd::HazardKind::FlameWall { pos, yaw, .. } => {
            let y: f64 = f64::from(*yaw);
            [f64::from(pos[0]) + y.sin() * PREVIEW_OFFSET, f64::from(pos[1]) + PREVIEW_LIFT, f64::from(pos[2]) + y.cos() * PREVIEW_OFFSET]
        }
        hd::HazardKind::SpinningBlade { pos, .. } => {
            [f64::from(pos[0]), f64::from(pos[1]) + PREVIEW_LIFT, f64::from(pos[2]) + BLADE_PREVIEW_OFFSET]
        }
        hd::HazardKind::FireballStorm { area, size, radius, .. } => {
            let off: f64 = radius.map(f64::from).unwrap_or_else(|| f64::from(size[2].abs()) * 0.5) + PREVIEW_OFFSET;
            [f64::from(area[0]), f64::from(area[1]) + PREVIEW_LIFT, f64::from(area[2]) + off]
        }
        hd::HazardKind::RoamingVolvagia { center, scale, .. } => {
            let off: f64 = (10.0 * f64::from(*scale)).max(PREVIEW_OFFSET);
            [f64::from(center[0]), f64::from(center[1]) + PREVIEW_LIFT, f64::from(center[2]) + off]
        }
        hd::HazardKind::FloorSpikes { pos, yaw, scale, .. } => {
            let y: f64 = f64::from(*yaw);
            let off: f64 = 2.0 * f64::from(*scale) + 2.5;
            [f64::from(pos[0]) + y.sin() * off, f64::from(pos[1]) + PREVIEW_LIFT, f64::from(pos[2]) + y.cos() * off]
        }
    }
}

pub fn build_try_mod(game: &P, out_root: &P, hazards_list: &[hd::Hazard]) -> Res<BuildResult> {
    let sel: hd::Selection = hd::Selection {
        pct: 100,
        total: hazards_list.len(),
        hazards: hazards_list.to_vec(),
        dmt_boulders: false,
    };
    let mod_dir: PB = out_root.join(TRY_NAME);
    if mod_dir.exists() {
        fs::remove_dir_all(&mod_dir)?;
    }
    fs::create_dir_all(out_root)?;
    let pk: Pack = Pack::create_for(out_root, TITLE_ID, TRY_NAME, Host::Longshot)?;
    let mut rf: Romfs = Romfs::open(game)?;
    let outs: Vec<Out> = difficulty::stage_hazards(&mut rf, &|_: &str| None, &sel)?;
    let mut rst: Option<Rst> = Some(rsizetable::load(&mut rf)?);
    let mut files_written: usize = 0;
    for o in &outs {
        pk.write_romfs(&o.path, &o.z)?;
        files_written += 1;
        if let Some(t) = rst.as_mut() {
            staging::grow_out(&mut rf, t, o)?;
            if o.path.starts_with("Banc/")
                && o.path.ends_with(".bcett.byml.zs")
                && let Some(cur) = t.get(&o.path)
            {
                let padded: u32 = cur.saturating_add(BANC_HEADROOM);
                t.set_size(&o.path, padded)?;
            }
        }
    }
    let (extra, _): (usize, Vec<String>) = difficulty::write_hazard_packs(&mut rf, &pk, &mut rst, &sel)?;
    files_written += extra;
    if let Some(t) = rst.as_ref() {
        pk.write_romfs(TABLE_PATH, &t.to_zs()?)?;
        files_written += 1;
    }
    fs::write(pk.root.join("mod.toml"), format!("id = \"{TRY_MOD_ID}\"\nname = \"{TRY_NAME}\"\n"))?;
    fs::write(pk.root.join("preset.json"), "{\"skip_intro\":true,\"skip_cutscenes\":\"all\",\"faster_chests\":true}\n")?;
    let staged_ids: Vec<String> = hazards_list.iter().map(|h| h.id.clone()).collect();
    Ok(BuildResult { mod_dir: pk.root, files_written, staged_ids })
}

pub fn resolve_hazards(file_path: Option<&P>, map: &str, req: &Json) -> Hr<(Vec<hd::Hazard>, Option<hd::Hazard>)> {
    let selected_id: Option<&str> = body::opt_text(req, "id")?.filter(|s| !s.is_empty());
    let only_selected: bool = req.get("only_selected").and_then(Json::as_bool).unwrap_or(false);
    let mut raw_items: Vec<Json> = if let Some(arr) = req.get("hazards").and_then(Json::as_arr) {
        arr.to_vec()
    } else if let Some(fp) = file_path
        && fp.is_file()
    {
        let listed: Json = hazards::list(fp, Some(map))?;
        listed.get("hazards").and_then(Json::as_arr).map(<[Json]>::to_vec).unwrap_or_default()
    } else {
        Vec::new()
    };
    if let Some(draft) = req.get("hazard") {
        if !matches!(draft, Json::Obj(_)) {
            return Err(Fail::bad("hazard must be an object"));
        }
        let draft_id: Option<&str> = draft.get("id").and_then(Json::as_str);
        if let Some(did) = draft_id {
            if let Some(slot) = raw_items.iter_mut().find(|x| x.get("id").and_then(Json::as_str) == Some(did)) {
                *slot = draft.clone();
            } else {
                raw_items.push(draft.clone());
            }
        } else {
            raw_items.push(draft.clone());
        }
    }
    if raw_items.is_empty() {
        return Err(Fail::new(404, &format!("no hazards found for map {map}")));
    }
    let doc_text: String = hazards::format_doc(hd::VERSION, &raw_items);
    let parsed: hd::HazardData = hd::parse(&doc_text).map_err(|e| Fail::bad(&e.to_string()))?;
    let selected: Option<hd::Hazard> = match selected_id {
        Some(id) => Some(
            parsed
                .hazards
                .iter()
                .find(|h| h.id == id)
                .cloned()
                .ok_or_else(|| Fail::new(404, &format!("selected hazard {id} not found on {map}")))?,
        ),
        None => parsed.hazards.first().cloned(),
    };
    let to_stage: Vec<hd::Hazard> = if only_selected {
        selected.iter().cloned().collect()
    } else {
        parsed.hazards
    };
    Ok((to_stage, selected))
}

fn hazard_target(h: &hd::Hazard) -> V3 {
    match &h.kind {
        hd::HazardKind::GiantFireball { start, .. } => [f64::from(start[0]), f64::from(start[1]), f64::from(start[2])],
        hd::HazardKind::SlidingSpike { start, end, .. } => [
            (f64::from(start[0]) + f64::from(end[0])) * 0.5,
            (f64::from(start[1]) + f64::from(end[1])) * 0.5,
            (f64::from(start[2]) + f64::from(end[2])) * 0.5,
        ],
        hd::HazardKind::OrbitSpike { center, .. } => [f64::from(center[0]), f64::from(center[1]), f64::from(center[2])],
        hd::HazardKind::FlameWall { pos, .. } => [f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])],
        hd::HazardKind::SpinningBlade { pos, .. } => [f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])],
        hd::HazardKind::FireballStorm { area, .. } => [f64::from(area[0]), f64::from(area[1]), f64::from(area[2])],
        hd::HazardKind::RoamingVolvagia { center, .. } => [f64::from(center[0]), f64::from(center[1]), f64::from(center[2])],
        hd::HazardKind::FloorSpikes { pos, .. } => [f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])],
    }
}

pub fn preview_yaw(h: &hd::Hazard, spot: V3) -> f64 {
    let tgt: V3 = hazard_target(h);
    let dx: f64 = tgt[0] - spot[0];
    let dz: f64 = tgt[2] - spot[2];
    if dx.hypot(dz) > 1e-4 { dx.atan2(dz).to_degrees() } else { 0.0 }
}

pub fn preview_pose(h: &hd::Hazard) -> (V3, f64) {
    if let Some(pt) = h.playtest {
        return ([f64::from(pt.pos[0]), f64::from(pt.pos[1]), f64::from(pt.pos[2])], f64::from(pt.yaw));
    }
    let spot: V3 = preview_spot(h);
    (spot, preview_yaw(h, spot))
}

pub fn round_yaw(yaw: f64) -> f64 {
    let r: f64 = (yaw * 100.0).round() / 100.0;
    if r == 0.0 { 0.0 } else { r }
}

pub fn age_for_map(map: &str) -> &'static str {
    if map.ends_with("_Child")
        || matches!(
            map,
            "InsideTheDekuTree" | "DodongosCavern" | "InsideJabuJabusBelly" | "BottomOfTheWell"
        )
    {
        "child"
    } else {
        "adult"
    }
}

pub fn round_spot(spot: V3) -> Json {
    Json::Arr(
        spot.iter()
            .map(|v| {
                let r: f64 = (v * 100.0).round() / 100.0;
                Json::Num(if r == 0.0 { 0.0 } else { r })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use ootrr_core::json as jn;

    use super::*;

    fn draft_hazard() -> Json {
        jn::parse(
            r#"{
              "id": "draft_flame_wall",
              "kind": "flame_wall",
              "map": "SpiritTemple",
              "room": 0,
              "can_be_used": false,
              "cannot_be_used_reason": "untested draft",
              "pos": [0.0, 100.25, -4.0],
              "yaw": 0.0
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn preview_spot_offsets_link_away_from_hazard() {
        let req: Json = Json::obj().with("map", "SpiritTemple".into()).with("hazard", draft_hazard());
        let (list, sel): (Vec<hd::Hazard>, Option<hd::Hazard>) = resolve_hazards(None, "SpiritTemple", &req).unwrap();
        assert_eq!(list.len(), 1);
        let spot: V3 = preview_spot(sel.as_ref().unwrap());
        assert!((spot[0] - 0.0).abs() < 1e-6);
        assert!((spot[1] - 100.75).abs() < 1e-6);
        assert!((spot[2] - 2.0).abs() < 1e-6);
    }

    #[test]
    fn preview_spot_flame_wall_at_45_deg_is_perpendicular_to_wall() {
        let yaw: f32 = std::f32::consts::FRAC_PI_4;
        let h: hd::Hazard = hd::Hazard {
            id: "fw45".to_string(),
            maps: vec!["SpiritTemple".to_string()],
            dir: None,
            room: Some(0),
            can_be_used: true,
            cannot_be_used_reason: None,
            note: None,
            playtest: None,
            kind: hd::HazardKind::FlameWall { pos: [10.0, 20.0, 30.0], yaw, fake: false },
        };
        let spot: V3 = preview_spot(&h);
        let dx: f64 = spot[0] - 10.0;
        let dz: f64 = spot[2] - 30.0;
        let y: f64 = f64::from(yaw);
        assert!((dx - y.sin() * PREVIEW_OFFSET).abs() < 1e-5);
        assert!((dz - y.cos() * PREVIEW_OFFSET).abs() < 1e-5);
        assert!((spot[1] - 20.5).abs() < 1e-5);
        let dot_tangent: f64 = dx * y.cos() + dz * (-y.sin());
        assert!(dot_tangent.abs() < 1e-5);
    }

    #[test]
    fn preview_spot_floor_spikes_at_90_deg_clears_rotated_box() {
        let yaw: f32 = std::f32::consts::FRAC_PI_2;
        for scale in [1.0_f32, 2.0_f32] {
            let h: hd::Hazard = hd::Hazard {
                id: "sp90".to_string(),
                maps: vec!["ShadowTemple".to_string()],
                dir: None,
                room: Some(0),
                can_be_used: true,
                cannot_be_used_reason: None,
                note: None,
                playtest: None,
                kind: hd::HazardKind::FloorSpikes { pos: [0.0, 10.0, 0.0], yaw, scale },
            };
            let spot: V3 = preview_spot(&h);
            let s: f64 = f64::from(scale);
            let expected_x: f64 = 2.0 * s + 2.5;
            assert!((spot[0] - expected_x).abs() < 1e-5);
            assert!((spot[1] - 10.5).abs() < 1e-5);
            assert!(spot[2].abs() < 1e-5);
            assert!(spot[0] > 2.0 * s);
        }
    }

    #[test]
    fn preview_yaw_faces_back_toward_hazard_and_recipe_uses_direct_spot() {
        let fw: hd::Hazard = hd::Hazard {
            id: "fw0".to_string(),
            maps: vec!["SpiritTemple".to_string()],
            dir: None,
            room: Some(0),
            can_be_used: true,
            cannot_be_used_reason: None,
            note: None,
            playtest: None,
            kind: hd::HazardKind::FlameWall { pos: [0.0, 100.0, 0.0], yaw: 0.0, fake: false },
        };
        let fw_spot: V3 = preview_spot(&fw);
        assert!((preview_yaw(&fw, fw_spot).abs() - 180.0).abs() < 1e-5);

        let sp: hd::Hazard = hd::Hazard {
            id: "sp90".to_string(),
            maps: vec!["ShadowTemple".to_string()],
            dir: None,
            room: Some(0),
            can_be_used: true,
            cannot_be_used_reason: None,
            note: None,
            playtest: None,
            kind: hd::HazardKind::FloorSpikes { pos: [0.0, 10.0, 0.0], yaw: std::f32::consts::FRAC_PI_2, scale: 1.0 },
        };
        let sp_spot: V3 = preview_spot(&sp);
        assert!((preview_yaw(&sp, sp_spot) + 90.0).abs() < 1e-5);

        assert_eq!(age_for_map("HyruleField_Child"), "child");
        assert_eq!(age_for_map("InsideTheDekuTree"), "child");
        assert_eq!(age_for_map("SpiritTemple"), "adult");
        assert_eq!(age_for_map("HyruleField_Adult"), "adult");
    }

    #[test]
    fn preview_pose_uses_custom_playtest_and_falls_back_to_auto() {
        let mut fw: hd::Hazard = hd::Hazard {
            id: "fw_pt".to_string(),
            maps: vec!["SpiritTemple".to_string()],
            dir: None,
            room: Some(0),
            can_be_used: true,
            cannot_be_used_reason: None,
            note: None,
            playtest: Some(hd::PlaytestSpot { pos: [12.5, 101.0, -3.5], yaw: 45.0 }),
            kind: hd::HazardKind::FlameWall { pos: [0.0, 100.0, 0.0], yaw: 0.0, fake: false },
        };
        let (custom_spot, custom_yaw): (V3, f64) = preview_pose(&fw);
        assert_eq!(custom_spot, [12.5, 101.0, -3.5]);
        assert_eq!(custom_yaw, 45.0);

        fw.playtest = None;
        let (auto_spot, auto_yaw): (V3, f64) = preview_pose(&fw);
        assert_eq!(auto_spot, preview_spot(&fw));
        assert!((auto_yaw - preview_yaw(&fw, auto_spot)).abs() < 1e-6);
    }

    #[test]
    fn build_try_mod_stages_draft_hazard_when_romfs_is_present() {
        let Some(root): Option<std::ffi::OsString> = std::env::var_os(crate::opts::ENV).filter(|r| !r.is_empty()) else {
            return;
        };
        let req: Json = Json::obj().with("map", "SpiritTemple".into()).with("hazard", draft_hazard());
        let (list, _): (Vec<hd::Hazard>, Option<hd::Hazard>) = resolve_hazards(None, "SpiritTemple", &req).unwrap();
        let out_root: PB = std::env::temp_dir().join(format!("ootrr-hazard-try-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out_root);
        let built: BuildResult = build_try_mod(&PB::from(root), &out_root, &list).unwrap();
        assert_eq!(built.staged_ids, vec!["draft_flame_wall"]);
        assert!(built.files_written >= 2);
        assert!(built.mod_dir.join("mod.toml").is_file());
        assert!(built.mod_dir.join("romfs").join(TABLE_PATH).is_file());
        let _ = fs::remove_dir_all(&out_root);
    }

    #[test]
    fn preview_spot_spinning_blade_clears_10m_sweep_radius() {
        let h: hd::Hazard = hd::Hazard {
            id: "gtg_blade".to_string(),
            maps: vec!["GerudoTrainingGround".to_string()],
            dir: None,
            room: Some(3),
            can_be_used: true,
            cannot_be_used_reason: None,
            note: None,
            playtest: None,
            kind: hd::HazardKind::SpinningBlade { pos: [-2.1, 99.25, -8.77], speed: 55.0 },
        };
        let spot: V3 = preview_spot(&h);
        let dx: f64 = spot[0] - (-2.1);
        let dz: f64 = spot[2] - (-8.77);
        let dist: f64 = dx.hypot(dz);
        assert!(dist >= 12.0 - 1e-5, "expected >= 12.0m, got {dist}");
        assert!(dist > 10.0);
        assert!((spot[1] - 99.75).abs() < 1e-5);
    }
}
