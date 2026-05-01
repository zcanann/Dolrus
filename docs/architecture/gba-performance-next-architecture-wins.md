# GBA Performance Architecture Wins

This is the active short list. The latest profile shows the register-only block runner is working, but it is still too narrow: generic cached instruction execution remains the largest cost, and runtime boundary servicing still behaves too much like per-instruction scaffolding.

## 1. Make Blocks The Normal CPU Path

Goal: cached ROM/WRAM code should run as compact block plans with one setup, direct per-op data, and a single accumulated timing result. The current register-only active-tail runner is the seed, not the destination.

### Phase 1: Finish Register-Only Block Runs

- Reprofile handler-family active-tail runs before adding more Phase 1 slices.
- If generic opcode execution still dominates, preclassify the next proven sub-shape inside the hot handler family rather than reopening broad dispatch.
- Keep full decoded instructions only for fallback, diagnostics, and invalidation-sensitive exits.
- Keep exits conservative for PC writes, control transfer, MMIO, BIOS-visible access, WAITCNT/prefetch changes, executable RAM writes, IRQ/DMA deadlines, diagnostics, or faults.

### Phase 2: Widen Beyond Register-Only Ops

- Use the block memory-plan lane to execute common Thumb load/store and block-data-transfer shapes only when the runtime address proves a direct ROM/WRAM-safe surface.
- First proof and execution slice is in place for Thumb literal word loads: live PC plus cached memory-plan metadata can prove direct EWRAM/IWRAM/common ROM surfaces, and the runtime-safe active-tail loop now executes proven loads through a direct word-load surface. IO, save, GPIO/RTC/EEPROM, BIOS, VRAM/OAM/palette, and other special regions remain unproven and hand back to the generic active-tail path.
- Keep MMIO, save memory, GPIO/RTC/EEPROM, BIOS visibility, VRAM/OAM/palette quirks, and executable-memory writes on the generic path until each has a specific contract.
- The direct-safe Thumb literal load path now uses compact fetch/data/fetch-penalty timing facts instead of rebuilding `GbaMachineArm7tdmiInstructionCycleCounter`; the generic counter remains for fallback and special exits.
- Direct-safe Thumb immediate-offset word loads now share the same proof and execution lane when the live base register plus immediate offset resolves to an aligned EWRAM/IWRAM/common ROM word surface. Unaligned addresses and non-word load variants remain on the generic path.
- Direct-safe Thumb register-offset word loads now share the same proof and execution lane when the live base register plus live offset register resolve to an aligned EWRAM/IWRAM/common ROM word surface. Unaligned addresses and non-word load variants remain on the generic path.
- Direct-safe ARM single-data-transfer immediate word loads now share the same proof and execution lane when the condition passes and the pre-indexed no-writeback runtime address resolves to an aligned EWRAM/IWRAM/common ROM word surface. Condition-failed, writeback, PC-destination, unaligned, byte, register-offset, and special-region cases remain on the generic path.
- Direct-safe ARM single-data-transfer register-offset word loads now share the same proof and execution lane when the condition passes and the pre-indexed no-writeback shifted-register runtime address resolves to an aligned EWRAM/IWRAM/common ROM word surface. Condition-failed, writeback, PC-destination, unaligned, byte, immediate-halfword/signed, block-transfer, and special-region cases remain on the generic path.
- Runtime-safe active-tail runtime flushes now carry the block-owned quiet-window proof into runtime servicing and skip the second runtime-boundary query when the flushed cycle span is strictly inside that proven window. Exact-boundary and uncertain spans remain on the generic runtime service path.
- Runtime-safe active-tail runtime flushes can now consume the eventless prefix and service a proven eventful exact boundary directly from the carried quiet-window proof when the block budget lands exactly on a PPU/audio/timer/serial edge. Scheduler-only deadlines still use the generic runtime service path.
- Next: carry scheduler-only deadline proofs through the block budget so IRQ-entry and audio-MMIO replay deadlines can end active-tail bursts without a fresh runtime-boundary query, while still handing their follow-up service to the existing conservative paths.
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
