# Dependency Rules

Status: durable architecture rule.

These rules are the minimum guardrails for autonomous work inside Dolrus. If a change does not clearly fit these rules, the agent should stop, document the uncertainty in the session log, and add an ADR only if the decision truly needs to be locked in.

## Layer direction

Dependencies flow downward only:

1. `app/*` may depend on `dolrus-api/*`, `platform/*`, `runtime/*`, `emulation/*`, and `common/*`.
2. `dolrus-api/*` may depend on `platform/*`, `runtime/*`, `emulation/*`, and `common/*`.
3. `platform/*` may depend on `runtime/*`, `emulation/*`, and `common/*`.
4. `runtime/*` may depend on `emulation/*` and `common/*`.
5. `emulation/*` may depend on `common/*`.
6. `common/*` may not depend on any higher layer.

No crate may depend on a sibling purely for convenience if the dependency crosses those rules.

## Console boundaries

- Shared CPU, scheduler, bus, serialization, and device contracts belong in `emulation/emulation-common/*`, `emulation/emulation-powerpc/*`, or `emulation/emulation-arm/*`.
- Shared prepared-execution representation data belongs in the target crate `emulation-common-prepared-execution-representations`. The current `emulation-common-effect-graph-representations` crate is the transitional historical home until the rename is worth the churn.
- Shared prepared-execution transforms belong in the target crate `emulation-common-prepared-execution-pipeline`. The current `emulation-common-effect-graph-pipeline` crate is the transitional historical home until the rename is worth the churn. Transforms should only depend on the representation family they consume plus the one they produce.
- When prepared-execution representation families split into separate crates, each stage-specific pipeline crate should depend on at most the previous representation crate, the next representation crate, and shared foundation crates.
- Shared prepared-execution transforms that can run over independent ranges should expose reusable partitioning/stage metadata instead of ad-hoc parallel thresholds.
- GameCube-specific behavior belongs under `emulation/gamecube/*`.
- Wii-specific behavior belongs under `emulation/wii/*`.
- GBA-specific behavior belongs under `emulation/gba/*`.
- Multi-console orchestration belongs under `emulation/emulation-session/*`.

## Placement rules

- If behavior is deterministic core emulation, it should not live in `runtime/*`, `platform/*`, or `app/*`.
- If behavior is common prepared-execution analysis, execution-contract construction, summary construction, or plan publication, it should not live permanently in `runtime/*` or a console machine crate.
- Console machine crates may consume published prepared-execution representations and build console-owned prepared execution images, guards, leases, and backend dispatch.
- If behavior is host integration, operating system I/O, windowing, audio output, or controller adapters, it belongs in `platform/*`.
- If behavior augments a running emulation session with tooling, TAS, debugging, snapshots, or tracing, it belongs in `runtime/*`.
- If code is experimental or its long-term home is unclear, start in `experiments/*` and promote it later.

## Prepared execution hot-path rules

Prepared execution exists to remove foreground work. The steady-state machine step must have the shape "check for prepared execution block, execute it, or fall back." These are architecture rules, not tuning preferences:

- Foreground execution must not import prepared entries, build payloads, analyze code, lower effects, sort/deduplicate imports, or mutate published analysis.
- Foreground execution must not clone prepared execution tables, call clone-on-write APIs such as `Arc::make_mut`, or mutate shared prepared state.
- Machine-owned prepared execution images may be mutable while staging/importing a generation, then execution reads them through handles without COW.
- Shared/off-thread prepared analysis may use immutable sharing, but console execution must not mutate that shared object.
- Arenas used by prepared execution should be coarse, pre-reserved by batch/generation, and packed by access pattern. Arena growth during steady-state execution is a bug unless a session log explains the exceptional hardware reason.
- ZII handles are the default nullable model. A zero/dummy handle returns a default no-op/not-a-hit instance and should not require null-check scaffolding.
- Active-tail, direct-safe, and interpreter execution are fallback lanes. They should not grow new foreground probe systems that duplicate prepared lookup.

## File and module rules

- Do not place implementations in `mod.rs` or `lib.rs`.
- Keep `lib.rs` focused on module declarations and re-exports only.
- Prefer file names that describe the behavior being implemented.
- Split files once they start holding multiple unrelated responsibilities.

## Agent workflow rules

- Read the most recent session logs that actually exist, up to two logs.
- Determine the next concrete task yourself from repo state, the current milestone, and the architecture docs.
- Keep work inside the current milestone unless the README or a recorded architecture decision clearly justifies otherwise.
- If the obvious task is blocked, choose the next smallest enabling task instead of stopping immediately.
- Run `cargo test --workspace` from `dolrus/` when changing Rust code.
- If verification cannot run, record the blocker in the session log.
