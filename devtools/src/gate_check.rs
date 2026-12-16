use std::collections::BTreeSet as Set;
use std::fs;
use std::io::ErrorKind as Ek;
use std::path::Path as P;
use std::sync::OnceLock;

use ootrr_core::catalog::{Catalog, Loc};
use ootrr_core::difficulty::horde;
use ootrr_core::enemy_rando::data::{self as ed, Age, Data};
use ootrr_core::enemy_rando::gate_lock::{self as gl, Facts, Why};
use ootrr_core::error::{Error as E, Res};
use ootrr_core::json::{self as js, Json};
use ootrr_web::error::{Fail, Hr};

const RECORD: &str = "record";
const BOTH: &str = "record and game";
const NOTHING: &str = "nothing";
const NO_GAME: &str = "no game folder is open on its own, so the checks that read the game files did not run";
const NO_GATES: &str = "there is no gates file beside the placements";

pub fn cat() -> Res<&'static Catalog> {
    static C: OnceLock<Result<Catalog, String>> = OnceLock::new();
    match C.get_or_init(|| Catalog::parse(ootrr_core::slice::data::CATALOG_JSON).map_err(|e| e.to_string())) {
        Ok(c) => Ok(c),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

fn text(y: Why) -> &'static str {
    gl::WHYS.iter().find(|w| w.0 == y).map_or("", |w| w.3)
}

fn why_json(y: Why) -> Json {
    Json::obj().with("code", gl::code(y).into()).with("text", text(y).into())
}

fn why_in(e: &str) -> Option<Why> {
    gl::WHYS.iter().find(|w| e.contains(&format!("refused {} (", w.1))).map(|w| w.0)
}

fn said(ran: &str, why: Option<&str>) -> Json {
    Json::obj().with("ran", ran.into()).with("why", why.map_or(Json::Null, Json::from))
}

pub fn ran(f: Option<&Facts>) -> Json {
    match f {
        Some(_) => said(BOTH, None),
        None => said(RECORD, Some(NO_GAME)),
    }
}

fn faults(kinds: &str, gates: &str, places: &str, f: Option<&Facts>) -> Res<Set<(String, Why)>> {
    let mut d: Data = Data::parse(kinds, places, "{}")?;
    let gj: Json = js::parse(gates).map_err(|e| E::Msg(format!("enemy data: {}: {e}", ed::GATES_FILE)))?;
    let mut out: Set<(String, Why)> = Set::new();
    for (id, j) in gj.as_obj().unwrap_or(&[]) {
        match ed::gate(id, j) {
            Ok(g) => {
                d.gates.insert(id.clone(), g);
            }
            Err(e) => out.extend(why_in(&e.to_string()).map(|y| (id.clone(), y))),
        }
    }
    let c: &Catalog = cat()?;
    for (id, g) in &d.gates {
        let game: Option<Why> = f.and_then(|f| gl::game(&d, c, f, g));
        out.extend([gl::record(&d, Some(c), g), game].into_iter().flatten().map(|y| (id.clone(), y)));
    }
    Ok(out)
}

fn check(kinds: &str, before: (&str, &str), after: (&str, &str), f: Option<&Facts>) -> Hr<Json> {
    let (old, new): (Set<(String, Why)>, Set<(String, Why)>) = match (faults(kinds, before.0, before.1, f), faults(kinds, after.0, after.1, f)) {
        (Ok(o), Ok(n)) => (o, n),
        (Err(e), _) | (_, Err(e)) => return Ok(said(NOTHING, Some(&format!("the enemy data does not load, so the gates were not checked: {e}")))),
    };
    let added: Vec<String> = new.difference(&old).map(|(id, y)| format!("{id} {}: {}", gl::code(*y), text(*y))).collect();
    if !added.is_empty() {
        return Err(Fail::new(422, &format!("refused, nothing was changed: {}", added.join("; "))));
    }
    Ok(ran(f))
}

pub fn refusal(what: &str, y: Why, more: &str) -> Fail {
    Fail::new(422, &format!("refused, nothing was changed: {what} {}: {}{more}", gl::code(y), text(y)))
}

fn beside(p: &P, file: &str) -> Hr<Option<String>> {
    let f: std::path::PathBuf = p.with_file_name(P::new(file).file_name().unwrap_or_default());
    match fs::read_to_string(&f) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == Ek::NotFound => Ok(None),
        Err(e) => Err(Fail::new(409, &format!("{} cannot be read: {e}", f.display()))),
    }
}

fn kinds(p: &P) -> Hr<String> {
    Ok(beside(p, ed::KINDS_FILE)?.unwrap_or_else(|| ed::KINDS.to_string()))
}

pub fn on_gates(p: &P, f: Option<&Facts>, old: &str, new: &str) -> Hr<Json> {
    let places: String = beside(p, ed::PLACEMENTS_FILE)?.unwrap_or_else(|| "[]".to_string());
    check(&kinds(p)?, (old, &places), (new, &places), f)
}

pub fn on_both(p: &P, f: Option<&Facts>, before: (&str, &str), after: (&str, &str)) -> Hr<Json> {
    check(&kinds(p)?, before, after, f)
}

pub fn on_placements(p: &P, f: Option<&Facts>, old: &str, new: &str) -> Hr<Json> {
    let Some(gates) = beside(p, ed::GATES_FILE)? else {
        return Ok(said(NOTHING, Some(NO_GATES)));
    };
    check(&kinds(p)?, (&gates, old), (&gates, new), f)
}

fn names(g: &Json, n: &str) -> bool {
    g.get("opens").and_then(|o| o.get("locations")).and_then(Json::as_arr).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(n)))
}

pub fn chest(o: Json, f: Option<&Facts>, gates: &Json, map: &str, h: u64) -> Res<Json> {
    let Some(loc) = cat()?.by_hash(h).into_iter().find(|l: &&Loc| l.kind == "chest") else {
        return Ok(o.with("location", Json::Null).with("other_map", Json::Null).with("why", why_json(Why::NotItsId)).with("taken", Json::Null));
    };
    let me: Age = gl::map_age(map);
    let other: Option<String> = loc.refs.iter().filter(|r| r.hash == h).flat_map(|r| r.files.iter()).filter_map(|x| horde::map_of(x)).find(|m| m.as_str() != map && gl::map_age(m) != me);
    let taken: Option<&str> = gates.as_obj().unwrap_or(&[]).iter().find(|(_, g)| names(g, &loc.name)).map(|(k, _)| k.as_str());
    let why: Option<Why> = f.and_then(|f| gl::chest_why(f, loc)).or(taken.map(|_| Why::Taken));
    Ok(o.with("location", loc.name.as_str().into())
        .with("other_map", other.map_or(Json::Null, |m| m.as_str().into()))
        .with("why", why.map_or(Json::Null, why_json))
        .with("taken", taken.map_or(Json::Null, Json::from)))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::path::PathBuf as PB;

    use ootrr_core::romfs::Romfs;
    use ootrr_web::req::Req;

    use super::*;
    use crate::api::{Answer, Api};

    const FIXTURES: &str = include_str!("../../data/schemas/gates.refusals.json");

    pub(crate) fn game_dir() -> Option<PB> {
        std::env::var_os(crate::opts::ENV).filter(|r| !r.is_empty()).map(PB::from).filter(|p| p.is_dir())
    }

    fn cases() -> Vec<Json> {
        js::parse(FIXTURES).unwrap().get("cases").and_then(Json::as_arr).unwrap().to_vec()
    }

    fn named(c: &Json, k: &str) -> String {
        c.get(k).and_then(Json::as_str).unwrap().to_string()
    }

    fn put_all(o: &mut Json, set: Option<&Json>) {
        for (k, v) in set.and_then(Json::as_obj).unwrap_or(&[]) {
            o.put(k, v.clone());
        }
    }

    fn expand(c: &Json) -> (Json, Json) {
        let Some(base) = c.get("base").and_then(Json::as_str) else {
            return (c.get("gates").unwrap().clone(), c.get("placements").unwrap().clone());
        };
        let b: Json = cases().into_iter().find(|x| x.get("case").and_then(Json::as_str) == Some(base)).unwrap();
        let (mut gates, mut places): (Json, Json) = expand(&b);
        let id: String = named(c, "id");
        let Json::Obj(gs) = &mut gates else { panic!("gates is not an object") };
        if let Some(r) = c.get("remove").and_then(Json::as_str) {
            gs.retain(|(k, _)| k != r);
        }
        let subject: &mut Json = &mut gs.iter_mut().find(|(k, _)| *k == id).unwrap().1;
        if let (Some(drop), Json::Obj(m)) = (c.get("drop").and_then(Json::as_arr), &mut *subject) {
            m.retain(|(k, _)| !drop.iter().any(|d| d.as_str() == Some(k.as_str())));
        }
        put_all(subject, c.get("set"));
        let copy: Json = subject.clone();
        if let Some(n) = c.get("copy_as").and_then(Json::as_str) {
            gs.push((n.to_string(), copy));
        }
        for (k, v) in c.get("set_other").and_then(Json::as_obj).unwrap_or(&[]) {
            put_all(&mut gs.iter_mut().find(|(g, _)| g == k).unwrap().1, Some(v));
        }
        if let Json::Arr(ps) = &mut places {
            for p in ps.iter_mut() {
                put_all(p, c.get("set_placement"));
            }
        }
        (gates, places)
    }

    fn before_of(c: &Json) -> (Json, Json) {
        match c.get("base").and_then(Json::as_str) {
            Some(b) => expand(&cases().into_iter().find(|x| named(x, "case") == b).unwrap()),
            None => (Json::obj(), c.get("placements").unwrap().clone()),
        }
    }

    #[test]
    fn feat_an_edit_that_makes_a_fixture_s_refusal_is_refused_with_the_build_s_code_and_text() {
        let facts: Option<Facts> = game_dir().map(|r| Facts::read(&mut Romfs::open(&r).unwrap(), cat().unwrap()).unwrap());
        let mut wrong: Vec<String> = Vec::new();
        let mut met: Set<String> = Set::new();
        for c in cases() {
            let (name, id, want): (String, String, String) = (named(&c, "case"), named(&c, "id"), named(&c, "expect"));
            if c.get("game").and_then(Json::as_bool) == Some(true) && want != "ok" && facts.is_none() {
                println!("skipped {name}: set OOTRR_ROMFS");
                continue;
            }
            let ((g0, p0), (g1, p1)): ((Json, Json), (Json, Json)) = (before_of(&c), expand(&c));
            let got: Hr<Json> = check(ed::KINDS, (&g0.to_string(), &p0.to_string()), (&g1.to_string(), &p1.to_string()), facts.as_ref());
            let seen: String = match &got {
                Ok(j) => format!("ok ({})", j.get("ran").and_then(Json::as_str).unwrap_or("")),
                Err(e) => format!("{} {}", e.status, e.msg),
            };
            println!("FIXTURE {name}: {seen}");
            let pass: bool = match (&got, want.as_str()) {
                (Ok(j), "ok") => j.get("ran").and_then(Json::as_str) != Some(NOTHING),
                (Err(e), w) => e.status == 422 && e.msg.contains(&format!("{id} {w}: {}", text(gl::WHYS.iter().find(|x| x.1 == w).unwrap().0))),
                _ => false,
            };
            if !pass {
                wrong.push(format!("{name}: {seen}, want {want}"));
            }
            met.insert(want);
        }
        assert!(wrong.is_empty(), "fixtures the check answers wrongly: {wrong:#?}");
        let missing: Vec<&str> = gl::WHYS.iter().map(|w| w.1).filter(|c| !met.contains(*c)).collect();
        assert!(facts.is_none() || missing.is_empty(), "no fixture for {missing:?}");
    }

    fn laid(j: &Json) -> String {
        let (open, close, items): (&str, &str, Vec<String>) = match j {
            Json::Obj(m) => ("{", "}", m.iter().map(|(k, v)| format!("{}: {}", Json::from(k.as_str()), crate::records::record_text(v, "\n"))).collect()),
            _ => ("[", "]", j.as_arr().unwrap_or(&[]).iter().map(|v| crate::records::record_text(v, "\n")).collect()),
        };
        format!("{open}\n {}\n{close}\n", items.join(",\n "))
    }

    pub(crate) fn both_ages_files(n: &str, wall: bool) -> (PB, String, String) {
        let c: Json = cases().into_iter().find(|c| named(c, "case") == "ok both ages").unwrap();
        let (mut gates, places): (Json, Json) = expand(&c);
        if wall {
            let mut w: Json = gates.get("extra/gate_41").unwrap().clone();
            if let Json::Obj(m) = &mut w {
                m.retain(|(k, _)| !["target", "locks", "held"].contains(&k.as_str()));
            }
            let barrier: Json = js::parse(r#"{"name": "t", "map": "GerudoFortress_Adult", "walls": [[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]], "sink": 0.0, "radius": 10.0, "guard_kind": null, "more_kind": null, "loose": [], "scale": 1.0, "closed_forest_only": false, "held": false}"#).unwrap();
            w.put("map", "GerudoFortress".into());
            w.put("watches", Json::Arr(Vec::new()));
            w.put("opens", js::parse(r#"{"locations": ["GF Top Chest"], "exits": [], "entries": []}"#).unwrap());
            w.put("barrier", barrier);
            gates.put("extra/gate_50", w);
            let mut broken: Json = gates.get("extra/gate_42").unwrap().clone();
            broken.put("opens", Json::Null);
            gates.put("extra/gate_42", broken);
        }
        let d: PB = std::env::temp_dir().join(format!("ootrr-gate-check-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data")).unwrap();
        let (gt, pt): (String, String) = (laid(&gates), laid(&places));
        fs::write(crate::gates::path(&d), &gt).unwrap();
        fs::write(crate::placements::path(&d), &pt).unwrap();
        (d, gt, pt)
    }

    pub(crate) fn post(a: &Api, path: &str, body: &str) -> (u16, Json) {
        let heads: Vec<(String, String)> = vec![("host".into(), "127.0.0.1:47822".into()), ("content-type".into(), "application/json".into()), ("origin".into(), "http://127.0.0.1:47822".into())];
        let r: Answer = a.answer(&Req { method: "POST".into(), path: path.into(), query: Vec::new(), heads, body: body.as_bytes().to_vec() });
        (r.status, js::parse(&String::from_utf8(r.body).unwrap()).unwrap())
    }

    pub(crate) fn version(t: &str) -> String {
        crate::records::hash(t.as_bytes())
    }

    #[test]
    fn feat_deleting_one_age_releasing_the_last_guard_or_changing_a_guard_s_kind_is_refused_with_both_files_unchanged() {
        let (d, gt, pt): (PB, String, String) = both_ages_files("refused", false);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        let (gv, pv): (String, String) = (version(&gt), version(&pt));
        let asks: [(&str, String, &str); 5] = [
            ("/api/gates/edit", format!(r#"{{"op":"delete","id":"extra/gate_42","version":"{gv}"}}"#), "extra/gate_41 one_age_only"),
            ("/api/gates/edit", format!(r#"{{"op":"update","id":"extra/gate_41","version":"{gv}","record":{{"watches":[]}}}}"#), "extra/gate_41 no_guard"),
            ("/api/gates/edit", format!(r#"{{"op":"update","id":"extra/gate_42","version":"{gv}","record":{{"locks":{{"enemies":{{"guard_kind":"Enemy_C_BigOcto","more_kind":null,"zone":{{"center":[0.0,0.0,0.0],"half":[10.0,10.0],"height":8.0,"yaw":0.0}}}}}}}}}}"#), "extra/gate_42 nothing_beats_it"),
            ("/api/placements/edit", format!(r#"{{"op":"delete","id":"extra/gate/42/0","version":"{pv}"}}"#), "extra/gate_42 no_guard"),
            ("/api/placements/edit", format!(r#"{{"op":"batch","version":"{pv}","ops":[{{"op":"delete","id":"extra/gate/41/0"}}]}}"#), "extra/gate_41 no_guard"),
        ];
        let mut seen: Vec<String> = Vec::new();
        for (path, body, want) in &asks {
            let (st, j): (u16, Json) = post(&a, path, body);
            let msg: String = j.get("error").and_then(Json::as_str).unwrap_or("").to_string();
            println!("ASK {path} {body}\nANSWER {st} {j}");
            let same: bool = fs::read_to_string(crate::gates::path(&d)).unwrap() == gt && fs::read_to_string(crate::placements::path(&d)).unwrap() == pt;
            if st != 422 || !msg.contains(want) || !same {
                seen.push(format!("{want}: {st} {msg}, files unchanged {same}"));
            }
        }
        let _ = fs::remove_dir_all(&d);
        assert!(seen.is_empty(), "edits not refused as they should be: {seen:#?}");
    }

    #[test]
    fn feat_a_wall_gate_edit_saves_beside_a_refusal_that_was_there_before_and_says_only_the_record_check_ran() {
        let (d, gt, _): (PB, String, String) = both_ages_files("wall", true);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        let body: String = format!(r#"{{"op":"update","id":"extra/gate_50","version":"{}","record":{{"room":2}}}}"#, version(&gt));
        let (st, j): (u16, Json) = post(&a, "/api/gates/edit", &body);
        println!("ASK /api/gates/edit {body}\nANSWER {st} {j}");
        let now: String = fs::read_to_string(crate::gates::path(&d)).unwrap();
        let _ = fs::remove_dir_all(&d);
        assert_eq!(st, 200, "{j}");
        assert_eq!(j.get("checked").and_then(|c| c.get("ran")).and_then(Json::as_str), Some(RECORD));
        assert_eq!(j.get("checked").and_then(|c| c.get("why")).and_then(Json::as_str), Some(NO_GAME));
        assert_eq!(js::parse(&now).unwrap().get("extra/gate_50").and_then(|g| g.get("room")), Some(&Json::Int(2)));
    }

    #[test]
    fn feat_each_chest_of_a_map_says_its_location_the_other_age_s_map_and_why_it_cannot_be_gated() {
        let Some(root) = game_dir() else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let (d, _, _): (PB, String, String) = both_ages_files("targets", false);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        a.open(&root, None, &[]).unwrap();
        let get = |map: &str| {
            let heads: Vec<(String, String)> = vec![("host".into(), "127.0.0.1:47822".into())];
            let r: Answer = a.answer(&Req { method: "GET".into(), path: "/api/silver/targets".into(), query: vec![("map".into(), map.into())], heads, body: Vec::new() });
            js::parse(&String::from_utf8(r.body).unwrap()).unwrap()
        };
        let by = |j: &Json, hex: &str| -> Json {
            let h: String = u64::from_str_radix(hex, 16).unwrap().to_string();
            j.get("chests").and_then(Json::as_arr).unwrap().iter().find(|c| c.get("hash").and_then(Json::as_str) == Some(h.as_str())).unwrap().clone()
        };
        let kf: Json = get("KokiriForest_Child");
        let sword: Json = by(&kf, "e89059b57059473a");
        println!("KokiriForest_Child sword chest: {sword}\nchecked: {}", kf.get("checked").unwrap());
        let hf: Json = get("HyruleField_Child");
        let paradox: Json = by(&hf, "292e3ed6acacbe44");
        println!("HyruleField_Child paradox chest: {paradox}");
        let _ = fs::remove_dir_all(&d);
        assert_eq!(sword.get("location").and_then(Json::as_str), Some("KF Kokiri Sword Chest"));
        assert_eq!(sword.get("other_map").and_then(Json::as_str), Some("KokiriForest_Adult"));
        assert_eq!(sword.get("taken").and_then(Json::as_str), Some("extra/gate_41"));
        assert_eq!(sword.get("why").and_then(|w| w.get("code")).and_then(Json::as_str), Some("taken"));
        assert_eq!(paradox.get("location").and_then(Json::as_str), Some("HF Paradox Chest"));
        assert_eq!(paradox.get("why"), Some(&why_json(Why::NoHiddenVersion)));
        assert_eq!(paradox.get("taken"), Some(&Json::Null));
        assert_eq!(kf.get("checked").and_then(|c| c.get("ran")).and_then(Json::as_str), Some(BOTH));
        assert!(sword.get("gyaml").is_some() && sword.get("pos").is_some() && sword.get("room").is_some(), "{sword}");
    }
}
