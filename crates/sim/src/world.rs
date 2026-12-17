//! One running store: the shopper, the crowd and the cart.

use crate::camera::picture;
use crate::cart::{inside_room, touches, touches_person, Cart};
use crate::detect::people_seen;
use crate::math::{wrap, Rng, Vec2};
use crate::people::{around_cart, move_crowd, way, CrowdRules, Looks, Person, FASTEST, PERSON};
use crate::scan::distances;
use crate::store::{generate, Crowd, Store, StoreSpec};
use sense::grid::Grid;
use sense::{ray_angle, Command, Drive, FloorPlan, Observation, Pose, RAYS, SCAN_RANGE};

/// Seconds in one step.
pub const STEP: f64 = 0.02;
/// Faster than a visitor can walk, so a follower can still catch up.
const VISITOR: f64 = 1.6;

/// What really happened. For drawing and scoring, never for drivers.
#[derive(Clone, Debug)]
pub struct Truth {
    pub tick: u32,
    pub shopper: Person,
    pub people: Vec<Person>,
    pub cart: Pose,
    pub cart_speed: f64,
    /// The moving cart touched a person or a shelf in this step.
    pub contact: bool,
    /// Somebody walked into the standing cart in this step.
    pub bumped: bool,
}

pub struct World {
    store: Store,
    plan: FloorPlan,
    ways: Grid,
    shopper: Person,
    crowd: Vec<Person>,
    cart: Cart,
    odometry: Pose,
    /// Wheel errors: distance, turning, and pulling to one side.
    wheels: [f64; 3],
    crowd_rng: Rng,
    sensor_rng: Rng,
    tick: u32,
    contact: bool,
    bumped: bool,
}

pub fn plan_of(store: &Store) -> FloorPlan {
    let shelves = store.shelves.iter().chain(&store.checkouts).copied().collect();
    FloorPlan { size: store.size, shelves }
}

impl World {
    pub fn new(spec: StoreSpec) -> World {
        World::in_store(generate(&spec), &spec)
    }

    /// Opens any store, such as a small one made for a test.
    pub fn in_store(store: Store, spec: &StoreSpec) -> World {
        let plan = plan_of(&store);
        let ways = Grid::new(&plan, 0.4, 0.2);
        let mut rng = Rng::new(spec.seed, 3);
        let shopper = Person::new(store.entrance, 0.0, Looks::random(&mut rng), 1.0);
        let count = match spec.crowd {
            Crowd::Empty => 0,
            Crowd::Normal => 8,
            Crowd::Busy => 18,
        };
        let mut crowd: Vec<Person> = Vec::new();
        while crowd.len() < count {
            let at = store.slots[rng.below(store.slots.len())].stand;
            if crowd.iter().any(|p| (p.position - at).length() < 1.0) {
                continue;
            }
            let mut looks = Looks::random(&mut rng);
            if rng.chance(0.2) {
                // Somebody in nearly the same top as the shopper.
                looks.top = shopper.looks.top.map(|c| c + rng.range(-0.06, 0.06) as f32);
            }
            crowd.push(Person::new(at, rng.range(-3.0, 3.0), looks, rng.range(0.6, 1.2)));
        }
        let cart = Cart::new(Pose { x: store.entrance.x - 1.2, y: store.entrance.y, heading: 0.0 });
        let mut sensor_rng = Rng::new(spec.seed, 4);
        let wheels = [0.03, 0.03, 0.02].map(|most| sensor_rng.range(-most, most));
        World {
            store,
            plan,
            ways,
            shopper,
            crowd,
            odometry: cart.pose,
            cart,
            wheels,
            crowd_rng: Rng::new(spec.seed, 5),
            sensor_rng,
            tick: 0,
            contact: false,
            bumped: false,
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn plan(&self) -> FloorPlan {
        self.plan.clone()
    }

    /// Sets a scene up by hand.
    pub fn place(&mut self, cart: Pose, shopper: Vec2) {
        self.cart = Cart::new(cart);
        self.odometry = cart;
        self.shopper.position = shopper;
    }

    /// Moves the shopper by hand, leaving the cart and its wheels alone.
    pub fn move_shopper(&mut self, shopper: Vec2) {
        self.shopper.position = shopper;
    }

    /// Advances 20 ms with the visitor walking at a velocity.
    /// Returns the velocity the shopper was given, for replays.
    pub fn step(&mut self, shopper_velocity: Vec2, drive: Drive) -> Vec2 {
        let v = shopper_velocity.at_most(VISITOR);
        self.advance(v, drive);
        v
    }

    /// Advances 20 ms with the shopper given exactly this velocity, as recorded
    /// by `step` or `step_toward`.
    pub fn step_as_recorded(&mut self, shopper_velocity: Vec2, drive: Drive) {
        self.advance(shopper_velocity, drive);
    }

    /// Advances 20 ms with the shopper keeping to a recorded route. They step
    /// around the cart if it is in the way, and then catch up.
    /// Returns the velocity the shopper was given, for replays.
    pub fn step_toward(&mut self, target: Vec2, drive: Drive) -> Vec2 {
        let here = self.shopper.position;
        let mut to = target;
        if (target - here).length() > 0.8 && !self.ways.clear(here, target) {
            to = way(&self.ways, here, target).first().copied().unwrap_or(target);
        }
        let velocity = ((to - here) * (1.0 / STEP)).at_most(FASTEST);
        let v = around_cart(here, velocity, &self.cart, &self.store);
        self.advance(v, drive);
        v
    }

    fn advance(&mut self, velocity: Vec2, drive: Drive) {
        self.tick += 1;
        self.cart.speed_up(drive, STEP);
        let mut touched = self.shopper.walk(velocity, STEP, &self.store, &self.cart);
        let rules = CrowdRules { store: &self.store, ways: &self.ways, cart: &self.cart, dt: STEP };
        touched |= move_crowd(&mut self.crowd, self.shopper.position, &rules, &mut self.crowd_rng);

        let next = self.cart.next_pose(STEP);
        let mut people = self.crowd.iter().chain(std::iter::once(&self.shopper));
        let blocked = !inside_room(&next, self.store.size)
            || self.plan.shelves.iter().any(|r| touches(&next, r))
            || people.any(|p| touches_person(&next, p.position, PERSON - 1e-6));
        let moving = self.cart.speed.abs() > 0.05;
        self.contact = moving && (blocked || touched);
        self.bumped = !moving && touched;
        if blocked {
            self.cart.speed = 0.0;
            self.cart.turn = 0.0;
        } else {
            self.roll(next);
            self.cart.pose = next;
        }
    }

    /// Adds one step to what the wheels report.
    fn roll(&mut self, next: Pose) {
        let [scale, turn, pull] = self.wheels;
        let moved = self.cart.speed * STEP;
        let turned = wrap(next.heading - self.cart.pose.heading);
        let noise = 0.02 * self.sensor_rng.normal();
        let heading = wrap(self.odometry.heading + turned * (1.0 + turn) + moved * (pull + noise));
        let p = self.odometry.position() + Vec2::from_angle(heading) * (moved * (1.0 + scale));
        self.odometry = Pose { x: p.x, y: p.y, heading };
    }

    pub fn exact_scan(&self) -> Vec<f64> {
        let angles: Vec<f64> = (0..RAYS).map(|i| self.cart.pose.heading + ray_angle(i)).collect();
        let people: Vec<(Vec2, f64)> =
            self.crowd.iter().chain([&self.shopper]).map(|p| (p.position, PERSON)).collect();
        let from = self.cart.pose.mount();
        distances(from, &angles, self.store.size, &self.plan.shelves, &people)
    }

    /// What the cart's sensors report. Call it every fifth step.
    pub fn observe(&mut self, command: Command) -> Observation {
        let exact = self.exact_scan();
        let mut scan = [SCAN_RANGE as f32; RAYS];
        for (seen, d) in scan.iter_mut().zip(exact) {
            let noise = 0.01 * self.sensor_rng.normal();
            if d < SCAN_RANGE && !self.sensor_rng.chance(0.01) {
                *seen = (d + noise).clamp(0.0, SCAN_RANGE) as f32;
            }
        }
        let people: Vec<&Person> = self.crowd.iter().chain([&self.shopper]).collect();
        let pose = self.cart.pose;
        Observation {
            tick: self.tick,
            scan,
            image: picture(&pose, &self.store, &people),
            detections: people_seen(&pose, &self.store, &people, &mut self.sensor_rng),
            odometry: self.odometry,
            command,
        }
    }

    pub fn truth(&self) -> Truth {
        Truth {
            tick: self.tick,
            shopper: self.shopper.clone(),
            people: self.crowd.clone(),
            cart: self.cart.pose,
            cart_speed: self.cart.speed,
            contact: self.contact,
            bumped: self.bumped,
        }
    }

    /// A fingerprint of everything that moves, to compare two runs.
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |v: f64| h = (h ^ v.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
        for p in self.crowd.iter().chain([&self.shopper]) {
            [p.position.x, p.position.y, p.heading].into_iter().for_each(&mut add);
        }
        for pose in [self.cart.pose, self.odometry] {
            [pose.x, pose.y, pose.heading].into_iter().for_each(&mut add);
        }
        add(self.cart.speed);
        h
    }
}
