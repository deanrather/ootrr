use crate::difficulty::elink::{self, Link, Param};
use crate::difficulty::fx::RUNTIME_NAME;
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::staging::Out;

const ALPHA: u32 = 23;
const SONG: &str = "Npc_SkullKid_Wait_Playing_00";
const SINGERS: [&str; 2] = ["Enemy_SkullKid", "Npc_SkullKid_Child"];
const FADE: [(f32, f32); 2] = [(6.0, 0.15), (12.0, 0.0)];
const CURVE: u32 = 2;
const NOTE_USER: &str = "HrlField_Note_00";
const NOTE: &str = "Obj_HrlField_Note_00";

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness glows: {m}"))
}

pub fn sources() -> Vec<String> {
    vec![elink::FILE.to_string()]
}

fn glow_calls(l: &Link, u: usize, effect: &str) -> Vec<(usize, Param)> {
    l.users[u]
        .calls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.asset() != elink::CONTAINER)
        .filter_map(|(i, c)| l.param_at(c.param_pos()).map(|p| (i, p.clone())))
        .filter(|(_, p)| p.get(RUNTIME_NAME).and_then(|v| l.text(v)) == Some(effect))
        .collect()
}

fn find_glows(l: &Link, user: &str, effect: &str) -> Res<Vec<(usize, usize, Param)>> {
    let u: usize = l.user(user).ok_or_else(|| bad(&format!("the effect user {user} is missing")))?;
    let calls: Vec<(usize, Param)> = glow_calls(l, u, effect);
    if calls.is_empty() {
        return Err(bad(&format!("{user} does not use {effect}")));
    }
    Ok(calls.into_iter().map(|(c, p)| (u, c, p)).collect())
}

fn set_alpha(l: &mut Link, glows: Vec<(usize, usize, Param)>, alpha: u32) -> Res<()> {
    for (u, c, p) in glows {
        let pos: u64 = l.add_param(p.with(ALPHA, alpha)?);
        l.users[u].calls[c].set_param_pos(pos);
    }
    Ok(())
}

fn dim_glows(raw: &[u8]) -> Res<Vec<u8>> {
    let mut l: Link = Link::parse(raw)?;
    let notes: Vec<(usize, usize, Param)> = find_glows(&l, NOTE_USER, NOTE)?;
    let none: u32 = l.direct_f32(0.0).ok_or_else(|| bad("there is no stored value 0"))?;
    set_alpha(&mut l, notes, none)?;
    let mut songs: Vec<(usize, usize, Param)> = Vec::new();
    for user in SINGERS {
        songs.extend(find_glows(&l, user, SONG)?);
    }
    songs.retain(|(_, _, p)| p.get(ALPHA).is_none_or(|v| v >> 24 != CURVE));
    if !songs.is_empty() {
        let fade: u32 = l.add_camera_distance_curve(&FADE)?;
        for (u, _, _) in &songs {
            l.add_user_property(*u, elink::CAMERA_DISTANCE)?;
        }
        set_alpha(&mut l, songs, fade)?;
    }
    l.write()
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Out> {
    edit_zs(rf, have, elink::FILE, dim_glows)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::byml::{Byml, Node};
    use crate::custom_enemies::pack::{pack_of, Made};
    use crate::custom_enemies::skull_kid;
    use crate::difficulty::darkness;
    use crate::difficulty::fx;
    use crate::enemy_souls::Mode;
    use crate::rsizetable::Rst;
    use crate::sarc::{self, Entry};

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.is_dir().then(|| Romfs::open(&dir).unwrap())
    }

    fn staged_at(rf: &mut Romfs, level: i64) -> Vec<Out> {
        let mut notes: Vec<String> = Vec::new();
        darkness::stage(rf, &none, "fairy-note", level, Mode::Off, &mut notes).unwrap()
    }

    fn param(l: &Link, u: usize, c: usize) -> &Param {
        l.param_at(l.users[u].calls[c].param_pos()).unwrap()
    }

    fn users_of(l: &Link, effect: &str) -> Vec<usize> {
        let mut found: Vec<usize> = (0..l.users.len()).filter(|u| !glow_calls(l, *u, effect).is_empty()).collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn feat_fairy_notes_are_hidden_and_skull_kid_songs_fade_with_distance_only_when_extra_darkness_is_on() {
        let Some(mut rf) = romfs() else {
            return;
        };
        assert!(darkness::sources().contains(&elink::FILE.to_string()));
        assert!(!staged_at(&mut rf, 0).iter().any(|o| o.path == elink::FILE));
        let was: Link = Link::parse(&rf.read_zs(elink::FILE).unwrap()).unwrap();
        let note: usize = was.user("HrlField_Note_00").unwrap();
        let mut kids: Vec<usize> = ["Enemy_SkullKid", "Npc_SkullKid_Child"].iter().map(|n| was.user(n).unwrap()).collect();
        kids.sort_unstable();
        assert_eq!(users_of(&was, "Obj_HrlField_Note_00"), [note]);
        assert_eq!(users_of(&was, "Npc_SkullKid_Wait_Playing_00"), kids);
        for level in [1, 10] {
            let outs: Vec<Out> = staged_at(&mut rf, level);
            let found: Vec<&Out> = outs.iter().filter(|o| o.path == elink::FILE).collect();
            assert_eq!(found.len(), 1);
            let now: Link = Link::parse(&rf.zs.decompress(&found[0].z).unwrap()).unwrap();
            assert_eq!(&now.params[..was.params.len()], was.params.as_slice());
            let mut undone: Link = now.clone();
            let camera: u64 = now.find_name("カメラとの距離").unwrap() as u64;
            for u in &kids {
                assert!(!was.users[*u].pre.chunks_exact(8).any(|p| p == camera.to_le_bytes()));
                assert_eq!(now.users[*u].pre[..8], camera.to_le_bytes(), "the song's user lists the distance its curve reads");
                assert_eq!(now.users[*u].head[1], was.users[*u].head[1] + 1);
                assert_eq!(now.users[*u].head[12], was.users[*u].head[12] + 8, "the triggers move by the new property");
                undone.users[*u].pre.drain(..8);
                undone.users[*u].head[1] -= 1;
                undone.users[*u].head[12] -= 8;
            }
            let mut tags: Vec<u32> = Vec::new();
            for (u, effect) in [(note, "Obj_HrlField_Note_00"), (kids[0], "Npc_SkullKid_Wait_Playing_00"), (kids[1], "Npc_SkullKid_Wait_Playing_00")] {
                let calls: Vec<(usize, Param)> = glow_calls(&now, u, effect);
                assert_eq!(calls.len(), 1);
                let c: usize = calls[0].0;
                let old: &Param = param(&was, u, c);
                let new: &Param = param(&now, u, c);
                assert_eq!(old.get(23), None);
                tags.push(new.get(23).unwrap());
                let rest: Vec<(u32, u32)> = new.pairs().into_iter().filter(|p| p.0 != 23).collect();
                assert_eq!(rest, old.pairs());
                undone.users[u].calls[c].set_param_pos(was.users[u].calls[c].param_pos());
            }
            assert!(undone.users == was.users, "another effect changed");
            assert_eq!(now.direct(tags[0] as usize).map(f32::from_bits), Some(0.0));
            assert_eq!(tags[1] >> 24, 2);
            assert_eq!(tags[1], tags[2], "both Skull Kids share one curve");
            assert_eq!(now.mid.len(), was.mid.len() + 0x18 + 2 * 8);
            let fade: Vec<u8> = [6.0f32, 0.15, 12.0, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
            assert_eq!(now.mid[now.mid.len() - 16..], fade);
            let curve: usize = was.mid.len() - 8 * u32::from_le_bytes(was.head[0x3C..0x40].try_into().unwrap()) as usize;
            assert_eq!(now.mid[curve + 8..curve + 16], camera.to_le_bytes());
            let count = |l: &Link, at: usize| -> u32 { u32::from_le_bytes(l.head[at..at + 4].try_into().unwrap()) };
            assert_eq!((count(&now, 0x38), count(&now, 0x3C)), (count(&was, 0x38) + 1, count(&was, 0x3C) + 2));
            assert_eq!(tags[1] & 0xFF_FFFF, count(&was, 0x38));
        }
    }

    #[test]
    fn feat_the_skull_kid_enemy_copy_plays_the_dimmed_song() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let t: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let made: Made = skull_kid::stage(&mut rf, &none, &t).unwrap();
        let pack: &Out = made.outs.iter().find(|o| o.path == pack_of(skull_kid::CLASS)).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&pack.z).unwrap()).unwrap();
        let links: Vec<&Entry> = es.iter().filter(|e| e.name.starts_with("Component/ELink/")).collect();
        assert_eq!(links.len(), 1);
        let y: Byml = Byml::parse(&links[0].data).unwrap();
        assert_eq!(y.root.get("UserName").and_then(Node::as_str), Some("Enemy_SkullKid"));
    }

    #[test]
    fn feat_dimmed_glows_keep_earlier_effect_edits_and_grow_the_size_entry() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let users: Vec<String> = vec!["Enemy_Stalfos".to_string(), "Enemy_SkullKid".to_string()];
        let first: Out = fx::link_stage_for(&mut rf, &none, users).unwrap().remove(0);
        let healed: Link = Link::parse(&rf.zs.decompress(&first.z).unwrap()).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { (p == elink::FILE).then(|| first.z.clone()) };
        let both: Out = stage(&mut rf, &have).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&both.z).unwrap();
        let now: Link = Link::parse(&raw).unwrap();
        let s: usize = now.user("Enemy_Stalfos").unwrap();
        assert!(now.users[s] == healed.users[s]);
        let k: usize = now.user("Enemy_SkullKid").unwrap();
        let song: usize = glow_calls(&now, k, "Npc_SkullKid_Wait_Playing_00")[0].0;
        assert!(now.users[k].calls.len() > Link::parse(&rf.read_zs(elink::FILE).unwrap()).unwrap().users[k].calls.len());
        assert_eq!(now.users[k].calls.len(), healed.users[k].calls.len());
        assert!((0..now.users[k].calls.len()).all(|c| (c == song) != (now.users[k].calls[c] == healed.users[k].calls[c])));
        assert_eq!(dim_glows(&raw).unwrap(), raw);

        let alone: Out = stage(&mut rf, &none).unwrap();
        assert!(alone.new > alone.old);
        let mut t: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let before: u32 = t.get(elink::FILE).unwrap();
        crate::staging::grow_out(&mut rf, &mut t, &alone).unwrap();
        assert!(t.get(elink::FILE).unwrap() as usize >= before as usize + alone.new - alone.old);
    }
}
