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

The updated `profile.txt` says the runtime problem is still foreground execution doing too much host work per retired guest instruction, but the pressure moved again. Recent active-tail cursor fact work appears to have reduced the previous active-tail spike; the new lead symptom is prepared static source lookup/recording and successful-hit recovery. Treat startup/import/Rayon samples as background noise for this plan unless a future profile is explicitly startup-scoped. The next wins must reduce GBA CPU runtime cost after boot.

Hot runtime signals:
- `execute_arm7tdmi_instruction_budget` is still the dominant CPU parent at roughly 82.5% of sampled CPU.
- Prepared static source selection is now the hottest specific emulator-side work: `prepared_static_instruction_execution_source_for_current_execution_or_carried_cursor` (~20.7%), `prepared_static_instruction_execution_source_for_current_execution_with_recording` (~20.6%), and `prepared_static_instruction_execution_source_for_address_and_mode` (~20.3%). This is not a harmless lookup. Successful prepared hits are still paying source-recovery and recording work that should be carried by prepared execution artifacts or cached successor handles.
- Scalar cached execution remains large: cached scalar source execution is roughly 18.4%, cached decoded hint execution is roughly 13.5%, and standard cached execution remains visible around 5.3%. Treat this as prepared coverage failure or avoidable prepared-hit miss cost, not an interpreter-polish target.
- Runtime-boundary and exact-cycle service are still tied to foreground execution cost: rejected-handler quiet-window service (~14.5%), instruction-boundary service (~13.8%), runtime instruction-boundary service (~13.7%), exact recorded boundary service (~10.8%), and exact hardware service (~9.1%) show that short successful runs still return to the runtime window too often.
- Prepared foreground execution remains expensive, but it now sits behind source recovery: `try_execute_prepared_static_foreground_run` (~10.7%), foreground execution-block dispatch (~2.9%), BlockMemory foreground execution no longer appears as a top standalone item, and static entry/span recovery are still visible through `static_prepared_execution_block_entry_source_from_handle` (~3.8%), `static_prepared_execution_block_entry_source_for_execution_block_handle` (~3.7%), and span-head reads (~2.8%).
- DirectMemory poll-tail lookup is visible again: execution-address lookup (~3.5%) and head-delta lookup (~3.4%). This is still secondary unless the work folds head and tail into one fused prepared poll block or carries source artifacts forward after a successful hit.
- Active-tail/direct-safe fallback is no longer the lead symptom after the recent cursor fact work. `execute_runtime_safe_active_block_tail_loop` is roughly 4.7%, with observed/effect-block children around 2.9% and 2.5%. Keep promoting stable fallback PCs, but do not spend the next sessions polishing active-tail cursors unless the change directly removes prepared-hit source recovery, scalar fallback, or runtime-boundary churn.
- Thumb copy-loop route/backend no longer dominates this profile; copy-loop work stays on the board only as a cached prepared block payload/fused body task, not as standalone route cleanup.
- PPU scanline/frame capture is visible but lower than GBA CPU/source/runtime-boundary work. Do not pivot to PPU while foreground CPU execution still dominates the runtime parent.

What the profile teaches:
- Yes: successful prepared hits must become source-handle/artifact owned. A hit should not reopen source tables, record lookup bookkeeping, recover span heads, or rebuild source-derived adapters before running.
- Yes: scalar cached execution is now the second runtime symptom. Classify hot scalar sites as missing prepared blocks, avoidable misses, or true fences, then promote or suppress accordingly.
- Yes: runtime boundaries need to become block-owned exits, leases, or schedules. Repeated boundary rediscovery inside or immediately after short successful runs is a block-shaping failure.
- Yes: active-tail/direct-safe promotion helped and remains useful, but it is now behind prepared-source recovery, scalar fallback, and runtime-boundary ownership.
- Yes: DirectMemory poll-tail work matters when it fuses head and tail or carries a proven source/payload/successor through the hit; standalone lookup cleanup is not enough.
- No: startup/import sharding, Rayon worker polish, static package collection, broad analysis publication, and PPU polish are not the runtime target for the next work, even when they appear around 1-3% in this profile.

Do not spend the next sessions on startup/import sharding, DirectMemory naming, scheduler/Rayon polish, PPU polish, static analysis publication, or active-tail cursor micro-tuning unless a fresh runtime profile shows CPU prepared execution has stopped dominating or the change directly removes a later successful-hit lookup/proof/runtime-boundary service.

Also do not add a generic mixed-span foreground loop that only replays register/direct/block/control entries from an inline array. That shape passed unit tests but regressed active 2-GBA smoke by lowering span compression and raising old-path instructions. Mixed execution only deserves to land when it owns a genuinely fused payload, stronger successor facts, or another measured reduction in foreground work.

Do not split BlockMemory foreground runs into more wrapper-only routes. Completed routes helped only when they removed generic dispatch; the next BlockMemory win needs a cached/packed prepared block contract or less backend body/runtime-boundary work.

Do not add small Thumb copy-loop sidecars as standalone fixes. The useful copy-loop direction is a larger cached prepared block payload with loop, timing, writeback, footprint, successor, and fence facts owned by immutable prepared data.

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
- Safe-IO, pop-PC, and eventful targets still fall back unless a prepared block can own their fences/exits.
- A naive BlockMemory shortcut already failed active 2-GBA smoke despite passing tests; keep future BlockMemory changes on artifact-owned validation, lease, exit, and successor facts.

## Immediate Work

1. Make successful foreground prepared hits source-handle/artifact owned.

Prepared static source selection/recovery is the hottest specific runtime work in the fresh profile. The next prepared-hit win should delete a successful-hit source lookup, source recording step, span-head reopen, payload-handle patch, or source-to-contract adapter. Do not add another foreground probe lane.

Acceptance:
- Successful prepared hits enter from a cached execution-block handle, prepared source handle, or cached successor handle without reopening address/mode source lookup.
- The prepared source cache carries source/member/payload/successor data far enough that hit execution does not reconstruct an entry source from tables.
- Lookup-hit recording is out of the hot success path or reduced to a cheap counter/bit that does not require source recovery.
- Entry-source lookup/span-head recovery is a miss/fallback concern, not successful-hit work.
- Zero handles resolve to dummy no-op prepared artifacts so hot-path code can keep ZII semantics without null branching.

2. Turn runtime boundaries into block split points, leases, or schedules.

Runtime quiet/exact-boundary service is tied with foreground prepared execution and scalar fallback cost. Bigger prepared blocks and promoted active-tail bodies should carry boundary facts and return only at owned exits or scheduled fences.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running or after every short backend run.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- Prepared bodies batch cycles across proven quiet windows instead of immediately returning to exact-boundary service.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as prepared hit size and successor continuity rise.

3. Collapse generic scalar cached execution pressure.

Scalar cached instruction execution is still hot enough to deserve an explicit task. Do not make the interpreter prettier; use it to identify why prepared coverage or fallback token shape is insufficient.

Acceptance:
- Hot scalar cached execution sites are classified as unsupported fences, missing prepared blocks, or avoidable prepared-hit misses.
- Repeated scalar execution of stable ROM ranges feeds prepared block publication or cached prepared successor continuity.
- Standard cached execution avoids constructing generic active-tail/source state when only decoded/fetch facts are needed.
- Scalar old-path instructions per frame fall on active smoke.

4. Promote remaining active-tail/direct-safe fallback into prepared execution blocks or narrower fallback tokens.

Active-tail/direct-safe work dropped substantially in the latest profile, so this is no longer the lead task. Keep it on the board for hot fallback PCs and stable ROM loops, but prefer changes that convert fallback instructions into prepared entries or carry narrow successor/lease facts rather than making fallback code prettier.

Acceptance:
- Hot active-tail/direct-safe PCs either get prepared execution-block entries or are documented as intentionally unprepared because of a real fence/lease constraint.
- Successful prepared hits do not re-run active-tail proof, instruction-source lookup, span-head recovery, direct-safe plan proof, or contract construction.
- Fallback handoff carries narrow facts/successor tokens instead of repeatedly copying fat active-tail cursor/state descriptors.
- Known successors continue by cached prepared successor handle when guards/generation hold.
- Active-tail/direct-safe instructions per frame fall on active smoke without increasing prepared source lookup cost.

5. Finish Thumb single-register copy loops as cached prepared block payloads.

The copy-loop route, packed run facts, counted PC advance, and carried run parts are done. The latest profile no longer makes copy-loop route/backend the lead symptom, so continue only when the change makes the copy-loop hit behave like a real prepared block: no avoidable source lookup/proof, fewer backend-body passes, fewer timing-plan lookups, and less runtime-boundary churn around the backend.

Acceptance:
- Copy-loop execution uses a cached prepared payload/contract with decoded control, timing envelope, footprint, writeback, successor, and lease facts.
- Per-iteration instruction-source lookup, route selection, contract construction, and avoidable runtime service disappear from successful copy-loop hits.
- Timing and writeback remain instruction-accurate, with runtime flush/DMA/audio fences preserved as explicit loop exits.
- Existing routed backend remains the fallback for shapes that cannot safely pack.
- No shared image mutation, allocation, import, lowering, or span-head construction occurs in the foreground path.

6. Build fused DirectMemory poll blocks only as complete blocks.

Poll-tail lookup is visible again, but standalone lookup cleanup is still secondary. Keep this work on the board only when it consumes load/cmp/back-branch as one backend-owned prepared block with cached loop-back or explicit exit, or when it carries already-proven source artifacts through a successful hit.

Acceptance:
- Repeated DirectMemory load/cmp/back-branch shapes become PC-keyed prepared blocks with loop-back or explicit dynamic exits.
- Head and tail are consumed by one backend-owned unit; foreground does not rediscover poll-tail sources on every hit.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- DirectMemory poll-tail lookup/run, direct poll-loop start, and active-tail/direct-safe share fall on the active smoke.

Do not solve this by broadly admitting tiny dynamic-exit Register entries, adding compare/branch tail sidecars, or lowering the DirectMemory self-loop continuation reserve. The next larger poll-loop win needs a fused prepared unit with correct leases/exits, not smaller fragments.

7. Publish general fused execution blocks with successors, leases, and fences.

Execution blocks should own:
- entry PC/mode/generation/proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease.
- backend route and packed payload handle.
- register masks, memory footprint, invalidation facts, and device/event fences.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor handles.
- fallback conditions for guard/lease/fence failure.

Effect blocks, span members, and contracts may remain import-time intermediates. They are not the foreground execution artifact.

8. Raise the profitability floor and delete losing shapes.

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
- prepared instructions retired per prepared foreground decision rises.
- span/member/effect-contract dispatch disappears from successful prepared hits.
- active-tail/direct-safe share falls.
- scalar old-path instructions per frame fall.
- runtime quiet/exact-boundary service per retired guest instruction falls.
- foreground prepared-image mutation/allocation remains zero.

Startup/import time alone does not justify prepared-runtime changes in this phase. The current target is lower post-boot GBA execution cost per retired guest instruction.

Profiles and smoke captures are evidence, not architecture. If a prepared path does not move execution toward fused blocks that beat scalar, delete or disable it.
