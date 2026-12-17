//! Draws the small color picture the cart's camera sees.

use crate::math::Vec2;
use crate::people::{Person, PERSON};
use crate::scan::{hit_box, hit_circle, hit_wall};
use crate::store::Store;
use sense::{Pose, PICTURE_HEIGHT, PICTURE_WIDTH, VIEW_ANGLE};

/// Camera, shelf, checkout and wall heights in meters.
const EYE: f64 = 1.0;
const SHELF: f64 = 2.0;
const CHECKOUT: f64 = 0.95;
const WALL: f64 = 3.5;

const WALL_COLOR: [f32; 3] = [0.8, 0.8, 0.78];
const CHECKOUT_COLOR: [f32; 3] = [0.35, 0.37, 0.4];
const CEILING: [f32; 3] = [0.93, 0.93, 0.92];
const FLOOR: [f32; 3] = [0.68, 0.67, 0.65];
/// Shelf boards and the rows of goods between them.
const SHELF_COLORS: [[f32; 3]; 4] =
    [[0.62, 0.58, 0.52], [0.52, 0.5, 0.47], [0.66, 0.6, 0.55], [0.46, 0.45, 0.44]];

enum Thing<'a> {
    Person(&'a Person),
    Checkout,
}

pub fn picture(pose: &Pose, store: &Store, people: &[&Person]) -> Vec<u8> {
    let (from, ahead) = (pose.mount(), pose.facing());
    let left = Vec2 { x: -ahead.y, y: ahead.x };
    let focal = PICTURE_WIDTH as f64 / 2.0 / libm::tan(VIEW_ANGLE / 2.0);
    let middle = PICTURE_HEIGHT as f64 / 2.0;
    let mut image = vec![0u8; PICTURE_WIDTH * PICTURE_HEIGHT * 3];
    for x in 0..PICTURE_WIDTH {
        // Depth is measured straight ahead, so each ray advances one meter of it.
        let ray = ahead + left * ((PICTURE_WIDTH as f64 / 2.0 - x as f64 - 0.5) / focal);
        let length = ray.length();
        let dir = ray * (1.0 / length);
        let mut fill = |low: f64, high: f64, depth: f64, color: [f32; 3]| {
            let row = |h: f64| (middle - focal * (h - EYE) / depth).clamp(0.0, middle * 2.0);
            let shade = 255.0 / (1.0 + 0.05 * depth as f32);
            for y in row(high).round() as usize..row(low).round() as usize {
                let at = (y * PICTURE_WIDTH + x) * 3;
                for k in 0..3 {
                    image[at + k] = (color[k] * shade) as u8;
                }
            }
        };
        let shelf = store.shelves.iter().filter_map(|r| hit_box(from, dir, r)).reduce(f64::min);
        let wall = hit_wall(from, dir, store.size) / length;
        let back = shelf.map_or(wall, |d| d / length).max(0.05);
        fill(EYE, WALL * 9.0, 0.5, CEILING);
        fill(-WALL * 9.0, EYE, 2.0, FLOOR);
        fill(0.0, WALL, wall.max(0.05), WALL_COLOR);
        if shelf.is_some_and(|d| d / length < wall) {
            let spot = from + ray * back;
            let along = ((spot.x + spot.y) * 1.5).floor() as usize;
            for board in 0..4 {
                let low = SHELF * board as f64 / 4.0;
                fill(low, low + SHELF / 4.0, back, SHELF_COLORS[(board * 3 + along) % 4]);
            }
        }
        let mut things: Vec<(f64, Thing)> = Vec::new();
        for p in people {
            if let Some(d) = hit_circle(from, dir, p.position, PERSON) {
                things.push((d / length, Thing::Person(p)));
            }
        }
        for r in &store.checkouts {
            if let Some(d) = hit_box(from, dir, r) {
                things.push((d / length, Thing::Checkout));
            }
        }
        things.retain(|t| t.0 < back);
        things.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (depth, thing) in things {
            let depth = depth.max(0.05);
            match thing {
                Thing::Checkout => fill(0.0, CHECKOUT, depth, CHECKOUT_COLOR),
                Thing::Person(p) => {
                    let (l, h) = (p.looks, p.looks.height);
                    fill(0.0, h * 0.06, depth, l.shoes);
                    fill(h * 0.06, h * 0.48, depth, l.trousers);
                    fill(h * 0.48, h * 0.88, depth, l.top);
                    fill(h * 0.88, h, depth, l.hair);
                }
            }
        }
    }
    image
}
