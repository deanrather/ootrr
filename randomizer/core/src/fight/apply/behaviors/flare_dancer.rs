use super::super::{ExtraPack, ACTOR_HOLDER, GPT_REF};
use super::*;

const HELD: &str = "ActorHoldSettings";
const KEY: &str = "FireBody";
const PARAM: &str = "FlareDancerFireBodyParam";
const PHASES: &str = "PhaseParams";
const KEEP_S32: i32 = -1;
const KEEP_F32: f32 = -1.0;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "flare_dancer_fire_body",
    name: "Flare Dancer Fire Body",
    summary: "Give a custom Flare Dancer its own copy of the fire body it rides, and tune that copy. The Fire Temple minibosses keep theirs.",
    params: &[
        ParamDef { key: "opening_shots_first", title: "Phase 1 shots, first battle", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(KEEP_S32), tried: Tried::No, choices: &[], note: "0 to 8 fireballs as it appears, when FlareDancer_IsFirstBattle is set. -1 keeps the game's value." },
        ParamDef { key: "opening_shots_later", title: "Phase 1 shots, later battles", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(KEEP_S32), tried: Tried::No, choices: &[], note: "0 to 8 fireballs as it appears. A placed Flare Dancer uses this one. -1 keeps the game's value." },
        ParamDef { key: "spin_exit_frames", title: "Run after the spin", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(KEEP_F32), tried: Tried::No, choices: &[], note: "15 to 180 frames it keeps circling after a spin before it stops. -1 keeps the game's value." },
        ParamDef { key: "final_orbit_radius", title: "Phase 3 circle", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(KEEP_F32), tried: Tried::No, choices: &[], note: "3.5 to 9 metres, for later battles. -1 keeps the game's value." },
        ParamDef { key: "shot_gap_frames", title: "Gap between fireballs", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(KEEP_F32), tried: Tried::No, choices: &[], note: "0 to 20 frames between the fireballs of one volley. -1 keeps the game's value." },
    ],
    heap_extra: 0,
};

struct Tuning {
    first: i32,
    later: i32,
    spin: f32,
    radius: f32,
    gap: f32,
}

fn read(values: &[(String, J)], at: usize) -> Result<Tuning, Fail> {
    let t: Tuning = Tuning {
        first: param_s32(&CARD, values, "opening_shots_first", at)?,
        later: param_s32(&CARD, values, "opening_shots_later", at)?,
        spin: param_f32(&CARD, values, "spin_exit_frames", at)?,
        radius: param_f32(&CARD, values, "final_orbit_radius", at)?,
        gap: param_f32(&CARD, values, "shot_gap_frames", at)?,
    };
    let rules: [(bool, &str); 5] = [
        (t.first == KEEP_S32 || (0..=8).contains(&t.first), "Use 0 to 8 fireballs for the first battle"),
        (t.later == KEEP_S32 || (0..=8).contains(&t.later), "Use 0 to 8 fireballs for later battles"),
        (t.spin == KEEP_F32 || (15.0..=180.0).contains(&t.spin), "Use 15 to 180 frames for the run after the spin"),
        (t.radius == KEEP_F32 || (3.5..=9.0).contains(&t.radius), "Use 3.5 to 9 metres for the phase 3 circle"),
        (t.gap == KEEP_F32 || (0.0..=20.0).contains(&t.gap), "Use 0 to 20 frames between fireballs"),
    ];
    match rules.iter().find(|(ok, _)| !ok) {
        Some((_, why)) => Err(Refusal::new(Kind::BadValue, (*why).to_string()).at_change(at).at_card(CARD.id).into()),
        None => Ok(t),
    }
}

fn param_path(es: &[Entry], actor: &str) -> Res<(String, String)> {
    let table: String = refd_opt(es, &pk::actor_file(actor), &format!("Components/{GPT_REF}")).ok_or(E::Format("flare_dancer_fire_body: the fire body has no GameParameterTable"))?;
    let param: String = refd_opt(es, &table, &format!("Components/{PARAM}")).ok_or(E::Format("flare_dancer_fire_body: the fire body has no FlareDancerFireBodyParam"))?;
    Ok((table, param))
}

fn copy_body(rf: &mut Romfs, st: &mut State, from: &str, body: &str) -> Result<(), Fail> {
    let base: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(from))?)?;
    let (table_old, param_old): (String, String) = param_path(&base, from)?;
    let (table_new, param_new): (String, String) = (table_old.replace(from, body), param_old.replace(from, body));
    if table_new == table_old || param_new == param_old {
        return Err(E::Format("flare_dancer_fire_body: the fire body's files are not named after it").into());
    }
    let mut table: By = By::parse(&find_entry(&base, &table_old)?.data)?;
    table.root.get_mut("Components").ok_or(E::Format("flare_dancer_fire_body: the GameParameterTable has no Components"))?.set(PARAM, Nd::Str(format!("?{param_new}")));
    let mut entries: Vec<Entry> = base.clone();
    entries.push(Entry { name: param_new, data: find_entry(&base, &param_old)?.data.clone() });
    entries.push(Entry { name: table_new.clone(), data: table.write()? });
    entries.push(Entry { name: pk::actor_file(body), data: pk::actor_param_with(from, &[(GPT_REF, format!("?{table_new}"))])? });
    st.add_extra_pack(body.to_string(), Some(from.to_string()), base, entries);
    Ok(())
}

fn phase(y: &mut By, i: usize) -> Res<&mut Nd> {
    y.root.get_mut(PHASES).and_then(Nd::as_arr_mut).and_then(|p| p.get_mut(i)).ok_or(E::Format("flare_dancer_fire_body: the fire body has fewer than three phases"))
}

fn tune(y: &mut By, t: &Tuning) -> Res<()> {
    for (key, shots) in [("CenterWaitFireBallShootNum1st", t.first), ("CenterWaitFireBallShootNum2nd", t.later)] {
        if shots != KEEP_S32 {
            set_int(phase(y, 0)?, key, shots);
        }
    }
    if t.radius != KEEP_F32 {
        phase(y, 2)?.set("MoveRadius2nd", Nd::Arr(vec![Nd::F32(t.radius)]));
    }
    if t.spin != KEEP_F32 {
        y.root.set("RotateAttackAfterTurnTime", Nd::F32(t.spin));
    }
    if t.gap != KEEP_F32 {
        for key in ["FireBallShootInterval", "AppearFireballShootInterval"] {
            y.root.set(key, Nd::F32(t.gap));
        }
    }
    Ok(())
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let t: Tuning = read(values, at)?;
    let refuse = |why: String| -> Fail { Refusal::new(Kind::BadValue, why).at_change(at).at_card(CARD.id).into() };
    let body: String = format!("{}_{KEY}", n.enemy);
    if n.in_place || rf.has(&pk::pack_of(&body))? {
        return Err(refuse(format!("{}: only a custom Flare Dancer can use this", n.base)));
    }
    let holder: String = st.resolve_and_wire_data(es, n, ACTOR_HOLDER, at)?;
    let (_, held): &mut (String, By) = st.bymls.get_mut(&holder).ok_or(E::Format("flare_dancer_fire_body: ActorHolderParam missing"))?;
    let slot: &mut Nd = held.root.get_mut(HELD).and_then(|h| h.get_mut(KEY)).ok_or_else(|| refuse(format!("{} holds no {KEY}", n.enemy)))?;
    if !st.extra_packs.iter().any(|p| p.actor == body) {
        let old: String = slot.get("Actor").and_then(Nd::as_str).unwrap_or_default().to_string();
        let from: &str = old
            .strip_prefix("Work/Actor/")
            .and_then(|s| s.strip_suffix(".engine__actor__ActorParam.gyml"))
            .ok_or(E::Format("flare_dancer_fire_body: the held fire body is not an actor file"))?;
        slot.set("Actor", Nd::Str(pk::work(&pk::actor_file(&body))));
        copy_body(rf, st, from, &body)?;
    }
    let pack: &mut ExtraPack = st.extra_packs.iter_mut().find(|p| p.actor == body).ok_or(E::Format("flare_dancer_fire_body: the fire body's pack is missing"))?;
    let (_, param): (String, String) = param_path(&pack.entries, &body)?;
    let entry: &mut Entry = pack.entries.iter_mut().find(|e| e.name == param).ok_or(E::Format("flare_dancer_fire_body: the copied values are missing"))?;
    let mut y: By = By::parse(&entry.data)?;
    tune(&mut y, &t)?;
    entry.data = y.write()?;
    Ok(())
}
