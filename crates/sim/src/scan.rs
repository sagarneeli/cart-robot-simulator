//! The distance scanner.

use crate::math::{Rect, Vec2};
use sense::SCAN_RANGE;

pub fn hit_circle(from: Vec2, dir: Vec2, center: Vec2, radius: f64) -> Option<f64> {
    let d = center - from;
    let along = d.dot(dir);
    let inside = radius * radius - (d.dot(d) - along * along);
    (along > 0.0 && inside >= 0.0).then(|| (along - inside.sqrt()).max(0.0))
}

/// The distance to the outer wall, from inside the room.
pub fn hit_wall(from: Vec2, dir: Vec2, size: Vec2) -> f64 {
    let one = |o: f64, d: f64, s: f64| {
        if d.abs() < 1e-12 {
            f64::MAX
        } else {
            ((if d > 0.0 { s } else { 0.0 }) - o) / d
        }
    };
    one(from.x, dir.x, size.x).min(one(from.y, dir.y, size.y)).max(0.0)
}

/// Exact distances along floor directions, up to the scanner's range.
pub fn distances(
    from: Vec2,
    angles: &[f64],
    size: Vec2,
    boxes: &[Rect],
    people: &[(Vec2, f64)],
) -> Vec<f64> {
    let boxes: Vec<&Rect> = boxes.iter().filter(|b| b.distance(from) < SCAN_RANGE).collect();
    angles
        .iter()
        .map(|a| {
            let dir = Vec2::from_angle(*a);
            let mut d = hit_wall(from, dir, size).min(SCAN_RANGE);
            for b in &boxes {
                d = b.hit(from, dir).map_or(d, |h| d.min(h));
            }
            for (p, r) in people {
                d = hit_circle(from, dir, *p, *r).map_or(d, |h| d.min(h));
            }
            d
        })
        .collect()
}
