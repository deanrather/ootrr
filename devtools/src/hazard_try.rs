use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::process::{Command as Cmd, Output, Stdio};
use std::sync::{Arc, Mutex, MutexGuard as MG, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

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

const SPINUP: [&str; 3] = ["tools", "game", "spinup.py"];
const SAVE_MAKER: [&str; 4] = [".claude", "skills", "save-maker", "save_maker.py"];
const TRY_NAME: &str = "hazard-try";
const TRY_MOD_ID: &str = "local/hazard-try";
const TITLE_ID: &str = "0100000000000000";
const PREVIEW_OFFSET: f64 = 6.0;
const PREVIEW_LIFT: f64 = 0.5;
const KEEP_SAVES: usize = 3;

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

pub fn recipe_json(map: &str, age: &str, pos: V3, yaw: f64) -> String {
    let r = |v: f64| -> f64 {
        let q: f64 = (v * 1000.0).round() / 1000.0;
        if q == 0.0 { 0.0 } else { q }
    };
    let worn: &str = if age == "adult" {
        ",\n  \"worn\": {\"weapon\": \"Weapon_Sword_Master\"}"
    } else {
        ""
    };
    format!(
        "{{\n  \"recipe_version\": 1,\n  \"name\": \"{TRY_NAME}\",\n  \"note\": \"DevTools hazard preview save on {map} ({age}).\",\n  \"base\": \"arsenal\",\n  \"forget_keys\": \"all\",\n  \"age\": \"{age}\",\n  \"map\": \"{map}\",\n  \"pos\": [{}, {}, {}],\n  \"yaw\": {},\n  \"measured\": \"DevTools hazard preview ({map})\",\n  \"hearts\": 20,\n  \"max_hearts\": 20,\n  \"rupees\": 99{worn}\n}}\n",
        r(pos[0]),
        r(pos[1]),
        r(pos[2]),
        r(yaw)
    )
}

fn prune_old_saves(work: &P, keep: usize) {
    let Ok(rd) = fs::read_dir(work) else {
        return;
    };
    let mut dirs: Vec<(SystemTime, String, PB)> = Vec::new();
    for entry in rd.flatten() {
        let p: PB = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name: String = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("save-") {
            continue;
        }
        let mt: SystemTime = entry.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
        dirs.push((mt, name, p));
    }
    dirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, _, p) in dirs.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(&p);
    }
}

fn save_work_dir(tools: &P) -> PB {
    tools.parent().unwrap_or(tools).join("tmp").join("devtools-hazard-try")
}

fn bake_save(tools: &P, map: &str, spot: V3, yaw: f64) -> Result<PB, String> {
    let work: PB = save_work_dir(tools);
    fs::create_dir_all(&work).map_err(|e| format!("create save work dir: {e}"))?;
    let stamp: u128 = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let age: &str = age_for_map(map);
    let recipe_path: PB = work.join("recipe.json");
    let save_dir: PB = work.join(format!("save-{stamp}"));
    fs::write(&recipe_path, recipe_json(map, age, spot, yaw)).map_err(|e| format!("write recipe.json: {e}"))?;
    let recipe_s: String = recipe_path.to_string_lossy().into_owned();
    let save_s: String = save_dir.to_string_lossy().into_owned();
    let o: Output = py_cmd(tools, &SAVE_MAKER, &["make", &recipe_s, "--out", &save_s])
        .output()
        .map_err(|e| format!("failed to spawn save_maker.py: {e}"))?;
    if !o.status.success() {
        let stderr: String = String::from_utf8_lossy(&o.stderr).into_owned();
        let stdout: String = String::from_utf8_lossy(&o.stdout).into_owned();
        let detail: &str = last_non_empty(&stderr).or_else(|| last_non_empty(&stdout)).unwrap_or("save_maker.py exited with an error");
        return Err(format!("save_maker.py ({}): {detail}", o.status));
    }
    prune_old_saves(&work, KEEP_SAVES);
    Ok(save_dir)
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

fn run_spinup(tools: &P, mod_dir: &P, save_dir: &P) -> Result<String, String> {
    let mod_str: String = mod_dir.to_string_lossy().into_owned();
    let save_str: String = save_dir.to_string_lossy().into_owned();
    let over: Option<String> = std::env::var("OOTRR_OVER_BUDGET").ok().filter(|s| !s.trim().is_empty());
    let mut args: Vec<&str> = vec![
        "--name",
        TRY_NAME,
        "--workstream",
        "dev-tools",
        "--mod",
        &mod_str,
        "--save",
        &save_str,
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

pub fn run_launch<B, S>(tracker: &Tracker, seq: u64, map: &str, spot: V3, bake: B, spinup: S)
where
    B: FnOnce() -> Result<PB, String>,
    S: FnOnce(&P) -> Result<String, String>,
{
    tracker.set_starting(seq, &format!("Baking direct save on {map}..."));
    let save_dir: PB = match bake() {
        Ok(dir) => dir,
        Err(reason) => {
            tracker.finish_failed(seq, &reason);
            return;
        }
    };
    tracker.set_starting(seq, &format!("Launching Longshot directly at {map} [{:.2}, {:.2}, {:.2}]...", spot[0], spot[1], spot[2]));
    match spinup(&save_dir) {
        Ok(_) => tracker.finish_ready(seq, &format!("Longshot is ready at {map} [{:.2}, {:.2}, {:.2}].", spot[0], spot[1], spot[2])),
        Err(reason) => tracker.finish_failed(seq, &reason),
    }
}

pub fn launch_async(tracker: Tracker, seq: u64, tools: PB, mod_dir: PB, map: String, spot: V3, yaw: f64) {
    thread::spawn(move || {
        run_launch(
            &tracker,
            seq,
            &map,
            spot,
            || bake_save(&tools, &map, spot, yaw),
            |save_dir| run_spinup(&tools, &mod_dir, save_dir),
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
    fn preview_yaw_faces_back_toward_hazard_and_recipe_uses_direct_spot() {
        let fw: hd::Hazard = hd::Hazard {
            id: "fw0".to_string(),
            maps: vec!["SpiritTemple".to_string()],
            dir: None,
            room: Some(0),
            can_be_used: true,
            cannot_be_used_reason: None,
            note: None,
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
            kind: hd::HazardKind::FloorSpikes { pos: [0.0, 10.0, 0.0], yaw: std::f32::consts::FRAC_PI_2, scale: 1.0 },
        };
        let sp_spot: V3 = preview_spot(&sp);
        assert!((preview_yaw(&sp, sp_spot) + 90.0).abs() < 1e-5);

        assert_eq!(age_for_map("HyruleField_Child"), "child");
        assert_eq!(age_for_map("InsideTheDekuTree"), "child");
        assert_eq!(age_for_map("SpiritTemple"), "adult");
        assert_eq!(age_for_map("HyruleField_Adult"), "adult");

        let adult_txt: String = recipe_json("SpiritTemple", "adult", [1.25, 100.5, 6.0], 180.0);
        let aj: Json = jn::parse(&adult_txt).unwrap();
        assert_eq!(aj.get("base").and_then(Json::as_str), Some("arsenal"));
        assert_eq!(aj.get("age").and_then(Json::as_str), Some("adult"));
        assert_eq!(aj.get("map").and_then(Json::as_str), Some("SpiritTemple"));
        assert_eq!(aj.get("yaw").and_then(Json::as_f64), Some(180.0));
        assert_eq!(aj.get("worn").and_then(|w| w.get("weapon")).and_then(Json::as_str), Some("Weapon_Sword_Master"));

        let child_txt: String = recipe_json("HyruleField_Child", "child", [0.0, 10.0, 5.0], 0.0);
        let cj: Json = jn::parse(&child_txt).unwrap();
        assert_eq!(cj.get("age").and_then(Json::as_str), Some("child"));
        assert!(cj.get("worn").is_none());

        let work: PB = save_work_dir(&PB::from("ws").join("modkit"));
        assert_eq!(work, PB::from("ws").join("tmp").join("devtools-hazard-try"));
    }

    #[test]
    fn tracker_transitions_through_starting_ready_and_failed_on_errors() {
        let tracker: Tracker = Tracker::new();
        assert_eq!(tracker.status_json().get("state").and_then(Json::as_str), Some("idle"));

        let seq1: u64 = tracker.begin("SpiritTemple", Some("h1"), "Launching...");
        assert_eq!(tracker.status_json().get("state").and_then(Json::as_str), Some("starting"));

        run_launch(&tracker, seq1, "SpiritTemple", [1.0, 2.0, 3.0], || Ok(PB::from("save-1")), |_| Ok("run1".to_string()));
        let ready: Json = tracker.status_json();
        assert_eq!(ready.get("state").and_then(Json::as_str), Some("ready"));
        assert!(ready.get("text").and_then(Json::as_str).unwrap().contains("SpiritTemple"));

        let seq2: u64 = tracker.begin("SpiritTemple", Some("h1"), "Launching...");
        run_launch(&tracker, seq2, "SpiritTemple", [1.0, 2.0, 3.0], || Err("save_maker failed".to_string()), |_| Ok("run2".to_string()));
        let fail_bake: Json = tracker.status_json();
        assert_eq!(fail_bake.get("state").and_then(Json::as_str), Some("failed"));
        assert_eq!(fail_bake.get("text").and_then(Json::as_str), Some("failed: save_maker failed"));

        let seq3: u64 = tracker.begin("SpiritTemple", Some("h1"), "Launching...");
        run_launch(&tracker, seq3, "SpiritTemple", [1.0, 2.0, 3.0], || Ok(PB::from("save-3")), |_| Err("over budget".to_string()));
        let fail_spin: Json = tracker.status_json();
        assert_eq!(fail_spin.get("state").and_then(Json::as_str), Some("failed"));
        assert_eq!(fail_spin.get("text").and_then(Json::as_str), Some("failed: over budget"));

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
