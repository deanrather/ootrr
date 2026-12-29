use ootrr_core::json::Json;

use crate::error::{Fail, Hr};
use crate::guard::Guard;
use crate::req::Req;
use crate::resp::Resp;
use crate::router;
use crate::state::Shared;
use crate::{api_info, token};

const OPEN: [&str; 7] = ["/api/info", "/api/schema", "/api/settings/encode", "/api/settings/decode", "/api/settings/places", "/api/settings/estimate", "/api/plando/options"];

pub struct Look {
    shared: Shared,
}

impl Look {
    pub fn new(port: u16) -> Look {
        Look { shared: Shared::new(Guard { port, token: token::token(), lan: false }, false) }
    }

    pub fn token(&self) -> &str {
        &self.shared.guard.token
    }

    pub fn check(&self, r: &Req) -> Hr<()> {
        self.shared.guard.check(r, r.path.starts_with("/api/"))
    }

    pub fn answer(&self, r: &Req) -> Resp {
        if r.path.starts_with("/api/") && !OPEN.contains(&r.path.as_str()) {
            return Resp::err(&Fail::deny("this page only shows the settings"));
        }
        router::handle(&self.shared, r)
    }
}

pub fn schema() -> Hr<Json> {
    api_info::schema_reply()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rq(l: &Look, method: &str, path: &str, body: &str) -> Req {
        let heads: [(&str, &str); 4] = [("host", "127.0.0.1:5001"), ("x-ootrr-token", l.token()), ("origin", "http://127.0.0.1:5001"), ("content-type", "application/json")];
        Req { method: method.into(), path: path.into(), query: Vec::new(), heads: heads.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), body: body.as_bytes().to_vec() }
    }

    #[test]
    fn the_page_and_its_settings_calls_answer() {
        let l: Look = Look::new(5001);
        for p in ["/", "/app.js", "/js/menu.js", "/style.css", "/fonts/inter.woff2", "/api/info", "/api/schema"] {
            assert_eq!(l.answer(&rq(&l, "GET", p, "")).status, 200, "{p}");
        }
        for p in ["/api/settings/encode", "/api/settings/estimate"] {
            assert_eq!(l.answer(&rq(&l, "POST", p, r#"{"settings":{}}"#)).status, 200, "{p}");
        }
    }

    #[test]
    fn nothing_that_builds_opens_or_reads_a_folder_answers() {
        let l: Look = Look::new(5001);
        for p in ["/api/build", "/api/generate", "/api/pick-folder", "/api/open-folder", "/api/seed/read", "/api/tracker/open", "/api/ap/setup", "/api/ap/build", "/api/settings", "/api/nothing"] {
            assert_eq!(l.answer(&rq(&l, "POST", p, "{}")).status, 403, "{p}");
        }
        for p in ["/api/fs", "/api/validate", "/api/jobs/1", "/api/update", "/api/build/zip", "/api/ap/world"] {
            assert_eq!(l.answer(&rq(&l, "GET", p, "")).status, 403, "{p}");
        }
    }

    #[test]
    fn another_site_is_refused() {
        let l: Look = Look::new(5001);
        let mut r: Req = rq(&l, "GET", "/api/schema", "");
        r.heads[2].1 = "http://evil.example".into();
        assert_eq!(l.answer(&r).status, 403);
        assert!(l.check(&r).is_err());
        r.heads[2].1 = "http://127.0.0.1:5001".into();
        assert!(l.check(&r).is_ok());
        r.heads[0].1 = "evil.example:5001".into();
        assert!(l.check(&r).is_err());
    }
}
