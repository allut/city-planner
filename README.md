# City Planner

> A planning engine for a fictional, continuously growing city. Every change sets off a chain of consequences, and the engine finds the cheapest effective way to resolve each one.

**Status:** Phase 0 (planning) is done. Nothing runs yet. See [docs/PLAN.md](docs/PLAN.md) for scope, architecture and phases.

## The idea

A new residential area overloads a major road. A bypass is built to relieve it, and new bus lines are added. The central interchange then becomes too crowded and is split into smaller hubs. Zoning rules, written in the engine's own language, define what "broken" means:

```text
rule hospital_access "Every home within 15 minutes of a hospital"
  every zone where use = residential
  must reach hospital within 15 min by any mode
```

The engine updates the city incrementally after each change. It must stay within 1% of a full recompute, and the same seed must give identical results on every run.

## Stack

| Layer | Technologies |
|---|---|
| Engine | Rust, exposed to Python with PyO3 and maturin |
| Backend | Python, FastAPI |
| Frontend | React, TypeScript, Vite |

## Synthetic data

Everything in this project is made up. The city (Nimbrook), its districts and its roads have generated names. Coordinates are metres on an abstract plane, not latitude and longitude. Population exists only as counts, and costs are in an invented unit, credits (cr). Nothing here describes a real place or person.

## License

[MIT](LICENSE)
