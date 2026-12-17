use sim::catalog::catalog;
use sim::math::{vec2, Rect, Vec2};
use sim::store::{generate, Crowd, Store, StoreSpec, Style};
use std::collections::HashSet;

const STYLES: [Style; 3] = [Style::Market, Style::Corner, Style::Warehouse];

fn store(seed: u64, style: Style) -> Store {
    generate(&StoreSpec { seed, style, crowd: Crowd::Empty })
}

/// Which 10 cm cells a round body can reach from the entrance.
fn reachable(s: &Store, radius: f64) -> impl Fn(Vec2) -> bool {
    let (w, h) = ((s.size.x * 10.0) as usize, (s.size.y * 10.0) as usize);
    let free = |x: usize, y: usize| {
        let p = vec2(x as f64 / 10.0, y as f64 / 10.0);
        let inside = Rect { min: vec2(radius, radius), max: s.size - vec2(radius, radius) };
        inside.distance(p) < 1e-9
            && s.shelves.iter().chain(&s.checkouts).all(|r| r.distance(p) >= radius)
    };
    let cell = |p: Vec2| ((p.x * 10.0).round() as usize, (p.y * 10.0).round() as usize);
    let mut seen = vec![false; (w + 1) * (h + 1)];
    let mut todo = vec![cell(s.entrance)];
    while let Some((x, y)) = todo.pop() {
        if x > w || y > h || seen[y * (w + 1) + x] || !free(x, y) {
            continue;
        }
        seen[y * (w + 1) + x] = true;
        todo.extend([(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))]);
    }
    move |p| {
        let (x, y) = ((p.x * 10.0).round() as usize, (p.y * 10.0).round() as usize);
        seen[y * (w + 1) + x]
    }
}

#[test]
fn every_place_is_reachable() {
    for style in STYLES {
        for seed in 0..500 {
            let s = store(seed, style);
            let ok = reachable(&s, 0.45);
            for slot in &s.slots {
                assert!(
                    ok(slot.stand),
                    "{style:?} {seed}: product {} at {:?}",
                    slot.product,
                    slot.stand
                );
            }
        }
    }
}

#[test]
fn aisles_fit_the_cart() {
    for style in STYLES {
        for seed in 0..500 {
            let s = store(seed, style);
            let mut all: Vec<Rect> = s.shelves.iter().chain(&s.checkouts).copied().collect();
            // The outer walls.
            all.extend([
                Rect::new(-1.0, 0.0, 1.0, s.size.y),
                Rect::new(s.size.x, 0.0, 1.0, s.size.y),
                Rect::new(0.0, -1.0, s.size.x, 1.0),
                Rect::new(0.0, s.size.y, s.size.x, 1.0),
            ]);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let gx = (b.min.x - a.max.x).max(a.min.x - b.max.x);
                    let gy = (b.min.y - a.max.y).max(a.min.y - b.max.y);
                    assert!(gx.max(gy) > -1e-9, "{style:?} {seed}: {a:?} overlaps {b:?}");
                    // Facing each other: touching, or far enough apart for a cart.
                    let gap = gx.max(gy);
                    let facing = gx.min(gy) < -1e-9;
                    assert!(
                        !facing || gap < 1e-9 || gap >= 1.8 - 1e-9,
                        "{style:?} {seed}: {gap:.2} m between {a:?} and {b:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn seeds_give_different_floor_plans() {
    for style in STYLES {
        let plans: HashSet<String> =
            (0..500).map(|n| format!("{:.2?}", store(n, style).shelves)).collect();
        assert!(plans.len() >= 450, "{style:?}: {}", plans.len());
    }
}

#[test]
fn same_seed_same_store() {
    assert_eq!(store(7, Style::Market), store(7, Style::Market));
}

#[test]
fn catalog_is_consistent() {
    let c = catalog();
    let ids: HashSet<&str> = c.products.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids.len(), c.products.len(), "product names are unique");
    assert!((140..=160).contains(&ids.len()), "{}", ids.len());
    assert_eq!(c.recipes.len(), 25);
    let departments: HashSet<&str> = c.departments.iter().map(|d| d.id.as_str()).collect();
    for p in &c.products {
        assert!(departments.contains(p.department.as_str()), "{}", p.id);
    }
    for r in &c.recipes {
        for item in &r.items {
            assert!(ids.contains(item.as_str()), "{} needs {item}", r.id);
        }
    }
    let names: Vec<&String> = c.recipes.iter().flat_map(|r| &r.aliases).collect();
    assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len(), "a name means one recipe");
    for style in STYLES {
        for seed in 0..50 {
            let found: HashSet<u16> = store(seed, style).slots.iter().map(|s| s.product).collect();
            assert_eq!(found.len(), c.products.len(), "{style:?} {seed}");
        }
    }
}
