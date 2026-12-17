use sense::localize::Localizer;
use sense::math::{vec2, wrap, Vec2};
use sense::track::{Status, Tracker};
use sense::{Command, Detection, Drive, Observation, Pose, RAYS};
use sim::store::Crowd;
use sim::walk::scripted_walk;
use sim::world::{Truth, World};

const SHOPPER: [f32; 12] = [0.1, 0.1, 0.1, 0.8, 0.2, 0.2, 0.2, 0.2, 0.3, 0.9, 0.9, 0.9];
const STRANGER: [f32; 12] = [0.5, 0.4, 0.2, 0.2, 0.4, 0.8, 0.6, 0.5, 0.4, 0.1, 0.1, 0.1];

/// A cart standing at the origin, looking along x, that sees these people.
fn seen(people: &[(Vec2, [f32; 12])]) -> Observation {
    let pose = Pose::default();
    let detections = people
        .iter()
        .map(|(p, colors)| {
            let d = *p - pose.mount();
            Detection { bearing: d.angle(), range: d.length(), colors: *colors }
        })
        .collect();
    Observation {
        tick: 0,
        scan: [8.0; RAYS],
        image: Vec::new(),
        detections,
        odometry: pose,
        command: Command::Follow,
    }
}

fn near(a: Vec2, b: Vec2, by: f64) -> bool {
    (a - b).length() < by
}

#[test]
fn tracks_through_a_short_gap() {
    let mut t = Tracker::new(SHOPPER);
    let at = |s: f64| vec2(2.0 + 0.8 * s, 0.0);
    for i in 0..20 {
        let track = t.update(&seen(&[(at(i as f64 * 0.1), SHOPPER)]), Pose::default());
        assert!(track.status == Status::Following, "{i}");
    }
    for i in 20..40 {
        let track = t.update(&seen(&[]), Pose::default());
        assert_eq!(track.status == Status::Searching, i >= 25, "{i}");
        assert!(track.confidence < 1.0);
    }
    let track = t.update(&seen(&[(at(4.0), SHOPPER)]), Pose::default());
    assert!(track.status == Status::Following);
    let track = (0..5).fold(track, |_, i| {
        t.update(&seen(&[(at(4.1 + i as f64 * 0.1), SHOPPER)]), Pose::default())
    });
    assert!(near(track.position, at(4.5), 0.2), "{:?}", track.position);
}

#[test]
fn does_not_switch_to_a_stranger() {
    let mut t = Tracker::new(SHOPPER);
    for i in 0..60 {
        // A stranger crosses just in front and hides the shopper for a moment.
        let s = i as f64 * 0.1;
        let stranger = (vec2(2.4, 3.0 - s), STRANGER);
        let shopper = (vec2(2.8, 0.0), SHOPPER);
        let hidden = (2.7..3.4).contains(&s);
        let o = if hidden { seen(&[stranger]) } else { seen(&[stranger, shopper]) };
        let track = t.update(&o, Pose::default());
        assert!(near(track.position, shopper.0, 0.35), "{s}: {:?}", track.position);
        assert!(track.others.len() == 1, "{s}");
    }
}

#[test]
fn needs_a_color_match_to_lock_again() {
    let mut t = Tracker::new(SHOPPER);
    for _ in 0..20 {
        t.update(&seen(&[(vec2(3.0, 0.0), SHOPPER)]), Pose::default());
    }
    for _ in 0..30 {
        t.update(&seen(&[]), Pose::default());
    }
    for _ in 0..10 {
        let track = t.update(&seen(&[(vec2(3.0, 0.0), STRANGER)]), Pose::default());
        assert!(track.status != Status::Following);
    }
    let track = t.update(&seen(&[(vec2(4.0, 1.0), SHOPPER)]), Pose::default());
    assert!(track.status == Status::Following && near(track.position, vec2(4.0, 1.0), 0.3));
}

#[test]
fn says_lost() {
    let mut t = Tracker::new(SHOPPER);
    t.update(&seen(&[(vec2(3.0, 0.0), SHOPPER)]), Pose::default());
    let lost: Vec<bool> =
        (0..60).map(|_| t.update(&seen(&[]), Pose::default()).status == Status::Lost).collect();
    assert_eq!(lost.iter().position(|l| *l), Some(50), "after five unseen seconds");
}

/// Follows the shopper's own footsteps using the truth. Only tests may do this.
struct Shadow(Vec<Vec2>);
impl Shadow {
    fn drive(&mut self, t: &Truth) -> Drive {
        if self.0.last().is_none_or(|l| !near(*l, t.shopper.position, 0.1)) {
            self.0.push(t.shopper.position);
        }
        while self.0.len() > 1 && near(self.0[0], t.cart.position(), 0.5) {
            self.0.remove(0);
        }
        let to = t.cart.to_cart(self.0[0]);
        let left = (t.shopper.position - t.cart.position()).length() - 1.2;
        let turn = (3.0 * to.angle()).clamp(-1.8, 1.8);
        Drive { speed: (2.0 * left).clamp(0.0, 1.6) * to.angle().cos().max(0.0), turn }
    }
}

#[test]
fn drift_is_corrected() {
    let (mut worst, mut turned, mut odometry) = (0.0f64, 0.0f64, 0.0);
    for seed in 0..30 {
        let walk = scripted_walk(seed, Crowd::Normal, false);
        let mut w = World::new(walk.spec);
        let mut where_am_i = Localizer::new(&w.plan(), w.truth().cart);
        let (mut shadow, mut drive) = (Shadow(Vec::new()), Drive::default());
        let mut error = (0.0, 0.0);
        for (i, p) in walk.path.iter().enumerate() {
            if i % 5 == 0 {
                let o = w.observe(Command::Follow);
                let (pose, truth) = (where_am_i.update(&o), w.truth());
                error.0 = (pose.position() - truth.cart.position()).length();
                error.1 = wrap(pose.heading - truth.cart.heading).abs();
                worst = worst.max(error.0);
                turned = turned.max(error.1);
                if i + 5 >= walk.path.len() {
                    odometry += (o.odometry.position() - truth.cart.position()).length() / 30.0;
                }
                drive = shadow.drive(&truth);
            }
            w.step_toward(*p, drive);
        }
        assert!(error.0 < 0.15, "{seed}: {:.2} m off at the end", error.0);
    }
    assert!(worst < 0.3 && turned < 0.1, "worst {worst:.2} m, {turned:.2} rad");
    assert!(odometry > 0.5, "wheels alone end {odometry:.2} m off");
}

#[test]
fn keeps_the_right_person_in_busy_stores() {
    let (mut wrong, mut following, mut all) = (0, 0, 0);
    for seed in 100..140 {
        let walk = scripted_walk(seed, Crowd::Busy, false);
        let mut w = World::new(walk.spec);
        let mut tracker = Tracker::new(w.truth().shopper.looks.colors());
        // The cart rides a rail 1.4 m back along the shopper's footsteps, so
        // this measures tracking and not driving.
        let mut steps = vec![w.truth().cart.position(), w.truth().shopper.position];
        for (i, p) in walk.path.iter().enumerate() {
            let shopper = w.truth().shopper.position;
            if !near(steps[steps.len() - 1], shopper, 0.05) {
                steps.push(shopper);
            }
            let mut left = 1.4;
            let mut back = steps.len() - 1;
            while back > 0 && left > 0.0 {
                left -= (steps[back] - steps[back - 1]).length();
                back -= 1;
            }
            let heading = (shopper - steps[back]).angle();
            w.place(Pose { x: steps[back].x, y: steps[back].y, heading }, shopper);
            if i % 5 == 0 {
                let o = w.observe(Command::Follow);
                let (track, truth) = (tracker.update(&o, w.truth().cart), w.truth());
                all += 1;
                if track.status == Status::Following {
                    following += 1;
                    let off = (track.position - shopper).length();
                    let closer =
                        truth.people.iter().any(|p| (p.position - track.position).length() < off);
                    wrong += (off > 0.7 && closer) as u32;
                }
            }
            w.step_toward(*p, Drive::default());
        }
    }
    let (wrong, following) = (wrong as f64 / all as f64, following as f64 / all as f64);
    assert!(wrong < 0.01, "follows somebody else {:.1}% of the time", wrong * 100.0);
    assert!(following > 0.95, "follows {:.1}% of the time", following * 100.0);
    println!("wrong {wrong:.4}, following {following:.3}");
}
