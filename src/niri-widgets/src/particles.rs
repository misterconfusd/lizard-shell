use gtk4::cairo::Context;
use std::f64::consts::PI;

#[derive(Clone, Copy)]
pub struct Dot {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r: f64,
    pub phase: f64,
}

pub struct ParticleField {
    pub dots: Vec<Dot>,
    pub drag_vx: f64,
    pub drag_vy: f64,
    pub lag_x: f64,
    pub lag_y: f64,
    pub lag_vx: f64,
    pub lag_vy: f64,
}

impl ParticleField {
    pub fn new(w: f64, h: f64) -> Self {
        let mut dots = Vec::with_capacity(42);
        for i in 0..42 {
            let fi = i as f64;
            let px = ((fi * 73.13) % (w - 16.0)).max(8.0);
            let py = ((fi * 41.79) % (h - 16.0)).max(8.0);
            let ang = fi * 1.618;
            dots.push(Dot {
                x: px,
                y: py,
                vx: ang.cos() * 0.45,
                vy: ang.sin() * 0.35,
                r: 1.3 + (i % 3) as f64 * 0.45,
                phase: fi * 0.37,
            });
        }
        Self { dots, drag_vx: 0.0, drag_vy: 0.0, lag_x: 0.0, lag_y: 0.0, lag_vx: 0.0, lag_vy: 0.0 }
    }

    pub fn inject_drag(&mut self, dx: f64, dy: f64, wobble_on: bool) {
        self.drag_vx = (dx * 0.35).clamp(-14.0, 14.0);
        self.drag_vy = (dy * 0.35).clamp(-14.0, 14.0);
        if wobble_on {
            // Strong Compiz / Linux Mint jelly-lag impulse per pointer delta
            self.lag_x = (self.lag_x - dx * 1.15).clamp(-26.0, 26.0);
            self.lag_y = (self.lag_y - dy * 0.85).clamp(-18.0, 18.0);
            self.lag_vx -= dx * 0.30;
            self.lag_vy -= dy * 0.22;
        }
        for d in &mut self.dots {
            d.vx -= self.drag_vx * 0.16;
            d.vy -= self.drag_vy * 0.16;
        }
    }

    pub fn is_wobbling(&self) -> bool {
        self.lag_x.abs() > 0.15 || self.lag_y.abs() > 0.15 || self.lag_vx.abs() > 0.15 || self.lag_vy.abs() > 0.15
    }

    pub fn step(&mut self, w: f64, h: f64, frame: u64, mode: u8) {
        let t = frame as f64 * 0.06;
        // Damped spring pulling bottom corners back under top corners
        let fx = -0.24 * self.lag_x - 0.32 * self.lag_vx;
        let fy = -0.24 * self.lag_y - 0.32 * self.lag_vy;
        self.lag_vx += fx;
        self.lag_vy += fy;
        self.lag_x = (self.lag_x + self.lag_vx).clamp(-28.0, 28.0);
        self.lag_y = (self.lag_y + self.lag_vy).clamp(-20.0, 20.0);

        for (i, d) in self.dots.iter_mut().enumerate() {
            let fi = i as f64;
            match mode % 3 {
                0 => {
                    d.vx = (d.vx + (t + d.phase).cos() * 0.04) * 0.94;
                    d.vy = (d.vy + (t * 0.8 + fi * 0.5).sin() * 0.04) * 0.94;
                    d.x += d.vx; d.y += d.vy;
                }
                1 => {
                    let col = (i % 14) as f64; let row = (i / 14) as f64;
                    let tx = 14.0 + col * ((w - 28.0) / 13.0);
                    let ty = 18.0 + row * 24.0 + (t * 1.4 + col * 0.55).sin() * 7.0;
                    d.vx = (d.vx + (tx - d.x) * 0.08) * 0.82;
                    d.vy = (d.vy + (ty - d.y) * 0.08) * 0.82;
                    d.x += d.vx; d.y += d.vy;
                }
                _ => {
                    d.vy = (d.vy + 0.05) * 0.95;
                    d.vx = (d.vx + (t + fi).sin() * 0.02) * 0.95;
                    d.x += d.vx; d.y += d.vy;
                    if d.y > h - 6.0 { d.y = 6.0; }
                }
            }
            if d.x < 6.0 { d.x = 6.0; d.vx = d.vx.abs() * 0.7; }
            if d.x > w - 6.0 { d.x = w - 6.0; d.vx = -d.vx.abs() * 0.7; }
            if d.y < 6.0 { d.y = 6.0; d.vy = d.vy.abs() * 0.7; }
            if d.y > h - 6.0 { d.y = h - 6.0; d.vy = -d.vy.abs() * 0.7; }
        }
    }

    pub fn draw(&self, cr: &Context, ox: f64, oy: f64, acc: (f64, f64, f64), frame: u64) {
        let t = frame as f64 * 0.08;
        for d in &self.dots {
            let alpha = 0.28 + 0.35 * ((t + d.phase).sin() * 0.5 + 0.5);
            cr.set_source_rgba(acc.0, acc.1, acc.2, alpha);
            cr.new_sub_path();
            cr.arc(ox + d.x, oy + d.y, d.r, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }
}
