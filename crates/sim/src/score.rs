//! How well a driver followed: the numbers published for every driver.

use crate::walk::Walk;
use crate::world::{Truth, World, STEP};
use sense::drivers::Driver;
use sense::robot::Robot;
use sense::track::{Status, Track};
use serde::{Deserialize, Serialize};

/// Close enough to drop things into the cart.
pub const NEAR: f64 = 3.0;
/// Out of touch for longer than this means the shopper was lost.
pub const LOST_AFTER: f64 = 5.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Score {
    /// Share of the time within 3 m of the shopper.
    pub near: f64,
    /// Out of touch with the shopper for over 5 seconds at some point.
    pub lost: bool,
    pub wrong_person_seconds: f64,
    /// Times the moving cart touched someone or something.
    pub contacts: u32,
    pub bumped_while_stopped: u32,
    pub safety_stops: u32,
}

#[derive(Default)]
pub struct Scorer {
    steps: u32,
    near: u32,
    out_of_touch: u32,
    longest: u32,
    wrong: u32,
    last: (bool, bool, bool),
    score: Score,
}

impl Scorer {
    pub fn new() -> Self {
        Self::default()
    }

    /// One simulator step: what happened, what the cart believed, and whether
    /// its safety stop was holding it back.
    pub fn add(&mut self, t: &Truth, track: &Track, stopped: bool) {
        let shopper = t.shopper.position;
        self.steps += 1;
        self.near += ((shopper - t.cart.position()).length() <= NEAR) as u32;
        let off = (track.position - shopper).length();
        let following = track.status == Status::Following;
        self.out_of_touch = if following && off <= 1.0 { 0 } else { self.out_of_touch + 1 };
        self.longest = self.longest.max(self.out_of_touch);
        let closer = t.people.iter().any(|p| (p.position - track.position).length() < off);
        self.wrong += (following && off > 0.7 && closer) as u32;
        let s = &mut self.score;
        let (contact, bumped, stop) = self.last;
        s.contacts += (t.contact && !contact) as u32;
        s.bumped_while_stopped += (t.bumped && !bumped) as u32;
        s.safety_stops += (stopped && !stop) as u32;
        self.last = (t.contact, t.bumped, stopped);
    }

    /// The score so far, without ending the run.
    pub fn snapshot(&self) -> Score {
        Score {
            near: self.near as f64 / self.steps.max(1) as f64,
            lost: self.longest as f64 * STEP > LOST_AFTER + 1e-9,
            wrong_person_seconds: self.wrong as f64 * STEP,
            ..self.score.clone()
        }
    }

    pub fn finish(self) -> Score {
        Score {
            near: self.near as f64 / self.steps.max(1) as f64,
            lost: self.longest as f64 * STEP > LOST_AFTER + 1e-9,
            wrong_person_seconds: self.wrong as f64 * STEP,
            ..self.score
        }
    }
}

/// Plays a walk with a built-in driver and returns the world's fingerprint
/// after every second, to compare native code with WebAssembly.
pub fn trace(walk: &Walk, driver: Option<Box<dyn Driver>>) -> Vec<u64> {
    let mut world = World::new(walk.spec);
    let t = world.truth();
    let mut robot = Robot::new(&world.plan(), t.cart, t.shopper.looks.colors(), driver);
    let mut drive = sense::Drive::default();
    let mut out = Vec::new();
    for (i, to) in walk.path.iter().enumerate() {
        if i % 5 == 0 {
            drive = robot.decide(&world.observe(walk.command)).drive;
        }
        world.step_toward(*to, drive);
        if (i + 1) % 50 == 0 {
            out.push(world.hash());
        }
    }
    out
}

/// Plays a walk with a built-in driver and scores it.
pub fn run(walk: &Walk, driver: Option<Box<dyn Driver>>) -> Score {
    let mut world = World::new(walk.spec);
    let t = world.truth();
    let mut robot = Robot::new(&world.plan(), t.cart, t.shopper.looks.colors(), driver);
    let mut scorer = Scorer::new();
    let mut last = None;
    for (i, to) in walk.path.iter().enumerate() {
        if i % 5 == 0 {
            last = Some(robot.decide(&world.observe(walk.command)));
        }
        let report = last.as_ref().expect("decided at the first step");
        world.step_toward(*to, report.drive);
        scorer.add(&world.truth(), &report.track, report.stopped);
    }
    scorer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{vec2, Rng};
    use crate::people::{Looks, Person};
    use crate::world::Truth;
    use sense::track::{Status, Track};
    use sense::Pose;

    fn person(x: f64) -> Person {
        Person::new(vec2(x, 5.0), 0.0, Looks::random(&mut Rng::new(1, 1)), 1.0)
    }

    fn truth(gap: f64, contact: bool, bumped: bool) -> Truth {
        let cart = Pose { x: 5.0 - gap, y: 5.0, heading: 0.0 };
        let people = vec![person(8.0)];
        Truth { tick: 0, shopper: person(5.0), people, cart, cart_speed: 0.5, contact, bumped }
    }

    fn track(status: Status, x: f64) -> Track {
        let position = vec2(x, 5.0);
        let velocity = vec2(0.0, 0.0);
        Track { status, confidence: 1.0, position, velocity, unseen_seconds: 0.0, others: vec![] }
    }

    #[test]
    fn scores_match_a_hand_worked_run() {
        let mut s = Scorer::new();
        for i in 0..500 {
            let gap = if i < 300 { 2.0 } else { 4.0 };
            let t = truth(gap, [10, 11, 12, 20].contains(&i), [30, 31].contains(&i));
            let k = match i {
                100..340 => track(Status::Searching, 5.0),
                400..450 => track(Status::Following, 8.0),
                _ => track(Status::Following, 5.0),
            };
            let stopped = (50..60).contains(&i) || i == 70 || (80..85).contains(&i);
            s.add(&t, &k, stopped);
        }
        let score = s.finish();
        assert!((score.near - 0.6).abs() < 1e-9, "{}", score.near);
        assert!(!score.lost);
        assert!((score.wrong_person_seconds - 1.0).abs() < 1e-9);
        assert_eq!(score.contacts, 2);
        assert_eq!(score.bumped_while_stopped, 1);
        assert_eq!(score.safety_stops, 3);
    }

    #[test]
    fn lost_means_over_five_seconds() {
        for (steps, lost) in [(245, false), (255, true)] {
            let mut s = Scorer::new();
            for i in 0..600 {
                let status =
                    if (100..100 + steps).contains(&i) { Status::Lost } else { Status::Following };
                s.add(&truth(1.5, false, false), &track(status, 5.0), false);
            }
            assert_eq!(s.finish().lost, lost, "{steps} steps");
        }
    }
}
