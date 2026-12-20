// Sonidos: los del propio TF2 (leídos de sus .vpk), sintetizados o archivos propios.
use crate::sys::*;
use crate::util;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct SoundOption {
    pub id: &'static str,
    /// Clave de traducción del nombre
    pub key: &'static str,
    pub group: u8,
}

const fn so(id: &'static str, key: &'static str, group: u8) -> SoundOption {
    SoundOption { id, key, group }
}

/// Catálogo de sonidos (grupo: 0 ninguno, 1 kills, 2 logros, 3 negativos, 4 avisos, 5 incluidos)
pub const CATALOG: [SoundOption; 38] = [
    so("", "snd.none", 0),
    so("tf2:sound/ui/killsound.wav", "snd.killsound", 1),
    so("tf2:sound/ui/killsound_beepo.wav", "snd.beepo", 1),
    so("tf2:sound/ui/killsound_electro.wav", "snd.electro", 1),
    so("tf2:sound/ui/killsound_note.wav", "snd.note", 1),
    so("tf2:sound/ui/killsound_percussion.wav", "snd.percussion", 1),
    so("tf2:sound/ui/killsound_retro.wav", "snd.retro", 1),
    so("tf2:sound/ui/killsound_space.wav", "snd.space", 1),
    so("tf2:sound/ui/killsound_squasher.wav", "snd.squasher", 1),
    so("tf2:sound/ui/killsound_vortex.wav", "snd.vortex", 1),
    so("tf2:sound/ui/hitsound.wav", "snd.hitsound", 1),
    so("tf2:sound/player/crit_hit.wav", "snd.crit", 1),
    so("tf2:sound/ui/scored.wav", "snd.scored", 1),
    so("tf2:sound/misc/killstreak.wav", "snd.killstreak", 2),
    so("tf2:sound/misc/achievement_earned.wav", "snd.achievement", 2),
    so("tf2:sound/ui/mm_rank_up_achieved.wav", "snd.rankup", 2),
    so("tf2:sound/ui/mm_medal_gold.wav", "snd.medal", 2),
    so("tf2:sound/ui/item_acquired.wav", "snd.item", 2),
    so("tf2:sound/ui/duel_challenge_accepted.wav", "snd.duel", 2),
    so("tf2:sound/ui/vote_success.wav", "snd.vote_ok", 2),
    so("tf2:sound/ui/trade_success.wav", "snd.trade_ok", 2),
    so("tf2:sound/ui/quest_status_tick_expert.wav", "snd.contract", 2),
    so("tf2:sound/ui/duel_score_behind.wav", "snd.duel_behind", 3),
    so("tf2:sound/ui/vote_failure.wav", "snd.vote_fail", 3),
    so("tf2:sound/ui/trade_failure.wav", "snd.trade_fail", 3),
    so("tf2:sound/ui/chime_rd_2base_neg.wav", "snd.chime_neg", 3),
    so("tf2:sound/player/crit_received1.wav", "snd.crit_received", 3),
    so("tf2:sound/misc/halloween/duck_pickup_neg_01.wav", "snd.duck", 3),
    so("tf2:sound/ui/system_message_alert.wav", "snd.alert", 4),
    so("tf2:sound/ui/notification_alert.wav", "snd.notification", 4),
    so("tf2:sound/ui/chime_rd_2base_pos.wav", "snd.chime_pos", 4),
    so("synth:ding", "snd.s_ding", 5),
    so("synth:coin", "snd.s_coin", 5),
    so("synth:pop", "snd.s_pop", 5),
    so("synth:fanfare", "snd.s_fanfare", 5),
    so("synth:thud", "snd.s_thud", 5),
    so("synth:error", "snd.s_error", 5),
    so("synth:swap", "snd.s_swap", 5),
];

pub struct Pcm {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

// ------------------------------------------------------------------ VPK

struct VpkEntry {
    archive: u16,
    offset: u32,
    length: u32,
    preload: Vec<u8>,
}

/// Busca un archivo dentro de un .vpk de Valve (formato 1 o 2).
fn vpk_read(dir_file: &Path, wanted: &str) -> Option<Vec<u8>> {
    let data = std::fs::read(dir_file).ok()?;
    if data.len() < 12 || u32::from_le_bytes([data[0], data[1], data[2], data[3]]) != 0x55AA_1234 {
        return None;
    }
    let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let tree_size = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    let header = match version {
        1 => 12,
        2 => 28,
        _ => return None,
    };
    let wanted = wanted.replace('\\', "/").to_ascii_lowercase();
    let (w_path, w_file) = match wanted.rfind('/') {
        Some(i) => (&wanted[..i], &wanted[i + 1..]),
        None => ("", wanted.as_str()),
    };
    let (w_name, w_ext) = match w_file.rfind('.') {
        Some(i) => (&w_file[..i], &w_file[i + 1..]),
        None => (w_file, ""),
    };
    let mut p = header;
    let end = (header + tree_size).min(data.len());
    let read_str = |p: &mut usize| -> Option<String> {
        let s = *p;
        while *p < end && data[*p] != 0 {
            *p += 1;
        }
        if *p >= end {
            return None;
        }
        let r = String::from_utf8_lossy(&data[s..*p]).to_ascii_lowercase();
        *p += 1;
        Some(r)
    };
    let mut found: Option<VpkEntry> = None;
    'ext: loop {
        let ext = read_str(&mut p)?;
        if ext.is_empty() {
            break;
        }
        loop {
            let path = read_str(&mut p)?;
            if path.is_empty() {
                break;
            }
            loop {
                let name = read_str(&mut p)?;
                if name.is_empty() {
                    break;
                }
                if p + 18 > end {
                    return None;
                }
                let preload_len = u16::from_le_bytes([data[p + 4], data[p + 5]]) as usize;
                let archive = u16::from_le_bytes([data[p + 6], data[p + 7]]);
                let offset = u32::from_le_bytes([data[p + 8], data[p + 9], data[p + 10], data[p + 11]]);
                let length = u32::from_le_bytes([data[p + 12], data[p + 13], data[p + 14], data[p + 15]]);
                p += 18;
                let pre = data.get(p..p + preload_len).map(|s| s.to_vec()).unwrap_or_default();
                p += preload_len;
                let path_ok = path == w_path || (path == " " && w_path.is_empty());
                if path_ok && name == w_name && ext == w_ext {
                    found = Some(VpkEntry { archive, offset, length, preload: pre });
                    break 'ext;
                }
            }
        }
    }
    let e = found?;
    let mut out = e.preload;
    if e.length > 0 {
        if e.archive == 0x7FFF {
            let s = header + tree_size + e.offset as usize;
            out.extend_from_slice(data.get(s..s + e.length as usize)?);
        } else {
            let name = dir_file.file_name()?.to_string_lossy().to_string();
            let base = name.strip_suffix("_dir.vpk")?;
            let arch = dir_file.with_file_name(format!("{}_{:03}.vpk", base, e.archive));
            use std::io::{Read, Seek, SeekFrom};
            let mut f = std::fs::File::open(arch).ok()?;
            f.seek(SeekFrom::Start(e.offset as u64)).ok()?;
            let mut buf = vec![0u8; e.length as usize];
            f.read_exact(&mut buf).ok()?;
            out.extend_from_slice(&buf);
        }
    }
    Some(out)
}

// ------------------------------------------------------------------ WAV

const ADAPT: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];
const IMA_STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845,
    8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const IMA_INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

pub fn decode_wav(b: &[u8]) -> Option<Pcm> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let mut p = 12;
    let mut fmt: Option<&[u8]> = None;
    let mut data: Option<&[u8]> = None;
    while p + 8 <= b.len() {
        let id = &b[p..p + 4];
        let size = u32::from_le_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as usize;
        let s = p + 8;
        let e = (s + size).min(b.len());
        if id == b"fmt " {
            fmt = Some(&b[s..e]);
        } else if id == b"data" {
            data = Some(&b[s..e]);
        }
        p = s + size + (size & 1);
    }
    let f = fmt?;
    let d = data?;
    if f.len() < 16 {
        return None;
    }
    let rd16 = |o: usize| u16::from_le_bytes([f[o], f[o + 1]]);
    let mut tag = rd16(0);
    let channels = rd16(2).max(1);
    let rate = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
    let block = rd16(12) as usize;
    let bits = rd16(14);
    if tag == 0xFFFE && f.len() >= 26 {
        tag = rd16(24);
    }
    let ch = channels as usize;
    let mut out: Vec<i16> = Vec::new();
    match tag {
        1 => match bits {
            8 => out = d.iter().map(|&v| ((v as i16) - 128) << 8).collect(),
            16 => out = d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(),
            24 => out = d.chunks_exact(3).map(|c| i16::from_le_bytes([c[1], c[2]])).collect(),
            32 => out = d.chunks_exact(4).map(|c| i16::from_le_bytes([c[2], c[3]])).collect(),
            _ => return None,
        },
        3 => {
            if bits == 32 {
                out = d.chunks_exact(4).map(|c| (f32::from_le_bytes([c[0], c[1], c[2], c[3]]).clamp(-1.0, 1.0) * 32767.0) as i16).collect();
            } else {
                return None;
            }
        }
        2 => {
            // MS-ADPCM
            let mut coefs: Vec<(i32, i32)> = vec![(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
            if f.len() >= 22 {
                let n = rd16(20) as usize;
                if n > 0 && f.len() >= 22 + n * 4 {
                    coefs = (0..n).map(|i| (rd16(22 + i * 4) as i16 as i32, rd16(24 + i * 4) as i16 as i32)).collect();
                }
            }
            if block == 0 {
                return None;
            }
            for blk in d.chunks(block) {
                if blk.len() < 7 * ch {
                    break;
                }
                let mut pred = vec![0usize; ch];
                let mut delta = vec![0i32; ch];
                let mut s1 = vec![0i32; ch];
                let mut s2 = vec![0i32; ch];
                let mut o = 0;
                for c in 0..ch {
                    pred[c] = (blk[o] as usize).min(coefs.len() - 1);
                    o += 1;
                }
                for c in 0..ch {
                    delta[c] = i16::from_le_bytes([blk[o], blk[o + 1]]) as i32;
                    o += 2;
                }
                for c in 0..ch {
                    s1[c] = i16::from_le_bytes([blk[o], blk[o + 1]]) as i32;
                    o += 2;
                }
                for c in 0..ch {
                    s2[c] = i16::from_le_bytes([blk[o], blk[o + 1]]) as i32;
                    o += 2;
                }
                for c in 0..ch {
                    out.push(s2[c] as i16);
                }
                for c in 0..ch {
                    out.push(s1[c] as i16);
                }
                let mut c = 0;
                for &byte in &blk[o..] {
                    for nib in [byte >> 4, byte & 0x0F] {
                        let signed = if nib >= 8 { nib as i32 - 16 } else { nib as i32 };
                        let (c1, c2) = coefs[pred[c]];
                        let predicted = (s1[c] * c1 + s2[c] * c2) >> 8;
                        let sample = (predicted + signed * delta[c]).clamp(-32768, 32767);
                        out.push(sample as i16);
                        s2[c] = s1[c];
                        s1[c] = sample;
                        delta[c] = ((ADAPT[nib as usize] * delta[c]) >> 8).max(16);
                        c = (c + 1) % ch;
                    }
                }
            }
        }
        0x11 => {
            // IMA ADPCM
            if block == 0 {
                return None;
            }
            for blk in d.chunks(block) {
                if blk.len() < 4 * ch {
                    break;
                }
                let mut pred = vec![0i32; ch];
                let mut idx = vec![0i32; ch];
                for c in 0..ch {
                    pred[c] = i16::from_le_bytes([blk[c * 4], blk[c * 4 + 1]]) as i32;
                    idx[c] = (blk[c * 4 + 2] as i32).clamp(0, 88);
                }
                let body = &blk[4 * ch..];
                let groups = body.len() / (4 * ch);
                let mut chans: Vec<Vec<i16>> = (0..ch).map(|c| vec![pred[c] as i16]).collect();
                for g in 0..groups {
                    for c in 0..ch {
                        let chunk = &body[(g * ch + c) * 4..(g * ch + c) * 4 + 4];
                        for &byte in chunk {
                            for nib in [byte & 0x0F, byte >> 4] {
                                let step = IMA_STEP[idx[c] as usize];
                                let mut diff = step >> 3;
                                if nib & 1 != 0 {
                                    diff += step >> 2;
                                }
                                if nib & 2 != 0 {
                                    diff += step >> 1;
                                }
                                if nib & 4 != 0 {
                                    diff += step;
                                }
                                if nib & 8 != 0 {
                                    pred[c] -= diff;
                                } else {
                                    pred[c] += diff;
                                }
                                pred[c] = pred[c].clamp(-32768, 32767);
                                idx[c] = (idx[c] + IMA_INDEX[nib as usize]).clamp(0, 88);
                                chans[c].push(pred[c] as i16);
                            }
                        }
                    }
                }
                let n = chans[0].len();
                for i in 0..n {
                    for c in 0..ch {
                        out.push(*chans[c].get(i).unwrap_or(&0));
                    }
                }
            }
        }
        _ => return None,
    }
    if out.is_empty() || rate == 0 {
        return None;
    }
    Some(Pcm { rate, channels, samples: out })
}

// ------------------------------------------------------------------ sintetizador

mod synth {
    use super::Pcm;
    const RATE: u32 = 44100;

    fn buf(secs: f64) -> Vec<f32> {
        vec![0.0; (secs * RATE as f64) as usize]
    }

    fn note(b: &mut [f32], start: f64, freq: f64, dur: f64, vol: f64, wave: u8, decay: f64) {
        let s0 = (start * RATE as f64) as usize;
        let n = (dur * RATE as f64) as usize;
        let attack = 0.004 * RATE as f64;
        for i in 0..n {
            if s0 + i >= b.len() {
                break;
            }
            let t = i as f64 / RATE as f64;
            let ph = freq * t;
            let v = match wave {
                1 => 2.0 * (2.0 * (ph - (ph + 0.5).floor())).abs() - 1.0,
                2 => (2.0 * std::f64::consts::PI * ph).sin() + (6.0 * std::f64::consts::PI * ph).sin() / 3.0 + (10.0 * std::f64::consts::PI * ph).sin() / 5.0,
                _ => (2.0 * std::f64::consts::PI * ph).sin(),
            };
            let mut env = (-t * decay).exp();
            if (i as f64) < attack {
                env *= i as f64 / attack;
            }
            let tail = (n - i) as f64;
            if tail < 0.01 * RATE as f64 {
                env *= tail / (0.01 * RATE as f64);
            }
            b[s0 + i] += (v * env * vol) as f32;
        }
    }

    fn sweep(b: &mut [f32], start: f64, f0: f64, f1: f64, dur: f64, vol: f64, decay: f64) {
        let s0 = (start * RATE as f64) as usize;
        let n = (dur * RATE as f64) as usize;
        let mut phase = 0.0;
        for i in 0..n {
            if s0 + i >= b.len() {
                break;
            }
            let p = i as f64 / n as f64;
            let f = f0 * (f1 / f0).powf(p);
            phase += f / RATE as f64;
            let mut env = (-p * decay).exp();
            if (i as f64) < 0.003 * RATE as f64 {
                env *= i as f64 / (0.003 * RATE as f64);
            }
            if ((n - i) as f64) < 0.01 * RATE as f64 {
                env *= (n - i) as f64 / (0.01 * RATE as f64);
            }
            b[s0 + i] += ((2.0 * std::f64::consts::PI * phase).sin() * env * vol) as f32;
        }
    }

    fn finish(b: Vec<f32>) -> Pcm {
        let peak = b.iter().fold(0.0001f32, |m, v| m.max(v.abs()));
        let g = 0.85 / peak;
        Pcm { rate: RATE, channels: 1, samples: b.iter().map(|v| (v * g * 32767.0).clamp(-32768.0, 32767.0) as i16).collect() }
    }

    pub fn make(name: &str) -> Option<Pcm> {
        let mut b;
        match name {
            "ding" => {
                b = buf(0.6);
                note(&mut b, 0.0, 1318.5, 0.6, 1.0, 0, 7.0);
                note(&mut b, 0.0, 2637.0, 0.4, 0.35, 0, 11.0);
                note(&mut b, 0.0, 3955.5, 0.2, 0.12, 0, 18.0);
            }
            "coin" => {
                b = buf(0.45);
                note(&mut b, 0.0, 987.8, 0.07, 0.8, 2, 2.0);
                note(&mut b, 0.07, 1318.5, 0.38, 0.8, 2, 7.0);
            }
            "pop" => {
                b = buf(0.12);
                sweep(&mut b, 0.0, 380.0, 1100.0, 0.11, 1.0, 3.0);
            }
            "fanfare" => {
                b = buf(1.15);
                for (i, f) in [523.25, 659.25, 783.99].iter().enumerate() {
                    note(&mut b, i as f64 * 0.09, *f, 0.22, 0.7, 1, 6.0);
                    note(&mut b, i as f64 * 0.09, f * 2.0, 0.18, 0.18, 0, 10.0);
                }
                note(&mut b, 0.27, 1046.5, 0.85, 0.8, 1, 3.2);
                note(&mut b, 0.27, 1318.5, 0.85, 0.45, 1, 3.4);
                note(&mut b, 0.27, 1567.98, 0.85, 0.35, 0, 3.6);
                note(&mut b, 0.27, 2093.0, 0.6, 0.15, 0, 5.0);
            }
            "thud" => {
                b = buf(0.55);
                sweep(&mut b, 0.0, 260.0, 55.0, 0.5, 1.0, 3.5);
                let n = (0.05 * RATE as f64) as usize;
                let mut lp = 0.0f32;
                let mut seed: u32 = 7;
                for i in 0..n {
                    seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                    let r = ((seed >> 16) & 0x7FFF) as f32 / 32767.0 * 2.0 - 1.0;
                    lp += (r - lp) * 0.08;
                    b[i] += lp * (1.0 - i as f32 / n as f32) * 1.4;
                }
            }
            "error" => {
                b = buf(0.5);
                note(&mut b, 0.0, 440.0, 0.16, 0.6, 2, 3.0);
                note(&mut b, 0.17, 311.1, 0.33, 0.6, 2, 4.0);
            }
            "swap" => {
                b = buf(0.42);
                note(&mut b, 0.0, 783.99, 0.14, 0.7, 0, 9.0);
                note(&mut b, 0.12, 1174.66, 0.3, 0.7, 0, 8.0);
            }
            _ => return None,
        }
        Some(finish(b))
    }
}

// ------------------------------------------------------------------ reproducción

struct Voice {
    hwo: HANDLE,
    hdr: Box<WAVEHDR>,
    _data: Vec<u8>,
}

struct MciVoice {
    alias: String,
    started: f64,
}

pub struct SoundBank {
    tf: Option<PathBuf>,
    cache: HashMap<String, Option<Rc<Pcm>>>,
    voices: Vec<Voice>,
    mci: Vec<MciVoice>,
    mci_counter: u32,
    pub last_error: String,
}

impl SoundBank {
    pub fn new() -> SoundBank {
        SoundBank { tf: None, cache: HashMap::new(), voices: Vec::new(), mci: Vec::new(), mci_counter: 0, last_error: String::new() }
    }

    pub fn set_tf_dir(&mut self, tf: Option<PathBuf>) {
        if self.tf != tf {
            self.tf = tf;
            self.cache.retain(|k, _| !k.starts_with("tf2:"));
        }
    }

    fn load_tf2(&self, rel: &str) -> Option<Vec<u8>> {
        let tf = self.tf.as_ref()?;
        let rel_os = rel.replace('/', "\\");
        // Archivos sueltos (también de HUDs/mods en tf\custom)
        if let Ok(rd) = std::fs::read_dir(tf.join("custom")) {
            for e in rd.flatten() {
                let p = e.path().join(&rel_os);
                if p.is_file() {
                    return std::fs::read(p).ok();
                }
            }
        }
        let loose = tf.join(&rel_os);
        if loose.is_file() {
            return std::fs::read(loose).ok();
        }
        let inner = rel.strip_prefix("sound/").unwrap_or(rel);
        for vpk in ["tf2_sound_misc_dir.vpk", "tf2_sound_vo_english_dir.vpk"] {
            if let Some(d) = vpk_read(&tf.join(vpk), &format!("sound/{}", inner)) {
                return Some(d);
            }
        }
        // hl2 base
        if let Some(root) = tf.parent() {
            if let Some(d) = vpk_read(&root.join("hl2").join("hl2_sound_misc_dir.vpk"), rel) {
                return Some(d);
            }
        }
        None
    }

    /// Carga (y guarda en caché) un sonido por su identificador.
    pub fn get(&mut self, id: &str) -> Option<Rc<Pcm>> {
        if let Some(c) = self.cache.get(id) {
            return c.clone();
        }
        let t0 = util::now();
        let pcm: Option<Pcm> = if let Some(rel) = id.strip_prefix("tf2:") {
            match self.load_tf2(rel) {
                Some(bytes) => decode_wav(&bytes),
                None => None,
            }
        } else if let Some(name) = id.strip_prefix("synth:") {
            synth::make(name)
        } else if let Some(path) = id.strip_prefix("file:") {
            std::fs::read(path).ok().and_then(|b| decode_wav(&b))
        } else {
            None
        };
        if pcm.is_none() && !id.starts_with("file:") {
            self.last_error = format!("{} ({:.0} ms)", id, (util::now() - t0) * 1000.0);
            util::log(&format!("Sound not found or not supported: {}", id));
        }
        let rc = pcm.map(Rc::new);
        if self.cache.len() > 24 {
            self.cache.clear();
        }
        self.cache.insert(id.to_string(), rc.clone());
        rc
    }

    /// Reproduce un sonido. `volume` va de 0 a 1.
    pub fn play(&mut self, id: &str, volume: f32) {
        if id.is_empty() || volume <= 0.001 {
            return;
        }
        self.update();
        if let Some(pcm) = self.get(id) {
            self.play_pcm(&pcm, volume);
        } else if let Some(path) = id.strip_prefix("file:") {
            self.play_mci(path, volume);
        }
    }

    fn play_pcm(&mut self, pcm: &Pcm, volume: f32) {
        if self.voices.len() >= 12 {
            return;
        }
        let g = (volume * volume).clamp(0.0, 1.0);
        let mut data: Vec<u8> = Vec::with_capacity(pcm.samples.len() * 2);
        for &s in &pcm.samples {
            let v = (s as f32 * g) as i16;
            data.extend_from_slice(&v.to_le_bytes());
        }
        unsafe {
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM,
                nChannels: pcm.channels,
                nSamplesPerSec: pcm.rate,
                nAvgBytesPerSec: pcm.rate * pcm.channels as u32 * 2,
                nBlockAlign: pcm.channels * 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut hwo: HANDLE = 0;
            if waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, 0, 0, 0) != 0 {
                self.last_error = "waveOutOpen".into();
                return;
            }
            let mut hdr = Box::new(WAVEHDR {
                lpData: data.as_mut_ptr(),
                dwBufferLength: data.len() as u32,
                dwBytesRecorded: 0,
                dwUser: 0,
                dwFlags: 0,
                dwLoops: 0,
                lpNext: std::ptr::null_mut(),
                reserved: 0,
            });
            let sz = std::mem::size_of::<WAVEHDR>() as u32;
            if waveOutPrepareHeader(hwo, &mut *hdr, sz) != 0 || waveOutWrite(hwo, &mut *hdr, sz) != 0 {
                waveOutReset(hwo);
                waveOutUnprepareHeader(hwo, &mut *hdr, sz);
                waveOutClose(hwo);
                return;
            }
            self.voices.push(Voice { hwo, hdr, _data: data });
        }
    }

    fn mci(cmd: &str) -> String {
        let w = wide(cmd);
        let mut buf = [0u16; 128];
        unsafe {
            mciSendStringW(w.as_ptr(), buf.as_mut_ptr(), 128, 0);
        }
        from_wide(&buf)
    }

    fn play_mci(&mut self, path: &str, volume: f32) {
        if !Path::new(path).is_file() || self.mci.len() >= 6 {
            return;
        }
        self.mci_counter += 1;
        let alias = format!("rtf{}", self.mci_counter);
        Self::mci(&format!("open \"{}\" type mpegvideo alias {}", path, alias));
        Self::mci(&format!("setaudio {} volume to {}", alias, ((volume * volume) * 1000.0) as i32));
        Self::mci(&format!("play {} from 0", alias));
        self.mci.push(MciVoice { alias, started: util::now() });
    }

    /// Libera las voces que ya han terminado.
    pub fn update(&mut self) {
        let sz = std::mem::size_of::<WAVEHDR>() as u32;
        self.voices.retain_mut(|v| unsafe {
            let flags = std::ptr::read_volatile(&v.hdr.dwFlags);
            if flags & WHDR_DONE != 0 {
                waveOutUnprepareHeader(v.hwo, &mut *v.hdr, sz);
                waveOutClose(v.hwo);
                false
            } else {
                true
            }
        });
        let now = util::now();
        self.mci.retain(|m| {
            if now - m.started < 0.3 {
                return true;
            }
            let mode = Self::mci(&format!("status {} mode", m.alias));
            if mode != "playing" || now - m.started > 30.0 {
                Self::mci(&format!("close {}", m.alias));
                false
            } else {
                true
            }
        });
    }

    pub fn busy(&self) -> bool {
        !self.voices.is_empty() || !self.mci.is_empty()
    }

    pub fn stop_all(&mut self) {
        let sz = std::mem::size_of::<WAVEHDR>() as u32;
        for v in self.voices.iter_mut() {
            unsafe {
                waveOutReset(v.hwo);
                waveOutUnprepareHeader(v.hwo, &mut *v.hdr, sz);
                waveOutClose(v.hwo);
            }
        }
        self.voices.clear();
        for m in self.mci.drain(..) {
            Self::mci(&format!("close {}", m.alias));
        }
    }

    pub fn loaded_count(&self) -> usize {
        self.cache.values().filter(|v| v.is_some()).count()
    }
}

impl Drop for SoundBank {
    fn drop(&mut self) {
        self.stop_all();
    }
}
