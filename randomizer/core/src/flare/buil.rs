use std::collections::HashSet as HS;

use crate::error::{Error as E, Res};
use crate::sarc::Entry;

const DEF_OFF: usize = 0xf8;
const D0: usize = 0x118;
const D1: usize = 0x138;
const D2: usize = 0x158;
const D3: usize = 0x178;
const MAT: usize = 0x228;
const V300: usize = 0x300;
const PANE_SZ: usize = 0x44;
const TB_SZ: usize = 0xa8;
const PIC_SZ: usize = 0x88;
const VIS_MIN: usize = 0x68;
const MAT_MIN: usize = 0xa0;
const NONE_IDX: u16 = 0xffff;

#[derive(Clone, Copy, Debug)]
pub struct TextBoxSpec<'a> {
    pub template: &'a str,
    pub name: &'a str,
    pub hash: u64,
    pub parent: u32,
    pub ancestors: &'a [usize],
    pub pos: (f32, f32),
    pub wh: (f32, f32),
    pub font: Option<&'a str>,
    pub font_size: Option<(f32, f32)>,
    pub scale: Option<(f32, f32)>,
    pub text: Option<&'a str>,
    pub alpha: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct PictureSpec<'a> {
    pub template: &'a str,
    pub name: &'a str,
    pub hash: u64,
    pub parent: u32,
    pub ancestors: &'a [usize],
    pub pos: (f32, f32),
    pub wh: (f32, f32),
    pub tex: &'a str,
    pub uv_scale: (f32, f32),
    pub uv_offset: (f32, f32),
    pub color_mode: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneView {
    pub idx: usize,
    pub scale: (f32, f32),
    pub pos: (f32, f32),
    pub parent: u32,
    pub wh: (f32, f32),
    pub end: u32,
    pub vis: u16,
    pub kind_idx: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBoxView {
    pub pane: PaneView,
    pub font: String,
    pub font_size: (f32, f32),
    pub text: String,
    pub link: (u32, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PictureView {
    pub pane: PaneView,
    pub color_mode: u32,
    pub mat_idx: u32,
    pub uv_scale: (f32, f32),
    pub uv_offset: (f32, f32),
    pub pic_vis: u32,
    pub tex: String,
    pub uv_table: [u8; 16],
}

fn cut() -> E {
    E::Format("heat buil: read out of range")
}

fn rd<const N: usize>(b: &[u8], off: usize) -> Res<[u8; N]> {
    let end: usize = off.checked_add(N).ok_or_else(cut)?;
    let s: &[u8] = b.get(off..end).ok_or_else(cut)?;
    let mut a: [u8; N] = [0; N];
    a.copy_from_slice(s);
    Ok(a)
}

fn rd_u16(b: &[u8], off: usize) -> Res<u16> {
    Ok(u16::from_le_bytes(rd::<2>(b, off)?))
}

fn rd_u32(b: &[u8], off: usize) -> Res<u32> {
    Ok(u32::from_le_bytes(rd::<4>(b, off)?))
}

fn rd_u64(b: &[u8], off: usize) -> Res<u64> {
    Ok(u64::from_le_bytes(rd::<8>(b, off)?))
}

fn rd_f32(b: &[u8], off: usize) -> Res<f32> {
    Ok(f32::from_le_bytes(rd::<4>(b, off)?))
}

fn rd_addr(b: &[u8], off: usize) -> Res<usize> {
    usize::try_from(rd_u64(b, off)?).map_err(|_| E::Format("heat buil: pointer does not fit usize"))
}

fn wr(b: &mut [u8], off: usize, v: &[u8]) -> Res<()> {
    let end: usize = off.checked_add(v.len()).ok_or(E::Format("heat buil: write out of range"))?;
    b.get_mut(off..end).ok_or(E::Format("heat buil: write out of range"))?.copy_from_slice(v);
    Ok(())
}

fn wr_u16(b: &mut [u8], off: usize, v: u16) -> Res<()> {
    wr(b, off, &v.to_le_bytes())
}

fn wr_u32(b: &mut [u8], off: usize, v: u32) -> Res<()> {
    wr(b, off, &v.to_le_bytes())
}

fn wr_u64(b: &mut [u8], off: usize, v: u64) -> Res<()> {
    wr(b, off, &v.to_le_bytes())
}

fn wr_f32(b: &mut [u8], off: usize, v: f32) -> Res<()> {
    wr(b, off, &v.to_le_bytes())
}

fn to32(n: usize) -> Res<u32> {
    u32::try_from(n).map_err(|_| E::Format("heat buil: value does not fit u32"))
}

fn to16(n: usize) -> Res<u16> {
    u16::try_from(n).map_err(|_| E::Format("heat buil: index does not fit u16"))
}

fn cstr(b: &[u8], off: usize) -> Res<&str> {
    let tail: &[u8] = b.get(off..).ok_or_else(cut)?;
    let z: usize = tail.iter().position(|c| *c == 0).ok_or(E::Format("heat buil: unterminated string"))?;
    std::str::from_utf8(&tail[..z]).map_err(|_| E::Format("heat buil: string is not utf-8"))
}

struct Hdr {
    sec_off: usize,
    sec_sz: usize,
    def_sz: usize,
    sp_off: usize,
}

fn read_hdr(d: &[u8]) -> Res<Hdr> {
    if d.get(..4) != Some(b"BFFH".as_slice()) {
        return Err(E::Format("heat buil: bad BFFH magic"));
    }
    let sec_off: usize = rd_addr(d, 0x10)?;
    let sec_cnt: u32 = rd_u32(d, 0x18)?;
    let sec_sz: usize = rd_u32(d, 0x1c)? as usize;
    if sec_cnt != 2 {
        return Err(E::Format("heat buil: expected 2 BFSI sections"));
    }
    let def_off: usize = rd_u32(d, sec_off + 4)? as usize;
    let def_sz: usize = rd_u32(d, sec_off + 8)? as usize;
    let sp_off: usize = rd_u32(d, sec_off + sec_sz + 4)? as usize;
    if def_off != DEF_OFF || def_off + def_sz != sp_off || sp_off > d.len() {
        return Err(E::Format("heat buil: BFSI section bounds mismatch"));
    }
    Ok(Hdr { sec_off, sec_sz, def_sz, sp_off })
}

struct Dict {
    names: Vec<u64>,
    objs: Vec<u64>,
    hashes: Vec<u64>,
}

impl Dict {
    fn cnt(&self) -> usize {
        self.names.len()
    }

    fn obj(&self, i: usize) -> Res<usize> {
        let v: u64 = *self.objs.get(i).ok_or(E::Format("heat buil: dict index out of range"))?;
        usize::try_from(v).map_err(|_| E::Format("heat buil: pointer does not fit usize"))
    }
}

fn read_dict(d: &[u8], off: usize) -> Res<Dict> {
    let na: usize = rd_addr(d, off)?;
    let oa: usize = rd_addr(d, off + 8)?;
    let ha: usize = rd_addr(d, off + 16)?;
    let cnt: usize = rd_u32(d, off + 24)? as usize;
    let mut names: Vec<u64> = Vec::with_capacity(cnt);
    let mut objs: Vec<u64> = Vec::with_capacity(cnt);
    let mut hashes: Vec<u64> = Vec::with_capacity(cnt);
    for i in 0..cnt {
        names.push(rd_u64(d, na + i * 8)?);
        objs.push(rd_u64(d, oa + i * 8)?);
        hashes.push(rd_u64(d, ha + i * 8)?);
    }
    Ok(Dict { names, objs, hashes })
}

fn find_in(d: &[u8], dict: &Dict, name: &str) -> Res<Option<usize>> {
    for (i, p) in dict.names.iter().enumerate() {
        let at: usize = usize::try_from(*p).map_err(|_| E::Format("heat buil: pointer does not fit usize"))?;
        if cstr(d, at)? == name {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

fn need(d: &[u8], dict: &Dict, name: &str, what: &str) -> Res<usize> {
    find_in(d, dict, name)?.ok_or_else(|| E::Msg(format!("heat buil: {what} {name} missing")))
}

fn sp_starts(d: &[u8], sp_off: usize) -> Res<HS<u64>> {
    let mut out: HS<u64> = HS::new();
    let mut p: usize = sp_off;
    while p < d.len() {
        out.insert(p as u64);
        let z: usize = d[p..].iter().position(|c| *c == 0).ok_or(E::Format("heat buil: unterminated StringPool"))?;
        p += z + 1;
    }
    Ok(out)
}

fn obj_size(objs: &Dict, i: usize, bound: usize) -> Res<usize> {
    let start: usize = objs.obj(i)?;
    let end: usize = if i + 1 < objs.cnt() { objs.obj(i + 1)? } else { bound };
    if end <= start {
        return Err(E::Format("heat buil: object size is not positive"));
    }
    Ok(end - start)
}

struct Plan<'a> {
    d: &'a [u8],
    hdr: Hdr,
    starts: HS<u64>,
    extra: Vec<u8>,
    strings: Vec<u8>,
}

impl<'a> Plan<'a> {
    fn new(d: &'a [u8]) -> Res<Plan<'a>> {
        let hdr: Hdr = read_hdr(d)?;
        let starts: HS<u64> = sp_starts(d, hdr.sp_off)?;
        Ok(Plan { d, hdr, starts, extra: Vec::new(), strings: Vec::new() })
    }

    fn alloc(&mut self, n: usize) -> usize {
        while !(self.hdr.sp_off + self.extra.len()).is_multiple_of(8) {
            self.extra.push(0);
        }
        let at: usize = self.hdr.sp_off + self.extra.len();
        self.extra.resize(self.extra.len() + n, 0);
        at
    }

    fn delta(&mut self) -> usize {
        while !(self.hdr.sp_off + self.extra.len()).is_multiple_of(8) {
            self.extra.push(0);
        }
        self.extra.len()
    }

    fn add_str(&mut self, s: &str) -> u64 {
        let at: usize = self.d.len() + self.extra.len() + self.strings.len();
        self.strings.extend_from_slice(s.as_bytes());
        self.strings.push(0);
        at as u64
    }

    fn head(&self, delta: usize) -> Res<Vec<u8>> {
        let mut head: Vec<u8> = self.d[..self.hdr.sp_off].to_vec();
        let mut off: usize = DEF_OFF;
        while off + 8 <= self.hdr.sp_off {
            let v: u64 = rd_u64(&head, off)?;
            if self.starts.contains(&v) {
                wr_u64(&mut head, off, v + delta as u64)?;
            }
            off += 8;
        }
        Ok(head)
    }

    fn put(&mut self, at: usize, b: &[u8]) -> Res<()> {
        let rel: usize = at.checked_sub(self.hdr.sp_off).ok_or(E::Format("heat buil: extra write below StringPool"))?;
        wr(&mut self.extra, rel, b)
    }

    fn put_u64s(&mut self, at: usize, vs: &[u64]) -> Res<()> {
        let b: Vec<u8> = vs.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.put(at, &b)
    }

    fn finish(self, mut head: Vec<u8>, delta: usize) -> Res<Vec<u8>> {
        let new_sp_off: usize = self.hdr.sp_off + delta;
        let sp_len: usize = self.d.len() - self.hdr.sp_off + self.strings.len();
        head.extend_from_slice(&self.extra);
        head.extend_from_slice(&self.d[self.hdr.sp_off..]);
        head.extend_from_slice(&self.strings);
        let total: usize = head.len();
        wr_u32(&mut head, 0x08, to32(total)?)?;
        wr_u32(&mut head, self.hdr.sec_off + 8, to32(self.hdr.def_sz + delta)?)?;
        wr_u32(&mut head, self.hdr.sec_off + self.hdr.sec_sz + 4, to32(new_sp_off)?)?;
        wr_u32(&mut head, self.hdr.sec_off + self.hdr.sec_sz + 8, to32(sp_len)?)?;
        wr_u64(&mut head, self.hdr.sec_off + self.hdr.sec_sz + 16, new_sp_off as u64)?;
        Ok(head)
    }
}

fn clone_obj(src: &[u8], old: usize, sz: usize, new: usize) -> Res<Vec<u8>> {
    let end: usize = old.checked_add(sz).ok_or_else(cut)?;
    let mut out: Vec<u8> = src.get(old..end).ok_or_else(cut)?.to_vec();
    let mut r: usize = 0;
    while r + 8 <= sz {
        let v: u64 = rd_u64(&out, r)?;
        if v >= old as u64 && v < end as u64 {
            wr_u64(&mut out, r, v - old as u64 + new as u64)?;
        }
        r += 8;
    }
    Ok(out)
}

fn grow_ancestors(head: &mut [u8], d0: &Dict, ancestors: &[usize], c0: usize) -> Res<()> {
    for a in ancestors {
        let at: usize = d0.obj(*a)? + 0x34;
        let end: u32 = rd_u32(head, at)?;
        if end as usize != c0 {
            return Err(E::Msg(format!("heat buil: ancestor {a} end_subtree_idx={end} != {c0}")));
        }
        wr_u32(head, at, to32(c0 + 1)?)?;
    }
    Ok(())
}

struct NewDict {
    na: usize,
    oa: usize,
    ha: usize,
}

fn alloc_dict(p: &mut Plan, n: usize) -> NewDict {
    let na: usize = p.alloc(n * 8);
    let oa: usize = p.alloc(n * 8);
    let ha: usize = p.alloc(n * 8);
    NewDict { na, oa, ha }
}

fn fill_dict(p: &mut Plan, head: &mut [u8], off: usize, old: &Dict, nd: &NewDict, delta: usize, name_off: u64, obj: usize, hash: u64) -> Res<()> {
    let mut names: Vec<u64> = old.names.iter().map(|v| v + delta as u64).collect();
    names.push(name_off);
    let mut objs: Vec<u64> = old.objs.clone();
    objs.push(obj as u64);
    let mut hashes: Vec<u64> = old.hashes.clone();
    hashes.push(hash);
    p.put_u64s(nd.na, &names)?;
    p.put_u64s(nd.oa, &objs)?;
    p.put_u64s(nd.ha, &hashes)?;
    wr_u64(head, off, nd.na as u64)?;
    wr_u64(head, off + 8, nd.oa as u64)?;
    wr_u64(head, off + 16, nd.ha as u64)?;
    wr_u32(head, off + 24, to32(old.cnt() + 1)?)
}

fn read_v300(d: &[u8], c1: usize) -> Res<Vec<u32>> {
    let ptr: usize = rd_addr(d, V300)?;
    let cnt: usize = rd_u32(d, V300 + 8)? as usize;
    let stride: u32 = rd_u32(d, V300 + 12)?;
    if cnt != c1 || stride != 4 {
        return Err(E::Format("heat buil: 0x300 array does not match dict[1]"));
    }
    (0..cnt).map(|i| rd_u32(d, ptr + i * 4)).collect()
}

fn fill_v300(p: &mut Plan, head: &mut [u8], at: usize, vals: &[u32], v_idx: usize) -> Res<()> {
    let mut b: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    let src: u32 = *vals.get(v_idx).ok_or(E::Format("heat buil: 0x300 index out of range"))?;
    b.extend_from_slice(&src.to_le_bytes());
    p.put(at, &b)?;
    wr_u64(head, V300, at as u64)?;
    wr_u32(head, V300 + 8, to32(vals.len() + 1)?)
}

fn check_absent(d: &[u8], d0: &Dict, name: &str) -> Res<()> {
    if find_in(d, d0, name)?.is_some() {
        return Err(E::Msg(format!("heat buil: pane {name} already exists")));
    }
    Ok(())
}

fn pane_common(pane: &mut [u8], pos: (f32, f32), parent: u32, wh: (f32, f32), c0: usize, c1: usize) -> Res<()> {
    wr_f32(pane, 0x18, 0.0)?;
    wr_f32(pane, 0x1c, pos.0)?;
    wr_f32(pane, 0x20, pos.1)?;
    wr_u32(pane, 0x28, parent)?;
    wr_f32(pane, 0x2c, wh.0)?;
    wr_f32(pane, 0x30, wh.1)?;
    wr_u32(pane, 0x34, to32(c0 + 1)?)?;
    wr_u16(pane, 0x3c, to16(c1)?)
}

pub fn append_textbox(raw: &[u8], cfg: &TextBoxSpec) -> Res<Vec<u8>> {
    let mut p: Plan = Plan::new(raw)?;
    let d0: Dict = read_dict(raw, D0)?;
    let d1: Dict = read_dict(raw, D1)?;
    let d3: Dict = read_dict(raw, D3)?;
    let (c0, c1, c3): (usize, usize, usize) = (d0.cnt(), d1.cnt(), d3.cnt());
    check_absent(raw, &d0, cfg.name)?;
    let p_idx: usize = need(raw, &d0, cfg.template, "pane")?;
    let v_idx: usize = need(raw, &d1, cfg.template, "visual")?;
    let t_idx: usize = need(raw, &d3, cfg.template, "textbox")?;
    let v300: Vec<u32> = read_v300(raw, c1)?;
    let vis_sz: usize = obj_size(&d1, v_idx, rd_addr(raw, D2 + 8)?)?;

    let pane_at: usize = p.alloc(PANE_SZ);
    let vis_at: usize = p.alloc(vis_sz);
    let tb_at: usize = p.alloc(TB_SZ);
    let n0: NewDict = alloc_dict(&mut p, c0 + 1);
    let n1: NewDict = alloc_dict(&mut p, c1 + 1);
    let n3: NewDict = alloc_dict(&mut p, c3 + 1);
    let v300_at: usize = p.alloc((c1 + 1) * 4);
    let delta: usize = p.delta();

    let name_off: u64 = p.add_str(cfg.name);
    let font_off: Option<u64> = cfg.font.map(|f| p.add_str(f));
    let text_off: Option<u64> = cfg.text.map(|t| p.add_str(t));
    let mut head: Vec<u8> = p.head(delta)?;

    let mut pane: Vec<u8> = clone_obj(&head, d0.obj(p_idx)?, PANE_SZ, pane_at)?;
    if let Some(a) = cfg.alpha {
        wr_u32(&mut pane, 0x24, a)?;
    }
    if let Some(s) = cfg.scale {
        wr_f32(&mut pane, 0x10, s.0)?;
        wr_f32(&mut pane, 0x14, s.1)?;
    }
    pane_common(&mut pane, cfg.pos, cfg.parent, cfg.wh, c0, c1)?;
    wr_u16(&mut pane, 0x42, to16(c3)?)?;
    p.put(pane_at, &pane)?;

    let vis: Vec<u8> = clone_obj(&head, d1.obj(v_idx)?, vis_sz, vis_at)?;
    p.put(vis_at, &vis)?;

    let mut tb: Vec<u8> = clone_obj(&head, d3.obj(t_idx)?, TB_SZ, tb_at)?;
    if let Some(fs) = cfg.font_size {
        wr_f32(&mut tb, 0x08, fs.0)?;
        wr_f32(&mut tb, 0x0c, fs.1)?;
    }
    wr_u32(&mut tb, 0x88, to32(c1)?)?;
    wr_u32(&mut tb, 0x8c, to32(c0)?)?;
    if let Some(o) = font_off {
        wr_u64(&mut tb, 0x00, o)?;
    }
    if let Some(o) = text_off {
        wr_u64(&mut tb, 0x18, o)?;
    }
    p.put(tb_at, &tb)?;

    fill_dict(&mut p, &mut head, D0, &d0, &n0, delta, name_off, pane_at, cfg.hash)?;
    fill_dict(&mut p, &mut head, D1, &d1, &n1, delta, name_off, vis_at, cfg.hash)?;
    fill_dict(&mut p, &mut head, D3, &d3, &n3, delta, name_off, tb_at, cfg.hash)?;
    fill_v300(&mut p, &mut head, v300_at, &v300, v_idx)?;
    grow_ancestors(&mut head, &d0, cfg.ancestors, c0)?;

    let out: Vec<u8> = p.finish(head, delta)?;
    verify_buil(&out)?;
    check_last(&out, &[D0, D1, D3], cfg.name)?;
    let tv: TextBoxView = textbox_view(&out, cfg.name)?;
    if tv.link != (to32(c1)?, to32(c0)?) {
        return Err(E::Format("heat buil: new TextBox +0x88 link mismatch"));
    }
    Ok(out)
}

pub fn append_picture(raw: &[u8], cfg: &PictureSpec) -> Res<Vec<u8>> {
    let mut p: Plan = Plan::new(raw)?;
    let d0: Dict = read_dict(raw, D0)?;
    let d1: Dict = read_dict(raw, D1)?;
    let d2: Dict = read_dict(raw, D2)?;
    let (c0, c1, c2): (usize, usize, usize) = (d0.cnt(), d1.cnt(), d2.cnt());
    check_absent(raw, &d0, cfg.name)?;
    let p_idx: usize = need(raw, &d0, cfg.template, "pane")?;
    let v_idx: usize = need(raw, &d1, cfg.template, "visual")?;
    let g_idx: usize = need(raw, &d2, cfg.template, "picture")?;
    let v300: Vec<u32> = read_v300(raw, c1)?;
    let old_vis: usize = d1.obj(v_idx)?;
    let vis_sz: usize = obj_size(&d1, v_idx, rd_addr(raw, D2 + 8)?)?;
    let pic_sz: usize = PIC_SZ;
    if g_idx + 1 < c2 && d2.obj(g_idx + 1)? < d2.obj(g_idx)? + PIC_SZ {
        return Err(E::Format("heat buil: template Picture is smaller than 0x88 bytes"));
    }
    if vis_sz < VIS_MIN {
        return Err(E::Format("heat buil: template Visual is too small"));
    }

    let m_ptr: usize = rd_addr(raw, MAT)?;
    let m_cnt: usize = rd_u32(raw, MAT + 8)? as usize;
    if rd_u32(raw, MAT + 12)? != 8 {
        return Err(E::Format("heat buil: material table stride is not 8"));
    }
    let mats: Vec<u64> = (0..m_cnt).map(|i| rd_u64(raw, m_ptr + i * 8)).collect::<Res<Vec<u64>>>()?;
    let old_mat_idx: usize = rd_u32(raw, old_vis + 0x14)? as usize;
    if old_mat_idx >= m_cnt {
        return Err(E::Format("flare buil: template material index out of range"));
    }
    let old_mat: usize = usize::try_from(mats[old_mat_idx]).map_err(|_| E::Format("flare buil: pointer does not fit usize"))?;
    let end_mat: usize = if old_mat_idx + 1 < m_cnt {
        usize::try_from(mats[old_mat_idx + 1]).map_err(|_| E::Format("flare buil: pointer does not fit usize"))?
    } else {
        p.hdr.sp_off
    };
    if end_mat <= old_mat || end_mat - old_mat < MAT_MIN {
        return Err(E::Format("flare buil: template material size is too small"));
    }
    if !p.starts.contains(&rd_u64(raw, old_mat + 0x98)?) {
        return Err(E::Format("heat buil: template material +0x98 is not a texture name"));
    }

    let pane_at: usize = p.alloc(PANE_SZ);
    let vis_at: usize = p.alloc(vis_sz);
    let pic_at: usize = p.alloc(pic_sz);
    let std_mat_sz: usize = 0xf0;
    let mat_at: usize = p.alloc(std_mat_sz);
    let n0: NewDict = alloc_dict(&mut p, c0 + 1);
    let n1: NewDict = alloc_dict(&mut p, c1 + 1);
    let n2: NewDict = alloc_dict(&mut p, c2 + 1);
    let v300_at: usize = p.alloc((c1 + 1) * 4);
    let mats_at: usize = p.alloc((m_cnt + 1) * 8);
    let delta: usize = p.delta();

    let name_off: u64 = p.add_str(cfg.name);
    let tex_off: u64 = p.add_str(cfg.tex);
    let mut head: Vec<u8> = p.head(delta)?;

    let mut pane: Vec<u8> = clone_obj(&head, d0.obj(p_idx)?, PANE_SZ, pane_at)?;
    wr_u32(&mut pane, 0x24, 0)?;
    pane_common(&mut pane, cfg.pos, cfg.parent, cfg.wh, c0, c1)?;
    wr_u16(&mut pane, 0x3e, NONE_IDX)?;
    wr_u16(&mut pane, 0x40, NONE_IDX)?;
    wr_u16(&mut pane, 0x42, to16(c2)?)?;
    p.put(pane_at, &pane)?;

    let mut vis: Vec<u8> = clone_obj(&head, old_vis, vis_sz, vis_at)?;
    wr_u32(&mut vis, 0x10, cfg.color_mode)?;
    wr_u32(&mut vis, 0x14, to32(m_cnt)?)?;
    wr_u32(&mut vis, 0x28, 1)?;
    wr_u32(&mut vis, 0x2c, 0)?;
    wr_f32(&mut vis, 0x58, 1.0)?;
    wr_f32(&mut vis, 0x5c, 1.0)?;
    wr_f32(&mut vis, 0x60, 0.0)?;
    wr_f32(&mut vis, 0x64, 0.0)?;
    p.put(vis_at, &vis)?;

    let mut pic: Vec<u8> = clone_obj(&head, d2.obj(g_idx)?, pic_sz, pic_at)?;
    wr_u64(&mut pic, 0x08, 0)?;
    wr_u32(&mut pic, 0x10, to32(c1)?)?;
    p.put(pic_at, &pic)?;

    let ui_off: u64 = rd_u64(&head, old_mat + 0x78)?;
    let mut mat: Vec<u8> = vec![0u8; std_mat_sz];
    wr_u64(&mut mat, 0x00, (mat_at + 0x88) as u64)?;
    wr_u32(&mut mat, 0x08, 1)?;
    wr_u32(&mut mat, 0x0c, 8)?;
    wr_u64(&mut mat, 0x20, (mat_at + 0xa0) as u64)?;
    wr_u32(&mut mat, 0x28, 1)?;
    wr_u32(&mut mat, 0x2c, 8)?;
    wr_u64(&mut mat, 0x30, (mat_at + 0xc0) as u64)?;
    wr_u32(&mut mat, 0x38, 1)?;
    wr_u32(&mut mat, 0x3c, 8)?;
    wr_u32(&mut mat, 0x60, 0x0001_0100)?;
    wr_u64(&mut mat, 0x68, (mat_at + 0xe8) as u64)?;
    wr_u32(&mut mat, 0x70, 1)?;
    wr_u32(&mut mat, 0x74, 4)?;
    wr_u64(&mut mat, 0x78, ui_off)?;
    wr_u64(&mut mat, 0x88, (mat_at + 0x90) as u64)?;
    wr_u32(&mut mat, 0x90, 0x0101_0202)?;
    wr_u64(&mut mat, 0x98, tex_off)?;
    wr_u64(&mut mat, 0xa0, (mat_at + 0xa8) as u64)?;
    wr_u64(&mut mat, 0xc0, (mat_at + 0xc8) as u64)?;
    let u0: f32 = cfg.uv_offset.0;
    let v0: f32 = cfg.uv_offset.1;
    let u1: f32 = u0 + cfg.uv_scale.0;
    let v1: f32 = v0 + cfg.uv_scale.1;
    wr_f32(&mut mat, 0xc8, u0)?;
    wr_f32(&mut mat, 0xcc, v0)?;
    wr_f32(&mut mat, 0xd0, u1)?;
    wr_f32(&mut mat, 0xd4, v0)?;
    wr_f32(&mut mat, 0xd8, u0)?;
    wr_f32(&mut mat, 0xdc, v1)?;
    wr_f32(&mut mat, 0xe0, u1)?;
    wr_f32(&mut mat, 0xe4, v1)?;
    p.put(mat_at, &mat)?;

    fill_dict(&mut p, &mut head, D0, &d0, &n0, delta, name_off, pane_at, cfg.hash)?;
    fill_dict(&mut p, &mut head, D1, &d1, &n1, delta, name_off, vis_at, cfg.hash)?;
    fill_dict(&mut p, &mut head, D2, &d2, &n2, delta, name_off, pic_at, cfg.hash)?;
    fill_v300(&mut p, &mut head, v300_at, &v300, v_idx)?;
    let mut new_mats: Vec<u64> = mats.clone();
    new_mats.push(mat_at as u64);
    p.put_u64s(mats_at, &new_mats)?;
    wr_u64(&mut head, MAT, mats_at as u64)?;
    wr_u32(&mut head, MAT + 8, to32(m_cnt + 1)?)?;
    grow_ancestors(&mut head, &d0, cfg.ancestors, c0)?;

    let out: Vec<u8> = p.finish(head, delta)?;
    verify_buil(&out)?;
    check_last(&out, &[D0, D1, D2], cfg.name)?;
    let pv: PictureView = picture_view(&out, cfg.name)?;
    if pv.tex != cfg.tex || pv.pic_vis as usize != c1 || pv.mat_idx as usize != m_cnt {
        return Err(E::Format("flare buil: new Picture links mismatch"));
    }
    Ok(out)
}

pub fn set_picture_uv_u1(raw: &mut [u8], name: &str, expected: f32, next: f32) -> Res<()> {
    let d1: Dict = read_dict(raw, D1)?;
    let v_idx: usize = need(raw, &d1, name, "visual")?;
    let vis: usize = d1.obj(v_idx)?;
    let mat_idx: usize = rd_u32(raw, vis + 0x14)? as usize;
    let m_ptr: usize = rd_addr(raw, MAT)?;
    let m_cnt: usize = rd_u32(raw, MAT + 8)? as usize;
    if mat_idx >= m_cnt {
        return Err(E::Format("flare buil: material index out of range"));
    }
    let mat: usize = usize::try_from(rd_u64(raw, m_ptr + mat_idx * 8)?).map_err(|_| E::Format("flare buil: material ptr overflow"))?;
    for off in [mat + 0xd0, mat + 0xe0] {
        let got: f32 = rd_f32(raw, off)?;
        if (got - expected).abs() > 0.001 {
            return Err(E::Msg(format!("flare buil: unexpected uv at {off:#x}: {got} (expected {expected})")));
        }
        wr_f32(raw, off, next)?;
    }
    Ok(())
}

fn check_last(d: &[u8], dicts: &[usize], name: &str) -> Res<()> {
    for off in dicts {
        let dict: Dict = read_dict(d, *off)?;
        let last: u64 = *dict.names.last().ok_or(E::Format("heat buil: empty dict after append"))?;
        let at: usize = usize::try_from(last).map_err(|_| E::Format("heat buil: pointer does not fit usize"))?;
        if cstr(d, at)? != name {
            return Err(E::Msg(format!("heat buil: dict at {off:#x} does not end with {name}")));
        }
    }
    Ok(())
}

pub fn verify_buil(d: &[u8]) -> Res<()> {
    let h: Hdr = read_hdr(d)?;
    if rd_u32(d, 0x08)? as usize != d.len() {
        return Err(E::Format("heat buil: file_size does not match length"));
    }
    let sp_sz: usize = rd_u32(d, h.sec_off + h.sec_sz + 8)? as usize;
    let sp_off64: usize = rd_addr(d, h.sec_off + h.sec_sz + 16)?;
    if sp_off64 != h.sp_off || h.sp_off + sp_sz != d.len() {
        return Err(E::Format("heat buil: StringPool bounds mismatch"));
    }
    let in_def = |v: usize| -> bool { (DEF_OFF..h.sp_off).contains(&v) };
    let in_sp = |v: u64| -> bool { v >= h.sp_off as u64 && v < d.len() as u64 };
    for off in [D0, D1, D2, D3] {
        let dict: Dict = read_dict(d, off)?;
        if dict.cnt() == 0 {
            continue;
        }
        if !in_def(rd_addr(d, off)?) || !in_def(rd_addr(d, off + 8)?) || !in_def(rd_addr(d, off + 16)?) {
            return Err(E::Msg(format!("heat buil: dict at {off:#x} arrays outside Default")));
        }
        for i in 0..dict.cnt() {
            if !in_sp(dict.names[i]) {
                return Err(E::Msg(format!("heat buil: dict at {off:#x} name {i} outside StringPool")));
            }
            cstr(d, dict.names[i] as usize)?;
            if !in_def(dict.obj(i)?) {
                return Err(E::Msg(format!("heat buil: dict at {off:#x} object {i} outside Default")));
            }
        }
    }
    let c0: usize = rd_u32(d, D0 + 24)? as usize;
    let c1: usize = rd_u32(d, D1 + 24)? as usize;
    let v_ptr: usize = rd_addr(d, V300)?;
    if !in_def(v_ptr) || rd_u32(d, V300 + 8)? as usize != c1 || rd_u32(d, V300 + 12)? != 4 {
        return Err(E::Format("heat buil: 0x300 array mismatch"));
    }
    let m_cnt: usize = rd_u32(d, MAT + 8)? as usize;
    if m_cnt > 0 {
        let m_ptr: usize = rd_addr(d, MAT)?;
        if !in_def(m_ptr) {
            return Err(E::Format("heat buil: material table outside Default"));
        }
        for i in 0..m_cnt {
            if !in_def(rd_addr(d, m_ptr + i * 8)?) {
                return Err(E::Format("heat buil: material outside Default"));
            }
        }
    }
    let d0: Dict = read_dict(d, D0)?;
    for i in 0..c0 {
        let end: usize = rd_u32(d, d0.obj(i)? + 0x34)? as usize;
        if end <= i || end > c0 {
            return Err(E::Msg(format!("heat buil: pane {i} end_subtree_idx {end} out of range")));
        }
    }
    let d3: Dict = read_dict(d, D3)?;
    if let Some(i) = d3.cnt().checked_sub(1) {
        let tb: usize = d3.obj(i)?;
        for f in [0x00usize, 0x10, 0x18] {
            let v: u64 = rd_u64(d, tb + f)?;
            if !in_sp(v) {
                return Err(E::Msg(format!("heat buil: textbox {i} +{f:#x} outside StringPool")));
            }
            cstr(d, v as usize)?;
        }
    }
    Ok(())
}

fn pane_view_at(d: &[u8], d0: &Dict, idx: usize) -> Res<PaneView> {
    let o: usize = d0.obj(idx)?;
    Ok(PaneView {
        idx,
        scale: (rd_f32(d, o + 0x10)?, rd_f32(d, o + 0x14)?),
        pos: (rd_f32(d, o + 0x1c)?, rd_f32(d, o + 0x20)?),
        parent: rd_u32(d, o + 0x28)?,
        wh: (rd_f32(d, o + 0x2c)?, rd_f32(d, o + 0x30)?),
        end: rd_u32(d, o + 0x34)?,
        vis: rd_u16(d, o + 0x3c)?,
        kind_idx: rd_u16(d, o + 0x42)?,
    })
}

pub fn pane_names(d: &[u8]) -> Res<Vec<String>> {
    let d0: Dict = read_dict(d, D0)?;
    d0.names
        .iter()
        .map(|p| -> Res<String> {
            let at: usize = usize::try_from(*p).map_err(|_| cut())?;
            Ok(cstr(d, at)?.to_string())
        })
        .collect()
}

pub fn pane_view(d: &[u8], name: &str) -> Res<PaneView> {
    let d0: Dict = read_dict(d, D0)?;
    let idx: usize = need(d, &d0, name, "pane")?;
    pane_view_at(d, &d0, idx)
}

pub fn textbox_view(d: &[u8], name: &str) -> Res<TextBoxView> {
    let pane: PaneView = pane_view(d, name)?;
    let d3: Dict = read_dict(d, D3)?;
    let tb: usize = d3.obj(pane.kind_idx as usize)?;
    Ok(TextBoxView {
        pane,
        font: cstr(d, rd_addr(d, tb)?)?.to_string(),
        font_size: (rd_f32(d, tb + 0x08)?, rd_f32(d, tb + 0x0c)?),
        text: cstr(d, rd_addr(d, tb + 0x18)?)?.to_string(),
        link: (rd_u32(d, tb + 0x88)?, rd_u32(d, tb + 0x8c)?),
    })
}

pub fn picture_view(d: &[u8], name: &str) -> Res<PictureView> {
    let pane: PaneView = pane_view(d, name)?;
    let d1: Dict = read_dict(d, D1)?;
    let d2: Dict = read_dict(d, D2)?;
    let vis: usize = d1.obj(pane.vis as usize)?;
    let pic: usize = d2.obj(pane.kind_idx as usize)?;
    let mat_idx: u32 = rd_u32(d, vis + 0x14)?;
    let mat: usize = rd_addr(d, rd_addr(d, MAT)? + mat_idx as usize * 8)?;
    let uv_table: [u8; 16] = rd::<16>(d, mat + 0x30)?;
    let (uv_scale, uv_offset): ((f32, f32), (f32, f32)) = if rd_u64(d, mat + 0x30)? != 0 {
        let u0: f32 = rd_f32(d, mat + 0xc8)?;
        let v0: f32 = rd_f32(d, mat + 0xcc)?;
        let u1: f32 = rd_f32(d, mat + 0xd0)?;
        let v1: f32 = rd_f32(d, mat + 0xdc)?;
        ((u1 - u0, v1 - v0), (u0, v0))
    } else {
        ((rd_f32(d, vis + 0x58)?, rd_f32(d, vis + 0x5c)?), (rd_f32(d, vis + 0x60)?, rd_f32(d, vis + 0x64)?))
    };
    Ok(PictureView {
        pane,
        color_mode: rd_u32(d, vis + 0x10)?,
        mat_idx,
        uv_scale,
        uv_offset,
        pic_vis: rd_u32(d, pic + 0x10)?,
        tex: cstr(d, rd_addr(d, mat + 0x98)?)?.to_string(),
        uv_table,
    })
}

fn sarc_hash(name: &str, key: u32) -> u32 {
    name.bytes().fold(0u32, |h, c| h.wrapping_mul(key).wrapping_add(c as u32))
}

pub fn write_sarc_aligned(entries: &[Entry], hash_key: u32, align: usize, data_off_align: usize) -> Res<Vec<u8>> {
    if align == 0 || data_off_align == 0 || entries.len() > u16::MAX as usize {
        return Err(E::Format("heat buil: bad SARC write parameters"));
    }
    let mut names: Vec<u8> = Vec::new();
    let mut name_offs: Vec<usize> = Vec::with_capacity(entries.len());
    for e in entries {
        name_offs.push(names.len() / 4);
        names.extend_from_slice(e.name.as_bytes());
        names.push(0);
        names.resize(names.len().div_ceil(4) * 4, 0);
    }
    let sfat_size: usize = 12 + entries.len() * 16;
    let sfnt_size: usize = 8 + names.len();
    let data_off: usize = (0x14 + sfat_size + sfnt_size).div_ceil(data_off_align) * data_off_align;
    let mut blob: Vec<u8> = Vec::new();
    let mut nodes: Vec<u8> = Vec::with_capacity(entries.len() * 16);
    for (e, noff) in entries.iter().zip(name_offs) {
        blob.resize(blob.len().div_ceil(align) * align, 0);
        let start: usize = blob.len();
        blob.extend_from_slice(&e.data);
        nodes.extend_from_slice(&sarc_hash(&e.name, hash_key).to_le_bytes());
        nodes.extend_from_slice(&(0x0100_0000u32 | to32(noff)?).to_le_bytes());
        nodes.extend_from_slice(&to32(start)?.to_le_bytes());
        nodes.extend_from_slice(&to32(blob.len())?.to_le_bytes());
    }
    let total: usize = data_off + blob.len();
    let mut out: Vec<u8> = Vec::with_capacity(total);
    out.extend_from_slice(b"SARC");
    out.extend_from_slice(&0x14u16.to_le_bytes());
    out.extend_from_slice(&0xfeffu16.to_le_bytes());
    out.extend_from_slice(&to32(total)?.to_le_bytes());
    out.extend_from_slice(&to32(data_off)?.to_le_bytes());
    out.extend_from_slice(&0x0100u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(b"SFAT");
    out.extend_from_slice(&12u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&hash_key.to_le_bytes());
    out.extend_from_slice(&nodes);
    out.extend_from_slice(b"SFNT");
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&names);
    out.resize(data_off, 0);
    out.extend_from_slice(&blob);
    Ok(out)
}

pub fn sarc_hash_key(raw: &[u8]) -> Res<u32> {
    let sfat: usize = rd_u16(raw, 4)? as usize;
    if raw.get(sfat..sfat + 4) != Some(b"SFAT".as_slice()) {
        return Err(E::Format("heat buil: missing SFAT"));
    }
    rd_u32(raw, sfat + 8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::romfs::Romfs;
    use crate::sarc;
    use std::path::PathBuf as PB;

    const BLARC: &str = "UI/Layout2Archive/Common.Product.100.Nin_Ounce_NVN2.blarc.zs";

    fn romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn by_name<'a>(es: &'a [Entry], name: &str) -> &'a [u8] {
        &es.iter().find(|e| e.name == name).unwrap().data
    }

    #[test]
    fn sarc_writer_aligns_members_and_round_trips() {
        let es: Vec<Entry> = vec![
            Entry { name: "a.buil".to_string(), data: vec![1, 2, 3] },
            Entry { name: "b.buil".to_string(), data: vec![4; 17] },
            Entry { name: "a.buil".to_string(), data: vec![5; 2] },
        ];
        let out: Vec<u8> = write_sarc_aligned(&es, 0x65, 16, 16).unwrap();
        assert_eq!(sarc::parse(&out).unwrap(), es);
        assert_eq!(sarc_hash_key(&out).unwrap(), 0x65);
        let data_off: usize = rd_u32(&out, 12).unwrap() as usize;
        assert_eq!(data_off % 16, 0);
        for i in 0..es.len() {
            assert_eq!(rd_u32(&out, 0x14 + 12 + i * 16 + 8).unwrap() % 16, 0);
        }
        assert_eq!(rd_u32(&out, 0x14 + 12).unwrap(), sarc::name_hash("a.buil"));
        assert!(write_sarc_aligned(&es, 0x65, 0, 16).is_err());
    }

    #[test]
    fn real_romfs_common_blarc_noop_repack_is_byte_identical() {
        let Some(mut rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read_zs(BLARC).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let key: u32 = sarc_hash_key(&raw).unwrap();
        assert_eq!(key, 0x65);
        let out: Vec<u8> = write_sarc_aligned(&es, key, 16, 16).unwrap();
        assert_eq!(out.len(), raw.len());
        assert!(out == raw, "{}", sarc::explain(&raw, &out));
    }

    #[test]
    fn real_romfs_every_vanilla_buil_passes_verify() {
        let Some(mut rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read_zs(BLARC).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        for name in ["PlayerStatus_00.buil", "MenuOverlay_00.buil", "GameOver_00.buil", "StaffRollEnd_00.buil", "PaItemBtn_00.buil"] {
            verify_buil(by_name(&es, name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn real_romfs_append_textbox_and_picture_keep_template_and_link_indices() {
        let Some(mut rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read_zs(BLARC).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let src: &[u8] = by_name(&es, "MenuOverlay_00.buil");
        let before: TextBoxView = textbox_view(src, "T_Slash_00").unwrap();
        let cfg: TextBoxSpec = TextBoxSpec {
            template: "T_Slash_00",
            name: "T_Num_00",
            hash: 0xc458783355f6daf2,
            parent: 0,
            ancestors: &[0],
            pos: (12.0, -34.0),
            wh: (96.0, 64.0),
            font: Some("Number"),
            font_size: Some((56.0, 56.0)),
            scale: None,
            text: Some("*"),
            alpha: None,
        };
        let out: Vec<u8> = append_textbox(src, &cfg).unwrap();
        let after: TextBoxView = textbox_view(&out, "T_Slash_00").unwrap();
        assert_eq!(before, after);
        let n: usize = pane_names(src).unwrap().len();
        let tv: TextBoxView = textbox_view(&out, "T_Num_00").unwrap();
        assert_eq!(tv.pane.idx, n);
        assert_eq!(tv.pane.pos, (12.0, -34.0));
        assert_eq!(tv.pane.wh, (96.0, 64.0));
        assert_eq!(tv.pane.end as usize, n + 1);
        assert_eq!(tv.font, "Number");
        assert_eq!(tv.text, "*");
        assert_eq!(tv.font_size, (56.0, 56.0));
        assert_eq!(pane_view(&out, "RootPane").unwrap().end as usize, n + 1);
        assert!(append_textbox(&out, &cfg).is_err());
        let bad: TextBoxSpec = TextBoxSpec { name: "T_Total_00", ancestors: &[0, 0], ..cfg };
        assert!(append_textbox(src, &bad).is_err());
        let missing: TextBoxSpec = TextBoxSpec { template: "T_Nope_00", ..cfg };
        assert!(append_textbox(src, &missing).is_err());

        let go: &[u8] = by_name(&es, "GameOver_00.buil");
        let pc: PictureSpec = PictureSpec {
            template: "P_CaptureBG_00",
            name: "P_Icon_01",
            hash: 0x196ea1ef5d79f285,
            parent: 9,
            ancestors: &[0, 9],
            pos: (1848.0, 822.0),
            wh: (202.0, 323.0),
            tex: "SelectItemBase_00",
            uv_scale: (5.0 / 12.0, 1.0),
            uv_offset: (7.0 / 12.0, 0.0),
            color_mode: 0x001c4bb1,
        };
        let tpl_before: PictureView = picture_view(go, "P_CaptureBG_00").unwrap();
        let go_out: Vec<u8> = append_picture(go, &pc).unwrap();
        assert_eq!(picture_view(&go_out, "P_CaptureBG_00").unwrap(), tpl_before);
        let pv: PictureView = picture_view(&go_out, "P_Icon_01").unwrap();
        assert_eq!(pv.tex, "SelectItemBase_00");
        assert_eq!(pv.color_mode, 0x001c4bb1);
        assert!((pv.uv_scale.0 - 5.0 / 12.0).abs() < 1e-6);
        assert_eq!(pv.uv_scale.1, 1.0);
        assert_eq!(pv.uv_offset, (7.0 / 12.0, 0.0));
        assert_ne!(pv.uv_table, [0u8; 16]);
        assert_eq!(pv.pane.pos, (1848.0, 822.0));
        assert_eq!(pv.pane.parent, 9);
    }
}
