// Lógica de rachas: interpreta las líneas que TF2 escribe en console.log.
use crate::classes;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Kill,
    RecordBroken,
    Death,
    TeamChange,
    NewMatch,
    /// Kill o muerte en la humillación de fin de ronda: no cuenta
    Ignored,
    /// Se ha detectado la humillación tarde y se descuentan kills/muertes ya contadas
    Adjust,
}

#[derive(Clone, Copy, Debug)]
pub struct StreakEvent {
    pub kind: EventKind,
    /// Racha después del evento
    pub streak: u32,
    /// Racha perdida (muerte / cambio de equipo)
    pub lost: u32,
    /// El máximo ha subido con esta kill
    pub best_up: bool,
    /// Clase con la que jugabas (si se sabe)
    pub class: Option<u8>,
    /// Adjust: kills y muertes que se descuentan
    pub kills_removed: u32,
    pub deaths_removed: u32,
    /// Adjust: hace cuántos segundos empezó lo que se descuenta
    pub age: f32,
}

impl StreakEvent {
    fn new(kind: EventKind, streak: u32, lost: u32, best_up: bool, class: Option<u8>) -> StreakEvent {
        StreakEvent { kind, streak, lost, best_up, class, kills_removed: 0, deaths_removed: 0, age: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentKind {
    NewMatch,
    LeftMatch,
    Kill,
    Record,
    Building,
    Death,
    Suicide,
    TeamChange,
    TeamChangeIgnored,
    /// Fin de ronda detectado (n = kills descontadas)
    Humiliation,
    HumiliationKill,
    HumiliationDeath,
    /// Kill o muerte en el calentamiento o la preparación
    WarmupKill,
    WarmupDeath,
    /// Récord de clase de siempre (text = clase)
    ClassRecord,
}

#[derive(Clone, Debug)]
pub struct RecentEntry {
    pub time: String,
    pub kind: RecentKind,
    pub text: String,
    pub n: u32,
}

/// Equipos deducidos del killfeed: si A mata a B, están en equipos distintos.
#[derive(Clone, Debug, Default)]
struct Teams {
    idx: HashMap<String, usize>,
    parent: Vec<usize>,
    /// 1 = equipo contrario al de su padre
    parity: Vec<u8>,
}

impl Teams {
    fn clear(&mut self) {
        self.idx.clear();
        self.parent.clear();
        self.parity.clear();
    }

    fn node(&mut self, name: &str) -> usize {
        if let Some(&i) = self.idx.get(name) {
            return i;
        }
        let i = self.parent.len();
        self.parent.push(i);
        self.parity.push(0);
        self.idx.insert(name.to_string(), i);
        i
    }

    fn find(&mut self, x: usize) -> (usize, u8) {
        let mut path = Vec::new();
        let mut cur = x;
        let mut par = 0u8;
        while self.parent[cur] != cur {
            path.push(cur);
            par ^= self.parity[cur];
            cur = self.parent[cur];
        }
        let root = cur;
        let mut acc = par;
        for n in path {
            let p = self.parity[n];
            self.parent[n] = root;
            self.parity[n] = acc;
            acc ^= p;
        }
        (root, par)
    }

    fn find_ro(&self, x: usize) -> (usize, u8) {
        let mut cur = x;
        let mut par = 0u8;
        while self.parent[cur] != cur {
            par ^= self.parity[cur];
            cur = self.parent[cur];
        }
        (cur, par)
    }

    /// `diff` 0 = mismo equipo, 1 = rivales. Devuelve false si contradice lo que se sabía.
    fn relate(&mut self, a: &str, b: &str, diff: u8) -> bool {
        if self.parent.len() > 600 {
            self.clear();
        }
        let (ia, ib) = (self.node(a), self.node(b));
        let (ra, pa) = self.find(ia);
        let (rb, pb) = self.find(ib);
        if ra == rb {
            return (pa ^ pb) == diff;
        }
        self.parent[ra] = rb;
        self.parity[ra] = pa ^ pb ^ diff;
        true
    }

    /// Some(0) = mismo equipo, Some(1) = rivales, None = no se sabe
    fn relation(&self, a: &str, b: &str) -> Option<u8> {
        if a == b {
            return Some(0);
        }
        let (ia, ib) = (*self.idx.get(a)?, *self.idx.get(b)?);
        let (ra, pa) = self.find_ro(ia);
        let (rb, pb) = self.find_ro(ib);
        if ra == rb {
            Some(pa ^ pb)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
struct FeedKill {
    t: f64,
    killer: String,
    victim: String,
    crit: bool,
    /// Muertes que no pueden ser crítico (centinela, sangrado, mapa...)
    neutral: bool,
    /// Armas que hacen crítico solas (puñaladas, headshots...): no son prueba de nada
    natural: bool,
}

#[derive(Clone, Debug)]
struct Humiliation {
    until: f64,
    /// Un jugador del equipo ganador
    winner: String,
}

/// Calentamiento ("esperando jugadores") y preparación: las kills no cuentan
#[derive(Clone, Debug)]
struct Prep {
    /// Desde aquí debería haber calma: muchas kills seguidas = la ronda ya está en marcha
    calm_from: f64,
    until: f64,
    /// Empezó al entrar en una partida nueva (y no con una ronda nueva)
    fresh: bool,
}

#[derive(Clone, Debug)]
struct Snap {
    current: u32,
    best: u32,
    total: u32,
    deaths: u32,
    best_at_start: u32,
    last_kind: EventKind,
    class: Option<u8>,
    last_class: Option<u8>,
    class_best: [u32; classes::COUNT],
}

#[derive(Clone, Copy, Debug)]
enum UserEv {
    Kill,
    Death(RecentKind),
}

const ME: &str = "\u{1}me";
/// Tiempo máximo entre dos kills de la misma ráfaga de fin de ronda
const BURST_GAP: f64 = 8.0;
/// Con esta gente o menos al entrar, la partida está empezando (en Casual son 24)
const FRESH_PLAYERS: u32 = 16;
/// En la preparación los equipos están separados: tantas kills en tan poco tiempo son juego real
const LIVE_KILLS: usize = 5;
const LIVE_WINDOW: f64 = 20.0;
/// Mapas cp_ con preparación (los cp_ simétricos no tienen)
const SETUP_CP: [&str; 18] = [
    "dustbowl", "gravelpit", "gorge", "steel", "egypt", "junction", "mountainlab", "mossrock", "mercenarypark", "snowplow", "manor", "degrootkeep",
    "sulfur", "hadal", "altitude", "overgrown", "fortezza", "hardwood",
];

/// ¿El mapa empieza las rondas con tiempo de preparación?
fn has_setup(map: &str) -> bool {
    let m = map.rsplit('/').next().unwrap_or(map).to_lowercase();
    if m.starts_with("pl_") {
        return true;
    }
    m.strip_prefix("cp_").map(|r| SETUP_CP.iter().any(|x| r.starts_with(x))).unwrap_or(false)
}

#[derive(Clone, Debug)]
pub struct Tracker {
    pub current: u32,
    pub best: u32,
    pub total: u32,
    pub deaths: u32,
    /// Máximo que había cuando empezó la racha actual
    pub best_at_start: u32,
    pub in_match: bool,
    pub map_name: String,
    pub notices_seen: u64,
    pub last_kind: EventKind,
    /// Clase de esta vida (se sabe al matar con un arma propia de una clase)
    pub class: Option<u8>,
    /// Última clase conocida
    pub last_class: Option<u8>,
    /// Mejor racha de esta partida con cada clase
    pub class_best: [u32; classes::COUNT],
    // Ajustes
    pub reset_on_team_change: bool,
    pub record_every_kill: bool,
    pub record_min_prev: u32,
    pub count_suicides: bool,
    pub ignore_humiliation: bool,
    pub protect_humiliation_death: bool,
    pub humiliation_secs: f64,
    pub humiliation_min_crits: u32,
    /// No contar en el calentamiento ni en la preparación
    pub ignore_warmup: bool,
    pub warmup_secs: f64,
    pub setup_secs: f64,
    /// Hora (segundos) de las líneas que se van a procesar
    pub clock: f64,
    /// false al releer el log entero de golpe: no hay tiempos reales
    pub timing: bool,

    pub recent: Vec<RecentEntry>,
    pub events: Vec<StreakEvent>,
    names: Vec<String>,
    building_words: Vec<String>,
    teams: Teams,
    feed: VecDeque<FeedKill>,
    humil: Option<Humiliation>,
    last_capture: f64,
    hist: VecDeque<(f64, Snap, UserEv)>,
    prep: Option<Prep>,
    prep_kills: VecDeque<f64>,
    connecting: bool,
}

impl Default for Tracker {
    fn default() -> Self {
        Tracker {
            current: 0,
            best: 0,
            total: 0,
            deaths: 0,
            best_at_start: 0,
            in_match: false,
            map_name: String::new(),
            notices_seen: 0,
            last_kind: EventKind::NewMatch,
            class: None,
            last_class: None,
            class_best: [0; classes::COUNT],
            reset_on_team_change: true,
            record_every_kill: false,
            record_min_prev: 1,
            count_suicides: true,
            ignore_humiliation: true,
            protect_humiliation_death: true,
            humiliation_secs: 15.0,
            humiliation_min_crits: 3,
            ignore_warmup: true,
            warmup_secs: 40.0,
            setup_secs: 60.0,
            clock: 0.0,
            timing: true,
            recent: Vec::new(),
            events: Vec::new(),
            names: Vec::new(),
            building_words: Vec::new(),
            teams: Teams::default(),
            feed: VecDeque::new(),
            humil: None,
            last_capture: -1.0e9,
            hist: VecDeque::new(),
            prep: None,
            prep_kills: VecDeque::new(),
            connecting: false,
        }
    }
}

// Prefijos del chat ("*MUERTO* ", "(EQUIPO) "...). Ojo: "(1)Nombre" es un nombre repetido, no chat.
const CHAT_PREFIXES: [&str; 14] = [
    "*MUERTO*", "*DEAD*", "*SPEC*", "*ESPEC", "*ESPECTADOR*", "*CORPSE*", "(EQUIPO)", "(TEAM)", "(Equipo)", "(Team)", "*МЕРТВ", "*TOT*", "*MORTO*", "*MORT*",
];

fn looks_like_chat(s: &str) -> bool {
    if s.contains(": ") || s.contains(" :  ") {
        return true;
    }
    CHAT_PREFIXES.iter().any(|p| s.starts_with(p))
}

/// "12/20/2026 - 21:15:03: " (con con_timestamp activado)
fn strip_timestamp(line: &str) -> &str {
    let b = line.as_bytes();
    // m/d/yyyy - h:mm:ss:
    let mut i = 0;
    let digits = |i: &mut usize, min: usize, max: usize| -> bool {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() && *i - s < max {
            *i += 1;
        }
        *i - s >= min
    };
    if !digits(&mut i, 1, 2) || i >= b.len() || b[i] != b'/' {
        return line;
    }
    i += 1;
    if !digits(&mut i, 1, 2) || i >= b.len() || b[i] != b'/' {
        return line;
    }
    i += 1;
    if !digits(&mut i, 4, 4) || !line[i..].starts_with(" - ") {
        return line;
    }
    i += 3;
    if !digits(&mut i, 1, 2) || i >= b.len() || b[i] != b':' {
        return line;
    }
    i += 1;
    if !digits(&mut i, 2, 2) || i >= b.len() || b[i] != b':' {
        return line;
    }
    i += 1;
    if !digits(&mut i, 2, 2) || !line[i..].starts_with(": ") {
        return line;
    }
    &line[i + 2..]
}

// Palabras para reconocer cambios de equipo en los idiomas de TF2
const TEAM_WORDS: [&str; 16] = [
    "team", "equipo", "equipe", "équipe", "команд", "drużyn", "druzyn", "takım", "takim", "squadra", "mannschaft", "队", "隊", "チーム", "팀", "tým",
];
const MOVE_WORDS: [&str; 44] = [
    "joined", "join ", "moved", "assigned", "switched", "swapped", "autobalanced", "balanced", "changed", "pasado", "unido", "cambiado", "movido", "ido al",
    "asignad", "trasladad", "une al", "cambia de", "entrou", "trocou", "transferid", "rejoint", "déplacé", "deplace", "changé", "beigetreten", "verschoben",
    "gewechselt", "присоедин", "переведен", "переведён", "перемещ", "перешел", "перешёл", "dołącz", "przenies", "katıl", "geçti", "unito", "spostat", "加入",
    "移到", "移動", "이동",
];

fn has_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

/// ¿Lo que va detrás del nombre de un jugador es un cambio de equipo?
fn is_team_change_phrase(rest: &str) -> bool {
    let l = rest.to_lowercase();
    if l.len() > 160 {
        return false;
    }
    has_any(&l, &TEAM_WORDS) && has_any(&l, &MOVE_WORDS)
}

/// "Se han cambiado los equipos.": empieza una ronda nueva con los bandos cambiados
fn is_teams_swapped(line: &str) -> bool {
    let l = line.trim_start_matches(['¡', '*', ' ']).to_lowercase();
    ["teams ", "los equipos", "se han", "as equipes", "les équipes", "die teams", "команды", "drużyny"].iter().any(|s| l.starts_with(s))
}

/// Avisos sin nombre que te afectan a ti (o a todos).
fn is_self_team_change(line: &str) -> bool {
    let l = line.trim_start_matches(['¡', '*', ' ']).to_lowercase();
    let starts = [
        "you have been", "you were", "you are being", "teams have been", "teams were", "has sido", "te han", "se te ha", "los equipos", "se han cambiado los equipos",
        "se han intercambiado los equipos", "você foi", "as equipes", "vous avez été", "les équipes", "du wurdest", "die teams", "вы были", "вас перевели", "команды", "zostałeś", "drużyny",
    ];
    if !starts.iter().any(|s| l.starts_with(s)) {
        return false;
    }
    if l.starts_with("teams ") || l.starts_with("los equipos") || l.starts_with("se han") || l.starts_with("as equipes") || l.starts_with("les équipes") || l.starts_with("die teams") || l.starts_with("команды") || l.starts_with("drużyny") {
        return has_any(&l, &["switched", "swapped", "cambiado", "intercambiado", "trocad", "invers", "échang", "getauscht", "gewechselt", "поменял", "zamien"]);
    }
    has_any(&l, &TEAM_WORDS) && has_any(&l, &MOVE_WORDS)
}

fn split_weapon(rest: &str) -> (&str, &str) {
    if let Some(w) = rest.rfind(" with ") {
        if w > 0 {
            let wp = &rest[w + 6..];
            if !wp.is_empty() && !wp.contains(' ') {
                return (&rest[..w], wp);
            }
        }
    }
    (rest, "")
}

/// Armas que hacen crítico en partida normal: puñaladas, headshots, críticos guardados...
fn natural_crit_weapon(w: &str) -> bool {
    let w = w.to_ascii_lowercase();
    w.starts_with("sniperrifle")
        || w.starts_with("tf_projectile_arrow")
        || w.starts_with("robot_arm")
        || matches!(
            w.as_str(),
            "knife" | "eternal_reward" | "kunai" | "big_earner" | "spy_cicle" | "black_rose" | "sharp_dresser" | "voodoo_pin" | "ambassador" | "diamondback" | "awper_hand"
                | "machina" | "player_penetration" | "sydney_sleeper" | "bazaar_bargain" | "pro_rifle" | "the_classic" | "shooting_star" | "huntsman" | "compound_bow"
                | "frontier_justice" | "manmelter" | "flaregun" | "scorch_shot" | "detonator" | "market_gardener" | "sword" | "claidheamohmor" | "headtaker"
                | "persian_persuader" | "nessieclub" | "demokatana" | "battleaxe" | "bushwacka" | "axtinguisher" | "phlogistinator" | "ullapool_caber"
                | "ullapool_caber_explosion" | "backburner"
        )
}

/// Muertes que nunca salen como crítico aunque el que mata tenga críticos asegurados.
fn neutral_weapon(w: &str) -> bool {
    let w = w.to_ascii_lowercase();
    w.is_empty()
        || w.starts_with("obj_")
        || w.starts_with("deflect_")
        || w.starts_with("taunt_")
        || w.starts_with("env_")
        || w.starts_with("trigger_")
        || w.starts_with("prop_")
        || matches!(
            w.as_str(),
            "wrangler_kill" | "bleed_kill" | "tf_generic_bomb" | "tf_pumpkin_bomb" | "world" | "player" | "telefrag" | "mantreads" | "rocketpack_stomp" | "robot_arm_blender_kill" | "frontier_kill" | "armageddon"
        )
}

impl Tracker {
    /// La racha actual ya supera el máximo que había al empezarla
    pub fn record_run(&self) -> bool {
        self.current > 0 && self.current > self.best_at_start
    }

    pub fn set_names(&mut self, list: &[String]) {
        let mut v: Vec<String> = list.iter().filter(|s| !s.is_empty()).cloned().collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.len()));
        v.dedup();
        self.names = v;
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn set_building_words(&mut self, csv: &str) {
        self.building_words = csv.split([',', ';']).map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect();
    }

    /// Clase que se muestra (la de esta vida o la última conocida)
    pub fn shown_class(&self) -> Option<u8> {
        self.class.or(self.last_class)
    }

    /// ¿Estamos en la humillación de fin de ronda?
    pub fn humiliation_active(&self, now: f64) -> bool {
        self.humil.as_ref().map(|h| now < h.until).unwrap_or(false)
    }

    /// ¿Calentamiento o preparación? (las kills no cuentan)
    pub fn prep_active(&self, now: f64) -> bool {
        self.ignore_warmup && self.prep.as_ref().map(|p| now < p.until).unwrap_or(false)
    }

    /// Partida nueva: calentamiento y, si el mapa la tiene, preparación
    fn start_warmup(&mut self) {
        if !self.timing || !self.ignore_warmup {
            return;
        }
        let calm_from = self.clock + self.warmup_secs;
        let until = calm_from + if has_setup(&self.map_name) { self.setup_secs } else { 0.0 };
        self.prep = Some(Prep { calm_from, until, fresh: true });
        self.prep_kills.clear();
    }

    /// Ronda nueva en un mapa con preparación
    fn start_setup(&mut self, from: f64) {
        if !self.timing || !self.ignore_warmup || !has_setup(&self.map_name) {
            return;
        }
        self.prep = Some(Prep { calm_from: from, until: from + self.setup_secs, fresh: false });
        self.prep_kills.clear();
    }

    /// Una kill cualquiera: si hay demasiadas en plena preparación, la ronda ya ha empezado
    fn prep_kill_seen(&mut self) {
        let calm_from = match &self.prep {
            Some(p) => p.calm_from,
            None => return,
        };
        if self.clock < calm_from {
            return;
        }
        while self.prep_kills.front().map(|t| self.clock - t > LIVE_WINDOW).unwrap_or(false) {
            self.prep_kills.pop_front();
        }
        self.prep_kills.push_back(self.clock);
        if self.prep_kills.len() >= LIVE_KILLS {
            self.prep = None;
        }
    }

    pub fn reset_all(&mut self) {
        self.prep = None;
        self.current = 0;
        self.best = 0;
        self.total = 0;
        self.deaths = 0;
        self.best_at_start = 0;
        self.last_kind = EventKind::NewMatch;
        self.class = None;
        self.class_best = [0; classes::COUNT];
        self.teams.clear();
        self.feed.clear();
        self.humil = None;
        self.hist.clear();
        self.last_capture = -1.0e9;
    }

    /// Para la vista previa de los ajustes
    pub fn set_demo(&mut self, best: u32, current: u32, total: u32, deaths: u32) {
        self.best = best.max(current);
        self.current = current;
        self.total = total;
        self.deaths = deaths;
        self.best_at_start = best;
        self.in_match = true;
        self.last_kind = EventKind::Kill;
        self.class = Some(4);
        self.last_class = Some(4);
        self.class_best = [0; classes::COUNT];
        self.class_best[4] = best.max(current);
        self.humil = None;
        self.prep = None;
        self.events.clear();
    }

    /// Vídeo promocional / vista previa: fin de ronda hasta `until`
    pub fn demo_humiliation(&mut self, until: f64) {
        self.humil = Some(Humiliation { until, winner: ME.to_string() });
    }

    /// Vídeo promocional: una kill que no cuenta (fin de ronda)
    pub fn demo_ignored_kill(&mut self) {
        let cur = self.current;
        self.emit(StreakEvent::new(EventKind::Ignored, cur, 0, false, self.shown_class()));
    }

    pub fn manual_kill(&mut self) {
        self.on_kill("(demo)", "");
    }
    pub fn manual_death(&mut self) {
        self.on_death(RecentKind::Death, "demo");
    }
    pub fn manual_team_change(&mut self) {
        self.on_team_change("demo");
    }

    pub fn kd(&self) -> f32 {
        self.total as f32 / (self.deaths.max(1)) as f32
    }

    fn emit(&mut self, e: StreakEvent) {
        self.events.push(e);
        if self.events.len() > 2000 {
            self.events.drain(0..1000);
        }
    }

    pub fn add_recent(&mut self, kind: RecentKind, text: &str, n: u32) {
        self.recent.push(RecentEntry { time: crate::util::clock_hms(), kind, text: text.to_string(), n });
        if self.recent.len() > 14 {
            self.recent.remove(0);
        }
    }

    fn new_match(&mut self, map: Option<&str>) {
        if map.is_none() && self.in_match && self.current == 0 && self.best == 0 && self.total == 0 && self.deaths == 0 {
            return;
        }
        self.reset_all();
        self.in_match = true;
        if let Some(m) = map {
            self.map_name = m.to_string();
        }
        let mn = self.map_name.clone();
        self.add_recent(RecentKind::NewMatch, &mn, 0);
        self.emit(StreakEvent::new(EventKind::NewMatch, 0, 0, false, None));
    }

    pub fn process_line(&mut self, raw: &str) {
        let line = strip_timestamp(raw.trim_end_matches(['\r', '\n', ' ', '\t']));
        if line.is_empty() {
            return;
        }
        if let Some(h) = &self.humil {
            if self.clock >= h.until {
                // Tras la humillación empieza otra ronda, con su preparación
                let from = h.until;
                self.humil = None;
                self.start_setup(from);
            }
        }
        if self.prep.as_ref().map(|p| self.clock >= p.until).unwrap_or(false) {
            self.prep = None;
        }
        // Carga de mapa / conexión a un servidor = partida nueva
        if let Some(m) = line.strip_prefix("Map: ") {
            // Mapa nuevo sin haberse conectado a otro servidor: la partida empieza de cero
            let fresh = self.in_match && !self.connecting;
            self.connecting = false;
            self.new_match(Some(m.trim()));
            if fresh {
                self.start_warmup();
            }
            return;
        }
        if let Some(r) = line.strip_prefix("Players: ") {
            let n = r.split('/').next().and_then(|x| x.trim().parse::<u32>().ok());
            if n.map(|n| n <= FRESH_PLAYERS).unwrap_or(false) && self.in_match && self.prep.is_none() && self.total == 0 && self.deaths == 0 {
                self.start_warmup();
            }
            return;
        }
        if line.starts_with("Connecting to ") {
            self.connecting = true;
        }
        if line == "Client reached server_spawn." || line.starts_with("---- Host_NewGame") {
            self.new_match(None);
            return;
        }
        // Tu propio aviso de conexión: ya has terminado de cargar, el tiempo cuenta desde aquí
        if self.prep.as_ref().map(|p| p.fresh && self.clock < p.calm_from + 60.0).unwrap_or(false) && self.is_my_connection(line) {
            self.start_warmup();
            return;
        }
        if self.try_death_notice(line) {
            return;
        }
        if self.try_capture(line) || self.try_defend(line) {
            return;
        }
        if self.try_team_change(line) {
            return;
        }
        // Salir de la partida (para ocultar el contador en el menú principal)
        if line.starts_with("Disconnect")
            || line.starts_with("Sending request to abandon")
            || line.starts_with("Server shutting down")
            || line.starts_with("Connection to server timed out")
            || line.contains("CTFGCClientSystem::ShutdownGC")
        {
            if self.in_match {
                self.add_recent(RecentKind::LeftMatch, "", 0);
            }
            self.in_match = false;
            self.humil = None;
            self.prep = None;
        }
    }

    fn is_my_connection(&self, line: &str) -> bool {
        self.names.iter().any(|me| {
            line.strip_prefix(me.as_str()).and_then(|r| r.strip_prefix(' ')).map_or(false, |r| {
                let r = r.to_lowercase();
                r.len() < 60
                    && has_any(&r, &["connected", "joined the game", "conectado", "conectou", "entrou", "connect", "conness", "verbunden", "beigetreten", "подключ", "під'єдн", "połącz", "dołącz", "bağlan", "katıl", "连接", "接続", "접속", "연결"])
            })
        })
    }

    /// "X defended el primer punto for team #2"
    fn try_defend(&mut self, line: &str) -> bool {
        match line.find(" defended ") {
            Some(p) if p > 0 && line.contains(" for team #") && !looks_like_chat(&line[..p]) => {
                self.prep = None;
                true
            }
            _ => false,
        }
    }

    /// "a, b, c captured #pl_x_perimeter for team #3"
    fn try_capture(&mut self, line: &str) -> bool {
        let p = match line.find(" captured ") {
            Some(p) if p > 0 => p,
            _ => return false,
        };
        if !line.contains(" for team #") || looks_like_chat(&line[..p]) {
            return false;
        }
        self.last_capture = self.clock;
        self.prep = None; // solo se puede capturar con la ronda en marcha
        let who: Vec<String> = line[..p].split(", ").map(|s| self.key(s)).collect();
        for w in who.iter().skip(1) {
            if !self.teams.relate(&who[0], w, 0) {
                self.teams.clear();
            }
        }
        true
    }

    fn try_team_change(&mut self, line: &str) -> bool {
        if line.contains(": ") {
            return false; // chat
        }
        if is_self_team_change(line) {
            self.humil = None;
            if is_teams_swapped(line) {
                let now = self.clock;
                self.start_setup(now);
            }
            self.on_team_change(line);
            return true;
        }
        let mut l = line;
        for p in ["Player ", "El jugador ", "Jugador ", "Игрок ", "Spieler ", "Le joueur ", "O jogador ", "Gracz "] {
            if let Some(r) = l.strip_prefix(p) {
                l = r;
                break;
            }
        }
        let names = self.names.clone();
        for me in &names {
            if let Some(rest) = l.strip_prefix(me.as_str()) {
                if let Some(rest) = rest.strip_prefix(' ') {
                    if is_team_change_phrase(rest) {
                        self.humil = None;
                        self.on_team_change(rest);
                        return true;
                    }
                }
            }
        }
        false
    }

    // Formatos que escribe TF2 en la consola:
    //   "Asesino killed Víctima with arma."   (+ " (crit)")
    //   "Asesino killed Víctima"               (sin arma)
    //   "Víctima suicided."  /  "Víctima died."
    // El chat sale como "[*MUERTO* ][(EQUIPO) ]Nombre: mensaje" y se ignora.
    fn try_death_notice(&mut self, line: &str) -> bool {
        let crit = line.ends_with(" (crit)");
        let body = line.strip_suffix(" (crit)").unwrap_or(line);

        let victim_only = body.strip_suffix(" suicided.").or_else(|| body.strip_suffix(" died."));
        if let Some(v) = victim_only {
            if v.is_empty() || looks_like_chat(v) {
                return false;
            }
            self.notices_seen += 1;
            self.in_match = true;
            if self.is_me(v) && self.count_suicides {
                self.user_death(RecentKind::Suicide, "");
            }
            return true;
        }

        let k = match body.find(" killed ") {
            Some(k) if k > 0 => k,
            _ => return false,
        };
        let core = body.strip_suffix('.').unwrap_or(body);

        // ¿Kill tuya?  "<tú> killed <víctima>[ with <arma>]"
        let names = self.names.clone();
        for me in &names {
            let prefix = format!("{} killed ", me);
            if let Some(rest) = core.strip_prefix(prefix.as_str()) {
                let (victim, weapon) = split_weapon(rest);
                self.notices_seen += 1;
                self.in_match = true;
                if self.is_me(victim) {
                    if self.count_suicides {
                        self.user_death(RecentKind::Suicide, "");
                    }
                    return true;
                }
                let (v, w) = (victim.to_string(), weapon.to_string());
                let vk = self.victim_key(&v);
                self.observe_kill(ME.to_string(), vk, &w, crit);
                if self.is_building(&v) {
                    self.add_recent(RecentKind::Building, &v, 0);
                    return true;
                }
                self.user_kill(&v, &w);
                return true;
            }
        }

        // Un mensaje de chat que contiene " killed " no es un aviso del killfeed
        if looks_like_chat(&body[..k]) {
            return false;
        }

        // ¿Te han matado?  "<asesino> killed <tú>[ with <arma>]"
        for me in &names {
            let mid = format!(" killed {}", me);
            let mut idx: Option<usize> = None;
            let mut weapon = "";
            if core.ends_with(mid.as_str()) {
                idx = Some(core.len() - mid.len());
            } else {
                let with = format!("{} with ", mid);
                if let Some(w) = core.rfind(with.as_str()) {
                    let wp = &core[w + with.len()..];
                    if w > 0 && !wp.is_empty() && !wp.contains(' ') {
                        idx = Some(w);
                        weapon = wp;
                    }
                }
            }
            if let Some(i) = idx {
                if i > 0 {
                    self.notices_seen += 1;
                    self.in_match = true;
                    let killer = core[..i].to_string();
                    let w = weapon.to_string();
                    let kk = self.key(&killer);
                    self.observe_kill(kk, ME.to_string(), &w, crit);
                    self.user_death(RecentKind::Death, &killer);
                    return true;
                }
            }
        }

        // Muerte entre otros jugadores: seguimos en partida
        self.notices_seen += 1;
        self.in_match = true;
        let killer = &core[..k];
        let (victim, weapon) = split_weapon(&core[k + 8..]);
        let (kk, vk, w) = (self.key(killer), self.victim_key(victim), weapon.to_string());
        self.observe_kill(kk, vk, &w, crit);
        true
    }

    fn is_me(&self, n: &str) -> bool {
        self.names.iter().any(|m| m == n)
    }

    /// Nombre con el que se guarda un jugador (tú siempre eres el mismo)
    fn key(&self, n: &str) -> String {
        if self.is_me(n) {
            ME.to_string()
        } else {
            n.to_string()
        }
    }

    /// "Sentry Gun (Dueño)" cuenta como el dueño para saber de qué equipo es
    fn victim_key(&self, victim: &str) -> String {
        if self.is_building(victim) {
            if let Some(open) = victim.find(" (") {
                return self.key(&victim[open + 2..victim.len() - 1]);
            }
        }
        self.key(victim)
    }

    fn is_building(&self, victim: &str) -> bool {
        // Edificios en el killfeed: "Sentry Gun (Dueño)"
        if !victim.ends_with(')') {
            return false;
        }
        let open = match victim.find(" (") {
            Some(i) if i > 0 => i,
            _ => return false,
        };
        let obj = victim[..open].to_lowercase();
        self.building_words.iter().any(|w| obj.contains(w.as_str()))
    }

    // ---------------------------------------------------------- fin de ronda

    /// Apunta una muerte del killfeed y mira si ha empezado la humillación de fin de ronda.
    fn observe_kill(&mut self, killer: String, victim: String, weapon: &str, crit: bool) {
        if killer == victim {
            return;
        }
        self.prep_kill_seen();
        if !self.teams.relate(&killer, &victim, 1) {
            // Alguien ha cambiado de equipo: se empieza de cero
            self.teams.clear();
            self.teams.relate(&killer, &victim, 1);
        }
        if !self.timing || !self.ignore_humiliation {
            return;
        }
        let neutral = neutral_weapon(weapon);
        let natural = natural_crit_weapon(weapon);
        while self.feed.len() >= 48 || self.feed.front().map(|f| self.clock - f.t > 40.0).unwrap_or(false) {
            self.feed.pop_front();
        }
        self.feed.push_back(FeedKill { t: self.clock, killer: killer.clone(), victim, crit, neutral, natural });
        // Si mata alguien del equipo perdedor (o sin crítico), la ronda ya ha vuelto a empezar
        if let Some(h) = &self.humil {
            if self.teams.relation(&killer, &h.winner) == Some(1) || (!crit && !neutral) {
                self.humil = None;
            }
        }
        if self.humil.is_none() {
            if let Some(t0) = self.detect_humiliation() {
                self.start_humiliation(t0, killer);
            }
        }
    }

    /// Al acabar la ronda el equipo perdedor no puede atacar y el ganador lo mata todo con
    /// críticos. TF2 no escribe nada al acabar la ronda, así que se busca ese patrón: varias
    /// kills seguidas, todas con crítico, todas del mismo equipo y ninguna del otro.
    /// Las puñaladas y los headshots ya son crítico en partida normal: no cuentan como prueba.
    /// Devuelve cuándo empezó la ráfaga.
    fn detect_humiliation(&self) -> Option<f64> {
        let last = self.feed.back()?;
        if !last.crit || last.neutral || last.natural {
            return None;
        }
        let winner = last.killer.as_str();
        let mut crits = 0u32;
        let mut killers: Vec<&str> = Vec::new();
        let mut victims: Vec<&str> = Vec::new();
        let mut all_killers: Vec<&str> = Vec::new();
        let mut start = last.t;
        let mut prev_t = last.t;
        for k in self.feed.iter().rev() {
            if prev_t - k.t > BURST_GAP {
                break;
            }
            if self.teams.relation(&k.killer, winner) != Some(0) {
                break;
            }
            // Los perdedores no matan: nadie puede ser asesino y víctima en la misma ráfaga
            if victims.contains(&k.killer.as_str()) || all_killers.contains(&k.victim.as_str()) {
                break;
            }
            if !k.crit && !k.neutral {
                break;
            }
            if k.crit && !k.neutral {
                start = k.t;
                if !k.natural {
                    crits += 1;
                    if !killers.contains(&k.killer.as_str()) {
                        killers.push(&k.killer);
                    }
                }
            }
            victims.push(&k.victim);
            all_killers.push(&k.killer);
            prev_t = k.t;
        }
        let mut need = self.humiliation_min_crits.max(2);
        // Justo después de capturar el último punto basta con menos
        if self.last_capture > start - 12.0 && self.last_capture <= last.t {
            need = (need - 1).max(2);
        }
        if crits >= need && (killers.len() >= 2 || crits >= need + 2) {
            Some(start)
        } else {
            None
        }
    }

    fn snap(&self) -> Snap {
        Snap {
            current: self.current,
            best: self.best,
            total: self.total,
            deaths: self.deaths,
            best_at_start: self.best_at_start,
            last_kind: self.last_kind,
            class: self.class,
            last_class: self.last_class,
            class_best: self.class_best,
        }
    }

    fn restore(&mut self, s: &Snap) {
        self.current = s.current;
        self.best = s.best;
        self.total = s.total;
        self.deaths = s.deaths;
        self.best_at_start = s.best_at_start;
        self.last_kind = s.last_kind;
        self.class = s.class;
        self.last_class = s.last_class;
        self.class_best = s.class_best;
    }

    fn push_hist(&mut self, ev: UserEv) {
        if !self.timing || !self.ignore_humiliation {
            return;
        }
        while self.hist.front().map(|h| self.clock - h.0 > 40.0).unwrap_or(false) || self.hist.len() > 64 {
            self.hist.pop_front();
        }
        let s = self.snap();
        self.hist.push_back((self.clock, s, ev));
    }

    fn start_humiliation(&mut self, t0: f64, winner: String) {
        self.humil = Some(Humiliation { until: t0 + self.humiliation_secs, winner });
        let i = match self.hist.iter().position(|h| h.0 >= t0 - 0.001) {
            Some(i) => i,
            None => {
                self.add_recent(RecentKind::Humiliation, "", 0);
                return;
            }
        };
        // Se vuelve a como estaba todo antes de la primera kill/muerte de la ráfaga
        let undo: Vec<(f64, Snap, UserEv)> = self.hist.drain(i..).collect();
        let class_now = self.class;
        let last_class_now = self.last_class;
        self.restore(&undo[0].1);
        let (mut kills, mut deaths) = (0u32, 0u32);
        for (_, _, ev) in &undo {
            match ev {
                UserEv::Kill => kills += 1,
                UserEv::Death(kind) => {
                    if self.protect_humiliation_death {
                        deaths += 1;
                    } else {
                        // la muerte sigue contando, pero sin volver a avisar
                        self.current = 0;
                        self.deaths += 1;
                        self.best_at_start = self.best;
                        self.last_kind = EventKind::Death;
                        let _ = kind;
                    }
                }
            }
        }
        // La clase descubierta en la ráfaga sigue siendo válida
        self.class = class_now;
        self.last_class = last_class_now;
        let mut e = StreakEvent::new(EventKind::Adjust, self.current, 0, false, self.shown_class());
        e.kills_removed = kills;
        e.deaths_removed = deaths;
        e.age = (self.clock - t0).max(0.0) as f32;
        self.emit(e);
        self.add_recent(RecentKind::Humiliation, "", kills);
    }

    fn user_kill(&mut self, victim: &str, weapon: &str) {
        if let Some(c) = classes::from_weapon(weapon) {
            self.class = Some(c);
            self.last_class = Some(c);
        }
        if self.prep_active(self.clock) {
            let cur = self.current;
            self.emit(StreakEvent::new(EventKind::Ignored, cur, 0, false, self.shown_class()));
            let text = if weapon.is_empty() { victim.to_string() } else { format!("{} ({})", victim, weapon) };
            self.add_recent(RecentKind::WarmupKill, &text, cur);
            return;
        }
        if self.ignore_humiliation && self.humil.is_some() {
            let cur = self.current;
            self.emit(StreakEvent::new(EventKind::Ignored, cur, 0, false, self.shown_class()));
            let text = if weapon.is_empty() { victim.to_string() } else { format!("{} ({})", victim, weapon) };
            self.add_recent(RecentKind::HumiliationKill, &text, cur);
            return;
        }
        self.push_hist(UserEv::Kill);
        self.on_kill(victim, weapon);
    }

    fn user_death(&mut self, kind: RecentKind, killer: &str) {
        if self.prep_active(self.clock) {
            let cur = self.current;
            self.class = None;
            self.emit(StreakEvent::new(EventKind::Ignored, cur, 0, false, self.shown_class()));
            self.add_recent(RecentKind::WarmupDeath, killer, cur);
            return;
        }
        if self.ignore_humiliation && self.protect_humiliation_death && self.humil.is_some() {
            let cur = self.current;
            self.class = None;
            self.emit(StreakEvent::new(EventKind::Ignored, cur, 0, false, self.shown_class()));
            self.add_recent(RecentKind::HumiliationDeath, killer, cur);
            return;
        }
        self.push_hist(UserEv::Death(kind));
        self.on_death(kind, killer);
    }

    // ---------------------------------------------------------- rachas

    fn on_kill(&mut self, victim: &str, weapon: &str) {
        self.current += 1;
        self.total += 1;
        let best_up = self.current > self.best;
        if best_up {
            self.best = self.current;
        }
        let cls = self.shown_class();
        if let Some(c) = cls {
            let slot = &mut self.class_best[c as usize];
            if self.current > *slot {
                *slot = self.current;
            }
        }
        let mut celebrate = false;
        if best_up && self.best_at_start >= self.record_min_prev {
            if self.current == self.best_at_start + 1 || self.record_every_kill {
                celebrate = true;
            }
        }
        self.last_kind = if celebrate { EventKind::RecordBroken } else { EventKind::Kill };
        let cur = self.current;
        self.emit(StreakEvent::new(self.last_kind, cur, 0, best_up, cls));
        let text = if weapon.is_empty() { victim.to_string() } else { format!("{} ({})", victim, weapon) };
        self.add_recent(if celebrate { RecentKind::Record } else { RecentKind::Kill }, &text, cur);
    }

    fn on_death(&mut self, kind: RecentKind, killer: &str) {
        let lost = self.current;
        let cls = self.shown_class();
        self.current = 0;
        self.deaths += 1;
        self.best_at_start = self.best;
        self.last_kind = EventKind::Death;
        // vida nueva: puede que cambies de clase
        self.class = None;
        self.emit(StreakEvent::new(EventKind::Death, 0, lost, false, cls));
        self.add_recent(kind, killer, lost);
    }

    fn on_team_change(&mut self, why: &str) {
        if !self.reset_on_team_change {
            self.add_recent(RecentKind::TeamChangeIgnored, why, 0);
            return;
        }
        let lost = self.current;
        self.current = 0;
        self.best_at_start = self.best;
        self.last_kind = EventKind::TeamChange;
        let cls = self.shown_class();
        self.emit(StreakEvent::new(EventKind::TeamChange, 0, lost, false, cls));
        self.add_recent(RecentKind::TeamChange, why, lost);
    }
}

// ------------------------------------------------------------------ lectura de console.log

/// Lee console.log poco a poco, sin dejarlo abierto ni bloquearlo.
pub struct LogTailer {
    pub path: std::path::PathBuf,
    pub exists: bool,
    pub length: u64,
    pub modified: Option<std::time::SystemTime>,
    pub lines_read: u64,
    position: u64,
    line_buf: Vec<u8>,
    skip_partial: bool,
}

const MAX_LINE: usize = 16384;

impl LogTailer {
    pub fn new(path: std::path::PathBuf) -> LogTailer {
        LogTailer { path, exists: false, length: 0, modified: None, lines_read: 0, position: 0, line_buf: Vec::with_capacity(512), skip_partial: false }
    }

    /// Devuelve las líneas nuevas. `reset` se pone a true si el archivo se ha vaciado.
    pub fn poll(&mut self, on_line: &mut dyn FnMut(&str), reset: &mut bool) -> usize {
        use std::io::{Read, Seek, SeekFrom};
        let meta = match std::fs::metadata(&self.path) {
            Ok(m) => m,
            Err(_) => {
                self.exists = false;
                return 0;
            }
        };
        self.exists = true;
        self.length = meta.len();
        self.modified = meta.modified().ok();
        if self.length < self.position {
            // El juego ha vaciado el archivo (-conclearlog al arrancar)
            self.position = 0;
            self.line_buf.clear();
            self.skip_partial = false;
            *reset = true;
        }
        if self.length == self.position {
            return 0;
        }
        // Primera lectura de un archivo enorme: solo los últimos 32 MB
        if self.position == 0 && self.length > 48 * 1024 * 1024 {
            self.position = self.length - 32 * 1024 * 1024;
            self.skip_partial = true;
        }
        let mut f = match std::fs::File::open(&self.path) {
            Ok(f) => f,
            Err(_) => return 0,
        };
        if f.seek(SeekFrom::Start(self.position)).is_err() {
            return 0;
        }
        let mut buf = vec![0u8; 65536];
        let mut count = 0;
        loop {
            let n = match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            self.position += n as u64;
            for &b in &buf[..n] {
                if b == b'\n' {
                    if self.skip_partial {
                        self.skip_partial = false;
                        self.line_buf.clear();
                        continue;
                    }
                    let mut len = self.line_buf.len();
                    if len > 0 && self.line_buf[len - 1] == b'\r' {
                        len -= 1;
                    }
                    let line = String::from_utf8_lossy(&self.line_buf[..len]).into_owned();
                    self.line_buf.clear();
                    self.lines_read += 1;
                    count += 1;
                    on_line(&line);
                } else if self.line_buf.len() < MAX_LINE {
                    self.line_buf.push(b);
                }
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr() -> Tracker {
        let mut t = Tracker::default();
        t.set_names(&["ElTal".to_string()]);
        t.set_building_words("sentry,dispenser,teleport,sapper,centinela");
        t
    }

    fn feed(t: &mut Tracker, dt: f64, lines: &[&str]) {
        for l in lines {
            t.clock += dt;
            t.process_line(l);
        }
    }

    /// RED: ElTal, Al, Bo · BLU: X, Y, Z
    fn match_with_teams() -> Tracker {
        let mut t = tr();
        t.process_line("Map: pl_badlands");
        feed(
            &mut t,
            2.0,
            &[
                "X killed Al with scattergun.",
                "Al killed Y with minigun.",
                "Bo killed Z with tf_projectile_rocket.",
                "Y killed Bo with knife. (crit)",
                "ElTal killed X with kunai.",
                "ElTal killed Z with diamondback.",
                "Bo killed X with tf_projectile_rocket.",
                "Y killed Al with sniperrifle.",
            ],
        );
        t
    }

    #[test]
    fn kills_and_deaths() {
        let mut t = tr();
        t.process_line("Map: cp_badlands");
        t.process_line("ElTal killed Bob with scattergun.");
        t.process_line("ElTal killed Ann with scattergun. (crit)");
        assert_eq!((t.current, t.best, t.total), (2, 2, 2));
        t.process_line("(1)Bob killed ElTal with minigun.");
        assert_eq!((t.current, t.best, t.deaths), (0, 2, 1));
        t.process_line("*MUERTO* Bob :  ElTal killed me");
        t.process_line("Bob: ElTal killed Ann with x.");
        assert_eq!(t.total, 2);
        t.process_line("ElTal killed Sentry Gun (Bob) with rocket.");
        assert_eq!(t.total, 2);
        for _ in 0..3 {
            t.process_line("ElTal killed Bob with scattergun.");
        }
        assert_eq!(t.best, 3);
        assert_eq!(t.last_kind, EventKind::RecordBroken);
    }

    #[test]
    fn team_changes() {
        let mut t = tr();
        t.process_line("Map: cp_badlands");
        t.process_line("ElTal killed Bob with scattergun.");
        t.process_line("ElTal se ha pasado al otro equipo para equilibrar la partida");
        assert_eq!(t.current, 0);
        t.process_line("ElTal killed Bob with scattergun.");
        t.process_line("Player ElTal joined team BLU");
        assert_eq!(t.current, 0);
        t.process_line("ElTal killed Bob with scattergun.");
        t.process_line("Teams have been switched.");
        assert_eq!(t.current, 0);
        t.process_line("ElTal killed Bob with scattergun.");
        t.process_line("Bob se ha pasado al otro equipo para equilibrar la partida");
        assert_eq!(t.current, 1);
        t.process_line("12/20/2026 - 21:15:03: ElTal killed Bob with scattergun.");
        assert_eq!(t.current, 2);
    }

    #[test]
    fn classes_from_weapons() {
        let mut t = match_with_teams();
        assert_eq!(t.class, Some(8));
        assert_eq!(t.class_best[8], 2);
        feed(&mut t, 2.0, &["Z killed ElTal with minigun."]);
        assert_eq!(t.class, None);
        assert_eq!(t.shown_class(), Some(8));
        feed(&mut t, 2.0, &["ElTal killed X with tomislav.", "ElTal killed Y with minigun.", "ElTal killed Z with natascha."]);
        assert_eq!(t.class, Some(4));
        assert_eq!((t.class_best[4], t.class_best[8]), (3, 2));
    }

    #[test]
    fn humiliation_kills_do_not_count() {
        let mut t = match_with_teams();
        assert_eq!((t.current, t.best, t.total), (2, 2, 2));
        feed(&mut t, 1.0, &["ElTal killed Z with kunai. (crit)"]);
        // todavía no se sabe que es fin de ronda
        assert_eq!((t.current, t.total), (3, 3));
        feed(&mut t, 1.0, &["Al killed X with minigun. (crit)", "Bo killed Y with tf_projectile_rocket. (crit)", "Al killed Z with minigun. (crit)"]);
        assert!(t.humiliation_active(t.clock));
        assert_eq!((t.current, t.best, t.total), (2, 2, 2));
        assert!(t.events.iter().any(|e| e.kind == EventKind::Adjust && e.kills_removed == 1));
        feed(&mut t, 1.0, &["ElTal killed X with kunai. (crit)", "ElTal killed Sentry Gun (Z) with kunai. (crit)"]);
        assert_eq!((t.current, t.total), (2, 2));
        // ronda nueva: primero la preparación (es un mapa pl_) y luego ya cuenta
        feed(&mut t, 20.0, &["ElTal killed Y with kunai."]);
        assert!(!t.humiliation_active(t.clock) && t.prep_active(t.clock));
        assert_eq!((t.current, t.total), (2, 2));
        feed(&mut t, 60.0, &["ElTal killed Y with kunai."]);
        assert_eq!((t.current, t.best, t.total), (3, 3, 3));
    }

    #[test]
    fn humiliation_protects_your_streak() {
        let mut t = match_with_teams();
        let deaths = t.deaths;
        feed(&mut t, 1.0, &["X killed Al with scattergun. (crit)", "Y killed ElTal with scattergun. (crit)"]);
        assert_eq!(t.current, 0);
        feed(&mut t, 1.0, &["Z killed Bo with minigun. (crit)"]);
        assert!(t.humiliation_active(t.clock));
        assert_eq!((t.current, t.deaths), (2, deaths));
        feed(&mut t, 1.0, &["Z killed ElTal with minigun. (crit)"]);
        assert_eq!(t.current, 2);
    }

    #[test]
    fn normal_crits_are_not_humiliation() {
        let mut t = match_with_teams();
        feed(
            &mut t,
            1.5,
            &[
                "Y killed Al with sniperrifle. (crit)",
                "ElTal killed X with kunai. (crit)",
                "X killed Bo with knife. (crit)",
                "Al killed Z with minigun. (crit)",
                "Y killed Bo with sniperrifle. (crit)",
                "Bo killed Y with tf_projectile_rocket. (crit)",
                "Z killed Al with minigun.",
            ],
        );
        assert!(!t.humiliation_active(t.clock));
        assert_eq!(t.current, 3);
    }

    #[test]
    fn backstabs_and_headshots_are_not_humiliation() {
        let mut t = match_with_teams();
        feed(
            &mut t,
            1.0,
            &[
                "Y killed Al with scattergun.",
                "Bo killed Y with sniperrifle. (crit)",
                "ElTal killed X with eternal_reward. (crit)",
                "ElTal killed Z with eternal_reward. (crit)",
                "Al killed X with knife. (crit)",
                "Bo killed Z with sniperrifle. (crit)",
            ],
        );
        assert!(!t.humiliation_active(t.clock));
        assert_eq!(t.current, 4);
    }

    fn join(t: &mut Tracker, map: &str, players: u32) {
        t.process_line("Connecting to 1.2.3.4:27015");
        t.process_line(&format!("Map: {}", map));
        t.process_line(&format!("Players: {} / 32", players));
        t.process_line("Client reached server_spawn.");
    }

    #[test]
    fn warmup_kills_do_not_count() {
        let mut t = tr();
        join(&mut t, "koth_viaduct", 12);
        t.clock += 25.0; // cargando el mapa
        t.process_line("ElTal se ha conectado");
        feed(&mut t, 10.0, &["ElTal killed X with kunai. (crit)", "X killed ElTal with minigun.", "ElTal killed Y with kunai. (crit)"]);
        assert_eq!((t.current, t.best, t.total, t.deaths), (0, 0, 0, 0));
        feed(&mut t, 15.0, &["ElTal killed X with kunai. (crit)"]);
        assert_eq!((t.current, t.total), (1, 1));
    }

    #[test]
    fn joining_a_running_match_counts() {
        let mut t = tr();
        join(&mut t, "pl_upward", 23);
        feed(&mut t, 2.0, &["ElTal killed X with kunai."]);
        assert_eq!(t.total, 1);
    }

    #[test]
    fn map_change_starts_warmup_and_setup() {
        let mut t = match_with_teams();
        t.process_line("Map: pl_upward");
        t.process_line("Players: 24 / 32");
        feed(&mut t, 30.0, &["ElTal killed X with kunai.", "ElTal killed Y with kunai."]); // 30 s y 60 s
        assert_eq!(t.total, 0);
        // alguien captura: la ronda está en marcha
        feed(&mut t, 5.0, &["X, Y captured el primer punto for team #3", "ElTal killed X with kunai."]);
        assert_eq!(t.total, 1);
    }

    #[test]
    fn setup_after_teams_switch() {
        let mut t = match_with_teams();
        let before = t.total;
        t.process_line("Se han cambiado los equipos.");
        feed(&mut t, 20.0, &["ElTal killed X with kunai.", "ElTal killed Y with kunai."]);
        assert_eq!(t.total, before);
        feed(&mut t, 25.0, &["ElTal killed X with kunai."]);
        assert_eq!(t.total, before + 1);
    }

    #[test]
    fn heavy_fighting_ends_setup() {
        let mut t = match_with_teams();
        let before = t.total;
        t.process_line("Se han cambiado los equipos.");
        feed(&mut t, 2.0, &["X killed Al with minigun.", "Al killed Y with minigun.", "Bo killed Z with minigun.", "Y killed Bo with minigun.", "X killed Bo with minigun."]);
        feed(&mut t, 2.0, &["ElTal killed X with kunai."]);
        assert_eq!(t.total, before + 1);
    }

    #[test]
    fn warmup_can_be_turned_off() {
        let mut t = tr();
        t.ignore_warmup = false;
        join(&mut t, "pl_upward", 2);
        feed(&mut t, 2.0, &["ElTal killed X with kunai."]);
        assert_eq!(t.total, 1);
    }

    #[test]
    fn maps_with_setup() {
        assert!(has_setup("pl_camber") && has_setup("cp_dustbowl") && has_setup("workshop/pl_x.ugc1"));
        assert!(!has_setup("koth_viaduct") && !has_setup("cp_process_final") && !has_setup("plr_hightower"));
    }
}
