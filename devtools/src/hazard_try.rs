use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::process::{Command as Cmd, Output, Stdio};
use std::sync::{Arc, Mutex, MutexGuard as MG, PoisonError};
use std::thread;
use std::time::Duration as Dur;

use ootrr_core::difficulty::{self, hazard_data as hd};
use ootrr_core::error::Res;
use ootrr_core::json::{self as jn, Json};
use ootrr_core::modpack::{Host, Pack};
use ootrr_core::romfs::Romfs;
use ootrr_core::rsizetable::{self, Rst, TABLE_PATH};
use ootrr_core::staging::{self, Out};
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::hazards;
use crate::mat::V3;
use crate::warp;

const SPINUP: [&str; 3] = ["tools", "game", "spinup.py"];
const TRY_NAME: &str = "hazard-try";
const TRY_MOD_ID: &str = "local/hazard-try";
const TITLE_ID: &str = "0100000000000000";
const PREVIEW_OFFSET: f64 = 6.0;
const PREVIEW_LIFT: f64 = 0.5;
const WARP_WAIT: Dur = Dur::from_secs(120);

#[derive(Clone, Debug)]
pub struct BuildResult {
    pub mod_dir: PB,
    pub files_written: usize,
    pub staged_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TryState {
    Idle,
    Starting,
    Ready,
    Failed,
}

impl TryState {
    pub fn name(self) -> &'static str {
        match self {
            TryState::Idle => "idle",
            TryState::Starting => "starting",
            TryState::Ready => "ready",
            TryState::Failed => "failed",
        }
    }
}

struct Kept {
    state: TryState,
    text: String,
    map: String,
    selected_id: Option<String>,
    seq: u64,
}

struct Inner {
    kept: Mutex<Kept>,
    build_lock: Mutex<()>,
}

#[derive(Clone)]
pub struct Tracker(Arc<Inner>);

impl Default for Tracker {
    fn default() -> Tracker {
        Tracker::new()
    }
}

impl Tracker {
    pub fn new() -> Tracker {
        let kept: Kept = Kept {
            state: TryState::Idle,
            text: String::new(),
            map: String::new(),
            selected_id: None,
            seq: 0,
        };
        Tracker(Arc::new(Inner {
            kept: Mutex::new(kept),
            build_lock: Mutex::new(()),
        }))
    }

    fn kept(&self) -> MG<'_, Kept> {
        self.0.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn lock_build(&self) -> MG<'_, ()> {
        self.0.build_lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn status_json(&self) -> Json {
        let k: MG<'_, Kept> = self.kept();
        let sel: Json = k.selected_id.as_deref().map(Json::from).unwrap_or(Json::Null);
        Json::obj()
            .with("state", k.state.name().into())
            .with("text", k.text.as_str().into())
            .with("map", k.map.as_str().into())
            .with("selected_id", sel)
            .with("seq", Json::Int(k.seq as i64))
    }

    pub fn begin(&self, map: &str, selected_id: Option<&str>, text: &str) -> u64 {
        let mut k: MG<'_, Kept> = self.kept();
        k.seq += 1;
        k.state = TryState::Starting;
        k.text = text.to_string();
        k.map = map.to_string();
        k.selected_id = selected_id.map(str::to_string);
        k.seq
    }

    pub fn set_starting(&self, seq: u64, text: &str) {
        let mut k: MG<'_, Kept> = self.kept();
        if k.seq == seq {
            k.state = TryState::Starting;
            k.text = text.to_string();
        }
    }

    pub fn finish_ready(&self, seq: u64, text: &str) {
        let mut k: MG<'_, Kept> = self.kept();
        if k.seq == seq {
            k.state = TryState::Ready;
            k.text = text.to_string();
        }
    }

    pub fn finish_failed(&self, seq: u64, reason: &str) {
        let mut k: MG<'_, Kept> = self.kept();
        if k.seq == seq {
            k.state = TryState::Failed;
            k.text = format!("failed: {reason}");
        }
    }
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
            [f64::from(pos[0]), f64::from(pos[1]) + PREVIEW_LIFT, f64::from(pos[2]) + PREVIEW_OFFSET]
        }
        hd::HazardKind::FireballStorm { area, size, .. } => {
            let off: f64 = f64::from(size[2].abs()) * 0.5 + PREVIEW_OFFSET;
            [f64::from(area[0]), f64::from(area[1]) + PREVIEW_LIFT, f64::from(area[2]) + off]
        }
        hd::HazardKind::RoamingVolvagia { center, scale, .. } => {
            let off: f64 = (10.0 * f64::from(*scale)).max(PREVIEW_OFFSET);
            [f64::from(center[0]), f64::from(center[1]) + PREVIEW_LIFT, f64::from(center[2]) + off]
        }
        hd::HazardKind::FloorSpikes { pos, yaw, scale, .. } => {
            let y: f64 = f64::from(*yaw);
            let off: f64 = 4.56 * f64::from(*scale) + 2.0;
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

fn py_cmd(tools: &P, script: &[&str], args: &[&str]) -> Cmd {
    let mut c: Cmd = Cmd::new(crate::editor_live::python_bin());
    c.arg("-I")
        .arg(script.iter().fold(tools.to_path_buf(), |p, s| p.join(s)))
        .args(args)
        .current_dir(tools)
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        c.creation_flags(0x0800_0000 | 0x0000_0200);
    }
    c
}

fn pick_save(tools: &P, map: &str) -> String {
    let saves_dir: PB = tools.parent().unwrap_or(tools).join("tmp").join("saves");
    let fam: &str = warp::family(map);
    let mut cands: Vec<String> = Vec::new();
    if map == "SpiritTemple" {
        cands.push("spot-made-eh-spirit-r0".to_string());
        cands.push("spot-er-spirit".to_string());
    }
    cands.push(format!("spot-{map}"));
    cands.push(format!("spot-{fam}"));
    cands.push("spot-hf-center".to_string());
    cands.push("spot-temple-adult".to_string());
    cands.push("arsenal".to_string());
    for cand in cands {
        if saves_dir.join(&cand).is_dir() {
            return cand;
        }
    }
    "arsenal".to_string()
}

pub fn prepare_and_build(
    tracker: &Tracker,
    seq: u64,
    stop_tools: Option<&P>,
    game: &P,
    out_root: &P,
    hazards_list: &[hd::Hazard],
) -> Res<BuildResult> {
    let _guard: MG<'_, ()> = tracker.lock_build();
    if let Some(tools) = stop_tools {
        let _ = py_cmd(tools, &SPINUP, &["--stop", TRY_NAME]).output();
    }
    match build_try_mod(game, out_root, hazards_list) {
        Ok(res) => Ok(res),
        Err(e) => {
            tracker.finish_failed(seq, &e.to_string());
            Err(e)
        }
    }
}

fn last_non_empty(text: &str) -> Option<&str> {
    text.lines().rev().map(str::trim).find(|l| !l.is_empty())
}

fn run_spinup(tools: &P, mod_dir: &P, map: &str) -> Result<String, String> {
    let save: String = pick_save(tools, map);
    let mod_str: String = mod_dir.to_string_lossy().into_owned();
    let over: Option<String> = std::env::var("OOTRR_OVER_BUDGET").ok().filter(|s| !s.trim().is_empty());
    let mut args: Vec<&str> = vec![
        "--name",
        TRY_NAME,
        "--workstream",
        "dev-tools",
        "--mod",
        &mod_str,
        "--save",
        &save,
        "--why-not-spot",
        "DevTools hazard preview",
        "--task",
        "DevTools hazard preview",
    ];
    if let Some(ref why) = over {
        args.push("--over-budget");
        args.push(why);
    }
    let o: Output = py_cmd(tools, &SPINUP, &args).output().map_err(|e| format!("failed to spawn spinup.py: {e}"))?;
    let stdout: String = String::from_utf8_lossy(&o.stdout).into_owned();
    let stderr: String = String::from_utf8_lossy(&o.stderr).into_owned();
    if !o.status.success() {
        let detail: &str = last_non_empty(&stderr).or_else(|| last_non_empty(&stdout)).unwrap_or("spinup.py exited with an error");
        return Err(format!("spinup.py ({}): {detail}", o.status));
    }
    stdout
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .and_then(|l| jn::parse(l.trim()).ok())
        .and_then(|j| j.get("run").and_then(Json::as_str).map(str::to_string))
        .ok_or_else(|| "spinup.py succeeded without returning a run directory".to_string())
}

fn run_warp_cmd(tools: &P, run_dir: &str, map: &str, spot: V3) -> Result<(), String> {
    let argv: Vec<String> = warp::warp_command(crate::editor_live::python_bin(), tools, run_dir, map, spot);
    let lines: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let keep: Arc<Mutex<Vec<String>>> = Arc::clone(&lines);
    let code: Option<i32> = warp::run(
        &argv,
        WARP_WAIT,
        Arc::new(move |l: &str| {
            keep.lock().unwrap_or_else(PoisonError::into_inner).push(l.to_string());
        }),
    )
    .map_err(|e| format!("warp failed: {e}"))?;
    match code {
        Some(0) => Ok(()),
        Some(n) => {
            let captured: Vec<String> = lines.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let detail: &str = captured.iter().rev().map(|s| s.trim()).find(|l| !l.is_empty()).unwrap_or("warp exited with an error");
            Err(format!("warp exited with code {n}: {detail}"))
        }
        None => Err("warp timed out".to_string()),
    }
}

pub fn run_launch<S, W>(tracker: &Tracker, seq: u64, map: &str, spot: V3, spinup: S, run_warp: W)
where
    S: FnOnce() -> Result<String, String>,
    W: FnOnce(&str) -> Result<(), String>,
{
    let run_dir: String = match spinup() {
        Ok(dir) => dir,
        Err(reason) => {
            tracker.finish_failed(seq, &reason);
            return;
        }
    };
    match run_warp(&run_dir) {
        Ok(()) => tracker.finish_ready(seq, &format!("Longshot is ready at {map} [{:.2}, {:.2}, {:.2}].", spot[0], spot[1], spot[2])),
        Err(reason) => tracker.finish_failed(seq, &reason),
    }
}

pub fn launch_async(tracker: Tracker, seq: u64, tools: PB, mod_dir: PB, map: String, spot: V3) {
    thread::spawn(move || {
        run_launch(
            &tracker,
            seq,
            &map,
            spot,
            || run_spinup(&tools, &mod_dir, &map),
            |run_dir| run_warp_cmd(&tools, run_dir, &map, spot),
        );
    });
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
                kind: hd::HazardKind::FloorSpikes { pos: [0.0, 10.0, 0.0], yaw, scale },
            };
            let spot: V3 = preview_spot(&h);
            let s: f64 = f64::from(scale);
            let expected_x: f64 = 4.56 * s + 2.0;
            assert!((spot[0] - expected_x).abs() < 1e-5);
            assert!((spot[1] - 10.5).abs() < 1e-5);
            assert!(spot[2].abs() < 1e-5);
            assert!(spot[0] > 4.56 * s);
        }
    }

    #[test]
    fn tracker_transitions_through_starting_ready_and_failed_on_errors() {
        let tracker: Tracker = Tracker::new();
        assert_eq!(tracker.status_json().get("state").and_then(Json::as_str), Some("idle"));

        let seq1: u64 = tracker.begin("SpiritTemple", Some("h1"), "Launching...");
        assert_eq!(tracker.status_json().get("state").and_then(Json::as_str), Some("starting"));

        run_launch(&tracker, seq1, "SpiritTemple", [1.0, 2.0, 3.0], || Ok("run1".to_string()), |_| Ok(()));
        let ready: Json = tracker.status_json();
        assert_eq!(ready.get("state").and_then(Json::as_str), Some("ready"));
        assert!(ready.get("text").and_then(Json::as_str).unwrap().contains("SpiritTemple"));

        let seq2: u64 = tracker.begin("SpiritTemple", Some("h1"), "Launching...");
        run_launch(&tracker, seq2, "SpiritTemple", [1.0, 2.0, 3.0], || Err("over budget".to_string()), |_| Ok(()));
        let fail_spin: Json = tracker.status_json();
        assert_eq!(fail_spin.get("state").and_then(Json::as_str), Some("failed"));
        assert_eq!(fail_spin.get("text").and_then(Json::as_str), Some("failed: over budget"));

        let seq3: u64 = tracker.begin("SpiritTemple", Some("h1"), "Launching...");
        run_launch(&tracker, seq3, "SpiritTemple", [1.0, 2.0, 3.0], || Ok("run3".to_string()), |_| Err("warp timed out".to_string()));
        let fail_warp: Json = tracker.status_json();
        assert_eq!(fail_warp.get("state").and_then(Json::as_str), Some("failed"));
        assert_eq!(fail_warp.get("text").and_then(Json::as_str), Some("failed: warp timed out"));

        tracker.finish_ready(seq1, "stale");
        assert_eq!(tracker.status_json().get("state").and_then(Json::as_str), Some("failed"));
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
}
