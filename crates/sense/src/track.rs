//! Follows one shopper among other people, by position and clothing colors.

use crate::math::{vec2, Vec2};
use crate::types::{Observation, Pose, DECIDE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Following,
    Searching,
    Lost,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub status: Status,
    /// From 0 to 1.
    pub confidence: f64,
    pub position: Vec2,
    pub velocity: Vec2,
    pub unseen_seconds: f64,
    pub others: Vec<Vec2>,
}

/// Typical color difference between two sightings of one person.
const SAME: f64 = 0.045;
/// Above this it is somebody else.
const DIFFERENT: f64 = 0.085;
/// A walker changes speed by about this much, in m/s each second.
const SWERVE: f64 = 2.0;

/// A Kalman filter for a point that keeps its velocity. Both axes share one
/// uncertainty, because the sensors treat them alike.
#[derive(Clone, Debug)]
struct Filter {
    position: Vec2,
    velocity: Vec2,
    /// Uncertainty of position, of both together, and of velocity.
    p: [f64; 3],
    colors: [f32; 12],
    /// Decisions since the last sighting, by any sensor and by the camera.
    unseen: u32,
    camera: u32,
}

impl Filter {
    fn new(position: Vec2, colors: [f32; 12]) -> Filter {
        Filter {
            position,
            velocity: Vec2::default(),
            p: [0.05, 0.0, 1.0],
            colors,
            unseen: 0,
            camera: 0,
        }
    }

    fn predict(&mut self) {
        let (t, q) = (DECIDE, SWERVE * SWERVE);
        self.position = self.position + self.velocity * t;
        let [a, b, c] = self.p;
        self.p = [
            a + 2.0 * t * b + t * t * c + q * (t * t) * (t * t) / 4.0,
            b + t * c + q * t * t * t / 2.0,
            c + q * t * t,
        ];
        if self.unseen > 8 {
            // Nobody walks on blindly for long, so let the guess come to rest.
            self.velocity = self.velocity * 0.95;
        }
        self.unseen += 1;
        self.camera += 1;
    }

    fn correct(&mut self, seen: Vec2, spread: f64) {
        let [a, b, c] = self.p;
        let total = a + spread * spread;
        let (k, l) = (a / total, b / total);
        let off = seen - self.position;
        self.position = self.position + off * k;
        self.velocity = (self.velocity + off * l).at_most(2.0);
        self.p = [a * (1.0 - k), b * (1.0 - k), c - l * b];
        self.unseen = 0;
    }
}

/// The average difference between two sets of colors.
pub fn color_gap(a: &[f32; 12], b: &[f32; 12]) -> f64 {
    let sum: f32 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
    (sum as f64 / 12.0).sqrt()
}

pub struct Tracker {
    shopper: Option<Filter>,
    colors: [f32; 12],
    others: Vec<Filter>,
}

impl Tracker {
    /// `shopper_colors` are taken once, when the shopper starts the cart.
    pub fn new(shopper_colors: [f32; 12]) -> Tracker {
        Tracker { shopper: None, colors: shopper_colors, others: Vec::new() }
    }

    /// The track before anything is seen: the shopper is where they started.
    pub fn idle(&self, at: Vec2) -> Track {
        let velocity = Vec2::default();
        Track {
            status: Status::Following,
            confidence: 0.0,
            position: at,
            velocity,
            unseen_seconds: 0.0,
            others: vec![],
        }
    }

    pub fn update(&mut self, o: &Observation, pose: Pose) -> Track {
        self.update_with(o, pose, &[])
    }

    /// `shapes` are person-sized things the scanner sees. They keep hold of a
    /// shopper who walks past the cart, for a few seconds without the camera.
    pub fn update_with(&mut self, o: &Observation, pose: Pose, shapes: &[Vec2]) -> Track {
        let from = pose.mount();
        let seen: Vec<(Vec2, f64, &[f32; 12])> = o
            .detections
            .iter()
            .map(|d| {
                let at = from + Vec2::from_angle(pose.heading + d.bearing) * d.range;
                (at, 0.04 + 0.03 * d.range, &d.colors)
            })
            .collect();
        let mut used = vec![false; seen.len()];
        for f in self.shopper.iter_mut().chain(&mut self.others) {
            f.predict();
        }

        // Every possible pairing of a known person with a sighting, best first.
        // Person 0 is the shopper.
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for (s, (at, spread, colors)) in seen.iter().enumerate() {
            let shopper_gap = color_gap(colors, &self.colors);
            if shopper_gap < DIFFERENT {
                let fit = sq(shopper_gap / SAME);
                match &self.shopper {
                    None => pairs.push((fit, 0, s)),
                    Some(f) => {
                        let off = (*at - f.position).length();
                        // The longer out of sight, the further they may have gone.
                        let reach = 0.6 + 1.6 * f.unseen as f64 * DECIDE;
                        if off < reach {
                            let spread = (f.p[0] + spread * spread).sqrt().max(reach / 4.0);
                            pairs.push((sq(off / spread) + fit, 0, s));
                        }
                    }
                }
            }
            for (i, f) in self.others.iter().enumerate() {
                let off = (*at - f.position).length();
                let gap = color_gap(colors, &f.colors);
                if off < 0.8 && gap < DIFFERENT * 1.4 {
                    let spread = (f.p[0] + spread * spread).sqrt();
                    pairs.push((sq(off / spread) + sq(gap / SAME), i + 1, s));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut matched = vec![false; self.others.len() + 1];
        for (_, who, s) in pairs {
            if matched[who] || used[s] {
                continue;
            }
            (matched[who], used[s]) = (true, true);
            let (at, spread, colors) = seen[s];
            if who > 0 {
                let f = &mut self.others[who - 1];
                f.correct(at, spread);
                f.camera = 0;
                for (c, n) in f.colors.iter_mut().zip(colors) {
                    *c += 0.2 * (n - *c);
                }
            } else {
                match &mut self.shopper {
                    Some(f) if f.unseen < 15 => {
                        f.correct(at, spread);
                        f.camera = 0;
                    }
                    found => *found = Some(Filter::new(at, self.colors)),
                }
            }
        }
        if let Some(f) = self.shopper.as_mut().filter(|f| f.unseen > 0 && f.camera < 40) {
            let off = |p: &Vec2| (*p - f.position).length();
            let best = shapes.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b)));
            let mine = |p: &Vec2| {
                off(p) < 0.3 + 0.1 * f.unseen.min(5) as f64
                    && self.others.iter().all(|o| (o.position - *p).length() > off(p))
            };
            if let Some(p) = best.filter(mine) {
                f.correct(p, 0.1);
            }
        }
        self.others.retain(|f| f.unseen < 15);
        for (s, (at, _, colors)) in seen.iter().enumerate() {
            if !used[s] {
                self.others.push(Filter::new(*at, **colors));
            }
        }

        let others = self.others.iter().map(|f| f.position).collect();
        let Some(f) = &self.shopper else {
            let position = pose.to_floor(vec2(1.2, 0.0));
            let velocity = Vec2::default();
            let status = Status::Searching;
            return Track {
                status,
                confidence: 0.0,
                position,
                velocity,
                unseen_seconds: 0.0,
                others,
            };
        };
        let status = match f.unseen {
            0..=5 => Status::Following,
            6..=50 => Status::Searching,
            _ => Status::Lost,
        };
        let unseen_seconds = f.unseen as f64 * DECIDE;
        Track {
            status,
            confidence: libm::exp(-unseen_seconds / 2.0),
            position: f.position,
            velocity: f.velocity,
            unseen_seconds,
            others,
        }
    }
}

/// A square, the same in native code and WebAssembly.
fn sq(x: f64) -> f64 {
    x * x
}
