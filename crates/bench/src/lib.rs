//! Fixed walks and the scores every driver gets on them.

use sense::drivers::driver;
use sense::math::Rng;
use sense::Command;
use serde::{Deserialize, Serialize};
use sim::score::{run, Score};
use sim::store::Crowd;
use sim::walk::{scripted_walk, set_of, Set};
use std::path::PathBuf;

/// One walk in a set. Files keep seeds, not positions: the walk is regenerated.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub seed: u64,
    pub crowd: String,
    pub hard: bool,
    pub command: String,
}

#[derive(Serialize, Deserialize)]
pub struct WalkFile {
    pub set: String,
    pub walks: Vec<Entry>,
}

pub fn walks_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../walks")
}

pub fn load(set: &str) -> Vec<Entry> {
    let path = walks_dir().join(format!("{set}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str::<WalkFile>(&text).expect("a walk file").walks
}

fn crowd(name: &str) -> Crowd {
    match name {
        "empty" => Crowd::Empty,
        "normal" => Crowd::Normal,
        _ => Crowd::Busy,
    }
}

pub fn command(name: &str) -> Command {
    match name {
        "wait" => Command::Wait,
        "closer" => Command::Closer,
        "back" => Command::Back,
        "left" => Command::Left,
        "right" => Command::Right,
        _ => Command::Follow,
    }
}

/// The three walk files. They are made once, checked in, and never changed
/// after tuning starts.
pub fn make_sets() -> [WalkFile; 3] {
    // Seeds from far up the range, away from those the tests use.
    let mut seeds = 1_000_000u64..;
    let mut take = |set: Set| seeds.by_ref().find(|s| set_of(*s) == set).expect("a seed");
    let mut walks = |set: Set, each: usize, commands: &[&str]| -> Vec<Entry> {
        let mut all = Vec::new();
        for command in commands {
            for crowd in ["empty", "normal", "busy"] {
                for i in 0..each {
                    let hard = *command == "follow" && i % 5 == 4;
                    let (crowd, command) = (crowd.to_string(), command.to_string());
                    all.push(Entry { seed: take(set), crowd, hard, command });
                }
            }
        }
        all
    };
    let tuning = walks(Set::Tuning, 50, &["follow"]);
    let last = walks(Set::Final, 100, &["follow"]);
    // Commands are tried in a normal crowd only: 20 walks each.
    let mut commands = Vec::new();
    for command in ["wait", "closer", "back", "left", "right"] {
        for _ in 0..20 {
            let (crowd, command) = ("normal".to_string(), command.to_string());
            commands.push(Entry { seed: take(Set::Final), crowd, hard: false, command });
        }
    }
    let file = |set: &str, walks| WalkFile { set: set.to_string(), walks };
    [file("tuning", tuning), file("final", last), file("commands", commands)]
}

/// Fingerprints of one walk after every second.
pub fn trace(e: &Entry, name: &str) -> Vec<u64> {
    let mut walk = scripted_walk(e.seed, crowd(&e.crowd), e.hard);
    walk.command = command(&e.command);
    sim::score::trace(&walk, driver(name))
}

#[derive(Serialize, Deserialize)]
pub struct Played {
    pub entry: Entry,
    pub score: Score,
}

/// Plays every walk of a set with a built-in driver, on every core.
pub fn play(entries: &[Entry], name: &str) -> Vec<Played> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = entries.len().div_ceil(cores).max(1);
    std::thread::scope(|scope| {
        let jobs: Vec<_> = entries
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    let one = |e: &Entry| {
                        let mut walk = scripted_walk(e.seed, crowd(&e.crowd), e.hard);
                        walk.command = command(&e.command);
                        let score = run(&walk, driver(name));
                        Played { entry: e.clone(), score }
                    };
                    part.iter().map(one).collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().expect("a walk")).collect()
    })
}

/// A mean and its 95% bootstrap range over walks.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Range {
    pub mean: f64,
    pub low: f64,
    pub high: f64,
}

pub fn range(values: &[f64]) -> Range {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let mut rng = Rng::new(7, 7);
    let mut means: Vec<f64> = (0..2_000)
        .map(|_| {
            let sample: Vec<f64> = values.iter().map(|_| values[rng.below(values.len())]).collect();
            mean(&sample)
        })
        .collect();
    means.sort_by(f64::total_cmp);
    let at = |q: f64| means[((means.len() - 1) as f64 * q).round() as usize];
    Range { mean: mean(values), low: at(0.025), high: at(0.975) }
}

#[derive(Serialize, Deserialize)]
pub struct Summary {
    pub group: String,
    pub walks: usize,
    pub near: Range,
    pub lost: Range,
    pub wrong_person_seconds: Range,
    pub contacts: Range,
    pub safety_stops: Range,
}

/// Results by crowd and by ordinary or hard walks, and for all of them.
pub fn summarize(played: &[Played]) -> Vec<Summary> {
    let mut groups: Vec<(String, Vec<&Played>)> = vec![("all".into(), played.iter().collect())];
    for crowd in ["empty", "normal", "busy"] {
        for hard in [false, true] {
            let these: Vec<&Played> =
                played.iter().filter(|p| p.entry.crowd == crowd && p.entry.hard == hard).collect();
            if !these.is_empty() {
                let kind = if hard { "hard" } else { "ordinary" };
                groups.push((format!("{crowd} {kind}"), these));
            }
        }
    }
    let of = |g: &[&Played], f: fn(&Score) -> f64| {
        range(&g.iter().map(|p| f(&p.score)).collect::<Vec<_>>())
    };
    groups
        .into_iter()
        .map(|(group, g)| Summary {
            walks: g.len(),
            near: of(&g, |s| s.near),
            lost: of(&g, |s| s.lost as u8 as f64),
            wrong_person_seconds: of(&g, |s| s.wrong_person_seconds),
            contacts: of(&g, |s| s.contacts as f64),
            safety_stops: of(&g, |s| s.safety_stops as f64),
            group,
        })
        .collect()
}

/// The results as a Markdown table.
pub fn table(name: &str, rows: &[Summary]) -> String {
    let cell = |r: Range, scale: f64, digits: usize| {
        let f = |v: f64| format!("{:.*}", digits, v * scale);
        format!("{} ({}–{})", f(r.mean), f(r.low), f(r.high))
    };
    let mut out = format!("### {name}\n\n| Walks | n | Near (%) | Lost (%) | Wrong person (s) | Contacts | Safety stops |\n|---|---|---|---|---|---|---|\n");
    for r in rows {
        out += &format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            r.group,
            r.walks,
            cell(r.near, 100.0, 1),
            cell(r.lost, 100.0, 1),
            cell(r.wrong_person_seconds, 1.0, 2),
            cell(r.contacts, 1.0, 2),
            cell(r.safety_stops, 1.0, 1)
        );
    }
    out
}
