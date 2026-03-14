# Active Queue

This is the single source of truth for what autonomous agents should work on next. Agents should take the first `ready` item that matches the active runbook and current milestone.

## Current milestone

- Phase 1: Foundations and CPU core.

## Queue

- `blocked` `code cleanup` Add the first explicit Phase 1 code-cleanup task; as of `2026-03-13-21-15-22`, the queue contains no `ready` code-cleanup item for the current milestone, so cleanup-runbook agents should stop after logging this blocker until a concrete ready task is added.
- `blocked` `controlled burn` Add the first explicit Phase 1 controlled-burn removal task; as of `2026-03-13-21-24-37`, the queue contains no `ready` controlled-burn item and there is no identified Phase 1 removal target that can be deleted without inventing architecture or arbitrary churn. Controlled-burn agents should stop after logging this blocker until this item is replaced by a concrete ready task.
- `blocked` `execute` Add the next explicit Phase 1 execute task; after the crate skeleton, dependency rules, workspace-boundary ADR, and repeated execution-runbook reviews through `2026-03-13-21-26-51`, there is still no ready subsystem seam to port without inventing architecture. Execution-runbook agents should stop after logging this blocker until this item is replaced by a concrete ready task.

## Queue maintenance rules

- Move completed items out of the queue in the same change that completes them.
- Add newly discovered follow-ups near the top if they unblock current milestone work.
- Mark an item `blocked` if it depends on missing architecture, tooling, or verification.
