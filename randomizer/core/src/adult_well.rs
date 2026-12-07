//! Remove Blockages from Dungeons (crate::dungeon_blockages): an adult can walk into the
//! Bottom of the Well, and the adult well holds water
//! until the child drains it.
//!
//! The well in Kakariko Village stands at (-25, 100, 44.2). Its shaft drops to a floor at
//! y 85, and a short corridor runs east from the shaft to a tunnel mouth at x -14.2. The tunnel
//! is a crawlspace (x -14.2 to -10.3) into a small room whose far end (x about 0) holds the
//! dungeon entrance: an Area run by the Common_FieldDungeonEntranceSet AI group with the
//! FieldAndDungeonEntranceEventRequestActor Kakariko_WellSide, which sends either age to the
//! BottomOfTheWell. The well and tunnel collision is the same mesh in every age
//! (Land_Kakariko_WellParts_A_03 in the child map, Land_Kakariko_BurnedParts_A_17 in the adult
//! maps, both with the WellParts_A_03 phive shapes), so the low tunnel is baked map geometry.
//! The child crawls through it on two CrawlAnchor + FldObj_AirWall_CrawlHole pairs that only
//! the child map has (and CrawlAnchor's attention reads Sequence_IsChildhood). The adult maps
//! put a Tunnel_AdultAttention_Prefab at the mouth instead: a CheckAttentionActor and an
//! EventRequestActor (Navi_GuideSheik_UnderWell) that tell the adult he does not fit.
//!
//! With the setting, in both adult maps (KakarikoVillage_Adult and _Adult_Alternative):
//!
//! * The entrance Area moves from the far end of the crawlspace to the tunnel mouth, so the
//!   adult walks into the mouth and the banc change starts there. The anchor the banc change
//!   walks Link to (FieldDungeonEntranceGo) moves to the mouth too, where an adult can reach it.
//!   The entrance actor itself is untouched, so shuffled dungeon entrances (crate::entr::build
//!   rewrites its Dynamic keys) still send the adult wherever the well entrance leads.
//! * The arrival from the dungeon (start Kakariko_WellSide, and EntrancePos, which holds the same
//!   spot) moves from the room behind the crawlspace, where an adult could not leave, to the
//!   corridor at the well floor, facing the shaft, clear of the moved Area. The game places Link
//!   from the arrival table (crate::start_table), so the rows move there, in both adult maps; the
//!   StartPos actors in the Dynamic maps move with them so the two stay alike.
//! * The adult attention prefab at the mouth (the "too small" Navi event) never appears.
//! * The child's well water is copied in, under new hashes: the surface across the shaft
//!   (Obj_WaterPlaneCircle_A_01 at y 99.7), the water filling the corridor (Obj_WaterPlane_A_01
//!   at y 90.1) and the channel lip at the well's edge (Obj_Kakariko_WaterPlane_A_10). As in the
//!   child map they stand while HavePlayedEvent.Dm_Kakariko_0050 is unset. That flag is set by
//!   Dm_Kakariko_0050, the scene that Npc_Hylia_009_Child's PlayStormSong_fromBancLogic entry
//!   plays when the child plays the Song of Storms in the windmill. The adult windmill entry
//!   (Npc_Hylia_009_Adult, PlayStormSong_fromBancLogic_Adult) only speeds the windmill up and
//!   never plays that scene, so only the child drains the well, in both ages.
//! * The adult's drained-well water (the shallow pool at the floor, Obj_WaterPlane_A_01 in the
//!   static map, and the lowered channel lip Obj_Kakariko_WaterPlane_A_12, the child's
//!   post-storm A_10 twin) now waits for the same flag, as the child map's drained water does.
//!
//! * The game takes static water from the map's baked collision tiles, not from the water
//!   actors (crate::static_compound), so a copied surface alone shows but cannot be swum. The
//!   child tile under the well (KakarikoVillage_Child_X3_Z4) holds a water box for the corridor
//!   water and a water cylinder for the shaft, each naming its actor. The same records go into
//!   each adult map's tile there, naming the copies, with an actor entry for each copy, so the
//!   copies' presence turns the water on and off as the child's does.
//!
//! The village channel's waterfalls west of the well are left alone: the adult channel is dry.

use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::murmur::murmur3_32;
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::static_compound::{self as sc, Tile};

pub const CHILD_STATIC: &str = "Banc/KakarikoVillage/KakarikoVillage_Child_Static.bcett.byml.zs";
/// The child map's collision tile under the well, which holds the well water's records.
pub const CHILD_TILE: &str = "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_Child_X3_Z4.Nin_Ounce_NVN2.bphsc.zs";
pub const DRAINED: &str = "HavePlayedEvent.Dm_Kakariko_0050";
pub const ENTRANCE_LOGIC: &str = "Common_FieldDungeonEntranceSet";

/// The child's undrained well water (Child_Static): present while the well is not drained.
pub const WATER: [(u64, &str); 3] = [
    (12433620015886161611, "Obj_WaterPlaneCircle_A_01"),
    (8609798591235250311, "Obj_WaterPlane_A_01"),
    (18186472429570104829, "Obj_Kakariko_WaterPlane_A_10"),
];

/// The entrance Area's new centre: the tunnel mouth (the child's first crawl hole is at x -14.2).
pub const MOUTH_AREA: [f32; 3] = [-15.3, 84.19414, 44.86075];
/// Where the banc change walks Link: just short of the mouth, where an adult can stand.
pub const MOUTH_GO: [f32; 3] = [-14.9, 85.19414, 44.86075];
/// The arrival from the dungeon: the corridor floor between the shaft and the mouth.
pub const ARRIVE: [f32; 3] = [-20.5, 85.19414, 44.5];

/// One adult Kakariko map pair and the actors this module edits in it.
pub struct Map {
    pub name: &'static str,
    pub stat: &'static str,
    pub dynm: &'static str,
    /// FieldAndDungeonEntranceEventRequestActor Kakariko_WellSide (Static), left as it is.
    pub entrance: u64,
    /// The Area of its Common_FieldDungeonEntranceSet AI group (Static).
    pub area: u64,
    /// DestinationAnchor FieldDungeonEntranceGo (Static).
    pub go: u64,
    /// Tunnel_AdultAttention_Prefab: CheckAttentionActor and EventRequestActor (Static).
    pub attention: [(u64, &'static str); 2],
    /// The drained well's shallow pool, Obj_WaterPlane_A_01 (Static).
    pub pool: u64,
    /// The drained channel lip, Obj_Kakariko_WaterPlane_A_12 (Dynamic).
    pub lip: u64,
    /// StartPos Kakariko_WellSide and EntrancePos behind the crawlspace (Dynamic).
    pub starts: [(u64, &'static str); 2],
    /// The map's collision tile under the well.
    pub tile: &'static str,
}

pub const MAPS: [Map; 2] = [
    Map {
        name: "KakarikoVillage_Adult",
        stat: "Banc/KakarikoVillage/KakarikoVillage_Adult_Static.bcett.byml.zs",
        dynm: "Banc/KakarikoVillage/KakarikoVillage_Adult_Dynamic.bcett.byml.zs",
        entrance: 7724348420662166424,
        area: 14875603551874617211,
        go: 9109176593027020394,
        attention: [(15147911000126096535, "CheckAttentionActor"), (15594010740033187951, "EventRequestActor")],
        pool: 7470246732910086978,
        lip: 10877579379291103110,
        starts: [(7312712293357386530, "Kakariko_WellSide"), (11626817094151681215, "EntrancePos")],
        tile: "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_Adult_X3_Z4.Nin_Ounce_NVN2.bphsc.zs",
    },
    Map {
        name: "KakarikoVillage_Adult_Alternative",
        stat: "Banc/KakarikoVillage/KakarikoVillage_Adult_Alternative_Static.bcett.byml.zs",
        dynm: "Banc/KakarikoVillage/KakarikoVillage_Adult_Alternative_Dynamic.bcett.byml.zs",
        entrance: 6398355764627578761,
        area: 13611970591691502616,
        go: 3184781314088524781,
        attention: [(11975701282154747922, "CheckAttentionActor"), (16771934447400447146, "EventRequestActor")],
        pool: 8309063585862374208,
        lip: 15744118345011371526,
        starts: [(3932003438291556135, "Kakariko_WellSide"), (17578215438810604121, "EntrancePos")],
        tile: "Phive/StaticCompoundBody/KakarikoVillage/KakarikoVillage_Adult_Alternative_X3_Z4.Nin_Ounce_NVN2.bphsc.zs",
    },
];

pub const NOTE: &str = "Remove Blockages from Dungeons: an adult walks into the Bottom of the Well. In the adult Kakariko maps the well entrance's trigger moves from behind the child's crawlspace to the tunnel mouth at the bottom of the well, the arrival from the dungeon moves out to the well floor, and Navi's \"too small\" stop at the tunnel is gone. The adult well also fills with the child's well water until the child drains it with the Song of Storms in the windmill (HavePlayedEvent.Dm_Kakariko_0050); the adult cannot drain it. With shuffled dungeon entrances the mouth leads wherever the well entrance leads.";

fn floats(v: [f32; 3]) -> Node {
    Node::Arr(v.iter().map(|x| Node::F32(*x)).collect())
}

fn flag(name: &str, negated: bool) -> Node {
    Node::Map(vec![
        ("FlagName".to_string(), Node::Str(name.to_string())),
        ("IsCheckLazy".to_string(), Node::Bool(false)),
        ("IsNegation".to_string(), Node::Bool(negated)),
    ])
}

fn hash_of(a: &Node) -> Option<u64> {
    match a.get("Hash") {
        Some(Node::U64(h)) => Some(*h),
        _ => None,
    }
}

fn actors_mut(y: &mut Byml) -> Res<&mut Vec<Node>> {
    y.root.get_mut("Actors").and_then(|n| n.as_arr_mut()).ok_or(Error::Format("adult well: the Kakariko map has no actors"))
}

fn find<'a>(actors: &'a mut [Node], h: u64, gyaml: &str) -> Res<&'a mut Node> {
    let a: &mut Node = actors.iter_mut().find(|a| hash_of(a) == Some(h)).ok_or(Error::Format("adult well: the Kakariko map lacks an actor at the well"))?;
    if a.get("Gyaml").and_then(|g| g.as_str()) != Some(gyaml) {
        return Err(Error::Format("adult well: an actor at the well is not the expected one"));
    }
    Ok(a)
}

fn named<'a>(actors: &'a mut [Node], h: u64, gyaml: &str, name: &str) -> Res<&'a mut Node> {
    let a: &mut Node = find(actors, h, gyaml)?;
    if a.get("Name").and_then(|n| n.as_str()) != Some(name) {
        return Err(Error::Format("adult well: an actor at the well has another name"));
    }
    Ok(a)
}

fn gate(a: &mut Node, p: Node) -> Res<()> {
    if a.get("Presence").is_some() {
        return Err(Error::Format("adult well: an actor at the well already has a presence"));
    }
    a.set("Presence", p);
    Ok(())
}

/// The AI group that runs the entrance must name both the entrance and its Area.
fn check_group(y: &Byml, m: &Map) -> Res<()> {
    let groups: &[Node] = y.root.get("AiGroups").and_then(|n| n.as_arr()).ok_or(Error::Format("adult well: the Kakariko map has no AI groups"))?;
    let ok: bool = groups.iter().any(|g| {
        let logic: bool = g.get("Logic").and_then(|l| l.as_str()).is_some_and(|l| l.contains(ENTRANCE_LOGIC));
        let refs: Vec<u64> = g
            .get("References")
            .and_then(|r| r.as_arr())
            .map(|r| r.iter().filter_map(|x| match x.get("Reference") { Some(Node::U64(h)) => Some(*h), _ => None }).collect())
            .unwrap_or_default();
        logic && refs.contains(&m.entrance) && refs.contains(&m.area)
    });
    if !ok {
        return Err(Error::Format("adult well: the well entrance's AI group does not name its Area"));
    }
    Ok(())
}

pub fn patch_static(y: &mut Byml, m: &Map) -> Res<()> {
    check_group(y, m)?;
    let actors: &mut Vec<Node> = actors_mut(y)?;
    find(actors, m.entrance, crate::entrances::ENTRANCE)?;
    let area: &mut Node = find(actors, m.area, "Area")?;
    if area.get("Presence").is_some() {
        return Err(Error::Format("adult well: the well entrance Area has a presence"));
    }
    area.set("Translate", floats(MOUTH_AREA));
    named(actors, m.go, "DestinationAnchor", "FieldDungeonEntranceGo")?.set("Translate", floats(MOUTH_GO));
    for (h, g) in m.attention {
        gate(find(actors, h, g)?, flag(crate::always::NAME, true))?;
    }
    gate(find(actors, m.pool, "Obj_WaterPlane_A_01")?, flag(DRAINED, false))
}

/// The child's undrained well water as the vanilla child map places it.
pub fn child_water(child_raw: &[u8]) -> Res<Vec<Node>> {
    let y: Byml = Byml::parse(child_raw)?;
    let actors: &[Node] = y.root.get("Actors").and_then(|n| n.as_arr()).ok_or(Error::Format("adult well: the child Kakariko map has no actors"))?;
    let mut out: Vec<Node> = Vec::new();
    for (h, g) in WATER {
        let a: &Node = actors.iter().find(|a| hash_of(a) == Some(h)).ok_or(Error::Format("adult well: the child Kakariko map lacks the well water"))?;
        if a.get("Gyaml").and_then(|n| n.as_str()) != Some(g) {
            return Err(Error::Format("adult well: the child's well water is not the expected actor"));
        }
        if a.get("Presence") != Some(&flag(DRAINED, true)) {
            return Err(Error::Format("adult well: the child's well water does not wait for the drain"));
        }
        out.push(a.clone());
    }
    Ok(out)
}

fn used(raws: &[&[u8]], h: u64) -> bool {
    let b: [u8; 8] = h.to_le_bytes();
    raws.iter().any(|r| r.windows(8).any(|w| w == b))
}

/// A hash for a copied actor that no Kakariko map holds yet.
pub fn fresh(raws: &[&[u8]], seed: &str) -> u64 {
    let b: &[u8] = seed.as_bytes();
    let mut h: u64 = (u64::from(murmur3_32(b, 1)) << 32) | u64::from(murmur3_32(b, 2));
    while h == 0 || used(raws, h) {
        h = h.wrapping_add(1);
    }
    h
}

/// The child's actor under a new hash, keeping what it is, where it stands and its presence.
pub fn copy(child: &Node, h: u64) -> Node {
    let mut a: Node = Node::Map(Vec::new());
    for k in ["Gyaml", "Presence", "Rotate", "Scale", "Translate"] {
        if let Some(v) = child.get(k) {
            a.set(k, v.clone());
        }
    }
    a.set("Hash", Node::U64(h));
    a.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(h))]))]));
    a.set("SRTHash", Node::U32(murmur3_32(&h.to_le_bytes(), 0)));
    a
}

/// A copied water actor: the child's hash, the copy's hash and the copy's SRTHash.
pub type Made = (u64, u64, u32);

/// `others` are the raws of the other Kakariko maps, so no copy reuses a hash they hold.
/// `water` holds the child's actors in WATER's order.
pub fn patch_dynamic(y: &mut Byml, m: &Map, water: &[Node], raw: &[u8], others: &[&[u8]]) -> Res<Vec<Made>> {
    let mut raws: Vec<&[u8]> = vec![raw];
    raws.extend_from_slice(others);
    let actors: &mut Vec<Node> = actors_mut(y)?;
    for (h, name) in m.starts {
        named(actors, h, "StartPos", name)?.set("Translate", floats(ARRIVE));
    }
    gate(find(actors, m.lip, "Obj_Kakariko_WaterPlane_A_12")?, flag(DRAINED, false))?;
    if water.len() != WATER.len() {
        return Err(Error::Format("adult well: the child's well water is not all there"));
    }
    let mut made: Vec<Made> = Vec::new();
    for (i, w) in water.iter().enumerate() {
        let mut h: u64 = fresh(&raws, &format!("ootrr adult well {} {i}", m.name));
        while made.iter().any(|x| x.1 == h) || actors.iter().any(|a| hash_of(a) == Some(h)) {
            h = h.wrapping_add(1);
        }
        let a: Node = copy(w, h);
        let srt: u32 = match a.get("SRTHash") {
            Some(Node::U32(x)) => *x,
            _ => return Err(Error::Format("adult well: a copied water actor has no SRTHash")),
        };
        made.push((WATER[i].0, h, srt));
        actors.push(a);
    }
    Ok(made)
}

fn write(y: &Byml) -> Res<Vec<u8>> {
    let out: Vec<u8> = y.write()?;
    if Byml::parse(&out)?.root != y.root {
        return Err(Error::Format("adult well: the patched map does not read back"));
    }
    Ok(out)
}

pub fn static_bytes(raw: &[u8], m: &Map) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch_static(&mut y, m)?;
    write(&y)
}

pub fn dynamic_bytes(raw: &[u8], m: &Map, water: &[Node], others: &[&[u8]]) -> Res<Vec<u8>> {
    Ok(dynamic_edit(raw, m, water, others)?.0)
}

pub fn dynamic_edit(raw: &[u8], m: &Map, water: &[Node], others: &[&[u8]]) -> Res<(Vec<u8>, Vec<Made>)> {
    let mut y: Byml = Byml::parse(raw)?;
    let made: Vec<Made> = patch_dynamic(&mut y, m, water, raw, others)?;
    Ok((write(&y)?, made))
}

/// The adult tile under the well gets an actor entry for each water copy and the child's water
/// records under the copies' hashes. The tile must be the well's: it holds the drained pool's box.
pub fn tile_bytes(raw: &[u8], m: &Map, child: &Tile, made: &[Made]) -> Res<Vec<u8>> {
    let mut t: Tile = Tile::parse(raw)?;
    if t.find(m.pool).is_none() || t.water(sc::WATER_BOXES, m.pool)?.is_empty() {
        return Err(Error::Format("adult well: the Kakariko collision tile does not hold the well"));
    }
    let mut records: usize = 0;
    for (from, h, srt) in made {
        t.add_actor(*h, *srt)?;
        for sec in [sc::WATER_BOXES, sc::WATER_CYLINDERS] {
            for r in child.water(sec, *from)? {
                t.add_water(sec, &sc::water_for(&r, *h))?;
                records += 1;
            }
        }
    }
    if records < 2 {
        return Err(Error::Format("adult well: the child's collision tile lacks the well water"));
    }
    let out: Vec<u8> = t.write();
    if Tile::parse(&out)?.secs != t.secs {
        return Err(Error::Format("adult well: the edited collision tile does not read back"));
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P) -> Res<()> {
    let child: Vec<u8> = rf.read_zs(CHILD_STATIC)?;
    let water: Vec<Node> = child_water(&child)?;
    let mut others: Vec<Vec<u8>> = vec![child];
    for m in &MAPS {
        others.push(rf.read_zs(m.stat)?);
        others.push(rf.read_zs(m.dynm)?);
    }
    let refs: Vec<&[u8]> = others.iter().map(|v| v.as_slice()).collect();
    let tile: Tile = Tile::parse(&rf.read_zs(CHILD_TILE)?)?;
    for m in &MAPS {
        crate::staging::edit_staged(rf, more, work, m.stat, true, |r| static_bytes(r, m))?;
        let mut made: Vec<Made> = Vec::new();
        crate::staging::edit_staged(rf, more, work, m.dynm, true, |r| {
            let (b, c) = dynamic_edit(r, m, &water, &refs)?;
            made = c;
            Ok(b)
        })?;
        crate::staging::edit_staged(rf, more, work, m.tile, true, |r| tile_bytes(r, m, &tile, &made))?;
    }
    crate::start_table::stage(rf, more, work, &arrivals())
}

/// The arrival rows this module moves: both start names of both adult maps.
pub fn arrivals() -> Vec<crate::start_table::Row<'static>> {
    MAPS.iter().flat_map(|m| m.starts.iter().map(move |(_, n)| (m.name, *n, ARRIVE))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn actors(b: &[u8]) -> Vec<Node> {
        Byml::parse(b).unwrap().root.get("Actors").and_then(|n| n.as_arr()).unwrap().to_vec()
    }

    fn hash(a: &Node) -> u64 {
        hash_of(a).unwrap_or(0)
    }

    fn gyaml(a: &Node) -> &str {
        a.get("Gyaml").and_then(|g| g.as_str()).unwrap_or("")
    }

    fn xyz(a: &Node) -> [f32; 3] {
        let t: &[Node] = a.get("Translate").and_then(|n| n.as_arr()).unwrap();
        let f = |n: &Node| match n {
            Node::F32(x) => *x,
            _ => panic!("translate"),
        };
        [f(&t[0]), f(&t[1]), f(&t[2])]
    }

    fn scale(a: &Node) -> [f32; 3] {
        let t: &[Node] = a.get("Scale").and_then(|n| n.as_arr()).unwrap();
        let f = |n: &Node| match n {
            Node::F32(x) => *x,
            _ => panic!("scale"),
        };
        [f(&t[0]), f(&t[1]), f(&t[2])]
    }

    fn by(acts: &[Node], h: u64) -> Node {
        acts.iter().find(|a| hash(a) == h).unwrap().clone()
    }

    fn without(a: &Node, keys: &[&str]) -> Node {
        let mut n: Node = a.clone();
        let Node::Map(m) = &mut n else { panic!() };
        m.retain(|e| !keys.contains(&e.0.as_str()));
        n
    }

    fn others(rf: &mut Romfs) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = vec![rf.read_zs(CHILD_STATIC).unwrap()];
        for m in &MAPS {
            v.push(rf.read_zs(m.stat).unwrap());
            v.push(rf.read_zs(m.dynm).unwrap());
        }
        v
    }

    #[test]
    fn the_static_maps_move_the_entrance_area_and_gate_the_rest() {
        let Some(mut rf) = rom() else { return };
        for m in &MAPS {
            let raw: Vec<u8> = rf.read_zs(m.stat).unwrap();
            let out: Vec<u8> = static_bytes(&raw, m).unwrap();
            assert!(static_bytes(&out, m).is_err(), "{}: a second patch is refused", m.name);
            let before: Vec<Node> = actors(&raw);
            let after: Vec<Node> = actors(&out);
            assert_eq!(before.len(), after.len());
            let mut changed: Vec<u64> = Vec::new();
            for (x, y) in before.iter().zip(after.iter()) {
                if x == y {
                    continue;
                }
                let h: u64 = hash(y);
                changed.push(h);
                if h == m.area || h == m.go {
                    assert_eq!(without(x, &["Translate"]), without(y, &["Translate"]), "{}: only the place moves", m.name);
                } else {
                    let p: &Node = y.get("Presence").unwrap();
                    let want: Node = if h == m.pool { flag(DRAINED, false) } else { flag(crate::always::NAME, true) };
                    assert_eq!(p, &want, "{}", m.name);
                    assert_eq!(&without(y, &["Presence"]), x, "{}: only the presence is added", m.name);
                }
            }
            changed.sort();
            let mut want: Vec<u64> = vec![m.area, m.go, m.pool, m.attention[0].0, m.attention[1].0];
            want.sort();
            assert_eq!(changed, want, "{}", m.name);
            assert_eq!(xyz(&by(&after, m.area)), MOUTH_AREA);
            assert_eq!(xyz(&by(&after, m.go)), MOUTH_GO);
            // The rest of the map (AI groups, rails) is untouched.
            let (mut a, mut b) = (Byml::parse(&raw).unwrap(), Byml::parse(&out).unwrap());
            a.root.set("Actors", Node::Arr(Vec::new()));
            b.root.set("Actors", Node::Arr(Vec::new()));
            assert_eq!(a.root, b.root);
        }
    }

    /// The child map's tunnel: the mouth Area covers where the crawl starts, the arrival and the
    /// anchor stay in front of the tunnel, and the arrival is clear of the Area (unit box
    /// scaled, as the well's cylinder Area of scale 7 fits the well's radius 3.5).
    #[test]
    fn the_new_places_sit_at_the_tunnel_mouth() {
        let Some(mut rf) = rom() else { return };
        let child: Vec<Node> = actors(&rf.read_zs(CHILD_STATIC).unwrap());
        let dynm: Vec<Node> = actors(&rf.read_zs("Banc/KakarikoVillage/KakarikoVillage_Child_Dynamic.bcett.byml.zs").unwrap());
        let mut crawl: Vec<f32> = dynm.iter().filter(|a| gyaml(a) == "CrawlAnchor").map(|a| xyz(a)[0]).filter(|x| (-16.0..-9.0).contains(x)).collect();
        crawl.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(crawl.len(), 2);
        let mouth: f32 = crawl[0];
        assert!((mouth + 14.57).abs() < 0.05);
        for m in &MAPS {
            let s: Vec<Node> = actors(&rf.read_zs(m.stat).unwrap());
            let area: Node = by(&s, m.area);
            let half: f32 = scale(&area)[2] / 2.0;
            assert_eq!(scale(&area)[0], scale(&area)[2], "{}: square in x and z, so the yaw does not matter", m.name);
            let (lo, hi) = (MOUTH_AREA[0] - half, MOUTH_AREA[0] + half);
            assert!(lo < mouth - 0.5 && mouth < hi, "{}: the crawl spot is inside the Area", m.name);
            assert!(lo < MOUTH_GO[0] && MOUTH_GO[0] < mouth, "{}: the walk target is inside, short of the tunnel", m.name);
            assert!(ARRIVE[0] < lo - 2.0, "{}: the arrival is clear of the Area", m.name);
            // The adult's own marks at the mouth (Navi's look target) are inside the Area.
            let look: Node = by(&s, m.attention[0].0);
            assert!(lo < xyz(&look)[0] && xyz(&look)[0] < hi);
            // The old Area was at the far end of the crawlspace, past the second crawl hole.
            assert!(xyz(&area)[0] > crawl[1]);
        }
        // The arrival stands in the corridor the child's well water fills (the corridor Area).
        let corridor: Node = by(&child, 15333304934512069952);
        let (c, k) = (xyz(&corridor), scale(&corridor));
        assert!((c[0] - k[0] / 2.0..c[0] + k[0] / 2.0).contains(&ARRIVE[0]));
        assert!((c[2] - k[2] / 2.0..c[2] + k[2] / 2.0).contains(&ARRIVE[2]));
    }

    #[test]
    fn the_dynamic_maps_get_the_childs_water_and_move_the_arrival() {
        let Some(mut rf) = rom() else { return };
        let o: Vec<Vec<u8>> = others(&mut rf);
        let refs: Vec<&[u8]> = o.iter().map(|v| v.as_slice()).collect();
        let water: Vec<Node> = child_water(&o[0]).unwrap();
        let mut all_new: Vec<u64> = Vec::new();
        for m in &MAPS {
            let raw: Vec<u8> = rf.read_zs(m.dynm).unwrap();
            let out: Vec<u8> = dynamic_bytes(&raw, m, &water, &refs).unwrap();
            assert!(dynamic_bytes(&out, m, &water, &refs).is_err(), "{}: a second patch is refused", m.name);
            let before: Vec<Node> = actors(&raw);
            let after: Vec<Node> = actors(&out);
            assert_eq!(before.len() + WATER.len(), after.len());
            let mut changed: Vec<u64> = Vec::new();
            for (x, y) in before.iter().zip(after.iter()) {
                if x == y {
                    continue;
                }
                let h: u64 = hash(y);
                changed.push(h);
                if h == m.lip {
                    assert_eq!(y.get("Presence"), Some(&flag(DRAINED, false)));
                    assert_eq!(&without(y, &["Presence"]), x);
                } else {
                    assert_eq!(xyz(y), ARRIVE);
                    assert_eq!(without(x, &["Translate"]), without(y, &["Translate"]));
                }
            }
            changed.sort();
            let mut want: Vec<u64> = vec![m.lip, m.starts[0].0, m.starts[1].0];
            want.sort();
            assert_eq!(changed, want, "{}", m.name);
            for (w, a) in water.iter().zip(after[before.len()..].iter()) {
                let h: u64 = hash(a);
                assert!(!refs.iter().any(|r| r.windows(8).any(|x| x == h.to_le_bytes())), "{}: the copy's hash is new", m.name);
                assert!(!all_new.contains(&h));
                all_new.push(h);
                assert_eq!(a.get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), Some(&Node::U64(h)));
                assert_eq!(a.get("Presence"), Some(&flag(DRAINED, true)), "{}: the water waits for the drain", m.name);
                assert_eq!(without(a, &["Hash", "Phive", "SRTHash"]), without(w, &["Hash", "Phive", "SRTHash", "Links"]));
            }
            // Every StartPos named Kakariko_WellSide in the map moved.
            for a in after.iter().filter(|a| gyaml(a) == "StartPos" && a.get("Name").and_then(|n| n.as_str()) == Some("Kakariko_WellSide")) {
                assert_eq!(xyz(a), ARRIVE);
            }
        }
    }

    /// Each adult tile under the well gets the child's water records, naming the copies, and an
    /// actor entry per copy; the records stand where the copied actors stand, and the rest of
    /// the tile is untouched.
    #[test]
    fn the_adult_tiles_get_the_wells_swimmable_water() {
        use crate::static_compound as sc;
        let Some(mut rf) = rom() else { return };
        let o: Vec<Vec<u8>> = others(&mut rf);
        let refs: Vec<&[u8]> = o.iter().map(|v| v.as_slice()).collect();
        let water: Vec<Node> = child_water(&o[0]).unwrap();
        let child: Tile = Tile::parse(&rf.read_zs(CHILD_TILE).unwrap()).unwrap();
        let f3 = |b: &[u8], at: usize| -> [f32; 3] { [0, 4, 8].map(|k| f32::from_le_bytes([b[at + k], b[at + k + 1], b[at + k + 2], b[at + k + 3]])) };
        // The child's records: the corridor box and the shaft cylinder; the channel lip has none.
        assert_eq!(child.water(sc::WATER_CYLINDERS, WATER[0].0).unwrap().len(), 1);
        assert_eq!(child.water(sc::WATER_BOXES, WATER[1].0).unwrap().len(), 1);
        assert!(child.water(sc::WATER_BOXES, WATER[2].0).unwrap().is_empty() && child.water(sc::WATER_CYLINDERS, WATER[2].0).unwrap().is_empty());
        for m in &MAPS {
            let (dyn_out, made) = dynamic_edit(&rf.read_zs(m.dynm).unwrap(), m, &water, &refs).unwrap();
            let copies: Vec<Node> = actors(&dyn_out);
            let raw: Vec<u8> = rf.read_zs(m.tile).unwrap();
            let before: Tile = Tile::parse(&raw).unwrap();
            let out: Vec<u8> = tile_bytes(&raw, m, &child, &made).unwrap();
            assert!(tile_bytes(&out, m, &child, &made).is_err(), "{}: a second patch is refused", m.name);
            let t: Tile = Tile::parse(&out).unwrap();
            let n: usize = before.actors().len();
            assert_eq!(t.actors().len(), n + WATER.len());
            for (i, (from, h, srt)) in made.iter().enumerate() {
                assert_eq!(t.find(*h), Some(n + i), "{}", m.name);
                let e: &[u8] = &t.secs[sc::ACTORS][sc::ACTOR * (n + i)..sc::ACTOR * (n + i + 1)];
                assert_eq!(e[..8], [0xff; 8]);
                assert_eq!(u32::from_le_bytes([e[16], e[17], e[18], e[19]]), *srt);
                let at: [f32; 3] = xyz(&by(&copies, *h));
                for sec in [sc::WATER_BOXES, sc::WATER_CYLINDERS] {
                    let mine: Vec<Vec<u8>> = t.water(sec, *h).unwrap();
                    let theirs: Vec<Vec<u8>> = child.water(sec, *from).unwrap();
                    assert_eq!(mine.len(), theirs.len());
                    for (x, y) in mine.iter().zip(theirs.iter()) {
                        assert_eq!(x[4..sc::WATER_ACTOR], y[4..sc::WATER_ACTOR], "{}: the child's water as it is", m.name);
                        assert_eq!(x[sc::WATER_GROUP_ID..sc::WATER_GROUP_ID + 4], [0; 4], "{}: the water is in no placement group", m.name);
                        assert_eq!(x[sc::WATER_GROUP..sc::WATER_GROUP + 8], [0; 8]);
                        assert_eq!(x[sc::WATER_GROUP + 8..], y[sc::WATER_GROUP + 8..]);
                        let p: [f32; 3] = f3(x, 0x24);
                        assert!((0..3).all(|k| (p[k] - at[k]).abs() < 0.05), "{}: the water stands at its actor {p:?} {at:?}", m.name);
                    }
                }
            }
            for (i, (x, y)) in before.secs.iter().zip(t.secs.iter()).enumerate() {
                if ![0, sc::ACTORS, sc::SLOTS, sc::INDEX, sc::WATER_BOXES, sc::WATER_CYLINDERS].contains(&i) {
                    assert!(x == y, "{}: section {i} is untouched", m.name);
                }
            }
            let was: [usize; 3] = before.counts().unwrap();
            let now: [usize; 3] = t.counts().unwrap();
            assert_eq!(now, [was[0] + WATER.len(), was[1] + 1, was[2] + 1], "{}", m.name);
            assert_eq!(now[1], t.secs[sc::WATER_BOXES].len() / sc::WATER_BOX);
            assert_eq!(now[2], t.secs[sc::WATER_CYLINDERS].len() / sc::WATER_CYLINDER);
            assert_eq!(before.secs[0].len(), t.secs[0].len());
            assert_eq!(before.secs[0].iter().zip(t.secs[0].iter()).filter(|(x, y)| x != y).count(), 5, "{}: section 0 changes in its counts only", m.name);
            for (sec, size) in [(sc::WATER_BOXES, sc::WATER_BOX), (sc::WATER_CYLINDERS, sc::WATER_CYLINDER)] {
                assert!(t.secs[sec].chunks_exact(size).all(|r| r[sc::WATER_GROUP_ID..sc::WATER_GROUP_ID + 4] == [0; 4]), "{}: no water waits for a placement group", m.name);
            }
            for a in before.actors() {
                assert_eq!(t.find(a), before.find(a));
            }
        }
    }

    /// The adult maps had no well water of their own, only the drained pool and channel lip
    /// this module gates; the child's water and its drained twins read the same flag.
    #[test]
    fn the_adult_water_mirrors_the_child_map() {
        let Some(mut rf) = rom() else { return };
        let child: Vec<Node> = actors(&rf.read_zs(CHILD_STATIC).unwrap());
        let drained: Vec<&Node> = child.iter().filter(|a| a.get("Presence") == Some(&flag(DRAINED, false))).collect();
        assert_eq!(drained.len(), 1);
        assert_eq!(gyaml(drained[0]), "Obj_WaterPlane_A_01");
        let in_well = |a: &Node| {
            let p: [f32; 3] = xyz(a);
            (-31.0..-14.0).contains(&p[0]) && (38.0..51.0).contains(&p[2])
        };
        let mut full: Vec<u64> = child.iter().filter(|a| a.get("Presence") == Some(&flag(DRAINED, true)) && in_well(a)).map(hash).collect();
        full.sort();
        let mut want: Vec<u64> = WATER.iter().map(|w| w.0).collect();
        want.sort();
        assert_eq!(full, want);
        for m in &MAPS {
            let mut waters: Vec<u64> = Vec::new();
            for f in [m.stat, m.dynm] {
                for a in actors(&rf.read_zs(f).unwrap()) {
                    if gyaml(&a).contains("WaterPlane") && in_well(&a) {
                        assert!(a.get("Presence").is_none(), "{}", m.name);
                        waters.push(hash(&a));
                    }
                }
            }
            waters.sort();
            let mut want: Vec<u64> = vec![m.pool, m.lip];
            want.sort();
            assert_eq!(waters, want, "{}", m.name);
        }
    }

    /// Both adult maps carry the same entrance, sending an adult to the well, and its AI group
    /// names the Area moved here; shuffled entrances only rewrite the entrance's Dynamic keys,
    /// which this module leaves alone.
    #[test]
    fn the_entrance_stays_and_shuffled_destinations_survive() {
        let Some(mut rf) = rom() else { return };
        for m in &MAPS {
            let raw: Vec<u8> = rf.read_zs(m.stat).unwrap();
            let mut y: Byml = Byml::parse(&raw).unwrap();
            check_group(&y, m).unwrap();
            let acts: &mut Vec<Node> = actors_mut(&mut y).unwrap();
            let e: &mut Node = named(acts, m.entrance, crate::entrances::ENTRANCE, "Kakariko_WellSide").unwrap();
            assert!(e.get("Presence").is_none());
            let d: &mut Node = e.get_mut("Dynamic").unwrap();
            assert_eq!(d.get("NextBancParamNameAdult").and_then(|n| n.as_str()), Some("BottomOfTheWell"));
            d.set("NextBancParamNameAdult", Node::Str("ShadowTemple".to_string()));
            let shuffled: Node = e.clone();
            patch_static(&mut y, m).unwrap();
            let after: Vec<Node> = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap().to_vec();
            assert_eq!(by(&after, m.entrance), shuffled);
        }
    }

    /// The game reads arrivals from the table: in the dump its rows hold the same spot as the
    /// map's StartPos actors, the edit moves exactly them (base and AoC1 tables), and the child
    /// map's arrival stays behind the crawlspace.
    #[test]
    fn the_arrival_table_rows_move_to_the_corridor() {
        let Some(mut rf) = rom() else { return };
        for (n, file) in crate::entr::blue_warp::STARTS.into_iter().enumerate() {
            if n > 0 && !rf.has(file).unwrap() {
                continue;
            }
            let raw: Vec<u8> = rf.read_zs(file).unwrap();
            let before: Byml = Byml::parse(&raw).unwrap();
            for m in &MAPS {
                let dynm: Vec<Node> = actors(&rf.read_zs(m.dynm).unwrap());
                for (h, name) in m.starts {
                    assert_eq!(crate::start_table::trans(&before, m.name, name), Some(xyz(&by(&dynm, h))), "{file} {} {name}", m.name);
                }
            }
            let after: Byml = Byml::parse(&crate::start_table::move_rows(&raw, &arrivals()).unwrap()).unwrap();
            let mut moved: usize = 0;
            let Node::Map(maps) = &before.root else { panic!("the table is a map") };
            for (map, rows) in maps {
                let Node::Map(rows) = rows else { continue };
                for (name, row) in rows {
                    let new: &Node = after.root.get(map).unwrap().get(name).unwrap();
                    if new != row {
                        moved += 1;
                        assert!(arrivals().iter().any(|(a, b, _)| a == map && b == name), "{file}: {map} {name} moved");
                        assert_eq!(crate::start_table::trans(&after, map, name), Some(ARRIVE));
                        assert_eq!(new.get("Rot"), row.get("Rot"));
                    }
                }
            }
            assert_eq!(moved, arrivals().len(), "{file}");
            assert_eq!(crate::start_table::trans(&after, "KakarikoVillage_Child", "Kakariko_WellSide"), crate::start_table::trans(&before, "KakarikoVillage_Child", "Kakariko_WellSide"));
        }
    }

    #[test]
    fn only_the_blockages_setting_lists_the_note_and_the_stage_is_wired() {
        use crate::settings::{Settings, Value};
        assert!(crate::slice::stages::STAGES.iter().any(|(n, _)| *n == "adult bottom of the well"));
        let plain = crate::slice::support::plan(&Settings::default()).unwrap();
        assert!(!plain.blockages && !plain.notes.iter().any(|n| n == NOTE));
        let mut s: Settings = Settings::default();
        s.set(crate::slice::no_logic::SETTING, Value::s(crate::slice::no_logic::ON)).unwrap();
        let bare = crate::slice::support::plan(&s).unwrap();
        assert!(bare.no_logic && !bare.notes.iter().any(|n| n == NOTE), "No Logic alone leaves it shut");
        let mut s: Settings = Settings::default();
        s.set(crate::dungeon_blockages::SETTING, Value::Bool(true)).unwrap();
        let on = crate::slice::support::plan(&s).unwrap();
        assert!(on.blockages && on.notes.iter().any(|n| n == NOTE));
    }
}
