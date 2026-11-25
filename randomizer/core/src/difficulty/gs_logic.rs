use crate::error::{Error as E, Res};
use crate::slice::world_files;

pub const WORDS: [(&str, &str); 22] = [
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
    ("can_plant_bean", "bean"),
    ("spirit_keys", "keys"),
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

pub fn classes_of(rule: &str) -> Res<Vec<&'static str>> {
    let mut p: Parser = Parser { t: tokens(rule)?, i: 0 };
    let terms: Vec<Term> = p.or()?;
    if p.i != p.t.len() {
        return Err(E::Msg(format!("logic rule: could not read all of {rule}")));
    }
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

pub fn check(name: &str, needs: &[String]) -> Res<()> {
    let rule: String = rule_of(name).ok_or_else(|| E::Msg(format!("gold skulltula positions: {name} is not a location in the logic, so what its old spot needs can't be checked")))?;
    let want: Vec<&str> = classes_of(&rule).map_err(|e| E::Msg(format!("gold skulltula positions: {name} can't be moved yet: {e} (rule \"{rule}\")")))?;
    let mut got: Vec<&str> = needs.iter().map(|n| n.as_str()).collect();
    got.sort();
    got.dedup();
    if got != want {
        return Err(E::Msg(format!("gold skulltula positions: {name} lists needs {got:?}, but its rule in the logic (\"{rule}\") asks for {want:?}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gs_move;

    #[test]
    fn a_rule_is_found_and_read_into_classes() {
        let r: String = rule_of("Dodongos Cavern GS Alcove Above Stairs").unwrap();
        assert_eq!(r, "can_blast_or_smash");
        assert_eq!(classes_of(&r).unwrap(), vec!["bombable"]);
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
        assert_eq!(region_of("Dodongos Cavern GS Alcove Above Stairs").as_deref(), Some("Dodongos Cavern Far Bridge"));
        assert!(rule_of("No Such GS").is_none());
        assert!(rule_of("").is_none());
    }

    #[test]
    fn a_rule_whose_alternatives_need_different_things_is_refused() {
        let r: String = rule_of("Dodongos Cavern GS Side Room Near Lower Lizalfos").unwrap();
        let e: String = check("Dodongos Cavern GS Side Room Near Lower Lizalfos", &["none".to_string()]).unwrap_err().to_string();
        assert!(e.contains("can't be moved yet"), "{e} <- {r}");
        assert!(check("Dodongos Cavern GS Side Room Near Lower Lizalfos", &["bombable".to_string(), "boomerang".to_string(), "ranged".to_string()]).is_err());
    }

    #[test]
    fn needs_must_match_the_rule() {
        assert!(check("Dodongos Cavern GS Alcove Above Stairs", &["bombable".to_string()]).is_ok());
        let e: String = check("Dodongos Cavern GS Alcove Above Stairs", &["hookshot".to_string(), "boomerang".to_string()]).unwrap_err().to_string();
        assert!(e.contains("can_blast_or_smash"), "{e}");
        assert!(check("No Such GS", &["none".to_string()]).is_err());
    }

    #[test]
    fn every_gold_skulltula_rule_maps_to_known_classes() {
        let mut n: usize = 0;
        let mut ok: usize = 0;
        for t in world_files::all() {
            for (i, _) in t.match_indices(" GS ") {
                let start: usize = t[..i].rfind('"').unwrap();
                let end: usize = i + t[i..].find('"').unwrap();
                let name: &str = &t[start + 1..end];
                if !t[end..].starts_with("\":") {
                    continue;
                }
                let r: String = rule_of(name).unwrap();
                match classes_of(&r) {
                    Ok(c) => {
                        assert!(c.iter().all(|x| gs_move::CLASSES.contains(x)), "{name}: {c:?}");
                        println!("{name}: {c:?} <- {r}");
                        ok += 1;
                    }
                    Err(e) => println!("{name}: refused: {e} <- {r}"),
                }
                n += 1;
            }
        }
        println!("{ok} of {n} rules can be checked");
        assert!(n >= 100, "{n}");
        assert!(ok >= 50, "{ok}");
    }

    #[test]
    fn every_shipped_entry_matches_its_rule() {
        for e in gs_move::table().unwrap().entries {
            assert!(check(&e.name, &e.needs).is_ok(), "{}", check(&e.name, &e.needs).unwrap_err());
        }
    }

    #[test]
    fn heights_of_the_games_own_gold_skulltulas_by_logic_class() {
        let Some(p) = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let found: Vec<gs_move::Found> = gs_move::scan(&mut rf).unwrap();
        let mut grounds: std::collections::BTreeMap<String, Option<crate::difficulty::ground::Ground>> = std::collections::BTreeMap::new();
        let mut rows: Vec<(String, String, String, String)> = Vec::new();
        let mut seen: usize = 0;
        for l in d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND) {
            let Some(rule) = rule_of(&l.name) else {
                continue;
            };
            let c: String = classes_of(&rule).map_or("refused".to_string(), |c| c.join("+"));
            for h in crate::slice::skull_names::hashes(&d, &l.name) {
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
                    rows.push((c.clone(), show(crate::difficulty::gs_reach::lowest(g, f.at, crate::difficulty::gs_reach::NEAR)), show(crate::difficulty::gs_reach::lowest(g, f.at, crate::difficulty::gs_reach::AROUND)), format!("{} ({m})", l.name)));
                    seen += 1;
                }
            }
        }
        rows.sort();
        eprintln!("class | height above the lowest floor within 1.5 m | within 3 m | Gold Skulltula");
        for r in &rows {
            eprintln!("{} | {} | {} | {}", r.0, r.1, r.2, r.3);
        }
        assert!(seen >= 100, "{seen}");
    }
}
