# Architecture Plans

This directory is for living plans only. Session history and finished checkpoints belong in `session_logs/`; durable rules belong one directory up in `docs/architecture/`.

## Active CPU Performance Plan

- `gba-performance-next-architecture-wins.md`: the current GBA 10x plan. Start here for CPU speed work. The next actionable target is a serial prepared execution-block span, not another one-block prepared backend broadening pass.

## Supporting CPU Notes

- `gba-effect-block-parallel-build-plan.md`: paused/supporting build-pipeline plan. Resume after foreground prepared-block execution shape starts moving runtime KPIs.
- `arm7tdmi-execution-model-plan.md`: retired substrate note. The decode/block foundation mostly exists; do not treat it as an active ladder.
- `arm7tdmi-block-prefix-metadata-plan.md`: retired metadata note. Prefix metadata only matters if it feeds prepared block construction.
- `gba-runtime-chunk-scheduler-plan.md`: parked runtime-window note. Resume only as a prepared execution-block/span window contract, not as scheduler micro-polish.

## Other Plans

- `gba-porting-order.md`: default GBA bring-up sequence.
- `gba-ppu-renderer-plan.md`: PPU renderer plan.
- `gba-ppu-scaleout-plan.md`: PPU publication/scale-out plan.
- `app-desktop-performance-execution-plan.md`: desktop render performance execution plan.
- `app-desktop-shell-migration-plan.md`: desktop shell migration plan.

When plans conflict, prefer owner-visible capability and measured runtime movement over checklist completion.
