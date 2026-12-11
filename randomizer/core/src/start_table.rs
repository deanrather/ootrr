//! The arrival table, Banc/BancBasedResource/StartPos.byml.zs (and its AoC1 twin): map name ->
//! start name -> Rot and Trans. A banc change places Link from this table, by the map it loads and
//! the entrance's NextStartPosName, not from the StartPos actors in the map's Dynamic file (which
//! carry the same values in the dump). Moving an arrival means moving its row here.

use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::staging::Out;
use std::path::Path as P;

pub const FILE: &str = crate::entr::blue_warp::STARTS[0];

/// One arrival to move: map, start name, new position. The row's Rot is kept.
pub type Row<'a> = (&'a str, &'a str, [f32; 3]);

pub fn trans(y: &Byml, map: &str, name: &str) -> Option<[f32; 3]> {
    let t: &[Node] = y.root.get(map)?.get(name)?.get("Trans")?.as_arr()?;
    let f = |n: &Node| match n {
        Node::F32(x) => Some(*x),
        _ => None,
    };
    Some([f(t.first()?)?, f(t.get(1)?)?, f(t.get(2)?)?])
}

pub fn move_rows(raw: &[u8], rows: &[Row]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for (map, name, at) in rows {
        let row: &mut Node = y
            .root
            .get_mut(map)
            .and_then(|m| m.get_mut(name))
            .filter(|r| r.get("Trans").is_some())
            .ok_or_else(|| Error::Msg(format!("start table: {map} has no start point {name}, the game files differ")))?;
        row.set("Trans", Node::Arr(at.iter().map(|v| Node::F32(*v)).collect()));
    }
    let out: Vec<u8> = y.write()?;
    if Byml::parse(&out)?.root != y.root {
        return Err(Error::Format("start table: the edited table does not read back"));
    }
    Ok(out)
}

/// Moves the rows in the base table and, where the game has it, the AoC1 table.
pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P, rows: &[Row]) -> Res<()> {
    for (n, file) in crate::entr::blue_warp::STARTS.into_iter().enumerate() {
        if n > 0 && !rf.has(file)? {
            continue;
        }
        crate::staging::edit_staged(rf, more, work, file, true, |raw| move_rows(raw, rows))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(x: f32) -> Node {
        let v = |a: [f32; 3]| Node::Arr(a.iter().map(|v| Node::F32(*v)).collect());
        Node::Map(vec![("Rot".to_string(), v([0.0, 1.0, 0.0])), ("Trans".to_string(), v([x, 2.0, 3.0]))])
    }

    #[test]
    fn moves_only_the_named_rows_and_keeps_rot() {
        let y: Byml = Byml { root: Node::Map(vec![("Map".to_string(), Node::Map(vec![("A".to_string(), row(1.0)), ("B".to_string(), row(5.0))]))]), version: 7, big: false };
        let out: Vec<u8> = move_rows(&y.write().unwrap(), &[("Map", "A", [9.0, 8.0, 7.0])]).unwrap();
        let z: Byml = Byml::parse(&out).unwrap();
        assert_eq!(trans(&z, "Map", "A"), Some([9.0, 8.0, 7.0]));
        assert_eq!(trans(&z, "Map", "B"), Some([5.0, 2.0, 3.0]));
        assert_eq!(z.root.get("Map").unwrap().get("A").unwrap().get("Rot"), row(1.0).get("Rot"));
        assert!(move_rows(&y.write().unwrap(), &[("Map", "C", [0.0; 3])]).is_err());
        assert!(move_rows(&y.write().unwrap(), &[("Nowhere", "A", [0.0; 3])]).is_err());
    }
}
