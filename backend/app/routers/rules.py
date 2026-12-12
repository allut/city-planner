from typing import Annotated

from fastapi import APIRouter, Response
from pydantic import BaseModel, Field

from app import engine
from app._generated.engine_types import RuleCheck, WorldSize
from app.routers.engine import MAX_SEED

router = APIRouter(prefix="/api/rules", tags=["rules"])

# The engine refuses rule files over 64 KiB with a diagnostic; anything far
# larger is not a rule file, so it is turned away before reaching it.
MAX_SOURCE_CHARS = 64 * 1024


class DefaultRules(BaseModel):
    source: str
    synthetic: bool = True


class RuleCheckRequest(BaseModel):
    seed: Annotated[int, Field(ge=0, le=MAX_SEED)] = 42
    size: WorldSize = WorldSize.reference
    source: Annotated[str, Field(max_length=MAX_SOURCE_CHARS)]


@router.get("/default")
def default_rules() -> DefaultRules:
    """Nimbrook's default rule pack, as source text."""
    return DefaultRules(source=engine.default_rules())


@router.post("/check", response_model=RuleCheck)
def check_rules(request: RuleCheckRequest) -> Response:
    """Compiles a rule file and checks it against a world. Mistakes in the
    rules are reported as diagnostics with positions, not as errors."""
    return Response(
        content=engine.check_rules_json(request.seed, request.size, request.source),
        media_type="application/json",
        headers={"Cache-Control": "no-store"},
    )
