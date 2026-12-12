pub mod feint;

use std::collections::{BTreeMap as Map, BTreeSet as Set};

use crate::byml::{Byml, Node};
use crate::difficulty::hook;
use crate::error::{Error, Res};
use crate::pickup_pack::rows;
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const SETTING: &str = "enemy_enhancements";
pub const NUM: u16 = 166;
pub const LABEL: &str = "enemy enhancements";
pub const TITLE: &str = "Enemy enhancements";
pub const TIP: &str = "Some enemies hesitate mid-swing before striking, and may guard or step back if you swing first. Experimental.";
pub const ENEMY_PREFIX: &str = "Enemy_";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opts {
    pub enabled: bool,
}

impl Opts {
    pub fn any(&self) -> bool {
        self.enabled
    }

    pub fn note(&self) -> Option<String> {
        self.enabled.then(|| "Enemy enhancements: Stalfos, Lizalfos, Dinolfos, Iron Knuckles, Deku Babas, Wolfos, Club Moblins and Stalchildren sometimes hesitate mid-swing before striking, and Stalfos, Wolfos and Dinolfos may guard or step back if you swing first. Experimental.".to_string())
    }
}

pub fn module_of(graph: &str) -> &str {
    graph.strip_prefix("AI/").and_then(|g| g.strip_suffix(".ainb")).unwrap_or(graph)
}

pub fn callers(es: &[Entry], graphs: &[&str]) -> Set<String> {
    es.iter().filter(|e| e.name.ends_with(".ainb") && !graphs.contains(&e.name.as_str()) && graphs.iter().any(|g| hook::has(&e.data, module_of(g)))).map(|e| e.name.clone()).collect()
}

pub fn runs(es: &[Entry], graphs: &[&str], shared: &Set<String>) -> bool {
    es.iter().any(|e| graphs.contains(&e.name.as_str())) || !callers(es, graphs).is_empty() || !hook::shared_of(es, shared).is_empty()
}

fn repack(path: &str, z: &[u8], old: usize, es: &[Entry]) -> Res<Out> {
    let out: Vec<u8> = sarc::write(es)?;
    Ok(Out { path: path.to_string(), old, new: out.len(), z: zs::compress_raw(&out, zs::dict_of(z))? })
}

fn heap_of(row: &Node) -> Option<i32> {
    match row.get(rows::HEAP)? {
        Node::I32(v) => Some(*v),
        Node::U32(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

pub fn grow_heaps(raw: &[u8], extras: &Map<String, i32>, label: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let list: &mut Vec<Node> = y.root.as_arr_mut().ok_or_else(|| Error::Msg(format!("{label}: the actor table is not a row list")))?;
    let mut want: Vec<(String, i32)> = Vec::new();
    for row in list.iter_mut() {
        let Some(name) = rows::id(row).map(str::to_string) else {
            continue;
        };
        let Some(&extra) = extras.get(&name).filter(|v| **v > 0) else {
            continue;
        };
        let Some(old) = heap_of(row).filter(|v| *v > 0) else {
            continue;
        };
        let new: i32 = old.checked_add(extra).ok_or_else(|| Error::Msg(format!("{label}: the heap size does not fit")))?;
        let v: Node = match row.get(rows::HEAP) {
            Some(Node::U32(_)) => Node::U32(new as u32),
            _ => Node::I32(new),
        };
        row.set(rows::HEAP, v);
        want.push((name, new));
    }
    let out: Vec<u8> = y.write()?;
    let back: Byml = Byml::parse(&out)?;
    if want.iter().any(|(name, new)| rows::find(&back, name).and_then(heap_of) != Some(*new)) {
        return Err(Error::Msg(format!("{label}: the actor table does not read back")));
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, have: Have, dir: &str, opts: Opts) -> Res<(Set<String>, Vec<Out>)> {
    if !opts.any() {
        return Ok((Set::new(), Vec::new()));
    }
    let fg: Vec<&str> = feint::graphs();
    let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, hook::GLOBAL)?;
    let f_shared: Set<String> = if opts.enabled { callers(&es, &fg) } else { Set::new() };
    let mut f_hit: Set<&'static str> = Set::new();
    let mut outs: Vec<Out> = Vec::new();
    let mut g_changed: bool = false;
    if opts.enabled {
        g_changed |= feint::patch_pack(&mut es, feint::chance(), feint::react_chance(), feint::Hold::Sway, &mut f_hit)?;
    }
    if g_changed {
        outs.push(repack(hook::GLOBAL, &z, old, &es)?);
    }
    let mut heap: Map<String, i32> = Map::new();
    for f in rf.list(dir)? {
        let Some(name) = hook::actor_of(&f).filter(|n| n.starts_with(ENEMY_PREFIX)).map(str::to_string) else {
            continue;
        };
        let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, &f)?;
        let mut changed: bool = false;
        if opts.enabled && runs(&es, &fg, &f_shared) {
            *heap.entry(name).or_insert(0) += feint::HEAP_EXTRA;
            changed |= feint::patch_pack(&mut es, feint::chance(), feint::react_chance(), feint::Hold::Sway, &mut f_hit)?;
        }
        if changed {
            outs.push(repack(&f, &z, old, &es)?);
        }
    }
    if opts.enabled {
        feint::verify(&f_hit)?;
    }
    if heap.is_empty() {
        return Err(Error::Msg(format!("{LABEL}: no actor runs an enhanced module")));
    }
    outs.push(edit_zs(rf, have, hook::ACTOR_INFO, |raw| grow_heaps(raw, &heap, LABEL))?);
    let who: Set<String> = heap.into_keys().collect();
    Ok((who, outs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opts_defaults_off_and_emits_plain_note_when_enabled() {
        let off: Opts = Opts::default();
        assert!(!off.any());
        assert!(off.note().is_none());
        let on: Opts = Opts { enabled: true };
        assert!(on.any());
        let n: String = on.note().unwrap();
        assert!(n.starts_with("Enemy enhancements:"));
        assert!(n.ends_with("Experimental."));
        assert!(!n.contains(';') && !n.contains('\u{2014}'));
    }

    #[test]
    fn grow_heaps_adds_per_actor_amounts() {
        let row = |n: &str, h: Node| -> Node { Node::Map(vec![(rows::HEAP.to_string(), h), (rows::ROW_ID.to_string(), Node::Str(n.to_string()))]) };
        let y: Byml = Byml { root: Node::Arr(vec![row("Enemy_A", Node::I32(1000)), row("Enemy_B", Node::U32(2000)), row("Enemy_C", Node::I32(500))]), version: 7, big: false };
        let mut extras: Map<String, i32> = Map::new();
        extras.insert("Enemy_A".to_string(), 0x10000);
        extras.insert("Enemy_B".to_string(), 0x20000);
        let back: Byml = Byml::parse(&grow_heaps(&y.write().unwrap(), &extras, LABEL).unwrap()).unwrap();
        assert_eq!(rows::find(&back, "Enemy_A").and_then(heap_of), Some(1000 + 0x10000));
        assert_eq!(rows::find(&back, "Enemy_B").and_then(heap_of), Some(2000 + 0x20000));
        assert_eq!(rows::find(&back, "Enemy_C").and_then(heap_of), Some(500));
    }
}
