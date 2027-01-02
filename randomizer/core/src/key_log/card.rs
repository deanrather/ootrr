use std::collections::{BTreeMap as BM, BTreeSet as BS};

use super::any_of::AnyOf;
use super::at_least::AtLeast;
use super::tally::{fault, goal_exp, Tally};
use crate::bool_exp::{tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::byml::Node;
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::msbt::{from_markup, Tok};

pub const OURS: &str = "OOTRR_";
pub const READY: &str = "Ready";
pub const START: &str = "Opening";
pub const STEP: &str = "Tracking";
pub const DONE: &str = "Complete";
pub const ALWAYS: &str = "OOTRR_Keys_Always_Exp";
pub const NEVER: &str = "OOTRR_Keys_Never_Exp";
pub const ANY_FLAG: &str = "IsGet.Weapon_Sword_Kokiri";
pub const BOX_SLOTS: usize = 5;
pub const BODY_ROWS: usize = 4;
pub const HEADING_ROWS: usize = 2;
pub const HEADING_CHARS: usize = 54;
pub const TITLE_CHARS: usize = 22;
pub const LINE_CHARS: usize = 40;
pub const BODY_CHARS: usize = 60;
const TAG_SHOWN: &str = "00";
pub const OP_EXP: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Single,
    Header,
    Child,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Shown(String),
    Either { flag: String, yes: String, no: String },
    Left { done: String, text: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub gate: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub wants: Vec<(String, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub heading: String,
    pub lines: Vec<Line>,
    pub step: &'static str,
    pub intro: bool,
    pub done: Option<Rule>,
    pub unlock: Option<String>,
    pub quiet_done: bool,
    pub tallies: Vec<Tally>,
    pub any: Vec<AnyOf>,
    pub least: Vec<AtLeast>,
}

impl Rule {
    pub fn all(wants: impl IntoIterator<Item = (String, bool)>) -> Option<Rule> {
        let mut seen: BS<(String, bool)> = BS::new();
        let wants: Vec<(String, bool)> = wants.into_iter().filter(|w| seen.insert(w.clone())).collect();
        (!wants.is_empty()).then_some(Rule { wants })
    }

    pub fn terms(&self, is_exp: impl Fn(u64) -> bool) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        for (i, (flag, want)) in self.wants.iter().enumerate() {
            let h: u64 = u64::from(hash_name(flag));
            out.push(tok(if is_exp(h) { OP_EXP } else { OP_BOOL }, Some(h)));
            if !want {
                out.push(tok(OP_NOT, None));
            }
            if i > 0 {
                out.push(tok(OP_AND, None));
            }
        }
        out
    }
}

pub fn done_exp(id: &str) -> String {
    format!("{OURS}Done_{id}_Exp")
}

pub fn unlock_exp(id: &str) -> String {
    format!("{OURS}Unlock_{id}_Exp")
}

pub fn not_exp(flag: &str) -> String {
    format!("{OURS}Not_{}_Exp", flag.replace('.', "_"))
}

pub fn number_tag(name: &str) -> Res<String> {
    let n: u16 = u16::try_from(name.len()).map_err(|_| E::Format("key log: flag name too long"))?;
    let mut hex: String = String::new();
    for b in n.to_le_bytes().into_iter().chain(name.bytes()).chain([0xFF, 0xFF, 0x00]) {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(format!("{{2.1:{hex}}}"))
}

fn counter(args: &[u8]) -> Res<String> {
    let bad = || -> E { E::Format("key log: a counter tag has no flag name") };
    let n: usize = args.first_chunk::<2>().map(|b| usize::from(u16::from_le_bytes(*b))).ok_or_else(bad)?;
    let b: &[u8] = args.get(2..2 + n).ok_or_else(bad)?;
    String::from_utf8(b.to_vec()).map_err(|_| bad())
}

pub fn counters(text: &str) -> Res<Vec<String>> {
    from_markup(text)?
        .iter()
        .filter_map(|t| match t {
            Tok::Code { grp: 2, kind: 1, args } => Some(counter(args)),
            _ => None,
        })
        .collect()
}

fn widest(text: &str) -> Res<usize> {
    let mut s: String = String::new();
    for t in from_markup(text)? {
        match t {
            Tok::Text(x) => s.push_str(&x),
            Tok::Code { grp: 0, .. } | Tok::Close { .. } => {}
            Tok::Code { .. } => s.push_str(TAG_SHOWN),
        }
    }
    Ok(s.split('\n').map(|r| r.chars().count()).max().unwrap_or(0))
}

fn constant(op: u64) -> Vec<Node> {
    let any: u64 = u64::from(hash_name(ANY_FLAG));
    vec![tok(OP_BOOL, Some(any)), tok(OP_BOOL, Some(any)), tok(OP_NOT, None), tok(op, None)]
}

impl Card {
    pub fn shows_false(&self) -> bool {
        self.lines.iter().any(|l| matches!(l, Line::Left { .. }))
    }

    pub fn slots(&self) -> Vec<Slot> {
        let flip: bool = self.shows_false();
        self.lines
            .iter()
            .flat_map(|l| match l {
                Line::Shown(text) => vec![Slot { gate: if flip { NEVER } else { ALWAYS }.to_string(), text: text.clone() }],
                Line::Either { flag, yes, no } => {
                    let (on, off): (String, String) = if flip { (not_exp(flag), flag.clone()) } else { (flag.clone(), not_exp(flag)) };
                    vec![Slot { gate: on, text: yes.clone() }, Slot { gate: off, text: no.clone() }]
                }
                Line::Left { done, text } => vec![Slot { gate: done.clone(), text: text.clone() }],
            })
            .collect()
    }

    pub fn gates(&self) -> Vec<String> {
        let mut out: Vec<String> = self.slots().into_iter().map(|s| s.gate).collect();
        while self.shows_false() && out.len() < BOX_SLOTS {
            out.push(ALWAYS.to_string());
        }
        out
    }

    pub fn steps(&self) -> Vec<&'static str> {
        [READY].into_iter().chain(self.intro.then_some(START)).chain([STEP]).collect()
    }

    pub fn first_step(&self) -> &'static str {
        if self.unlock.is_some() {
            READY
        } else if self.intro {
            START
        } else {
            STEP
        }
    }

    pub fn labels(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![("Name".to_string(), self.title.clone())];
        out.extend(self.steps().into_iter().chain([DONE]).map(|s| (s.to_string(), self.body.clone())));
        out.extend(self.steps().into_iter().filter(|s| *s != READY).map(|s| (format!("{s}_NextAction"), self.heading.clone())));
        out.extend(self.slots().into_iter().enumerate().map(|(i, s)| (format!("{STEP}_NextActionContent_{i:02}"), s.text)));
        out
    }

    pub fn bools(&self) -> Vec<String> {
        self.lines
            .iter()
            .filter_map(|l| match l {
                Line::Either { flag, .. } => Some(flag.clone()),
                Line::Shown(_) | Line::Left { .. } => None,
            })
            .collect()
    }

    pub fn ints(&self) -> Res<Vec<String>> {
        let mut out: Vec<String> = Vec::new();
        for (_, text) in self.labels() {
            out.extend(counters(&text)?);
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    pub fn exps(&self) -> Vec<(String, Vec<Node>)> {
        let gates: Vec<String> = self.gates();
        let mut out: Vec<(String, Vec<Node>)> = Vec::new();
        for (name, op) in [(ALWAYS, OP_OR), (NEVER, OP_AND)] {
            if gates.iter().any(|g| g == name) {
                out.push((name.to_string(), constant(op)));
            }
        }
        out.extend(self.bools().iter().map(|f| (not_exp(f), vec![tok(OP_BOOL, Some(u64::from(hash_name(f)))), tok(OP_NOT, None)])));
        out.extend(self.tallies.iter().filter_map(goal_exp));
        out.extend(self.least.iter().map(AtLeast::exp));
        out.extend(self.any.iter().map(AnyOf::exp));
        out
    }

    pub fn check(&self) -> Res<()> {
        let bad = |what: &str| -> Res<()> { Err(E::Msg(format!("key log: the card {} {what}", self.id))) };
        if !self.id.starts_with(OURS) {
            return bad("has an id without our prefix");
        }
        if self.title.is_empty() || widest(&self.title)? > TITLE_CHARS {
            return bad("has no title or one too long for its pane");
        }
        if self.heading.split('\n').count() > HEADING_ROWS || self.heading.split('\n').any(str::is_empty) {
            return bad("needs a heading of one or two rows");
        }
        if self.body.split('\n').count() > BODY_ROWS || widest(&self.body)? > BODY_CHARS {
            return bad("has a description too big for its pane");
        }
        if (self.kind == Kind::Header || self.step == DONE) && !self.lines.is_empty() {
            return bad("cannot show lines");
        }
        if self.done.as_ref().is_some_and(|r| r.wants.is_empty()) {
            return bad("has a done rule with no flag");
        }
        if self.intro && self.unlock.is_some() {
            return bad("opens the menu and cannot be hidden");
        }
        if let Some(what) = self.tallies.iter().find_map(fault).or_else(|| self.any.iter().find_map(AnyOf::fault)).or_else(|| self.least.iter().find_map(AtLeast::fault)) {
            return bad(what);
        }
        let slots: Vec<Slot> = self.slots();
        if slots.len() > BOX_SLOTS {
            return bad("needs more lines than the menu has");
        }
        for s in &slots {
            if s.text.contains('\n') || widest(&s.text)? > LINE_CHARS {
                return bad("has a line too long for the box");
            }
        }
        Ok(())
    }
}

pub fn check_all(cards: &[Card]) -> Res<()> {
    let mut seen: BS<&str> = BS::new();
    let mut names: BS<&str> = BS::new();
    let mut exps: BM<String, Vec<Node>> = BM::new();
    for (i, c) in cards.iter().enumerate() {
        c.check()?;
        let bad = |what: &str| -> Res<()> { Err(E::Msg(format!("key log: the card {} {what}", c.id))) };
        if !seen.insert(&c.id) {
            return bad("is there twice");
        }
        if c.tallies.iter().any(|t| !names.insert(&t.name)) {
            return bad("has a tally that is there twice");
        }
        if c.exps().into_iter().any(|(n, x)| *exps.entry(n).or_insert_with(|| x.clone()) != x) {
            return bad("has a formula that is there twice with other flags");
        }
        let above: Option<&Card> = i.checked_sub(1).and_then(|j| cards.get(j));
        if c.kind == Kind::Child && !matches!(above.map(|x| x.kind), Some(Kind::Header | Kind::Child)) {
            return bad("has no header above it");
        }
        if c.kind == Kind::Header && cards.get(i + 1).map(|x| x.kind) != Some(Kind::Child) {
            return bad("is a header with no card under it");
        }
    }
    if cards.iter().filter(|c| c.intro).count() > 1 {
        return Err(E::Format("key log: the opening can show one card only"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, kind: Kind) -> Card {
        let lines: Vec<Line> = if kind == Kind::Header { Vec::new() } else { vec![Line::Shown("Found: 1".to_string())] };
        Card { id: format!("{OURS}{id}"), kind, title: "Title".to_string(), body: "Body.".to_string(), heading: "Heading".to_string(), lines, step: STEP, intro: false, done: None, unlock: None, quiet_done: false, tallies: Vec::new(), any: Vec::new(), least: Vec::new() }
    }

    #[test]
    fn feat_a_rule_reads_flags_and_formulas_with_their_own_op_and_ands_each_wanted_value() {
        let h = |f: &str| -> u64 { u64::from(hash_name(f)) };
        let want = |f: &str, on: bool| -> (String, bool) { (f.to_string(), on) };
        let r: Rule = Rule::all([want("A", true), want("B_Exp", false), want("A", true), want("C", true)]).unwrap();
        assert_eq!(r.wants, [want("A", true), want("B_Exp", false), want("C", true)]);
        let got: Vec<Node> = r.terms(|x| x == h("B_Exp"));
        let and: Node = tok(OP_AND, None);
        assert_eq!(got, [tok(0, Some(h("A"))), tok(10, Some(h("B_Exp"))), tok(OP_NOT, None), and.clone(), tok(0, Some(h("C"))), and]);
        assert_eq!(Rule::all([]), None);
        assert_eq!(done_exp("OOTRR_A"), "OOTRR_Done_OOTRR_A_Exp");
    }

    fn either(flag: &str) -> Line {
        Line::Either { flag: flag.to_string(), yes: "1/1".to_string(), no: "0/1".to_string() }
    }

    #[test]
    fn a_number_tag_reads_back_as_its_flag_and_a_broken_one_is_refused() {
        let a: String = number_tag("A.B").unwrap();
        let b: String = number_tag("Other_Count").unwrap();
        assert_eq!(counters(&a).unwrap(), ["A.B"]);
        assert_eq!(counters(&format!("Keys: {a} ({b}/5 Found)")).unwrap(), ["A.B", "Other_Count"]);
        assert!(counters("no tag").unwrap().is_empty());
        assert!(counters("{2.1:0900412e42ffff00}").is_err());
    }

    #[test]
    fn a_two_state_line_takes_the_flag_slot_then_its_negation() {
        let mut c: Card = card("A", Kind::Single);
        c.lines.push(either("Dungeon.Key"));
        let gates: Vec<String> = c.slots().into_iter().map(|s| s.gate).collect();
        assert_eq!(gates, [ALWAYS, "Dungeon.Key", "OOTRR_Not_Dungeon_Key_Exp"]);
        let exps: Vec<(String, Vec<Node>)> = c.exps();
        assert_eq!(exps.iter().map(|e| e.0.as_str()).collect::<Vec<&str>>(), [ALWAYS, "OOTRR_Not_Dungeon_Key_Exp"]);
        assert_eq!(exps[1].1, vec![tok(OP_BOOL, Some(u64::from(hash_name("Dungeon.Key")))), tok(OP_NOT, None)]);
    }

    fn left(done: &str) -> Line {
        Line::Left { done: done.to_string(), text: format!("Find {done}") }
    }

    fn value(c: &Card, gate: &str, on: &[&str]) -> bool {
        let Some((_, toks)) = c.exps().into_iter().find(|e| e.0 == gate) else { return on.contains(&gate) };
        let mut st: Vec<bool> = Vec::new();
        for t in toks {
            if t == tok(OP_NOT, None) {
                let a: bool = st.pop().unwrap();
                st.push(!a);
            } else if t == tok(OP_AND, None) || t == tok(OP_OR, None) {
                let (b, a): (bool, bool) = (st.pop().unwrap(), st.pop().unwrap());
                st.push(if t == tok(OP_AND, None) { a && b } else { a || b });
            } else {
                st.push(on.iter().any(|f| t == tok(OP_BOOL, Some(u64::from(hash_name(f))))));
            }
        }
        assert_eq!(st.len(), 1, "{gate}");
        st[0]
    }

    fn seen(c: &Card, on: &[&str]) -> Vec<String> {
        let texts: Vec<String> = c.slots().into_iter().map(|s| s.text).collect();
        let shown: Vec<usize> = c.gates().iter().enumerate().filter(|(_, g)| value(c, g, on) != c.shows_false()).map(|(i, _)| i).collect();
        shown.into_iter().map(|i| texts.get(i).cloned().unwrap_or_else(|| "MsgNotFound".to_string())).collect()
    }

    #[test]
    fn feat_a_left_line_vanishes_when_done_and_its_card_always_names_five_gates() {
        let mut c: Card = card("A", Kind::Single);
        c.lines.clear();
        for f in ["A", "B", "C", "D", "E"] {
            c.lines.push(left(f));
            c.check().unwrap();
            assert!(c.shows_false());
            assert_eq!(c.gates().len(), BOX_SLOTS);
            assert!(c.gates()[c.lines.len()..].iter().all(|g| g == ALWAYS));
            assert_eq!(c.exps().iter().any(|e| e.0 == ALWAYS), c.lines.len() < BOX_SLOTS);
            assert_eq!(seen(&c, &[]).len(), c.lines.len());
        }
        assert_eq!(seen(&c, &["B", "D"]), ["Find A", "Find C", "Find E"]);
        assert!(seen(&c, &["A", "B", "C", "D", "E"]).is_empty());
        c.lines.push(left("F"));
        assert!(c.check().unwrap_err().to_string().contains("more lines"));
    }

    #[test]
    fn feat_a_mixed_card_shows_each_line_under_the_right_flag_values_with_and_without_a_left_line() {
        let mut c: Card = card("A", Kind::Single);
        c.lines.push(either("Key"));
        assert!(!c.shows_false());
        assert_eq!(c.gates().len(), 3);
        for any in [&[][..], &[ANY_FLAG][..]] {
            assert_eq!(seen(&c, any), ["Found: 1", "0/1"]);
            assert_eq!(seen(&c, &[any, &["Key"]].concat()), ["Found: 1", "1/1"]);
        }
        c.lines.push(left("Song"));
        c.check().unwrap();
        assert_eq!(c.gates(), [NEVER, "OOTRR_Not_Key_Exp", "Key", "Song", ALWAYS]);
        for any in [&[][..], &[ANY_FLAG][..]] {
            assert_eq!(seen(&c, any), ["Found: 1", "0/1", "Find Song"]);
            assert_eq!(seen(&c, &[any, &["Key"]].concat()), ["Found: 1", "1/1", "Find Song"]);
            assert_eq!(seen(&c, &[any, &["Song"]].concat()), ["Found: 1", "0/1"]);
            assert_eq!(seen(&c, &[any, &["Key", "Song"]].concat()), ["Found: 1", "1/1"]);
        }
    }

    #[test]
    fn a_card_the_menu_cannot_show_is_refused_by_name() {
        type Break = fn(&mut Card);
        let breaks: [(&str, Break); 16] = [
            ("heading", |c| c.heading = "a\nb\nc".to_string()),
            ("no number", |c| c.least = vec![AtLeast::new("OOTRR_Enough_Exp", "Count", 0)]),
            ("two different", |c| c.any = vec![AnyOf::new("OOTRR_Two_Exp", &["A"])]),
            ("no flag", |c| c.done = Some(Rule { wants: Vec::new() })),
            ("prefix", |c| c.id = "Keys".to_string()),
            ("title", |c| c.title.clear()),
            ("title", |c| c.title = "x".repeat(TITLE_CHARS + 1)),
            ("heading", |c| c.heading.clear()),
            ("heading", |c| c.heading.push('\n')),
            ("description", |c| c.body = "\n".repeat(BODY_ROWS)),
            ("description", |c| c.body = "x".repeat(BODY_CHARS + 1)),
            ("more lines", |c| c.lines.extend([either("A"), either("B"), Line::Shown("6".to_string())])),
            ("too long", |c| c.lines = vec![Line::Shown("x".repeat(LINE_CHARS + 1))]),
            ("too long", |c| c.lines = vec![Line::Shown("a\nb".to_string())]),
            ("cannot show", |c| c.kind = Kind::Header),
            ("cannot show", |c| c.step = DONE),
        ];
        card("A", Kind::Single).check().unwrap();
        for (what, f) in breaks {
            let mut c: Card = card("A", Kind::Single);
            f(&mut c);
            let e: String = c.check().unwrap_err().to_string();
            assert!(e.contains(what) && e.contains(&c.id), "{what}: {e}");
        }
        let mut full: Card = card("A", Kind::Single);
        full.lines.extend([either("A"), either("B")]);
        assert_eq!(full.slots().len(), BOX_SLOTS);
        full.check().unwrap();
    }

    #[test]
    fn feat_color_tags_take_no_room_and_a_heading_may_have_two_rows() {
        let wide = |n: usize| -> String { format!("{{0.3:0000}}{}{{0.3:ffff}}", "x".repeat(n)) };
        assert_eq!(widest(&wide(BODY_CHARS)).unwrap(), BODY_CHARS);
        assert_eq!(widest(&format!("{}/5", number_tag("Count").unwrap())).unwrap(), 4);
        let mut c: Card = card("A", Kind::Single);
        c.heading = format!("{}\n{}", wide(HEADING_CHARS), wide(HEADING_CHARS));
        c.body = wide(BODY_CHARS);
        c.check().unwrap();
        c.body = wide(BODY_CHARS + 1);
        assert!(c.check().is_err());
    }

    #[test]
    fn feat_a_hidden_header_with_hidden_child_cards_is_allowed_and_each_starts_on_ready() {
        let hidden = |id: &str, kind: Kind| -> Card { Card { unlock: Some(format!("Seen_{id}")), ..card(id, kind) } };
        let v: Vec<Card> = vec![hidden("A", Kind::Header), hidden("B", Kind::Child), hidden("C", Kind::Child)];
        check_all(&v).unwrap();
        assert!(v.iter().all(|c| c.first_step() == READY));
    }

    #[test]
    fn a_list_with_a_lost_child_an_empty_header_a_twin_or_two_intros_is_refused() {
        let h = |id: &str| -> Card { card(id, Kind::Header) };
        let c = |id: &str| -> Card { card(id, Kind::Child) };
        let s = |id: &str| -> Card { card(id, Kind::Single) };
        let any = |id: &str, flags: &[&str]| -> Card { Card { any: vec![AnyOf::new("OOTRR_Same_Exp", flags)], ..s(id) } };
        let same: Tally = Tally { name: "Same".to_string(), flags: vec!["F".to_string()], goal: None };
        check_all(&[s("A"), h("B"), c("C"), c("D"), h("E"), c("F")]).unwrap();
        check_all(&[Card { tallies: vec![same.clone(), Tally { name: "Other".to_string(), ..same.clone() }], ..s("A") }]).unwrap();
        check_all(&[any("A", &["F", "G"]), any("B", &["F", "G"])]).unwrap();
        for (what, list) in [
            ("twice", vec![s("A"), s("A")]),
            ("no header", vec![c("A")]),
            ("no header", vec![s("A"), c("B")]),
            ("no card under", vec![h("A")]),
            ("no card under", vec![h("A"), h("B"), c("C")]),
            ("one card only", vec![Card { intro: true, ..s("A") }, Card { intro: true, ..s("B") }]),
            ("with other flags", vec![any("A", &["F", "G"]), any("B", &["F", "H"])]),
            ("with other flags", vec![any("A", &["F", "G"]), Card { least: vec![AtLeast::new("OOTRR_Same_Exp", "Count", 2)], ..s("B") }]),
            ("a tally that is there twice", ["A", "B"].map(|id| Card { tallies: vec![same.clone()], ..s(id) }).to_vec()),
            ("a tally that is there twice", vec![Card { tallies: vec![same.clone(), same.clone()], ..s("A") }]),
        ] {
            let e: String = check_all(&list).unwrap_err().to_string();
            assert!(e.contains(what), "{what}: {e}");
        }
    }
}
