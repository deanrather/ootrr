use super::retype::{MULTI, MULTI_SZ};
use super::tab::OUTSZ;
use super::Ainb;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reader {
    pub node: usize,
    pub k: usize,
    pub plug: usize,
    pub out: String,
}

impl Ainb {
    pub fn link_sources(&self, src: i16, plug: i16) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        if src >= 0 {
            out.push((src as usize, plug.max(0) as usize));
        }
        if src <= MULTI {
            let at: usize = (MULTI - src) as usize;
            for m in at..at + plug.max(0) as usize {
                if let Some(e) = self.multi.get(m * MULTI_SZ..m * MULTI_SZ + 4) {
                    let (n, p): (i16, i16) = (i16::from_le_bytes([e[0], e[1]]), i16::from_le_bytes([e[2], e[3]]));
                    if n >= 0 && p >= 0 {
                        out.push((n as usize, p as usize));
                    }
                }
            }
        }
        out
    }

    pub fn readers(&self, i: usize) -> Vec<Reader> {
        let mut out: Vec<Reader> = Vec::new();
        for k in 0..6 {
            let names: Vec<(String, bool)> = self.out_names(i, k);
            if names.is_empty() || self.outs[k].len() < OUTSZ[k] {
                continue;
            }
            for j in 0..self.els.len() {
                for g in self.input_ids(j, k) {
                    let Some(x) = self.input(k, g) else {
                        continue;
                    };
                    for (n, p) in self.link_sources(x.src, x.plug) {
                        if n == i && let Some(o) = names.get(p) {
                            out.push(Reader { node: j, k, plug: p, out: o.0.clone() });
                        }
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

#[cfg(test)]
impl Ainb {
    pub fn dropped_links(&self, i: usize) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for k in 0..6 {
            let names: Vec<(String, bool)> = self.out_names(i, k);
            let short: bool = self.outs[k].len() < OUTSZ[k];
            for j in 0..self.els.len() {
                for g in self.input_ids(j, k) {
                    let Some(x) = self.input(k, g) else {
                        continue;
                    };
                    for (n, p) in self.link_sources(x.src, x.plug) {
                        if n == i && (short || names.get(p).is_none()) {
                            out.push((k, p));
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::node::{new_node, In, BOOL};
    use crate::ainb::retype::READ;

    fn outputs(a: &mut Ainb, i: usize, names: &[&str]) {
        for n in names {
            let o: u32 = a.pool.add(n) | READ;
            a.outs[BOOL].extend_from_slice(&o.to_le_bytes());
        }
        a.params[i].ioe[BOOL][3] = names.len() as u32;
    }

    fn read(a: &mut Ainb, j: usize, name: &str, src: i16, plug: i16) {
        let g: usize = a.find_in(j, BOOL, name).unwrap();
        let at: usize = g * crate::ainb::tab::INSZ[BOOL] + 4;
        a.ins[BOOL][at..at + 2].copy_from_slice(&src.to_le_bytes());
        a.ins[BOOL][at + 2..at + 4].copy_from_slice(&plug.to_le_bytes());
    }

    fn input(name: &'static str) -> In<'static> {
        In { k: BOOL, name, flags: 0x180_0000, val: 0u32.to_le_bytes().to_vec() }
    }

    #[test]
    fn a_reader_is_found_through_a_plain_link_and_through_the_multi_link_table() {
        let mut a: Ainb = crate::ainb::tests::synth();
        let x: usize = new_node(&mut a, "ActorLogicEnemyKeese", "x", &[]).unwrap();
        outputs(&mut a, x, &["Dead", "IsBattle", "IsDeadNotDelay"]);
        let y: usize = new_node(&mut a, "Probe", "y", &[input("A")]).unwrap();
        let z: usize = new_node(&mut a, "Probe", "z", &[input("BoolMulti")]).unwrap();
        let w: usize = new_node(&mut a, "Probe", "w", &[input("A")]).unwrap();
        assert!(a.readers(x).is_empty());
        read(&mut a, y, "A", x as i16, 0);
        let at: usize = a.multi.len() / MULTI_SZ;
        for (n, p) in [(w as i16, 0i16), (x as i16, 1i16), (x as i16, 2i16)] {
            a.multi.extend_from_slice(&n.to_le_bytes());
            a.multi.extend_from_slice(&p.to_le_bytes());
            a.multi.extend_from_slice(&0u32.to_le_bytes());
        }
        read(&mut a, z, "BoolMulti", -100 - at as i16, 3);
        let rs: Vec<Reader> = a.readers(x);
        let got: Vec<(usize, &str)> = rs.iter().map(|r| (r.node, r.out.as_str())).collect();
        let want: Vec<(usize, &str)> = vec![(y, "Dead"), (z, "IsBattle"), (z, "IsDeadNotDelay")];
        assert_eq!(got, want);
        for k in 0..6 {
            let plugs: std::collections::BTreeSet<usize> = rs.iter().filter(|r| r.k == k).map(|r| r.plug).collect();
            assert_eq!(plugs.into_iter().collect::<Vec<usize>>(), a.refs_to(x, k));
        }
        assert!(a.readers(w).is_empty());
    }
}
