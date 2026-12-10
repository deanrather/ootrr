use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::PathBuf as PB;

use super::*;
use crate::ainb::Input;
use crate::enemy_rando::data::{data, Death};
use crate::slice::silver_rooms::is_read;

fn real() -> Option<Romfs> {
    let p: PB = ootrr_game::test_romfs::path();
    if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(Romfs::open(&p).unwrap())
}

fn fixture() -> Ed {
    let mut d: Ed = data().unwrap().clone();
    for k in d.kinds.values_mut() {
        k.holds_item = Some(true);
        k.dies = Some(Death::Once);
    }
    let pass: BS<String> = d.placements.iter().filter(|p| p.source == Sr::Vanilla && p.scope == Sc::Enemy && crate::enemy_insanity::pick::passes(&d, p)).map(|p| p.id.clone()).collect();
    for p in d.placements.iter_mut().filter(|p| p.source == Sr::Vanilla && p.scope == Sc::Enemy && !pass.contains(&p.id)) {
        p.drop = None;
    }
    let mut by: BM<u64, String> = BM::new();
    for p in d.placements.iter_mut().filter(|p| pass.contains(&p.id)) {
        let Some(h) = p.hash else { continue };
        let n: usize = by.len() + 1;
        let name: String = by.entry(h).or_insert_with(|| format!("Fixture Enemy {n}")).clone();
        p.drop = Some(name);
    }
    d
}

fn locs(d: &Ed) -> Vec<String> {
    let v: BS<String> = d.placements.iter().filter_map(|p| p.drop.clone()).collect();
    v.into_iter().collect()
}

fn item(loc: &str) -> Item {
    Item { loc: loc.to_string(), item: "Rupees (5)".to_string(), actor: "Obj_Rupee_Blue".to_string() }
}

fn short(e: &str) -> String {
    let t: String = e.split(':').skip(1).collect::<Vec<&str>>().join(":");
    let t: &str = t.trim();
    for k in ["is in a dungeon room", "is in", "would move", "is steered by", "is not a query", "has no Dead", "nodes named", "has no", "already used"] {
        if t.contains(k) {
            return k.to_string();
        }
    }
    t.chars().take(60).collect()
}

fn census(rf: &mut Romfs, d: &Ed) -> (Vec<String>, BM<String, usize>) {
    let mut ok: Vec<String> = Vec::new();
    let mut why: BM<String, usize> = BM::new();
    for n in locs(d) {
        let mut edits: Vec<Edited> = Vec::new();
        match apply_with(rf, d, &[item(&n)], &mut edits, &Extra::default()) {
            Ok(_) => ok.push(n),
            Err(e) => {
                let hs: Vec<String> = members(d, &n).iter().filter_map(|p| p.hash).map(|h| format!("{h:016x}")).collect();
                eprintln!("enemy items refused: {} {e}", hs.join(","));
                *why.entry(short(&e.to_string())).or_insert(0) += 1
            }
        }
    }
    (ok, why)
}

fn group_of(y: &Byml, h: u64) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for g in y.root.get(crate::pot_slice::twin::place::GROUPS).and_then(|a| a.as_arr()).unwrap_or(&[]) {
        for r in g.get("References").and_then(|a| a.as_arr()).unwrap_or(&[]) {
            if r.get("Reference") == Some(&Node::U64(h)) {
                out.push((g.get("Logic").and_then(|v| v.as_str()).unwrap().to_string(), r.get("Id").and_then(|v| v.as_str()).unwrap().to_string()));
            }
        }
    }
    out
}

fn edited(edits: &[Edited], f: &str) -> Byml {
    Byml::parse(&edits.iter().find(|e| e.file == f).unwrap().bytes).unwrap()
}

#[test]
fn a_pair_member_that_fails_the_count_rule_gets_no_pickup_and_no_flag() {
    let e: Ed = crate::enemy_insanity::apply::tests::proven();
    let base: Pl = e.placements.iter().find(|p| p.source == Sr::Vanilla && p.scope == Sc::Enemy && p.can_be_swapped && p.drop.is_some() && p.region.is_some() && p.hash.is_some() && p.room.is_none()).unwrap().clone();
    let name: String = base.drop.clone().unwrap();
    let mut child: Pl = base.clone();
    child.id = format!("{}/c", base.id);
    let mut adult: Pl = base.clone();
    adult.id = format!("{}/a", base.id);
    adult.hash = base.hash.map(|h| h ^ 1);
    adult.item_spot = None;
    let mut d: Ed = e.clone();
    d.placements = vec![child.clone(), adult];
    assert!(crate::enemy_insanity::pick::passes(&d, &d.placements[0]) && !crate::enemy_insanity::pick::passes(&d, &d.placements[1]));
    let ms: Vec<&Pl> = members(&d, &name);
    assert_eq!(ms.iter().map(|p| p.id.as_str()).collect::<Vec<&str>>(), vec![child.id.as_str()]);
    let want: BS<String> = [flag(child.hash.unwrap())].into_iter().collect();
    assert_eq!(crate::enemy_insanity::check::flags_in(&d, &name), want);
}

#[test]
fn module_and_hash_names_are_our_own() {
    let (m, g): (String, String) = names(0x1a2b);
    assert_eq!(m, "Logic/Module/Gimmick_EnemyItem/Gimmick_EnemyItem_1a2b.logic.module.ain");
    assert_eq!(g, "Logic/Gimmick_EnemyItem_1a2b.logic.module.ainb");
    assert_eq!(file_of(&m).as_deref(), Some(g.as_str()));
    assert_ne!(pick_hash(7), crate::pot_slice::twin::pick_hash(7));
    assert_ne!(pick_hash(7), tell_hash(7));
    assert_ne!(pick_hash(7), tell_night_hash(7));
    assert_ne!(tell_hash(7), tell_night_hash(7));
    assert_eq!(pick_hash(7), pick_hash(7));
    assert_eq!(static_of("Banc/A/A_Child_Dynamic.bcett.byml.zs").as_deref(), Some("Banc/A/A_Child_Static.bcett.byml.zs"));
    assert_eq!(static_of("Banc/A/A_Child_Static.bcett.byml.zs").as_deref(), Some("Banc/A/A_Child_Static.bcett.byml.zs"));
    assert_eq!(static_of("Banc/A/A_Child.bcett.byml.zs"), None);
    assert!(in_file("1/A_Child_Static", "Banc/A/A_Child_Static.bcett.byml.zs") && !in_file("1/A_Adult_Static", "Banc/A/A_Child_Static.bcett.byml.zs") && in_file("1", "x"));
}

#[test]
fn nothing_to_give_changes_nothing() {
    let Some(mut rf) = real() else { return };
    let mut edits: Vec<Edited> = Vec::new();
    let p: Plan = apply(&mut rf, &[], &mut edits, &Extra::default()).unwrap();
    assert!(edits.is_empty() && p.spots.is_empty() && p.graphs.is_empty() && p.copies.is_empty() && p.note().is_none());
    let mut outs: Vec<Out> = Vec::new();
    stage(&mut rf, &std::env::temp_dir(), &mut outs, &p).unwrap();
    assert!(outs.is_empty());
    assert!(apply_with(&mut rf, &fixture(), &[item("Nowhere Enemy 1")], &mut edits, &Extra::default()).unwrap_err().to_string().contains("named by no"));
}

#[test]
fn each_enemy_with_an_item_spot_is_given_or_refused_for_a_stated_reason() {
    let Some(mut rf) = real() else { return };
    let d: Ed = fixture();
    let all: usize = locs(&d).len();
    let (ok, why): (Vec<String>, BM<String, usize>) = census(&mut rf, &d);
    eprintln!("enemy items: {} of {all} named spots can be given alone; refused: {why:?}", ok.len());
    assert_eq!(ok.len() + why.values().sum::<usize>(), all);
    assert!(ok.len() * 2 > all, "{} of {all}", ok.len());
}

#[test]
fn every_given_enemy_reveals_its_pickup_through_one_group_and_the_build_repeats() {
    let Some(mut rf) = real() else { return };
    let d: Ed = fixture();
    let (ok, _): (Vec<String>, BM<String, usize>) = census(&mut rf, &d);
    let items: Vec<Item> = ok.iter().map(|n| item(n)).collect();
    let mut edits: Vec<Edited> = Vec::new();
    let p: Plan = apply_with(&mut rf, &d, &items, &mut edits, &Extra::default()).unwrap();
    let work: PB = std::env::temp_dir().join(format!("ootrr_enemy_items_{}", std::process::id()));
    let mut outs: Vec<Out> = Vec::new();
    stage(&mut rf, &work, &mut outs, &p).unwrap();
    let mut again: Vec<Edited> = Vec::new();
    let q: Plan = apply_with(&mut rf, &d, &items, &mut again, &Extra::default()).unwrap();
    let mut outs2: Vec<Out> = Vec::new();
    stage(&mut rf, &work, &mut outs2, &q).unwrap();
    assert_eq!(edits.iter().map(|e| (&e.file, &e.bytes)).collect::<Vec<_>>(), again.iter().map(|e| (&e.file, &e.bytes)).collect::<Vec<_>>(), "the same items give the same map files");
    assert_eq!(outs.iter().map(|o| (&o.path, &o.z)).collect::<Vec<_>>(), outs2.iter().map(|o| (&o.path, &o.z)).collect::<Vec<_>>(), "and the same graphs");
    assert!(outs.iter().any(|o| o.path == REDEAD_DEATH));
    let graphs: BM<String, Vec<Member>> = outs.iter().filter(|o| o.path != REDEAD_DEATH).map(|o| (o.path.clone(), wired(&Ainb::parse(&o.z).unwrap()))).collect();
    for o in outs.iter().filter(|o| o.path != REDEAD_DEATH) {
        assert!(audit(&Ainb::parse(&o.z).unwrap()).is_empty(), "{}", o.path);
        assert!(!rf.has(&o.path).unwrap());
    }
    let mut files: BM<String, Byml> = BM::new();
    let (mut owned, mut moved, mut tells): (usize, usize, usize) = (0, 0, 0);
    for s in &p.spots {
        let y: &Byml = files.entry(s.file.clone()).or_insert_with(|| edited(&edits, &s.file));
        let pk: &Node = actors(y).iter().find(|a| hash_of(a) == Some(s.pick)).unwrap_or_else(|| panic!("{} has no pickup", s.loc));
        assert_eq!(pk.get(PRESENCE), Some(&before(&s.flag)), "{}", s.loc);
        assert_eq!(pk.get("Gyaml").and_then(|v| v.as_str()), Some("Obj_Rupee_Blue"));
        assert_eq!(pk.get("Dynamic").and_then(|x| x.get(MOTION)), Some(&Node::I32(PLAIN)));
        let at: [f32; 3] = crate::difficulty::ambush::vec3(pk, "Translate").unwrap();
        let want: [f64; 3] = d.placements.iter().find(|x| x.hash == Some(s.hash)).and_then(|x| x.item_spot).unwrap();
        assert!((at[0] - want[0] as f32).abs() < 1e-3 && (at[1] - want[1] as f32 - LIFT).abs() < 1e-3 && (at[2] - want[2] as f32).abs() < 1e-3, "{} {at:?} {want:?}", s.loc);
        assert!(actors(y).iter().any(|a| hash_of(a) == Some(s.hash)), "{} is not in {}", s.loc, s.file);
        let gs: Vec<(String, String)> = group_of(y, s.hash);
        assert_eq!(gs.len(), 1, "{} is in {} groups", s.loc, gs.len());
        let (module, enemy): (String, String) = gs[0].clone();
        let (pm, pick): (String, String) = group_of(y, s.pick).pop().unwrap_or_else(|| panic!("the pickup of {} is in no group", s.loc));
        assert_eq!(pm, module);
        assert!(module.contains(BASE), "{module}");
        let g: String = file_of(&module).unwrap();
        assert!(graphs[&g].contains(&Member { id: enemy, pick, flag: s.flag.clone() }), "{} {g}", s.loc);
        assert!(s.tell, "{}", s.loc);
        let dyn_file: String = dynamic_of(&s.file).unwrap();
        files.entry(dyn_file.clone()).or_insert_with(|| edited(&edits, &dyn_file));
        let dy: &Byml = &files[&dyn_file];
        let y: &Byml = &files[&s.file];
        let enemy_node: &Node = actors(y).iter().find(|a| hash_of(a) == Some(s.hash)).unwrap();
        let room: Option<&Node> = enemy_node.get("Dynamic").and_then(|d| d.get(ROOM));
        if room.is_some() {
            let t: &Node = actors(dy).iter().find(|a| hash_of(a) == Some(tell_hash(s.hash))).unwrap();
            assert_eq!((t.get("Gyaml").and_then(|v| v.as_str()), t.get(PRESENCE)), (Some(TELL_DUNGEON), Some(&before(&s.flag))));
            assert_eq!(t.get("Dynamic").and_then(|d| d.get(ROOM)), room);
            assert!(actors(y).iter().all(|a| hash_of(a) != Some(tell_hash(s.hash))));
            assert!(actors(dy).iter().all(|a| hash_of(a) != Some(tell_night_hash(s.hash))));
        } else {
            let t: &Node = actors(y).iter().find(|a| hash_of(a) == Some(tell_hash(s.hash))).unwrap();
            assert_eq!((t.get("Gyaml").and_then(|v| v.as_str()), t.get(PRESENCE)), (Some(TELL_DAY), Some(&before(&s.flag))));
            let tn: &Node = actors(dy).iter().find(|a| hash_of(a) == Some(tell_night_hash(s.hash))).unwrap();
            assert_eq!((tn.get("Gyaml").and_then(|v| v.as_str()), tn.get(PRESENCE)), (Some(TELL_NIGHT), Some(&before(&s.flag))));
        }
        owned += usize::from(s.owned);
        moved += usize::from(s.moved);
        tells += usize::from(s.tell);
    }
    for e in &edits {
        let y: Byml = Byml::parse(&e.bytes).unwrap();
        let mut hs: BS<u64> = BS::new();
        assert!(actors(&y).iter().filter_map(hash_of).all(|h| hs.insert(h)), "{} holds a hash twice", e.file);
    }
    eprintln!("enemy items: {} spots in {} files, {owned} owned ({} copies), {moved} moved, {tells} tells on {:?}, {} new graphs", p.spots.len(), p.maps().len(), p.copies.len(), p.tell_maps(), p.graphs.len());
    assert!(owned > 0 && owned < p.spots.len() && tells > 0);
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn an_owned_enemy_reveals_through_its_own_node_in_a_copy_of_its_room_graph() {
    let Some(mut rf) = real() else { return };
    let d: Ed = fixture();
    let (ok, _): (Vec<String>, BM<String, usize>) = census(&mut rf, &d);
    let mut n: usize = 0;
    for name in &ok {
        let mut edits: Vec<Edited> = Vec::new();
        let p: Plan = apply_with(&mut rf, &d, &[item(name)], &mut edits, &Extra::default()).unwrap();
        let Some(c) = p.copies.first() else { continue };
        let raw: Vec<u8> = rf.read(&c.from).unwrap();
        let out: Vec<u8> = adopt(&raw, &c.adds).unwrap();
        let (a, b): (Ainb, Ainb) = (Ainb::parse(&raw).unwrap(), Ainb::parse(&out).unwrap());
        assert_eq!(b.els.len(), a.els.len() + 2, "{name}");
        let m: &Member = &c.adds[0];
        let e: usize = node_named(&b, &m.id).unwrap();
        assert_eq!(e, node_named(&a, &m.id).unwrap(), "the enemy's node keeps its place");
        let dead: i16 = dead_of(&b, e).unwrap();
        assert!(is_read(&b, e, dead), "{name}");
        let pk: usize = node_named(&b, &m.pick).unwrap();
        let x: Input = b.input(BOOL, b.find_in(pk, BOOL, CREATE).unwrap()).unwrap();
        assert_eq!((x.src as usize, x.plug), (e, dead), "{name}");
        assert_eq!(wired(&b), c.adds);
        assert!(wired(&a).is_empty());
        assert!(adopt(&out, &c.adds).is_err(), "an enemy is adopted once");
        n += 1;
        if n >= 25 {
            break;
        }
    }
    eprintln!("enemy items: {n} owned enemies adopted one by one");
    assert!(n >= 5, "{n}");
}

#[test]
fn a_new_group_creates_each_enemy_and_its_pickup() {
    let Some(rf) = real() else { return };
    let t: Vec<u8> = rf.read(logic::GRAPH).unwrap();
    let ms: Vec<Member> = (0..CHUNK).map(|i| Member { id: format!("Enemy_Keese_{i:04x}"), pick: format!("Obj_Rupee_Blue_{i:04x}"), flag: crate::enemy_insanity::check::flag(i as u64) }).collect();
    let b: Ainb = Ainb::parse(&build(&t, &ms).unwrap()).unwrap();
    assert_eq!(b.els.len(), Ainb::parse(&t).unwrap().els.len() + 3 * CHUNK);
    assert_eq!(wired(&b), ms);
    for m in &ms {
        let e: usize = node_named(&b, &m.id).unwrap();
        let x: Input = b.input(BOOL, b.find_in(e, BOOL, CREATE).unwrap()).unwrap();
        assert!(x.src < 0 && x.val == 1u32.to_le_bytes().to_vec(), "{} is created by its group", m.id);
    }
    assert!(build(&t, &[ms[0].clone(), ms[0].clone()]).is_err());
}

#[test]
fn a_room_graph_another_step_copied_keeps_its_edit_when_an_enemy_joins_it() {
    let Some(mut rf) = real() else { return };
    let d: Ed = fixture();
    let (ok, _): (Vec<String>, BM<String, usize>) = census(&mut rf, &d);
    let mut found: Option<(String, String, Claim)> = None;
    for name in &ok {
        let p: Plan = apply_with(&mut rf, &d, &[item(name)], &mut Vec::new(), &Extra::default()).unwrap();
        let Some(s) = p.spots.first().filter(|s| s.owned && !s.moved) else { continue };
        let y: Byml = rf.read_byml(&s.file).unwrap();
        found = Some((name.clone(), s.file.clone(), claim(&y, s.hash).unwrap()));
        break;
    }
    let Some((name, file, c)) = found else { panic!("no given enemy is steered by a room group") };
    eprintln!("enemy items: {name} in group {:016x} ({}) of {file}", c.group, c.module);
    let mut y: Byml = rf.read_byml(&file).unwrap();
    let raw: Vec<u8> = rf.read_zs(&file).unwrap();
    let (m1, p1): (String, String) = logic::names(0x7777);
    extend(&mut y, c.group, &c.module, &m1, &[]).unwrap();
    let mut a: Ainb = Ainb::parse(&rf.read(&file_of(&c.module).unwrap()).unwrap()).unwrap();
    let marker: Member = Member { id: "Enemy_Marker_0001".to_string(), pick: "Obj_Rupee_Gold_0001".to_string(), flag: crate::enemy_insanity::check::flag(1) };
    let at: usize = enemy_node(&mut a, &marker.id).unwrap();
    logic::reveal(&mut a, at, &marker).unwrap();
    let mut outs: Vec<Out> = vec![Out { path: p1.clone(), old: 0, new: 0, z: a.write().unwrap() }];
    let mut edits: Vec<Edited> = vec![Edited { file: file.clone(), old_len: raw.len(), bytes: y.write().unwrap(), hits: Vec::new(), used: Vec::new(), hearts: Vec::new(), wraps: Vec::new(), touched: Vec::new() }];
    let p: Plan = apply_with(&mut rf, &d, &[item(&name)], &mut edits, &Extra::default()).unwrap();
    assert_eq!(p.copies.len(), 1);
    assert_eq!(p.copies[0].from, p1, "the enemy copy is made from the earlier copy");
    stage(&mut rf, &std::env::temp_dir(), &mut outs, &p).unwrap();
    let copied: &Out = outs.iter().find(|o| o.path == p.copies[0].path).unwrap();
    let got: Vec<Member> = wired(&Ainb::parse(&copied.z).unwrap());
    assert!(got.contains(&marker), "the earlier reveal is kept: {got:?}");
    assert!(p.copies[0].adds.iter().all(|m| got.contains(m)), "and the enemy's is added: {got:?}");
    let now: Byml = edited(&edits, &file);
    let g: Vec<(String, String)> = group_of(&now, p.spots[0].hash);
    assert_eq!(g.len(), 1);
    assert_eq!(file_of(&g[0].0).unwrap(), p.copies[0].path, "the group runs the copy with both");
}

#[test]
fn a_copy_is_made_from_the_graph_as_the_build_left_it() {
    let Some(mut rf) = real() else { return };
    let d: Ed = fixture();
    let (ok, _): (Vec<String>, BM<String, usize>) = census(&mut rf, &d);
    let name: String = ok.iter().find(|n| apply_with(&mut rf, &d, &[item(n)], &mut Vec::new(), &Extra::default()).unwrap().copies.len() == 1).cloned().unwrap();
    let p: Plan = apply_with(&mut rf, &d, &[item(&name)], &mut Vec::new(), &Extra::default()).unwrap();
    let c: &Copy = &p.copies[0];
    let mut a: Ainb = Ainb::parse(&rf.read(&c.from).unwrap()).unwrap();
    let marker: Member = Member { id: "Enemy_Marker_0001".to_string(), pick: "Obj_Rupee_Gold_0001".to_string(), flag: crate::enemy_insanity::check::flag(1) };
    let at: usize = enemy_node(&mut a, &marker.id).unwrap();
    logic::reveal(&mut a, at, &marker).unwrap();
    let work: PB = std::env::temp_dir().join(format!("ootrr_enemy_items_work_{}", std::process::id()));
    let local: PB = c.from.split('/').fold(work.clone(), |x, s| x.join(s));
    std::fs::create_dir_all(local.parent().unwrap()).unwrap();
    std::fs::write(&local, a.write().unwrap()).unwrap();
    let mut outs: Vec<Out> = Vec::new();
    stage(&mut rf, &work, &mut outs, &p).unwrap();
    let b: Ainb = Ainb::parse(&outs[0].z).unwrap();
    let got: Vec<Member> = wired(&b);
    assert!(got.contains(&marker) && got.contains(&c.adds[0]), "{got:?}");
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn every_steered_dungeon_placement_is_listed_in_gone_and_every_listed_one_is_steered() {
    let Some(mut rf) = real() else { return };
    let d: &Ed = data().unwrap();
    let mut edits: Vec<Edited> = Vec::new();
    let mut fs: Files = Files { all: files(&rf).unwrap(), edits: &mut edits, open: BM::new(), dirty: BS::new() };
    let mut steered: BS<u64> = BS::new();
    for p in d.placements.iter().filter(|p| p.source == Sr::Vanilla && p.scope == Sc::Enemy && p.can_be_swapped && p.room.is_some()) {
        let Some(h) = p.hash else { continue };
        let home: String = fs.home(&mut rf, p, h).unwrap();
        let stat: String = static_of(&home).unwrap();
        let owned: bool = claimed(&fs.get(&mut rf, &stat).unwrap().0, h);
        if owned {
            steered.insert(h);
            assert!(crate::enemy_insanity::gone::reason_of(p).is_some(), "{} ({h:016x}) is claimed in {stat} but not in gone.rs", p.id);
            assert!(!crate::enemy_insanity::pick::passes(d, p), "{} ({h:016x}) passed pick::passes despite being claimed", p.id);
        } else {
            assert_ne!(crate::enemy_insanity::gone::reason_of(p), Some(crate::enemy_insanity::gone::DUNGEON_STEERED), "{} ({h:016x}) is listed as DUNGEON_STEERED but not claimed", p.id);
        }
    }
    for (n, h, r) in crate::enemy_insanity::gone::DUNGEON_GONE {
        assert_eq!(r, crate::enemy_insanity::gone::DUNGEON_STEERED);
        assert!(steered.contains(&h), "{n:?} ({h:016x}) is in DUNGEON_GONE but not claimed in RomFS");
    }
}

#[test]
fn an_owned_dungeon_room_enemy_is_refused_at_build_time() {
    let Some(mut rf) = real() else { return };
    let d: Ed = fixture();
    let p: &Pl = d.placements.iter().find(|p| p.source == Sr::Vanilla && p.scope == Sc::Enemy && p.room.is_some() && p.drop.is_some() && p.hash.is_some()).unwrap();
    let h: u64 = p.hash.unwrap();
    let name: &str = p.drop.as_deref().unwrap();
    let mut edits: Vec<Edited> = Vec::new();
    let (stat, raw, mut y): (String, Vec<u8>, Byml) = {
        let mut fs: Files = Files { all: files(&rf).unwrap(), edits: &mut edits, open: BM::new(), dirty: BS::new() };
        let home: String = fs.home(&mut rf, p, h).unwrap();
        let stat: String = static_of(&home).unwrap();
        let (y, raw): &(Byml, Vec<u8>) = fs.get(&mut rf, &stat).unwrap();
        (stat, raw.clone(), y.clone())
    };
    assert!(!claimed(&y, h));
    group(&mut y, 0xdead_beef_cafe_0001, "Logic/Module/Dummy.logic.module.ain", &[("Enemy_Dummy_0001".to_string(), h)]).unwrap();
    assert!(claimed(&y, h));
    edits.push(Edited { file: stat, old_len: raw.len(), bytes: y.write().unwrap(), hits: Vec::new(), used: Vec::new(), hearts: Vec::new(), wraps: Vec::new(), touched: Vec::new() });
    let err: String = apply_with(&mut rf, &d, &[item(name)], &mut edits, &Extra::default()).unwrap_err().to_string();
    assert!(err.contains("is in a dungeon room and steered by a vanilla logic group"), "{err}");
}

#[test]
fn a_redead_death_table_shortens_its_corpse_delay() {
    let Some(rf) = real() else { return };
    let raw: Vec<u8> = rf.read(REDEAD_DEATH).unwrap();
    let out: Vec<u8> = quick_redead(&raw).unwrap();
    let y: Byml = Byml::parse(&out).unwrap();
    let cell: &Node = y.root.get("CellList").unwrap().get("LifeDepleted___Data").unwrap();
    assert_eq!(cell.get("DelayFinalDeathProceduresFrames"), Some(&Node::F32(REDEAD_DELAY)));
    assert_eq!(cell.get("IsWaitForSignal"), Some(&Node::Bool(false)));
    assert_eq!(cell.get("IsSetRespawnFlagToFalse"), Some(&Node::Bool(true)));
}
