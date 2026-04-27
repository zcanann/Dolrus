# GBA Performance Next Architecture Wins

Purpose: keep a living plan for the large GBA performance wins that remain after the recent four-linked-GBA desktop and audio profiles. This document intentionally lists remaining work only; completed slices belong in session logs.

The goal is structural speed without weakening the product model from the README: independent devices, deterministic TAS and lab events, machine-accurate memory and hardware behavior, and host presentation as an output of emulation rather than a shortcut around it.

Detailed working notes live in:

- `gba-runtime-chunk-scheduler-plan.md`
- `gba-ppu-renderer-plan.md`
- `gba-ppu-scaleout-plan.md`
- `arm7tdmi-execution-model-plan.md`
- `arm7tdmi-block-prefix-metadata-plan.md`

## Current Profile Read

The latest four-GBA desktop profile says the next useful work is still architecture-scale:

- ARM7TDMI instruction execution dominates, with repeated active-block, decode-cache, timing, and Thumb block-transfer work showing up underneath it.
- Runtime stepping still spends a large share in chunk recording, timer/audio/PPU boundary servicing, and scheduler deadline queries.
- PPU live capture remains material, especially bitmap scanline output, object-row work, and per-pixel segment lookup.
- Linked-session coordination is expensive enough that the step window needs deterministic boundary facts, not a fixed constant.
- Load-time ROM signature and save-type scans are visible, but they are secondary until runtime execution and capture stop dominating.

## Rejected: Shared Execution For Identical Machines

Do not optimize four repeated ROM launches by running one GBA and mirroring its state or outputs into the other GBAs.

That conflicts with the product model:

- the four GBAs represent four independent physical devices;
- they must be able to diverge through input, serial, save state, cartridge behavior, or faults;
- one console crashing, stalling, or running corrupted code must not imply the others did the same thing;
- eventual four-player sessions need machine-accurate independence, not a presentation shortcut.

Acceptable sharing is limited to immutable or host-owned facts that do not collapse machine identity, such as shared ROM bytes, ROM metadata, or read-only decoded facts consumed under each machine's own execution contract.

## Deterministic Event Boundary Model

Adaptive stepping is allowed only between deterministic emulated boundaries. It must never depend on wall-clock jitter, OS scheduling, paint timing, audio queue fullness, worker runtime duration, or any other host artifact.

The session scheduler may choose a larger step window when no deterministic boundary is pending. It must stop exactly at the earliest pending boundary from this set:

- hardware boundaries from each machine, such as PPU phase edges, timer overflow edges, audio sample edges, DMA-visible follow-up timing, IRQ entry deadlines, low-power wake edges, and serial transfer edges;
- cross-machine boundaries, such as link cable transfer rendezvous, JoyBus host work, topology changes, and cable attach or detach events;
- TAS/device-event boundaries, such as key state changes, cartridge or save-media changes, power/reset events, controller swaps, and other physical session events;
- observation boundaries requested by deterministic tooling, such as TAS rule checks, breakpoints, trace sampling, or reference-diff snapshots;
- host publication boundaries only when the publication contract is part of the deterministic run mode.

Frame-oriented TAS should compile into this lower-level event model. A normal per-frame input file can still mean "set these keys at visual frame N" or "set these keys at VBlank N," but the stored event becomes an exact emulated timestamp. Sub-frame TAS inputs are therefore available when real hardware behavior needs them.

Playback should not need to record incidental chunk sizes. A replay is correct if it replays the same deterministic event timeline and reaches the same hardware-visible states at the same required observation points. A debug or repro mode may record scheduler decisions, but those decisions are diagnostic evidence, not the source of truth.

## Track 1. ARM7TDMI Execution Architecture

The CPU win should come from removing repeated structural work in the interpreter, not from skipping instruction retirement or speculating through hardware fences.

Constraints:

- no JIT yet;
- no runahead through unknown hardware boundaries;
- no fused semantics that skip visible instruction retirement;
- no stale decoded facts after writable executable memory changes.

### Phase 1. Decoded block fence facts

Action items:

- Add conservative block metadata for the next PC write, mode change, slow-path operation, memory-touching operation, and runtime fence.
- Tie metadata to the existing decode and executable-memory invalidation generations.
- Keep metadata as facts about code shape, not cached execution results.
- Add an audit path that can compare metadata-reported fences against the current per-instruction classifier.

Exit criteria:

- The hot loop can ask an active decoded block where the next known fence is.
- Unknown or invalidated code falls back to the current safe path.

### Phase 2. Active block-tail runner

Action items:

- Teach active block-tail execution to run until the next known fence without re-peeking and re-classifying the same facts every instruction.
- Retire instructions in order through the current interpreter contract.
- Reconcile runtime timing and device boundaries at the fence, before any next batch begins.
- Keep the audit path enabled for targeted correctness runs.

Exit criteria:

- Profiles move time out of repeated peek, classify, and deadline helpers.
- The same deterministic event timeline reaches the same hardware-visible states with and without metadata-guided stopping.

### Phase 3. Thumb block-transfer specialization

Action items:

- [x] Precompute common LDM/STM and PUSH/POP transfer shape in the decode cache.
- [x] Precompute transferred byte count, PC-load, and load-writeback eligibility from stable Thumb transfer shape.
- Precompute register mask walk and region timing where the decoded form is stable.
- Preserve PC load, CPSR/SPSR, writeback, alignment, and memory exception behavior exactly.
- Keep MMIO, BIOS-sensitive, and executable-memory-writing cases on explicit slow paths until audited.

Exit criteria:

- The current loud Thumb block-transfer family stops paying repeated shape and timing setup on every executed transfer.
- Store-heavy widening has an invalidation test story before it becomes the default.

## Track 2. Runtime Chunk Scheduler And Outcome Collection

Runtime collection should not make the machine do extra public bookkeeping unless a live consumer asked for it. Hardware stepping must stay exact; diagnostic spans and client-facing summaries are optional output.

### Phase 1. Split required hardware work from public collection

Action items:

- Define a minimal live-desktop collection mode for required outputs: frame handoff, audio samples, stop/error state, and hardware-visible timing effects.
- Define separate diagnostic collection modes for step chunks, trace spans, reference diffs, and bug-hunt instrumentation.
- Make the machine step API name the requested collection mode rather than implying full collection by default.
- Add state-equivalence tests comparing minimal collection with full collection after the same deterministic run.

Exit criteria:

- `record_runtime_step_chunk` is not part of normal desktop execution unless a diagnostic consumer asks for it.
- Audio remains hooked up end to end while optional timing summaries can be disabled.

### Phase 2. Boundary-query reduction

Action items:

- Continue moving scheduler deadline queries behind proven batchable decoded-instruction facts.
- Cache PPU, audio, timer, serial, DMA, and IRQ deadlines with explicit invalidation on relevant register or state changes.
- Consume eventless cycles in larger chunks when no exact boundary is armed.
- Add tests that randomize allowed max windows while preserving the deterministic event timeline.

Exit criteria:

- The runtime loop stops asking every subsystem for the same boundary facts after instructions that cannot use them.
- Window-size changes do not alter hardware-visible state at required observation points.

### Phase 3. Audio, timer, and PPU aggregation

Action items:

- Aggregate audio/timer/PPU chunk summaries without per-event public span work in live desktop mode.
- Keep exact sample generation, timer overflow, DMA trigger, IRQ, HBlank, and VBlank behavior.
- Make publication loss a host-output concern only; never skip emulated PPU state evolution.

Exit criteria:

- Live desktop can produce audio and frames without also producing full diagnostic chunk history.
- Dropped host frames are distinguishable from skipped emulation in tests or diagnostics.

## Track 3. PPU Render And Publication Scale-Out

The PPU target is not just "make the current pixel resolver faster." The target is to make visible-frame capture cheap enough that several GBAs can run next to GC/Wii work.

### Phase 1. Live mode counters and miss reasons

Action items:

- Add lightweight counters for display mode, object enablement, windows, blending, object-window, and direct-path hit or miss reason.
- Record enough profile context to choose between bitmap, text, affine, and object-row work from actual frequency.
- Keep counters low-overhead and gated so they do not become the new runtime cost.

Exit criteria:

- The next PPU slice is chosen from measured scanline frequency, not from guessing which mode matters.

### Phase 2. Object-row and segment lookup scale-out

Action items:

- [x] Stage frontmost object rows once per scanline for live bitmap output where windows and blending are inactive.
- [x] Replace per-pixel segment searches with cursor-style scans or pre-expanded row spans in the hot live-output cases.
- Keep alpha, windows, object-window, mosaic, and richer debug query paths on the existing resolver until each has a measured target.

Exit criteria:

- Bitmap games with normal object rendering pay for object visibility once per row, not through repeated per-pixel planner queries.
- Generic resolver cost shrinks to the cases that actually need generic behavior.

### Phase 3. Publication decoupling

Action items:

- Measure lock, copy, and frame-slot pressure in desktop publication.
- Allow host publication to drop stale frames without blocking machine stepping.
- Keep every hardware-visible PPU edge serviced even when the host does not consume a frame.

Exit criteria:

- Desktop presentation pressure cannot accidentally become a hardware timing optimization.

## Track 4. Session Step Windows And Deterministic Boundaries

The fixed linked-session step cap should become a deterministic synchronization-window scheduler. The window can widen only when every machine and session device proves no exact boundary is due before the proposed stop cycle.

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

### Phase 3. TAS playback integration

Action items:

- Compile frame-oriented input into exact emulated timestamps, usually VBlank or visual-frame boundaries.
- Support sub-frame input events where hardware behavior requires them.
- Store deterministic event timelines as replay truth; scheduler chunk choices remain diagnostic only.

Exit criteria:

- Coordinated TAS playback is deterministic across different scheduler window policies.

## Track 5. Load-Time And Immutable Metadata Cleanup

Load-time work is not the main runtime bottleneck, but repeated four-GBA launch makes waste visible.

### Phase 1. ROM detection pass cleanup

Action items:

- [x] Replace repeated `windows(...).any(...)` save/RTC signature scans with one structured pass over ROM bytes.
- [x] Emit save type, RTC detection, header facts, and normalization facts together as a reusable launch input.
- Keep behavior identical for ambiguous or malformed ROMs.

Exit criteria:

- Repeated load no longer scans the same ROM bytes separately for each detection question.

### Phase 2. Shared immutable launch inputs

Action items:

- [x] Share immutable ROM load metadata across repeated desktop launches.
- [x] Share immutable ROM byte storage across repeated launches.
- Keep cartridge save state, memory map state, decode caches that depend on mutable execution, and faults per-machine.
- Audit ownership so shared facts cannot become shared device state.

Exit criteria:

- Loading four copies avoids redundant immutable work without weakening independent machine behavior.

## Suggested Execution Order

1. Track 1 Phase 1 and Phase 2: block fence facts and active block-tail runner.
2. Track 2 Phase 1 and Phase 2: split live collection from diagnostics, then reduce repeated boundary queries.
3. Track 1 Phase 3: specialize loud Thumb block-transfer execution.
4. Track 3 Phase 1 and Phase 2: add counters, then target object-row and segment lookup work from measured misses.
5. Track 4 Phase 1 and Phase 2: add serial-start fence facts, then widen quiet linked-session windows.
6. Track 3 Phase 3 and Track 5: publication decoupling and load-time cleanup once runtime buckets are less dominant.

Reprofile after each structural batch, not after every helper tweak. Stop and document before landing any optimization that changes memory-visible device behavior, cross-machine timing, or deterministic TAS event semantics.
