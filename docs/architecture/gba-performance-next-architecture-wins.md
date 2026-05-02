# GBA Performance Architecture Wins

This is the active short list for the next GBA performance sessions. It is profile-led, not history-led: completed direct-safe load/store lanes, Thumb stack/data block-transfer lanes, proof tokens, stale-proof rejection, and named boot-smoke counters are now baseline behavior rather than active tasks.

## Current Profile Read

Latest desktop profile (`app-desktop`, PID 14872, 2026-05-01) was captured before the most recent runtime-boundary cleanup and `push_no_lr` direct-safe lane. It still says the current architecture is correct enough to keep building on, but throughput is not where it needs to be. A fresh repo-local sampling profile could not be captured from this environment because the available Windows sampler requires admin privileges, so the current post-cleanup read below uses the existing boot-smoke performance counters until a new external desktop profile is available.

Desktop profile findings that still matter:

- Generic cached ARM7TDMI execution remains the largest bucket at about 42% total CPU. The direct-safe and register-only lanes are helping, but they still do not cover enough execution to make generic cached dispatch stop dominating.
- Runtime-boundary work got hotter, not colder. `service_runtime_step_cycles_with_proven_quiet_window` rose to about 16%, `service_runtime_step_cycles` to about 13%, `service_recorded_exact_runtime_boundary_cycle` to about 8.5%, `service_exact_runtime_boundary_cycle` to about 8.1%, `machine_local_runtime_quiet_window` to about 8.8%, and `next_non_low_power_scheduler_runtime_boundary` to about 7.5%.
- Broad live PPU/audio/timer/serial rechecks were the suspected backfire, but the latest boot-smoke counters show `live_reconcile=0` for Mario & Luigi idle after duplicate fresh-source reconciliation was removed. Reprofile desktop before investing deeply in runtime source-generation invalidation.
- Thumb block-data-transfer is still hot: generic Thumb opcode execution is about 10%, the decoded Thumb block-transfer executor is about 5.7%, block-transfer store is about 2.9%, and block-transfer load is about 2.1%. `push_no_lr` direct-safe coverage landed after this capture, so the next profile should verify whether residual block-transfer heat is mostly unsupported regions and edge cases.
- PPU/frame capture is now visible enough to keep on the board: visible scanline capture is about 7%, bitmap scanline output is about 5.9%, and object visibility caching is about 2.6%. Do not start here while CPU/runtime dominates, but it is no longer invisible.
- Linked-session orchestration is also visible in desktop captures: `run_linked_session_worker` is about 24.8% and `step_machines_into_outcomes` about 24%. If the capture has no cable-visible serial transfer, cross-machine windows are likely still too small.
- Host shell/startup costs are not the current issue. The desktop/UI path is below the emulator hot loop and should not distract from GBA machine/runtime work.

Latest comparable boot-smoke counter read (`Mario & Luigi - Superstar Saga`, idle, 2026-05-02, after the ROM `LDMIA` direct-safe contract) completed 5s with visible progress. Generic cached dispatch stayed about 1.36M instructions, register-only active-tail execution stayed about 1.76M, and direct-safe memory execution rose to about 595k. Runtime-boundary pressure remains high: about 1.53M quiet-window queries, 931k generic runtime flushes, 529k exact runtime cycles, and 64k failed eventless attempts. `live_reconcile` remained 0, so the next runtime work should continue block-owned deadline carry rather than broad runtime source-generation scaffolding. The focused ROM block-load slice removed the `load_multiple_writeback_no_pc` `game_pak_wait0` Thumb block-transfer miss bucket. Residual Thumb block-transfer direct-safe misses are now only `store_multiple_no_pc` in `io` with `unsupported_region`, which should stay conservative unless a focused MMIO contract proves otherwise.

Recent completed work is now baseline: duplicate fresh-source live reconciliation is gone, standard runtime-batched flushes reuse their proven quiet window, boot-smoke reports live-reconciliation source buckets, aligned `push_no_lr` shares the direct-safe Thumb stack-store lane, and WRAM code invalidation preserves the active block cursor when the touched page does not stale the current execution proof.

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
- Non-prebatchable instruction sources no longer request a pre-instruction runtime quiet-window proof when there is no pending runtime batch to flush.
- Carried quiet-window proofs can now service isolated IRQ-entry and audio-MMIO-replay scheduler stops as hardware-eventless advances without a fresh broad quiet-window query; low-power wake remains on the generic path. Audio-MMIO replay continuations also service replay-local runtime segments through the proven-window path instead of re-querying the broad runtime window.
- Direct IRQ-entry deadline cycle consumption now uses the same scheduler-only proof path, with live hardware-boundary rechecks falling back to generic runtime service when another boundary intervenes.
- One-cycle post-instruction exact-boundary service now reuses the already-queried instruction quiet-window proof for DMA-quiet/no-replay instructions instead of forcing a generic requery.
- Register-only active-tail run overruns now service the consumed run cycles through the carried quiet-window proof, avoiding a second broad runtime query when the step budget ends inside a proven window.
- Low-power IRQ-entry countdowns now reuse an explicit IRQ-entry deadline proof after the wake condition is already known, while low-power wake itself remains on the conservative generic path.
- Runtime-batch candidates that unexpectedly produce post-instruction DMA or audio-MMIO replay work now flush any pending batch and use the existing per-instruction runtime service instead of aborting the machine step.
- Aligned Thumb `push_no_lr` and `push_lr` stack stores share direct-safe block-transfer execution.
- WRAM writes invalidate only the touched code pages and clear the active block cursor only when the current block's execution proof goes stale. Direct-safe store lanes can carry their next tail cursor across unrelated-page WRAM writes.
- Thumb block-transfer direct-safe plan misses now record the same reason, address-region, and access-width diagnostics as Thumb load/store misses, so residual shape misses can be separated into unaligned, unsupported-operation, unsupported-region, surface-unavailable, cursor, and decode buckets.
- Thumb block-transfer direct-safe plan misses now also report joined shape/reason and shape/region buckets in boot-smoke output, so hot shape misses can be tied to specific region contracts or edge cases.

Keep special regions conservative by default. BIOS, MMIO, save memory, GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, and uncertain cartridge areas should not grant broad safe-region flags until each has focused contracts.

## Priority 1: Reprofile Runtime Boundary Costs

Goal: get a new desktop profile after the runtime-boundary cleanup slices so we do not optimize the stale pre-cleanup profile.

Status: partially satisfied by the post-cleanup boot-smoke counter read. Capture a true desktop CPU profile when an external sampler is available, but do not block the next implementation slice on it because live reconciliation stayed zero and runtime-boundary pressure remains high.

Remaining tasks:

- Capture a new comparable desktop CPU profile after commits `cacb6ba7`, `7385aa3c`, and `54418b9a`.
- Check whether `live_reconcile` remains near zero in desktop-like execution.
- Compare `service_runtime_step_cycles`, `service_runtime_step_cycles_with_proven_quiet_window`, `machine_local_runtime_quiet_window`, exact-boundary service, generic runtime flushes, and quiet-window queries against the last desktop profile.

Decision from current data: continue Priority 2 block-owned deadline work. If a future desktop profile shows nonzero `live_reconcile`, use the top source bucket to choose the first runtime-generation owner.

## Priority 2: Carry One Block-Owned Runtime Deadline

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let the block consume that budget, then service the boundary once.

This must build on Priority 1. The previous scheduler-only shortcut was unsafe because it bypassed live eventless-prefix reconciliation and could step past a timer boundary.

Tasks:

- Cache one conservative CPU execution deadline for a block attempt, covering PPU edges, timers, audio, serial/link, IRQ entry, low-power wake, DMA, audio MMIO replay, frame publication, and host observation.
- Store the deadline as a proof token with source generations, not as an unchecked cycle count.
- Extend the carried proven quiet-window model beyond the standard runtime-batched path so active-tail runs keep one block-owned runtime deadline across more exits and cursor transitions. First slice landed: unrelated-page WRAM writes preserve the active cursor and direct-safe store lanes can continue from their carried tail cursor when the current execution proof survives.
- Let IRQ-entry and audio-MMIO replay deadlines stop active-tail bursts without a fresh broad runtime-boundary query. First slices landed for the carried proof classifier, focused IRQ-entry coverage, low-power exclusion coverage, direct IRQ-entry deadline cycle consumption, and a real split-step audio-MMIO replay overrun regression.
- Reuse scheduler-only IRQ-entry proofs for low-power countdown continuation after wake has already been accepted. Landed slice: STOP wake IRQ entry reaches the vector with zero quiet-window queries, zero generic runtime flushes, and one proven eventless runtime flush during the countdown.
- Avoid asking for block-owned runtime proofs on instructions that cannot consume them, and avoid dropping proofs once they have been queried. Landed slices now skip pre-instruction quiet-window queries for non-prebatchable sources unless a pending runtime batch needs its cached proof, and reuse one-cycle exact-boundary proofs for DMA-quiet/no-replay instruction service.
- Keep moving active-tail deadline exits from generic runtime service to carried-proof service when a focused test can show the proof still covers the consumed cycles. Landed slice: register-only active-tail run overrun with a two-cycle budget performs one initial quiet-window query, one proven eventless flush, and zero generic runtime flushes.
- Service scheduler-only deadlines on conservative existing paths until each has focused tests.
- Fall back immediately for diagnostics, active serial/JoyBus, pending DMA/service work, low-power state, audio replay, uncertain invalidation, or simultaneous boundaries that lack regression coverage.

Done when `service_runtime_step_cycles_with_proven_quiet_window`, `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `service_exact_runtime_boundary_cycle`, and exact-boundary cycle counts fall during quiet ROM/WRAM execution.

## Priority 3: Explain Residual Thumb Block-Transfer Misses

Goal: decide whether remaining Thumb block-transfer heat is worth more lanes or should stay generic because it is region/edge-case limited.

Already baseline:

- Direct-safe `pop_no_pc` for aligned EWRAM/IWRAM stack loads.
- Direct-safe `push_no_lr` for aligned EWRAM/IWRAM stack stores.
- Direct-safe `push_lr` for aligned EWRAM/IWRAM stack stores.
- Direct-safe `store_multiple_no_pc` for aligned EWRAM/IWRAM store-multiple.
- Direct-safe `load_multiple_writeback_no_pc` for aligned EWRAM/IWRAM load-multiple without PC.
- Direct-safe `load_multiple_writeback_no_pc` for aligned Game Pak ROM word reads covered by the existing direct-safe ROM load surface and WAITCNT/prefetch timing generation proof.
- Compact accumulated timing for direct-safe block loads and stores.
- Thumb block-transfer shape counters in boot-smoke text and JSON output.
- Thumb block-transfer direct-safe miss diagnostics feed the existing direct-safe miss reason, region, and access-width counters.
- Joined shape diagnostics are available in boot-smoke JSON/text output.
- The latest Mario & Luigi idle read after the ROM `LDMIA` slice shows the former `load_multiple_writeback_no_pc` `game_pak_wait0` bucket is gone. Residual direct-safe Thumb block-transfer misses are `store_multiple_no_pc` in `io` with `unsupported_region`.

Tasks:

- Keep the focused ROM block-load contract narrow: aligned word-only `load_multiple_writeback_no_pc`, no PC loads, no base-in-list writeback ambiguity, and only surfaces accepted by the existing direct-safe ROM word proof.
- Treat `store_multiple_no_pc` `io` misses as conservative hardware-visible stores unless a focused MMIO contract proves otherwise.
- Move the next implementation slice back to Priority 2 runtime-boundary work unless a new profile shows a different top CPU bucket.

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
