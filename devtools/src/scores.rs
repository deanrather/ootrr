use std::collections::BTreeSet as BS;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind as IK;
use std::path::{Path as P, PathBuf as PB};
use std::sync::MutexGuard as MG;

use ootrr_core::json::{self, Json, Limits as JL};
use ootrr_core::settings::score_rows::{self, Pick, Row};
use ootrr_core::settings::scores::{TOP, scaled};
use ootrr_core::settings::{Kind, Schema, Setting, Value, schema};
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::gs;

const BIG: JL = JL { depth: 64, bytes: 1 << 24 };
pub const SCORES_ENV: &str = "OOTRR_SCORE_WEIGHTS";
pub const SCORES_FILE: &str = "setting_scores.json";
const CHANGED: &str = "The scores changed somewhere else. Your last change was not saved.";

type Rows = Vec<(String, Json)>;

pub struct Files {
    scores: PB,
    done: PB,
}

impl Files {
    pub fn find(data_dir: Option<&P>) -> Hr<Files> {
        Files::at(data_dir, std::env::var_os(SCORES_ENV).as_deref())
    }

    fn at(data_dir: Option<&P>, env_val: Option<&OsStr>) -> Hr<Files> {
        let named: Option<PB> = env_val.filter(|x| !x.is_empty()).map(PB::from);
        let scores: PB = named
            .or_else(|| data_dir.map(|d| d.join(SCORES_FILE)))
            .ok_or_else(|| Fail::new(404, "No Data Folder is set. Choose one in Settings."))?;
        Ok(Files { done: scores.with_extension("done.json"), scores })
    }

    fn read(path: &P) -> Hr<Option<Json>> {
        let text: String = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == IK::NotFound => return Ok(None),
            Err(e) => return Err(Fail::new(500, &format!("{} cannot be read: {e}", gs::shown(path)))),
        };
        json::parse_with(&text, &BIG).map(Some).map_err(|e| Fail::new(422, &format!("{}: {e}", gs::shown(path))))
    }

    fn write(path: &P, text: &str) -> Hr<()> {
        let tmp: PB = path.with_extension("tmp");
        let made: std::io::Result<()> = fs::write(&tmp, text).and_then(|()| fs::rename(&tmp, path));
        made.map_err(|e| {
            let _ = fs::remove_file(&tmp);
            Fail::new(500, &format!("{} cannot be saved: {e}", gs::shown(path)))
        })
    }

    pub fn rows(&self) -> Hr<Json> {
        let shown: String = gs::shown(&self.scores);
        let all: Json = Files::read(&self.scores)?.ok_or_else(|| Fail::new(404, &format!("{shown} does not exist.")))?;
        let rows: &[(String, Json)] = all.as_obj().ok_or_else(|| Fail::new(422, &format!("{shown} must be an object")))?;
        let mut seen: BS<&str> = BS::new();
        for (id, row) in rows {
            if !seen.insert(id) {
                return Err(Fail::new(422, &format!("{shown} holds {id} twice")));
            }
            if let Some(s) = schema().get(id) {
                score_rows::check(s, row).map_err(|e| Fail::new(422, &format!("{shown}: {e}")))?;
            }
        }
        Ok(all)
    }

    fn done(&self) -> Hr<BS<String>> {
        let all: Json = Files::read(&self.done)?.unwrap_or(Json::Null);
        Ok(all.as_arr().unwrap_or(&[]).iter().filter_map(Json::as_str).map(str::to_string).collect())
    }

    pub fn load(&self) -> Hr<Json> {
        let _guard: MG<'_, ()> = crate::data_lock::hold();
        let scores: Json = self.rows()?;
        let sch: &Schema = schema();
        Ok(Json::obj()
            .with("file", gs::shown(&self.scores).into())
            .with("far", Json::Int(score_rows::FAR))
            .with("rows", Json::Arr(score_rows::rows(sch).iter().filter_map(|r| Some(row_json(sch.get(&r.id)?, r))).collect()))
            .with("most", most_json(&scores))
            .with("top", Json::Int(TOP))
            .with("scores", scores)
            .with("done", Json::strs(self.done()?.iter().map(String::as_str))))
    }

    pub fn save(&self, j: &Json) -> Hr<Json> {
        let s: &Setting = known(j)?;
        let (Some(was), Some(now)): (Option<&Json>, Option<&Json>) = (j.get("was"), j.get("now")) else {
            return Err(Fail::bad("was and now are both needed"));
        };
        if *now != Json::Null {
            score_rows::check(s, now).map_err(|e| Fail::bad(&e.to_string()))?;
        }
        let next: Option<Json> = if *now == Json::Null { None } else { score_rows::tidy(s, now) };
        let _guard: MG<'_, ()> = crate::data_lock::hold();
        let all: Json = self.rows()?;
        let held: Option<Json> = all.get(&s.id).and_then(|r| score_rows::tidy(s, r));
        let seen: Option<Json> = if *was == Json::Null { None } else { score_rows::tidy(s, was) };
        if held != seen {
            return Err(Fail::new(409, CHANGED));
        }
        let mut rows: Rows = all.as_obj().unwrap_or(&[]).to_vec();
        put(&mut rows, &s.id, next.clone());
        if held != next {
            Files::write(&self.scores, &file_text(&rows))?;
        }
        Ok(Json::obj().with("row", next.unwrap_or(Json::Null)).with("most", most_json(&Json::Obj(rows))))
    }

    pub fn mark(&self, j: &Json) -> Hr<Json> {
        let s: &Setting = known(j)?;
        let on: bool = j.get("done").and_then(Json::as_bool).ok_or_else(|| Fail::bad("done must be true or false"))?;
        let _guard: MG<'_, ()> = crate::data_lock::hold();
        let mut done: BS<String> = self.done()?;
        let changed: bool = if on { done.insert(s.id.clone()) } else { done.remove(&s.id) };
        if changed {
            let all: Json = Json::strs(done.iter().map(String::as_str));
            Files::write(&self.done, &format!("{}\n", all.pretty()))?;
        }
        Ok(Json::obj().with("done", Json::strs(done.iter().map(String::as_str))))
    }
}

fn known(j: &Json) -> Hr<&'static Setting> {
    let id: &str = body::text(j, "id")?;
    schema().get(id).ok_or_else(|| Fail::bad(&format!("{id} is not a setting")))
}

fn put(rows: &mut Rows, id: &str, row: Option<Json>) {
    let at: Option<usize> = rows.iter().position(|r| r.0 == id);
    match (at, row) {
        (Some(i), Some(r)) => rows[i].1 = r,
        (Some(i), None) => {
            rows.remove(i);
        }
        (None, Some(r)) => {
            let i: usize = rows.iter().position(|x| x.0.as_str() > id).unwrap_or(rows.len());
            rows.insert(i, (id.to_string(), r));
        }
        (None, None) => {}
    }
}

fn one_line(j: &Json) -> String {
    let name = |k: &str| Json::from(k).pretty();
    match j {
        Json::Obj(ps) => format!("{{{}}}", ps.iter().map(|(k, v)| format!("{}: {}", name(k), one_line(v))).collect::<Vec<String>>().join(", ")),
        Json::Arr(xs) => format!("[{}]", xs.iter().map(one_line).collect::<Vec<String>>().join(", ")),
        x => x.pretty(),
    }
}

fn file_text(rows: &[(String, Json)]) -> String {
    let lines: Vec<String> = rows.iter().map(|(k, v)| format!("  {}: {}", Json::from(k.as_str()).pretty(), one_line(v))).collect();
    if lines.is_empty() { "{}\n".to_string() } else { format!("{{\n{}\n}}\n", lines.join(",\n")) }
}

fn most_json(scores: &Json) -> Json {
    let t: score_rows::Together = score_rows::together(schema(), scores);
    let both: Json = Json::obj().with("randomness", Json::Int(scaled(t.both.0, t.most.0))).with("difficulty", Json::Int(scaled(t.both.1, t.most.1)));
    Json::obj()
        .with("randomness", Json::Int(t.most.0))
        .with("difficulty", Json::Int(t.most.1))
        .with("both", both)
        .with("clash", Json::strs(t.clash.iter().map(String::as_str)))
}

fn pick_json(p: &Pick) -> Json {
    let also: Vec<Json> = p.also.iter().map(|(id, v)| Json::obj().with("id", id.as_str().into()).with("value", v.as_str().into())).collect();
    Json::obj().with("value", p.value.as_str().into()).with("name", p.name.as_str().into()).with("tip", p.tip.as_str().into()).with("also", Json::Arr(also))
}

fn row_json(s: &Setting, r: &Row) -> Json {
    let start: Json = match &s.default {
        Value::Set(xs) => Json::Int(xs.len() as i64),
        Value::Int(n) => Json::Int(*n),
        Value::Bool(b) => b.to_string().as_str().into(),
        Value::Str(t) => t.as_str().into(),
    };
    let j: Json = Json::obj()
        .with("id", r.id.as_str().into())
        .with("label", r.label.as_str().into())
        .with("tip", r.tip.as_str().into())
        .with("kind", s.kind.name().into())
        .with("default", start)
        .with("picks", Json::Arr(r.picks.iter().map(pick_json).collect()));
    if s.kind != Kind::Number {
        return j;
    }
    j.with("min", Json::Int(s.min))
        .with("max", Json::Int(s.max))
        .with("times", Json::Int(s.times))
        .with("min_label", s.min_label.as_deref().map_or(Json::Null, Json::from))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    const SHIPPED: &str = include_str!("../../data/setting_scores.json");
    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct Dir(PB);

    impl Dir {
        fn new(text: &str) -> Dir {
            let d: PB = std::env::temp_dir().join(format!("ootrr-scores-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join(SCORES_FILE), text).unwrap();
            Dir(d)
        }

        fn files(&self) -> Files {
            Files::at(Some(&self.0), None).unwrap()
        }

        fn text(&self) -> String {
            fs::read_to_string(self.0.join(SCORES_FILE)).unwrap()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn j(t: &str) -> Json {
        json::parse(t).unwrap()
    }

    fn shipped() -> String {
        SHIPPED.replace("\r\n", "\n")
    }

    #[test]
    fn a_save_changes_one_line_and_its_undo_brings_the_file_back() {
        let d: Dir = Dir::new(&shipped());
        let f: Files = d.files();
        let old: Json = f.rows().unwrap().get("enemy_damage").unwrap().clone();
        let new: Json = j(r#"[{"at":50,"difficulty":-7},{"at":100},{"at":500,"difficulty":15}]"#);
        let body: Json = Json::obj().with("id", "enemy_damage".into()).with("was", old.clone()).with("now", new.clone());
        assert_eq!(f.save(&body).unwrap().get("row"), Some(&new));
        let (a, b): (String, String) = (shipped(), d.text());
        let changed: Vec<(&str, &str)> = a.lines().zip(b.lines()).filter(|(x, y)| x != y).collect();
        assert_eq!((a.lines().count(), changed.len()), (b.lines().count(), 1));
        assert!(changed[0].1.starts_with("  \"enemy_damage\""));
        f.save(&Json::obj().with("id", "enemy_damage".into()).with("was", new).with("now", old)).unwrap();
        assert_eq!(d.text(), shipped());
    }

    #[test]
    fn a_stale_save_is_refused_and_writes_nothing() {
        let d: Dir = Dir::new("{\n  \"no_heart_drops\": {\"true\": {\"difficulty\": 3}}\n}\n");
        let before: String = d.text();
        for was in ["null", r#"{"true":{"difficulty":4}}"#] {
            let e: Fail = d.files().save(&j(&format!(r#"{{"id":"no_heart_drops","was":{was},"now":{{"true":{{"difficulty":9}}}}}}"#))).unwrap_err();
            assert_eq!(e.status, 409);
        }
        assert_eq!(d.text(), before);
    }

    #[test]
    fn a_bad_row_is_refused_and_writes_nothing() {
        let d: Dir = Dir::new("{}\n");
        for b in [
            "{}",
            r#"{"id":"nope","was":null,"now":null}"#,
            r#"{"id":"no_heart_drops","now":null}"#,
            r#"{"id":"no_heart_drops","was":null,"now":{"false":{"difficulty":1}}}"#,
            r#"{"id":"no_heart_drops","was":null,"now":{"true":{"difficulty":1.5}}}"#,
            r#"{"id":"no_heart_drops","was":null,"now":{"true":{"skip":true,"difficulty":1}}}"#,
            r#"{"id":"enemy_health","was":null,"now":[{"at":100},{"at":25}]}"#,
        ] {
            assert_eq!(d.files().save(&j(b)).unwrap_err().status, 400, "{b}");
        }
        assert_eq!(d.text(), "{}\n");
    }

    #[test]
    fn rows_come_go_and_keep_their_neighbours() {
        let d: Dir = Dir::new("{\n  \"gone_mode\": {\"hud\": {\"difficulty\": 1}},\n  \"shuffle_cows\": {\"true\": {\"randomness\": 1}}\n}\n");
        let f: Files = d.files();
        f.save(&j(r#"{"id":"no_heart_drops","was":null,"now":{"true":{"skip":true}}}"#)).unwrap();
        assert_eq!(d.text(), "{\n  \"gone_mode\": {\"hud\": {\"difficulty\": 1}},\n  \"no_heart_drops\": {\"true\": {\"skip\": true}},\n  \"shuffle_cows\": {\"true\": {\"randomness\": 1}}\n}\n");
        f.save(&j(r#"{"id":"no_heart_drops","was":{"true":{"skip":true}},"now":{"true":{"difficulty":0}}}"#)).unwrap();
        assert_eq!(f.save(&j(r#"{"id":"shuffle_cows","was":{"true":{"randomness":1}},"now":null}"#)).unwrap().get("row"), Some(&Json::Null));
        assert_eq!(d.text(), "{\n  \"gone_mode\": {\"hud\": {\"difficulty\": 1}}\n}\n");
    }

    #[test]
    fn ticks_have_their_own_file() {
        let d: Dir = Dir::new("{}\n");
        let f: Files = d.files();
        f.mark(&j(r#"{"id":"shuffle_cows","done":true}"#)).unwrap();
        f.mark(&j(r#"{"id":"enemy_health","done":true}"#)).unwrap();
        assert_eq!(f.load().unwrap().get("done"), Some(&Json::strs(["enemy_health", "shuffle_cows"])));
        f.mark(&j(r#"{"id":"enemy_health","done":false}"#)).unwrap();
        assert_eq!(f.load().unwrap().get("done"), Some(&Json::strs(["shuffle_cows"])));
        assert!(d.0.join("setting_scores.done.json").is_file());
        assert_eq!(d.text(), "{}\n");
        assert_eq!(f.mark(&j(r#"{"id":"nope","done":true}"#)).unwrap_err().status, 400);
    }

    #[test]
    fn a_missing_or_broken_file_says_so() {
        assert_eq!(Files::at(None, None).err().unwrap().status, 404);
        let d: Dir = Dir::new("{bad");
        assert_eq!(d.files().load().unwrap_err().status, 422);
        fs::write(d.0.join(SCORES_FILE), "{\"no_heart_drops\": {\"nope\": {\"difficulty\": 1}}}").unwrap();
        assert_eq!(d.files().load().unwrap_err().status, 422);
        fs::remove_file(d.0.join(SCORES_FILE)).unwrap();
        assert_eq!(d.files().load().unwrap_err().status, 404);
    }

    #[test]
    fn the_environment_names_another_file() {
        let d: Dir = Dir::new("{}\n");
        let other: PB = d.0.join("other.json");
        let f: Files = Files::at(Some(&d.0), Some(other.as_os_str())).unwrap();
        assert_eq!((f.scores, f.done), (other, d.0.join("other.done.json")));
        assert_eq!(Files::at(Some(&d.0), Some(OsStr::new(""))).unwrap().scores, d.0.join(SCORES_FILE));
    }

    #[test]
    fn a_score_save_waits_for_the_data_lock() {
        let d: Dir = Dir::new("{}\n");
        let f: Files = d.files();
        crate::data_lock::waits(move || f.save(&j(r#"{"id":"shuffle_cows","was":null,"now":{"true":{"randomness":1}}}"#))).unwrap();
        assert!(d.text().contains("shuffle_cows"));
    }
}
