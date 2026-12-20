// Icono de la bandeja del sistema y su menú de cristal.
use crate::font::{SizeMode, UiFonts};
use crate::gfx::{self, Canvas, Col, Dib, R};
use crate::i18n::Lang;
use crate::icons::{self, Icon};
use crate::sys::*;
use crate::theme::Theme;
use crate::ui::{self, idn, Cursor, Input, State, Ui, W};
use crate::util;
use tiny_skia::Pixmap;

pub const WM_TRAY: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    icon_size: i32,
    pub added: bool,
    tip: String,
}

fn copy_w(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

impl Tray {
    pub fn new(hwnd: HWND) -> Tray {
        Tray { hwnd, icon: 0, icon_size: 0, added: false, tip: String::new() }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = TRAY_ID;
        d
    }

    /// Icono dibujado al tamaño exacto que pide Windows para la bandeja.
    fn ensure_icon(&mut self) {
        let dpi = unsafe { GetDpiForSystem() };
        let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.clamp(16, 64);
        if self.icon != 0 && size == self.icon_size {
            return;
        }
        let pm = icons::app_icon_pixmap(size as u32);
        let icon = gfx::hicon_from_pixmap(&pm);
        if icon != 0 {
            if self.icon != 0 {
                unsafe {
                    DestroyIcon(self.icon);
                }
            }
            self.icon = icon;
            self.icon_size = size;
        }
    }

    pub fn add(&mut self, tip: &str) {
        self.ensure_icon();
        let mut d = self.data();
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = self.icon;
        copy_w(&mut d.szTip, tip);
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
            self.added = Shell_NotifyIconW(NIM_ADD, &d) != 0;
            d.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
        self.tip = tip.to_string();
    }

    pub fn set_tip(&mut self, tip: &str) {
        if tip == self.tip {
            return;
        }
        let mut d = self.data();
        d.uFlags = NIF_TIP | NIF_SHOWTIP;
        copy_w(&mut d.szTip, tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
        self.tip = tip.to_string();
    }

    pub fn refresh_icon(&mut self) {
        let old = self.icon_size;
        self.ensure_icon();
        if self.icon_size != old && self.added {
            let mut d = self.data();
            d.uFlags = NIF_ICON;
            d.hIcon = self.icon;
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &d);
            }
        }
    }

    pub fn balloon(&mut self, title: &str, text: &str, warning: bool) {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        copy_w(&mut d.szInfoTitle, title);
        copy_w(&mut d.szInfo, text);
        d.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn remove(&mut self) {
        let d = self.data();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
        }
        self.added = false;
    }

    pub fn icon_rect(&self) -> Option<RECT> {
        let mut id: NOTIFYICONIDENTIFIER = unsafe { std::mem::zeroed() };
        id.cbSize = std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32;
        id.hWnd = self.hwnd;
        id.uID = TRAY_ID;
        let mut r = RECT::default();
        let hr = unsafe { Shell_NotifyIconGetRect(&id, &mut r) };
        if hr == 0 && r.right > r.left {
            Some(r)
        } else {
            None
        }
    }

    pub fn window_icon(&self) -> HICON {
        self.icon
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.added {
            self.remove();
        }
        if self.icon != 0 {
            unsafe {
                DestroyIcon(self.icon);
            }
        }
    }
}

// ------------------------------------------------------------------ menú

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    ToggleVisible,
    TogglePreview,
    ToggleSounds,
    Settings,
    ResetMatch,
    OpenFolder,
    Quit,
    Close,
}

pub struct MenuCtx<'a> {
    pub fonts: &'a UiFonts,
    pub lang: &'a Lang,
    pub theme: &'a Theme,
    pub current: u32,
    pub best: u32,
    pub total: u32,
    pub best_ever: u32,
    pub status: String,
    pub status_ok: bool,
    pub visible: bool,
    pub preview: bool,
    pub sounds: bool,
    pub animations: bool,
}

#[derive(Clone, Copy)]
enum Item {
    Toggle(MenuAction, &'static str, Icon),
    Button(MenuAction, &'static str, Icon),
    Sep,
}

const ITEMS: [Item; 10] = [
    Item::Toggle(MenuAction::ToggleVisible, "menu.show", Icon::Eye),
    Item::Toggle(MenuAction::TogglePreview, "menu.preview", Icon::Monitor),
    Item::Toggle(MenuAction::ToggleSounds, "menu.sounds", Icon::Speaker),
    Item::Sep,
    Item::Button(MenuAction::Settings, "menu.settings", Icon::Gear),
    Item::Button(MenuAction::ResetMatch, "menu.reset", Icon::Reset),
    Item::Button(MenuAction::OpenFolder, "menu.folder", Icon::Folder),
    Item::Sep,
    Item::Button(MenuAction::Quit, "menu.quit", Icon::Power),
    Item::Sep,
];

const MENU_W: f32 = 304.0;
const PAD: f32 = 7.0;
const HEADER_H: f32 = 122.0;
const ITEM_H: f32 = 38.0;
const SEP_H: f32 = 9.0;
const SHADOW: f32 = 22.0;

pub struct TrayMenu {
    pub hwnd: HWND,
    pub opened: f64,
    canvas: Canvas,
    dib: Option<Dib>,
    backdrop: Option<Pixmap>,
    pub input: Input,
    st: State,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub s: f32,
    kb: Option<usize>,
    last_frame: f64,
    pub animating: bool,
    pub cursor: Cursor,
    from_bottom: bool,
}

fn item_count() -> usize {
    ITEMS.len() - 1 // el último separador no se usa
}

pub fn menu_height(s: f32) -> f32 {
    let mut h = PAD * 2.0 + HEADER_H;
    for it in ITEMS.iter().take(item_count()) {
        h += match it {
            Item::Sep => SEP_H,
            _ => ITEM_H,
        };
    }
    h * s
}

impl TrayMenu {
    /// Calcula dónde abrir el menú (junto al icono / cursor, dentro del área de trabajo).
    pub fn new(hwnd: HWND, anchor: POINT, icon: Option<RECT>, scale: f32, glass: bool) -> TrayMenu {
        let s = scale;
        let pw = (MENU_W * s).round() as i32;
        let ph = menu_height(s).round() as i32;
        let m = (SHADOW * s).round() as i32;
        let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        unsafe {
            let mon = MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(mon, &mut mi);
        }
        let work = mi.rcWork;
        let full = mi.rcMonitor;
        let gap = (8.0 * s) as i32;
        // la barra de tareas: abajo, arriba, izquierda o derecha
        let (mut px, mut py);
        let from_bottom;
        if work.bottom < full.bottom {
            px = anchor.x - pw / 2;
            py = work.bottom - ph - gap;
            from_bottom = true;
        } else if work.top > full.top {
            px = anchor.x - pw / 2;
            py = work.top + gap;
            from_bottom = false;
        } else if work.left > full.left {
            px = work.left + gap;
            py = anchor.y - ph / 2;
            from_bottom = true;
        } else if work.right < full.right {
            px = work.right - pw - gap;
            py = anchor.y - ph / 2;
            from_bottom = true;
        } else {
            px = anchor.x - pw / 2;
            py = anchor.y - ph - gap;
            from_bottom = true;
        }
        if let Some(r) = icon {
            if from_bottom && work.bottom < full.bottom {
                px = (r.left + r.right) / 2 - pw / 2;
            }
        }
        px = px.clamp(work.left + gap, (work.right - pw - gap).max(work.left));
        py = py.clamp(work.top + gap, (work.bottom - ph - gap).max(work.top));
        let backdrop = if glass {
            gfx::capture_screen(px, py, pw, ph).map(|mut pm| {
                gfx::blur(&mut pm, 22.0 * s);
                pm
            })
        } else {
            None
        };
        TrayMenu {
            hwnd,
            opened: util::now(),
            canvas: Canvas::new((pw + m * 2) as u32, (ph + m * 2) as u32),
            dib: None,
            backdrop,
            input: Input::default(),
            st: State::default(),
            x: px - m,
            y: py - m,
            w: pw + m * 2,
            h: ph + m * 2,
            s,
            kb: None,
            last_frame: util::now(),
            animating: true,
            cursor: Cursor::Arrow,
            from_bottom,
        }
    }

    /// Menú sin ventana (para generar capturas).
    pub fn offscreen(s: f32, backdrop: Option<Pixmap>) -> TrayMenu {
        let pw = (MENU_W * s).round() as i32;
        let ph = menu_height(s).round() as i32;
        let m = (SHADOW * s).round() as i32;
        TrayMenu {
            hwnd: 0,
            opened: util::now() - 10.0,
            canvas: Canvas::new((pw + m * 2) as u32, (ph + m * 2) as u32),
            dib: None,
            backdrop,
            input: Input::default(),
            st: State::default(),
            x: 0,
            y: 0,
            w: pw + m * 2,
            h: ph + m * 2,
            s,
            kb: None,
            last_frame: util::now(),
            animating: false,
            cursor: Cursor::Arrow,
            from_bottom: true,
        }
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.canvas.pm
    }

    /// Simula el ratón encima de un elemento (para las capturas).
    pub fn hover_item(&mut self, index: usize) {
        let s = self.s;
        let mut y = SHADOW * s + PAD * s + HEADER_H * s;
        for (i, it) in ITEMS.iter().take(item_count()).enumerate() {
            let h = match it {
                Item::Sep => SEP_H * s,
                _ => ITEM_H * s,
            };
            if i == index {
                self.input.mx = self.w as f32 * 0.5;
                self.input.my = y + h * 0.5;
                self.input.inside = true;
                return;
            }
            y += h;
        }
    }

    fn selectable() -> Vec<usize> {
        ITEMS.iter().take(item_count()).enumerate().filter(|(_, it)| !matches!(it, Item::Sep)).map(|(i, _)| i).collect()
    }

    /// Dibuja un fotograma; devuelve la acción elegida (si hay).
    pub fn frame(&mut self, ctx: &MenuCtx) -> Option<MenuAction> {
        let now = util::now();
        let dt = ((now - self.last_frame) as f32).clamp(0.0, 0.1);
        self.last_frame = now;
        let s = self.s;
        let th = ctx.theme;
        let m = SHADOW * s;
        let age = (now - self.opened) as f32;
        let t = if ctx.animations { (age / 0.2).clamp(0.0, 1.0) } else { 1.0 };
        let e = 1.0 - (1.0 - t).powi(4);
        let mut animating = t < 1.0;
        let mut action = None;

        // teclado
        let sel = Self::selectable();
        for &(vk, _, _, _) in &self.input.keys {
            match vk {
                VK_ESCAPE => action = Some(MenuAction::Close),
                VK_DOWN | VK_TAB => {
                    let pos = self.kb.and_then(|k| sel.iter().position(|&i| i == k)).map(|p| (p + 1) % sel.len()).unwrap_or(0);
                    self.kb = Some(sel[pos]);
                }
                VK_UP => {
                    let pos = self.kb.and_then(|k| sel.iter().position(|&i| i == k)).map(|p| (p + sel.len() - 1) % sel.len()).unwrap_or(sel.len() - 1);
                    self.kb = Some(sel[pos]);
                }
                VK_RETURN | VK_SPACE => {
                    if let Some(k) = self.kb {
                        action = match ITEMS[k] {
                            Item::Toggle(a, _, _) | Item::Button(a, _, _) => Some(a),
                            Item::Sep => None,
                        };
                    }
                }
                _ => {}
            }
        }
        if self.input.inside && (self.input.mx != 0.0 || self.input.my != 0.0) && self.input.pressed {
            self.kb = None;
        }

        self.canvas.pm.fill(tiny_skia::Color::TRANSPARENT);
        self.canvas.reset_clip();
        let slide = (1.0 - e) * 10.0 * s * if self.from_bottom { 1.0 } else { -1.0 };
        let panel = R::new(m, m + slide, self.w as f32 - m * 2.0, self.h as f32 - m * 2.0);
        let rad = 14.0 * s;
        self.canvas.shadow(panel.offset(0.0, 6.0 * s), rad, 18.0 * s, Col::hexa(0x000000, 0.5 * e));

        // fondo: cristal (pantalla desenfocada) o color del tema
        let mut body = Canvas::new(panel.w.max(1.0) as u32, panel.h.max(1.0) as u32);
        if let Some(bd) = &self.backdrop {
            body.draw_pixmap(bd, 0, 0, 1.0);
            let tint = if th.dark { Col::hexa(0x0C0C10, 0.66) } else { Col::hexa(0xF4F4F7, 0.72) };
            body.fill_rect(R::new(0.0, 0.0, panel.w, panel.h), tint);
            body.radial_glow(panel.w * 0.1, 0.0, panel.w * 0.7, th.aurora[0].mul_a(0.35));
            body.radial_glow(panel.w, panel.h * 0.2, panel.w * 0.6, th.aurora[1].mul_a(0.25));
        } else {
            let bg = if th.dark { Col::lerp(th.panel, th.bg, 0.4).alpha(1.0) } else { th.bg.alpha(1.0) };
            body.clear(bg);
            if th.glass {
                body.radial_glow(panel.w * 0.1, 0.0, panel.w * 0.7, th.aurora[0].mul_a(0.5));
                body.radial_glow(panel.w, panel.h * 0.3, panel.w * 0.6, th.aurora[1].mul_a(0.35));
            }
        }
        // recortar con esquinas redondeadas
        let mut mask = Canvas::new(panel.w.max(1.0) as u32, panel.h.max(1.0) as u32);
        mask.fill_rrect(R::new(0.0, 0.0, panel.w, panel.h), rad, Col::hex(0xFFFFFF));
        for (p, mk) in body.pm.data_mut().chunks_exact_mut(4).zip(mask.pm.data().chunks_exact(4)) {
            let a = mk[3] as u32;
            if a < 255 {
                for v in p.iter_mut() {
                    *v = ((*v as u32 * a) / 255) as u8;
                }
            }
        }
        self.canvas.draw_pixmap(&body.pm, panel.x.round() as i32, panel.y.round() as i32, 1.0);
        let edge = if th.dark { 0xFFFFFF } else { 0x000000 };
        self.canvas.stroke_rrect_grad(panel, rad, 1.0, Col::hexa(edge, 0.22), Col::hexa(edge, 0.07));

        let mut ui = Ui {
            c: &mut self.canvas,
            th,
            f: ctx.fonts,
            st: &mut self.st,
            inp: &self.input,
            s,
            now,
            dt,
            ox: 0.0,
            oy: 0.0,
            view: R::new(0.0, 0.0, self.w as f32, self.h as f32),
            blocked: false,
            disabled: false,
            animating: false,
            wake: f64::INFINITY,
            cursor: Cursor::Arrow,
            anim_on: ctx.animations,
            hwnd: self.hwnd,
            lang: ctx.lang,
        };

        // ---- cabecera
        let hx = panel.x + 16.0 * s;
        let hy = panel.y + PAD * s + 10.0 * s;
        let logo = 34.0 * s;
        icons::draw_app_icon(ui.c, hx, hy, logo);
        let title = "Rachas TF2";
        ui.text(title, hx + logo + 11.0 * s, hy + 15.0 * s, 14.5, W::Bold, th.text);
        let dot = if ctx.status_ok { th.ok } else { th.text3 };
        ui.c.fill_circle(hx + logo + 15.0 * s, hy + 26.0 * s, 3.5 * s, dot);
        ui.text_fit(&ctx.status, hx + logo + 23.0 * s, R::new(0.0, hy + 18.0 * s, 0.0, 16.0 * s), 12.0, W::Regular, panel.w - logo - 60.0 * s, th.text2);
        // tres cifras
        let ty = hy + logo + 12.0 * s;
        let tw = (panel.w - 32.0 * s - 12.0 * s) / 3.0;
        let tiles = [(ctx.best, ctx.lang.t("label.best")), (ctx.current, ctx.lang.t("label.current")), (ctx.total, ctx.lang.t("label.total"))];
        for (i, (v, l)) in tiles.iter().enumerate() {
            let r = R::new(hx + i as f32 * (tw + 6.0 * s), ty, tw, 56.0 * s);
            let tile_bg = if th.dark { Col::hexa(0xFFFFFF, 0.06) } else { Col::hexa(0x000000, 0.05) };
            ui.c.fill_rrect(r, 10.0 * s, tile_bg);
            let vs = v.to_string();
            let col = if i == 1 { th.accent } else { th.text };
            if let Some(d) = &ctx.fonts.display {
                let cap = 17.0 * s;
                if let Some(p) = d.text_path(&vs, cap, SizeMode::Cap, 0.0) {
                    let w = d.measure(&vs, cap, SizeMode::Cap);
                    ui.c.fill_path(&p, col, tiny_skia::Transform::from_translate(r.cx() - w * 0.5, r.y + 10.0 * s + cap));
                }
            } else {
                ui.text_center(&vs, R::new(r.x, r.y + 4.0 * s, r.w, 28.0 * s), 18.0, W::Bold, col);
            }
            let lu = l.to_uppercase();
            let lw = ui.measure(&lu, 10.0, W::Semibold);
            let lx = r.cx() - lw.min(r.w - 10.0 * s) * 0.5;
            ui.text_fit(&lu, lx, R::new(0.0, r.y + 34.0 * s, 0.0, 16.0 * s), 10.0, W::Semibold, r.w - 10.0 * s, th.text2);
        }

        // ---- elementos
        let mut y = panel.y + PAD * s + HEADER_H * s;
        let ix = panel.x + PAD * s;
        let iw = panel.w - PAD * 2.0 * s;
        let sep = if th.dark { Col::hexa(0xFFFFFF, 0.08) } else { Col::hexa(0x000000, 0.08) };
        ui.c.fill_rect(R::new(ix + 8.0 * s, y - 5.0 * s, iw - 16.0 * s, 1.0), sep);
        for (i, it) in ITEMS.iter().take(item_count()).enumerate() {
            match *it {
                Item::Sep => {
                    ui.c.fill_rect(R::new(ix + 8.0 * s, y + SEP_H * s * 0.5, iw - 16.0 * s, 1.0), sep);
                    y += SEP_H * s;
                }
                Item::Toggle(a, key, icon) | Item::Button(a, key, icon) => {
                    let r = R::new(ix, y, iw, ITEM_H * s);
                    let iid = idn(ui::id("menu"), i as u64);
                    let (h, held, clicked) = ui.press(iid, r);
                    let target = if h || self.kb == Some(i) { 1.0 } else { 0.0 };
                    let hv = ui.anim(iid, target, 22.0);
                    let danger = a == MenuAction::Quit;
                    if hv > 0.0 {
                        let hb = if danger { th.danger.mul_a(0.16 * hv) } else if th.dark { Col::hexa(0xFFFFFF, 0.08 * hv) } else { Col::hexa(0x000000, 0.06 * hv) };
                        let pr = if held { 0.985 } else { 1.0 };
                        let rr = R::new(r.cx() - r.w * pr * 0.5, r.y, r.w * pr, r.h);
                        ui.c.fill_rrect(rr, 9.0 * s, hb);
                    }
                    let fg = if danger { th.danger } else { th.text };
                    let ic = if danger { th.danger } else { Col::lerp(th.text2, th.accent, hv) };
                    let icon = match (a, ctx.visible, ctx.sounds) {
                        (MenuAction::ToggleVisible, false, _) => Icon::EyeOff,
                        (MenuAction::ToggleSounds, _, false) => Icon::SpeakerOff,
                        _ => icon,
                    };
                    ui.icon(icon, r.x + 20.0 * s, r.cy(), 17.0, ic);
                    let label = ctx.lang.t(key).to_string();
                    ui.text_fit(&label, r.x + 40.0 * s, r, 13.5, W::Regular, r.w - 100.0 * s, fg);
                    if let Item::Toggle(..) = it {
                        let mut v = match a {
                            MenuAction::ToggleVisible => ctx.visible,
                            MenuAction::TogglePreview => ctx.preview,
                            _ => ctx.sounds,
                        };
                        // el interruptor es solo visual: la fila entera responde al clic
                        let saved = ui.inp;
                        let _ = saved;
                        ui.blocked = true;
                        ui.toggle(idn(iid, 9), r.right() - 54.0 * s, r.cy(), &mut v);
                        ui.blocked = false;
                    } else if a == MenuAction::Settings {
                        ui.icon(Icon::ChevronRight, r.right() - 18.0 * s, r.cy(), 13.0, th.text3);
                    }
                    if clicked {
                        action = Some(a);
                    }
                    y += ITEM_H * s;
                }
            }
        }
        animating |= ui.animating;
        self.cursor = ui.cursor;
        drop(ui);
        self.animating = animating;
        self.input.end_frame();
        action
    }

    pub fn present(&mut self, alpha: f32) {
        let age = (util::now() - self.opened) as f32;
        let _ = age;
        if Dib::ensure(&mut self.dib, self.w, self.h) {
            let d = self.dib.as_mut().unwrap();
            d.upload(&self.canvas.pm);
            d.update_layered(self.hwnd, self.x, self.y, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
}
