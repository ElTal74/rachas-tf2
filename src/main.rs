// Rachas TF2 — contador de rachas de kills para Team Fortress 2.
// Lee tf/console.log (TF2 abierto con -condebug): no toca el juego, es seguro con VAC.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]

mod app;
mod classes;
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
    if let Some(dir) = arg_after(&args, "--promo") {
        promo(Path::new(&dir), &args);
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
    // Sin hora real: cada aviso del killfeed cuenta como 1,2 segundos (para probar el fin de ronda)
    let step = arg_after(args, "--seconds-per-kill").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.2);
    let mut lines = 0;
    for line in text.lines() {
        lines += 1;
        if line.contains(" killed ") || line.ends_with(" died.") || line.ends_with(" suicided.") {
            t.clock += step;
        }
        t.process_line(line);
        for e in t.events.drain(..) {
            println!(
                "  {:?} racha={} perdida={} max_sube={} clase={:?} descontadas={}/{}   | MAX {} ACTUAL {} TOTAL {} MUERTES {}",
                e.kind,
                e.streak,
                e.lost,
                e.best_up,
                e.class.map(|c| classes::IDS[c as usize]),
                e.kills_removed,
                e.deaths_removed,
                t.best,
                t.current,
                t.total,
                t.deaths
            );
        }
    }
    println!("Líneas: {}", lines);
    println!("Final: MAX {} · ACTUAL {} · TOTAL {} · MUERTES {} · en partida {} · mapa {}", t.best, t.current, t.total, t.deaths, t.in_match, t.map_name);
    println!("Clase: {:?} · mejores por clase: {:?}", t.shown_class().map(|c| classes::IDS[c as usize]), t.class_best);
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
        let mut stats = config::Stats { best_ever: 23, best_ever_date: "2026-12-12".into(), best_ever_map: "cp_badlands".into(), matches: 148, kills: 3921, deaths: 2210, ..Default::default() };
        // récords de ejemplo por clase
        for (i, (v, m)) in [(9, "koth_harvest"), (11, "pl_upward"), (7, "cp_process"), (13, "pl_badwater"), (23, "cp_badlands"), (16, "pl_borneo"), (4, "koth_viaduct"), (12, "cp_gullywash"), (18, "pl_swiftwater")].iter().enumerate() {
            stats.classes[i] = config::ClassRec { best: *v, date: "2026-12-12".into(), map: m.to_string() };
        }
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
        // --tall: ventana muy alta para ver la página entera (revisión)
        let ph = if args.iter().any(|a| a == "--tall") { h * 4 } else { h };
        let pages = ["general", "counter", "style", "position", "animations", "tremble", "sounds", "behavior", "about"];
        for (i, name) in pages.iter().enumerate() {
            let mut st = settings::Settings::new(0, &cfg, i, scale);
            st.reset_demo();
            for _ in 0..4 {
                st.frame(&ctx, w, ph);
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
        let rec = overlay::Records { ever: 23, class: stats.class_bests() };
        let fr = an.build(&cfg, &tr, &labels, &rec, util::now(), lay.cap);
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

/// Fotogramas del contador animado (fondo transparente) para el vídeo promocional.
/// Cada clip va a su carpeta con 0000.png, 0001.png... a 30 fps y un events.txt con los tiempos.
fn promo(dir: &Path, args: &[String]) {
    let code = arg_after(args, "--lang").unwrap_or_else(|| "es".into());
    let k: f32 = arg_after(args, "--k").and_then(|v| v.parse().ok()).unwrap_or(1.3);
    let only = arg_after(args, "--only");
    let (w, h): (u32, u32) = ((1100.0 * k) as u32, (560.0 * k) as u32);
    let _ = std::fs::create_dir_all(dir);
    if only.is_none() {
        // fondos: horizontal y una tira ancha para recortar el vertical sin deformar
        save_png(&settings::draw_scene(1920, 1080), &dir.join("scene_h.png"));
        save_png(&settings::draw_scene(3414, 1920), &dir.join("scene_v.png"));
    }
    let fps = 30.0;
    let steam = locate::find_steam_path();
    let tf = locate::find_tf_dir("", steam.as_deref()).map(|(d, _)| d);
    let lang = i18n::Lang::new(&code);
    let base = config::Config::default();

    struct Clip {
        name: &'static str,
        cfg: config::Config,
        demo: (u32, u32, u32, u32),
        class: u8,
        class_rec: u32,
        dur: f64,
        events: Vec<(f64, &'static str)>,
    }
    let mut clips: Vec<Clip> = Vec::new();
    let mut c = base.clone();
    c.position = "bottom-left".into();
    c.align = "left".into();
    c.margin_x = 60.0;
    c.margin_y = 60.0;
    c.show_class_record = true;
    // racha: 10 kills seguidas, temblor cerca del máximo, récord con chispas y récord de clase
    let mut ev = Vec::new();
    for i in 0..10 {
        ev.push((0.5 + i as f64 * 0.5, "kill"));
    }
    clips.push(Clip { name: "streak", cfg: c.clone(), demo: (7, 0, 12, 3), class: 4, class_rec: 9, dur: 6.5, events: ev });
    // fin de ronda: las kills no cuentan y el número se apaga
    clips.push(Clip {
        name: "humiliation",
        cfg: c.clone(),
        demo: (9, 9, 20, 3),
        class: 4,
        class_rec: 12,
        dur: 4.0,
        events: vec![(0.5, "humil"), (1.0, "ignored"), (1.5, "ignored"), (2.0, "ignored"), (2.5, "ignored")],
    });
    // estilos
    let mut s1 = c.clone();
    s1.panel = true;
    s1.panel_opacity = 55.0;
    s1.number_glow = true;
    s1.heat = true;
    s1.heat_max = 12.0;
    clips.push(Clip { name: "style1", cfg: s1, demo: (14, 11, 30, 4), class: 1, class_rec: 16, dur: 2.0, events: vec![(0.3, "kill")] });
    let mut s2 = c.clone();
    s2.slant = 12.0;
    s2.per_line_colors = true;
    s2.number_gradient = true;
    s2.number_color2 = util::Rgb(0xFF, 0x8C, 0x2E);
    s2.kill_style = "jump".into();
    s2.kill_sparks = true;
    clips.push(Clip { name: "style2", cfg: s2, demo: (9, 4, 18, 6), class: 8, class_rec: 11, dur: 2.0, events: vec![(0.3, "kill")] });
    let mut s3 = c.clone();
    s3.rainbow_record = true;
    s3.glow_size = 140.0;
    clips.push(Clip { name: "style3", cfg: s3, demo: (6, 8, 25, 2), class: 7, class_rec: 12, dur: 2.0, events: vec![(0.3, "kill")] });
    let mut s4 = c.clone();
    s4.font = "tf2secondary".into();
    s4.label_size = 70.0;
    s4.letter_spacing = 6.0;
    s4.panel = true;
    s4.panel_color = util::Rgb(0x1A, 0x10, 0x30);
    s4.panel_opacity = 70.0;
    s4.panel_radius = 60.0;
    s4.text_color = util::Rgb(0xC9, 0xB8, 0xFF);
    s4.number_color = util::Rgb(0xFF, 0xFF, 0xFF);
    s4.kill_style = "bounce".into();
    clips.push(Clip { name: "style4", cfg: s4, demo: (12, 6, 21, 5), class: 2, class_rec: 15, dur: 2.0, events: vec![(0.3, "kill")] });
    // foto fija para la miniatura: récord recién batido
    let mut th = c.clone();
    th.record_sparks = true;
    th.show_class_record = true;
    clips.push(Clip { name: "thumb", cfg: th, demo: (23, 23, 40, 2), class: 8, class_rec: 23, dur: 1.0, events: vec![(0.05, "kill")] });

    for clip in &clips {
        if only.as_deref().map_or(false, |o| !o.split(',').any(|x| x == clip.name)) {
            continue;
        }
        let out = dir.join(clip.name);
        let _ = std::fs::create_dir_all(&out);
        let (ofont, _) = font::overlay_fontset(&clip.cfg.font, "", tf.as_deref(), lang.code);
        let labels = overlay::Labels::from(&clip.cfg, &lang);
        let mut tr = tracker::Tracker::default();
        tr.set_demo(clip.demo.0, clip.demo.1, clip.demo.2, clip.demo.3);
        tr.class = Some(clip.class);
        tr.last_class = Some(clip.class);
        tr.class_best = [0; classes::COUNT];
        let mut rec = overlay::Records { ever: 23, class: [0; classes::COUNT] };
        rec.class[clip.class as usize] = clip.class_rec;
        let mut an = overlay::Animator::default();
        let t0 = 5000.0;
        an.last_event_at = t0;
        let frames = (clip.dur * fps).round() as usize;
        let mut done = vec![false; clip.events.len()];
        let mut log = String::new();
        for f in 0..frames {
            let rel = f as f64 / fps;
            let now = t0 + rel;
            for (i, (at, kind)) in clip.events.iter().enumerate() {
                if !done[i] && *at <= rel + 1e-9 {
                    done[i] = true;
                    match *kind {
                        "kill" => tr.manual_kill(),
                        "death" => tr.manual_death(),
                        "ignored" => tr.demo_ignored_kill(),
                        "humil" => tr.demo_humiliation(now + 10.0),
                        _ => {}
                    }
                    for e in tr.events.drain(..) {
                        an.on_event(&e, now);
                        let _ = std::fmt::Write::write_fmt(&mut log, format_args!("{:.3} {:?} {}\n", at, e.kind, e.streak));
                    }
                }
            }
            let mut lay = overlay::Layout::from(&clip.cfg, k);
            let fr = an.build(&clip.cfg, &tr, &labels, &rec, now, lay.cap);
            lay.global_offset = fr.global_offset;
            let mut canvas = gfx::Canvas::new(w, h);
            if let Some((pm, ox, oy)) = overlay::render(&ofont, &fr.lines, &lay, w as f32, h as f32) {
                canvas.draw_pixmap(&pm, ox, oy, fr.alpha);
            }
            save_png(&canvas.pm, &out.join(format!("{:04}.png", f)));
        }
        let _ = std::fs::write(out.join("events.txt"), log);
        println!("{}: {} fotogramas", clip.name, frames);
    }
}
