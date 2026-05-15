# GBA Runtime Chunk Scheduler Plan

Status: parked.

The scheduler is not the active speed lane by itself. Runtime-window work matters only when it lets prepared execution blocks or spans retire more guest work per foreground decision.

## Current Rule

Do not optimize the scheduler to make the old instruction-shaped loop prettier. The active foreground shape must become:

```text
prepared block/span wants N cycles
  -> acquire exact safe runtime-window lease
  -> execute block/span or profitable prefix
  -> commit once at a deterministic boundary
```

## Resume Only For These Tasks

- block/span runtime-window lease API.
- profitable-prefix commit for a prepared block/span.
- exact stop reasons for prepared block/span decline.
- deletion of duplicated runtime-boundary predicates made unreachable by prepared block execution.

Do not resume for:

- active-tail micro-polish.
- one-op quiet-window tuning.
- more runtime counters without deleting foreground work.

Acceptance when resumed:

- `runtime_quiet_queries/frame` falls.
- exact-boundary service falls.
- active-tail/direct-safe CPU share falls.

Active direction: `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
