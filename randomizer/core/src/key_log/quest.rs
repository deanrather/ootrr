use std::collections::BTreeSet as BS;

use super::any_of::AnyOf;
use super::at_least::AtLeast;
use super::card::{check_all, Card, Kind, Line, Rule, OURS, STEP};
use super::tally::{goal_name, tag, Tally};
use crate::error::{Error as E, Res};

const PICK: &str = "Select an objective below.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    Counter { done: Option<String>, text: String },
    Left { done: String, text: String },
    Bool { flag: String, yes: String, no: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objective {
    pub id: String,
    pub name: String,
    pub heading: Option<String>,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub heading: Option<String>,
    pub intro: bool,
    pub unlock: Option<String>,
    pub done_override: Option<Rule>,
    pub tallies: Vec<Tally>,
    pub any: Vec<AnyOf>,
    pub least: Vec<AtLeast>,
    pub objectives: Vec<Objective>,
}

impl Task {
    pub fn count(what: &str, t: &Tally, of: usize) -> Res<Task> {
        Ok(Task::Counter { done: goal_name(t), text: format!("{what}: {} of {of}", tag(t)?) })
    }

    fn line(&self) -> Line {
        match self {
            Task::Counter { text, .. } => Line::Shown(text.clone()),
            Task::Left { done, text } => Line::Left { done: done.clone(), text: text.clone() },
            Task::Bool { flag, yes, no } => Line::Either { flag: flag.clone(), yes: yes.clone(), no: no.clone() },
        }
    }

    fn done(&self) -> Option<&String> {
        match self {
            Task::Counter { done, .. } => done.as_ref(),
            Task::Left { done, .. } => Some(done),
            Task::Bool { .. } => None,
        }
    }
}

impl Objective {
    fn heading(&self) -> &str {
        self.heading.as_deref().unwrap_or(&self.name)
    }

    fn done(&self) -> Option<Rule> {
        Rule::all(self.tasks.iter().filter_map(Task::done).map(|f| (f.clone(), true)))
    }
}

impl Quest {
    fn done(&self) -> Option<Rule> {
        if self.done_override.is_some() {
            return self.done_override.clone();
        }
        let rules: Vec<Rule> = self.objectives.iter().map(Objective::done).collect::<Option<Vec<Rule>>>()?;
        Rule::all(rules.into_iter().flat_map(|r| r.wants))
    }

    fn card(&self, id: &str, kind: Kind, title: &str, heading: &str, tasks: &[Task], done: Option<Rule>) -> Card {
        Card {
            id: id.to_string(),
            kind,
            title: title.to_string(),
            body: self.description.clone(),
            heading: heading.to_string(),
            lines: tasks.iter().map(Task::line).collect(),
            step: STEP,
            intro: false,
            done,
            unlock: None,
            quiet_done: false,
            tallies: Vec::new(),
            any: Vec::new(),
            least: Vec::new(),
        }
    }

    fn cards(&self) -> Res<Vec<Card>> {
        let bad = |what: &str| -> Res<Vec<Card>> { Err(E::Msg(format!("key log: the quest {} {what}", self.id))) };
        if self.description.is_empty() {
            return bad("has no description");
        }
        match self.objectives.as_slice() {
            [] => bad("has no objective"),
            [o] => Ok(vec![self.card(&self.id, Kind::Single, &self.name, o.heading(), &o.tasks, self.done())]),
            _ if self.unlock.is_some() => bad("is not a single card and cannot be hidden"),
            many => {
                let heading: &str = self.heading.as_deref().unwrap_or(PICK);
                let mut out: Vec<Card> = vec![self.card(&self.id, Kind::Header, &self.name, heading, &[], self.done())];
                out.extend(many.iter().map(|o| self.card(&o.id, Kind::Child, &o.name, o.heading(), &o.tasks, o.done())));
                Ok(out)
            }
        }
    }
}

pub fn lower(quests: &[Quest]) -> Res<Vec<Card>> {
    let mut seen: BS<&str> = BS::new();
    let mut out: Vec<Card> = Vec::new();
    for q in quests {
        for id in [q.id.as_str()].into_iter().chain(q.objectives.iter().map(|o| o.id.as_str())) {
            if !id.starts_with(OURS) {
                return Err(E::Msg(format!("key log: the id {id} has no {OURS} prefix")));
            }
            if !seen.insert(id) {
                return Err(E::Msg(format!("key log: the id {id} is there twice")));
            }
        }
        let mut cards: Vec<Card> = q.cards()?;
        if let Some(c) = cards.first_mut() {
            c.intro = q.intro;
            c.unlock = q.unlock.clone();
            c.tallies = q.tallies.clone();
            c.any = q.any.clone();
            c.least = q.least.clone();
        }
        out.append(&mut cards);
    }
    check_all(&out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::card::{BODY_CHARS, BODY_ROWS, TITLE_CHARS};
    use super::*;

    fn left(n: usize) -> Task {
        Task::Left { done: format!("Flag_{n}"), text: format!("Task {n}") }
    }

    fn quest(id: &str, n: usize) -> Quest {
        Quest {
            id: format!("{OURS}{id}"),
            name: "Great Fairies".to_string(),
            description: "First row.\nSecond row.".to_string(),
            heading: None,
            intro: false,
            unlock: None,
            done_override: None,
            tallies: Vec::new(),
            any: Vec::new(),
            least: Vec::new(),
            objectives: (0..n).map(|i| Objective { id: format!("{OURS}{id}_{i}"), name: format!("Fountain {i}"), heading: None, tasks: vec![left(i)] }).collect(),
        }
    }

    #[test]
    fn feat_a_quest_with_one_objective_is_one_single_card_with_a_line_per_task() {
        let mut q: Quest = quest("A", 1);
        q.objectives[0].tasks = vec![
            Task::Counter { done: Some("Enough_Exp".to_string()), text: "Found: 1".to_string() },
            left(7),
            Task::Bool { flag: "Key".to_string(), yes: "1/1".to_string(), no: "0/1".to_string() },
        ];
        let want: Card = Card {
            id: "OOTRR_A".to_string(),
            kind: Kind::Single,
            title: "Great Fairies".to_string(),
            body: "First row.\nSecond row.".to_string(),
            heading: "Fountain 0".to_string(),
            lines: vec![
                Line::Shown("Found: 1".to_string()),
                Line::Left { done: "Flag_7".to_string(), text: "Task 7".to_string() },
                Line::Either { flag: "Key".to_string(), yes: "1/1".to_string(), no: "0/1".to_string() },
            ],
            step: STEP,
            intro: false,
            done: rule(&["Enough_Exp", "Flag_7"]),
            unlock: None,
            quiet_done: false,
            tallies: Vec::new(),
            any: Vec::new(),
            least: Vec::new(),
        };
        assert_eq!(lower(&[q]).unwrap(), [want]);
    }

    fn rule(flags: &[&str]) -> Option<Rule> {
        Rule::all(flags.iter().map(|f| (f.to_string(), true)))
    }

    fn dones(q: &Quest) -> Vec<Option<Rule>> {
        lower(std::slice::from_ref(q)).unwrap().into_iter().map(|c| c.done).collect()
    }

    #[test]
    fn feat_an_objective_is_done_with_its_tasks_and_a_quest_with_all_its_objectives() {
        let mut q: Quest = quest("A", 3);
        q.objectives[1].tasks.push(left(8));
        assert_eq!(dones(&q), [rule(&["Flag_0", "Flag_1", "Flag_8", "Flag_2"]), rule(&["Flag_0"]), rule(&["Flag_1", "Flag_8"]), rule(&["Flag_2"])]);
        q.objectives[2].tasks = vec![Task::Counter { done: None, text: "Found: 1".to_string() }];
        assert_eq!(dones(&q), [None, rule(&["Flag_0"]), rule(&["Flag_1", "Flag_8"]), None]);
        q.done_override = rule(&["All_Clear"]);
        assert_eq!(dones(&q), [rule(&["All_Clear"]), rule(&["Flag_0"]), rule(&["Flag_1", "Flag_8"]), None]);
        q.objectives.truncate(1);
        assert_eq!(dones(&q), [rule(&["All_Clear"])]);
        q.done_override = None;
        assert_eq!(dones(&q), [rule(&["Flag_0"])]);
    }

    #[test]
    fn feat_a_quest_with_three_objectives_is_a_header_and_a_child_card_for_each() {
        let v: Vec<Card> = lower(&[quest("A", 3), quest("B", 1)]).unwrap();
        let got: Vec<(&str, Kind, &str, &str, usize)> = v.iter().map(|c| (c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str(), c.lines.len())).collect();
        let want: [(&str, Kind, &str, &str, usize); 5] = [
            ("OOTRR_A", Kind::Header, "Great Fairies", "Select an objective below.", 0),
            ("OOTRR_A_0", Kind::Child, "Fountain 0", "Fountain 0", 1),
            ("OOTRR_A_1", Kind::Child, "Fountain 1", "Fountain 1", 1),
            ("OOTRR_A_2", Kind::Child, "Fountain 2", "Fountain 2", 1),
            ("OOTRR_B", Kind::Single, "Great Fairies", "Fountain 0", 1),
        ];
        assert_eq!(got, want);
        assert!(v.iter().all(|c| c.body == "First row.\nSecond row." && c.step == STEP && !c.intro));
    }

    #[test]
    fn feat_a_heading_replaces_the_text_over_the_box_and_leaves_the_title() {
        for n in [1, 3] {
            let mut q: Quest = quest("A", n);
            q.heading = Some("All fountains:".to_string());
            q.objectives[0].heading = Some("Found: 1 of 2".to_string());
            let v: Vec<Card> = lower(&[q]).unwrap();
            let got: Vec<(&str, &str)> = v.iter().map(|c| (c.title.as_str(), c.heading.as_str())).collect();
            let many: [(&str, &str); 4] = [("Great Fairies", "All fountains:"), ("Fountain 0", "Found: 1 of 2"), ("Fountain 1", "Fountain 1"), ("Fountain 2", "Fountain 2")];
            let want: &[(&str, &str)] = if n == 1 { &[("Great Fairies", "Found: 1 of 2")] } else { &many };
            assert_eq!(got, want);
        }
    }

    #[test]
    fn feat_an_unlock_hides_a_single_card_and_a_quest_with_child_cards_is_always_shown() {
        let unlocks = |q: Quest| -> Vec<(Option<String>, &'static str)> { lower(&[q]).unwrap().into_iter().map(|c| (c.unlock.clone(), c.first_step())).collect() };
        let key: Option<String> = Some("Key".to_string());
        assert_eq!(unlocks(quest("A", 3)), vec![(None, STEP); 4]);
        assert_eq!(unlocks(Quest { unlock: key.clone(), ..quest("A", 1) }), [(key, "Ready")]);
    }

    #[test]
    fn feat_the_intro_mark_the_tally_and_the_formulas_of_a_quest_are_on_its_first_card_only() {
        let tallies: Vec<Tally> = ["Test", "Other"].map(|n| Tally { name: n.to_string(), flags: vec!["Flag_0".to_string()], goal: Some(1) }).to_vec();
        let any: Vec<AnyOf> = vec![AnyOf::new("OOTRR_Two_Exp", &["A", "B"]), AnyOf::new("OOTRR_Other_Exp", &["A", "C"])];
        let least: Vec<AtLeast> = vec![AtLeast::new("OOTRR_Enough_Exp", "Count", 2)];
        for n in [1, 3] {
            let v: Vec<Card> = lower(&[Quest { intro: true, tallies: tallies.clone(), any: any.clone(), least: least.clone(), ..quest("A", n) }]).unwrap();
            assert_eq!((v[0].intro, &v[0].tallies, &v[0].any, &v[0].least), (true, &tallies, &any, &least));
            assert!(v[1..].iter().all(|c| !c.intro && c.tallies.is_empty()&& c.any.is_empty() && c.least.is_empty()));
        }
    }

    #[test]
    fn a_quest_the_menu_cannot_show_is_refused_by_name() {
        type Break = fn(&mut Quest);
        let breaks: [(&str, &str, Break); 15] = [
            ("OOTRR_A", "not a single card", |q| q.unlock = Some("Key".to_string())),
            ("OOTRR_A", "title", |q| q.name = "x".repeat(TITLE_CHARS + 1)),
            ("OOTRR_A", "title", |q| q.name.clear()),
            ("OOTRR_A", "no description", |q| q.description.clear()),
            ("OOTRR_A", "description too big", |q| q.description = ["row"; BODY_ROWS + 1].join("\n")),
            ("OOTRR_A", "description too big", |q| q.description = "x".repeat(BODY_CHARS + 1)),
            ("OOTRR_A", "no objective", |q| q.objectives.clear()),
            ("OOTRR_A", "opens the menu", |q| {
                q.objectives.truncate(1);
                q.intro = true;
                q.unlock = Some("Key".to_string());
            }),
            ("OOTRR_A_1", "title", |q| q.objectives[1].name = "x".repeat(TITLE_CHARS + 1)),
            ("OOTRR_A_1", "more lines", |q| q.objectives[1].tasks = (0..6).map(left).collect()),
            ("Quest", "prefix", |q| q.id = "Quest".to_string()),
            ("Child", "prefix", |q| q.objectives[2].id = "Child".to_string()),
            ("Only", "prefix", |q| {
                q.objectives.truncate(1);
                q.objectives[0].id = "Only".to_string();
            }),
            ("OOTRR_A_0", "twice", |q| q.objectives[1].id = q.objectives[0].id.clone()),
            ("OOTRR_A", "twice", |q| q.objectives[1].id = q.id.clone()),
        ];
        let mut full: Quest = quest("A", 3);
        full.name = "x".repeat(TITLE_CHARS);
        full.description = vec!["x".repeat(BODY_CHARS); BODY_ROWS].join("\n");
        full.objectives[1].tasks = (0..5).map(left).collect();
        lower(&[full]).unwrap();
        for (id, what, f) in breaks {
            let mut q: Quest = quest("A", 3);
            f(&mut q);
            let e: String = lower(&[q]).unwrap_err().to_string();
            assert!(e.contains(what) && e.contains(&format!(" {id} ")), "{id} {what}: {e}");
        }
        let e: String = lower(&[quest("A", 1), quest("A", 3)]).unwrap_err().to_string();
        assert!(e.contains(" OOTRR_A ") && e.contains("twice"), "{e}");
    }
}
