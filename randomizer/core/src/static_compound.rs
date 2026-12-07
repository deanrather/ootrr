//! A map tile's baked static collision:
//! Phive/StaticCompoundBody/<scene>/<map>_X<i>_Z<j>.Nin_Ounce_NVN2.bphsc.zs.
//!
//! The game takes a map's static collision and its static water from these tiles, not from the
//! actors in the map files: an actor copied into a map with a model and no tile entry shows but
//! is not solid or swimmable, and an actor whose Gyaml changes keeps the collision its old self
//! baked here. The tile ties what it bakes to actors by hash, and the actor's presence turns it on
//! and off (vanilla gossip stones and Dream World pedestals vanish this way, collision and all).
//!
//! The layout, read from the dump (every tile of Kokiri Forest and Kakariko follows it):
//!
//! * "Phive\0" and a 0x510-byte header. At 0x0c a list of section offsets that ends with the file
//!   size; at 0x28c the sections' sizes, one per offset (the last one 0). Each section starts
//!   16-aligned where the one before ends, its size counting its padding. The rest is zero.
//! * In a full tile (22 sections):
//!   - section 1, the actors: 32 bytes each, `u32 first body, u32 last body` (both !0 for an actor
//!     with no body, such as water), `u64 hash`, `u32 SRTHash`, then zero;
//!   - section 2, the actor hashes in an open table of twice as many u64 slots, each hash in slot
//!     `hash % slots` or the next free one after it;
//!   - section 3, one u16 per slot: the actor index of the hash there;
//!   - section 18, water boxes, 72 bytes each; section 19, water cylinders, 112 bytes each. A
//!     record's actor hash is at 0x38 (0 for water that never goes away) and the actor's
//!     placement GroupGUID at 0x40.
//!   - the last section is a nested Phive file whose offsets count from its own start, so it can
//!     move.
//!   - section 0, a fixed-size block that counts the lists: the actors as a u32 at 0xc010, and,
//!     where sections 18 and 19 are the water lists, the boxes and cylinders as u16s at 0xc03a and
//!     0xc03e and again as u32s 16 and 12 bytes before its end. The game sizes the actor table
//!     from that count, not from section 1, so a count left behind breaks every lookup by hash:
//!     baked collision then never turns off (Kakariko's doors stayed shut as walls).

use crate::error::{Error, Res};

pub const MAGIC: &[u8; 6] = b"Phive\0";
pub const HEAD: usize = 0x510;
const OFFSETS: usize = 0x0c;
const SIZES: usize = 0x28c;
/// The sections of a tile that holds actors and water lists.
pub const FULL: usize = 22;
pub const ACTORS: usize = 1;
pub const SLOTS: usize = 2;
pub const INDEX: usize = 3;
pub const WATER_BOXES: usize = 18;
pub const WATER_CYLINDERS: usize = 19;
pub const ACTOR: usize = 32;
pub const WATER_BOX: usize = 72;
pub const WATER_CYLINDER: usize = 112;
/// Where a water record names its actor, and that actor's placement group.
pub const WATER_ACTOR: usize = 0x38;
pub const WATER_GROUP: usize = 0x40;
pub const WATER_GROUP_ID: usize = 0;
const NO_BODY: u32 = u32::MAX;
/// Where section 0 counts the actors, and the water boxes and cylinders (u16).
const ACTOR_COUNT: usize = 0xc010;
const BOX_COUNT: usize = 0xc03a;
const CYLINDER_COUNT: usize = 0xc03e;
/// The u32 water counts, measured back from the end of section 0.
const BOX_COUNT_END: usize = 16;
const CYLINDER_COUNT_END: usize = 12;

fn u32_at(b: &[u8], o: usize) -> Res<u32> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or(Error::Format("static compound: the file ends early"))
}

fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut x: [u8; 8] = [0; 8];
    x.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(x)
}

fn pad16(v: &mut Vec<u8>) {
    while v.len() % 16 != 0 {
        v.push(0);
    }
}

/// A tile split into its header and its sections (each with its padding).
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    head: Vec<u8>,
    pub secs: Vec<Vec<u8>>,
}

impl Tile {
    pub fn parse(b: &[u8]) -> Res<Tile> {
        if b.len() < HEAD || &b[..6] != MAGIC {
            return Err(Error::Format("static compound: not a Phive file"));
        }
        if u32_at(b, OFFSETS)? as usize != HEAD {
            return Err(Error::Format("static compound: the header is not the expected size"));
        }
        let mut offs: Vec<usize> = Vec::new();
        loop {
            let at: usize = OFFSETS + 4 * offs.len();
            if at + 4 > SIZES {
                return Err(Error::Format("static compound: the section list does not end with the file size"));
            }
            let o: usize = u32_at(b, at)? as usize;
            offs.push(o);
            if o == b.len() {
                break;
            }
        }
        let n: usize = offs.len() - 1;
        for i in 0..n {
            if offs[i] % 16 != 0 || offs[i] > offs[i + 1] || u32_at(b, SIZES + 4 * i)? as usize != offs[i + 1] - offs[i] {
                return Err(Error::Format("static compound: a section's offset and size disagree"));
            }
        }
        if u32_at(b, SIZES + 4 * n)? != 0 {
            return Err(Error::Format("static compound: the size list is longer than the section list"));
        }
        let listed = |o: usize| (OFFSETS..OFFSETS + 4 * (n + 1)).contains(&o) || (SIZES..SIZES + 4 * (n + 1)).contains(&o);
        if (OFFSETS..HEAD).any(|o| !listed(o) && b[o] != 0) {
            return Err(Error::Format("static compound: the header holds more than the section lists"));
        }
        let t: Tile = Tile { head: b[..HEAD].to_vec(), secs: (0..n).map(|i| b[offs[i]..offs[i + 1]].to_vec()).collect() };
        if t.secs.len() == FULL {
            t.check_actors()?;
        }
        Ok(t)
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.head.clone();
        let n: usize = self.secs.len();
        let mut at: usize = HEAD;
        for (i, s) in self.secs.iter().enumerate() {
            out[OFFSETS + 4 * i..OFFSETS + 4 * i + 4].copy_from_slice(&(at as u32).to_le_bytes());
            out[SIZES + 4 * i..SIZES + 4 * i + 4].copy_from_slice(&(s.len() as u32).to_le_bytes());
            at += s.len();
        }
        out[OFFSETS + 4 * n..OFFSETS + 4 * n + 4].copy_from_slice(&(at as u32).to_le_bytes());
        out[SIZES + 4 * n..SIZES + 4 * n + 4].copy_from_slice(&0u32.to_le_bytes());
        for s in &self.secs {
            out.extend_from_slice(s);
        }
        out
    }

    fn full(&self) -> Res<()> {
        if self.secs.len() != FULL {
            return Err(Error::Format("static compound: the tile has no actor and water lists"));
        }
        Ok(())
    }

    pub fn actors(&self) -> Vec<u64> {
        let s: &[u8] = &self.secs[ACTORS];
        (0..s.len() / ACTOR).map(|i| u64_at(s, ACTOR * i + 8)).collect()
    }

    /// The actor index of a hash, read the way the game reads the slot table.
    pub fn find(&self, h: u64) -> Option<usize> {
        let slots: &[u8] = &self.secs[SLOTS];
        let cap: usize = slots.len() / 8;
        if h == 0 || cap == 0 {
            return None;
        }
        let mut s: usize = (h % cap as u64) as usize;
        for _ in 0..cap {
            match u64_at(slots, 8 * s) {
                0 => return None,
                x if x == h => {
                    let i: &[u8] = &self.secs[INDEX];
                    return Some(u16::from_le_bytes([i[2 * s], i[2 * s + 1]]) as usize);
                }
                _ => s = (s + 1) % cap,
            }
        }
        None
    }

    fn check_actors(&self) -> Res<()> {
        let hs: Vec<u64> = self.actors();
        if self.secs[ACTORS].len() % ACTOR != 0 || self.secs[SLOTS].len() != 16 * hs.len() || self.secs[INDEX].len() < 4 * hs.len() {
            return Err(Error::Format("static compound: the actor lists are not the expected sizes"));
        }
        if hs.iter().enumerate().any(|(i, h)| self.find(*h) != Some(i)) {
            return Err(Error::Format("static compound: the actor hash table does not find every actor"));
        }
        Ok(())
    }

    /// The records of a water section that name the actor `h`.
    pub fn water(&self, sec: usize, h: u64) -> Res<Vec<Vec<u8>>> {
        self.full()?;
        let size: usize = match sec {
            WATER_BOXES => WATER_BOX,
            WATER_CYLINDERS => WATER_CYLINDER,
            _ => return Err(Error::Format("static compound: not a water section")),
        };
        let s: &[u8] = &self.secs[sec];
        Ok((0..s.len() / size).map(|i| &s[size * i..size * (i + 1)]).filter(|r| u64_at(r, WATER_ACTOR) == h).map(|r| r.to_vec()).collect())
    }

    /// A count in section 0, `w` bytes wide.
    fn count(&self, at: usize, w: usize) -> Res<usize> {
        let b: &[u8] = self.secs[0].get(at..at + w).ok_or(Error::Format("static compound: section 0 is too short for its counts"))?;
        Ok(if w == 2 { u16::from_le_bytes([b[0], b[1]]) as usize } else { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize })
    }

    pub fn counts(&self) -> Res<[usize; 3]> {
        self.full()?;
        Ok([self.count(ACTOR_COUNT, 4)?, self.count(BOX_COUNT, 2)?, self.count(CYLINDER_COUNT, 2)?])
    }

    /// Raises a count in section 0 from `n`, the length of its list before one more is added.
    fn bump(&mut self, at: usize, w: usize, n: usize) -> Res<()> {
        if self.count(at, w)? != n {
            return Err(Error::Format("static compound: section 0 does not count the list where expected"));
        }
        let m: u32 = u32::try_from(n + 1).map_err(|_| Error::Format("static compound: a list is too long"))?;
        if w == 2 {
            let x: u16 = u16::try_from(m).map_err(|_| Error::Format("static compound: a list is too long"))?;
            self.secs[0][at..at + 2].copy_from_slice(&x.to_le_bytes());
        } else {
            self.secs[0][at..at + 4].copy_from_slice(&m.to_le_bytes());
        }
        Ok(())
    }

    /// Adds an actor with no body, after the others, and rebuilds the hash table.
    pub fn add_actor(&mut self, h: u64, srt: u32) -> Res<()> {
        self.full()?;
        if h == 0 || self.find(h).is_some() {
            return Err(Error::Format("static compound: the tile already holds that actor"));
        }
        let mut e: Vec<u8> = Vec::with_capacity(ACTOR);
        e.extend_from_slice(&NO_BODY.to_le_bytes());
        e.extend_from_slice(&NO_BODY.to_le_bytes());
        e.extend_from_slice(&h.to_le_bytes());
        e.extend_from_slice(&srt.to_le_bytes());
        e.resize(ACTOR, 0);
        let n: usize = self.secs[ACTORS].len() / ACTOR;
        self.bump(ACTOR_COUNT, 4, n)?;
        self.secs[ACTORS].truncate(n * ACTOR);
        self.secs[ACTORS].extend_from_slice(&e);
        pad16(&mut self.secs[ACTORS]);
        let (slots, index) = table(&self.actors())?;
        self.secs[SLOTS] = slots;
        self.secs[INDEX] = index;
        self.check_actors()
    }

    /// Adds a water record after the others of its section.
    pub fn add_water(&mut self, sec: usize, rec: &[u8]) -> Res<()> {
        self.full()?;
        let size: usize = match sec {
            WATER_BOXES => WATER_BOX,
            WATER_CYLINDERS => WATER_CYLINDER,
            _ => return Err(Error::Format("static compound: not a water section")),
        };
        if rec.len() != size {
            return Err(Error::Format("static compound: a water record is not the size of its section's"));
        }
        let h: u64 = u64_at(rec, WATER_ACTOR);
        if h != 0 && self.find(h).is_none() {
            return Err(Error::Format("static compound: a water record names an actor the tile lacks"));
        }
        let n: usize = self.secs[sec].len() / size;
        let end: usize = self.secs[0].len();
        let (short, long) = if sec == WATER_BOXES { (BOX_COUNT, end - BOX_COUNT_END) } else { (CYLINDER_COUNT, end - CYLINDER_COUNT_END) };
        if self.count(short, 2)? != n || self.count(long, 4)? != n {
            return Err(Error::Format("static compound: the tile does not count its water where expected"));
        }
        self.bump(short, 2, n)?;
        self.bump(long, 4, n)?;
        self.secs[sec].truncate(n * size);
        self.secs[sec].extend_from_slice(rec);
        pad16(&mut self.secs[sec]);
        Ok(())
    }
}

/// The slot table and slot index for these actor hashes, filled in actor order.
pub fn table(hs: &[u64]) -> Res<(Vec<u8>, Vec<u8>)> {
    let cap: usize = 2 * hs.len();
    if hs.len() > u16::MAX as usize {
        return Err(Error::Format("static compound: too many actors for the slot index"));
    }
    let mut slots: Vec<u64> = vec![0; cap];
    let mut index: Vec<u16> = vec![0; cap];
    for (i, h) in hs.iter().enumerate() {
        let mut s: usize = (h % cap as u64) as usize;
        while slots[s] != 0 {
            if slots[s] == *h {
                return Err(Error::Format("static compound: two actors share a hash"));
            }
            s = (s + 1) % cap;
        }
        slots[s] = *h;
        index[s] = i as u16;
    }
    let a: Vec<u8> = slots.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut b: Vec<u8> = index.iter().flat_map(|x| x.to_le_bytes()).collect();
    pad16(&mut b);
    Ok((a, b))
}

/// A copy of a water record for another actor, outside any placement group.
pub fn water_for(rec: &[u8], h: u64) -> Vec<u8> {
    let mut r: Vec<u8> = rec.to_vec();
    r[WATER_ACTOR..WATER_ACTOR + 8].copy_from_slice(&h.to_le_bytes());
    r[WATER_GROUP..WATER_GROUP + 8].copy_from_slice(&0u64.to_le_bytes());
    r[WATER_GROUP_ID..WATER_GROUP_ID + 4].copy_from_slice(&0u32.to_le_bytes());
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::romfs::Romfs;

    fn rom() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    pub const KAK: &str = "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_";
    pub const KF: &str = "Phive/StaticCompoundBody/KokiriForest/KokiriForest_";

    fn tile(name: &str) -> String {
        format!("{name}.Nin_Ounce_NVN2.bphsc.zs")
    }

    /// Every tile reads and writes back byte for byte, and in every full tile the hash table is
    /// exactly what filling it in actor order gives, so a rebuilt one is what the game's own
    /// tool would write.
    #[test]
    fn tiles_round_trip_and_the_slot_table_is_rebuilt_exactly() {
        let Some(mut rf) = rom() else { return };
        let mut full: usize = 0;
        for dir in ["Phive/StaticCompoundBody/KakarikoVillage", "Phive/StaticCompoundBody/KokiriForest"] {
            for f in rf.list(dir).unwrap().into_iter().filter(|f| f.contains("_X")) {
                let raw: Vec<u8> = rf.read_zs(&f).unwrap();
                let t: Tile = Tile::parse(&raw).unwrap_or_else(|e| panic!("{f}: {e}"));
                assert!(t.write() == raw, "{f} writes back");
                if t.secs.len() != FULL {
                    continue;
                }
                full += 1;
                let (a, b) = table(&t.actors()).unwrap();
                assert!(a == t.secs[SLOTS] && b == t.secs[INDEX], "{f} slot table");
            }
        }
        assert!(full >= 5, "{full} full tiles");
    }

    #[test]
    fn an_added_water_actor_is_found_and_nothing_else_moves() {
        let Some(mut rf) = rom() else { return };
        let child: Tile = Tile::parse(&rf.read_zs(&tile(&format!("{KAK}Child_X3_Z4"))).unwrap()).unwrap();
        let raw: Vec<u8> = rf.read_zs(&tile(&format!("{KAK}Adult_X3_Z4"))).unwrap();
        let before: Tile = Tile::parse(&raw).unwrap();
        let mut t: Tile = before.clone();
        let corridor: Vec<Vec<u8>> = child.water(WATER_BOXES, 8609798591235250311).unwrap();
        assert_eq!(corridor.len(), 1);
        let h: u64 = 0x1234_5678_9abc_def1;
        t.add_actor(h, 7).unwrap();
        assert!(t.add_actor(h, 7).is_err(), "twice");
        t.add_water(WATER_BOXES, &water_for(&corridor[0], h)).unwrap();
        assert!(t.add_water(WATER_BOXES, &water_for(&corridor[0], h + 1)).is_err(), "an unknown actor");
        let out: Vec<u8> = t.write();
        let back: Tile = Tile::parse(&out).unwrap();
        assert!(back.secs == t.secs, "reads back");
        let n: usize = before.actors().len();
        assert_eq!(back.find(h), Some(n));
        assert_eq!(back.actors()[..n], before.actors()[..]);
        for (i, a) in before.actors().iter().enumerate() {
            assert_eq!(back.find(*a), Some(i));
        }
        assert_eq!(back.secs[ACTORS][n * ACTOR..(n + 1) * ACTOR][..8], [0xff; 8]);
        let w: Vec<Vec<u8>> = back.water(WATER_BOXES, h).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0][..WATER_ACTOR], corridor[0][..WATER_ACTOR], "same box, same place");
        for (i, (x, y)) in before.secs.iter().zip(back.secs.iter()).enumerate() {
            if ![0, ACTORS, SLOTS, INDEX, WATER_BOXES].contains(&i) {
                assert!(x == y, "section {i} is untouched");
            }
        }
        let was: [usize; 3] = before.counts().unwrap();
        assert_eq!(back.counts().unwrap(), [was[0] + 1, was[1] + 1, was[2]]);
        assert_eq!(before.secs[0].len(), back.secs[0].len());
        assert_eq!(before.secs[0].iter().zip(back.secs[0].iter()).filter(|(x, y)| x != y).count(), 3, "section 0 changes in its counts only");
        assert_eq!(back.secs[WATER_BOXES][..before.secs[WATER_BOXES].len()], before.secs[WATER_BOXES][..]);
    }

    #[test]
    fn a_copied_record_leaves_its_placement_group() {
        let Some(mut rf) = rom() else { return };
        let child: Tile = Tile::parse(&rf.read_zs(&tile(&format!("{KAK}Child_X3_Z4"))).unwrap()).unwrap();
        let adult: Tile = Tile::parse(&rf.read_zs(&tile(&format!("{KAK}Adult_X3_Z4"))).unwrap()).unwrap();
        let id = |r: &[u8]| -> u32 { u32::from_le_bytes([r[WATER_GROUP_ID], r[WATER_GROUP_ID + 1], r[WATER_GROUP_ID + 2], r[WATER_GROUP_ID + 3]]) };
        let shaft: Vec<Vec<u8>> = child.water(WATER_CYLINDERS, 12433620015886161611).unwrap();
        assert_eq!(shaft.len(), 1);
        assert_eq!(id(&shaft[0]), 8930);
        assert_ne!(u64_at(&shaft[0], WATER_GROUP), 0);
        let all: Vec<&[u8]> = child.secs[WATER_CYLINDERS].chunks_exact(WATER_CYLINDER).collect();
        let loose: usize = all.iter().filter(|r| id(r) == 0).count();
        assert_eq!((all.len(), loose), (7, 6));
        assert_eq!(child.counts().unwrap()[2], loose, "the short count leaves the grouped water out");
        assert_eq!(id(all[all.len() - 1]), 8930, "grouped water comes last");
        let theirs: Vec<&[u8]> = adult.secs[WATER_CYLINDERS].chunks_exact(WATER_CYLINDER).collect();
        assert!(theirs.iter().all(|r| id(r) == 0) && adult.counts().unwrap()[2] == theirs.len());
        let h: u64 = 0x1234_5678_9abc_def1;
        let mine: Vec<u8> = water_for(&shaft[0], h);
        assert_eq!((id(&mine), u64_at(&mine, WATER_GROUP), u64_at(&mine, WATER_ACTOR)), (0, 0, h));
        assert_eq!(mine[4..WATER_ACTOR], shaft[0][4..WATER_ACTOR]);
        assert_eq!(mine[WATER_GROUP + 8..], shaft[0][WATER_GROUP + 8..]);
        let free: Vec<Vec<u8>> = child.water(WATER_CYLINDERS, 9611928493478378772).unwrap();
        assert_eq!(free.len(), 1);
        assert_eq!(mine[WATER_GROUP..], free[0][WATER_GROUP..], "the same tail as the game's own loose cylinders");
    }

    #[test]
    fn a_small_tile_has_no_lists_to_edit() {
        let Some(mut rf) = rom() else { return };
        let mut t: Tile = Tile::parse(&rf.read_zs(&tile(&format!("{KF}Adult_X0_Z0"))).unwrap()).unwrap();
        assert!(t.secs.len() < FULL);
        assert!(t.add_actor(1, 0).is_err());
    }
}
