//! What passes between the cart's sensors and its driver.

use crate::math::{vec2, Rect, Vec2};

pub const RAYS: usize = 180;
/// How far around the scanner sees, in radians: 240 degrees.
pub const SCAN_ANGLE: f64 = 4.0 * std::f64::consts::PI / 3.0;
pub const SCAN_RANGE: f64 = 8.0;
pub const PICTURE_WIDTH: usize = 96;
pub const PICTURE_HEIGHT: usize = 64;
/// How far across the camera sees, in radians: 90 degrees.
pub const VIEW_ANGLE: f64 = std::f64::consts::FRAC_PI_2;
/// The scanner and camera sit this far ahead of the cart's center.
pub const MOUNT: f64 = 0.4;
pub const CART_LENGTH: f64 = 0.9;
pub const CART_WIDTH: f64 = 0.7;
pub const TOP_SPEED: f64 = 1.6;
pub const TOP_TURN: f64 = 1.8;
/// Seconds between driver decisions.
pub const DECIDE: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub heading: f64,
}

impl Pose {
    pub fn position(&self) -> Vec2 {
        vec2(self.x, self.y)
    }
    pub fn facing(&self) -> Vec2 {
        Vec2::from_angle(self.heading)
    }
    /// Where the scanner and camera are.
    pub fn mount(&self) -> Vec2 {
        self.position() + self.facing() * MOUNT
    }
    /// A point on the floor, seen from the cart: x ahead, y to the left.
    pub fn to_cart(&self, p: Vec2) -> Vec2 {
        let (d, f) = (p - self.position(), self.facing());
        vec2(d.dot(f), d.dot(vec2(-f.y, f.x)))
    }
    pub fn to_floor(&self, p: Vec2) -> Vec2 {
        let f = self.facing();
        self.position() + f * p.x + vec2(-f.y, f.x) * p.y
    }
}

/// One person the camera's detector reports. It has no name attached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detection {
    pub bearing: f64,
    pub range: f64,
    /// Average hair, top, trouser and shoe colors.
    pub colors: [f32; 12],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Command {
    #[default]
    Follow,
    Wait,
    Closer,
    Back,
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct Observation {
    pub tick: u32,
    /// Meters, from the cart's right to its left. No echo reads as the full range.
    pub scan: [f32; RAYS],
    /// Rows of red, green and blue bytes.
    pub image: Vec<u8>,
    pub detections: Vec<Detection>,
    pub odometry: Pose,
    pub command: Command,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub speed: f64,
    /// Radians a second, to the left.
    pub turn: f64,
}

/// The fixed parts of the store, as a real store robot would have them.
#[derive(Clone, Debug)]
pub struct FloorPlan {
    pub size: Vec2,
    pub shelves: Vec<Rect>,
}

/// The direction of a scanner ray, measured from straight ahead.
pub fn ray_angle(i: usize) -> f64 {
    ((i as f64 + 0.5) / RAYS as f64 - 0.5) * SCAN_ANGLE
}

/// The cart's outline, seen from its center.
pub fn cart_body() -> Rect {
    Rect::new(-CART_LENGTH / 2.0, -CART_WIDTH / 2.0, CART_LENGTH, CART_WIDTH)
}
