# GBA Performance Architecture Wins

Status: active CPU performance recovery plan.

This plan supersedes older prepared-entry broadening, active-tail metadata, runtime-scheduler polish, and build-parallelism plans. The current profile shows that Dolrus slowed down because it is paying for the old instruction-shaped execution path and the new prepared/effect-block machinery at the same time.

Durable prepared-execution architecture lives in `docs/architecture/gba-effect-execution-architecture.md`. Session detail belongs in `session_logs/`.

## Current Profile Read

The latest owner profile is the current ground truth:

- `GbaMachine::step_into_with_collection`: about 87% total CPU.
- `execute_runtime_safe_active_block_tail_loop`: about 53%.
- `execute_active_tail_effect_block_run`: about 43%.
- `execute_direct_safe_cursor_span_run`: about 37%.
- `execute_current_trusted_direct_safe_span_step`: about 28%.
- `import_static_arm7tdmi_prepared_payload_entries`: about 8%.
- `import_static_prepared_entries_from_cached_block_runs`: about 7%.
- `static_prepared_mut` / `Arc::make_mut`: about 4%.
- Static prepared table drops, `Vec` growth, arena inserts, allocator calls, and `vcruntime`/`ntdll` memory routines are visible in the profile.

Diagnosis:

```text
The foreground path is still proving, preparing, importing, cloning, allocating, and then often falling back.
That is not executable effect-block architecture.
```

The target hot path is:

```text
pc/mode/generation
  -> execution block handle
  -> cheap guard/lease
  -> execute prepared artifact
  -> commit or fall back
```

Anything else in the steady-state foreground path is suspect until proven necessary.

## Non-Negotiable Hot-Path Rules

These rules are hard requirements for all remaining CPU performance work:

- No prepared imports from the foreground instruction step.
- No analysis, lowering, payload construction, or "maybe prepare this now" work in the foreground step.
- No `Arc::make_mut`, clone-on-write, or shared-table mutation in `GbaMachine` execution.
- No `Arc` inside the machine-owned prepared execution image unless the data is immutable and never COW-mutated by execution.
- No arena growth in steady-state execution. Arenas are pre-reserved during image build/import or grow only at generation publication boundaries.
- No micro arenas for every tiny payload family if one coarse prepared-image arena or a few role-specific arenas can hold adjacent data with handles.
- No heap allocation, `Vec` growth, boxed page churn, formatting, sorting, or dedup in a successful prepared-block execution.
- No foreground probe lane without a deletion plan for the older lane it replaces.
- No "prepared share" victory unless old-path instructions, active-tail/direct-safe CPU, runtime quiet queries, or wall time also falls.

ZII remains the handle model:

- zero/dummy handles resolve to default no-op/not-a-hit instances.
- callers may operate on dummy instances safely.
- dummy handles are not successes and must not trigger imports.

## Recently Completed: Remove Hot-Path Prepared Mutation

This work is complete enough that it should not remain the active priority. Keep the invariants enforced, but do not spend more sessions here unless profiling shows a regression.

### 1. Kill `Arc::make_mut` For Static Prepared Tables

Completed:

- `GbaMachineArm7tdmiExecutableEffectBlockTable::static_prepared_mut` no longer calls `Arc::make_mut`.
- shared ROM block metadata is immutable after publication.
- warmup/preproof marks are machine-local instead of shared COW mutation.
- `rg -n "Arc::make_mut" dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine -g "*.rs"` returns no matches.

Target shape:

```text
GbaMachineArm7tdmiPreparedExecutionImage {
  generation,
  execution_blocks,
  payload_storage,
  pc_mode_pages,
  runtime_feedback,
}
```

The image is machine-owned mutable state while building/importing, then execution reads it without COW. Shared ROM analysis may be `Arc`, but machine execution must not mutate shared `Arc` state.

Regression gate:

- `static_prepared_mut` is gone or no longer calls `Arc::make_mut`.
- Importing a new analysis generation swaps or appends a prepared image explicitly.
- Steady-state execution does not clone or drop prepared tables.
- Profile no longer shows static prepared COW/drop as a material cost.

### 2. Stop Hot-Path Imports From Cached Block Runs

Completed:

- startup/static warmup imports stream into the machine-owned prepared image outside normal foreground instruction execution.
- foreground prepared entry import from cached block runs was removed from active stepping.
- fast paths now choose prepared lookup or fallback instead of preparing as a side effect.

Target shape:

```text
foreground:
  lookup prepared handle
  if hit: execute
  else: fallback interpreter/direct-safe path

background/startup/refinement:
  analyze immutable code
  build imports in staging buffers
  publish/import generation outside the instruction loop
```

Regression gate:

- A prepared miss never imports as a side effect of stepping one instruction.
- Cached block compilation may record facts for later analysis, but it does not mutate prepared execution images in the foreground path.
- Boot smoke/profile shows import functions disappear from the per-frame hot path.

## Active Priority: Make Foreground Dispatch Boring

The current profile has moved from import/COW cost to proof/probe cost. The foreground path still pays too much for active-tail/direct-safe probing, per-member prepared guards, runtime quiet-window queries, and exact-boundary servicing around tiny chunks.

Target foreground shape:

```text
source = prepared_lookup(pc, mode, generation)
if source.hit:
  run prepared block/span under one lease
else:
  fallback()
```

Work:

- Guard a prepared span once at entry, then trust adjacent published fallthrough handles inside the span while still validating lease and descriptor limits.
- Keep runtime-window proof at block/span boundaries, not per tiny member.
- Fold or remove active-tail/direct-safe probes that duplicate prepared lookup.
- Keep direct-safe/interpreter execution as fallback lanes, not always-proving peer fast paths.
- Add or keep profile counters that make foreground prepared imports, COW mutation, runtime quiet queries, old-path instructions, and active-tail/direct-safe share visible.

Acceptance:

- `arm7tdmi_instruction_execution_source_for_current_execution` is mostly lookup/classification, not construction.
- one prepared span retires multiple published handles without repeated current-PC guard work.
- active-tail/direct-safe CPU share falls materially.
- runtime quiet queries per frame fall materially as average prepared run size rises.
- foreground import and COW counters remain zero.

## Next Priority: Reserve And Consolidate Prepared Storage

Current red flags:

- arena insert/grow samples.
- page-vector clone/drop samples.
- separate tiny payload arenas that grow independently during imports.

Target shape:

- one execution-block arena.
- one or a few coarse payload arenas grouped by access pattern, not by historical implementation accident.
- page tables pre-sized from ROM/executable region facts when possible.
- imports estimate capacity before recording entries.

Acceptance:

- prepared import code reserves block, payload, key, handle, and page storage before inserting a batch.
- steady-state execution does not grow arenas.
- batch import does not repeatedly grow small vectors.

## Third Priority: Larger Prepared Blocks

Only after the image is immutable and cheap to enter should we resume span work.

Target:

```text
PreparedExecutionBlockSpan {
  first_handle: ExecutionBlockHandle,
  count: u16,
}
```

Rules:

- Contiguity is a descriptor/cache win, not proof.
- The first executor may be serial.
- Execute conservative straight-line/fallthrough handle groups first.
- One lease should cover a profitable block/span prefix.
- Commit state at deterministic boundaries, not after every tiny proof.

Acceptance:

- `avg_blocks_per_span` rises because execution consumes prepared handle groups.
- `runtime_quiet_queries/frame` and exact-boundary services fall.
- old-path instruction/frame falls.

## Fourth Priority: Bulk Backends

Once prepared image entry is cheap and blocks are large enough, lower hot contracts into boring kernels:

- memcpy-style copy.
- memset/fill.
- table init.
- direct safe RAM/ROM load/store sequences.
- BIOS/SWI equivalent fast paths when fully modeled.
- SIMD only where data is contiguous and lane-shaped.

Acceptance:

- backend choice happens from already-published contracts/plans.
- no backend performs analysis or proof by looking backward into instruction facts.
- payload bytes and prepared share rise only with wall-time or old-path reductions.

## Fifth Priority: Parallel Spans

Parallel execution is not the next fix. Use it only after serial prepared spans are profitable.

Target:

```text
ParallelBlockSpan {
  first_handle: ExecutionBlockHandle,
  count: u16,
}
```

Rules:

- emitted only from footprint/barrier proofs.
- worker dispatch only when chunk size beats scheduling overhead.
- deterministic commit remains machine-owned.

## Work Explicitly Removed From The Active Plan

Do not spend sessions on these as standalone tasks:

- one more prepared special-case import.
- active-tail successor carry depth.
- prefix metadata that only helps cursor execution.
- runtime scheduler micro-polish outside block/span leases.
- startup parallelism while foreground execution still imports/COW-mutates.
- counter-only work.
- new small arenas or payload-specific storage without a capacity and locality reason.

## Measurement Gate

Keep a change only if one of these moves in real smoke/profile:

- wall-clock speed improves.
- `old_path_instr/frame` falls materially.
- `direct_safe/frame` or active-tail CPU falls materially.
- `runtime_quiet_queries/frame` falls materially.
- exact-boundary services fall materially.
- foreground prepared imports are zero.
- foreground prepared-image COW/clone/drop is zero.
- arena growth/allocation disappears from steady-state execution.

Recommended smoke:

```text
cd dolrus
cargo run --release -p app-headless -- gba-boot-smoke --rom "C:\Projects\Dolrus\game_library\gba\1 USA - I-O\Mario & Luigi - Superstar Saga (USA).gba" --duration-seconds 10 --gba-count 1 --step-collection performance-counters --scenario idle --allow-visual-failures
```

Use the owner desktop profile for final validation because the current slowdown is visible in `app-desktop`, not just headless smoke.
