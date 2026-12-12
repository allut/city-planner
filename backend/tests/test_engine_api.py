from fastapi.testclient import TestClient

from app.main import app

client = TestClient(app)

# The same golden fingerprint the Rust tests pin (cp-core probe.rs): the value
# must survive the Rust -> Python -> HTTP round trip unchanged.
GOLDEN_42 = "c064544a9c95e326ca1716e945a190ef"


def test_health_is_marked_synthetic() -> None:
    assert client.get("/health").json() == {"status": "ok", "synthetic": True}


def test_engine_info() -> None:
    body = client.get("/api/engine/info").json()
    assert body["name"] == "cityplanner-engine"
    assert body["synthetic"] is True
    assert body["max_seed"] == 2**53 - 1


def test_probe_matches_the_rust_golden_fingerprint() -> None:
    body = client.get("/api/engine/probe", params={"seed": 42}).json()
    assert body["fingerprint"] == GOLDEN_42
    assert body["synthetic"] is True
    assert sorted(body["order"]) == list(range(8))


def test_probe_is_repeatable() -> None:
    first = client.get("/api/engine/probe", params={"seed": 7}).json()
    second = client.get("/api/engine/probe", params={"seed": 7}).json()
    assert first == second


def test_probe_rejects_seeds_outside_the_js_safe_range() -> None:
    assert client.get("/api/engine/probe", params={"seed": 2**53}).status_code == 422
    assert client.get("/api/engine/probe", params={"seed": -1}).status_code == 422
