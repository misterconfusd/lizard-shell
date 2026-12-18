use std::{env, fs, path::PathBuf};

pub struct PhoneticEngine {
    pub layout: String,
    pub buf: String,
    pub custom_rules: Vec<(String, String)>,
}

impl PhoneticEngine {
    pub fn new(layout: &str) -> Self {
        let mut e = Self { layout: layout.to_string(), buf: String::new(), custom_rules: Vec::new() };
        e.load_layout(layout);
        e
    }

    pub fn load_layout(&mut self, layout: &str) {
        self.layout = layout.to_string();
        self.buf.clear();
        self.custom_rules.clear();
        if layout != "sinhala-phonetic" {
            let p = PathBuf::from(format!("{}/.config/niri/ime-layouts/{}.conf", env::var("HOME").unwrap_or_default(), layout));
            if let Ok(raw) = fs::read_to_string(p) {
                for l in raw.lines() {
                    let t = l.trim();
                    if t.is_empty() || t.starts_with('#') { continue; }
                    if let Some((k, v)) = t.split_once('=') {
                        self.custom_rules.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
                self.custom_rules.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
            }
        }
    }

    pub fn reset(&mut self) { self.buf.clear(); }

    pub fn render_sinhala(input: &str) -> String {
        let mut out = String::new();
        let bytes = input.as_bytes();
        let mut i = 0;

        // Exact Helakuru Sinhala Phonetic consonant map (longest prefixes first)
        let consonants: &[(&str, &str)] = &[
            ("Zdh", "ඳ"), ("zdh", "ඳ"),
            ("NG", "ක්‍ෂ"), ("Ch", "ඡ"), ("ch", "ච"),
            ("kh", "ඛ"), ("gh", "ඝ"), ("Th", "ථ"), ("th", "ත"),
            ("Dh", "ධ"), ("dh", "ද"), ("ph", "ඵ"), ("Bh", "භ"), ("bh", "භ"),
            ("sh", "ශ"),
            ("zk", "ඤ"), ("Zk", "ඤ"), ("zD", "ඞ"), ("ZD", "ඞ"),
            ("zg", "ඟ"), ("Zg", "ඟ"), ("zh", "ඥ"), ("Zh", "ඥ"),
            ("zj", "ඦ"), ("Zj", "ඦ"), ("zd", "ඬ"), ("Zd", "ඬ"),
            ("zq", "ඳ"), ("Zq", "ඳ"),
            ("k", "ක"), ("c", "ක"), ("C", "ක"), ("K", "ඛ"),
            ("g", "ග"), ("G", "ඝ"), ("X", "ඞ"),
            ("j", "ජ"), ("J", "ඣ"),
            ("t", "ට"), ("T", "ඨ"), ("d", "ඩ"), ("D", "ඪ"), ("N", "ණ"),
            ("q", "ද"), ("Q", "ධ"), ("n", "න"),
            ("p", "ප"), ("P", "ඵ"), ("b", "බ"), ("m", "ම"), ("M", "ම"), ("B", "ඹ"),
            ("y", "ය"), ("r", "ර"), ("R", "ර"), ("l", "ල"), ("L", "ළ"),
            ("w", "ව"), ("W", "ව"), ("v", "ව"), ("V", "ව"),
            ("S", "ෂ"), ("s", "ස"), ("h", "හ"), ("f", "ෆ"), ("F", "ෆ"),
        ];

        // Exact Helakuru independent vowels
        let indep_vowels: &[(&str, &str)] = &[
            ("sRuu", "ඎ"), ("sRu", "ඍ"),
            ("AA", "ඈ"), ("Aa", "ඈ"), ("aa", "ආ"),
            ("ii", "ඊ"), ("uu", "ඌ"), ("ee", "ඒ"), ("oo", "ඕ"), ("ou", "ඖ"), ("au", "ඖ"),
            ("A", "ඇ"), ("a", "අ"), ("I", "ඉ"), ("i", "ඉ"),
            ("U", "උ"), ("u", "උ"), ("E", "ඓ"), ("e", "එ"), ("O", "ඔ"), ("o", "ඔ"),
        ];

        // Exact Helakuru dependent vowel signs (pillam)
        let dep_vowels: &[(&str, &str)] = &[
            ("sRuu", "ෲ"), ("sRu", "ෘ"),
            ("AA", "ෑ"), ("Aa", "ෑ"), ("aa", "ා"),
            ("ii", "ී"), ("uu", "ූ"), ("ee", "ේ"), ("oo", "ෝ"), ("ou", "ෞ"), ("au", "ෞ"),
            ("A", "ැ"), ("a", ""), ("I", "ි"), ("i", "ි"),
            ("U", "ු"), ("u", "ු"), ("E", "ෛ"), ("e", "ෙ"), ("O", "ො"), ("o", "ො"),
        ];

        while i < bytes.len() {
            let rem = &input[i..];

            if rem.starts_with("zn") { out.push('ං'); i += 2; continue; }
            if rem.starts_with('x') { out.push('ං'); i += 1; continue; }
            if rem.starts_with('H') { out.push('ඃ'); i += 1; continue; }

            if let Some(&(ck, cv)) = consonants.iter().find(|&&(k, _)| rem.starts_with(k)) {
                i += ck.len();
                let ac = &input[i..];
                // Rakaransaya (r/R) & Yansaya (y/Y)
                if (ac.starts_with('r') || ac.starts_with('R')) && !ac.starts_with("ri") {
                    out.push_str(cv);
                    out.push_str("්‍ර");
                    i += 1;
                } else if ac.starts_with('y') || ac.starts_with('Y') {
                    out.push_str(cv);
                    out.push_str("්‍ය");
                    i += 1;
                } else {
                    out.push_str(cv);
                }

                let vr = &input[i..];
                if let Some(&(vk, vv)) = dep_vowels.iter().find(|&&(k, _)| vr.starts_with(k)) {
                    out.push_str(vv);
                    i += vk.len();
                } else {
                    out.push('්');
                }
                continue;
            }

            if let Some(&(vk, vv)) = indep_vowels.iter().find(|&&(k, _)| rem.starts_with(k)) {
                out.push_str(vv);
                i += vk.len();
                continue;
            }

            let ch = rem.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    pub fn render(&self) -> String {
        if self.layout == "sinhala-phonetic" || self.custom_rules.is_empty() {
            return Self::render_sinhala(&self.buf);
        }
        let mut out = String::new();
        let mut i = 0;
        while i < self.buf.len() {
            let rem = &self.buf[i..];
            if let Some((k, v)) = self.custom_rules.iter().find(|(k, _)| rem.starts_with(k.as_str())) {
                out.push_str(v);
                i += k.len();
            } else {
                let ch = rem.chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    }

    pub fn process_key(&mut self, sym: u32, mods: u32) -> (bool, String, String) {
        if (mods & (1 << 2)) != 0 || (mods & (1 << 3)) != 0 || (mods & (1 << 6)) != 0 {
            return (false, String::new(), self.render());
        }
        if sym == 0xff08 {
            return if !self.buf.is_empty() { self.buf.pop(); (true, String::new(), self.render()) } else { (false, String::new(), String::new()) };
        }
        if sym == 0xff1b && !self.buf.is_empty() {
            self.buf.clear();
            return (true, String::new(), String::new());
        }
        if matches!(sym, 0x0020 | 0xff0d | 0xff8d | 0xff09) {
            if !self.buf.is_empty() {
                let mut c = self.render();
                self.buf.clear();
                if sym == 0x0020 { c.push(' '); }
                return (true, c, String::new());
            }
            return (false, String::new(), String::new());
        }
        if (0x0021..=0x007e).contains(&sym) {
            let ch = char::from_u32(sym).unwrap();
            if ch.is_ascii_alphabetic() {
                self.buf.push(ch);
                return (true, String::new(), self.render());
            }
            let mut c = if !self.buf.is_empty() { let s = self.render(); self.buf.clear(); s } else { String::new() };
            c.push(ch);
            return (true, c, String::new());
        }
        (false, String::new(), self.render())
    }
}
