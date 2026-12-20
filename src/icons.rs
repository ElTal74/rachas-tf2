// Iconos vectoriales (rejilla de 24x24) y el icono de la aplicación.
use crate::gfx::{Canvas, Col, R};
use tiny_skia::{Path, PathBuilder, Pixmap, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Sliders,
    Text,
    Palette,
    Target,
    Sparkle,
    Pulse,
    Speaker,
    SpeakerOff,
    Flag,
    Chart,
    Info,
    Eye,
    EyeOff,
    Monitor,
    Gear,
    Reset,
    Folder,
    Power,
    Play,
    Check,
    ChevronDown,
    ChevronRight,
    Close,
    Minimize,
    Plus,
    Globe,
    Contrast,
    Keyboard,
    Copy,
    External,
    Trash,
    Trophy,
    Skull,
    User,
    Swap,
    Crosshair,
    Undo,
    File,
    Heart,
}

fn arc(pb: &mut PathBuilder, cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, start: bool) {
    let steps = (((a1 - a0).abs() / 360.0) * 48.0).ceil().max(2.0) as i32;
    for i in 0..=steps {
        let a = (a0 + (a1 - a0) * i as f32 / steps as f32).to_radians();
        let x = cx + rx * a.cos();
        let y = cy + ry * a.sin();
        if i == 0 && start {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
}

fn circle(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32) {
    pb.push_circle(cx, cy, r);
}

/// Trazos (stroke) y rellenos (fill) de cada icono en la rejilla de 24.
fn build(icon: Icon) -> (Option<Path>, Option<Path>) {
    let mut s = PathBuilder::new();
    let mut f = PathBuilder::new();
    match icon {
        Icon::Sliders => {
            for (y, k) in [(6.0, 15.0), (12.0, 8.0), (18.0, 13.0)] {
                s.move_to(4.0, y);
                s.line_to(20.0, y);
                circle(&mut f, k, y, 2.6);
            }
        }
        Icon::Text => {
            s.move_to(5.0, 6.0);
            s.line_to(5.0, 4.5);
            s.line_to(19.0, 4.5);
            s.line_to(19.0, 6.0);
            s.move_to(12.0, 4.5);
            s.line_to(12.0, 19.5);
            s.move_to(9.0, 19.5);
            s.line_to(15.0, 19.5);
        }
        Icon::Palette => {
            s.move_to(12.0, 3.0);
            s.cubic_to(7.0, 3.0, 3.0, 7.0, 3.0, 12.0);
            s.cubic_to(3.0, 17.0, 7.0, 21.0, 12.0, 21.0);
            s.cubic_to(13.4, 21.0, 14.0, 20.0, 13.4, 18.8);
            s.cubic_to(12.6, 17.2, 13.6, 15.6, 15.4, 15.6);
            s.line_to(17.0, 15.6);
            s.cubic_to(19.4, 15.6, 21.0, 14.0, 21.0, 11.6);
            s.cubic_to(21.0, 6.8, 17.0, 3.0, 12.0, 3.0);
            s.close();
            circle(&mut f, 7.6, 11.0, 1.5);
            circle(&mut f, 10.4, 7.0, 1.5);
            circle(&mut f, 15.2, 7.4, 1.5);
        }
        Icon::Target | Icon::Crosshair => {
            circle(&mut s, 12.0, 12.0, 7.5);
            s.move_to(12.0, 2.0);
            s.line_to(12.0, 6.0);
            s.move_to(12.0, 18.0);
            s.line_to(12.0, 22.0);
            s.move_to(2.0, 12.0);
            s.line_to(6.0, 12.0);
            s.move_to(18.0, 12.0);
            s.line_to(22.0, 12.0);
            circle(&mut f, 12.0, 12.0, 1.8);
        }
        Icon::Sparkle => {
            s.move_to(11.0, 3.0);
            s.line_to(12.8, 9.2);
            s.line_to(19.0, 11.0);
            s.line_to(12.8, 12.8);
            s.line_to(11.0, 19.0);
            s.line_to(9.2, 12.8);
            s.line_to(3.0, 11.0);
            s.line_to(9.2, 9.2);
            s.close();
            s.move_to(18.5, 15.5);
            s.line_to(18.5, 21.0);
            s.move_to(15.8, 18.2);
            s.line_to(21.2, 18.2);
        }
        Icon::Pulse => {
            s.move_to(2.0, 12.0);
            s.line_to(6.0, 12.0);
            s.line_to(8.5, 5.0);
            s.line_to(12.5, 19.0);
            s.line_to(15.0, 9.0);
            s.line_to(17.0, 12.0);
            s.line_to(22.0, 12.0);
        }
        Icon::Speaker | Icon::SpeakerOff => {
            s.move_to(4.0, 9.5);
            s.line_to(7.5, 9.5);
            s.line_to(12.0, 5.5);
            s.line_to(12.0, 18.5);
            s.line_to(7.5, 14.5);
            s.line_to(4.0, 14.5);
            s.close();
            if icon == Icon::Speaker {
                arc(&mut s, 12.5, 12.0, 4.0, 4.0, -50.0, 50.0, true);
                arc(&mut s, 12.5, 12.0, 7.5, 7.5, -55.0, 55.0, true);
            } else {
                s.move_to(16.0, 9.5);
                s.line_to(21.0, 14.5);
                s.move_to(21.0, 9.5);
                s.line_to(16.0, 14.5);
            }
        }
        Icon::Flag => {
            s.move_to(5.0, 21.0);
            s.line_to(5.0, 4.0);
            s.move_to(5.0, 4.5);
            s.line_to(18.5, 4.5);
            s.line_to(15.5, 9.0);
            s.line_to(18.5, 13.5);
            s.line_to(5.0, 13.5);
        }
        Icon::Chart => {
            s.move_to(6.0, 20.0);
            s.line_to(6.0, 13.0);
            s.move_to(12.0, 20.0);
            s.line_to(12.0, 5.0);
            s.move_to(18.0, 20.0);
            s.line_to(18.0, 10.0);
        }
        Icon::Info => {
            circle(&mut s, 12.0, 12.0, 9.0);
            s.move_to(12.0, 11.0);
            s.line_to(12.0, 16.5);
            circle(&mut f, 12.0, 7.8, 1.3);
        }
        Icon::Eye | Icon::EyeOff => {
            s.move_to(2.5, 12.0);
            s.quad_to(12.0, 1.5, 21.5, 12.0);
            s.quad_to(12.0, 22.5, 2.5, 12.0);
            s.close();
            circle(&mut s, 12.0, 12.0, 3.0);
            if icon == Icon::EyeOff {
                s.move_to(4.0, 3.5);
                s.line_to(20.0, 20.5);
            }
        }
        Icon::Monitor => {
            s.push_path_rrect(3.0, 4.0, 18.0, 12.0, 2.0);
            s.move_to(8.0, 20.5);
            s.line_to(16.0, 20.5);
            s.move_to(12.0, 16.0);
            s.line_to(12.0, 20.5);
        }
        Icon::Gear => {
            let teeth = 8;
            for i in 0..teeth * 2 {
                let a0 = (i as f32) * 360.0 / (teeth as f32 * 2.0) - 11.25;
                let a1 = a0 + 360.0 / (teeth as f32 * 2.0);
                let r = if i % 2 == 0 { 9.2 } else { 7.2 };
                arc(&mut s, 12.0, 12.0, r, r, a0, a1, i == 0);
            }
            s.close();
            circle(&mut s, 12.0, 12.0, 3.0);
        }
        Icon::Reset | Icon::Undo => {
            arc(&mut s, 12.0, 12.0, 8.0, 8.0, 200.0, 520.0, true);
            s.move_to(3.2, 4.8);
            s.line_to(4.6, 9.4);
            s.line_to(9.2, 8.2);
        }
        Icon::Folder => {
            s.move_to(3.0, 6.5);
            s.line_to(3.0, 18.0);
            s.quad_to(3.0, 19.5, 4.5, 19.5);
            s.line_to(19.5, 19.5);
            s.quad_to(21.0, 19.5, 21.0, 18.0);
            s.line_to(21.0, 9.5);
            s.quad_to(21.0, 8.0, 19.5, 8.0);
            s.line_to(11.5, 8.0);
            s.line_to(9.5, 5.0);
            s.line_to(4.5, 5.0);
            s.quad_to(3.0, 5.0, 3.0, 6.5);
            s.close();
        }
        Icon::Power => {
            arc(&mut s, 12.0, 13.0, 8.0, 8.0, -50.0, 230.0, true);
            s.move_to(12.0, 3.0);
            s.line_to(12.0, 11.0);
        }
        Icon::Play => {
            f.move_to(8.0, 5.0);
            f.line_to(19.0, 12.0);
            f.line_to(8.0, 19.0);
            f.close();
        }
        Icon::Check => {
            s.move_to(5.0, 12.5);
            s.line_to(10.0, 17.5);
            s.line_to(19.0, 7.0);
        }
        Icon::ChevronDown => {
            s.move_to(6.0, 9.0);
            s.line_to(12.0, 15.0);
            s.line_to(18.0, 9.0);
        }
        Icon::ChevronRight => {
            s.move_to(9.0, 6.0);
            s.line_to(15.0, 12.0);
            s.line_to(9.0, 18.0);
        }
        Icon::Close => {
            s.move_to(6.0, 6.0);
            s.line_to(18.0, 18.0);
            s.move_to(18.0, 6.0);
            s.line_to(6.0, 18.0);
        }
        Icon::Minimize => {
            s.move_to(6.0, 12.0);
            s.line_to(18.0, 12.0);
        }
        Icon::Plus => {
            s.move_to(12.0, 5.0);
            s.line_to(12.0, 19.0);
            s.move_to(5.0, 12.0);
            s.line_to(19.0, 12.0);
        }
        Icon::Globe => {
            circle(&mut s, 12.0, 12.0, 9.0);
            arc(&mut s, 12.0, 12.0, 4.0, 9.0, 0.0, 360.0, true);
            s.move_to(3.0, 12.0);
            s.line_to(21.0, 12.0);
        }
        Icon::Contrast => {
            circle(&mut s, 12.0, 12.0, 9.0);
            f.move_to(12.0, 3.0);
            arc(&mut f, 12.0, 12.0, 9.0, 9.0, -90.0, 90.0, false);
            f.close();
        }
        Icon::Keyboard => {
            s.push_path_rrect(2.5, 6.0, 19.0, 12.0, 2.0);
            s.move_to(7.0, 14.5);
            s.line_to(17.0, 14.5);
            for x in [6.5, 10.0, 13.5, 17.0] {
                circle(&mut f, x, 10.2, 0.9);
            }
        }
        Icon::Copy => {
            s.push_path_rrect(8.5, 8.5, 12.0, 12.0, 2.0);
            s.move_to(15.5, 5.0);
            s.line_to(15.5, 4.8);
            s.quad_to(15.5, 3.5, 14.0, 3.5);
            s.line_to(5.0, 3.5);
            s.quad_to(3.5, 3.5, 3.5, 5.0);
            s.line_to(3.5, 14.0);
            s.quad_to(3.5, 15.5, 5.0, 15.5);
        }
        Icon::External => {
            s.move_to(14.0, 4.0);
            s.line_to(20.0, 4.0);
            s.line_to(20.0, 10.0);
            s.move_to(20.0, 4.0);
            s.line_to(11.0, 13.0);
            s.move_to(18.0, 14.0);
            s.line_to(18.0, 19.0);
            s.quad_to(18.0, 20.0, 17.0, 20.0);
            s.line_to(5.0, 20.0);
            s.quad_to(4.0, 20.0, 4.0, 19.0);
            s.line_to(4.0, 7.0);
            s.quad_to(4.0, 6.0, 5.0, 6.0);
            s.line_to(10.0, 6.0);
        }
        Icon::Trash => {
            s.move_to(4.0, 7.0);
            s.line_to(20.0, 7.0);
            s.move_to(9.5, 7.0);
            s.line_to(9.5, 4.5);
            s.line_to(14.5, 4.5);
            s.line_to(14.5, 7.0);
            s.move_to(6.0, 7.0);
            s.line_to(7.0, 20.0);
            s.line_to(17.0, 20.0);
            s.line_to(18.0, 7.0);
        }
        Icon::Trophy => {
            s.move_to(7.0, 4.0);
            s.line_to(17.0, 4.0);
            s.line_to(17.0, 9.0);
            s.quad_to(17.0, 14.0, 12.0, 14.0);
            s.quad_to(7.0, 14.0, 7.0, 9.0);
            s.close();
            s.move_to(7.0, 6.0);
            s.line_to(4.0, 6.0);
            s.quad_to(4.0, 10.5, 7.2, 10.5);
            s.move_to(17.0, 6.0);
            s.line_to(20.0, 6.0);
            s.quad_to(20.0, 10.5, 16.8, 10.5);
            s.move_to(12.0, 14.0);
            s.line_to(12.0, 18.0);
            s.move_to(8.0, 20.0);
            s.line_to(16.0, 20.0);
        }
        Icon::Skull => {
            s.move_to(12.0, 3.0);
            s.cubic_to(7.0, 3.0, 4.0, 6.5, 4.0, 11.0);
            s.cubic_to(4.0, 14.0, 5.5, 15.6, 7.0, 16.5);
            s.line_to(7.0, 20.0);
            s.line_to(17.0, 20.0);
            s.line_to(17.0, 16.5);
            s.cubic_to(18.5, 15.6, 20.0, 14.0, 20.0, 11.0);
            s.cubic_to(20.0, 6.5, 17.0, 3.0, 12.0, 3.0);
            s.close();
            circle(&mut f, 9.0, 11.5, 2.0);
            circle(&mut f, 15.0, 11.5, 2.0);
            s.move_to(10.5, 20.0);
            s.line_to(10.5, 17.5);
            s.move_to(13.5, 20.0);
            s.line_to(13.5, 17.5);
        }
        Icon::User => {
            circle(&mut s, 12.0, 8.0, 4.0);
            s.move_to(4.5, 21.0);
            s.quad_to(4.5, 14.0, 12.0, 14.0);
            s.quad_to(19.5, 14.0, 19.5, 21.0);
        }
        Icon::Swap => {
            s.move_to(4.0, 8.0);
            s.line_to(20.0, 8.0);
            s.move_to(16.0, 4.0);
            s.line_to(20.0, 8.0);
            s.line_to(16.0, 12.0);
            s.move_to(20.0, 16.0);
            s.line_to(4.0, 16.0);
            s.move_to(8.0, 12.0);
            s.line_to(4.0, 16.0);
            s.line_to(8.0, 20.0);
        }
        Icon::File => {
            s.move_to(6.0, 3.0);
            s.line_to(14.0, 3.0);
            s.line_to(19.0, 8.0);
            s.line_to(19.0, 21.0);
            s.line_to(6.0, 21.0);
            s.close();
            s.move_to(14.0, 3.0);
            s.line_to(14.0, 8.0);
            s.line_to(19.0, 8.0);
        }
        Icon::Heart => {
            s.move_to(12.0, 20.0);
            s.cubic_to(4.0, 14.5, 2.5, 10.5, 4.0, 7.5);
            s.cubic_to(5.5, 4.5, 10.0, 4.0, 12.0, 7.5);
            s.cubic_to(14.0, 4.0, 18.5, 4.5, 20.0, 7.5);
            s.cubic_to(21.5, 10.5, 20.0, 14.5, 12.0, 20.0);
            s.close();
        }
    }
    (s.finish(), f.finish())
}

trait RRectExt {
    fn push_path_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32);
}

impl RRectExt for PathBuilder {
    fn push_path_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.move_to(x + r, y);
        self.line_to(x + w - r, y);
        self.quad_to(x + w, y, x + w, y + r);
        self.line_to(x + w, y + h - r);
        self.quad_to(x + w, y + h, x + w - r, y + h);
        self.line_to(x + r, y + h);
        self.quad_to(x, y + h, x, y + h - r);
        self.line_to(x, y + r);
        self.quad_to(x, y, x + r, y);
        self.close();
    }
}

thread_local! {
    static CACHE: std::cell::RefCell<std::collections::HashMap<u8, (Option<Path>, Option<Path>)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Dibuja un icono centrado en (cx, cy) con un tamaño de `size` px.
pub fn draw(c: &mut Canvas, icon: Icon, cx: f32, cy: f32, size: f32, col: Col) {
    let (st, fi) = CACHE.with(|m| m.borrow_mut().entry(icon as u8).or_insert_with(|| build(icon)).clone());
    let k = size / 24.0;
    let t = Transform::from_row(k, 0.0, 0.0, k, cx - 12.0 * k, cy - 12.0 * k);
    if let Some(p) = &st {
        c.stroke_path(p, (1.9 * k).max(1.1), col, t);
    }
    if let Some(p) = &fi {
        c.fill_path(p, col, t);
    }
}

pub fn draw_in(c: &mut Canvas, icon: Icon, r: R, size: f32, col: Col) {
    draw(c, icon, r.cx(), r.cy(), size, col);
}

// ------------------------------------------------------------------ icono de la aplicación

/// Cuadrado redondeado naranja con una calavera blanca: se ve bien en barras claras y oscuras.
pub fn draw_app_icon(c: &mut Canvas, x: f32, y: f32, size: f32) {
    let s = size;
    let r = R::new(x, y, s, s);
    let small = s < 24.0;
    let rad = s * 0.24;
    let pad = if small { 0.0 } else { s * 0.02 };
    let body = r.inset(pad);
    // Borde oscuro sutil para que se vea sobre fondos claros
    c.fill_rrect(body, rad, Col::hexa(0x5A1A05, 1.0));
    let inner = body.inset((s * 0.035).max(0.7));
    c.fill_rrect_vgrad(inner, rad * 0.9, Col::hex(0xFFA552), Col::hex(0xE0461A));
    if !small {
        // Brillo superior tipo cristal
        let hl = R::new(inner.x, inner.y, inner.w, inner.h * 0.5);
        c.fill_rrect_vgrad(hl, rad * 0.9, Col::hexa(0xFFFFFF, 0.34), Col::hexa(0xFFFFFF, 0.0));
    }
    // Calavera
    let k = s / 24.0;
    let t = Transform::from_row(k * 0.78, 0.0, 0.0, k * 0.78, x + s * 0.11, y + s * 0.115);
    let mut pb = PathBuilder::new();
    pb.move_to(12.0, 2.6);
    pb.cubic_to(6.6, 2.6, 3.4, 6.4, 3.4, 11.0);
    pb.cubic_to(3.4, 14.2, 5.0, 16.0, 6.6, 17.0);
    pb.line_to(6.6, 20.6);
    pb.quad_to(6.6, 21.6, 7.6, 21.6);
    pb.line_to(16.4, 21.6);
    pb.quad_to(17.4, 21.6, 17.4, 20.6);
    pb.line_to(17.4, 17.0);
    pb.cubic_to(19.0, 16.0, 20.6, 14.2, 20.6, 11.0);
    pb.cubic_to(20.6, 6.4, 17.4, 2.6, 12.0, 2.6);
    pb.close();
    if let Some(p) = pb.finish() {
        c.fill_path(&p, Col::hexa(0x3A0E02, 0.35), t.post_translate(0.0, (s * 0.03).max(0.6)));
        c.fill_path(&p, Col::hex(0xFFF7EE), t);
    }
    let mut eyes = PathBuilder::new();
    eyes.push_circle(8.6, 11.6, 2.5);
    eyes.push_circle(15.4, 11.6, 2.5);
    eyes.move_to(12.0, 14.4);
    eyes.line_to(13.3, 16.6);
    eyes.line_to(10.7, 16.6);
    eyes.close();
    if let Some(p) = eyes.finish() {
        c.fill_path(&p, Col::hex(0x8C2A08), t);
    }
    if !small {
        let mut teeth = PathBuilder::new();
        teeth.move_to(10.4, 21.6);
        teeth.line_to(10.4, 19.2);
        teeth.move_to(13.6, 21.6);
        teeth.line_to(13.6, 19.2);
        if let Some(p) = teeth.finish() {
            c.stroke_path(&p, 1.2 * k, Col::hex(0x8C2A08), t);
        }
    }
}

pub fn app_icon_pixmap(size: u32) -> Pixmap {
    let mut c = Canvas::new(size, size);
    draw_app_icon(&mut c, 0.0, 0.0, size as f32);
    c.pm
}

/// Archivo .ico con varios tamaños (PNG dentro) para incrustarlo en el .exe.
pub fn write_ico(path: &std::path::Path) -> std::io::Result<()> {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in &sizes {
        let pm = app_icon_pixmap(s);
        if s >= 256 {
            images.push(pm.encode_png().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?);
            continue;
        }
        // Formato clásico (BMP de 32 bits + máscara) para los tamaños pequeños
        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&40u32.to_le_bytes());
        d.extend_from_slice(&(s as i32).to_le_bytes());
        d.extend_from_slice(&((s * 2) as i32).to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&32u16.to_le_bytes());
        d.extend_from_slice(&[0u8; 24]);
        let px = pm.data();
        for y in (0..s).rev() {
            for x in 0..s {
                let i = ((y * s + x) * 4) as usize;
                let a = px[i + 3] as u32;
                let un = |v: u8| if a == 0 { 0 } else { ((v as u32 * 255 + a / 2) / a).min(255) as u8 };
                d.extend_from_slice(&[un(px[i + 2]), un(px[i + 1]), un(px[i]), a as u8]);
            }
        }
        let row = ((s + 31) / 32 * 4) as usize;
        d.extend(std::iter::repeat(0u8).take(row * s as usize));
        images.push(d);
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (i, &s) in sizes.iter().enumerate() {
        let b = if s >= 256 { 0 } else { s as u8 };
        out.extend_from_slice(&[b, b, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(images[i].len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += images[i].len() as u32;
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    std::fs::write(path, out)
}
