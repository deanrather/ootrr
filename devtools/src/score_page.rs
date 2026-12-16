use std::net::TcpListener;
use std::sync::Arc;

use ootrr_core::json::Json;
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};
use ootrr_web::look::{self, Look};
use ootrr_web::req::Req;
use ootrr_web::resp::Resp;

use crate::api::{Answer, Api};
use crate::scores::Files;
use crate::serve::{self, Site};

const SCRIPT: &str = include_str!("../page/score_overlay.js");
const STYLE: &str = include_str!("../page/score_overlay.css");
const TAGS: &str = "<link rel=\"stylesheet\" href=\"/score_overlay.css\">\n<script type=\"module\" src=\"/score_overlay.js\"></script>\n";
const STEP: u16 = 10;
const TRIES: u16 = 20;

pub struct ScorePage {
    api: Arc<Api>,
    look: Look,
    main: u16,
}

pub fn listen(main: u16) -> Option<TcpListener> {
    let near = (STEP..STEP + TRIES).filter_map(|n| main.checked_add(n));
    near.chain([0]).find_map(|p| serve::listen(p).ok())
}

fn taken(r: Resp) -> Answer {
    Answer { status: r.status, kind: r.ctype, body: r.body, open: false }
}

fn with_tags(html: &[u8]) -> Hr<Vec<u8>> {
    let t: &str = std::str::from_utf8(html).map_err(|_| Fail::new(500, "the randomizer page is not text"))?;
    let at: usize = t.find("<script").ok_or_else(|| Fail::new(500, "the randomizer page has no script"))?;
    Ok([&t[..at], TAGS, &t[at..]].concat().into_bytes())
}

fn with_scores(s: &Json, scores: &Json) -> Json {
    let id: &str = s.get("id").and_then(Json::as_str).unwrap_or("");
    let kept: Vec<(String, Json)> = s.as_obj().unwrap_or(&[]).iter().filter(|(k, _)| k != "scores").cloned().collect();
    match scores.get(id) {
        Some(row) => Json::Obj(kept).with("scores", row.clone()),
        None => Json::Obj(kept),
    }
}

impl ScorePage {
    pub fn new(api: Arc<Api>, port: u16, main: u16) -> ScorePage {
        ScorePage { api, look: Look::new(port), main }
    }

    fn own_file(&self, path: &str, built_in: &str) -> String {
        self.api.page_file(path).map_or_else(|| built_in.to_string(), |b| String::from_utf8_lossy(&b).into_owned())
    }

    fn files(&self) -> Hr<Files> {
        Files::find(self.api.scores_dir().as_deref())
    }

    fn schema(&self) -> Hr<Json> {
        let mut all: Json = look::schema()?;
        if let Ok(scores) = self.files().and_then(|f| f.rows()) {
            let rows: Vec<Json> = all.get("settings").and_then(Json::as_arr).unwrap_or(&[]).iter().map(|s| with_scores(s, &scores)).collect();
            all.put("settings", Json::Arr(rows));
        }
        Ok(all)
    }

    fn own(&self, r: &Req) -> Hr<Answer> {
        self.look.check(r)?;
        Ok(match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/score_overlay.css") => Answer::bytes("text/css; charset=utf-8", self.own_file(&r.path, STYLE).into_bytes()),
            ("GET", "/score_overlay.js") => Answer::bytes("text/javascript; charset=utf-8", self.own_file(&r.path, SCRIPT).replace("{{TOKEN}}", self.look.token()).into_bytes()),
            ("GET", "/api/score") => Answer::json(&self.files()?.load()?),
            ("POST", "/api/score") => Answer::json(&self.files()?.save(&body::json(r)?)?),
            ("POST", "/api/score/done") => Answer::json(&self.files()?.mark(&body::json(r)?)?),
            ("GET", "/api/schema") => Answer::json(&self.schema()?),
            _ => taken(self.look.answer(r)),
        })
    }

    fn page(&self, r: &Req) -> Hr<Answer> {
        let a: Answer = self.own(r)?;
        if a.status == 200 && matches!(r.path.as_str(), "/" | "/index.html") {
            return Ok(Answer { body: with_tags(&a.body)?, ..a });
        }
        Ok(a)
    }

}

impl Site for ScorePage {
    fn answer(&self, r: &Req) -> Answer {
        self.page(r).unwrap_or_else(|f| Answer::fail(&f))
    }

    fn frames(&self) -> String {
        let p: u16 = self.main;
        format!("frame-ancestors http://127.0.0.1:{p} http://localhost:{p}")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;
    use std::process::Command;

    use super::*;

    const PORT: u16 = 47832;

    struct Dir(PB);

    impl Dir {
        fn new(tag: &str) -> Dir {
            let d: PB = std::env::temp_dir().join(format!("ootrr-score-page-{tag}-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("setting_scores.json"), "{\n  \"shuffle_cows\": {\"true\": {\"randomness\": 7}}\n}\n").unwrap();
            Dir(d)
        }

        fn page(&self) -> ScorePage {
            ScorePage::new(Arc::new(Api::new(false, false).with_data_dir(Some(self.0.clone()))), PORT, PORT - 10)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn rq(p: &ScorePage, method: &str, path: &str, body: &str) -> Req {
        let heads: [(&str, String); 4] =
            [("host", format!("127.0.0.1:{PORT}")), ("origin", format!("http://127.0.0.1:{PORT}")), ("x-ootrr-token", p.look.token().to_string()), ("content-type", "application/json".to_string())];
        Req { method: method.into(), path: path.into(), query: Vec::new(), heads: heads.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), body: body.as_bytes().to_vec() }
    }

    fn read(a: &Answer) -> Json {
        ootrr_core::json::parse(std::str::from_utf8(&a.body).unwrap()).unwrap()
    }

    fn env_set() -> bool {
        std::env::var_os(crate::scores::SCORES_ENV).is_some_and(|v| !v.is_empty())
    }

    #[test]
    fn the_randomizer_page_carries_the_overlay_before_its_own_script() {
        let d: Dir = Dir::new("tags");
        let p: ScorePage = d.page();
        let html: String = String::from_utf8(p.answer(&rq(&p, "GET", "/", "")).body).unwrap();
        assert!(html.find("/score_overlay.js").unwrap() < html.find("/app.js").unwrap());
        for f in ["/score_overlay.js", "/score_overlay.css", "/app.js", "/js/menu.js", "/api/info"] {
            assert_eq!(p.answer(&rq(&p, "GET", f, "")).status, 200, "{f}");
        }
        let js: String = String::from_utf8(p.answer(&rq(&p, "GET", "/score_overlay.js", "")).body).unwrap();
        assert!(js.contains(p.look.token()) && !js.contains("{{TOKEN}}"));
    }

    #[test]
    fn feat_the_score_editor_s_files_are_read_from_the_page_folder_at_each_request() {
        let d: Dir = Dir::new("folder");
        let api: Api = Api::new(false, false).with_data_dir(Some(d.0.clone())).with_page_dir(Some(d.0.clone()));
        let p: ScorePage = ScorePage::new(Arc::new(api), PORT, PORT - 10);
        let get = |f: &str| String::from_utf8(p.answer(&rq(&p, "GET", f, "")).body).unwrap();
        assert_eq!(get("/score_overlay.css"), STYLE);
        for t in ["one", "two"] {
            std::fs::write(d.0.join("score_overlay.css"), t).unwrap();
            std::fs::write(d.0.join("score_overlay.js"), format!("{t} {{{{TOKEN}}}}")).unwrap();
            assert_eq!((get("/score_overlay.css"), get("/score_overlay.js")), (t.to_string(), format!("{t} {}", p.look.token())));
        }
    }

    #[test]
    fn scores_load_save_and_reach_the_page_s_own_schema() {
        if env_set() {
            return;
        }
        let d: Dir = Dir::new("save");
        let p: ScorePage = d.page();
        let got: Json = read(&p.answer(&rq(&p, "GET", "/api/score", "")));
        assert_eq!(got.get("most").unwrap().to_string(), r#"{"randomness":7,"difficulty":0,"both":{"randomness":999,"difficulty":0},"clash":[]}"#);
        let a: Answer = p.answer(&rq(&p, "POST", "/api/score", r#"{"id":"shuffle_cows","was":{"true":{"randomness":7}},"now":{"true":{"randomness":8}}}"#));
        assert_eq!((a.status, read(&a).get("most").unwrap().to_string().as_str()), (200, r#"{"randomness":8,"difficulty":0,"both":{"randomness":999,"difficulty":0},"clash":[]}"#));
        assert_eq!(p.answer(&rq(&p, "POST", "/api/score/done", r#"{"id":"shuffle_cows","done":true}"#)).status, 200);
        let sch: Json = read(&p.answer(&rq(&p, "GET", "/api/schema", "")));
        let scored: Vec<(&str, String)> =
            sch.get("settings").and_then(Json::as_arr).unwrap().iter().filter_map(|s| Some((s.get("id")?.as_str()?, s.get("scores")?.to_string()))).collect();
        assert_eq!(scored, vec![("shuffle_cows", r#"{"true":{"randomness":8}}"#.to_string())]);
    }

    #[test]
    fn other_sites_and_calls_that_change_the_computer_are_refused() {
        let d: Dir = Dir::new("refuse");
        let p: ScorePage = d.page();
        for path in ["/api/build", "/api/generate", "/api/pick-folder", "/api/open-folder", "/api/score/nope"] {
            assert_eq!(p.answer(&rq(&p, "POST", path, "{}")).status, 403, "{path}");
        }
        let body: &str = r#"{"id":"shuffle_cows","was":{"true":{"randomness":7}},"now":null}"#;
        for (i, v) in [(1, "http://evil.example"), (0, "evil.example"), (2, "wrong"), (3, "text/plain")] {
            let mut r: Req = rq(&p, "POST", "/api/score", body);
            r.heads[i].1 = v.to_string();
            assert!(matches!(p.answer(&r).status, 401 | 403 | 415), "{v}");
        }
        assert!(std::fs::read_to_string(d.0.join("setting_scores.json")).unwrap().contains("shuffle_cows"));
    }

    #[test]
    fn a_taken_port_gives_the_next_one() {
        let a: TcpListener = listen(47500).unwrap();
        let b: TcpListener = listen(47500).unwrap();
        assert_ne!(a.local_addr().unwrap().port(), b.local_addr().unwrap().port());
    }

    #[test]
    fn the_overlay_names_no_setting() {
        let words: Vec<&str> = SCRIPT.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').collect();
        for s in &ootrr_core::settings::schema().settings {
            assert!(!s.id.contains('_') || !words.contains(&s.id.as_str()), "{}", s.id);
        }
        assert!(!SCRIPT.contains("innerHTML"));
    }

    #[test]
    fn every_setting_on_the_page_opens_when_node_is_installed() {
        if Command::new("node").arg("--version").output().is_err() {
            return;
        }
        let d: Dir = Dir::new("rows");
        let data: PB = d.0.join("score.json");
        let shipped: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../data");
        let f: Files = Files::find(Some(&shipped)).unwrap();
        std::fs::write(&data, f.load().unwrap().to_string()).unwrap();
        let test: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("page/test/score_overlay.test.mjs");
        let o: std::process::Output = Command::new("node").arg("--test").arg(test).env("SCORE_DATA", &data).output().unwrap();
        assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
}
