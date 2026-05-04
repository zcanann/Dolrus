# GBA Effect Execution Architecture

This document captures the new performance path: execute proven effects, not individual ARM instructions.

The point is not to build a JIT in disguise. The point is to keep interpreter safety and exact fallback behavior while changing the hot-path primitive from "one fetched opcode" to "a proven range of state effects."

## Core Idea

The classic interpreter loop pays for fetch, decode/cache lookup, handler selection, memory/timing bookkeeping, and runtime-boundary checks every instruction.

Effect execution changes the primitive:

```text
PC -> graph facts/routine summary -> lowered effect tape/span -> apply effects until proof/window breaks -> fallback when uncertain
```

The graph is the reasoning representation. The tape/span/IR block is the executable representation. An effect graph records what code appears to do; routine/loop summaries propagate those effects across control flow; a tape/span is only emitted after the summary can be proven safe enough to try behind cheap runtime gates.

An effect summary may include:

- register reads/writes and simple register transforms.
- memory reads/writes with planned access width and region requirements.
- timing/fetch facts.
- runtime cycle cost.
- stop predicates.

The generic per-instruction interpreter remains the truth path. Effect tapes are cached consequences under proof. If proof is missing, stale, late, poisoned, or not profitable, the machine falls back to exact bus fetch and instruction execution.

The foreground emulator must not perform expensive proof work. Its rule is:

```text
ready summary + valid generation + cheap dynamic guards -> fast path
anything else -> normal interpreter
```

Expensive decode, graph construction, loop recognition, routine summarization, and IR lowering should happen before `T=0` at ROM select time when possible, or on background worker threads while normal interpretation continues.

## Non-Negotiable Correctness

Dolrus must simulate anything a GBA could do, including speedrun glitches, invalid control flow, execution from weird regions, self-modifying code, and wrong-memory execution.

Effect execution is allowed only when all of these are true:

- The PC maps to a region with a valid effect-fact source.
- The tape covers the current PC.
- The summary generation is valid and not poisoned.
- The executable-region epochs used to build the tape still match.
- Any dynamic guard needed by the lowered effect is cheap enough to check now and passes.
- The next runtime window can cover at least the first effect, and preferably enough work to make the guards profitable.
- The tape/IR block has conservative stop predicates for PC loads, branches, IRQ, DMA, low-power, MMIO, open-bus-like fetches, and unsupported side effects.

If a glitch sends PC outside a prepared/provable region, effect lookup must fail cheaply and the interpreter must fetch through the real bus. The effect layer must never answer "this cannot happen."

## Runtime Shapes

### EffectGraph

`EffectGraph` is shared analysis infrastructure.

It should live below console-specific machines, in reusable `emulation-common` style crates. GBA feeds ARM7TDMI facts into it. GameCube/Wii should later feed PowerPC facts into the same model. The graph should not know about GBA MMIO or GC hardware directly; those belong in adapter-provided effect tags and proof requirements.

The graph should use Squalr-style region vocabulary:

- `NormalizedRegion`: address range only.
- `ExecutableRegion`: region plus a byte surface, mutability policy, and epoch policy.
- `ExecutionSnapshot`: sorted executable regions. This is a view/version over canonical memory, not an owned copy of system memory.
- `BlockSummary`: derived facts for a block range.
- `FunctionSummary`: derived facts for an entry point and its reachable block set.

The common graph should store ranges, ids, generations, and arena indexes. It should not own ROM/RAM byte copies during runtime, and summaries should not contain per-node owned vectors. Use compact arena ranges for edges, dependencies, blocks, and emitted IR ops.

The graph exists to be fast before it is smart:

- instruction facts keyed by address and instruction-set id.
- basic blocks split by known targets, fallthroughs, terminals, indirects, and unknowns.
- routine candidates from entries and call-like targets.
- loop candidates from backedges/SCCs.
- conservative effect classes: register-only, memory read/write, block memory, branch/call/return, system, unknown.
- audit counters for "how much of this game could benefit" before we implement another lowering.

The right first graph is a routine-candidate graph, not a perfect decompiler. Unknown exits are allowed. Bad code/data guesses are allowed in static scans as long as they are labeled as upper bounds and can later be filtered by execution-seeded hot PCs.

### SummaryBundle

`SummaryBundle` is the immutable publication unit produced by startup or background analysis.

It should contain:

- block summaries.
- function/routine summaries.
- loop summaries.
- lowered IR blocks or executable spans.
- dependency records over executable regions.
- generation/poison metadata.

Foreground machines should consume bundles through an RCU/Arc-swap style pointer. Readers must not block on analysis. They either see no bundle, an older valid bundle, or a newer valid bundle.

Same-ROM bundles are worth sharing across multiple GBA machines:

```text
RomIdentity -> Arc<SummaryBundle>
```

Machine-local state remains local. Shared ROM summaries may be imported by several machines, but runtime guards, RAM epochs, DMA/IRQ windows, and mutable hardware state stay per machine. Cross-ROM/global sharing should be deferred until measurements prove it is worth the extra global cache machinery.

### EffectTape / IRBlock

`EffectTape` or `IRBlock` is the executable representation.

It should initially be small and boring:

- start address.
- execution mode.
- instruction count.
- compact effect ops or arena-backed IR ops.
- fixed cycle/fetch facts where valid.
- dependency ranges and observed generations/epochs.
- stop/fallback reason metadata.

Do not make v1 a general optimizer. The first useful tape can cover direct-safe memory-plan spans that already have known conservative behavior. Longer term, tapes should be emitted from graph-selected blocks, loops, or routine summaries.

An IR block may mix fat and tiny ops:

```text
BasicInstructionIR
BasicInstructionIR
BulkMemcpyIR
BasicInstructionIR
Exit
```

This is not all-or-nothing. A block may keep boring instruction-equivalent IR around a fat copy/fill/poll effect. Fat ops must carry a prebuilt guard plan and a minimum profitability threshold.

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

The lattice feeds effect graph construction, and the graph feeds effect tape construction. Keep it separate so shared immutable ROM facts do not absorb machine-local mutable state.

## Startup And Background Analysis

Analysis has three lanes:

1. ROM-select / before `T=0`:
   - load ROM.
   - build static upper-bound graph for immutable regions.
   - decode obvious entry points and direct targets.
   - prebuild shared same-ROM summaries where cheap.
2. Foreground runtime:
   - interpret normally.
   - sample hot `{pc, mode}` pairs and fallback reasons.
   - opportunistically consume ready summaries.
   - never block on proof construction.
3. Background runtime:
   - drain hot PC/mode samples.
   - refine code/data guesses.
   - build block/function/loop summaries.
   - lower profitable summaries to executable IR blocks/spans.
   - publish a new immutable `SummaryBundle`.

The default path is always "do the normal thing." Analysis improves future execution; it does not become a prerequisite for correctness or boot.

## Fast Function Graph Strategy

Build the function graph as cheaply as possible, then refine only where runtime tells us it is hot.

1. Console adapters decode just enough to emit generic instruction facts: address, width, instruction-set id, fallthrough, direct targets, terminal/unknown edges, and coarse effect class.
2. A common builder sorts facts by address, splits basic blocks, records edges, and identifies routine candidates from entry points and call-like targets.
3. Indirect branches, returns, dynamic calls, invalid code/data guesses, and unknown opcodes become conservative exits rather than blockers.
4. Loop detection starts with backedges and graduates to SCCs only after the cheap counters prove it is worth it.
5. Storage should use compact indices/arenas/sorted vectors. Avoid per-node heap churn in the hot scanner. The graph can be rebuilt or memoized from immutable ROM facts; it should not pull mutable machine state into common infrastructure.

This is intentionally similar to pointer-graph scanning: gather cheap facts, form a graph, choose a plan/kernel from the graph, then execute the selected plan. Do not expand every possible path or every loop iteration unless the graph proves that expansion is the right lowering.

## Poisoning And Guards

Writes must poison effect assumptions efficiently. Missing invalidation is correctness failure; false invalidation is acceptable.

Separate static poison from dynamic guards.

Static poison answers:

```text
is this summary still derived from current executable bytes and current child summaries?
```

Dynamic guards answer:

```text
do current registers/memory map/runtime window make this particular lowered effect legal and profitable?
```

Foreground query should look like:

```text
lookup summary for pc/mode
  no summary -> interpreter
  poisoned/generation mismatch -> interpreter
  dynamic guards fail -> interpreter
  not enough work to pay for guards -> interpreter or basic IR
  otherwise run lowered effect
```

### Region Epoch Policy

Start with coarse executable-region generations:

```text
ExecutableRegion.generation
```

Writes to executable-capable mutable regions bump the touched region generation:

```text
write(address, byte_count):
  if region can ever be fetched as instructions:
    if value may have changed:
      bump region generation
```

This may poison too much, but it is simple and fast. Add fixed-size shard epochs only if coarse region invalidation is proven too blunt:

```text
shard_index = normalized_offset >> SHARD_SHIFT
ExecutableRegion.shard_epochs[shard_index]
```

Shards are an implementation detail of `ExecutableRegion`, not the conceptual model. Summaries should store arena-backed dependency ranges, not owned small vectors.

Effect tapes/IR blocks store dependency records over executable regions and observed generations. Lookup validates generations before running.

Same-value writes can skip invalidation when the store path can prove the written bytes are unchanged. This is optional intelligence, not a v1 dependency. Start with conservative epoch bumps, then add same-value suppression only where it is cheap and obviously correct.

### Region Policy

- ROM: immutable; no write poison.
- BIOS: immutable if loaded; can participate with strict region/fetch rules.
- IWRAM/EWRAM: may participate through executable-region or shard epochs, but churn often. Expect many fallbacks.
- VRAM/OAM/palette/MMIO/invalid/open-bus-like regions: initially interpreter only unless a focused contract proves a safe effect source.

RAM execution is niche but must not become unbearably slow. The first design should allow RAM summaries, but the cache should degrade gracefully under heavy writes instead of fighting to keep every RAM effect hot.

## Dynamic Guard Economics

Some legality depends on runtime registers and cannot be fully proven ahead of time:

- source/destination addresses for copy/fill effects.
- length/trip count.
- overlap direction.
- whether a computed range crosses MMIO/VRAM/OAM/palette/open-bus-like surfaces.
- whether the runtime window covers enough cycles.

This is acceptable only if guards are cheap and the lowered op is fat enough to pay for them. Each fat IR op should have:

- a prebuilt guard plan.
- a minimum profitable trip count or byte count.
- conservative memory-class checks.
- a fallback route to basic IR or interpreter.

Tiny loops should not become fancy. If guard cost is comparable to saved dispatch, keep interpreting or use basic instruction IR.

## Effect Run Length

Do not define effect length by shard size. Shards are optional lookup and invalidation units inside an executable region. Tapes are semantic/proof units.

Tape construction should stop at:

- dynamic branch or PC load.
- region/fetch-behavior boundary.
- unsupported side effect.
- MMIO/open-bus-like/invalid fetch.
- self-modifying write risk.
- runtime-window limit.
- too many executable-region dependencies.
- max instruction count.

For v1, cap tapes inside one executable region and use a small max instruction count. That keeps lookup and invalidation simple. Later tapes can span multiple regions or shards by storing arena-backed dependency ranges.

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

1. Keep the reusable `emulation-common` effect graph/audit layer small and region-based.
2. Replace owned-byte mental models with executable-region views over canonical ROM/RAM memory.
3. Add startup analysis at ROM select time to produce a same-ROM `SummaryBundle` before `T=0` when cheap.
4. Add execution-seeded graph facts so hot real PCs filter the static upper bound.
5. Add background analysis workers that publish immutable summary bundles without blocking foreground emulation.
6. Lower the first selected graph shape into an `EffectTape`/`IRBlock`/`ExecutableSpan`.
7. Add executable-region generation poisoning first; add shard epochs only if measured necessary.
8. Route active-tail execution through "try published summary, otherwise one instruction fallback."
9. Teach effect execution to consume a `RuntimeWindow`.
10. Add RAM effect summaries only after epoch invalidation is proven cheap and correct.
11. Explore loop effects for hot copy/fill/poll shapes.

## Measurement

Measure only when a complete slice exists.

Track:

- effect tape lookup hit/miss.
- epoch rejection.
- poisoned summary fallback.
- dynamic guard failure.
- summary bundle lookup hit/miss.
- startup analysis wall time.
- background analysis queue lag and publish count.
- shared same-ROM bundle import count.
- fallback reasons.
- average and max tape length.
- runtime-window cycles consumed per tape.
- boundary-service count reduction.
- straight tape vs loop effect counts.
- graph instruction/block/routine/loop counts.
- indirect/unknown/system exits.
- memory-effect and block-memory density.
- static upper-bound counts vs execution-seeded hot graph counts.
- desktop profile movement in cached dispatch and runtime-boundary buckets.

Success means `execute_next_arm7tdmi_instruction_with_*`, cached-dispatch closure, and runtime-boundary service buckets fall in the real desktop profile.
