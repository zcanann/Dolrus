# ARM7TDMI Execution Model Plan

Status: retired substrate note.

The decode/block-store substrate exists well enough that this document must not drive new work. The current slowdown is not a missing decode model; it is foreground execution paying for active-tail/direct-safe probing plus prepared import/mutation/allocation.

## Keep These Rules

- high-cardinality facts stay in flat/SoA storage.
- common execution should not allocate in steady state.
- fallback interpreter correctness remains mandatory.
- MMIO, BIOS, cartridge oddities, PC writes, IRQ/DMA/timer/audio/serial/PPU boundaries, and self-modifying writes stay explicit exits until proven safe.
- ZII handles return default dummy no-op instances.

## Do Not Revive For

- active-tail cursor metadata.
- more cached decoded side paths.
- foreground "prepare on first use" behavior.
- per-block allocation or micro arenas.

Active direction: `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
