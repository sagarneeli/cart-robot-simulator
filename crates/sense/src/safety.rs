//! The last word on every move, whoever drives.

use crate::cart_body;
use crate::math::{vec2, Rect, Vec2};
use crate::types::{ray_angle, Drive, FloorPlan, Pose, MOUNT, RAYS, SCAN_ANGLE, SCAN_RANGE};

/// Seconds until a new order reaches the wheels, and how hard they brake.
const DELAY: f64 = 0.12;
const BRAKE: f64 = 2.3;
const TURN_BRAKE: f64 = 4.5;
/// Space always kept around the body.
const MARGIN: f64 = 0.05;
const SLICE: f64 = 0.06;

/// Where the scanner's readings are, seen from the cart's center.
pub fn points(scan: &[f32; RAYS]) -> Vec<Vec2> {
    let hits = scan.iter().enumerate().filter(|(_, d)| (**d as f64) < SCAN_RANGE - 0.01);
    hits.map(|(i, d)| vec2(MOUNT, 0.0) + Vec2::from_angle(ray_angle(i)) * *d as f64).collect()
}

/// Everything the cart could hit, from its center: the scan, and the floor plan behind.
pub fn obstacles(scan: &[f32; RAYS], plan: &FloorPlan, pose: &Pose) -> Vec<Vec2> {
    let seen = points(scan).into_iter().filter(|p| p.length() < 2.5);
    seen.chain(behind(plan, pose)).collect()
}

/// Whether the cart has some room around it at a pose, given obstacles seen from here.
pub fn fits(near: &[Vec2], pose: &Pose, room: f64) -> bool {
    let body = cart_body();
    near.iter().all(|p| body.distance(pose.to_cart(*p)) >= room)
}

/// Shelf and wall faces from the floor plan where the scanner cannot see: behind.
fn behind(plan: &FloorPlan, pose: &Pose) -> Vec<Vec2> {
    let mut found = Vec::new();
    let mut add = |p: Vec2| {
        let local = pose.to_cart(p);
        let blind = (local - vec2(MOUNT, 0.0)).angle().abs() > SCAN_ANGLE / 2.0 - 0.05;
        if blind && local.length() < 1.5 {
            found.push(local);
        }
    };
    let here = pose.position();
    let mut edge = |a: Vec2, b: Vec2| {
        let steps = ((b - a).length() / 0.1).ceil() as usize;
        (0..=steps).for_each(|i| add(a + (b - a) * (i as f64 / steps.max(1) as f64)));
    };
    let room = Rect { min: Vec2::default(), max: plan.size };
    for r in plan.shelves.iter().filter(|r| r.distance(here) < 1.5).chain([&room]) {
        let (b, d) = (vec2(r.max.x, r.min.y), vec2(r.min.x, r.max.y));
        edge(r.min, b);
        edge(b, r.max);
        edge(r.max, d);
        edge(d, r.min);
    }
    found
}

/// Returns the wanted move, or the closest one that can still stop in time,
/// and whether the cart had to be stopped.
pub fn safety_stop(near: &[Vec2], current: Drive, wanted: Drive) -> (Drive, bool) {
    let half = [1.0, 0.75, 0.5, 0.3, 0.15];
    let slower = half.map(|k| Drive { speed: wanted.speed * k, turn: wanted.turn });
    let gentler = half.map(|k| Drive { speed: wanted.speed * k * 0.6, turn: wanted.turn * 0.4 });
    let on_the_spot = [1.0, 0.5, 0.2].map(|k| Drive { speed: 0.0, turn: wanted.turn * k });
    for d in slower.iter().chain(&gentler).chain(&on_the_spot) {
        if can_stop(near, current, *d) {
            return (*d, wanted.speed.abs() > 0.1 && d.speed == 0.0);
        }
    }
    (Drive::default(), wanted.speed.abs() > 0.1 || wanted.turn.abs() > 0.1)
}

/// Follows an order for a moment, then brakes hard, and checks for contact.
pub fn can_stop(points: &[Vec2], current: Drive, order: Drive) -> bool {
    let body = cart_body();
    let free = |pose: &Pose| {
        points.iter().all(|p| {
            let before = body.distance(*p);
            let now = body.distance(pose.to_cart(*p));
            // Something already close may stay close, but not get closer.
            now >= MARGIN || now >= before - 1e-9
        })
    };
    let ease = |from: f64, to: f64, most: f64| from + (to - from).clamp(-most, most);
    let (mut speed, mut turn) = (current.speed, current.turn);
    let mut pose = Pose::default();
    let mut t = 0.0;
    loop {
        if t < DELAY + 0.1 {
            speed = ease(speed, order.speed, BRAKE * SLICE);
            turn = ease(turn, order.turn, TURN_BRAKE * SLICE);
        } else {
            speed = ease(speed, 0.0, BRAKE * SLICE);
            turn = ease(turn, 0.0, TURN_BRAKE * SLICE);
            if speed == 0.0 && turn == 0.0 {
                return true;
            }
        }
        pose.heading += turn * SLICE;
        let p = pose.position() + pose.facing() * (speed * SLICE);
        (pose.x, pose.y) = (p.x, p.y);
        if !free(&pose) {
            return false;
        }
        t += SLICE;
    }
}
