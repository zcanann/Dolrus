# GBA Effect Execution Architecture

This is the current GBA CPU performance bet:

```text
current {pc, mode} -> executable effect block lookup -> run effects -> exit on guard/boundary
```

The emulator should not stay an ARM instruction loop with an effect graph bolted to the side. The graph exists to prove what code does. Runtime exists to execute the proven effect block. If proof is missing, stale, or too expensive to guard, the fallback effect is the original instruction interpreter.

## Hard Rules

- Hotness is cache policy, not semantic eligibility. A cold PC with a valid executable effect block may run it.
- The foreground stepper must do cheap lookup and cheap guards only. Expensive proof work belongs before `T=0` or on background workers.
- The executable unit is an effect block, not a decoded ARM instruction. A block may contain register effects, memory effects, block transfer effects, memcpy/fill kernels, hardware effects, or interpreter-fallback effects.
- The PC increment loop is a fallback and bring-up scaffold. Do not add new primary behavior there when it can be modeled as an effect.
- The graph must propagate facts upward: instruction facts -> block facts -> loop/routine facts -> executable effect blocks.
- Invariants have lifetimes. Register values, memory regions, epochs, runtime windows, and hardware quietness must be guarded or encoded in the effect block.
- Unknown, poisoned, self-modifying, MMIO-heavy, eventful, or unprofitable code exits cheaply to the interpreter.

## Runtime Shape

The lookup target should converge on:

```text
EffectBlockKey { pc, mode, executable_region_generation }
  -> ExecutableEffectBlock
```

An `ExecutableEffectBlock` needs:

- start PC and mode.
- effect op arena/range.
- dependency regions and observed generations.
- guard plan.
- cycle/fetch/runtime-window requirements.
- exit PC or dynamic exit description.
- fallback reason counters.

Allowed v1 effect backends:

- `InterpreterInstruction`: exact existing instruction path.
- `RegisterTape`: register-only instruction/effect run.
- `DirectMemoryPlan`: existing direct-safe load/store/block-transfer plan.
- `BulkCopyOrFill`: memcpy/memset-style loop effect after cheap range guards.
- `HardwareBoundary`: explicit stop/service point for IRQ, DMA, PPU/APU/timer boundaries, low-power, and MMIO.

SIMD/native intrinsics are later backends, not a prerequisite.

## Work List

1. Split oversized ARM7TDMI machine files until each file owns one concern.
2. Introduce the executable-effect-block module and key type in `emulation-gba-machine`.
3. Route the current register-only and direct-safe memory tail executors through effect-block lookup/execution.
4. Turn hot-summary prewarm into background/cache-fill policy only. It must not be the primary way graph facts become executable.
5. Move graph mark side tables toward published executable effect blocks.
6. Add invariant lifetime tracking for the first useful cases: executable-region generations, register-derived address ranges, runtime quiet windows.
7. Lower copy/fill/block-transfer shaped loops to fat effects when guards are cheaper than instruction dispatch.
8. Delete or demote old PC-step scaffolding once an effect block owns the same behavior.

## Delete Targets

- Synchronous foreground proof construction.
- New side tables that only say "graph marked" without producing an executable effect block.
- Repeated micro-optimizations inside cached ARM dispatch that do not move behavior toward effect blocks.
- Monolithic files that mix decode cache storage, graph warmup, block compilation, active-tail execution, and tests.
- Tests that freeze the old instruction-loop shape instead of observable machine behavior or effect-block contracts.

## Success Counters

The desktop profile should move CPU out of:

- `execute_next_arm7tdmi_instruction_with_*`
- cached-dispatch closures.
- per-instruction runtime-boundary service.
- block-store lookup/proof churn.

and into fewer, fatter effect-block executions with clear fallback counters.
