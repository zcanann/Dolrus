# Prepared Execution Plan

Status: active CPU performance recovery and architecture correction plan.

This is the working map for moving GBA ARM7TDMI execution from per-instruction/per-member dispatch toward prepared execution blocks. Keep durable architecture here, session detail in `session_logs/`, and raw profiles outside the plan.

Related docs:
- Durable architecture: `docs/architecture/gba-effect-execution-architecture.md`
- Dependency and hot-path rules: `docs/architecture/dependency-rules.md`

## Target Shape

Prepared execution is only a win if the foreground path runs larger analyzed guest ranges with less host work per retired guest instruction.

The desired hot path is:

```text
pc/mode/generation
  -> prepared execution-block handle
  -> one guard/lease check
  -> run one fused backend payload
  -> commit cycles/effects
  -> continue by cached successor handle or fall back
```

The losing shape is:

```text
pc/mode
  -> lookup prepared source
  -> recover span/head/member data
  -> build/check contract
  -> dispatch member
  -> dispatch backend/effect-block entry
  -> rediscover runtime boundaries
  -> repeat
```

Successful foreground prepared execution must not allocate, import, analyze, lower, sort, mutate shared prepared images, build span heads, construct contracts, or grow arenas. It should read immutable prepared data through ZII handles; zero/dummy handles resolve to no-op defaults and count as misses, not hits.

## Current Diagnosis

The updated `profile.txt` says the previous source-lookup spike moved down after the recent cache/successor work. The runtime problem is now broader and more structural: prepared foreground execution is succeeding, but the wins are too short and too expensive. Blocks still return to runtime-boundary service, active-tail fallback, BlockMemory/copy-loop body dispatch, and scalar execution too often. Treat startup/import/Rayon samples as background noise for this plan unless a future profile is explicitly startup-scoped.

Hot runtime signals:
- `execute_arm7tdmi_instruction_budget` is still the dominant CPU parent at roughly 83.6% of sampled CPU. The target is still lower post-boot cost per retired GBA instruction, not faster startup.
- Prepared foreground execution is now the hottest specific emulator-side path: `try_execute_prepared_static_foreground_run` is roughly 16.5%, and `execute_prepared_static_foreground_execution_block_run_after_entry_source_guard` is roughly 9.5%. This means prepared execution is active, but each prepared decision is still doing too much setup/body/exit work for too few retired guest instructions.
- Runtime-boundary and exact-cycle service remain tied with the prepared run cost: rejected-handler quiet-window service is roughly 15.7%, exact recorded boundary service roughly 12.5%, instruction-boundary service roughly 12.1%, runtime instruction-boundary service roughly 12.0%, and exact hardware service roughly 11.1%. Short prepared runs are still paying runtime boundary rediscovery instead of owning exits, leases, or schedules.
- Active-tail fallback is hot again: `execute_runtime_safe_active_block_tail_loop` is roughly 14.0%, `execute_active_tail_observed_effect_block_run` roughly 8.9%, and `execute_active_tail_effect_block_run` roughly 7.8%. Treat this as missing prepared coverage or weak fallback-to-prepared promotion, not an invitation to polish generic active-tail machinery.
- Prepared source lookup improved but is still visible: `prepared_static_instruction_execution_source_for_address_and_mode` is roughly 8.9%, `prepared_static_instruction_execution_source_after_instruction_or_carried_cursor` roughly 7.3%, `arm7tdmi_instruction_execution_source_for_current_execution` roughly 5.0%, and source-from-handle recovery roughly 2.4-2.7%. Source work is no longer the lead symptom, but selector miss/handoff cleanup remains useful when it deletes reopen/recovery work.
- BlockMemory and copy-loop execution are now explicit runtime targets: BlockMemory foreground execution is roughly 8.5%, Thumb single-register copy-loop execution roughly 6.6%, and the copy-run backend roughly 6.3%. The useful next work is cached/fused payload ownership, fewer backend passes, and fewer runtime exits around these bodies.
- Scalar cached execution is still large: cached scalar source execution is roughly 15.2%, cached decoded hint execution roughly 10.7%, and standard cached execution roughly 4.9%. Treat this as prepared coverage failure, avoidable prepared-hit miss cost, or unsupported fences; do not make the interpreter prettier.
- DirectMemory poll-tail lookup is still present but lower priority: execution-address lookup is roughly 2.3% and head-delta lookup roughly 2.2%. It matters when it becomes a fused head+tail prepared poll block or carries proven source artifacts through the hit.
- PPU scanline/frame capture is more visible now: frame stepping/capture is roughly 6.4%, scanline capture roughly 6.0%, and bitmap scanline/object visibility work is around 2-5%. This is real GBA runtime cost, but it is outside this prepared-CPU plan unless CPU prepared execution stops dominating or a block-boundary choice directly affects PPU/DMA scheduling.

What the profile teaches:
- Yes: prepared bodies need to get bigger and cheaper per decision. The top win is not another tiny source-cache patch; it is fewer foreground prepared decisions per retired instruction.
- Yes: runtime boundaries must become block-owned exits, leases, or schedules. Repeated boundary rediscovery during and immediately after short prepared runs is the current block-shaping failure.
- Yes: active-tail/direct-safe fallback is again a major symptom. Promote stable fallback bodies into prepared blocks or hand them narrow successor/fence facts; do not add broader active-tail probes.
- Yes: BlockMemory and copy-loop bodies are now worth direct attention, but only as fused cached prepared payloads with owned timing, successor, and fence facts.
- Yes: source lookup is no longer the sole lead, but selector cleanup remains worthwhile when it removes duplicate lookup, source-from-handle recovery, or miss bookkeeping from a proven hot path.
- No: startup/import sharding, Rayon worker polish, static package collection, broad analysis publication, and generic PPU polish are not the next prepared-execution target while `execute_arm7tdmi_instruction_budget` remains the dominant runtime parent.

Do not spend the next sessions on startup/import sharding, DirectMemory naming, scheduler/Rayon polish, static analysis publication, frontend polish, or active-tail cursor micro-tuning unless a fresh runtime profile shows CPU prepared execution has stopped dominating or the change directly removes prepared-run body cost, fallback cost, source recovery, or runtime-boundary service.

Also do not add a generic mixed-span foreground loop that only replays register/direct/block/control entries from an inline array. That shape passed unit tests but regressed active 2-GBA smoke by lowering span compression and raising old-path instructions. Mixed execution only deserves to land when it owns a genuinely fused payload, stronger successor facts, or another measured reduction in foreground work.

Do not split BlockMemory foreground runs into more wrapper-only routes. Completed routes helped only when they removed generic dispatch; the next BlockMemory win needs a cached/packed prepared block contract or less backend body/runtime-boundary work.

Do not add small Thumb copy-loop sidecars as standalone fixes. The useful copy-loop direction is now high priority, but only as a larger cached prepared block payload with loop, timing, writeback, footprint, successor, and fence facts owned by immutable prepared data.

Do not solve repeated DirectMemory runtime-guard failures by broadly reopening or broadly suppressing runtime-guarded trusted successors. Active 2 Games in 1 smoke showed that keeping non-poll DirectMemory successors suppressed reduced `thumb:087FF564` guard attempts but ended on a blank `cpu-no-instruction-progress` state. The durable fix needs a narrow successor/fence token for the copy body or poll-loop shape, not a coarse suppression rule.

Do not prune all generic read+write memory-effect imports as a shortcut for the `thumb:087FF564` byte-copy body. That path still reached the stale DirectMemory shape through straight-line import eligibility and did not improve active smoke. The copy-loop/import decision must be made at the backend-owned block-payload level where the route, guard, and successor facts are explicit.

## Completed Baseline

Treat these as guardrails, not active priorities:
- Foreground prepared imports and shared-image COW/clone/drop are no longer the main issue.
- Cached prepared-source trust and span-head slot pages helped, but broad prepared-source lookup/recording is again the lead runtime target in the latest profile.
- Common runtime-suppression yes/no checks are cheaper.
- Common-visible ROM active-tail cursors now carry explicit one-op and two-op block-end facts, and trusted ROM consume/advance paths can use carried continuation/block-end facts instead of rediscovering them through block-store header/slab checks.
- DirectMemory entries bypass generic span dispatch, record entry facts directly, and use execution-block-member scoped contracts/exits.
- DirectMemory read entries with dynamic exits can start under a shorter entry lease while the terminal branch backend still enforces exact budget before executing; self-loop continuation remains conservative.
- Dynamic-exit Control entries are no longer rejected as unprofitable scalar singletons at lookup.
- Suppressed DirectMemory poll tails can re-enter the prepared foreground path.
- BlockMemory foreground entries bypass generic span/member dispatch, own validation/lease/exit/successor facts, and passed active 2-GBA idle plus tap-a-start smoke.
- Compatible fallthrough BlockMemory entries can fuse into one foreground prepared decision with a fixed inline artifact and no foreground allocation.
- Homogeneous Thumb store-multiple BlockMemory chains preselect a foreground route that bypasses generic per-entry backend route selection.
- Straight-line direct-safe Thumb store/load-multiple, Thumb push, and single-register copy-pair chains can execute multiple fused entries as one prepared payload run.
- Dynamic Thumb single-register copy loops and Thumb store-multiple loops now bypass generic BlockMemory entry-chain dispatch through route-owned fused backend calls with pending-DMA preflights.
- Thumb single-register copy-loop run facts are packed, and counted copy-loop bodies advance PC in one step instead of once per copied register.
- Suppressed poll-tail sources can be carried through active-tail handoff, and trusted poll-tail successors are preferred when the source contract shape is already proven.
- Shared prepared span-head lookup uses imported image slot-index pages instead of binary-searching sparse span-head slots.
- DirectMemory poll-tail min-budget checks trust the already-constructed poll-tail source's supported shape instead of re-running generic poll-loop support proof.
- DirectMemory poll-tail sources carry immutable backend fields, guarded poll-tail backend entries skip redundant release current-PC validation, copy-loop run parts are carried by the BlockMemory run contract, and DirectMemory foreground run contracts carry copied payload data.
- Trusted static exits and DirectMemory successor repair can reuse validated cached prepared sources before falling back to address/mode table reopen.
- Safe-IO, pop-PC, and eventful targets still fall back unless a prepared block can own their fences/exits.
- A naive BlockMemory shortcut already failed active 2-GBA smoke despite passing tests; keep future BlockMemory changes on artifact-owned validation, lease, exit, and successor facts.

## Immediate Work

1. Turn runtime boundaries into block split points, leases, or schedules.

Runtime quiet/exact-boundary service is now tied with the top prepared foreground cost. Bigger prepared blocks and promoted active-tail bodies should carry boundary facts and return only at owned exits or scheduled fences.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running or after every short backend run.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- Prepared bodies batch cycles across proven quiet windows instead of immediately returning to exact-boundary service.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as prepared hit size and successor continuity rise.

2. Make prepared foreground runs cheaper and larger per decision.

Prepared execution is active, but `try_execute_prepared_static_foreground_run`, run-contract dispatch, BlockMemory execution, and copy-loop bodies now dominate the CPU-side profile. The next win should remove wrapper/body/setup/exit work from successful prepared runs or fuse more guest work into one prepared decision.

Acceptance:
- Prepared foreground decisions retire more guest instructions per decision on active smoke.
- Successful prepared runs use cached payload/route/lease/fence facts instead of rebuilding adapters or rechecking generic route shape.
- BlockMemory and copy-loop bodies avoid generic per-entry backend selection and avoid repeated runtime-window reopening inside stable bodies.
- Runtime-budget failure remains a cheap miss/fallback, not a partial prepared success with expensive cleanup.
- Foreground execution still does not allocate, import, analyze, lower, mutate shared prepared images, or grow arenas.

3. Promote active-tail/direct-safe fallback into prepared execution blocks or narrower fallback tokens.

Active-tail/direct-safe fallback is hot again. Treat this as missing prepared coverage or weak prepared handoff, not as a reason to expand fallback machinery.

Acceptance:
- Hot active-tail/direct-safe PCs either get prepared execution-block entries or are documented as intentionally unprepared because of a real fence/lease constraint.
- Successful prepared hits do not re-run active-tail proof, instruction-source lookup, span-head recovery, direct-safe plan proof, or contract construction.
- Fallback handoff carries narrow facts/successor tokens instead of repeatedly copying fat active-tail cursor/state descriptors.
- Known successors continue by cached prepared successor handle when guards/generation hold.
- Active-tail/direct-safe instructions per frame fall on active smoke without increasing prepared source lookup cost.

4. Finish Thumb single-register copy loops as cached prepared block payloads.

The copy-loop route, packed run facts, counted PC advance, and carried run parts are done, and the fresh profile makes copy-loop execution visible again. Continue only by making the copy-loop hit behave like a real prepared block: no avoidable source lookup/proof, fewer backend-body passes, fewer timing-plan lookups, and less runtime-boundary churn around the backend.

Acceptance:
- Copy-loop execution uses a cached prepared payload/contract with decoded control, timing envelope, footprint, writeback, successor, and lease facts.
- Per-iteration instruction-source lookup, route selection, contract construction, and avoidable runtime service disappear from successful copy-loop hits.
- Timing and writeback remain instruction-accurate, with runtime flush/DMA/audio fences preserved as explicit loop exits.
- Existing routed backend remains the fallback for shapes that cannot safely pack.
- No shared image mutation, allocation, import, lowering, or span-head construction occurs in the foreground path.

5. Collapse generic scalar cached execution pressure.

Scalar cached instruction execution is still hot enough to deserve an explicit task. Do not make the interpreter prettier; use it to identify why prepared coverage or fallback token shape is insufficient.

Acceptance:
- Hot scalar cached execution sites are classified as unsupported fences, missing prepared blocks, or avoidable prepared-hit misses.
- Repeated scalar execution of stable ROM ranges feeds prepared block publication or cached prepared successor continuity.
- Standard cached execution avoids constructing generic active-tail/source state when only decoded/fetch facts are needed.
- Scalar old-path instructions per frame fall on active smoke.

6. Make successful foreground prepared hits source-handle/artifact owned.

Prepared source lookup improved, but source selection/recovery is still visible. The useful prepared-hit win should delete a source lookup, source recording step, span-head reopen, payload-handle patch, or source-to-contract adapter from a hot path. Do not add another foreground probe lane.

Acceptance:
- Successful prepared hits enter from a cached execution-block handle, prepared source handle, or cached successor handle without reopening address/mode source lookup.
- The prepared source cache carries source/member/payload/successor data far enough that hit execution does not reconstruct an entry source from tables.
- Lookup-hit recording is out of the hot success path or reduced to a cheap counter/bit that does not require source recovery.
- Entry-source lookup/span-head recovery is a miss/fallback concern, not successful-hit work.
- Zero handles resolve to dummy no-op prepared artifacts so hot-path code can keep ZII semantics without null branching.

7. Build fused DirectMemory poll blocks only as complete blocks.

Poll-tail lookup is still visible, but standalone lookup cleanup remains secondary. Keep this work on the board only when it consumes load/cmp/back-branch as one backend-owned prepared block with cached loop-back or explicit exit, or when it carries already-proven source artifacts through a successful hit.

Acceptance:
- Repeated DirectMemory load/cmp/back-branch shapes become PC-keyed prepared blocks with loop-back or explicit dynamic exits.
- Head and tail are consumed by one backend-owned unit; foreground does not rediscover poll-tail sources on every hit.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- DirectMemory poll-tail lookup/run, direct poll-loop start, and active-tail/direct-safe share fall on the active smoke.

Do not solve this by broadly admitting tiny dynamic-exit Register entries, adding compare/branch tail sidecars, or lowering the DirectMemory self-loop continuation reserve. The next larger poll-loop win needs a fused prepared unit with correct leases/exits, not smaller fragments.

8. Publish general fused execution blocks with successors, leases, and fences.

Execution blocks should own:
- entry PC/mode/generation/proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease.
- backend route and packed payload handle.
- register masks, memory footprint, invalidation facts, and device/event fences.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor handles.
- fallback conditions for guard/lease/fence failure.

Effect blocks, span members, and contracts may remain import-time intermediates. They are not the foreground execution artifact.

9. Raise the profitability floor and delete losing shapes.

Acceptance:
- Diagnostics report prepared instructions retired per foreground prepared decision.
- One-to-three-instruction prepared runs are fused, rejected, or routed to scalar fallback.
- Active-tail/direct-safe instructions per frame fall on the active smoke.
- Any new foreground probe deletes or replaces an older hot probe.

## Non-Goals

Do not spend standalone sessions on:
- More DirectMemory bridge cleanup unless it removes hot-path work.
- More DirectMemory poll-tail lookup cleanup unless it fuses head and tail into one prepared block.
- More span-head/source cache cleanup unless it deletes successful-hit source recovery, table reopening, lookup recording, or source-to-contract work.
- More poll-tail proof or min-budget cleanup unless it is part of a fused head+tail prepared poll block.
- More BlockMemory route wrappers for already-routed copy/store loops unless the profile shows a new shape and the change removes generic dispatch, per-hit contract work, or backend body work.
- More copy-loop sidecars that are not cached as part of the prepared block artifact.
- PPU scanline/object polish from this plan unless a fresh profile shows CPU prepared execution is no longer dominant or the PPU work is directly tied to prepared CPU block fences/DMA scheduling.
- More one-off import variants that do not produce fused blocks.
- Making active-tail/direct-safe prettier.
- Adding another foreground probe lane.
- Counter-only work without a deletion or fusion target.
- Scheduler/Rayon polish while prepared execution is structurally wasting CPU.
- Startup/import/static-package polish without a fresh profile showing startup dominance.
- Startup/import/Rayon sharding while `execute_arm7tdmi_instruction_budget` remains the dominant runtime parent.
- Host JIT/codegen before fused interpreted blocks prove the model.

## Measurement Gate

Keep a CPU-performance change only when at least one durable metric moves:
- wall-clock speed improves.
- prepared static source lookup/recording cost falls on the post-boot runtime profile.
- `try_execute_prepared_static_foreground_run` and prepared run-contract/body cost per retired instruction fall.
- prepared instructions retired per prepared foreground decision rises.
- span/member/effect-contract dispatch disappears from successful prepared hits.
- active-tail/direct-safe share falls.
- scalar old-path instructions per frame fall.
- runtime quiet/exact-boundary service per retired guest instruction falls.
- foreground prepared-image mutation/allocation remains zero.

Startup/import time alone does not justify prepared-runtime changes in this phase. The current target is lower post-boot GBA execution cost per retired guest instruction.

Profiles and smoke captures are evidence, not architecture. If a prepared path does not move execution toward fused blocks that beat scalar, delete or disable it.
