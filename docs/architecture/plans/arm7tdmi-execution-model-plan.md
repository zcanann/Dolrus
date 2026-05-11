# ARM7TDMI Execution Model Plan

Status: retired substrate note.

The original goal was to make ARM7TDMI execution decode-first, allocation-stable, and block-aware. Enough of that substrate now exists that this document should not drive new work by itself.

## What Already Exists

- Flat decode lanes for common ARM/Thumb ROM, IWRAM, and EWRAM execution.
- Rich decode metadata in parallel arrays.
- Page-local invalidation for writable executable RAM.
- A conservative block store with flat op slabs.
- Active block cursor reuse.
- Prepared register, direct-memory, block-memory, dense/bulk-memory, and copy/fill payloads.
- Gated diagnostics instead of always-on hot-path formatting.

## Why This Is Retired

The latest profile is no longer dominated by raw decode misses. It is dominated by active-tail/direct-safe span execution, proof/preprove, cursor consume/reconstruction, and runtime-window service.

That means the next win is not "more decoded metadata." The next win is executable prepared blocks that retire a larger guest range per foreground decision.

## Remaining Useful Rules

Keep these rules when building the prepared block executor:

- High-cardinality facts stay in struct-of-arrays storage.
- Common ROM/IWRAM/EWRAM execution should not allocate in steady state.
- Fallback interpreter correctness remains mandatory.
- MMIO, BIOS, odd cartridge behavior, PC writes, IRQ/DMA/timer/audio/serial/PPU boundaries, and self-modifying writes stay explicit exits until proven safe.
- ZII handles should return dummy no-op instances instead of requiring null checks.

## Active Direction

Continue in `docs/architecture/plans/gba-performance-next-architecture-wins.md`.

Do not revive this checklist unless a concrete prepared-block task needs a missing decode/block-store fact.
