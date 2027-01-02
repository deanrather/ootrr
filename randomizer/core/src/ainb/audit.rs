use super::tab::{INSZ, OUTSZ, PSZ};
use super::Ainb;

fn gaps(v: &mut Vec<String>, tag: &str, k: usize, want: &[(usize, usize)], total: usize) {
    let mut at: usize = 0;
    for (i, (b, n)) in want.iter().enumerate() {
        if *b != at {
            v.push(format!("{tag} {k} element {i} starts at {b}, expected {at}"));
            return;
        }
        at += n;
    }
    if at != total {
        v.push(format!("{tag} {k} covers {at} of {total} entries"));
    }
}

const DEBUG_TYPE: u16 = 10;
const DEBUG_NAMES: [&str; 4] = ["Debug", "ProgrammerError", "DevelopMonitor", "_LocalModule_fd9440c9851e.module"];

fn debug_only(a: &Ainb, i: usize) -> bool {
    a.el_type(i) == DEBUG_TYPE || (a.el_type(i) == 0 && DEBUG_NAMES.iter().any(|n| a.el_name(i).contains(n)))
}

fn reached(a: &Ainb) -> Vec<bool> {
    let mut seen: Vec<bool> = vec![false; a.els.len()];
    let mut todo: Vec<usize> = a.cmds.chunks_exact(0x18).flat_map(|c| [u16::from_le_bytes([c[0x14], c[0x15]]) as usize, u16::from_le_bytes([c[0x16], c[0x17]]) as usize]).collect();
    while let Some(i) = todo.pop() {
        if i >= seen.len() || seen[i] {
            continue;
        }
        seen[i] = true;
        todo.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
        for k in 0..6 {
            todo.extend(a.input_ids(i, k).into_iter().filter_map(|g| usize::try_from(a.input(k, g)?.src).ok()));
        }
    }
    seen
}

pub fn audit(a: &Ainb) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for k in 0..6 {
        let mut pr: Vec<(usize, usize)> = a.params.iter().map(|p| (p.pe[k][0] as usize, p.pe[k][1] as usize)).collect();
        for att in &a.atts {
            let o: usize = 4 + 8 * k;
            let b: usize = u32::from_le_bytes([att.blk[o], att.blk[o + 1], att.blk[o + 2], att.blk[o + 3]]) as usize;
            let n: usize = u32::from_le_bytes([att.blk[o + 4], att.blk[o + 5], att.blk[o + 6], att.blk[o + 7]]) as usize;
            pr.push((b, n));
        }
        gaps(&mut v, "property array", k, &pr, a.props[k].len() / PSZ[k]);
        let ir: Vec<(usize, usize)> = a.params.iter().map(|p| (p.ioe[k][0] as usize, p.ioe[k][1] as usize)).collect();
        gaps(&mut v, "input array", k, &ir, a.ins[k].len() / INSZ[k]);
        let or: Vec<(usize, usize)> = a.params.iter().map(|p| (p.ioe[k][2] as usize, p.ioe[k][3] as usize)).collect();
        gaps(&mut v, "output array", k, &or, a.outs[k].len() / OUTSZ[k]);
    }
    for (i, p) in a.params.iter().enumerate() {
        let mut at: usize = 0;
        for g in &p.pl {
            if g[1] as usize != at {
                v.push(format!("element {i} plug groups are not contiguous"));
                break;
            }
            at += g[0] as usize;
        }
        for k in 0..6 {
            for g in a.input_ids(i, k) {
                if let Some(x) = a.input(k, g) {
                    if a.pool.get(x.name).is_none() {
                        v.push(format!("element {i} input {g} has a bad name offset"));
                    }
                }
            }
        }
    }
    if let Some(limit) = a.repl_limit() {
        for (i, hit) in reached(a).into_iter().enumerate() {
            if hit && i >= limit && !debug_only(a, i) {
                v.push(format!("element {i} is reached but the element limit is {limit}"));
            }
        }
    }
    v
}
