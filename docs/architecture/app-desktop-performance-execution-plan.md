# App Desktop Render Attack Plan

Purpose: define the concrete sequence of rendering work we should execute now in `app-desktop`.

This plan is intentionally narrow:

- software-rendered content stays on the CPU,
- we are not touching ARM internals as part of this plan,
- we are not stopping to re-profile between stages,
- and we are not pulling future-presenter work like DXGI into the active execution path yet.

## Rules

- Correctness first.
- One source of truth for layout and dirty rects.
- No expand-then-copy intermediate render stages if we can write directly to the final backbuffer.
- No new work-stealing or tiny-job scheduling.
- Complete the active stages before re-profiling.

## Goal

Drive down the native shell render path in this order:

1. viewport scaling work,
2. packed-frame conversion work,
3. shell composite work,
4. final present work.

## Stage 0. Lock The Paint Contract

Goal: make the paint path boring and correct before we optimize it further.

Execute:

- Keep one authoritative source of viewport panel and image rects.
- Keep one dirty-region policy for steady playback, resize, and panel changes.
- Make partial paints self-contained:
  - restore needed background,
  - composite viewport,
  - present.
- Ensure viewport paints cannot corrupt neighboring panels.
- Ensure letterbox bars are restored correctly whenever viewport size changes.

Done when:

- live playback, resize, docking changes, and tab changes are visually stable.

## Stage 1. Delete The Scaled-Row Cache Path

Goal: remove the current viewport architecture that widens source rows into a cache and then copies those rows into the backbuffer.

Execute:

- Remove persistent widened-row storage from the native viewport compositor.
- Keep only destination-size lookup data that is computed when the viewport size changes.
- Render destination rows directly into the shell backbuffer from the source frame.
- Keep clipping in destination space.
- Keep integer-scale support only inside this same direct-raster path.

Done when:

- the viewport path no longer expands rows into an intermediate cache before writing to the final target.

## Stage 2. Make The Viewport Dirty-Rect Native

Goal: make steady playback touch only the destination pixels that actually need work.

Execute:

- In steady playback, invalidate only the live viewport image rect.
- On layout changes, invalidate the union of old and new destination rects.
- Restore viewport background only where the panel background actually changed.
- Raster only destination rows inside the dirty clip.
- Avoid repainting letterbox bars unless the destination rect changed.

Done when:

- steady playback work scales with the dirty viewport area, not the full panel area.

## Stage 3. Split Native Shell Rendering From Generic Packed Publication

Goal: stop assuming the native shell must consume the same frame representation as every other client.

Execute:

- Keep the existing packed-frame publication path for egui and generic consumers.
- Add a native-shell rendering path that can consume the cheapest CPU-friendly source format.
- Prefer direct native-shell consumption of visible-frame scanlines if that removes redundant conversion.
- Keep the session/publication contract simple:
  - emulation publishes source state,
  - generic consumers can still use packed frames,
  - native shell uses the cheapest path available to draw the viewport.

Done when:

- the native shell no longer depends on packed conversion if it does not need it.

## Stage 4. Tighten Conversion To The Minimum Required Path

Goal: if packed conversion still exists, keep it as small and cheap as possible.

Execute:

- Keep conversion latest-only.
- Do not finish stale conversion work just because it started.
- Keep converter ownership coarse and long-lived.
- Tighten the row conversion hot loop only after the native-shell source split is in place.
- Do not add any new fine-grained scheduling.

Done when:

- packed conversion is either cheap enough to ignore or no longer on the native-shell hot path.

## Stage 5. Thin The Shell Composite Path

Goal: make shell composite a narrow cleanup step instead of a meaningful cost center.

Execute:

- Restore only dirty shell regions from cached UI content.
- Keep viewport background restore separate from live image raster.
- Avoid copying more UI surface area than the current dirty region requires.
- Keep shell composition destination-oriented.

Done when:

- shell composite is just the glue between cached UI and live viewport content.

## Stage 6. Tighten Present Without Changing Backend

Goal: reduce present-side waste while keeping the current conservative presenter.

Execute:

- Keep the stable `BitBlt` present path.
- Present only the dirty paint rect.
- Avoid any whole-client present behavior during steady playback.
- Keep presenter behavior simple and correct under clipped paints.

Done when:

- final present is a thin transport step on top of an already-cheap software path.

## Active Execution Order

Execute these stages in order with no re-profiling in between:

1. Stage 0.
2. Stage 1.
3. Stage 2.
4. Stage 3.
5. Stage 4.
6. Stage 5.
7. Stage 6.

## Future Work, Not Active Plan

These are explicitly out of the current execution sequence:

- DXGI or D3D11 presenter replacement.
- Any GPU-backed present path.
- Any render-path work that depends on rethinking the whole shell architecture again.
- ARM-internal optimization as part of this render plan.

If we finish the active stages and present is still a meaningful floor, that is the point where a non-GDI presenter can become a new plan.
