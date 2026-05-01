# GBA Performance Architecture Wins

This is the active short list for the next GBA performance sessions. It is profile-led, not history-led: completed direct-safe load/store lanes, Thumb stack/data block-transfer lanes, proof tokens, stale-proof rejection, and named boot-smoke counters are now baseline behavior rather than active tasks.

## Current Profile Read

Latest desktop profile (`app-desktop`, PID 14872, 2026-05-01) says the current architecture is correct enough to keep building on, but the recent safety work has not paid for itself yet. We are on track conceptually, but not on throughput.

Compared with the previous desktop profile:

- Generic cached ARM7TDMI execution remains the largest bucket at about 42% total CPU. The direct-safe and register-only lanes are helping, but they still do not cover enough execution to make generic cached dispatch stop dominating.
- Runtime-boundary work got hotter, not colder. `service_runtime_step_cycles_with_proven_quiet_window` rose to about 16%, `service_runtime_step_cycles` to about 13%, `service_recorded_exact_runtime_boundary_cycle` to about 8.5%, `service_exact_runtime_boundary_cycle` to about 8.1%, `machine_local_runtime_quiet_window` to about 8.8%, and `next_non_low_power_scheduler_runtime_boundary` to about 7.5%.
- This confirms the backfire: broad live PPU/audio/timer/serial rechecks restored correctness, but they are now being paid repeatedly in the instruction hot loop. The next win is to replace those broad rechecks with versioned fact invalidation, not to add another ad hoc proof helper.
- Thumb block-data-transfer is still hot: generic Thumb opcode execution is about 10%, the decoded Thumb block-transfer executor is about 5.7%, block-transfer store is about 2.9%, and block-transfer load is about 2.1%. The existing POP/PUSH/STM/LDM direct-safe lanes are useful but not enough.
- PPU/frame capture is now visible enough to keep on the board: visible scanline capture is about 7%, bitmap scanline output is about 5.9%, and object visibility caching is about 2.6%. Do not start here while CPU/runtime dominates, but it is no longer invisible.
- Linked-session orchestration is also visible in desktop captures: `run_linked_session_worker` is about 24.8% and `step_machines_into_outcomes` about 24%. If the capture has no cable-visible serial transfer, cross-machine windows are likely still too small.
- Host shell/startup costs are not the current issue. The desktop/UI path is below the emulator hot loop and should not distract from GBA machine/runtime work.

Latest comparable boot-smoke counter read (`Mario & Luigi - Superstar Saga`, idle, 2026-05-01, after proven exact-boundary prefix recheck and named region diagnostics) completed 5s with 293 visible frame updates. Generic cached dispatch was about 1.56M instructions, register-only active-tail execution about 1.67M, and direct-safe memory execution about 482k. Runtime-boundary pressure remained high: about 3.19M quiet-window queries, 1.38M generic runtime flushes, 523k exact runtime cycles, and 69.0k failed eventless attempts. Top direct-safe miss regions were `io`, `game_pak_wait0`, `ewram`, `save_or_gpio`, and `iwram`.

Newest implementation slice: fresh eventful/scheduler boundary construction no longer performs a second live PPU/audio/timer/serial reconciliation after asking those same sources directly. Cached boundary uses still keep the live reconciliation safety net. Boot-smoke diagnostics now report `live_reconcile` plus per-source buckets (`ppu`, `audio`, `timer`, `serial`), so the next smoke/profile can tell whether remaining cached-boundary churn is real invalidation pressure or just stale proof plumbing.

Post-slice boot smoke (`Mario & Luigi - Superstar Saga`, idle, 5s, 2026-05-01) stayed visible-progress stable with 294 visible frame updates. It reported `live_reconcile=0`, which means this scenario was paying duplicate fresh-source checks rather than cached-boundary correction. The next desktop profile should tell whether this removes the `record_live_eventful_runtime_boundary_source_candidates` backfire in the heavier capture path.

Follow-up slice: standard runtime-batched instruction flushes now carry their already-proven quiet window into runtime service, matching the runtime-safe active-tail path. A comparable 5s Mario & Luigi idle smoke stayed visible-progress stable with 296 visible frame updates. Generic runtime flushes fell from about 1.38M to about 1.16M, quiet-window queries fell from about 3.19M to about 2.97M, and proven runtime flushes rose from about 565k to about 789k. This is a real step toward block-owned runtime deadlines, but exact runtime boundary cycles still sit around 522k and remain a priority.

Thumb block-transfer follow-up: aligned `push_no_lr` now shares the direct-safe stack-store lane with `push_lr`. A comparable 5s Mario & Luigi idle smoke stayed visible-progress stable with 295 visible frame updates, direct-safe memory-plan execution rose from about 482k to about 487k, and `push_no_lr` dropped out of the top generic Thumb block-transfer shapes. It still appears in register-only miss counters because it is memory-writing, but that miss can now fall through to direct-safe block-transfer execution.

## Direction: Region Fact Execution Model

Goal: converge direct-safe execution, block reuse, runtime-boundary proofs, and memory/timing invalidation into one region-fact model.

Working model:

- Treat the virtual address space as normalized regions with stable base/size identity.
- Attach fact state to each region: direct readable, direct writable, executable, side-effect-free read, side-effect-free write, invalidates code on write, timing class, prefetch/waitstate generation, and hardware-observation hazards.
- Let block/direct-safe executors request proof tokens from this map instead of open-coding address-region checks in every opcode lane.
- Store proof tokens and generation IDs in block plans so stale region facts are rejected cheaply when memory or timing state changes.
- Invalidate or bump region generations on executable WRAM writes, WAITCNT/prefetch changes, MMIO writes that alter hardware timing, cartridge mapping changes, and any PPU/audio/timer/serial/link state change that makes a previously safe runtime proof uncertain.

This does not mean regions execute themselves. A fast block still needs three simultaneous proofs:

- Memory facts: the accessed regions are safe for the requested fetch/load/store width and timing class.
- Instruction facts: the decoded opcode shape has a compact executor with exact semantics for the proven region facts.
- Runtime facts: no PPU, timer, audio, DMA, IRQ, serial/link, publication, low-power, or host-observation boundary interrupts the cycle span.

Current baseline:

- Direct-safe load/store plans store typed proof tokens.
- Thumb/ARM single-memory plans ask one helper for proof.
- Thumb block-transfer lanes use the same WRAM-only proof filter for load/store surfaces.
- Cached blocks carry execution-region proof with lane-local address range, page generation, and per-block fetch flags.
- Direct-safe memory proof tokens carry region fact flags, WRAM code-generation stamps, and waitstate timing generation IDs.
- Direct-safe single-memory plans validate carried proof tokens at the execution boundary before consuming an active-tail cursor.
- Fresh eventful/scheduler runtime-boundary construction avoids duplicate live source reconciliation.
- Cached runtime-boundary reconciliation has named performance counters by live source.
- Standard runtime-batched instruction flushes now reuse their current proven quiet window instead of forcing an immediate generic runtime-boundary re-query.

Keep special regions conservative by default. BIOS, MMIO, save memory, GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, and uncertain cartridge areas should not grant broad safe-region flags until each has focused contracts.

## Priority 1: Replace Broad Runtime Rechecks With Versioned Facts

Goal: keep the correctness restored by live boundary reconciliation without paying full PPU/audio/timer/serial queries on every hot-loop proof use.

Why first: the latest desktop profile shows runtime-boundary functions regressed into the main bottleneck cluster. More opcode lanes will not pay off if every run still bounces through broad live deadline reconciliation.

Tasks:

- Add generation/freshness state for runtime-boundary facts, parallel to memory-region proof generations.
- Identify which writes/state transitions actually invalidate PPU phase, frame-publication, audio, timer, serial/link, IRQ-entry, low-power, DMA, and audio-MMIO replay deadlines.
- Reprofile desktop with this slice before building more runtime-generation machinery; if `live_reconcile` stays near zero but boundary functions remain hot, prioritize block-owned deadlines over source-generation invalidation.
- If desktop `live_reconcile` is nonzero, use the top source bucket to choose the first generation owner instead of guessing.
- Replace cached-boundary live candidate recording and live re-query paths with cheap generation checks where the invalidation source is known.
- Keep the current live recheck fallback for unknown or simultaneous boundary cases until each has focused regression coverage.
- Split exact eventful-boundary service from scheduler-only deadlines so a scheduler-only proof can be rejected or consumed without recomputing unrelated PPU/audio/timer candidates.
- Add stale runtime-fact rejection counters once generation tokens exist; keep them distinct from the current live-reconciliation counters.

Done when `machine_local_runtime_quiet_window`, `batchable_instruction_runtime_quiet_window`, `next_non_low_power_scheduler_runtime_boundary`, cached-boundary live reconciliation, and exact-boundary service fall in a comparable desktop profile without losing boot-smoke stability.

## Priority 2: Carry One Block-Owned Runtime Deadline

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let the block consume that budget, then service the boundary once.

This must build on Priority 1. The previous scheduler-only shortcut was unsafe because it bypassed live eventless-prefix reconciliation and could step past a timer boundary.

Tasks:

- Cache one conservative CPU execution deadline for a block attempt, covering PPU edges, timers, audio, serial/link, IRQ entry, low-power wake, DMA, audio MMIO replay, frame publication, and host observation.
- Store the deadline as a proof token with source generations, not as an unchecked cycle count.
- Extend the carried proven quiet-window model beyond standard runtime batching so active-tail runs can keep one block-owned runtime deadline across more exits and cursor transitions.
- Let IRQ-entry and audio-MMIO replay deadlines stop active-tail bursts without a fresh broad runtime-boundary query.
- Service scheduler-only deadlines on conservative existing paths until each has focused tests.
- Fall back immediately for diagnostics, active serial/JoyBus, pending DMA/service work, low-power state, audio replay, uncertain invalidation, or simultaneous boundaries that lack regression coverage.

Done when `service_runtime_step_cycles_with_proven_quiet_window`, `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `service_exact_runtime_boundary_cycle`, and exact-boundary cycle counts fall during quiet ROM/WRAM execution.

## Priority 3: Explain Residual Hot Thumb Block Transfers

Goal: make the block runner cover the hot stack/data movement shapes that are still falling back through generic Thumb block-data-transfer dispatch.

Already baseline:

- Direct-safe `pop_no_pc` for aligned EWRAM/IWRAM stack loads.
- Direct-safe `push_no_lr` for aligned EWRAM/IWRAM stack stores.
- Direct-safe `push_lr` for aligned EWRAM/IWRAM stack stores.
- Direct-safe `store_multiple_no_pc` for aligned EWRAM/IWRAM store-multiple.
- Direct-safe `load_multiple_writeback_no_pc` for aligned EWRAM/IWRAM load-multiple without PC.
- Compact accumulated timing for direct-safe block loads and stores.
- Thumb block-transfer shape counters in boot-smoke text and JSON output.

Next tasks:

- Reprofile or inspect counters to explain why the desktop profile still spends about 5.7% in decoded Thumb block-transfer execution.
- Distinguish residual generic cases by shape plus region: unsupported special regions, `io`, `game_pak_wait0`, `save_or_gpio`, unaligned bases, PC-in-list, empty-list, base-in-list writeback skip, or cases that never reach active-tail direct-safe planning.
- If the hot misses are ordinary `game_pak_wait0` ROM reads with safe timing, add a focused region-fact contract before adding a lane.
- If the hot misses are edge cases, leave them generic and move to runtime/PPU work.

Done when `execute_thumb_opcode_with_optional_cached_decoded_instruction` and Thumb block-data-transfer helpers fall substantially in steady-state profiles for ROMs dominated by WRAM stack and data movement.

## Priority 4: Keep Block Cursors And Decode Facts Hot

Goal: pay block lookup and decode-cache costs once per run, not once per instruction-shaped step.

Tasks:

- Carry a block-owned cursor through active-tail execution and advance it locally until an exit condition invalidates the run.
- Keep compact decoded op metadata next to the block tail cursor for direct-safe lanes.
- Avoid reconstructing cached instruction fetch facts when the block plan already owns equivalent compact timing data.
- Keep full decoded instruction lookup for fallback, diagnostics, invalidation-sensitive exits, and uncommon op families.
- Add regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, and control-flow exits.

Done when active-tail cursor lookup, block slot lookup, decoded op slab lookup, and cached decoded instruction lookup stop being visible costs during safe ROM/WRAM block runs.

## Priority 5: Widen Independent Linked-Session Windows

Goal: stop forcing independent GBAs through unnecessarily small cross-machine step windows.

Why now: linked-session worker and `step_machines_into_outcomes` are visible in the latest desktop profile. If no active cable-visible serial transfer exists, those windows are probably too narrow.

Tasks:

- Let independent GBAs run independently until serial/JoyBus/topology/TAS/debug/publication requirements force synchronization.
- Lift linked-session caps only after every machine proves a cross-machine quiet window.
- Test that guest-started serial transfers land on the same emulated cycle under different allowed step windows.
- Keep host publication cadence deterministic and bounded so desktop output still updates predictably.

Done when linked-session stepping stops appearing as a major contributor for sessions with no active cable-visible transfer.

## Priority 6: Prepare PPU Scanline Work, Then Optimize It

Goal: improve visible-frame cost after CPU/runtime pressure stops dominating.

The latest desktop profile shows visible scanline capture, bitmap scanline output, and object visibility caching. Keep this behind runtime/block work unless a newer capture shows PPU has become the top steady-state bottleneck.

Likely targets:

- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each avoids irrelevant per-scanline setup.
- Reuse bitmap run/pixel cache state across stable scanlines where display registers and backing memory are unchanged.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation.

Done when PPU scanline capture remains the largest remaining bottleneck after generic CPU dispatch and runtime-boundary costs have fallen.

## Priority 7: Keep Thumb Load/Store Coverage Profile-Led

Goal: avoid adding more narrow single-load variants unless counters show they cover real remaining workload.

Already baseline:

- Direct-safe aligned Thumb immediate-offset and register-offset word stores to EWRAM/IWRAM.
- Direct-safe aligned Thumb immediate-offset and register-offset byte, halfword, and word loads to EWRAM/IWRAM.
- Direct-safe aligned Thumb immediate-offset and register-offset byte and halfword stores to EWRAM/IWRAM.
- Executable WRAM direct-safe stores invalidate affected block plans and stop the carried active-tail cursor before another cached execution can observe stale code.

Next tasks:

- Do not add more EWRAM/IWRAM direct-safe load/store shapes until a broader ROM sample shows supported-region misses are hot.
- If Thumb load/store remains hot after runtime and block-transfer work, add a shape-by-region summary or a tiny special-case lane only for a measured region class.
- Start with ROM `game_pak_wait0` halfword/word reads only if they are proven common, side-effect-free, and timing-stable under WAITCNT/prefetch generation checks.
- Keep ROM byte loads, MMIO, save/GPIO/RTC/EEPROM, palette/VRAM/OAM, unaligned behavior, and open-bus-like regions generic unless each gets a focused contract.

Done when new captures show a specific Thumb load/store shape/region pair is hot enough to justify another direct-safe lane, or when the existing unsupported-region misses are intentionally left generic.

## Defer

- Do not start a JIT plan. The target remains a block-threaded interpreter with direct safe surfaces.
- Do not skip hardware-visible PPU/audio/timer/DMA timing for presentation speed.
- Do not reintroduce scheduler-only fast paths that bypass eventless-prefix reconciliation.
- Do not add more narrow direct-safe ARM load variants until counters show they are hot.
- Do not add more proof helpers without a generation/invalidation story.
- Reprofile after a complete priority slice, not after each helper-level cleanup.
