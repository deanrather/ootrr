use std::collections::BTreeMap as BM;

use ootrr_core::sarc::Entry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Changed,
    Removed,
}

pub fn members(game: &[Entry], modded: &[Entry]) -> Vec<(String, Change)> {
    let old: BM<&str, &[u8]> = game.iter().map(|e| (e.name.as_str(), e.data.as_slice())).collect();
    let new: BM<&str, &[u8]> = modded.iter().map(|e| (e.name.as_str(), e.data.as_slice())).collect();
    let mut out: BM<&str, Change> = BM::new();
    for (n, d) in &new {
        match old.get(n) {
            None => {
                out.insert(n, Change::Added);
            }
            Some(o) if o != d => {
                out.insert(n, Change::Changed);
            }
            _ => {}
        }
    }
    for n in old.keys() {
        if !new.contains_key(n) {
            out.insert(n, Change::Removed);
        }
    }
    out.into_iter().map(|(n, c)| (n.to_string(), c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::files::Files;

    fn ents(rows: &[(&str, &[u8])]) -> Vec<Entry> {
        rows.iter().map(|(n, d)| Entry { name: n.to_string(), data: d.to_vec() }).collect()
    }

    #[test]
    fn feat_identical_packs_have_no_changes() {
        let a: Vec<Entry> = ents(&[("A/x.bgyml", b"1"), ("B/y.ainb", b"22")]);
        assert_eq!(members(&a, &a), Vec::new());
    }

    #[test]
    fn feat_member_with_other_bytes_is_changed() {
        let a: Vec<Entry> = ents(&[("A/x.bgyml", b"1"), ("B/y.ainb", b"22")]);
        let b: Vec<Entry> = ents(&[("A/x.bgyml", b"1"), ("B/y.ainb", b"23")]);
        assert_eq!(members(&a, &b), vec![("B/y.ainb".to_string(), Change::Changed)]);
    }

    #[test]
    fn feat_extra_member_is_added() {
        let a: Vec<Entry> = ents(&[("A/x.bgyml", b"1")]);
        let b: Vec<Entry> = ents(&[("A/x.bgyml", b"1"), ("C/z.bgyml", b"3")]);
        assert_eq!(members(&a, &b), vec![("C/z.bgyml".to_string(), Change::Added)]);
    }

    #[test]
    fn feat_missing_member_is_removed() {
        let a: Vec<Entry> = ents(&[("A/x.bgyml", b"1"), ("C/z.bgyml", b"3")]);
        let b: Vec<Entry> = ents(&[("A/x.bgyml", b"1")]);
        assert_eq!(members(&a, &b), vec![("C/z.bgyml".to_string(), Change::Removed)]);
    }

    #[test]
    fn feat_member_order_alone_is_no_change() {
        let a: Vec<Entry> = ents(&[("A/x.bgyml", b"1"), ("B/y.ainb", b"22"), ("C/z.bgyml", b"3")]);
        let b: Vec<Entry> = ents(&[("C/z.bgyml", b"3"), ("A/x.bgyml", b"1"), ("B/y.ainb", b"22")]);
        assert_eq!(members(&a, &b), Vec::new());
    }

    #[test]
    fn feat_changes_are_sorted_by_name() {
        let a: Vec<Entry> = ents(&[("B/y.ainb", b"22"), ("D/w.bgyml", b"4")]);
        let b: Vec<Entry> = ents(&[("C/z.bgyml", b"3"), ("B/y.ainb", b"2"), ("A/x.bgyml", b"1")]);
        let got: Vec<(String, Change)> = members(&a, &b);
        let want: Vec<(String, Change)> = vec![
            ("A/x.bgyml".to_string(), Change::Added),
            ("B/y.ainb".to_string(), Change::Changed),
            ("C/z.bgyml".to_string(), Change::Added),
            ("D/w.bgyml".to_string(), Change::Removed),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn feat_a_game_pack_against_itself_has_no_changes() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            println!("SKIPPED: OOTRR_ROMFS is not set");
            return;
        };
        let mut fs: Files = Files::folder(std::path::Path::new(&root)).unwrap();
        let raw: Vec<u8> = fs.read("Pack/Actor/Enemy_Tektite_Red.pack.zs").unwrap();
        let data: Vec<u8> = fs.unpack(&raw).unwrap();
        let es: Vec<Entry> = ootrr_core::sarc::parse(&data).unwrap();
        assert!(es.len() > 100);
        assert_eq!(members(&es, &es), Vec::new());
    }
}
