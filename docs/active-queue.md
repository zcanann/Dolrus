# Active Queue

This is the single source of truth for what autonomous agents should work on next. Agents should take the first `ready` item that matches the active runbook and current milestone.

## Current milestone

- Phase 1: Foundations and CPU core.

## Queue

- `ready` `code-cleanup` Keep the new Rust scaffold small and focused; do not add placeholder crates with no near-term purpose.
- `ready` `controlled-burn` Remove or rewrite README language that implies finished build support where the repo is still scaffold-only.
- `blocked` `execute` Add the next explicit Phase 1 execute task; after the crate skeleton, dependency rules, and workspace-boundary ADR, there is still no ready subsystem seam to port without inventing architecture. Do not start Phase 1 execute work again until this queue item is replaced by a concrete ready task.

## Queue maintenance rules

- Move completed items out of the queue in the same change that completes them.
- Add newly discovered follow-ups near the top if they unblock current milestone work.
- Mark an item `blocked` if it depends on missing architecture, tooling, or verification.
