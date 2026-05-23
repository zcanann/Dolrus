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
- Active-tail direct-safe/register run capping now scans the trusted two-op cursor horizon for prepared entries, so fallback spans do not run across a prepared PC that is already visible from carried cursor state.
- Active-tail prepared-entry run capping now probes the trusted successor instruction address/mode directly instead of materializing successor tail cursors just to ask the prepared table for a hit.
- Trusted common-visible-ROM active-tail cursor consumption now advances from a carried one-op continuation directly, keeping the old block-store consume path as a debug mirror while avoiding per-instruction slab/header validation on ROM fallback lanes that already carry the successor.
- Prepared Thumb store-multiple block-memory publication and execution now accept low-register STMIA shapes where the base register is also stored, moving a direct-safe-supported block-transfer shape into prepared static ownership.
- Prepared ARM load-multiple block-memory publication and execution now accept no-writeback base-in-list LDM shapes, matching the direct-safe rule while keeping writeback/skip-writeback ambiguity out of prepared ownership.
- Prepared-static lookup diagnostics now count activation misses by reason, including non-static PCs, runtime-suppressed entries, missing execution blocks, and empty prepared entries, so the next profile can choose coverage work from measured miss causes.
- Runtime-safe active-tail execution now checks for a prepared entry at the carried cursor before loading effect-run metadata, so an immediate prepared handoff avoids fallback-lane setup.
- Scalar-to-prepared foreground handoff now records the prepared entry found before flushing batched scalar cycles instead of re-running the same prepared-entry lookup after the flush.
- Prepared static runtime feedback pages are now lazy. Static import materializes run/payload pages, while reject/success/cycle-floor feedback pages stay machine-local and allocate only when runtime feedback is recorded.
- Linked-session prepared payload publication now imports the static prepared image into the first machine, then installs that imported image into sibling machines instead of repeating full staging/import for every linked GBA.
- Linked-session prepared payload publication now shares one `Arc`-owned immutable static prepared image across all linked machines, including the source machine; machine-local runtime feedback and staging state remain outside the shared image.
- Shared static prepared images now carry visible-ROM byte identity plus executable-region generation metadata; mismatched linked machines reject the shared image and fall back to normal per-machine import.
- Page-backed static register payloads now reuse the execution block's prepared payload handle instead of maintaining a duplicate register-payload handle page table, removing one page family from startup import staging and shared static images.
- Page-backed static direct-memory payloads now reuse the execution block's prepared direct-memory payload handle instead of maintaining duplicate direct-memory payload handle pages.
- Page-backed static block-memory entries and memory payloads now also stage through the execution block's prepared memory entry and payload handle, removing the remaining block-memory entry and memory-payload page families from startup import staging and shared static images.
- Machine static prepared payload import now walks prepared import slices directly in page/key order, bypassing the old production scratch vector staging pass and leaving page-backed payload handles attached as they are materialized.
- Shared-ROM conservative block commits no longer record legacy static prepared run metadata after a shared static prepared image is installed, avoiding foreground clone-on-write materialization of the shared image during normal execution.
- Linked-session startup now builds the shared static prepared image directly from prepared payload batch groups and consumes the temporary image table into the shared `Arc`, instead of importing into a source machine and exporting/cloning the populated table as the normal path.
- GBA machines now cache static prepared image identity when cartridge ROM media is loaded or replaced, so shared-image build/install checks no longer rescan visible ROM bytes on the publication path.
- Runtime cached ROM load plans now carry static prepared image identity metadata, and linked-session repeated ROM loads pass that identity through the program loader into each machine instead of making each layer rediscover the same visible-ROM fingerprint.
- Startup analysis now stores prepared-entry shard batches as shared immutable `Arc<[Batch]>` data, so refined/publication handoff can keep shard boundaries without deep-cloning nested prepared-entry vectors.
- Shared static prepared image freeze now trims staging spare capacity from execution-block and static payload arenas before wrapping the image in `Arc`.
- Startup bulk-memory plan import batches now store their shard list as shared immutable `Arc<[Batch]>` data, so cloned publication/refinement handoff objects do not deep-clone nested plan-import vectors.
- The production GBA machine API no longer exposes a clone-export path for synthesizing imported static prepared images from mutable table storage; shared static images are built through the consuming temporary-table path and installed by `Arc`.
- Linked-session static prepared payload publication now builds a machine-local imported image when a target rejects the shared image identity, instead of importing source-built payload batches into the target's existing table and potentially materializing an installed shared image.
- Startup prepared-entry batch filtering now precomputes selected import key maps, so preserving shard batches no longer binary-searches the merged selected vectors for every raw prepared import.
- Startup prepared-entry import batches now store their flattened inspection lists as shared immutable `Arc<[Import]>` data, so cloning startup analyses or refined-analysis wrappers does not deep-clone the flat prepared-entry vectors.
- Machine prepared payload batch groups now finalize their owned payload batch list into a boxed slice at construction, so startup publication does not carry spare vector capacity through immutable handoff containers.
- Linked-session static prepared payload publication now freezes its outer payload batch-group list into a boxed slice after grouping, keeping the image-builder handoff immutable and capacity-free.
- Startup prepared-entry shard batches now freeze their per-batch register and block-memory import lists into boxed slices after filtering, so `Arc<[Batch]>` publication handoff stores immutable, capacity-free shard payloads.
- Startup bulk-memory plan import batches now freeze each non-empty shard into a boxed slice before storing it in the shared `Arc<[Shard]>` handoff, matching the prepared-entry shard shape.
- Parallel startup instruction-fact workers now freeze each worker fact vector into a boxed slice before coordinator merge, so the range-output handoff no longer carries spare vector capacity.
- Parallel startup instruction-fact output batches now also freeze the outer worker-output list into a boxed slice before coordinator merge, making the full fact-output handoff capacity-free.
- Startup prepared-entry raw worker-output lists now freeze into boxed slices before merge/filter, so the prepared-import selection boundary no longer carries spare outer vector capacity.
- Startup prepared-entry raw worker outputs now freeze their per-worker register and block-memory vectors before merge/filter; mutable collection is confined to a local builder.
- Startup prepared-entry raw-output selection and first-emission batch filtering now freeze their intermediate lists into boxed slices before publication storage takes shared ownership.
- Startup-analysis ordered-survivor drains now freeze their survivor lists at the shared helper boundary, so prepared-import and bulk-plan collection do not carry spare `Vec` capacity into publication handoffs.
- Startup bulk-memory plan import collection now uses straight-line per-block eligibility checks and a hoisted bulk-plan table borrow instead of wrapping every block in a temporary closure.
- Startup bulk-memory plan import finalization now also freezes the outer worker-output list before building the shared `Arc<[Shard]>` batch handoff.
- Shared-ROM conservative block commits now have regression coverage proving they can decode/cache metadata after a shared static prepared image is installed without materializing the image into local clone-on-write storage.
- Published shared static prepared images now freeze their top-level run key, execution-block handle, and run-page lists into boxed slices, so immutable `Arc` images do not carry staging vector spare capacity.
- Static prepared image publication now shrinks execution-block and payload arenas/key lists to live length before wrapping the shared image, and the common arena reserve helper now actually guarantees requested minimum capacity.
- Static bulk-memory plan imports now shrink machine-local plan keys, handles, arena storage, and page vectors after publication so dense-plan prepared storage does not retain staging slack.
- Linked-session payload-entry shard chunk discovery now carries its shard count with the chunk list, avoiding a separate coordinator recount before parallel payload-build publication.
- Linked-session payload-entry shard chunk discovery now freezes each shard chunk and the outer chunk list into boxed slices before parallel or serial payload-build consumption.
- Owned runtime prepared-publication imports now carry the shared prepared-entry shard `Arc` directly, removing the stale wrapper that only forwarded shard batches.
- Linked-session prepared-entry batch collections now freeze their filtered outer shard list into a boxed slice before shared-image publication, so the handoff keeps counts without carrying `Vec` spare capacity.
- Prepared span-member budget gates now use the published span descriptor layout and direct-memory payload handle instead of reloading memory payload descriptors for each fallthrough member.
- Prepared static execution spans now own sixteen inline members, letting serial fallthrough runs retire more adjacent prepared handles under one foreground decision.
- Prepared span-run helper paths now borrow the widened span contract instead of repeatedly copying the inline member descriptor through each per-member helper.
- Prepared execution block span accessors and span-member cursors now borrow the widened inline span, avoiding extra full-span copies during descriptor construction and prepared span dispatch.
- Foreground prepared span execution now borrows the span run contract through the after-entry-guard executor instead of copying the widened contract into the dispatch function.
- Widened prepared execution spans and span run contracts are no longer `Copy`, making future full-span copies explicit instead of silent by-value dispatch regressions.
- Prepared execution spans now cache their descriptor as members are accepted, so span run contract construction no longer rescans the widened inline member list.
- Prepared-static dispatch lookup now treats a dummy execution-block handle as an immediate miss, avoiding extra dummy block/payload reads before recording the same miss outcome.
- Active-tail prepared-static lookup now calls the address/mode lookup directly instead of constructing and unpacking a temporary standard execution source.
- Current-execution prepared-static lookup now also calls the address/mode lookup directly, deleting the stale standard-source unpacking wrapper from the dispatch path.
- Prepared static entry current-source validation now compares live PC/mode directly, avoiding temporary standard-source construction during repeated span member guards.
- Prepared static entry sources now carry their looked-up op count, avoiding follow-on execution-block/payload rereads for entry counters after dispatch has already selected a prepared handle.
- Prepared static entry contracts now store static instruction address and execution mode directly instead of carrying a standard-execution-source wrapper through prepared dispatch metadata.
- Prepared execution image entries now carry compact descriptor instruction count and exit facts instead of embedding a full prepared-block descriptor in every span member run contract.
- Prepared execution block descriptor structs have been removed, leaving production prepared dispatch with only the exit kind it still reads.
- Prepared runtime-window leases now carry only cycle budget in production; diagnostic stop-kind/generation metadata and the stop-kind classifier are test-only.
- Removed the stale decode-cache dead-code allowance; the cache type now checks cleanly without suppressing unused prepared/standard decode fields.
- Prepared static span member run-contract field accessors now borrow the contract instead of copying the whole per-member dispatch contract for repeated backend reads.
- Prepared dense bulk span member/accumulator accessors now borrow their fixed-slot structures instead of copying the whole dense span accumulator for simple state reads.
- Prepared dense bulk span accumulators now borrow stored member contracts from their fixed slots during flush instead of copying each full per-member contract out of the accumulator.
- Static bulk copy execution now uses the shared cursor-based copy timing helper, deleting the duplicate inline timing loop and keeping direct and dense-span bulk copy paths on one timing contract.
- Static bulk-memory run-contract shape checks and dispatch now borrow the fill/copy enum instead of copying it for classification or backend selection.
- Static bulk fill/copy backend execution and timing now borrow concrete run contracts through the timing and commit helpers instead of taking another by-value contract at backend entry.
- Startup prepared-entry import merge now moves the deduped scratch storage directly into boxed flat import slices, avoiding a duplicate post-merge vector copy/drop boundary before publication filtering.
- Prepared span-member field accessors now borrow the widened member, keeping repeated dispatch reads from copying the rich per-member payload descriptor.
- Startup prepared-entry and bulk-memory import shard lists now combine with pre-sized outer vectors, and bulk-memory plan batches avoid an extra outer boxed-slice handoff before final shared publication storage.
- Thumb-special prepared block-memory imports now collect copy-pair and block-transfer candidates in one shared range/seed pass, removing the duplicated Thumb range walk before global prepared-import merge/dedup.
- Legacy executable-effect run recording now refuses to mutate static prepared storage while a shared static prepared image is installed, closing another foreground/conservative path to shared-image materialization.
- Prepared register-payload execution now delays cloning the machine register file until the first op has passed timing and cycle-budget checks, so first-op rejects and malformed declines do not copy speculative state.
- Prepared composed/opcode direct-memory execution now also delays speculative register-file clones until after opcode-shape and first-op budget guards, avoiding register snapshots for early direct-memory rejects.
- Prepared Thumb copy-pair block-memory execution now delays its speculative register-file clone until the first pair is ready to commit register/PC updates, so proof and cycle-budget rejects avoid another foreground snapshot.
- Static prepared payload construction now consumes already-filled fixed register-op arrays and reuses direct-memory ROM opcode reads for fallback register-op classification, reducing duplicate copy/read work in the startup payload builder.
- Linked-session static payload publication now builds import batch groups directly from page/mode payload-build shard chunks, avoiding the production `Vec<Option<payload imports>>` handoff and second grouping scan before image construction.
- The stale machine API for directly importing static prepared payload batch groups into mutable table storage has been removed; normal publication now goes through imported image construction and `Arc` installation.
- The raw prepared payload import/build helpers on `GbaMachine` are now test-only, keeping production static publication on the shared-image builder/install path instead of exposing direct mutable table imports.
- Linked-session bulk-memory plan publication now computes the non-empty plan batch list and import count once, then passes that shard/count metadata to each machine instead of making every machine recollect and recount identical plan batches.
- Bulk-memory plan publication now carries a compact import summary with page-reserve metadata, so linked sessions compute static bulk-plan page materialization once and each machine consumes that summary before recording plans.
- Repeated-ROM linked startup now overlaps cached startup analysis with threaded machine construction, so the global analysis/load-plan path no longer serially blocks per-machine ROM load setup.
- Startup prepared-entry shard filtering now queries the already-sorted merged import slices directly instead of building temporary hash maps for every finalized import-batch collection.
- Cached startup analysis can now build from the already-loaded ROM plan cache entry, avoiding repeated path metadata/cache-key work and ensuring repeated-ROM startup analysis matches the exact immutable load plan used by machines.
- Linked-session all-machine startup configuration now walks the machine vector directly instead of performing repeated indexed lookups for diagnostics, counters, and shared ROM cache installation.
- Static prepared register and direct-memory payload builders now use a trusted fixed-op-array constructor after locally proving every opcode, avoiding a second validation scan for each startup payload.
- Static prepared payload-entry shard planning now streams register/block-memory shard ranges through cursors instead of allocating two temporary range vectors before merging them.
- Linked-session static payload publication now groups payload-entry shards as publication work units while they are produced, instead of flattening every shard into one global vector and then chunking it.
- Linked-session payload-entry shard grouping now consumes a streaming shard visitor, so startup publication no longer allocates a per-prepared-entry-batch shard vector before filling worker groups.
- Serial linked-session static payload publication now streams optional group outputs into final batch groups instead of allocating a temporary `Vec<Option<...>>` and filtering it afterward.
- Static payload import group construction now allocates its payload-batch vector lazily, so fully filtered-out shard groups do not reserve batch storage before returning empty.
- Machine-local fallback static payload publication now streams payload-entry shards directly into bounded payload batch groups instead of allocating boxed shard-group handoff containers before serial construction.
- Static prepared payload import builders now allocate register and block-memory payload vectors only after the first accepted payload in that family, so heavily filtered shards do not reserve both candidate-count buffers.
- Startup prepared-entry import worker builders and post-merge shard filtering now allocate register/block-memory output vectors lazily, avoiding both-family reservations for empty or one-sided analysis shards.
- Startup bulk-memory plan import ranges now allocate their output vector only after the first non-noop plan import, so no-op-heavy ranges do not reserve full effect-block-count buffers.
- Parallel Thumb-special prepared-import collection now drops empty range outputs before the global merge/filter boundary, matching the seeded special collectors.
- Startup prepared-import selection and first-emission scratch vectors now use bounded first allocations instead of reserving whole raw/selection slices on the first surviving import.
- Startup prepared-import raw-output filtering now builds compact selected-import key slices once, so worker searches do not rebuild selected keys inside every binary-search comparison.
- Thumb-special prepared-import range scanning now prefilters impossible single-register copy-pair starts before invoking the heavier copy-pair detector.
- Installed shared static prepared images now refuse legacy local reserve/import/record mutation entry points, keeping those paths from materializing clone-on-write table storage after publication.
- Startup prepared-entry import collectors now drop empty report and Thumb-special worker outputs at the producer boundary instead of carrying placeholder shards into merge/filter.
- Parallel linked-session static payload group construction now drops empty worker groups before the image-builder handoff instead of collecting `Option` placeholders.
- Linked-session static payload publication now schedules smaller payload-build shard groups, exposing more Rayon work for medium startup batches while preserving bounded image-builder imports.
- Linked-session static payload batch groups now reuse the summaries accumulated while building each group instead of rescanning payload batches at construction.
- Installed shared static prepared images no longer have a clone-on-write materialization path; accidental mutable access is now a debug assertion and normal mutation must use a fresh local table.
- Final static prepared image import now skips page-only payload batches during the unpaged-tail pass, keeping page/mode shard finalization from paying an empty second import step.
- Static payload-build worker groups now target four shard windows instead of eight, exposing parallel payload construction earlier for medium-sized startup batches.
- Startup analysis now carries bulk-memory plan publication batches next to prepared-entry import batches, and builds both publication inputs together during the import phase instead of recomputing bulk-plan imports during worker startup publication.
- Static payload-build worker groups now target two shard windows, further widening the Rayon work queue for medium startup batches while keeping each group bounded.
- Startup and refined startup analyses are no longer `Clone`; publication and cache paths must move or `Arc` the analysis instead of accidentally deep-cloning the prepared graph.
- Parallel static payload-build group collection now uses indexed per-group `Option` outputs and a simple serial flatten, avoiding Rayon `filter_map` list-collector scaffolding in the startup payload-build island.
- Startup static-import diagnostics now split payload import timing into shared image build and shared image install time, making the serial valley after payload-build visible without another full profiler pass.
- Static block-memory payload imports now carry their bulk-memory plan handle from parallel payload construction into shared-image construction, removing per-payload bulk-plan lookups from the serial image builder.
- Static prepared payload import APIs no longer accept stale bulk-plan resolver callbacks; the shared-image importer now consumes carried payload metadata directly.
- Dense block-memory payload construction now resolves the static bulk-plan handle once and reuses the plan for layout refinement, noop filtering, and the carried import handle.
- Shared static image construction now consumes owned payload batch groups, so the final serial image builder can release each temporary shard group immediately after replaying it into the immutable table.
- Static image table import now consumes each owned payload batch group internally while preserving the page-backed-before-unpaged ordering required by the final table layout.
- Startup prepared-entry raw output merge now computes register and block-memory counts in one coordinator pass before reserving merge scratch storage.
- Startup prepared-entry shard filtering now searches selected import slices from a per-raw-shard moving cursor, while resetting on local order regressions to preserve correctness.
- Parallel startup instruction-fact merge now appends owned boxed worker slices into scratch storage directly instead of replaying each fact through per-item push loops.
- Ordered page/mode static payload shards now derive compact summaries from their proven shard layout plus first/last entries, avoiding a full per-payload summary scan after payload construction.
- Startup analysis now moves audit summaries out of completed flow-graph build reports instead of cloning them after the summary/import stages have consumed report references.
- Serial Thumb-special prepared-import collection now preserves per-range/per-seed-chunk output shards instead of flattening the serial path into one global block-memory import batch.
- Startup prepared-publication views now borrow bulk-memory plan import batches directly from startup analysis, matching prepared-entry batch borrowing and avoiding an owned shared-handoff clone in the startup publication path.
- Startup bulk-memory plan import collection now drops empty range outputs at the producer boundary instead of emitting placeholder vectors for the publication wrapper to filter later.
- Linked-session static payload publication now filters prepared-entry import batches and accumulates publication stats in one coordinator pass before payload-build scheduling.
- Startup prepared-entry raw outputs now carry register/block-memory import counts with the worker-output handoff, so the merge boundary no longer performs a separate count-only scan before appending and filtering.
- Parallel startup instruction-fact merge now reserves scratch storage from the scheduled work-range capacity instead of scanning every completed worker output only to count facts before appending them.
- Parallel startup instruction-fact worker outputs now carry their own reserve capacity metadata, removing the separate coordinator capacity pass before collection.
- Startup instruction-fact range capacity now computes ARM and Thumb reserve targets in one scheduled-range pass shared by serial and parallel collection paths.
- Parallel static payload-build publication now schedules one prepared-entry shard per Rayon job, while serial fallback still keeps bounded two-shard import groups.
- Live linked-session worker startup now defers machine-stepper worker construction until after startup static imports publish, so boot analysis/publication no longer runs alongside idle stepping infrastructure.
- Static prepared image import now uses the payload group summary to skip the unpaged-tail scan entirely for page-only groups.
- Static prepared image import now uses the payload group summary to skip the page-group scan entirely for unpaged-only groups.
- Startup bulk-memory plan import batches now carry their cached import summary into publication, so boot static publication does not rebuild and sort the same bulk-plan page summary at the session boundary.
- Parallel-eligible static payload publication now reuses already discovered low-count payload-entry shards for serial construction instead of rediscovering the same shards after deciding not to fan out.
- Startup bulk-memory plan import workers now freeze each non-empty range output into boxed slices at the producer boundary instead of carrying spare inner vector capacity to final publication wrapping.
- Startup prepared-entry raw output builders now reject empty shard outputs at ingestion, so merge/filter stages consume non-empty worker shards without repeated defensive empty checks.
- Parallel static payload-build scheduling now uses one flat prepared-entry shard queue instead of wrapping each single Rayon work item in a boxed shard slice.
- Runtime startup static publication now imports bulk-memory plans into the source machine first, then overlaps sibling bulk-plan imports with shared static image construction before installing the prepared image.
- Shared static image construction now accepts prepared image identity as data, so the image-builder stage no longer borrows a full `GbaMachine` just to label the immutable image.
- Startup static publication now overlaps target bulk-plan import and shared static image construction through Rayon instead of spawning a dedicated scoped OS thread.
- Startup static publication now starts sibling bulk-plan imports while the source payload-build and shared-image branch runs, extending the boot-stage overlap window before image install.
- Repeated-ROM linked startup now overlaps machine construction and cached startup analysis through Rayon instead of spawning a short-lived scoped OS thread.
- Linked-session machine slot loading now uses ordered Rayon collection instead of spawning one scoped OS thread per GBA during startup construction.
- Shared static prepared image construction now uses exact publication-summary reservations, including unpaged lookup counts, so the serial image-build boundary does less allocator growth and trim work.
- Exact-reserved shared static prepared image construction now owns the production freeze path and the old final shrink/export pass has been removed.
- Parallel static payload-build jobs now regroup completed shard outputs into bounded import groups before shared-image construction, preserving shard-level work scheduling while reducing final image-builder handoff units.
- Parallel static payload shard regrouping now builds final import groups and merged summaries in one coordinator pass, removing the temporary optional-group collection and second flatten/summary walk.
- Startup prepared-entry filtering now resolves selected raw worker imports per raw output in parallel, and large first-emission finalization uses parallel first-owner slots before deterministic per-output batch emission.
- Startup prepared-entry global merge now parallel-sorts large register and block-memory import scratch sets before the deterministic dedup pass, using more CPU at the unavoidable selected-import ABI boundary.
- Bulk-plan-only static publication now imports plan batches across all linked machines through the parallel machine importer instead of serially importing the source before fanning out targets.
- Static payload-build shard discovery now enumerates prepared-entry batches in parallel while preserving deterministic batch order before the per-shard payload-build stage.
- Static payload-build workers now consume shard chunks and emit bounded import groups directly, removing the temporary `Vec<Option<payload imports>>` output queue and separate regroup pass before image construction.
- Thumb-special prepared-entry collection now returns counted raw-output batches directly, so the main prepared-import combine boundary keeps shard metadata with the shard data instead of receiving a plain vector and recounting it.
- Parallel static payload-build chunks now allocate their payload-batch vectors only after the first accepted shard, so fully filtered chunks do not reserve worker-local batch storage before being dropped.
- Empty parallel static payload-build chunks now return no batch-group object at all, leaving the coordinator to flatten only accepted worker groups.
- Startup prepared-entry filtering now drops raw worker selections that contain no globally selected imports before the serial first-emission pass.
- Common ZII arena storage now keeps generation metadata and arena values in separate packed vectors while preserving dummy-handle no-op behavior.
- The stale `&GbaMachine` borrowed static prepared-image builder wrapper has been removed; image construction now goes through the identity-data entry point.
- Startup instruction-fact collection now appends ARM and Thumb worker output batches into scratch in parallel, reducing the serial copy boundary before audit graph construction.
- Startup analysis now overlaps ARM/Thumb bundle-stat collection with prepared-entry and bulk-plan import generation, removing a serial stats spacer after summary-bundle construction.
- Linked-session boot runtime configuration now installs shared ROM caches and execution flags in one all-machine pass instead of four separate startup sweeps.
- Parallel prepared-entry import collection now uses indexed optional worker outputs with deterministic serial flattening instead of Rayon `filter_map` collectors at two startup import boundaries.
- Static prepared table mutation guards now use assertive no-shared-image naming instead of the old materialization wording, matching the no clone-on-write shared-image architecture.
- ARM and Thumb prepared-entry report collectors now return counted raw-output batches directly instead of plain output vectors that are wrapped and recounted at the report-combine boundary.
- Parallel bulk-memory plan import collection now uses the same indexed optional worker-output shape before flattening into publication batches.
- Production startup bulk-memory plan publication now consumes producer-filtered non-empty batches directly; the empty-batch filtering constructor is test-only.
- Parallel Thumb-special prepared-import collection now uses indexed optional range/seed outputs before the final deterministic flatten.
- Parallel prepared-entry raw-output selection now keeps indexed optional worker results before deterministic flattening into first-owner emission.
- Startup bulk-memory plan publication batches now filter empty outer batches in place instead of allocating a replacement vector at the final handoff.
- Startup bulk-memory plan batch filtering now builds the non-empty batch list and import reserve summary in one coordinator pass before linked-session or machine publication.
- Repeated-ROM linked startup now feeds machine-slot loading from one shared load request over a Rayon range, avoiding the exact request-vector build plus constructor clone/pad pass.
- Linked-session machine-slot construction now splits parallel load results directly into machine/report vectors instead of allocating an intermediate loaded-slot vector after Rayon joins.
- Sparse linked-session machine construction now pads optional load requests through the Rayon index range instead of cloning into a temporary padded request vector before loading.
- Startup bulk-memory plan import ranges now avoid reserving the whole effect-block range after the first surviving plan import, keeping sparse/no-op-heavy ranges small.
- Startup prepared-entry import worker builders now cap first-allocation capacity for sparse ranges instead of reserving the whole block range on the first accepted import.
- Machine prepared-payload import builders now use the same bounded first-allocation policy, so sparse or filtered payload shards do not reserve their full input shard size before image construction.
- Parallel static payload-entry shard discovery now collects directly into the shard queue instead of producing nested per-entry-batch vectors and serially counting/flattening them before payload build.
- Startup optional worker-output survivor collection now drains deterministic optional outputs in one shared startup-analysis utility instead of each prepared-entry, Thumb-special, and bulk-plan import collector owning a local flatten helper.
- Boot-smoke/runtime startup build diagnostics now split the old audit bucket into range planning, instruction fact collection, and flow graph build timing while preserving the aggregate audit timer.
- Single-slice and iterator bulk-memory plan import wrappers are now test-only; production static bulk-plan publication stays on the summary-aware batch-slice path.
- Whole-vector static prepared payload source builders and their page-bucketing/order helpers are now test-only; production payload publication uses shard visitors/builders that preserve prepared-entry boundaries.
- Parallel static payload-entry shard discovery now fills chunk-local shard queues through the visitor API instead of building one whole-vector shard list per prepared-entry batch.
- The stale whole-vector static payload-entry shard helper has been deleted; tests now exercise the visitor shard path directly.
- Unused linked-session convenience wrappers for direct static bulk-plan import and no-stats prepared-payload publication have been removed, leaving the summary/stats publication path as the exposed route.
- The unused linked-session no-summary and payload-only static prepared publication wrappers have been removed, and the old summary-rescanning prepared payload batch-group constructor is test-only.
- Linked-session parallel payload-build group collection now drains optional worker groups through an explicitly named ordered-present helper, while serial grouping keeps optional batch state local to the builder.
- The bulk-memory plan summary helper that returns non-empty batch slices plus a summary is now crate-visible only; external publication stays on the compact summary API.
- Startup-analysis optional worker-output collection now uses an ordered-survivor helper name at every prepared-entry, Thumb-special, and bulk-plan call site.
- Startup-analysis optional worker-output drains now receive frozen boxed optional-output slices, and the serial bulk-plan path returns its optional single batch directly instead of routing through a temporary vector.
- Boot-smoke startup timing output now uses explicit prepared-execution phase labels for range planning, instruction facts, flow graph build, summary publication, prepared import selection, shared image build, shared image install, and total payload publication.
- Linked-session startup now records constructor phase timing for ROM/load-plan cache lookup, machine construction, startup-analysis cache load/build, runtime configuration, frame-slot setup, and worker spawn, and boot-smoke prints those labels beside prepared-execution timing.
- Startup static-import diagnostics now split bulk-memory plan import timing from payload build, shared image build, shared image install, and total payload publication timing.
- Linked-session static payload publication now uses ordered-survivor naming for optional payload batch-group drains, matching the startup-analysis coordinator language.
- Static payload-build scheduling now carries payload-entry shard chunks directly into Rayon workers instead of flattening all discovered shards into one vector and rechunking before payload construction.
- Startup prepared package selection now feeds actual static publication inputs when full raw publication exceeds the entry budget, while preserving selected register, memory, and control entry counts in diagnostics.
- Boot-smoke supports `prepared-no-static` and `compare-no-static` A/B lanes, allowing prepared-capable step collection to run with startup static prepared publication disabled for isolating publication regressions from active-tail/runtime-batching regressions.
- Diagnostic-mode prepared control-entry declines no longer poison runtime suppression feedback.
- Generic read-only load runtime quiet proofs have been removed. Loads are not assumed eventless merely because the opcode is read-only; memory-read acceleration must come through explicit prepared/direct-memory guards.
- 2 Games in 1 now reaches `VisibleProgress` in both `compare-no-static` and full prepared-publication compare smokes, and 007 remains status-matched in prepared compare.
- Startup prepared-entry raw optional-output constructors now consume frozen boxed optional-output slices, keeping the parallel worker-output handoff capacity-free before raw-output counting.
- Startup instruction-fact output batches now enter the coordinator as a frozen boxed outer slice and carry ARM/Thumb batch counts for bounded split vectors before parallel append.
- Startup prepared-entry serial raw-output constructors now also consume frozen boxed output slices, so serial and parallel import collection share the same capacity-free counting boundary.
- Prepared static entry source and run-contract readers now borrow the contract for address, mode, cycle, validation, timing, exit, and run-step helpers instead of consuming a copied contract for every backend read.
- Prepared static runtime feedback helpers now borrow entry contracts through reject/success/cycle-floor recording, including span and memory-backend wrapper paths, instead of consuming copied dispatch contracts.
- Prepared execution-image entries and span-member run contracts now expose borrowed entry-contract/image-entry readers, so span validation and feedback paths no longer need by-value accessors just to inspect embedded dispatch metadata.
- Prepared bulk runtime/static run-contract and fill/copy payload readers now borrow their embedded contracts and payloads, leaving owned copies explicit only where new bulk run contracts store combined proof state.
- Prepared serial bulk-memory commit now borrows its lowered member payload through surface selection, vector-lane checks, fallback, lane execution, and payload readers instead of copying the same lowered payload through every helper.
- Prepared runtime-window leases now expose borrowed readers through lease checks and span run contracts, with owned copies left explicit only where cursor/run state stores the active lease.
- Prepared bulk instruction timing and static bulk timing-run readers now borrow timing records while returning the copied timing facts needed for active-tail and dense-span bulk loops.
- Removed the stale test-only prepared execution-block descriptor scaffold and fallback-condition plumbing; prepared image entries now expose only the production exit-validation facts they still need.
- Removed the test-only prepared image-entry constructor wrapper that hid descriptor instruction-count selection; tests now call the same constructor shape used by production publication.
- Startup prepared-entry raw-output selection now advances selected-import cursors on misses as well as hits, avoiding repeated suffix searches for rejected imports while preserving deterministic shard filtering.
- Startup flow-graph blocks now retain the last memory-effect address collected from instruction facts, so prepared register-suffix import can skip re-decoding most generic-memory blocks just to rediscover the suffix boundary.
- Startup flow-graph block-start collection now pushes newly marked block starts immediately and sorts the compact slot list, avoiding the old second full marker scan before block construction.
- Startup flow-graph marker scratch now resets through a reusable default-length `ScratchVec` helper instead of manually pushing one marker per instruction.
- Startup flow-graph routine-candidate collection now uses the same mark-and-push shape as block-start collection, and the audit builder no longer performs a redundant whole-scratch reset before phase-local resets.
- Startup prepared-entry raw-output selection now freezes selected register and block-memory lists into boxed slices before the first-emission pass, so the coordinator handoff no longer carries per-output `Vec` spare capacity.
- Startup prepared-entry and bulk-plan ARM/Thumb combine helpers now pass through the non-empty boxed output side directly, avoiding a fresh join vector for sparse one-sided startup shard collections.
- Startup prepared-entry raw-output selection now carries only selected import indices, letting first-emission filtering read canonical merged imports by index instead of copying full import structs through the selection handoff.
- Startup prepared-entry raw-output selections now store those indices as boxed `usize` slices directly, removing the last one-field wrapper structs from the selection handoff.
- Active block-cache lookup now returns cached `ArenaHandle` values directly, with dummy handles representing cached misses, removing a nested `Option<Option<ArenaHandle>>` state from the active-tail block lookup lane.
- Active-tail cursor advancement now reports explicit `Untrusted`, `BlockEnd`, or `Cursor` outcomes instead of returning nested `Option<Option<Cursor>>` states.
- Runtime deadline boundary cache lookups now report explicit `Uncached`, `NoBoundary`, or `Boundary` entries instead of leaking nested `Option<Option<...>>` state into exact-boundary and quiet-window runtime paths.
- Direct-safe ARM/Thumb block-transfer span execution now borrows proven block-transfer plans through effect/proof/execute helpers instead of copying those richer plan payloads across the hot active-tail dispatch path.
- Direct-safe ARM/Thumb block-transfer store plans now carry proven per-transfer store surfaces, so execution no longer re-derives the same direct-safe store surface for every stored word after proof.
- Direct-safe Thumb block-transfer proof now checks current execution and decodes the cursor once before trying decoded transfer shapes, deleting the stale per-shape cursor proof wrappers from the hot active-tail path.
- Runtime/headless diagnostics now split committed direct-safe ARM and Thumb block-transfer instruction and byte counts from generic direct-safe instruction volume, so the next foreground profile can measure the exact block-transfer compression gap against prepared block payloads.
- Prepared ARM and Thumb block-transfer store backends now carry the store surfaces accepted by their runtime guards into execution, so prepared store execution does not ask the memory map to rediscover the same surfaces.
- Block-transfer fixed proof/surface arrays now live in `arm7tdmi_block_transfer_surface_set`, replacing the stale load-proof-only module name after store surfaces became part of the carried contract.
- Active-tail prepared bulk-memory execution now uses an explicit helper for fallback, fill, and copy run attempts instead of collapsing nested optional run-contract/execution states with `transpose().flatten()`.
- Direct-safe executable span run setup now borrows the current span for count/source/accessor reads instead of copying the whole span payload, keeping richer block-transfer plans from being silently copied in the hot cursor-span path.
- Single-memory direct-safe block-memory plan execution now borrows proven plans through active-tail and cached-instruction executors, and block-memory plan accessors now borrow the plan payload instead of copying it through cursor-span execution.
- Direct-safe cursor span steps now borrow the current executable item while preparing each op and move preproved successor plans out of consumed steps, avoiding extra copies of nested successor payloads in the hot span loop.
- Active-tail direct-safe successor preproof now carries only one future successor instead of a nested terminal successor chain, cutting the deepest speculative proof/copy tier from the hot cursor-span fallback lane while prepared-static coverage remains the long-term target.
- Direct-safe load/store proof freshness checks now borrow proof payloads, and ARM/Thumb block-transfer plans expose cached load proofs by reference so hot transfer execution/currentness checks stop copying proof facts per word.
- Safe-IO span plan accessors now borrow their plan payloads for span eligibility, effect, memory-kind, and runtime-service checks instead of copying the plan structs for simple queries.
- Isolated single-instruction Thumb shift-immediate blocks can now publish as prepared register imports, with a BL-continuation guard so call payload halfwords are not imported as fake isolated shifts.
- Lossy capped startup prepared-entry publication has been removed. Over-budget startup analyses now publish no partial static prepared payload instead of memory entries detached from their register producers.
- Live refinement publication is disabled when startup static publication was skipped, preventing a small refined partial graph from reintroducing invalid mid-run prepared transitions.
- Startup prepared-entry package diagnostics now carry global package candidates through the final merge and run a deterministic instruction-budgeted selector over the complete candidate set, with dependency-incomplete memory packages and over-budget packages counted separately.
- Startup prepared-entry raw outputs now preserve package-owned import slices through compact per-output descriptors, and startup analysis stores the budget-selected package batches separately from final publication shards.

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

The latest real-client profile keeps the queue out of startup. Startup prepared-entry selection diagnostics, sparse combine, capacity-free handoff cleanup, and capped static publication are completed or retired work unless split boot timing proves a regression. The current critical path is foreground execution: active-tail/direct-safe work is still acting like the primary engine.

Fresh 2 Games in 1 profile signal:

- prepared share is still only about 4.6% of retired ARM7TDMI instructions.
- prepared spans are effectively one-entry dispatches: about 41k span runs for about 41k instructions, average 1.00 instruction/span.
- hot prepared activation misses are dominated by runtime suppression around `thumb:080001A0`, `thumb:080001A2`, and `thumb:080001A4`.
- the same hot loop remains visible as direct-safe Thumb block-transfer work, especially `thumb:080001A0`.
- startup/refinement publication is no longer the immediate failure: full and refined static imports publish large images, but foreground prepared contracts do not yet displace the fallback lane.

Prefer work that turns the hot active-tail/direct-safe lanes into dependency-complete prepared artifacts before collecting another broad profile. The 2 Games in 1 regression proved that publishing only a sampled subset of prepared entries is unsafe: memory effects must be published with their register producers, exit facts, and scheduler lease boundaries as one coherent package.

1. Stop runtime suppression from hiding the hot prepared-loop opportunity.

Runtime suppression is currently the highest-volume prepared activation miss. Before adding broad new backends, identify whether the hot `080001A0/A2/A4` suppression comes from unsupported prepared members, cycle-budget floors, runtime-flushing prepared steps, or an entry selection mismatch. Fix the source rather than raising thresholds blindly.

Acceptance:
- boot-smoke diagnostics can point from a suppressed hot PC back to the reject/suppress source.
- the hot `thumb:080001A0` path either executes as a prepared contract or is deliberately not published as a prepared entry.
- runtime suppression stops being the top prepared activation miss for 2 Games in 1, or the remaining suppression is tied to a documented hardware guard that must stay.

2. Harden selected prepared package publication into true prepared block packages.

The first selected package publication path is now enabled and boot-smoke-safe for the current 2 Games and 007 checks, but it is still not the target shape. Prepared blocks need to carry the register producers, memory effects, exit contract, and guard/lease data needed to execute a hot range under one coherent contract.

Over-budget ROMs may publish selected work, but selection must stay package-shaped. Do not regress back to sampling unrelated individual entries just because the selected path has a green smoke.

Do not select packages from final `RuntimeGbaEffectGraphPreparedEntryImportBatches::batches()`: those are filtered publication shards after global merge/dedup, not package units. Package-owned import slices must survive from extraction through the selection boundary before any final publication-shard regrouping happens.

Current selected package batches preserve register, memory, and control publication counts and can feed startup publication, but they are not yet complete prepared block packages. The next package step is to make package ownership durable through execution: local producers, memory effects, terminal/control facts, invalidation facts, and lease limits should be consumed as one prepared artifact rather than as adjacent entries that the foreground still probes one at a time.

Acceptance:
- a prepared package cannot publish a memory write without the local register ops that compute its address/value.
- over-budget publication uses package selection or skips publication; it never samples unrelated individual entries.
- package selection keeps feeding actual static publication inputs without falling back to flat entry sampling.
- package diagnostics keep exposing skipped dependency and budget counts, selected package instruction counts, and rejected package cost.
- 2 Games in 1 keeps `VisibleProgress` parity with single-instruction compare while prepared payload coverage and average span length rise above the current one-op dispatch state.

3. Move hot direct-safe block-transfer work onto prepared contracts.

The latest profile still spends heavily in active-tail/direct-safe execution, direct-safe cursor spans, and direct-safe Thumb block transfer. If the same ROM/static facts already prove the transfer shape, the runtime path should execute it through published prepared contracts or a prepared bulk backend instead of proving and consuming it through active-tail cursor state.

Acceptance:
- prepared publication can represent the hot block-transfer contract needed by the foreground path.
- foreground execution chooses the prepared contract/backend by lookup and guard, without re-proving from decoded instruction facts.
- direct-safe Thumb block-transfer CPU, direct-safe cursor-span CPU, and copy-adjacent samples fall in the next profile.

4. Make prepared spans displace active-tail cursor spans.

Prepared-static span execution exists, but active-tail cursor-span execution is still the workhorse. Focus on package/span entry coverage, guard cost, reject reasons, and span length before adding new startup preparation features.

Acceptance:
- prepared-static miss and reject reasons identify the highest-volume reason spans do not run.
- average prepared span instruction count rises.
- repeated cursor continuation, active-tail metadata lookup, current-PC/source guard work, and runtime-window service cost fall.

5. Amortize runtime-window and boundary servicing under prepared leases.

The profile still shows runtime quiet-window and exact-boundary service as meaningful secondary costs. These should fall as prepared blocks/spans get larger, but if they remain hot, treat the problem as lease granularity rather than scheduler micro-polish.

Acceptance:
- runtime quiet queries per frame fall with larger prepared leases.
- exact-boundary service cost falls or is explained by hardware events that must remain visible.
- no new foreground scheduler probe lane is added without deleting an older lane.

6. Keep refinement sampling proportional.

Effect-graph refinement sample recording is visible in the profile. Sampling is useful for choosing future prepared packages, but it must not become a permanent per-instruction tax when startup/refinement publication is disabled or when the active package queue is already known.

Acceptance:
- refinement sampling is off when no publication path can consume it.
- sample recording is batched or counted by run where possible, not one tiny record per hot instruction.
- counters still identify prepared coverage gaps before broad profile runs.

7. Keep boot work regression-only.

Do not spend standalone sessions on selected raw-output filtering, sparse combine helpers, coordinator wrapper removal, or startup phase cosmetics unless split startup timing regresses or a fresh profile puts those names back above foreground execution.

Acceptance:
- boot cleanup is limited to deleting stale wrappers or preserving shard-native publication shape when already touching that area.
- startup diagnostics remain good enough to catch regressions, but they do not drive the next task while runtime execution dominates.

## Priority Order

1. Harden over-budget prepared publication around dependency-complete packages.

The old capped publication path was unsafe because it sampled individual prepared entries. The replacement now publishes selected work, but it must keep converging on coherent prepared packages: register producers, memory effects, exit facts, and lease constraints travel together.

Acceptance:
- no package publishes a consumer without its required local producers.
- package selection is deterministic and budgeted by package cost/benefit, not flat entry count alone.
- over-budget ROMs keep publishing useful prepared work without regressing 2 Games in 1's fade/progress or 007's boot path.

2. Make prepared dispatch displace active-tail/direct-safe execution.

Prepared execution should be selected by lookup, guarded once, and retired under one lease. Span execution should trust published adjacent fallthrough handles while still respecting descriptor limits, scheduler deadlines, invalidation, and fallback conditions.

Acceptance:
- prepared span entry replaces repeated per-member current-PC guard/probe work.
- average prepared instructions per foreground decision rises.
- active-tail/direct-safe CPU share falls.
- runtime quiet queries and exact-boundary services fall.
- a fresh runtime profile identifies remaining prepared miss/reject causes instead of startup import costs.

3. Turn hot direct-safe memory sequences into prepared backends.

Direct-safe and active-tail lanes are useful discovery/fallback paths, but they should not keep owning repeated hot ROM/static sequences once the prepared image has enough facts to publish a contract. Start with the hot Thumb block-transfer and direct-safe RAM/ROM load/store sequences visible in the profile.

Acceptance:
- backend choice uses published plans/contracts only.
- direct-safe proof functions fall out of the hot profile for covered sequences.
- payload bytes rise together with wall-time improvement or old-path reduction.
- backend execution does not perform proof or analysis by looking backward into instruction facts.

4. Grow serial prepared spans.

Use compact span descriptors over contiguous prepared handles. Contiguity is a cache/layout win; contracts and footprints decide safety. Start serial, keep deterministic commit machine-owned, and use one lease for profitable prefixes.

Acceptance:
- spans retire multiple prepared handles per entry decision.
- old-path instruction count falls.
- runtime-window service cost falls because prepared run size rises.

5. Make prepared storage boring.

Prepared image storage should be coarse, pre-reserved, and immutable after publication. Static ROM prepared images should be shareable across same-ROM machines; machine-owned state should hold mutable runtime feedback, invalidation/refinement state, and writable-region prepared artifacts. Imports may grow storage at publication/import boundaries; steady-state execution must not.

Acceptance:
- batch imports reserve block, payload, key, handle, and page storage before insertion.
- payload families are consolidated by access pattern rather than historical accident; remaining startup storage work should focus on payload arena insertion/layout itself, not reintroducing scratch import vectors or per-entry register, direct-memory, block-memory entry, or memory-payload handle pages.
- static ROM payloads and execution-block descriptors can be read through shared immutable ownership.
- mutable runtime feedback is not stored inside the shared image.
- arena/vector growth disappears from steady-state execution profiles.

6. Lower remaining hot contracts into bulk backends.

Once entry/span overhead is cheap enough, use already-published contracts to run broader boring kernels:
- fill/memset.
- copy/memcpy.
- table init.
- legal BIOS/SWI equivalents when fully modeled.
- SIMD only when data is contiguous and lane-shaped.

Acceptance:
- lower only contracts already proven profitable by runtime counters or profiles.
- backend work does not distract from active-tail/direct-safe displacement.

7. Add parallel spans only after serial spans are profitable.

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
