use super::tab::{INSZ, OUTSZ};
use super::{Ainb, Input};
use crate::error::{Error, Res};
use crate::murmur::murmur3_32;

pub const READ: u32 = 0x8000_0000;
pub const MULTI: i16 = -100;
pub const MULTI_SZ: usize = 8;

impl Ainb {
    pub fn set_class(&mut self, i: usize, ty: &str) -> Res<()> {
        if i >= self.els.len() || self.el_type(i) != 0 {
            return Err(Error::Format("ainb: no such user node"));
        }
        let o: u32 = self.pool.add(ty);
        self.els[i][8..12].copy_from_slice(&o.to_le_bytes());
        self.els[i][12..16].copy_from_slice(&murmur3_32(ty.as_bytes(), 0).to_le_bytes());
        Ok(())
    }

    pub fn out_names(&self, i: usize, k: usize) -> Vec<(String, bool)> {
        let (b, n): (usize, usize) = (self.params[i].ioe[k][2] as usize, self.params[i].ioe[k][3] as usize);
        (b..b + n)
            .filter_map(|g| self.outs[k].get(g * OUTSZ[k]..g * OUTSZ[k] + 4))
            .map(|e| u32::from_le_bytes([e[0], e[1], e[2], e[3]]))
            .map(|w| (self.s(w & 0x3fff_ffff).to_string(), w & READ != 0))
            .collect()
    }

    pub fn in_names(&self, i: usize, k: usize) -> Vec<String> {
        self.input_ids(i, k).into_iter().filter_map(|g| self.input(k, g)).map(|x| self.s(x.name).to_string()).collect()
    }

    pub fn refs_to(&self, i: usize, k: usize) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for g in 0..self.ins[k].len() / INSZ[k] {
            let Some(x) = self.input(k, g) else {
                continue;
            };
            if x.src >= 0 && x.src as usize == i {
                out.push(x.plug as usize);
            }
            if x.src <= MULTI {
                let at: usize = (MULTI - x.src) as usize;
                for m in at..at + x.plug.max(0) as usize {
                    if let Some(e) = self.multi.get(m * MULTI_SZ..m * MULTI_SZ + 4) {
                        let (n, p): (i16, i16) = (i16::from_le_bytes([e[0], e[1]]), i16::from_le_bytes([e[2], e[3]]));
                        if n >= 0 && n as usize == i {
                            out.push(p as usize);
                        }
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    pub fn drop_input(&mut self, i: usize, k: usize, name: &str) -> Res<()> {
        if self.exb.is_some() {
            return Err(Error::Format("ainb: cannot drop an input from a graph with expressions"));
        }
        let g: usize = self.find_in(i, k, name).ok_or(Error::Format("ainb: the element has no such input"))?;
        let x: Input = self.input(k, g).ok_or(Error::Format("ainb: input out of range"))?;
        if x.src != -1 {
            return Err(Error::Format("ainb: cannot drop a linked input"));
        }
        self.ins[k].drain(g * INSZ[k]..(g + 1) * INSZ[k]);
        self.params[i].ioe[k][1] -= 1;
        for j in i + 1..self.params.len() {
            self.params[j].ioe[k][0] -= 1;
        }
        Ok(())
    }

    pub fn drop_output(&mut self, i: usize, k: usize, name: &str) -> Res<()> {
        if self.exb.is_some() {
            return Err(Error::Format("ainb: cannot drop an output from a graph with expressions"));
        }
        let pos: usize = self.out_names(i, k).iter().position(|o| o.0 == name).ok_or(Error::Format("ainb: the element has no such output"))?;
        if self.out_names(i, k)[pos].1 || self.refs_to(i, k).iter().any(|&p| p >= pos) {
            return Err(Error::Format("ainb: cannot drop an output that is read or that a read output follows"));
        }
        let g: usize = self.params[i].ioe[k][2] as usize + pos;
        self.outs[k].drain(g * OUTSZ[k]..(g + 1) * OUTSZ[k]);
        self.params[i].ioe[k][3] -= 1;
        for j in i + 1..self.params.len() {
            self.params[j].ioe[k][2] -= 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::node::{new_node, In, BOOL};

    fn graph() -> Ainb {
        crate::ainb::tests::synth()
    }

    #[test]
    fn a_dropped_input_or_output_leaves_the_arrays_contiguous_and_the_rest_unchanged() {
        let mut a: Ainb = graph();
        let t: Vec<u8> = 1u32.to_le_bytes().to_vec();
        let f: Vec<u8> = 0u32.to_le_bytes().to_vec();
        let x: usize = new_node(&mut a, "Probe", "x", &[In { k: BOOL, name: "A", flags: 0x180_0000, val: t.clone() }, In { k: BOOL, name: "B", flags: 0x180_0000, val: f.clone() }]).unwrap();
        let y: usize = new_node(&mut a, "Probe", "y", &[In { k: BOOL, name: "C", flags: 0x180_0000, val: t }]).unwrap();
        let before: Vec<String> = a.in_names(y, BOOL);
        a.drop_input(x, BOOL, "A").unwrap();
        assert_eq!(a.in_names(x, BOOL), vec!["B".to_string()]);
        assert_eq!(a.in_names(y, BOOL), before);
        assert!(crate::ainb::audit(&a).is_empty(), "{:?}", crate::ainb::audit(&a));
        assert!(a.drop_input(x, BOOL, "A").is_err());
        a.set_class(x, "Other").unwrap();
        assert_eq!(a.el_name(x), "Other");
        assert_eq!(a.el_hash(x), murmur3_32(b"Other", 0));
        let out: Vec<u8> = a.write().unwrap();
        assert_eq!(Ainb::parse(&out).unwrap().write().unwrap(), out);
    }
}
