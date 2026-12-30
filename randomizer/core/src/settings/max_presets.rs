use super::model::Schema;
use super::presets::Preset;
use super::score_rows::{best, best_of_both, settled};
use super::{Settings, Value, Vals, schema, scores};
use crate::error::Res;

fn preset(id: &str, name: &str, tip: &str, order: i64, held: &Vals) -> Res<Preset> {
    let sch: &Schema = schema();
    let s: Settings = settled(sch, held)?;
    crate::slice::support::plan(&s)?;
    let vals: &Vals = s.values();
    let plain: Settings = Settings::default();
    let moved = |d: &&super::Setting| sch.enabled(d, vals) && vals.get(&d.id) != plain.get(&d.id);
    let values: Vec<(String, Value)> = sch.settings.iter().filter(moved).filter_map(|d| Some((d.id.clone(), vals.get(&d.id)?.clone()))).collect();
    Ok(Preset { id: id.to_string(), name: name.to_string(), tip: tip.to_string(), order, values, hints: Default::default() })
}

pub fn make() -> Res<Vec<Preset>> {
    let top = |weight: [i64; 2]| best(schema(), scores::table(), weight);
    Ok(vec![
        preset("max_rando", "Max Rando", "The highest Randomness.", 60, &top([1, 0]))?,
        preset("max_difficulty", "Max Difficulty", "The highest Difficulty. Link starts with one heart and any hit kills him.", 70, &top([0, 1]))?,
        preset("max_rando_and_difficulty", "Max Rando and Max Difficulty", "The highest Randomness and Difficulty together. Link starts with one heart and any hit kills him.", 80, &best_of_both(schema(), scores::table()))?,
    ])
}

#[cfg(test)]
mod tests {
    use super::super::presets::builtin;
    use super::*;

    #[test]
    fn the_shipped_max_presets_are_the_ones_the_scores_give() {
        let shipped: Vec<Preset> = builtin().unwrap();
        for p in make().unwrap() {
            let have: &Preset = shipped.iter().find(|x| x.id == p.id).unwrap();
            assert!(*have == p, "{} is out of date. Run: ootrr max-presets data/presets", p.id);
        }
    }

    #[test]
    fn each_max_preset_reaches_the_top_of_its_own_score() {
        let of = |p: &Preset| scores::totals(p.apply(&Settings::default()).unwrap().values(), false);
        let ps: Vec<Preset> = make().unwrap();
        let top: u16 = scores::TOP as u16;
        assert_eq!((of(&ps[0]).0, of(&ps[1]).1), (top, top));
        assert_eq!(of(&ps[2]), (top, top));
        for p in &ps {
            assert!(!p.values.iter().any(|(k, _)| k == crate::slice::no_logic::SETTING), "{} uses no_logic", p.id);
        }
    }

    #[test]
    fn bug_max_presets_generate_fast_on_previously_timing_out_seeds() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let all: Vec<Preset> = builtin().unwrap();
        let o: crate::slice::generate::GenOpts = crate::slice::generate::GenOpts { limit: Some(std::time::Duration::from_secs(15)), ..Default::default() };
        for id in ["max_rando", "max_difficulty", "max_rando_and_difficulty"] {
            let p: &Preset = all.iter().find(|x| x.id == id).unwrap();
            let s: Settings = p.apply(&Settings::default()).unwrap();
            for seed in ["1", "2", "10", "12", "15", "12345", "Kokiri Forest"] {
                crate::slice::generate::generate_data(&d, &s, seed, &o).unwrap_or_else(|e| panic!("{id} / {seed}: {e}"));
            }
        }
    }
}
