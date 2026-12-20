// Idiomas: los textos están en lang/*.lang (clave = texto) y van dentro del .exe.
use std::collections::HashMap;

pub const LANGS: [(&str, &str); 13] = [
    ("en", "English"),
    ("es", "Español"),
    ("pt", "Português (Brasil)"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("pl", "Polski"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("tr", "Türkçe"),
    ("zh", "简体中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];

pub fn source(code: &str) -> &'static str {
    match code {
        "es" => include_str!("../lang/es.lang"),
        "pt" => include_str!("../lang/pt.lang"),
        "de" => include_str!("../lang/de.lang"),
        "fr" => include_str!("../lang/fr.lang"),
        "it" => include_str!("../lang/it.lang"),
        "pl" => include_str!("../lang/pl.lang"),
        "ru" => include_str!("../lang/ru.lang"),
        "uk" => include_str!("../lang/uk.lang"),
        "tr" => include_str!("../lang/tr.lang"),
        "zh" => include_str!("../lang/zh.lang"),
        "ja" => include_str!("../lang/ja.lang"),
        "ko" => include_str!("../lang/ko.lang"),
        _ => include_str!("../lang/en.lang"),
    }
}

pub fn parse(src: &'static str) -> HashMap<&'static str, &'static str> {
    let mut m = HashMap::new();
    for line in src.lines() {
        let l = line.trim_start_matches('\u{feff}');
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        if let Some(eq) = l.find('=') {
            let k = l[..eq].trim();
            let v = l[eq + 1..].trim();
            if !k.is_empty() {
                m.insert(k, v);
            }
        }
    }
    m
}

/// Idioma del sistema (si está entre los disponibles).
pub fn system_language() -> &'static str {
    let mut buf = [0u16; 85];
    let n = unsafe { crate::sys::GetUserDefaultLocaleName(buf.as_mut_ptr(), 85) };
    if n > 0 {
        let s = crate::sys::from_wide(&buf).to_ascii_lowercase();
        let prefix = s.split('-').next().unwrap_or("");
        for (code, _) in LANGS.iter() {
            if *code == prefix {
                return code;
            }
        }
    }
    "en"
}

pub fn resolve(setting: &str) -> &'static str {
    if setting == "auto" || setting.is_empty() {
        return system_language();
    }
    for (code, _) in LANGS.iter() {
        if *code == setting {
            return code;
        }
    }
    "en"
}

pub struct Lang {
    pub code: &'static str,
    map: HashMap<&'static str, &'static str>,
    fallback: HashMap<&'static str, &'static str>,
}

impl Lang {
    pub fn new(setting: &str) -> Lang {
        let code = resolve(setting);
        Lang { code, map: parse(source(code)), fallback: parse(source("en")) }
    }

    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(v) = self.map.get(key) {
            return v;
        }
        if let Some(v) = self.fallback.get(key) {
            return v;
        }
        key
    }

    /// Texto con parámetros {0}, {1}...
    pub fn tf(&self, key: &str, args: &[&str]) -> String {
        let mut s = self.t(key).replace("\\n", "\n");
        for (i, a) in args.iter().enumerate() {
            s = s.replace(&format!("{{{}}}", i), a);
        }
        s
    }

    pub fn tn(&self, key: &str) -> String {
        self.t(key).replace("\\n", "\n")
    }

    pub fn has(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }
}
