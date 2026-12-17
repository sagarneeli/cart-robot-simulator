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

/// Somebody shopping: shelf to shelf, with stops, sharp turns and changes of mind.
pub fn scripted_walk(seed: u64, crowd: Crowd, hard: bool) -> Walk {
    let mut rng = Rng::new(seed, 2);
    let style = [Style::Market, Style::Corner, Style::Warehouse][rng.below(3)];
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
