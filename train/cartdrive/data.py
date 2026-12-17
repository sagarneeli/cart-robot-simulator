"""Training samples on disk. Each camera picture is written once; stacks of four
are rebuilt from indices while loading, so memory stays small."""

from pathlib import Path

import numpy as np
import torch

PICTURE = (64, 96, 3)
PICTURE_BYTES = 64 * 96 * 3


class Recorder:
    """Appends samples from many stores stepped together."""

    def __init__(self, folder: Path):
        self.folder = Path(folder)
        self.folder.mkdir(parents=True, exist_ok=True)
        self.pictures = self.folder / "pictures.u8"
        self.count = self.pictures.stat().st_size // PICTURE_BYTES if self.pictures.exists() else 0
        self.recent: dict[int, list[int]] = {}
        self.rows: dict[str, list[np.ndarray]] = {k: [] for k in ["ids", "scan", "target", "command", "label"]}

    def start_walks(self):
        self.recent = {}

    def add(self, seen: dict, labels: np.ndarray, keep: np.ndarray):
        """Stores the newest picture of every store, and a sample where `keep`."""
        newest = seen["frames"][:, -1]
        with open(self.pictures, "ab") as f:
            f.write(np.ascontiguousarray(newest).tobytes())
        for i in range(len(newest)):
            ids = self.recent.get(i, [self.count + i] * 4)
            self.recent[i] = ids[1:] + [self.count + i]
        self.count += len(newest)
        for i in np.flatnonzero(keep):
            self.rows["ids"].append(np.array(self.recent[i], np.int64))
            self.rows["scan"].append(seen["scan"][i].astype(np.float16))
            self.rows["target"].append(seen["target"][i])
            self.rows["command"].append(seen["command"][i].astype(np.uint8))
            self.rows["label"].append(labels[i])

    def save(self, name: str) -> int:
        n = len(self.rows["label"])
        if n:
            np.savez(self.folder / f"{name}.npz", **{k: np.stack(v) for k, v in self.rows.items()})
        self.rows = {k: [] for k in self.rows}
        return n


class Samples:
    """Every saved round, ready to batch."""

    def __init__(self, folder: Path):
        folder = Path(folder)
        parts = [np.load(p) for p in sorted(folder.glob("round-*.npz"))]
        self.arrays = {k: np.concatenate([p[k] for p in parts]) for k in ["ids", "scan", "target", "command", "label"]}
        size = (folder / "pictures.u8").stat().st_size // PICTURE_BYTES
        self.pictures = np.memmap(folder / "pictures.u8", np.uint8, "r", shape=(size, *PICTURE))

    def __len__(self):
        return len(self.arrays["label"])

    def batch(self, rows: np.ndarray):
        a = self.arrays
        ids = a["ids"][rows]
        order = np.argsort(ids, axis=None)
        flat = np.empty((ids.size, *PICTURE), np.uint8)
        flat[order] = self.pictures[ids.reshape(-1)[order]]
        frames = flat.reshape(len(rows), 4, *PICTURE)
        return (
            torch.from_numpy(frames),
            torch.from_numpy(a["scan"][rows].astype(np.float32)),
            torch.from_numpy(a["target"][rows]),
            torch.from_numpy(a["command"][rows].astype(np.float32)),
            torch.from_numpy(a["label"][rows]),
        )
