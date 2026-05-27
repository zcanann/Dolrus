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

The latest `profile.txt` says the old generic BlockMemory entry-chain parent has been reduced, but foreground execution still returns to too much per-instruction/runtime work.

Hot signals:
- `execute_arm7tdmi_instruction_budget` is still the dominant parent.
- `execute_runtime_safe_active_block_tail_loop` is now the loudest emulator-side child; direct-safe cursor spans and scalar cached instruction execution are still material.
- `try_execute_prepared_static_foreground_run` remains hot, with foreground source/contract construction and instruction-source lookup still visible.
- The routed Thumb copy-loop path is hot in its backend body, so the next win is less work per copied register/iteration, not another wrapper.
- DirectMemory poll-tail lookup/run and direct poll-loop start remain visible, but prior tiny head/tail fragment experiments did not move useful work.
- Runtime-boundary and exact-cycle service are still too visible because prepared runs retire too little guest work before returning.

Do not spend the next sessions on prepared-source lookup, span-head cache polish, startup sharding, suppression-source decoding, DirectMemory naming, or scheduler/Rayon polish unless a fresh profile moves those costs back to the top.

Also do not add a generic mixed-span foreground loop that only replays register/direct/block/control entries from an inline array. That shape passed unit tests but regressed active 2-GBA smoke by lowering span compression and raising old-path instructions. Mixed execution only deserves to land when it owns a genuinely fused payload, stronger successor facts, or another measured reduction in foreground work.

Do not split BlockMemory foreground runs into more wrapper-only routes. Completed routes helped only when they removed generic dispatch; the next BlockMemory win needs a packed payload, cached loop contract, or less backend body work.

Do not add a tiny Thumb copy-loop control descriptor to the existing BlockMemory payload as a standalone hot-path fix. Moving only the `sub/cmp` loop-control decode into the payload passed tests but regressed active smoke by increasing old-path pressure. The next copy-loop win needs a larger packed backend payload or cached successor/lease facts, not another small payload sidecar plus foreground handle lookup.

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
- Safe-IO, pop-PC, and eventful targets still fall back unless a prepared block can own their fences/exits.
- A naive BlockMemory shortcut already failed active 2-GBA smoke despite passing tests; keep future BlockMemory changes on artifact-owned validation, lease, exit, and successor facts.

## Immediate Work

1. Collapse active-tail/direct-safe fallback into prepared execution blocks.

The profile is now telling us that runtime-safe active-tail and direct-safe cursor execution are the largest remaining emulator-side drain. Treat hot fallback PCs as missing prepared blocks unless proven otherwise.

Acceptance:
- Hot direct-safe cursor/span PCs either get prepared execution-block entries or are documented as intentionally unprepared because of a real fence/lease constraint.
- Successful prepared hits do not re-run active-tail proof, instruction-source lookup, span-head recovery, or contract construction.
- Known successors continue by cached prepared successor handle when guards/generation hold.
- Active-tail/direct-safe instructions per frame fall on the active smoke.

Do not solve this by broadly admitting tiny dynamic-exit Register entries or lowering the DirectMemory self-loop continuation reserve. The validated DirectMemory change is only a shorter entry lease for read dynamic exits; the branch backend must still enforce the actual cycle budget before executing, and loop continuation must still require a conservative reserve. The next larger poll-loop win needs a fused prepared unit with correct leases/exits, not smaller fragments.

Also do not bolt compare/branch tail imports onto the selected DirectMemory package as a standalone fix. That shape preserved fixed-frame correctness but selected almost no useful control tails, left the hot compare PCs runtime-suppressed, and worsened fixed-frame old-path/direct-safe counters. The missing piece is backend-owned fused execution or a prepared continuation contract that actually consumes the tail as one unit.

2. Reduce Thumb copy-loop backend body cost.

The copy-loop route removed generic BlockMemory chain dispatch, but the copy-loop backend itself is now hot. Optimize the payload and loop contract, not the route shell.

Acceptance:
- Copy-loop execution uses a packed loop payload or cached loop contract with decoded control, timing envelope, footprint, writeback, and lease facts.
- Per-iteration instruction-source lookup, route selection, contract construction, and avoidable runtime service disappear from successful copy-loop hits.
- Timing and writeback remain instruction-accurate, with runtime flush/DMA/audio fences preserved as explicit loop exits.
- Existing routed backend remains the fallback for shapes that cannot safely pack.
- No shared image mutation, allocation, import, lowering, or span-head construction occurs in the foreground path.

3. Build fused DirectMemory poll blocks, not more fragments.

Hot load/cmp/back-branch loops should execute as one prepared block with a cached loop-back or explicit exit. Smaller poll-tail lookup polish has already had weak measured value.

Acceptance:
- Repeated DirectMemory load/cmp/back-branch shapes become PC-keyed prepared blocks with loop-back or explicit dynamic exits.
- Head and tail are consumed by one backend-owned unit; foreground does not rediscover poll-tail sources on every hit.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- DirectMemory poll-tail lookup/run, direct poll-loop start, and active-tail/direct-safe share fall on the active smoke.

4. Publish general fused execution blocks with successors, leases, and fences.

Execution blocks should own:
- entry PC/mode/generation/proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease.
- backend route and packed payload handle.
- register masks, memory footprint, invalidation facts, and device/event fences.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor handles.
- fallback conditions for guard/lease/fence failure.

Effect blocks, span members, and contracts may remain import-time intermediates. They are not the foreground execution artifact.

5. Turn runtime boundaries into block split points, leases, or schedules.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as block size rises.

6. Raise the profitability floor and delete losing shapes.

Acceptance:
- Diagnostics report prepared instructions retired per foreground prepared decision.
- One-to-three-instruction prepared runs are fused, rejected, or routed to scalar fallback.
- Active-tail/direct-safe instructions per frame fall on the active smoke.
- Any new foreground probe deletes or replaces an older hot probe.

## Non-Goals

Do not spend standalone sessions on:
- More DirectMemory bridge cleanup unless it removes hot-path work.
- More DirectMemory poll-tail lookup cleanup unless it fuses head and tail into one prepared block.
- More BlockMemory route wrappers for already-routed copy/store loops unless the profile shows a new shape and the change removes generic dispatch or backend body work.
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
