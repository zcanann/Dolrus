# Hot Path Audit

## Scope

This audit treats the supplied profile as a **single-GBA** sample and assumes the intended target is **up to 6 simultaneous GBAs**. In that world, even a 1-2% single-device hotspot is already meaningful.

Important reading rules for this profile:

- The big `spawn_session_worker` / `std::thread` frames are wrappers, not root causes.
- Many entries are **inclusive**. For example, `record_runtime_step_chunk` and `record_instruction_timer_audio_step_chunks` are mostly expensive because of what they call.
- The right question is not "can we shave 10% off this function", but "what architectural change would remove this class of work from the steady-state hot path".

## Executive Read

The profile is no longer dominated by obvious allocation cliffs. The remaining cost centers are repeated whole-system work:

- Per-instruction CPU fetch/timing/bookkeeping.
- Per-runtime-chunk timer/audio/PPU scheduling and summary work.
- Per-scanline PPU composition.
- Per-frame CPU-side image materialization and desktop/UI repaint churn.
- Per-DMA-transfer generic detached-bus routing.

That means most real 10x opportunities are **not** local function cleanups. They require changing the shape of the hot path.

## Biggest 10x Candidates

| Priority | Area | Profile evidence | Why the current shape is expensive | What it would take for a real 10x |
| - | - | - | - | - |
| 1 | Desktop repaint + present path | `winit` / `user32` / `run_ui_and_paint` roughly 20-22%, `app::update` forces `request_repaint_after(16 ms)` at [app.rs](dolrus/source/app/app-desktop/src/app.rs), texture upload in [viewport_view.rs](dolrus/source/app/app-desktop/src/views/viewport/viewport_view.rs) | The whole desktop shell is being driven at a fixed 60 Hz whenever a session is active, even if only the viewport changed. That means docking, layout, message dispatch, and painting all stay hot. | Make presentation event-driven instead of full-shell fixed-rate. Only repaint when a new frame arrives, input changes, or UI state changes. Stop using the docked workspace itself as the pacing clock. If 6 GBAs are visible, batch them into one atlas or one compositor pass instead of six independent texture/update paths. This is one of the cleanest ways to get an order-of-magnitude host-side win. |
| 2 | Frame materialization and extra client buffers | `capture_current_visible_scanline` 8.34%, `write_visible_frame` 8.23%, `copy_visible_frame_to_color_image` 8.16%, `copy_raw_gba_scanline_to_color_image_row_simd` 8.05%, `pack_gba_colors_to_color32` 5.18% | We currently build scanline output, copy it into `GbaMachineVisibleFrame`, then convert that again into `ColorImage` for the client. The core issue is not "software vs GPU"; it is that the software path is carrying extra full-frame representations the machine does not actually need. | Collapse the pipeline. The normal path should be `scanlines/native GBA output -> client display buffer`, not `scanlines -> emulator-owned full frame -> client-owned full frame`. Keep richer intermediate frame objects only where debugging or inspection truly needs them. This is one of the biggest plausible wins in the software presentation path. |
| 3 | Mode 0 scanline renderer | `resolve_scanline_output_from_register_bank` 8.11%, `resolve_mode_0_scanline_output` 7.75%, `resolve_mode_0_scanline_output_pixel` 5.41%, text/object helpers around 1.5-2.5% each | The renderer is still fundamentally per-pixel and repeatedly resolves candidates from layered state. Object lookup is scanline-cached, but each pixel still walks cached objects and background sources in a high-overhead way. | Replace per-pixel candidate resolution with a scanline raster pipeline. Pre-rasterize active background rows and object spans into line buffers, then do one cheap compositing pass. `resolve_object_cache` in [gba_ppu_object_pixel.rs](dolrus/source/emulation/gba/emulation-gba-ppu/src/gba_ppu_object_pixel.rs) should evolve from "sorted list scanned for every pixel" into span coverage buffers. `text_source_color_with_cache` in [gba_ppu_text_background_pixel.rs](dolrus/source/emulation/gba/emulation-gba-ppu/src/gba_ppu_text_background_pixel.rs) should feed row renderers, not per-pixel queries. This is the main path to a 10x PPU win. |
| 4 | Runtime chunk scheduler and eventless stepping | `record_instruction_timer_audio_step_chunks` 22.78% inclusive, `record_runtime_step_chunk` 22.38% inclusive, `try_step_runtime_chunk_eventlessly` 11.26%, `step_runtime_chunk` 10.51%, timers/audio functions scattered through the 1-3% range | Even when nothing interesting happens, we still ask multiple subsystems whether work is needed, step them, sync register-bank-visible state, and record summaries. The eventless path is cheaper than the eventful path, but it still does too much per chunk. | Introduce a real "next event deadline" scheduler owned by the machine, not re-derived by polling each subsystem for every chunk. Timers/audio/serial should cache their next boundary and invalidate it only on relevant MMIO writes. Eventless stepping should advance raw internal counters without repeated readback syncs, and visible register-bank state should be committed only at boundaries or on reads. This is the best 10x route for the timer/audio/runtime cluster. |
| 5 | DMA detached-bus routing | `service_all_pending_dma_transfers_with_audio_mmio_replay_summary` 5.11%, `service_next_dma_transfer_with_summary` 5.04%, `with_io_register_bank_and_non_io_memory_mut` 4.91%, `MappedBus::with_detached_device_view_mut` 4.67% | DMA is paying generic-bus costs in a fixed GBA topology. Splitting device arrays and routing through detached bus views is architecturally clean, but the hot path already knows exactly which memory families exist. | Add a specialized `GbaDmaFastMemoryView` for the real steady-state DMA path. Give it direct references to EWRAM, IWRAM, palette, VRAM, OAM, cartridge, and IO instead of going through `MappedBus` detachment. Keep the generic bus for correctness paths and tests if needed, but stop paying that abstraction tax on every DMA unit. Also batch same-channel sequential transfers instead of committing one transfer unit at a time when no MMIO-visible boundary intervenes. This is a realistic 10x candidate for the DMA-routing slice. |
| 6 | ARM interpreter fetch/timing/data access | `execute_next_arm7tdmi_instruction` 34.43%, THUMB dispatch 6.79%, `begin_instruction_cycle_counting` 4.99%, `load_current_opcode_bits` 4.14%, `read_mapped_halfword_aligned_fast` 2.21%, `instruction_cycle_counter::new_with_timing_surface` 2.08% | Recent work has already removed obvious rebuilds, so the remaining cost is structural: every instruction still pays for fetch classification, timing accounting, memory routing, and generic interpreter dispatch. More small caches will help, but they will not get to 10x. | A 10x CPU-side win requires a decoded-interpreter or block-cache design. Decode THUMB/ARM instructions once into a compact form that carries opcode shape, common memory behavior, and base timing metadata. Have ROM and stable RAM pages use direct fast handlers, with a slow path for IO/self-modifying edges. Keep the model interpreter-only if desired, but stop rediscovering the same instruction facts every execution. Without this class of change, 10x on the ARM hot path is unlikely. |

## What Is Actually Worth Doing

### 1. Stop treating the desktop shell as the frame clock.

Relevant code:

- [app.rs](dolrus/source/app/app-desktop/src/app.rs): fixed `request_repaint_after`.
- [viewport_view.rs](dolrus/source/app/app-desktop/src/views/viewport/viewport_view.rs): per-frame texture sync/upload.
- [dock_root_view.rs](dolrus/source/app/app-desktop/src/ui/widgets/docking/dock_root_view.rs): repaint requests during docking activity.

Why this matters:

- The log shows a very large host/UI tax before we even count the emulation worker.
- At 6 GBAs, a fixed-rate full-workspace redraw is exactly the wrong shape.

10x path:

- Drive repaints from frame publication, not from `update()` timers.
- If the viewport tab is hidden, stop uploading/presenting live frames.
- Composite multiple GBA surfaces in one present path instead of independent texture churn.
- Long term, consider a viewport-specific render surface that does not force the whole dock tree through layout/paint every frame.

### 2. Remove the extra emulator-owned client frame buffer chain.

Relevant code:

- [desktop_gba_session.rs](dolrus/source/app/app-desktop/src/models/desktop/desktop_gba_session.rs): `write_visible_frame`, `copy_visible_frame_to_color_image`, SIMD color packing.
- [visible_frame.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/visible_frame.rs): scanline capture.
- [gba_machine_visible_frame.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine_visible_frame.rs): stored full-frame color buffer.

Current shape:

- PPU resolves scanline objects.
- Scanline output writes `GbaPpuColor` values into `GbaMachineVisibleFrame`.
- Desktop copies those colors into `ColorImage`.
- The client then presents from that second full-frame representation.

10x path:

- Do not keep an extra emulator-owned RGBA-ish full frame just because the client wants a display buffer.
- Let the client build its own display buffer directly from scanlines or another native software-render form.
- Prefer `scanlines/native output -> client display buffer`.
- Keep richer scanline/output objects behind a debug or introspection lane, not in the default present loop.

### 3. Turn the PPU into a line renderer, not a per-pixel query engine.

Relevant code:

- [gba_ppu_mode_0_scanline_output.rs](dolrus/source/emulation/gba/emulation-gba-ppu/src/gba_ppu_mode_0_scanline_output.rs)
- [gba_ppu_object_pixel.rs](dolrus/source/emulation/gba/emulation-gba-ppu/src/gba_ppu_object_pixel.rs)
- [gba_ppu_text_background_pixel.rs](dolrus/source/emulation/gba/emulation-gba-ppu/src/gba_ppu_text_background_pixel.rs)

The current code is already organized cleanly, but the algorithm is still expensive:

- `resolve_object_cache` builds a sorted object list for the scanline.
- `resolve_object_pixel_from_visibility_with_cache` still walks cached objects per pixel.
- Text background helpers cache tile rows, but the top-level flow still asks background/object questions pixel by pixel.

10x path:

- Build per-layer scanline buffers once.
- Rasterize active object spans once.
- Composite once.
- Avoid per-pixel object scanning and repeated candidate assembly.

This is the single most plausible route to a large PPU win without compromising correctness.

### 4. Replace polling-style eventless stepping with cached deadlines.

Relevant code:

- [step.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/step.rs)
- [gba_timer_controller.rs](dolrus/source/emulation/gba/emulation-gba-timers/src/gba_timer_controller.rs)
- [runtime_mixing.rs](dolrus/source/emulation/gba/emulation-gba-audio/src/gba_audio_controller/runtime_mixing.rs)

The profiler showing `GbaTimerControl::enabled`, `GbaTimerId::index`, `cycles_until_next_eventless_boundary`, and timer/audio stepping is a symptom of repeated polling and tiny loops. Those leaf functions are not the real problem by themselves.

10x path:

- Maintain an aggregate next-boundary cache at the machine level.
- Maintain active timer/channel masks so idle timers are not reconsidered every chunk.
- Do not sync visible readbacks on every eventless advance.
- Let subsystems publish "next interesting cycle" and update it only on writes or actual boundary crossings.

This turns many tiny repeated costs into infrequent invalidation costs.

### 5. Specialize DMA around the real GBA topology.

Relevant code:

- [dma_service.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/dma_service.rs)
- [gba_memory_map.rs](dolrus/source/emulation/gba/emulation-gba-memory/src/gba_memory_map.rs)
- [mapped_bus.rs](dolrus/source/emulation/emulation-common/emulation-common-bus/src/mapped_bus.rs)

The current implementation is generic and correct, but DMA is paying abstraction overhead on a path that is both frequent and structurally fixed.

10x path:

- Replace detached-bus DMA routing with a specialized fixed-field view.
- Pre-resolve common route classes for source/destination pairs.
- Collapse contiguous sequential transfers into one tight loop when no MMIO-visible side effect interrupts them.

This should be treated as a hot-path specialization, not as a rejection of the broader bus architecture.

### 6. Accept that CPU 10x means decoded interpretation.

Relevant code:

- [arm7tdmi_execution.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_execution.rs)
- [arm7tdmi_memory.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_memory.rs)
- [instruction_cycle_counter.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_timing/instruction_cycle_counter.rs)
- [access_cycles.rs](dolrus/source/emulation/gba/emulation-gba-machine/src/gba_machine/arm7tdmi_timing/access_cycles.rs)

Recent sessions already attacked the obvious fetch-stream/timing rebuild work. That was the right move, but it also means the remaining cost is the interpreter model itself.

Realistic read:

- Another few rounds of hot-path caching may get noticeable wins.
- They are very unlikely to produce an order-of-magnitude gain.

10x path:

- Per-address decoded op cache.
- Fast handlers for common THUMB op families.
- Pre-resolved timing/memory metadata attached to decoded ops.
- A slow path only for IO, exceptional timing cases, and self-modifying regions.
- Optionally, execute straight-line blocks until a control-flow or external-event boundary instead of one instruction at a time.

That still fits the "interpreter-first" project direction. It just stops re-decoding and re-classifying the same work forever.

## Hot Leafs That Should Not Be Optimized In Isolation

These show up because their parent loops are too hot:

- `GbaTimerControl::enabled`
- `GbaTimerId::index`
- `GbaDmaChannelId::bit_mask`
- small SIMD shift helpers in the frame conversion path

If these matter in profile, the fix is usually:

- fewer loop iterations,
- active masks instead of full scans,
- pre-expanded metadata,
- or removal of the entire parent path.

Hand-tuning these leaf functions without changing the parent algorithm is unlikely to move the real wall clock.

## Recommended Order

1. Fix desktop repaint/present pacing and hide-or-batch inactive viewports.
2. Cut the extra frame-buffer chain so the client builds its display buffer directly from native output.
3. Introduce cached next-event deadlines for runtime stepping.
4. Specialize DMA routing away from detached generic bus views.
5. Rebuild the PPU around scanline raster buffers instead of per-pixel candidate resolution.
6. Start a decoded ARM/THUMB interpreter fast path.

## Bottom Line

The profile says we are past the easy zero-allocation wins. The next serious gains require removing repeated work classes:

- stop redrawing the whole desktop to show a new frame,
- stop carrying extra full-frame client buffers the machine does not need,
- stop composing scanlines pixel-by-pixel,
- stop polling timers/audio/serial for every chunk,
- stop routing DMA through generic detached-bus machinery,
- and stop executing the CPU as if every instruction were brand new.

That is the level of change required to make the 6-GBA target credible.
