//! Finds ways through the store on a grid of small squares.

use crate::math::{vec2, Vec2};
use crate::types::FloorPlan;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub struct Grid {
    cell: f64,
    width: usize,
    height: usize,
    pub blocked: Vec<bool>,
}

pub struct Found {
    /// Square centers from start to goal.
    pub path: Vec<Vec2>,
    /// Ten for each straight step and fourteen for each diagonal one.
    pub cost: u32,
    pub cells_checked: u32,
}

impl Grid {
    /// Squares closer than `clearance` to a shelf or wall are blocked.
    pub fn new(plan: &FloorPlan, clearance: f64, cell: f64) -> Grid {
        let width = (plan.size.x / cell).round() as usize;
        let height = (plan.size.y / cell).round() as usize;
        let mut g = Grid { cell, width, height, blocked: vec![false; width * height] };
        for i in 0..g.blocked.len() {
            let p = g.center(i);
            let edge = p.x.min(p.y).min(plan.size.x - p.x).min(plan.size.y - p.y);
            g.blocked[i] =
                edge < clearance || plan.shelves.iter().any(|r| r.distance(p) < clearance);
        }
        g
    }

    pub fn center(&self, i: usize) -> Vec2 {
        vec2((i % self.width) as f64 + 0.5, (i / self.width) as f64 + 0.5) * self.cell
    }

    pub fn index(&self, p: Vec2) -> usize {
        let clamp = |v: f64, n: usize| ((v / self.cell).max(0.0) as usize).min(n - 1);
        clamp(p.y, self.height) * self.width + clamp(p.x, self.width)
    }

    /// The open square nearest to a point.
    pub fn open_near(&self, p: Vec2) -> Option<usize> {
        let i = self.index(p);
        if !self.blocked[i] {
            return Some(i);
        }
        let far = |i: &usize| ((self.center(*i) - p).length() * 1e6) as u64;
        (0..self.blocked.len()).filter(|i| !self.blocked[*i]).min_by_key(far)
    }

    /// Blocks the squares around some points, and returns the ones it changed.
    pub fn mark(&mut self, points: &[Vec2], radius: f64) -> Vec<usize> {
        let mut changed = Vec::new();
        let reach = (radius / self.cell).ceil() as i32;
        for p in points {
            let i = self.index(*p);
            let (x, y) = ((i % self.width) as i32, (i / self.width) as i32);
            for yy in (y - reach).max(0)..=(y + reach).min(self.height as i32 - 1) {
                for xx in (x - reach).max(0)..=(x + reach).min(self.width as i32 - 1) {
                    let n = yy as usize * self.width + xx as usize;
                    if !self.blocked[n] && (self.center(n) - *p).length() < radius {
                        self.blocked[n] = true;
                        changed.push(n);
                    }
                }
            }
        }
        changed
    }

    pub fn unmark(&mut self, changed: &[usize]) {
        for i in changed {
            self.blocked[*i] = false;
        }
    }

    /// Whether a straight walk between two points crosses no blocked square.
    pub fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let steps = ((b - a).length() / (self.cell * 0.5)).ceil().max(1.0) as usize;
        (0..=steps).all(|s| !self.blocked[self.index(a + (b - a) * (s as f64 / steps as f64))])
    }

    /// Dijkstra's search, or A* when `guided` toward the goal.
    pub fn search(&self, from: Vec2, to: Vec2, guided: bool) -> Option<Found> {
        let (start, goal) = (self.open_near(from)?, self.open_near(to)?);
        let (w, h) = (self.width as i32, self.height as i32);
        let place = |i: usize| (i as i32 % w, i as i32 / w);
        let (gx, gy) = place(goal);
        let left = |i: usize| {
            if !guided {
                return 0;
            }
            let (x, y) = place(i);
            let (dx, dy) = (x.abs_diff(gx), y.abs_diff(gy));
            10 * dx.max(dy) + 4 * dx.min(dy)
        };
        let mut cost = vec![u32::MAX; self.blocked.len()];
        let mut back = vec![usize::MAX; self.blocked.len()];
        let mut done = vec![false; self.blocked.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0;
        // Among equals, the one with less left to go comes first.
        open.push(Reverse((left(start), left(start), start)));
        let mut cells_checked = 0;
        while let Some(Reverse((_, _, i))) = open.pop() {
            if std::mem::replace(&mut done[i], true) {
                continue;
            }
            cells_checked += 1;
            if i == goal {
                let mut path = vec![self.center(i)];
                let mut at = i;
                while back[at] != usize::MAX {
                    at = back[at];
                    path.push(self.center(at));
                }
                path.reverse();
                return Some(Found { path, cost: cost[goal], cells_checked });
            }
            let (x, y) = place(i);
            let open_at = |x: i32, y: i32| {
                x >= 0 && y >= 0 && x < w && y < h && !self.blocked[(y * w + x) as usize]
            };
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)] {
                // A diagonal step must not cut a corner.
                if !open_at(x + dx, y + dy) || !open_at(x + dx, y) || !open_at(x, y + dy) {
                    continue;
                }
                let n = ((y + dy) * w + x + dx) as usize;
                let c = cost[i] + if dx != 0 && dy != 0 { 14 } else { 10 };
                if c < cost[n] {
                    cost[n] = c;
                    back[n] = i;
                    open.push(Reverse((c + left(n), left(n), n)));
                }
            }
        }
        None
    }

    /// Keeps only the corners a straight walk needs.
    pub fn shorten(&self, path: &[Vec2]) -> Vec<Vec2> {
        let Some(&first) = path.first() else { return Vec::new() };
        let mut kept = vec![first];
        let mut at = 0;
        while at + 1 < path.len() {
            let mut next = at + 1;
            while next + 1 < path.len() && self.clear(path[at], path[next + 1]) {
                next += 1;
            }
            kept.push(path[next]);
            at = next;
        }
        kept
    }
}
