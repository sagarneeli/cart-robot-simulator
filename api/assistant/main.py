"""The shopping assistant API: known recipes and products first, a free AI model only when nothing matches."""

import json
import os
import time
from collections.abc import Callable
from dataclasses import dataclass, field
from importlib.metadata import version
from pathlib import Path

import httpx
from fastapi import FastAPI, Request
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import JSONResponse, Response, StreamingResponse
from pydantic import BaseModel, Field

from . import ai
from .limits import Limits, visitor
from .match import match
from .metrics import Metrics

FREE_MODELS = "z-ai/glm-5.3:free,google/gemma-4-31b-it:free,google/gemma-4-26b-a4b-it:free"


def _list(value: str) -> list[str]:
    return [v.strip() for v in value.split(",") if v.strip()]


@dataclass
class Settings:
    api_key: str = field(default_factory=lambda: os.environ.get("OPENROUTER_API_KEY", ""))
    models: list[str] = field(default_factory=lambda: _list(os.environ.get("OPENROUTER_MODEL", FREE_MODELS)))
    url: str = field(default_factory=lambda: os.environ.get("OPENROUTER_URL", "https://openrouter.ai/api/v1"))
    hourly: int = field(default_factory=lambda: int(os.environ.get("AI_HOURLY_LIMIT", "5")))
    daily: int = field(default_factory=lambda: int(os.environ.get("AI_DAILY_LIMIT", "10")))
    timeout: float = field(default_factory=lambda: float(os.environ.get("AI_TIMEOUT", "25")))
    # The header the host puts the visitor's address in; empty means the connection's address.
    visitor_header: str = field(default_factory=lambda: os.environ.get("VISITOR_HEADER", ""))
    origins: list[str] = field(default_factory=lambda: _list(os.environ.get("ALLOWED_ORIGINS", "http://localhost:5180")))
    catalog: Path = field(default_factory=lambda: Path(os.environ.get("CATALOG_PATH", Path(__file__).parents[2] / "catalog" / "store.json")))


class Question(BaseModel):
    question: str = Field(min_length=1, max_length=200)


def line(event: dict) -> bytes:
    return (json.dumps(event) + "\n").encode()


def create_app(settings: Settings | None = None, transport: httpx.AsyncBaseTransport | None = None, clock: Callable[[], float] = time.time) -> FastAPI:
    s = settings or Settings()
    catalog = json.loads(s.catalog.read_text())
    limits = Limits(s.hourly, s.daily, clock)
    metrics = Metrics()
    client = httpx.AsyncClient(transport=transport, timeout=s.timeout)

    app = FastAPI(title="Cart robot shopping assistant", docs_url=None, redoc_url=None)
    app.add_middleware(CORSMiddleware, allow_origins=s.origins, allow_methods=["GET", "POST"], allow_headers=["content-type"])

    @app.get("/healthz")
    def healthz():
        return {"status": "ok", "version": version("assistant"), "ai": bool(s.api_key)}

    @app.get("/metrics")
    def prometheus():
        return Response(metrics.text(), media_type="text/plain; version=0.0.4")

    @app.get("/v1/catalog")
    def get_catalog():
        return catalog

    @app.post("/v1/assistant")
    async def assistant(q: Question, request: Request):
        started = time.perf_counter()
        local = match(catalog, q.question)
        if local:
            found, items = local

            async def known():
                yield line({"type": "step", "text": found})
                for pid, reason in items:
                    yield line({"type": "item", "id": pid, "reason": reason})
                yield line({"type": "done", "source": "recipe", "missing": []})
                metrics.record("recipe", time.perf_counter() - started)

            return StreamingResponse(known(), media_type="application/x-ndjson")

        who = visitor((s.visitor_header and request.headers.get(s.visitor_header)) or (request.client.host if request.client else ""))
        if s.api_key and (refusal := limits.refuse(who)):
            message, wait = refusal
            metrics.record("limited", time.perf_counter() - started)
            return JSONResponse({"error": message}, status_code=429, headers={"Retry-After": str(wait)})
        if s.api_key:
            # Counted here, not in the stream: requests that arrive together would all pass the check first.
            limits.use(who)

        async def asked():
            if not s.api_key:
                yield line({"type": "note", "text": "The AI helper is off here. Name a recipe or the products you need."})
                yield line({"type": "done", "source": "ai", "missing": []})
                return
            yield line({"type": "step", "text": "No recipe matched, so a free AI model is suggesting a list"})
            try:
                reply = await ai.ask(client, s.url, s.api_key, s.models, catalog, q.question)
            except ai.AIError as e:
                yield line({"type": "note", "text": str(e)})
                yield line({"type": "done", "source": "ai", "missing": []})
                metrics.record("failed", time.perf_counter() - started)
                return
            items, missing, note = ai.check(reply, catalog)
            for pid, reason in items:
                yield line({"type": "item", "id": pid, "reason": reason})
            if note:
                yield line({"type": "note", "text": note})
            if not items:
                yield line({"type": "note", "text": "The AI found nothing this store sells for that."})
            yield line({"type": "done", "source": "ai", "missing": missing})
            metrics.record("ai", time.perf_counter() - started)

        return StreamingResponse(asked(), media_type="application/x-ndjson")

    return app
