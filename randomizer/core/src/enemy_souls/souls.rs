use crate::boss_souls::{Boss as Bo, POSES as Ps};

pub const KIND: &str = "EnemySoul";
pub const TABLE: &str = "enemies";
pub const FLAG_PREFIX: &str = "Ootrr_EnemySoul_";

const fn soul(tag: &'static str, name: &'static str, item: &'static str, flag: &'static str, text: &'static str, dict: &'static str) -> Bo {
    Bo { tag, name, item, event: "", table: TABLE, flag, text, module: "", call: "", gates: &[], dict, poses: Ps, below: 0.0 }
}

pub const SOULS: [Bo; 38] = [
    soul("EAnubis", "Anubis", "Anubis Soul", "Ootrr_EnemySoul_Anubis", "You found the soul of the Anubis. Anubis now appear.", "Enemy_Anubis_Dictionary"),
    soul("EArmos", "Armos", "Armos Soul", "Ootrr_EnemySoul_Armos", "You found the soul of the Armos. Armos now appear.", "Enemy_Amos_Dictionary"),
    soul("EBeamos", "Beamos", "Beamos Soul", "Ootrr_EnemySoul_Beamos", "You found the soul of the Beamos. Beamos now appear.", "Enemy_Beamos_Dictionary"),
    soul("EBiri", "Biri", "Biri Soul", "Ootrr_EnemySoul_Biri", "You found the soul of the Biri. Biris and Baris now appear.", "Enemy_Biri_Dictionary"),
    soul("EBubble", "Bubble", "Bubble Soul", "Ootrr_EnemySoul_Bubble", "You found the soul of the Bubble. Bubbles now appear.", "Enemy_Bubble_Blue_Dictionary"),
    soul("EDarkLink", "Dark Link", "Dark Link Soul", "Ootrr_EnemySoul_Dark_Link", "You found the soul of Dark Link. Dark Link now appears.", "Enemy_MiddleBoss_DarkLink_Dictionary"),
    soul("EDeadHand", "Dead Hand", "Dead Hand Soul", "Ootrr_EnemySoul_Dead_Hand", "You found the soul of the Dead Hand. Dead Hands now appear.", "Enemy_DeadHand_Dictionary"),
    soul("EDekuBaba", "Deku Baba", "Deku Baba Soul", "Ootrr_EnemySoul_Deku_Baba", "You found the soul of the Deku Baba. Deku Babas now appear.", "Enemy_Dekubaba_Dictionary"),
    soul("EDinolfos", "Dinolfos", "Dinolfos Soul", "Ootrr_EnemySoul_Dinolfos", "You found the soul of the Dinolfos. Dinolfos now appear.", "Enemy_Dinolfos_Dictionary"),
    soul("EDodongo", "Dodongo", "Dodongo Soul", "Ootrr_EnemySoul_Dodongo", "You found the soul of the Dodongo. Dodongos now appear.", "Enemy_Dodongo_Dictionary"),
    soul("EFlareDnc", "Flare Dancer", "Flare Dancer Soul", "Ootrr_EnemySoul_Flare_Dancer", "You found the soul of the Flare Dancer. Flare Dancers now appear.", "Enemy_MiddleBoss_FlareDancer_Dictionary"),
    soul("EFloorMst", "Floormaster", "Floormaster Soul", "Ootrr_EnemySoul_Floormaster", "You found the soul of the Floormaster. Floormasters now appear.", "Enemy_Floormaster_Dictionary"),
    soul("EFreezard", "Freezard", "Freezard Soul", "Ootrr_EnemySoul_Freezard", "You found the soul of the Freezard. Freezards now appear.", "Enemy_Freezard_Dictionary"),
    soul("EGerudo", "Gerudo", "Gerudo Soul", "Ootrr_EnemySoul_Gerudo", "You found the soul of the Gerudo. Gerudo fighters now appear.", "Enemy_MiddleBoss_GerudoThief_Dictionary"),
    soul("EGohmaLrv", "Gohma Larvae", "Gohma Larvae Soul", "Ootrr_EnemySoul_Gohma_Larvae", "You found the soul of the Gohma Larvae. Gohma Larvae now appear.", "Enemy_Gohma_Larva_Dictionary"),
    soul("EGuay", "Guay", "Guay Soul", "Ootrr_EnemySoul_Guay", "You found the soul of the Guay. Guays now appear.", "Enemy_Guay_Dictionary"),
    soul("EIronKnck", "Iron Knuckle", "Iron Knuckle Soul", "Ootrr_EnemySoul_Iron_Knuckle", "You found the soul of the Iron Knuckle. Iron Knuckles now appear.", "Enemy_IronKnuckle_Black_Dictionary"),
    soul("EKeese", "Keese", "Keese Soul", "Ootrr_EnemySoul_Keese", "You found the soul of the Keese. Keese now appear.", "Enemy_Keese_Dictionary"),
    soul("ELeever", "Leever", "Leever Soul", "Ootrr_EnemySoul_Leever", "You found the soul of the Leever. Leevers now appear.", "Enemy_Leever_Dictionary"),
    soul("ELikeLike", "Like Like", "Like Like Soul", "Ootrr_EnemySoul_Like_Like", "You found the soul of the Like Like. Like Likes now appear.", "Enemy_LikeLike_Dictionary"),
    soul("ELizalfos", "Lizalfos", "Lizalfos Soul", "Ootrr_EnemySoul_Lizalfos", "You found the soul of the Lizalfos. Lizalfos now appear.", "Enemy_MiddleBoss_Lizalfos_Dictionary"),
    soul("EMoblin", "Moblin", "Moblin Soul", "Ootrr_EnemySoul_Moblin", "You found the soul of the Moblin. Moblins now appear.", "Enemy_Moblin_Dictionary"),
    soul("EOctorok", "Octorok", "Octorok Soul", "Ootrr_EnemySoul_Octorok", "You found the soul of the Octorok. Octoroks now appear.", "Enemy_Octorok_Dictionary"),
    soul("EPeahat", "Peahat", "Peahat Soul", "Ootrr_EnemySoul_Peahat", "You found the soul of the Peahat. Peahats now appear.", "Enemy_Peahat_Dictionary"),
    soul("EPoe", "Poe", "Poe Soul", "Ootrr_EnemySoul_Poe", "You found the soul of the Poe. Poes now appear.", "Enemy_Poe_Dictionary"),
    soul("ERedead", "ReDead", "ReDead Soul", "Ootrr_EnemySoul_ReDead", "You found the soul of the ReDead. ReDeads and Gibdos now appear.", "Enemy_ReDead_Dictionary"),
    soul("EShabom", "Shabom", "Shabom Soul", "Ootrr_EnemySoul_Shabom", "You found the soul of the Shabom. Shaboms now appear.", "Enemy_Shabom_Dictionary"),
    soul("EShellBld", "Shell Blade", "Shell Blade Soul", "Ootrr_EnemySoul_Shell_Blade", "You found the soul of the Shell Blade. Shell Blades now appear.", "Enemy_ShellBlade_Dictionary"),
    soul("ESkullKid", "Skull Kid", "Skull Kid Soul", "Ootrr_EnemySoul_Skull_Kid", "You found the soul of the Skull Kid. Skull Kids now appear.", "Enemy_SkullKid_Dictionary"),
    soul("ESkultula", "Skulltula", "Skulltula Soul", "Ootrr_EnemySoul_Skulltula", "You found the soul of the Skulltula. Skulltulas now appear.", "Enemy_Skulltula_Dictionary"),
    soul("ESpike", "Spike", "Spike Soul", "Ootrr_EnemySoul_Spike", "You found the soul of the Spike. Spikes now appear.", "Enemy_Spike_Dictionary"),
    soul("EStalfos", "Stalfos", "Stalfos Soul", "Ootrr_EnemySoul_Stalfos", "You found the soul of the Stalfos. Stalfos now appear.", "Enemy_Stalfos_Dictionary"),
    soul("EStinger", "Stinger", "Stinger Soul", "Ootrr_EnemySoul_Stinger", "You found the soul of the Stinger. Stingers now appear.", "Enemy_Stinger_Dictionary"),
    soul("ETailpas", "Tailpasaran", "Tailpasaran Soul", "Ootrr_EnemySoul_Tailpasaran", "You found the soul of the Tailpasaran. Tailpasarans now appear.", "Enemy_Tailpasaran_Dictionary"),
    soul("ETektite", "Tektite", "Tektite Soul", "Ootrr_EnemySoul_Tektite", "You found the soul of the Tektite. Tektites now appear.", "Enemy_Tektite_Red_Dictionary"),
    soul("ETorchSlg", "Torch Slug", "Torch Slug Soul", "Ootrr_EnemySoul_Torch_Slug", "You found the soul of the Torch Slug. Torch Slugs now appear.", "Enemy_TorchSlug_Dictionary"),
    soul("EWallMst", "Wallmaster", "Wallmaster Soul", "Ootrr_EnemySoul_Wallmaster", "You found the soul of the Wallmaster. Wallmasters now appear.", "Enemy_Wallmaster_Dictionary"),
    soul("EWolfos", "Wolfos", "Wolfos Soul", "Ootrr_EnemySoul_Wolfos", "You found the soul of the Wolfos. Wolfos now appear.", "Enemy_Wolfos_Dictionary"),
];

pub fn of_item(item: &str) -> Option<&'static Bo> {
    SOULS.iter().find(|b| b.item == item)
}

pub fn is_item(item: &str) -> bool {
    of_item(item).is_some()
}

pub fn flags(on: bool) -> Vec<String> {
    if on { SOULS.iter().map(|b| b.flag.to_string()).collect() } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;
    use crate::enemy_rando::data::{self as ed_mod, Data as Ed};
    use crate::slice::data::Data as Da;

    #[test]
    fn enemy_souls_are_the_38_souls_of_the_enemy_data_with_their_own_items_flags_and_texts() {
        let ed: &Ed = ed_mod::data().unwrap();
        let want: BS<String> = ed.kinds.values().filter(|k| !k.soul_exempt).filter_map(|k| k.soul.clone()).collect();
        assert_eq!(want.len(), 38, "{want:?}");
        let got: BS<String> = SOULS.iter().map(|b| b.flag.strip_prefix(FLAG_PREFIX).unwrap().to_string()).collect();
        assert_eq!(got, want);
        let d: Da = Da::load().unwrap();
        let mut seen: BS<&str> = BS::new();
        for b in &SOULS {
            let soul: &str = b.flag.strip_prefix(FLAG_PREFIX).unwrap();
            assert_eq!(b.item, format!("{} Soul", soul.replace('_', " ")), "{soul}");
            assert!(d.item(b.item).is_some_and(|i| i.kind == KIND && i.adv && i.actor.is_none() && i.dungeon.is_none()), "{}", b.item);
            assert!(b.flag.len() <= crate::ap::saved::MAX_NAME, "{}", b.flag);
            assert!(b.tag.len() <= 9 && b.tag.starts_with('E'), "{}", b.tag);
            assert!(crate::boss_souls::BOSSES.iter().all(|x| x.tag != b.tag && x.item != b.item && x.flag != b.flag), "{}", b.tag);
            for k in [b.tag, b.item, b.flag, b.dict] {
                assert!(seen.insert(k), "{k}");
            }
            assert!(b.text.starts_with("You found the soul of ") && b.text.contains(b.name) && b.text.split_whitespace().count() <= 20, "{}", b.text);
            assert!(b.dict.starts_with("Enemy_") && b.dict.ends_with("_Dictionary"), "{}", b.dict);
            assert_eq!(crate::boss_souls::of_item(b.item), Some(b));
            assert_eq!(crate::boss_souls::of_tag(b.tag), Some(b));
            assert_eq!(crate::boss_souls::tbox::content(b.tag), format!("TBox_Soul_{}", b.tag));
            assert!(crate::boss_souls::chest::event_name(b.tag, crate::progressive::Size::Small).len() <= 29, "{}", b.tag);
        }
        assert_eq!(d.items.iter().filter(|i| i.kind == KIND).count(), 38);
        assert_eq!(of_item("Lizalfos Soul").unwrap().shown(), "Lizalfos Soul");
        assert!(!is_item("Queen Gohma Soul") && is_item("Keese Soul"));
        assert_eq!(flags(true).len(), 38);
        assert!(flags(false).is_empty());
    }
}
