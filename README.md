# City Planner

> A planning engine for a fictional, continuously growing city. Every change sets off a chain of consequences, and the engine finds the cheapest effective way to resolve each one.

**Status:** Phase 1 (foundations) is done: the Rust engine runs inside FastAPI and the React app shows what it computes. There is no city yet; that comes in Phase 2. See [docs/PLAN.md](docs/PLAN.md) for scope, architecture and phases.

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
| Engine | Rust 1.100, exposed to Python with PyO3 and maturin |
| Backend | Python 3.14, FastAPI, Pydantic |
| Frontend | React, TypeScript, Vite, TanStack Query |
| Types | JSON Schema from the Rust types, generated into Pydantic and TypeScript |
| Tests | cargo test, pytest, Vitest, Testing Library |
| Lint | clippy, rustfmt, ruff, mypy, oxlint |

## Getting started

You need Rust (rustup; on Windows also the Visual Studio Build Tools C++ workload), Python 3.12 or newer, and Node.js 24 or newer. The engine's Rust version is pinned in `engine/rust-toolchain.toml`, and rustup installs it on first use.

1. **Enable the git hooks:** `git config core.hooksPath .githooks`
2. **Set up the backend and build the engine into it:**

   ```bash
   cd backend
   python -m venv venv
   source venv/bin/activate          # Windows: venv\Scripts\Activate.ps1
   pip install -r requirements-dev.txt
   maturin develop --manifest-path ../engine/crates/cp-py/Cargo.toml
   uvicorn app.main:app --reload     # http://localhost:8000
   ```

3. **Start the frontend** in a second terminal: `cd frontend && npm install && npm run dev`, then open http://localhost:5173. Vite forwards `/api` to the backend.

After any change under `engine/`, run `maturin develop` again so the backend picks it up.

## Project structure

```
city-planner/
├── engine/          Rust workspace: cp-core (determinism primitives), cp-cli (`cp`), cp-py (Python module)
├── backend/         FastAPI app and pytest suite
├── frontend/        Vite + React app and Vitest suite
├── shared/schema/   JSON Schema of the API types, generated from Rust
├── scripts/         repo-wide dev scripts
├── docs/            the plan
└── .github/         CI: engine and backend on Linux and Windows, frontend, generated-type check
```

## Development

```bash
# Engine, from engine/
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p cp-cli -- probe 42      # the determinism probe for a seed

# Backend, from backend/ with the venv active
pytest
ruff check . ../scripts && mypy app tests ../scripts

# Frontend, from frontend/
npm test && npm run type-check && npm run lint
```

- **API types come from Rust.** After changing a type in `engine/crates/cp-core/src/api.rs` or anything it contains, run `python scripts/generate_types.py` with the backend venv active, and commit the regenerated files with the change. CI fails if they are stale.
- **Golden fingerprints pin determinism.** `cp-core`'s probe tests and the backend's API test check fixed fingerprints on Linux and Windows. If a deliberate change moves them, update them in the same commit and say why.
- **The engine never reads the clock, the environment or hash-map order.** Clippy denies `HashMap`, `HashSet`, `powf`, `exp`, `ln`, `mul_add`, `SystemTime::now`, `Instant::now` and `env::var` in engine code (`engine/clippy.toml`).

## Synthetic data

Everything in this project is made up. The city (Nimbrook), its districts and its roads have generated names. Coordinates are metres on an abstract plane, not latitude and longitude. Population exists only as counts, and costs are in an invented unit, credits (cr). Nothing here describes a real place or person.

## License

[MIT](LICENSE)
