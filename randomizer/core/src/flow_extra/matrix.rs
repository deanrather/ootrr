// Giver matrix: every location kind crossed with every item kind, offline.
//
// Each cell builds a real mod (crate::slice::edit::build_for) from a plando seed that puts one item
// at one location, reads the event flows the build wrote, and runs every entry of the location's
// grant in the flow simulator twice: on the game's own flows (vanilla) and on the built ones. The
// simulator runs "free": a game flag the scene does not pin branches both ways the first time a flow
// reads it, so one run covers every save the entry can be reached from. Item ownership is pinned.
//
// A cell asserts, per entry, against the same entry's vanilla run:
// 1. some Done path grants the placed item (its right tier) exactly once, no path grants it twice,
//    and no path grants the vanilla item with it (the ten trade checks must keep the trade item);
// 2. every paying path writes the location's own flags (bound flags the vanilla paying paths write,
//    the flow_extra once flag);
// 3. a return visit (the paying path's end state, run again without free flags) grants nothing of it;
// 4. broken paths (loop, fail, limit) are not above vanilla; writes every vanilla paying path made
//    and no edited paying path makes are listed as "dropped" in the note, not failed.
// Results: PASS, FAIL, NOT BUILDABLE (placement rule, seed or build refuses the pair), NO SCENE (the
// entry or the whole location has no vanilla paying path in the simulator). The sweep never stops on
// a cell; it prints a table, writes TSV to $OOTRR_MATRIX_OUT.<part> when set, and fails only on a
// FAIL that is not in KNOWN.

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};
    use std::path::{Path as P, PathBuf as PB};
    use std::time::Instant;

    use crate::bfevfl::{Bf, Flow};
    use crate::flow_extra::sim::{granted, run_from, sim, state, Scene};
    use crate::flow_sim::run::{End, Env, Fin, Mach, Sim};
    use crate::flow_sim::state::State;
    use crate::romfs::Romfs;
    use crate::settings::{Settings, Value};

    const KNOWN: &[(&str, &str)] = &[];

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Event/EventFlow").is_dir() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    pub fn settings() -> Settings {
        let mut s: Settings = Settings::default();
        s.set("shuffle_rewards", Value::s("supported")).unwrap();
        for t in ["shuffle_rewards_extra", "shuffle_trade_checks", "shuffle_cows", "shuffle_cows_other", "shuffle_scrubs_a", "shuffle_scrubs_b", crate::flow_extra::frogs::SONGS_SETTING, crate::flow_extra::frogs::BUG_SETTING, crate::flow_extra::potion::SETTING] {
            s.set(t, Value::Bool(true)).unwrap();
        }
        s.set("shuffle_dungeon_rewards", Value::s("anywhere")).unwrap();
        s.set("shuffle_songs", Value::s("anywhere")).unwrap();
        s.set("shuffle_merchants", Value::s("all")).unwrap();
        s
    }

    #[derive(Clone, Debug)]
    pub struct Kind {
        pub label: &'static str,
        pub item: &'static str,
        pub own: Vec<(String, i64)>,
        pub want: Vec<String>,
        pub fam: Vec<String>,
    }

    fn owned(fam: &str, n: usize) -> Vec<(String, i64)> {
        crate::progressive::owners(fam).unwrap().iter().enumerate().map(|(i, a)| (a.to_string(), i64::from(i < n))).collect()
    }

    fn tiers(fam: &str) -> Vec<String> {
        let mut v: Vec<String> = crate::progressive::tiers(fam).unwrap().iter().map(|s| s.to_string()).collect();
        for o in crate::progressive::owners(fam).unwrap() {
            if !v.iter().any(|x| x == o) {
                v.push(o.to_string());
            }
        }
        v
    }

    fn one(a: &str) -> Vec<String> {
        vec![a.to_string()]
    }

    const RUPEES: [&str; 10] = ["TBox_Rupee_Green", "TBox_Rupee_Blue", "TBox_Rupee_Red", "TBox_Rupee_Purple", "TBox_Rupee_Gold", "Obj_Rupee_Green", "Obj_Rupee_Blue", "Obj_Rupee_Red", "Obj_Rupee_Purple", "Obj_Rupee_Gold"];
    const BOMB_BAGS: [&str; 3] = ["Item_BombBag_Small", "Item_BombBag_Medium", "Item_BombBag_Large"];
    pub const UNCOVERED: &str = "Hookshot";
    pub const FILLER: &str = "Rupees (5)";

    pub fn cover_of(label: &str) -> Option<&'static str> {
        match label {
            "prog_strength_t1" | "prog_strength_t2" => Some("Strength"),
            "prog_hookshot_t1" => Some("Hookshot"),
            "prog_wallet_t1" | "prog_wallet_t2" => Some("Wallet"),
            _ => None,
        }
    }

    pub fn placements(locs: &[&str], k: &Kind) -> BM<String, String> {
        let mut map: BM<String, String> = BM::new();
        if let Some(f) = cover_of(k.label) {
            let sd: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
            for h in sd.holders(f) {
                if !locs.contains(&h) && !sd.wrappable(h) {
                    map.insert(h.to_string(), FILLER.to_string());
                }
            }
        }
        for l in locs {
            map.insert(l.to_string(), k.item.to_string());
        }
        map
    }

    pub fn kinds() -> Vec<Kind> {
        let bags = |n: i64| -> Vec<(String, i64)> { BOMB_BAGS.iter().map(|b| (b.to_string(), if *b == BOMB_BAGS[0] { n } else { 0 })).collect() };
        vec![
            Kind { label: "ordinary", item: "Hover Boots", own: vec![("Item_HoverBoot".to_string(), 0)], want: one("Item_HoverBoot"), fam: one("Item_HoverBoot") },
            Kind { label: "prog_wallet_t1", item: "Progressive Wallet", own: owned("Wallet", 0), want: one("Item_Wallet_Medium"), fam: tiers("Wallet") },
            Kind { label: "prog_wallet_t2", item: "Progressive Wallet", own: owned("Wallet", 1), want: one("Item_Wallet_Large"), fam: tiers("Wallet") },
            Kind { label: "prog_unwrapped", item: "Progressive Hookshot", own: owned(UNCOVERED, 0), want: tiers(UNCOVERED), fam: tiers(UNCOVERED) },
            Kind { label: "prog_hookshot_t1", item: "Progressive Hookshot", own: owned("Hookshot", 0), want: one("Item_Hookshot"), fam: tiers("Hookshot") },
            Kind { label: "prog_ocarina_t1", item: "Ocarina", own: owned("Ocarina", 0), want: one("Item_Ocarina_Fairy"), fam: tiers("Ocarina") },
            Kind { label: "prog_strength_t1", item: "Progressive Strength Upgrade", own: owned("Strength", 0), want: one("Item_Gauntlet_Goron"), fam: tiers("Strength") },
            Kind { label: "prog_strength_t2", item: "Progressive Strength Upgrade", own: owned("Strength", 1), want: one("Item_Gauntlet_Silver"), fam: tiers("Strength") },
            Kind { label: "ammo_bag", item: "Bombs (10)", own: bags(1), want: one("Item_BombBundle_Small"), fam: vec!["Item_BombBundle_Small".to_string(), crate::progressive::NO_BAG.to_string()] },
            Kind { label: "ammo_no_bag", item: "Bombs (10)", own: bags(0), want: one(crate::progressive::NO_BAG), fam: vec!["Item_BombBundle_Small".to_string(), crate::progressive::NO_BAG.to_string()] },
            Kind { label: "bottle", item: "Bottle", own: vec![("Item_Bottle".to_string(), 0)], want: one("Item_Bottle"), fam: one("Item_Bottle") },
            Kind { label: "bottle_red_potion", item: "Bottle with Red Potion", own: Vec::new(), want: one("Item_Bottle_RedPotion"), fam: one("Item_Bottle_RedPotion") },
            Kind { label: "bottle_milk", item: "Bottle with Milk", own: Vec::new(), want: one("Item_Bottle_Milk"), fam: one("Item_Bottle_Milk") },
            Kind { label: "small_key", item: "Small Key (Forest Temple)", own: Vec::new(), want: one("Item_Dungeon_SmallKey"), fam: one("Item_Dungeon_SmallKey") },
            Kind { label: "boss_key", item: "Boss Key (Forest Temple)", own: Vec::new(), want: one("Item_Dungeon_BossKey"), fam: one("Item_Dungeon_BossKey") },
            Kind { label: "map", item: "Map (Deku Tree)", own: Vec::new(), want: one("Item_Dungeon_Map"), fam: one("Item_Dungeon_Map") },
            Kind { label: "compass", item: "Compass (Deku Tree)", own: Vec::new(), want: one("Item_Dungeon_Compass"), fam: one("Item_Dungeon_Compass") },
            Kind { label: "song", item: "Minuet of Forest", own: vec![("Item_Melody_ForestMinuet".to_string(), 0)], want: one("Item_Melody_ForestMinuet"), fam: one("Item_Melody_ForestMinuet") },
            Kind { label: "rupees", item: "Rupees (20)", own: Vec::new(), want: RUPEES.iter().map(|s| s.to_string()).collect(), fam: RUPEES.iter().map(|s| s.to_string()).collect() },
            Kind { label: "heart_piece", item: "Piece of Heart", own: Vec::new(), want: one("Obj_Heart_Piece"), fam: one("Obj_Heart_Piece") },
            Kind { label: "ice_trap", item: "Ice Trap", own: Vec::new(), want: Vec::new(), fam: Vec::new() },
            Kind { label: "gs_token", item: "Gold Skulltula Token", own: Vec::new(), want: one("Item_Token_Gold"), fam: one("Item_Token_Gold") },
            Kind { label: "magic_meter", item: "Magic Meter", own: owned("Magic", 0), want: one("Item_FairyBless_MP"), fam: tiers("Magic") },
            Kind { label: "biggoron_sword", item: "Biggoron Sword", own: vec![("Item_Sword_Biggoron".to_string(), 0)], want: one("Item_Sword_Biggoron"), fam: one("Item_Sword_Biggoron") },
        ]
    }

    pub struct Built {
        pub flows: HM<String, Flow>,
        pub actors: BM<String, String>,
    }

    pub fn build(r: &P, map: BM<String, String>, tag: &str) -> Result<Built, String> {
        let sd: crate::slice::data::Data = crate::slice::data::Data::load().map_err(|e| e.to_string())?;
        let mut copies: BM<String, i64> = BM::new();
        for (loc, item) in &map {
            if sd.vanilla_of(loc) != Some(item.as_str()) {
                *copies.entry(item.clone()).or_insert(0) += 1;
            }
        }
        let mut seed: crate::settings::seed::SeedFile = crate::settings::seed::SeedFile::new("matrix", &settings(), &sd.scan.game, map).map_err(|e| format!("seed: {e}"))?;
        seed.copies = copies;
        let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/matrix_mods").join(tag);
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&seed, r, &load, "matrix", crate::modpack::Host::Eden).map_err(|e| format!("build: {e}"))?;
        let mut rf: Romfs = Romfs::open(r).map_err(|e| e.to_string())?;
        let dir: PB = b.root.join("romfs").join("Event").join("EventFlow");
        let mut flows: HM<String, Flow> = HM::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let n: String = e.file_name().to_string_lossy().to_string();
                let Some(stem) = n.strip_suffix(".bfevfl.zs") else { continue };
                let z: Vec<u8> = std::fs::read(e.path()).map_err(|e| e.to_string())?;
                let raw: Vec<u8> = rf.zs.decompress(&z).map_err(|e| format!("{n}: {e}"))?;
                let mut bf: Bf = Bf::parse(&raw).map_err(|e| format!("{n}: {e}"))?;
                if bf.flows.is_empty() {
                    continue;
                }
                flows.insert(stem.to_string(), bf.flows.remove(0));
            }
        }
        let actors: BM<String, String> = b.chests.iter().map(|c| (c.name.clone(), c.new_actor.clone())).collect();
        let _ = std::fs::remove_dir_all(&load);
        Ok(Built { flows, actors })
    }

    pub struct Ctx {
        pub sd: crate::slice::data::Data,
        pub p: crate::slice::support::Plan,
        pub w: crate::world::World,
    }

    pub fn ctx() -> Ctx {
        let sd: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&settings()).unwrap();
        let w: crate::world::World = crate::slice::logic::world_with(&sd, &p.logic()).unwrap();
        Ctx { sd, p, w }
    }

    pub fn refused(c: &Ctx, item: &str, loc: &str) -> Option<String> {
        let Some(it) = c.w.item(item) else { return Some(format!("{item} is not an item of the world")) };
        let Some(l) = c.w.loc(loc) else { return Some(format!("{loc} is not a location of the world")) };
        if crate::slice::generate::allowed(&c.sd, &c.w, &c.p, it, l) { None } else { Some(format!("placement rules refuse {item} at {loc}")) }
    }

    pub fn files(l: &crate::flow_locations::Loc) -> BS<String> {
        let mut out: BS<String> = BS::new();
        for e in &l.edits {
            out.insert(e.file.clone());
            out.extend(e.also.iter().cloned());
        }
        if let Ok(x) = crate::flow_extra::Extra::load()
            && let Some(s) = x.by_name(&l.name)
        {
            out.extend(s.ops.iter().map(|o| o.file.clone()));
        }
        out
    }

    pub fn groups<'a>(locs: &[&'a crate::flow_locations::Loc]) -> Vec<Vec<&'a crate::flow_locations::Loc>> {
        let mut out: Vec<(BS<String>, Vec<&'a crate::flow_locations::Loc>)> = Vec::new();
        for l in locs {
            let f: BS<String> = files(l);
            match out.iter_mut().find(|(g, v)| v.len() < GROUP_MAX && g.is_disjoint(&f)) {
                Some((g, v)) => {
                    g.extend(f);
                    v.push(*l);
                }
                None => out.push((f, vec![*l])),
            }
        }
        out.into_iter().map(|(_, v)| v).collect()
    }

    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Res {
        Pass,
        Fail,
        NotBuildable,
        NoScene,
    }

    impl Res {
        pub fn text(&self) -> &'static str {
            match self {
                Res::Pass => "PASS",
                Res::Fail => "FAIL",
                Res::NotBuildable => "NOT BUILDABLE",
                Res::NoScene => "NO SCENE",
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct Row {
        pub loc: String,
        pub cat: String,
        pub kind: String,
        pub entry: String,
        pub res: Res,
        pub note: String,
    }

    pub fn family(f: &Fin, fam: &[String]) -> i64 {
        fam.iter().map(|a| granted(f, a).max(0)).sum()
    }

    fn gifts(f: &Fin) -> String {
        f.m.gr.iter().filter(|(_, n)| **n != 0).map(|(k, n)| format!("{k}={n}")).collect::<Vec<String>>().join(",")
    }

    pub fn broken(fins: &[Fin]) -> usize {
        fins.iter().filter(|f| matches!(f.end, End::Loop(_) | End::Fail(_) | End::Limit)).count()
    }

    pub fn free_sim(r: &P, flows: HM<String, Flow>, root: &str) -> Sim {
        let mut s: Sim = sim(r, flows).unwrap();
        s.opts.free = vec![root.to_string()];
        s.opts.bottles = true;
        s.opts.max_paths = MAX_PATHS;
        s.opts.max_steps = MAX_STEPS;
        s
    }

    #[derive(Clone, Debug)]
    pub struct Start {
        pub flow: String,
        pub entry: String,
        pub at: Option<String>,
        pub args: Vec<(String, String)>,
    }

    impl Start {
        pub fn name(&self) -> String {
            match &self.at {
                Some(a) => format!("{}:{}@{a}", self.flow, self.entry),
                None => format!("{}:{}", self.flow, self.entry),
            }
        }
    }

    pub fn go(s: &mut Sim, st0: &Start, sc: &Scene, st: State) -> Result<Vec<Fin>, String> {
        let mut env: Env = Env::new();
        for (k, v) in &st0.args {
            env.insert(k.clone(), crate::bfevfl::Val::Str(v.clone()));
        }
        let mut m: Mach = s.start(&sc.flow, &sc.entry, st, env).map_err(|e| e.to_string())?;
        if let Some(at) = &st0.at {
            let fi: usize = m.flow;
            let pc: usize = s.flows[fi].events.iter().position(|e| e.name == *at).ok_or_else(|| format!("{} has no event {at}", sc.flow))?;
            m.pc = u16::try_from(pc).map_err(|e| e.to_string())?;
        }
        Ok(s.explore(m))
    }

    pub struct Want<'a> {
        pub kind: &'a Kind,
        pub vanilla: Vec<String>,
        pub keep: bool,
        pub own_flags: Vec<String>,
        pub bound: Vec<String>,
        pub revisit: bool,
        pub pins: Vec<(String, String)>,
        pub vcall: Option<&'static str>,
        pub loc: String,
        pub end: bool,
        pub cogrant: bool,
    }

    pub fn own_pins(loc: &str) -> Vec<(String, i64)> {
        match loc {
            "DMT Biggoron" => vec![("Weapon_Sword_Giant".to_string(), 1)],
            _ => Vec::new(),
        }
    }

    pub fn rupees_up(f: &Fin, vanilla: &[String], start: i64) -> bool {
        vanilla.iter().any(|v| v.contains("Rupee")) && f.m.writes.get("PlayerStatus.CurrentRupee").and_then(|x| x.parse::<i64>().ok()).is_some_and(|n| n > start)
    }

    const FROGS: [&str; 5] = ["MiniGame_FrogTenors_ZeldaLullaby", "MiniGame_FrogTenors_EponaSong", "MiniGame_FrogTenors_SariaSong", "MiniGame_FrogTenors_SunSong", "MiniGame_FrogTenors_TimeSong"];

    pub fn pins_of(loc: &str) -> Vec<(String, String)> {
        let p = |v: &[(&str, &str)]| -> Vec<(String, String)> { v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };
        if crate::flow_extra::frogs::SONGS.contains(&loc) {
            let mut v: Vec<(String, String)> = p(&[("MiniGame_FrogTenors_SongClear", "false"), ("MiniGame_FrogTenors_StormSong", "true"), ("MiniGame_FrogTenors_GetCount", "0"), ("PlayerStatus.CurrentRupee", "0")]);
            v.extend(FROGS.iter().map(|f| (f.to_string(), "false".to_string())));
            return v;
        }
        match loc {
            l if l == crate::flow_extra::frogs::BUG => p(&[("MiniGame_FrogTenors_SongClear", "true"), ("MiniGame_FrogTenors_InsectRepellent", "false"), ("MiniGame_FrogTenors_InsectRepellent_Explanation", "true"), ("MiniGame_FrogTenors_InsectRepellent_Clearnumber", "0")]),
            "DMT Biggoron" => p(&[("Step_SubEvent_GetSwordBigGoron", "Step11")]),
            _ => Vec::new(),
        }
    }

    pub fn vcall_of(loc: &str) -> Option<&'static str> {
        match loc {
            "DMT Biggoron" => Some("Dm_SY_GetInEvent:GetInEventItemSwordBiggoron"),
            _ => None,
        }
    }

    pub fn vgot(f: &Fin, vanilla: &[String], call: Option<&str>) -> bool {
        vanilla.iter().any(|v| granted(f, v) > 0) || call.is_some_and(|c| crate::flow_extra::sim::called(f, c))
    }

    pub const ONCE_BY_MAP: &[(&str, &str)] = &[("Dm_FairyFountain_", "C15-01")];

    pub fn credit_of(label: &str) -> Option<&'static str> {
        match label {
            "small_key" => Some("SmallKeyNum"),
            "boss_key" => Some("IsGetBossKey"),
            "map" => Some("IsGetMap"),
            "compass" => Some("IsGetCompass"),
            _ => None,
        }
    }

    pub fn credits(f: &Fin, member: Option<&str>) -> i64 {
        let Some(m) = member else { return 0 };
        let n: usize = crate::flow_sim::run::lines(&f.m.log).iter().filter(|(_, t)| t.starts_with("write ") && t.split(" = ").next().is_some_and(|k| k.ends_with(m))).count();
        n as i64
    }

    pub fn trap_grants(f: &Fin) -> i64 {
        f.m.gr.iter().filter(|(k, n)| **n > 0 && (k.contains("Frost") || k.contains("Trap") || k.contains("Fake"))).map(|(_, n)| *n).sum()
    }

    pub fn check(r: &P, built: &HM<String, Flow>, st0: &Start, w: &Want) -> (Res, String) {
        let mut pins: Vec<(String, String)> = vec![("PlayerStatus.CurrentRupee".to_string(), "500".to_string())];
        pins.extend(w.pins.iter().cloned());
        let sc: Scene = Scene { flow: st0.flow.clone(), entry: st0.entry.clone(), set: pins, own: w.kind.own.iter().cloned().chain(own_pins(&w.loc)).collect() };
        let mut a: Sim = free_sim(r, HM::new(), &st0.flow);
        let mut b: Sim = free_sim(r, built.clone(), &st0.flow);
        let sa: State = match state(&mut a, &sc) {
            Ok(s) => s,
            Err(e) => return (Res::NoScene, format!("state: {e}")),
        };
        let sb: State = state(&mut b, &sc).unwrap();
        let va: Vec<Fin> = match go(&mut a, st0, &sc, sa) {
            Ok(v) => v,
            Err(e) => return (Res::NoScene, format!("vanilla start: {e}")),
        };
        if std::env::var("OOTRR_MATRIX_TRACE").is_ok_and(|t| !t.is_empty()) {
            for (i, f) in va.iter().enumerate().take(6) {
                eprintln!("trace vanilla {} path {i} {:?}:\n{}", st0.name(), f.end, crate::flow_sim::run::lines(&f.m.log).into_iter().map(|(_, t)| t).collect::<Vec<String>>().join("\n"));
            }
        }
        let start: i64 = sc.set.iter().rev().find(|(k, _)| k == "PlayerStatus.CurrentRupee").and_then(|(_, v)| v.parse::<i64>().ok()).unwrap_or(0);
        let vpay: Vec<&Fin> = va.iter().filter(|f| f.end == End::Done && (w.end || vgot(f, &w.vanilla, w.vcall) || rupees_up(f, &w.vanilla, start))).collect();
        if vpay.is_empty() {
            let any: String = va.iter().filter(|f| f.end == End::Done).map(gifts).filter(|g| !g.is_empty()).collect::<BS<String>>().into_iter().take(4).collect::<Vec<String>>().join(" | ");
            return (Res::NoScene, format!("no vanilla Done path grants {:?} ({} paths, {} done, {} broken; done gifts: {any})", w.vanilla, va.len(), va.iter().filter(|f| f.end == End::Done).count(), broken(&va)));
        }
        let vb: Vec<Fin> = match go(&mut b, st0, &sc, sb) {
            Ok(v) => v,
            Err(e) => return (Res::Fail, format!("built start: {e}")),
        };
        if std::env::var("OOTRR_MATRIX_TRACE").is_ok_and(|t| !t.is_empty()) {
            for (i, f) in vb.iter().enumerate().take(6) {
                eprintln!("trace built {} path {i} {:?}:\n{}", st0.name(), f.end, crate::flow_sim::run::lines(&f.m.log).into_iter().map(|(_, t)| t).collect::<Vec<String>>().join("\n"));
            }
        }
        let mut fails: Vec<String> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let trap: bool = w.kind.want.is_empty();
        let fam: Vec<String> = w.kind.fam.iter().filter(|x| !w.vanilla.contains(x)).cloned().collect();
        let cm: Option<&str> = credit_of(w.kind.label);
        let count = |f: &Fin| -> i64 { if trap { trap_grants(f) } else { family(f, &fam) + credits(f, cm) } };
        let pay: Vec<&Fin> = vb
            .iter()
            .filter(|f| f.end == End::Done && if trap { trap_grants(f) == 1 } else if cm.is_some() { count(f) == 1 } else { w.kind.want.iter().any(|x| granted(f, x) == 1) && family(f, &fam) == 1 })
            .collect();
        notes.push(format!("paths {} vanilla {} pay {} vpay {}", vb.len(), va.len(), pay.len(), vpay.len()));
        if pay.is_empty() {
            let seen: String = vb.iter().filter(|f| f.end == End::Done).map(gifts).collect::<BS<String>>().into_iter().take(5).collect::<Vec<String>>().join(" | ");
            fails.push(format!("no Done path grants {:?} once; done gifts: [{seen}]", if trap { vec!["trap".to_string()] } else { w.kind.want.clone() }));
        }
        let many: Vec<&Fin> = vb.iter().filter(|f| count(f) > 1).collect();
        if !many.is_empty() {
            fails.push(format!("{} paths grant it more than once (most {}: {})", many.len(), many.iter().map(|f| count(f)).max().unwrap_or(0), gifts(many[0])));
        }
        if w.end {
        } else if !w.keep {
            let both: Vec<&Fin> = vb.iter().filter(|f| count(f) > 0 && vgot(f, &w.vanilla, w.vcall) && !fam.iter().any(|x| w.vanilla.contains(x))).collect();
            if !both.is_empty() && w.cogrant {
                notes.push(format!("cow: {} paths fill a bottle with milk after the item on the same visit", both.len()));
            } else if !both.is_empty() {
                fails.push(format!("{} paths grant it and the vanilla item ({})", both.len(), gifts(both[0])));
            }
        } else {
            let lost: usize = pay.iter().filter(|f| !vgot(f, &w.vanilla, w.vcall)).count();
            if lost > 0 {
                fails.push(format!("{lost} of {} paying paths drop the trade item {:?}", pay.len(), w.vanilla));
            }
        }
        let every = |fl: &str, v: &[&Fin]| -> bool { v.iter().all(|f| f.m.writes.contains_key(fl)) };
        for fl in &w.own_flags {
            let miss: usize = pay.iter().filter(|f| !f.m.writes.contains_key(fl)).count();
            if miss > 0 {
                fails.push(format!("{miss} of {} paying paths do not write {fl}", pay.len()));
            }
        }
        for fl in &w.bound {
            if !every(fl, &vpay) {
                continue;
            }
            let miss: usize = pay.iter().filter(|f| !f.m.writes.contains_key(fl)).count();
            if miss > 0 {
                fails.push(format!("{miss} of {} paying paths do not write the bound flag {fl}", pay.len()));
            }
        }
        if !pay.is_empty() && !w.end {
            let vw: BS<&String> = vpay[0].m.writes.keys().filter(|k| vpay.iter().all(|f| f.m.writes.contains_key(*k))).collect();
            let skip = |k: &str| w.vanilla.iter().any(|v| k.contains(v.as_str())) || k.starts_with("PouchData.") || k.starts_with("IsGet.") || k.starts_with("CaptionData.") || k.starts_with("HavePlayedGetEvent.");
            let dropped: Vec<&String> = vw.into_iter().filter(|k| !skip(k) && !pay.iter().any(|f| f.m.writes.contains_key(*k))).collect();
            for d in dropped {
                notes.push(format!("dropped: {d}"));
            }
        }
        let by_map: bool = (st0.flow.starts_with("Dm_") && !(st0.flow.starts_with("Dm_FairyFountain_") && st0.entry == "EntryPoint0")) || ONCE_BY_MAP.iter().any(|(f, e)| st0.flow.starts_with(f) && st0.entry == *e);
        if by_map {
            notes.push("return visit not checked: the map plays this entry once".to_string());
        }
        if w.keep {
            notes.push("return visit not checked: the trade item is handed over and the vanilla flow repeats the trade whenever it is held".to_string());
        }
        if w.revisit && !by_map && !w.keep {
            b.opts.free.clear();
            for f in pay.iter().take(3) {
                let mut st: State = f.m.st.clone();
                st.npc.retain(|k, _| !k.ends_with(".recent") && !k.ends_with(".volatile"));
                let played: u32 = b.db.reg(&format!("HavePlayedEvent.{}", st0.flow));
                if b.db.defs.contains_key(&played) {
                    st.v.insert(played, crate::flow_sim::state::V::B(true));
                }
                let sc2: Scene = sc.clone();
                match go(&mut b, st0, &sc2, st) {
                    Ok(again) => {
                        let n: i64 = again.iter().map(|g| count(g)).max().unwrap_or(0);
                        if n > 0 {
                            fails.push(format!("a return visit grants it again ({n}: {})", again.iter().find(|g| count(g) > 0).map(gifts).unwrap_or_default()));
                            break;
                        }
                    }
                    Err(e) => notes.push(format!("return visit: {e}")),
                }
            }
            let _ = run_from;
        }
        let (bb, ba): (usize, usize) = (broken(&vb), broken(&va));
        if bb > ba {
            fails.push(format!("broken paths {bb} above vanilla {ba}"));
        }
        if fails.is_empty() {
            (Res::Pass, notes.join("; "))
        } else {
            (Res::Fail, format!("{}; {}", fails.join("; "), notes.join("; ")))
        }
    }

    pub fn once_flag(name: &str) -> Option<String> {
        let x: crate::flow_extra::Extra = crate::flow_extra::Extra::load().ok()?;
        x.by_name(name)?.ops.iter().find_map(|o| match &o.how {
            crate::flow_extra::op::How::Insert { flag } => Some(flag.clone()),
            crate::flow_extra::op::How::Once(o) => Some(o.flag.clone()),
            _ => None,
        })
    }

    pub const MORE_ENTRIES: &[(&str, &str)] = &[("Dm_FairyFountain_", "EntryPoint0")];

    pub fn starts(l: &crate::flow_locations::Loc) -> Vec<Start> {
        let mut out: Vec<Start> = Vec::new();
        for e in l.edits.iter().filter(|e| e.role == "grant") {
            let flow: String = e.file.trim_end_matches(".bfevfl").to_string();
            let more: Vec<String> = MORE_ENTRIES.iter().filter(|(p, _)| flow.starts_with(p)).map(|(_, x)| x.to_string()).collect();
            for en in e.entries.iter().chain(more.iter()) {
                if !out.iter().any(|s| s.flow == flow && s.entry == *en) {
                    out.push(Start { flow: flow.clone(), entry: en.clone(), at: None, args: Vec::new() });
                }
            }
        }
        out
    }

    pub fn vanilla_items(l: &crate::flow_locations::Loc) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for e in l.edits.iter().filter(|e| e.role == "grant") {
            if !e.item.is_empty() && !v.contains(&e.item) {
                v.push(e.item.clone());
            }
        }
        if let Some(i) = &l.item
            && !v.contains(i)
        {
            v.push(i.clone());
        }
        v
    }

    fn row(l: &crate::flow_locations::Loc, k: &Kind, entry: &str, res: Res, note: String) -> Row {
        Row { loc: l.name.clone(), cat: l.cat.clone(), kind: k.label.to_string(), entry: entry.to_string(), res, note }
    }

    pub fn group_cells(r: &P, c: &Ctx, ls: &[&crate::flow_locations::Loc], k: &Kind, tag: &str) -> Vec<Row> {
        let mut out: Vec<Row> = Vec::new();
        let mut ok: Vec<&crate::flow_locations::Loc> = Vec::new();
        for l in ls {
            match refused(c, k.item, &l.name) {
                Some(why) => out.push(row(l, k, "-", Res::NotBuildable, why)),
                None => ok.push(*l),
            }
        }
        if ok.is_empty() {
            return out;
        }
        let names: Vec<&str> = ok.iter().map(|l| l.name.as_str()).collect();
        match build(r, placements(&names, k), tag) {
            Ok(b) => {
                for l in &ok {
                    out.extend(cell(r, l, k, &b));
                }
            }
            Err(e) if ok.len() == 1 => out.push(row(ok[0], k, "-", Res::NotBuildable, e)),
            Err(_) => {
                for l in &ok {
                    match build(r, placements(&[l.name.as_str()], k), tag) {
                        Ok(b) => out.extend(cell(r, l, k, &b)),
                        Err(e) => out.push(row(l, k, "-", Res::NotBuildable, e)),
                    }
                }
            }
        }
        out
    }

    pub fn cell(r: &P, l: &crate::flow_locations::Loc, k: &Kind, built: &Built) -> Vec<Row> {
        let row = |entry: &str, res: Res, note: String| row(l, k, entry, res, note);
        let ss: Vec<Start> = starts(l);
        if ss.is_empty() {
            return vec![row("-", Res::NoScene, "the location lists no grant entry".to_string())];
        }
        let w: Want = Want {
            kind: k,
            vanilla: vanilla_items(l),
            keep: crate::flow_extra::trade::is(&l.name),
            own_flags: once_flag(&l.name).into_iter().collect(),
            bound: l.bound_flags.clone(),
            revisit: true,
            pins: pins_of(&l.name),
            vcall: vcall_of(&l.name),
            loc: l.name.clone(),
            end: false,
            cogrant: l.cat == "cow",
        };
        let mut out: Vec<Row> = Vec::new();
        for s in &ss {
            let (res, note): (Res, String) = check(r, &built.flows, s, &w);
            out.push(row(&s.name(), res, note));
        }
        out
    }

    pub fn verdict(rows: &[Row]) -> Res {
        if rows.iter().any(|x| x.res == Res::Fail) {
            Res::Fail
        } else if rows.iter().any(|x| x.res == Res::Pass) {
            Res::Pass
        } else if rows.iter().any(|x| x.res == Res::NotBuildable) {
            Res::NotBuildable
        } else {
            Res::NoScene
        }
    }

    pub fn report(part: &str, rows: &[Row]) {
        let mut cells: BM<(String, String), Vec<&Row>> = BM::new();
        for x in rows {
            cells.entry((x.loc.clone(), x.kind.clone())).or_default().push(x);
        }
        let mut n: BM<&'static str, usize> = BM::new();
        for v in cells.values() {
            let owned: Vec<Row> = v.iter().map(|x| (*x).clone()).collect();
            *n.entry(verdict(&owned).text()).or_insert(0) += 1;
        }
        let mut text: Vec<String> = vec!["location\tcat\titem kind\tentry\tresult\tnote".to_string()];
        for x in rows {
            text.push(format!("{}\t{}\t{}\t{}\t{}\t{}", x.loc, x.cat, x.kind, x.entry, x.res.text(), x.note.replace(['\t', '\n'], " ")));
        }
        eprintln!("{}", text.join("\n"));
        eprintln!("matrix {part}: cells {n:?}");
        if let Ok(p) = std::env::var("OOTRR_MATRIX_OUT")
            && !p.is_empty()
        {
            std::fs::write(format!("{p}.{part}.tsv"), text.join("\n")).unwrap();
        }
        let bad: Vec<String> = rows.iter().filter(|x| x.res == Res::Fail && !KNOWN.contains(&(x.loc.as_str(), x.kind.as_str()))).map(|x| format!("{} x {} @ {}: {}", x.loc, x.kind, x.entry, x.note)).collect();
        assert!(bad.is_empty(), "{} failing cells not in KNOWN:\n{}", bad.len(), bad.join("\n"));
    }

    fn only() -> Option<Vec<String>> {
        std::env::var("OOTRR_MATRIX_ONLY").ok().filter(|s| !s.is_empty()).map(|s| s.split(';').map(|x| x.to_string()).collect())
    }

    fn kinds_only() -> Option<Vec<String>> {
        std::env::var("OOTRR_MATRIX_KINDS").ok().filter(|s| !s.is_empty()).map(|s| s.split(',').map(|x| x.to_string()).collect())
    }

    pub const PARTS: usize = 72;
    pub const MAX_PATHS: usize = 1000;
    pub const MAX_STEPS: usize = 4000;
    pub const GROUP_MAX: usize = 10;

    fn flow_part(part: usize) {
        let Some(r) = root() else { return };
        let t0: Instant = Instant::now();
        let d: crate::flow_locations::Data = crate::flow_locations::Data::load().unwrap();
        let ks: Vec<Kind> = kinds().into_iter().filter(|k| kinds_only().is_none_or(|o| o.iter().any(|x| x == k.label))).collect();
        let locs: Vec<&crate::flow_locations::Loc> = match only() {
            Some(o) => d.locs.iter().filter(|l| o.contains(&l.name)).collect(),
            None => d.locs.iter().collect(),
        };
        let gs: Vec<Vec<&crate::flow_locations::Loc>> = groups(&locs);
        let jobs: Vec<(usize, usize)> = (0..gs.len()).flat_map(|g| (0..ks.len()).map(move |k| (g, k))).collect();
        let c: Ctx = ctx();
        let mut rows: Vec<Row> = Vec::new();
        let mut n: usize = 0;
        for (g, k) in jobs.into_iter().skip(part).step_by(PARTS) {
            let t: Instant = Instant::now();
            let got: Vec<Row> = group_cells(&r, &c, &gs[g], &ks[k], &format!("p{part}"));
            eprintln!("group {g} ({} locations) x {}: {} rows in {:.1}s", gs[g].len(), ks[k].label, got.len(), t.elapsed().as_secs_f32());
            rows.extend(got);
            n += 1;
        }
        eprintln!("part {part}: {n} jobs of {} groups in {:.1}s", gs.len(), t0.elapsed().as_secs_f32());
        report(&format!("flow{part:02}"), &rows);
    }

    parts!(
        flow_part,
        giver_matrix_flow_part_01 = 0,
        giver_matrix_flow_part_02 = 1,
        giver_matrix_flow_part_03 = 2,
        giver_matrix_flow_part_04 = 3,
        giver_matrix_flow_part_05 = 4,
        giver_matrix_flow_part_06 = 5,
        giver_matrix_flow_part_07 = 6,
        giver_matrix_flow_part_08 = 7,
        giver_matrix_flow_part_09 = 8,
        giver_matrix_flow_part_10 = 9,
        giver_matrix_flow_part_11 = 10,
        giver_matrix_flow_part_12 = 11,
        giver_matrix_flow_part_13 = 12,
        giver_matrix_flow_part_14 = 13,
        giver_matrix_flow_part_15 = 14,
        giver_matrix_flow_part_16 = 15,
        giver_matrix_flow_part_17 = 16,
        giver_matrix_flow_part_18 = 17,
        giver_matrix_flow_part_19 = 18,
        giver_matrix_flow_part_20 = 19,
        giver_matrix_flow_part_21 = 20,
        giver_matrix_flow_part_22 = 21,
        giver_matrix_flow_part_23 = 22,
        giver_matrix_flow_part_24 = 23,
        giver_matrix_flow_part_25 = 24,
        giver_matrix_flow_part_26 = 25,
        giver_matrix_flow_part_27 = 26,
        giver_matrix_flow_part_28 = 27,
        giver_matrix_flow_part_29 = 28,
        giver_matrix_flow_part_30 = 29,
        giver_matrix_flow_part_31 = 30,
        giver_matrix_flow_part_32 = 31,
        giver_matrix_flow_part_33 = 32,
        giver_matrix_flow_part_34 = 33,
        giver_matrix_flow_part_35 = 34,
        giver_matrix_flow_part_36 = 35,
        giver_matrix_flow_part_37 = 36,
        giver_matrix_flow_part_38 = 37,
        giver_matrix_flow_part_39 = 38,
        giver_matrix_flow_part_40 = 39,
        giver_matrix_flow_part_41 = 40,
        giver_matrix_flow_part_42 = 41,
        giver_matrix_flow_part_43 = 42,
        giver_matrix_flow_part_44 = 43,
        giver_matrix_flow_part_45 = 44,
        giver_matrix_flow_part_46 = 45,
        giver_matrix_flow_part_47 = 46,
        giver_matrix_flow_part_48 = 47,
        giver_matrix_flow_part_49 = 48,
        giver_matrix_flow_part_50 = 49,
        giver_matrix_flow_part_51 = 50,
        giver_matrix_flow_part_52 = 51,
        giver_matrix_flow_part_53 = 52,
        giver_matrix_flow_part_54 = 53,
        giver_matrix_flow_part_55 = 54,
        giver_matrix_flow_part_56 = 55,
        giver_matrix_flow_part_57 = 56,
        giver_matrix_flow_part_58 = 57,
        giver_matrix_flow_part_59 = 58,
        giver_matrix_flow_part_60 = 59,
        giver_matrix_flow_part_61 = 60,
        giver_matrix_flow_part_62 = 61,
        giver_matrix_flow_part_63 = 62,
        giver_matrix_flow_part_64 = 63,
        giver_matrix_flow_part_65 = 64,
        giver_matrix_flow_part_66 = 65,
        giver_matrix_flow_part_67 = 66,
        giver_matrix_flow_part_68 = 67,
        giver_matrix_flow_part_69 = 68,
        giver_matrix_flow_part_70 = 69,
        giver_matrix_flow_part_71 = 70,
        giver_matrix_flow_part_72 = 71,
    );

    pub const END_SPOTS: [&str; 3] = ["Deku Tree Slingshot Chest", "KF Midos Top Left Chest", "Kak Impas House Freestanding PoH"];

    pub struct End0 {
        pub name: &'static str,
        pub flow: &'static str,
        pub entry: &'static str,
        pub at: Option<String>,
    }

    pub fn ends(flows: &HM<String, Flow>, r: &P) -> Vec<End0> {
        let mut out: Vec<End0> = vec![
            End0 { name: "chest small", flow: "Dm_SY_TreasureboxSmall", entry: "Success_", at: None },
            End0 { name: "chest big", flow: "Dm_SY_Treasurebox", entry: "Success_", at: None },
            End0 { name: "ground pickup", flow: "Dm_SY_Get", entry: "Dm_SY_Get", at: None },
            End0 { name: "ground pickup without player", flow: "Dm_SY_Get_WithoutPlayer", entry: "Event0", at: None },
            End0 { name: "scrub sale 430", flow: "Dm_SY_GetInEvent", entry: "", at: Some("Event430".to_string()) },
            End0 { name: "scrub sale 442", flow: "Dm_SY_GetInEvent", entry: "", at: Some("Event442".to_string()) },
            End0 { name: "story give 124", flow: "Dm_SY_GetInEvent", entry: "", at: Some("Event124".to_string()) },
            End0 { name: "bottle give 432", flow: "Dm_SY_GetInEvent", entry: "", at: Some("Event432".to_string()) },
            End0 { name: "bottle give pouch", flow: "GetPouchContent", entry: "", at: Some("Event3".to_string()) },
            End0 { name: "ap mailbox", flow: "Dm_SY_GetInEvent", entry: crate::ap::mailbox::GIVE_ENTRY, at: None },
            End0 { name: "shop bottle goods 171", flow: "DisplayShop", entry: "", at: Some("Event171".to_string()) },
        ];
        let shop: Option<Flow> = flows.get("DisplayShop").cloned().or_else(|| {
            let mut s: Sim = sim(r, HM::new()).ok()?;
            let i: usize = s.flow_id("DisplayShop").ok()??;
            Some((*s.flows[i]).clone())
        });
        if let Some(f) = shop {
            for e in &f.events {
                if let crate::bfevfl::Kind::Action { actor, act, .. } = &e.kind
                    && f.actors.get(usize::from(*actor)).and_then(|a| a.actions.get(usize::from(*act))).is_some_and(|n| n == "EventTriggerGetItemAtShop")
                {
                    out.push(End0 { name: "shop get", flow: "DisplayShop", entry: "", at: Some(e.name.clone()) });
                }
            }
        }
        out
    }

    pub fn end_start(r: &P, flows: &HM<String, Flow>, e: &End0, k: &Kind, sd: &crate::slice::data::Data) -> Result<Start, String> {
        let flow: Flow = match flows.get(e.flow) {
            Some(f) => f.clone(),
            None => {
                let mut s: Sim = sim(r, HM::new()).map_err(|x| x.to_string())?;
                let i: usize = s.flow_id(e.flow).map_err(|x| x.to_string())?.ok_or_else(|| format!("no flow {}", e.flow))?;
                (*s.flows[i]).clone()
            }
        };
        let has = |n: &str| flow.entries.iter().any(|x| x.name == n);
        let actor: String = match k.want.first() {
            Some(_) if k.label.starts_with("prog_") || k.label == "magic_meter" => k.fam[0].clone(),
            _ => sd.item(k.item).and_then(|i| i.actor.clone()).unwrap_or_default(),
        };
        if actor.is_empty() {
            return Err(format!("{} has no actor to hand a generic get", k.item));
        }
        let mut entry: String = e.entry.to_string();
        if e.flow.starts_with("Dm_SY_Treasurebox") {
            if let Some(f) = crate::progressive::FAMILIES.iter().find(|f| f.1.contains(&actor.as_str())) {
                let n: String = crate::progressive::entry_name(f.0);
                if has(&n) {
                    entry = n;
                }
            }
            let g: String = crate::progressive::guard_family(&actor);
            if has(&g) {
                entry = g;
            }
        }
        if entry.is_empty() {
            entry = flow.entries.first().map(|x| x.name.clone()).ok_or("flow has no entry")?;
        }
        if !has(&entry) {
            return Err(format!("{} has no entry {entry}; entries: {}", e.flow, flow.entries.iter().map(|x| x.name.as_str()).collect::<Vec<&str>>().join(", ")));
        }
        let args: Vec<(String, String)> = ["ActorName", "ContentName", "Item", "Actor"].iter().map(|n| (n.to_string(), actor.clone())).collect();
        Ok(Start { flow: e.flow.to_string(), entry, at: e.at.clone(), args })
    }

    fn end_part(part: usize) {
        let Some(r) = root() else { return };
        let t0: Instant = Instant::now();
        let c: Ctx = ctx();
        let ks: Vec<Kind> = kinds().into_iter().filter(|k| kinds_only().is_none_or(|o| o.iter().any(|x| x == k.label))).collect();
        let mut rows: Vec<Row> = Vec::new();
        for k in ks.iter().skip(part).step_by(END_PARTS) {
            let spots: Vec<&str> = END_SPOTS.iter().copied().filter(|s| refused(&c, k.item, s).is_none()).collect();
            let built: Result<Built, String> = build(&r, placements(&spots, k), &format!("e{part}"));
            let flows: HM<String, Flow> = match &built {
                Ok(b) => b.flows.clone(),
                Err(e) => {
                    rows.push(Row { loc: "generic ends".to_string(), cat: "get_end".to_string(), kind: k.label.to_string(), entry: "-".to_string(), res: Res::NotBuildable, note: e.clone() });
                    continue;
                }
            };
            for e in ends(&flows, &r) {
                let row = |entry: String, res: Res, note: String| Row { loc: e.name.to_string(), cat: "get_end".to_string(), kind: k.label.to_string(), entry, res, note };
                let st0: Start = match end_start(&r, &flows, &e, k, &c.sd) {
                    Ok(s) => s,
                    Err(x) => {
                        rows.push(row(format!("{}:{}", e.flow, e.entry), Res::NoScene, x));
                        continue;
                    }
                };
                let w: Want = Want { kind: k, vanilla: Vec::new(), keep: false, own_flags: Vec::new(), bound: Vec::new(), revisit: false, pins: Vec::new(), vcall: None, loc: e.name.to_string(), end: true, cogrant: false };
                let (res, note): (Res, String) = check(&r, &flows, &st0, &w);
                rows.push(row(format!("{} {}", st0.name(), st0.args[0].1), res, format!("placed at {spots:?}; {note}")));
            }
        }
        eprintln!("end part {part}: {:.1}s", t0.elapsed().as_secs_f32());
        report(&format!("ends{part:02}"), &rows);
    }

    pub const END_PARTS: usize = 6;

    parts!(
        end_part,
        giver_matrix_ends_part_1 = 0,
        giver_matrix_ends_part_2 = 1,
        giver_matrix_ends_part_3 = 2,
        giver_matrix_ends_part_4 = 3,
        giver_matrix_ends_part_5 = 4,
        giver_matrix_ends_part_6 = 5,
    );

    #[test]
    fn giver_matrix_probe() {
        let Some(r) = root() else { return };
        let c: Ctx = ctx();
        let d: crate::flow_locations::Data = crate::flow_locations::Data::load().unwrap();
        let want: Vec<String> = std::env::var("OOTRR_MATRIX_PROBE").unwrap_or_else(|_| "GV Cow|prog_wallet_t1".to_string()).split(';').map(|s| s.to_string()).collect();
        for w in want {
            let (loc, kind): (&str, &str) = w.split_once('|').unwrap();
            let l: &crate::flow_locations::Loc = d.locs.iter().find(|l| l.name == loc).unwrap();
            let k: Kind = kinds().into_iter().find(|k| k.label == kind).unwrap();
            let t: Instant = Instant::now();
            for x in group_cells(&r, &c, &[l], &k, "probe") {
                eprintln!("probe row {} x {} @ {}: {} {}", x.loc, x.kind, x.entry, x.res.text(), x.note);
            }
            eprintln!("probe cell {:.1}s", t.elapsed().as_secs_f32());
        }
    }
}
