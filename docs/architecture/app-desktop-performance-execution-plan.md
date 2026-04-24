# App Desktop Performance Execution Plan

Purpose: give `app-desktop` a concrete multi-pronged performance checklist so we can execute several coherent optimizations before stopping to profile again.

This plan is intentionally biased toward:

- `iter -> iter -> iter -> iter -> profile`,
- destination-oriented composition rather than one-off viewport hacks,
- work that still makes sense when the shell eventually hosts multiple GBAs, a GC surface, and arbitrary drag-and-drop panel placement.

## Current Working Read Of The Native Shell

Recent profiles say:

- one live GBA now gives us a real three-lane app:
  - emulation worker,
  - packed-frame converter worker,
  - UI/native shell thread,
- the UI thread is no longer the main problem,
- the dedicated converter lane now owns the dominant rendering cost,
- scheduler noise is still mostly gone, which means the remaining profile is honest enough to plan around,
- `gdi32` and the native shell presenter are now secondary costs rather than first-order blockers.

The recurring hot spots across recent passes have been:

- `desktop_gba_frame_buffer::sync_packed_gba_frame_buffer_from_visible_frame`,
- `desktop_gba_frame_buffer::copy_raw_gba_scanline_row_to_packed_buffer`,
- `desktop_gba_frame_buffer::packed_gba_color_from_raw`,
- the cost of converting whole visible frames even when a newer raw frame is already available,
- residual native-shell `copy_surface` / present work after conversion is moved out of the UI thread.

The current goal is no longer "make the UI thread cheap."

The current goal is:

- drive packed-frame conversion into the dust,
- keep the hand-off between emulation, conversion, and presentation non-blocking,
- make ARM or other emulation work the real bottleneck before we revisit presentation again.

## Non-Negotiable Rules

- Keep the architecture destination-oriented.
- Do not reintroduce fine-grained global-pool scheduling for tiny row jobs.
- Prefer changes that still make sense for many emulator surfaces in one shell.
- Prefer removing redundant work over parallelizing redundant work.
- Prefer latest-only freshness over guaranteed delivery of every intermediate frame.
- Emulation must never wait on conversion, and presentation must never wait on the newest raw frame.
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
- the converter lane stops dominating total CPU,
- later compositor threading can operate over coarse destination bands instead of tiny source-row tasks,
- profiling sessions become checkpoint validation rather than the only source of direction.

## Attack Areas

## A. Converter Ownership And Freshness

Goal: make the converter lane responsible for exactly one thing, and make it aggressively latest-only.

- [x] Move packed-frame publication off the emulation thread into a dedicated converter worker.
- [ ] Stop requesting native-shell repaints on raw-frame publication unless a launch/placeholder state transition actually requires it.
- [ ] Audit the converter lane for any avoidable wakeups, clones, or stale-frame retries.
- [ ] Make the converter lane explicitly latest-only:
  - if a newer raw frame arrives before the current packed frame is published, prefer the newer one,
  - do not queue old frames behind new work.
- [ ] Consider bounded mid-conversion abort points at scanline or row-band boundaries so obviously stale conversions can be abandoned before the full `240x160` pass completes.
- [ ] Document the exact hand-off contract:
  - emulation publishes raw frames,
  - converter publishes packed frames,
  - presentation consumes the latest packed frame and may reuse the previous one.

Exit condition for Area A:

- the converter lane never blocks emulation,
- the UI never needs raw-frame conversion,
- stale-frame work is minimized instead of faithfully completed.

## B. Converter Throughput

Goal: make whole-frame `15-bit -> packed u32` conversion cheap enough that it stops dominating total process CPU.

- [ ] Keep the shared packed GBA color LUT path, but benchmark whether the current scalar lookup loop is memory-bound, branch-bound, or call-overhead-bound.
- [ ] Replace the current row conversion inner loop with the simplest measured winner:
  - wider manual unrolling,
  - explicit pointer/slice walking,
  - or a better cache-friendly layout if the current one is losing.
- [ ] Evaluate whether a split row representation or per-scanline source pointers can reduce repeated `scanline_colors(...)` access overhead.
- [ ] Audit the `vcruntime140.dll` heavy contribution in the converter profile and identify whether it is coming from bounds checks, memcpy-like codegen, or something else in the generated lookup loop.
- [ ] If the converter still dominates after hot-loop cleanup, parallelize conversion inside the converter lane with coarse fixed scanline bands.
- [ ] If banded converter work is added, use a dedicated small worker set and long-lived work ownership, not the old global `rayon` / work-stealing pattern.

Exit condition for Area B:

- converter CPU cost drops materially below emulation CPU,
- or converter work becomes clearly memory-bandwidth-limited rather than structurally wasteful.

## C. Converter Parallelism, But Only In The Converter Lane

Goal: spend more cores on conversion without regressing hand-off quality or reintroducing scheduler trash.

- [ ] Design converter parallelism around coarse row bands, for example:
  - `4 x 40` source scanlines,
  - `8 x 20` source scanlines,
  chosen by real measurements instead of guesswork.
- [ ] Ensure each conversion worker writes to a disjoint region of a shared staging packed buffer.
- [ ] Keep the publish step single-owner so staging-to-published swap remains cheap and predictable.
- [ ] Reuse long-lived converter workers between frames instead of spawning per-frame jobs.
- [ ] Do not route converter work through UI ownership or native shell paint callbacks.
- [ ] If converter parallelism does not materially beat the single-worker converter, remove it rather than carrying complexity.

Exit condition for Area C:

- converter throughput scales cleanly with coarse work splitting,
- without bringing back the old scheduler-overhead disaster.

## D. UI Thread And Present Residuals

Goal: mop up the now-secondary UI/native shell costs so they stay out of the way once converter work shrinks.

- [ ] Keep restoring only the viewport-affected region from cached UI surfaces, never the entire shell surface when the rest of the chrome is unchanged.
- [ ] Narrow `copy_surface` usage so it only touches dirty rectangles intersecting live content.
- [ ] Ensure invalidation is scoped to packed-frame-driven dirty regions rather than raw-frame publication churn.
- [ ] Verify whether final present can use narrower blit rectangles instead of always paying whole-client presentation costs.
- [ ] Keep `gdi32` as a presenter shim for now, but record the point where it becomes worth replacing again after converter work is reduced.

Exit condition for Area D:

- UI/present stays a thin final stage,
- and does not grow back into the dominant bottleneck after converter work is reduced.

## E. Destination-Oriented Multi-Surface Preparation

Goal: make sure current performance work still fits the long-term "many emulators in one shell" model.

- [ ] Keep emulator outputs modeled as source surfaces with destination rects instead of hard-wiring the pipeline around a single GBA viewport.
- [ ] Keep compositor work partitionable by destination row bands so later threading can scale with output size and surface count.
- [ ] Avoid adding optimizations that only work when exactly one `240x160` source is present unless they sit behind a seam that generalizes cleanly.
- [ ] Add notes to new helpers and caches when they are intentionally generic enough to serve multiple surfaces later.
- [ ] When specializing for GBA now, do it behind seams that still compose cleanly into a future multi-surface compositor.

Exit condition for Area E:

- current optimizations improve today's one-surface path without locking us out of future multi-surface composition.

## F. Destination-Space Compositor Threading, Later

Goal: reserve UI/compositor parallelism for the point where it actually pays off again.

- [ ] Do not thread source-row preparation again with a generic work-stealing pool.
- [ ] Do not reintroduce UI-thread work stealing just because more cores are available.
- [ ] Add destination-space compositor threading only after Areas A through D are substantially complete or clearly blocked.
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

- [ ] Stop repaint requests on raw-frame publish unless a placeholder-state transition actually needs one.
- [ ] Audit converter wakeups and latest-frame retry behavior so stale conversions are not being over-finished.
- [ ] Tighten the converter hot loop:
  - inspect `vcruntime140.dll` heavy time,
  - simplify the row copy loop,
  - remove any remaining avoidable bounds/index overhead.
- [ ] Decide whether converter stale-frame abort points should exist only between full frames or also between coarse scanline bands.
- [ ] Prepare the converter lane for coarse row-band parallelism behind a seam that does not change emulation or UI ownership.

Profile after the first batch only if:

- all five items land,
- or one of them proves structurally wrong enough that the rest of the batch should be re-planned.

## Profile Questions For Each Checkpoint

When we do profile, the questions should be explicit:

1. Is the converter lane still the dominant owned cost?
2. Is the converter wasting time on stale frames, or mostly converting only fresh frames?
3. Did converter throughput improve enough that emulation is now the true ceiling?
4. Is UI/present still staying secondary after the converter work moved off-thread?
5. Is the next best move converter parallelism, or have we already pushed rendering low enough that ARM is now the main problem?
6. If converter parallelism lands, did it scale useful work, or did scheduler overhead start creeping back in?

## Notes For Future Sessions

- One-surface CPU utilization should not be treated as the only performance KPI. With one GBA running, the app now already has an emulator thread, a converter thread, and a shell/present thread doing real work.
- "Not all cores busy" is not enough reason by itself to add UI threading.
- The correct long-term renderer shape is still:
  - emulator surfaces as sources,
  - shell composition in destination space,
  - optional coarse destination-band parallelism later.
- The current rendering bottleneck is converter throughput, not the native shell thread.
