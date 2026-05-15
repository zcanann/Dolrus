# App Desktop Render Execution Plan

Status: parked.

Current note: the latest app-desktop profile is dominated by GBA CPU execution, not native-shell rendering. Do not resume this render plan while `step_into_with_collection`, active-tail/direct-safe execution, foreground prepared imports, or prepared-table COW/allocation dominate the desktop profile. The active performance plan is `gba-performance-next-architecture-wins.md`.

Purpose: define the next execution sequence for `app-desktop` based on the current native-shell profile, not on the older render-path assumptions.

This plan stays intentionally narrow:

- software-rendered content stays on the CPU,
- we are not touching ARM internals as part of this plan,
- we are not switching presenter backends,
- and we are not stopping to re-profile between the active stages below.

## Current Profile Read

The current profile says the remaining desktop-side cost is concentrated in the viewport nearest-neighbor raster loop:

- `render_visible_frame_nearest`
- `write_scaled_source_row`
- `write_scaled_source_row_range`
- `write_repeated_color_span`
- `core::slice::fill`

More recent execution and profiling refined that further:

- the old span-fill bottleneck is gone,
- but the first generic `portable_simd` attempt moved the hotspot into `Simd::gather_or_default(...)`,
- which means the problem is no longer repeated fills,
- it is now irregular indexed source reads in the smooth-scaling path.

The profile also says several earlier targets are no longer the main problem:

- the old scaled-row cache path is gone,
- packed-frame conversion is no longer a major desktop hot path,
- shell composite is mostly an inclusive wrapper around viewport raster,
- and GDI present is now a much smaller floor than the viewport raster itself.

That means the active plan should now optimize the raster loop directly instead of continuing to treat conversion or GDI as the primary target.

## Rules

- Correctness first.
- Keep one authoritative paint contract.
- Keep the current best-fit viewport UX.
- Do not trade smooth viewport sizing for raster shortcuts.
- No reintroduction of intermediate expanded-row caches.
- No new worker scheduling or fine-grained job systems.
- No backend/presenter replacement in the active sequence.
- Complete the active stages before re-profiling again.

## Already Completed

These are done enough that they should not become the main focus again unless we hit a correctness issue:

1. Locked the paint contract well enough for steady playback to work correctly.
2. Removed the old scaled-row cache architecture.
3. Made the native shell consume raw visible frames directly.
4. Removed the old desktop packed-frame conversion pipeline.
5. Trimmed cached-UI restore under fully live viewport paints.
6. Restored repaint signaling after raw visible-frame publication.
7. Replaced the old generic span-fill scaler with a destination-oriented row writer.
8. Proved that gather-based `portable_simd` in the generic smooth-scaling path is not the right target for this workload.

## Goal

Drive down the native-shell render path in this order:

1. nearest-neighbor viewport raster math,
2. replace gather-heavy smooth-scaling reads with cheaper contiguous-write-oriented work,
3. use SIMD only where the pixel work is actually regular,
4. leftover per-row source conversion cost,
5. remaining shell composite overhead,
6. remaining present overhead.

## Stage 1. Remove Gather-Based SIMD From The Generic Smooth Scaler

Goal: undo the gather-heavy SIMD path that turned into the new hotspot.

Execute:

- Remove the generic smooth-scaling `Simd::gather_or_default(...)` row path.
- Keep the destination-oriented raster architecture and smooth best-fit viewport sizing.
- Keep the generic path scalar until the row plan is reshaped into something SIMD-friendly.
- Do not reintroduce the old source-span-fill architecture while removing the gather path.

Done when:

- the generic smooth-scaling path no longer spends most of its time in gather-heavy portable SIMD.

## Stage 2. Rewrite The Generic Smooth Scaler Around Write-Friendly Runs

Goal: reshape smooth nearest-neighbor scaling so the hot work becomes contiguous writes instead of irregular indexed reads.

Execute:

- Keep one nearest-render architecture and keep smooth best-fit viewport sizing.
- Build row plans that expose runs of contiguous destination pixels sharing the same source pixel or source neighborhood.
- Prefer work that turns the generic path into:
  - cheap row-plan traversal,
  - contiguous destination writes,
  - and fewer per-pixel source lookups.
- Make the generic path write-oriented even when the scale is not an exact integer.

Done when:

- the generic smooth-scaling path is no longer dominated by per-pixel indexed source fetch.

## Stage 3. Use SIMD Only In The Regular Parts Of The Raster Path

Goal: keep `portable_simd` targeted at loops with contiguous loads/stores or simple transforms.

Execute:

- Keep SIMD out of irregular gather-heavy generic smooth-scaling reads unless a later row-plan rewrite makes it genuinely cheap.
- Keep SIMD available for exact-integer row writers when the chosen best-fit size naturally lands on `2x`, `3x`, or `4x`.
- Prefer SIMD on contiguous write-side work and other regular transforms.
- Do not change layout policy to force integer scales.

Done when:

- SIMD usage is concentrated in the regular hot loops instead of becoming a bottleneck itself.

## Stage 4. Precompute More Of The Destination Row Plan

Goal: stop doing avoidable row and clip bookkeeping during every paint.

Execute:

- Precompute destination-row-to-source-row mapping when the destination size changes.
- Precompute the clipped source-column start and end ranges needed by the chosen raster path.
- Keep row-plan ownership inside the compositor cache.
- Make the per-paint row loop mostly:
  - choose prepared row plan,
  - ensure current source row is available,
  - write destination pixels.

Done when:

- per-paint row traversal is mostly table lookup plus writes,
- not repeated min/max/span setup work.

## Stage 5. Tighten Raw Visible-Frame Row Conversion

Goal: reduce the leftover cost of turning raw visible-frame scanlines into packed colors without rebuilding any deleted publication pipeline.

Execute:

- Keep raw visible frames as the native-shell source of truth.
- Convert a source row at most once for each source row touched in the paint.
- Reuse converted packed rows across repeated destination rows that map to the same source row.
- Keep conversion scratch bounded and local to the compositor cache.
- Only optimize this after Stages 1 through 3 reduce the larger raster overhead.

Done when:

- row conversion remains a small secondary cost instead of growing back into a new pipeline.

## Stage 6. Trim Remaining Shell Composite Glue

Goal: make shell composite only restore the minimum UI/background required around the viewport.

Execute:

- Keep skipping cached-UI restore when the live viewport fully overwrites the dirty clip.
- Restore letterbox/background only where the dirty clip actually touches non-live viewport pixels.
- Keep full-refresh behavior conservative for resize, docking, tab, and layout changes.
- Keep shell composite subordinate to the viewport paint contract, not a second layout system.

Done when:

- shell composite remains a narrow correctness layer around live viewport raster.

## Stage 7. Tighten Present Without Changing Backend

Goal: keep the stable `BitBlt` presenter, but make sure it stays a thin transport step.

Execute:

- Keep the current `BitBlt` present path.
- Present only the resolved dirty paint rect.
- Avoid broadening present rectangles during steady playback.
- Do not introduce a new presenter backend in this sequence.

Done when:

- present remains smaller than viewport raster and does not broaden the paint work.

## Active Execution Order

Execute these stages in order with no re-profiling in between:

1. Stage 1.
2. Stage 2.
3. Stage 3.
4. Stage 4.
5. Stage 5.
6. Stage 6.
7. Stage 7.

## Not In The Active Plan

These are intentionally out of scope for the current execution sequence:

- DXGI, D3D11, or any other non-GDI presenter replacement.
- Any GPU-backed render or present path.
- Any attempt to reintroduce desktop packed-frame publication as an optimization.
- ARM or broader emulation-core optimization under this render plan.

If we finish the active stages and the presenter is still the meaningful floor, that is the point where a non-GDI presenter can become a separate plan.
