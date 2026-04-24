# App Desktop Render Execution Plan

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

## Goal

Drive down the native-shell render path in this order:

1. nearest-neighbor viewport raster math,
2. make the hot raster path regular enough for portable SIMD,
3. repeated-fill and clipping overhead inside the raster loop,
4. leftover per-row source conversion cost,
5. remaining shell composite overhead,
6. remaining present overhead.

## Stage 1. Replace The Span-Fill Raster Loop

Goal: delete the current hot path where each source pixel expands into a destination span and gets written with repeated fills.

Execute:

- Remove the current source-span expansion path from steady nearest rendering.
- Precompute a destination-column-to-source-column map whenever the destination size changes.
- Render each clipped destination row by reading source pixels through that map directly.
- Move clipping math out of the inner loop so the row writer works on a prepared destination slice.
- Keep the final write path destination-oriented.
- Preserve the current smooth best-fit destination rect behavior; this stage changes raster implementation, not viewport sizing policy.

Done when:

- `write_scaled_source_row_range` is no longer the main steady-playback raster path,
- and the steady nearest path no longer depends on repeated per-span `fill` calls.

## Stage 2. Add Portable SIMD To The Destination-Oriented Raster Path

Goal: use `portable_simd` only after the raster loop has the right shape.

Execute:

- Keep one nearest-render architecture and keep smooth best-fit viewport sizing.
- Use `std::simd` in the generic destination-row writer where the row loop has become regular enough to vectorize cleanly.
- Prefer SIMD over destination pixels, not over the old source-span expansion model.
- Keep scalar fallback behavior inside the same code path when SIMD is not a good fit for a specific subcase.
- Treat portable SIMD as an implementation detail of the raster loop, not as a new UX mode.

Done when:

- the main smooth-scaling raster path can exploit `portable_simd` without changing viewport behavior,
- and SIMD support is attached to the regular destination-oriented loop rather than bolted onto the old span-fill path.

## Stage 3. Specialize Common Integer-Scale Row Writers Inside The Same Architecture

Goal: make the exact-integer cases cheap without ever snapping the viewport size to them.

Execute:

- Keep the same destination-oriented nearest-render path used for smooth scaling.
- Add direct row writers for common exact-integer cases like `2x`, `3x`, and `4x` when the chosen best-fit destination size already lands there naturally.
- Do not change layout policy to force those cases.
- Avoid branching per pixel once the row writer has been selected.

Done when:

- common exact-integer sizes use straight-line writers,
- while smooth non-integer sizes still use the same destination-oriented raster contract.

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
