// Pequeño kit de interfaz "inmediato": cada fotograma se dibuja todo y se atienden los clics.
// Las animaciones se guardan por identificador y se suavizan solas.
use crate::font::{FontSet, SizeMode, UiFonts};
use crate::gfx::{Canvas, Col, R};
use crate::icons::{self, Icon};
use crate::sys::*;
use crate::theme::Theme;
use crate::util::{hash_mix, hash_str, Rgb};
use std::collections::HashMap;

#[derive(Default, Clone)]
pub struct Input {
    pub mx: f32,
    pub my: f32,
    pub inside: bool,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub double: bool,
    pub rpressed: bool,
    pub wheel: f32,
    pub chars: Vec<char>,
    /// Teclas pulsadas: (código, ctrl, shift, alt)
    pub keys: Vec<(u32, bool, bool, bool)>,
}

impl Input {
    pub fn end_frame(&mut self) {
        self.pressed = false;
        self.released = false;
        self.double = false;
        self.rpressed = false;
        self.wheel = 0.0;
        self.chars.clear();
        self.keys.clear();
    }
    pub fn has_events(&self) -> bool {
        self.pressed || self.released || self.rpressed || self.wheel != 0.0 || !self.chars.is_empty() || !self.keys.is_empty()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cursor {
    Arrow,
    Hand,
    IBeam,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum W {
    Regular,
    Semibold,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone)]
pub enum PopupKind {
    Dropdown { options: Vec<String>, selected: usize },
    Color { h: f32, s: f32, v: f32, palette: Vec<Rgb> },
}

#[derive(Clone)]
pub struct Popup {
    pub id: u64,
    /// Rectángulo del control que lo abrió (coordenadas de ventana)
    pub anchor: R,
    pub kind: PopupKind,
    pub opened: f64,
    pub scroll: f32,
    pub rect: R,
    pub closing: bool,
}

#[derive(Clone)]
pub enum PopupValue {
    Index(usize),
    Color(Rgb),
}

#[derive(Default)]
pub struct State {
    pub anims: HashMap<u64, f32>,
    pub active: u64,
    pub focus: u64,
    pub edit_buf: Vec<char>,
    pub edit_caret: usize,
    pub edit_anchor: Option<usize>,
    pub edit_scroll: f32,
    pub caret_t0: f64,
    pub edit_cancel: bool,
    pub popup: Option<Popup>,
    pub results: Vec<(u64, PopupValue)>,
    pub heights: HashMap<u64, f32>,
    pub capture: u64,
    pub captured: Option<(u64, String)>,
}

pub struct Ui<'a> {
    pub c: &'a mut Canvas,
    pub th: &'a Theme,
    pub f: &'a UiFonts,
    pub st: &'a mut State,
    pub inp: &'a Input,
    pub s: f32,
    pub now: f64,
    pub dt: f32,
    pub ox: f32,
    pub oy: f32,
    pub view: R,
    pub blocked: bool,
    pub disabled: bool,
    pub animating: bool,
    pub wake: f64,
    pub cursor: Cursor,
    pub anim_on: bool,
    pub hwnd: HWND,
    pub lang: &'a crate::i18n::Lang,
}

pub fn id(s: &str) -> u64 {
    hash_str(s)
}

pub fn idn(base: u64, n: u64) -> u64 {
    hash_mix(base, n.wrapping_add(1))
}

impl<'a> Ui<'a> {
    pub fn font(&self, w: W) -> &FontSet {
        match w {
            W::Regular => &self.f.regular,
            W::Semibold => &self.f.semibold,
            W::Bold => &self.f.bold,
        }
    }

    pub fn t(&self, key: &'a str) -> &'a str {
        self.lang.t(key)
    }

    /// Ratón en coordenadas del lienzo actual
    pub fn mouse(&self) -> (f32, f32) {
        (self.inp.mx - self.ox, self.inp.my - self.oy)
    }

    pub fn over(&self, r: R) -> bool {
        let (mx, my) = self.mouse();
        !self.blocked && self.inp.inside && self.view.contains(self.inp.mx, self.inp.my) && r.contains(mx, my)
    }

    pub fn hovered(&self, r: R) -> bool {
        !self.disabled && self.over(r)
    }

    /// Devuelve (encima, pulsado ahora mismo, clic completado)
    pub fn press(&mut self, id: u64, r: R) -> (bool, bool, bool) {
        let h = self.hovered(r);
        if h && self.inp.pressed {
            self.st.active = id;
        }
        let held = self.st.active == id && self.inp.down;
        let mut clicked = false;
        if self.inp.released && self.st.active == id {
            clicked = h;
            self.st.active = 0;
        }
        if h {
            self.cursor = Cursor::Hand;
        }
        (h, held, clicked)
    }

    pub fn anim(&mut self, id: u64, target: f32, speed: f32) -> f32 {
        let anim_on = self.anim_on;
        let dt = self.dt;
        let v = self.st.anims.entry(id).or_insert(target);
        if !anim_on {
            *v = target;
            return target;
        }
        let k = 1.0 - (-dt * speed).exp();
        *v += (target - *v) * k;
        if (target - *v).abs() < 0.0015 {
            *v = target;
        } else {
            self.animating = true;
        }
        *v
    }

    /// Valor animado que empieza en `from` la primera vez
    pub fn anim_from(&mut self, id: u64, from: f32, target: f32, speed: f32) -> f32 {
        self.st.anims.entry(id).or_insert(from);
        self.anim(id, target, speed)
    }

    pub fn dim(&self, c: Col) -> Col {
        if self.disabled {
            c.mul_a(0.38)
        } else {
            c
        }
    }

    pub fn text(&mut self, s: &str, x: f32, base: f32, size: f32, w: W, col: Col) -> f32 {
        let col = self.dim(col);
        let fs: &FontSet = match w {
            W::Regular => &self.f.regular,
            W::Semibold => &self.f.semibold,
            W::Bold => &self.f.bold,
        };
        self.c.text(fs, s, x, base, size * self.s, col)
    }

    pub fn text_in(&mut self, s: &str, x: f32, r: R, size: f32, w: W, col: Col) -> f32 {
        let cap = self.font(w).cap_px(size * self.s);
        let base = r.y + (r.h + cap) * 0.5;
        self.text(s, x, base, size, w, col)
    }

    pub fn text_center(&mut self, s: &str, r: R, size: f32, w: W, col: Col) {
        let tw = self.measure(s, size, w);
        self.text_in(s, r.cx() - tw * 0.5, r, size, w, col);
    }

    pub fn text_right(&mut self, s: &str, right: f32, r: R, size: f32, w: W, col: Col) {
        let tw = self.measure(s, size, w);
        self.text_in(s, right - tw, r, size, w, col);
    }

    pub fn text_fit(&mut self, s: &str, x: f32, r: R, size: f32, w: W, max_w: f32, col: Col) {
        let col = self.dim(col);
        let px = size * self.s;
        let fs: &FontSet = match w {
            W::Regular => &self.f.regular,
            W::Semibold => &self.f.semibold,
            W::Bold => &self.f.bold,
        };
        let cap = fs.cap_px(px);
        self.c.text_fit(fs, s, x, r.y + (r.h + cap) * 0.5, px, max_w, col);
    }

    pub fn measure(&self, s: &str, size: f32, w: W) -> f32 {
        self.font(w).measure(s, size * self.s, SizeMode::Em)
    }

    /// Texto en varias líneas; devuelve la altura usada.
    pub fn paragraph(&mut self, s: &str, x: f32, y: f32, max_w: f32, size: f32, w: W, col: Col, line_h: f32) -> f32 {
        let px = size * self.s;
        let lines = crate::gfx::wrap_text(self.font(w), s, px, max_w);
        let lh = line_h * self.s;
        let cap = self.font(w).cap_px(px);
        for (i, l) in lines.iter().enumerate() {
            let base = y + i as f32 * lh + (lh + cap) * 0.5;
            self.text(l, x, base, size, w, col);
        }
        lines.len() as f32 * lh
    }

    pub fn paragraph_height(&self, s: &str, max_w: f32, size: f32, w: W, line_h: f32) -> f32 {
        let lines = crate::gfx::wrap_text(self.font(w), s, size * self.s, max_w);
        lines.len() as f32 * line_h * self.s
    }

    pub fn icon(&mut self, icon: Icon, cx: f32, cy: f32, size: f32, col: Col) {
        let col = self.dim(col);
        icons::draw(self.c, icon, cx, cy, size * self.s, col);
    }

    /// Panel de cristal / tarjeta según el tema
    pub fn panel(&mut self, r: R, rad: f32) {
        let th = self.th;
        if th.glass {
            self.c.fill_rrect(r, rad, th.panel);
            self.c.stroke_rrect_grad(r, rad, 1.0, Col::hexa(0xFFFFFF, 0.16), Col::hexa(0xFFFFFF, 0.04));
        } else {
            if !th.dark {
                self.c.shadow(r.offset(0.0, 1.0 * self.s), rad, 6.0 * self.s, Col::hexa(0x000000, 0.06));
            }
            self.c.fill_rrect(r, rad, th.panel);
            self.c.stroke_rrect(r, rad, 1.0, th.border);
        }
    }

    // ------------------------------------------------------------------ controles

    pub fn toggle(&mut self, id: u64, x: f32, cy: f32, value: &mut bool) -> bool {
        let s = self.s;
        let r = R::new(x, cy - 12.0 * s, 44.0 * s, 24.0 * s);
        let (h, held, clicked) = self.press(id, r.inset(-4.0 * s));
        let mut changed = false;
        if clicked {
            *value = !*value;
            changed = true;
        }
        let t = self.anim(id, if *value { 1.0 } else { 0.0 }, 16.0);
        let hv = self.anim(idn(id, 1), if h { 1.0 } else { 0.0 }, 20.0);
        let th = self.th;
        let off = Col::lerp(th.control, th.control_hover, hv);
        let track = Col::lerp(off, th.accent, t);
        let track = self.dim(track);
        self.c.fill_rrect(r, r.h * 0.5, track);
        if !th.dark && t < 0.5 {
            self.c.stroke_rrect(r, r.h * 0.5, 1.0, self.dim(th.border));
        }
        let press = if held { 1.0 } else { 0.0 };
        let pw = self.anim(idn(id, 2), press, 22.0);
        let kr = 9.0 * s;
        let kw = kr * 2.0 + 5.0 * s * pw;
        let kx0 = r.x + 3.0 * s;
        let kx1 = r.right() - 3.0 * s - kw;
        let kx = kx0 + (kx1 - kx0) * t;
        let knob_col = if th.accent.luma() > 0.85 && t > 0.5 { Col::lerp(Col::hex(0xFFFFFF), th.accent_text, t) } else { Col::hex(0xFFFFFF) };
        let knob = R::new(kx, r.cy() - kr, kw, kr * 2.0);
        self.c.shadow(knob.offset(0.0, 1.0 * s), kr, 3.0 * s, self.dim(Col::hexa(0x000000, 0.35)));
        let kc = self.dim(knob_col);
        self.c.fill_rrect(knob, kr, kc);
        changed
    }

    /// Deslizador. Devuelve true mientras cambia.
    pub fn slider(&mut self, id: u64, r: R, value: &mut f32, min: f32, max: f32, step: f32) -> bool {
        let s = self.s;
        let hit = R::new(r.x - 8.0 * s, r.y, r.w + 16.0 * s, r.h);
        let (h, held, _) = self.press(id, hit);
        let mut changed = false;
        if held {
            let (mx, _) = self.mouse();
            let t = ((mx - r.x) / r.w).clamp(0.0, 1.0);
            let mut v = min + (max - min) * t;
            if step > 0.0 {
                v = (v / step).round() * step;
            }
            v = v.clamp(min, max);
            if (v - *value).abs() > 1e-6 {
                *value = v;
                changed = true;
            }
            self.cursor = Cursor::Hand;
        }
        let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
        let ta = self.anim(id, t, 26.0);
        let hv = self.anim(idn(id, 1), if h || held { 1.0 } else { 0.0 }, 18.0);
        let th = self.th;
        let cy = r.cy();
        let tr_h = (4.0 + 2.0 * hv) * s;
        let track = R::new(r.x, cy - tr_h * 0.5, r.w, tr_h);
        let tc = self.dim(th.control_hover);
        self.c.fill_rrect(track, tr_h * 0.5, tc);
        let fill = R::new(r.x, track.y, (r.w * ta).max(tr_h), tr_h);
        let ac = self.dim(th.accent);
        self.c.fill_rrect(fill, tr_h * 0.5, ac);
        let kx = r.x + r.w * ta;
        let kr = (8.0 + 2.0 * hv) * s;
        self.c.shadow(R::new(kx - kr, cy - kr + 1.0 * s, kr * 2.0, kr * 2.0), kr, 4.0 * s, self.dim(Col::hexa(0x000000, 0.4)));
        let knob = if th.accent.luma() > 0.85 { Col::hex(0xFFFFFF) } else { Col::hex(0xFFFFFF) };
        let kc = self.dim(knob);
        self.c.fill_circle(kx, cy, kr, kc);
        if hv > 0.01 {
            let ring = self.dim(th.accent.mul_a(0.25 * hv));
            self.c.stroke_circle(kx, cy, kr + 3.0 * s, 3.0 * s, ring);
        }
        changed
    }

    pub fn button(&mut self, id: u64, r: R, label: &str, kind: Btn, icon: Option<Icon>) -> bool {
        let s = self.s;
        let (h, held, clicked) = self.press(id, r);
        let hv = self.anim(id, if h { 1.0 } else { 0.0 }, 18.0);
        let pr = self.anim(idn(id, 1), if held { 1.0 } else { 0.0 }, 30.0);
        let th = self.th;
        let (bg, fg) = match kind {
            Btn::Primary => (Col::lerp(th.accent, Col::lerp(th.accent, if th.dark { Col::hex(0xFFFFFF) } else { Col::hex(0x000000) }, 0.12), hv), th.accent_text),
            Btn::Secondary => (Col::lerp(th.control, th.control_hover, hv), th.text),
            Btn::Ghost => (th.control.mul_a(hv), th.text2),
            Btn::Danger => (Col::lerp(th.danger.mul_a(0.16), th.danger.mul_a(0.28), hv), th.danger),
        };
        let rr = R::new(r.x + r.w * 0.015 * pr, r.y + r.h * 0.04 * pr, r.w * (1.0 - 0.03 * pr), r.h * (1.0 - 0.08 * pr));
        let rad = (rr.h * 0.5).min(10.0 * s);
        let bgc = self.dim(bg);
        self.c.fill_rrect(rr, rad, bgc);
        if th.glass && kind != Btn::Ghost {
            self.c.stroke_rrect_grad(rr, rad, 1.0, Col::hexa(0xFFFFFF, 0.18 * if kind == Btn::Primary { 0.6 } else { 1.0 }), Col::hexa(0xFFFFFF, 0.03));
        }
        let tw = self.measure(label, 13.0, W::Semibold);
        let iw = if icon.is_some() { 16.0 * s + if label.is_empty() { 0.0 } else { 7.0 * s } } else { 0.0 };
        let x0 = rr.cx() - (tw + iw) * 0.5;
        if let Some(ic) = icon {
            self.icon(ic, x0 + 8.0 * s, rr.cy(), 16.0, fg);
        }
        if !label.is_empty() {
            self.text_in(label, x0 + iw, rr, 13.0, W::Semibold, fg);
        }
        clicked
    }

    pub fn icon_button(&mut self, id: u64, r: R, icon: Icon, col: Col, hover_bg: Col) -> bool {
        let (h, _, clicked) = self.press(id, r);
        let hv = self.anim(id, if h { 1.0 } else { 0.0 }, 20.0);
        if hv > 0.0 {
            let bg = self.dim(hover_bg.mul_a(hv));
            self.c.fill_rrect(r, (r.h * 0.5).min(8.0 * self.s), bg);
        }
        self.icon(icon, r.cx(), r.cy(), 16.0, col);
        clicked
    }

    pub fn segmented(&mut self, id: u64, r: R, labels: &[String], sel: &mut usize) -> bool {
        let s = self.s;
        let th = self.th;
        let n = labels.len().max(1);
        let pad = 3.0 * s;
        let bg = self.dim(th.control);
        self.c.fill_rrect(r, 9.0 * s, bg);
        let cw = (r.w - pad * 2.0) / n as f32;
        let mut changed = false;
        for (i, _l) in labels.iter().enumerate() {
            let cr = R::new(r.x + pad + cw * i as f32, r.y + pad, cw, r.h - pad * 2.0);
            let (_, _, clicked) = self.press(idn(id, i as u64 + 10), cr);
            if clicked && *sel != i {
                *sel = i;
                changed = true;
            }
        }
        let x = self.anim(id, *sel as f32, 16.0);
        let ir = R::new(r.x + pad + cw * x, r.y + pad, cw, r.h - pad * 2.0);
        let sel_bg = if th.dark { Col::lerp(th.control_hover, Col::hex(0xFFFFFF), 0.1) } else { Col::hex(0xFFFFFF) };
        self.c.shadow(ir.offset(0.0, 1.0 * s), 7.0 * s, 4.0 * s, self.dim(Col::hexa(0x000000, if th.dark { 0.3 } else { 0.12 })));
        let sb = self.dim(sel_bg);
        self.c.fill_rrect(ir, 7.0 * s, sb);
        for (i, l) in labels.iter().enumerate() {
            let cr = R::new(r.x + pad + cw * i as f32, r.y + pad, cw, r.h - pad * 2.0);
            let on = (x - i as f32).abs() < 0.5;
            let col = if on { th.text } else { th.text2 };
            let tw = self.measure(l, 12.5, W::Semibold);
            if tw > cw - 8.0 * s {
                self.text_fit(l, cr.x + 4.0 * s, cr, 12.5, W::Semibold, cw - 8.0 * s, col);
            } else {
                self.text_center(l, cr, 12.5, W::Semibold, col);
            }
        }
        changed
    }

    fn take_result(&mut self, id: u64) -> Option<PopupValue> {
        let pos = self.st.results.iter().position(|(i, _)| *i == id)?;
        Some(self.st.results.remove(pos).1)
    }

    pub fn dropdown(&mut self, id: u64, r: R, options: &[String], sel: &mut usize) -> bool {
        let mut changed = false;
        if let Some(PopupValue::Index(i)) = self.take_result(id) {
            if i < options.len() && i != *sel {
                *sel = i;
                changed = true;
            }
        }
        let s = self.s;
        let th = self.th;
        let open = self.st.popup.as_ref().map(|p| p.id == id && !p.closing).unwrap_or(false);
        let (h, _, clicked) = self.press(id, r);
        if clicked && !open {
            self.st.popup = Some(Popup {
                id,
                anchor: r.offset(self.ox, self.oy),
                kind: PopupKind::Dropdown { options: options.to_vec(), selected: *sel },
                opened: self.now,
                scroll: -1.0,
                rect: R::default(),
                closing: false,
            });
        }
        let hv = self.anim(id, if h || open { 1.0 } else { 0.0 }, 18.0);
        let bg = self.dim(Col::lerp(th.control, th.control_hover, hv));
        self.c.fill_rrect(r, 9.0 * s, bg);
        if open {
            let ac = self.dim(th.accent.mul_a(0.7));
            self.c.stroke_rrect(r, 9.0 * s, 1.5 * s, ac);
        }
        let label = options.get(*sel).cloned().unwrap_or_default();
        self.text_fit(&label, r.x + 12.0 * s, r, 13.0, W::Regular, r.w - 40.0 * s, th.text);
        let rot = self.anim(idn(id, 3), if open { 1.0 } else { 0.0 }, 18.0);
        let cy = r.cy() - 1.0 * s * (1.0 - rot) + 1.0 * s * rot;
        self.icon(if rot > 0.5 { Icon::ChevronDown } else { Icon::ChevronDown }, r.right() - 18.0 * s, cy, 14.0, th.text2);
        changed
    }

    pub fn color_button(&mut self, id: u64, r: R, value: &mut Rgb, palette: &[Rgb]) -> bool {
        let mut changed = false;
        while let Some(PopupValue::Color(c)) = self.take_result(id) {
            if c != *value {
                *value = c;
                changed = true;
            }
        }
        let s = self.s;
        let th = self.th;
        let open = self.st.popup.as_ref().map(|p| p.id == id && !p.closing).unwrap_or(false);
        let (h, _, clicked) = self.press(id, r);
        if clicked && !open {
            let (hh, ss, vv) = value.to_hsv();
            self.st.popup = Some(Popup {
                id,
                anchor: r.offset(self.ox, self.oy),
                kind: PopupKind::Color { h: hh, s: ss, v: vv, palette: palette.to_vec() },
                opened: self.now,
                scroll: 0.0,
                rect: R::default(),
                closing: false,
            });
        }
        let hv = self.anim(id, if h || open { 1.0 } else { 0.0 }, 18.0);
        let bg = self.dim(Col::lerp(th.control, th.control_hover, hv));
        self.c.fill_rrect(r, 9.0 * s, bg);
        let sw = R::new(r.x + 5.0 * s, r.y + 5.0 * s, r.h - 10.0 * s, r.h - 10.0 * s);
        let col = self.dim(Col::from_rgb(*value));
        self.c.fill_rrect(sw, 6.0 * s, col);
        let bc = self.dim(Col::hexa(if th.dark { 0xFFFFFF } else { 0x000000 }, 0.18));
        self.c.stroke_rrect(sw, 6.0 * s, 1.0, bc);
        let hex = format!("#{}", value.hex());
        self.text_in(&hex, sw.right() + 9.0 * s, r, 12.5, W::Regular, th.text2);
        changed
    }

    /// Campo de texto de una línea. Devuelve true al confirmar un cambio.
    pub fn text_field(&mut self, id: u64, r: R, value: &mut String, placeholder: &str) -> bool {
        let s = self.s;
        let th = self.th;
        let focused = self.st.focus == id;
        let h = self.hovered(r);
        if h {
            self.cursor = Cursor::IBeam;
        }
        let mut committed = false;
        let font_px = 13.0 * s;
        let pad = 11.0 * s;
        if focused && self.inp.pressed && !h && !self.blocked {
            // clic fuera: confirmar
            let v: String = self.st.edit_buf.iter().collect();
            if v != *value {
                *value = v;
                committed = true;
            }
            self.st.focus = 0;
        } else if !focused && h && self.inp.pressed {
            self.st.focus = id;
            self.st.edit_buf = value.chars().collect();
            self.st.edit_caret = self.st.edit_buf.len();
            self.st.edit_anchor = if self.inp.double || true { Some(0) } else { None };
            self.st.edit_scroll = 0.0;
            self.st.caret_t0 = self.now;
            self.st.edit_cancel = false;
        } else if focused && h && self.inp.pressed {
            // colocar el cursor con el ratón
            let (mx, _) = self.mouse();
            let rel = mx - (r.x + pad) + self.st.edit_scroll;
            let fs = &self.f.regular;
            let mut best = 0;
            let mut best_d = f32::MAX;
            for i in 0..=self.st.edit_buf.len() {
                let pre: String = self.st.edit_buf[..i].iter().collect();
                let w = fs.measure(&pre, font_px, SizeMode::Em);
                let d = (w - rel).abs();
                if d < best_d {
                    best_d = d;
                    best = i;
                }
            }
            self.st.edit_caret = best;
            self.st.edit_anchor = if self.inp.double { Some(0) } else { None };
            if self.inp.double {
                self.st.edit_caret = self.st.edit_buf.len();
            }
            self.st.caret_t0 = self.now;
        }
        let focused = self.st.focus == id;
        if focused {
            let mut edited = false;
            for &(vk, ctrl, shift, _) in &self.inp.keys {
                let len = self.st.edit_buf.len();
                let sel = self.st.edit_anchor.map(|a| (a.min(self.st.edit_caret), a.max(self.st.edit_caret))).filter(|(a, b)| a != b);
                match vk {
                    VK_RETURN => {
                        let v: String = self.st.edit_buf.iter().collect();
                        if v != *value {
                            *value = v;
                            committed = true;
                        }
                        self.st.focus = 0;
                    }
                    VK_ESCAPE => {
                        self.st.focus = 0;
                    }
                    VK_BACK => {
                        if let Some((a, b)) = sel {
                            self.st.edit_buf.drain(a..b);
                            self.st.edit_caret = a;
                        } else if self.st.edit_caret > 0 {
                            self.st.edit_caret -= 1;
                            let c = self.st.edit_caret;
                            self.st.edit_buf.remove(c);
                        }
                        self.st.edit_anchor = None;
                        edited = true;
                    }
                    VK_DELETE => {
                        if let Some((a, b)) = sel {
                            self.st.edit_buf.drain(a..b);
                            self.st.edit_caret = a;
                        } else if self.st.edit_caret < len {
                            let c = self.st.edit_caret;
                            self.st.edit_buf.remove(c);
                        }
                        self.st.edit_anchor = None;
                        edited = true;
                    }
                    VK_LEFT | VK_RIGHT | VK_HOME | VK_END => {
                        if shift {
                            if self.st.edit_anchor.is_none() {
                                self.st.edit_anchor = Some(self.st.edit_caret);
                            }
                        } else {
                            self.st.edit_anchor = None;
                        }
                        let c = self.st.edit_caret;
                        self.st.edit_caret = match vk {
                            VK_LEFT => c.saturating_sub(1),
                            VK_RIGHT => (c + 1).min(len),
                            VK_HOME => 0,
                            _ => len,
                        };
                    }
                    0x41 if ctrl => {
                        self.st.edit_anchor = Some(0);
                        self.st.edit_caret = len;
                    }
                    0x43 | 0x58 if ctrl => {
                        if let Some((a, b)) = sel {
                            let t: String = self.st.edit_buf[a..b].iter().collect();
                            set_clipboard_text(self.hwnd, &t);
                            if vk == 0x58 {
                                self.st.edit_buf.drain(a..b);
                                self.st.edit_caret = a;
                                self.st.edit_anchor = None;
                                edited = true;
                            }
                        }
                    }
                    0x56 if ctrl => {
                        if let Some(t) = get_clipboard_text(self.hwnd) {
                            if let Some((a, b)) = sel {
                                self.st.edit_buf.drain(a..b);
                                self.st.edit_caret = a;
                            }
                            for ch in t.chars().filter(|c| !c.is_control()) {
                                if self.st.edit_buf.len() < 300 {
                                    let c = self.st.edit_caret;
                                    self.st.edit_buf.insert(c, ch);
                                    self.st.edit_caret += 1;
                                }
                            }
                            self.st.edit_anchor = None;
                            edited = true;
                        }
                    }
                    _ => {}
                }
            }
            if self.st.focus == id {
                for &ch in &self.inp.chars {
                    if ch.is_control() {
                        continue;
                    }
                    if let Some(a) = self.st.edit_anchor {
                        let (x0, x1) = (a.min(self.st.edit_caret), a.max(self.st.edit_caret));
                        if x0 != x1 {
                            self.st.edit_buf.drain(x0..x1);
                            self.st.edit_caret = x0;
                        }
                        self.st.edit_anchor = None;
                    }
                    if self.st.edit_buf.len() < 300 {
                        let c = self.st.edit_caret;
                        self.st.edit_buf.insert(c, ch);
                        self.st.edit_caret += 1;
                        edited = true;
                    }
                }
            }
            if edited || !self.inp.keys.is_empty() {
                self.st.caret_t0 = self.now;
            }
        }
        let focused = self.st.focus == id;
        let hv = self.anim(id, if h || focused { 1.0 } else { 0.0 }, 18.0);
        let fv = self.anim(idn(id, 1), if focused { 1.0 } else { 0.0 }, 18.0);
        let bg = self.dim(Col::lerp(th.control, th.control_hover, hv * 0.6));
        self.c.fill_rrect(r, 9.0 * s, bg);
        if fv > 0.01 {
            let ac = self.dim(th.accent.mul_a(0.85 * fv));
            self.c.stroke_rrect(r, 9.0 * s, 1.5 * s, ac);
        }
        let old_clip = self.c.clip;
        let inner = R::new(r.x + pad * 0.6, r.y, r.w - pad * 1.2, r.h);
        let cl = R::new(inner.x, inner.y, inner.w, inner.h);
        let clip_r = R::new(cl.x.max(old_clip.0 as f32), cl.y.max(old_clip.1 as f32), 0.0, 0.0);
        let x1 = cl.right().min(old_clip.2 as f32);
        let y1 = cl.bottom().min(old_clip.3 as f32);
        self.c.set_clip(R::new(clip_r.x, clip_r.y, (x1 - clip_r.x).max(0.0), (y1 - clip_r.y).max(0.0)));
        let cap = self.f.regular.cap_px(font_px);
        let base = r.y + (r.h + cap) * 0.5;
        if focused {
            let text: String = self.st.edit_buf.iter().collect();
            let pre: String = self.st.edit_buf[..self.st.edit_caret.min(self.st.edit_buf.len())].iter().collect();
            let caret_x = self.f.regular.measure(&pre, font_px, SizeMode::Em);
            let avail = r.w - pad * 2.0;
            if caret_x - self.st.edit_scroll > avail {
                self.st.edit_scroll = caret_x - avail;
            }
            if caret_x - self.st.edit_scroll < 0.0 {
                self.st.edit_scroll = caret_x;
            }
            let tx = r.x + pad - self.st.edit_scroll;
            if let Some(a) = self.st.edit_anchor {
                let (x0, x1) = (a.min(self.st.edit_caret), a.max(self.st.edit_caret));
                if x0 != x1 {
                    let p0: String = self.st.edit_buf[..x0].iter().collect();
                    let p1: String = self.st.edit_buf[..x1].iter().collect();
                    let sx0 = self.f.regular.measure(&p0, font_px, SizeMode::Em);
                    let sx1 = self.f.regular.measure(&p1, font_px, SizeMode::Em);
                    self.c.fill_rect(R::new(tx + sx0, r.cy() - 9.0 * s, sx1 - sx0, 18.0 * s), th.accent.mul_a(0.35));
                }
            }
            let fs = &self.f.regular;
            self.c.text(fs, &text, tx, base, font_px, th.text);
            let blink = (((self.now - self.st.caret_t0) * 1.9) as i64) % 2 == 0;
            if blink {
                self.c.fill_rect(R::new((tx + caret_x).round(), r.cy() - 8.5 * s, (1.5 * s).max(1.0), 17.0 * s), th.accent);
            }
            let next = self.st.caret_t0 + (((self.now - self.st.caret_t0) * 1.9).floor() + 1.0) / 1.9;
            self.wake = self.wake.min(next);
        } else if value.is_empty() {
            let col = self.dim(th.text3);
            let fs = &self.f.regular;
            self.c.text_fit(fs, placeholder, r.x + pad, base, font_px, r.w - pad * 2.0, col);
        } else {
            let col = self.dim(th.text);
            let fs = &self.f.regular;
            self.c.text_fit(fs, value, r.x + pad, base, font_px, r.w - pad * 2.0, col);
        }
        self.c.clip = old_clip;
        committed
    }

    /// Campo que captura una combinación de teclas (atajos)
    pub fn hotkey_field(&mut self, id: u64, r: R, value: &mut String) -> bool {
        let s = self.s;
        let th = self.th;
        let mut changed = false;
        if let Some((cid, v)) = self.st.captured.clone() {
            if cid == id {
                self.st.captured = None;
                if v != *value {
                    *value = v;
                    changed = true;
                }
            }
        }
        let capturing = self.st.capture == id;
        let (h, _, clicked) = self.press(id, r);
        if clicked {
            self.st.capture = if capturing { 0 } else { id };
        }
        if capturing && self.inp.pressed && !h {
            self.st.capture = 0;
        }
        let capturing = self.st.capture == id;
        let hv = self.anim(id, if h || capturing { 1.0 } else { 0.0 }, 18.0);
        let bg = self.dim(Col::lerp(th.control, th.control_hover, hv));
        self.c.fill_rrect(r, 9.0 * s, bg);
        self.icon(Icon::Keyboard, r.x + 18.0 * s, r.cy(), 15.0, th.text2);
        if capturing {
            let ac = self.dim(th.accent.mul_a(0.85));
            self.c.stroke_rrect(r, 9.0 * s, 1.5 * s, ac);
            let t = self.t("hotkey.press").to_string();
            self.text_fit(&t, r.x + 34.0 * s, r, 12.5, W::Regular, r.w - 44.0 * s, th.accent);
        } else {
            let v = if value.is_empty() { self.t("hotkey.none").to_string() } else { value.clone() };
            self.text_fit(&v, r.x + 34.0 * s, r, 13.0, W::Semibold, r.w - 44.0 * s, th.text);
        }
        changed
    }

    /// Selector de posición en una mini pantalla de 3x3
    pub fn position_grid(&mut self, id: u64, r: R, pos: &mut String) -> bool {
        let s = self.s;
        let th = self.th;
        let mut changed = false;
        let bg = self.dim(th.control);
        self.c.fill_rrect(r, 12.0 * s, bg);
        let bc = self.dim(th.border);
        self.c.stroke_rrect(r, 12.0 * s, 1.0, bc);
        let cur = crate::config::POSITIONS.iter().position(|p| *p == pos.as_str()).unwrap_or(6);
        let cw = r.w / 3.0;
        let ch = r.h / 3.0;
        let sel_x = self.anim(id, (cur % 3) as f32, 14.0);
        let sel_y = self.anim(idn(id, 1), (cur / 3) as f32, 14.0);
        for i in 0..9 {
            let cr = R::new(r.x + cw * (i % 3) as f32, r.y + ch * (i / 3) as f32, cw, ch);
            let (h, _, clicked) = self.press(idn(id, 10 + i as u64), cr);
            if clicked && i != cur {
                *pos = crate::config::POSITIONS[i].to_string();
                changed = true;
            }
            let hv = self.anim(idn(id, 30 + i as u64), if h { 1.0 } else { 0.0 }, 18.0);
            let dot = self.dim(Col::lerp(th.text3, th.text2, hv));
            self.c.fill_circle(cr.cx(), cr.cy(), (3.0 + 1.5 * hv) * s, dot);
        }
        let sx = r.x + cw * (sel_x + 0.5);
        let sy = r.y + ch * (sel_y + 0.5);
        let glow = self.dim(th.accent.mul_a(0.25));
        self.c.fill_circle(sx, sy, 13.0 * s, glow);
        let ac = self.dim(th.accent);
        self.c.fill_rrect(R::new(sx - 14.0 * s, sy - 5.0 * s, 28.0 * s, 10.0 * s), 5.0 * s, ac);
        changed
    }

    // ------------------------------------------------------------------ ventanas emergentes

    /// Dibuja y atiende la ventana emergente abierta (en el lienzo principal).
    pub fn popups(&mut self, win_w: f32, win_h: f32) {
        let mut popup = match self.st.popup.take() {
            Some(p) => p,
            None => return,
        };
        let s = self.s;
        let th = self.th;
        let age = (self.now - popup.opened) as f32;
        let t_open = if self.anim_on { (age / 0.16).clamp(0.0, 1.0) } else { 1.0 };
        let e = 1.0 - (1.0 - t_open).powi(3);
        if t_open < 1.0 {
            self.animating = true;
        }
        let mut close = false;
        let mut keep_blocked = true;
        match &mut popup.kind {
            PopupKind::Dropdown { options, selected } => {
                let row_h = 32.0 * s;
                let visible = options.len().min(9) as f32;
                let w = popup.anchor.w.max(180.0 * s);
                let h = visible * row_h + 10.0 * s;
                let mut x = popup.anchor.x;
                if x + w > win_w - 8.0 * s {
                    x = win_w - 8.0 * s - w;
                }
                let below = popup.anchor.bottom() + 6.0 * s;
                let y = if below + h < win_h - 8.0 * s { below } else { (popup.anchor.y - 6.0 * s - h).max(8.0 * s) };
                let r = R::new(x, y, w, h);
                popup.rect = r;
                let max_scroll = (options.len() as f32 * row_h + 10.0 * s - h).max(0.0);
                if popup.scroll < 0.0 {
                    popup.scroll = ((*selected as f32 + 0.5) * row_h - h * 0.5).clamp(0.0, max_scroll);
                }
                if r.contains(self.inp.mx, self.inp.my) && self.inp.wheel != 0.0 {
                    popup.scroll = (popup.scroll - self.inp.wheel * row_h * 1.5).clamp(0.0, max_scroll);
                }
                let dy = (1.0 - e) * -8.0 * s;
                let rr = r.offset(0.0, dy);
                self.popup_bg(rr, e);
                if self.inp.pressed && rr.contains(self.inp.mx, self.inp.my) {
                    self.st.active = u64::MAX;
                }
                let old_clip = self.c.clip;
                self.c.set_clip(rr.inset(4.0 * s));
                for (i, o) in options.iter().enumerate() {
                    let ir = R::new(rr.x + 5.0 * s, rr.y + 5.0 * s + i as f32 * row_h - popup.scroll, rr.w - 10.0 * s, row_h);
                    if ir.bottom() < rr.y || ir.y > rr.bottom() {
                        continue;
                    }
                    let hov = ir.contains(self.inp.mx, self.inp.my) && rr.contains(self.inp.mx, self.inp.my);
                    let hv = self.anim(idn(popup.id, 1000 + i as u64), if hov { 1.0 } else { 0.0 }, 24.0);
                    if hv > 0.0 {
                        self.c.fill_rrect(ir, 7.0 * s, th.control_hover.mul_a(hv * e));
                    }
                    if i == *selected {
                        self.c.fill_rrect(ir, 7.0 * s, th.accent.mul_a(0.18 * e));
                        icons::draw(self.c, Icon::Check, ir.right() - 16.0 * s, ir.cy(), 14.0 * s, th.accent.mul_a(e));
                    }
                    let fs = &self.f.regular;
                    let cap = fs.cap_px(13.0 * s);
                    self.c.text_fit(fs, o, ir.x + 10.0 * s, ir.y + (ir.h + cap) * 0.5, 13.0 * s, ir.w - 34.0 * s, th.text.mul_a(e));
                    if hov {
                        self.cursor = Cursor::Hand;
                        if self.inp.released && self.st.active == u64::MAX {
                            self.st.results.push((popup.id, PopupValue::Index(i)));
                            close = true;
                        }
                    }
                }
                self.c.clip = old_clip;
            }
            PopupKind::Color { h, s: sat, v, palette } => {
                let w = 264.0 * s;
                let ph = 300.0 * s;
                let mut x = popup.anchor.x;
                if x + w > win_w - 8.0 * s {
                    x = win_w - 8.0 * s - w;
                }
                let below = popup.anchor.bottom() + 6.0 * s;
                let y = if below + ph < win_h - 8.0 * s { below } else { (popup.anchor.y - 6.0 * s - ph).max(8.0 * s) };
                let r = R::new(x, y + (1.0 - e) * -8.0 * s, w, ph);
                popup.rect = r;
                self.popup_bg(r, e);
                let pad = 12.0 * s;
                // cuadro saturación / brillo
                let sq = R::new(r.x + pad, r.y + pad, r.w - pad * 2.0, 140.0 * s);
                let hue_col = Rgb::from_hsv(*h, 1.0, 1.0);
                self.sv_square(sq, hue_col, e);
                let hue = R::new(r.x + pad, sq.bottom() + 12.0 * s, r.w - pad * 2.0, 14.0 * s);
                self.hue_bar(hue, e);
                let mut changed = false;
                let (mx, my) = (self.inp.mx, self.inp.my);
                if self.inp.pressed && sq.contains(mx, my) {
                    self.st.active = idn(popup.id, 1);
                }
                if self.inp.pressed && hue.inset(-4.0 * s).contains(mx, my) {
                    self.st.active = idn(popup.id, 2);
                }
                if self.inp.down && self.st.active == idn(popup.id, 1) {
                    *sat = ((mx - sq.x) / sq.w).clamp(0.0, 1.0);
                    *v = 1.0 - ((my - sq.y) / sq.h).clamp(0.0, 1.0);
                    changed = true;
                }
                if self.inp.down && self.st.active == idn(popup.id, 2) {
                    *h = ((mx - hue.x) / hue.w).clamp(0.0, 0.9999) * 360.0;
                    changed = true;
                }
                if self.inp.released && (self.st.active == idn(popup.id, 1) || self.st.active == idn(popup.id, 2)) {
                    self.st.active = 0;
                }
                // marcadores
                let kx = sq.x + *sat * sq.w;
                let ky = sq.y + (1.0 - *v) * sq.h;
                self.c.stroke_circle(kx, ky, 7.0 * s, 2.5 * s, Col::hex(0xFFFFFF).mul_a(e));
                self.c.stroke_circle(kx, ky, 8.5 * s, 1.0, Col::hexa(0x000000, 0.4 * e));
                let hx = hue.x + *h / 360.0 * hue.w;
                self.c.fill_rrect(R::new(hx - 4.0 * s, hue.y - 3.0 * s, 8.0 * s, hue.h + 6.0 * s), 4.0 * s, Col::hex(0xFFFFFF).mul_a(e));
                self.c.stroke_rrect(R::new(hx - 4.0 * s, hue.y - 3.0 * s, 8.0 * s, hue.h + 6.0 * s), 4.0 * s, 1.0, Col::hexa(0x000000, 0.35 * e));
                // paleta
                let cols = 9usize;
                let gap = 6.0 * s;
                let sw = (r.w - pad * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
                let py0 = hue.bottom() + 14.0 * s;
                for (i, c) in palette.iter().enumerate().take(18) {
                    let rr = R::new(r.x + pad + (i % cols) as f32 * (sw + gap), py0 + (i / cols) as f32 * (sw + gap), sw, sw);
                    let hov = rr.contains(mx, my);
                    let grow = if hov { 1.5 * s } else { 0.0 };
                    self.c.fill_rrect(rr.inset(-grow), 6.0 * s, Col::from_rgb(*c).mul_a(e));
                    self.c.stroke_rrect(rr.inset(-grow), 6.0 * s, 1.0, Col::hexa(0xFFFFFF, 0.15 * e));
                    if hov {
                        self.cursor = Cursor::Hand;
                        if self.inp.pressed {
                            let (hh, ss, vv) = c.to_hsv();
                            *h = hh;
                            *sat = ss;
                            *v = vv;
                            changed = true;
                        }
                    }
                }
                let cur = Rgb::from_hsv(*h, *sat, *v);
                let rows = (palette.len().min(18) + cols - 1) / cols;
                let fy = py0 + rows as f32 * (sw + gap) + 4.0 * s;
                let prev = R::new(r.x + pad, fy, 34.0 * s, 30.0 * s);
                self.c.fill_rrect(prev, 8.0 * s, Col::from_rgb(cur).mul_a(e));
                self.c.stroke_rrect(prev, 8.0 * s, 1.0, Col::hexa(0xFFFFFF, 0.2 * e));
                let mut hex = cur.hex();
                let hex_id = idn(popup.id, 7);
                let saved_blocked = self.blocked;
                let saved_view = self.view;
                let (sox, soy) = (self.ox, self.oy);
                self.blocked = false;
                self.view = R::new(0.0, 0.0, win_w, win_h);
                self.ox = 0.0;
                self.oy = 0.0;
                if self.text_field(hex_id, R::new(prev.right() + 8.0 * s, fy, r.right() - pad - prev.right() - 8.0 * s, 30.0 * s), &mut hex, "RRGGBB") {
                    if let Some(c) = Rgb::parse(&hex) {
                        let (hh, ss, vv) = c.to_hsv();
                        *h = hh;
                        *sat = ss;
                        *v = vv;
                        changed = true;
                    }
                }
                self.blocked = saved_blocked;
                self.view = saved_view;
                self.ox = sox;
                self.oy = soy;
                if changed {
                    self.st.results.retain(|(i, _)| *i != popup.id);
                    self.st.results.push((popup.id, PopupValue::Color(Rgb::from_hsv(*h, *sat, *v))));
                }
                if self.st.focus == hex_id {
                    keep_blocked = true;
                }
            }
        }
        let _ = keep_blocked;
        let inside = popup.rect.contains(self.inp.mx, self.inp.my);
        // el clic que lo acaba de abrir no lo cierra
        let just_opened = (self.now - popup.opened).abs() < 1e-9;
        if self.inp.pressed && !inside && !just_opened {
            close = true;
            if self.st.focus != 0 && self.st.focus == idn(popup.id, 7) {
                self.st.focus = 0;
            }
        }
        if self.inp.keys.iter().any(|k| k.0 == VK_ESCAPE) && self.st.focus != idn(popup.id, 7) {
            close = true;
        }
        if self.inp.released && self.st.active == u64::MAX {
            self.st.active = 0;
        }
        if !close {
            self.st.popup = Some(popup);
        } else {
            self.animating = true;
        }
    }

    fn popup_bg(&mut self, r: R, e: f32) {
        let s = self.s;
        let th = self.th;
        self.c.shadow(r.offset(0.0, 8.0 * s), 12.0 * s, 24.0 * s, Col::hexa(0x000000, 0.45 * e));
        let bg = if th.glass {
            Col::hexa(0x16161A, 0.97)
        } else if th.dark {
            Col::lerp(th.panel, Col::hex(0xFFFFFF), 0.04)
        } else {
            Col::hex(0xFFFFFF)
        };
        self.c.fill_rrect(r, 12.0 * s, bg.mul_a(e));
        self.c.stroke_rrect_grad(r, 12.0 * s, 1.0, Col::hexa(if th.dark { 0xFFFFFF } else { 0x000000 }, 0.16 * e), Col::hexa(if th.dark { 0xFFFFFF } else { 0x000000 }, 0.06 * e));
    }

    fn sv_square(&mut self, r: R, hue: Rgb, e: f32) {
        let x0 = r.x.round() as i32;
        let y0 = r.y.round() as i32;
        let w = r.w.round() as i32;
        let h = r.h.round() as i32;
        let rad = 8.0 * self.s;
        let (cx0, cy0, cx1, cy1) = self.c.clip;
        let pw = self.c.pm.width() as i32;
        let data = self.c.pm.data_mut();
        let hr = hue.0 as f32;
        let hg = hue.1 as f32;
        let hb = hue.2 as f32;
        for j in 0..h {
            let y = y0 + j;
            if y < cy0 || y >= cy1 {
                continue;
            }
            let v = 1.0 - j as f32 / h as f32;
            for i in 0..w {
                let x = x0 + i;
                if x < cx0 || x >= cx1 {
                    continue;
                }
                // esquinas redondeadas
                let dx = (i as f32 + 0.5 - rad).min(0.0).abs().max((i as f32 + 0.5 - (w as f32 - rad)).max(0.0));
                let dy = (j as f32 + 0.5 - rad).min(0.0).abs().max((j as f32 + 0.5 - (h as f32 - rad)).max(0.0));
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (rad + 0.5 - d).clamp(0.0, 1.0) * e;
                if cov <= 0.0 {
                    continue;
                }
                let s = i as f32 / w as f32;
                let r = (255.0 + (hr - 255.0) * s) * v;
                let g = (255.0 + (hg - 255.0) * s) * v;
                let b = (255.0 + (hb - 255.0) * s) * v;
                let k = ((y * pw + x) * 4) as usize;
                let inv = 1.0 - cov;
                data[k] = (r * cov + data[k] as f32 * inv) as u8;
                data[k + 1] = (g * cov + data[k + 1] as f32 * inv) as u8;
                data[k + 2] = (b * cov + data[k + 2] as f32 * inv) as u8;
                data[k + 3] = (255.0 * cov + data[k + 3] as f32 * inv) as u8;
            }
        }
    }

    fn hue_bar(&mut self, r: R, e: f32) {
        let n = 36;
        let seg = r.w / n as f32;
        for i in 0..n {
            let c = Rgb::from_hsv(i as f32 * 10.0 + 5.0, 1.0, 1.0);
            let rr = R::new(r.x + seg * i as f32, r.y, seg + 1.0, r.h);
            self.c.fill_rect(rr, Col::from_rgb(c).mul_a(e));
        }
        let th = self.th;
        let bgc = th.bg;
        let _ = bgc;
        self.c.stroke_rrect(r, r.h * 0.5, 1.0, Col::hexa(0xFFFFFF, 0.12 * e));
    }
}

/// Colores de la paleta de los selectores (incluye los colores de pintura de TF2)
pub fn palette() -> Vec<Rgb> {
    [
        0xFFFFFF, 0xECE3CB, 0xFFCE3A, 0xFF8C2E, 0xFF4840, 0xCF6A32, 0xB8383B, 0x6EC8FF, 0x5885A2, 0x000000, 0x2F4F4F, 0x7D4071, 0xE7B53B, 0x729E42, 0xCF7336, 0xA57545, 0x51384A,
        0xC5AF91,
    ]
    .iter()
    .map(|v| Rgb((v >> 16) as u8, (v >> 8) as u8, *v as u8))
    .collect()
}
