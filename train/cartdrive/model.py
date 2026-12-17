"""A small learned driver: camera pictures, scan, shopper and command in; speed
and turn out. It is not a vision-language-action model, only shaped like one."""

import torch
from torch import nn

TOP_SPEED = 1.6
TOP_TURN = 1.8
SCAN_RANGE = 8.0


class Driver(nn.Module):
    def __init__(self):
        super().__init__()
        # Four 64 x 96 pictures stacked as 12 channels.
        self.eyes = nn.Sequential(
            nn.Conv2d(12, 32, 5, stride=2, padding=2),
            nn.ReLU(),
            nn.Conv2d(32, 64, 3, stride=2, padding=1),
            nn.ReLU(),
            nn.Conv2d(64, 64, 3, stride=2, padding=1),
            nn.ReLU(),
            nn.Conv2d(64, 96, 3, stride=2, padding=1),
            nn.ReLU(),
            nn.Flatten(),
            nn.Linear(96 * 4 * 6, 256),
            nn.ReLU(),
        )
        self.ranges = nn.Sequential(nn.Linear(180, 128), nn.ReLU(), nn.Linear(128, 128), nn.ReLU())
        self.shopper = nn.Sequential(nn.Linear(6, 64), nn.ReLU())
        self.order = nn.Sequential(nn.Linear(6, 32), nn.ReLU())
        self.head = nn.Sequential(nn.Linear(256 + 128 + 64 + 32, 256), nn.ReLU(), nn.Linear(256, 2))
        self.register_buffer("scale", torch.tensor([TOP_SPEED, TOP_TURN]))

    def forward(self, frames, scan, target, command):
        # frames: uint8 [batch, 4, 64, 96, 3] -> float [batch, 12, 64, 96]
        b = frames.shape[0]
        x = frames.float().div(255.0).permute(0, 1, 4, 2, 3).reshape(b, 12, 64, 96)
        target = torch.cat([target[:, :4] / 4.0, target[:, 4:5] / 10.0, target[:, 5:6]], dim=1)
        parts = [self.eyes(x), self.ranges(scan / SCAN_RANGE), self.shopper(target), self.order(command)]
        return torch.tanh(self.head(torch.cat(parts, dim=1))) * self.scale


def count_parameters(model: nn.Module) -> int:
    return sum(p.numel() for p in model.parameters())
