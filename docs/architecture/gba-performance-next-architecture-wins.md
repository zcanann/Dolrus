# GBA Performance Architecture Wins

This is the active, profile-led short list for GBA performance work. It should be updated after each useful desktop or boot-smoke profile so the next session starts from current heat rather than old momentum.

## Current Profile Read

Latest desktop profile: `app-desktop`, PID 15424, supplied 2026-05-02 after the ARM accessor inlining pass, Thumb block-transfer load-proof cache, and idle DMA-summary skip. Treat this as the current four-GBA production-style profile. Use `--gba-count 1` only as an explicit isolation run when separating per-machine runtime cost from linked topology, compositor, and audio costs.

The emulator is still CPU-bound inside the live GBA path. The newest four-GBA profile confirms that recent micro-wins landed, but the dominant cost has not moved out of the GBA machine loop: runtime-boundary service, cached ARM7TDMI dispatch, decode/cursor lookup, active-tail work, and visible scanline generation are the next meaningful buckets.

Important buckets from the latest profile:

- `GbaMachine::step_into_with_collection`: about 96.2%, and `execute_arm7tdmi_instruction_budget`: about 96.0%. The machine hot loop still dominates once the four-GBA topology is accounted for.
- `runtime_gba_session::runtime_gba_linked_machine_stepper::run_machine_step_worker`: about 73.0% total CPU. This is mostly real per-machine emulation work in the four-GBA product baseline, not just dispatch overhead.
- Cached ARM7TDMI execution remains the largest named CPU bucket: `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint` about 42.1%, `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint` about 41.8%, and its inner closure about 31.2%.
- Runtime-boundary work is the hottest actionable tax: `service_runtime_step_cycles_with_proven_quiet_window` about 17.9%, `service_instruction_runtime_boundaries` about 14.3%, `service_recorded_exact_runtime_boundary_cycle` about 9.0%, `service_exact_runtime_boundary_cycle` about 8.5%, `machine_local_runtime_quiet_window` about 6.4%, and `next_non_low_power_scheduler_runtime_boundary` about 5.5%.
- Linked-session coordination remains visible but secondary to the per-machine loop: `run_linked_session_worker` about 24.8%, `GbaLinkedSession::step_into_with_machine_stepper_and_collection` about 24.6%, and `step_machines_into_outcomes` about 24.0%.
- Active-tail/register-only execution is still worth improving: `execute_runtime_safe_active_block_tail_loop` about 10.5%, `execute_register_only_cached_arm7tdmi_active_block_tail_run` about 7.1%, `execute_register_only_cached_active_block_tail_thumb_run_core` about 3.3%, and the shared active-tail run core about 3.1%.
- Decode and cursor lookup costs are persistent: cached block decoded-instruction lookup about 4.2%, current decoded-instruction peek about 3.8%, cached decoded-instruction lookup for address about 3.2%, active tail cursor lookup for current execution about 3.1%, decode-cache lookup about 2.5%, block-store active cursor about 1.7%, and execution-source/address helpers about 1.3%.
- PPU visible-frame work is now a first-class middle-tier target: PPU step/capture about 7.6%, scanline capture about 7.2%, bitmap scanline output about 6.1%, bitmap scanline preparation about 5.9%, object visibility cache about 2.6-2.7%, and object scanline caching about 2.5%.
- Thumb, block-transfer, memory, and timing helpers remain real but should follow runtime/decode and PPU work: generic Thumb opcode execution about 9.9%, decoded Thumb block-transfer about 6.0%, block-transfer store about 3.1%, ARM block-transfer store support about 2.8%, materialized cycle counting about 2.7%, mapped store-word paths about 2.5-2.6%, and block-transfer timing correction about 1.8%.
- Several unsymbolized `vcruntime140.dll` calls remain too large to ignore: about 7.8%, 3.4%, 2.5%, 1.3%, and 1.2%. `memcpy` is also visible at about 1.6%. These must be attributed before optimization.
- Desktop shell and audio output are not the primary issue. The UI path is around 1-2%, and WASAPI/rodio output is not visible as a top bucket in this profile.

Latest comparable boot-smoke counter read: `Mario & Luigi - Superstar Saga`, idle, 2026-05-02, after adding Thumb load/store joined miss diagnostics, direct-safe Game Pak ROM byte loads, direct-safe signed Thumb register-offset loads, generic runtime flush source/handler splits, narrow branch runtime-proof carry, cached Thumb block-transfer load proofs, idle DMA-summary skipping, read-only memory transfer runtime-proof carry, Thumb register control-transfer proof carry, direct-safe Thumb store runtime-proof carry, direct-safe Thumb block-store runtime-proof carry, and inner eventful-boundary proof service. The ROM byte lane converted the previous `immediate_load_byte:game_pak_wait0` direct-safe miss bucket into direct-safe execution. The signed-load slice removed the earlier `register_load_signed_byte:unsupported_operation` and `register_load_signed_halfword:unsupported_operation` buckets from the top miss list, leaving Thumb load/store misses dominated by IO halfword loads/stores and save/GPIO halfword loads. The no-proof handler split showed generic runtime flushes at 287.6k total: 277.2k no-proof, 10.4k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The branch-proof capture reached visible progress and cut generic runtime flushes to 97.6k: 84.1k no-proof, 13.5k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The Thumb block-transfer load-proof cache kept four-GBA boot-smoke behavior stable while moving direct-safe Thumb load/pop block transfers off per-word load-region reproving. The post-DMA idle-summary skip then kept four-GBA boot-smoke behavior stable with `generic_runtime=30858`, `generic_runtime_no_proof=25130`, `generic_runtime_rejected_proof=5728`, `generic_runtime_post_dma=1480`, and `direct_safe=97706`. Read-only Thumb load/store runtime-proof carry kept behavior stable and moved the same probe to `generic_runtime=24859`, `generic_runtime_no_proof=19712`, `generic_runtime_rejected_proof=5147`, `generic_runtime_post_dma=1292`, `quiet_queries=161720`, and `direct_safe=85521`; this was a proof-carry win, not a new direct-safe memory lane. The warmed read-only transfer/control capture reached 11 frames with `generic_runtime=26037`, `generic_runtime_no_proof=20181`, `generic_runtime_rejected_proof=5856`, `generic_runtime_post_dma=1472`, `quiet_queries=184096`, and no `thumb_register_operation` no-proof handler entry; remaining no-proof handlers were `thumb_load_store=17944`, `thumb_block_data_transfer=2225`, `thumb_exception=11`, and `arm_single_data_transfer=1`. Direct-safe Thumb store runtime-proof carry kept the same forced-blank visible-progress bucket and reached 13 frames with `generic_runtime=14353`, `generic_runtime_no_proof=7597`, `generic_runtime_rejected_proof=6756`, `generic_runtime_post_dma=1658`, `quiet_queries=192488`, and `direct_safe=109123`; remaining no-proof handlers were `thumb_load_store=5081`, `thumb_block_data_transfer=2504`, `thumb_exception=11`, and `arm_single_data_transfer=1`, while remaining direct-safe Thumb load/store misses were IO-region loads/stores. Direct-safe Thumb block-store runtime-proof carry kept forced-blank visible progress and reached 9 frames with `generic_runtime=9272`, `generic_runtime_no_proof=3928`, `generic_runtime_rejected_proof=5344`, `generic_runtime_post_dma=1280`, `quiet_queries=146982`, and `direct_safe=84709`; `thumb_block_data_transfer` disappeared from `no_proof_handlers`, leaving `thumb_load_store=3916`, `thumb_exception=11`, and `arm_single_data_transfer=1`. Inner eventful-boundary proof service then reached 11 frames with `generic_runtime=5395`, `generic_runtime_no_proof=4527`, `generic_runtime_rejected_proof=868`, `generic_runtime_post_dma=1476`, `quiet_queries=164158`, `proven_exact_boundary=7943`, and `direct_safe=97378`; remaining no-proof handlers were `thumb_load_store=4515`, `thumb_exception=11`, and `arm_single_data_transfer=1`. Runtime-boundary pressure remains a core tax, but the largest branch no-proof source, Thumb register control-transfer no-proof source, Thumb block-transfer load/store reproving, read-only memory transfer proof gaps, direct-safe Thumb store proof gaps, most rejected inner-boundary proofs, and hot idle DMA-summary construction have been removed from the active win list. `live_reconcile` remained 0 in the earlier runtime-proof captures. The single-console linked stepper still reports serial-only stepping with 0 worker dispatches in headless live-session form; keep that as a comparison probe, not the desktop default target.

## Recent Context

Keep this short. Finished implementation details belong in session logs, not in the active architecture win list.

- The four-GBA desktop default is restored, and PID 15424 is the current four-GBA production baseline.
- Single-GBA remains available through `--gba-count 1` / `--gba-machine-count 1` as a comparison and isolation mode.
- `app-headless gba-boot-smoke` accepts `--gba-count <1-4>` and records linked-stepper wall-clock diagnostic splits for serial stepping, parallel batch time, command dispatch, coordinator machine stepping, result wait, and summed worker machine stepping.
- A 2026-05-02 four-GBA Mario & Luigi idle boot-smoke probe with visual failures allowed wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-linked-stepper-timing.json`: parallel batch time was about 2.04s, dispatch about 7.0ms, coordinator stepping about 1.82s, result wait about 213ms, and summed worker stepping about 5.48s. This suggests the large worker-thread CPU bucket is mostly real per-machine emulation work, while wait/dispatch still matter enough to guide an adaptive stepping threshold.
- The latest boot-smoke runtime-proof work cut Mario & Luigi idle generic runtime flushes from about 287.6k to about 5.4k, then a diagnostic-only source split showed the remaining rejected proofs are mostly batched instruction runtime and audio-MMIO overrun service. The remaining no-proof leaders are Thumb load/store IO-region accesses plus tiny exception/ARM single-data tails.
- ARM core hot-accessor inlining is considered complete for this slice. In PID 15424, `ArmExecutionMode::instruction_width_bytes`, `ArmProgramStatusRegister::execution_mode`, and `ArmRegisterFile::read_register` no longer appear in the visible top profile buckets.
- Direct-safe Thumb load-multiple/pop block-transfer plans cache their pre-proved load surfaces and validate cached proofs once before execution. Store block transfers intentionally stay on per-word proof checks because a store inside the transfer can invalidate executable WRAM for a later word.
- The post-instruction DMA path now carries the common no-DMA case as `None` through instruction runtime-boundary service instead of constructing and comparing a diagnostics-heavy idle summary in the instruction loop. PID 15424 no longer shows `dma_service::default` as a visible top bucket.
- Read-only memory transfers now carry runtime quiet-window proofs without becoming prebatchable or DMA-quiet: Thumb load/store loads, Thumb block loads, ARM single-data loads, ARM halfword/signed loads, and ARM block loads. Stores and PC-loading transfers stay conservative.
- Thumb register control transfers now carry runtime quiet-window proofs without becoming prebatchable or DMA-quiet.
- Thumb single stores and Thumb block stores now carry runtime quiet-window proofs only when every live target address proves a direct-safe store surface. IO, save/GPIO, unaligned, and other unsupported stores stay on the generic runtime path.
- Proven eventful runtime boundaries can now be serviced when they occur inside an instruction runtime span, provided the live prefix still agrees and the post-boundary remainder is live-eventless.

## Active Priority Order

Execute tasks in this order unless a newer profile changes the hot buckets.

### Priority 1: Carry Runtime Deadlines Through Active-Tail And Exact-Boundary Work

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let block/direct-safe execution consume that budget, then service the boundary once.

Why now: runtime-boundary work is the hottest actionable emulation-core tax in PID 15424. Proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, scheduler-boundary lookup, eventless advancement, and boundary-source discovery collectively dominate the remaining profile after the broad machine loop.

Tasks:

- Focus the next runtime slice on memory-heavy generic runtime service entries first; the latest handler/source splits showed Thumb load/store dominates remaining no-proof handler entries, while rejected proofs now mostly come from batched instruction runtime and audio-MMIO overrun service.
- Carry runtime proof context through memory-handler exits that already have direct-safe or active-tail facts. Read-only transfer proof carry has landed for Thumb load/store, Thumb block transfer, ARM single-data transfer, ARM halfword/signed transfer, and ARM block transfer; Thumb single-store and block-store proof carry has landed only for live direct-safe store surfaces. Other stores intentionally remain conservative unless a focused region contract proves they cannot alter runtime boundaries.
- Extend carried proven quiet-window reuse across active-tail/direct-safe exits that currently fall back to generic runtime service.
- Reduce repeated exact-boundary service around `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, `service_eventless_runtime_advance`, `advance_eventless_runtime_cycles`, `consume_machine_active_cycles`, and `cached_runtime_deadline_cycle_count`.
- Treat `flush_batched_instruction_runtime_cycles_with_proven_quiet_window`, `batchable_instruction_runtime_quiet_window`, `cached_or_refreshed_eventful_runtime_boundary`, `eventful_runtime_boundary_and_sources`, and `instruction_source_can_carry_runtime_quiet_window` as part of this same slice.
- Reduce repeated calls into `machine_local_runtime_quiet_window`, `next_non_low_power_scheduler_runtime_boundary`, and eventful-boundary helpers during quiet ROM/WRAM execution.
- Do not make branch/control-transfer handlers prebatchable as a broad shortcut. A quick branch-batching trial reduced generic runtime counters but changed the Mario & Luigi boot-smoke terminal behavior; any future control-flow batching needs a focused proof for pending DMA activation and exact-boundary ordering.
- Keep scheduler-only deadlines conservative unless a focused regression proves the carried proof covers consumed cycles and all earlier boundaries are checked.
- Keep low-power wake, active serial/JoyBus, pending DMA/service work, audio replay, diagnostics, and simultaneous uncertain boundaries on conservative paths.

Done when `service_runtime_step_cycles_with_proven_quiet_window`, `service_instruction_runtime_boundaries`, exact-boundary helpers, quiet-window queries, eventful-boundary helpers, and generic runtime flushes fall in quiet ROM/WRAM profiles.

### Priority 2: Flatten Cached ARM7TDMI Dispatch, Decode Facts, And Active Block Cursors

Goal: pay cached-dispatch, block lookup, decode-cache, execution-source, fetch-fact, and active-tail cursor costs once per run, not once per instruction-shaped step.

Why now: cached execution is still about 42%, while decode/cursor helpers show several 2-4% buckets. The accessor inlining pass removed the easy ARM core accessor symbols, so the remaining work is carrying already-known block/decode/fetch facts farther through the hot loop.

Tasks:

- Carry active-tail cursor state farther through register-only, direct-safe, and fallback-safe transitions.
- Keep compact decoded op metadata and fetch/timing facts next to the active-tail cursor so common Thumb/ARM paths do not re-query the decode cache.
- Avoid reconstructing `CachedDecodedInstructionFetchFacts` when the block plan or cursor already owns equivalent compact facts.
- Reduce repeated calls to `instruction_address_for_execution`, `arm7tdmi_instruction_execution_source_for_current_execution`, current decoded-instruction peek, and cached decoded-instruction lookup during active-tail loops.
- Keep active-tail advancement and post-run cursor validation cheap enough that `advance_active_arm7tdmi_block_tail_cursor_after_run`, `peek_active_arm7tdmi_block_tail_run`, and block-slot state lookups do not replace decode-cache lookup as the new bottleneck.
- Add focused regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, media changes, and control-flow exits.

Done when active-tail cursor lookup, cached decoded-instruction lookup, decode-cache lane lookup, block slot lookup, and decoded-op slab lookup stop appearing as meaningful costs during safe ROM/WRAM block runs.

### Priority 3: Right-Size Live Linked Machine Stepping

Goal: when multi-GBA sessions are requested, avoid one-size-fits-all worker-thread dispatch. Use the cheapest stepping topology for the current window, machine count, and host situation.

Why now: four-GBA desktop profiling is the production baseline, and helper worker execution is still about 73.0% total CPU. However, the linked-stepper timing capture suggests workers are mostly doing real emulation, so topology work should be guided by wait/dispatch counters, inactive machines, lazy machines, and tiny-window behavior rather than a blind serial threshold.

Tasks:

- Make the live machine stepper adaptive beyond the current 256-cycle serial fallback. The threshold should be profile-led and should consider machine count, step window, active-machine count, and whether worker wake/wait overhead dominates actual stepping.
- Consider a coordinator-owned serial or chunked-stepping path for tiny four-GBA windows and helper threads only for larger windows where parallelism wins.
- Use the boot-smoke linked-stepper timing splits to pick the next serial/parallel cutoff probe, then validate it against the four-GBA desktop profile.
- Avoid helper worker activity for explicit single-machine isolation sessions and for inactive/lazy secondary machines.
- Keep deterministic step order and error propagation identical between serial and parallel stepping.

Done when four-GBA profiles no longer spend avoidable CPU in helper-thread dispatch, wait, or inactive-machine stepping for tiny or mostly idle windows.

### Priority 4: Optimize PPU Scanline And Object Visibility Work

Goal: reduce visible-frame capture cost without changing hardware-visible rendering order.

Why now: PPU is no longer background noise. PPU step/capture, scanline capture, bitmap scanline output/preparation, and object visibility caches now sit beside active-tail and block-transfer costs in PID 15424.

Tasks:

- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each skips irrelevant per-scanline setup.
- Reuse bitmap run/pixel cache state across stable scanlines where display registers and backing memory are unchanged.
- Keep `read_object_attribute_halfword`, bitmap no-object/alpha paths, bitmap background cache build/fill, and object-cache reads in the measurement loop; they are now high enough to guide which scanline slice comes first.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation.

Done when PPU step/capture, scanline capture, bitmap output, object visibility caching, and object scanline caching stop appearing as next-tier costs after CPU/runtime work.

### Priority 5: Reduce Generic Thumb, Block-Transfer, And Memory Timing Heat

Goal: lower the remaining Thumb dispatch, block-transfer, mapped-memory, and timing-correction costs without adding unsafe MMIO shortcuts.

Why now: generic Thumb execution is still about 9.9%, decoded Thumb block-transfer about 6.0%, block-transfer stores about 3.1%, ARM block-transfer store support about 2.8%, materialized cycle counting about 2.7%, mapped store-word paths about 2.5-2.6%, and block-transfer timing correction about 1.8%. The easy Thumb load/store and Thumb load/pop proof wins are already done, so this priority should shift toward timing facts and mapped-memory proof reuse.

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

Why now: PID 15424 shows one `vcruntime140.dll` bucket at about 7.8%, plus additional buckets around 3.4%, 2.5%, 1.3%, and 1.2%. `memcpy` is also about 1.6%. That is too large to ignore, but too vague to optimize without attribution.

Tasks:

- Capture a profile with enough native symbol detail to identify the `vcruntime140.dll` calls, or add narrow counters around suspected copy/fill sites.
- Check frame publication, PPU scanline copies, step outcome reset/defaulting, block-transfer proof arrays, cached decode/fetch fact movement, and audio/sample movement before assuming the calls are CPU interpreter overhead.
- If the bucket is `memcpy`/`memset`, measure whether the source is frame-buffer movement, default construction, Vec growth/reset, small-array copies, or mapped memory helpers.
- Only optimize the identified call sites; do not add broad unsafe copy tricks without a clear source and a regression test.

Done when the hot CRT buckets are either mapped to named Rust call sites or disappear under more specific profile symbols.

### Priority 7: Trim Remaining DMA, Step-Outcome, IRQ, And Timing Micro-Costs

Goal: clean up the smaller but broad costs that remain after the higher buckets are under control.

Why now: the idle DMA-summary default bucket is no longer visible in PID 15424, but IRQ-entry delay synchronization, elapsed-cycle advancement, step-outcome default/reset, mapped memory helpers, access-cycle helpers, and smaller timing paths still sit around 1-2%.

Tasks:

- Remove this priority's DMA-default work from the active path unless a new profile shows a named DMA summary bucket again.
- Reduce default construction/reset cost in `GbaMachineStepOutcome` only after the caller-owned outcome path is fully used.
- Look for repeated zeroing/resetting in `GbaMachineStepOutcome::default` and per-step scratch structures.
- Keep IRQ-entry delay and elapsed-cycle helpers simple until a profile isolates repeated work that is not required for hardware-visible timing.
- Do not split these into many tiny helpers until a profile isolates a specific repeated source.

Done when the remaining 1-2% outcome-reset, IRQ-delay, timing, and memory helpers either disappear under larger wins or have a focused counter proving the next concrete slice.

## Measurement Rules

- Treat PID 15424 as the current four-GBA desktop baseline until a complete optimization slice lands.
- Keep an explicit `--gba-count 1` comparison profile nearby when separating per-machine runtime cost from linked topology, compositor, and audio costs.
- Use `app-headless gba-boot-smoke --gba-count 4 --allow-visual-failures` as a quick four-GBA diagnostic probe when measuring linked-stepper timing splits without desktop compositor noise.
- After runtime-boundary work, compare proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, scheduler-boundary lookup, generic runtime flushes, and quiet-window query counts.
- After decode/cursor work, compare cached decoded-instruction lookup, active-tail cursor lookup, block slot lookup, decoded-op slab lookup, fetch-fact reconstruction, and execution-source/address helpers.
- After linked-stepper work, compare helper worker total CPU, `run_linked_session_worker`, `step_machines_into_outcomes`, dispatch/wait splits, and the number of active GBA machines against the refreshed four-GBA baseline.
- After PPU work, compare PPU step/capture, scanline capture, bitmap scanline output/preparation, object visibility cache, object scanline cache, and publication copy/fill costs.
- When `vcruntime140.dll` or `memcpy` exceeds a visible CPU bucket, capture enough symbols or counters to attribute it before treating it as generic emulator work.
- Do not reprofile after every tiny cleanup. Reprofile after a complete priority slice or after a change that should remove an entire class of work.

## Region Fact Execution Model

Goal: converge direct-safe execution, block reuse, runtime-boundary proofs, and memory/timing invalidation into one region-fact model.

Working model:

- Treat the virtual address space as normalized regions with stable base/size identity.
- Attach fact state to each region: direct readable, direct writable, executable, side-effect-free read, side-effect-free write, invalidates code on write, timing class, prefetch/waitstate generation, and hardware-observation hazards.
- Let block/direct-safe executors request proof tokens from this map instead of open-coding address-region checks in every opcode lane.
- Store proof tokens and generation IDs in block plans so stale region facts are rejected cheaply when memory or timing state changes.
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
- Do not optimize only for single-GBA isolation if the four-GBA production desktop baseline remains dominated by linked-session or compositor costs.
- Do not chase unsymbolized CRT buckets until they are attributed to concrete copy/fill/helper call sites.
