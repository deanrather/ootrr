use super::arrow_dodge::TRIGGER;
use super::feints::{build_draw, run_of, sticky_switch, timed, IDLE};
use super::projectile::{effect_user, STATE};
use super::steer::s32_le;
use super::*;
use crate::ainb::graft::{set_command, valid_command_name};
use crate::difficulty::fx::{Look, Ward, WARD_BREAK_KEY, WARD_GLOW_KEY, WARD_SCALE_MAX, WARD_SCALE_MIN, WARD_START_KEY};

const HIT: &str = "QuerySensorHitIsHitTg";
const INVINCIBLE: &str = "ExecuteInvincible";
const FLAG_NAME: &str = "OotrrAttackWard";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "attack_ward",
    name: "Attack Ward",
    summary: "Sometimes wrap an attack in a barrier that blocks all damage until the first hit breaks it or the attack ends.",
    params: &[
        ParamDef { key: "command", title: "Attack action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "ActionRoot command to ward. Chains that already reuse the same attack are warded too, so place this card after them." },
        ParamDef { key: "chance", title: "Ward chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(35), tried: Tried::No, choices: &[], note: "0 to 100 percent, drawn each time the attack starts. 0 never wards." },
        ParamDef { key: "player_only", title: "Only player hits break it", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Ignore hits from anything but the player when breaking the barrier." },
        ParamDef { key: "look", title: "Barrier look", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("white_flame"), tried: Tried::No, choices: &[ParamDefault::Str("white_flame")], note: "White Bubble's white flame barrier." },
        ParamDef { key: "scale", title: "Barrier scale", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "0.25 to 4 times the effect's own size, moved to the nearest value the game stores." },
        ParamDef { key: "break_sound", title: "Break sound key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("AttackFail_Voice"), tried: Tried::No, choices: &[], note: "Sound key of this enemy's own sound user, played when a hit breaks the barrier. Leave empty for no sound." },
    ],
    heap_extra: 0x10000,
};

fn guard(a: &mut Ainb, seed: &str, player_only: bool, break_sound: &str) -> Res<usize> {
    let hit_seed: String = format!("{seed} hit");
    let mut query: Spec = Spec::node(HIT, &hit_seed).prop(1, "IsCheckPlayerAttackOnly", hook::flag(player_only)).prop(1, "OutputOnlyOnEnter", hook::flag(false)).out(1, "IsHit");
    query.role = QUERY;
    let hit: usize = a.add_node(&query)?;
    let name: Vec<u8> = a.pool.add(FLAG_NAME).to_le_bytes().to_vec();
    let shield: usize = a.add_node(&Spec::node(INVINCIBLE, &format!("{seed} shield")).prop(1, "IsNoReaction", hook::flag(true)).prop(3, "InvincibleFlagName", name))?;
    let mut cues: Vec<usize> = vec![fx::fade(a, &format!("{seed} glow break"), WARD_GLOW_KEY)?, fx::cue(a, &format!("{seed} flash"), WARD_BREAK_KEY)?];
    if !break_sound.is_empty() {
        cues.push(fx::sound(a, &format!("{seed} break sound"), break_sound)?);
    }
    let burst: usize = a.add_node(&timed(&format!("{seed} burst"), &cues))?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} broken")))?;
    let broken: usize = a.add_node(&run_of(&format!("{seed} break"), &[burst, rest], false))?;
    a.add_node(
        &Spec::node(TRIGGER, &format!("{seed} trigger"))
            .prop(1, "ExecuteTriggeredChildOnEveryTrigger", hook::flag(false))
            .prop(1, "NoChangeWhenChildIsBusy", hook::flag(false))
            .prop(1, "ResetWhenChildResultSuccess", hook::flag(false))
            .prop(1, "SelectChildOnEnterOnly", hook::flag(false))
            .linked(BOOL, "Input", hit, 0)
            .kid(broken, "Triggered")
            .kid(shield, "NotTriggered"),
    )
}

fn warded(a: &mut Ainb, seed: &str, attack: usize, player_only: bool, break_sound: &str) -> Res<usize> {
    let lit: [usize; 2] = [fx::cue(a, &format!("{seed} start"), WARD_START_KEY)?, fx::cue(a, &format!("{seed} glow"), WARD_GLOW_KEY)?];
    let enter: usize = a.add_node(&hook::both(&format!("{seed} enter"), lit[0], lit[1]))?;
    let guard: usize = guard(a, seed, player_only, break_sound)?;
    let update: usize = a.add_node(&timed(&format!("{seed} attack"), &[attack, guard]))?;
    let out: [usize; 2] = [fx::fade(a, &format!("{seed} start end"), WARD_START_KEY)?, fx::fade(a, &format!("{seed} glow end"), WARD_GLOW_KEY)?];
    let leave: usize = a.add_node(&hook::both(&format!("{seed} leave"), out[0], out[1]))?;
    a.add_node(&Spec::composite(STATE, seed).prop(0, "ChildStateSyncPolicy", s32_le(0)).kid(enter, "Enter").kid(update, "Update").kid(leave, "Leave"))
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", CARD.id)).at_change(at).at_card(CARD.id);
    let command: String = param_str(&CARD, values, "command", at)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at)?;
    let player_only: bool = param_bool(&CARD, values, "player_only", at)?;
    let look_id: String = param_str(&CARD, values, "look", at)?;
    let scale: f32 = param_f32(&CARD, values, "scale", at)?;
    let break_sound: String = param_str(&CARD, values, "break_sound", at)?;
    if !valid_command_name(&command) {
        return Err(refuse(format!("invalid or missing command {command:?}")).into());
    }
    if !(0..=100).contains(&chance) {
        return Err(refuse("use 0 to 100 for chance".into()).into());
    }
    if !(WARD_SCALE_MIN..=WARD_SCALE_MAX).contains(&scale) {
        return Err(refuse(format!("use {WARD_SCALE_MIN} to {WARD_SCALE_MAX} for scale")).into());
    }
    let look: &'static Look = fx::look_of(&look_id).ok_or_else(|| refuse(format!("unknown look {look_id:?}")))?;
    if chance == 0 {
        return Ok(());
    }
    let user: String = effect_user(es, &n.base)?.ok_or_else(|| refuse(format!("{} has no effect user for the barrier", n.base)))?;
    let (root_path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&root_path).ok_or(E::Format("attack_ward: missing ActionRoot"))?;
    let attack: usize = a.cmd_root(&command).ok_or_else(|| refuse(format!("command {command:?} not found in ActionRoot")))?;
    let parents: Vec<(usize, usize)> = a.parents_of(attack);
    let seed: String = format!("{} attack_ward {at} {command}", n.enemy);
    let ward: usize = warded(a, &seed, attack, player_only, &break_sound)?;
    let entry: usize = if chance == 100 {
        ward
    } else {
        let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
        sticky_switch(a, &format!("{seed} pick"), roll, ward, attack)?
    };
    for (parent, plug) in parents {
        a.params[parent].plugs[plug].a = entry as u32;
    }
    set_command(a, &command, entry)?;
    st.wards.push(Ward { user, look, scale });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::elink::{self, Link};
    use crate::fight::apply::{apply as apply_recipe, stage_many, Applied};
    use crate::fight::recipe::{parse, Layers, Recipe};
    use crate::staging::Out;

    const DIVE: &str = "Keese.action.basicattack.module";
    const CHILDREN: usize = 2;

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn shipped(enemy: &str, enhanced: bool) -> Recipe {
        let file: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/behaviors/{enemy}.json"));
        let mut r: Recipe = parse(&std::fs::read_to_string(file).unwrap()).unwrap();
        if enemy == "Enemy_Keese" {
            r.enhanced.push(crate::json::parse(r#"{"op":"behavior","id":"attack_ward","card":"attack_ward","values":{"command":"BasicAttack","chance":35,"player_only":false,"look":"white_flame","scale":1.0,"break_sound":"AttackFail_Voice"}}"#).unwrap());
        }
        Layers::enhanced(enhanced).resolve(&r).unwrap()
    }

    fn one(values: &str) -> Recipe {
        parse(&format!(r#"{{"format":2,"enemy":"Enemy_Keese","base":"Enemy_Keese","changes":[{{"op":"behavior","id":"ward","card":"attack_ward","values":{{{values}}}}}]}}"#)).unwrap()
    }

    fn applied(rf: &mut Romfs, r: &Recipe) -> Result<Applied, Fail> {
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&r.base)).unwrap()).unwrap();
        apply_recipe(&es, r, rf)
    }

    fn root(ap: &Applied) -> Ainb {
        let path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        Ainb::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap()
    }

    fn kid(a: &Ainb, i: usize, name: &str) -> usize {
        a.params[i].group(CHILDREN).iter().find(|p| a.pool.get(p.b) == Some(name)).unwrap_or_else(|| panic!("{i} has no {name}")).a as usize
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
    }

    fn under(a: &Ainb, top: usize) -> Vec<usize> {
        let mut out: Vec<usize> = vec![top];
        let mut at: usize = 0;
        while at < out.len() {
            for k in kids(a, out[at]) {
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            at += 1;
        }
        out
    }

    fn keys(a: &Ainb, top: usize, node: &str, input: &str) -> Vec<String> {
        under(a, top).into_iter().filter(|&i| a.el_name(i) == node).filter_map(|i| a.in_str(i, input)).map(str::to_string).collect()
    }

    #[test]
    fn feat_attack_ward_wraps_every_dive_and_leaves_the_rest_vulnerable() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = applied(&mut rf, &shipped("Enemy_Keese", true)).unwrap();
        let a: Ainb = root(&ap);
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let dives: Vec<usize> = a.find_els(DIVE);
        assert_eq!(dives.len(), 1);
        let dive: usize = dives[0];
        let pick: usize = a.cmd_root("BasicAttack").unwrap();
        let ward: usize = kid(&a, pick, "True");
        assert_eq!((a.el_type(pick), kid(&a, pick, "False"), a.el_type(ward)), (hook::SWITCH, dive, STATE));
        let update: usize = kid(&a, ward, "Update");
        assert_eq!((a.prop_s32(update, "EndPolicy"), a.prop_s32(update, "ResultPolicy")), (Some(0), Some(1)));
        assert_eq!(kids(&a, update)[0], dive);
        let mut links: Vec<usize> = a.parents_of(dive).into_iter().map(|p| p.0).collect();
        links.sort_unstable();
        let mut want: Vec<usize> = vec![pick, update];
        want.sort_unstable();
        assert_eq!(links, want, "only the ward leads to the dive");
        for (command, times) in [("BasicAttack:Double", 2), ("BasicAttack:Flank", 1)] {
            let steps: Vec<usize> = kids(&a, a.cmd_root(command).unwrap());
            assert_eq!(steps.iter().filter(|&&s| s == pick).count(), times, "{command}");
            for step in steps.into_iter().filter(|&s| s != pick) {
                assert!(under(&a, step).iter().all(|&i| a.el_name(i) != INVINCIBLE), "{command} step {step} is warded");
            }
        }
        for command in ["Walk:AfterAttack", "CircleMove:AfterAttack", "Walk"] {
            assert!(under(&a, a.cmd_root(command).unwrap()).iter().all(|&i| a.el_name(i) != INVINCIBLE), "{command}");
        }
        assert_eq!(under(&a, ward).into_iter().filter(|&i| a.el_name(i).starts_with("Keese.")).collect::<Vec<usize>>(), vec![dive]);
    }

    #[test]
    fn feat_attack_ward_breaks_on_the_first_hit_and_clears_its_effects() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = root(&applied(&mut rf, &shipped("Enemy_Keese", true)).unwrap());
        let ward: usize = kid(&a, a.cmd_root("BasicAttack").unwrap(), "True");
        assert_eq!(keys(&a, kid(&a, ward, "Enter"), fx::EMIT, "XLinkKeyName"), [WARD_START_KEY, WARD_GLOW_KEY]);
        assert_eq!(keys(&a, kid(&a, ward, "Leave"), fx::FADE, "KeyName"), [WARD_START_KEY, WARD_GLOW_KEY]);
        let trigger: usize = kids(&a, kid(&a, ward, "Update"))[1];
        assert_eq!(a.el_name(trigger), TRIGGER);
        let input: crate::ainb::Input = a.input(BOOL, a.find_in(trigger, BOOL, "Input").unwrap()).unwrap();
        let hit: usize = input.src as usize;
        assert_eq!((a.el_name(hit), a.prop_bool(hit, "IsCheckPlayerAttackOnly"), a.prop_bool(hit, "OutputOnlyOnEnter")), (HIT, Some(false), Some(false)));
        let shield: usize = kid(&a, trigger, "NotTriggered");
        assert_eq!((a.el_name(shield), a.prop_bool(shield, "IsNoReaction"), a.prop_str(shield, "InvincibleFlagName")), (INVINCIBLE, Some(true), Some(FLAG_NAME)));
        let broken: usize = kid(&a, trigger, "Triggered");
        assert_eq!(keys(&a, broken, fx::FADE, "KeyName"), [WARD_GLOW_KEY]);
        assert_eq!(keys(&a, broken, fx::EMIT, "XLinkKeyName"), [WARD_BREAK_KEY, "AttackFail_Voice"]);
        assert!(under(&a, broken).iter().all(|&i| a.el_name(i) != INVINCIBLE));
        assert_eq!(a.el_name(*kids(&a, broken).last().unwrap()), IDLE, "the broken branch stays busy so the attack goes on");
    }

    #[test]
    fn feat_attack_ward_edges_of_its_values() {
        let Some(mut rf) = romfs() else { return };
        let off: Applied = applied(&mut rf, &one(r#""chance":0"#)).unwrap();
        assert!(off.wards.is_empty() && off.own.iter().all(|p| !p.ends_with(".action.root.ainb")));
        let ap: Applied = applied(&mut rf, &one(r#""chance":100,"player_only":true,"scale":2.0,"break_sound":"""#)).unwrap();
        let a: Ainb = root(&ap);
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let ward: usize = a.cmd_root("BasicAttack").unwrap();
        assert_eq!(a.el_type(ward), STATE);
        assert_eq!(a.prop_bool(a.find_els(HIT)[0], "IsCheckPlayerAttackOnly"), Some(true));
        assert_eq!(keys(&a, ward, fx::EMIT, "XLinkKeyName"), [WARD_START_KEY, WARD_GLOW_KEY, WARD_BREAK_KEY]);
        assert_eq!(ap.wards, [Ward { user: "Enemy_Keese".to_string(), look: fx::look_of("white_flame").unwrap(), scale: 2.0 }]);
        for bad in [r#""chance":101"#, r#""chance":-1"#, r#""scale":0.2"#, r#""scale":4.5"#, r#""look":"blue""#, r#""command":"NoSuchMove""#] {
            assert!(applied(&mut rf, &one(bad)).is_err(), "{bad}");
        }
    }

    fn staged(rf: &mut Romfs, recipes: &[&Recipe]) -> Vec<Out> {
        let t: crate::rsizetable::Rst = crate::rsizetable::load(rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        stage_many(rf, &none, &t, recipes).unwrap().0.outs
    }

    #[test]
    fn bug_attack_ward_keeps_the_weapon_flames_staged_in_the_same_build() {
        let Some(mut rf) = romfs() else { return };
        let (keese, dinolfos): (Recipe, Recipe) = (shipped("Enemy_Keese", true), shipped("Enemy_Dinolfos", true));
        let links = |rf: &mut Romfs, recipes: &[&Recipe]| -> Vec<Link> {
            let outs: Vec<Out> = staged(rf, recipes);
            outs.iter().filter(|o| o.path == elink::FILE).map(|o| Link::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap()).collect()
        };
        let vanilla: Link = Link::parse(&rf.read_zs(elink::FILE).unwrap()).unwrap();
        let calls = |l: &Link, user: &str| -> usize { l.users[l.user(user).unwrap()].calls.len() };
        let flames: Vec<Link> = links(&mut rf, &[&dinolfos]);
        let both: Vec<Link> = links(&mut rf, &[&keese, &dinolfos]);
        assert_eq!((flames.len(), both.len()), (1, 1));
        assert!(calls(&flames[0], "Enemy_Dinolfos") > calls(&vanilla, "Enemy_Dinolfos"));
        assert_eq!(calls(&both[0], "Enemy_Dinolfos"), calls(&flames[0], "Enemy_Dinolfos"));
        assert_eq!(calls(&both[0], "Enemy_Keese"), calls(&vanilla, "Enemy_Keese") + 3);
    }

    #[test]
    fn feat_attack_ward_stages_the_shared_effect_files_only_when_used() {
        let Some(mut rf) = romfs() else { return };
        let (plain, fire, ice): (Recipe, Recipe, Recipe) = (shipped("Enemy_Keese", true), shipped("Enemy_Keese_Fire", true), shipped("Enemy_Keese_Ice", true));
        let shared = |outs: &[Out]| -> Vec<String> { outs.iter().map(|o| o.path.clone()).filter(|p| p == elink::FILE || p == fx::EFFECT_INFO).collect() };
        let outs: Vec<Out> = staged(&mut rf, &[&plain, &fire, &ice]);
        assert_eq!(shared(&outs), [elink::FILE, fx::EFFECT_INFO]);
        let link: &Out = outs.iter().find(|o| o.path == elink::FILE).unwrap();
        let l: Link = Link::parse(&rf.zs.decompress(&link.z).unwrap()).unwrap();
        let u: usize = l.user("Enemy_Keese").unwrap();
        assert!([WARD_START_KEY, WARD_GLOW_KEY, WARD_BREAK_KEY].iter().all(|k| l.find_key(u, k).is_some()));
        let mut bare: Recipe = plain.clone();
        bare.changes.retain(|c| !matches!(c, crate::fight::recipe::Change::Behavior { card, .. } if card == CARD.id));
        assert_eq!(bare.changes.len() + 1, plain.changes.len());
        assert!(shared(&staged(&mut rf, &[&bare, &fire, &ice])).is_empty());
    }
}
