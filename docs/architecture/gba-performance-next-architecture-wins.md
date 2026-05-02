# GBA Performance Architecture Wins

This is the active short list for the next GBA performance sessions. It is profile-led, not history-led: completed direct-safe load/store lanes, Thumb stack/data block-transfer lanes, proof tokens, stale-proof rejection, and named boot-smoke counters are now baseline behavior rather than active tasks.

## Current Profile Read

Latest desktop profile (`app-desktop`, PID 2696, supplied 2026-05-02) was captured after the recent runtime-boundary cleanup slices and focused Thumb block-transfer direct-safe work, including ROM `LDMIA`. It keeps the same broad shape as the boot-smoke counters: the emulator is making visible progress, but CPU time is still dominated by ARM7TDMI execution, runtime-boundary service, and linked-session stepping rather than desktop shell overhead.

Desktop profile findings that still matter:

- Generic cached ARM7TDMI execution remains the largest bucket at about 42% total CPU. Direct-safe and register-only lanes are helping, but generic cached dispatch still dominates enough that block/runtime work should stay ahead of display polish.
- Runtime-boundary work is still the clearest architecture tax. `service_runtime_step_cycles_with_proven_quiet_window` is about 18.6%, `service_instruction_runtime_boundaries` about 15.7%, `service_recorded_exact_runtime_boundary_cycle` about 8.1%, `service_exact_runtime_boundary_cycle` about 7.5%, `machine_local_runtime_quiet_window` about 6.4%, and `next_non_low_power_scheduler_runtime_boundary` about 5.5%.
- Broad live PPU/audio/timer/serial rechecks were the suspected backfire, but the latest boot-smoke counters show `live_reconcile=0` for Mario & Luigi idle after duplicate fresh-source reconciliation was removed. Reprofile desktop before investing deeply in runtime source-generation invalidation.
- Thumb block-data-transfer is still visible: generic Thumb opcode execution is about 10.8%, decoded Thumb block-transfer about 6.5%, block-transfer store about 3.5%, and block-transfer load about 2.2%. The ROM `LDMIA` miss bucket is gone, so residual block-transfer work is mostly hardware-visible store behavior and should not displace runtime-boundary work.
- Linked-session orchestration is now a near-term follow-up: `run_linked_session_worker` is about 23.5% and `step_machines_into_outcomes` about 22.7%. If the capture has no cable-visible serial transfer, cross-machine windows are likely still too small.
- Block cursor/decode lookup costs are visible enough to be the next CPU-side cleanup after one more runtime-boundary slice: cached decoded instruction lookup, active-tail cursor lookup, and decode-cache lookup are each visible in the 2-4% range.
- PPU/frame capture is visible enough to keep on the board: visible scanline capture is about 6.3%, bitmap scanline output about 5%, and object visibility caching about 2.2%. Do not start here while CPU/runtime and linked-session costs dominate, but it is no longer invisible.
- Host shell/startup costs are not the current issue. The desktop/UI path is below the emulator hot loop and should not distract from GBA machine/runtime work.

Latest comparable boot-smoke counter read (`Mario & Luigi - Superstar Saga`, idle, 2026-05-02, after carried quiet-window proof reuse) completed 5s with visible progress. Generic cached dispatch stayed about 1.36M instructions, register-only active-tail execution stayed about 1.76M, and direct-safe memory execution stayed about 593k. Runtime-boundary pressure remains high: about 1.54M quiet-window queries, 936k generic runtime flushes, 529k exact runtime cycles, and 64k failed eventless attempts. `live_reconcile` remained 0, so the next runtime work should continue block-owned deadline carry rather than broad runtime source-generation scaffolding. The focused ROM block-load slice removed the `load_multiple_writeback_no_pc` `game_pak_wait0` Thumb block-transfer miss bucket. Residual Thumb block-transfer direct-safe misses are now only `store_multiple_no_pc` in `io` with `unsupported_region`, which should stay conservative unless a focused MMIO contract proves otherwise.

Recent completed work is now baseline: duplicate fresh-source live reconciliation is gone, standard runtime-batched flushes reuse their proven quiet window, boot-smoke reports live-reconciliation source buckets, aligned `push_no_lr` shares the direct-safe Thumb stack-store lane, and WRAM code invalidation preserves the active block cursor when the touched page does not stale the current execution proof.

Carried quiet-window proofs can now be reused by the next prebatchable instruction when no batched cycles are pending, and the runtime-safe active-tail loop mutates the caller-owned proof instead of a copy. Runtime paths that advance hardware without consuming the carried proof now clear it before falling back to generic service, DMA service, or audio-MMIO replay.

## Remaining Task Order

Execute the remaining work in this order unless a newer profile clearly changes the top buckets:

1. **Carry one block-owned runtime deadline across more active-tail/direct-safe exits.** This is still the highest CPU tax and the best match for both the desktop profile and boot-smoke counters.
2. **Widen independent linked-session windows.** Linked stepping is now large enough to address after one more runtime-boundary slice, especially for sessions with no cable-visible serial transfer.
3. **Keep block cursors and decode facts hot.** Cursor/decode lookup costs are visible and should be reduced once runtime service is less dominant.
4. **Prepare PPU scanline work, then optimize it.** Visible scanline capture, bitmap output, and object visibility are real but secondary to CPU/runtime and linked-session costs.
5. **Watch residual Thumb block-transfer misses, but do not chase IO stores yet.** The safe ROM block-load bucket is gone; residual `store_multiple_no_pc` IO misses should remain generic without a focused MMIO contract.
6. **Keep Thumb load/store coverage profile-led.** Add new direct-safe load/store shapes only after a broad sample shows a specific shape/region pair is hot enough to justify the contract.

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
- Register-only active-tail run overruns now service the consumed run cycles through the carried quiet-window proof, and overrun-only follow-up steps can use a scheduler-checked overrun proof instead of requerying the broad runtime quiet window when no audio replay or earlier scheduler deadline is pending.
- Low-power IRQ-entry countdowns now reuse an explicit IRQ-entry deadline proof after the wake condition is already known, while low-power wake itself remains on the conservative generic path.
- Runtime-batch candidates that unexpectedly produce post-instruction DMA or audio-MMIO replay work now flush any pending batch and use the existing per-instruction runtime service instead of aborting the machine step.
- Live desktop linked-session stepping now gives single-console sessions a wider quiet step window without asking the orchestrator for cross-machine quiet state, and can widen or contract multi-console Normal8/Normal32 sessions when the orchestrator proves an idle serial-start completion deadline. The proof uses the fastest guest-startable transfer timing for the current serial mode, not only the currently configured transfer timing. Multiplayer start propagation now preserves elapsed owner-prepared countdown when machine 0 has already advanced, but idle Multiplayer quiet-window widening remains conservative until guest-start timing is step-stable. Active serial transfers, pending JoyBus host work, unsupported serial modes, and deterministic diagnostics remain on the conservative window; diagnostics also skip the cross-machine quiet-state lookup because their conservative cap is already forced.
- Linked-session completed-frame publication now writes frame publications and frame events directly into the caller-owned step outcome, avoiding a temporary publication vector and an extra completed-frame snapshot clone on live frame handoff. The live worker also hoists its immutable public-diagnostics policy bit out of the inner stepping loop. Tiny linked-session steps up to the current Normal8/Normal32 serial-start proof limits now use a serial fallback instead of paying helper-thread channel handoff overhead. Quiet-window checks avoid building a pending JoyBus request vector when they only need to know whether one exists.
- Aligned Thumb `push_no_lr` and `push_lr` stack stores share direct-safe block-transfer execution.
- WRAM writes invalidate only the touched code pages and clear the active block cursor only when the current block's execution proof goes stale. Direct-safe store lanes can carry their next tail cursor across unrelated-page WRAM writes.
- Thumb block-transfer direct-safe plan misses now record the same reason, address-region, and access-width diagnostics as Thumb load/store misses, so residual shape misses can be separated into unaligned, unsupported-operation, unsupported-region, surface-unavailable, cursor, and decode buckets.
- Thumb block-transfer direct-safe plan misses now also report joined shape/reason and shape/region buckets in boot-smoke output, so hot shape misses can be tied to specific region contracts or edge cases.

Keep special regions conservative by default. BIOS, MMIO, save memory, GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, and uncertain cartridge areas should not grant broad safe-region flags until each has focused contracts.

## Profile Baseline: Runtime Boundary Costs

Goal: keep a current measurement baseline so implementation work does not optimize stale pre-cleanup costs.

Status: satisfied for the current ordering by the latest desktop CPU profile and the post-ROM-`LDMIA` Mario & Luigi boot-smoke counter read. Capture another desktop profile after a complete runtime-boundary or linked-session slice, but do not block the next implementation slice on more measurement because runtime-boundary pressure remains high and `live_reconcile` stayed zero.

Future measurement tasks:

- After the next full runtime-boundary slice, compare `service_runtime_step_cycles_with_proven_quiet_window`, `service_instruction_runtime_boundaries`, `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, `machine_local_runtime_quiet_window`, generic runtime flushes, and quiet-window queries against PID 2696.
- Check whether `live_reconcile` remains near zero in desktop-like execution.
- After linked-session work, compare `run_linked_session_worker` and `step_machines_into_outcomes` against PID 2696.

Decision from current data: continue Priority 1 block-owned deadline work. If a future desktop profile shows nonzero `live_reconcile`, use the top source bucket to choose the first runtime-generation owner.

## Priority 1: Carry One Block-Owned Runtime Deadline

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let the block consume that budget, then service the boundary once.

The previous scheduler-only shortcut was unsafe because it bypassed live eventless-prefix reconciliation and could step past a timer boundary.

Tasks:

- Cache one conservative CPU execution deadline for a block attempt, covering PPU edges, timers, audio, serial/link, IRQ entry, low-power wake, DMA, audio MMIO replay, frame publication, and host observation.
- Store the deadline as a proof token with source generations, not as an unchecked cycle count.
- Extend the carried proven quiet-window model beyond the standard runtime-batched path so active-tail runs keep one block-owned runtime deadline across more exits and cursor transitions. First slice landed: unrelated-page WRAM writes preserve the active cursor and direct-safe store lanes can continue from their carried tail cursor when the current execution proof survives.
- Let IRQ-entry and audio-MMIO replay deadlines stop active-tail bursts without a fresh broad runtime-boundary query. First slices landed for the carried proof classifier, focused IRQ-entry coverage, low-power exclusion coverage, direct IRQ-entry deadline cycle consumption, and a real split-step audio-MMIO replay overrun regression.
- Reuse scheduler-only IRQ-entry proofs for low-power countdown continuation after wake has already been accepted. Landed slice: STOP wake IRQ entry reaches the vector with zero quiet-window queries, zero generic runtime flushes, and one proven eventless runtime flush during the countdown.
- Avoid asking for block-owned runtime proofs on instructions that cannot consume them, and avoid dropping proofs once they have been queried. Landed slices now skip pre-instruction quiet-window queries for non-prebatchable sources unless a pending runtime batch needs its cached proof, and reuse one-cycle exact-boundary proofs for DMA-quiet/no-replay instruction service.
- Reuse remaining carried quiet-window proofs across zero-batch prebatch boundaries, while clearing them on non-prebatchable, DMA, audio-replay, or generic fallback paths that advance runtime without consuming the proof.
- Keep moving active-tail deadline exits from generic runtime service to carried-proof service when a focused test can show the proof still covers the consumed cycles. Landed slices: register-only active-tail run overrun with a two-cycle budget performs one initial quiet-window query, one proven eventless flush, and zero generic runtime flushes; the overrun-only follow-up step also services its remaining cycles with zero quiet-window queries and zero generic runtime flushes when scheduler-only deadlines do not intervene.
- Service scheduler-only deadlines on conservative existing paths until each has focused tests.
- Fall back immediately for diagnostics, active serial/JoyBus, pending DMA/service work, low-power state, audio replay, uncertain invalidation, or simultaneous boundaries that lack regression coverage.

Done when `service_runtime_step_cycles_with_proven_quiet_window`, `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `service_exact_runtime_boundary_cycle`, and exact-boundary cycle counts fall during quiet ROM/WRAM execution.

## Priority 2: Widen Independent Linked-Session Windows

Goal: stop forcing independent GBAs through unnecessarily small cross-machine step windows.

Why now: linked-session worker and `step_machines_into_outcomes` are very visible in the latest desktop profile. Do this after one more runtime-boundary slice unless a newer profile makes linked-session stepping the top actionable bucket.

Tasks:

- Let independent GBAs run independently until serial/JoyBus/topology/TAS/debug/publication requirements force synchronization. First slices landed: single-console live desktop sessions use a 32k quiet cap without cross-machine boundary lookups, and multi-console Normal8/Normal32 sessions can use the proven idle serial-start deadline when the fastest guest-startable transfer for the current mode cannot reach completion before the coordinator regains control. Multiplayer owner-prepared propagation can now align secondaries after machine 0 has already consumed countdown cycles, but diagnostics, active serial transfers, pending JoyBus host work, unsupported serial modes, and Multiplayer guest-start sessions remain conservative.
- Lift linked-session caps only after every machine proves a cross-machine quiet window.
- Add an orchestrator-level serial-start deadline proof before widening multi-console linked sessions. First slice landed: the runtime consumes a bounded quiet-window limit from the orchestrator, and idle supported serial configurations can widen only up to the proven start-to-completion deadline or the 32k quiet cap.
- Test that guest-started serial transfers land on the same emulated cycle under different allowed step windows. Landed slice: Normal8 and Normal32 guest-start regressions compare one-cycle stepping against the proven quiet-window limit. Multiplayer remains as a follow-up because widening exposed unstable guest-start timing through the current machine-runtime and link-propagation split.
- Keep host publication cadence deterministic and bounded so desktop output still updates predictably. First slices landed: frame publications/events are appended into the reused step outcome instead of staged through temporary vectors, avoiding one extra completed-frame snapshot clone per published frame, and the live worker reuses its session-wide diagnostics policy bit inside the hot loop.
- Avoid worker-thread dispatch overhead when the proven linked-session step window is intentionally tiny. First slice landed: live linked stepping falls back to serial machine stepping for windows up to 256 cycles, covering the current Normal8/Normal32 serial-start proof limits while preserving worker-thread stepping for larger windows.
- Keep cross-machine quiet-window lookups allocation-light. First slice landed: the quiet-window path now scans for pending JoyBus host work without allocating a request vector and preallocates serial-port state collection for the known machine count.

Done when linked-session stepping stops appearing as a major contributor for sessions with no active cable-visible transfer.

## Priority 3: Keep Block Cursors And Decode Facts Hot

Goal: pay block lookup and decode-cache costs once per run, not once per instruction-shaped step.

Tasks:

- Carry a block-owned cursor through active-tail execution and advance it locally until an exit condition invalidates the run.
- Keep compact decoded op metadata next to the block tail cursor for direct-safe lanes.
- Avoid reconstructing cached instruction fetch facts when the block plan already owns equivalent compact timing data.
- Keep full decoded instruction lookup for fallback, diagnostics, invalidation-sensitive exits, and uncommon op families.
- Add regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, and control-flow exits.

Done when active-tail cursor lookup, block slot lookup, decoded op slab lookup, and cached decoded instruction lookup stop being visible costs during safe ROM/WRAM block runs.

## Priority 4: Prepare PPU Scanline Work, Then Optimize It

Goal: improve visible-frame cost after CPU/runtime pressure stops dominating.

The latest desktop profile shows visible scanline capture, bitmap scanline output, and object visibility caching. Keep this behind runtime/block work unless a newer capture shows PPU has become the top steady-state bottleneck.

Likely targets:

- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each avoids irrelevant per-scanline setup.
- Reuse bitmap run/pixel cache state across stable scanlines where display registers and backing memory are unchanged.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation.

Done when PPU scanline capture remains the largest remaining bottleneck after generic CPU dispatch and runtime-boundary costs have fallen.

## Priority 5: Watch Residual Thumb Block-Transfer Misses

Goal: keep residual Thumb block-transfer heat explained without adding unsafe or low-value lanes.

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
- Revisit this only if a new profile shows Thumb block-transfer heat above runtime, linked-session, cursor/decode, and PPU costs.

Done when `execute_thumb_opcode_with_optional_cached_decoded_instruction` and Thumb block-data-transfer helpers fall substantially in steady-state profiles for ROMs dominated by WRAM stack and data movement.

## Priority 6: Keep Thumb Load/Store Coverage Profile-Led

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
