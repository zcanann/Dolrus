# GBA Performance Architecture Wins

Status: active CPU performance plan.

This is the plan to get real speed, not prettier counters. Historical checkpoint detail belongs in `session_logs/`; this file is deliberately kept short so the next agent does not continue a dead lane by accident.

Durable architecture lives in `docs/architecture/gba-effect-execution-architecture.md`.

## Current Read

The latest owner profile shows that the emulator is still dominated by instruction-shaped active-tail/direct-safe execution:

- `execute_runtime_safe_active_block_tail_loop`: about 60% total CPU.
- `execute_active_tail_effect_block_run`: about 45%.
- `execute_direct_safe_cursor_span_run`: about 36%.
- `execute_current_trusted_direct_safe_span_step`: about 26%.
- Direct-safe plan execution/proof/preparation/cursor helpers together are a major foreground cost.
- Prepared backends are visible, but they are not yet the dominant execution engine.
- Runtime-window and exact-boundary work are still thousands of foreground decisions per frame.
- PPU/rendering is real work, but CPU execution shape is the larger 10x lever right now.

Conclusion: the current work raised prepared coverage, but did not change the main runtime shape enough. More one-op prepared rows, more cursor probes, more successor carry, and more classification counters are not the 10x path.

## Debug-Speed Position

Full-speed debug-mode GBA is a target, not something to hand-wave away. A 1999 handheld should not need release-only magic to be usable.

The real constraint is that an unoptimized Rust debug build makes deep tiny-call hot loops brutally expensive. That is not a reason to give up; it means the architecture and build profile must stop depending on thousands of small foreground decisions per frame.

Debug-speed work counts when it does one of these:

- Runs larger guest ranges per foreground Rust call.
- Keeps emulation crates optimized in a debug-friendly profile while preserving symbols and debuggability.
- Removes dynamic proof/probe/cursor chains from the normal path.
- Measures debug and release separately, so we stop hiding debug pain behind release smokes.

Debug-speed work does not count when it only shaves a helper inside the old per-op shape.

## Retired From The Active CPU Plan

Do not spend new sessions on these unless they directly feed a prepared-owned block executor:

- Tiny prepared-entry import broadening.
- Active-tail successor carry depth.
- Prefix metadata as an independent plan.
- Foreground executable-span probing that is not a PC-keyed prepared entry lookup.
- Startup parallelism before the foreground executor shape changes.
- Scheduler micro-polish before prepared blocks consume runtime windows as a block contract.
- Counter-only changes that raise prepared share while old-path instructions or quiet-window queries stay flat.

The old docs `arm7tdmi-execution-model-plan.md`, `arm7tdmi-block-prefix-metadata-plan.md`, and `gba-runtime-chunk-scheduler-plan.md` are now supporting/retired notes, not active ladders.

## The 10x Path

The target foreground shape is:

```text
pc/mode/generation
  -> prepared block handle
  -> one runtime-window lease
  -> execute 20-200 summarized effects
  -> one commit of registers, memory, cycles, and exit PC
```

The shape we must escape is:

```text
pc
  -> active-tail cursor
  -> prove/probe/prepare next op
  -> execute one-ish op
  -> service runtime
  -> reconstruct/consume cursor
  -> repeat
```

The block does not have to start heroic. The first win can be boring: a hot straight-line ROM block with register ops and direct-safe memory ops, a static exit PC, and a cheap decline path. What matters is that it is prepared-owned and entered as one executable block, not rediscovered through transient direct-safe span machinery.

## Execution Block Handle Model

The concrete storage shape should move toward a durable execution-block arena:

```text
ExecutionBlockArena
  handle -> prepared executable artifact

Prepared entry table
  {pc, mode, generation} -> ExecutionBlockHandle
```

The PC lookup is unavoidable because guest code can branch anywhere. The win is that a hit returns a durable prepared artifact that can retire a useful range instead of rebuilding active-tail/direct-safe candidates in the foreground.

When analysis proves a group, allocate its execution blocks contiguously where practical. Contiguity is a cache and descriptor win, not the proof itself. The proof still comes from the effect graph: same generation, known footprints, no barriers, compatible runtime-window contract, and deterministic commit behavior.

Parallel work should use a narrow descriptor:

```text
ParallelBlockSpan {
  first_handle: ExecutionBlockHandle,
  count: u16,
}
```

This means "the contiguous execution blocks `first_handle..first_handle + count` were proven safe to execute in parallel." It does not mean any arbitrary adjacent handles are safe. ZII makes handle iteration safe; dependency proofs make execution correct.

Most execution blocks will still run serially. That is fine. A serial `ExecutionBlock` still removes foreground proof/probe/cursor churn. `ParallelBlockSpan` is the later backend for the subset of hot, fat, independent blocks where worker dispatch is profitable.

## Current Implementation Checkpoint

The prepared static path now has the core durable-handle pieces in place:

- `GbaMachineArm7tdmiExecutionBlock` stores register-tape facts, prepared-memory entry facts, and prepared payload handles.
- Static prepared register and memory imports allocate non-dummy execution-block handles.
- Prepared instruction sources carry execution-block handles.
- The foreground step loop resolves an execution block once and builds a `GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract`.
- The prepared static backend enters through `execute_prepared_static_execution_block_entry_run`.
- The backend consumes the execution-block view and payload handles instead of rediscovering payloads by `pc + mode`.
- Old raw PC/mode prepared backend wrappers are test-only compatibility hooks.

This is useful substrate, but it is still one block at a time. The next target is to consume compact handle groups serially before attempting parallel execution.

## Next Code Targets

### 1. Serial PreparedExecutionBlockSpan

Introduce a compact descriptor for a contiguous run of prepared execution-block handles and execute it serially first.

Required properties:

- Use a narrow descriptor such as `PreparedExecutionBlockSpan { first_handle, count }`.
- The first implementation may be serial and same-thread only.
- The span must be emitted only by analysis/import code that knows the blocks are contiguous and same-mode/same-generation.
- Do not treat contiguity as a correctness proof. For the first serial span, require a conservative straight-line/fallthrough chain and reject on branch/event/runtime barriers.
- Build run contracts/views from handles once, then execute through `execute_prepared_static_execution_block_entry_run`.
- Commit the same visible state as executing those prepared blocks one at a time.
- Stop cleanly at the first decline and return the next scalar PC/fallback state.
- Preserve ZII: dummy/zero handles resolve to default no-op/not-a-hit behavior.

Where to start:

- `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_effect_block.rs`
- `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_static_entry_contract.rs`
- `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_prepared_effect_entry_backend.rs`
- `dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/step.rs`

First useful tests:

- A span descriptor with a dummy handle/count returns empty/no-op.
- Two contiguous prepared register-only blocks can be resolved into execution-block run contracts.
- A serial span executes the same final registers/PC/cycles as the existing one-block prepared path.
- A mixed register/memory span either executes conservatively or declines before mutation.

Success is fewer foreground prepared-source decisions for hot straight-line prepared code, not parallelism yet.

### 2. Runtime Window Lease For ExecutionBlock Spans

Execution blocks/spans should ask once for the cycles they intend to retire.

Required properties:

- A prepared block/span receives a max safe cycle window before mutation.
- If the whole span fits, it commits once per deterministic commit boundary.
- If only a profitable prefix fits, it commits that prefix and exits with the next scalar PC.
- If the first op cannot fit, it declines transactionally.
- Exact hardware boundaries remain exact; this is a lease, not a license to step over events.

Success is runtime quiet queries/frame and exact-boundary service falling together.

### 3. ParallelBlockSpan Descriptor

Add the narrow parallel descriptor after the serial span path works.

Required properties:

- `ParallelBlockSpan { first_handle, count }` describes a contiguous proven range in the execution-block arena.
- The span is emitted only when footprints prove read/write independence and no ordering barriers.
- The foreground machine owns time, runtime-window lease, worker dispatch, join, deterministic commit, and final PC.
- The initial executor may run spans serially while preserving the same descriptor and proof.
- Worker dispatch is used only when the span is large enough to beat scheduling overhead.

Success is not "parallel exists." Success is that the same block arena can support serial, memcpy/SIMD, and parallel backends without returning to active-tail discovery.

### 4. Debug-Friendly Perf Profile

Add or tighten a dev profile that keeps the hot emulation crates optimized while retaining debug info.

Required properties:

- Easy command for owner profiling, separate from full release.
- Symbols remain useful.
- GBA core crates do not run through fully unoptimized tiny-call debug hot loops.
- Debug and release smoke output both report the same performance KPIs.

Success is owner-visible debug speed improving without losing the ability to diagnose behavior.

### 5. Delete Or Demote Old Foreground Paths

After prepared execution-block spans own a hot shape, remove the equivalent foreground probe path or demote it to fallback-only.

Required properties:

- No duplicate "maybe this can execute faster" probes in the normal path.
- ZII handles return dummy no-op prepared blocks; dummy lookups are not successes.
- Fallback interpreter remains correct and boring.

Success is simpler profile topology, not more branches inside the old topology.

## Measurement Gate

Keep a change only if at least one of these moves in a real smoke/profile:

- `old_path_instr/frame` falls materially.
- `direct_safe/frame` falls materially.
- `register_only/frame` falls materially.
- `runtime_quiet_queries/frame` falls materially.
- `exact_runtime_boundaries/frame` falls materially.
- The active-tail/direct-safe profile buckets shrink.
- Debug-profile wall-clock speed improves.

Prepared instruction share and payload bytes are useful only when one of the above also moves.

Recommended smoke shape:

```text
cd dolrus
cargo run --release -p app-headless -- gba-boot-smoke --rom "C:\Projects\Dolrus\game_library\gba\1 USA - I-O\Mario & Luigi - Superstar Saga (USA).gba" --duration-seconds 3 --gba-count 1 --step-collection performance-counters --scenario idle --allow-visual-failures --json-out "..\captures\<name>.json"
```

Use four-GBA smoke for production-like sanity. Add a debug/dev-fast smoke once the debug-friendly profile exists.

## Non-Negotiables

- Preserve ARM7TDMI PC/pipeline semantics.
- Preserve visible timing, DMA, IRQ, timer, serial, audio, PPU, low-power, BIOS, cartridge, and self-modifying-code behavior.
- Keep mutable hardware execution single-owner and deterministic.
- Shared/off-thread work may prepare immutable ROM facts only.
- Common effect vocabulary belongs in `emulation-common-effect-graph-representations`; adjacent common analysis/publication transforms belong in `emulation-common-effect-graph-pipeline`; GBA prepared-image construction and execution belongs in `emulation-gba-machine`.
- No new foreground probe lane without a deletion plan for the old lane.
