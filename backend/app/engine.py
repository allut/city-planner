"""The backend's only door into the Rust engine.

The engine returns JSON; this module validates it against models generated
from the engine's own JSON Schema, so a drift between Rust and Python fails
loudly here instead of reaching the frontend.
"""

import cityplanner_engine

from app._generated.engine_types import DeterminismProbe, EngineInfo


def engine_info() -> EngineInfo:
    return EngineInfo.model_validate_json(cityplanner_engine.engine_info())


def determinism_probe(seed: int) -> DeterminismProbe:
    """Runs the probe; raises ValueError for a seed above 2^53 - 1."""
    return DeterminismProbe.model_validate_json(cityplanner_engine.determinism_probe(seed))
