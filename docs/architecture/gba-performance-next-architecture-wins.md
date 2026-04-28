# GBA Performance Next Architecture Wins

Purpose: keep a living plan for the large GBA performance wins that remain after the four-linked-GBA desktop and audio profiles. This document lists remaining work only; completed slices belong in session logs and narrower architecture notes.

The goal is structural speed without weakening the product model from the README: independent devices, deterministic TAS and lab events, machine-accurate memory and hardware behavior, and host presentation as an output of emulation rather than a shortcut around it.

Detailed working notes live in:

- `gba-runtime-chunk-scheduler-plan.md`
- `gba-ppu-renderer-plan.md`
- `gba-ppu-scaleout-plan.md`
- `arm7tdmi-execution-model-plan.md`
- `arm7tdmi-block-prefix-metadata-plan.md`

## Current Profile Read

The newest four-GBA desktop profile is a clean target-selection profile. The earlier diagnostic-array distortion is gone from normal playback: `GbaMachineDmaServiceDiagnostics::accumulate`, `saturating_add_counter_array`, and fixed-array diagnostic iterator frames are no longer defining the shape. The remaining work is real emulator structure.

Main signals:

- ARM7TDMI execution is now the dominant category. Cached instruction execution is about 49.5%, the fallback execution entry is about 42.1%, the cached execution closure is about 35.7%, active block-tail execution is about 10%, Thumb cached execution is about 9.7%, decode-cache lookup is about 5.5%, and begin-instruction timing is about 6.6%. This says the next batch should reduce repeated per-instruction interpreter scaffolding, especially around active block-tail runs and timing/fence checks.
- Runtime boundary service is still a major second bucket. `service_runtime_step_cycles` is about 19.4%, `service_instruction_runtime_boundaries` about 13.5%, `service_exact_runtime_boundary_cycle` about 12.6%, `try_advance_runtime_eventlessly` about 5.0%, and `advance_eventless_runtime_cycles` about 4.2%. This is still worth architectural work, and it is also the enabling proof needed for safer CPU block-tail batching.
- PPU visible-frame capture remains a clean next-tier target: `step_ppu_and_capture_visible_frame` is about 12.0%, `capture_current_visible_scanline` about 11.7%, bitmap scanline prep about 10.5%, and bitmap pixel resolution about 5.6%. The previous direct overlay and span fallback work helped, but common bitmap/object-row work is still large enough to queue for the next batch after CPU/runtime fences.
- DMA service is now a real but smaller bucket rather than a diagnostic mirage. The top DMA paths are around 5.6% for all-pending service, 4.6% for next-transfer service, 4.5% for IO/non-IO memory-map access, and 4.2% for mapped-bus detached views. Keep DMA behind CPU/runtime/PPU unless a diagnostic run shows long stable bursts or repeated pending probes dominating useful work.
- Low-level CPU helper costs are visible but should not become isolated micro-work. `instruction_width_bytes`, `normalize_bus_address`, register reads, execution mode checks, current fetch stream build/consume, and timing-surface access all show up because the interpreter is still retiring a lot of single instructions through generic scaffolding.
- Desktop/audio host cost is not the problem in this profile. `cpal` is absent from the visible top bucket; audio emulation itself is around 1.2%.

Implication: do not reprofile immediately. The next batch should hit the shared CPU/runtime architecture: active block-tail fence reduction plus machine-local quiet-window proof. After that, take the PPU bitmap/object-row batch before another profile unless implementation reveals a correctness blocker.

## Priority 0. Selected Next Batch

The profile selects a concrete multi-slice batch:

1. Build or expose the conservative machine-local quiet-window proof needed by both runtime stepping and active block-tail CPU runs.
2. Use that proof to let active block-tail execution run to a known fence without repeated peek/classify/decode/deadline work every instruction.
3. Narrow the exact runtime-boundary service path only where it naturally falls out of the shared proof work.
4. Follow with a PPU bitmap/object-row pass if the CPU/runtime batch lands cleanly.

Out of scope for this batch:

- More diagnostic aggregation tuning for normal playback.
- DMA burst-local memory views unless diagnostics first prove the workload shape.
- Cross-machine step-window widening before machine-local quiet-window facts are solid.

Exit criteria:

- Active block-tail execution pays fewer repeated lookup/classification/fence checks in ordinary four-GBA playback.
- Runtime boundary work moves down without weakening deterministic TAS, hardware-edge, or memory-visible behavior.
- The generic interpreter fallback remains the audited correctness path for unknown, MMIO-heavy, self-modifying, or boundary-sensitive cases.

## Non-Negotiables

### Independent devices

Do not optimize four repeated ROM launches by running one GBA and mirroring its state or outputs into the other GBAs.

The four GBAs represent four independent physical devices. They must be able to diverge through input, serial, save state, cartridge behavior, or faults. One console crashing, stalling, or running corrupted code must not imply the others did the same thing.

Acceptable sharing is limited to immutable or host-owned facts that do not collapse machine identity, such as shared ROM bytes, ROM metadata, or read-only decoded facts consumed under each machine's own execution contract.

### Deterministic event boundaries

Adaptive stepping is allowed only between deterministic emulated boundaries. It must never depend on wall-clock jitter, OS scheduling, paint timing, audio queue fullness, worker runtime duration, or any other host artifact.

The session scheduler may choose a larger step window when no deterministic boundary is pending. It must stop exactly at the earliest pending boundary from this set:

- hardware boundaries from each machine, such as PPU phase edges, timer overflow edges, audio sample edges, DMA-visible follow-up timing, IRQ entry deadlines, low-power wake edges, and serial transfer edges;
- cross-machine boundaries, such as link cable transfer rendezvous, JoyBus host work, topology changes, and cable attach or detach events;
- TAS/device-event boundaries, such as key state changes, cartridge or save-media changes, power/reset events, controller swaps, and other physical session events;
- observation boundaries requested by deterministic tooling, such as TAS rule checks, breakpoints, trace sampling, or reference-diff snapshots;
- host publication boundaries only when the publication contract is part of the deterministic run mode.

Frame-oriented TAS should compile into this lower-level event model. A normal per-frame input file can still mean "set these keys at visual frame N" or "set these keys at VBlank N," but the stored event becomes an exact emulated timestamp. Sub-frame TAS inputs are available when real hardware behavior needs them.

Playback should not need to record incidental chunk sizes. A replay is correct if it replays the same deterministic event timeline and reaches the same hardware-visible states at the same required observation points. A debug or repro mode may record scheduler decisions, but those decisions are diagnostic evidence, not the source of truth.

## Priority 1. Shared Runtime/CPU Fence Contract

The next runtime win is tied directly to the next CPU win. Active block-tail execution needs a conservative "safe until cycle N" answer, and runtime stepping needs the same answer to stop re-entering boundary planning after tiny slices. Build one machine-local quiet-window contract and let both systems consume it.

### Phase 1. Boundary reason and span telemetry

Current status:

- Machine step outcomes now expose gated runtime-boundary diagnostics for exact-cycle service, full hardware chunks, eventless advances, failed eventless proofs, reason counts, and span buckets.
- Runtime linked-session diagnostics aggregate those counters across machines.
- Headless smoke JSON reports the aggregate reason and span counters so the next profile can separate real hardware-edge frequency from proof failures.

Remaining action items:

- Use the counters to validate which source most often terminates the proposed quiet window while implementing the shared proof.
- Keep this telemetry gated; it should guide the batch, not become a normal playback cost.

Exit criteria:

- A perf/smoke run can say which boundary reason is forcing the small steps.
- Runtime diagnostics can distinguish "many required hardware edges" from "we failed to prove a quiet span."

### Phase 2. Exact-boundary narrow service

Current status:

- Cached one-cycle machine-local eventful boundaries now use `service_exact_runtime_boundary_cycle` instead of the broad hardware chunk path.
- Exact-source service is counted separately from full hardware chunk fallback in diagnostics.
- Due-now machine-local eventful boundaries now use the same exact one-cycle service path instead of falling back to `step_runtime_hardware_chunk`.
- Runtime deadline source masks are represented directly on the source enum, removing a hot match from repeated cache checks.
- Same-cycle PPU phase edge plus timer overflow service is covered against the conservative broad hardware chunk path. Timer edges still service coupled audio work, but they are not mislabeled as audio sample boundaries.

Action items:

- Continue narrowing exact-source service so it services only the due sources plus coupled sources, while eventlessly advancing unaffected timer/audio/PPU/serial state for the same cycle.
- Audit and test remaining simultaneous-source cases: PPU plus DMA trigger, timer plus IRQ delay, and serial activity.
- Keep full hardware chunk service as the conservative fallback for unknown or multi-source cases until explicitly proven.
- Treat this as subordinate to the quiet-window proof unless a simultaneous-source correctness case blocks CPU fence work.

Exit criteria:

- Profiles move time out of broad `step_runtime_hardware_chunk` and into cheaper exact-source service.
- Hardware-visible state at HBlank, VBlank, timer overflow, DMA activation, audio sample, IRQ entry, and serial transfer points matches the conservative path.

### Phase 3. Machine-local quiet-window proof

Action items:

- Add a conservative `no machine-local boundary before cycle N` query that rolls up cached PPU, audio, timer, serial, IRQ delay, and audio MMIO replay facts.
- Let instruction runtime service and active block-tail CPU execution ask for this proof once per batch/fence instead of re-entering boundary planning after every tiny cycle slice.
- Keep public host publication out of the proof unless deterministic publication is explicitly part of the run mode.
- Add randomized max-window tests that preserve the same deterministic event timeline and compare required observation states.

Exit criteria:

- Runtime work moves out of `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `try_advance_runtime_eventlessly`, and `advance_eventless_runtime_cycles`.
- Changing allowed local step windows does not change hardware-visible state at required boundaries.

### Phase 4. Deadline-cache cleanup while already in the area

Current status:

- Eventless and hardware-chunk deadline consumption now update armed source cycle counters directly instead of re-entering generic source refresh/invalidation helpers for every elapsed-cycle subtraction.

Action items:

- Replace remaining hot `GbaMachineRuntimeDeadlineSource::bitmask()` calls with stored masks or const masks where this does not make the API less clear.
- Continue specific-source invalidation only when touching a path for boundary architecture.
- Do not spend a standalone phase shaving cache helper overhead unless a new profile shows it has become the limiting bucket.

Exit criteria:

- Cache maintenance does not dominate the profile after the boundary-frequency work.
- Cache cleanups remain subordinate to correctness and deterministic boundary proof.

## Priority 2. PPU Render And Publication Scale-Out

Visible-frame capture is still a clean target in the latest profile. The target is not a tiny pixel helper improvement; the target is making common live-output modes cheap while preserving the generic resolver for complex cases.

### Phase 1. Live mode counters and miss reasons

Current status:

- Direct bitmap scanline eligibility now has a single classified path result with hit mode/source origin or a typed miss reason.
- Machine/runtime diagnostics and headless smoke reports expose the current direct bitmap path label and miss reason when diagnostic collection is enabled.
- Diagnostic collection now aggregates display-mode, object/window/blending, direct-path hit, and direct-path miss-reason sample counts.

Action items:

- Feed aggregate diagnostic counts into the next smoke/perf run or targeted diagnostic run and choose the bitmap, text, affine, or object-row slice from actual frequency.
- Keep counters low-overhead and gated so they do not become the new runtime cost.
- Add a short diagnostic report in the desktop/headless run output that exposes dominant display modes, direct-path hit rate, miss reasons, and object/window/blending samples.

Exit criteria:

- The next PPU slice is chosen from measured scanline frequency, not from guessing which mode matters.

### Phase 2. Bitmap scanline and object-row fast paths

Current status:

- Object-free direct bitmap scanlines now build final color runs while copying the bitmap row from VRAM, avoiding the extra full-row color run pass. Object-enabled direct bitmap scanlines still use the audited overlay path.
- Generic bitmap fallback now walks shared compositing/backdrop spans and resolves pixels inside each span instead of looking up both segment types for every pixel.
- Object-enabled direct bitmap overlays now consume the staged frontmost object row as visibility/priority/color arrays, avoiding per-pixel object reconstruction in the direct overlay pass.

Action items:

- Continue moving live bitmap output toward row-level runs instead of per-pixel planner searches.
- Specialize the common "windows, blending, and object-window inactive" bitmap path without weakening alpha, windows, object-window, mosaic, or debug query behavior.
- Reuse staged object-row data across the scanline where visibility rules allow it.
- Avoid repeated `bitmap_output_segments_for_pixel` and object visibility planner searches on scanlines that can be represented as row runs.
- Keep the generic resolver as the audited fallback for complex scanlines.

Exit criteria:

- Bitmap games with normal object rendering pay for object visibility once per row, not through repeated per-pixel planner queries.
- Generic resolver cost shrinks to the cases that actually need generic behavior.

### Phase 3. Publication decoupling

Current status:

- Runtime diagnostics now count attempted, written, and dropped frame publications, including lock misses, missing console slots, busy frame slots, and borrowed frame slots.

Action items:

- Use the publication diagnostics to decide whether stale-frame dropping or frame-slot changes are the next presentation bottleneck.
- Allow host publication to drop stale frames without blocking machine stepping.
- Keep every hardware-visible PPU edge serviced even when the host does not consume a frame.

Exit criteria:

- Desktop presentation pressure cannot accidentally become a hardware timing optimization.

## Priority 3. ARM7TDMI Execution Architecture

The CPU path is the largest broad category in the clean profile. Continue CPU work when it removes repeated structural interpreter work, not when it only trims a small helper.

Constraints:

- no JIT yet;
- no runahead through unknown hardware boundaries;
- no fused semantics that skip visible instruction retirement;
- no stale decoded facts after writable executable memory changes.

### Phase 1. Active block-tail fence reduction

Current status:

- Active block-tail execution can already run a register-only tail until the next runtime fence.
- Register-only prebatchable instructions, including runtime-safe active block tails, now skip post-instruction DMA service probes because they cannot request DMA.

Action items:

- Teach active block-tail execution to run until the next known fence without re-peeking, re-classifying, and reloading the same decoded facts every instruction.
- Carry an active decoded-op cursor through the tail where the block metadata proves the next instruction is still runtime-safe.
- Reconcile runtime timing and device boundaries at the fence before any next batch begins.
- Reuse the machine-local quiet-window proof from Priority 1 so CPU batching and hardware boundary timing share one conservative contract.
- Keep memory-write, branch, PC-load, exception, IRQ, DMA-triggering, and MMIO-sensitive instructions as explicit fence exits until each family is audited.
- Keep the audit path enabled for targeted correctness runs.

Exit criteria:

- Profiles move time out of repeated peek, classify, cached instruction lookup, and deadline helpers.
- The same deterministic event timeline reaches the same hardware-visible states with and without metadata-guided stopping.

### Phase 2. Remaining Thumb block-transfer specialization

Action items:

- Precompute register-mask walk plans where the decoded form is stable.
- Precompute or specialize region timing for safe ROM/WRAM transfer cases.
- Keep PC load, CPSR/SPSR, writeback, alignment, and memory exception behavior exact.
- Keep MMIO, BIOS-sensitive, and executable-memory-writing cases on explicit slow paths until audited.

Exit criteria:

- The current Thumb transfer family stops paying repeated mask-walk and timing setup where stable cached facts are enough.
- Store-heavy widening has an invalidation test story before it becomes the default.

### Phase 3. Broader decoded-family coverage

Action items:

- Prioritize common instruction families shown in owner-relevant profiles.
- Expand cached execution only for families that are timing-safe and non-MMIO-heavy.
- Defer store-family widening until executable RAM write invalidation and active-cursor teardown policy are deliberately revisited.
- Keep odd Game Pak, BIOS, and MMIO-sensitive cases on the slow path until explicitly validated.

Exit criteria:

- The block path covers a materially larger share of common instruction streams.
- Widening coverage remains evidence-driven instead of speculative.

## Priority 4. DMA And Memory-Map Service Cost

DMA service and mapped-bus detached-device access still show up enough to deserve their own track. The diagnostic aggregation distortion is gone, so this is now a real secondary cost. It is not larger than CPU/runtime/PPU in the clean profile, so keep it queued until diagnostic counters show whether this is repeated pending probing, short real transfers, long stable bursts, or memory-map setup.

### Phase 1. DMA reason counters

Current status:

- DMA service diagnostics now count transfer trigger source, transfer timing, channel, width, source region, destination region, remaining-transfer-unit bucket, completed channel transfers, and audio-MMIO replay-unsafe transfers.
- The counters flow through machine step outcomes, runtime linked-session diagnostics, and headless smoke JSON.
- Counter collection is gated by step collection mode. Live playback keeps scalar transfer counts and audio-MMIO replay safety summaries, while full diagnostics intentionally collect the shape histograms.
- Full diagnostics now skip all-zero summary merges, so diagnostic aggregation should scale with real DMA activity instead of instruction count.

Remaining action items:

- Run a diagnostic smoke/profile pass only when ready to pick a DMA slice, then decide whether the next DMA task is true payload work, detached memory view setup, audio replay summary work, or repeated pending-transfer probing.
- If repeated pending probing is material, add a narrower pending-state query before touching memory-map setup.
- If explicit full diagnostics are too slow for diagnostic runs, replace iterator/zip-based fixed counter aggregation with direct loops or windowed aggregation while keeping the mode honest about fidelity.

Exit criteria:

- The next DMA slice is selected from measured transfer shape, not from profiler names alone.
- The reported trigger/timing/region buckets can explain the hot DMA profile for at least one representative run.

### Phase 2. Detached-memory access cleanup

Action items:

- Audit `with_io_register_bank_and_non_io_memory_mut` and mapped-bus detached views for repeated setup that can be carried across a DMA burst.
- If diagnostics show long same-channel bursts through stable source/destination regions, prototype a burst-local memory view that is created once per real burst, not once per transfer unit.
- If diagnostics show mostly one-unit transfers or MMIO-heavy destinations, leave burst-local views alone and move the DMA track behind runtime/PPU work.
- Preserve exact MMIO ordering, IO register bank side effects, and memory aliasing behavior.
- Keep device emulation memory-correct under buggy or malicious guest code.

Exit criteria:

- DMA-heavy workloads pay for detached-device setup once per real burst where safe, not repeatedly for stable facts.

## Priority 5. Session Step Windows And Cross-Machine Boundaries

The fixed linked-session step cap should become a deterministic synchronization-window scheduler, but only after machine-local boundary facts are stronger. The window can widen only when every machine and session device proves no exact boundary is due before the proposed stop cycle.

### Phase 1. Serial-start and cross-machine fence facts

Action items:

- Define the exact MMIO writes and serial states that can start link or JoyBus work observable by another machine.
- Expose a conservative "guest cannot start cross-machine work before cycle X" query, with unknown cases stopping immediately.
- Include pending TAS/device/debug observation events in the same boundary API.
- Add tests for guest-started serial transfers landing on the same cycle across different allowed max windows.

Exit criteria:

- Multi-machine quiet windows are blocked by real uncertainty only, not by a permanent "more than one GBA" rule.

### Phase 2. Quiet-window widening

Action items:

- Let runtime policy widen when all machines report no hardware, cross-machine, TAS, or diagnostic boundary before the proposed window.
- Keep a conservative ceiling for latency, stop responsiveness, and host audio buffering.
- Contract immediately for active serial, JoyBus, topology, TAS, or diagnostic activity.
- Test that independent GBAs can diverge, fault, or stall without being collapsed into shared state.

Exit criteria:

- Four-GBA desktop pays fewer coordinator barriers during quiet periods while link and TAS timing remain exact.

## Suggested Execution Order

1. Priority 1 Phase 3 plus Priority 3 Phase 1: build the machine-local quiet-window proof and use it to run active block tails to a known fence with fewer repeated peek/classify/decode/deadline checks.
2. Priority 1 Phase 2: while touching the proof and fence code, narrow exact-boundary service for proven single-source cases only; leave unknown and multi-source cases on the conservative path.
3. Priority 2 Phase 1 and Phase 2: use display diagnostics to pick the common scanline path, then specialize object row construction or generic bitmap resolution if PPU capture remains near the top.
4. Priority 3 Phase 2: specialize remaining Thumb block-transfer work only after the active-tail/fence path lands cleanly.
5. Priority 4: run an explicit DMA diagnostic pass before touching DMA architecture; pursue pending-query or detached-memory burst cleanup only if counters show it is the right shape.
6. Priority 5: widen cross-machine step windows after machine-local boundary facts are strong enough to make it safe.

Reprofile after each structural batch, not after every helper tweak. Stop and document before landing any optimization that changes memory-visible device behavior, cross-machine timing, or deterministic TAS event semantics.
