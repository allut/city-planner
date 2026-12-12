from typing import Annotated

from fastapi import APIRouter, Query, Response

from app import engine
from app._generated.engine_types import Analysis, WorldSize
from app.routers.engine import MAX_SEED

router = APIRouter(prefix="/api", tags=["analysis"])


@router.get("/analysis", response_model=Analysis)
def analysis(
    seed: Annotated[int, Query(ge=0, le=MAX_SEED)] = 42,
    size: WorldSize = WorldSize.reference,
) -> Response:
    """The derived state of a generated world: access to facilities, peak-hour
    demand, traffic and transit loads. Same seed and size, same bytes."""
    return Response(
        content=engine.analysis_json(seed, size),
        media_type="application/json",
        headers={"Cache-Control": "no-cache"},
    )
