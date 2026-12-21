use std::{
    fs,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, SystemTime},
};

fn read_mem_kb() -> (u64, u64) {
    let mut total = 0;
    let mut avail = 0;
    if let Ok(content) = fs::read_to_string("/proc/meminfo") {
        for line in content.lines() {
            if line.starts_with("MemTotal:") {
                total = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if line.starts_with("MemAvailable:") {
                avail = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
    }
    (total, avail)
}

fn clean_stale_tmp() {
    let home = std::env::var("HOME").unwrap_or_default();
    let cutoff = Duration::from_secs(7 * 24 * 3600);
    let now = SystemTime::now();

    let thumb_dir = PathBuf::from(format!("{}/.cache/thumbnails", home));
    if let Ok(entries) = fs::read_dir(thumb_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Ok(sub) = fs::read_dir(&p) {
                    for f in sub.flatten() {
                        if let Ok(meta) = f.metadata() {
                            if let Ok(mod_t) = meta.modified() {
                                if now.duration_since(mod_t).unwrap_or_default() > cutoff {
                                    let _ = fs::remove_file(f.path());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let _ = fs::remove_file("/tmp/lizard-shot-opt.png");
}

fn run_boost(auto_mode: bool) {
    let (total_kb, before_kb) = read_mem_kb();
    if total_kb == 0 {
        return;
    }

    let avail_pct = (before_kb as f64 / total_kb as f64) * 100.0;
    if auto_mode && avail_pct >= 24.0 {
        return;
    }

    clean_stale_tmp();
    let _ = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/bin/niri-drop-caches")
        .status();

    let (_, after_kb) = read_mem_kb();
    let gained_mb = after_kb.saturating_sub(before_kb) / 1024;
    let avail_mb = after_kb / 1024;

    if !auto_mode {
        let msg = if gained_mb > 0 {
            format!("Reclaimed +{} MB • {} MB available", gained_mb, avail_mb)
        } else {
            format!("Cache already clean • {} MB available", avail_mb)
        };
        let _ = Command::new("notify-send")
            .args(["-a", "Memory Booster", "-u", "low", "RAM Optimized", &msg])
            .status();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--daemon") {
        thread::sleep(Duration::from_secs(120));
        loop {
            run_boost(true);
            thread::sleep(Duration::from_secs(600));
        }
    } else {
        let auto_mode = args.iter().any(|a| a == "--auto");
        run_boost(auto_mode);
    }
}
