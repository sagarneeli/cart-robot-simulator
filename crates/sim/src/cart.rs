//! The robot: two driven wheels, limited speed and a solid body.

use crate::math::{vec2, wrap, Rect, Vec2};
use sense::{Drive, Pose, CART_LENGTH, CART_WIDTH, TOP_SPEED, TOP_TURN};

pub const ACCELERATION: f64 = 1.2;
pub const BRAKING: f64 = 2.5;
/// How fast the turning speed itself may change.
pub const TURN_CHANGE: f64 = 5.0;
pub const REVERSE: f64 = 0.5;

#[derive(Clone, Copy, Debug)]
pub struct Cart {
    pub pose: Pose,
    pub speed: f64,
    pub turn: f64,
}

impl Cart {
    pub fn new(pose: Pose) -> Cart {
        Cart { pose, speed: 0.0, turn: 0.0 }
    }

    /// Moves the wheels toward what the driver wants, as fast as they can go.
    pub fn speed_up(&mut self, wanted: Drive, dt: f64) {
        let speed = wanted.speed.clamp(-REVERSE, TOP_SPEED);
        let braking = speed.abs() < self.speed.abs() || speed * self.speed < 0.0;
        let most = if braking { BRAKING } else { ACCELERATION } * dt;
        self.speed += (speed - self.speed).clamp(-most, most);
        let turn = wanted.turn.clamp(-TOP_TURN, TOP_TURN);
        self.turn += (turn - self.turn).clamp(-TURN_CHANGE * dt, TURN_CHANGE * dt);
    }

    pub fn next_pose(&self, dt: f64) -> Pose {
        let heading = wrap(self.pose.heading + self.turn * dt);
        let p = self.pose.position() + Vec2::from_angle(heading) * (self.speed * dt);
        Pose { x: p.x, y: p.y, heading }
    }
}

const HALF: Vec2 = vec2(CART_LENGTH / 2.0, CART_WIDTH / 2.0);
pub const BODY: Rect = Rect { min: vec2(-HALF.x, -HALF.y), max: HALF };

fn corners(pose: &Pose) -> [Vec2; 4] {
    [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
        .map(|(a, b)| pose.to_floor(vec2(HALF.x * a, HALF.y * b)))
}

pub fn inside_room(pose: &Pose, size: Vec2) -> bool {
    corners(pose).iter().all(|c| c.x >= 0.0 && c.y >= 0.0 && c.x <= size.x && c.y <= size.y)
}

/// Whether the cart overlaps an upright box: they do unless some direction separates them.
pub fn touches(pose: &Pose, r: &Rect) -> bool {
    let own = corners(pose);
    let other = [r.min, vec2(r.max.x, r.min.y), r.max, vec2(r.min.x, r.max.y)];
    let f = pose.facing();
    let span = |points: &[Vec2; 4], axis: Vec2| {
        let d = points.map(|p| p.dot(axis));
        (d.iter().copied().fold(f64::MAX, f64::min), d.iter().copied().fold(f64::MIN, f64::max))
    };
    [vec2(1.0, 0.0), vec2(0.0, 1.0), f, vec2(-f.y, f.x)].iter().all(|axis| {
        let (a, b) = (span(&own, *axis), span(&other, *axis));
        a.0 < b.1 && b.0 < a.1
    })
}

pub fn touches_person(pose: &Pose, person: Vec2, radius: f64) -> bool {
    BODY.distance(pose.to_cart(person)) < radius
}
