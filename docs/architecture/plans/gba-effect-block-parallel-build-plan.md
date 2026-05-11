# GBA Effect Block Parallel Build Plan

Status: paused supporting CPU preparation plan.

Purpose: make executable ARM7TDMI effect-block construction scale like Squalr's scanner pipeline: large immutable regions are split into independent work ranges, workers produce compact local results, and the foreground emulator only consumes deterministic published tables.

Current priority note: this is not the active runtime-speed lane. The latest profile says foreground active-tail/direct-safe execution shape is the limiting problem. The active next step is a serial prepared execution-block span in `gba-performance-next-architecture-wins.md`. Resume this build pipeline after prepared-owned foreground block/span execution starts reducing old-path instructions and runtime-window tax, or when span publication needs range-worker output to feed it.

## Squalr Lessons To Steal

Squalr's scanner is fast because the hot work is boring:

- merged memory regions instead of tiny page objects.
- independent range/filter work that can run in parallel.
- thread-local result buffers.
- run-length/range compression instead of per-address noise.
- a rules engine that chooses the simple kernel shape before entering the hot loop.
- scalar/reference implementations kept as correctness oracles.

The GBA equivalent is:

```text
ROM executable region -> analysis ranges -> worker-local block summaries/imports -> stable merge -> prepared machine tables
```

Do not build a clever scheduler before this exists. Fixed ranges plus a bounded worker pool are enough.

## Current State

Already done enough:

- Static prepared register entries execute real register payloads.
- Static prepared direct-memory entries execute real bounded payloads.
- Static prepared block-memory entries execute through explicit layouts.
- Prepared static cached fallback paths and diagnostic-only prepared bulk side paths have been removed.
- Prepared register payload execution is transactional: prove cycle/static-exit first, commit state only after the run fits.
- The foreground path has meaningful KPIs for prepared share, prepared payload bytes, old-path instructions, runtime quiet queries, exact runtime boundaries, and fallback reasons.

Still not done, but not the immediate 10x blocker:

- Startup and refinement analysis only parallelize the broad ARM-vs-Thumb lanes.
- Block lowering/import construction is still mostly serial after summary build.
- ROM analysis is not partitioned into many independent ranges.
- Publication is background-capable, but refinement has one worker instead of a worker-pool build/merge model.
- Prepared block construction is not yet shaped as `N` independent jobs producing local import buffers.

Latest checkpoint:

- Report-derived prepared imports, Thumb copy-loop imports, and Thumb pop-PC imports now run as independent producers and merge once deterministically. This removes a small serial phase boundary and keeps prepared construction moving toward worker-local buffers plus stable merge.
- Startup analysis now records phase timing (`total`, `audit`, `summary`, `imports`) in the boot-smoke report. The first 2 Games in 1 checkpoint reports about `2.69s` total startup build time with `2.54s` in audit/fact/block construction, so the next major parallelism target is the common audit/block-builder phase.

## Non-Goals

- Do not add another foreground probe path.
- Do not add per-block heap objects in the runtime hot path.
- Do not add speculative parallel execution of guest effects before footprints/barriers prove it.
- Do not optimize mask widths, tiny payload caps, or other representation trivia unless they unblock a larger range-level lowering.
- Do not preserve stale cached/interpreter fallbacks under prepared-entry accounting.

## Target Pipeline

### 1. Region Partition

Input is immutable ROM bytes plus executable-region generation.

Build a deterministic range list:

- one range list for ARM decode.
- one range list for Thumb decode.
- seeded hot ranges first when refinement data exists.
- full-ROM startup ranges for cold launch.
- range size chosen to keep worker work chunky enough to amortize dispatch.

Ranges should be byte ranges with instruction-set mode and generation, not bespoke per-PC jobs.

Done when startup analysis can report `range_count`, `seeded_range_count`, and `bytes_per_range`.

### 2. Worker-Local Analysis

Each worker receives a range and emits local vectors:

- instruction facts.
- block summaries.
- prepared register entry imports.
- prepared memory entry imports.
- bulk memory plan imports.
- rejected/non-preparable range summaries.
- hot-shape stats.

Workers must not mutate machine tables. They should only read ROM bytes and write local buffers.

Done when ARM and Thumb workers can run many ranges without shared locks on the hot build path.

### 3. Rules-First Lowering

Before lowering, classify each block:

- register-only.
- direct memory.
- block memory.
- bulk fill/copy/table-init candidate.
- dynamic branch exit.
- eventful/system/unknown.
- not preparable.

Then choose the boring lowering:

- register payload.
- direct-memory payload.
- block-transfer layout.
- bulk memory plan.
- no prepared import.

This is the Squalr rules-engine lesson: choose the kernel once, then run the simple path.

Done when the analysis can explain why a hot block did or did not lower without running the emulator.

### 4. Stable Merge

After workers finish, merge local buffers deterministically:

- sort by `{generation, instruction_set, entry_pc}`.
- deduplicate exact duplicates.
- prefer stronger/larger executable payloads over weaker prefix entries.
- keep conservative fallback when equally ranked.
- emit compact final vectors for machine import.

This merge is allowed to be serial at first. It should be cheap relative to analysis.

Done when all build workers are embarrassingly parallel and only final merge/publish is centralized.

### 5. Publication

Publication is the only bridge into live machines:

- import bulk plans.
- import prepared register entries.
- import prepared memory entries.
- publish immutable summary bundles.

Readers should see no bundle, an old bundle, or a new bundle. Foreground execution must not wait for build workers.

Done when same-ROM multi-GBA sessions reuse one published analysis/import set.

## Resume Criteria

Resume this plan only when at least one is true:

- A prepared block/span executor exists and needs many more PC-keyed entries or contiguous handle groups.
- Same-ROM multi-GBA startup is again the dominant owner-visible cost.
- Foreground profiles show prepared blocks are working and build/publication throughput is now limiting coverage.
- Worker-local output will directly replace a serial import path, not create another foreground probe.

## Priority Order When Resumed

1. Build the range-partition model for startup analysis.
2. Move ARM/Thumb fact collection from two broad lanes to many range jobs.
3. Continue moving prepared import construction into worker-local buffers. The first pass now runs independent report/copy/pop import producers side by side and merges once; the remaining work is to push every lowering into range-owned output buffers.
4. Add stable merge/dedup/ranking of worker outputs.
5. Reuse the same range pipeline for seeded refinement.
6. Continue build diagnostics. Startup build phase timing is now present; remaining diagnostics should add worker count, merge time, imported entry counts, and non-preparable range counts.
7. Use non-preparable range summaries to suppress repeated preparation attempts for RAM or code/data-confused regions.
8. Only after this, consider host-parallel execution of proven effect chunks.

Do not jump from this build plan directly to guest-effect worker execution. The runtime path should first consume serial handle spans so the same descriptor can later become a parallel scheduling unit when footprints prove independence.

## KPI Bar

This work is successful only if it improves at least one of:

- startup analysis wall time.
- first-frame time after ROM cache miss.
- same-ROM four-GBA launch time.
- prepared import count without stale/no-op/cached-fallback inflation.
- foreground old-path instructions/frame.
- foreground runtime quiet queries/frame.

Prepared count alone is not enough. A prepared block that does not execute or merely hides interpreter work is noise.
