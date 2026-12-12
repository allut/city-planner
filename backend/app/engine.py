"""The backend's only door into the Rust engine.

The engine returns JSON; this module validates it against models generated
from the engine's own JSON Schema, so a drift between Rust and Python fails
loudly here instead of reaching the frontend.
"""

from functools import lru_cache

import cityplanner_engine

from app._generated.engine_types import (
    Analysis,
    DeterminismProbe,
    EngineInfo,
    GeneratedWorld,
    WorldSize,
)


def engine_info() -> EngineInfo:
    return EngineInfo.model_validate_json(cityplanner_engine.engine_info())


def determinism_probe(seed: int) -> DeterminismProbe:
    """Runs the probe; raises ValueError for a seed above 2^53 - 1."""
    return DeterminismProbe.model_validate_json(cityplanner_engine.determinism_probe(seed))


@lru_cache(maxsize=16)
def generated_world_json(seed: int, size: WorldSize) -> bytes:
    """The engine's own bytes for a world, validated once.

    Served unchanged: re-serializing through Pydantic would reorder fields, and
    the engine's output is what the golden fingerprints pin. Generation is
    deterministic, so caching by (seed, size) can never serve a stale world.
    """
    raw = cityplanner_engine.generate_world(seed, size.value)
    GeneratedWorld.model_validate_json(raw)
    return raw.encode("utf-8")


@lru_cache(maxsize=16)
def analysis_json(seed: int, size: WorldSize) -> bytes:
    """The engine's own bytes for a world's derived state, validated once.

    A full recompute (about 0.1 s for a reference world), cached on the same
    grounds as ``generated_world_json``.
    """
    raw = cityplanner_engine.analyze_world(seed, size.value)
    Analysis.model_validate_json(raw)
    return raw.encode("utf-8")
