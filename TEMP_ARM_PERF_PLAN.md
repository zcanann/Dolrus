# ARM Performance Kill Plan

Purpose: remove expensive ARM-side structural work while preserving hardware-observable behavior.

Rules:
- Keep interpreter semantics intact.
- Do not drop BIOS visibility, open-bus behavior, Game Pak waitstates, or prefetch semantics.
- Kill duplicate structures and duplicate work, not correctness.

## Checklist

- [x] Remove the separate sequential opcode queue as a populated storage system.
  - Today we eagerly populate a 3-entry software queue with future opcodes.
  - Goal: keep only the fetch/timing state that matters, not prefetched opcode storage.
  - Success means the following stop being major work:
    - `load_sequential_fetch_queue_entry`
    - most of `ensure_primed`
    - most of `refill`
    - most of `advance_after_sequential_execution`
  - Current status:
    - first pass complete
    - the old 3-entry `current + next + next` queue is gone
    - replaced with a 2-future-opcode window that preserves stale sequential fetch behavior for self-modifying code and mutable Game Pak visibility
    - still not the final state, because we still explicitly prefetch future opcode bits

- [x] Split instruction fetch from generic data load.
  - Add explicit hot fetch entrypoints for current opcode fetches.
  - Goal: current opcode fetches should not travel through the full generic load path unless a fallback is required.
  - Preserve:
    - BIOS fetch side effects
    - aligned ARM/THUMB fetch semantics
    - ROM/save-window oddities where applicable
  - Current status:
    - current opcode fetches now use explicit `fetch_arm_opcode_bits(...)` / `fetch_thumb_opcode_bits(...)`
    - current fetch no longer routes through generic `load_halfword_value` / `load_word_value`
    - timing semantics are preserved, and compatibility loads that still act as “the instruction fetch” in tests are handled at the memory-view boundary

- [~] Collapse timing bookkeeping layers.
  - Today the hot path layers through:
    - `record_load_timing`
    - `record_load`
    - `record_access`
  - Goal: fold fetch/data/store timing updates into fewer direct entrypoints with one compact runtime state machine.
  - Preserve:
    - sequential vs non-sequential access semantics
    - Game Pak prefetch credit
    - pipeline refill timing
    - data-access fetch penalties
    - block transfer timing corrections
  - Current status:
    - runtime fetch timing no longer routes through generic `record_load`
    - cycle-counter entrypoints are now split into:
      - `record_instruction_fetch`
      - `record_data_load`
      - `record_data_store`
    - the old generic `record_load` / `record_store` compatibility wrappers are test-only
    - current timing state is copied into the runtime cycle counter instead of repeatedly pulled through the memory map on hot fetch/load/store paths
    - post-store prefetch overlap after `WAITCNT` / `EXWAITCNT` writes now refreshes timing state before banking future fetch credit
    - the fetch queue now only materializes future opcode bits for mutable or odd regions; common BIOS / ROM fetch state no longer carries redundant shadow opcode bits
    - instruction fetch pending state now lives in the cycle counter instead of being mirrored in both runtime memory state and timing state
    - data-access timing now caches a classified access region on recorded accesses instead of repeatedly deriving waitstate region identity from raw addresses during penalty and block-transfer corrections
    - current instruction timing now carries the classified instruction region directly, so sequential-conversion checks and fetch waitstate derivation no longer repeatedly reclassify the current PC
    - store timing no longer runs as a split memory-view choreography of `record_data_store_access`, manual timing-surface refresh, and a second overlap call; the cycle counter now owns that post-store timing-surface transition directly
    - generic data-access timing now flows through a cached data-access timing record instead of bouncing raw address/width state between base-access and overlap helpers
    - compatibility fetch-via-load handling now classifies the load once and reuses that classification for BIOS side effects, timing, and diagnostics instead of re-deriving “is this really the instruction fetch?” multiple times per load
    - prefetch credit and overlap derivation now use cached access-region helpers instead of raw-address waitstate queries in the hot path, including the current-instruction prefetch credit path
    - consuming a prefetched current opcode now goes through one shared fetch-consumption path instead of queue lookup followed by a separate prefetched-fetch timing helper path
    - instruction runtime state no longer redundantly stores the current instruction address/execution mode outside the active cycle counter, so begin/finish cycle counting only install/remove the counter instead of mirroring extra per-instruction state
    - aligned halfword mapped reads now dispatch through a flattened top-byte fast switch for the common memory regions instead of re-running the full chain of region predicates on every hot read
    - remaining work is to simplify the still-shared data-access timing logic further if needed, but the major compatibility fetch-via-load and prefetch-overlap cleanup in this bucket is now in place

- [x] Add a common-case ROM fetch fast path.
  - Goal: aligned visible-ROM instruction fetches should avoid the heaviest generic cartridge fallback logic.
  - Preserve fallback behavior for:
    - visibility edge / open-bus composition
    - GPIO windows
    - tilt sensor windows
    - e-Reader windows
  - Current status:
    - common-case aligned visible-ROM halfword/word fetches now use a direct fast path
    - the fast path is intentionally disabled for `ROM2_EX` / EEPROM-sensitive fetch addresses so stale-visibility and EEPROM behavior still fall back to the existing cartridge logic
    - workspace validation passed after fixing that EEPROM-sensitive regression

- [ ] Reprofile after the structural cuts.
  - Confirm that ARM time moved out of:
    - software fetch queue maintenance
    - generic `load_halfword_value`
    - layered timing bookkeeping
  - Then decide whether the next target is still ARM memory timing or if PPU retakes the lead.

## Next ARM Follow-Ups

- [x] Make sequential fetch queue maintenance cheap for common ROM/BIOS streams.
  - Goal: stop routing every queue prime/advance through the generic `load_prefetched_opcode` helper just to rediscover that the stream is address-only.
  - Prefer carrying explicit per-address materialization state so common visible ROM and BIOS streams avoid extra memory-map-style work.
  - Current status:
    - common BIOS and visible loaded ROM stream entries now become explicit address-only queue state
    - queue prime/advance no longer route every common stream through the old generic materialization helper
    - only mutable or odd regions still materialize future opcode bits

- [x] Split prefetched opcode consumption into stream consumption vs rare fallback load.
  - Goal: `consume_prefetched_opcode_bits` should not remain a general fetch pipeline for the common case.
  - Common path should consume already-known stream state and apply the minimum timing update.
  - Rare path can still perform the actual fallback opcode read for mutable or odd regions.
  - Current status:
    - prefetched stream state is now explicit (`AddressOnly` vs `Materialized(bits)`) instead of overloading `Option<u32>`
    - no-queue fetches now use the true fallback fetch path
    - prefetched consumption now handles stream-state consumption only and no longer conflates address-only queue state with a missing queue entry

- [x] Fold instruction fetch timing deeper into the fetch-consume path.
  - Goal: shrink the visibility of `record_load_timing` / `record_instruction_fetch_with_current_timing_surface` as separate hot layers.
  - Current status:
    - prefetched and fallback current-opcode fetches now finish through a dedicated instruction-fetch path instead of bouncing back through the generic `record_load_timing(...)` wrapper
    - current instruction fetch is no longer threaded through a generic `current load` record in the memory view
    - compatibility fetch-via-load now classifies current instruction fetch as a boolean path and finishes through the same dedicated instruction-fetch finisher
    - the cycle counter now has a dedicated `record_current_instruction_fetch_with_current_timing_surface(...)` entrypoint so current fetch timing consumes stored instruction context directly
    - the current-opcode fetch-consume stack is now collapsed into one memory-view entrypoint (`load_current_opcode_bits(...)`) instead of separate arm/thumb consume/fetch wrappers plus a separate fetch finisher
    - the cycle counter's current-instruction fetch entrypoint now owns the hot fetch timing implementation directly instead of delegating through a generic fetch helper
    - current fetch consumption now applies BIOS side effects and current-fetch timing directly inside the fetch-consume path instead of bouncing through separate side-effect and finish-timing helpers
    - remaining fetch work is to keep trimming what still survives inside `load_current_opcode_bits(...)` after this direct current-fetch collapse

- [ ] Simplify the remaining common data-read path after fetch.
  - Goal: reduce the still-visible ARM load/store memory path centered around:
    - `load_halfword_value`
    - `read_mapped_halfword_aligned_fast`
    - `try_execute_arm7tdmi_thumb_load_store_opcode`
  - Prefer common-case data halfword reads and Thumb load/store execution using fewer generic dispatch layers.
  - Current status:
    - real ARM/THUMB data-transfer opcodes now call explicit data-only trait entrypoints instead of the generic load/store path that still carries current-instruction-fetch compatibility logic
    - the GBA machine memory view overrides those data-only entrypoints so common runtime data accesses skip current-fetch classification / pending-fetch side-effect capture and go straight to data timing + diagnostics
    - aligned common-case data halfword reads now bypass the generic `load_halfword_value(...)` save/rotation wrapper and route through a dedicated memory-map fast path, while odd-address and save-window cases still fall back to the full behavior
    - data-only byte / halfword / word loads now classify themselves once as `Bios`, `CommonMapped`, `CommonVisibleRom`, or `Fallback` instead of each open-coding a separate BIOS/common/fallback split
    - common mapped and visible-ROM data loads now share direct value helpers in `GbaMemoryMap`, so the hot data-load path no longer reuses opcode-named helpers or bounces through the generic aligned load wrappers for common regions
    - remaining work in this bucket is whatever still survives after that dedicated aligned halfword path

- [ ] Revisit execution-context setup only if it resurfaces after the fetch/data-path cuts.
  - Goal: reduce per-instruction context setup/borrow choreography if it becomes visible again after the remaining memory-path work.

## Current Architecture Push

- [~] Introduce a real current-instruction fetch stream object.
  - Goal: stop treating a common opcode fetch like a stack of helper choreography.
  - The hot path should carry:
    - current instruction address
    - execution mode / access width
    - whether BIOS-visible fetch side effects matter
    - whether the current stream can consume prefetched bits or must fall back to a real read
  - Current status:
    - explicit current fetch consumption now runs through a dedicated fetch-stream value in the memory view instead of open-coding address/mode/side-effect/timing orchestration at each callsite
    - compatibility fetch-via-load classification now reuses the same fetch-stream value instead of rediscovering current-fetch context as a separate boolean path
    - current fetch streams now classify themselves once as `Bios`, `CommonMapped`, `CommonVisibleRom`, or `Fallback`, so common streams no longer rediscover their region shape while loading opcode bits
    - current fetch streams now cache instruction access width directly instead of re-deriving it from execution mode while matching and handling common fetch work
    - the current instruction fetch stream is now cached in ARM instruction runtime state at `begin_instruction_cycle_counting(...)` and reused by `load_current_opcode_bits(...)` plus compatibility fetch-via-load checks instead of being rebuilt from instruction context on the hot path
    - the cached current fetch stream is now built as a stricter pre-resolved descriptor, including cached access region and pretranslated common visible-ROM local address for the normal ROM path
    - `load_current_opcode_bits(...)` now requires and consumes that active cached fetch stream instead of rebuilding a one-off generic stream on the hot path
    - remaining work is to keep shrinking what the stream has to do internally, especially for the common ROM/BIOS cases

- [~] Move current fetch timing to table-driven timing-surface lookups.
  - Goal: stop recomputing waitstate math in:
    - `access_cycle_count_for_region`
    - `instruction_fetch_access_cycle_count_for_region`
    - `waitstate_cycle_count_for_region`
  - Prefer compact timing-surface caches rebuilt only when timing-relevant MMIO changes.
  - Current status:
    - the ARM timing surface now precomputes compact access-cycle lookup tables when it is rebuilt from MMIO state
    - current fetch/data timing now reads those cached tables instead of re-deriving common region/waitstate math on every hot access
    - current-instruction fetch timing now uses cached current-instruction width and region state directly in the cycle counter instead of routing the hot current-fetch path back through the generic address-based fetch lookup
    - current-instruction fetch timing now also caches the current instruction's sequential and non-sequential fetch cycle counts at instruction begin, so fetch consume no longer recalculates those region lookups per current fetch
    - the machine now caches the built ARM timing surface and reuses it across instructions
    - the IO register bank now exposes a timing-generation counter that only changes when WAITCNT or hidden EXWAIT EWRAM timing state actually changes
    - begin-instruction timing setup now refreshes the cached surface only when that generation changes, instead of rebuilding from the IO register bank every instruction
    - fallback store timing now also reuses that cached post-store timing surface after timing-affecting MMIO writes, instead of rebuilding a fresh surface unconditionally
    - remaining work is to decide whether more region-specific fetch/data stream specialization is still needed after the next profile

- [x] Split common fetch streams from weird-region fallback fetches.
  - Goal: make BIOS / EWRAM / IWRAM / common visible ROM the default fast path.
  - Rare regions such as save-window / EEPROM-sensitive / odd cartridge cases should pay the fallback cost without contaminating the common path.
  - Current status:
    - current fetch streams now classify themselves into `Bios`, `CommonMapped`, `CommonVisibleRom`, or `Fallback`
    - common BIOS fetches now go straight through CPU-visible BIOS reads
    - common mapped fetches now use dedicated mapped fast reads
    - common visible ROM fetches now use direct cartridge-aligned ROM reads
    - weird or correctness-sensitive regions still funnel through `load_sequential_fetch_opcode_bits(...)`

- [x] Push common-region dispatch to stream creation instead of per fetch.
  - Goal: if we already know a stream is running in common ROM or BIOS, stop re-deriving that on every current fetch.
  - Current status:
    - `load_current_opcode_bits(...)` now classifies the stream once when it creates the current fetch stream
    - compatibility fetch-via-load paths reuse the same classified stream when the load matches the current instruction fetch
    - per-fetch stream loading now dispatches by stored stream kind instead of re-running region discovery first

- [~] After fetch, mirror the same approach for hot data access streams.
  - Goal: give common THUMB load/store traffic a similarly compact aligned common-case path after the remaining fetch work lands.
  - Current status:
    - hot data-only loads now use a classified access object that caches access width, address, and common-region kind once per load
    - common BIOS / mapped / visible-ROM loads now dispatch through direct memory-map helpers instead of redoing that common-case policy independently in each byte / halfword / word load entrypoint
    - hot data-only stores now classify common mapped RAM / palette / VRAM / OAM writes once and route them through dedicated direct store helpers instead of always paying the generic non-MMIO write path
    - common mapped byte stores preserve palette / VRAM repeated-byte semantics and OAM ignore semantics inside the direct helper, while IO / save / cartridge / odd cases still stay on the old fallback path
    - common mapped data stores now reuse the current instruction timing surface for store timing instead of rebuilding a fresh post-store timing surface after every RAM / palette / VRAM / OAM store
    - remaining work is whatever still survives after these load/store common-path cuts, especially if cartridge-visible data stores or generic timing bookkeeping remain visible

## Execution Order

1. Kill the separate software opcode queue.
2. Split current opcode fetch from generic data load.
3. Collapse timing bookkeeping layers.
4. Add common-case ROM fetch fast path.
5. Reprofile.

## Current First Pass

First implementation target:
- replace the current queued-opcode structure with a lighter fetch-stream state model
- preserve sequential fetch semantics without eagerly loading and storing three future opcodes

Completed:
- replaced the old 3-entry populated queue with a 2-future-opcode model
- current opcode is no longer redundantly stored in the queue
- non-sequential starts seed the future window once
- sequential execution shifts the future window forward
- added explicit current-opcode fetch entrypoints in the ARM memory view
- removed runtime use of generic `record_load` for instruction fetch timing
- split cycle-counter timing updates into explicit fetch/load/store paths
