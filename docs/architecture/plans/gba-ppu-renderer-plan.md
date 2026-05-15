# GBA PPU Renderer Plan

Status: parked.

Current note: keep this renderer plan as the next PPU lane, but do not treat it as the active performance lane while app/headless profiles are dominated by ARM7TDMI execution, foreground prepared imports, active-tail/direct-safe proof, and prepared-image allocation/COW. Resume when PPU work is again the measured top cost.

Purpose: rearchitect the GBA PPU scanline renderer so it scales toward many simultaneous GBAs without paying planner-heavy per-pixel costs on every visible line.

Companion note: `gba-ppu-scaleout-plan.md` captures the stricter "6 GBAs plus other consoles" cost mindset that should guide which remaining PPU costs are still worth chasing even after they stop looking dramatic in a single-instance profile.

This document is intentionally audit-first and phase-driven. It is meant to be the working checklist for the renderer rearchitecture, not a generic graphics wish list.

## Outcome We Want

- [ ] Visible scanline rendering is driven by compact row workspaces instead of repeated per-pixel planner queries.
- [ ] Mode 0, and then the rest of the GBA display modes, render through a line-renderer architecture that separates row generation from final compositing.
- [ ] Common visible-scanline rendering performs no heap allocation.
- [ ] The renderer keeps similar hot data in the same memory region instead of bouncing between many small structs.
- [ ] The per-GBA cost of visible-frame capture is low enough to scale toward 4-6 simultaneous GBAs.
- [ ] The hot row-decode, color-transform, and row-copy surfaces are shaped so portable SIMD can be applied anywhere it buys dense-lane wins.

## Non-Negotiable Rules

- [ ] Preserve visible output correctness, including layer priority, windowing, mosaic anchoring, affine state, blending, variant palette behavior, and backdrop rules.
- [ ] Preserve current PPU timing, DMA trigger timing, IRQ timing, and frame publication behavior.
- [ ] Keep the machine deterministic and single-owner. This is a renderer architecture plan, not a threading plan.
- [ ] Do not add owned `Vec`s, boxed callbacks, or per-scanline heap objects to the hot path.
- [ ] Keep scanline state explicit enough to support future TAS, tracing, and debugging tools.
- [ ] Prefer fixed-capacity workspace storage, `Arena`, `ScratchVec`, or similarly reusable scratch surfaces over fresh allocation when temporary renderer storage is still required.

## Profile-Grounded Motivation

From the latest profile after the runtime-scheduler work:

- `step_ppu_and_capture_visible_frame`: `8.39%`
- `GbaPpuController::resolve_scanline_output_from_register_bank`: `8.10%`
- `GbaPpuScanlinePreparation::resolve_scanline_output`: `7.97%`
- `GbaPpuScanlinePreparation::resolve_mode_0_scanline_output`: `7.89%`
- `resolve_mode_0_scanline_output_pixel`: `5.55%`
- `resolve_mode_0_output_candidates`: `3.86%`
- `resolve_text_background_pixel_from_background_layer_with_cache`: `2.45%`
- `resolve_object_cache`: `1.55%`

The signal is pretty clear: the next PPU-class win is architectural, not a tiny helper tweak. The current Mode 0 path is spending too much time re-entering planner state and candidate resolution inside the inner pixel loop.

## Audited Current State

These are real properties of the current codebase, not aspirations.

### Already in place

- [x] The PPU already separates timing/state evolution from visible scanline query rendering.
- [x] Visible-frame capture is already scanline-based instead of re-rendering full frames at presentation time.
- [x] `GbaPpuScanlinePreparation` snapshots register-bank-derived scanline state once per render query.
- [x] Window visibility, layer visibility, layer ordering, compositing, and backdrop state already have explicit intermediate representations.
- [x] Object rendering already builds a per-scanline object cache rather than decoding object attributes from scratch for every pixel.
- [x] Text background pixel lookup already has per-background scanline caches instead of resolving every tile row completely cold.
- [x] The current architecture already has good semantic seams for testing correctness at the preparation, plan, and output levels.

### Current structural costs from the audit

- [x] Mode 0 now has an explicit render-context boundary that packages the current planner outputs for one scanline without changing rendering semantics.
- [x] The Mode 0 final color loop now reaches the current scanline state through explicit render-context operations for blend state, text background lookup, and frontmost object lookup instead of poking raw preparation state directly.
- [x] The PPU controller now owns a reusable scanline workspace with fixed-capacity row-local storage for final colors, backdrop colors, frontmost source ids, object ids, and text background row caches.
- [x] Mode 0 now prebuilds text background row data into the reusable workspace before the final compositor loop runs.
- [x] Mode 0 text background row generation now reuses one decoded tile row per touched tile-row span instead of re-entering the cached pixel helper for every pixel.
- [x] The hot non-mosaic Mode 0 text background row path now streams each tile-row span from one source-coordinate setup instead of re-resolving source coordinates inside the fill loop.
- [x] The hot non-mosaic Mode 0 text background row path now advances a wrapped linear source cursor and enters the text tile-row cache by tile-row identity, instead of rebuilding cache keys from full source coordinates at each span.
- [x] The hot non-mosaic Mode 0 text background row path now also reuses the direct tile-row cache across split runs instead of cold-loading touched tile rows every time it re-enters the same tile row.
- [x] The hot non-mosaic Mode 0 text background row path now copies one 32-entry screenblock map row at a time and feeds cached tile-row fills from those raw map entries, instead of re-reading the map-entry halfword and redoing screenblock math for every touched tile.
- [x] The hot non-mosaic Mode 0 text tile-row decode path now resolves colors from a scanline-local 256-entry background palette snapshot during raw-map-entry cache fills, instead of touching palette RAM again for each cached row decode.
- [x] The remaining cached Mode 0 text-row fallback path now also threads that scanline-local background palette snapshot through the generic tile-row cache-fill helpers, so mosaic/source-query rows reuse the same palette-backed decode path instead of keeping a duplicate palette-RAM-backed stack.
- [x] Mode 0 text background row generation now coalesces adjacent common-path runs per background layer and writes row data directly into workspace storage instead of constructing temporary `GbaPpuTextBackgroundPixel` values for every pixel.
- [x] Mode 0 text tile-row caches now store plain color lanes plus an opacity bitmask, and the non-mosaic row path now writes contiguous row spans through chunk-style workspace APIs instead of threading `Option<GbaPpuColor>` through every hot-path lane.
- [x] Text tile-row cache fills now decode one 8-lane palette-index row first and then resolve only the visible lanes to colors, removing per-lane format/flip branching from the hot text-row decode path and keeping the shape portable-SIMD-friendly.
- [x] Hot text tile-row cache fills now pull VRAM rows through contiguous halfword copies, and 4bpp row resolution now copies the whole 16-entry palette bank once per row instead of re-reading palette entries lane-by-lane.
- [x] Cached text-row consumers now also reuse a lazily materialized output-colored row per cached tile row, so variant brighten/darken work is applied once per cached row instead of once per caller.
- [x] The hot non-mosaic Mode 0 text row builder now loads touched tile rows directly by tile-row identity instead of routing each row through the generic scanline cache surface; the broader cache path remains for mosaic and richer query callers that still benefit from it.
- [x] Packed RGB555 brighten/darken math now has reusable portable-SIMD row helpers in the PPU crate, and the current Mode 0 text-row variant path plus contiguous bitmap-row variant path both use them instead of scalar per-pixel color transforms.
- [x] The dense fixed-width scanline conversion and RGB555 slice-transform paths now run one explicit `64 + 64 + 64 + 32 + 16` portable-SIMD schedule across the visible 240-pixel row where the work is contiguous and branch-light, instead of forcing every row through a uniform 16-lane loop.
- [x] Object tile-row decode now also uses an 8-lane color row plus visibility mask instead of `[Option<GbaPpuColor>; 8]`, and the current object row query/staging paths now apply brighten/darken once per decoded row through the portable-SIMD row helpers.
- [x] The hot non-mosaic object row staging path now writes resolved row spans directly into workspace storage instead of constructing temporary `GbaPpuObjectPixel` values for every covered pixel; mosaic rows stay on the scalar fallback path where source coordinates are not linear.
- [x] The remaining bitmap, affine, and Mode 1 object query loops now reuse a scanline-local resolved object-row cache keyed per object/tile/variant state, so they stop re-decoding identical tile rows for each covered pixel.
- [x] Mode 0 now stages the frontmost visible object row into the reusable workspace before the final compositor loop runs.
- [x] Mode 0 object row staging now reuses one decoded object tile row per touched tile-row span instead of decoding VRAM and palette state per covered pixel.
- [x] The per-scanline object cache now groups visible objects into stable priority buckets and flattens once instead of insertion-sorting the cache on every visible object.
- [x] Object-cache construction now short-circuits when scanline visibility says objects are hidden everywhere, so common windowed cases no longer scan OAM just to prove that nothing can render.
- [x] Object-cache construction now rejects disabled, mode-filtered, vertically inactive, and fully offscreen objects before loading full OAM attribute state, so common scanlines no longer pay full object decoding just to discard them.
- [x] Mode 0 final composition now builds one span-level composition context per compositing span and reads staged background/object rows directly instead of rebuilding resolved candidate wrapper structs per pixel.
- [x] Mode 0 final composition now decides frontmost-object priority and object alpha-blend eligibility from staged row metadata before rebuilding rich object/background structs, so the winning path pays most of the reconstruction cost.
- [x] Mode 0 final composition now defers frontmost-background reconstruction and background target-2 lookup until the object/background winner and alpha path actually need them.
- [x] Mode 0 final composition now resolves visible background ordering and target-2 eligibility with one per-pixel staged-row scan that both the object path and background path reuse.
- [x] Mode 0 final composition now dispatches backdrop-only spans and single-background spans through dedicated row-buffer fast paths, so those common cases no longer pay the generic visible-background scan used for multi-background spans.
- [x] Mode 0 now stages per-pixel visible-background winner and target-2 layer indices into the reusable workspace before final composition, so the remaining multi-background compositor path reads compact row metadata instead of rescanning staged background visibility during the final pass.
- [x] Mode 0 now also stages the per-pixel object-vs-background winner decision into the reusable workspace, so the final compositor no longer recomputes frontmost-object priority against the current background/backdrop candidate in both output paths.
- [x] Mode 0 now also stages per-pixel target-1 color-effect enable state plus backdrop-vs-background alpha target-2 selection into the reusable workspace, so the final compositor no longer re-derives those color-effect decisions across its generic and span-specialized paths.
- [x] Mode 0 now also stages one per-pixel composition-kind row, so the final compositor branches on a narrow precomputed output class instead of open-coding the remaining backdrop/object/background winner and alpha shape in each resolver.
- [x] Mode 0 composition-kind generation now also consumes a staged per-pixel object target-1 color-effect row, so it no longer walks compositing spans just to recover that flag while deciding the final output class.
- [x] Mode 0 now also stages per-pixel frontmost-object semi-transparency state, so composition-kind generation no longer looks back into the object row to recover object mode while deciding alpha eligibility.
- [x] Mode 0 final composition now streams through one common color resolver and one common rich-output resolver for every span, with the old backdrop-only and single-background special-case resolver split removed because the staged composition-kind row already encodes those outcomes.
- [x] Mode 0 final composition now also stages backdrop colors and resolved frontmost/alpha-target background ids in the workspace, so the remaining final resolvers no longer map layer indices back through span state for every pixel.
- [x] Mode 0 now also stages the frontmost non-object candidate priority in the workspace, so the object-winner row no longer rebuilds backdrop/background compositing candidates just to compare object priority per pixel.
- [x] Visible-frame capture now writes mode-specific scanline colors directly into the destination row, so the hot frame-capture path no longer builds a generic `GbaPpuScanlineOutput` wrapper first.
- [x] The common Mode 0 scanline color-write path now skips the `GbaPpuMode0ScanlineOutput` container, the `pixels[]` query array, and `workspace.record_mode_0_pixel(...)`, while leaving the richer query surface intact for tests and tooling.
- [x] The common Mode 0 scanline color-write path now resolves final colors through a color-only per-pixel path instead of constructing rich `GbaPpuMode0ScanlineOutputPixel` metadata on the hot capture path.
- [x] The common Mode 0 scanline color-write path now prepares raw layer/compositing/backdrop state directly instead of routing through the richer `GbaPpuMode0RenderContext` wrapper.
- [x] The common Mode 0 scanline color-write path now builds one compact visibility-derived span plan directly instead of allocating the full `resolve_layer_plan() -> resolve_compositing_plan() -> resolve_color_effect_plan() -> resolve_backdrop_plan()` chain first.
- [x] The richer Mode 0 query surface now reuses the same compact visibility-derived span plan as the common color-write path instead of rebuilding the full planner chain first.
- [x] The richer Mode 0 query surface now also sources final pixel colors from the same common color resolver as the hot path, instead of recomputing blend math inside the rich-output resolver.
- [x] Mode 0 composition-state setup now also stages frontmost and alpha-target background colors in the workspace, so the final color resolver no longer re-fetches background-side colors through ids and text-row lookups on every pixel.
- [ ] The richer Mode 0 query surface still resolves output one pixel at a time, but it now does so from the compact common span plan instead of the full planner chain.
- [ ] Mode 0 final composition still runs one pixel at a time and still evaluates blend/priority rules per pixel even though candidate shape is now narrowed to direct row-buffer reads.
- [ ] Text backgrounds outside the new Mode 0 row path are still resolved on demand from inner loops through `resolve_text_background_pixel_from_background_layer_with_cache(...)`.
- [ ] Object pixels outside the new Mode 0 row path are still queried per pixel, although the current bitmap, affine, and Mode 1 loops now reuse scanline-local resolved object rows instead of re-decoding identical tile rows on each pixel.
- [ ] The object cache still scans all 128 OAM headers for every rendered scanline, although it now rejects whole horizontal ranges earlier by checking overlap against object-visible window spans before full attribute decoding.
- [ ] The current planner-heavy representation is clean for correctness, but it keeps bouncing between many small value types instead of letting the renderer stream through compact row-local buffers.

### Current architectural reading

The current renderer is best described as:

- prepare scanline state
- derive several segmented plans
- for each pixel, ask those plans what candidates exist
- lazily resolve background pixels and object pixels
- composite the answer

That shape is correctness-friendly, but it is not the cheapest steady-state architecture when Mode 0 dominates the profile.

## Architecture Thesis

The next win is to move from a planner-heavy per-pixel compositor to a row-buffer renderer.

The target Mode 0 stack is:

- [ ] one scanline preparation snapshot
- [ ] one compact row workspace for the scanline
- [ ] row generation passes for the active background layers and objects
- [ ] one cheap final compositing pass over prebuilt row data
- [ ] one capture/publish handoff that reuses the rendered scanline directly

In other words: do the expensive layer-specific work once per contributing row or span, not once per candidate per pixel.

## Hot-Path Design Rules

### Storage rules

- [ ] Keep scanline workspaces machine-owned and reusable.
- [ ] Prefer fixed-size row arrays and SoA-style parallel buffers over long-lived arrays of large composite structs.
- [ ] Keep row-local metadata in dense arrays keyed by pixel index or compact span index.
- [ ] Keep per-layer caches close to the row renderer that uses them.
- [ ] Keep hot row representations lane-shaped and contiguous so portable SIMD stays available without architecture-specific rewrites.
- [ ] Keep similar small hot-path objects adjacent in memory instead of scattering them across many independently-owned allocations.

### Allocation rules

- [ ] No heap allocation while rendering a visible scanline.
- [ ] No per-scanline owned `Vec`s for candidates, spans, or object lists.
- [ ] Reuse row workspaces, object staging, and tile-row scratch across scanlines.
- [ ] Reserve any remaining scratch up front where practical.
- [ ] If dynamic temporary storage survives in the renderer path, prefer `Arena` / `ScratchVec` style reuse over general-purpose allocation.

### Composition rules

- [ ] Build background rows before final composition instead of re-querying background candidates inside the final loop.
- [ ] Build object spans or row pixels before final composition instead of rescanning the object cache for every pixel.
- [ ] Keep final compositing narrow: pick frontmost layers, apply blend rules, write final color.
- [ ] Keep planner-style intermediate forms only where they still earn their keep for correctness or uncommon modes.
- [ ] Prefer portable-SIMD-friendly row transforms and chunk writes whenever the work is dense-lane rather than scatter-heavy.

## Mode-0-First Rebuild Strategy

The profile is strongly Mode 0 driven, so the rearchitecture should start there and then generalize.

- [ ] Treat Mode 0 as the first-class proving ground.
- [ ] Keep the existing path as the correctness oracle while the new row renderer is built in parallel.
- [ ] Generalize only after the Mode 0 row renderer wins in both profiling and test coverage.

## Phased Checklist

### Phase 1. Audit and isolate the current scanline query stack

Goal: make the existing planner stack explicit enough that we can replace pieces without losing correctness.

- [x] Introduce an explicit Mode 0 render context that packages the current scanline planner outputs without changing output behavior.
- [x] Inventory which `GbaPpuScanlinePreparation` fields are used by final color generation versus only by intermediate plan building.
- [x] Inventory which plan layers are genuinely reused across modes versus mostly feeding Mode 0.
- [ ] Add lightweight profiling or counters where needed to confirm:
  - [ ] how often text background row cache misses happen inside the final loop
  - [ ] how often object-cache scans walk deep into the object list
  - [ ] how often segmented plans collapse to one or two large spans but still pay per-pixel planner overhead
- [ ] Keep current semantics and tests intact while the audit lands.

Phase 1 done means:

- [x] we can point to the exact planner-to-inner-loop boundaries we intend to remove.

### Phase 2. Introduce a reusable scanline workspace

Goal: give the renderer one machine-owned place to store row-local state without heap churn.

- [x] Add a reusable PPU scanline workspace owned by the machine or PPU controller.
- [ ] Store row-local output in compact parallel arrays, for example:
  - [x] final colors
  - [x] background/frontmost source ids
  - [x] backdrop colors or blend metadata
  - [x] object-hit metadata
- [x] Add reusable row caches for background tile rows and object row spans.
- [x] Keep the workspace bounded and fixed-capacity for the visible scanline width.
- [ ] Audit any remaining temporary renderer-side containers and either fold them into the workspace or move them onto `Arena` / `ScratchVec` style reusable scratch.

Phase 2 done means:

- [ ] the renderer has a stable hot-path memory layout to target.

### Phase 3. Replace per-pixel text background resolution with row generation

Goal: render active text backgrounds into row-local buffers before final composition.

- [x] Build a text background row generator that emits one row buffer per active background layer.
- [x] Resolve tile-row fetches once per touched tile span instead of once per candidate query.
- [ ] Keep the text row streamer shaped for portable SIMD from decode through row write, not just for isolated color transforms.
- [ ] Keep mosaic and scroll anchoring exact while generating row data.
- [ ] Encode only the metadata the final compositor needs, not a heavyweight per-pixel object graph.
- [ ] Keep the existing path available as the correctness oracle during rollout.

Phase 3 done means:

- [x] Mode 0 backgrounds no longer depend on `resolve_text_background_pixel_from_background_layer_with_cache(...)` from the final pixel loop.

### Phase 4. Replace per-pixel object queries with object span or row emission

Goal: stop rescanning the object cache for every pixel.

- [x] Build a scanline object staging pass that emits frontmost object coverage into a row buffer or compact spans.
- [x] Object row staging now reuses one decoded object tile row per touched tile-row span.
- [ ] Keep object row decode and variant-color handling shaped for portable SIMD where the work stays dense and contiguous.
- [ ] Keep object priority, transparency, object-window behavior, and blend-target metadata exact.
- [x] Replace insertion-sorted object hits in the final loop with one row-local lookup.
- [x] Reuse object staging storage across scanlines.
- [x] Cull object-cache work earlier when visibility windows prove that a scanline or horizontal pixel range cannot show objects.

Phase 4 done means:

- [ ] the final compositor no longer scans the object cache per pixel.

### Phase 5. Collapse planner-heavy final composition into one row pass

Goal: make final composition a cheap streaming pass over prebuilt row data.

- [x] Replace `resolve_mode_0_output_candidates(...)` style per-pixel candidate walks with direct row-buffer reads.
- [ ] Apply backdrop, layer priority, object priority, and alpha/brightness rules in one final pass.
- [ ] Keep variant palette handling and target-1/target-2 semantics exact.
- [ ] Keep the final pass branch-light and data-local.
- [ ] Look for chunkable composition/color-write segments where portable SIMD can replace scalar final-color streaming without introducing scatter-heavy writes.

Phase 5 done means:

- [ ] Mode 0 visible scanline composition is row-buffer driven rather than planner-query driven.

### Phase 6. Tighten the capture path and remove duplicate query work

Goal: stop paying extra query overhead around scanline capture once the new renderer owns the hot path.

- [x] Rework visible-frame capture so it can consume the new rendered scanline directly.
- [x] Remove planner/query layers that no longer serve the common path.
- [x] Keep optional query APIs for tooling/tests where they still add value, but route them through the cheaper renderer path where possible.
- [ ] Reprofile the PPU stack after the new Mode 0 path lands.

Phase 6 done means:

- [ ] the common visible-frame capture path no longer rebuilds unnecessary scanline query structure around the renderer.

### Phase 7. Widen to the rest of the GBA display modes

Goal: generalize the row-renderer shape after Mode 0 proves out.

- [ ] Extend the row workspace approach to Mode 1 text+affine composition.
- [ ] Reevaluate how much of the old segmented planner stack affine and bitmap modes still need.
- [ ] Add mode-specific row generators where that is cheaper than forcing everything through one generic planner.
- [ ] Reprofile again before deleting the old paths.

Phase 7 done means:

- [ ] the PPU renderer architecture is ready to scale across the common GBA modes instead of only the current Mode 0 hotspot.

## Suggested First Implementation Bet

If we only take one PPU architectural step first, it should be:

- [ ] build a reusable Mode 0 scanline workspace and move text background resolution out of the final per-pixel loop.

Why this first:

- it attacks the hottest clearly-audited stack
- it sets up the memory layout that later object and compositor work can reuse
- it gives us a correctness-preserving path to compare against the current planner-heavy implementation

## What Not To Chase First

- [ ] Small helper cleanups in the current per-pixel resolver.
- [ ] More tiny caches layered on top of the current planner-heavy pixel loop.
- [ ] Presentation-side color conversion work before the PPU renderer itself is structurally cheaper.
- [ ] Multi-threaded rendering experiments that would complicate determinism before the single-threaded architecture is cleaned up.
