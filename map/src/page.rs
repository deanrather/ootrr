const FILES: [(&str, &str, &str); 6] = [
    ("/", "text/html; charset=utf-8", include_str!("../page/index.html")),
    ("/app.js", "text/javascript; charset=utf-8", include_str!("../page/app.js")),
    ("/api.js", "text/javascript; charset=utf-8", include_str!("../page/api.js")),
    ("/panel.js", "text/javascript; charset=utf-8", include_str!("../page/panel.js")),
    ("/start.js", "text/javascript; charset=utf-8", include_str!("../page/start.js")),
    ("/live.js", "text/javascript; charset=utf-8", include_str!("../page/live.js")),
];

pub fn get(path: &str) -> Option<(&'static str, Vec<u8>)> {
    let path: &str = if path == "/index.html" { "/" } else { path };
    FILES.iter().find(|f| f.0 == path).map(|f| (f.1, f.2.as_bytes().to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_holds_every_file_it_names() {
        let html: &str = FILES[0].2;
        let mut n: usize = 0;
        for s in html.split("src=\"").skip(1) {
            let f: &str = s.split('"').next().unwrap();
            assert!(get(&format!("/{f}")).is_some(), "{f}");
            n += 1;
        }
        assert_eq!(n + 1, FILES.len());
        assert!(get("/../Cargo.toml").is_none());
        assert!(get("/index.html").is_some());
    }
}
