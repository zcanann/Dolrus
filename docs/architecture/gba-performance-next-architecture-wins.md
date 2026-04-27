# GBA Performance Next Architecture Wins

Purpose: capture the current four-GBA desktop profile read and turn it into architecture work that preserves independent machine semantics.

This note is intentionally small. The detailed working checklists stay in:

- `gba-runtime-chunk-scheduler-plan.md`
- `gba-ppu-renderer-plan.md`
- `gba-ppu-scaleout-plan.md`
- `arm7tdmi-execution-model-plan.md`
- `arm7tdmi-block-prefix-metadata-plan.md`

## Current Profile Read

After re-enabling four linked GBAs and wiring desktop audio output, the profile is still dominated by real emulation work:

- ARM7TDMI execution and instruction-budget stepping are the largest bucket.
- Runtime chunk recording and timer/audio/PPU boundary servicing are still large enough to deserve scheduler architecture work.
- PPU visible-frame capture is again a major bucket, currently with bitmap scanline paths showing prominently.
- The linked-session worker/coordinator cost is high enough that the session step quantum deserves a real model instead of a magic constant.

## Rejected: Shared Execution For Identical Machines

Do not optimize four repeated ROM launches by running one GBA and mirroring its state or outputs into the other GBAs.

That conflicts with the product model:

- the four GBAs represent four independent physical devices;
- they must be able to diverge through input, serial, save state, cartridge behavior, or faults;
- one console crashing, stalling, or running corrupted code must not imply the others did the same thing;
- eventual four-player co-op style sessions need machine-accurate independence, not a presentation shortcut.

Acceptable sharing is limited to immutable or host-owned facts that do not collapse machine identity, such as shared ROM bytes, ROM metadata, or read-only decoded facts that are invalidated and consumed under each machine's own execution contract.

## Deterministic Event Boundary Model

Adaptive stepping is allowed only between deterministic emulated boundaries. It must never depend on wall-clock jitter, OS scheduling, paint timing, audio queue fullness, worker runtime duration, or any other host artifact.

The session scheduler may choose a larger step window when no deterministic boundary is pending. It must stop exactly at the earliest pending boundary from this set:

- hardware boundaries from each machine, such as PPU phase edges, timer overflow edges, audio sample edges, DMA-visible follow-up timing, IRQ entry deadlines, low-power wake edges, and serial transfer edges;
- cross-machine boundaries, such as link cable transfer rendezvous, JoyBus host work, topology changes, and cable attach or detach events;
- TAS/device-event boundaries, such as key state changes, cartridge or save-media changes, power/reset events, controller swaps, and other physical session events;
- observation boundaries requested by deterministic tooling, such as TAS rule checks, breakpoints, trace sampling, or reference-diff snapshots;
- host publication boundaries only when the publication contract is part of the deterministic run mode.

Frame-oriented TAS should compile into this lower-level event model. A normal per-frame input file can still mean "set these keys at visual frame N" or "set these keys at VBlank N," but the stored event becomes an exact emulated timestamp. Sub-frame TAS inputs are therefore available when real hardware behavior needs them.

Playback should not need to record incidental chunk sizes. A replay is correct if it replays the same deterministic event timeline and reaches the same hardware-visible states at the same required observation points. A debug or repro mode may record scheduler decisions, but those decisions are diagnostic evidence, not the source of truth.

## Track 1. Runtime Session Step Windows

The current desktop runtime slices elapsed cycles with a fixed `4096` cycle step cap. Treat that as a smell, not as a performance knob to blindly raise.

The proper model is a synchronization-window scheduler:

- each machine still owns its CPU, PPU, timer, audio, DMA, IRQ, serial, and memory state;
- the session asks, "what deterministic boundary is next?" before choosing the next batch window;
- when link, TAS, debug, and host-sensitive boundaries are idle, the session can step a larger window without changing hardware behavior inside each machine;
- when link or exact event activity appears, the window contracts back to the exact synchronization cadence required by the model.

### Phase 1. Define the session boundary vocabulary

- [x] Add a small session-step-window design note or module comment near the runtime linked-session scheduler.
- [x] Enumerate deterministic boundary sources for live desktop, headless, TAS playback, and diagnostic modes.
- [x] Distinguish deterministic host-publication boundaries from non-deterministic desktop repaint/audio buffering.
- [x] Decide which existing outcomes already expose enough information and which need explicit "next session boundary" queries.

Phase 1 done means:

- [ ] nobody has to infer why `4096` exists or which events force small steps.

### Phase 2. Introduce a session step-window policy

- [x] Replace the fixed desktop cap with a policy object or helper that returns the next allowed step window.
- [x] Keep a conservative max-window ceiling for latency and stop-request responsiveness.
- [ ] Derive the window from topology, active link state, pending TAS/device events, diagnostics, and each machine's runtime boundary model. Current code derives the conservative cross-machine flag from the linked-session boundary query, but multi-machine idle sessions still stay conservative until serial-start deadlines exist.
- [x] Keep the default path behavior-equivalent before widening any quiet windows.

Phase 2 done means:

- [ ] the scheduler has a real place to widen quiet windows without hiding correctness assumptions in a constant.

### Phase 3. Widen quiet windows and contract on activity

- [ ] Widen windows only when there is no pending cross-machine, TAS, diagnostic, or exact host-publication boundary.
- [ ] Contract immediately for active serial/link transfers and JoyBus host work.
- [ ] Add tests that replay the same deterministic input/event timeline through different allowed max-window sizes.
- [ ] Confirm each independent GBA can still fault, stall, or diverge without being collapsed into another machine's state.

Phase 3 done means:

- [ ] four-GBA desktop can pay fewer coordinator barriers during quiet periods while TAS and link timing remain exact.

## Track 2. PPU Render And Publication Scale-Out

The PPU target is not just "make the current pixel resolver faster." The target is to make visible-frame capture cheap enough that several GBAs can run next to GC/Wii work.

Frame dropping is acceptable only at the host publication layer. It must never mean skipping PPU state evolution, scanline timing, HBlank/VBlank edges, DMA trigger timing, IRQ timing, or memory-visible effects.

### Phase 1. Identify the dominant display modes in the profile

- [ ] Add or expose lightweight counters for display mode usage during live four-GBA profiling.
- [ ] Record whether the current profile is dominated by Mode 3, Mode 4, Mode 5, affine, text, object-heavy, or mixed scanlines.
- [ ] Tie each profile read to a concrete mode-specific renderer target instead of optimizing the generic path blindly.

Phase 1 done means:

- [ ] the next PPU implementation slice is chosen from actual mode frequency, not guesswork.

### Phase 2. Add mode-specific color-write paths

- [x] Keep PPU timing and register evolution unchanged for the first bitmap direct-write slice.
- [x] Write direct scanline colors into reusable frame storage for simple Mode 4 and Mode 5 bitmap scanlines, preserving backdrop/out-of-bounds behavior and Mode 4 palette-zero transparency.
- [x] Keep richer query surfaces for tests and debugging, but route simple live bitmap capture around planner-heavy objects when possible.
- [x] Fast-fill Mode 4 bitmap background caches for richer object/blend paths with one VRAM byte copy and one palette snapshot instead of per-pixel palette reads.
- [ ] Prioritize the next bitmap/text/affine slice from the next profile instead of extending direct writers blindly.

Phase 2 done means:

- [ ] common live capture no longer pays rich query construction for the profiled modes that can stream colors directly.

### Phase 3. Separate publication loss from emulation work

- [ ] Make host frame publication allowed to drop stale frames without blocking machine stepping.
- [ ] Keep every hardware-visible PPU edge serviced even when the host does not consume a frame.
- [ ] Add tests or diagnostics that distinguish "frame not published to host" from "frame not emulated."

Phase 3 done means:

- [ ] desktop presentation pressure cannot accidentally become a hardware timing optimization.

## Track 3. ARM7TDMI Execution Architecture

The CPU work needs a writeup-driven implementation path because the tempting shortcuts are exactly where emulator correctness goes to die.

The next CPU win remains interpreter-first:

- no JIT yet;
- no speculative runahead through unknown hardware fences;
- no fused semantics that skip instruction retirement visibility;
- no stale decoded facts after writable executable memory changes.

### Phase 1. Add execution-boundary facts to block metadata

- [ ] Precompute the next PC write, mode change, slow-path op, memory-touching op, and runtime fence inside each decoded block where facts are conservative.
- [ ] Keep the metadata tied to existing decode and executable-memory invalidation generations.
- [ ] Keep metadata as facts about code shape, not cached execution outcomes.

Phase 1 done means:

- [ ] the hot loop can ask a decoded block where the next known fence is.

### Phase 2. Use metadata to reduce control bookkeeping

- [ ] Teach active block-tail execution to run until the next known fence without re-peeking and re-classifying the same questions every instruction.
- [ ] Still retire instructions in order through the interpreter contract.
- [ ] Reconcile runtime timing and device boundaries at the fence, not after speculative batches.
- [ ] Keep an audit/debug mode that compares metadata-guided stopping against the old per-instruction questioning.

Phase 2 done means:

- [ ] profiles move time out of repeated peek/classify/deadline helpers without changing instruction semantics.

### Phase 3. Widen block coverage only after the fence model is proven

- [ ] Expand coverage toward common timing-safe families.
- [ ] Defer store-heavy widening until executable-memory invalidation and active cursor teardown are deliberately re-audited.
- [ ] Keep BIOS, odd Game Pak, and MMIO-sensitive behavior on explicit slow paths until validated.

Phase 3 done means:

- [ ] CPU speedup comes from less repeated structure work, not from hoping rare hardware cases do not happen.

## Execution Order

1. Implement Track 1 Phase 1 and Phase 2 so the session scheduler has a deterministic step-window model.
2. Reprofile four-GBA desktop with the session policy in place.
3. Execute the most profile-backed PPU Phase 1 and Phase 2 slice.
4. Use the ARM7TDMI block metadata plan after session coordination and PPU capture stop being louder architecture buckets.

Reprofile after one structural pass lands. Do not iterate on tiny isolated helper tweaks while these architecture buckets remain this loud.
