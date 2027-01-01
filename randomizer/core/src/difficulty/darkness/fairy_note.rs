use crate::difficulty::elink::{self, Link, Param};
use crate::difficulty::fx::RUNTIME_NAME;
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::staging::Out;

const USER: &str = "HrlField_Note_00";
const EFFECT: &str = "Obj_HrlField_Note_00";
const ALPHA: u32 = 23;
const HIDDEN: f32 = 0.0;

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness fairy notes: {m}"))
}

pub fn sources() -> Vec<String> {
    vec![elink::FILE.to_string()]
}

fn glow_calls(l: &Link, u: usize) -> Vec<(usize, Param)> {
    l.users[u]
        .calls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.asset() != elink::CONTAINER)
        .filter_map(|(i, c)| l.param_at(c.param_pos()).map(|p| (i, p.clone())))
        .filter(|(_, p)| p.get(RUNTIME_NAME).and_then(|v| l.text(v)) == Some(EFFECT))
        .collect()
}

fn hide_glow(raw: &[u8]) -> Res<Vec<u8>> {
    let mut l: Link = Link::parse(raw)?;
    let u: usize = l.user(USER).ok_or_else(|| bad("the effect user is missing"))?;
    let alpha: u32 = l.direct_f32(HIDDEN).ok_or_else(|| bad("there is no stored value for a hidden effect"))?;
    let calls: Vec<(usize, Param)> = glow_calls(&l, u);
    if calls.is_empty() {
        return Err(bad("the glow effect is missing"));
    }
    for (c, p) in calls {
        let pos: u64 = l.add_param(p.with(ALPHA, alpha)?);
        l.users[u].calls[c].set_param_pos(pos);
    }
    l.write()
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Out> {
    edit_zs(rf, have, elink::FILE, hide_glow)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::darkness;
    use crate::difficulty::fx;
    use crate::enemy_souls::Mode;
    use crate::rsizetable::Rst;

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

    #[test]
    fn feat_fairy_note_glow_is_hidden_only_when_extra_darkness_is_on() {
        let Some(mut rf) = romfs() else {
            return;
        };
        assert!(darkness::sources().contains(&elink::FILE.to_string()));
        assert!(!staged_at(&mut rf, 0).iter().any(|o| o.path == elink::FILE));
        let was: Link = Link::parse(&rf.read_zs(elink::FILE).unwrap()).unwrap();
        for level in [1, 10] {
            let outs: Vec<Out> = staged_at(&mut rf, level);
            let found: Vec<&Out> = outs.iter().filter(|o| o.path == elink::FILE).collect();
            assert_eq!(found.len(), 1);
            let now: Link = Link::parse(&rf.zs.decompress(&found[0].z).unwrap()).unwrap();
            let u: usize = now.user("HrlField_Note_00").unwrap();
            let calls: Vec<(usize, Param)> = glow_calls(&now, u);
            assert_eq!(calls.len(), 1);
            let c: usize = calls[0].0;
            let old: &Param = param(&was, u, c);
            let new: &Param = param(&now, u, c);
            assert_eq!(old.get(23), None);
            assert_eq!(new.get(23).and_then(|i| now.direct(i as usize)).map(f32::from_bits), Some(0.0));
            let rest: Vec<(u32, u32)> = new.pairs().into_iter().filter(|p| p.0 != 23).collect();
            assert_eq!(rest, old.pairs());
            assert_eq!(&now.params[..was.params.len()], was.params.as_slice());
            assert_eq!(now.users.len(), was.users.len());
            for (i, (a, b)) in was.users.iter().zip(&now.users).enumerate() {
                assert!(i == u || a == b, "another effect user changed");
            }
            assert_eq!(was.users[u].calls.len(), now.users[u].calls.len());
            for (i, (a, b)) in was.users[u].calls.iter().zip(&now.users[u].calls).enumerate() {
                assert!(i == c || a == b, "another effect of the note changed");
            }
        }
    }

    #[test]
    fn feat_fairy_note_keeps_earlier_effect_edits_and_grows_the_size_entry() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let users: Vec<String> = vec!["Enemy_Stalfos".to_string()];
        let first: Out = fx::link_stage_for(&mut rf, &none, users).unwrap().remove(0);
        let healed: Link = Link::parse(&rf.zs.decompress(&first.z).unwrap()).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { (p == elink::FILE).then(|| first.z.clone()) };
        let both: Out = stage(&mut rf, &have).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&both.z).unwrap();
        let now: Link = Link::parse(&raw).unwrap();
        let s: usize = now.user("Enemy_Stalfos").unwrap();
        assert!(now.users[s] == healed.users[s]);
        assert_eq!(hide_glow(&raw).unwrap(), raw);

        let alone: Out = stage(&mut rf, &none).unwrap();
        assert!(alone.new > alone.old);
        let mut t: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let before: u32 = t.get(elink::FILE).unwrap();
        crate::staging::grow_out(&mut rf, &mut t, &alone).unwrap();
        assert!(t.get(elink::FILE).unwrap() as usize >= before as usize + alone.new - alone.old);
    }
}
