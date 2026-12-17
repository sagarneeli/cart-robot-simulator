//! Following manners shared by the classic drivers, and their ways of finding a path.

use crate::bug2::Bug2;
use crate::grid::Grid;
use crate::math::{vec2, wrap, Vec2};
use crate::safety::{can_stop, points, safety_stop};
use crate::track::{Status, Track};
use crate::types::{Command, Drive, FloorPlan, Observation, Pose, TOP_SPEED, TOP_TURN};
use crate::wriggle::{toward, turn_round};

pub const DRIVERS: [&str; 3] = ["bug2", "dijkstra", "astar"];

/// Everything a driver may use.
pub struct Sensed<'a> {
    pub observation: &'a Observation,
    pub pose: Pose,
    pub track: &'a Track,
    /// The shopper, or a place to look for them.
    pub goal: Vec2,
    pub plan: &'a FloorPlan,
    /// Everything close enough to hit, from the cart's center.
    pub near: &'a [Vec2],
    /// How the cart is moving now.
    pub current: Drive,
}

#[derive(Clone, Debug, Default)]
pub struct Decision {
    pub drive: Drive,
    /// The way ahead, on the floor.
    pub path: Vec<Vec2>,
    pub cells_checked: u32,
}

pub trait Driver: Send {
    fn decide(&mut self, s: &Sensed) -> Decision;
}

/// Finds the way to a place. This is all that the classic drivers differ in.
pub trait Route: Send {
    /// Corners to pass, and how many squares were checked.
    fn route(&mut self, s: &Sensed, goal: Vec2) -> (Vec<Vec2>, u32);
    /// How many decisions a route stays good for.
    fn lasts(&self) -> u32;
}

pub fn driver(name: &str) -> Option<Box<dyn Driver>> {
    Some(match name {
        "bug2" => Box::new(Follower::new(Bug2::default())),
        "dijkstra" => Box::new(Follower::new(MapRoute::new(false))),
        "astar" => Box::new(Follower::new(MapRoute::new(true))),
        // The teacher for the learned driver: A*, using only what the cart senses.
        "expert" => Box::new(Follower::new(MapRoute::new(true))),
        _ => return None,
    })
}

/// A pose seen from the cart, placed on the floor.
fn on_floor(cart: &Pose, p: &Pose) -> Pose {
    let at = cart.to_floor(p.position());
    Pose { x: at.x, y: at.y, heading: cart.heading + p.heading }
}

/// How far behind the shopper the cart stays.
pub const BEHIND: f64 = 1.2;

struct Follower<R> {
    route: R,
    path: Vec<Vec2>,
    cells: u32,
    age: u32,
    /// Where the cart last made progress, and how many decisions ago.
    progress: (Vec2, u32),
    /// Decisions in a row that the safety stop refused.
    refused: u32,
    /// The direction the cart wants to face.
    aim: f64,
    /// Poses on the floor that turn the cart round, the next one last.
    escape: Vec<Pose>,
    patience: u32,
    /// The last command, so a new one replans at once.
    command: Command,
    /// The shopper's forward direction when they last walked, for left and right.
    facing: Option<Vec2>,
}

/// How far to keep from a shopper in view, by command.
const CLOSER: f64 = 0.75;
const BACK: f64 = 2.0;
/// How far beside the shopper "left" and "right" put the cart: just outside the
/// room the map planners keep around people (0.65 m plus 0.55 m clearance).
const BESIDE: f64 = 1.3;

impl<R: Route> Follower<R> {
    fn new(route: R) -> Self {
        let progress = (Vec2::default(), 0);
        Follower {
            route,
            path: Vec::new(),
            cells: 0,
            age: 0,
            progress,
            refused: 0,
            aim: 0.0,
            escape: Vec::new(),
            patience: 0,
            command: Command::Follow,
            facing: None,
        }
    }
}

/// Whether the floor plan leaves room to roll back a little.
fn room_behind(s: &Sensed) -> bool {
    [0.55, 0.75].iter().all(|back| {
        [-0.3, 0.0, 0.3].iter().all(|side| {
            let p = s.pose.to_floor(vec2(-back, *side));
            let size = s.plan.size;
            let inside = p.x > 0.1 && p.y > 0.1 && p.x < size.x - 0.1 && p.y < size.y - 0.1;
            inside
                && s.plan.shelves.iter().all(|r| r.distance(p) > 0.1)
                && s.track.others.iter().all(|o| (*o - p).length() > 0.4)
        })
    })
}

impl<R: Route> Driver for Follower<R> {
    fn decide(&mut self, s: &Sensed) -> Decision {
        let mut wish = self.wish(s);
        if s.observation.command == Command::Wait {
            self.escape.clear();
            return wish;
        }
        let (want, got) = (wish.drive, safety_stop(s.near, s.current, wish.drive).0);
        let moves = want.speed.abs() > 0.1 || want.turn.abs() > 0.3;
        let refused =
            moves && got.speed.abs() < 0.05 && got.turn.abs() < 0.4 * want.turn.abs().max(0.1);
        self.refused = if refused {
            self.refused + 1
        } else if self.refused < 99 {
            0
        } else {
            99
        };
        if got == want {
            self.escape.clear();
        }
        if self.escape.is_empty() && self.refused > 2 {
            self.refused = 0;
            let poses = turn_round(s.near, self.aim);
            self.escape = poses.iter().map(|p| on_floor(&s.pose, p)).collect();
            self.patience = 0;
        }
        while let Some(next) = self.escape.last() {
            self.patience += 1;
            let there = s.pose.to_cart(next.position());
            let heading = next.heading - s.pose.heading;
            let step = toward(&Pose { x: there.x, y: there.y, heading });
            match step {
                Some(d) if self.patience < 40 && can_stop(s.near, s.current, d) => {
                    wish.drive = d;
                    break;
                }
                Some(_) => self.escape.clear(),
                None => {
                    self.escape.pop();
                    self.patience = 0;
                }
            }
        }
        wish
    }
}

impl<R: Route> Follower<R> {
    fn wish(&mut self, s: &Sensed) -> Decision {
        let here = s.pose.position();
        let shopper = s.track.position;
        let local = s.pose.to_cart(shopper);
        let seen = s.track.status == Status::Following;
        self.aim = if seen { local.angle() } else { 1.5 };
        let face = |p: Vec2| (2.5 * s.pose.to_cart(p).angle()).clamp(-TOP_TURN, TOP_TURN);
        let still =
            |turn: f64| Decision { drive: Drive { speed: 0.0, turn }, ..Decision::default() };

        if s.observation.command == Command::Wait {
            self.progress = (here, 0);
            return still(if seen && local.angle().abs() > 0.3 { face(shopper) } else { 0.0 });
        }

        let command = s.observation.command;
        if command != self.command {
            self.command = command;
            self.age = u32::MAX;
            // A standing shopper's "forward" is fixed when the command is given,
            // so it does not swing as the cart moves round them.
            if self.facing.is_none() && seen {
                self.facing = Some((shopper - here).unit());
            }
        }
        // Only real walking; the estimate jitters around a standing shopper.
        if s.track.velocity.length() > 0.5 {
            self.facing = Some(s.track.velocity.unit());
        }
        // Left and right are the shopper's own, from the way they last walked.
        let forward = self.facing.unwrap_or_else(|| (shopper - here).unit());
        let side = match command {
            Command::Left => 1.0,
            Command::Right => -1.0,
            _ => 0.0,
        };
        let goal = if seen && side != 0.0 {
            shopper + vec2(-forward.y, forward.x) * (BESIDE * side)
        } else {
            s.goal
        };

        // Give way when the shopper comes toward the cart.
        let gap = local.length();
        let coming = -s.track.velocity.dot((shopper - here).unit());
        if seen && gap < 1.6 && coming > 0.25 && local.x > 0.0 {
            self.progress = (here, 0);
            self.age = u32::MAX;
            let speed = if gap < 1.3 && room_behind(s) { -0.5 } else { 0.0 };
            return Decision { drive: Drive { speed, turn: 0.0 }, ..Decision::default() };
        }

        // Asked to stand back: roll back from a shopper who is too near.
        if seen && command == Command::Back && gap < BACK - 0.2 {
            self.progress = (here, 0);
            let speed = if room_behind(s) { -0.4 } else { 0.0 };
            let turn = if local.angle().abs() > 0.15 { face(shopper) } else { 0.0 };
            return Decision { drive: Drive { speed, turn }, ..Decision::default() };
        }

        if self.age >= self.route.lasts() || self.path.is_empty() {
            (self.path, self.cells) = self.route.route(s, goal);
            self.age = 0;
        }
        self.age = self.age.saturating_add(1);
        let left = along(here, &self.path);
        // Stay behind a shopper in view, but go all the way to where a hidden one was.
        let keep = match (seen, command) {
            (false, _) => 0.4,
            (true, Command::Closer) => CLOSER,
            (true, Command::Back) => BACK,
            // Near enough beside them; then turn to keep them in the camera.
            (true, Command::Left | Command::Right) => 0.4,
            (true, _) => BEHIND,
        };
        let to_go = if seen && side == 0.0 { left.min(gap.max(left - 0.4)) } else { left } - keep;
        if to_go < 0.05 || self.path.is_empty() {
            self.progress = (here, 0);
            if seen {
                let turn = if local.angle().abs() > 0.1 { face(shopper) } else { 0.0 };
                return Decision {
                    path: self.path.clone(),
                    cells_checked: self.cells,
                    ..still(turn)
                };
            }
            // Look the way they were going, then all around.
            let way = s.track.velocity;
            let turn = wrap(way.angle() - s.pose.heading);
            let known = way.length() > 0.05 && s.track.unseen_seconds < 4.0 && turn.abs() > 0.2;
            return still(if known { (2.0 * turn).clamp(-1.2, 1.2) } else { 0.9 });
        }

        if (here - self.progress.0).length() > 0.15 {
            self.progress = (here, 0);
        }
        self.progress.1 += 1;
        if self.progress.1 > 25 {
            self.progress = (here, 0);
            self.refused = 99;
            self.age = u32::MAX;
        }

        let aim = s.pose.to_cart(ahead(here, &self.path, 0.7)).angle();
        self.aim = aim;
        let turn = (2.5 * aim).clamp(-TOP_TURN, TOP_TURN);
        let pace = if seen { s.track.velocity.length() * 0.6 } else { 0.0 };
        let mut speed = (1.2 * to_go + pace).min(TOP_SPEED);
        speed *= if aim.abs() > 1.0 {
            0.0
        } else {
            {
                let c = libm::cos(aim);
                c * c
            }
        };
        Decision {
            drive: Drive { speed, turn },
            path: self.path.clone(),
            cells_checked: self.cells,
        }
    }
}

/// The length of the way from here through every corner.
fn along(here: Vec2, path: &[Vec2]) -> f64 {
    let (from, rest) = nearest(here, path);
    rest.iter().fold((0.0, from), |(d, at), p| (d + (*p - at).length(), *p)).0
        + (from - here).length()
}

/// The nearest point of a path, and the corners after it.
fn nearest(here: Vec2, path: &[Vec2]) -> (Vec2, &[Vec2]) {
    let Some(first) = path.first() else { return (here, &[]) };
    let mut best = ((*first - here).length(), *first, &path[1..]);
    for (i, pair) in path.windows(2).enumerate() {
        let d = pair[1] - pair[0];
        let t = ((here - pair[0]).dot(d) / d.dot(d).max(1e-9)).clamp(0.0, 1.0);
        let p = pair[0] + d * t;
        if (p - here).length() < best.0 {
            best = ((p - here).length(), p, &path[i + 1..]);
        }
    }
    (best.1, best.2)
}

/// The point a given distance further along the path.
fn ahead(here: Vec2, path: &[Vec2], distance: f64) -> Vec2 {
    let (mut at, rest) = nearest(here, path);
    let mut left = distance;
    for p in rest {
        let d = (*p - at).length();
        if d >= left {
            return at + (*p - at) * (left / d);
        }
        left -= d;
        at = *p;
    }
    at
}

/// Dijkstra and A*: plan on the store's map, around people seen by the scanner.
struct MapRoute {
    guided: bool,
    /// Squares with comfortable room for the cart, and with just enough.
    grids: Option<[Grid; 2]>,
}

impl MapRoute {
    fn new(guided: bool) -> Self {
        MapRoute { guided, grids: None }
    }
}

/// Room around a person on the map.
const AROUND: f64 = 0.65;

impl Route for MapRoute {
    fn route(&mut self, s: &Sensed, goal: Vec2) -> (Vec<Vec2>, u32) {
        let here = s.pose.position();
        let grids =
            self.grids.get_or_insert_with(|| [0.55, 0.42].map(|room| Grid::new(s.plan, room, 0.1)));
        let mut checked = 0;
        for around in [AROUND, 0.0] {
            for grid in grids.iter_mut() {
                let known = around > 0.0;
                let mut people: Vec<Vec2> = Vec::new();
                if known {
                    let scanned = points(&s.observation.scan);
                    people.extend(scanned.iter().map(|p| s.pose.to_floor(*p)).filter(|p| {
                        let edge = p.x.min(p.y).min(s.plan.size.x - p.x).min(s.plan.size.y - p.y);
                        edge > 0.3 && s.plan.shelves.iter().all(|r| r.distance(*p) > 0.3)
                    }));
                    people.extend(&s.track.others);
                    people.retain(|p| {
                        (*p - goal).length() > 0.5 && (0.5..5.0).contains(&(*p - here).length())
                    });
                }
                let marked = grid.mark(&people, around);
                let found = grid.search(here, goal, self.guided);
                grid.unmark(&marked);
                if let Some(f) = found {
                    checked += f.cells_checked;
                    let path = grid.shorten(&f.path);
                    return (path, checked);
                }
            }
        }
        (Vec::new(), checked)
    }
    fn lasts(&self) -> u32 {
        5
    }
}
