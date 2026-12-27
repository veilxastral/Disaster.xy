//! Frame-time benchmark: plays every map with a full bot lobby and times the
//! game tick and the software render separately. Usage: perf_bench <assets_dir>
use disaster::assets::FsIo;
use disaster::characters::Kind;
use disaster::game::{Controls, Game};
use disaster::gfx::Frame;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

fn stats(v: &mut Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avg = v.iter().sum::<f64>() / v.len().max(1) as f64;
    let p95 = v[((v.len() as f64 * 0.95) as usize).min(v.len() - 1)];
    (avg, p95, *v.last().unwrap())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let assets = PathBuf::from(args.get(1).expect("assets dir"));
    let frames: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(600);
    let mut g = Game::new(Rc::new(FsIo(assets))).expect("game");
    // Third argument "low" draws the match at the old 480x270 (Low graphics quality).
    if args.get(3).map(|s| s == "low").unwrap_or(false) {
        g.graphics_quality = disaster::gfx::GraphicsQuality::Low;
    }
    println!("world scale {}", g.world_scale());
    let mut f = Frame::new();
    g.match_cfg.survivor_count = 7;
    let rooms = g.rooms.clone();
    let (mut all_t, mut all_r) = (Vec::new(), Vec::new());
    println!("{:<24} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8}", "map", "tick_avg", "tick_p95", "tick_max", "rend_avg", "rend_p95", "rend_max");
    for (i, r) in rooms.iter().enumerate() {
        let kind = if i % 2 == 0 { Kind::Tails } else { Kind::Exe };
        g.start_level(r, kind);
        let (mut tv, mut rv) = (Vec::new(), Vec::new());
        for t in 0..frames {
            let c = Controls { right: (t / 120) % 2 == 0, left: (t / 120) % 2 == 1, a: t % 70 < 12, ..Default::default() };
            let t0 = Instant::now();
            g.tick(&c);
            let t1 = Instant::now();
            g.render(&mut f);
            let t2 = Instant::now();
            tv.push((t1 - t0).as_secs_f64() * 1000.0);
            rv.push((t2 - t1).as_secs_f64() * 1000.0);
        }
        all_t.extend(tv.iter().copied());
        all_r.extend(rv.iter().copied());
        let (ta, tp, tm) = stats(&mut tv);
        let (ra, rp, rm) = stats(&mut rv);
        println!("{:<24} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>8.3}", r, ta, tp, tm, ra, rp, rm);
    }
    let (ta, tp, tm) = stats(&mut all_t);
    let (ra, rp, rm) = stats(&mut all_r);
    println!("{:<24} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>8.3}", "ALL", ta, tp, tm, ra, rp, rm);
}
