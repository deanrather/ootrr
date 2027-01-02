use std::collections::HashMap as Map;
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use ootrr_core::TITLE_ID;
use ootrr_core::custom_enemies as ce;
use ootrr_core::difficulty::gates::LEEVER_GIANT;
use ootrr_core::enemy_rando::data as ed;
use ootrr_core::enemy_souls::Mode as SoulsMode;
use ootrr_core::gates::build::{Gate, build, stage_in};
use ootrr_core::modpack::Pack;
use ootrr_core::romfs::Romfs;
use ootrr_core::rsizetable::{self, Rst};
use ootrr_core::staging::{self, Out};

pub const MOD_NAME: &str = "gate-try";

pub fn map_for_age(map: &str, age: &str) -> String {
    if let Some(stem) = map.strip_suffix("_Child") {
        if age == "adult" {
            return format!("{stem}_Adult");
        }
    } else if let Some(stem) = map.strip_suffix("_Adult") {
        if age == "child" {
            return format!("{stem}_Child");
        }
    }
    map.to_string()
}

pub fn select_gates(all: &[Gate], map: &str, gate_id: Option<&str>) -> Vec<Gate> {
    all.iter()
        .filter(|g| g.map == map && (!g.held || gate_id == Some(g.key.as_str())))
        .cloned()
        .collect()
}

pub fn check_requested_gate(all: &[Gate], map: &str, gate_id: Option<&str>) -> Result<(), String> {
    let Some(gid) = gate_id else {
        return Ok(());
    };
    if !gid.starts_with("extra/gate_") {
        return Ok(());
    }
    if all.iter().any(|g| g.key == gid && g.map == map) {
        return Ok(());
    }
    if let Some(other) = all.iter().find(|g| g.key == gid) {
        let hint: &str = if map.ends_with("_Adult") {
            " (switch age or copy to adult first)"
        } else if map.ends_with("_Child") {
            " (switch age or copy to child first)"
        } else {
            ""
        };
        return Err(format!("Gate {gid} is on {}, not {map}{hint}", other.map));
    }
    Err(format!("Gate {gid} was not found on {map}"))
}

fn mod_toml_text() -> &'static str {
    "id = \"local/gate-try\"\nname = \"gate-try\"\nversion = \"0.9.0\"\ndescription = \"DevTools Try in game temporary gate build.\"\norder = \"last\"\n"
}

pub fn build_gate_mod(romfs: &P, data_dir: &P, map: &str, gate_id: Option<&str>, load_dir: &P) -> Result<PB, String> {
    let data_root: PB = if data_dir.join("gates.json").is_file() { data_dir.to_path_buf() } else { data_dir.join("data") };
    let kinds: String = fs::read_to_string(data_root.join("enemy_kinds.json")).map_err(|e| format!("read enemy_kinds.json: {e}"))?;
    let places: String = fs::read_to_string(data_root.join("enemy_placements.json")).map_err(|e| format!("read enemy_placements.json: {e}"))?;
    let gates: String = fs::read_to_string(data_root.join("gates.json")).map_err(|e| format!("read gates.json: {e}"))?;
    let d: ed::Data = ed::Data::parse(&kinds, &places, &gates).map_err(|e| format!("parse data: {e}"))?;
    let all: Vec<Gate> = build(&d).map_err(|e| format!("build gates: {e}"))?;
    check_requested_gate(&all, map, gate_id)?;
    let picked: Vec<Gate> = select_gates(&all, map, gate_id);
    let mod_dir: PB = load_dir.join(TITLE_ID).join(MOD_NAME);
    if mod_dir.exists() {
        fs::remove_dir_all(&mod_dir).map_err(|e| format!("clear previous mod dir: {e}"))?;
    }
    let mut rf: Romfs = Romfs::open(romfs).map_err(|e| format!("open romfs: {e}"))?;
    let none = |_p: &str| -> Option<Vec<u8>> { None };
    let (outs, _): (Vec<Out>, _) = stage_in(&mut rf, &none, &d, &picked, &Map::new(), SoulsMode::Off).map_err(|e| format!("stage gates: {e}"))?;
    let giant: bool = picked.iter().any(|g| g.new_kind == LEEVER_GIANT || g.spot_kinds.iter().any(|k| k == LEEVER_GIANT));
    let custom: ce::Placed = ce::scan_placed(&mut rf, &outs, giant, false).map_err(|e| format!("scan custom enemies: {e}"))?;
    let pk: Pack = Pack::create(load_dir, TITLE_ID, MOD_NAME).map_err(|e| format!("create mod pack: {e}"))?;
    let mut rst: Option<Rst> = Some(rsizetable::load(&mut rf).map_err(|e| format!("load size table: {e}"))?);
    for x in &outs {
        pk.write_romfs(&x.path, &x.z).map_err(|e| format!("write {}: {e}", x.path))?;
        if let Some(t) = rst.as_mut() {
            staging::grow_out(&mut rf, t, x).map_err(|e| format!("size {}: {e}", x.path))?;
        }
    }
    ce::write_placed(&mut rf, &pk, &mut rst, &custom, &ootrr_core::difficulty::Opts::default()).map_err(|e| format!("write custom enemies: {e}"))?;
    if let Some(t) = rst {
        let z: Vec<u8> = t.to_zs().map_err(|e| format!("encode size table: {e}"))?;
        pk.write_romfs(rsizetable::TABLE_PATH, &z).map_err(|e| format!("write size table: {e}"))?;
    }
    fs::write(mod_dir.join("mod.toml"), mod_toml_text()).map_err(|e| format!("write mod.toml: {e}"))?;
    Ok(mod_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_map_for_age_swaps_overworld_suffix_and_keeps_shared_maps() {
        assert_eq!(map_for_age("LostWood_Child", "adult"), "LostWood_Adult");
        assert_eq!(map_for_age("LostWood_Adult", "child"), "LostWood_Child");
        assert_eq!(map_for_age("LostWood_Child", "child"), "LostWood_Child");
        assert_eq!(map_for_age("InsideTheDekuTree", "adult"), "InsideTheDekuTree");
        assert_eq!(map_for_age("InsideTheDekuTree", "child"), "InsideTheDekuTree");
    }

    #[test]
    fn bug_check_requested_gate_errors_when_custom_gate_is_on_other_age_map() {
        let kinds_json: &str = include_str!("../../data/enemy_kinds.json");
        let base_json: &str = "{\"source\":\"extra\",\"setting\":\"enemy_gates\",\"map\":\"LostWood\",\"room\":null,\"module\":null,\"timed\":false,\"opens\":null,\"watches\":[],\"targets\":[{\"kind\":\"wall\",\"style\":\"enemy_barrier_08\",\"name\":\"Test\",\"map\":\"LostWood_Child\",\"walls\":[[[0.0,0.0,0.0],[4.0,0.0,0.0]]],\"sink\":0.0,\"radius\":8.0,\"loose\":[],\"scale\":1.0,\"closed_forest_only\":false,\"spot\":[2.0,0.0,2.0]}],\"locks\":[],\"can_have\":{\"enemies\":{\"guard_kind\":null,\"more_kind\":null,\"zone\":{\"center\":[2.0,0.0,2.0],\"half\":[2.0,2.0],\"height\":8.0,\"yaw\":0.0}}},\"can_be_swapped\":false,\"cannot_be_swapped_reason\":\"wip\",\"challenge\":null,\"special\":null,\"can_be_used\":false,\"cannot_be_used_reason\":\"wip\"}";
        let gates_json: String = format!("{{\"extra/gate_09\":{base_json}}}");
        let d: ed::Data = ed::Data::parse(kinds_json, "[]", &gates_json).unwrap();
        let all: Vec<Gate> = build(&d).unwrap();
        assert!(check_requested_gate(&all, "LostWood_Child", Some("extra/gate_09")).is_ok());
        assert!(check_requested_gate(&all, "LostWood_Adult", None).is_ok());
        assert!(check_requested_gate(&all, "LostWood_Adult", Some("vanilla/gate_01")).is_ok());
        let err: String = check_requested_gate(&all, "LostWood_Adult", Some("extra/gate_09")).unwrap_err();
        assert_eq!(err, "Gate extra/gate_09 is on LostWood_Child, not LostWood_Adult (switch age or copy to adult first)");
    }
}
