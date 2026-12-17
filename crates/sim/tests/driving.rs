use sense::drivers::{driver, DRIVERS};
use sense::grid::Grid;
use sense::math::{vec2, Rect, Rng, Vec2};
use sense::robot::Robot;
use sense::{Command, Drive, FloorPlan, Pose};
use sim::store::{Crowd, Store, StoreSpec, Style};
use sim::walk::scripted_walk;
use sim::world::World;

const STYLES: [Style; 3] = [Style::Market, Style::Corner, Style::Warehouse];

fn map(size: f64, shelves: &[Rect]) -> Grid {
    Grid::new(&FloorPlan { size: vec2(size, size), shelves: shelves.to_vec() }, 0.1, 1.0)
}

#[test]
fn paths_match_hand_worked_maps() {
    let (a, b) = (vec2(0.5, 0.5), vec2(4.5, 4.5));
    for guided in [false, true] {
        // Four diagonal steps across an empty floor.
        assert_eq!(map(5.0, &[]).search(a, b, guided).unwrap().cost, 56);
        // Up and over a wall with one gap, without cutting its corners.
        let wall = map(5.0, &[Rect::new(2.0, 0.0, 1.0, 4.0)]);
        assert_eq!(wall.search(a, vec2(4.5, 0.5), guided).unwrap().cost, 108);
        // No gap, no way.
        let closed = map(5.0, &[Rect::new(2.0, 0.0, 1.0, 5.0)]);
        assert!(closed.search(a, b, guided).is_none());
    }
}

#[test]
fn dijkstra_and_astar_agree() {
    let mut rng = Rng::new(9, 9);
    let (mut plain, mut guided) = (0u64, 0u64);
    for n in 0..1_000 {
        let shelves: Vec<Rect> = (0..40)
            .map(|_| Rect::new(rng.below(20) as f64, rng.below(20) as f64, 1.0, 1.0))
            .collect();
        let g = map(20.0, &shelves);
        let mut spot = || vec2(rng.range(0.0, 20.0), rng.range(0.0, 20.0));
        let (from, to) = (spot(), spot());
        let (a, b) = (g.search(from, to, false), g.search(from, to, true));
        assert_eq!(a.as_ref().map(|f| f.cost), b.as_ref().map(|f| f.cost), "{n}");
        if let (Some(a), Some(b)) = (a, b) {
            plain += a.cells_checked as u64;
            guided += b.cells_checked as u64;
        }
    }
    assert!(guided * 2 < plain, "A* checks {guided} squares and Dijkstra {plain}");
}

/// A bare room with the given shelves.
fn room(size: Vec2, shelves: Vec<Rect>) -> World {
    let slots = Vec::new();
    let store = Store { size, shelves, checkouts: Vec::new(), slots, entrance: vec2(2.0, 1.2) };
    World::in_store(store, &StoreSpec { seed: 1, style: Style::Market, crowd: Crowd::Empty })
}

struct Run {
    world: World,
    robot: Robot,
    drive: Drive,
    ticks: u32,
    contacts: u32,
    bumps: u32,
}

impl Run {
    fn new(world: World, name: &str) -> Run {
        let t = world.truth();
        let colors = t.shopper.looks.colors();
        let robot = Robot::new(&world.plan(), t.cart, colors, driver(name));
        Run { world, robot, drive: Drive::default(), ticks: 0, contacts: 0, bumps: 0 }
    }
    fn step(&mut self, to: Vec2, command: Command) {
        if self.ticks.is_multiple_of(5) {
            let o = self.world.observe(command);
            self.drive = self.robot.decide(&o).drive;
        }
        self.ticks += 1;
        self.world.step_toward(to, self.drive);
        let t = self.world.truth();
        self.contacts += t.contact as u32;
        self.bumps += t.bumped as u32;
    }
    fn gap(&self) -> f64 {
        let t = self.world.truth();
        (t.shopper.position - t.cart.position()).length()
    }
}

#[test]
fn every_driver_rounds_a_shelf() {
    for name in DRIVERS {
        // The shopper waits behind a shelf; the cart has seen where they went.
        let mut w = room(vec2(12.0, 8.0), vec![Rect::new(5.0, 2.0, 0.9, 4.0)]);
        w.place(Pose { x: 2.0, y: 4.5, heading: 1.2 }, vec2(3.2, 6.6));
        let mut run = Run::new(w, name);
        let corner = vec2(8.0, 7.0);
        for i in 0..1_500 {
            run.step(if i < 400 { corner } else { vec2(8.0, 4.0) }, Command::Follow);
        }
        assert!(run.gap() < 2.2, "{name} ends {:.1} m away", run.gap());
        assert_eq!(run.contacts, 0, "{name}");
    }
}

#[test]
fn keeps_its_distance_and_waits() {
    for name in DRIVERS {
        let mut w = room(vec2(20.0, 8.0), vec![]);
        w.place(Pose { x: 2.0, y: 4.0, heading: 0.0 }, vec2(5.0, 4.0));
        let mut run = Run::new(w, name);
        for _ in 0..500 {
            run.step(vec2(5.0, 4.0), Command::Follow);
        }
        assert!((run.gap() - 1.2).abs() < 0.25, "{name} stands {:.2} m away", run.gap());
        for _ in 0..500 {
            run.step(vec2(15.0, 4.0), Command::Wait);
        }
        assert!(run.gap() > 9.0, "{name} was told to wait");
    }
}

#[test]
fn stops_in_time() {
    for seed in 0..60 {
        let spec = StoreSpec { seed, style: STYLES[seed as usize % 3], crowd: Crowd::Empty };
        let mut w = World::new(spec);
        let mut robot = Robot::new(&w.plan(), w.truth().cart, [0.0; 12], None);
        let mut rng = Rng::new(seed, 8);
        let mut wanted = Drive::default();
        let (mut drive, mut fast) = (wanted, 0.0f64);
        for i in 0..3_000 {
            if i % 5 == 0 {
                if i % 100 == 0 {
                    wanted = Drive { speed: rng.range(0.4, 1.6), turn: rng.range(-1.2, 1.2) };
                }
                let o = w.observe(Command::Follow);
                robot.perceive(&o);
                drive = robot.check(wanted).0;
            }
            w.step(Vec2::default(), drive);
            let t = w.truth();
            assert!(!t.contact, "{seed}: touched something at step {i}");
            fast = fast.max(t.cart_speed);
        }
        assert!(fast > 0.3, "{seed}: it does move");
    }
}

#[test]
fn backs_out_of_a_dead_end() {
    for name in DRIVERS {
        // A closed aisle two meters wide, with the shopper at its far end.
        let walls = vec![Rect::new(4.0, 0.0, 8.0, 3.0), Rect::new(4.0, 5.0, 8.0, 3.0)];
        let mut w = room(vec2(12.0, 8.0), walls);
        w.place(Pose { x: 9.9, y: 4.0, heading: 0.0 }, vec2(11.4, 4.0));
        let mut run = Run::new(w, name);
        for _ in 0..100 {
            run.step(vec2(11.4, 4.0), Command::Follow);
        }
        // They turn round and walk toward the cart, which has to roll back 6 m.
        let (mut way, mut out, mut target) = (None, None, 11.4);
        for i in 0..1_000 {
            target = (target - 0.02f64).max(2.5);
            run.step(vec2(target, 4.0), Command::Follow);
            let (t, now) = (run.world.truth(), i as f64 / 50.0);
            if t.cart_speed < -0.2 {
                way = way.or(Some(now));
            }
            if t.shopper.position.x < 3.5 {
                out = out.or(Some(now));
            }
        }
        assert!(way.is_some_and(|t| t < 3.0), "{name} gives way after {way:?}");
        assert!(out.is_some_and(|t| t < 18.0), "{name} lets them out after {out:?}");
        assert_eq!(run.contacts, 0, "{name}");
        assert!(run.bumps < 50, "{name} is walked into for {} steps", run.bumps);
        assert!(run.gap() < 2.5, "{name} follows them out, {:.1} m away", run.gap());
    }
}

#[test]
fn follows_ordinary_walks_in_an_empty_store() {
    for name in DRIVERS {
        let (mut near, mut all, mut contacts, mut lost) = (0, 0, 0, 0);
        for seed in 200..230 {
            let walk = scripted_walk(seed, Crowd::Empty, false);
            let mut run = Run::new(World::new(walk.spec), name);
            let (mut away, mut longest) = (0, 0);
            for p in &walk.path {
                run.step(*p, Command::Follow);
                all += 1;
                let close = run.gap() < 3.0;
                near += close as u32;
                away = if close { 0 } else { away + 1 };
                longest = longest.max(away);
            }
            lost += (longest > 500) as u32;
            contacts += run.contacts;
        }
        let near = near as f64 / all as f64;
        println!("{name}: near {near:.3}, far for 10 s in {lost} of 30, contact steps {contacts}");
        assert!(near > if name == "bug2" { 0.6 } else { 0.85 }, "{name}: {near:.2}");
    }
}

#[test]
fn drivers_cannot_see_the_truth() {
    let manifest = include_str!("../../sense/Cargo.toml");
    let after = manifest.split("[dependencies]").nth(1).unwrap();
    let names: Vec<&str> = after.lines().filter_map(|l| l.split(" =").next()).collect();
    assert_eq!(names.iter().filter(|n| !n.is_empty()).collect::<Vec<_>>(), [&"libm"]);
}

/// Where the cart settles after 12 s beside a shopper standing at (7, 6).
fn settle(name: &str, command: Command) -> Vec2 {
    let mut world = room(vec2(12.0, 12.0), Vec::new());
    let shopper = vec2(7.0, 6.0);
    world.place(Pose { x: 5.6, y: 6.0, heading: 0.0 }, shopper);
    let mut run = Run::new(world, name);
    for _ in 0..600 {
        run.step(shopper, command);
    }
    let c = run.world.truth().cart;
    vec2(c.x, c.y)
}

#[test]
fn commands_move_the_cart_where_asked() {
    let shopper = vec2(7.0, 6.0);
    for name in DRIVERS {
        let gap = |c: Command| (settle(name, c) - shopper).length();
        let follow = gap(Command::Follow);
        assert!(
            gap(Command::Closer) < follow - 0.3,
            "{name}: closer {:.2} vs follow {follow:.2}",
            gap(Command::Closer)
        );
        assert!(
            gap(Command::Back) > follow + 0.4,
            "{name}: back {:.2} vs follow {follow:.2}",
            gap(Command::Back)
        );
        // The cart started behind the shopper, facing the same way (+x); left is +y.
        let left = settle(name, Command::Left);
        let right = settle(name, Command::Right);
        assert!(left.y > shopper.y + 0.4, "{name}: left ended at {left:?}");
        assert!(right.y < shopper.y - 0.4, "{name}: right ended at {right:?}");
    }
}
