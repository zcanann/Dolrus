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

The updated `profile.txt` says the main failure mode is still foreground execution doing too much host work per retired guest instruction. The hot path is no longer dominated by startup/import or broad lookup misses. It is dominated by short prepared hits, fallback active-tail work, and runtime boundary service.

Hot signals:
- `execute_arm7tdmi_instruction_budget` is still the dominant CPU parent at roughly 84.6% of sampled CPU.
- The largest emulator-side children are tightly grouped: `try_execute_prepared_static_foreground_run` (~16.3%), runtime quiet/rejected service (~15.9%), scalar cached instruction execution (~15.9%), and `execute_runtime_safe_active_block_tail_loop` (~15.4%).
- Prepared static foreground hits remain too expensive. `execute_prepared_static_foreground_execution_block_run_after_entry_source_guard`, BlockMemory foreground execution, entry-source lookup, span-head recovery, and static execution-block handle reads are all visible.
- Active-tail is still not cheap glue. Observed/effect block runs, direct-safe cursor spans, scalar cached execution, direct-safe timing materialization, and decoded slab cursor reads show that fallback lanes are retiring meaningful code that should become prepared blocks or narrower fallback tokens.
- Runtime-boundary and exact-cycle service are first-order costs. `service_recorded_exact_runtime_boundary_cycle`, instruction boundary service, exact hardware service, generic runtime drains, and due-boundary service show that successful runs return to the runtime window too often.
- Thumb single-register copy loops are still visible (~7.3% route plus backend/contract cost), but the next copy-loop win is cached prepared-block payload ownership, not another small route sidecar.
- DirectMemory poll-tail lookup/run is now secondary (~3.3%). It should stay on the board only as a complete fused poll block, not as more source lookup cleanup.
- PPU scanline/frame capture is visible (~6.7% stepping, ~5.4% PPU scanline prep), but CPU prepared execution is still the larger structural waste. Do not pivot to PPU unless a fresh profile shows CPU prepared work has stopped dominating.

What the profile teaches:
- Yes: the top task is now making successful prepared static foreground hits handle-driven and payload-owned. A hit should not rebuild contracts, recover span heads, or re-enter source construction.
- Yes: active-tail/direct-safe work should be treated as missing prepared block coverage or over-wide cursor/state traffic, not as code to beautify.
- Yes: runtime boundaries need to become block-owned exits, leases, or schedules. Repeated boundary rediscovery inside short runs is a block-shaping failure.
- Yes: generic scalar cached execution is still hot enough that every fallback path should either narrow its carried facts or produce a candidate prepared block.

Do not spend the next sessions on startup/import sharding, suppression-source decoding, DirectMemory naming, scheduler/Rayon polish, prepared-source lookup polish, span-head cache polish, or PPU polish unless a fresh profile moves those costs above the prepared CPU path.

Also do not add a generic mixed-span foreground loop that only replays register/direct/block/control entries from an inline array. That shape passed unit tests but regressed active 2-GBA smoke by lowering span compression and raising old-path instructions. Mixed execution only deserves to land when it owns a genuinely fused payload, stronger successor facts, or another measured reduction in foreground work.

Do not split BlockMemory foreground runs into more wrapper-only routes. Completed routes helped only when they removed generic dispatch; the next BlockMemory win needs a cached/packed prepared block contract or less backend body/runtime-boundary work.

Do not add small Thumb copy-loop sidecars as standalone fixes. The useful copy-loop direction is a larger cached prepared block payload with loop, timing, writeback, footprint, successor, and fence facts owned by immutable prepared data.

## Completed Baseline

Treat these as guardrails, not active priorities:
- Foreground prepared imports and shared-image COW/clone/drop are no longer the main issue.
- Broad prepared-source lookup and span-head recovery have been reduced enough to stop being the lead target.
- Common runtime-suppression yes/no checks are cheaper.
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
- Safe-IO, pop-PC, and eventful targets still fall back unless a prepared block can own their fences/exits.
- A naive BlockMemory shortcut already failed active 2-GBA smoke despite passing tests; keep future BlockMemory changes on artifact-owned validation, lease, exit, and successor facts.

## Immediate Work

1. Stop rebuilding foreground execution-block contracts on successful prepared hits.

The profile now puts prepared static foreground execution above every specific backend route. Treat per-hit contract construction, entry-source lookup, span-head recovery, and source-to-contract adapters as the lead architectural debt. A prepared hit should resolve one ZII handle, guard it, and execute already-packed data.

Acceptance:
- Foreground execution-block run contracts are stored or derivable by direct handle read from immutable prepared data, not rebuilt from entry sources on every hit.
- BlockMemory and foreground execution-block paths share the same prepared artifact ownership model instead of stacking source-to-contract adapters.
- Entry-source lookup/span-head recovery is a miss/fallback concern, not successful-hit work.
- Zero handles resolve to dummy no-op prepared artifacts so hot-path code can keep ZII semantics without null branching.
- Prepared instructions retired per foreground prepared decision rises on active smoke.

2. Promote active-tail/direct-safe fallback into prepared execution blocks or narrower fallback tokens.

Runtime-safe active-tail, observed/effect block runs, direct-safe cursor spans, and generic scalar cached execution are still major costs. Treat hot fallback PCs as missing prepared blocks unless a real fence/lease/device condition explains why they must remain scalar.

Acceptance:
- Hot active-tail/direct-safe PCs either get prepared execution-block entries or are documented as intentionally unprepared because of a real fence/lease constraint.
- Successful prepared hits do not re-run active-tail proof, instruction-source lookup, span-head recovery, direct-safe plan proof, or contract construction.
- Fallback handoff carries narrow facts/successor tokens instead of repeatedly copying fat active-tail cursor/state descriptors.
- Known successors continue by cached prepared successor handle when guards/generation hold.
- Active-tail/direct-safe instructions per frame fall on the active smoke.

3. Turn runtime boundaries into block split points, leases, or schedules.

Runtime quiet/exact-boundary service is tied with prepared foreground and active-tail cost. Bigger prepared blocks should carry boundary facts and return only at owned exits or scheduled fences.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running or after every short backend run.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as block size rises.

4. Collapse generic scalar cached execution pressure.

Scalar cached instruction execution is still hot enough to deserve an explicit task. Do not make the interpreter prettier; use it to identify why prepared coverage or fallback token shape is insufficient.

Acceptance:
- Hot scalar cached execution sites are classified as unsupported fences, missing prepared blocks, or avoidable prepared-hit misses.
- Generic active-tail fallback source construction does not copy successor-heavy cursor state when it only needs decoded/fetch facts.
- Repeated scalar execution of stable ROM ranges feeds prepared block publication or active-tail/direct-safe block promotion.
- Scalar old-path instructions per frame fall on active smoke.

5. Finish Thumb copy loops as cached prepared block payloads.

The copy-loop route, packed run facts, and counted PC advance are done. The remaining work is to make the copy-loop hit behave like a real prepared block: no per-hit contract reconstruction, no avoidable proof, and less runtime-boundary churn around the backend.

Acceptance:
- Copy-loop execution uses a cached prepared payload/contract with decoded control, timing envelope, footprint, writeback, successor, and lease facts.
- Per-iteration instruction-source lookup, route selection, contract construction, and avoidable runtime service disappear from successful copy-loop hits.
- Timing and writeback remain instruction-accurate, with runtime flush/DMA/audio fences preserved as explicit loop exits.
- Existing routed backend remains the fallback for shapes that cannot safely pack.
- No shared image mutation, allocation, import, lowering, or span-head construction occurs in the foreground path.

6. Build fused DirectMemory poll blocks only as complete blocks.

Poll-tail lookup/run is no longer the lead target. Keep this work on the board only when it consumes load/cmp/back-branch as one backend-owned prepared block with cached loop-back or explicit exit.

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
- More BlockMemory route wrappers for already-routed copy/store loops unless the profile shows a new shape and the change removes generic dispatch, per-hit contract work, or backend body work.
- More copy-loop sidecars that are not cached as part of the prepared block artifact.
- More one-off import variants that do not produce fused blocks.
- Making active-tail/direct-safe prettier.
- Adding another foreground probe lane.
- Counter-only work without a deletion or fusion target.
- Scheduler/Rayon polish while prepared execution is structurally wasting CPU.
- Startup/import polish without a fresh profile showing startup dominance.
- Host JIT/codegen before fused interpreted blocks prove the model.

## Measurement Gate

Keep a CPU-performance change only when at least one durable metric moves:
- wall-clock speed improves.
- prepared instructions retired per prepared foreground decision rises.
- span/member/effect-contract dispatch disappears from successful prepared hits.
- active-tail/direct-safe share falls.
- scalar old-path instructions per frame fall.
- runtime quiet/exact-boundary service per retired guest instruction falls.
- foreground prepared-image mutation/allocation remains zero.

Profiles and smoke captures are evidence, not architecture. If a prepared path does not move execution toward fused blocks that beat scalar, delete or disable it.
