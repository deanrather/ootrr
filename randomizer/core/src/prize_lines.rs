use std::collections::BTreeSet as BS;

use crate::dungeon_text::is_english;
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt};
use crate::prize_ammo::{self, Fork};
use crate::prize_fish::Swap;
use crate::prize_games::{self, Line, Named};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::staging::Out;

const GORON: &str = "EventFlowMsg/Npc_Goron_004_Child.msbt";
const ELDER: &str = "EventFlowMsg/SubEvent_ForestStage.msbt";
const SHEIK: &str = crate::npc_hints::SHEIK_FILE;
const KOKIRI: &str = "EventFlowMsg/Npc_Kokiri_006_Child.msbt";
const SIGNS: &str = "EventFlowMsg/SignboardWood.msbt";
const SCRUB: &str = "EventFlowMsg/Enemy_Event.msbt";
const DARUNIA: &str = "EventFlowMsg/Get_StoneOfFire.msbt";
const MEDIGORON: &str = "EventFlowMsg/Npc_Goron_Medigoron_Adult.msbt";

const GC_POT: &str = "GC Darunia Pot 3";
const SKULL: &str = "Deku Theater Skull Mask";
const TRUTH: &str = "Deku Theater Mask of Truth";
const TOOL: &str = "Graveyard Dampe Race Hookshot Chest";
const SWORD: &str = "KF Kokiri Sword Chest";
const GROTTO: &str = "HF Deku Scrub Grotto";
const JOY: &str = "GC Darunias Joy";
const MEDI: &str = "GC Medigoron";
const MIDO: [&str; 4] = ["KF Midos Top Left Chest", "KF Midos Top Right Chest", "KF Midos Bottom Left Chest", "KF Midos Bottom Right Chest"];
const MIDO_SIGN: &str = "KokiriForest_021";

const VAGUE: &str = "something useful";

#[derive(Clone, Copy, PartialEq)]
enum Ammo {
    Named,
    Asked(&'static [&'static str]),
    Vague,
}

struct Say {
    loc: &'static str,
    file: &'static str,
    ammo: Ammo,
    after: &'static [&'static str],
    lines: &'static [(&'static str, &'static str)],
}

const SAYS: [Say; 8] = [
    Say { loc: GC_POT, file: GORON, ammo: Ammo::Named, after: &["Talk_52"], lines: &[
        ("Talk_04", "And I've got %1 hidden around here...{5.0} You never know when that'll come in handy."),
        ("Talk_52", "That's where I hid %1."),
        ("Near_03", "My secret hidin' place..."),
    ] },
    Say { loc: SKULL, file: ELDER, ammo: Ammo::Asked(&["LostWood_ScrubForestStageElder_SkullMaskFirst"]), after: &["Talk_01"], lines: &[("Talk_01", "According to the youngsters...{5.1}your face is truly divine.|Please accept this as an offering:{5.0} %1.")] },
    Say { loc: TRUTH, file: ELDER, ammo: Ammo::Asked(&["LostWood_ScrubForestStageElder_TrueMaskFirst"]), after: &["Talk_02"], lines: &[("Talk_02", "According to the youngsters...{5.1}you have a truly frightening face.|I've got %1 for you,{5.0} so, please, spare me!")] },
    Say { loc: SWORD, file: KOKIRI, ammo: Ammo::Asked(&["Npc_Kokiri_006_Child"]), after: &[], lines: &[
        ("Talk_21", "You've heard that something's {0.3:0000}hidden{0.3:ffff} somewhere in Kokiri Forest,{5.0} right?|Well, the thing is..."),
        ("Talk_21_2", "I think %1 might be {0.3:0000}hidden on the other side of this passage{0.3:ffff}!"),
        ("Talk_23", "Is that what I think it is?{5.1} Could it be the sword you found?!|Excellent work!{5.1} I'm not surprised, given you're MY apprentice.|Now I can show you a {0.3:0000}special move {0.3:ffff}to use with your sword!"),
        ("Talk_24", "What's going on, Link? {5.1}It can't be...{5.0} No way!|On your back, that must be...{5.1}the sword you found!|{3.0:000000}If you're here with a sword, it can only mean one thing."),
        ("Talk_75", "If you find a sword, I'll be able to teach you the {0.3:0000}special move{0.3:ffff}!"),
    ] },
    Say { loc: SWORD, file: SIGNS, ammo: Ammo::Vague, after: &[], lines: &[("KokiriForest_014", "Kokiri Trial|To obtain %1, overcome the big rock with wisdom and courage!")] },
    Say { loc: GROTTO, file: SCRUB, ammo: Ammo::Vague, after: &["Enemy_Scrub_Business_Secret_07", "Enemy_Scrub_Business_Secret_10", "Enemy_Scrub_Business_Secret_11"], lines: &[
        ("Enemy_Scrub_Business_Secret_07", "Or...{5.0}take a look at what I don't got.{5.1} I'm completely out of things to sell.|I had %1 that I just couldn't sell, but a little fairy bought me out recently.|That was the last of my stock. {5.0}Sorry to disappoint you."),
        ("Enemy_Scrub_Business_Secret_10", "I couldn't sell %1 for ages, but a little fairy finally bought me out.|So I don't have anything else to sell you..."),
        ("Enemy_Scrub_Business_Secret_11", "Hey...{5.0}I know your face. You're the customer from before.|You can bug me as much as you want, but it won't change a thing.|I was stuck with %1 until a fairy bought me out, so I don't have anything left for ya."),
    ] },
    Say { loc: JOY, file: DARUNIA, ammo: Ammo::Asked(&["Get_StoneOfFire"]), after: &["DodongoCavernOpne_Talk_01"], lines: &[("DodongoCavernOpne_Talk_01", "Make good use of %1!|Come back after you've dealt with the beast in {0.3:0000}Dodongo Cavern{0.3:ffff}!")] },
    Say { loc: MEDI, file: MEDIGORON, ammo: Ammo::Vague, after: &["Talk_06", "Talk_07"], lines: &[
        ("Talk_01", "Interested in %1?{5.1} Take a good look, goro!"),
        ("Talk_09", "How about %1?{5.1} Take a good look, goro!"),
        ("Talk_02", "Wanna buy from me?{5.0} You can have %1 for {0.3:0000}{2.12:100053696d706c6553686f705f5072696365ffff} rupees{0.3:ffff}."),
        ("Talk_03", "Knife broke?{5.1} Guess it really was brittle...|I've got no more o' those,{5.0} but there's %1, sooo..."),
        ("Talk_06", "Let the world witness your purchase!"),
        ("Talk_07", "Thanks for buyin' from me, goro!|That was all I had to sell."),
        ("Talk_17", "This is Medigoron Masterworks.{5.1} If you're lookin' for %1,{5.0} you're in the right place."),
        ("Talk_18", "Hey, I can't mend that broken knife, but I can sell you %1!"),
    ] },
];

const fn swap(key: &'static str, from: &'static str, to: &'static str) -> Swap {
    Swap { key, from, to }
}

const ASIDE: [Swap; 5] = [
    swap("Talk_00", "To start, {5.0}you should make your way to\n{0.3:0000}Kakariko Village{0.3:ffff}.", "To start, {5.0}you will need a certain {0.3:0000}tool{0.3:ffff}."),
    swap("Talk_00", "Somewhere {0.3:0000}hidden{0.3:ffff} in the village{0.3:0000} lies a tool{0.3:ffff}\nguarded by the Sheikah for generations.", "It was guarded by the Sheikah for generations,\nbut where it lies {0.3:0000}hidden{0.3:ffff} now, I cannot say."),
    swap("Talk_01", "There may be someone in {0.3:0000}Kakariko Village {0.3:ffff}who\nknows about the {0.3:0000}tool {0.3:ffff}that has been guarded by\nthe Sheikah.", "Somewhere in this land lies the {0.3:0000}tool {0.3:ffff}that was\nonce guarded by the Sheikah."),
    swap("Talk_02", "you must first go\nto {0.3:0000}Kakariko Village{0.3:ffff}.{0.4}Once there, look for the", "you must first\nset out across Hyrule.{0.4}Wherever you go, seek the"),
    swap("Talk_03", "You must go to {0.3:0000}Kakariko Village{0.3:ffff} to find it.", "You must search all of Hyrule to find it."),
];

fn moved<'a>(d: &Data, seed: &'a SeedFile, loc: &str) -> Option<&'a String> {
    seed.placements.get(loc).filter(|i| d.vanilla_of(loc) != Some(i.as_str()))
}

fn disguise<'a>(seed: &'a SeedFile, loc: &str) -> Option<&'a String> {
    let drop: &String = seed.drops.get(loc).filter(|_| seed.cold.contains(loc))?;
    seed.named.get(drop).or_else(|| seed.kits.get(drop))
}

fn told(d: &Data, loc: &str, item: &str, ammo: Ammo) -> Named {
    let mut n: Named = prize_games::named(d, loc, item);
    if ammo == Ammo::Vague && n.bags.is_some() {
        n.phrase = VAGUE.to_string();
    }
    if !matches!(ammo, Ammo::Asked(_)) {
        n.bags = None;
    }
    n
}

fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

const MIDO_HIDDEN: &str = "Help yourself to what's in the treasure chests. You're welcome!|\u{2014}Mido, Boss of the Kokiri";

fn mido(d: &Data, seed: &SeedFile, reveal: bool) -> Option<Line> {
    if !reveal {
        return MIDO.iter().any(|l| seed.placements.contains_key(*l)).then(|| prize_games::line(SIGNS, MIDO_SIGN, MIDO_HIDDEN, &[]));
    }
    if MIDO.iter().all(|l| moved(d, seed, l).is_none_or(|i| i.starts_with("Rupee"))) {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for l in MIDO {
        let item: String = seed.placements.get(l).cloned().or_else(|| d.vanilla_of(l).map(|x| x.to_string()))?;
        let name: String = told(d, l, &item, Ammo::Vague).phrase;
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Some(prize_games::line(SIGNS, MIDO_SIGN, &format!("Help yourself to {} in the treasure chests. You're welcome!|\u{2014}Mido, Boss of the Kokiri", listed(&names)), &[]))
}

pub fn lines(d: &Data, seed: &SeedFile, reveal: bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for s in &SAYS {
        let item: Option<&String> = moved(d, seed, s.loc);
        let named = |i: &String| [told(d, s.loc, disguise(seed, s.loc).unwrap_or(i), s.ammo)];
        if reveal {
            if let Some(i) = item {
                let n: [Named; 1] = named(i);
                out.extend(s.lines.iter().map(|(key, text)| prize_games::line(s.file, key, text, &n)));
            }
            continue;
        }
        if !seed.placements.contains_key(s.loc) {
            continue;
        }
        for (key, text) in s.lines {
            if !s.after.contains(key) {
                out.push(prize_games::line(s.file, key, text, &[prize_games::mystery()]));
            } else if let Some(i) = item {
                out.push(prize_games::line(s.file, key, text, &named(i)));
            }
        }
    }
    out.extend(mido(d, seed, reveal));
    out
}

fn swaps(d: &Data, seed: &SeedFile) -> &'static [Swap] {
    if moved(d, seed, TOOL).is_some() { &ASIDE } else { &[] }
}

pub fn text_file(raw: &[u8], lines: &[Line], swaps: &[Swap]) -> Res<Vec<u8>> {
    let out: Vec<u8> = crate::prize_text::text_file(raw, &[], lines, &[])?;
    if swaps.is_empty() {
        return Ok(out);
    }
    let mut es: Vec<sarc::Entry> = sarc::parse(&out)?;
    let e: &sarc::Entry = sarc::get(&es, SHEIK).ok_or_else(|| E::Msg(format!("the language archive has no {SHEIK}")))?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    for s in swaps {
        let t: Vec<msbt::Tok> = crate::prize_text::swapped(&m.text(s.key)?, s)?;
        m.put_tokens(s.key, &t)?;
    }
    sarc::set(&mut es, SHEIK, m.write()?);
    sarc::write(&es)
}

pub fn stage_text(rf: &mut Romfs, d: &Data, seed: &SeedFile, reveal: bool, more: &mut Vec<Out>) -> Res<()> {
    let ls: Vec<Line> = lines(d, seed, reveal);
    let sw: &[Swap] = swaps(d, seed);
    if ls.is_empty() && sw.is_empty() {
        return Ok(());
    }
    let forks: Vec<Fork> = prize_ammo::forks(&[], &ls);
    for l in crate::hints::languages(rf)? {
        if is_english(&l) {
            crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| text_file(raw, &ls, sw))?;
        } else if !forks.is_empty() {
            crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| prize_ammo::copies(raw, &forks))?;
        }
    }
    Ok(())
}

pub fn asking(d: &Data, seed: &SeedFile, reveal: bool) -> Vec<(&'static str, Vec<Fork>)> {
    let forks: Vec<Fork> = prize_ammo::forks(&[], &lines(d, seed, reveal));
    let mut out: Vec<(&'static str, Vec<Fork>)> = Vec::new();
    for s in &SAYS {
        let Ammo::Asked(flows) = s.ammo else {
            continue;
        };
        let keys: BS<&str> = s.lines.iter().map(|l| l.0).collect();
        let mine: Vec<Fork> = forks.iter().filter(|x| x.file == s.file && keys.contains(x.key)).cloned().collect();
        if !mine.is_empty() {
            out.extend(flows.iter().map(|f| (*f, mine.clone())));
        }
    }
    out
}

pub fn stage_flows(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path, d: &Data, seed: &SeedFile, reveal: bool) -> Res<()> {
    for (flow, mine) in asking(d, seed, reveal) {
        let refs: Vec<&Fork> = mine.iter().collect();
        crate::story_skip::stage_late(rf, late, work, flow, |b| prize_ammo::patch(b, &refs))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::Bf;
    use crate::npc_hints::{visible, LINES, PAGE, WIDTH};
    use std::path::{Path as P, PathBuf as PB};

    const ITEM: &str = "Lens of Truth";

    fn romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn data() -> Data {
        Data::load().unwrap()
    }

    fn seed(p: &[(&str, &str)]) -> SeedFile {
        SeedFile::new("s", &crate::settings::Settings::default(), "g", p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()).unwrap()
    }

    fn markup(raw: &[u8], file: &str, key: &str) -> String {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        msbt::to_markup(&msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap().text(key).unwrap())
    }

    fn plain(t: &str) -> String {
        let mut out: String = String::new();
        let mut code: bool = false;
        for c in t.replace(PAGE, " ").chars() {
            match c {
                '{' => code = true,
                '}' => code = false,
                _ if !code => out.push(if c == '\n' { ' ' } else { c }),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<&str>>().join(" ")
    }

    fn fits(t: &str, wide: usize) -> bool {
        t.split(PAGE).all(|p| p.split('\n').count() <= LINES && p.split('\n').all(|l| visible(l) <= wide))
    }

    fn built(rf: &mut Romfs, s: &SeedFile, lang: &str) -> Vec<u8> {
        let mut more: Vec<Out> = Vec::new();
        crate::prize_text::stage_text(rf, &data(), true, true, false, s, &mut more).unwrap();
        match more.iter().find(|o| o.path == lang) {
            Some(o) => rf.zs.decompress(&o.z).unwrap(),
            None => rf.read_zs(lang).unwrap(),
        }
    }

    fn check(at: &[(&str, &str)], file: &str, keys: &[&str], gone: &[&str], named: &[&str], word: &str) {
        let Some(mut rf) = romfs() else {
            return;
        };
        let table: BS<&str> = LABELS
            .iter()
            .filter(|(f, k)| *f == file && (SAYS.iter().any(|s| s.file == file && at.iter().any(|(l, _)| *l == s.loc) && s.lines.iter().any(|x| x.0 == *k)) || (*k == MIDO_SIGN && at.iter().any(|(l, _)| MIDO.contains(l)))))
            .map(|x| x.1)
            .collect();
        assert!(table.iter().all(|k| keys.contains(k)), "{file} the table says more than the test checks");
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let home: Vec<(&str, String)> = at.iter().map(|(a, _)| (*a, data().vanilla_of(a).unwrap().to_string())).collect();
            for s in [seed(&[]), seed(&home.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<(&str, &str)>>())] {
                let same: Vec<u8> = built(&mut rf, &s, &l);
                for key in keys {
                    assert_eq!(markup(&same, file, key), markup(&raw, file, key), "{l} {key} changed while the item is at home");
                }
            }
            let out: Vec<u8> = built(&mut rf, &seed(at), &l);
            let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
            for (key, _) in msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap().names() {
                let (new, old): (String, String) = (markup(&out, file, key), markup(&raw, file, key));
                if !keys.contains(&key) {
                    assert_eq!(new, old, "{l} {file} {key}");
                    continue;
                }
                println!("LINE {l} {file} {key}: {} => {}", plain(&old), new.replace('\n', " / "));
                assert_ne!(new, old, "{l} {key}");
                assert!(fits(&new, if file == SHEIK { 54 } else { WIDTH }), "{l} {key} {new}");
                assert!(gone.iter().all(|g| !plain(&new).to_lowercase().contains(&g.to_lowercase())), "{l} {key} {new}");
                assert_eq!(plain(&new).contains(word), named.contains(&key), "{l} {key} {new}");
                let lead: String = crate::npc_hints::lead_codes(&old);
                assert!(new.starts_with(&lead), "{l} {key} lost its voice: {new}");
            }
            seen += 1;
        }
        assert!(seen > 0);
    }

    #[test]
    fn goron_city_pot_hider() {
        check(&[(GC_POT, ITEM)], GORON, &["Talk_04", "Talk_52", "Near_03"], &["stick"], &["Talk_04", "Talk_52"], ITEM);
        check(&[(GC_POT, "Bombs (5)")], GORON, &["Talk_04", "Talk_52", "Near_03"], &["stick"], &["Talk_04", "Talk_52"], "5 Bombs");
    }

    #[test]
    fn theater_elder() {
        check(&[(SKULL, ITEM)], ELDER, &["Talk_01"], &["bag", "deku"], &["Talk_01"], ITEM);
        check(&[(TRUTH, ITEM)], ELDER, &["Talk_02"], &["bag", "deku"], &["Talk_02"], ITEM);
    }

    #[test]
    fn sheik_in_the_adult_market() {
        check(&[(TOOL, ITEM)], SHEIK, &["Talk_00", "Talk_01", "Talk_02", "Talk_03"], &["kakariko", "village", "elsewhere"], &[], ITEM);
    }

    #[test]
    fn sheik_keeps_a_hint_added_before() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = data();
        let s: SeedFile = seed(&[(TOOL, ITEM), ("KF Kokiri Sword Chest", "Light Arrows")]);
        let o: crate::npc_hints::Opts = crate::npc_hints::Opts { on: [crate::npc_hints::Kind::Sheik].into() };
        let es: Vec<crate::npc_hints::Edit> = crate::npc_hints::edits(&d, &s, &o);
        let l: String = crate::hints::languages(&rf).unwrap().into_iter().find(|l| is_english(l)).unwrap();
        let hinted: Vec<u8> = crate::npc_hints::apply(&rf.read_zs(&l).unwrap(), &es).unwrap();
        let out: Vec<u8> = text_file(&hinted, &lines(&d, &s, true), swaps(&d, &s)).unwrap();
        for key in ["Talk_00", "Talk_01", "Talk_02", "Talk_03"] {
            let t: String = plain(&markup(&out, SHEIK, key));
            assert!(t.contains("Light Arrows") && !t.contains("Kakariko"), "{key} {t}");
        }
    }

    #[test]
    fn kokiri_fighter_at_the_passage() {
        let keys: [&str; 5] = ["Talk_21", "Talk_21_2", "Talk_23", "Talk_24", "Talk_75"];
        check(&[(SWORD, ITEM)], KOKIRI, &keys, &["hidden sword", "hidden back", "that sword", "find that"], &["Talk_21_2"], ITEM);
        let Some(mut rf) = romfs() else {
            return;
        };
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let out: Vec<u8> = built(&mut rf, &seed(&[(SWORD, ITEM)]), &l);
            assert!(markup(&out, KOKIRI, "Talk_24").contains("{3.0:000000}"), "{l}");
        }
    }

    #[test]
    fn sword_trial_sign() {
        check(&[(SWORD, ITEM)], SIGNS, &["KokiriForest_014"], &["sword"], &["KokiriForest_014"], ITEM);
        check(&[(SWORD, "Bombs (5)")], SIGNS, &["KokiriForest_014"], &["sword", "bombs"], &["KokiriForest_014"], VAGUE);
    }

    #[test]
    fn mido_s_chest_sign() {
        check(&[(MIDO[0], ITEM)], SIGNS, &[MIDO_SIGN], &["the rupees"], &[MIDO_SIGN], ITEM);
        let long: [(&str, &str); 4] = [(MIDO[0], "Small Key (Gerudo Training Ground)"), (MIDO[1], "Boss Key (Spirit Temple)"), (MIDO[2], "Map (Bottom of the Well)"), (MIDO[3], "Piece of Heart (Treasure Chest Game)")];
        check(&long, SIGNS, &[MIDO_SIGN], &["rupees"], &[MIDO_SIGN], "the Boss Key for the Spirit Temple");
        assert!(mido(&data(), &seed(&[(MIDO[0], "Rupees (20)"), (MIDO[1], "Rupees (5)")]), true).is_none());
        let two: Line = mido(&data(), &seed(&[(MIDO[0], "Bombs (5)"), (MIDO[1], "Arrows (30)")]), true).unwrap();
        assert_eq!(two.body.matches(VAGUE).count(), 1, "{}", two.body);
    }

    #[test]
    fn password_scrub_after_the_sale() {
        let keys: [&str; 3] = ["Enemy_Scrub_Business_Secret_07", "Enemy_Scrub_Business_Secret_10", "Enemy_Scrub_Business_Secret_11"];
        check(&[(GROTTO, ITEM)], SCRUB, &keys, &["piece of heart"], &keys, ITEM);
    }

    #[test]
    fn darunia_after_the_song() {
        let key: &str = "DodongoCavernOpne_Talk_01";
        check(&[(JOY, ITEM)], DARUNIA, &[key], &["bracelet", "bomb flowers"], &[key], ITEM);
    }

    #[test]
    fn medigoron_s_wares() {
        let keys: [&str; 8] = ["Talk_01", "Talk_02", "Talk_03", "Talk_06", "Talk_07", "Talk_09", "Talk_17", "Talk_18"];
        let named: [&str; 6] = ["Talk_01", "Talk_02", "Talk_03", "Talk_09", "Talk_17", "Talk_18"];
        check(&[(MEDI, ITEM)], MEDIGORON, &keys, &["my knives", "a new one", "blade", "plenty", "my masterwork"], &named, ITEM);
        let Some(mut rf) = romfs() else {
            return;
        };
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| is_english(l)) {
            let code = |t: &str| t.split('{').find(|x| x.starts_with("2.12:")).and_then(|x| x.split('}').next()).map(|x| x.to_string());
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let was: Option<String> = code(&markup(&raw, MEDIGORON, "Talk_02"));
            let now: Option<String> = code(&markup(&built(&mut rf, &seed(&[(MEDI, ITEM)]), &l), MEDIGORON, "Talk_02"));
            assert!(was.is_some());
            assert_eq!(now, was, "{l}");
        }
    }

    const LABELS: [(&str, &str); 24] = [
        (GORON, "Talk_04"), (GORON, "Talk_52"), (GORON, "Near_03"),
        (ELDER, "Talk_01"), (ELDER, "Talk_02"),
        (KOKIRI, "Talk_21"), (KOKIRI, "Talk_21_2"), (KOKIRI, "Talk_23"), (KOKIRI, "Talk_24"), (KOKIRI, "Talk_75"),
        (SIGNS, "KokiriForest_014"), (SIGNS, MIDO_SIGN),
        (SCRUB, "Enemy_Scrub_Business_Secret_07"), (SCRUB, "Enemy_Scrub_Business_Secret_10"), (SCRUB, "Enemy_Scrub_Business_Secret_11"),
        (DARUNIA, "DodongoCavernOpne_Talk_01"),
        (MEDIGORON, "Talk_01"), (MEDIGORON, "Talk_02"), (MEDIGORON, "Talk_03"), (MEDIGORON, "Talk_06"), (MEDIGORON, "Talk_07"), (MEDIGORON, "Talk_09"), (MEDIGORON, "Talk_17"), (MEDIGORON, "Talk_18"),
    ];

    #[test]
    fn every_place_is_real_and_every_line_has_its_own_test() {
        let d: Data = data();
        for l in SAYS.iter().map(|s| s.loc).chain(MIDO).chain([TOOL]) {
            assert!(d.vanilla_of(l).is_some(), "{l}");
            assert!(d.cat.by_name(l).is_some() || d.flow.by_name(l).is_some() || d.pots.get(l).is_some(), "{l}");
        }
        let table: BS<(&str, &str)> = SAYS.iter().flat_map(|s| s.lines.iter().map(|x| (s.file, x.0))).chain([(SIGNS, MIDO_SIGN)]).collect();
        let tested: BS<(&str, &str)> = LABELS.iter().copied().collect();
        assert_eq!(table, tested);
        assert_eq!(ASIDE.iter().map(|s| s.key).collect::<BS<&str>>(), ["Talk_00", "Talk_01", "Talk_02", "Talk_03"].into());
    }

    #[test]
    fn an_ice_trap_is_never_named_in_any_line() {
        let d: Data = data();
        let mut held: usize = 0;
        let mut apart: usize = 0;
        for loc in SAYS.iter().map(|s| s.loc).chain(MIDO) {
            if !crate::frost::can_hold(&d, loc) {
                continue;
            }
            let bare: SeedFile = seed(&[(loc, crate::frost::TRAP)]);
            let bare_said: Vec<String> = lines(&d, &bare, true).into_iter().map(|l| l.body).collect();
            assert!(!bare_said.is_empty(), "{loc}");
            let (out, traps): (SeedFile, Vec<crate::frost::Trap>) = crate::frost::prepare(&bare).unwrap();
            let t: &crate::frost::Trap = traps.iter().find(|t| t.loc == loc).unwrap();
            let said: Vec<Line> = lines(&d, &out, true);
            assert!(!said.is_empty(), "{loc}");
            for l in &said {
                assert!(!l.body.contains(crate::frost::TRAP) && l.short.iter().all(|s| !s.contains(crate::frost::TRAP)), "{loc} {} {}", l.key, l.body);
            }
            let looked: Vec<String> = lines(&d, &seed(&[(loc, t.look.as_str())]), true).into_iter().map(|l| l.body).collect();
            let got: Vec<String> = said.into_iter().map(|l| l.body).collect();
            assert_eq!(got, looked, "{loc} does not name the disguise");
            apart += usize::from(got != bare_said);
            held += 1;
        }
        assert!(held >= 2 && apart >= 1, "{held} {apart}");
        for loc in [GC_POT, MIDO[0]] {
            assert!(crate::frost::can_hold(&d, loc), "{loc}");
        }
    }

    #[test]
    fn a_progressive_item_is_named_as_the_progressive_item() {
        let d: Data = data();
        let said: Vec<Line> = lines(&d, &seed(&[(GC_POT, "Progressive Hookshot")]), true);
        assert_eq!(said.len(), 3);
        for l in said.iter().filter(|l| l.key != "Near_03") {
            assert!(l.body.contains("a Progressive Hookshot"), "{}", l.body);
        }
    }

    #[test]
    fn by_default_the_pot_goron_hides_the_item_until_the_pot_is_smashed() {
        let d: Data = data();
        let s: SeedFile = seed(&[(GC_POT, "Progressive Hookshot")]);
        let said: Vec<Line> = lines(&d, &s, false);
        let body = |k: &str| said.iter().find(|l| l.key == k).map(|l| l.body.clone());
        assert!(body("Talk_04").unwrap().contains("a mystery item") && !body("Talk_04").unwrap().contains("Hookshot"));
        assert!(body("Talk_52").unwrap().contains("a Progressive Hookshot") && !body("Talk_52").unwrap().contains("mystery"));
        assert!(said.iter().all(|l| l.key == "Near_03" || l.key == "Talk_04" || l.key == "Talk_52"));
        let told: Vec<Line> = lines(&d, &s, true);
        assert!(told.iter().find(|l| l.key == "Talk_04").unwrap().body.contains("a Progressive Hookshot"));
    }

    #[test]
    fn medigoron_s_offers_are_a_mystery_by_default_and_named_with_reveal() {
        let d: Data = data();
        let s: SeedFile = seed(&[(MEDI, ITEM)]);
        let said: Vec<Line> = lines(&d, &s, false);
        let before: [&str; 6] = ["Talk_01", "Talk_02", "Talk_03", "Talk_09", "Talk_17", "Talk_18"];
        for k in before {
            let l: &Line = said.iter().find(|l| l.file == MEDIGORON && l.key == k).unwrap();
            assert!(l.body.contains("mystery") && !l.body.contains("Lens"), "{k} {}", l.body);
        }
        assert!(said.iter().filter(|l| l.file == MEDIGORON).all(|l| !l.body.contains("Lens")));
        let told: Vec<Line> = lines(&d, &s, true);
        for k in before {
            assert!(told.iter().find(|l| l.file == MEDIGORON && l.key == k).unwrap().body.contains("Lens"), "{k}");
        }
    }

    #[test]
    fn the_signs_say_a_mystery_item() {
        let d: Data = data();
        let said: Vec<Line> = lines(&d, &seed(&[(SWORD, ITEM), (MIDO[0], ITEM)]), false);
        assert!(said.iter().filter(|l| l.file == SIGNS && l.key == "KokiriForest_014").all(|l| l.body.contains("mystery") && !l.body.contains("Lens")));
        let mido: &Line = said.iter().find(|l| l.key == MIDO_SIGN).unwrap();
        assert!(!mido.body.contains("Lens") && !mido.body.contains("rupees"), "{}", mido.body);
    }

    #[test]
    fn other_languages_keep_their_text() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let langs: Vec<String> = crate::hints::languages(&rf).unwrap().into_iter().filter(|l| !is_english(l)).collect();
        for l in langs {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let s: SeedFile = seed(&[(GC_POT, ITEM), (TOOL, ITEM), (MEDI, ITEM), (MIDO[0], ITEM)]);
            let out: Vec<u8> = built(&mut rf, &s, &l);
            for (file, key) in LABELS.iter().copied().chain(ASIDE.iter().map(|x| (SHEIK, x.key))) {
                assert_eq!(markup(&out, file, key), markup(&raw, file, key), "{l} {file} {key}");
            }
        }
    }

    #[test]
    fn open_forest_with_a_shuffled_sword_and_ammo_at_the_sword_chest() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let root: PB = ootrr_game::test_romfs::path();
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set("open_forest", crate::settings::Value::s("open")).unwrap();
        st.set(crate::slice::pick::SWORD, crate::settings::Value::Bool(true)).unwrap();
        st.set(crate::prize_text::SETTING, crate::settings::Value::Bool(true)).unwrap();
        st.set(crate::prize_text::REVEAL, crate::settings::Value::Bool(true)).unwrap();
        let o: crate::slice::GenOpts = crate::slice::GenOpts { plando: vec![crate::slice::plando::parse(&format!("{SWORD}=Bombs (5)")).unwrap()], ..Default::default() };
        let sf: SeedFile = crate::slice::generate::generate_data(&data(), &st, "prize lines forest", &o).unwrap().seed_file;
        assert_eq!(sf.placements[SWORD], "Bombs (5)");
        let load: PB = std::env::temp_dir().join(format!("ootrr_prize_forest_{}", std::process::id()));
        let out: PB = crate::slice::edit::build(&sf, &root, &load, "prize forest").unwrap().root.join("romfs");
        let flow: Vec<u8> = rf.zs.decompress(&std::fs::read(out.join("Event/EventFlow/Npc_Kokiri_006_Child.bfevfl.zs")).unwrap()).unwrap();
        let b: Bf = Bf::parse(&flow).unwrap();
        let want: String = prize_ammo::message(KOKIRI, &prize_ammo::short_key("Talk_21_2", 1));
        let says: bool = b.flows[0].events.iter().any(|e| e.kind.params().is_some_and(|c| c.items.iter().any(|(_, v)| *v == crate::bfevfl::Val::Str(want.clone()))));
        assert!(says, "the sword Kokiri never says {want}");
        let l: String = crate::hints::languages(&rf).unwrap().into_iter().find(|l| is_english(l)).unwrap();
        let raw: Vec<u8> = match std::fs::read(out.join(&l)) {
            Ok(z) => rf.zs.decompress(&z).unwrap(),
            Err(_) => rf.read_zs(&l).unwrap(),
        };
        let t: String = plain(&markup(&raw, KOKIRI, "Talk_21_2"));
        assert!(t.to_lowercase().contains("5 bombs"), "{t}");
        let _ = std::fs::remove_dir_all(&load);
    }

    #[test]
    fn ammo_at_a_spot_that_hands_it_over_is_asked_about_in_its_flow() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = data();
        let all: Vec<(&str, &str)> = SAYS.iter().map(|s| (s.loc, "Bombs (10)")).collect();
        let s: SeedFile = seed(&all);
        let asks: Vec<(&str, Vec<Fork>)> = asking(&d, &s, true);
        assert_eq!(asks.iter().map(|a| (a.0, a.1.iter().map(|f| f.key).collect::<Vec<&str>>())).collect::<Vec<(&str, Vec<&str>)>>(), vec![
            ("LostWood_ScrubForestStageElder_SkullMaskFirst", vec!["Talk_01"]),
            ("LostWood_ScrubForestStageElder_TrueMaskFirst", vec!["Talk_02"]),
            ("Npc_Kokiri_006_Child", vec!["Talk_21_2"]),
            ("Get_StoneOfFire", vec!["DodongoCavernOpne_Talk_01"]),
        ]);
        let mut late: Vec<Out> = Vec::new();
        prize_ammo::stage(&mut rf, &mut late, P::new("no such folder"), &d, &s, false, true).unwrap();
        for (flow, forks) in &asks {
            let o: &Out = late.iter().find(|o| o.path == format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap();
            let b: Bf = Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            for x in forks {
                let want: String = prize_ammo::message(x.file, &prize_ammo::short_key(x.key, 1));
                let says: bool = b.flows[0].events.iter().any(|e| e.kind.params().is_some_and(|c| c.items.iter().any(|(_, v)| *v == crate::bfevfl::Val::Str(want.clone()))));
                assert!(says, "{flow} never says {want}");
            }
        }
        for l in crate::hints::languages(&rf).unwrap() {
            let out: Vec<u8> = built(&mut rf, &s, &l);
            for x in asks.iter().flat_map(|a| &a.1) {
                let short: String = markup(&out, x.file, &prize_ammo::short_key(x.key, 1));
                assert_eq!(plain(&short).contains(prize_ammo::SHORT), is_english(&l), "{l} {short}");
            }
        }
        assert!(asking(&d, &seed(&[(SKULL, ITEM)]), true).is_empty());
    }

    #[test]
    fn a_build_says_the_new_lines_only_with_the_setting_on() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let root: PB = ootrr_game::test_romfs::path();
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set("shuffle_pots", crate::settings::Value::s("all")).unwrap();
        st.set(crate::prize_text::SETTING, crate::settings::Value::Bool(true)).unwrap();
        let o: crate::slice::GenOpts = crate::slice::GenOpts { plando: vec![crate::slice::plando::parse(&format!("{GC_POT}=Rupees (20)")).unwrap()], ..Default::default() };
        let mut sf: SeedFile = crate::slice::generate::generate_data(&data(), &st, "prize lines", &o).unwrap().seed_file;
        assert_eq!(sf.placements[GC_POT], "Rupees (20)");
        let l: String = crate::hints::languages(&rf).unwrap().into_iter().find(|l| is_english(l)).unwrap();
        for on in [true, false] {
            st.set(crate::prize_text::SETTING, crate::settings::Value::Bool(on)).unwrap();
            sf.settings_string = st.encode().unwrap();
            let load: PB = std::env::temp_dir().join(format!("ootrr_prize_lines_{on}_{}", std::process::id()));
            let out: PB = crate::slice::edit::build(&sf, &root, &load, "prize lines").unwrap().root.join("romfs");
            let raw: Vec<u8> = match std::fs::read(out.join(&l)) {
                Ok(z) => rf.zs.decompress(&z).unwrap(),
                Err(_) => rf.read_zs(&l).unwrap(),
            };
            let t: String = plain(&markup(&raw, GORON, "Talk_52"));
            assert_eq!(t.contains("20 rupees"), on, "{t}");
            assert_eq!(t.contains("stick"), !on, "{t}");
            let _ = std::fs::remove_dir_all(&load);
        }
    }
}
