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

The latest four-GBA desktop profile, taken after cached Thumb block-transfer execution facts landed, changes the order of attack.

Main signals:

- Runtime boundary machinery is the loudest structural bucket now: `record_runtime_step_chunk` is about 26%, `record_instruction_timer_audio_step_chunks` about 18%, `service_runtime_boundary_chunk` about 14%, with deadline, timer, and eventless-advance helpers also visible.
- ARM7TDMI execution still dominates the overall run, but the next obvious CPU-only slice is smaller than the scheduler work. Cached instruction lookup, active block-tail execution, timing setup, and Thumb transfer execution remain worth improving.
- PPU visible-frame capture remains material: bitmap scanline prep and visible scanline capture are still double-digit percentages, and per-pixel bitmap/object work is still visible.
- DMA and memory-map detached-device work are now clearly worth tracking: DMA service plus mapped-bus detachment is not the top bucket, but it is large enough to become a planned follow-up rather than an incidental cleanup.
- Load-time ROM metadata work is no longer part of the active performance plan; recent shared immutable ROM/load-plan slices moved that out of the hot path.

Implication: continue the architecture plan, but prioritize runtime boundary reduction before squeezing the remaining Thumb block-transfer helper cost.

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

## Priority 1. Runtime Boundary Scheduler

The profile says the next big win is not optional diagnostic collection anymore. The hot work is required boundary servicing, repeated deadline queries, and small eventless chunks. The goal is to make the machine prove larger quiet spans while keeping every hardware-visible edge exact.

### Phase 1. Split boundary work from public summaries

Current status:

- Live desktop now selects `GbaMachineStepCollection::live_playback()`, which maps to `RuntimeEssentials`; headless smoke opts into `diagnostics()` explicitly because it consumes runtime diagnostic snapshots.
- Disabled ARM7TDMI execution diagnostics now use a disabled memory-diagnostics view instead of constructing a full borrowed history surface for every instruction.
- Runtime hardware-boundary servicing is named separately from public step diagnostics, and existing state-equivalence tests cover minimal timer IRQ behavior against full collection.

Action items:

- Add state-equivalence tests comparing minimal collection and full diagnostic collection after the same deterministic run.

Exit criteria:

- Live desktop does not allocate or aggregate public diagnostic summaries unless explicitly requested.
- Audio remains hooked up end to end while optional timing summaries can be disabled.

### Phase 2. Deadline-cache and boundary-query reduction

Current status:

- Runtime cycle service now uses the eventless advance proof for spans that have no exact hardware boundary, avoiding full hardware chunk construction and scratch summary aggregation for quiet spans.
- Per-source runtime deadline caching is in place for PPU, audio, timer, serial, IRQ delay, and audio MMIO replay; invalidation coverage still needs targeted audit before the exact-now guard can be relaxed.
- The exact-boundary guard now trusts valid cached eventful boundaries and only refreshes invalid per-source facts, removing repeated PPU/audio/timer refreshes from the common cached path.
- Exact one-cycle boundary service now consumes unaffected advanceable source deadlines and invalidates only serviced/coupled eventful sources plus serial, instead of discarding all eventful deadline facts after every exact boundary.
- Low-power and disabled-CPU runtime service now preserves existing eventful deadline facts when no CPU/MMIO mutation occurred before the hardware runtime loop.
- Full hardware runtime chunks now also consume unserviced advanceable deadline facts and invalidate only sources actually serviced by the chunk, with timer-to-audio coupling preserved.
- Derived eventful and non-low-power scheduler boundary caches now survive quiet/eventless consumption when their source set is advanceable and unserviced, avoiding repeated min-boundary recombination after safe cycle advances.
- Eventless advance resolution now answers directly from a valid eventful boundary cache, including exact-zero publication, instead of performing a separate exact-now check and then querying the same boundary again.

Action items:

- Add a conservative `no boundary before cycle N` query for machine-local hardware state.
- Stop asking subsystems for the same boundary facts after instructions that cannot change those facts.
- Continue tightening invalidation coverage so more runtime service paths update or consume specific source deadlines instead of invalidating all eventful sources.
- Add tests that randomize allowed max windows while preserving the deterministic event timeline.

Exit criteria:

- The runtime loop moves time out of repeated `next_eventless_runtime_boundary`, `exact_eventless_runtime_boundary_is_due`, timer deadline, and cached runtime-deadline helpers.
- Window-size changes do not alter hardware-visible state at required observation points.

### Phase 3. Audio, timer, and PPU aggregation

Current status:

- Produced audio samples are now published from the contiguous runtime scratch buffer once per public machine step instead of being copied chunk-by-chunk while recording runtime boundary summaries.

Action items:

- Aggregate audio/timer/PPU chunk outcomes without per-event public span work in live desktop mode.
- Keep exact sample generation, timer overflow, DMA trigger, IRQ, HBlank, and VBlank behavior.
- Make publication loss a host-output concern only; never skip emulated PPU state evolution.
- Add diagnostics that can explain whether time was spent on audio, timer, PPU, DMA, or IRQ boundary servicing.

Exit criteria:

- Live desktop can produce audio and frames without also producing full diagnostic chunk history.
- Dropped host frames are distinguishable from skipped emulation in tests or diagnostics.

## Priority 2. PPU Render And Publication Scale-Out

Visible-frame capture is still a large multiplier across four GBAs. The target is not a tiny pixel helper improvement; the target is making common live-output modes cheap while preserving the generic resolver for complex cases.

### Phase 1. Live mode counters and miss reasons

Current status:

- Direct bitmap scanline eligibility now has a single classified path result with hit mode/source origin or a typed miss reason.
- Machine/runtime diagnostics and headless smoke reports expose the current direct bitmap path label and miss reason when diagnostic collection is enabled.
- Diagnostic collection now aggregates display-mode, object/window/blending, direct-path hit, and direct-path miss-reason sample counts.

Action items:

- Feed the aggregate diagnostic counts into the next smoke/perf run and choose the bitmap, text, affine, or object-row slice from actual frequency.
- Keep counters low-overhead and gated so they do not become the new runtime cost.

Exit criteria:

- The next PPU slice is chosen from measured scanline frequency, not from guessing which mode matters.

### Phase 2. Bitmap scanline and object-row fast paths

Action items:

- Continue moving live bitmap output toward row-level runs instead of per-pixel planner searches.
- Specialize the common "windows and blending inactive" path without weakening alpha, windows, object-window, mosaic, or debug query behavior.
- Reuse staged object-row data across the scanline where visibility rules allow it.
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

The CPU path is still important, but the latest profile makes it the third active priority rather than the next first move. Continue CPU work when it removes repeated structural interpreter work, not when it only trims a small helper.

Constraints:

- no JIT yet;
- no runahead through unknown hardware boundaries;
- no fused semantics that skip visible instruction retirement;
- no stale decoded facts after writable executable memory changes.

### Phase 1. Active block-tail fence reduction

Action items:

- Teach active block-tail execution to run until the next known fence without re-peeking and re-classifying the same facts every instruction.
- Reconcile runtime timing and device boundaries at the fence, before any next batch begins.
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

DMA service and mapped-bus detached-device access now show up enough to deserve their own track. This is not first in line, but it should not remain invisible.

### Phase 1. DMA reason counters

Action items:

- Count DMA service calls by trigger source, active channel, transfer length, source region, destination region, and whether audio MMIO replay is involved.
- Keep the counters gated and low-overhead.
- Identify whether the visible cost is true DMA payload, detached memory view setup, audio replay summary work, or repeated "no transfer" probing.

Exit criteria:

- The next DMA slice is selected from measured transfer shape, not from profiler names alone.

### Phase 2. Detached-memory access cleanup

Action items:

- Audit `with_io_register_bank_and_non_io_memory_mut` and mapped-bus detached views for repeated setup that can be carried across a DMA burst.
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

1. Priority 1 Phase 1: separate required hardware boundary servicing from public summaries and make the profile names honest.
2. Priority 1 Phase 2: reduce repeated deadline queries and widen machine-local eventless spans.
3. Priority 1 Phase 3: aggregate audio/timer/PPU outcomes without public span work.
4. Priority 2 Phase 1 and Phase 2: measure PPU mode frequency, then specialize the common live bitmap row paths.
5. Priority 3 Phase 1: reduce active block-tail repeated lookup/classification only where the runtime boundary model can prove the fence.
6. Priority 4 Phase 1: add DMA/memory-map reason counters once runtime and PPU buckets are less dominant.
7. Priority 5: widen cross-machine step windows after machine-local boundary facts are strong enough to make it safe.

Reprofile after each structural batch, not after every helper tweak. Stop and document before landing any optimization that changes memory-visible device behavior, cross-machine timing, or deterministic TAS event semantics.
