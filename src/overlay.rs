// El contador en pantalla: líneas, animaciones, dibujo y ventana transparente.
use crate::classes;
use crate::config::Config;
use crate::font::{FontSet, SizeMode};
use crate::gfx::{blur, Canvas, Col, Dib, R};
use crate::sys::*;
use crate::tracker::{EventKind, StreakEvent, Tracker};
use crate::util;
use tiny_skia::{GradientStop, LinearGradient, Paint, Path, Pixmap, Point, SpreadMode, Stroke, Transform};

/// Chispa alrededor de un número (en unidades de altura de letra, desde el centro del número)
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub dx: f32,
    pub dy: f32,
    pub r: f32,
    pub a: f32,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub key: u8,
    pub label: String,
    pub value: String,
    /// Valor anterior y progreso del cambio (0..1) para la animación de "rodar"
    pub prev: Option<(String, f32)>,
    pub label_color: Col,
    pub value_color: Col,
    pub value_scale: f32,
    pub value_offset: (f32, f32),
    pub value_angle: f32,
    pub line_offset: (f32, f32),
    pub glow: f32,
    pub glow_color: Col,
    pub sparks: Vec<Spark>,
    pub spark_color: Col,
}

impl Line {
    fn new(key: u8, label: &str, value: String, text: Col, num: Col) -> Line {
        Line {
            key,
            label: label.to_string(),
            value,
            prev: None,
            label_color: text,
            value_color: num,
            value_scale: 1.0,
            value_offset: (0.0, 0.0),
            value_angle: 0.0,
            line_offset: (0.0, 0.0),
            glow: 0.0,
            glow_color: num,
            sparks: Vec::new(),
            spark_color: num,
        }
    }

    pub fn hash(&self, h: u64) -> u64 {
        let q = |v: f32| (v * 8.0).round() as i64 as u64;
        let mut h = util::hash_mix(h, util::hash_str(&self.label));
        h = util::hash_mix(h, util::hash_str(&self.value));
        if let Some((p, t)) = &self.prev {
            h = util::hash_mix(h, util::hash_str(p));
            h = util::hash_mix(h, (t * 64.0) as u64);
        }
        for c in [self.label_color, self.value_color, self.glow_color, self.spark_color] {
            h = util::hash_mix(h, ((c.r * 255.0) as u64) << 24 | ((c.g * 255.0) as u64) << 16 | ((c.b * 255.0) as u64) << 8 | (c.a * 255.0) as u64);
        }
        for v in [self.value_scale * 8.0, self.value_offset.0, self.value_offset.1, self.value_angle, self.line_offset.0, self.line_offset.1, self.glow * 4.0] {
            h = util::hash_mix(h, q(v));
        }
        for s in &self.sparks {
            h = util::hash_mix(h, q(s.dx * 40.0) ^ (q(s.dy * 40.0) << 20) ^ (q(s.a * 8.0) << 40));
        }
        h
    }
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub cap: f32,
    pub margin_x: f32,
    pub margin_y: f32,
    pub position: String,
    pub align: String,
    pub line_spacing: f32,
    pub number_gap: f32,
    pub letter_spacing: f32,
    pub label_scale: f32,
    pub slant: f32,
    pub outline_color: Col,
    pub outline_scale: f32,
    pub shadow: bool,
    pub shadow_opacity: f32,
    pub shadow_distance: f32,
    pub shadow_blur: f32,
    pub gradient: Option<Col>,
    pub glow_size: f32,
    /// Fondo: color (con opacidad), radio y margen en alturas de letra
    pub panel: Option<(Col, f32, f32)>,
    /// 1 = sube, -1 = baja, 0 = se funde
    pub roll_dir: f32,
    pub global_offset: (f32, f32),
}

impl Layout {
    /// `k` = alto de la zona / 1080
    pub fn from(cfg: &Config, k: f32) -> Layout {
        Layout {
            cap: 56.0 * k * cfg.size / 100.0,
            margin_x: cfg.margin_x * k,
            margin_y: cfg.margin_y * k,
            position: cfg.position.clone(),
            align: cfg.align.clone(),
            line_spacing: cfg.line_spacing / 100.0,
            number_gap: cfg.number_gap / 100.0,
            letter_spacing: cfg.letter_spacing / 100.0,
            label_scale: cfg.label_size / 100.0,
            slant: cfg.slant,
            outline_color: Col::from_rgb(cfg.outline_color),
            outline_scale: cfg.outline / 100.0,
            shadow: cfg.shadow,
            shadow_opacity: cfg.shadow_opacity / 100.0,
            shadow_distance: cfg.shadow_distance / 100.0,
            shadow_blur: cfg.shadow_blur / 100.0,
            gradient: if cfg.number_gradient { Some(Col::from_rgb(cfg.number_color2)) } else { None },
            glow_size: cfg.glow_size / 100.0,
            panel: if cfg.panel { Some((Col::from_rgb(cfg.panel_color).alpha(cfg.panel_opacity / 100.0), cfg.panel_radius / 100.0, cfg.panel_padding / 100.0)) } else { None },
            roll_dir: match cfg.roll_style.as_str() {
                "down" => -1.0,
                "fade" => 0.0,
                _ => 1.0,
            },
            global_offset: (0.0, 0.0),
        }
    }

    pub fn hash(&self) -> u64 {
        let q = |v: f32| (v * 16.0).round() as i64 as u64;
        let mut h = util::hash_str(&self.position);
        h = util::hash_mix(h, util::hash_str(&self.align));
        for v in [
            self.cap,
            self.margin_x,
            self.margin_y,
            self.line_spacing * 100.0,
            self.number_gap * 100.0,
            self.letter_spacing * 100.0,
            self.label_scale * 100.0,
            self.slant,
            self.outline_scale * 100.0,
            self.shadow_opacity * 100.0,
            self.shadow_distance * 100.0,
            self.shadow_blur * 100.0,
            self.glow_size * 100.0,
            self.roll_dir,
            self.global_offset.0,
            self.global_offset.1,
            self.outline_color.r,
            self.outline_color.g,
            self.outline_color.b,
        ] {
            h = util::hash_mix(h, q(v));
        }
        h = util::hash_mix(h, self.shadow as u64);
        if let Some(g) = self.gradient {
            h = util::hash_mix(h, q(g.r * 255.0) ^ (q(g.g * 255.0) << 16) ^ (q(g.b * 255.0) << 32));
        }
        if let Some((c, r, p)) = self.panel {
            h = util::hash_mix(h, q(c.r * 255.0) ^ (q(c.g * 255.0) << 12) ^ (q(c.b * 255.0) << 24) ^ (q(c.a * 255.0) << 36));
            h = util::hash_mix(h, q(r * 100.0) ^ (q(p * 100.0) << 20));
        }
        h
    }
}

/// Textos de las etiquetas ya preparados (idioma, mayúsculas, dos puntos).
#[derive(Clone, Debug, Default)]
pub struct Labels {
    pub max: String,
    pub current: String,
    pub total: String,
    pub deaths: String,
    pub kd: String,
    pub record: String,
    /// "RÉCORD SPY:" para cada clase
    pub class_rec: [String; classes::COUNT],
}

impl Labels {
    pub fn from(cfg: &Config, lang: &crate::i18n::Lang) -> Labels {
        let fix = |mut s: String| {
            if cfg.uppercase {
                s = s.to_uppercase();
            }
            if cfg.colon && !s.is_empty() && !s.ends_with(':') && !s.ends_with('：') {
                s.push(':');
            }
            if !cfg.colon {
                s = s.trim_end_matches([':', '：']).trim_end().to_string();
            }
            s
        };
        let mk = |custom: &str, key: &str| fix(if custom.trim().is_empty() { lang.t(key).to_string() } else { custom.trim().to_string() });
        let class_rec = std::array::from_fn(|i| {
            let name = lang.t(&format!("class.{}", classes::IDS[i])).to_string();
            let custom = cfg.label_class_record.trim();
            let s = if custom.is_empty() { lang.tf("label.class_record", &[&name]) } else { custom.replace("{0}", &name) };
            fix(s)
        });
        Labels {
            max: mk(&cfg.label_max, "label.best"),
            current: mk(&cfg.label_current, "label.current"),
            total: mk(&cfg.label_total, "label.total"),
            deaths: mk(&cfg.label_deaths, "label.deaths"),
            kd: mk(&cfg.label_kd, "label.kd"),
            record: mk(&cfg.label_record, "label.record"),
            class_rec,
        }
    }
}

/// Récords guardados que enseña el contador
#[derive(Clone, Copy, Debug, Default)]
pub struct Records {
    pub ever: u32,
    pub class: [u32; classes::COUNT],
}

// ------------------------------------------------------------------ dibujo

struct Elem {
    path: Path,
    fill: Col,
    gradient: Option<(Col, f32, f32)>,
    glow: f32,
    glow_color: Col,
}

fn scale_about(t: Transform, s: f32, px: f32, py: f32) -> Transform {
    t.post_translate(-px, -py).post_scale(s, s).post_translate(px, py)
}

fn rotate_about(t: Transform, deg: f32, cx: f32, cy: f32) -> Transform {
    t.post_translate(-cx, -cy).post_concat(Transform::from_rotate(deg)).post_translate(cx, cy)
}

/// Contorno de un texto con su tinta empezando en x=0 y la línea base en y=0. Devuelve (camino, ancho).
/// `skew` inclina las letras (cursiva).
fn ink_path(fs: &FontSet, text: &str, cap: f32, spacing: f32, skew: f32) -> Option<(Path, f32)> {
    if text.is_empty() {
        return None;
    }
    let mut p = fs.text_path(text, cap, SizeMode::Cap, spacing)?;
    if skew.abs() > 1e-4 {
        p = p.transform(Transform::from_row(1.0, 0.0, -skew, 1.0, 0.0, 0.0))?;
    }
    let b = p.bounds();
    let w = b.width();
    let p = p.transform(Transform::from_translate(-b.left(), 0.0))?;
    Some((p, w))
}

/// Dibuja las líneas dentro de una zona de `area_w` x `area_h` (la ventana del juego).
/// Devuelve el dibujo y dónde va su esquina dentro de la zona.
pub fn render(fs: &FontSet, lines: &[Line], lay: &Layout, area_w: f32, area_h: f32) -> Option<(Pixmap, i32, i32)> {
    let cap = lay.cap.max(4.0);
    let lcap = (cap * lay.label_scale).max(3.0);
    let pitch = cap * lay.line_spacing;
    let gap = cap * lay.number_gap;
    let spacing = cap * lay.letter_spacing;
    let skew = lay.slant.to_radians().tan();
    let pen = (cap * 0.17 * lay.outline_scale).max(0.0);
    let shadow_off = if lay.shadow { (cap * 0.06 * lay.shadow_distance).max(1.0) } else { 0.0 };
    let pos = lay.position.as_str();
    // El bloque se coloca según la posición; las líneas se alinean según "align"
    let block_right = pos.ends_with("right");
    let block_center = pos.ends_with("center");
    let (right, center) = match lay.align.as_str() {
        "left" => (false, false),
        "center" => (false, true),
        "right" => (true, false),
        _ => (block_right, block_center),
    };
    let top = pos.starts_with("top");
    let middle = pos.starts_with("middle");

    struct Prep {
        label: Option<(Path, f32)>,
        value: Option<(Path, f32)>,
        prev: Option<(Path, f32, f32)>,
        width: f32,
    }
    let mut preps: Vec<Prep> = Vec::with_capacity(lines.len());
    let mut block_w: f32 = 1.0;
    for l in lines {
        let label = ink_path(fs, &l.label, lcap, spacing * lay.label_scale, skew);
        let value = ink_path(fs, &l.value, cap, spacing, skew);
        let prev = l.prev.as_ref().and_then(|(s, t)| ink_path(fs, s, cap, spacing, skew).map(|(p, w)| (p, w, *t)));
        let lw = label.as_ref().map(|x| x.1).unwrap_or(0.0);
        let vw = value.as_ref().map(|x| x.1).unwrap_or(0.0);
        let width = lw + if lw > 0.0 && vw > 0.0 { gap } else { 0.0 } + vw;
        block_w = block_w.max(width);
        preps.push(Prep { label, value, prev, width });
    }
    let n = lines.len();
    let block_h = cap + (n.max(1) - 1) as f32 * pitch;
    let mut bx = if block_right {
        area_w - lay.margin_x - block_w
    } else if block_center {
        (area_w - block_w) / 2.0
    } else {
        lay.margin_x
    };
    let mut by = if top {
        lay.margin_y
    } else if middle {
        (area_h - block_h) / 2.0
    } else {
        area_h - lay.margin_y - block_h
    };
    bx += lay.global_offset.0;
    by += lay.global_offset.1;

    let mut elems: Vec<Elem> = Vec::new();
    let mut dots: Vec<(f32, f32, f32, Col)> = Vec::new();
    let mut union: Option<tiny_skia::Rect> = None;
    let mut grow = |r: tiny_skia::Rect| {
        union = Some(match union {
            None => r,
            Some(u) => tiny_skia::Rect::from_ltrb(u.left().min(r.left()), u.top().min(r.top()), u.right().max(r.right()), u.bottom().max(r.bottom())).unwrap_or(u),
        });
    };
    for (i, (l, p)) in lines.iter().zip(preps.iter()).enumerate() {
        let mut baseline = by + cap + i as f32 * pitch;
        let mut lx = if right {
            bx + block_w - p.width
        } else if center {
            bx + (block_w - p.width) / 2.0
        } else {
            bx
        };
        lx += l.line_offset.0;
        baseline += l.line_offset.1;
        let lw = p.label.as_ref().map(|x| x.1).unwrap_or(0.0);
        if let Some((path, _)) = &p.label {
            // etiquetas más pequeñas: centradas en la altura de los números
            let ly = baseline - (cap - lcap) * 0.5;
            if let Some(tp) = path.clone().transform(Transform::from_translate(lx, ly)) {
                grow(tp.bounds());
                elems.push(Elem { path: tp, fill: l.label_color, gradient: None, glow: 0.0, glow_color: l.glow_color });
            }
        }
        let vw = p.value.as_ref().map(|x| x.1).unwrap_or(0.0);
        let vx = lx + if lw > 0.0 { lw + gap } else { 0.0 };
        let s = l.value_scale;
        let pivot_x = if right {
            vx + vw
        } else if center {
            vx + vw / 2.0
        } else {
            vx
        };
        let pivot_y = baseline - cap / 2.0;
        let center_x = pivot_x + (vx + vw / 2.0 - pivot_x) * s;
        let mut add_value = |path: &Path, w: f32, alpha: f32, dy: f32| {
            // los valores de otro ancho (al rodar) se alinean igual que el nuevo
            let dx = if right {
                vw - w
            } else if center {
                (vw - w) / 2.0
            } else {
                0.0
            };
            let mut t = Transform::from_translate(vx + dx, baseline);
            t = scale_about(t, s, pivot_x, pivot_y);
            if l.value_angle != 0.0 {
                t = rotate_about(t, l.value_angle, center_x, pivot_y);
            }
            t = t.post_translate(l.value_offset.0, l.value_offset.1 + dy);
            if let Some(tp) = path.clone().transform(t) {
                grow(tp.bounds());
                let grad = lay.gradient.map(|g| (g.mul_a(alpha), baseline - cap * s + l.value_offset.1 + dy, baseline + l.value_offset.1 + dy));
                elems.push(Elem { path: tp, fill: l.value_color.mul_a(alpha), gradient: grad, glow: l.glow * alpha, glow_color: l.glow_color });
            }
        };
        match (&p.prev, &p.value) {
            (Some((pp, pw, t)), Some((vp, _))) => {
                let e = 1.0 - (1.0 - t) * (1.0 - t);
                let d = lay.roll_dir;
                add_value(pp, *pw, 1.0 - e, -cap * 0.55 * e * d);
                add_value(vp, vw, e, cap * 0.55 * (1.0 - e) * d);
            }
            (_, Some((vp, _))) => add_value(vp, vw, 1.0, 0.0),
            _ => {}
        }
        // chispas alrededor del número
        let ccx = center_x + l.value_offset.0;
        let ccy = pivot_y + l.value_offset.1;
        for sp in &l.sparks {
            if sp.a <= 0.01 || sp.r <= 0.0 {
                continue;
            }
            let (x, y, r) = (ccx + sp.dx * cap, ccy + sp.dy * cap, (sp.r * cap).max(0.6));
            if let Some(rc) = tiny_skia::Rect::from_ltrb(x - r * 2.0, y - r * 2.0, x + r * 2.0, y + r * 2.0) {
                grow(rc);
            }
            dots.push((x, y, r, l.spark_color.mul_a(sp.a)));
        }
    }
    let mut u = union?;
    let glow_on = elems.iter().any(|e| e.glow > 0.01);
    let glow_pad = if glow_on { cap * 0.45 * lay.glow_size.max(0.25) } else { 0.0 };
    // Fondo detrás del contador
    let panel = lay.panel.and_then(|(c, rad, padk)| {
        let pd = cap * padk + pen * 0.5;
        let r = R::new(u.left() - pd, u.top() - pd, u.width() + pd * 2.0, u.height() + pd * 2.0);
        Some((r, (cap * rad).min(r.h * 0.5), c))
    });
    if let Some((r, _, _)) = panel {
        u = tiny_skia::Rect::from_ltrb(u.left().min(r.x), u.top().min(r.y), u.right().max(r.right()), u.bottom().max(r.bottom())).unwrap_or(u);
    }
    let blur_pad = if lay.shadow { cap * 0.08 * lay.shadow_blur * 3.0 } else { 0.0 };
    let pad = pen / 2.0 + 3.0 + glow_pad + blur_pad;
    let ox = (u.left() - pad).floor() as i32;
    let oy = (u.top() - pad).floor() as i32;
    let w = ((u.right() + pad + shadow_off).ceil() as i32 - ox).clamp(1, 8000);
    let h = ((u.bottom() + pad + shadow_off).ceil() as i32 - oy).clamp(1, 8000);
    let mut cv = Canvas::new(w as u32, h as u32);
    if let Some((r, rad, c)) = panel {
        cv.fill_rrect(r.offset(-ox as f32, -oy as f32), rad, c);
    }
    let mut pm = cv.pm;
    let base = Transform::from_translate(-ox as f32, -oy as f32);
    let stroke = Stroke { width: pen.max(0.1), line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };

    // Sombra: se dibuja opaca aparte y se pega semitransparente (y desenfocada si se quiere)
    if shadow_off > 0.0 && lay.shadow_opacity > 0.01 {
        let mut sh = Pixmap::new(w as u32, h as u32)?;
        let t = base.post_translate(shadow_off, shadow_off);
        for e in &elems {
            let mut paint = Paint::default();
            paint.set_color(Col::rgba8(0, 0, 0, 255).mul_a(e.fill.a).sk());
            paint.anti_alias = true;
            sh.fill_path(&e.path, &paint, tiny_skia::FillRule::Winding, t, None);
            if pen > 0.0 {
                sh.stroke_path(&e.path, &paint, &stroke, t, None);
            }
        }
        if lay.shadow_blur > 0.01 {
            blur(&mut sh, cap * 0.08 * lay.shadow_blur);
        }
        let pp = tiny_skia::PixmapPaint { opacity: lay.shadow_opacity.min(1.0), ..Default::default() };
        pm.draw_pixmap(0, 0, sh.as_ref(), &pp, Transform::identity(), None);
    }

    // Brillo alrededor de los números
    if glow_on {
        let mut gl = Pixmap::new(w as u32, h as u32)?;
        let gs = Stroke { width: pen + cap * 0.28 * lay.glow_size, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        for e in elems.iter().filter(|e| e.glow > 0.01) {
            let mut paint = Paint::default();
            paint.set_color(e.glow_color.mul_a(e.glow.min(1.0)).sk());
            paint.anti_alias = true;
            gl.fill_path(&e.path, &paint, tiny_skia::FillRule::Winding, base, None);
            gl.stroke_path(&e.path, &paint, &gs, base, None);
        }
        blur(&mut gl, cap * 0.16 * lay.glow_size);
        // un brillo de más del 100 % se pinta dos veces
        let strong = elems.iter().map(|e| e.glow).fold(0.0f32, f32::max);
        pm.draw_pixmap(0, 0, gl.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
        if strong > 1.0 {
            let pp = tiny_skia::PixmapPaint { opacity: (strong - 1.0).min(1.0), ..Default::default() };
            pm.draw_pixmap(0, 0, gl.as_ref(), &pp, Transform::identity(), None);
        }
    }

    // Borde
    if pen > 0.0 {
        for e in &elems {
            let mut paint = Paint::default();
            paint.set_color(lay.outline_color.mul_a(e.fill.a).sk());
            paint.anti_alias = true;
            pm.stroke_path(&e.path, &paint, &stroke, base, None);
        }
    }

    // Relleno
    for e in &elems {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        match e.gradient {
            Some((bottom, y0, y1)) => {
                let stops = vec![GradientStop::new(0.0, e.fill.sk()), GradientStop::new(1.0, bottom.sk())];
                match LinearGradient::new(Point::from_xy(0.0, y0), Point::from_xy(0.0, y1), stops, SpreadMode::Pad, Transform::identity()) {
                    Some(sh) => paint.shader = sh,
                    None => paint.set_color(e.fill.sk()),
                }
            }
            None => paint.set_color(e.fill.sk()),
        }
        pm.fill_path(&e.path, &paint, tiny_skia::FillRule::Winding, base, None);
    }

    // Chispas (con un halo suave)
    if !dots.is_empty() {
        let mut cv = Canvas { clip: (0, 0, w, h), pm };
        for (x, y, r, c) in &dots {
            let (x, y) = (x - ox as f32, y - oy as f32);
            cv.radial_glow(x, y, r * 3.6, c.mul_a(0.7));
            cv.fill_circle(x, y, *r, Col::lerp(*c, Col::rgba8(255, 255, 255, 255).mul_a(c.a), 0.45));
        }
        pm = cv.pm;
    }
    Some((pm, ox, oy))
}

// ------------------------------------------------------------------ animaciones

#[derive(Clone, Copy)]
struct Roll {
    prev: u32,
    cur: u32,
    at: f64,
    init: bool,
}

pub struct Animator {
    kill_at: f64,
    best_up_at: f64,
    record_at: f64,
    death_at: f64,
    team_at: f64,
    ignored_at: f64,
    last_kind: EventKind,
    pub last_event_at: f64,
    rolls: [Roll; 7],
}

const NEVER: f64 = -1.0e9;

fn age(at: f64, now: f64) -> f64 {
    now - at
}

fn flash(at: f64, now: f64, sp: f64) -> f32 {
    let t = age(at, now) * 1000.0 * sp;
    if !(0.0..1100.0).contains(&t) {
        return 0.0;
    }
    if t < 350.0 {
        return 1.0;
    }
    (1.0 - (t - 350.0) / 750.0) as f32
}

fn pop(at: f64, now: f64, sp: f64, size: f32) -> f32 {
    let t = age(at, now) * 1000.0 * sp / 280.0;
    if !(0.0..1.0).contains(&t) {
        return 1.0;
    }
    let e = 1.0 - (1.0 - t).powi(3);
    (1.0 + (size as f64 - 1.0) * (1.0 - e)) as f32
}

fn pop_bounce(at: f64, now: f64, sp: f64, size: f32) -> f32 {
    let t = age(at, now) * 1000.0 * sp / 650.0;
    if !(0.0..1.0).contains(&t) {
        return 1.0;
    }
    let env = (-t * 5.0).exp();
    (1.0 + (size as f64 - 1.0) * env * (t * std::f64::consts::PI * 3.2).cos()) as f32
}

/// Salto hacia arriba (0..1 de altura) con un pequeño rebote al caer
fn jump(at: f64, now: f64, sp: f64) -> f32 {
    let t = age(at, now) * 1000.0 * sp / 420.0;
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    if t < 0.75 {
        (t / 0.75 * std::f64::consts::PI).sin() as f32
    } else {
        (-((t - 0.75) / 0.25 * std::f64::consts::PI).sin() * 0.12) as f32
    }
}

/// Chispas que salen disparadas desde el número
fn burst(at: f64, now: f64, sp: f64, count: usize, power: f32, seed: u64) -> Vec<Spark> {
    let dur = 0.9 / sp;
    let a = age(at, now);
    if !(0.0..dur).contains(&a) {
        return Vec::new();
    }
    let p = (a / dur) as f32;
    let mut v = Vec::with_capacity(count);
    for i in 0..count {
        let h = util::hash_mix(seed, i as u64 * 7919 + 13);
        let r1 = (h & 0xFFFF) as f32 / 65535.0;
        let r2 = ((h >> 16) & 0xFFFF) as f32 / 65535.0;
        let r3 = ((h >> 32) & 0xFFFF) as f32 / 65535.0;
        let ang = (i as f32 + r1 * 0.8) / count as f32 * std::f32::consts::TAU;
        let speed = power * (0.55 + 0.75 * r2);
        let e = 1.0 - (1.0 - p).powi(3);
        let dist = speed * e;
        v.push(Spark {
            dx: ang.cos() * dist * 1.25,
            dy: ang.sin() * dist + 0.35 * p * p * power,
            r: (0.065 + 0.075 * r3) * (1.0 - p * 0.55),
            a: (1.0 - p).powf(1.15),
        });
    }
    v
}

fn hsv(h: f32, s: f32, v: f32) -> Col {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Col { r, g, b, a: 1.0 }
}

pub fn tremble_amount(cfg: &Config, t: &Tracker) -> f32 {
    if !cfg.tremble || t.current == 0 || t.record_run() {
        return 0.0;
    }
    if t.best < (cfg.tremble_min_best as u32).max(1) {
        return 0.0;
    }
    let dist = t.best as i64 - t.current as i64;
    let max_dist = (cfg.tremble_distance.round() as i64).max(1);
    if dist < 0 || dist > max_dist {
        return 0.0;
    }
    1.0 - dist as f32 / (max_dist + 1) as f32
}

pub fn celebrating(cfg: &Config, t: &Tracker) -> bool {
    t.record_run() && t.best_at_start >= (cfg.record_min_prev as u32).max(1)
}

pub struct Frame {
    pub lines: Vec<Line>,
    pub global_offset: (f32, f32),
    /// Opacidad extra (atenuar sin actividad)
    pub alpha: f32,
    /// Hace falta otro fotograma (hay algo moviéndose)
    pub animating: bool,
}

impl Default for Animator {
    fn default() -> Self {
        Animator {
            kill_at: NEVER,
            best_up_at: NEVER,
            record_at: NEVER,
            death_at: NEVER,
            team_at: NEVER,
            ignored_at: NEVER,
            last_kind: EventKind::NewMatch,
            last_event_at: util::now(),
            rolls: [Roll { prev: 0, cur: 0, at: NEVER, init: false }; 7],
        }
    }
}

impl Animator {
    pub fn reset(&mut self) {
        let keep = self.last_event_at;
        *self = Animator::default();
        self.last_event_at = keep;
    }

    pub fn on_event(&mut self, e: &StreakEvent, now: f64) {
        match e.kind {
            EventKind::Kill => {
                self.kill_at = now;
                if e.best_up {
                    self.best_up_at = now;
                }
            }
            EventKind::RecordBroken => {
                self.kill_at = now;
                self.best_up_at = now;
                self.record_at = now;
            }
            EventKind::Death => self.death_at = now,
            EventKind::TeamChange => self.team_at = now,
            EventKind::Ignored | EventKind::Adjust => {
                self.ignored_at = now;
                self.last_event_at = now;
                return;
            }
            EventKind::NewMatch => {
                self.reset();
            }
        }
        self.last_kind = e.kind;
        self.last_event_at = now;
    }

    fn roll(&mut self, slot: usize, v: u32, now: f64, cfg: &Config, sp: f64, animating: &mut bool) -> Option<(String, f32)> {
        let r = &mut self.rolls[slot];
        if !r.init {
            *r = Roll { prev: v, cur: v, at: NEVER, init: true };
            return None;
        }
        if r.cur != v {
            r.prev = r.cur;
            r.cur = v;
            r.at = now;
        }
        if !cfg.number_roll {
            return None;
        }
        let t = (age(r.at, now) * sp / 0.24) as f32;
        if (0.0..1.0).contains(&t) {
            *animating = true;
            Some((r.prev.to_string(), t))
        } else {
            None
        }
    }

    pub fn build(&mut self, cfg: &Config, t: &Tracker, labels: &Labels, rec: &Records, now: f64, cap: f32) -> Frame {
        let sp = (cfg.anim_speed as f64 / 100.0).max(0.25);
        let text = Col::from_rgb(cfg.text_color);
        let num = Col::from_rgb(cfg.number_color);
        let (num_best, num_cur, num_extra) = if cfg.per_line_colors {
            (Col::from_rgb(cfg.best_color), Col::from_rgb(cfg.current_color), Col::from_rgb(cfg.extra_color))
        } else {
            (num, num, num)
        };
        let mut animating = false;
        let recent = |at: f64, ms: f64| age(at, now) * 1000.0 < ms / sp;
        let strength = cfg.glow_strength / 100.0;
        let glow_base = if cfg.number_glow { 0.6 * strength } else { 0.0 };
        let glow_col = Col::from_rgb(cfg.glow_color);

        // Color de base del número actual: se calienta con la racha y es arcoíris batiendo el récord
        let cel = celebrating(cfg, t);
        let mut cur_base = num_cur;
        if cfg.heat && t.current > 0 {
            let k = (t.current as f32 / cfg.heat_max.max(1.0)).min(1.0);
            cur_base = Col::lerp(cur_base, Col::from_rgb(cfg.heat_color), k * k * (3.0 - 2.0 * k));
        }
        if cel && cfg.rainbow_record {
            cur_base = hsv((now * 0.32 * sp) as f32, 0.62, 1.0);
            animating = true;
        }

        // --- ACTUAL ---
        let mut cur = Line::new(1, &labels.current, t.current.to_string(), text, cur_base);
        let recent_record = recent(self.record_at, 1400.0);
        match self.last_kind {
            EventKind::Death => {
                if cfg.death_flash {
                    cur.value_color = Col::lerp(cur_base, Col::from_rgb(cfg.death_color), flash(self.death_at, now, sp));
                }
                if cfg.death_shake {
                    let a = age(self.death_at, now) * 1000.0 * sp;
                    if a < 450.0 {
                        let p = a / 450.0;
                        let amp = cap as f64 * 0.16 * cfg.shake_amount as f64 / 100.0;
                        cur.line_offset = ((amp * (a / 1000.0 * 2.0 * std::f64::consts::PI * 11.0).sin() * (1.0 - p)) as f32, 0.0);
                    }
                }
                animating |= recent(self.death_at, 1100.0);
            }
            EventKind::TeamChange => {
                if cfg.team_flash {
                    cur.value_color = Col::lerp(cur_base, Col::from_rgb(cfg.team_color), flash(self.team_at, now, sp));
                }
                animating |= recent(self.team_at, 1100.0);
            }
            _ if recent_record => {
                if cfg.record_flash {
                    cur.value_color = Col::lerp(cur_base, Col::from_rgb(cfg.record_color), flash(self.record_at, now, sp));
                }
                if cfg.record_pop {
                    cur.value_scale = pop_bounce(self.record_at, now, sp, 1.0 + (cfg.pop_size / 100.0 - 1.0) * 1.5);
                }
                animating = true;
            }
            _ => {
                if cfg.kill_flash {
                    cur.value_color = Col::lerp(cur_base, Col::from_rgb(cfg.kill_color), flash(self.kill_at, now, sp));
                }
                if cfg.kill_pop {
                    let size = cfg.pop_size / 100.0;
                    match cfg.kill_style.as_str() {
                        "bounce" => cur.value_scale = pop_bounce(self.kill_at, now, sp, size),
                        "jump" => {
                            cur.value_offset.1 -= cap * 0.42 * (size - 0.6).max(0.2) * jump(self.kill_at, now, sp);
                            cur.value_scale = 1.0 + (size - 1.0) * 0.35 * jump(self.kill_at, now, sp).max(0.0);
                        }
                        _ => cur.value_scale = pop(self.kill_at, now, sp, size),
                    }
                }
                animating |= recent(self.kill_at, 1100.0);
            }
        }

        // Chispas
        cur.spark_color = Col::from_rgb(cfg.record_color);
        if cfg.record_sparks && recent(self.record_at, 900.0) {
            cur.sparks = burst(self.record_at, now, sp, 22, 1.3, (self.record_at * 1000.0) as u64);
            animating = true;
        } else if cfg.kill_sparks && recent(self.kill_at, 900.0) && self.last_kind != EventKind::Death {
            cur.sparks = burst(self.kill_at, now, sp, 9, 0.75, (self.kill_at * 1000.0) as u64);
            cur.spark_color = Col::from_rgb(cfg.kill_color);
            animating = true;
        }

        // Brillo permanente y mientras vas batiendo tu récord
        if glow_base > 0.0 {
            cur.glow = glow_base;
            cur.glow_color = glow_col;
        }
        if cel && cfg.record_glow {
            let ps = sp * cfg.pulse_speed as f64 / 100.0;
            let pulse = (0.55 + 0.35 * (now * 2.0 * std::f64::consts::PI * 1.1 * ps).sin()) as f32;
            cur.glow = pulse * strength;
            cur.glow_color = Col::from_rgb(cfg.record_color);
            animating = true;
        }

        // Temblor al acercarte a tu máximo
        let mut global = (0.0, 0.0);
        let tremble = tremble_amount(cfg, t);
        if tremble > 0.0 {
            animating = true;
            let inten = cfg.tremble_intensity / 100.0;
            let amp = cap * 0.075 * tremble * inten;
            let rate = 40.0 * (cfg.tremble_speed as f64 / 100.0).max(0.25);
            let q = (now * rate).floor() / rate;
            let dx = (amp as f64 * ((q * 61.7).sin() * 0.7 + (q * 127.3 + 1.7).sin() * 0.5) / 1.2) as f32;
            let dy = (amp as f64 * ((q * 53.1 + 0.6).sin() * 0.7 + (q * 113.9 + 2.9).sin() * 0.5) / 1.2) as f32;
            let ang = if cfg.tremble_rotate { (6.0 * tremble as f64 * inten as f64 * (q * 47.3 + 0.3).sin()) as f32 } else { 0.0 };
            match cfg.tremble_part.as_str() {
                "all" => global = (dx, dy),
                "line" => cur.line_offset = (cur.line_offset.0 + dx, cur.line_offset.1 + dy),
                _ => {
                    cur.value_offset = (cur.value_offset.0 + dx, cur.value_offset.1 + dy);
                    cur.value_angle = ang;
                }
            }
            if cfg.tremble_tint && self.last_kind != EventKind::Death {
                let throb = (0.75 + 0.25 * (now * 2.0 * std::f64::consts::PI * (1.5 + tremble as f64 * 2.5)).sin()) as f32;
                cur.value_color = Col::lerp(cur.value_color, Col::from_rgb(cfg.tremble_color), tremble * throb);
            }
        }

        // Fin de ronda: las kills no cuentan, el número se apaga un poco
        let humil = cfg.humiliation_tint && ((cfg.ignore_humiliation && t.humiliation_active(now)) || t.prep_active(now));
        let hcol = Col::from_rgb(cfg.humiliation_color);
        if humil {
            let breathe = (0.78 + 0.12 * (now * 2.0 * std::f64::consts::PI * 0.8).sin()) as f32;
            cur.value_color = Col::lerp(cur.value_color, hcol, breathe);
            animating = true;
        }
        if cfg.humiliation_tint && recent(self.ignored_at, 700.0) {
            let a = (age(self.ignored_at, now) * 1000.0 * sp / 700.0) as f32;
            cur.value_color = Col::lerp(cur.value_color, hcol, 1.0 - a);
            cur.value_offset.0 += cap * 0.05 * (1.0 - a) * ((a * 40.0).sin());
            animating = true;
        }
        cur.prev = self.roll(1, t.current, now, cfg, sp, &mut animating);

        // --- MÁXIMO ---
        let mut max = Line::new(0, &labels.max, t.best.to_string(), text, num_best);
        if recent_record {
            if cfg.record_flash {
                max.value_color = Col::lerp(num_best, Col::from_rgb(cfg.record_color), flash(self.record_at, now, sp));
            }
            if cfg.record_pop {
                max.value_scale = pop_bounce(self.record_at, now, sp, 1.0 + (cfg.pop_size / 100.0 - 1.0) * 1.5);
            }
        } else if recent(self.best_up_at, 1400.0) {
            if cfg.kill_flash {
                max.value_color = Col::lerp(num_best, Col::from_rgb(cfg.kill_color), flash(self.best_up_at, now, sp));
            }
            if cfg.kill_pop {
                max.value_scale = pop(self.best_up_at, now, sp, cfg.pop_size / 100.0);
            }
            animating = true;
        }
        if glow_base > 0.0 {
            max.glow = glow_base;
            max.glow_color = glow_col;
        }
        if cel && cfg.record_glow {
            max.glow = cur.glow * 0.8;
            max.glow_color = Col::from_rgb(cfg.record_color);
        }
        max.spark_color = Col::from_rgb(cfg.record_color);
        if cfg.record_sparks && recent(self.record_at, 900.0) && !cfg.show_current {
            max.sparks = burst(self.record_at, now, sp, 18, 1.15, (self.record_at * 1000.0) as u64);
        }
        max.prev = self.roll(0, t.best, now, cfg, sp, &mut animating);

        // --- Extra ---
        let mut total = Line::new(2, &labels.total, t.total.to_string(), text, num_extra);
        if cfg.kill_flash {
            total.value_color = Col::lerp(num_extra, Col::from_rgb(cfg.kill_color), flash(self.kill_at, now, sp) * 0.8);
        }
        total.prev = self.roll(2, t.total, now, cfg, sp, &mut animating);
        let mut deaths = Line::new(3, &labels.deaths, t.deaths.to_string(), text, num_extra);
        if cfg.death_flash {
            deaths.value_color = Col::lerp(num_extra, Col::from_rgb(cfg.death_color), flash(self.death_at, now, sp) * 0.8);
        }
        deaths.prev = self.roll(3, t.deaths, now, cfg, sp, &mut animating);
        let kd = Line::new(4, &labels.kd, format!("{:.2}", t.kd()), text, num_extra);
        let rec_val = rec.ever.max(t.best);
        let mut record = Line::new(5, &labels.record, rec_val.to_string(), text, num_extra);
        record.prev = self.roll(5, rec_val, now, cfg, sp, &mut animating);
        if recent_record && cfg.record_flash && t.best >= rec.ever {
            record.value_color = Col::lerp(num_extra, Col::from_rgb(cfg.record_color), flash(self.record_at, now, sp));
        }
        // Récord de la clase con la que juegas
        let class_line = t.shown_class().map(|c| {
            let c = c as usize;
            let v = rec.class[c].max(t.class_best[c]);
            let mut l = Line::new(6, &labels.class_rec[c], v.to_string(), text, num_extra);
            l.prev = self.roll(6, v, now, cfg, sp, &mut animating);
            if t.current > 0 && t.current >= v && recent(self.kill_at, 1100.0) && (cfg.kill_flash || cfg.record_flash) {
                l.value_color = Col::lerp(num_extra, Col::from_rgb(cfg.record_color), flash(self.kill_at, now, sp));
            }
            l
        });

        let mut main = Vec::new();
        if cfg.current_on_top {
            if cfg.show_current {
                main.push(cur);
            }
            if cfg.show_max {
                main.push(max);
            }
        } else {
            if cfg.show_max {
                main.push(max);
            }
            if cfg.show_current {
                main.push(cur);
            }
        }
        let mut extra = Vec::new();
        if cfg.show_record {
            extra.push(record);
        }
        if cfg.show_class_record {
            if let Some(l) = class_line {
                extra.push(l);
            }
        }
        if cfg.show_total {
            extra.push(total);
        }
        if cfg.show_deaths {
            extra.push(deaths);
        }
        if cfg.show_kd {
            extra.push(kd);
        }
        let mut all = Vec::new();
        if cfg.position.starts_with("top") {
            all.extend(main);
            all.extend(extra);
        } else {
            all.extend(extra);
            all.extend(main);
        }

        // Atenuar cuando no pasa nada
        let mut alpha = 1.0;
        if cfg.idle_fade {
            let idle = now - self.last_event_at - cfg.idle_seconds as f64;
            if idle > 0.0 {
                let p = (idle / 0.6).min(1.0) as f32;
                alpha = 1.0 + (cfg.idle_opacity / 100.0 - 1.0) * (p * p * (3.0 - 2.0 * p));
                if p < 1.0 {
                    animating = true;
                }
            } else {
                // despertar suave
                let since = now - self.last_event_at;
                if since < 0.25 && since >= 0.0 {
                    animating = true;
                }
            }
        }
        Frame { lines: all, global_offset: global, alpha, animating }
    }
}

// ------------------------------------------------------------------ ventana

pub struct OverlayWindow {
    pub hwnd: HWND,
    dib: Option<Dib>,
    pub shown: bool,
    last_key: u64,
    last_topmost: f64,
    pub last_rect: RECT,
}

impl OverlayWindow {
    pub fn new(hwnd: HWND) -> OverlayWindow {
        OverlayWindow { hwnd, dib: None, shown: false, last_key: 0, last_topmost: 0.0, last_rect: RECT::default() }
    }

    /// Pinta el contador si ha cambiado algo (`key` resume todo lo que se dibuja).
    pub fn present(&mut self, key: u64, make: &mut dyn FnMut() -> Option<(Pixmap, i32, i32)>, area_x: i32, area_y: i32, alpha: u8) {
        if key != self.last_key || !self.shown {
            match make() {
                Some((pm, ox, oy)) => {
                    if !Dib::ensure(&mut self.dib, pm.width() as i32, pm.height() as i32) {
                        return;
                    }
                    let dib = self.dib.as_mut().unwrap();
                    dib.upload(&pm);
                    let x = area_x + ox;
                    let y = area_y + oy;
                    dib.update_layered(self.hwnd, x, y, alpha);
                    self.last_rect = RECT { left: x, top: y, right: x + dib.w, bottom: y + dib.h };
                    self.last_key = key;
                }
                None => {
                    self.hide();
                    return;
                }
            }
        }
        let now = util::now();
        if !self.shown || now - self.last_topmost > 2.0 {
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            self.last_topmost = now;
        }
        self.shown = true;
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
        self.last_key = 0;
    }
}
