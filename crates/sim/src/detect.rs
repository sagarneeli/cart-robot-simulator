//! A stand-in for a person detector, with its usual mistakes.

use crate::math::{vec2, wrap, Rng, Vec2};
use crate::people::{Person, PERSON};
use crate::scan::{hit_box, hit_circle};
use crate::store::Store;
use sense::{Detection, Pose, SCAN_RANGE, VIEW_ANGLE};

pub fn people_seen(
    pose: &Pose,
    store: &Store,
    people: &[&Person],
    rng: &mut Rng,
) -> Vec<Detection> {
    let from = pose.mount();
    let mut found = Vec::new();
    for (i, person) in people.iter().enumerate() {
        let d = person.position - from;
        let (range, bearing) = (d.length(), wrap(d.angle() - pose.heading));
        if range > SCAN_RANGE || bearing.abs() > VIEW_ANGLE / 2.0 {
            continue;
        }
        // Left, middle and right of the body: two of the three must be in plain view.
        let side = vec2(-d.y, d.x).unit() * (PERSON * 0.7);
        let in_view = |to: Vec2| {
            let (dir, length) = ((to - from).unit(), (to - from).length());
            let nearer = |hit: Option<f64>| hit.is_some_and(|h| h < length);
            let hidden = store.shelves.iter().any(|r| nearer(hit_box(from, dir, r)));
            let mut others = people.iter().enumerate().filter(|(j, _)| *j != i);
            !hidden
                && !others.any(|(_, o)| {
                    (o.position - from).length() < range
                        && nearer(hit_circle(from, dir, o.position, PERSON))
                })
        };
        let shown = [d, d + side, d - side].iter().filter(|v| in_view(from + **v)).count();
        if shown < 2 || !rng.chance(if range < 5.0 { 0.95 } else { 0.85 }) {
            continue;
        }
        found.push(Detection {
            bearing: bearing + 0.01 * rng.normal(),
            range: range * (1.0 + 0.03 * rng.normal()),
            colors: person.looks.colors().map(|c| c + 0.04 * rng.normal() as f32),
        });
    }
    rng.shuffle(&mut found);
    found
}
