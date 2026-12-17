//! The cart's whole mind: where am I, where is my shopper, what now?

use crate::drivers::{Decision, Driver, Sensed};
use crate::localize::Localizer;
use crate::math::{wrap, Vec2};
use crate::safety::{obstacles, points, safety_stop};
use crate::search::Search;
use crate::track::{Track, Tracker};
use crate::types::{Drive, FloorPlan, Observation, Pose, DECIDE, SCAN_ANGLE, TOP_SPEED};

pub struct Robot {
    plan: FloorPlan,
    localizer: Localizer,
    tracker: Tracker,
    /// Empty when a neural network outside this crate decides.
    driver: Option<Box<dyn Driver>>,
    wheels: Pose,
    search: Search,
    near: Vec<Vec2>,
    people: Vec<Seen>,
    /// Where the shopper was last thought to be.
    shopper: Vec2,
    current: Drive,
    /// The latest perception: pose, track and goal.
    last: (Pose, Track, Vec2),
}

/// Seconds out of sight before the cart starts looking elsewhere.
const GIVE_UP: f64 = 2.5;
/// Decisions for which somebody behind the cart is remembered: if they were
/// walking they will have moved on, but if they stood there they still may.
const WALKED: u32 = 10;
const STOOD: u32 = 1_200;

/// A person-sized thing, on the floor.
#[derive(Clone, Copy)]
struct Seen {
    at: Vec2,
    /// Where it has been standing, and for how many decisions.
    stood: (Vec2, u32),
    hidden: u32,
    /// Whether it was where the shopper was thought to be.
    shopper: bool,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub pose: Pose,
    pub track: Track,
    /// Where the cart is heading: the shopper, or a place to look for them.
    pub goal: Vec2,
    pub drive: Drive,
    pub decision: Decision,
    pub stopped: bool,
}

impl Robot {
    /// Swaps the driver mid-walk; what the cart knows (pose, track) stays.
    pub fn set_driver(&mut self, driver: Option<Box<dyn Driver>>) {
        self.driver = driver;
    }

    pub fn new(
        plan: &FloorPlan,
        start: Pose,
        shopper_colors: [f32; 12],
        driver: Option<Box<dyn Driver>>,
    ) -> Robot {
        Robot {
            plan: plan.clone(),
            localizer: Localizer::new(plan, start),
            tracker: Tracker::new(shopper_colors),
            driver,
            wheels: start,
            search: Search::new(plan),
            near: Vec::new(),
            people: Vec::new(),
            shopper: start.position(),
            current: Drive::default(),
            last: (start, Tracker::new(shopper_colors).idle(start.position()), start.position()),
        }
    }

    /// Works out where the cart is, where the shopper is and where to go.
    pub fn perceive(&mut self, o: &Observation) -> (Pose, Track, Vec2) {
        let pose = self.localizer.update(o);
        self.near = obstacles(&o.scan, &self.plan, &pose);
        let moved = self.wheels.to_cart(o.odometry.position()).x / DECIDE;
        let turn = wrap(o.odometry.heading - self.wheels.heading) / DECIDE;
        self.current = Drive { speed: moved.clamp(-TOP_SPEED, TOP_SPEED), turn };
        self.wheels = o.odometry;
        let shapes = self.shapes(o, &pose);
        self.remember(&shapes, &pose);
        let track = self.tracker.update_with(o, pose, &shapes);
        self.shopper = track.position;
        // The shopper is wherever the tracker thinks, not also behind the cart.
        let far = |s: &Seen| s.shopper && (s.at - track.position).length() > 0.7;
        self.people.retain(|s| s.hidden == 0 || !far(s));
        self.search.look(&self.plan, &pose);
        let goal = if track.unseen_seconds < GIVE_UP {
            self.search.found();
            track.position
        } else {
            self.search.next(pose.position(), track.position)
        };
        self.last = (pose, track.clone(), goal);
        (pose, track, goal)
    }

    /// Keeps people in mind after they step behind the cart, where the scanner
    /// is blind and a turning corner could catch them.
    fn remember(&mut self, shapes: &[Vec2], pose: &Pose) {
        let from = pose.mount();
        let close = shapes.iter().filter(|p| (**p - from).length() < 2.5);
        let visible: Vec<Seen> = close
            .map(|p| {
                let before = self.people.iter().find(|s| (s.stood.0 - *p).length() < 0.35);
                let stood = before.map_or((*p, 0), |s| (s.stood.0, s.stood.1 + 1));
                Seen { at: *p, stood, hidden: 0, shopper: (*p - self.shopper).length() < 0.5 }
            })
            .collect();
        self.people.retain_mut(|s| {
            s.hidden += 1;
            let angle = wrap((s.at - from).angle() - pose.heading).abs();
            let limit = if s.stood.1 > 5 { STOOD } else { WALKED };
            angle > SCAN_ANGLE / 2.0 - 0.1 && s.hidden < limit && (s.at - from).length() < 4.0
        });
        for s in &self.people {
            let edge = |i: i32| Vec2::from_angle(i as f64 * std::f64::consts::PI / 6.0) * 0.28;
            self.near.extend((0..12).map(|i| pose.to_cart(s.at + edge(i))));
        }
        self.people.extend(visible);
    }

    /// Person-sized things in the scan that are not on the floor plan.
    fn shapes(&self, o: &Observation, pose: &Pose) -> Vec<Vec2> {
        let size = self.plan.size;
        let mut found: Vec<Vec<Vec2>> = Vec::new();
        for p in points(&o.scan).iter().map(|p| pose.to_floor(*p)) {
            let wall = p.x.min(p.y).min(size.x - p.x).min(size.y - p.y);
            if wall < 0.15 || self.plan.shelves.iter().any(|r| r.distance(p) < 0.15) {
                continue;
            }
            match found.last_mut().filter(|g| (g[g.len() - 1] - p).length() < 0.2) {
                Some(group) => group.push(p),
                None => found.push(vec![p]),
            }
        }
        let people = found.iter().filter(|g| g.len() > 2);
        people
            .map(|g| {
                let middle = g.iter().fold(Vec2::default(), |a, p| a + *p) * (1.0 / g.len() as f64);
                // The scanner sees the near side; the person's center is further.
                middle + (middle - pose.mount()).unit() * 0.1
            })
            .collect()
    }

    /// People the cart keeps in mind behind it, on the floor.
    pub fn remembered(&self) -> Vec<Vec2> {
        self.people.iter().filter(|s| s.hidden > 0).map(|s| s.at).collect()
    }

    /// Everything close enough to hit, from the cart's center.
    pub fn near(&self) -> &[Vec2] {
        &self.near
    }

    /// One full decision by a built-in driver.
    pub fn decide(&mut self, o: &Observation) -> Report {
        let (pose, track, goal) = self.perceive(o);
        let mut driver = self.driver.take();
        let decision =
            driver.as_mut().map_or_else(Decision::default, |d| self.advise(o, d.as_mut()));
        self.driver = driver;
        let (drive, stopped) = self.check(decision.drive);
        Report { pose, track, goal, drive, decision, stopped }
    }

    /// What a driver would do with the latest perception. Call it after `perceive`.
    pub fn advise(&self, o: &Observation, driver: &mut dyn Driver) -> Decision {
        let (pose, track, goal) = &self.last;
        let sensed = Sensed {
            observation: o,
            pose: *pose,
            track,
            goal: *goal,
            plan: &self.plan,
            near: &self.near,
            current: self.current,
        };
        driver.decide(&sensed)
    }

    /// The latest perception: pose, track and goal.
    pub fn last(&self) -> &(Pose, Track, Vec2) {
        &self.last
    }

    /// Applies the safety stop to any wanted move. Call it once after `perceive`.
    pub fn check(&self, wanted: Drive) -> (Drive, bool) {
        safety_stop(&self.near, self.current, wanted)
    }
}
