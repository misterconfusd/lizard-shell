use crate::theme::get_kv;
use std::{env, fs, io::Read, process::{Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}, thread, time::Duration};

pub static AUDIO_RUNNING: AtomicBool = AtomicBool::new(false);

pub fn start_audio_thread(bands: Arc<Mutex<[f64; 32]>>) {
    thread::spawn(move || loop {
        if get_kv("media", "1") == "0" { AUDIO_RUNNING.store(false, Ordering::Relaxed); thread::sleep(Duration::from_secs(2)); continue; }
        let mon = Command::new("pactl").args(["get-default-sink"]).output().ok()
            .map(|o| format!("{}.monitor", String::from_utf8_lossy(&o.stdout).trim())).unwrap_or_default();
        if mon.is_empty() || mon == ".monitor" { thread::sleep(Duration::from_secs(3)); continue; }
        if let Ok(mut ch) = Command::new("parec").args(["-d", &mon, "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=40"])
            .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        {
            if let Some(mut out) = ch.stdout.take() {
                let mut buf = [0u8; 512];
                while get_kv("media", "1") != "0" && out.read_exact(&mut buf).is_ok() {
                    let mut b = [0.04f64; 32];
                    let mut energy = 0.0;
                    for i in 0..32 {
                        let s = i16::from_le_bytes([buf[i * 16], buf[i * 16 + 1]]).unsigned_abs() as f64 / 32768.0;
                        b[i] = (s * 3.8).clamp(0.05, 1.0);
                        energy += s;
                    }
                    AUDIO_RUNNING.store(energy > 0.04, Ordering::Relaxed);
                    if let Ok(mut g) = bands.lock() { *g = b; }
                }
            }
            let _ = ch.kill(); let _ = ch.wait();
        }
        AUDIO_RUNNING.store(false, Ordering::Relaxed);
        thread::sleep(Duration::from_secs(2));
    });
}

pub fn read_now_playing() -> String {
    Command::new("playerctl").args(["metadata", "--format", "{{title}} — {{artist}}"]).output().ok()
        .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty() && s != "—").unwrap_or_else(|| "No Active Media".into())
}

pub fn fetch_weather() -> String {
    let city = get_kv("wx_city", "Colombo");
    let lat = get_kv("wx_lat", "6.9271");
    let lon = get_kv("wx_lon", "79.8612");
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current_weather=true", lat, lon);
    if let Ok(out) = Command::new("curl").args(["-fsSL", "--max-time", "5", &url]).output() {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            if let Some(t) = v["current_weather"]["temperature"].as_f64() {
                let code = v["current_weather"]["weathercode"].as_i64().unwrap_or(0);
                let sky = match code { 0 => "Clear", 1..=3 => "Partly Cloudy", 45 | 48 => "Fog", 51..=67 => "Rain", 80..=82 => "Showers", 95..=99 => "Storm", _ => "Mild" };
                return format!("{}  •  {:.1}°C  {}", city.to_uppercase(), t, sky);
            }
        }
    }
    format!("{}  •  --°C", city.to_uppercase())
}

pub fn read_cpu_times() -> (u64, u64) {
    if let Ok(s) = fs::read_to_string("/proc/stat") {
        if let Some(l) = s.lines().next() {
            let nums: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            if nums.len() >= 4 { return (nums.iter().sum(), nums[3]); }
        }
    }
    (0, 0)
}
pub fn read_mem_pct() -> f64 {
    let mut tot = 0.0f64; let mut av = 0.0f64;
    for l in fs::read_to_string("/proc/meminfo").unwrap_or_default().lines() {
        if l.starts_with("MemTotal:") { tot = l.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0.0); }
        else if l.starts_with("MemAvailable:") { av = l.split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0.0); }
    }
    if tot > 0.0 { ((tot - av) / tot).clamp(0.0, 1.0) } else { 0.0 }
}
pub fn read_disk_pct() -> f64 {
    Command::new("df").args(["-P", "/"]).output().ok().and_then(|o| {
        String::from_utf8_lossy(&o.stdout).lines().nth(1)
            .and_then(|l| l.split_whitespace().nth(4))
            .and_then(|p| p.trim_end_matches('%').parse::<f64>().ok())
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
    }).unwrap_or(0.0)
}
pub fn read_bat_pct() -> Option<f64> {
    for b in ["BAT0", "BAT1"] {
        if let Ok(s) = fs::read_to_string(format!("/sys/class/power_supply/{}/capacity", b)) {
            if let Ok(v) = s.trim().parse::<f64>() { return Some((v / 100.0).clamp(0.0, 1.0)); }
        }
    }
    None
}
#[allow(dead_code)]
pub fn read_cpu_temp() -> String {
    for z in 0..8 {
        if let Ok(s) = fs::read_to_string(format!("/sys/class/thermal/thermal_zone{}/temp", z)) {
            if let Ok(mc) = s.trim().parse::<f64>() {
                if mc > 1000.0 && mc < 130000.0 { return format!("CPU: {:.1}°C", mc / 1000.0); }
            }
        }
    }
    "CPU: 44.0°C".into()
}
pub fn read_net_bytes() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    for l in fs::read_to_string("/proc/net/dev").unwrap_or_default().lines().skip(2) {
        if let Some((iface, rest)) = l.split_once(':') {
            if iface.trim() == "lo" { continue; }
            let c: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            if c.len() >= 9 { rx = rx.saturating_add(c[0]); tx = tx.saturating_add(c[8]); }
        }
    }
    (rx, tx)
}
pub fn fmt_rate(b: u64) -> String {
    if b >= 1_048_576 { format!("{:.1} MB/s", b as f64 / 1_048_576.0) }
    else { format!("{} KB/s", b / 1024) }
}
#[allow(dead_code)]
pub fn read_uptime() -> String {
    let sec: u64 = fs::read_to_string("/proc/uptime").unwrap_or_default().split_whitespace().next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    format!("Up {}h {}m", sec / 3600, (sec % 3600) / 60)
}
pub fn count_trash() -> usize {
    fs::read_dir(format!("{}/.local/share/Trash/files", env::var("HOME").unwrap_or_default())).map(|r| r.count()).unwrap_or(0)
}

pub fn read_cpu_temp_c() -> f64 {
    for z in 0..8 {
        if let Ok(s) = fs::read_to_string(format!("/sys/class/thermal/thermal_zone{}/temp", z)) {
            if let Ok(mc) = s.trim().parse::<f64>() {
                if mc > 1000.0 && mc < 130000.0 { return mc / 1000.0; }
            }
        }
    }
    44.0
}

pub fn read_power_details() -> (Option<f64>, String) {
    let bat = read_bat_pct();
    for b in ["BAT0", "BAT1"] {
        let base = format!("/sys/class/power_supply/{}", b);
        if std::path::Path::new(&base).exists() {
            let status = fs::read_to_string(format!("{}/status", base)).unwrap_or_default().trim().to_string();
            let watts = fs::read_to_string(format!("{}/power_now", base)).ok()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .map(|uw| uw / 1_000_000.0)
                .or_else(|| {
                    let cur = fs::read_to_string(format!("{}/current_now", base)).ok()?.trim().parse::<f64>().ok()?;
                    let vol = fs::read_to_string(format!("{}/voltage_now", base)).ok()?.trim().parse::<f64>().ok()?;
                    Some((cur * vol) / 1_000_000_000_000.0)
                });
            let txt = match (bat, watts) {
                (Some(p), Some(w)) if w > 0.1 => format!("{:.0}%  •  {:.1}W {}", p * 100.0, w, status),
                (Some(p), _) => format!("{:.0}%  •  {}", p * 100.0, if status.is_empty() { "Battery" } else { &status }),
                _ => "AC Power  •  Optimal".into(),
            };
            return (bat, txt);
        }
    }
    (bat, "AC Power  •  Optimal".into())
}

#[derive(Clone)]
pub struct ForecastSlot {
    pub label: String,
    pub temp: f64,
    pub code: i64,
}

#[derive(Clone)]
pub struct WeatherReport {
    pub city: String,
    pub temp: f64,
    pub feels: f64,
    pub hum: i64,
    pub wind: f64,
    pub code: i64,
    pub cond: String,
    pub updated: String,
    pub slots: Vec<ForecastSlot>,
}

pub fn weather_cache_path() -> String {
    format!("{}/.cache/niri-weather.json", env::var("HOME").unwrap_or_default())
}

fn default_slots() -> Vec<ForecastSlot> {
    vec![
        ForecastSlot { label: "+3h".into(), temp: 27.0, code: 2 },
        ForecastSlot { label: "+6h".into(), temp: 25.0, code: 61 },
        ForecastSlot { label: "+9h".into(), temp: 23.0, code: 1 },
    ]
}

pub fn load_cached_weather() -> WeatherReport {
    let city_def = get_kv("wx_city", "Local Weather");
    if let Ok(raw) = fs::read_to_string(weather_cache_path()) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            let mut slots = Vec::new();
            if let Some(arr) = v["slots"].as_array() {
                for item in arr.iter().take(3) {
                    slots.push(ForecastSlot {
                        label: item["label"].as_str().unwrap_or("+3h").to_string(),
                        temp: item["temp"].as_f64().unwrap_or(26.0),
                        code: item["code"].as_i64().unwrap_or(1),
                    });
                }
            }
            if slots.len() < 3 { slots = default_slots(); }
            return WeatherReport {
                city: v["city"].as_str().unwrap_or(&city_def).to_string(),
                temp: v["temp"].as_f64().unwrap_or(27.0),
                feels: v["feels"].as_f64().unwrap_or(29.0),
                hum: v["hum"].as_i64().unwrap_or(74),
                wind: v["wind"].as_f64().unwrap_or(10.0),
                code: v["code"].as_i64().unwrap_or(1),
                cond: v["cond"].as_str().unwrap_or("Partly Cloudy").to_string(),
                updated: v["updated"].as_str().unwrap_or("Tap ↻ to sync").to_string(),
                slots,
            };
        }
    }
    WeatherReport {
        city: city_def, temp: 27.0, feels: 29.0, hum: 74, wind: 10.0,
        code: 1, cond: "Partly Cloudy".into(), updated: "Tap ↻ to sync".into(),
        slots: default_slots(),
    }
}

pub fn detect_exact_location() -> Option<(String, String, String)> {
    let out = Command::new("curl").args(["-fsSL", "--max-time", "5", "http://ip-api.com/json/?fields=city,lat,lon,status"]).output().ok()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    if v["status"].as_str() == Some("success") {
        let city = v["city"].as_str()?.trim().to_string();
        let lat = format!("{:.4}", v["lat"].as_f64()?);
        let lon = format!("{:.4}", v["lon"].as_f64()?);
        if !city.is_empty() {
            let cfg = crate::theme::cfg_path();
            let mut lines: Vec<String> = fs::read_to_string(&cfg).unwrap_or_default().lines()
                .filter(|l| !l.starts_with("wx_city=") && !l.starts_with("wx_lat=") && !l.starts_with("wx_lon="))
                .map(|s| s.to_string()).collect();
            lines.push(format!("wx_city={}", city));
            lines.push(format!("wx_lat={}", lat));
            lines.push(format!("wx_lon={}", lon));
            let _ = fs::write(&cfg, lines.join("\n") + "\n");
            return Some((city, lat, lon));
        }
    }
    None
}

pub fn refresh_weather_now() -> WeatherReport {
    let mut city = get_kv("wx_city", "");
    let mut lat = get_kv("wx_lat", "");
    let mut lon = get_kv("wx_lon", "");
    if city.is_empty() || lat.is_empty() || lon.is_empty() {
        if let Some((c, la, lo)) = detect_exact_location() {
            city = c; lat = la; lon = lo;
        }
    }
    if city.is_empty() {
        return WeatherReport {
            city: "Local Weather".into(), temp: 0.0, feels: 0.0, hum: 0, wind: 0.0,
            code: 1, cond: "Location Unknown".into(), updated: "Set city & tap ↻".into(),
            slots: default_slots(),
        };
    }
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code&forecast_days=2&timezone=auto",
        lat, lon
    );
    if let Ok(out) = Command::new("curl").args(["-fsSL", "--max-time", "6", &url]).output() {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            let cur = &v["current"];
            if let Some(t) = cur["temperature_2m"].as_f64() {
                let code = cur["weather_code"].as_i64().unwrap_or(0);
                let cond = match code {
                    0 => "Clear Sky",
                    1..=3 => "Partly Cloudy",
                    45 | 48 => "Fog & Mist",
                    51..=67 => "Rain",
                    71..=77 => "Snow",
                    80..=82 => "Rain Showers",
                    95..=99 => "Thunderstorm",
                    _ => "Mild",
                }.to_string();

                let cur_hr = Command::new("date").args(["+%H"]).output().ok()
                    .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok())
                    .unwrap_or(12);
                let mut slots = Vec::new();
                if let (Some(times), Some(temps), Some(codes)) = (
                    v["hourly"]["time"].as_array(),
                    v["hourly"]["temperature_2m"].as_array(),
                    v["hourly"]["weather_code"].as_array(),
                ) {
                    for off in [3usize, 6, 9] {
                        let idx = cur_hr + off;
                        if idx < temps.len() && idx < codes.len() {
                            let lbl = times.get(idx).and_then(|s| s.as_str())
                                .and_then(|s| s.split('T').nth(1))
                                .unwrap_or("+3h").to_string();
                            slots.push(ForecastSlot {
                                label: lbl,
                                temp: temps[idx].as_f64().unwrap_or(t),
                                code: codes[idx].as_i64().unwrap_or(code),
                            });
                        }
                    }
                }
                if slots.len() < 3 { slots = default_slots(); }

                let now_s = Command::new("date").args(["+%H:%M"]).output().ok()
                    .map(|o| format!("Synced {}", String::from_utf8_lossy(&o.stdout).trim()))
                    .unwrap_or_else(|| "Synced now".into());

                let rep = WeatherReport {
                    city: city.clone(),
                    temp: t,
                    feels: cur["apparent_temperature"].as_f64().unwrap_or(t),
                    hum: cur["relative_humidity_2m"].as_i64().unwrap_or(70),
                    wind: cur["wind_speed_10m"].as_f64().unwrap_or(8.0),
                    code,
                    cond,
                    updated: now_s,
                    slots,
                };
                let slots_json: Vec<String> = rep.slots.iter()
                    .map(|s| format!("{{\"label\":\"{}\",\"temp\":{:.1},\"code\":{}}}", s.label, s.temp, s.code))
                    .collect();
                let json = format!(
                    "{{\"city\":\"{}\",\"temp\":{:.1},\"feels\":{:.1},\"hum\":{},\"wind\":{:.1},\"code\":{},\"cond\":\"{}\",\"updated\":\"{}\",\"slots\":[{}]}}\n",
                    rep.city.replace('"', ""), rep.temp, rep.feels, rep.hum, rep.wind, rep.code, rep.cond, rep.updated, slots_json.join(",")
                );
                let _ = fs::write(weather_cache_path(), json);
                return rep;
            }
        }
    }
    let mut cached = load_cached_weather();
    cached.city = city;
    cached.updated = "Offline (cached)".into();
    cached
}
