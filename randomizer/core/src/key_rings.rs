use std::cell::RefCell;
use std::collections::BTreeSet as BS;

use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::settings::seed::SeedFile;
use crate::settings::{Setting, Settings};
use crate::start_items::pool::JUNK;
use crate::world::{LocId, Placement, World};

pub const MODE: &str = "key_rings";
pub const MODE_NUM: u16 = 260;
pub const COUNT: &str = "key_rings_count";
pub const COUNT_NUM: u16 = 261;
pub const PICK: &str = "key_rings_dungeons";
pub const PICK_NUM: u16 = 262;
pub const SMALL: &str = "shuffle_smallkeys";
pub const KIND: &str = "SmallKeyRing";
pub const KEY_KIND: &str = "SmallKey";
pub const LOGIC_KEY: &str = "ootrr_key_rings";
pub const LOGIC_ON: &str = "on";

pub const TIP: &str = "A keyring is one item that gives all of a dungeon's small keys at once. The spots its other keys would have used hold a rupee.\n\nOff - No keyrings.\n\nRandom - A random number of dungeons, picked at random.\n\nCount - The set number of dungeons, picked at random.\n\nSelection - The dungeons you tick.\n\nA ring goes where the Small Keys setting lets that dungeon's keys go. No effect with Small Keys set to Vanilla. Gerudo Fortress, the Treasure Chest Game and Ganon's Castle, which has a single key, have no ring. Untested in game.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ring {
    pub id: &'static str,
    pub label: &'static str,
    pub logic: &'static str,
    pub data: &'static str,
    pub keys: u32,
}

const fn ring(id: &'static str, label: &'static str, logic: &'static str, data: &'static str, keys: u32) -> Ring {
    Ring { id, label, logic, data, keys }
}

pub const RINGS: [Ring; 7] = [
    ring("forest_temple", "Forest Temple", "Forest Temple", "ForestTemple", 5),
    ring("fire_temple", "Fire Temple", "Fire Temple", "FireTemple", 8),
    ring("water_temple", "Water Temple", "Water Temple", "WaterTemple", 4),
    ring("shadow_temple", "Shadow Temple", "Shadow Temple", "ShadowTemple", 5),
    ring("spirit_temple", "Spirit Temple", "Spirit Temple", "SpiritTemple", 5),
    ring("bottom_of_the_well", "Bottom of the Well", "Bottom of the Well", "BottomOfTheWell", 2),
    ring("gerudo_training_ground", "Gerudo Training Ground", "Gerudo Training Ground", "GerudoTrainingGround", 9),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opts {
    Off,
    Random,
    Count(usize),
    Pick(Vec<&'static str>),
}

impl Opts {
    pub fn on(&self) -> bool {
        *self != Opts::Off
    }
}

pub fn settings() -> Vec<Setting> {
    let picks: Vec<(&str, &str)> = RINGS.iter().map(|r| (r.id, r.label)).collect();
    vec![
        Setting::choice(MODE_NUM, MODE, "keys", "Keyrings", "off")
            .tip(TIP)
            .opt("off", "Off", "No keyrings.")
            .opt("random", "Random", "A random number of dungeons, picked at random, have a keyring.")
            .opt("count", "Count", "The set number of dungeons, picked at random, have a keyring.")
            .opt("selection", "Selection", "The dungeons you tick have a keyring.")
            .when_not(SMALL, "vanilla"),
        Setting::number(COUNT_NUM, COUNT, "keys", "Keyring Dungeon Count", RINGS.len() as i64, 1, RINGS.len() as i64)
            .tip("How many dungeons have a keyring. The dungeons are picked at random.")
            .when(MODE, "count"),
        Setting::multi(PICK_NUM, PICK, "keys", "Keyring Dungeons").tip("The dungeons that have a keyring.").opts(&picks).when(MODE, "selection"),
    ]
}

pub fn read(s: &Settings, bad: &mut Vec<String>) -> Opts {
    let mode: &str = match s.text(MODE) {
        Ok(v) => v,
        Err(e) => {
            bad.push(e.to_string());
            return Opts::Off;
        }
    };
    match mode {
        "off" => Opts::Off,
        "random" => Opts::Random,
        "count" => match s.int(COUNT) {
            Ok(n) if (1..=RINGS.len() as i64).contains(&n) => Opts::Count(n as usize),
            Ok(n) => {
                bad.push(format!("{COUNT} is {n}, which is not between 1 and {}", RINGS.len()));
                Opts::Off
            }
            Err(e) => {
                bad.push(e.to_string());
                Opts::Off
            }
        },
        "selection" => match s.items(PICK) {
            Ok(v) => {
                let mut out: Vec<&'static str> = Vec::new();
                for x in v {
                    match RINGS.iter().find(|r| r.id == x) {
                        Some(r) => out.push(r.logic),
                        None => bad.push(format!("{PICK} lists {x}, which is not a dungeon with a keyring")),
                    }
                }
                if out.is_empty() {
                    Opts::Off
                } else {
                    Opts::Pick(out)
                }
            }
            Err(e) => {
                bad.push(e.to_string());
                Opts::Off
            }
        },
        v => {
            bad.push(format!("{MODE} is {v}, which is not a known choice"));
            Opts::Off
        }
    }
}

pub fn key_name(logic: &str) -> String {
    format!("Small Key ({logic})")
}

pub fn ring_name(logic: &str) -> String {
    format!("Small Key Ring ({logic})")
}

pub fn of_item(name: &str) -> Option<&'static Ring> {
    let logic: &str = name.strip_prefix("Small Key Ring (")?.strip_suffix(')')?;
    RINGS.iter().find(|r| r.logic == logic)
}

pub fn shown(name: &str) -> Option<String> {
    let logic: &str = name.strip_prefix("Small Key (")?.strip_suffix(')')?;
    let r: &Ring = RINGS.iter().find(|r| r.logic == logic)?;
    (amount(r.data) > 1).then(|| ring_name(r.logic))
}

pub fn small(kind: &str) -> bool {
    kind == KEY_KIND || kind == KIND
}

pub fn wanted(over: &[(&str, &str)]) -> bool {
    over.iter().any(|(k, v)| *k == LOGIC_KEY && *v == LOGIC_ON)
}

pub fn counts() -> Vec<(String, String, u32)> {
    RINGS.iter().map(|r| (ring_name(r.logic), key_name(r.logic), r.keys)).collect()
}

pub fn as_key(w: &World, it: ItemId) -> ItemId {
    w.counts_as[it].map(|c| c.0).unwrap_or(it)
}

struct Open {
    ring: &'static Ring,
    item: ItemId,
    at: Vec<LocId>,
}

fn open(w: &World, free: &[LocId], base: &Placement) -> Vec<Open> {
    let mut out: Vec<Open> = Vec::new();
    for r in &RINGS {
        let (Some(k), Some(g)) = (w.item(&key_name(r.logic)), w.item(&ring_name(r.logic))) else {
            continue;
        };
        let at: Vec<LocId> = free.iter().copied().filter(|l| base.get(*l) == Some(k)).collect();
        let all: usize = w.real.iter().filter(|l| base.get(**l) == Some(k)).count();
        if !at.is_empty() && at.len() == all {
            out.push(Open { ring: r, item: g, at });
        }
    }
    out
}

pub fn pool(w: &World, o: &Opts, free: &[LocId], base: &mut Placement, seed: &str) -> Res<Vec<String>> {
    if !o.on() {
        return Ok(Vec::new());
    }
    let junk: ItemId = w.item(JUNK).ok_or_else(|| E::Msg(format!("{JUNK} is not in the logic item list")))?;
    let can: Vec<Open> = open(w, free, base);
    let chosen: Vec<usize> = match o {
        Opts::Off => Vec::new(),
        Opts::Pick(v) => (0..can.len()).filter(|i| v.contains(&can[*i].ring.logic)).collect(),
        Opts::Random | Opts::Count(_) => {
            let mut rng: Rng = Rng::from_text(&format!("{seed} keyrings"));
            let mut ix: Vec<usize> = (0..can.len()).collect();
            rng.shuffle(&mut ix);
            let take: usize = match o {
                Opts::Count(n) => (*n).min(can.len()),
                _ => rng.below(can.len() as u64 + 1) as usize,
            };
            ix.truncate(take);
            ix
        }
    };
    for i in &chosen {
        let c: &Open = &can[*i];
        base.put(c.at[0], c.item);
        for l in &c.at[1..] {
            base.put(*l, junk);
        }
    }
    let mut notes: Vec<String> = Vec::new();
    if !chosen.is_empty() {
        notes.push(format!(
            "Keyrings: {} of the dungeons hold one Small Key Ring in place of their Small Keys. A ring gives every Small Key of its dungeon at once, and the spots its other keys came from hold {JUNK}.",
            chosen.len()
        ));
    }
    match o {
        Opts::Pick(v) => {
            for name in v.iter().filter(|n| !can.iter().any(|c| c.ring.logic == **n)) {
                notes.push(format!("Keyrings: {name} keeps its Small Keys, because not all of them are shuffled with these settings."));
            }
        }
        Opts::Count(n) if *n > can.len() => {
            notes.push(format!("Keyrings: only {} dungeons have all of their Small Keys shuffled with these settings, so only they have a keyring.", can.len()));
        }
        _ => {}
    }
    Ok(notes)
}

pub fn prepare(seed: &SeedFile) -> SeedFile {
    let mut out: SeedFile = seed.clone();
    for v in out.placements.values_mut().chain(out.cold.values_mut()) {
        if let Some(r) = of_item(v) {
            *v = key_name(r.logic);
        }
    }
    for e in out.shops.values_mut() {
        if let Some(r) = of_item(&e.item) {
            e.item = key_name(r.logic);
        }
    }
    out
}

thread_local! {
    static ON: RefCell<Vec<BS<&'static str>>> = const { RefCell::new(Vec::new()) };
}

pub struct Scope(bool);

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            ON.with(|s| {
                s.borrow_mut().pop();
            });
        }
    }
}

pub fn of_seed(seed: &SeedFile) -> BS<&'static str> {
    seed.placements.values().filter_map(|v| of_item(v)).map(|r| r.data).collect()
}

pub fn enter(seed: &SeedFile) -> Scope {
    let set: BS<&'static str> = of_seed(seed);
    if set.is_empty() {
        return Scope(false);
    }
    ON.with(|s| s.borrow_mut().push(set));
    Scope(true)
}

pub fn active() -> bool {
    ON.with(|s| s.borrow().last().is_some_and(|x| !x.is_empty()))
}

pub fn amount(data: &str) -> u32 {
    let on: bool = ON.with(|s| s.borrow().last().is_some_and(|x| x.contains(data)));
    match RINGS.iter().find(|r| r.data == data) {
        Some(r) if on => r.keys,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Value;
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::slice::support::{plan, Plan};

    fn with(pairs: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in pairs {
            s.set(k, v.clone()).unwrap();
        }
        s.finish().unwrap()
    }

    fn rings_in(g: &Generated) -> Vec<&'static Ring> {
        g.seed_file.placements.values().filter_map(|v| of_item(v)).collect()
    }

    #[test]
    fn the_settings_read_as_their_modes() {
        let mut bad: Vec<String> = Vec::new();
        assert_eq!(read(&Settings::default(), &mut bad), Opts::Off);
        assert_eq!(read(&with(&[(MODE, Value::s("random"))]), &mut bad), Opts::Random);
        assert_eq!(read(&with(&[(MODE, Value::s("count")), (COUNT, Value::Int(3))]), &mut bad), Opts::Count(3));
        assert_eq!(read(&with(&[(MODE, Value::s("selection")), (PICK, Value::set(&["fire_temple", "gerudo_training_ground"]))]), &mut bad), Opts::Pick(vec!["Fire Temple", "Gerudo Training Ground"]));
        assert_eq!(read(&with(&[(MODE, Value::s("selection"))]), &mut bad), Opts::Off);
        assert!(bad.is_empty(), "{bad:?}");
        let p: Plan = plan(&with(&[(SMALL, Value::s("vanilla")), (MODE, Value::s("random"))])).unwrap();
        assert_eq!(p.rings, Opts::Off);
        assert!(!p.keys_roam());
        let q: Plan = plan(&with(&[(MODE, Value::s("random"))])).unwrap();
        assert!(q.keys_roam());
    }

    #[test]
    fn names_map_to_their_dungeons() {
        for r in &RINGS {
            assert_eq!(of_item(&ring_name(r.logic)), Some(r));
            assert_eq!(of_item(&key_name(r.logic)), None);
            assert!(crate::key_log::DUNGEONS.iter().any(|d| d.data == r.data && d.logic == r.logic), "{}", r.id);
        }
        assert_eq!(of_item("Small Key Ring (Thieves Hideout)"), None);
        assert_eq!(of_item("Small Key Ring (Ganons Castle)"), None);
        assert!(small(KIND) && small(KEY_KIND) && !small("BossKey"));
    }

    #[test]
    fn every_ring_is_a_data_item_worth_all_the_keys_of_its_dungeon() {
        let d: Data = Data::load().unwrap();
        let pr: crate::slice::generate::Prep = crate::slice::generate::prepare(&d, &with(&[(SMALL, Value::s("keysanity"))]), "ring counts", &[]).unwrap();
        let (plain, base, pk): (&World, &Placement, &crate::slice::pick::Pick) = (&pr.w, &pr.base, &pr.pk);
        assert!(plain.counts_as.iter().all(|c| c.is_none()));
        let on: Plan = plan(&with(&[(SMALL, Value::s("keysanity")), (MODE, Value::s("random"))])).unwrap();
        let w: &World = &crate::slice::logic::world_with(&d, &on.logic()).unwrap();
        let mut off: Vec<String> = Vec::new();
        for r in &RINGS {
            let key: &crate::slice::data::Item = d.item(&key_name(r.logic)).unwrap();
            let it: &crate::slice::data::Item = d.item(&ring_name(r.logic)).unwrap();
            assert_eq!(it.kind, KIND);
            assert_eq!((it.actor.as_ref(), it.dungeon.as_ref()), (key.actor.as_ref(), key.dungeon.as_ref()), "{}", r.id);
            let k: ItemId = w.item(&key.name).unwrap();
            let g: ItemId = w.item(&it.name).unwrap();
            assert_eq!(w.counts_as[g], Some((k, r.keys)));
            assert_eq!(as_key(w, g), k);
            let held: Vec<&str> = w.real.iter().filter(|l| base.get(**l) == Some(k)).map(|l| w.locs[*l].name.as_str()).collect();
            let free: usize = pk.free.iter().filter(|l| base.get(**l) == Some(k)).count();
            if (free as u32, held.len() as u32) != (r.keys, r.keys) {
                off.push(format!("{} has {free} shuffled of {held:?}, not {}", r.id, r.keys));
            }
        }
        assert!(off.is_empty(), "{off:#?}");
    }

    #[test]
    fn the_scope_sets_the_amount_of_the_ring_dungeons_only() {
        let s: Settings = with(&[]);
        let mut seed: SeedFile = SeedFile::new("x", &s, "g", Default::default()).unwrap();
        assert_eq!(amount("FireTemple"), 1);
        {
            let _none: Scope = enter(&seed);
            assert!(!active());
        }
        seed.placements.insert("A".to_string(), ring_name("Fire Temple"));
        seed.placements.insert("B".to_string(), key_name("Forest Temple"));
        {
            let _on: Scope = enter(&seed);
            assert!(active());
            assert_eq!(amount("FireTemple"), 8);
            assert_eq!(amount("ForestTemple"), 1);
            assert_eq!(amount("DekuTree"), 1);
            let plain: SeedFile = prepare(&seed);
            assert_eq!(plain.placements["A"], "Small Key (Fire Temple)");
            assert_eq!(plain.placements["B"], "Small Key (Forest Temple)");
            let _inner: Scope = enter(&plain);
            assert_eq!(amount("FireTemple"), 8);
        }
        assert_eq!(amount("FireTemple"), 1);
        assert!(!active());
    }

    fn made(d: &Data, s: &Settings, seed: &str) -> Generated {
        generate_data(d, s, seed, &GenOpts::default()).unwrap_or_else(|e| panic!("{seed}: {e}"))
    }

    fn check(d: &Data, g: &Generated, want: &[&'static Ring]) {
        let p: Plan = plan(&g.seed_file.settings().unwrap().settings).unwrap();
        let (w, pl): (World, Placement) = crate::slice::starts::rebuild(d, &g.seed_file).unwrap();
        assert!(crate::search::explore(&w, &pl, &[]).won());
        let own: bool = p.keys.small == crate::slice::support::Keep::Dungeon;
        for r in want {
            let ring: String = ring_name(r.logic);
            let key: String = key_name(r.logic);
            let at: Vec<&String> = g.seed_file.placements.iter().filter(|(_, v)| **v == ring).map(|(k, _)| k).collect();
            assert_eq!(at.len(), 1, "{}", r.id);
            assert!(!g.seed_file.placements.values().any(|v| *v == key), "{}", r.id);
            if own {
                let l: LocId = w.loc(at[0]).unwrap();
                assert_eq!(w.regions[w.locs[l].region].dungeon.as_deref(), Some(r.logic), "{} at {}", r.id, at[0]);
            }
        }
        for r in RINGS.iter().filter(|r| !want.contains(r)) {
            assert!(!g.seed_file.placements.values().any(|v| *v == ring_name(r.logic)), "{}", r.id);
        }
    }

    #[test]
    fn the_modes_put_rings_in_the_pool() {
        let d: Data = Data::load().unwrap();
        let all: Vec<&'static Ring> = RINGS.iter().collect();
        for small in ["dungeon", "keysanity"] {
            let s: Settings = with(&[(SMALL, Value::s(small)), (MODE, Value::s("count")), (COUNT, Value::Int(7))]);
            let g: Generated = made(&d, &s, &format!("rings all {small}"));
            check(&d, &g, &all);
            assert!(g.report.contains("Keyrings: 7 of the dungeons"), "{}", g.report);
        }
        let s: Settings = with(&[(SMALL, Value::s("any_dungeon")), (MODE, Value::s("selection")), (PICK, Value::set(&["water_temple", "bottom_of_the_well"]))]);
        let g: Generated = made(&d, &s, "rings picked");
        check(&d, &g, &[&RINGS[2], &RINGS[5]]);
        let s: Settings = with(&[(MODE, Value::s("count")), (COUNT, Value::Int(3))]);
        let g: Generated = made(&d, &s, "rings three");
        let got: Vec<&'static Ring> = rings_in(&g);
        assert_eq!(got.len(), 3);
        check(&d, &g, &got);
        let mut sizes: BS<usize> = BS::new();
        for n in 0..6 {
            let g: Generated = made(&d, &with(&[(MODE, Value::s("random"))]), &format!("rings random {n}"));
            let got: Vec<&'static Ring> = rings_in(&g);
            check(&d, &g, &got);
            sizes.insert(got.len());
        }
        assert!(sizes.len() > 1, "{sizes:?}");
        let off: Generated = made(&d, &with(&[]), "rings off");
        assert!(rings_in(&off).is_empty());
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.is_dir() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    fn adds(out: &std::path::Path, rf: &mut crate::romfs::Romfs) -> Vec<(String, String, i32)> {
        use crate::bfevfl::{Bf, Val};
        let mut v: Vec<(String, String, i32)> = Vec::new();
        for e in std::fs::read_dir(out.join("Event/EventFlow")).unwrap() {
            let p: std::path::PathBuf = e.unwrap().path();
            let Ok(bf) = Bf::parse(&rf.zs.decompress(&std::fs::read(&p).unwrap()).unwrap()) else {
                continue;
            };
            for ev in bf.flows.iter().flat_map(|f| f.events.iter()) {
                let Some(c) = ev.kind.params() else {
                    continue;
                };
                let (Some(Val::Str(n)), Some(Val::Int(x))) = (c.get("GameDataName"), c.get("Value")) else {
                    continue;
                };
                let Some(rest) = n.strip_prefix("DungeonInfo.") else {
                    continue;
                };
                if let Some(d) = rest.strip_suffix(".SmallKeyNum").or_else(|| rest.strip_suffix(".SmallKeyTotalNum")) {
                    v.push((d.to_string(), p.file_name().unwrap().to_string_lossy().to_string(), *x));
                }
            }
        }
        v
    }

    fn english(out: &std::path::Path, rf: &mut crate::romfs::Romfs, label: &str) -> String {
        let p: std::path::PathBuf = std::fs::read_dir(out.join("Mals")).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("USen")).unwrap();
        let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.zs.decompress(&std::fs::read(&p).unwrap()).unwrap()).unwrap();
        let m: crate::msbt::Msbt = crate::msbt::parse(&crate::sarc::get(&es, crate::dungeon_text::FILE).unwrap().data).unwrap();
        crate::msbt::to_markup(&m.text(label).unwrap())
    }

    #[test]
    fn a_built_mod_credits_every_key_of_a_ring_dungeon() {
        let Some(root) = dump() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let picked: [&str; 4] = ["fire_temple", "shadow_temple", "bottom_of_the_well", "gerudo_training_ground"];
        for small in ["dungeon", "keysanity"] {
            let s: Settings = with(&[(SMALL, Value::s(small)), (MODE, Value::s("selection")), (PICK, Value::set(&picked))]);
            let g: Generated = made(&d, &s, &format!("rings build {small}"));
            let want: Vec<&'static Ring> = RINGS.iter().filter(|r| picked.contains(&r.id)).collect();
            check(&d, &g, &want);
            let load: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/key_rings_mods");
            let b: crate::slice::edit::Built = crate::slice::edit::build(&g.seed_file, &root, &load, &format!("OOTRR Key Rings {small}")).unwrap_or_else(|e| panic!("{small}: {e}"));
            let out: std::path::PathBuf = b.root.join("romfs");
            let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
            let got: Vec<(String, String, i32)> = adds(&out, &mut rf);
            let castle: Vec<&(String, String, i32)> = got.iter().filter(|x| x.0 == "InsideGanonCastle").collect();
            assert!(!castle.is_empty() && castle.iter().all(|x| x.2 == 1), "{small}: {castle:?}");
            for r in &RINGS {
                let n: i32 = if picked.contains(&r.id) { r.keys as i32 } else { 1 };
                let mine: Vec<&(String, String, i32)> = got.iter().filter(|x| x.0 == r.data).collect();
                assert!(mine.len() >= 2, "{small} {}: {mine:?}", r.id);
                assert!(mine.iter().all(|x| x.2 == n), "{small} {}: {mine:?}", r.id);
            }
            crate::key_colors::whole::rings(&root, &out, &d, &g.seed_file.placements, small == "keysanity");
            assert!(english(&out, &mut rf, "OOTRR_SmallKey_FireTemple").contains("Small Key Ring"));
            assert!(!english(&out, &mut rf, "OOTRR_SmallKey_ForestTemple").contains("Ring"));
            assert_eq!(amount("FireTemple"), 1);
        }
    }

    #[test]
    fn a_full_shuffle_with_shops_skulltulas_and_traps_builds_with_rings() {
        let Some(root) = dump() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let full: crate::settings::presets::Preset = crate::settings::presets::builtin().unwrap().into_iter().find(|p| p.id == "full_shuffle").unwrap();
        let mut s: Settings = full.apply(&Settings::default()).unwrap();
        for (k, v) in [
            (SMALL, Value::s("keysanity")),
            (MODE, Value::s("count")),
            (COUNT, Value::Int(RINGS.len() as i64)),
            (crate::shops::plan::SETTING, Value::s("deals_4")),
            (crate::slice::skulls::SETTING, Value::s("all")),
            (crate::frost::SETTING, Value::Bool(true)),
            (crate::frost::COUNT, Value::Int(crate::frost::MAX)),
        ] {
            s.set(k, v).unwrap();
        }
        let s: Settings = s.finish().unwrap();
        let o: GenOpts = GenOpts { spoiler: true, extras: true, ..GenOpts::default() };
        let g: Generated = generate_data(&d, &s, "rings full shuffle", &o).unwrap();
        let all: Vec<&'static Ring> = RINGS.iter().collect();
        check(&d, &g, &all);
        assert!(g.spoiler.as_deref().is_some_and(|t| t.contains("Small Key Ring (Fire Temple)")));
        let load: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/key_rings_mods");
        let b: crate::slice::edit::Built = crate::slice::edit::build(&g.seed_file, &root, &load, "OOTRR Key Rings Full").unwrap();
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let got: Vec<(String, String, i32)> = adds(&b.root.join("romfs"), &mut rf);
        for r in &RINGS {
            let mine: Vec<&(String, String, i32)> = got.iter().filter(|x| x.0 == r.data).collect();
            assert!(mine.len() >= 2 && mine.iter().all(|x| x.2 == r.keys as i32), "{}: {mine:?}", r.id);
        }
    }

    #[test]
    fn a_ring_counts_as_every_key_in_the_logic() {
        let d: Data = Data::load().unwrap();
        let p: Plan = plan(&with(&[(SMALL, Value::s("keysanity")), (MODE, Value::s("count"))])).unwrap();
        let w: World = crate::slice::logic::world_with(&d, &p.logic()).unwrap();
        let mut s: crate::search::Search = crate::search::Search::new(&w);
        let k: ItemId = w.item("Small Key (Fire Temple)").unwrap();
        let g: ItemId = w.item("Small Key Ring (Fire Temple)").unwrap();
        assert_eq!(s.cnt[k], 0);
        s.add(g, 1);
        assert_eq!((s.cnt[g], s.cnt[k]), (1, 8));
        s.remove(g);
        assert_eq!((s.cnt[g], s.cnt[k]), (0, 0));
    }
}
