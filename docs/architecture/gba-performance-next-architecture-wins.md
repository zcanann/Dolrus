# GBA Performance Architecture Wins

This is the active performance plan. Keep it short. If a change does not attack an entire hot bucket, change execution shape, or improve four-GBA wall-clock behavior, it is probably not architecture-win work.

## Current Read

Latest desktop profile: `app-desktop`, PID 24744, supplied 2026-05-03. Treat this as the current four-GBA production baseline.

The emulator is still dominated by live GBA CPU execution. Recent micro-optimizations and diagnostic polish did not make a meaningful dent in owner-visible boot/performance. Stop nibbling. The big work is reducing per-instruction interpreter cost, reducing repeated runtime-boundary service, and avoiding four independent discoveries of the same ROM hot paths.

Top profile buckets:

- Whole machine CPU loop: `GbaMachine::step_into_with_collection` ~96.9%, `execute_arm7tdmi_instruction_budget` ~96.7%.
- Worker machine stepping: `run_machine_step_worker` ~73.8%. This is mostly real per-machine emulation work, not just thread overhead.
- Cached ARM7TDMI dispatch: standard/cached execution source path ~39%, cached decoded instruction path ~39%, inner cached-dispatch closure ~28.6%.
- Runtime-boundary tax: proven runtime service ~16.5%, runtime-safe active-tail loop ~13.9%, instruction runtime boundaries ~11.3%, exact-boundary service ~8.4% and ~7.8%, quiet-window lookup ~5.5%, next scheduler boundary ~4.9%.
- Generic opcode and active-tail execution: Thumb opcode execution ~9.4%, register-only active-tail run ~8.6%, Thumb block-transfer decode/execution ~5.6%.
- PPU/capture: PPU step/capture ~6.8%, visible scanline capture ~6.5%, bitmap scanline output/prep ~5.4% and ~5.2%, object visibility/cache ~2.2-2.3%.
- Unattributed native/copy cost: `vcruntime140.dll` buckets ~7.1%, ~3.2%, ~2.0%, and more ~1%; `memcpy` ~1.6%.

## 10x Work First

These are the only bets with plausible order-of-magnitude upside. Prefer them over local cleanup unless a cleanup directly enables one.

### 1. Execute Spans, Not Instructions

Goal: convert hot ROM/WRAM execution from per-instruction cached dispatch into prepared span execution.

What must change:

- Build executable spans that contain decoded op sequence, compact executor choices, fetch/timing facts, memory-region proof requirements, and runtime-cycle budget needs.
- Enter one span from an active block/source and execute multiple instructions before returning to generic dispatch.
- Ask runtime once for a safe cycle window, then consume it across the span until a proven boundary, overrun, DMA, IRQ, low-power, PC load, self-modifying write, or unsupported memory side effect stops execution.
- Keep direct-safe memory spans as the first practical version. A 2026-05-03 Mario & Luigi diagnostics probe saw `direct_safe_run_candidates=67713/186370/max15`, so there is real span runway.

Done when `execute_next_arm7tdmi_instruction_with_*` and the cached-dispatch closure shrink materially in the desktop profile.

### 2. Shared Hot-Span Preparation For Same-ROM Four-GBA Sessions

Goal: stop four machines from independently discovering and preparing identical immutable ROM execution shape.

This is the right form of off-CPU/multithreaded caching. Do not just parallelize existing decode for its own sake.

What must change:

- Record hot ROM PCs/spans from live execution.
- Background worker prepares shared immutable hot-span metadata for those ROM addresses.
- Machines import prepared spans and attach only their local mutable proof state, timing generations, runtime facts, and cursor handles.
- The worker may decode, classify, build span metadata, precompute direct-safe plan requirements, and publish immutable ROM facts. It must not touch WRAM/MMIO state, timers, DMA, PPU, serial/link, or machine-local runtime state.

Done when repeated-ROM four-GBA sessions no longer pay four independent hot-path discovery costs and desktop wall-clock/profile movement confirms it.

### 3. Runtime Boundary Amortization

Goal: make runtime-boundary work a span-level cost instead of an instruction-level tax.

What must change:

- Query a quiet/runtime window once for a span or batch.
- Carry exact eventful boundary facts through span execution.
- Service eventful boundaries without repeatedly rebuilding quiet-window proofs.
- Resume from post-DMA/post-event state without forced generic requery when a focused ordering proof allows it.

Done when proven runtime service, instruction-boundary service, exact-boundary service, quiet-window lookup, and scheduler-boundary lookup fall together.

### 4. Consider A Dynarec/JIT Only If Interpreter Spans Stall

Current target remains a block-threaded/direct-safe interpreter. But be honest: the classic 10x lever for this profile is generated code. If span execution plus shared hot-span prep cannot move the desktop baseline enough, revisit the no-JIT constraint explicitly instead of continuing micro-optimizations.

## Near-Term Execution Order

1. Implement the smallest grouped direct-safe memory-plan span executor.
   - Use existing one-instruction direct-safe execution as the semantic core first.
   - Share/extract the post-instruction service path rather than duplicating runtime-boundary, overrun, no-BIOS IRQ return, fetch-queue, cursor, and post-DMA behavior.
   - Preserve generic fallback on unsupported memory, stale proof, PC-changing load, low-power/IRQ, diagnostics, deadline, or cursor invalidation.

2. Add a shared ROM hot-span cache.
   - First version can be synchronous publish/import if that proves the shape.
   - Then add a background worker fed by observed hot PCs.
   - Measure foreground wait/miss/hit/publish counts separately from load time.

3. Collapse runtime-boundary service around spans.
   - Only after spans exist.
   - Avoid broad branch/control-flow batching; previous branch batching changed Mario & Luigi behavior.
   - Keep DMA/IRQ/serial/audio/low-power ordering conservative until each focused proof is in place.

4. Attribute CRT/copy buckets.
   - `vcruntime140.dll` and `memcpy` are too large to ignore, but do not guess.
   - Identify whether they are frame copies, small-array/proof movement, default/reset, block-transfer arrays, mapped memory helpers, or profiler artifacts.

5. Optimize PPU only after CPU-shape work has landed or stalls.
   - PPU is real, but CPU dispatch/runtime still dominates.
   - Target stable scanline/object/bitmap reuse, not presentation polish.

## Recent Checkpoints That Matter

- `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-live.json`: release live four-GBA smoke, `VisibleProgress`, `load_ms=26`, `first_frame_ms=16`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-diagnostics.json`: `runtime_safe_stitches=257976`, split `register_run=83700`, `direct_safe_instruction=174274`, `generic_instruction=2`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-direct-safe-run-candidates.json`: direct-safe run candidates `67715/186338/max15`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-direct-safe-run-skip-register-probe.json`: small follow-up reduced impossible `register_only_run_unavailable` probes from ~297k to `201695`; useful, but not a big win.
- Shared ROM decode pages, shared ROM block metadata, fast ROM detection, runtime-proof carry, direct-safe store/block-store proof carry, and solid-row presentation/copy work have landed. Treat them as baseline, not active big-bet work.

## Measurement Rules

- Use the four-GBA desktop profile as the production truth. Use one-GBA only for isolation.
- Use `app-headless gba-boot-smoke --gba-count 4 --step-collection live` for desktop-like wall-clock probes.
- Use diagnostics collection only when counters are needed.
- Compare wall-clock first: load time, first-frame time, visible progress/frame count, and desktop CPU profile movement.
- For span/shared-prep work, track span hit/miss/publish/import, background queue wait, prepared hot PCs, direct-safe span lengths, fallback reasons, and remaining cached-dispatch profile share.
- Do not celebrate counter movement unless it removes a desktop profile bucket or improves owner-visible wall-clock behavior.
- Do not reprofile after every tiny cleanup. Reprofile after a complete execution-shape slice.

## Guardrails

- Do not parallelize mutable emulated hardware ordering: MMIO, WRAM execution, PPU timing, DMA service, timers, audio, serial/link, IRQ delivery, low-power wake, or runtime-boundary service.
- Background/off-CPU work may prepare immutable ROM metadata only.
- Keep BIOS, MMIO, save/GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, PC loads, and uncertain cartridge behavior conservative until focused contracts prove otherwise.
- Do not add more narrow direct-safe opcode variants unless counters show a specific hot shape/region pair and it feeds span execution.
- Do not spend sessions on active-tail/cursor/decode micro-trims unless they are part of span execution.
- Do not optimize only for single-GBA isolation while the four-GBA desktop baseline is the product target.
