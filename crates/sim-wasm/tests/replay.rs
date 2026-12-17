use sim_wasm::Sim;

fn shopper(sim: &Sim) -> (f32, f32) {
    let v = sim.view();
    (v[4], v[5])
}

/// A demo walk the visitor then takes over, recorded and replayed with each driver.
#[test]
fn replays_give_every_driver_the_same_shopper_path() {
    let entry = r#"{"seed":7,"crowd":"normal","hard":false,"command":"follow"}"#;
    let mut sim = Sim::from_walk(entry, "astar").unwrap_or_else(|_| panic!("walk"));
    let mut original = Vec::new();
    for _ in 0..300 {
        sim.advance(1);
        original.push(shopper(&sim));
    }
    for i in 0..300 {
        let turn = if i < 150 { 0.3 } else { -0.3 };
        sim.step(1.2, turn);
        original.push(shopper(&sim));
    }
    let walk = sim.record();

    let mut paths = Vec::new();
    for driver in ["astar", "dijkstra", "bug2"] {
        let mut r = Sim::replay(&walk, driver).unwrap_or_else(|_| panic!("replay"));
        assert_eq!(r.remaining(), 600, "{driver}: every step is recorded");
        let mut path = Vec::new();
        while r.remaining() > 0 {
            r.play_recorded(1);
            path.push(shopper(&r));
        }
        paths.push(path);
    }
    assert_eq!(paths[0], paths[1], "dijkstra saw a different shopper");
    assert_eq!(paths[0], paths[2], "bug2 saw a different shopper");
    // The replay follows the visitor's own walk closely.
    let far = paths[0]
        .iter()
        .zip(&original)
        .map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1))
        .fold(0.0, f32::max);
    assert!(far < 0.05, "replay strayed {far} m from the walk");
}
