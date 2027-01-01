use crate::ageless::utility::selector;
use crate::ainb::build::{Spec, QUERY};
use crate::ainb::graft::clone_leaf;
use crate::ainb::{audit, Ainb};
use crate::difficulty::battle_bgm::THEME;
use crate::difficulty::flows::{BOSS_FLAG, MINIBOSS_BGM};
use crate::error::{Error as E, Res};
use crate::qol::bunny::{Mode, WORN};
use crate::sarc;
use crate::settings::Setting;

pub const NUM: u16 = 774;
pub const SETTING: &str = "mask_effects";
pub const LABEL: &str = "Mask effects";
pub const TIP: &str = "Wearing a mask grants a unique ability. Bunny Hood: run faster out of combat. Goron Mask: keep rolling while you run.";
pub const NOTE_SPEED: &str = "Wearing the Bunny Hood out of combat makes Link run 1.5 times as fast. Leevers and Moblins now start the battle music.";
pub const NOTE_JUMP: &str = "Wearing the Bunny Hood out of combat makes Link run 1.5 times as fast and jump 1.5 times as far. Leevers and Moblins now start the battle music.";
pub const NOTE_ROLL: &str = "Wearing the Goron Mask makes Link keep rolling while he runs.";
pub const HEAP_EXTRA: i32 = 0x40000;

pub const GORON: &str = "Armor_Child_Mask_Goron";
pub const WALK_SCHEDULER: &str = "AI/Player.scheduler.walk.module.ainb";
pub const WALK_SELECTOR: &str = "SelectorPlayerSchedulerWalk";
pub const SET_VERB: &str = "ExecuteBSASetActionVerb";
pub const WALK_VERB: i32 = 1;
pub const ROLL_VERB: i32 = 99;
pub const STICK: &str = "QueryPlayerCheckLeftStickLength";
pub const STICK_MIN: f32 = 0.75;
pub const SPEED: &str = "QueryPhysicsCctGetForwardSpeedMps";
pub const SPEED_MIN: f32 = 2.5;
pub const LESS: &str = "QueryMathLessF32";
pub const WALL: &str = "QueryPhysicsCctCheckWallHit";
pub const WALL_ANGLE: f32 = 70.0;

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
const F32: usize = 2;
const STR: usize = 3;
const VEC: usize = 4;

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

fn add_roll_gate(a: &mut Ainb, seed_prefix: &str) -> Res<usize> {
    let worn: usize = add_mask_worn_check(a, GORON, seed_prefix)?;
    let stick: usize = a.add_node(&Spec::query(STICK, &format!("{seed_prefix} stick")).constant(F32, "Threshold", STICK_MIN.to_le_bytes().to_vec()).out(BOOL, "Bool"))?;
    let speed: usize = a.add_node(&Spec::query(SPEED, &format!("{seed_prefix} speed")).out(F32, "SpeedMps"))?;
    let fast: usize = a.add_node(&Spec::query(LESS, &format!("{seed_prefix} fast")).constant(F32, "F32", SPEED_MIN.to_le_bytes().to_vec()).linked(F32, "F32Base", speed, 0).out(BOOL, "Bool"))?;
    let wall: usize = a.add_node(
        &Spec::query(WALL, &format!("{seed_prefix} wall"))
            .prop(F32, "WallAngleThreshold", WALL_ANGLE.to_le_bytes().to_vec())
            .out(BOOL, "IsHit")
            .spare(VEC, "ContactWallNormal")
            .spare(VEC, "ContactWallPoint"),
    )?;
    let open: usize = a.add_node(&Spec::query(NOT, &format!("{seed_prefix} open")).linked(BOOL, "Bool", wall, 0).out(BOOL, "Bool"))?;
    let running: usize = join(a, BOTH, &format!("{seed_prefix} running"), stick, fast)?;
    let free: usize = join(a, BOTH, &format!("{seed_prefix} free"), running, open)?;
    join(a, BOTH, &format!("{seed_prefix} gate"), worn, free)
}

fn branch(a: &Ainb, top: usize, name: &str, verb: i32) -> Res<(usize, usize)> {
    let b: usize = a.params[top].pl[2][1] as usize;
    let at: usize = a.params[top].group(2).iter().position(|p| a.pool.get(p.b) == Some(name)).ok_or_else(|| E::Msg(format!("goron mask: {WALK_SCHEDULER} has no {name} branch")))?;
    let el: usize = a.params[top].plugs[b + at].a as usize;
    if a.el_name(el) != SET_VERB || a.in_s32(el, "ActionVerb") != Some(verb) {
        return Err(E::Msg(format!("goron mask: the {name} branch no longer sets action {verb}")));
    }
    Ok((b + at, el))
}

pub fn roll_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let top: usize = match a.find_els(WALK_SELECTOR).as_slice() {
        [one] => *one,
        _ => return Err(E::Msg(format!("goron mask: {WALK_SCHEDULER} does not have exactly one {WALK_SELECTOR}"))),
    };
    let (plug, walk): (usize, usize) = branch(&a, top, "Walk", WALK_VERB)?;
    let (_, manual): (usize, usize) = branch(&a, top, "Rolling", ROLL_VERB)?;
    let prefix: &str = "ootrr goron mask";
    let gate: usize = add_roll_gate(&mut a, prefix)?;
    let roll: usize = clone_leaf(&mut a, manual, &format!("{prefix} roll"))?;
    let pick: usize = selector(&mut a, &format!("{prefix} pick"), gate, roll, walk)?;
    a.params[top].plugs[plug].a = pick as u32;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("goron mask: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids {
        return Err(E::Format("goron mask: the written graph does not read back"));
    }
    Ok(out)
}

pub fn roll_pack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let g: Vec<u8> = roll_graph(&sarc::get(&es, WALK_SCHEDULER).ok_or(E::Format("goron mask: the player pack has no walk scheduler"))?.data)?;
    sarc::set(&mut es, WALK_SCHEDULER, g);
    sarc::write(&es)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::Byml;
    use crate::difficulty;
    use crate::qol::{self, bunny};
    use crate::romfs::Romfs;
    use crate::rsizetable::{self, Rst};
    use crate::sarc::Entry;
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::staging::{self, Out};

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
        assert!(o.notes().contains(&NOTE_ROLL.to_string()));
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

    fn kid(a: &Ainb, node: usize, name: &str) -> usize {
        a.params[node].group(2).iter().find(|p| a.pool.get(p.b) == Some(name)).unwrap().a as usize
    }

    fn number(a: &Ainb, node: usize, pin: &str) -> (i16, f32) {
        let x: crate::ainb::Input = a.input(F32, a.find_in(node, F32, pin).unwrap()).unwrap();
        (x.src, f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]))
    }

    #[test]
    fn the_goron_mask_rolls_while_worn_running_and_clear_of_walls() {
        let Some(mut rf) = game() else { return };
        let o: qol::Opts = qol::Opts { mask_effects: true, gear_cycle: true, low_health: true, ..qol::Opts::default() };
        let outs: Vec<Out> = qol::stage(&mut rf, &o, &|_: &str| None).unwrap();
        let plain: qol::Opts = qol::Opts { gear_cycle: true, low_health: true, bunny: Mode::Jump, ..qol::Opts::default() };
        let off: Vec<Out> = qol::stage(&mut rf, &plain, &|_: &str| None).unwrap();
        for (path, actor) in bunny::PACKS {
            let hits: Vec<&Out> = outs.iter().filter(|x| x.path == path).collect();
            assert_eq!(hits.len(), 1, "{path} is staged once");
            let raw: Vec<u8> = rf.read_zs(path).unwrap();
            assert_eq!(hits[0].old, raw.len(), "{actor} keeps the game size for the size table");
            let vanilla: Vec<u8> = sarc::get(&sarc::parse(&raw).unwrap(), WALK_SCHEDULER).unwrap().data.clone();
            let without: Vec<Entry> = sarc::parse(&rf.zs.decompress(&off.iter().find(|x| x.path == path).unwrap().z).unwrap()).unwrap();
            assert_eq!(sarc::get(&without, WALK_SCHEDULER).unwrap().data, vanilla, "{actor} without the setting");
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&hits[0].z).unwrap()).unwrap();
            let data: &[u8] = &sarc::get(&es, WALK_SCHEDULER).unwrap().data;
            let a: Ainb = Ainb::parse(data).unwrap();
            let v: Ainb = Ainb::parse(&vanilla).unwrap();
            assert!(audit(&a).is_empty(), "{actor}");
            assert_eq!(a.write().unwrap(), data, "{actor} round trip");

            let top: usize = a.find_els(WALK_SELECTOR)[0];
            let moved: Vec<&str> = a.params[top].group(2).iter().zip(v.params[top].group(2)).filter(|(x, y)| x.a != y.a).map(|(x, _)| a.s(x.b)).collect();
            assert_eq!(moved, ["Walk"], "{actor} changes one branch");
            let pick: usize = kid(&a, top, "Walk");
            assert_eq!(a.el_type(pick), 7);
            assert!(a.params[pick].group(0).iter().all(|p| p.extra.len() == 8));
            let (roll, walk): (usize, usize) = (kid(&a, pick, "True"), kid(&a, pick, "False"));
            assert_eq!((a.el_name(roll), a.in_s32(roll, "ActionVerb"), a.prop_s32(roll, "ActionSlot")), (SET_VERB, Some(ROLL_VERB), Some(0)));
            assert_eq!((a.el_name(walk), a.in_s32(walk, "ActionVerb")), (SET_VERB, Some(WALK_VERB)));
            assert_eq!(walk, kid(&v, top, "Walk"), "{actor} keeps the game's walk node");
            assert_ne!(roll, kid(&a, top, "Rolling"));

            let gate: usize = source(&a, pick, "Input");
            let (worn, free): (usize, usize) = (source(&a, gate, "ValueA"), source(&a, gate, "ValueB"));
            assert_eq!([gate, worn, free].map(|i| a.el_name(i)), [BOTH; 3]);
            assert_eq!(a.in_str(source(&a, worn, "ValueA"), "ActorFileName"), Some(GORON));
            assert_eq!(a.in_str(source(&a, worn, "ValueB"), "GameDataFullName"), Some(WORN));
            let (running, open): (usize, usize) = (source(&a, free, "ValueA"), source(&a, free, "ValueB"));
            let wall: usize = source(&a, open, "Bool");
            assert_eq!((a.el_name(open), a.el_name(wall), a.prop_f32(wall, "WallAngleThreshold")), (NOT, WALL, Some(WALL_ANGLE)));
            let (stick, fast): (usize, usize) = (source(&a, running, "ValueA"), source(&a, running, "ValueB"));
            assert_eq!((a.el_name(stick), number(&a, stick, "Threshold")), (STICK, (-1, STICK_MIN)));
            assert_eq!((a.el_name(fast), number(&a, fast, "F32")), (LESS, (-1, SPEED_MIN)));
            assert_eq!(a.el_name(number(&a, fast, "F32Base").0 as usize), SPEED);

            assert!(roll_graph(data).is_err(), "a second patch is refused");
            let mut t: Rst = rsizetable::load(&mut rf).unwrap();
            let before: [u32; 2] = [path, WALK_SCHEDULER].map(|p| t.get(p).unwrap());
            staging::grow_out(&mut rf, &mut t, hits[0]).unwrap();
            let after: [u32; 2] = [path, WALK_SCHEDULER].map(|p| t.get(p).unwrap());
            assert!(after[0] > before[0] && after[1] > before[1], "{actor} {before:?} {after:?}");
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
