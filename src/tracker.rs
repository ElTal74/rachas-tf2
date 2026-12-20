// Lógica de rachas: interpreta las líneas que TF2 escribe en console.log.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Kill,
    RecordBroken,
    Death,
    TeamChange,
    NewMatch,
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
}

#[derive(Clone, Debug)]
pub struct RecentEntry {
    pub time: String,
    pub kind: RecentKind,
    pub text: String,
    pub n: u32,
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
    // Ajustes
    pub reset_on_team_change: bool,
    pub record_every_kill: bool,
    pub record_min_prev: u32,
    pub count_suicides: bool,

    pub recent: Vec<RecentEntry>,
    pub events: Vec<StreakEvent>,
    names: Vec<String>,
    building_words: Vec<String>,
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
            reset_on_team_change: true,
            record_every_kill: false,
            record_min_prev: 1,
            count_suicides: true,
            recent: Vec::new(),
            events: Vec::new(),
            names: Vec::new(),
            building_words: Vec::new(),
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

    pub fn reset_all(&mut self) {
        self.current = 0;
        self.best = 0;
        self.total = 0;
        self.deaths = 0;
        self.best_at_start = 0;
        self.last_kind = EventKind::NewMatch;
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
        self.events.clear();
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

    fn add_recent(&mut self, kind: RecentKind, text: &str, n: u32) {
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
        self.emit(StreakEvent { kind: EventKind::NewMatch, streak: 0, lost: 0, best_up: false });
    }

    pub fn process_line(&mut self, raw: &str) {
        let line = strip_timestamp(raw.trim_end_matches(['\r', '\n', ' ', '\t']));
        if line.is_empty() {
            return;
        }
        // Carga de mapa / conexión a un servidor = partida nueva
        if let Some(m) = line.strip_prefix("Map: ") {
            self.new_match(Some(m.trim()));
            return;
        }
        if line == "Client reached server_spawn." || line.starts_with("---- Host_NewGame") {
            self.new_match(None);
            return;
        }
        if self.try_death_notice(line) {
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
        }
    }

    fn try_team_change(&mut self, line: &str) -> bool {
        if line.contains(": ") {
            return false; // chat
        }
        if is_self_team_change(line) {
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
        let body = line.strip_suffix(" (crit)").unwrap_or(line);

        let victim_only = body.strip_suffix(" suicided.").or_else(|| body.strip_suffix(" died."));
        if let Some(v) = victim_only {
            if v.is_empty() || looks_like_chat(v) {
                return false;
            }
            self.notices_seen += 1;
            self.in_match = true;
            if self.is_me(v) && self.count_suicides {
                self.on_death(RecentKind::Suicide, "");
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
                        self.on_death(RecentKind::Suicide, "");
                    }
                    return true;
                }
                if self.is_building(victim) {
                    let v = victim.to_string();
                    self.add_recent(RecentKind::Building, &v, 0);
                    return true;
                }
                let (v, w) = (victim.to_string(), weapon.to_string());
                self.on_kill(&v, &w);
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
            if core.ends_with(mid.as_str()) {
                idx = Some(core.len() - mid.len());
            } else {
                let with = format!("{} with ", mid);
                if let Some(w) = core.rfind(with.as_str()) {
                    let wp = &core[w + with.len()..];
                    if w > 0 && !wp.is_empty() && !wp.contains(' ') {
                        idx = Some(w);
                    }
                }
            }
            if let Some(i) = idx {
                if i > 0 {
                    self.notices_seen += 1;
                    self.in_match = true;
                    let killer = core[..i].to_string();
                    self.on_death(RecentKind::Death, &killer);
                    return true;
                }
            }
        }

        // Muerte entre otros jugadores: seguimos en partida
        self.notices_seen += 1;
        self.in_match = true;
        true
    }

    fn is_me(&self, n: &str) -> bool {
        self.names.iter().any(|m| m == n)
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

    fn on_kill(&mut self, victim: &str, weapon: &str) {
        self.current += 1;
        self.total += 1;
        let best_up = self.current > self.best;
        if best_up {
            self.best = self.current;
        }
        let mut celebrate = false;
        if best_up && self.best_at_start >= self.record_min_prev {
            if self.current == self.best_at_start + 1 || self.record_every_kill {
                celebrate = true;
            }
        }
        self.last_kind = if celebrate { EventKind::RecordBroken } else { EventKind::Kill };
        let cur = self.current;
        self.emit(StreakEvent { kind: self.last_kind, streak: cur, lost: 0, best_up });
        let text = if weapon.is_empty() { victim.to_string() } else { format!("{} ({})", victim, weapon) };
        self.add_recent(if celebrate { RecentKind::Record } else { RecentKind::Kill }, &text, cur);
    }

    fn on_death(&mut self, kind: RecentKind, killer: &str) {
        let lost = self.current;
        self.current = 0;
        self.deaths += 1;
        self.best_at_start = self.best;
        self.last_kind = EventKind::Death;
        self.emit(StreakEvent { kind: EventKind::Death, streak: 0, lost, best_up: false });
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
        self.emit(StreakEvent { kind: EventKind::TeamChange, streak: 0, lost, best_up: false });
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
}
