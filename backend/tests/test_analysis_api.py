import hashlib

from fastapi.testclient import TestClient

from app import engine
from app.main import app
from tests.test_world_api import GOLDEN_REFERENCE_42

client = TestClient(app)

# The golden fingerprint cp-sim's tests pin for the reference world, seed 42:
# floats included, the derived state must cross Rust -> Python -> HTTP unchanged.
GOLDEN_ANALYSIS_42 = "c025ae8afaf36ddf9b562210be273f15"


def get_analysis(seed: int, size: str) -> dict[str, object]:
    response = client.get("/api/analysis", params={"seed": seed, "size": size})
    assert response.status_code == 200
    body: dict[str, object] = response.json()
    return body


def test_reference_analysis_matches_the_rust_golden() -> None:
    body = get_analysis(42, "reference")
    assert body["fingerprint"] == GOLDEN_ANALYSIS_42
    assert body["world"] == GOLDEN_REFERENCE_42
    assert body["synthetic"] is True


def test_same_seed_gives_identical_bytes() -> None:
    first = client.get("/api/analysis", params={"seed": 5, "size": "small"}).content
    engine.analysis_json.cache_clear()
    engine.model.cache_clear()
    second = client.get("/api/analysis", params={"seed": 5, "size": "small"}).content
    assert hashlib.sha256(first).digest() == hashlib.sha256(second).digest()


def test_analysis_lines_up_with_its_world() -> None:
    world = client.get("/api/world", params={"seed": 5, "size": "small"}).json()
    body = get_analysis(5, "small")
    derived = body["derived"]
    assert isinstance(derived, dict)
    assert body["world"] == world["fingerprint"]
    assert len(derived["roads"]) == len(world["world"]["roads"])
    assert len(derived["stops"]) == len(world["world"]["stops"])
    assert len(derived["hubs"]) == len(world["world"]["hubs"])
    # Twelve tables: four facility kinds by three modes, one time per zone.
    assert len(derived["accessibility"]) == 12
    for table in derived["accessibility"]:
        assert len(table["times"]) == len(world["world"]["zones"])


def test_bad_parameters_are_rejected() -> None:
    assert client.get("/api/analysis", params={"seed": -1}).status_code == 422
    assert client.get("/api/analysis", params={"size": "huge"}).status_code == 422
