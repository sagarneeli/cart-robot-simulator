//! How long one step takes in a busy store. Run with `cargo bench -p sim`.

use sense::{Command, Drive};
use sim::store::{Crowd, StoreSpec, Style};
use sim::walk::scripted_walk;
use sim::world::World;
use std::time::Instant;

fn main() {
    for style in [Style::Market, Style::Corner, Style::Warehouse] {
        let mut walk = scripted_walk(3, Crowd::Busy, false);
        walk.spec = StoreSpec { style, ..walk.spec };
        let mut world = World::new(walk.spec);
        let mut times = Vec::new();
        for (i, to) in walk.path.iter().enumerate() {
            let t = Instant::now();
            if i % 5 == 0 {
                std::hint::black_box(world.observe(Command::Follow));
            }
            world.step_toward(*to, Drive { speed: 0.5, turn: 0.3 });
            times.push(t.elapsed().as_secs_f64() * 1e3);
        }
        times.sort_by(f64::total_cmp);
        let at = |q: f64| times[(q * (times.len() - 1) as f64) as usize];
        println!(
            "step/{style:?}: p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms",
            at(0.5),
            at(0.95),
            at(1.0)
        );
    }
}
