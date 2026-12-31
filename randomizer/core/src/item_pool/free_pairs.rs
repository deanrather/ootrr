use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::Path as P;

use crate::ainb::{retitle, Ainb, Input};
use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{fresh, vec3};
use crate::difficulty::gates::id_for;
use crate::enemy_insanity::give::{actors, checked, list, put_out, source, static_of, stem, tag_of, Files};
use crate::error::{Error as E, Res};
use crate::gerudo_card::rewire;
use crate::item_pool::need::NeedRule;
use crate::item_pool::pair_logic::{choose, emit_need, module, names, settle, Alt, BoolOut, Builder, Member, Module, SEED};
use crate::placement::hash_of;
use crate::pot_slice::twin::alt_hash;
use crate::pot_slice::twin::logic::{setter, BOOL, CHUNK, CREATE, GRAPH};
use crate::pot_slice::twin::place::{before, claim, claimed, clusters, copy_of, extend, free, group, ids, Claim, LINKS, PRESENCE};
use crate::pot_slice::twin::steer::{can, double, file_of, node_of};
use crate::pots::DROP;
use crate::romfs::Romfs;
use crate::slice::chest_targets::Target;
use crate::slice::data::Data;
use crate::slice::edit::Edited;
use crate::slice::pickups as pu;
use crate::slice::silver_rooms::mark_read;
use crate::slice::skull_edit::{Drop, SKULL};
use crate::slice::skull_kit::kit_actor;
use crate::staging::Out;

pub const FREE_HEAD: &str = "RandoFree.";
pub const SKULL_HEAD: &str = "RandoSkull.";
const ANCHOR: &str = "HeartPieceAnchor";
const GIMMICK: &str = "Logic/Gimmick_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub loc: String,
    pub hash: u64,
    pub file: String,
    pub flag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skull {
    pub of: String,
    pub id: String,
    pub rule: NeedRule,
    pub first: String,
    pub second: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    pub from: String,
    pub path: String,
    pub skulls: Vec<Skull>,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub spots: Vec<Spot>,
    pub skulls: Vec<Spot>,
    pub drops: Vec<Drop>,
    pub graphs: Vec<(String, Vec<u8>)>,
    pub copies: Vec<Copy>,
    pub single: BS<String>,
    pub guarded: BS<String>,
}

pub struct Job<'a> {
    pub d: &'a Data,
    pub alts: &'a BM<String, Alt>,
    pub ts: &'a [Target],
    pub lifts: &'a BM<String, f32>,
    pub drops: &'a [Drop],
    pub souls: bool,
}

fn skull_flags(flag: &str) -> [String; 2] {
    [format!("{flag}.First"), format!("{flag}.Second")]
}

impl Plan {
    pub fn picks(&self) -> Vec<u64> {
        let mut v: BS<u64> = self.spots.iter().map(|s| alt_hash(s.hash)).collect();
        v.extend(self.skulls.iter().map(|s| alt_hash(s.hash)).flat_map(|h| [h, h ^ 2]));
        v.into_iter().collect()
    }

    pub fn flags(&self) -> Vec<String> {
        let mut v: BS<String> = self.spots.iter().map(|s| s.flag.clone()).collect();
        v.extend(self.skulls.iter().flat_map(|s| skull_flags(&s.flag)));
        v.into_iter().collect()
    }

    pub fn locs(&self) -> BS<String> {
        self.spots.iter().chain(&self.skulls).map(|s| s.loc.clone()).collect()
    }

    pub fn note(&self) -> Option<String> {
        if self.spots.is_empty() && self.skulls.is_empty() && self.single.is_empty() && self.guarded.is_empty() {
            return None;
        }
        let n = |v: &[Spot]| -> usize { v.iter().map(|s| s.loc.as_str()).collect::<BS<&str>>().len() };
        Some(format!(
            "Spare item spots: {} ground items and {} Gold Skulltulas turn into Rupees when the map loads and the item is not needed ({} logic graphs). {} ground items always show the item, and {} Gold Skulltulas decide when their item is picked up.",
            n(&self.spots),
            n(&self.skulls),
            self.graphs.len() + self.copies.len(),
            self.single.len(),
            self.guarded.len()
        ))
    }
}

fn gyaml(a: &Node) -> &str {
    a.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("")
}

fn find(y: &Byml, h: u64) -> Option<&Node> {
    let mut hits: Vec<&Node> = actors(y).iter().filter(|a| hash_of(a) == Some(h)).take(2).collect();
    if hits.len() == 1 { hits.pop() } else { None }
}

fn linked(y: &Byml, h: u64) -> bool {
    let links = |a: &Node| a.get(LINKS).and_then(|l| l.as_arr()).unwrap_or(&[]).iter().any(|l| l.get("Dst") == Some(&Node::U64(h)));
    actors(y).iter().any(|a| gyaml(a) != ANCHOR && links(a))
}

fn plain(y: &Byml, t: &Target) -> bool {
    find(y, t.hash).is_some_and(|a| gyaml(a) == t.new_actor && a.get(PRESENCE).is_none() && a.get("Name").is_none()) && !claimed(y, t.hash) && !linked(y, t.hash)
}

fn home(fs: &mut Files, rf: &mut Romfs, t: &Target, f: &str) -> Res<Option<String>> {
    let Some(stat) = static_of(f).filter(|s| fs.all.contains(s)) else { return Ok(None) };
    if !plain(&fs.get(rf, f)?.0, t) {
        return Ok(None);
    }
    let y: &Byml = &fs.get(rf, &stat)?.0;
    let alone: bool = stat == f || (find(y, t.hash).is_none() && !claimed(y, t.hash) && !linked(y, t.hash));
    Ok(alone.then_some(stat))
}

fn lower(a: &mut Node, by: f32) -> Res<()> {
    let at: [f32; 3] = vec3(a, "Translate").ok_or(E::Format("free pairs: a ground item has no position"))?;
    a.set("Translate", crate::difficulty::ambush::floats([at[0], at[1] - by, at[2]]));
    Ok(())
}

fn ground(rf: &mut Romfs, j: &Job, fs: &mut Files, tags: &mut BS<u16>, out: &mut Plan) -> Res<()> {
    let mut by: BM<&str, BM<(u64, &str), &Target>> = BM::new();
    for t in j.ts.iter().filter(|t| j.alts.contains_key(&t.name) && j.d.cat.by_name(&t.name).is_some_and(pu::is_world)) {
        by.entry(t.name.as_str()).or_default().extend(t.files.iter().map(|f| ((t.hash, f.as_str()), t)));
    }
    let mut here: BM<String, Vec<(Spot, &Target)>> = BM::new();
    for (loc, copies) in by {
        let mut homes: Vec<Option<String>> = Vec::new();
        for (&(_, f), t) in &copies {
            homes.push(if pu::needs_row(loc) { None } else { home(fs, rf, t, f)? });
        }
        let Some(homes) = homes.into_iter().collect::<Option<Vec<String>>>() else {
            out.single.insert(loc.to_string());
            continue;
        };
        let first: u64 = copies.keys().map(|k| k.0).min().unwrap_or(0);
        let flag: String = format!("{FREE_HEAD}{first:016x}");
        let alt: &Alt = &j.alts[loc];
        for ((&(h, f), t), stat) in copies.iter().zip(homes) {
            let mut a: Node = {
                let l: &mut Vec<Node> = list(&mut fs.get(rf, f)?.0)?;
                let k: usize = l.iter().position(|a| hash_of(a) == Some(h)).ok_or(E::Format("free pairs: a ground item left its map"))?;
                l.remove(k)
            };
            fs.dirty.insert(f.to_string());
            a.set(PRESENCE, before(&flag));
            let mut b: Node = copy_of(&a, &alt.pick, alt_hash(h));
            lower(&mut b, j.lifts.get(&t.new_actor).copied().unwrap_or(0.0))?;
            let (y, raw): &mut (Byml, Vec<u8>) = fs.get(rf, &stat)?;
            free(y, raw, alt_hash(h), h)?;
            list(y)?.extend([a, b]);
            fs.dirty.insert(stat.clone());
            here.entry(stat.clone()).or_default().push((Spot { loc: loc.to_string(), hash: h, file: stat, flag: flag.clone() }, t));
        }
    }
    if here.is_empty() {
        return Ok(());
    }
    let template: Vec<u8> = rf.read(GRAPH)?;
    for (stat, spots) in here {
        let (y, raw): &mut (Byml, Vec<u8>) = fs.get(rf, &stat)?;
        let hashes: Vec<Vec<u64>> = spots.iter().map(|(s, _)| vec![s.hash, alt_hash(s.hash)]).collect();
        for (i, part) in clusters(y, &hashes, CHUNK).into_iter().enumerate() {
            let mut taken: Vec<String> = Vec::new();
            let mut refs: Vec<(String, u64)> = Vec::new();
            let mut ms: Vec<Member> = Vec::new();
            for (s, t) in part.iter().map(|k| &spots[*k]) {
                let alt: &Alt = &j.alts[&s.loc];
                for (actor, h) in [(&t.new_actor, s.hash), (&alt.pick, alt_hash(s.hash))] {
                    let id: String = id_for(actor, &format!("{SEED} {stat} {h}"), &taken);
                    taken.push(id.clone());
                    refs.push((id, h));
                }
                let n: usize = taken.len();
                ms.push(Member { primary: taken[n - 2].clone(), fallback: taken[n - 1].clone(), rule: alt.rule.clone(), flag: s.flag.clone() });
            }
            let m: Module = module(&template, &format!("{stat} {i}"), &ms, tags)?;
            group(y, fresh(&[raw.as_slice()], &format!("{SEED} {stat} group {i}")), &m.module, &refs)?;
            out.graphs.push((m.path, m.graph));
        }
        out.spots.extend(spots.into_iter().map(|s| s.0));
    }
    Ok(())
}

fn splits(a: &Ainb, id: &str) -> bool {
    let made = |i: usize| created(a, i).is_ok_and(|(_, x)| x.src >= 0 || x.val.iter().any(|b| *b != 0));
    can(a, id) && node_of(a, id).is_some_and(|n| made(n.0))
}

fn steered(fs: &mut Files, rf: &mut Romfs, f: &str, h: u64) -> Res<Option<Claim>> {
    let y: &Byml = &fs.get(rf, f)?.0;
    if find(y, h).is_none_or(|a| gyaml(a) != SKULL) {
        return Ok(None);
    }
    let Some(c) = claim(y, h) else { return Ok(None) };
    let Some(path) = file_of(&c.module).filter(|p| p.starts_with(GIMMICK)) else { return Ok(None) };
    if !rf.has(&path)? {
        return Ok(None);
    }
    Ok(splits(&Ainb::parse(&rf.read(&path)?)?, &c.id).then_some(c))
}

fn skulls(rf: &mut Romfs, j: &Job, fs: &mut Files, tags: &mut BS<u16>, out: &mut Plan) -> Res<()> {
    let mut by: BM<&str, BS<u64>> = BM::new();
    for x in j.drops.iter().filter(|x| j.alts.contains_key(&x.name)) {
        by.entry(x.name.as_str()).or_default().insert(x.hash);
    }
    let want: BS<u64> = by.values().flatten().copied().collect();
    if want.is_empty() {
        return Ok(());
    }
    let files: Vec<String> = fs.holding(&want);
    let mut groups: BM<(String, u64), (String, Vec<(String, Spot)>)> = BM::new();
    for (loc, hs) in by {
        let mut claims: Vec<(String, Option<Claim>)> = Vec::new();
        let h: u64 = hs.first().copied().unwrap_or(0);
        for f in &files {
            if actors(&fs.get(rf, f)?.0).iter().any(|a| hash_of(a) == Some(h)) {
                claims.push((f.clone(), steered(fs, rf, f, h)?));
            }
        }
        if claims.is_empty() {
            return Err(E::Msg(format!("free pairs: {loc} is in no edited map file")));
        }
        if j.souls || hs.len() > 1 || claims.iter().any(|c| c.1.is_none()) {
            out.guarded.insert(loc.to_string());
            continue;
        }
        let alt: &Alt = &j.alts[loc];
        let new: u64 = alt_hash(h);
        let kit: String = kit_actor(&alt.pick);
        for (f, c) in claims.into_iter().filter_map(|(f, c)| c.map(|c| (f, c))) {
            let (y, raw): &mut (Byml, Vec<u8>) = fs.get(rf, &f)?;
            free(y, raw, new, h)?;
            free(y, raw, new ^ 2, h)?;
            let mut b: Node = copy_of(find(y, h).ok_or(E::Format("free pairs: a skulltula left its map"))?, SKULL, new);
            b.get_mut("Dynamic").ok_or(E::Format("free pairs: a skulltula has no drop"))?.set(DROP, Node::Str(kit.clone()));
            list(y)?.push(b);
            fs.dirty.insert(f.clone());
            let s: Spot = Spot { loc: loc.to_string(), hash: h, file: f.clone(), flag: format!("{SKULL_HEAD}{h:016x}") };
            groups.entry((f, c.group)).or_insert_with(|| (c.module, Vec::new())).1.push((c.id, s));
        }
        out.drops.push(Drop { name: loc.to_string(), item: alt.pick.clone(), hash: new, actor: kit });
    }
    for ((f, g), (from, spots)) in groups {
        let y: &mut Byml = &mut fs.get(rf, &f)?.0;
        let mut taken: Vec<String> = ids(y, g);
        let mut refs: Vec<(String, u64)> = Vec::new();
        let mut made: Vec<Skull> = Vec::new();
        for (of, s) in &spots {
            let id: String = id_for(SKULL, &format!("{SEED} {f} {}", s.hash), &taken);
            taken.push(id.clone());
            refs.push((id.clone(), alt_hash(s.hash)));
            let [first, second]: [String; 2] = skull_flags(&s.flag);
            made.push(Skull { of: of.clone(), id, rule: j.alts[&s.loc].rule.clone(), first, second });
        }
        let (module, path): (String, String) = names(tag_of(&format!("{SEED} {f} skull {g}"), tags));
        extend(y, g, &from, &module, &refs)?;
        let file: String = file_of(&from).ok_or(E::Format("free pairs: a skulltula group runs no graph"))?;
        out.copies.push(Copy { from: file, path, skulls: made });
        out.skulls.extend(spots.into_iter().map(|s| s.1));
    }
    Ok(())
}

pub fn apply(rf: &mut Romfs, j: &Job, edits: &mut Vec<Edited>) -> Res<Plan> {
    let mut out: Plan = Plan::default();
    if j.alts.is_empty() {
        return Ok(out);
    }
    let mut fs: Files = Files::new(rf, edits)?;
    let mut tags: BS<u16> = BS::new();
    ground(rf, j, &mut fs, &mut tags, &mut out)?;
    skulls(rf, j, &mut fs, &mut tags, &mut out)?;
    fs.write()?;
    for path in out.graphs.iter().map(|g| &g.0).chain(out.copies.iter().map(|c| &c.path)) {
        if rf.has(path)? {
            return Err(E::Msg(format!("free pairs: the game already ships {path}")));
        }
    }
    Ok(out)
}

fn created(a: &Ainb, i: usize) -> Res<(usize, Input)> {
    let g: usize = a.find_in(i, BOOL, CREATE).ok_or(E::Format("free pairs: a skulltula node has no create input"))?;
    Ok((g, a.input(BOOL, g).ok_or(E::Format("free pairs: a create input is out of range"))?))
}

fn drive(a: &mut Ainb, i: usize, by: BoolOut) -> Res<()> {
    let (g, x): (usize, Input) = created(a, i)?;
    mark_read(a, by.el, by.out)?;
    if x.src >= 0 {
        return rewire(a, i, g, x.src, x.name, by.el, by.out);
    }
    let src: i16 = i16::try_from(by.el).map_err(|_| E::Format("free pairs: the graph is too long"))?;
    a.link_bool(i, CREATE, src, by.out)
}

fn split(a: &mut Ainb, s: &Skull) -> Res<()> {
    let one: usize = node_of(a, &s.of).ok_or(E::Format("free pairs: the graph lost its skulltula"))?.0;
    let x: Input = created(a, one)?.1;
    let made: Option<BoolOut> = usize::try_from(x.src).ok().map(|el| BoolOut { el, out: x.plug });
    let mut b: Builder = Builder::new(a, &format!("{SEED} {}", s.id));
    let first: BoolOut = b.flag(&s.first)?;
    let second: BoolOut = b.flag(&s.second)?;
    let start: BoolOut = match made {
        Some(m) => m,
        None => {
            let off: BoolOut = b.not(first)?;
            b.any(&[first, off])?
        }
    };
    let open: BoolOut = b.not(second)?;
    let need: BoolOut = emit_need(&mut b, &s.rule)?;
    let new: BoolOut = b.all(&[open, need])?;
    let want: BoolOut = b.any(&[first, new])?;
    let ready: BoolOut = settle(&mut b, start)?;
    let (take, other): (BoolOut, BoolOut) = choose(&mut b, ready, want)?;
    let gates: [BoolOut; 2] = match made {
        Some(m) => [b.all(&[m, take])?, b.all(&[m, other])?],
        None => [take, other],
    };
    let two: usize = double(a, &s.of, &s.id, Some([take, other]))?;
    for (i, gate, flag) in [(one, gates[0], &s.first), (two, gates[1], &s.second)] {
        drive(a, i, gate)?;
        mark_read(a, i, 0)?;
        setter(a, &format!("{SEED} {flag} set"), flag, (i, 0))?;
    }
    Ok(())
}

pub fn build(raw: &[u8], path: &str, ss: &[Skull]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    retitle(&mut a, stem(path));
    for s in ss {
        split(&mut a, s)?;
    }
    checked(&a, path)
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, plan: &Plan) -> Res<()> {
    for (path, bytes) in &plan.graphs {
        put_out(outs, path.clone(), 0, bytes.clone());
    }
    for c in &plan.copies {
        let raw: Vec<u8> = source(rf, work, outs, &c.from)?;
        put_out(outs, c.path.clone(), 0, build(&raw, &c.path, &c.skulls)?);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
