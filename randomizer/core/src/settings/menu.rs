use std::collections::BTreeSet as Set;

use super::model::Schema;
use super::ui_data as ui;
use crate::json::Json;

pub const UNSORTED: &str = "Unsorted";

pub fn problems(sch: &Schema) -> Vec<String> {
    super::check::ui_problems(sch, ui::ui_data(), super::stability::target_minor())
}

pub struct Control {
    pub page: &'static ui::Page,
    pub view: Option<&'static ui::View>,
}

pub fn control(id: &str) -> Option<Control> {
    let data: &'static ui::UiData = ui::ui_data();
    let u: &'static ui::UiSetting = data.setting(id).filter(|u| !u.hidden)?;
    let page: &'static ui::Page = data.page(&u.page)?;
    Some(Control { page, view: u.view.as_ref() })
}

enum Row<'a> {
    Setting(&'a ui::UiSetting),
    Stub(&'a ui::Stub),
}

pub fn menu_json(sch: &Schema) -> Json {
    menu_json_from(sch, ui::ui_data())
}

pub fn menu_json_from(sch: &Schema, data: &ui::UiData) -> Json {
    let have: Set<&str> = sch.settings.iter().map(|s| s.id.as_str()).collect();
    let mut placed: Set<&str> = Set::new();
    let mut out: Vec<Json> = Vec::new();
    for p in &data.pages {
        let mut secs: Vec<Json> = Vec::new();
        for s in &p.sections {
            let mut rows: Vec<(i64, Row)> =
                data.settings.iter().filter(|u| u.page == p.id && u.section == s.id && have.contains(u.id.as_str())).map(|u| (u.order, Row::Setting(u))).collect();
            rows.extend(data.stubs.iter().filter(|st| st.page == p.id && st.section == s.id).map(|st| (st.order, Row::Stub(st))));
            rows.sort_by_key(|(o, _)| *o);
            let mut ids: Vec<&str> = Vec::new();
            let mut hidden: Vec<&str> = Vec::new();
            let mut items: Vec<Json> = Vec::new();
            for (_, r) in &rows {
                match r {
                    Row::Setting(u) if placed.insert(u.id.as_str()) => {
                        if u.hidden {
                            hidden.push(u.id.as_str());
                        } else {
                            ids.push(u.id.as_str());
                            items.push(item_json(u));
                        }
                    }
                    Row::Setting(_) => {}
                    Row::Stub(st) => items.push(stub_json(st)),
                }
            }
            if !items.is_empty() || !hidden.is_empty() {
                let mut sec: Json = Json::obj()
                    .with("label", s.label.as_str().into())
                    .with("ids", Json::strs(ids))
                    .with("hidden", Json::strs(hidden))
                    .with("items", Json::Arr(items));
                if let Some(n) = &s.note {
                    sec = sec.with("sub", n.as_str().into());
                }
                secs.push(sec);
            }
        }
        if !secs.is_empty() {
            out.push(page_json(&p.id, &p.label, &p.heading, p.note.as_deref(), secs));
        }
    }
    let left: Vec<&str> = sch.settings.iter().map(|s| s.id.as_str()).filter(|x| !placed.contains(x)).collect();
    if !left.is_empty() {
        let items: Vec<Json> = left.iter().map(|x| Json::obj().with("id", (*x).into())).collect();
        let sec: Json = Json::obj().with("label", "Not placed yet".into()).with("ids", Json::strs(left)).with("hidden", Json::Arr(Vec::new())).with("items", Json::Arr(items));
        out.push(page_json("other", UNSORTED, UNSORTED, None, vec![sec]));
    }
    Json::Arr(out)
}

fn item_json(u: &ui::UiSetting) -> Json {
    let mut j: Json = Json::obj().with("id", u.id.as_str().into());
    if let Some(v) = &u.view {
        j = j.with("view", view_json(v));
    }
    if u.entry_kind == ui::EntryKind::Each {
        j = j.with("each", true.into());
    }
    j
}

fn view_json(v: &ui::View) -> Json {
    let opts: Vec<Json> = v
        .opts
        .iter()
        .map(|o| {
            Json::obj()
                .with("label", o.label.as_str().into())
                .with("ours", o.ours.as_str().into())
                .with("live", o.live.into())
                .with("needs", o.needs.as_str().into())
                .with("also", o.also.as_str().into())
        })
        .collect();
    let mut j: Json = Json::obj().with("label", v.label.as_str().into()).with("tip", v.tip.as_str().into()).with("opts", Json::Arr(opts));
    if let Some(n) = &v.note {
        j = j.with("note", n.as_str().into());
    }
    j = j.with("kind", v.kind.name().into());
    if let Some(min) = v.min {
        j = j.with("min", min.into());
    }
    if let Some(max) = v.max {
        j = j.with("max", max.into());
    }
    if let Some(live) = v.live {
        j = j.with("live", live.into());
    }
    if let Some(needs) = &v.needs {
        j = j.with("needs", needs.as_str().into());
    }
    j
}

fn stub_json(st: &ui::Stub) -> Json {
    let j: Json = Json::obj().with("stub", st.label.as_str().into());
    let w: Json = match &st.widget {
        ui::Widget::Check => j.with("kind", "toggle".into()),
        ui::Widget::Pick { choices, value } => j.with("kind", "choice".into()).with("choices", Json::strs(choices.iter().map(String::as_str))).with("value", (*value).into()),
        ui::Widget::Slider { min, max, value } => j.with("kind", "number".into()).with("min", (*min).into()).with("max", (*max).into()).with("value", (*value).into()),
    };
    w.with("tip", st.tip.as_str().into())
}

fn page_json(id: &str, label: &str, heading: &str, note: Option<&str>, secs: Vec<Json>) -> Json {
    let j: Json = Json::obj().with("id", id.into()).with("label", label.into()).with("heading", heading.into()).with("sections", Json::Arr(secs));
    match note {
        Some(w) => j.with("warning", w.into()),
        None => j,
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{Choice, Cond, Kind, Setting, Value};
    use super::super::schema;
    use super::super::stability::StabilityMeta;
    use super::*;

    type OptRow = (String, String, String, bool, String);

    #[test]
    fn every_setting_has_exactly_one_place_in_the_menu() {
        assert_eq!(problems(schema()), Vec::<String>::new());
    }

    #[test]
    fn control_follows_the_ui_data_and_skips_hidden_rows() {
        let c: Control = control("starting_age").unwrap();
        assert_eq!(c.page.id, ui::ui_data().setting("starting_age").unwrap().page);
        assert!(c.view.is_some());
        let hid: &ui::UiSetting = ui::ui_data().settings.iter().find(|u| u.hidden).unwrap();
        assert!(control(&hid.id).is_none(), "{}", hid.id);
        assert!(control("zz_not_a_setting").is_none());
    }

    #[test]
    fn exported_menu_lists_each_setting_once_and_skips_unknown_ids() {
        let sch: &Schema = schema();
        let j: Json = menu_json(sch);
        let mut seen: Vec<String> = Vec::new();
        for p in j.as_arr().unwrap() {
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                for id in s.get("ids").and_then(|x| x.as_arr()).unwrap() {
                    seen.push(id.as_str().unwrap().to_string());
                }
                for id in s.get("hidden").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default() {
                    seen.push(id.as_str().unwrap().to_string());
                }
            }
        }
        let mut want: Vec<String> = sch.settings.iter().map(|s| s.id.clone()).collect();
        seen.sort();
        want.sort();
        assert_eq!(seen, want);
    }

    fn homes(j: &Json) -> Vec<(String, String, String)> {
        let mut out: Vec<(String, String, String)> = Vec::new();
        for p in j.as_arr().unwrap() {
            let page: &str = p.get("id").and_then(|x| x.as_str()).unwrap();
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                let label: &str = s.get("label").and_then(|x| x.as_str()).unwrap();
                let ids: Vec<Json> = s.get("ids").and_then(|x| x.as_arr()).unwrap().to_vec();
                let hidden: Vec<Json> = s.get("hidden").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default();
                for id in ids.iter().chain(hidden.iter()) {
                    out.push((id.as_str().unwrap().to_string(), page.to_string(), label.to_string()));
                }
            }
        }
        out
    }

    fn page_of(j: &Json, id: &str) -> Option<String> {
        homes(j).into_iter().find(|(x, _, _)| x == id).map(|(_, p, _)| p)
    }

    fn sec<'a>(secs: &'a [Json], label: &str) -> &'a Json {
        secs.iter().find(|s| s.get("label").and_then(|x| x.as_str()) == Some(label)).unwrap()
    }

    fn sec_ids(s: &Json) -> Vec<String> {
        s.get("ids").and_then(|x| x.as_arr()).unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect()
    }

    fn page<'a>(j: &'a Json, id: &str) -> &'a Json {
        j.as_arr().unwrap().iter().find(|p| p.get("id").and_then(|x| x.as_str()) == Some(id)).unwrap()
    }

    #[test]
    fn the_sanities_and_key_items_sit_on_the_shuffle_page_with_the_key_item_note() {
        let j: Json = menu_json(schema());
        let p: &Json = page(&j, "locations");
        assert!(p.get("warning").is_none());
        let secs: &[Json] = p.get("sections").and_then(|x| x.as_arr()).unwrap();
        assert_eq!(sec_ids(sec(secs, "Sanities")), vec!["shuffle_pots", "shuffle_crates", "shuffle_rocks", "shuffle_grass", "shuffle_beehives", "shuffle_freestanding_items", "sanity_logic_fix"]);
        assert_eq!(sec_ids(sec(secs, "Key Item Locations")), vec!["progression_places"]);
        assert!(sec(secs, "Sanities").get("sub").is_none());
        assert_eq!(
            sec(secs, "Key Item Locations").get("sub").and_then(|x| x.as_str()),
            Some("Items required to beat the game will only appear in the selected locations. Junk will fill the un-checked locations.")
        );
        for gone in ["experimental", "progression", "grottos", "heat", "other"] {
            assert!(!j.as_arr().unwrap().iter().any(|p| p.get("id").and_then(|x| x.as_str()) == Some(gone)), "{gone}");
        }
    }

    #[test]
    fn no_page_sits_under_in_dev_and_no_setting_is_unsorted() {
        let j: Json = menu_json(schema());
        let headings: Set<String> = j.as_arr().unwrap().iter().map(|p| p.get("heading").and_then(|x| x.as_str()).unwrap().to_string()).collect();
        for gone in ["In Dev", UNSORTED, "SOH Port"] {
            assert!(!headings.contains(gone), "{headings:?}");
        }
        assert!(!j.as_arr().unwrap().iter().any(|p| p.get("warning").is_some()));
        let placed: Set<String> = homes(&j).into_iter().map(|(id, _, _)| id).collect();
        let left: Vec<&str> = schema().settings.iter().map(|s| s.id.as_str()).filter(|x| !placed.contains(*x)).collect();
        assert_eq!(left, Vec::<&str>::new());
    }

    #[test]
    fn an_unplaced_setting_falls_back_to_the_unsorted_page() {
        let mut sch: Schema = schema().clone();
        sch.settings.push(Setting::toggle(9999, "zz_unplaced_probe", "g", "Probe", false));
        let j: Json = menu_json_from(&sch, ui::ui_data());
        let p: &Json = j.as_arr().unwrap().last().unwrap();
        assert_eq!(p.get("id").and_then(|x| x.as_str()), Some("other"));
        assert_eq!(p.get("heading").and_then(|x| x.as_str()), Some(UNSORTED));
        assert_eq!(homes(&j).into_iter().filter(|(_, page, _)| page == "other").map(|(id, _, _)| id).collect::<Vec<String>>(), vec!["zz_unplaced_probe".to_string()]);
    }

    #[test]
    fn the_stubs_sit_in_their_sections_by_order() {
        let j: Json = menu_json(schema());
        let world: &Json = page(&j, "world");
        let doors: &Json = sec(world.get("sections").and_then(|x| x.as_arr()).unwrap(), "Entrances and doors");
        let items: &[Json] = doors.get("items").and_then(|x| x.as_arr()).unwrap();
        let rows: Vec<String> = items.iter().map(|it| it.get("id").or_else(|| it.get("stub")).and_then(|x| x.as_str()).unwrap().to_string()).collect();
        assert_eq!(rows, vec!["shuffle_entrances", crate::grotto_shuffle::SETTING, "Lock Overworld Doors"]);
        let stub: &Json = items.iter().find(|it| it.get("stub").is_some()).unwrap();
        assert_eq!(stub.get("kind").and_then(|x| x.as_str()), Some("toggle"));
        assert_eq!(stub.get("tip").and_then(|x| x.as_str()), Some("Wooden overworld doors are locked and need small keys."));
    }

    #[test]
    fn the_character_hints_row_is_an_each_entry() {
        let j: Json = menu_json(schema());
        let mut each: Vec<String> = Vec::new();
        for p in j.as_arr().unwrap() {
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                for it in s.get("items").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default() {
                    if it.get("each").and_then(|x| x.as_bool()) == Some(true) {
                        each.push(it.get("id").and_then(|x| x.as_str()).unwrap().to_string());
                    }
                }
            }
        }
        assert_eq!(each, vec![crate::npc_hints::SETTING.to_string()]);
    }

    #[test]
    fn former_in_dev_settings_have_their_permanent_homes() {
        let j: Json = menu_json(schema());
        assert_eq!(page_of(&j, crate::heat::SETTING).as_deref(), Some("tweaks"));
        assert_eq!(page_of(&j, crate::grotto_shuffle::SETTING).as_deref(), Some("world"));
        for (id, page) in [
            ("starting_age", "world"),
            (crate::spawn::SETTING, "world"),
            (crate::boss_shuffle::SETTING, "dungeon"),
            (crate::slice::treasure::SETTING, "locations"),
            (crate::winter::SETTING, "seasonal"),
            (crate::child_wallet::SETTING, "locations"),
            ("shop_wallet_none", "locations"),
            ("fairy_wallet_affordable", "locations"),
            ("sleeping_waterfall", "world"),
            ("triforce_hunt", "win"),
            (crate::triforce::BRIDGE_COUNT, "world"),
            (crate::triforce::LACS_COUNT, "win"),
            (crate::boss_souls::GANON_SETTING, "dungeon"),
            (crate::boss_souls::SETTING, "dungeon"),
            (crate::enemy_souls::SETTING, "dungeon"),
            (crate::enemy_souls::MODE_SETTING, "dungeon"),
            (crate::enemy_souls::START_SETTING, "dungeon"),
            (crate::skull_repeat::SETTING, "locations"),
            (crate::sot_swap::SETTING, "tweaks"),
            ("prize_text", "hints"),
            ("prize_reveal", "hints"),
        ] {
            assert_eq!(page_of(&j, id).as_deref(), Some(page), "{id}");
        }
        assert!(!j.as_arr().unwrap().iter().any(|x| x.get("id").and_then(|v| v.as_str()) == Some("other")));
    }

    fn json_views(j: &Json) -> Vec<(String, Json)> {
        let mut out: Vec<(String, Json)> = Vec::new();
        for p in j.as_arr().unwrap() {
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                for it in s.get("items").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default() {
                    if let (Some(id), Some(v)) = (it.get("id").and_then(|x| x.as_str()), it.get("view")) {
                        out.push((id.to_string(), v.clone()));
                    }
                }
            }
        }
        out
    }

    fn view(id: &str) -> Json {
        let all: Vec<(String, Json)> = json_views(&menu_json(schema()));
        let hits: Vec<Json> = all.into_iter().filter(|(k, _)| k == id).map(|(_, v)| v).collect();
        assert_eq!(hits.len(), 1, "{id}");
        hits.into_iter().next().unwrap()
    }

    fn opts(v: &Json) -> Vec<(String, bool, String)> {
        opt_rows(v).into_iter().map(|(_, o, _, l, n)| (o, l, n)).collect()
    }

    fn opt_rows(v: &Json) -> Vec<OptRow> {
        v.get("opts")
            .and_then(|x| x.as_arr())
            .unwrap()
            .iter()
            .map(|o| {
                (
                    o.get("label").and_then(|x| x.as_str()).unwrap().to_string(),
                    o.get("ours").and_then(|x| x.as_str()).unwrap().to_string(),
                    o.get("also").and_then(|x| x.as_str()).unwrap().to_string(),
                    o.get("live").and_then(|x| x.as_bool()).unwrap(),
                    o.get("needs").and_then(|x| x.as_str()).unwrap().to_string(),
                )
            })
            .collect()
    }

    fn row(ours: &str, live: bool, needs: &str) -> (String, bool, String) {
        (ours.to_string(), live, needs.to_string())
    }

    fn owned(want: &[(&str, &str, &str, bool, &str)]) -> Vec<OptRow> {
        want.iter().map(|(a, b, c, d, e)| (a.to_string(), b.to_string(), c.to_string(), *d, e.to_string())).collect()
    }

    fn text(v: &Json, k: &str) -> String {
        v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
    }

    #[test]
    fn the_rainbow_bridge_always_open_choice_is_live_and_stones_and_tokens_are_not() {
        let rows: Vec<OptRow> = opt_rows(&view("bridge"));
        let open: &OptRow = rows.iter().find(|r| r.0 == "Always open").unwrap();
        assert!(open.3);
        assert_eq!(open.1, "open");
        for l in ["Stones", "Tokens"] {
            assert!(!rows.iter().find(|r| r.0 == l).unwrap().3, "{l}");
        }
    }

    #[test]
    fn starting_age_greys_only_adult_against_closed_vanilla() {
        let got: Vec<(String, bool, String)> = opts(&view("starting_age"));
        let want: Vec<(String, bool, String)> = vec![row("child", true, ""), row("adult", true, "door_of_time_condition!=vanilla"), row("random", true, "")];
        assert_eq!(got, want);
    }

    #[test]
    fn closed_vanilla_greys_against_an_adult_start_and_closed_classic_against_adult_with_vanilla_rewards() {
        let got: Vec<(String, bool, String)> = opts(&view("door_of_time_condition"));
        let want: Vec<(String, bool, String)> = vec![
            row("vanilla", true, "starting_age!=adult"),
            row("stones", true, "starting_age!=adult|shuffle_dungeon_rewards!=vanilla"),
            row("song", true, ""),
            row("open", true, ""),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn dungeon_rewards_vanilla_greys_against_an_adult_start_with_closed_classic() {
        let got: Vec<(String, bool, String)> = opts(&view("shuffle_dungeon_rewards"));
        let want: Vec<(String, bool, String)> = vec![row("vanilla", true, "starting_age!=adult|door_of_time_condition!=stones"), row("dungeons", true, ""), row("anywhere", true, "")];
        assert_eq!(got, want);
    }

    #[test]
    fn the_starting_age_door_and_dungeon_rewards_notes_name_their_locks() {
        let all: Vec<(String, Json)> = json_views(&menu_json(schema()));
        let mut got: Vec<(String, String)> = all.iter().filter_map(|(id, v)| v.get("note").map(|n| (id.clone(), n.as_str().unwrap().to_string()))).collect();
        let mut want: Vec<(String, String)> = vec![
            ("starting_age".to_string(), "Adult cannot be used with Door of Time Closed - Vanilla.".to_string()),
            (
                "door_of_time_condition".to_string(),
                "Closed - Vanilla cannot be used with Starting Age Adult. Closed - Classic on an adult start needs Dungeon Rewards shuffled.".to_string(),
            ),
            ("shuffle_dungeon_rewards".to_string(), "Vanilla cannot be used with Starting Age Adult and Door of Time Closed - Classic.".to_string()),
            ("bridge".to_string(), "Triforce Pieces needs Win Condition as Triforce Hunt.".to_string()),
            ("shuffle_ganon_bosskey".to_string(), "LACS - Triforce Pieces needs Win Condition as Triforce Hunt.".to_string()),
        ];
        got.sort();
        want.sort();
        assert_eq!(got, want);
    }

    fn tip(id: &str) -> String {
        text(&view(id), "tip")
    }

    fn says_the_adult_start_door_rule(id: &str, t: &str) {
        assert!(t.contains("Closed - Classic"), "{id}: {t}");
        assert!(t.contains("Dungeon Rewards"), "{id}: {t}");
        assert!(t.contains("shuffled"), "{id}: {t}");
        assert!(t.contains("only the Song of Time"), "{id}: {t}");
        assert!(!t.contains("whatever closed choice"), "{id}: {t}");
        assert!(!t.contains("a closed door needs only the Song of Time"), "{id}: {t}");
        assert!(!t.contains("a closed Door of Time needs only the Song of Time"), "{id}: {t}");
        assert!(!t.contains(';') && !t.contains('\u{2014}'), "{id}: {t}");
        assert!(!t.contains("ntested"), "{id}: {t}");
    }

    fn stamped_unstable(id: &str) {
        let m: Option<&StabilityMeta> = schema().get(id).and_then(|s| s.stability.as_ref());
        assert!(m.is_some_and(|m| !m.is_stable()), "{id} should carry an unstable stamp: {m:?}");
    }

    fn choice_stamped_unstable(id: &str, choice: &str) {
        let parent: Option<&StabilityMeta> = schema().get(id).and_then(|s| s.stability.as_ref());
        assert!(parent.is_some_and(|m| m.is_stable()), "{id} itself should be stable: {parent:?}");
        let m: Option<&StabilityMeta> = schema().get(id).and_then(|s| s.choices.iter().find(|c| c.id == choice)).and_then(|c| c.stability.as_ref());
        assert!(m.is_some_and(|m| !m.is_stable()), "{id}={choice} should carry an unstable stamp: {m:?}");
    }

    #[test]
    fn the_starting_age_door_and_dungeon_rewards_tips_explain_closed_classic_on_an_adult_start() {
        let age: String = tip("starting_age");
        says_the_adult_start_door_rule("starting_age", &age);
        assert!(
            age.starts_with("Child - Start as a child in Kokiri Forest.\n\nAdult - Start as an adult in the Temple of Time with the Master Sword. Rauru's reward is yours from the start.\n\nRandom - The seed picks child or adult.\n\n"),
            "{age}"
        );
        assert!(age.contains("Adult cannot be used with Closed - Vanilla."), "{age}");
        assert!(age.contains("On an adult start, Kokiri Forest is open."), "{age}");
        assert!(age.ends_with("With Master Sword Shuffle on, an adult start has no sword until you find it."), "{age}");
        stamped_unstable("starting_age");
        let door: String = tip("door_of_time_condition");
        says_the_adult_start_door_rule("door_of_time_condition", &door);
        assert!(
            door.starts_with("What opens the Door of Time. For the Closed choices, play the Song of Time at the altar once you meet the requirement.\n\nClosed - Vanilla - Clear Dodongo's Cavern and Jabu-Jabu's Belly.\n\nClosed - Classic - Hold all three Spiritual Stones.\n\nClosed - Song Only - Just play the Song of Time.\n\nOpen - The door is already open.\n\n"),
            "{door}"
        );
        assert!(door.ends_with("Closed - Vanilla cannot be used with Starting Age Adult."), "{door}");
        choice_stamped_unstable("door_of_time_condition", "open");
        let rew: String = tip("shuffle_dungeon_rewards");
        says_the_adult_start_door_rule("shuffle_dungeon_rewards", &rew);
        assert!(
            rew.starts_with("Where the Spiritual Stones and Medallions are.\n\nVanilla - Each boss and Rauru give their usual one.\n\nEnd of dungeons - Shuffled among the bosses and Rauru.\n\nAnywhere - Anywhere, and the bosses and Rauru can give any item."),
            "{rew}"
        );
    }

    #[test]
    fn the_kokiri_forest_tip_says_an_adult_start_opens_the_forest() {
        let t: String = tip("open_forest");
        assert!(t.ends_with("On an adult start, Kokiri Forest is open."), "{t}");
        assert!(!t.contains("ntested"), "{t}");
    }

    #[test]
    fn no_view_tip_or_note_has_a_semicolon_or_an_em_dash() {
        let all: Vec<(String, Json)> = json_views(&menu_json(schema()));
        assert!(all.len() > 2);
        for (id, v) in &all {
            for k in ["tip", "note"] {
                let t: String = text(v, k);
                assert!(!t.contains(';') && !t.contains('\u{2014}'), "{id} {k}: {t}");
            }
        }
    }

    #[test]
    fn the_starting_age_view_tip_says_master_sword_shuffle_leaves_an_adult_start_with_no_sword() {
        let t: String = tip("starting_age");
        assert!(t.contains("Master Sword Shuffle"), "{t}");
        assert!(t.to_lowercase().contains("no sword"), "{t}");
        assert!(!t.contains("ntested"), "{t}");
        assert!(!t.contains(';') && !t.contains('\u{2014}'), "{t}");
    }

    #[test]
    fn shuffle_scrubs_offers_off_one_time_sales_and_all_and_all_also_turns_on_the_menu_scrubs() {
        let want: Vec<OptRow> = owned(&[
            ("Off", "false", "shuffle_scrubs_b=false", true, ""),
            ("One-Time Sales", "true", "shuffle_scrubs_b=false", true, ""),
            ("All", "true", "shuffle_scrubs_b=true", true, ""),
        ]);
        assert_eq!(opt_rows(&view("shuffle_scrubs_a")), want);
    }

    #[test]
    fn every_other_view_has_an_empty_also_on_every_option() {
        let jv: Vec<(String, Json)> = json_views(&menu_json(schema()));
        assert!(jv.len() > 5, "{}", jv.len());
        let mut seen: usize = 0;
        for (id, v) in jv.iter() {
            for (label, _, also, _, _) in opt_rows(v) {
                seen += 1;
                if id != "shuffle_scrubs_a" && id != "skip_ganon_trials" && id != "triforce_hunt" {
                    assert_eq!(also, "", "{id} {label}");
                }
            }
        }
        assert!(seen > 10, "{seen}");
    }

    #[test]
    fn every_also_names_a_toggle_setting_with_a_true_or_false_value() {
        let sch: &Schema = schema();
        let mut n: usize = 0;
        for (vid, v) in json_views(&menu_json(sch)) {
            for (label, _, also, _, _) in opt_rows(&v).into_iter().filter(|r| !r.2.is_empty()) {
                for part in also.split(',') {
                    let (id, val): (&str, &str) = part.split_once('=').unwrap_or_else(|| panic!("{vid} {label}: {part}"));
                    let s: &Setting = sch.get(id).unwrap_or_else(|| panic!("{vid} {label}: {id} is not a setting"));
                    assert_eq!(s.kind, Kind::Toggle, "{vid} {label}: {id}");
                    assert!(val == "true" || val == "false", "{vid} {label}: {val}");
                    n += 1;
                }
            }
        }
        assert!(n >= 3, "{n}");
    }

    #[test]
    fn the_shuffle_scrubs_tip_has_one_line_per_option() {
        let v: Json = view("shuffle_scrubs_a");
        let t: String = text(&v, "tip");
        let rows: Vec<OptRow> = opt_rows(&v);
        let lines: Vec<&str> = t.split("\n\n").collect();
        assert_eq!(lines.len(), rows.len());
        for (l, o) in lines.iter().zip(rows.iter()) {
            assert!(l.starts_with(&format!("{} - ", o.0)), "{l}");
        }
        assert!(!t.contains("Not built yet"));
        assert!(lines[2].contains("Every Business Scrub") && lines[2].contains("sells its item once"), "{}", lines[2]);
        assert!(!t.contains("ntested"));
    }

    fn shown_and_hidden(j: &Json, id: &str) -> (usize, usize) {
        let mut shown: usize = 0;
        let mut hid: usize = 0;
        for p in j.as_arr().unwrap() {
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                shown += s.get("ids").and_then(|x| x.as_arr()).unwrap().iter().filter(|x| x.as_str() == Some(id)).count();
                hid += s.get("hidden").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default().iter().filter(|x| x.as_str() == Some(id)).count();
            }
        }
        (shown, hid)
    }

    #[test]
    fn the_menu_scrub_setting_stays_hidden_in_the_locations_tab() {
        assert_eq!(problems(schema()), Vec::<String>::new());
        let j: Json = menu_json(schema());
        assert_eq!(shown_and_hidden(&j, "shuffle_scrubs_b"), (0, 1));
        assert_eq!(page_of(&j, "shuffle_scrubs_b").as_deref(), Some("locations"));
    }

    #[test]
    fn the_wallet_weights_sit_under_their_price_in_the_shuffle_shops_section_and_hide_while_off() {
        let j: Json = menu_json(schema());
        assert!(!j.as_arr().unwrap().iter().any(|p| p.get("id").and_then(|x| x.as_str()) == Some("wallet_prices")));
        let ids: Vec<String> = sec_ids(sec(page(&j, "locations").get("sections").and_then(|x| x.as_arr()).unwrap(), "Shops"));
        for (key, after) in [("shop", "shopsanity_prices"), ("scrub", "scrub_price_fixed"), ("merchant", "merchant_price_fixed"), ("fairy", "fairy_price_fixed")] {
            let at: usize = ids.iter().position(|x| x == after).unwrap();
            let want: Vec<String> = ["none", "child", "adult", "giant", "affordable"].iter().map(|k| format!("{key}_wallet_{k}")).collect();
            assert_eq!(ids[at + 1..at + 6].to_vec(), want, "{key}");
        }
        for n in 263..=282u16 {
            let s: &Setting = schema().by_num(n).unwrap_or_else(|| panic!("no setting {n}"));
            assert!(ids.contains(&s.id), "{n} {}", s.id);
            assert_eq!(control(&s.id).map(|c| c.page.id.as_str()), Some("locations"), "{}", s.id);
            assert!(s.kind == Kind::Number || s.hide_off, "{} hides while Set By Wallet is not picked", s.id);
            assert!(s.deps.iter().any(|d| d.cond == Cond::Is(Value::s("wallet"))), "{}", s.id);
        }
        assert_eq!(problems(schema()), Vec::<String>::new());
        for (id, v) in json_views(&j).into_iter().filter(|(id, _)| ["shopsanity_prices", "scrub_prices", "merchant_prices", "fairy_prices"].contains(&id.as_str())) {
            assert!(!text(&v, "tip").contains("Set By Wallet prices page"), "{id}");
        }
    }

    #[test]
    fn triforce_choices_and_rows_need_the_triforce_hunt_win_condition() {
        for (id, value) in [("bridge", crate::triforce::BRIDGE_VALUE), ("shuffle_ganon_bosskey", crate::triforce::LACS_VALUE)] {
            let rows: Vec<OptRow> = opt_rows(&view(id));
            assert_eq!(rows.iter().find(|r| r.1 == value).map(|r| r.4.as_str()), Some("triforce_hunt"), "{id}");
        }
        for id in ["triforce_count_per_world", "triforce_goal_per_world", crate::triforce::GANON_SETTING] {
            assert_eq!(schema().get(id).unwrap().needs_text, "Win Condition as Triforce Hunt", "{id}");
        }
        for id in ["triforce_count_per_world", "triforce_goal_per_world"] {
            let s: &Setting = schema().get(id).unwrap();
            let v: Json = view(id);
            assert_eq!((text(&v, "label"), text(&v, "tip")), (s.label.clone(), s.tip.clone()), "{id}");
            assert_eq!(control(id).map(|c| c.page.id.as_str()), Some("win"), "{id}");
            assert_eq!(text(&v, "kind"), "number", "{id}");
            let bounds: (Option<i64>, Option<i64>) = (v.get("min").and_then(|x| x.as_i64()), v.get("max").and_then(|x| x.as_i64()));
            assert_eq!(bounds, (Some(s.min), Some(s.max)), "{id}");
            assert_eq!(text(&v, "needs"), "", "{id}");
        }
        let j: Json = crate::settings::export::schema_json(schema(), &[]);
        let row: &Json = j.get("settings").and_then(|x| x.as_arr()).unwrap().iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some("triforce_goal_per_world")).unwrap();
        assert_eq!(row.get("needs_text").and_then(|x| x.as_str()), Some("Win Condition as Triforce Hunt"));
    }

    #[test]
    fn the_shopsanity_view_lists_off_0_to_8_items_and_random_all_live() {
        let rows: Vec<(String, String, bool)> = opt_rows(&view("shuffle_shops")).into_iter().map(|(l, o, _, live, _)| (l, o, live)).collect();
        let want: Vec<(String, String, bool)> = [
            ("Off", "off"),
            ("0 Items", "shuffle"),
            ("1 Item", "deals_1"),
            ("2 Items", "deals_2"),
            ("3 Items", "deals_3"),
            ("4 Items", "deals_4"),
            ("5 Items", "deals_5"),
            ("6 Items", "deals_6"),
            ("7 Items", "deals_7"),
            ("8 Items", "deals_8"),
            ("Random", "random"),
        ]
        .iter()
        .map(|(l, o)| (l.to_string(), o.to_string(), true))
        .collect();
        assert_eq!(rows, want);
    }

    #[test]
    fn each_price_view_has_a_live_set_by_wallet_option_and_none_is_not_built() {
        let j: Json = menu_json(schema());
        let all: Vec<(String, Json)> = json_views(&j);
        for id in ["shopsanity_prices", "scrub_prices", "merchant_prices", "fairy_prices"] {
            let s: &Setting = schema().get(id).unwrap();
            let c: &Choice = s.choices.iter().find(|c| c.id == "wallet").unwrap_or_else(|| panic!("{id} has no wallet choice"));
            assert_eq!((c.label.as_str(), c.hidden), ("Set By Wallet", false), "{id}");
            assert!(page_of(&j, id).is_some(), "{id} is not in the menu");
            let hits: Vec<&(String, Json)> = all.iter().filter(|(k, _)| k == id).collect();
            match hits.as_slice() {
                [] => assert!(ui::ui_data().setting(id).is_some_and(|u| u.view.is_none()), "{id}"),
                [(_, v)] => {
                    let rows: Vec<OptRow> = opt_rows(v);
                    let wallet: Vec<&OptRow> = rows.iter().filter(|r| r.0 == "Set By Wallet").collect();
                    assert_eq!(wallet.len(), 1, "{id}: {rows:?}");
                    assert_eq!((wallet[0].1.as_str(), wallet[0].3), ("wallet", true), "{id}");
                }
                _ => panic!("{id} has more than one view"),
            }
        }
        for (id, v) in json_views(&j) {
            for (label, _, _, live, _) in opt_rows(&v) {
                assert!(!(label == "Set By Wallet" && !live), "{id} lists Set By Wallet as not built");
            }
        }
    }

    #[test]
    fn the_shop_and_price_tips_have_no_untested_text_semicolon_or_em_dash() {
        let all: Vec<(String, Json)> = json_views(&menu_json(schema()));
        for id in ["shuffle_shops", "shopsanity_prices", "scrub_prices", "merchant_prices", "fairy_prices"] {
            let mut tips: Vec<String> = vec![schema().get(id).unwrap().tip.clone()];
            tips.extend(all.iter().filter(|(k, _)| k == id).map(|(_, v)| text(v, "tip")));
            for t in tips {
                assert!(!t.contains("ntested"), "{id}: {t}");
                assert!(!t.contains(';') && !t.contains('\u{2014}'), "{id}: {t}");
            }
        }
    }

    #[test]
    fn ganons_trials_offers_skip_set_number_and_random_and_random_turns_on_the_random_toggle() {
        let want: Vec<OptRow> = owned(&[
            ("Skip", "true", "trials_random=false", true, ""),
            ("Set Number", "false", "trials_random=false", true, ""),
            ("Random", "false", "trials_random=true", true, ""),
        ]);
        let v: Json = view("skip_ganon_trials");
        assert_eq!(opt_rows(&v), want);
        let t: String = text(&v, "tip");
        let lines: Vec<&str> = t.split("\n\n").collect();
        assert_eq!(lines.len(), want.len());
        for (l, o) in lines.iter().zip(want.iter()) {
            assert!(l.starts_with(&format!("{} - ", o.0)), "{l}");
        }
    }

    #[test]
    fn the_random_trials_setting_is_hidden_in_the_section_of_the_trials_count() {
        assert_eq!(problems(schema()), Vec::<String>::new());
        let j: Json = menu_json(schema());
        let mut beside: usize = 0;
        for p in j.as_arr().unwrap() {
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                let ids: Vec<Json> = s.get("ids").and_then(|x| x.as_arr()).unwrap().to_vec();
                let hs: Vec<Json> = s.get("hidden").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default();
                if hs.iter().any(|x| x.as_str() == Some("trials_random")) && ids.iter().any(|x| x.as_str() == Some("trials")) {
                    beside += 1;
                }
            }
        }
        assert_eq!(shown_and_hidden(&j, "trials_random"), (0, 1));
        assert_eq!(beside, 1);
    }

    #[test]
    fn the_trials_count_view_needs_random_off_and_every_other_number_view_needs_nothing() {
        let mut seen: Vec<(String, String)> = Vec::new();
        for (id, v) in json_views(&menu_json(schema())) {
            if v.get("kind").and_then(|x| x.as_str()) == Some("number") {
                seen.push((id.clone(), v.get("needs").and_then(|x| x.as_str()).unwrap_or_else(|| panic!("{id} has no needs")).to_string()));
            }
        }
        let trials: Vec<&(String, String)> = seen.iter().filter(|(id, _)| id == "trials").collect();
        assert_eq!(trials, vec![&("trials".to_string(), "!trials_random".to_string())]);
        for (id, n) in seen.iter().filter(|(id, _)| id != "trials") {
            assert_eq!(n, "", "{id}");
        }
        assert!(seen.len() >= 2, "{seen:?}");
        let v: Json = view("trials");
        assert_eq!((v.get("min").and_then(|x| x.as_i64()), v.get("max").and_then(|x| x.as_i64())), (Some(0), Some(6)));
    }

    #[test]
    fn the_keyring_count_view_goes_from_one_to_eight_like_its_setting() {
        let v: Json = view(crate::key_rings::COUNT);
        let s: &Setting = schema().get(crate::key_rings::COUNT).unwrap();
        let bounds: (Option<i64>, Option<i64>) = (v.get("min").and_then(|x| x.as_i64()), v.get("max").and_then(|x| x.as_i64()));
        assert_eq!(bounds, (Some(1), Some(8)));
        assert_eq!(bounds, (Some(s.min), Some(s.max)));
    }
}
