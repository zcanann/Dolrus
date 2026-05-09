# Architecture Plans

This directory is for living plans, performance logs, migration checklists, and phase-driven task documents. These files are allowed to change frequently as measurements and priorities change.

Durable rules and target architecture belong one directory up in `docs/architecture/`.

## Active Performance And Execution Plans

- `gba-performance-next-architecture-wins.md`: current GBA performance plan, measurement rules, and checkpoint log.
- `gba-effect-block-parallel-build-plan.md`: current Squalr-inspired plan for parallel prepared effect-block construction.

## Supporting Or Paused CPU Plans

- `arm7tdmi-execution-model-plan.md`: supporting decoded/block storage plan. Keep it as substrate for prepared effect blocks, not as the primary performance bet.
- `gba-runtime-chunk-scheduler-plan.md`: supporting runtime-window scheduler plan. Resume after prepared blocks cover enough foreground work for runtime-window tax to be the limiting cost.
- `arm7tdmi-block-prefix-metadata-plan.md`: paused legacy metadata plan. Do not resume unless it directly feeds prepared effect-block construction or a non-preparable range summary.

## GBA Bring-Up And Rendering Plans

- `gba-porting-order.md`: default GBA porting sequence.
- `gba-ppu-renderer-plan.md`: PPU renderer plan.
- `gba-ppu-scaleout-plan.md`: PPU publication/scale-out plan.

## Desktop Plans

- `app-desktop-performance-execution-plan.md`: desktop render performance execution plan.
- `app-desktop-shell-migration-plan.md`: desktop shell migration plan.
