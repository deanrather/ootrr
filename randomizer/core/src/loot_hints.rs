use crate::chest_size::SETTING;
use crate::key_items::KeySet as Ks;
use crate::murmur::murmur3_32;
use crate::settings::{Settings, Value};

pub const HIDDEN: &str = "hidden";
pub const RANDOM: &str = "random";
pub const HELPFUL: &str = "helpful";
pub const ONE_IN: u32 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HintMode {
    Hidden,
    #[default]
    Random,
    Helpful,
}

impl HintMode {
    pub fn of(id: &str) -> Option<HintMode> {
        match id {
            HIDDEN => Some(HintMode::Hidden),
            RANDOM => Some(HintMode::Random),
            HELPFUL => Some(HintMode::Helpful),
            _ => None,
        }
    }

    pub fn read(s: &Settings, bad: &mut Vec<String>) -> HintMode {
        match s.text(SETTING) {
            Ok(id) => HintMode::of(id).unwrap_or_else(|| {
                bad.push(format!("{SETTING} has no choice {id}"));
                HintMode::default()
            }),
            Err(e) => {
                bad.push(e.to_string());
                HintMode::default()
            }
        }
    }

    pub fn sizes(self) -> bool {
        self != HintMode::Random
    }
}

pub fn show_key(mode: HintMode, keys: &Ks, seed: &str, loc: &str) -> bool {
    match mode {
        HintMode::Hidden => false,
        HintMode::Random => murmur3_32(format!("loot look {seed} {loc}").as_bytes(), 0) % ONE_IN == 0,
        HintMode::Helpful => keys.is_required(loc),
    }
}

pub fn legacy(id: &str, v: Value) -> Value {
    match v {
        Value::Bool(on) if id == SETTING => Value::s(if on { HELPFUL } else { RANDOM }),
        v => v,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hints<'a> {
    pub mode: HintMode,
    pub keys: &'a Ks,
    pub seed: &'a str,
}

impl Hints<'_> {
    pub fn key(&self, loc: &str) -> bool {
        show_key(self.mode, self.keys, self.seed, loc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;
    use crate::settings::schema;
    use crate::slice::data::Data;

    fn keys(locs: &[&str]) -> Ks {
        Ks { route: locs.iter().map(|l| l.to_string()).collect(), ..Ks::default() }
    }

    #[test]
    fn feat_helpful_follows_the_required_items_and_hidden_never_shows_one() {
        let k: Ks = keys(&["A"]);
        assert!(show_key(HintMode::Helpful, &k, "s", "A") && !show_key(HintMode::Helpful, &k, "s", "B"));
        assert!(!show_key(HintMode::Hidden, &k, "s", "A") && !show_key(HintMode::Hidden, &k, "s", "B"));
    }

    #[test]
    fn feat_random_shows_one_in_five_from_the_seed_and_place_alone() {
        let d: Data = Data::load().unwrap();
        let locs: Vec<&str> = d.cat.locs.iter().chain(&d.pots.locs).map(|l| l.name.as_str()).collect();
        let every: Ks = keys(&locs);
        let none: Ks = Ks::default();
        let picks = |k: &Ks, seed: &str| -> Vec<bool> { locs.iter().map(|l| show_key(HintMode::Random, k, seed, l)).collect() };
        for seed in ["one", "two", "three"] {
            let v: Vec<bool> = picks(&none, seed);
            assert_eq!(v, picks(&every, seed), "{seed}: the items change nothing");
            let share: f64 = v.iter().filter(|x| **x).count() as f64 / v.len() as f64;
            println!("{seed}: {share:.3} of {} places", v.len());
            assert!((0.16..0.24).contains(&share), "{seed}: {share}");
        }
        assert_ne!(picks(&none, "one"), picks(&none, "two"));
    }

    #[test]
    fn feat_an_old_on_reads_as_helpful_and_an_old_off_as_random() {
        assert_eq!(legacy(SETTING, Value::Bool(true)), Value::s(HELPFUL));
        assert_eq!(legacy(SETTING, Value::Bool(false)), Value::s(RANDOM));
        assert_eq!(legacy("skip_intro", Value::Bool(true)), Value::Bool(true));
        for (old, want) in [(true, HintMode::Helpful), (false, HintMode::Random)] {
            let j: Json = Json::obj().with(SETTING, old.into());
            let (v, _): (crate::settings::Vals, Vec<String>) = schema().from_json(&j).unwrap();
            let id: Json = v.get(SETTING).unwrap().to_json();
            assert_eq!(id.as_str().and_then(HintMode::of), Some(want));
        }
        let wire = |id: &str| -> Option<usize> { schema().get(SETTING).unwrap().choice_wire(id) };
        assert_eq!([wire(RANDOM), wire(HELPFUL), wire(HIDDEN)], [Some(0), Some(1), Some(2)], "a stored toggle byte keeps its meaning");
        let mut s: Settings = Settings::default();
        assert_eq!(HintMode::read(&s, &mut Vec::new()), HintMode::Random);
        for id in [HIDDEN, RANDOM, HELPFUL] {
            s.set(SETTING, Value::s(id)).unwrap();
            let back: Settings = Settings::decode(&s.encode().unwrap()).unwrap().settings;
            assert_eq!(Some(HintMode::read(&back, &mut Vec::new())), HintMode::of(id));
        }
    }
}
