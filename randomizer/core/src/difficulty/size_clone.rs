use std::collections::BTreeMap as Map;
use std::fs;
use std::path::PathBuf as PB;

use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::difficulty::size_data::{self as sd, Globals, SizeSpec, SizeTable, Tier};
use crate::difficulty::size_shapes::{self as ss, entry, unwork};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::{ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::sizes::pack_size;
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const COMPONENTS: &str = "Components";
pub const MODEL_KEY: &str = "ModelInfoRef";
pub const PHYSICS_KEY: &str = "PhysicsRef";
pub const LIFE_KEY: &str = "LifeRef";
pub const TABLE_KEY: &str = "GameParameterTableRef";
pub const BALANCE_KEY: &str = "GameBalanceClientRef";
pub const SENSE_KEY: &str = "PerceptionReceiverRef";
pub const ATTACK_COMP: &str = "gamebalance_AttackParam";
pub const MOVE_COMP: &str = "MovementParam";
pub const INTERVAL_KEY: &str = "AttackIntervalRef";
pub const LIFE_PARAMS: &str = "LifeParameters";
pub const MAX_LIFE: &str = "MaxLife";
pub const ATTACK_POWER: &str = "BaseAttackPower";
pub const SCALE_KEY: &str = "DebugModelScale";
pub const ANIMS_KEY: &str = "ModelVariationAnims";
pub const FRAME_KEY: &str = "Frame";
pub const SIGHT: &str = "SightParam";
pub const SPEED_TAIL: &str = "Speed";
pub const ROTATE: &str = "Rotate";
pub const INTERVALS: &[&str] = &["ShortIntervalMin", "ShortIntervalMax", "MediumIntervalMin", "MediumIntervalMax", "LongIntervalMin", "LongIntervalMax"];
pub const SIGHT_RANGES: &[&str] = &["DiscoverHorizontalRange", "AlertHorizontalRange", "TrackHorizontalRange"];
pub const AXES: [&str; 3] = ["X", "Y", "Z"];
pub const NO_SHOULDER: &str = "its standing collision prism leaves HeightShoulder to an engine default the mod does not know";
pub const HASH_MAP: &str = "its controller set holds a BYML hash map (KinematicsCalcTiming) that the BYML writer cannot write back";
pub const UNSCALABLE: &[(&str, &str)] = &[
    ("Enemy_Amos", NO_SHOULDER),
    ("Enemy_Octorok", NO_SHOULDER),
    ("Enemy_Peahat", NO_SHOULDER),
    ("Enemy_Peahat_AircraftCarrier", NO_SHOULDER),
    ("Enemy_Wolfos", NO_SHOULDER),
    ("Enemy_Beamos", HASH_MAP),
    ("Enemy_C_BeamosLongRange", HASH_MAP),
    ("Enemy_Biri", HASH_MAP),
    ("Enemy_C_Gerudo", HASH_MAP),
    ("Enemy_Dekubaba", HASH_MAP),
    ("Enemy_Tailpasaran", HASH_MAP),
];

pub fn scalable(kind: &str) -> bool {
    !UNSCALABLE.iter().any(|(k, _)| *k == kind)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub class: String,
    pub applied: Vec<String>,
    pub skipped: Vec<String>,
}

pub fn file_for(src: &str, class: &str) -> Res<String> {
    let (dir, name): (&str, &str) = src.rsplit_once('/').ok_or_else(|| E::Msg(format!("enemy sizes: {src} has no folder")))?;
    let ext: &str = name.split_once('.').ok_or_else(|| E::Msg(format!("enemy sizes: {src} has no extension")))?.1;
    Ok(format!("{dir}/{class}.{ext}"))
}

pub fn owned_by(path: &str, class: &str) -> bool {
    let file: &str = path.rsplit('/').next().unwrap_or(path);
    let stem: &str = file.split('.').next().unwrap_or(file);
    stem == class || stem.strip_prefix(class).is_some_and(|t| t.starts_with('_'))
}

pub fn comp_ref(es: &[Entry], file: &str, key: &str) -> Option<String> {
    let mut at: String = file.to_string();
    for _ in 0..ss::MAX_DEPTH {
        let y: Byml = Byml::parse(&entry(es, &at)?.data).ok()?;
        if let Some(v) = y.root.get(COMPONENTS).and_then(|c| c.get(key)).and_then(Node::as_str) {
            let p: &str = v.strip_prefix('?').unwrap_or(v);
            return (!p.is_empty()).then(|| p.to_string());
        }
        at = ss::parent_path(&y)?;
    }
    None
}

pub fn effective(es: &[Entry], p: &str) -> Res<Node> {
    let mut chain: Vec<Byml> = Vec::new();
    let mut at: Option<String> = Some(p.to_string());
    while let Some(cur) = at {
        if chain.len() >= ss::MAX_DEPTH {
            return Err(E::Msg(format!("enemy sizes: {p} has more than {} parents", ss::MAX_DEPTH)));
        }
        let Some(e) = entry(es, &cur) else {
            if chain.is_empty() {
                return Err(E::Msg(format!("enemy sizes: {p} is not in the pack")));
            }
            break;
        };
        let y: Byml = ss::parse(&e.data, &cur)?;
        at = ss::parent_path(&y);
        chain.push(y);
    }
    let mut root: Node = Node::Map(Vec::new());
    for y in chain.iter().rev() {
        ss::merge(&mut root, &y.root);
    }
    Ok(root)
}

fn f32_of(n: Option<&Node>) -> Option<f32> {
    match n? {
        Node::F32(v) => Some(*v),
        Node::F64(v) => Some(*v as f32),
        Node::I32(v) => Some(*v as f32),
        _ => None,
    }
}

fn i32_of(n: Option<&Node>) -> Option<i32> {
    match n? {
        Node::I32(v) => Some(*v),
        Node::U32(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

pub fn model_scale(n: &Node) -> [f32; 3] {
    let s: Option<&Node> = n.get(SCALE_KEY);
    AXES.map(|a| f32_of(s.and_then(|v| v.get(a))).unwrap_or(1.0))
}

fn vec3(v: [f32; 3]) -> Node {
    Node::Map(AXES.iter().zip(v).map(|(k, x)| (k.to_string(), Node::F32(x))).collect())
}

struct Work<'a> {
    base: &'a [Entry],
    kind: &'a str,
    class: &'a str,
    added: Vec<Entry>,
    comps: Vec<(String, String)>,
}

impl<'a> Work<'a> {
    fn actor(&self) -> String {
        pk::actor_file(self.kind)
    }

    fn put(&mut self, name: &str, data: Vec<u8>) -> Res<()> {
        if self.base.iter().any(|e| e.name == name) {
            return Err(E::Msg(format!("enemy sizes: {} would overwrite the shared file {name}", self.class)));
        }
        if !owned_by(name, self.class) {
            return Err(E::Msg(format!("enemy sizes: {} would add {name}, which is not named after it", self.class)));
        }
        match self.added.iter_mut().find(|e| e.name == name) {
            Some(e) => e.data = data,
            None => self.added.push(Entry { name: name.to_string(), data }),
        }
        Ok(())
    }

    fn added_byml(&self, name: &str) -> Res<Byml> {
        ss::parse(&entry(&self.added, name).ok_or_else(|| E::Msg(format!("enemy sizes: {name} was not copied")))?.data, name)
    }

    fn store(&mut self, name: &str, y: &Byml) -> Res<()> {
        let data: Vec<u8> = y.write()?;
        self.put(name, data)
    }

    fn copy(&mut self, src: &str) -> Res<String> {
        let to: String = file_for(src, self.class)?;
        if entry(&self.added, &to).is_none() {
            let data: Vec<u8> = entry(self.base, src).ok_or_else(|| E::Msg(format!("enemy sizes: {src} is not in the pack")))?.data.clone();
            self.put(&to, data)?;
        }
        Ok(to)
    }

    fn src_of(&self, key: &str) -> Option<String> {
        comp_ref(self.base, &self.actor(), key).filter(|p| entry(self.base, p).is_some())
    }

    fn own(&mut self, key: &str, src: &str) -> Res<String> {
        if let Some((_, to)) = self.comps.iter().find(|(k, _)| k == key) {
            return Ok(to.clone());
        }
        let to: String = self.copy(src)?;
        self.comps.push((key.to_string(), to.clone()));
        Ok(to)
    }

    fn table_src(&self, key: &str) -> Option<(String, String)> {
        let table: String = self.src_of(TABLE_KEY)?;
        let src: String = comp_ref(self.base, &table, key).filter(|p| entry(self.base, p).is_some())?;
        Some((table, src))
    }

    fn own_in_table(&mut self, key: &str, table: &str, src: &str) -> Res<String> {
        let tto: String = self.own(TABLE_KEY, table)?;
        let to: String = self.copy(src)?;
        let mut t: Byml = self.added_byml(&tto)?;
        if t.root.get(COMPONENTS).is_none() {
            t.root.set(COMPONENTS, Node::Map(Vec::new()));
        }
        let c: &mut Node = t.root.get_mut(COMPONENTS).ok_or(E::Format("enemy sizes: a parameter table has no components"))?;
        c.set(key, Node::Str(format!("?{to}")));
        self.store(&tto, &t)?;
        Ok(to)
    }

    fn set_value(&mut self, file: &str, key: &str, v: Node) -> Res<()> {
        let mut y: Byml = self.added_byml(file)?;
        y.root.set(key, v);
        self.store(file, &y)
    }
}

fn model(w: &mut Work, s: &SizeSpec, r: &mut Report) -> Res<()> {
    let src: String = w.src_of(MODEL_KEY).ok_or_else(|| E::Msg(format!("enemy sizes: {} has no model file in its pack", w.kind)))?;
    let eff: Node = effective(w.base, &src)?;
    let was: [f32; 3] = model_scale(&eff);
    let now: [f32; 3] = was.map(|x| (x as f64 * s.scale) as f32);
    let to: String = w.own(MODEL_KEY, &src)?;
    w.set_value(&to, SCALE_KEY, vec3(now))?;
    r.applied.push(format!("{SCALE_KEY} {:?} to {:?}", was, now));
    if let Some(f) = s.overrides.color_frame {
        let mut anims: Vec<Node> = eff.get(ANIMS_KEY).and_then(Node::as_arr).map(|a| a.to_vec()).unwrap_or_default();
        match anims.first_mut() {
            Some(first) => {
                first.set(FRAME_KEY, Node::F32(f));
                w.set_value(&to, ANIMS_KEY, Node::Arr(anims))?;
                r.applied.push(format!("colour frame {f}"));
            }
            None => r.skipped.push("colour: the model has no colour variations".to_string()),
        }
    }
    Ok(())
}

fn physics(w: &mut Work, s: &SizeSpec, r: &mut Report) -> Res<()> {
    let src: String = w.src_of(PHYSICS_KEY).ok_or_else(|| E::Msg(format!("enemy sizes: {} has no physics file in its pack", w.kind)))?;
    let made: Vec<Entry> = ss::physics_entries(w.base, w.kind, w.class, &src, s.scale as f32)?;
    let shapes: usize = made.len().saturating_sub(2);
    for e in made {
        w.put(&e.name, e.data)?;
    }
    w.comps.push((PHYSICS_KEY.to_string(), ss::physics_file(w.class)));
    r.applied.push(format!("collision: {shapes} shapes scaled"));
    Ok(())
}

fn life(w: &mut Work, s: &SizeSpec, g: &Globals, r: &mut Report) -> Res<()> {
    let Some(src) = w.src_of(LIFE_KEY) else {
        r.skipped.push("life: no life component in the pack".to_string());
        return Ok(());
    };
    let eff: Node = effective(w.base, &src)?;
    let Some(lp) = eff.get(LIFE_PARAMS).and_then(Node::as_str).and_then(unwork).filter(|p| entry(w.base, p).is_some()) else {
        r.skipped.push("life: the life parameters are not in the pack".to_string());
        return Ok(());
    };
    let Some(was) = i32_of(effective(w.base, &lp)?.get(MAX_LIFE)) else {
        r.skipped.push("life: no MaxLife".to_string());
        return Ok(());
    };
    let now: i32 = sd::max_life(was, s, g);
    let to: String = w.own(LIFE_KEY, &src)?;
    let lto: String = w.copy(&lp)?;
    w.set_value(&lto, MAX_LIFE, Node::I32(now))?;
    w.set_value(&to, LIFE_PARAMS, Node::Str(pk::work(&lto)))?;
    r.applied.push(format!("{MAX_LIFE} {was} to {now}"));
    Ok(())
}

fn attack(w: &mut Work, s: &SizeSpec, g: &Globals, r: &mut Report) -> Res<()> {
    let Some((table, src)) = w.table_src(ATTACK_COMP) else {
        r.skipped.push("damage: no attack table in the pack".to_string());
        return Ok(());
    };
    let Some(was) = i32_of(effective(w.base, &src)?.get(ATTACK_POWER)) else {
        r.skipped.push("damage: no BaseAttackPower".to_string());
        return Ok(());
    };
    let now: i32 = sd::attack_power(was, s, g);
    let to: String = w.own_in_table(ATTACK_COMP, &table, &src)?;
    w.set_value(&to, ATTACK_POWER, Node::I32(now))?;
    r.applied.push(format!("{ATTACK_POWER} {was} to {now}"));
    Ok(())
}

pub fn speeds(eff: &Node, s: &SizeSpec, g: &Globals) -> Vec<(String, f32, f32)> {
    let Node::Map(m) = eff else { return Vec::new() };
    m.iter()
        .filter(|(k, _)| k.ends_with(SPEED_TAIL))
        .filter_map(|(k, v)| {
            let was: f32 = f32_of(Some(v))?;
            let now: f32 = if k.contains(ROTATE) { sd::turn_speed(was, s) } else { sd::move_speed(was, s, g) };
            Some((k.clone(), was, now))
        })
        .collect()
}

fn movement(w: &mut Work, s: &SizeSpec, g: &Globals, r: &mut Report) -> Res<()> {
    let Some((table, src)) = w.table_src(MOVE_COMP) else {
        r.skipped.push("speed: no movement file in the pack".to_string());
        return Ok(());
    };
    let list: Vec<(String, f32, f32)> = speeds(&effective(w.base, &src)?, s, g);
    if list.is_empty() {
        r.skipped.push("speed: the movement file has no speeds".to_string());
        return Ok(());
    }
    let to: String = w.own_in_table(MOVE_COMP, &table, &src)?;
    let mut y: Byml = w.added_byml(&to)?;
    for (k, _, now) in &list {
        y.root.set(k, Node::F32(*now));
    }
    w.store(&to, &y)?;
    r.applied.push(format!("speed: {} values", list.len()));
    Ok(())
}

pub fn interval_src(es: &[Entry], gbc: &str) -> Option<String> {
    ss::lookup(es, gbc, INTERVAL_KEY).as_ref().and_then(Node::as_str).and_then(unwork).filter(|p| entry(es, p).is_some())
}

fn intervals(w: &mut Work, s: &SizeSpec, r: &mut Report) -> Res<()> {
    let Some(gbc) = w.src_of(BALANCE_KEY) else {
        r.skipped.push("attack interval: no balance file in the pack".to_string());
        return Ok(());
    };
    let Some(src) = interval_src(w.base, &gbc) else {
        r.skipped.push("attack interval: no interval file in the pack".to_string());
        return Ok(());
    };
    let eff: Node = effective(w.base, &src)?;
    let list: Vec<(&str, f32, f32)> = INTERVALS.iter().filter_map(|k| f32_of(eff.get(k)).map(|v| (*k, v, sd::interval(v, s)))).collect();
    if list.is_empty() {
        r.skipped.push("attack interval: the interval file has no intervals".to_string());
        return Ok(());
    }
    let gto: String = w.own(BALANCE_KEY, &gbc)?;
    let to: String = w.copy(&src)?;
    w.set_value(&gto, INTERVAL_KEY, Node::Str(pk::work(&to)))?;
    let mut y: Byml = w.added_byml(&to)?;
    for (k, _, now) in &list {
        y.root.set(k, Node::F32(*now));
    }
    w.store(&to, &y)?;
    r.applied.push(format!("attack interval: {} values from {src}", list.len()));
    Ok(())
}

fn sight(w: &mut Work, s: &SizeSpec, r: &mut Report) -> Res<()> {
    let Some(src) = w.src_of(SENSE_KEY) else {
        r.skipped.push("sight: no perception file in the pack".to_string());
        return Ok(());
    };
    let Some(mut param) = effective(w.base, &src)?.get(SIGHT).cloned() else {
        r.skipped.push("sight: the perception file has no sight".to_string());
        return Ok(());
    };
    let mut n: usize = 0;
    for k in SIGHT_RANGES {
        if let Some(Node::F32(v)) = param.get_mut(k)
            && *v > 0.0
        {
            *v = sd::sight(*v, s);
            n += 1;
        }
    }
    if n == 0 {
        r.skipped.push("sight: no sight range".to_string());
        return Ok(());
    }
    let to: String = w.own(SENSE_KEY, &src)?;
    w.set_value(&to, SIGHT, param)?;
    r.applied.push(format!("sight: {n} ranges"));
    Ok(())
}

pub fn clone_entries(base: &[Entry], kind: &str, s: &SizeSpec, g: &Globals) -> Res<(Vec<Entry>, Report)> {
    let class: &str = s.actor.as_str();
    if let Some(e) = base.iter().find(|e| owned_by(&e.name, class)) {
        return Err(E::Msg(format!("enemy sizes: the {kind} pack already holds {}", e.name)));
    }
    let own: &Entry = entry(base, &pk::actor_file(kind)).ok_or_else(|| E::Msg(format!("enemy sizes: the {kind} pack has no actor file")))?;
    let version: u16 = Byml::parse(&own.data)?.version;
    let mut w: Work = Work { base, kind, class, added: Vec::new(), comps: Vec::new() };
    let mut r: Report = Report { class: class.to_string(), ..Report::default() };
    model(&mut w, s, &mut r)?;
    physics(&mut w, s, &mut r)?;
    life(&mut w, s, g, &mut r)?;
    attack(&mut w, s, g, &mut r)?;
    movement(&mut w, s, g, &mut r)?;
    intervals(&mut w, s, &mut r)?;
    sight(&mut w, s, &mut r)?;
    let mut parts: Vec<(String, Node)> = w.comps.iter().map(|(k, p)| (k.clone(), Node::Str(format!("?{p}")))).collect();
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    let actor: Byml = Byml { root: Node::Map(vec![(ss::PARENT.to_string(), Node::Str(pk::work(&pk::actor_file(kind)))), (COMPONENTS.to_string(), Node::Map(parts))]), version, big: false };
    let name: String = pk::actor_file(class);
    w.store(&name, &actor)?;
    let mut out: Vec<Entry> = base.to_vec();
    out.extend(w.added);
    Ok((out, r))
}

fn by_kind(want: &[(String, Tier)]) -> Map<&str, Vec<Tier>> {
    let mut by: Map<&str, Vec<Tier>> = Map::new();
    for (k, t) in want {
        let v: &mut Vec<Tier> = by.entry(k.as_str()).or_default();
        if !v.contains(t) {
            v.push(*t);
        }
    }
    by
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, want: &[(String, Tier)], table: &SizeTable, g: &Globals) -> Res<(Made, Vec<Report>)> {
    let mut m: Made = Made::default();
    let mut reports: Vec<Report> = Vec::new();
    if want.is_empty() {
        return Ok((m, reports));
    }
    let (iraw, iid): (Vec<u8>, u32) = pk::current(rf, have, ACTOR_INFO)?;
    let (graw, gid): (Vec<u8>, u32) = pk::current(rf, have, GAME_ACTOR_INFO)?;
    let (traw, tid): (Vec<u8>, u32) = pk::current(rf, have, TAG)?;
    let mut info: Byml = Byml::parse(&iraw)?;
    let mut game: Byml = Byml::parse(&graw)?;
    let mut tag: Table = Table::parse(&traw)?;
    for (kind, tiers) in by_kind(want) {
        let bz: Vec<u8> = match have(&pk::pack_of(kind)) {
            Some(z) => z,
            None => rf.read(&pk::pack_of(kind))?,
        };
        let braw: Vec<u8> = rf.zs.decompress(&bz)?;
        let base: Vec<Entry> = sarc::parse(&braw)?;
        let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
        let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
        for tier in tiers {
            let s: &SizeSpec = table.spec(kind, tier).ok_or_else(|| E::Msg(format!("enemy sizes: {kind} has no {} size", tier.label())))?;
            let class: &str = s.actor.as_str();
            if rf.has(&pk::pack_of(class))? || have(&pk::pack_of(class)).is_some() {
                return Err(E::Msg(format!("enemy sizes: {class} already exists")));
            }
            let (es, r): (Vec<Entry>, Report) = clone_entries(&base, kind, s, g)?;
            let raw: Vec<u8> = sarc::write(&es)?;
            let mut own: Vec<(String, u32)> = Vec::new();
            for e in &es[base.len()..] {
                let sz: u32 = ss::chain_size(rst, &near, &own, e)?;
                own.push((e.name.clone(), sz));
            }
            m.sizes.extend(own);
            m.sizes.push((pk::pack_of(class), pack_size(raw.len())?));
            m.outs.push(Out { path: pk::pack_of(class), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
            pk::rows(&mut info, &mut game, kind, class, braw.len(), raw.len())?;
            pk::tags(&mut tag, kind, class)?;
            reports.push(r);
        }
    }
    for (p, y, old, id) in [(ACTOR_INFO, &info, iraw.len(), iid), (GAME_ACTOR_INFO, &game, graw.len(), gid)] {
        let out: Vec<u8> = y.write()?;
        m.outs.push(Out { path: p.to_string(), z: zs::compress_raw(&out, Some(id))?, old, new: out.len() });
    }
    let tout: Vec<u8> = tag.write()?;
    m.outs.push(Out { path: TAG.to_string(), z: zs::compress_raw(&tout, Some(tid))?, old: traw.len(), new: tout.len() });
    Ok((m, reports))
}

pub fn write(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, want: &[(String, Tier)], table: &SizeTable, g: &Globals) -> Res<(usize, Vec<Report>)> {
    if want.is_empty() {
        return Ok((0, Vec::new()));
    }
    let root: PB = pack.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("enemy sizes: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let (m, reports): (Made, Vec<Report>) = stage(rf, &have, t, want, table, g)?;
    for o in &m.outs {
        pack.write_romfs(&o.path, &o.z)?;
    }
    pk::sized(rf, t, &m)?;
    Ok((m.outs.len(), reports))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::size_data::Overrides;

    fn bytes(n: Node) -> Vec<u8> {
        Byml { root: n, version: 7, big: false }.write().unwrap()
    }

    fn map(pairs: Vec<(&str, Node)>) -> Node {
        Node::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn s(v: &str) -> Node {
        Node::Str(v.to_string())
    }

    fn spec(scale: f64) -> SizeSpec {
        SizeSpec {
            actor: sd::sized_actor_name("Enemy_A", if scale < 1.0 { Tier::Xs } else { Tier::Xl }),
            scale,
            hp_mult: scale,
            damage_mult: scale,
            speed_mult: 1.0 / scale,
            turn_speed_mult: 0.5,
            attack_interval_mult: scale,
            sight_mult: scale,
            hand_tuned: false,
            overrides: Overrides::default(),
        }
    }

    const MODEL: &str = "Component/ModelInfo/Enemy_A.engine__component__ModelInfo.bgyml";
    const PHYS: &str = "Component/Physics/Enemy_A.engine__component__PhysicsParam.bgyml";
    const SET: &str = "Phive/ControllerSetParam/Enemy_A.phive__ControllerSetParam.bgyml";
    const SHAPE: &str = "Phive/ShapeParam/Enemy_A_Body.phive__ShapeParam.bgyml";
    const LIFE: &str = "Component/LifeParam/Enemy_A.game__component__LifeParam.bgyml";
    const LP: &str = "Life/LifeParameters/Enemy_A.game__life__LifeParameters.bgyml";
    const TABLE: &str = "GameParameter/GameParameterTable/Enemy_A.engine__actor__GameParameterTable.bgyml";
    const COMMON: &str = "GameParameter/GameParameterTable/Enemy_Common.engine__actor__GameParameterTable.bgyml";
    const ATK: &str = "GameBalance/AttackParam/Enemy_A.game__gamebalance__AttackParam.bgyml";
    const MOVE: &str = "BSA/MovementParam/Enemy_A.game__bsa__MovementParam.bgyml";
    const GBC: &str = "Component/GameBalanceClientParam/Default.game__component__GameBalanceClientParam.bgyml";
    const PACE: &str = "GameBalance/AttackInterval/Default.game__gamebalance__AttackInterval.bgyml";
    const SENSE: &str = "Component/PerceptionReceiverParam/Enemy_A.game__component__PerceptionReceiverParam.bgyml";

    fn pack() -> Vec<Entry> {
        let refs: Vec<(&str, Node)> = vec![
            (MODEL_KEY, s(&format!("?{MODEL}"))),
            (PHYSICS_KEY, s(&format!("?{PHYS}"))),
            (LIFE_KEY, s(&format!("?{LIFE}"))),
            (TABLE_KEY, s(&format!("?{TABLE}"))),
            (BALANCE_KEY, s(&format!("?{GBC}"))),
            (SENSE_KEY, s(&format!("?{SENSE}"))),
        ];
        let shape: Node = map(vec![("Capsule", Node::Arr(vec![map(vec![("CenterA", map(vec![("X", Node::F32(0.0)), ("Y", Node::F32(1.0)), ("Z", Node::F32(0.0))])), ("CenterB", map(vec![("X", Node::F32(0.0)), ("Y", Node::F32(0.0)), ("Z", Node::F32(0.0))])), ("Radius", Node::F32(0.4))])]))]);
        vec![
            Entry { name: pk::actor_file("Enemy_A"), data: bytes(map(vec![(COMPONENTS, map(refs))])) },
            Entry { name: MODEL.to_string(), data: bytes(map(vec![(SCALE_KEY, map(vec![("X", Node::F32(1.2)), ("Y", Node::F32(1.2)), ("Z", Node::F32(1.2))])), (ANIMS_KEY, Node::Arr(vec![map(vec![("Fmab", s("x.fmab"))])]))])) },
            Entry { name: PHYS.to_string(), data: bytes(map(vec![(ss::SET_KEY, s(&pk::work(SET)))])) },
            Entry { name: SET.to_string(), data: bytes(map(vec![(ss::SHAPES_KEY, Node::Arr(vec![map(vec![("FilePath", s(&pk::work(SHAPE))), ("Name", s("Body"))])]))])) },
            Entry { name: SHAPE.to_string(), data: bytes(shape) },
            Entry { name: LIFE.to_string(), data: bytes(map(vec![(LIFE_PARAMS, s(&pk::work(LP)))])) },
            Entry { name: LP.to_string(), data: bytes(map(vec![(MAX_LIFE, Node::I32(18))])) },
            Entry { name: TABLE.to_string(), data: bytes(map(vec![(ss::PARENT, s(&pk::work(COMMON))), (COMPONENTS, map(vec![(ATTACK_COMP, s(&format!("?{ATK}")))]))])) },
            Entry { name: COMMON.to_string(), data: bytes(map(vec![(COMPONENTS, map(vec![(MOVE_COMP, s(&format!("?{MOVE}")))]))])) },
            Entry { name: ATK.to_string(), data: bytes(map(vec![(ATTACK_POWER, Node::I32(4)), ("AttackParams", Node::Arr(Vec::new()))])) },
            Entry { name: MOVE.to_string(), data: bytes(map(vec![("WalkSpeed", Node::F32(3.0)), ("WalkRotateSpeed", Node::F32(240.0)), ("WalkSpeedApproachRatio", Node::F32(0.1))])) },
            Entry { name: GBC.to_string(), data: bytes(map(vec![(INTERVAL_KEY, s(&pk::work(PACE)))])) },
            Entry { name: PACE.to_string(), data: bytes(map(vec![("ShortIntervalMin", Node::F32(40.0)), ("ShortIntervalMax", Node::F32(60.0)), ("LongIntervalMin", Node::F32(4.0))])) },
            Entry { name: SENSE.to_string(), data: bytes(map(vec![(SIGHT, map(vec![("DiscoverHorizontalRange", Node::F32(50.0)), ("TrackHorizontalRange", Node::F32(-1.0)), ("DiscoverAngle", Node::F32(-1.0))]))])) },
        ]
    }

    fn get(es: &[Entry], p: &str) -> Node {
        Byml::parse(&entry(es, p).unwrap_or_else(|| panic!("no {p}")).data).unwrap().root
    }

    fn follow(es: &[Entry], class: &str, key: &str) -> String {
        comp_ref(es, &pk::actor_file(class), key).unwrap()
    }

    #[test]
    fn a_copy_scales_every_lever_through_its_own_files_and_leaves_the_base_alone() {
        let base: Vec<Entry> = pack();
        let sp: SizeSpec = spec(2.0);
        let class: String = sp.actor.clone();
        let (es, r): (Vec<Entry>, Report) = clone_entries(&base, "Enemy_A", &sp, &Globals::ONE).unwrap();
        assert!(r.skipped.is_empty(), "{r:?}");
        assert_eq!(&es[..base.len()], &base[..]);
        for e in &es[base.len()..] {
            assert!(owned_by(&e.name, &class), "{}", e.name);
        }
        let actor: Node = get(&es, &pk::actor_file(&class));
        assert_eq!(actor.get(ss::PARENT).and_then(Node::as_str), Some(pk::work(&pk::actor_file("Enemy_A")).as_str()));
        let m: Node = get(&es, &follow(&es, &class, MODEL_KEY));
        assert_eq!(model_scale(&m), [2.4, 2.4, 2.4]);
        let phys: Node = get(&es, &follow(&es, &class, PHYSICS_KEY));
        let set: String = phys.get(ss::SET_KEY).and_then(Node::as_str).and_then(unwork).unwrap();
        let sh: String = get(&es, &set).get(ss::SHAPES_KEY).and_then(Node::as_arr).unwrap()[0].get("FilePath").and_then(Node::as_str).and_then(unwork).unwrap();
        assert!(owned_by(&sh, &class));
        assert_eq!(get(&es, &sh).get("Capsule").and_then(Node::as_arr).unwrap()[0].get("Radius"), Some(&Node::F32(0.8)));
        let life: Node = get(&es, &follow(&es, &class, LIFE_KEY));
        let lp: String = life.get(LIFE_PARAMS).and_then(Node::as_str).and_then(unwork).unwrap();
        assert_eq!(get(&es, &lp).get(MAX_LIFE), Some(&Node::I32(36)));
        let table: String = follow(&es, &class, TABLE_KEY);
        assert!(owned_by(&table, &class));
        let atk: String = comp_ref(&es, &table, ATTACK_COMP).unwrap();
        assert!(owned_by(&atk, &class));
        assert_eq!(get(&es, &atk).get(ATTACK_POWER), Some(&Node::I32(8)));
        let mv: String = comp_ref(&es, &table, MOVE_COMP).unwrap();
        assert!(owned_by(&mv, &class));
        let mvn: Node = get(&es, &mv);
        assert_eq!(mvn.get("WalkSpeed"), Some(&Node::F32(1.5)));
        assert_eq!(mvn.get("WalkRotateSpeed"), Some(&Node::F32(120.0)));
        assert_eq!(mvn.get("WalkSpeedApproachRatio"), Some(&Node::F32(0.1)));
        let gbc: String = follow(&es, &class, BALANCE_KEY);
        assert!(owned_by(&gbc, &class));
        let pace: String = interval_src(&es, &gbc).unwrap();
        assert_eq!(pace, file_for(PACE, &class).unwrap());
        let pn: Node = get(&es, &pace);
        assert_eq!(pn.get("ShortIntervalMin"), Some(&Node::F32(80.0)));
        assert_eq!(pn.get("LongIntervalMin"), Some(&Node::F32(8.0)));
        assert_eq!(get(&es, PACE), get(&base, PACE));
        assert_eq!(get(&es, GBC), get(&base, GBC));
        let sense: Node = get(&es, &follow(&es, &class, SENSE_KEY));
        let sight: &Node = sense.get(SIGHT).unwrap();
        assert_eq!(sight.get("DiscoverHorizontalRange"), Some(&Node::F32(100.0)));
        assert_eq!(sight.get("TrackHorizontalRange"), Some(&Node::F32(-1.0)));
        assert_eq!(sight.get("DiscoverAngle"), Some(&Node::F32(-1.0)));
    }

    #[test]
    fn a_small_copy_keeps_intervals_at_five_frames_and_life_at_one_and_takes_overrides() {
        let base: Vec<Entry> = pack();
        let mut sp: SizeSpec = spec(0.05);
        let (es, _): (Vec<Entry>, Report) = clone_entries(&base, "Enemy_A", &sp, &Globals::ONE).unwrap();
        let class: String = sp.actor.clone();
        let pace: String = interval_src(&es, &follow(&es, &class, BALANCE_KEY)).unwrap();
        assert_eq!(get(&es, &pace).get("LongIntervalMin"), Some(&Node::F32(5.0)));
        let life: Node = get(&es, &follow(&es, &class, LIFE_KEY));
        assert_eq!(get(&es, &life.get(LIFE_PARAMS).and_then(Node::as_str).and_then(unwork).unwrap()).get(MAX_LIFE), Some(&Node::I32(1)));
        sp.overrides.hp = Some(40);
        sp.overrides.damage = Some(3);
        sp.overrides.color_frame = Some(2.0);
        let (es2, r2): (Vec<Entry>, Report) = clone_entries(&base, "Enemy_A", &sp, &Globals { hp: 5.0, damage: 5.0, speed: 1.0 }).unwrap();
        let life2: Node = get(&es2, &follow(&es2, &class, LIFE_KEY));
        assert_eq!(get(&es2, &life2.get(LIFE_PARAMS).and_then(Node::as_str).and_then(unwork).unwrap()).get(MAX_LIFE), Some(&Node::I32(40)));
        let atk: String = comp_ref(&es2, &follow(&es2, &class, TABLE_KEY), ATTACK_COMP).unwrap();
        assert_eq!(get(&es2, &atk).get(ATTACK_POWER), Some(&Node::I32(3)));
        let m: Node = get(&es2, &follow(&es2, &class, MODEL_KEY));
        assert_eq!(m.get(ANIMS_KEY).and_then(Node::as_arr).unwrap()[0].get(FRAME_KEY), Some(&Node::F32(2.0)));
        assert!(r2.applied.iter().any(|a| a.starts_with("colour")), "{r2:?}");
    }

    #[test]
    fn missing_levers_are_skipped_but_a_missing_model_or_shape_refuses_the_copy() {
        let full: Vec<Entry> = pack();
        let lean: Vec<Entry> = full.iter().filter(|e| ![LIFE, LP, TABLE, COMMON, ATK, MOVE, GBC, PACE, SENSE].contains(&e.name.as_str())).cloned().collect();
        let (es, r): (Vec<Entry>, Report) = clone_entries(&lean, "Enemy_A", &spec(1.5), &Globals::ONE).unwrap();
        assert_eq!(r.skipped.len(), 5, "{r:?}");
        assert_eq!(es.len(), lean.len() + 5);
        let no_model: Vec<Entry> = full.iter().filter(|e| e.name != MODEL).cloned().collect();
        assert!(clone_entries(&no_model, "Enemy_A", &spec(1.5), &Globals::ONE).is_err());
        let mut mesh: Vec<Entry> = full.clone();
        if let Some(e) = mesh.iter_mut().find(|e| e.name == SHAPE) {
            e.data = bytes(map(vec![("Mesh", Node::Arr(Vec::new()))]));
        }
        assert!(clone_entries(&mesh, "Enemy_A", &spec(1.5), &Globals::ONE).unwrap_err().to_string().contains("Mesh"));
        let mut taken: Vec<Entry> = full;
        taken.push(Entry { name: file_for(MODEL, &spec(1.5).actor).unwrap(), data: Vec::new() });
        assert!(clone_entries(&taken, "Enemy_A", &spec(1.5), &Globals::ONE).is_err());
    }

    #[test]
    fn copy_names_follow_the_class_and_never_reuse_a_base_name() {
        assert_eq!(file_for(PACE, "Enemy_C_XS_A").unwrap(), "GameBalance/AttackInterval/Enemy_C_XS_A.game__gamebalance__AttackInterval.bgyml");
        assert!(owned_by("Phive/ShapeParam/Enemy_C_XS_A_Body.phive__ShapeParam.bgyml", "Enemy_C_XS_A"));
        assert!(!owned_by("Phive/ShapeParam/Enemy_C_XS_AB.phive__ShapeParam.bgyml", "Enemy_C_XS_A"));
        assert!(!owned_by(PACE, "Enemy_C_XS_A"));
        assert!(file_for("NoFolder", "X").is_err());
        let base: Vec<Entry> = pack();
        let mut w: Work = Work { base: &base, kind: "Enemy_A", class: "Enemy_C_XS_A", added: Vec::new(), comps: Vec::new() };
        assert!(w.put(PACE, Vec::new()).is_err());
        assert!(w.put("GameBalance/AttackInterval/Other.game__gamebalance__AttackInterval.bgyml", Vec::new()).is_err());
    }
}

#[cfg(test)]
mod survey {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::custom_enemies::{self as ce, Placed};
    use crate::pickup_pack::rows;
    use crate::staging::BANC_DICT;

    struct Seen {
        ok: Vec<(String, Tier, Report)>,
        refused: Vec<(String, Tier, String)>,
    }

    fn base_of(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, kind: &str) -> Option<Vec<Entry>> {
        let z: Vec<u8> = have(&pk::pack_of(kind)).or_else(|| rf.read(&pk::pack_of(kind)).ok())?;
        sarc::parse(&rf.zs.decompress(&z).ok()?).ok()
    }

    fn near_f(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-4 + b.abs() * 1e-5
    }

    fn part_radii(n: &Node) -> Vec<f32> {
        let mut out: Vec<f32> = Vec::new();
        for p in ss::PARTS {
            for x in n.get(p).and_then(Node::as_arr).unwrap_or(&[]) {
                let r: Option<f32> = f32_of(x.get("Radius")).or_else(|| f32_of(ss::default_of(p, "Radius").as_ref()));
                if let Some(v) = r {
                    out.push(v);
                }
            }
        }
        out
    }

    fn check(base: &[Entry], es: &[Entry], kind: &str, s: &SizeSpec, r: &Report) -> Vec<String> {
        let mut bad: Vec<String> = Vec::new();
        let class: &str = s.actor.as_str();
        let g: Globals = Globals::ONE;
        if es[..base.len()] != *base {
            bad.push("a base file changed".to_string());
        }
        for e in &es[base.len()..] {
            if !owned_by(&e.name, class) || base.iter().any(|b| b.name == e.name) {
                bad.push(format!("added {} is not its own", e.name));
            }
        }
        let actor: String = pk::actor_file(kind);
        let mine: String = pk::actor_file(class);
        let follow = |key: &str| -> Option<(String, String)> { Some((comp_ref(base, &actor, key)?, comp_ref(es, &mine, key)?)) };
        match follow(MODEL_KEY) {
            Some((b, c)) => {
                let want: [f32; 3] = model_scale(&effective(base, &b).unwrap_or(Node::Null)).map(|x| (x as f64 * s.scale) as f32);
                let got: [f32; 3] = model_scale(&effective(es, &c).unwrap_or(Node::Null));
                if !(0..3).all(|i| near_f(got[i], want[i])) || !owned_by(&c, class) {
                    bad.push(format!("model scale {got:?} wants {want:?}"));
                }
            }
            None => bad.push("no model".to_string()),
        }
        match follow(PHYSICS_KEY) {
            Some((b, c)) => {
                let bs: String = ss::lookup(base, &b, ss::SET_KEY).as_ref().and_then(Node::as_str).and_then(unwork).unwrap_or_default();
                let cs: String = ss::lookup(es, &c, ss::SET_KEY).as_ref().and_then(Node::as_str).and_then(unwork).unwrap_or_default();
                let bl: Vec<Node> = effective(base, &bs).ok().and_then(|n| n.get(ss::SHAPES_KEY).and_then(Node::as_arr).map(|a| a.to_vec())).unwrap_or_default();
                let cl: Vec<Node> = effective(es, &cs).ok().and_then(|n| n.get(ss::SHAPES_KEY).and_then(Node::as_arr).map(|a| a.to_vec())).unwrap_or_default();
                if bl.len() != cl.len() || cl.is_empty() || !owned_by(&cs, class) {
                    bad.push(format!("shape lists differ {} vs {}", bl.len(), cl.len()));
                }
                for (x, y) in bl.iter().zip(&cl) {
                    let (Some(bp), Some(cp)) = (x.get("FilePath").and_then(Node::as_str).and_then(unwork), y.get("FilePath").and_then(Node::as_str).and_then(unwork)) else { continue };
                    if !owned_by(&cp, class) || x.get("Name") != y.get("Name") {
                        bad.push(format!("shape {cp} not repointed"));
                        continue;
                    }
                    let bn: Node = effective(base, &bp).unwrap_or(Node::Null);
                    let cn: Node = effective(es, &cp).unwrap_or(Node::Null);
                    let br: Vec<f32> = part_radii(&bn);
                    let cr: Vec<f32> = part_radii(&cn);
                    if br.len() != cr.len() || !br.iter().zip(&cr).all(|(a, b)| near_f(*b, (*a as f64 * s.scale) as f32)) {
                        bad.push(format!("shape {cp} radius {cr:?} from {br:?}"));
                    }
                    let bm: Option<f32> = f32_of(bn.get("AutoCalc").and_then(|a| a.get("Max")).and_then(|m| m.get("Y")));
                    let cm: Option<f32> = f32_of(cn.get("AutoCalc").and_then(|a| a.get("Max")).and_then(|m| m.get("Y")));
                    if let (Some(a), Some(b)) = (bm, cm)
                        && !near_f(b, (a as f64 * s.scale) as f32)
                    {
                        bad.push(format!("shape {cp} AutoCalc max {b} from {a}"));
                    }
                }
            }
            None => bad.push("no physics".to_string()),
        }
        let life_of = |es: &[Entry], file: &str| -> Option<i32> {
            let lp: String = effective(es, file).ok()?.get(LIFE_PARAMS).and_then(Node::as_str).and_then(unwork)?;
            i32_of(effective(es, &lp).ok()?.get(MAX_LIFE))
        };
        if let Some((b, c)) = follow(LIFE_KEY)
            && let Some(was) = life_of(base, &b)
        {
            let got: Option<i32> = life_of(es, &c);
            if got != Some(sd::max_life(was, s, &g)) || !owned_by(&c, class) {
                bad.push(format!("MaxLife {got:?} from {was}"));
            }
        }
        let in_table = |es: &[Entry], top: &str, key: &str| -> Option<String> { comp_ref(es, &comp_ref(es, top, TABLE_KEY)?, key).filter(|p| entry(es, p).is_some()) };
        if let Some(b) = in_table(base, &actor, ATTACK_COMP)
            && let Some(was) = i32_of(effective(base, &b).ok().as_ref().and_then(|n| n.get(ATTACK_POWER)))
        {
            let c: Option<String> = in_table(es, &mine, ATTACK_COMP);
            let got: Option<i32> = c.as_ref().and_then(|c| i32_of(effective(es, c).ok().as_ref().and_then(|n| n.get(ATTACK_POWER))));
            if got != Some(sd::attack_power(was, s, &g)) || !c.as_ref().is_some_and(|c| owned_by(c, class)) {
                bad.push(format!("BaseAttackPower {got:?} from {was}"));
            }
        }
        if let Some(b) = in_table(base, &actor, MOVE_COMP) {
            let want: Vec<(String, f32, f32)> = speeds(&effective(base, &b).unwrap_or(Node::Null), s, &g);
            let c: Option<String> = in_table(es, &mine, MOVE_COMP);
            let cn: Node = c.as_ref().and_then(|c| effective(es, c).ok()).unwrap_or(Node::Null);
            if !want.is_empty() && (!c.as_ref().is_some_and(|c| owned_by(c, class)) || !want.iter().all(|(k, _, now)| f32_of(cn.get(k)).is_some_and(|v| near_f(v, *now)))) {
                bad.push(format!("movement {c:?} not scaled"));
            }
        }
        if let Some((b, c)) = follow(BALANCE_KEY)
            && let Some(bi) = interval_src(base, &b)
        {
            let be: Node = effective(base, &bi).unwrap_or(Node::Null);
            let ci: Option<String> = interval_src(es, &c);
            let ce: Node = ci.as_ref().and_then(|p| effective(es, p).ok()).unwrap_or(Node::Null);
            let all: bool = INTERVALS.iter().all(|k| match f32_of(be.get(k)) {
                Some(v) => f32_of(ce.get(k)).is_some_and(|x| near_f(x, sd::interval(v, s))),
                None => true,
            });
            if !all || !ci.as_ref().is_some_and(|p| owned_by(p, class)) || !owned_by(&c, class) {
                bad.push(format!("attack interval {ci:?} not scaled"));
            }
        }
        if let Some((b, c)) = follow(SENSE_KEY) {
            let bs: Option<Node> = effective(base, &b).ok().and_then(|n| n.get(SIGHT).cloned());
            let cs: Option<Node> = effective(es, &c).ok().and_then(|n| n.get(SIGHT).cloned());
            if let Some(bs) = bs {
                let ok: bool = SIGHT_RANGES.iter().all(|k| match f32_of(bs.get(k)) {
                    Some(v) => cs.as_ref().and_then(|n| f32_of(n.get(k))).is_some_and(|x| near_f(x, sd::sight(v, s))),
                    None => true,
                });
                let any: bool = SIGHT_RANGES.iter().any(|k| f32_of(bs.get(k)).is_some_and(|v| v > 0.0));
                if !ok || (any && !owned_by(&c, class)) {
                    bad.push("sight not scaled".to_string());
                }
            }
        }
        for e in es.iter().filter(|e| e.name.ends_with(".ainb")) {
            match Ainb::parse(&e.data) {
                Ok(a) => {
                    let errs: Vec<String> = audit(&a);
                    if !errs.is_empty() {
                        bad.push(format!("{} audit: {}", e.name, errs.join("; ")));
                    }
                }
                Err(x) => bad.push(format!("{} does not parse: {x}", e.name)),
            }
        }
        if r.applied.is_empty() {
            bad.push("nothing applied".to_string());
        }
        bad
    }

    fn fake_banc(rf: &mut Romfs, names: &[&str]) -> Out {
        let raw: Vec<u8> = names.join("\n").into_bytes();
        let z: Vec<u8> = zs::compress_raw(&raw, Some(BANC_DICT)).unwrap();
        assert_eq!(rf.zs.decompress(&z).unwrap(), raw);
        Out { path: "Banc/SizeSurvey/Survey.bcett.byml.zs".to_string(), z, old: 0, new: raw.len() }
    }

    #[test]
    #[ignore]
    fn every_placeable_kind_and_size_builds_from_the_romfs() {
        let Some(p) = ootrr_game::test_romfs::env_os().map(PB::from) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let t: &SizeTable = sd::table().unwrap();
        let dir: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/size_survey");
        if dir.is_dir() {
            fs::remove_dir_all(&dir).unwrap();
        }
        let pack: Pack = Pack::create(&dir, crate::TITLE_ID, "SizeSurvey").unwrap();
        let mut rst: Option<Rst> = Some(rsizetable::load(&mut rf).unwrap());
        let customs: Vec<&str> = t.kinds.keys().map(|k| k.as_str()).filter(|k| k.starts_with("Enemy_C_")).collect();
        let fake: Out = fake_banc(&mut rf, &customs);
        let placed: Placed = ce::scan_placed(&mut rf, &[fake], true, true).unwrap();
        let staged: usize = ce::write_placed(&mut rf, &pack, &mut rst, &placed, true).unwrap();
        let root: PB = pack.work.join("romfs");
        let have = |q: &str| -> Option<Vec<u8>> { fs::read(q.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
        let missing: Vec<&str> = customs.iter().copied().filter(|k| have(&pk::pack_of(k)).is_none()).collect();
        eprintln!("SURVEY staged {staged} custom files, {} custom kinds, missing staged packs {missing:?}", customs.len());
        assert!(missing.is_empty(), "custom kinds without a staged base pack: {missing:?}");
        let r: Rst = rst.clone().unwrap();
        let before: Map<String, Vec<u8>> = t.kinds.keys().map(|k| (k.clone(), have(&pk::pack_of(k)).or_else(|| rf.read(&pk::pack_of(k)).ok()).unwrap_or_default())).collect();
        let mut seen: Seen = Seen { ok: Vec::new(), refused: Vec::new() };
        let mut broken: Vec<String> = Vec::new();
        for (kind, tier, s) in t.pairs() {
            let Some(base) = base_of(&mut rf, &have, kind) else {
                seen.refused.push((kind.to_string(), tier, "no base pack".to_string()));
                continue;
            };
            match clone_entries(&base, kind, s, &Globals::ONE) {
                Ok((es, rep)) => {
                    let bad: Vec<String> = check(&base, &es, kind, s, &rep);
                    if !bad.is_empty() {
                        broken.push(format!("{} {}: {}", s.actor, kind, bad.join(" | ")));
                    }
                    if !rep.skipped.is_empty() {
                        eprintln!("SURVEY {} skipped {:?}", s.actor, rep.skipped);
                    }
                    seen.ok.push((kind.to_string(), tier, rep));
                }
                Err(e) => seen.refused.push((kind.to_string(), tier, e.to_string())),
            }
        }
        let mut why: Map<String, Vec<String>> = Map::new();
        for (k, tier, e) in &seen.refused {
            why.entry(format!("{k}: {e}")).or_default().push(tier.label().to_string());
        }
        for (w, tiers) in &why {
            eprintln!("SURVEY REFUSED {w} [{}]", tiers.join(","));
        }
        for k in ["Enemy_Beamos", "Enemy_C_BeamosLongRange"] {
            let ok: Vec<&str> = seen.ok.iter().filter(|o| o.0 == k).map(|o| o.1.label()).collect();
            eprintln!("SURVEY {k}: in table {}, built {ok:?}", t.kinds.contains_key(k));
            if let Some(rep) = seen.ok.iter().find(|o| o.0 == k).map(|o| &o.2) {
                eprintln!("SURVEY {k} applied {:?} skipped {:?}", rep.applied, rep.skipped);
            }
        }
        let want: Vec<(String, Tier)> = seen.ok.iter().map(|o| (o.0.clone(), o.1)).collect();
        let (m, reps): (Made, Vec<Report>) = stage(&mut rf, &have, &r, &want, t, &Globals::ONE).unwrap();
        assert_eq!(reps.len(), want.len());
        assert_eq!(m.outs.len(), want.len() + 3);
        let sizes: Map<&str, u32> = m.sizes.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let info: Byml = Byml::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == ACTOR_INFO).unwrap().z).unwrap()).unwrap();
        let game: Byml = Byml::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == GAME_ACTOR_INFO).unwrap().z).unwrap()).unwrap();
        let tag: Table = Table::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == TAG).unwrap().z).unwrap()).unwrap();
        let mut subfiles: usize = 0;
        for (kind, tier) in &want {
            let s: &SizeSpec = t.spec(kind, *tier).unwrap();
            let class: &str = s.actor.as_str();
            let o: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(class)).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let base: Vec<Entry> = base_of(&mut rf, &have, kind).unwrap();
            let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
            for b in &base {
                if es.iter().find(|e| e.name == b.name).map(|e| &e.data) != Some(&b.data) {
                    broken.push(format!("{class} changes or drops the base file {}", b.name));
                }
            }
            let added: Vec<&Entry> = es.iter().filter(|e| !base.iter().any(|b| b.name == e.name)).collect();
            if added.len() + base.len() != es.len() || added.is_empty() {
                broken.push(format!("{class} pack has {} files for {} base and {} added", es.len(), base.len(), added.len()));
            }
            let own: Vec<(String, u32)> = added.iter().map(|e| (e.name.clone(), sizes.get(e.name.as_str()).copied().unwrap_or(0))).collect();
            for e in added {
                let got: u32 = sizes.get(e.name.as_str()).copied().unwrap_or(0);
                let floor: u32 = ss::chain_size(&r, &near, &own, e).unwrap().max(e.data.len() as u32);
                if got < floor {
                    broken.push(format!("{class} {} size {got} < {floor}", e.name));
                }
                if e.name.len() >= 160 {
                    broken.push(format!("{class} {} name too long", e.name));
                }
                subfiles += 1;
            }
            if sizes.get(pk::pack_of(class).as_str()).is_none_or(|v| (*v as usize) < o.new) {
                broken.push(format!("{class} pack size"));
            }
            if rows::find(&info, class).is_none() || rows::find(&game, class).is_none() || tag.find(class).is_none() {
                broken.push(format!("{class} missing a table row"));
            }
        }
        for o in &m.outs {
            if before.keys().any(|k| o.path == pk::pack_of(k)) {
                broken.push(format!("{} rewrites a base pack", o.path));
            }
        }
        for (k, z) in &before {
            let now: Vec<u8> = have(&pk::pack_of(k)).or_else(|| rf.read(&pk::pack_of(k)).ok()).unwrap_or_default();
            if now != *z {
                broken.push(format!("{k} base pack changed"));
            }
        }
        let mut sized: Rst = r.clone();
        pk::sized(&mut rf, &mut sized, &m).unwrap();
        let kinds_ok: std::collections::BTreeSet<&str> = seen.ok.iter().map(|o| o.0.as_str()).collect();
        let kinds_refused: std::collections::BTreeSet<&str> = seen.refused.iter().map(|o| o.0.as_str()).filter(|k| !kinds_ok.contains(k)).collect();
        eprintln!(
            "SURVEY {} kinds, {} pairs: {} built ({} kinds), {} refused ({} kinds fully refused: {kinds_refused:?}), {subfiles} added subfiles sized, {} bytes of packs",
            t.kinds.len(),
            t.pairs().len(),
            seen.ok.len(),
            kinds_ok.len(),
            seen.refused.len(),
            kinds_refused.len(),
            m.outs.iter().filter(|o| o.path.ends_with(".pack.zs")).map(|o| o.z.len()).sum::<usize>()
        );
        for b in &broken {
            eprintln!("SURVEY BROKEN {b}");
        }
        assert!(broken.is_empty(), "{} broken copies", broken.len());
        let refused: Vec<String> = why.keys().cloned().collect();
        let allowed: Vec<&str> = UNSCALABLE.iter().map(|(k, _)| *k).collect();
        for w in &refused {
            let hit: Option<&(&str, &str)> = UNSCALABLE.iter().find(|(a, _)| w.starts_with(&format!("{a}: ")));
            let Some((_, reason)) = hit else { panic!("refused but not on the unscalable list: {w}") };
            let key: &str = if *reason == NO_SHOULDER { "HeightShoulder" } else { "0x20" };
            assert!(w.contains(key), "{w} is refused for another reason than the list gives");
        }
        for a in &allowed {
            assert!(refused.iter().any(|w| w.starts_with(&format!("{a}: "))), "{a} is on the unscalable list but now builds");
        }
        if dir.is_dir() {
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}
