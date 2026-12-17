//! How long one decision takes for each driver in a busy store, from scan to
//! wheel command. Run with `cargo bench -p sim --bench plan`.

use sense::drivers::{driver, DRIVERS};
use sense::robot::Robot;
use sense::{Command, Drive};
use sim::store::{Crowd, StoreSpec, Style};
use sim::walk::scripted_walk;
use sim::world::World;
use std::time::Instant;

fn main() {
    for name in DRIVERS {
        let mut times = Vec::new();
        for style in [Style::Market, Style::Corner, Style::Warehouse] {
            let mut walk = scripted_walk(3, Crowd::Busy, false);
            walk.spec = StoreSpec { style, ..walk.spec };
            let mut world = World::new(walk.spec);
            let t = world.truth();
            let colors = t.shopper.looks.colors();
            let mut robot = Robot::new(&world.plan(), t.cart, colors, driver(name));
            let mut drive = Drive::default();
            for (i, to) in walk.path.iter().enumerate() {
                if i % 5 == 0 {
                    let o = world.observe(Command::Follow);
                    let start = Instant::now();
                    drive = robot.decide(&o).drive;
                    times.push(start.elapsed().as_secs_f64() * 1e3);
                }
                world.step_toward(*to, drive);
            }
        }
        times.sort_by(f64::total_cmp);
        let at = |q: f64| times[(q * (times.len() - 1) as f64) as usize];
        println!(
            "plan/{name}: p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            at(0.5),
            at(0.95),
            at(1.0)
        );
    }
}
