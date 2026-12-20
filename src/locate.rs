// Busca Steam, la carpeta de TF2, el nombre del jugador y el proceso del juego.
use crate::sys::*;
use crate::util;
use std::path::{Path, PathBuf};

pub fn find_steam_path() -> Option<PathBuf> {
    let p = reg_get_string(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath")
        .or_else(|| reg_get_string(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"))
        .or_else(|| reg_get_string(HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath"))?;
    let p = PathBuf::from(p.replace('/', "\\"));
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

/// Acepta la carpeta "Team Fortress 2" o directamente su subcarpeta "tf".
pub fn normalize_tf(dir: &str) -> Option<PathBuf> {
    let d = dir.trim().trim_matches('"').trim_end_matches(['\\', '/']);
    if d.is_empty() {
        return None;
    }
    let p = PathBuf::from(d);
    if p.join("tf").join("gameinfo.txt").is_file() {
        return Some(p.join("tf"));
    }
    if p.join("gameinfo.txt").is_file() && p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("tf")).unwrap_or(false) {
        return Some(p);
    }
    None
}

pub fn tf_dir_from_exe(exe: &Path) -> Option<PathBuf> {
    let mut d = exe.parent();
    for _ in 0..4 {
        let cur = d?;
        if let Some(t) = normalize_tf(&cur.to_string_lossy()) {
            return Some(t);
        }
        d = cur.parent();
    }
    None
}

fn vdf_unescape(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Todas las parejas "clave" "valor" de un texto VDF (sin estructura).
fn vdf_pairs(text: &str) -> Vec<(String, String)> {
    let mut tokens: Vec<String> = Vec::new();
    let mut out = Vec::new();
    let b: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '"' {
            let mut s = String::new();
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' && i + 1 < b.len() {
                    s.push('\\');
                    s.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                s.push(b[i]);
                i += 1;
            }
            tokens.push(vdf_unescape(&s));
            if tokens.len() == 2 {
                out.push((tokens[0].clone(), tokens[1].clone()));
                tokens.clear();
            }
        } else if c == '{' || c == '}' {
            tokens.clear();
            if c == '{' {
                out.push(("{".into(), String::new()));
            } else {
                out.push(("}".into(), String::new()));
            }
        }
        i += 1;
    }
    out
}

/// Devuelve (carpeta tf, cómo se encontró)
pub fn find_tf_dir(configured: &str, steam: Option<&Path>) -> Option<(PathBuf, String)> {
    if !configured.trim().is_empty() {
        if let Some(t) = normalize_tf(configured) {
            return Some((t, "config".into()));
        }
        util::log(&format!("TF2Path is not valid: {}", configured));
    }
    let mut libs: Vec<PathBuf> = Vec::new();
    if let Some(s) = steam {
        libs.push(s.to_path_buf());
        if let Some(text) = util::read_text_lossy(&s.join("steamapps").join("libraryfolders.vdf")) {
            for (k, v) in vdf_pairs(&text) {
                if (k.eq_ignore_ascii_case("path") || k.chars().all(|c| c.is_ascii_digit())) && v.len() > 2 && v.as_bytes()[1] == b':' {
                    libs.push(PathBuf::from(v));
                }
            }
        }
    }
    let mut d = Some(util::base_dir().to_path_buf());
    while let Some(cur) = d {
        libs.push(cur.clone());
        d = cur.parent().map(|p| p.to_path_buf());
    }
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            let w = wide(&root);
            if GetDriveTypeW(w.as_ptr()) != DRIVE_FIXED {
                continue;
            }
            for sub in ["SteamLibrary", "Steam", "Program Files (x86)\\Steam", "Program Files\\Steam", "Juegos\\SteamLibrary", "Juegos\\Steam", "Games\\SteamLibrary", "Games\\Steam"] {
                libs.push(PathBuf::from(format!("{}{}", root, sub)));
            }
        }
    }
    for lib in &libs {
        let mut install = "Team Fortress 2".to_string();
        if let Some(acf) = util::read_text_lossy(&lib.join("steamapps").join("appmanifest_440.acf")) {
            for (k, v) in vdf_pairs(&acf) {
                if k.eq_ignore_ascii_case("installdir") && !v.is_empty() {
                    install = v;
                    break;
                }
            }
        }
        let cand = lib.join("steamapps").join("common").join(&install);
        if let Some(t) = normalize_tf(&cand.to_string_lossy()) {
            let how = if steam.map(|s| s == lib.as_path()).unwrap_or(false) { "Steam".to_string() } else { lib.to_string_lossy().to_string() };
            return Some((t, how));
        }
        if let Some(t) = normalize_tf(&lib.to_string_lossy()) {
            return Some((t, "exe".into()));
        }
    }
    None
}

/// Nombres con los que puede aparecer el jugador en el killfeed.
pub fn find_player_names(configured: &str, steam: Option<&Path>, tf: Option<&Path>) -> (Vec<String>, String) {
    let mut raw: Vec<String> = Vec::new();
    let mut source = String::new();
    if !configured.trim().is_empty() {
        raw.push(configured.trim().to_string());
        source = "settings".into();
    } else {
        if let Some(p) = steam.and_then(read_persona_name) {
            raw.push(p);
            source = "steam".into();
        }
        if let Some(c) = tf.and_then(read_cfg_name) {
            if !raw.contains(&c) {
                raw.push(c);
                if !source.is_empty() {
                    source.push('+');
                }
                source.push_str("config.cfg");
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for n in raw {
        if !n.is_empty() && !out.contains(&n) {
            out.push(n.clone());
        }
        let t = util::truncate_utf8(&n, 31);
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    (out, source)
}

fn read_persona_name(steam: &Path) -> Option<String> {
    let text = util::read_text_lossy(&steam.join("config").join("loginusers.vdf"))?;
    // La cuenta que Steam tiene abierta ahora mismo (lo más fiable)
    let active_id: Option<String> = reg_get_string(HKEY_CURRENT_USER, "Software\\Valve\\Steam\\ActiveProcess", "ActiveUser")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&id| id > 0)
        .map(|id| (76561197960265728u64 + id).to_string());
    let auto_login = reg_get_string(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "AutoLoginUser").unwrap_or_default();

    struct User {
        id: String,
        persona: String,
        account: String,
        most_recent: bool,
        ts: i64,
    }
    let mut users: Vec<User> = Vec::new();
    // Cada cuenta empieza por su SteamID64 entre comillas: "7656119..."
    {
        let mut i = 0;
        let bytes = text.as_bytes();
        let mut ids: Vec<(usize, String)> = Vec::new();
        while i + 19 < bytes.len() {
            if bytes[i] == b'"' && bytes[i + 1..i + 18].iter().all(|c| c.is_ascii_digit()) && bytes[i + 18] == b'"' {
                ids.push((i, text[i + 1..i + 18].to_string()));
                i += 19;
            } else {
                i += 1;
            }
        }
        for (n, (start, id)) in ids.iter().enumerate() {
            let end = ids.get(n + 1).map(|x| x.0).unwrap_or(text.len());
            let body = &text[*start + 19..end];
            let mut u = User { id: id.clone(), persona: String::new(), account: String::new(), most_recent: false, ts: -1 };
            for (k, v) in vdf_pairs(body) {
                match k.to_ascii_lowercase().as_str() {
                    "personaname" => u.persona = v,
                    "accountname" => u.account = v,
                    "mostrecent" => u.most_recent = v == "1",
                    "timestamp" => u.ts = v.parse().unwrap_or(-1),
                    _ => {}
                }
            }
            users.push(u);
        }
    }
    let users: Vec<User> = users.into_iter().filter(|u| !u.persona.is_empty()).collect();
    if let Some(a) = &active_id {
        if let Some(u) = users.iter().find(|u| &u.id == a) {
            return Some(u.persona.clone());
        }
    }
    if let Some(u) = users.iter().find(|u| u.most_recent) {
        return Some(u.persona.clone());
    }
    if !auto_login.is_empty() {
        if let Some(u) = users.iter().find(|u| u.account.eq_ignore_ascii_case(&auto_login)) {
            return Some(u.persona.clone());
        }
    }
    users.iter().max_by_key(|u| u.ts).map(|u| u.persona.clone())
}

fn read_cfg_name(tf: &Path) -> Option<String> {
    let text = util::read_text_lossy(&tf.join("cfg").join("config.cfg"))?;
    for line in text.lines() {
        let l = line.trim();
        if l.len() > 5 && l[..4].eq_ignore_ascii_case("name") && l.as_bytes()[4].is_ascii_whitespace() {
            let v = l[5..].trim();
            if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
                let n = &v[1..v.len() - 1];
                if !n.is_empty() && n != "unnamed" {
                    return Some(n.to_string());
                }
            }
        }
    }
    None
}

/// Busca un .ttf del juego: junto al contador, en tf\resource o en un HUD de tf\custom.
pub fn find_game_font(file: &str, tf: Option<&Path>) -> Option<PathBuf> {
    let mut c = vec![util::base_dir().join(file)];
    if let Some(t) = tf {
        c.push(t.join("resource").join(file));
        c.push(t.join("resource").join("fonts").join(file));
    }
    for p in c {
        if p.is_file() {
            return Some(p);
        }
    }
    tf.and_then(|t| search_file(&t.join("custom"), file, 6))
}

fn search_file(dir: &Path, name: &str, depth: i32) -> Option<PathBuf> {
    if depth < 0 {
        return None;
    }
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subs.push(p);
        } else if p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(name)).unwrap_or(false) {
            return Some(p);
        }
    }
    for s in subs {
        if let Some(r) = search_file(&s, name, depth - 1) {
            return Some(r);
        }
    }
    None
}

// ------------------------------------------------------------------ proceso de TF2

#[derive(Default)]
pub struct Tf2Watch {
    pub pid: u32,
    pub hwnd: HWND,
    pub exe: Option<PathBuf>,
    pub start: Option<std::time::SystemTime>,
}

struct FindCtx {
    pid: u32,
    best: HWND,
    need_title: bool,
}

unsafe extern "system" fn enum_proc(h: HWND, lp: LPARAM) -> BOOL {
    let ctx = &mut *(lp as *mut FindCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, &mut pid);
    if pid != ctx.pid || IsWindowVisible(h) == 0 || GetWindow(h, GW_OWNER) != 0 {
        return 1;
    }
    if ctx.need_title {
        let mut buf = [0u16; 256];
        GetWindowTextW(h, buf.as_mut_ptr(), 256);
        if !from_wide(&buf).to_lowercase().contains("team fortress") {
            return 1;
        }
    }
    let mut r = RECT::default();
    GetWindowRect(h, &mut r);
    if (r.right - r.left) >= 200 && (r.bottom - r.top) >= 150 {
        ctx.best = h;
        return 0;
    }
    if ctx.best == 0 {
        ctx.best = h;
    }
    1
}

fn filetime_to_system(ft: FILETIME) -> Option<std::time::SystemTime> {
    let v = ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
    if v < 116_444_736_000_000_000 {
        return None;
    }
    let unix100 = v - 116_444_736_000_000_000;
    Some(std::time::UNIX_EPOCH + std::time::Duration::from_nanos(unix100 * 100))
}

impl Tf2Watch {
    pub fn scan(&mut self) {
        let mut found_pid = 0u32;
        let mut found_name = String::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap != INVALID_HANDLE_VALUE {
                let mut pe: PROCESSENTRY32W = std::mem::zeroed();
                pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                let mut ok = Process32FirstW(snap, &mut pe);
                while ok != 0 {
                    let name = from_wide(&pe.szExeFile).to_ascii_lowercase();
                    if name == "tf_win64.exe" || name == "tf.exe" || name == "hl2.exe" || name == "tf_win32.exe" {
                        // hl2.exe puede ser otro juego de Source: se comprueba el título de la ventana
                        let mut ctx = FindCtx { pid: pe.th32ProcessID, best: 0, need_title: name == "hl2.exe" };
                        EnumWindows(enum_proc, &mut ctx as *mut FindCtx as LPARAM);
                        if ctx.best != 0 || name != "hl2.exe" {
                            found_pid = pe.th32ProcessID;
                            found_name = name;
                            self.hwnd = ctx.best;
                            break;
                        }
                    }
                    ok = Process32NextW(snap, &mut pe);
                }
                CloseHandle(snap);
            }
        }
        if found_pid == 0 {
            self.hwnd = 0;
        }
        if found_pid != self.pid {
            self.exe = None;
            self.start = None;
            if found_pid != 0 {
                unsafe {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, found_pid);
                    if h != 0 {
                        let mut buf = [0u16; 1024];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                            self.exe = Some(PathBuf::from(from_wide(&buf[..len as usize])));
                        }
                        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                        if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0 {
                            self.start = filetime_to_system(c);
                        }
                        CloseHandle(h);
                    }
                }
                let _ = found_name;
            }
        }
        self.pid = found_pid;
    }

    /// Zona del cliente de la ventana de TF2 en coordenadas de pantalla (si se puede usar).
    pub fn client_area(&self) -> Option<RECT> {
        let h = self.hwnd;
        if h == 0 {
            return None;
        }
        unsafe {
            if IsWindow(h) == 0 || IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
                return None;
            }
            let mut rc = RECT::default();
            if GetClientRect(h, &mut rc) == 0 {
                return None;
            }
            let mut p = POINT { x: 0, y: 0 };
            if ClientToScreen(h, &mut p) == 0 {
                return None;
            }
            let w = rc.right - rc.left;
            let hh = rc.bottom - rc.top;
            if w < 320 || hh < 200 {
                return None;
            }
            Some(RECT { left: p.x, top: p.y, right: p.x + w, bottom: p.y + hh })
        }
    }

    pub fn is_foreground(&self) -> bool {
        self.hwnd != 0 && unsafe { GetForegroundWindow() } == self.hwnd
    }
}
