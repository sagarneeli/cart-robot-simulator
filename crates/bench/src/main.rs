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
        _ => eprintln!("usage: bench walks | bench run [--set tuning|final|commands] [--driver NAME] [--out FILE]"),
    }
}
