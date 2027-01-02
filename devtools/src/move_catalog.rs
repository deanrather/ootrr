use std::collections::{BTreeMap as BM, BTreeSet as BS};

use ootrr_core::bfres;
use ootrr_core::byml::{Byml, Node};
use ootrr_core::difficulty::elink::{self, Link, Param};
use ootrr_core::difficulty::fx::{ASSET_NAME, BONE, RUNTIME_NAME};
use ootrr_core::error::{Error as E, Res};
use ootrr_core::fight::view::split_words;
use ootrr_core::json::Json;
use ootrr_web::error::{Fail, Hr};

use crate::bin::u32_at;
use crate::check_actor as ca;
use crate::files::Files;
use crate::human;
use crate::library::Library;

pub const INFO: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
const MAX_DONORS: usize = 16;
const DEFAULT_DONORS: [&str; 14] = [
    "Enemy_Biri",
    "Enemy_Bari",
    "Enemy_Bubble_Red",
    "Enemy_Bubble_Blue",
    "Enemy_Bubble_Green",
    "Enemy_Bubble_White",
    "Enemy_Anubis",
    "Enemy_Beamos",
    "Enemy_DarkLink",
    "Enemy_Amos",
    "Enemy_DeadHand",
    "Enemy_Dekubaba",
    "Enemy_BabyDodongo",
    "Enemy_Spike",
];

const BUNDLE_END: &str = ".Nin_Ounce_NVN2.vsetb.byml.zs";
const ALIGNED_BIN: u8 = 0xA2;
const NULL: u8 = 0xFF;
const AS_VERSION: usize = 0x41B;
const AS_COUNT: usize = 0x0C;
const AS_POOL: usize = 0x3C;
const AS_ROWS: usize = 0x80;
const AS_ROW: usize = 0x30;
const AS_MAX: usize = 8192;
const LIVE_STRIDE: usize = 4;
const LIVE_READ: usize = 2;

const ICE: [&str; 6] = ["ice", "freeze", "frozen", "snow", "blizzard", "cold"];
const ELECTRIC: [&str; 5] = ["electric", "electricity", "elec", "thunder", "lightning"];
const FIRE: [&str; 9] = ["fire", "flame", "burn", "burning", "lava", "magma", "ember", "heat", "blaze"];
const DARK: [&str; 6] = ["dark", "shadow", "miasma", "malice", "curse", "phantom"];
const HOLY: [&str; 7] = ["holy", "heal", "healing", "fairy", "sacred", "triforce", "bless"];
const SHOCK: [&str; 7] = ["shockwave", "shock", "wave", "impact", "explosion", "blast", "quake"];
const LAMPS: [&str; 8] = ["point", "spot", "body", "mouth", "eye", "rim", "sun", "moon"];
const FAMILIES: [[&str; 2]; 2] = [["biri", "attack"], ["bari", "attack"]];

fn words(name: &str) -> Vec<String> {
    split_words(name).iter().map(|w| w.chars().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_lowercase()).collect::<String>()).filter(|w| !w.is_empty()).collect()
}

fn category(name: &str) -> &'static str {
    let w: Vec<String> = words(name);
    let any = |list: &[&str]| w.iter().any(|x| list.contains(&x.as_str()));
    let light: bool = w.iter().enumerate().any(|(i, x)| x == "light" && i.checked_sub(1).and_then(|k| w.get(k)).is_none_or(|p| !LAMPS.contains(&p.as_str())));
    let family: bool = FAMILIES.iter().any(|f| f.iter().all(|t| w.iter().any(|x| x == t)));
    if any(&ICE) {
        "ice"
    } else if any(&ELECTRIC) || family {
        "electric"
    } else if any(&FIRE) {
        "fire"
    } else if any(&DARK) {
        "dark"
    } else if any(&HOLY) || light {
        "holy"
    } else if any(&SHOCK) {
        "shockwave"
    } else {
        "misc"
    }
}

fn is_loop(name: &str) -> bool {
    words(name).iter().any(|w| w == "loop" || w == "lp")
}

fn at(b: &[u8], o: usize) -> Res<usize> {
    Ok(u32_at(b, o)? as usize)
}

fn as_commands(b: &[u8]) -> Res<Vec<String>> {
    if b.get(..4) != Some(b"ASB ".as_slice()) || at(b, 4)? != AS_VERSION {
        return Err(E::Format("asb: not a version 0x41b animation file"));
    }
    let (n, pool): (usize, usize) = (at(b, AS_COUNT)?, at(b, AS_POOL)?);
    if n > AS_MAX {
        return Err(E::Format("asb: too many commands"));
    }
    let mut out: Vec<String> = Vec::with_capacity(n);
    for i in 0..n {
        let from: usize = pool.saturating_add(at(b, AS_ROWS + AS_ROW * i)?);
        let tail: &[u8] = b.get(from..).ok_or(E::Format("asb: a name leaves the file"))?;
        let end: usize = tail.iter().position(|c| *c == 0).ok_or(E::Format("asb: a name has no end"))?;
        out.push(String::from_utf8_lossy(&tail[..end]).into_owned());
    }
    Ok(out)
}

fn live_states(rows: &[String]) -> Vec<String> {
    rows.iter().enumerate().filter(|(i, _)| i % LIVE_STRIDE < LIVE_READ).map(|(_, n)| n.clone()).collect()
}

fn hide_binaries(b: &mut [u8]) -> Res<()> {
    let root: usize = at(b, 12)?;
    let n: usize = at(b, root)? >> 8;
    for i in 0..n {
        let kind: &mut u8 = b.get_mut(root + 7 + 8 * i).ok_or(E::Format("effect bundle: the root map leaves the file"))?;
        if *kind == ALIGNED_BIN {
            *kind = NULL;
        }
    }
    Ok(())
}

fn effect_names(mut b: Vec<u8>) -> Res<Vec<String>> {
    if b.get(..2) != Some(b"YB".as_slice()) {
        return Err(E::Format("effect bundle: not a little-endian BYML file"));
    }
    hide_binaries(&mut b)?;
    texts(&Byml::view(&b)?, "Esets")
}

pub fn texts(n: &Node, key: &str) -> Res<Vec<String>> {
    let list: &[Node] = n.get(key).and_then(Node::as_arr).ok_or_else(|| E::Msg(format!("the effect file has no {key} list")))?;
    Ok(list.iter().filter_map(Node::as_str).map(str::to_string).collect())
}

fn sorted(v: impl IntoIterator<Item = String>) -> Vec<String> {
    v.into_iter().collect::<BS<String>>().into_iter().collect()
}

fn named(v: impl IntoIterator<Item = String>, label: impl Fn(&str) -> String) -> Json {
    Json::Arr(sorted(v).iter().map(|n| Json::obj().with("name", n.as_str().into()).with("label", label(n).as_str().into())).collect())
}

fn bundle_label(name: &str) -> String {
    human::effect_name(name, "")
}

fn effect(name: &str) -> Json {
    Json::obj().with("name", name.into()).with("label", bundle_label(name).as_str().into()).with("is_loop", is_loop(name).into()).with("category", category(name).into())
}

fn native_fx(l: &Link, user: &str, own: &str) -> Vec<Json> {
    let Some(u) = l.user(user) else {
        return Vec::new();
    };
    let mut rows: BS<(String, String, String)> = BS::new();
    for (i, call) in l.users[u].calls.iter().enumerate() {
        if call.asset() == elink::CONTAINER {
            continue;
        }
        let (Some(key), Some(p)): (Option<&str>, Option<&Param>) = (l.key(u, i), l.param_at(call.param_pos())) else {
            continue;
        };
        let text = |bit: u32| p.get(bit).and_then(|v| l.text(v)).filter(|t| !t.is_empty());
        if let Some(fx) = text(RUNTIME_NAME).or_else(|| text(ASSET_NAME)).filter(|t| !t.starts_with("@Blank")) {
            rows.insert((key.to_string(), fx.to_string(), text(BONE).unwrap_or("").to_string()));
        }
    }
    rows.into_iter()
        .map(|(key, fx, bone)| {
            let kind: &str = match category(&fx) {
                "misc" => category(&key),
                k => k,
            };
            let shown: &str = if key.is_ascii() { &key } else { &fx };
            Json::obj()
                .with("key", key.as_str().into())
                .with("label", human::effect_name(shown, own).as_str().into())
                .with("effect", fx.as_str().into())
                .with("effect_label", human::effect_name(&fx, own).as_str().into())
                .with("bone", bone.as_str().into())
                .with("bone_label", human::bone_name(&bone).as_str().into())
                .with("is_loop", is_loop(&fx).into())
                .with("category", kind.into())
        })
        .collect()
}

pub struct Refs {
    own: String,
    asb: Option<String>,
    user: String,
    model: Option<String>,
}

pub fn refs_of(lib: &mut Library, kind: &str) -> Res<Option<Refs>> {
    let (pack, comps, _): ca::Actor = match ca::actor(lib, kind, None)? {
        Ok(a) => a,
        Err(_) => return Ok(None),
    };
    let file = |k: &str| comps.get(k).and_then(|v| ca::norm_ref(v));
    let user: String = file("ELinkRef").and_then(|p| ca::merge_byml_chain(&pack, &p).get("UserName").and_then(Node::as_str).map(str::to_string)).unwrap_or_else(|| kind.to_string());
    let asb: Option<String> = file("ASRef").map(|p| format!("{p}.zs"));
    Ok(Some(Refs { own: kind.to_string(), asb, user, model: ca::model_file(lib, kind, None)?.ok() }))
}

struct Lists {
    enemies: Vec<String>,
    fixed: Json,
}

pub struct Store {
    fs: Files,
    lists: Option<Lists>,
    link: Option<Link>,
    kinds: BM<String, Json>,
    bundles: BM<String, Json>,
}

impl Store {
    pub fn new(fs: Files) -> Store {
        Store { fs, lists: None, link: None, kinds: BM::new(), bundles: BM::new() }
    }

    fn effects(&mut self, bundles: &[String]) -> Res<Json> {
        let mut all: BS<String> = BS::new();
        for b in bundles {
            all.extend(effect_names(self.fs.read_zs(&format!("Effect/{b}{BUNDLE_END}"))?)?);
        }
        Ok(Json::Arr(all.iter().map(|n| effect(n)).collect()))
    }

    fn file(&mut self, path: Option<&String>) -> Res<Option<Vec<u8>>> {
        let Some(z) = path.map(|p| self.fs.read_opt(p)).transpose()?.flatten() else {
            return Ok(None);
        };
        Ok(Some(self.fs.unpack(&z)?))
    }

    fn lists(&mut self) -> Res<&Lists> {
        if self.lists.is_none() {
            let info: Node = self.fs.view(INFO)?;
            let enemies: Vec<String> = sorted(texts(&info, "EsetbList")?.into_iter().filter(|n| n.starts_with("Enemy_")));
            let fixed: Json = self.effects(&texts(&info, "StaticEsetb")?)?;
            self.lists = Some(Lists { enemies, fixed });
        }
        self.lists.as_ref().ok_or(E::Format("move designer: no effect lists"))
    }

    pub fn donors(&mut self, asked: &[String]) -> Hr<Vec<String>> {
        let known: &[String] = &self.lists()?.enemies;
        let mut out: Vec<String> = Vec::new();
        for n in asked {
            if !known.contains(n) {
                return Err(Fail::bad(&format!("{n} is not an enemy effect bundle of the game")));
            }
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        if out.len() > MAX_DONORS {
            return Err(Fail::bad(&format!("choose at most {MAX_DONORS} donor bundles")));
        }
        Ok(out)
    }

    fn native(&mut self, kind: &str, r: &Refs) -> Res<Json> {
        let rows: Vec<String> = self.file(r.asb.as_ref())?.map(|b| as_commands(&b)).transpose()?.unwrap_or_default();
        let bones: Vec<String> = self.file(r.model.as_ref())?.map(|b| bfres::bones(&b)).transpose()?.unwrap_or_default().into_iter().map(|b| b.name).collect();
        if self.link.is_none() {
            self.link = Some(Link::parse(&self.fs.read_zs(elink::FILE)?)?);
        }
        let fx: Vec<Json> = self.link.as_ref().map(|l| native_fx(l, &r.user, &r.own)).unwrap_or_default();
        Ok(Json::obj()
            .with("kind", kind.into())
            .with("as_commands", named(rows.iter().cloned(), human::anim_name))
            .with("playable_states", named(live_states(&rows), human::anim_name))
            .with("native_fx", Json::Arr(fx))
            .with("bones", named(bones, human::bone_name)))
    }

    pub fn page(&mut self, kind: &str, refs: impl FnOnce() -> Hr<Option<Refs>>, bundles: Option<&str>) -> Hr<Json> {
        let page: Json = match self.kinds.get(kind) {
            Some(j) => j.clone(),
            None => {
                let r: Refs = refs()?.ok_or_else(|| Fail::new(404, &format!("the game has no actor pack for {kind}")))?;
                let j: Json = self.native(kind, &r)?;
                self.kinds.insert(kind.to_string(), j.clone());
                j
            }
        };
        let asked: Vec<String> = match bundles {
            Some(t) => t.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect(),
            None => DEFAULT_DONORS.iter().map(|n| n.to_string()).collect(),
        };
        let picked: Vec<String> = self.donors(&asked)?;
        let mut donors: Vec<Json> = Vec::with_capacity(picked.len());
        for n in &picked {
            if !self.bundles.contains_key(n) {
                let list: Json = self.effects(std::slice::from_ref(n))?;
                self.bundles.insert(n.clone(), list);
            }
            donors.push(Json::obj().with("bundle", n.as_str().into()).with("label", bundle_label(n).as_str().into()).with("effects", self.bundles.get(n).cloned().unwrap_or(Json::Null)));
        }
        let l: &Lists = self.lists()?;
        Ok(page.with("static_fx", l.fixed.clone()).with("donor_bundles", Json::Arr(donors)).with("default_donor_bundles", Json::strs(DEFAULT_DONORS)).with("all_enemy_bundles", named(l.enemies.iter().cloned(), bundle_label)))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;
    use std::time::Instant;

    use super::*;

    fn list<'a>(j: &'a Json, k: &str) -> &'a [Json] {
        j.get(k).and_then(Json::as_arr).unwrap()
    }

    fn strs(j: &Json, k: &str) -> Vec<String> {
        list(j, k).iter().map(|x| x.get("name").and_then(Json::as_str).unwrap().to_string()).collect()
    }

    fn label_of<'a>(j: &'a Json, k: &str, at: &str, name: &str) -> Option<&'a str> {
        list(j, k).iter().find(|x| x.get(at).and_then(Json::as_str) == Some(name))?.get("label")?.as_str()
    }

    fn opened() -> Option<(Library, Store)> {
        let g: PB = crate::fight::tests::game()?;
        let fs: Files = Files::open(&g, None).unwrap();
        let store: Store = Store::new(fs.fork().unwrap());
        Some((Library::open(fs, Vec::new()).unwrap(), store))
    }

    fn page(lib: &mut Library, s: &mut Store, kind: &str, bundles: Option<&str>) -> Hr<Json> {
        s.page(kind, || Ok(refs_of(lib, kind)?), bundles)
    }

    #[test]
    fn feat_effects_are_sorted_into_categories_by_the_words_of_their_name() {
        for (name, want) in [
            ("Enm_WolfosWhite_Omen_Ice_00", "ice"),
            ("Enm_Biri_Attack_00", "electric"),
            ("Enm_Biri_Electric_00", "electric"),
            ("Enm_Biri_Appear_00", "misc"),
            ("Enm_BubbleRed_Omen_AttackFire_00", "fire"),
            ("Enm_BubbleRed_Appear_Lava_00", "fire"),
            ("Enm_Fire_Burn_PointLight_00", "fire"),
            ("Enm_Dekubaba_Die_Miasma_00", "dark"),
            ("Ply_Heal_HP_01", "holy"),
            ("Wpn_ItemArrowLight_Hit_00", "holy"),
            ("Enm_Beamos_Attack_BodyLight_00", "misc"),
            ("Preset_PointLight_Die_Normal_S", "misc"),
            ("Enm_BabyDodongo_Damage_Explosion_00", "shockwave"),
            ("Enm_Dekubaba_DekuStickDrop_Die_Impact_00", "shockwave"),
            ("Enm_Walk_DebrisRock_Huge_02", "misc"),
            ("Env_Device_Notice_00", "misc"),
        ] {
            assert_eq!(category(name), want, "{name} {:?}", words(name));
        }
    }

    #[test]
    fn feat_a_loop_is_told_by_the_loop_word_of_the_name() {
        assert!(is_loop("Wpn_ItemArrowFire_ChargeLoop_00") && is_loop("Ply_ChargeLv2_Loop_00") && is_loop("Enm_BubbleRed_Attack_FireLoop_00"));
        assert!(!is_loop("Enm_Biri_Attack_00") && !is_loop("Enm_Loophole_00"));
    }

    #[test]
    fn a_file_that_is_no_animation_or_effect_file_is_refused() {
        assert!(as_commands(b"").is_err() && as_commands(b"ASB \0\0\0\0").is_err());
        assert!(effect_names(Vec::new()).is_err() && effect_names(b"YB\x05\0".to_vec()).is_err());
        let mut b: Vec<u8> = vec![0; 0x80];
        b[..4].copy_from_slice(b"ASB ");
        b[4..8].copy_from_slice(&0x41Bu32.to_le_bytes());
        b[0xC..0x10].copy_from_slice(&3u32.to_le_bytes());
        assert!(as_commands(&b).is_err());
    }

    #[test]
    fn feat_the_catalog_of_white_wolfos_holds_what_the_game_says() {
        let Some((mut lib, mut s)) = opened() else {
            return;
        };
        let t: Instant = Instant::now();
        let j: Json = page(&mut lib, &mut s, "Enemy_Wolfos_White", None).unwrap();
        let first: u128 = t.elapsed().as_millis();
        let t: Instant = Instant::now();
        assert_eq!(page(&mut lib, &mut s, "Enemy_Wolfos_White", None).unwrap(), j);
        let again: u128 = t.elapsed().as_millis();
        let (cmds, live): (Vec<String>, Vec<String>) = (strs(&j, "as_commands"), strs(&j, "playable_states"));
        println!("first {first} ms, cached {again} ms, {} bytes", j.to_string().len());
        for k in ["as_commands", "playable_states", "native_fx", "bones", "static_fx", "donor_bundles", "all_enemy_bundles"] {
            println!("{k}: {}", list(&j, k).len());
        }
        println!("{live:?}\n{}\n{}", Json::Arr(list(&j, "native_fx").to_vec()), Json::Arr(list(&j, "bones").to_vec()));
        assert_eq!((cmds.len(), live.len()), (37, 19));
        for n in ["Guard", "AfterAttack", "Appear", "Wait"] {
            assert!(live.iter().any(|x| x == n), "{n}");
        }
        assert!(cmds.iter().any(|x| x == "Intimidation") && !live.iter().any(|x| x == "Intimidation"));
        assert!(live.iter().all(|x| cmds.contains(x)));
        for key in ["OmenAttackIce_1st", "OmenAttackIce_2nd"] {
            let row: &Json = list(&j, "native_fx").iter().find(|r| r.get("key").and_then(Json::as_str) == Some(key)).unwrap();
            assert_eq!((row.get("effect").and_then(Json::as_str), row.get("category").and_then(Json::as_str)), (Some("Enm_WolfosWhite_Omen_Ice_00"), Some("ice")), "{row}");
        }
        let bones: Vec<String> = strs(&j, "bones");
        assert!(["Root", "Head"].iter().all(|b| bones.iter().any(|x| x == b)), "{bones:?}");
        assert_eq!(list(&j, "static_fx").len(), 569);
        let got: Vec<&str> = list(&j, "donor_bundles").iter().map(|d| d.get("bundle").and_then(Json::as_str).unwrap()).collect();
        assert_eq!(got, DEFAULT_DONORS);
        assert!(list(&j, "donor_bundles").iter().all(|d| !list(d, "effects").is_empty()));
        for k in ["as_commands", "playable_states", "bones", "all_enemy_bundles"] {
            assert!(strs(&j, k).windows(2).all(|w| w[0] < w[1]), "{k} is not sorted without repeats");
        }
    }

    #[test]
    fn feat_every_catalog_entry_carries_a_plain_name_beside_the_game_name() {
        let Some((mut lib, mut s)) = opened() else {
            return;
        };
        let j: Json = page(&mut lib, &mut s, "Enemy_Wolfos_White", None).unwrap();
        for (k, at, name, want) in [
            ("as_commands", "name", "AfterAttack", "After Attack"),
            ("playable_states", "name", "AfterAttack", "After Attack"),
            ("bones", "name", "Root", "Root"),
            ("native_fx", "key", "OmenAttackIce_2nd", "Omen Attack Ice 2nd"),
            ("donor_bundles", "bundle", "Enemy_Bubble_Red", "Bubble (Red)"),
            ("donor_bundles", "bundle", "Enemy_DarkLink", "Dark Link"),
            ("all_enemy_bundles", "name", "Enemy_Wolfos_White", "Wolfos (White)"),
        ] {
            assert_eq!(label_of(&j, k, at, name), Some(want), "{k} {name}");
        }
        let row: &Json = list(&j, "native_fx").iter().find(|r| r.get("key").and_then(Json::as_str) == Some("OmenAttackIce_1st")).unwrap();
        assert_eq!(row.get("effect_label").and_then(Json::as_str), Some("Omen Ice"), "{row}");
        let biri: &Json = list(&j, "donor_bundles").iter().find(|d| d.get("bundle").and_then(Json::as_str) == Some("Enemy_Biri")).unwrap();
        assert_eq!(label_of(biri, "effects", "name", "Enm_Biri_Attack_00"), Some("Biri: Attack"));
        for k in ["as_commands", "playable_states", "bones", "native_fx", "static_fx", "all_enemy_bundles"] {
            let bare: Vec<&Json> = list(&j, k).iter().filter(|x| x.get("label").and_then(Json::as_str).is_none_or(str::is_empty)).collect();
            assert!(bare.is_empty(), "{k} has entries without a label: {bare:?}");
        }
    }

    #[test]
    fn feat_the_shown_donors_are_the_asked_ones_in_their_order_and_wrong_ones_are_refused() {
        let Some((mut lib, mut s)) = opened() else {
            return;
        };
        let j: Json = page(&mut lib, &mut s, "Enemy_Dinolfos", Some("Enemy_Spike, Enemy_Biri,Enemy_Spike")).unwrap();
        let got: Vec<&str> = list(&j, "donor_bundles").iter().map(|d| d.get("bundle").and_then(Json::as_str).unwrap()).collect();
        assert_eq!(got, ["Enemy_Spike", "Enemy_Biri"]);
        let (cmds, live): (Vec<String>, Vec<String>) = (strs(&j, "as_commands"), strs(&j, "playable_states"));
        println!("Dinolfos {} {} {live:?} fx {} bones {}", cmds.len(), live.len(), list(&j, "native_fx").len(), list(&j, "bones").len());
        assert_eq!((cmds.len(), live.len()), (40, 20));
        assert!(strs(&j, "bones").iter().any(|b| b == "Weapon_R"));
        assert_eq!(page(&mut lib, &mut s, "Enemy_Dinolfos", Some("static")).unwrap_err().status, 400);
        let many: String = strs(&j, "all_enemy_bundles")[..MAX_DONORS + 1].join(",");
        assert_eq!(page(&mut lib, &mut s, "Enemy_Dinolfos", Some(&many)).unwrap_err().status, 400);
        assert_eq!(page(&mut lib, &mut s, "Enemy_NoSuch", None).unwrap_err().status, 404);
    }

    #[test]
    fn feat_every_enemy_with_a_pack_has_a_catalog() {
        let Some((mut lib, mut s)) = opened() else {
            return;
        };
        let kinds: Vec<String> = crate::fight::all(None).into_iter().map(|e| e.base).filter(|k| !k.contains("_Dictionary")).collect::<BS<String>>().into_iter().collect();
        let (mut n, mut bare): (usize, Vec<String>) = (0, Vec::new());
        for k in kinds {
            let j: Json = match page(&mut lib, &mut s, &k, Some("")) {
                Ok(j) => j,
                Err(f) if f.status == 404 => continue,
                Err(f) => panic!("{k}: {}", f.msg),
            };
            n += 1;
            let empty: Vec<&str> = ["as_commands", "native_fx", "bones"].into_iter().filter(|x| list(&j, x).is_empty()).collect();
            if !empty.is_empty() {
                bare.push(format!("{k} {empty:?}"));
            }
        }
        println!("{n} enemies, with an empty list: {bare:?}");
        assert!(n > 80 && bare.len() < n / 4, "{n} {bare:?}");
    }
}
