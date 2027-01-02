use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::process::{Command as Cmd, Output, Stdio};
use std::sync::{Arc, Mutex, MutexGuard as MG, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use ootrr_core::json::{self as jn, Json};

const SPINUP: &str = "modkit/tools/game/spinup.py";
const SAVE_MAKER: &str = "modkit/.claude/skills/save-maker/save_maker.py";
const KEEP_SAVES: usize = 3;
const BUSY: &str = "starting";

struct Kept {
    state: &'static str,
    text: String,
}

#[derive(Clone)]
pub struct Tracker(Arc<Mutex<Kept>>);

impl Tracker {
    pub fn new() -> Tracker {
        Tracker(Arc::new(Mutex::new(Kept { state: "idle", text: String::new() })))
    }

    fn kept(&self) -> MG<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn status(&self) -> Json {
        let k: MG<'_, Kept> = self.kept();
        Json::obj().with("state", k.state.into()).with("text", k.text.as_str().into()).with("busy", (k.state == BUSY).into())
    }

    pub fn claim(&self, text: &str) -> Result<Claim, String> {
        let mut k: MG<'_, Kept> = self.kept();
        if k.state == BUSY {
            return Err("Try in game is already building or launching.".to_string());
        }
        *k = Kept { state: BUSY, text: text.to_string() };
        Ok(Claim { tracker: self.clone(), done: false })
    }
}

pub struct Claim {
    tracker: Tracker,
    done: bool,
}

impl Claim {
    pub fn say(&self, text: &str) {
        self.tracker.kept().text = text.to_string();
    }

    pub fn finish(mut self, end: Result<String, String>) {
        let (state, text): (&'static str, String) = match end {
            Ok(t) => ("ready", t),
            Err(t) => ("failed", t),
        };
        self.done = true;
        *self.tracker.kept() = Kept { state, text };
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if !self.done {
            *self.tracker.kept() = Kept { state: "failed", text: "Try in game failed unexpectedly.".to_string() };
        }
    }
}

pub struct Job {
    pub name: &'static str,
    pub workspace: PB,
    pub folder: &'static str,
    pub map: String,
    pub age: &'static str,
    pub pos: [f64; 3],
    pub yaw: f64,
}

impl Job {
    pub fn work(&self) -> PB {
        self.workspace.join("tmp").join(self.folder)
    }

    pub fn start(self, claim: Claim, build: impl FnOnce(&Job) -> Result<PB, String> + Send + 'static) {
        thread::spawn(move || {
            let end: Result<String, String> = self.run(&claim, build);
            claim.finish(end);
        });
    }

    fn run(&self, claim: &Claim, build: impl FnOnce(&Job) -> Result<PB, String>) -> Result<String, String> {
        self.check_no_live_game()?;
        let mod_dir: PB = build(self)?;
        claim.say(&format!("Baking {} save on {}...", self.age, self.map));
        let save: PB = self.bake_save()?;
        self.check_no_live_game()?;
        let at: String = format!("{} ({}) at {:.1}, {:.1}, {:.1}.", self.map, self.age, self.pos[0], self.pos[1], self.pos[2]);
        claim.say(&format!("Launching Longshot on {at}"));
        self.launch(&save, &mod_dir)?;
        Ok(format!("Launched Longshot on {at}"))
    }

    fn python(&self, what: &str, script: &str, args: &[&str]) -> Result<String, String> {
        checked(what, Cmd::new("python").arg("-I").arg(self.workspace.join(script)).args(args).current_dir(&self.workspace))
    }

    fn check_no_live_game(&self) -> Result<(), String> {
        parse_live_game(&self.python("check for running Longshot games", SPINUP, &["--v4-live"])?)
    }

    fn recipe(&self) -> Json {
        let r = |v: f64| -> Json { Json::Num((v * 1000.0).round() / 1000.0 + 0.0) };
        let j: Json = Json::obj()
            .with("recipe_version", Json::Int(1))
            .with("name", self.name.into())
            .with("note", format!("DevTools Try in game save on {} ({}).", self.map, self.age).as_str().into())
            .with("base", "arsenal".into())
            .with("forget_keys", "all".into())
            .with("age", self.age.into())
            .with("map", self.map.as_str().into())
            .with("pos", Json::Arr(self.pos.iter().map(|v| r(*v)).collect()))
            .with("yaw", r(self.yaw))
            .with("measured", format!("DevTools Try in game ({})", self.map).as_str().into())
            .with("hearts", Json::Int(20))
            .with("max_hearts", Json::Int(20))
            .with("rupees", Json::Int(99));
        if self.age == "adult" { j.with("worn", Json::obj().with("weapon", "Weapon_Sword_Master".into())) } else { j }
    }

    fn bake_save(&self) -> Result<PB, String> {
        let work: PB = self.work();
        fs::create_dir_all(&work).map_err(|e| format!("create work dir: {e}"))?;
        let stamp: u128 = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let (recipe, save): (PB, PB) = (work.join("recipe.json"), work.join(format!("save-{stamp}")));
        fs::write(&recipe, self.recipe().pretty()).map_err(|e| format!("write recipe: {e}"))?;
        self.python("save_maker", SAVE_MAKER, &["make", &recipe.to_string_lossy(), "--out", &save.to_string_lossy()])?;
        prune_old_saves(&work, KEEP_SAVES);
        Ok(save)
    }

    fn launch(&self, save: &P, mod_dir: &P) -> Result<(), String> {
        let work: PB = self.work();
        let (save_s, mod_s, work_s): (String, String, String) = (save.to_string_lossy().to_string(), mod_dir.to_string_lossy().to_string(), work.to_string_lossy().to_string());
        let mut args: Vec<&str> = vec!["--name", self.name, "--alt-v4", "--save", &save_s, "--mod", &mod_s, "--task", "DevTools Try in game", "--test-dir", &work_s];
        args.extend(["--v4-profile", "play", "--v4-set", "system/graphics:fullscreen=false", "--v4-set", "system/graphics:output_res=1920x1080", "--print-v4-launch"]);
        let plan: Json = jn::parse(&self.python("spinup plan", SPINUP, &args)?).map_err(|e| format!("parse launch plan: {e}"))?;
        let argv: Vec<&str> = plan.get("argv").and_then(Json::as_arr).unwrap_or_default().iter().filter_map(Json::as_str).collect();
        let (prog, rest): (&&str, &[&str]) = argv.split_first().ok_or("launch plan missing argv")?;
        let mut cmd: Cmd = Cmd::new(prog);
        cmd.args(rest).current_dir(&work);
        if let Some(Json::Obj(entries)) = plan.get("env") {
            cmd.envs(entries.iter().filter_map(|(k, v)| v.as_str().map(|s| (k, s))));
        }
        checked("launch Longshot", &mut cmd).map(|_| ())
    }
}

fn clean_path(p: &P) -> PB {
    let s: String = p.to_string_lossy().to_string();
    if s.is_empty() {
        return PB::from(".");
    }
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PB::from(rest),
        None => p.to_path_buf(),
    }
}

pub fn find_workspace(start: &P) -> Option<PB> {
    let abs: PB = std::env::current_dir().map(|c| c.join(start)).unwrap_or_else(|_| start.to_path_buf());
    clean_path(&abs).ancestors().find(|d| d.join(SPINUP).is_file()).map(P::to_path_buf)
}

fn checked(what: &str, cmd: &mut Cmd) -> Result<String, String> {
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out: Output = cmd.output().map_err(|e| format!("{what} failed: {e}"))?;
    let stdout: String = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(stdout);
    }
    Err(format!("{what} failed: {}", summarize_err(&String::from_utf8_lossy(&out.stderr), &stdout)))
}

fn summarize_err(stderr: &str, stdout: &str) -> String {
    let src: &str = if !stderr.trim().is_empty() { stderr } else { stdout };
    src.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("unknown error").to_string()
}

fn prune_old_saves(work: &P, keep: usize) {
    let Ok(rd) = fs::read_dir(work) else {
        return;
    };
    let mut dirs: Vec<PB> = rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("save-")).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort_by_key(|p| std::cmp::Reverse((p.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), p.clone())));
    for p in dirs.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(&p);
    }
}

fn parse_live_game(stdout: &str) -> Result<(), String> {
    let j: Json = jn::parse(stdout).map_err(|e| format!("could not parse running Longshot check: {e}"))?;
    let live: &[Json] = j.get("live").and_then(Json::as_arr).ok_or("running Longshot check missing live list")?;
    if !live.is_empty() {
        return Err("A Longshot game is already running: close it first, then press Try in game again.".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(map: &str, age: &'static str, pos: [f64; 3], yaw: f64) -> Job {
        Job { name: "gate-try", workspace: PB::from("ws"), folder: "devtools-gate-try", map: map.to_string(), age, pos, yaw }
    }

    fn told<'a>(j: &'a Json, key: &str) -> Option<&'a str> {
        j.get(key).and_then(Json::as_str)
    }

    fn python() -> Option<&'static str> {
        let runs = |p: &&str| Cmd::new(*p).args(["-I", "-c", ""]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        ["python", "python3", "py"].into_iter().find(|p| runs(&p))
    }

    #[test]
    fn bug_clean_path_strips_verbatim_prefix_and_handles_empty() {
        assert_eq!(clean_path(P::new(r"\\?\C:\example\work")), PB::from(r"C:\example\work"));
        assert_eq!(clean_path(P::new(r"work\sample")), PB::from(r"work\sample"));
        assert_eq!(clean_path(P::new("")), PB::from("."));
    }

    #[test]
    fn bug_summarize_err_returns_last_meaningful_line_from_traceback() {
        let tb: &str = "Traceback (most recent call last):\n  File \"save_maker.py\", line 42, in main\nValueError: unknown map LostWood_Bogus\n\n";
        assert_eq!(summarize_err(tb, "ignored stdout"), "ValueError: unknown map LostWood_Bogus");
        assert_eq!(summarize_err("   \n", "line 1\nstdout fatal error\n"), "stdout fatal error");
        assert_eq!(summarize_err("", ""), "unknown error");
    }

    #[test]
    fn feat_recipe_uses_arsenal_age_and_coords_and_normalizes_neg_zero() {
        let txt: String = job("HyruleField_Child", "child", [-0.0001, 10.25, 3.0], 90.0).recipe().pretty();
        assert!(!txt.contains("-0"), "{txt}");
        let c: Json = jn::parse(&txt).unwrap();
        assert_eq!((told(&c, "name"), told(&c, "base"), told(&c, "age"), told(&c, "map")), (Some("gate-try"), Some("arsenal"), Some("child"), Some("HyruleField_Child")));
        let pos: Vec<f64> = c.get("pos").and_then(Json::as_arr).unwrap().iter().filter_map(Json::as_f64).collect();
        assert_eq!((pos, c.get("yaw").and_then(Json::as_f64)), (vec![0.0, 10.25, 3.0], Some(90.0)));
        assert!(c.get("worn").is_none());
        let a: Json = job("SpiritTemple", "adult", [1.0, 2.0, 3.0], 180.0).recipe();
        assert_eq!((told(&a, "age"), a.get("worn").and_then(|w| told(w, "weapon"))), (Some("adult"), Some("Weapon_Sword_Master")));
    }

    #[test]
    fn feat_prune_old_saves_keeps_requested_count_and_preserves_other_dirs() {
        let root: PB = std::env::temp_dir().join(format!("ootrr-try-launch-prune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("load")).unwrap();
        for n in 1..=5 {
            fs::create_dir_all(root.join(format!("save-000{n}"))).unwrap();
        }
        prune_old_saves(&root, 2);
        assert!(root.join("load").is_dir());
        assert_eq!(fs::read_dir(&root).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("save-")).count(), 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn feat_find_workspace_walks_up_to_spinup_script() {
        let root: PB = std::env::temp_dir().join(format!("ootrr-try-launch-ws-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let spin: PB = root.join(SPINUP);
        fs::create_dir_all(spin.parent().unwrap()).unwrap();
        fs::write(&spin, "# stub\n").unwrap();
        let nested: PB = root.join("wt").join("ootrr").join("branch");
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(find_workspace(&nested), Some(clean_path(&root)));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bug_parse_live_game_fails_closed_on_bad_json_and_live_games() {
        assert!(parse_live_game(r#"{"live":[]}"#).is_ok());
        assert!(parse_live_game(r#"{"live":[{"pid":123}]}"#).unwrap_err().contains("already running"));
        assert!(parse_live_game("not json").unwrap_err().contains("could not parse"));
        assert!(parse_live_game(r#"{"other":1}"#).unwrap_err().contains("missing live list"));
    }

    #[test]
    fn bug_a_failed_command_reports_its_last_error_line() {
        let Some(py) = python() else {
            eprintln!("skipped: no python on this machine");
            return;
        };
        assert_eq!(checked("launch", Cmd::new(py).args(["-I", "-c", "print('up')"])).unwrap().trim(), "up");
        let err: String = checked("launch", Cmd::new(py).args(["-I", "-c", "import sys; sys.exit('launch boom')"])).unwrap_err();
        assert_eq!(err, "launch failed: launch boom");
    }

    #[test]
    fn feat_a_claim_blocks_a_second_press_until_it_finishes() {
        let t: Tracker = Tracker::new();
        assert_eq!(told(&t.status(), "state"), Some("idle"));
        let c: Claim = t.claim("Building...").unwrap();
        assert!(t.claim("Again").is_err());
        c.say("Launching...");
        assert_eq!((told(&t.status(), "text"), t.status().get("busy")), (Some("Launching..."), Some(&Json::Bool(true))));
        c.finish(Ok("Up.".to_string()));
        assert_eq!((told(&t.status(), "state"), told(&t.status(), "text"), t.status().get("busy")), (Some("ready"), Some("Up."), Some(&Json::Bool(false))));
        t.claim("Building...").unwrap().finish(Err("over budget".to_string()));
        assert_eq!((told(&t.status(), "state"), told(&t.status(), "text")), (Some("failed"), Some("over budget")));
    }

    #[test]
    fn bug_a_worker_that_panics_frees_the_button() {
        let t: Tracker = Tracker::new();
        let c: Claim = t.claim("Building...").unwrap();
        let worker: thread::JoinHandle<()> = thread::spawn(move || {
            let _held: Claim = c;
            panic!("simulated worker panic");
        });
        assert!(worker.join().is_err());
        assert_eq!((told(&t.status(), "state"), t.status().get("busy")), (Some("failed"), Some(&Json::Bool(false))));
    }

    #[test]
    fn feat_a_job_checks_for_a_live_game_then_builds_bakes_and_launches() {
        if python() != Some("python") {
            eprintln!("skipped: no python on this machine");
            return;
        }
        let ws: PB = std::env::temp_dir().join(format!("ootrr-try-launch-job-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ws);
        for (at, body) in [
            (SPINUP, "import json, sys\nlive = '--v4-live' in sys.argv\nprint(json.dumps({'live': []} if live else {'argv': [sys.executable, '-I', '-c', \"import os; open('up.txt', 'w').write(os.environ['TRY_MOD'])\"], 'env': {'TRY_MOD': sys.argv[sys.argv.index('--mod') + 1]}}))\n"),
            (SAVE_MAKER, "import os, sys\nos.mkdir(sys.argv[sys.argv.index('--out') + 1])\n"),
        ] {
            fs::create_dir_all(ws.join(at).parent().unwrap()).unwrap();
            fs::write(ws.join(at), body).unwrap();
        }
        let t: Tracker = Tracker::new();
        let c: Claim = t.claim("Building...").unwrap();
        let j: Job = Job { workspace: ws.clone(), ..job("HyruleField_Adult", "adult", [1.0, 2.0, 3.0], 0.0) };
        let end: Result<String, String> = j.run(&c, |_| Ok(PB::from("the-mod")));
        assert_eq!(end, Ok("Launched Longshot on HyruleField_Adult (adult) at 1.0, 2.0, 3.0.".to_string()));
        assert_eq!(fs::read_to_string(j.work().join("up.txt")).unwrap(), "the-mod");
        assert_eq!(j.run(&c, |_| Err("no mod".to_string())), Err("no mod".to_string()));
        let _ = fs::remove_dir_all(&ws);
    }
}
