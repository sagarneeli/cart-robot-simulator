"""Scores a driver on fixed walks.

    uv run --project train python -m cartdrive.evaluate --set tuning --crowd empty --ordinary
"""

import argparse
from pathlib import Path

import numpy as np
import torch

import sim_py
from cartdrive.expert import teacher, walk_set
from cartdrive.model import Driver

RUNS = Path(__file__).resolve().parents[2] / "runs"


def device() -> torch.device:
    return torch.device("mps" if torch.backends.mps.is_available() else "cpu")


def act(model: Driver, seen: dict, on: torch.device) -> np.ndarray:
    with torch.no_grad():
        inputs = [torch.from_numpy(seen[k]).to(on) for k in ["frames", "scan", "target", "command"]]
        return model(*inputs).float().cpu().numpy()


def play(walks: list[bytes], model: Driver | None, on: torch.device) -> list[dict]:
    """Plays walks with the model, or with the teacher when there is none."""
    stores = sim_py.Stores(walks)
    done = np.zeros(len(walks), bool)
    while not done.all():
        seen = stores.observe()
        if model is None:
            done = stores.step_teacher()
        else:
            done = stores.step(np.ascontiguousarray(act(model, seen, on), np.float32))
    return stores.scores()


def load(path: Path, on: torch.device) -> Driver:
    model = Driver()
    model.load_state_dict(torch.load(path, map_location="cpu", weights_only=True))
    return model.to(on).eval()


def summary(scores: list[dict]) -> str:
    kept = np.mean([not s["lost"] for s in scores])
    near = np.mean([s["near"] for s in scores])
    contacts = np.mean([s["contacts"] for s in scores])
    stops = np.mean([s["safety_stops"] for s in scores])
    wrong = np.mean([s["wrong_person_seconds"] for s in scores])
    return (
        f"{len(scores)} walks: {kept:.1%} without losing the shopper for over 5 s, "
        f"near {near:.1%}, contacts {contacts:.2f}, safety stops {stops:.1f}, wrong person {wrong:.2f} s"
    )


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--set", default="tuning")
    p.add_argument("--crowd")
    p.add_argument("--ordinary", action="store_true")
    p.add_argument("--hard", action="store_true")
    p.add_argument("--model", default=str(RUNS / "driver.pt"))
    p.add_argument("--teacher", action="store_true", help="score the teacher instead")
    a = p.parse_args()
    on = device()
    walks = walk_set(a.set, a.crowd, a.ordinary, a.hard)
    model = None if a.teacher else load(Path(a.model), on)
    print(summary(play(walks, model, on)))


if __name__ == "__main__":
    main()
