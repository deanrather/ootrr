use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::card::{number_tag, Rule};
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::skull_dad::{REWARDS, TOKENS};

const ID: &str = "OOTRR_SkulltulasCurse";

pub fn quests(_: &Plan) -> Res<Vec<Quest>> {
    let hide = |w: &[(i32, &str)]| -> AnyOf { AnyOf { unset: vec![w[0].1.to_string()], ..AnyOf::new(&format!("OOTRR_SkullHide{}_Exp", w[1].0), &[w[1].1]) } };
    let any: Vec<AnyOf> = REWARDS.windows(2).map(hide).collect();
    let gates: Vec<String> = [REWARDS[0].1.to_string()].into_iter().chain(any.iter().map(|a| a.name.clone())).collect();
    let tasks: Vec<Task> = REWARDS.iter().zip(gates).map(|((n, _), done)| Task::Left { done, text: format!("Claim the reward for {n} Tokens") }).collect();
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Skulltula's Curse".to_string(),
        description: "A family in Kakariko Village suffers under a dark curse.\nGold Skulltula Tokens are the only way to break it.".to_string(),
        heading: None,
        intro: false,
        unlock: Some("GatheringTokenGold_FirstTalk".to_string()),
        done_override: Rule::all(REWARDS.map(|(_, f)| (f.to_string(), true))),
        tallies: Vec::new(),
        any,
        least: Vec::new(),
        objectives: vec![Objective { id: format!("{ID}_Objective"), name: format!("Tokens: {} of 100", number_tag(TOKENS)?), heading: None, tasks }],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bool_exp::{tok, OP_BOOL, OP_NOT, OP_OR};
    use crate::byml::Node;
    use crate::flags::hash_name;
    use crate::key_log::card::{Card, Kind, Slot};
    use crate::key_log::quest::lower;

    const COUNT: &str = "PouchData.Item_Token_Gold.StockNum";
    const WANT: [(&str, &str); 5] = [
        ("KakarikoVillage_GatheringTokenGold_GetReward10", "Claim the reward for 10 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward20", "Claim the reward for 20 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward30", "Claim the reward for 30 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward40", "Claim the reward for 40 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward50", "Claim the reward for 50 Tokens"),
    ];

    #[test]
    fn feat_skulltulas_curse_counts_tokens_and_is_done_with_the_five_rewards() {
        let v: Vec<Card> = lower(&quests(&Plan::default()).unwrap()).unwrap();
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.intro), ("OOTRR_SkulltulasCurse", Kind::Single, "Skulltula's Curse", false));
        assert_eq!(c.body, "A family in Kakariko Village suffers under a dark curse.\nGold Skulltula Tokens are the only way to break it.");
        assert_eq!(c.unlock.as_deref(), Some("GatheringTokenGold_FirstTalk"));
        assert_eq!(c.heading, format!("Tokens: {} of 100", number_tag(COUNT).unwrap()));
        assert_eq!(c.ints().unwrap(), [COUNT]);
        let gates: [&str; 5] = [WANT[0].0, "OOTRR_SkullHide20_Exp", "OOTRR_SkullHide30_Exp", "OOTRR_SkullHide40_Exp", "OOTRR_SkullHide50_Exp"];
        let slots: Vec<Slot> = gates.iter().zip(WANT).map(|(g, (_, t))| Slot { gate: g.to_string(), text: t.to_string() }).collect();
        assert!(c.shows_false());
        assert_eq!((c.slots(), c.gates()), (slots, gates.map(str::to_string).to_vec()));
        assert_eq!(c.done, Rule::all(WANT.map(|(f, _)| (f.to_string(), true))));
    }

    fn truth(c: &Card, gate: &str, set: &[&str]) -> bool {
        let Some((_, terms)) = c.exps().into_iter().find(|(n, _)| n == gate) else { return set.contains(&gate) };
        let mut st: Vec<bool> = Vec::new();
        for t in terms {
            if t == tok(OP_NOT, None) {
                let a: bool = st.pop().unwrap();
                st.push(!a);
            } else if t == tok(OP_OR, None) {
                let (a, b): (bool, bool) = (st.pop().unwrap(), st.pop().unwrap());
                st.push(a || b);
            } else {
                let read = |f: &str| -> Node { tok(OP_BOOL, Some(u64::from(hash_name(f)))) };
                assert!(WANT.iter().any(|(f, _)| t == read(f)), "{t:?}");
                st.push(set.iter().any(|f| t == read(f)));
            }
        }
        assert_eq!(st.len(), 1, "{gate}");
        st[0]
    }

    #[test]
    fn feat_only_the_next_unclaimed_reward_has_a_line() {
        let v: Vec<Card> = lower(&quests(&Plan::default()).unwrap()).unwrap();
        let flags: [&str; 5] = WANT.map(|w| w.0);
        for claimed in 0..=flags.len() {
            let shown: Vec<String> = v[0].slots().into_iter().filter(|s| !truth(&v[0], &s.gate, &flags[..claimed])).map(|s| s.text).collect();
            let want: Vec<&str> = WANT.iter().skip(claimed).take(1).map(|w| w.1).collect();
            assert_eq!(shown, want, "{claimed} claimed");
        }
    }
}
