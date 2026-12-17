//! Scripted shoppers for training and scoring.

use crate::math::{Rng, Vec2};
use crate::people::way;
use crate::store::{generate, Crowd, StoreSpec, Style};
use crate::world::{plan_of, STEP};
use sense::grid::Grid;
use sense::Command;

/// How many positions a 90-second walk has.
pub const WALK_STEPS: usize = 4_500;

#[derive(Clone, Debug)]
pub struct Walk {
    pub spec: StoreSpec,
    pub hard: bool,
    pub command: Command,
    /// Where the shopper wants to be, 50 times a second.
    pub path: Vec<Vec2>,
}

/// Which walks a floor plan may be used for. Splitting by floor plan, not by
/// seed, means no store is seen in training and then again in a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Training,
    Tuning,
    Final,
}

/// The style of store a walk's seed picks.
fn style_of(seed: u64) -> Style {
    [Style::Market, Style::Corner, Style::Warehouse][Rng::new(seed, 2).below(3)]
}

/// A fingerprint of the floor plan a walk's seed gives.
pub fn plan_hash(seed: u64) -> u64 {
    let store = generate(&StoreSpec { seed, style: style_of(seed), crowd: Crowd::Empty });
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let rects = store.shelves.iter().chain(&store.checkouts);
    for v in rects.flat_map(|r| [r.min.x, r.min.y, r.max.x, r.max.y]) {
        h = (h ^ v.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn set_of(seed: u64) -> Set {
    match plan_hash(seed) % 10 {
        8 => Set::Tuning,
        9 => Set::Final,
        _ => Set::Training,
    }
}

/// Seeds whose floor plans are only for training.
pub fn training_seeds() -> impl Iterator<Item = u64> {
    (1..).filter(|s| set_of(*s) == Set::Training)
}

/// Somebody shopping: shelf to shelf, with stops, sharp turns and changes of mind.
pub fn scripted_walk(seed: u64, crowd: Crowd, hard: bool) -> Walk {
    let mut rng = Rng::new(seed, 2);
    let style = [Style::Market, Style::Corner, Style::Warehouse][rng.below(3)];
    debug_assert_eq!(style, style_of(seed));
    let spec = StoreSpec { seed, style, crowd };
    let store = generate(&spec);
    let ways = Grid::new(&plan_of(&store), 0.45, 0.2);
    let mut path = Vec::with_capacity(WALK_STEPS);
    let (mut here, mut velocity) = (store.entrance, Vec2::default());
    let mut pause = 1.0;
    let mut pace: f64 = 0.0;
    let mut route: Vec<Vec2> = Vec::new();
    while path.len() < WALK_STEPS {
        path.push(here);
        let mut wanted = Vec2::default();
        if pause > 0.0 {
            pause -= STEP;
        } else if let Some(next) = route.first().copied() {
            let left = (next - here).length();
            // Slow down only for the last corner, where the shopper stops.
            let speed = if route.len() == 1 { pace.min(left * 2.0 + 0.1) } else { pace };
            wanted = (next - here).unit() * speed;
            if left < if route.len() == 1 { 0.08 } else { 0.3 } {
                route.remove(0);
                if route.is_empty() {
                    pause = rng.range(1.0, if hard { 3.0 } else { 6.0 });
                }
            }
        } else {
            pace = if hard { rng.range(1.0, 1.5) } else { rng.range(0.6, 1.3) };
            let goal = store.slots[rng.below(store.slots.len())].stand;
            route = way(&ways, here, goal);
            if rng.chance(if hard { 0.35 } else { 0.2 }) && !route.is_empty() {
                // Changes their mind halfway and comes back.
                let half = route[0] * 0.5 + here * 0.5;
                route = vec![half, here];
            }
        }
        velocity = velocity + (wanted - velocity).at_most(3.0 * STEP);
        here = here + velocity * STEP;
    }
    Walk { spec, hard, command: Command::Follow, path }
}
