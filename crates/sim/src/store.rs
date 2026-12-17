//! Builds a different grocery store for every seed.

use crate::catalog::catalog;
use crate::math::{vec2, Rect, Rng, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Market,
    Corner,
    Warehouse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crowd {
    Empty,
    Normal,
    Busy,
}

#[derive(Clone, Copy, Debug)]
pub struct StoreSpec {
    pub seed: u64,
    pub style: Style,
    pub crowd: Crowd,
}

/// Where a shopper stands to pick a product.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub product: u16,
    pub aisle: u8,
    pub stand: Vec2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub size: Vec2,
    pub shelves: Vec<Rect>,
    pub checkouts: Vec<Rect>,
    pub slots: Vec<Slot>,
    pub entrance: Vec2,
}

const SIZE: Vec2 = vec2(24.0, 18.0);
/// The narrowest gap anywhere. The cart is 0.7 m wide and people need to pass.
const AISLE: f64 = 1.8;
/// Shelves start here, leaving room for the checkouts.
const FRONT: f64 = 4.8;
/// How far from a shelf a shopper stands.
const REACH: f64 = 0.6;

/// How one style fills the floor.
struct Shape {
    /// Shelves run from front to back, or else from side to side.
    lengthwise: bool,
    rows: usize,
    thickness: f64,
    crossing: bool,
}

pub fn generate(spec: &StoreSpec) -> Store {
    let mut rng = Rng::new(spec.seed, 1);
    let shape = match spec.style {
        Style::Market => Shape {
            lengthwise: true,
            rows: 6 + rng.below(2),
            thickness: 0.9,
            crossing: rng.chance(0.7),
        },
        Style::Corner => {
            Shape { lengthwise: false, rows: 4 + rng.below(2), thickness: 0.8, crossing: true }
        }
        Style::Warehouse => Shape {
            lengthwise: true,
            rows: 4 + rng.below(2),
            thickness: 1.2,
            crossing: rng.chance(0.5),
        },
    };
    // "Across" counts rows and "along" follows a shelf.
    let place = |along: f64, across: f64, length: f64, thickness: f64| {
        if shape.lengthwise {
            Rect::new(across, along, thickness, length)
        } else {
            Rect::new(along, across, length, thickness)
        }
    };
    let (first, last) = if shape.lengthwise {
        (FRONT, SIZE.y - AISLE - 0.1)
    } else {
        (AISLE + 0.1, SIZE.x - AISLE - 0.1)
    };
    let crossing = shape.crossing.then(|| {
        let middle = first + (last - first) * rng.range(0.35, 0.65);
        let half = rng.range(1.9, 2.4) / 2.0;
        (middle - half, middle + half)
    });

    let mut shelves = Vec::new();
    // Each face is (aisle, start, across, length), where shoppers stand.
    let mut faces: Vec<(u8, f64, f64, f64)> = Vec::new();
    for (row, across) in rows(&shape, &mut rng).into_iter().enumerate() {
        let start = first + rng.range(0.0, 1.0);
        let end = last - rng.range(0.0, 1.0);
        let pieces = match crossing {
            Some((a, b)) => vec![(start, a), (b, end)],
            None => vec![(start, end)],
        };
        for (a, b) in pieces {
            shelves.push(place(a, across, b - a, shape.thickness));
            faces.push((row as u8 + 1, a, across - REACH, b - a));
            faces.push((row as u8 + 2, a, across + shape.thickness + REACH, b - a));
        }
        // A display against the shelf's end, where there is room for one.
        let inset = shape.thickness * 0.15;
        let width = shape.thickness - 2.0 * inset;
        if start - first > 0.5 {
            shelves.push(place(start - 0.5, across + inset, 0.5, width));
        }
        if last - end > 0.5 {
            shelves.push(place(end, across + inset, 0.5, width));
        }
    }

    let till = rng.range(8.5, 11.0);
    let checkouts = (0..3).map(|i| Rect::new(till + 3.0 * i as f64, 1.9, 0.9, 1.0)).collect();
    let entrance = vec2(rng.range(2.0, 5.0), 1.2);
    let slots = stock(faces, &shape, &mut rng);
    Store { size: SIZE, shelves, checkouts, slots, entrance }
}

/// Where each row starts. Spare width is shared out unevenly.
fn rows(shape: &Shape, rng: &mut Rng) -> Vec<f64> {
    let n = shape.rows;
    let (from, to) =
        if shape.lengthwise { (AISLE, SIZE.x - AISLE) } else { (FRONT, SIZE.y - AISLE) };
    let spare = (to - from) - n as f64 * shape.thickness - (n - 1) as f64 * AISLE;
    let shares: Vec<f64> = (0..=n).map(|_| rng.range(0.5, 1.5)).collect();
    let total: f64 = shares.iter().sum();
    let mut at = from;
    (0..n)
        .map(|i| {
            at += spare * shares[i] / total;
            let here = at;
            at += shape.thickness + AISLE;
            here
        })
        .collect()
}

/// Spreads every product along the shelves, one department after another.
fn stock(mut faces: Vec<(u8, f64, f64, f64)>, shape: &Shape, rng: &mut Rng) -> Vec<Slot> {
    faces.sort_by_key(|f| f.0);
    let catalog = catalog();
    let mut departments: Vec<&str> = catalog.departments.iter().map(|d| d.id.as_str()).collect();
    rng.shuffle(&mut departments);
    let order: Vec<u16> = departments
        .iter()
        .flat_map(|d| {
            let items = catalog.products.iter().enumerate();
            items.filter(move |(_, p)| p.department == *d).map(|(i, _)| i as u16)
        })
        .collect();
    let gap = faces.iter().map(|f| f.3).sum::<f64>() / order.len() as f64;
    let mut left = gap / 2.0;
    let mut face = 0;
    order
        .into_iter()
        .map(|product| {
            while left > faces[face].3 && face + 1 < faces.len() {
                left -= faces[face].3;
                face += 1;
            }
            let (aisle, start, across, _) = faces[face];
            let along = start + left;
            left += gap;
            let stand = if shape.lengthwise { vec2(across, along) } else { vec2(along, across) };
            Slot { product, aisle, stand }
        })
        .collect()
}
