use crate::heat::weights::{eval_entropy, EntropyEval};
use crate::settings::{schema, Setting, Settings};
use crate::slice::unsupported;

use super::EntropyScore;

fn text<'a>(s: &'a Settings, id: &'a str) -> &'a str {
    s.text(id).unwrap_or("")
}

fn collect_unsupported(s: &Settings) -> Vec<String> {
    let mut bad: Vec<String> = Vec::new();
    let def: Settings = Settings::default();
    if text(s, "shuffle_scrubs") != "off" {
        bad.push("shuffle_scrubs".to_string());
    }
    if text(s, "shuffle_hideoutkeys") != "vanilla" {
        bad.push("shuffle_hideoutkeys".to_string());
    }
    if matches!(text(s, "shuffle_entrances"), "overworld" | "everything") {
        bad.push("shuffle_entrances".to_string());
    }
    if text(s, "zora_fountain") == "adult" {
        bad.push("zora_fountain".to_string());
    }
    if matches!(text(s, "bridge"), "stones" | "tokens" | "hearts") {
        bad.push("bridge".to_string());
    }
    if matches!(
        text(s, "shuffle_ganon_bosskey"),
        "stones" | "medallions" | "dungeons" | "tokens" | "hearts"
    ) {
        bad.push("shuffle_ganon_bosskey".to_string());
    }
    for st in &schema().settings {
        let st_ref: &Setting = st;
        if unsupported::not_yet(&st_ref.id) && s.get(&st_ref.id) != def.get(&st_ref.id) {
            bad.push(st_ref.id.clone());
        }
    }
    bad.sort();
    bad.dedup();
    bad
}

pub(crate) fn compute(raw: &Settings) -> EntropyScore {
    let mut norm: Settings = raw.clone();
    norm.normalize();
    let ev: EntropyEval = eval_entropy(&norm);
    let unsupported_ids: Vec<String> = collect_unsupported(&norm);
    EntropyScore {
        total: ev.total,
        tier: super::tier_for(ev.total),
        categories: ev.categories,
        factors: ev.factors,
        unsupported: unsupported_ids,
    }
}
