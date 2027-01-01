use crate::error::{Error, Res};
use crate::rsizetable::hash;

pub const FILE: &str = "ELink2/elink2.Product.110.belnk.zs";
pub const VERSION: u32 = 0x24;
pub const SOUND_FILE: &str = "SLink2/slink2.Product.111.bslnk.zs";
pub const SOUND_VERSION: u32 = 0x22;
pub const HEAD: usize = 0x60;
pub const CALL: usize = 0x30;
pub const USER_HEAD: usize = 0x38;
pub const TEXT: u32 = 1;
pub const NONE: u64 = 0xFFFF_FFFF;
pub const CONTAINER: u16 = 0xFFFF;
pub const BLEND: u32 = 3;
pub const ALIGN: usize = 8;

const PLAYER_DISTANCE: &str = "プレイヤーとの距離";
const ASSET_NAME: u32 = 0;
const LESS_THAN_F32: u32 = 0x302;
const CURVE: u32 = 2;
const CURVE_SIZE: usize = 0x18;
const POINT_SIZE: usize = 8;
const BOX: usize = 0x20;
const PROPERTY: usize = 0x18;
const PROPERTY_TRIGGER: usize = 0x20;
const ALWAYS: usize = 0x18;
const AT_SIZE: usize = 0x04;
const AT_VALUES: usize = 0x0C;
const AT_PARAMS: usize = 0x10;
const AT_OVERWRITE: usize = 0x18;
const AT_LOCAL: usize = 0x20;
const AT_LOCAL_NAMES: usize = 0x28;
const AT_LOCAL_ENUMS: usize = 0x2C;
const AT_DIRECT: usize = 0x30;
const AT_RANDOM: usize = 0x34;
const AT_CURVES: usize = 0x38;
const AT_POINTS: usize = 0x3C;
const AT_USERS_FROM: usize = 0x40;
const AT_USERS: usize = 0x48;
const AT_CONDITIONS: usize = 0x50;
const AT_NAMES: usize = 0x58;
const MOVED: [usize; 5] = [AT_OVERWRITE, AT_LOCAL, AT_USERS_FROM, AT_CONDITIONS, AT_NAMES];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub mask: u64,
    pub vals: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub raw: [u8; CALL],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub hash: u32,
    pub head: [u32; 14],
    pub pre: Vec<u8>,
    pub sort: Vec<u16>,
    pub pad: Vec<u8>,
    pub calls: Vec<Call>,
    pub boxes: Vec<u8>,
    pub triggers: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub head: Vec<u8>,
    pub hashes: Vec<u32>,
    pub gap: Vec<u8>,
    pub define: Vec<u8>,
    pub params: Vec<Param>,
    pub mid: Vec<u8>,
    pub users: Vec<User>,
    pub slots: Vec<usize>,
    pub cond: Vec<u8>,
    pub names: Vec<u8>,
}

fn bad(m: &'static str) -> Error {
    Error::Format(m)
}

fn u16_at(b: &[u8], o: usize) -> Res<u16> {
    Ok(u16::from_le_bytes(b.get(o..o + 2).ok_or_else(|| bad("elink: a field leaves the file"))?.try_into().map_err(|_| bad("elink: short field"))?))
}

fn u32_at(b: &[u8], o: usize) -> Res<u32> {
    Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or_else(|| bad("elink: a field leaves the file"))?.try_into().map_err(|_| bad("elink: short field"))?))
}

fn u64_at(b: &[u8], o: usize) -> Res<u64> {
    Ok(u64::from_le_bytes(b.get(o..o + 8).ok_or_else(|| bad("elink: a field leaves the file"))?.try_into().map_err(|_| bad("elink: short field"))?))
}

fn pos_at(b: &[u8], o: usize) -> Res<usize> {
    usize::try_from(u64_at(b, o)?).map_err(|_| bad("elink: a position is too large"))
}

fn slice(b: &[u8], from: usize, to: usize) -> Res<Vec<u8>> {
    if from > to {
        return Err(bad("elink: sections are out of order"));
    }
    Ok(b.get(from..to).ok_or_else(|| bad("elink: a section leaves the file"))?.to_vec())
}

fn sort_len(n: usize) -> usize {
    (2 * n + 3) & !3
}

impl Call {
    pub fn key_pos(&self) -> u64 {
        u64::from_le_bytes(self.raw[0..8].try_into().unwrap_or([0; 8]))
    }

    pub fn asset(&self) -> u16 {
        u16::from_le_bytes([self.raw[8], self.raw[9]])
    }

    pub fn key_hash(&self) -> u32 {
        u32::from_le_bytes(self.raw[0x18..0x1C].try_into().unwrap_or([0; 4]))
    }

    pub fn guid(&self) -> u32 {
        u32::from_le_bytes(self.raw[0x14..0x18].try_into().unwrap_or([0; 4]))
    }

    pub fn param_pos(&self) -> u64 {
        u64::from_le_bytes(self.raw[0x20..0x28].try_into().unwrap_or([0; 8]))
    }

    /// Points the call at another parameter record. Records are shared between calls, so an
    /// edit for one call is a new record, never a change to the old one.
    pub fn set_param_pos(&mut self, pos: u64) {
        self.raw[0x20..0x28].copy_from_slice(&pos.to_le_bytes());
    }

    pub fn new(key_pos: u64, asset: u16, guid: u32, key_hash: u32, param_pos: u64) -> Call {
        let mut raw: [u8; CALL] = [0; CALL];
        raw[0..8].copy_from_slice(&key_pos.to_le_bytes());
        raw[8..10].copy_from_slice(&asset.to_le_bytes());
        raw[0x0C..0x10].copy_from_slice(&1u32.to_le_bytes());
        raw[0x10..0x14].copy_from_slice(&u32::MAX.to_le_bytes());
        raw[0x14..0x18].copy_from_slice(&guid.to_le_bytes());
        raw[0x18..0x1C].copy_from_slice(&key_hash.to_le_bytes());
        raw[0x20..0x28].copy_from_slice(&param_pos.to_le_bytes());
        raw[0x28..0x30].copy_from_slice(&NONE.to_le_bytes());
        Call { raw }
    }
}

impl Param {
    pub fn size(&self) -> usize {
        8 + 4 * self.vals.len()
    }

    pub fn get(&self, bit: u32) -> Option<u32> {
        if bit >= 64 || self.mask >> bit & 1 == 0 {
            return None;
        }
        let k: usize = (self.mask & ((1u64 << bit) - 1)).count_ones() as usize;
        self.vals.get(k).copied()
    }

    pub fn from_pairs(pairs: &[(u32, u32)]) -> Res<Param> {
        let mut sorted: Vec<(u32, u32)> = pairs.to_vec();
        sorted.sort_by_key(|p| p.0);
        let mut mask: u64 = 0;
        let mut vals: Vec<u32> = Vec::new();
        for (bit, v) in sorted {
            if bit >= 64 || mask >> bit & 1 == 1 {
                return Err(bad("elink: a parameter bit is out of range or repeated"));
            }
            mask |= 1u64 << bit;
            vals.push(v);
        }
        Ok(Param { mask, vals })
    }

    /// The record with `bit` set to `v`, added or replaced.
    pub fn with(&self, bit: u32, v: u32) -> Res<Param> {
        let pairs: Vec<(u32, u32)> = self.pairs().into_iter().filter(|p| p.0 != bit).chain([(bit, v)]).collect();
        Param::from_pairs(&pairs)
    }

    pub fn pairs(&self) -> Vec<(u32, u32)> {
        (0..64u32).filter(|i| self.mask >> i & 1 == 1).zip(self.vals.iter().copied()).collect()
    }
}

impl User {
    fn own_params(&self) -> &[u8] {
        let local: usize = (self.head[1] & 0xFFFF) as usize;
        self.pre.get(8 * local..).unwrap_or_default()
    }

    pub fn calls_end(&self) -> usize {
        USER_HEAD + self.pre.len() + 2 * self.sort.len() + self.pad.len() + CALL * self.calls.len()
    }

    pub fn size(&self) -> usize {
        self.calls_end() + self.boxes.len() + self.triggers.len()
    }

    fn read(b: &[u8], at: usize, end: usize, hash: u32, own: usize) -> Res<User> {
        let mut head: [u32; 14] = [0; 14];
        for (i, h) in head.iter_mut().enumerate() {
            *h = u32_at(b, at + 4 * i)?;
        }
        let local: usize = (head[1] & 0xFFFF) as usize;
        let n: usize = head[2] as usize;
        let sort_at: usize = at + USER_HEAD + 8 * local + own;
        let mut sort: Vec<u16> = Vec::with_capacity(n);
        for i in 0..n {
            sort.push(u16_at(b, sort_at + 2 * i)?);
        }
        let calls_at: usize = sort_at + sort_len(n);
        let mut calls: Vec<Call> = Vec::with_capacity(n);
        for i in 0..n {
            let raw: [u8; CALL] = b.get(calls_at + CALL * i..calls_at + CALL * (i + 1)).ok_or_else(|| bad("elink: a call leaves the user"))?.try_into().map_err(|_| bad("elink: short call"))?;
            calls.push(Call { raw });
        }
        let boxes_at: usize = calls_at + CALL * n;
        let trig_at: usize = at + head[12] as usize;
        if head[13] != 0 || trig_at < boxes_at || trig_at > end {
            return Err(bad("elink: a user's trigger table is out of place"));
        }
        Ok(User {
            hash,
            head,
            pre: slice(b, at + USER_HEAD, sort_at)?,
            sort,
            pad: slice(b, sort_at + 2 * n, calls_at)?,
            calls,
            boxes: slice(b, boxes_at, trig_at)?,
            triggers: slice(b, trig_at, end)?,
        })
    }

    fn write(&self, out: &mut Vec<u8>) {
        let mut head: [u32; 14] = self.head;
        head[2] = self.calls.len() as u32;
        head[12] = (self.calls_end() + self.boxes.len()) as u32;
        for h in head {
            out.extend_from_slice(&h.to_le_bytes());
        }
        out.extend_from_slice(&self.pre);
        for s in &self.sort {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out.extend_from_slice(&self.pad);
        for c in &self.calls {
            out.extend_from_slice(&c.raw);
        }
        out.extend_from_slice(&self.boxes);
        out.extend_from_slice(&self.triggers);
    }
}

impl Link {
    pub fn parse(b: &[u8]) -> Res<Link> {
        if b.get(..4) != Some(b"XLNK".as_slice()) || ![VERSION, SOUND_VERSION].contains(&u32_at(b, 8)?) {
            return Err(bad("elink: not a version 0x24 or 0x22 XLNK file"));
        }
        if u32_at(b, AT_SIZE)? as usize != b.len() {
            return Err(bad("elink: the stored size is not the file size"));
        }
        for at in MOVED {
            if u32_at(b, at + 4)? != 0 {
                return Err(bad("elink: a section position is out of range"));
            }
        }
        let n: usize = u32_at(b, AT_USERS)? as usize;
        let hashes_end: usize = HEAD + 4 * n;
        let offs_at: usize = (hashes_end + 7) & !7;
        let define_at: usize = offs_at + 8 * n;
        let mut hashes: Vec<u32> = Vec::with_capacity(n);
        let mut offs: Vec<usize> = Vec::with_capacity(n);
        for i in 0..n {
            hashes.push(u32_at(b, HEAD + 4 * i)?);
            offs.push(pos_at(b, offs_at + 8 * i)?);
        }
        let own: usize = 4 * u32_at(b, define_at + 4)? as usize;
        let users_at: usize = offs.iter().copied().min().ok_or_else(|| bad("elink: the file has no users"))?;
        let before: usize = pos_at(b, AT_USERS_FROM)?;
        let params_at: usize = define_at + u32_at(b, define_at)? as usize;
        let mid_at: usize = pos_at(b, AT_OVERWRITE)?;
        let cond_at: usize = pos_at(b, AT_CONDITIONS)?;
        let names_at: usize = pos_at(b, AT_NAMES)?;
        let count: usize = u32_at(b, AT_PARAMS)? as usize;
        let mut params: Vec<Param> = Vec::with_capacity(count);
        let mut at: usize = params_at;
        for _ in 0..count {
            let mask: u64 = u64_at(b, at)?;
            let k: usize = mask.count_ones() as usize;
            let mut vals: Vec<u32> = Vec::with_capacity(k);
            for j in 0..k {
                vals.push(u32_at(b, at + 8 + 4 * j)?);
            }
            at += 8 + 4 * k;
            params.push(Param { mask, vals });
        }
        if at != mid_at {
            return Err(bad("elink: the asset parameters do not end where the next table starts"));
        }
        let mut by_pos: Vec<(usize, usize)> = offs.iter().copied().enumerate().map(|(i, o)| (o, i)).collect();
        by_pos.sort_unstable();
        let mut users: Vec<User> = Vec::with_capacity(n);
        let mut slots: Vec<usize> = vec![0; n];
        let mut expect: usize = users_at;
        for (k, (o, i)) in by_pos.iter().enumerate() {
            if *o != expect {
                return Err(bad("elink: users are not stored back to back"));
            }
            let end: usize = by_pos.get(k + 1).map(|x| x.0).unwrap_or(cond_at);
            let u: User = User::read(b, *o, end, hashes[*i], own)?;
            expect = o + u.size();
            if expect != end {
                return Err(bad("elink: a user's parts do not add up to its size"));
            }
            slots[*i] = k;
            users.push(u);
        }
        if expect != cond_at || cond_at > names_at {
            return Err(bad("elink: the users do not end where the conditions start"));
        }
        let link: Link = Link {
            head: slice(b, 0, HEAD)?,
            hashes,
            gap: slice(b, hashes_end, offs_at)?,
            define: slice(b, define_at, params_at)?,
            params,
            mid: slice(b, mid_at, users_at)?,
            users,
            slots,
            cond: slice(b, cond_at, names_at)?,
            names: slice(b, names_at, b.len())?,
        };
        if link.values() != u32_at(b, AT_VALUES)? as usize || pos_at(b, AT_LOCAL)? < mid_at || pos_at(b, AT_LOCAL)? > before || before > users_at {
            return Err(bad("elink: the parameter value count or the property table is out of place"));
        }
        Ok(link)
    }

    pub fn values(&self) -> usize {
        self.params.iter().map(|p| p.vals.len()).sum()
    }

    pub fn param_pos(&self, i: usize) -> u64 {
        self.params[..i].iter().map(|p| p.size() as u64).sum()
    }

    pub fn direct(&self, i: usize) -> Option<u32> {
        let count: usize = u32_at(&self.head, AT_DIRECT).ok()? as usize;
        if i >= count {
            return None;
        }
        let local: usize = pos_at(&self.head, AT_LOCAL).ok()? - pos_at(&self.head, AT_OVERWRITE).ok()?;
        let refs: usize = u32_at(&self.head, AT_LOCAL_NAMES).ok()? as usize + u32_at(&self.head, AT_LOCAL_ENUMS).ok()? as usize;
        u32_at(&self.mid, local + 8 * refs + 4 * i).ok()
    }

    pub fn direct_f32(&self, want: f32) -> Option<u32> {
        let count: usize = u32_at(&self.head, AT_DIRECT).ok()? as usize;
        (0..count).find(|i| self.direct(*i).is_some_and(|v| f32::from_bits(v) == want)).map(|i| i as u32)
    }

    /// The stored float in `lo..=hi` nearest `want`, as a value index. The table also holds
    /// integers, whose bits read as tiny floats; those are passed over.
    pub fn nearest_f32(&self, want: f32, lo: f32, hi: f32) -> Option<u32> {
        let count: usize = u32_at(&self.head, AT_DIRECT).ok()? as usize;
        let mut best: Option<(f32, u32)> = None;
        for i in 0..count {
            let f: f32 = f32::from_bits(self.direct(i)?);
            if !(f == 0.0 || f.is_normal()) || f < lo || f > hi {
                continue;
            }
            let d: f32 = (f - want).abs();
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, i as u32));
            }
        }
        best.map(|b| b.1)
    }

    pub fn param_at(&self, pos: u64) -> Option<&Param> {
        let mut at: u64 = 0;
        for p in &self.params {
            if at == pos {
                return Some(p);
            }
            at += p.size() as u64;
        }
        None
    }

    pub fn name(&self, pos: usize) -> Option<&str> {
        let tail: &[u8] = self.names.get(pos..)?;
        let z: usize = tail.iter().position(|c| *c == 0)?;
        std::str::from_utf8(&tail[..z]).ok()
    }

    pub fn text(&self, v: u32) -> Option<&str> {
        if v >> 24 != TEXT {
            return None;
        }
        self.name((v & 0xFF_FFFF) as usize)
    }

    pub fn find_name(&self, s: &str) -> Option<usize> {
        let mut at: usize = 0;
        while at < self.names.len() {
            let z: usize = self.names[at..].iter().position(|c| *c == 0)?;
            if &self.names[at..at + z] == s.as_bytes() {
                return Some(at);
            }
            at += z + 1;
        }
        None
    }

    pub fn add_name(&mut self, s: &str) -> Res<usize> {
        if s.is_empty() || s.as_bytes().contains(&0) {
            return Err(bad("elink: a new name must be a plain string"));
        }
        if let Some(at) = self.find_name(s) {
            return Ok(at);
        }
        let at: usize = self.names.len();
        if at + s.len() >= 0x100_0000 {
            return Err(bad("elink: the name table is full"));
        }
        self.names.extend_from_slice(s.as_bytes());
        self.names.push(0);
        Ok(at)
    }

    pub fn add_param(&mut self, p: Param) -> u64 {
        if let Some(i) = self.params.iter().position(|q| *q == p) {
            return self.param_pos(i);
        }
        let pos: u64 = self.param_pos(self.params.len());
        self.params.push(p);
        pos
    }

    pub fn user(&self, name: &str) -> Option<usize> {
        let h: u32 = hash(name);
        self.hashes.iter().position(|x| *x == h).map(|i| self.slots[i])
    }

    fn local(&self, name: &str) -> Option<(u32, u64)> {
        let count: u32 = u32_at(&self.head, AT_LOCAL_NAMES).ok()?;
        let from: usize = pos_at(&self.head, AT_LOCAL).ok()? - pos_at(&self.head, AT_OVERWRITE).ok()?;
        (0..count).find_map(|i| {
            let pos: u64 = u64_at(&self.mid, from + 8 * i as usize).ok()?;
            (self.name(usize::try_from(pos).ok()?) == Some(name)).then_some((i, pos))
        })
    }

    pub fn add_player_distance_curve(&mut self, points: &[(f32, f32)]) -> Res<u32> {
        if points.len() < 2 || !points.windows(2).all(|w| w[0].0 < w[1].0) {
            return Err(bad("elink: a curve needs two or more points in rising order"));
        }
        let (prop, prop_pos): (u32, u64) = self.local(PLAYER_DISTANCE).ok_or_else(|| bad("elink: there is no player distance property"))?;
        let prop: u16 = u16::try_from(prop).map_err(|_| bad("elink: the property index is too large"))?;
        let from: usize = pos_at(&self.head, AT_LOCAL)? - pos_at(&self.head, AT_OVERWRITE)?;
        let count = |at: usize| -> Res<usize> { Ok(u32_at(&self.head, at)? as usize) };
        let refs: usize = count(AT_LOCAL_NAMES)? + count(AT_LOCAL_ENUMS)?;
        let (curves, pts): (usize, usize) = (count(AT_CURVES)?, count(AT_POINTS)?);
        let points_at: usize = from + 8 * refs + 4 * count(AT_DIRECT)? + 8 * count(AT_RANDOM)? + CURVE_SIZE * curves;
        if points_at + POINT_SIZE * pts != self.mid.len() {
            return Err(bad("elink: the curve points do not end where the users start"));
        }
        let full = |_| -> Error { bad("elink: the curve tables are full") };
        let idx: u16 = u16::try_from(curves).map_err(full)?;
        let start: u16 = u16::try_from(pts).map_err(full)?;
        let end: u16 = u16::try_from(pts + points.len()).map_err(full)?;
        let mut rec: [u8; CURVE_SIZE] = [0; CURVE_SIZE];
        rec[0..2].copy_from_slice(&start.to_le_bytes());
        rec[2..4].copy_from_slice(&(end - start).to_le_bytes());
        rec[8..16].copy_from_slice(&prop_pos.to_le_bytes());
        rec[0x14..0x16].copy_from_slice(&prop.to_le_bytes());
        self.mid.splice(points_at..points_at, rec);
        for (x, y) in points {
            self.mid.extend_from_slice(&x.to_le_bytes());
            self.mid.extend_from_slice(&y.to_le_bytes());
        }
        self.head[AT_CURVES..AT_CURVES + 4].copy_from_slice(&(u32::from(idx) + 1).to_le_bytes());
        self.head[AT_POINTS..AT_POINTS + 4].copy_from_slice(&u32::from(end).to_le_bytes());
        Ok((CURVE << 24) | u32::from(idx))
    }

    pub fn add_near_user(&mut self, name: &str, like: usize, c: usize, child_key: &str, param: Param, metres: f32) -> Res<usize> {
        let h: u32 = hash(name);
        if !self.hashes.is_sorted() || self.slots.iter().enumerate().any(|(i, s)| i != *s) {
            return Err(bad("elink: the users are not stored in hash order"));
        }
        let at: usize = match self.hashes.binary_search(&h) {
            Ok(_) => return Err(bad("elink: the new user is already there")),
            Err(i) => i,
        };
        let from: &User = self.users.get(like).ok_or_else(|| bad("elink: there is no user to copy"))?;
        let call: Call = from.calls.get(c).filter(|x| x.asset() != CONTAINER).ok_or_else(|| bad("elink: there is no call to copy"))?.clone();
        let (prop, prop_pos): (u32, u64) = self.local(PLAYER_DISTANCE).ok_or_else(|| bad("elink: there is no player distance property"))?;
        let key: &str = self.key(like, c).filter(|k| *k != child_key).ok_or_else(|| bad("elink: the new call needs a key of its own"))?;
        let sort: Vec<u16> = if key.as_bytes() < child_key.as_bytes() { vec![0, 1] } else { vec![1, 0] };
        let always: usize = ALWAYS * from.head[10] as usize;
        let before: usize = PROPERTY * from.head[8] as usize + PROPERTY_TRIGGER * from.head[9] as usize;
        if from.head[4..=7].iter().any(|n| *n != 0) || from.triggers.len() != before + always {
            return Err(bad("elink: the user to copy has other triggers than expected"));
        }
        let own: u64 = (CALL * c) as u64;
        let mut fire: Vec<u8> = Vec::new();
        for t in from.triggers[before..].chunks_exact(ALWAYS) {
            if u64_at(t, 8)? == own {
                fire = t.to_vec();
            }
        }
        if fire.is_empty() {
            return Err(bad("elink: the call to copy has no always trigger"));
        }
        fire[8..16].copy_from_slice(&0u64.to_le_bytes());
        let mut head: [u32; 14] = from.head;
        head[1..=11].fill(0);
        head[1] = 1;
        head[2] = 2;
        head[3] = 1;
        head[10] = 1;
        let mut pre: Vec<u8> = prop_pos.to_le_bytes().to_vec();
        pre.extend_from_slice(from.own_params());
        let mut gate: Call = Call::new(call.key_pos(), CONTAINER, call.guid(), call.key_hash(), 0);
        gate.raw[10] = 1;
        let child_pos: usize = self.add_name(child_key)?;
        let param_pos: u64 = self.add_param(param.with(ASSET_NAME, (TEXT << 24) | child_pos as u32)?);
        let mut guid: u32 = hash(&format!("ootrr {h:08x} {child_key}"));
        if guid == call.guid() {
            guid = guid.wrapping_add(1);
        }
        let mut child: Call = Call::new(child_pos as u64, 0, guid, hash(child_key), param_pos);
        child.raw[0x10..0x14].copy_from_slice(&0u32.to_le_bytes());
        child.raw[0x28..0x30].copy_from_slice(&(self.cond.len() as u64).to_le_bytes());
        for w in [0, LESS_THAN_F32, u32::MAX, metres.to_bits()] {
            self.cond.extend_from_slice(&w.to_le_bytes());
        }
        let mut boxes: Vec<u8> = Vec::with_capacity(BOX);
        for w in [0, 1, 1, 0, prop_pos as u32, 0, u32::MAX, prop] {
            boxes.extend_from_slice(&w.to_le_bytes());
        }
        let user: User = User { hash: h, head, pre, sort, pad: Vec::new(), calls: vec![gate, child], boxes, triggers: fire };
        self.hashes.insert(at, h);
        self.users.insert(at, user);
        self.slots.push(self.slots.len());
        self.gap = vec![0; 4 * (self.hashes.len() % 2)];
        Ok(at)
    }

    pub fn key(&self, u: usize, c: usize) -> Option<&str> {
        let call: &Call = self.users.get(u)?.calls.get(c)?;
        self.name(usize::try_from(call.key_pos()).ok()?)
    }

    pub fn find_key(&self, u: usize, key: &str) -> Option<usize> {
        (0..self.users.get(u)?.calls.len()).find(|c| self.key(u, *c) == Some(key))
    }

    pub fn assets(&self, u: usize) -> usize {
        self.users[u].head[3] as usize
    }

    pub fn add_call(&mut self, u: usize, key: &str, param: Param) -> Res<usize> {
        if self.find_key(u, key).is_some() {
            return Err(bad("elink: the user already has this key"));
        }
        let n: usize = self.assets(u);
        let ids: Vec<u16> = self.users[u].calls.iter().map(|c| c.asset()).filter(|a| *a != CONTAINER).collect();
        let mut want: Vec<u16> = ids.clone();
        want.sort_unstable();
        if want.len() != n || want.iter().enumerate().any(|(i, a)| *a as usize != i) || n >= CONTAINER as usize {
            return Err(bad("elink: the user's asset calls are not numbered 0 to n-1"));
        }
        let key_pos: usize = self.add_name(key)?;
        let param_pos: u64 = self.add_param(param);
        let user_name: u32 = self.users[u].hash;
        let mut guid: u32 = hash(&format!("ootrr {user_name:08x} {key}"));
        while self.users[u].calls.iter().any(|c| c.guid() == guid) {
            guid = guid.wrapping_add(1);
        }
        let idx: usize = self.users[u].calls.len();
        let call: Call = Call::new(key_pos as u64, n as u16, guid, hash(key), param_pos);
        let keys: Vec<Vec<u8>> = (0..idx).map(|c| self.key(u, c).unwrap_or("").as_bytes().to_vec()).collect();
        let user: &mut User = &mut self.users[u];
        let place: usize = user.sort.iter().position(|s| keys.get(*s as usize).is_some_and(|k| k.as_slice() > key.as_bytes())).unwrap_or(user.sort.len());
        user.calls.push(call);
        user.sort.insert(place, idx as u16);
        user.pad = vec![0; sort_len(user.sort.len()) - 2 * user.sort.len()];
        user.head[3] += 1;
        Ok(idx)
    }

    pub fn add_blend_user(&mut self, name: &str, like: &str, key: &str, kids: &[(&str, Param)]) -> Res<usize> {
        let from: usize = self.user(like).ok_or_else(|| bad("elink: the user to copy is missing"))?;
        let t: User = self.users[from].clone();
        let plain: bool = t.head[1] == 0 && t.head[4..12].iter().all(|v| *v == 0) && t.triggers.is_empty();
        let blend: bool = t.boxes.get(..4) == Some(BLEND.to_le_bytes().as_slice()) && t.boxes.len() == 16;
        if !plain || !blend || t.calls.len() < 2 || t.calls[0].asset() != CONTAINER || kids.is_empty() {
            return Err(bad("elink: the user to copy is not a plain group"));
        }
        let mut calls: Vec<Call> = Vec::with_capacity(kids.len() + 1);
        let mut top: Call = t.calls[0].clone();
        top.raw[0..8].copy_from_slice(&(self.add_name(key)? as u64).to_le_bytes());
        top.raw[0x14..0x18].copy_from_slice(&hash(&format!("ootrr {name} {key}")).to_le_bytes());
        top.raw[0x18..0x1C].copy_from_slice(&hash(key).to_le_bytes());
        calls.push(top);
        for (i, (k, p)) in kids.iter().enumerate() {
            let key_pos: u64 = self.add_name(k)? as u64;
            let at: u64 = self.add_param(p.clone());
            let mut c: Call = Call::new(key_pos, i as u16, hash(&format!("ootrr {name} {k}")), hash(k), at);
            c.raw[0x10..0x14].copy_from_slice(&0u32.to_le_bytes());
            c.raw[0x28..0x30].copy_from_slice(&t.calls[1].raw[0x28..0x30]);
            calls.push(c);
        }
        let names: Vec<&str> = std::iter::once(key).chain(kids.iter().map(|k| k.0)).collect();
        let mut sort: Vec<u16> = (0..calls.len() as u16).collect();
        sort.sort_by_key(|i| names[*i as usize].as_bytes());
        let mut head: [u32; 14] = t.head;
        head[3] = kids.len() as u32;
        let boxes: Vec<u8> = [BLEND, 1, kids.len() as u32, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let pad: Vec<u8> = vec![0; sort_len(sort.len()) - 2 * sort.len()];
        self.insert_user(User { hash: hash(name), head, pre: t.pre, sort, pad, calls, boxes, triggers: Vec::new() })
    }

    fn insert_user(&mut self, u: User) -> Res<usize> {
        let Err(place) = self.hashes.binary_search(&u.hash) else {
            return Err(bad("elink: the user is already there"));
        };
        let at: usize = self.users.len();
        self.hashes.insert(place, u.hash);
        self.slots.insert(place, at);
        self.users.push(u);
        self.gap = vec![0; 4 * (self.hashes.len() % 2)];
        Ok(at)
    }

    pub fn copy_user(&mut self, name: &str, like: &str, edit: impl Fn(&Param) -> Res<Param>) -> Res<usize> {
        let from: usize = self.user(like).ok_or_else(|| bad("elink: the user to copy is missing"))?;
        let mut u: User = self.users[from].clone();
        u.hash = hash(name);
        for (i, c) in u.calls.iter_mut().enumerate() {
            c.raw[0x14..0x18].copy_from_slice(&hash(&format!("ootrr {name} {i}")).to_le_bytes());
            if c.asset() != CONTAINER {
                let p: Param = edit(self.param_at(c.param_pos()).ok_or_else(|| bad("elink: a call has no parameters"))?)?;
                c.set_param_pos(self.add_param(p));
            }
        }
        self.insert_user(u)
    }

    pub fn write(&self) -> Res<Vec<u8>> {
        let n: usize = self.hashes.len();
        if self.users.len() != n || self.slots.len() != n {
            return Err(bad("elink: users and hashes differ in number"));
        }
        let mut out: Vec<u8> = self.head.clone();
        for h in &self.hashes {
            out.extend_from_slice(&h.to_le_bytes());
        }
        if self.gap.iter().any(|b| *b != 0) {
            return Err(bad("elink: the padding after the user hashes is not zero"));
        }
        out.resize((out.len() + 7) & !7, 0);
        let offs_at: usize = out.len();
        out.resize(offs_at + 8 * n, 0);
        out.extend_from_slice(&self.define);
        for p in &self.params {
            out.extend_from_slice(&p.mask.to_le_bytes());
            for v in &p.vals {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        let mid_at: usize = out.len();
        let local: usize = pos_at(&self.head, AT_LOCAL)? - pos_at(&self.head, AT_OVERWRITE)? + mid_at;
        out.extend_from_slice(&self.mid);
        let before: usize = pos_at(&self.head, AT_USERS_FROM)? - pos_at(&self.head, AT_OVERWRITE)? + mid_at;
        let mut starts: Vec<usize> = Vec::with_capacity(n);
        for u in &self.users {
            starts.push(out.len());
            u.write(&mut out);
        }
        for (i, k) in self.slots.iter().enumerate() {
            let at: usize = *starts.get(*k).ok_or_else(|| bad("elink: a hash points at no user"))?;
            out[offs_at + 8 * i..offs_at + 8 * i + 8].copy_from_slice(&(at as u64).to_le_bytes());
        }
        let cond_at: usize = out.len();
        out.extend_from_slice(&self.cond);
        let names_at: usize = out.len();
        out.extend_from_slice(&self.names);
        while out.len() % ALIGN != 0 {
            out.push(0);
        }
        let size: u32 = u32::try_from(out.len()).map_err(|_| bad("elink: the file is too large"))?;
        let put = |out: &mut Vec<u8>, at: usize, v: u64| out[at..at + 8].copy_from_slice(&v.to_le_bytes());
        out[AT_SIZE..AT_SIZE + 4].copy_from_slice(&size.to_le_bytes());
        out[AT_VALUES..AT_VALUES + 4].copy_from_slice(&(self.values() as u32).to_le_bytes());
        out[AT_PARAMS..AT_PARAMS + 4].copy_from_slice(&(self.params.len() as u32).to_le_bytes());
        out[AT_USERS..AT_USERS + 4].copy_from_slice(&(n as u32).to_le_bytes());
        put(&mut out, AT_OVERWRITE, mid_at as u64);
        put(&mut out, AT_LOCAL, local as u64);
        put(&mut out, AT_USERS_FROM, before as u64);
        put(&mut out, AT_CONDITIONS, cond_at as u64);
        put(&mut out, AT_NAMES, names_at as u64);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::romfs::Romfs;

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = crate::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn game() -> Option<Vec<u8>> {
        let dir: std::path::PathBuf = dump()?;
        let mut rf: Romfs = Romfs::open(&dir).ok()?;
        rf.read_zs(FILE).ok()
    }

    #[test]
    fn a_param_bit_is_replaced_or_added() {
        let p: Param = Param::from_pairs(&[(1, 9), (20, 4)]).unwrap();
        assert_eq!(p.with(20, 5).unwrap().pairs(), vec![(1, 9), (20, 5)]);
        assert_eq!(p.with(21, 6).unwrap().pairs(), vec![(1, 9), (20, 4), (21, 6)]);
        let mut c: Call = Call::new(1, 2, 3, 4, 0x40);
        c.set_param_pos(0x88);
        assert_eq!((c.param_pos(), c.key_pos(), c.asset()), (0x88, 1, 2));
    }

    #[test]
    fn the_game_table_has_a_close_stored_value_for_every_colour_channel() {
        let Some(raw) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let link: Link = Link::parse(&raw).unwrap();
        assert_eq!(link.nearest_f32(1.0, 0.0, 1.0).and_then(|i| link.direct(i as usize)), Some(1.0f32.to_bits()));
        assert_eq!(link.nearest_f32(0.0, 0.0, 1.0).and_then(|i| link.direct(i as usize)), Some(0));
        for k in 0..=255 {
            let want: f32 = k as f32 / 255.0;
            let got: f32 = f32::from_bits(link.direct(link.nearest_f32(want, 0.0, 1.0).unwrap() as usize).unwrap());
            assert!((got - want).abs() < 0.02, "{want} {got}");
        }
    }

    #[test]
    fn a_file_that_is_not_an_effect_link_is_refused() {
        assert!(Link::parse(b"nope").is_err());
        assert!(Link::parse(b"XLNK\x10\0\0\0\x22\0\0\0\0\0\0\0").is_err());
    }

    #[test]
    fn params_keep_their_bits_in_order() {
        let p: Param = Param::from_pairs(&[(12, 7), (0, 3), (1, 5)]).unwrap();
        assert_eq!(p.mask, 0b1_0000_0000_0011);
        assert_eq!(p.vals, vec![3, 5, 7]);
        assert_eq!((p.get(0), p.get(1), p.get(12), p.get(2)), (Some(3), Some(5), Some(7), None));
        assert_eq!(p.pairs(), vec![(0, 3), (1, 5), (12, 7)]);
        assert!(Param::from_pairs(&[(1, 1), (1, 2)]).is_err());
        assert!(Param::from_pairs(&[(64, 1)]).is_err());
    }

    #[test]
    fn the_game_effect_link_rewrites_byte_for_byte() {
        let Some(raw) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let link: Link = Link::parse(&raw).unwrap();
        assert_eq!(link.users.len(), 1267);
        assert_eq!(link.write().unwrap(), raw);
        let stalfos: usize = link.user("Enemy_Stalfos").unwrap();
        assert!(link.find_key(stalfos, "デクの実有効").is_some());
        assert_eq!(link.direct_f32(30.0), Some(0x43));
        assert_eq!(link.direct_f32(1.5), Some(0x4C));
        for (u, user) in link.users.iter().enumerate() {
            let keys: Vec<&[u8]> = user.sort.iter().map(|s| link.key(u, *s as usize).unwrap().as_bytes()).collect();
            assert!(keys.windows(2).all(|w| w[0] <= w[1]), "user {u} keeps its keys sorted");
            assert!(user.calls.iter().all(|c| link.key(u, user.calls.iter().position(|d| d == c).unwrap()).is_some_and(|k| hash(k) == c.key_hash())));
        }
    }

    #[test]
    fn feat_a_near_user_has_the_layout_of_the_game_rolling_rock() {
        let Some(raw) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut link: Link = Link::parse(&raw).unwrap();
        let rock: User = link.users[link.user("Obj_Firetemple_RollingRock_A_01").unwrap()].clone();
        let (prop, pos): (u32, u64) = link.local(PLAYER_DISTANCE).unwrap();
        assert_eq!(rock.pre[..8], pos.to_le_bytes());
        assert_eq!(rock.boxes[0x10..0x18], pos.to_le_bytes());
        assert_eq!(rock.boxes[0x1C..BOX], prop.to_le_bytes());
        assert_eq!(link.local("Ootrr_Nothing"), None);
        let like: usize = link.user("Obj_Spirit_Poe_Imprisoned_01").unwrap();
        let wait: usize = link.find_key(like, "Wait").unwrap();
        let p: Param = link.param_at(link.users[like].calls[wait].param_pos()).unwrap().clone();
        let u: usize = link.add_near_user("Ootrr_Test", like, wait, "WaitNear", p, 50.0).unwrap();
        let user: &User = &link.users[u];
        assert_eq!(user.pre[..8], rock.pre[..8]);
        assert_eq!(&user.pre[8..], rock.own_params());
        let (gate, child, rock_gate, rock_child): (&[u8; CALL], &[u8; CALL], &[u8; CALL], &[u8; CALL]) = (&user.calls[0].raw, &user.calls[1].raw, &rock.calls[0].raw, &rock.calls[2].raw);
        for (a, b) in [(gate, rock_gate), (child, rock_child)] {
            assert_eq!((&a[0x08..0x14], &a[0x1C..0x20], &a[0x2C..]), (&b[0x08..0x14], &b[0x1C..0x20], &b[0x2C..]));
        }
        assert_eq!(gate[0x1C..], rock_gate[0x1C..]);
        let cond = |c: &[u8; CALL]| -> Vec<u8> {
            let at: usize = u32_at(c, 0x28).unwrap() as usize;
            link.cond[at..at + 16].to_vec()
        };
        assert_eq!(cond(child), cond(rock_child));
        assert_eq!((user.boxes.len(), &user.boxes[0x0C..]), (BOX, &rock.boxes[0x0C..BOX]));
        assert_eq!((&user.boxes[..4], &rock.boxes[..4]), ([0; 4].as_slice(), [0; 4].as_slice()));
        assert_eq!(user.triggers[4..], rock.triggers[rock.triggers.len() - ALWAYS + 4..]);
    }

    #[test]
    fn feat_a_copied_user_starts_one_call_near_the_player_and_leaves_the_rest_alone() {
        let Some(raw) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let was: Link = Link::parse(&raw).unwrap();
        let mut link: Link = was.clone();
        let like: usize = link.user("Obj_Spirit_Poe_Imprisoned_02").unwrap();
        let wait: usize = link.find_key(like, "Wait").unwrap();
        let contact: usize = link.find_key(like, "Contact").unwrap();
        let p: Param = link.param_at(link.users[like].calls[wait].param_pos()).unwrap().with(23, 0).unwrap();
        assert!(link.add_near_user("Ootrr_Test", like, contact, "WaitNear", p.clone(), 2.0).is_err(), "a call that something else starts is refused");
        assert!(link.add_near_user("Ootrr_Test", like, wait, "Wait", p.clone(), 2.0).is_err(), "the new call needs its own key");
        assert_eq!(link, was, "a refusal changes nothing");
        let u: usize = link.add_near_user("Ootrr_Test", like, wait, "WaitNear", p.clone(), 2.0).unwrap();
        assert!(link.add_near_user("Ootrr_Test", like, wait, "WaitNear", p.clone(), 2.0).is_err(), "a user is added once");
        let out: Vec<u8> = link.write().unwrap();
        let back: Link = Link::parse(&out).unwrap();
        assert_eq!(back.write().unwrap(), out);
        assert_eq!((&back.mid, &back.define, &back.names[..was.names.len()]), (&was.mid, &was.define, was.names.as_slice()));
        assert_eq!(back.cond.len(), was.cond.len() + 16);
        assert_eq!(back.cond[..was.cond.len()], was.cond);
        assert_eq!(back.cond[was.cond.len()..], [0, 0, 0, 0, 2, 3, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0x40], "nearer than 2.0");
        assert_eq!(back.params[..was.params.len()], was.params);
        assert_eq!(back.user("Ootrr_Test"), Some(u));
        assert!(back.hashes.is_sorted());
        let user: &User = &back.users[u];
        assert_eq!((user.calls.len(), &user.head[1..=11]), (2, [1, 2, 1, 0, 0, 0, 0, 0, 0, 1, 0].as_slice()));
        assert_eq!((back.key(u, 0), back.key(u, 1), user.sort.as_slice()), (Some("Wait"), Some("WaitNear"), [0, 1].as_slice()));
        assert_eq!((user.calls[0].asset(), user.calls[1].asset()), (CONTAINER, 0));
        assert_ne!(user.calls[0].guid(), user.calls[1].guid());
        assert_eq!(u64_at(&user.calls[1].raw, 0x28).unwrap(), was.cond.len() as u64);
        let own: &Param = back.param_at(user.calls[1].param_pos()).unwrap();
        assert_eq!(own.get(ASSET_NAME).and_then(|v| back.text(v)), Some("WaitNear"));
        assert_eq!(own.with(ASSET_NAME, p.get(ASSET_NAME).unwrap()).unwrap(), p);
        assert_eq!(own.get(54), None, "the wisp may fade out when the switch turns off");
        let old: &User = &was.users[like];
        assert_eq!(user.triggers, old.triggers[old.triggers.len() - ALWAYS..], "it starts by itself, as the copied call does");
        assert_eq!(&user.pre[8..], old.own_params());
        let rest: Vec<&User> = back.users.iter().enumerate().filter(|(i, _)| *i != u).map(|(_, x)| x).collect();
        assert_eq!(rest, was.users.iter().collect::<Vec<&User>>());
    }

    #[test]
    fn feat_a_player_distance_curve_has_the_layout_of_the_game_curve() {
        let Some(raw) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let was: Link = Link::parse(&raw).unwrap();
        let mut link: Link = was.clone();
        for points in [&[][..], &[(1.0, 0.5)], &[(2.0, 0.5), (1.0, 0.0)], &[(1.0, 0.5), (1.0, 0.0)], &[(f32::NAN, 0.5), (1.0, 0.0)]] {
            assert!(link.add_player_distance_curve(points).is_err(), "{points:?}");
            assert_eq!(link, was, "a refusal changes nothing");
        }
        let tag: u32 = link.add_player_distance_curve(&[(0.98, 0.28), (1.6, 0.0)]).unwrap();
        let (curves, pts): (usize, usize) = (u32_at(&was.head, AT_CURVES).unwrap() as usize, u32_at(&was.head, AT_POINTS).unwrap() as usize);
        assert_eq!((tag, curves, pts), (0x0200_00EE, 238, 838));
        let poe: &Param = was.params.iter().find(|p| p.vals.iter().any(|v| was.text(*v) == Some("Enm_GuidePoe_Wait_00"))).unwrap();
        assert_eq!(poe.get(23), Some(0x0200_00D5));
        assert_eq!(poe.get(23).map(|v| v >> 24), Some(tag >> 24));
        let at: usize = was.mid.len() - POINT_SIZE * pts;
        let old: usize = at - CURVE_SIZE * (curves - 111);
        assert_eq!(old, 0x2E38);
        assert_eq!(link.mid[at + 2..at + CURVE_SIZE], was.mid[old + 2..old + CURVE_SIZE]);
        assert_eq!(usize::from(u16_at(&link.mid, at).unwrap()), pts);
        assert_eq!(link.mid[..at], was.mid[..at]);
        let end: usize = was.mid.len() + CURVE_SIZE;
        assert_eq!(link.mid[at + CURVE_SIZE..end], was.mid[at..]);
        let tail: Vec<u8> = [0.98f32, 0.28, 1.6, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(link.mid[end..], tail);
        assert_eq!((u32_at(&link.head, AT_CURVES).unwrap(), u32_at(&link.head, AT_POINTS).unwrap()), (239, 840));
        let out: Vec<u8> = link.write().unwrap();
        let back: Link = Link::parse(&out).unwrap();
        assert_eq!(back.write().unwrap(), out);
        assert_eq!((&back.mid, &back.params, &back.users, &back.cond, &back.names[..was.names.len()]), (&link.mid, &was.params, &was.users, &was.cond, was.names.as_slice()));
        assert_eq!(link.add_player_distance_curve(&[(1.0, 1.0), (2.0, 0.0)]).unwrap(), tag + 1);
    }

    #[test]
    fn a_new_call_lands_in_one_user_and_leaves_the_rest_alone() {
        let Some(raw) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let was: Link = Link::parse(&raw).unwrap();
        let mut link: Link = was.clone();
        let u: usize = link.user("Enemy_Keese").unwrap();
        let effect: u32 = (TEXT << 24) | link.find_name("Ply_Magic_FaroreWind_Trigger_00").unwrap() as u32;
        let key: &str = "OotrrTest";
        let key_at: u32 = (TEXT << 24) | link.add_name(key).unwrap() as u32;
        let p: Param = Param::from_pairs(&[(0, key_at), (1, effect)]).unwrap();
        let c: usize = link.add_call(u, key, p.clone()).unwrap();
        assert!(link.add_call(u, key, p.clone()).is_err(), "a key is added once");
        let out: Vec<u8> = link.write().unwrap();
        assert_eq!(out.len() % ALIGN, 0);
        let back: Link = Link::parse(&out).unwrap();
        assert_eq!(back.write().unwrap(), out);
        assert_eq!(back.find_key(u, key), Some(c));
        assert_eq!(back.users[u].calls.len(), was.users[u].calls.len() + 1);
        assert_eq!(back.assets(u), was.assets(u) + 1);
        let call: &Call = &back.users[u].calls[c];
        assert_eq!(call.asset() as usize, was.assets(u));
        assert_eq!(back.param_at(call.param_pos()), Some(&p));
        assert_eq!(back.text(back.param_at(call.param_pos()).unwrap().get(1).unwrap()), Some("Ply_Magic_FaroreWind_Trigger_00"));
        for (i, user) in back.users.iter().enumerate() {
            if i != u {
                assert_eq!(user, &was.users[i]);
            }
        }
        assert_eq!(back.users[u].triggers, was.users[u].triggers);
        assert_eq!(back.users[u].boxes, was.users[u].boxes);
        assert_eq!(&back.params[..was.params.len()], &was.params[..]);
        assert_eq!((back.mid.clone(), back.cond.clone(), back.define.clone()), (was.mid.clone(), was.cond.clone(), was.define.clone()));
        assert_eq!(&back.names[..was.names.len()], &was.names[..]);
    }
}
