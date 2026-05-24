# Prepared Execution Plan

Status: active CPU performance recovery plan.

This is the only active execution plan under `docs/architecture/plans/`. Keep it durable: architecture intent belongs here, session detail belongs in `session_logs/`, and profile snapshots belong outside the plan.

Durable prepared-execution architecture lives in `docs/architecture/gba-effect-execution-architecture.md`.

## Target Shape

Foreground execution should be boring:

```text
pc/mode/generation
  -> prepared lookup
  -> cheap guard/lease
  -> execute prepared artifact
  -> commit or fall back
```

The fast path consumes already-published prepared artifacts. It does not analyze, import, lower, allocate, or rebuild confidence one tiny instruction at a time.

## Recently Completed

Do not requeue these unless a fresh profile proves regression. Older blow-by-blow history belongs in `session_logs/`.

- Startup/shared-image publication is no longer the main queue: same-ROM linked machines share an `Arc`-backed static image, publication preserves shard/package boundaries, capacity-free handoffs are established, and lossy capped partial publication has been removed.
- Static prepared storage is consolidated around execution-block-owned handles and ZII dummy-handle reads; foreground execution must not materialize shared images, mutate static prepared tables, or treat dummy handles as successful work.
- Prepared span dispatch now owns widened inline span descriptors, borrows contracts/readers through validation and backend paths, treats empty spans and dummy blocks as misses, and budgets from the span member that will actually run.
- The dominant single-member prepared-span case has a direct foreground route: terminal or no-successor prepared sources can execute from their source member without materializing a full inline span, while linear-successor candidates still use the full span builder.
- Static prepared package selection now spends the publication budget on dynamic/self-contained and dependency-complete memory packages before control-only packages, so memory package ownership is no longer starved by control metadata.
- Static prepared package selection distinguishes backend-owned block/dense memory from direct-memory layout packages. Block/dense packages get a bounded first claim on the memory budget, then direct-memory packages fill the hot coverage, avoiding the cold one-instruction block-entry flood that starves useful prepared execution.
- Performance-counter smoke runs now report linked-stepper utilization without enabling heavier public diagnostics: serial/parallel batch counts, machine step counts, worker dispatches, dispatch/coordinator/wait/worker timings, fastest/slowest machine timing, and machine-step imbalance are visible in the active CPU profiling mode.
- Active-tail/direct-safe bridge cleanup has already removed duplicate lookup probes, shallow successor proof churn, common span copies, and per-word block-transfer proof rederivation. Further fallback-lane work should delete or displace the lane, not polish it.
- Selected startup package work already preserves package-owned register, memory, and control slices and avoids sampled individual entries. The remaining package problem is execution ownership, not raw-output filtering.
- Four-GBA live stepping already uses machine-level threads: helper workers step machines 1..N while the coordinator steps machine 0. The open question is not whether threads exist, but whether sync windows, serial cutoffs, diagnostics, and per-machine imbalance are wasting them.
- Prepared direct-memory, register-payload, Thumb store-multiple, Thumb single-register copy, and Thumb load-multiple self-loop shapes can now repeat complete same-entry dynamic-exit iterations under the existing runtime-window lease. Do not requeue per-backend same-entry repetition for those shapes unless a fresh profile shows a regression or a missed variant.

## Boot Status

Boot/startup is no longer the primary performance mountain. Real-client four-GBA startup now builds one shared static prepared image for same-ROM machines, overlaps repeated-ROM load/setup with cached startup analysis, shares immutable prepared storage through `Arc`, keeps runtime feedback machine-local, and boots the current hard target ROM quickly even in debug.

Treat remaining boot work as bounded cleanup unless a fresh profile proves a regression. The useful boot residuals are:

- keep shard boundaries visible at coordinator handoffs; do not introduce new global vectors simply to make a Rayon island easy to collect.
- use the split boot phase timing to target cleanup instead of guessing; extend diagnostics only when a fresh profile leaves a meaningful boot stage opaque.
- clean or delete stale direct mutable import paths, scratch-only wrappers, or one-off batch scaffolding that no longer matches shared-image publication.

## Hot-Path Rules

- No prepared imports from foreground instruction stepping.
- No analysis, lowering, sorting, dedup, formatting, heap allocation, or arena growth in successful prepared execution.
- No clone-on-write mutation of prepared images during execution.
- No `Arc::make_mut` or shared prepared-table mutation in `GbaMachine` execution.
- Runtime-discovered conservative block metadata may populate decoded block caches, but it must not mutate or clone the installed shared static prepared image.
- No foreground probe lane without a deletion path for the older lane it replaces.
- Direct-safe and interpreter execution are fallbacks, not permanent peer fast paths.
- ZII remains the handle model: zero/dummy handles resolve to no-op defaults, are safe to operate on, and are not successes.

## Parallel Data Shape

Prepared analysis and publication should be structured like a wide data pipeline, not like a serial pipeline with Rayon sprinkled between global vectors.

The durable shape is:

```text
source bytes / decoded facts
  -> Vec<analysis shard>
  -> Vec<prepared shard>
  -> publish/import shards
  -> immutable prepared image + machine-local runtime feedback
```

Rules:

- Preserve natural shard boundaries as first-class data: ROM/BIOS/EWRAM ranges, ARM versus Thumb streams, page ranges, basic-block groups, and contiguous prepared-handle spans.
- Prefer `Vec<Shard>` or `Vec<Vec<T>>` over repeatedly flattening into one global `Vec<T>`. The outer vector is the scheduling unit; the inner vector is cache-local worker-owned output.
- Workers should produce local shard output, local stats, and local dedup/sort state. Avoid shared pushes, mutex-protected collectors, atomics in per-instruction loops, and global sort/dedup between every phase.
- Flatten only at a real ABI edge. If the next phase can consume shards, make it consume shards. If a final import table requires global order, merge once at publication/import boundaries.
- Carry compact shard metadata with the data: address range, instruction set, generation, page range, first/last execution address, local counts, and any proof-domain key needed by the next stage.
- Use `par_iter`, `par_iter_mut`, `into_par_iter`, or `par_chunks` across coarse shards. Nested Rayon is acceptable only when the outer shard count is too small and the inner work is large enough to amortize scheduling.
- Pre-reserve per-shard and destination capacity from counts gathered in the previous phase. Publication/import may allocate; successful foreground prepared execution must not.
- Linked-session startup now builds and imports one static prepared image, then installs one `Arc`-backed immutable static prepared image into matching linked machines. Runtime feedback and staging state remain machine-local. Sharing is guarded by visible-ROM byte identity and static executable-region generation metadata.

The Squalr-style pattern to emulate is: keep region/filter batches nested, parallelize the outer batch list, let each worker own a meaningful chunk, and flatten only for final consumption.

## Source Shape

Prepared-execution code should be shaped like the data pipeline it implements. A monolithic startup-analysis source file is architecture debt because it hides phase boundaries and makes accidental flattening look normal.

Use files and modules that map to durable phase lanes:

- startup orchestration: ROM/static-region setup, timing stats, and phase wiring only.
- range and instruction-fact collection: range partitioning, seeded windows, per-range fact shards, and instruction decoding.
- flow and summary publication: audit construction, summary bundle construction, and published-plan-set assembly.
- prepared import extraction: register entries, memory entries, Thumb special cases, bulk memory plans, sorting/dedup, and shard metadata.
- runtime publication/refinement glue: session-owned publication, cache lookup, and live refinement inputs.

Each lane should expose shard-shaped values or scratch-backed sinks. Cross-lane helpers should be temporary and explicit; if two lanes need the same helper, either move it to the lowest sensible lane module or promote it into a common prepared-execution pipeline crate.

The README should stay a map, not the architecture itself. Durable prepared-execution rules belong in architecture docs and this plan; README should point to them and keep only the short product, build, and current-status orientation.

## Next Action Items

The latest `profile.txt` re-anchors the plan around foreground execution and linked-machine utilization. Startup/refinement work is present but secondary; the hot path is still the competition between prepared spans and active-tail/direct-safe fallback, plus the question of whether four GBA machines stay busy across deterministic step windows.

Fresh profile signal:

- `execute_arm7tdmi_instruction_budget` still owns about 84.98% of the sampled client CPU.
- Four-GBA live stepping is active: `runtime_gba_linked_machine_stepper::run_machine_step_worker` is about 64.72%. The remaining question is utilization quality across step windows, not whether worker threads exist.
- `execute_runtime_safe_active_block_tail_loop` is the largest foreground lane at about 38.51%, with active-tail observed/effect block runs at about 27.80% and 25.06%.
- `try_execute_prepared_static_foreground_run` is now meaningful at about 25.74%. The prepared single-span fast path itself is hot at about 11.59%, prepared span member execution about 9.74%, and span/source materialization about 4.44%.
- Prepared block-memory execution is hot enough to be real: `execute_prepared_static_block_memory_span_member_run` is about 5.80%, and the block-memory entry contract runner is about 4.72%.
- Direct-safe fallback is still too large: cursor span execution is about 12.69%, current trusted direct-safe span steps about 8.67%, direct-safe ARM7TDMI memory plans about 4.90%, and active-tail cursor metadata remains visible.
- Runtime quiet-window and exact-boundary service remain secondary costs, with the proven-quiet service path about 6.23% and exact-boundary service around 4.12% / 3.75%.
- Startup package/import collection names are below the foreground execution lanes. Treat boot work as regression-only unless split timing proves otherwise.
- Recent same-entry loop repetition work increased prepared instruction share on the hard ROM, but the latest smoke still shows prepared block-memory payloads at zero for that ROM. The next hard-ROM win is more likely prepared span/package ownership around hot direct-memory/register PCs than another isolated block-memory loop variant.

Prefer changes that make prepared artifacts own full hot runs while preserving deterministic linked stepping. Prepared leases should be large enough to reduce per-instruction overhead, but they must still stop at link/TAS/hardware boundaries that need cross-machine synchronization.

1. Act on four-GBA stepper imbalance only when it beats prepared-execution losses.

The runtime spawns one worker per secondary machine and steps machine 0 on the coordinator, with serial fallback for tiny windows. Active performance-counter runs now expose whether real live windows are parallel, how much time dispatch/result-wait consume, and whether one machine dominates the window. Use those fields to justify scheduler/window changes, but do not let them distract from prepared artifact ownership while old-path instruction volume and one-instruction prepared spans dominate.

Acceptance:
- diagnostics report serial vs parallel step batch counts, machine counts, dispatch time, coordinator step time, worker step time, and result wait time for the active profile.
- if serial batches dominate because windows are <=256 cycles, widen only where deterministic link/TAS/hardware boundaries allow it.
- if result wait dominates, identify whether one machine is slower, whether diagnostics/refinement are primary-machine biased, or whether frame/audio publication is stalling the coordinator.
- linked stepping remains deterministic: global clock/TAS/link-visible synchronization points are preserved.

2. Make prepared block-memory packages execute as one owned artifact.

Prepared block-memory is now hot enough to optimize directly, but it must not become another special-case dispatch chain. The package should carry local register producers, memory effects, terminal/control facts, invalidation facts, timing, and lease limits as one unit.

Recent selection work proved that blindly ranking every block/dense import before direct memory is harmful: it can publish cold one-instruction block entries, produce only token payload runs, and starve hot direct-memory prepared coverage. Keep backend-owned memory selection bounded until runtime feedback or package-local profitability can prove the entries are worth a larger share.

Acceptance:
- a memory package cannot publish or execute a memory effect without the local producers that compute its address/value.
- foreground execution chooses the package by prepared lookup and guard, without re-proving from decoded instruction facts or active-tail cursor state.
- the next profile shows direct-safe cursor-span, direct-safe memory-plan, and direct-safe Thumb block-transfer samples falling for covered sequences.

3. Make prepared spans retire packages, not adjacent single entries.

Prepared span execution exists and has been made cheaper, but the profile still shows fallback spans as a peer engine. Grow the prepared decision from `lookup one entry, run one member` toward `lookup package/span, guard once, retire profitable prefix`.

Acceptance:
- average prepared instructions per foreground decision rises in diagnostics.
- span contracts carry enough descriptor data that per-member current-PC/source guard work is not repeated for every tiny member.
- active-tail cursor continuation and block-store cursor metadata samples fall because prepared spans take ownership earlier.

4. Delete fallback-lane work by handing off to prepared artifacts.

Active-tail capping and duplicate-probe cleanup are done. Do not keep spending sessions on fallback-lane proof/copy polish unless it directly removes a fallback path after prepared coverage lands.

Acceptance:
- active-tail runs stop before known prepared package/span entries without adding another probe lane.
- direct-safe proof functions disappear from hot covered sequences instead of merely becoming cheaper.
- any new foreground probe replaces an older one and is documented as a deletion path.

5. Move runtime-window and boundary service under prepared leases.

Runtime quiet-window and exact-boundary servicing should fall as prepared runs get larger. If they remain hot after package/span ownership improves, treat the issue as lease granularity, not scheduler micro-polish.

Acceptance:
- runtime quiet queries per frame fall with larger prepared leases.
- exact-boundary service cost falls or is tied to documented hardware events that must stay visible.
- no new scheduler lane is added without deleting an older lane.

6. Keep startup/refinement cleanup regression-only.

The plan should not drift back into startup polish while foreground execution dominates. Continue deleting stale wrappers when touching the area, but do not start sessions on coordinator cosmetics, sparse combine helpers, or capacity cleanup without a fresh boot regression.

Acceptance:
- startup diagnostics remain enough to catch regressions.
- package-owned shard shape is preserved when startup code changes.
- broad profiles are collected only after a foreground ownership change, not as a substitute for the next change.

## Priority Order

1. Prepared packages execute as artifacts.

Dependency-complete package ownership is the main line: producers, memory effects, exit facts, invalidation facts, timing, and lease constraints travel together from selection through foreground execution.

2. Prepared spans displace active-tail/direct-safe execution.

Prepared execution should be selected by lookup, guarded once, and retired under one lease. Fallback spans are discovery and rescue paths, not a permanent peer fast path.

3. Stepper wait/imbalance cleanup when proven material.

Machine-level workers already exist and active performance-counter runs report utilization. Touch step-window sizing or scheduler coordination only when the active profile shows serial batches, dispatch, result wait, or imbalance dominating over prepared/fallback CPU losses.

4. Hot block-memory and copy sequences lower into prepared backends.

Use already-published contracts for block-transfer, copy, fill, and table-init style kernels only when runtime counters or profiles prove the sequence is hot and dependency-complete.

5. Runtime service is amortized by prepared leases.

Quiet-window and exact-boundary costs should shrink because prepared runs are larger. Keep scheduler work tied to leases and hardware-visible events.

6. Prepared storage stays boring.

Imports may allocate and reserve at publication boundaries. Successful foreground prepared execution must not allocate, grow arenas, mutate shared static images, or clone-on-write static prepared storage.

7. Parallel spans wait until serial spans are profitable.

Parallel execution needs footprint/barrier proofs, deterministic machine-owned commit, and chunk sizes large enough to beat scheduling overhead. Do not add it while serial prepared spans still lose to fallback lanes.

## Non-Goals

Do not spend standalone sessions on:
- one more prepared special-case import.
- active-tail successor carry depth.
- prefix metadata that only helps cursor execution.
- runtime scheduler micro-polish outside block/span leases.
- cosmetic Rayon conversions that flatten back into a global vector before the next phase.
- counter-only work.
- new tiny arenas or payload-specific storage without a capacity and locality reason.

## Measurement Gate

Keep a CPU performance change only when at least one durable metric moves:
- wall-clock speed improves.
- old-path instructions per frame fall.
- active-tail/direct-safe share falls.
- four-GBA parallel step batches dominate eligible live windows, or serial windows are tied to documented deterministic boundaries.
- linked-stepper result-wait and dispatch overhead fall as a share of step time.
- runtime quiet queries per frame fall.
- exact-boundary service cost falls.
- foreground prepared imports remain zero.
- foreground prepared-image COW/clone/drop remains zero.
- steady-state arena/vector growth disappears.

Use fresh profiles and smoke runs as evidence. Do not encode profile snapshots in this plan.
