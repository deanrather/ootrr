use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::{Path as P, PathBuf as PB};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, retitle, Ainb};
use crate::ap::checks as ac;
use crate::ap::saved::add_bools;
use crate::byml::{Byml, Node};
use crate::compass_tracker::plan::{plan_areas, stamp_flag, Input, StampKind as Sk, TrackedCheck as Tc};
use crate::compass_tracker::NODE_DEFS;
use crate::custom_enemies::floormaster_mini::{rename, repoint};
use crate::difficulty::ambush::fresh;
use crate::difficulty::gates::id_for;
use crate::enemy_insanity::give::stem;
use crate::enemy_rando::plan::Pick as Pk;
use crate::enemy_rando::swap_plando::{parse_all, Entry as Foe};
use crate::error::{Error as E, Res};
use crate::flags_build::LIST_PATH;
use crate::murmur::murmur3_32;
use crate::placement::{banc_files, hash_of};
use crate::pot_slice::swapped::Pot;
use crate::pot_slice::twin::logic::{ACTOR, BOOL, CHUNK, CREATE, DEAD, DRIVE, FLAG, GRAPH, NAME, SET, STR};
use crate::pot_slice::twin::place::{extend, group, GROUPS};
use crate::pot_slice::twin::steer::file_of;
use crate::pot_slice::twin::Plan as Tw;
use crate::romfs::Romfs;
use crate::settings::seed::SeedFile as Sf;
use crate::shops::Layout as Ly;
use crate::slice::data::Data;
use crate::slice::generate::plan_picks;
use crate::slice::skull_edit::SKULL;
use crate::slice::support::Plan as Sp;
use crate::slice::{silver, skull_names, starts};
use crate::staging::{banc_out, banc_raw, edit_staged, staged, Out};
use crate::world::World;

pub const BASE: &str = "CompassChk";
pub const GOLD: &str = "ActorLogicEnemySkulltulaGold";
const SEED: &str = "ootrr compass check";
const CALL: &str = "AiGroup";
const PREFAB: &str = "PrefabModule";

type Marks = BM<String, String>;
type Flags = BS<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tap {
    pub flag: String,
    pub hashes: BS<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub areas: BM<&'static str, Vec<Tc>>,
    pub marks: Marks,
    pub taps: BM<String, Tap>,
    picks: BM<(String, u64), u64>,
}

#[derive(Clone, Debug)]
struct Claim {
    group: u64,
    module: String,
    id: String,
    call: Option<String>,
}

struct Scene {
    file: String,
    raw: Vec<u8>,
    y: Byml,
}

struct Writer<'a> {
    rf: &'a mut Romfs,
    work: &'a P,
    tags: BS<u16>,
    split: BS<String>,
}

pub fn names(tag: u16) -> (String, String) {
    let n: String = format!("{BASE}_{tag:04x}");
    (format!("Logic/Module/{BASE}/{n}.logic.module.ain"), format!("Logic/{n}.logic.module.ainb"))
}

pub fn untwinned(d: &Data, seed: &Sf, twins: &Tw, swapped: &[Pot]) -> BS<String> {
    let have: BS<(&str, u64)> = twins.spots.iter().map(|s| (s.file.as_str(), s.hash)).collect();
    let foes: BS<u64> = swapped.iter().map(|s| s.give.hash).collect();
    let part = |n: &str| d.pots.get(n).is_some_and(|l| l.refs.iter().any(|r| !foes.contains(&r.hash) && r.files.iter().any(|f| !have.contains(&(f.as_str(), r.hash)))));
    seed.placements.keys().filter(|n| part(n.as_str())).cloned().collect()
}

fn hashes(d: &Data, c: &Tc) -> Option<(u64, BS<u64>)> {
    let (low, more): (u64, Vec<u64>) = match c.needs_stamp {
        Sk::GoldSkulltula(h) => (h, skull_names::hashes(d, &c.loc)),
        Sk::WorldActor(h) => match d.pots.get(&c.loc) {
            Some(l) => (h, l.refs.iter().map(|r| r.hash).collect()),
            None => {
                let hung: &[u64] = silver::spot(&c.loc).map_or(&[], |s| s.1);
                (h, d.cat.by_name(&c.loc).into_iter().flat_map(|l| l.refs.iter().map(|r| r.hash)).chain(hung.iter().copied()).collect())
            }
        },
        Sk::Existing | Sk::ApCheck => return None,
    };
    Some((low, more.into_iter().chain([low]).collect()))
}

impl Plan {
    pub fn new(d: &Data, p: &Sp, seed: &Sf, twins: &Tw, swapped: &[Pot]) -> Res<Plan> {
        let lay: Option<Ly> = crate::shops::seed::layout(seed)?;
        let owned: Option<Data> = lay.as_ref().map(|l| crate::shops::logic::data_with(d, l)).transpose()?;
        let w: World = starts::rebuild(d, seed)?.0;
        let d: &Data = owned.as_ref().unwrap_or(d);
        let foes: Vec<Foe> = parse_all(&seed.enemies)?;
        let picks: Vec<Pk> = plan_picks(p, &seed.seed, &foes)?;
        let bare: BS<String> = untwinned(d, seed, twins, swapped);
        let areas: BM<&'static str, Vec<Tc>> = plan_areas(&Input { d, p, w: &w, seed, picks: &picks, untwinned: &bare })?;
        Ok(Plan::of(d, areas, twins))
    }

    pub fn of(d: &Data, areas: BM<&'static str, Vec<Tc>>, twins: &Tw) -> Plan {
        let all = || areas.values().flatten();
        let marks: Marks = all().filter(|c| c.needs_stamp == Sk::ApCheck).map(|c| (c.loc.clone(), ac::flag(&c.loc))).collect();
        let taps: BM<String, Tap> = all().filter_map(|c| hashes(d, c).map(|(low, hashes)| (c.loc.clone(), Tap { flag: stamp_flag(low), hashes }))).collect();
        let picks: BM<(String, u64), u64> = twins.spots.iter().filter(|s| taps.contains_key(&s.loc)).map(|s| ((s.file.clone(), s.hash), s.pick)).collect();
        Plan { areas, marks, taps, picks }
    }

    pub fn flags(&self, sent: &Marks) -> Vec<String> {
        let own: BS<&String> = self.marks.iter().filter(|(l, _)| !sent.contains_key(*l)).map(|(_, f)| f).chain(self.taps.values().map(|t| &t.flag)).collect();
        own.into_iter().cloned().collect()
    }

    fn want(&self) -> BM<u64, Flags> {
        let mut out: BM<u64, Flags> = BM::new();
        for t in self.taps.values() {
            for h in &t.hashes {
                out.entry(*h).or_default().insert(t.flag.clone());
            }
        }
        out
    }

    pub fn stage(&self, rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, sent: &Marks) -> Res<Vec<String>> {
        let want: BM<u64, Flags> = self.want();
        let mut uses: BM<String, usize> = BM::new();
        let mut scenes: Vec<Scene> = Vec::new();
        let from: PB = work.to_path_buf();
        for file in banc_files(rf)? {
            let raw: Vec<u8> = banc_raw(rf, &file, Some(&from))?;
            let y: Byml = Byml::parse(&raw)?;
            for g in list(&y, GROUPS) {
                *uses.entry(text(g, "Logic").to_string()).or_default() += 1;
            }
            if list(&y, "Actors").iter().filter_map(hash_of).any(|h| want.contains_key(&h)) {
                scenes.push(Scene { file, raw, y });
            }
        }
        let mut seen: BS<u64> = BS::new();
        let mut wr: Writer = Writer { rf, work, tags: BS::new(), split: BS::new() };
        for s in scenes {
            self.scene(&mut wr, s, &want, &uses, &mut seen, outs)?;
        }
        let split: BS<String> = wr.split;
        if !split.is_empty() {
            edit_staged(rf, outs, work, NODE_DEFS, true, |raw| register(raw, &split))?;
        }
        let flags: Vec<String> = self.flags(sent);
        if !flags.is_empty() {
            edit_staged(rf, outs, work, LIST_PATH, true, |raw| {
                let mut y: Byml = Byml::parse(raw)?;
                add_bools(&mut y, &flags)?;
                y.write()
            })?;
        }
        Ok(self.taps.iter().filter(|(_, t)| t.hashes.is_disjoint(&seen)).map(|(l, _)| l.clone()).collect())
    }

    fn scene(&self, wr: &mut Writer, mut s: Scene, want: &BM<u64, Flags>, uses: &BM<String, usize>, seen: &mut BS<u64>, outs: &mut Vec<Out>) -> Res<()> {
        let kinds: BM<u64, String> = list(&s.y, "Actors").iter().filter_map(|a| hash_of(a).map(|h| (h, text(a, "Gyaml").to_string()))).collect();
        let owned: BM<u64, Claim> = claims(&s.y)?;
        let mut steered: BM<u64, Vec<(Claim, Flags)>> = BM::new();
        let mut free: Vec<(u64, &str, &Flags)> = Vec::new();
        for (h, flags) in want.iter().filter(|(h, _)| kinds.contains_key(*h)) {
            let at: u64 = self.picks.get(&(s.file.clone(), *h)).copied().unwrap_or(*h);
            let kind: &String = kinds.get(&at).ok_or_else(|| E::Msg(format!("compass checks: the pickup {at} of {h} is not in {}", s.file)))?;
            seen.insert(*h);
            match owned.get(&at) {
                Some(c) => steered.entry(c.group).or_default().push((c.clone(), flags.clone())),
                None => free.push((at, kind, flags)),
            }
        }
        let mut dirty: bool = !free.is_empty();
        for (g, taps) in steered {
            let from: String = taps[0].0.module.clone();
            let path: String = file_of(&from).ok_or_else(|| E::Msg(format!("compass checks: {from} is not a graph")))?;
            let raw: Vec<u8> = wr.read(&path)?;
            let mut a: Ainb = Ainb::parse(&raw)?;
            let mut calls: BM<&str, Vec<(&str, &Flags)>> = BM::new();
            for (c, flags) in &taps {
                match &c.call {
                    Some(n) => calls.entry(n).or_default().push((&c.id, flags)),
                    None => tap(&mut a, &c.id, flags)?,
                }
            }
            for (n, members) in calls {
                let (module, sub): (String, String) = wr.name(&format!("{SEED} {} {g} {n}", s.file))?;
                let was: String = split_call(&mut a, n, &sub)?;
                recall(&mut s.y, g, n, &was, &module)?;
                dirty = true;
                let mut b: Ainb = Ainb::parse(&wr.read(&was)?)?;
                retitle(&mut b, stem(&sub));
                wr.split.insert(stem(&sub).to_string());
                for (id, flags) in members {
                    tap(&mut b, id, flags)?;
                }
                outs.push(sealed(&b, sub, 0)?);
            }
            if uses.get(&from) == Some(&1) {
                outs.push(sealed(&a, path, raw.len())?);
                continue;
            }
            let (module, copy): (String, String) = wr.name(&format!("{SEED} {} {g}", s.file))?;
            retitle(&mut a, stem(&copy));
            extend(&mut s.y, g, &from, &module, &[])?;
            dirty = true;
            outs.push(sealed(&a, copy, 0)?);
        }
        for (i, chunk) in free.chunks(CHUNK).enumerate() {
            let (module, path): (String, String) = wr.name(&format!("{SEED} {} new {i}", s.file))?;
            let mut a: Ainb = Ainb::parse(&wr.rf.read(GRAPH)?)?;
            retitle(&mut a, stem(&path));
            let mut taken: Vec<String> = Vec::new();
            let mut refs: Vec<(String, u64)> = Vec::new();
            for (h, kind, flags) in chunk {
                let id: String = id_for(kind, &format!("{SEED} {} {h}", s.file), &taken);
                add_actor(&mut a, &id, kind)?;
                tap(&mut a, &id, flags)?;
                taken.push(id.clone());
                refs.push((id, *h));
            }
            group(&mut s.y, fresh(&[s.raw.as_slice()], &format!("{SEED} {} group {i}", s.file)), &module, &refs)?;
            outs.push(sealed(&a, path, 0)?);
        }
        if dirty {
            let bytes: Vec<u8> = s.y.write()?;
            outs.push(banc_out(wr.rf, &s.file, s.raw.len(), &bytes)?);
        }
        Ok(())
    }
}

impl Writer<'_> {
    fn read(&self, path: &str) -> Res<Vec<u8>> {
        match staged(self.work, path)? {
            Some(b) => Ok(b),
            None => self.rf.read(path),
        }
    }

    fn name(&mut self, seed: &str) -> Res<(String, String)> {
        let mut tag: u16 = (murmur3_32(seed.as_bytes(), 0) & 0xffff) as u16;
        while !self.tags.insert(tag) {
            tag = tag.wrapping_add(1);
        }
        let n: (String, String) = names(tag);
        if self.rf.has(&n.1)? {
            return Err(E::Msg(format!("compass checks: the game already ships {}", n.1)));
        }
        Ok(n)
    }
}

fn list<'a>(y: &'a Byml, k: &str) -> &'a [Node] {
    y.root.get(k).and_then(|a| a.as_arr()).unwrap_or(&[])
}

fn text<'a>(n: &'a Node, k: &str) -> &'a str {
    n.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

fn claims(y: &Byml) -> Res<BM<u64, Claim>> {
    let mut out: BM<u64, Claim> = BM::new();
    for g in list(y, GROUPS) {
        let refs: &[Node] = g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]);
        for r in refs {
            let Some(Node::U64(h)) = r.get("Reference") else { continue };
            let (id, path): (&str, &str) = (text(r, "Id"), text(r, "Path"));
            let call: Option<String> = match path.rsplit_once('/') {
                None => None,
                Some((pre, _)) => {
                    let at: String = format!("{pre}/{CALL}");
                    let set: Option<&Node> = refs.iter().find(|x| text(x, "Path") == at);
                    Some(set.map_or("", |x| text(x, "InstanceName")).to_string())
                }
            };
            let group: u64 = hash_of(g).ok_or(E::Format("compass checks: a logic group has no hash"))?;
            out.entry(*h).or_insert_with(|| Claim { group, module: text(g, "Logic").to_string(), id: id.to_string(), call });
        }
    }
    Ok(out)
}

fn named(a: &Ainb, id: &str) -> Res<usize> {
    let at: Vec<usize> = (0..a.els.len()).filter(|i| a.prop_str(*i, NAME) == Some(id)).collect();
    match at.as_slice() {
        [i] => Ok(*i),
        _ => Err(E::Msg(format!("compass checks: a graph has {} nodes named {id:?}", at.len()))),
    }
}

fn add_actor(a: &mut Ainb, id: &str, kind: &str) -> Res<usize> {
    let (off, on): (Vec<u8>, Vec<u8>) = (0u32.to_le_bytes().to_vec(), 1u32.to_le_bytes().to_vec());
    let name: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
    let seed: String = format!("{SEED} {id}");
    let gold: bool = kind == SKULL;
    let mut s: Spec = Spec::node(if gold { GOLD } else { ACTOR }, &seed).prop(STR, NAME, name);
    if gold {
        s = s.idle(BOOL, "IsBoomerangInvincible", off.clone());
    }
    s = s.idle(BOOL, CREATE, on).idle(BOOL, "Logic_Delete", off.clone());
    if gold {
        s = s.idle(BOOL, "RequestPartyMemberClient", off.clone());
    }
    s = s.idle(BOOL, "RespawnTrigger", off).spare(BOOL, DEAD);
    if gold {
        s = s.spare(BOOL, "IsBattle").spare(BOOL, "IsDelete").spare(BOOL, "IsNotBattle");
    }
    s = s.spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

fn tap(a: &mut Ainb, id: &str, flags: &Flags) -> Res<()> {
    let at: usize = named(a, id)?;
    let dead: i16 = a.read_out(at, BOOL, DEAD)?;
    for f in flags {
        let flag: Vec<u8> = a.pool.add(f).to_le_bytes().to_vec();
        let seed: String = format!("{SEED} {id} {f}");
        let mut s: Spec = Spec::node(SET, &seed).idle(0, "GameDataArrayIndex", (-1i32).to_le_bytes().to_vec()).linked(BOOL, DRIVE, at, dead).constant(STR, FLAG, flag);
        s.role = QUERY;
        a.add_node(&s)?;
    }
    Ok(())
}

fn recall(y: &mut Byml, group: u64, call: &str, was: &str, to: &str) -> Res<()> {
    let bad = || E::Msg(format!("compass checks: the logic group {group} does not name the call {call} once"));
    let gs: &mut Vec<Node> = y.root.get_mut("AiGroups").and_then(|a| a.as_arr_mut()).ok_or_else(bad)?;
    let g: &mut Node = gs.iter_mut().find(|g| hash_of(g) == Some(group)).ok_or_else(bad)?;
    let refs: &mut Vec<Node> = g.get_mut("References").and_then(|r| r.as_arr_mut()).ok_or_else(bad)?;
    let mut rows: Vec<&mut Node> = refs.iter_mut().filter(|r| text(r, "Id") == CALL && text(r, "InstanceName") == call && file_of(text(r, "Logic")).as_deref() == Some(was)).collect();
    let [r] = rows.as_mut_slice() else {
        return Err(bad());
    };
    r.set("Logic", Node::Str(to.to_string()));
    Ok(())
}

fn register(raw: &[u8], graphs: &BS<String>) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for g in graphs {
        let row: Node = Node::Map(vec![("Inputs".to_string(), Node::Map(Vec::new())), ("Tags".to_string(), Node::Arr(vec![Node::Str(PREFAB.to_string())]))]);
        if y.root.get(g).is_some() || !y.root.set(g, row) {
            return Err(E::Msg(format!("compass checks: {g} cannot be added to the node list")));
        }
    }
    y.write()
}

fn split_call(a: &mut Ainb, call: &str, sub: &str) -> Res<String> {
    let at: usize = named(a, call)?;
    let was: String = a.el_name(at).to_string();
    if a.find_els(&was).len() != 1 {
        return Err(E::Msg(format!("compass checks: {was} is called more than once in one graph")));
    }
    let new: &str = stem(sub);
    rename(a, at, new);
    repoint(a, &format!("{was}.ainb"), &format!("{new}.ainb"))?;
    Ok(format!("Logic/{was}.ainb"))
}

fn sealed(a: &Ainb, path: String, old: usize) -> Res<Out> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("compass checks: {path} no longer checks out: {}", bad.join(", "))));
    }
    let z: Vec<u8> = a.write()?;
    if Ainb::parse(&z)?.write()? != z {
        return Err(E::Msg(format!("compass checks: {path} does not read back")));
    }
    Ok(Out { path, old, new: z.len(), z })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ap::saved::{hash, MAX_NAME};
    use crate::compass_tracker::plan::tests::{made, wide, Made};
    use crate::compass_tracker::plan::STAMP_HEAD;
    use crate::compass_tracker::CheckFlag as Cf;
    use crate::difficulty::ambush::link;
    use crate::pot_slice::data::Kind as Bk;
    use crate::pot_slice::targets::{targets, Give};
    use crate::settings::model::Value as V;
    use crate::settings::{Loaded, Settings as St};
    use crate::slice::edit::{build, build_plan, Built};
    use crate::slice::generate::{generate_data, GenOpts as Go, Generated as Gd};
    use crate::slice::silver_rooms::{out_word, unread_links};

    fn real() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn empty(tag: &str) -> PB {
        let p: PB = std::env::temp_dir().join(format!("ootrr_compass_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    struct After<'a> {
        rf: &'a mut Romfs,
        outs: BM<String, Vec<u8>>,
    }

    impl After<'_> {
        fn graph(&self, path: &str) -> Ainb {
            Ainb::parse(&self.outs.get(path).cloned().unwrap_or_else(|| self.rf.read(path).unwrap())).unwrap()
        }

        fn scene(&mut self, f: &str) -> Byml {
            match self.outs.get(f) {
                Some(z) => Byml::parse(&self.rf.zs.decompress(z).unwrap()).unwrap(),
                None => self.rf.read_byml(f).unwrap(),
            }
        }

        fn sets(&self, c: &Claim) -> (String, Flags) {
            let mut a: Ainb = self.graph(&file_of(&c.module).unwrap());
            if let Some(n) = &c.call {
                let sub: String = a.el_name(named(&a, n).unwrap()).to_string();
                a = self.graph(&format!("Logic/{sub}.ainb"));
            }
            let at: usize = named(&a, &c.id).unwrap();
            let read = |i: usize| a.find_in(i, BOOL, DRIVE).and_then(|g| a.input(BOOL, g)).is_some_and(|x| x.src == at as i16);
            let flags: Flags = a.find_els(SET).into_iter().filter(|i| read(*i)).filter_map(|i| a.in_str(i, FLAG)).filter(|f| f.starts_with(STAMP_HEAD)).map(str::to_string).collect();
            (a.el_name(at).to_string(), flags)
        }

        fn nested(&mut self) -> (Flags, Flags) {
            let mut calls: BM<String, BS<(String, String)>> = BM::new();
            let mut graphs: Flags = BS::new();
            let mut strays: Flags = BS::new();
            for f in banc_files(self.rf).unwrap() {
                let y: Byml = self.scene(&f);
                for g in list(&y, GROUPS) {
                    let refs: &[Node] = g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]);
                    for r in refs.iter().filter(|r| text(r, "Id") == CALL) {
                        let path: &str = text(r, "Path");
                        let pre: &str = path.strip_suffix(&format!("/{CALL}")).unwrap();
                        let caller: &str = match pre.rsplit_once('/') {
                            Some((up, _)) => text(refs.iter().find(|x| text(x, "Path") == format!("{up}/{CALL}")).unwrap(), "Logic"),
                            None => text(g, "Logic"),
                        };
                        let from: String = file_of(caller).unwrap();
                        if !calls.contains_key(&from) {
                            let a: Ainb = self.graph(&from);
                            let all: BS<(String, String)> = (0..a.els.len()).filter_map(|i| a.prop_str(i, NAME).map(|n| (n.to_string(), a.el_name(i).to_string()))).collect();
                            calls.insert(from.clone(), all);
                        }
                        let graph: String = stem(&file_of(text(r, "Logic")).unwrap()).to_string();
                        if !calls[&from].contains(&(text(r, "InstanceName").to_string(), graph.clone())) {
                            strays.insert(format!("{f} {path} {graph}"));
                        }
                        graphs.insert(graph);
                    }
                }
            }
            (graphs, strays)
        }

        fn untagged(&mut self, graphs: &Flags) -> Vec<String> {
            let defs: Byml = self.scene(NODE_DEFS);
            let row: Node = Node::Map(vec![("Inputs".to_string(), Node::Map(Vec::new())), ("Tags".to_string(), Node::Arr(vec![Node::Str(PREFAB.to_string())]))]);
            graphs.iter().filter(|g| defs.root.get(g) != Some(&row)).cloned().collect()
        }
    }

    #[test]
    fn every_actor_of_a_stamped_check_drives_its_flag_and_no_other_one() {
        let Some(mut rf) = real() else { return };
        let m: Made = made(&wide());
        let pots: BS<String> = m.data().pots.locs.iter().map(|l| l.name.clone()).collect();
        let plan: Plan = Plan::of(m.data(), m.plan(&pots), &Tw::default());
        let work: PB = empty("stage");
        let mut outs: Vec<Out> = Vec::new();
        let missed: Vec<String> = plan.stage(&mut rf, &work, &mut outs, &BM::new()).unwrap();
        std::fs::remove_dir_all(&work).unwrap();
        assert!(missed.is_empty(), "{missed:?}");
        crate::staging::once("compass", outs.iter().map(|o| o.path.as_str())).unwrap();
        let want: BM<u64, Flags> = plan.want();
        let kept: BS<String> = outs.iter().filter(|o| o.path.starts_with("Logic/") && o.path.ends_with(".ainb") && o.old > 0).map(|o| stem(&o.path).to_string()).collect();
        for o in outs.iter().filter(|o| o.path.starts_with("Logic/") && o.path.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&o.z).unwrap();
            assert!(audit(&a).is_empty() && a.write().unwrap() == o.z, "{}", o.path);
            assert!(unread_links(&a).is_empty(), "{}", o.path);
            assert_eq!(o.old == 0, o.path.contains(BASE), "{}", o.path);
        }
        let mut now: After = After { rf: &mut rf, outs: outs.iter().map(|o| (o.path.clone(), o.z.clone())).collect() };
        let mut kinds: BM<String, usize> = BM::new();
        let mut seen: Flags = BS::new();
        for f in banc_files(now.rf).unwrap() {
            let was: Byml = now.rf.read_byml(&f).unwrap();
            let y: Byml = now.scene(&f);
            assert_eq!(list(&was, "Actors"), list(&y, "Actors"), "{f}");
            let owned: BM<u64, Claim> = claims(&y).unwrap();
            for a in list(&y, "Actors") {
                let Some((h, flags)) = hash_of(a).and_then(|h| want.get(&h).map(|x| (h, x))) else { continue };
                let (class, got): (String, Flags) = now.sets(&owned[&h]);
                assert_eq!(&got, flags, "{h} in {f}");
                assert_eq!(text(a, "Gyaml") == SKULL, class == GOLD, "{h} in {f} is a {class}");
                seen.extend(got);
                *kinds.entry(format!("{class} nested={}", owned[&h].call.is_some())).or_default() += 1;
            }
        }
        assert_eq!(seen, plan.taps.values().map(|t| t.flag.clone()).collect::<Flags>());
        println!("COMPASS stamped {kinds:?}, {} graphs edited in place, {} files", kept.len(), outs.len());
        for p in now.rf.list("Logic").unwrap().into_iter().filter(|p| p.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&now.rf.read(&p).unwrap()).unwrap();
            let called: Vec<&str> = (0..a.els.len()).map(|i| a.el_name(i)).filter(|n| kept.contains(*n)).collect();
            assert!(called.is_empty(), "{p} calls {called:?}, which is edited in place");
        }
        let (graphs, strays): (Flags, Flags) = now.nested();
        let mut game: After = After { rf: &mut rf, outs: BM::new() };
        let (vanilla, known): (Flags, Flags) = game.nested();
        let before: Byml = game.scene(NODE_DEFS);
        assert!(game.untagged(&vanilla).is_empty());
        assert!(known.len() == 1 && known.iter().all(|s| s.contains("Dodongo")), "{known:?}");
        assert_eq!(strays, known, "a nested row names another graph than its call");
        let split: Flags = graphs.iter().filter(|g| g.starts_with(BASE)).cloned().collect();
        println!("COMPASS nested graphs {} in the game, {} built, split {split:?}", vanilla.len(), graphs.len());
        assert!(!split.is_empty());
        let mut now: After = After { rf: &mut rf, outs: outs.iter().map(|o| (o.path.clone(), o.z.clone())).collect() };
        assert_eq!(now.untagged(&graphs), Vec::<String>::new(), "nested graphs without a {PREFAB} entry");
        let (Node::Map(was), Node::Map(rows)) = (before.root, now.scene(NODE_DEFS).root) else { panic!("the node list is not a map") };
        assert!(rows.windows(2).all(|w| w[0].0 < w[1].0), "the node list is out of order");
        let (added, rest): (Vec<(String, Node)>, Vec<(String, Node)>) = rows.into_iter().partition(|r| split.contains(&r.0));
        assert_eq!(added.len(), split.len());
        assert!(rest == was, "another entry of the node list changed");
    }

    #[test]
    fn a_new_skulltula_node_has_the_shape_the_game_gives_it() {
        let Some(rf) = real() else { return };
        let mut a: Ainb = Ainb::parse(&rf.read(GRAPH).unwrap()).unwrap();
        let game: usize = a.find_els(GOLD)[0];
        let own: usize = add_actor(&mut a, "Enemy_Skulltula_Gold_0001", SKULL).unwrap();
        let ins = |i: usize| -> Vec<String> { a.input_ids(i, BOOL).into_iter().filter_map(|g| a.input(BOOL, g)).map(|x| a.s(x.name).to_string()).collect() };
        let outs = |i: usize| -> Vec<String> { (0..a.params[i].ioe[BOOL][3]).filter_map(|k| out_word(&a, i, k as i16)).map(|w| a.s(w & 0x3fff_ffff).to_string()).collect() };
        assert_eq!(ins(own), ins(game));
        assert_eq!(outs(own), outs(game));
        assert_eq!(a.role(own), a.role(game));
    }

    #[test]
    fn a_nested_claim_names_the_call_of_its_graph() {
        let set = |k: &str, v: &str, r: &mut Node| {
            r.set(k, Node::Str(v.to_string()));
        };
        let mut inner: Node = link("Pot_1", 7);
        set("Path", "x1/Pot_1", &mut inner);
        let mut call: Node = link("AiGroup", 0);
        set("Path", "x1/AiGroup", &mut call);
        set("InstanceName", "Room_1", &mut call);
        let mut g: Node = Node::Map(vec![("Hash".to_string(), Node::U64(3))]);
        g.set("References", Node::Arr(vec![link("Pot_2", 8), inner, call]));
        let y: Byml = Byml { root: Node::Map(vec![(GROUPS.to_string(), Node::Arr(vec![g]))]), version: 7, big: false };
        let got: BM<u64, Claim> = claims(&y).unwrap();
        assert_eq!((got[&7].id.as_str(), got[&7].call.as_deref()), ("Pot_1", Some("Room_1")));
        assert_eq!((got[&8].group, got[&8].call.as_deref()), (3, None));
    }

    fn rows(y: &Byml, k: &str) -> BS<u32> {
        let all: &[Node] = y.root.get("Data").and_then(|d| d.get(k)).and_then(|a| a.as_arr()).unwrap();
        all.iter().filter_map(|r| r.get("Hash")).filter_map(|h| if let Node::U32(v) = h { Some(*v) } else { None }).collect()
    }

    fn check(f: &Cf, bools: &BS<u32>, ints: &BS<u32>, loc: &str) {
        match f {
            Cf::Bool(n) => assert!(n.len() < MAX_NAME && bools.contains(&hash(n)), "{loc}: {n} is not a saved flag"),
            Cf::IntPositive(n) => assert!(n.len() < MAX_NAME && ints.contains(&hash(n)), "{loc}: {n} is not a saved number"),
            Cf::Any(v) => v.iter().for_each(|x| check(x, bools, ints, loc)),
        }
    }

    fn find(p: &P, name: &str) -> Option<PB> {
        let all: Vec<PB> = std::fs::read_dir(p).ok()?.flatten().map(|e| e.path()).collect();
        all.iter().find(|q| q.is_file() && q.ends_with(name)).cloned().or_else(|| all.iter().filter(|q| q.is_dir()).find_map(|q| find(q, name)))
    }

    #[test]
    fn a_flying_pot_swapped_to_an_enemy_is_tracked_by_the_flag_its_pickup_already_saves() {
        let d: Data = Data::load().unwrap();
        let name: String = d.pots.locs.iter().find(|l| Bk::of(&l.kind) == Some(Bk::Flying)).unwrap().name.clone();
        let seed: Sf = Sf::new("s", &St::default(), "g", BM::from([(name.clone(), "Rupees (20)".to_string())])).unwrap();
        let ts: Vec<Give> = targets(&d, &seed).unwrap();
        let saved: BM<&str, String> = crate::pot_slice::apply::flags(&ts);
        let pots: Vec<Pot> = ts.iter().map(|t| Pot { give: t.clone(), flag: saved[t.name.as_str()].clone() }).collect();
        let low: u64 = d.pots.get(&name).unwrap().refs.iter().map(|r| r.hash).min().unwrap();
        assert_eq!(saved.get(name.as_str()), crate::pot_slice::twin::flag_of([low].into_iter()).as_ref());
        assert_eq!(untwinned(&d, &seed, &Tw::default(), &[]), BS::from([name]));
        assert!(untwinned(&d, &seed, &Tw::default(), &pots).is_empty());
    }

    #[test]
    fn every_tracked_check_of_a_built_mod_has_its_flag_in_the_flag_list() {
        let Some(mut rf) = real() else { return };
        let d: Data = Data::load().unwrap();
        let mut s: St = St::default();
        for (k, v) in wide() {
            s.set(k, v).unwrap();
        }
        s.set(crate::progressive_compasses::SETTING, V::s(crate::progressive_compasses::ENHANCED)).unwrap();
        let g: Gd = generate_data(&d, &s, "compass build", &Go::default()).unwrap();
        let seed: Sf = g.seed_file;
        let load: PB = empty("build");
        let b: Built = build(&seed, &ootrr_game::test_romfs::path(), &load, "compass").unwrap();
        assert!(!b.report.contains("cannot be tracked"), "{}", b.report);
        let file: PB = find(&load, LIST_PATH.rsplit('/').next().unwrap()).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(&file).unwrap()).unwrap()).unwrap();
        let [map, pics, menu]: [Vec<u8>; 3] = [crate::compass_tracker::pins::MAP_PARAM, crate::flair::hud::BNTX_PATH, crate::map_tracker::menu::MAP_AINB].map(|p| std::fs::read(find(&load, p.rsplit('/').next().unwrap()).unwrap()).unwrap());
        std::fs::remove_dir_all(&load).unwrap();
        crate::compass_tracker::pins::tests::built(&mut rf, &y, &map, &pics, &menu);
        let (bools, ints): (BS<u32>, BS<u32>) = (rows(&y, "Bool"), rows(&y, "Int"));
        let loaded: Loaded = seed.settings().unwrap();
        let p: Sp = build_plan(&loaded.settings, &seed).unwrap().0;
        let d: Data = crate::child_wallet::with(crate::bombchu_bag::pool::with(d, p.bag), p.child_wallet);
        let plan: Plan = Plan::new(&d, &p, &seed, &Tw::default(), &[]).unwrap();
        let (mut n, mut old): (usize, usize) = (0, 0);
        for c in plan.areas.values().flatten() {
            n += 1;
            let Some(l) = d.pots.get(&c.loc) else {
                check(&c.flag, &bools, &ints, &c.loc);
                continue;
            };
            let low: u64 = l.refs.iter().map(|r| r.hash).min().unwrap();
            let twin: String = crate::pot_slice::twin::flag_of([low].into_iter()).unwrap();
            let own: bool = bools.contains(&hash(&stamp_flag(low)));
            assert!(own || bools.contains(&hash(&twin)), "{}", c.loc);
            old += usize::from(own);
        }
        println!("COMPASS {n} tracked checks have their flag, {old} breakables without a gold twin on every copy");
        assert!(n > 500, "{n}");
    }
}
