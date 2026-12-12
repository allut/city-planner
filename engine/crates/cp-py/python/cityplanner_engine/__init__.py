"""City planner engine, implemented in Rust. Every world it models is synthetic.

Functions return JSON strings; validate them with the generated models in
``backend/app/_generated/engine_types.py``.
"""

from cityplanner_engine._native import (
    __version__,
    determinism_probe,
    engine_info,
    generate_world,
)

__all__ = ["__version__", "determinism_probe", "engine_info", "generate_world"]
