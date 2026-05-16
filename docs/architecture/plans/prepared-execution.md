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

## Hot-Path Rules

- No prepared imports from foreground instruction stepping.
- No analysis, lowering, sorting, dedup, formatting, heap allocation, or arena growth in successful prepared execution.
- No clone-on-write mutation of prepared images during execution.
- No `Arc::make_mut` or shared prepared-table mutation in `GbaMachine` execution.
- No foreground probe lane without a deletion path for the older lane it replaces.
- Direct-safe and interpreter execution are fallbacks, not permanent peer fast paths.
- ZII remains the handle model: zero/dummy handles resolve to no-op defaults, are safe to operate on, and are not successes.

## Priority Order

1. Make prepared dispatch cheap.

Prepared execution should be selected by lookup, guarded once, and retired under one lease. Span execution should trust published adjacent fallthrough handles while still respecting descriptor limits, scheduler deadlines, invalidation, and fallback conditions.

Acceptance:
- prepared span entry replaces repeated per-member current-PC guard/probe work.
- average prepared instructions per foreground decision rises.
- active-tail/direct-safe CPU share falls.
- runtime quiet queries and exact-boundary services fall.

2. Make prepared storage boring.

Prepared image storage should be coarse, pre-reserved, and machine-owned. Imports may grow storage at publication/import boundaries; steady-state execution must not.

Acceptance:
- batch imports reserve block, payload, key, handle, and page storage before insertion.
- payload families are consolidated by access pattern rather than historical accident.
- arena/vector growth disappears from steady-state execution profiles.

3. Grow serial prepared spans.

Use compact span descriptors over contiguous prepared handles. Contiguity is a cache/layout win; contracts and footprints decide safety. Start serial, keep deterministic commit machine-owned, and use one lease for profitable prefixes.

Acceptance:
- spans retire multiple prepared handles per entry decision.
- old-path instruction count falls.
- runtime-window service cost falls because prepared run size rises.

4. Lower hot contracts into bulk backends.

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

5. Add parallel spans only after serial spans are profitable.

Parallel execution requires footprint/barrier proofs, deterministic machine-owned commit, and chunk sizes large enough to beat scheduling overhead.

## Non-Goals

Do not spend standalone sessions on:
- one more prepared special-case import.
- active-tail successor carry depth.
- prefix metadata that only helps cursor execution.
- runtime scheduler micro-polish outside block/span leases.
- startup parallelism while foreground execution still imports, mutates shared prepared images, or repeatedly probes.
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
