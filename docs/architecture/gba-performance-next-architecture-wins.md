# GBA Performance Architecture Wins

This is the active performance and simplification plan. The last few hundred commits have not moved the owner-visible desktop profile enough. Treat that as a signal: the code is optimizing symptoms instead of changing the hot-path shape.

The goal is not more caches, more counters, more clever bypasses, or more one-off fast paths. The goal is to reduce GBA execution to the few representations that let the emulator skip whole ranges of work. The focused design for the new CPU path lives in `docs/architecture/gba-effect-execution-architecture.md`.

## Current Read

Latest desktop profile: `app-desktop`, PID 24744, supplied 2026-05-03. Treat this as the current four-GBA production baseline.

The profile is still dominated by live GBA CPU execution:

- Machine stepping: `GbaMachine::step_into_with_collection` ~96.9%, `execute_arm7tdmi_instruction_budget` ~96.7%, `run_machine_step_worker` ~73.8%.
- Cached ARM7TDMI dispatch: standard/cached execution source path ~39%, cached decoded instruction path ~39%, inner cached-dispatch closure ~28.6%.
- Runtime-boundary tax: proven runtime service ~16.5%, runtime-safe active-tail loop ~13.9%, instruction runtime boundaries ~11.3%, exact-boundary service ~8.4% and ~7.8%, quiet-window lookup ~5.5%, next scheduler boundary ~4.9%.
- Generic opcode work: Thumb opcode execution ~9.4%, register-only active-tail run ~8.6%, Thumb block-transfer execution ~5.6%.
- PPU/capture: PPU step/capture ~6.8%, visible scanline capture ~6.5%, bitmap scanline output/prep ~5.4% and ~5.2%.
- Unattributed native/copy cost: `vcruntime140.dll` buckets ~7.1%, ~3.2%, ~2.0%, and more ~1%; `memcpy` ~1.6%.

Do not celebrate counters that do not remove these buckets or improve four-GBA wall-clock behavior.

## The Three Things That Matter

### 1. Effect Tapes / Executable Spans

Hot execution must become "enter prepared effect tape, run until proof breaks" instead of "decode/dispatch/service one instruction at a time."

An effect tape is the GBA equivalent of Squalr's compact scan filter: one representation that covers a range by describing state effects under proof. It should contain:

- compact effect ops.
- fetch/timing facts.
- memory-region proof requirements.
- stop reasons: event boundary, cycle budget, DMA, IRQ, low-power, PC load, stale proof, self-modifying write, unsupported side effect.

The first useful version should be direct-safe memory-plan spans/effect tapes. A 2026-05-03 Mario & Luigi diagnostics probe saw `direct_safe_run_candidates=67713/186370/max15`, so there is real runway.

Done when `execute_next_arm7tdmi_instruction_with_*` and the cached-dispatch closure shrink materially.

### 2. Runtime Windows

Runtime-boundary work must become a span/window cost, not an instruction tax.

A runtime window is the GBA equivalent of Squalr's merged snapshot region: one range where the emulator can safely advance without rediscovering the same boundaries every instruction. It should represent:

- safe cycle budget.
- exact next eventful boundary.
- proof of which subsystems are quiet.
- focused re-entry state after DMA/event service.

Done when proven runtime service, instruction-boundary service, exact-boundary service, quiet-window lookup, and scheduler-boundary lookup fall together.

### 3. Shared ROM Facts

Four same-ROM machines must not discover the same immutable execution shape four times.

Shared ROM facts are the only multithreaded/off-CPU cache work that currently makes architectural sense. They may include:

- hot ROM PCs and span boundaries.
- decoded immutable ROM ops.
- span classifications.
- direct-safe plan requirements.
- immutable fetch/timing facts.

They must not include mutable machine state: WRAM, MMIO, timers, DMA, PPU, serial/link, IRQ, low-power state, or runtime-boundary service.

Done when repeated-ROM four-GBA sessions show real wall-clock/profile movement from shared preparation/import.

## Simplicity Plan

Refactor around the three shapes above. Delete or isolate machinery that only exists because execution is still per-instruction.

### Keep

- `ExecutableSpan`: the prepared range of decoded CPU work.
- `RuntimeWindow`: the proven range of safe runtime cycles.
- `SharedRomFacts`: immutable same-ROM metadata reused across machines.

### Collapse

- Active-tail, register-only tail, direct-safe instruction, cached decoded instruction, and runtime-safe stitch paths should become entry/fallback details for spans, not separate architectural layers.
- Runtime-boundary service helpers should converge on "open window, consume window, close/service boundary" instead of being called from every local fast path.
- Diagnostics should measure span/window/shared-fact wins, not spawn another permanent counter family for every failed idea.

### Delete Or Quarantine

- Micro-fast-paths that only shave one predicate or one failed probe.
- Duplicate cursor/proof carry paths that do not feed span execution.
- Long-lived diagnostics for experiments that already answered their question.
- Any new branch/control-flow batching attempt that cannot be expressed as an executable span with conservative stop reasons.

### Refactor Order

1. Carve the current giant step logic into clear files by responsibility:
   - instruction budget and machine stepping.
   - runtime window/open/consume/close.
   - active-tail/span execution.
   - runtime-boundary service.
   - diagnostics/counters.
2. Preserve behavior while carving. The first refactor win is readability and removing duplicate decision paths, not speed.
3. Introduce `ExecutableSpan` as a small type over existing direct-safe memory-plan continuation metadata.
4. Move the active-tail loop toward "try span, otherwise one instruction fallback."
5. Only then add shared ROM fact publication/import.

If a refactor does not make one of the three shapes easier to express, do not do it.

## Near-Term Execution Order

1. Refactor `emulation-gba-machine` stepping so span/window responsibilities are visible and separable.
2. Implement the smallest grouped direct-safe memory-plan span executor using the existing one-instruction direct-safe executor as the semantic core.
3. Collapse runtime-boundary service around spans.
4. Add shared ROM fact publish/import synchronously first, then move preparation off-CPU.
5. Attribute CRT/copy buckets after the execution shape is no longer dominated by per-instruction dispatch.
6. Optimize PPU only after CPU-shape work lands or stalls.

## Measurement Rules

- Use the four-GBA desktop profile as the production truth. Use one-GBA only for isolation.
- Use `app-headless gba-boot-smoke --gba-count 4 --step-collection live` for desktop-like wall-clock probes.
- Use diagnostics collection only when counters are needed.
- Compare wall-clock first: load time, first-frame time, visible progress/frame count, and desktop CPU profile movement.
- For span/window/shared-fact work, track span hit/miss, span length, fallback reasons, runtime-window cycles consumed, boundary service count, shared fact publish/import, and foreground wait.
- Do not reprofile after every cleanup. Reprofile after a complete refactor/shape slice.

## Guardrails

- Do not parallelize mutable emulated hardware ordering.
- Background/off-CPU work may prepare immutable ROM metadata only.
- Keep BIOS, MMIO, save/GPIO/RTC/EEPROM, palette, VRAM, OAM, PC loads, DMA, IRQ, serial/link, audio, low-power wake, and uncertain cartridge behavior conservative.
- Do not add more narrow direct-safe opcode variants unless they directly feed span execution.
- Do not spend another session on active-tail/cursor/decode micro-trims unless the change collapses into `ExecutableSpan`, `RuntimeWindow`, or `SharedRomFacts`.
- If interpreter spans cannot move the profile, revisit dynarec/JIT explicitly instead of spending another hundred commits on interpreter trivia.

## Recent Checkpoints

- `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-live.json`: release live four-GBA smoke, `VisibleProgress`, `load_ms=26`, `first_frame_ms=16`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-diagnostics.json`: `runtime_safe_stitches=257976`, split `register_run=83700`, `direct_safe_instruction=174274`, `generic_instruction=2`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-direct-safe-run-candidates.json`: direct-safe run candidates `67715/186338/max15`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-direct-safe-run-skip-register-probe.json`: reduced impossible `register_only_run_unavailable` probes from ~297k to `201695`; useful evidence, not a meaningful win.
