"""What the learned driver and its training rely on."""

import json

import numpy as np
import torch

import sim_py
from cartdrive.export import export
from cartdrive.model import Driver, count_parameters


def walk(seed=1_000_000, crowd="empty", command="follow"):
    return json.dumps({"seed": seed, "crowd": crowd, "hard": False, "command": command}).encode()


def test_expert_uses_the_track_when_hidden():
    # Two copies of one store and one history: the cart sees the shopper, then
    # the shopper steps behind a shelf. Where they really went must not matter.
    outputs = []
    for shift in [0.0, 1.0]:
        stores = sim_py.Stores([walk()])
        cart, shopper, behind, along = stores.hidden_spot(0)
        stores.place(0, *cart, *shopper)
        for _ in range(10):
            stores.observe()
            stores.step(np.zeros((1, 2), np.float32))
        stores.place_shopper(0, behind[0] + along[0] * shift, behind[1] + along[1] * shift)
        stores.observe()
        outputs.append(stores.expert())
    assert np.array_equal(outputs[0], outputs[1])


def test_python_and_rust_agree():
    rng = np.random.default_rng(3)
    drives = rng.uniform([-0.3, -1.0], [1.4, 1.0], size=(300, 2)).astype(np.float32)
    stores = sim_py.Stores([walk(seed=1_000_003, crowd="normal")])
    for d in drives:
        stores.observe()
        stores.step(d[None, :])
    assert stores.hashes()[0] == sim_py.replay(walk(seed=1_000_003, crowd="normal"), drives)


def test_model_is_small(tmp_path):
    model = Driver()
    assert count_parameters(model) <= 3_000_000
    path = tmp_path / "driver.onnx"
    export(model, path)
    assert path.stat().st_size <= 5 * 1024 * 1024


def fake_inputs(n, seed=0):
    g = torch.Generator().manual_seed(seed)
    return (
        torch.randint(0, 256, (n, 4, 64, 96, 3), dtype=torch.uint8, generator=g),
        torch.rand((n, 180), generator=g) * 8,
        torch.randn((n, 6), generator=g),
        torch.nn.functional.one_hot(torch.randint(0, 6, (n,), generator=g), 6).float(),
    )


def test_export_matches(tmp_path):
    import onnxruntime as ort

    model = Driver().eval()
    path = tmp_path / "driver.onnx"
    digest = export(model, path)
    assert len(digest) == 64
    session = ort.InferenceSession(str(path))
    frames, scan, target, command = fake_inputs(100, seed=1)
    with torch.no_grad():
        expected = model(frames, scan, target, command).numpy()
    for i in range(100):
        feed = {
            "frames": frames[i : i + 1].numpy(),
            "scan": scan[i : i + 1].numpy(),
            "target": target[i : i + 1].numpy(),
            "command": command[i : i + 1].numpy(),
        }
        got = session.run(["drive"], feed)[0]
        assert np.abs(got - expected[i : i + 1]).max() < 1e-4


def test_can_learn():
    torch.manual_seed(0)
    model = Driver()
    inputs = fake_inputs(64, seed=2)
    labels = torch.rand((64, 2)) * torch.tensor([1.6, 3.6]) - torch.tensor([0.0, 1.8])
    optimizer = torch.optim.Adam(model.parameters(), lr=1e-3)

    def loss():
        return torch.nn.functional.mse_loss(model(*inputs), labels)

    start = loss().item()
    for _ in range(400):
        optimizer.zero_grad()
        error = loss()
        error.backward()
        optimizer.step()
    assert loss().item() < 0.01 * start
