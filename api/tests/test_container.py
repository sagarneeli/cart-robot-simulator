"""Runs the real image against a stand-in AI provider on this machine."""

import json
import shutil
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

import httpx
import pytest

pytestmark = pytest.mark.container
ROOT = Path(__file__).parents[2]
IMAGE = "cart-robot-assistant:test"

if not shutil.which("docker") or subprocess.run(["docker", "info"], capture_output=True).returncode:
    pytest.skip("Docker is not running", allow_module_level=True)

from testcontainers.core.container import DockerContainer  # noqa: E402
from testcontainers.core.waiting_utils import wait_for_logs  # noqa: E402


class StandIn(BaseHTTPRequestHandler):
    def do_POST(self):
        self.rfile.read(int(self.headers["content-length"]))
        content = json.dumps({"items": [{"id": "honey", "reason": "Sweet."}, {"id": "x", "name": "Moon cheese", "reason": "?"}]})
        body = json.dumps({"choices": [{"message": {"content": content}, "finish_reason": "stop"}]}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


@pytest.fixture(scope="module")
def api():
    subprocess.run(["docker", "build", "-q", "-f", "api/Dockerfile", "-t", IMAGE, "."], cwd=ROOT, check=True, capture_output=True)
    server = HTTPServer(("0.0.0.0", 0), StandIn)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    container = (
        DockerContainer(IMAGE)
        .with_exposed_ports(8000)
        .with_env("OPENROUTER_API_KEY", "stand-in")
        .with_env("OPENROUTER_URL", f"http://host.docker.internal:{server.server_port}")
        .with_kwargs(extra_hosts={"host.docker.internal": "host-gateway"})
    )
    with container:
        wait_for_logs(container, "Uvicorn running", timeout=30)
        yield container, f"http://{container.get_container_host_ip()}:{container.get_exposed_port(8000)}"
    server.shutdown()


def events(text):
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def test_image_answers_from_recipes_and_the_stand_in_ai(api):
    _, url = api
    assert httpx.get(f"{url}/healthz").json()["status"] == "ok"
    curry = events(httpx.post(f"{url}/v1/assistant", json={"question": "vegetable curry"}).text)
    assert curry[-1]["source"] == "recipe" and len([e for e in curry if e["type"] == "item"]) == 10
    picnic = events(httpx.post(f"{url}/v1/assistant", json={"question": "a picnic"}).text)
    assert [e["id"] for e in picnic if e["type"] == "item"] == ["honey"]
    assert picnic[-1] == {"type": "done", "source": "ai", "missing": ["Moon cheese"]}


def test_image_runs_as_a_plain_user_and_logs_no_questions(api):
    container, url = api
    httpx.post(f"{url}/v1/assistant", json={"question": "secret-walrus-picnic"})
    assert container.exec("id -u").output.decode().strip() == "10001"
    out, err = container.get_logs()
    assert b"secret-walrus" not in out + err
