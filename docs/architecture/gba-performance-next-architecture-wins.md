# GBA Performance Architecture Wins

This is the active, profile-led short list for GBA performance work. It should be updated after each useful desktop or boot-smoke profile so the next session starts from current heat rather than old momentum.

## Current Profile Read

Latest desktop profile: `app-desktop`, PID 49200, supplied 2026-05-02. Treat this as a valid four-GBA production-style profile: the desired default desktop profiling shape is four live GBAs so runtime work can be separated from compositor and viewport costs under realistic load. Use `--gba-count 1` only as an explicit isolation run.

The emulator is still CPU-bound inside the live GBA path. The newest profile makes one point uncomfortably clear: the four-GBA linked topology itself is part of the product cost, not a measurement accident. Helper worker threads dominate total sampled CPU, while the main linked-session worker, runtime-boundary service, ARM7TDMI dispatch, decode/cursor lookups, and PPU scanline work remain the next hot buckets.

Important buckets from the latest profile:

- `runtime_gba_session::runtime_gba_linked_machine_stepper::run_machine_step_worker`: about 74.7% total CPU. This is the loudest signal: live desktop is spending most CPU in helper GBA machine workers.
- `run_linked_session_worker`: about 22.6%, `GbaLinkedSession::step_into_with_machine_stepper_and_collection`: about 22.4%, and `step_machines_into_outcomes`: about 21.8%. The linked-session coordinator remains hot even after recent publication and small-window cleanup.
- `GbaMachine::step_into_with_collection`: about 95.7%, and `execute_arm7tdmi_instruction_budget`: about 95.5%. The machine hot loop still dominates once the multi-machine topology is accounted for.
- Cached ARM7TDMI execution remains a major CPU bucket: `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint` is about 41.0%, and `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint` is about 40.8%.
- Runtime-boundary work is still very expensive: `service_runtime_step_cycles_with_proven_quiet_window` about 18.2%, `service_instruction_runtime_boundaries` about 15.4%, `service_recorded_exact_runtime_boundary_cycle` about 8.0%, `service_exact_runtime_boundary_cycle` about 7.5%, `machine_local_runtime_quiet_window` about 6.3%, and `next_non_low_power_scheduler_runtime_boundary` about 5.4%.
- Active-tail/register-only execution is visible: `execute_runtime_safe_active_block_tail_loop` about 11.6%, `execute_register_only_cached_arm7tdmi_active_block_tail_run` about 7.9%, and `execute_register_only_cached_active_block_tail_thumb_run_core` about 3.7%.
- Decode and cursor lookup costs are still worth attacking: cached block decoded-instruction lookup about 4.1%, current decoded-instruction peek about 3.8%, active block tail cursor lookup about 3.6%, decode-cache lookup about 2.5%, block lookup lane/state about 1.1-1.9%, and decoded-op slab lookup about 1.2%.
- Thumb block-transfer and Thumb load/store remain secondary but real: generic Thumb opcode execution about 10.0%, decoded Thumb block-transfer about 5.0%, block-transfer store about 2.6%, block-transfer load about 1.8%, and Thumb load/store about 2.2%.
- PPU visible-frame work has grown into a clear next-tier bucket: scanline capture about 6.3%, bitmap scanline output about 4.9%, object visibility cache about 2.2%, and object scanline caching about 2.0%.
- Desktop shell and audio output are not the primary issue. The UI path is around 1-2%, and WASAPI/rodio output is under 1%.

Latest comparable boot-smoke counter read: `Mario & Luigi - Superstar Saga`, idle, 2026-05-02, after adding Thumb load/store joined miss diagnostics, direct-safe Game Pak ROM byte loads, direct-safe signed Thumb register-offset loads, generic runtime flush source/handler splits, and narrow branch runtime-proof carry. The ROM byte lane converted the previous `immediate_load_byte:game_pak_wait0` direct-safe miss bucket into direct-safe execution: generic Thumb load/store dispatch fell by about 26k instructions, direct-safe memory-plan execution rose by about 26k instructions, and direct-safe memory-plan-missing fell from about 120k to about 94k in `captures/gba-boot-smoke-mario-luigi-2026-05-02-rom-byte-direct-safe.json`. The signed-load slice then wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-signed-thumb-load-direct-safe.json`; the earlier `register_load_signed_byte:unsupported_operation` and `register_load_signed_halfword:unsupported_operation` buckets disappeared from the top miss list, leaving the remaining Thumb load/store misses dominated by IO halfword loads/stores and save/GPIO halfword loads. The no-proof handler split, `captures/gba-boot-smoke-mario-luigi-2026-05-02-no-proof-handler-split.json`, showed generic runtime flushes at 287.6k total: 277.2k no-proof, 10.4k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The branch-proof capture, `captures/gba-boot-smoke-mario-luigi-2026-05-02-branch-runtime-proof.json`, reached visible progress and cut generic runtime flushes to 97.6k: 84.1k no-proof, 13.5k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The no-proof handler leaders are now memory-heavy: `thumb_load_store` 40.0k, `arm_single_data_transfer` 12.5k, `arm_block_data_transfer` 11.7k, `thumb_block_data_transfer` 7.1k, with branch handlers no longer in the no-proof top list. Runtime-boundary pressure remains a core tax, but the branch-specific proof carry removed the largest previous no-proof source without making branches runtime-batched or DMA-quiet. `live_reconcile` remained 0. The single-console linked stepper still reports serial-only stepping with 0 worker dispatches in headless live-session form; keep that as a comparison probe, not the desktop default target.

## Completed Baseline

These are no longer active tasks unless a new profile proves they regressed:

- Duplicate fresh-source live reconciliation was removed, and boot-smoke output reports live-reconciliation source buckets.
- Standard runtime-batched flushes reuse current proven quiet windows.
- Non-prebatchable instruction sources skip pre-instruction quiet-window queries when no pending runtime batch needs the proof.
- Carried quiet-window proofs can service isolated IRQ-entry, audio-MMIO replay, direct IRQ-entry cycle consumption, selected low-power IRQ-entry countdowns, register-only active-tail overruns, and overrun-only follow-up steps when focused safety conditions hold.
- One-cycle exact-boundary service reuses already-queried instruction quiet-window proofs for DMA-quiet/no-replay instructions.
- Runtime-batch candidates that unexpectedly produce post-instruction DMA or audio-MMIO replay work flush through the existing per-instruction service path instead of aborting.
- Single-console live desktop sessions can use widened quiet windows without cross-machine quiet-state lookup.
- Multi-console Normal8/Normal32 sessions can use the proven idle serial-start deadline; diagnostics skip cross-machine lookup because they already force conservative windows.
- Multiplayer owner-prepared propagation preserves elapsed countdown when machine 0 has already advanced. Idle Multiplayer guest-start widening remains blocked by step-stability concerns.
- Linked-session frame publications and frame events append directly into caller-owned step outcome storage, avoiding a temporary vector and one extra completed-frame clone per publication.
- Live linked-session workers hoist the immutable public-diagnostics policy bit out of the inner loop.
- Tiny linked-session steps up to 256 cycles fall back to serial stepping instead of helper-thread channel dispatch.
- Quiet-window checks scan for pending JoyBus host work without allocating a request vector and preallocate serial-port states to the known machine count.
- Direct-safe load/store plans use proof tokens with WRAM code-generation stamps and waitstate timing generation IDs.
- Aligned Thumb `push_no_lr` and `push_lr` share direct-safe stack-store execution.
- Direct-safe Thumb block-transfer lanes cover aligned EWRAM/IWRAM stack/data loads and stores plus aligned Game Pak ROM `load_multiple_writeback_no_pc`.
- WRAM writes invalidate touched code pages and only clear the active cursor when the current execution proof goes stale.
- Thumb block-transfer direct-safe miss diagnostics include shape, reason, region, access-width, and joined shape buckets.
- Fresh app-desktop settings launch four live GBAs by default again, matching the production multi-viewport profiling target.
- Explicit app-desktop single-GBA isolation launches remain available through `--gba-count 1` / `--gba-machine-count 1` and the persisted settings value, clamped to the four-up viewport limit.
- Desktop tests now assert the four-GBA default plus explicit single-GBA isolation override.
- Live linked-session diagnostics now report serial step batches, parallel step batches, serial machine steps, parallel machine steps, and helper-worker dispatches for boot-smoke/profile interpretation.
- Boot-smoke and performance counters now join direct-safe Thumb load/store misses by opcode shape plus miss reason/address region.
- Direct-safe Thumb load/store execution now covers common-case Game Pak ROM byte loads, reducing the Mario & Luigi 5s idle direct-safe miss count by about 26k and moving those instructions into the existing direct-safe load path.
- Direct-safe Thumb load/store execution now covers signed register-offset byte loads and aligned signed register-offset halfword loads for direct-safe surfaces, removing the previous signed-load unsupported-operation buckets from the Mario & Luigi boot-smoke miss list.
- Boot-smoke and ARM7TDMI performance counters now split generic runtime flushes by no carried proof, rejected carried proof, post-instruction DMA forced requery, and unsafe audio replay forced requery.
- Boot-smoke and ARM7TDMI performance counters now split no-proof generic runtime flushes by decoded handler family, identifying branch/control-transfer and memory handlers as the next runtime-boundary targets.
- Narrow branch runtime-proof carry now lets ARM/Thumb branch instructions reuse a pre-instruction quiet-window proof while still avoiding runtime batching and DMA-quiet classification, cutting Mario & Luigi 5s idle generic runtime flushes from about 287.6k to about 97.6k.

## Active Priority Order

Execute tasks in this order unless a newer profile changes the hot buckets.

### Priority 1: Reprofile The Four-GBA Production Desktop Baseline

Goal: refresh the normal app-desktop browse/open profile with four live GBAs after the runtime proof wins and the default restoration.

Why now: the owner prefers four GBAs at once for profiling because it better resembles the production desktop environment and makes runtime/compositor separation easier. PID 49200 is still directionally useful, but it predates the latest runtime-boundary wins and should be refreshed before retuning linked-stepper, CPU-core, or compositor work.

Tasks:

- Capture a normal single-ROM app-desktop profile with the fresh four-GBA default.
- Confirm the active live GBA machine count is four in the launch log/settings display.
- Compare the four-GBA profile against an explicit `--gba-count 1` isolation run so helper-worker, compositor, audio, and single-machine runtime buckets are distinguishable.
- Re-rank the remaining buckets using the refreshed four-GBA profile rather than assuming PID 49200's proportions still apply after the runtime proof work.

Done when a one-game desktop launch creates four active GBA machines by default and the refreshed profile cleanly separates helper-worker, compositor, and per-machine runtime costs.

### Priority 2: Right-Size Live Linked Machine Stepping

Goal: when multi-GBA sessions are requested, avoid one-size-fits-all worker-thread dispatch. Use the cheapest stepping topology for the current window, machine count, and host situation.

Why now: even after making multi-GBA opt-in, linked sessions are first-class and currently expensive. `step_machines_into_outcomes` and `RuntimeGbaLinkedMachineStepper` remain hot in the profile.

Tasks:

- Make the live machine stepper adaptive beyond the current 256-cycle serial fallback. The threshold should be profile-led and should consider machine count and step window, not only cycle count.
- Consider a single coordinator-owned serial path for two-machine or tiny-window sessions and helper threads only for larger windows where parallelism wins.
- Use the new serial/parallel stepper counters to decide whether average step cycles, machine count, or worker wait time need deeper instrumentation.
- Avoid spawning helper worker threads for explicit single-machine isolation sessions and for inactive/lazy secondary machines.
- Keep deterministic step order and error propagation identical between serial and parallel stepping.

Done when explicit multi-GBA profiles no longer spend a dominant share in helper-thread dispatch overhead for tiny or mostly idle windows.

### Priority 3: Carry Runtime Deadlines Through More Active-Tail Work

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let block/direct-safe execution consume that budget, then service the boundary once.

Why now: runtime-boundary work is still the largest emulation-core tax after the linked topology issue: proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, and scheduler-boundary lookup are all prominent.

Tasks:

- Focus the next runtime slice on no-proof generic runtime service entries first; the latest handler split showed they dominate generic runtime flushes by far.
- Carry runtime proof context through memory-handler exits that already have direct-safe or active-tail facts: `thumb_load_store`, `arm_single_data_transfer`, `arm_block_data_transfer`, and `thumb_block_data_transfer`.
- Extend carried proven quiet-window reuse across additional active-tail/direct-safe exits that currently fall back to generic runtime service.
- Focus exact-boundary and eventless-prefix reductions on exits that the profile shows around `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, `service_eventless_runtime_advance`, `advance_eventless_runtime_cycles`, `consume_machine_active_cycles`, and `cached_runtime_deadline_cycle_count`.
- Do not make branch/control-transfer handlers prebatchable as a broad shortcut. A quick branch-batching trial reduced generic runtime counters but changed the Mario & Luigi boot-smoke terminal behavior; any future control-flow batching needs a focused proof for pending DMA activation and exact-boundary ordering.
- Keep scheduler-only deadlines conservative unless a focused regression proves the carried proof covers consumed cycles and all earlier boundaries are checked.
- Reduce repeated calls into `machine_local_runtime_quiet_window`, `next_non_low_power_scheduler_runtime_boundary`, and `cached_or_refreshed_eventful_runtime_boundary` during quiet ROM/WRAM execution.
- Keep low-power wake, active serial/JoyBus, pending DMA/service work, audio replay, diagnostics, and simultaneous uncertain boundaries on conservative paths.

Done when `service_runtime_step_cycles_with_proven_quiet_window`, `service_instruction_runtime_boundaries`, `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, quiet-window queries, and generic runtime flushes fall in quiet ROM/WRAM profiles.

### Priority 4: Keep Decode Facts And Active Block Cursors Hot

Goal: pay block lookup and decode-cache costs once per run, not once per instruction-shaped step.

Why now: cached execution is around 41%, and decode/cursor helpers now show several 1-4% buckets. This is large enough to work on directly after the linked-topology correction and the next runtime deadline slice.

Tasks:

- Carry active-tail cursor state farther through register-only, direct-safe, and fallback-safe transitions.
- Keep compact decoded op metadata and fetch/timing facts next to the active-tail cursor so common Thumb/ARM paths do not re-query the decode cache.
- Avoid reconstructing `CachedDecodedInstructionFetchFacts` when the block plan or cursor already owns equivalent compact facts.
- Reduce repeated calls to `instruction_address_for_execution`, `execution_mode`, `instruction_width_bytes`, and current decoded-instruction peek during active-tail loops.
- Add focused regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, media changes, and control-flow exits.

Done when active-tail cursor lookup, cached decoded-instruction lookup, decode-cache lane lookup, block slot lookup, and decoded-op slab lookup stop appearing as meaningful costs during safe ROM/WRAM block runs.

### Priority 5: Reduce Generic Thumb And Block-Transfer Heat

Goal: lower the remaining Thumb dispatch and block-transfer costs without adding unsafe MMIO shortcuts.

Why now: `execute_thumb_opcode_with_optional_cached_decoded_instruction` is still about 10%, decoded Thumb block-transfer about 5%, store about 2.6%, load about 1.8%, and block-transfer timing correction about 1.5%.

Tasks:

- Profile or count the current top generic Thumb families before adding more direct-safe lanes.
- Investigate whether block-transfer timing correction can reuse compact accumulated timing facts already known by direct-safe block-transfer plans.
- Keep residual `store_multiple_no_pc` IO misses generic unless a focused MMIO contract proves exact behavior.
- Treat the joined miss counters as the gate for further direct-safe Thumb load/store work. The latest Mario & Luigi reads show that ROM byte loads and signed register-offset loads have been handled; remaining hot Thumb load/store misses are mostly IO halfword loads/stores and save/GPIO halfword loads, so keep those conservative unless a focused hardware contract proves exact behavior.
- Keep PC loads, unaligned behavior, save/GPIO/RTC/EEPROM, palette/VRAM/OAM, BIOS, and uncertain cartridge areas conservative.

Done when generic Thumb dispatch and block-transfer helpers fall below runtime-boundary, cursor/decode, and PPU scanline costs in steady-state profiles.

### Priority 6: Optimize PPU Scanline And Object Visibility Work

Goal: reduce visible-frame capture cost once CPU/runtime and linked topology are less dominant.

Why now: PPU is no longer invisible. Scanline capture is about 6.3%, bitmap scanline output about 4.9%, object visibility cache about 2.2%, and object caching about 2.0%.

Tasks:

- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each skips irrelevant per-scanline setup.
- Reuse bitmap run/pixel cache state across stable scanlines where display registers and backing memory are unchanged.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation.

Done when scanline capture, bitmap output, object visibility caching, and object scanline caching stop appearing as next-tier costs after CPU/runtime work.

### Priority 7: Trim DMA, Timing, And Memory Micro-Costs

Goal: clean up the smaller but broad costs that remain after the higher buckets are under control.

Why now: DMA service, materialized instruction cycle counting, data access timing, mapped load/store dispatch, address normalization, register reads, and memory-map helpers each show around 1-3%. They are too broad to chase first, but they will matter after the top buckets move.

Tasks:

- Reuse timing-surface facts inside direct-safe and active-tail lanes instead of rematerializing instruction cycle counters.
- Keep memory-region normalization and mapped load/store dispatch off hot direct-safe paths where region proof already establishes the surface.
- Reduce default construction/reset cost in `GbaMachineStepOutcome` only after the caller-owned outcome path is fully used.
- Do not split these into many tiny helpers until a profile isolates a specific repeated source.

Done when the remaining 1-3% timing/memory helpers either disappear under larger wins or have a focused counter proving the next concrete slice.

## Measurement Rules

- Reprofile app-desktop immediately after restoring the desktop launch default to four GBAs.
- Keep an explicit `--gba-count 1` comparison profile nearby when separating per-machine runtime cost from linked topology, compositor, and audio costs.
- After linked-stepper work, compare helper worker total CPU, `run_linked_session_worker`, `step_machines_into_outcomes`, and the number of active GBA machines against the refreshed four-GBA baseline.
- After runtime-boundary work, compare proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, scheduler-boundary lookup, generic runtime flushes, and quiet-window query counts.
- After decode/cursor work, compare cached decoded-instruction lookup, active-tail cursor lookup, block slot lookup, decoded-op slab lookup, `execution_mode`, and `instruction_width_bytes`.
- Do not reprofile after every tiny cleanup. Reprofile after a complete priority slice or after a change that should remove an entire class of work.

## Region Fact Execution Model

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

Keep special regions conservative by default. BIOS, MMIO, save memory, GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, and uncertain cartridge areas should not grant broad safe-region flags until each has focused contracts.

## Defer

- Do not start a JIT plan. The target remains a block-threaded interpreter with direct safe surfaces.
- Do not skip hardware-visible PPU/audio/timer/DMA timing for presentation speed.
- Do not reintroduce scheduler-only fast paths that bypass eventless-prefix reconciliation.
- Do not add more narrow direct-safe ARM or Thumb memory variants until counters show a specific hot shape/region pair.
- Do not add more proof helpers without a generation/invalidation story.
- Do not optimize only for single-GBA isolation if the four-GBA production desktop baseline remains dominated by linked-session or compositor costs.
