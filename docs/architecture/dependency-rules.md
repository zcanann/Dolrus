# Dependency Rules

These rules are the minimum guardrails for autonomous work inside Dolrus. If a change does not clearly fit these rules, the agent should stop, document the uncertainty, and put a follow-up item in `docs/active-queue.md` instead of guessing.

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
- GameCube-specific behavior belongs under `emulation/gamecube/*`.
- Wii-specific behavior belongs under `emulation/wii/*`.
- GBA-specific behavior belongs under `emulation/gba/*`.
- Multi-console orchestration belongs under `emulation/emulation-session/*`.

## Placement rules

- If behavior is deterministic core emulation, it should not live in `runtime/*`, `platform/*`, or `app/*`.
- If behavior is host integration, operating system I/O, windowing, audio output, or controller adapters, it belongs in `platform/*`.
- If behavior augments a running emulation session with tooling, TAS, debugging, snapshots, or tracing, it belongs in `runtime/*`.
- If code is experimental or its long-term home is unclear, start in `experiments/*` and promote it later.

## File and module rules

- Do not place implementations in `mod.rs` or `lib.rs`.
- Keep `lib.rs` focused on module declarations and re-exports only.
- Prefer file names that describe the behavior being implemented.
- Split files once they start holding multiple unrelated responsibilities.

## Agent workflow rules

- Start from `docs/active-queue.md`.
- Read the most recent session logs that actually exist, up to two logs.
- Keep work inside the current milestone unless the queue explicitly says otherwise.
- Run `cargo test --workspace` from `dolrus/` when changing Rust code.
- If verification cannot run, record the blocker in the session log and the queue.
