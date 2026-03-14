# Active Queue

This is the single source of truth for what autonomous agents should work on next. Agents should take the first `ready` item that matches the active runbook and current milestone.

## Current milestone

- Phase 1: Foundations and CPU core.

## Queue

- `ready` `execute` Create the remaining Phase 1 workspace skeleton crates under `common/`, `emulation-common/`, and `emulation-powerpc/`.
- `ready` `execute` Define a minimal `emulation-session-types` crate so future GC/GBA orchestration has a stable home.
- `ready` `execute` Draft `docs/decisions/0001-workspace-boundaries.md` to lock down the initial workspace split.
- `ready` `code-cleanup` Keep the new Rust scaffold small and focused; do not add placeholder crates with no near-term purpose.
- `ready` `controlled-burn` Remove or rewrite README language that implies finished build support where the repo is still scaffold-only.
- `blocked` `execute` Begin actual Dolphin subsystem porting after the Phase 1 crate skeleton and dependency rules are complete.

## Queue maintenance rules

- Move completed items out of the queue in the same change that completes them.
- Add newly discovered follow-ups near the top if they unblock current milestone work.
- Mark an item `blocked` if it depends on missing architecture, tooling, or verification.
