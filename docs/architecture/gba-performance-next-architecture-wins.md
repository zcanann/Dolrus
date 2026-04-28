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

The latest four-GBA desktop profile is still useful for relative shape, but several of its loudest prior-profile buckets have now been addressed in one batch: empty DMA diagnostic aggregation is skipped, direct bitmap object overlays consume staged row-cache arrays directly, and DMA-quiet CPU instructions no longer probe the DMA service path after every register-only instruction. The next profile should be a cleaner target-selection profile rather than a one-change micro-check.

Main signals:

- DMA diagnostic aggregation was the loudest named problem. Live playback services DMA while skipping DMA shape histograms unless full diagnostics are explicitly requested, and full diagnostic mode now avoids merging all-zero DMA diagnostic summaries for instructions and boundary checks that serviced no transfers.
- Real runtime boundary work is still material but less dominant than before: `service_runtime_step_cycles` is about 16.5%, `service_instruction_runtime_boundaries` about 11.6%, `service_exact_runtime_boundary_cycle` about 11.6%, and eventless proof/advance helpers together around 7%.
- PPU visible-frame capture remains a clean structural target: `step_ppu_and_capture_visible_frame` is about 11%, `capture_current_visible_scanline` about 11%, and bitmap scanline prep about 10%. Generic bitmap fallback now advances over shared compositing/backdrop spans, and direct bitmap object overlays no longer reconstruct object pixels during the overlay pass. The next profile should show whether remaining PPU work is object row construction, generic pixel resolution, or other common direct paths.
- ARM7TDMI execution is the largest real emulator category once diagnostic overhead is discounted: cached instruction execution is about 34%, the fallback execution entry is about 30%, active block-tail execution is around 6%, and decode-cache lookup is still visible. Register-only DMA-quiet instructions now skip post-instruction DMA probes, so worthwhile CPU work after the next profile is still architectural: active block-tail fence reduction, cached lookup reduction, and decoded-family expansion.
- DMA service itself is still relevant but not yet proven to be the top real cost. A real DMA payload/service bucket should be re-evaluated after the diagnostic empty-merge fix and DMA-quiet instruction probe skip.
- Deadline-cache mechanics are no longer a lead target. Keep any remaining cache cleanup subordinate to runtime boundary architecture.

Implication: reprofile ordinary four-GBA playback after this batch. Then choose between runtime quiet-window work, PPU bitmap/object-row scale-out, and active block-tail CPU architecture from the cleaner profile. Do not optimize diagnostic array zips further unless an explicit diagnostic run proves full diagnostics themselves are too slow to use.

## Priority 0. Clean Reprofile And Target Selection

The next action is measurement discipline, not another speculative hot helper pass.

Action items:

- Reprofile normal four-GBA desktop playback with live collection, audio enabled, and no full diagnostic collection.
- Run a separate explicit diagnostic smoke/profile pass only when DMA, PPU, or runtime reason counters are needed.
- Compare the clean profile against the last distorted profile and update this document before choosing deeper DMA work.

Exit criteria:

- `GbaMachineDmaServiceDiagnostics::accumulate`, `saturating_add_counter_array`, and fixed-array diagnostic iterator frames are absent from the normal live hot path.
- The next implementation target is selected from real emulation cost: runtime boundary churn, PPU scanline work, CPU block/decode overhead, or true DMA payload service.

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

## Priority 1. Runtime Boundary Frequency

After diagnostic overhead is removed from the hot profile, the next runtime win is not more public-summary trimming. The hot work is how often we enter boundary service and how much machinery each exact boundary pays. The goal is to make the machine prove larger local quiet spans and service exact hardware edges with the narrowest correct path.

### Phase 1. Boundary reason and span telemetry

Current status:

- Machine step outcomes now expose gated runtime-boundary diagnostics for exact-cycle service, full hardware chunks, eventless advances, failed eventless proofs, reason counts, and span buckets.
- Runtime linked-session diagnostics aggregate those counters across machines.
- Headless smoke JSON reports the aggregate reason and span counters so the next profile can separate real hardware-edge frequency from proof failures.

Remaining action items:

- Use the counters to decide whether the next runtime slice is PPU/audio/timer exact-edge frequency, IRQ delay, audio MMIO replay, or serial conservatism.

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

- Use the next profile and diagnostics to confirm broad `step_runtime_hardware_chunk` is now limited to genuinely unknown, multi-cycle, or conservative fallback cases.
- Continue narrowing exact-source service so it services only the due sources plus coupled sources, while eventlessly advancing unaffected timer/audio/PPU/serial state for the same cycle.
- Audit and test remaining simultaneous-source cases: PPU plus DMA trigger, timer plus IRQ delay, and serial activity.
- Keep full hardware chunk service as the conservative fallback for unknown or multi-source cases until explicitly proven.

Exit criteria:

- Profiles move time out of broad `step_runtime_hardware_chunk` and into cheaper exact-source service.
- Hardware-visible state at HBlank, VBlank, timer overflow, DMA activation, audio sample, IRQ entry, and serial transfer points matches the conservative path.

### Phase 3. Machine-local quiet-window proof

Action items:

- Add a conservative `no machine-local boundary before cycle N` query that rolls up cached PPU, audio, timer, serial, IRQ delay, and audio MMIO replay facts.
- Let instruction runtime service ask for this proof once per batch/fence instead of re-entering boundary planning after every tiny cycle slice.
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

- Feed aggregate diagnostic counts into the next smoke/perf run and choose the bitmap, text, affine, or object-row slice from actual frequency.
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
- Specialize the common "windows and blending inactive" bitmap path without weakening alpha, windows, object-window, mosaic, or debug query behavior.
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

The CPU path is still the largest broad category, but it is fragmented. Continue CPU work when it removes repeated structural interpreter work, not when it only trims a small helper.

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

- Teach active block-tail execution to run until the next known fence without re-peeking and re-classifying the same facts every instruction.
- Reconcile runtime timing and device boundaries at the fence, before any next batch begins.
- Reuse the machine-local quiet-window proof from Priority 1 so CPU batching and hardware boundary timing share one conservative contract.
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

DMA service and mapped-bus detached-device access still show up enough to deserve their own track. However, the latest profile is dominated by DMA diagnostic aggregation, so do not interpret the diagnostic bucket as proof that payload DMA architecture is the top target.

### Phase 1. DMA reason counters

Current status:

- DMA service diagnostics now count transfer trigger source, transfer timing, channel, width, source region, destination region, remaining-transfer-unit bucket, completed channel transfers, and audio-MMIO replay-unsafe transfers.
- The counters flow through machine step outcomes, runtime linked-session diagnostics, and headless smoke JSON.
- Counter collection is gated by step collection mode. Live playback keeps scalar transfer counts and audio-MMIO replay safety summaries, while full diagnostics intentionally collect the shape histograms.
- Full diagnostics now skip all-zero summary merges, so diagnostic aggregation should scale with real DMA activity instead of instruction count. Reprofile clean playback before picking deeper DMA work.

Remaining action items:

- Run a diagnostic smoke/profile pass and decide whether the next DMA slice is true payload work, detached memory view setup, audio replay summary work, or repeated pending-transfer probing.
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

1. Priority 0: reprofile normal four-GBA desktop playback with live collection and audio enabled; run explicit diagnostics separately only when counters are needed.
2. Priority 1 Phase 3: add machine-local quiet-window proof and randomized window equivalence tests if runtime boundary churn remains high in the clean profile.
3. Priority 2 Phase 1 and Phase 2: use display diagnostics to pick the common scanline path, then specialize object row construction or generic bitmap resolution if PPU capture remains near the top.
4. Priority 3 Phase 1: reduce active block-tail repeated lookup/classification using the same conservative boundary proof if CPU remains the largest real bucket.
5. Priority 4 Phase 2: pursue detached-memory burst cleanup only if DMA counters from an explicit diagnostic run show longer stable bursts or repeated setup dominating useful DMA work.
6. Optional diagnostic cleanup: make full diagnostic aggregation cheaper only if explicit diagnostic runs are too slow to use.
7. Priority 5: widen cross-machine step windows after machine-local boundary facts are strong enough to make it safe.

Reprofile after each structural batch, not after every helper tweak. Stop and document before landing any optimization that changes memory-visible device behavior, cross-machine timing, or deterministic TAS event semantics.
