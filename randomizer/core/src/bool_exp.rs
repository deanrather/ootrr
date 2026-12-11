use std::collections::BTreeSet as BS;

use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flags::hash_name;

pub const TEMPLATE: &str = "SageOfForest_IsCompleted_Exp";
pub const OP_BOOL: u64 = 0;
pub const OP_AND: u64 = 3;
pub const OP_OR: u64 = 4;
pub const OP_NOT: u64 = 5;

pub fn tok(op: u64, a: Option<u64>) -> Node {
    Node::Arr(std::iter::once(Node::U64(op)).chain(a.map(Node::U64)).collect())
}

pub fn row_hash(r: &Node) -> Option<u64> {
    match r.get("Hash")? {
        Node::U32(x) => Some(u64::from(*x)),
        Node::U64(x) => Some(*x),
        Node::I32(x) => Some(u64::from(*x as u32)),
        _ => None,
    }
}

pub fn add(y: &mut Byml, rows: &[(String, Vec<Node>)], who: &str) -> Res<usize> {
    let exps: &mut Vec<Node> = y.root.get_mut("Data").and_then(|d| d.get_mut("BoolExp")).and_then(Node::as_arr_mut).ok_or_else(|| E::Msg(format!("{who}: the game data list has no BoolExp table")))?;
    let k: u64 = u64::from(hash_name(TEMPLATE));
    let base: Node = exps.iter().find(|r| row_hash(r) == Some(k)).cloned().ok_or_else(|| E::Msg(format!("{who}: no template formula")))?;
    let mut seen: BS<u64> = exps.iter().filter_map(row_hash).collect();
    for (name, terms) in rows {
        let h: u32 = hash_name(name);
        if !seen.insert(u64::from(h)) {
            return Err(E::Msg(format!("{who}: {name} clashes with a game formula")));
        }
        let mut r: Node = base.clone();
        r.set("Hash", Node::U32(h));
        r.set("Values", Node::Arr(terms.clone()));
        exps.push(r);
    }
    Ok(rows.len())
}
