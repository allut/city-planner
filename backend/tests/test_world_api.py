import hashlib

from fastapi.testclient import TestClient

from app.main import app

client = TestClient(app)

# The same golden fingerprint cp-worldgen's tests pin for the reference world,
# seed 42: the world must cross Rust -> Python -> HTTP unchanged.
GOLDEN_REFERENCE_42 = "f566ae601590af7a8de5c798ebe0f0c8"


def get_world(seed: int, size: str) -> dict[str, object]:
    response = client.get("/api/world", params={"seed": seed, "size": size})
    assert response.status_code == 200
    body: dict[str, object] = response.json()
    return body


def test_world_is_synthetic_nimbrook() -> None:
    body = get_world(3, "small")
    world = body["world"]
    assert isinstance(world, dict)
    assert world["meta"]["city"] == "Nimbrook"
    assert world["meta"]["synthetic"] is True


def test_same_seed_gives_identical_bytes() -> None:
    first = client.get("/api/world", params={"seed": 9, "size": "small"}).content
    # Bypass the cache: the engine itself must reproduce the bytes.
    from app import engine

    engine.generated_world_json.cache_clear()
    engine.model.cache_clear()
    second = client.get("/api/world", params={"seed": 9, "size": "small"}).content
    assert hashlib.sha256(first).digest() == hashlib.sha256(second).digest()


def test_reference_world_matches_the_rust_golden_fingerprint() -> None:
    assert get_world(42, "reference")["fingerprint"] == GOLDEN_REFERENCE_42


def test_reference_world_stats() -> None:
    stats = get_world(42, "reference")["stats"]
    assert isinstance(stats, dict)
    assert stats["residents"] == 50_000
    assert stats["jobs"] == 27_500


def test_rejects_bad_parameters() -> None:
    assert client.get("/api/world", params={"size": "huge"}).status_code == 422
    assert client.get("/api/world", params={"seed": 2**53}).status_code == 422
