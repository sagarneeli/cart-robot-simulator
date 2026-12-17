use sense::math::{vec2, wrap, Rect, Vec2};
use sense::{Command, Drive, Pose, PICTURE_WIDTH, RAYS, SCAN_RANGE, TOP_SPEED, VIEW_ANGLE};
use sim::cart::{Cart, ACCELERATION, BRAKING, TURN_CHANGE};
use sim::math::Rng;
use sim::people::PERSON;
use sim::scan::distances;
use sim::store::{Crowd, StoreSpec, Style};
use sim::walk::scripted_walk;
use sim::world::{World, STEP};

const STYLES: [Style; 3] = [Style::Market, Style::Corner, Style::Warehouse];

fn spec(seed: u64, crowd: Crowd) -> StoreSpec {
    StoreSpec { seed, style: STYLES[seed as usize % 3], crowd }
}

#[test]
fn cart_respects_its_limits() {
    let mut rng = Rng::new(5, 5);
    let mut cart = Cart::new(Pose { x: 50.0, y: 50.0, heading: 0.0 });
    for _ in 0..20_000 {
        let before = cart;
        let wanted = Drive { speed: rng.range(-9.0, 9.0), turn: rng.range(-9.0, 9.0) };
        cart.speed_up(wanted, STEP);
        cart.pose = cart.next_pose(STEP);
        assert!(cart.speed <= TOP_SPEED && cart.speed >= -0.5);
        assert!(cart.turn.abs() <= sense::TOP_TURN);
        assert!((cart.speed - before.speed).abs() <= ACCELERATION.max(BRAKING) * STEP + 1e-9);
        assert!((cart.turn - before.turn).abs() <= TURN_CHANGE * STEP + 1e-9);
    }
}

#[test]
fn scan_matches_hand_worked_distances() {
    // A 10 by 6 room with the scanner at its center, looking along x.
    let room = vec2(10.0, 6.0);
    let shelf = [Rect::new(8.0, 2.0, 1.0, 2.0)];
    let person = [(vec2(5.0, 5.0), 0.25)];
    let look = |angle: f64| distances(vec2(5.0, 3.0), &[angle], room, &shelf, &person)[0];
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    close(look(0.0), 3.0); // the shelf's face
    close(look(std::f64::consts::PI), 5.0); // the far wall
    close(look(-std::f64::consts::FRAC_PI_2), 3.0); // the side wall
    close(look(std::f64::consts::FRAC_PI_2), 1.75); // the person
    close(look(std::f64::consts::FRAC_PI_4 * 3.0), 3.0 * 2f64.sqrt()); // a slanted wall
    let big = distances(vec2(50.0, 50.0), &[0.0], vec2(100.0, 100.0), &[], &[]);
    close(big[0], SCAN_RANGE);
}

#[test]
fn scanner_is_noisy_and_misses_a_few_rays() {
    let mut world = World::new(spec(1, Crowd::Empty));
    let (mut missing, mut differ) = (0, 0);
    for _ in 0..50 {
        let exact = world.exact_scan();
        let seen = world.observe(Command::Follow).scan;
        for i in 0..RAYS {
            let error = (seen[i] as f64 - exact[i]).abs();
            if seen[i] as f64 == SCAN_RANGE && exact[i] < SCAN_RANGE - 0.1 {
                missing += 1;
            } else {
                assert!(error < 0.1, "{error}");
                differ += (error > 1e-4) as u32;
            }
        }
    }
    let rays = 50.0 * RAYS as f64;
    assert!((0.002..0.03).contains(&(missing as f64 / rays)), "{missing}");
    assert!(differ as f64 / rays > 0.7);
}

/// Puts the shopper somewhere and points the cart at a heading.
fn staged(seed: u64, cart: Pose, shopper: Vec2) -> World {
    let mut w = World::new(spec(seed, Crowd::Empty));
    w.place(cart, shopper);
    w
}

/// Columns whose strongest color is the shopper's top.
fn shopper_columns(w: &World, image: &[u8]) -> Vec<usize> {
    let top = w.truth().shopper.looks.top;
    let unit = |c: [f32; 3]| {
        let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt().max(1e-3);
        c.map(|v| v / l)
    };
    (0..PICTURE_WIDTH)
        .filter(|x| {
            (20..44)
                .filter(|y| {
                    let p = &image[(y * PICTURE_WIDTH + x) * 3..][..3];
                    let (a, b) = (unit([p[0], p[1], p[2]].map(f32::from)), unit(top));
                    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] > 0.999
                })
                .count()
                >= 3
        })
        .collect()
}

#[test]
fn picture_shows_the_shopper() {
    let mut seen = 0;
    for seed in 0..60 {
        // The front of every store is open floor.
        let cart = Pose { x: 2.0, y: 3.8, heading: 0.0 };
        let shopper = vec2(4.5, 3.5 + 0.3 * (seed % 3) as f64);
        let mut w = staged(seed, cart, shopper);
        let columns = {
            let image = w.observe(Command::Follow).image;
            shopper_columns(&w, &image)
        };
        let d = shopper - cart.mount();
        let bearing = wrap(d.angle() - cart.heading);
        let focal = PICTURE_WIDTH as f64 / 2.0 / (VIEW_ANGLE / 2.0).tan();
        let wanted = PICTURE_WIDTH as f64 / 2.0 - focal * bearing.tan();
        assert!(!columns.is_empty(), "{seed}");
        let middle = columns.iter().sum::<usize>() as f64 / columns.len() as f64 + 0.5;
        assert!((middle - wanted).abs() <= 2.0, "{seed}: {middle} is not {wanted}");
        seen += 1;
    }
    assert_eq!(seen, 60);
}

#[test]
fn hidden_people_are_not_detected() {
    for seed in 0..60 {
        let mut w = World::new(spec(seed, Crowd::Empty));
        let shelf = w.store().shelves.iter().copied().max_by(|a, b| {
            let area = |r: &Rect| (r.max.x - r.min.x) * (r.max.y - r.min.y);
            area(a).total_cmp(&area(b))
        });
        let shelf = shelf.unwrap();
        let middle = (shelf.min + shelf.max) * 0.5;
        // On opposite sides of the longest shelf, looking straight through it.
        let (near, far, heading) = if shelf.max.x - shelf.min.x > shelf.max.y - shelf.min.y {
            (vec2(middle.x, shelf.min.y - 0.9), vec2(middle.x, shelf.max.y + 0.6), 1.0)
        } else {
            (vec2(shelf.min.x - 0.9, middle.y), vec2(shelf.max.x + 0.6, middle.y), 0.0)
        };
        let heading = heading * std::f64::consts::FRAC_PI_2;
        w.place(Pose { x: near.x, y: near.y, heading }, far);
        for _ in 0..10 {
            let o = w.observe(Command::Follow);
            assert!(o.detections.is_empty(), "{seed}");
            assert!(shopper_columns(&w, &o.image).is_empty(), "{seed}");
        }
    }
}

#[test]
fn detections_are_close_but_not_exact() {
    let mut w = staged(0, Pose { x: 2.0, y: 3.8, heading: 0.0 }, vec2(5.0, 3.8));
    let found: Vec<_> = (0..500).flat_map(|_| w.observe(Command::Follow).detections).collect();
    assert!((440..500).contains(&found.len()), "{}", found.len());
    let mean = found.iter().map(|d| d.range).sum::<f64>() / found.len() as f64;
    assert!((mean - 2.6).abs() < 0.02, "{mean}");
    assert!(found.iter().any(|d| (d.range - 2.6).abs() > 0.05));
}

#[test]
fn people_avoid_the_cart_and_shelves() {
    let (mut touches, mut seconds, mut moved, mut scenes) = (0, 0.0, 0.0, 0);
    for seed in 0..200 {
        let mut w = World::new(spec(seed, Crowd::Busy));
        let entrance = w.store().entrance;
        // The cart waits in the middle of an aisle.
        let spot = w.store().slots[seed as usize % 150].stand;
        w.place(Pose { x: spot.x, y: spot.y, heading: 1.5 }, entrance);
        if w.truth().people.iter().any(|p| (p.position - spot).length() < 1.2) {
            continue; // nobody should start underneath the cart
        }
        scenes += 1;
        let start: Vec<Vec2> = w.truth().people.iter().map(|p| p.position).collect();
        for _ in 0..1_000 {
            w.step(Vec2::default(), Drive::default());
            let t = w.truth();
            touches += t.bumped as u32;
            for p in &t.people {
                for s in w.store().shelves.iter().chain(&w.store().checkouts) {
                    assert!(s.distance(p.position) >= PERSON - 1e-6, "{seed}: {:?}", p.position);
                }
            }
        }
        seconds += 20.0;
        let t = w.truth();
        moved += t.people.iter().zip(&start).map(|(p, s)| (p.position - *s).length()).sum::<f64>();
    }
    assert!(scenes > 100, "{scenes}");
    // In step counts: people brush a waiting cart less than 1% of the time.
    assert!((touches as f64) < seconds * 50.0 * 0.01, "{touches}");
    assert!(moved / (scenes as f64 * 18.0) > 1.5, "the crowd walks about: {moved}");
}

#[test]
fn ordinary_walks_look_like_shopping() {
    let mut fastest = 0.0f64;
    for seed in 0..60 {
        let hard = seed % 2 == 1;
        let w = scripted_walk(seed, Crowd::Normal, hard);
        assert_eq!(w.path.len(), 4_500);
        let speeds: Vec<f64> = w.path.windows(2).map(|p| (p[1] - p[0]).length() / STEP).collect();
        let top = speeds.iter().copied().fold(0.0, f64::max);
        assert!(top <= if hard { 1.5 } else { 1.3 } + 1e-6, "{seed}: {top}");
        assert!(top >= 0.6, "{seed}: {top}");
        if hard {
            fastest = fastest.max(top);
        }
        let standing = speeds.iter().filter(|s| **s < 0.05).count() as f64 * STEP;
        assert!((2.0..70.0).contains(&standing), "{seed}: stands for {standing} s");
        let length: f64 = speeds.iter().sum::<f64>() * STEP;
        assert!(length > 15.0, "{seed}: walks {length} m");
    }
    assert!(fastest > 1.4, "{fastest}");
}

#[test]
fn same_inputs_same_run() {
    let run = || {
        let walk = scripted_walk(11, Crowd::Busy, true);
        let mut w = World::new(walk.spec);
        for (i, p) in walk.path.iter().enumerate() {
            if i % 5 == 0 {
                w.observe(Command::Follow);
            }
            w.step_toward(*p, Drive { speed: 0.8, turn: 0.4 });
        }
        w.hash()
    };
    assert_eq!(run(), run());
    let mut other = World::new(spec(12, Crowd::Busy));
    let before = other.hash();
    other.step(vec2(1.0, 0.0), Drive::default());
    assert_ne!(before, other.hash());
}
