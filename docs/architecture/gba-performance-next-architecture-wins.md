# GBA Performance Next Architecture Wins

Purpose: keep a living plan for large GBA performance wins after the four-linked-GBA desktop and audio profiles. This document lists remaining work only; completed slices belong in session logs and narrower architecture notes.

The goal is structural speed without weakening the product model from the README: independent devices, deterministic TAS and lab events, machine-accurate memory and hardware behavior, and host presentation as an output of emulation rather than a shortcut around it.

Detailed working notes live in:

- `gba-runtime-chunk-scheduler-plan.md`
- `gba-ppu-renderer-plan.md`
- `gba-ppu-scaleout-plan.md`
- `arm7tdmi-execution-model-plan.md`
- `arm7tdmi-block-prefix-metadata-plan.md`

## Current Profile Read

The latest four-GBA desktop profile is a CPU-first profile. The previous PPU and diagnostic-array work helped enough that the largest remaining opportunity is now repeated ARM7TDMI interpreter scaffolding, especially inside runtime-safe active block tails.

Main signals:

- ARM7TDMI execution dominates. `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction` is about 52.1%, `execute_next_arm7tdmi_instruction` about 41.6%, and the cached execution closure about 37.1%. This is the main wall.
- Runtime-safe active block tails are visible as a concrete target, not just a theory. `execute_next_runtime_safe_active_block_tail_instruction` plus `execute_next_runtime_safe_arm7tdmi_instruction_from_active_block_tail` is about 12.25%. That means the active-tail fast path exists, but still retires each op through too much generic instruction-entry scaffolding.
- Runtime boundary service is still large but smaller than the CPU wall. `service_runtime_step_cycles` is about 16.7%, `service_instruction_runtime_boundaries` about 10.3%, `service_exact_runtime_boundary_cycle` about 8.9%, and `advance_eventless_runtime_cycles` about 5.0%. This remains tied to CPU batching because every active-tail batch must stop at the same machine-local fence contract.
- PPU visible-frame capture moved down. `step_ppu_and_capture_visible_frame` is about 7.8%, `capture_current_visible_scanline` about 7.4%, bitmap scanline writing about 6.4%, object-cache resolution about 2.9%, and direct mode-4 writing about 1.6%. PPU still has work, but it is now a second-tier batch behind CPU/runtime.
- Decode and block lookup are large enough to stay in the CPU plan. Decode-cache lookup is about 5.8%, active block decode lookup about 3.6%, `Arm7tdmiDecodeLane::cached_decoded_instruction` about 3.2%, and active block op consumption/peek helpers collectively remain visible.
- Thumb transfer work remains worth one focused phase, but not a broad memory rewrite. Decoded Thumb block transfer is about 4.4%, store execution about 2.2%, and the new no-PC-adjustment store helper still appears because it is doing real payload work.
- DMA/memory-map service moved down. All-pending DMA probes are about 3.1% each for trigger/audio replay paths, next-transfer service about 1.6%, and detached-view setup about 1.6%. Keep DMA queued until counters show repeated probes or stable bursts dominate.
- Host/audio is not the bottleneck. Desktop and audio output are not shaping this profile.

Implication: do not reprofile after a single helper tweak. The next several iterations should be CPU/runtime architecture work, then a PPU row pass, then DMA only if the next profile says it climbed again.

## Priority 0. Selected Multi-Iteration Batch

The new profile selects this work order:

1. Active decoded-op cursor: stop re-peeking, re-addressing, and re-wrapping active block ops when the active cursor already proves the next runtime-safe tail op.
2. Runtime-safe tail loop: run several proven register-only tail ops inside one local loop before returning to the outer interpreter step loop, while still retiring visible instruction state and stopping at the known runtime fence.
3. Fence and boundary accounting: keep the shared machine-local runtime fence as the single source of truth, but reduce repeated boundary service entry when a batch already consumed a quiet span.
4. Decode/block lookup slimming: after the cursor loop lands, remove lookup work that became redundant inside active block-tail execution.
5. Thumb block-transfer plan work: precompute remaining transfer facts for decoded Thumb block transfers and specialize common load/store payloads without touching MMIO-unsafe or PC-load cases.
6. PPU row-level follow-up: optimize object-row and mode-4 bitmap paths chosen by actual display diagnostics.
7. DMA/memory-map follow-up: only pursue pending-query or burst-local memory-view work if diagnostics show the DMA bucket is real payload rather than incidental probes.

Out of scope for this batch:

- Mirroring one GBA into other GBAs.
- JIT.
- Cross-machine window widening before machine-local fences are stronger.
- Store-family widening that can invalidate executable RAM without a deliberate teardown story.
- DMA detached-view rearchitecture without diagnostic proof.

Exit criteria:

- Active block tails pay fewer repeated peek/classify/decode/address/fence checks in four-GBA playback.
- Runtime boundary work moves down without weakening deterministic TAS, hardware-edge, or memory-visible behavior.
- The generic interpreter remains the audited correctness path for unknown, MMIO-heavy, self-modifying, BIOS-sensitive, or boundary-sensitive cases.

## Non-Negotiables

### Independent Devices

Do not optimize four repeated ROM launches by running one GBA and mirroring its state or outputs into the other GBAs.

The four GBAs represent four independent physical devices. They must be able to diverge through input, serial, save state, cartridge behavior, or faults. One console crashing, stalling, or running corrupted code must not imply the others did the same thing.

Acceptable sharing is limited to immutable or host-owned facts that do not collapse machine identity, such as shared ROM bytes, ROM metadata, or read-only decoded facts consumed under each machine's own execution contract.

### Deterministic Event Boundaries

Adaptive stepping is allowed only between deterministic emulated boundaries. It must never depend on wall-clock jitter, OS scheduling, paint timing, audio queue fullness, worker runtime duration, or any other host artifact.

The session scheduler may choose a larger step window when no deterministic boundary is pending. It must stop exactly at the earliest pending boundary from this set:

- hardware boundaries from each machine, such as PPU phase edges, timer overflow edges, audio sample edges, DMA-visible follow-up timing, IRQ entry deadlines, low-power wake edges, and serial transfer edges;
- cross-machine boundaries, such as link cable transfer rendezvous, JoyBus host work, topology changes, and cable attach or detach events;
- TAS/device-event boundaries, such as key state changes, cartridge or save-media changes, power/reset events, controller swaps, and other physical session events;
- observation boundaries requested by deterministic tooling, such as TAS rule checks, breakpoints, trace sampling, or reference-diff snapshots;
- host publication boundaries only when the publication contract is part of the deterministic run mode.

Frame-oriented TAS should compile into this lower-level event model. A normal per-frame input file can still mean "set these keys at visual frame N" or "set these keys at VBlank N," but the stored event becomes an exact emulated timestamp. Sub-frame TAS inputs are available when real hardware behavior needs them.

Playback should not need to record incidental chunk sizes. A replay is correct if it replays the same deterministic event timeline and reaches the same hardware-visible states at the same required observation points. A debug or repro mode may record scheduler decisions, but those decisions are diagnostic evidence, not the source of truth.

## Priority 1. ARM7TDMI Active Cursor And Runtime-Safe Tail Execution

This is the top priority. The profile shows that the current active-tail fast path works, but it still calls through a generic single-instruction execution shell for every op.

### Phase 1. Active Cursor Shape

Current status:

- Active block tails can run through a runtime-safe path.
- Runtime-safe active block-tail op counts are available from block prefix metadata.
- The loop still repeatedly asks for current execution mode, current instruction address, active op count, active decoded op, and cached decoded instruction wrappers.

Action items:

- Expose an active block-tail cursor view that returns the next decoded op, instruction address, execution mode, and remaining runtime-safe count together.
- Consume active block ops by cursor position where the cursor has already proved block identity and sequential address.
- Keep cursor invalidation exact for control transfers, executable RAM writes, BIOS-sensitive execution, MMIO-sensitive paths, and slow-path instructions.
- Add tests that cursor consumption tears down on block end, mismatched mode/address, and writable executable memory invalidation.

Exit criteria:

- Active-tail execution no longer recomputes the same address/mode/block facts around every proven tail op.

### Phase 2. Runtime-Safe Tail Loop

Action items:

- Add a local runtime-safe tail loop that runs multiple register-only decoded ops until the earliest of: runtime fence, available cycles, block-tail end, overrun, interrupt/IRQ entry, diagnostics requirement, or explicit slow-path exit.
- Accumulate instruction count, active cycles, runtime cycles, and prebatch state inside the loop.
- Flush runtime cycles once at the loop fence instead of after each tiny single-instruction shell when the fence proof permits it.
- Preserve visible instruction retirement: PC advancement, timing, prefetch state, diagnostics when enabled, and exact instruction error decoration must remain correct.
- Keep memory-touching, branch, PC-load, exception, HLE SWI, MMIO, DMA-triggering, and audio-MMIO replay instructions out of the loop until audited.

Exit criteria:

- `execute_next_runtime_safe_active_block_tail_instruction`, repeated active op consumption, repeated `instruction_address_for_execution`, and repeated decode-cache peeking move down together.
- The same deterministic event timeline reaches the same hardware-visible states with and without the multi-op loop.

### Phase 3. Instruction Entry Split

Action items:

- Split the generic execution shell into a smaller register-only cached-op execution entry and the full audited generic entry.
- Let the register-only path skip BIOS opcode synthesis, HLE SWI checks, current opcode load fallback, block-transfer overlap handling, and data-access timing setup where decoded metadata proves they cannot apply.
- Keep diagnostics-enabled runs on the generic or audit path until equivalent diagnostic events are implemented.
- Add comparison tests that execute the same register-only op stream through both entries and compare register file, PC, timing, prefetch, and runtime-visible state.

Exit criteria:

- `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction::closure`, `begin_instruction_cycle_counting`, opcode load, fetch-stream build/consume, and execution-mode helper cost move down for runtime-safe tails.

### Phase 4. Decode And Block Lookup Slimming

Action items:

- After the cursor loop lands, remove redundant decode-cache lookups inside active block-tail execution.
- Cache or carry block-op slab positions through the active cursor when safe.
- Avoid `peek_arm7tdmi_decoded_instruction_for_current_execution` before a path that immediately consumes the active cursor anyway.
- Keep the ordinary decode cache path untouched for standard interpreter execution.

Exit criteria:

- Decode-cache lookup, active block decoded lookup, `DecodedBlockOpSlab::block_op`, and active-block slot-state helpers shrink without reducing cache correctness.

## Priority 2. Shared Runtime Boundary Contract

Runtime boundary work remains a large second bucket and is the safety contract for CPU batching.

### Phase 1. Machine-Local Quiet Window

Current status:

- Runtime fence cycle queries can use cached scheduler boundary cycle counts directly when only the cycle count is needed.
- Eventless spans can be consumed directly for the first proven quiet slice.
- Exact one-cycle boundaries use a narrower service path than the broad hardware chunk path.

Action items:

- Promote the existing fence helpers into a named quiet-window proof that returns both maximum safe cycles and the source that stops the proof when requested.
- Let both runtime service and active-tail CPU loops consume this proof without duplicate boundary planning.
- Keep host publication out of the proof unless deterministic publication is explicitly part of the run mode.
- Add randomized max-window tests that compare required observation states across different allowed local windows.

Exit criteria:

- Runtime work moves out of `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, and `advance_eventless_runtime_cycles`.

### Phase 2. Exact Boundary Source Narrowing

Action items:

- Continue narrowing `service_exact_runtime_boundary_cycle` by source.
- Audit simultaneous-source cases in this order: PPU plus DMA trigger, timer plus IRQ delay, serial activity, audio sample plus timer overflow.
- Eventlessly advance unaffected timer/audio/PPU/serial state for the same cycle where this is proven equivalent.
- Keep broad hardware chunk service as the fallback for unknown or multi-source cases until proven.

Exit criteria:

- Exact-boundary service moves down while HBlank, VBlank, timer overflow, DMA activation, audio sample, IRQ entry, and serial transfer state match the conservative path.

### Phase 3. Boundary Diagnostics Only When Asked

Action items:

- Keep runtime and DMA diagnostic counters gated.
- Ensure normal desktop playback does not pay full diagnostic aggregation costs.
- Use diagnostic mode to explain boundary reasons before changing scheduler policy.

Exit criteria:

- Diagnostic collection remains useful for target selection but does not reappear as a normal-playback top bucket.

## Priority 3. Thumb Block Transfer And Memory Payload Specialization

Thumb block transfer is still visible enough for focused work, especially after active-tail scaffolding starts moving down.

### Phase 1. Decoded Transfer Plans

Current status:

- Decoded Thumb block-transfer opcodes cache shape facts.
- Common non-empty Thumb stores skip the PC-adjustment closure; empty-list stores keep the PC-plus-two behavior.

Action items:

- Precompute register-mask walk plans for stable decoded Thumb block transfers.
- Carry transferred word count, first register, last register, base writeback, empty-list, and PC-load facts as compact decoded metadata.
- Avoid repeated mask scans where the decoded form is stable.
- Keep PC load, empty-list behavior, base-in-list load writeback, alignment, and memory exception behavior exact.

Exit criteria:

- `execute_decoded_arm7tdmi_thumb_block_data_transfer_opcode`, load/store helpers, and mask-walk support move down without changing edge cases.

### Phase 2. Safe Region Payload Paths

Action items:

- Specialize safe WRAM/ROM transfer payloads only where the memory region and access ordering are proven.
- Leave MMIO, BIOS-sensitive, cartridge side-effect, and executable-memory-writing cases on the generic path.
- Add invalidation tests before widening store-heavy cases.

Exit criteria:

- Transfer payload work gets cheaper for stable memory regions while memory-visible device behavior stays exact under buggy guest code.

## Priority 4. PPU Row-Level Render And Publication Scale-Out

PPU is no longer the top target, but it is still a clean second-tier batch after CPU/runtime work.

### Phase 1. Display Frequency Report

Current status:

- Direct bitmap scanline eligibility has typed hit/miss results.
- Display-mode, object/window/blending, direct-path hit, and miss-reason counts are available under diagnostics.

Action items:

- Run or expose a concise diagnostic report showing dominant display modes, direct-path hit rate, miss reasons, object/window/blending samples, and mode-4 frequency.
- Choose bitmap, text, affine, or object-row work from measured frequency.

Exit criteria:

- The next PPU slice is chosen from scanline frequency, not guesses.

### Phase 2. Object Row And Mode-4 Follow-Up

Current status:

- Object-free bitmap rows write final color runs while copying from VRAM.
- Object-enabled non-alpha bitmap fallback stages frontmost object rows and walks spans.
- Object-enabled direct bitmap overlays consume staged visibility/priority/color arrays.

Action items:

- Reduce object cache construction cost for common object-enabled bitmap rows.
- Specialize direct mode-4 row writing and palette access where row shape is simple.
- Reuse staged object-row data across the scanline where visibility rules allow it.
- Keep alpha, windows, object-window, mosaic, and debug query behavior on audited fallbacks until proven.

Exit criteria:

- Bitmap games with normal object rendering pay for object visibility once per row and avoid per-pixel planner searches where possible.

### Phase 3. Publication Decoupling

Action items:

- Use frame publication diagnostics to decide whether stale-frame dropping or frame-slot changes matter.
- Allow host publication to drop stale frames without blocking machine stepping.
- Keep every hardware-visible PPU edge serviced even when the host does not consume a frame.

Exit criteria:

- Desktop presentation pressure cannot become a hardware timing optimization.

## Priority 5. DMA And Memory-Map Service Cost

DMA is a secondary target in the latest profile. It should be worked only from diagnostics or when touching adjacent code.

### Phase 1. Pending Probe Shape

Current status:

- All-pending DMA service has a cheap pending-channel guard.
- DMA diagnostics count trigger source, timing, channel, width, regions, remaining-transfer bucket, completed transfers, and audio-MMIO replay safety.

Action items:

- Use diagnostic runs to determine whether DMA cost is repeated pending probes, short real transfers, long stable bursts, or memory-map setup.
- If repeated pending probes remain material, add a narrower pending-state query.
- If diagnostics show mostly real payload work, do not optimize the probe path further.

Exit criteria:

- The next DMA slice is selected from transfer shape, not profiler names alone.

### Phase 2. Burst-Local Detached Views

Action items:

- Audit `with_io_register_bank_and_non_io_memory_mut` and mapped-bus detached views for setup repeated inside stable DMA bursts.
- Prototype burst-local memory views only for long same-channel stable-region transfers.
- Preserve exact MMIO ordering, IO side effects, memory aliasing, and audio replay behavior.

Exit criteria:

- DMA-heavy workloads pay detached-device setup once per safe real burst, not once per unit.

## Priority 6. Session Step Windows And Cross-Machine Boundaries

The fixed linked-session step cap should become a deterministic synchronization-window scheduler, but only after machine-local boundary facts are stronger.

### Phase 1. Serial And Cross-Machine Fence Facts

Action items:

- Define the exact MMIO writes and serial states that can start link or JoyBus work observable by another machine.
- Expose a conservative "guest cannot start cross-machine work before cycle X" query.
- Include pending TAS/device/debug observation events in the same boundary API.
- Test guest-started serial transfers landing on the same cycle across different allowed max windows.

Exit criteria:

- Multi-machine quiet windows are blocked by real uncertainty only, not by a permanent "more than one GBA" rule.

### Phase 2. Quiet-Window Widening

Action items:

- Let runtime policy widen when all machines report no hardware, cross-machine, TAS, or diagnostic boundary before the proposed window.
- Keep a conservative ceiling for latency, stop responsiveness, and host audio buffering.
- Contract immediately for active serial, JoyBus, topology, TAS, or diagnostic activity.
- Test that independent GBAs can diverge, fault, or stall without being collapsed into shared state.

Exit criteria:

- Four-GBA desktop pays fewer coordinator barriers during quiet periods while link and TAS timing remain exact.

## Suggested Execution Order

1. Priority 1 Phase 1: expose active cursor shape and tests.
2. Priority 1 Phase 2: run runtime-safe register-only tails in a local loop to the shared fence.
3. Priority 2 Phase 1: promote the quiet-window proof so runtime service and CPU tail loops share it cleanly.
4. Priority 1 Phase 3: split a smaller register-only cached-op execution entry from the generic audited shell.
5. Priority 1 Phase 4: slim decode/block lookups that become redundant after the cursor loop.
6. Priority 2 Phase 2: narrow exact boundary service for the next proven source combinations.
7. Priority 3 Phase 1: precompute remaining Thumb block-transfer walk facts.
8. Priority 4 Phase 1 and Phase 2: run display diagnostics, then attack object-row or mode-4 PPU paths selected by frequency.
9. Priority 5: run explicit DMA diagnostics and only then choose pending-query or burst-local view work.
10. Priority 6: widen cross-machine step windows only after machine-local and serial/cross-machine fence facts are strong.

Reprofile after several structural slices, not after every helper tweak. Stop and document before landing any optimization that changes memory-visible device behavior, cross-machine timing, or deterministic TAS event semantics.
