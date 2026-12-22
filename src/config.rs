// Ajustes del contador (config.ini) y estadísticas guardadas (stats.ini).
use crate::util::{self, parse_ini, Rgb};
use std::fmt::Write as _;
use std::path::PathBuf;

pub const POSITIONS: [&str; 9] = [
    "top-left", "top-center", "top-right", "middle-left", "middle-center", "middle-right", "bottom-left", "bottom-center", "bottom-right",
];

pub const FONTS: [&str; 9] = ["tf2build", "tf2secondary", "tf2", "tf2professor", "impact", "arialblack", "segoeblack", "bahnschrift", "file"];

pub const TREMBLE_PARTS: [&str; 3] = ["number", "line", "all"];
pub const ALIGNS: [&str; 4] = ["auto", "left", "center", "right"];
pub const KILL_STYLES: [&str; 3] = ["pop", "bounce", "jump"];
pub const ROLL_STYLES: [&str; 3] = ["up", "down", "fade"];

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    // Aplicación
    pub language: String,
    pub theme: String,
    pub ui_scale: f32,
    pub ui_animations: bool,
    pub system_backdrop: bool,
    pub start_with_windows: bool,
    pub close_with_tf2: bool,
    pub notifications: bool,
    // Jugador
    pub player_name: String,
    pub tf2_path: String,
    // Líneas
    pub label_max: String,
    pub label_current: String,
    pub label_total: String,
    pub label_deaths: String,
    pub label_kd: String,
    pub label_record: String,
    pub label_class_record: String,
    pub show_max: bool,
    pub show_current: bool,
    pub show_total: bool,
    pub show_deaths: bool,
    pub show_kd: bool,
    pub show_record: bool,
    pub show_class_record: bool,
    pub colon: bool,
    pub current_on_top: bool,
    pub uppercase: bool,
    // Estilo
    pub font: String,
    pub font_file: String,
    pub size: f32,
    pub letter_spacing: f32,
    pub label_size: f32,
    pub slant: f32,
    pub align: String,
    pub text_color: Rgb,
    pub number_color: Rgb,
    pub number_gradient: bool,
    pub number_color2: Rgb,
    pub outline_color: Rgb,
    pub outline: f32,
    pub shadow: bool,
    pub shadow_opacity: f32,
    pub shadow_distance: f32,
    pub shadow_blur: f32,
    pub opacity: f32,
    pub per_line_colors: bool,
    pub best_color: Rgb,
    pub current_color: Rgb,
    pub extra_color: Rgb,
    pub heat: bool,
    pub heat_color: Rgb,
    pub heat_max: f32,
    pub number_glow: bool,
    pub glow_color: Rgb,
    pub glow_size: f32,
    pub glow_strength: f32,
    pub panel: bool,
    pub panel_color: Rgb,
    pub panel_opacity: f32,
    pub panel_radius: f32,
    pub panel_padding: f32,
    // Posición y visibilidad
    pub position: String,
    pub margin_x: f32,
    pub margin_y: f32,
    pub line_spacing: f32,
    pub number_gap: f32,
    pub only_in_match: bool,
    pub only_when_focused: bool,
    pub idle_fade: bool,
    pub idle_seconds: f32,
    pub idle_opacity: f32,
    // Animaciones
    pub anim_speed: f32,
    pub kill_pop: bool,
    pub kill_flash: bool,
    pub pop_size: f32,
    pub kill_color: Rgb,
    pub record_pop: bool,
    pub record_flash: bool,
    pub record_glow: bool,
    pub record_color: Rgb,
    pub death_flash: bool,
    pub death_shake: bool,
    pub death_color: Rgb,
    pub team_flash: bool,
    pub team_color: Rgb,
    pub number_roll: bool,
    pub kill_style: String,
    pub roll_style: String,
    pub fade_in: bool,
    pub kill_sparks: bool,
    pub record_sparks: bool,
    pub rainbow_record: bool,
    pub pulse_speed: f32,
    pub shake_amount: f32,
    pub humiliation_tint: bool,
    pub humiliation_color: Rgb,
    // Temblor
    pub tremble: bool,
    pub tremble_distance: f32,
    pub tremble_min_best: f32,
    pub tremble_intensity: f32,
    pub tremble_speed: f32,
    pub tremble_part: String,
    pub tremble_rotate: bool,
    pub tremble_tint: bool,
    pub tremble_color: Rgb,
    // Sonidos
    pub sounds: bool,
    pub master_volume: f32,
    pub sound_kill: String,
    pub vol_kill: f32,
    pub sound_record: String,
    pub vol_record: f32,
    pub sound_milestone: String,
    pub vol_milestone: f32,
    pub milestone_every: f32,
    pub sound_death: String,
    pub vol_death: f32,
    pub death_sound_min: f32,
    pub sound_team: String,
    pub vol_team: f32,
    // Comportamiento
    pub reset_on_team_change: bool,
    pub record_every_kill: bool,
    pub record_min_prev: f32,
    pub count_suicides: bool,
    pub building_words: String,
    pub ignore_humiliation: bool,
    pub protect_humiliation_death: bool,
    pub humiliation_seconds: f32,
    pub humiliation_crits: f32,
    pub ignore_warmup: bool,
    pub warmup_seconds: f32,
    pub setup_seconds: f32,
    pub hotkeys: bool,
    pub hotkey_toggle: String,
    pub hotkey_reset: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: "auto".into(),
            theme: "glass".into(),
            ui_scale: 100.0,
            ui_animations: true,
            system_backdrop: true,
            start_with_windows: false,
            close_with_tf2: true,
            notifications: true,
            player_name: String::new(),
            tf2_path: String::new(),
            label_max: String::new(),
            label_current: String::new(),
            label_total: String::new(),
            label_deaths: String::new(),
            label_kd: String::new(),
            label_record: String::new(),
            label_class_record: String::new(),
            show_max: true,
            show_current: true,
            show_total: false,
            show_deaths: false,
            show_kd: false,
            show_record: false,
            show_class_record: true,
            colon: true,
            current_on_top: false,
            uppercase: true,
            font: "tf2build".into(),
            font_file: String::new(),
            size: 100.0,
            letter_spacing: 0.0,
            label_size: 100.0,
            slant: 0.0,
            align: "auto".into(),
            text_color: Rgb(255, 255, 255),
            number_color: Rgb(255, 255, 255),
            number_gradient: false,
            number_color2: Rgb(0xFF, 0xC8, 0x5A),
            outline_color: Rgb(0, 0, 0),
            outline: 100.0,
            shadow: true,
            shadow_opacity: 55.0,
            shadow_distance: 100.0,
            shadow_blur: 0.0,
            opacity: 100.0,
            per_line_colors: false,
            best_color: Rgb(0xFF, 0xD8, 0x6E),
            current_color: Rgb(255, 255, 255),
            extra_color: Rgb(0xC8, 0xD2, 0xDC),
            heat: false,
            heat_color: Rgb(0xFF, 0x4A, 0x2A),
            heat_max: 10.0,
            number_glow: false,
            glow_color: Rgb(0xFF, 0xCE, 0x3A),
            glow_size: 100.0,
            glow_strength: 100.0,
            panel: false,
            panel_color: Rgb(0x0B, 0x0D, 0x12),
            panel_opacity: 45.0,
            panel_radius: 30.0,
            panel_padding: 40.0,
            position: "bottom-left".into(),
            margin_x: 25.0,
            margin_y: 22.0,
            line_spacing: 140.0,
            number_gap: 42.0,
            only_in_match: true,
            only_when_focused: true,
            idle_fade: false,
            idle_seconds: 8.0,
            idle_opacity: 35.0,
            anim_speed: 100.0,
            kill_pop: true,
            kill_flash: true,
            pop_size: 140.0,
            kill_color: Rgb(0xFF, 0xCE, 0x3A),
            record_pop: true,
            record_flash: true,
            record_glow: true,
            record_color: Rgb(0xFF, 0xCE, 0x3A),
            death_flash: true,
            death_shake: true,
            death_color: Rgb(0xFF, 0x48, 0x40),
            team_flash: true,
            team_color: Rgb(0x6E, 0xC8, 0xFF),
            number_roll: true,
            kill_style: "pop".into(),
            roll_style: "up".into(),
            fade_in: true,
            kill_sparks: false,
            record_sparks: true,
            rainbow_record: false,
            pulse_speed: 100.0,
            shake_amount: 100.0,
            humiliation_tint: true,
            humiliation_color: Rgb(0x9A, 0xA3, 0xAD),
            tremble: true,
            tremble_distance: 2.0,
            tremble_min_best: 3.0,
            tremble_intensity: 100.0,
            tremble_speed: 100.0,
            tremble_part: "number".into(),
            tremble_rotate: true,
            tremble_tint: true,
            tremble_color: Rgb(0xFF, 0x8C, 0x2E),
            sounds: true,
            master_volume: 80.0,
            sound_kill: "tf2:sound/ui/killsound.wav".into(),
            vol_kill: 100.0,
            sound_record: "tf2:sound/misc/killstreak.wav".into(),
            vol_record: 100.0,
            sound_milestone: String::new(),
            vol_milestone: 100.0,
            milestone_every: 5.0,
            sound_death: "tf2:sound/ui/chime_rd_2base_neg.wav".into(),
            vol_death: 100.0,
            death_sound_min: 0.0,
            sound_team: "tf2:sound/ui/system_message_alert.wav".into(),
            vol_team: 100.0,
            reset_on_team_change: true,
            record_every_kill: false,
            record_min_prev: 1.0,
            count_suicides: true,
            building_words: "sentry,dispenser,teleport,sapper,centinela,dispensador,zapador,sentinela,fornecedor".into(),
            ignore_humiliation: true,
            protect_humiliation_death: true,
            humiliation_seconds: 15.0,
            humiliation_crits: 3.0,
            ignore_warmup: true,
            warmup_seconds: 40.0,
            setup_seconds: 60.0,
            hotkeys: false,
            hotkey_toggle: "Ctrl+Shift+F9".into(),
            hotkey_reset: "Ctrl+Shift+F10".into(),
        }
    }
}

fn b(v: &str, def: bool) -> bool {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "si" | "sí" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => def,
    }
}

fn n(v: &str, def: f32, min: f32, max: f32) -> f32 {
    match v.trim().replace(',', ".").parse::<f32>() {
        Ok(x) if x.is_finite() => x.clamp(min, max),
        _ => def,
    }
}

fn c(v: &str, def: Rgb) -> Rgb {
    Rgb::parse(v).unwrap_or(def)
}

fn sound_id(v: &str) -> String {
    let v = v.trim();
    match v.to_ascii_lowercase().as_str() {
        "synth:moneda" => "synth:coin".into(),
        "synth:fanfarria" => "synth:fanfare".into(),
        "synth:golpe" => "synth:thud".into(),
        "synth:cambio" => "synth:swap".into(),
        _ => v.to_string(),
    }
}

pub fn normalize_position(v: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    let m = match v.as_str() {
        "abajo-izquierda" => "bottom-left",
        "abajo-centro" => "bottom-center",
        "abajo-derecha" => "bottom-right",
        "centro-izquierda" => "middle-left",
        "centro" | "centro-centro" => "middle-center",
        "centro-derecha" => "middle-right",
        "arriba-izquierda" => "top-left",
        "arriba-centro" => "top-center",
        "arriba-derecha" => "top-right",
        x if POSITIONS.contains(&x) => x,
        _ => "bottom-left",
    };
    m.to_string()
}

fn normalize_font(v: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    if v == "archivo" {
        return "file".into();
    }
    if FONTS.contains(&v.as_str()) {
        v
    } else {
        "tf2build".into()
    }
}

fn normalize_part(v: &str) -> String {
    match v.trim().to_ascii_lowercase().as_str() {
        "numero" | "número" | "number" => "number".into(),
        "linea" | "línea" | "line" => "line".into(),
        "todo" | "all" => "all".into(),
        _ => "number".into(),
    }
}

fn one_of(v: &str, list: &[&str], def: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    if list.contains(&v.as_str()) {
        v
    } else {
        def.to_string()
    }
}

/// Las etiquetas por defecto de la versión 2 se convierten en "automático" (según idioma).
fn label(v: &str, old_default: &str) -> String {
    let t = v.trim();
    if t.eq_ignore_ascii_case(old_default) || t == "MAXIMO" {
        String::new()
    } else {
        t.to_string()
    }
}

impl Config {
    pub fn path() -> PathBuf {
        util::base_dir().join("config.ini")
    }

    /// Carga config.ini (de esta versión o de la 2.x, que se convierte sola).
    pub fn load() -> (Config, bool) {
        let mut cfg = Config::default();
        let text = match util::read_text_lossy(&Self::path()) {
            Some(t) => t,
            None => return (cfg, true),
        };
        let pairs = parse_ini(&text);
        let mut version = 0;
        let mut has_font_key = false;
        let mut old_file = String::new();
        for (k, v) in &pairs {
            if k == "configversion" {
                version = v.parse().unwrap_or(0);
            }
            if k == "versionconfig" {
                version = version.max(v.parse().unwrap_or(0));
            }
            if k == "font" || k == "fuente" {
                has_font_key = true;
            }
        }
        for (k, v) in &pairs {
            let v = v.as_str();
            match k.as_str() {
                "language" => cfg.language = v.trim().to_string(),
                "theme" => cfg.theme = v.trim().to_ascii_lowercase(),
                "interfacescale" => cfg.ui_scale = n(v, 100.0, 80.0, 150.0),
                "interfaceanimations" => cfg.ui_animations = b(v, true),
                "windowsglass" => cfg.system_backdrop = b(v, true),
                "startwithwindows" => cfg.start_with_windows = b(v, false),
                "closewithtf2" | "cerrarcontf2" => cfg.close_with_tf2 = b(v, true),
                "notifications" => cfg.notifications = b(v, true),
                "playername" | "nombrejugador" => cfg.player_name = v.trim().to_string(),
                "tf2path" | "rutatf2" => cfg.tf2_path = v.trim().to_string(),
                "labelbest" => cfg.label_max = v.trim().to_string(),
                "labelcurrent" => cfg.label_current = v.trim().to_string(),
                "labeltotal" => cfg.label_total = v.trim().to_string(),
                "labeldeaths" => cfg.label_deaths = v.trim().to_string(),
                "labelkd" => cfg.label_kd = v.trim().to_string(),
                "labelrecord" => cfg.label_record = v.trim().to_string(),
                "labelclassrecord" => cfg.label_class_record = v.trim().to_string(),
                "showclassrecord" => cfg.show_class_record = b(v, true),
                "labelsize" => cfg.label_size = n(v, 100.0, 40.0, 200.0),
                "slant" => cfg.slant = n(v, 0.0, -20.0, 30.0),
                "align" => cfg.align = one_of(v, &ALIGNS, "auto"),
                "perlinecolors" => cfg.per_line_colors = b(v, false),
                "bestcolor" => cfg.best_color = c(v, cfg.best_color),
                "currentcolor" => cfg.current_color = c(v, cfg.current_color),
                "extracolor" => cfg.extra_color = c(v, cfg.extra_color),
                "heat" => cfg.heat = b(v, false),
                "heatcolor" => cfg.heat_color = c(v, cfg.heat_color),
                "heatmax" => cfg.heat_max = n(v, 10.0, 2.0, 50.0).round(),
                "numberglow" => cfg.number_glow = b(v, false),
                "glowcolor" => cfg.glow_color = c(v, cfg.glow_color),
                "glowsize" => cfg.glow_size = n(v, 100.0, 25.0, 300.0),
                "glowstrength" => cfg.glow_strength = n(v, 100.0, 10.0, 200.0),
                "panel" => cfg.panel = b(v, false),
                "panelcolor" => cfg.panel_color = c(v, cfg.panel_color),
                "panelopacity" => cfg.panel_opacity = n(v, 45.0, 0.0, 100.0),
                "panelradius" => cfg.panel_radius = n(v, 30.0, 0.0, 100.0),
                "panelpadding" => cfg.panel_padding = n(v, 40.0, 0.0, 150.0),
                "killstyle" => cfg.kill_style = one_of(v, &KILL_STYLES, "pop"),
                "rollstyle" => cfg.roll_style = one_of(v, &ROLL_STYLES, "up"),
                "fadein" => cfg.fade_in = b(v, true),
                "killsparks" => cfg.kill_sparks = b(v, false),
                "recordsparks" => cfg.record_sparks = b(v, true),
                "rainbowrecord" => cfg.rainbow_record = b(v, false),
                "pulsespeed" => cfg.pulse_speed = n(v, 100.0, 25.0, 300.0),
                "shakeamount" => cfg.shake_amount = n(v, 100.0, 25.0, 300.0),
                "humiliationtint" => cfg.humiliation_tint = b(v, true),
                "humiliationcolor" => cfg.humiliation_color = c(v, cfg.humiliation_color),
                "ignorehumiliation" => cfg.ignore_humiliation = b(v, true),
                "protecthumiliationdeath" => cfg.protect_humiliation_death = b(v, true),
                "humiliationseconds" => cfg.humiliation_seconds = n(v, 15.0, 5.0, 30.0).round(),
                "humiliationcrits" => cfg.humiliation_crits = n(v, 3.0, 2.0, 6.0).round(),
                "ignorewarmup" => cfg.ignore_warmup = b(v, true),
                "warmupseconds" => cfg.warmup_seconds = n(v, 40.0, 0.0, 120.0).round(),
                "setupseconds" => cfg.setup_seconds = n(v, 60.0, 0.0, 120.0).round(),
                "textomaximo" => cfg.label_max = label(v, "MÁXIMO"),
                "textoactual" => cfg.label_current = label(v, "ACTUAL"),
                "textototal" => cfg.label_total = label(v, "TOTAL"),
                "textomuertes" => cfg.label_deaths = label(v, "MUERTES"),
                "showbest" | "mostrarmaximo" => cfg.show_max = b(v, true),
                "showcurrent" | "mostraractual" => cfg.show_current = b(v, true),
                "showtotal" | "mostrartotal" => cfg.show_total = b(v, false),
                "showdeaths" | "mostrarmuertes" => cfg.show_deaths = b(v, false),
                "showkd" => cfg.show_kd = b(v, false),
                "showrecord" => cfg.show_record = b(v, false),
                "colon" | "dospuntos" => cfg.colon = b(v, true),
                "currentontop" | "actualarriba" => cfg.current_on_top = b(v, false),
                "uppercase" => cfg.uppercase = b(v, true),
                "font" | "fuente" => cfg.font = normalize_font(v),
                "fontfile" | "archivofuente" => {
                    cfg.font_file = v.trim().to_string();
                    old_file = cfg.font_file.clone();
                }
                "size" | "tamano" | "tamaño" => cfg.size = n(v, 100.0, 30.0, 300.0),
                "letterspacing" => cfg.letter_spacing = n(v, 0.0, -20.0, 60.0),
                "textcolor" | "colortexto" => cfg.text_color = c(v, cfg.text_color),
                "numbercolor" | "colornumeros" => cfg.number_color = c(v, cfg.number_color),
                "numbergradient" => cfg.number_gradient = b(v, false),
                "numbercolor2" => cfg.number_color2 = c(v, cfg.number_color2),
                "outlinecolor" | "colorborde" => cfg.outline_color = c(v, cfg.outline_color),
                "outline" | "grosorborde" => cfg.outline = n(v, 100.0, 0.0, 300.0),
                "shadow" | "sombra" => cfg.shadow = b(v, true),
                "shadowopacity" | "opacidadsombra" => cfg.shadow_opacity = n(v, 55.0, 0.0, 100.0),
                "shadowdistance" | "distanciasombra" => cfg.shadow_distance = n(v, 100.0, 0.0, 400.0),
                "shadowblur" => cfg.shadow_blur = n(v, 0.0, 0.0, 300.0),
                "opacity" | "opacidad" => cfg.opacity = n(v, 100.0, 10.0, 100.0),
                "position" | "posicion" | "posición" => cfg.position = normalize_position(v),
                "marginx" | "margenx" | "margenizquierdo" => cfg.margin_x = n(v, 25.0, 0.0, 1000.0),
                "marginy" | "margeny" | "margeninferior" => cfg.margin_y = n(v, 22.0, 0.0, 1000.0),
                "linespacing" | "interlineado" => cfg.line_spacing = n(v, 140.0, 80.0, 300.0),
                "numbergap" | "espacionumero" => cfg.number_gap = n(v, 42.0, 0.0, 200.0),
                "onlyinmatch" | "soloenpartida" => cfg.only_in_match = b(v, true),
                "onlywhenfocused" | "solocontf2activo" => cfg.only_when_focused = b(v, true),
                "idlefade" => cfg.idle_fade = b(v, false),
                "idleseconds" => cfg.idle_seconds = n(v, 8.0, 2.0, 60.0),
                "idleopacity" => cfg.idle_opacity = n(v, 35.0, 0.0, 100.0),
                "animationspeed" | "velocidadanimaciones" => cfg.anim_speed = n(v, 100.0, 25.0, 300.0),
                "killpop" | "killsalto" => cfg.kill_pop = b(v, true),
                "killflash" | "killdestello" => cfg.kill_flash = b(v, true),
                "popsize" | "tamanosalto" => cfg.pop_size = n(v, 140.0, 100.0, 250.0),
                "killcolor" | "colorkill" => cfg.kill_color = c(v, cfg.kill_color),
                "recordpop" | "recordsalto" => cfg.record_pop = b(v, true),
                "recordflash" | "recorddestello" => cfg.record_flash = b(v, true),
                "recordglow" | "brillorecord" => cfg.record_glow = b(v, true),
                "recordcolor" | "colorrecord" => cfg.record_color = c(v, cfg.record_color),
                "deathflash" | "muertedestello" => cfg.death_flash = b(v, true),
                "deathshake" | "muertesacudida" => cfg.death_shake = b(v, true),
                "deathcolor" | "colormuerte" => cfg.death_color = c(v, cfg.death_color),
                "teamflash" | "equipodestello" => cfg.team_flash = b(v, true),
                "teamcolor" | "colorequipo" => cfg.team_color = c(v, cfg.team_color),
                "numberroll" => cfg.number_roll = b(v, true),
                "animacion" => {
                    if !b(v, true) {
                        cfg.kill_pop = false;
                        cfg.kill_flash = false;
                        cfg.record_pop = false;
                        cfg.record_flash = false;
                        cfg.record_glow = false;
                        cfg.death_flash = false;
                        cfg.death_shake = false;
                        cfg.team_flash = false;
                    }
                }
                "tremble" | "temblor" => cfg.tremble = b(v, true),
                "trembledistance" | "temblordistancia" => cfg.tremble_distance = n(v, 2.0, 1.0, 10.0).round(),
                "tremblemin" | "temblorminimo" => cfg.tremble_min_best = n(v, 3.0, 1.0, 50.0).round(),
                "trembleintensity" | "temblorintensidad" => cfg.tremble_intensity = n(v, 100.0, 10.0, 300.0),
                "tremblespeed" => cfg.tremble_speed = n(v, 100.0, 25.0, 300.0),
                "tremblepart" | "temblorparte" => cfg.tremble_part = normalize_part(v),
                "tremblerotate" => cfg.tremble_rotate = b(v, true),
                // En la versión 2 "TemblorColor" era el interruptor del tinte
                "trembletint" | "temblorcolor" => cfg.tremble_tint = b(v, true),
                "tremblecolor" | "colortemblor" => cfg.tremble_color = c(v, cfg.tremble_color),
                "sounds" | "sonidos" => cfg.sounds = b(v, true),
                "mastervolume" | "volumengeneral" => cfg.master_volume = n(v, 80.0, 0.0, 100.0),
                "soundkill" | "sonidokill" => cfg.sound_kill = sound_id(v),
                "volumekill" | "volumenkill" => cfg.vol_kill = n(v, 100.0, 0.0, 100.0),
                "soundrecord" | "sonidorecord" => cfg.sound_record = sound_id(v),
                "volumerecord" | "volumenrecord" => cfg.vol_record = n(v, 100.0, 0.0, 100.0),
                "soundmilestone" => cfg.sound_milestone = sound_id(v),
                "volumemilestone" => cfg.vol_milestone = n(v, 100.0, 0.0, 100.0),
                "milestoneevery" => cfg.milestone_every = n(v, 5.0, 2.0, 50.0).round(),
                "sounddeath" | "sonidomuerte" => cfg.sound_death = sound_id(v),
                "volumedeath" | "volumenmuerte" => cfg.vol_death = n(v, 100.0, 0.0, 100.0),
                "deathsoundmin" | "sonidomuerteminimo" => cfg.death_sound_min = n(v, 0.0, 0.0, 50.0).round(),
                "soundteam" | "sonidoequipo" => cfg.sound_team = sound_id(v),
                "volumeteam" | "volumenequipo" => cfg.vol_team = n(v, 100.0, 0.0, 100.0),
                "resetonteamchange" | "reiniciaralcambiarequipo" => cfg.reset_on_team_change = b(v, true),
                "recordeverykill" | "recordcadakill" => cfg.record_every_kill = b(v, false),
                "recordminprevious" | "recordminimo" => cfg.record_min_prev = n(v, 1.0, 0.0, 50.0).round(),
                "countsuicides" => cfg.count_suicides = b(v, true),
                "buildingwords" | "palabrasedificios" => cfg.building_words = v.trim().to_string(),
                "hotkeys" => cfg.hotkeys = b(v, false),
                "hotkeytoggle" => cfg.hotkey_toggle = v.trim().to_string(),
                "hotkeyreset" => cfg.hotkey_reset = v.trim().to_string(),
                _ => {}
            }
        }
        if !has_font_key && !old_file.is_empty() {
            cfg.font = "file".into();
        }
        if !crate::theme::exists(&cfg.theme) {
            cfg.theme = "glass".into();
        }
        (cfg, version < 3)
    }

    pub fn save(&self) -> std::io::Result<()> {
        util::write_text_crlf(&Self::path(), &self.to_ini())
    }

    pub fn to_ini(&self) -> String {
        let mut s = String::new();
        let bs = |v: bool| if v { "1" } else { "0" };
        let f = |v: f32| {
            if (v - v.round()).abs() < 1e-4 {
                format!("{}", v.round() as i64)
            } else {
                format!("{:.2}", v)
            }
        };
        let _ = writeln!(s, "; Rachas TF2 {} - settings", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(s, "; You can change everything from the app (tray icon > Settings).");
        let _ = writeln!(s, "; Colors are RRGGBB, sizes and volumes are percentages.");
        let _ = writeln!(s, "ConfigVersion=3");
        let _ = writeln!(s);
        let _ = writeln!(s, "[App]");
        let _ = writeln!(s, "Language={}", self.language);
        let _ = writeln!(s, "Theme={}", self.theme);
        let _ = writeln!(s, "InterfaceScale={}", f(self.ui_scale));
        let _ = writeln!(s, "InterfaceAnimations={}", bs(self.ui_animations));
        let _ = writeln!(s, "WindowsGlass={}", bs(self.system_backdrop));
        let _ = writeln!(s, "StartWithWindows={}", bs(self.start_with_windows));
        let _ = writeln!(s, "CloseWithTF2={}", bs(self.close_with_tf2));
        let _ = writeln!(s, "Notifications={}", bs(self.notifications));
        let _ = writeln!(s);
        let _ = writeln!(s, "[Player]");
        let _ = writeln!(s, "; Empty = detected automatically from Steam");
        let _ = writeln!(s, "PlayerName={}", self.player_name);
        let _ = writeln!(s, "TF2Path={}", self.tf2_path);
        let _ = writeln!(s);
        let _ = writeln!(s, "[Lines]");
        let _ = writeln!(s, "; Empty label = default text for the current language");
        let _ = writeln!(s, "LabelBest={}", self.label_max);
        let _ = writeln!(s, "LabelCurrent={}", self.label_current);
        let _ = writeln!(s, "LabelTotal={}", self.label_total);
        let _ = writeln!(s, "LabelDeaths={}", self.label_deaths);
        let _ = writeln!(s, "LabelKD={}", self.label_kd);
        let _ = writeln!(s, "LabelRecord={}", self.label_record);
        let _ = writeln!(s, "; {{0}} = class name");
        let _ = writeln!(s, "LabelClassRecord={}", self.label_class_record);
        let _ = writeln!(s, "ShowBest={}", bs(self.show_max));
        let _ = writeln!(s, "ShowCurrent={}", bs(self.show_current));
        let _ = writeln!(s, "ShowTotal={}", bs(self.show_total));
        let _ = writeln!(s, "ShowDeaths={}", bs(self.show_deaths));
        let _ = writeln!(s, "ShowKD={}", bs(self.show_kd));
        let _ = writeln!(s, "ShowRecord={}", bs(self.show_record));
        let _ = writeln!(s, "ShowClassRecord={}", bs(self.show_class_record));
        let _ = writeln!(s, "Colon={}", bs(self.colon));
        let _ = writeln!(s, "CurrentOnTop={}", bs(self.current_on_top));
        let _ = writeln!(s, "Uppercase={}", bs(self.uppercase));
        let _ = writeln!(s);
        let _ = writeln!(s, "[Style]");
        let _ = writeln!(s, "; Font: {}", FONTS.join(", "));
        let _ = writeln!(s, "Font={}", self.font);
        let _ = writeln!(s, "FontFile={}", self.font_file);
        let _ = writeln!(s, "Size={}", f(self.size));
        let _ = writeln!(s, "LetterSpacing={}", f(self.letter_spacing));
        let _ = writeln!(s, "LabelSize={}", f(self.label_size));
        let _ = writeln!(s, "Slant={}", f(self.slant));
        let _ = writeln!(s, "; Align: {}", ALIGNS.join(", "));
        let _ = writeln!(s, "Align={}", self.align);
        let _ = writeln!(s, "TextColor={}", self.text_color.hex());
        let _ = writeln!(s, "NumberColor={}", self.number_color.hex());
        let _ = writeln!(s, "NumberGradient={}", bs(self.number_gradient));
        let _ = writeln!(s, "NumberColor2={}", self.number_color2.hex());
        let _ = writeln!(s, "OutlineColor={}", self.outline_color.hex());
        let _ = writeln!(s, "Outline={}", f(self.outline));
        let _ = writeln!(s, "Shadow={}", bs(self.shadow));
        let _ = writeln!(s, "ShadowOpacity={}", f(self.shadow_opacity));
        let _ = writeln!(s, "ShadowDistance={}", f(self.shadow_distance));
        let _ = writeln!(s, "ShadowBlur={}", f(self.shadow_blur));
        let _ = writeln!(s, "Opacity={}", f(self.opacity));
        let _ = writeln!(s, "PerLineColors={}", bs(self.per_line_colors));
        let _ = writeln!(s, "BestColor={}", self.best_color.hex());
        let _ = writeln!(s, "CurrentColor={}", self.current_color.hex());
        let _ = writeln!(s, "ExtraColor={}", self.extra_color.hex());
        let _ = writeln!(s, "Heat={}", bs(self.heat));
        let _ = writeln!(s, "HeatColor={}", self.heat_color.hex());
        let _ = writeln!(s, "HeatMax={}", f(self.heat_max));
        let _ = writeln!(s, "NumberGlow={}", bs(self.number_glow));
        let _ = writeln!(s, "GlowColor={}", self.glow_color.hex());
        let _ = writeln!(s, "GlowSize={}", f(self.glow_size));
        let _ = writeln!(s, "GlowStrength={}", f(self.glow_strength));
        let _ = writeln!(s, "Panel={}", bs(self.panel));
        let _ = writeln!(s, "PanelColor={}", self.panel_color.hex());
        let _ = writeln!(s, "PanelOpacity={}", f(self.panel_opacity));
        let _ = writeln!(s, "PanelRadius={}", f(self.panel_radius));
        let _ = writeln!(s, "PanelPadding={}", f(self.panel_padding));
        let _ = writeln!(s);
        let _ = writeln!(s, "[Position]");
        let _ = writeln!(s, "; Position: {}", POSITIONS.join(", "));
        let _ = writeln!(s, "Position={}", self.position);
        let _ = writeln!(s, "MarginX={}", f(self.margin_x));
        let _ = writeln!(s, "MarginY={}", f(self.margin_y));
        let _ = writeln!(s, "LineSpacing={}", f(self.line_spacing));
        let _ = writeln!(s, "NumberGap={}", f(self.number_gap));
        let _ = writeln!(s, "OnlyInMatch={}", bs(self.only_in_match));
        let _ = writeln!(s, "OnlyWhenFocused={}", bs(self.only_when_focused));
        let _ = writeln!(s, "IdleFade={}", bs(self.idle_fade));
        let _ = writeln!(s, "IdleSeconds={}", f(self.idle_seconds));
        let _ = writeln!(s, "IdleOpacity={}", f(self.idle_opacity));
        let _ = writeln!(s);
        let _ = writeln!(s, "[Animations]");
        let _ = writeln!(s, "AnimationSpeed={}", f(self.anim_speed));
        let _ = writeln!(s, "KillPop={}", bs(self.kill_pop));
        let _ = writeln!(s, "KillFlash={}", bs(self.kill_flash));
        let _ = writeln!(s, "PopSize={}", f(self.pop_size));
        let _ = writeln!(s, "KillColor={}", self.kill_color.hex());
        let _ = writeln!(s, "RecordPop={}", bs(self.record_pop));
        let _ = writeln!(s, "RecordFlash={}", bs(self.record_flash));
        let _ = writeln!(s, "RecordGlow={}", bs(self.record_glow));
        let _ = writeln!(s, "RecordColor={}", self.record_color.hex());
        let _ = writeln!(s, "DeathFlash={}", bs(self.death_flash));
        let _ = writeln!(s, "DeathShake={}", bs(self.death_shake));
        let _ = writeln!(s, "DeathColor={}", self.death_color.hex());
        let _ = writeln!(s, "TeamFlash={}", bs(self.team_flash));
        let _ = writeln!(s, "TeamColor={}", self.team_color.hex());
        let _ = writeln!(s, "NumberRoll={}", bs(self.number_roll));
        let _ = writeln!(s, "; KillStyle: {}  ·  RollStyle: {}", KILL_STYLES.join(", "), ROLL_STYLES.join(", "));
        let _ = writeln!(s, "KillStyle={}", self.kill_style);
        let _ = writeln!(s, "RollStyle={}", self.roll_style);
        let _ = writeln!(s, "FadeIn={}", bs(self.fade_in));
        let _ = writeln!(s, "KillSparks={}", bs(self.kill_sparks));
        let _ = writeln!(s, "RecordSparks={}", bs(self.record_sparks));
        let _ = writeln!(s, "RainbowRecord={}", bs(self.rainbow_record));
        let _ = writeln!(s, "PulseSpeed={}", f(self.pulse_speed));
        let _ = writeln!(s, "ShakeAmount={}", f(self.shake_amount));
        let _ = writeln!(s, "HumiliationTint={}", bs(self.humiliation_tint));
        let _ = writeln!(s, "HumiliationColor={}", self.humiliation_color.hex());
        let _ = writeln!(s);
        let _ = writeln!(s, "[Tremble]");
        let _ = writeln!(s, "Tremble={}", bs(self.tremble));
        let _ = writeln!(s, "TrembleDistance={}", f(self.tremble_distance));
        let _ = writeln!(s, "TrembleMin={}", f(self.tremble_min_best));
        let _ = writeln!(s, "TrembleIntensity={}", f(self.tremble_intensity));
        let _ = writeln!(s, "TrembleSpeed={}", f(self.tremble_speed));
        let _ = writeln!(s, "; TremblePart: {}", TREMBLE_PARTS.join(", "));
        let _ = writeln!(s, "TremblePart={}", self.tremble_part);
        let _ = writeln!(s, "TrembleRotate={}", bs(self.tremble_rotate));
        let _ = writeln!(s, "TrembleTint={}", bs(self.tremble_tint));
        let _ = writeln!(s, "TrembleColor={}", self.tremble_color.hex());
        let _ = writeln!(s);
        let _ = writeln!(s, "[Sounds]");
        let _ = writeln!(s, "; tf2:sound/... (from the game), synth:name (built in), file:C:\\path\\sound.wav or empty");
        let _ = writeln!(s, "Sounds={}", bs(self.sounds));
        let _ = writeln!(s, "MasterVolume={}", f(self.master_volume));
        let _ = writeln!(s, "SoundKill={}", self.sound_kill);
        let _ = writeln!(s, "VolumeKill={}", f(self.vol_kill));
        let _ = writeln!(s, "SoundRecord={}", self.sound_record);
        let _ = writeln!(s, "VolumeRecord={}", f(self.vol_record));
        let _ = writeln!(s, "SoundMilestone={}", self.sound_milestone);
        let _ = writeln!(s, "VolumeMilestone={}", f(self.vol_milestone));
        let _ = writeln!(s, "MilestoneEvery={}", f(self.milestone_every));
        let _ = writeln!(s, "SoundDeath={}", self.sound_death);
        let _ = writeln!(s, "VolumeDeath={}", f(self.vol_death));
        let _ = writeln!(s, "DeathSoundMin={}", f(self.death_sound_min));
        let _ = writeln!(s, "SoundTeam={}", self.sound_team);
        let _ = writeln!(s, "VolumeTeam={}", f(self.vol_team));
        let _ = writeln!(s);
        let _ = writeln!(s, "[Behavior]");
        let _ = writeln!(s, "ResetOnTeamChange={}", bs(self.reset_on_team_change));
        let _ = writeln!(s, "RecordEveryKill={}", bs(self.record_every_kill));
        let _ = writeln!(s, "RecordMinPrevious={}", f(self.record_min_prev));
        let _ = writeln!(s, "CountSuicides={}", bs(self.count_suicides));
        let _ = writeln!(s, "BuildingWords={}", self.building_words);
        let _ = writeln!(s, "; End of round (humiliation): kills against defenseless enemies do not count");
        let _ = writeln!(s, "IgnoreHumiliation={}", bs(self.ignore_humiliation));
        let _ = writeln!(s, "ProtectHumiliationDeath={}", bs(self.protect_humiliation_death));
        let _ = writeln!(s, "HumiliationSeconds={}", f(self.humiliation_seconds));
        let _ = writeln!(s, "HumiliationCrits={}", f(self.humiliation_crits));
        let _ = writeln!(s, "IgnoreWarmup={}", bs(self.ignore_warmup));
        let _ = writeln!(s, "WarmupSeconds={}", f(self.warmup_seconds));
        let _ = writeln!(s, "SetupSeconds={}", f(self.setup_seconds));
        let _ = writeln!(s, "Hotkeys={}", bs(self.hotkeys));
        let _ = writeln!(s, "HotkeyToggle={}", self.hotkey_toggle);
        let _ = writeln!(s, "HotkeyReset={}", self.hotkey_reset);
        s
    }

    /// Valores por defecto, conservando lo que identifica al jugador y la app.
    pub fn defaults_keeping_identity(&self) -> Config {
        let mut d = Config::default();
        d.player_name = self.player_name.clone();
        d.tf2_path = self.tf2_path.clone();
        d.language = self.language.clone();
        d.theme = self.theme.clone();
        d.start_with_windows = self.start_with_windows;
        d
    }
}

// ------------------------------------------------------------------ estadísticas

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassRec {
    pub best: u32,
    pub date: String,
    pub map: String,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub best_ever: u32,
    pub best_ever_date: String,
    pub best_ever_map: String,
    pub matches: u32,
    pub kills: u64,
    pub deaths: u64,
    /// Mejor racha de siempre con cada clase
    pub classes: [ClassRec; crate::classes::COUNT],
    pub last_class: Option<u8>,
    pub dirty: bool,
}

impl Stats {
    pub fn path() -> PathBuf {
        util::base_dir().join("stats.ini")
    }

    pub fn class_bests(&self) -> [u32; crate::classes::COUNT] {
        let mut a = [0; crate::classes::COUNT];
        for (i, c) in self.classes.iter().enumerate() {
            a[i] = c.best;
        }
        a
    }

    pub fn load() -> Stats {
        let mut s = Stats::default();
        if let Some(text) = util::read_text_lossy(&Self::path()) {
            for (k, v) in parse_ini(&text) {
                match k.as_str() {
                    "bestever" => s.best_ever = v.parse().unwrap_or(0),
                    "besteverdate" => s.best_ever_date = v,
                    "bestevermap" => s.best_ever_map = v,
                    "matches" => s.matches = v.parse().unwrap_or(0),
                    "kills" => s.kills = v.parse().unwrap_or(0),
                    "deaths" => s.deaths = v.parse().unwrap_or(0),
                    "lastclass" => s.last_class = crate::classes::from_id(&v),
                    k => {
                        // Scout=12;2026-12-20;pl_badlands
                        if let Some(c) = crate::classes::from_id(k) {
                            let mut it = v.split(';');
                            let r = &mut s.classes[c as usize];
                            r.best = it.next().and_then(|x| x.trim().parse().ok()).unwrap_or(0);
                            r.date = it.next().unwrap_or("").trim().to_string();
                            r.map = it.next().unwrap_or("").trim().to_string();
                        }
                    }
                }
            }
        }
        s
    }

    pub fn save(&mut self) {
        let mut text = format!(
            "; Rachas TF2 - all-time statistics\n[Stats]\nBestEver={}\nBestEverDate={}\nBestEverMap={}\nMatches={}\nKills={}\nDeaths={}\nLastClass={}\n\n; Best streak with each class: streak;date;map\n[Classes]\n",
            self.best_ever,
            self.best_ever_date,
            self.best_ever_map,
            self.matches,
            self.kills,
            self.deaths,
            self.last_class.map(|c| crate::classes::IDS[c as usize]).unwrap_or("")
        );
        for (i, r) in self.classes.iter().enumerate() {
            let id = crate::classes::IDS[i];
            let mut name = id.to_string();
            name[..1].make_ascii_uppercase();
            let _ = writeln!(text, "{}={};{};{}", name, r.best, r.date, r.map);
        }
        if util::write_text_crlf(&Self::path(), &text).is_ok() {
            self.dirty = false;
        }
    }
}
