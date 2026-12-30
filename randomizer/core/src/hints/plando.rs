use std::collections::BTreeMap as BM;

use super::{area, markup, WIDTH};
use crate::error::{Error as E, Res};
use crate::json::Json;
use crate::slice::plando::{close, missing};

pub const SECTION: &str = "[hints]";
pub const FLAG: &str = "--plando-hint";
pub const MAX: usize = super::STONES;
pub const FORMS: &str = "woth, foolish, item, junk, joke, woth:<Area>, foolish:<Area>, item:<Item>, text:<message>, or \"<message>\"";

pub const STONES: [(&str, &str); super::STONES] = [
    ("GOSSIP_DEATH_MOUNTAIN_CRATER_01", "DMC Gossip Stone"),
    ("GOSSIP_DEATH_MOUNTAIN_CRATER_02", "DMC Upper Grotto Gossip Stone"),
    ("GOSSIP_DEATH_MOUNTAIN_TRAIL_01", "Kak Redead Grotto"),
    ("GOSSIP_DEATH_MOUNTAIN_TRAIL_02", "DMT Gossip Stone"),
    ("GOSSIP_DESERT_COLOSSUS_01", "Colossus Gossip Stone"),
    ("GOSSIP_DODONGO_CAVERN_01", "Dodongos Cavern Gossip Stone"),
    ("GOSSIP_GERUDO_VALLEY_01", "GV Gossip Stone"),
    ("GOSSIP_GORON_CITY_01", "GC Medigoron Gossip Stone"),
    ("GOSSIP_GORON_CITY_02", "GC Maze Gossip Stone"),
    ("GOSSIP_GRAVEYARD_01", "Graveyard Gossip Stone"),
    ("GOSSIP_HYRULE_CASTLE_01", "HC Malon Gossip Stone"),
    ("GOSSIP_HYRULE_CASTLE_02", "HC Rock Wall Gossip Stone"),
    ("GOSSIP_HYRULE_CASTLE_03", "DMT Cow Grotto"),
    ("GOSSIP_HYRULE_FIELD_01", "HC Storms Grotto Gossip Stone"),
    ("GOSSIP_HYRULE_FIELD_02", "HF Grotto Near Zora River"),
    ("GOSSIP_HYRULE_FIELD_03", "HF Grotto South of LLR Tower"),
    ("GOSSIP_HYRULE_FIELD_04", "HF Cow Grotto Gossip Stone"),
    ("GOSSIP_HYRULE_MARKET_01", "ToT Gossip Stone (Left)"),
    ("GOSSIP_HYRULE_MARKET_02", "ToT Gossip Stone (Left-Center)"),
    ("GOSSIP_HYRULE_MARKET_03", "ToT Gossip Stone (Right-Center)"),
    ("GOSSIP_HYRULE_MARKET_04", "ToT Gossip Stone (Right)"),
    ("GOSSIP_KAKARIKO_VILLAGE_01", "Kak Open Grotto Gossip Stone"),
    ("GOSSIP_KOKIRI_FOREST_01", "KF Near LW Entrance Gossip Stone"),
    ("GOSSIP_KOKIRI_FOREST_02", "SFM Storms Grotto"),
    ("GOSSIP_KOKIRI_FOREST_03", "KF Deku Tree Gossip Stone Right"),
    ("GOSSIP_KOKIRI_FOREST_04", "KF Deku Tree Gossip Stone Left"),
    ("GOSSIP_LAKE_HYLIA_01", "LH Lab Gossip Stone"),
    ("GOSSIP_LAKE_HYLIA_02", "LH Gossip Stone (Southwest)"),
    ("GOSSIP_LAKE_HYLIA_03", "LH Gossip Stone (Southeast)"),
    ("GOSSIP_LOST_WOOD_01", "ZR Storms Grotto"),
    ("GOSSIP_LOST_WOOD_02", "LW Gossip Stone"),
    ("GOSSIP_SACRED_FOREST_MEADOW_01", "SFM Maze Gossip Stone (Upper)"),
    ("GOSSIP_SACRED_FOREST_MEADOW_02", "SFM Maze Gossip Stone (Lower)"),
    ("GOSSIP_SACRED_FOREST_MEADOW_03", "SFM Saria Gossip Stone"),
    ("GOSSIP_ZORA_DOMAIN_01", "ZD Gossip Stone"),
    ("GOSSIP_ZORA_FOUNTAIN_01", "ZF Jabu Gossip Stone"),
    ("GOSSIP_ZORA_FOUNTAIN_02", "ZF Fairy Gossip Stone"),
    ("GOSSIP_ZORA_RIVER_01", "ZR Near Grottos Gossip Stone"),
    ("GOSSIP_ZORA_RIVER_02", "ZR Open Grotto Gossip Stone"),
    ("GOSSIP_ZORA_RIVER_03", "ZR Near Domain Gossip Stone"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Woth,
    Foolish,
    Item,
    Junk,
    Joke,
    WothArea(String),
    FoolishArea(String),
    ItemName(String),
    Text(String),
}

impl Rule {
    pub fn canonical(&self) -> String {
        match self {
            Rule::Woth => "woth".to_string(),
            Rule::Foolish => "foolish".to_string(),
            Rule::Item => "item".to_string(),
            Rule::Junk => "junk".to_string(),
            Rule::Joke => "joke".to_string(),
            Rule::WothArea(a) => format!("woth:{a}"),
            Rule::FoolishArea(a) => format!("foolish:{a}"),
            Rule::ItemName(i) => format!("item:{i}"),
            Rule::Text(t) => format!("text:{t}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub stone: String,
    pub rule: String,
}

pub fn stone_label(name: &str) -> Res<&'static str> {
    let want: &str = name.trim();
    if let Some((l, _)) = STONES.iter().find(|(l, n)| l.eq_ignore_ascii_case(want) || n.eq_ignore_ascii_case(want)) {
        return Ok(l);
    }
    let hits: Vec<String> = close(&mut STONES.iter().map(|(_, n)| *n).chain(STONES.iter().map(|(l, _)| *l)), want);
    Err(missing("gossip stone", want, hits))
}

fn bad(stone: &str, m: &str) -> E {
    E::Msg(format!("hint plando: {stone}: {m}"))
}

fn custom(raw: &str, stone: &str) -> Res<Rule> {
    let t: &str = raw.trim();
    if t.is_empty() {
        return Err(bad(stone, "the text is empty"));
    }
    if t.split_whitespace().any(|w| w.len() > WIDTH) {
        return Err(bad(stone, &format!("a word of the text is longer than one line ({WIDTH} letters)")));
    }
    markup(t).map_err(|e| bad(stone, &e.to_string()))?;
    Ok(Rule::Text(t.to_string()))
}

fn area_named(raw: &str, stone: &str) -> Res<String> {
    let want: &str = raw.trim();
    if want.is_empty() {
        return Err(bad(stone, "the area is empty"));
    }
    if let Some(a) = area::of_text(want) {
        return Ok(a.to_string());
    }
    let hits: Vec<String> = close(&mut area::AREAS.iter().map(|(n, _)| *n), want);
    Err(bad(stone, &missing("area", want, hits).to_string()))
}

pub fn parse_rule(raw: &str, stone: &str) -> Res<Rule> {
    let r: &str = raw.trim();
    if r.is_empty() {
        return Err(bad(stone, &format!("the hint is empty, use {FORMS}")));
    }
    if r.chars().any(|c| c.is_control()) {
        return Err(bad(stone, "the hint has control characters"));
    }
    match r.to_ascii_lowercase().as_str() {
        "woth" | "hero" => return Ok(Rule::Woth),
        "foolish" | "barren" => return Ok(Rule::Foolish),
        "item" => return Ok(Rule::Item),
        "junk" => return Ok(Rule::Junk),
        "joke" => return Ok(Rule::Joke),
        _ => {}
    }
    if let Some(t) = r.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return custom(t, stone);
    }
    if let Some((k, v)) = r.split_once(':') {
        match k.trim().to_ascii_lowercase().as_str() {
            "text" => return custom(v, stone),
            "woth" | "hero" => return Ok(Rule::WothArea(area_named(v, stone)?)),
            "foolish" | "barren" => return Ok(Rule::FoolishArea(area_named(v, stone)?)),
            "item" if v.trim().is_empty() => return Err(bad(stone, "the item is empty")),
            "item" => return Ok(Rule::ItemName(crate::spoiler::unshown(v.trim()).to_string())),
            _ => {}
        }
    }
    Err(bad(stone, &format!("{r:?} is not a hint, use {FORMS}")))
}

pub fn parse(line: &str) -> Res<Entry> {
    let (s, r): (&str, &str) = line.split_once('=').ok_or_else(|| E::Msg(format!("hint plando entry {line:?} must look like Stone=Hint")))?;
    let (s, r): (&str, &str) = (s.trim(), r.trim());
    if s.is_empty() || r.is_empty() {
        return Err(E::Msg(format!("hint plando entry {line:?} needs both a gossip stone and a hint")));
    }
    stone_label(s)?;
    parse_rule(r, s)?;
    Ok(Entry { stone: s.to_string(), rule: r.to_string() })
}

pub fn resolve_map(entries: &[Entry]) -> Res<BM<String, String>> {
    let mut out: BM<String, String> = BM::new();
    for e in entries {
        let l: &str = stone_label(&e.stone)?;
        let r: Rule = parse_rule(&e.rule, &e.stone)?;
        if out.insert(l.to_string(), r.canonical()).is_some() {
            return Err(bad(&e.stone, "this gossip stone is given more than once"));
        }
    }
    Ok(out)
}

pub fn canonical_map(m: &BM<String, String>) -> Res<BM<String, String>> {
    let es: Vec<Entry> = m.iter().map(|(k, v)| Entry { stone: k.clone(), rule: v.clone() }).collect();
    resolve_map(&es)
}

pub fn check_map(m: &BM<String, String>) -> Res<()> {
    if m.len() > MAX {
        return Err(E::Msg(format!("hint plando: at most {MAX} gossip stones can be given a hint")));
    }
    for (k, v) in m {
        if stone_label(k)? != k {
            return Err(bad(k, "this is not the label of a gossip stone"));
        }
        parse_rule(v, k)?;
    }
    Ok(())
}

pub fn parse_json_map(j: &Json) -> Res<BM<String, String>> {
    let m: &[(String, Json)] = j.as_obj().ok_or_else(|| E::Msg("hints must be an object of gossip stones and their hints".to_string()))?;
    let mut es: Vec<Entry> = Vec::with_capacity(m.len());
    for (k, v) in m {
        let r: &str = v.as_str().ok_or_else(|| bad(k, "the hint must be a string"))?;
        es.push(Entry { stone: k.clone(), rule: r.to_string() });
    }
    resolve_map(&es)
}

pub fn to_json(m: &BM<String, String>) -> Json {
    Json::Obj(m.iter().map(|(k, v)| (k.clone(), Json::Str(v.clone()))).collect())
}

pub fn merge(base: &BM<String, String>, overrides: &BM<String, String>) -> BM<String, String> {
    base.iter().chain(overrides.iter()).map(|(k, v)| (k.clone(), v.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn entry(stone: &str, rule: &str) -> Entry {
        Entry { stone: stone.to_string(), rule: rule.to_string() }
    }

    #[test]
    fn every_stone_resolves_by_label_and_by_friendly_name() {
        for (l, n) in STONES {
            for t in [l.to_string(), l.to_lowercase(), n.to_string(), n.to_uppercase()] {
                assert_eq!(stone_label(&t).unwrap(), l, "{t}");
            }
        }
        let names: std::collections::BTreeSet<&str> = STONES.iter().map(|(_, n)| *n).collect();
        assert_eq!(names.len(), MAX);
        assert!(STONES.windows(2).all(|w| w[0].0 < w[1].0));
        for (n, side) in ["Left", "Left-Center", "Right-Center", "Right"].iter().enumerate() {
            assert_eq!(stone_label(&format!("ToT Gossip Stone ({side})")).unwrap(), format!("GOSSIP_HYRULE_MARKET_0{}", n + 1));
        }
    }

    #[test]
    fn an_unknown_stone_names_the_close_ones() {
        let e: String = stone_label("tot gossip stone").unwrap_err().to_string();
        assert!(e.contains("did you mean ToT Gossip Stone (Left) or"), "{e}");
        assert_eq!(e.matches("ToT Gossip").count(), 4, "{e}");
        let e: String = stone_label("Moon").unwrap_err().to_string();
        assert!(e.contains("\"Moon\"") && !e.contains("did you mean"), "{e}");
    }

    #[test]
    fn a_stone_given_twice_is_refused_under_either_name() {
        let e: String = resolve_map(&[entry("ToT Gossip Stone (Left)", "woth"), entry("gossip_hyrule_market_01", "joke")]).unwrap_err().to_string();
        assert!(e.contains("gossip_hyrule_market_01") && e.contains("more than once"), "{e}");
        let j: Json = json::parse(r#"{"LW Gossip Stone":"woth","GOSSIP_LOST_WOOD_02":"junk"}"#).unwrap();
        assert!(parse_json_map(&j).unwrap_err().to_string().contains("more than once"));
    }

    #[test]
    fn every_form_of_a_rule_parses_and_its_canonical_form_reads_back() {
        for (raw, want) in [
            (" WotH ", "woth"),
            ("hero", "woth"),
            ("Barren", "foolish"),
            ("foolish", "foolish"),
            ("ITEM", "item"),
            ("junk", "junk"),
            ("joke", "joke"),
            ("woth:Forest Temple", "woth:the Forest Temple"),
            ("Hero: the forest temple", "woth:the Forest Temple"),
            ("barren:kokiri forest", "foolish:Kokiri Forest"),
            ("item: Boomerang ", "item:Boomerang"),
            ("text: Look up: a=b ", "text:Look up: a=b"),
            ("\"Behind you.\"", "text:Behind you."),
        ] {
            let r: Rule = parse_rule(raw, "LW Gossip Stone").unwrap();
            assert_eq!(r.canonical(), want, "{raw}");
            assert_eq!(parse_rule(want, "LW Gossip Stone").unwrap(), r, "{raw}");
        }
    }

    #[test]
    fn a_bad_rule_is_refused_with_the_name_of_the_stone() {
        let long: String = format!("text:{}", "word ".repeat(120));
        let wide: String = format!("text:{}", "w".repeat(WIDTH + 1));
        for bad in ["", "way", "woth:", "woth:Termina", "item: ", "text:", "\"\"", "\"", "text:a {0.4} b", "\"a \\ b\"", "text:a\tb", &long, &wide] {
            let e: String = parse_rule(bad, "LW Gossip Stone").unwrap_err().to_string();
            assert!(e.contains("LW Gossip Stone"), "{bad}: {e}");
        }
        assert!(parse_rule("way", "x").unwrap_err().to_string().contains(FORMS));
        let e: String = parse_rule("woth:Temple", "x").unwrap_err().to_string();
        assert!(e.contains("did you mean the Temple of Time or the Forest Temple"), "{e}");
    }

    #[test]
    fn lines_split_on_the_first_equals_sign_and_overrides_win_per_stone() {
        assert_eq!(parse(" LW Gossip Stone = text:a=b ").unwrap(), entry("LW Gossip Stone", "text:a=b"));
        for bad in ["LW Gossip Stone", "=woth", "LW Gossip Stone=", "Nowhere=woth"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let base: BM<String, String> = resolve_map(&[entry("LW Gossip Stone", "woth"), entry("ZD Gossip Stone", "joke")]).unwrap();
        let over: BM<String, String> = resolve_map(&[entry("GOSSIP_LOST_WOOD_02", "junk")]).unwrap();
        let got: BM<String, String> = merge(&base, &over);
        assert_eq!(got.len(), 2);
        assert_eq!((got["GOSSIP_LOST_WOOD_02"].as_str(), got["GOSSIP_ZORA_DOMAIN_01"].as_str()), ("junk", "joke"));
    }

    #[test]
    fn json_hints_must_be_an_object_of_strings() {
        for bad in ["[]", r#"{"LW Gossip Stone":1}"#, r#"{"Nowhere":"woth"}"#, r#"{"LW Gossip Stone":"way"}"#] {
            assert!(parse_json_map(&json::parse(bad).unwrap()).is_err(), "{bad}");
        }
        assert!(parse_json_map(&json::parse("{}").unwrap()).unwrap().is_empty());
    }
}
