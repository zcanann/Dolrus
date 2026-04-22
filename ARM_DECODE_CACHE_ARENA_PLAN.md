# ARM Decode Cache Plan

## Goal

Replace repeated ARM7TDMI opcode rediscovery with a flat, cache-friendly decode store that matches this repo's storage style:

- similar things stored together,
- no nested allocations,
- no per-page owned containers,
- no per-block owned containers,
- generation-based invalidation,
- reset-and-reuse scratch for temporary build work.

## Scope

Initial decode lanes per `GbaMachine`:

- `thumb_rom`
- `thumb_iwram`
- `thumb_ewram`
- `arm_rom`
- `arm_iwram`
- `arm_ewram`

These lanes live for the lifetime of the machine.

Slow path remains in place initially for:

- BIOS
- IO-sensitive odd paths
- anything not yet safe for the cached path

## Storage Shape

Do not use nested page-owned entry buffers.

Each decode lane is one flat store with parallel arrays:

```rust
pub struct Arm7tdmiDecodeLane {
    base_address: u32,
    region_byte_len: u32,
    instruction_width_bytes: u8,
    page_size_bytes: u32,
    slots_per_page: u32,

    page_memory_generations: Vec<u32>,
    page_decoded_generations: Vec<u32>,
    page_first_slot_indices: Vec<u32>,

    raw_opcode_bits: Vec<u32>,
    handler_kinds: Vec<DecodedHandlerKind>,
    flags: Vec<DecodedInstructionFlags>,
    valid_tags: Vec<u32>,
}
```

This keeps:

- page metadata together,
- raw opcode bits together,
- handler kinds together,
- flags together.

Lookup is direct index math:

- `page_index = (address - base_address) / page_size_bytes`
- `slot_in_page = ((address - base_address) % page_size_bytes) / instruction_width_bytes`
- `slot_index = page_first_slot_indices[page_index] + slot_in_page`

No hashing.
No page-local allocations.

## Lifetime And Allocation Rules

Decode lane storage is machine-owned, long-lived storage.

That means:

- `Vec` is acceptable for lane backing storage,
- reserve once and reuse,
- do not allocate per frame,
- do not allocate per instruction,
- do not rebuild whole lanes during stepping.

If any temporary builder is needed while decoding a page or building a block, use `ScratchVec`.

## Invalidation

ROM lanes:

- valid until cartridge contents change,
- reset when ROM contents are replaced.

IWRAM and EWRAM lanes:

- page-local invalidation only,
- writes that affect executable bytes bump that page's `page_memory_generations[page_index]`,
- a page is current only when `page_decoded_generations[page_index] == page_memory_generations[page_index]`.

On stale page access:

- rebuild that page in place,
- update its decoded generation,
- keep all other pages untouched.

## Cached Data

Cache only static decode facts first:

- raw opcode bits,
- decoded handler kind,
- writes-PC flag,
- branch/control-transfer flag,
- block-transfer flag,
- slow-path-required flag,
- HLE-SWI candidate flag.

Do not cache final dynamic timing results in the first pass.

## Block Execution Storage

If we add decoded block execution, block storage should also stay flat.

Headers:

```rust
pub struct Arm7tdmiBlockStore {
    headers: Arena<DecodedBlockHeader>,
    ops: Vec<DecodedBlockOp>,
}
```

Headers point into one global op slab:

```rust
pub struct DecodedBlockHeader {
    start_address: u32,
    execution_mode: ArmExecutionMode,
    first_op_index: u32,
    op_count: u16,
    generation_stamp: u32,
    exit_kind: BlockExitKind,
}
```

Rules:

- no per-block `Vec`,
- no owned block body allocations,
- one flat op store for all block bodies,
- use `ScratchVec` only while assembling a block before committing it.

## Execution Plan

### Phase 1. Flat instruction decode lanes.

Add machine-owned decode lanes with:

- parallel arrays,
- direct-index lookup,
- lazy page rebuild,
- generation-based invalidation.

Execution still uses current interpreter semantics.

### Phase 2. THUMB ROM cached decode path.

Use decoded lane data to skip repeated opcode-family rediscovery for THUMB ROM first.

Keep:

- current timing path,
- current retire path,
- current instruction step contract.

### Phase 3. Writable executable RAM invalidation.

Extend the same cached decode path to:

- THUMB IWRAM
- THUMB EWRAM
- ARM ROM
- ARM IWRAM
- ARM EWRAM

using page generation bumps on writes.

### Phase 4. Flat decoded block store.

Add:

- `Arena<DecodedBlockHeader>`
- one flat `ops` slab
- `ScratchVec` block builder

Start with conservative blocks and exit on:

- PC writes,
- mode changes,
- HLE SWI,
- IRQ-sensitive boundaries,
- slow-path-required operations.

## Non-Goals

- no `HashMap` decode cache,
- no nested `Vec<Vec<_>>`,
- no page-owned entry containers,
- no per-block owned buffers,
- no per-frame decode cache churn,
- no broad timing memoization in the first cut.

## Bottom Line

The decode cache should be:

- per-machine,
- split into 6 homogeneous lanes,
- flat,
- SoA/parallel-array based,
- generation-invalidated,
- scratch-assisted only for temporary build work.
