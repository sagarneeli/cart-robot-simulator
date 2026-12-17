import json
from pathlib import Path

import httpx
import pytest
from fastapi.testclient import TestClient

from assistant.main import Settings, create_app

CATALOG = json.loads((Path(__file__).parents[2] / "catalog" / "store.json").read_text())
IDS = {p["id"] for p in CATALOG["products"]}


class FakeAI:
    """A stand-in AI provider: answers with `content`, or fails the way it is told to."""

    def __init__(self, content=None, status=200, error=None, body=None, finish="stop"):
        self.content, self.status, self.error, self.body, self.finish = content, status, error, body, finish
        self.calls = 0
        self.sent = None

    def __call__(self, request: httpx.Request):
        self.calls += 1
        self.sent = json.loads(request.content)
        if self.error:
            raise self.error
        if self.body is not None:
            return httpx.Response(self.status, text=self.body)
        content = self.content if isinstance(self.content, str) else json.dumps(self.content)
        return httpx.Response(self.status, json={"choices": [{"message": {"content": content}, "finish_reason": self.finish}]})


class Clock:
    def __init__(self):
        self.t = 1_800_000_000.0

    def __call__(self):
        return self.t


@pytest.fixture
def clock():
    return Clock()


@pytest.fixture
def make(clock):
    def make(ai=None, **settings):
        ai = ai or FakeAI({"items": []})
        app = create_app(Settings(api_key="test-key", visitor_header="x-visitor", **settings), transport=httpx.MockTransport(ai), clock=clock)
        return TestClient(app)

    return make


def ask(client, question, visitor="203.0.113.7"):
    return client.post("/v1/assistant", json={"question": question}, headers={"x-visitor": visitor})


def events(response):
    return [json.loads(line) for line in response.text.splitlines() if line.strip()]
