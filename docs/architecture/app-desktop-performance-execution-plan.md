# App Desktop Performance Execution Plan

Purpose: give `app-desktop` a concrete multi-pronged performance checklist so we can execute several coherent optimizations before stopping to profile again.

This plan is intentionally biased toward:

- `iter -> iter -> iter -> iter -> profile`,
- destination-oriented composition rather than one-off viewport hacks,
- work that still makes sense when the shell eventually hosts multiple GBAs, a GC surface, and arbitrary drag-and-drop panel placement.

## Current Working Read Of The Native Shell

Recent profiles say:

- one live GBA already gives us a real two-thread app, not an idle app,
- the emulator thread and the UI/compositor thread are both doing meaningful work,
- the biggest owned native-shell costs are still in viewport presentation and pixel movement,
- scheduler noise is mostly gone, which means the remaining profile is honest enough to plan around,
- `gdi32` still matters, but it is no longer the first thing to attack.

The recurring hot spots across recent passes have been:

- `NativeGbaViewportCompositorCache::refresh_scaled_row`,
- `NativeGbaViewportCompositorCache::render_visible_frame_nearest`,
- repeated-span writes during horizontal expansion,
- packed GBA row conversion and color packing,
- `copy_surface` and other row-copy bandwidth,
- whole-shell paint cadence through the native window.

## Non-Negotiable Rules

- Keep the architecture destination-oriented.
- Do not reintroduce fine-grained global-pool scheduling for tiny row jobs.
- Prefer changes that still make sense for many emulator surfaces in one shell.
- Prefer removing redundant work over parallelizing redundant work.
- Do not stop to profile after every micro-change unless correctness regresses badly enough that we lose confidence in the direction.

## Batch Discipline

Default cadence for this plan:

1. Complete one batch of at least four related checklist items.
2. Run correctness verification.
3. Profile once.
4. Re-rank the next batch.

Allowed reasons to profile early:

- visible regression,
- unexpected correctness issue,
- a structural change that may invalidate the rest of the batch,
- evidence that a chosen optimization path is clearly fighting the architecture.

## Success Criteria

This plan is succeeding if:

- the native shell keeps launch-and-view practical,
- one live GBA becomes cheaper without special-casing the shell into a dead-end,
- the next steps remain valid for multiple simultaneous emulator surfaces,
- later compositor threading can operate over coarse destination bands instead of tiny source-row tasks,
- profiling sessions become checkpoint validation rather than the only source of direction.

## Attack Areas

## A. Source Frame Preparation

Goal: reduce the cost of turning emulator-visible output into a shell-friendly source surface before any scaling or composition happens.

- [ ] Evaluate a packed `0x8000` GBA color LUT for `15-bit -> 32-bit` conversion so we can compare table lookup against the current SIMD shift-and-pack path.
- [ ] If the LUT wins or ties in practice, switch the row conversion hot path to the LUT-backed version and keep the old path only if needed behind tests or benchmarks.
- [ ] Ensure the converted `240x160` source cache is refreshed only when the visible frame actually changes.
- [ ] Make the converted source cache explicit in the native viewport compositor so scaling does not need to recompute color conversion work more than once per frame.
- [ ] Re-check whether row conversion still belongs in `viewport_frame_presentation.rs` or should be fully owned by the native viewport compositor path.

Exit condition for Area A:

- the native shell has one clear, intentionally owned source-frame preparation path,
- repeated color conversion inside downstream scaling is eliminated.

## B. Scaling And Span Expansion

Goal: make nearest-neighbor viewport scaling cheap in the single-threaded case before we add more concurrency.

- [ ] Split scaling behavior into explicit cases:
  - exact-width copy,
  - integer upscale,
  - non-integer upscale,
  - downscale.
- [ ] Add specialized paths for common integer scales so we are not paying general span logic for the easiest cases.
- [ ] Replace the current repeated-color span writer with a short-span-first strategy:
  - tiny scalar-unrolled spans for the common short cases,
  - a simple longer-span path only when the span is large enough to justify it.
- [ ] Avoid per-span SIMD setup when the span is too short to amortize `Simd::splat` cost.
- [ ] Precompute and retain all destination column and row maps needed for scaling, keyed by destination viewport size, so hot rows do only linear reads and writes.
- [ ] Keep hot loops simple:
  - linear slice access,
  - `while` loops where they genuinely reduce overhead,
  - no repeated range indexing in the hottest inner loops.

Exit condition for Area B:

- nearest scaling is dominated by unavoidable memory traffic rather than per-pixel bookkeeping or tiny-span setup overhead.

## C. Copy And Restore Bandwidth

Goal: stop moving more pixels than the frame actually needs.

- [ ] Audit every full-row and full-surface copy in the native shell path and classify each one as required, avoidable, or replaceable.
- [ ] Keep restoring only the viewport-affected region from cached UI surfaces, never the entire shell surface when the rest of the chrome is unchanged.
- [ ] Narrow `copy_surface` usage so it only touches dirty rectangles intersecting live content.
- [ ] Prefer row-slice copies over generic per-pixel copies wherever compositing semantics allow it.
- [ ] Add explicit bookkeeping for which destination rows or rectangles became dirty during viewport presentation.

Exit condition for Area C:

- shell composition copies are obviously scoped to dirty viewport work instead of "copy whatever is convenient."

## D. Paint And Present Discipline

Goal: reduce the cost of waking and repainting the native shell itself.

- [ ] Document the current native shell paint cadence and the reasons a `WM_PAINT` happens on each live frame.
- [ ] Ensure invalidation is scoped to the true dirty region rather than the whole client area whenever possible.
- [ ] Verify whether final present can use narrower blit rectangles instead of always paying whole-client presentation costs.
- [ ] Keep `gdi32` as a presenter shim for now, but isolate its responsibilities so it can be replaced later without disturbing the compositor.
- [ ] Record the threshold for when `gdi32` becomes worth replacing:
  - not "because it is old,"
  - but when present cost remains a major limiter after owned CPU work is cleaned up.

Exit condition for Area D:

- shell wakeups and final presentation are clearly separated from compositor work,
- present cost is measurable as a thin final stage rather than mixed into everything else.

## E. Destination-Oriented Multi-Surface Preparation

Goal: make sure current performance work still fits the long-term "many emulators in one shell" model.

- [ ] Keep emulator outputs modeled as source surfaces with destination rects instead of hard-wiring the pipeline around a single GBA viewport.
- [ ] Keep compositor work partitionable by destination row bands so later threading can scale with output size and surface count.
- [ ] Avoid adding optimizations that only work when exactly one `240x160` source is present.
- [ ] Add notes to new helpers and caches when they are intentionally generic enough to serve multiple surfaces later.
- [ ] When specializing for GBA now, do it behind seams that still compose cleanly into a future multi-surface compositor.

Exit condition for Area E:

- current optimizations improve today's one-surface path without locking us out of future multi-surface composition.

## F. Threading Follow-Up, But Only After The Single-Thread Pass

Goal: reserve parallelism for the point where it will actually pay off.

- [ ] Do not thread source-row preparation again with a generic work-stealing pool.
- [ ] Add compositor threading only after Areas A through D are substantially complete or clearly blocked.
- [ ] When threading arrives, split work by coarse destination row bands, not tiny source rows.
- [ ] Use a dedicated small pool or similarly predictable coarse strategy instead of a large general-purpose global scheduler.
- [ ] Scale the number of worker jobs with actual destination work:
  - surface count,
  - output size,
  - active dirty region size.
- [ ] Keep the UI thread as the owner of native windowing and present operations.

Exit condition for Area F:

- parallelism increases throughput because the remaining work is genuinely large enough, not because we are trying to hide redundant single-thread costs.

## First Planned Batch

This is the intended first "iterate several times, then profile" batch:

- [ ] Build the source-frame preparation audit and decide whether the packed GBA source cache becomes the canonical input to scaling.
- [ ] Implement the GBA color LUT experiment and choose one conversion path.
- [ ] Replace the current repeated-span writer with a short-span-first scalar path plus a simple long-span fallback.
- [ ] Special-case exact-width copy and common integer scale factors in the viewport scaler.
- [ ] Audit and trim `copy_surface` / viewport-region restore work so only dirty destination rectangles are copied.

Profile after the first batch only if:

- all five items land,
- or one of them proves structurally wrong enough that the rest of the batch should be re-planned.

## Profile Questions For Each Checkpoint

When we do profile, the questions should be explicit:

1. Is `refresh_scaled_row` still the main owned native-shell cost?
2. Did color conversion move materially after the chosen source-frame path change?
3. Did repeated-span work stop dominating horizontal expansion?
4. Did `copy_surface` and other row-copy costs shrink after dirty-rect tightening?
5. Is `gdi32` now a first-class ceiling, or still a secondary cost?
6. Is the next best move still single-thread cleanup, or is coarse destination-band parallelism finally justified?

## Notes For Future Sessions

- One-surface CPU utilization should not be treated as the only performance KPI. With one GBA running, the app already has one emulator thread and one shell/present thread doing real work.
- "Not all cores busy" is not enough reason by itself to add threads.
- The correct long-term renderer shape is still:
  - emulator surfaces as sources,
  - shell composition in destination space,
  - optional coarse destination-band parallelism later.
