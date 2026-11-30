use std::collections::{BTreeMap as BM, BTreeSet as BS};

use ootrr_core::byml::Node;
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;

use crate::diff::{Docs, KINDS, hash_of};
use crate::library::{Library, age};
use crate::maps::Def;
use crate::mods::Mod;
use crate::names::{Entry, RETIRED};
use crate::need::Logic;
use crate::search::{label_of, map_of};

#[derive(Default)]
struct Check {
    hashes: BS<String>,
    keepers: BS<String>,
    files: BS<String>,
    kinds: BS<String>,
}

struct Seen {
    map: String,
    hashes: BM<String, String>,
    names: BM<String, usize>,
}

struct Row {
    twin: Vec<String>,
    other: BS<String>,
    told: BS<String>,
    has: Vec<String>,
    not: Vec<String>,
    name: String,
}

type Groups = BM<(String, &'static str), Vec<String>>;

fn groups(defs: &[Def]) -> Groups {
    let mut out: Groups = BM::new();
    for d in defs.iter().filter(|d| !age(&d.base).is_empty()) {
        out.entry((d.area.clone(), age(&d.base))).or_default().push(d.base.clone());
    }
    out.retain(|_, m| m.len() > 1);
    out
}

fn checks(entries: &[Entry], logic: &Logic) -> BM<String, Check> {
    let mut out: BM<String, Check> = BM::new();
    for e in entries.iter().filter(|e| !e.unmatched && e.note != RETIRED) {
        let c: &mut Check = out.entry(label_of(e, logic)).or_default();
        c.hashes.extend(e.hashes.iter().cloned());
        c.keepers.extend(e.keepers.iter().cloned());
        c.files.extend(e.files.iter().map(|r| map_of(r).to_string()));
        c.kinds.insert(e.kind.clone());
    }
    for n in logic.names() {
        out.entry(n.clone()).or_default();
    }
    out
}

impl Check {
    fn on(&self, s: &Seen) -> bool {
        self.hashes.iter().any(|h| s.hashes.contains_key(h)) || (self.files.contains(&s.map) && self.keepers.iter().any(|k| s.names.contains_key(k)))
    }

    fn twin(&self, has: &Seen, not: &Seen) -> bool {
        self.hashes.iter().filter_map(|h| has.hashes.get(h)).any(|n| !n.is_empty() && has.names.get(n) == Some(&1) && not.names.contains_key(n))
    }
}

fn read(lib: &mut Library, d: &Def, m: Option<&Mod>) -> Res<Seen> {
    let mut s: Seen = Seen { map: d.base.clone(), hashes: BM::new(), names: BM::new() };
    let own: Docs = match m {
        Some(m) => m.docs(d, &mut lib.fs)?,
        None => [None, None],
    };
    for (k, o) in KINDS.into_iter().zip(own) {
        let doc: Node = match o {
            Some(n) => n,
            None => lib.fs.view(&d.banc_rel(k))?,
        };
        for a in doc.get("Actors").and_then(Node::as_arr).unwrap_or(&[]) {
            let name: &str = a.get("Gyaml").and_then(Node::as_str).unwrap_or("");
            s.hashes.extend(hash_of(a).map(|h| (h.to_string(), name.to_string())));
            *s.names.entry(name.to_string()).or_default() += 1;
        }
    }
    Ok(s)
}

fn texts<'a>(v: impl IntoIterator<Item = &'a String>) -> Json {
    Json::strs(v.into_iter().map(String::as_str))
}

pub fn all(lib: &mut Library, pick: Option<usize>, entries: &[Entry], logic: &Logic) -> Res<Json> {
    let m: Option<Mod> = match pick {
        Some(i) => Some(lib.mods.get(i).cloned().ok_or_else(|| Error::Msg(format!("no mod has the number {i}")))?),
        None => None,
    };
    let defs: Vec<Def> = lib.defs.iter().filter(|d| !d.variant).cloned().collect();
    let (mut seen, mut unread): (Vec<Seen>, BM<String, String>) = (Vec::new(), BM::new());
    for d in &defs {
        match read(lib, d, m.as_ref()) {
            Ok(s) => seen.push(s),
            Err(e) => {
                unread.insert(d.base.clone(), e.to_string());
            }
        }
    }
    let checks: BM<String, Check> = checks(entries, logic);
    let none: usize = checks.values().filter(|c| !seen.iter().any(|s| c.on(s))).count();
    let (mut rows, mut odd, mut sets): (Vec<Row>, Vec<Json>, Vec<Json>) = (Vec::new(), Vec::new(), Vec::new());
    for ((area, age), maps) in groups(&defs) {
        let whole: bool = !maps.iter().any(|n| unread.contains_key(n));
        sets.push(Json::obj().with("area", area.as_str().into()).with("age", age.into()).with("maps", texts(&maps)).with("read", whole.into()));
        if !whole {
            continue;
        }
        for (n, c) in &checks {
            let here: Vec<&Seen> = seen.iter().filter(|s| maps.contains(&s.map)).collect();
            let at: BM<&String, bool> = here.iter().map(|s| (&s.map, c.on(s))).collect();
            if !at.values().any(|x| *x) {
                odd.extend(c.files.iter().filter(|f| !c.hashes.is_empty() && maps.contains(f)).map(|f| (n, f, true)).map(apart));
                continue;
            }
            odd.extend(at.iter().filter(|(k, on)| !c.files.is_empty() && **on != c.files.contains(**k)).map(|(k, on)| apart((n, k, !on))));
            if at.values().all(|x| *x) {
                continue;
            }
            let side = |on: bool| at.iter().filter(|x| *x.1 == on).map(|x| x.0.to_string()).collect::<Vec<String>>();
            let other: BS<String> = seen.iter().filter(|s| !maps.contains(&s.map) && c.on(s)).map(|s| s.map.clone()).collect();
            let twin: Vec<String> = here.iter().filter(|s| !c.on(s) && here.iter().any(|h| c.on(h) && c.twin(h, s))).map(|s| s.map.clone()).collect();
            rows.push(Row { twin, other, told: logic.told(n), has: side(true), not: side(false), name: n.clone() });
        }
    }
    rows.sort_by(|a, b| (!a.other.is_empty(), !a.told.is_empty(), !a.twin.is_empty(), &a.has, &a.name).cmp(&(!b.other.is_empty(), !b.told.is_empty(), !b.twin.is_empty(), &b.has, &b.name)));
    let out: Vec<Json> = rows
        .iter()
        .map(|r| {
            Json::obj()
                .with("n", r.name.as_str().into())
                .with("area", logic.area(&r.name).unwrap_or("").into())
                .with("k", texts(&checks[&r.name].kinds))
                .with("has", texts(&r.has))
                .with("not", texts(&r.not))
                .with("other", texts(&r.other))
                .with("twin", texts(&r.twin))
                .with("told", texts(&r.told))
                .with("l", Json::Arr(logic.paths(&r.name)))
        })
        .collect();
    let lost: Vec<String> = unread.iter().map(|(k, e)| format!("{k}: {e}")).collect();
    Ok(Json::obj()
        .with("rows", Json::Arr(out))
        .with("groups", Json::Arr(sets))
        .with("odd", Json::Arr(odd))
        .with("none", Json::Int(none as i64))
        .with("checks", Json::Int(checks.len() as i64))
        .with("unread", texts(&lost)))
}

fn apart((n, map, named): (&String, &String, bool)) -> Json {
    Json::obj().with("n", n.as_str().into()).with("map", map.as_str().into()).with("named", named.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::Actors;
    use crate::files::Files;
    use crate::names::Names;
    use ootrr_core::byml::Byml;
    use ootrr_core::zs::compress_raw;
    use std::path::{Path as P, PathBuf as PB};

    const OLD: &str = "Town_Adult";
    const NEW: &str = "Town_Adult_After";
    const KID: &str = "Town_Child";

    struct Game(PB);

    impl Game {
        fn new(n: &str) -> Game {
            let d: PB = std::env::temp_dir().join(format!("ootrr-map-versions-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Game(d)
        }

        fn put(&self, side: &str, map: &str, actors: &[(&str, u64)]) {
            for (k, part) in KINDS.into_iter().zip([actors, &[]]) {
                let list: Vec<Node> = part.iter().map(|(n, h)| Node::Map(vec![("Gyaml".into(), Node::Str(n.to_string())), ("Hash".into(), Node::U64(*h))])).collect();
                let b: Byml = Byml { root: Node::Map(vec![("Actors".into(), Node::Arr(list))]), version: 7, big: false };
                let at: PB = self.0.join(side).join(format!("Banc/Town/{map}_{k}.bcett.byml.zs"));
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(at, compress_raw(&b.write().unwrap(), None).unwrap()).unwrap();
            }
        }

        fn ask(&self, maps: &[&str], entries: &[Entry], pick: Option<usize>) -> Json {
            let def = |b: &&str| Def { base: b.to_string(), area: "Town".into(), body: b.to_string(), tiles: BS::new(), variant: false };
            let mods: Vec<Mod> = vec![Mod { name: "m".into(), root: self.0.join("mod") }];
            let mut lib: Library = Library { fs: crate::files::tests::folder(&self.0.join("game")), defs: maps.iter().map(def).collect(), mods, actors: Actors::default() };
            all(&mut lib, pick, entries, &Logic::default()).unwrap()
        }
    }

    impl Drop for Game {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pot(n: &str, refs: &[(u64, &str)]) -> Entry {
        let files: Vec<String> = refs.iter().map(|r| format!("Banc/Town/{}_Static.bcett.byml.zs", r.1)).collect();
        Entry { file: "pots_remake.json", name: n.into(), kind: "pot".into(), hashes: refs.iter().map(|r| r.0.to_string()).collect(), files, ..Entry::default() }
    }

    fn list(j: &Json, k: &str) -> Vec<String> {
        j.get(k).and_then(Json::as_arr).unwrap().iter().map(|m| m.as_str().unwrap().to_string()).collect()
    }

    fn rows(j: &Json) -> BM<String, (Vec<String>, Vec<String>, Vec<String>)> {
        let n = |r: &Json| r.get("n").and_then(Json::as_str).unwrap().to_string();
        j.get("rows").and_then(Json::as_arr).unwrap().iter().map(|r| (n(r), (list(r, "has"), list(r, "not"), list(r, "other")))).collect()
    }

    fn count(j: &Json, k: &str) -> usize {
        j.get(k).and_then(Json::as_arr).unwrap().len()
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_check_in_one_version_only_is_listed() {
        let g: Game = Game::new("one");
        g.put("game", OLD, &[("Obj_Pot", 1), ("Obj_Pot", 2), ("Obj_Pot", 3), ("Obj_Pot", 5)]);
        g.put("game", NEW, &[("Obj_Pot", 2), ("Obj_Pot", 4)]);
        g.put("game", KID, &[("Obj_Pot", 6)]);
        let e: [Entry; 4] = [pot("only", &[(1, OLD)]), pot("both", &[(2, OLD), (2, NEW)]), pot("two hashes", &[(3, OLD), (4, NEW)]), pot("child's too", &[(5, OLD), (6, KID)])];
        let r: BM<String, (Vec<String>, Vec<String>, Vec<String>)> = rows(&g.ask(&[OLD, NEW, KID], &e, None));
        let want = |other: &[&str]| (strs(&[OLD]), strs(&[NEW]), strs(other));
        assert_eq!(r, BM::from([("only".to_string(), want(&[])), ("child's too".to_string(), want(&[KID]))]));
        let names: Vec<String> = g.ask(&[OLD, NEW, KID], &e, None).get("rows").and_then(Json::as_arr).unwrap().iter().map(|r| r.get("n").and_then(Json::as_str).unwrap().to_string()).collect();
        assert_eq!(names, ["only", "child's too"]);
    }

    #[test]
    fn a_map_with_no_other_version_or_no_age_lists_nothing() {
        let g: Game = Game::new("none");
        for (m, h) in [(OLD, 1), (KID, 2), ("Cave", 3), ("Keep", 4)] {
            g.put("game", m, &[("Obj_Pot", h)]);
        }
        let e: [Entry; 4] = [pot("a", &[(1, OLD)]), pot("b", &[(2, KID)]), pot("c", &[(3, "Cave")]), pot("d", &[(4, "Keep")])];
        let j: Json = g.ask(&[OLD, KID, "Cave", "Keep"], &e, None);
        assert_eq!((count(&j, "rows"), count(&j, "groups")), (0, 0));
    }

    #[test]
    fn a_third_version_is_one_more_the_check_is_in_or_not() {
        let g: Game = Game::new("three");
        let last: &str = "Town_Adult_Last";
        g.put("game", OLD, &[("Obj_Pot", 1), ("Obj_Pot", 2)]);
        g.put("game", NEW, &[("Obj_Pot", 1), ("Obj_Pot", 2)]);
        g.put("game", last, &[("Obj_Pot", 2)]);
        let r: BM<String, (Vec<String>, Vec<String>, Vec<String>)> = rows(&g.ask(&[OLD, NEW, last], &[pot("two of three", &[(1, OLD)]), pot("all", &[(2, OLD)])], None));
        assert_eq!(r, BM::from([("two of three".to_string(), (strs(&[OLD, NEW]), strs(&[last]), Vec::new()))]));
    }

    #[test]
    fn the_compared_mod_s_file_replaces_the_game_s() {
        let g: Game = Game::new("mod");
        g.put("game", OLD, &[("Obj_Pot", 1), ("Obj_Pot", 2)]);
        g.put("game", NEW, &[("Obj_Pot", 2)]);
        g.put("mod", NEW, &[("Obj_Pot", 1)]);
        let e: [Entry; 2] = [pot("added", &[(1, OLD), (1, NEW)]), pot("removed", &[(2, OLD), (2, NEW)])];
        let listed = |pick: Option<usize>| rows(&g.ask(&[OLD, NEW], &e, pick)).into_keys().collect::<Vec<String>>();
        assert_eq!(listed(None), ["added"]);
        assert_eq!(listed(Some(0)), ["removed"]);
    }

    #[test]
    fn where_the_data_and_the_files_disagree_is_told() {
        let g: Game = Game::new("odd");
        g.put("game", OLD, &[("Obj_Pot", 1), ("Obj_Pot", 2)]);
        g.put("game", NEW, &[("Obj_Pot", 1)]);
        let j: Json = g.ask(&[OLD, NEW], &[pot("not named", &[(1, OLD)]), pot("named", &[(2, OLD), (2, NEW)]), pot("nowhere", &[(9, NEW)])], None);
        let got: Vec<(String, String, bool)> = j.get("odd").and_then(Json::as_arr).unwrap().iter().map(|o| (o.get("n").and_then(Json::as_str).unwrap().to_string(), o.get("map").and_then(Json::as_str).unwrap().to_string(), o.get("named").and_then(Json::as_bool).unwrap())).collect();
        assert_eq!(got, [("named".to_string(), NEW.to_string(), true), ("not named".to_string(), NEW.to_string(), false), ("nowhere".to_string(), NEW.to_string(), true)]);
        assert_eq!(rows(&j).into_keys().collect::<Vec<String>>(), ["named"]);
        assert_eq!(j.get("none"), Some(&Json::Int(1)));
    }

    #[test]
    fn a_version_that_can_t_be_read_lists_nothing_and_says_so() {
        let g: Game = Game::new("unread");
        g.put("game", OLD, &[("Obj_Pot", 1)]);
        let j: Json = g.ask(&[OLD, NEW], &[pot("a", &[(1, OLD)])], None);
        assert_eq!((count(&j, "rows"), count(&j, "unread")), (0, 1));
        assert_eq!(j.get("groups").and_then(Json::as_arr).unwrap()[0].get("read").and_then(Json::as_bool), Some(false));
        let last: &str = "Town_Adult_Last";
        g.put("game", last, &[]);
        assert_eq!(count(&g.ask(&[OLD, NEW, last], &[pot("a", &[(1, OLD)])], None), "rows"), 0);
    }

    #[test]
    fn a_state_that_shares_its_map_s_files_is_no_version() {
        let g: Game = Game::new("state");
        g.put("game", OLD, &[("Obj_Pot", 1)]);
        let def = |b: &str, variant: bool| Def { base: b.to_string(), area: "Town".into(), body: OLD.into(), tiles: BS::new(), variant };
        let mut lib: Library = Library { fs: crate::files::tests::folder(&g.0.join("game")), defs: vec![def(OLD, false), def(NEW, true)], mods: Vec::new(), actors: Actors::default() };
        assert_eq!(count(&all(&mut lib, None, &[], &Logic::default()).unwrap(), "groups"), 0);
    }

    #[test]
    fn a_retired_row_is_no_check_and_a_keeper_counts_on_his_own_maps() {
        let g: Game = Game::new("kinds");
        g.put("game", OLD, &[("Obj_Pot", 1), ("Npc_Seller", 2)]);
        g.put("game", NEW, &[]);
        let shop: Entry = Entry { hashes: Vec::new(), keepers: vec!["Npc_Seller".into()], kind: "shop".into(), ..pot("Shop", &[(0, OLD)]) };
        let away: Entry = Entry { name: "Far Shop".into(), files: vec!["Banc/X/Y_Static.bcett.byml.zs".into()], ..shop.clone() };
        let gone: Entry = Entry { note: RETIRED.into(), ..pot("gone", &[(1, OLD)]) };
        assert_eq!(rows(&g.ask(&[OLD, NEW], &[shop, away, gone], None)).into_keys().collect::<Vec<String>>(), ["Shop"]);
    }

    #[test]
    fn a_lone_actor_s_namesake_in_the_other_version_is_told() {
        let g: Game = Game::new("twin");
        g.put("game", OLD, &[("Npc_King", 1), ("Obj_Pot", 2), ("Obj_Pot", 3), ("Npc_Cook", 5)]);
        g.put("game", NEW, &[("Npc_King", 4), ("Obj_Pot", 6)]);
        let j: Json = g.ask(&[OLD, NEW], &[pot("cook", &[(5, OLD)]), pot("a king", &[(1, OLD)]), pot("pot", &[(2, OLD)])], None);
        let got: Vec<(String, Vec<String>)> = j.get("rows").and_then(Json::as_arr).unwrap().iter().map(|r| (r.get("n").and_then(Json::as_str).unwrap().to_string(), list(r, "twin"))).collect();
        assert_eq!(got, [("cook".to_string(), Vec::new()), ("pot".to_string(), Vec::new()), ("a king".to_string(), strs(&[NEW]))]);
    }

    #[test]
    fn a_tracker_row_s_one_map_is_not_held_against_the_files() {
        let g: Game = Game::new("home");
        g.put("game", OLD, &[("Npc_King", 1)]);
        g.put("game", NEW, &[("Npc_King", 1)]);
        let e: Entry = Entry { files: Vec::new(), map: OLD.into(), ..pot("king", &[(1, OLD)]) };
        assert_eq!(count(&g.ask(&[OLD, NEW], &[e], None), "odd"), 0);
    }

    #[test]
    fn a_mod_that_is_not_there_is_refused() {
        let g: Game = Game::new("pick");
        g.put("game", OLD, &[]);
        let mut lib: Library = Library { fs: crate::files::tests::folder(&g.0.join("game")), defs: Vec::new(), mods: Vec::new(), actors: Actors::default() };
        assert!(all(&mut lib, Some(0), &[], &Logic::default()).is_err());
        assert!(all(&mut lib, None, &[], &Logic::default()).is_ok());
    }

    fn real() -> Option<(Json, Names)> {
        let root: String = std::env::var("OOTRR_ROMFS").ok()?;
        let n: Names = Names::load().unwrap();
        let mut lib: Library = Library::open(Files::folder(P::new(&root)).unwrap(), Vec::new()).unwrap();
        Some((all(&mut lib, None, &n.entries, &n.logic).unwrap(), n))
    }

    #[test]
    fn kakariko_s_checks_of_one_version_are_listed() {
        let Some((j, _)) = real() else {
            return;
        };
        let r: BM<String, (Vec<String>, Vec<String>, Vec<String>)> = rows(&j);
        let pots = |n: &str, k: usize| (1..=k).map(|i| format!("{n} {i}")).collect::<Vec<String>>();
        for n in pots("Kak Backyard Adult Remake Pot", 4).into_iter().chain(pots("Kakariko Village Adult Remake Pot", 16)).chain(pots("Kak Adult Grass", 1)) {
            let (has, not, other): &(Vec<String>, Vec<String>, Vec<String>) = r.get(&n).unwrap_or_else(|| panic!("{n}"));
            assert_eq!((has.len(), not.len(), other.len()), (1, 1, 0), "{n}");
        }
        for n in pots("ZD Pot", 5) {
            assert_eq!(r[&n], (strs(&["ZoraDomain_Adult_Alternative"]), strs(&["ZoraDomain_Adult"]), strs(&["ZoraDomain_Child"])), "{n}");
        }
        assert!(!r.contains_key("Kak Windmill Roof Chest"));
        let order: Vec<&str> = j.get("rows").and_then(Json::as_arr).unwrap().iter().filter_map(|r| r.get("n").and_then(Json::as_str)).collect();
        let at = |n: &str| order.iter().position(|x| *x == n).unwrap();
        assert!(at("Kak Man on Roof") < at("Kak Anju Trade Pocket Cucco"));
        assert_eq!((count(&j, "groups"), count(&j, "unread"), count(&j, "odd")), (2, 0, 0));
    }

    #[test]
    #[ignore]
    fn print_the_list() {
        let Some((j, _)) = real() else {
            return;
        };
        for r in j.get("rows").and_then(Json::as_arr).unwrap() {
            let rule: Vec<&str> = r.get("l").and_then(Json::as_arr).unwrap().iter().filter_map(|p| p.get("rule").and_then(Json::as_str)).collect();
            println!("ROW {} | {} | {} | has {} | not {} | other {} | twin {} | told {} | {rule:?}", r.get("n").unwrap(), r.get("area").unwrap(), r.get("k").unwrap(), r.get("has").unwrap(), r.get("not").unwrap(), r.get("other").unwrap(), r.get("twin").unwrap(), r.get("told").unwrap());
        }
        for k in ["groups", "odd", "none", "checks", "unread"] {
            println!("{k}: {}", j.get(k).unwrap());
        }
    }
}
