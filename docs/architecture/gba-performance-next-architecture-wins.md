# GBA Performance Next Architecture Wins

Purpose: capture the current four-GBA desktop profile read and turn it into architecture work that preserves independent machine semantics.

This note is intentionally small. The detailed working checklists stay in:

- `gba-runtime-chunk-scheduler-plan.md`
- `gba-ppu-renderer-plan.md`
- `gba-ppu-scaleout-plan.md`
- `arm7tdmi-execution-model-plan.md`
- `arm7tdmi-block-prefix-metadata-plan.md`

## Current Profile Read

After re-enabling four linked GBAs and wiring desktop audio output, the profile is still dominated by real emulation work:

- ARM7TDMI execution and instruction-budget stepping are the largest bucket.
- Runtime chunk recording and timer/audio/PPU boundary servicing are still large enough to deserve scheduler architecture work.
- PPU visible-frame capture is again a major bucket, currently with bitmap scanline paths showing prominently.
- The linked-session worker/coordinator cost is high enough that the session step quantum deserves a real model instead of a magic constant.

## Rejected: Shared Execution For Identical Machines

Do not optimize four repeated ROM launches by running one GBA and mirroring its state or outputs into the other GBAs.

That conflicts with the product model:

- the four GBAs represent four independent physical devices;
- they must be able to diverge through input, serial, save state, cartridge behavior, or faults;
- one console crashing, stalling, or running corrupted code must not imply the others did the same thing;
- eventual four-player co-op style sessions need machine-accurate independence, not a presentation shortcut.

Acceptable sharing is limited to immutable or host-owned facts that do not collapse machine identity, such as shared ROM bytes, ROM metadata, or read-only decoded facts that are invalidated and consumed under each machine's own execution contract.

## 1. Runtime Session Step Windows

The current desktop runtime slices elapsed cycles with a fixed `4096` cycle step cap. Treat that as a smell, not as a performance knob to blindly raise.

The proper model is a synchronization-window scheduler:

- Each machine still owns its CPU, PPU, timer, audio, DMA, IRQ, serial, and memory state.
- The session asks, "what is the next cross-machine or host-visible boundary?" before choosing the next batch window.
- Boundaries that can force a small window include active serial/link transfer edges, JoyBus host work, input sampling points, audio publication pressure, completed-frame publication, pause/stop requests, and diagnostic/tracing modes.
- When link and host-sensitive boundaries are idle, the session can step a larger window without changing hardware behavior inside each machine.
- When link activity appears, the window contracts back to the exact synchronization cadence required by the link model.

The implementation should not live as a bigger constant. It should expose a small session-level policy that derives the next step window from topology, active link state, host publication deadlines, and each machine's existing runtime boundary model.

## 2. PPU Render And Publication Scale-Out

The PPU target is not just "make the current pixel resolver faster." The target is to make visible-frame capture cheap enough that several GBAs can run next to GC/Wii work.

The current profile points at bitmap scanline output, but the same rule applies across modes:

- keep PPU timing exact even if host presentation is late or skipped;
- separate hardware stepping from host-visible publication;
- render common display modes through mode-specific row paths rather than one planner-heavy generic pixel query;
- write directly into reusable scanline/frame storage when the output path only needs colors;
- keep richer query surfaces available for tests and debugging, but do not let them shape the live capture path;
- treat Mode 4, Mode 5, affine, and object-heavy cases as first-class scale-out targets after the existing Mode 0 work.

Frame dropping is acceptable only at the host publication layer. It must never mean skipping PPU state evolution, scanline timing, HBlank/VBlank edges, DMA trigger timing, IRQ timing, or memory-visible effects.

## 3. ARM7TDMI Execution Architecture

The CPU work needs a writeup-driven implementation path because the tempting shortcuts are exactly where emulator correctness goes to die.

The next CPU win should remain interpreter-first:

- no JIT yet;
- no speculative runahead through unknown hardware fences;
- no fused semantics that skip instruction retirement visibility;
- no stale decoded facts after writable executable memory changes.

The viable structural direction is to make decoded block storage answer more control questions up front:

- where the next PC write, mode change, slow-path op, memory-touching op, or runtime fence is;
- how much straight-line work is safe before the runtime loop must reconcile timing and device boundaries;
- which cached facts are invalidated by page-local executable writes.

This is a block-metadata and retirement-loop problem, not a "turn one helper from 3% to 2%" problem. The success signal is a profile shift out of repeated peek/classify/deadline bookkeeping while preserving the existing machine-visible timing contract.

## Execution Order

1. Document and then implement adaptive session step windows.
2. Continue PPU mode-specific row/capture work, starting from the mode paths that dominate the next profile.
3. Use the ARM7TDMI block metadata plan for the CPU path once the session and PPU scale-out work stop being the obvious larger categories.

Reprofile after one structural pass lands. Do not iterate on tiny isolated helper tweaks while these architecture buckets remain this loud.
