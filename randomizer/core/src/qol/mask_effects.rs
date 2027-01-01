use crate::ainb::build::{Spec, QUERY};
use crate::ainb::Ainb;
use crate::difficulty::battle_bgm::THEME;
use crate::difficulty::flows::{BOSS_FLAG, MINIBOSS_BGM};
use crate::error::Res;
use crate::qol::bunny::{Mode, WORN};
use crate::settings::Setting;

pub const NUM: u16 = 774;
pub const SETTING: &str = "mask_effects";
pub const LABEL: &str = "Mask effects";
pub const TIP: &str = "Wearing a mask grants a unique ability, starting with out-of-combat Bunny Hood speed.";
pub const NOTE_SPEED: &str = "Wearing the Bunny Hood out of combat makes Link run 1.5 times as fast. Leevers and Moblins now start the battle music.";
pub const NOTE_JUMP: &str = "Wearing the Bunny Hood out of combat makes Link run 1.5 times as fast and jump 1.5 times as far. Leevers and Moblins now start the battle music.";
pub const HEAP_EXTRA: i32 = 0x40000;

pub const HEAD: &str = "QueryEquipmentUserGetStaticEquipmentGameActorLink";
pub const IS_ACTOR: &str = "QueryCheckActorFileName";
pub const GET_BOOL: &str = "QueryGetNonStructGameDataBool";
pub const ACTIVE_BGM: &str = "QuerySoundIsActiveBgm";
pub const EITHER: &str = "QueryLogicalDisjunction";
pub const BOTH: &str = "QueryLogicalConjunction";
pub const NOT: &str = "QueryInvertBool";

const LINK: &str = "game::actor::ActorLinkBase";
const S32: usize = 0;
const BOOL: usize = 1;
const STR: usize = 3;

pub fn setting() -> Setting {
    Setting::toggle(NUM, SETTING, "world", LABEL, false).tip(TIP)
}

pub fn hood(m: Mode) -> Mode {
    match m {
        Mode::Jump => Mode::Jump,
        Mode::Off | Mode::Speed => Mode::Speed,
    }
}

pub fn note(m: Mode) -> &'static str {
    match hood(m) {
        Mode::Jump => NOTE_JUMP,
        Mode::Off | Mode::Speed => NOTE_SPEED,
    }
}

fn text(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn join(a: &mut Ainb, name: &str, seed: &str, x: usize, y: usize) -> Res<usize> {
    a.add_node(&Spec::query(name, seed).linked(BOOL, "ValueA", x, 0).linked(BOOL, "ValueB", y, 0).out(BOOL, "Result"))
}

fn flag(a: &mut Ainb, name: &str, seed: &str) -> Res<usize> {
    let key: Vec<u8> = text(a, name);
    let mut get: Spec = Spec::node(GET_BOOL, seed)
        .prop(BOOL, "DispError", vec![0; 4])
        .prop(BOOL, "OutputOnlyOnEnter", vec![0; 4])
        .constant(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
        .constant(BOOL, "IsDirect", vec![0; 4])
        .constant(STR, "GameDataFullName", key)
        .out(BOOL, "Value");
    get.role = QUERY;
    a.add_node(&get)
}

fn playing(a: &mut Ainb, bgm: &str, seed: &str) -> Res<usize> {
    let name: Vec<u8> = text(a, bgm);
    a.add_node(&Spec::query(ACTIVE_BGM, seed).constant(STR, "BgmName", name).out(BOOL, "IsPlaying"))
}

pub fn add_mask_worn_check(a: &mut Ainb, mask_actor: &str, seed_prefix: &str) -> Res<usize> {
    let s1: String = format!("{seed_prefix} head");
    let s2: String = format!("{seed_prefix} check");
    let head: usize = a.add_node(&Spec::query(HEAD, &s1).constant(S32, "Slot", vec![0; 4]).out_ptr("Actor", LINK))?;
    let name: Vec<u8> = text(a, mask_actor);
    let check: usize = a.add_node(&Spec::query(IS_ACTOR, &s2).constant(STR, "ActorFileName", name).linked_ptr("Actor", LINK, head).out(BOOL, "Bool"))?;
    let worn: usize = flag(a, WORN, &format!("{seed_prefix} worn"))?;
    join(a, BOTH, &format!("{seed_prefix} mask worn"), check, worn)
}

pub fn add_calm_gate(a: &mut Ainb, seed_prefix: &str) -> Res<usize> {
    let fight: usize = playing(a, THEME, &format!("{seed_prefix} fight"))?;
    let miniboss: usize = playing(a, MINIBOSS_BGM, &format!("{seed_prefix} miniboss"))?;
    let boss: usize = flag(a, BOSS_FLAG, &format!("{seed_prefix} boss"))?;
    let music: usize = join(a, EITHER, &format!("{seed_prefix} music"), fight, miniboss)?;
    let combat: usize = join(a, EITHER, &format!("{seed_prefix} combat"), music, boss)?;
    a.add_node(&Spec::query(NOT, &format!("{seed_prefix} calm")).linked(BOOL, "Bool", combat, 0).out(BOOL, "Bool"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::audit;
    use crate::byml::Byml;
    use crate::difficulty;
    use crate::qol::{self, bunny};
    use crate::romfs::Romfs;
    use crate::sarc::{self, Entry};
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::staging::Out;

    fn with(rows: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in rows {
            s.set(k, v.clone()).unwrap();
        }
        s
    }

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn source(a: &Ainb, node: usize, pin: &str) -> usize {
        usize::try_from(a.input(BOOL, a.find_in(node, BOOL, pin).unwrap()).unwrap().src).unwrap()
    }

    fn is_rate(a: &Ainb, node: usize) -> bool {
        a.find_in(node, 2, "A").and_then(|g| a.input(2, g)).is_some_and(|x| x.src == -1 && x.val[..4] == bunny::RATE.to_le_bytes())
    }

    #[test]
    fn the_toggle_is_read_and_picks_the_hood_mode() {
        let mut bad: Vec<String> = Vec::new();
        assert!(!qol::read(&Settings::default(), &mut bad).mask_effects);
        assert!(!difficulty::read(&Settings::default(), &mut bad).battle_bgm);
        let on: Settings = with(&[(SETTING, Value::Bool(true))]);
        let o: qol::Opts = qol::read(&on, &mut bad);
        assert!(o.mask_effects && o.any());
        assert!(o.notes().contains(&NOTE_SPEED.to_string()));
        let d: difficulty::Opts = difficulty::read(&on, &mut bad);
        assert!(d.battle_bgm && d.packs() && !d.no_bottles);
        assert!(bad.is_empty());
        assert_eq!([Mode::Off, Mode::Speed, Mode::Jump].map(hood), [Mode::Speed, Mode::Speed, Mode::Jump]);
    }

    #[test]
    fn mask_effects_never_move_an_item() {
        let d: Data = Data::load().unwrap();
        for seed in ["mask a", "mask b", "mask c"] {
            let off: Generated = generate_data(&d, &Settings::default(), seed, &GenOpts::default()).unwrap();
            let on: Generated = generate_data(&d, &with(&[(SETTING, Value::Bool(true))]), seed, &GenOpts::default()).unwrap();
            assert_eq!(off.seed_file.placements, on.seed_file.placements, "{seed}");
            assert_eq!(off.seed_file.enemies, on.seed_file.enemies, "{seed}");
        }
    }

    #[test]
    fn the_hood_runs_fast_only_while_worn_and_calm() {
        let Some(mut rf) = game() else { return };
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, bunny: Mode::Jump, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            for s in [bunny::WALK, bunny::JUMP] {
                let a: Ainb = Ainb::parse(&sarc::get(&es, s.file).unwrap().data).unwrap();
                assert!(audit(&a).is_empty(), "{} {actor}", s.file);
                let rate: usize = a.find_els("QuerySelectF32ByBool").into_iter().find(|i| is_rate(&a, *i)).unwrap();
                let gate: usize = source(&a, rate, "Bool");
                assert_eq!(a.el_name(gate), BOTH);
                let worn: usize = source(&a, gate, "ValueA");
                let calm: usize = source(&a, gate, "ValueB");
                assert_eq!((a.el_name(worn), a.el_name(calm)), (BOTH, NOT));
                assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(bunny::MASK));
                assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
                let combat: usize = source(&a, calm, "Bool");
                let music: usize = source(&a, combat, "ValueA");
                assert_eq!((a.el_name(combat), a.el_name(music)), (EITHER, EITHER));
                assert_eq!(a.in_str(source(&a, combat, "ValueB"), "GameDataFullName"), Some("IsBossBattle"));
                assert_eq!(a.in_str(source(&a, music, "ValueA"), "BgmName"), Some("BGM_EnemyBattle"));
                assert_eq!(a.in_str(source(&a, music, "ValueB"), "BgmName"), Some("BGM_MiddleBoss"));
                assert!(bunny::patch_graph_gated(&sarc::get(&es, s.file).unwrap().data, &s, true).is_err(), "a second patch is refused");
            }
        }
        let table: Byml = rf.read_byml(bunny::ACTOR_INFO).unwrap();
        let info: &Out = outs.iter().find(|x| x.path == bunny::ACTOR_INFO).unwrap();
        let grown: Byml = Byml::parse(&rf.zs.decompress(&info.z).unwrap()).unwrap();
        for (_, actor) in bunny::PACKS {
            assert_eq!(bunny::heap_of(&grown, actor), Some(bunny::heap_of(&table, actor).unwrap() + HEAP_EXTRA), "{actor}");
        }
    }

    #[test]
    fn mask_effects_and_no_bottles_make_the_same_battle_music_edit() {
        let Some(mut rf) = game() else { return };
        for name in ["Enemy_Leever", "Enemy_Moblin"] {
            let raw: Vec<u8> = rf.read_zs(&format!("Pack/Actor/{name}.pack.zs")).unwrap();
            let edit = |no_bottles: bool, battle_bgm: bool| -> Option<Vec<u8>> { difficulty::edit_pack(&raw, &difficulty::Opts { no_bottles, battle_bgm, ..difficulty::Opts::default() }).unwrap() };
            let bottles: Option<Vec<u8>> = edit(true, false);
            assert!(bottles.is_some(), "{name}");
            assert_eq!(edit(false, true), bottles, "{name}");
            assert_eq!(edit(true, true), bottles, "{name}");
            assert_eq!(edit(false, false), None, "{name}");
        }
    }

    #[test]
    fn battle_music_has_to_stay_on() {
        use crate::difficulty::battle_bgm::refusal;
        assert_eq!(refusal(&Settings::default()), None);
        assert!(refusal(&with(&[(SETTING, Value::Bool(true))])).unwrap().contains(LABEL));
        assert!(refusal(&with(&[(difficulty::NO_BOTTLES, Value::Bool(true))])).unwrap().contains("No bottles in combat"));
    }
}
