# GBA PPU Scale-Out Plan

Status: supporting guardrail.

Current note: PPU scale-out remains a real long-term constraint, but it is not the active performance lane while CPU execution and prepared-image mutation dominate the profile. Use this document only to judge PPU work once PPU is again the measured bottleneck.

Purpose: keep the GBA PPU cheap enough that "6 GBAs plus a GC emulator" still feels like normal operation instead of an emergency optimization scenario.

This is a companion to `gba-ppu-renderer-plan.md`. That document tracks the renderer rearchitecture itself. This one exists to keep our optimization bar honest: a path that looks merely "fine" for one GBA can become unacceptable once it is multiplied across many live devices and then stacked next to GC/Wii costs.

Current companion note: `docs/architecture/plans/gba-performance-next-architecture-wins.md` records the latest four-GBA desktop profile read. That profile points at bitmap scanline capture as a live target, while keeping the same scale-out rule: PPU timing remains exact, and only host publication may drop work.

## Operating Assumption

- The target is not "one GBA runs acceptably."
- The target is "several GBAs are nearly free relative to the rest of the session."
- Any hot path that survives visible rendering on every scanline should be treated as multiplied by:
  - 160 visible scanlines per frame
  - 59.7 frames per second
  - up to 6 concurrent GBAs
  - plus concurrent non-GBA emulation and app overhead

In practice, this means we should be suspicious of any repeated visible-scanline work even when its single-instance profile percentage looks modest.

## Cost Rules

- Never pay per pixel for work that can be paid per tile row, per span, per layer, or per scanline.
- Never rebuild generic planner/query structures on the common visible path if a denser mode-specific representation will do.
- Never let correctness-only query surfaces dictate the shape of the hot capture path.
- Never accept "small" repeated costs without asking what they look like at 6x GBA scale.
- Prefer removing categories of work over shaving instructions inside a category that still runs too often.
- Prefer portable SIMD wherever the work is genuinely dense-lane and contiguous, and reshape data first when the current layout blocks it.
- Prefer reusable scratch storage, adjacency, and fixed-capacity hot-path layouts over general allocation and pointer-heavy object graphs.

## What "Stupidly Free" Means Here

The PPU should trend toward this shape:

- one scanline register snapshot
- one compact visibility/span derivation
- one dense row-generation pass per contributing layer class
- one narrow final compositing pass
- one direct scanline write into the published frame buffer

The common path should not look like:

- ask multiple planner layers per pixel
- rediscover layer identity repeatedly
- rebuild rich pixel structs only to unpack them immediately
- scan the same background/object lists multiple times for the same scanline

## Priority Order

### 1. Remove repeated visible-scanline work first

The best wins come from deleting entire classes of repeated work:

- per-pixel candidate discovery
- per-pixel cache-entry setup
- per-pixel source-coordinate rebuilding
- per-pixel row decode or per-pixel object-cache rescans

### 2. Favor streaming representations

For hot paths, prefer representations that let the renderer stream forward through memory:

- tile-row streamers over random query helpers
- span buffers over repeated candidate walks
- SoA row workspaces over arrays of composite structs
- mode-specific compact plans over generic layered query surfaces
- lane-shaped row buffers over formats that force scalar gather/scatter work
- reusable scratch surfaces such as `Arena` / `ScratchVec` over short-lived heap-backed containers when fixed arrays are not sufficient

### 3. Keep mode-specific fast paths explicit

Mode 0 is worth specialized treatment if it is the dominant visible path. More generally:

- common modes should have explicit cheap paths
- uncommon/debug/tooling paths may stay richer if they do not contaminate capture
- generic query APIs should sit on top of cheap row data where possible, not beside it

### 4. Optimize for amortized session cost, not just local elegance

A helper that is beautifully general but sits in the common capture loop may be the wrong abstraction. We should prefer structures that:

- reuse scanline-local state aggressively
- make cache misses sequential and predictable
- keep temporary metadata narrow
- scale linearly with the actually visible work
- keep similar small hot objects adjacent in memory so the CPU sees a stream, not a pointer chase

## Remaining High-Leverage PPU Targets

These are the next classes of work to keep attacking until the PPU is boring in profiles:

- Final composition that still evaluates frontmost background/object and blend rules per pixel.
- Text-row generation paths that still route through generic cache/query plumbing instead of streaming sequential map/tile rows directly.
- Non-Mode-0 text/object users that still resolve pixels from inner loops instead of consuming staged rows.
- Object-cache construction that still touches too much OAM per scanline even after earlier culling.
- Query-oriented metadata reconstruction that still leaks into the common visible-frame path.
- Any remaining dense row decode/color/copy work that is still scalar only because the data shape has not been pushed fully portable-SIMD-friendly yet.
- Any remaining renderer-side temporary containers that still allocate or fragment small related objects instead of reusing dense scratch storage.

## Budget Mindset

When a profile shows a visible-scanline function at around 1-2%, that is not automatically "done." It should trigger two questions:

1. Is this cost unavoidable hardware work?
2. If six GBAs all pay it at once, are we still happy?

If the answer to 1 is no, or the answer to 2 is no, it is still a live optimization target.

## Guardrails

- Preserve timing, determinism, and visible correctness first.
- Keep optimization work understandable enough that future GC/Wii renderer work can reuse the same lessons.
- Prefer portable SIMD, dense memory access, and structural deletion of repeated work over architecture-specific tricks.
- Prefer `Arena`, `ScratchVec`, fixed-capacity workspaces, and adjacency-preserving layouts when temporary renderer storage cannot be eliminated entirely.
- Reprofile after each meaningful structural pass, but do not burn sessions on tiny isolated tweaks when the profile already points to a larger class of repeated work.

## Current Working Heuristic

For the GBA PPU, "good enough" means:

- the common visible path does almost no rediscovery work
- the remaining cost is dominated by genuinely necessary row decode/composition
- adding more GBAs scales roughly with visible content, not with avoidable control-flow overhead

If we are not there yet, the PPU is still a first-class optimization target.
