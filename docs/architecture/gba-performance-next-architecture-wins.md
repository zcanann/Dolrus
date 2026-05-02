# GBA Performance Architecture Wins

This is the active, profile-led short list for GBA performance work. It should be updated after each useful desktop or boot-smoke profile so the next session starts from current heat rather than old momentum.

## Current Profile Read

Latest desktop profile: `app-desktop`, PID 10124, supplied 2026-05-02 after restoring the four-GBA desktop baseline. Treat this as the current four-GBA production-style profile. Use `--gba-count 1` only as an explicit isolation run when separating per-machine runtime cost from linked topology, compositor, and audio costs.

The emulator is still CPU-bound inside the live GBA path. The newest profile makes one point uncomfortably clear: the four-GBA linked topology itself is part of the product cost, not a measurement accident. Helper worker threads dominate total sampled CPU, while the main linked-session worker, runtime-boundary service, ARM7TDMI dispatch, decode/cursor lookups, and PPU scanline work remain the next hot buckets.

Important buckets from the latest profile:

- `runtime_gba_session::runtime_gba_linked_machine_stepper::run_machine_step_worker`: about 73.3% total CPU. This remains the loudest signal: live desktop is spending most CPU in helper GBA machine workers.
- `run_linked_session_worker`: about 24.4%, `GbaLinkedSession::step_into_with_machine_stepper_and_collection`: about 24.2%, and `step_machines_into_outcomes`: about 23.5%. The linked-session coordinator remains hot even after recent publication and small-window cleanup.
- `GbaMachine::step_into_with_collection`: about 96.1%, and `execute_arm7tdmi_instruction_budget`: about 95.9%. The machine hot loop still dominates once the multi-machine topology is accounted for.
- Cached ARM7TDMI execution remains a major CPU bucket: `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint` is about 41.1%, and `execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint` is about 40.8%.
- Runtime-boundary work is still very expensive: `service_runtime_step_cycles_with_proven_quiet_window` about 17.2%, `service_instruction_runtime_boundaries` about 12.7%, `service_recorded_exact_runtime_boundary_cycle` about 8.4%, `service_exact_runtime_boundary_cycle` about 8.0%, `machine_local_runtime_quiet_window` about 6.1%, and `next_non_low_power_scheduler_runtime_boundary` about 5.3%.
- Active-tail/register-only execution is visible: `execute_runtime_safe_active_block_tail_loop` about 12.0%, `execute_register_only_cached_arm7tdmi_active_block_tail_run` about 7.1%, and `execute_register_only_cached_active_block_tail_thumb_run_core` about 3.3%.
- Decode and cursor lookup costs are still worth attacking: cached block decoded-instruction lookup about 3.9%, current decoded-instruction peek about 3.8%, active block tail cursor lookup about 3.3%, decode-cache lookup about 2.4%, block lookup lane/state about 1.1-1.7%, and current execution source lookup about 1.4%.
- Thumb and block-transfer work remains secondary but real: generic Thumb opcode execution about 9.7%, decoded Thumb block-transfer about 5.7%, block-transfer store about 3.0%, block-transfer load about 2.1%, and Thumb load/store about 1.4%.
- PPU visible-frame work is now a clear middle-tier bucket: PPU step/capture about 7.0%, scanline capture about 6.7%, bitmap scanline output about 5.6%, object visibility cache about 2.4-2.5%, and object scanline caching about 2.2%.
- Several unsymbolized `vcruntime140.dll` calls are now large enough to identify before optimizing blindly: about 7.2%, 3.3%, 2.6%, and multiple 1.2% buckets. These may be compiler-emitted copy/fill helpers or runtime library helpers, so the next profile should try to attribute them.
- Desktop shell and audio output are not the primary issue. The UI path is around 1-2%, and WASAPI/rodio output is no longer visible as a top bucket in this profile.

Latest comparable boot-smoke counter read: `Mario & Luigi - Superstar Saga`, idle, 2026-05-02, after adding Thumb load/store joined miss diagnostics, direct-safe Game Pak ROM byte loads, direct-safe signed Thumb register-offset loads, generic runtime flush source/handler splits, narrow branch runtime-proof carry, and cached Thumb block-transfer load proofs. The ROM byte lane converted the previous `immediate_load_byte:game_pak_wait0` direct-safe miss bucket into direct-safe execution: generic Thumb load/store dispatch fell by about 26k instructions, direct-safe memory-plan execution rose by about 26k instructions, and direct-safe memory-plan-missing fell from about 120k to about 94k in `captures/gba-boot-smoke-mario-luigi-2026-05-02-rom-byte-direct-safe.json`. The signed-load slice then wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-signed-thumb-load-direct-safe.json`; the earlier `register_load_signed_byte:unsupported_operation` and `register_load_signed_halfword:unsupported_operation` buckets disappeared from the top miss list, leaving the remaining Thumb load/store misses dominated by IO halfword loads/stores and save/GPIO halfword loads. The no-proof handler split, `captures/gba-boot-smoke-mario-luigi-2026-05-02-no-proof-handler-split.json`, showed generic runtime flushes at 287.6k total: 277.2k no-proof, 10.4k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The branch-proof capture, `captures/gba-boot-smoke-mario-luigi-2026-05-02-branch-runtime-proof.json`, reached visible progress and cut generic runtime flushes to 97.6k: 84.1k no-proof, 13.5k rejected-proof, 2.2k post-DMA forced generic requery, and 0 unsafe-audio forced generic requery. The Thumb block-transfer load-proof cache capture, `captures/gba-boot-smoke-mario-luigi-2026-05-02-thumb-bdt-load-proof-cache.json`, kept four-GBA boot-smoke behavior stable while moving direct-safe Thumb load/pop block transfers off per-word load-region reproving; stores still reprove each write because WRAM stores can invalidate executable code during the same transfer. The no-proof handler leaders are now memory-heavy: `thumb_load_store` 40.0k, `arm_single_data_transfer` 12.5k, `arm_block_data_transfer` 11.7k, `thumb_block_data_transfer` 7.1k, with branch handlers no longer in the no-proof top list. Runtime-boundary pressure remains a core tax, but the branch-specific proof carry removed the largest previous no-proof source without making branches runtime-batched or DMA-quiet. `live_reconcile` remained 0. The single-console linked stepper still reports serial-only stepping with 0 worker dispatches in headless live-session form; keep that as a comparison probe, not the desktop default target.

## Recent Context

Keep this short. Finished implementation details belong in session logs, not in the active architecture win list.

- The four-GBA desktop default is restored, and PID 10124 is the current four-GBA production baseline.
- Single-GBA remains available through `--gba-count 1` / `--gba-machine-count 1` as a comparison and isolation mode.
- `app-headless gba-boot-smoke` now accepts `--gba-count <1-4>` and records linked-stepper wall-clock diagnostic splits for serial stepping, parallel batch time, command dispatch, coordinator machine stepping, result wait, and summed worker machine stepping.
- A 2026-05-02 four-GBA Mario & Luigi idle boot-smoke probe with visual failures allowed wrote `captures/gba-boot-smoke-mario-luigi-2026-05-02-linked-stepper-timing.json`: parallel batch time was about 2.04s, dispatch about 7.0ms, coordinator stepping about 1.82s, result wait about 213ms, and summed worker stepping about 5.48s. This suggests the large worker-thread CPU bucket is mostly real per-machine emulation work, while wait/dispatch still matter enough to guide an adaptive stepping threshold.
- The latest boot-smoke runtime-proof work cut Mario & Luigi 5s idle generic runtime flushes from about 287.6k to about 97.6k; the remaining no-proof leaders are memory-heavy.
- A small ARM core hot-accessor pass forced inlining for `ArmExecutionMode::instruction_width_bytes`, `ArmProgramStatusRegister::execution_mode`, and common `ArmRegisterFile` register/status accessors. Keep watching the next optimized profile to confirm those symbols vanish instead of moving cost elsewhere.
- Direct-safe Thumb load-multiple/pop block-transfer plans now cache their pre-proved load surfaces and validate the cached proofs once before execution. Store block transfers intentionally stay on per-word proof checks because a store inside the transfer can invalidate executable WRAM for a later word.
- The post-instruction DMA path now carries the common no-DMA case as `None` through instruction runtime-boundary service instead of constructing and comparing a diagnostics-heavy idle summary in the instruction loop.

## Active Priority Order

Execute tasks in this order unless a newer profile changes the hot buckets.

### Priority 1: Right-Size Live Linked Machine Stepping

Goal: when multi-GBA sessions are requested, avoid one-size-fits-all worker-thread dispatch. Use the cheapest stepping topology for the current window, machine count, and host situation.

Why now: four-GBA desktop profiling is the production baseline, and helper worker execution is still about 73.3% total CPU. `step_machines_into_outcomes` and `RuntimeGbaLinkedMachineStepper` remain hot enough that even modest dispatch/coordinator wins should show up immediately.

Tasks:

- Make the live machine stepper adaptive beyond the current 256-cycle serial fallback. The threshold should be profile-led and should consider machine count, step window, and whether worker wake/wait overhead dominates actual stepping.
- Consider a coordinator-owned serial or chunked-stepping path for tiny four-GBA windows and helper threads only for larger windows where parallelism wins.
- Use the new boot-smoke linked-stepper timing splits to pick the next serial/parallel cutoff probe, then validate it against the four-GBA desktop profile.
- Avoid spawning helper worker threads for explicit single-machine isolation sessions and for inactive/lazy secondary machines.
- Keep deterministic step order and error propagation identical between serial and parallel stepping.

Done when four-GBA profiles no longer spend a dominant share in helper-thread dispatch overhead for tiny or mostly idle windows.

### Priority 2: Carry Runtime Deadlines Through More Active-Tail And Exact-Boundary Work

Goal: ask once how many CPU cycles are safe before a hardware/runtime boundary, let block/direct-safe execution consume that budget, then service the boundary once.

Why now: runtime-boundary work is still the largest emulation-core tax after the linked topology issue: proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, and scheduler-boundary lookup all remain prominent in PID 10124.

Tasks:

- Focus the next runtime slice on no-proof generic runtime service entries first; the latest handler split showed they dominate generic runtime flushes by far.
- Carry runtime proof context through memory-handler exits that already have direct-safe or active-tail facts: `thumb_load_store`, `arm_single_data_transfer`, `arm_block_data_transfer`, and `thumb_block_data_transfer`.
- Extend carried proven quiet-window reuse across additional active-tail/direct-safe exits that currently fall back to generic runtime service.
- Focus exact-boundary and eventless-prefix reductions on exits that the profile shows around `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, `service_eventless_runtime_advance`, `advance_eventless_runtime_cycles`, `consume_machine_active_cycles`, and `cached_runtime_deadline_cycle_count`.
- Treat `flush_batched_instruction_runtime_cycles_with_proven_quiet_window`, `batchable_instruction_runtime_quiet_window`, `cached_or_refreshed_eventful_runtime_boundary`, and `eventful_runtime_boundary_and_sources` as part of this same slice, not follow-up polish.
- Do not make branch/control-transfer handlers prebatchable as a broad shortcut. A quick branch-batching trial reduced generic runtime counters but changed the Mario & Luigi boot-smoke terminal behavior; any future control-flow batching needs a focused proof for pending DMA activation and exact-boundary ordering.
- Keep scheduler-only deadlines conservative unless a focused regression proves the carried proof covers consumed cycles and all earlier boundaries are checked.
- Reduce repeated calls into `machine_local_runtime_quiet_window`, `next_non_low_power_scheduler_runtime_boundary`, and `cached_or_refreshed_eventful_runtime_boundary` during quiet ROM/WRAM execution.
- Keep low-power wake, active serial/JoyBus, pending DMA/service work, audio replay, diagnostics, and simultaneous uncertain boundaries on conservative paths.

Done when `service_runtime_step_cycles_with_proven_quiet_window`, `service_instruction_runtime_boundaries`, `service_recorded_exact_runtime_boundary_cycle`, `service_exact_runtime_boundary_cycle`, quiet-window queries, eventful-boundary helpers, and generic runtime flushes fall in quiet ROM/WRAM profiles.

### Priority 3: Flatten Cached ARM7TDMI Dispatch, Decode Facts, And Active Block Cursors

Goal: pay cached-dispatch, block lookup, decode-cache, execution-mode, and active-tail cursor costs once per run, not once per instruction-shaped step.

Why now: cached execution is still about 41%, while decode/cursor helpers show several 1-4% buckets. `execution_mode`, `instruction_width_bytes`, `instruction_address_for_execution`, and current execution-source lookup are also visible enough to fold into the same active-tail plan.

Tasks:

- Carry active-tail cursor state farther through register-only, direct-safe, and fallback-safe transitions.
- Keep compact decoded op metadata and fetch/timing facts next to the active-tail cursor so common Thumb/ARM paths do not re-query the decode cache.
- Avoid reconstructing `CachedDecodedInstructionFetchFacts` when the block plan or cursor already owns equivalent compact facts.
- Reduce repeated calls to `instruction_address_for_execution`, `execution_mode`, `instruction_width_bytes`, `arm7tdmi_instruction_execution_source_for_current_execution`, and current decoded-instruction peek during active-tail loops.
- Keep active-tail advancement and post-run cursor validation cheap enough that `advance_active_arm7tdmi_block_tail_cursor_after_run`, `peek_active_arm7tdmi_block_tail_run`, and block-slot state lookups do not replace decode-cache lookup as the new bottleneck.
- Add focused regression coverage for cursor invalidation after executable RAM writes, WAITCNT/prefetch changes, media changes, and control-flow exits.

Done when active-tail cursor lookup, cached decoded-instruction lookup, decode-cache lane lookup, block slot lookup, and decoded-op slab lookup stop appearing as meaningful costs during safe ROM/WRAM block runs.

### Priority 4: Reduce Generic Thumb, Block-Transfer, And Memory Timing Heat

Goal: lower the remaining Thumb dispatch, block-transfer, mapped-memory, and timing-correction costs without adding unsafe MMIO shortcuts.

Why now: `execute_thumb_opcode_with_optional_cached_decoded_instruction` is still about 9.7%, decoded Thumb block-transfer about 5.7%, block-transfer store about 3.0%, block-transfer load about 2.1%, block-transfer timing correction about 1.7%, and mapped load/store helpers are repeatedly visible around 1-3%.

Tasks:

- Profile or count the current top generic Thumb families before adding more direct-safe lanes.
- Investigate whether block-transfer timing correction can reuse compact accumulated timing facts already known by direct-safe block-transfer plans; load-proof reproving is no longer the first direct-safe Thumb block-transfer target.
- Reuse timing-surface facts inside direct-safe and active-tail lanes instead of rematerializing instruction cycle counters for common memory handlers.
- Keep memory-region normalization and mapped load/store dispatch off hot direct-safe paths where region proof already establishes the surface.
- Keep residual `store_multiple_no_pc` IO misses generic unless a focused MMIO contract proves exact behavior.
- Treat the joined miss counters as the gate for further direct-safe Thumb load/store work. The latest Mario & Luigi reads show that ROM byte loads and signed register-offset loads have been handled; remaining hot Thumb load/store misses are mostly IO halfword loads/stores and save/GPIO halfword loads, so keep those conservative unless a focused hardware contract proves exact behavior.
- Keep PC loads, unaligned behavior, save/GPIO/RTC/EEPROM, palette/VRAM/OAM, BIOS, and uncertain cartridge areas conservative.

Done when generic Thumb dispatch, block-transfer helpers, materialized instruction cycle counting, data access timing, mapped load/store dispatch, address normalization, and cartridge-cycle advancement fall below runtime-boundary, cursor/decode, and PPU scanline costs in steady-state profiles.

### Priority 5: Optimize PPU Scanline And Object Visibility Work

Goal: reduce visible-frame capture cost once linked topology and the largest CPU/runtime loops start moving.

Why now: PPU is no longer invisible. PPU step/capture is about 7.0%, scanline capture about 6.7%, bitmap scanline output about 5.6%, object visibility cache about 2.4-2.5%, and object caching about 2.2%.

Tasks:

- Avoid recomputing object visibility caches when OAM and relevant display registers are unchanged for the scanline span.
- Split bitmap-mode and tiled-mode fast paths so each skips irrelevant per-scanline setup.
- Reuse bitmap run/pixel cache state across stable scanlines where display registers and backing memory are unchanged.
- Keep `read_object_attribute_halfword` and bitmap no-object/alpha paths in the measurement loop; they are now high enough to guide whether object-cache or bitmap-cache work should come first.
- Keep capture/publication copies bounded and avoid extra frame-buffer copies in desktop presentation.

Done when PPU step/capture, scanline capture, bitmap output, object visibility caching, and object scanline caching stop appearing as next-tier costs after CPU/runtime work.

### Priority 6: Attribute Unsymbolized CRT And Copy/Fill Costs

Goal: identify whether the hot `vcruntime140.dll` buckets are compiler-emitted copies/fills, Rust/C runtime helpers, profiler attribution artifacts, or specific call-site costs inside our loops.

Why now: PID 10124 shows one `vcruntime140.dll` bucket at about 7.2%, plus additional buckets around 3.3%, 2.6%, and 1.2%. That is too large to ignore, but too vague to optimize without attribution.

Tasks:

- Capture a profile with enough native symbol detail to identify the `vcruntime140.dll` calls, or add narrow counters around suspected copy/fill sites.
- Check frame publication, PPU scanline copies, step outcome reset/defaulting, DMA summaries, and audio/sample movement before assuming the calls are CPU interpreter overhead.
- If the bucket is `memcpy`/`memset`, measure whether the source is frame-buffer movement, default construction, Vec growth/reset, or mapped memory helpers.
- Only optimize the identified call sites; do not add broad unsafe copy tricks without a clear source and a regression test.

Done when the hot CRT buckets are either mapped to named Rust call sites or disappear under more specific profile symbols.

### Priority 7: Trim DMA, Step-Outcome, And Remaining Micro-Costs

Goal: clean up the smaller but broad costs that remain after the higher buckets are under control.

Why now: DMA service, default construction/reset, register reads, IRQ-entry delay synchronization, elapsed-cycle advancement, and smaller memory-map helpers each show around 1-3%. They are too broad to chase first, but they will matter after the top buckets move.

Tasks:

- Reduce default construction/reset cost in `GbaMachineStepOutcome` and remaining DMA service summaries only after the caller-owned outcome path is fully used.
- Look for repeated zeroing/resetting in `GbaMachineStepOutcome::default`, remaining DMA summary construction paths, and per-step scratch structures.
- Keep IRQ-entry delay and elapsed-cycle helpers simple until a profile isolates repeated work that is not required for hardware-visible timing.
- Do not split these into many tiny helpers until a profile isolates a specific repeated source.

Done when the remaining 1-3% DMA, outcome-reset, IRQ-delay, register, timing, and memory helpers either disappear under larger wins or have a focused counter proving the next concrete slice.

## Measurement Rules

- Treat PID 10124 as the current four-GBA desktop baseline until a complete optimization slice lands.
- Keep an explicit `--gba-count 1` comparison profile nearby when separating per-machine runtime cost from linked topology, compositor, and audio costs.
- Use `app-headless gba-boot-smoke --gba-count 4 --allow-visual-failures` as a quick four-GBA diagnostic probe when measuring linked-stepper timing splits without desktop compositor noise.
- After linked-stepper work, compare helper worker total CPU, `run_linked_session_worker`, `step_machines_into_outcomes`, and the number of active GBA machines against the refreshed four-GBA baseline.
- After runtime-boundary work, compare proven-window service, instruction boundary service, exact-boundary service, quiet-window lookup, scheduler-boundary lookup, generic runtime flushes, and quiet-window query counts.
- After decode/cursor work, compare cached decoded-instruction lookup, active-tail cursor lookup, block slot lookup, decoded-op slab lookup, `execution_mode`, and `instruction_width_bytes`.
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
