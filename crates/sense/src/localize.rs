//! Keeps the cart's position honest by lining its scans up with the shelves.

use crate::math::{vec2, wrap, Vec2};
use crate::types::{ray_angle, FloorPlan, Observation, Pose, MOUNT, RAYS, SCAN_RANGE};

/// Readings further than this from any shelf are people, not shelves.
const STRAY: f64 = 0.35;
/// How far off one step of the wheels can be, and one scanner reading.
const WHEEL: f64 = 0.02;
const TURN: f64 = 0.015;
const READING: f64 = 0.15;

pub struct Localizer {
    plan: FloorPlan,
    pose: Pose,
    wheels: Pose,
}

impl Localizer {
    pub fn new(plan: &FloorPlan, start: Pose) -> Localizer {
        Localizer { plan: plan.clone(), pose: start, wheels: start }
    }

    pub fn update(&mut self, o: &Observation) -> Pose {
        // First trust the wheels for the last step.
        let moved = self.wheels.to_cart(o.odometry.position());
        let turned = wrap(o.odometry.heading - self.wheels.heading);
        self.wheels = o.odometry;
        let p = self.pose.to_floor(moved);
        let start = Pose { x: p.x, y: p.y, heading: wrap(self.pose.heading + turned) };

        // Then shift and turn to put the readings on the shelves' faces.
        let mut pose = start;
        for _ in 0..4 {
            let held = [1.0 / (WHEEL * WHEEL), 1.0 / (WHEEL * WHEEL), 1.0 / (TURN * TURN)];
            let off = [pose.x - start.x, pose.y - start.y, wrap(pose.heading - start.heading)];
            let mut a = [[0.0; 3]; 3];
            let mut b = [0.0; 3];
            for k in 0..3 {
                a[k][k] = held[k];
                b[k] = -held[k] * off[k];
            }
            for i in (0..RAYS).step_by(2) {
                let d = o.scan[i] as f64;
                if d >= SCAN_RANGE - 0.01 {
                    continue;
                }
                let local = vec2(MOUNT, 0.0) + Vec2::from_angle(ray_angle(i)) * d;
                let at = pose.to_floor(local);
                let (miss, slope) = self.off_shelf(at);
                if miss.abs() > STRAY {
                    continue;
                }
                let arm = at - pose.position();
                let j = [slope.x, slope.y, slope.dot(vec2(-arm.y, arm.x))];
                let weight = 1.0 / (READING * READING);
                for r in 0..3 {
                    for c in 0..3 {
                        a[r][c] += weight * j[r] * j[c];
                    }
                    b[r] -= weight * j[r] * miss;
                }
            }
            let Some(d) = solve(a, b) else { break };
            pose.x += d[0];
            pose.y += d[1];
            pose.heading = wrap(pose.heading + d[2]);
        }
        self.pose = pose;
        pose
    }

    /// How far a point is from the nearest face, negative inside a shelf, and
    /// the direction in which that distance grows.
    fn off_shelf(&self, p: Vec2) -> (f64, Vec2) {
        let size = self.plan.size;
        let mut best = (p.x, vec2(1.0, 0.0));
        let mut closer = |d: f64, slope: Vec2| {
            if d < best.0 {
                best = (d, slope);
            }
        };
        closer(p.y, vec2(0.0, 1.0));
        closer(size.x - p.x, vec2(-1.0, 0.0));
        closer(size.y - p.y, vec2(0.0, -1.0));
        for r in &self.plan.shelves {
            let away = p - r.nearest(p);
            let d = away.length();
            if d > 1e-9 {
                closer(d, away * (1.0 / d));
                continue;
            }
            let inside = [
                (r.min.x - p.x, vec2(-1.0, 0.0)),
                (p.x - r.max.x, vec2(1.0, 0.0)),
                (r.min.y - p.y, vec2(0.0, -1.0)),
                (p.y - r.max.y, vec2(0.0, 1.0)),
            ];
            let face = inside.into_iter().reduce(|a, b| if b.0 > a.0 { b } else { a });
            if let Some((d, slope)) = face {
                closer(d, slope);
            }
        }
        best
    }
}

/// Solves three equations by elimination.
fn solve(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for i in 0..3 {
        let p = (i..3).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs()))?;
        a.swap(i, p);
        b.swap(i, p);
        if a[i][i].abs() < 1e-12 {
            return None;
        }
        for r in i + 1..3 {
            let k = a[r][i] / a[i][i];
            for c in i..3 {
                a[r][c] -= k * a[i][c];
            }
            b[r] -= k * b[i];
        }
    }
    let mut x = [0.0; 3];
    for i in (0..3).rev() {
        let known: f64 = (i + 1..3).map(|c| a[i][c] * x[c]).sum();
        x[i] = (b[i] - known) / a[i][i];
    }
    Some(x)
}
