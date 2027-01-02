use super::feints::{counter, timed, IDLE};
use super::projectile::{effect_user, STATE};
use super::spin::valid_ascii_cmd;
use super::steer::s32_le;
use super::*;
use crate::ainb::graft::set_command;
use crate::difficulty::elink;
use crate::difficulty::fx::BoneFx;
use crate::difficulty::spawn::par;

const FIRE_KEY: &str = "OotrrBladeFire";
const LIGHT_KEY: &str = "OotrrBladeLight";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "weapon_vfx",
    name: "Weapon VFX",
    summary: "Light an enemy's weapon with its own ELink effect during listed attacks and fade it when each attack ends.",
    params: &[
        ParamDef { key: "effect", title: "Weapon effect", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enm_Fire_Burn_M_00"), tried: Tried::No, choices: &[], note: "Looping effect the enemy already plays, shown once at each offset." },
        ParamDef { key: "light_effect", title: "Light effect", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional point light effect the enemy already plays, shown at the middle offset. Leave empty for no light." },
        ParamDef { key: "bone", title: "Weapon bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Weapon_R"), tried: Tried::No, choices: &[], note: "Bone of this enemy that holds the effects." },
        ParamDef { key: "offsets_z", title: "Offsets along the weapon", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("0.3,0.5,0.7,0.9"), tried: Tried::No, choices: &[], note: "1 to 8 distances in metres along the bone's Z axis, separated by commas. Each must be a number the game's effect table already stores." },
        ParamDef { key: "stagger", title: "Sweep stagger", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 30 frames between each offset lighting up along the blade. 0 lights every offset at once on enter." },
        ParamDef { key: "commands", title: "Attack commands", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "ActionRoot commands that light the weapon. List this card after the cards that add those commands." },
    ],
    heap_extra: 0,
};

fn offsets(text: &str) -> Option<Vec<f32>> {
    let out: Vec<f32> = text.split(',').map(|s| s.trim().parse::<f32>().ok().filter(|v| v.is_finite())).collect::<Option<Vec<f32>>>()?;
    (1..=8).contains(&out.len()).then_some(out)
}

fn wrap(a: &mut Ainb, seed: &str, update: usize, keys: &[&str], fire_count: usize, stagger: i32) -> Res<usize> {
    let mut out: Vec<usize> = Vec::new();
    for key in keys {
        out.push(fx::fade(a, &format!("{seed} fade {key}"), key)?);
    }
    let leave: usize = par(a, &format!("{seed} leave"), &out)?;
    let (enter, body): (usize, usize) = if stagger <= 0 || fire_count <= 1 {
        let mut lit: Vec<usize> = Vec::new();
        for key in keys {
            lit.push(fx::cue(a, &format!("{seed} emit {key}"), key)?);
        }
        (par(a, &format!("{seed} enter"), &lit)?, update)
    } else {
        let enter_idle: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} enter idle")))?;
        let mut sweep: Vec<usize> = Vec::new();
        for (i, key) in keys[..fire_count].iter().enumerate() {
            if i > 0 {
                sweep.push(a.add_node(&counter(&format!("{seed} step {i}"), stagger as f32))?);
            }
            sweep.push(fx::cue(a, &format!("{seed} emit {key}"), key)?);
            if i == fire_count / 2 {
                for light in &keys[fire_count..] {
                    sweep.push(fx::cue(a, &format!("{seed} emit {light}"), light)?);
                }
            }
        }
        sweep.push(a.add_node(&Spec::node(IDLE, &format!("{seed} hold")))?);
        let chain: usize = hook::sequence(a, &format!("{seed} sweep"), &sweep)?;
        let both: usize = a.add_node(&timed(&format!("{seed} run"), &[update, chain]))?;
        (enter_idle, both)
    };
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(enter, "Enter")
            .kid(body, "Update")
            .kid(leave, "Leave"),
    )
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let effect: String = param_str(&CARD, values, "effect", at)?;
    let light: String = param_str(&CARD, values, "light_effect", at)?;
    let bone: String = param_str(&CARD, values, "bone", at)?;
    let raw_offsets: String = param_str(&CARD, values, "offsets_z", at)?;
    let stagger: i32 = param_s32(&CARD, values, "stagger", at)?;
    let commands: Vec<String> = param_str_list(&CARD, values, "commands", at)?;
    if !(0..=30).contains(&stagger) {
        return Err(refuse(format!("stagger needs 0 to 30 frames, not {stagger}")).into());
    }
    for (name, v) in [("effect", &effect), ("bone", &bone)] {
        if !valid_ascii_cmd(v) {
            return Err(refuse(format!("Invalid {name} {v:?}")).into());
        }
    }
    let Some(offsets) = offsets(&raw_offsets) else {
        return Err(refuse(format!("offsets_z needs 1 to 8 numbers separated by commas, not {raw_offsets:?}")).into());
    };
    if commands.is_empty() {
        return Err(refuse("commands is empty".into()).into());
    }
    if commands.iter().collect::<BS<&String>>().len() != commands.len() {
        return Err(refuse("commands lists one command twice".into()).into());
    }
    if !st.elink_adds.is_empty() {
        return Err(refuse("the enemy already has a weapon_vfx card".into()).into());
    }
    let user: String = effect_user(es, &n.base)?.unwrap_or_else(|| n.base.clone());
    let tag: String = if n.actor == user { String::new() } else { format!("_{}", n.actor) };
    let add = |effect: &str, key: String, offset_z: f32| BoneFx { user: user.clone(), effect: effect.to_string(), bone: bone.clone(), key, offset_z };
    let mut adds: Vec<BoneFx> = offsets.iter().enumerate().map(|(i, z)| add(&effect, format!("{FIRE_KEY}{i}{tag}"), *z)).collect();
    if !light.is_empty() {
        adds.push(add(&light, format!("{LIGHT_KEY}{tag}"), offsets[offsets.len() / 2]));
    }
    let link: Vec<u8> = rf.read_zs(elink::FILE)?;
    fx::add_bone_effects(&link, &adds).map_err(|e| refuse(e.to_string()))?;
    let keys: Vec<&str> = adds.iter().map(|x| x.key.as_str()).collect();
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing action root graph"))?;
    if let Some(missing) = commands.iter().find(|c| a.cmd_root(c).is_none()) {
        return Err(refuse(format!("no {missing} action")).into());
    }
    for command in &commands {
        let root: usize = a.cmd_root(command).ok_or(E::Format("Missing action command"))?;
        let state: usize = wrap(a, &format!("{} weapon vfx {command}", n.enemy), root, &keys, offsets.len(), stagger)?;
        set_command(a, command, state)?;
    }
    st.elink_adds = adds;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::custom_enemies::pack::Made;
    use crate::difficulty::elink::{Link, Param};
    use crate::fight::apply::{apply as apply_recipe, stage_many, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe};
    use crate::rsizetable::{self, Rst};
    use crate::sarc;
    use crate::staging::Out;

    const ENEMY: &str = "Enemy_Dinolfos";
    const CLONE: &str = "Enemy_C_FxDinolfos";
    const LIT: [&str; 2] = ["BasicAttack", "RushAttack:Breath"];
    const SHIPPED: [&str; 7] = [
        "BasicAttack",
        "BasicAttack:Fast",
        "BasicAttack:FeintShort",
        "BasicAttack:FeintLong",
        "BasicAttack:FlankDouble",
        "RushAttack",
        "RushAttack:CrossRush",
    ];
    const KEYS: [&str; 6] = [
        "OotrrBladeFire0",
        "OotrrBladeFire1",
        "OotrrBladeFire2",
        "OotrrBladeFire3",
        "OotrrBladeFire4",
        "OotrrBladeLight",
    ];

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn recipe(enemy: &str, edits: &[(&str, J)]) -> Recipe {
        let raw: String = format!(
            r#"{{"format": 2, "enemy": "{enemy}", "base": "{ENEMY}", "changes": [
            {{"op": "behavior", "id": "breath", "card": "projectile_attack", "values": {{"trigger": "RushAttack", "variation": "Breath", "bone": "Chin", "charge": 40, "charge_as": "Uproar"}}}},
            {{"op": "behavior", "id": "blade", "card": "weapon_vfx", "values": {{"effect": "Enm_Fire_Burn_L_00", "light_effect": "Enm_Fire_Burn_PointLight_00", "bone": "Weapon_R", "offsets_z": "0.3,0.6,0.9,1.2,1.5", "stagger": 4, "commands": ["BasicAttack", "RushAttack:Breath"]}}}}
            ]}}"#
        );
        let mut r: Recipe = parse(&raw).unwrap();
        let Some(Change::Behavior { values, .. }) = r.changes.last_mut() else { panic!("the weapon card is last") };
        for (key, v) in edits {
            values.retain(|(k, _)| k != key);
            values.push(((*key).to_string(), v.clone()));
        }
        r
    }

    fn pack_entries(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(ENEMY)).unwrap()).unwrap()
    }

    fn action_root(ap: &Applied) -> Ainb {
        let path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        let a: Ainb = Ainb::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        a
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn named<'a>(a: &'a Ainb, nodes: &[usize], node: &str, input: &str) -> Vec<Option<&'a str>> {
        nodes.iter().filter(|i| a.el_name(**i) == node).map(|i| a.in_str(*i, input)).collect()
    }

    #[test]
    fn feat_weapon_vfx_sweeps_the_blade_during_listed_attacks_only() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        let a: Ainb = action_root(&apply_recipe(&es, &recipe(ENEMY, &[]), &mut rf).unwrap());
        for command in LIT {
            let root: usize = a.cmd_root(command).unwrap();
            assert_eq!(a.el_type(root), STATE, "{command}");
            let parts: Vec<usize> = kids(&a, root);
            assert_eq!(parts.len(), 3, "{command}");
            assert_eq!(a.el_name(parts[0]), IDLE, "{command}");
            let run: Vec<usize> = kids(&a, parts[1]);
            assert_eq!(run.len(), 2, "{command}");
            let sweep: Vec<usize> = kids(&a, run[1]);
            let order: [Option<&str>; 6] = [KEYS[0], KEYS[1], KEYS[2], KEYS[5], KEYS[3], KEYS[4]].map(Some);
            assert_eq!(named(&a, &sweep, fx::EMIT, "XLinkKeyName"), order, "{command}");
            let steps: Vec<Option<f32>> = sweep.iter().map(|i| a.prop_f32(*i, "BaseFrameTime")).filter(Option::is_some).collect();
            assert_eq!(steps, [Some(4.0); 4], "{command}");
            assert_eq!(named(&a, &kids(&a, parts[2]), fx::FADE, "KeyName"), KEYS.map(Some), "{command}");
        }
        assert_eq!(a.find_els(fx::FADE).len(), LIT.len() * KEYS.len());
        assert_eq!(a.find_els(fx::EMIT).into_iter().filter(|i| a.in_str(*i, "XLinkKeyName").is_some_and(|k| KEYS.contains(&k))).count(), LIT.len() * KEYS.len());
    }

    #[test]
    fn feat_weapon_vfx_wraps_each_attack_the_shipped_dinolfos_lists_and_no_other() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        let raw: String = std::fs::read_to_string(PB::from(env!("CARGO_MANIFEST_DIR")).join("../../data/behaviors/Enemy_Dinolfos.json")).unwrap();
        let shipped: Recipe = Layers::enhanced(true).resolve(&parse(&raw).unwrap()).unwrap();
        let a: Ainb = action_root(&apply_recipe(&es, &shipped, &mut rf).unwrap());
        for command in SHIPPED {
            let root: usize = a.cmd_root(command).unwrap();
            assert_eq!(a.el_type(root), STATE, "{command}");
            let parts: Vec<usize> = kids(&a, root);
            assert_eq!(parts.len(), 3, "{command}");
            let run: Vec<usize> = kids(&a, parts[1]);
            assert_eq!(run.len(), 2, "{command}");
            assert_eq!(named(&a, &kids(&a, run[1]), fx::EMIT, "XLinkKeyName").len(), KEYS.len(), "{command}");
            assert_eq!(named(&a, &kids(&a, parts[2]), fx::FADE, "KeyName"), KEYS.map(Some), "{command}");
        }
        assert_eq!(a.find_els(fx::FADE).len(), SHIPPED.len() * KEYS.len());
    }

    #[test]
    fn feat_weapon_vfx_without_stagger_lights_every_offset_at_once() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        let a: Ainb = action_root(&apply_recipe(&es, &recipe(ENEMY, &[("stagger", J::Int(0))]), &mut rf).unwrap());
        let parts: Vec<usize> = kids(&a, a.cmd_root("BasicAttack").unwrap());
        assert_eq!(named(&a, &kids(&a, parts[0]), fx::EMIT, "XLinkKeyName"), KEYS.map(Some));
    }

    #[test]
    fn feat_weapon_vfx_stages_the_blade_effects_and_grows_the_size_entry() {
        let Some(mut rf) = romfs() else { return };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let (r, other): (Recipe, Recipe) = (recipe(ENEMY, &[]), recipe(CLONE, &[("offsets_z", J::from("0.5"))]));
        let (made, _): (Made, Vec<Note>) = stage_many(&mut rf, &|_| None, &rst, &[&r, &other]).unwrap();
        let outs: Vec<&Out> = made.outs.iter().filter(|o| o.path == elink::FILE).collect();
        assert_eq!(outs.len(), 1);
        assert!(outs[0].new > outs[0].old);
        let before: u32 = rst.get(elink::FILE).unwrap();
        pk::sized(&mut rf, &mut rst, &made).unwrap();
        assert!(rst.get(elink::FILE).unwrap() > before);

        let was: Link = Link::parse(&rf.read_zs(elink::FILE).unwrap()).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
        let l: Link = Link::parse(&raw).unwrap();
        assert_eq!(l.write().unwrap(), raw);
        let u: usize = l.user(ENEMY).unwrap();
        assert_eq!(l.users[u].calls.len(), was.users[u].calls.len() + KEYS.len() + 2, "the clone shares the user under keys of its own");
        for (i, user) in l.users.iter().enumerate() {
            assert!(i == u || *user == was.users[i], "another effect user changed");
        }
        let clone_fire: String = format!("{}_{CLONE}", KEYS[0]);
        let own: Vec<(&str, f32)> = KEYS.into_iter().zip([0.3f32, 0.6, 0.9, 1.2, 1.5, 0.9]).chain([(clone_fire.as_str(), 0.5)]).collect();
        for (key, z) in own {
            let c: usize = l.find_key(u, key).unwrap();
            let p: &Param = l.param_at(l.users[u].calls[c].param_pos()).unwrap();
            let effect: &str = if key == LIGHT_KEY { "Enm_Fire_Burn_PointLight_00" } else { "Enm_Fire_Burn_L_00" };
            assert_eq!(p.get(fx::ASSET_NAME).and_then(|v| l.text(v)), Some(key));
            assert_eq!(p.get(fx::RUNTIME_NAME).and_then(|v| l.text(v)), Some(effect), "{key}");
            assert_eq!(p.get(fx::BONE).and_then(|v| l.text(v)), Some("Weapon_R"), "{key}");
            assert_eq!(p.get(fx::POSITION_Z), l.direct_f32(z), "{key}");
            assert!(p.get(fx::DURATION).is_none() && p.get(fx::POSITION_X).is_none(), "{key}");
        }
    }

    #[test]
    fn feat_weapon_vfx_refuses_bad_values_and_unknown_effects() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        for (key, v, why) in [
            ("offsets_z", J::from(""), "1 to 8 numbers"),
            ("offsets_z", J::from("0.3,NaN"), "1 to 8 numbers"),
            ("offsets_z", J::from("0.3,,0.5"), "1 to 8 numbers"),
            ("offsets_z", J::from("0,0,0,0,0,0,0,0,0"), "1 to 8 numbers"),
            ("offsets_z", J::from("0.123457"), "no stored value for the offset 0.123457"),
            ("bone", J::from(""), "Invalid bone"),
            ("effect", J::from(""), "Invalid effect"),
            ("effect", J::from("No_Such_Effect_00"), "plays no effect named No_Such_Effect_00"),
            ("light_effect", J::from("No_Such_Light_00"), "plays no effect named No_Such_Light_00"),
            ("stagger", J::Int(-1), "0 to 30"),
            ("stagger", J::Int(31), "0 to 30"),
            ("commands", J::Arr(Vec::new()), "commands is empty"),
            ("commands", J::Arr(vec![J::from("NoSuchAttack")]), "no NoSuchAttack action"),
            ("commands", J::Arr(vec![J::from("BasicAttack"), J::from("BasicAttack")]), "one command twice"),
        ] {
            let Err(Fail::Refused(r)) = apply_recipe(&es, &recipe(ENEMY, &[(key, v.clone())]), &mut rf) else { panic!("{key} {v} was not refused") };
            assert!(r.text.contains(why), "{key} {v}: {}", r.text);
        }
        let mut twice: Recipe = recipe(ENEMY, &[]);
        let Some(Change::Behavior { card, values, .. }) = twice.changes.last().cloned() else { panic!("the weapon card is last") };
        twice.changes.push(Change::Behavior { id: "blade2".to_string(), card, values });
        assert!(apply_recipe(&es, &twice, &mut rf).err().unwrap().to_string().contains("already has a weapon_vfx card"));
    }
}
