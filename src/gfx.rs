// Dibujo por software: lienzo con rectángulos redondeados suaves, sombras, texto,
// desenfoque y paso a ventanas de Windows (DIB / ventanas con transparencia).
use crate::font::{glyph_bitmap, FontSet, GlyphBitmap, SizeMode};
use crate::sys::*;
use tiny_skia::{Paint, Path, Pixmap, PixmapPaint, Shader, Stroke, Transform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Col {
    pub const fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Col {
        Col { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: a as f32 / 255.0 }
    }
    pub const fn hex(v: u32) -> Col {
        Col::rgba8((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
    }
    pub const fn hexa(v: u32, a: f32) -> Col {
        let c = Col::hex(v);
        Col { r: c.r, g: c.g, b: c.b, a }
    }
    pub fn from_rgb(c: crate::util::Rgb) -> Col {
        Col::rgba8(c.0, c.1, c.2, 255)
    }
    pub fn alpha(self, a: f32) -> Col {
        Col { a, ..self }
    }
    pub fn mul_a(self, f: f32) -> Col {
        Col { a: (self.a * f).clamp(0.0, 1.0), ..self }
    }
    pub fn lerp(a: Col, b: Col, t: f32) -> Col {
        let t = t.clamp(0.0, 1.0);
        Col { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
    }
    pub fn sk(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(self.r.clamp(0.0, 1.0), self.g.clamp(0.0, 1.0), self.b.clamp(0.0, 1.0), self.a.clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::BLACK)
    }
    pub fn luma(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }
    pub fn to_rgb(self) -> crate::util::Rgb {
        crate::util::Rgb((self.r * 255.0).round() as u8, (self.g * 255.0).round() as u8, (self.b * 255.0).round() as u8)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> R {
        R { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> R {
        R::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn offset(&self, dx: f32, dy: f32) -> R {
        R::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn intersects(&self, o: &R) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
}

pub struct Canvas {
    pub pm: Pixmap,
    /// Recorte (x0, y0, x1, y1) para las primitivas propias
    pub clip: (i32, i32, i32, i32),
}

#[inline]
fn blend(px: &mut [u8], c: &Col, cov: f32) {
    let a = c.a * cov;
    if a <= 0.0005 {
        return;
    }
    let inv = 1.0 - a;
    px[0] = (c.r * a * 255.0 + px[0] as f32 * inv + 0.5) as u8;
    px[1] = (c.g * a * 255.0 + px[1] as f32 * inv + 0.5) as u8;
    px[2] = (c.b * a * 255.0 + px[2] as f32 * inv + 0.5) as u8;
    px[3] = (a * 255.0 + px[3] as f32 * inv + 0.5) as u8;
}

/// Distancia con signo a un rectángulo redondeado centrado en el origen.
#[inline]
fn sd_rrect(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = px.abs() - hw + r;
    let qy = py.abs() - hh + r;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Aproximación de erf para sombras suaves
#[inline]
fn erf(x: f32) -> f32 {
    let s = x.signum();
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.47047 * a);
    let y = 1.0 - (0.3480242 * t - 0.0958798 * t * t + 0.7478556 * t * t * t) * (-a * a).exp();
    s * y
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        let w = w.max(1);
        let h = h.max(1);
        Canvas { pm: Pixmap::new(w, h).unwrap_or_else(|| Pixmap::new(1, 1).unwrap()), clip: (0, 0, w as i32, h as i32) }
    }

    pub fn w(&self) -> i32 {
        self.pm.width() as i32
    }
    pub fn h(&self) -> i32 {
        self.pm.height() as i32
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if self.pm.width() != w.max(1) || self.pm.height() != h.max(1) {
            *self = Canvas::new(w, h);
        }
    }

    pub fn clear(&mut self, c: Col) {
        let p = c.mul_a(1.0);
        self.pm.fill(p.sk());
    }

    pub fn reset_clip(&mut self) {
        self.clip = (0, 0, self.w(), self.h());
    }

    pub fn set_clip(&mut self, r: R) {
        let x0 = (r.x.floor() as i32).max(0);
        let y0 = (r.y.floor() as i32).max(0);
        let x1 = (r.right().ceil() as i32).min(self.w());
        let y1 = (r.bottom().ceil() as i32).min(self.h());
        self.clip = (x0, y0, x1.max(x0), y1.max(y0));
    }

    fn bounds(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> (i32, i32, i32, i32) {
        let (cx0, cy0, cx1, cy1) = self.clip;
        ((x0.floor() as i32).max(cx0), (y0.floor() as i32).max(cy0), (x1.ceil() as i32).min(cx1), (y1.ceil() as i32).min(cy1))
    }

    /// Rectángulo redondeado relleno con borde suavizado; `col_at` da el color por fila.
    fn rrect_impl(&mut self, r: R, rad: f32, top: Col, bot: Col) {
        if r.w <= 0.0 || r.h <= 0.0 || (top.a <= 0.0 && bot.a <= 0.0) {
            return;
        }
        let rad = rad.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let (x0, y0, x1, y1) = self.bounds(r.x - 1.0, r.y - 1.0, r.right() + 1.0, r.bottom() + 1.0);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = r.cx();
        let cy = r.cy();
        let hw = r.w * 0.5;
        let hh = r.h * 0.5;
        let stride = self.pm.width() as usize * 4;
        let grad = top != bot;
        let data = self.pm.data_mut();
        for y in y0..y1 {
            let py = y as f32 + 0.5 - cy;
            let col = if grad { Col::lerp(top, bot, (y as f32 + 0.5 - r.y) / r.h) } else { top };
            // Parte central de la fila (sin esquinas): relleno directo
            let in_band = py.abs() <= hh - rad - 0.5;
            let (ix0, ix1) = if in_band { (((r.x + 1.0).ceil() as i32).max(x0), ((r.right() - 1.0).floor() as i32).min(x1)) } else { (x1, x1) };
            let row = y as usize * stride;
            for x in x0..x1 {
                let cov = if x >= ix0 && x < ix1 {
                    1.0
                } else {
                    let px = x as f32 + 0.5 - cx;
                    (0.5 - sd_rrect(px, py, hw, hh, rad)).clamp(0.0, 1.0)
                };
                if cov > 0.0 {
                    let i = row + x as usize * 4;
                    blend(&mut data[i..i + 4], &col, cov);
                }
            }
        }
    }

    pub fn fill_rrect(&mut self, r: R, rad: f32, c: Col) {
        self.rrect_impl(r, rad, c, c);
    }

    pub fn fill_rrect_vgrad(&mut self, r: R, rad: f32, top: Col, bot: Col) {
        self.rrect_impl(r, rad, top, bot);
    }

    pub fn fill_rect(&mut self, r: R, c: Col) {
        self.rrect_impl(r, 0.0, c, c);
    }

    /// Borde de un rectángulo redondeado (puede ir en degradado de arriba a abajo).
    pub fn stroke_rrect_grad(&mut self, r: R, rad: f32, width: f32, top: Col, bot: Col) {
        if r.w <= 0.0 || r.h <= 0.0 || width <= 0.0 {
            return;
        }
        let rad = rad.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let (x0, y0, x1, y1) = self.bounds(r.x - 1.0, r.y - 1.0, r.right() + 1.0, r.bottom() + 1.0);
        let cx = r.cx();
        let cy = r.cy();
        let hw = r.w * 0.5;
        let hh = r.h * 0.5;
        let stride = self.pm.width() as usize * 4;
        let data = self.pm.data_mut();
        for y in y0..y1 {
            let py = y as f32 + 0.5 - cy;
            let col = Col::lerp(top, bot, (y as f32 + 0.5 - r.y) / r.h);
            let inner_band = py.abs() < hh - rad - width - 1.0;
            let row = y as usize * stride;
            for x in x0..x1 {
                let px = x as f32 + 0.5 - cx;
                if inner_band && px.abs() < hw - width - 1.0 {
                    continue;
                }
                let d = sd_rrect(px, py, hw, hh, rad);
                let cov = (0.5 - d).clamp(0.0, 1.0) * (0.5 + d + width).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let i = row + x as usize * 4;
                    blend(&mut data[i..i + 4], &col, cov);
                }
            }
        }
    }

    pub fn stroke_rrect(&mut self, r: R, rad: f32, width: f32, c: Col) {
        self.stroke_rrect_grad(r, rad, width, c, c);
    }

    /// Sombra difusa de un rectángulo redondeado.
    pub fn shadow(&mut self, r: R, rad: f32, blur: f32, c: Col) {
        if c.a <= 0.0 {
            return;
        }
        let blur = blur.max(0.5);
        let (x0, y0, x1, y1) = self.bounds(r.x - blur * 1.6, r.y - blur * 1.6, r.right() + blur * 1.6, r.bottom() + blur * 1.6);
        let cx = r.cx();
        let cy = r.cy();
        let hw = r.w * 0.5;
        let hh = r.h * 0.5;
        let rad = rad.min(hw).min(hh);
        let sigma = blur * 0.5;
        let stride = self.pm.width() as usize * 4;
        let data = self.pm.data_mut();
        for y in y0..y1 {
            let py = y as f32 + 0.5 - cy;
            let row = y as usize * stride;
            for x in x0..x1 {
                let px = x as f32 + 0.5 - cx;
                let d = sd_rrect(px, py, hw, hh, rad);
                let cov = 0.5 * (1.0 - erf(d / (sigma * std::f32::consts::SQRT_2)));
                if cov > 0.002 {
                    let i = row + x as usize * 4;
                    blend(&mut data[i..i + 4], &c, cov);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, rad: f32, c: Col) {
        self.fill_rrect(R::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, c);
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, rad: f32, w: f32, c: Col) {
        self.stroke_rrect(R::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, w, c);
    }

    /// Degradado radial suave (para fondos tipo aurora).
    pub fn radial_glow(&mut self, cx: f32, cy: f32, rad: f32, c: Col) {
        let (x0, y0, x1, y1) = self.bounds(cx - rad, cy - rad, cx + rad, cy + rad);
        let stride = self.pm.width() as usize * 4;
        let data = self.pm.data_mut();
        let inv = 1.0 / rad;
        for y in y0..y1 {
            let dy = (y as f32 + 0.5 - cy) * inv;
            let row = y as usize * stride;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5 - cx) * inv;
                let d2 = dx * dx + dy * dy;
                if d2 < 1.0 {
                    let t = 1.0 - d2;
                    let cov = t * t * (3.0 - 2.0 * t);
                    let i = row + x as usize * 4;
                    blend(&mut data[i..i + 4], &c, cov);
                }
            }
        }
    }

    pub fn fill_path(&mut self, path: &Path, c: Col, t: Transform) {
        let mut p = Paint::default();
        p.set_color(c.sk());
        p.anti_alias = true;
        self.pm.fill_path(path, &p, tiny_skia::FillRule::Winding, t, None);
    }

    pub fn fill_path_shader(&mut self, path: &Path, shader: Shader, t: Transform) {
        let p = Paint { shader, anti_alias: true, ..Default::default() };
        self.pm.fill_path(path, &p, tiny_skia::FillRule::Winding, t, None);
    }

    pub fn stroke_path(&mut self, path: &Path, width: f32, c: Col, t: Transform) {
        let mut p = Paint::default();
        p.set_color(c.sk());
        p.anti_alias = true;
        let s = Stroke { width, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        self.pm.stroke_path(path, &p, &s, t, None);
    }

    pub fn draw_pixmap(&mut self, src: &Pixmap, x: i32, y: i32, opacity: f32) {
        if opacity <= 0.0 {
            return;
        }
        let paint = PixmapPaint { opacity: opacity.min(1.0), ..Default::default() };
        self.pm.draw_pixmap(x, y, src.as_ref(), &paint, Transform::identity(), None);
    }

    pub fn draw_pixmap_scaled(&mut self, src: &Pixmap, x: f32, y: f32, scale: f32, opacity: f32) {
        let paint = PixmapPaint { opacity: opacity.clamp(0.0, 1.0), quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        self.pm.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::from_row(scale, 0.0, 0.0, scale, x, y), None);
    }

    pub fn blit_mask(&mut self, m: &GlyphBitmap, x: i32, y: i32, c: Col) {
        if m.w <= 0 {
            return;
        }
        let (cx0, cy0, cx1, cy1) = self.clip;
        let stride = self.pm.width() as usize * 4;
        let data = self.pm.data_mut();
        for j in 0..m.h {
            let yy = y + j;
            if yy < cy0 || yy >= cy1 {
                continue;
            }
            let row = yy as usize * stride;
            let mrow = (j * m.w) as usize;
            for i in 0..m.w {
                let xx = x + i;
                if xx < cx0 || xx >= cx1 {
                    continue;
                }
                let v = m.data[mrow + i as usize];
                if v != 0 {
                    let k = row + xx as usize * 4;
                    blend(&mut data[k..k + 4], &c, v as f32 / 255.0);
                }
            }
        }
    }

    /// Texto de interfaz. `y` es la línea base. Devuelve el ancho.
    pub fn text(&mut self, fs: &FontSet, s: &str, x: f32, y: f32, size: f32, c: Col) -> f32 {
        if c.a <= 0.0 || s.is_empty() {
            return fs.measure(s, size, SizeMode::Em);
        }
        let (glyphs, w) = fs.layout(s, size, SizeMode::Em, 0.0);
        let by = y.round() as i32;
        for g in &glyphs {
            let gx = x + g.x;
            let ix = gx.floor();
            let mut sub = ((gx - ix) * 4.0).round() as i32;
            let mut ixi = ix as i32;
            if sub >= 4 {
                sub = 0;
                ixi += 1;
            }
            let bm = glyph_bitmap(&fs.fonts[g.font], g.glyph, g.scale, sub as u8);
            self.blit_mask(&bm, ixi + bm.left, by + bm.top, c);
        }
        w
    }

    /// Texto centrado verticalmente en una caja (usa la altura de mayúsculas).
    pub fn text_in(&mut self, fs: &FontSet, s: &str, x: f32, r_y: f32, r_h: f32, size: f32, c: Col) -> f32 {
        let cap = fs.cap_px(size);
        let base = r_y + (r_h + cap) * 0.5;
        self.text(fs, s, x, base, size, c)
    }

    /// Texto recortado con "…" si no cabe.
    pub fn text_fit(&mut self, fs: &FontSet, s: &str, x: f32, y: f32, size: f32, max_w: f32, c: Col) -> f32 {
        let w = fs.measure(s, size, SizeMode::Em);
        if w <= max_w {
            return self.text(fs, s, x, y, size, c);
        }
        let chars: Vec<char> = s.chars().collect();
        let mut n = chars.len();
        while n > 0 {
            let t: String = chars[..n].iter().collect::<String>() + "…";
            if fs.measure(&t, size, SizeMode::Em) <= max_w {
                return self.text(fs, &t, x, y, size, c);
            }
            n -= 1;
        }
        0.0
    }
}

/// Parte un texto en líneas que quepan en `max_w`.
pub fn wrap_text(fs: &FontSet, s: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        // Los idiomas sin espacios (chino, japonés) se parten por caracteres
        let cjk = para.chars().any(|c| (c as u32) >= 0x2E80);
        let tokens: Vec<String> = if cjk {
            para.chars().map(|c| c.to_string()).collect()
        } else {
            let mut v = Vec::new();
            for (i, w) in para.split(' ').enumerate() {
                v.push(if i == 0 { w.to_string() } else { format!(" {}", w) });
            }
            v
        };
        for tok in tokens {
            let test = format!("{}{}", cur, tok);
            if !cur.is_empty() && fs.measure(&test, size, SizeMode::Em) > max_w {
                lines.push(cur.trim_end().to_string());
                cur = tok.trim_start().to_string();
            } else {
                cur = test;
            }
        }
        lines.push(cur);
    }
    lines
}

// ------------------------------------------------------------------ desenfoque

/// Desenfoque de caja en 3 pasadas (parecido a un gaussiano), sobre RGBA premultiplicado.
pub fn blur(pm: &mut Pixmap, radius: f32) {
    let r = radius.round() as usize;
    if r == 0 {
        return;
    }
    let w = pm.width() as usize;
    let h = pm.height() as usize;
    let data = pm.data_mut();
    let mut tmp = vec![0u8; data.len()];
    // tres pasadas con radios que suman aprox. un gaussiano
    let radii = [r * 2 / 3 + 1, r * 2 / 3 + 1, r * 2 / 3];
    for &rr in radii.iter() {
        if rr == 0 {
            continue;
        }
        box_h(data, &mut tmp, w, h, rr);
        box_v(&tmp, data, w, h, rr);
    }
}

fn box_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as u32;
    for y in 0..h {
        let row = y * w * 4;
        for ch in 0..4 {
            let mut acc: u32 = 0;
            for k in 0..=(2 * r) {
                let xi = (k as isize - r as isize).clamp(0, w as isize - 1) as usize;
                acc += src[row + xi * 4 + ch] as u32;
            }
            for x in 0..w {
                dst[row + x * 4 + ch] = (acc / div) as u8;
                let out_i = (x as isize - r as isize).clamp(0, w as isize - 1) as usize;
                let in_i = (x + r + 1).min(w - 1);
                acc = acc + src[row + in_i * 4 + ch] as u32 - src[row + out_i * 4 + ch] as u32;
            }
        }
    }
}

fn box_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as u32;
    for x in 0..w {
        for ch in 0..4 {
            let mut acc: u32 = 0;
            for k in 0..=(2 * r) {
                let yi = (k as isize - r as isize).clamp(0, h as isize - 1) as usize;
                acc += src[(yi * w + x) * 4 + ch] as u32;
            }
            for y in 0..h {
                dst[(y * w + x) * 4 + ch] = (acc / div) as u8;
                let out_i = (y as isize - r as isize).clamp(0, h as isize - 1) as usize;
                let in_i = (y + r + 1).min(h - 1);
                acc = acc + src[(in_i * w + x) * 4 + ch] as u32 - src[(out_i * w + x) * 4 + ch] as u32;
            }
        }
    }
}

// ------------------------------------------------------------------ paso a Windows

/// Mapa de bits de Windows (32 bits, de arriba a abajo) para pintar en ventanas.
pub struct Dib {
    pub hdc: HDC,
    hbmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Dib {
    pub fn new(w: i32, h: i32) -> Option<Dib> {
        unsafe {
            let screen = GetDC(0);
            let hdc = CreateCompatibleDC(screen);
            ReleaseDC(0, screen);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w.max(1);
            bi.bmiHeader.biHeight = -h.max(1);
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let hbmp = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
            if hbmp == 0 || bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old = SelectObject(hdc, hbmp);
            Some(Dib { hdc, hbmp, old, bits: bits as *mut u8, w: w.max(1), h: h.max(1) })
        }
    }

    pub fn ensure(slot: &mut Option<Dib>, w: i32, h: i32) -> bool {
        let ok = matches!(slot, Some(d) if d.w == w.max(1) && d.h == h.max(1));
        if !ok {
            *slot = Dib::new(w, h);
        }
        slot.is_some()
    }

    /// Copia un Pixmap (RGBA premultiplicado) al DIB (BGRA premultiplicado).
    pub fn upload(&mut self, pm: &Pixmap) {
        let w = (pm.width() as i32).min(self.w) as usize;
        let h = (pm.height() as i32).min(self.h) as usize;
        let src = pm.data();
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) };
        let sw = pm.width() as usize * 4;
        let dw = self.w as usize * 4;
        for y in 0..h {
            let s = &src[y * sw..y * sw + w * 4];
            let d = &mut dst[y * dw..y * dw + w * 4];
            for (dp, sp) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
                dp[0] = sp[2];
                dp[1] = sp[1];
                dp[2] = sp[0];
                dp[3] = sp[3];
            }
        }
    }

    pub fn blit_to_window(&self, hwnd: HWND) {
        unsafe {
            let dc = GetDC(hwnd);
            BitBlt(dc, 0, 0, self.w, self.h, self.hdc, 0, 0, SRCCOPY);
            ReleaseDC(hwnd, dc);
        }
    }

    /// Ventana con transparencia por píxel (WS_EX_LAYERED).
    pub fn update_layered(&self, hwnd: HWND, x: i32, y: i32, alpha: u8) -> bool {
        unsafe {
            let pt_dst = POINT { x, y };
            let size = SIZE { cx: self.w, cy: self.h };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA };
            UpdateLayeredWindow(hwnd, 0, &pt_dst, &size, self.hdc, &pt_src, 0, &blend, ULW_ALPHA) != 0
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            DeleteObject(self.hbmp);
            DeleteDC(self.hdc);
        }
    }
}

/// Captura una zona de la pantalla (para el efecto cristal del menú).
pub fn capture_screen(x: i32, y: i32, w: i32, h: i32) -> Option<Pixmap> {
    let dib = Dib::new(w, h)?;
    unsafe {
        let screen = GetDC(0);
        BitBlt(dib.hdc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(0, screen);
        GdiFlush();
    }
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let src = unsafe { std::slice::from_raw_parts(dib.bits, (w * h * 4) as usize) };
    for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
    Some(pm)
}

/// Copia el contenido de un DIB a un Pixmap (opaco).
pub fn capture_dib(dib: &Dib) -> Option<Pixmap> {
    unsafe {
        GdiFlush();
    }
    let mut pm = Pixmap::new(dib.w as u32, dib.h as u32)?;
    let src = unsafe { std::slice::from_raw_parts(dib.bits, (dib.w * dib.h * 4) as usize) };
    for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
    Some(pm)
}

/// Captura una ventana aunque esté tapada (PrintWindow con el contenido de DWM).
pub fn capture_window(hwnd: HWND) -> Option<Pixmap> {
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(hwnd, &mut r);
    }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let dib = Dib::new(w, h)?;
    unsafe {
        PrintWindow(hwnd, dib.hdc, 2);
        GdiFlush();
    }
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let src = unsafe { std::slice::from_raw_parts(dib.bits, (w * h * 4) as usize) };
    for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
    Some(pm)
}

/// Icono de Windows a partir de un Pixmap (para la bandeja y la ventana).
/// Los iconos usan alfa sin premultiplicar y una máscara a cero.
pub fn hicon_from_pixmap(pm: &Pixmap) -> HICON {
    let w = pm.width() as i32;
    let h = pm.height() as i32;
    unsafe {
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(0, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
        if color == 0 || bits.is_null() {
            return 0;
        }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        for (d, s) in dst.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
            let a = s[3] as u32;
            let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
            d[0] = un(s[2]);
            d[1] = un(s[1]);
            d[2] = un(s[0]);
            d[3] = s[3];
        }
        GdiFlush();
        let stride = ((w + 15) / 16 * 2) as usize;
        let zeros = vec![0u8; stride * h as usize];
        let mask = CreateBitmap(w, h, 1, 1, zeros.as_ptr() as *const std::ffi::c_void);
        let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&ii);
        DeleteObject(mask);
        DeleteObject(color);
        icon
    }
}
