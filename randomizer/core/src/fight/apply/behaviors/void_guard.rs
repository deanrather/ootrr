use super::back_walk::vec3;
use super::ride::{land_on_deck, names_module, stay_at_the_rim};
use super::steer::{f32_le, query, s32_le, VEC3};
use super::*;

const PARAMS: &[ParamDef] = &[
    ParamDef { key: "enabled", title: "Guard Jumps Near Voids", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
];

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "void_jump_guard",
    name: "Void Jump Guard",
    summary: "Look for a floor before a jump and shorten the jump, or jump on the spot, when it would end in a pit.",
    params: PARAMS,
    heap_extra: 0x8000,
};

const F32: usize = 2;
const LATCH: &str = "OutputOnlyOnEnter";
const RAY: &str = "QueryPhysicsRayCastEntity";
const PICK: &str = "QuerySelectF32ByBool";
const LEAST: &str = "QueryMathF32Min2";
const AND: &str = "QueryLogicalConjunction";
const OR: &str = "QueryLogicalDisjunction";
const CALC: &str = "EnemyCommon.common.CalcAngledPosBehindTarget.module";
const SHOT_SPEED: &str = "OneShotPhysicsCctSetForwardSpeedMps";
const SPEED: &str = "SpeedMps";
const VERB_ARGS: &str = "QueryBSAGetActionVerbArgs";
const KNOCK: &str = "QueryDamageCalculatorGetKnockBackDirection";
const FLOOR_LAYERS: i32 = 33;
const ENEMY_LAYER: i32 = 4;
const RAY_UP: f32 = 1.2;
const RAY_DOWN: f32 = -4.5;

type Wire<'a> = (usize, &'a str);

struct Hop {
    inputs: &'static [(usize, &'static str)],
    looks: &'static [f32],
    caps: &'static [f32],
}

enum Edit {
    Land,
    LandOrStop,
    StopOverVoid,
    Hop(Hop),
}

const MODULES: [(&str, Edit); 8] = [
    ("AI/Lizalfos.action.Jump.module.ainb", Edit::Land),
    ("AI/Dinolfos.action.Jump.module.ainb", Edit::Land),
    ("AI/EnemyMiddleBossGerudoThief.action.JumpAttack.module.ainb", Edit::LandOrStop),
    ("AI/Lizalfos.action.JumpOut.module.ainb", Edit::StopOverVoid),
    ("AI/Enemy_Tektite.action.Jump.module.ainb", Edit::Hop(Hop { inputs: &[(1, SPEED)], looks: &[1.15, 2.2], caps: &[1.1] })),
    ("AI/Enemy_Tektite.action.firstJump.module.ainb", Edit::Hop(Hop { inputs: &[(1, SPEED)], looks: &[1.15, 2.2], caps: &[1.1] })),
    (
        "AI/Enemy_Tektite.action.JumpAttack.module.ainb",
        Edit::Hop(Hop { inputs: &[(0, SPEED), (46, "F32"), (93, SPEED), (96, "F32")], looks: &[1.15, 2.2, 3.4], caps: &[1.0, 1.8] }),
    ),
    ("AI/Enemy_Tektite.action.KnockBack.module.ainb", Edit::Hop(Hop { inputs: &[(12, "F32")], looks: &[1.15, 2.5], caps: &[1.0] })),
];

fn bad(why: String) -> Fail {
    E::Msg(format!("{}: {why}", CARD.id)).into()
}

fn only(a: &Ainb, name: &str) -> Result<usize, Fail> {
    match a.find_els(name).as_slice() {
        [i] => Ok(*i),
        v => Err(bad(format!("{} {name} nodes, expected one", v.len()))),
    }
}

fn once<'a>(name: &'a str, seed: &'a str) -> Spec<'a> {
    query(name, seed).prop(BOOL, LATCH, hook::flag(true))
}

fn logic(a: &mut Ainb, name: &str, seed: &str, x: Wire, y: Wire) -> Res<usize> {
    let i: usize = a.add_node(&once(name, seed).constant(BOOL, "ValueA", hook::flag(false)).constant(BOOL, "ValueB", hook::flag(false)).spare(BOOL, "Result"))?;
    a.feed(i, BOOL, "ValueA", x.0, x.1)?;
    a.feed(i, BOOL, "ValueB", y.0, y.1)?;
    Ok(i)
}

fn moved(a: &mut Ainb, seed: &str, at: Wire, by: [f32; 3]) -> Res<usize> {
    let i: usize = a.add_node(&once("QueryMathAddVector3f", seed).constant(VEC3, "InputA", vec3([0.0; 3])).constant(VEC3, "InputB", vec3(by)).spare(VEC3, "Result"))?;
    a.feed(i, VEC3, "InputA", at.0, at.1)?;
    Ok(i)
}

fn floor_under(a: &mut Ainb, seed: &str, at: Wire) -> Res<usize> {
    let top: usize = moved(a, &format!("{seed} top"), at, [0.0, RAY_UP, 0.0])?;
    let low: usize = moved(a, &format!("{seed} low"), at, [0.0, RAY_DOWN, 0.0])?;
    let ray: usize = a.add_node(
        &query(RAY, &format!("{seed} ray"))
            .prop(BOOL, "DebugDraw", hook::flag(false))
            .prop(BOOL, LATCH, hook::flag(true))
            .constant(0, "LayerHitMask", s32_le(FLOOR_LAYERS))
            .constant(0, "SelfLayer", s32_le(ENEMY_LAYER))
            .idle(0, "SelfSubLayer", s32_le(0))
            .idle(0, "SubLayerHitMask", s32_le(0))
            .constant(BOOL, "IsSetEnableHitOverlap", hook::flag(true))
            .idle(BOOL, "IsSetSelfLayer", hook::flag(false))
            .constant(VEC3, "EndPos", vec3([0.0; 3]))
            .constant(VEC3, "StartPos", vec3([0.0; 3]))
            .spare(0, "HitMaterial")
            .spare(BOOL, "IsHit")
            .spare(F32, "Distance")
            .spare(VEC3, "Normal")
            .spare(VEC3, "Position"),
    )?;
    a.feed(ray, VEC3, "EndPos", low, "Result")?;
    a.feed(ray, VEC3, "StartPos", top, "Result")?;
    Ok(ray)
}

fn floor_ahead(a: &mut Ainb, seed: &str, from: Wire, dir: Wire, far: f32) -> Res<usize> {
    let step: usize = a.add_node(&once("QueryMathMulF32AndVector3f", &format!("{seed} step")).constant(F32, "F32", f32_le(far)).constant(VEC3, "Vector", vec3([0.0; 3])).spare(VEC3, "Vector"))?;
    a.feed(step, VEC3, "Vector", dir.0, dir.1)?;
    let at: usize = moved(a, &format!("{seed} at"), from, [0.0; 3])?;
    a.feed(at, VEC3, "InputB", step, "Vector")?;
    floor_under(a, seed, (at, "Result"))
}

fn on_water(a: &mut Ainb) -> Res<usize> {
    let swims: usize = a.add_node(&once("QueryPhysicsCctGetWaterType", "void guard in water").spare(0, "Material").spare(BOOL, "IsInWater"))?;
    let wet: usize = a.add_node(&once("QueryChemicalContactWater", "void guard touches water").spare(BOOL, "IsContactWater"))?;
    logic(a, OR, "void guard on water", (swims, "IsInWater"), (wet, "IsContactWater"))
}

fn pick(a: &mut Ainb, seed: &str, latch: bool, when: Wire, yes: f32, no: f32) -> Res<usize> {
    let i: usize = a.add_node(
        &query(PICK, seed).prop(BOOL, LATCH, hook::flag(latch)).constant(BOOL, "Bool", hook::flag(false)).constant(F32, "A", f32_le(yes)).constant(F32, "B", f32_le(no)).spare(F32, "F32"),
    )?;
    a.feed(i, BOOL, "Bool", when.0, when.1)?;
    Ok(i)
}

struct Old {
    wire: Option<(usize, String)>,
    val: Vec<u8>,
    flags: u32,
}

fn old_in(a: &Ainb, at: Wire) -> Result<Old, Fail> {
    let g: usize = a.find_in(at.0, F32, at.1).ok_or_else(|| bad(format!("node {} has no {}", at.0, at.1)))?;
    let x: crate::ainb::Input = a.input(F32, g).ok_or_else(|| bad(format!("node {} {} is out of range", at.0, at.1)))?;
    let wire: Option<(usize, String)> = match usize::try_from(x.src) {
        Ok(from) if x.flags == 0 => {
            let word: u32 = a.out_word(from, F32, x.plug as usize).ok_or_else(|| bad(format!("node {} {} reads a missing output", at.0, at.1)))?;
            Some((from, a.s(word & !crate::ainb::build::LINKED).to_string()))
        }
        Err(_) if x.src == -1 => None,
        _ => return Err(bad(format!("node {} {} is not one plain value", at.0, at.1))),
    };
    Ok(Old { wire, val: x.val, flags: x.flags })
}

fn carry(a: &mut Ainb, to: Wire, old: &Old) -> Result<(), Fail> {
    if let Some((from, out)) = &old.wire {
        return Ok(a.feed(to.0, F32, to.1, *from, out)?);
    }
    let g: usize = a.find_in(to.0, F32, to.1).ok_or_else(|| bad(format!("node {} has no {}", to.0, to.1)))?;
    a.set_in_val(F32, g, &old.val)?;
    Ok(a.set_in_flags(F32, g, old.flags)?)
}

fn stop_unless(a: &mut Ainb, when: Wire) -> Result<(), Fail> {
    let shot: usize = only(a, SHOT_SPEED)?;
    let old: Old = old_in(a, (shot, SPEED))?;
    let gate: usize = pick(a, "void guard gate", true, when, 0.0, 0.0)?;
    carry(a, (gate, "A"), &old)?;
    a.move_expression(shot, gate)?;
    Ok(a.feed(shot, F32, SPEED, gate, "F32")?)
}

fn shorten(a: &mut Ainb, hop: &Hop) -> Result<(), Fail> {
    let here: usize = a.add_node(&once("QueryActorGetPosition", "void guard here").spare(VEC3, "Position"))?;
    let (dir, out): Wire = if a.find_els(KNOCK).is_empty() {
        (a.add_node(&once("QueryPhysicsCctGetForwardDir", "void guard forward").spare(VEC3, "Vector"))?, "Vector")
    } else {
        (only(a, KNOCK)?, "KnockBackDir")
    };
    let mut reach: Vec<Wire> = Vec::new();
    for (i, far) in hop.looks.iter().enumerate() {
        let ray: usize = floor_ahead(a, &format!("void guard look {i}"), (here, "Position"), (dir, out), *far)?;
        let now: Wire = match reach.last() {
            Some(last) => (logic(a, AND, &format!("void guard reach {i}"), *last, (ray, "IsHit"))?, "Result"),
            None => (ray, "IsHit"),
        };
        reach.push(now);
    }
    let (Some(rim), Some(all)) = (reach.first().copied(), reach.last().copied()) else {
        return Err(bad("a hop has no ray".to_string()));
    };
    let water: usize = on_water(a)?;
    let clear: usize = logic(a, OR, "void guard clear", (water, "Result"), all)?;
    let mut cap: Option<usize> = None;
    for (i, more) in hop.caps.iter().enumerate().skip(1) {
        let next: usize = pick(a, &format!("void guard cap {i}"), true, reach[i], *more, hop.caps[i - 1])?;
        if let Some(last) = cap {
            a.feed(next, F32, "B", last, "F32")?;
        }
        cap = Some(next);
    }
    for (el, name) in hop.inputs {
        let old: Old = old_in(a, (*el, name))?;
        let latch: bool = old.wire.is_none();
        let least: usize = a.add_node(&query(LEAST, &format!("void guard least {el}")).prop(BOOL, LATCH, hook::flag(latch)).constant(F32, "a", f32_le(0.0)).constant(F32, "b", f32_le(hop.caps[0])).spare(F32, "F32"))?;
        carry(a, (least, "a"), &old)?;
        if let Some(c) = cap {
            a.feed(least, F32, "b", c, "F32")?;
        }
        let near: usize = pick(a, &format!("void guard near {el}"), latch, rim, 0.0, 0.0)?;
        a.feed(near, F32, "A", least, "F32")?;
        let gate: usize = pick(a, &format!("void guard gate {el}"), latch, (clear, "Result"), 0.0, 0.0)?;
        carry(a, (gate, "A"), &old)?;
        a.feed(gate, F32, "B", near, "F32")?;
        a.feed(*el, F32, name, gate, "F32")?;
    }
    Ok(())
}

fn edit(a: &mut Ainb, path: &str, how: &Edit) -> Result<(), Fail> {
    match how {
        Edit::Land => land_on_deck(a, path)?,
        Edit::LandOrStop => {
            land_on_deck(a, path)?;
            let calc: usize = only(a, CALC)?;
            stop_unless(a, (calc, "CanReachPos"))?;
        }
        Edit::StopOverVoid => {
            let args: usize = only(a, VERB_ARGS)?;
            let ray: usize = floor_under(a, "void guard landing", (args, "TargetPos"))?;
            stop_unless(a, (ray, "IsHit"))?;
        }
        Edit::Hop(hop) => shorten(a, hop)?,
    }
    let faults: Vec<String> = audit(a);
    if faults.is_empty() { Ok(()) } else { Err(bad(format!("{path} is broken: {}", faults.join(", ")))) }
}

pub(super) fn apply(def: &BehaviorCardDef, base_pack: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)], notes: &mut Vec<Note>) -> Result<(), Fail> {
    if !param_bool(def, values, "enabled", at)? {
        notes.push(Note { change: at, text: "void_jump_guard is disabled, nothing changed".to_string() });
        return Ok(());
    }
    stay_at_the_rim(base_pack, n, st)?;
    let mut guarded: usize = 0;
    for (path, how) in &MODULES {
        if !names_module(base_pack, st, path)? {
            continue;
        }
        let new: String = ensure_global_or_pack_ainb(base_pack, rf, n, st, path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(*path).ok_or(E::Format("void_jump_guard: jump graph missing"))?;
        edit(a, path, how)?;
        repoint_module_including_global_brain(base_pack, rf, n, st, path, &new, at, CARD.id)?;
        guarded += 1;
    }
    if guarded == 0 {
        return Err(Refusal::new(Kind::Graph, format!("{} has no jump this card can guard", n.base)).at_change(at).at_card(CARD.id).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom_enemies::shipped_in_place;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe, FORMAT_V2};

    const CUSTOM: [&str; 4] = [
        include_str!("../../../../../../data/behaviors/Enemy_C_TektiteRed.json"),
        include_str!("../../../../../../data/behaviors/Enemy_C_TektiteBlue.json"),
        include_str!("../../../../../../data/behaviors/Enemy_C_MiddleBossLizalfos.json"),
        include_str!("../../../../../../data/behaviors/Enemy_C_Gerudo.json"),
    ];
    const VANILLA: [&str; 2] = ["Enemy_Lizalfos", "Enemy_Dinolfos"];
    const OLD: f32 = 4.0;

    struct Spot {
        floor: f32,
        water: &'static str,
        reach: bool,
    }

    struct Built {
        name: String,
        es: Vec<Entry>,
        ap: Applied,
    }

    fn card(id: &str) -> Change {
        Change::Behavior { id: id.to_string(), card: id.to_string(), values: Vec::new() }
    }

    fn vanilla(enemy: &str, more: &[Change]) -> (Recipe, Layers) {
        let blank: Recipe = Recipe { format: FORMAT_V2, enemy: enemy.to_string(), base: enemy.to_string(), changes: Vec::new(), enhanced: Vec::new(), multiplayer: Vec::new(), inherit_base_layers: true, layout: None };
        let r: Recipe = shipped_in_place().unwrap().into_iter().find(|r| r.enemy == enemy).unwrap_or(blank);
        let mut layers: Layers = Layers::default();
        layers.riding.insert(enemy.to_string(), more.to_vec());
        (r, layers)
    }

    fn built() -> Option<(Romfs, Vec<Built>)> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if !dir.is_dir() {
            return None;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let mut todo: Vec<(Recipe, Layers)> = CUSTOM.iter().map(|t| (parse(t).unwrap(), Layers::default())).collect();
        for enemy in VANILLA {
            todo.push(vanilla(enemy, &[card(CARD.id)]));
            todo.push(vanilla(enemy, &[card("ride_moving_floor"), card(CARD.id)]));
        }
        let mut out: Vec<Built> = Vec::new();
        for on in [false, true] {
            for (r, more) in &todo {
                let layers: Layers = Layers { riding: more.riding.clone(), ..Layers::enhanced(on) };
                let full: Recipe = layers.resolve(r).unwrap();
                let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&r.base)).unwrap()).unwrap();
                let ap: Applied = apply_recipe(&es, &full, &mut rf).unwrap_or_else(|e| panic!("{} enhanced {on}: {e}", r.enemy));
                out.push(Built { name: format!("{} enhanced {on}", r.enemy), es, ap });
            }
        }
        assert_eq!(out.len(), 16);
        Some((rf, out))
    }

    fn graph(es: &[Entry], path: &str) -> Ainb {
        Ainb::parse(&find_entry(es, path).unwrap().data).unwrap()
    }

    fn module(b: &Built, kind: &str, action: &str) -> Option<Ainb> {
        let own: Vec<&String> = b.ap.own.iter().filter(|p| file(p).starts_with(kind) && p.contains(&format!(".action.{action}.module"))).collect();
        assert!(own.len() < 2, "{}: {own:?}", b.name);
        let path: &String = own.first()?;
        let called: bool = b.ap.own.iter().filter(|p| p.ends_with(".ainb")).any(|p| files(&graph(&b.ap.entries, p)).contains(&file(path)));
        assert!(called, "{}: nothing calls {path}", b.name);
        Some(graph(&b.ap.entries, path))
    }

    fn link(a: &Ainb, el: usize, k: usize, name: &str) -> Result<(usize, String), crate::ainb::Input> {
        let x: crate::ainb::Input = a.input(k, a.find_in(el, k, name).unwrap()).unwrap();
        match usize::try_from(x.src) {
            Ok(s) => Ok((s, a.s(a.out_word(s, k, x.plug as usize).unwrap() & !crate::ainb::build::LINKED).to_string())),
            Err(_) => Err(x),
        }
    }

    fn vector(a: &Ainb, el: usize, name: &str) -> [f32; 2] {
        match link(a, el, VEC3, name) {
            Err(x) => {
                let c: Vec<f32> = x.val.chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                assert_eq!((c[0], c[2]), (0.0, 0.0));
                [0.0, c[1]]
            }
            Ok((s, out)) => match (a.el_name(s), out.as_str()) {
                ("QueryMathAddVector3f", _) => {
                    let (p, q): ([f32; 2], [f32; 2]) = (vector(a, s, "InputA"), vector(a, s, "InputB"));
                    [p[0] + q[0], p[1] + q[1]]
                }
                ("QueryMathMulF32AndVector3f", _) => {
                    let d: [f32; 2] = vector(a, s, "Vector");
                    let far: f32 = number(a, s, "F32", &Spot { floor: 0.0, water: "", reach: false });
                    [d[0] * far, d[1] * far]
                }
                ("QueryActorGetPosition", "Position") | (VERB_ARGS, "TargetPos") => [0.0, 0.0],
                ("QueryPhysicsCctGetForwardDir", "Vector") | (KNOCK, "KnockBackDir") => [1.0, 0.0],
                other => panic!("a ray reads {other:?}"),
            },
        }
    }

    fn truth(a: &Ainb, el: usize, name: &str, at: &Spot) -> bool {
        let (s, out): (usize, String) = link(a, el, BOOL, name).unwrap_or_else(|_| panic!("{name} of {el} is not linked"));
        match (a.el_name(s), out.as_str()) {
            (AND, _) => truth(a, s, "ValueA", at) && truth(a, s, "ValueB", at),
            (OR, _) => truth(a, s, "ValueA", at) || truth(a, s, "ValueB", at),
            ("QueryPhysicsCctGetWaterType", "IsInWater") | ("QueryChemicalContactWater", "IsContactWater") => at.water == out,
            (CALC, "CanReachPos") => at.reach,
            (RAY, "IsHit") => {
                let (from, to): ([f32; 2], [f32; 2]) = (vector(a, s, "StartPos"), vector(a, s, "EndPos"));
                assert_eq!((from[0], from[1], to[1]), (to[0], RAY_UP, RAY_DOWN));
                assert_eq!((a.in_s32(s, "LayerHitMask"), a.in_s32(s, "SelfLayer")), (Some(33), Some(4)));
                assert_eq!(link(a, s, BOOL, "IsSetEnableHitOverlap").unwrap_err().val, hook::flag(true));
                let names: Vec<&str> = a.slots(s)[0].iter().map(|p| p.name).collect();
                assert_eq!(names, vec!["DebugDraw", LATCH]);
                assert_eq!((a.prop_bool(s, "DebugDraw"), a.prop_bool(s, LATCH)), (Some(false), Some(true)));
                from[0] <= at.floor
            }
            other => panic!("a gate reads {other:?}"),
        }
    }

    fn number(a: &Ainb, el: usize, name: &str, at: &Spot) -> f32 {
        match link(a, el, F32, name) {
            Err(x) if x.flags == crate::ainb::build::CONST => f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]),
            Err(_) => OLD,
            Ok((s, _)) => match a.el_name(s) {
                PICK => number(a, s, if truth(a, s, "Bool", at) { "A" } else { "B" }, at),
                LEAST => number(a, s, "a", at).min(number(a, s, "b", at)),
                _ => OLD,
            },
        }
    }

    fn check_hop(b: &Built, action: &str, inputs: &[Wire], want: &[(f32, f32)]) {
        let a: Ainb = module(b, "Enemy_Tektite", action).unwrap_or_else(|| panic!("{} has no {action}", b.name));
        for (el, name) in inputs {
            for (floor, speed) in want {
                assert_eq!(number(&a, *el, name, &Spot { floor: *floor, water: "", reach: false }), *speed, "{} {action} {el} with {floor} m of floor", b.name);
            }
            for water in ["IsInWater", "IsContactWater"] {
                assert_eq!(number(&a, *el, name, &Spot { floor: 0.0, water, reach: false }), OLD, "{} {action} {el} with {water}", b.name);
            }
        }
        let first: usize = graph(&b.es, &format!("{AI_DIR}Enemy_Tektite.action.{action}.module.ainb")).els.len();
        let live: Vec<&str> = (first..a.els.len()).filter(|&i| a.prop_bool(i, LATCH) != Some(true)).map(|i| a.el_name(i)).collect();
        let ramps: bool = matches!(action, "Jump" | "JumpAttack");
        assert_eq!(live.len(), if ramps { 3 * inputs.len() } else { 0 }, "{} {action}: {live:?}", b.name);
        assert!(live.iter().all(|n| [PICK, LEAST].contains(n)), "{} {action}: {live:?}", b.name);
    }

    #[test]
    fn feat_a_tektite_hop_or_knockback_stops_or_shortens_where_the_floor_ends_and_never_on_water() {
        let Some((_, all)) = built() else { return };
        let teks: Vec<&Built> = all.iter().filter(|b| b.name.contains("Tektite")).collect();
        assert_eq!(teks.len(), 4);
        for b in teks {
            let hop: [(f32, f32); 3] = [(9.0, OLD), (2.0, 1.1), (1.0, 0.0)];
            check_hop(b, "Jump", &[(1, SPEED)], &hop);
            check_hop(b, "firstJump", &[(1, SPEED)], &hop);
            check_hop(b, "JumpAttack", &[(0, SPEED), (46, "F32"), (93, SPEED), (96, "F32")], &[(9.0, OLD), (3.0, 1.8), (2.0, 1.0), (1.0, 0.0)]);
            check_hop(b, "KnockBack", &[(12, "F32")], &[(9.0, OLD), (2.0, 1.0), (1.0, 0.0)]);
        }
    }

    fn check_shot(b: &Built, a: &Ainb, go: &Spot, stop: &Spot) {
        let shot: usize = only(a, SHOT_SPEED).unwrap_or_else(|_| panic!("{}", b.name));
        assert_eq!((number(a, shot, SPEED, go), number(a, shot, SPEED, stop)), (OLD, 0.0), "{}", b.name);
        let (gate, _): (usize, String) = link(a, shot, F32, SPEED).unwrap_or_else(|_| panic!("{}", b.name));
        assert_eq!(a.prop_bool(gate, LATCH), Some(true), "{}", b.name);
        assert_eq!((a.els[shot][0x18..0x1c].to_vec(), a.els[gate][0x18..0x1c].to_vec()), (vec![0, 0, 0, 0], vec![1, 0, 4, 0]), "{}: the expression did not move", b.name);
    }

    #[test]
    fn feat_a_lizalfos_dinolfos_or_gerudo_never_jumps_to_a_spot_with_no_floor() {
        let Some((_, all)) = built() else { return };
        let over: Spot = Spot { floor: -1.0, water: "", reach: false };
        let land: Spot = Spot { floor: 9.0, water: "", reach: true };
        let mut seen: Vec<(&str, bool)> = Vec::new();
        for b in all.iter().filter(|b| !b.name.contains("Tektite")) {
            for (kind, action) in [("Lizalfos", "Jump"), ("Dinolfos", "Jump"), ("EnemyMiddleBossGerudoThief", "JumpAttack")] {
                let Some(a) = module(b, kind, action) else { continue };
                let flags: Vec<bool> = (0..a.els.len()).filter_map(|i| a.prop_bool(i, "IsFallbackToTargetPos")).collect();
                assert_eq!(flags, vec![false], "{} {kind} {action}", b.name);
                if kind.contains("Gerudo") {
                    check_shot(b, &a, &land, &over);
                }
                seen.push((kind, false));
            }
            if let Some(a) = module(b, "Lizalfos", "JumpOut") {
                check_shot(b, &a, &land, &over);
                seen.push(("Lizalfos", true));
            }
            let want: &[&str] = if b.name.contains("Gerudo") { &[] } else { &["JumpOut"] };
            assert!(want.iter().all(|w| module(b, "Lizalfos", w).is_some()), "{}", b.name);
        }
        let count = |want: (&str, bool)| -> usize { seen.iter().filter(|s| **s == want).count() };
        assert_eq!((count(("EnemyMiddleBossGerudoThief", false)), count(("Dinolfos", false)), count(("Lizalfos", true))), (2, 4, 10));
        assert!(count(("Lizalfos", false)) >= 6);
    }

    #[test]
    fn feat_the_card_is_refused_on_an_enemy_with_no_jump_it_can_guard() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from).filter(|d| d.is_dir()) else { return };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Stalfos")).unwrap()).unwrap();
        let (r, layers): (Recipe, Layers) = vanilla("Enemy_Stalfos", &[card(CARD.id)]);
        let Err(e) = apply_recipe(&es, &layers.resolve(&r).unwrap(), &mut rf) else { panic!("a Stalfos took the card") };
        assert!(e.to_string().contains("no jump this card can guard"), "{e}");
    }

    #[test]
    fn feat_every_guarded_kind_builds_clean_stops_sliding_off_a_rim_and_leaves_the_games_own_graphs_alone() {
        let Some((mut rf, all)) = built() else { return };
        let global: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        for b in &all {
            for p in b.ap.own.iter().filter(|p| p.ends_with(".ainb")) {
                let a: Ainb = graph(&b.ap.entries, p);
                assert!(audit(&a).is_empty(), "{} {p}: {:?}", b.name, audit(&a));
                let mine: bool = (0..a.els.len()).any(|i| [PICK, RAY].contains(&a.el_name(i))) && p.contains(".action.");
                for i in 0..a.els.len() {
                    let (r, l): (Vec<u16>, Vec<u16>) = (a.queries_read(i), a.queries_listed(i));
                    assert!(r.iter().all(|q| l.contains(q)), "{} {p} node {i}: reads {r:?}, lists {l:?}", b.name);
                    assert!(!mine || l.iter().all(|q| r.contains(q)), "{} {p} node {i}: reads {r:?}, lists {l:?}", b.name);
                }
                assert!(!b.es.iter().chain(&global).any(|e| e.name == *p), "{}: {p} is a file of the game", b.name);
            }
            for e in b.es.iter().filter(|e| e.name.ends_with(".ainb")) {
                assert!(find_entry(&b.ap.entries, &e.name).unwrap().data == e.data, "{}: {} changed", b.name, e.name);
            }
            assert!(b.ap.extra_packs.iter().all(|x| !x.actor.contains("Global") && !x.actor.starts_with("Enemy_Tektite_")), "{}", b.name);
            assert!(b.ap.heap_extra >= CARD.heap_extra, "{}", b.name);
            let rims: Vec<Nd> = b.ap.own.iter().filter(|p| p.contains("CharacterControllerParam")).map(|p| By::parse(&find_entry(&b.ap.entries, p).unwrap().data).unwrap().root).collect();
            let kinds: Vec<Option<&Nd>> = rims.iter().map(|r| r.get("UpdateComponentParam").and_then(|u| u.get("GroundEdgeUnstucker")).and_then(|u| u.get("UnstuckerType"))).collect();
            assert_eq!(kinds, vec![Some(&Nd::U32(3_069_107_721))], "{}", b.name);
        }
    }
}
