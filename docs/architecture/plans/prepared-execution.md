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

The updated `profile.txt` says the core problem is still not "can we find prepared work?" but "why does a prepared hit still rebuild and service so much machinery before retiring enough guest code?"

Hot signals:
- `execute_arm7tdmi_instruction_budget` remains the dominant CPU parent.
- `try_execute_prepared_static_foreground_run` and `execute_runtime_safe_active_block_tail_loop` are the two loudest emulator-side children, both around a quarter of sampled CPU.
- Active-tail/direct-safe execution is not just fallback glue; `execute_active_tail_observed_effect_block_run`, direct-safe cursor spans, scalar cached instruction execution, and direct-safe timing materialization are still visible.
- Foreground execution-block contract construction is hot. `execute_prepared_static_foreground_execution_block_run_after_entry_source_guard`, `from_prepared_static_source_after_entry_source_guard`, entry-source lookup, and span-head recovery prove that successful hits still materialize too much per hit.
- Runtime-boundary and exact-cycle service remain expensive because prepared runs return to the runtime window too often instead of owning split points, leases, and fences.
- The Thumb copy-loop route is still worth finishing, but the profile has shifted the target: copied PC advancement and packed run facts are done; residual cost is now the hot run contract/backend path and avoidable per-hit proof/service around it.
- DirectMemory poll-tail lookup/run is lower priority than active-tail, foreground contracts, runtime boundaries, and copy-loop backend work. It remains a candidate only when the change fuses head/body/tail into a single PC-keyed block.
- PPU/frame-capture and host/runtime-library costs are now visible enough to notice, but they do not change the prepared-execution priority unless CPU prepared execution stops dominating.

What the profile teaches:
- Yes: prepared-source lookup and poll-tail polish are no longer the lead. The next win is moving more run facts into immutable prepared image data so a foreground hit can jump directly to a larger backend payload.
- Yes: active-tail/direct-safe cost is now a missing-prepared-block signal, not a cosmetic fallback problem.
- Yes: runtime boundaries need to become block-owned exits/schedules. Treat repeated boundary service inside short runs as a block-shaping failure.

Do not spend the next sessions on prepared-source lookup, span-head cache polish, startup sharding, suppression-source decoding, DirectMemory naming, scheduler/Rayon polish, or PPU polish unless a fresh profile moves those costs above the prepared CPU path.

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

1. Promote active-tail/direct-safe fallback into prepared execution blocks.

The profile is now telling us that runtime-safe active-tail and direct-safe cursor execution are the largest remaining emulator-side drain. Treat hot fallback PCs as missing prepared blocks unless proven otherwise.

Acceptance:
- Hot direct-safe cursor/span PCs either get prepared execution-block entries or are documented as intentionally unprepared because of a real fence/lease constraint.
- Successful prepared hits do not re-run active-tail proof, instruction-source lookup, span-head recovery, direct-safe plan proof, or contract construction.
- Known successors continue by cached prepared successor handle when guards/generation hold.
- Active-tail/direct-safe instructions per frame fall on the active smoke.

2. Stop rebuilding foreground execution-block contracts on successful hits.

The profile now has foreground execution-block contract creation and entry-source/span-head recovery high enough to treat them as architectural debt. A prepared hit should resolve one ZII handle, guard it, and execute already-packed data.

Acceptance:
- Foreground execution-block run contracts are stored or derivable by direct handle read from immutable prepared data, not rebuilt from entry sources on every hit.
- BlockMemory and foreground execution-block paths share the same prepared artifact ownership model instead of stacking source-to-contract adapters.
- Entry-source lookup/span-head recovery is a miss/fallback concern, not successful-hit work.
- Zero handles resolve to dummy no-op prepared artifacts so hot-path code can keep ZII semantics without null branching.

3. Turn runtime boundaries into block split points, leases, or schedules.

Runtime quiet/exact-boundary service is still a top cost. Bigger prepared blocks should carry boundary facts and return only at owned exits or scheduled fences.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as block size rises.

4. Finish Thumb copy loops as cached prepared block payloads.

The copy-loop route, packed run facts, and counted PC advance are done. The remaining work is to make the copy-loop hit behave like a real prepared block: no per-hit contract reconstruction, no avoidable proof, and less runtime-boundary churn around the backend.

Acceptance:
- Copy-loop execution uses a cached prepared payload/contract with decoded control, timing envelope, footprint, writeback, successor, and lease facts.
- Per-iteration instruction-source lookup, route selection, contract construction, and avoidable runtime service disappear from successful copy-loop hits.
- Timing and writeback remain instruction-accurate, with runtime flush/DMA/audio fences preserved as explicit loop exits.
- Existing routed backend remains the fallback for shapes that cannot safely pack.
- No shared image mutation, allocation, import, lowering, or span-head construction occurs in the foreground path.

5. Build fused DirectMemory poll blocks only as complete blocks.

Poll-tail lookup/run is no longer the lead target. Keep this work on the board only when it consumes load/cmp/back-branch as one backend-owned prepared block with cached loop-back or explicit exit.

Acceptance:
- Repeated DirectMemory load/cmp/back-branch shapes become PC-keyed prepared blocks with loop-back or explicit dynamic exits.
- Head and tail are consumed by one backend-owned unit; foreground does not rediscover poll-tail sources on every hit.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- DirectMemory poll-tail lookup/run, direct poll-loop start, and active-tail/direct-safe share fall on the active smoke.

Do not solve this by broadly admitting tiny dynamic-exit Register entries, adding compare/branch tail sidecars, or lowering the DirectMemory self-loop continuation reserve. The next larger poll-loop win needs a fused prepared unit with correct leases/exits, not smaller fragments.

6. Publish general fused execution blocks with successors, leases, and fences.

Execution blocks should own:
- entry PC/mode/generation/proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease.
- backend route and packed payload handle.
- register masks, memory footprint, invalidation facts, and device/event fences.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor handles.
- fallback conditions for guard/lease/fence failure.

Effect blocks, span members, and contracts may remain import-time intermediates. They are not the foreground execution artifact.

7. Raise the profitability floor and delete losing shapes.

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
