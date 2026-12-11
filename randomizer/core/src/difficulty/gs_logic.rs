use crate::error::{Error as E, Res};
use crate::json::{self, Json};
use crate::slice::world_files;

pub const CLASSES_DATA: &str = include_str!("../../../../data/gs_classes.json");
pub const WORDS: [(&str, &str); 24] = [
    ("can_get_night_gs", "night"),
    ("can_blast_or_smash", "bombable"),
    ("has_explosives", "bombable"),
    ("Bombs", "bombable"),
    ("Megaton_Hammer", "hammer"),
    ("Hookshot", "hookshot"),
    ("Longshot", "longshot"),
    ("Boomerang", "boomerang"),
    ("Slingshot", "ranged"),
    ("Bow", "ranged"),
    ("can_use_projectile", "ranged"),
    ("has_projectile", "ranged"),
    ("has_bombchus", "ranged"),
    ("can_plant_bugs", "soil-and-bugs"),
    ("Song_of_Time", "song"),
    ("Scarecrow", "scarecrow"),
    ("has_fire_source", "fire"),
    ("has_fire_source_with_torch", "fire"),
    ("Dins_Fire", "fire"),
    ("can_plant_bean", "bean"),
    ("spirit_keys", "keys"),
    ("Lens_of_Truth", "lens"),
    ("can_bonk", "tree"),
    ("can_break_crate", "crate"),
];
pub const EXTRA: [(&str, &str); 2] = [("can_break_heated_crate", "crate"), ("Silver_Rupee_", "keys")];

pub fn rule_of(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let key: String = format!("\"{name}\":");
    for t in world_files::all() {
        let Some(i) = t.find(&key) else {
            continue;
        };
        let rest: &str = &t[i + key.len()..];
        let open: usize = rest.find('"')?;
        let body: &str = &rest[open + 1..];
        let close: usize = body.find('"')?;
        return Some(body[..close].split_whitespace().collect::<Vec<&str>>().join(" "));
    }
    None
}

pub const TOOLS: [&str; 4] = ["boomerang", "hookshot", "longshot", "ranged"];
pub const MAX_TERMS: usize = 512;

pub fn region_of(name: &str) -> Option<String> {
    let key: String = format!("\"{name}\":");
    let tag: &str = "\"region_name\":";
    for t in world_files::all() {
        let Some(i) = t.find(&key) else {
            continue;
        };
        let at: usize = t[..i].rfind(tag)?;
        let rest: &str = &t[at + tag.len()..];
        let open: usize = rest.find('"')?;
        let body: &str = &rest[open + 1..];
        return Some(body[..body.find('"')?].to_string());
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Open,
    Close,
    Comma,
    Text,
    Op,
}

fn tokens(rule: &str) -> Res<Vec<Tok>> {
    let cs: Vec<char> = rule.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut i: usize = 0;
    while i < cs.len() {
        let c: char = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '(' {
            out.push(Tok::Open);
            i += 1;
        } else if c == ')' {
            out.push(Tok::Close);
            i += 1;
        } else if c == ',' {
            out.push(Tok::Comma);
            i += 1;
        } else if c == '\'' || c == '"' {
            let end: usize = cs[i + 1..].iter().position(|x| *x == c).ok_or_else(|| E::Msg(format!("logic rule: an open quote in {rule}")))?;
            out.push(Tok::Text);
            i += end + 2;
        } else if c.is_ascii_alphanumeric() || c == '_' {
            let n: usize = cs[i..].iter().take_while(|x| x.is_ascii_alphanumeric() || **x == '_').count();
            out.push(Tok::Word(cs[i..i + n].iter().collect()));
            i += n;
        } else if "!=<>".contains(c) {
            out.push(Tok::Op);
            i += 1;
        } else {
            return Err(E::Msg(format!("logic rule: unexpected '{c}' in {rule}")));
        }
    }
    Ok(out)
}

type Term = Vec<String>;

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }

    fn word_is(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Word(x)) if x == w)
    }

    fn or(&mut self) -> Res<Vec<Term>> {
        let mut out: Vec<Term> = self.and()?;
        while self.word_is("or") {
            self.i += 1;
            out.extend(self.and()?);
            if out.len() > MAX_TERMS {
                return Err(E::Msg("logic rule: too many alternatives".to_string()));
            }
        }
        Ok(out)
    }

    fn and(&mut self) -> Res<Vec<Term>> {
        let mut out: Vec<Term> = self.unit()?;
        while self.word_is("and") {
            self.i += 1;
            let right: Vec<Term> = self.unit()?;
            let mut next: Vec<Term> = Vec::new();
            for a in &out {
                for b in &right {
                    let mut t: Term = a.clone();
                    t.extend(b.iter().cloned());
                    next.push(t);
                }
            }
            if next.len() > MAX_TERMS {
                return Err(E::Msg("logic rule: too many alternatives".to_string()));
            }
            out = next;
        }
        Ok(out)
    }

    fn inside(&mut self) -> Res<Vec<String>> {
        let mut depth: i32 = 1;
        let mut words: Vec<String> = Vec::new();
        while depth > 0 {
            match self.t.get(self.i).cloned() {
                Some(Tok::Open) => depth += 1,
                Some(Tok::Close) => depth -= 1,
                Some(Tok::Word(w)) => words.push(w),
                Some(_) => {}
                None => return Err(E::Msg("logic rule: an unclosed call".to_string())),
            }
            self.i += 1;
        }
        Ok(words)
    }

    fn unit(&mut self) -> Res<Vec<Term>> {
        match self.t.get(self.i).cloned() {
            Some(Tok::Open) if matches!(self.t.get(self.i + 1), Some(Tok::Word(_))) && self.t.get(self.i + 2) == Some(&Tok::Comma) => {
                self.i += 1;
                Ok(vec![self.inside()?])
            }
            Some(Tok::Open) => {
                self.i += 1;
                let out: Vec<Term> = self.or()?;
                if self.peek() != Some(&Tok::Close) {
                    return Err(E::Msg("logic rule: an unclosed bracket".to_string()));
                }
                self.i += 1;
                Ok(out)
            }
            Some(Tok::Word(w)) if w == "not" => {
                self.i += 1;
                let inner: Vec<Term> = self.unit()?;
                let mut words: Vec<String> = vec!["not".to_string()];
                words.extend(inner.into_iter().flatten());
                Ok(vec![words])
            }
            Some(Tok::Word(w)) if (w == "here" || w == "at") && self.t.get(self.i + 1) == Some(&Tok::Open) => {
                self.i += 2;
                if w == "at" {
                    if self.peek() != Some(&Tok::Text) || self.t.get(self.i + 1) != Some(&Tok::Comma) {
                        return Err(E::Msg("logic rule: at() needs a place and a rule".to_string()));
                    }
                    self.i += 2;
                }
                let out: Vec<Term> = self.or()?;
                if self.peek() != Some(&Tok::Close) {
                    return Err(E::Msg("logic rule: an unclosed call".to_string()));
                }
                self.i += 1;
                Ok(out)
            }
            Some(Tok::Word(w)) => {
                self.i += 1;
                let mut words: Vec<String> = vec![w.clone()];
                if self.peek() == Some(&Tok::Open) {
                    self.i += 1;
                    words.extend(self.inside()?);
                }
                while self.peek() == Some(&Tok::Op) {
                    while self.peek() == Some(&Tok::Op) {
                        self.i += 1;
                    }
                    match self.t.get(self.i).cloned() {
                        Some(Tok::Word(x)) => words.push(x),
                        Some(Tok::Text) => {}
                        _ => return Err(E::Msg("logic rule: a comparison needs a value".to_string())),
                    }
                    self.i += 1;
                }
                if w == "False" {
                    return Ok(Vec::new());
                }
                Ok(vec![words])
            }
            _ => Err(E::Msg("logic rule: a word or a bracket is expected".to_string())),
        }
    }
}

fn class_of(w: &str) -> Option<&'static str> {
    WORDS.iter().chain(EXTRA.iter()).find(|(k, _)| w == *k || (k.ends_with('_') && w.starts_with(k))).map(|(_, c)| *c)
}

fn term_classes(t: &Term) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = t.iter().filter_map(|w| class_of(w)).collect();
    out.sort();
    out.dedup();
    out
}

fn terms_of(rule: &str) -> Res<Vec<Term>> {
    let mut p: Parser = Parser { t: tokens(rule)?, i: 0 };
    let terms: Vec<Term> = p.or()?;
    if p.i != p.t.len() {
        return Err(E::Msg(format!("logic rule: could not read all of {rule}")));
    }
    Ok(terms)
}

pub fn every_way_has(rule: &str, word: &str) -> Res<bool> {
    let terms: Vec<Term> = terms_of(rule)?;
    Ok(!terms.is_empty()
        && terms.iter().all(|t| {
            let cut: usize = t.iter().position(|w| w == "not").unwrap_or(t.len());
            t[..cut].iter().any(|w| w == word)
        }))
}

pub fn classes_of(rule: &str) -> Res<Vec<&'static str>> {
    let terms: Vec<Term> = terms_of(rule)?;
    if terms.is_empty() {
        return Err(E::Msg(format!("logic rule: {rule} can never be met")));
    }
    if let Some(w) = terms.iter().flatten().find(|w| w.starts_with("logic_")) {
        return Err(E::Msg(format!("a trick ({w}) is one of the ways to reach it, so a new spot could be harder than the logic when the trick is on")));
    }
    let sets: Vec<Vec<&'static str>> = terms.iter().map(term_classes).collect();
    if sets.iter().all(|s| *s == sets[0]) {
        return Ok(if sets[0].is_empty() { vec!["none"] } else { sets[0].clone() });
    }
    let plain = |s: &Vec<&'static str>| -> Vec<&'static str> { s.iter().copied().filter(|c| !TOOLS.contains(c)).collect() };
    let base: Vec<&'static str> = plain(&sets[0]);
    if sets.iter().all(|s| plain(s) == base && s.iter().any(|c| TOOLS.contains(c))) {
        let mut all: Vec<&'static str> = sets.into_iter().flatten().collect();
        all.sort();
        all.dedup();
        return Ok(all);
    }
    let shown: Vec<String> = sets.iter().map(|s| if s.is_empty() { "nothing".to_string() } else { s.join("+") }).collect::<std::collections::BTreeSet<String>>().into_iter().collect();
    Err(E::Msg(format!("its alternatives need different things ({}), and a new spot can only be checked when they all need the same, apart from which tool reaches it", shown.join(" or "))))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Movable,
    Stay,
    Gimmick,
    Trick,
    Mixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassRow {
    pub name: String,
    pub hash: u64,
    pub region: String,
    pub status: Status,
    pub needs: Option<Vec<String>>,
    pub strict: Option<Vec<String>>,
    pub trickless: Option<Vec<String>>,
    pub tricks: Vec<String>,
    pub gimmick: Option<String>,
    pub sub_area: bool,
    pub note: String,
}

fn req_str<'a>(v: &'a Json, k: &'static str) -> Res<&'a str> {
    v.get(k).and_then(Json::as_str).ok_or_else(|| E::Msg(format!("gold skulltula classes: missing text field {k}")))
}

fn opt_strs(v: &Json, k: &'static str) -> Res<Option<Vec<String>>> {
    match v.get(k) {
        Some(Json::Null) => Ok(None),
        Some(Json::Arr(xs)) => {
            let mut out: Vec<String> = Vec::new();
            for x in xs {
                let s: &str = x.as_str().ok_or_else(|| E::Msg(format!("gold skulltula classes: {k} element must be text")))?;
                out.push(s.to_string());
            }
            Ok(Some(out))
        }
        _ => Err(E::Msg(format!("gold skulltula classes: {k} must be an array or null"))),
    }
}

fn status_of(s: &str) -> Res<Status> {
    match s {
        "movable" => Ok(Status::Movable),
        "stay" => Ok(Status::Stay),
        "gimmick" => Ok(Status::Gimmick),
        "trick" => Ok(Status::Trick),
        "mixed" => Ok(Status::Mixed),
        _ => Err(E::Msg(format!("gold skulltula classes: unknown status {s}"))),
    }
}

pub fn parse_table(t: &str) -> Res<Vec<ClassRow>> {
    let j: Json = json::parse(t)?;
    if j.get("format").and_then(Json::as_i64) != Some(1) {
        return Err(E::Format("gold skulltula classes: unsupported format"));
    }
    let arr: &[Json] = j.get("entries").and_then(Json::as_arr).ok_or(E::Format("gold skulltula classes: no entries list"))?;
    let mut out: Vec<ClassRow> = Vec::new();
    for v in arr {
        let name: String = req_str(v, "name")?.to_string();
        let h: &str = req_str(v, "hash")?;
        let hash: u64 = h.parse().map_err(|_| E::Msg(format!("gold skulltula classes: {name} has invalid hash {h}")))?;
        let region: String = req_str(v, "region")?.to_string();
        let status: Status = status_of(req_str(v, "status")?)?;
        let needs: Option<Vec<String>> = opt_strs(v, "needs")?;
        let strict: Option<Vec<String>> = opt_strs(v, "strict")?;
        let trickless: Option<Vec<String>> = opt_strs(v, "trickless")?;
        let tricks: Vec<String> = opt_strs(v, "tricks")?.ok_or(E::Format("gold skulltula classes: tricks must be an array"))?;
        let gimmick: Option<String> = match v.get("gimmick") {
            Some(Json::Null) => None,
            Some(Json::Str(s)) => Some(s.clone()),
            _ => return Err(E::Format("gold skulltula classes: gimmick must be text or null")),
        };
        let sub_area: bool = v.get("sub_area").and_then(Json::as_bool).ok_or(E::Format("gold skulltula classes: sub_area must be a bool"))?;
        let note: String = req_str(v, "note")?.to_string();
        out.push(ClassRow { name, hash, region, status, needs, strict, trickless, tricks, gimmick, sub_area, note });
    }
    Ok(out)
}

pub fn table() -> Res<Vec<ClassRow>> {
    parse_table(CLASSES_DATA)
}

pub fn row(name: &str) -> Res<Option<ClassRow>> {
    Ok(table()?.into_iter().find(|r| r.name == name))
}

pub fn check_mode(name: &str, needs: &[String], strict: bool) -> Res<()> {
    let rows: Vec<ClassRow> = table()?;
    let r: &ClassRow = rows.iter().find(|x| x.name == name).ok_or_else(|| E::Msg(format!("gold skulltula positions: {name} is not one of the 100 Gold Skulltula locations")))?;
    let want_opt: Option<&Vec<String>> = if strict { r.strict.as_ref() } else { r.needs.as_ref() };
    let want: Vec<&str> = match want_opt {
        Some(xs) => xs.iter().map(String::as_str).collect(),
        None => {
            let mode: &str = if strict { "strict skulltula rules" } else { "the logic" };
            let detail: String = match rule_of(name) {
                Some(rule) => format!(" (rule \"{rule}\")"),
                None => String::new(),
            };
            return Err(E::Msg(format!("gold skulltula positions: {name} can't be moved under {mode}: {}{detail}", r.note)));
        }
    };
    let mut got: Vec<&str> = needs.iter().map(|n| n.as_str()).collect();
    got.sort();
    got.dedup();
    let mut expected: Vec<&str> = want;
    expected.sort();
    expected.dedup();
    if got != expected {
        return Err(E::Msg(format!("gold skulltula positions: {name} lists needs {got:?}, but the 100-class table asks for {expected:?}")));
    }
    Ok(())
}

pub fn check(name: &str, needs: &[String]) -> Res<()> {
    check_mode(name, needs, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gs_move;
    use std::collections::BTreeSet as BS;

    #[test]
    fn a_rule_is_found_and_read_into_classes() {
        let r: String = rule_of("Dodongos Cavern GS Alcove Above Stairs").unwrap();
        assert_eq!(r, "can_blast_or_smash");
        assert_eq!(classes_of(&r).unwrap(), vec!["bombable"]);
        let back: String = rule_of("Dodongos Cavern GS Back Room").unwrap();
        assert_eq!(back, "can_blast_or_smash");
        assert_eq!(region_of("Dodongos Cavern GS Back Room").as_deref(), Some("Dodongos Cavern Mouth"));
        let kf: String = rule_of("KF GS Know It All House").unwrap();
        assert_eq!(classes_of(&kf).unwrap(), vec!["night"]);
        assert_eq!(classes_of("True").unwrap(), vec!["none"]);
        assert_eq!(classes_of("can_use(Hookshot) or can_use(Boomerang)").unwrap(), vec!["boomerang", "hookshot"]);
        assert_eq!(classes_of("is_child and (Sticks or Kokiri_Sword) and can_get_night_gs").unwrap(), vec!["night"]);
        assert!(classes_of("is_adult and (Megaton_Hammer or logic_trail_gs_upper)").unwrap_err().to_string().contains("trick"));
        assert!(classes_of("is_adult or can_use(Boomerang)").unwrap_err().to_string().contains("different"));
        assert!(classes_of("False").is_err());
        assert!(classes_of("(Bombs").is_err());
        assert_eq!(classes_of("here(has_fire_source_with_torch) and here(can_use(Hookshot) or can_use(Boomerang))").unwrap(), vec!["boomerang", "fire", "hookshot"]);
        assert_eq!(classes_of("at('Somewhere', can_use(Hookshot))").unwrap(), vec!["hookshot"]);
        assert_eq!(classes_of("Hookshot and (deadly_bonks != 'ohko' or Fairy)").unwrap(), vec!["hookshot"]);
        assert_eq!(classes_of("(Silver_Rupee_X, 5) and Boomerang").unwrap(), vec!["boomerang", "keys"]);
        assert_eq!(classes_of("Hookshot and can_use(Lens_of_Truth) and can_get_night_gs").unwrap(), vec!["hookshot", "lens", "night"]);
        assert_eq!(region_of("Dodongos Cavern GS Alcove Above Stairs").as_deref(), Some("Dodongos Cavern Far Bridge"));
        assert!(rule_of("No Such GS").is_none());
        assert!(rule_of("").is_none());
    }

    #[test]
    fn a_rule_whose_alternatives_need_different_things_is_refused() {
        let r: String = rule_of("Dodongos Cavern GS Side Room Near Lower Lizalfos").unwrap();
        let e: String = check("Dodongos Cavern GS Side Room Near Lower Lizalfos", &["none".to_string()]).unwrap_err().to_string();
        assert!(e.contains("can't be moved"), "{e} <- {r}");
        assert!(check("Dodongos Cavern GS Side Room Near Lower Lizalfos", &["bombable".to_string(), "boomerang".to_string(), "ranged".to_string()]).is_err());
    }

    #[test]
    fn needs_must_match_the_rule() {
        assert!(check("Dodongos Cavern GS Back Room", &["bombable".to_string()]).is_ok());
        assert!(check("Dodongos Cavern GS Alcove Above Stairs", &["bombable".to_string()]).is_ok());
        let e: String = check("Dodongos Cavern GS Alcove Above Stairs", &["hookshot".to_string(), "boomerang".to_string()]).unwrap_err().to_string();
        assert!(e.contains("["), "{e}");
        assert!(check("No Such GS", &["none".to_string()]).is_err());
    }

    #[test]
    fn the_100_class_needs_table_covers_every_skulltula_and_strict_rule() {
        let rows: Vec<ClassRow> = table().unwrap();
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut expected_names: BS<String> = d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND).map(|l| l.name.clone()).collect();
        if let Some(sn) = crate::slice::skull_names::shared() {
            for s in &sn.spots {
                expected_names.insert(s.name.clone());
            }
        }
        assert_eq!(expected_names.len(), 100);
        let row_names: BS<String> = rows.iter().map(|r| r.name.clone()).collect();
        assert_eq!(row_names.len(), 100);
        assert_eq!(row_names, expected_names);
        let crate_actors: [&str; 2] = ["GC GS Boulder Maze", "LH GS Lab Crate"];
        let strict_map: std::collections::BTreeMap<&str, &str> = crate::slice::skull_names::shared().map(|s| s.rules.iter().map(|r| (r.name.as_str(), r.rule.as_str())).collect()).unwrap_or_default();
        for r in &rows {
            assert!(crate::slice::skull_names::hashes(&d, &r.name).contains(&r.hash), "{}: hash {} mismatches skull_names", r.name, r.hash);
            assert_eq!(region_of(&r.name).as_deref(), Some(r.region.as_str()), "{}", r.name);
            let rule: String = rule_of(&r.name).unwrap();
            let parsed: Result<Vec<&str>, _> = classes_of(&rule);
            if crate_actors.contains(&r.name.as_str()) {
                let mut want: Vec<String> = parsed.unwrap().into_iter().map(str::to_string).collect();
                want.push("crate".to_string());
                want.sort();
                want.dedup();
                assert_eq!(r.status, Status::Gimmick, "{}", r.name);
                assert_eq!(r.needs.as_ref(), Some(&want), "{}", r.name);
                assert_eq!(r.strict.as_ref(), Some(&want), "{}", r.name);
                assert!(check(&r.name, &["bombable".to_string()]).is_err() || r.name != "GC GS Boulder Maze");
            } else {
                match parsed {
                    Ok(cs) => {
                        let want: Vec<String> = cs.into_iter().map(str::to_string).collect();
                        assert!(matches!(r.status, Status::Movable | Status::Stay | Status::Gimmick), "{}: {:?}", r.name, r.status);
                        assert_eq!(r.needs.as_ref(), Some(&want), "{}", r.name);
                        assert!(r.needs.as_ref().unwrap().iter().all(|c| gs_move::CLASSES.contains(&c.as_str())), "{}", r.name);
                    }
                    Err(_) => {
                        assert!(matches!(r.status, Status::Trick | Status::Mixed), "{}", r.name);
                        assert!(r.needs.is_none(), "{}", r.name);
                        assert!(r.trickless.is_some(), "{}", r.name);
                    }
                }
                if let Some(sr) = strict_map.get(r.name.as_str()) {
                    match classes_of(sr) {
                        Ok(cs) => {
                            let want: Vec<String> = cs.into_iter().map(str::to_string).collect();
                            assert_eq!(r.strict.as_ref(), Some(&want), "{} strict", r.name);
                        }
                        Err(_) => assert!(r.strict.is_none(), "{} strict", r.name),
                    }
                } else {
                    assert_eq!(r.strict, r.needs, "{}", r.name);
                }
            }
        }
        assert!(check_mode("ZR GS Near Raised Grottos", &["hookshot".to_string(), "night".to_string()], false).is_ok());
        assert!(check_mode("ZR GS Near Raised Grottos", &["hookshot".to_string(), "night".to_string()], true).is_err());
        assert!(check_mode("ZR GS Near Raised Grottos", &["bean".to_string(), "hookshot".to_string(), "night".to_string()], true).is_ok());
        assert!(check_mode("Shadow Temple GS Falling Spikes Room", &["hookshot".to_string()], false).is_ok());
        assert!(check_mode("Shadow Temple GS Falling Spikes Room", &["hookshot".to_string()], true).is_err());
        assert!(check_mode("Shadow Temple GS Falling Spikes Room", &["longshot".to_string()], true).is_ok());
        assert!(check_mode("Deku Tree GS Basement Gate", &["none".to_string()], true).is_err());
    }

    #[test]
    fn every_gold_skulltula_rule_maps_to_known_classes() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut names: BS<String> = d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND).map(|l| l.name.clone()).collect();
        if let Some(sn) = crate::slice::skull_names::shared() {
            for s in &sn.spots {
                names.insert(s.name.clone());
            }
        }
        let mut ok: usize = 0;
        for name in &names {
            let r: String = rule_of(name).unwrap();
            match classes_of(&r) {
                Ok(c) => {
                    assert!(c.iter().all(|x| gs_move::CLASSES.contains(x)), "{name}: {c:?}");
                    ok += 1;
                }
                Err(e) => println!("{name}: refused: {e} <- {r}"),
            }
        }
        assert_eq!(names.len(), 100);
        assert!(ok >= 70, "{ok}");
    }

    #[test]
    fn every_shipped_pool_spot_rule_in_the_world_files_reads_into_classes() {
        let p: gs_move::Pool = gs_move::table().unwrap();
        assert!(!p.pool.is_empty());
        let files: Vec<crate::logic_json::Json> = gs_move::world_logic().unwrap();
        gs_move::check_orphans(&files, &p).unwrap();
        let rules: gs_move::Rules = gs_move::rules_in(&files, &p).unwrap();
        assert_eq!(rules.len(), p.pool.len());
        for c in &p.pool {
            let r: &gs_move::Ruled = &rules[&c.id];
            assert_eq!(classes_of(&r.rule).unwrap(), r.classes, "{}: {}", c.id, r.rule);
            assert!(r.classes.iter().all(|x| gs_move::CLASSES.contains(x)), "{}: {:?}", c.id, r.classes);
        }
        assert_eq!(rules["dc-back-room-boulder"].classes, vec!["bombable"]);
        assert_eq!(rules["kf-know-it-all-house-ground"].classes, vec!["night"]);
    }

    #[test]
    fn an_and_of_ors_reads_as_one_need_plus_either_tool() {
        let r: &str = "(can_use(Boomerang) or can_use(Hookshot)) and can_get_night_gs";
        assert_eq!(classes_of(r).unwrap(), vec!["boomerang", "hookshot", "night"]);
        assert_eq!(classes_of("is_child and (can_use(Boomerang) or can_use(Hookshot)) and can_get_night_gs").unwrap(), vec!["boomerang", "hookshot", "night"]);
        assert_eq!(classes_of("(can_use(Boomerang) or can_use(Hookshot) or can_use_projectile) and can_blast_or_smash").unwrap(), vec!["bombable", "boomerang", "hookshot", "ranged"]);
        assert!(classes_of("(can_use(Boomerang) or can_blast_or_smash) and can_get_night_gs").unwrap_err().to_string().contains("different"));
    }

    #[test]
    fn every_way_must_name_the_word() {
        assert!(every_way_has("is_child and can_get_night_gs", "is_child").unwrap());
        assert!(every_way_has("is_child and (can_use(Boomerang) or can_use(Hookshot))", "is_child").unwrap());
        assert!(every_way_has("(is_child and Bombs) or (is_child and Hookshot)", "is_child").unwrap());
        assert!(!every_way_has("(is_child and Bombs) or Hookshot", "is_child").unwrap());
        assert!(!every_way_has("can_get_night_gs", "is_child").unwrap());
        assert!(!every_way_has("not is_child", "is_child").unwrap());
        assert!(!every_way_has("False", "is_child").unwrap());
        assert!(every_way_has("(Bombs", "is_child").is_err());
    }

    #[test]
    fn every_need_rule_reads_back_as_its_own_class() {
        for (need, rule) in gs_move::NEED_RULES {
            assert_eq!(classes_of(rule).unwrap(), vec![need], "{need}: {rule}");
            assert_eq!(classes_of(&format!("is_child and {rule}")).unwrap(), vec![need], "{need}: the age does not count");
        }
        let covered: usize = gs_move::NEED_RULES.len() + 2;
        assert_eq!(covered, gs_move::CLASSES.len(), "every class but none and keys has a rule");
        assert!(gs_move::need_rule(gs_move::KEYS).is_none() && gs_move::need_rule("none").is_none());
    }

    #[test]
    fn heights_of_the_games_own_gold_skulltulas_by_logic_class() {
        let Some(p) = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let found: Vec<gs_move::Found> = gs_move::scan(&mut rf).unwrap();
        let mut grounds: std::collections::BTreeMap<String, Option<crate::difficulty::ground::Ground>> = std::collections::BTreeMap::new();
        let mut seen: usize = 0;
        for row in table().unwrap() {
            let c: String = row.needs.as_ref().map_or_else(|| "refused".to_string(), |xs| xs.join("+"));
            for h in crate::slice::skull_names::hashes(&d, &row.name) {
                for f in found.iter().filter(|f| f.hash == h) {
                    let m: String = crate::difficulty::horde::map_of(&f.file).unwrap();
                    if !grounds.contains_key(&m) {
                        let g: Option<crate::difficulty::ground::Ground> = crate::difficulty::ground::load(&mut rf, &m).unwrap();
                        grounds.insert(m.clone(), g);
                    }
                    let Some(g) = grounds.get(&m).and_then(|g| g.as_ref()) else {
                        continue;
                    };
                    let show = |v: Option<f32>| v.map_or("-".to_string(), |v: f32| format!("{v:.1}"));
                    let _ = (c.as_str(), show(crate::difficulty::gs_reach::lowest(g, f.at, crate::difficulty::gs_reach::NEAR)), show(crate::difficulty::gs_reach::lowest(g, f.at, crate::difficulty::gs_reach::AROUND)), m);
                    seen += 1;
                }
            }
        }
        assert!(seen >= 100, "{seen}");
    }
}
