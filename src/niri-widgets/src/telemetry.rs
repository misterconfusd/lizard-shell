use std::{
    f64::consts::PI,
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex},
    thread,
    time::Duration,
};

pub static AUDIO_RUNNING: AtomicBool = AtomicBool::new(false);

pub fn find_running_monitor() -> Option<String> {
    let out = Command::new("pactl").args(["list", "short", "sources"]).output().ok()?;
    if !out.status.success() { return None; }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 2 && cols[1].ends_with(".monitor") && line.contains("RUNNING") {
            return Some(cols[1].to_string());
        }
    }
    None
}

pub fn read_now_playing() -> (String, String) {
    if let Ok(out) = Command::new("playerctl").args(["metadata", "--format", "{{status}}|||{{title}}|||{{artist}}"]).output() {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            let p: Vec<&str> = raw.trim().splitn(3, "|||").collect();
            if p.len() == 3 && !p[1].is_empty() {
                return (p[1].to_string(), if p[2].is_empty() { p[0].to_string() } else { p[2].to_string() });
            }
        }
    }
    if let Ok(out) = Command::new("pactl").args(["list", "sink-inputs"]).output() {
        if out.status.success() {
            let (mut app, mut media) = (String::new(), String::new());
            for l in String::from_utf8_lossy(&out.stdout).lines() {
                let t = l.trim();
                if let Some(v) = t.strip_prefix("application.name = ") { app = v.trim_matches('"').to_string(); }
                else if let Some(v) = t.strip_prefix("media.name = ") { media = v.trim_matches('"').to_string(); }
            }
            if !media.is_empty() || !app.is_empty() {
                return (if media.is_empty() { app.clone() } else { media }, if app.is_empty() { "PipeWire".into() } else { app });
            }
        }
    }
    ("No Active Media".into(), "Play audio in any app".into())
}

pub fn start_audio_thread(bands: Arc<Mutex<[f64; 32]>>) {
    thread::spawn(move || {
        const N: usize = 512;
        const SR: f64 = 16000.0;
        let mut coeffs = [0.0f64; 32];
        for i in 0..32 {
            let freq = 60.0 * (110.0f64).powf(i as f64 / 31.0);
            let k = (0.5 + (N as f64 * freq) / SR).floor();
            coeffs[i] = 2.0 * ((2.0 * PI * k) / N as f64).cos();
        }
        loop {
            let Some(mon_src) = find_running_monitor() else {
                AUDIO_RUNNING.store(false, Ordering::Relaxed);
                if let Ok(mut b) = bands.lock() { for v in b.iter_mut() { *v = 0.04; } }
                thread::sleep(Duration::from_millis(600));
                continue;
            };
            AUDIO_RUNNING.store(true, Ordering::Relaxed);
            let Ok(mut proc) = Command::new("parec")
                .args(["--raw", "--format=s16le", "--rate=16000", "--channels=1", "--latency-msec=25", "--process-time-msec=15", "-d", &mon_src])
                .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            else { thread::sleep(Duration::from_secs(1)); continue; };
            let Some(mut out) = proc.stdout.take() else { let _ = proc.kill(); continue; };
            let mut raw = [0u8; N * 2];
            let mut samples = [0.0f64; N];
            let mut idle_frames = 0u32;
            while out.read_exact(&mut raw).is_ok() {
                let mut energy = 0.0;
                for i in 0..N {
                    let s = i16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]) as f64 / 32768.0;
                    samples[i] = s * 0.5 * (1.0 - ((2.0 * PI * i as f64) / (N as f64 - 1.0)).cos());
                    energy += s * s;
                }
                if energy < 1e-8 {
                    idle_frames += 1;
                    if let Ok(mut b) = bands.lock() { for v in b.iter_mut() { *v = (*v * 0.78).max(0.04); } }
                    if idle_frames > 60 { break; }
                } else {
                    idle_frames = 0;
                    if let Ok(mut b) = bands.lock() {
                        for idx in 0..32 {
                            let c = coeffs[idx];
                            let (mut q1, mut q2) = (0.0, 0.0);
                            for &x in &samples { let q0 = c * q1 - q2 + x; q2 = q1; q1 = q0; }
                            let mag = (q1 * q1 + q2 * q2 - q1 * q2 * c).max(0.0).sqrt() / (N as f64 * 0.09);
                            let tilted = (mag * (1.0 + idx as f64 * 0.14)).clamp(0.0, 1.0);
                            b[idx] = (b[idx] * 0.42 + tilted * 0.58).clamp(0.04, 1.0);
                        }
                    }
                }
            }
            let _ = proc.kill(); let _ = proc.wait();
            unsafe { libc::malloc_trim(0); }
        }
    });
}

pub fn read_cpu_times() -> (u64, u64) {
    if let Ok(s) = fs::read_to_string("/proc/stat") {
        if let Some(l) = s.lines().next() {
            let n: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            if n.len() >= 4 { return (n[3] + n.get(4).copied().unwrap_or(0), n.iter().sum()); }
        }
    }
    (0, 1)
}
pub fn read_mem_pct() -> f64 {
    let (mut t, mut a) = (1u64, 0u64);
    if let Ok(s) = fs::read_to_string("/proc/meminfo") {
        for l in s.lines() {
            if l.starts_with("MemTotal:") { t = l.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(1); }
            else if l.starts_with("MemAvailable:") { a = l.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0); }
        }
    }
    ((t.saturating_sub(a)) as f64 / t.max(1) as f64).clamp(0.0, 1.0)
}
pub fn read_disk_pct() -> f64 {
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(b"/\0".as_ptr() as *const libc::c_char, &mut st) == 0 && st.f_blocks > 0 {
            return (st.f_blocks.saturating_sub(st.f_bfree) as f64 / st.f_blocks as f64).clamp(0.0, 1.0);
        }
    }
    0.0
}
pub fn read_bat_pct() -> Option<f64> {
    if let Ok(rd) = fs::read_dir("/sys/class/power_supply") {
        for e in rd.flatten() {
            if let Ok(v) = fs::read_to_string(e.path().join("capacity")) {
                if let Ok(p) = v.trim().parse::<f64>() { return Some((p / 100.0).clamp(0.0, 1.0)); }
            }
        }
    }
    None
}
pub fn read_net_bytes() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    if let Ok(s) = fs::read_to_string("/proc/net/dev") {
        for l in s.lines().skip(2) {
            if let Some((iface, rest)) = l.split_once(':') {
                let n = iface.trim();
                if n == "lo" || n.starts_with("vir") || n.starts_with("docker") { continue; }
                let c: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if c.len() >= 9 { rx += c[0]; tx += c[8]; }
            }
        }
    }
    (rx, tx)
}
pub fn fmt_rate(bps: u64) -> String {
    if bps >= 1_048_576 { format!("{:.1} MB/s", bps as f64 / 1_048_576.0) } else { format!("{} KB/s", bps / 1024) }
}
pub fn read_uptime() -> String {
    if let Ok(s) = fs::read_to_string("/proc/uptime") {
        if let Some(sec) = s.split_whitespace().next().and_then(|x| x.parse::<f64>().ok()) {
            let m = (sec as u64) / 60;
            return format!("Up {}h {}m", m / 60, m % 60);
        }
    }
    "Up 0m".into()
}
pub fn read_trash_info() -> (usize, String) {
    let home = std::env::var("HOME").unwrap_or_default();
    let dir = format!("{}/.local/share/Trash/files", home);
    let mut count = 0usize;
    let mut bytes = 0u64;
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            count += 1;
            if let Ok(m) = e.metadata() { bytes += m.len(); }
        }
    }
    let sz = if bytes >= 1_073_741_824 { format!("{:.1} GB", bytes as f64 / 1_073_741_824.0) }
             else if bytes >= 1_048_576 { format!("{:.1} MB", bytes as f64 / 1_048_576.0) }
             else { format!("{} KB", bytes / 1024) };
    (count, sz)
}
pub fn empty_trash() {
    let home = std::env::var("HOME").unwrap_or_default();
    for sub in ["files", "info"] {
        let p = format!("{}/.local/share/Trash/{}", home, sub);
        if Path::new(&p).exists() {
            let _ = fs::remove_dir_all(&p);
            let _ = fs::create_dir_all(&p);
        }
    }
}
pub fn fetch_colombo_weather() -> String {
    let mut city = "UDAGAMA, GAMPOLA".to_string();
    let mut lat = "7.1643".to_string();
    let mut lon = "80.5696".to_string();
    let p = format!("{}/.config/niri/widgets.conf", std::env::var("HOME").unwrap_or_default());
    if let Ok(raw) = fs::read_to_string(p) {
        for l in raw.lines() {
            if let Some((k, v)) = l.split_once('=') {
                match k.trim() {
                    "wx_city" if !v.trim().is_empty() => city = v.trim().to_uppercase(),
                    "wx_lat" if !v.trim().is_empty() => lat = v.trim().to_string(),
                    "wx_lon" if !v.trim().is_empty() => lon = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    let url = format!("https://open-meteo.com{}&longitude={}&current=temperature_2m,weather_code", lat, lon);
    if let Ok(o) = Command::new("curl").args(["-fsSL", "--max-time", "4", &url]).output() {
        if o.status.success() {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&o.stdout) {
                let t = v["current"]["temperature_2m"].as_f64().unwrap_or(24.0);
                let d = match v["current"]["weather_code"].as_i64().unwrap_or(0) {
                    0 => "Clear Sky", 1..=3 => "Partly Cloudy", 45 | 48 => "Misty Hills",
                    51..=67 => "Light Rain", 80..=82 => "Rain Showers", 95..=99 => "Thunderstorm", _ => "Hill Breeze",
                };
                return format!("{}  •  {:.0}°C  •  {}", city, t, d);
            }
        }
    }
    format!("{}  •  24°C  •  HILL COUNTRY", city)
}
