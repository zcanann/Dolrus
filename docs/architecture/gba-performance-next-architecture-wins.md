# GBA Performance Architecture Wins

This is the active short list for the next GBA performance sessions. It is profile-led, not history-led: completed direct-safe word-load and active-tail runtime proof slices are now baseline behavior, not active tasks.

The latest desktop profile says the recent optimizations are too narrow to pay for their scaffolding yet. Generic cached Thumb execution remains the dominant CPU path, runtime-boundary servicing is still visible around active-tail runs, and the hottest memory operations are Thumb load/store plus Thumb block data transfer rather than the already-landed single word-load shapes.

## Current Profile Read

Treat these as the ordering signal until a newer comparable release-profile capture replaces it:

- Generic cached instruction execution is still the largest bucket.
- Thumb generic execution, Thumb load/store, and Thumb block data transfer are the hottest opcode families.
- Active-tail/block execution is working, but it does not cover enough instructions to make the generic dispatch path stop dominating.
- Runtime quiet-window queries and exact-boundary servicing are still too hot for quiet ROM/WRAM execution.
- PPU scanline capture is visible, but CPU dispatch and runtime-boundary pressure should shrink first so scanline work is not optimized against a moving bottleneck.
- Startup, ROM feature detection, and host shell entries can appear in desktop captures; use steady-state captures when deciding emulator-core priority.

## Priority 1: Make Block Hit Rate Measurable

Goal: stop guessing which block optimizations are paying for themselves.

Initial opt-in counters and boot-smoke reporting are in place. `GbaMachine` now exposes an ARM7TDMI performance counter snapshot, runtime diagnostics enable it for diagnostic runs, and `gba-boot-smoke` prints/serializes the main hit-rate numbers.

Current counter coverage:

- Instructions executed through generic cached dispatch.
- Instructions executed through register-only active-tail runs.
- Instructions executed through direct-safe memory-operation block lanes.
- Active-tail fallback reasons for diagnostics, empty runtime budget, cursor mismatch/miss, low-power or IRQ exit, direct-safe plan miss/unsupported, register-only run miss, and runtime-boundary deadline.
- Direct-safe memory-plan miss reason, target address-region, and access-width buckets for Thumb load/store.
- Thumb block-data-transfer shape buckets for generic dispatch, register-only run misses, and direct-safe plan misses.
- Runtime quiet-window query count, proven eventless flush count, proven exact-boundary flush count, generic runtime flush count, and scheduler-only fallback count.
- Decode-cache, block-cache, and active-tail cursor lookup/hit counts.

Remaining measurement refinements should be driven by actual counter gaps, especially finer fallback groups for opcode family, memory region, executable-memory writes, WAITCNT/prefetch invalidation, diagnostics, and faults.

Done enough to proceed when a diagnostic run can distinguish missing opcode coverage, memory-region proof failure, block cursor/cache overhead, or runtime-boundary fallback. Use those numbers to choose the first Priority 2 slice rather than adding more boundary proof helpers.

Latest sampled counter read (`Mario & Luigi - Superstar Saga`, 5s idle, after the Thumb `pop_no_pc`, `push_lr`, and `store_multiple_no_pc` direct-safe lanes) says direct-safe memory-plan execution was about 190k instructions, generic `thumb_load_store` was about 109k instructions, and the direct-safe Thumb block-transfer miss bucket is still empty. The remaining active-tail Thumb block-transfer misses are now concentrated in `pop_no_pc` cases that never reach the direct-safe executor, with tiny residual `push_lr` and `store_multiple_no_pc` tails, so the next block-transfer work should widen load coverage rather than rework stores.

The current generic Thumb block-transfer shape counters still show `push_lr` at about 5.2k, `store_multiple_no_pc` at about 2.4k, `load_multiple_writeback_no_pc` at about 2.4k, and residual `pop_no_pc` at about 1.5k over the 5s idle smoke. Since the active-tail `store_multiple_no_pc` miss bucket fell to about 2 after the direct-safe lane, treat `load_multiple_writeback_no_pc` as the next measured block-transfer win.

Latest current release smoke (`Mario & Luigi - Superstar Saga`, idle, 2026-05-01, after proven exact-boundary prefix recheck and named region diagnostics) completed 5s with 293 visible frames. Generic cached dispatch is still about 1.56M instructions, register-only active-tail execution about 1.67M, and direct-safe memory execution about 482k. Runtime-boundary pressure is still high: about 3.19M quiet-window queries, 1.38M generic runtime flushes, 523k exact runtime cycles, and 69.0k failed eventless attempts. Generic Thumb load/store remains about 267k, and generic Thumb block-transfer is still led by `push_lr` around 13.0k, `pop_no_pc` around 5.6k, `push_no_lr` around 5.5k, and `store_multiple_no_pc` around 5.1k. Direct-safe miss regions now report named GBA regions; the top misses are `io`, `game_pak_wait0`, `ewram`, and `save_or_gpio`. Treat the sample as comparable for ordering, but remember the live-clamp safety checks intentionally add some runtime-query overhead until the stale cache sources are tightened.

## Direction: Region Fact Execution Model

Goal: converge the current ad hoc direct-safe surfaces into a region-backed proof model, similar in spirit to Squalr's separation between a plain address range and a richer region carrying collected state. For Dolrus, the richer object should carry execution facts rather than snapshot bytes.

Working model:

- Treat the virtual address space as normalized regions with stable base/size identity.
- Attach fact state to each region: direct readable, direct writable, executable, side-effect-free read, side-effect-free write, invalidates code on write, timing class, prefetch/waitstate generation, and hardware-observation hazards.
- Let block/direct-safe executors request proof tokens from this map instead of open-coding address-region checks in every opcode lane.
- Store proof tokens and generation IDs in block plans so stale region facts are rejected cheaply when memory or timing state changes.
- Invalidate or bump region generations on executable WRAM writes, WAITCNT/prefetch changes, MMIO writes that alter hardware timing, cartridge mapping changes, or any state change that makes a previously safe proof uncertain.

This does not mean regions execute themselves. A fast block still needs three simultaneous proofs:

- Memory facts: the accessed regions are safe for the requested fetch/load/store width and timing class.
- Instruction facts: the decoded opcode shape has a compact executor with exact semantics for the proven region facts.
- Runtime facts: no PPU, timer, audio, DMA, IRQ, serial/link, publication, low-power, or host-observation boundary interrupts the cycle span.

Near-term use:

- Keep landing the measured direct-safe opcode lanes through the machine-level region proof helpers, rather than calling raw memory-map direct-safe surfaces from each opcode lane.
- The first migration slice is in place: direct-safe load/store plans now store typed proof tokens, single Thumb/ARM memory plans ask one helper for proof, and Thumb block-transfer lanes use the same WRAM-only proof filter for load/store surfaces.
- Cached blocks now carry an explicit execution-region proof with lane-local address range, page generation, and per-block fetch flags. Cursor activation and continuation reject stale region proofs against current lane generations instead of trusting only the lookup slot tag.
- Continue extending this stable-region model rather than splitting region lists for ordinary self-modifying writes. WRAM writes should invalidate overlapping page/span generations and force re-proof from the next PC; only genuinely irregular/dynamic memory maps should need range-list style lookup.
- Direct-safe memory proof tokens now carry region fact flags, WRAM code-generation stamps, and waitstate timing generation IDs. Existing single-memory plans expose these facts in tests, and direct-safe stores continue using the proof token to decide executable-WRAM invalidation.
- Direct-safe single-memory plans now validate carried proof tokens at the execution boundary before consuming an active-tail cursor. Stale proof fallbacks have their own counter bucket, ROM/EWRAM proofs reject WAITCNT timing-generation changes, and IWRAM proofs avoid over-invalidating on unrelated waitstate churn.
- Next architecture slice: extend the same stale-proof validation contract to any cached multi-op/direct-safe plan reuse point as those plans start carrying memory facts across instructions, so WAITCNT, cartridge-state, timing-affecting MMIO changes, and executable-WRAM writes can reject stale facts without re-scanning broad block state.
- Keep special regions conservative by default. BIOS, MMIO, save memory, GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, and uncertain cartridge areas should not grant broad safe-region flags until each has focused contracts.
- Prefer generation invalidation over deep per-block scanning when a write or timing change can make a whole region class stale.

Done when direct-safe lanes can ask one region-fact layer for proof tokens, block plans cheaply reject stale facts by generation, and the remaining opcode-specific code mostly describes instruction semantics rather than memory-map trivia.

## Priority 2: Cover Hot Thumb Block Transfers

Goal: make the block runner cover the hot stack/data movement shapes that were still falling back through generic Thumb block-data-transfer dispatch.

Current Thumb block-transfer state:

- Direct-safe `pop_no_pc` for aligned EWRAM/IWRAM stack loads is in place.
- The `pop_no_pc` lane keeps writeback and register-list ordering exact, rejects unaligned stack bases, rejects PC-in-list/empty-list/base-in-list cases, and leaves special regions on the generic path.
- Direct-safe `push_lr` for aligned EWRAM/IWRAM stack stores is in place.
- The `push_lr` lane preserves descending stack start address, stack-pointer writeback, LR inclusion, register-list ordering, per-word executable WRAM invalidation, and stops carrying the active-tail cursor after a store.
- Direct-safe `store_multiple_no_pc` for aligned EWRAM/IWRAM store-multiple is in place.
- The `store_multiple_no_pc` lane preserves increment-after start address, base writeback, register-list ordering, per-word executable WRAM invalidation, and stops carrying the active-tail cursor after a store.
- Direct-safe `load_multiple_writeback_no_pc` for aligned EWRAM/IWRAM load-multiple without PC is in place.
- The `load_multiple_writeback_no_pc` lane preserves base writeback, increment-after address sequencing, register-list ordering, rejects unaligned bases and base-in-list writeback-skip cases, and leaves special regions on the generic path.
- Compact accumulated timing for direct-safe block loads and stores is in place.
- Thumb block-transfer shape counters are in the boot-smoke text and JSON output for generic dispatch, register-only run misses, and direct-safe plan misses.

Next target Thumb block transfer:

- Take a new comparable release-profile or boot-smoke counter run before adding another block-transfer lane.
- If Thumb block-data-transfer is still hot, first explain the residual `pop_no_pc` generic dispatch cases that do not reach the direct-safe executor; otherwise leave POP/PUSH/STMIA/LDMIA coverage alone.
- Keep BIOS, MMIO, save memory, GPIO/RTC/EEPROM, VRAM/OAM/palette, unaligned addresses, PC-in-list/empty-list/base-in-list edge cases, and unsupported base regions on the generic path.

After `load_multiple_writeback_no_pc`, widen only if the smoke/profile still shows the family hot:

- Keep load-with-base-in-list, PC-in-list, empty-list, special-region, and unaligned cases generic until each has a focused contract.

Done when `execute_thumb_opcode_with_optional_cached_decoded_instruction` and Thumb block-data-transfer helpers fall substantially in steady-state profiles for ROMs dominated by WRAM stack and data movement.

## Priority 3: Keep Thumb Load/Store Coverage Profile-Led

Goal: avoid adding more narrow single-load variants unless the counters show they cover real remaining workload.

Current Thumb load/store state:

- Direct-safe store lanes for aligned Thumb immediate-offset and register-offset word stores to EWRAM/IWRAM are in place.
- Direct-safe load lanes for aligned Thumb immediate-offset and register-offset byte, halfword, and word loads to EWRAM/IWRAM are in place.
- Direct-safe store lanes for aligned Thumb immediate-offset and register-offset byte and halfword stores to EWRAM/IWRAM are in place.
- Executable WRAM direct-safe stores invalidate affected block plans and stop the carried active-tail cursor before another cached execution can observe stale code.

Next target Thumb load/store:

- Do not add more EWRAM/IWRAM direct-safe load/store shapes until a broader ROM sample shows supported-region misses are hot.
- If Thumb load/store remains a priority, add a shape-by-region summary or a tiny special-case lane only for a measured region class, starting with ROM halfword/word loads if they are proven common and safe. ROM byte loads, MMIO, save/GPIO/RTC/EEPROM, palette/VRAM/OAM, and open-bus-like regions should stay generic unless each gets a focused contract.
- Add signed byte/halfword load lanes only if counters show they are hot outside the current sample; the current sample only saw about 203 unsupported-operation direct-safe misses.
- Preserve all special-region and unaligned behavior on the generic path.

Done when new captures show a specific Thumb load/store shape/region pair is hot enough to justify another direct-safe lane, or when the existing unsupported-region misses are intentionally left generic.

## Priority 4: Keep Block Cursors Hot

Goal: pay block lookup and decode-cache costs once per run, not once per instruction-shaped step.

Current profiles still show active block cursor, block slot state, decoded block op slab, and cached decoded instruction lookup costs. The block runner should carry enough cursor state to avoid re-asking the block store for every safe tail instruction.

Tasks:

- Carry a block-owned cursor through active-tail execution and advance it locally until an exit condition invalidates the run.
- Keep compact decoded op metadata next to the block tail cursor for direct-safe lanes.
- Avoid reconstructing cached instruction fetch facts when the block plan already owns equivalent compact timing data.
- Keep full decoded instruction lookup for fallback, diagnostics, invalidation-sensitive exits, and uncommon op families.
- Add regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, and control-flow exits.

Done when active-tail cursor lookup, block slot lookup, decoded op slab lookup, and cached decoded instruction lookup stop being visible costs during safe ROM/WRAM block runs.

## Priority 5: Rework Runtime Boundaries After Coverage Improves

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let the block consume that budget, then service the boundary once.

Do not keep adding proof helpers before the counters show that block execution is covering enough instructions to amortize them.

Next runtime work:

- Replace the broad live eventful-source reconciliation checks with narrower invalidation once the missed mutation paths are known. Cached eventful/scheduler boundaries, exact-boundary service, carried quiet-window proofs, and proven exact-boundary eventless prefixes now recheck live PPU/audio/timer/serial state before eventless stepping; this restored smoke stability but increases quiet-window/query pressure.
- Carry scheduler-only deadline proofs through the block budget so IRQ-entry and audio-MMIO replay deadlines can stop active-tail bursts without a fresh runtime-boundary query.
- Keep the follow-up service for scheduler-only deadlines on existing conservative paths until each has focused tests.
- Cache one conservative CPU execution deadline for the block attempt, covering PPU edges, timers, audio, serial/link, IRQ entry, low-power wake, DMA, audio MMIO replay, frame publication, and host observation.
- Decrement the block-owned deadline as compact timing accumulates.
- Fall back immediately for diagnostics, active serial/JoyBus, pending DMA/service work, low-power state, audio replay, uncertain invalidation, or simultaneous boundaries that lack regression coverage.

Done when `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `service_exact_runtime_boundary_cycle`, `machine_local_runtime_quiet_window`, and scheduler-only fallback counts fall during quiet ROM/WRAM execution.

## Priority 6: Widen Linked-Session Windows

Goal: stop forcing independent GBAs through unnecessarily small cross-machine step windows.

Tasks:

- Let independent GBAs run independently until serial/JoyBus/topology/TAS/debug/publication requirements force synchronization.
- Lift linked-session caps only after every machine proves a cross-machine quiet window.
- Test that guest-started serial transfers land on the same emulated cycle under different allowed step windows.
- Keep host publication cadence deterministic and bounded so desktop output still updates predictably.

Done when linked-session stepping stops appearing as a major contributor for sessions with no active cable-visible transfer.

## Priority 7: Optimize PPU Scanline Work

Goal: improve visible-frame cost after CPU/runtime pressure stops dominating.

The profile now shows bitmap/object scanline work and visible scanline capture. Keep this behind CPU block coverage unless a newer capture shows PPU has become the top steady-state bottleneck.

Likely targets:

- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each avoids irrelevant per-scanline setup.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation.

Done when PPU scanline capture remains the largest remaining bottleneck after generic CPU dispatch and runtime-boundary costs have fallen.

## Defer

- Do not start a JIT plan. The target remains a block-threaded interpreter with direct safe surfaces.
- Do not skip hardware-visible PPU/audio/timer/DMA timing for presentation speed.
- Do not add more narrow direct-safe ARM load variants until counters show they are hot.
- Do not continue polishing exact-boundary proof helpers without hit-rate evidence.
- Reprofile after a complete priority slice, not after each helper-level cleanup.
