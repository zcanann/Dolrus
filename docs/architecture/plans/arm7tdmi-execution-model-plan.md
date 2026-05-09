# ARM7TDMI Execution Model Plan

Status: supporting execution model plan.

Purpose: turn the current ARM7TDMI interpreter path into a decode-first, allocation-stable execution model that can scale toward many concurrent GBAs without giving up hardware-visible correctness.

This document is intentionally short and phase-driven. It is meant to be the checklist we update as the architecture changes, not a generic manifesto.

Current companion note: `docs/architecture/plans/gba-performance-next-architecture-wins.md` records the latest four-GBA desktop profile read. The active CPU direction is now prepared effect-block execution built through the parallel range pipeline in `docs/architecture/plans/gba-effect-block-parallel-build-plan.md`. This document remains useful where decoded/block storage supports that pipeline or exact fallback execution.

## Outcome We Want

- [ ] Common ARM7TDMI execution is decode-first instead of classification-first.
- [ ] Straight-line code runs from machine-owned decoded storage until a real architectural boundary is reached.
- [ ] Common execution in ROM, IWRAM, and EWRAM performs no heap allocation in steady state.
- [ ] Similar decoded data lives together in flat storage.
- [ ] Rare correctness-sensitive behavior stays on explicit slow paths instead of shaping the common path.

## Non-Negotiable Rules

- [ ] Keep the exact interpreter fallback correct. This is not a JIT plan.
- [ ] Preserve visible timing, prefetch, BIOS-visible fetch behavior, open-bus behavior, IRQ timing, and DMA-visible invalidation.
- [ ] Keep IO-sensitive and odd-region behavior on slow paths until explicitly proven safe.
- [ ] Do not add per-block owned `Vec`s, hash maps, trait-object dispatch, or small heap objects to the hot path.

## Audited Current State

These are real properties of the current codebase, not aspirations.

### Already in place

- [x] Flat decode lanes exist for:
  - [x] THUMB ROM.
  - [x] THUMB IWRAM.
  - [x] THUMB EWRAM.
  - [x] ARM ROM.
  - [x] ARM IWRAM.
  - [x] ARM EWRAM.
- [x] Decode lanes already use mostly-SoA storage:
  - [x] `raw_opcode_bits`.
  - [x] `handler_kinds`.
  - [x] `flags`.
  - [x] compact Thumb block-transfer decoded payloads.
  - [x] page generation metadata.
- [x] Decode invalidation is already page-local for writable executable RAM.
- [x] ROM decode lanes already reset when cartridge contents change.
- [x] A conservative block store already exists.
- [x] Block lookup lanes are already flat and generation-based per region and execution mode.
- [x] Active block cursor reuse already exists for sequential execution through a cached block.
- [x] Invalidations already clear active block state on work RAM writes and ROM resets.
- [x] Deep execution diagnostics are already gated behind `execution_diagnostics_enabled()`.

### Current limitations from the audit

- [x] Decode lanes now cache richer metadata in parallel arrays:
  - [x] raw opcode bits.
  - [x] handler kind.
  - [x] flags.
  - [x] coarse timing kind.
  - [x] coarse memory kind.
- [ ] Decode-lane slot storage is still lazily allocated on first page touch.
- [ ] Block lookup slot storage is still lazily allocated on first block-slot touch.
- [ ] Block headers can still grow dynamically through `Arena::insert(...)`.
- [ ] Block op slab backing storage can still grow dynamically if reservation undershoots new coverage.
- [ ] Conservative block compilation is intentionally narrow today:
  - [x] ARM data-processing immediate/register with decode-time non-PC / non-control-transfer gating.
  - [x] ARM multiply.
  - [x] ARM program status transfer.
  - [x] ARM single-data-transfer loads.
  - [x] ARM halfword and signed loads.
  - [x] THUMB data-processing.
  - [x] THUMB address operations.
  - [x] THUMB register operations that do not write the program counter.
  - [x] THUMB load-store load variants.
- [ ] Conservative blocks stop at:
  - [ ] first non-conservative decoded op.
  - [ ] page boundary.
  - [ ] decode miss.
  - [ ] max op count of 16.
- [ ] The current block path reuses decoded metadata instruction-by-instruction, but execution still retires through the existing per-instruction contract.

## Architecture Thesis

The next win is not another tiny cache. The next win is to make build time do more of the work so prepared effect blocks can skip whole ranges of foreground instruction handling. Decode/block storage is the substrate for that, not the end state.

The supporting execution stack is:

- [x] decoded instruction lanes for cheap per-address lookup.
- [ ] execution-grade decoded block storage for straight-line runs and prepared-block lowering.
- [ ] explicit slow paths for correctness fences.

## Hot-Path Design Rules

### Storage rules

- [ ] Keep high-cardinality decoded data in struct-of-arrays form.
- [ ] Keep region-homogeneous data together.
- [ ] Prefer direct index math over pointer chasing.
- [ ] Keep temporary builders in reusable scratch, not in persistent per-block containers.

### Allocation rules

- [ ] No heap allocation while retiring a normal decoded instruction.
- [ ] No heap allocation while running a cached decoded block.
- [ ] No `String` formatting on the normal execution path.
- [ ] No diagnostics allocations when diagnostics are disabled.
- [ ] Reserve persistent decode and block storage before steady-state execution where practical.

### Boundary rules

- [ ] Exit fast execution at:
  - [ ] program counter writes.
  - [ ] execution mode changes.
  - [ ] HLE software interrupts.
  - [ ] IRQ-sensitive timing boundaries.
  - [ ] MMIO-sensitive or slow-path-required instructions.
  - [ ] executable-memory invalidation points.

## Phased Checklist

### Phase 1. Finish the current decode-first foundation

Goal: make the existing decoded-instruction path cheaper and more complete before widening block execution.

- [x] Expand decode-lane metadata beyond handler kind and block-transfer flag.
- [x] Add cached flags for:
  - [x] writes-program-counter.
  - [x] branch or control-transfer.
  - [x] HLE software interrupt candidate.
  - [x] slow-path-required.
  - [x] coarse timing kind.
  - [x] coarse memory behavior kind.
- [x] Keep that metadata in parallel arrays, not in per-entry objects.
- [x] Make decoded lookup the default common path for ROM, IWRAM, and EWRAM.
- [x] Reuse decoded facts so the common path no longer rediscovers opcode family after cache hit.
- [x] Reuse cached Thumb block-transfer payloads so the common path no longer re-decodes LDM/STM and PUSH/POP transfer shape after cache hit.
- [x] Keep BIOS and odd-region fallbacks explicit.

Phase 1 done means:

- [x] the normal path is "lookup decoded facts, then execute" for common executable regions.
- [x] decode metadata is rich enough to drive more than handler-family selection.

### Phase 2. Remove remaining hot-path allocation risk

Goal: stop first-touch growth and block commits from surprising the allocator during normal runs.

- [x] Reserve decode-lane slot capacity for IWRAM and EWRAM up front.
- [x] Reserve bounded ROM decode-lane startup slot capacity on cartridge load.
- [x] Reserve block lookup slot capacity up front for IWRAM and EWRAM.
- [x] Reserve bounded ROM block-lookup startup capacity on cartridge load.
- [x] Add minimum-capacity reset or reserve paths for:
  - [x] block header arena.
  - [x] block op slab.
  - [x] block builder scratch.
- [x] Audit all `Vec` growth reachable from:
  - [x] page rebuild.
  - [x] block compile.
  - [x] block commit.
  - [x] active block reuse.

Phase 2 done means:

- [ ] steady-state execution no longer causes allocator-visible growth in common workloads.
- [ ] first-touch decode and block compilation are reservation-backed rather than open-ended.

### Phase 3. Rebuild block storage for execution, not just metadata reuse

Goal: upgrade the current conservative block store from "AoS metadata cache" to "execution-grade flat storage."

- [x] Replace `Vec<DecodedBlockOp>` AoS storage with SoA-style op slabs.
- [x] Keep block headers in dense machine-owned storage.
- [x] Keep op metadata in parallel arrays such as:
  - [x] handler kinds.
  - [x] flags.
  - [x] instruction addresses or deltas.
  - [x] raw opcode bits or compact immediates.
  - [x] coarse timing kinds.
  - [x] coarse memory kinds.
- [x] Keep conservative exit metadata in the block header until Phase 4 introduces true in-block exit handling.
- [x] Keep builder scratch reusable and temporary.
- [x] Keep lookup lanes flat and generation-based as they are now.
- [x] Tie block validity to page generations instead of ad-hoc invalidation rules.

Phase 3 done means:

- [x] block storage matches the same flat-memory goals as decode lanes.
- [x] the block store is ready for true multi-op execution without persistent per-op structural overhead.

### Phase 4. Turn conservative block reuse into true block execution

Goal: stop merely feeding one decoded instruction at a time from block storage and start executing block bodies as block bodies.

- [x] Add a real decoded-block execution loop.
- [x] Retire multiple decoded ops from one block until a true exit boundary.
- [x] Keep the existing interpreter as the fallback path.
- [x] Preserve current timing and retirement semantics at block exits.
- [x] Keep block exits explicit:
  - [x] control transfer.
  - [x] mode change.
  - [x] HLE software interrupt.
  - [x] slow-path op.
  - [x] IRQ-sensitive boundary.
  - [x] invalidation boundary.

Phase 4 done means:

- [x] straight-line code runs as a block instead of a sequence of isolated interpreter rediscoveries.
- [x] active block cursor reuse is no longer just a metadata trick.

### Phase 5. Widen block coverage carefully

Goal: grow useful coverage without letting rare correctness cases poison the fast path.

- [x] Expand beyond the current conservative families.
- [ ] Prioritize families that are:
  - [ ] common in owner-relevant games.
  - [x] timing-safe to model with cached metadata.
  - [x] non-MMIO-heavy.
- [x] Start Thumb block-transfer specialization by caching transfer shape and dispatching directly to decoded execution.
- [x] Carry cached Thumb block-transfer byte count, PC-load, and load-writeback facts into decoded execution.
- [x] Start memory-visible widening with load-side families that preserve active block reuse across the common case.
- [ ] Defer store-family widening until executable RAM write invalidation and active-cursor teardown policy are deliberately revisited.
- [ ] Keep page-local invalidation for writable executable RAM.
- [ ] Keep odd Game Pak, BIOS, and MMIO-sensitive cases on the slow path until explicitly validated.
- [ ] Reprofile after each meaningful coverage expansion.

Phase 5 done means:

- [ ] the block path covers a materially larger share of common instruction streams.
- [ ] widening coverage remains evidence-driven instead of speculative.

### Phase 6. Collapse duplicate interpreter work after the fast path is proven

Goal: remove old layers only after decoded execution genuinely owns the common path.

- [ ] Remove redundant decode or dispatch work that remains only for the old path.
- [ ] Collapse any duplicate metadata structures that now say the same thing.
- [ ] Keep only one authoritative source for:
  - [ ] decoded instruction facts.
  - [ ] block validity.
  - [ ] execution exit reasons.
- [ ] Keep the fallback interpreter minimal and correct, not structurally dominant.

Phase 6 done means:

- [ ] the hot path is simpler because the architecture changed, not because helper functions were shuffled around.

## Verification Checklist

- [ ] Reprofile after Phase 1.
- [ ] Reprofile after Phase 2.
- [ ] Reprofile after first true block execution in Phase 4.
- [ ] Confirm profiles shift time out of:
  - [ ] repeated opcode-family classification.
  - [ ] repeated decoded lookup rebuilds for stable code.
  - [ ] dynamic allocation in decode or block storage.
  - [ ] per-instruction rediscovery inside straight-line runs.
- [ ] Keep compatibility tests for:
  - [ ] Game Pak prefetch behavior.
  - [ ] control-transfer timing.
  - [ ] IRQ-entry timing.
  - [ ] writable executable RAM invalidation.
  - [ ] HLE software interrupt boundaries.

## Anti-Patterns To Reject

- [ ] Do not add nested `Vec<Vec<_>>` decode or block storage.
- [ ] Do not add per-block owned buffers.
- [ ] Do not add hash-based lookup for common decode or block fetch.
- [ ] Do not let MMIO-heavy rare cases determine the common-path memory layout.
- [ ] Do not keep both AoS and SoA versions of the same decoded data long-term.
- [ ] Do not call a path "allocation-free" if decode, block compile, or block commit can still grow backing storage during steady-state use.

## Done Definition

- [ ] Common ARM7TDMI execution in ROM, IWRAM, and EWRAM is decode-first.
- [ ] Straight-line code executes from flat machine-owned block storage.
- [ ] Steady-state execution is allocation-stable.
- [ ] Writable executable memory invalidates locally by generation.
- [ ] Slow paths still preserve correctness-sensitive behavior.
- [ ] Profiles show the ARM execution model has moved materially away from repeated decode, dispatch, and bookkeeping work.
