"""Trains the driver: copy the teacher, then rounds of DAgger.

In DAgger the network drives (mixed with the teacher early on) and the teacher
labels every state the network reaches, so it learns to recover from its own
mistakes rather than only from the teacher's clean runs.

    uv run --project train python -m cartdrive.dagger
"""

import argparse
import time
from pathlib import Path

import numpy as np
import torch

import sim_py
from cartdrive.data import Recorder, Samples
from cartdrive.evaluate import RUNS, act, device, play, summary
from cartdrive.expert import teacher, training_walks, walk_set
from cartdrive.model import Driver


def collect(recorder: Recorder, walks: list[bytes], model: Driver | None, teacher_share: float, rng, on):
    """Drives the walks, labelling every other decision with the teacher's choice."""
    stores = sim_py.Stores(walks)
    recorder.start_walks()
    done = np.zeros(len(walks), bool)
    step = 0
    while not done.all():
        seen = stores.observe()
        labels = teacher(stores)
        drives = labels.copy()
        if model is not None:
            mine = act(model, seen, on)
            use = rng.random(len(walks)) >= teacher_share
            drives[use] = mine[use]
        recorder.add(seen, labels, keep=~done & (step % 2 == 0))
        done = stores.step(np.ascontiguousarray(drives, np.float32))
        step += 1


def train(model: Driver, samples: Samples, epochs: int, on, rng, lr: float = 3e-4):
    optimizer = torch.optim.AdamW(model.parameters(), lr=lr, weight_decay=1e-4)
    scale = torch.tensor([1.6, 1.8], device=on)
    model.train()
    for epoch in range(epochs):
        order = rng.permutation(len(samples))
        total, count = 0.0, 0
        for start in range(0, len(order), 256):
            rows = np.sort(order[start : start + 256])
            frames, scan, target, command, label = (t.to(on) for t in samples.batch(rows))
            loss = torch.nn.functional.smooth_l1_loss(model(frames, scan, target, command) / scale, label / scale)
            optimizer.zero_grad()
            loss.backward()
            optimizer.step()
            total, count = total + loss.item() * len(rows), count + len(rows)
        print(f"  epoch {epoch + 1}: loss {total / count:.5f} on {len(samples)} samples", flush=True)
    model.eval()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--rounds", type=int, default=6)
    p.add_argument("--walks", type=int, default=48, help="walks collected per round")
    p.add_argument("--epochs", type=int, default=3)
    p.add_argument("--data", default=str(RUNS / "data"))
    p.add_argument("--resume", action="store_true", help="carry on from runs/driver.pt and the saved rounds")
    p.add_argument("--empty-share", type=float, default=0.5, help="share of walks in empty stores")
    a = p.parse_args()
    rng = np.random.default_rng(0)
    torch.manual_seed(0)
    on = device()
    recorder = Recorder(Path(a.data))
    model = Driver().to(on)
    first = 0
    if a.resume:
        model.load_state_dict(torch.load(RUNS / "driver.pt", map_location="cpu", weights_only=True))
        first = len(list(Path(a.data).glob("round-*.npz")))
        rng = np.random.default_rng(first)
    check = walk_set("tuning", "empty", ordinary=True)
    # The teacher's share of the driving in each round.
    shares = [1.0, 0.5, 0.25] + [0.0] * (first + a.rounds)
    for r in range(first, first + a.rounds):
        share = shares[r]
        began = time.time()
        walks = training_walks(a.walks, start=1 + r * 10_000, rng=rng, empty=a.empty_share)
        collect(recorder, walks, None if r == 0 else model, share, rng, on)
        n = recorder.save(f"round-{r:02d}")
        print(f"round {r}: {n} new samples, teacher share {share}", flush=True)
        train(model, Samples(Path(a.data)), a.epochs if r else a.epochs + 2, on, rng)
        torch.save(model.state_dict(), RUNS / "driver.pt")
        print(f"  tuning, empty, ordinary: {summary(play(check, model, on))} ({time.time() - began:.0f} s)", flush=True)


if __name__ == "__main__":
    main()
