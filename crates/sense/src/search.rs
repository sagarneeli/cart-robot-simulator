//! Where to look for a shopper who is out of sight.

use crate::grid::Grid;
use crate::math::{vec2, wrap, Vec2};
use crate::types::{FloorPlan, Pose, DECIDE, VIEW_ANGLE};

/// Seconds before a place is worth looking at again.
const STALE: f64 = 12.0;
const SIGHT: f64 = 6.0;
const CELL: f64 = 0.2;

pub struct Search {
    /// Open places all over the store, and when each was last in view.
    places: Vec<(Vec2, f64)>,
    now: f64,
    target: Option<usize>,
    ways: Grid,
}

impl Search {
    pub fn new(plan: &FloorPlan) -> Search {
        let mut places = Vec::new();
        let count = |length: f64| ((length - 1.4) / 1.2) as usize;
        for y in 0..=count(plan.size.y) {
            for x in 0..=count(plan.size.x) {
                let p = vec2(0.7 + 1.2 * x as f64, 0.7 + 1.2 * y as f64);
                if plan.shelves.iter().all(|r| r.distance(p) > 0.55) {
                    places.push((p, -STALE));
                }
            }
        }
        Search { places, now: 0.0, target: None, ways: Grid::new(plan, 0.42, CELL) }
    }

    /// Notes what the camera can see now. Call it at every decision.
    pub fn look(&mut self, plan: &FloorPlan, pose: &Pose) {
        self.now += DECIDE;
        let from = pose.mount();
        for (p, seen) in &mut self.places {
            let d = *p - from;
            let length = d.length();
            // The camera looks over what is right under the cart.
            if (*p - pose.position()).length() < 0.9 {
                *seen = self.now;
            }
            if length < SIGHT && wrap(d.angle() - pose.heading).abs() < VIEW_ANGLE / 2.0 {
                let dir = d.unit();
                let nearby = plan.shelves.iter();
                if !nearby.filter_map(|r| r.hit(from, dir)).any(|h| h < length) {
                    *seen = self.now;
                }
            }
        }
    }

    pub fn found(&mut self) {
        self.target = None;
    }

    /// The best place to check next, given where the shopper was going.
    pub fn next(&mut self, here: Vec2, expected: Vec2) -> Vec2 {
        let stale = |i: usize| self.now - self.places[i].1 > STALE;
        if let Some(i) = self.target.filter(|i| stale(*i)) {
            return self.places[i].0;
        }
        let mut open: Vec<usize> = (0..self.places.len()).filter(|i| stale(*i)).collect();
        let straight = |i: usize| {
            let p = self.places[i].0;
            (p - here).length() + (p - expected).length()
        };
        open.sort_by(|a, b| straight(*a).total_cmp(&straight(*b)));
        // Of the nearest few, the one with the shortest walk around the shelves.
        let walk = |i: usize| {
            let p = self.places[i].0;
            let cost = self.ways.search(here, p, true).map_or(u32::MAX, |f| f.cost);
            cost as f64 * CELL / 10.0 + (p - expected).length()
        };
        let nearest = open.iter().take(8).map(|i| (walk(*i), *i));
        self.target = nearest.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i);
        self.target.map_or(expected, |i| self.places[i].0)
    }
}
