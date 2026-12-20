// Rachas TF2 — contador de rachas de kills para Team Fortress 2.
// Lee tf/console.log (TF2 abierto con -condebug): no toca el juego, es seguro con VAC.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]

mod app;
mod config;
mod font;
mod gfx;
mod i18n;
mod icons;
mod locate;
mod overlay;
mod settings;
mod sound;
mod sys;
mod theme;
mod tracker;
mod tray;
mod ui;
mod util;

use std::path::{Path, PathBuf};

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(p) = arg_after(&args, "--generate-icon") {
        match icons::write_ico(Path::new(&p)) {
            Ok(_) => println!("Icono creado: {}", p),
            Err(e) => println!("Error: {}", e),
        }
        return;
    }
    if let Some(p) = arg_after(&args, "--test-log") {
        test_log(&p, &args);
        return;
    }
    if args.iter().any(|a| a == "--check-lang") {
        check_lang();
        return;
    }
    if let Some(dir) = arg_after(&args, "--screenshots") {
        screenshots(Path::new(&dir), &args);
        return;
    }
    app::run(args);
}

/// Pasa un console.log por el contador y muestra lo que detecta (para pruebas).
fn test_log(path: &str, args: &[String]) {
    let text = match std::fs::read(path) {
        Ok(b) => util::decode_text(&b),
        Err(e) => {
            println!("No se pudo leer {}: {}", path, e);
            return;
        }
    };
    let names: Vec<String> = match arg_after(args, "--names") {
        Some(n) => n.split(',').map(|s| s.trim().to_string()).collect(),
        None => {
            let steam = locate::find_steam_path();
            let tf = locate::find_tf_dir("", steam.as_deref()).map(|(d, _)| d);
            locate::find_player_names("", steam.as_deref(), tf.as_deref()).0
        }
    };
    println!("Nombres: {:?}", names);
    let mut t = tracker::Tracker::default();
    t.set_names(&names);
    t.set_building_words("sentry,dispenser,teleporter,obj_,building");
    let mut lines = 0;
    for line in text.lines() {
        lines += 1;
        t.process_line(line);
        for e in t.events.drain(..) {
            println!("  {:?} racha={} perdida={} max_sube={}   | MAX {} ACTUAL {} TOTAL {} MUERTES {}", e.kind, e.streak, e.lost, e.best_up, t.best, t.current, t.total, t.deaths);
        }
    }
    println!("Líneas: {}", lines);
    println!("Final: MAX {} · ACTUAL {} · TOTAL {} · MUERTES {} · en partida {} · mapa {}", t.best, t.current, t.total, t.deaths, t.in_match, t.map_name);
    println!("Últimos eventos:");
    for r in &t.recent {
        println!("  {} {:?} {} {}", r.time, r.kind, r.text, r.n);
    }
}

/// Comprueba que todos los idiomas tienen las mismas claves que el inglés.
fn check_lang() {
    let en = i18n::parse(i18n::source("en"));
    let mut ok = true;
    for (code, name) in i18n::LANGS.iter() {
        let m = i18n::parse(i18n::source(code));
        let mut missing: Vec<&&str> = en.keys().filter(|k| !m.contains_key(*k)).collect();
        let mut extra: Vec<&&str> = m.keys().filter(|k| !en.contains_key(*k)).collect();
        missing.sort();
        extra.sort();
        if !missing.is_empty() || !extra.is_empty() {
            ok = false;
        }
        println!("{} ({}): {} claves, faltan {}, sobran {}", code, name, m.len(), missing.len(), extra.len());
        for k in missing {
            println!("    falta: {}", k);
        }
        for k in extra {
            println!("    sobra: {}", k);
        }
    }
    println!("{}", if ok { "OK" } else { "HAY DIFERENCIAS" });
}

/// Genera las imágenes de la página web con la propia app (sin abrir ventanas).
fn screenshots(dir: &Path, args: &[String]) {
    let _ = std::fs::create_dir_all(dir);
    unsafe {
        sys::SetProcessDpiAwarenessContext(sys::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let scale: f32 = arg_after(args, "--scale").and_then(|s| s.parse().ok()).unwrap_or(1.25);
    let langs: Vec<String> = arg_after(args, "--langs").map(|s| s.split(',').map(|x| x.to_string()).collect()).unwrap_or_else(|| vec!["en".into(), "es".into()]);
    let steam = locate::find_steam_path();
    let tf = locate::find_tf_dir("", steam.as_deref()).map(|(d, _)| d);
    for code in &langs {
        let out = dir.join(code);
        let _ = std::fs::create_dir_all(&out);
        let mut cfg = config::Config::default();
        cfg.language = code.clone();
        cfg.ui_animations = false;
        cfg.sounds = true;
        let lang = i18n::Lang::new(code);
        let fonts = font::UiFonts::load(lang.code, locate::find_game_font("tf2build.ttf", tf.as_deref()));
        let (ofont, odesc) = font::overlay_fontset(&cfg.font, "", tf.as_deref(), lang.code);
        let labels = overlay::Labels::from(&cfg, &lang);
        let stats = config::Stats { best_ever: 23, best_ever_date: "2026-12-12".into(), best_ever_map: "cp_badlands".into(), matches: 148, kills: 3921, deaths: 2210, dirty: false };
        let status = settings::Status {
            tf2_running: true,
            tf_dir: "D:\\Steam\\steamapps\\common\\Team Fortress 2\\tf".into(),
            tf_how: "steam".into(),
            log_path: "console.log".into(),
            log_exists: true,
            log_size: 734_003,
            log_age: Some(1.0),
            names: vec!["Heavy Weapons Guy".into()],
            names_source: "Steam".into(),
            font_desc: app::short_font_desc(&odesc),
            sounds_loaded: 4,
            sound_error: String::new(),
            recent: vec![
                format!("21:04:12   {}", lang.tf("recent.new_match", &["cp_badlands"])),
                format!("21:05:40   {}", lang.tf("recent.kill", &["Scout (scattergun)", "1"])),
                format!("21:06:02   {}", lang.tf("recent.kill", &["Pyro (flamethrower)", "2"])),
                format!("21:07:15   {}", lang.tf("recent.death", &["Sniper", "2"])),
            ],
            in_match: true,
            map: "cp_badlands".into(),
            current: 5,
            best: 7,
            total: 12,
            deaths: 3,
        };
        let ctx = settings::Ctx { fonts: &fonts, lang: &lang, overlay_font: &ofont, labels: &labels, stats: &stats, status: &status, win11: true };
        let (w, h) = settings::window_size(scale);
        let pages = ["general", "counter", "style", "position", "animations", "tremble", "sounds", "behavior", "about"];
        for (i, name) in pages.iter().enumerate() {
            let mut st = settings::Settings::new(0, &cfg, i, scale);
            st.reset_demo();
            for _ in 0..4 {
                st.frame(&ctx, w, h);
            }
            save_png(st.canvas_pixmap(), &out.join(format!("settings-{}.png", name)));
        }
        // los temas (página General)
        for th in theme::IDS.iter() {
            let mut c2 = cfg.clone();
            c2.theme = th.to_string();
            let mut st = settings::Settings::new(0, &c2, 2, scale);
            st.reset_demo();
            for _ in 0..4 {
                st.frame(&ctx, w, h);
            }
            save_png(st.canvas_pixmap(), &out.join(format!("theme-{}.png", th)));
        }
        // menú de la bandeja sobre un fondo desenfocado
        for th in ["glass", "dracula", "light"] {
            let t = theme::get(th);
            let ms = scale;
            let mw = (304.0 * ms) as u32;
            let mh = tray::menu_height(ms) as u32;
            let mut bd = settings::draw_scene(mw, mh);
            gfx::blur(&mut bd, 22.0 * ms);
            let mut m = tray::TrayMenu::offscreen(ms, if t.glass { Some(bd) } else { None });
            m.hover_item(4);
            let mctx = tray::MenuCtx {
                fonts: &fonts,
                lang: &lang,
                theme: &t,
                current: 5,
                best: 7,
                total: 12,
                best_ever: 23,
                status: format!("{} · cp_badlands", lang.t("tray.in_match")),
                status_ok: true,
                visible: true,
                preview: false,
                sounds: true,
                animations: false,
            };
            for _ in 0..3 {
                m.frame(&mctx);
            }
            save_png(m.pixmap(), &out.join(format!("menu-{}.png", th)));
        }
        // contador sobre la escena de ejemplo (imagen principal)
        let (sw, sh) = (1600u32, 900u32);
        let mut scene = gfx::Canvas::new(sw, sh);
        scene.draw_pixmap(&settings::draw_scene(sw, sh), 0, 0, 1.0);
        let mut tr = tracker::Tracker::default();
        tr.set_demo(7, 5, 12, 3);
        let mut an = overlay::Animator::default();
        let k = sh as f32 / 1080.0 * 1.25;
        let mut lay = overlay::Layout::from(&cfg, k);
        let fr = an.build(&cfg, &tr, &labels, 23, util::now(), lay.cap);
        lay.global_offset = fr.global_offset;
        if let Some((pm, ox, oy)) = overlay::render(&ofont, &fr.lines, &lay, sw as f32, sh as f32) {
            scene.draw_pixmap(&pm, ox, oy, 1.0);
        }
        save_png(&scene.pm, &out.join("overlay.png"));
        println!("{}: listo", code);
    }
    // icono
    save_png(&icons::app_icon_pixmap(256), &dir.join("icon-256.png"));
    save_png(&icons::app_icon_pixmap(64), &dir.join("icon-64.png"));
    println!("Capturas en {}", dir.display());
}

fn save_png(pm: &tiny_skia::Pixmap, path: &PathBuf) {
    if let Err(e) = pm.save_png(path) {
        println!("Error guardando {}: {}", path.display(), e);
    }
}
