use crate::difficulty::gate_plan::{self, Change, Term};
use crate::difficulty::swap_mix::Mix;
use crate::difficulty::swap_plando as sp;
use crate::error::{Error as E, Res};
use crate::logic_json::Json;
use crate::world::Spec;

pub const SPOTS: &[&str] = &["locations", "events"];
pub const EXITS: &str = "exits";

fn and(rule: &mut Json, term: &str, what: &str) -> Res<()> {
    let Json::Str(old) = rule else {
        return Err(E::Msg(format!("enemy rules: the rule of {what} is not text")));
    };
    *old = format!("({}) and ({term})", old.trim());
    Ok(())
}

fn put(files: &mut [Json], from: Option<&str>, name: &str, term: &str) -> Res<usize> {
    let mut n: usize = 0;
    for f in files.iter_mut() {
        let Json::Arr(regions) = f else {
            continue;
        };
        for reg in regions.iter_mut() {
            let Json::Obj(fields) = reg else {
                continue;
            };
            let here: bool = from.is_none_or(|x| fields.iter().any(|(k, v)| k == "region_name" && v.as_str() == Some(x)));
            if !here {
                continue;
            }
            for (k, v) in fields.iter_mut() {
                let wanted: bool = if from.is_some() { k == EXITS } else { SPOTS.contains(&k.as_str()) };
                let Json::Obj(rows) = v else {
                    continue;
                };
                if !wanted {
                    continue;
                }
                for (row, rule) in rows.iter_mut() {
                    if row == name {
                        and(rule, term, name)?;
                        n += 1;
                    }
                }
            }
        }
    }
    Ok(n)
}

pub fn apply(files: &mut [Json], terms: &[Term]) -> Res<usize> {
    let mut done: usize = 0;
    for t in terms {
        for l in &t.locations {
            match put(files, None, l, &t.term)? {
                1 => done += 1,
                n => return Err(E::Msg(format!("enemy rules: {l} matched {n} logic locations instead of one"))),
            }
        }
        for (a, b) in &t.exits {
            match put(files, Some(a), b, &t.term)? {
                1 => done += 1,
                n => return Err(E::Msg(format!("enemy rules: the exit {a} -> {b} matched {n} times instead of once"))),
            }
        }
    }
    Ok(done)
}

pub fn patch(s: &mut Spec, seed: &str) -> Res<Vec<Change>> {
    patch_for(s, seed, crate::difficulty::swap::Mode::Logic)
}

pub fn patch_for(s: &mut Spec, seed: &str, m: crate::difficulty::swap::Mode) -> Res<Vec<Change>> {
    patch_mixed(s, seed, m, Mix::Random, false)
}

pub fn patch_mixed(s: &mut Spec, seed: &str, m: crate::difficulty::swap::Mode, draw: Mix, every: bool) -> Res<Vec<Change>> {
    let changes: Vec<Change> = gate_plan::plan_every(seed, m, draw, every)?;
    apply(&mut s.regions, &gate_plan::terms_at(&changes, m == crate::difficulty::swap::Mode::All, every)?)?;
    Ok(changes)
}

pub fn patch_with(s: &mut Spec, seed: &str, m: crate::difficulty::swap::Mode, draw: Mix, every: bool, forced: &[Change]) -> Res<Vec<Change>> {
    let base: Vec<Change> = if m.gated() { gate_plan::plan_every(seed, m, draw, every)? } else { Vec::new() };
    let all: Vec<Change> = sp::merged(base, forced);
    apply(&mut s.regions, &sp::terms(&sp::in_logic(all.clone(), forced, m == crate::difficulty::swap::Mode::All && every), m == crate::difficulty::swap::Mode::All, every, forced)?)?;
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gate_kills;
    use crate::logic_json::parse;

    const KILLS: [(&str, &str); 1] = [(crate::difficulty::kill_gen::KEY, crate::difficulty::kill_gen::ON)];

    fn files() -> Vec<Json> {
        vec![parse(r#"[{"region_name": "A", "locations": {"Chest": "True", "Pot": "True"}, "events": {"Gate Open": "is_adult"}, "exits": {"B": "Small_Key", "C": "True"}}, {"region_name": "B", "locations": {"Other": "True"}, "exits": {"C": "True"}}]"#).unwrap()]
    }

    fn rule(f: &[Json], region: &str, part: &str, name: &str) -> String {
        f[0].as_arr().unwrap().iter().find(|r| r.get("region_name").and_then(|x| x.as_str()) == Some(region)).unwrap().get(part).unwrap().get(name).unwrap().as_str().unwrap().to_string()
    }

    #[test]
    fn terms_are_anded_onto_locations_events_and_exits_and_nothing_else() {
        let mut f: Vec<Json> = files();
        let t: Term = Term { gate: "g".to_string(), term: "kill_wolfos and kill_redead".to_string(), locations: vec!["Chest".to_string(), "Gate Open".to_string()], exits: vec![("A".to_string(), "B".to_string())] };
        assert_eq!(apply(&mut f, &[t]).unwrap(), 3);
        assert_eq!(rule(&f, "A", "locations", "Chest"), "(True) and (kill_wolfos and kill_redead)");
        assert_eq!(rule(&f, "A", "events", "Gate Open"), "(is_adult) and (kill_wolfos and kill_redead)");
        assert_eq!(rule(&f, "A", "exits", "B"), "(Small_Key) and (kill_wolfos and kill_redead)");
        assert_eq!(rule(&f, "A", "locations", "Pot"), "True");
        assert_eq!(rule(&f, "A", "exits", "C"), "True");
        assert_eq!(rule(&f, "B", "exits", "C"), "True");
    }

    fn forced(d: &crate::slice::data::Data, over: &[(&str, &str)], gate: &str, kinds: &[&str]) -> Res<crate::world::World> {
        let mut with: Vec<(&str, &str)> = over.to_vec();
        with.extend(KILLS);
        let mut s: Spec = crate::slice::logic::spec(d, &with)?;
        let changes: Vec<Change> = kinds.iter().map(|k| Change { gate: gate.to_string(), map: String::new(), room: None, hash: 0, from: String::new(), to: k.to_string() }).collect();
        apply(&mut s.regions, &gate_plan::terms_in(&changes, true)?)?;
        crate::slice::logic::world_from(s)
    }

    fn vanilla_without(w: &crate::world::World, d: &crate::slice::data::Data, gone: &[&str]) -> crate::world::Placement {
        let mut p: crate::world::Placement = crate::slice::fill::vanilla_place(w, d).unwrap();
        let g: Vec<crate::logic_items::ItemId> = gone.iter().map(|n| w.item(n).unwrap()).collect();
        let f: crate::logic_items::ItemId = w.item("Rupees (5)").unwrap();
        for l in &w.real {
            if p.get(*l).is_some_and(|i| g.contains(&i)) {
                p.put(*l, f);
            }
        }
        p
    }

    #[test]
    fn every_reviewed_gate_finds_each_of_its_logic_spots_once_and_the_world_still_builds() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_data::rules().unwrap();
        let pool: Vec<&str> = gate_kills::pool();
        let mut spots: usize = 0;
        for r in rules.iter().filter(|r| r.swap) {
            let w: crate::world::World = forced(&d, &[], &r.id, &pool).unwrap_or_else(|e| panic!("{}: {e}", r.id));
            for l in &r.locations {
                assert!(w.loc(l).is_some(), "{}: {l}", r.id);
            }
            spots += r.locations.len() + r.exits.len() + r.entries.len();
        }
        println!("reviewed gates open to swaps: {}, logic spots they guard: {spots}", rules.iter().filter(|r| r.swap).count());
        assert!(spots >= 8);
    }

    #[test]
    fn every_row_derived_from_the_gates_data_finds_each_of_its_logic_spots_once_and_the_world_still_builds() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_derive::rules_for(true).unwrap();
        let mut spots: usize = 0;
        for r in rules.iter().filter(|r| r.evidence == crate::difficulty::gate_derive::EVIDENCE && !crate::difficulty::gate_derive::guards_nothing(r)) {
            let mut s: Spec = crate::slice::logic::spec(&d, &KILLS).unwrap();
            let changes: Vec<Change> = vec![Change { gate: r.id.clone(), map: String::new(), room: None, hash: 0, from: String::new(), to: "Enemy_Gibdo".to_string() }];
            let n: usize = apply(&mut s.regions, &gate_plan::terms_at(&changes, true, true).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", r.id));
            assert_eq!(n, r.locations.len() + r.exits.len() + r.entries.len(), "{}", r.id);
            crate::slice::logic::world_from(s).unwrap_or_else(|e| panic!("{}: {e}", r.id));
            spots += n;
        }
        println!("rows derived from the gates data that name a logic spot: spots {spots}");
        assert!(spots >= 10);
        let old: Vec<Term> = gate_plan::terms_at(&[Change { gate: "GerudoFortress_Adult/GerudoFortress_Common_Level_CarpenterSet_01_7087".to_string(), map: String::new(), room: None, hash: 0, from: String::new(), to: "Enemy_Gibdo".to_string() }], true, false).unwrap();
        assert!(old.is_empty(), "the older scopes read the hand rows only");
    }

    #[test]
    fn a_guarded_chest_is_out_of_reach_without_what_kills_the_new_kind_and_in_reach_with_it() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let open: &[(&str, &str)] = &[("open_forest", "open")];
        let gate: &str = "InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_09_Prefab_32ab";
        let chest: &str = "Jabu Jabus Belly Boomerang Chest";
        let reach = |w: &crate::world::World, gone: &[&str]| -> bool { crate::search::explore(w, &vanilla_without(w, &d, gone), &[]).loc_access(w.loc(chest).unwrap()) };
        let plain: crate::world::World = crate::slice::logic::world_with(&d, open).unwrap();
        let stalfos: crate::world::World = forced(&d, open, gate, &["Enemy_Stalfos"]).unwrap();
        let redead: crate::world::World = forced(&d, open, gate, &["Enemy_ReDead"]).unwrap();
        let unarmed: &[&str] = &["Kokiri Sword", "Dins Fire", "Song of Time"];
        let ways: Vec<&str> = gate_kills::ways("Enemy_Stalfos");
        assert!(ways.contains(&"sword") && !["stick", "slingshot", "boomerang", "bomb"].iter().any(|w| ways.contains(w)), "{ways:?}");
        assert!(reach(&plain, unarmed), "the unchanged room needs none of these");
        assert!(!reach(&stalfos, unarmed), "a Stalfos in the room needs the sword");
        assert!(reach(&stalfos, &["Dins Fire", "Song of Time"]), "the sword is enough");
        assert!(gate_kills::ways("Enemy_ReDead").contains(&"stick"));
        assert!(reach(&redead, unarmed), "a ReDead also dies by sticks");
    }

    #[test]
    fn a_kind_the_sword_does_not_kill_makes_the_logic_ask_a_child_for_what_does() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let open: &[(&str, &str)] = &[("open_forest", "open"), ("open_door_of_time", "open")];
        let gate: &str = "InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_09_Prefab_32ab";
        let chest: &str = "Jabu Jabus Belly Boomerang Chest";
        let reach = |w: &crate::world::World, gone: &[&str]| -> bool { crate::search::explore(w, &vanilla_without(w, &d, gone), &[]).loc_access(w.loc(chest).unwrap()) };
        assert!(!gate_kills::sword("Enemy_Beamos") && gate_kills::ways("Enemy_Beamos").contains(&"bomb"));
        let plain: crate::world::World = crate::slice::logic::world_with(&d, open).unwrap();
        assert!(reach(&plain, &["Bomb Bag"]), "the unchanged world reaches the chest without bombs");
        let beamos: crate::world::World = forced(&d, open, gate, &["Enemy_Beamos"]).unwrap();
        assert!(!reach(&beamos, &["Bomb Bag"]), "the Kokiri Sword alone does not beat it as a child");
        assert!(reach(&beamos, &["Kokiri Sword"]), "bombs are enough");
        assert!(gate_kills::sword("Enemy_Freezard_Fixed") && !gate_kills::of("Enemy_Freezard_Fixed").unwrap().place);
        let fams: std::collections::BTreeMap<String, Vec<&crate::difficulty::enemy_data::Kind>> = crate::difficulty::kill_gen::families(crate::difficulty::enemy_data::data().unwrap()).unwrap();
        let f: String = gate_plan::helper_of("Enemy_Freezard_Fixed").unwrap();
        assert!(crate::difficulty::kill_gen::rule(&f, &fams[&f]).unwrap().contains("has_sword"), "its sword boolean is true, so the Kokiri Sword is enough");
        let freezard: crate::world::World = forced(&d, open, gate, &["Enemy_Freezard_Fixed"]).unwrap();
        assert!(reach(&freezard, &["Dins Fire", "Song of Time"]));
    }

    #[test]
    fn a_beamos_in_the_first_ice_cavern_room_makes_the_rest_of_the_cavern_ask_an_adult_for_explosives() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let open: &[(&str, &str)] = &[("open_forest", "open"), ("open_door_of_time", "open")];
        let gate: &str = "IceCavern/IceCavern_Level_Room_01_Prefab_38f7";
        let chest: &str = "Ice Cavern Iron Boots Chest";
        let reach = |w: &crate::world::World, gone: &[&str]| -> bool { crate::search::explore(w, &vanilla_without(w, &d, gone), &[]).loc_access(w.loc(chest).unwrap()) };
        let plain: crate::world::World = crate::slice::logic::world_with(&d, open).unwrap();
        let beamos: crate::world::World = forced(&d, open, gate, &["Enemy_Beamos"]).unwrap();
        let stalfos: crate::world::World = forced(&d, open, gate, &["Enemy_Stalfos"]).unwrap();
        assert!(reach(&plain, &["Bomb Bag"]), "with the Door of Time open the unchanged cavern needs no bombs (closed, the Goron's Ruby already asks for them)");
        assert!(reach(&stalfos, &["Bomb Bag"]), "an adult beats a Stalfos with the Master Sword");
        assert!(!reach(&beamos, &["Bomb Bag"]), "a Beamos needs explosives even as an adult");
        assert!(reach(&beamos, &[]));
    }

    #[test]
    fn a_gated_way_in_keeps_the_player_out_of_a_room_that_locks() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let gate: &str = "FireTemple/FireTemple_Level_Room_15_Prefab_e334";
        let mut s: Spec = crate::slice::logic::spec(&d, &KILLS).unwrap();
        let before: String = format!("{:?}", s.regions);
        let ch: Change = Change { gate: gate.to_string(), map: String::new(), room: None, hash: 0, from: String::new(), to: "Enemy_Wolfos".to_string() };
        apply(&mut s.regions, &gate_plan::terms(&[ch]).unwrap()).unwrap();
        let after: String = format!("{:?}", s.regions);
        assert_eq!(after.matches("(can_kill_wolfos)").count(), 4, "three checks and the way in");
        assert!(!before.contains("(can_kill_wolfos)"));
        let lower: &Json = s.regions.iter().filter_map(|f| f.as_arr()).flatten().find(|r| r.get("region_name").and_then(|x| x.as_str()) == Some("Fire Temple Lower")).unwrap();
        assert!(lower.get("exits").unwrap().get("Fire Temple Lower Locked Door").unwrap().as_str().unwrap().ends_with("and (can_kill_wolfos)"));
    }

    #[test]
    fn fifty_seeds_put_each_changed_rooms_kill_terms_on_every_spot_it_guards() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_data::rules().unwrap();
        let mut rooms: usize = 0;
        for i in 0..50 {
            let mut s: Spec = crate::slice::logic::spec(&d, &KILLS).unwrap();
            let changes: Vec<Change> = patch(&mut s, &format!("terms{i}")).unwrap();
            let regions: Vec<&Json> = s.regions.iter().filter_map(|f| f.as_arr()).flatten().collect();
            let rule = |part: &[&str], from: Option<&str>, name: &str| -> String {
                regions.iter().filter(|r| from.is_none_or(|x| r.get("region_name").and_then(|v| v.as_str()) == Some(x))).filter_map(|r| part.iter().find_map(|p| r.get(p).and_then(|m| m.get(name)))).next().and_then(|v| v.as_str()).unwrap_or("").to_string()
            };
            for t in gate_plan::terms_of(&gate_plan::live(&crate::difficulty::gate_data::catalog().unwrap(), &rules, false), &changes) {
                rooms += 1;
                for l in &t.locations {
                    assert!(rule(SPOTS, None, l).contains(&format!("({})", t.term)), "{} {l}", t.gate);
                }
                for (a, b) in &t.exits {
                    assert!(rule(&[EXITS], Some(a), b).contains(&format!("({})", t.term)), "{} {a} -> {b}", t.gate);
                }
            }
            crate::slice::logic::world_from(s).unwrap();
        }
        println!("50 seeds: {rooms} changed rooms checked");
        assert!(rooms >= 50);
    }

    #[test]
    fn fifty_seeds_in_all_kinds_keep_every_ruled_room_beatable_and_put_its_terms_on_every_spot_it_guards() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_data::rules().unwrap();
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let (mut rooms, mut plain_won, mut loose): (usize, usize, usize) = (0, 0, 0);
        let mut by_mech: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for i in 0..50 {
            let seed: String = format!("allterms{i}");
            let mut s: Spec = crate::slice::logic::spec(&d, &KILLS).unwrap();
            let changes: Vec<Change> = patch_for(&mut s, &seed, crate::difficulty::swap::Mode::All).unwrap();
            let regions: Vec<&Json> = s.regions.iter().filter_map(|f| f.as_arr()).flatten().collect();
            let rule = |part: &[&str], from: Option<&str>, name: &str| -> String {
                regions.iter().filter(|r| from.is_none_or(|x| r.get("region_name").and_then(|v| v.as_str()) == Some(x))).filter_map(|r| part.iter().find_map(|p| r.get(p).and_then(|m| m.get(name)))).next().and_then(|v| v.as_str()).unwrap_or("").to_string()
            };
            for t in gate_plan::terms_of(&rules, &changes) {
                rooms += 1;
                let g: &crate::difficulty::gate_data::Gate = gates.iter().find(|g| g.id == t.gate).unwrap();
                *by_mech.entry(g.mech.clone()).or_insert(0) += 1;
                for l in &t.locations {
                    assert!(rule(SPOTS, None, l).contains(&format!("({})", t.term)), "{} {l}", t.gate);
                }
                for (a, b) in &t.exits {
                    assert!(rule(&[EXITS], Some(a), b).contains(&format!("({})", t.term)), "{} {a} -> {b}", t.gate);
                }
                let waited: Vec<u64> = g.foes.iter().filter(|f| gate_plan::waits_on(g, f)).map(|f| f.hash).collect();
                assert!(changes.iter().filter(|c| c.gate == t.gate).all(|c| waited.contains(&c.hash)), "{}: a change outside the foes the door waits on", t.gate);
                loose += changes.iter().filter(|c| c.gate == t.gate && !(gate_kills::of(&c.from).is_some() && gate_kills::of(&c.to).is_some() && gate_kills::covers(&c.from, &c.to))).count();
            }
            let w: crate::world::World = crate::slice::logic::world_from(s).unwrap();
            let plain: crate::world::World = crate::slice::logic::world_with(&d, &[]).unwrap();
            let won = |w: &crate::world::World| -> bool { crate::search::explore(w, &crate::slice::fill::vanilla_place(w, &d).unwrap(), &[]).won() };
            if won(&plain) {
                plain_won += 1;
                assert!(won(&w), "{seed}: beatable in the plain world but not under the All kinds kill rules");
            }
        }
        println!("50 seeds in All kinds: {rooms} changed rooms by mech {by_mech:?}, {loose} changes the cover would refuse, {plain_won} seeds checked for beatability");
        assert!(rooms > 50 && plain_won > 0 && loose > 0, "{rooms} rooms, {plain_won} won, {loose} loose");
        for m in ["counter", "simple"] {
            assert!(by_mech.get(m).is_some_and(|n| *n > 0), "no changed room of mech {m} in 50 seeds: {by_mech:?}");
        }
    }

    #[test]
    fn fifty_seeds_in_all_kinds_never_change_the_one_room_of_mech_typed_because_swap_keep_names_its_shadow_temple_gibdos() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let typed: Vec<&crate::difficulty::gate_data::Gate> = gates.iter().filter(|g| g.mech == "typed" && g.id.ends_with("Prefab_ff08")).collect();
        assert_eq!(typed.len(), 1);
        assert!(typed[0].foes.iter().all(|f| f.kind == "Enemy_Gibdo" && f.options.is_empty()));
        assert!(typed[0].id.contains("ShadowTemple") && crate::difficulty::swap::KEEP.contains(&("ShadowTemple", "Enemy_Gibdo")), "{}", typed[0].id);
        let mut n: usize = 0;
        for i in 0..50 {
            let mut s: Spec = crate::slice::logic::spec(&d, &KILLS).unwrap();
            let changes: Vec<Change> = patch_for(&mut s, &format!("allterms{i}"), crate::difficulty::swap::Mode::All).unwrap();
            n += changes.iter().filter(|c| c.gate == typed[0].id).count();
        }
        assert_eq!(n, 0, "a Gibdo room was changed");
    }

    #[test]
    fn a_rebuilt_seed_carries_the_kill_rules_only_with_the_logic_option() {
        use crate::slice::generate::{generate_data, GenOpts, Generated};
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let locs = |s: &crate::settings::Settings, seed: &str| -> (String, String) {
            let g: Generated = generate_data(&d, s, seed, &GenOpts::default()).unwrap();
            let (w, _): (crate::world::World, crate::world::Placement) = crate::slice::starts::rebuild(&d, &g.seed_file).unwrap();
            let p: crate::slice::support::Plan = crate::slice::support::plan(s).unwrap();
            let mut plain: crate::world::World = crate::slice::logic::world_with(&d, &p.logic()).unwrap();
            crate::slice::starts::add(&d, &p, &mut plain, seed).unwrap();
            (format!("{:?}", w.locs), format!("{:?}", plain.locs))
        };
        let mut on: crate::settings::Settings = crate::settings::Settings::default();
        on.set(crate::difficulty::RANDOMIZER, crate::settings::Value::s("logic")).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&on).unwrap();
        let (mut differ, mut termed): (usize, usize) = (0, 0);
        for i in 1..=20 {
            let seed: String = format!("rebuild-{i}");
            let (rebuilt, plain): (String, String) = locs(&on, &seed);
            let (_, ch): (crate::world::World, Vec<Change>) = crate::slice::generate::world_for(&d, &p, None, &seed, &[]).unwrap();
            let t: bool = !gate_plan::terms_at(&ch, false, p.difficulty.every).unwrap().is_empty();
            assert_eq!(rebuilt != plain, t, "{seed}: the rebuilt world differs from the plain one exactly when the plan carries a logic term");
            differ += usize::from(rebuilt != plain);
            termed += usize::from(t);
        }
        println!("REBUILD 20 Logic seeds: {differ} rebuilt worlds carry kill rules, {termed} plans carry a logic term");
        assert!(differ > 0, "the rebuilt world lost the kill rules");
        let (r0, p0): (String, String) = locs(&crate::settings::Settings::default(), "rebuild-1");
        assert_eq!(r0, p0, "with the option off a rebuild is the plain world");
    }

    #[test]
    fn every_exit_into_the_region_of_a_leavable_locking_row_is_one_of_its_entries() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_data::rules().unwrap();
        let derived: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_derive::rules().unwrap().into_iter().filter(crate::difficulty::gate_derive::from_data).collect();
        rules.extend(derived.iter().cloned());
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let s: Spec = crate::slice::logic::spec(&d, &KILLS).unwrap();
        let regions: Vec<&Json> = s.regions.iter().filter_map(|f| f.as_arr()).flatten().collect();
        let name = |r: &Json| -> String { r.get("region_name").and_then(|v| v.as_str()).unwrap_or("").to_string() };
        let (mut checked, mut from_data): (usize, usize) = (0, 0);
        let mut missing: Vec<String> = Vec::new();
        for r in &rules {
            let locking: bool = gates.iter().any(|g| g.id == r.id && g.locking);
            if !locking || r.entries.is_empty() {
                continue;
            }
            let mut own: Vec<String> = regions.iter().filter(|g| SPOTS.iter().any(|p| g.get(p).is_some_and(|m| r.locations.iter().any(|l| m.get(l).is_some())))).map(|g| name(g)).collect();
            if r.locations.is_empty() {
                own = r.entries.iter().map(|e| e.1.clone()).collect();
                own.dedup();
            }
            assert!(!own.is_empty(), "{}: no region holds the row's locations", r.id);
            from_data += usize::from(crate::difficulty::gate_derive::from_data(r));
            for g in &regions {
                let Some(Json::Obj(outs)) = g.get(EXITS) else {
                    continue;
                };
                for (to, _) in outs {
                    if own.contains(to) {
                        checked += 1;
                        if !r.entries.iter().any(|(a, b)| *a == name(g) && b == to) {
                            missing.push(format!("{}: the exit {} -> {to} leads into the room's region but is not in its entries", r.id, name(g)));
                        }
                    }
                }
            }
        }
        println!("{checked} exits into the regions of locking rows checked, {from_data} rows derived from data/gates.json");
        assert!(missing.is_empty(), "{missing:#?}");
        assert!(checked >= 4 && from_data >= 3, "{checked} {from_data}");
    }

    #[test]
    fn a_non_locking_row_open_to_swaps_guards_every_chest_its_gate_drives() {
        let rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_data::rules().unwrap();
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let mut checked: usize = 0;
        for r in rules.iter().filter(|r| r.swap) {
            let g: &crate::difficulty::gate_data::Gate = gates.iter().find(|g| g.id == r.id).unwrap();
            if g.locking {
                continue;
            }
            checked += 1;
            for c in &g.chests {
                assert!(r.locations.contains(c), "{} ({}): the chest {c} is joined to the gate but not guarded", g.id, g.mech);
            }
        }
        assert!(checked >= 10, "{checked}");
    }

    const SEEDS: usize = 50;

    fn preset_run(k: usize) {
        use crate::slice::generate::{generate_data, GenOpts, Generated};
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let all: Vec<crate::settings::presets::Preset> = crate::settings::presets::builtin().unwrap();
        assert_eq!(all.len(), 7, "add a part for the new built-in preset");
        let p: &crate::settings::presets::Preset = &all[k];
        let base: crate::settings::Settings = p.apply(&crate::settings::Settings::default()).unwrap();
        let with = |v: &str| -> crate::settings::Settings {
            let mut s: crate::settings::Settings = base.clone();
            s.set(crate::difficulty::RANDOMIZER, crate::settings::Value::s(v)).unwrap();
            s
        };
        let (logic, ground, any): (crate::settings::Settings, crate::settings::Settings, crate::settings::Settings) = (with("logic"), with("ground"), with("any"));
        let plan: crate::slice::support::Plan = crate::slice::support::plan(&logic).unwrap();
        let (mut differ, mut checked, mut rooms, mut items, mut moved, mut lost): (usize, usize, usize, usize, usize, usize) = (0, 0, 0, 0, 0, 0);
        for i in 0..SEEDS {
            let seed: String = format!("gate-{i}");
            let told: GenOpts = GenOpts { spoiler: true, ..GenOpts::default() };
            let g: Generated = generate_data(&d, &logic, &seed, &told).unwrap_or_else(|e| panic!("{} {seed}: {e}", p.id));
            assert!(!g.spheres.is_empty(), "{} {seed}: no playthrough", p.id);
            let changes: Vec<Change> = gate_plan::plan(&seed).unwrap();
            rooms += gate_plan::terms(&changes).unwrap().len();
            items += changes.iter().any(|c| gate_kills::of(&c.to).is_some_and(gate_kills::needs_items)) as usize;
            let won = |patched: bool| -> bool {
                let own: Option<crate::slice::data::Data> = crate::slice::generate::seed_data(&d, &plan, None).unwrap();
                let dd: &crate::slice::data::Data = own.as_ref().unwrap_or(&d);
                let mut s: Spec = crate::slice::logic::world_spec(dd, &plan.logic(), None, &crate::wallet_prices::priced(dd, &plan, &seed)).unwrap();
                if patched {
                    patch(&mut s, &seed).unwrap();
                }
                let mut w: crate::world::World = crate::slice::logic::world_from(s).unwrap();
                crate::slice::starts::add(dd, &plan, &mut w, &seed).unwrap();
                let mut pl: crate::world::Placement = crate::slice::fill::vanilla_place(&w, dd).unwrap();
                for (loc, item) in &g.seed_file.placements {
                    pl.put(w.loc(loc).unwrap(), w.item(item).unwrap());
                }
                crate::search::explore(&w, &pl, &[]).won()
            };
            moved += !g.seed_file.entrances.is_empty() as usize;
            if g.seed_file.entrances.is_empty() && !plan.shops.on() {
                if won(false) {
                    assert!(won(true), "{} {seed} is beatable in the plain world but not under the kill rules", p.id);
                    checked += 1;
                } else {
                    lost += 1;
                }
            }
            let off: Generated = generate_data(&d, &base, &seed, &told).unwrap();
            differ += (off.seed_file.placements != g.seed_file.placements) as usize;
            assert_ne!(off.seed_file.settings_string, g.seed_file.settings_string);
            if i < 4 {
                for other in [&ground, &any] {
                    let o: Generated = generate_data(&d, other, &seed, &told).unwrap();
                    assert_eq!((&off.seed_file.placements, &off.seed_file.entrances, &off.spheres), (&o.seed_file.placements, &o.seed_file.entrances, &o.spheres), "{} {seed}", p.id);
                }
            }
        }
        assert_eq!(lost, 0, "{}: seeds the generator wins but the replay does not", p.id);
        assert!(checked > 0 || plan.shops.on() || moved == SEEDS, "{}: no seed was replayed", p.id);
        println!("{}: {SEEDS} seeds generated with the logic option (each with a playthrough in the patched world), {checked} also replayed in a rebuilt world ({moved} skipped for entrances, {lost} not won in the plain world, shops on {}), {rooms} changed rooms, {items} seeds with a kind that needs items even as an adult, {differ} of {SEEDS} seeds place items differently from the option off; 4 seeds identical at off, Same ground and Any kind", p.id, plan.shops.on());
    }

    parts!(preset_run, preset_0_is_beatable_with_the_logic_option = 0, preset_1_is_beatable_with_the_logic_option = 1, preset_2_is_beatable_with_the_logic_option = 2, preset_3_is_beatable_with_the_logic_option = 3, preset_4_is_beatable_with_the_logic_option = 4, preset_5_is_beatable_with_the_logic_option = 5, preset_6_is_beatable_with_the_logic_option = 6);

    #[test]
    fn a_name_that_is_missing_or_double_is_refused() {
        let term = |l: &str, e: (&str, &str)| -> Term { Term { gate: "g".to_string(), term: "kill_wolfos".to_string(), locations: vec![l.to_string()], exits: vec![(e.0.to_string(), e.1.to_string())] } };
        assert!(apply(&mut files(), &[term("Nowhere", ("A", "B"))]).is_err());
        assert!(apply(&mut files(), &[term("Chest", ("B", "A"))]).is_err());
        let mut twice: Vec<Json> = files();
        twice.extend(files());
        assert!(apply(&mut twice, &[term("Chest", ("A", "B"))]).is_err());
        assert!(apply(&mut files(), &[]).unwrap() == 0);
    }
}
