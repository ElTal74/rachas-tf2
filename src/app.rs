// La aplicación: ventanas, bucle principal, lectura del log, sonidos, bandeja y ajustes.
use crate::config::{Config, Stats};
use crate::font::{self, FontSet, UiFonts};
use crate::i18n::Lang;
use crate::locate::{self, Tf2Watch};
use crate::overlay::{self, Animator, Labels, OverlayWindow};
use crate::settings::{self, Action, Settings, Status};
use crate::sound::SoundBank;
use crate::sys::*;
use crate::theme;
use crate::tracker::{EventKind, LogTailer, RecentKind, StreakEvent, Tracker};
use crate::tray::{self, MenuAction, MenuCtx, Tray, TrayMenu};
use crate::util;
use std::cell::RefCell;
use std::path::PathBuf;

const HOST_CLASS: &str = "RachasTF2.Host";
const OVERLAY_CLASS: &str = "RachasTF2.Overlay";
const SETTINGS_CLASS: &str = "RachasTF2.Settings";
const MENU_CLASS: &str = "RachasTF2.Menu";
pub const WM_OPEN_SETTINGS: u32 = WM_APP + 2;
const WM_ENTERSIZEMOVE: u32 = 0x0231;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const WM_SETICON: u32 = 0x0080;
const WM_ENDSESSION: u32 = 0x0016;
const TIMER_MODAL: usize = 7;
const HK_TOGGLE: i32 = 1;
const HK_RESET: i32 = 2;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "RachasTF2";

const KIND_HOST: isize = 1;
const KIND_OVERLAY: isize = 2;
const KIND_SETTINGS: isize = 3;
const KIND_MENU: isize = 4;

thread_local! {
    static APP: RefCell<Option<Box<App>>> = const { RefCell::new(None) };
    static QUEUE: RefCell<Vec<(HWND, u32, WPARAM, LPARAM)>> = const { RefCell::new(Vec::new()) };
    static TASKBAR_CREATED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

// ------------------------------------------------------------------ atajos de teclado

pub fn key_name(vk: u32) -> Option<String> {
    let s = match vk {
        0x30..=0x39 | 0x41..=0x5A => return Some((vk as u8 as char).to_string()),
        0x70..=0x87 => return Some(format!("F{}", vk - 0x6F)),
        0x60..=0x69 => return Some(format!("Num{}", vk - 0x60)),
        0x6A => "Num*",
        0x6B => "Num+",
        0x6D => "Num-",
        0x6E => "Num.",
        0x6F => "Num/",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2D => "Insert",
        0x2E => "Delete",
        0x13 => "Pause",
        0x91 => "ScrollLock",
        0x08 => "Backspace",
        0x0D => "Enter",
        0x09 => "Tab",
        _ => return None,
    };
    Some(s.to_string())
}

pub fn hotkey_name(vk: u32, ctrl: bool, shift: bool, alt: bool) -> String {
    let k = match key_name(vk) {
        Some(k) => k,
        None => return String::new(),
    };
    let mut s = String::new();
    if ctrl {
        s.push_str("Ctrl+");
    }
    if alt {
        s.push_str("Alt+");
    }
    if shift {
        s.push_str("Shift+");
    }
    s.push_str(&k);
    s
}

pub fn parse_hotkey(s: &str) -> Option<(u32, u32)> {
    let mut mods = 0;
    let mut vk = 0;
    for part in s.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "shift" => mods |= MOD_SHIFT,
            "alt" => mods |= MOD_ALT,
            "win" => mods |= MOD_WIN,
            p => {
                vk = (1..256u32).find(|&v| key_name(v).map(|n| n.eq_ignore_ascii_case(p)).unwrap_or(false))?;
            }
        }
    }
    if vk == 0 {
        None
    } else {
        Some((mods, vk))
    }
}

// ------------------------------------------------------------------ sonidos de los eventos

pub fn event_sound(cfg: &Config, e: &StreakEvent) -> Option<(String, f32)> {
    if !cfg.sounds {
        return None;
    }
    let m = cfg.master_volume / 100.0;
    let pick = |id: &String, vol: f32| if id.is_empty() { None } else { Some((id.clone(), m * vol / 100.0)) };
    match e.kind {
        EventKind::Kill | EventKind::RecordBroken => {
            if e.kind == EventKind::RecordBroken && !cfg.sound_record.is_empty() {
                return pick(&cfg.sound_record, cfg.vol_record);
            }
            let every = cfg.milestone_every.round() as u32;
            if !cfg.sound_milestone.is_empty() && every >= 2 && e.streak > 0 && e.streak % every == 0 {
                return pick(&cfg.sound_milestone, cfg.vol_milestone);
            }
            pick(&cfg.sound_kill, cfg.vol_kill)
        }
        EventKind::Death => {
            if e.lost >= cfg.death_sound_min.round() as u32 {
                pick(&cfg.sound_death, cfg.vol_death)
            } else {
                None
            }
        }
        EventKind::TeamChange => pick(&cfg.sound_team, cfg.vol_team),
        EventKind::NewMatch | EventKind::Ignored | EventKind::Adjust => None,
    }
}

// ------------------------------------------------------------------ la aplicación

pub struct App {
    pub cfg: Config,
    pub stats: Stats,
    pub lang: Lang,
    pub fonts: UiFonts,
    pub overlay_font: FontSet,
    pub overlay_font_desc: String,
    pub overlay_font_key: u64,
    pub labels: Labels,
    pub tracker: Tracker,
    pub anim: Animator,
    pub tailer: Option<LogTailer>,
    replaying: bool,
    pub tf2: Tf2Watch,
    pub steam: Option<PathBuf>,
    pub tf_dir: Option<PathBuf>,
    pub tf_how: String,
    pub names: Vec<String>,
    pub names_source: String,
    pub sound: SoundBank,
    last_sound: (String, f64),
    pub host: HWND,
    pub overlay: OverlayWindow,
    pub settings: Option<Settings>,
    pub menu: Option<TrayMenu>,
    menu_closed_at: f64,
    pub tray: Tray,
    pub visible: bool,
    pub desktop_preview: bool,
    pub quit: bool,
    next_scan: f64,
    next_poll: f64,
    next_stats_save: f64,
    next_status: f64,
    tf2_seen: bool,
    tf2_seen_at: f64,
    condebug_checked: bool,
    trim_at: f64,
    status: Status,
    tip_key: (u32, u32, bool),
    win11: bool,
    modal_timer: bool,
    selftest: Option<(PathBuf, f64, u32)>,
    /// Monitor secundario para la autoprueba: (área de trabajo, monitor completo)
    test_monitor: Option<(RECT, RECT)>,
    /// --close-with-tf2: cerrar al salir de TF2 solo en esta sesión (lanzador .bat)
    close_flag: bool,
    /// Récords cambiados hace poco (por si eran de fin de ronda): (hora, clase o -1 = global, valor anterior)
    rec_undo: Vec<(f64, i8, crate::config::ClassRec)>,
    /// Cuándo apareció el contador (para la entrada suave)
    overlay_shown_at: f64,
}

fn load_cursor(id: usize) -> HCURSOR {
    unsafe { LoadCursorW(0, id as *const u16) }
}

fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(std::ptr::null()) }
}

fn register_class(name: &str, style: u32) {
    let cls = wide(name);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance(),
        hIcon: 0,
        hCursor: load_cursor(IDC_ARROW),
        hbrBackground: 0,
        lpszMenuName: std::ptr::null(),
        lpszClassName: cls.as_ptr(),
        hIconSm: 0,
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

fn create_window(ex: u32, class: &str, title: &str, style: u32, x: i32, y: i32, w: i32, h: i32, kind: isize) -> HWND {
    let c = wide(class);
    let t = wide(title);
    unsafe {
        let hwnd = CreateWindowExW(ex, c.as_ptr(), t.as_ptr(), style, x, y, w, h, 0, 0, hinstance(), std::ptr::null_mut());
        if hwnd != 0 {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, kind);
        }
        hwnd
    }
}

fn window_kind(hwnd: HWND) -> isize {
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) & 0xFF }
}

fn window_scale(hwnd: HWND) -> f32 {
    let v = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } >> 8;
    if v <= 0 {
        1.0
    } else {
        v as f32 / 1000.0
    }
}

fn set_window_scale(hwnd: HWND, kind: isize, s: f32) {
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, kind | (((s * 1000.0) as isize) << 8));
    }
}

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

fn colorref(c: crate::gfx::Col) -> u32 {
    let r = (c.r * 255.0) as u32;
    let g = (c.g * 255.0) as u32;
    let b = (c.b * 255.0) as u32;
    r | (g << 8) | (b << 16)
}

fn fmt_recent(lang: &Lang, e: &crate::tracker::RecentEntry) -> String {
    let n = e.n.to_string();
    let body = match e.kind {
        RecentKind::NewMatch => lang.tf("recent.new_match", &[&e.text]),
        RecentKind::LeftMatch => lang.tn("recent.left_match"),
        RecentKind::Kill => lang.tf("recent.kill", &[&e.text, &n]),
        RecentKind::Record => lang.tf("recent.record", &[&e.text, &n]),
        RecentKind::Building => lang.tf("recent.building", &[&e.text]),
        RecentKind::Death => lang.tf("recent.death", &[&e.text, &n]),
        RecentKind::Suicide => lang.tf("recent.suicide", &[&n]),
        RecentKind::TeamChange => lang.tf("recent.team", &[&n]),
        RecentKind::TeamChangeIgnored => lang.tn("recent.team_ignored"),
        RecentKind::Humiliation => lang.tf("recent.humiliation", &[&n]),
        RecentKind::HumiliationKill => lang.tf("recent.humil_kill", &[&e.text]),
        RecentKind::WarmupKill => lang.tf("recent.warmup_kill", &[&e.text]),
        RecentKind::WarmupDeath => lang.tf("recent.warmup_death", &[&e.text]),
        RecentKind::HumiliationDeath => lang.tf("recent.humil_death", &[&e.text, &n]),
        RecentKind::ClassRecord => {
            let cname = crate::classes::from_id(&e.text).map(|c| lang.t(&format!("class.{}", crate::classes::IDS[c as usize])).to_string()).unwrap_or_default();
            lang.tf("recent.class_record", &[&cname, &n])
        }
    };
    format!("{}   {}", e.time, body)
}

/// Solo el nombre del archivo de la fuente (la ruta completa no cabe).
pub fn short_font_desc(desc: &str) -> String {
    if desc.contains('\\') || desc.contains('/') {
        std::path::Path::new(desc).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| desc.to_string())
    } else {
        desc.to_string()
    }
}

/// Busca un monitor que no sea el principal (a la derecha, izquierda, arriba o abajo).
fn secondary_monitor() -> Option<(RECT, RECT)> {
    let (pw, ph) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let primary = unsafe { MonitorFromPoint(POINT { x: 10, y: 10 }, MONITOR_DEFAULTTOPRIMARY) };
    for p in [POINT { x: pw + 50, y: ph / 2 }, POINT { x: -50, y: ph / 2 }, POINT { x: pw / 2, y: -50 }, POINT { x: pw / 2, y: ph + 50 }] {
        let m = unsafe { MonitorFromPoint(p, 0) };
        if m != 0 && m != primary {
            let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(m, &mut mi) } != 0 {
                return Some((mi.rcWork, mi.rcMonitor));
            }
        }
    }
    None
}

/// Clic simulado dentro de la ventana de ajustes (coordenadas a escala 100 %).
fn st_click(app: &mut App, x: f32, y: f32) {
    if let Some(st) = &mut app.settings {
        let s = st.scale;
        st.input.mx = x * s;
        st.input.my = y * s;
        st.input.inside = true;
        st.input.pressed = true;
        st.input.released = true;
        st.input.down = false;
        st.needs_render = true;
    }
}

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn capture_rect(r: RECT, path: &std::path::Path) {
    if let Some(pm) = crate::gfx::capture_screen(r.left, r.top, r.right - r.left, r.bottom - r.top) {
        let _ = pm.save_png(path);
    }
}

pub fn exe_path() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

impl App {
    fn new(args: &[String]) -> Box<App> {
        let first_run = !Config::path().exists();
        let (cfg, needs_save) = Config::load();
        if needs_save {
            if let Err(e) = cfg.save() {
                util::log(&format!("No se pudo guardar config.ini: {}", e));
            }
        }
        let lang = Lang::new(&cfg.language);
        let steam = locate::find_steam_path();
        let (tf_dir, tf_how) = match locate::find_tf_dir(&cfg.tf2_path, steam.as_deref()) {
            Some((d, how)) => (Some(d), how),
            None => (None, String::new()),
        };
        let (names, names_source) = locate::find_player_names(&cfg.player_name, steam.as_deref(), tf_dir.as_deref());
        let fonts = UiFonts::load(lang.code, locate::find_game_font("tf2build.ttf", tf_dir.as_deref()));
        let (overlay_font, overlay_font_desc) = font::overlay_fontset(&cfg.font, &cfg.font_file, tf_dir.as_deref(), lang.code);
        let labels = Labels::from(&cfg, &lang);
        let mut tracker = Tracker::default();
        tracker.set_names(&names);
        let mut sound = SoundBank::new();
        sound.set_tf_dir(tf_dir.clone());
        let tailer = tf_dir.as_ref().map(|d| LogTailer::new(d.join("console.log")));

        register_class(HOST_CLASS, 0);
        register_class(OVERLAY_CLASS, 0);
        register_class(SETTINGS_CLASS, CS_DBLCLKS);
        register_class(MENU_CLASS, 0);
        let host = create_window(WS_EX_TOOLWINDOW, HOST_CLASS, "Rachas TF2", WS_POPUP, 0, 0, 0, 0, KIND_HOST);
        let ov = create_window(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            OVERLAY_CLASS,
            "Rachas TF2 Overlay",
            WS_POPUP,
            0,
            0,
            1,
            1,
            KIND_OVERLAY,
        );
        TASKBAR_CREATED.with(|c| c.set(unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }));

        let mut app = Box::new(App {
            cfg,
            stats: Stats::load(),
            lang,
            fonts,
            overlay_font,
            overlay_font_desc,
            overlay_font_key: 0,
            labels,
            tracker,
            anim: Animator::default(),
            tailer,
            replaying: true,
            tf2: Tf2Watch::default(),
            steam,
            tf_dir,
            tf_how,
            names,
            names_source,
            sound,
            last_sound: (String::new(), 0.0),
            host,
            overlay: OverlayWindow::new(ov),
            settings: None,
            menu: None,
            menu_closed_at: 0.0,
            tray: Tray::new(host),
            visible: true,
            desktop_preview: false,
            quit: false,
            next_scan: 0.0,
            next_poll: 0.0,
            next_stats_save: util::now() + 15.0,
            next_status: 0.0,
            tf2_seen: false,
            tf2_seen_at: 0.0,
            condebug_checked: false,
            trim_at: util::now() + 6.0,
            status: Status::default(),
            tip_key: (u32::MAX, 0, false),
            win11: windows_build() >= 22000,
            modal_timer: false,
            selftest: arg_after(args, "--selftest").map(|d| (PathBuf::from(d), util::now(), 0)),
            test_monitor: None,
            close_flag: args.iter().any(|a| a == "--close-with-tf2" || a == "--cerrar-con-tf2"),
            rec_undo: Vec::new(),
            overlay_shown_at: 0.0,
        });
        app.tracker.last_class = app.stats.last_class;
        if app.selftest.is_some() {
            app.test_monitor = secondary_monitor();
            util::log(&format!("selftest: monitor secundario {:?}", app.test_monitor.map(|(w, _)| (w.left, w.top, w.right, w.bottom))));
            if app.test_monitor.is_none() {
                util::log("selftest: no hay segundo monitor, no se abre nada");
                app.quit = true;
            }
        }
        app.apply_tracker_settings();
        app.overlay_font_key = util::hash_str(&format!("{}|{}|{}", app.cfg.font, app.cfg.font_file, app.lang.code));
        let tip = app.tip_text();
        app.tray.add(&tip);
        app.register_hotkeys();
        app.sync_autostart();
        util::log(&format!(
            "Inicio v{} · tf={:?} ({}) · nombres={:?} ({}) · fuente={}",
            env!("CARGO_PKG_VERSION"),
            app.tf_dir,
            app.tf_how,
            app.names,
            app.names_source,
            app.overlay_font_desc
        ));
        if first_run && app.cfg.notifications {
            let (t, b) = (app.lang.tn("notify.welcome_title"), app.lang.tn("notify.welcome"));
            app.tray.balloon(&t, &b, false);
        }
        if first_run || args.iter().any(|a| a == "--settings") {
            app.open_settings(None);
        }
        app
    }

    fn apply_tracker_settings(&mut self) {
        let c = &self.cfg;
        self.tracker.reset_on_team_change = c.reset_on_team_change;
        self.tracker.record_every_kill = c.record_every_kill;
        self.tracker.record_min_prev = c.record_min_prev.round() as u32;
        self.tracker.count_suicides = c.count_suicides;
        self.tracker.ignore_humiliation = c.ignore_humiliation;
        self.tracker.protect_humiliation_death = c.protect_humiliation_death;
        self.tracker.humiliation_secs = c.humiliation_seconds as f64;
        self.tracker.humiliation_min_crits = c.humiliation_crits.round() as u32;
        self.tracker.ignore_warmup = c.ignore_warmup;
        self.tracker.warmup_secs = c.warmup_seconds as f64;
        self.tracker.setup_secs = c.setup_seconds as f64;
        self.tracker.set_building_words(&c.building_words);
    }

    fn tip_text(&self) -> String {
        format!(
            "Rachas TF2\n{} {} · {} {} · {} {}",
            self.lang.t("label.best"),
            self.tracker.best,
            self.lang.t("label.current"),
            self.tracker.current,
            self.lang.t("label.total"),
            self.tracker.total
        )
    }

    fn register_hotkeys(&mut self) {
        unsafe {
            UnregisterHotKey(self.host, HK_TOGGLE);
            UnregisterHotKey(self.host, HK_RESET);
        }
        if !self.cfg.hotkeys {
            return;
        }
        for (id, s) in [(HK_TOGGLE, self.cfg.hotkey_toggle.clone()), (HK_RESET, self.cfg.hotkey_reset.clone())] {
            if let Some((m, vk)) = parse_hotkey(&s) {
                let ok = unsafe { RegisterHotKey(self.host, id, m | MOD_NOREPEAT, vk) } != 0;
                if !ok {
                    util::log(&format!("No se pudo registrar el atajo {} (¿lo usa otro programa?)", s));
                }
            }
        }
    }

    fn sync_autostart(&mut self) {
        if self.cfg.start_with_windows {
            let want = format!("\"{}\" --autostart", exe_path());
            if reg_get_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).as_deref() != Some(want.as_str()) {
                reg_set_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, &want);
            }
        } else if reg_get_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).is_some() {
            reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
        }
    }

    fn set_tf_dir(&mut self, dir: Option<PathBuf>, how: String) {
        if dir == self.tf_dir {
            return;
        }
        self.tf_dir = dir;
        self.tf_how = how;
        self.tailer = self.tf_dir.as_ref().map(|d| LogTailer::new(d.join("console.log")));
        self.replaying = true;
        self.sound.set_tf_dir(self.tf_dir.clone());
        self.reload_fonts(true);
        self.refresh_names();
    }

    fn refresh_names(&mut self) {
        let (n, s) = locate::find_player_names(&self.cfg.player_name, self.steam.as_deref(), self.tf_dir.as_deref());
        if n != self.names {
            util::log(&format!("Nombres del jugador: {:?} ({})", n, s));
        }
        self.names = n;
        self.names_source = s;
        self.tracker.set_names(&self.names);
    }

    fn reload_fonts(&mut self, ui_too: bool) {
        let (fs, desc) = font::overlay_fontset(&self.cfg.font, &self.cfg.font_file, self.tf_dir.as_deref(), self.lang.code);
        self.overlay_font = fs;
        self.overlay_font_desc = desc;
        self.overlay_font_key = util::hash_str(&format!("{}|{}|{}|{:?}", self.cfg.font, self.cfg.font_file, self.lang.code, self.tf_dir));
        if ui_too {
            self.fonts = UiFonts::load(self.lang.code, locate::find_game_font("tf2build.ttf", self.tf_dir.as_deref()));
        }
        font::clear_glyph_cache();
    }

    /// Aplica una configuración nueva (de la ventana de ajustes o del menú).
    fn apply_config(&mut self, new: Config) {
        let old = std::mem::replace(&mut self.cfg, new);
        let c = &self.cfg;
        let lang_changed = old.language != c.language;
        if lang_changed {
            self.lang = Lang::new(&c.language);
        }
        if lang_changed || old.font != c.font || old.font_file != c.font_file {
            self.reload_fonts(lang_changed);
        }
        if old.tf2_path != self.cfg.tf2_path {
            let found = locate::find_tf_dir(&self.cfg.tf2_path, self.steam.as_deref());
            match found {
                Some((d, how)) => self.set_tf_dir(Some(d), how),
                None => self.set_tf_dir(None, String::new()),
            }
        }
        if old.player_name != self.cfg.player_name {
            self.refresh_names();
        }
        self.labels = Labels::from(&self.cfg, &self.lang);
        self.apply_tracker_settings();
        if old.hotkeys != self.cfg.hotkeys || old.hotkey_toggle != self.cfg.hotkey_toggle || old.hotkey_reset != self.cfg.hotkey_reset {
            self.register_hotkeys();
        }
        if old.start_with_windows != self.cfg.start_with_windows {
            self.sync_autostart();
        }
        if !self.cfg.sounds {
            self.sound.stop_all();
        }
        if old.theme != self.cfg.theme || old.system_backdrop != self.cfg.system_backdrop || old.ui_scale != self.cfg.ui_scale || lang_changed {
            if let Some(st) = &mut self.settings {
                st.cfg.theme = self.cfg.theme.clone();
                let hwnd = st.hwnd;
                self.style_settings_window(hwnd);
                if old.ui_scale != self.cfg.ui_scale {
                    self.rescale_settings(None);
                }
            }
        }
        let tip = self.tip_text();
        self.tray.set_tip(&tip);
    }

    // ---------------------------------------------------------- bucle

    /// Autoprueba: abre ventanas, simula clics, las fotografía y se cierra (para comprobar el aspecto real).
    fn selftest_step(&mut self, now: f64) {
        let (dir, t0, step) = match &self.selftest {
            Some((d, t, s)) => (d.clone(), *t, *s),
            None => return,
        };
        let t = now - t0;
        let _ = std::fs::create_dir_all(&dir);
        let shot = |app: &App, name: &str| {
            if let Some(st) = &app.settings {
                let mut r = RECT::default();
                unsafe {
                    GetWindowRect(st.hwnd, &mut r);
                }
                capture_rect(r, &dir.join(format!("real-{}.png", name)));
            }
        };
        let schedule: [f64; 12] = [1.0, 2.5, 3.2, 3.9, 4.6, 5.3, 6.0, 6.7, 7.4, 8.4, 9.4, 10.2];
        if step as usize >= schedule.len() || t < schedule[step as usize] {
            return;
        }
        match step {
            0 => {
                self.open_settings(Some(0));
                if let Some(st) = &self.settings {
                    unsafe {
                        SetWindowPos(st.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    }
                }
            }
            1 => {
                shot(self, "settings-general");
                st_click(self, 893.0, 160.0); // desplegable de idioma
            }
            2 => {
                shot(self, "dropdown");
                st_click(self, 893.0, 237.0); // English
            }
            3 => {
                shot(self, "english");
                st_click(self, 893.0, 160.0);
            }
            4 => st_click(self, 893.0, 189.0 + 16.0), // Automático
            5 => {
                if let Some(st) = &mut self.settings {
                    st.input.mx = 600.0 * st.scale;
                    st.input.my = 500.0 * st.scale;
                    st.input.inside = true;
                    st.input.wheel = -3.0;
                    st.needs_render = true;
                }
            }
            6 => {
                shot(self, "scrolled");
                st_click(self, 70.0, 204.0); // Estilo
            }
            7 => {
                shot(self, "settings-style");
                st_click(self, 938.0, 608.0); // color del texto
            }
            8 => {
                shot(self, "color");
                if let Some(st) = &mut self.settings {
                    st.input.keys.push((VK_ESCAPE, false, false, false));
                    st.needs_render = true;
                }
                self.close_settings();
                if let Some((wa, _)) = self.test_monitor {
                    self.open_menu(POINT { x: wa.right - 200, y: wa.bottom - 10 });
                }
            }
            9 => {
                if let Some(m) = &self.menu {
                    capture_rect(RECT { left: m.x, top: m.y, right: m.x + m.w, bottom: m.y + m.h }, &dir.join("real-menu.png"));
                }
                self.close_menu();
                self.desktop_preview = true;
                self.tracker.set_demo(7, 5, 12, 3);
            }
            10 => {
                if let Some((_, m)) = self.test_monitor {
                    capture_rect(RECT { left: m.left, top: m.bottom - 260, right: m.left + 700, bottom: m.bottom }, &dir.join("real-overlay.png"));
                }
                let (ws, _) = process_memory();
                util::log(&format!("selftest: memoria {:.1} MB", ws as f64 / 1048576.0));
            }
            _ => self.quit = true,
        }
        if let Some(st) = &mut self.selftest {
            st.2 = step + 1;
        }
    }

    fn tick(&mut self) -> (bool, f64) {
        let now = util::now();
        self.selftest_step(now);
        let mut wake = now + 1.0;
        if now >= self.next_scan {
            self.next_scan = now + 1.0;
            self.scan_tf2(now);
        }
        wake = wake.min(self.next_scan);
        if now >= self.next_poll {
            self.poll_log(now);
            self.next_poll = now + if self.tf2.pid != 0 { 0.05 } else { 0.5 };
        }
        wake = wake.min(self.next_poll);
        let a1 = self.update_overlay(now);
        let (a2, w2) = self.update_settings(now);
        wake = wake.min(w2);
        let a3 = self.update_menu(now);
        self.sound.update();
        if self.sound.busy() {
            wake = wake.min(now + 0.1);
        }
        if self.stats.dirty && now >= self.next_stats_save {
            self.stats.save();
            self.next_stats_save = now + 15.0;
        }
        let key = (self.tracker.best, self.tracker.current, self.lang.code == "en");
        if key != self.tip_key {
            self.tip_key = key;
            let tip = self.tip_text();
            self.tray.set_tip(&tip);
        }
        if self.trim_at > 0.0 && now >= self.trim_at && self.settings.is_none() && self.menu.is_none() {
            self.trim_at = 0.0;
            trim_working_set();
        }
        if self.trim_at > 0.0 {
            wake = wake.min(self.trim_at);
        }
        (a1 || a2 || a3, wake)
    }

    fn scan_tf2(&mut self, now: f64) {
        let was = self.tf2.pid;
        self.tf2.scan();
        if self.tf2.pid != 0 && was == 0 {
            self.tf2_seen = true;
            self.tf2_seen_at = now;
            self.condebug_checked = false;
            util::log(&format!("TF2 detectado (pid {}) {:?}", self.tf2.pid, self.tf2.exe));
            if self.cfg.tf2_path.trim().is_empty() {
                if let Some(d) = self.tf2.exe.as_deref().and_then(locate::tf_dir_from_exe) {
                    if self.tf_dir.as_ref() != Some(&d) {
                        self.set_tf_dir(Some(d), "process".into());
                    }
                }
            }
            self.refresh_names();
        }
        if self.tf2.pid == 0 && was != 0 {
            util::log("TF2 se ha cerrado");
            self.tracker.in_match = false;
            if (self.cfg.close_with_tf2 || self.close_flag) && self.tf2_seen {
                self.quit = true;
            }
        }
        if self.tf2.pid != 0 && !self.condebug_checked && now - self.tf2_seen_at > 45.0 {
            self.condebug_checked = true;
            let modified = self.tailer.as_ref().and_then(|t| t.modified);
            let ok = match (self.tf2.start, modified) {
                (Some(s), Some(m)) => m >= s,
                (_, None) => false,
                _ => true,
            };
            if !ok {
                util::log("console.log no se actualiza: ¿falta -condebug?");
                if self.cfg.notifications {
                    let (t, b) = (self.lang.tn("notify.condebug_title"), self.lang.tn("notify.condebug"));
                    self.tray.balloon(&t, &b, true);
                }
            }
        }
    }

    fn poll_log(&mut self, now: f64) {
        let t = match self.tailer.as_mut() {
            Some(t) => t,
            None => return,
        };
        let tracker = &mut self.tracker;
        tracker.clock = now;
        // al releer el log de golpe no hay tiempos reales: sin detección de fin de ronda
        tracker.timing = !self.replaying;
        let mut reset = false;
        t.poll(&mut |line: &str| tracker.process_line(line), &mut reset);
        let evs: Vec<StreakEvent> = tracker.events.drain(..).collect();
        if self.replaying {
            // Primera lectura: se reconstruye la partida sin sonidos ni animaciones
            self.replaying = false;
            if self.tf2.pid == 0 {
                self.tracker.in_match = false;
            }
            self.anim.reset();
            return;
        }
        for e in evs {
            self.on_event(e, now);
        }
    }

    fn on_event(&mut self, e: StreakEvent, now: f64) {
        self.anim.on_event(&e, now);
        match e.kind {
            EventKind::Kill | EventKind::RecordBroken => self.stats.kills += 1,
            EventKind::Death => self.stats.deaths += 1,
            EventKind::NewMatch => self.stats.matches += 1,
            EventKind::Adjust => {
                // fin de ronda detectado tarde: fuera las kills/muertes y los récords de la ráfaga
                self.stats.kills = self.stats.kills.saturating_sub(e.kills_removed as u64);
                self.stats.deaths = self.stats.deaths.saturating_sub(e.deaths_removed as u64);
                let since = now - e.age as f64 - 0.5;
                while let Some((t, slot, old)) = self.rec_undo.last().cloned() {
                    if t < since {
                        break;
                    }
                    self.rec_undo.pop();
                    if slot < 0 {
                        self.stats.best_ever = old.best;
                        self.stats.best_ever_date = old.date;
                        self.stats.best_ever_map = old.map;
                    } else {
                        self.stats.classes[slot as usize] = old;
                    }
                }
            }
            EventKind::TeamChange | EventKind::Ignored => {}
        }
        self.stats.dirty = true;
        self.rec_undo.retain(|r| now - r.0 < 60.0);
        if let Some(c) = self.tracker.shown_class() {
            self.stats.last_class = Some(c);
        }
        if self.tracker.best > self.stats.best_ever {
            let old = crate::config::ClassRec { best: self.stats.best_ever, date: self.stats.best_ever_date.clone(), map: self.stats.best_ever_map.clone() };
            self.rec_undo.push((now, -1, old));
            self.stats.best_ever = self.tracker.best;
            self.stats.best_ever_date = util::date_ymd();
            self.stats.best_ever_map = self.tracker.map_name.clone();
        }
        if matches!(e.kind, EventKind::Kill | EventKind::RecordBroken) {
            if let Some(c) = e.class {
                let slot = &mut self.stats.classes[c as usize];
                if e.streak > slot.best {
                    let first = slot.best == 0;
                    let old = slot.clone();
                    *slot = crate::config::ClassRec { best: e.streak, date: util::date_ymd(), map: self.tracker.map_name.clone() };
                    self.rec_undo.push((now, c as i8, old.clone()));
                    // se avisa al superar un récord de clase que ya existía (no en cada kill del primero)
                    if !first && e.streak == old.best + 1 {
                        self.tracker.add_recent(RecentKind::ClassRecord, crate::classes::IDS[c as usize], e.streak);
                    }
                }
            }
        }
        if let Some((id, vol)) = event_sound(&self.cfg, &e) {
            self.play(&id, vol, now);
        }
    }

    fn play(&mut self, id: &str, vol: f32, now: f64) {
        if self.last_sound.0 == id && now - self.last_sound.1 < 0.045 {
            return;
        }
        self.last_sound = (id.to_string(), now);
        self.sound.play(id, vol);
    }

    fn overlay_area(&self) -> Option<(i32, i32, i32, i32)> {
        if !self.visible {
            return None;
        }
        let preview = self.desktop_preview || self.settings.as_ref().map(|s| s.desktop_preview).unwrap_or(false);
        if preview {
            if let Some((_, m)) = self.test_monitor {
                return Some((m.left, m.top, m.right - m.left, m.bottom - m.top));
            }
            let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
            return Some((0, 0, w, h));
        }
        if self.tf2.pid == 0 || self.tf2.hwnd == 0 {
            return None;
        }
        unsafe {
            if IsIconic(self.tf2.hwnd) != 0 || IsWindowVisible(self.tf2.hwnd) == 0 {
                return None;
            }
        }
        if self.cfg.only_in_match && !self.tracker.in_match {
            return None;
        }
        if self.cfg.only_when_focused && !self.tf2.is_foreground() {
            let fg = unsafe { GetForegroundWindow() };
            let ours = self.settings.as_ref().map(|s| s.hwnd == fg).unwrap_or(false) || self.menu.as_ref().map(|m| m.hwnd == fg).unwrap_or(false);
            if !ours {
                return None;
            }
        }
        let r = self.tf2.client_area()?;
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    fn update_overlay(&mut self, now: f64) -> bool {
        let area = match self.overlay_area() {
            Some(a) if a.2 > 50 && a.3 > 50 => a,
            _ => {
                self.overlay.hide();
                return false;
            }
        };
        let k = area.3 as f32 / 1080.0;
        let mut lay = overlay::Layout::from(&self.cfg, k);
        let use_demo = self.settings.as_ref().map(|s| s.desktop_preview).unwrap_or(false);
        let rec = overlay::Records { ever: self.stats.best_ever, class: self.stats.class_bests() };
        let mut fr = if use_demo {
            let st = self.settings.as_mut().unwrap();
            st.demo_anim.build(&st.cfg, &st.demo, &self.labels, &rec, now, lay.cap)
        } else {
            self.anim.build(&self.cfg, &self.tracker, &self.labels, &rec, now, lay.cap)
        };
        lay.global_offset = fr.global_offset;
        let cfg_for = if use_demo { &self.settings.as_ref().unwrap().cfg } else { &self.cfg };
        // entrada suave al aparecer
        if !self.overlay.shown {
            self.overlay_shown_at = now;
        }
        let mut fade = 1.0;
        if cfg_for.fade_in {
            let p = ((now - self.overlay_shown_at) / 0.35).clamp(0.0, 1.0) as f32;
            fade = p * p * (3.0 - 2.0 * p);
            if p < 1.0 {
                fr.animating = true;
            }
        }
        let alpha = ((cfg_for.opacity / 100.0) * fr.alpha * fade).clamp(0.0, 1.0);
        let a8 = (alpha * 255.0).round() as u8;
        let mut key = util::hash_mix(lay.hash(), self.overlay_font_key);
        for l in &fr.lines {
            key = l.hash(key);
        }
        key = util::hash_mix(key, ((area.2 as u64) << 32) | area.3 as u64);
        key = util::hash_mix(key, a8 as u64);
        let fs = &self.overlay_font;
        let lines = &fr.lines;
        let (aw, ah) = (area.2 as f32, area.3 as f32);
        self.overlay.present(key, &mut || overlay::render(fs, lines, &lay, aw, ah), area.0, area.1, a8);
        fr.animating
    }

    // ---------------------------------------------------------- ajustes

    fn settings_scale(&self, hwnd: HWND) -> f32 {
        let dpi = if hwnd != 0 { unsafe { GetDpiForWindow(hwnd) } } else { unsafe { GetDpiForSystem() } };
        (dpi.max(96) as f32 / 96.0) * (self.cfg.ui_scale / 100.0).clamp(0.5, 2.0)
    }

    pub fn open_settings(&mut self, page: Option<usize>) {
        if let Some(st) = &mut self.settings {
            if let Some(p) = page {
                st.set_page(p);
            }
            unsafe {
                if IsIconic(st.hwnd) != 0 {
                    ShowWindow(st.hwnd, SW_RESTORE);
                }
                SetForegroundWindow(st.hwnd);
            }
            return;
        }
        let scale = self.settings_scale(0);
        let (w, h) = settings::window_size(scale);
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
        }
        let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        unsafe {
            GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY), &mut mi);
        }
        let wa = self.test_monitor.map(|(w, _)| w).unwrap_or(mi.rcWork);
        let x = wa.left + ((wa.right - wa.left) - w) / 2;
        let y = wa.top + ((wa.bottom - wa.top) - h) / 2;
        let hwnd = create_window(
            WS_EX_APPWINDOW,
            SETTINGS_CLASS,
            &format!("Rachas TF2 — {}", self.lang.t("nav.settings")),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX,
            x,
            y,
            w,
            h,
            KIND_SETTINGS,
        );
        if hwnd == 0 {
            util::log("No se pudo crear la ventana de ajustes");
            return;
        }
        // La escala real depende del monitor en el que ha quedado la ventana
        let real = self.settings_scale(hwnd);
        set_window_scale(hwnd, KIND_SETTINGS, real);
        let mut st = Settings::new(hwnd, &self.cfg, page.unwrap_or(0), real);
        st.reset_demo();
        self.settings = Some(st);
        self.style_settings_window(hwnd);
        if (real - scale).abs() > 0.01 {
            self.rescale_settings(None);
        }
        // icono de la ventana y de la barra de tareas
        unsafe {
            let big = crate::gfx::hicon_from_pixmap(&crate::icons::app_icon_pixmap(48));
            let small = crate::gfx::hicon_from_pixmap(&crate::icons::app_icon_pixmap(GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(hwnd)).max(16) as u32));
            SendMessageW(hwnd, WM_SETICON, 1, big);
            SendMessageW(hwnd, WM_SETICON, 0, small);
        }
        self.render_settings(true);
        unsafe {
            if self.selftest.is_some() {
                // en las pruebas no se le quita el foco al usuario
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
        self.refresh_status(util::now());
    }

    fn style_settings_window(&mut self, hwnd: HWND) {
        let th = theme::get(&self.cfg.theme);
        let transparent = self.cfg.system_backdrop && windows_build() >= 22621;
        unsafe {
            let dark: u32 = if th.dark { 1 } else { 0 };
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const u32 as *const _, 4);
            let corner: u32 = DWMWCP_ROUND;
            DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as *const _, 4);
            let border: u32 = if th.glass { colorref(crate::gfx::Col::hex(0x2A2A33)) } else { colorref(th.border.alpha(1.0)) };
            DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const u32 as *const _, 4);
            let backdrop: u32 = if transparent { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE };
            DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop as *const u32 as *const _, 4);
            let m = if transparent { MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 } } else { MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 } };
            DwmExtendFrameIntoClientArea(hwnd, &m);
            SetWindowPos(hwnd, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
        if let Some(st) = &mut self.settings {
            st.transparent = transparent;
            st.needs_render = true;
        }
    }

    /// Cambia el tamaño de la ventana de ajustes (cambio de escala o de monitor).
    fn rescale_settings(&mut self, suggested: Option<RECT>) {
        let hwnd = match &self.settings {
            Some(s) => s.hwnd,
            None => return,
        };
        let s = self.settings_scale(hwnd);
        let (w, h) = settings::window_size(s);
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(hwnd, &mut r);
        }
        let (x, y) = match suggested {
            Some(sr) => (sr.left, sr.top),
            None => {
                let cx = (r.left + r.right) / 2;
                let cy = (r.top + r.bottom) / 2;
                (cx - w / 2, cy - h / 2)
            }
        };
        set_window_scale(hwnd, KIND_SETTINGS, s);
        if let Some(st) = &mut self.settings {
            st.scale = s;
            st.needs_render = true;
            st.st.heights.clear();
        }
        unsafe {
            SetWindowPos(hwnd, 0, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    fn refresh_status(&mut self, now: f64) {
        self.next_status = now + 0.5;
        let st = &mut self.status;
        st.tf2_running = self.tf2.pid != 0;
        st.tf_dir = self.tf_dir.as_ref().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        st.tf_how = self.tf_how.clone();
        if let Some(t) = &self.tailer {
            st.log_path = t.path.to_string_lossy().to_string();
            st.log_exists = t.exists;
            st.log_size = t.length;
            st.log_age = t.modified.and_then(|m| std::time::SystemTime::now().duration_since(m).ok()).map(|d| d.as_secs_f64());
        } else {
            st.log_path.clear();
            st.log_exists = false;
        }
        st.names = self.names.clone();
        st.names_source = match self.names_source.as_str() {
            "settings" => self.lang.t("source.settings").to_string(),
            "steam" => "Steam".to_string(),
            s => s.trim_start_matches('+').to_string(),
        };
        st.font_desc = short_font_desc(&self.overlay_font_desc);
        st.sounds_loaded = self.sound.loaded_count();
        st.sound_error = self.sound.last_error.clone();
        st.recent = self.tracker.recent.iter().map(|e| fmt_recent(&self.lang, e)).collect();
        st.in_match = self.tracker.in_match;
        st.map = self.tracker.map_name.clone();
        st.current = self.tracker.current;
        st.best = self.tracker.best;
        st.total = self.tracker.total;
        st.deaths = self.tracker.deaths;
    }

    fn render_settings(&mut self, force: bool) -> (bool, f64, Vec<Action>) {
        let st = match self.settings.as_mut() {
            Some(s) => s,
            None => return (false, f64::INFINITY, Vec::new()),
        };
        if unsafe { IsIconic(st.hwnd) } != 0 {
            st.input.end_frame();
            return (false, f64::INFINITY, Vec::new());
        }
        let now = util::now();
        let need = force || st.needs_render || st.animating || st.input.has_events() || now >= st.wake;
        if !need {
            return (false, st.wake, Vec::new());
        }
        let (w, h) = client_size(st.hwnd);
        if w <= 0 || h <= 0 {
            return (false, f64::INFINITY, Vec::new());
        }
        let ctx = settings::Ctx {
            fonts: &self.fonts,
            lang: &self.lang,
            overlay_font: &self.overlay_font,
            labels: &self.labels,
            stats: &self.stats,
            status: &self.status,
            win11: windows_build() >= 22621,
        };
        let acts = st.frame(&ctx, w, h);
        st.present();
        unsafe {
            let cur = match st.cursor {
                crate::ui::Cursor::Hand => load_cursor(IDC_HAND),
                crate::ui::Cursor::IBeam => load_cursor(IDC_IBEAM),
                crate::ui::Cursor::Arrow => load_cursor(IDC_ARROW),
            };
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            let mut r = RECT::default();
            GetWindowRect(st.hwnd, &mut r);
            if p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom && GetForegroundWindow() == st.hwnd {
                SetCursor(cur);
            }
        }
        (st.animating, st.wake, acts)
    }

    fn update_settings(&mut self, now: f64) -> (bool, f64) {
        if self.settings.is_none() {
            return (false, f64::INFINITY);
        }
        if now >= self.next_status {
            self.refresh_status(now);
            if let Some(st) = &mut self.settings {
                if st.page == 8 || st.page == 0 {
                    st.needs_render = true;
                }
            }
        }
        let (animating, mut wake, acts) = self.render_settings(false);
        for a in acts {
            self.settings_action(a, now);
        }
        // guardar con un pequeño retraso tras el último cambio
        let save_due = self.settings.as_ref().map(|s| s.save_at > 0.0 && now >= s.save_at).unwrap_or(false);
        if save_due {
            match self.cfg.save() {
                Ok(_) => {
                    if let Some(st) = &mut self.settings {
                        st.mark_saved();
                    }
                }
                Err(e) => util::log(&format!("No se pudo guardar config.ini: {}", e)),
            }
        }
        if let Some(st) = &self.settings {
            if st.save_at > 0.0 {
                wake = wake.min(st.save_at);
            }
            wake = wake.min(self.next_status);
        }
        (animating, wake)
    }

    fn settings_action(&mut self, a: Action, now: f64) {
        match a {
            Action::Changed => {
                if let Some(st) = &self.settings {
                    let c = st.cfg.clone();
                    self.apply_config(c);
                }
            }
            Action::PlaySound(id, vol) => {
                if !id.is_empty() {
                    self.sound.play(&id, vol.max(0.02));
                    if !self.sound.last_error.is_empty() {
                        util::log(&format!("Sonido {}: {}", id, self.sound.last_error));
                    }
                }
            }
            Action::PlayEvent(e) => {
                let snd = self.settings.as_ref().and_then(|s| event_sound(&s.cfg, &e));
                if let Some((id, vol)) = snd {
                    self.play(&id, vol, now);
                }
            }
            Action::ResetMatch => self.reset_match(),
            Action::ResetStats => {
                let ok = message_box(&self.lang.tn("confirm.reset_stats"), "Rachas TF2", MB_YESNO | MB_ICONWARNING) == IDYES;
                if ok {
                    self.stats = Stats { dirty: true, ..Stats::default() };
                    self.stats.save();
                }
            }
            Action::Open(what) => match what.as_str() {
                "copied" => {
                    if let Some(st) = &mut self.settings {
                        st.copied_at = now;
                    }
                }
                "folder" => shell_open(&util::base_dir().to_string_lossy()),
                "config" => {
                    if !Config::path().exists() {
                        let _ = self.cfg.save();
                    }
                    shell_open(&Config::path().to_string_lossy());
                }
                "log" => {
                    let p = util::base_dir().join("RachasTF2.log");
                    if p.exists() {
                        shell_open(&p.to_string_lossy());
                    } else {
                        shell_open(&util::base_dir().to_string_lossy());
                    }
                }
                url => shell_open(url),
            },
            Action::Close => self.close_settings(),
            Action::Minimize => {
                if let Some(st) = &self.settings {
                    unsafe {
                        ShowWindow(st.hwnd, SW_MINIMIZE);
                    }
                }
            }
            Action::BrowseFont => {
                let owner = self.settings.as_ref().map(|s| s.hwnd).unwrap_or(0);
                let fonts_dir = font::windows_fonts().to_string_lossy().to_string();
                if let Some(p) = open_file_dialog(owner, &self.lang.tn("dialog.font"), "TrueType / OpenType\0*.ttf;*.otf;*.ttc\0", Some(&fonts_dir)) {
                    if let Some(st) = &mut self.settings {
                        st.cfg.font = "file".into();
                        st.cfg.font_file = p;
                        let c = st.cfg.clone();
                        st.save_at = now + 0.1;
                        st.needs_render = true;
                        self.apply_config(c);
                    }
                }
            }
            Action::BrowseTf2 => {
                let owner = self.settings.as_ref().map(|s| s.hwnd).unwrap_or(0);
                let init = self.tf_dir.as_ref().and_then(|d| d.parent()).map(|d| d.to_string_lossy().to_string());
                if let Some(p) = open_file_dialog(owner, &self.lang.tn("dialog.tf2"), "Team Fortress 2\0tf_win64.exe;tf.exe;hl2.exe;gameinfo.txt;console.log\0", init.as_deref()) {
                    let pb = PathBuf::from(&p);
                    let dir = locate::tf_dir_from_exe(&pb).or_else(|| pb.parent().and_then(|d| locate::normalize_tf(&d.to_string_lossy())));
                    if let (Some(d), Some(st)) = (dir, self.settings.as_mut()) {
                        st.cfg.tf2_path = d.to_string_lossy().to_string();
                        let c = st.cfg.clone();
                        st.save_at = now + 0.1;
                        st.needs_render = true;
                        self.apply_config(c);
                    }
                }
            }
            Action::BrowseSound(slot) => {
                let owner = self.settings.as_ref().map(|s| s.hwnd).unwrap_or(0);
                let init = self.tf_dir.as_ref().map(|d| d.join("custom").to_string_lossy().to_string());
                if let Some(p) = open_file_dialog(owner, &self.lang.tn("dialog.sound"), "WAV / MP3\0*.wav;*.mp3\0", init.as_deref()) {
                    if let Some(st) = &mut self.settings {
                        st.set_custom_sound(slot, p);
                    }
                }
            }
        }
    }

    fn close_settings(&mut self) {
        if let Some(st) = self.settings.take() {
            if st.save_at > 0.0 {
                let _ = self.cfg.save();
            }
            unsafe {
                DestroyWindow(st.hwnd);
            }
            self.trim_at = util::now() + 2.0;
        }
    }

    fn reset_match(&mut self) {
        self.tracker.reset_all();
        self.anim.reset();
        util::log("Partida reiniciada a mano");
    }

    // ---------------------------------------------------------- menú de la bandeja

    fn open_menu(&mut self, anchor: POINT) {
        let now = util::now();
        if self.menu.is_some() {
            self.close_menu();
            return;
        }
        if now - self.menu_closed_at < 0.3 {
            return;
        }
        let hwnd = create_window(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, MENU_CLASS, "Rachas TF2", WS_POPUP, anchor.x, anchor.y, 1, 1, KIND_MENU);
        if hwnd == 0 {
            return;
        }
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let scale = dpi as f32 / 96.0 * (self.cfg.ui_scale / 100.0).clamp(0.8, 1.5);
        let th = theme::get(&self.cfg.theme);
        let mut m = TrayMenu::new(hwnd, anchor, self.tray.icon_rect(), scale, th.glass);
        m.opened = now;
        self.menu = Some(m);
        self.update_menu(now);
        unsafe {
            if self.selftest.is_some() {
                ShowWindow(hwnd, SW_SHOWNA);
            } else {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn close_menu(&mut self) {
        if let Some(m) = self.menu.take() {
            unsafe {
                DestroyWindow(m.hwnd);
            }
            self.menu_closed_at = util::now();
            self.trim_at = util::now() + 2.0;
        }
    }

    fn update_menu(&mut self, now: f64) -> bool {
        let th = theme::get(&self.cfg.theme);
        let status = if self.tf2.pid == 0 {
            self.lang.tn("tray.waiting")
        } else if self.tracker.in_match {
            if self.tracker.map_name.is_empty() {
                self.lang.tn("tray.in_match")
            } else {
                format!("{} · {}", self.lang.t("tray.in_match"), self.tracker.map_name)
            }
        } else {
            self.lang.tn("tray.running")
        };
        let m = match self.menu.as_mut() {
            Some(m) => m,
            None => return false,
        };
        let ctx = MenuCtx {
            fonts: &self.fonts,
            lang: &self.lang,
            theme: &th,
            current: self.tracker.current,
            best: self.tracker.best,
            total: self.tracker.total,
            best_ever: self.stats.best_ever,
            status,
            status_ok: self.tf2.pid != 0,
            visible: self.visible,
            preview: self.desktop_preview,
            sounds: self.cfg.sounds,
            animations: self.cfg.ui_animations,
        };
        let action = m.frame(&ctx);
        let age = (now - m.opened) as f32;
        let alpha = if self.cfg.ui_animations { (age / 0.14).clamp(0.0, 1.0) } else { 1.0 };
        m.present(alpha);
        let animating = m.animating || alpha < 1.0;
        let cursor = m.cursor;
        unsafe {
            if GetForegroundWindow() == m.hwnd {
                SetCursor(load_cursor(if cursor == crate::ui::Cursor::Hand { IDC_HAND } else { IDC_ARROW }));
            }
        }
        if let Some(a) = action {
            self.menu_action(a);
        }
        animating
    }

    fn menu_action(&mut self, a: MenuAction) {
        match a {
            MenuAction::ToggleVisible => self.visible = !self.visible,
            MenuAction::TogglePreview => self.desktop_preview = !self.desktop_preview,
            MenuAction::ToggleSounds => {
                let mut c = self.cfg.clone();
                c.sounds = !c.sounds;
                if let Some(st) = &mut self.settings {
                    st.cfg.sounds = c.sounds;
                    st.needs_render = true;
                }
                self.apply_config(c);
                let _ = self.cfg.save();
            }
            MenuAction::Settings => {
                self.close_menu();
                self.open_settings(None);
            }
            MenuAction::ResetMatch => {
                self.close_menu();
                self.reset_match();
            }
            MenuAction::OpenFolder => {
                self.close_menu();
                shell_open(&util::base_dir().to_string_lossy());
            }
            MenuAction::Quit => {
                self.close_menu();
                self.quit = true;
            }
            MenuAction::Close => self.close_menu(),
        }
    }

    // ---------------------------------------------------------- mensajes de Windows

    fn input_for(&mut self, hwnd: HWND) -> Option<&mut crate::ui::Input> {
        if let Some(st) = &mut self.settings {
            if st.hwnd == hwnd {
                return Some(&mut st.input);
            }
        }
        if let Some(m) = &mut self.menu {
            if m.hwnd == hwnd {
                return Some(&mut m.input);
            }
        }
        None
    }

    fn handle(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let kind = window_kind(hwnd);
        if kind == KIND_HOST {
            return self.handle_host(msg, wp, lp);
        }
        if kind != KIND_SETTINGS && kind != KIND_MENU {
            return None;
        }
        match msg {
            WM_MOUSEMOVE => {
                let inp = self.input_for(hwnd)?;
                let was_inside = inp.inside;
                inp.mx = get_x_lparam(lp) as f32;
                inp.my = get_y_lparam(lp) as f32;
                inp.inside = true;
                if !was_inside {
                    let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    unsafe {
                        TrackMouseEvent(&mut tme);
                    }
                }
                self.mark_dirty(hwnd);
                Some(0)
            }
            WM_MOUSELEAVE => {
                let inp = self.input_for(hwnd)?;
                inp.inside = false;
                self.mark_dirty(hwnd);
                Some(0)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let inp = self.input_for(hwnd)?;
                inp.mx = get_x_lparam(lp) as f32;
                inp.my = get_y_lparam(lp) as f32;
                inp.inside = true;
                inp.pressed = true;
                inp.down = true;
                inp.double = msg == WM_LBUTTONDBLCLK;
                unsafe {
                    SetCapture(hwnd);
                }
                self.mark_dirty(hwnd);
                Some(0)
            }
            WM_LBUTTONUP => {
                let inp = self.input_for(hwnd)?;
                inp.mx = get_x_lparam(lp) as f32;
                inp.my = get_y_lparam(lp) as f32;
                inp.released = true;
                inp.down = false;
                unsafe {
                    ReleaseCapture();
                }
                self.mark_dirty(hwnd);
                Some(0)
            }
            WM_CAPTURECHANGED => {
                let inp = self.input_for(hwnd)?;
                if inp.down {
                    inp.down = false;
                    inp.released = true;
                }
                Some(0)
            }
            WM_RBUTTONDOWN => {
                let inp = self.input_for(hwnd)?;
                inp.rpressed = true;
                Some(0)
            }
            WM_MOUSEWHEEL => {
                let delta = hiword(wp) as u16 as i16 as f32 / 120.0;
                let mut p = POINT { x: get_x_lparam(lp), y: get_y_lparam(lp) };
                unsafe {
                    ScreenToClient(hwnd, &mut p);
                }
                let inp = self.input_for(hwnd)?;
                inp.wheel += delta;
                inp.mx = p.x as f32;
                inp.my = p.y as f32;
                self.mark_dirty(hwnd);
                Some(0)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let vk = wp as u32;
                let alt = key_down(VK_MENU);
                // Alt+F4 sigue funcionando
                if msg == WM_SYSKEYDOWN && vk == VK_F1 + 3 {
                    return None;
                }
                let capturing = self.settings.as_ref().map(|s| s.hwnd == hwnd && s.st.capture != 0).unwrap_or(false);
                let (ctrl, shift) = (key_down(VK_CONTROL), key_down(VK_SHIFT));
                let inp = self.input_for(hwnd)?;
                inp.keys.push((vk, ctrl, shift, alt));
                self.mark_dirty(hwnd);
                if msg == WM_SYSKEYDOWN && !capturing {
                    return None;
                }
                Some(0)
            }
            WM_CHAR => {
                let c = wp as u32;
                if let Some(ch) = char::from_u32(c) {
                    let inp = self.input_for(hwnd)?;
                    inp.chars.push(ch);
                    self.mark_dirty(hwnd);
                }
                Some(0)
            }
            WM_SETCURSOR => {
                if loword(lp as usize) == HTCLIENT as u32 {
                    let cur = if let Some(st) = self.settings.as_ref().filter(|s| s.hwnd == hwnd) {
                        st.cursor
                    } else if let Some(m) = self.menu.as_ref().filter(|m| m.hwnd == hwnd) {
                        m.cursor
                    } else {
                        crate::ui::Cursor::Arrow
                    };
                    let id = match cur {
                        crate::ui::Cursor::Hand => IDC_HAND,
                        crate::ui::Cursor::IBeam => IDC_IBEAM,
                        crate::ui::Cursor::Arrow => IDC_ARROW,
                    };
                    unsafe {
                        SetCursor(load_cursor(id));
                    }
                    return Some(1);
                }
                None
            }
            WM_ACTIVATE => {
                if kind == KIND_MENU && loword(wp) == WA_INACTIVE as u32 {
                    self.close_menu();
                    return Some(0);
                }
                if kind == KIND_SETTINGS {
                    self.mark_dirty(hwnd);
                }
                None
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
                unsafe {
                    BeginPaint(hwnd, &mut ps);
                }
                if let Some(st) = self.settings.as_mut().filter(|s| s.hwnd == hwnd) {
                    st.present();
                }
                unsafe {
                    EndPaint(hwnd, &ps);
                }
                Some(0)
            }
            WM_SIZE => {
                self.mark_dirty(hwnd);
                None
            }
            WM_CLOSE => {
                if kind == KIND_SETTINGS {
                    self.close_settings();
                } else {
                    self.close_menu();
                }
                Some(0)
            }
            WM_GETMINMAXINFO => {
                if kind == KIND_SETTINGS {
                    let (w, h) = settings::window_size(window_scale(hwnd));
                    let mi = unsafe { &mut *(lp as *mut MINMAXINFO) };
                    mi.ptMinTrackSize = POINT { x: w, y: h };
                    mi.ptMaxTrackSize = POINT { x: w, y: h };
                    return Some(0);
                }
                None
            }
            WM_DPICHANGED => {
                if kind == KIND_SETTINGS {
                    let r = unsafe { *(lp as *const RECT) };
                    self.rescale_settings(Some(r));
                    return Some(0);
                }
                None
            }
            WM_ENTERSIZEMOVE => {
                unsafe {
                    SetTimer(self.host, TIMER_MODAL, 16, std::ptr::null());
                }
                self.modal_timer = true;
                None
            }
            WM_EXITSIZEMOVE => {
                unsafe {
                    KillTimer(self.host, TIMER_MODAL);
                }
                self.modal_timer = false;
                None
            }
            _ => None,
        }
    }

    fn mark_dirty(&mut self, hwnd: HWND) {
        if let Some(st) = &mut self.settings {
            if st.hwnd == hwnd {
                st.needs_render = true;
            }
        }
    }

    fn handle_host(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let tbc = TASKBAR_CREATED.with(|c| c.get());
        if msg == tbc && tbc != 0 {
            let tip = self.tip_text();
            self.tray.add(&tip);
            return Some(0);
        }
        match msg {
            tray::WM_TRAY => {
                let ev = loword(lp as usize);
                let anchor = POINT { x: get_x_lparam(wp as isize), y: get_y_lparam(wp as isize) };
                match ev {
                    WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT => self.open_menu(anchor),
                    WM_LBUTTONDBLCLK => {
                        self.close_menu();
                        self.open_settings(None);
                    }
                    _ => {}
                }
                Some(0)
            }
            WM_OPEN_SETTINGS => {
                self.open_settings(None);
                Some(0)
            }
            WM_HOTKEY => {
                match wp as i32 {
                    HK_TOGGLE => self.visible = !self.visible,
                    HK_RESET => self.reset_match(),
                    _ => {}
                }
                Some(0)
            }
            WM_TIMER => {
                if wp == TIMER_MODAL {
                    self.tick();
                }
                Some(0)
            }
            WM_DPICHANGED | 0x007E /* WM_DISPLAYCHANGE */ => {
                self.tray.refresh_icon();
                None
            }
            WM_ENDSESSION => {
                if wp != 0 {
                    self.shutdown();
                }
                Some(0)
            }
            _ => None,
        }
    }

    fn shutdown(&mut self) {
        if self.stats.dirty {
            self.stats.save();
        }
        if self.settings.as_ref().map(|s| s.save_at > 0.0).unwrap_or(false) {
            let _ = self.cfg.save();
        }
        self.sound.stop_all();
        self.tray.remove();
        unsafe {
            UnregisterHotKey(self.host, HK_TOGGLE);
            UnregisterHotKey(self.host, HK_RESET);
        }
    }
}

// ------------------------------------------------------------------ procedimiento de ventana

fn deferrable(msg: u32) -> bool {
    let tbc = TASKBAR_CREATED.with(|c| c.get());
    matches!(msg, tray::WM_TRAY | WM_HOTKEY | WM_OPEN_SETTINGS | WM_CLOSE | WM_DPICHANGED) || (msg == tbc && tbc != 0)
}

fn settings_hit_test(hwnd: HWND, lp: LPARAM) -> LRESULT {
    let mut p = POINT { x: get_x_lparam(lp), y: get_y_lparam(lp) };
    unsafe {
        ScreenToClient(hwnd, &mut p);
    }
    let popup_open = APP.with(|a| a.try_borrow().ok().and_then(|g| g.as_ref().and_then(|app| app.settings.as_ref().map(|s| s.st.popup.is_some()))).unwrap_or(false));
    if popup_open {
        return HTCLIENT as LRESULT;
    }
    let s = window_scale(hwnd);
    let (w, _) = client_size(hwnd);
    let x = p.x as f32;
    let y = p.y as f32;
    if y < 0.0 {
        return HTCLIENT as LRESULT;
    }
    if x > w as f32 - 106.0 * s && y < 44.0 * s {
        return HTCLIENT as LRESULT;
    }
    let side = 236.0 * s;
    if (x >= side && y < 72.0 * s) || (x < side && y < 86.0 * s) {
        return HTCAPTION as LRESULT;
    }
    HTCLIENT as LRESULT
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let kind = window_kind(hwnd);
    match msg {
        WM_NCCALCSIZE if wp != 0 && kind == KIND_SETTINGS => return 0,
        WM_NCHITTEST if kind == KIND_OVERLAY => return HTTRANSPARENT as LRESULT,
        WM_NCHITTEST if kind == KIND_SETTINGS => return settings_hit_test(hwnd, lp),
        WM_NCHITTEST if kind == KIND_MENU => return HTCLIENT as LRESULT,
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE if kind == KIND_OVERLAY => return MA_NOACTIVATE as LRESULT,
        _ => {}
    }
    let mut result: Option<LRESULT> = None;
    let busy = APP.with(|a| match a.try_borrow_mut() {
        Ok(mut g) => {
            if let Some(app) = g.as_mut() {
                result = app.handle(hwnd, msg, wp, lp);
            }
            false
        }
        Err(_) => true,
    });
    if busy && deferrable(msg) {
        QUEUE.with(|q| q.borrow_mut().push((hwnd, msg, wp, lp)));
        return 0;
    }
    match result {
        Some(v) => v,
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn process_queue() {
    let items: Vec<(HWND, u32, WPARAM, LPARAM)> = QUEUE.with(|q| q.borrow_mut().drain(..).collect());
    for (h, m, w, l) in items {
        if unsafe { IsWindow(h) } == 0 {
            continue;
        }
        APP.with(|a| {
            if let Ok(mut g) = a.try_borrow_mut() {
                if let Some(app) = g.as_mut() {
                    app.handle(h, m, w, l);
                }
            }
        });
    }
}

// ------------------------------------------------------------------ arranque

pub fn run(args: Vec<String>) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // Una sola copia: si ya hay otra abierta, se le pide que abra los ajustes
    // (salvo si nos lanza el inicio de Windows o el .bat, que no deben abrir ventanas)
    let quiet = args.iter().any(|a| matches!(a.as_str(), "--autostart" | "--close-with-tf2" | "--cerrar-con-tf2"));
    let mutex_name = wide("Local\\RachasTF2.v3.SingleInstance");
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let cls = wide(HOST_CLASS);
        let h = unsafe { FindWindowW(cls.as_ptr(), std::ptr::null()) };
        if h != 0 && !quiet {
            unsafe {
                AllowSetForegroundWindow(u32::MAX);
                PostMessageW(h, WM_OPEN_SETTINGS, 0, 0);
            }
        }
        return;
    }
    let app = App::new(&args);
    APP.with(|a| *a.borrow_mut() = Some(app));
    let mut last_frame = util::now();
    'main: loop {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        unsafe {
            while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        process_queue();
        let (animating, wake, quit) = APP.with(|a| {
            let mut g = a.borrow_mut();
            let app = g.as_mut().unwrap();
            let (an, w) = app.tick();
            (an, w, app.quit)
        });
        if quit {
            break;
        }
        let now = util::now();
        if animating {
            unsafe {
                DwmFlush();
            }
            // por si DwmFlush vuelve enseguida: máximo ~165 fotogramas por segundo
            let el = util::now() - last_frame;
            if el < 0.006 {
                unsafe {
                    MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ((0.006 - el) * 1000.0).ceil() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
            }
        } else {
            let ms = ((wake - now) * 1000.0).clamp(1.0, 1000.0) as u32;
            unsafe {
                MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
        last_frame = util::now();
    }
    APP.with(|a| {
        if let Some(mut app) = a.borrow_mut().take() {
            app.close_menu();
            app.close_settings();
            app.shutdown();
            app.overlay.hide();
            unsafe {
                DestroyWindow(app.overlay.hwnd);
                DestroyWindow(app.host);
            }
        }
    });
    unsafe {
        CloseHandle(mutex);
    }
    util::log("Cerrado");
}
