# GBA Performance Remaining Work

This file is only the open checklist. Completed performance slices belong in session logs.

## 1. ARM7TDMI Execution, Timing, And Memory Hot Paths

- Carry authoritative fetch facts beyond active block tails into standard cached execution when the decoded instruction source is known safe, so `begin_instruction_cycle_counting`, execution-mode lookup, instruction-address lookup, and fetch-region classification are not repeated.
- Reduce active-tail scaffolding that is still visible after cursor carry-through: current-PC validation, next-cursor consumption, block-slot lookup, and outer-loop reclassification around runtime-safe tails.
- Slim timing-surface access for common ROM/WRAM instructions by carrying or precomputing access region, access width, access source, and access kind indexes where WAITCNT/prefetch invalidation rules are explicit.
- Keep widening compact decoded timing facts past the current internal-wait family gates only where synthetic BIOS, executable RAM writes, WAITCNT changes, and prefetch-state changes cannot stale the facts.
- Treat Thumb block transfer as a current hotspot even though decoded walk plans already exist: specialize safe WRAM/ROM load/store payload loops, writeback, and timing correction where PC-load, empty-list, base-in-list, MMIO, BIOS, cartridge side-effect, and executable-memory-writing cases stay on generic paths.
- Continue reducing common ARM data load/store dispatch cost in the memory view and memory map: common mapped load/store, address normalization, mapped halfword/word reads, and remaining cartridge checks outside already-classified visible-ROM data loads.
- Add invalidation tests before widening any store-heavy or executable-memory-writing fast path.

## 2. Runtime Boundary And Quiet-Window Cost

- Finish source-specific serial exact-boundary handling for actual serial-transfer boundaries.
- Audit simultaneous exact-boundary cases that still need the broad path, especially serial plus PPU edge and audio sample plus timer overflow.
- Reduce repeated quiet-window and scheduler-boundary recombination in `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `machine_local_runtime_quiet_window`, and `next_non_low_power_scheduler_runtime_boundary`.
- Collapse eventless timer/audio/PPU work where the source is disabled, unarmed, or already known not to produce an event before the current cycle batch.
- Keep `IrqEntryDeadline`, `LowPowerWake`, and `AudioMmioReplayWrite` conservative until they have explicit source-specific handling.

## 3. PPU Scanline And Frame Publication Cost

- Profile and then attack the current object-row path: object attribute header reads, object visibility sorting, mode-0/frontmost-row object-cache reuse, and cached row reuse.
- Extend frontmost object-row staging beyond the no-alpha bitmap path where visibility, alpha, windows, mosaic, and object-window rules allow it; bitmap alpha and mode-1/mode-2 color writers now reuse workspace row/object caches, but more span-level staging remains.
- Reduce bitmap scanline per-pixel planner work in object-enabled rows by turning more spans into run or mask operations.
- Continue direct mode-3/mode-4/mode-5 row paths only where fresh diagnostics show palette, VRAM copy, object overlay, or run-construction cost still dominating.
- Resolve the unsymbolicated `vcruntime140.dll` and `memcpy` profile samples to callers before doing broad copy-elimination work; likely suspects are scanline/frame publication, palette/VRAM copies, and audio/output buffers.
- Keep desktop frame dropping/publication changes host-only: never use presentation pressure to skip hardware-visible PPU timing.

## 4. DMA And Memory-Map Service Cost

- Use diagnostics to decide whether DMA cost is repeated pending probes, short real transfers, long stable bursts, or detached memory-map setup.
- If pending probes dominate, add a narrower pending-state query before servicing.
- If real payload work dominates, prototype burst-local memory views only for long same-channel stable-region transfers.
- Preserve exact MMIO ordering, IO side effects, memory aliasing, interrupt timing, and audio replay behavior.

## 5. Linked-Session Step Windows

- Turn the existing step-window policy into a real quiet-window widening path; `live_desktop` still uses the conservative `4096` cap for both normal and quiet windows.
- Expose a conservative "guest cannot start cross-machine work before cycle X" query covering serial, JoyBus, topology changes, TAS/device events, diagnostics, and deterministic host-publication requirements.
- Contract immediately for active serial/JoyBus, pending TAS/device/debug observations, diagnostics, faults, or any machine that cannot prove a quiet cross-machine window.
- Test guest-started serial transfers landing on the same emulated cycle across different allowed step windows.
- Keep independent GBA machines independent: no mirroring state, outputs, faults, stalls, or repeated ROM execution across devices.

## 6. Profiling Hygiene

- Reprofile after landing several structural slices, not after every helper tweak.
- Record whether the next profile was debug or release, one GBA or four linked GBAs, GUI or headless, and which ROM/input scenario produced it.
- Keep call stacks for external/native samples deep enough to attribute `vcruntime140.dll`, `ntdll`, `memcpy`, audio backend, and windowing samples to Dolrus callers.
