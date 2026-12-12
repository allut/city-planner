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
    RuleCheck,
    WorldSize,
)


def engine_info() -> EngineInfo:
    return EngineInfo.model_validate_json(cityplanner_engine.engine_info())


def determinism_probe(seed: int) -> DeterminismProbe:
    """Runs the probe; raises ValueError for a seed above 2^53 - 1."""
    return DeterminismProbe.model_validate_json(cityplanner_engine.determinism_probe(seed))


@lru_cache(maxsize=8)
def model(seed: int, size: WorldSize) -> cityplanner_engine.Model:
    """A world and its derived state, built once (about 0.1 s for a reference
    world) and kept for rule checks. Deterministic, so caching by (seed, size)
    can never serve a stale world."""
    return cityplanner_engine.Model(seed, size.value)


@lru_cache(maxsize=16)
def generated_world_json(seed: int, size: WorldSize) -> bytes:
    """The engine's own bytes for a world, validated once.

    Served unchanged: re-serializing through Pydantic would reorder fields, and
    the engine's output is what the golden fingerprints pin.
    """
    raw = model(seed, size).world_json()
    GeneratedWorld.model_validate_json(raw)
    return raw.encode("utf-8")


@lru_cache(maxsize=16)
def analysis_json(seed: int, size: WorldSize) -> bytes:
    """The engine's own bytes for a world's derived state, validated once."""
    raw = model(seed, size).analysis_json()
    Analysis.model_validate_json(raw)
    return raw.encode("utf-8")


def check_rules_json(seed: int, size: WorldSize, source: str) -> bytes:
    """Checks a rule file against a world. Problems in the rules come back as
    diagnostics in the result, never as exceptions."""
    raw = model(seed, size).check_rules(source)
    RuleCheck.model_validate_json(raw)
    return raw.encode("utf-8")


def default_rules() -> str:
    return cityplanner_engine.default_rules()
