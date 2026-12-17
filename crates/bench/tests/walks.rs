use bench::{load, Entry};
use sim::walk::{set_of, training_seeds, Set};
use std::collections::HashSet;

fn plans(entries: &[Entry]) -> HashSet<u64> {
    entries.iter().map(|e| sim::walk::plan_hash(e.seed)).collect()
}

#[test]
fn walk_sets_do_not_overlap() {
    let (tuning, last, commands) = (load("tuning"), load("final"), load("commands"));
    let training: HashSet<u64> = training_seeds().take(3_000).map(sim::walk::plan_hash).collect();
    let sets = [plans(&tuning), plans(&last), plans(&commands)];
    for (i, a) in sets.iter().enumerate() {
        assert!(a.is_disjoint(&training), "set {i} shares a floor plan with training");
        for b in &sets[i + 1..] {
            assert!(a.is_disjoint(b) || std::ptr::eq(a, b), "two sets share a floor plan");
        }
    }
    assert!(tuning.iter().all(|e| set_of(e.seed) == Set::Tuning));
    assert!(last.iter().chain(&commands).all(|e| set_of(e.seed) == Set::Final));
    assert!(training_seeds().take(500).all(|s| set_of(s) == Set::Training));
}

#[test]
fn walk_sets_have_the_right_shape() {
    for (name, each) in [("final", 100), ("tuning", 50)] {
        let walks = load(name);
        for crowd in ["empty", "normal", "busy"] {
            let these: Vec<&Entry> = walks.iter().filter(|e| e.crowd == crowd).collect();
            assert_eq!(these.len(), each, "{name} {crowd}");
            assert_eq!(these.iter().filter(|e| e.hard).count(), each / 5, "{name} {crowd} hard");
            assert!(these.iter().all(|e| e.command == "follow"));
        }
    }
    let commands = load("commands");
    for command in ["wait", "closer", "back", "left", "right"] {
        assert_eq!(commands.iter().filter(|e| e.command == command).count(), 20, "{command}");
    }
    assert_eq!(commands.len(), 100);
}
