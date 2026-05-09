# ARM7TDMI Block Prefix Metadata Plan

Status: paused supporting plan.

Purpose: preserve the old block-prefix metadata idea as a possible supporting detail for prepared effect-block construction, not as the current performance direction.

This plan is no longer a primary next step. The active CPU plan is `gba-effect-block-parallel-build-plan.md`: partition immutable ROM into independent ranges, build worker-local prepared imports, merge deterministically, and let foreground execution consume PC-keyed executable effect blocks.

Only resume this document when the metadata is needed by one of those build workers to produce an executable prepared entry or a rejected/non-preparable range summary. Do not use it to add another foreground active-tail probe.

## Outcome We Want

- [ ] Common straight-line ARM7TDMI execution stops re-peeking and re-classifying the next instruction on every tail step.
- [ ] The hot loop can ask "how far is the next known fence inside this block?" instead of rediscovering that answer instruction-by-instruction.
- [ ] Cached metadata stays a fact about the current code bytes, not a forever-truth about an address.
- [ ] Executable writes still invalidate cached decode and block metadata correctly.

## Why This Plan

Historical note: this plan was written when the practical target was still making the old block-tail interpreter-shaped path less expensive. That was useful scaffolding, but it is not enough for the current goal. Runtime wins now need larger prepared-owned blocks that reduce old-path instructions and runtime-window queries, not better bookkeeping around instruction-by-instruction fallback.

Recent profiling says the remaining CPU tax is still dominated by control overhead around ordinary execution:

- `record_runtime_step_chunk(...)`
- `record_instruction_timer_audio_step_chunks(...)`
- `try_execute_next_active_block_tail_instruction(...)`
- `execute_next_arm7tdmi_instruction_from_active_block_tail(...)`
- repeated peek / classify / deadline-check helpers

The next safe win is not "batch more aggressively and hope." The next safe win is to let decode/build time answer more of the questions that the runtime loop is still asking every instruction.

This is the CPU-side equivalent of a coarse representation:

- not per-instruction rediscovery
- not fused execution semantics
- just better precomputed structure

## Current Cache Shape

The codebase already has the right base pieces:

- `arm7tdmi_decode_cache.rs`:
  - page-indexed decode lanes
  - cached facts like handler kind, flags, timing kind, and memory kind
  - generation-based invalidation for writable executable memory
- `arm7tdmi_block_store.rs`:
  - block lookup lanes
  - arena-backed block headers
  - struct-of-arrays block op slab
  - active block cursor reuse

So this plan does not require inventing a new top-level cache type. It extends the current block-store model.

## The Metadata To Add

For each decoded block, precompute small prefix facts such as:

- [ ] first op index that definitely requires a runtime fence
- [ ] first op index that definitely writes the program counter
- [ ] first op index that definitely changes execution mode
- [ ] first op index that definitely touches memory
- [ ] cumulative instruction-cycle totals through each safe prefix boundary

For each op, reuse or derive facts we already mostly know:

- [ ] register-only vs memory-touching
- [ ] control-transfer vs non-control-transfer
- [ ] slow-path-required vs ordinary fast-path
- [ ] runtime-visible fence required vs locally safe to continue

These are cached facts about decoded code shape, not cached execution outcomes.

## Non-Negotiable Safety Rules

- [ ] Keep exact interpreter fallback semantics.
- [ ] Still retire instructions in program order.
- [ ] Do not fuse multiple instructions into one semantic handler.
- [ ] Do not assume code is immutable.
- [ ] Invalidate prefix metadata whenever decode/block invalidation would already fire.
- [ ] Treat metadata as a hint that can stop work early, not as permission to skip correctness fences.

## What The Hot Loop Should Become

Today the hot block-tail loop often behaves like:

1. Peek next decoded op.
2. Re-ask whether it is safe.
3. Re-ask where the next deadline might be.
4. Execute one instruction.
5. Repeat.

Target shape:

1. Enter an already-decoded block.
2. Read the next known fence index from block metadata.
3. Run the plain per-instruction interpreter until that fence.
4. Reconcile runtime once at the fence.
5. Continue or exit.

Important: this still executes instruction-by-instruction. The win is removing repeated control bookkeeping around those instructions.

## Why This Is High Safety

This plan caches facts, not outcomes:

- "this op writes PC"
- "this prefix contains only register-local ops"
- "the first must-stop point is op 5"

It does not cache:

- resulting register values
- resulting memory values
- dynamic device state
- assumptions that survive code mutation

If a game corrupts code with a write, the current generation-based invalidation model already makes the old decoded facts stale. This plan should plug into that same invalidation contract.

## First Implementation Slice

- [ ] Add compact per-block prefix metadata to `arm7tdmi_block_store.rs`.
- [ ] Populate only conservative facts already derivable from `DecodedInstructionFlags`, `DecodedHandlerKind`, `DecodedTimingKind`, and `DecodedMemoryKind`.
- [ ] Teach active block-tail execution to consume the next known fence from that metadata before falling back to per-instruction questioning.
- [ ] Keep a debug fallback path that can compare metadata-guided stopping against the old behavior while the feature is being audited.

## Explicitly Out Of Scope

- [ ] JIT compilation
- [ ] speculative runahead across unknown fences
- [ ] cross-block trace stitching
- [ ] relaxed invalidation rules
- [ ] any optimization that makes currently-booting games less trustworthy in exchange for benchmark-only gains

## Success Criteria

- [ ] Fewer hot samples in repeated block-tail peek/classify helpers.
- [ ] Lower CPU-side scheduler overhead without new boot regressions.
- [ ] No new crash reports caused by stale decoded/block metadata.
- [ ] The block cache remains understandable enough to debug when a game writes over code.
