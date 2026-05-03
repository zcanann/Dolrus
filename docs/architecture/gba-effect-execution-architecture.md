# GBA Effect Execution Architecture

This document captures the new performance path: execute proven effects, not individual ARM instructions.

The point is not to build a JIT in disguise. The point is to keep interpreter safety and exact fallback behavior while changing the hot-path primitive from "one fetched opcode" to "a proven range of state effects."

## Core Idea

The classic interpreter loop pays for fetch, decode/cache lookup, handler selection, memory/timing bookkeeping, and runtime-boundary checks every instruction.

Effect execution changes the primitive:

```text
PC -> proven effect tape -> apply effects until proof/window breaks -> fallback when uncertain
```

An effect tape is a compact executable representation of what a short instruction range does under specific proofs:

- register reads/writes and simple register transforms.
- memory reads/writes with planned access width and region requirements.
- timing/fetch facts.
- runtime cycle cost.
- stop predicates.

The generic per-instruction interpreter remains the truth path. Effect tapes are cached consequences under proof. If proof is missing, stale, or uncertain, the machine falls back to exact bus fetch and instruction execution.

## Non-Negotiable Correctness

Dolrus must simulate anything a GBA could do, including speedrun glitches, invalid control flow, execution from weird regions, self-modifying code, and wrong-memory execution.

Effect execution is allowed only when all of these are true:

- The PC maps to a region with a valid effect-fact source.
- The tape covers the current PC.
- The bytes/fetch facts used to build the tape are still current.
- The tape's dependency epochs match current memory-region epochs.
- The next runtime window can cover at least the first effect.
- The tape has conservative stop predicates for PC loads, branches, IRQ, DMA, low-power, MMIO, open-bus-like fetches, and unsupported side effects.

If a glitch sends PC outside a prepared/provable region, effect lookup must fail cheaply and the interpreter must fetch through the real bus. The effect layer must never answer "this cannot happen."

## The Three Runtime Shapes

### EffectTape

`EffectTape` is the executable representation.

It should initially be small and boring:

- start address.
- execution mode.
- instruction count.
- compact effect ops.
- fixed cycle/fetch facts where valid.
- dependency chunks and observed epochs.
- stop/fallback reason metadata.

Do not make v1 a general optimizer. The first useful tape can cover direct-safe memory-plan spans that already have known conservative behavior.

### RuntimeWindow

`RuntimeWindow` is the proven range of safe runtime cycles.

It exists so effect execution does not call runtime-boundary service after every instruction. It should answer:

- how many cycles can be consumed before the next exact boundary.
- which subsystems are quiet.
- whether an eventful boundary must be serviced before more effects.
- how to re-enter after DMA/event service.

Runtime frontier/window work is only a win when consumed by effect tapes. Alone, it risks renaming existing boundary polling.

### RomFactLattice

`RomFactLattice` is immutable classification, not execution.

It answers questions like:

- pure register op.
- direct-safe load/store.
- possible PC load.
- dynamic branch.
- MMIO-touching.
- timing-simple.
- span-terminal.
- unsupported/unknown.

The lattice feeds effect tape construction. Keep it separate so shared immutable ROM facts do not absorb machine-local mutable state.

## Invalidation

Writes must poison effect assumptions efficiently. Missing invalidation is correctness failure; false invalidation is acceptable.

Use fixed executable-memory chunks with epochs:

```text
region_id + normalized_offset >> CHUNK_SHIFT -> chunk_epoch
```

Writes to executable-capable mutable regions bump epochs for overlapped chunks:

```text
write(address, byte_count):
  if region can ever be fetched as instructions:
    for each overlapped chunk:
      if value may have changed:
        bump chunk epoch
```

Effect tapes store the small list of dependency chunks and observed epochs. Lookup validates epochs before running.

Same-value writes can skip invalidation when the store path can prove the written bytes are unchanged. This is optional intelligence, not a v1 dependency. Start with conservative epoch bumps, then add same-value suppression only where it is cheap and obviously correct.

### Region Policy

- ROM: immutable; no write poison.
- BIOS: immutable if loaded; can participate with strict region/fetch rules.
- IWRAM/EWRAM: may participate through chunk epochs, but churn often. Expect many fallbacks.
- VRAM/OAM/palette/MMIO/invalid/open-bus-like regions: initially interpreter only unless a focused contract proves a safe effect source.

RAM execution is niche but must not become unbearably slow. The first design should allow RAM tapes, but the cache should degrade gracefully under heavy writes instead of fighting to keep every RAM effect hot.

## Effect Run Length

Do not define effect length by chunk size. Chunks are lookup and invalidation units. Tapes are semantic/proof units.

Tape construction should stop at:

- dynamic branch or PC load.
- region/fetch-behavior boundary.
- unsupported side effect.
- MMIO/open-bus-like/invalid fetch.
- self-modifying write risk.
- runtime-window limit.
- too many dependency chunks.
- max instruction count.

For v1, cap tapes inside one chunk and use a small max instruction count. That keeps lookup and invalidation simple. Later tapes can span multiple chunks by storing a short dependency list.

## Loop Effects

Straight spans are the first step. The larger insight may be loop effects.

Many GBA hot paths are copy/fill/poll/block-transfer shaped. If a loop can be proven as:

```text
repeat N times:
  read/write/transform memory
  update registers
  consume cycles
  stop at runtime frontier or proof break
```

then the emulator can execute the loop's state effect rather than materializing every loop iteration as instruction dispatch.

This is the closest analogue to the pointer-scanner insight: stop making the expensive expanded thing the primitive. For pointer scanning, explicit paths were the wrong primitive. For GBA CPU execution, individual loop iterations may be the wrong primitive.

Loop effects must be conservative and optional. Any uncertainty falls back to straight effect tapes or the per-instruction interpreter.

## Relationship To Dynarec

Effect execution is dynarec-like in goal, but not in implementation:

- no native code generation.
- no host CPU register allocation.
- no unsafe executable memory.
- no dependence on JIT platform support.
- easier debugging and deterministic fallback.

It can still deliver part of the dynarec win by reducing interpreter dispatch and repeated runtime service. If effect tapes and loop effects cannot move the profile enough, revisit dynarec/JIT explicitly instead of continuing interpreter micro-optimizations.

## PPU Note

The PPU path already has meaningful run-based modeling:

- bitmap scanline color runs.
- known solid scanlines.
- scanline/window/layer segments.
- native compositor packed row runs.

PPU can still improve, but it is not the missing representation insight right now. CPU effect execution has the larger profile upside.

## Implementation Path

1. Keep refactoring `gba_machine/step.rs` until runtime windows and span/effect entry points are visibly separate.
2. Add a tiny `EffectTape` type for direct-safe memory-plan spans.
3. Add executable chunk epochs for mutable executable regions.
4. Route active-tail execution through "try effect tape, otherwise one instruction fallback."
5. Teach effect execution to consume a `RuntimeWindow`.
6. Add ROM fact lattice construction for immutable ROM spans.
7. Add RAM effect tapes only after epoch invalidation is proven cheap and correct.
8. Explore loop effects for hot copy/fill/poll shapes.

## Measurement

Measure only when a complete slice exists.

Track:

- effect tape lookup hit/miss.
- epoch rejection.
- fallback reasons.
- average and max tape length.
- runtime-window cycles consumed per tape.
- boundary-service count reduction.
- straight tape vs loop effect counts.
- desktop profile movement in cached dispatch and runtime-boundary buckets.

Success means `execute_next_arm7tdmi_instruction_with_*`, cached-dispatch closure, and runtime-boundary service buckets fall in the real desktop profile.
