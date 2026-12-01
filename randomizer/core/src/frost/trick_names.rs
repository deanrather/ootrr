use std::borrow::Cow;

use crate::error::Res;
use crate::settings::seed::SeedFile;

pub const NUM: u16 = 702;
pub const SETTING: &str = "ice_trap_trick_names";
pub const IDENTICAL: &str = "identical";
pub const SIMILAR: &str = "similar";

pub fn seen(s: &SeedFile) -> Res<Cow<'_, SeedFile>> {
    if s.cold.is_empty() || s.settings()?.settings.text(SETTING)? != IDENTICAL {
        return Ok(Cow::Borrowed(s));
    }
    let mut out: SeedFile = s.clone();
    out.cold.clear();
    Ok(Cow::Owned(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::{self, Hint};
    use crate::npc_hints as npc;
    use crate::settings::presets::Preset;
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    const OLD: &str = "OOTRR1-EYAQCJYBAEUQCAJTAEAU4AICNEAQBBYBAEAMYAIBAHGQCAIM5HUA";

    fn traps(v: Option<&str>) -> Settings {
        let mut s: Settings = Settings::default();
        s.set(crate::frost::SETTING, Value::Bool(true)).unwrap();
        s.set("gossip_hints", Value::Bool(true)).unwrap();
        if let Some(v) = v {
            s.set(SETTING, Value::s(v)).unwrap();
        }
        s
    }

    fn prepared(s: &Settings) -> SeedFile {
        let l: &str = "Graveyard Dampe Race Hookshot Chest";
        let placed: std::collections::BTreeMap<String, String> = [(l, "Kokiri Sword"), ("KF Kokiri Sword Chest", "Bombs (5)")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let mut out: SeedFile = SeedFile::new("trick names", s, "game", placed).unwrap();
        out.cold.insert(l.to_string());
        out
    }

    #[test]
    fn the_setting_has_two_values_defaults_to_similar_and_needs_ice_traps() {
        let x: &crate::settings::Setting = crate::settings::schema().get(SETTING).unwrap();
        assert_eq!(x.num, NUM);
        assert_eq!(x.choices.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [IDENTICAL, SIMILAR]);
        assert_eq!(x.default, Value::s(SIMILAR));
        let mut s: Settings = Settings::default();
        s.normalize();
        assert!(!s.is_enabled(SETTING));
        assert!(traps(None).is_enabled(SETTING));
    }

    #[test]
    fn an_old_settings_string_takes_similar_and_the_strings_stay() {
        let s: Settings = Settings::decode(OLD).unwrap().settings;
        assert!(s.flag(crate::frost::SETTING).unwrap() && s.flag("gossip_hints").unwrap());
        assert_eq!(s.text(SETTING).unwrap(), SIMILAR);
        assert_eq!(traps(None).encode().unwrap(), OLD);
        assert_eq!(traps(Some(SIMILAR)).encode().unwrap(), OLD);
        let t: String = traps(Some(IDENTICAL)).encode().unwrap();
        assert_ne!(t, OLD);
        assert_eq!(Settings::decode(&t).unwrap().settings.text(SETTING).unwrap(), IDENTICAL);
        let mut off: Settings = Settings::default();
        off.set(SETTING, Value::s(IDENTICAL)).unwrap();
        assert_eq!(off.encode().unwrap(), Settings::default().encode().unwrap());
    }

    #[test]
    fn only_identical_stones_name_a_trap_as_a_real_item() {
        let d: Data = Data::load().unwrap();
        let x: Preset = crate::settings::presets::builtin().unwrap().into_iter().find(|p| p.id == "races").unwrap();
        let mut n: [usize; 2] = [0, 0];
        for (j, v) in [IDENTICAL, SIMILAR].into_iter().enumerate() {
            let mut s: Settings = x.apply(&Settings::default()).unwrap();
            s.set(SETTING, Value::s(v)).unwrap();
            for k in ["play-de63ea123b", "hint count 0", "hint count 1", "hint count 2"] {
                let g: Generated = generate_data(&d, &s, k, &GenOpts { extras: true, ..GenOpts::default() }).unwrap();
                let p: SeedFile = crate::frost::prepare(&g.seed_file).unwrap().0;
                let named = |h: &Hint| d.items.iter().any(|i| hints::item_text(&i.name) == h.item);
                let real = |h: &Hint| {
                    p.placements.iter().any(|(l, i)| !p.cold.contains(l) && hints::item_text(i) == h.item && hints::area_of(&d, l).as_ref() == Some(&h.place))
                };
                n[j] += hints::candidates(&d, &seen(&p).unwrap()).iter().filter(|h| named(h) && !real(h)).count();
            }
        }
        println!("possible stone hints that are false over 4 seeds: Identical {}, Similar {}", n[0], n[1]);
        assert!(n[0] > 0 && n[1] == 0, "{n:?}");
    }

    #[test]
    fn identical_hints_read_a_trap_as_the_real_item_and_similar_ones_do_not() {
        let d: Data = Data::load().unwrap();
        let o: npc::Opts = npc::Opts { on: [npc::Kind::Mido].into_iter().collect() };
        let l: &str = "Graveyard Dampe Race Hookshot Chest";
        let stone = |s: &SeedFile| -> Vec<Hint> { hints::candidates(&d, s).into_iter().filter(|h| h.item.starts_with("the ")).collect() };

        let a: SeedFile = prepared(&traps(Some(IDENTICAL)));
        let v: Cow<'_, SeedFile> = seen(&a).unwrap();
        assert!(v.cold.is_empty());
        assert_eq!(v.placements, a.placements);
        assert_eq!(stone(&v)[0].item, "the Kokiri Sword");
        assert_eq!(npc::where_is(&d, &v, "Kokiri Sword").as_deref(), Some(l));
        assert!(npc::edits(&d, &v, &o).iter().any(|e| e.kind == npc::Kind::Mido));
        assert!(!a.cold.is_empty());

        let b: SeedFile = prepared(&traps(None));
        let v: Cow<'_, SeedFile> = seen(&b).unwrap();
        assert_eq!(v.cold, b.cold);
        assert_ne!(stone(&v)[0].item, "the Kokiri Sword");
        assert_ne!(npc::where_is(&d, &v, "Kokiri Sword").as_deref(), Some(l));
        assert!(npc::edits(&d, &v, &o).iter().all(|e| e.kind != npc::Kind::Mido));
    }
}
