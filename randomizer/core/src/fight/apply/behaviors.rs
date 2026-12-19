use std::collections::BTreeSet as BS;

use super::{Fail, Names, Note, State, SLOPE_REF};
use crate::ainb::Ainb;
use crate::byml::{Byml as By, Node as Nd};
use crate::error::Error as E;
use crate::fight::cards::{Tried, Type, Unit};
use crate::fight::recipe::{Kind, Refusal};
use crate::json::Json as J;
use crate::sarc::Entry;

const BOOL: usize = 1;
const INDOOR_QUERY: &str = "QueryTargetIsIndoor";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamDefault {
    F32(f32),
    S32(i32),
    Bool(bool),
    Str(&'static str),
}

impl ParamDefault {
    pub fn to_json(self) -> J {
        match self {
            ParamDefault::F32(v) => J::Num(f64::from(v)),
            ParamDefault::S32(v) => J::Int(i64::from(v)),
            ParamDefault::Bool(v) => J::Bool(v),
            ParamDefault::Str(v) => J::from(v),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamDef {
    pub key: &'static str,
    pub title: &'static str,
    pub unit: Unit,
    pub ty: Type,
    pub default: ParamDefault,
    pub tried: Tried,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BehaviorCardDef {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub params: &'static [ParamDef],
}

const SLOPE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "max_pitch_deg", title: "Max Pitch", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::Yes },
    ParamDef { key: "max_roll_deg", title: "Max Roll", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::Yes },
    ParamDef { key: "lerp_ratio", title: "Fit Lerp Ratio", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.15), tried: Tried::Yes },
    ParamDef { key: "ray_len", title: "Ray Length", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::Yes },
    ParamDef { key: "ray_y_offset", title: "Ray Start Y Offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes },
    ParamDef { key: "bone_name", title: "Ray Cast Bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Root"), tried: Tried::Yes },
    ParamDef { key: "allow_stranding", title: "Allow Stranding", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

const INDOOR_PARAMS: &[ParamDef] = &[
    ParamDef { key: "enabled", title: "Ignore Indoor Check", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

pub const CARDS: &[BehaviorCardDef] = &[
    BehaviorCardDef {
        id: "slope_alignment",
        name: "Slope Alignment",
        summary: "Tilt the enemy model to match sloped terrain using FittingModelToSlopeParam.",
        params: SLOPE_PARAMS,
    },
    BehaviorCardDef {
        id: "ignore_indoor_check",
        name: "Ignore Indoor Check",
        summary: "Force all QueryTargetIsIndoor readers to false so the enemy acts normally indoors.",
        params: INDOOR_PARAMS,
    },
];

pub fn catalog() -> &'static [BehaviorCardDef] {
    CARDS
}

pub fn find(id: &str) -> Option<&'static BehaviorCardDef> {
    CARDS.iter().find(|c| c.id == id)
}

fn value_fits(ty: Type, v: &J) -> bool {
    match (ty, v) {
        (Type::F32, J::Int(_)) => true,
        (Type::F32, J::Num(f)) => f.is_finite(),
        (Type::S32, J::Int(i)) => i32::try_from(*i).is_ok(),
        (Type::S32, J::Num(f)) => f.fract() == 0.0 && f.abs() < 2e9,
        (Type::Bool, J::Bool(_)) => true,
        (Type::Str, J::Str(_)) => true,
        _ => false,
    }
}

pub fn check_card(card: &str, values: &[(String, J)]) -> Result<(), Refusal> {
    let Some(def) = find(card) else {
        return Err(Refusal::new(Kind::NoCard, format!("unknown behavior card {card}")).at_card(card));
    };
    for (k, v) in values {
        let Some(p) = def.params.iter().find(|p| p.key == k.as_str()) else {
            return Err(Refusal::new(Kind::NoInput, format!("behavior {card} has no parameter named {k}")).at_card(card));
        };
        if !value_fits(p.ty, v) {
            return Err(Refusal::new(Kind::BadValue, format!("behavior {card}.{k} does not accept {v}")).at_card(card));
        }
    }
    Ok(())
}

fn raw_val<'a>(values: &'a [(String, J)], key: &str) -> Option<&'a J> {
    values.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn param_def(def: &BehaviorCardDef, key: &str) -> Result<&'static ParamDef, Fail> {
    def.params
        .iter()
        .find(|p| p.key == key)
        .ok_or_else(|| E::Msg(format!("behavior {}: missing param def {key}", def.id)).into())
}

fn param_f32(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<f32, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Int(i) => Ok(*i as f32),
            J::Num(f) if f.is_finite() => Ok(*f as f32),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a number", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::F32(f) => Ok(f),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not f32", def.id)).into()),
    }
}

fn param_bool(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<bool, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Bool(b) => Ok(*b),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a boolean", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::Bool(b) => Ok(b),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not bool", def.id)).into()),
    }
}

fn param_str(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<String, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Str(s) => Ok(s.clone()),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a string", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::Str(s) => Ok(s.to_string()),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not str", def.id)).into()),
    }
}

pub(super) fn apply(
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    card: &str,
    values: &[(String, J)],
    notes: &mut Vec<Note>,
) -> Result<(), Fail> {
    check_card(card, values).map_err(|e| e.at_change(at))?;
    let def: &BehaviorCardDef = find(card).ok_or_else(|| Refusal::new(Kind::NoCard, format!("unknown behavior card {card}")).at_change(at).at_card(card))?;
    match def.id {
        "slope_alignment" => apply_slope_alignment(def, n, st, at, values),
        "ignore_indoor_check" => apply_ignore_indoor_check(def, base_pack, n, st, at, values, notes),
        other => Err(Refusal::new(Kind::NoCard, format!("unknown behavior card {other}")).at_change(at).at_card(other).into()),
    }
}

fn slope_file(enemy: &str) -> String {
    format!("Game/FittingModelToSlopeParam/{enemy}.game__component__FittingModelToSlopeParam.bgyml")
}

fn apply_slope_alignment(def: &BehaviorCardDef, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let max_pitch_deg: f32 = param_f32(def, values, "max_pitch_deg", at)?;
    let max_roll_deg: f32 = param_f32(def, values, "max_roll_deg", at)?;
    let lerp_ratio: f32 = param_f32(def, values, "lerp_ratio", at)?;
    let ray_len: f32 = param_f32(def, values, "ray_len", at)?;
    let ray_y_offset: f32 = param_f32(def, values, "ray_y_offset", at)?;
    let bone_name: String = param_str(def, values, "bone_name", at)?;
    let allow_stranding: bool = param_bool(def, values, "allow_stranding", at)?;
    let y: By = By {
        root: Nd::Map(vec![
            ("ApplyToPitch".to_string(), Nd::Bool(true)),
            ("ApplyToRoll".to_string(), Nd::Bool(true)),
            ("IsAllowStranding".to_string(), Nd::Bool(allow_stranding)),
            ("IsDefaultEnable".to_string(), Nd::Bool(true)),
            ("IsDisableInEvent".to_string(), Nd::Bool(true)),
            ("LerpRatioUntilFit".to_string(), Nd::F32(lerp_ratio)),
            ("MaxPitchDegree".to_string(), Nd::F32(max_pitch_deg)),
            ("MaxRollDegree".to_string(), Nd::F32(max_roll_deg)),
            ("RayCastBoneName".to_string(), Nd::Str(bone_name)),
            ("RayCastLength".to_string(), Nd::F32(ray_len)),
            ("RayCastStartPosYOffset".to_string(), Nd::F32(ray_y_offset)),
        ]),
        version: 7,
        big: false,
    };
    let sf: String = slope_file(&n.enemy);
    st.bymls.insert(sf.clone(), (sf.clone(), y));
    st.set_actor_ref(SLOPE_REF, &sf);
    Ok(())
}

fn indoor_readers(a: &Ainb) -> Vec<(usize, String)> {
    let queries: Vec<usize> = a.find_els(INDOOR_QUERY);
    if queries.is_empty() {
        return Vec::new();
    }
    let mut cut: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let Some(x) = a.input(BOOL, g) else {
                continue;
            };
            if queries.iter().any(|&q| x.src == q as i16) {
                cut.push((i, a.s(x.name).to_string()));
            }
        }
    }
    cut
}

fn apply_ignore_indoor_check(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
    notes: &mut Vec<Note>,
) -> Result<(), Fail> {
    let enabled: bool = param_bool(def, values, "enabled", at)?;
    if !enabled {
        notes.push(Note { change: at, text: "ignore_indoor_check is disabled, nothing changed".to_string() });
        return Ok(());
    }
    let hits: Vec<String> = base_pack
        .iter()
        .filter(|e| e.name.ends_with(".ainb"))
        .filter(|e| e.data.windows(INDOOR_QUERY.len()).any(|w| w == INDOOR_QUERY.as_bytes()))
        .map(|e| e.name.clone())
        .collect();
    let mut touched: usize = 0;
    for old_path in hits {
        let has_readers: bool = if let Some((_, a)) = st.ainbs.get(&old_path) {
            !indoor_readers(a).is_empty()
        } else {
            let Some(e) = base_pack.iter().find(|e| e.name == old_path) else {
                continue;
            };
            let a: Ainb = Ainb::parse(&e.data)?;
            !indoor_readers(&a).is_empty()
        };
        if !has_readers {
            continue;
        }
        let new_path: String = st.ensure_ainb(base_pack, n, &old_path)?;
        if let Some((_, a)) = st.ainbs.get_mut(&old_path) {
            let cut: Vec<(usize, String)> = indoor_readers(a);
            for (el, name) in &cut {
                a.force_bool(*el, name, false)?;
            }
        }
        st.repoint_ainb(base_pack, n, &old_path, &new_path, &mut BS::new())?;
        touched += 1;
    }
    if touched == 0 {
        notes.push(Note { change: at, text: format!("ignore_indoor_check: {} has no QueryTargetIsIndoor readers, nothing changed", n.base) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::audit;
    use crate::custom_enemies::{dodongo, pack as pk, tektites};
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{Change, Recipe, FORMAT_V2};
    use crate::romfs::Romfs;
    use crate::sarc;

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").is_dir() {
            eprintln!("skipped: no game folder at {}, set OOTRR_ROMFS and OOTRR_TESTS=all", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn pack_of(rf: &mut Romfs, name: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(name)).unwrap()).unwrap()
    }

    fn recipe_v2(enemy: &str, base: &str, changes: Vec<Change>) -> Recipe {
        Recipe { format: FORMAT_V2, enemy: enemy.to_string(), base: base.to_string(), changes, layout: None }
    }

    #[test]
    fn feat_behavior_catalog_lists_cards_and_defaults() {
        let all: &[BehaviorCardDef] = catalog();
        assert_eq!(all.len(), 2);
        let slope: &BehaviorCardDef = find("slope_alignment").unwrap();
        assert_eq!(slope.params.len(), 7);
        assert_eq!(slope.params[0].default.to_json(), J::Num(40.0));
        let indoor: &BehaviorCardDef = find("ignore_indoor_check").unwrap();
        assert_eq!(indoor.params.len(), 1);
        assert_eq!(indoor.params[0].default.to_json(), J::Bool(true));
        assert!(find("no_such_card").is_none());
    }

    #[test]
    fn feat_slope_alignment_matches_dodongo_and_accepts_param_tweaks() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, dodongo::BASE);
        let r_default: Recipe = recipe_v2(
            dodongo::CLASS,
            dodongo::BASE,
            vec![Change::Behavior { id: "slope".to_string(), card: "slope_alignment".to_string(), values: Vec::new() }],
        );
        let ap: Applied = apply_recipe(&es, &r_default, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        let expected_sf: String = dodongo::slope_file(dodongo::CLASS);
        assert!(ap.own.contains(&expected_sf), "missing {expected_sf} in {:?}", ap.own);
        let sf_entry: &Entry = ap.entries.iter().find(|e| e.name == expected_sf).unwrap();
        assert_eq!(sf_entry.data, dodongo::slope_param().unwrap());
        let actor_entry: &Entry = ap.entries.iter().find(|e| e.name == pk::actor_file(dodongo::CLASS)).unwrap();
        let ay: By = By::parse(&actor_entry.data).unwrap();
        let expected_ref: String = format!("?{expected_sf}");
        assert_eq!(ay.root.get("Components").and_then(|c| c.get(dodongo::SLOPE_KEY)).and_then(Nd::as_str), Some(expected_ref.as_str()));

        let r_tweaked: Recipe = recipe_v2(
            dodongo::CLASS,
            dodongo::BASE,
            vec![Change::Behavior {
                id: "slope".to_string(),
                card: "slope_alignment".to_string(),
                values: vec![
                    ("max_pitch_deg".to_string(), J::Num(55.0)),
                    ("lerp_ratio".to_string(), J::Num(0.35)),
                    ("allow_stranding".to_string(), J::Bool(false)),
                    ("bone_name".to_string(), J::from("Hip")),
                ],
            }],
        );
        let ap2: Applied = apply_recipe(&es, &r_tweaked, &mut rf).unwrap();
        let sf2: &Entry = ap2.entries.iter().find(|e| e.name == expected_sf).unwrap();
        let sy2: By = By::parse(&sf2.data).unwrap();
        assert_eq!(sy2.root.get("MaxPitchDegree"), Some(&Nd::F32(55.0)));
        assert_eq!(sy2.root.get("MaxRollDegree"), Some(&Nd::F32(40.0)));
        assert_eq!(sy2.root.get("LerpRatioUntilFit"), Some(&Nd::F32(0.35)));
        assert_eq!(sy2.root.get("IsAllowStranding"), Some(&Nd::Bool(false)));
        assert_eq!(sy2.root.get("RayCastBoneName").and_then(Nd::as_str), Some("Hip"));
    }

    #[test]
    fn feat_ignore_indoor_check_removes_readers_and_audits_clean_on_tektite_red() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, tektites::RED);
        let r: Recipe = recipe_v2(
            tektites::RED_CLONE,
            tektites::RED,
            vec![Change::Behavior { id: "indoor".to_string(), card: "ignore_indoor_check".to_string(), values: Vec::new() }],
        );
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        let mut cloned_ainbs: usize = 0;
        for p in &ap.own {
            assert!(ap.entries.iter().any(|e| e.name == *p), "missing {p}");
            if p.ends_with(".ainb") {
                let g: Ainb = Ainb::parse(&ap.entries.iter().find(|e| e.name == *p).unwrap().data).unwrap();
                assert!(audit(&g).is_empty(), "audit failed for {p}: {:?}", audit(&g));
                assert_eq!(tektites::readers(&g), 0, "{p} still reads QueryTargetIsIndoor");
                cloned_ainbs += 1;
            }
        }
        assert!(cloned_ainbs >= 4, "expected at least 4 cloned graphs, got {cloned_ainbs}: {:?}", ap.own);
        assert!(ap.own.iter().any(|p| p.contains("ActionSeqContainer")), "{:?}", ap.own);
        assert!(ap.own.iter().any(|p| p.contains("SchedulerParam")), "{:?}", ap.own);
        assert!(ap.own.iter().any(|p| p.contains("BSAParam")), "{:?}", ap.own);
        let actor_entry: &Entry = ap.entries.iter().find(|e| e.name == pk::actor_file(tektites::RED_CLONE)).unwrap();
        let ay: By = By::parse(&actor_entry.data).unwrap();
        let bsa_ref: &str = ay.root.get("Components").and_then(|c| c.get("BSARef")).and_then(Nd::as_str).unwrap();
        assert!(bsa_ref.contains(tektites::RED_CLONE), "{bsa_ref}");

        let r_off: Recipe = recipe_v2(
            tektites::RED_CLONE,
            tektites::RED,
            vec![Change::Behavior {
                id: "indoor".to_string(),
                card: "ignore_indoor_check".to_string(),
                values: vec![("enabled".to_string(), J::Bool(false))],
            }],
        );
        let ap_off: Applied = apply_recipe(&es, &r_off, &mut rf).unwrap();
        assert_eq!(ap_off.notes.len(), 1);
        assert!(ap_off.notes[0].text.contains("nothing changed"));
    }

    #[test]
    fn feat_unknown_behavior_card_and_bad_params_return_refusal() {
        let e: Refusal = check_card("does_not_exist", &[]).unwrap_err();
        assert_eq!((e.kind, e.card.as_deref()), (Kind::NoCard, Some("does_not_exist")));
        let bad_key: Refusal = check_card("slope_alignment", &[("bogus".to_string(), J::Int(1))]).unwrap_err();
        assert_eq!(bad_key.kind, Kind::NoInput);
        let bad_val: Refusal = check_card("slope_alignment", &[("max_pitch_deg".to_string(), J::from("high"))]).unwrap_err();
        assert_eq!(bad_val.kind, Kind::BadValue);
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, dodongo::BASE);
        let r: Recipe = recipe_v2(
            dodongo::CLASS,
            dodongo::BASE,
            vec![Change::Behavior { id: "x".to_string(), card: "not_a_real_card".to_string(), values: Vec::new() }],
        );
        let err: Refusal = match apply_recipe(&es, &r, &mut rf) {
            Err(Fail::Refused(x)) => x,
            other => panic!("expected refusal, got {other:?}"),
        };
        assert_eq!((err.kind, err.change, err.card.as_deref()), (Kind::NoCard, Some(0), Some("not_a_real_card")));
    }
}
