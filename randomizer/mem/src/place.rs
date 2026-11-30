use ootrr_core::murmur::murmur3_32;

use crate::gdm::{MIN_PTR, TABLES};

const BOOL_VT: u64 = TABLES[0].vt;
const FLOAT_VT: u64 = TABLES[2].vt;
const BOOL: (u64, u64, u64) = (0x170, 0x18, 0x16);
const TEXT: (u64, u64, u64) = (0x770, 0x108, 0x68);
const FLOAT: (u64, u64, u64) = (0x2f0, 0x28, 0x1c);
const VEC: (u64, u64, u64) = (0x530, 0x40, 0x24);
const MAX_CNT: u32 = 1 << 17;
const MAX_CAP: u32 = 1 << 18;
const MAX_PROBES: u32 = 4096;
const MAX_TEXT: usize = 64;
const FAR: f32 = 1e6;

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub map: String,
    pub child: Option<bool>,
    pub pos: Option<[f32; 3]>,
    pub yaw: Option<f32>,
}

type Read<'a> = &'a dyn Fn(u64, usize) -> Option<Vec<u8>>;
type Spot = (u64, u64, u64);

fn r32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn r64(b: &[u8], o: usize) -> u64 {
    r32(b, o) as u64 | (r32(b, o + 4) as u64) << 32
}

fn entry(rd: Read, at: u64, stride: u64, hash: u32) -> Option<u64> {
    let hd: Vec<u8> = rd(at, 0x28)?;
    let (cnt, cap): (u32, u32) = (r32(&hd, 0x08), r32(&hd, 0x24));
    if cnt == 0 || cnt > MAX_CNT || cap < cnt || cap > MAX_CAP {
        return None;
    }
    let (ents, table): (u64, u64) = (r64(&hd, 0x10), r64(&hd, 0x18));
    if ents < MIN_PTR || table < MIN_PTR {
        return None;
    }
    for i in 0..cap.min(MAX_PROBES) {
        let slot: u32 = ((hash as u64 + i as u64) % cap as u64) as u32;
        let s: Vec<u8> = rd(table.checked_add(slot as u64 * 8)?, 8)?;
        match r32(&s, 0) {
            0 => return None,
            h if h == hash => {
                let n: u32 = r32(&s, 4);
                return if n < cnt { ents.checked_add(n as u64 * stride) } else { None };
            }
            _ => {}
        }
    }
    None
}

fn value(rd: Read, base: u64, t: Spot, vt: Option<u64>, name: &str) -> Option<u64> {
    let e: u64 = entry(rd, base.checked_add(t.0)?, t.1, murmur3_32(name.as_bytes(), 0))?;
    if let Some(v) = vt
        && r64(&rd(e, 8)?, 0) != v
    {
        return None;
    }
    e.checked_add(t.2)
}

fn text(rd: Read, base: u64, name: &str) -> Option<String> {
    let p: u64 = r64(&rd(value(rd, base, TEXT, None, name)?, 8)?, 0);
    if p < MIN_PTR {
        return None;
    }
    let b: Vec<u8> = rd(p, MAX_TEXT)?;
    let n: usize = b.iter().position(|c| *c == 0)?;
    let s: String = String::from_utf8(b[..n].to_vec()).ok()?;
    if s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') { Some(s) } else { None }
}

fn flag(rd: Read, main: u64, base: u64, name: &str) -> Option<bool> {
    let at: u64 = value(rd, base, BOOL, main.checked_add(BOOL_VT), name)?;
    Some(rd(at, 1)?[0] & 1 != 0)
}

fn float(rd: Read, main: u64, base: u64, name: &str) -> Option<f32> {
    let at: u64 = value(rd, base, FLOAT, main.checked_add(FLOAT_VT), name)?;
    let v: f32 = f32::from_bits(r32(&rd(at, 4)?, 0));
    if v.abs() < FAR { Some(v) } else { None }
}

fn vec3(rd: Read, base: u64, name: &str) -> Option<[f32; 3]> {
    let b: Vec<u8> = rd(value(rd, base, VEC, None, name)?, 12)?;
    let v: [f32; 3] = [0, 4, 8].map(|o| f32::from_bits(r32(&b, o)));
    if v.iter().all(|x| x.abs() < FAR) { Some(v) } else { None }
}

pub fn read(rd: Read, main: u64, base: u64) -> Option<Place> {
    let map: String = text(rd, base, "Sequence_CurrentBanc")?;
    Some(Place {
        map,
        child: flag(rd, main, base, "Sequence_IsChildhood"),
        pos: vec3(rd, base, "Player_Pos_For_Map"),
        yaw: float(rd, main, base, "Player_Rot_For_Map"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP: usize = 8;
    const MAIN: u64 = 0x8000_0000;
    const BASE: u64 = MIN_PTR;

    struct Fake(Vec<u8>);

    impl Fake {
        fn put(&mut self, at: usize, b: &[u8]) {
            self.0[at..at + b.len()].copy_from_slice(b);
        }

        fn table(&mut self, at: usize, ents: usize, rows: &[&str]) {
            let t: usize = ents + 0x800;
            self.put(at + 8, &(rows.len() as u32).to_le_bytes());
            self.put(at + 0x10, &(BASE + ents as u64).to_le_bytes());
            self.put(at + 0x18, &(BASE + t as u64).to_le_bytes());
            self.put(at + 0x24, &(CAP as u32).to_le_bytes());
            for (i, n) in rows.iter().enumerate() {
                let h: u32 = murmur3_32(n.as_bytes(), 0);
                let mut s: usize = h as usize % CAP;
                while r32(&self.0, t + 8 * s) != 0 {
                    s = (s + 1) % CAP;
                }
                self.put(t + 8 * s, &h.to_le_bytes());
                self.put(t + 8 * s + 4, &(i as u32).to_le_bytes());
            }
        }

        fn read(&self, at: u64, n: usize) -> Option<Vec<u8>> {
            let at: usize = at.checked_sub(BASE)? as usize;
            self.0.get(at..at.checked_add(n)?).map(<[u8]>::to_vec)
        }
    }

    fn place(f: &Fake) -> Option<Place> {
        read(&|a, n| f.read(a, n), MAIN, BASE)
    }

    fn game() -> Fake {
        let mut f: Fake = Fake(vec![0; 0x8000]);
        f.table(0x170, 0x2000, &["Other", "Sequence_IsChildhood"]);
        f.put(0x2000 + 0x18, &(MAIN + BOOL_VT).to_le_bytes());
        f.put(0x2000 + 0x18 + 0x16, &[1]);
        f.table(0x770, 0x3000, &["Sequence_CurrentBanc"]);
        f.put(0x3000 + 0x68, &(BASE + 0x6000).to_le_bytes());
        f.put(0x6000, b"HyruleField_Child\0");
        f.table(0x2f0, 0x7000, &["Other", "Player_Rot_For_Map"]);
        f.put(0x7000 + 0x28, &(MAIN + FLOAT_VT).to_le_bytes());
        f.put(0x7000 + 0x28 + 0x1c, &1.25f32.to_le_bytes());
        f.table(0x530, 0x4000, &["Other", "Player_Pos_For_Map"]);
        for (i, v) in [1.5f32, -2.0, 300.0].iter().enumerate() {
            f.put(0x4000 + 0x40 + 0x24 + 4 * i, &v.to_le_bytes());
        }
        f
    }

    #[test]
    fn map_age_and_place_are_read() {
        let f: Fake = game();
        let p: Place = place(&f).unwrap();
        assert_eq!(p, Place { map: "HyruleField_Child".into(), child: Some(true), pos: Some([1.5, -2.0, 300.0]), yaw: Some(1.25) });
    }

    #[test]
    fn a_facing_that_is_no_number_is_none() {
        let mut f: Fake = game();
        f.put(0x7000 + 0x28 + 0x1c, &f32::INFINITY.to_le_bytes());
        assert_eq!(place(&f).unwrap().yaw, None);
    }

    #[test]
    fn an_entry_of_another_kind_is_not_read() {
        for kind in [0, MAIN + FLOAT_VT] {
            let mut f: Fake = game();
            f.put(0x2000 + 0x18, &kind.to_le_bytes());
            assert_eq!(place(&f).unwrap().child, None);
        }
        for kind in [0, MAIN + BOOL_VT] {
            let mut f: Fake = game();
            f.put(0x7000 + 0x28, &kind.to_le_bytes());
            assert_eq!(place(&f).unwrap().yaw, None);
        }
    }

    #[test]
    fn a_table_below_the_game_s_memory_is_not_read() {
        let of = |ents: u64, table: u64| {
            let rd = move |at: u64, n: usize| {
                let mut b: Vec<u8> = vec![0; n];
                if at == 0 {
                    b[0x08..0x0c].copy_from_slice(&1u32.to_le_bytes());
                    b[0x10..0x18].copy_from_slice(&ents.to_le_bytes());
                    b[0x18..0x20].copy_from_slice(&table.to_le_bytes());
                    b[0x24..0x28].copy_from_slice(&1u32.to_le_bytes());
                } else {
                    b[0] = 5;
                }
                Some(b)
            };
            entry(&rd, 0, 1, 5)
        };
        assert_eq!(of(MIN_PTR, MIN_PTR), Some(MIN_PTR));
        assert_eq!(of(MIN_PTR - 1, MIN_PTR), None);
        assert_eq!(of(MIN_PTR, MIN_PTR - 1), None);
    }

    #[test]
    fn a_text_below_the_game_s_memory_is_not_read() {
        let f: Fake = game();
        let of = |at: u64| {
            let rd = move |a: u64, n: usize| match a {
                a if a == BASE + 0x3000 + 0x68 => Some(at.to_le_bytes().to_vec()),
                a if a < BASE => Some(vec![b'A'; n - 1].into_iter().chain([0]).collect()),
                a => f.read(a, n),
            };
            text(&rd, BASE, "Sequence_CurrentBanc")
        };
        assert_eq!(of(MIN_PTR - 1), None);
    }

    #[test]
    fn an_entry_at_the_end_of_memory_is_none() {
        for (table, stride) in [(0x170, 0x18), (0x2f0, 0x28), (0x530, 0x40)] {
            let mut f: Fake = game();
            f.put(table + 0x10, &(u64::MAX - 0x10 - stride).to_le_bytes());
            let p: Place = place(&f).unwrap();
            assert_eq!([p.child.is_none(), p.yaw.is_none(), p.pos.is_none()], [table == 0x170, table == 0x2f0, table == 0x530]);
        }
        let mut f: Fake = game();
        f.put(0x770 + 0x10, &(u64::MAX - 0x10).to_le_bytes());
        assert_eq!(place(&f), None);
    }

    #[test]
    fn a_place_outside_the_vector_table_is_none() {
        let mut f: Fake = game();
        f.put(0x530, &[0; 0x28]);
        f.table(0x2f0, 0x7000, &["Player_Rot_For_Map", "Player_Pos_For_Map"]);
        assert_eq!(place(&f).unwrap().pos, None);
    }

    #[test]
    fn a_place_that_is_no_number_is_none() {
        let mut f: Fake = game();
        f.put(0x4000 + 0x40 + 0x24, &f32::NAN.to_le_bytes());
        assert_eq!(place(&f).unwrap().pos, None);
    }

    #[test]
    fn a_table_with_no_end_is_left_after_so_many_looks() {
        let reads: std::cell::Cell<u32> = std::cell::Cell::new(0);
        let rd = |at: u64, n: usize| {
            let mut b: Vec<u8> = vec![0; n];
            if at == 0 {
                b[0x08..0x0c].copy_from_slice(&1u32.to_le_bytes());
                b[0x10..0x18].copy_from_slice(&MIN_PTR.to_le_bytes());
                b[0x18..0x20].copy_from_slice(&MIN_PTR.to_le_bytes());
                b[0x24..0x28].copy_from_slice(&MAX_CAP.to_le_bytes());
            } else {
                reads.set(reads.get() + 1);
                b[0] = 9;
            }
            Some(b)
        };
        assert_eq!(entry(&rd, 0, 1, 5), None);
        assert_eq!(reads.get(), MAX_PROBES);
    }

    #[test]
    fn no_map_name_is_no_place() {
        let mut f: Fake = game();
        f.put(0x6000, b"Not a name!\0");
        assert_eq!(place(&f), None);
        assert_eq!(read(&|_, _| None, MAIN, BASE), None);
    }
}
