use crate::ainb::build::Spec;
use crate::ainb::{Ainb, Input};
use crate::byml::{Byml, Node};
use crate::custom_enemies::readback::{self as rb, Keep};
use crate::error::{Error, Res};

pub const LIFE_DIR: &str = "Life/LifeParameters/";
pub const LIFE_EXT: &str = ".game__life__LifeParameters.bgyml";
pub const ATTACK_DIR: &str = "GameBalance/AttackParam/";
pub const ATTACK_EXT: &str = ".game__gamebalance__AttackParam.bgyml";
pub const MOVE_DIR: &str = "BSA/MovementParam/";
pub const MOVE_EXT: &str = ".game__bsa__MovementParam.bgyml";
pub const PACE_DIR: &str = "GameBalance/AttackInterval/";
pub const PACE_EXT: &str = ".game__gamebalance__AttackInterval.bgyml";

pub const SCRIPTED_LIFE: i32 = 100;
pub const INSTA_KILL: i64 = 25;
pub const EXTRA_ATTACKERS: [&str; 3] = ["Keese", "BeamosBeam", "ScrubDeku_DekuNut"];
pub(crate) const GANON_LIFE: i32 = 70;
pub(crate) const GANON_BOSS: &str = "Game/DungeonBossCommonParam/Enemy_DungeonBoss_Ganondorf.game__enemy__DungeonBossCommonParam.bgyml";
pub(crate) const GANON_FLY: &str = "Game/BSA/ActionVerbContainerSelector/Enemy_DungeonBoss_Ganondorf_FlyingBattle_SecoundHalf.game__bsa__ActionVerbContainerSelector.bgyml";
pub(crate) const KOTAKE_LIFE: i32 = 12;
pub(crate) const KOTAKE_PARAM: &str = "Game/KotakeParam/Enemy_DungeonBoss_Kotake.game__enemy__KotakeParam.bgyml";
pub(crate) const KOTAKE_MANAGER: &str = "Component/Blackboard/BlackboardParamTable/Enemy_KotakeKoumeBattleManager.engine__component__BlackboardParamTable.bgyml";
pub const KNUCKLE_INT: &str = "AI/Enemy_IronKnuckle.interruptseq.root.ainb";
pub const KNUCKLE_LIFE: &str = "Enemy_IronKnuckle";
pub const KNUCKLE_ARMOR_SHED_PCT: f32 = 0.50;
const KNUCKLE_ARMOR_LIFE: i32 = 10;
const LEQ_S32: &str = "SelectorMathLessOrEqualS32";
const LEQ_F32: &str = "SelectorMathLessOrEqualF32";
const LIFE_QUERY: &str = "QueryActorLife";

pub fn stem<'a>(name: &'a str, dir: &str, ext: &str) -> Option<&'a str> {
    name.strip_prefix(dir)?.strip_suffix(ext)
}

pub fn is_enemy(stem: &str) -> bool {
    stem.starts_with("Enemy_") || stem == "Keese"
}

pub fn is_boss(stem: &str) -> bool {
    stem.starts_with("Enemy_DungeonBoss_") && !stem.contains("Tentacle")
}

pub fn one_life(raw: &[u8]) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    match y.root.get("MaxLife") {
        Some(Node::I32(v)) if *v > 1 => {}
        _ => return Ok(None),
    }
    y.root.set("MaxLife", Node::I32(1));
    Ok(Some(done(&y, raw)?))
}

pub fn is_enemy_attack(stem: &str) -> bool {
    if stem.contains("MirrorShield") {
        return false;
    }
    stem.starts_with("Enemy_") || stem.starts_with("DungeonBoss") || stem.contains("_Bullet") || EXTRA_ATTACKERS.contains(&stem)
}

pub fn scaled_life(v: i32, pct: i64) -> i32 {
    if v <= 0 || v >= SCRIPTED_LIFE {
        return v;
    }
    if pct == INSTA_KILL {
        return 1;
    }
    let n: i64 = (v as i64 * pct + 50) / 100;
    n.clamp(1, (SCRIPTED_LIFE - 1) as i64) as i32
}

pub fn scaled_power(v: i32, pct: i64) -> (i32, f32) {
    let f: f32 = pct as f32 / 100.0;
    if v <= 0 {
        return (v, f);
    }
    let exact: f32 = v as f32 * f;
    let n: i32 = (exact.round() as i32).max(1);
    (n, exact / n as f32)
}

fn done(y: &Byml, raw: &[u8]) -> Res<Vec<u8>> {
    let out: Vec<u8> = y.write()?;
    if out.len() != raw.len() {
        return Err(Error::Format("difficulty: a scaled parameter file changed size"));
    }
    Ok(out)
}

pub fn life(raw: &[u8], pct: i64) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(Node::I32(v)) = y.root.get("MaxLife") else {
        return Ok(None);
    };
    let n: i32 = scaled_life(*v, pct);
    if n == *v {
        return Ok(None);
    }
    y.root.set("MaxLife", Node::I32(n));
    Ok(Some(done(&y, raw)?))
}

pub fn attack(raw: &[u8], pct: i64) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let base: i32 = match y.root.get("BaseAttackPower") {
        Some(Node::I32(v)) => *v,
        _ => return Ok(None),
    };
    let (n, rest): (i32, f32) = scaled_power(base, pct);
    let mut hit: bool = n != base;
    y.root.set("BaseAttackPower", Node::I32(n));
    if let Some(list) = y.root.get_mut("AttackParams").and_then(|x| x.as_arr_mut()) {
        for a in list.iter_mut() {
            let Some(Node::F32(m)) = a.get("DamageMultiplier") else {
                continue;
            };
            let v: f32 = *m * rest;
            if v != *m {
                hit = true;
                a.set("DamageMultiplier", Node::F32(v));
            }
        }
    }
    if !hit {
        return Ok(None);
    }
    Ok(Some(done(&y, raw)?))
}

fn each_f32(y: &mut Byml, pick: impl Fn(&str) -> bool, f: impl Fn(f32) -> f32) -> bool {
    let Node::Map(m) = &mut y.root else {
        return false;
    };
    let mut hit: bool = false;
    for (k, v) in m.iter_mut() {
        if let Node::F32(x) = v
            && pick(k)
        {
            let n: f32 = f(*x);
            if n != *x {
                *x = n;
                hit = true;
            }
        }
    }
    hit
}

pub fn movement(raw: &[u8], pct: i64) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let f: f32 = pct as f32 / 100.0;
    if !each_f32(&mut y, |k| k.ends_with("Speed") && !k.contains("Rotate"), |x| x * f) {
        return Ok(None);
    }
    Ok(Some(done(&y, raw)?))
}

pub fn pace(raw: &[u8], pct: i64) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let f: f32 = pct as f32 / 100.0;
    if !each_f32(&mut y, |k| k.contains("Interval"), |x| x / f) {
        return Ok(None);
    }
    Ok(Some(done(&y, raw)?))
}

pub(crate) fn boss_life(base: i32, pct: i64, one_hit: bool) -> i32 {
    if one_hit { 1 } else { scaled_life(base, pct) }
}

fn ganon_unuse(max: i32) -> i32 {
    if max == 1 { 0 } else { (max / 5).saturating_sub(2).min(12) }
}

pub(crate) fn ganon_boss(raw: &[u8], max: i32) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(ct) = y.root.get_mut("ChanceTimeParameters") else {
        return Ok(None);
    };
    let u: i32 = ganon_unuse(max);
    let mut hit: bool = false;
    for k in ["Default", "Final"] {
        if let Some(p) = ct.get_mut(k)
            && matches!(p.get("AdditionalChanceTimeUnuseDamage"), Some(Node::I32(v)) if *v != u)
        {
            p.set("AdditionalChanceTimeUnuseDamage", Node::I32(u));
            hit = true;
        }
    }
    if !hit {
        return Ok(None);
    }
    Ok(Some(y.write()?))
}

pub(crate) fn ganon_fly(raw: &[u8], max: i32) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let u: i32 = ganon_unuse(max);
    let pct: f32 = (((u + 2).min(max) as f32 / max as f32) * 100.0).ceil().clamp(20.0, 100.0);
    let Some(c) = y.root.get_mut("ActionVerbContainers").and_then(Node::as_arr_mut).and_then(|a| a.get_mut(2)) else {
        return Ok(None);
    };
    let Some(cond) = c.get_mut("PickConditions").and_then(Node::as_arr_mut).and_then(|a| a.first_mut()) else {
        return Ok(None);
    };
    match cond.get("LifePercent") {
        Some(Node::F32(v)) if *v != pct => cond.set("LifePercent", Node::F32(pct)),
        _ => return Ok(None),
    };
    Ok(Some(y.write()?))
}

pub(crate) fn kotake_param(raw: &[u8], max: i32) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    if !matches!(y.root.get("ConfusionAnimeParam"), Some(Node::Arr(_))) {
        return Ok(None);
    }
    let mut out: Vec<Node> = Vec::with_capacity(max as usize);
    for hp in 1..=max {
        let m: Vec<(String, Node)> = if max <= 4 || hp > (2 * max) / 3 {
            vec![("Life".to_string(), Node::I32(hp))]
        } else if hp <= max / 3 {
            vec![
                ("AttackerProvokeStartFrame".to_string(), Node::F32(180.0)),
                ("FollowerProvokeEndFrame".to_string(), Node::F32(300.0)),
                ("IsFakeAnime".to_string(), Node::Bool(true)),
                ("Life".to_string(), Node::I32(hp)),
            ]
        } else {
            vec![
                ("AttackerProvokeStartFrame".to_string(), Node::F32(180.0)),
                ("Life".to_string(), Node::I32(hp)),
            ]
        };
        out.push(Node::Map(m));
    }
    y.root.set("ConfusionAnimeParam", Node::Arr(out));
    Ok(Some(y.write()?))
}

pub(crate) fn kotake_sync(raw: &[u8], max: i32) -> Res<Option<Vec<u8>>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(arr) = y.root.get_mut("BlackboardParamS32Array").and_then(Node::as_arr_mut) else {
        return Ok(None);
    };
    let Some(row) = arr.iter_mut().find(|x| x.get("BBKey").and_then(Node::as_str) == Some("SyncLife")) else {
        return Ok(None);
    };
    match row.get("InitVal") {
        Some(Node::I32(v)) if *v != max => row.set("InitVal", Node::I32(max)),
        _ => return Ok(None),
    };
    Ok(Some(done(&y, raw)?))
}

fn kid(a: &Ainb, el: usize, name: &str) -> Res<(usize, usize)> {
    let first: usize = a.params[el].pl[2][1] as usize;
    let at: usize = a.params[el].group(2).iter().position(|p| a.s(p.b) == name).ok_or(Error::Format("knuckle armor: a life check has lost a branch"))?;
    Ok((first + at, a.params[el].plugs[first + at].a as usize))
}

pub fn knuckle_armor_percent(raw: &[u8], pct: f32) -> Res<Option<Vec<u8>>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let death: usize = a
        .find_els(LEQ_S32)
        .into_iter()
        .find(|&i| a.in_s32(i, "S32Base") == Some(0))
        .ok_or(Error::Format("knuckle armor: the interrupt graph has no death check"))?;
    let (plug, old): (usize, usize) = kid(&a, death, "if_false")?;
    if a.el_name(old) != LEQ_S32 || a.in_s32(old, "S32Base") != Some(KNUCKLE_ARMOR_LIFE) {
        return Ok(None);
    }
    let src: Input = a.find_in(old, 0, "S32").and_then(|g| a.input(0, g)).ok_or(Error::Format("knuckle armor: the armor check reads no life"))?;
    let life: usize = usize::try_from(src.src).map_err(|_| Error::Format("knuckle armor: the armor check reads no node"))?;
    if a.el_name(life) != LIFE_QUERY {
        return Err(Error::Format("knuckle armor: the armor check does not read the actor's life"));
    }
    let (_, shed): (usize, usize) = kid(&a, old, "if_true")?;
    let (_, keep): (usize, usize) = kid(&a, old, "if_false")?;
    let at: i16 = a.read_out(life, 2, "RemainingPercent")?;
    let new: usize = a.add_node(
        &Spec::node(LEQ_F32, "ootrr knuckle armor percent")
            .prop(1, "NoChangeWhenChildIsBusy", 1u32.to_le_bytes().to_vec())
            .prop(1, "SelectChildOnEnterOnly", 0u32.to_le_bytes().to_vec())
            .linked(2, "F32", life, at)
            .constant(2, "F32Base", pct.to_le_bytes().to_vec())
            .kid(shed, "if_true")
            .kid(keep, "if_false"),
    )?;
    a.params[death].plugs[plug].a = new as u32;
    rb::sound(&a, format_args!("knuckle armor: "), "; ")?;
    Ok(Some(rb::graph(&a, Keep::Links, Error::Format("knuckle armor: the written graph does not read back"))?))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::romfs::Romfs;
    use crate::sarc::{self, Entry};

    const KNIGHTS: [&str; 3] = ["White", "Silver", "Black"];

    pub(crate) fn assert_sheds_at_half(raw: &[u8], who: &str) {
        let a: Ainb = Ainb::parse(raw).unwrap();
        assert!(crate::ainb::audit(&a).is_empty(), "{who}: {:?}", crate::ainb::audit(&a));
        assert_eq!(a.in_s32(6, "S32Base"), Some(0), "{who}");
        let sel: usize = kid(&a, 6, "if_false").unwrap().1;
        assert_eq!(a.el_name(sel), LEQ_F32, "{who}");
        let base: Input = a.input(2, a.find_in(sel, 2, "F32Base").unwrap()).unwrap();
        assert_eq!(base.val, 0.5f32.to_le_bytes().to_vec(), "{who}");
        let x: Input = a.input(2, a.find_in(sel, 2, "F32").unwrap()).unwrap();
        assert_eq!(a.el_name(x.src as usize), LIFE_QUERY, "{who}");
        let out: usize = a.output_ids(x.src as usize, 2)[x.plug as usize];
        assert_eq!(a.out_name(2, out), Some("RemainingPercent"), "{who}");
        assert_ne!(a.out_word(x.src as usize, 2, x.plug as usize).unwrap() & crate::ainb::build::LINKED, 0, "{who}");
        assert_eq!((kid(&a, sel, "if_true").unwrap().1, kid(&a, sel, "if_false").unwrap().1), (4, 22), "{who}");
        assert_eq!((a.prop_bool(sel, "NoChangeWhenChildIsBusy"), a.prop_bool(sel, "SelectChildOnEnterOnly")), (Some(true), Some(false)), "{who}");
        assert!(a.parents_of(0).is_empty(), "{who}: the 10 health check still runs");
    }

    #[test]
    fn bug_iron_knuckle_armor_shed_uses_remaining_percent_not_absolute_hp() {
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from).filter(|p| p.is_dir()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut outs: Vec<Vec<u8>> = Vec::new();
        for k in KNIGHTS {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&format!("Pack/Actor/Enemy_IronKnuckle_{k}.pack.zs")).unwrap()).unwrap();
            let raw: &[u8] = &sarc::get(&es, KNUCKLE_INT).unwrap().data;
            let was: Ainb = Ainb::parse(raw).unwrap();
            assert_eq!(kid(&was, 6, "if_false").unwrap().1, 0, "{k}");
            assert_eq!((was.el_name(0), was.in_s32(0, "S32Base")), (LEQ_S32, Some(KNUCKLE_ARMOR_LIFE)), "{k}");
            let out: Vec<u8> = knuckle_armor_percent(raw, KNUCKLE_ARMOR_SHED_PCT).unwrap().unwrap();
            assert_sheds_at_half(&out, k);
            assert!(knuckle_armor_percent(&out, KNUCKLE_ARMOR_SHED_PCT).unwrap().is_none(), "{k}");
            outs.push(out);
        }
        assert!(outs.windows(2).all(|w| w[0] == w[1]), "the packs share this path, so every copy must match");
    }

    #[test]
    fn names_pick_enemies_and_leave_the_player_alone() {
        assert_eq!(stem("Life/LifeParameters/Enemy_Stalfos.game__life__LifeParameters.bgyml", LIFE_DIR, LIFE_EXT), Some("Enemy_Stalfos"));
        assert_eq!(stem("Life/DamageParameters/Enemy_Stalfos.game__life__DamageParameters.bgyml", LIFE_DIR, LIFE_EXT), None);
        assert!(is_enemy("Enemy_Stalfos") && is_enemy("Keese"));
        assert!(!is_enemy("Player") && !is_enemy("Animal_Cucco") && !is_enemy("NpcGoron"));
        for n in ["Enemy_Octorok", "DungeonBossVolvagia_FireBreath", "Twinrova_Bullet_IceBeam", "Keese", "BeamosBeam", "SkullKid_Bullet", "Bubble_Green_Bullet_Aura"] {
            assert!(is_enemy_attack(n), "{n}");
        }
        for n in ["Player", "Player_Child", "Item_Boomerang", "NormalArrow", "Obj_Pot", "MirrorShield_Bullet_FireChargeBeam", "Twinrova_Bullet_IceBeam_MirrorShieldReflect", "BeamosBeam_MirrorShieldReflect", "Animal_Horse"] {
            assert!(!is_enemy_attack(n), "{n}");
        }
    }

    #[test]
    fn life_rounds_stays_alive_and_skips_scripted_values() {
        assert_eq!(scaled_life(18, 100), 18);
        assert_eq!(scaled_life(18, 50), 9);
        assert_eq!(scaled_life(1, 50), 1);
        assert_eq!(scaled_life(3, 150), 5);
        assert_eq!(scaled_life(70, 500), 99);
        assert_eq!(scaled_life(100, 500), 100);
        assert_eq!(scaled_life(0, 500), 0);
    }

    #[test]
    fn insta_kill_gives_one_health_and_keeps_scripted_and_empty_values() {
        assert_eq!(scaled_life(70, INSTA_KILL), 1);
        assert_eq!(scaled_life(18, INSTA_KILL), 1);
        assert_eq!(scaled_life(1, INSTA_KILL), 1);
        assert_eq!(scaled_life(100, INSTA_KILL), 100);
        assert_eq!(scaled_life(0, INSTA_KILL), 0);
    }

    #[test]
    fn power_keeps_the_exact_product() {
        for (v, pct) in [(2, 150), (1, 50), (12, 500), (4, 75), (16, 125)] {
            let (n, rest): (i32, f32) = scaled_power(v, pct);
            assert!(n >= 1);
            assert!((n as f32 * rest - v as f32 * pct as f32 / 100.0).abs() < 1e-4, "{v} {pct}");
        }
        assert_eq!(scaled_power(2, 150), (3, 1.0));
        assert_eq!(scaled_power(0, 200), (0, 2.0));
        assert_eq!(scaled_power(2, 100), (2, 1.0));
    }

    fn file(items: Vec<(&str, Node)>) -> Vec<u8> {
        let y: Byml = Byml { root: Node::Map(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), version: 7, big: false };
        y.write().unwrap()
    }

    #[test]
    fn files_scale_in_place() {
        let raw: Vec<u8> = file(vec![("MaxLife", Node::I32(18))]);
        assert!(life(&raw, 100).unwrap().is_none());
        let out: Vec<u8> = life(&raw, 200).unwrap().unwrap();
        assert_eq!(Byml::parse(&out).unwrap().root.get("MaxLife"), Some(&Node::I32(36)));
        let raw: Vec<u8> = file(vec![("DashRotateSpeed", Node::F32(180.0)), ("RunSpeed", Node::F32(6.0)), ("WalkBackwardsSpeed", Node::F32(-3.0)), ("RunSpeedApproachRatio", Node::F32(0.1))]);
        let y: Byml = Byml::parse(&movement(&raw, 150).unwrap().unwrap()).unwrap();
        assert_eq!(y.root.get("RunSpeed"), Some(&Node::F32(9.0)));
        assert_eq!(y.root.get("WalkBackwardsSpeed"), Some(&Node::F32(-4.5)));
        assert_eq!(y.root.get("DashRotateSpeed"), Some(&Node::F32(180.0)));
        assert_eq!(y.root.get("RunSpeedApproachRatio"), Some(&Node::F32(0.1)));
        let raw: Vec<u8> = file(vec![("LongIntervalMax", Node::F32(240.0))]);
        let y: Byml = Byml::parse(&pace(&raw, 200).unwrap().unwrap()).unwrap();
        assert_eq!(y.root.get("LongIntervalMax"), Some(&Node::F32(120.0)));
        let one: Node = Node::Map(vec![("DamageMultiplier".to_string(), Node::F32(4.0))]);
        let raw: Vec<u8> = file(vec![("AttackParams", Node::Arr(vec![one])), ("BaseAttackPower", Node::I32(1))]);
        let y: Byml = Byml::parse(&attack(&raw, 150).unwrap().unwrap()).unwrap();
        assert_eq!(y.root.get("BaseAttackPower"), Some(&Node::I32(2)));
        assert_eq!(y.root.get("AttackParams").unwrap().as_arr().unwrap()[0].get("DamageMultiplier"), Some(&Node::F32(3.0)));
    }
}
