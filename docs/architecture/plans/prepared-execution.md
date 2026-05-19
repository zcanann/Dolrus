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

Remove these from future work queues unless a profile proves they regressed:

- Direct-memory read execution no longer clones register snapshots to prove ordinary register-only loads.
- Terminal branch probing no longer takes broad register snapshots for reject paths that can be gated or collapsed.
- Staged bulk memory planning no longer collects temporary handle vectors in the hot preparation path.
- Startup analysis now fans out the obvious ARM/Thumb outer phases with Rayon, and linked-machine static import publication starts parallelizing with two or more machines instead of waiting for eight.
- Static prepared payload materialization no longer borrows the whole `GbaMachine`; it uses a narrow source over immutable ROM bytes and static bulk-memory plans, removing the old `GbaMachine: !Sync` blocker.
- Linked machines now build static prepared payload imports once from the source machine before publishing them to each machine, instead of rebuilding identical static payloads independently.
- Startup-analysis prepared-entry batches now flow through linked-session publication as real shard batches instead of being flattened into one `Once<...>` payload-build item.
- Static prepared payload finishing now uses page/mode bucket ordering plus linear page-group merge instead of one global stable sort over all register and block-memory payload imports.
- Static prepared payload materialization now splits each prepared-entry batch into page/mode-sized payload-build shards before constructing payload import vectors.
- Boot-smoke/runtime diagnostics now report startup prepared-entry batch count, payload-build shard count, payload import batch count, and payload build/import elapsed time.
- Linked-session static prepared payload publication now imports nested payload-build output through machine shard iterators instead of first flattening to one process-wide payload-import vector.
- Prepared payload-build output now carries compact import-batch summaries so publication stats and machine import reservation use shard metadata instead of recounting payload batches at the linked-session boundary.
- Prepared payload import summaries now also carry ARM/Thumb payload distribution plus instruction-address and page-index ranges for profile attribution and future shard-aware publication decisions.
- Boot-smoke/runtime startup static-import diagnostics now surface prepared payload ARM/Thumb distribution plus instruction-address and page-index ranges next to payload build/import timing.
- Linked-session static prepared payload publication now schedules the machine source's page/mode payload-entry shards directly, so one large startup prepared-entry batch can feed many Rayon jobs.
- Prepared payload import summaries now expose total/register/block payload counts, and batch-capacity reservation uses those summaries instead of hand-recounting payload families and page reserves.
- Page/mode payload-entry shards now finish through an ordered single-shard payload-import path, avoiding the generic absolute-page rebucketing pass when shard order already proves one page and one execution mode.
- Machine payload import now materializes pages per payload batch just before staging, removing the separate batch-wide page materialization pass before import.
- Linked-session static prepared payload publication now preserves payload-build shard outputs in bounded import batch groups instead of collapsing every shard result into one publication group.
- Machine payload batch-group import now walks groups explicitly after one merged capacity reservation, and stale source helpers that returned flat payload batch vectors have been removed.
- Runtime prepared-entry publication batches now filter raw worker outputs through the globally merged/deduped import selection, preserving shard boundaries without re-publishing duplicate or lower-priority entries.
- Refined prepared-publication handoff now clones only prepared-entry shard batches instead of the full merged flat prepared-entry audit vectors.
- Static prepared payload finishing now skips unpaged tail sorts when those tail shards are already ordered by instruction address.
- Prepared payload-entry shards now carry their page/mode or unpaged proof-domain layout into payload construction, and local order regressions split before the builder takes the ordered-shard path.
- Static prepared payload import staging now caches register/block merge keys when payloads are staged, avoiding repeated key reconstruction while importing staged payload ranges.
- Machine import now stages prepared payload batch groups as one unit, staging all page-backed payloads before unpaged tails and avoiding per-shard scratch resets inside a group.
- Prepared payload batch groups now cache their page-group count at construction so every linked machine can reserve staging metadata without re-walking the grouped shard outputs.
- Prepared payload import batches now cache their compact summary metadata at construction, so linked-session grouping and machine reserve paths reuse shard counts/ranges instead of rescanning payload vectors.
- Machine payload import now materializes page storage at the page-group staging boundary, removing the separate grouped-import page walk before staging while keeping all page-backed payloads ahead of unpaged tails.
- Linked-session prepared payload grouping now drops empty shard windows before machine import while carrying total build-shard counts and merged import summaries separately.
- Linked-session machine import now passes the already-merged prepared payload summary into each machine, avoiding per-machine summary recomputation across shared batch groups.
- Removed the stale flat prepared-payload batch import API from the GBA machine path; publication now uses single-batch import or shard-preserving batch groups.
- Removed the stale non-summary prepared-payload batch-group import wrapper; grouped machine import now requires cached summary metadata at the call boundary.
- Removed the test-only flat prepared-payload batch reserve helper and updated coverage to assert summary reservation plus lazy page materialization during batch-group staging.
- Active-tail runtime-safe execution now carries the prepared entry found while capping a run before the next prepared PC, avoiding an immediate duplicate prepared-entry lookup when the loop advances or returns a carried cursor.
- Scalar-to-prepared foreground handoff now records the prepared entry found before flushing batched scalar cycles instead of re-running the same prepared-entry lookup after the flush.
- Prepared static runtime feedback pages are now lazy. Static import materializes run/payload pages, while reject/success/cycle-floor feedback pages stay machine-local and allocate only when runtime feedback is recorded.
- Linked-session prepared payload publication now imports the static prepared image into the first machine, then installs that imported image into sibling machines instead of repeating full staging/import for every linked GBA.

## Hot-Path Rules

- No prepared imports from foreground instruction stepping.
- No analysis, lowering, sorting, dedup, formatting, heap allocation, or arena growth in successful prepared execution.
- No clone-on-write mutation of prepared images during execution.
- No `Arc::make_mut` or shared prepared-table mutation in `GbaMachine` execution.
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
- Linked-session startup now builds and imports one static prepared image, then installs cloned copies into sibling machines. The pending ownership target is one `Arc`-backed immutable static prepared image for matching ROM/static bytes, with runtime feedback and invalidation state remaining machine-local.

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

## Priority Order

1. Finish shared static prepared-image ownership.

Startup is intended to be stupidly parallelizable, but the latest boot profiles showed a deeper issue: linked machines were all materializing the same immutable prepared payload universe. The current implementation imports the static prepared image into one machine and installs cloned images into sibling machines, with runtime feedback pages kept lazy and machine-local.

That removes repeated staging/import algorithm work from the normal multi-GBA path. It is not the final ownership model because sibling machines still receive cloned storage instead of sharing a single immutable table.

Tasks:
- Split the imported static prepared image owner from the mutable execution table owner so machines can read an immutable static image through shared ownership.
- Convert `GbaMachineArm7tdmiImportedStaticPreparedImage` from clone/install into an `Arc`-backed shared static prepared image for identical ROM/static bytes.
- Keep machine-local runtime feedback, late refinement state, invalidation, and any writable/generated-region state outside the shared image.
- Add ROM/static-generation identity checks before sharing a prepared image, so late or mismatched participants attach only when their immutable bytes and generation match.
- Preserve ZII handles without clone-on-write: foreground execution must read shared static prepared data and mutate only machine-local feedback/state.
- Run one fresh boot profile after the ownership split to confirm prepared import cost has moved away from per-machine staging/import and to identify any remaining payload construction hotspot.

Acceptance:
- static fact, summary, prepared-entry, and import phases preserve shard identity across phase boundaries.
- linked machines no longer run full static prepared payload staging/import independently for the same ROM/static image.
- matching linked machines share one immutable static prepared image rather than cloned image storage.
- runtime feedback pages remain lazy and machine-local.
- static prepared payload publication does not enter as a single `Once<...>` batch for real ROM startup.
- payload import finishing does not perform one global stable sort over all register and block-memory payload imports.
- Rayon work appears as useful worker time, not mostly coordinator/wait time.

2. Make prepared dispatch cheap.

Prepared execution should be selected by lookup, guarded once, and retired under one lease. Span execution should trust published adjacent fallthrough handles while still respecting descriptor limits, scheduler deadlines, invalidation, and fallback conditions.

Acceptance:
- prepared span entry replaces repeated per-member current-PC guard/probe work.
- average prepared instructions per foreground decision rises.
- active-tail/direct-safe CPU share falls.
- runtime quiet queries and exact-boundary services fall.

3. Make prepared storage boring.

Prepared image storage should be coarse, pre-reserved, and immutable after publication. Static ROM prepared images should be shareable across same-ROM machines; machine-owned state should hold mutable runtime feedback, invalidation/refinement state, and writable-region prepared artifacts. Imports may grow storage at publication/import boundaries; steady-state execution must not.

Acceptance:
- batch imports reserve block, payload, key, handle, and page storage before insertion.
- payload families are consolidated by access pattern rather than historical accident.
- static ROM payloads and execution-block descriptors can be read through shared immutable ownership.
- mutable runtime feedback is not stored inside the shared image.
- arena/vector growth disappears from steady-state execution profiles.

4. Grow serial prepared spans.

Use compact span descriptors over contiguous prepared handles. Contiguity is a cache/layout win; contracts and footprints decide safety. Start serial, keep deterministic commit machine-owned, and use one lease for profitable prefixes.

Acceptance:
- spans retire multiple prepared handles per entry decision.
- old-path instruction count falls.
- runtime-window service cost falls because prepared run size rises.

5. Lower hot contracts into bulk backends.

Once entry/span overhead is cheap enough, use already-published contracts to run boring kernels:
- fill/memset.
- copy/memcpy.
- table init.
- direct safe RAM/ROM load/store sequences.
- legal BIOS/SWI equivalents when fully modeled.
- SIMD only when data is contiguous and lane-shaped.

Acceptance:
- backend choice uses published plans/contracts only.
- payload bytes rise together with wall-time improvement or old-path reduction.
- backend execution does not perform proof or analysis by looking backward into instruction facts.

6. Add parallel spans only after serial spans are profitable.

Parallel execution requires footprint/barrier proofs, deterministic machine-owned commit, and chunk sizes large enough to beat scheduling overhead.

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
- runtime quiet queries per frame fall.
- exact-boundary service cost falls.
- foreground prepared imports remain zero.
- foreground prepared-image COW/clone/drop remains zero.
- steady-state arena/vector growth disappears.

Use fresh profiles and smoke runs as evidence. Do not encode profile snapshots in this plan.
