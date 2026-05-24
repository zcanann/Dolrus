# Prepared Execution Plan

Status: active CPU performance recovery and architecture correction plan.

This is the only active execution plan under `docs/architecture/plans/`. Keep it durable: architecture intent belongs here, session detail belongs in `session_logs/`, and raw profile snapshots belong outside the plan.

Durable prepared-execution architecture lives in `docs/architecture/gba-effect-execution-architecture.md`. Dependency and hot-path rules live in `docs/architecture/dependency-rules.md`.

## Reorientation

Prepared execution was intended to run analyzed guest code as larger prepared units, not to wrap instruction emulation in another dispatch layer. The refreshed profile shows that the current foreground path is spending too much time on prepared-source lookup, span-head recovery, candidate/member construction, member dispatch, runtime-boundary service, and scalar fallback. That is the failure mode this plan now targets.

The architecture bet remains valid only if an execution block is the final hot-path product:

```text
pc/mode/generation
  -> prepared execution-block handle
  -> one guard/lease check
  -> run one fused segment
  -> commit cycles/effects
  -> continue by cached successor handle or fall back
```

Anything shaped like the following is old architecture and should be removed from successful foreground execution:

```text
pc/mode
  -> lookup prepared source
  -> recover span head
  -> build/check candidate
  -> dispatch member
  -> dispatch backend/effect-block entry
  -> service rediscovered boundaries
  -> repeat
```

Prepared execution is not considered successful because a prepared member ran. It is successful when it retires materially more guest work per foreground decision than scalar execution, with less total host overhead.

## Non-Negotiable Hot Path

Successful prepared execution must:

- perform no analysis, import, lowering, sorting, deduplication, formatting, heap allocation, arena growth, or shared-image mutation.
- read immutable prepared data through ZII handles; zero/dummy handles return no-op defaults and are never counted as hits.
- execute a fused block or return a miss. It must not build span heads, candidates, contracts, payloads, or proof chains in the foreground.
- guard once for the block's proof domain, runtime lease, executable generation, and required memory/device facts.
- carry static successor handles when fallthrough/branch targets are known and valid, avoiding repeated PC/mode lookup after every short run.
- split at hardware-visible boundaries only when the boundary must be visible for correctness, TAS determinism, link synchronization, IRQ/DMA/timer service, self-modifying code, or MMIO/device behavior.
- leave direct-safe, active-tail, and scalar execution as fallbacks only. They are not peer fast paths.

Foreground code may read runtime feedback and decoded caches for fallback rescue, but it must not mutate or clone the installed static prepared image.

## Kill List

These are bad work products unless they are being deleted, converted into import-time data, or used only by fallback rescue:

- Foreground span-head recovery from execution-block handles.
- Foreground prepared-entry candidate construction.
- Foreground prepared span/member assembly.
- Per-member source/current-PC guard work inside a supposedly prepared run.
- Tiny prepared runs that retire one to three instructions and then re-enter lookup.
- Backend-specific foreground probe lanes that do not delete an older fallback lane.
- Active-tail/direct-safe metadata polish that merely makes fallback cheaper without handing ownership to fused blocks.
- Repeated runtime-boundary discovery inside a stable prepared segment.
- Direct-memory/register/block-memory one-off special cases that increase dispatch depth instead of becoming block backends.
- Publication work that prioritizes raw entry count over profitable fused block coverage.

Code in these categories should be removed when touched. If deletion exposes a missing prepared-block fact, add that fact to the import-time execution-block representation instead of rebuilding it in the foreground.

## Target Data Model

The prepared image should publish execution blocks, not isolated effect entries.

An execution block owns:

- entry PC, instruction set, executable generation, and proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease requirement.
- packed instruction/effect facts needed by the chosen backend.
- register read/write masks and condition-code facts.
- memory footprint summary, invalidation facts, and event/fence schedule.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor block handles when known.
- backend route and payload handle into packed arenas.
- fallback condition records for cases that invalidate the block.

Effect blocks, span members, contracts, and instruction facts may still exist as offline analysis or import-time intermediates. They are not the foreground execution artifact.

The ZII rule applies across the model: handle zero resolves to a default dummy block, dummy payload, dummy successor, or no-op backend. The hot path can operate on those defaults safely, but dummy reads are misses rather than useful prepared work.

## Pipeline Shape

Prepared analysis and publication should stay shard-shaped:

```text
source bytes / decoded facts
  -> analysis shards
  -> flow/control regions
  -> behavior/effect summaries
  -> fused execution-block candidates
  -> profitability and boundary filtering
  -> prepared block shards
  -> immutable prepared image + machine-local runtime feedback
```

Rules:

- Preserve natural shard boundaries: ROM/BIOS/EWRAM ranges, ARM versus Thumb streams, page ranges, basic-block groups, and contiguous prepared-handle spans.
- Prefer `Vec<Shard>` or `Vec<Vec<T>>` over repeated flattening into one global vector.
- Workers should produce local shard output, local stats, and local dedup/sort state.
- Flatten only at a real ABI/import edge.
- Carry compact shard metadata with data: address range, instruction set, generation, page range, proof-domain key, first/last execution address, and local counts.
- Pre-reserve per-shard and destination capacity from earlier counts.
- Publication/import may allocate; successful foreground prepared execution must not.

## Current Performance Diagnosis

The refreshed profile re-anchors the plan around foreground execution failure, not startup. The important signal is structural:

- prepared foreground execution is hot, but much of its cost is lookup, span/candidate/member machinery, and runtime service.
- scalar cached instruction execution remains large, proving prepared coverage is not displacing the interpreter enough.
- direct-safe and active-tail fallback remain too prominent, proving fallback lanes are still acting like peer engines.
- runtime-boundary service is still visible because prepared runs are too small or boundaries are being rediscovered too often.
- four-GBA machine-level threading exists; scheduler work is secondary until prepared execution stops wasting foreground CPU.

Do not respond to this profile by shaving another tiny helper unless that helper is being removed from the hot path. The next wins come from changing the unit of execution.

## Action Plan

1. Define execution blocks as the only prepared foreground artifact.

Acceptance:
- a foreground prepared hit receives an execution-block handle and either runs the block or misses.
- span-head recovery and prepared-entry candidate construction are absent from the successful prepared hot path.
- block metadata contains the facts currently recovered through member/candidate/source chains.

2. Move span/member/effect-block work behind import-time fusion.

Acceptance:
- effect summaries and span members are consumed while building blocks, not while executing successful prepared runs.
- block payload arenas are packed by backend/access pattern.
- dummy handles return dummy no-op payloads without null scaffolding.

3. Cache successor handles in block data.

Acceptance:
- static fallthrough and statically known branch exits can continue by successor handle when guards/generation still hold.
- prepared execution does not re-enter PC/mode lookup after every tiny member run.
- invalid or unknown successors degrade to normal lookup/fallback without unsafe assumptions.

4. Raise the profitability floor.

Acceptance:
- diagnostics report prepared instructions retired per prepared foreground decision.
- one-to-three-instruction prepared runs are fused, rejected, or routed to scalar fallback.
- a prepared shape that cannot beat scalar on the active smoke is disabled or deleted for that shape.

5. Convert runtime boundaries into block split points or schedules.

Acceptance:
- exact hardware-visible events are either explicit block exits or scheduled fences inside block data.
- stable memory/register-only regions do not repeatedly rediscover the same boundary in the foreground.
- quiet-window queries per retired guest instruction fall as block size rises.

6. Delete fallback lanes as coverage lands.

Acceptance:
- active-tail and direct-safe paths stop before known prepared block entries without adding duplicate probes.
- direct-safe proof/cursor functions disappear from covered hot sequences instead of only becoming cheaper.
- every new foreground probe documents which older probe it removes.

7. Keep linked-machine scheduling deterministic and secondary.

Acceptance:
- four-GBA workers continue to step machines under global clock/link/TAS synchronization.
- scheduler/window changes are justified only by diagnostics showing serial batches, dispatch/result-wait, or imbalance dominating after prepared-block waste falls.
- deterministic link-visible boundaries are preserved.

8. Keep startup/refinement work regression-only.

Acceptance:
- startup remains shard-shaped and shared-image publication stays immutable after install.
- no session starts with startup polish unless a fresh profile proves startup is the current blocker.
- refinement produces future execution-block candidates, not more foreground reconstruction.

## Priority Order

1. Kill foreground span/candidate/member execution machinery.

The highest priority is removing successful prepared execution's dependence on span-head recovery, entry-candidate construction, and per-member dispatch.

2. Publish fused execution blocks.

Execution blocks must own producers, effects, exits, fences, timing, guard facts, backend payloads, and successor handles as one prepared artifact.

3. Raise prepared run length and profitability.

Prepared execution should retire enough guest work per decision to amortize guard/lease and dispatch cost. Tiny prepared runs are failures unless they are unavoidable hardware boundaries.

4. Delete direct-safe and active-tail peer-engine behavior.

Fallback remains necessary, but covered hot code should not keep flowing through cursor/proof engines once a prepared block exists.

5. Amortize runtime service through leases and fences.

Boundary service should shrink because blocks are larger and boundaries are pre-modeled.

6. Use four-GBA threading diagnostics only after foreground waste falls.

Machine-level threading already exists. It becomes the next major lever only when prepared execution no longer dominates wasted CPU.

7. Keep storage and publication boring.

Use packed arenas, generational handles, ZII dummy defaults, immutable shared images, and machine-local runtime feedback. No hot-path allocation.

## Non-Goals

Do not spend standalone sessions on:

- more one-off prepared import variants.
- making active-tail/direct-safe prettier.
- another foreground probe lane.
- counter-only work without a deletion or fusion target.
- scheduler micro-polish while prepared execution is structurally losing.
- cosmetic Rayon conversions that flatten back into global vectors.
- tiny payload arenas without a locality/capacity reason.
- host-side JIT/codegen before fused interpreted blocks prove the model.

## Measurement Gate

Keep a CPU-performance change only when at least one durable metric moves:

- wall-clock speed improves.
- old-path/scalar instructions per frame fall.
- active-tail/direct-safe share falls.
- prepared instructions retired per prepared foreground decision rises.
- foreground span-head/candidate/member construction disappears or becomes cold.
- runtime quiet queries per retired guest instruction fall.
- exact-boundary service cost falls or is tied to documented hardware-visible events.
- four-GBA result-wait/dispatch overhead falls after prepared waste is no longer dominant.
- foreground prepared imports remain zero.
- foreground prepared-image COW/clone/drop remains zero.
- steady-state arena/vector growth remains zero.

Profiles and smoke captures are evidence, not architecture. Do not preserve a slower prepared path because it is intellectually tidy. If it does not move execution toward fused blocks that beat scalar, delete it.
