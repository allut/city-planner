"""City planner API. Every world it serves is synthetic (docs/PLAN.md S3)."""

from fastapi import FastAPI

from app.routers import analysis, engine, rules, world

app = FastAPI(
    title="City Planner API",
    description="Planning engine for a fictional city. All data is synthetic.",
)
app.include_router(engine.router)
app.include_router(world.router)
app.include_router(analysis.router)
app.include_router(rules.router)


@app.get("/health")
def health() -> dict[str, object]:
    return {"status": "ok", "synthetic": True}
