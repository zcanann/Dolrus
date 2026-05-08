# GBA Effect Execution Architecture

Status: durable target architecture.

This is the GBA CPU performance architecture. Anything that does not move execution toward this shape is cleanup, fallback, or dead weight:

```text
real guest {pc, mode}
  -> prepared effect entry lookup
  -> cheap guard check
  -> execute the effect block
  -> commit cycles, registers, memory effects, and real guest PC
```

The guest PC stays architecturally real. The "fake PC" is an internal execution entry token or handle. The foreground stepper may use that token to mean "run prepared effect block N," but it must not corrupt the guest-visible PC value.

## Non-Negotiable Shape

The foreground path for ROM code should converge on:

```text
EffectEntryKey { entry_pc, mode, executable_region_generation }
  -> EffectEntryHandle
  -> PreparedEffectBlock
```

For a straight-line block that does not read PC as data, does not write PC, does not branch, and does not touch event-sensitive hardware, execution should be:

```text
apply summarized register effects
apply summarized memory effects
advance cycles for the block
set guest PC to the block exit PC
```

That is the win. No instruction-by-instruction loop. No per-op "maybe there is a plan here" query. No active-tail cursor as the primary architecture.

The fallback path is the existing exact interpreter. The fallback may still use decoded blocks, active-tail cursors, or direct-safe single-instruction helpers internally, but those are not the target architecture.

## What Is Forbidden

Do not build more of this as the primary path:

```text
current PC
  -> decoded block cursor
  -> active-tail loop
  -> ask optional metadata whether a bulk/direct plan exists
  -> usually get dummy/noop
  -> continue old instruction-shaped execution
```

That shape already failed the architecture test. The counter `bulk_plan_probes=256248/0` means the runner asked for an optional bulk plan 256,248 times and found zero usable plans. That is not an effect-block architecture. It is the old architecture with metadata side doors.

Side metadata is allowed only if it feeds a prepared effect entry. A side table that cannot be entered directly from `{pc, mode}` is a temporary migration crutch and should be deleted once the effect entry exists.

## First Valid Effect Block

The first useful effect block should be intentionally boring:

- immutable ROM entry only.
- ARM or Thumb mode encoded in the key.
- straight-line block only.
- no branch, return, exception, or PC write.
- no PC read as an operand unless the effect explicitly models the architectural PC value.
- no DMA, IRQ, low-power, serial, timer, PPU/APU boundary, or MMIO side effect.
- only register effects and direct-safe memory effects.
- block-sized PC advance at commit.

This block can be small. It only needs to prove the foreground can enter prepared effects first and fallback second.

## PC Rules

Every prepared effect block must state its PC contract:

- `StaticExitPc`: block has one known exit PC. Commit that PC after effects.
- `DynamicExitPc`: block computes a control-flow target. Commit that target and stop.
- `InterpreterExit`: unsupported or eventful block. Run interpreter fallback.

For ARM7TDMI, remember that the register-file PC may carry pipeline bias while the instruction address is the real block entry. The effect block must be explicit about which value it reads or writes. If a block reads `r15`, either model the biased value correctly or reject the block.

## Runtime Rules

Foreground execution may do only:

- PC/mode/generation lookup.
- cheap guard checks.
- effect execution.
- fallback dispatch.

Foreground execution may not do:

- graph construction.
- expensive proof discovery.
- scanning for profitable spans.
- repeated per-instruction plan probing.
- background worker waits.

Startup and background workers may build or refine immutable facts. They publish entries. Foreground machines consume whatever entry is already available.

## Prepared Effect Block Contents

A prepared effect block needs:

- entry PC and mode.
- executable-region id and generation.
- effect op arena/range.
- static exit PC or dynamic exit descriptor.
- register read/write masks.
- PC read/write contract.
- memory read/write surfaces and generation/poison requirements.
- runtime-window requirement.
- fetch/timing/cycle summary.
- fallback reason for unsupported exits.

ZII applies: a zero handle returns a dummy no-op block. That is useful for storage and default behavior, but a dummy handle is not a successful probe and must not be counted as an architecture win.

## Effect Backends

Allowed backends, in priority order:

1. `RegisterBlock`: apply straight-line register effects and commit static exit PC.
2. `DirectMemoryBlock`: register effects plus direct-safe loads/stores with cheap region guards.
3. `BulkMemoryBlock`: memcpy/fill/table-init/block-transfer effects when one fat op is cheaper than dispatching the original instructions.
4. `HardwareBoundary`: an explicit stop/service point for DMA, IRQ, PPU/APU/timer/serial/low-power boundaries.
5. `InterpreterFallback`: exact original instruction behavior.

The interpreter fallback is a backend for unsupported effects. It is not the front door.

## Migration Plan

1. Add the effect entry key and prepared effect block storage in `emulation-gba-machine`.
2. Build one startup ROM block entry for a straight-line no-PC block.
3. Make foreground CPU stepping try `PreparedEffectBlock` before active-tail/interpreter execution.
4. Add counters that distinguish:
   - entry lookup attempts.
   - non-dummy prepared entries.
   - guard passes.
   - effect executions.
   - guard fallbacks.
   - interpreter fallbacks.
5. Move existing register-only/direct-safe/bulk helpers behind prepared effect blocks instead of probing them from active-tail.
6. Delete or demote active-tail metadata paths once an effect block owns the same behavior.

## Success Criteria

Do not claim the architecture is working until production-shaped counters show nonzero foreground effect execution:

```text
effect_entry_lookups > 0
prepared_effect_entries > 0
prepared_effect_guard_passes > 0
prepared_effect_executions > 0
```

Then validate against wall-clock and profile movement:

- fewer calls into `execute_next_arm7tdmi_instruction_with_*`.
- smaller cached-dispatch closure buckets.
- less per-instruction runtime-boundary service.
- lower active-tail loop share.
- better four-GBA live wall-clock behavior.

Counters that only prove metadata was built, warmed, imported, or queried are not success counters.
