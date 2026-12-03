use std::path::{Path as P, PathBuf as PB};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_core::slice::data::Data;
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};
use ootrr_web::req::Req;

use crate::files::Files;
use crate::library::{COMMIT, Library};
use crate::live::Live;
use crate::mods;
use crate::names::Names;
use crate::page;
use crate::seeds;
use crate::words::Words;

pub const HOSTS: [&str; 2] = ["127.0.0.1", "localhost"];
const MAX_TILES: usize = 64;

pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
    pub open: bool,
}

struct Shown {
    name: String,
    lib: Library,
}

pub struct Api {
    names: OnceLock<Names>,
    data: OnceLock<Data>,
    words: OnceLock<Words>,
    shown: Mutex<Option<Shown>>,
    live: OnceLock<Mutex<Live>>,
    why: Mutex<String>,
    desktop: bool,
    look: bool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn once<T>(c: &OnceLock<T>, load: impl FnOnce() -> Res<T>) -> Res<&T> {
    if let Some(v) = c.get() {
        return Ok(v);
    }
    let v: T = load()?;
    Ok(c.get_or_init(|| v))
}

impl Answer {
    fn bytes(kind: &'static str, body: Vec<u8>) -> Answer {
        Answer { status: 200, kind, body, open: false }
    }

    fn json(j: &Json) -> Answer {
        Answer::bytes("application/json", j.to_string().into_bytes())
    }

    pub fn fail(f: &Fail) -> Answer {
        Answer { status: f.status, ..Answer::json(&Json::obj().with("error", f.msg.as_str().into())) }
    }
}

fn texts(j: &Json, k: &str) -> Vec<String> {
    j.get(k).and_then(Json::as_arr).unwrap_or(&[]).iter().filter_map(Json::as_str).map(str::to_string).collect()
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

impl Api {
    pub fn new(desktop: bool, look: bool) -> Api {
        Api { names: OnceLock::new(), data: OnceLock::new(), words: OnceLock::new(), shown: Mutex::new(None), live: OnceLock::new(), why: Mutex::new(String::new()), desktop, look }
    }

    fn names(&self) -> Res<&Names> {
        once(&self.names, Names::load)
    }

    fn data(&self) -> Res<&Data> {
        once(&self.data, Data::load)
    }

    fn words(&self) -> Res<&Words> {
        once(&self.words, crate::need::words)
    }

    fn live(&self) -> Res<MutexGuard<'_, Live>> {
        Ok(lock(once(&self.live, || Ok(Mutex::new(Live::new()?)))?))
    }

    pub fn open(&self, game: &P, update: Option<&P>, folders: &[PB]) -> Res<usize> {
        let mut slot: MutexGuard<Option<Shown>> = lock(&self.shown);
        let found: Vec<mods::Mod> = mods::all(folders)?;
        let lib: Library = Library::open(Files::open(game, update)?, found)?;
        let name: String = game.file_name().and_then(|n| n.to_str()).unwrap_or("game").to_string();
        let n: usize = lib.defs.len();
        *slot = Some(Shown { name, lib });
        Ok(n)
    }

    pub fn note(&self, why: &str) {
        *lock(&self.why) = why.to_string();
    }

    fn with<T>(&self, f: impl FnOnce(&mut Shown) -> Res<T>) -> Hr<T> {
        let mut g: MutexGuard<Option<Shown>> = lock(&self.shown);
        let s: &mut Shown = g.as_mut().ok_or_else(|| Fail::new(409, "no game folder is open"))?;
        Ok(f(s)?)
    }

    fn info(&self) -> Json {
        let g: MutexGuard<Option<Shown>> = lock(&self.shown);
        Json::obj()
            .with("commit", COMMIT.into())
            .with("version", env!("CARGO_PKG_VERSION").into())
            .with("desktop", self.desktop.into())
            .with("live", (self.desktop && self.look).into())
            .with("open", g.is_some().into())
            .with("game", g.as_ref().map(|s| Json::from(s.name.as_str())).unwrap_or(Json::Null))
            .with("why", lock(&self.why).as_str().into())
    }

    fn get(&self, r: &Req) -> Hr<Answer> {
        let p = |k: &str| r.param(k).ok_or_else(|| Fail::bad(&format!("{k} is missing")));
        Ok(match r.path.as_str() {
            "/api/info" => Answer::json(&self.info()),
            "/api/maps" => Answer::json(&self.with(|s| Ok(s.lib.list(self.names()?)))?),
            "/api/map" => {
                let n: &str = p("name")?;
                Answer::json(&self.with(|s| {
                    let mut page: Json = s.lib.page(n, self.names()?)?;
                    if let Some(note) = crate::audit::viewer_guess(&mut s.lib, self.names()?, n).ok().flatten() {
                        if let Json::Obj(v) = &mut page {
                            if let Some(e) = v.iter_mut().find(|e| e.0 == "notes") {
                                if let Json::Arr(a) = &mut e.1 {
                                    a.push(note.as_str().into());
                                }
                            }
                        }
                    }
                    Ok(page)
                })?)
            }
            "/api/tiles" => {
                let (n, ids): (&str, &str) = (p("map")?, p("ids")?);
                let ids: Vec<&str> = ids.split(',').collect();
                if ids.len() > MAX_TILES {
                    return Err(Fail::bad(&format!("more than {MAX_TILES} tiles in one request")));
                }
                Answer::bytes("application/octet-stream", self.with(|s| s.lib.tiles(n, &ids, self.names()?))?)
            }
            "/api/search" => Answer::json(&crate::search::all(self.names()?)),
            "/api/mismatch" => Answer::json(&self.with(|s| crate::search::mismatch(&mut s.lib, self.names()?))?),
            "/api/versions" => {
                let pick: Option<usize> = match r.param("mod") {
                    Some(t) => Some(t.parse().map_err(|_| Fail::bad("mod is not a number"))?),
                    None => None,
                };
                Answer::json(&self.with(|s| {
                    let n: &Names = self.names()?;
                    crate::versions::all(&mut s.lib, pick, &n.entries, &n.logic)
                })?)
            }
            "/api/check" => Answer::json(&crate::search::card(self.names()?, p("name")?)),
            "/api/boxes" => Answer::json(&self.with(|s| s.lib.boxes())?),
            "/api/presets" => Answer::json(&seeds::presets_json()?),
            p if p.starts_with("/api/live") && !self.look => Answer { open: true, ..Answer::json(&Json::obj().with("live", false.into()).with("why", "this program was told not to look for a running game".into())) },
            "/api/live" if self.desktop => Answer { open: true, ..Answer::json(&self.live()?.state()) },
            "/api/live/seed" if self.desktop => Answer { open: true, ..Answer::json(&self.live()?.seed()) },
            "/api/live/save" if self.desktop => Answer { open: true, ..Answer::json(&self.live()?.save()) },
            "/api/mod-seed" => {
                let i: usize = p("mod")?.parse().map_err(|_| Fail::bad("mod is not a number"))?;
                Answer::json(&self.with(|s| match s.lib.mods.get(i) {
                    Some(m) => seeds::of_mod(&m.root),
                    None => Ok(Json::obj().with("seed", Json::Null)),
                })?)
            }
            path if path.starts_with("/api/") => return Err(Fail::new(404, "no such endpoint")),
            path => {
                let (kind, b): (&'static str, Vec<u8>) = page::get(path).ok_or_else(|| Fail::new(404, "no such page"))?;
                Answer::bytes(kind, b)
            }
        })
    }

    fn post(&self, r: &Req) -> Hr<Answer> {
        if !r.head("content-type").is_some_and(|t| t.starts_with("application/json")) {
            return Err(Fail::new(415, "a POST must be JSON"));
        }
        let j: Json = body::json(r)?;
        Ok(match r.path.as_str() {
            "/api/open" => {
                let update: Option<PB> = body::opt_text(&j, "update")?.filter(|t| !t.is_empty()).map(PB::from);
                let folders: Vec<PB> = texts(&j, "mods").into_iter().map(PB::from).collect();
                let game: PB = PB::from(body::text(&j, "game")?);
                let n: usize = self.open(&game, update.as_deref(), &folders)?;
                Answer::json(&Json::obj().with("maps", Json::Int(n as i64)))
            }
            "/api/pick" if self.desktop => Answer::json(&ootrr_web::native_pick::api(false, &j)?),
            "/api/settings" => Answer::json(&seeds::chosen(&j)?.json(self.data()?)?),
            "/api/reach" => {
                let (items, found): (Vec<String>, Vec<String>) = (texts(&j, "items"), texts(&j, "found"));
                Answer::json(&seeds::chosen(&j)?.reach(self.data()?, &refs(&items), &refs(&found))?)
            }
            "/api/deps" => {
                let node: &str = body::text(&j, "ref")?;
                Answer::json(&seeds::chosen(&j)?.deps(self.data()?, self.words()?, node)?)
            }
            _ => return Err(Fail::new(404, "no such endpoint")),
        })
    }

    pub fn answer(&self, r: &Req) -> Answer {
        let host: &str = r.head("host").unwrap_or("");
        let name: &str = host.rsplit_once(':').map(|h| h.0).unwrap_or(host);
        let live: bool = r.path.starts_with("/api/live");
        let out: Hr<Answer> = if !HOSTS.contains(&name) {
            Err(Fail::deny("open this by 127.0.0.1"))
        } else if r.head("origin").is_some_and(|o| o != format!("http://{host}")) && !live {
            Err(Fail::deny("another site asked for this"))
        } else {
            match r.method.as_str() {
                "GET" => self.get(r),
                "POST" if !live => self.post(r),
                "OPTIONS" if live => Ok(Answer { status: 204, open: true, ..Answer::bytes("text/plain", Vec::new()) }),
                _ => Err(Fail::new(405, "this endpoint does not take that method")),
            }
        };
        out.unwrap_or_else(|f| Answer { open: live && f.status != 403, ..Answer::fail(&f) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rq(method: &str, path: &str, heads: &[(&str, &str)], body: &str) -> Req {
        let mut h: Vec<(String, String)> = vec![("host".into(), "127.0.0.1:47822".into())];
        for (k, v) in heads {
            h.retain(|x| x.0 != *k);
            h.push((k.to_string(), v.to_string()));
        }
        Req { method: method.into(), path: path.into(), query: Vec::new(), heads: h, body: body.as_bytes().to_vec() }
    }

    #[test]
    fn only_this_computer_s_names_are_answered_and_other_sites_get_the_live_part_only() {
        let a: Api = Api::new(false, false);
        let status = |r: Req| a.answer(&r).status;
        assert_eq!(status(rq("GET", "/api/info", &[], "")), 200);
        assert_eq!(status(rq("GET", "/api/info", &[("host", "evil.example:47822")], "")), 403);
        assert_eq!(status(rq("GET", "/api/info", &[("origin", "https://evil.example")], "")), 403);
        assert_eq!(status(rq("GET", "/api/info", &[("origin", "http://127.0.0.1:47822")], "")), 200);
        assert_eq!(status(rq("POST", "/api/settings", &[("content-type", "text/plain")], "{}")), 415);
        assert_eq!(status(rq("GET", "/api/maps", &[], "")), 409);
        assert_eq!(status(rq("GET", "/api/nothing", &[], "")), 404);
        assert_eq!(status(rq("DELETE", "/api/info", &[], "")), 405);
        let o: Answer = a.answer(&rq("OPTIONS", "/api/live", &[("origin", "https://any.example")], ""));
        assert_eq!((o.status, o.open), (204, true));
        assert_eq!(status(rq("OPTIONS", "/api/info", &[("origin", "https://any.example")], "")), 403);
        assert_eq!(status(rq("POST", "/api/live", &[], "{}")), 405);
        assert_eq!(status(rq("GET", "/api/live", &[("origin", "https://any.example")], "")), 200);
    }

    #[test]
    fn the_page_is_told_whether_to_ask_for_a_running_game() {
        for (desktop, look, want) in [(true, true, true), (true, false, false), (false, true, false), (false, false, false)] {
            assert_eq!(Api::new(desktop, look).info().get("live"), Some(&Json::Bool(want)), "{desktop} {look}");
        }
    }

    fn deps(a: &Api, node: &str, race: bool) -> (u16, Json) {
        let s: String = ootrr_core::settings::Settings::default().encode().unwrap();
        let b: String = format!("{{\"ref\":\"{node}\",\"settings_string\":\"{s}\",\"race\":{race}}}");
        let out: Answer = a.answer(&rq("POST", "/api/deps", &[("content-type", "application/json")], &b));
        let j: Json = body::json(&rq("POST", "/", &[("content-type", "application/json")], &String::from_utf8(out.body).unwrap())).unwrap();
        (out.status, j)
    }

    fn labels(j: &Json, out: &mut Vec<String>) {
        if let Some(l) = j.get("label").and_then(Json::as_str).filter(|_| j.get("t").and_then(Json::as_str) == Some("go")) {
            out.push(l.to_string());
        }
        for k in ["items"] {
            for x in j.get(k).and_then(Json::as_arr).unwrap_or(&[]) {
                labels(x, out);
            }
        }
        if let Some(n) = j.get("need") {
            labels(n, out);
        }
    }

    #[test]
    fn the_deps_endpoint_answers_a_check_a_bad_ref_a_race_and_the_two_longshot_holders() {
        let a: Api = Api::new(false, false);
        let (st, j): (u16, Json) = deps(&a, "check:ZD Shop Left Side Bottom Right", false);
        assert_eq!(st, 200);
        for k in ["r", "kind", "label", "also", "note", "need"] {
            assert!(j.get(k).is_some(), "{k}");
        }
        assert_eq!(j.get("kind").and_then(Json::as_str), Some("check"));
        assert_eq!(j.get("need").and_then(|n| n.get("t")).and_then(Json::as_str), Some("go"));
        let (st, j): (u16, Json) = deps(&a, "check:No Such Check", false);
        assert_eq!(st, 422);
        assert!(j.get("error").and_then(Json::as_str).is_some_and(|e| e.contains("No Such Check")), "{j:?}");
        let (st, j): (u16, Json) = deps(&a, "check:ZD Shop Left Side Bottom Right", true);
        assert_eq!(st, 422);
        assert_eq!(j.get("error").and_then(Json::as_str), Some(crate::deps::RACE));
        let (st, j): (u16, Json) = deps(&a, "item:Progressive Hookshot#2", false);
        assert_eq!(st, 200);
        assert_eq!(j.get("need").and_then(|n| n.get("t")).and_then(Json::as_str), Some("of"));
        let mut l: Vec<String> = Vec::new();
        labels(&j, &mut l);
        assert_eq!(l, ["Graveyard Dampe Race Hookshot Chest", "Water Temple Longshot Chest"]);
        let none: Answer = a.answer(&rq("POST", "/api/deps", &[("content-type", "application/json")], "{}"));
        assert_eq!(none.status, 400);
    }

    #[test]
    fn a_folder_that_is_no_game_is_refused() {
        let a: Api = Api::new(false, false);
        let r: Answer = a.answer(&rq("POST", "/api/open", &[("content-type", "application/json")], "{\"game\":\"no/such/folder\"}"));
        assert_eq!(r.status, 422);
        assert_eq!(a.answer(&rq("GET", "/api/maps", &[], "")).status, 409);
    }
}
