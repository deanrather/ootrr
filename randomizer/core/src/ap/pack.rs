use crate::json::Json;

pub const TAG: &str = "ootrr-world-1:";

const WINDOW: usize = 1 << 15;
const HASH: usize = 1 << 15;
const MIN: usize = 3;
const MAX: usize = 258;
const CHAIN: usize = 64;
const NONE: usize = usize::MAX;

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= u64::from(v) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    fn code(&mut self, c: u32, n: u32) {
        let mut r: u32 = 0;
        for i in 0..n {
            r |= ((c >> i) & 1) << (n - 1 - i);
        }
        self.put(r, n);
    }

    fn done(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

fn symbol(b: &mut Bits, s: u32) {
    match s {
        0..=143 => b.code(0x30 + s, 8),
        144..=255 => b.code(0x190 + s - 144, 9),
        256..=279 => b.code(s - 256, 7),
        _ => b.code(0xc0 + s - 280, 8),
    }
}

fn pair(b: &mut Bits, len: usize, dist: usize) {
    let i: usize = LEN_BASE.iter().rposition(|x| usize::from(*x) <= len).unwrap_or(0);
    symbol(b, 257 + i as u32);
    b.put((len - usize::from(LEN_BASE[i])) as u32, u32::from(LEN_EXTRA[i]));
    let j: usize = DIST_BASE.iter().rposition(|x| usize::from(*x) <= dist).unwrap_or(0);
    b.code(j as u32, 5);
    b.put((dist - usize::from(DIST_BASE[j])) as u32, u32::from(DIST_EXTRA[j]));
}

fn hash(d: &[u8], i: usize) -> usize {
    (usize::from(d[i]) << 10 ^ usize::from(d[i + 1]) << 5 ^ usize::from(d[i + 2])) & (HASH - 1)
}

fn insert(d: &[u8], head: &mut [usize], prev: &mut [usize], p: usize) {
    if p + MIN <= d.len() {
        let h: usize = hash(d, p);
        prev[p % WINDOW] = head[h];
        head[h] = p;
    }
}

fn adler(d: &[u8]) -> u32 {
    let (mut a, mut b): (u32, u32) = (1, 0);
    for chunk in d.chunks(5552) {
        for x in chunk {
            a += u32::from(*x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

pub fn zlib(d: &[u8]) -> Vec<u8> {
    let mut b: Bits = Bits { out: vec![0x78, 0x01], acc: 0, n: 0 };
    b.put(1, 1);
    b.put(1, 2);
    let mut head: Vec<usize> = vec![NONE; HASH];
    let mut prev: Vec<usize> = vec![NONE; WINDOW];
    let mut i: usize = 0;
    while i < d.len() {
        let (mut best, mut at): (usize, usize) = (0, 0);
        if i + MIN <= d.len() {
            let most: usize = MAX.min(d.len() - i);
            let mut c: usize = head[hash(d, i)];
            let mut k: usize = 0;
            while c != NONE && i - c <= WINDOW && k < CHAIN {
                let n: usize = d[c..].iter().zip(&d[i..i + most]).take_while(|(x, y)| x == y).count();
                if n > best {
                    best = n;
                    at = c;
                    if n == most {
                        break;
                    }
                }
                let next: usize = prev[c % WINDOW];
                if next == NONE || next >= c {
                    break;
                }
                c = next;
                k += 1;
            }
        }
        if best >= MIN {
            pair(&mut b, best, i - at);
            for p in i..i + best {
                insert(d, &mut head, &mut prev, p);
            }
            i += best;
        } else {
            symbol(&mut b, u32::from(d[i]));
            insert(d, &mut head, &mut prev, i);
            i += 1;
        }
    }
    symbol(&mut b, 256);
    let mut out: Vec<u8> = b.done();
    out.extend(adler(d).to_be_bytes());
    out
}

pub fn base64(d: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out: String = String::with_capacity(d.len().div_ceil(3) * 4);
    for c in d.chunks(3) {
        let v: u32 = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            out.push(if k <= c.len() { A[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

pub fn world_text(bundle: &Json) -> String {
    format!("{TAG}{}", base64(&zlib(bundle.to_string().as_bytes())))
}
