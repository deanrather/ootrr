use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::error::{Error as E, Res};
use crate::romfs::Romfs;
use crate::staging::Out;

pub const GAME_OVER_COUNT: &str = "Ootrr_GameOverCount";
pub const GAME_OVER_PENDING: &str = "Ootrr_GameOverPending";

fn hash_of(r: &Node) -> Option<u32> {
    match r.get("Hash")? {
        Node::U32(h) => Some(*h),
        Node::U64(h) => u32::try_from(*h).ok(),
        Node::I32(h) => Some(*h as u32),
        _ => None,
    }
}

fn has_hash(y: &Byml, target: u32) -> bool {
    let Some(Node::Map(m)) = y.root.get("Data") else {
        return false;
    };
    for (k, v) in m {
        if k == "Bool64bitKey" {
            continue;
        }
        if v.as_arr().unwrap_or(&[]).iter().any(|r| hash_of(r) == Some(target)) {
            return true;
        }
    }
    false
}

fn ram_bool_row(name: &str) -> Node {
    Node::Map(vec![
        ("DefaultValue".to_string(), Node::Bool(false)),
        ("Hash".to_string(), Node::U32(saved::hash(name))),
        ("ResetTypeValue".to_string(), Node::I32(0)),
        ("SaveFileIndex".to_string(), Node::I32(-1)),
    ])
}

fn add_ram_bool(y: &mut Byml, name: &str) -> Res<()> {
    let h: u32 = saved::hash(name);
    if has_hash(y, h) {
        return Err(E::Msg(format!("heat state: {name} clashes with an existing flag")));
    }
    let rows: &mut Vec<Node> = y
        .root
        .get_mut("Data")
        .and_then(|d| d.get_mut("Bool"))
        .and_then(Node::as_arr_mut)
        .ok_or(E::Format("heat state: the flag list has no Bool table"))?;
    rows.push(ram_bool_row(name));
    Ok(())
}

pub fn patch(y: &mut Byml) -> Res<()> {
    saved::add_ints(y, &[GAME_OVER_COUNT.to_string()])?;
    add_ram_bool(y, GAME_OVER_PENDING)?;
    Ok(())
}

pub fn patch_game_data(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch(&mut y)?;
    y.write()
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>) -> Res<()> {
    crate::dungeon_grant::merge(rf, more, LIST, patch_game_data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chest_slot::LIST;
    use crate::romfs::Romfs;

    fn meta(size: i32, pos: i32, all: i32, off: i32) -> Node {
        Node::Map(vec![
            ("AllDataSaveOffset".to_string(), Node::I32(off)),
            ("AllDataSaveSize".to_string(), Node::I32(all)),
            ("SaveDataOffsetPos".to_string(), Node::Arr(vec![Node::I32(pos), Node::I32(672)])),
            ("SaveDataSize".to_string(), Node::Arr(vec![Node::I32(size), Node::I32(44660)])),
        ])
    }

    fn sample() -> Byml {
        let bools: Vec<Node> = vec![saved::row("Old.A")];
        let ints: Vec<Node> = vec![saved::int_row("Old.Int")];
        let data: Node = Node::Map(vec![("Bool".to_string(), Node::Arr(bools)), ("Int".to_string(), Node::Arr(ints))]);
        Byml { root: Node::Map(vec![("Data".to_string(), data), ("MetaData".to_string(), meta(1000, 100, 2000, 200))]), version: 2, big: false }
    }

    fn row<'a>(y: &'a Byml, ty: &str, name: &str) -> &'a Node {
        let h: u32 = saved::hash(name);
        y.root.get("Data").unwrap().get(ty).unwrap().as_arr().unwrap().iter().find(|r| r.get("Hash") == Some(&Node::U32(h))).unwrap()
    }

    fn num(y: &Byml, k: &str) -> i32 {
        match y.root.get("MetaData").unwrap().get(k).unwrap() {
            Node::I32(v) => *v,
            Node::Arr(a) => match a[0] {
                Node::I32(v) => v,
                _ => panic!(),
            },
            _ => panic!(),
        }
    }

    fn check_flags(y: &Byml) {
        let cnt: &Node = row(y, "Int", GAME_OVER_COUNT);
        assert_eq!(cnt.get("DefaultValue"), Some(&Node::I32(0)));
        assert_eq!(cnt.get("ResetTypeValue"), Some(&Node::I32(saved::RESET_NEW_GAME)));
        assert_eq!(cnt.get("SaveFileIndex"), Some(&Node::I32(saved::SAVED)));

        let pend: &Node = row(y, "Bool", GAME_OVER_PENDING);
        assert_eq!(pend.get("DefaultValue"), Some(&Node::Bool(false)));
        assert_eq!(pend.get("ResetTypeValue"), Some(&Node::I32(0)));
        assert_eq!(pend.get("SaveFileIndex"), Some(&Node::I32(-1)));
    }

    #[test]
    fn flag_names_are_distinct() {
        assert_ne!(saved::hash(GAME_OVER_COUNT), saved::hash(GAME_OVER_PENDING));
    }

    #[test]
    fn patching_adds_saved_counter_and_ram_pending_flag() {
        let raw: Vec<u8> = sample().write().unwrap();
        let out: Vec<u8> = patch_game_data(&raw).unwrap();
        let back: Byml = Byml::parse(&out).unwrap();
        assert_eq!(num(&back, "SaveDataSize"), 1008);
        assert_eq!(num(&back, "SaveDataOffsetPos"), 108);
        assert_eq!(num(&back, "AllDataSaveSize"), 2008);
        assert_eq!(num(&back, "AllDataSaveOffset"), 208);
        assert_eq!(back.root.get("Data").unwrap().get("Int").unwrap().as_arr().unwrap().len(), 2);
        assert_eq!(back.root.get("Data").unwrap().get("Bool").unwrap().as_arr().unwrap().len(), 2);
        check_flags(&back);
    }

    #[test]
    fn patching_twice_or_without_tables_is_refused() {
        let raw: Vec<u8> = sample().write().unwrap();
        let once: Vec<u8> = patch_game_data(&raw).unwrap();
        assert!(patch_game_data(&once).is_err());
        let bad: Byml = Byml { root: Node::Map(vec![("MetaData".to_string(), meta(1000, 100, 2000, 200))]), version: 2, big: false };
        assert!(patch_game_data(&bad.write().unwrap()).is_err());
    }

    #[test]
    fn the_real_flag_list_takes_the_game_over_flags_and_reads_back() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let raw: Vec<u8> = rf.read_zs(LIST).unwrap();
        let orig: Byml = Byml::parse(&raw).unwrap();
        let size: i32 = num(&orig, "SaveDataSize");
        let pos: i32 = num(&orig, "SaveDataOffsetPos");
        let out: Vec<u8> = patch_game_data(&raw).unwrap();
        let back: Byml = Byml::parse(&out).unwrap();
        assert_eq!(num(&back, "SaveDataSize"), size + 8);
        assert_eq!(num(&back, "SaveDataOffsetPos"), pos + 8);
        check_flags(&back);
        let l: crate::flags::FlagList = crate::flags::FlagList::from_byml(&back).unwrap();
        assert!(l.by_hash(saved::hash(GAME_OVER_COUNT) as u64).is_some());
        assert!(l.by_hash(saved::hash(GAME_OVER_PENDING) as u64).is_some());
        assert!(patch_game_data(&out).is_err());
    }
}
