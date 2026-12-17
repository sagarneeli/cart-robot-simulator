//! The simulator in the browser. Classic drivers decide inside; the learned
//! driver's network runs in JavaScript, which reads `learnedInput` and answers
//! with `learnedDrive`.

use sense::drivers::driver;
use sense::math::{vec2, Vec2};
use sense::robot::{Report, Robot};
use sense::{Command, Drive, Observation, RAYS};
use sim::score::{Score, Scorer};
use sim::store::{Crowd, StoreSpec, Style};
use sim::walk::{scripted_walk, Walk};
use sim::world::World;
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

const FRAMES: usize = 4;
const RECORD_MAGIC: &[u8; 4] = b"CRW1";
const DRIVERS: [&str; 4] = ["bug2", "dijkstra", "astar", "learned"];

fn style(name: &str) -> Style {
    match name {
        "corner" => Style::Corner,
        "warehouse" => Style::Warehouse,
        _ => Style::Market,
    }
}

fn crowd(name: &str) -> Crowd {
    match name {
        "empty" => Crowd::Empty,
        "busy" => Crowd::Busy,
        _ => Crowd::Normal,
    }
}

fn command(name: &str) -> Command {
    match name {
        "wait" => Command::Wait,
        "closer" => Command::Closer,
        "back" => Command::Back,
        "left" => Command::Left,
        "right" => Command::Right,
        _ => Command::Follow,
    }
}

#[derive(serde::Deserialize)]
struct Entry {
    seed: u64,
    crowd: String,
    hard: bool,
    command: String,
}

#[wasm_bindgen]
pub struct Sim {
    spec: StoreSpec,
    world: World,
    robot: Robot,
    learned: bool,
    command: Command,
    drive: Drive,
    report: Option<Report>,
    seen: Option<Observation>,
    frames: VecDeque<Vec<u8>>,
    waiting: bool,
    scorer: Scorer,
    tick: usize,
    /// The visitor's velocities, for replays.
    moves: Vec<(f32, f32)>,
    walk: Option<Walk>,
    driver_name: String,
    /// A replay's remaining visitor velocities.
    queued: VecDeque<Vec2>,
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u64, style_name: &str, crowd_name: &str, driver_name: &str) -> Sim {
        let spec = StoreSpec { seed, style: style(style_name), crowd: crowd(crowd_name) };
        Sim::open(spec, driver_name)
    }

    fn open(spec: StoreSpec, driver_name: &str) -> Sim {
        let world = World::new(spec);
        let t = world.truth();
        let learned = !DRIVERS[..3].contains(&driver_name);
        let robot =
            Robot::new(&world.plan(), t.cart, t.shopper.looks.colors(), driver(driver_name));
        Sim {
            spec,
            world,
            robot,
            learned,
            command: Command::Follow,
            drive: Drive::default(),
            report: None,
            seen: None,
            frames: VecDeque::new(),
            waiting: false,
            scorer: Scorer::new(),
            tick: 0,
            moves: Vec::new(),
            walk: None,
            queued: VecDeque::new(),
            driver_name: if learned { "learned".into() } else { driver_name.into() },
        }
    }

    /// A fixed walk from a walk file, for comparing runs.
    #[wasm_bindgen(js_name = fromWalk)]
    pub fn from_walk(entry: &str, driver_name: &str) -> Result<Sim, JsError> {
        let e: Entry = serde_json::from_str(entry)?;
        let mut walk = scripted_walk(e.seed, crowd(&e.crowd), e.hard);
        walk.command = command(&e.command);
        let mut sim = Sim::open(walk.spec, driver_name);
        sim.command = walk.command;
        sim.walk = Some(walk);
        Ok(sim)
    }

    /// Advances a fixed walk by some steps of 20 ms.
    pub fn advance(&mut self, steps: usize) {
        for _ in 0..steps {
            let Some(to) = self.walk.as_ref().and_then(|w| w.path.get(self.tick).copied()) else {
                return;
            };
            self.decide_if_due();
            let v = self.world.step_toward(to, self.drive);
            self.moves.push((v.x as f32, v.y as f32));
            self.after_step();
        }
    }

    /// Advances 20 ms with the visitor walking at (vx, vy) m/s. While the
    /// learned driver has not answered, the cart keeps its last move.
    pub fn step(&mut self, vx: f32, vy: f32) {
        self.decide_if_due();
        let v = self.world.step(vec2(vx as f64, vy as f64), self.drive);
        self.moves.push((v.x as f32, v.y as f32));
        self.after_step();
    }

    fn decide_if_due(&mut self) {
        if !self.tick.is_multiple_of(5) {
            return;
        }
        let o = self.world.observe(self.command);
        if self.learned {
            self.robot.perceive(&o);
            while self.frames.len() < FRAMES {
                self.frames.push_back(o.image.clone());
            }
            self.frames.push_back(o.image.clone());
            self.frames.pop_front();
            self.seen = Some(o);
            self.waiting = true;
        } else {
            let r = self.robot.decide(&o);
            self.drive = r.drive;
            self.report = Some(r);
            self.seen = Some(o);
        }
    }

    fn after_step(&mut self) {
        self.tick += 1;
        let (track, stopped) = match &self.report {
            Some(r) => (r.track.clone(), r.stopped),
            None => (self.robot.last().1.clone(), false),
        };
        self.scorer.add(&self.world.truth(), &track, stopped);
    }

    /// Set when the learned driver must decide: frames (4 x 64 x 96 x 3 bytes),
    /// then scan (180), target (6) and command (6) as floats.
    #[wasm_bindgen(js_name = learnedInput)]
    pub fn learned_input(&self) -> Option<LearnedInput> {
        if !self.waiting {
            return None;
        }
        let o = self.seen.as_ref()?;
        let (pose, track, _) = self.robot.last();
        let at = pose.to_cart(track.position);
        let v = track.velocity;
        let (c, s) = (libm_cos(pose.heading), libm_sin(pose.heading));
        let target = vec![
            at.x as f32,
            at.y as f32,
            (c * v.x + s * v.y) as f32,
            (-s * v.x + c * v.y) as f32,
            track.unseen_seconds.min(10.0) as f32,
            track.confidence as f32,
        ];
        let mut cmd = vec![0.0f32; 6];
        cmd[command_index(self.command)] = 1.0;
        Some(LearnedInput {
            frames: self.frames.iter().flatten().copied().collect(),
            scan: o.scan.to_vec(),
            target,
            command: cmd,
        })
    }

    /// The learned driver's answer, which still passes the safety stop.
    #[wasm_bindgen(js_name = learnedDrive)]
    pub fn learned_drive(&mut self, speed: f32, turn: f32) {
        let (drive, stopped) = self.robot.check(Drive { speed: speed as f64, turn: turn as f64 });
        self.drive = drive;
        self.waiting = false;
        let (pose, track, goal) = self.robot.last().clone();
        let decision = sense::drivers::Decision { drive, ..Default::default() };
        self.report = Some(Report { pose, track, goal, drive, decision, stopped });
    }

    pub fn command(&mut self, name: &str) {
        self.command = command(name);
    }

    /// For drawing: cart x, y, heading, speed; shopper x, y, heading; tracked
    /// status (0 following, 1 searching, 2 lost), tracked x, y, confidence;
    /// goal x, y; contact (0 or 1); stopped (0 or 1); tick; estimated cart x, y, heading.
    pub fn view(&self) -> Vec<f32> {
        let t = self.world.truth();
        let (pose, track, goal) = self.robot.last();
        let status = track.status as u8 as f32;
        let stopped = self.report.as_ref().is_some_and(|r| r.stopped);
        [
            t.cart.x,
            t.cart.y,
            t.cart.heading,
            t.cart_speed,
            t.shopper.position.x,
            t.shopper.position.y,
            t.shopper.heading,
            status as f64,
            track.position.x,
            track.position.y,
            track.confidence,
            goal.x,
            goal.y,
            t.contact as u8 as f64,
            stopped as u8 as f64,
            self.tick as f64,
            pose.x,
            pose.y,
            pose.heading,
        ]
        .map(|v| v as f32)
        .to_vec()
    }

    pub fn scan(&self) -> Vec<f32> {
        self.seen.as_ref().map_or(vec![sense::SCAN_RANGE as f32; RAYS], |o| o.scan.to_vec())
    }

    /// The latest camera picture: 64 rows of 96 RGB pixels.
    pub fn picture(&self) -> Vec<u8> {
        self.seen.as_ref().map_or(Vec::new(), |o| o.image.clone())
    }

    /// The planned path as x, y pairs on the floor.
    pub fn path(&self) -> Vec<f32> {
        let r = self.report.as_ref();
        r.map_or(Vec::new(), |r| {
            r.decision.path.iter().flat_map(|p| [p.x as f32, p.y as f32]).collect()
        })
    }

    /// Everyone but the shopper, 17 numbers each: x, y, heading, speed,
    /// hair, top, trousers and shoes as RGB, then height.
    pub fn people(&self) -> Vec<f32> {
        let t = self.world.truth();
        t.people
            .iter()
            .flat_map(|p| {
                let mut v = vec![
                    p.position.x as f32,
                    p.position.y as f32,
                    p.heading as f32,
                    p.velocity.length() as f32,
                ];
                v.extend(p.looks.colors());
                v.push(p.looks.height as f32);
                v
            })
            .collect()
    }

    /// Shelves and checkouts as min x, min y, max x, max y; first the store size.
    pub fn floor(&self) -> Vec<f32> {
        let s = self.world.store();
        let mut out = vec![s.size.x as f32, s.size.y as f32, s.shelves.len() as f32];
        for r in s.shelves.iter().chain(&s.checkouts) {
            out.extend([r.min.x, r.min.y, r.max.x, r.max.y].map(|v| v as f32));
        }
        out
    }

    /// Changes the driver without restarting the walk.
    #[wasm_bindgen(js_name = setDriver)]
    pub fn set_driver(&mut self, name: &str) {
        self.learned = !DRIVERS[..3].contains(&name);
        self.driver_name = if self.learned { "learned".into() } else { name.into() };
        self.robot.set_driver(driver(name));
        self.waiting = false;
    }

    /// Product spots: x, y, product index into the catalog, aisle.
    pub fn slots(&self) -> Vec<f32> {
        self.world
            .store()
            .slots
            .iter()
            .flat_map(|s| [s.stand.x as f32, s.stand.y as f32, s.product as f32, s.aisle as f32])
            .collect()
    }

    /// The shopper's clothes (hair, top, trousers, shoes as RGB) and height.
    #[wasm_bindgen(js_name = shopperLooks)]
    pub fn shopper_looks(&self) -> Vec<f32> {
        let l = &self.world.truth().shopper.looks;
        let mut out = l.colors().to_vec();
        out.push(l.height as f32);
        out
    }

    /// The visitor's walk, store and driver, as bytes for a replay.
    pub fn record(&self) -> Vec<u8> {
        let mut out = RECORD_MAGIC.to_vec();
        out.extend(self.spec.seed.to_le_bytes());
        out.push(self.spec.style as u8);
        out.push(self.spec.crowd as u8);
        for (vx, vy) in &self.moves {
            out.extend(vx.to_le_bytes());
            out.extend(vy.to_le_bytes());
        }
        out
    }

    /// The score so far, as JSON.
    pub fn score(&self) -> String {
        let s: Score = self.scorer.snapshot();
        serde_json::to_string(&s).unwrap_or_default()
    }

    pub fn hash(&self) -> String {
        self.world.hash().to_string()
    }

    #[wasm_bindgen(js_name = driverName)]
    pub fn driver_name(&self) -> String {
        self.driver_name.clone()
    }

    /// A recorded walk played again with any driver. The learned driver still
    /// needs its answers from JavaScript.
    pub fn replay(walk: &[u8], driver_name: &str) -> Result<Sim, JsError> {
        if walk.len() < 14 || &walk[..4] != RECORD_MAGIC || !(walk.len() - 14).is_multiple_of(8) {
            return Err(JsError::new("not a recorded walk"));
        }
        let seed = u64::from_le_bytes(walk[4..12].try_into().expect("8 bytes"));
        let style =
            [Style::Market, Style::Corner, Style::Warehouse].get(walk[12] as usize).copied();
        let crowd = [Crowd::Empty, Crowd::Normal, Crowd::Busy].get(walk[13] as usize).copied();
        let (Some(style), Some(crowd)) = (style, crowd) else {
            return Err(JsError::new("bad store"));
        };
        let moves: Vec<Vec2> = walk[14..]
            .chunks(8)
            .map(|c| {
                let f = |b: &[u8]| f32::from_le_bytes(b.try_into().expect("4 bytes")) as f64;
                vec2(f(&c[..4]), f(&c[4..]))
            })
            .collect();
        let mut sim = Sim::open(StoreSpec { seed, style, crowd }, driver_name);
        sim.queued = moves.into();
        Ok(sim)
    }

    /// Steps left in a replay.
    pub fn remaining(&self) -> usize {
        self.queued.len()
    }

    /// Plays the next steps of a replay.
    #[wasm_bindgen(js_name = playRecorded)]
    pub fn play_recorded(&mut self, steps: usize) {
        for _ in 0..steps {
            if self.learned && self.waiting {
                return;
            }
            let Some(v) = self.queued.pop_front() else { return };
            self.decide_if_due();
            self.world.step_as_recorded(v, self.drive);
            self.after_step();
        }
    }
}

#[wasm_bindgen(getter_with_clone)]
pub struct LearnedInput {
    pub frames: Vec<u8>,
    pub scan: Vec<f32>,
    pub target: Vec<f32>,
    pub command: Vec<f32>,
}

fn command_index(c: Command) -> usize {
    [Command::Follow, Command::Wait, Command::Closer, Command::Back, Command::Left, Command::Right]
        .iter()
        .position(|x| *x == c)
        .unwrap_or(0)
}

fn libm_cos(x: f64) -> f64 {
    sense::math::cos(x)
}

fn libm_sin(x: f64) -> f64 {
    sense::math::sin(x)
}
