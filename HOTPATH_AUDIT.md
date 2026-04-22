# Hot Path Audit

## Scope

This audit is based on the new `app-desktop` profile sample supplied on April 21, 2026.

Reading rules for this profile:

- `spawn_session_worker`, `std::thread`, and top-level `winit` wrappers are mostly carriers, not the real root causes.
- Many entries are inclusive. We care about hot *paths*, not just hot functions.
- The goal here is not "trim 5% from a helper." The goal is to identify architectural changes that could plausibly produce a **10x improvement on an impactful path**.

## Executive Read

The old audit is now stale in two important ways:

- The fixed `request_repaint_after(16 ms)` loop in `app.rs` is gone.
- The old post-scanline color extraction / full-frame copy chain is no longer a first-order hotspot in this sample.

That is good news. It means some earlier cleanup worked.

The bad news is that the remaining cost is now concentrated in deeper steady-state architecture:

- ARM instruction execution, fetch classification, and timing bookkeeping.
- Runtime chunk scheduling across timers/audio/serial/PPU.
- Mode 0 scanline composition.
- DMA transfer routing through generic detached-memory infrastructure.
- Full desktop-shell repaint/present churn every time a frame is published.

Those are much more "shape of the pipeline" problems than "optimize this one function" problems.

## What Looks Improved Since The Last Audit

These items appear materially less important in the new data:

- The old fixed-rate desktop repaint clock was removed from [`app.rs`](dolrus/source/app/app-desktop/src/app.rs). The UI is still expensive, but not for the same reason as before.
- The scalar post-render color extraction work is no longer a top hotspot. Recent sessions added raw-color scanline storage and SIMD scanline-to-`ColorImage` conversion, and the new profile reflects that.
- Bitmap mode row loading got a new bulk-copy fast path in recent sessions. The current sample is still dominated by Mode 0 work, so bitmap-mode cleanup is not the main story right now.

That does **not** mean presentation is solved. It means the remaining presentation cost is now mostly about whole-shell repaint behavior and texture upload cadence, not the old scalar conversion layer.

## Biggest 10x Candidates

| Priority | Area | Profile evidence | Why the current shape is expensive | What would enable a real 10x |
| - | - | - | - | - |
| 1 | ARM execution architecture | `GbaMachine::step_into` 79.17% inclusive, `execute_arm7tdmi_instruction_budget` 78.89%, `execute_next_arm7tdmi_instruction` 39.91%, THUMB dispatch 7.29%, `begin_instruction_cycle_counting` 6.02%, `load_current_opcode_bits` 4.56% | Every instruction still pays for fetch-stream classification, timing-surface use, memory routing, and interpreter dispatch. The obvious cache rebuild cliffs have been reduced, but the core model still rediscovers too much per instruction. | Move to a decoded interpreter / block cache. Decode THUMB/ARM instructions once into compact ops carrying handler shape, timing metadata, and common memory behavior. Use slow paths only for IO, self-modifying regions, and exceptional timing cases. |
| 2 | Runtime chunk scheduler | `record_instruction_timer_audio_step_chunks` 25.89%, `record_runtime_step_chunk` 25.46%, `try_step_runtime_chunk_eventlessly` 12.59%, `step_runtime_chunk` 12.28%, timer/audio helpers spread across 1-4% | Even the "eventless" path still polls timers/audio/serial, steps them, and performs readback/bookkeeping work chunk after chunk. The machine is spending a lot of time deciding whether nothing happened. | Introduce machine-level cached deadlines for timers/audio/serial/PPU. Advance raw internal state to the next deadline instead of polling each subsystem on every runtime chunk. Commit visible MMIO readbacks lazily at true boundaries or on reads. |
| 3 | Mode 0 PPU scanline composition | `resolve_scanline_output_from_register_bank` 10.15%, `resolve_scanline_output` 9.98%, `resolve_mode_0_scanline_output` 9.85%, `resolve_mode_0_scanline_output_pixel` 6.86%, text/object helpers 1-3% | The renderer is still fundamentally a per-pixel query/composite engine. It resolves background candidates and object visibility inside the scanline loop instead of rendering whole spans/rows first and compositing cheaply after. | Turn Mode 0 into a true line renderer: render text layers into row buffers, rasterize object spans once, then run one cheap compositing pass across the line. |
| 4 | DMA routing architecture | `service_all_pending_dma_transfers_with_audio_mmio_replay_summary` 5.92%, `service_next_dma_transfer_with_summary` 5.86%, `with_io_register_bank_and_non_io_memory_mut` 5.72%, `MappedBus::with_detached_device_view_mut` 5.34% | DMA is paying generic bus detachment and device-view routing overhead on a hot path with a fixed GBA memory topology. The abstraction is cleaner than the workload. | Add a specialized `GbaDmaFastMemoryView` for the common steady-state path with direct references to WRAM/VRAM/palette/OAM/cartridge/IO. Batch sequential transfers when no MMIO-visible boundary interrupts them. |
| 5 | Desktop shell repaint / present path | `winit` / `user32` / `run_ui_and_paint` around 18-20%, `app::update` 8.49%, `MainWindowView::ui` 8.07%, `DockRootView::ui` 6.86%, viewport sync/upload around 1-2% | The worker thread calls `context.request_repaint()` on each published frame from [`desktop_gba_session.rs`](dolrus/source/app/app-desktop/src/models/desktop/desktop_gba_session.rs). That wakes the whole docked workspace, not just the viewport. The profile shows the shell paying for it. | Decouple viewport presentation from full-workspace repaint. Move live GBA presentation into a render surface or invalidation path that does not require re-running the entire dock/UI tree each frame. |

## Current Architectural Read

### 1. CPU is now the main "big enough to matter" path.

The hottest meaningful path is:

- `spawn_session_worker`
- `GbaMachine::step_into`
- `execute_arm7tdmi_instruction_budget`
- `execute_next_arm7tdmi_instruction`

This matters because it is both:

- already the dominant cost in the sample, and
- the path that scales directly with every additional active GBA.

Recent work already chipped away at obvious overhead, but the profile still shows a lot of repeated instruction-time work:

- instruction-cycle-counter setup,
- opcode fetch stream handling,
- access timing surface lookups,
- memory access classification,
- generic interpreter dispatch.

That means the remaining 10x opportunity is not another layer of tiny caches. It is a change in execution model.

Best architectural bet:

- Add per-address decoded op caches.
- Attach precomputed timing and access metadata to decoded ops.
- Execute straight-line decoded blocks until control-flow or external-event boundaries.
- Keep the slow path for IO and difficult timing edges.

This still fits an interpreter-first project. It just stops pretending every instruction is brand new.

### 2. Runtime stepping is still shaped like repeated polling.

The `step.rs` profile cluster is a strong signal that the machine spends too much time repeatedly asking:

- can timers step eventlessly,
- can audio step eventlessly,
- can serial step eventlessly,
- what chunk do we record,
- what summaries do we accumulate.

The timer code makes the shape especially clear:

- `cycles_until_next_eventless_boundary()` scans timers.
- `step_eventlessly()` still performs counter advancement and visible readback sync.
- `sync_visible_counter_readbacks()` writes counter readbacks even in the eventless path.

That is a good correctness shape, but not a good high-throughput shape.

Best architectural bet:

- Give each subsystem a cached "next interesting cycle."
- Keep a machine-level minimum deadline.
- Invalidate subsystem deadlines only on relevant MMIO writes or real boundary crossings.
- Delay visible register-bank synchronization until reads or true externally visible boundaries.

This is the best way to turn a polling-heavy path into a mostly arithmetic one.

### 3. Mode 0 still wants a line renderer, not a per-pixel resolver.

The Mode 0 profile is still hot enough that it deserves algorithmic attention, not just local tuning.

Current shape in [`gba_ppu_mode_0_scanline_output.rs`](dolrus/source/emulation/gba/emulation-gba-ppu/src/gba_ppu_mode_0_scanline_output.rs):

- compute compositing and backdrop segments,
- walk the scanline,
- resolve frontmost/background/object candidates per pixel,
- write both rich pixel structs and raw colors.

The recent raw-color-array work was good. It removed follow-up extraction cost.

But the expensive part is still before that:

- background row lookup is still queried from inside the pixel loop,
- object visibility is still resolved from inside the pixel loop,
- candidate assembly and blend decisions still happen per pixel.

Best architectural bet:

- build per-layer row buffers first,
- rasterize object coverage into scanline spans,
- composite the finished row once.

If we want a 10x-class win on the PPU path, this is where it comes from.

### 4. DMA is paying abstraction tax on a fixed topology.

The DMA cluster is one of the clearest "architecture versus hot path" cases in the sample.

The expensive part is not just copying bytes. It is:

- opening detached views through the generic bus,
- splitting IO versus non-IO memory access,
- routing every transfer unit through a flexible abstraction layer.

That flexibility is useful for architecture and tests, but the steady-state GBA DMA path already knows its topology.

Best architectural bet:

- keep the generic bus path for correctness and fallback,
- introduce a specialized DMA access view for the common path,
- pre-resolve common source/destination route classes,
- batch contiguous transfer runs.

This is a strong candidate for a large improvement without changing emulation semantics.

### 5. Presentation is still too "whole desktop" for a live viewport workload.

The old audit blamed the fixed repaint timer. That specific issue is gone.

The new issue is narrower and more accurate:

- the emulation worker publishes a frame,
- [`desktop_gba_session.rs`](dolrus/source/app/app-desktop/src/models/desktop/desktop_gba_session.rs) calls `context.request_repaint()`,
- the full docked desktop shell wakes up,
- the profile shows `winit`, `user32`, `MainWindowView`, `DockRootView`, and other shell code paying for it.

The viewport-side copy/upload path is no longer the dominant problem by itself:

- `sync_client_display_buffer_from_visible_frame` is only around 1.7%,
- scanline-to-`ColorImage` SIMD copy is only around 1.7%,
- color packing is only around 1.1%.

That means the best host-side architectural win is no longer "optimize the copy routine again."

It is:

- stop treating "one new GBA frame exists" as "rerun the whole desktop shell,"
- isolate live viewport presentation from the rest of the docked workspace,
- avoid waking game library / output / titlebar / docking code every frame.

## What Not To Chase In Isolation

These appear in the profile, but they are mostly symptoms of hotter parent loops:

- `GbaTimerControl::enabled`
- `GbaTimerId::index`
- `GbaTimerController::read_control`
- `GbaDmaChannelId::bit_mask`
- `instruction_cycle_counter` leaf helpers
- small scanline pack/copy helpers

If these matter, the real fix is usually:

- fewer loop iterations,
- cached masks / cached deadlines,
- predecoded metadata,
- or removal of the parent path entirely.

## Recommended Order

1. Start a decoded-op ARM/THUMB fast path plan. This is the largest scalable win.
2. Rework runtime stepping around cached subsystem deadlines instead of repeated eventless polling.
3. Replace Mode 0 per-pixel composition with scanline row/span rendering.
4. Specialize DMA away from detached generic bus routing on the common path.
5. Decouple live viewport presentation from whole-shell desktop repaint.

## Bottom Line

The new data says the old easy wins were real, but we are now through them.

The remaining serious opportunities are architectural:

- decode instructions once instead of reclassifying them forever,
- schedule subsystem deadlines instead of polling them chunk by chunk,
- render Mode 0 scanlines as rows/spans instead of per-pixel candidate queries,
- route DMA through a GBA-specific fast path,
- and stop repainting the whole docked desktop just because one viewport published a new frame.

If we want a path that can plausibly move by an order of magnitude, those are the bets worth making.
