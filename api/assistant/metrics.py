"""Prometheus counts and latency. Never questions, never addresses."""

from prometheus_client import CollectorRegistry, Counter, Histogram, generate_latest


class Metrics:
    def __init__(self):
        self.registry = CollectorRegistry()
        self.replies = Counter("assistant_replies", "Replies by where the list came from", ["source"], registry=self.registry)
        self.seconds = Histogram("assistant_seconds", "Time to a finished reply", ["source"], registry=self.registry)

    def record(self, source: str, seconds: float) -> None:
        self.replies.labels(source).inc()
        self.seconds.labels(source).observe(seconds)

    def text(self) -> bytes:
        return generate_latest(self.registry)
