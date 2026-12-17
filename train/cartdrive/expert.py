"""Walks for training and the teacher's choices.

The teacher is the A* driver, run on what the cart senses: its own position
estimate and tracker, never the true positions."""

import json
from pathlib import Path

import numpy as np

import sim_py

WALKS = Path(__file__).resolve().parents[2] / "walks"


def entry(seed: int, crowd: str, hard: bool = False, command: str = "follow") -> bytes:
    return json.dumps({"seed": seed, "crowd": crowd, "hard": hard, "command": command}).encode()


def training_walks(count: int, start: int, rng: np.random.Generator, empty: float = 0.5) -> list[bytes]:
    """Follow-me walks on training floor plans: by default half in empty stores, a fifth hard."""
    seeds = sim_py.training_seeds(start, count)
    crowds = rng.choice(["empty", "normal", "busy"], size=count, p=[empty, (1 - empty) * 0.6, (1 - empty) * 0.4])
    hard = rng.random(count) < 0.2
    return [entry(int(s), str(c), bool(h)) for s, c, h in zip(seeds, crowds, hard)]


def walk_set(name: str, crowd: str | None = None, ordinary: bool = False, hard: bool = False) -> list[bytes]:
    """Entries from a fixed walk file, optionally only one crowd or kind."""
    walks = json.loads((WALKS / f"{name}.json").read_text())["walks"]
    keep = [
        w
        for w in walks
        if (crowd is None or w["crowd"] == crowd) and not (ordinary and w["hard"]) and not (hard and not w["hard"])
    ]
    return [json.dumps(w).encode() for w in keep]


def teacher(stores: sim_py.Stores) -> np.ndarray:
    """[n, 2] speed and turn the teacher wants, before the safety stop."""
    return stores.expert()
