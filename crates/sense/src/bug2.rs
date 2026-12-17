//! Bug2: head straight for the goal, and walk around whatever blocks the line.
//! It uses only the scanner, never the store's map.

use crate::drivers::{Route, Sensed};
use crate::math::{vec2, wrap, Vec2};
use crate::safety::points;

/// Half the width the cart needs, and how far ahead it checks.
const HALF: f64 = 0.45;
const AHEAD: f64 = 1.1;

#[derive(Default)]
pub struct Bug2 {
    /// The straight line from where the goal last moved.
    line: Option<(Vec2, Vec2)>,
    /// While walking around something: which side, and how far the goal was.
    around: Option<(f64, f64)>,
}

/// Whether the cart fits through in a direction.
fn open(points: &[Vec2], angle: f64, distance: f64) -> bool {
    let d = Vec2::from_angle(angle);
    points.iter().all(|p| {
        let (along, across) = (p.dot(d), p.dot(vec2(-d.y, d.x)));
        !(0.0..distance + HALF).contains(&along) || across.abs() > HALF
    })
}

impl Route for Bug2 {
    fn route(&mut self, s: &Sensed, goal: Vec2) -> (Vec<Vec2>, u32) {
        let here = s.pose.position();
        let to = s.pose.to_cart(goal);
        let (distance, angle) = (to.length(), to.angle());
        if self.line.is_none_or(|(_, g)| (g - goal).length() > 1.0) {
            self.line = Some((here, goal));
            if let Some((_, hit)) = &mut self.around {
                *hit = hit.max(distance);
            }
        }
        // The shopper is not an obstacle.
        let mut things = points(&s.observation.scan);
        things.retain(|p| (*p - to).length() > 0.5);
        let straight = open(&things, angle, AHEAD.min(distance - 0.8).max(0.1));

        if let Some((_, hit)) = self.around {
            let (a, b) = self.line.unwrap_or((here, goal));
            let along = (b - a).unit();
            let off_line = (here - a).dot(vec2(-along.y, along.x)).abs();
            if straight && (distance < hit - 0.2 && off_line < 0.3 || distance < hit - 1.0) {
                self.around = None;
            }
        }
        if self.around.is_none() {
            if straight {
                return (vec![here, goal], 0);
            }
            // Take the side that needs the smaller turn.
            let turn =
                |side: f64| (1..24).find(|i| open(&things, angle + side * *i as f64 * 0.13, AHEAD));
            let left = turn(1.0).unwrap_or(99) <= turn(-1.0).unwrap_or(99);
            self.around = Some((if left { 1.0 } else { -1.0 }, distance));
        }
        // Hug the obstacle: the first open direction, starting from its side.
        let side = self.around.map_or(1.0, |a| a.0);
        let from = wrap(angle).clamp(-1.9, 1.9);
        let start = if side * from > 0.0 { from } else { from.max(-1.9) };
        let way = (0..30)
            .map(|i| start + side * i as f64 * 0.13)
            .find(|a| a.abs() < 2.0 && open(&things, *a, AHEAD))
            .unwrap_or(side * 1.9);
        let next = s.pose.to_floor(Vec2::from_angle(way) * 1.6);
        let _ = distance;
        (vec![here, next, goal], 0)
    }
    fn lasts(&self) -> u32 {
        1
    }
}
