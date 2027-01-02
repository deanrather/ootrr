use std::path::Path as P;
use std::time::Duration as Dur;

use ootrr_core::fight::apply::{ParamDef, behaviors};
use ootrr_core::fight::cards::Type;
use ootrr_core::json::Json;
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::fight_live as fl;
use crate::human;
use crate::reshuffle::text;

const MAX_EFFECT: usize = 128;
const MAX_NAME: usize = 63;
const MAX_SLOT: u32 = 16;
const MIN_RATE: f64 = 0.15;
const MAX_RATE: f64 = 2.0;
const MAX_ID: usize = 48;
const NEW_ID: &str = "designed_move";
const SHOT: &str = "projectile_attack";
const VFX: &str = "weapon_vfx";
pub const RELOAD_NEEDS_RUN: &str = "reloading the area needs a game started from a playtest";

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Replace { from: String, to: String },
    Hide { from: String },
    ClearFx,
    Stats,
    Play { key: String, name: String, slot: Option<u32>, rate: Option<f64>, hold: Option<bool> },
    ClearHold { key: Option<String> },
    Respawn { key: String, file: String },
    Reload,
    Fight(fl::Op),
}

fn plain(j: &Json, k: &str, max: usize, more: &str) -> Hr<String> {
    let t: &str = body::text(j, k)?.trim();
    let fits = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || more.as_bytes().contains(&b);
    if t.is_empty() || t.len() > max || !t.bytes().all(fits) {
        return Err(Fail::bad(&format!("{k} must be 1 to {max} letters, digits or _{more}")));
    }
    Ok(t.to_string())
}

fn given<'a>(j: &'a Json, k: &str) -> Option<&'a Json> {
    j.get(k).filter(|v| **v != Json::Null)
}

pub fn parse(j: &Json) -> Hr<Op> {
    match body::text(j, "op")? {
        "particle_replace" => Ok(Op::Replace { from: plain(j, "from", MAX_EFFECT, "*?")?, to: plain(j, "to", MAX_EFFECT, "")? }),
        "particle_hide" => Ok(Op::Hide { from: plain(j, "from", MAX_EFFECT, "*?")? }),
        "particle_clear" => Ok(Op::ClearFx),
        "particle_stats" => Ok(Op::Stats),
        "actor_play" => {
            let key: String = fl::parse_key(j)?;
            let name: String = plain(j, "name", MAX_NAME, "")?;
            let slot: Option<u32> = given(j, "slot").map(|v| fl::parse_u32_range(v, "slot", 0, MAX_SLOT)).transpose()?;
            let rate: Option<f64> = given(j, "rate").map(|v| v.as_f64().filter(|r| (MIN_RATE..=MAX_RATE).contains(r)).ok_or_else(|| Fail::bad(&format!("rate must be between {MIN_RATE} and {MAX_RATE}")))).transpose()?;
            let hold: Option<bool> = given(j, "hold").map(|v| v.as_bool().ok_or_else(|| Fail::bad("hold must be a boolean"))).transpose()?;
            Ok(Op::Play { key, name, slot, rate, hold })
        }
        "actor_clear_hold" => Ok(Op::ClearHold { key: given(j, "key").map(|_| fl::parse_key(j)).transpose()? }),
        "actor_respawn" => Ok(Op::Respawn { key: fl::parse_key(j)?, file: plain(j, "file", MAX_NAME, "")? }),
        "reload_map" => Ok(Op::Reload),
        "freeze" | "step" => Ok(Op::Fight(fl::parse(j)?)),
        _ => Err(Fail::bad("op must be particle_replace, particle_hide, particle_clear, particle_stats, actor_play, actor_clear_hold, actor_respawn, reload_map, freeze or step")),
    }
}

fn op_args(op: &Op) -> Vec<String> {
    let own = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
    match op {
        Op::Replace { from, to } => own(&["particle", "replace", "--from", from, "--to", to]),
        Op::Hide { from } => own(&["particle", "hide", "--from", from]),
        Op::ClearFx => own(&["particle", "clear"]),
        Op::Stats => own(&["particle", "stats"]),
        Op::Play { key, name, slot, rate, hold } => {
            let mut v: Vec<String> = own(&["actor", "play", "--key", key, "--name", name]);
            if let Some(s) = slot {
                v.extend(["--slot".to_string(), s.to_string()]);
            }
            if let Some(r) = rate {
                v.extend(["--rate".to_string(), r.to_string()]);
            }
            if let Some(h) = hold {
                v.push(if *h { "--hold" } else { "--no-hold" }.to_string());
            }
            v
        }
        Op::ClearHold { key: None } => own(&["actor", "clear-hold"]),
        Op::ClearHold { key: Some(k) } => own(&["actor", "clear-hold", "--key", k]),
        Op::Respawn { key, file } => own(&["actor", "respawn", "--key", key, "--file", file]),
        Op::Reload => own(&["reload"]),
        Op::Fight(f) => fl::op_args(f),
    }
}

fn timeout_for(op: &Op) -> Dur {
    match op {
        Op::Reload => Dur::from_secs(90),
        Op::Respawn { .. } => Dur::from_secs(20),
        Op::Fight(f) => fl::timeout_for(f),
        _ => Dur::from_secs(8),
    }
}

fn unsupported_msg(op: &Op) -> &'static str {
    match op {
        Op::Replace { .. } | Op::Hide { .. } | Op::ClearFx | Op::Stats => "the running game does not support swapping effects",
        Op::Play { .. } | Op::ClearHold { .. } => "the running game does not support playing animations",
        Op::Respawn { .. } => "the running game does not support respawning an enemy",
        Op::Reload => "the running game does not support reloading the area",
        Op::Fight(f) => fl::unsupported_msg(f),
    }
}

pub fn execute(tools: &P, target: &str, op: &Op) -> Hr<Json> {
    fl::send(tools, target, &op_args(op), timeout_for(op), unsupported_msg(op))
}

const DONOR_FIELDS: [&str; 3] = ["donor_actor", "donor_projectile", "slot"];

#[derive(Debug)]
pub struct Ask {
    pub enemy: String,
    pub donors: Option<Vec<String>>,
    id: String,
    shot: Vec<(String, Json)>,
    vfx: Vec<(String, Json)>,
    base: Option<Json>,
}

pub struct Built {
    cards: Vec<Json>,
    pub recipe: Json,
    pub problems: Vec<String>,
    warnings: Vec<String>,
}

fn param(card: &str, key: &str) -> Option<&'static ParamDef> {
    behaviors::find(card)?.params.iter().find(|p| p.key == key)
}

fn card_name(kind: &str) -> &str {
    behaviors::find(kind).map_or(kind, |c| c.name)
}

fn worded(text: &str) -> String {
    let inside = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let named = |w: &str| -> Option<String> {
        if w.starts_with("Enemy_") {
            return Some(human::actor_name(w));
        }
        [SHOT, VFX].into_iter().find_map(|c| (c == w).then(|| card_name(c)).or_else(|| param(c, w).map(|p| p.title))).map(str::to_string)
    };
    text.split_inclusive(|c: char| !inside(c))
        .map(|piece| {
            let w: &str = piece.trim_end_matches(|c: char| !inside(c));
            match w.contains('_').then(|| named(w)).flatten() {
                Some(t) => format!("{t}{}", &piece[w.len()..]),
                None => piece.to_string(),
            }
        })
        .collect()
}

fn fields(j: &Json, at: &str, card: &str, aside: &str) -> Hr<Vec<(String, Json)>> {
    let mut out: Vec<(String, Json)> = Vec::new();
    for (k, v) in j.as_obj().ok_or_else(|| Fail::bad(&format!("{at} must be an object")))? {
        if k == aside || *v == Json::Null {
            continue;
        }
        let whole: Option<f64> = v.as_f64().filter(|f| f.fract() == 0.0 && param(card, k).is_some_and(|p| p.ty == Type::S32));
        out.push((k.clone(), whole.map_or_else(|| v.clone(), |f| Json::Int(f as i64))));
    }
    behaviors::check_card(card, &out).map_err(|r| Fail::bad(&r.text))?;
    Ok(out)
}

pub fn ask(j: &Json) -> Hr<Ask> {
    let enemy: String = body::short(j, "enemy")?.to_string();
    let id: String = match given(j, "id") {
        Some(_) => plain(j, "id", MAX_ID, "")?,
        None => NEW_ID.to_string(),
    };
    if id == "start" || id == "end" {
        return Err(Fail::bad(&format!("a card cannot be called {id}")));
    }
    let m: &Json = given(j, "move").ok_or_else(|| Fail::bad("give the move"))?;
    let shot: Vec<(String, Json)> = fields(m, "move", SHOT, VFX)?;
    let vfx: Vec<(String, Json)> = given(m, VFX).map(|v| fields(v, VFX, VFX, "")).transpose()?.unwrap_or_default();
    let base: Option<Json> = given(j, "base_card").cloned();
    if let Some(b) = &base {
        let values: bool = given(b, "values").is_none_or(|v| v.as_obj().is_some());
        if b.get("card").and_then(Json::as_str) != Some(SHOT) || !values {
            return Err(Fail::bad(&format!("base_card must be a {SHOT} card")));
        }
    }
    let donors: Option<Vec<String>> = match given(j, "donor_bundles") {
        None => None,
        Some(v) => {
            let bad = || Fail::bad("donor_bundles must be a list of bundle names");
            Some(v.as_arr().ok_or_else(bad)?.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(bad)).collect::<Hr<Vec<String>>>()?)
        }
    };
    if shot.is_empty() && vfx.is_empty() && base.is_none() {
        return Err(Fail::bad("the move is empty"));
    }
    Ok(Ask { enemy, donors, id, shot, vfx, base })
}

fn edits<'a>(recipe: &'a Json) -> impl Iterator<Item = &'a Json> {
    ["enhanced", "changes"].into_iter().filter_map(|k| recipe.get(k).and_then(Json::as_arr)).flatten()
}

fn card(id: &str, kind: &str, values: Json) -> Json {
    Json::obj().with("op", "behavior".into()).with("id", id.into()).with("card", kind.into()).with("values", values)
}

fn title(id: &str) -> String {
    id.split('_')
        .filter_map(|w| w.split_at_checked(1))
        .map(|(a, b)| format!("{}{b}", a.to_ascii_uppercase()))
        .collect()
}

fn free_name(id: &str, taken: &[&str]) -> String {
    let name: String = title(id);
    if !taken.contains(&name.as_str()) {
        return name;
    }
    (2..).map(|n: usize| format!("{name}{n}")).find(|n| !taken.contains(&n.as_str())).unwrap_or(name)
}

fn shot_card(a: &Ask, recipe: &Json, problems: &mut Vec<String>, warnings: &mut Vec<String>) -> Json {
    let base: Option<&Json> = a.base.as_ref().or_else(|| edits(recipe).find(|c| text(c, "card") == SHOT && c.get("values").is_some()));
    let mut values: Json = base.and_then(|b| given(b, "values")).cloned().unwrap_or_else(Json::obj);
    if base.is_none() {
        let fill: Vec<&str> = DONOR_FIELDS.iter().filter_map(|k| param(SHOT, k)).map(|p| p.title).collect();
        problems.push(format!("This enemy has no {} card to start from. Add one in Enemy Behavior and fill in {}.", card_name(SHOT), fill.join(", ")));
    }
    for (k, v) in &a.shot {
        values.put(k, v.clone());
    }
    let taken: Vec<&str> = edits(recipe).filter(|c| text(c, "id") != a.id).filter_map(|c| c.get("values")).map(|v| text(v, "variation")).collect();
    let own: String = text(&values, "variation").to_string();
    if !own.is_empty() && taken.contains(&own.as_str()) {
        let name: String = free_name(&a.id, &taken);
        warnings.push(format!("The copied card was called {own}, which this enemy already uses. The new card is called {name}."));
        values.put("variation", name.as_str().into());
        values.put("slot", name.as_str().into());
        let donor: String = text(&values, "donor_projectile").to_string();
        if !donor.is_empty() {
            values.put("projectile_name", format!("{donor}_{}_{name}", a.enemy).as_str().into());
        }
    }
    card(&a.id, SHOT, values)
}

fn upsert(recipe: &Json, cards: &[Json], warnings: &mut Vec<String>) -> Json {
    let mut list: Vec<Json> = recipe.get("enhanced").and_then(Json::as_arr).unwrap_or(&[]).to_vec();
    for c in cards {
        let id: &str = text(c, "id");
        match list.iter_mut().find(|x| text(x, "id") == id) {
            Some(x) => {
                if text(x, "card") != text(c, "card") {
                    warnings.push(format!("The {} card {id} was replaced.", card_name(text(x, "card"))));
                }
                *x = c.clone();
            }
            None => list.push(c.clone()),
        }
    }
    recipe.clone().with("format", Json::Int(i64::from(ootrr_core::fight::recipe::FORMAT_V2))).with("enhanced", Json::Arr(list))
}

pub fn build(a: &Ask, recipe: &Json) -> Built {
    let (mut problems, mut warnings): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut cards: Vec<Json> = Vec::new();
    if !a.shot.is_empty() || a.base.is_some() {
        cards.push(shot_card(a, recipe, &mut problems, &mut warnings));
    }
    if !a.vfx.is_empty() {
        cards.push(card(&format!("{}_vfx", a.id), VFX, Json::Obj(a.vfx.clone())));
        warnings.push("The weapon effect is read when the game starts. Close the game and start it again to see it.".to_string());
    }
    let recipe: Json = upsert(recipe, &cards, &mut warnings);
    Built { cards, recipe, problems, warnings }
}

pub fn refusal(o: &crate::fight::Out) -> Option<String> {
    let real = |j: &Json| given(j, "refusal").map(|f| f.get("text").and_then(Json::as_str).map_or_else(|| f.to_string(), str::to_string));
    real(&o.1).or_else(|| o.1.get("view").and_then(real)).map(|t| worded(&t)).or_else(|| (o.0 != 200).then(|| "the recipe was refused".to_string()))
}

pub fn reply(b: Built, checked: Option<String>, donors: Json) -> Json {
    let problems: Vec<String> = b.problems.into_iter().chain(checked).collect();
    Json::obj()
        .with("cards", Json::Arr(b.cards))
        .with("recipe", b.recipe)
        .with("valid", problems.is_empty().into())
        .with("problems", Json::strs(problems.iter().map(String::as_str)))
        .with("donor_bundles", donors)
        .with("warnings", Json::strs(b.warnings.iter().map(String::as_str)))
}

pub fn donors(merged: &[String], staged: bool, relaunch: bool, note: &str) -> Json {
    Json::obj().with("merged", Json::strs(merged.iter().map(String::as_str))).with("staged", staged.into()).with("needs_relaunch", relaunch.into()).with("note", note.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ootrr_core::json::parse as jp;

    fn js(t: &str) -> Json {
        jp(t).unwrap()
    }

    fn args(t: &str) -> String {
        op_args(&parse(&js(t)).unwrap()).join(" ")
    }

    #[test]
    fn feat_every_live_op_becomes_its_exact_ls4ctl_words() {
        for (body, want) in [
            (r#"{"op":"particle_replace","from":"Enm_*_Omen_?","to":"Enm_Biri_Attack_00"}"#, "particle replace --from Enm_*_Omen_? --to Enm_Biri_Attack_00"),
            (r#"{"op":"particle_hide","from":"Enm_Biri_Attack_00"}"#, "particle hide --from Enm_Biri_Attack_00"),
            (r#"{"op":"particle_clear"}"#, "particle clear"),
            (r#"{"op":"particle_stats"}"#, "particle stats"),
            (r#"{"op":"actor_play","key":"103.1","name":"Guard"}"#, "actor play --key 103.1 --name Guard"),
            (r#"{"op":"actor_play","key":"103.1","name":"Guard","slot":0,"rate":0.5,"hold":true}"#, "actor play --key 103.1 --name Guard --slot 0 --rate 0.5 --hold"),
            (r#"{"op":"actor_play","key":"target","name":"Wait","slot":16,"rate":2,"hold":false}"#, "actor play --key target --name Wait --slot 16 --rate 2 --no-hold"),
            (r#"{"op":"actor_play","key":"103.1","name":"Guard","slot":null,"rate":null,"hold":null}"#, "actor play --key 103.1 --name Guard"),
            (r#"{"op":"actor_clear_hold"}"#, "actor clear-hold"),
            (r#"{"op":"actor_clear_hold","key":"103.1"}"#, "actor clear-hold --key 103.1"),
            (r#"{"op":"actor_respawn","key":"103.1","file":"Enemy_Wolfos_White"}"#, "actor respawn --key 103.1 --file Enemy_Wolfos_White"),
            (r#"{"op":"reload_map"}"#, "reload"),
            (r#"{"op":"freeze","key":"103.1","on":true}"#, "recolor freeze 103.1 on"),
            (r#"{"op":"step","key":"103.1","frames":60}"#, "actor step --key 103.1 --frames 60"),
        ] {
            assert_eq!(args(body), want);
        }
    }

    #[test]
    fn feat_a_bad_live_op_is_refused_with_400() {
        let long: String = format!(r#"{{"op":"particle_hide","from":"{}"}}"#, "a".repeat(MAX_EFFECT + 1));
        for bad in [
            r#"{}"#,
            r#"{"op":"ai","key":"103.1"}"#,
            r#"{"op":"invoke_verb","key":"103.1","verb":4}"#,
            r#"{"op":"particle_replace","from":"A"}"#,
            r#"{"op":"particle_replace","from":"","to":"B"}"#,
            r#"{"op":"particle_replace","from":"A","to":"--run"}"#,
            r#"{"op":"particle_replace","from":"A","to":"B C"}"#,
            r#"{"op":"particle_replace","from":"A","to":"Enm_*"}"#,
            r#"{"op":"particle_replace","from":"A","to":"Enm_Biri_Attack_0?"}"#,
            r#"{"op":"particle_hide"}"#,
            long.as_str(),
            r#"{"op":"actor_play","key":"103.1"}"#,
            r#"{"op":"actor_play","key":"bad","name":"Guard"}"#,
            r#"{"op":"actor_play","key":"103.1","name":"Guard*"}"#,
            r#"{"op":"actor_play","key":"103.1","name":"Guard","slot":17}"#,
            r#"{"op":"actor_play","key":"103.1","name":"Guard","rate":0.1}"#,
            r#"{"op":"actor_play","key":"103.1","name":"Guard","rate":2.1}"#,
            r#"{"op":"actor_play","key":"103.1","name":"Guard","hold":"yes"}"#,
            r#"{"op":"actor_clear_hold","key":"bad"}"#,
            r#"{"op":"actor_respawn","key":"103.1"}"#,
            r#"{"op":"actor_respawn","key":"103.1","file":"../x"}"#,
            r#"{"op":"freeze","key":"103.1"}"#,
            r#"{"op":"step","key":"103.1","frames":61}"#,
        ] {
            assert_eq!(parse(&js(bad)).unwrap_err().status, 400, "{bad}");
        }
    }

    const RECIPE: &str = r#"{"format":2,"enemy":"Enemy_Wolfos_White","base":"Enemy_Wolfos_White","changes":[],"enhanced":[
        {"op":"behavior","id":"feint","card":"feint","values":{"command":"BasicAttack","variation":"Feint"}},
        {"op":"behavior","id":"frost_field","card":"projectile_attack","values":{"trigger":"BasicAttack","variation":"FrostField","slot":"FrostField","donor_projectile":"Twinrova_Bullet_IceField","charge":60,"charge_as":"Wait"}}]}"#;

    fn made(body: &str, recipe: &str) -> Built {
        build(&ask(&js(body)).unwrap(), &js(recipe))
    }

    fn ids(b: &Built) -> Vec<&str> {
        b.recipe.get("enhanced").and_then(Json::as_arr).unwrap().iter().map(|c| text(c, "id")).collect()
    }

    #[test]
    fn feat_designed_fields_overwrite_the_enemy_s_own_projectile_card_and_the_rest_is_kept() {
        let b: Built = made(r#"{"enemy":"Enemy_Wolfos_White","id":"frost_field","move":{"charge":110.0,"charge_as":null,"charge_as_seq":["Appear:22"],"muzzle_y":0}}"#, RECIPE);
        assert_eq!(b.cards, [js(r#"{"op":"behavior","id":"frost_field","card":"projectile_attack","values":{"trigger":"BasicAttack","variation":"FrostField","slot":"FrostField","donor_projectile":"Twinrova_Bullet_IceField","charge":110,"charge_as":"Wait","charge_as_seq":["Appear:22"],"muzzle_y":0}}"#)]);
        assert_eq!(ids(&b), ["feint", "frost_field"]);
        assert!(b.problems.is_empty() && b.warnings.is_empty(), "{:?} {:?}", b.problems, b.warnings);
    }

    #[test]
    fn feat_a_new_card_gets_a_name_of_its_own_beside_the_one_it_was_copied_from() {
        let b: Built = made(r#"{"enemy":"Enemy_Wolfos_White","move":{"charge":90}}"#, RECIPE);
        let v: &Json = b.cards[0].get("values").unwrap();
        assert_eq!((text(v, "variation"), text(v, "slot"), text(v, "donor_projectile")), ("DesignedMove", "DesignedMove", "Twinrova_Bullet_IceField"));
        assert_eq!(text(v, "projectile_name"), "Twinrova_Bullet_IceField_Enemy_Wolfos_White_DesignedMove");
        assert_eq!(ids(&b), ["feint", "frost_field", "designed_move"]);
        assert_eq!(b.warnings.len(), 1);
        let again: Built = made(r#"{"enemy":"Enemy_Wolfos_White","move":{"charge":80}}"#, &b.recipe.to_string());
        assert_eq!(ids(&again), ["feint", "frost_field", "designed_move"]);
        assert_eq!(again.cards[0].get("values").and_then(|v| v.get("charge")), Some(&Json::Int(80)));
    }

    #[test]
    fn feat_the_sent_base_card_wins_over_the_enemy_s_own_one() {
        let b: Built = made(r#"{"enemy":"Enemy_Wolfos_White","move":{"bone":"Head"},"base_card":{"op":"behavior","id":"x","card":"projectile_attack","values":{"variation":"Bolt","slot":"FireBall"}}}"#, RECIPE);
        assert_eq!(b.cards[0].get("values"), Some(&js(r#"{"variation":"Bolt","slot":"FireBall","bone":"Head"}"#)));
    }

    #[test]
    fn feat_an_enemy_without_a_projectile_is_told_what_to_fill_in() {
        let empty: &str = r#"{"format":2,"enemy":"Enemy_Amos","base":"Enemy_Amos","changes":[]}"#;
        let b: Built = made(r#"{"enemy":"Enemy_Amos","move":{"charge":40}}"#, empty);
        assert_eq!(b.cards[0].get("values"), Some(&js(r#"{"charge":40}"#)));
        assert_eq!(b.problems, ["This enemy has no Projectile Attack card to start from. Add one in Enemy Behavior and fill in Shooter donor actor, Donor projectile actor, Shooter slot name."]);
        assert_eq!(reply(b, None, Json::Null).get("valid"), Some(&Json::Bool(false)));
    }

    #[test]
    fn feat_a_refused_card_is_told_in_the_names_the_fight_editor_shows() {
        let said = |t: &str| refusal(&(422, js(&format!(r#"{{"refusal":{{"text":"{t}"}}}}"#)))).unwrap();
        assert_eq!(said("Enemy_Wolfos_White: charge_fx_pulse needs a charge_fx"), "Wolfos (White): Charge effect pulse needs a Charge effect key");
        assert_eq!(said("Enemy_Dinolfos: the enemy already has a weapon_vfx card"), "Dinolfos: the enemy already has a Weapon VFX card");
        assert_eq!(said("offsets_z needs 1 to 8 numbers, not \\\"a_b\\\""), "Offsets along the weapon needs 1 to 8 numbers, not \"a_b\"");
        assert_eq!(said("Use 12 to 120 frames for charge and recovery"), "Use 12 to 120 frames for charge and recovery");
    }

    #[test]
    fn feat_a_replaced_card_is_named_by_its_card_title() {
        let old: &str = r#"{"format":2,"enemy":"Enemy_Dinolfos","base":"Enemy_Dinolfos","changes":[],"enhanced":[{"op":"behavior","id":"blaze","card":"weapon_vfx","values":{}}]}"#;
        let b: Built = made(r#"{"enemy":"Enemy_Dinolfos","id":"blaze","move":{"charge":40}}"#, old);
        assert!(b.warnings.contains(&"The Weapon VFX card blaze was replaced.".to_string()), "{:?}", b.warnings);
    }

    #[test]
    fn feat_a_weapon_effect_becomes_a_card_of_its_own() {
        let b: Built = made(r#"{"enemy":"Enemy_Dinolfos","id":"blaze","move":{"weapon_vfx":{"effect":"Enm_Fire_Burn_L_00","light_effect":null,"bone":"Weapon_R","offsets_z":"0.3,0.6","stagger":4,"commands":["BasicAttack"]}}}"#, r#"{"format":1,"enemy":"Enemy_Dinolfos","base":"Enemy_Dinolfos","changes":[]}"#);
        assert_eq!(b.cards, [js(r#"{"op":"behavior","id":"blaze_vfx","card":"weapon_vfx","values":{"effect":"Enm_Fire_Burn_L_00","bone":"Weapon_R","offsets_z":"0.3,0.6","stagger":4,"commands":["BasicAttack"]}}"#)]);
        assert_eq!((ids(&b), b.recipe.get("format"), b.warnings.len()), (vec!["blaze_vfx"], Some(&Json::Int(2)), 1));
    }

    #[test]
    fn feat_a_misshapen_export_is_refused_with_400() {
        for bad in [
            r#"{}"#,
            r#"{"enemy":"Enemy_Amos"}"#,
            r#"{"enemy":"Enemy_Amos","move":[]}"#,
            r#"{"enemy":"Enemy_Amos","move":{}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"nope":1}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge":"40"}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge":40.5}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge_as_seq":"Appear:22"}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge_as_seq":[1]}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"weapon_vfx":{"size":1}}}"#,
            r#"{"enemy":"Enemy_Amos","id":"a b","move":{"charge":40}}"#,
            r#"{"enemy":"Enemy_Amos","id":"start","move":{"charge":40}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge":40},"base_card":{"card":"feint"}}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge":40},"donor_bundles":"Enemy_Biri"}"#,
            r#"{"enemy":"Enemy_Amos","move":{"charge":40},"donor_bundles":[1]}"#,
        ] {
            assert_eq!(ask(&js(bad)).unwrap_err().status, 400, "{bad}");
        }
    }
}
