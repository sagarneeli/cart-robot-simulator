//! The simulator for Python: many stores stepped together, for training and
//! measuring the learned driver.

use numpy::{PyArray1, PyArrayMethods, PyReadonlyArray2};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sense::drivers::{driver, Driver};
use sense::math::{vec2, Vec2};
use sense::robot::Robot;
use sense::track::Track;
use sense::{Command, Drive, Observation, Pose, PICTURE_HEIGHT, PICTURE_WIDTH, RAYS};
use sim::score::{Score, Scorer};
use sim::store::Crowd;
use sim::walk::{scripted_walk, Walk};
use sim::world::World;
use std::collections::VecDeque;

const PICTURE: usize = PICTURE_WIDTH * PICTURE_HEIGHT * 3;
/// Pictures stacked for each decision.
const FRAMES: usize = 4;
const STEPS_PER_DECISION: usize = 5;

#[derive(serde::Deserialize)]
struct Entry {
    seed: u64,
    crowd: String,
    hard: bool,
    command: String,
}

fn parse(bytes: &[u8]) -> PyResult<Walk> {
    let e: Entry =
        serde_json::from_slice(bytes).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let crowd = match e.crowd.as_str() {
        "empty" => Crowd::Empty,
        "normal" => Crowd::Normal,
        "busy" => Crowd::Busy,
        other => return Err(PyValueError::new_err(format!("unknown crowd {other}"))),
    };
    let mut walk = scripted_walk(e.seed, crowd, e.hard);
    walk.command = command(&e.command)?;
    Ok(walk)
}

fn command(name: &str) -> PyResult<Command> {
    Ok(match name {
        "follow" => Command::Follow,
        "wait" => Command::Wait,
        "closer" => Command::Closer,
        "back" => Command::Back,
        "left" => Command::Left,
        "right" => Command::Right,
        other => return Err(PyValueError::new_err(format!("unknown command {other}"))),
    })
}

/// What the network gets about the shopper: where they are and how they move,
/// seen from the cart, how long they have been out of sight and how sure the
/// tracker is.
fn target(pose: &Pose, track: &Track) -> [f32; 6] {
    let at = pose.to_cart(track.position);
    let v = track.velocity;
    let (c, s) = (pose.heading.cos(), pose.heading.sin());
    let moving = vec2(c * v.x + s * v.y, -s * v.x + c * v.y);
    let unseen = track.unseen_seconds.min(10.0);
    [at.x, at.y, moving.x, moving.y, unseen, track.confidence].map(|x| x as f32)
}

fn one_hot(c: Command) -> [f32; 6] {
    let mut v = [0.0; 6];
    let i = [
        Command::Follow,
        Command::Wait,
        Command::Closer,
        Command::Back,
        Command::Left,
        Command::Right,
    ]
    .iter()
    .position(|x| *x == c)
    .unwrap_or(0);
    v[i] = 1.0;
    v
}

struct Slot {
    walk: Walk,
    world: World,
    robot: Robot,
    expert: Box<dyn Driver>,
    scorer: Scorer,
    frames: VecDeque<Vec<u8>>,
    seen: Option<Observation>,
    /// Where the shopper stays when a scene was set by hand.
    pinned: Option<Vec2>,
    tick: usize,
    score: Option<Score>,
}

impl Slot {
    fn new(walk: Walk) -> Slot {
        let world = World::new(walk.spec);
        let t = world.truth();
        let robot = Robot::new(&world.plan(), t.cart, t.shopper.looks.colors(), None);
        let expert = driver("expert").expect("the expert exists");
        Slot {
            walk,
            world,
            robot,
            expert,
            scorer: Scorer::new(),
            frames: VecDeque::new(),
            seen: None,
            pinned: None,
            tick: 0,
            score: None,
        }
    }

    fn observe(&mut self) {
        if self.score.is_some() {
            return;
        }
        let o = self.world.observe(self.walk.command);
        self.robot.perceive(&o);
        while self.frames.len() < FRAMES {
            self.frames.push_back(o.image.clone());
        }
        self.frames.push_back(o.image.clone());
        self.frames.pop_front();
        self.seen = Some(o);
    }

    fn step(&mut self, wanted: Drive) -> bool {
        if self.score.is_some() {
            return true;
        }
        let (drive, stopped) = self.robot.check(wanted);
        let track = self.robot.last().1.clone();
        for _ in 0..STEPS_PER_DECISION {
            let to = self.pinned.unwrap_or(self.walk.path[self.tick.min(self.walk.path.len() - 1)]);
            self.world.step_toward(to, drive);
            self.scorer.add(&self.world.truth(), &track, stopped);
            self.tick += 1;
        }
        if self.tick >= self.walk.path.len() {
            self.score = Some(std::mem::take(&mut self.scorer).finish());
        }
        self.score.is_some()
    }
}

/// Runs a job on every slot, spread over the cores.
fn each<T: Send>(slots: &mut [Slot], job: impl Fn(&mut Slot) -> T + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = slots.len().div_ceil(cores).max(1);
    std::thread::scope(|scope| {
        let job = &job;
        let parts: Vec<_> = slots
            .chunks_mut(chunk)
            .map(|part| scope.spawn(move || part.iter_mut().map(job).collect::<Vec<T>>()))
            .collect();
        parts.into_iter().flat_map(|p| p.join().expect("a slot")).collect()
    })
}

#[pyclass(unsendable)]
struct Stores {
    slots: Vec<Slot>,
}

#[pymethods]
impl Stores {
    /// `walks` are walk-file entries as JSON bytes.
    #[new]
    fn new(walks: Vec<Vec<u8>>) -> PyResult<Self> {
        let slots = walks.iter().map(|w| parse(w).map(Slot::new)).collect::<PyResult<_>>()?;
        Ok(Stores { slots })
    }

    fn __len__(&self) -> usize {
        self.slots.len()
    }

    /// Senses once in every store. Finished stores repeat what they last saw.
    fn observe<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        py.detach(|| each(&mut self.slots, |s| s.observe()));
        let n = self.slots.len();
        let mut frames = Vec::with_capacity(n * FRAMES * PICTURE);
        let (mut scan, mut targets, mut commands) = (Vec::new(), Vec::new(), Vec::new());
        for s in &self.slots {
            s.frames.iter().for_each(|f| frames.extend_from_slice(f));
            let o = s.seen.as_ref().expect("observed");
            scan.extend_from_slice(&o.scan);
            let (pose, track, _) = s.robot.last();
            targets.extend_from_slice(&target(pose, track));
            commands.extend_from_slice(&one_hot(s.walk.command));
        }
        let out = PyDict::new(py);
        let shape = [n, FRAMES, PICTURE_HEIGHT, PICTURE_WIDTH, 3];
        out.set_item("frames", PyArray1::from_vec(py, frames).reshape(shape)?)?;
        out.set_item("scan", PyArray1::from_vec(py, scan).reshape([n, RAYS])?)?;
        out.set_item("target", PyArray1::from_vec(py, targets).reshape([n, 6])?)?;
        out.set_item("command", PyArray1::from_vec(py, commands).reshape([n, 6])?)?;
        Ok(out)
    }

    /// What the teacher would do in each store, from what the cart senses.
    fn expert<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, numpy::PyArray2<f32>>> {
        let drives = py.detach(|| {
            each(&mut self.slots, |s| match &s.seen {
                Some(o) => {
                    let d = s.robot.advise(o, s.expert.as_mut()).drive;
                    [d.speed as f32, d.turn as f32]
                }
                None => [0.0, 0.0],
            })
        });
        let n = drives.len();
        Ok(PyArray1::from_vec(py, drives.concat()).reshape([n, 2])?)
    }

    /// Applies one decision (speed, turn) per store, through the safety stop,
    /// and advances 0.1 s. Returns which stores have finished their walk.
    fn step<'py>(
        &mut self,
        py: Python<'py>,
        drives: PyReadonlyArray2<'py, f32>,
    ) -> PyResult<Bound<'py, PyArray1<bool>>> {
        let d = drives.as_array();
        if d.shape() != [self.slots.len(), 2] {
            return Err(PyValueError::new_err(format!("drives must be [{}, 2]", self.slots.len())));
        }
        let wanted: Vec<Drive> =
            d.rows().into_iter().map(|r| Drive { speed: r[0] as f64, turn: r[1] as f64 }).collect();
        let done = py.detach(|| {
            let mut pairs: Vec<(Slot, Drive)> =
                std::mem::take(&mut self.slots).into_iter().zip(wanted).collect();
            let flags = each_pair(&mut pairs);
            self.slots = pairs.into_iter().map(|(s, _)| s).collect();
            flags
        });
        Ok(PyArray1::from_vec(py, done))
    }

    /// Lets the teacher drive every store for 0.1 s, without rounding its
    /// choices to 32 bits, so scores match the Rust benchmark exactly.
    fn step_teacher<'py>(&mut self, py: Python<'py>) -> Bound<'py, PyArray1<bool>> {
        let done = py.detach(|| {
            each(&mut self.slots, |s| {
                let wanted = match &s.seen {
                    Some(o) => s.robot.advise(o, s.expert.as_mut()).drive,
                    None => Drive::default(),
                };
                s.step(wanted)
            })
        });
        PyArray1::from_vec(py, done)
    }

    /// The score of every finished walk, or None.
    fn scores<'py>(&self, py: Python<'py>) -> PyResult<Vec<Option<Bound<'py, PyDict>>>> {
        self.slots
            .iter()
            .map(|s| {
                s.score
                    .as_ref()
                    .map(|sc| {
                        let d = PyDict::new(py);
                        d.set_item("near", sc.near)?;
                        d.set_item("lost", sc.lost)?;
                        d.set_item("wrong_person_seconds", sc.wrong_person_seconds)?;
                        d.set_item("contacts", sc.contacts)?;
                        d.set_item("bumped_while_stopped", sc.bumped_while_stopped)?;
                        d.set_item("safety_stops", sc.safety_stops)?;
                        Ok(d)
                    })
                    .transpose()
            })
            .collect()
    }

    /// A fingerprint of each world, to compare runs.
    fn hashes(&self) -> Vec<u64> {
        self.slots.iter().map(|s| s.world.hash()).collect()
    }

    /// Sets a scene up by hand; the shopper then stays put.
    fn place(&mut self, i: usize, x: f64, y: f64, heading: f64, sx: f64, sy: f64) -> PyResult<()> {
        let s = self.slots.get_mut(i).ok_or_else(|| PyValueError::new_err("no such store"))?;
        let cart = Pose { x, y, heading };
        s.world.place(cart, vec2(sx, sy));
        let colors = s.world.truth().shopper.looks.colors();
        s.robot = Robot::new(&s.world.plan(), cart, colors, None);
        s.expert = driver("expert").expect("the expert exists");
        s.frames.clear();
        s.pinned = Some(vec2(sx, sy));
        Ok(())
    }

    fn place_shopper(&mut self, i: usize, x: f64, y: f64) -> PyResult<()> {
        let s = self.slots.get_mut(i).ok_or_else(|| PyValueError::new_err("no such store"))?;
        s.world.move_shopper(vec2(x, y));
        s.pinned = Some(vec2(x, y));
        Ok(())
    }

    /// A scene for tests: a cart in an aisle with the shopper ahead, a spot
    /// behind a shelf where neither sensor can see, and a direction along that
    /// hidden side. Returns ((x, y, heading), (x, y), (x, y), (x, y)).
    #[allow(clippy::type_complexity)]
    fn hidden_spot(
        &self,
        i: usize,
    ) -> PyResult<((f64, f64, f64), (f64, f64), (f64, f64), (f64, f64))> {
        let s = self.slots.get(i).ok_or_else(|| PyValueError::new_err("no such store"))?;
        let store = s.world.store();
        let free = |p: Vec2| {
            let edge = p.x.min(p.y).min(store.size.x - p.x).min(store.size.y - p.y);
            edge > 0.8 && store.shelves.iter().chain(&store.checkouts).all(|r| r.distance(p) > 0.7)
        };
        for r in &store.shelves {
            let size = r.max - r.min;
            let (along, across) = if size.y > size.x {
                (vec2(0.0, 1.0), vec2(1.0, 0.0))
            } else {
                (vec2(1.0, 0.0), vec2(0.0, 1.0))
            };
            let middle = (r.min + r.max) * 0.5;
            let half = if size.y > size.x { size.x } else { size.y } * 0.5;
            let length = if size.y > size.x { size.y } else { size.x };
            if length < 4.0 {
                continue;
            }
            let cart = middle + across * (half + 0.9) - along * 1.2;
            let shopper = cart + along * 1.4;
            let behind = middle - across * (half + 0.7);
            if [cart, shopper, behind, behind + along].into_iter().all(free) {
                let heading = along.angle();
                return Ok((
                    (cart.x, cart.y, heading),
                    (shopper.x, shopper.y),
                    (behind.x, behind.y),
                    (along.x, along.y),
                ));
            }
        }
        Err(PyValueError::new_err("no shelf with room on both sides"))
    }
}

fn each_pair(pairs: &mut [(Slot, Drive)]) -> Vec<bool> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = pairs.len().div_ceil(cores).max(1);
    std::thread::scope(|scope| {
        let parts: Vec<_> = pairs
            .chunks_mut(chunk)
            .map(|part| {
                scope.spawn(move || part.iter_mut().map(|(s, d)| s.step(*d)).collect::<Vec<bool>>())
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().expect("a slot")).collect()
    })
}

/// Plays a walk with given decisions in plain Rust, for comparing with `Stores`.
#[pyfunction]
fn replay(walk: Vec<u8>, drives: PyReadonlyArray2<'_, f32>) -> PyResult<u64> {
    let mut slot = Slot::new(parse(&walk)?);
    for r in drives.as_array().rows() {
        slot.observe();
        slot.step(Drive { speed: r[0] as f64, turn: r[1] as f64 });
    }
    Ok(slot.world.hash())
}

/// The first `n` seeds at or after `start` whose floor plans are for training only.
#[pyfunction]
fn training_seeds(start: u64, n: usize) -> Vec<u64> {
    (start..).filter(|s| sim::walk::set_of(*s) == sim::walk::Set::Training).take(n).collect()
}

#[pymodule]
fn sim_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Stores>()?;
    m.add_function(wrap_pyfunction!(replay, m)?)?;
    m.add_function(wrap_pyfunction!(training_seeds, m)?)?;
    Ok(())
}
