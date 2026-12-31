use crate::error::Res;
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::{number_tag, Rule};
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{goal_name, tag, Tally};
use crate::medal_gate::{medal, Goal, LACS_PLAYED};
use crate::triforce::COUNTER;

const LACS: &str = "LightArrows";
const BRIDGE: &str = "Bridge";
const LACS_ID: &str = "OOTRR_LightArrows";
const BRIDGE_ID: &str = "OOTRR_RainbowBridge";
const LACS_BODY: &str = "Someone waits for you in the Temple of Time.\nReturn there once you hold all that is needed.";
const SAGES_BODY: &str = "The power of the Sages builds a bridge to Ganon's Castle.";
const BRIDGE_BODY: &str = "A bridge of light leads to Ganon's Castle.\nGather what is needed to make it appear.";
const MEDALS: [&str; 6] = ["Forest", "Fire", "Water", "Spirit", "Shadow", "Light"];

struct Count {
    text: String,
    done: Option<String>,
    tally: Option<Tally>,
    least: Vec<AtLeast>,
}

fn count(name: &str, g: Goal) -> Res<Count> {
    let n: u16 = u16::from(g.n());
    if g.is_triforce() {
        let a: AtLeast = AtLeast::new(&format!("OOTRR_Pieces_{name}_Goal_Exp"), COUNTER, n);
        let text: String = format!("Triforce Pieces: {}/{n}", number_tag(COUNTER)?);
        return Ok(Count { text, done: Some(a.name.clone()), tally: None, least: vec![a] });
    }
    let t: Tally = Tally { name: name.to_string(), flags: g.flags().iter().map(|f| f.to_string()).collect(), goal: Some(n) };
    let things: &str = if matches!(g, Goal::Medallions(_)) { "Medallions" } else { "Stones and Medallions" };
    Ok(Count { text: format!("{things}: {}/{n}", tag(&t)?), done: goal_name(&t), tally: Some(t), least: Vec::new() })
}

fn rule(flag: Option<String>) -> Option<Rule> {
    Rule::all(flag.map(|f| (f, true)))
}

fn light_arrows(g: Goal) -> Res<Quest> {
    let c: Count = count(LACS, g)?;
    let visit: Task = Task::Left { done: LACS_PLAYED.to_string(), text: "Visit the Temple of Time".to_string() };
    Ok(Quest {
        id: LACS_ID.to_string(),
        name: "Light Arrows".to_string(),
        description: LACS_BODY.to_string(),
        intro: false,
        heading_override: None,
        done_override: rule(Some(LACS_PLAYED.to_string())),
        tally: c.tally,
        any: Vec::new(),
        least: c.least,
        objectives: vec![Objective { id: format!("{LACS_ID}_Objective"), name: "Earn the Light Arrows".to_string(), tasks: vec![Task::Counter { done: c.done, text: c.text }, visit] }],
    })
}

fn medallion(m: &str) -> Objective {
    let task: Task = Task::Left { done: medal(m), text: format!("Find the {m} Medallion") };
    Objective { id: format!("{BRIDGE_ID}_{m}"), name: format!("{m} Medallion"), tasks: vec![task] }
}

fn rainbow_bridge(g: Goal) -> Res<Quest> {
    let c: Count = count(BRIDGE, g)?;
    let done_override: Option<Rule> = rule(c.done.clone());
    let (description, objectives): (String, Vec<Objective>) = if matches!(g, Goal::Medallions(_)) {
        (format!("{SAGES_BODY}\n{}", c.text), MEDALS.iter().map(|m| medallion(m)).collect())
    } else {
        let task: Task = Task::Counter { done: c.done, text: c.text };
        (BRIDGE_BODY.to_string(), vec![Objective { id: format!("{BRIDGE_ID}_Objective"), name: "Build the Bridge".to_string(), tasks: vec![task] }])
    };
    Ok(Quest { id: BRIDGE_ID.to_string(), name: "Rainbow Bridge".to_string(), description, intro: false, heading_override: None, done_override, tally: c.tally, any: Vec::new(), least: c.least, objectives })
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let on = |g: Option<Goal>| -> Option<Goal> { g.filter(|g| g.n() > 0) };
    let lacs: Option<Quest> = on(p.lacs).map(light_arrows).transpose()?;
    let bridge: Option<Quest> = on(p.bridge).map(rainbow_bridge).transpose()?;
    Ok(lacs.into_iter().chain(bridge).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::hash_name;
    use crate::key_log::added_hashes;
    use crate::key_log::card::{Card, Kind, Line, ALWAYS, NEVER};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;
    use crate::settings::{Settings, Value};

    const TEMPLE: &str = "Someone waits for you in the Temple of Time.\nReturn there once you hold all that is needed.";
    const PLAYED: &str = "HavePlayedEvent.Dm_TimeTemple_0130";
    const SIX: [&str; 6] = ["IsGet.Item_Medal_Fire", "IsGet.Item_Medal_Forest", "IsGet.Item_Medal_Light", "IsGet.Item_Medal_Shadow", "IsGet.Item_Medal_Spirit", "IsGet.Item_Medal_Water"];
    const STONES: [&str; 3] = ["IsGet.Item_Stone_Fire", "IsGet.Item_Stone_Forest", "IsGet.Item_Stone_Water"];

    fn plan(sets: &[(&str, Value)]) -> Plan {
        let mut s: Settings = Settings::default();
        for (k, v) in sets {
            s.set(k, v.clone()).unwrap();
        }
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        Plan { lacs: p.lacs, bridge: p.rainbow, ..Plan::default() }
    }

    fn made(p: &Plan) -> Vec<Card> {
        lower(&quests(p).unwrap()).unwrap()
    }

    fn one(sets: &[(&str, Value)]) -> Card {
        let v: Vec<Card> = made(&plan(sets));
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        c.clone()
    }

    fn wants(flag: &str) -> Option<Rule> {
        Rule::all([(flag.to_string(), true)])
    }

    fn check_tally(c: &Card, name: &str, flags: &[&str], goal: u16) {
        let t: &Tally = c.tally.as_ref().unwrap();
        let mut got: Vec<&str> = t.flags.iter().map(String::as_str).collect();
        got.sort();
        assert_eq!((t.name.as_str(), got.as_slice(), t.goal), (name, flags, Some(goal)));
        assert!(c.least.is_empty());
    }

    fn check_pieces(c: &Card, name: &str, goal: u16) {
        assert_eq!((c.tally.as_ref(), &c.least), (None, &vec![AtLeast::new(name, "OOTRR_TriforcePieceNum", goal)]));
    }

    fn check_lacs(c: &Card, line: String) {
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str()), ("OOTRR_LightArrows", Kind::Single, "Light Arrows"));
        assert_eq!((c.body.as_str(), c.heading.as_str()), (TEMPLE, "Earn the Light Arrows"));
        assert_eq!(c.lines, [Line::Shown(line), Line::Left { done: PLAYED.to_string(), text: "Visit the Temple of Time".to_string() }]);
        assert_eq!(c.gates(), [NEVER, PLAYED, ALWAYS, ALWAYS, ALWAYS]);
        assert_eq!(c.done, wants(PLAYED));
    }

    #[test]
    fn feat_light_arrows_counts_medallions_and_is_done_with_the_scene() {
        let c: Card = one(&[("shuffle_ganon_bosskey", Value::s("lacs_medallions")), ("lacs_medallions", Value::Int(4))]);
        check_lacs(&c, format!("Medallions: {}/4", number_tag("OOTRR_Tally_LightArrows").unwrap()));
        check_tally(&c, "LightArrows", &SIX, 4);
    }

    #[test]
    fn feat_light_arrows_counts_stones_and_medallions_together() {
        let c: Card = one(&[("shuffle_ganon_bosskey", Value::s(crate::lacs_key::VALUE)), ("lacs_rewards", Value::Int(7))]);
        check_lacs(&c, format!("Stones and Medallions: {}/7", number_tag("OOTRR_Tally_LightArrows").unwrap()));
        check_tally(&c, "LightArrows", &[SIX.as_slice(), STONES.as_slice()].concat(), 7);
    }

    #[test]
    fn feat_light_arrows_counts_triforce_pieces_with_the_number_of_the_hunt() {
        let c: Card = one(&[("triforce_hunt", Value::Bool(true)), ("shuffle_ganon_bosskey", Value::s("lacs_triforce")), ("lacs_triforce", Value::Int(12))]);
        check_lacs(&c, format!("Triforce Pieces: {}/12", number_tag("OOTRR_TriforcePieceNum").unwrap()));
        check_pieces(&c, "OOTRR_Pieces_LightArrows_Goal_Exp", 12);
    }

    #[test]
    fn feat_a_medallion_bridge_has_six_objectives_and_is_done_at_its_own_count() {
        for n in [6, 4] {
            let v: Vec<Card> = made(&plan(&[("bridge", Value::s("medallions")), ("bridge_medallions", Value::Int(n))]));
            let body: String = format!("The power of the Sages builds a bridge to Ganon's Castle.\nMedallions: {}/{n}", number_tag("OOTRR_Tally_Bridge").unwrap());
            assert_eq!(v.len(), 7);
            assert!(v.iter().all(|c| c.body == body));
            assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_RainbowBridge", Kind::Header, "Rainbow Bridge", "Select an objective below."));
            assert_eq!(v[0].done, wants("OOTRR_Tally_Bridge_Goal_Exp"));
            check_tally(&v[0], "Bridge", &SIX, n as u16);
            for (c, m) in v[1..].iter().zip(["Forest", "Fire", "Water", "Spirit", "Shadow", "Light"]) {
                let (title, flag): (String, String) = (format!("{m} Medallion"), format!("IsGet.Item_Medal_{m}"));
                assert_eq!((c.kind, &c.title, &c.heading), (Kind::Child, &title, &title));
                assert_eq!(c.lines, [Line::Left { done: flag.clone(), text: format!("Find the {m} Medallion") }]);
                assert_eq!(c.done, wants(&flag));
            }
        }
    }

    fn check_bridge(c: &Card, line: String, done: &str) {
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str()), ("OOTRR_RainbowBridge", Kind::Single, "Rainbow Bridge"));
        assert_eq!((c.body.as_str(), c.heading.as_str()), ("A bridge of light leads to Ganon's Castle.\nGather what is needed to make it appear.", "Build the Bridge"));
        assert_eq!((c.lines.as_slice(), &c.done), ([Line::Shown(line)].as_slice(), &wants(done)));
    }

    #[test]
    fn feat_a_rewards_bridge_counts_stones_and_medallions_together() {
        let c: Card = one(&[("bridge", Value::s("dungeons")), ("bridge_rewards", Value::Int(5))]);
        check_bridge(&c, format!("Stones and Medallions: {}/5", number_tag("OOTRR_Tally_Bridge").unwrap()), "OOTRR_Tally_Bridge_Goal_Exp");
        check_tally(&c, "Bridge", &[SIX.as_slice(), STONES.as_slice()].concat(), 5);
    }

    #[test]
    fn feat_a_triforce_bridge_counts_pieces_up_to_its_own_number() {
        let c: Card = one(&[("triforce_hunt", Value::Bool(true)), ("bridge", Value::s("triforce")), ("bridge_triforce", Value::Int(15))]);
        check_bridge(&c, format!("Triforce Pieces: {}/15", number_tag("OOTRR_TriforcePieceNum").unwrap()), "OOTRR_Pieces_Bridge_Goal_Exp");
        check_pieces(&c, "OOTRR_Pieces_Bridge_Goal_Exp", 15);
    }

    #[test]
    fn an_open_a_vanilla_and_a_zero_bridge_and_a_key_off_the_scene_add_no_card_or_flag() {
        let zero = |kind: &'static str, n: &'static str| -> Vec<(&'static str, Value)> { vec![("bridge", Value::s(kind)), (n, Value::Int(0))] };
        let offs: [Vec<(&str, Value)>; 4] = [vec![("bridge", Value::s("open"))], vec![("bridge", Value::s("vanilla"))], zero("medallions", "bridge_medallions"), zero("dungeons", "bridge_rewards")];
        let mut plans: Vec<Plan> = offs.iter().map(|s| plan(s)).collect();
        plans.push(Plan { bridge: Some(Goal::TriforceBridge(0)), lacs: Some(Goal::TriforceLacs(0)), ..Plan::default() });
        for p in plans {
            assert!(quests(&p).unwrap().is_empty(), "{p:?}");
            let v: Vec<Card> = cards(&p).unwrap();
            assert!(!v.iter().any(|c| c.id.contains("Bridge") || c.id.contains("LightArrows")), "{p:?}");
            let added: Vec<u32> = added_hashes(&v);
            for name in ["Step_OOTRR_RainbowBridge", "Step_OOTRR_LightArrows", "OOTRR_Tally_Bridge", "OOTRR_Tally_LightArrows", "OOTRR_Pieces_Bridge_Goal_Exp"] {
                assert!(!added.contains(&hash_name(name)), "{name}");
            }
        }
    }
}
