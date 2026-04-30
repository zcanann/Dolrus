# GBA Performance Architecture Wins

This is the short list. Do not spend more sessions shaving helper costs until these tracks are moving.

## 1. Run ARM7TDMI Blocks, Not Instructions

Goal: cached ROM/WRAM code should execute as a compact block/superblock with one setup, one runtime budget, and one timing summary. The generic interpreter remains the exit path for uncommon or hardware-sensitive cases.

### Phase 1: Prove A Minimal Block Runner

- Add a block execution entry that runs the existing decoded block slab directly for a bounded number of safe ops.
- Keep exits conservative: branch/control transfer, PC load, MMIO, BIOS-visible access, WAITCNT/prefetch change, executable RAM write, IRQ deadline, DMA boundary, diagnostics, or fault.
- Accumulate instruction count, cycles, prefetch state, and active PC cursor once for the block.
- Preserve current single-instruction execution as the correctness oracle and fallback.

### Phase 2: Move Timing And Fetch Facts Into The Block

- Store per-op fetch width, fetch region, execution mode, sequential/nonsequential fetch shape, and common timing class in the block entry.
- Stop rebuilding `GbaMachineArm7tdmiInstructionCycleCounter` for every safe cached instruction.
- Compute common ROM/WRAM timing from compact facts and only materialize the full timing surface for exits or mutable timing state.
- Invalidate block timing facts on WAITCNT, prefetch-state-sensitive transitions, executable RAM writes, and ROM/BIOS mapping changes.

### Phase 3: Give Blocks Direct Memory Surfaces

- For safe WRAM/ROM paths, pass direct region surfaces into the block runner: base slice plus mask/local address, not the generic memory map.
- Keep MMIO, save memory, GPIO/RTC/EEPROM, BIOS visibility, VRAM/OAM/palette quirks, and executable-memory writes on the generic path until each has a specific block-safe contract.
- Specialize Thumb load/store and block-transfer loops only after the direct surfaces exist.

### Done When

- The hot profile stops being dominated by `execute_next_*instruction*`, active-tail scaffolding, per-instruction timing setup, decode-cache lookup, and generic memory-map reads for safe ROM/WRAM code.

## 2. Step Runtime Hardware By Block Budget

Goal: runtime scheduling should answer "how many cycles can this machine run before a real hardware boundary?" once, then let the block runner consume that budget. Boundary service should happen at actual deadlines, not around every instruction.

### Phase 1: Make The Runtime Budget Query Block-Owned

- Expose one conservative query that returns the next eventful runtime deadline for CPU execution: PPU edge, timer overflow, audio sample, serial transfer, IRQ entry, low-power wake, audio MMIO replay, and host-required observation.
- Cache the answer for the block attempt and consume it as block cycles advance.
- Contract immediately to the generic path for diagnostics, pending DMA/service work, active serial/JoyBus, low-power state, audio replay, or uncertain invalidation.

### Phase 2: Let Blocks Stop Exactly At Boundaries

- Allow the block runner to stop before the next runtime deadline without re-entering `service_runtime_step_cycles` per instruction.
- Service exact boundaries once when the block budget reaches zero.
- Keep simultaneous boundary cases conservative until each combined case has a regression test.

### Phase 3: Widen Linked-Session Windows

- Lift the desktop linked-session cap only when every machine proves a cross-machine quiet window.
- Independent GBAs should run independently until serial/JoyBus/topology/TAS/debug/publication requirements force synchronization.
- Test that guest-started serial transfers land on the same emulated cycle under different allowed step windows.

### Done When

- The hot profile stops being dominated by `service_runtime_step_cycles`, `service_instruction_runtime_boundaries`, `machine_local_runtime_quiet_window`, exact-boundary service, and linked-session stepping while independent machines are just executing ROM/WRAM code.

## Guardrails

- No JIT plan. The target is a block-threaded interpreter with direct safe surfaces.
- Do not skip hardware-visible PPU/audio/timer/DMA timing for presentation speed.
- Add invalidation tests before widening block-safe execution.
- Reprofile only after a full phase lands.
