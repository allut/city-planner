from typing import Annotated

from fastapi import APIRouter, Query

from app import engine
from app._generated.engine_types import DeterminismProbe, EngineInfo

router = APIRouter(prefix="/api/engine", tags=["engine"])

MAX_SEED = 2**53 - 1


# Plain `def` endpoints: FastAPI runs them in its threadpool, and the engine
# releases the interpreter while it computes, so the event loop never blocks.
@router.get("/info")
def info() -> EngineInfo:
    return engine.engine_info()


@router.get("/probe")
def probe(seed: Annotated[int, Query(ge=0, le=MAX_SEED)] = 42) -> DeterminismProbe:
    return engine.determinism_probe(seed)
