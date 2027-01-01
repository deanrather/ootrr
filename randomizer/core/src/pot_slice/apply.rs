use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::byml::Byml;
use crate::enemy_insanity::credit::is_junk;
use crate::enemy_insanity::scene::{self, Reveal};
use crate::error::{Error as E, Res};
use crate::loot_hints::Hints;
use crate::placement::hash_of;
use crate::pot_slice::rocks;
use crate::pot_slice::scan::peek;
use crate::pot_slice::targets::Give;
use crate::pot_slice::twin::{self, logic, place, steer, Look, Spot};
use crate::pots::give;
use crate::romfs::Romfs;
use crate::slice::banc::fingerprint;
use crate::slice::data::Data;
use crate::slice::edit::Edited;

pub fn check(y: &Byml, t: &Give) -> Res<()> {
    let seen: Vec<crate::pot_slice::scan::Peek> = peek(y, t.hash);
    if let Some(p) = seen.iter().find(|p| p.drop != t.was) {
        return Err(E::Msg(format!(
            "actor {} of {} holds {:?} where {:?} was expected, the game files differ from the ones the data was made for",
            t.hash, t.name, p.drop, t.was
        )));
    }
    Ok(())
}

pub fn give_one(y: &mut Byml, t: &Give) -> Res<usize> {
    check(y, t)?;
    let n: usize = give(y, t.hash, &t.actor);
    if t.kind.wild() {
        drop_table(y, t.hash);
    }
    settle(y, t.hash);
    Ok(n)
}

/// A holder that grows back on every visit and keeps the item itself becomes its plain class,
/// which saves the permanent row the build adds (`rows::stage`), so the item is given once.
fn settle(y: &mut Byml, hash: u64) {
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return;
    };
    for a in list.iter_mut().filter(|a| hash_of(a) == Some(hash)) {
        let g: String = a.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if crate::pot_slice::data::respawns(&g) {
            a.set("Gyaml", crate::byml::Node::Str(crate::pot_slice::data::plain(&g).to_string()));
        }
    }
}

/// What the scene edit did: how many holders took an item, and which of them got a gold twin.
#[derive(Debug, Clone, Default)]
pub struct Applied {
    pub n: usize,
    pub plan: twin::Plan,
}

/// The saved flag of each location, shared by all its copies.
pub fn flags(ts: &[Give]) -> BM<&str, String> {
    let mut by: BM<&str, Vec<u64>> = BM::new();
    for t in ts {
        by.entry(t.name.as_str()).or_default().push(t.hash);
    }
    by.into_iter().filter_map(|(n, hs)| twin::flag_of(hs.into_iter()).map(|f| (n, f))).collect()
}

/// What the build knows about pickup actors: whether one stays collected once taken (so it can
/// stand in the scene as a revealed pickup), how far its model must be raised, and whether the
/// graph that steers a breakable can share it with a twin.
pub struct Picks<'a> {
    pub stays: &'a mut dyn FnMut(&str) -> bool,
    pub lift: &'a mut dyn FnMut(&str) -> Res<f32>,
    pub shares: &'a mut dyn FnMut(&place::Claim) -> Res<bool>,
    pub hints: &'a Hints<'a>,
    pub junk: &'a dyn Fn(&str) -> bool,
}

fn tag_of(seed: &str, tags: &mut BS<u16>) -> u16 {
    let mut tag: u16 = (crate::murmur::murmur3_32(seed.as_bytes(), 0) & 0xffff) as u16;
    while !tags.insert(tag) {
        tag = tag.wrapping_add(1);
    }
    tag
}

fn named(base: &str, f: &str, h: u64, taken: &mut Vec<String>, refs: &mut Vec<(String, u64)>) -> String {
    let id: String = crate::difficulty::gates::id_for(base, &format!("{} {f} {h}", twin::SEED), taken);
    taken.push(id.clone());
    refs.push((id.clone(), h));
    id
}

fn member(s: &Spot, item: &str, taken: &mut Vec<String>, refs: &mut Vec<(String, u64)>) -> logic::Member {
    let id: String = named(&s.look.name(), &s.file, s.twin, taken, refs);
    let pick: String = named(item, &s.file, s.pick, taken, refs);
    logic::Member { id, pick, flag: s.flag.clone() }
}

fn reveal_ids(s: &Spot, taken: &mut Vec<String>, refs: &mut Vec<(String, u64)>) -> Option<Reveal> {
    s.scene.then(|| scene::ids(&s.file, twin::scene_key(s.hash), taken, refs))
}

pub fn give_file(y: &mut Byml, raw: &[u8], f: &str, list: &[&Give], flags: &BM<&str, String>, template: &[u8], tags: &mut BS<u16>, picks: &mut Picks, plan: &mut twin::Plan) -> Res<usize> {
    let mut here: Vec<Spot> = Vec::new();
    let mut steered: BM<u64, (String, Vec<(String, Spot)>)> = BM::new();
    let mut items: BM<u64, String> = BM::new();
    for t in list {
        let claim: Option<place::Claim> = place::claim(y, t.hash);
        let shared: bool = match &claim {
            Some(c) => (picks.shares)(c)?,
            None => true,
        };
        match (place::twinable(y, t.hash), flags.get(t.name.as_str())) {
            (Ok(k), Some(flag)) if shared && (picks.stays)(&t.actor) => {
                check(y, t)?;
                let look: Look = Look { kind: k, key: picks.hints.key(&t.name) };
                let tw: u64 = place::split(y, raw, t.hash, &look, flag)?;
                let up: f32 = (picks.lift)(&t.actor)?;
                let pick: u64 = place::reveal(y, raw, t.hash, k, flag, &t.actor, up)?;
                let scene: bool = !(picks.junk)(&t.item);
                if scene {
                    place::stage_scene(y, raw, f, t.hash, pick)?;
                }
                items.insert(tw, t.actor.clone());
                let spot: Spot = Spot { loc: t.name.clone(), hash: t.hash, twin: tw, pick, file: f.to_string(), flag: flag.clone(), look, scene };
                match claim {
                    Some(c) => steered.entry(c.group).or_insert_with(|| (c.module, Vec::new())).1.push((c.id, spot)),
                    None => here.push(spot),
                }
            }
            _ => {
                if give_one(y, t)? == 0 {
                    return Err(E::Msg(format!("{} was not found in {f}, the game files differ", t.name)));
                }
                plan.legacy.push(t.hash);
            }
        }
    }
    let mut taken: Vec<String> = steered.keys().flat_map(|g| place::ids(y, *g)).collect();
    for (g, (from, spots)) in steered {
        let mut refs: Vec<(String, u64)> = Vec::new();
        let twins: Vec<steer::Steered> = spots.iter().map(|(of, s)| steer::Steered { of: of.clone(), member: member(s, &items[&s.twin], &mut taken, &mut refs), reveal: reveal_ids(s, &mut taken, &mut refs) }).collect();
        let (module, path): (String, String) = logic::names(tag_of(&format!("{} {f} steered {g}", twin::SEED), tags));
        place::extend(y, g, &from, &module, &refs)?;
        let file: String = steer::file_of(&from).ok_or_else(|| E::Msg(format!("gold twins: {from} is not a graph")))?;
        plan.copies.push(steer::Copy { from: file, path, twins });
        plan.spots.extend(spots.into_iter().map(|s| s.1));
    }
    for (ci, chunk) in here.chunks(logic::CHUNK).enumerate() {
        let mut refs: Vec<(String, u64)> = Vec::new();
        let members: Vec<(logic::Member, String, Option<Reveal>)> = chunk
            .iter()
            .map(|s| (member(s, &items[&s.twin], &mut taken, &mut refs), named(s.look.kind.from, f, s.hash, &mut taken, &mut refs), reveal_ids(s, &mut taken, &mut refs)))
            .collect();
        let (module, path): (String, String) = logic::names(tag_of(&format!("{} {f} {ci}", twin::SEED), tags));
        let hash: u64 = crate::difficulty::ambush::fresh(&[raw], &format!("{} {f} group {ci}", twin::SEED));
        place::group(y, hash, &module, &refs)?;
        plan.graphs.push((path, logic::build_twins(template, &members)?));
    }
    let n: usize = list.len();
    plan.spots.extend(here);
    Ok(n)
}

pub fn drop_table(y: &mut Byml, hash: u64) -> usize {
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return 0;
    };
    let mut n: usize = 0;
    for a in list.iter_mut().filter(|a| hash_of(a) == Some(hash)) {
        if let Some(d) = a.get_mut("Dynamic").filter(|d| d.get(rocks::TABLE).is_some()) {
            d.remove(rocks::TABLE);
            n += 1;
        }
    }
    n
}

pub fn check_game(rf: &Romfs, d: &Data) -> Res<()> {
    let have: String = fingerprint(rf, &d.pots.files)?;
    if have != d.pots.game {
        return Err(E::Msg(format!(
            "the pot data was made for the game {} but this folder is {}",
            d.pots.game, have
        )));
    }
    Ok(())
}

pub fn check_rocks(rf: &Romfs, d: &Data) -> Res<()> {
    let have: String = fingerprint(rf, &d.pots.rock_files)?;
    if have != d.pots.rock_game {
        return Err(E::Msg(format!(
            "the rock and grass data was made for the game {} but this folder is {}",
            d.pots.rock_game, have
        )));
    }
    Ok(())
}

pub fn check_remake(rf: &Romfs, d: &Data) -> Res<()> {
    let have: String = fingerprint(rf, &d.pots.remake_files)?;
    if have != d.pots.remake_game {
        return Err(E::Msg(format!(
            "the remake only pot data was made for the game {} but this folder is {}",
            d.pots.remake_game, have
        )));
    }
    Ok(())
}

#[cfg(test)]
pub fn apply(rf: &mut Romfs, d: &Data, ts: &[Give], edits: &mut Vec<Edited>) -> Res<Applied> {
    let hints: Hints = Hints { mode: crate::loot_hints::HintMode::Hidden, keys: &crate::key_items::KeySet::default(), seed: "" };
    apply_with(rf, d, ts, edits, &crate::pickup_persist::Extra::default(), &hints)
}

/// As `apply`, with the pickup packs the build made, which a revealed pickup may be.
pub fn apply_with(rf: &mut Romfs, d: &Data, ts: &[Give], edits: &mut Vec<Edited>, extra: &crate::pickup_persist::Extra, hints: &Hints) -> Res<Applied> {
    let mut out: Applied = Applied::default();
    if ts.is_empty() {
        return Ok(out);
    }
    if ts.iter().any(|t| !t.kind.wild()) {
        check_game(rf, d)?;
    }
    if ts.iter().any(|t| t.kind.wild()) {
        check_rocks(rf, d)?;
    }
    if ts.iter().any(|t| d.pots.is_remake(&t.name)) {
        check_remake(rf, d)?;
    }
    let mut by: BM<&str, Vec<&Give>> = BM::new();
    for t in ts {
        for f in &t.files {
            by.entry(f.as_str()).or_default().push(t);
        }
    }
    let fl: BM<&str, String> = flags(ts);
    let template: Vec<u8> = rf.read(logic::GRAPH)?;
    let mut tags: BS<u16> = BS::new();
    // A pickup may stand in the scene only if taking it is saved, or it would return on each load.
    let info: Byml = rf.read_byml(crate::pickup_pack::rows::ACTOR_INFO)?;
    let mut probe: Romfs = rf.again()?;
    let mut known: BM<String, bool> = BM::new();
    let mut stays = |a: &str| -> bool {
        if let Some(v) = known.get(a) {
            return *v;
        }
        let v: bool = crate::pickup_persist::check_swaps_with(&mut probe, &[a], extra).is_ok();
        known.insert(a.to_string(), v);
        v
    };
    let mut lifts: crate::pickup_pack::lift::Lifts = crate::pickup_pack::lift::Lifts::new(rf, &info)?;
    let mut lift = |a: &str| -> Res<f32> { if extra.has(a) { Ok(lifts.pack(a)?.unwrap_or(0.0)) } else { Ok(0.0) } };
    let graphs: Romfs = rf.again()?;
    let mut read: BM<String, Option<crate::ainb::Ainb>> = BM::new();
    let mut shares = |c: &place::Claim| -> Res<bool> {
        let Some(file) = steer::file_of(&c.module) else { return Ok(false) };
        if !read.contains_key(&file) {
            let a: Option<crate::ainb::Ainb> = if graphs.has(&file)? { Some(crate::ainb::Ainb::parse(&graphs.read(&file)?)?) } else { None };
            read.insert(file.clone(), a);
        }
        Ok(read.get(&file).and_then(|a| a.as_ref()).is_some_and(|a| steer::can(a, &c.id)))
    };
    let junk = |item: &str| -> bool { is_junk(d, item) };
    let mut picks: Picks = Picks { stays: &mut stays, lift: &mut lift, shares: &mut shares, hints, junk: &junk };
    for (f, list) in by {
        let at: Option<usize> = edits.iter().position(|e| e.file == f);
        let (raw, old): (Vec<u8>, usize) = match at {
            Some(i) => (edits[i].bytes.clone(), edits[i].old_len),
            None => {
                let b: Vec<u8> = rf.read_zs(f)?;
                let l: usize = b.len();
                (b, l)
            }
        };
        let mut y: Byml = Byml::parse(&raw)?;
        out.n += give_file(&mut y, &raw, f, &list, &fl, &template, &mut tags, &mut picks, &mut out.plan)?;
        let bytes: Vec<u8> = y.write()?;
        match at {
            Some(i) => edits[i].bytes = bytes,
            None => edits.push(Edited {
                file: f.to_string(),
                old_len: old,
                bytes,
                hits: Vec::new(),
                used: Vec::new(),
                hearts: Vec::new(),
                wraps: Vec::new(),
                touched: Vec::new(),
            }),
        }
    }
    for path in out.plan.graphs.iter().map(|g| &g.0).chain(out.plan.copies.iter().map(|c| &c.path)) {
        if rf.has(path)? {
            return Err(E::Msg(format!("gold twins: the game already ships {path}")));
        }
    }
    Ok(out)
}

pub fn hashes(ts: &[Give]) -> Vec<u64> {
    let mut v: Vec<u64> = ts.iter().map(|t| t.hash).collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn lines(ts: &[Give], limit: usize) -> Vec<String> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for t in ts {
        if seen.contains(&t.name.as_str()) {
            continue;
        }
        seen.push(&t.name);
        if out.len() < limit {
            out.push(format!("  {} | now {} ({}) | drop before {}", t.name, t.item, t.actor, if t.was.is_empty() { "a table" } else { t.was.as_str() }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::scene::{check_one_shot_requester, REQUEST_NODE};
    use crate::ainb::Ainb;
    use crate::byml::Node;
    use crate::enemy_rando::data::data as enemies;
    use crate::pot_slice::data::Kind;
    use crate::pot_slice::targets::targets;
    use crate::settings::{seed::SeedFile, Settings};
    use crate::slice::data::State;

    fn pot(h: u64, drop: Option<&str>) -> Node {
        let mut m: Vec<(String, Node)> = vec![("Gyaml".to_string(), Node::Str("Obj_Pot_A_01".to_string())), ("Hash".to_string(), Node::U64(h))];
        if let Some(x) = drop {
            m.push(("Dynamic".to_string(), Node::Map(vec![("Drop__DropActor".to_string(), Node::Str(x.to_string()))])));
        }
        Node::Map(m)
    }

    fn file(list: Vec<Node>) -> Byml {
        Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(list))]), version: 7, big: false }
    }

    fn give_of(h: u64, was: &str, actor: &'static str) -> Give {
        Give { name: "Pot".to_string(), kind: Kind::Pot, hash: h, files: vec!["f".to_string()], was: was.to_string(), item: "Rupees (5)".to_string(), actor: actor.to_string() }
    }

    #[test]
    fn a_key_item_drops_from_the_game_pot_itself() {
        let mut y: Byml = file(vec![pot(1, Some("Obj_Rupee_Green"))]);
        let mut g: Give = give_of(1, "Obj_Rupee_Green", "Obj_HoverBoot");
        g.item = "Hover Boots".to_string();
        assert_eq!(give_one(&mut y, &g).unwrap(), 1);
        let p: Vec<crate::pot_slice::scan::Peek> = peek(&y, 1);
        assert_eq!((p[0].gyaml.as_str(), p[0].drop.as_str()), ("Obj_Pot_A_01", "Obj_HoverBoot"));
    }

    #[test]
    fn a_bare_pot_and_a_pot_with_a_drop_both_take_the_new_pickup() {
        let mut y: Byml = file(vec![pot(1, None), pot(2, Some("Obj_Rupee_Green")), pot(3, Some("Obj_Heart"))]);
        assert_eq!(give_one(&mut y, &give_of(1, "", "Obj_Rupee_Blue")).unwrap(), 1);
        assert_eq!(give_one(&mut y, &give_of(2, "Obj_Rupee_Green", "Obj_Rupee_Blue")).unwrap(), 1);
        assert_eq!(give_one(&mut y, &give_of(9, "", "Obj_Rupee_Blue")).unwrap(), 0);
        let p = peek(&y, 1);
        assert_eq!(p[0].drop, "Obj_Rupee_Blue");
        assert_eq!(peek(&y, 2)[0].drop, "Obj_Rupee_Blue");
        assert_eq!(peek(&y, 3)[0].drop, "Obj_Heart");
    }

    #[test]
    fn a_pot_that_holds_something_else_is_a_changed_game() {
        let mut y: Byml = file(vec![pot(1, Some("Obj_Heart"))]);
        assert!(give_one(&mut y, &give_of(1, "", "Obj_Rupee_Blue")).is_err());
        assert!(give_one(&mut y, &give_of(1, "Obj_Rupee_Green", "Obj_Rupee_Blue")).is_err());
    }

    #[test]
    fn a_rock_with_its_own_table_takes_the_pickup_and_loses_the_table() {
        let rock = |h: u64, dy: Option<Vec<(String, Node)>>| {
            let mut m: Vec<(String, Node)> = vec![("Gyaml".to_string(), Node::Str(rocks::ROCK.to_string())), ("Hash".to_string(), Node::U64(h))];
            if let Some(x) = dy {
                m.push(("Dynamic".to_string(), Node::Map(x)));
            }
            Node::Map(m)
        };
        let table: Vec<(String, Node)> = vec![(rocks::TABLE.to_string(), Node::Str("DropTable_Obj_Bomb".to_string())), ("GameModelController_GeneralInstanceParam1".to_string(), Node::I32(2))];
        let mut y: Byml = file(vec![rock(1, Some(table)), rock(2, None), rock(3, Some(vec![(rocks::TABLE.to_string(), Node::Str("DropTable_Obj_Heart".to_string()))]))]);
        let mut g: Give = give_of(1, "", "Obj_Rupee_Red");
        g.kind = Kind::Rock;
        assert_eq!(give_one(&mut y, &g).unwrap(), 1);
        g.hash = 2;
        assert_eq!(give_one(&mut y, &g).unwrap(), 1);
        let p: Vec<crate::pot_slice::scan::Peek> = peek(&y, 1);
        assert_eq!((p[0].drop.as_str(), p[0].table.as_str()), ("Obj_Rupee_Red", ""));
        let a: &Node = crate::slice::banc::actors(&y)[0].get("Dynamic").unwrap();
        assert_eq!(a.get("GameModelController_GeneralInstanceParam1"), Some(&Node::I32(2)));
        assert_eq!(peek(&y, 2)[0].drop, "Obj_Rupee_Red");
        assert_eq!(peek(&y, 3)[0].table, "DropTable_Obj_Heart");
        let mut pot: Byml = file(vec![rock(4, Some(vec![(rocks::TABLE.to_string(), Node::Str("DropTable_Obj_Heart".to_string()))]))]);
        give_one(&mut pot, &give_of(4, "", "Obj_Rupee_Blue")).unwrap();
        assert_eq!(peek(&pot, 4)[0].table, "DropTable_Obj_Heart");
    }

    fn named_node(a: &Ainb, id: &str) -> Option<usize> {
        (0..a.els.len()).find(|&i| a.prop_str(i, logic::NAME) == Some(id))
    }

    #[test]
    fn feat_every_breakable_kind_plays_the_reveal_scene_for_non_junk_only() {
        let root: PB = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", root.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: Data = Data::load().unwrap();
        let names: BS<&String> = d.pots.state.iter().filter(|(n, s)| **s == State::Eligible && d.pots.kind_of(n) != Some(Kind::Flying)).map(|(n, _)| n).collect();
        let put: BM<String, String> = names.iter().enumerate().map(|(i, n)| (n.to_string(), if i % 2 == 0 { "Megaton Hammer" } else { "Rupees (20)" }.to_string())).collect();
        let mut seed: SeedFile = SeedFile::new("s", &Settings::default(), "g", put.clone()).unwrap();
        seed.drops.extend(names.iter().map(|n| (n.to_string(), "Obj_Rupee_Blue".to_string())));
        let ts: Vec<Give> = targets(&d, &seed).unwrap();
        let mut edits: Vec<Edited> = Vec::new();
        let plan: twin::Plan = apply(&mut rf, &d, &ts, &mut edits).unwrap().plan;
        let mut graphs: Vec<Ainb> = plan.graphs.iter().map(|g| Ainb::parse(&g.1).unwrap()).collect();
        for c in &plan.copies {
            graphs.push(Ainb::parse(&steer::build(&rf.read(&c.from).unwrap(), &c.twins).unwrap()).unwrap());
        }
        let mut asks: usize = 0;
        for a in &graphs {
            for i in a.find_els(REQUEST_NODE).into_iter().filter(|&i| a.prop_str(i, logic::NAME).is_some_and(|n| n.starts_with(scene::REQUEST))) {
                asks += usize::from(check_one_shot_requester(a, i).is_empty());
            }
        }
        let mut seen: BM<&str, [usize; 2]> = BM::new();
        let files: BM<&str, Byml> = edits.iter().map(|e| (e.file.as_str(), Byml::parse(&e.bytes).unwrap())).collect();
        for s in &plan.spots {
            let plays: bool = put[&s.loc] == "Megaton Hammer";
            let y: &Byml = &files[s.file.as_str()];
            let key: u64 = twin::scene_key(s.hash);
            let at = |h: u64| -> Option<&Node> { crate::slice::banc::actors(y).iter().find(|a| hash_of(a) == Some(h)) };
            let (request, anchor): (Option<&Node>, Option<&Node>) = (at(scene::req_hash(key)), at(scene::anchor_hash(key)));
            assert_eq!((s.scene, request.is_some(), anchor.is_some()), (plays, plays, plays), "{}", s.loc);
            if let Some(r) = request {
                let pick: &Node = at(s.pick).unwrap();
                assert_eq!(r.get("Dynamic").and_then(|x| x.get(scene::REQUEST_KEY)).and_then(Node::as_str), Some(scene::EVENT));
                assert_eq!(r.get("Dynamic").and_then(|x| x.get(place::ROOM)), pick.get("Dynamic").and_then(|x| x.get(place::ROOM)), "{}", s.loc);
                assert_eq!(r.get("Translate"), pick.get("Translate"), "{}", s.loc);
            }
            seen.entry(s.look.kind.from).or_default()[usize::from(plays)] += 1;
        }
        let wired: usize = graphs.iter().map(|a| logic::wired(a).len()).sum();
        let want: usize = plan.spots.iter().filter(|s| s.scene).count();
        let steered: usize = plan.copies.iter().flat_map(|c| &c.twins).filter(|t| t.reveal.is_some()).count();
        for c in plan.copies.iter().zip(&graphs[plan.graphs.len()..]) {
            for t in &c.0.twins {
                assert_eq!(t.reveal.as_ref().is_some_and(|r| named_node(c.1, &r.request).is_some()), t.reveal.is_some(), "{}", t.of);
            }
        }
        eprintln!("breakable reveals: {want} scenes, {steered} of them in steered graphs, junk and non-junk by kind {seen:?}");
        assert_eq!((asks, wired), (want, plan.spots.len()));
        assert!(steered > 0);
        assert!(seen.contains_key(twin::HIVE) && seen.len() >= 5 && seen.values().all(|n| n[1] > 0), "{seen:?}");
    }

    #[test]
    fn feat_breakable_scene_hashes_never_meet_an_enemy_scene_or_another_actor() {
        let d: Data = Data::load().unwrap();
        let ours: BS<u64> = d.pots.locs.iter().flat_map(|l| l.refs.iter().map(|r| r.hash)).collect();
        let foes: BS<u64> = enemies().unwrap().placements.iter().filter_map(|p| p.hash).collect();
        assert!(ours.len() > 400 && foes.len() > 400, "{} {}", ours.len(), foes.len());
        let scenes = |keys: &mut dyn Iterator<Item = u64>| -> BS<u64> { keys.flat_map(|k| [scene::req_hash(k), scene::anchor_hash(k)]).collect() };
        let pots: BS<u64> = scenes(&mut ours.iter().map(|h| twin::scene_key(*h)));
        let used: BS<u64> = scenes(&mut ours.iter().chain(&foes).copied());
        assert_eq!(pots.len(), 2 * ours.len());
        assert!(pots.is_disjoint(&used));
        let rest: BS<u64> = ours.iter().flat_map(|h| [*h, twin::twin_hash(*h), twin::pick_hash(*h)]).chain(foes.iter().flat_map(|h| [*h, crate::enemy_insanity::give::pick_hash(*h)])).collect();
        assert!(pots.is_disjoint(&rest));
    }

    #[test]
    fn hashes_and_report_lines_are_deduplicated() {
        let a: Give = give_of(5, "", "Obj_Heart");
        let mut b: Give = give_of(5, "", "Obj_Heart");
        b.files = vec!["g".to_string()];
        let c: Give = give_of(6, "Obj_Heart", "Obj_Heart");
        assert_eq!(hashes(&[a.clone(), b.clone(), c.clone()]), vec![5, 6]);
        assert_eq!(lines(&[a, b, c], 10).len(), 1);
    }
}
