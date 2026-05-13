# GBA Effect Execution Architecture

Status: durable architecture handoff.

This document is the starting point for agents working on GBA CPU performance. Read it with `README.md`, `docs/architecture/dependency-rules.md`, and the two newest session logs. The active execution plan is `docs/architecture/plans/gba-performance-next-architecture-wins.md`.

## Goal

Move ARM7TDMI foreground execution from instruction-shaped emulation toward executable effect blocks built from analyzed ARM/Thumb code:

```text
real guest {pc, mode}
  -> prepared effect entry lookup
  -> cheap guards
  -> execute summarized effects
  -> commit cycles, registers, memory, and real guest PC
```

The speed gain must come from doing less foreground work per guest instruction. A change that increases counters but keeps old-path work and runtime-boundary tax high is not a win.

If a future performance target still needs an order-of-magnitude improvement, treat this as an execution-representation problem rather than a tuning problem. Prepared effect blocks must become the primary CPU engine:

```text
pc/mode -> prepared block -> run a large summarized effect range -> commit exit
```

Instruction-by-instruction execution, active-tail cursor execution, and transient direct-safe proof/probe paths should become fallback paths for unsupported, eventful, self-modifying, or not-yet-lowered code. The 10x path is larger prepared IR blocks, block-level runtime-window contracts, memory-region-specialized direct surfaces, and shared same-ROM lowered facts across machines. Host-side codegen can be considered later, but only after those IR and guard contracts are stable.

The durable machine-side artifact should be an `ExecutionBlock`: a generational arena-backed prepared executable unit addressed through a handle. PC lookups remain fundamental because guest code can branch anywhere, but a hit should return an execution-block handle, not a request to rediscover a transient cursor span.

## Current Reality

As of the latest recorded performance captures, prepared execution is no longer only a 1% curiosity, but the emulator is still not getting the runtime win the architecture is meant to deliver. The important remaining signals are still old-path instructions/frame, runtime quiet-window queries/frame, exact runtime boundaries/frame, and whether prepared entries execute real payloads instead of hidden interpreter work.

Earlier captures showed the original 1% prepared-instruction problem:

```text
commit 5ce1959b Raise conservative GBA block span cap
capture captures/gba-boot-smoke-mario-luigi-conservative-block64-2026-05-08.json
```

Important current KPI block:

```text
PERF_RELEVANCE verdict=prepared_effects_not_performance_relevant
PERF_RELEVANCE why=584.40B/frame, 30778.66B/s, prepared_instr_share=1.08%, old_path_instr/frame=12777.15, old_path_instr_per_payload_byte=21.86, runtime_quiet_queries/frame=3859.17
PERF_RELEVANCE old_path instructions_per_frame=12777.15 register_only_per_frame=8889.18 direct_safe_per_frame=3853.70 residual_generic_per_frame=34.27
PERF_RELEVANCE runtime_tax quiet_queries_per_frame=3859.17 exact_runtime_boundaries_per_frame=1763.06
```

Original interpretation:

- Prepared effects are being entered, but they are only about 1% of instruction volume.
- Old-path execution still handles about 12.8k instructions/frame.
- Runtime-window/quiet-query tax is still thousands of queries/frame.
- Most old-path work is register-only and direct-safe active-tail execution.
- Prepared block payload exists, but the backend is still too old-shaped to pay off.

Since that capture, the repo has moved structurally and has also raised prepared coverage with real prepared register, direct-memory, block-memory, and bulk-memory payloads. Cached prepared interpreter fallbacks and diagnostic-only foreground prepared side paths have been removed. Startup/refinement construction still has a partitioned worker-pipeline plan in `docs/architecture/plans/gba-effect-block-parallel-build-plan.md`, but the latest runtime profile shifts the immediate priority back to foreground execution shape. Boot time is good enough for now; the hot loop still spends too much time proving, probing, preparing, and consuming active-tail/direct-safe cursor state one op at a time.

The serial prepared-effect pipeline established this shape:

```text
completed common effect group snapshot
  -> GBA serial handoff
  -> serial executor decision
  -> serial bulk execution plan
  -> serial bulk execution outcome
```

That pipeline is now architecture substrate, not the headline plan. Future work should use it to build larger prepared-owned effect groups, but the immediate scaling gap is that startup/refinement construction is still too serial and too coarse.

## What Exists

Useful infrastructure already exists:

- Static effect graph analysis in `runtime-gba-session`.
- Shared prepared entry keys in `emulation-common-effect-graph-representations` via `EffectGraphPreparedEntryKey` for `{entry_address, instruction_set, executable_region_generation}`; GBA maps ARM/Thumb mode into this common key at the machine boundary.
- Shared prepared-register entry contracts in `emulation-common-effect-graph-representations` via `EffectGraphPreparedRegisterEntryContract`; GBA import wrappers can preserve console-specific ergonomics while carrying common register-block contract payloads.
- Shared prepared-memory entry classification in `emulation-common-effect-graph-representations` via `EffectGraphPreparedMemoryEntryKind`; runtime analysis should use this common vocabulary rather than GBA-local backend enums.
- Shared prepared-memory entry contracts in `emulation-common-effect-graph-representations` via `EffectGraphPreparedMemoryEntryContract`; GBA import wrappers can preserve console-specific ergonomics while carrying common contract payloads.
- PC-keyed static prepared register entries.
- GBA-owned prepared register payload storage for the first executable small Thumb address/data-processing op tapes.
- PC-keyed static prepared block-memory/dense-memory entries.
- Prepared backend modules for direct memory, dense/bulk memory, and several ARM/Thumb block transfer shapes.
- Prepared direct-memory payloads distinguish layout-executable memory ops from opcode-direct memory ops, so Thumb/ARM PC-relative literal, register-offset, signed-load, ARM subtract-offset, and conservative ARM single/halfword transfer writeback/post-index semantics do not get flattened into unsafe base-plus-immediate layout execution.
- Prepared payload/relevance metrics in `app-headless gba-boot-smoke --step-collection performance-counters`.
- Runtime quiet-window proof plumbing.
- Shared ROM block/decode caches.
- ZII-style handles in common arenas: zero/default handle should yield a dummy no-op object instead of forcing null checks.
- GBA execution blocks now carry prepared register/memory entry facts and prepared payload handles.
- The prepared static foreground path now builds execution-block run contracts and enters a unified execution-block backend entry.

Current code locations:

- Effect graph analysis: `dolrus/source/runtime/runtime-gba-session/src/runtime_gba_effect_graph_startup_analysis.rs`
- Execution block table/payload handles: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_effect_block.rs`
- Prepared static run contracts: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_static_entry_contract.rs`
- Prepared entry lookup/proof source: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/step/instruction_runtime_proof.rs`
- Main step loop: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/step.rs`
- Active-tail direct-safe/register-only fallback execution: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/step/active_tail_execution.rs`
- Prepared direct-memory backend: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_direct_memory_backend.rs`
- Prepared dense/bulk-memory backend: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_dense_memory_backend.rs`
- Prepared block-memory backend: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_block_memory_backend.rs`
- Prepared register backend: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_register_backend.rs`
- Prepared effect group GBA payload vocabulary: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_payload.rs`
- Prepared effect group serial build plan: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_serial_build_plan.rs`
- Prepared effect group serial handoff: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_serial_handoff.rs`
- Prepared effect group serial decision: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_serial_decision.rs`
- Prepared effect group serial bulk execution plan: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_serial_bulk_execution_plan.rs`
- Prepared effect group serial bulk execution outcome: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_serial_bulk_execution_outcome.rs`
- Prepared effect group serial executor: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_group_serial_executor.rs`
- Transitional direct-safe helper core: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_execution.rs`
- Block cache and warmup: `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_block_store.rs`
- KPI reporting: `dolrus/source/app/app-headless/src/boot_smoke_command.rs`

## Current Runtime Priority

The latest long-run execution profile shows prepared execution is present, but the runtime hot path is still organized around active-tail/direct-safe span helpers:

```text
active-tail cursor
  -> optional executable span observation
  -> direct-safe plan proof / successor prep
  -> one or a few direct-safe steps
  -> cursor consumption / runtime-window service
  -> repeat
```

That is better than pure instruction-by-instruction emulation, but it is not yet the target prepared-effect model. High-value work should move this toward:

```text
EffectEntryKey { entry_pc, mode, generation }
  -> prepared-owned run contract
  -> one guard/runtime-window decision
  -> execute many effects
  -> one run-step commit
```

Current high-value tasks, in order:

1. Add a serial prepared execution-block span descriptor over contiguous handles and execute it through the existing execution-block backend entry.
2. Give execution blocks/spans a runtime-window lease so quiet-window and exact-boundary work is a run-level cost.
3. Promote profitable bulk/memcpy/SIMD-shaped payloads behind the same execution-block/span descriptor.
4. Add a proven `ParallelBlockSpan` only after the serial span descriptor works and footprints/barriers prove independence.
5. Delete or demote equivalent active-tail foreground probes once a prepared-owned path handles the shape.
6. Add a debug-friendly optimized emulation profile so debug usability is measured and improved directly.

The important invariant is "fewer foreground questions per retired guest instruction." A counter-only or import-only change is not enough unless it removes old-path instructions or runtime-boundary work.

## What Failed

Do not repeat these unless the underlying backend shape has changed.

### More Tiny Prepared Entries

Adding more one-op or near-minimum prepared rows can make prepared counters look better while runtime speed relevance stays bad or gets worse.

Rejected examples:

- Importing additional analyzed block-transfer rows increased payload but hurt four-GBA live behavior.
- Importing register-only suffixes after memory effects raised prepared instruction share but worsened old-path/frame and quiet-query/frame.
- Importing generic memory-effect blocks through the old direct-memory prepared backend raised prepared hits but worsened runtime relevance.

Rule: do not chase prepared hit count alone. Prepared work must reduce old-path instructions/frame or runtime tax/frame.

### Prepared Chaining Through Old Runtime Proofs

Chaining adjacent prepared runs inside the current step loop slightly reduced quiet-window queries, but it blew up rejected runtime proofs and generic runtime work. It was backed out.

Rule: branch/control-flow batching must come from graph summaries lowered to prepared blocks with explicit stop reasons, not from ad hoc step-loop chaining.

### Active-Tail Side Probes

The old shape:

```text
current PC -> decoded block / active-tail cursor -> optional metadata -> old direct-safe/register helper
```

is not the target architecture. It has produced large probe counts and little owner-visible payoff.

Rule: a foreground metadata probe is only justified when it selects an executable PC-keyed prepared entry or a cheap fallback. Otherwise delete, demote, or avoid it.

## Target Architecture

Foreground ROM execution should converge on:

```text
EffectEntryKey { entry_pc, mode, executable_region_generation }
  -> EffectEntryHandle
  -> ExecutionBlockHandle
  -> ExecutionBlock
  -> RuntimeWindow
  -> EffectBackend
```

The guest PC remains architecturally real. Internal handles may represent prepared entries, but must not corrupt the guest-visible PC or ARM7TDMI pipeline-biased PC semantics.

Prepared blocks must state:

- entry PC and mode.
- executable region id/generation.
- static exit PC, dynamic exit descriptor, or interpreter fallback.
- PC read/write contract.
- register read/write masks.
- memory read/write dependency requirements.
- effect footprints: register reads/writes, memory ranges, IO domains, and any host-visible scratch/output buffers touched by each lowered op.
- ordering barriers: MMIO, DMA-visible memory, IRQ/timer/audio/serial boundaries, low-power transitions, uncertain cartridge behavior, self-modifying writes, and any unresolved alias proof.
- runtime-window/cycle requirement.
- stop reasons: event boundary, DMA, IRQ, low-power, PC load, stale proof, self-modifying write, unsupported side effect.

ZII applies: a zero execution-block handle returns a dummy no-op block. A dummy lookup is not a hit and must not be counted as success.

When analysis proves a group of related execution blocks, the machine may allocate them contiguously. Contiguity enables compact descriptors and cache-friendly scheduling, but it is not itself a correctness proof. Correctness comes from the effect footprints, generation checks, barrier records, runtime-window requirements, and commit contract.

## Backend Direction

The next worthwhile backend is not "more entry rows." It is a prepared-owned executor that avoids old per-instruction helper shape.

Backend priority:

1. `RegisterBlock`: compact straight-line register effects, static exit PC.
2. `DirectMemoryBlock`: register effects plus direct-safe memory effects with cheap guards.
3. `BulkMemoryBlock`: memcpy/fill/table-init/block-transfer when one fat op replaces many original instructions.
4. `ParallelBlockSpan`: `first_handle + count` descriptor for contiguous execution blocks already proven independent by footprints/barriers.
5. `RuntimeBoundaryStop`: explicit stop/service point for DMA, IRQ, PPU/APU/timer/serial/low-power boundaries.
6. `InterpreterFallback`: exact original behavior for unsupported or eventful blocks.

The legacy prepared direct-memory fallback still calls old cached/direct-safe helpers. The newer layout-aware direct-memory path and dense/block backends now live outside the ARM7TDMI execution monolith, and prepared direct-memory entries can carry compact register ops plus multiple direct memory ops. Payloads now mark when a memory op must use opcode semantics instead of the aggregate layout executor; this is the route for Thumb literal loads and other shapes where PC alignment, register offsets, or signed-load transforms matter. The useful direction remains whole prepared-owned runs with static exits, not one-off foreground probes.

## Escape-Hell Contracts

The 1% prepared-instruction problem is mostly blocked by missing proof vocabulary, not by lack of isolated opcode handlers. Stub the shared machinery early so new backend work has somewhere coherent to land:

- `EffectGraphPreparedInlineDecision`: a per-callsite inline/reject contract. A callee can be inlined into caller A while the same callee remains rejected from caller B because the caller-specific facts differ.
- `EffectGraphPreparedInlineRejectionReason`: stable stop reasons for failed inlining attempts such as unknown target, mutable region, dynamic return, event boundary, unsupported instruction, missing memory proof, call-depth cap, and instruction-budget cap.
- `EffectGraphPreparedVectorLanePlan`: a common lane-fit contract for dense prepared effects. It records copy/fill kind, 16/32/64-byte lane width, full-lane count, tail bytes, alignment requirements, and overlap safety. Console backends choose the actual scalar/SIMD/memcpy implementation later.
- `EffectGraphBulkMemoryPlan` now carries the vector lane plan for dense copy/fill blocks, so startup/runtime imports preserve lane-fit proof alongside the existing bulk semantics.
- `EffectGraphEffectFootprint` records describe each lowered op's read/write domain, range, identity, and barrier mask. This is the common dependency vocabulary needed for memcpy/SIMD selection, inlining, and eventual thread-pool scheduling.
- `EffectGraphEffectFootprintCompositionDecision` compares two footprint sets and classifies them as no-op, parallel-candidate, ordered dependency, or barrier dependency. Keep this decision common so serial fusion, memcpy/SIMD lowering, and future parallel regions do not grow console-local alias logic.
- `EffectGraphPreparedEffectGroupPlan` is the common serial grouping contract for already-lowered prepared effects. It accepts footprint sets, tracks whether adjacent effects are ordered or parallel candidates, and rejects barrier crossings. This is intentionally CPU-neutral so GBA/ARM and future GC/Wii/PowerPC effect paths share dependency grouping vocabulary while keeping console timing and hardware side effects local.
- `EffectGraphPreparedEffectGroupSnapshot` is the immutable, bounded member payload produced from a prepared-effect group plan. It preserves accepted member footprints and transition counts without owning ARM/GBA or PowerPC/GC payload handles.
- `EffectGraphPreparedEffectGroupMemberPayloadRef` is the common abstract member reference. It records a payload kind, opaque payload identity, and source-instruction count without importing console-specific backend handles into common grouping code.
- `EffectGraphPreparedEffectGroupBackendChoice` classifies a completed group snapshot as no-op, single member, serial ordered chain, parallel candidate region, or mixed dependency region. This is a shared planning contract; console machine crates still choose the actual scalar, memcpy, SIMD, or thread-pool backend.
- `EffectGraphPreparedEffectGroupAppendSummary` records the CPU-neutral grouping outcomes: no-op, group start, parallel append, ordered append, barrier rejection, footprint-capacity rejection, and group-capacity rejection. Console runtimes may surface this as diagnostics, but the vocabulary stays shared so future PowerPC/GC lowering can ask the same "what stopped this from becoming a larger executable region?" question.
- GBA active-tail prepared bulk execution now finalizes common group snapshots when a prepared bulk group is broken by non-bulk work or by a rejected append. This path is explicitly named diagnostic-only because active-tail prepared bulk members have already committed individually; it establishes the boundary where a later executor can consume a completed serial/parallel candidate region before member-level mutation.
- GBA diagnostics classify each finalized prepared bulk group snapshot with the common backend-choice vocabulary so the KPI stream can show whether groups are singletons, serial chains, parallel candidates, or mixed regions.
- GBA serial prepared-effect groups now have console-specific pipeline stages after common grouping: `SerialHandoff`, `SerialDecision`, `SerialBulkExecutionPlan`, and `SerialBulkExecutionOutcome`.
- `SerialDecision` separates no-op groups, executable bulk-memory groups, and unsupported payload groups before any executor path is considered.
- `SerialBulkExecutionPlan` copies executable fill/copy member payloads into a bounded plan, exposes ZII-style default no-op payload access for out-of-range members, and derives fill/copy/byte counts from copied payloads rather than duplicate aggregates.
- `SerialBulkExecutionOutcome` is the validation/execution result consumed by counters. The GBA serial bulk memory commit path now revalidates direct-safe fill/copy surfaces, commits scalar or vector-lane chunks, invalidates destination ranges, and reports rejected outcomes through the same vocabulary.
- Static prepared bulk fill/copy runs and active-tail prepared bulk fill/copy runs both lower into a one-member serial bulk plan before committing memory. The old dense-memory commit helpers were removed so prepared bulk mutation has one executor owner.
- The one-member serial bulk commit bridge now lives with the prepared-effect serial bulk modules instead of inside the dense-memory backend. Dense-memory execution remains responsible for timing, PC advancement, and register writeback, while commit-plan construction and outcome handling stay with the serial bulk pipeline.
- Prepared bulk fill/copy executable payload contracts now live in `arm7tdmi_prepared_bulk_execution.rs`, separate from guarded bulk-plan preparation and the active-tail executor. `arm7tdmi_bulk_memory_plan_execution.rs` should decide whether a guarded plan can become a prepared fill/copy; prepared execution modules should consume the resulting contracts.
- Prepared active-tail bulk fill/copy runs now share `GbaMachineArm7tdmiPreparedBulkRuntimeContract` in `arm7tdmi_prepared_bulk_runtime_contract.rs` for the first cursor, source-instruction count proof, execution mode, source address, max-cycle budget, serial member payload reference, current-execution validation, prepared instruction timing lookup, cursor advancement, and run-step construction. It still wraps the old active-tail cursor, but it gives the next timing/proof extraction one prepared-owned contract to replace instead of shape-local fields and side-channel budget arguments.
- Active-tail prepared bulk fill/copy execution now lives in `arm7tdmi_prepared_bulk_active_tail_backend.rs`, separate from static dense-memory entry execution. Static dense runs and runtime active-tail runs still share prepared fill/copy shapes and serial bulk commits, but their scheduling/proof responsibilities are no longer mixed in one backend file.
- Static prepared register, direct-memory, block-memory, table-init, and static bulk entries now use `GbaMachineArm7tdmiPreparedStaticEntryContract` for the entry source, max-cycle budget, source op count, per-op static instruction source, per-op timing lookup, exit validation, and run-step construction. Cached prepared interpreter fallbacks have been removed: a prepared entry must execute a real prepared-owned backend or decline cheaply to normal execution without counting hidden instruction replay as prepared work.
- `app-headless` diagnostics now expose `serial_decisions=[...]` and `serial_bulk_plan={}/{}/fill:{}/copy:{}/bytes:{}/source_instr:{}`. These are readiness signals, not speed wins by themselves.

These are contracts, not permission to JIT arbitrary ARM. The intended progression is:

```text
per-callsite facts
  -> inline/reject decision
  -> flattened effect block candidate
  -> alias/region proof
  -> effect footprints and barrier records
  -> footprint composition decisions
  -> serial prepared-effect group plan
  -> console-specific handoff and execution decision
  -> memcpy, vector lane plan, scalar prepared op tape, or parallel region plan
  -> console-specific prepared payload
  -> console-specific execution outcome
```

Use them to unblock high-payoff shapes:

- Inline through immutable ROM leaf calls when the callsite proves target, return address, event boundaries, and memory effects.
- Turn repeated read/write chains into copy/fill/table-init/block-memory contracts when alias and region proofs are good enough.
- Prefer `memcpy`/bulk copy for pure movement once a whole range is proven direct-safe and non-overlapping.
- Prefer SIMD only for dense lane-wise transforms such as arithmetic/color/sample/vector math where the op is not merely a copy.
- Treat parallel execution as a long-term prepared-block backend: independent effect ops may run on a host thread pool only after their footprints prove disjointness and their barriers prove that emulated hardware ordering remains deterministic. Commit order must remain architecturally correct.
- Keep rejected candidates visible by reason so the KPI story says what proof is missing instead of just reporting a tiny prepared share.

## Parallel Effect Regions

Parallelizable effect blocks are a future executor mode, not a foreground shortcut. The foreground machine should never launch speculative work because a block "looks independent." It may only execute a pre-lowered parallel region whose shared proof says:

- every op's read/write footprint is known.
- write/write and read/write conflicts are absent or explicitly ordered.
- no op crosses an MMIO, DMA, IRQ, timer, serial, audio, low-power, cartridge, or self-modifying-code barrier.
- the total byte/op count is large enough to beat thread-pool dispatch overhead.
- result publication can be committed in deterministic ARM-visible order.

The compact machine descriptor for this should be:

```text
ParallelBlockSpan {
  first_handle: ExecutionBlockHandle,
  count: u16,
}
```

It means the contiguous arena range `first_handle..first_handle + count` has already been proven parallel-safe. ZII makes handle iteration safe; it does not make the range semantically parallel. The span must carry or reference the generation, footprint, barrier, runtime-window, and deterministic-commit proof that made the range legal.

The initial implementation should keep these regions serial while preserving the dependency metadata. Once serial correctness is boring, the same `ExecutionBlock` payload can choose between scalar, `memcpy`, SIMD, or thread-pool execution without changing the analysis contract.

## Planned GBA Cohorts

Startup has two different ownership modes. A known cohort, such as a TAS playback that declares four GBA participants before boot, may share one immutable ROM analysis generation and one prepared static table across every matching machine. Per-machine state must remain limited to mutable hardware state, runtime reject/success feedback, and late refinement that has not yet been published. A late unknown participant must be able to come online independently: if its ROM identity matches a published generation it can attach to the shared artifacts, otherwise it builds its own generation without blocking the existing session.

## Next Work

The next agent should start from `docs/architecture/plans/gba-performance-next-architecture-wins.md`. Do not add another counter-only/import-only change unless it produces a larger real executable payload or removes foreground old-path/runtime-window work.

Recommended next bundle:

1. Find the hottest active-tail/direct-safe shapes that still execute as transient spans even though startup analysis can see them.
2. Lower one such shape into a PC-keyed prepared-owned `ExecutionBlock` with a single run-step commit.
3. Make that payload decline cheaply when its runtime-window/cycle budget cannot cover the run.
4. Preserve the startup/refinement build plan as the next build-time lane, but do not treat startup parallelism as a gate before runtime execution-block work.
5. Judge wins by reduced old-path instructions/runtime-boundary queries and simpler foreground control flow, not only prepared payload bytes or imported-row count.

Prepared-owned runtime contracts, direct-memory composition, bulk/table-init/block-memory payloads, memcpy/SIMD selection, and host-parallel regions all remain useful, but they should converge on PC-keyed execution-block handles and shared range-worker publication instead of growing as isolated foreground probes.

Minimal acceptable first mutating serial bulk executor:

- immutable ROM Thumb entry.
- straight-line only.
- no PC write.
- no branch.
- no MMIO side effects.
- direct-safe WRAM/VRAM/palette/OAM reads or writes only where existing direct-safe surfaces can cheaply prove safety.
- fill or copy member carries explicit lowered operands; no hidden decode in the executor.
- serial group outcome commits a single source-instruction count/cycle/static-exit shape.
- static exit PC.

Do not start by supporting every ARM/Thumb memory shape. Start with one hot shape and make the foreground execution shape right.

## Measurement

Use this command shape for isolation:

```text
cd dolrus
cargo run --release -p app-headless -- gba-boot-smoke --rom "C:\Projects\Dolrus\game_library\gba\1 USA - I-O\Mario & Luigi - Superstar Saga (USA).gba" --duration-seconds 3 --gba-count 1 --step-collection performance-counters --scenario idle --allow-visual-failures --json-out "..\captures\<name>.json"
```

Use a four-GBA smoke for production-like sanity:

```text
cd dolrus
cargo run --release -p app-headless -- gba-boot-smoke --rom "C:\Projects\Dolrus\game_library\gba\1 USA - I-O\Mario & Luigi - Superstar Saga (USA).gba" --duration-seconds 3 --gba-count 4 --step-collection performance-counters --scenario idle --allow-visual-failures --json-out "..\captures\<name>.json"
```

Important KPI lines:

- `PERF_RELEVANCE verdict`
- `prepared_instr_share`
- `old_path_instr/frame`
- `register_only/frame`
- `direct_safe/frame`
- `runtime_quiet_queries/frame`
- `exact_runtime_boundaries/frame`
- `prepared_payload bytes/frame`
- `prepared_fallback_rate`

Keep changes that reduce runtime work. Revert changes that only make prepared counters prettier.

Do not report startup/load time as a performance KPI. Work before `T=0` may be expensive if it simplifies foreground runtime.

## Verification

For Rust changes:

```text
cd dolrus
cargo test --workspace
```

For doc-only changes, workspace tests are not required, but say so in the session log or final response.

## Guardrails

- Do not parallelize mutable GBA hardware ordering.
- Shared/off-CPU work may prepare immutable ROM facts only.
- Foreground emulation must not wait for background proof work.
- Keep BIOS, MMIO, save/GPIO/RTC/EEPROM, palette, VRAM, OAM, PC loads, DMA, IRQ, serial/link, audio, low-power wake, and uncertain cartridge behavior conservative.
- Do not add more narrow direct-safe opcode variants unless they feed prepared-owned execution.
- Do not spend another session on active-tail/cursor/decode micro-trims unless the change creates or consumes a prepared block and moves runtime KPIs.
- Shared graph infrastructure belongs in `emulation/emulation-common/*`; GBA-specific lowering/execution belongs in `emulation/gba/*`; runtime publication/import orchestration belongs in `runtime/*`.

## Success Criteria

The architecture is paying off only when smoke output shows:

```text
prepared_instr_share rising materially
old_path_instr/frame falling materially
runtime_quiet_queries/frame falling materially
prepared_fallback_rate near zero
four-GBA smoke still VisibleProgress
```

The first meaningful target is not 100% prepared execution. It is a visible reduction in old-path register-only/direct-safe instructions and runtime-window tax from a prepared-owned effect executor.
