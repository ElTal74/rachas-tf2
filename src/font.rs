// Fuentes: carga (mapeada en memoria), elección de glifos con respaldo y dibujo de texto.
use crate::sys::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use tiny_skia::{FillRule, Mask, Path as SkPath, PathBuilder, Transform};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

thread_local! {
    static MAPPED: RefCell<HashMap<PathBuf, &'static [u8]>> = RefCell::new(HashMap::new());
    static GLYPHS: RefCell<HashMap<(u32, u16, u32, u8), Rc<GlyphBitmap>>> = RefCell::new(HashMap::new());
}

/// Proyecta un archivo en memoria (solo se leen de disco las partes que se usan).
fn map_file(path: &Path) -> Option<&'static [u8]> {
    if let Some(d) = MAPPED.with(|m| m.borrow().get(path).copied()) {
        return Some(d);
    }
    unsafe {
        let w = wide(&path.to_string_lossy());
        let f = CreateFileW(w.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_DELETE, std::ptr::null(), OPEN_EXISTING, 0, 0);
        if f == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut size: i64 = 0;
        if GetFileSizeEx(f, &mut size) == 0 || size <= 0 || size > 512 * 1024 * 1024 {
            CloseHandle(f);
            return None;
        }
        let m = CreateFileMappingW(f, std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        CloseHandle(f);
        if m == 0 {
            return None;
        }
        let p = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(m);
        if p.is_null() {
            return None;
        }
        let s: &'static [u8] = std::slice::from_raw_parts(p as *const u8, size as usize);
        MAPPED.with(|mm| mm.borrow_mut().insert(path.to_path_buf(), s));
        Some(s)
    }
}

pub struct Font {
    pub face: Face<'static>,
    pub id: u32,
    pub upem: f32,
    /// Altura de las mayúsculas en unidades de la fuente
    pub cap: f32,
    pub ascender: f32,
    pub descender: f32,
    pub name: String,
}

impl Font {
    pub fn load(path: &Path, index: u32, variations: &[(&[u8; 4], f32)]) -> Option<Rc<Font>> {
        let data = map_file(path)?;
        let mut face = Face::parse(data, index).ok()?;
        for (tag, v) in variations {
            let _ = face.set_variation(Tag::from_bytes(tag), *v);
        }
        let upem = face.units_per_em() as f32;
        let mut cap = 0.0;
        if let Some(h) = face.glyph_index('H') {
            if let Some(bb) = face.glyph_bounding_box(h) {
                cap = (bb.y_max - bb.y_min.max(0)) as f32;
            }
        }
        if cap < upem * 0.2 {
            cap = face.capital_height().map(|c| c as f32).filter(|c| *c > 0.0).unwrap_or(upem * 0.7);
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        Some(Rc::new(Font {
            ascender: face.ascender() as f32,
            descender: face.descender() as f32,
            face,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            upem,
            cap,
            name,
        }))
    }

    pub fn glyph(&self, c: char) -> Option<GlyphId> {
        self.face.glyph_index(c).filter(|g| g.0 != 0)
    }

    pub fn advance(&self, g: GlyphId) -> f32 {
        self.face.glyph_hor_advance(g).unwrap_or(0) as f32
    }

    pub fn kern(&self, a: GlyphId, b: GlyphId) -> f32 {
        if let Some(k) = self.face.tables().kern {
            for st in k.subtables {
                if st.horizontal && !st.variable {
                    if let Some(v) = st.glyphs_kerning(a, b) {
                        return v as f32;
                    }
                }
            }
        }
        0.0
    }
}

pub fn windows_fonts() -> PathBuf {
    let w = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    PathBuf::from(w).join("Fonts")
}

/// Fuente principal + fuentes de respaldo para letras que no tenga.
#[derive(Clone)]
pub struct FontSet {
    pub fonts: Vec<Rc<Font>>,
    /// Si la principal no tiene una letra con tilde, se usa la letra sin tilde
    pub strip_accents: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum SizeMode {
    /// El tamaño es el "em" de la fuente (texto de interfaz)
    Em,
    /// El tamaño es la altura de las mayúsculas (contador)
    Cap,
}

pub struct Placed {
    pub font: usize,
    pub glyph: GlyphId,
    pub x: f32,
    pub scale: f32,
}

impl FontSet {
    pub fn new(fonts: Vec<Rc<Font>>) -> FontSet {
        FontSet { fonts, strip_accents: false }
    }

    pub fn primary(&self) -> Option<&Rc<Font>> {
        self.fonts.first()
    }

    fn pick(&self, c: char) -> Option<(usize, GlyphId)> {
        if let Some(f) = self.fonts.first() {
            if let Some(g) = f.glyph(c) {
                return Some((0, g));
            }
            if self.strip_accents {
                if let Some(b) = crate::util::strip_accent(c) {
                    if let Some(g) = f.glyph(b) {
                        return Some((0, g));
                    }
                }
            }
        }
        for (i, f) in self.fonts.iter().enumerate().skip(1) {
            if let Some(g) = f.glyph(c) {
                return Some((i, g));
            }
        }
        None
    }

    pub fn scale_for(&self, font: usize, size: f32, mode: SizeMode) -> f32 {
        let f = &self.fonts[font];
        match mode {
            SizeMode::Em => size / f.upem,
            SizeMode::Cap => size / f.cap.max(1.0),
        }
    }

    /// Coloca los glifos de una línea de texto. Devuelve los glifos y el avance total.
    pub fn layout(&self, text: &str, size: f32, mode: SizeMode, spacing: f32) -> (Vec<Placed>, f32) {
        let mut out = Vec::with_capacity(text.len());
        let mut x = 0.0f32;
        let mut prev: Option<(usize, GlyphId)> = None;
        for c in text.chars() {
            if c == '\n' || c == '\r' {
                continue;
            }
            let (fi, g) = match self.pick(c) {
                Some(v) => v,
                None => match self.pick('?') {
                    Some(v) => v,
                    None => continue,
                },
            };
            let s = self.scale_for(fi, size, mode);
            if let Some((pf, pg)) = prev {
                if pf == fi {
                    x += self.fonts[fi].kern(pg, g) * s;
                }
            }
            out.push(Placed { font: fi, glyph: g, x, scale: s });
            x += self.fonts[fi].advance(g) * s + spacing;
            prev = Some((fi, g));
        }
        if !out.is_empty() {
            x -= spacing;
        }
        (out, x)
    }

    pub fn measure(&self, text: &str, size: f32, mode: SizeMode) -> f32 {
        self.layout(text, size, mode, 0.0).1
    }

    /// Contorno del texto con la línea base en y=0 y el inicio en x=0.
    pub fn text_path(&self, text: &str, size: f32, mode: SizeMode, spacing: f32) -> Option<SkPath> {
        let (glyphs, _) = self.layout(text, size, mode, spacing);
        let mut pb = PathBuilder::new();
        for p in &glyphs {
            let mut sink = Sink { pb: &mut pb, s: p.scale, x: p.x, y: 0.0 };
            self.fonts[p.font].face.outline_glyph(p.glyph, &mut sink);
        }
        pb.finish()
    }

    /// Altura de mayúsculas (en px) de la fuente principal para un tamaño "em".
    pub fn cap_px(&self, size: f32) -> f32 {
        match self.fonts.first() {
            Some(f) => f.cap * size / f.upem,
            None => size * 0.7,
        }
    }
}

struct Sink<'a> {
    pb: &'a mut PathBuilder,
    s: f32,
    x: f32,
    y: f32,
}

impl OutlineBuilder for Sink<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.x + x * self.s, self.y - y * self.s);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(self.x + x1 * self.s, self.y - y1 * self.s, self.x + x * self.s, self.y - y * self.s);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.x + x1 * self.s,
            self.y - y1 * self.s,
            self.x + x2 * self.s,
            self.y - y2 * self.s,
            self.x + x * self.s,
            self.y - y * self.s,
        );
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

// ------------------------------------------------------------------ glifos en caché (interfaz)

pub struct GlyphBitmap {
    pub w: i32,
    pub h: i32,
    pub left: i32,
    pub top: i32,
    pub data: Vec<u8>,
}

fn gamma_lut() -> &'static [u8; 256] {
    static LUT: std::sync::OnceLock<[u8; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = ((i as f32 / 255.0).powf(0.82) * 255.0).round() as u8;
        }
        t
    })
}

pub fn glyph_bitmap(font: &Font, g: GlyphId, scale: f32, sub: u8) -> Rc<GlyphBitmap> {
    let key = (font.id, g.0, (scale * 65536.0) as u32, sub);
    if let Some(b) = GLYPHS.with(|c| c.borrow().get(&key).cloned()) {
        return b;
    }
    let mut pb = PathBuilder::new();
    {
        let mut sink = Sink { pb: &mut pb, s: scale, x: sub as f32 / 4.0, y: 0.0 };
        font.face.outline_glyph(g, &mut sink);
    }
    let bmp = match pb.finish() {
        Some(path) => {
            let b = path.bounds();
            let l = b.left().floor() as i32;
            let t = b.top().floor() as i32;
            let w = (b.right().ceil() as i32 - l + 1).max(1);
            let h = (b.bottom().ceil() as i32 - t + 1).max(1);
            match Mask::new(w as u32, h as u32) {
                Some(mut m) => {
                    m.fill_path(&path, FillRule::Winding, true, Transform::from_translate(-l as f32, -t as f32));
                    let lut = gamma_lut();
                    let data: Vec<u8> = m.data().iter().map(|&v| lut[v as usize]).collect();
                    GlyphBitmap { w, h, left: l, top: t, data }
                }
                None => GlyphBitmap { w: 0, h: 0, left: 0, top: 0, data: Vec::new() },
            }
        }
        None => GlyphBitmap { w: 0, h: 0, left: 0, top: 0, data: Vec::new() },
    };
    let rc = Rc::new(bmp);
    GLYPHS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 6000 {
            c.clear();
        }
        c.insert(key, rc.clone());
    });
    rc
}

pub fn clear_glyph_cache() {
    GLYPHS.with(|c| c.borrow_mut().clear());
}

// ------------------------------------------------------------------ fuentes de la interfaz

pub struct UiFonts {
    pub regular: FontSet,
    pub semibold: FontSet,
    pub bold: FontSet,
    /// Fuente de TF2 para títulos (si se encuentra)
    pub display: Option<FontSet>,
}

fn load_first(cands: &[(&str, u32, &[(&[u8; 4], f32)])]) -> Option<Rc<Font>> {
    let dir = windows_fonts();
    for (file, idx, var) in cands {
        let p = dir.join(file);
        if p.is_file() {
            if let Some(f) = Font::load(&p, *idx, var) {
                return Some(f);
            }
        }
    }
    None
}

/// Fuentes de respaldo para chino, japonés, coreano y símbolos (en orden según el idioma).
pub fn cjk_fallbacks(lang: &str, bold: bool) -> Vec<Rc<Font>> {
    let zh: Vec<(&str, u32, &[(&[u8; 4], f32)])> = if bold { vec![("msyhbd.ttc", 0, &[]), ("msyh.ttc", 0, &[])] } else { vec![("msyh.ttc", 0, &[])] };
    let ja: Vec<(&str, u32, &[(&[u8; 4], f32)])> =
        if bold { vec![("YuGothB.ttc", 0, &[]), ("meiryob.ttc", 0, &[]), ("YuGothM.ttc", 0, &[])] } else { vec![("YuGothM.ttc", 0, &[]), ("meiryo.ttc", 0, &[])] };
    let ko: Vec<(&str, u32, &[(&[u8; 4], f32)])> = if bold { vec![("malgunbd.ttf", 0, &[]), ("malgun.ttf", 0, &[])] } else { vec![("malgun.ttf", 0, &[])] };
    let order: Vec<&Vec<(&str, u32, &[(&[u8; 4], f32)])>> = match lang {
        "ja" => vec![&ja, &zh, &ko],
        "ko" => vec![&ko, &zh, &ja],
        _ => vec![&zh, &ja, &ko],
    };
    let mut out = Vec::new();
    for group in order {
        if let Some(f) = load_first(group) {
            out.push(f);
        }
    }
    if let Some(f) = load_first(&[("seguisym.ttf", 0, &[])]) {
        out.push(f);
    }
    out
}

impl UiFonts {
    pub fn load(lang: &str, tf2_display: Option<PathBuf>) -> UiFonts {
        let reg = load_first(&[("SegUIVar.ttf", 0, &[(b"wght", 400.0)]), ("segoeui.ttf", 0, &[]), ("arial.ttf", 0, &[])]);
        let semi = load_first(&[("SegUIVar.ttf", 0, &[(b"wght", 600.0)]), ("seguisb.ttf", 0, &[]), ("segoeuib.ttf", 0, &[]), ("arialbd.ttf", 0, &[])]);
        let bold = load_first(&[("SegUIVar.ttf", 0, &[(b"wght", 700.0)]), ("segoeuib.ttf", 0, &[]), ("arialbd.ttf", 0, &[])]);
        let mk = |main: Option<Rc<Font>>, b: bool| {
            let mut v = Vec::new();
            if let Some(m) = main {
                v.push(m);
            }
            v.extend(cjk_fallbacks(lang, b));
            FontSet::new(v)
        };
        let display = tf2_display.and_then(|p| Font::load(&p, 0, &[])).map(|f| {
            let mut v = vec![f];
            if let Some(b) = load_first(&[("seguibl.ttf", 0, &[]), ("segoeuib.ttf", 0, &[])]) {
                v.push(b);
            }
            v.extend(cjk_fallbacks(lang, true));
            let mut s = FontSet::new(v);
            s.strip_accents = true;
            s
        });
        UiFonts { regular: mk(reg, false), semibold: mk(semi, true), bold: mk(bold, true), display }
    }
}

/// Fuentes del contador: la elegida + respaldo para cirílico y CJK.
pub fn overlay_fontset(choice: &str, custom: &str, tf: Option<&Path>, lang: &str) -> (FontSet, String) {
    let dir = windows_fonts();
    let mut desc = String::new();
    let main: Option<Rc<Font>> = match choice {
        "file" => {
            let p = PathBuf::from(custom.trim().trim_matches('"'));
            let f = if p.is_file() { Font::load(&p, 0, &[]) } else { None };
            if f.is_some() {
                desc = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            }
            f
        }
        "impact" => Font::load(&dir.join("impact.ttf"), 0, &[]),
        "arialblack" => Font::load(&dir.join("ariblk.ttf"), 0, &[]),
        "segoeblack" => Font::load(&dir.join("seguibl.ttf"), 0, &[]),
        "bahnschrift" => Font::load(&dir.join("bahnschrift.ttf"), 0, &[(b"wght", 700.0)]),
        other => {
            let file = match other {
                "tf2secondary" => "tf2secondary.ttf",
                "tf2" => "tf2.ttf",
                "tf2professor" => "tf2professor.ttf",
                _ => "tf2build.ttf",
            };
            let p = crate::locate::find_game_font(file, tf);
            let f = p.as_ref().and_then(|p| Font::load(p, 0, &[]));
            if let (Some(_), Some(p)) = (&f, &p) {
                desc = p.to_string_lossy().to_string();
            }
            f
        }
    };
    let mut fonts = Vec::new();
    let has_main = main.is_some();
    if let Some(m) = main {
        if desc.is_empty() {
            desc = m.name.clone();
        }
        fonts.push(m);
    } else {
        // Si no se encuentra la fuente de TF2, una gruesa de Windows
        for f in ["ariblk.ttf", "seguibl.ttf", "impact.ttf", "arialbd.ttf"] {
            if let Some(x) = Font::load(&dir.join(f), 0, &[]) {
                desc = format!("{} (fallback)", f);
                fonts.push(x);
                break;
            }
        }
    }
    for f in ["seguibl.ttf", "ariblk.ttf"] {
        if let Some(x) = Font::load(&dir.join(f), 0, &[]) {
            fonts.push(x);
            break;
        }
    }
    fonts.extend(cjk_fallbacks(lang, true));
    let mut set = FontSet::new(fonts);
    set.strip_accents = has_main;
    (set, desc)
}
