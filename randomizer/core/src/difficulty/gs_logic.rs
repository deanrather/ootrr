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

fn words(rule: &str) -> Vec<&str> {
    rule.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect()
}

pub fn classes_of(rule: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for w in words(rule) {
        if w.starts_with("logic_") {
            continue;
        }
        let hit: Option<&'static str> = WORDS.iter().chain(EXTRA.iter()).find(|(k, _)| w == *k || (k.ends_with('_') && w.starts_with(k))).map(|(_, c)| *c);
        if let Some(c) = hit {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    if out.is_empty() {
        out.push("none");
    }
    out.sort();
    out
}

pub fn check(name: &str, needs: &[String]) -> Res<()> {
    let rule: String = rule_of(name).ok_or_else(|| E::Msg(format!("gold skulltula positions: {name} is not a location in the logic, so what its old spot needs can't be checked")))?;
    let want: Vec<&str> = classes_of(&rule);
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
        assert_eq!(classes_of(&r), vec!["bombable"]);
        let kf: String = rule_of("KF GS Know It All House").unwrap();
        assert_eq!(classes_of(&kf), vec!["night"]);
        assert_eq!(classes_of("True"), vec!["none"]);
        assert_eq!(classes_of("can_use(Hookshot) or can_use(Boomerang)"), vec!["boomerang", "hookshot"]);
        assert_eq!(classes_of("is_adult and (Megaton_Hammer or logic_trail_gs_upper)"), vec!["hammer"]);
        assert!(rule_of("No Such GS").is_none());
        assert!(rule_of("").is_none());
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
        for t in world_files::all() {
            for (i, _) in t.match_indices(" GS ") {
                let start: usize = t[..i].rfind('"').unwrap();
                let end: usize = i + t[i..].find('"').unwrap();
                let name: &str = &t[start + 1..end];
                if !t[end..].starts_with("\":") {
                    continue;
                }
                let r: String = rule_of(name).unwrap();
                let c: Vec<&str> = classes_of(&r);
                assert!(c.iter().all(|x| gs_move::CLASSES.contains(x)), "{name}: {c:?}");
                println!("{name}: {c:?} <- {r}");
                n += 1;
            }
        }
        assert!(n >= 100, "{n}");
    }

    #[test]
    fn every_shipped_entry_matches_its_rule() {
        for e in gs_move::table().unwrap().entries {
            assert!(check(&e.name, &e.needs).is_ok(), "{}", check(&e.name, &e.needs).unwrap_err());
        }
    }
}
