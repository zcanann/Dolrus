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

The latest `profile.txt` says the bottleneck is foreground execution shape, not startup/import.

Hot signals:
- `execute_arm7tdmi_instruction_budget` is still the dominant parent.
- `try_execute_prepared_static_foreground_run` remains hot.
- Prepared serial span/member execution is still hot, especially where runs retire too little work before returning.
- `execute_runtime_safe_active_block_tail_loop`, direct-safe cursor spans, and scalar cached instruction execution are still material.
- Runtime-boundary and exact-cycle service are still too visible because prepared runs retire too little guest work before returning.
- DirectMemory and foreground BlockMemory chains now have compact prepared execution-block bridges and are no longer the main blocker by themselves.

Do not spend the next sessions on prepared-source lookup, span-head cache polish, startup sharding, suppression-source decoding, DirectMemory naming, or scheduler/Rayon polish unless a fresh profile moves those costs back to the top.

Also do not add a generic mixed-span foreground loop that only replays register/direct/block/control entries from an inline array. That shape passed unit tests but regressed active 2-GBA smoke by lowering span compression and raising old-path instructions. Mixed execution only deserves to land when it owns a genuinely fused payload, stronger successor facts, or another measured reduction in foreground work.

Do not split single-entry BlockMemory foreground runs into a separate wrapper-only route. That also passed tests but regressed active smoke by raising old-path instructions. The next BlockMemory win needs a genuinely packed payload or less backend work, not a thinner shell around the same entry.

Do not add a tiny Thumb copy-loop control descriptor to the existing BlockMemory payload as a standalone hot-path fix. Moving only the `sub/cmp` loop-control decode into the payload passed tests but regressed active smoke by increasing old-path pressure. The next copy-loop win needs a larger packed backend payload or cached successor/lease facts, not another small payload sidecar plus foreground handle lookup.

## Completed Baseline

Treat these as guardrails, not active priorities:
- Foreground prepared imports and shared-image COW/clone/drop are no longer the main issue.
- Broad prepared-source lookup and span-head recovery have been reduced enough to stop being the lead target.
- Common runtime-suppression yes/no checks are cheaper.
- DirectMemory entries bypass generic span dispatch, record entry facts directly, and use execution-block-member scoped contracts/exits.
- DirectMemory read entries with dynamic exits can start under a shorter entry lease while the terminal branch backend still enforces exact budget before executing; self-loop continuation remains conservative.
- Dynamic-exit Control entries are no longer rejected as unprofitable scalar singletons at lookup.
- BlockMemory foreground entries bypass generic span/member dispatch, own validation/lease/exit/successor facts, and passed active 2-GBA idle plus tap-a-start smoke.
- Compatible fallthrough BlockMemory entries can fuse into one foreground prepared decision with a fixed inline artifact and no foreground allocation.
- Homogeneous Thumb store-multiple BlockMemory chains preselect a foreground route that bypasses generic per-entry backend route selection.
- Straight-line direct-safe Thumb store/load-multiple, Thumb push, and single-register copy-pair chains can now execute multiple fused entries as one prepared payload run; safe-IO, pop-PC, and dynamic-loop chains still use the fallback path.
- A naive BlockMemory shortcut already failed active 2-GBA smoke despite passing tests; keep future BlockMemory changes on artifact-owned validation, lease, exit, and successor facts.

## Immediate Work

1. Give hot Thumb poll/control loops prepared-owned block payloads.

Hot poll/control-flow loops must stop cycling through active-tail/direct-safe proof engines when a prepared block exists.

Acceptance:
- Repeated load/cmp/back-branch shapes become PC-keyed prepared blocks with loop-back or explicit dynamic exits.
- Known fallthrough and branch successors continue by cached prepared successor handle when guards/generation hold.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- Active-tail/direct-safe instructions per frame fall on the active smoke.

Do not solve this by broadly admitting tiny dynamic-exit Register entries or lowering the DirectMemory self-loop continuation reserve. The validated DirectMemory change is only a shorter entry lease for read dynamic exits; the branch backend must still enforce the actual cycle budget before executing, and loop continuation must still require a conservative reserve. The next larger poll-loop win needs a fused prepared unit with correct leases/exits, not smaller fragments.

Also do not bolt compare/branch tail imports onto the selected DirectMemory package as a standalone fix. That shape preserved fixed-frame correctness but selected almost no useful control tails, left the hot compare PCs runtime-suppressed, and worsened fixed-frame old-path/direct-safe counters. The missing piece is backend-owned fused execution or a prepared continuation contract that actually consumes the tail as one unit.

2. Pack the remaining fused BlockMemory chains into one backend payload.

The foreground artifact can now retire multiple compatible BlockMemory entries from one prepared decision, but execution still invokes the per-entry backend path. The next win is a packed BlockMemory payload that times, commits, and accounts the whole chain as one backend run where the footprints and fences allow it.

Acceptance:
- Compatible Thumb pop-PC and dynamic-loop store-multiple chains avoid per-entry backend dispatch.
- Timing and writeback remain instruction-accurate, with runtime flush/DMA/audio fences preserved as explicit chain exits.
- The fixed inline chain remains ZII/no-allocation; zero entries are a miss.
- Existing fused decision route remains the fallback for shapes that cannot safely pack.
- No shared image mutation, allocation, import, lowering, or span-head construction occurs in the foreground path.

3. Publish general fused execution blocks with successors, leases, and fences.

Execution blocks should own:
- entry PC/mode/generation/proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease.
- backend route and packed payload handle.
- register masks, memory footprint, invalidation facts, and device/event fences.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor handles.
- fallback conditions for guard/lease/fence failure.

Effect blocks, span members, and contracts may remain import-time intermediates. They are not the foreground execution artifact.

4. Turn runtime boundaries into block split points, leases, or schedules.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as block size rises.

5. Raise the profitability floor and delete losing shapes.

Acceptance:
- Diagnostics report prepared instructions retired per foreground prepared decision.
- One-to-three-instruction prepared runs are fused, rejected, or routed to scalar fallback.
- Active-tail/direct-safe instructions per frame fall on the active smoke.
- Any new foreground probe deletes or replaces an older hot probe.

## Non-Goals

Do not spend standalone sessions on:
- More DirectMemory bridge cleanup unless it removes hot-path work.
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
