# Architecture Plans

This directory is for living plans only. Session history and finished checkpoints belong in `session_logs/`; durable rules belong one directory up in `docs/architecture/`.

## Active Plan

- `gba-performance-next-architecture-wins.md`: current CPU performance recovery plan. Start here for ARM7TDMI/effect-block work.

The current priority is not more prepared-entry broadening. The current priority is deleting hot-path prepared imports, clone-on-write prepared tables, allocation/growth, and repeated proof/probe work.

## Supporting Or Parked Plans

- `gba-porting-order.md`: GBA bring-up sequence. Its CPU focus now points back to the active performance plan.
- `gba-effect-block-parallel-build-plan.md`: parked until foreground execution consumes immutable prepared images cheaply.
- `gba-runtime-chunk-scheduler-plan.md`: parked unless implementing a block/span runtime-window lease.
- `arm7tdmi-execution-model-plan.md`: retired substrate note.
- `arm7tdmi-block-prefix-metadata-plan.md`: retired substrate note.
- `app-desktop-performance-execution-plan.md`: parked while desktop CPU is dominated by GBA execution, not shell rendering.
- `app-desktop-shell-migration-plan.md`: app shell plan; resume only for owner-visible launch/workspace work.
- `gba-ppu-renderer-plan.md`: PPU renderer plan; resume when PPU is again the dominant measured cost.
- `gba-ppu-scaleout-plan.md`: PPU scale-out guardrails; supporting only.

## Hot-Path Plan Rules

For CPU execution work, any plan that conflicts with these rules is stale:

- foreground execution may check for a prepared execution block and run it, or fall back.
- foreground execution must not import prepared entries.
- foreground execution must not analyze, lower, sort, dedup, allocate, grow arenas, clone `Arc` tables, or mutate shared prepared state.
- arenas are coarse prepared-image storage and should grow rarely, at staging/import boundaries.
- ZII handles remain the default: zero returns a default dummy instance that is safe to touch and does nothing.
- no new probe lane without deleting or demoting the old lane it replaces.

When plans conflict, prefer measured runtime movement and owner-visible capability over checklist completion.
