# GBA Performance Remaining Architecture Wins

Purpose: track only the GBA performance architecture work that is still open. Completed slices belong in session logs and narrower architecture notes.

The goal is structural speed without weakening the product model from the README: independent devices, deterministic TAS and lab events, machine-accurate memory and hardware behavior, and host presentation as an output of emulation rather than a shortcut around it.

Detailed working notes live in:

- `gba-runtime-chunk-scheduler-plan.md`
- `gba-ppu-renderer-plan.md`
- `gba-ppu-scaleout-plan.md`
- `arm7tdmi-execution-model-plan.md`
- `arm7tdmi-block-prefix-metadata-plan.md`

## Guardrails

- Do not optimize four repeated ROM launches by running one GBA and mirroring its state or outputs into the others.
- Adaptive stepping is allowed only between deterministic emulated boundaries.
- Host publication may drop or defer frames, but it must not skip hardware-visible PPU, timer, audio, DMA, IRQ, serial, TAS, or debug observation boundaries.
- Keep the generic interpreter and broad hardware service paths as audited fallbacks for unknown, MMIO-heavy, self-modifying, BIOS-sensitive, cross-machine-sensitive, or diagnostic-sensitive cases.
- Reprofile after several structural slices, not after every helper tweak.

## 1. Runtime Boundary Source Narrowing

The machine-local quiet-window proof is now established and consumed by CPU batching and runtime service. Remaining runtime work should move exact-boundary service down safely.

Remaining work:

- Continue narrowing `service_exact_runtime_boundary_cycle` by source.
- Audit simultaneous-source cases in this order: PPU plus DMA trigger, timer plus IRQ delay, serial activity, audio sample plus timer overflow.
- Eventlessly advance unaffected timer/audio/PPU/serial state for the same cycle where this is proven equivalent.
- Keep broad hardware chunk service as the fallback for unknown or multi-source cases until proven.
- Keep scheduler-only quiet-window stops conservative until explicit handling exists: `IrqEntryDeadline`, `LowPowerWake`, and `AudioMmioReplayWrite`.
- Keep runtime and DMA diagnostic counters gated so normal desktop playback does not pay diagnostic aggregation costs.

Exit criteria:

- Exact-boundary service moves down while HBlank, VBlank, timer overflow, DMA activation, audio sample, IRQ entry, and serial transfer state match the conservative path.
- Remaining runtime work moves out of `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, and `advance_eventless_runtime_cycles` where the contract is proven.

## 2. Thumb Block Transfer And Memory Payload Specialization

Thumb block transfer remains worth a focused phase after active-tail execution and runtime boundaries move down.

Remaining work:

- Precompute register-mask walk plans for stable decoded Thumb block transfers.
- Carry transferred word count, first register, last register, base writeback, empty-list, and PC-load facts as compact decoded metadata.
- Avoid repeated mask scans where the decoded form is stable.
- Specialize safe WRAM/ROM transfer payloads only where memory region and access ordering are proven.
- Leave MMIO, BIOS-sensitive, cartridge side-effect, executable-memory-writing, PC-load, and unusual writeback cases on generic paths until audited.
- Add invalidation tests before widening store-heavy cases.

Exit criteria:

- Thumb block-transfer decode and payload helpers move down without changing PC load, empty-list behavior, base-in-list load writeback, alignment, memory exception, or executable-RAM invalidation behavior.

## 3. PPU Row-Level Render And Publication Scale-Out

PPU is a second-tier batch after CPU/runtime work.

Remaining work:

- Run or expose a concise display-frequency diagnostic report: dominant display modes, direct-path hit rate, miss reasons, object/window/blending samples, and mode-4 frequency.
- Choose bitmap, text, affine, or object-row work from measured frequency.
- Reduce object cache construction cost for common object-enabled bitmap rows.
- Specialize direct mode-4 row writing and palette access where row shape is simple.
- Reuse staged object-row data across the scanline where visibility rules allow it.
- Keep alpha, windows, object-window, mosaic, and debug query behavior on audited fallbacks until proven.
- Use frame publication diagnostics to decide whether stale-frame dropping or frame-slot changes matter.

Exit criteria:

- Bitmap games with normal object rendering pay for object visibility once per row and avoid per-pixel planner searches where possible.
- Desktop presentation pressure cannot become a hardware timing optimization.

## 4. DMA And Memory-Map Service Cost

DMA is secondary and should be worked only from diagnostics or adjacent-code necessity.

Remaining work:

- Use diagnostic runs to determine whether DMA cost is repeated pending probes, short real transfers, long stable bursts, or memory-map setup.
- If repeated pending probes remain material, add a narrower pending-state query.
- If diagnostics show mostly real payload work, do not optimize the probe path further.
- Audit `with_io_register_bank_and_non_io_memory_mut` and mapped-bus detached views for setup repeated inside stable DMA bursts.
- Prototype burst-local memory views only for long same-channel stable-region transfers.
- Preserve exact MMIO ordering, IO side effects, memory aliasing, and audio replay behavior.

Exit criteria:

- The next DMA slice is selected from transfer shape, not profiler names alone.
- DMA-heavy workloads pay detached-device setup once per safe real burst, not once per unit.

## 5. Session Step Windows And Cross-Machine Boundaries

The fixed linked-session step cap should become a deterministic synchronization-window scheduler after machine-local and serial/cross-machine facts are stronger.

Remaining work:

- Define the exact MMIO writes and serial states that can start link or JoyBus work observable by another machine.
- Expose a conservative "guest cannot start cross-machine work before cycle X" query.
- Include pending TAS/device/debug observation events in the same boundary API.
- Test guest-started serial transfers landing on the same cycle across different allowed max windows.
- Let runtime policy widen when all machines report no hardware, cross-machine, TAS, or diagnostic boundary before the proposed window.
- Keep a conservative ceiling for latency, stop responsiveness, and host audio buffering.
- Contract immediately for active serial, JoyBus, topology, TAS, or diagnostic activity.
- Test that independent GBAs can diverge, fault, or stall without being collapsed into shared state.

Exit criteria:

- Four-GBA desktop pays fewer coordinator barriers during quiet periods while link and TAS timing remain exact.

## Suggested Next Order

1. Exact boundary source narrowing for the next proven source combination.
2. Thumb block-transfer decoded walk facts.
3. PPU display-frequency report, then object-row or mode-4 work selected from diagnostics.
4. DMA diagnostics, then pending-query or burst-local view work only if measured.
5. Cross-machine step-window widening after serial and session boundary facts are explicit.
