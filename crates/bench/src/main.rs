//! `bench walks` writes the walk files; `bench run --set tuning --driver astar`
//! scores a driver on one of them.

use bench::{load, make_sets, play, summarize, table, walks_dir};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    match args.first().map(String::as_str) {
        Some("walks") => {
            for file in make_sets() {
                let path = walks_dir().join(format!("{}.json", file.set));
                let text = serde_json::to_string_pretty(&file).expect("json") + "\n";
                std::fs::write(&path, text).expect("writable walks folder");
                println!("{}: {} walks", path.display(), file.walks.len());
            }
        }
        Some("hashes") => {
            // Fingerprints after every second for the first 30 tuning walks.
            let entries: Vec<_> = load("tuning").into_iter().take(30).collect();
            let mut all = serde_json::Map::new();
            for name in ["bug2", "dijkstra", "astar"] {
                let runs: Vec<Vec<String>> = entries
                    .iter()
                    .map(|e| bench::trace(e, name).into_iter().map(|h| h.to_string()).collect())
                    .collect();
                all.insert(name.into(), serde_json::json!(runs));
            }
            let json = serde_json::json!({ "walks": entries, "hashes": all });
            println!("{}", serde_json::to_string(&json).expect("json"));
        }
        Some("run") => {
            let set = flag("--set").unwrap_or_else(|| "tuning".into());
            let names = flag("--driver").map_or(vec!["bug2".into(), "dijkstra".into(), "astar".into()], |d| vec![d]);
            let entries = load(&set);
            for name in names {
                let start = Instant::now();
                let played = play(&entries, &name);
                let rows = summarize(&played);
                println!("{}", table(&format!("{name} on {set} walks"), &rows));
                println!("({} walks in {:.0} s)\n", played.len(), start.elapsed().as_secs_f64());
                if let Some(out) = flag("--out") {
                    let path = out.replace("{driver}", &name);
                    let json = serde_json::json!({ "set": set, "driver": name, "summary": rows, "walks": played });
                    std::fs::write(&path, serde_json::to_string_pretty(&json).expect("json")).expect("writable");
                }
            }
        }
        Some("results") => {
            // The published results: every classic driver on the final walks.
            // ponytail: the learned driver joins this file once it is trained.
            let entries = load("final");
            let drivers: Vec<_> = ["astar", "dijkstra", "bug2"]
                .into_iter()
                .map(|name| {
                    let played = play(&entries, name);
                    let walks: Vec<_> = played
                        .iter()
                        .map(|p| serde_json::json!({ "seed": p.entry.seed, "crowd": p.entry.crowd, "hard": p.entry.hard, "near": p.score.near, "lost": p.score.lost, "contacts": p.score.contacts, "safety_stops": p.score.safety_stops, "wrong_person_seconds": p.score.wrong_person_seconds }))
                        .collect();
                    serde_json::json!({ "driver": name, "summary": summarize(&played), "walks": walks })
                })
                .collect();
            let json = serde_json::json!({ "set": "final", "learned": "training", "drivers": drivers });
            let path = walks_dir().join("results.json");
            std::fs::write(&path, serde_json::to_string(&json).expect("json") + "\n").expect("writable walks folder");
            println!("{}", path.display());
        }
        _ => eprintln!("usage: bench walks | bench results | bench run [--set tuning|final|commands] [--driver NAME] [--out FILE]"),
    }
}
