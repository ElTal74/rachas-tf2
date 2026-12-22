// Ventana de ajustes: barra lateral, vista previa en vivo y páginas de opciones.
use crate::config::{Config, Stats, FONTS, POSITIONS};
use crate::font::{FontSet, UiFonts};
use crate::gfx::{Canvas, Col, Dib, R};
use crate::i18n::{Lang, LANGS};
use crate::icons::{self, Icon};
use crate::overlay::{self, Animator, Labels};
use crate::sound::CATALOG;
use crate::sys::*;
use crate::theme::{self, Theme};
use crate::tracker::{StreakEvent, Tracker};
use crate::ui::{self, idn, Btn, Cursor, Input, State, Ui, W};
use crate::util::{self, Rgb};
use tiny_skia::Pixmap;

pub const BASE_W: f32 = 1060.0;
pub const BASE_H: f32 = 730.0;
const SIDEBAR: f32 = 236.0;
const HEADER: f32 = 78.0;
const FOOTER: f32 = 62.0;
const PREVIEW_H: f32 = 214.0;
pub const CAPTION_H: f32 = 52.0;

pub const PAGES: [(&str, Icon); 9] = [
    ("general", Icon::Sliders),
    ("counter", Icon::Text),
    ("style", Icon::Palette),
    ("position", Icon::Target),
    ("animations", Icon::Sparkle),
    ("tremble", Icon::Pulse),
    ("sounds", Icon::Speaker),
    ("behavior", Icon::Flag),
    ("about", Icon::Chart),
];

pub enum Action {
    Changed,
    PlaySound(String, f32),
    PlayEvent(StreakEvent),
    ResetMatch,
    ResetStats,
    Open(String),
    Close,
    Minimize,
    BrowseFont,
    BrowseTf2,
    BrowseSound(u8),
}

/// Información de solo lectura que la app le pasa a la ventana.
pub struct Ctx<'a> {
    pub fonts: &'a UiFonts,
    pub lang: &'a Lang,
    pub overlay_font: &'a FontSet,
    pub labels: &'a Labels,
    pub stats: &'a Stats,
    pub status: &'a Status,
    pub win11: bool,
}

#[derive(Default, Clone)]
pub struct Status {
    pub tf2_running: bool,
    pub tf_dir: String,
    pub tf_how: String,
    pub log_path: String,
    pub log_exists: bool,
    pub log_size: u64,
    pub log_age: Option<f64>,
    pub names: Vec<String>,
    pub names_source: String,
    pub font_desc: String,
    pub sounds_loaded: usize,
    pub sound_error: String,
    pub recent: Vec<String>,
    pub in_match: bool,
    pub map: String,
    pub current: u32,
    pub best: u32,
    pub total: u32,
    pub deaths: u32,
}

struct Flow {
    x: f32,
    w: f32,
    y: f32,
}

struct Card {
    id: u64,
    y0: f32,
    first: bool,
}

pub struct Settings {
    pub hwnd: HWND,
    pub cfg: Config,
    pub original: Config,
    pub page: usize,
    pub st: State,
    pub input: Input,
    canvas: Canvas,
    layer: Canvas,
    dib: Option<Dib>,
    scroll: [f32; 9],
    scroll_target: [f32; 9],
    content_h: [f32; 9],
    page_t: f64,
    last_frame: f64,
    pub demo: Tracker,
    pub demo_anim: Animator,
    pub desktop_preview: bool,
    zoom: usize,
    scene: Option<Pixmap>,
    backdrop: Option<(String, u32, u32, Pixmap)>,
    pub save_at: f64,
    saved_at: f64,
    pub wake: f64,
    pub animating: bool,
    pub cursor: Cursor,
    pub scale: f32,
    pub needs_render: bool,
    pub transparent: bool,
    opened_at: f64,
    pub copied_at: f64,
    pending_sound_pick: Option<(u8, String)>,
}

pub fn sound_label(lang: &Lang, id: &str) -> String {
    for o in CATALOG.iter() {
        if o.id == id {
            return match o.group {
                0 => lang.t(o.key).to_string(),
                5 => format!("{} · {}", lang.t("snd.builtin"), lang.t(o.key)),
                _ => format!("TF2 · {}", lang.t(o.key)),
            };
        }
    }
    if let Some(p) = id.strip_prefix("file:") {
        return format!("{} {}", "📄", std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    }
    id.to_string()
}

impl Settings {
    pub fn new(hwnd: HWND, cfg: &Config, page: usize, scale: f32) -> Settings {
        let mut demo = Tracker::default();
        demo.set_demo(7, 5, 12, 3);
        let now = util::now();
        Settings {
            hwnd,
            cfg: cfg.clone(),
            original: cfg.clone(),
            page: page.min(PAGES.len() - 1),
            st: State::default(),
            input: Input::default(),
            canvas: Canvas::new(1, 1),
            layer: Canvas::new(1, 1),
            dib: None,
            scroll: [0.0; 9],
            scroll_target: [0.0; 9],
            content_h: [0.0; 9],
            page_t: now,
            last_frame: now,
            demo,
            demo_anim: Animator::default(),
            desktop_preview: false,
            zoom: 0,
            scene: None,
            backdrop: None,
            save_at: 0.0,
            saved_at: -10.0,
            wake: f64::INFINITY,
            animating: true,
            cursor: Cursor::Arrow,
            scale,
            needs_render: true,
            transparent: false,
            opened_at: now,
            copied_at: -10.0,
            pending_sound_pick: None,
        }
    }

    pub fn set_page(&mut self, p: usize) {
        if p != self.page && p < PAGES.len() {
            self.page = p;
            self.page_t = util::now();
            self.st.popup = None;
            self.st.focus = 0;
            self.needs_render = true;
        }
    }

    pub fn reset_demo(&mut self) {
        self.demo = Tracker::default();
        self.demo.set_demo(7, 5, 12, 3);
        self.demo.reset_on_team_change = self.cfg.reset_on_team_change;
        self.demo_anim = Animator::default();
    }

    pub fn set_custom_sound(&mut self, slot: u8, path: String) {
        self.pending_sound_pick = Some((slot, path));
        self.needs_render = true;
    }

    /// Dibuja un fotograma (y atiende la entrada). Devuelve las acciones para la app.
    pub fn frame(&mut self, ctx: &Ctx, w: i32, h: i32) -> Vec<Action> {
        let mut acts: Vec<Action> = Vec::new();
        let now = util::now();
        let dt = ((now - self.last_frame) as f32).clamp(0.0, 0.1);
        self.last_frame = now;
        self.canvas.resize(w as u32, h as u32);
        self.canvas.reset_clip();
        let th = theme::get(&self.cfg.theme);
        let s = self.scale;
        let ww = w as f32;
        let wh = h as f32;
        let anim_on = self.cfg.ui_animations;

        // Elegir un sonido propio (resultado del diálogo)
        if let Some((slot, path)) = self.pending_sound_pick.take() {
            let id = format!("file:{}", path);
            match slot {
                0 => self.cfg.sound_kill = id.clone(),
                1 => self.cfg.sound_record = id.clone(),
                2 => self.cfg.sound_milestone = id.clone(),
                3 => self.cfg.sound_death = id.clone(),
                _ => self.cfg.sound_team = id.clone(),
            }
            acts.push(Action::Changed);
            acts.push(Action::PlaySound(id, 0.9));
        }

        // ---- fondo
        self.draw_background(&th, w, h);

        let mut animating = false;
        let mut wake = f64::INFINITY;
        let mut cursor = Cursor::Arrow;
        let blocked = self.st.popup.is_some();
        let mut changed = false;

        let sidebar_w = SIDEBAR * s;
        let content_x = sidebar_w;
        let content_w = ww - sidebar_w;
        let show_preview = self.page >= 1 && self.page <= 7;
        let header_h = HEADER * s;
        let footer_h = FOOTER * s;
        let pad_x = 26.0 * s;
        let preview_r = R::new(content_x + pad_x, header_h, content_w - pad_x * 2.0, PREVIEW_H * s);
        let view_y = if show_preview { preview_r.bottom() + 14.0 * s } else { header_h };
        let view = R::new(content_x, view_y, content_w, wh - footer_h - view_y);

        // ---- barra lateral, cabecera y vista previa (lienzo principal)
        {
            let mut ui = Ui {
                c: &mut self.canvas,
                th: &th,
                f: ctx.fonts,
                st: &mut self.st,
                inp: &self.input,
                s,
                now,
                dt,
                ox: 0.0,
                oy: 0.0,
                view: R::new(0.0, 0.0, ww, wh),
                blocked,
                disabled: false,
                animating: false,
                wake: f64::INFINITY,
                cursor: Cursor::Arrow,
                anim_on,
                hwnd: self.hwnd,
                lang: ctx.lang,
            };
            // barra lateral
            if !th.glass {
                ui.c.fill_rect(R::new(0.0, 0.0, sidebar_w, wh), th.sidebar);
                ui.c.fill_rect(R::new(sidebar_w - 1.0, 0.0, 1.0, wh), th.border);
            } else {
                ui.c.fill_rect(R::new(0.0, 0.0, sidebar_w, wh), Col::hexa(0x000000, 0.28));
                ui.c.fill_rect(R::new(sidebar_w - 1.0, 0.0, 1.0, wh), Col::hexa(0xFFFFFF, 0.07));
            }
            let logo = 38.0 * s;
            icons::draw_app_icon(ui.c, 22.0 * s, 22.0 * s, logo);
            let title_x = 22.0 * s + logo + 12.0 * s;
            if let Some(d) = &ctx.fonts.display {
                let cap = 15.0 * s;
                let base = 22.0 * s + logo * 0.5 + cap * 0.1;
                let fs: &FontSet = d;
                let tp = fs.text_path("RACHAS", cap, crate::font::SizeMode::Cap, cap * 0.04);
                if let Some(p) = tp {
                    ui.c.fill_path(&p, th.text, tiny_skia::Transform::from_translate(title_x, base));
                }
                let w1 = fs.measure("RACHAS ", cap, crate::font::SizeMode::Cap);
                if let Some(p) = fs.text_path("TF2", cap, crate::font::SizeMode::Cap, cap * 0.04) {
                    ui.c.fill_path(&p, th.accent, tiny_skia::Transform::from_translate(title_x + w1, base));
                }
            } else {
                let base = 22.0 * s + logo * 0.5 + 5.0 * s;
                let w1 = ui.text("Rachas ", title_x, base, 17.0, W::Bold, th.text);
                ui.text("TF2", title_x + w1, base, 17.0, W::Bold, th.accent);
            }
            let ver = format!("v{} · Rust", env!("CARGO_PKG_VERSION"));
            ui.text(&ver, title_x, 22.0 * s + logo * 0.5 + 21.0 * s, 11.5, W::Regular, th.text3);

            let nav_y0 = 96.0 * s;
            let item_h = 40.0 * s;
            let sel_y = ui.anim(ui::id("nav.sel"), self.page as f32, 18.0);
            let sel_r = R::new(12.0 * s, nav_y0 + sel_y * (item_h + 4.0 * s), sidebar_w - 24.0 * s, item_h);
            let pill = if th.glass { Col::hexa(0xFFFFFF, 0.09) } else { th.control_hover };
            ui.c.fill_rrect(sel_r, 10.0 * s, pill);
            if th.glass {
                ui.c.stroke_rrect_grad(sel_r, 10.0 * s, 1.0, Col::hexa(0xFFFFFF, 0.16), Col::hexa(0xFFFFFF, 0.03));
            }
            ui.c.fill_rrect(R::new(sel_r.x + 2.0 * s, sel_r.cy() - 8.0 * s, 3.0 * s, 16.0 * s), 1.5 * s, th.accent);
            for (i, (key, icon)) in PAGES.iter().enumerate() {
                let r = R::new(12.0 * s, nav_y0 + i as f32 * (item_h + 4.0 * s), sidebar_w - 24.0 * s, item_h);
                let nid = idn(ui::id("nav"), i as u64);
                let (hov, _, clicked) = ui.press(nid, r);
                let hv = ui.anim(nid, if hov && i != self.page { 1.0 } else { 0.0 }, 20.0);
                if hv > 0.0 {
                    ui.c.fill_rrect(r, 10.0 * s, th.control.mul_a(hv));
                }
                let on = i == self.page;
                let col = if on { th.text } else { Col::lerp(th.text2, th.text, hv) };
                ui.icon(*icon, r.x + 22.0 * s, r.cy(), 18.0, if on { th.accent } else { col });
                let label = ctx.lang.t(&format!("nav.{}", key)).to_string();
                ui.text_in(&label, r.x + 42.0 * s, r, 13.5, if on { W::Semibold } else { W::Regular }, col);
                if clicked {
                    if i != self.page {
                        self.page_t = now;
                        ui.st.popup = None;
                        ui.st.focus = 0;
                    }
                    self.page = i;
                }
            }
            // estado abajo
            let st_r = R::new(14.0 * s, wh - 74.0 * s, sidebar_w - 28.0 * s, 58.0 * s);
            ui.c.fill_rrect(st_r, 12.0 * s, th.control.mul_a(0.7));
            let (dot, txt) = if ctx.status.tf2_running {
                (th.ok, if ctx.status.in_match { ctx.lang.t("tray.in_match") } else { ctx.lang.t("tray.running") })
            } else {
                (th.text3, ctx.lang.t("tray.waiting"))
            };
            ui.c.fill_circle(st_r.x + 16.0 * s, st_r.y + 20.0 * s, 4.0 * s, dot);
            if ctx.status.tf2_running {
                let pulse = ((now * 2.0).sin() * 0.5 + 0.5) as f32;
                ui.c.fill_circle(st_r.x + 16.0 * s, st_r.y + 20.0 * s, (4.0 + 4.0 * pulse) * s, dot.mul_a(0.25 * (1.0 - pulse)));
                ui.wake = ui.wake.min(now + 0.05);
            }
            let txt = txt.to_string();
            ui.text_fit(&txt, st_r.x + 28.0 * s, R::new(st_r.x, st_r.y + 10.0 * s, st_r.w, 20.0 * s), 12.5, W::Semibold, st_r.w - 36.0 * s, th.text);
            let (ws, _) = process_memory();
            let mem = format!("{} {:.1} MB", ctx.lang.t("status.memory"), ws as f64 / 1048576.0);
            ui.text_in(&mem, st_r.x + 28.0 * s, R::new(st_r.x, st_r.y + 30.0 * s, st_r.w, 20.0 * s), 11.5, W::Regular, th.text3);

            // cabecera
            let (pkey, _) = PAGES[self.page];
            let title = ctx.lang.t(&format!("nav.{}", pkey)).to_string();
            let sub = ctx.lang.t(&format!("page.{}", pkey)).to_string();
            let tt = ui.anim_from(idn(ui::id("title"), self.page as u64), 0.0, 1.0, 14.0);
            let ty = (1.0 - tt) * 6.0 * s;
            ui.text(&title, content_x + pad_x, 36.0 * s + ty, 22.0, W::Bold, th.text.mul_a(tt));
            ui.text_fit(&sub, content_x + pad_x, R::new(0.0, 44.0 * s + ty, 0.0, 22.0 * s), 12.5, W::Regular, content_w - pad_x * 2.0 - 100.0 * s, th.text2.mul_a(tt));
            // botones de ventana
            let bw = 46.0 * s;
            let bh = 34.0 * s;
            let close_r = R::new(ww - bw - 6.0 * s, 6.0 * s, bw, bh);
            let min_r = R::new(close_r.x - bw, 6.0 * s, bw, bh);
            if ui.icon_button(ui::id("win.min"), min_r, Icon::Minimize, th.text2, th.control_hover) {
                acts.push(Action::Minimize);
            }
            if ui.icon_button(ui::id("win.close"), close_r, Icon::Close, th.text2, th.danger.mul_a(0.85)) {
                acts.push(Action::Close);
            }

            // vista previa
            if show_preview {
                let pt = ui.anim_from(ui::id("preview.in"), 0.0, 1.0, 10.0);
                let _ = pt;
                let pv = Pv {
                    scene: &mut self.scene,
                    demo: &mut self.demo,
                    demo_anim: &mut self.demo_anim,
                    cfg: &self.cfg,
                    zoom: &mut self.zoom,
                    desktop_preview: &mut self.desktop_preview,
                };
                if preview_card(pv, &mut ui, ctx, preview_r, &mut acts) {
                    changed = true;
                }
            }
            animating |= ui.animating;
            wake = wake.min(ui.wake);
            if ui.cursor != Cursor::Arrow {
                cursor = ui.cursor;
            }
        }

        // ---- contenido de la página (capa con desplazamiento)
        {
            let vw = view.w.max(1.0) as u32;
            let vh = view.h.max(1.0) as u32;
            self.layer.resize(vw, vh);
            self.layer.pm.fill(tiny_skia::Color::TRANSPARENT);
            self.layer.reset_clip();
            let p = self.page;
            // rueda del ratón
            if !blocked && view.contains(self.input.mx, self.input.my) && self.input.wheel != 0.0 {
                self.scroll_target[p] -= self.input.wheel * 90.0 * s;
            }
            let max_scroll = (self.content_h[p] - view.h + 24.0 * s).max(0.0);
            self.scroll_target[p] = self.scroll_target[p].clamp(0.0, max_scroll);
            if anim_on {
                let k = 1.0 - (-dt * 16.0).exp();
                self.scroll[p] += (self.scroll_target[p] - self.scroll[p]) * k;
                if (self.scroll_target[p] - self.scroll[p]).abs() < 0.3 {
                    self.scroll[p] = self.scroll_target[p];
                } else {
                    animating = true;
                }
            } else {
                self.scroll[p] = self.scroll_target[p];
            }
            let scroll = self.scroll[p];
            let page_age = (now - self.page_t) as f32;
            let tp = if anim_on { (page_age / 0.28).clamp(0.0, 1.0) } else { 1.0 };
            let ease = 1.0 - (1.0 - tp).powi(3);
            if tp < 1.0 {
                animating = true;
            }
            let slide = (1.0 - ease) * 18.0 * s;
            let mut ui = Ui {
                c: &mut self.layer,
                th: &th,
                f: ctx.fonts,
                st: &mut self.st,
                inp: &self.input,
                s,
                now,
                dt,
                ox: view.x,
                oy: view.y,
                view,
                blocked,
                disabled: false,
                animating: false,
                wake: f64::INFINITY,
                cursor: Cursor::Arrow,
                anim_on,
                hwnd: self.hwnd,
                lang: ctx.lang,
            };
            let mut fl = Flow { x: pad_x, w: view.w - pad_x * 2.0, y: 6.0 * s - scroll + slide };
            let y_start = fl.y;
            let mut cfg = self.cfg.clone();
            let mut demo_reset = false;
            let ch = match p {
                0 => page_general(&mut ui, &mut fl, &mut cfg, ctx, &mut acts, self.copied_at),
                1 => page_counter(&mut ui, &mut fl, &mut cfg, ctx),
                2 => page_style(&mut ui, &mut fl, &mut cfg, ctx, &mut acts),
                3 => page_position(&mut ui, &mut fl, &mut cfg, ctx),
                4 => page_animations(&mut ui, &mut fl, &mut cfg, ctx),
                5 => page_tremble(&mut ui, &mut fl, &mut cfg, ctx, &mut demo_reset),
                6 => page_sounds(&mut ui, &mut fl, &mut cfg, ctx, &mut acts),
                7 => page_behavior(&mut ui, &mut fl, &mut cfg, ctx, &mut acts),
                _ => page_about(&mut ui, &mut fl, &mut cfg, ctx, &mut acts),
            };
            if ch {
                changed = true;
                self.cfg = cfg;
            }
            if demo_reset {
                self.demo.set_demo(7, 5, 12, 3);
            }
            self.content_h[p] = fl.y - y_start + 10.0 * s;
            animating |= ui.animating;
            wake = wake.min(ui.wake);
            if ui.cursor != Cursor::Arrow {
                cursor = ui.cursor;
            }
            // barra de desplazamiento
            if max_scroll > 1.0 {
                let track_h = view.h - 16.0 * s;
                let thumb_h = (track_h * view.h / (self.content_h[p] + 24.0 * s)).max(30.0 * s);
                let ty = 8.0 * s + (track_h - thumb_h) * (scroll / max_scroll).clamp(0.0, 1.0);
                let over = view.contains(self.input.mx, self.input.my);
                let a = ui.anim(ui::id("scrollbar"), if over { 1.0 } else { 0.35 }, 10.0);
                ui.c.fill_rrect(R::new(view.w - 9.0 * s, ty, 4.0 * s, thumb_h), 2.0 * s, th.text2.mul_a(0.35 * a));
            }
            drop(ui);
            // pegar la capa con un fundido al cambiar de página
            self.canvas.draw_pixmap(&self.layer.pm, view.x as i32, view.y as i32, ease);
            // degradado suave arriba y abajo del área desplazable
            if scroll > 1.0 {
                let fade = R::new(view.x, view.y, view.w, 14.0 * s);
                self.canvas.fill_rrect_vgrad(fade, 0.0, th.bg.mul_a(if th.glass { 0.0 } else { 0.6 }), th.bg.alpha(0.0));
            }
        }

        // ---- pie y ventanas emergentes
        {
            let mut ui = Ui {
                c: &mut self.canvas,
                th: &th,
                f: ctx.fonts,
                st: &mut self.st,
                inp: &self.input,
                s,
                now,
                dt,
                ox: 0.0,
                oy: 0.0,
                view: R::new(0.0, 0.0, ww, wh),
                blocked,
                disabled: false,
                animating: false,
                wake: f64::INFINITY,
                cursor: Cursor::Arrow,
                anim_on,
                hwnd: self.hwnd,
                lang: ctx.lang,
            };
            let fy = wh - footer_h;
            ui.c.fill_rect(R::new(content_x, fy, content_w, 1.0), if th.glass { Col::hexa(0xFFFFFF, 0.06) } else { th.border });
            let by = fy + (footer_h - 36.0 * s) * 0.5;
            let l1 = ctx.lang.t("footer.defaults").to_string();
            let w1 = ui.measure(&l1, 13.0, W::Semibold) + 50.0 * s;
            if ui.button(ui::id("f.defaults"), R::new(content_x + pad_x, by, w1, 36.0 * s), &l1, Btn::Secondary, Some(Icon::Reset)) {
                self.cfg = self.cfg.defaults_keeping_identity();
                changed = true;
            }
            let l2 = ctx.lang.t("footer.undo").to_string();
            let w2 = ui.measure(&l2, 13.0, W::Semibold) + 50.0 * s;
            let can_undo = self.cfg != self.original;
            ui.disabled = !can_undo;
            if ui.button(ui::id("f.undo"), R::new(content_x + pad_x + w1 + 10.0 * s, by, w2, 36.0 * s), &l2, Btn::Ghost, Some(Icon::Undo)) {
                self.cfg = self.original.clone();
                changed = true;
            }
            ui.disabled = false;
            // aviso de guardado
            let since = (now - self.saved_at) as f32;
            let a = if since < 2.2 { 1.0 } else { (1.0 - (since - 2.2) / 0.5).clamp(0.0, 1.0) };
            if a > 0.0 {
                if a < 1.0 {
                    ui.animating = true;
                } else {
                    ui.wake = ui.wake.min(self.saved_at + 2.21);
                }
                let txt = ctx.lang.t("footer.saved").to_string();
                let tw = ui.measure(&txt, 12.5, W::Semibold);
                let x = ww - pad_x - tw;
                ui.icon(Icon::Check, x - 14.0 * s, fy + footer_h * 0.5, 15.0, th.ok.mul_a(a));
                ui.text_in(&txt, x, R::new(0.0, fy, 0.0, footer_h), 12.5, W::Semibold, th.text2.mul_a(a));
            }
            ui.blocked = false;
            ui.popups(ww, wh);
            animating |= ui.animating;
            wake = wake.min(ui.wake);
            if ui.cursor != Cursor::Arrow {
                cursor = ui.cursor;
            }
        }

        // Escape cierra (si no hay nada abierto)
        if self.st.popup.is_none() && self.st.focus == 0 && self.st.capture == 0 && self.input.keys.iter().any(|k| k.0 == VK_ESCAPE) && !blocked {
            acts.push(Action::Close);
        }
        // Captura de atajos de teclado
        if self.st.capture != 0 {
            for &(vk, ctrl, shift, alt) in &self.input.keys {
                if vk == VK_ESCAPE {
                    self.st.capture = 0;
                    break;
                }
                if matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN) {
                    continue;
                }
                let name = crate::app::hotkey_name(vk, ctrl, shift, alt);
                if !name.is_empty() {
                    self.st.captured = Some((self.st.capture, name));
                    self.st.capture = 0;
                    self.needs_render = true;
                    animating = true;
                }
                break;
            }
        }

        if changed {
            acts.push(Action::Changed);
            self.save_at = now + 0.45;
            animating = true;
        }
        if self.save_at > 0.0 {
            wake = wake.min(self.save_at);
        }
        // animación de la demo de la vista previa
        self.animating = animating;
        self.wake = wake;
        self.cursor = cursor;
        self.input.end_frame();
        self.needs_render = false;
        acts
    }

    pub fn mark_saved(&mut self) {
        self.saved_at = util::now();
        self.save_at = 0.0;
        self.needs_render = true;
    }

    /// Pasa el fotograma a la ventana.
    pub fn present(&mut self) {
        let w = self.canvas.w();
        let h = self.canvas.h();
        if Dib::ensure(&mut self.dib, w, h) {
            let d = self.dib.as_mut().unwrap();
            d.upload(&self.canvas.pm);
            d.blit_to_window(self.hwnd);
        }
    }

    pub fn canvas_pixmap(&self) -> &Pixmap {
        &self.canvas.pm
    }

    fn draw_background(&mut self, th: &Theme, w: i32, h: i32) {
        if self.transparent {
            // Windows dibuja el cristal detrás; solo un velo del color del tema
            let veil = if th.glass { th.bg.alpha(0.55) } else { th.bg.alpha(0.82) };
            self.canvas.pm.fill(tiny_skia::Color::TRANSPARENT);
            self.canvas.fill_rect(R::new(0.0, 0.0, w as f32, h as f32), veil);
            if th.glass {
                let key = format!("{}-t", th.id);
                self.ensure_aurora(th, w, h, &key, 0.5);
                if let Some((_, _, _, pm)) = &self.backdrop {
                    self.canvas.draw_pixmap(pm, 0, 0, 1.0);
                }
            }
            return;
        }
        if th.glass {
            let key = th.id.to_string();
            self.ensure_aurora(th, w, h, &key, 1.0);
            if let Some((_, _, _, pm)) = &self.backdrop {
                let src = pm.clone();
                self.canvas.pm = src;
            }
        } else {
            self.canvas.clear(th.bg);
        }
    }

    fn ensure_aurora(&mut self, th: &Theme, w: i32, h: i32, key: &str, strength: f32) {
        let ok = matches!(&self.backdrop, Some((k, bw, bh, _)) if k == key && *bw == w as u32 && *bh == h as u32);
        if ok {
            return;
        }
        // Se dibuja a 1/4 de tamaño y se amplía: suave y rápido
        let sw = (w / 4).max(1) as u32;
        let sh = (h / 4).max(1) as u32;
        let mut small = Canvas::new(sw, sh);
        if strength >= 1.0 {
            small.clear(th.bg);
        }
        let fw = sw as f32;
        let fh = sh as f32;
        let a = th.aurora;
        small.radial_glow(fw * 0.12, fh * 0.05, fw * 0.55, a[0].mul_a(strength));
        small.radial_glow(fw * 0.95, fh * 0.25, fw * 0.45, a[1].mul_a(strength));
        small.radial_glow(fw * 0.55, fh * 1.05, fw * 0.6, a[2].mul_a(strength));
        small.radial_glow(fw * 0.3, fh * 0.75, fw * 0.3, a[0].mul_a(0.4 * strength));
        crate::gfx::blur(&mut small.pm, 6.0);
        let mut big = Canvas::new(w as u32, h as u32);
        big.draw_pixmap_scaled(&small.pm, 0.0, 0.0, 4.0, 1.0);
        // grano muy suave para que el degradado no tenga bandas
        let data = big.pm.data_mut();
        let mut seed: u32 = 0x1234_5678;
        for px in data.chunks_exact_mut(4) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = ((seed & 7) as i16) - 3;
            if px[3] > 0 {
                let a = px[3] as i16;
                for c in px.iter_mut().take(3) {
                    *c = (*c as i16 + n).clamp(0, a) as u8;
                }
            }
        }
        self.backdrop = Some((key.to_string(), w as u32, h as u32, big.pm));
    }

    fn ensure_scene(&mut self, w: u32, h: u32) {
        if let Some(sc) = &self.scene {
            if sc.width() == w && sc.height() == h {
                return;
            }
        }
        self.scene = Some(draw_scene(w, h));
    }

}

// ------------------------------------------------------------------ ayudas de maquetación

fn card(ui: &mut Ui, fl: &mut Flow, title_key: &str, icon: Icon) -> Card {
    let s = ui.s;
    let id = ui::id(title_key);
    let h = ui.st.heights.get(&id).copied().unwrap_or(120.0 * s);
    let r = R::new(fl.x, fl.y, fl.w, h);
    ui.panel(r, 14.0 * s);
    let th = ui.th;
    ui.icon(icon, r.x + 26.0 * s, r.y + 25.0 * s, 16.0, th.accent);
    let t = ui.lang.t(title_key).to_string();
    ui.text_in(&t, r.x + 44.0 * s, R::new(0.0, r.y + 13.0 * s, 0.0, 24.0 * s), 14.0, W::Semibold, th.text);
    let c = Card { id, y0: fl.y, first: true };
    fl.y += 46.0 * s;
    c
}

fn card_end(ui: &mut Ui, fl: &mut Flow, c: Card) {
    let s = ui.s;
    fl.y += 8.0 * s;
    let h = fl.y - c.y0;
    let old = ui.st.heights.insert(c.id, h);
    if old.map(|o| (o - h).abs() > 0.5).unwrap_or(true) {
        ui.animating = true;
    }
    fl.y += 16.0 * s;
}

/// Fila con etiqueta y explicación a la izquierda y el control a la derecha.
fn row(ui: &mut Ui, fl: &Flow, y: &mut f32, c: &mut Card, label: &str, hint: &str, cw: f32, chh: f32) -> R {
    let s = ui.s;
    let pad = 20.0 * s;
    let ix = fl.x + pad;
    let iw = fl.w - pad * 2.0;
    let cw = cw * s;
    let chh = chh * s;
    let lw = (iw - cw - 24.0 * s).max(120.0 * s);
    let hint_h = if hint.is_empty() { 0.0 } else { ui.paragraph_height(hint, lw, 12.0, W::Regular, 17.0) };
    let label_h = 19.0 * s;
    let content_h = label_h + if hint.is_empty() { 0.0 } else { 2.0 * s + hint_h };
    let rh = content_h.max(chh) + 22.0 * s;
    let th = ui.th;
    if !c.first {
        ui.c.fill_rect(R::new(ix, *y, iw, 1.0), if th.glass { Col::hexa(0xFFFFFF, 0.06) } else { th.border });
    }
    let top = *y + (rh - content_h) * 0.5;
    ui.text_in(label, ix, R::new(0.0, top, 0.0, label_h), 13.5, W::Semibold, th.text);
    if !hint.is_empty() {
        ui.paragraph(hint, ix, top + label_h + 2.0 * s, lw, 12.0, W::Regular, th.text2, 17.0);
    }
    let r = R::new(ix + iw - cw, *y + (rh - chh) * 0.5, cw, chh);
    *y += rh;
    c.first = false;
    r
}

macro_rules! rowf {
    ($ui:expr, $fl:expr, $c:expr, $label:expr, $hint:expr, $cw:expr, $ch:expr) => {{
        let mut y = $fl.y;
        let r = row($ui, $fl, &mut y, $c, $label, $hint, $cw, $ch);
        $fl.y = y;
        r
    }};
}

fn t(ui: &Ui, key: &str) -> String {
    ui.lang.tn(key)
}

fn toggle_row(ui: &mut Ui, fl: &mut Flow, c: &mut Card, key: &str, v: &mut bool) -> bool {
    let label = t(ui, key);
    let hk = format!("{}_hint", key);
    let hint = if ui.lang.t(&hk) == hk { String::new() } else { t(ui, &hk) };
    let r = rowf!(ui, fl, c, &label, &hint, 44.0, 24.0);
    ui.toggle(ui::id(key), r.x, r.cy(), v)
}

fn fmt_val(v: f32, unit: &str) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}{}", v.round() as i64, unit)
    } else {
        format!("{:.1}{}", v, unit)
    }
}

fn slider_row(ui: &mut Ui, fl: &mut Flow, c: &mut Card, key: &str, v: &mut f32, min: f32, max: f32, step: f32, unit: &str) -> bool {
    let label = t(ui, key);
    let hk = format!("{}_hint", key);
    let hint = if ui.lang.t(&hk) == hk { String::new() } else { t(ui, &hk) };
    let r = rowf!(ui, fl, c, &label, &hint, 300.0, 24.0);
    let s = ui.s;
    let sr = R::new(r.x + 8.0 * s, r.y, r.w - 76.0 * s, r.h);
    let ch = ui.slider(ui::id(key), sr, v, min, max, step);
    let th = ui.th;
    let val = fmt_val(*v, unit);
    let vb = R::new(r.right() - 58.0 * s, r.y - 2.0 * s, 58.0 * s, r.h + 4.0 * s);
    let bg = ui.dim(th.control);
    ui.c.fill_rrect(vb, 8.0 * s, bg);
    ui.text_center(&val, vb, 12.5, W::Semibold, th.text);
    ch
}

fn color_row(ui: &mut Ui, fl: &mut Flow, c: &mut Card, key: &str, v: &mut Rgb) -> bool {
    let label = t(ui, key);
    let r = rowf!(ui, fl, c, &label, "", 150.0, 36.0);
    let pal = ui::palette();
    ui.color_button(ui::id(key), r, v, &pal)
}

/// Fila con botones segmentados; los textos son "<key>.<opción>"
fn seg_row(ui: &mut Ui, fl: &mut Flow, c: &mut Card, key: &str, opts: &[&str], v: &mut String, cw: f32) -> bool {
    let label = t(ui, key);
    let hk = format!("{}_hint", key);
    let hint = if ui.lang.t(&hk) == hk { String::new() } else { t(ui, &hk) };
    let r = rowf!(ui, fl, c, &label, &hint, cw, 34.0);
    let names: Vec<String> = opts.iter().map(|o| ui.lang.t(&format!("{}.{}", key, o)).to_string()).collect();
    let mut sel = opts.iter().position(|o| *o == v.as_str()).unwrap_or(0);
    if ui.segmented(ui::id(key), r, &names, &mut sel) {
        *v = opts[sel].to_string();
        return true;
    }
    false
}

// ------------------------------------------------------------------ páginas

fn page_general(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, ctx: &Ctx, acts: &mut Vec<Action>, copied_at: f64) -> bool {
    let mut ch = false;
    let s = ui.s;
    let mut c = card(ui, fl, "card.interface", Icon::Contrast);
    // idioma
    let mut opts: Vec<String> = vec![ctx.lang.tf("general.auto", &[LANGS.iter().find(|l| l.0 == crate::i18n::system_language()).map(|l| l.1).unwrap_or("English")])];
    opts.extend(LANGS.iter().map(|l| l.1.to_string()));
    let mut sel = if cfg.language == "auto" { 0 } else { LANGS.iter().position(|l| l.0 == cfg.language).map(|i| i + 1).unwrap_or(0) };
    let (l, h) = (t(ui, "general.language"), t(ui, "general.language_hint"));
    let r = rowf!(ui, fl, &mut c, &l, &h, 240.0, 36.0);
    if ui.dropdown(ui::id("general.language"), r, &opts, &mut sel) {
        cfg.language = if sel == 0 { "auto".into() } else { LANGS[sel - 1].0.to_string() };
        ch = true;
    }
    // tema: rejilla de tarjetas
    {
        let pad = 20.0 * s;
        let ix = fl.x + pad;
        let iw = fl.w - pad * 2.0;
        let th = ui.th;
        ui.c.fill_rect(R::new(ix, fl.y, iw, 1.0), if th.glass { Col::hexa(0xFFFFFF, 0.06) } else { th.border });
        let lt = t(ui, "general.theme");
        ui.text_in(&lt, ix, R::new(0.0, fl.y + 12.0 * s, 0.0, 20.0 * s), 13.5, W::Semibold, th.text);
        let lh = t(ui, "general.theme_hint");
        ui.text_in(&lh, ix, R::new(0.0, fl.y + 32.0 * s, 0.0, 18.0 * s), 12.0, W::Regular, th.text2);
        let cols = 4;
        let gap = 10.0 * s;
        let cw = (iw - gap * (cols as f32 - 1.0)) / cols as f32;
        let chh = 86.0 * s;
        let y0 = fl.y + 60.0 * s;
        for (i, tid) in theme::IDS.iter().enumerate() {
            let tt = theme::get(tid);
            let r = R::new(ix + (i % cols) as f32 * (cw + gap), y0 + (i / cols) as f32 * (chh + gap), cw, chh);
            let tid_h = idn(ui::id("theme"), i as u64);
            let (hov, _, clicked) = ui.press(tid_h, r);
            let hv = ui.anim(tid_h, if hov { 1.0 } else { 0.0 }, 18.0);
            let on = cfg.theme == *tid;
            let sv = ui.anim(idn(tid_h, 1), if on { 1.0 } else { 0.0 }, 16.0);
            let lift = -2.0 * s * hv;
            let rr = r.offset(0.0, lift);
            ui.c.shadow(rr.offset(0.0, 3.0 * s), 12.0 * s, (6.0 + 6.0 * hv) * s, Col::hexa(0x000000, 0.25 + 0.15 * hv));
            // miniatura
            if tt.glass {
                ui.c.fill_rrect(rr, 12.0 * s, tt.bg);
                let mut mini = Canvas::new(rr.w as u32, rr.h as u32);
                mini.radial_glow(rr.w * 0.15, rr.h * 0.1, rr.w * 0.6, tt.aurora[0]);
                mini.radial_glow(rr.w * 0.95, rr.h * 0.4, rr.w * 0.5, tt.aurora[1]);
                mini.radial_glow(rr.w * 0.5, rr.h * 1.1, rr.w * 0.6, tt.aurora[2]);
                let mut m2 = Canvas::new(rr.w as u32, rr.h as u32);
                m2.fill_rrect(R::new(0.0, 0.0, rr.w, rr.h), 12.0 * s, Col::hex(0xFFFFFF));
                for (p, m) in mini.pm.data_mut().chunks_exact_mut(4).zip(m2.pm.data().chunks_exact(4)) {
                    let a = m[3] as u32;
                    for v in p.iter_mut() {
                        *v = ((*v as u32 * a) / 255) as u8;
                    }
                }
                ui.c.draw_pixmap(&mini.pm, rr.x as i32, rr.y as i32, 1.0);
            } else {
                ui.c.fill_rrect(rr, 12.0 * s, tt.bg);
            }
            let side = R::new(rr.x + 6.0 * s, rr.y + 6.0 * s, rr.w * 0.26, rr.h - 32.0 * s);
            ui.c.fill_rrect(side, 6.0 * s, if tt.glass { Col::hexa(0x000000, 0.3) } else { tt.sidebar });
            ui.c.fill_rrect(R::new(side.x + 4.0 * s, side.y + 6.0 * s, side.w - 8.0 * s, 5.0 * s), 2.5 * s, tt.accent);
            for k in 0..3 {
                ui.c.fill_rrect(R::new(side.x + 4.0 * s, side.y + (16.0 + 9.0 * k as f32) * s, side.w - 10.0 * s, 4.0 * s), 2.0 * s, tt.text3.mul_a(0.7));
            }
            let pan = R::new(side.right() + 6.0 * s, rr.y + 6.0 * s, rr.right() - side.right() - 12.0 * s, rr.h - 32.0 * s);
            ui.c.fill_rrect(pan, 6.0 * s, tt.panel);
            ui.c.stroke_rrect(pan, 6.0 * s, 1.0, tt.border);
            ui.c.fill_rrect(R::new(pan.x + 6.0 * s, pan.y + 7.0 * s, pan.w * 0.5, 4.0 * s), 2.0 * s, tt.text.mul_a(0.8));
            ui.c.fill_rrect(R::new(pan.x + 6.0 * s, pan.y + 15.0 * s, pan.w * 0.7, 3.0 * s), 1.5 * s, tt.text2.mul_a(0.6));
            ui.c.fill_rrect(R::new(pan.right() - 22.0 * s, pan.bottom() - 13.0 * s, 16.0 * s, 8.0 * s), 4.0 * s, tt.accent);
            let name = ctx.lang.t(&format!("theme.{}", tid)).to_string();
            let fg = tt.text;
            let fs = &ctx.fonts.semibold;
            let cap = fs.cap_px(12.0 * s);
            let bar = R::new(rr.x, rr.bottom() - 24.0 * s, rr.w, 24.0 * s);
            ui.c.text_fit(fs, &name, bar.x + 10.0 * s, bar.y + (bar.h + cap) * 0.5 - 2.0 * s, 12.0 * s, bar.w - 30.0 * s, fg);
            if sv > 0.01 {
                ui.c.stroke_rrect(rr.inset(-3.0 * s), 14.0 * s, 2.0 * s, th.accent.mul_a(sv));
                ui.c.fill_circle(rr.right() - 14.0 * s, bar.cy() - 2.0 * s, 7.0 * s, tt.accent.mul_a(sv));
                icons::draw(ui.c, Icon::Check, rr.right() - 14.0 * s, bar.cy() - 2.0 * s, 10.0 * s, tt.accent_text.mul_a(sv));
            }
            if clicked && !on {
                cfg.theme = tid.to_string();
                ch = true;
            }
        }
        let rows = (theme::IDS.len() + cols - 1) / cols;
        fl.y = y0 + rows as f32 * (chh + gap) + 10.0 * s;
        c.first = false;
    }
    ch |= slider_row(ui, fl, &mut c, "general.scale", &mut cfg.ui_scale, 80.0, 150.0, 5.0, "%");
    ch |= toggle_row(ui, fl, &mut c, "general.animations", &mut cfg.ui_animations);
    ui.disabled = !ctx.win11;
    let key = if ctx.win11 { "general.backdrop" } else { "general.backdrop_na" };
    let label = t(ui, "general.backdrop");
    let hint = t(ui, &format!("{}_hint", key));
    let r = rowf!(ui, fl, &mut c, &label, &hint, 44.0, 24.0);
    ch |= ui.toggle(ui::id("general.backdrop"), r.x, r.cy(), &mut cfg.system_backdrop);
    ui.disabled = false;
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.startup", Icon::Power);
    ch |= toggle_row(ui, fl, &mut c, "general.autostart", &mut cfg.start_with_windows);
    ch |= toggle_row(ui, fl, &mut c, "general.closewithtf2", &mut cfg.close_with_tf2);
    ch |= toggle_row(ui, fl, &mut c, "general.notifications", &mut cfg.notifications);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.game", Icon::Crosshair);
    let detected = if ctx.status.names.is_empty() { ctx.lang.t("general.none").to_string() } else { ctx.status.names[0].clone() };
    let l = t(ui, "general.player");
    let h = ctx.lang.tf("general.player_hint", &[&detected]);
    let r = rowf!(ui, fl, &mut c, &l, &h, 280.0, 36.0);
    ch |= ui.text_field(ui::id("general.player"), r, &mut cfg.player_name, &detected);
    let found = if ctx.status.tf_dir.is_empty() { ctx.lang.t("general.none").to_string() } else { ctx.status.tf_dir.clone() };
    let l = t(ui, "general.tf2path");
    let h = ctx.lang.tf("general.tf2path_hint", &[&found]);
    let r = rowf!(ui, fl, &mut c, &l, &h, 280.0, 36.0);
    let fr = R::new(r.x, r.y, r.w - 44.0 * s, r.h);
    ch |= ui.text_field(ui::id("general.tf2path"), fr, &mut cfg.tf2_path, &found);
    let th = ui.th;
    if ui.icon_button(ui::id("general.browse"), R::new(r.right() - 36.0 * s, r.y, 36.0 * s, r.h), Icon::Folder, th.text2, th.control_hover) {
        acts.push(Action::BrowseTf2);
    }
    let l = t(ui, "general.launch");
    let h = t(ui, "general.launch_hint");
    let r = rowf!(ui, fl, &mut c, &l, &h, 280.0, 36.0);
    let code = R::new(r.x, r.y, r.w - 44.0 * s, r.h);
    ui.c.fill_rrect(code, 9.0 * s, th.control);
    ui.text_in("-condebug -conclearlog", code.x + 12.0 * s, code, 13.0, W::Semibold, th.accent);
    let copied = util::now() - copied_at < 1.6;
    if ui.icon_button(ui::id("general.copy"), R::new(r.right() - 36.0 * s, r.y, 36.0 * s, r.h), if copied { Icon::Check } else { Icon::Copy }, th.text2, th.control_hover) {
        set_clipboard_text(ui.hwnd, "-condebug -conclearlog");
        acts.push(Action::Open("copied".into()));
    }
    card_end(ui, fl, c);
    ch
}

fn page_counter(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, ctx: &Ctx) -> bool {
    let mut ch = false;
    let mut c = card(ui, fl, "card.lines", Icon::Text);
    ch |= toggle_row(ui, fl, &mut c, "lines.best", &mut cfg.show_max);
    ch |= toggle_row(ui, fl, &mut c, "lines.current", &mut cfg.show_current);
    ch |= toggle_row(ui, fl, &mut c, "lines.total", &mut cfg.show_total);
    ch |= toggle_row(ui, fl, &mut c, "lines.deaths", &mut cfg.show_deaths);
    ch |= toggle_row(ui, fl, &mut c, "lines.kd", &mut cfg.show_kd);
    ch |= toggle_row(ui, fl, &mut c, "lines.record", &mut cfg.show_record);
    ch |= toggle_row(ui, fl, &mut c, "lines.class_record", &mut cfg.show_class_record);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.labels", Icon::Text);
    let items: [(&str, &str, &mut String); 7] = [
        ("labels.best", "label.best", &mut cfg.label_max),
        ("labels.current", "label.current", &mut cfg.label_current),
        ("labels.total", "label.total", &mut cfg.label_total),
        ("labels.deaths", "label.deaths", &mut cfg.label_deaths),
        ("labels.kd", "label.kd", &mut cfg.label_kd),
        ("labels.record", "label.record", &mut cfg.label_record),
        ("labels.class_record", "label.class_record", &mut cfg.label_class_record),
    ];
    for (key, def, val) in items {
        let l = t(ui, key);
        let d = ctx.lang.t(def).to_uppercase();
        let h = ctx.lang.tf("labels.empty_hint", &[&d]);
        let r = rowf!(ui, fl, &mut c, &l, &h, 240.0, 36.0);
        ch |= ui.text_field(ui::id(key), r, val, &d);
    }
    ch |= toggle_row(ui, fl, &mut c, "labels.colon", &mut cfg.colon);
    ch |= toggle_row(ui, fl, &mut c, "labels.uppercase", &mut cfg.uppercase);
    ch |= toggle_row(ui, fl, &mut c, "labels.current_top", &mut cfg.current_on_top);
    card_end(ui, fl, c);
    ch
}

fn page_style(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, ctx: &Ctx, acts: &mut Vec<Action>) -> bool {
    let mut ch = false;
    let s = ui.s;
    let mut c = card(ui, fl, "card.font", Icon::Text);
    let opts: Vec<String> = FONTS.iter().map(|f| ctx.lang.t(&format!("font.{}", f)).to_string()).collect();
    let mut sel = FONTS.iter().position(|f| *f == cfg.font).unwrap_or(0);
    let l = t(ui, "style.font");
    let h = ctx.lang.tf("style.font_hint", &[&ctx.status.font_desc]);
    let r = rowf!(ui, fl, &mut c, &l, &h, 240.0, 36.0);
    if ui.dropdown(ui::id("style.font"), r, &opts, &mut sel) {
        cfg.font = FONTS[sel].to_string();
        ch = true;
        if cfg.font == "file" && cfg.font_file.is_empty() {
            acts.push(Action::BrowseFont);
        }
    }
    if cfg.font == "file" {
        let l = t(ui, "style.font_file");
        let h = t(ui, "style.font_file_hint");
        let r = rowf!(ui, fl, &mut c, &l, &h, 280.0, 36.0);
        let fr = R::new(r.x, r.y, r.w - 44.0 * s, r.h);
        ch |= ui.text_field(ui::id("style.font_file"), fr, &mut cfg.font_file, "C:\\...\\font.ttf");
        let th = ui.th;
        if ui.icon_button(ui::id("style.browse"), R::new(r.right() - 36.0 * s, r.y, 36.0 * s, r.h), Icon::Folder, th.text2, th.control_hover) {
            acts.push(Action::BrowseFont);
        }
    }
    ch |= slider_row(ui, fl, &mut c, "style.size", &mut cfg.size, 30.0, 300.0, 1.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.spacing", &mut cfg.letter_spacing, -20.0, 60.0, 1.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.label_size", &mut cfg.label_size, 40.0, 200.0, 5.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.slant", &mut cfg.slant, -20.0, 30.0, 1.0, "°");
    ch |= seg_row(ui, fl, &mut c, "style.align", &crate::config::ALIGNS, &mut cfg.align, 330.0);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.colors", Icon::Palette);
    ch |= color_row(ui, fl, &mut c, "style.text_color", &mut cfg.text_color);
    ch |= color_row(ui, fl, &mut c, "style.number_color", &mut cfg.number_color);
    ch |= toggle_row(ui, fl, &mut c, "style.gradient", &mut cfg.number_gradient);
    ui.disabled = !cfg.number_gradient;
    ch |= color_row(ui, fl, &mut c, "style.gradient_color", &mut cfg.number_color2);
    ui.disabled = false;
    ch |= color_row(ui, fl, &mut c, "style.outline_color", &mut cfg.outline_color);
    ch |= slider_row(ui, fl, &mut c, "style.outline", &mut cfg.outline, 0.0, 300.0, 5.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.opacity", &mut cfg.opacity, 10.0, 100.0, 1.0, "%");
    ch |= toggle_row(ui, fl, &mut c, "style.per_line", &mut cfg.per_line_colors);
    ui.disabled = !cfg.per_line_colors;
    ch |= color_row(ui, fl, &mut c, "style.best_color", &mut cfg.best_color);
    ch |= color_row(ui, fl, &mut c, "style.current_color", &mut cfg.current_color);
    ch |= color_row(ui, fl, &mut c, "style.extra_color", &mut cfg.extra_color);
    ui.disabled = false;
    ch |= toggle_row(ui, fl, &mut c, "style.heat", &mut cfg.heat);
    ui.disabled = !cfg.heat;
    ch |= color_row(ui, fl, &mut c, "style.heat_color", &mut cfg.heat_color);
    ch |= slider_row(ui, fl, &mut c, "style.heat_max", &mut cfg.heat_max, 2.0, 50.0, 1.0, "");
    ui.disabled = false;
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.glow", Icon::Sparkle);
    ch |= toggle_row(ui, fl, &mut c, "style.glow", &mut cfg.number_glow);
    ui.disabled = !cfg.number_glow;
    ch |= color_row(ui, fl, &mut c, "style.glow_color", &mut cfg.glow_color);
    ui.disabled = false;
    ch |= slider_row(ui, fl, &mut c, "style.glow_size", &mut cfg.glow_size, 25.0, 300.0, 5.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.glow_strength", &mut cfg.glow_strength, 10.0, 200.0, 5.0, "%");
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.panel", Icon::Monitor);
    ch |= toggle_row(ui, fl, &mut c, "style.panel", &mut cfg.panel);
    ui.disabled = !cfg.panel;
    ch |= color_row(ui, fl, &mut c, "style.panel_color", &mut cfg.panel_color);
    ch |= slider_row(ui, fl, &mut c, "style.panel_opacity", &mut cfg.panel_opacity, 0.0, 100.0, 1.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.panel_radius", &mut cfg.panel_radius, 0.0, 100.0, 1.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.panel_padding", &mut cfg.panel_padding, 0.0, 150.0, 1.0, "%");
    ui.disabled = false;
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.shadow", Icon::Contrast);
    ch |= toggle_row(ui, fl, &mut c, "style.shadow", &mut cfg.shadow);
    ui.disabled = !cfg.shadow;
    ch |= slider_row(ui, fl, &mut c, "style.shadow_opacity", &mut cfg.shadow_opacity, 0.0, 100.0, 1.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.shadow_distance", &mut cfg.shadow_distance, 0.0, 400.0, 5.0, "%");
    ch |= slider_row(ui, fl, &mut c, "style.shadow_blur", &mut cfg.shadow_blur, 0.0, 300.0, 5.0, "%");
    ui.disabled = false;
    card_end(ui, fl, c);
    ch
}

fn page_position(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, ctx: &Ctx) -> bool {
    let mut ch = false;
    let mut c = card(ui, fl, "card.place", Icon::Target);
    let l = t(ui, "pos.position");
    let pname = ctx.lang.t(&format!("pos.{}", cfg.position)).to_string();
    let h = format!("{}\n{}", t(ui, "pos.position_hint"), pname);
    let r = rowf!(ui, fl, &mut c, &l, &h, 168.0, 100.0);
    ch |= ui.position_grid(ui::id("pos.grid"), r, &mut cfg.position);
    ch |= slider_row(ui, fl, &mut c, "pos.margin_x", &mut cfg.margin_x, 0.0, 600.0, 1.0, " px");
    ch |= slider_row(ui, fl, &mut c, "pos.margin_y", &mut cfg.margin_y, 0.0, 600.0, 1.0, " px");
    ch |= slider_row(ui, fl, &mut c, "pos.line_spacing", &mut cfg.line_spacing, 80.0, 300.0, 1.0, "%");
    ch |= slider_row(ui, fl, &mut c, "pos.number_gap", &mut cfg.number_gap, 0.0, 200.0, 1.0, "%");
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.visibility", Icon::Eye);
    ch |= toggle_row(ui, fl, &mut c, "vis.in_match", &mut cfg.only_in_match);
    ch |= toggle_row(ui, fl, &mut c, "vis.focused", &mut cfg.only_when_focused);
    ch |= toggle_row(ui, fl, &mut c, "vis.idle", &mut cfg.idle_fade);
    ui.disabled = !cfg.idle_fade;
    ch |= slider_row(ui, fl, &mut c, "vis.idle_seconds", &mut cfg.idle_seconds, 2.0, 60.0, 1.0, " s");
    ch |= slider_row(ui, fl, &mut c, "vis.idle_opacity", &mut cfg.idle_opacity, 0.0, 100.0, 1.0, "%");
    ui.disabled = false;
    card_end(ui, fl, c);
    ch
}

fn page_animations(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, _ctx: &Ctx) -> bool {
    let mut ch = false;
    let mut c = card(ui, fl, "card.anim_general", Icon::Sparkle);
    ch |= slider_row(ui, fl, &mut c, "anim.speed", &mut cfg.anim_speed, 25.0, 300.0, 5.0, "%");
    ch |= toggle_row(ui, fl, &mut c, "anim.roll", &mut cfg.number_roll);
    ch |= slider_row(ui, fl, &mut c, "anim.pop_size", &mut cfg.pop_size, 100.0, 250.0, 5.0, "%");
    ui.disabled = !cfg.number_roll;
    ch |= seg_row(ui, fl, &mut c, "anim.roll_style", &crate::config::ROLL_STYLES, &mut cfg.roll_style, 300.0);
    ui.disabled = false;
    ch |= toggle_row(ui, fl, &mut c, "anim.fade_in", &mut cfg.fade_in);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.kill", Icon::Crosshair);
    ch |= toggle_row(ui, fl, &mut c, "anim.kill_pop", &mut cfg.kill_pop);
    ui.disabled = !cfg.kill_pop;
    ch |= seg_row(ui, fl, &mut c, "anim.kill_style", &crate::config::KILL_STYLES, &mut cfg.kill_style, 300.0);
    ui.disabled = false;
    ch |= toggle_row(ui, fl, &mut c, "anim.kill_flash", &mut cfg.kill_flash);
    ch |= toggle_row(ui, fl, &mut c, "anim.kill_sparks", &mut cfg.kill_sparks);
    ch |= color_row(ui, fl, &mut c, "anim.color", &mut cfg.kill_color);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.record", Icon::Trophy);
    ch |= toggle_row(ui, fl, &mut c, "anim.record_pop", &mut cfg.record_pop);
    ch |= toggle_row(ui, fl, &mut c, "anim.record_flash", &mut cfg.record_flash);
    ch |= toggle_row(ui, fl, &mut c, "anim.glow", &mut cfg.record_glow);
    ui.disabled = !cfg.record_glow;
    ch |= slider_row(ui, fl, &mut c, "anim.pulse_speed", &mut cfg.pulse_speed, 25.0, 300.0, 5.0, "%");
    ui.disabled = false;
    ch |= toggle_row(ui, fl, &mut c, "anim.sparks", &mut cfg.record_sparks);
    ch |= toggle_row(ui, fl, &mut c, "anim.rainbow", &mut cfg.rainbow_record);
    ch |= color_row(ui, fl, &mut c, "anim.color_record", &mut cfg.record_color);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.death", Icon::Skull);
    ch |= toggle_row(ui, fl, &mut c, "anim.death_flash", &mut cfg.death_flash);
    ch |= toggle_row(ui, fl, &mut c, "anim.shake", &mut cfg.death_shake);
    ui.disabled = !cfg.death_shake;
    ch |= slider_row(ui, fl, &mut c, "anim.shake_amount", &mut cfg.shake_amount, 25.0, 300.0, 5.0, "%");
    ui.disabled = false;
    ch |= color_row(ui, fl, &mut c, "anim.color_death", &mut cfg.death_color);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.team", Icon::Swap);
    ch |= toggle_row(ui, fl, &mut c, "anim.team_flash", &mut cfg.team_flash);
    ch |= color_row(ui, fl, &mut c, "anim.color_team", &mut cfg.team_color);
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.round_end_anim", Icon::Flag);
    ch |= toggle_row(ui, fl, &mut c, "anim.humil_tint", &mut cfg.humiliation_tint);
    ui.disabled = !cfg.humiliation_tint;
    ch |= color_row(ui, fl, &mut c, "anim.color_humil", &mut cfg.humiliation_color);
    ui.disabled = false;
    card_end(ui, fl, c);
    ch
}

fn page_tremble(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, ctx: &Ctx, demo_reset: &mut bool) -> bool {
    let mut ch = false;
    let mut c = card(ui, fl, "card.tremble", Icon::Pulse);
    ch |= toggle_row(ui, fl, &mut c, "tremble.enable", &mut cfg.tremble);
    ui.disabled = !cfg.tremble;
    ch |= slider_row(ui, fl, &mut c, "tremble.distance", &mut cfg.tremble_distance, 1.0, 10.0, 1.0, "");
    ch |= slider_row(ui, fl, &mut c, "tremble.min", &mut cfg.tremble_min_best, 1.0, 30.0, 1.0, "");
    ch |= slider_row(ui, fl, &mut c, "tremble.intensity", &mut cfg.tremble_intensity, 10.0, 300.0, 5.0, "%");
    ch |= slider_row(ui, fl, &mut c, "tremble.speed", &mut cfg.tremble_speed, 25.0, 300.0, 5.0, "%");
    let l = t(ui, "tremble.part");
    let h = t(ui, "tremble.part_hint");
    let r = rowf!(ui, fl, &mut c, &l, &h, 300.0, 34.0);
    let opts: Vec<String> = crate::config::TREMBLE_PARTS.iter().map(|p| ctx.lang.t(&format!("tremble.part.{}", p)).to_string()).collect();
    let mut sel = crate::config::TREMBLE_PARTS.iter().position(|p| *p == cfg.tremble_part).unwrap_or(0);
    if ui.segmented(ui::id("tremble.part"), r, &opts, &mut sel) {
        cfg.tremble_part = crate::config::TREMBLE_PARTS[sel].to_string();
        ch = true;
    }
    ch |= toggle_row(ui, fl, &mut c, "tremble.rotate", &mut cfg.tremble_rotate);
    ch |= toggle_row(ui, fl, &mut c, "tremble.tint", &mut cfg.tremble_tint);
    let td = !cfg.tremble_tint || !cfg.tremble;
    ui.disabled = td;
    ch |= color_row(ui, fl, &mut c, "tremble.color", &mut cfg.tremble_color);
    ui.disabled = false;
    card_end(ui, fl, c);
    if ch {
        *demo_reset = true;
    }
    ch
}

fn sound_row(ui: &mut Ui, fl: &mut Flow, c: &mut Card, ctx: &Ctx, key: &str, slot: u8, id: &mut String, vol: &mut f32, acts: &mut Vec<Action>, master: f32) -> bool {
    let mut ch = false;
    let s = ui.s;
    let l = t(ui, key);
    let h = t(ui, &format!("{}_hint", key));
    let r = rowf!(ui, fl, c, &l, &h, 330.0, 36.0);
    let mut opts: Vec<String> = CATALOG.iter().map(|o| sound_label(ctx.lang, o.id)).collect();
    let mut ids: Vec<String> = CATALOG.iter().map(|o| o.id.to_string()).collect();
    if id.starts_with("file:") {
        opts.push(sound_label(ctx.lang, id));
        ids.push(id.clone());
    }
    opts.push(ctx.lang.t("sound.custom").to_string());
    let mut sel = ids.iter().position(|x| x == id).unwrap_or(0);
    let dr = R::new(r.x, r.y, r.w - 84.0 * s, r.h);
    if ui.dropdown(ui::id(key), dr, &opts, &mut sel) {
        if sel == opts.len() - 1 {
            acts.push(Action::BrowseSound(slot));
        } else {
            *id = ids[sel].clone();
            ch = true;
            acts.push(Action::PlaySound(id.clone(), master * *vol / 100.0));
        }
    }
    let th = ui.th;
    if ui.icon_button(idn(ui::id(key), 5), R::new(r.right() - 78.0 * s, r.y, 36.0 * s, r.h), Icon::Play, th.accent, th.control_hover) {
        acts.push(Action::PlaySound(id.clone(), master * *vol / 100.0));
    }
    if ui.icon_button(idn(ui::id(key), 6), R::new(r.right() - 38.0 * s, r.y, 36.0 * s, r.h), Icon::Folder, th.text2, th.control_hover) {
        acts.push(Action::BrowseSound(slot));
    }
    let vk = format!("{}_volume", key);
    let saved = ui.disabled;
    ui.disabled = saved || id.is_empty();
    ch |= slider_row(ui, fl, c, &vk, vol, 0.0, 100.0, 1.0, "%");
    ui.disabled = saved;
    ch
}

fn page_sounds(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, ctx: &Ctx, acts: &mut Vec<Action>) -> bool {
    let mut ch = false;
    let mut c = card(ui, fl, "card.volume", Icon::Speaker);
    ch |= toggle_row(ui, fl, &mut c, "sound.enable", &mut cfg.sounds);
    ui.disabled = !cfg.sounds;
    ch |= slider_row(ui, fl, &mut c, "sound.volume", &mut cfg.master_volume, 0.0, 100.0, 1.0, "%");
    card_end(ui, fl, c);
    let master = cfg.master_volume / 100.0;

    let mut c = card(ui, fl, "card.events", Icon::Sparkle);
    ch |= sound_row(ui, fl, &mut c, ctx, "sound.kill", 0, &mut cfg.sound_kill, &mut cfg.vol_kill, acts, master);
    ch |= sound_row(ui, fl, &mut c, ctx, "sound.record", 1, &mut cfg.sound_record, &mut cfg.vol_record, acts, master);
    ch |= sound_row(ui, fl, &mut c, ctx, "sound.milestone", 2, &mut cfg.sound_milestone, &mut cfg.vol_milestone, acts, master);
    let saved = ui.disabled;
    ui.disabled = saved || cfg.sound_milestone.is_empty();
    ch |= slider_row(ui, fl, &mut c, "sound.every", &mut cfg.milestone_every, 2.0, 30.0, 1.0, "");
    ui.disabled = saved;
    ch |= sound_row(ui, fl, &mut c, ctx, "sound.death", 3, &mut cfg.sound_death, &mut cfg.vol_death, acts, master);
    ui.disabled = saved || cfg.sound_death.is_empty();
    ch |= slider_row(ui, fl, &mut c, "sound.death_min", &mut cfg.death_sound_min, 0.0, 20.0, 1.0, "");
    ui.disabled = saved;
    ch |= sound_row(ui, fl, &mut c, ctx, "sound.team", 4, &mut cfg.sound_team, &mut cfg.vol_team, acts, master);
    ui.disabled = false;
    card_end(ui, fl, c);

    let s = ui.s;
    let th = ui.th;
    let note = t(ui, "sound.note");
    let h = ui.paragraph_height(&note, fl.w - 40.0 * s, 12.0, W::Regular, 17.0);
    let nr = R::new(fl.x, fl.y, fl.w, h + 24.0 * s);
    ui.c.fill_rrect(nr, 12.0 * s, th.accent.mul_a(0.08));
    ui.icon(Icon::Info, nr.x + 20.0 * s, nr.y + 20.0 * s, 15.0, th.accent);
    ui.paragraph(&note, nr.x + 36.0 * s, nr.y + 12.0 * s, fl.w - 52.0 * s, 12.0, W::Regular, th.text2, 17.0);
    fl.y += nr.h + 16.0 * s;
    ch
}

fn page_behavior(ui: &mut Ui, fl: &mut Flow, cfg: &mut Config, _ctx: &Ctx, acts: &mut Vec<Action>) -> bool {
    let mut ch = false;
    let s = ui.s;
    let mut c = card(ui, fl, "card.rules", Icon::Flag);
    ch |= toggle_row(ui, fl, &mut c, "beh.team_reset", &mut cfg.reset_on_team_change);
    ch |= toggle_row(ui, fl, &mut c, "beh.every_kill", &mut cfg.record_every_kill);
    ch |= slider_row(ui, fl, &mut c, "beh.min_prev", &mut cfg.record_min_prev, 0.0, 20.0, 1.0, "");
    ch |= toggle_row(ui, fl, &mut c, "beh.suicides", &mut cfg.count_suicides);
    let l = t(ui, "beh.buildings");
    let h = t(ui, "beh.buildings_hint");
    let r = rowf!(ui, fl, &mut c, &l, &h, 300.0, 36.0);
    ch |= ui.text_field(ui::id("beh.buildings"), r, &mut cfg.building_words, "sentry,dispenser,...");
    let l = t(ui, "beh.reset_now");
    let h = t(ui, "beh.reset_now_hint");
    let bl = t(ui, "beh.reset_button");
    let bw = ui.measure(&bl, 13.0, W::Semibold) / s + 50.0;
    let r = rowf!(ui, fl, &mut c, &l, &h, bw, 36.0);
    if ui.button(ui::id("beh.reset_now"), r, &bl, Btn::Secondary, Some(Icon::Reset)) {
        acts.push(Action::ResetMatch);
    }
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.round_end", Icon::Flag);
    ch |= toggle_row(ui, fl, &mut c, "beh.humil_ignore", &mut cfg.ignore_humiliation);
    ui.disabled = !cfg.ignore_humiliation;
    ch |= toggle_row(ui, fl, &mut c, "beh.humil_protect", &mut cfg.protect_humiliation_death);
    ch |= slider_row(ui, fl, &mut c, "beh.humil_seconds", &mut cfg.humiliation_seconds, 5.0, 30.0, 1.0, " s");
    ch |= slider_row(ui, fl, &mut c, "beh.humil_crits", &mut cfg.humiliation_crits, 2.0, 6.0, 1.0, "");
    ui.disabled = false;
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.warmup", Icon::Flag);
    ch |= toggle_row(ui, fl, &mut c, "beh.warmup_ignore", &mut cfg.ignore_warmup);
    ui.disabled = !cfg.ignore_warmup;
    ch |= slider_row(ui, fl, &mut c, "beh.warmup_seconds", &mut cfg.warmup_seconds, 0.0, 120.0, 5.0, " s");
    ch |= slider_row(ui, fl, &mut c, "beh.setup_seconds", &mut cfg.setup_seconds, 0.0, 120.0, 5.0, " s");
    ui.disabled = false;
    card_end(ui, fl, c);

    let mut c = card(ui, fl, "card.hotkeys", Icon::Keyboard);
    ch |= toggle_row(ui, fl, &mut c, "beh.hotkeys", &mut cfg.hotkeys);
    ui.disabled = !cfg.hotkeys;
    let l = t(ui, "beh.hk_toggle");
    let r = rowf!(ui, fl, &mut c, &l, "", 220.0, 36.0);
    ch |= ui.hotkey_field(ui::id("beh.hk_toggle"), r, &mut cfg.hotkey_toggle);
    let l = t(ui, "beh.hk_reset");
    let r = rowf!(ui, fl, &mut c, &l, "", 220.0, 36.0);
    ch |= ui.hotkey_field(ui::id("beh.hk_reset"), r, &mut cfg.hotkey_reset);
    ui.disabled = false;
    card_end(ui, fl, c);
    ch
}

fn stat_tile(ui: &mut Ui, r: R, value: &str, label: &str, accent: bool) {
    let s = ui.s;
    let th = ui.th;
    ui.c.fill_rrect(r, 12.0 * s, th.control.mul_a(0.8));
    let fs = ctx_display(ui);
    let vcol = if accent { th.accent } else { th.text };
    if let Some(fs) = fs {
        let cap = 22.0 * s;
        if let Some(p) = fs.text_path(value, cap, crate::font::SizeMode::Cap, 0.0) {
            ui.c.fill_path(&p, vcol, tiny_skia::Transform::from_translate(r.x + 14.0 * s, r.y + 16.0 * s + cap));
        }
    } else {
        ui.text(value, r.x + 14.0 * s, r.y + 40.0 * s, 24.0, W::Bold, vcol);
    }
    ui.text_fit(label, r.x + 14.0 * s, R::new(0.0, r.y + r.h - 30.0 * s, 0.0, 20.0 * s), 12.0, W::Regular, r.w - 24.0 * s, th.text2);
}

fn ctx_display<'b>(ui: &Ui<'b>) -> Option<&'b FontSet> {
    ui.f.display.as_ref()
}

fn page_about(ui: &mut Ui, fl: &mut Flow, _cfg: &mut Config, ctx: &Ctx, acts: &mut Vec<Action>) -> bool {
    let s = ui.s;
    let th = ui.th;
    let lang = ctx.lang;
    // estadísticas
    let c = card(ui, fl, "card.stats", Icon::Trophy);
    let st = ctx.stats;
    let gap = 10.0 * s;
    let tw = (fl.w - 40.0 * s - gap * 3.0) / 4.0;
    let th_ = 78.0 * s;
    let x0 = fl.x + 20.0 * s;
    let kd = if st.deaths > 0 { st.kills as f64 / st.deaths as f64 } else { st.kills as f64 };
    let tiles = [
        (st.best_ever.to_string(), lang.t("about.best_ever").to_string(), true),
        (st.matches.to_string(), lang.t("about.matches").to_string(), false),
        (st.kills.to_string(), lang.t("about.kills").to_string(), false),
        (format!("{:.2}", kd), lang.t("about.kd").to_string(), false),
    ];
    for (i, (v, l, a)) in tiles.iter().enumerate() {
        stat_tile(ui, R::new(x0 + i as f32 * (tw + gap), fl.y, tw, th_), v, l, *a);
    }
    fl.y += th_ + 10.0 * s;
    if st.best_ever > 0 {
        let when = if st.best_ever_map.is_empty() { st.best_ever_date.clone() } else { format!("{} · {}", st.best_ever_date, st.best_ever_map) };
        let txt = lang.tf("about.best_when", &[&when]);
        ui.text_in(&txt, x0, R::new(0.0, fl.y, 0.0, 20.0 * s), 12.0, W::Regular, th.text2);
        fl.y += 24.0 * s;
    }
    let bl = lang.t("about.reset_stats").to_string();
    let bw = ui.measure(&bl, 13.0, W::Semibold) + 50.0 * s;
    if ui.button(ui::id("about.reset_stats"), R::new(x0, fl.y, bw, 34.0 * s), &bl, Btn::Danger, Some(Icon::Trash)) {
        acts.push(Action::ResetStats);
    }
    fl.y += 44.0 * s;
    let mut c = c;
    c.first = false;
    card_end(ui, fl, c);

    // récords por clase
    let mut c = card(ui, fl, "card.class_records", Icon::User);
    let cols = 3;
    let gap = 10.0 * s;
    let tw = (fl.w - 40.0 * s - gap * (cols as f32 - 1.0)) / cols as f32;
    let th2 = 78.0 * s;
    let top_best = st.classes.iter().map(|r| r.best).max().unwrap_or(0);
    for (i, r) in st.classes.iter().enumerate() {
        let tr = R::new(x0 + (i % cols) as f32 * (tw + gap), fl.y + (i / cols) as f32 * (th2 + gap), tw, th2);
        let name = lang.t(&format!("class.{}", crate::classes::IDS[i])).to_string();
        let v = if r.best == 0 { "—".to_string() } else { r.best.to_string() };
        let label = if r.best == 0 || r.map.is_empty() { name } else { format!("{} · {}", name, r.map) };
        stat_tile(ui, tr, &v, &label, r.best > 0 && r.best == top_best);
    }
    fl.y += 3.0 * (th2 + gap) + 2.0 * s;
    if top_best == 0 {
        let e = lang.t("about.class_empty").to_string();
        ui.text_in(&e, x0, R::new(0.0, fl.y, 0.0, 20.0 * s), 12.0, W::Regular, th.text2);
        fl.y += 26.0 * s;
    }
    c.first = false;
    card_end(ui, fl, c);

    // estado
    let mut c = card(ui, fl, "card.status", Icon::Info);
    let stt = ctx.status;
    let log_txt = if stt.log_exists {
        let age = stt.log_age.map(fmt_age).unwrap_or_default();
        lang.tf("status.log_ok", &[&format!("{:.1} MB", stt.log_size as f64 / 1048576.0), &age])
    } else {
        lang.t("status.log_missing").to_string()
    };
    let match_txt = if stt.in_match {
        lang.tf("status.in_match", &[&if stt.map.is_empty() { "—".to_string() } else { stt.map.clone() }])
    } else {
        lang.t("status.out").to_string()
    };
    let (ws, _) = process_memory();
    let rows: Vec<(String, String, bool)> = vec![
        (lang.t("status.tf2").into(), if stt.tf2_running { lang.t("status.running").into() } else { lang.t("status.not_running").into() }, stt.tf2_running),
        (lang.t("status.folder").into(), if stt.tf_dir.is_empty() { lang.t("status.not_found").into() } else { stt.tf_dir.clone() }, !stt.tf_dir.is_empty()),
        ("console.log".into(), log_txt, stt.log_exists),
        (lang.t("status.player").into(), if stt.names.is_empty() { lang.t("general.none").into() } else { format!("{}  ({})", stt.names.join(" / "), stt.names_source) }, !stt.names.is_empty()),
        (lang.t("status.match").into(), match_txt, true),
        (lang.t("status.font").into(), stt.font_desc.clone(), true),
        (lang.t("status.sounds").into(), if stt.sound_error.is_empty() { lang.tf("status.sounds_ok", &[&stt.sounds_loaded.to_string()]) } else { stt.sound_error.clone() }, stt.sound_error.is_empty()),
        (lang.t("status.memory").into(), format!("{:.1} MB", ws as f64 / 1048576.0), true),
    ];
    for (k, v, ok) in rows {
        let rr = rowf!(ui, fl, &mut c, &k, "", 520.0, 20.0);
        let col = if ok { th.text } else { th.danger };
        ui.c.fill_circle(rr.x + 4.0 * s, rr.cy(), 3.5 * s, if ok { th.ok } else { th.danger });
        ui.text_fit(&v, rr.x + 16.0 * s, rr, 12.5, W::Regular, rr.w - 16.0 * s, col);
    }
    card_end(ui, fl, c);

    // últimos eventos
    let mut c = card(ui, fl, "card.recent", Icon::Pulse);
    if stt.recent.is_empty() {
        let e = lang.t("recent.empty").to_string();
        ui.text_in(&e, fl.x + 20.0 * s, R::new(0.0, fl.y, 0.0, 22.0 * s), 12.5, W::Regular, th.text2);
        fl.y += 30.0 * s;
    } else {
        for line in stt.recent.iter().rev() {
            ui.text_fit(line, fl.x + 20.0 * s, R::new(0.0, fl.y, 0.0, 24.0 * s), 12.5, W::Regular, fl.w - 40.0 * s, th.text2);
            fl.y += 24.0 * s;
        }
        fl.y += 6.0 * s;
    }
    c.first = false;
    card_end(ui, fl, c);

    // acerca de
    let mut c = card(ui, fl, "card.about", Icon::Heart);
    let about = lang.tn("about.text");
    let h = ui.paragraph(&about, fl.x + 20.0 * s, fl.y, fl.w - 40.0 * s, 12.5, W::Regular, th.text2, 18.0);
    fl.y += h + 12.0 * s;
    let mut x = fl.x + 20.0 * s;
    let buttons: [(&str, Icon, &str); 4] = [
        ("about.github", Icon::External, "https://github.com/ElTal74/rachas-tf2"),
        ("about.open_folder", Icon::Folder, "folder"),
        ("about.open_config", Icon::File, "config"),
        ("about.open_log", Icon::File, "log"),
    ];
    for (i, (k, ic, target)) in buttons.iter().enumerate() {
        let l = lang.t(k).to_string();
        let bw = ui.measure(&l, 13.0, W::Semibold) + 50.0 * s;
        if ui.button(ui::id(k), R::new(x, fl.y, bw, 34.0 * s), &l, if i == 0 { Btn::Primary } else { Btn::Secondary }, Some(*ic)) {
            acts.push(Action::Open(target.to_string()));
        }
        x += bw + 8.0 * s;
    }
    fl.y += 46.0 * s;
    c.first = false;
    card_end(ui, fl, c);
    false
}

pub fn fmt_age(secs: f64) -> String {
    if secs < 60.0 {
        format!("{} s", secs.max(0.0) as i64)
    } else if secs < 3600.0 {
        format!("{} min", (secs / 60.0) as i64)
    } else {
        format!("{} h", (secs / 3600.0) as i64)
    }
}

/// Posición de la ventana de ajustes ya escalada
pub fn window_size(scale: f32) -> (i32, i32) {
    ((BASE_W * scale) as i32, (BASE_H * scale) as i32)
}

pub fn position_names() -> [&'static str; 9] {
    POSITIONS
}

/// Escena de fondo de la vista previa: un atardecer en el desierto con mesetas, estilo cartoon.
pub fn draw_scene(w: u32, h: u32) -> Pixmap {
    use tiny_skia::{PathBuilder, Transform};
    let mut c = Canvas::new(w, h);
    let fw = w as f32;
    let fh = h as f32;
    let horizon = fh * 0.64;
    c.fill_rrect_vgrad(R::new(0.0, 0.0, fw, horizon + 2.0), 0.0, Col::hex(0x1E2A44), Col::hex(0xE39A5A));
    c.radial_glow(fw * 0.7, horizon, fw * 0.42, Col::hexa(0xFFC67A, 0.75));
    c.fill_circle(fw * 0.7, horizon - fh * 0.04, fh * 0.11, Col::hexa(0xFFE2A8, 0.9));
    // mesetas lejanas y cercanas
    let mesa = |c: &mut Canvas, pts: &[(f32, f32)], col: Col| {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0 * fw, pts[0].1 * fh);
        for p in &pts[1..] {
            pb.line_to(p.0 * fw, p.1 * fh);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            c.fill_path(&path, col, Transform::identity());
        }
    };
    let far = Col::hex(0xA0624A).alpha(0.85);
    mesa(&mut c, &[(-0.02, 0.645), (0.04, 0.47), (0.2, 0.46), (0.25, 0.645)], far);
    mesa(&mut c, &[(0.36, 0.645), (0.41, 0.52), (0.5, 0.515), (0.55, 0.645)], far);
    mesa(&mut c, &[(0.8, 0.645), (0.85, 0.42), (1.02, 0.41), (1.02, 0.645)], far);
    let near = Col::hex(0x6B3A2A);
    mesa(&mut c, &[(-0.02, 0.66), (0.0, 0.56), (0.12, 0.55), (0.17, 0.66)], near);
    mesa(&mut c, &[(0.58, 0.66), (0.62, 0.585), (0.73, 0.58), (0.77, 0.66)], near);
    // suelo
    c.fill_rrect_vgrad(R::new(0.0, horizon, fw, fh - horizon), 0.0, Col::hex(0x8A5A3A), Col::hex(0x2A1A12));
    c.fill_rect(R::new(0.0, horizon, fw, (fh * 0.006).max(1.0)), Col::hexa(0xFFD9A0, 0.45));
    // valla de madera
    let post_w = (fw * 0.006).max(2.0);
    let mut x = fw * 0.2;
    while x < fw * 0.56 {
        c.fill_rect(R::new(x, fh * 0.7, post_w, fh * 0.09), Col::hex(0x3B2418));
        x += fw * 0.045;
    }
    c.fill_rect(R::new(fw * 0.2, fh * 0.72, fw * 0.36 + post_w, (fh * 0.012).max(2.0)), Col::hex(0x4A2E1E));
    c.fill_rect(R::new(fw * 0.2, fh * 0.755, fw * 0.36 + post_w, (fh * 0.012).max(2.0)), Col::hex(0x4A2E1E));
    // viñeta suave arriba y abajo
    c.fill_rrect_vgrad(R::new(0.0, 0.0, fw, fh * 0.3), 0.0, Col::hexa(0x000000, 0.35), Col::hexa(0x000000, 0.0));
    c.fill_rrect_vgrad(R::new(0.0, fh * 0.7, fw, fh * 0.3), 0.0, Col::hexa(0x000000, 0.0), Col::hexa(0x000000, 0.45));
    c.pm
}

struct Pv<'b> {
scene: &'b mut Option<Pixmap>,
demo: &'b mut Tracker,
demo_anim: &'b mut Animator,
cfg: &'b Config,
zoom: &'b mut usize,
desktop_preview: &'b mut bool,
}

fn preview_card(p: Pv, ui: &mut Ui, ctx: &Ctx, r: R, acts: &mut Vec<Action>) -> bool {
    let s = ui.s;
    let th = ui.th;
    let changed = false;
    let rad = 16.0 * s;
    let (sw, sh) = (r.w.max(1.0) as u32, r.h.max(1.0) as u32);
    if p.scene.as_ref().map(|sc| sc.width() != sw || sc.height() != sh).unwrap_or(true) {
        *p.scene = Some(draw_scene(sw, sh));
    }
    ui.c.shadow(r.offset(0.0, 6.0 * s), rad, 18.0 * s, Col::hexa(0x000000, 0.35));
    // escena recortada con esquinas redondeadas
    if let Some(scene) = p.scene.as_ref() {
        let mut tmp = Canvas::new(r.w as u32, r.h as u32);
        tmp.draw_pixmap(scene, 0, 0, 1.0);
        // contador de demostración
        let zoom = if *p.zoom == 1 { 2.0 } else { 1.0 };
        let k = r.h / 1080.0 * zoom * 1.55;
        let mut lay = overlay::Layout::from(&p.cfg, k);
        let mut class = ctx.stats.class_bests();
        class[4] = class[4].max(8);
        let rec = overlay::Records { ever: ctx.stats.best_ever.max(9), class };
        let fr = p.demo_anim.build(&p.cfg, &p.demo, ctx.labels, &rec, util::now(), lay.cap);
        lay.global_offset = fr.global_offset;
        if fr.animating {
            ui.animating = true;
        }
        if let Some((pm, ox, oy)) = overlay::render(ctx.overlay_font, &fr.lines, &lay, r.w, r.h) {
            let a = (p.cfg.opacity / 100.0) * fr.alpha;
            tmp.draw_pixmap(&pm, ox, oy, a);
        }
        // máscara redondeada
        let mut mask = Canvas::new(r.w as u32, r.h as u32);
        mask.fill_rrect(R::new(0.0, 0.0, r.w, r.h), rad, Col::hex(0xFFFFFF));
        let md = mask.pm.data();
        let td = tmp.pm.data_mut();
        for (t, m) in td.chunks_exact_mut(4).zip(md.chunks_exact(4)) {
            let a = m[3] as u32;
            if a < 255 {
                for v in t.iter_mut() {
                    *v = ((*v as u32 * a) / 255) as u8;
                }
            }
        }
        ui.c.draw_pixmap(&tmp.pm, r.x as i32, r.y as i32, 1.0);
    }
    ui.c.stroke_rrect_grad(r, rad, 1.0, Col::hexa(0xFFFFFF, 0.18), Col::hexa(0xFFFFFF, 0.05));

    // botones de la demo (abajo a la derecha, cristal)
    let bh = 30.0 * s;
    let by = r.bottom() - bh - 12.0 * s;
    let labels = [ctx.lang.t("preview.kill"), ctx.lang.t("preview.death"), ctx.lang.t("preview.team"), ""];
    let icons_ = [Icon::Crosshair, Icon::Skull, Icon::Swap, Icon::Reset];
    let mut x = r.right() - 12.0 * s;
    let mut rects = Vec::new();
    for i in (0..4).rev() {
        let w = if labels[i].is_empty() { bh } else { ui.measure(labels[i], 12.5, W::Semibold) + 42.0 * s };
        x -= w;
        rects.push((i, R::new(x, by, w, bh)));
        x -= 6.0 * s;
    }
    for (i, br) in rects {
        let bid = idn(ui::id("demo"), i as u64);
        let (h, held, clicked) = ui.press(bid, br);
        let hv = ui.anim(bid, if h { 1.0 } else { 0.0 }, 20.0);
        let pr = ui.anim(idn(bid, 1), if held { 1.0 } else { 0.0 }, 30.0);
        let rr = br.inset(pr * 1.5 * s);
        ui.c.fill_rrect(rr, bh * 0.5, Col::hexa(0x0B0B0F, 0.55 + 0.2 * hv));
        ui.c.stroke_rrect_grad(rr, bh * 0.5, 1.0, Col::hexa(0xFFFFFF, 0.25 + 0.15 * hv), Col::hexa(0xFFFFFF, 0.06));
        let fg = Col::hex(0xFFFFFF);
        if labels[i].is_empty() {
            ui.icon(icons_[i], rr.cx(), rr.cy(), 15.0, fg);
        } else {
            ui.icon(icons_[i], rr.x + 16.0 * s, rr.cy(), 15.0, fg);
            let l = labels[i].to_string();
            ui.text_in(&l, rr.x + 30.0 * s, rr, 12.5, W::Semibold, fg);
        }
        if clicked {
            let now = util::now();
            p.demo.reset_on_team_change = p.cfg.reset_on_team_change;
            p.demo.record_every_kill = p.cfg.record_every_kill;
            p.demo.record_min_prev = p.cfg.record_min_prev as u32;
            match i {
                0 => p.demo.manual_kill(),
                1 => p.demo.manual_death(),
                2 => p.demo.manual_team_change(),
                _ => {
                    p.demo.set_demo(7, 5, 12, 3);
                    *p.demo_anim = Animator::default();
                }
            }
            let evs: Vec<StreakEvent> = p.demo.events.drain(..).collect();
            for e in evs {
                p.demo_anim.on_event(&e, now);
                acts.push(Action::PlayEvent(e));
            }
            ui.animating = true;
        }
    }
    // zoom y vista en el escritorio (arriba a la izquierda)
    let seg = R::new(r.x + 12.0 * s, r.y + 12.0 * s, 150.0 * s, 30.0 * s);
    ui.c.fill_rrect(seg, 10.0 * s, Col::hexa(0x0B0B0F, 0.5));
    let mut z = *p.zoom;
    let opts = vec![ctx.lang.t("preview.full").to_string(), ctx.lang.t("preview.zoom").to_string()];
    let saved_th = ui.th;
    let glass_th = theme::get("glass");
    let gt: &Theme = &glass_th;
    // los controles sobre la escena usan siempre colores claros
    let ui_th: &Theme = unsafe { std::mem::transmute::<&Theme, &Theme>(gt) };
    ui.th = ui_th;
    if ui.segmented(ui::id("zoom"), seg, &opts, &mut z) {
        *p.zoom = z;
    }
    let dr = R::new(seg.right() + 8.0 * s, seg.y, 0.0, 30.0 * s);
    let dl = ctx.lang.t("preview.desktop").to_string();
    let dw = ui.measure(&dl, 12.0, W::Semibold) + 64.0 * s;
    let dr = R::new(dr.x, dr.y, dw, dr.h);
    ui.c.fill_rrect(dr, 10.0 * s, Col::hexa(0x0B0B0F, 0.5));
    let mut dp = *p.desktop_preview;
    if ui.toggle(ui::id("desk"), dr.x + 8.0 * s, dr.cy(), &mut dp) {
        *p.desktop_preview = dp;
    }
    ui.text_in(&dl, dr.x + 58.0 * s, dr, 12.0, W::Semibold, Col::hex(0xFFFFFF));
    ui.th = saved_th;
    let _ = th;
    changed
}
