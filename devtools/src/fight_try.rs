use std::fs;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path as P, PathBuf as PB};
use std::process::{Child, Command as Cmd, Stdio};
use std::sync::{Arc, Mutex, MutexGuard as MG, PoisonError};
use std::thread;
use std::time::{Duration as Dur, Instant as Inst};

use ootrr_core::custom_enemies::pack as pk;
use ootrr_core::fight::recipe::Recipe as Rp;
use ootrr_core::json::{self as jn, Json};

use crate::fight::ENEMY;
use crate::fight_mod::{ID, NO_ROOM, PRESS_RESTART};

const LAUNCHER: [&str; 3] = ["tools", "machine", "playtest_launcher.py"];
const TICK: Dur = Dur::from_millis(500);
const POLL: Dur = Dur::from_secs(2);
const SWAP_WAIT: Dur = Dur::from_secs(15);
const START_WAIT: Dur = Dur::from_secs(180);
const STOP_WAIT: Dur = Dur::from_secs(60);
const LS4_WAIT: Dur = Dur::from_secs(60);
const KILL: &str = r#"{"cmd":"kill_all","type":"Enemy_C_MoblinClub","respawn":false}"#;
pub const OFF: &str = "Try in game is off: DevTools was started without the Playbook that opens the test game.";
pub const BUSY: &str = "Try in game is still busy with the last press.";
const LOOKING: &str = "Checking whether the game is open.";
const IDLE: &str = "No game of ours is open: Try in game starts one with this fight.";
const CLOSED: &str = "The game was closed: Try in game starts it again with this fight.";
const CLOSED_WAITING: &str = "The game was closed before it showed the new fight: Try in game starts it again.";
const STARTING: &str = "The game is starting with this fight.";
const STILL_STARTING: &str = "The game is still starting: press Try in game again once it is open.";
const OPEN: &str = "The game is open: Try in game puts this fight on a new Club Moblin in front of Link.";
const CHANGING: &str = "The Club Moblins are removed, and a new one with this fight comes in front of Link.";
const DONE_FIRST: &str = "The game is open, and the Club Moblin in front of Link has this fight.";
const DONE: &str = "The new Club Moblin in front of Link has this fight.";
const HELD: &str = "The game keeps the new fight for its next start: press Restart game to see it.";
const LATE_SERVED: &str = "The game did not take the new fight within 15 seconds: press Restart game to see it.";
const LATE_LOAD: &str = "The new Club Moblin was not loaded within 15 seconds: press Restart game to see it.";
const LATE_START: &str = "The game did not load the Club Moblin within 3 minutes: press Restart game to try again.";
const LATE_STOP: &str = "The game did not close within a minute, so it was not started again.";
const FAULT: &str = "Try in game stopped on a fault in DevTools: press it again.";

pub trait Ends: Send {
    fn ended(&mut self) -> Option<String>;
}

pub trait Host: Send + Sync {
    fn status(&self) -> Result<Json, String>;
    fn launch(&self, hid: &str) -> Result<Box<dyn Ends>, String>;
    fn stop(&self) -> Result<(), String>;
    fn ls4(&self, run: &P, args: &[&str]) -> Result<Vec<String>, String>;
    fn reserve(&self, game: &P, r: &Rp) -> Result<(), String>;
    fn put(&self, game: &P, r: &Rp) -> Result<bool, String>;
    fn now(&self) -> Dur;
    fn sleep(&self, d: Dur);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum St {
    Idle,
    Starting,
    Open,
    Changing,
    Done,
    Restart,
    Failed,
    Other,
}

impl St {
    fn name(self) -> &'static str {
        match self {
            St::Idle => "idle",
            St::Starting => "starting",
            St::Open => "open",
            St::Changing => "changing",
            St::Done => "done",
            St::Restart => "restart",
            St::Failed => "failed",
            St::Other => "other",
        }
    }
}

type Said = (St, String);

pub fn shown(state: &str, text: &str, restart: bool) -> Json {
    Json::obj().with("state", Json::Str(state.to_string())).with("text", Json::Str(text.to_string())).with("restart", Json::Bool(restart))
}

struct Kept {
    st: St,
    text: String,
    busy: bool,
    polling: bool,
    polled: Option<Dur>,
    log: Option<PB>,
    pending: Option<(PB, u64)>,
}

enum Who {
    Nobody,
    Ours { alive: bool, sitting: PB },
    Other(String),
}

enum Got {
    Yes,
    Held,
    Late,
    Stop(Said),
}

struct Tail {
    path: PB,
    off: u64,
}

impl Tail {
    fn lines(&mut self) -> Vec<String> {
        let Ok(mut f) = fs::File::open(&self.path) else {
            return Vec::new();
        };
        if f.metadata().map_or(0, |m| m.len()) < self.off {
            self.off = 0;
        }
        let mut b: Vec<u8> = Vec::new();
        if f.seek(SeekFrom::Start(self.off)).is_err() || f.read_to_end(&mut b).is_err() {
            return Vec::new();
        }
        let Some(end) = b.iter().rposition(|c| *c == b'\n') else {
            return Vec::new();
        };
        self.off += end as u64 + 1;
        String::from_utf8_lossy(&b[..end]).lines().map(str::to_string).collect()
    }
}

fn size(p: &P) -> u64 {
    fs::metadata(p).map_or(0, |m| m.len())
}

fn loaded(l: &str) -> bool {
    l.contains(&format!("mods: {} <- ", pk::pack_of(ENEMY)))
}

fn served(l: &str) -> bool {
    l.contains(&format!("hot reload: {} changed: served anew", pk::pack_of(ENEMY)))
}

fn held(l: &str) -> Option<u32> {
    let at: usize = l.find(&format!("hot reload: {ID}: rebuilt"))?;
    let rest: &str = &l[at..];
    rest[..rest.find(" held to the next start")?].rsplit(' ').next()?.parse().ok()
}

fn who(s: &Json, hid: &str) -> Who {
    if s.get("active") != Some(&Json::Bool(true)) {
        return Who::Nobody;
    }
    let h: &str = s.get("hid").and_then(Json::as_str).unwrap_or("");
    if h != hid {
        return Who::Other(h.to_string());
    }
    Who::Ours { alive: s.get("game_alive") == Some(&Json::Bool(true)), sitting: PB::from(s.get("sitting").and_then(Json::as_str).unwrap_or("")) }
}

fn open_run(p: &P) -> bool {
    fs::read_to_string(p.join("manifest.json")).ok().and_then(|t| jn::parse(&t).ok()).is_some_and(|m| m.get("ended_at").is_none_or(|e| *e == Json::Null))
}

fn run_log(sitting: &P) -> Option<PB> {
    if sitting.as_os_str().is_empty() {
        return None;
    }
    let mut v: Vec<PB> = fs::read_dir(sitting.join("runs")).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("run-")) && open_run(p)).collect();
    v.sort();
    v.pop().map(|p| p.join("log.txt"))
}

fn other(h: &str) -> Said {
    let who: String = if h.is_empty() { "Another sitting".to_string() } else { format!("Another sitting, {h},") };
    (St::Other, format!("{who} is open: Try in game touches nothing until it ends."))
}

fn failed(e: &str) -> Said {
    (St::Failed, format!("The game's state could not be read: {e}"))
}

struct In {
    hid: String,
    host: Box<dyn Host>,
    kept: Mutex<Kept>,
}

#[derive(Clone)]
pub struct Try(Arc<In>);

impl Try {
    pub fn new(hid: &str, host: Box<dyn Host>) -> Try {
        let k: Kept = Kept { st: St::Idle, text: LOOKING.to_string(), busy: false, polling: false, polled: None, log: None, pending: None };
        Try(Arc::new(In { hid: hid.to_string(), host, kept: Mutex::new(k) }))
    }

    pub fn get(&self) -> Json {
        let now: Dur = self.0.host.now();
        let mut k: MG<Kept> = self.0.kept();
        if !k.busy && !k.polling && k.polled.is_none_or(|p| now >= p + POLL) {
            k.polling = true;
            k.polled = Some(now);
            let me: Arc<In> = Arc::clone(&self.0);
            thread::spawn(move || me.refresh());
        }
        In::json(&k)
    }

    pub fn claim(&self) -> bool {
        let mut k: MG<Kept> = self.0.kept();
        !std::mem::replace(&mut k.busy, true)
    }

    pub fn release(&self) {
        self.0.kept().busy = false;
    }

    pub fn go(&self, game: PB, r: Rp, restart: bool) -> Json {
        let j: Json = {
            let mut k: MG<Kept> = self.0.kept();
            (k.st, k.text) = (St::Changing, CHANGING.to_string());
            In::json(&k)
        };
        let me: Arc<In> = Arc::clone(&self.0);
        thread::spawn(move || me.work(&game, &r, restart));
        j
    }

    pub fn open(&self) -> bool {
        !matches!(self.0.who(), Ok(Who::Nobody))
    }

    pub fn mark(&self) -> Option<(PB, u64)> {
        self.0.kept().log.as_ref().map(|l| (l.clone(), size(l)))
    }

    pub fn wrote(&self, at: Option<(PB, u64)>) {
        if at.is_some() {
            self.0.kept().pending = at;
        }
    }
}

impl In {
    fn kept(&self) -> MG<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn json(k: &Kept) -> Json {
        shown(k.st.name(), &k.text, k.st == St::Restart)
    }

    fn set(&self, s: Said) {
        let mut k: MG<Kept> = self.kept();
        (k.st, k.text) = s;
    }

    fn who(&self) -> Result<Who, String> {
        self.host.status().map(|s| who(&s, &self.hid))
    }

    fn refresh(&self) {
        let s: Result<Who, String> = self.who();
        let mut k: MG<Kept> = self.kept();
        k.polling = false;
        if k.busy {
            return;
        }
        let now: Said = match s {
            Err(e) => failed(&e),
            Ok(Who::Other(h)) => {
                k.log = None;
                other(&h)
            }
            Ok(Who::Nobody) => {
                (k.log, k.pending) = (None, None);
                match k.st {
                    St::Failed => return,
                    St::Starting | St::Open | St::Changing | St::Done | St::Restart => (St::Idle, CLOSED.to_string()),
                    _ => (St::Idle, IDLE.to_string()),
                }
            }
            Ok(Who::Ours { alive: false, .. }) => (St::Starting, STARTING.to_string()),
            Ok(Who::Ours { alive: true, sitting }) => {
                k.log = run_log(&sitting);
                if matches!(k.st, St::Done | St::Restart | St::Open) {
                    return;
                }
                (St::Open, OPEN.to_string())
            }
        };
        (k.st, k.text) = now;
    }

    fn work(&self, game: &P, r: &Rp, restart: bool) {
        let s: Said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.steps(game, r, restart))).unwrap_or_else(|_| (St::Failed, FAULT.to_string()));
        let mut k: MG<Kept> = self.kept();
        (k.st, k.text) = s;
        k.busy = false;
    }

    fn steps(&self, game: &P, r: &Rp, restart: bool) -> Said {
        if restart {
            return self.restart(game, r);
        }
        match self.who() {
            Err(e) => failed(&e),
            Ok(Who::Other(h)) => other(&h),
            Ok(Who::Nobody) => self.first(game, r),
            Ok(Who::Ours { alive: false, .. }) => (St::Starting, STILL_STARTING.to_string()),
            Ok(Who::Ours { alive: true, sitting }) => self.swap(game, r, &sitting),
        }
    }

    fn recheck(&self) -> Option<Said> {
        match self.who() {
            Ok(Who::Ours { alive: true, .. }) => None,
            Ok(Who::Other(h)) => Some(other(&h)),
            Ok(_) => Some((St::Idle, CLOSED_WAITING.to_string())),
            Err(e) => Some(failed(&e)),
        }
    }

    fn first(&self, game: &P, r: &Rp) -> Said {
        if let Err(e) = self.host.reserve(game, r) {
            return (St::Failed, format!("The test mod was not made ready: {e}"));
        }
        match self.who() {
            Ok(Who::Nobody) => {}
            Ok(Who::Other(h)) => return other(&h),
            Ok(Who::Ours { .. }) => return (St::Open, OPEN.to_string()),
            Err(e) => return failed(&e),
        }
        self.set((St::Starting, STARTING.to_string()));
        self.kept().pending = None;
        let mut c: Box<dyn Ends> = match self.host.launch(&self.hid) {
            Ok(c) => c,
            Err(e) => return (St::Failed, format!("The game was not started: {e}")),
        };
        let end: Dur = self.host.now() + START_WAIT;
        let mut t: Option<Tail> = None;
        loop {
            if let Some(e) = c.ended() {
                return (St::Failed, format!("The game was not started: {e}"));
            }
            if t.is_none()
                && let Ok(Who::Ours { sitting, .. }) = self.who()
                && let Some(l) = run_log(&sitting)
            {
                self.kept().log = Some(l.clone());
                t = Some(Tail { path: l, off: 0 });
            }
            if t.as_mut().is_some_and(|t| t.lines().iter().any(|l| loaded(l))) {
                return (St::Done, DONE_FIRST.to_string());
            }
            if self.host.now() >= end {
                return (St::Restart, LATE_START.to_string());
            }
            self.host.sleep(TICK);
        }
    }

    fn wait(&self, t: &mut Tail, mut see: impl FnMut(&str) -> Option<Got>) -> Got {
        let end: Dur = self.host.now() + SWAP_WAIT;
        loop {
            if let Some(g) = t.lines().iter().find_map(|l| see(l)) {
                return g;
            }
            if self.host.now() >= end {
                return Got::Late;
            }
            if let Some(s) = self.recheck() {
                return Got::Stop(s);
            }
            self.host.sleep(TICK);
        }
    }

    fn swap(&self, game: &P, r: &Rp, sitting: &P) -> Said {
        let Some(log) = run_log(sitting) else {
            return (St::Starting, STILL_STARTING.to_string());
        };
        let run: &P = log.parent().unwrap_or(sitting);
        self.kept().log = Some(log.clone());
        self.set((St::Changing, CHANGING.to_string()));
        if let Some(s) = self.recheck() {
            return s;
        }
        if let Err(e) = self.host.ls4(run, &["raw", KILL]).and_then(|l| killed(&l)) {
            return (St::Failed, format!("The Club Moblins in the game were not removed, so no new one was made: {e}"));
        }
        let mark: (PB, u64) = (log.clone(), size(&log));
        match self.host.put(game, r) {
            Ok(true) => self.kept().pending = Some(mark),
            Ok(false) => {}
            Err(e) if e.contains(NO_ROOM) => return (St::Restart, format!("{NO_ROOM}: {PRESS_RESTART}")),
            Err(e) => return (St::Failed, format!("The test mod was not changed: {e}")),
        }
        let from: Option<u64> = {
            let mut k: MG<Kept> = self.kept();
            if k.pending.as_ref().is_some_and(|p| p.0 != log) {
                k.pending = None;
            }
            k.pending.as_ref().map(|p| p.1)
        };
        if let Some(off) = from {
            let mut seen: bool = false;
            let g: Got = self.wait(&mut Tail { path: log.clone(), off }, |l| {
                seen |= served(l);
                match held(l) {
                    Some(n) if n > 0 => Some(Got::Held),
                    Some(_) if seen => Some(Got::Yes),
                    _ => None,
                }
            });
            match g {
                Got::Yes => self.kept().pending = None,
                g => return Self::ended(g, LATE_SERVED),
            }
        }
        if let Some(s) = self.recheck() {
            return s;
        }
        let mut t: Tail = Tail { off: size(&log), path: log.clone() };
        if let Err(e) = self.host.ls4(run, &["spawn", ENEMY, "--dist", "9"]) {
            return (St::Failed, format!("The new Club Moblin was not made: {e}"));
        }
        match self.wait(&mut t, |l| loaded(l).then_some(Got::Yes)) {
            Got::Yes => (St::Done, DONE.to_string()),
            g => Self::ended(g, LATE_LOAD),
        }
    }

    fn ended(g: Got, late: &str) -> Said {
        match g {
            Got::Yes => (St::Done, DONE.to_string()),
            Got::Held => (St::Restart, HELD.to_string()),
            Got::Late => (St::Restart, late.to_string()),
            Got::Stop(s) => s,
        }
    }

    fn restart(&self, game: &P, r: &Rp) -> Said {
        match self.who() {
            Ok(Who::Ours { .. }) => {}
            Ok(Who::Nobody) => return self.first(game, r),
            Ok(Who::Other(h)) => return other(&h),
            Err(e) => return failed(&e),
        }
        self.set((St::Starting, STARTING.to_string()));
        if let Err(e) = self.host.stop() {
            return (St::Failed, format!("The game was not closed: {e}"));
        }
        let end: Dur = self.host.now() + STOP_WAIT;
        loop {
            match self.who() {
                Ok(Who::Nobody) => return self.first(game, r),
                Ok(Who::Other(h)) => return other(&h),
                Ok(Who::Ours { .. }) => {}
                Err(e) => return failed(&e),
            }
            if self.host.now() >= end {
                return (St::Failed, LATE_STOP.to_string());
            }
            self.host.sleep(TICK);
        }
    }
}

struct Launched {
    child: Child,
    out: PB,
}

impl Ends for Launched {
    fn ended(&mut self) -> Option<String> {
        match self.child.try_wait() {
            Ok(None) => None,
            Err(e) => Some(format!("the launcher could not be watched ({e})")),
            Ok(Some(_)) => {
                let t: String = fs::read(&self.out).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let j: Option<Json> = t.rfind("\n{").map(|i| i + 1).or(t.starts_with('{').then_some(0)).and_then(|i| jn::parse(&t[i..]).ok());
                let why: Option<String> = j.as_ref().and_then(|j| j.get("error")).and_then(Json::as_str).filter(|e| !e.is_empty()).map(str::to_string);
                Some(why.or_else(|| t.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string())).unwrap_or_else(|| "the launcher ended without saying why".to_string()))
            }
        }
    }
}

fn ls4_end(cmd: &str, code: Option<i32>, lines: Vec<String>) -> Result<Vec<String>, String> {
    let last: String = lines.iter().rev().find(|l| !l.trim().is_empty()).map_or_else(|| "it said nothing".to_string(), |l| l.trim().to_string());
    match code {
        Some(0) => Ok(lines),
        Some(n) => Err(format!("ls4ctl {cmd} ended with code {n}: {last}")),
        None => Err(format!("ls4ctl {cmd} did not finish: {last}")),
    }
}

fn killed(lines: &[String]) -> Result<(), String> {
    let said: Option<Json> = lines.iter().rev().filter_map(|l| jn::parse(l.trim()).ok()).find(|j| j.get("applied").is_some());
    match said {
        Some(j) if j.get("applied") == Some(&Json::Bool(true)) => Ok(()),
        Some(j) => Err(j.get("why").and_then(Json::as_str).unwrap_or("the tool did not say why").to_string()),
        None => Err(format!("the tool's answer does not say whether they were: {}", lines.iter().rev().find(|l| !l.trim().is_empty()).map_or("it said nothing", |l| l.trim()))),
    }
}

pub struct Real {
    tools: PB,
    m: PB,
    start: Inst,
}

impl Real {
    pub fn new(tools: PB, m: PB) -> Real {
        Real { tools, m, start: Inst::now() }
    }

    fn launcher(&self, args: &[&str]) -> Cmd {
        let mut c: Cmd = Cmd::new(crate::editor_live::python_bin());
        c.arg("-I").arg(LAUNCHER.iter().fold(self.tools.clone(), |p, s| p.join(s))).args(args).current_dir(&self.tools).stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            c.creation_flags(0x0800_0000 | 0x0000_0200);
        }
        c
    }

    fn said(&self, args: &[&str]) -> Result<Json, String> {
        let o: std::process::Output = self.launcher(args).output().map_err(|e| format!("the launcher can't be started ({e})"))?;
        let t: String = String::from_utf8_lossy(&o.stdout).into_owned();
        jn::parse(t.trim()).map_err(|_| format!("the launcher's {} answer is not JSON: {}", args[0], t.trim()))
    }
}

impl Host for Real {
    fn status(&self) -> Result<Json, String> {
        self.said(&["status"])
    }

    fn launch(&self, hid: &str) -> Result<Box<dyn Ends>, String> {
        let out: PB = std::env::temp_dir().join(format!("ootrr-devtools-fight-try-{}.txt", std::process::id()));
        let f: fs::File = fs::File::create(&out).map_err(|e| format!("{} can't be written ({e})", out.display()))?;
        let f2: fs::File = f.try_clone().map_err(|e| e.to_string())?;
        let child: Child = self.launcher(&["launch", hid]).stdout(f).stderr(f2).spawn().map_err(|e| format!("the launcher can't be started ({e})"))?;
        Ok(Box::new(Launched { child, out }))
    }

    fn stop(&self) -> Result<(), String> {
        let j: Json = self.said(&["stop"])?;
        if j.get("ok") == Some(&Json::Bool(true)) { Ok(()) } else { Err(j.get("error").and_then(Json::as_str).unwrap_or("the launcher refused").to_string()) }
    }

    fn ls4(&self, run: &P, args: &[&str]) -> Result<Vec<String>, String> {
        let mut v: Vec<String> = vec![crate::editor_live::python_bin().to_string(), "-I".to_string(), crate::warp::ls4ctl_of(&self.tools).to_string_lossy().into_owned(), "--run".to_string(), run.to_string_lossy().into_owned()];
        v.extend(args.iter().map(|a| a.to_string()));
        let out: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let keep: Arc<Mutex<Vec<String>>> = Arc::clone(&out);
        let code: Option<i32> = crate::warp::run(&v, LS4_WAIT, Arc::new(move |l: &str| keep.lock().unwrap_or_else(PoisonError::into_inner).push(l.to_string())))?;
        let lines: Vec<String> = std::mem::take(&mut *out.lock().unwrap_or_else(PoisonError::into_inner));
        ls4_end(args[0], code, lines)
    }

    fn reserve(&self, game: &P, r: &Rp) -> Result<(), String> {
        let _g: MG<'static, ()> = crate::data_lock::hold();
        crate::fight_mod::reserve(&self.m, game, r).map(|_| ()).map_err(|e| e.to_string())
    }

    fn put(&self, game: &P, r: &Rp) -> Result<bool, String> {
        let _g: MG<'static, ()> = crate::data_lock::hold();
        crate::fight_mod::put(&self.m, game, r).map(|x| x.1).map_err(|e| e.to_string())
    }

    fn now(&self) -> Dur {
        self.start.elapsed()
    }

    fn sleep(&self, d: Dur) {
        thread::sleep(d);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ootrr_core::fight::recipe as rc;

    pub const HID: &str = "h9";
    const SERVED: &str = "[hos host] mods: hot reload: Pack/Actor/Enemy_C_MoblinClub.pack.zs changed: served anew from its next load";
    const SUMMARY: &str = "[hos host] mods: hot reload: local/fight-try: rebuilt while the game runs, 1 paths served anew from their next load, 0 held to the next start, 200 ms";
    const HELD_LINE: &str = "[hos host] mods: hot reload: local/fight-try: rebuilt while the game runs, 0 paths served anew from their next load, 1 held to the next start, 200 ms";
    const RESTART_NOTE: &str = "[hos sead::MainThread] mods: 1 changed path was loaded by the game (x): parts of this change may need a restart to show";
    const LOADED: &str = r"[hos ARes Loading 0] mods: Pack/Actor/Enemy_C_MoblinClub.pack.zs <- C:\m\Enemy_C_MoblinClub.pack.zs";
    const KILLED: &str = r#"{"applied": true, "found": 1, "killed": 1, "actors": [], "failed": [], "ok": true}"#;
    const NONE_FOUND: &str = r#"{"applied": true, "found": 0, "killed": 0, "actors": [], "failed": [], "ok": true}"#;
    const NOT_KILLED: &str = r#"{"applied": false, "found": 1, "killed": 0, "actors": [], "failed": [{"key": "k1", "code": "refused", "why": "busy"}], "why": "1 of 1 not killed: busy", "ok": true}"#;

    #[derive(Clone)]
    pub enum Ev {
        Line(&'static str),
        Status(Json),
        End(&'static str),
    }

    pub struct Fake {
        pub calls: Mutex<Vec<String>>,
        status: Mutex<Json>,
        clock: Mutex<Dur>,
        on: Mutex<Vec<(&'static str, u32, Ev)>>,
        due: Mutex<Vec<(u32, Ev)>>,
        put: Result<bool, String>,
        kill: Result<Vec<String>, String>,
        panics: bool,
        end: Arc<Mutex<Option<String>>>,
        pub log: PB,
        pub sitting: PB,
    }

    struct FakeEnds(Arc<Mutex<Option<String>>>);

    impl Ends for FakeEnds {
        fn ended(&mut self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
    }

    pub fn nobody() -> Json {
        jn::parse(r#"{"active": false, "status": "ended", "hid": "h9", "sitting": "", "game_alive": false, "last_error": ""}"#).unwrap()
    }

    fn sitting(name: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-devtools-fight-try-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let r: PB = d.join("runs").join("run-1");
        fs::create_dir_all(&r).unwrap();
        fs::write(r.join("manifest.json"), r#"{"pid": 1}"#).unwrap();
        fs::write(r.join("log.txt"), "[hos host] booted\n").unwrap();
        let old: PB = d.join("runs").join("run-2");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("manifest.json"), r#"{"pid": 1, "ended_at": 5}"#).unwrap();
        fs::write(old.join("log.txt"), format!("{LOADED}\n{SERVED}\n{SUMMARY}\n")).unwrap();
        d
    }

    impl Fake {
        pub fn new(name: &str, status: Json) -> Fake {
            let s: PB = sitting(name);
            Fake { calls: Mutex::new(Vec::new()), status: Mutex::new(status), clock: Mutex::new(Dur::ZERO), on: Mutex::new(Vec::new()), due: Mutex::new(Vec::new()), put: Ok(true), kill: Ok(vec![KILLED.to_string()]), panics: false, end: Arc::new(Mutex::new(None)), log: s.join("runs").join("run-1").join("log.txt"), sitting: s }
        }

        pub fn ours(&self, alive: bool) -> Json {
            Json::obj().with("active", Json::Bool(true)).with("status", Json::Str("running".to_string())).with("hid", Json::Str(HID.to_string())).with("sitting", Json::Str(self.sitting.to_string_lossy().into_owned())).with("game_alive", Json::Bool(alive)).with("last_error", Json::Str(String::new()))
        }

        fn on(self, call: &'static str, after: u32, e: Ev) -> Fake {
            self.on.lock().unwrap().push((call, after, e));
            self
        }

        fn apply(&self, e: Ev) {
            match e {
                Ev::Line(l) => {
                    let mut t: String = fs::read_to_string(&self.log).unwrap();
                    t.push_str(l);
                    t.push('\n');
                    fs::write(&self.log, t).unwrap();
                    let kind: &str = if loaded(l) {
                        "loaded"
                    } else if served(l) {
                        "served"
                    } else if held(l).is_some() {
                        "summary"
                    } else {
                        "note"
                    };
                    self.calls.lock().unwrap().push(kind.to_string());
                }
                Ev::Status(j) => *self.status.lock().unwrap() = j,
                Ev::End(s) => *self.end.lock().unwrap() = Some(s.to_string()),
            }
        }

        fn call(&self, name: &str) {
            self.calls.lock().unwrap().push(name.to_string());
            let mut on: MG<Vec<(&'static str, u32, Ev)>> = self.on.lock().unwrap();
            let (now, later): (Vec<_>, Vec<_>) = on.drain(..).partition(|x| x.0 == name);
            *on = later;
            drop(on);
            for (_, n, e) in now {
                if n == 0 {
                    self.apply(e);
                } else {
                    self.due.lock().unwrap().push((n, e));
                }
            }
        }

        pub fn done(&self) -> Vec<String> {
            self.calls.lock().unwrap().iter().filter(|c| *c != "status").cloned().collect()
        }
    }

    impl Host for Fake {
        fn status(&self) -> Result<Json, String> {
            self.call("status");
            Ok(self.status.lock().unwrap().clone())
        }
        fn launch(&self, _: &str) -> Result<Box<dyn Ends>, String> {
            self.call("launch");
            Ok(Box::new(FakeEnds(Arc::clone(&self.end))))
        }
        fn stop(&self) -> Result<(), String> {
            self.call("stop");
            Ok(())
        }
        fn ls4(&self, run: &P, args: &[&str]) -> Result<Vec<String>, String> {
            assert_eq!(run, self.log.parent().unwrap());
            let name: &str = if args[0] == "raw" { "kill" } else { "spawn" };
            self.call(name);
            if name == "kill" { self.kill.clone() } else { Ok(Vec::new()) }
        }
        fn reserve(&self, _: &P, _: &Rp) -> Result<(), String> {
            self.call("reserve");
            Ok(())
        }
        fn put(&self, _: &P, _: &Rp) -> Result<bool, String> {
            self.call("put");
            if self.panics {
                panic!("a fault in put");
            }
            self.put.clone()
        }
        fn now(&self) -> Dur {
            *self.clock.lock().unwrap()
        }
        fn sleep(&self, d: Dur) {
            *self.clock.lock().unwrap() += d;
            let mut ready: Vec<Ev> = Vec::new();
            {
                let mut due: MG<Vec<(u32, Ev)>> = self.due.lock().unwrap();
                for x in due.iter_mut() {
                    x.0 -= 1;
                }
                let (now, later): (Vec<_>, Vec<_>) = due.drain(..).partition(|x| x.0 == 0);
                *due = later;
                ready.extend(now.into_iter().map(|x| x.1));
            }
            for e in ready {
                self.apply(e);
            }
        }
    }

    impl<T: Host> Host for Arc<T> {
        fn status(&self) -> Result<Json, String> {
            T::status(self)
        }
        fn launch(&self, h: &str) -> Result<Box<dyn Ends>, String> {
            T::launch(self, h)
        }
        fn stop(&self) -> Result<(), String> {
            T::stop(self)
        }
        fn ls4(&self, run: &P, args: &[&str]) -> Result<Vec<String>, String> {
            T::ls4(self, run, args)
        }
        fn reserve(&self, g: &P, r: &Rp) -> Result<(), String> {
            T::reserve(self, g, r)
        }
        fn put(&self, g: &P, r: &Rp) -> Result<bool, String> {
            T::put(self, g, r)
        }
        fn now(&self) -> Dur {
            T::now(self)
        }
        fn sleep(&self, d: Dur) {
            T::sleep(self, d)
        }
    }

    fn rp() -> Rp {
        rc::parse(crate::fight::tests::SHIPPED).unwrap()
    }

    pub fn tried(f: &Arc<Fake>) -> Try {
        Try::new(HID, Box::new(Arc::clone(f)))
    }

    fn run(t: &Try, restart: bool) -> Json {
        assert!(t.claim());
        t.0.work(P::new("game"), &rp(), restart);
        let k: MG<Kept> = t.0.kept();
        assert!(!k.busy);
        In::json(&k)
    }

    fn press(f: &Arc<Fake>, restart: bool) -> Json {
        run(&tried(f), restart)
    }

    fn is(j: &Json, st: &str, text: &str) {
        assert_eq!(j, &shown(st, text, st == "restart"));
    }

    fn alive(name: &str) -> Fake {
        let f: Fake = Fake::new(name, nobody());
        let o: Json = f.ours(true);
        *f.status.lock().unwrap() = o;
        f
    }

    fn gone(f: &Fake) {
        let _ = fs::remove_dir_all(&f.sitting);
    }

    #[test]
    fn feat_first_press_starts_our_game_and_is_done_once_his_pack_is_loaded() {
        let f: Fake = Fake::new("first", nobody());
        let o: Json = f.ours(true);
        let f: Arc<Fake> = Arc::new(f.on("launch", 1, Ev::Status(o)).on("launch", 3, Ev::Line(RESTART_NOTE)).on("launch", 4, Ev::Line(LOADED)));
        let j: Json = press(&f, false);
        println!("{j}");
        is(&j, "done", DONE_FIRST);
        assert_eq!(f.done(), ["reserve", "launch", "note", "loaded"]);
        gone(&f);
    }

    #[test]
    fn feat_a_changed_fight_kills_puts_waits_for_served_then_spawns_and_waits_for_the_load() {
        let f: Arc<Fake> = Arc::new(alive("second").on("put", 1, Ev::Line(RESTART_NOTE)).on("put", 2, Ev::Line(SERVED)).on("put", 2, Ev::Line(SUMMARY)).on("spawn", 1, Ev::Line(LOADED)));
        let j: Json = press(&f, false);
        println!("{j}");
        is(&j, "done", DONE);
        assert_eq!(f.done(), ["kill", "put", "note", "served", "summary", "spawn", "loaded"]);
        gone(&f);
    }

    #[test]
    fn feat_the_same_fight_again_is_spawned_without_a_wait() {
        let mut f: Fake = alive("same");
        f.put = Ok(false);
        let f: Arc<Fake> = Arc::new(f.on("spawn", 1, Ev::Line(LOADED)));
        is(&press(&f, false), "done", DONE);
        assert_eq!(f.done(), ["kill", "put", "spawn", "loaded"]);
        assert!(f.now() < Dur::from_secs(2));
        gone(&f);
    }

    #[test]
    fn bug_a_try_right_after_a_save_spawns_before_the_game_took_the_saved_fight() {
        let mut f: Fake = alive("after-save");
        f.put = Ok(false);
        let f: Arc<Fake> = Arc::new(f.on("put", 1, Ev::Line(SERVED)).on("put", 1, Ev::Line(SUMMARY)).on("spawn", 1, Ev::Line(LOADED)));
        let t: Try = tried(&f);
        t.0.refresh();
        t.wrote(t.mark());
        is(&run(&t, false), "done", DONE);
        assert_eq!(f.done(), ["kill", "put", "served", "summary", "spawn", "loaded"]);
        let f2: Arc<Fake> = Arc::new({
            let mut g: Fake = alive("after-save-came");
            g.put = Ok(false);
            g.on("spawn", 1, Ev::Line(LOADED))
        });
        let t: Try = tried(&f2);
        t.0.refresh();
        t.wrote(t.mark());
        f2.apply(Ev::Line(SERVED));
        f2.apply(Ev::Line(SUMMARY));
        is(&run(&t, false), "done", DONE);
        assert_eq!(f2.done(), ["served", "summary", "kill", "put", "spawn", "loaded"]);
        assert!(f2.now() < Dur::from_secs(2));
        gone(&f);
        gone(&f2);
    }

    #[test]
    fn feat_a_held_file_asks_for_a_restart_and_spawns_nothing() {
        let f: Arc<Fake> = Arc::new(alive("held").on("put", 1, Ev::Line(HELD_LINE)));
        is(&press(&f, false), "restart", HELD);
        assert_eq!(f.done(), ["kill", "put", "summary"]);
        gone(&f);
    }

    #[test]
    fn feat_a_served_line_that_never_comes_asks_for_a_restart_after_15_seconds() {
        let f: Arc<Fake> = Arc::new(alive("late"));
        is(&press(&f, false), "restart", LATE_SERVED);
        assert_eq!(f.done(), ["kill", "put"]);
        assert!(f.now() >= SWAP_WAIT && f.now() < SWAP_WAIT + Dur::from_secs(2), "{:?}", f.now());
        gone(&f);
    }

    #[test]
    fn feat_a_fight_past_the_kept_room_asks_for_a_restart() {
        let mut f: Fake = alive("no-room");
        f.put = Err(NO_ROOM.to_string());
        let f: Arc<Fake> = Arc::new(f);
        is(&press(&f, false), "restart", &format!("{NO_ROOM}: {PRESS_RESTART}"));
        assert_eq!(f.done(), ["kill", "put"]);
        gone(&f);
    }

    #[test]
    fn feat_a_failed_kill_writes_and_spawns_nothing() {
        let mut f: Fake = alive("kill");
        f.kill = ls4_end("raw", Some(2), vec!["ls4ctl: no answer from the game".to_string(), String::new()]);
        let f: Arc<Fake> = Arc::new(f);
        is(&press(&f, false), "failed", "The Club Moblins in the game were not removed, so no new one was made: ls4ctl raw ended with code 2: ls4ctl: no answer from the game");
        assert_eq!(f.done(), ["kill"]);
        gone(&f);
    }

    #[test]
    fn bug_a_kill_the_tool_says_was_not_applied_writes_and_spawns_nothing() {
        let mut f: Fake = alive("not-killed");
        f.kill = ls4_end("raw", Some(0), vec!["[kit] kill_all".to_string(), NOT_KILLED.to_string()]);
        let f: Arc<Fake> = Arc::new(f);
        is(&press(&f, false), "failed", "The Club Moblins in the game were not removed, so no new one was made: 1 of 1 not killed: busy");
        assert_eq!(f.done(), ["kill"]);
        gone(&f);
    }

    #[test]
    fn feat_a_kill_that_found_no_club_moblin_goes_on_to_spawn_one() {
        let mut f: Fake = alive("none-found");
        f.put = Ok(false);
        f.kill = Ok(vec![NONE_FOUND.to_string()]);
        let f: Arc<Fake> = Arc::new(f.on("spawn", 1, Ev::Line(LOADED)));
        is(&press(&f, false), "done", DONE);
        assert_eq!(f.done(), ["kill", "put", "spawn", "loaded"]);
        let mut silent: Fake = alive("kill-silent");
        silent.kill = Ok(vec!["done".to_string()]);
        let silent: Arc<Fake> = Arc::new(silent);
        assert_eq!(press(&silent, false).get("state"), Some(&Json::Str("failed".to_string())));
        assert_eq!(silent.done(), ["kill"]);
        gone(&f);
        gone(&silent);
    }

    #[test]
    fn bug_a_worker_that_panics_frees_the_button_and_says_so() {
        let mut f: Fake = alive("panics");
        f.panics = true;
        let f: Arc<Fake> = Arc::new(f);
        let t: Try = tried(&f);
        is(&run(&t, false), "failed", FAULT);
        assert!(t.claim());
        gone(&f);
    }

    #[test]
    fn feat_the_game_closing_while_waiting_goes_back_to_idle_and_spawns_nothing() {
        let f: Arc<Fake> = Arc::new(alive("closes").on("put", 2, Ev::Status(nobody())));
        is(&press(&f, false), "idle", CLOSED_WAITING);
        assert_eq!(f.done(), ["kill", "put"]);
        gone(&f);
    }

    #[test]
    fn feat_another_sitting_is_never_touched() {
        let f: Fake = Fake::new("other", nobody());
        let o: Json = f.ours(true).with("hid", Json::Str("h3".to_string()));
        *f.status.lock().unwrap() = o;
        let f: Arc<Fake> = Arc::new(f);
        let text: &str = "Another sitting, h3, is open: Try in game touches nothing until it ends.";
        is(&press(&f, false), "other", text);
        is(&press(&f, true), "other", text);
        assert_eq!(*f.calls.lock().unwrap(), ["status", "status"]);
        gone(&f);
    }

    #[test]
    fn feat_two_presses_at_once_get_one_worker() {
        let f: Arc<Fake> = Arc::new(Fake::new("two", nobody()));
        let t: Try = tried(&f);
        let t2: Try = t.clone();
        assert!(t.claim());
        assert!(!t2.claim());
        t.release();
        assert!(t2.claim());
        gone(&f);
    }

    #[test]
    fn feat_restart_closes_our_game_and_starts_it_again() {
        let f: Fake = alive("restart");
        let o: Json = f.ours(true);
        let f: Arc<Fake> = Arc::new(f.on("stop", 1, Ev::Status(nobody())).on("launch", 1, Ev::Status(o)).on("launch", 2, Ev::Line(LOADED)));
        is(&press(&f, true), "done", DONE_FIRST);
        assert_eq!(f.done(), ["stop", "reserve", "launch", "loaded"]);
        gone(&f);
    }

    #[test]
    fn feat_a_launcher_refusal_is_said_in_the_text() {
        let f: Arc<Fake> = Arc::new(Fake::new("refused", nobody()).on("launch", 0, Ev::End("REFUSED: mode is stop; switch to full-auto before launching")));
        is(&press(&f, false), "failed", "The game was not started: REFUSED: mode is stop; switch to full-auto before launching");
        assert_eq!(f.done(), ["reserve", "launch"]);
        gone(&f);
    }

    #[test]
    fn feat_the_kept_state_follows_the_game_between_presses() {
        let f: Arc<Fake> = Arc::new(alive("between"));
        let t: Try = tried(&f);
        is(&In::json(&t.0.kept()), "idle", LOOKING);
        t.0.refresh();
        is(&In::json(&t.0.kept()), "open", OPEN);
        assert_eq!(t.mark().map(|m| m.0), Some(f.log.clone()));
        assert!(t.open());
        t.0.set((St::Done, DONE.to_string()));
        t.0.refresh();
        is(&In::json(&t.0.kept()), "done", DONE);
        *f.status.lock().unwrap() = nobody();
        t.0.refresh();
        is(&In::json(&t.0.kept()), "idle", CLOSED);
        assert_eq!(t.mark(), None);
        assert!(!t.open());
        t.0.refresh();
        is(&In::json(&t.0.kept()), "idle", IDLE);
        gone(&f);
    }

    pub fn settle(f: &Fake, t: &Try, calls: usize) {
        for _ in 0..200 {
            let k: MG<Kept> = t.0.kept();
            if !k.busy && !k.polling && f.calls.lock().unwrap().len() >= calls {
                return;
            }
            drop(k);
            thread::sleep(Dur::from_millis(10));
        }
        panic!("the worker did not end: {:?}", f.calls.lock().unwrap());
    }

    #[test]
    fn feat_a_page_that_asks_often_reads_the_game_at_most_every_2_seconds() {
        let f: Arc<Fake> = Arc::new(alive("poll"));
        let t: Try = tried(&f);
        is(&t.get(), "idle", LOOKING);
        settle(&f, &t, 1);
        is(&t.get(), "open", OPEN);
        is(&t.get(), "open", OPEN);
        assert_eq!(*f.calls.lock().unwrap(), ["status"]);
        f.sleep(POLL);
        t.get();
        settle(&f, &t, 2);
        assert_eq!(*f.calls.lock().unwrap(), ["status", "status"]);
        gone(&f);
    }

    #[test]
    fn feat_the_log_is_read_on_from_its_offset_and_a_cut_log_starts_again() {
        let d: PB = std::env::temp_dir().join(format!("ootrr-devtools-fight-try-tail-{}.txt", std::process::id()));
        fs::write(&d, "a\nb").unwrap();
        let mut t: Tail = Tail { path: d.clone(), off: 0 };
        assert_eq!(t.lines(), ["a"]);
        fs::write(&d, "a\nb\u{e9}c\n").unwrap();
        assert_eq!(t.lines(), ["b\u{e9}c"]);
        fs::write(&d, b"x\xff\n").unwrap();
        assert_eq!(t.lines(), ["x\u{fffd}"]);
        let _ = fs::remove_file(&d);
    }

    #[test]
    fn feat_the_launchers_lines_are_read() {
        assert!(loaded(LOADED) && !loaded(SERVED));
        assert!(served(SERVED) && !served(SUMMARY));
        assert_eq!((held(SUMMARY), held(HELD_LINE), held(RESTART_NOTE)), (Some(0), Some(1), None));
    }
}
