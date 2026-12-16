use std::collections::{BTreeMap as BM, VecDeque as VD};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write as W};
use std::net::{SocketAddr, TcpStream};
use std::path::Path as P;
use std::process::{Child, ChildStdout, Command as Cmd, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration as Dur, Instant as Inst, SystemTime, UNIX_EPOCH};

use ootrr_core::json::{self, Json};

pub const MAX_WANT: usize = 64;
const KEPT: usize = 4000;
const SENT: usize = 1000;
const EVERY: i64 = 6;
const IDLE: Dur = Dur::from_secs(180);
const RETRY: Dur = Dur::from_secs(5);
const SLICE: Dur = Dur::from_millis(500);
const REPLY: Dur = Dur::from_secs(20);
const BACK: Dur = Dur::from_secs(60);
const SERVING: &str = "mod mcp: serving MCP on ";

const HOST_PY: &str = r##"import os, subprocess, sys, threading
sys.path.insert(0, sys.argv[1])
import sitecfg
exe = sitecfg.v4_mcp_builder()
if not os.path.isfile(exe):
    print("no Longshot builder with the HTTP server was found", flush=True)
    sys.exit(1)
p = subprocess.Popen([exe, "mod", "mcp", "--http", "127.0.0.1:0", "--read-only", "--socket", sys.argv[2]], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
up = threading.Event()
def late():
    if not up.wait(30):
        p.kill()
def pump():
    for line in p.stderr:
        if "serving MCP on" in line:
            up.set()
        print(line.rstrip(), flush=True)
    os._exit(1)
threading.Thread(target=late, daemon=True).start()
threading.Thread(target=pump, daemon=True).start()
sys.stdin.read()
p.kill()
"##;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Off,
    Starting,
    On,
    Failed,
}

struct Change {
    seq: u64,
    t: i64,
    hex: String,
    old: Json,
    new: Json,
    map: Json,
    pos: Json,
    event: Json,
}

struct Book {
    run: u64,
    pid: Option<u32>,
    state: State,
    why: String,
    ended: Option<Inst>,
    closed: Option<Inst>,
    asked: Inst,
    seq: u64,
    missed: i64,
    log: VD<Change>,
    values: BM<String, Json>,
    base: BM<String, Json>,
    want: Vec<String>,
}

#[derive(Clone)]
pub struct Watcher {
    book: Arc<Mutex<Book>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_millis()).ok()).unwrap_or(0)
}

pub fn want_of(text: &str) -> Vec<String> {
    let ok = |s: &&str| s.len() == 10 && s.starts_with("0x") && s[2..].bytes().all(|b| b.is_ascii_hexdigit());
    let mut v: Vec<String> = text.split(',').map(str::trim).filter(|s| s.is_ascii()).filter(ok).map(str::to_ascii_lowercase).collect();
    v.sort();
    v.dedup();
    v.truncate(MAX_WANT);
    v
}

impl Default for Watcher {
    fn default() -> Watcher {
        Watcher { book: Arc::new(Mutex::new(Book { run: 0, pid: None, state: State::Off, why: String::new(), ended: None, closed: None, asked: Inst::now(), seq: 0, missed: 0, log: VD::new(), values: BM::new(), base: BM::new(), want: Vec::new() })) }
    }
}

impl Book {
    fn take(&mut self, game: &Json, t: i64, side: bool) {
        if let Some(all) = game.get("flags").and_then(Json::as_obj) {
            for (k, v) in all {
                let hex: String = k.to_ascii_lowercase();
                if !side || !self.base.contains_key(&hex) {
                    self.base.insert(hex.clone(), v.clone());
                }
                self.values.insert(hex, v.clone());
            }
        }
        if let Some(all) = game.get("changed").and_then(Json::as_obj) {
            let of = |k: &str| game.get(k).cloned().unwrap_or(Json::Null);
            for (k, v) in all {
                let hex: String = k.to_ascii_lowercase();
                let old: Json = self.base.insert(hex.clone(), v.clone()).unwrap_or(Json::Null);
                self.values.insert(hex.clone(), v.clone());
                self.seq += 1;
                self.log.push_back(Change { seq: self.seq, t, hex, old, new: v.clone(), map: of("map"), pos: of("pos"), event: of("event") });
            }
            while self.log.len() > KEPT {
                self.log.pop_front();
            }
        }
        self.missed += game.get("more").and_then(Json::as_i64).unwrap_or(0);
    }

    fn told(&self, since: u64) -> Json {
        let since: u64 = if since > self.seq { 0 } else { since };
        let fresh: Vec<&Change> = self.log.iter().filter(|c| c.seq > since).collect();
        let skip: usize = fresh.len().saturating_sub(SENT);
        let changes: Vec<Json> = fresh[skip..]
            .iter()
            .map(|c| {
                Json::obj()
                    .with("seq", Json::Int(c.seq as i64))
                    .with("t", Json::Int(c.t))
                    .with("hex", c.hex.as_str().into())
                    .with("old", c.old.clone())
                    .with("new", c.new.clone())
                    .with("map", c.map.clone())
                    .with("pos", c.pos.clone())
                    .with("event", c.event.clone())
            })
            .collect();
        let mut values: Json = Json::obj();
        for k in &self.want {
            if let Some(v) = self.values.get(k) {
                values.put(k, v.clone());
            }
        }
        let state: &str = match self.state {
            _ if self.restarting() => "restarting",
            State::Off => "off",
            State::Starting => "starting",
            State::On => "on",
            State::Failed => "failed",
        };
        let why: &str = if self.restarting() { "game restarting" } else { &self.why };
        Json::obj()
            .with("state", state.into())
            .with("why", why.into())
            .with("pid", self.pid.map(|p| Json::Int(i64::from(p))).unwrap_or(Json::Null))
            .with("run", Json::Int(self.run as i64))
            .with("seq", Json::Int(self.seq as i64))
            .with("missed", Json::Int(self.missed))
            .with("changes", Json::Arr(changes))
            .with("values", values)
    }

    fn restarting(&self) -> bool {
        self.state != State::On && self.closed.is_some_and(|t| t.elapsed() < BACK)
    }

    fn start(&mut self, pid: u32) -> Option<u64> {
        let same: bool = self.pid == Some(pid);
        let busy: bool = same && matches!(self.state, State::Starting | State::On);
        let soon: bool = same && self.state == State::Failed && self.ended.is_some_and(|t| t.elapsed() < RETRY);
        if busy || soon {
            return None;
        }
        if !same {
            self.log.clear();
            self.missed = 0;
        }
        self.values.clear();
        self.base.clear();
        self.run += 1;
        self.pid = Some(pid);
        self.state = State::Starting;
        self.why = String::new();
        Some(self.run)
    }

    fn followed(&mut self, run: u64) {
        if self.run == run {
            self.state = State::On;
        }
    }

    fn ended(&mut self, run: u64, got: Result<(), String>) {
        if self.run == run {
            if self.state == State::On && got.is_err() {
                self.closed = Some(Inst::now());
            }
            self.ended = Some(Inst::now());
            self.state = if got.is_ok() { State::Off } else { State::Failed };
            self.why = got.err().unwrap_or_default();
        }
    }
}

impl Watcher {
    pub fn ask(&self, tools: &P, pid: u32, pipe: &str, want: Vec<String>, since: u64) -> Json {
        let mut b: MutexGuard<Book> = lock(&self.book);
        b.asked = Inst::now();
        b.want = want;
        if let Some(run) = b.start(pid) {
            let (me, core, pipe): (Watcher, String, String) = (self.clone(), tools.join("tools").join("core").to_string_lossy().into_owned(), pipe.to_string());
            thread::spawn(move || {
                let got: Result<(), String> = me.follow(run, &core, &pipe);
                lock(&me.book).ended(run, got);
            });
        }
        b.told(since)
    }

    pub fn idle(&self, why: &str, since: u64) -> Json {
        let b: MutexGuard<Book> = lock(&self.book);
        let mut j: Json = b.told(since);
        if !b.restarting() {
            j.put("state", "off".into());
            j.put("why", why.into());
        }
        j
    }

    fn wanted(&self, run: u64) -> Option<Vec<String>> {
        let b: MutexGuard<Book> = lock(&self.book);
        (b.run == run && b.asked.elapsed() < IDLE).then(|| b.want.clone())
    }

    fn follow(&self, run: u64, core: &str, pipe: &str) -> Result<(), String> {
        let mut c: Child = Cmd::new("python").args(["-I", "-u", "-c", HOST_PY, core, pipe]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("couldn't start python: {e}"))?;
        let got: Result<(), String> = self.serve(run, &mut c);
        drop(c.stdin.take());
        let _ = c.wait();
        got
    }

    fn serve(&self, run: u64, c: &mut Child) -> Result<(), String> {
        let out: ChildStdout = c.stdout.take().ok_or("the HTTP server has no output")?;
        let mut lines: std::io::Lines<BufReader<ChildStdout>> = BufReader::new(out).lines();
        let mut said: String = "the Longshot HTTP server didn't start".to_string();
        let at: SocketAddr = loop {
            let Some(Ok(l)) = lines.next() else {
                return Err(said);
            };
            if let Some(u) = l.strip_prefix(SERVING) {
                break address(u)?;
            }
            said = l;
        };
        thread::spawn(move || lines.map_while(Result::ok).for_each(drop));
        let mut s: Session = Session::open(at)?;
        let mut events: Events = s.events()?;
        let main: String = s.watch(Json::obj().with("events", Json::strs(["game"])).with("every", Json::Int(EVERY)).with("changes", true.into()))?;
        let (mut side, mut shown): (Option<String>, Vec<String>) = (None, Vec::new());
        lock(&self.book).followed(run);
        while let Some(want) = self.wanted(run) {
            if want != shown {
                if let Some(id) = side.take() {
                    s.tool("unwatch", Json::obj().with("watch", id.as_str().into()))?;
                }
                if !want.is_empty() {
                    side = Some(s.watch(Json::obj().with("events", Json::strs(["game"])).with("every", Json::Int(EVERY * 2)).with("flags", Json::strs(want.iter().map(String::as_str))))?);
                }
                shown = want;
            }
            let Some(m) = events.next()? else {
                continue;
            };
            let Some(d) = m.get("params").and_then(|p| p.get("data")) else {
                continue;
            };
            let id: &str = d.get("watch").and_then(Json::as_str).unwrap_or("");
            if id != main && Some(id) != side.as_deref() {
                continue;
            }
            if let Some(why) = d.get("ended").and_then(Json::as_str) {
                return Err(why.to_string());
            }
            if let Some(g) = d.get("event").and_then(|e| e.get("game")) {
                let mut b: MutexGuard<Book> = lock(&self.book);
                if b.run == run {
                    b.take(g, now_ms(), id != main);
                }
            }
        }
        Ok(())
    }
}

fn address(url: &str) -> Result<SocketAddr, String> {
    let host: &str = url.trim().strip_prefix("http://").and_then(|u| u.split('/').next()).unwrap_or("");
    let at: SocketAddr = host.parse().map_err(|_| format!("the HTTP server gave an address that can't be read: {url}"))?;
    if at.ip().is_loopback() { Ok(at) } else { Err("the HTTP server isn't on this computer".to_string()) }
}

struct Session {
    at: SocketAddr,
    id: String,
    next: i64,
}

fn io(e: std::io::Error) -> String {
    format!("the Longshot HTTP server didn't answer: {e}")
}

fn send(at: SocketAddr, method: &str, session: &str, body: &str, wait: Dur) -> Result<TcpStream, String> {
    let mut s: TcpStream = TcpStream::connect_timeout(&at, REPLY).map_err(io)?;
    s.set_read_timeout(Some(wait)).map_err(io)?;
    let accept: &str = if method == "GET" { "text/event-stream" } else { "application/json, text/event-stream" };
    let sid: String = if session.is_empty() { String::new() } else { format!("Mcp-Session-Id: {session}\r\n") };
    let text: String = format!("{method} /mcp HTTP/1.1\r\nHost: {at}\r\nAccept: {accept}\r\n{sid}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    s.write_all(text.as_bytes()).map_err(io)?;
    Ok(s)
}

fn split(text: &str) -> Result<(u16, String, &str), String> {
    let (head, body): (&str, &str) = text.split_once("\r\n\r\n").ok_or("the Longshot HTTP server's answer was cut off")?;
    let status: u16 = head.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or("the Longshot HTTP server's answer has no status")?;
    let sid: String = head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("mcp-session-id")).map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    Ok((status, sid, body))
}

impl Session {
    fn open(at: SocketAddr) -> Result<Session, String> {
        let mut s: Session = Session { at, id: String::new(), next: 0 };
        let me: Json = Json::obj().with("name", "ootrr-devtools".into()).with("version", env!("CARGO_PKG_VERSION").into());
        s.call("initialize", Json::obj().with("protocolVersion", "2025-11-25".into()).with("capabilities", Json::obj()).with("clientInfo", me))?;
        s.post(&Json::obj().with("jsonrpc", "2.0".into()).with("method", "notifications/initialized".into()))?;
        Ok(s)
    }

    fn post(&mut self, j: &Json) -> Result<String, String> {
        let mut s: TcpStream = send(self.at, "POST", &self.id, &j.to_string(), REPLY)?;
        let mut text: String = String::new();
        s.read_to_string(&mut text).map_err(io)?;
        let (status, sid, body): (u16, String, &str) = split(&text)?;
        if !(200..300).contains(&status) {
            return Err(format!("the Longshot HTTP server refused (code {status}): {}", body.trim()));
        }
        if !sid.is_empty() {
            self.id = sid;
        }
        Ok(body.trim().to_string())
    }

    fn call(&mut self, method: &str, params: Json) -> Result<Json, String> {
        self.next += 1;
        let j: Json = Json::obj().with("jsonrpc", "2.0".into()).with("id", Json::Int(self.next)).with("method", method.into()).with("params", params);
        let r: Json = json::parse(&self.post(&j)?).map_err(|e| format!("the Longshot HTTP server's answer isn't JSON: {e}"))?;
        if let Some(e) = r.get("error") {
            return Err(e.get("message").and_then(Json::as_str).unwrap_or("the Longshot HTTP server refused").to_string());
        }
        r.get("result").cloned().ok_or_else(|| "the Longshot HTTP server's answer has no result".to_string())
    }

    fn tool(&mut self, name: &str, args: Json) -> Result<Json, String> {
        let r: Json = self.call("tools/call", Json::obj().with("name", name.into()).with("arguments", args))?;
        let doc: Json = r.get("structuredContent").cloned().unwrap_or(Json::Null);
        if r.get("isError").and_then(Json::as_bool) == Some(true) {
            return Err(format!("the game refused {name}: {}", doc.get("error").unwrap_or(&doc)));
        }
        Ok(doc)
    }

    fn watch(&mut self, args: Json) -> Result<String, String> {
        let doc: Json = self.tool("watch", args)?;
        doc.get("result").and_then(|r| r.get("watch")).and_then(Json::as_str).map(str::to_string).ok_or_else(|| "the game gave no watch id".to_string())
    }

    fn events(&self) -> Result<Events, String> {
        let s: TcpStream = send(self.at, "GET", &self.id, "", REPLY)?;
        let mut e: Events = Events { r: BufReader::new(s), buf: Vec::new() };
        let mut head: String = String::new();
        e.r.read_line(&mut head).map_err(io)?;
        if head.split(' ').nth(1) != Some("200") {
            return Err(format!("the Longshot HTTP server gave no event stream: {}", head.trim()));
        }
        e.r.get_ref().set_read_timeout(Some(SLICE)).map_err(io)?;
        Ok(e)
    }
}

struct Events {
    r: BufReader<TcpStream>,
    buf: Vec<u8>,
}

impl Events {
    fn next(&mut self) -> Result<Option<Json>, String> {
        match self.r.read_until(b'\n', &mut self.buf) {
            Ok(0) => Err("the game closed".to_string()),
            Ok(_) => {
                let line: String = String::from_utf8_lossy(&std::mem::take(&mut self.buf)).into_owned();
                Ok(line.strip_prefix("data:").and_then(|d| json::parse(d.trim()).ok()))
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(None),
            Err(e) => Err(io(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(text: &str) -> Json {
        json::parse(text).unwrap()
    }

    #[test]
    fn only_full_hashes_are_asked_for_and_at_most_the_bridge_s_limit() {
        assert_eq!(want_of("0x000D93CE, 0x000d93ce,IsGet,0x12,,0xzzzzzzzz"), vec!["0x000d93ce".to_string()]);
        let many: String = (0..100).map(|n| format!("0x{n:08x}")).collect::<Vec<String>>().join(",");
        assert_eq!(want_of(&many).len(), MAX_WANT);
    }

    #[test]
    fn a_change_is_logged_with_the_value_before_it() {
        let w: Watcher = Watcher::default();
        let mut b: MutexGuard<Book> = lock(&w.book);
        b.want = want_of("0x00000001");
        b.take(&game(r#"{"flags":{"0x00000001":5},"changed":{}}"#), 10, true);
        assert_eq!(b.seq, 0);
        b.take(&game(r#"{"changed":{"0x00000001":6,"0x00000002":1},"more":3}"#), 20, false);
        b.take(&game(r#"{"changed":{"0x00000002":0}}"#), 30, false);
        let j: Json = b.told(0);
        let c: &[Json] = j.get("changes").and_then(Json::as_arr).unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!((c[0].get("old"), c[0].get("new")), (Some(&Json::Int(5)), Some(&Json::Int(6))));
        assert_eq!((c[1].get("old"), c[2].get("old")), (Some(&Json::Null), Some(&Json::Int(1))));
        assert_eq!(j.get("missed"), Some(&Json::Int(3)));
        assert_eq!(j.get("values").and_then(|v| v.get("0x00000001")), Some(&Json::Int(6)));
        assert_eq!(j.get("values").and_then(|v| v.get("0x00000002")), None);
        assert_eq!(b.told(2).get("changes").and_then(Json::as_arr).unwrap().len(), 1);
        assert_eq!(b.told(99).get("changes").and_then(Json::as_arr).unwrap().len(), 3);
    }

    #[test]
    fn bug_old_is_the_new_value_when_the_asked_for_flags_arrive_before_the_change() {
        let w: Watcher = Watcher::default();
        let mut b: MutexGuard<Book> = lock(&w.book);
        b.want = want_of("0x00000001");
        b.take(&game(r#"{"flags":{"0x00000001":200}}"#), 10, true);
        b.take(&game(r#"{"flags":{"0x00000001":205}}"#), 20, true);
        b.take(&game(r#"{"changed":{"0x00000001":205}}"#), 30, false);
        b.take(&game(r#"{"flags":{"0x00000001":206}}"#), 40, true);
        b.take(&game(r#"{"changed":{"0x00000001":206}}"#), 50, false);
        let j: Json = b.told(0);
        let old: Vec<Option<&Json>> = j.get("changes").and_then(Json::as_arr).unwrap().iter().map(|c| c.get("old")).collect();
        assert_eq!(old, [Some(&Json::Int(200)), Some(&Json::Int(205))]);
        assert_eq!(j.get("values").and_then(|v| v.get("0x00000001")), Some(&Json::Int(206)));
    }

    #[test]
    fn feat_a_change_says_where_link_was_and_whether_an_event_played() {
        let w: Watcher = Watcher::default();
        let mut b: MutexGuard<Book> = lock(&w.book);
        b.take(&game(r#"{"map":"KokiriForest_Child","pos":[1.5,2,-3],"event":true,"changed":{"0x00000001":1}}"#), 10, false);
        b.take(&game(r#"{"changed":{"0x00000002":1}}"#), 20, false);
        let j: Json = b.told(0);
        let c: &[Json] = j.get("changes").and_then(Json::as_arr).unwrap();
        assert_eq!(c[0].get("map").and_then(Json::as_str), Some("KokiriForest_Child"));
        assert_eq!(c[0].get("pos"), Some(&game("[1.5,2,-3]")));
        assert_eq!(c[0].get("event").and_then(Json::as_bool), Some(true));
        assert_eq!((c[1].get("map"), c[1].get("pos"), c[1].get("event")), (Some(&Json::Null), Some(&Json::Null), Some(&Json::Null)));
    }

    #[test]
    fn feat_the_state_says_restarting_from_a_game_closing_until_the_next_is_followed() {
        let w: Watcher = Watcher::default();
        let mut b: MutexGuard<Book> = lock(&w.book);
        let word = |b: &Book| (b.told(0).get("state").and_then(Json::as_str).unwrap_or("").to_string(), b.told(0).get("why").and_then(Json::as_str).unwrap_or("").to_string());
        let first: u64 = b.start(1).unwrap();
        b.followed(first);
        assert_eq!(word(&b).0, "on");
        b.ended(first, Err("the game closed".into()));
        assert_eq!(word(&b), ("restarting".to_string(), "game restarting".to_string()));
        drop(b);
        assert_eq!(w.idle("no running game is connected", 0).get("state").and_then(Json::as_str), Some("restarting"));
        let mut b: MutexGuard<Book> = lock(&w.book);
        let second: u64 = b.start(2).unwrap();
        assert_eq!(word(&b).0, "restarting");
        b.followed(second);
        assert_eq!(word(&b).0, "on");
        b.ended(second, Err("the game closed".into()));
        b.closed = Inst::now().checked_sub(BACK);
        assert_eq!(word(&b), ("failed".to_string(), "the game closed".to_string()));
        drop(b);
        assert_eq!(w.idle("no running game is connected", 0).get("why").and_then(Json::as_str), Some("no running game is connected"));
    }

    #[test]
    fn a_game_that_fails_to_start_or_goes_idle_is_not_restarting() {
        let w: Watcher = Watcher::default();
        let mut b: MutexGuard<Book> = lock(&w.book);
        let run: u64 = b.start(1).unwrap();
        b.ended(run, Err("the Longshot HTTP server didn't start".into()));
        assert_eq!(b.told(0).get("state").and_then(Json::as_str), Some("failed"));
        let run: u64 = b.start(2).unwrap();
        b.followed(run);
        b.ended(run, Ok(()));
        assert_eq!(b.told(0).get("state").and_then(Json::as_str), Some("off"));
    }

    #[test]
    fn the_server_s_address_must_be_on_this_computer() {
        assert_eq!(address("http://127.0.0.1:5123/mcp").unwrap().port(), 5123);
        assert!(address("http://10.0.0.5:80/mcp").is_err());
        assert!(address("nothing").is_err());
    }

    #[test]
    fn an_answer_gives_its_status_session_and_body() {
        let (status, sid, body): (u16, String, &str) = split("HTTP/1.1 200 OK\r\nMCP-Session-Id: ab12\r\n\r\n{}").unwrap();
        assert_eq!((status, sid.as_str(), body), (200, "ab12", "{}"));
        assert!(split("HTTP/1.1 200 OK").is_err());
    }
}
