use std::collections::{BTreeMap as Map, BTreeSet as Set};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::difficulty::hook::{self, flag};
use crate::error::{Error, Res};
use crate::murmur::murmur3_32;
use crate::pickup_pack::rows;
use crate::sarc::Entry;

pub const SETTING: &str = "enemy_enhancements";
pub const NUM: u16 = 166;
pub const LABEL: &str = "enhanced enemies";
pub const TITLE: &str = "Enhanced Enemies";
pub const TIP: &str = "Enemies mix up their attacks, react to your tactics and can hurt each other. Their size, health and damage stay the same.";
pub const ENEMY_PREFIX: &str = "Enemy_";
pub const FIGHT_PLAYER_COUNT_FLAG: &str = "Squadala_FightPlayerCount";
pub const FIGHT_PLAYER_COUNT_DEFAULT: i32 = 1;
pub const GET_INT: &str = "QueryGetNonStructGameDataInt";
pub const RAND_S32: &str = "QueryMathRandomS32Once";
pub const LE_S32: &str = "QueryMathLessOrEqualS32";
pub const CAST_F32: &str = "QueryGenericCastS32ToF32";
pub const CHANCE_DRAW_NODES: usize = 3;
pub const CHANCE_GATE_NODES: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opts {
    pub enabled: bool,
}

impl Opts {
    pub fn any(&self) -> bool {
        self.enabled
    }

    pub fn note(&self) -> Option<String> {
        self.enabled.then(|| format!("{TITLE}: On"))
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

pub fn add_linked_int(a: &mut Ainb, s: &Spec) -> Res<usize> {
    let id: usize = a.add_node(s)?;
    let n: u8 = a.params[id].pl[0][0];
    for g in 0..5 {
        a.params[id].pl[g] = [0, 0];
    }
    a.params[id].pl[5] = [n, 0];
    for g in 6..10 {
        a.params[id].pl[g] = [0, n];
    }
    Ok(id)
}

pub fn get_int(a: &mut Ainb, seed: &str, name: &str) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(GET_INT, seed)
        .prop(1, "DispError", flag(true))
        .prop(1, "OutputOnlyOnEnter", flag(false))
        .constant(0, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
        .idle(1, "IsDirect", flag(false))
        .constant(3, "GameDataFullName", key)
        .out(0, "Value");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn cast_f32(a: &mut Ainb, seed: &str, input: usize) -> Res<usize> {
    let s: Spec = Spec::query(CAST_F32, seed).linked(0, "Input", input, 0).out(2, "Output");
    add_linked_int(a, &s)
}

pub fn chance_draw(a: &mut Ainb, seed: &str, name: &str) -> Res<usize> {
    let pct: usize = get_int(a, &format!("{seed} pct"), name)?;
    let r_seed: String = format!("{seed} rand");
    let mut rand: Spec = Spec::node(RAND_S32, &r_seed)
        .prop(0, "Max", 100i32.to_le_bytes().to_vec())
        .prop(0, "Min", 1i32.to_le_bytes().to_vec())
        .prop(1, "OutputOnlyOnEnter", flag(true))
        .out(0, "Output");
    rand.role = QUERY;
    let roll: usize = a.add_node(&rand)?;
    let l_seed: String = format!("{seed} le");
    let le: Spec = Spec::query(LE_S32, &l_seed).linked(0, "S32", roll, 0).linked(0, "S32Base", pct, 0).out(1, "Result");
    add_linked_int(a, &le)
}

pub fn chance_gate(a: &mut Ainb, seed: &str, name: &str, yes: usize, no: usize) -> Res<usize> {
    let cond: usize = chance_draw(a, seed, name)?;
    let g_seed: String = format!("{seed} gate");
    let mut s: Spec = hook::switch(&g_seed, cond, yes, no);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    a.add_node(&s)
}

pub fn ensure_int_flags(raw: &[u8], flags: &[(&str, i32)], label: &str) -> Res<Vec<u8>> {
    if flags.is_empty() {
        return Ok(raw.to_vec());
    }
    let mut y: Byml = Byml::parse(raw)?;
    let data: &mut Node = y.root.get_mut("Data").ok_or_else(|| Error::Msg(format!("{label}: GameDataList has no Data map")))?;
    let ints: &mut Vec<Node> = data.get_mut("Int").and_then(Node::as_arr_mut).ok_or_else(|| Error::Msg(format!("{label}: GameDataList has no Data.Int list")))?;
    let mut want: Vec<u32> = Vec::new();
    for &(name, val) in flags {
        let h: u32 = murmur3_32(name.as_bytes(), 0);
        if !ints.iter().any(|row| row.get("Hash") == Some(&Node::U32(h))) {
            ints.push(Node::Map(vec![
                ("DefaultValue".to_string(), Node::I32(val)),
                ("Hash".to_string(), Node::U32(h)),
                ("ResetTypeValue".to_string(), Node::I32(0)),
                ("SaveFileIndex".to_string(), Node::I32(-1)),
            ]));
        }
        want.push(h);
    }
    let out: Vec<u8> = y.write()?;
    let back: Byml = Byml::parse(&out)?;
    let check: &[Node] = back.root.get("Data").and_then(|d| d.get("Int")).and_then(Node::as_arr).ok_or_else(|| Error::Msg(format!("{label}: GameDataList does not read back")))?;
    for h in want {
        if !check.iter().any(|row| row.get("Hash") == Some(&Node::U32(h))) {
            return Err(Error::Msg(format!("{label}: GameDataList flag 0x{h:08x} does not read back")));
        }
    }
    Ok(out)
}

pub fn collect_gamedata_flags(changes: &[crate::fight::recipe::Change]) -> Vec<(String, i32)> {
    let mut seen: Map<String, i32> = Map::new();
    for ch in changes {
        if let crate::fight::recipe::Change::Behavior { card, values, .. } = ch
            && card == "gamedata_int_gte"
        {
            let name: String = values
                .iter()
                .rev()
                .find(|(k, _)| k == "flag")
                .and_then(|(_, v)| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| FIGHT_PLAYER_COUNT_FLAG.to_string());
            let default_val: i32 = values
                .iter()
                .rev()
                .find(|(k, _)| k == "default")
                .and_then(|(_, v)| v.as_i64())
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(if name == FIGHT_PLAYER_COUNT_FLAG { FIGHT_PLAYER_COUNT_DEFAULT } else { 0 });
            seen.entry(name).or_insert(default_val);
        }
    }
    seen.into_iter().collect()
}

pub fn add_int_flags(raw: &[u8], flags: &[(&str, i32)], label: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let data: &mut Node = y.root.get_mut("Data").ok_or_else(|| Error::Msg(format!("{label}: GameDataList has no Data map")))?;
    let ints: &mut Vec<Node> = data.get_mut("Int").and_then(Node::as_arr_mut).ok_or_else(|| Error::Msg(format!("{label}: GameDataList has no Data.Int list")))?;
    let mut want: Vec<(u32, i32)> = Vec::new();
    for &(name, val) in flags {
        let h: u32 = murmur3_32(name.as_bytes(), 0);
        if ints.iter().any(|row| row.get("Hash") == Some(&Node::U32(h))) {
            return Err(Error::Msg(format!("{label}: GameData flag {name} already exists")));
        }
        ints.push(Node::Map(vec![
            ("DefaultValue".to_string(), Node::I32(val)),
            ("Hash".to_string(), Node::U32(h)),
            ("ResetTypeValue".to_string(), Node::I32(0)),
            ("SaveFileIndex".to_string(), Node::I32(-1)),
        ]));
        want.push((h, val));
    }
    let out: Vec<u8> = y.write()?;
    let back: Byml = Byml::parse(&out)?;
    let check: &[Node] = back.root.get("Data").and_then(|d| d.get("Int")).and_then(Node::as_arr).ok_or_else(|| Error::Msg(format!("{label}: GameDataList does not read back")))?;
    for (h, val) in want {
        let ok: bool = check.iter().any(|row| {
            row.get("Hash") == Some(&Node::U32(h))
                && row.get("DefaultValue") == Some(&Node::I32(val))
                && row.get("ResetTypeValue") == Some(&Node::I32(0))
                && row.get("SaveFileIndex") == Some(&Node::I32(-1))
        });
        if !ok {
            return Err(Error::Msg(format!("{label}: GameDataList flag 0x{h:08x} does not read back")));
        }
    }
    Ok(out)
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
        assert_eq!(n, "Enhanced Enemies: On");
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

    #[test]
    fn add_int_flags_appends_session_only_rows_and_refuses_duplicates() {
        let existing: Node = Node::Map(vec![
            ("DefaultValue".to_string(), Node::I32(1)),
            ("Hash".to_string(), Node::U32(0x11223344)),
            ("ResetTypeValue".to_string(), Node::I32(0)),
            ("SaveFileIndex".to_string(), Node::I32(0)),
        ]);
        let y: Byml = Byml { root: Node::Map(vec![("Data".to_string(), Node::Map(vec![("Int".to_string(), Node::Arr(vec![existing]))]))]), version: 2, big: true };
        let raw: Vec<u8> = y.write().unwrap();
        let flags: [(&str, i32); 2] = [("Test_FlagA", 10), ("Test_FlagB", 20)];
        let out: Vec<u8> = add_int_flags(&raw, &flags, LABEL).unwrap();
        let back: Byml = Byml::parse(&out).unwrap();
        let ints: &[Node] = back.root.get("Data").unwrap().get("Int").unwrap().as_arr().unwrap();
        assert_eq!(ints.len(), 3);
        for (i, &(name, v)) in flags.iter().enumerate() {
            let row: &Node = &ints[1 + i];
            assert_eq!(row.get("Hash"), Some(&Node::U32(murmur3_32(name.as_bytes(), 0))));
            assert_eq!(row.get("DefaultValue"), Some(&Node::I32(v)));
            assert_eq!(row.get("ResetTypeValue"), Some(&Node::I32(0)));
            assert_eq!(row.get("SaveFileIndex"), Some(&Node::I32(-1)));
        }
        assert!(add_int_flags(&out, &flags, LABEL).is_err());
    }

    #[test]
    fn chance_gate_and_cast_audit_clean_and_round_trip() {
        let mut a: Ainb = crate::ainb::tests::synth();
        let g: usize = chance_gate(&mut a, "t gate", FIGHT_PLAYER_COUNT_FLAG, 1, 1).unwrap();
        let v: usize = get_int(&mut a, "t base", FIGHT_PLAYER_COUNT_FLAG).unwrap();
        let c: usize = cast_f32(&mut a, "t cast", v).unwrap();
        assert!(crate::ainb::audit(&a).is_empty(), "{:?}", crate::ainb::audit(&a));
        assert_eq!(a.el_type(g), hook::SWITCH);
        assert_eq!(a.params[c].pl[5], [1, 0]);
        assert_eq!(a.params[c].pl[0], [0, 0]);
        assert_eq!(a.params[c].pl[6], [0, 1]);
        let b: Vec<u8> = a.write().unwrap();
        let back: Ainb = Ainb::parse(&b).unwrap();
        assert_eq!(back.write().unwrap(), b);
    }

    #[test]
    fn feat_ensure_int_flags_reserves_fight_player_count_and_deduplicates() {
        let y: Byml = Byml {
            root: Node::Map(vec![("Data".to_string(), Node::Map(vec![("Int".to_string(), Node::Arr(Vec::new()))]))]),
            version: 2,
            big: true,
        };
        let raw: Vec<u8> = y.write().unwrap();
        let none: Vec<u8> = ensure_int_flags(&raw, &[], "t06").unwrap();
        assert_eq!(none, raw);
        let flags: [(&str, i32); 1] = [(FIGHT_PLAYER_COUNT_FLAG, FIGHT_PLAYER_COUNT_DEFAULT)];
        let once: Vec<u8> = ensure_int_flags(&raw, &flags, "t06").unwrap();
        let twice: Vec<u8> = ensure_int_flags(&once, &flags, "t06").unwrap();
        let back: Byml = Byml::parse(&twice).unwrap();
        let ints: &[Node] = back.root.get("Data").unwrap().get("Int").unwrap().as_arr().unwrap();
        assert_eq!(ints.len(), 1);
        let h: u32 = murmur3_32(FIGHT_PLAYER_COUNT_FLAG.as_bytes(), 0);
        assert_eq!(ints[0].get("Hash"), Some(&Node::U32(h)));
        assert_eq!(ints[0].get("DefaultValue"), Some(&Node::I32(1)));
        assert_eq!(ints[0].get("ResetTypeValue"), Some(&Node::I32(0)));
        assert_eq!(ints[0].get("SaveFileIndex"), Some(&Node::I32(-1)));

        let r: crate::fight::recipe::Recipe = crate::fight::recipe::parse(concat!(
            r#"{"format": 2, "enemy": "Enemy_IronKnuckle_White", "base": "Enemy_IronKnuckle_White", "changes": ["#,
            r#"{"op": "behavior", "id": "g1", "card": "gamedata_int_gte", "values": {"value": 2}}"#,
            r#"]}"#
        ))
        .unwrap();
        assert_eq!(collect_gamedata_flags(&r.changes), vec![(FIGHT_PLAYER_COUNT_FLAG.to_string(), 1)]);
        assert!(collect_gamedata_flags(&[]).is_empty());
    }
}
