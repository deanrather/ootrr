use std::collections::BTreeMap as BM;
use std::time::Instant as Inst;

use ootrr_core::byml::{Byml, Node};
use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_core::tex::bntx::{self, Tex};
use ootrr_core::tex::image::Img;
use ootrr_core::tex::png;
use ootrr_core::tex::surface;

use crate::files::Files;

const MENU: &str = "Game/MapMenuInfo/MapMenuInfo.game__ui__MapMenuInfo.bgyml";
const CAP: &str = "Game/MapCaptureInfo/MapCaptureInfo.game__MapCaptureInfo.bgyml";
const DUNGEON_DIR: &str = "UI/CustomTex/Map/Dungeon";
const MAX_NAME: usize = 96;

#[derive(Clone)]
struct Meta {
    tex: String,
    cx: f64,
    cz: f64,
    height: f64,
}

#[derive(Clone)]
struct Entry {
    cx: f64,
    cz: f64,
    span_x: f64,
    span_z: f64,
    w: usize,
    h: usize,
    decode_ms: u64,
    layers: usize,
    png: Vec<u8>,
}

pub struct Store {
    fs: Files,
    index: Option<BM<String, Meta>>,
    dungeon_files: Option<Vec<String>>,
    pics: BM<String, Option<Entry>>,
}

impl Store {
    pub fn new(fs: Files) -> Store {
        Store { fs, index: None, dungeon_files: None, pics: BM::new() }
    }

    fn ensure_index(&mut self) -> Res<()> {
        if self.index.is_none() {
            self.index = Some(build_index(&mut self.fs)?);
        }
        Ok(())
    }

    fn dungeon_list(&mut self) -> Res<&[String]> {
        if self.dungeon_files.is_none() {
            let list: Vec<String> = if self.fs.has_dir(DUNGEON_DIR)? { self.fs.list(DUNGEON_DIR)? } else { Vec::new() };
            self.dungeon_files = Some(list);
        }
        Ok(self.dungeon_files.as_deref().unwrap_or(&[]))
    }

    fn get_or_load(&mut self, map: &str) -> Res<Option<&Entry>> {
        if !valid_name(map) {
            return Ok(None);
        }
        self.ensure_index()?;
        if !self.pics.contains_key(map) {
            let meta: Option<Meta> = lookup_meta(self.index.as_ref(), map);
            let entry: Option<Entry> = match meta {
                Some(m) => {
                    let dfiles: Vec<String> = self.dungeon_list()?.to_vec();
                    decode_entry(&mut self.fs, &m, &dfiles)?
                }
                None => None,
            };
            self.pics.insert(map.to_string(), entry);
        }
        Ok(self.pics.get(map).and_then(|o| o.as_ref()))
    }

    pub fn info(&mut self, map: &str) -> Res<Json> {
        let Some(e) = self.get_or_load(map)? else {
            return Ok(Json::obj().with("found", false.into()));
        };
        Ok(Json::obj()
            .with("found", true.into())
            .with("cx", Json::Num(e.cx))
            .with("cz", Json::Num(e.cz))
            .with("span_x", Json::Num(e.span_x))
            .with("span_z", Json::Num(e.span_z))
            .with("w", Json::Int(e.w as i64))
            .with("h", Json::Int(e.h as i64))
            .with("layers", Json::Int(e.layers as i64))
            .with("decode_ms", Json::Int(e.decode_ms as i64))
            .with("bytes", Json::Int(e.png.len() as i64))
            .with("url", format!("/api/minimap.png?map={map}").as_str().into()))
    }

    pub fn png_of(&mut self, map: &str) -> Res<Option<Vec<u8>>> {
        Ok(self.get_or_load(map)?.map(|e| e.png.clone()))
    }
}

fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_NAME && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn num(n: &Node) -> Option<f64> {
    match n {
        Node::F32(v) => Some(*v as f64),
        Node::F64(v) => Some(*v),
        Node::I32(v) => Some(*v as f64),
        Node::U32(v) => Some(*v as f64),
        _ => None,
    }
}

fn lookup_meta(idx: Option<&BM<String, Meta>>, map: &str) -> Option<Meta> {
    let idx: &BM<String, Meta> = idx?;
    if let Some(m) = idx.get(map) {
        return Some(m.clone());
    }
    if let Some(stem) = map.strip_suffix("_Child").or_else(|| map.strip_suffix("_Adult")) {
        if let Some(m) = idx.get(stem) {
            return Some(m.clone());
        }
    }
    None
}

fn view_opt(fs: &mut Files, rel: &str) -> Res<Option<Node>> {
    let Some(b) = fs.read_opt(rel)? else {
        return Ok(None);
    };
    let raw: Vec<u8> = if rel.ends_with(".zs") { fs.unpack(&b)? } else { b };
    Ok(Some(Byml::view(&raw)?))
}

fn build_index(fs: &mut Files) -> Res<BM<String, Meta>> {
    let mut out: BM<String, Meta> = BM::new();
    let Some(menu) = view_opt(fs, MENU)? else {
        return Ok(out);
    };
    let Some(cap) = view_opt(fs, CAP)? else {
        return Ok(out);
    };
    let menus: &[Node] = menu.get("MapMenuParamArray").and_then(Node::as_arr).unwrap_or(&[]);
    let caps: &[Node] = cap.get("MapCaptureParamArray").and_then(Node::as_arr).unwrap_or(&[]);
    for (i, m) in menus.iter().enumerate() {
        let Some(c) = caps.get(i) else {
            continue;
        };
        let Some(height) = c.get("Height").and_then(num).filter(|h| *h > 1.0) else {
            continue;
        };
        let cam: Option<&Node> = c.get("CameraPos");
        let cx: f64 = cam.and_then(|p| p.get("X")).and_then(num).unwrap_or(0.0);
        let cz: f64 = cam.and_then(|p| p.get("Z")).and_then(num).unwrap_or(0.0);
        let texs: &[Node] = m.get("TextureName").and_then(Node::as_arr).unwrap_or(&[]);
        let bancs: &[Node] = m.get("BancName").and_then(Node::as_arr).unwrap_or(&[]);
        let pick_tex = |slot: usize| -> Option<String> {
            texs.get(slot).and_then(Node::as_str).filter(|s| !s.is_empty()).or_else(|| texs.first().and_then(Node::as_str).filter(|s| !s.is_empty())).map(str::to_string)
        };
        for (slot, b) in bancs.iter().enumerate() {
            let Some(name) = b.as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            let Some(tex) = pick_tex(slot) else {
                continue;
            };
            out.entry(name.to_string()).or_insert_with(|| Meta { tex, cx, cz, height });
        }
        for ch in m.get("ChangeBancInfo").and_then(Node::as_arr).unwrap_or(&[]) {
            let Some(name) = ch.get("BancName").and_then(Node::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Some(tex) = pick_tex(1).or_else(|| pick_tex(0)) else {
                continue;
            };
            out.entry(name.to_string()).or_insert_with(|| Meta { tex, cx, cz, height });
        }
    }
    Ok(out)
}

fn read_bntx(fs: &mut Files, path: &str) -> Res<Option<Img>> {
    let Some(packed) = fs.read_opt(path)? else {
        return Ok(None);
    };
    let raw: Vec<u8> = if path.ends_with(".zs") { fs.unpack(&packed)? } else { packed };
    let all: Vec<Tex> = bntx::parse(&raw)?;
    let Some(t) = all.first() else {
        return Ok(None);
    };
    let mut im: Img = surface::decode(&raw, t)?;
    im.pick(t.comp);
    Ok(Some(im))
}

fn floor_rank(floor: &str) -> Option<i32> {
    if let Some(n) = floor.strip_prefix('B').and_then(|s| s.parse::<i32>().ok()) {
        return Some(-n);
    }
    if let Some(n) = floor.strip_suffix('F').and_then(|s| s.parse::<i32>().ok()) {
        return Some(n);
    }
    None
}

fn dungeon_layers(tex: &str, files: &[String]) -> Vec<String> {
    let prefix: String = format!("{DUNGEON_DIR}/{tex}_");
    let mut by_floor: BM<i32, Vec<String>> = BM::new();
    for f in files {
        let Some(rest) = f.strip_prefix(&prefix).and_then(|s| s.strip_suffix(".bntx.zs")) else {
            continue;
        };
        if !rest.ends_with("_Main") {
            continue;
        }
        let Some(floor) = rest.split('_').next() else {
            continue;
        };
        let Some(rank) = floor_rank(floor) else {
            continue;
        };
        by_floor.entry(rank).or_default().push(f.clone());
    }
    let mut out: Vec<String> = Vec::new();
    for (_, mut cands) in by_floor {
        cands.sort_by_key(|p| {
            let score: u8 = if !p.contains("_State") && !p.contains("_Lv") {
                0
            } else if p.ends_with("_State00_Main.bntx.zs") && !p.contains("_Lv") {
                1
            } else if p.ends_with("_Lv1_State00_Main.bntx.zs") {
                2
            } else {
                3
            };
            (score, p.len(), p.clone())
        });
        if let Some(first) = cands.into_iter().next() {
            out.push(first);
        }
    }
    out
}

fn blend_over(dst: &mut Img, src: &Img) {
    let w: usize = dst.w.min(src.w);
    let h: usize = dst.h.min(src.h);
    for y in 0..h {
        for x in 0..w {
            let s: [u8; 4] = src.at(x, y);
            let sa: u32 = s[3] as u32;
            if sa == 0 {
                continue;
            }
            let o: usize = (y * dst.w + x) * 4;
            if sa == 255 {
                dst.px[o..o + 4].copy_from_slice(&s);
                continue;
            }
            let da: u32 = dst.px[o + 3] as u32;
            let inv: u32 = 255 - sa;
            let oa: u32 = sa + (da * inv + 127) / 255;
            if oa == 0 {
                continue;
            }
            for k in 0..3 {
                let sc: u32 = s[k] as u32;
                let dc: u32 = dst.px[o + k] as u32;
                let num: u32 = sc * sa * 255 + dc * da * inv;
                dst.px[o + k] = ((num + oa * 127) / (oa * 255)).min(255) as u8;
            }
            dst.px[o + 3] = oa.min(255) as u8;
        }
    }
}

fn half(im: &Img) -> Img {
    let w: usize = (im.w / 2).max(1);
    let h: usize = (im.h / 2).max(1);
    let mut px: Vec<u8> = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let c00: [u8; 4] = im.at(2 * x, 2 * y);
            let c10: [u8; 4] = im.at((2 * x + 1).min(im.w - 1), 2 * y);
            let c01: [u8; 4] = im.at(2 * x, (2 * y + 1).min(im.h - 1));
            let c11: [u8; 4] = im.at((2 * x + 1).min(im.w - 1), (2 * y + 1).min(im.h - 1));
            let o: usize = (y * w + x) * 4;
            for k in 0..4 {
                px[o + k] = ((c00[k] as u16 + c10[k] as u16 + c01[k] as u16 + c11[k] as u16 + 2) / 4) as u8;
            }
        }
    }
    Img { w, h, px }
}

fn decode_entry(fs: &mut Files, meta: &Meta, dungeon_files: &[String]) -> Res<Option<Entry>> {
    let t0: Inst = Inst::now();
    let mut layers: usize = 0;
    let mut base: Option<Img> = None;
    for path in [format!("UI/CustomTex/Map/Field/{}.bntx.zs", meta.tex), format!("UI/CustomTex/Map/Field/Mini_{}.bntx.zs", meta.tex)] {
        if let Some(im) = read_bntx(fs, &path)? {
            base = Some(im);
            layers = 1;
            break;
        }
    }
    if base.is_none() {
        let all_path: String = format!("{DUNGEON_DIR}/{}_All.bntx.zs", meta.tex);
        if let Some(im) = read_bntx(fs, &all_path)? {
            base = Some(im);
            layers = 1;
        }
        for path in dungeon_layers(&meta.tex, dungeon_files) {
            if let Some(layer) = read_bntx(fs, &path)? {
                match base.as_mut() {
                    Some(dst) => blend_over(dst, &layer),
                    None => base = Some(layer),
                }
                layers += 1;
            }
        }
    }
    let Some(mut im) = base else {
        return Ok(None);
    };
    if im.w > 1200 || im.h > 1200 {
        im = half(&im);
    }
    let span_z: f64 = meta.height;
    let span_x: f64 = meta.height * (im.w as f64) / (im.h.max(1) as f64);
    let bytes: Vec<u8> = png::encode(&im);
    let decode_ms: u64 = t0.elapsed().as_millis() as u64;
    Ok(Some(Entry { cx: meta.cx, cz: meta.cz, span_x, span_z, w: im.w, h: im.h, decode_ms, layers, png: bytes }))
}

#[cfg(test)]
mod tests {
    use std::fs as sfs;
    use std::path::PathBuf as PB;

    use ootrr_core::{sarc, zs};

    use super::*;

    fn temp_romfs(tag: &str) -> PB {
        let dir: PB = std::env::temp_dir().join(format!("ootrr_minimap_{}_{}", std::process::id(), tag));
        let _ = sfs::remove_dir_all(&dir);
        let pack_dir: PB = dir.join("Pack");
        sfs::create_dir_all(&pack_dir).unwrap();
        let raw_sarc: Vec<u8> = sarc::write(&[]).unwrap();
        let comp: Vec<u8> = zs::compress_raw(&raw_sarc, None).unwrap();
        sfs::write(pack_dir.join("ZsDic.pack.zs"), comp).unwrap();
        dir
    }

    #[test]
    fn feat_dungeon_layers_sorts_floors_bottom_to_top_and_picks_default_state() {
        let files: Vec<String> = vec![
            "UI/CustomTex/Map/Dungeon/FireTemple_2F_State01_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/FireTemple_2F_State00_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/FireTemple_1F_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/FireTemple_B1_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/FireTemple_1F_Back.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/WaterTemple_1F_Lv0_State00_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/WaterTemple_1F_Lv2_State00_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/WaterTemple_1F_Lv1_State00_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/WaterTemple_2F_Lv1_State00_Main.bntx.zs".into(),
            "UI/CustomTex/Map/Dungeon/WaterTemple_2F_State00_Main.bntx.zs".into(),
        ];
        let fire: Vec<String> = dungeon_layers("FireTemple", &files);
        assert_eq!(
            fire,
            vec![
                "UI/CustomTex/Map/Dungeon/FireTemple_B1_Main.bntx.zs",
                "UI/CustomTex/Map/Dungeon/FireTemple_1F_Main.bntx.zs",
                "UI/CustomTex/Map/Dungeon/FireTemple_2F_State00_Main.bntx.zs",
            ]
        );
        let water: Vec<String> = dungeon_layers("WaterTemple", &files);
        assert_eq!(
            water,
            vec![
                "UI/CustomTex/Map/Dungeon/WaterTemple_1F_Lv1_State00_Main.bntx.zs",
                "UI/CustomTex/Map/Dungeon/WaterTemple_2F_State00_Main.bntx.zs",
            ]
        );
    }

    #[test]
    fn fix_minimap_missing_index_is_empty_and_corrupt_index_errors_without_caching() {
        let dir: PB = temp_romfs("index_err");
        let mut empty_store: Store = Store::new(Files::folder(&dir).unwrap());
        let miss: Json = empty_store.info("HyruleField_Child").unwrap();
        assert_eq!(miss.get("found"), Some(&Json::Bool(false)));

        let menu_path: PB = dir.join(MENU);
        sfs::create_dir_all(menu_path.parent().unwrap()).unwrap();
        sfs::write(&menu_path, b"not-a-valid-byml").unwrap();

        let mut bad_store: Store = Store::new(Files::folder(&dir).unwrap());
        assert!(bad_store.info("HyruleField_Child").is_err());
        assert!(bad_store.index.is_none());
        assert!(bad_store.info("HyruleField_Child").is_err());
        let _ = sfs::remove_dir_all(&dir);
    }

    #[test]
    fn fix_minimap_read_bntx_propagates_surface_decode_error() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        if root.is_empty() {
            return;
        }
        let mut real_fs: Files = Files::folder(&PB::from(root)).unwrap();
        let src: &str = "UI/CustomTex/Map/Field/HyruleField.bntx.zs";
        let Some(packed) = real_fs.read_opt(src).unwrap() else {
            return;
        };
        let mut raw: Vec<u8> = real_fs.unpack(&packed).unwrap();
        let all: Vec<Tex> = bntx::parse(&raw).unwrap();
        let first: &Tex = all.first().unwrap();
        assert!(first.off > 0 && first.off < raw.len());
        raw.truncate(first.off + 4);
        assert!(!bntx::parse(&raw).unwrap().is_empty());

        let dir: PB = temp_romfs("bntx_err");
        let rel: &str = "UI/CustomTex/Map/Field/Broken.bntx";
        let full: PB = dir.join(rel);
        sfs::create_dir_all(full.parent().unwrap()).unwrap();
        sfs::write(&full, &raw).unwrap();
        let mut fs: Files = Files::folder(&dir).unwrap();
        assert!(read_bntx(&mut fs, rel).is_err());
        let _ = sfs::remove_dir_all(&dir);
    }

    #[test]
    fn feat_minimap_decodes_overworld_and_composites_dungeon_from_romfs() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        if root.is_empty() {
            return;
        }
        let mut store: Store = Store::new(Files::folder(&PB::from(root)).unwrap());
        let hf: Json = store.info("HyruleField_Child").unwrap();
        assert_eq!(hf.get("found"), Some(&Json::Bool(true)), "{hf}");
        assert_eq!(hf.get("layers"), Some(&Json::Int(1)));
        let castle: Json = store.info("HyruleCastle_Child").unwrap();
        assert_eq!(castle.get("found"), Some(&Json::Bool(true)), "{castle}");
        let dc: Json = store.info("DodongoCavern").unwrap();
        assert_eq!(dc.get("found"), Some(&Json::Bool(true)), "{dc}");
        assert!(dc.get("layers").and_then(Json::as_i64).unwrap_or(0) >= 3, "{dc}");
        let raw_png: Vec<u8> = store.png_of("DodongoCavern").unwrap().unwrap();
        assert!(raw_png.starts_with(b"\x89PNG"));
        let miss: Json = store.info("House_Link").unwrap();
        assert_eq!(miss.get("found"), Some(&Json::Bool(false)));
        let bad: Json = store.info("../etc/passwd").unwrap();
        assert_eq!(bad.get("found"), Some(&Json::Bool(false)));
    }
}
