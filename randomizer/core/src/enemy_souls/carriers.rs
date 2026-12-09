#[cfg(test)]
mod tests {
    use std::collections::HashMap as HM;
    use std::path::PathBuf as PB;

    use crate::bfevfl::{Bf, Flow};
    use crate::boss_souls::carrier::{of, Carrier};
    use crate::boss_souls::seeds::tests::{credits_at, souls_in, talks, writes};
    use crate::boss_souls::Boss;
    use crate::byml::{Byml, Node};
    use crate::flow_extra::sim::{broken, run, sim, Scene};
    use crate::flow_sim::run::{End, Fin, Sim};
    use crate::logic_items::ItemId;
    use crate::romfs::Romfs;
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::generate::{allowed, generate_data, GenOpts, Generated};
    use crate::slice::logic::world_with;
    use crate::slice::support::{plan, Plan};
    use crate::world::World;

    pub const PLANDO: [(&str, &str, Carrier); 6] = [
        ("KF Midos Top Left Chest", "Keese Soul", Carrier::Chest),
        ("Kak Man on Roof", "Wolfos Soul", Carrier::Gift),
        ("Kak Impas House Freestanding PoH", "Lizalfos and Dinalfos Soul", Carrier::Ground),
        ("KF Shop Right Side Top Right", "Stalfos Soul", Carrier::Shop),
        ("Market GS Guard House", "Octorok Soul", Carrier::Skull),
        ("Ice Cavern Iron Boots Chest", "Freezard Soul", Carrier::StoryChest),
    ];
    pub const NPC_SOUL: &str = "Deku Baba Soul";

    pub fn settings() -> Settings {
        let mut s: Settings = Settings::default();
        s.set(crate::enemy_souls::SETTING, Value::Bool(true)).unwrap();
        s.set(crate::qol::NAVI, Value::s("everywhere")).unwrap();
        s.set(crate::slice::skulls::SETTING, Value::s(crate::slice::skulls::ALL)).unwrap();
        s.set("shuffle_shops", Value::s("deals_4")).unwrap();
        s.set("shuffle_cows", Value::Bool(true)).unwrap();
        s
    }

    fn soul(item: &str) -> &'static Boss {
        crate::enemy_souls::of_item(item).unwrap()
    }

    fn place(d: &Data, s: &Settings, npc: &str) -> Generated {
        let want: Vec<(String, String)> = PLANDO.iter().map(|(l, i, _)| (l.to_string(), i.to_string())).chain(std::iter::once((npc.to_string(), NPC_SOUL.to_string()))).collect();
        let junk: [&str; 2] = ["Rupees (5)", "Rupees (20)"];
        let es: Vec<crate::slice::plando::Entry> = want.iter().enumerate().map(|(k, (l, _))| crate::slice::plando::parse(&format!("{l}={}", junk[k % junk.len()])).unwrap()).collect();
        let mut g: Generated = generate_data(d, s, "enemy souls carriers", &GenOpts { plando: es, ..GenOpts::default() }).unwrap();
        for (loc, item) in &want {
            g.seed_file.placements.insert(loc.clone(), item.clone());
            if let Some(e) = g.seed_file.shops.get_mut(loc) {
                e.item = item.clone();
            }
        }
        g
    }

    fn ends_well(fins: &[Fin], flag: &str, what: &str) {
        assert!(!fins.is_empty(), "{what}");
        assert_eq!(broken(fins), 0, "{what}");
        for f in fins {
            assert!(matches!(f.end, End::Done), "{what}: {:?}", f.end);
            assert_eq!(f.m.writes.get(flag).map(|v| v.as_str()), Some("true"), "{what}");
            let others: Vec<&String> = f.m.writes.keys().filter(|k| (k.starts_with(crate::enemy_souls::souls::FLAG_PREFIX) || k.starts_with("Ootrr_BossSoul_")) && k.as_str() != flag).collect();
            assert!(others.is_empty(), "{what}: {others:?}");
        }
    }

    #[test]
    fn enemy_souls_at_every_carrier_kind_set_exactly_their_flag_and_the_mod_loads() {
        let r: PB = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
            return;
        }
        let d: Data = Data::load().unwrap();
        let s: Settings = settings();
        let p: Plan = plan(&s).unwrap();
        assert!(p.enemy_souls && !p.souls.on());
        let w: World = world_with(&d, &p.logic()).unwrap();
        let it: ItemId = w.item(NPC_SOUL).unwrap();
        let pk: crate::slice::pick::Pick = crate::slice::pick::pick(&d, &w, &p);
        let npc: String = pk.free.iter().map(|l| w.locs[*l].name.clone()).find(|n| of(&d, n) == Some(Carrier::Npc) && allowed(&d, &w, &p, it, w.loc(n).unwrap())).unwrap();
        for (l, _, c) in PLANDO {
            assert_eq!(of(&d, l), Some(c), "{l}");
        }
        let g: Generated = place(&d, &s, &npc);
        for (l, i, _) in PLANDO {
            assert_eq!(g.seed_file.placements[l], i);
        }
        let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/enemy_souls_carriers");
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-enemy-souls", crate::modpack::Host::Longshot).unwrap();
        let romfs: PB = b.root.join("romfs");
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let mut flows: HM<String, Flow> = HM::new();
        for e in std::fs::read_dir(romfs.join("Event/EventFlow")).unwrap() {
            let path: PB = e.unwrap().path();
            let raw: Vec<u8> = rf.zs.decompress(&std::fs::read(&path).unwrap()).unwrap();
            for f in Bf::parse(&raw).unwrap().flows {
                flows.insert(f.name.clone(), f);
            }
        }
        let mut m: Sim = sim(&r, flows.clone()).unwrap();
        for (loc, item, c) in PLANDO {
            let bs: &Boss = soul(item);
            match c {
                Carrier::StoryChest => {
                    let wraps: Vec<(&str, &str, Vec<String>, Vec<String>)> =
                        flows.values().flat_map(|f| f.entries.iter().filter(|e| e.name.starts_with("KeyCredit_")).map(move |e| (f.name.as_str(), e.name.as_str(), souls_in(&writes(f, e.main, &[], &[])), talks(f, e.main)))).collect();
                    let mine: Vec<&(&str, &str, Vec<String>, Vec<String>)> = wraps.iter().filter(|(_, _, w, _)| *w == vec![bs.flag.to_string()]).collect();
                    assert!(!mine.is_empty() && mine.iter().all(|x| x.3.is_empty()), "{loc}: {wraps:?}");
                    assert!(wraps.iter().all(|x| x.2.len() <= 1));
                    for (fl, en, _, _) in mine {
                        let fins: Vec<Fin> = run(&mut m, &Scene { flow: fl.to_string(), entry: en.to_string(), set: Vec::new(), own: Vec::new() }).unwrap();
                        ends_well(&fins, bs.flag, &format!("{loc} {fl} {en}"));
                    }
                }
                _ => credits_at(&d, &r, &romfs, loc, item, c),
            }
            if c == Carrier::Chest {
                for stem in ["Dm_SY_Treasurebox", "Dm_SY_TreasureboxSmall"] {
                    let entry: String = crate::boss_souls::chest::entry_name(bs.tag);
                    let fins: Vec<Fin> = run(&mut m, &Scene { flow: stem.to_string(), entry: entry.clone(), set: Vec::new(), own: Vec::new() }).unwrap();
                    ends_well(&fins, bs.flag, &format!("{loc} {stem} {entry}"));
                    eprintln!("{loc}: {stem} {entry} simulated, {} outcomes, each sets only {}", fins.len(), bs.flag);
                }
            }
            eprintln!("{loc}: {} credits exactly {}", c.name(), bs.flag);
        }
        let deku: &Boss = soul(NPC_SOUL);
        let l: &crate::flow_locations::Loc = d.flow.by_name(&npc).unwrap();
        let gate: Option<crate::bfevfl::Val> = crate::flow_extra::cows::flag_of(&npc).map(crate::bfevfl::Val::Str);
        let mut hit: usize = 0;
        for e in l.edits.iter().filter(|e| e.role == "grant" || e.role == "offer") {
            let stem: &str = e.file.trim_end_matches(".bfevfl");
            for f in flows.values().filter(|f| f.name == stem || f.events.get(e.index).is_some_and(|x| x.name == e.event)) {
                let found: Option<usize> = match &gate {
                    Some(v) => f.events.iter().position(|x| matches!(x.kind, crate::bfevfl::Kind::Action { .. }) && x.kind.params().and_then(|c| c.get("GameDataName")) == Some(v)),
                    None => f.events.iter().position(|x| x.name == e.event),
                };
                let Some(at) = found else { continue };
                if souls_in(&writes(f, at as u16, &[], &[])) == vec![deku.flag.to_string()] {
                    hit += 1;
                }
            }
        }
        assert!(hit > 0, "{npc} does not credit {}", deku.flag);
        eprintln!("{npc}: NPC with its own events credits exactly {}", deku.flag);
        let read = |rf: &mut Romfs, path: &str| -> Vec<u8> { rf.zs.decompress(&std::fs::read(romfs.join(path)).unwrap()).unwrap() };
        let langs: Vec<String> = crate::hints::languages(&mut rf).unwrap();
        assert!(!langs.is_empty());
        for lang in &langs {
            let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&read(&mut rf, lang)).unwrap();
            let names: crate::msbt::Msbt = crate::msbt::parse(&crate::sarc::get(&es, crate::dungeon_text::NAMES).unwrap().data).unwrap();
            for item in ["Keese Soul", "Wolfos Soul", "Freezard Soul", NPC_SOUL] {
                let n: String = crate::boss_souls::tbox::name(soul(item).tag);
                let said: String = crate::msbt::to_markup(&names.text(&format!("{n}_GetMessage")).unwrap_or_else(|e| panic!("{lang} {n}: {e}")));
                assert_eq!(said, soul(item).text, "{lang} {n}");
                assert_eq!(crate::msbt::to_markup(&names.text(&format!("{n}_Name")).unwrap()), soul(item).shown(), "{lang} {n}");
            }
            for item in ["Lizalfos and Dinalfos Soul", "Stalfos Soul"] {
                let pack: String = crate::dungeon_packs::of(&d, item).unwrap().name();
                assert_eq!(crate::msbt::to_markup(&names.text(&format!("{pack}_GetMessage")).unwrap_or_else(|e| panic!("{lang} {pack}: {e}"))), soul(item).text, "{lang} {pack}");
                let shown: String = crate::msbt::to_markup(&names.text(&format!("{pack}_Name")).unwrap());
                assert!(shown.contains("Dinolfos") || item != "Lizalfos and Dinalfos Soul", "{lang} {shown}");
                assert!(!shown.contains("Dinalfos"), "{lang} {shown}");
            }
        }
        eprintln!("{} language archives carry the soul texts", langs.len());
        crate::boss_souls::verify::check(&g.seed_file, &r, &b.root).unwrap();
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &romfs).unwrap().is_none(), "flow-loads: an edited event calls a flow its row does not load");
        let list: Byml = Byml::parse(&read(&mut rf, crate::chest_slot::LIST)).unwrap();
        let vanilla: Byml = rf.read_byml(crate::chest_slot::LIST).unwrap();
        let bools = |y: &Byml| -> Vec<Node> { y.root.get("Data").and_then(|d| d.get("Bool")).and_then(Node::as_arr).unwrap().to_vec() };
        let (new, old): (Vec<Node>, Vec<Node>) = (bools(&list), bools(&vanilla));
        for f in crate::enemy_souls::souls::flags(true) {
            assert_eq!(new.iter().filter(|n| **n == crate::ap::saved::row(&f)).count(), 1, "{f}");
            assert!(!old.contains(&crate::ap::saved::row(&f)), "{f}");
        }
        assert!(!new.iter().any(|n| crate::boss_souls::flags(crate::boss_souls::Mode::All).iter().any(|f| *n == crate::ap::saved::row(f))), "boss soul flags stay out with boss souls off");
        let _ = std::fs::remove_dir_all(&load);
    }

    #[test]
    fn enemy_souls_each_get_a_figure_chest_content_from_their_enemy_book_page() {
        let r: PB = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
            return;
        }
        let base: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/enemy_souls_tbox");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let mut bad: Vec<String> = Vec::new();
        for b in &crate::enemy_souls::souls::SOULS {
            let one: PB = base.join(b.tag);
            std::fs::create_dir_all(&one).unwrap();
            if let Err(e) = crate::boss_souls::tbox::stage(&mut rf, &one, &std::collections::BTreeSet::from([b.tag])) {
                bad.push(format!("{} {}: {e}", b.tag, b.dict));
            }
        }
        assert!(bad.is_empty(), "{} of 36 figures fail:\n{}", bad.len(), bad.join("\n"));
        let tags: std::collections::BTreeSet<&'static str> = crate::enemy_souls::souls::SOULS.iter().map(|b| b.tag).collect();
        let made: Vec<String> = crate::boss_souls::tbox::stage(&mut rf, &base, &tags).unwrap();
        assert_eq!(made.len(), 36);
        crate::boss_souls::tbox::check(&mut rf, &base, &made).unwrap();
        let req: Vec<String> = crate::required::list(&Data::load().unwrap());
        for b in &crate::enemy_souls::souls::SOULS {
            let pack: String = crate::soul_model::dict_pack(b.dict);
            assert!(!rf.read(&pack).unwrap().is_empty(), "{pack}");
            assert!(req.contains(&pack), "{pack} is not in the required list");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn enemy_souls_off_places_no_soul_and_keeps_the_default_seeds() {
        let d: Data = Data::load().unwrap();
        for n in 0..3 {
            let a: Generated = generate_data(&d, &Settings::default(), &format!("enemy souls off {n}"), &GenOpts::default()).unwrap();
            let mut s: Settings = Settings::default();
            s.set(crate::enemy_souls::SETTING, Value::Bool(false)).unwrap();
            let b: Generated = generate_data(&d, &s, &format!("enemy souls off {n}"), &GenOpts::default()).unwrap();
            assert_eq!(a.seed_file.placements, b.seed_file.placements);
            assert_eq!(a.report, b.report);
            assert!(a.seed_file.placements.values().all(|i| !crate::enemy_souls::is_item(i)));
            assert!(crate::boss_souls::tbox::wanted(&d, &a.seed_file).is_empty());
        }
        let s: Settings = settings();
        let p: Plan = plan(&s).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        let pk: crate::slice::pick::Pick = crate::slice::pick::pick(&d, &w, &p);
        let it: ItemId = w.item("Keese Soul").unwrap();
        let on: usize = pk.free.iter().filter(|l| allowed(&d, &w, &p, it, **l)).count();
        let lost: usize = pk.free.iter().filter(|l| crate::boss_souls::carrier::lost(&d, &w.locs[**l].name) && allowed(&d, &w, &p, it, **l)).count();
        assert!(on > 0 && lost == 0, "{on} {lost}");
    }
}
