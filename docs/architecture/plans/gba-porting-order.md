# GBA Porting Order

Status: bring-up plan.

This document gives agents a concrete bring-up sequence for GBA work so that ports happen in dependency order instead of by whichever file looks easiest first.

## Porting sequence

1. `emulation-arm-core`
2. `emulation-arm-interpreter`
3. `emulation-arm-arm7tdmi`
4. `emulation-common-bus`
5. `emulation-common-scheduler`
6. `emulation-gba-memory`
7. `emulation-gba-io`
8. `emulation-gba-interrupts`
9. `emulation-gba-timers`
10. `emulation-gba-dma`
11. `emulation-gba-input`
12. `emulation-gba-serial`
13. `emulation-gba-cartridge`
14. `emulation-gba-firmware`
15. `emulation-gba-audio`
16. `emulation-gba-ppu`
17. `emulation-gba-machine`
18. `emulation-gba-loader`
19. `emulation-gba-state`
20. `emulation-gba-link`

## Why this order exists

- CPU execution and shared timing contracts must exist before meaningful MMIO or machine-level integration.
- Memory and MMIO routing must exist before most devices can be wired in.
- Interrupts, timers, and DMA are core timing primitives that many later systems rely on.
- The machine layer comes after the hardware blocks so it becomes composition glue instead of a dumping ground.
- Loader, state, and link integration come after the single-console hardware path works.

## Porting rules

- Port behavior, not file names.
- Prefer one hardware seam at a time.
- Create Rust-native APIs before translating callers.
- Use `docs/architecture/mgba-to-dolrus-map.md` as the reference index for source discovery.
- If a source subsystem clearly spans multiple Dolrus crates, split it deliberately instead of forcing a 1:1 copy.

## Current CPU Execution Focus

The active GBA CPU task is no longer "make the ARM interpreter increment PC faster," "add one more prepared special case," or "parallelize analysis before execution is cheap." It is:

```text
pc/mode/generation -> prepared execution block handle -> cheap guard/lease -> execute or fall back
```

Immediate work:

- Follow `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
- Remove foreground prepared imports.
- Remove `Arc::make_mut` / clone-on-write from prepared execution image state.
- Make prepared storage coarse, pre-reserved, and generation-owned so arenas rarely grow.
- Delete sidecar graph machinery when it does not lead to a prepared execution block, a bulk backend, or a non-preparable range summary.
- Do not add foreground active-tail metadata probes as a substitute for prepared execution.
- Keep interpreter execution as the exact fallback effect, not the primary architecture.
