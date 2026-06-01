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

The updated `profile.txt` is an active `app-desktop` runtime profile after DirectMemory/register suffix fusion, including terminal register suffixes. It is not a startup-only trace. The latest profile confirms the same high-level problem, but the priority balance has changed: scalar cached execution is still too high, while successful prepared-hit wrapper/body cost, runtime-boundary service, and active-tail/direct-safe fallback are now just as important. The next work should make existing successful prepared hits larger and cheaper before adding more one-off import shapes.

Hot runtime signals:
- `execute_arm7tdmi_instruction_budget` is still the dominant CPU parent at roughly 83.6% of sampled CPU. `GbaMachine::step_into_with_collection` is roughly 83.8%, and linked-machine stepping is roughly 83.9%. The target remains lower post-boot host work per retired guest instruction.
- Successful prepared execution is now a major wall, not just evidence of progress: `try_execute_prepared_static_foreground_run` is roughly 16.5%, foreground run-contract dispatch roughly 8.9%, static BlockMemory dispatch roughly 7.8%, the Thumb single-register copy-loop route roughly 6.2%, and its backend body roughly 5.8%. This points at artifact-owned run contracts, cached route/fence facts, and fewer foreground layers per retired instruction.
- Scalar/cached execution remains a co-equal blocker: cached decoded-source/hint execution is roughly 16.1%, cached decoded-instruction hint execution roughly 11.6%, and standard cached execution roughly 4.9%. Stable ROM bodies are still leaking through interpreter/direct-safe lanes, but scalar work should be collapsed by better prepared successors and fallback promotion rather than by another small singleton prepared route.
- Runtime-boundary service remains expensive: rejected-handler quiet-window service is roughly 16.8%, instruction-boundary service roughly 13.3%, recorded exact-boundary service roughly 13.2%, runtime-instruction-boundary service roughly 13.1%, exact runtime-boundary service roughly 11.7%, and generic runtime drain/service roughly 3.3% each. Prepared blocks must own longer leases/schedules and return less often to exact-boundary service.
- Active-tail fallback has regressed upward in the profile and must be treated as a coverage/handoff failure: `execute_runtime_safe_active_block_tail_loop` is roughly 14.4%, `execute_active_tail_observed_effect_block_run` roughly 8.7%, and `execute_active_tail_effect_block_run` roughly 7.8%. Do not polish active-tail cursors in isolation; promote stable bodies or carry narrow successor/fallback facts.
- Prepared source/successor lookup is still visible but no longer the only lookup story: after-instruction/carried-cursor lookup is roughly 6.6%, static address/mode lookup roughly 4.4%, static address+known-block-handle lookup roughly 2.8%, source recovery from execution-block handles roughly 2.7-2.8%, and active-tail prepared-source lookup roughly 1.1%. The useful win is deleting successful-hit source recovery or replacing it with cached successor handles.
- DirectMemory poll-tail lookup is now visible enough to justify a complete-block solution when it can remove work: poll-tail source lookup by execution address is roughly 2.2% and head-delta lookup is roughly 2.2%. Do not solve this with tail sidecars; only a fused head+tail poll block with lease/exit facts is worth landing.
- PPU visible-frame/capture/object work is higher than before but still secondary to CPU execution: PPU step/capture is roughly 6.5%, visible scanline capture roughly 6.0%, and bitmap scanline output roughly 4.8-5.0%. Only touch it from this plan when tied to CPU block fences, frame-boundary batching, DMA timing, or visible correctness.
- Startup/import/Rayon work is present but still secondary to runtime execution. Startup analysis appears around 1.2% and import collection around 1-2% bands, while Rayon wait remains mostly scheduling noise. Do not reopen startup sharding unless a startup-scoped profile makes it dominant.

Correctness state from the latest sessions:
- Default `PreparedExecutionMode::Enabled` admits the hash-exact static register/block-memory/control subset while startup bulk-memory plans remain quarantined behind their diagnostic lane.
- Static register-only and static block-memory-only lanes have current PC/mode/source validation and pass the 2 Games in 1 frame-240 canary.
- DirectMemory entries can now fuse adjacent register suffix blocks, including the common terminal-register-suffix shape where the register body is payload-owned and the terminal branch becomes the fused entry's dynamic exit contract.
- The terminal suffix canary preserved prepared-vs-disabled hash exactness and improved prepared compression: prepared payload runs dropped to `268615`, average payload bytes/run rose to `22.90`, and prepared static execution span average rose to `19.53` instructions/span.
- The remaining small `execution_block_missing` activation misses at `thumb:087FF256` and `thumb:087FF26E` are now classified as active-tail poll-tail source misses before refinement publication, not unsupported DirectMemory payloads. A 10s 2 Games in 1 prepared run showed the miss count plateauing at 98 while refined hot packages continued to cover the hot heads afterward. Treat this as startup/refinement handoff debt unless fresh evidence shows the misses grow in steady state.
- Startup bulk-memory plans remain unsafe for default/mixed publication. The next performance work must keep default prepared-vs-disabled hash exact while turning the now-admitted static entry subset into larger, artifact-owned blocks and replacing or deleting the stale bulk-plan path.

What the profile teaches:
- Yes: make successful prepared hits cheaper and larger first. Prepared execution is active enough that wrapper, run-contract, BlockMemory, copy-loop, and backend layers are now one of the clearest runtime costs.
- Yes: runtime boundaries must become block-owned exits, leases, or schedules. This is co-equal with prepared-hit simplification and scalar promotion.
- Yes: active-tail/direct-safe fallback must be promoted or given narrow handoff tokens. Its share is high enough that ignoring it leaves scalar pressure in place.
- Yes: collapse scalar cached execution by improving prepared coverage, successor continuity, and fallback token shape. Do not reframe this as interpreter polish.
- Yes: make successful hits source-handle/artifact owned. Hits should enter through cached execution-block/prepared-source/successor handles and run packed payloads, not reconstruct span/member/source/contract state.
- Yes: keep default prepared payload coverage under correctness gates while making it more block-owned and less wrapper-owned.
- No: more DirectMemory/register suffix import variants are not the next target unless they delete a measured hot fallback. The latest suffix fusions are complete enough to move on to artifact ownership and successor continuity.
- No: broad static publication, startup/import sharding, Rayon worker polish, generic PPU polish, and active-tail cursor micro-tuning are not the next target while `execute_arm7tdmi_instruction_budget` remains dominant.

Do not spend the next sessions on startup/import sharding, DirectMemory naming, more DirectMemory/register suffix stitching, scheduler/Rayon polish, frontend polish, or active-tail cursor micro-tuning unless a fresh runtime profile shows CPU prepared execution has stopped dominating or the change directly removes scalar fallback cost, runtime-boundary service, prepared-run body cost, source recovery, or fallback handoff work.

Also do not add a generic mixed-span foreground loop that only replays register/direct/block/control entries from an inline array. That shape passed unit tests but regressed active 2-GBA smoke by lowering span compression and raising old-path instructions. Mixed execution only deserves to land when it owns a genuinely fused payload, stronger successor facts, or another measured reduction in foreground work.

Do not split BlockMemory foreground runs into more wrapper-only routes. Completed routes helped only when they removed generic dispatch; the next BlockMemory win needs static-lane correctness, a cached/packed prepared block contract, or less backend body/runtime-boundary work.

Do not add small Thumb copy-loop sidecars as standalone fixes. The previous copy-loop route, packed facts, and counted PC-advance work are complete enough that copy loops should now be treated as one member of the larger fused-block/artifact-owned payload problem. Reopen copy-loop-specific work only when the profile shows a concrete copy-loop body or when it is part of a broader prepared block that owns loop, timing, writeback, footprint, successor, and fence facts.

Do not solve repeated DirectMemory runtime-guard failures by broadly reopening or broadly suppressing runtime-guarded trusted successors. Active 2 Games in 1 smoke showed that keeping non-poll DirectMemory successors suppressed reduced `thumb:087FF564` guard attempts but ended on a blank `cpu-no-instruction-progress` state. The durable fix needs a narrow successor/fence token for the copy body or poll-loop shape, not a coarse suppression rule.

Do not prune all generic read+write memory-effect imports as a shortcut for the `thumb:087FF564` byte-copy body. That path still reached the stale DirectMemory shape through straight-line import eligibility and did not improve active smoke. The copy-loop/import decision must be made at the backend-owned block-payload level where the route, guard, and successor facts are explicit.

## Completed Baseline

Treat these as guardrails, not active priorities:
- Foreground prepared imports and shared-image COW/clone/drop are no longer the main issue.
- Cached prepared-source trust and span-head slot pages helped. Broad prepared-source lookup/recording is still visible and is now a prepared-hit tax, but the old sparse lookup problem is no longer the whole story.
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
- Default prepared execution now admits the hash-exact static register/block-memory/control entry subset while keeping bulk-memory plans diagnostic-only.
- Unprofitable scalar-sized prepared static singletons are now suppressed immediately in the real lookup/foreground path, so hot silent Thumb lookup can fall through without constructing a foreground prepared run for known losing one-to-three-op fragments.
- Hot baseline summary-shape refinement now admits compact straight-line optimizable shapes up to 12 instructions, allowing runtime refinement to publish budget-starved baseline prepared packages for block-memory-sized hot spans without broadening startup static publication.
- Runtime-safe active-tail loops now recheck the current cursor for a prepared entry instead of treating it as a pre-known miss at loop entry, so entries published by live refinement can intercept carried old-path tails before another direct-safe instruction retires.
- Runtime-suppressed prepared lookup misses now use source-less suppression-bit checks on the hot `RecordMissOnly`/silent paths, preserving detailed suppression-source decoding only for diagnostics that explicitly record runtime-suppressed misses.
- Static register-only members revalidate current PC/mode/source and pass the 2 Games in 1 frame-240 canary.
- Static block-memory foreground routes now fail closed on stale source/mode/member identity across generic chains, route-owned Thumb store/load-multiple chains, copy-pair chains, and loop routes. The static block-memory-only 2 Games in 1 frame-240 canary reaches visible progress without the prior unmapped access.
- Adjacent DirectMemory/register suffix startup imports can fuse split seeded blocks into one larger DirectMemory prepared entry when the suffix is straight-line and register-only.
- Adjacent terminal DirectMemory/register suffix imports can fuse the register body into the DirectMemory payload while importing the terminal branch as the fused entry's dynamic exit contract. This preserved the 2 Games in 1 frame-240 hash and improved prepared compression.
- Foreground DirectMemory, BlockMemory, Control, RegisterOrSpan, and Span hits now bypass the generic foreground execution-block enum wrapper in the default hot path. The generic foreground run-contract remains test-only compatibility scaffolding.
- RegisterOrSpan foreground register payloads now use a trusted first-entry helper after current source admission, avoiding a duplicate first-entry PC/mode validation for that proven route.
- DirectMemory, BlockMemory, and Control foreground execution run contracts retain copied execution payloads and leases at runtime without also carrying arena payload handles; the handles remain test-only introspection. BlockMemory chain routes read entries from the copied fixed-size payload instead of reopening the payload arena per entry.
- DirectMemory foreground execution-block payloads now also copy the inner direct-memory effect payload used by the composed backend and poll-tail route, so successful DirectMemory hits and poll-tail continuations no longer reopen that payload arena after admission.
- DirectMemory poll-tail run contracts now carry only the proven poll-tail source plus its runtime lease; immutable backend fields stay source-owned instead of being duplicated into another foreground run-contract layer.
- DirectMemory poll-tail lookup diagnostics now distinguish compare-head and terminal-head miss reasons and are scoped to recorded active-tail misses. `ExecutionBlockMissing` head suppression can reopen for DirectMemory poll-tail lookup, and current 2 Games in 1 evidence shows the remaining hot startup misses are source-missing until refinement publishes the seeded hot heads.
- RegisterOrSpan execution-block payloads now use fixed-size copied entry arrays, and foreground register run contracts read entries from the copied payload instead of reopening the payload arena per entry.
- Span foreground run contracts now copy their span payload at admission, so span route selection, member cursor iteration, and successor-source recovery read the admitted payload instead of reopening the span payload arena during execution.
- Startup bulk-memory plans are quarantined out of `prepared-static-all` because `prepared-static-bulk-plans-only` produced a wrong frame-240 hash from tiny copy payloads. Keep that lane diagnostic until bulk plans own stronger source/fence/timing facts or are deleted.
- A broad attempt to extend trusted first-entry admission to every BlockMemory chain route failed the 2 Games in 1 20s 4-GBA compare canary with prepared ending on a solid white frame while disabled reached visible progress. Keep current BlockMemory chain entry guards unless a narrower route-owned token proves the exact entry/source/register-file condition for that chain shape.
- A narrow attempt to carry a DirectMemory poll-tail artifact back to the loop head after a taken tail branch also failed the 2 Games in 1 4-GBA frame canary, ending prepared execution on a solid green-ish frame while disabled reached the expected title path. Keep poll-tail artifacts tail-only; loop-head admission needs an entry-owned fused poll block/source with stronger runtime-boundary and timing facts.
- A narrow attempt to make DirectMemory poll-loop entry flush immediately after time-varying VCOUNT/DISPSTAT head loads also failed the 2 Games in 1 4-GBA frame canary. Prepared and disabled both reached visible progress, but hashes diverged (`0x1FD365412FE4CC45` vs `0x9E06B125A2607B6D`). Do not treat an IO-read flush as sufficient poll-loop ownership; the durable block must own the head load, compare, branch exit, timing/fetch state, and loop successor together.

## Immediate Work

1. Make successful foreground prepared hits cheaper and larger per decision.

Prepared execution is active in default mode, and the updated profile directly shows prepared foreground dispatch, run-contract dispatch, static BlockMemory dispatch, single-register copy-loop route dispatch, and copy-loop backend body cost. The next win should remove wrapper/body/setup/exit work from successful prepared runs or fuse more guest work into one prepared decision.

Acceptance:
- Prepared foreground decisions retire more guest instructions per decision on active smoke.
- Successful prepared runs use cached payload/route/lease/fence facts instead of rebuilding adapters or rechecking generic route shape.
- Span/member/effect-contract dispatch disappears from successful prepared hits when the entry can be represented as an execution-block artifact.
- Hot static BlockMemory/copy-loop paths execute through packed block payloads with fewer foreground function layers.
- BlockMemory chain guard removal must be route-specific. Do not skip first-entry chain validation just because foreground current-source admission happened; direct-safe and generic chain shapes need stronger carried facts than the loop-specific helpers.
- Runtime-budget failure remains a cheap miss/fallback, not a partial prepared success with expensive cleanup.
- Foreground execution still does not allocate, import, analyze, lower, mutate shared prepared images, or grow arenas.

2. Turn runtime boundaries into block split points, leases, or schedules.

Runtime quiet/exact-boundary service remains one of the largest visible costs. Bigger prepared blocks and promoted fallback bodies should carry boundary facts and return only at owned exits or scheduled fences.

Acceptance:
- Hardware-visible events are explicit exits or scheduled fences in block data.
- Stable blocks do not rediscover the same boundary facts while running or after every short backend run.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- Prepared bodies batch cycles across proven quiet windows instead of immediately returning to exact-boundary service.
- Runtime quiet/exact-boundary cost per retired guest instruction falls as prepared hit size and successor continuity rise.

3. Promote remaining active-tail/direct-safe fallback bodies into prepared execution blocks or narrow fallback tokens.

Active-tail/direct-safe fallback is again a top runtime cost. Treat it as missing prepared coverage or weak prepared handoff, and prefer changes that also reduce scalar cached execution or source lookup. Do not add a broader active-tail probe lane, cursor-polish pass, or generic fallback cache unless it deletes the hot fallback path for a stable body.

Acceptance:
- Hot active-tail/direct-safe PCs are classified as prepared-block candidates, real fence/lease constraints, static-lane blockers, or scalar-only edge cases.
- Stable fallback bodies get execution-block entries with cached route, fetch/timing, footprint, successor, and fence facts.
- Successful prepared hits do not re-run active-tail proof, instruction-source lookup, span-head recovery, direct-safe plan proof, or contract construction.
- Fallback handoff carries narrow facts/successor tokens instead of repeatedly copying fat active-tail cursor/state descriptors.
- Active-tail/direct-safe share falls on active smoke without increasing prepared source lookup cost.

4. Collapse scalar cached execution pressure into prepared blocks or source-handle continuations.

Scalar cached instruction execution remains a co-equal blocker under the instruction-budget parent. Do not make the interpreter prettier; use it to identify why prepared coverage, successor continuity, or fallback token shape is insufficient.

Acceptance:
- Hot cached decoded-source/hint execution sites are classified as unsupported fences, missing prepared blocks, avoidable prepared-hit misses, or weak successor handoff.
- Repeated scalar execution of stable ROM ranges feeds prepared block publication or cached prepared successor continuity.
- Standard cached execution avoids constructing generic active-tail/source state when only decoded/fetch facts are needed.
- Scalar old-path instructions per frame fall on active smoke.
- Any scalar fast fallback token carries narrow fetch/timing/source facts and does not allocate or grow arenas.

5. Make successful foreground prepared hits source-handle/artifact owned.

Prepared source lookup and source recovery remain visible after the suppressed-miss counter path stopped being a top profile item. The useful win is deleting a source lookup, span-head reopen, payload-handle patch, or source-to-contract adapter from a hot success path. Do not add another foreground probe lane.

Acceptance:
- Successful prepared hits enter from a cached execution-block handle, prepared source handle, or cached successor handle without reopening address/mode source lookup.
- The prepared source cache carries source/member/payload/successor data far enough that hit execution does not reconstruct an entry source from tables.
- Lookup-hit and lookup-miss recording are out of the hot success path or reduced to cheap counters/bits that do not require source recovery.
- Entry-source lookup/span-head recovery is a miss/fallback concern, not successful-hit work.
- Zero handles resolve to dummy no-op prepared artifacts so hot-path code can keep ZII semantics without null branching.

6. Grow default prepared payload coverage without broad unsafe publication.

Default prepared execution now has meaningful payload coverage again through the static register/block-memory/control subset that passed the 2 Games in 1 frame-240 canary. The next performance path must grow coverage through active-tail promotion, block-owned dynamic/no-static payloads, or proven static subsets without reopening stale bulk plans or any route that lacks source/fence ownership.

Acceptance:
- Default prepared-vs-disabled correctness stays hash-exact on 2 Games in 1 frame-240 while new payload coverage is added.
- New default payloads are admitted only when their source/PC/mode/generation/fence facts are owned by the payload or a trusted successor token.
- Explicit static lanes remain diagnostics until their canaries pass; default does not consume unsafe bulk-memory plans.
- Prepared payload bytes and prepared retired instructions stay nonzero in the default correctness lane.
- Any additional default static admission requires explicit targeted canaries to pass first.

7. Widen explicit static-lane canaries only when they unblock default admission.

The static register-only and static block-memory-only diagnostic lanes now have current-source guards that pass the first 2 Games in 1 frame-240 checks. Static-control-only is currently vacuous on this ROM because no control entries are selected, and mixed static-all is hash-exact only after excluding bulk-memory plans. This removes the known block-memory stale-route blocker, but broader static admission is still not proven. The next correctness work is to verify any new default-admission candidate under hash-exact canaries before admitting it.

Acceptance:
- Static-control-only remains visible-progress and hash-matching where it selects no control entries; future ROMs with selected control entries must pass before control publication is trusted.
- Combined register+block-memory+control static subsets reach visible progress and hash match before any default static publication uses those routes; bulk plans are not part of that combined lane.
- Packed/direct-safe static routes keep validating current PC/mode/source/member identity before executing.
- Dynamic exits, writeback, footprint, DMA/audio/runtime fences, and successor facts remain payload-owned or fail closed.
- Startup bulk-memory plans stay diagnostic-only until they produce a hash-exact canary or are replaced by block-owned prepared payloads.
- Fixes preserve ZII semantics; zero handles resolve to dummy no-op artifacts rather than null-style branching.

8. Publish general fused execution blocks with successors, leases, and fences.

Execution blocks should own:
- entry PC/mode/generation/proof-domain key.
- instruction count, static cycle envelope, first fetch plan, and minimum lease.
- backend route and packed payload handle.
- register masks, memory footprint, invalidation facts, and device/event fences.
- exit kind, static exit PC, dynamic-exit descriptors, and cached successor handles.
- fallback conditions for guard/lease/fence failure.

Effect blocks, span members, and contracts may remain import-time intermediates. They are not the foreground execution artifact.

9. Move remaining run-contract allocation and adapter work out of the foreground path.

BlockMemory allocation is no longer the top profile symptom, but any foreground allocation or contract-list construction in prepared execution still violates the architecture. Treat this as a cleanup task when it is observed in the active profile or blocks a fused payload.

Acceptance:
- Successful prepared hits do not allocate vectors, grow arenas, or build per-hit contract lists.
- Any multi-entry contract data is imported into packed immutable payload storage or represented by ZII handles to no-op defaults.
- Existing route-owned backends keep their correctness checks and DMA/audio/runtime fences.
- Improvements are kept only when they remove allocation, generic per-entry backend selection, contract construction, or runtime-window reopening from active smoke.

10. Build fused DirectMemory poll blocks only as complete blocks.

DirectMemory poll-tail lookup is now visible enough to solve when the implementation is a complete block. Consume load/cmp/back-branch as one backend-owned prepared block with cached loop-back or explicit exit, or carry already-proven source artifacts through a successful hit.

Acceptance:
- Repeated DirectMemory load/cmp/back-branch shapes become PC-keyed prepared blocks with loop-back or explicit dynamic exits.
- Head and tail are consumed by one backend-owned unit; foreground does not rediscover poll-tail sources on every hit.
- Runtime-budget failure is a cheap miss/fallback, not a prepared success.
- DirectMemory poll-tail lookup/run, direct poll-loop start, and active-tail/direct-safe share fall on the active smoke.

Do not solve this by broadly admitting tiny dynamic-exit Register entries, adding compare/branch tail sidecars, or lowering the DirectMemory self-loop continuation reserve. The next larger poll-loop win needs a fused prepared unit with correct leases/exits, not smaller fragments.

11. Raise the profitability floor and delete losing shapes.

Acceptance:
- Diagnostics report prepared instructions retired per foreground prepared decision.
- One-to-three-instruction prepared runs are fused, rejected, or routed to scalar fallback.
- Active-tail/direct-safe instructions per frame fall on the active smoke.
- Any new foreground probe deletes or replaces an older hot probe.

## Non-Goals

Do not spend standalone sessions on:
- Re-enabling unsafe static routes, especially startup bulk-memory plans, before explicit canaries pass.
- More DirectMemory bridge cleanup unless it removes hot-path work.
- More DirectMemory poll-tail lookup cleanup unless it fuses head and tail into one prepared block.
- More span-head/source cache cleanup unless it deletes successful-hit source recovery, table reopening, lookup recording, or source-to-contract work.
- More suppressed-miss counter/source decoding cleanup unless a fresh profile shows it has become hot again.
- More poll-tail proof or min-budget cleanup unless it is part of a fused head+tail prepared poll block.
- Carrying DirectMemory poll-tail artifacts back to the loop head as a successor token. That shortcut is too coarse; the head must be entered through an entry-owned fused poll block/source, not a tail continuation.
- Splitting DirectMemory poll-loop entry at the time-varying IO head load and returning through `runtime_flush_after_read` as the main correctness mechanism. The 2 Games in 1 canary showed that this preserves visible progress but not frame hash equality; poll-loop correctness needs one route-owned fused block with explicit timing and exit facts.
- More BlockMemory route wrappers for already-routed copy/store loops unless the profile shows a new shape and the change removes generic dispatch, per-hit contract work, or backend body work.
- Broad BlockMemory first-entry guard elision. The 2 Games in 1 20s 4-GBA compare canary proved that carrying the foreground current-source guard into every generic/direct-safe chain backend is too coarse: prepared reached `EndedOnSolidWhiteFrame` with final hash `0x9069F142270E7D45` while disabled reached `VisibleProgress` with `0x9E06B125A2607B6D`.
- More copy-loop sidecars that are not cached as part of the prepared block artifact.
- PPU scanline/object polish from this plan unless a fresh profile shows CPU prepared execution is no longer dominant or the PPU work is directly tied to prepared CPU block fences/DMA scheduling.
- More one-off import variants that do not produce fused blocks.
- Explicit static-lane expansion that does not move a lane toward hash-exact visible progress.
- Making active-tail/direct-safe prettier.
- Adding another foreground probe lane.
- Counter-only work without a deletion or fusion target.
- Scheduler/Rayon polish while prepared execution is structurally wasting CPU.
- Startup/import/static-package polish without a fresh profile showing startup dominance.
- Startup/import/Rayon sharding while `execute_arm7tdmi_instruction_budget` remains the dominant runtime parent.
- Host JIT/codegen before fused interpreted blocks prove the model.

## Measurement Gate

Keep a CPU-performance change only when correctness gates hold and at least one durable performance metric moves.

Correctness gates:
- default prepared-vs-disabled correctness remains hash-exact on the 2 Games in 1 canary.
- explicit static lanes that feed default publication reach visible progress and hash match before being admitted.

Performance metrics:
- wall-clock speed improves.
- active-tail/direct-safe share falls on the post-boot runtime profile.
- scalar cached execution share falls on the post-boot runtime profile.
- prepared payload bytes and prepared instructions retired rise in the default correctness lane without visual regressions.
- prepared source lookup/recovery cost falls on the post-boot runtime profile.
- prepared run-contract/body cost per retired instruction falls.
- prepared instructions retired per prepared foreground decision rises.
- span/member/effect-contract dispatch disappears from successful prepared hits.
- scalar old-path instructions per frame fall.
- runtime quiet/exact-boundary service per retired guest instruction falls.
- foreground prepared-image mutation/allocation remains zero.

Startup/import time alone does not justify prepared-runtime changes in this phase. The current target is lower post-boot GBA execution cost per retired guest instruction.

Profiles and smoke captures are evidence, not architecture. If a prepared path does not move execution toward fused blocks that beat scalar, delete or disable it.
