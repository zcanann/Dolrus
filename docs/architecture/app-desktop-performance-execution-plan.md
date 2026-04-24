# App Desktop Render Attack Plan

Purpose: define the execution stages for crushing the `app-desktop` render path while staying in software-render land.

This plan is intentionally not a history lesson. It is the forward plan.

## Hard Constraints

- Keep content generation on the CPU.
- We are optimizing desktop/rendering first, not ARM internals.
- PPU work is allowed only if it directly unlocks a render-path win.
- Correctness beats any fast path.
- No more paint-path tricks that create a second source of truth for layout or dirty regions.

## What "Done" Looks Like

We win when:

- viewport rendering is cheap enough that it is no longer the dominant desktop-side cost,
- packed-frame conversion is either cheap or bypassed for the native shell,
- present is a thin transport step,
- the architecture still works for multiple future emulator surfaces,
- and the shell remains visually boring under live playback, resize, tab changes, and panel movement.

## Current Read

The current bottleneck order is:

1. Viewport scaling and row expansion.
2. Packed-frame conversion.
3. Final shell composite and present.

So the attack order should match that reality:

1. Kill redundant viewport work.
2. Kill redundant conversion work.
3. Kill expensive presentation transport if it is still worth it afterward.

## Target Architecture

The cheap long-term path is:

- emulator publishes a source surface,
- shell knows destination rects and dirty rects,
- compositor writes directly into the shell backbuffer in destination space,
- presenter submits the finished backbuffer to the window,
- no stage expands data only to copy it again one step later.

That means:

- no "expand source rows into a cache, then copy those rows into the real target" architecture,
- no accidental whole-panel redraws during steady playback,
- no requirement that every consumer use the same packed representation if a cheaper native-shell path exists,
- and no assumption that GDI must be the forever presenter just because rendering stays on the CPU.

## Stage 0. Lock The Paint Contract

Goal: make the shell paint path boring, deterministic, and safe to optimize.

Deliverables:

- one authoritative source of viewport layout rects,
- one authoritative dirty-region policy,
- steady-state live paints only touch the regions they truly need,
- resize and panel changes invalidate a safe union of old and new rects,
- no duplicated panel rendering, no stale letterbox garbage, no overlap corruption.

Rules:

- never compute one rect in the layout path and a different rect in the paint path,
- never rely on stale backbuffer contents being "probably right",
- never introduce a fast path unless partial paints stay correct.

Exit criteria:

- live playback, resize, docking changes, and tab switches are visually stable.

## Stage 1. Replace The Viewport Scaler Architecture

Goal: remove the current two-step viewport pipeline.

Current bad shape:

- scale a source row into cached widened pixels,
- then copy those widened pixels into the destination backbuffer.

Target shape:

- precompute lookup maps when viewport size changes,
- raster destination rows directly into the shell backbuffer,
- clip directly to the dirty destination rect,
- keep any integer-scale acceleration inside that same direct-raster path.

Implementation targets:

- destination row -> source row lookup,
- destination column span -> source column or source-run lookup,
- direct write into the real shell backbuffer,
- no persistent widened-row cache.

Expected result:

- `refresh_scaled_source_row(...)` should collapse or disappear,
- repeated `fill` span work should shrink dramatically,
- the viewport path should stop paying for both expansion and copy.

Exit criteria:

- viewport render cost is materially lower and the widened-row cache is gone.

## Stage 2. Make Viewport Composite Dirty-Rect Native

Goal: ensure we only scale and copy the part of the viewport that is actually dirty.

Target shape:

- during steady playback, invalidate the live viewport image rect only,
- when layout changes, invalidate the safe union of the old and new destination rects,
- restore viewport background only where required,
- raster only rows intersecting the current dirty clip.

Important note:

- letterbox bars are part of the panel contract, not part of the live image contract.
- they should only be touched when the destination rect or panel background relationship changes.

Expected result:

- less shell copy traffic,
- less viewport scaling work,
- less present cost even before changing presenter backend.

Exit criteria:

- steady playback work scales with dirty area, not full panel area.

## Stage 3. Split Native Shell Source Consumption From Generic Frame Publication

Goal: stop forcing the native shell through the same source representation as every other client if that representation is not the cheapest one for software composition.

Current problem:

- packed-frame conversion is still visible CPU,
- the native shell may be paying conversion for a format that exists mainly to serve another presentation path.

Target shape:

- keep generic packed-frame publication for egui and any generic image consumer,
- allow the native shell to consume a cheaper source surface if it wins,
- preserve the same higher-level session contract.

Candidate native-shell source paths:

- packed `u32` frame,
- raw visible-frame scanlines,
- another CPU-friendly source view that avoids redundant conversion.

Decision rule:

- whichever source lets the native shell cheapest-path its direct destination raster wins,
- but only if the ownership and publication contract stays simple.

Exit criteria:

- packed conversion is no longer a dominant native-shell cost,
- either because it is cheaper or because the native shell no longer depends on it.

## Stage 4. Make Conversion Latest-Only And Coarse

Goal: if conversion remains necessary, make it cheap in architecture as well as hot loop cost.

Required behavior:

- converter never blocks emulation,
- converter works on the latest useful frame,
- converter does not faithfully finish stale work just because it started it,
- any parallelism uses coarse long-lived ownership, not tiny scheduler jobs.

Implementation targets:

- latest-only raw frame handoff,
- bounded stale-work abandon points if measurement says they help,
- coarse scanline-band work only if single-thread conversion remains worth attacking after Stage 3.

Exit criteria:

- converter cost is either clearly secondary or clearly memory-bandwidth-limited instead of architecturally wasteful.

## Stage 5. Thin The Shell Composite Path

Goal: make UI-surface restore and final shell composite as close to free as possible.

Target shape:

- restore only dirty shell regions from cached UI surfaces,
- never recopy whole surfaces because it is convenient,
- keep the viewport panel background restore separate from the live image raster,
- keep shell composite destination-oriented.

This stage is intentionally after the viewport rewrite because otherwise we would be polishing around the biggest remaining waste.

Exit criteria:

- shell composite stops appearing as a meaningful independent hotspot.

## Stage 6. Replace GDI If It Still Matters

Goal: keep software rendering, but stop paying GDI if it remains an unnecessary floor.

This stage does not mean "GPU render the shell."
It means:

- CPU renders the final backbuffer,
- a different presenter transports that finished backbuffer to the window.

Preferred shape:

- presenter seam in the native shell,
- `GdiPresenter` today,
- future swapchain-backed presenter if it proves cheaper and equally correct.

Likely candidate:

- D3D11 + DXGI swapchain for final texture upload/present.

Why this is still software-render land:

- all shell composition and emulator pixel generation remain CPU-owned,
- the GPU only presents the already-rendered backbuffer.

Exit criteria:

- GDI is replaced only if the new presenter is clearly correct under clipped paints and measurably cheaper.

## Stage 7. Multi-Surface Safety Check

Goal: make sure every optimization still works when the shell hosts more than one emulator surface.

Rules:

- optimizations should be destination-oriented,
- source adapters may be system-specific,
- compositor assumptions must not hard-code "one GBA forever",
- present backend must not care how many source surfaces fed the backbuffer.

Exit criteria:

- the architecture still scales to multiple GBA viewports or future mixed-console surfaces.

## Immediate Execution Order

The next concrete stages should be executed in this order:

1. Stage 0. Lock the paint contract.
2. Stage 1. Replace the viewport scaler architecture.
3. Stage 2. Make viewport composite dirty-rect native.
4. Stage 3. Split native shell source consumption from generic frame publication.
5. Re-profile.
6. Only then decide whether Stage 4, Stage 5, or Stage 6 is the best next move.

## First Real Batch

The first batch should be:

- finalize paint-contract correctness,
- delete the scaled-row cache architecture,
- keep integer-scale support only inside the new direct-raster path,
- keep all writes clipped to the dirty destination rect,
- re-profile before touching presenter backend again.

## Checkpoint Questions

At each profile checkpoint, ask:

1. Is the viewport renderer still the biggest owned desktop-side cost?
2. Did the old expand-then-copy architecture actually die?
3. Is packed conversion still worth optimizing for the native shell, or should it be bypassed?
4. Is GDI still a meaningful cost after the software path itself is cheaper?
5. Are we still on a path that makes sense for multiple future emulator surfaces?
