//! Shoppers: how they look, and how the crowd walks.

use crate::cart::{Cart, BODY};
use crate::math::{vec2, wrap, Rect, Rng, Vec2};
use crate::store::Store;
use sense::grid::Grid;

/// The radius of a person, in meters.
pub const PERSON: f64 = 0.25;
pub const FASTEST: f64 = 1.9;

/// Colors run from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looks {
    pub hair: [f32; 3],
    pub top: [f32; 3],
    pub trousers: [f32; 3],
    pub shoes: [f32; 3],
    pub height: f64,
}

const HAIR: [[f32; 3]; 5] =
    [[0.1, 0.08, 0.07], [0.3, 0.18, 0.1], [0.55, 0.38, 0.2], [0.78, 0.66, 0.42], [0.6, 0.6, 0.62]];
const TOPS: [[f32; 3]; 9] = [
    [0.85, 0.2, 0.18],
    [0.93, 0.52, 0.13],
    [0.95, 0.8, 0.2],
    [0.25, 0.62, 0.3],
    [0.12, 0.6, 0.62],
    [0.2, 0.4, 0.85],
    [0.5, 0.28, 0.75],
    [0.9, 0.4, 0.62],
    [0.14, 0.22, 0.42],
];
const TROUSERS: [[f32; 3]; 5] =
    [[0.16, 0.2, 0.32], [0.12, 0.12, 0.13], [0.6, 0.52, 0.4], [0.36, 0.38, 0.4], [0.3, 0.45, 0.6]];
const SHOES: [[f32; 3]; 4] =
    [[0.9, 0.9, 0.88], [0.1, 0.1, 0.1], [0.45, 0.28, 0.16], [0.7, 0.2, 0.2]];

impl Looks {
    pub fn random(rng: &mut Rng) -> Looks {
        Looks {
            hair: HAIR[rng.below(HAIR.len())],
            top: TOPS[rng.below(TOPS.len())],
            trousers: TROUSERS[rng.below(TROUSERS.len())],
            shoes: SHOES[rng.below(SHOES.len())],
            height: rng.range(1.55, 1.9),
        }
    }

    pub fn colors(&self) -> [f32; 12] {
        let mut all = [0.0; 12];
        for (i, part) in [self.hair, self.top, self.trousers, self.shoes].iter().enumerate() {
            all[i * 3..i * 3 + 3].copy_from_slice(part);
        }
        all
    }
}

#[derive(Clone, Debug)]
pub struct Person {
    pub position: Vec2,
    pub heading: f64,
    pub velocity: Vec2,
    pub looks: Looks,
    pace: f64,
    /// Corners still to walk to, the next one last.
    route: Vec<Vec2>,
    pause: f64,
    /// Where this person was when last seen getting somewhere, and how long ago.
    stuck: (Vec2, f64),
}

impl Person {
    pub fn new(position: Vec2, heading: f64, looks: Looks, pace: f64) -> Person {
        let stuck = (position, 0.0);
        let (velocity, route) = (Vec2::default(), Vec::new());
        Person { position, heading, velocity, looks, pace, route, pause: 0.0, stuck }
    }

    /// Walks at a velocity. Returns whether the cart was in the way.
    pub fn walk(&mut self, velocity: Vec2, dt: f64, store: &Store, cart: &Cart) -> bool {
        let (to, touched) = slide(self.position, velocity * dt, store, cart);
        self.velocity = (to - self.position) * (1.0 / dt);
        self.position = to;
        if self.velocity.length() > 0.1 {
            let turn = wrap(self.velocity.angle() - self.heading);
            self.heading = wrap(self.heading + turn.clamp(-8.0 * dt, 8.0 * dt));
        }
        touched
    }
}

/// Moves a person, sliding along shelves, walls and the cart.
fn slide(from: Vec2, by: Vec2, store: &Store, cart: &Cart) -> (Vec2, bool) {
    let solid = || store.shelves.iter().chain(&store.checkouts);
    let clear_of_shelves = |mut p: Vec2| {
        for r in solid() {
            let n = r.nearest(p);
            let d = (p - n).length();
            if d < PERSON && d > 1e-9 {
                p = n + (p - n) * (PERSON / d);
            }
        }
        let low = vec2(PERSON, PERSON);
        Rect { min: low, max: store.size - low }.nearest(p)
    };
    let mut p = clear_of_shelves(from + by);
    let local = cart.pose.to_cart(p);
    let edge = BODY.nearest(local);
    let d = (local - edge).length();
    let touched = d < PERSON;
    if touched && d > 1e-9 {
        p = clear_of_shelves(cart.pose.to_floor(edge + (local - edge) * (PERSON / d)));
    }
    if touched && d <= 1e-9 || solid().any(|r| r.distance(p) < PERSON - 1e-7) {
        return (from, touched);
    }
    (p, touched)
}

/// Bends a velocity around something `gap` meters away in the direction `-away`.
/// `left` forces a side, and otherwise the walker picks one.
fn bend(velocity: Vec2, away: Vec2, gap: f64, notice: f64, left: Option<bool>) -> Vec2 {
    let toward = -velocity.dot(away);
    if gap >= notice || toward <= 0.0 {
        return velocity;
    }
    // The last 10 cm are never given up.
    let close = 1.0 - ((gap - 0.1) / (notice - 0.1)).max(0.0);
    let side = vec2(-away.y, away.x);
    // Keep to the side already chosen, and otherwise to the right.
    let sign = if left.unwrap_or(velocity.dot(side) > 0.05) { 1.0 } else { -1.0 };
    velocity + away * (toward * close) + side * (sign * toward * close)
}

pub fn around_cart(position: Vec2, velocity: Vec2, cart: &Cart, store: &Store) -> Vec2 {
    let near = cart.pose.to_floor(BODY.nearest(cart.pose.to_cart(position)));
    let away = (position - near).unit();
    let gap = (position - near).length() - PERSON;
    if gap > 0.6 {
        return velocity;
    }
    // Pass where there is more room between the cart and the shelves.
    let side = vec2(-away.y, away.x) * (BODY.max.y + PERSON);
    let room = |p: Vec2| {
        let wall = p.x.min(p.y).min(store.size.x - p.x).min(store.size.y - p.y);
        store.shelves.iter().chain(&store.checkouts).map(|r| r.distance(p)).fold(wall, f64::min)
    };
    let middle = cart.pose.position();
    let (left, right) = (room(middle + side), room(middle - side));
    let choice = ((left - right).abs() > 0.1).then_some(left > right);
    bend(velocity, away, gap, 0.6, choice)
}

pub struct CrowdRules<'a> {
    pub store: &'a Store,
    pub ways: &'a Grid,
    pub cart: &'a Cart,
    pub dt: f64,
}

/// Moves everyone except the shopper. Returns whether anybody walked into the cart.
pub fn move_crowd(crowd: &mut [Person], shopper: Vec2, c: &CrowdRules, rng: &mut Rng) -> bool {
    let places: Vec<Vec2> = crowd.iter().map(|p| p.position).collect();
    let mut touched = false;
    for (i, person) in crowd.iter_mut().enumerate() {
        let here = person.position;
        person.stuck.1 += c.dt;
        if (here - person.stuck.0).length() > 0.3 || person.pause > 0.0 {
            person.stuck = (here, 0.0);
        }
        if person.stuck.1 > 3.0 {
            person.stuck.1 = 0.0;
            person.route.clear();
        }
        let mut wanted = Vec2::default();
        if person.pause > 0.0 {
            person.pause -= c.dt;
        } else if let Some(next) = person.route.last().copied() {
            wanted = (next - here).unit() * person.pace;
            // Somebody heading for a spot the cart has taken stops nearby instead.
            let taken = BODY.distance(c.cart.pose.to_cart(next)) < 2.0 * PERSON
                && BODY.distance(c.cart.pose.to_cart(here)) < 3.0 * PERSON;
            if (next - here).length() < 0.25 || taken {
                person.route.pop();
                if person.route.is_empty() {
                    person.pause = rng.range(2.0, 8.0);
                }
            }
        } else {
            let goal = c.store.slots[rng.below(c.store.slots.len())].stand;
            person.route = way(c.ways, here, goal);
            person.route.reverse();
        }
        for (j, other) in places.iter().enumerate() {
            let d = here - *other;
            if i != j && d.length() < 2.0 {
                wanted = bend(wanted, d.unit(), d.length() - 2.0 * PERSON, 0.7, None);
            }
        }
        let d = here - shopper;
        wanted = bend(wanted, d.unit(), d.length() - 2.0 * PERSON, 0.9, None);
        wanted = around_cart(here, wanted, c.cart, c.store).at_most(person.pace);
        let velocity = person.velocity + (wanted - person.velocity).at_most(3.0 * c.dt);
        touched |= person.walk(velocity, c.dt, c.store, c.cart);
    }
    touched
}

/// Corners from one place to another, without the first.
pub fn way(ways: &Grid, from: Vec2, to: Vec2) -> Vec<Vec2> {
    ways.search(from, to, true).map_or_else(Vec::new, |f| ways.shorten(&f.path).split_off(1))
}
