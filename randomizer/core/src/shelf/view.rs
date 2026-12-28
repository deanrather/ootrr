use crate::bool_exp::{row_hash, tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::progressive::{owners, tiers};
use crate::shelf::banc::Gate;
use crate::shelf::{Job, What};
use crate::shops::data::{table, Table};
use crate::tier_chain::Step;

pub fn flag(h: u64, t: usize) -> String {
    format!("OOTRR_Shelf_{h:016x}_{t}")
}

pub fn variants(j: &Job) -> Res<Vec<Job>> {
    let (Some(f), What::Deal { price, .. }) = (j.tiered, &j.what) else {
        return Ok(Vec::new());
    };
    let t: &Table = table()?;
    tiers(f)?
        .iter()
        .map(|x| {
            let mut v: Job = j.clone();
            v.what = crate::shops::jobs::tier_deal(t, x, *price);
            Ok(v)
        })
        .collect()
}

fn table_of<'a>(y: &'a Byml, name: &str) -> Res<&'a [Node]> {
    y.root.get("Data").and_then(|d| d.get(name)).and_then(Node::as_arr).ok_or_else(|| E::Msg(format!("shelf tiers: the game data list has no {name} table")))
}

fn has(rows: &[Node], name: &str) -> bool {
    let k: u64 = u64::from(hash_name(name));
    rows.iter().any(|r| row_hash(r) == Some(k))
}

fn base_terms(y: &Byml, p: &Node) -> Res<Vec<Node>> {
    let name: &str = p.get("FlagName").and_then(Node::as_str).ok_or(E::Format("shelf tiers: a shelf presence names no flag"))?;
    let k: u64 = u64::from(hash_name(name));
    let mut out: Vec<Node> = if has(table_of(y, "Bool")?, name) {
        vec![tok(OP_BOOL, Some(k))]
    } else {
        let r: &Node = table_of(y, "BoolExp")?.iter().find(|r| row_hash(r) == Some(k)).ok_or_else(|| E::Msg(format!("shelf tiers: the shelf presence flag {name} is no Bool and no BoolExp")))?;
        r.get("Values").and_then(Node::as_arr).map(|v| v.to_vec()).ok_or_else(|| E::Msg(format!("shelf tiers: {name} has no formula")))?
    };
    if p.get("IsNegation") == Some(&Node::Bool(true)) {
        out.push(tok(OP_NOT, None));
    }
    Ok(out)
}

fn paths(s: &[Step], at: usize, seen: &mut Vec<(usize, bool)>, out: &mut Vec<(usize, Vec<(usize, bool)>)>) -> Res<()> {
    if seen.len() > s.len() {
        return Err(E::Format("shelf tiers: the tier chain loops"));
    }
    match s.get(at) {
        Some(Step::Give(i)) => out.push((*i, seen.clone())),
        Some(Step::Ask { owner, yes, no }) => {
            for (has, next) in [(true, *yes), (false, *no)] {
                seen.push((*owner, has));
                paths(s, next, seen, out)?;
                seen.pop();
            }
        }
        None => return Err(E::Format("shelf tiers: the tier chain points past its end")),
    }
    Ok(())
}

fn got_flag(x: &str) -> String {
    if x == crate::agony_stone::SECOND {
        crate::agony_stone::FLAG.to_string()
    } else {
        format!("IsGet.{x}")
    }
}

pub fn tier_terms(family: &str, t: usize) -> Res<Vec<Node>> {
    let o: &[&str] = owners(family)?;
    if t >= o.len() {
        return Err(E::Msg(format!("shelf tiers: {family} has no tier {t}")));
    }
    let got = |i: usize| tok(OP_BOOL, Some(u64::from(hash_name(&got_flag(o[i])))));
    let s: Vec<Step> = crate::tier_chain::of(family, o.len());
    let mut all: Vec<(usize, Vec<(usize, bool)>)> = Vec::new();
    paths(&s, s.len().checked_sub(1).ok_or(E::Format("shelf tiers: an empty tier chain"))?, &mut Vec::new(), &mut all)?;
    let mut out: Vec<Node> = Vec::new();
    let mut n: usize = 0;
    for (_, lits) in all.iter().filter(|(i, _)| *i == t) {
        if lits.is_empty() {
            return Err(E::Msg(format!("shelf tiers: {family} gives tier {t} without asking anything")));
        }
        for (j, (i, has)) in lits.iter().enumerate() {
            out.push(got(*i));
            if !has {
                out.push(tok(OP_NOT, None));
            }
            if j > 0 {
                out.push(tok(OP_AND, None));
            }
        }
        if n > 0 {
            out.push(tok(OP_OR, None));
        }
        n += 1;
    }
    if n == 0 {
        out = vec![got(0), got(0), tok(OP_NOT, None), tok(OP_AND, None)];
    }
    Ok(out)
}

pub fn formula(y: &Byml, g: &Gate, family: &str) -> Res<Vec<Node>> {
    let mut out: Vec<Node> = tier_terms(family, g.tier)?;
    if let Some(p) = &g.base {
        let mut b: Vec<Node> = base_terms(y, p)?;
        b.append(&mut out);
        b.push(tok(OP_AND, None));
        out = b;
    }
    Ok(out)
}

pub fn formulas(y: &mut Byml, gates: &[(Gate, &'static str)]) -> Res<usize> {
    let bools: &[Node] = table_of(y, "Bool")?;
    for (_, f) in gates {
        for x in owners(f)? {
            let g: String = got_flag(x);
            if !has(bools, &g) {
                return Err(E::Msg(format!("shelf tiers: the game has no flag {g}")));
            }
        }
    }
    let rows: Vec<(String, Vec<Node>)> = gates.iter().map(|(g, f)| Ok((g.flag.clone(), formula(y, g, f)?))).collect::<Res<Vec<(String, Vec<Node>)>>>()?;
    if rows.is_empty() {
        return Ok(0);
    }
    crate::bool_exp::add(y, &rows, "shelf tiers")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow_sim::db::Db;
    use crate::flow_sim::expr::truth;
    use crate::flow_sim::state::{State, V};
    use crate::bool_exp::TEMPLATE;
    use crate::progressive::FAMILIES;
    use crate::tier_chain::{of, resolve};

    fn row(name: &str, extra: Vec<(String, Node)>) -> Node {
        let mut m: Vec<(String, Node)> = vec![("Hash".to_string(), Node::U32(hash_name(name)))];
        m.extend(extra);
        Node::Map(m)
    }

    fn flag_row(name: &str) -> Node {
        row(name, vec![("DefaultValue".to_string(), Node::Bool(false))])
    }

    fn exp_row(name: &str, terms: Vec<Node>) -> Node {
        row(name, vec![("ResetTypeValue".to_string(), Node::I32(1)), ("SaveFileIndex".to_string(), Node::I32(-1)), ("Values".to_string(), Node::Arr(terms))])
    }

    fn list(skip: &str) -> Byml {
        let mut bools: Vec<Node> = vec![flag_row("Base_Flag")];
        for (f, _) in FAMILIES {
            for x in owners(f).unwrap() {
                let n: String = format!("IsGet.{x}");
                if n != skip && !bools.contains(&flag_row(&n)) {
                    bools.push(flag_row(&n));
                }
            }
        }
        let exps: Vec<Node> = vec![
            exp_row("Other_Exp", vec![Node::Arr(vec![Node::U64(0), Node::U64(u64::from(hash_name("Base_Flag")))])]),
            exp_row(TEMPLATE, vec![Node::Arr(vec![Node::U64(0), Node::U64(u64::from(hash_name("Base_Flag")))])]),
            exp_row("Base_Exp", vec![Node::Arr(vec![Node::U64(0), Node::U64(u64::from(hash_name("Base_Flag")))]), Node::Arr(vec![Node::U64(5)])]),
        ];
        Byml { root: Node::Map(vec![("Data".to_string(), Node::Map(vec![("Bool".to_string(), Node::Arr(bools)), ("BoolExp".to_string(), Node::Arr(exps))]))]), version: 7, big: false }
    }

    fn presence(name: &str, neg: bool) -> Node {
        Node::Map(vec![("FlagName".to_string(), Node::Str(name.into())), ("IsCheckLazy".to_string(), Node::Bool(true)), ("IsNegation".to_string(), Node::Bool(neg))])
    }

    fn bases() -> Vec<Option<(&'static str, bool)>> {
        vec![None, Some(("Base_Flag", false)), Some(("Base_Flag", true)), Some(("Base_Exp", false)), Some(("Base_Exp", true))]
    }

    fn gates(f: &'static str, b: Option<(&str, bool)>, h: u64) -> Vec<(Gate, &'static str)> {
        (0..tiers(f).unwrap().len()).map(|t| (Gate { flag: flag(h, t), tier: t, base: b.map(|(n, neg)| presence(n, neg)) }, f)).collect()
    }

    fn state(f: &str, own: &[bool], base: bool) -> State {
        let mut s: State = State::new();
        for (x, o) in owners(f).unwrap().iter().zip(own) {
            s.v.insert(hash_name(&format!("IsGet.{x}")), V::B(*o));
        }
        s.v.insert(hash_name("Base_Flag"), V::B(base));
        s
    }

    fn base_holds(b: Option<(&str, bool)>, raw: bool) -> bool {
        match b {
            None => true,
            Some(("Base_Flag", neg)) => raw != neg,
            Some((_, neg)) => !raw != neg,
        }
    }

    #[test]
    fn in_every_ownership_state_exactly_the_tier_the_sale_gives_shows_when_the_base_holds() {
        let mut bad: Vec<String> = Vec::new();
        let mut checked: usize = 0;
        for (i, (f, _)) in FAMILIES.iter().enumerate() {
            for (bi, b) in bases().into_iter().enumerate() {
                let mut y: Byml = list("");
                let gs: Vec<(Gate, &'static str)> = gates(f, b, 0x100 + (i * 16 + bi) as u64);
                assert_eq!(formulas(&mut y, &gs).unwrap(), gs.len());
                let db: Db = Db::from_list(&y).unwrap();
                let n: usize = owners(f).unwrap().len();
                for mask in 0..(1u32 << n) {
                    let own: Vec<bool> = (0..n).map(|t| mask & (1 << t) != 0).collect();
                    let gives: Option<usize> = resolve(&of(f, n), &own);
                    assert!(gives.is_some_and(|g| g < n), "{f} {own:?}: the sale gives {gives:?}");
                    for raw in [false, true] {
                        let s: State = state(f, &own, raw);
                        let up: bool = base_holds(b, raw);
                        let mut shown: Vec<usize> = Vec::new();
                        for (g, _) in &gs {
                            let got: Option<bool> = truth(&db, &s, hash_name(&g.flag), 0);
                            checked += 1;
                            match got {
                                Some(true) => shown.push(g.tier),
                                Some(false) => {}
                                None => bad.push(format!("{f} base {b:?} tier {}: no answer", g.tier)),
                            }
                        }
                        let want: Vec<usize> = if up { gives.into_iter().collect() } else { Vec::new() };
                        if shown != want {
                            bad.push(format!("{f} base {b:?} raw {raw} owned {own:?}: shows {shown:?}, want {want:?}"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} wrong of {checked}: {bad:#?}", bad.len());
        assert!(checked > 500, "{checked}");
    }

    #[test]
    fn owning_tiers_in_order_shows_exactly_the_next_tier_you_lack_and_the_top_tier_when_all_are_owned() {
        for (f, _) in FAMILIES {
            let mut y: Byml = list("");
            let gs: Vec<(Gate, &'static str)> = gates(f, None, 0x77);
            formulas(&mut y, &gs).unwrap();
            let db: Db = Db::from_list(&y).unwrap();
            let n: usize = owners(f).unwrap().len();
            for k in 0..=n {
                let own: Vec<bool> = (0..n).map(|t| t < k).collect();
                let s: State = state(f, &own, false);
                let shown: Vec<usize> = gs.iter().filter(|(g, _)| truth(&db, &s, hash_name(&g.flag), 0) == Some(true)).map(|(g, _)| g.tier).collect();
                assert_eq!(shown, vec![k.min(n - 1)], "{f} with {k} owned");
            }
        }
    }

    #[test]
    fn each_formula_row_is_a_copy_of_the_template_with_the_flag_hash_as_u32() {
        let mut y: Byml = list("");
        let before: Vec<Node> = y.root.get("Data").and_then(|d| d.get("BoolExp")).and_then(Node::as_arr).unwrap().to_vec();
        let gs: Vec<(Gate, &'static str)> = gates("Strength", Some(("Base_Exp", false)), 0xabc);
        formulas(&mut y, &gs).unwrap();
        let after: &[Node] = y.root.get("Data").and_then(|d| d.get("BoolExp")).and_then(Node::as_arr).unwrap();
        assert_eq!(&after[..before.len()], &before[..]);
        assert_eq!(after.len(), before.len() + 3);
        let Node::Map(tm) = &before[1] else { panic!("template is no map") };
        for ((g, _), r) in gs.iter().zip(&after[before.len()..]) {
            assert_eq!(r.get("Hash"), Some(&Node::U32(hash_name(&g.flag))));
            let Node::Map(rm) = r else { panic!("row is no map") };
            assert_eq!(rm.iter().map(|e| e.0.as_str()).collect::<Vec<&str>>(), tm.iter().map(|e| e.0.as_str()).collect::<Vec<&str>>());
            for (k, v) in tm.iter().filter(|e| e.0 != "Hash" && e.0 != "Values") {
                assert_eq!(r.get(k), Some(v), "{k}");
            }
        }
        assert_eq!(y.root.get("Data").and_then(|d| d.get("Bool")), list("").root.get("Data").and_then(|d| d.get("Bool")));
    }

    #[test]
    fn no_gates_leave_the_game_data_list_as_it_was() {
        let mut y: Byml = list("");
        assert_eq!(formulas(&mut y, &[]).unwrap(), 0);
        assert!(y == list(""));
    }

    #[test]
    fn a_flag_that_clashes_with_a_game_formula_is_an_error() {
        let mut y: Byml = list("");
        let gs: Vec<(Gate, &'static str)> = gates("Wallet", None, 0x55);
        y.root.get_mut("Data").and_then(|d| d.get_mut("BoolExp")).and_then(Node::as_arr_mut).unwrap().push(exp_row(&gs[1].0.flag, vec![Node::Arr(vec![Node::U64(0), Node::U64(u64::from(hash_name("Base_Flag")))])]));
        assert!(formulas(&mut y, &gs).is_err());
    }

    #[test]
    fn a_missing_owner_flag_is_an_error() {
        let mut y: Byml = list("IsGet.Armor_Adult_Gauntlet_Silver");
        assert!(formulas(&mut y, &gates("Strength", None, 0x66)).is_err());
        let mut z: Byml = list("IsGet.Armor_Adult_Gauntlet_Silver");
        assert!(formulas(&mut z, &gates("Wallet", None, 0x66)).is_ok());
    }
}
