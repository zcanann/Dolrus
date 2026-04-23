# GBA Runtime Chunk Scheduler Plan

Purpose: turn the current GBA runtime chunk path into a deadline-driven scheduler that scales toward many simultaneous GBAs without repeatedly polling every subsystem on every chunk candidate.

This document is intentionally short and phase-driven. It is meant to be the checklist we update as the scheduler architecture changes, not a generic manifesto.

## Outcome We Want

- [ ] Common GBA runtime stepping is deadline-driven instead of repeated boundary polling.
- [ ] A machine-owned next-boundary cache decides how far we can advance before any real event must be serviced.
- [ ] Eventless spans advance once per real quiet interval instead of rechecking timer/audio/serial/PPU separately for the same interval.
- [ ] Common runtime stepping in steady state performs no heap allocation.
- [ ] Rare timing-sensitive cases stay explicit instead of shaping the common runtime path.
- [ ] The per-GBA scheduler cost stays low enough to scale toward 4-6 simultaneous GBAs.

## Non-Negotiable Rules

- [ ] Preserve current visible timing, IRQ delay behavior, DMA trigger timing, audio MMIO replay timing, and PPU-visible frame publication behavior.
- [ ] Keep interpreter-first execution. This is a scheduler plan, not a threaded subsystem plan.
- [ ] Keep the machine step deterministic and single-owner.
- [ ] Do not add per-chunk owned `Vec`s, boxed callbacks, trait-object schedulers, or small heap objects to the hot path.
- [ ] Keep exact-boundary behavior explicit. "Almost the same boundary" is not good enough for emulation timing.

## TAS And Introspection Guardrails

- [ ] Runtime boundary state must stay machine-owned and deterministic.
- [ ] The scheduler must be able to explain why runtime stepping stopped or advanced.
- [ ] Boundary reasons should stay explicit enough to surface later in TAS, tracing, and debugging tools.
- [ ] Do not hide hardware-visible scheduler edges behind opaque host-driven batching.

## Audited Current State

These are real properties of the current codebase, not aspirations.

### Already in place

- [x] The machine already has a reusable runtime chunk recorder backed by scratch storage.
- [x] Trailing eventless runtime cycles are already coalesced instead of always being materialized as separate chunks.
- [x] The machine already exposes explicit runtime boundary helpers for:
  - [x] PPU phase edges through `cycles_until_next_phase_edge()`.
  - [x] Audio sample boundaries through `cycles_until_next_eventless_boundary()`.
  - [x] Timer overflow boundaries through `cycles_until_next_eventless_boundary()`.
  - [x] Serial transfer completion readiness through `cycles_until_next_eventless_boundary()`.
  - [x] IRQ entry delay handling through explicit delay bookkeeping.
- [x] There is already an eventless fast path in `try_step_runtime_chunk_eventlessly(...)`.
- [x] There is already an eventful runtime chunk path in `step_runtime_chunk(...)`.
- [x] Audio MMIO replay already slices instruction runtime into subranges when intra-instruction writes must be replayed at exact offsets.
- [x] PPU stepping already records first post-edge cycle counts needed for DMA and IRQ follow-up work.
- [x] Final step outcome accumulation already understands trailing cycle offsets instead of assuming all subsystem events happened at chunk start.

### Current limitations from the audit

- [ ] The machine still asks multiple subsystems the same "can you stay eventless for N cycles?" question for many candidate chunks.
- [ ] There is no machine-owned cached "next runtime boundary" summary.
- [ ] The eventless fast path and the eventful chunk path rediscover the same boundary information separately.
- [ ] Timer eventless boundary checks still rescan all direct timers to find the minimum overflow distance.
- [ ] Timer eventless stepping still rescans all timers even when only a subset is enabled.
- [ ] Serial eventless checks still consult register-bank-backed transfer state even when serial is usually idle.
- [ ] PPU runtime stepping still loops phase-by-phase inside `step_ppu_and_capture_visible_frame(...)` for every eventful chunk.
- [ ] Audio MMIO replay still re-enters runtime chunk recording recursively, which fragments otherwise simple runtime spans.
- [ ] Runtime chunk accumulation still materializes chunk records and replays them during finalization instead of using a lighter-weight edge summary model.
- [ ] The machine does not yet have one explicit list of scheduler boundary reasons such as:
  - [ ] PPU phase edge.
  - [ ] Timer overflow.
  - [ ] Audio sample boundary.
  - [ ] Serial transfer completion edge.
  - [ ] Audio MMIO replay write.
  - [ ] IRQ entry deadline.
  - [ ] Low-power wake boundary.

## Architecture Thesis

The next win is not another tiny predicate or one more eventless helper. The next win is to make runtime stepping operate from one machine-owned boundary model so we stop re-asking every subsystem about the same quiet interval.

The target runtime stack is:

- [ ] compact per-machine runtime deadline cache.
- [ ] one "next boundary" resolution step per quiet interval.
- [ ] one eventless bulk-advance operation for that interval.
- [ ] explicit boundary handlers only for the subsystems whose edge actually fired.

## Hot-Path Design Rules

### Storage rules

- [ ] Keep scheduler state in compact machine-owned structs, not heap graphs.
- [ ] Keep per-subsystem boundary state in flat fields or small fixed arrays.
- [ ] Prefer bitmasks or small enums for boundary reasons over dynamic collections.
- [ ] Reuse scratch storage for any boundary or replay staging that still needs temporary records.

### Allocation rules

- [ ] No heap allocation while advancing an eventless runtime span.
- [ ] No heap allocation while servicing a normal runtime boundary.
- [ ] No per-boundary owned vectors for timer/audio/serial/PPU bookkeeping.
- [ ] Reserve any remaining runtime scratch before steady-state execution where practical.

### Boundary rules

- [ ] Runtime stepping must stop exactly at:
  - [ ] PPU phase edges.
  - [ ] Timer overflow edges.
  - [ ] Audio output sample edges.
  - [ ] Serial transfer-ready edges.
  - [ ] Audio MMIO replay write offsets.
  - [ ] IRQ entry deadlines.
  - [ ] low-power wake edges.
  - [ ] any other newly-audited hardware-visible boundary.

## Phased Checklist

### Phase 1. Make runtime boundaries explicit

Goal: stop treating each subsystem check as an isolated predicate and define one shared runtime boundary vocabulary.

- [ ] Introduce a compact runtime boundary reason model for the GBA machine.
- [ ] Standardize subsystem-facing "cycles until next runtime boundary" queries where they do not already exist.
- [ ] Distinguish "no boundary armed" from "boundary is exactly now" without extra ad-hoc conditionals.
- [ ] Make IRQ entry delay and low-power wake boundaries first-class scheduler concepts.
- [ ] Keep the current step path intact while the new boundary model is audited in parallel.

Phase 1 done means:

- [ ] one place in the machine can describe the next possible runtime boundary and why it exists.

### Phase 2. Add a machine-owned deadline cache

Goal: avoid recomputing boundary distances from scratch whenever nothing relevant changed.

- [ ] Add cached next-boundary fields for:
  - [ ] PPU.
  - [ ] timers.
  - [ ] audio.
  - [ ] serial.
  - [ ] IRQ delay.
  - [ ] audio MMIO replay when active.
- [ ] Track which instruction or hardware actions invalidate which cached deadlines.
- [ ] Refresh only the deadlines affected by:
  - [ ] instruction retirement.
  - [ ] DMA service.
  - [ ] MMIO writes.
  - [ ] mode transitions.
  - [ ] low-power transitions.
  - [ ] cartridge/PPU/audio/timer state changes.
- [ ] Keep the cache compact and machine-owned.

Phase 2 done means:

- [ ] the common scheduler path no longer rescans every subsystem boundary from first principles on every chunk candidate.

### Phase 3. Replace predicate polling with deadline-driven eventless advance

Goal: advance once to the earliest real boundary instead of asking multiple subsystems whether a guessed chunk size is safe.

- [ ] Compute the earliest armed runtime deadline from the machine cache.
- [ ] Derive one eventless advance span from that deadline and the caller budget.
- [ ] Advance eventlessly once for the whole safe span.
- [ ] Keep exact-boundary behavior explicit so we do not step past a hardware edge by one cycle.
- [ ] Preserve current behavior when no boundary is armed.

Phase 3 done means:

- [ ] eventless runtime stepping is "resolve earliest deadline, advance once" instead of "poll everyone about this chunk size."

### Phase 4. Separate bulk quiet advancement from edge servicing

Goal: stop treating eventless spans and eventful boundaries as the same kind of chunk.

- [ ] Split the current runtime path into:
  - [ ] bulk eventless advance.
  - [ ] boundary servicing.
- [ ] Service only the subsystems whose edge actually fired at the chosen boundary.
- [ ] Avoid stepping all runtime subsystems for a boundary that only belongs to one or two of them.
- [ ] Preserve first-post-edge cycle bookkeeping for DMA and IRQ follow-up work.
- [ ] Keep PPU scanline capture and completed-frame publication attached to the actual PPU boundary path.

Phase 4 done means:

- [ ] quiet spans are cheap and edges are explicit.

### Phase 5. Collapse chunk-recording overhead into lighter edge summaries

Goal: keep the timing information we need without paying for more chunk materialization than the final step outcome actually consumes.

- [ ] Audit which runtime chunk fields are only needed for final outcome accumulation.
- [ ] Replace full chunk materialization where possible with lighter machine-owned summary records.
- [ ] Keep trailing-cycle math exact.
- [ ] Keep timer overflow and audio sample scratch reusable and bounded.
- [ ] Make audio MMIO replay use the same boundary machinery instead of recursively re-entering generic runtime chunk recording where practical.

Phase 5 done means:

- [ ] the scheduler records only the edge data the caller truly needs.

### Phase 6. Reprofile, widen, and delete old duplicated paths

Goal: lock in the new scheduler shape with real profiling evidence and remove the old duplicated orchestration.

- [ ] Reprofile after each meaningful scheduler phase.
- [ ] Add targeted tests for:
  - [ ] exact boundary equality.
  - [ ] coincident timer/audio/PPU boundaries.
  - [ ] IRQ delay edges during runtime stepping.
  - [ ] low-power wake boundaries.
  - [ ] audio MMIO replay boundaries.
  - [ ] DMA-visible follow-up timing after runtime edges.
- [ ] Remove duplicated predicate-style orchestration once the deadline-driven path is proven.
- [ ] Re-audit the remaining hottest helpers after the scheduler owns the common path.

Phase 6 done means:

- [ ] the GBA runtime chunk path is structurally ready for many concurrent machines instead of only a single-machine profile.
