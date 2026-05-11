# GBA Runtime Chunk Scheduler Plan

Status: parked supporting note.

The scheduler work already moved the runtime path toward explicit deadlines and lighter edge summaries. Runtime-window tax is still visible in profiles, but the next useful scheduler work is not another generic scheduler polish pass.

## Current Position

Runtime-window work matters when it becomes a contract consumed by prepared blocks:

```text
prepared block/span wants N cycles
  -> acquire exact safe runtime-window lease
  -> execute whole block/span or profitable prefix
  -> commit deterministic prefix once or decline transactionally
```

It does not matter enough when it only makes the old instruction-shaped active-tail loop a little cheaper.

## Already Established

- Runtime boundaries have explicit reason vocabulary.
- The machine has deadline/cache concepts for PPU, timers, audio, serial, IRQ delay, and audio MMIO replay.
- Eventless advancement can use a resolved deadline instead of asking every subsystem from scratch.
- Boundary servicing is separated from quiet advancement.
- Edge summaries replaced heavier chunk materialization in the common path.

## Resume Only For Prepared Blocks

Resume this plan when implementing one of these:

- A runtime-window lease API used by prepared register/direct-memory/block tapes.
- A runtime-window lease API used by serial prepared execution-block spans.
- Profitable-prefix commit when a prepared block only partially fits the current window.
- Exact stop reasons that explain why a prepared block declined or exited.
- Removal of duplicated predicate-style orchestration made unreachable by prepared block execution.

Do not spend another session on scheduler micro-polish unless it reduces `runtime_quiet_queries/frame`, `exact_runtime_boundaries/frame`, or active-tail/direct-safe profile share.

Active direction: `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
