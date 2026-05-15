# GBA Effect Block Parallel Build Plan

Status: parked.

This plan is not active while the foreground emulator still imports prepared entries, mutates clone-on-write prepared tables, grows storage, or repeatedly proves active-tail/direct-safe cursor work. Parallel build work is useful only after the machine consumes immutable prepared execution images cheaply.

## Why Parked

Parallel startup/refinement build cannot fix a runtime that pays these costs while stepping:

- `import_static_arm7tdmi_prepared_payload_entries`.
- `import_static_prepared_entries_from_cached_block_runs`.
- `Arc::make_mut` on static prepared tables.
- arena/vector growth during prepared import from foreground paths.
- active-tail/direct-safe proof and cursor reconstruction as the dominant execution engine.

Adding more parallel analysis before removing those costs risks feeding the wrong executor faster.

## Resume Criteria

Resume this plan only when all are true:

- foreground prepared imports are zero in smoke/profile.
- prepared execution image mutation is outside the instruction loop.
- static prepared state does not use hot-path `Arc` clone-on-write.
- serial prepared block/span execution has reduced old-path instructions or runtime quiet queries.
- build/publication wall time is again a measured bottleneck.

## Target When Resumed

The target remains useful:

```text
immutable ROM ranges
  -> worker-local instruction facts and block contracts
  -> deterministic merge
  -> published plan/import batch
  -> machine-owned prepared execution image generation
```

Rules:

- workers produce local buffers only.
- no worker mutates a live `GbaMachine`.
- final merge is deterministic by `{generation, instruction_set, entry_pc}`.
- imports reserve capacity before insertion.
- publication installs a generation, not a trickle of foreground mutations.

Active direction: `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
