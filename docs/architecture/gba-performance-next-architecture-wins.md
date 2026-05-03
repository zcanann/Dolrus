# GBA Performance Architecture Wins

This is the active, profile-led short list for GBA performance work. It should be updated after each useful desktop or boot-smoke profile so the next session starts from current heat rather than old momentum.

## Current Profile Read

Latest desktop profile: `app-desktop`, PID 2312, supplied 2026-05-02 after the solid-row presentation/copy work. Treat this as the current four-GBA production-style profile. Use `--gba-count 1` only as an explicit isolation run when separating per-machine runtime cost from linked topology, compositor, and audio costs.

The emulator is still CPU-bound inside the live GBA path, and the last long sequence of micro-optimizations has not produced a meaningful four-GBA boot-time win. The solid-row presentation/copy trims are confirmed cleanup, not payoff. Do not keep treating sub-bucket cursor/decode/PPU copy trims as standalone wins unless they remove a whole bucket or show a measured wall-clock improvement. The next large wins need to change execution shape: fewer per-instruction cached-dispatch trips, fewer runtime-boundary service passes, and less duplicated live block/decode work across four machines running the same cartridge.

Important buckets from the latest profile:

- `GbaMachine::step_into_with_collection`: about 97.0%, and `execute_arm7tdmi_instruction_budget`: about 96.8%. The machine hot loop still dominates once the four-GBA topology is accounted for.
- `runtime_gba_session::runtime_gba_linked_machine_stepper::run_machine_step_worker`: about 73.7% total CPU. This is mostly real per-machine emulation work in the four-GBA product baseline, not just dispatch overhead.
- Cached ARM7TDMI execution is still the largest named CPU bucket: `execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint` about 38.9%, `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint` about 38.3%, and its inner closure about 28.4%.
- Runtime-boundary work is still the hottest cross-cutting tax after dispatch: `service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler` about 15.7%, `execute_runtime_safe_active_block_tail_loop` about 11.8%, `service_instruction_runtime_boundaries` about 10.8%, `service_recorded_exact_runtime_boundary_cycle` about 8.1%, `service_exact_runtime_boundary_cycle` about 7.7%, `machine_local_runtime_quiet_window` about 5.2%, and `next_non_low_power_scheduler_runtime_boundary` about 4.6%.
- Linked-session coordination remains visible but secondary to the per-machine loop: `run_linked_session_worker` about 24.8%, `GbaLinkedSession::step_into_with_machine_stepper_and_collection` about 24.6%, and `step_machines_into_outcomes` about 24.0%.
- Active-tail/register-only execution is still hot but the prior small cursor trims did not move the owner-visible boot target: runtime-safe tail loop about 11.8%, register-only active-tail run about 7.2%, Thumb run core about 3.1%, and the shared active-tail run core about 2.9%.
- Decode and cursor lookup costs are persistent: cached block decoded-instruction lookup about 4.0%, standard-source decoded-instruction peek about 3.7%, cached decoded-instruction lookup for address about 3.3%, sequential-fallthrough cursor lookup about 2.6%, active cursor lookup about 2.1%, block-store active cursor about 2.0%, slab active cursor about 2.0%, and cursor continuation about 1.4%.
- PPU visible-frame work remains a concrete middle-tier target: PPU step/capture about 6.7%, scanline capture about 6.5%, bitmap scanline output/preparation about 5.5% and 5.3%, object visibility cache about 2.4%, and object scanline caching about 2.2%.
- Thumb, block-transfer, memory, and timing helpers remain real: generic Thumb opcode execution about 9.6%, decoded Thumb block-transfer about 5.9%, block-transfer store about 3.1%, ARM block-transfer store support about 2.8%, materialized cycle counting about 2.4%, mapped store-word paths about 2.6%, and block-transfer timing correction about 1.6%.
- Several unsymbolized `vcruntime140.dll` calls remain too large to ignore: about 7.5%, 4.7%, 3.6%, 2.4%, and additional 1% buckets. `memcpy` is also visible at about 1.5%. These must be attributed before optimization.
- Live desktop uses `GbaMachineStepCollection::RuntimeEssentials`, so public performance counters should be disabled. PID 2312 still shows `GbaMachineArm7tdmiPerformanceCounters::enabled` at about 1.3% self from a hot diagnostic guard. Remove any live-mode diagnostic checks that survive through the runtime collection mode, but treat this as hygiene rather than the missing big win.
- Desktop shell and audio output are not the primary issue. The UI path is around 1-2%, and WASAPI/rodio output is not visible as a top bucket in this profile.
- Parallel/off-CPU work is worth auditing only where it removes duplicated work from the hot path. Current repeated-ROM launch builds one `GbaCartridgeRomLoadPlan`, fans out independent machine loading onto scoped workers with explicit stack headroom, shares normalized ROM bytes with `Arc`, shares immutable ROM decode pages, and shares immutable conservative ROM block metadata. Each machine still owns mutable decode/block handles, generation proofs, timing/runtime facts, and WRAM/MMIO state. That makes broader Rayon/background preprocessing an audit item, not a default next implementation target.

Latest comparable boot-smoke counter read: `Mario & Luigi - Superstar Saga`, idle, 2026-05-02, after adding Thumb load/store joined miss diagnostics, direct-safe Game Pak ROM byte loads, direct-safe signed Thumb register-offset loads, generic runtime flush source/handler splits, narrow branch runtime-proof carry, cached Thumb block-transfer load proofs, idle DMA-summary skipping, read-only memory transfer runtime-proof carry, Thumb register control-transfer proof carry, direct-safe Thumb store runtime-proof carry, direct-safe Thumb block-store runtime-proof carry, inner eventful-boundary proof service, stale-prefix proof draining, no-proof Thumb load/store shape/IO diagnostics, and WAITCNT halfword-store timing-only proof carry. The ROM byte lane converted the previous `immediate_load_byte:game_pak_wait0` direct-safe miss bucket into direct-safe execution. The signed-load slice removed the earlier `register_load_signed_byte:unsupported_operation` and `register_load_signed_halfword:unsupported_operation` buckets from the top miss list, leaving Thumb load/store misses dominated by IO halfword loads/stores and save/GPIO halfword loads. The no-proof handler split showed generic runtime flushes at 287.6k total: 277.2k no-proof, 10.4k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The branch-proof capture reached visible progress and cut generic runtime flushes to 97.6k: 84.1k no-proof, 13.5k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The Thumb block-transfer load-proof cache kept four-GBA boot-smoke behavior stable while moving direct-safe Thumb load/pop block transfers off per-word load-region reproving. The post-DMA idle-summary skip then kept four-GBA boot-smoke behavior stable with `generic_runtime=30858`, `generic_runtime_no_proof=25130`, `generic_runtime_rejected_proof=5728`, `generic_runtime_post_dma=1480`, and `direct_safe=97706`. Read-only Thumb load/store runtime-proof carry kept behavior stable and moved the same probe to `generic_runtime=24859`, `generic_runtime_no_proof=19712`, `generic_runtime_rejected_proof=5147`, `generic_runtime_post_dma=1292`, `quiet_queries=161720`, and `direct_safe=85521`; this was a proof-carry win, not a new direct-safe memory lane. The warmed read-only transfer/control capture reached 11 frames with `generic_runtime=26037`, `generic_runtime_no_proof=20181`, `generic_runtime_rejected_proof=5856`, `generic_runtime_post_dma=1472`, `quiet_queries=184096`, and no `thumb_register_operation` no-proof handler entry; remaining no-proof handlers were `thumb_load_store=17944`, `thumb_block_data_transfer=2225`, `thumb_exception=11`, and `arm_single_data_transfer=1`. Direct-safe Thumb store runtime-proof carry kept the same forced-blank visible-progress bucket and reached 13 frames with `generic_runtime=14353`, `generic_runtime_no_proof=7597`, `generic_runtime_rejected_proof=6756`, `generic_runtime_post_dma=1658`, `quiet_queries=192488`, and `direct_safe=109123`; remaining no-proof handlers were `thumb_load_store=5081`, `thumb_block_data_transfer=2504`, `thumb_exception=11`, and `arm_single_data_transfer=1`, while remaining direct-safe Thumb load/store misses were IO-region loads/stores. Direct-safe Thumb block-store runtime-proof carry kept forced-blank visible progress and reached 9 frames with `generic_runtime=9272`, `generic_runtime_no_proof=3928`, `generic_runtime_rejected_proof=5344`, `generic_runtime_post_dma=1280`, `quiet_queries=146982`, and `direct_safe=84709`; `thumb_block_data_transfer` disappeared from `no_proof_handlers`, leaving `thumb_load_store=3916`, `thumb_exception=11`, and `arm_single_data_transfer=1`. Inner eventful-boundary proof service then reached 11 frames with `generic_runtime=5395`, `generic_runtime_no_proof=4527`, `generic_runtime_rejected_proof=868`, `generic_runtime_post_dma=1476`, `quiet_queries=164158`, `proven_exact_boundary=7943`, and `direct_safe=97378`; remaining no-proof handlers were `thumb_load_store=4515`, `thumb_exception=11`, and `arm_single_data_transfer=1`. The current no-proof Thumb load/store diagnostic probe reports `generic_runtime=3354`, `generic_runtime_no_proof=3354`, `generic_runtime_rejected_proof=0`, `generic_runtime_post_dma=1462`, `quiet_queries=161134`, and no WAITCNT no-proof bucket; remaining no-proof Thumb load/store IO buckets are DMA word stores, interrupt halfword stores, and a tiny DMA halfword-load tail. Runtime-boundary pressure remains a core tax, but the largest branch no-proof source, Thumb register control-transfer no-proof source, Thumb block-transfer load/store reproving, read-only memory transfer proof gaps, direct-safe Thumb store proof gaps, WAITCNT halfword-store proof gap, rejected inner-boundary proofs, and hot idle DMA-summary construction have been removed from the active win list. `live_reconcile` remained 0 in the earlier runtime-proof captures. The single-console linked stepper still reports serial-only stepping with 0 worker dispatches in headless live-session form; keep that as a comparison probe, not the desktop default target.

Latest boot-smoke update: `captures/gba-boot-smoke-mario-luigi-2026-05-02-dma-word-store-diagnostics.json` supersedes the safe-interrupt IO proof capture for the remaining IO slice. Conservative interrupt-control halfword stores still carry runtime proofs only when the simulated IE/IF/IME write leaves no serviceable pending IRQ; writes that can enable a pending IRQ stay generic. The probe reports `generic_runtime=1486`, `generic_runtime_no_proof=1486`, `generic_runtime_rejected_proof=0`, `generic_runtime_post_dma=1086`, `quiet_queries=117918`, and no WAITCNT or interrupt-control no-proof bucket. Remaining no-proof Thumb load/store IO is still DMA word stores plus a tiny DMA halfword-load tail. The new DMA split shows the dominant shape is aligned `DMA3CNT_L/DMA3CNT_H` word stores: `no_proof_dma_effective=[dma3_count=1078,dma3_destination_low=34,dma3_source_low=31,dma3_control=8]`, `no_proof_dma_pending=[no_pending_dma=1143,pending_dma=8]`, and `no_proof_dma_control=[immediate_no_pending=1078,not_control_write=73]`. This points at post-instruction immediate DMA service and generic requery, not a broad unknown DMA register-proof gap.

## Recent Context

Keep this short. Finished implementation details belong in session logs, not in the active architecture win list.

- The four-GBA desktop default is restored.
- PID 2312 supersedes PID 15952 and PID 34344 as the current four-GBA desktop baseline. The last roughly 100 commits did not produce a meaningful owner-visible four-GBA boot-time win, and the latest solid-row presentation/copy cleanup also did not pay off. The plan is now biased toward whole-bucket changes and measured wall-clock checkpoints rather than continued cursor/decode/PPU copy micro-trims.
- Single-GBA remains available through `--gba-count 1` / `--gba-machine-count 1` as a comparison and isolation mode.
- `app-headless gba-boot-smoke` accepts `--gba-count <1-4>` and records linked-stepper wall-clock diagnostic splits for serial stepping, parallel batch time, command dispatch, coordinator machine stepping, result wait, and summed worker machine stepping. It also accepts `--step-collection diagnostics|live`; use `live` for desktop-comparable wall-clock probes because desktop launches use `RuntimeEssentials`, while diagnostics mode remains the counter-heavy investigation path.
- `app-headless gba-boot-smoke` now records session construction/load wall time as `session_load_milliseconds` in JSON and `load_ms` in console output, so repeated-ROM preload and parallel-load changes can be measured separately from first-frame time after the session already exists.
- A 2026-05-02 four-GBA Mario & Luigi idle boot-smoke probe with visual failures allowed wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-linked-stepper-timing.json`: parallel batch time was about 2.04s, dispatch about 7.0ms, coordinator stepping about 1.82s, result wait about 213ms, and summed worker stepping about 5.48s. This suggests the large worker-thread CPU bucket is mostly real per-machine emulation work, while wait/dispatch still matter enough to guide an adaptive stepping threshold.
- A 2026-05-02 four-GBA Mario & Luigi live-collection smoke wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-live-step-collection.json` after the live/diagnostics switch landed. In a debug 2s run it reported `collection=live`, `load_ms=311`, `first_frame_ms=589`, 6 frame serial updates, public diagnostics disabled, and `quiet_bucket=quiet-no-runtime-diagnostics`; this confirms the tool is now measuring the desktop-style step collection without pretending disabled counters are CPU evidence.
- A 2026-05-03 release four-GBA Mario & Luigi live-collection smoke after runtime-safe active-tail span stitching wrote `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-live.json`: `collection=live`, `load_ms=26`, `first_frame_ms=16`, 117 frame serial updates, and `final_status=visible-progress`. This is a useful release-mode wall-clock checkpoint, not a replacement for PID 2312 as the desktop profiler baseline.
- A 2026-05-03 release four-GBA Mario & Luigi diagnostics smoke after adding active-tail stitch counters wrote `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-diagnostics.json`: `collection=diagnostics`, `load_ms=20`, `first_frame_ms=16`, `final_status=visible-progress`, and `runtime_safe_stitches=257976` split as `register_run=83700`, `direct_safe_instruction=174274`, and `generic_instruction=2`. This confirms the prior stitch is hot and points the next Priority 1 executor slice at direct-safe memory-plan spans rather than generic active-tail fallback.
- The latest boot-smoke runtime-proof work cut Mario & Luigi idle generic runtime flushes from about 287.6k to about 5.4k, then the eventful-overrun proof slice moved the same probe to `generic_runtime=3602`, `generic_runtime_no_proof=3252`, `generic_runtime_rejected_proof=350`, and `quiet_queries=106435`. A follow-up rejected-proof reason split showed those remaining rejections were stale prefix proofs whose live boundary had moved earlier than the carried cap; servicing the live eventless prefix before fallback moved the same probe to `generic_runtime_rejected_proof=0` with no rejected handlers, reasons, or sources. The no-proof Thumb load/store shape/IO split found DMA word stores, interrupt halfword stores, WAITCNT halfword stores, and tiny DMA halfword loads. WAITCNT halfword stores now carry timing-only runtime proofs, and interrupt-control halfword stores now carry proofs only when the simulated write leaves no serviceable pending IRQ. Remaining no-proof Thumb load/store IO is DMA word stores plus a tiny DMA halfword-load tail; attempted DMA source/destination and count/control proof-carry experiments did not produce a real counter win and were backed out.
- DMA word-store diagnostics now split no-proof Thumb load/store DMA IO by effective register, aligned register, alignment, pending-DMA state, and written control timing. In Mario & Luigi, the dominant bucket is aligned DMA3 count/control word stores that enable immediate DMA while no DMA is pending before the store; the matching `generic_runtime_post_dma` count means the next real question is whether the post-instruction DMA path can resume a proven execution source without forcing a generic requery.
- ARM core hot-accessor inlining is considered complete for this slice. In PID 34344, `ArmExecutionMode::instruction_width_bytes`, `ArmProgramStatusRegister::execution_mode`, and `ArmRegisterFile::read_register` no longer appear in the visible top profile buckets.
- Direct-safe Thumb load-multiple/pop block-transfer plans cache their pre-proved load surfaces and validate cached proofs once before execution. Store block transfers intentionally stay on per-word proof checks because a store inside the transfer can invalidate executable WRAM for a later word.
- The post-instruction DMA path now carries the common no-DMA case as `None` through instruction runtime-boundary service instead of constructing and comparing a diagnostics-heavy idle summary in the instruction loop. PID 34344 no longer shows `dma_service::default` as a visible top bucket.
- Read-only memory transfers now carry runtime quiet-window proofs without becoming prebatchable or DMA-quiet: Thumb load/store loads, Thumb block loads, ARM single-data loads, ARM halfword/signed loads, and ARM block loads. Stores and PC-loading transfers stay conservative.
- Thumb register control transfers now carry runtime quiet-window proofs without becoming prebatchable or DMA-quiet.
- Thumb single stores and Thumb block stores now carry runtime quiet-window proofs only when every live target address proves a direct-safe store surface. IO, save/GPIO, unaligned, and other unsupported stores stay on the generic runtime path.
- Proven eventful runtime boundaries can now be serviced when they occur inside an instruction runtime span, provided the live prefix still agrees and the post-boundary remainder is live-eventless.
- Audio-MMIO overrun runtime service now carries eventful boundaries found inside the overrun span and still rejects earlier scheduler-only deadlines conservatively.
- Stale capped runtime proofs now service any still-live eventless prefix before falling back for the remainder, so the previous `batched_instruction_runtime`, small `instruction_runtime`, and small `runtime_safe_tail_run` rejected-proof sources are no longer active in the Mario & Luigi smoke probe.
- Cached ARM7TDMI dispatch no longer materializes fetch facts through the hot `Option::or_else` closure shape. Standard execution now also carries the current PC/mode from execution-source discovery into cached-decode peek and, when no nonzero runtime batch has flushed before execution, into the cached-dispatch entry point.
- Runtime-safe active-tail register-only/direct-safe execution and trusted generic active-tail fallback execution now consume current/carried tail cursors without re-reading current PC/mode in release builds; debug builds keep the PC/mode invariant check. Runtime flushes demote trusted active-tail sources back to the checked path before execution, and direct-safe memory-plan proof uses a trusted-cursor entry point on this executor path.
- Generic active-tail cached-dispatch calls now carry the consumed cursor's address/mode into standard execution-source handling, so the cached-dispatch entry point does not reread current PC/mode after the cursor has already been consumed.
- Active-tail cursors now carry the slab-cached instruction fetch timing plan into consumed cursors and direct-safe timing outcomes, so direct-safe active-tail memory/block-transfer execution no longer rebuilds the fetch timing plan from instruction address and execution mode.
- Active-tail cursor lookup and register-only tail-run setup now reuse carried first/second-op metadata, avoiding duplicate decoded-op slab reconstruction for the common two-op register-only run shape before run execution.
- Runtime-safe active-tail run lengths are now preclassified per block op when a block is committed, so cursor construction no longer scans block metadata to rediscover the remaining safe run span. No-proof Thumb load/store diagnostics are also computed only for paths that can actually record a no-proof/post-DMA diagnostic.
- Post-instruction active-tail rediscovery now uses the completed instruction step's sequential fallthrough address for non-PC-writing instructions, avoiding a hot current-PC/mode reread when the loop asks whether it can re-enter an active block tail.
- A 32-op conservative block cap probe was tried and backed out. It reduced some block compile/cursor counters in a four-GBA Mario & Luigi smoke, but made less wall-clock progress in the same 2s window and pushed first-frame time from the 376ms baseline to 424ms. Do not retry larger block caps without a more targeted span executor or release-profile evidence that compile/prep cost is no longer the limiting tradeoff.
- Register-only active-tail runs now advance with the already-validated run proof instead of rechecking the execution-region proof after executing the trusted register-only span; the structural cursor/header/op-count checks remain.
- Immediate no-flush register-only active-tail continuations now build run setup from carried cursor metadata instead of re-peeking the active block tail. First entry, post-flush re-entry, and debug invariant checks still use the checked path.
- Checked register-only tail-run peeks now carry the next active-tail cursor for full-run advancement, so first-entry/post-flush runs that complete no longer rebuild that cursor from the decoded-op slab after execution.
- Active-tail cursors now carry one-step continuation metadata, so single-instruction cursor consumption and partial one-op trusted-run advancement can move to the next cursor without rebuilding it from the decoded-op slab.
- Active-tail cursor continuation construction now builds cached decoded instructions directly from slab columns instead of materializing temporary decoded block ops.
- Forced-blank visible scanline capture now bypasses the PPU scanline renderer and fills/marks the machine visible frame directly. Repeated forced-blank frame capture also carries per-row known-solid-color state across frame clears, so a row that is already known white is marked without repainting its 240 pixels again; normal scanline rendering invalidates the row fact.
- Repeated-ROM session loading shares cartridge load-plan bytes, immutable ARM7TDMI ROM decode pages, and immutable conservative ROM block metadata. Program-load construction now loads independent machine slots on scoped worker threads with explicit stack headroom and rejoins them before topology sync, so the first explicit parallelization target is the load path rather than live hardware ordering. There is no direct workspace Rayon dependency today; Rayon is present only transitively, so any broader parallel preprocessing slice should add an explicit dependency only after counters show duplicated prep work worth moving off the live path.
- ROM load-plan feature detection now filters by the first signature byte before checking save/RTC signatures and stops once RTC plus the highest-priority Flash1M signature are known. This keeps large-ROM startup/preload work from doing six `starts_with` probes at every byte while preserving existing save-type priority behavior.
- Path-based runtime launches now build cartridge ROM load plans from the owned `Vec<u8>` returned by `std::fs::read`, avoiding the extra borrowed-slice-to-`Arc<[u8]>` ROM copy for normal desktop/headless launch. Runtime sessions also keep a small canonical-path plus file-metadata cache of immutable ROM load plans, so repeated in-process desktop/lab/TAS boots of the same unchanged ROM can reuse header/detection/normalized-byte facts without rereading and rebuilding them.
- ROM/cache prep counters are now visible in boot-smoke JSON and console output for both machine 0 and all linked machines. A 2026-05-02 four-GBA Mario & Luigi 2s idle probe wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-rom-cache-prep-counters.json` and reported all-machine `rom_decode=526604/526604`, `rom_block=266380/526604`, and `rom_block_compile=420/432/852`; these are exactly 4x the machine-0 counts, so same-ROM sessions are currently duplicating immutable ROM decode/block discovery across machines.
- Repeated-ROM sessions now install a shared immutable ARM7TDMI ROM decode-page cache across machines. The hot path still uses each machine's local decode arrays, but cold ROM page rebuild can publish once and later machines can copy the shared page without rebuilding opcode classifications. Cartridge reload clears the shared decode cache reference to avoid stale ROM facts. Boot-smoke/runtime diagnostics now expose `shared_rom_decode_pages=hit:{},publish:{}` for machine 0 and all linked machines. A four-GBA Mario & Luigi probe before per-page singleflight showed `hit:13,publish:11`; after per-page singleflight it showed `hit:33,publish:11`, which is the expected three shared consumers for 11 unique published pages. This is a decode-page sharing foothold, not the full block-prep win.
- Repeated-ROM sessions now also install a shared immutable conservative ARM7TDMI ROM block-metadata cache across machines. Each machine still commits local block handles and generation proofs, but the first machine to discover a ROM block publishes the immutable decoded-op span and later machines import it instead of recompiling. A 2026-05-02 four-GBA Mario & Luigi 2s idle probe wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-shared-rom-block-cache.json`: machine 0 reported `rom_block_compile=59/67/126`, while all machines reported `rom_block_compile=105/108/213` instead of the earlier 4x `420/432/852`. This confirms the duplicated ROM block-compile bucket is reduced; it does not yet prove owner-visible boot-time improvement.
- A 2026-05-02 four-GBA Mario & Luigi load-timing probe wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-parallel-load-timing.json` after scoped-worker machine loading and headless load timing landed. It reported `load_ms=875`, `first_frame_ms=376`, and the usual forced-blank visible-progress terminal bucket. Treat this as the baseline for future preload/Rayon comparisons; do not compare it directly with older `first_frame_ms` captures because those started timing after session load.
- A one-GBA comparison probe wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-single-gba-load-timing.json` with `load_ms=875` after moving every program-load slot, including single-GBA isolation, onto an explicit-stack scoped worker. This also avoids a stack overflow seen when loading the same ROM on the app main thread in the debug headless binary.
- A follow-up forced-blank row-cache probe wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-forced-blank-solid-row-cache.json`: terminal behavior stayed in the expected `EndedOnSolidWhiteFrame` bucket, first visible frame was 472ms, final color remained solid `0x7FFF`, all-machine `rom_block_compile` stayed at `105/108/213`, and PPU samples were still dominated by phase/capture sampling (`671` mode-0 forced-blank samples). Treat this as a copy/fill cleanup and CRT-attribution helper, not as proof that the owner-visible boot target moved.
- Future TAS support should assume ROM launch facts are schedulable, not surprising. Even if a script says "at T=xyz, boot game M", the ROM identity is known before simulation reaches that time, so normalized ROM facts can be preloaded at T=0 or before the boot event. TAS record mode can tolerate slow preboot work as long as recording starts at the requested simulated time, and frame-step mode can tolerate arbitrarily slow boot/prep. That makes load-time/background ROM analysis architecturally acceptable when it stays outside emulated ordering.

## Active Priority Order

Execute tasks in this order unless a newer profile changes the hot buckets.

### Priority 1: Change CPU Execution Shape

Goal: execute common safe instruction spans through a true block/threaded interpreter path so cached dispatch, block lookup, decode-cache lookup, execution-source lookup, runtime-boundary checks, and active-tail cursor setup are paid once per span, not once per instruction-shaped step.

Why now: cached execution is the largest named CPU bucket in PID 2312: cached-dispatch entry points are about 38.9% and 38.3%, with the inner cached-dispatch closure at about 28.4%. The prior cursor/decode micro-work reduced some counters but did not materially improve four-GBA boot time, so the next work needs to reduce the number of trips through the dispatch/runtime loop.

Tasks:

- Build or extend the active block executor so common register-only/direct-safe spans execute from cached block metadata without re-entering the generic cached-dispatch entry point for each instruction.
- Batch runtime-boundary consumption across those spans when the block has a live proof, and split only at proven hardware/runtime boundaries.
- Treat remaining active-tail cursor/decode lookup cleanup as support work for this block-span executor, not as standalone progress.
- Add a wall-clock four-GBA Mario & Luigi launch/boot benchmark before and after each CPU-shape slice, alongside the profiler buckets. Use `app-headless gba-boot-smoke --gba-count 4 --step-collection live` for desktop-comparable first-frame/load timing and run a paired diagnostics capture only when counters are needed.
- Add focused regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, media changes, and control-flow exits.

Done when the cached-dispatch entry buckets, runtime-boundary service buckets, active-tail cursor lookup, cached decoded-instruction lookup, decode-cache lane lookup, block slot lookup, and decoded-op slab lookup all fall together in safe ROM/WRAM block runs and the four-GBA boot-time benchmark improves.

### Priority 2: Audit Shared Parallel ROM Preprocessing And Background Block Prep

Goal: stop four identical GBA machines from independently discovering immutable ROM facts, and use off-CPU parallel work only when it feeds the hot CPU-shape path.

Why now: four-GBA Mario & Luigi is the production baseline, and the profile is dominated by per-machine cached dispatch, decode lookup, block lookup, and runtime-boundary work. Runtime loading now constructs one repeated-ROM load plan, parallelizes independent machine-slot loading for multi-console sessions, shares normalized ROM bytes, shares immutable ROM decode pages, and shares immutable conservative ROM block metadata. The remaining question is whether broader preload/background work can reduce live hot-path CPU or whether the shared-prep bucket is now too small to justify Rayon/thread-pool complexity.

Tasks:

- Use the machine-0 and all-machine ROM/cache prep counters as the gate for this slice: ROM decode-cache lookups/hits, shared ROM decode-page hits/publishes, ROM block-cache lookups/hits, block compile successes, block compile negatives, and all-machine duplication ratio.
- Add the remaining missing timing splits only where needed: ROM load-plan time, shared-cache publish/lookup time, background block-prep wait/miss time, and thread-pool startup/dispatch overhead if Rayon enters the design.
- Inventory what can be immutable and shared by ROM identity: raw opcode bits, Thumb/ARM decoded instruction records, opcode family/handler classification, static control-flow boundaries, direct-safe candidate shapes, register-only run lengths, block-transfer shape metadata, and region-independent timing classes.
- Keep mutable facts machine-local or generation-keyed: WAITCNT/prefetch timing, executable WRAM, MMIO, save/GPIO/RTC/EEPROM, interrupt/DMA/timer/audio/serial state, and any runtime-boundary proof.
- Keep the landed shared ROM decode-page hit/publish diagnostics in boot-smoke output as a regression guard. The singleflight page-slot path has already produced the expected 11 publishes plus 33 cross-machine hits in a four-GBA probe.
- Keep the landed shared conservative ROM block-metadata path as the new baseline: machines validate local block handles/generation proofs, while opcode classification, static control-flow boundaries, block-transfer shapes, direct-safe candidate shapes, and register-only run lengths are no longer rediscovered four times. The latest probe reduced all-machine `rom_block_compile` from `420/432/852` to `105/108/213`.
- Keep the landed scoped-worker machine loading as the low-risk parallel baseline for repeated-ROM launch and single-GBA isolation stack safety. It preserves per-console load-report ordering and keeps topology synchronization serial after all machines are built.
- Next target: measure whether shared ROM block caching plus parallel machine loading improves the owner-visible four-GBA desktop boot target. Use `session_load_milliseconds` / `load_ms` for preload impact and first-frame/desktop profile timing for live emulation impact. The fast ROM detection slice moved a four-GBA Mario & Luigi cold load from the 875ms parallel-load baseline to about 166ms; owned load-plan construction and the runtime ROM-load-plan cache keep that path from copying or rebuilding immutable ROM facts unnecessarily. If boot time is still flat after these preload wins, shift Priority 2 from implementation to audit: add shared block hit/publish counters only if needed to explain misses, then either justify broader preload/background work or demote this priority behind runtime-boundary/PPU/CRT.
- Consider Rayon for load-time parallel ROM page decode and static block-boundary discovery only if remaining cold/prep counters and wall-clock show enough work to amortize thread-pool overhead beyond the existing scoped load workers.
- Consider a background hot-block preparation worker only if observed shared block misses still happen on the live emulation path after the first-machine publish/import path. The worker must receive observed ROM PCs and prepare immutable block/span metadata without touching mutable machine state.
- Keep TAS scheduling in mind: because future boot events are known before their simulated time, ROM hash lookup, shared metadata creation, and optional background warmup can happen before the event becomes hardware-visible. Live desktop launch should still prefer bounded startup latency, but TAS record/frame-step modes can choose more aggressive preload.
- Reject parallelizing normal MMIO, WRAM execution, PPU timing, DMA service, serial/link synchronization, or runtime-boundary service unless a focused deterministic contract proves it is not changing emulated ordering.
- Display-state bitmap-direct diagnostics now skip bitmap-path classification entirely for non-bitmap display modes. Visible-frame consumers also use known-solid-row metadata before reading or converting 240 pixels, so forced-blank and other solid rows can take a fill/run path in desktop presentation and boot-smoke fingerprinting. This is a PPU/CRT presentation trim, not the CPU-shape breakthrough.

Done when same-ROM four-GBA sessions no longer pay four independent costs for ROM decode/block metadata or serial load construction, and either the four-GBA boot-time benchmark improves or the audit proves the remaining shared-prep path is not large enough to justify Rayon/background infrastructure. As of the shared block-cache and scoped load-worker slices, decode-page duplication, conservative block-metadata duplication, and serial machine construction have all been reduced; the remaining proof must come from wall-clock/profile movement, not just compile counters.

### Priority 3: Reduce Runtime-Boundary And Exact-Boundary Service

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let block/direct-safe execution consume that budget, and service exact eventful boundaries without repeated quiet-window rediscovery.

Why now: runtime-boundary work remains the biggest cross-cutting tax after cached dispatch. PID 2312 shows `service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler` about 15.7%, `service_instruction_runtime_boundaries` about 10.8%, exact-boundary service about 8.1% and 7.7%, `machine_local_runtime_quiet_window` about 5.2%, `next_non_low_power_scheduler_runtime_boundary` about 4.6%, `batchable_instruction_runtime_quiet_window` about 2.8%, and eventful-boundary refresh/discovery around 2-3%.

Tasks:

- Keep the rejected-proof reason/source diagnostics in boot-smoke captures and re-open this slice only if rejected proofs reappear. The latest Mario & Luigi idle probe reports `rejected_proof=0`.
- Keep no-proof Thumb load/store shape/IO diagnostics and the DMA register/control splits in boot-smoke captures while narrowing the remaining work to DMA register stores/loads and tiny exception/ARM single-data tails. The current split says the dominant DMA store is aligned DMA3 count/control word writes enabling immediate DMA with no preexisting pending DMA.
- Reduce repeated exact-boundary service around `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, `service_eventless_runtime_advance`, `advance_eventless_runtime_cycles`, `consume_machine_active_cycles`, and `cached_runtime_deadline_cycle_count`.
- Treat `cached_or_refreshed_eventful_runtime_boundary`, `eventful_runtime_boundary_and_sources`, `instruction_source_can_carry_runtime_quiet_window`, and the remaining DMA/interrupt no-proof path as the current hot runtime-boundary slice.
- Reduce repeated calls into `machine_local_runtime_quiet_window`, `next_non_low_power_scheduler_runtime_boundary`, and eventful-boundary helpers during quiet ROM/WRAM execution.
- Keep the already-landed proof-carry work out of the active task list: branch/control-transfer, read-only transfer, Thumb load/pop, direct-safe Thumb store, direct-safe Thumb block-store, WAITCNT halfword-store timing-only proof carry, conservative interrupt-control store proof carry, inner eventful-boundary proof service, audio-MMIO overrun eventful-boundary carry, and stale prefix-proof fallback have all landed.
- Do not make branch/control-transfer handlers prebatchable as a broad shortcut. A quick branch-batching trial reduced generic runtime counters but changed the Mario & Luigi boot-smoke terminal behavior; any future control-flow batching needs a focused proof for pending DMA activation and exact-boundary ordering.
- Keep DMA register stores/loads conservative unless a focused post-instruction DMA ordering proof shows the current instruction span can safely carry its already-proven runtime window through immediate DMA service and resume without a generic requery. The broad source/destination and immediate count/control proof probes did not remove the active DMA word-store bucket because the surviving heat is post-DMA requery-shaped. Keep interrupt/IME stores conservative only when the write can leave a serviceable pending IRQ; no-serviceable-pending interrupt-control stores now carry runtime proofs.
- Keep scheduler-only deadlines, low-power wake, active serial/JoyBus, pending DMA/service work, audio replay, diagnostics, and simultaneous uncertain boundaries conservative unless a focused regression proves the carried proof covers every earlier boundary.

Done when proven-window service, instruction-boundary service, exact-boundary helpers, quiet-window queries, eventful-boundary helpers, and generic runtime flushes fall in quiet ROM/WRAM profiles.

### Priority 4: Optimize PPU Scanline And Object Visibility Work

Goal: reduce visible-frame capture cost without changing hardware-visible rendering order.

Why now: PPU is no longer background noise, but the latest solid-row presentation work did not produce an owner-visible boot win. PID 2312 shows PPU step/capture about 6.7%, scanline capture about 6.5%, bitmap scanline output/preparation about 5.5% and 5.3%, object visibility cache about 2.4%, object scanline caching about 2.2%, and bitmap background cache/fill paths around 1.1%.

Tasks:

- Keep forced-blank capture out of the renderer, and treat the landed solid-row carry as the baseline for repeated forced-blank frames. The remaining forced-blank PPU cost is phase-edge service, HBlank/VBlank bookkeeping, frame publication, and bitmap/direct-path diagnostics, not object/bitmap scanline rendering.
- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each skips irrelevant per-scanline setup.
- Reuse bitmap run/pixel cache state across stable scanlines where display registers and backing memory are unchanged.
- Keep `read_object_attribute_halfword`, bitmap no-object/alpha paths, bitmap background cache build/fill, and object-cache reads in the measurement loop; they are now high enough to guide which scanline slice comes first.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation. Known solid rows now skip raw-row conversion in the desktop viewport paths and boot-smoke frame fingerprinting, and publication copy now fills or skips solid rows instead of copying every pixel row blindly.
- Attribute any remaining forced-blank copy/fill work through the CRT/memcpy bucket before adding more frame-store structure.

Done when PPU step/capture, scanline capture, bitmap output, object visibility caching, and object scanline caching stop appearing as next-tier costs after CPU/runtime work.

### Priority 5: Reduce Generic Thumb, Block-Transfer, And Memory Timing Heat

Goal: lower the remaining Thumb dispatch, block-transfer, mapped-memory, and timing-correction costs without adding unsafe MMIO shortcuts.

Why now: generic Thumb execution is still about 9.7%, decoded Thumb block-transfer about 5.6%, block-transfer stores about 2.9%, ARM block-transfer store support about 2.6%, materialized cycle counting about 2.6%, mapped store-word paths about 2.4-2.5%, block-transfer timing correction about 1.7%, and access-cycle helpers about 1.3%. The easy Thumb load/store and Thumb load/pop proof wins are already done, so this priority should shift toward timing facts and mapped-memory proof reuse.

Tasks:

- Profile or count the current top generic Thumb families before adding more direct-safe lanes.
- Investigate whether block-transfer timing correction can reuse compact accumulated timing facts already known by direct-safe block-transfer plans; load-proof reproving is no longer the first direct-safe Thumb block-transfer target.
- Reuse timing-surface facts inside direct-safe and active-tail lanes instead of rematerializing instruction cycle counters for common memory handlers.
- Keep memory-region normalization and mapped load/store dispatch off hot direct-safe paths where region proof already establishes the surface.
- Keep residual `store_multiple_no_pc` IO misses generic unless a focused MMIO contract proves exact behavior.
- Treat joined miss counters as the gate for further direct-safe Thumb load/store work. ROM byte loads, signed register-offset loads, and Thumb load/pop proof caching have been handled; remaining hot Thumb load/store misses are mostly IO halfword loads/stores and save/GPIO halfword loads, so keep those conservative unless a focused hardware contract proves exact behavior.
- Keep PC loads, unaligned behavior, save/GPIO/RTC/EEPROM, palette/VRAM/OAM, BIOS, and uncertain cartridge areas conservative.

Done when generic Thumb dispatch, block-transfer helpers, materialized instruction cycle counting, data access timing, mapped load/store dispatch, address normalization, and cartridge-cycle advancement fall below runtime-boundary, cursor/decode, and PPU scanline costs in steady-state profiles.

### Priority 6: Attribute Unsymbolized CRT And Copy/Fill Costs

Goal: identify whether the hot `vcruntime140.dll` buckets are compiler-emitted copies/fills, Rust/C runtime helpers, profiler attribution artifacts, or specific call-site costs inside our loops.

Why now: PID 2312 shows one `vcruntime140.dll` bucket at about 7.5%, plus additional buckets around 4.7%, 3.6%, 2.4%, and several 1% buckets. `memcpy` is also about 1.5%. That is too large to ignore, but too vague to optimize without attribution.

Tasks:

- Capture a profile with enough native symbol detail to identify the `vcruntime140.dll` calls, or add narrow counters around suspected copy/fill sites.
- Check frame publication, PPU scanline copies, step outcome reset/defaulting, block-transfer proof arrays, cached decode/fetch fact movement, and audio/sample movement before assuming the calls are CPU interpreter overhead.
- If the bucket is `memcpy`/`memset`, measure whether the source is frame-buffer movement, default construction, Vec growth/reset, small-array copies, or mapped memory helpers.
- Only optimize the identified call sites; do not add broad unsafe copy tricks without a clear source and a regression test.

Done when the hot CRT buckets are either mapped to named Rust call sites or disappear under more specific profile symbols.

### Priority 7: Right-Size Live Linked Machine Stepping

Goal: when multi-GBA sessions are requested, avoid one-size-fits-all worker-thread dispatch. Use the cheapest stepping topology for the current window, machine count, and host situation.

Why now: four-GBA desktop profiling is the production baseline, and helper worker execution is still about 73.7% total CPU. However, the linked-stepper timing capture and PID 2312 profile both suggest workers are mostly doing real emulation, so topology work should follow the CPU-loop, runtime-boundary, PPU, and CRT buckets unless dispatch/wait counters prove avoidable overhead.

Tasks:

- Make the live machine stepper adaptive beyond the current 256-cycle serial fallback only after a timing split shows worker wake/wait overhead dominates actual stepping for a meaningful window.
- Consider a coordinator-owned serial or chunked-stepping path for tiny four-GBA windows and helper threads only for larger windows where parallelism wins.
- Use boot-smoke linked-stepper timing splits to pick serial/parallel cutoff probes, then validate them against the four-GBA desktop profile.
- Avoid helper worker activity for explicit single-machine isolation sessions and for inactive/lazy secondary machines.
- Keep deterministic step order and error propagation identical between serial and parallel stepping.

Done when four-GBA profiles no longer spend avoidable CPU in helper-thread dispatch, wait, or inactive-machine stepping for tiny or mostly idle windows.

### Priority 8: Trim Remaining DMA, Step-Outcome, IRQ, And Timing Micro-Costs

Goal: clean up the smaller but broad costs that remain after the higher buckets are under control.

Why now: the idle DMA-summary default bucket is no longer visible in PID 2312, but IRQ-entry delay synchronization, elapsed-cycle advancement, step-outcome default/reset, mapped memory helpers, access-cycle helpers, and smaller timing paths still sit around 1-2%. `GbaMachineArm7tdmiPerformanceCounters::enabled` showing at about 1.3% self is a live-diagnostic hygiene item, not a primary architecture win.

Tasks:

- Remove this priority's DMA-default work from the active path unless a new profile shows a named DMA summary bucket again.
- Keep public performance-counter diagnostics off the live desktop path. Live playback already uses `RuntimeEssentials`; any remaining hot-loop `enabled()` guard or diagnostic construction should be gated by the step collection before entering per-instruction work.
- Reduce default construction/reset cost in `GbaMachineStepOutcome` only after the caller-owned outcome path is fully used.
- Look for repeated zeroing/resetting in `GbaMachineStepOutcome::default` and per-step scratch structures.
- Keep IRQ-entry delay and elapsed-cycle helpers simple until a profile isolates repeated work that is not required for hardware-visible timing.
- Do not split these into many tiny helpers until a profile isolates a specific repeated source.

Done when the remaining 1-2% outcome-reset, IRQ-delay, timing, and memory helpers either disappear under larger wins or have a focused counter proving the next concrete slice.

## Measurement Rules

- Treat PID 2312 as the current four-GBA desktop baseline until a complete optimization slice lands.
- Keep an explicit `--gba-count 1` comparison profile nearby when separating per-machine runtime cost from linked topology, compositor, and audio costs.
- Use `app-headless gba-boot-smoke --gba-count 4 --allow-visual-failures` as a quick four-GBA diagnostic probe when measuring linked-stepper timing splits without desktop compositor noise.
- After decode/cursor work, compare cached decoded-instruction lookup, active-tail cursor lookup, block slot lookup, decoded-op slab lookup, fetch-fact reconstruction, and execution-source/address helpers.
- After shared preprocessing work, compare live-mode `session_load_milliseconds` / `load_ms`, first-frame time, and four-GBA boot wall-clock first; then compare diagnostics-mode ROM decode-cache misses, shared ROM decode-page hits/publishes, block-cache builds, block commits, shared metadata hit rate, background preparation wait/miss rate, load-time prep cost, and thread-pool overhead when explaining the live result.
- After runtime-boundary work, compare proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, scheduler-boundary lookup, generic runtime flushes, rejected-proof source splits, and quiet-window query counts.
- After PPU work, compare PPU step/capture, scanline capture, bitmap scanline output/preparation, object visibility cache, object scanline cache, and publication copy/fill costs.
- After linked-stepper work, compare helper worker total CPU, `run_linked_session_worker`, `step_machines_into_outcomes`, dispatch/wait splits, and the number of active GBA machines against the refreshed four-GBA baseline.
- When `vcruntime140.dll` or `memcpy` exceeds a visible CPU bucket, capture enough symbols or counters to attribute it before treating it as generic emulator work.
- Do not reprofile after every tiny cleanup. Reprofile after a complete priority slice or after a change that should remove an entire class of work.

## Region Fact Execution Model

Goal: converge direct-safe execution, block reuse, runtime-boundary proofs, and memory/timing invalidation into one region-fact model.

Working model:

- Treat the virtual address space as normalized regions with stable base/size identity.
- Attach fact state to each region: direct readable, direct writable, executable, side-effect-free read, side-effect-free write, invalidates code on write, timing class, prefetch/waitstate generation, and hardware-observation hazards.
- Let block/direct-safe executors request proof tokens from this map instead of open-coding address-region checks in every opcode lane.
- Store proof tokens and generation IDs in block plans so stale region facts are rejected cheaply when memory or timing state changes.
- Allow immutable shared ROM analysis to store only facts that survive across machines. Machine-local block plans may reference shared ROM facts, but they must still validate per-machine timing/runtime generations before executing a span.
- Invalidate or bump region generations on executable WRAM writes, WAITCNT/prefetch changes, MMIO writes that alter hardware timing, cartridge mapping changes, and any PPU/audio/timer/serial/link state change that makes a previously safe runtime proof uncertain.

This does not mean regions execute themselves. A fast block still needs three simultaneous proofs:

- Memory facts: the accessed regions are safe for the requested fetch/load/store width and timing class.
- Instruction facts: the decoded opcode shape has a compact executor with exact semantics for the proven region facts.
- Runtime facts: no PPU, timer, audio, DMA, IRQ, serial/link, publication, low-power, or host-observation boundary interrupts the cycle span.

Keep special regions conservative by default. BIOS, MMIO, save memory, GPIO/RTC/EEPROM, palette, VRAM, OAM, open-bus-like behavior, and uncertain cartridge areas should not grant broad safe-region flags until each has focused contracts.

## Defer

- Do not start a JIT plan. The target remains a block-threaded interpreter with direct safe surfaces.
- Do not skip hardware-visible PPU/audio/timer/DMA timing for presentation speed.
- Do not reintroduce scheduler-only fast paths that bypass eventless-prefix reconciliation.
- Do not add more narrow direct-safe ARM or Thumb memory variants until counters show a specific hot shape/region pair.
- Do not add more proof helpers without a generation/invalidation story.
- Do not add Rayon or background workers as a goal by itself. Parallel preprocessing is justified only when it removes duplicated same-ROM decode/block work or prepares block spans that measurably reduce live hot-path CPU.
- Do not optimize only for single-GBA isolation if the four-GBA production desktop baseline remains dominated by linked-session or compositor costs.
- Do not chase unsymbolized CRT buckets until they are attributed to concrete copy/fill/helper call sites.
