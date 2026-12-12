from fastapi.testclient import TestClient

from app.main import app
from tests.test_world_api import GOLDEN_REFERENCE_42

client = TestClient(app)

# The golden fingerprint cp-rules pins for the default pack on the reference
# world, seed 42.
GOLDEN_DEFAULT_RULES_42 = "48e5adeca2d6f618ba35ae80dd250b2f"


def check(source: str, seed: int = 42, size: str = "reference") -> dict[str, object]:
    response = client.post("/api/rules/check", json={"seed": seed, "size": size, "source": source})
    assert response.status_code == 200
    body: dict[str, object] = response.json()
    return body


def default_source() -> str:
    response = client.get("/api/rules/default")
    assert response.status_code == 200
    body = response.json()
    assert body["synthetic"] is True
    source: str = body["source"]
    return source


def test_default_rules_match_the_rust_golden() -> None:
    body = check(default_source())
    assert body["fingerprint"] == GOLDEN_DEFAULT_RULES_42
    assert body["world"] == GOLDEN_REFERENCE_42
    assert body["synthetic"] is True
    assert body["diagnostics"] == []
    summary = body["summary"]
    assert isinstance(summary, dict)
    assert summary["rules"] == 7


def test_mistakes_come_back_as_positioned_diagnostics() -> None:
    source = "rule a\n  every zone must reach hospitl within 15 min by car"
    body = check(source, seed=3, size="small")
    diagnostics = body["diagnostics"]
    assert isinstance(diagnostics, list)
    assert len(diagnostics) == 1
    diagnostic = diagnostics[0]
    assert diagnostic["level"] == "error"
    assert diagnostic["help"] == "did you mean `hospital`?"
    assert diagnostic["range"]["line"] == 2
    assert body["reports"] == []


def test_failures_name_entities() -> None:
    body = check("rule r every road must have peak_load <= 0 * capacity", seed=3, size="small")
    reports = body["reports"]
    assert isinstance(reports, list)
    failing = reports[0]["failing"]
    assert failing
    assert all(f["entity"]["kind"] == "road" for f in failing)


def test_bad_requests_are_rejected() -> None:
    too_long = "#" * (64 * 1024 + 1)
    assert client.post("/api/rules/check", json={"source": too_long}).status_code == 422
    assert client.post("/api/rules/check", json={"seed": -1, "source": ""}).status_code == 422
    assert client.post("/api/rules/check", json={}).status_code == 422
