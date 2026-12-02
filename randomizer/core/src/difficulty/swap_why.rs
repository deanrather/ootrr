use crate::difficulty::horde;
use crate::difficulty::swap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Why {
    DreamWorld,
    Demo,
    MapSkipped,
    Peaceful,
    Boss,
    Miniboss,
    GoldSkulltula,
    Scrub,
    NotSource,
    Mini,
    Fixed,
    NoHash,
    Added,
    ExtraKey,
    Phive,
    Tied,
    Referenced,
    NoPos,
    Kept,
    Source,
    NearBoss,
    Counted,
    Locked,
    NoOption,
    BossGate,
    GateMech,
    KeptRoom,
    GateNode,
    RuleBars,
    NotWaited,
    NeverFrom,
    GateNoOption,
    NoTarget,
    Unplaced,
    NoDonor,
    NoSpot,
    RefGate,
    RefCounter,
    RefEvent,
    RefScrub,
    RefNpc,
    RefLink,
    TiedEvent,
    TiedGameData,
    Prop,
    Hand,
    EventKind,
    FitMedium,
    FitWide,
    FitTall,
    FitRoof,
    FitNeighbour,
    FitCap,
    FitUnmeasured,
    FitNoSize,
    Rails,
    LinkEnemy,
    LinkEvent,
    LinkObject,
    NameRead,
    NameFlow,
    Untested,
    SameKind,
    KeptKind,
    MapRule,
    Percher,
    Blade,
    Tunic,
    RoomRule,
    Arrival,
    NoFloor,
    Tight,
    GateList,
    Timed,
    NoFit,
}

pub const ALL: &[Why] = &[
    Why::DreamWorld,
    Why::Demo,
    Why::MapSkipped,
    Why::Peaceful,
    Why::Boss,
    Why::Miniboss,
    Why::GoldSkulltula,
    Why::Scrub,
    Why::NotSource,
    Why::Mini,
    Why::Fixed,
    Why::NoHash,
    Why::Added,
    Why::ExtraKey,
    Why::Phive,
    Why::Tied,
    Why::Referenced,
    Why::NoPos,
    Why::Kept,
    Why::Source,
    Why::NearBoss,
    Why::Counted,
    Why::Locked,
    Why::NoOption,
    Why::BossGate,
    Why::GateMech,
    Why::KeptRoom,
    Why::GateNode,
    Why::RuleBars,
    Why::NotWaited,
    Why::NeverFrom,
    Why::GateNoOption,
    Why::NoTarget,
    Why::Unplaced,
    Why::NoDonor,
    Why::NoSpot,
    Why::RefGate,
    Why::RefCounter,
    Why::RefEvent,
    Why::RefScrub,
    Why::RefNpc,
    Why::RefLink,
    Why::TiedEvent,
    Why::TiedGameData,
    Why::Prop,
    Why::Hand,
    Why::EventKind,
    Why::FitMedium,
    Why::FitWide,
    Why::FitTall,
    Why::FitRoof,
    Why::FitNeighbour,
    Why::FitCap,
    Why::FitUnmeasured,
    Why::FitNoSize,
    Why::Rails,
    Why::LinkEnemy,
    Why::LinkEvent,
    Why::LinkObject,
    Why::NameRead,
    Why::NameFlow,
    Why::Untested,
    Why::SameKind,
    Why::KeptKind,
    Why::MapRule,
    Why::Percher,
    Why::Blade,
    Why::Tunic,
    Why::RoomRule,
    Why::Arrival,
    Why::NoFloor,
    Why::Tight,
    Why::GateList,
    Why::Timed,
    Why::NoFit,
];

impl Why {
    pub fn key(self) -> &'static str {
        match self {
            Why::DreamWorld => "dream_world",
            Why::Demo => "demo_map",
            Why::MapSkipped => "map_skipped",
            Why::Peaceful => "peaceful_map",
            Why::Boss => "boss",
            Why::Miniboss => "miniboss",
            Why::GoldSkulltula => "gold_skulltula",
            Why::Scrub => "scrub",
            Why::NotSource => "kind_not_in_table",
            Why::Mini => "mini_class",
            Why::Fixed => "fixed",
            Why::NoHash => "no_hash",
            Why::Added => "added",
            Why::ExtraKey => "not_free_extra_key",
            Why::Phive => "not_free_phive",
            Why::Tied => "not_free_tied_key",
            Why::Referenced => "not_free_referenced",
            Why::NoPos => "no_position",
            Why::Kept => "kept",
            Why::Source => "source_only",
            Why::NearBoss => "near_boss",
            Why::Counted => "counted_room",
            Why::Locked => "locked_room",
            Why::NoOption => "no_option",
            Why::BossGate => "kill_room_boss",
            Why::GateMech => "kill_room_mech",
            Why::KeptRoom => "kill_room_kept",
            Why::GateNode => "kill_room_node",
            Why::RuleBars => "kill_room_rule",
            Why::NotWaited => "kill_room_not_waited",
            Why::NeverFrom => "kill_room_never_from",
            Why::GateNoOption => "kill_room_no_option",
            Why::NoTarget => "no_target",
            Why::Unplaced => "unplaced",
            Why::NoDonor => "no_donor",
            Why::NoSpot => "no_spot",
            Why::RefGate => "not_free_kill_room_group",
            Why::RefCounter => "not_free_counter_link",
            Why::RefEvent => "not_free_event_link",
            Why::RefScrub => "not_free_scrub_link",
            Why::RefNpc => "not_free_npc_link",
            Why::RefLink => "not_free_other_link",
            Why::TiedEvent => "not_free_event_key",
            Why::TiedGameData => "not_free_game_data_key",
            Why::Prop => "prop",
            Why::Hand => "dead_hand_hand",
            Why::EventKind => "event_kind",
            Why::FitMedium => "fit_medium",
            Why::FitWide => "fit_too_wide",
            Why::FitTall => "fit_too_tall",
            Why::FitRoof => "fit_no_roof",
            Why::FitNeighbour => "fit_neighbour_close",
            Why::FitCap => "fit_cap",
            Why::FitUnmeasured => "fit_unmeasured",
            Why::FitNoSize => "fit_no_size",
            Why::Rails => "not_free_rails",
            Why::LinkEnemy => "not_free_links_enemy",
            Why::LinkEvent => "not_free_links_event",
            Why::LinkObject => "not_free_links_object",
            Why::NameRead => "not_free_name_read",
            Why::NameFlow => "not_free_name_flow",
            Why::Untested => "untested",
            Why::SameKind => "same_kind",
            Why::KeptKind => "kept_kind",
            Why::MapRule => "map_rule",
            Why::Percher => "percher",
            Why::Blade => "sword_only",
            Why::Tunic => "tunic_map",
            Why::RoomRule => "room_rule",
            Why::Arrival => "near_arrival",
            Why::NoFloor => "no_floor",
            Why::Tight => "tight_room",
            Why::GateList => "kill_room_list",
            Why::Timed => "timed_room",
            Why::NoFit => "no_fit",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Why::DreamWorld => "a dream world copy of a map (Banc/DreamWorld), never swapped",
            Why::Demo => "a cutscene map (Demo_), never swapped",
            Why::MapSkipped => "the map is in horde::SKIP_MAPS (towns, castle, Gerudo Training Ground, crumbling castle, final maps); All kinds swaps on every one but the Sage room and Ganon's last fight (swap::SWAP_ONLY)",
            Why::Peaceful => "a peaceful town map (horde::PEACEFUL); All kinds swaps there (swap::SWAP_ONLY)",
            Why::Boss => "a dungeon boss",
            Why::Miniboss => "a miniboss (Enemy_MiddleBoss)",
            Why::GoldSkulltula => "a Gold Skulltula: a check, never swapped",
            Why::Scrub => "a Deku Scrub: shops, the Lost Woods stage and puzzle orders",
            Why::NotSource => "the kind is not in the swap table (horde::KINDS)",
            Why::Mini => "a Mini class kind (Stalfos, Dinolfos, silver Iron Knuckle, White Wolfos): never swapped out of its spot",
            Why::Fixed => "the kind is in swap::FIXED (Skullwalltula off child maps, Blue Tektite, Armos)",
            Why::NoHash => "the placement has no hash",
            Why::Added => "not a vanilla placement",
            Why::ExtraKey => "not free: a top-level key beyond the template (Links, Name, Rails, IsForceActive and others)",
            Why::Phive => "not free: its physics body is not exactly its own",
            Why::Tied => "not free: a Dynamic key ties it to an event, game data or a drop table",
            Why::Referenced => "not free: its hash is referenced elsewhere in the map files (groups, links, counters)",
            Why::NoPos => "the placement has no position",
            Why::Kept => "kept by swap::KEEP or a Dodongo's Cavern blaster: the game uses it to open a way",
            Why::Source => "in swap::SOURCES (Deku Baba): the logic counts on it for sticks and nuts",
            Why::NearBoss => "in or near a boss or miniboss room",
            Why::Counted => "in a counted room (an enemy counter or a referenced enemy) or near one",
            Why::Locked => "in a room that locks its doors, or near a locking door",
            Why::NoOption => "no kind in the pool passes the spot's rules",
            Why::BossGate => "a boss kill room",
            Why::GateMech => "a kill room whose mechanism is not a counter or a simple node (in All kinds a typed node counts too)",
            Why::KeptRoom => "a kill room in gate_kills::KEPT_ROOMS",
            Why::GateNode => "a kill room where a waited enemy stands on a node the swap cannot keep",
            Why::RuleBars => "a kill room whose reviewed rule row keeps its enemies",
            Why::NotWaited => "the kill room does not wait on this enemy",
            Why::NeverFrom => "a kind that never changes in a kill room (gate_kills::NEVER_FROM or KEEP)",
            Why::GateNoOption => "no kill table kind fits this kill room spot",
            Why::NoTarget => "in swap::NO_TARGET (Red Bubble)",
            Why::Unplaced => "an actor with no placement in the game to copy parameters from",
            Why::NoDonor => "no placement plain enough to copy (every one has extra keys)",
            Why::NoSpot => "a target kind that no placement's rules let in",
            Why::RefGate => "a kill room in the gate catalog waits on it: only the kill-room path may change it",
            Why::RefCounter => "an enemy counter (Obj_EnemyCounter) links to it",
            Why::RefEvent => "an event actor (EventRequestActor) links to it",
            Why::RefScrub => "a Deku Scrub links to it",
            Why::RefNpc => "a person (Npc_) links to it",
            Why::RefLink => "another actor links to it",
            Why::TiedEvent => "a Dynamic key names an event",
            Why::TiedGameData => "a Dynamic key ties it to saved game data",
            Why::Prop => "a prop or manager, not a fighter (paintings, the Guay flock manager)",
            Why::Hand => "one of Dead Hand's hands: they belong to his fight",
            Why::EventKind => "an event or the logic names this kind (Big Poes, the Composer brothers, the Lost Woods Skull Kid)",
            Why::FitMedium => "the kind moves in another medium than the spot (ground, air, wall, ceiling, water, sand)",
            Why::FitWide => "the kind needs more clear radius or width than the spot has",
            Why::FitTall => "the kind needs more height than the spot's ceiling",
            Why::FitRoof => "a ceiling kind with no roof above the spot",
            Why::FitNeighbour => "a big kind with another placed enemy too close for two big bodies",
            Why::FitCap => "the kind's cap per room or map is reached (Dark Link, Flare Dancer, Dead Hand, Lizalfos; never Nabooru's Knuckle or the Poe sisters)",
            Why::FitUnmeasured => "the spot's collision could not be measured: the old class rules apply",
            Why::FitNoSize => "the kind has no size in the fit table",
            Why::Rails => "it follows a rail its own kind's AI reads (Sacred Forest Meadow Moblins, Forest Temple big Green Bubbles)",
            Why::LinkEnemy => "it links to another enemy that reads it as a partner (Lizalfos pairs, chained floor tiles)",
            Why::LinkEvent => "it links to an event actor",
            Why::LinkObject => "it links to an object other than a waypoint (a movable box)",
            Why::NameRead => "the map's logic module (and for some names an event flow) looks it up by its name for an action of its own kind",
            Why::NameFlow => "an event flow binds it by its kind and its name (a scene, a boss's end or a sage's look at the room)",
            Why::Untested => "untested: not yet seen working as a replacement",
            Why::SameKind => "the same kind as the enemy already there",
            Why::KeptKind => "this map keeps this kind only where the game put it (Lizalfos and Dodongos in Dodongo's Cavern, Wolfos in the Sacred Forest Meadow, Stalfos in the Forest and Shadow Temples, Shell Blades and Spikes in the Water Temple, Dodongos in the Ice Cavern)",
            Why::MapRule => "not allowed on this map: Fire Keese stay on their home maps, no Dodongo on a map with walls a bomb opens, no Guay in a dungeon, no ceiling kind outdoors, and only fliers where the water rises",
            Why::Percher => "kinds that perch on walls or ledges only trade places with other perchers",
            Why::Blade => "this spot needs a kind the sword alone can beat (a child area or a room with an enemy counter)",
            Why::Tunic => "no new Like Like where the logic may ask for a tunic: it can eat one",
            Why::RoomRule => "kept out of this spot: the small Leever gate kind stays out of counted and locked rooms, and Tektites stay outdoors",
            Why::Arrival => "too close to where Link arrives: only a kind of the same sort can go there, and never a big one",
            Why::NoFloor => "no floor right below the spot that this kind could stand on, or a flier that can't come down to walk here",
            Why::Tight => "in or near a room with an enemy counter or doors that lock",
            Why::GateList => "this kill room only takes kinds from its reviewed kill table, and this kind isn't one of them here",
            Why::Timed => "a timed room: never a Bari or a Lizalfos, they take too long to beat",
            Why::NoFit => "no candidate kind fits this spot",
        }
    }
}

pub fn map(map: &str) -> Option<Why> {
    if horde::SKIP_PREFIX.iter().any(|p| map.starts_with(p)) {
        Some(Why::Demo)
    } else if horde::SKIP_MAPS.contains(&map) {
        Some(Why::MapSkipped)
    } else if horde::PEACEFUL.contains(&map) {
        Some(Why::Peaceful)
    } else {
        None
    }
}

pub fn map_as(m: &str, all: bool) -> Option<Why> {
    if all && swap::SWAP_ONLY.contains(&m) { None } else { map(m) }
}

pub fn kind(g: &str) -> Why {
    if g.starts_with(swap::BOSS) {
        Why::Boss
    } else if g.starts_with(swap::MINIBOSS) {
        Why::Miniboss
    } else if g.contains("Gold") {
        Why::GoldSkulltula
    } else if g.contains("Scrub") {
        Why::Scrub
    } else {
        Why::NotSource
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet as Set;

    #[test]
    fn every_reason_has_its_own_key_and_a_text() {
        let keys: Set<&str> = ALL.iter().map(|w| w.key()).collect();
        assert_eq!(keys.len(), ALL.len());
        assert!(ALL.iter().all(|w| !w.text().is_empty()));
        assert_eq!(map("Demo_X"), Some(Why::Demo));
        assert_eq!(map("Market_Child"), Some(Why::MapSkipped));
        assert_eq!(map("KokiriForest_Child"), Some(Why::Peaceful));
        assert_eq!(map("ForestTemple"), None);
        assert_eq!(map_as("GerudoTrainingGround", false), Some(Why::MapSkipped));
        assert_eq!(map_as("GerudoTrainingGround", true), None);
        assert_eq!(map_as("KokiriForest_Child", true), None);
        assert_eq!(map_as("FinalBattleField", true), Some(Why::MapSkipped));
        assert_eq!(map_as("SageRoom", true), Some(Why::MapSkipped));
        assert!(horde::SKIP_MAPS.iter().chain(horde::PEACEFUL).filter(|m| map_as(m, true).is_some()).eq(["SageRoom", "FinalBattleField"].iter()));
        assert_eq!(kind("Enemy_DungeonBoss_Goma"), Why::Boss);
    }
}
