"""Writes the driver as ONNX for the browser, and fingerprints the file."""

import hashlib
from pathlib import Path

import torch

from cartdrive.model import Driver


def export(model: Driver, path: Path) -> str:
    """Writes ONNX to `path` and returns its SHA-256."""
    model = model.eval().cpu()
    example = (
        torch.zeros((1, 4, 64, 96, 3), dtype=torch.uint8),
        torch.zeros((1, 180)),
        torch.zeros((1, 6)),
        torch.zeros((1, 6)),
    )
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    torch.onnx.export(
        model,
        example,
        str(path),
        input_names=["frames", "scan", "target", "command"],
        output_names=["drive"],
        opset_version=17,
        dynamo=False,
    )
    return hashlib.sha256(path.read_bytes()).hexdigest()
