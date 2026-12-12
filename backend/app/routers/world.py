from typing import Annotated

from fastapi import APIRouter, Query, Response

from app import engine
from app._generated.engine_types import GeneratedWorld, WorldSize
from app.routers.engine import MAX_SEED

router = APIRouter(prefix="/api", tags=["world"])


@router.get("/world", response_model=GeneratedWorld)
def world(
    seed: Annotated[int, Query(ge=0, le=MAX_SEED)] = 42,
    size: WorldSize = WorldSize.reference,
) -> Response:
    """A generated world, its stats and its fingerprint. Same seed and size, same bytes."""
    # No long-lived HTTP caching: the URL names the seed and size but not the
    # engine build, and a new generator version changes the bytes.
    return Response(
        content=engine.generated_world_json(seed, size),
        media_type="application/json",
        headers={"Cache-Control": "no-cache"},
    )
