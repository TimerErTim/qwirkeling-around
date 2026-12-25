# qwirkeling-around

Qwirkle simulation engine, organic structure generator, and sandbox for WFC, Neural-Guided WFC, and classical RL experiments in Rust.

See [CONTEXT.md](CONTEXT.md) for architecture notes and endgoals.

## Workspace Crates

- `crates/qwirkle-core`: Tile model, unbounded board, deterministic bag, exhaustive solver, and JSON/SVG export (scaffold).
- `crates/qwirkle-cli`: CLI simulation runner (`qwirkle` binary, scaffold).

## Commands

```bash
# Build workspace
mise run build

# Run tests
mise run test

# Run deterministic simulation
mise run sim

# Format and lint
mise run fmt:rust
mise run clippy:rust
```
