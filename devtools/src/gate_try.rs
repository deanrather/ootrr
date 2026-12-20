use std::collections::HashMap as Map;
use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::process::{Command as Cmd, Output, Stdio};
use std::sync::{Arc, Mutex, MutexGuard as MG, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use ootrr_core::TITLE_ID;
use ootrr_core::enemy_rando::data as ed;
use ootrr_core::enemy_souls::Mode as SoulsMode;
use ootrr_core::gates::build::{Gate, build, stage_in};
use ootrr_core::json::{self as jn, Json};
use ootrr_core::romfs::Romfs;
use ootrr_core::staging::{self, Out};

const MOD_NAME: &str = "gate-try";

#[derive(Clone)]
struct Kept {
    state: &'static str,
    text: String,
    busy: bool,
}

#[derive(Clone)]
pub struct GateTry {
    kept: Arc<Mutex<Kept>>,
}

pub struct ReqSpec {
    pub romfs: PB,
    pub data_dir: PB,
    pub workspace: PB,
    pub map: String,
    pub age: String,
    pub pos: [f64; 3],
    pub yaw: f64,
    pub gate_id: Option<String>,
}

fn lock<T>(m: &Mutex<T>) -> MG<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl GateTry {
    pub fn new() -> GateTry {
        GateTry { kept: Arc::new(Mutex::new(Kept { state: "idle", text: String::new(), busy: false })) }
    }

    pub fn status(&self) -> Json {
        let g: MG<'_, Kept> = lock(&self.kept);
        Json::obj()
            .with("state", Json::Str(g.state.to_string()))
            .with("text", Json::Str(g.text.clone()))
            .with("busy", Json::Bool(g.busy))
    }

    pub fn start(&self, req: ReqSpec) -> Result<Json, String> {
        {
            let mut g: MG<'_, Kept> = lock(&self.kept);
            if g.busy {
                return Err("Try in game is already building or launching.".to_string());
            }
            g.state = "busy";
            g.text = "Building gate mod...".to_string();
            g.busy = true;
        }
        let shared: Arc<Mutex<Kept>> = Arc::clone(&self.kept);
        thread::spawn(move || {
            let set = |state: &'static str, text: String, busy: bool| {
                let mut g: MG<'_, Kept> = lock(&shared);
                g.state = state;
                g.text = text;
                g.busy = busy;
            };
            match run_try(&req, &|msg: &str| set("busy", msg.to_string(), true)) {
                Ok(msg) => set("open", msg, false),
                Err(err) => set("failed", err, false),
            }
        });
        Ok(self.status())
    }
}

pub fn find_workspace(start: &P) -> Option<PB> {
    let mut cur: Option<&P> = Some(start);
    while let Some(d) = cur {
        if d.join("modkit").join("tools").join("game").join("spinup.py").is_file() {
            return Some(d.to_path_buf());
        }
        cur = d.parent();
    }
    None
}

pub fn map_for_age(map: &str, age: &str) -> String {
    if let Some(stem) = map.strip_suffix("_Child") {
        if age == "adult" {
            return format!("{stem}_Adult");
        }
    } else if let Some(stem) = map.strip_suffix("_Adult") {
        if age == "child" {
            return format!("{stem}_Child");
        }
    }
    map.to_string()
}

pub fn select_gates(all: &[Gate], map: &str, gate_id: Option<&str>) -> Vec<Gate> {
    all.iter()
        .filter(|g| g.map == map && (!g.held || gate_id == Some(g.key.as_str())))
        .cloned()
        .collect()
}

pub fn recipe_json(map: &str, age: &str, pos: [f64; 3], yaw: f64) -> String {
    let r = |v: f64| -> f64 { (v * 1000.0).round() / 1000.0 };
    format!(
        "{{\n  \"recipe_version\": 1,\n  \"name\": \"gate-try\",\n  \"note\": \"DevTools Try in game save on {map} ({age}).\",\n  \"base\": \"arsenal\",\n  \"forget_keys\": \"all\",\n  \"age\": \"{age}\",\n  \"map\": \"{map}\",\n  \"pos\": [{}, {}, {}],\n  \"yaw\": {},\n  \"measured\": \"DevTools Try in game ({map})\",\n  \"hearts\": 20,\n  \"max_hearts\": 20,\n  \"rupees\": 99\n}}\n",
        r(pos[0]),
        r(pos[1]),
        r(pos[2]),
        r(yaw)
    )
}

fn mod_toml_text() -> &'static str {
    "id = \"local/gate-try\"\nname = \"gate-try\"\nversion = \"0.9.0\"\ndescription = \"DevTools Try in game temporary gate build.\"\norder = \"last\"\n"
}

fn run_cmd(prog: &str, args: &[&str], cwd: &P) -> Result<Output, String> {
    Cmd::new(prog)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run {prog}: {e}"))
}

fn build_gate_mod(req: &ReqSpec, map: &str, load_dir: &P) -> Result<(PB, usize), String> {
    let data_root: PB = if req.data_dir.join("gates.json").is_file() { req.data_dir.clone() } else { req.data_dir.join("data") };
    let kinds: String = fs::read_to_string(data_root.join("enemy_kinds.json")).map_err(|e| format!("read enemy_kinds.json: {e}"))?;
    let places: String = fs::read_to_string(data_root.join("enemy_placements.json")).map_err(|e| format!("read enemy_placements.json: {e}"))?;
    let gates: String = fs::read_to_string(data_root.join("gates.json")).map_err(|e| format!("read gates.json: {e}"))?;
    let d: ed::Data = ed::Data::parse(&kinds, &places, &gates).map_err(|e| format!("parse data: {e}"))?;
    let all: Vec<Gate> = build(&d).map_err(|e| format!("build gates: {e}"))?;
    let picked: Vec<Gate> = select_gates(&all, map, req.gate_id.as_deref());
    let mod_dir: PB = load_dir.join(TITLE_ID).join(MOD_NAME);
    let _ = fs::remove_dir_all(&mod_dir);
    let mut rf: Romfs = Romfs::open(&req.romfs).map_err(|e| format!("open romfs: {e}"))?;
    let none = |_p: &str| -> Option<Vec<u8>> { None };
    let (outs, _): (Vec<Out>, _) = stage_in(&mut rf, &none, &d, &picked, &Map::new(), SoulsMode::Off).map_err(|e| format!("stage gates: {e}"))?;
    staging::commit(&mut rf, load_dir, MOD_NAME, &outs, None).map_err(|e| format!("write mod: {e}"))?;
    fs::write(mod_dir.join("mod.toml"), mod_toml_text()).map_err(|e| format!("write mod.toml: {e}"))?;
    Ok((mod_dir, picked.len()))
}

fn run_try(req: &ReqSpec, progress: &dyn Fn(&str)) -> Result<String, String> {
    let age: &str = if req.age == "adult" { "adult" } else { "child" };
    let map: String = map_for_age(&req.map, age);
    let stamp: u64 = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let work: PB = req.workspace.join("tmp").join("devtools-gate-try");
    let load_dir: PB = work.join("load");
    fs::create_dir_all(&load_dir).map_err(|e| format!("create work dir: {e}"))?;

    progress(&format!("Building gates for {map}..."));
    let (mod_dir, count): (PB, usize) = build_gate_mod(req, &map, &load_dir)?;

    progress(&format!("Baking {age} save on {map}..."));
    let recipe_path: PB = work.join("recipe.json");
    let save_dir: PB = work.join(format!("save-{stamp}"));
    fs::write(&recipe_path, recipe_json(&map, age, req.pos, req.yaw)).map_err(|e| format!("write recipe: {e}"))?;
    let maker: PB = req.workspace.join("modkit").join(".claude").join("skills").join("save-maker").join("save_maker.py");
    let maker_s: String = maker.to_string_lossy().to_string();
    let recipe_s: String = recipe_path.to_string_lossy().to_string();
    let save_s: String = save_dir.to_string_lossy().to_string();
    let mk_out: Output = run_cmd("python", &["-I", &maker_s, "make", &recipe_s, "--out", &save_s], &req.workspace)?;
    if !mk_out.status.success() {
        let err: String = String::from_utf8_lossy(&mk_out.stderr).trim().to_string();
        let out: String = String::from_utf8_lossy(&mk_out.stdout).trim().to_string();
        return Err(format!("save_maker failed: {}", if err.is_empty() { out } else { err }));
    }

    progress("Checking for running Longshot games...");
    let spinup: PB = req.workspace.join("modkit").join("tools").join("game").join("spinup.py");
    let spinup_s: String = spinup.to_string_lossy().to_string();
    let live_out: Output = run_cmd("python", &["-I", &spinup_s, "--v4-live"], &req.workspace)?;
    if live_out.status.success()
        && let Ok(j) = jn::parse(&String::from_utf8_lossy(&live_out.stdout))
        && j.get("live").and_then(Json::as_arr).is_some_and(|a| !a.is_empty())
    {
        return Err("A Longshot game is already running: close it first, then press Try in game again.".to_string());
    }

    progress("Launching Longshot...");
    let mod_s: String = mod_dir.to_string_lossy().to_string();
    let work_s: String = work.to_string_lossy().to_string();
    let plan_out: Output = run_cmd(
        "python",
        &[
            "-I",
            &spinup_s,
            "--name",
            MOD_NAME,
            "--alt-v4",
            "--save",
            &save_s,
            "--mod",
            &mod_s,
            "--task",
            "DevTools Try in game",
            "--test-dir",
            &work_s,
            "--v4-profile",
            "play",
            "--print-v4-launch",
        ],
        &req.workspace,
    )?;
    if !plan_out.status.success() {
        let err: String = String::from_utf8_lossy(&plan_out.stderr).trim().to_string();
        let out: String = String::from_utf8_lossy(&plan_out.stdout).trim().to_string();
        return Err(format!("spinup plan failed: {}", if err.is_empty() { out } else { err }));
    }
    let plan: Json = jn::parse(&String::from_utf8_lossy(&plan_out.stdout)).map_err(|e| format!("parse launch plan: {e}"))?;
    let argv: Vec<String> = plan
        .get("argv")
        .and_then(Json::as_arr)
        .ok_or_else(|| "launch plan missing argv".to_string())?
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let Some((prog, rest)) = argv.split_first() else {
        return Err("launch plan argv is empty".to_string());
    };
    let mut cmd: Cmd = Cmd::new(prog);
    cmd.args(rest).current_dir(&work).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(Json::Obj(entries)) = plan.get("env") {
        for (k, v) in entries {
            if let Some(s) = v.as_str() {
                cmd.env(k, s);
            }
        }
    }
    cmd.spawn().map_err(|e| format!("launch Longshot failed: {e}"))?;
    Ok(format!("Launched Longshot on {map} ({age}, {count} gate{}) at {:.1}, {:.1}, {:.1}.", if count == 1 { "" } else { "s" }, req.pos[0], req.pos[1], req.pos[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_map_for_age_swaps_overworld_suffix_and_keeps_shared_maps() {
        assert_eq!(map_for_age("LostWood_Child", "adult"), "LostWood_Adult");
        assert_eq!(map_for_age("LostWood_Adult", "child"), "LostWood_Child");
        assert_eq!(map_for_age("LostWood_Child", "child"), "LostWood_Child");
        assert_eq!(map_for_age("InsideTheDekuTree", "adult"), "InsideTheDekuTree");
        assert_eq!(map_for_age("InsideTheDekuTree", "child"), "InsideTheDekuTree");
    }

    #[test]
    fn feat_recipe_json_uses_arsenal_and_requested_age_and_coords() {
        let txt: String = recipe_json("LostWood_Child", "child", [-7.0, 100.02, 0.0], 90.0);
        let j: Json = jn::parse(&txt).unwrap();
        assert_eq!(j.get("base").and_then(Json::as_str), Some("arsenal"));
        assert_eq!(j.get("age").and_then(Json::as_str), Some("child"));
        assert_eq!(j.get("map").and_then(Json::as_str), Some("LostWood_Child"));
        assert_eq!(j.get("yaw").and_then(Json::as_f64), Some(90.0));
    }
}
