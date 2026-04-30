# GBA Performance Architecture Wins

This is the active short list. The latest profile shows the register-only block runner is working, but it is still too narrow: generic cached instruction execution remains the largest cost, and runtime boundary servicing still behaves too much like per-instruction scaffolding.

## 1. Make Blocks The Normal CPU Path

Goal: cached ROM/WRAM code should run as compact block plans with one setup, direct per-op data, and a single accumulated timing result. The current register-only active-tail runner is the seed, not the destination.

### Phase 1: Split Register-Only Block Runs By Shape

- Build separate ARM and Thumb register-only run paths so the run loop does not branch on execution mode per op.
- Store block-run entries in compact SoA/plan form that can be sliced directly, avoiding per-run `Option` scratch arrays and repeated `DecodedBlockOpSlab::block_op` lookups.
- Carry preclassified handler/timing facts needed by the run loop; keep full decoded instructions only for fallback, diagnostics, and invalidation-sensitive exits.
- Keep exits conservative for PC writes, control transfer, MMIO, BIOS-visible access, WAITCNT/prefetch changes, executable RAM writes, IRQ/DMA deadlines, diagnostics, or faults.

### Phase 2: Widen Beyond Register-Only Ops

- Add block-safe plans for the common Thumb load/store and block-data-transfer paths that still touch only direct ROM/WRAM-safe surfaces.
- Keep MMIO, save memory, GPIO/RTC/EEPROM, BIOS visibility, VRAM/OAM/palette quirks, and executable-memory writes on the generic path until each has a specific contract.
- Stop rebuilding `GbaMachineArm7tdmiInstructionCycleCounter` for safe block-plan ops; use compact timing facts and materialize full timing only on exits.
- Invalidate block plans on WAITCNT, prefetch-sensitive transitions, executable RAM writes, and mapping changes.

### Done When

- `execute_next_*instruction*`, `execute_thumb_opcode_with_optional_cached_decoded_instruction`, active-tail scaffolding, decode-cache lookup, and generic memory-map reads stop dominating safe ROM/WRAM execution.

## 2. Let Runtime Boundaries Consume Block Budgets

Goal: ask once how many CPU cycles are safe before a real hardware boundary, let a block consume that budget, then service the boundary once.

### Phase 1: Make The Budget Query Block-Owned

- Expose one conservative CPU execution deadline covering PPU edges, timers, audio, serial/link, IRQ entry, low-power wake, DMA, audio MMIO replay, frame publication, and host observation.
- Cache that deadline for the block attempt and decrement it as block cycles accumulate.
- Fall back immediately for diagnostics, active serial/JoyBus, pending DMA/service work, low-power state, audio replay, or uncertain invalidation.

### Phase 2: Stop Exactly At Boundaries

- Allow block execution to stop before the next runtime deadline without re-entering `service_runtime_step_cycles` and `service_instruction_runtime_boundaries` around every instruction.
- Service exact boundaries once when the block budget reaches zero.
- Keep simultaneous boundary cases conservative until covered by regression tests.

### Phase 3: Widen Linked-Session Windows

- Let independent GBAs run independently until serial/JoyBus/topology/TAS/debug/publication requirements force synchronization.
- Lift linked-session caps only after every machine proves a cross-machine quiet window.
- Test that guest-started serial transfers land on the same emulated cycle under different allowed step windows.

### Done When

- `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `service_exact_runtime_boundary_cycle`, `machine_local_runtime_quiet_window`, and linked-session stepping no longer dominate while machines are executing quiet ROM/WRAM code.

## Defer Until These Land

- PPU bitmap/object scanline work is now visible in profiles, but it is not the next order-of-magnitude lever until CPU block execution and runtime boundary batching shrink.
- Do not start a JIT plan. The target remains a block-threaded interpreter with direct safe surfaces.
- Do not skip hardware-visible PPU/audio/timer/DMA timing for presentation speed.
- Reprofile after a complete phase, not after each helper-level cleanup.
