//! Turning round in a tight spot: a search over small moves, like a three-point turn.

use crate::math::{wrap, Vec2};
use crate::safety::fits;
use crate::types::{Drive, Pose};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// One small move turns by this much, or rolls this far.
const TURN: f64 = 0.26;
const ROLL: f64 = 0.12;
const CHECKS: usize = 1_500;

/// Speed and turn of each move, as signs, and its cost.
const MOVES: [(f64, f64, u32); 8] = [
    (0.0, 1.0, 4),
    (0.0, -1.0, 4),
    (1.0, 0.0, 4),
    (-1.0, 0.0, 5),
    (1.0, 1.0, 5),
    (1.0, -1.0, 5),
    (-1.0, 1.0, 6),
    (-1.0, -1.0, 6),
];

/// The poses to pass, seen from the cart, until it faces an angle. If that is
/// out of reach, the ones that get closest to it. The last pose comes first.
pub fn turn_round(near: &[Vec2], aim: f64) -> Vec<Pose> {
    let key = |p: &Pose| {
        let cell = |v: f64, size: f64| (v / size).round() as i32;
        (cell(p.x, 0.08), cell(p.y, 0.08), cell(wrap(p.heading), TURN))
    };
    let off = |p: &Pose| wrap(p.heading - aim).abs();
    let left = |p: &Pose| (off(p) / TURN) as u32 * 4;
    let start = Pose::default();
    // Every pose found, with the one before it and the move between them.
    let mut found: Vec<(Pose, usize, usize)> = vec![(start, 0, MOVES.len())];
    let mut costs = HashMap::from([(key(&start), 0)]);
    let mut queue = BinaryHeap::from([Reverse((left(&start), 0u32, 0usize))]);
    let mut best = 0;
    for _ in 0..CHECKS {
        let Some(Reverse((_, cost, i))) = queue.pop() else { break };
        let here = found[i].0;
        if off(&here) < off(&found[best].0) - 0.05 {
            best = i;
        }
        if off(&here) < TURN {
            break;
        }
        for (kind, (roll, turn, price)) in MOVES.into_iter().enumerate() {
            let mut next = here;
            let free = (0..2).all(|_| {
                next.heading += turn * TURN / 2.0;
                let p = next.position() + next.facing() * (roll * ROLL / 2.0);
                (next.x, next.y) = (p.x, p.y);
                fits(near, &next, 0.07)
            });
            let cost = cost + price;
            let known = costs.entry(key(&next)).or_insert(u32::MAX);
            if free && next.position().length() < 1.5 && cost < *known {
                *known = cost;
                found.push((next, i, kind));
                queue.push(Reverse((cost + left(&next), cost, found.len() - 1)));
            }
        }
    }
    let mut path = Vec::new();
    let mut after = MOVES.len();
    while best != 0 {
        let (pose, before, kind) = found[best];
        // Several of the same move in a row are one longer move.
        if kind != after {
            path.push(pose);
        }
        (best, after) = (before, kind);
    }
    path
}

/// The move toward the next pose of a plan, given where that pose is from here.
/// Nothing once the cart is there.
pub fn toward(next: &Pose) -> Option<Drive> {
    let (along, turn) = (next.x, wrap(next.heading));
    if along.abs() < 0.05 {
        let spin = Drive { speed: 0.0, turn: (4.0 * turn).clamp(-1.5, 1.5) };
        return (turn.abs() > 0.12).then_some(spin);
    }
    let speed = (4.0 * along).clamp(-0.45, 0.45);
    Some(Drive { speed, turn: (turn * speed / along).clamp(-1.5, 1.5) })
}
