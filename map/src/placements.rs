use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::time::{SystemTime as ST, UNIX_EPOCH as EPOCH};

use ootrr_core::json::{self, Json, Limits as JL};
use ootrr_core::settings::digest::sha256_hex as sha;
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

pub const FILE: &str = "data/enemy_placements.json";
const BIG: JL = JL { depth: 64, bytes: 1 << 30 };
const SHORT: usize = 16;

struct Item {
    at: usize,
    end: usize,
    id: String,
    rec: Json,
}

struct Doc {
    text: String,
    nl: &'static str,
    open: usize,
    close: usize,
    items: Vec<Item>,
}

pub fn path(modkit: &P) -> PB {
    modkit.join(FILE)
}

fn bad_file(m: &str) -> Fail {
    Fail::new(422, &format!("the placements file is not a list of placement records: {m}"))
}

fn hash(b: &[u8]) -> String {
    sha(b).chars().take(SHORT).collect()
}

pub fn rev(rec: &Json) -> String {
    hash(rec.to_string().as_bytes())
}

fn skip(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        i += 1;
    }
    i
}

fn close_of(b: &[u8], at: usize) -> Option<usize> {
    let mut depth: usize = 0;
    let mut s: bool = false;
    let mut esc: bool = false;
    for (i, c) in b.iter().enumerate().skip(at) {
        if s {
            if esc {
                esc = false;
            } else if *c == b'\\' {
                esc = true;
            } else if *c == b'"' {
                s = false;
            }
            continue;
        }
        match c {
            b'"' => s = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn load(text: String) -> Hr<Doc> {
    let b: &[u8] = text.as_bytes();
    let start: usize = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let open: usize = skip(b, start);
    if b.get(open) != Some(&b'[') {
        return Err(bad_file("it does not start with ["));
    }
    let mut items: Vec<Item> = Vec::new();
    let mut i: usize = skip(b, open + 1);
    let close: usize = loop {
        if items.is_empty() && b.get(i) == Some(&b']') {
            break i;
        }
        if b.get(i) != Some(&b'{') {
            return Err(bad_file(&format!("byte {i} starts no record")));
        }
        let end: usize = close_of(b, i).ok_or_else(|| bad_file(&format!("the record at byte {i} never ends")))?;
        let rec: Json = json::parse_with(text.get(i..end).unwrap_or(""), &BIG).map_err(|e| bad_file(&e.to_string()))?;
        let id: String = rec.get("id").and_then(Json::as_str).ok_or_else(|| bad_file(&format!("the record at byte {i} has no text id")))?.to_string();
        if items.iter().any(|x| x.id == id) {
            return Err(bad_file(&format!("id {id} is there twice")));
        }
        items.push(Item { at: i, end, id, rec });
        i = skip(b, end);
        match b.get(i) {
            Some(b',') => i = skip(b, i + 1),
            Some(b']') => break i,
            _ => return Err(bad_file(&format!("byte {i} is neither , nor ]"))),
        }
    };
    if skip(b, close + 1) != b.len() {
        return Err(bad_file("there is text after the closing ]"));
    }
    let head: &[u8] = b.get(..b.len().min(4096)).unwrap_or(b);
    let nl: &'static str = if head.windows(2).any(|w| w == b"\r\n") { "\r\n" } else { "\n" };
    Ok(Doc { text, nl, open, close, items })
}

fn read(p: &P) -> Hr<Doc> {
    let text: String = fs::read_to_string(p).map_err(|e| Fail::new(409, &format!("the placements file {} cannot be read: {e}", p.display())))?;
    load(text)
}

fn num(f: f64) -> String {
    let e: String = format!("{f:e}");
    let (m, x): (&str, &str) = e.split_once('e').unwrap_or((e.as_str(), "0"));
    let x: i32 = x.parse().unwrap_or(0);
    if (-4..16).contains(&x) {
        let s: String = f.to_string();
        if s.contains('.') { s } else { format!("{s}.0") }
    } else {
        format!("{m}e{}{:02}", if x < 0 { '-' } else { '+' }, x.unsigned_abs())
    }
}

fn text(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn line(out: &mut String, nl: &str, lvl: usize) {
    out.push_str(nl);
    out.push_str(&" ".repeat(lvl));
}

fn put(v: &Json, lvl: usize, nl: &str, out: &mut String) {
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(n) => out.push_str(&n.to_string()),
        Json::Num(f) => out.push_str(&num(*f)),
        Json::Str(s) => text(s, out),
        Json::Arr(a) if a.is_empty() => out.push_str("[]"),
        Json::Obj(m) if m.is_empty() => out.push_str("{}"),
        Json::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(out, nl, lvl + 1);
                put(x, lvl + 1, nl, out);
            }
            line(out, nl, lvl);
            out.push(']');
        }
        Json::Obj(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(out, nl, lvl + 1);
                text(k, out);
                out.push_str(": ");
                put(x, lvl + 1, nl, out);
            }
            line(out, nl, lvl);
            out.push('}');
        }
    }
}

fn record_text(rec: &Json, nl: &str) -> String {
    let mut out: String = String::new();
    put(rec, 1, nl, &mut out);
    out
}

fn like(old: Option<&Json>, new: &Json) -> Json {
    match (old, new) {
        (Some(Json::Num(_)), Json::Int(n)) => Json::Num(*n as f64),
        (Some(Json::Arr(o)), Json::Arr(a)) => Json::Arr(a.iter().enumerate().map(|(i, x)| like(o.get(i), x)).collect()),
        (Some(o @ Json::Obj(_)), Json::Obj(m)) => Json::Obj(m.iter().map(|(k, x)| (k.clone(), like(o.get(k), x))).collect()),
        _ => new.clone(),
    }
}

fn joined(parts: &[&str]) -> String {
    parts.concat()
}

fn cut(t: &str, a: usize, b: usize) -> &str {
    t.get(a..b).unwrap_or("")
}

fn replaced(d: &Doc, k: usize, new: &str) -> String {
    let n: usize = d.text.len();
    joined(&[cut(&d.text, 0, d.items[k].at), new, cut(&d.text, d.items[k].end, n)])
}

fn added(d: &Doc, new: &str) -> String {
    let (t, n): (&str, usize) = (d.text.as_str(), d.text.len());
    match d.items.last() {
        Some(l) => joined(&[cut(t, 0, l.end), ",", d.nl, " ", new, cut(t, l.end, n)]),
        None => joined(&[cut(t, 0, d.open + 1), d.nl, " ", new, d.nl, cut(t, d.close, n)]),
    }
}

fn removed(d: &Doc, k: usize) -> String {
    let (t, n): (&str, usize) = (d.text.as_str(), d.text.len());
    let (a, b): (usize, usize) = match (d.items.len(), k) {
        (1, _) => (d.open + 1, d.close),
        (_, 0) => (d.items[0].at, d.items[1].at),
        _ => (d.items[k - 1].end, d.items[k].end),
    };
    joined(&[cut(t, 0, a), cut(t, b, n)])
}

fn save(p: &P, text: &str) -> Hr<()> {
    let tmp: PB = p.with_extension("json.tmp");
    let fail = |e: std::io::Error| Fail::new(500, &format!("the placements file {} was not saved: {e}", p.display()));
    fs::write(&tmp, text.as_bytes()).and_then(|_| fs::rename(&tmp, p)).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        fail(e)
    })
}

fn new_id(d: &Doc) -> String {
    let t: u128 = ST::now().duration_since(EPOCH).map(|x| x.as_nanos()).unwrap_or(0);
    let mut n: u32 = 0;
    loop {
        let id: String = hash(format!("{t} {n} {}", d.text.len()).as_bytes());
        if !d.items.iter().any(|x| x.id == id) {
            return id;
        }
        n += 1;
    }
}

pub fn list(p: &P, map: Option<&str>) -> Hr<Json> {
    let d: Doc = read(p)?;
    let mut recs: Vec<Json> = Vec::new();
    let mut revs: Json = Json::obj();
    for x in d.items.iter().filter(|x| map.is_none_or(|m| x.rec.get("map").and_then(Json::as_str) == Some(m))) {
        revs.put(&x.id, rev(&x.rec).into());
        recs.push(x.rec.clone());
    }
    Ok(Json::obj().with("version", hash(d.text.as_bytes()).into()).with("placements", Json::Arr(recs)).with("revs", revs))
}

fn stale_check(id: &str, cur: &Json, stale: bool, given: Option<&str>) -> Hr<()> {
    let now: String = rev(cur);
    match given {
        Some(g) if g != now => Err(Fail::new(409, &format!("placement {id} changed on disk since you read it; reload the placements and make the change again"))),
        None if stale => Err(Fail::new(409, &format!("the placements file changed on disk since you read it and the request has no rev for placement {id}; reload the placements and make the change again"))),
        _ => Ok(()),
    }
}

pub fn edit(p: &P, j: &Json) -> Hr<Json> {
    let op: &str = body::text(j, "op")?;
    let version: &str = body::text(j, "version")?;
    let given: Option<&str> = body::opt_text(j, "rev")?;
    let d: Doc = read(p)?;
    let stale: bool = version != hash(d.text.as_bytes());
    let pos = |id: &str| d.items.iter().position(|x| x.id == id);
    let gone = |id: &str| {
        if stale {
            Fail::new(409, &format!("placement {id} was deleted on disk since you read it; reload the placements"))
        } else {
            Fail::new(404, &format!("no placement has id {id}"))
        }
    };
    let (id, out, saved): (String, String, Option<Json>) = match op {
        "add" => {
            let rec: &Json = j.get("record").filter(|r| matches!(r, Json::Obj(_))).ok_or_else(|| Fail::bad("record must be an object"))?;
            let id: String = match rec.get("id") {
                None => new_id(&d),
                Some(Json::Str(s)) if !s.is_empty() => s.clone(),
                Some(_) => return Err(Fail::bad("id must be a text")),
            };
            if pos(&id).is_some() {
                let why: &str = if stale { "was added on disk since you read it" } else { "exists already" };
                return Err(Fail::new(409, &format!("placement {id} {why}")));
            }
            let mut m: Vec<(String, Json)> = vec![("id".to_string(), id.as_str().into())];
            m.extend(rec.as_obj().unwrap_or(&[]).iter().filter(|e| e.0 != "id").cloned());
            let new: Json = Json::Obj(m);
            let out: String = added(&d, &record_text(&new, d.nl));
            (id, out, Some(new))
        }
        "update" => {
            let id: &str = body::text(j, "id")?;
            let k: usize = pos(id).ok_or_else(|| gone(id))?;
            let cur: &Json = &d.items[k].rec;
            stale_check(id, cur, stale, given)?;
            let set: &[(String, Json)] = match j.get("record") {
                None => &[],
                Some(Json::Obj(m)) => m,
                Some(_) => return Err(Fail::bad("record must be an object")),
            };
            let unset: Vec<&str> = match j.get("unset") {
                None => Vec::new(),
                Some(Json::Arr(a)) => a.iter().map(|x| x.as_str().ok_or_else(|| Fail::bad("unset must be a list of field names"))).collect::<Hr<Vec<&str>>>()?,
                Some(_) => return Err(Fail::bad("unset must be a list of field names")),
            };
            if set.iter().any(|(f, v)| f == "id" && v.as_str() != Some(id)) || unset.contains(&"id") {
                return Err(Fail::bad("an update cannot change or remove id"));
            }
            let mut new: Json = cur.clone();
            for (f, v) in set {
                let w: Json = like(cur.get(f), v);
                new.put(f, w);
            }
            if let Json::Obj(m) = &mut new {
                m.retain(|(f, _)| !unset.contains(&f.as_str()));
            }
            let out: String = if new == *cur { d.text.clone() } else { replaced(&d, k, &record_text(&new, d.nl)) };
            (id.to_string(), out, Some(new))
        }
        "delete" => {
            let id: &str = body::text(j, "id")?;
            let k: usize = pos(id).ok_or_else(|| gone(id))?;
            stale_check(id, &d.items[k].rec, stale, given)?;
            (id.to_string(), removed(&d, k), None)
        }
        _ => return Err(Fail::bad("op must be add, update or delete")),
    };
    let changed: bool = out != d.text;
    if changed {
        let check: Doc = load(out.clone()).map_err(|f| Fail::new(500, &format!("refused to save: the edit would break the file ({})", f.msg)))?;
        let want: usize = if op == "delete" { d.items.len() - 1 } else if op == "add" { d.items.len() + 1 } else { d.items.len() };
        if check.items.len() != want {
            return Err(Fail::new(500, "refused to save: the edit would change the number of records wrongly"));
        }
        save(p, &out)?;
    }
    let after: Doc = if changed { read(p)? } else { d };
    let rec: Json = after.items.iter().find(|x| x.id == id).map(|x| x.rec.clone()).unwrap_or(Json::Null);
    if rec != saved.unwrap_or(Json::Null) {
        return Err(Fail::new(500, &format!("placement {id} reads back different from what was saved")));
    }
    let r: Json = if rec == Json::Null { Json::Null } else { rev(&rec).into() };
    Ok(Json::obj()
        .with("op", op.into())
        .with("id", id.as_str().into())
        .with("record", rec)
        .with("rev", r)
        .with("version", hash(after.text.as_bytes()).into())
        .with("changed", changed.into())
        .with("reapplied", (stale && changed).into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = " {\r\n  \"id\": \"a1\",\r\n  \"map\": \"M\",\r\n  \"pos\": [\r\n   0.02,\r\n   103.616,\r\n   -0.0\r\n  ],\r\n  \"rot_y\": 0.0,\r\n  \"setting\": null,\r\n  \"attachments\": [],\r\n  \"drop\": {},\r\n  \"notes\": {\r\n   \"source\": \"rays \\\"q\\\" caf\u{e9} \\u0001 tab\\t\",\r\n   \"tiny\": 1e-05,\r\n   \"huge\": 1.5e+16,\r\n   \"round\": 1000000000000000.0\r\n  }\r\n }";
    const B: &str = " {\r\n  \"id\": \"b2\",\r\n  \"map\": \"M\",\r\n  \"room\": 3,\r\n  \"pos\": [\r\n   1.5,\r\n   2.0,\r\n   3.25\r\n  ],\r\n  \"always\": false\r\n }";
    const C: &str = " {\r\n  \"id\": \"c3\",\r\n  \"map\": \"N\",\r\n  \"pos\": [\r\n   9.0,\r\n   8.0,\r\n   7.0\r\n  ],\r\n  \"notes\": {\r\n   \"why\": \"kept\"\r\n  }\r\n }";

    fn file(recs: &[&str]) -> String {
        if recs.is_empty() {
            return "[]\r\n".to_string();
        }
        format!("[\r\n{}\r\n]\r\n", recs.join(",\r\n"))
    }

    fn dir(n: &str, text: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-placements-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data")).unwrap();
        fs::write(path(&d), text).unwrap();
        d
    }

    fn version(p: &P) -> String {
        list(p, None).unwrap().get("version").and_then(Json::as_str).unwrap().to_string()
    }

    fn ask(p: &P, req: &str) -> Hr<Json> {
        edit(p, &json::parse(req).unwrap())
    }

    fn on_disk(p: &P) -> String {
        fs::read_to_string(p).unwrap()
    }

    #[test]
    fn a_record_written_back_is_the_python_writer_s_bytes() {
        for r in [A, B, C] {
            let rec: Json = json::parse(r).unwrap();
            assert_eq!(format!(" {}", record_text(&rec, "\r\n")), r);
            assert_eq!(format!(" {}", record_text(&rec, "\n")), r.replace("\r\n", "\n"));
        }
        for (f, s) in [(0.0, "0.0"), (-0.0, "-0.0"), (12.0, "12.0"), (0.0001, "0.0001"), (0.00001, "1e-05"), (1e16, "1e+16"), (1.5e-7, "1.5e-07"), (123456789.125, "123456789.125"), (1e300, "1e+300")] {
            assert_eq!(num(f), s);
        }
    }

    #[test]
    fn an_update_changes_only_the_touched_record_and_replies_the_record_as_saved() {
        let t: String = file(&[A, B, C]);
        let d: PB = dir("update", &t);
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"record\":{{\"pos\":[4,5.5,6],\"origin\":\"hand\"}}}}")).unwrap();
        let after: String = on_disk(&p);
        let (pre, post): (usize, usize) = (t.find(B).unwrap(), t.len() - t.find(B).unwrap() - B.len());
        assert_eq!(after[..pre], t[..pre]);
        assert_eq!(after[after.len() - post..], t[t.len() - post..]);
        assert!(after.contains(A) && after.contains(C));
        assert!(after.contains("  \"pos\": [\r\n   4.0,\r\n   5.5,\r\n   6.0\r\n  ],\r\n  \"always\": false,\r\n  \"origin\": \"hand\"\r\n }"), "{after}");
        let rec: &Json = out.get("record").unwrap();
        assert_eq!(rec.get("pos"), Some(&Json::Arr(vec![Json::Num(4.0), Json::Num(5.5), Json::Num(6.0)])));
        assert_eq!(rec.get("room"), Some(&Json::Int(3)));
        assert_eq!(out.get("rev").and_then(Json::as_str), Some(rev(rec).as_str()));
        assert_eq!(out.get("version").and_then(Json::as_str), Some(version(&p).as_str()));
        assert_eq!(out.get("reapplied"), Some(&Json::Bool(false)));
        assert!(!p.with_extension("json.tmp").exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn notes_are_kept_and_an_unset_field_goes_and_id_cannot_change() {
        let d: PB = dir("notes", &file(&[A, B, C]));
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"c3\",\"version\":\"{v}\",\"record\":{{\"map\":\"N_Child\"}}}}")).unwrap();
        assert_eq!(out.get("record").and_then(|r| r.get("notes")), json::parse(C).unwrap().get("notes"));
        assert!(on_disk(&p).contains("  \"notes\": {\r\n   \"why\": \"kept\"\r\n  }\r\n }\r\n]\r\n"));
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"unset\":[\"always\",\"room\"]}}")).unwrap();
        let rec: &Json = out.get("record").unwrap();
        assert!(rec.get("always").is_none() && rec.get("room").is_none() && rec.get("pos").is_some());
        let v: String = version(&p);
        for b in [format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"record\":{{\"id\":\"zz\"}}}}"), format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"unset\":[\"id\"]}}")] {
            assert_eq!(ask(&p, &b).unwrap_err().status, 400, "{b}");
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_update_that_changes_nothing_leaves_the_file_byte_identical() {
        let t: String = file(&[A, B, C]);
        let d: PB = dir("same", &t);
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"a1\",\"version\":\"{v}\",\"record\":{}}}", json::parse(A).unwrap())).unwrap();
        assert_eq!(out.get("changed"), Some(&Json::Bool(false)));
        assert_eq!(on_disk(&p), t);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn add_appends_one_record_and_names_it_when_the_caller_gave_no_id() {
        let t: String = file(&[A, B]);
        let d: PB = dir("add", &t);
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{{\"id\":\"n1\",\"map\":\"M\",\"pos\":[1.5,2.5,3.5]}}}}")).unwrap();
        assert_eq!(on_disk(&p), file(&[A, B, " {\r\n  \"id\": \"n1\",\r\n  \"map\": \"M\",\r\n  \"pos\": [\r\n   1.5,\r\n   2.5,\r\n   3.5\r\n  ]\r\n }"]));
        assert_eq!(out.get("record").and_then(|r| r.get("id")).and_then(Json::as_str), Some("n1"));
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{{\"map\":\"M\"}}}}")).unwrap();
        let id: &str = out.get("id").and_then(Json::as_str).unwrap();
        assert_eq!(id.len(), SHORT);
        assert_eq!(out.get("record").and_then(|r| r.as_obj()).map(|m| m[0].0.as_str()), Some("id"));
        let v: String = version(&p);
        let dup: Fail = ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{{\"id\":\"n1\"}}}}")).unwrap_err();
        assert!(dup.status == 409 && dup.msg.contains("exists"), "{dup:?}");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn add_to_an_empty_list_and_delete_first_middle_last_and_only() {
        let d: PB = dir("delete", &file(&[]));
        let p: PB = path(&d);
        let v: String = version(&p);
        ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{}}}", json::parse(A).unwrap())).unwrap();
        assert_eq!(on_disk(&p), file(&[A]));
        let del = |id: &str| {
            let v: String = version(&p);
            ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"{id}\",\"version\":\"{v}\"}}")).unwrap()
        };
        let out: Json = del("a1");
        assert_eq!(out.get("record"), Some(&Json::Null));
        assert_eq!(on_disk(&p), file(&[]));
        for (id, left) in [("a1", [B, C]), ("b2", [A, C]), ("c3", [A, B])] {
            fs::write(&p, file(&[A, B, C])).unwrap();
            del(id);
            assert_eq!(on_disk(&p), file(&left), "{id}");
        }
        let v: String = version(&p);
        assert_eq!(ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"zz\",\"version\":\"{v}\"}}")).unwrap_err().status, 404);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_changed_on_disk_is_reapplied_when_the_record_is_unchanged_and_refused_when_it_changed() {
        let d: PB = dir("stale", &file(&[A, B, C]));
        let p: PB = path(&d);
        let seen: Json = list(&p, Some("M")).unwrap();
        let v: String = seen.get("version").and_then(Json::as_str).unwrap().to_string();
        let rv = |id: &str| seen.get("revs").and_then(|r| r.get(id)).and_then(Json::as_str).unwrap().to_string();
        assert_eq!(seen.get("placements").and_then(Json::as_arr).map(<[Json]>::len), Some(2));
        let other: String = C.replace("9.0", "9.5");
        fs::write(&p, file(&[A, B, &other])).unwrap();
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"rev\":\"{}\",\"record\":{{\"room\":4}}}}", rv("b2"))).unwrap();
        assert_eq!(out.get("reapplied"), Some(&Json::Bool(true)));
        assert!(on_disk(&p).contains(&other) && on_disk(&p).contains("\"room\": 4"));
        let moved: Fail = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"rev\":\"{}\",\"record\":{{\"room\":5}}}}", rv("b2"))).unwrap_err();
        assert!(moved.status == 409 && moved.msg.contains("placement b2 changed on disk since you read it"), "{moved:?}");
        let norev: Fail = ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"a1\",\"version\":\"{v}\"}}")).unwrap_err();
        assert!(norev.status == 409 && norev.msg.contains("no rev"), "{norev:?}");
        let before: String = on_disk(&p);
        fs::write(&p, file(&[B, C])).unwrap();
        let gone: Fail = ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"a1\",\"version\":\"{v}\",\"rev\":\"{}\"}}", rv("a1"))).unwrap_err();
        assert!(gone.status == 409 && gone.msg.contains("deleted on disk"), "{gone:?}");
        fs::write(&p, before).unwrap();
        let out: Json = ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"a1\",\"version\":\"{v}\",\"rev\":\"{}\"}}", rv("a1"))).unwrap();
        assert_eq!(out.get("reapplied"), Some(&Json::Bool(true)));
        let raced: Fail = ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{{\"id\":\"c3\"}}}}")).unwrap_err();
        assert!(raced.status == 409 && raced.msg.contains("added on disk"), "{raced:?}");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_failed_save_leaves_the_file_as_it_was() {
        let t: String = file(&[A, B]);
        let d: PB = dir("fail", &t);
        let p: PB = path(&d);
        fs::create_dir_all(p.with_extension("json.tmp").join("x")).unwrap();
        let v: String = version(&p);
        let f: Fail = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"b2\",\"version\":\"{v}\",\"record\":{{\"room\":9}}}}")).unwrap_err();
        assert_eq!(f.status, 500);
        assert_eq!(on_disk(&p), t);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_broken_file_or_request_is_refused_without_writing() {
        let d: PB = dir("broken", "{\"not\":\"a list\"}");
        let p: PB = path(&d);
        assert_eq!(ask(&p, "{\"op\":\"delete\",\"id\":\"a1\",\"version\":\"x\"}").unwrap_err().status, 422);
        fs::write(&p, file(&[A, A])).unwrap();
        assert!(ask(&p, "{\"op\":\"delete\",\"id\":\"a1\",\"version\":\"x\"}").unwrap_err().msg.contains("twice"));
        fs::write(&p, file(&[A])).unwrap();
        for b in ["{\"op\":\"move\",\"version\":\"x\"}", "{\"op\":\"add\",\"version\":\"x\",\"record\":[]}", "{\"op\":\"add\",\"record\":{}}", "{\"op\":\"add\",\"version\":\"x\",\"record\":{\"id\":3}}"] {
            assert_eq!(ask(&p, b).unwrap_err().status, 400, "{b}");
        }
        assert_eq!(on_disk(&p), file(&[A]));
        fs::remove_dir_all(&d).unwrap();
    }
}
