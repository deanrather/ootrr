use crate::enemy_rando::swap_plando as ep;
use crate::error::{Error as E, Res};
use crate::hints::plando as hp;
use crate::logic_items::ItemId;
use crate::world::{LocId, World};

pub const MAX_ENTRIES: usize = 200;
pub const SUGGEST: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub location: String,
    pub item: String,
}

pub fn parse(s: &str) -> Res<Entry> {
    let (l, i): (&str, &str) = s
        .split_once('=')
        .ok_or_else(|| E::Msg(format!("plando entry {s:?} must look like Location=Item")))?;
    let (l, i): (&str, &str) = (l.trim(), i.trim());
    if l.is_empty() || i.is_empty() {
        return Err(E::Msg(format!("plando entry {s:?} needs both a location and an item")));
    }
    Ok(Entry { location: l.to_string(), item: i.to_string() })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct File {
    pub items: Vec<Entry>,
    pub enemies: Vec<ep::Entry>,
    pub hints: Vec<hp::Entry>,
}

pub fn read_all(t: &str) -> Res<File> {
    let mut f: File = File::default();
    let mut section: &str = ep::ITEMS;
    for line in t.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(s) = [ep::ITEMS, ep::SECTION, hp::SECTION].into_iter().find(|s| line.eq_ignore_ascii_case(s)) {
            section = s;
        } else if section == ep::SECTION {
            f.enemies.push(ep::parse(line)?);
        } else if section == hp::SECTION {
            f.hints.push(hp::parse(line)?);
        } else {
            f.items.push(parse(line)?);
        }
    }
    Ok(f)
}

pub fn read_file(t: &str) -> Res<(Vec<Entry>, Vec<ep::Entry>)> {
    let f: File = read_all(t)?;
    Ok((f.items, f.enemies))
}

pub(crate) fn close(names: &mut dyn Iterator<Item = &str>, want: &str) -> Vec<String> {
    let w: String = want.to_lowercase();
    names.filter(|n| n.to_lowercase().contains(&w) || w.contains(&n.to_lowercase())).take(SUGGEST).map(|n| n.to_string()).collect()
}

pub(crate) fn missing(kind: &str, want: &str, hits: Vec<String>) -> E {
    if hits.is_empty() {
        E::Msg(format!("plando: no {kind} is named {want:?}"))
    } else {
        E::Msg(format!("plando: no {kind} is named {want:?}, did you mean {}?", hits.join(" or ")))
    }
}

pub fn loc_of(w: &World, name: &str) -> Res<LocId> {
    if let Some(l) = w.loc(name) {
        return Ok(l);
    }
    let low: String = name.to_lowercase();
    if let Some(l) = w.real.iter().copied().find(|l| w.locs[*l].name.to_lowercase() == low) {
        return Ok(l);
    }
    let hits: Vec<String> = close(&mut w.real.iter().map(|l| w.locs[*l].name.as_str()), name);
    Err(missing("location", name, hits))
}

pub fn item_of(w: &World, name: &str) -> Res<ItemId> {
    let name: &str = crate::spoiler::unshown(name);
    if let Some(i) = w.item(name) {
        return Ok(i);
    }
    let low: String = name.to_lowercase();
    if let Some(i) = (0..w.items.names.len()).find(|i| w.items.names[*i].to_lowercase() == low) {
        return Ok(i);
    }
    let hits: Vec<String> = close(&mut w.items.names.iter().map(|n| n.as_str()), name);
    Err(missing("item", name, hits))
}

pub fn resolve(w: &World, entries: &[Entry]) -> Res<Vec<(LocId, ItemId)>> {
    if entries.len() > MAX_ENTRIES {
        return Err(E::Msg(format!("plando: at most {MAX_ENTRIES} entries are allowed")));
    }
    let mut out: Vec<(LocId, ItemId)> = Vec::with_capacity(entries.len());
    for e in entries {
        let l: LocId = loc_of(w, &e.location)?;
        let i: ItemId = item_of(w, &e.item)?;
        if out.iter().any(|(x, _)| *x == l) {
            return Err(E::Msg(format!("plando: {} is given more than once", w.locs[l].name)));
        }
        out.push((l, i));
    }
    out.sort_by_key(|(l, _)| *l);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_split_on_the_equals_sign_and_trim() {
        let e: Entry = parse(" KF Midos Top Left Chest = Slingshot ").unwrap();
        assert_eq!(e, Entry { location: "KF Midos Top Left Chest".to_string(), item: "Slingshot".to_string() });
        for bad in ["nothing", "=Slingshot", "Place=", " = "] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_plando_file_reads_items_enemies_and_hints_and_its_hints_win_over_a_preset() {
        let t: &str = "GV Cow=Iron Boots\n[enemies]\n0cd202c9be7130c3=Enemy_Keese\n[HINTS]\n# stones\nToT Gossip Stone (Left)=joke\nLW Gossip Stone=text:a=b\n[items]\nKF Midos Top Left Chest=Slingshot\n";
        let f: File = read_all(t).unwrap();
        assert_eq!((f.items.len(), f.enemies.len(), f.hints.len()), (2, 1, 2));
        assert_eq!(read_file(t).unwrap(), (f.items.clone(), f.enemies.clone()));
        let j: crate::json::Json = crate::json::parse(r#"{"GOSSIP_HYRULE_MARKET_01":"woth","GOSSIP_HYRULE_MARKET_02":"woth"}"#).unwrap();
        let got: std::collections::BTreeMap<String, String> = hp::merge(&hp::parse_json_map(&j).unwrap(), &hp::resolve_map(&f.hints).unwrap());
        assert_eq!(got.values().map(String::as_str).collect::<Vec<&str>>(), ["joke", "woth", "text:a=b"]);
        assert!(read_all("[hints]\nGV Cow=Iron Boots\n").is_err());
    }

    #[test]
    fn a_plando_file_reads_item_lines_and_enemy_lines_after_the_enemies_heading() {
        let t: &str = "# items\nKF Midos Top Left Chest=Slingshot\n\n[enemies]\nBottomOfTheWell:174b4ee636f68a3b=Wallmaster @ 1, 2, 3, 90\n0cd202c9be7130c3=Enemy_Keese\n[items]\nGV Cow=Iron Boots\n";
        let (items, foes): (Vec<Entry>, Vec<ep::Entry>) = read_file(t).unwrap();
        assert_eq!(items.iter().map(|e| e.location.as_str()).collect::<Vec<&str>>(), vec!["KF Midos Top Left Chest", "GV Cow"]);
        assert_eq!(foes.len(), 2);
        assert_eq!((foes[0].map(), foes[0].hash, foes[0].yaw), ("BottomOfTheWell", 0x174b_4ee6_36f6_8a3b, Some(90.0)));
        assert_eq!(foes[1].kind, "Enemy_Keese");
        let none: (Vec<Entry>, Vec<ep::Entry>) = read_file("KF Midos Top Left Chest=Slingshot\n").unwrap();
        assert!(none.1.is_empty());
        let e: String = read_file("[enemies]\nKF Midos Top Left Chest=Slingshot\n").unwrap_err().to_string();
        assert!(e.contains("must look like"), "{e}");
    }
}
