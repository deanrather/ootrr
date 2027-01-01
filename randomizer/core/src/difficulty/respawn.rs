use std::collections::{HashMap as HM, HashSet as HS};

pub mod gold;
pub mod killer;
pub mod logic;
pub mod stage;
#[cfg(test)]
mod whole;

use crate::byml::{Byml, Node};
use crate::enemy_rando::data as ed;
use crate::enemy_rando::plan::Pick;
use crate::error::{Error, Res};
use crate::placement::hash_of;
use crate::pots::{self, KEPT as RESET_KEPT, TABLE};

pub const SETTING: &str = "enemy_respawn";
pub const OLD_SETTING: &str = "enemies_respawn_sooner";
pub const NUM: u16 = 123;
pub const ALWAYS: &str = "always";
pub const SOMETIMES: &str = "sometimes";
pub const NEVER: &str = "never";
pub const ON_DEFEAT: &str = "on_defeat";
pub const DIR: &str = "System/CombinationDataTableData/";
pub const EXT: &str = "_game__death__DeathReasonProcedures.pp__CombinationDataTableData.bgyml";
pub const CELLS: &str = "CellList";
pub const CELL: &str = "LifeDepleted___Data";
pub const CELL_TYPE: &str = "game__death__DeathReasonProceduresCell";
pub const KEPT: &str = "IsSetRespawnFlagToFalse";
pub const SAVED: &str = "IsSetGmdRespawnFlagToFalse";

pub const SPARED: [&str; 14] = [
    "MiddleBoss",
    "DungeonBoss",
    "Skulltula_Gold",
    "DeadHand",
    "IronKnuckle",
    "Poe",
    "Scrub",
    "SkullKid",
    "Anubis",
    "PhantomGanon",
    "GhostPicture",
    "KotakeKoume",
    "Gohma",
    "Tentacle",
];

pub const ALWAYS_TABLES: [&str; 5] = [
    "Amos_AlwaysRespawn",
    "Enemy_Shabom_AlwaysRespawn",
    "Enemy_Stalfos_AlwaysRespawn",
    "Leever_Fixed",
    "Redead_AlwaysRespawn",
];

pub const TABLES: [&str; 31] = [
    "Amos",
    "Bari",
    "Biri",
    "Bubble",
    "Dekubaba",
    "DekubabaWithered",
    "Dodongo",
    "Enemy_Floormaster",
    "Enemy_Freezard",
    "Enemy_Keese",
    "Enemy_LikeLike",
    "Enemy_Moblin",
    "Enemy_Octorok",
    "Enemy_Peahat",
    "Enemy_Peahat_Larva",
    "Enemy_Shabom",
    "Enemy_Skullwalltula",
    "Enemy_Stalfos",
    "Enemy_Stinger",
    "Enemy_Tektite",
    "Enemy_TorchSlug",
    "Enemy_Wallmaster",
    "Enemy_Wolfos",
    "Floormaster_Little",
    "Guay",
    "Leever",
    "MoblinClub",
    "Redead",
    "ShellBlade",
    "Skulltula",
    "Stalchild",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    Always,
    #[default]
    Sometimes,
    Never,
    OnDefeat,
}

impl Mode {
    pub fn on(self) -> bool {
        self != Mode::Sometimes
    }

    pub fn from_setting(s: &str) -> Option<Mode> {
        match s {
            ALWAYS => Some(Mode::Always),
            SOMETIMES => Some(Mode::Sometimes),
            NEVER => Some(Mode::Never),
            ON_DEFEAT => Some(Mode::OnDefeat),
            _ => None,
        }
    }

    pub fn old_value(b: bool) -> &'static str {
        if b { ALWAYS } else { SOMETIMES }
    }

    pub fn note(self) -> Option<&'static str> {
        match self {
            Mode::Always => Some("Most ordinary enemies come back when you leave their room or area and return. Bosses, minibosses, Gold Skulltulas, Poes and Deku Scrubs stay beaten. Experimental, untested in the game."),
            Mode::Sometimes => None,
            Mode::Never => Some("Defeated ordinary enemies stay dead for the rest of the playthrough, including extra enemies. Bosses, minibosses, Gold Skulltulas, Poes and Deku Scrubs keep their usual behavior. Experimental, untested in the game."),
            Mode::OnDefeat => Some("Defeated ordinary enemies stay dead until an enemy of that family defeats Link and you choose Try Again. Most Gold Skulltulas you already collected come back with the Skulltulas and are meant to drop nothing. Bosses, minibosses, Poes and Deku Scrubs keep their usual behavior. Experimental, untested in the game."),
        }
    }
}

pub fn file(table: &str) -> String {
    format!("{DIR}{table}{EXT}")
}

pub fn files() -> Vec<String> {
    TABLES.iter().map(|t| file(t)).collect()
}

pub fn always_files() -> Vec<String> {
    ALWAYS_TABLES.iter().map(|t| file(t)).collect()
}

pub fn is_ordinary(actor: &str) -> bool {
    actor.starts_with("Enemy_") && !SPARED.iter().any(|s| actor.contains(s)) && !actor.contains("Haribote") && !actor.contains("Manager") && !actor.contains("_Dictionary")
}

fn set_flags(raw: &[u8], flag: bool) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let cells: &mut Node = y.root.get_mut(CELLS).ok_or(Error::Format("respawn: the death table has no cell list"))?;
    if cells.get(CELL).is_none() && !cells.set(CELL, Node::Map(vec![("$type".to_string(), Node::Str(CELL_TYPE.to_string()))])) {
        return Err(Error::Format("respawn: the cell list of the death table is not a map"));
    }
    let c: &mut Node = cells.get_mut(CELL).ok_or(Error::Format("respawn: the death table has no cell for a beaten enemy"))?;
    if !c.set(KEPT, Node::Bool(flag)) || !c.set(SAVED, Node::Bool(flag)) {
        return Err(Error::Format("respawn: the cell for a beaten enemy is not a map"));
    }
    y.write()
}

pub fn always(raw: &[u8]) -> Res<Vec<u8>> {
    set_flags(raw, false)
}

pub fn never_table(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(&set_flags(raw, true)?)?;
    if let Some(Node::Map(cells)) = y.root.get_mut(CELLS) {
        for (_, c) in cells.iter_mut().filter(|(_, c)| c.get(KEPT) == Some(&Node::Bool(false))) {
            c.set(KEPT, Node::Bool(true));
            c.set(SAVED, Node::Bool(true));
        }
    }
    y.write()
}

pub fn vanilla_hashes(picked: &[Pick]) -> Res<Vec<u64>> {
    let d: &ed::Data = ed::data()?;
    let now: HM<&str, &str> = picked.iter().map(|p| (p.id.as_str(), p.to.as_str())).collect();
    let mut out: Vec<u64> = d
        .placements
        .iter()
        .filter(|p| p.source == ed::Source::Vanilla && is_ordinary(now.get(p.id.as_str()).copied().unwrap_or(&p.kind)))
        .filter_map(|p| p.hash)
        .collect();
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

fn mark_kept(r: &mut Node) {
    let v: Node = match r.get("ResetTypeValue") {
        Some(Node::U32(_)) => Node::U32(RESET_KEPT as u32),
        _ => Node::I32(RESET_KEPT),
    };
    r.set("ResetTypeValue", v);
    r.remove("ExtraByte");
}

pub fn keep_dead(y: &mut Byml, hashes: &[u64]) -> Res<usize> {
    if hashes.is_empty() {
        return Ok(0);
    }
    let rows: &mut Vec<Node> = y
        .root
        .get_mut("Data")
        .and_then(|d| d.get_mut(TABLE))
        .and_then(|t| t.as_arr_mut())
        .ok_or(Error::Format("respawn: the flag list has no 64-bit key table"))?;
    let mut want: HS<u64> = hashes.iter().copied().collect();
    let total: usize = want.len();
    for r in rows.iter_mut() {
        if let Some(h) = hash_of(r)
            && want.remove(&h)
        {
            mark_kept(r);
        }
    }
    if !want.is_empty() {
        let tmpl: Node = rows
            .iter()
            .find(|r| pots::permanent(pots::saved(r)))
            .cloned()
            .ok_or(Error::Format("respawn: the flag list has no permanent row to copy"))?;
        let mut add: Vec<u64> = want.into_iter().collect();
        add.sort_unstable();
        for h in add {
            let mut r: Node = tmpl.clone();
            r.set("Hash", Node::U64(h));
            mark_kept(&mut r);
            rows.push(r);
        }
        rows.sort_by_key(|r| hash_of(r).unwrap_or(0));
    }
    Ok(total)
}

pub fn keep_dead_list(raw: &[u8], hashes: &[u64]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    keep_dead(&mut y, hashes)?;
    y.write()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(cells: Vec<(&str, Node)>) -> Vec<u8> {
        let list: Node = Node::Map(cells.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        let y: Byml = Byml { root: Node::Map(vec![("$parent".to_string(), Node::Str("Work/Parent.gyml".to_string())), (CELLS.to_string(), list)]), version: 7, big: false };
        y.write().unwrap()
    }

    fn cell(items: Vec<(&str, Node)>) -> Node {
        Node::Map(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn flags(raw: &[u8], name: &str) -> (Option<Node>, Option<Node>) {
        let y: Byml = Byml::parse(raw).unwrap();
        let c: &Node = y.root.get(CELLS).unwrap().get(name).unwrap();
        (c.get(KEPT).cloned(), c.get(SAVED).cloned())
    }

    #[test]
    fn a_beaten_enemy_is_no_longer_written_down() {
        let raw: Vec<u8> = table(vec![
            ("Burned___Data", cell(vec![("$type", Node::Str(CELL_TYPE.to_string())), (KEPT, Node::Bool(true))])),
            (CELL, cell(vec![("$type", Node::Str(CELL_TYPE.to_string())), ("DeathProcedureType", Node::U32(7)), (KEPT, Node::Bool(true))])),
        ]);
        let out: Vec<u8> = always(&raw).unwrap();
        assert_eq!(flags(&out, CELL), (Some(Node::Bool(false)), Some(Node::Bool(false))));
        assert_eq!(flags(&out, "Burned___Data"), (Some(Node::Bool(true)), None));
        let y: Byml = Byml::parse(&out).unwrap();
        assert_eq!(y.root.get(CELLS).unwrap().get(CELL).unwrap().get("DeathProcedureType"), Some(&Node::U32(7)));
        assert_eq!(y.root.get("$parent").and_then(|p| p.as_str()), Some("Work/Parent.gyml"));
        assert_eq!(always(&out).unwrap(), out);
    }

    #[test]
    fn a_table_that_only_inherits_the_cell_gets_its_own() {
        let raw: Vec<u8> = table(vec![("Burned___Data", cell(vec![("$type", Node::Str(CELL_TYPE.to_string()))]))]);
        let out: Vec<u8> = always(&raw).unwrap();
        assert_eq!(flags(&out, CELL), (Some(Node::Bool(false)), Some(Node::Bool(false))));
        let y: Byml = Byml::parse(&out).unwrap();
        assert_eq!(y.root.get(CELLS).unwrap().get(CELL).unwrap().get("$type").and_then(|t| t.as_str()), Some(CELL_TYPE));
    }

    #[test]
    fn a_file_that_is_not_a_death_table_is_refused() {
        let y: Byml = Byml { root: Node::Map(vec![("MaxLife".to_string(), Node::I32(4))]), version: 7, big: false };
        assert!(always(&y.write().unwrap()).is_err());
        assert!(always(b"nope").is_err());
    }

    #[test]
    fn the_list_is_sorted_and_names_no_boss_or_token_spider() {
        let mut t: Vec<&str> = TABLES.to_vec();
        t.sort();
        t.dedup();
        assert_eq!(t, TABLES.to_vec());
        for bad in ["Boss", "Gold", "DeadHand", "IronKnuckle", "Poe", "Scrub", "Tentacle", "EnemyCommon", "Default"] {
            assert!(!TABLES.iter().any(|x| x.contains(bad)), "{bad} is on the list");
        }
        assert_eq!(file("Guay"), "System/CombinationDataTableData/Guay_game__death__DeathReasonProcedures.pp__CombinationDataTableData.bgyml");
        assert_eq!(files().len(), TABLES.len());
    }

    fn ordinary(actor: &str) -> bool {
        actor.starts_with("Enemy_") && !SPARED.iter().any(|s| actor.contains(s))
    }

    fn named(raw: &[u8]) -> Vec<String> {
        let mark: &[u8] = b"CombinationDataTableData/";
        let mut out: Vec<String> = Vec::new();
        let mut i: usize = 0;
        while i + mark.len() <= raw.len() {
            if &raw[i..i + mark.len()] == mark {
                let rest: &[u8] = &raw[i + mark.len()..];
                let end: usize = rest.iter().position(|b| *b == b'.' || *b == 0).unwrap_or(rest.len());
                let s: String = String::from_utf8_lossy(&rest[..end]).to_string();
                out.push(s.strip_suffix("_game__death__DeathReasonProcedures").unwrap_or(&s).to_string());
                i += mark.len();
            } else {
                i += 1;
            }
        }
        out
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn the_game_tables_change_only_where_a_beaten_enemy_is_written_down() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let rst: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        for f in files() {
            let raw: Vec<u8> = rf.read(&f).unwrap();
            assert!(rst.get(&f).is_some(), "{f} has no size table entry");
            let out: Vec<u8> = always(&raw).unwrap();
            assert!(out.len() <= raw.len() + 256, "{f} grew by {}", out.len() - raw.len());
            assert_eq!(flags(&out, CELL), (Some(Node::Bool(false)), Some(Node::Bool(false))), "{f}");
            let mut was: Byml = Byml::parse(&raw).unwrap();
            let mut now: Byml = Byml::parse(&out).unwrap();
            for y in [&mut was, &mut now] {
                y.root.get_mut(CELLS).unwrap().remove(CELL);
            }
            assert_eq!(was.root, now.root, "{f} changed outside its cell");
        }
        let model: Vec<u8> = rf.read(&file("Enemy_Shabom_AlwaysRespawn")).unwrap();
        assert_eq!(flags(&model, CELL), (Some(Node::Bool(false)), Some(Node::Bool(false))), "the game's own always respawning enemy is the model");
        let gold: Vec<u8> = rf.read(&file("Enemy_Skulltula_Gold")).unwrap();
        assert_eq!(flags(&gold, CELL).0, None, "the token spider takes its cell from the shared table");
    }

    #[test]
    fn every_actor_that_reads_a_changed_table_is_an_ordinary_enemy() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let mut hit: std::collections::BTreeSet<String> = TABLES.iter().map(|t| t.to_string()).collect();
        let all: Vec<String> = rf.list(DIR.trim_end_matches('/')).unwrap();
        loop {
            let n: usize = hit.len();
            for f in all.iter().filter(|f| f.ends_with(EXT)) {
                let name: &str = f.rsplit('/').next().unwrap().strip_suffix(EXT).unwrap();
                let y: Byml = Byml::parse(&rf.read(f).unwrap()).unwrap();
                let up: Vec<String> = y.root.get("$parent").and_then(|p| p.as_str()).map(|p| named(p.as_bytes())).unwrap_or_default();
                if up.iter().any(|u| hit.contains(u)) {
                    hit.insert(name.to_string());
                }
            }
            if hit.len() == n {
                break;
            }
        }
        for t in ["Amos_AlwaysRespawn", "Redead_AlwaysRespawn", "Enemy_Stalfos_AlwaysRespawn", "Leever_Fixed"] {
            assert!(hit.contains(t), "{t} follows a changed table");
        }
        for t in ["EnemyCommon", "Default", "DungeonBossCommon", "Enemy_Skulltula_Gold", "BabyDodongo", "EnemyCommonRagdollDie", "Tentacle", "IronKnuckle", "DeadHand"] {
            assert!(!hit.contains(t), "{t} must stay as it is");
        }
        let mut users: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for p in rf.list(crate::difficulty::ACTOR_PACKS).unwrap().into_iter().filter(|p| p.ends_with(".pack.zs")) {
            let actor: &str = p.rsplit('/').next().unwrap().strip_suffix(".pack.zs").unwrap();
            let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.read_zs(&p).unwrap()).unwrap();
            for e in es.iter().filter(|e| e.name.starts_with("Component/DeathParam/")) {
                for t in named(&e.data) {
                    if hit.contains(&t) {
                        assert!(ordinary(actor), "{actor} reads the changed table {t}");
                        users.insert(actor.to_string());
                    }
                }
            }
        }
        for a in ["Enemy_Stalfos", "Enemy_Keese", "Enemy_Wolfos", "Enemy_Tektite_Blue", "Enemy_ReDead", "Enemy_Skulltula"] {
            assert!(users.contains(a), "{a} is covered");
        }
        assert!(!users.iter().any(|a| a.contains("Skulltula_Gold")));
    }

    #[test]
    fn never_table_sets_both_respawn_flags_true_and_is_idempotent() {
        let raw: Vec<u8> = table(vec![
            (CELL, cell(vec![("$type", Node::Str(CELL_TYPE.to_string())), (KEPT, Node::Bool(false)), (SAVED, Node::Bool(false))])),
        ]);
        let out: Vec<u8> = never_table(&raw).unwrap();
        assert_eq!(flags(&out, CELL), (Some(Node::Bool(true)), Some(Node::Bool(true))));
        assert_eq!(never_table(&out).unwrap(), out);
    }

    #[test]
    fn keep_dead_makes_existing_rows_permanent_and_adds_missing_rows_sorted() {
        let row = |h: u64, reset: i32, extra: Option<i32>| -> Node {
            let mut m: Vec<(String, Node)> = vec![
                ("Hash".to_string(), Node::U64(h)),
                ("ResetTypeValue".to_string(), Node::I32(reset)),
                ("SaveFileIndex".to_string(), Node::I32(0)),
            ];
            if let Some(e) = extra {
                m.push(("ExtraByte".to_string(), Node::I32(e)));
            }
            Node::Map(m)
        };
        let mut y: Byml = Byml {
            root: Node::Map(vec![(
                "Data".to_string(),
                Node::Map(vec![(
                    TABLE.to_string(),
                    Node::Arr(vec![row(10, RESET_KEPT, None), row(20, 280, Some(3)), row(40, 280, None)]),
                )]),
            )]),
            version: 2,
            big: false,
        };
        let n: usize = keep_dead(&mut y, &[20, 30, 5, 20]).unwrap();
        assert_eq!(n, 3);
        let rows: &[Node] = y.root.get("Data").unwrap().get(TABLE).unwrap().as_arr().unwrap();
        let hs: Vec<u64> = rows.iter().map(|r| hash_of(r).unwrap()).collect();
        assert_eq!(hs, vec![5, 10, 20, 30, 40]);
        for h in [5u64, 10, 20, 30] {
            let r: &Node = rows.iter().find(|r| hash_of(r) == Some(h)).unwrap();
            assert!(pots::permanent(pots::saved(r)), "{h} should be permanent");
        }
        let untouched: &Node = rows.iter().find(|r| hash_of(r) == Some(40)).unwrap();
        assert_eq!(pots::saved(untouched), (280, 0));
        let once: Vec<u8> = y.write().unwrap();
        assert_eq!(keep_dead_list(&once, &[20, 30, 5]).unwrap(), once);
    }

    #[test]
    fn old_json_and_wire_codes_preserve_respawn_settings() {
        let j_on: crate::json::Json = crate::json::parse(r#"{"enemies_respawn_sooner": true}"#).unwrap();
        let loaded_on: crate::settings::Loaded = crate::settings::Settings::from_json(&j_on).unwrap();
        assert!(loaded_on.warnings.is_empty(), "{:?}", loaded_on.warnings);
        assert_eq!(loaded_on.settings.text(SETTING).unwrap(), ALWAYS);
        let j_off: crate::json::Json = crate::json::parse(r#"{"enemies_respawn_sooner": false}"#).unwrap();
        let loaded_off: crate::settings::Loaded = crate::settings::Settings::from_json(&j_off).unwrap();
        assert!(loaded_off.warnings.is_empty(), "{:?}", loaded_off.warnings);
        assert_eq!(loaded_off.settings.text(SETTING).unwrap(), SOMETIMES);
        let mut s: crate::settings::Settings = crate::settings::Settings::default();
        assert_eq!(s.text(SETTING).unwrap(), SOMETIMES);
        s.set(SETTING, crate::settings::Value::s(NEVER)).unwrap();
        let back: crate::settings::Settings = crate::settings::Settings::decode(&s.encode().unwrap()).unwrap().settings;
        assert_eq!(back.text(SETTING).unwrap(), NEVER);
    }

    #[test]
    fn never_mode_patches_always_tables_and_handles_10x_extra_hashes_in_real_flag_list() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        for f in always_files() {
            let raw: Vec<u8> = rf.read(&f).unwrap();
            let out: Vec<u8> = never_table(&raw).unwrap();
            assert_eq!(flags(&out, CELL), (Some(Node::Bool(true)), Some(Node::Bool(true))), "{f}");
        }
        let mut hs: Vec<u64> = vanilla_hashes(&[]).unwrap();
        assert!(hs.len() > 800, "vanilla ordinary hashes: {}", hs.len());
        let base_extra: u64 = 0x9000_0000_0000_0000;
        for i in 0..4100u64 {
            hs.push(base_extra + i);
        }
        let raw: Vec<u8> = rf.read_zs(crate::chest_slot::LIST).unwrap();
        let out: Vec<u8> = keep_dead_list(&raw, &hs).unwrap();
        let y: Byml = Byml::parse(&out).unwrap();
        let rows: &[Node] = y.root.get("Data").unwrap().get(TABLE).unwrap().as_arr().unwrap();
        assert!(rows.windows(2).all(|w| hash_of(&w[0]).unwrap() < hash_of(&w[1]).unwrap()));
        let check: std::collections::HashMap<u64, (i64, i64)> = rows.iter().filter_map(|r| Some((hash_of(r)?, pots::saved(r)))).collect();
        for h in [hs[0], hs[hs.len() / 2], base_extra, base_extra + 4099] {
            assert_eq!(check.get(&h), Some(&(RESET_KEPT as i64, 0)), "hash {h:#x} not permanent");
        }
    }

    fn swaps(from_ordinary: bool, to: &str) -> Vec<Pick> {
        ed::data()
            .unwrap()
            .placements
            .iter()
            .filter(|p| p.source == ed::Source::Vanilla && p.hash.is_some() && is_ordinary(&p.kind) == from_ordinary)
            .map(|p| Pick { id: p.id.clone(), map: p.map.clone(), hash: p.hash.unwrap(), from: p.kind.clone(), to: to.to_string() })
            .collect()
    }

    #[test]
    fn bug_swapped_exempt_spot_stays_dead_under_never() {
        let picks: Vec<Pick> = swaps(false, "Enemy_Peahat");
        assert!(picks.iter().any(|p| p.hash == 0x8d3cf72e76449973 && p.from == "Enemy_Scrub_Mad"));
        let plain: HS<u64> = vanilla_hashes(&[]).unwrap().into_iter().collect();
        let now: HS<u64> = vanilla_hashes(&picks).unwrap().into_iter().collect();
        assert!(!plain.contains(&0x8d3cf72e76449973), "an unchanged Mad Scrub keeps its usual behavior");
        let back: Vec<&Pick> = picks.iter().filter(|p| !now.contains(&p.hash)).collect();
        assert!(back.is_empty(), "{} swapped spots still come back, such as {:?}", back.len(), back.first());
        assert!(plain.is_subset(&now));
    }

    #[test]
    fn bug_ordinary_spot_swapped_to_exempt_stays_spared_under_never() {
        let kept: Vec<u64> = vanilla_hashes(&swaps(true, "Enemy_Scrub_Mad")).unwrap();
        assert!(kept.is_empty(), "{} spots that now hold a Mad Scrub stay dead", kept.len());
    }

    #[test]
    fn bug_leever_fixed_table_patched_under_never() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let mut unsaved: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for f in rf.list(DIR.trim_end_matches('/')).unwrap().into_iter().filter(|f| f.ends_with(EXT)) {
            let table: &str = f.rsplit('/').next().unwrap().strip_suffix(EXT).unwrap();
            let mut at: Option<String> = Some(table.to_string());
            while let Some(t) = at {
                let y: Byml = Byml::parse(&rf.read(&file(&t)).unwrap()).unwrap();
                let flag: Option<Node> = y.root.get(CELLS).and_then(|c| c.get(CELL)).and_then(|c| c.get(KEPT)).cloned();
                if flag == Some(Node::Bool(false)) {
                    unsaved.insert(table.to_string());
                }
                at = y.root.get("$parent").and_then(|p| p.as_str()).filter(|_| flag.is_none()).and_then(|p| named(p.as_bytes()).pop());
            }
        }
        let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for p in rf.list(crate::difficulty::ACTOR_PACKS).unwrap() {
            let Some(actor) = p.rsplit('/').next().unwrap().strip_suffix(".pack.zs") else { continue };
            if is_ordinary(actor) {
                let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.read_zs(&p).unwrap()).unwrap();
                used.extend(es.iter().filter(|e| e.name.starts_with("Component/DeathParam/")).flat_map(|e| named(&e.data)));
            }
        }
        let want: Vec<String> = unsaved.intersection(&used).cloned().collect();
        assert_eq!(want, ALWAYS_TABLES.to_vec(), "the tables of ordinary enemies that do not write a defeat down");
    }
}
