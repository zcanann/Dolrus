# 0001 Workspace Boundaries

## Context

Phase 1 work needs a stable workspace split before deeper Dolphin or mGBA porting starts. The repository already has an initial Rust scaffold under `dolrus/source`, and `docs/architecture/dependency-rules.md` defines the required dependency direction and placement rules. The active queue calls for locking this down so future agents stop inventing crate locations or crossing layers for convenience.

The current high-level objectives from `README.md` matter here:

- Dolrus is intended to be an embeddable library, not just a desktop app.
- Deterministic emulation, save states, TAS tooling, and multi-device orchestration are first-class concerns.
- GBA support must fit into the same process and architecture as GameCube and Wii work instead of being bolted on later.

Those goals require a workspace split that keeps deterministic emulation isolated from host integration and user-facing tooling.

## Decision

We will keep the Rust workspace organized by architectural layer under `dolrus/source`, with dependencies flowing only downward:

1. `common/*` for universal cross-layer foundations.
2. `emulation/*` for deterministic console emulation and shared emulation primitives.
3. `runtime/*` for tooling that augments a running emulation session without becoming part of deterministic hardware behavior.
4. `platform/*` for host and operating-system integration.
5. `dolrus-api/*` for stable embedding-facing facades.
6. `app/*` for end-user frontends and configuration surfaces.
7. `tools/*`, `testing/*`, and `experiments/*` for supporting workflows outside the main runtime path.

Within this structure:

- Shared CPU, scheduler, bus, serialization, and device contracts live in `emulation/emulation-common/*`, `emulation/emulation-powerpc/*`, or `emulation/emulation-arm/*`.
- Console-specific behavior stays inside its console subtree such as `emulation/gamecube/*`, `emulation/wii/*`, or `emulation/gba/*`.
- Multi-console session identity and topology live under `emulation/emulation-session/*`.
- Experimental code with an unclear long-term home starts in `experiments/*` rather than polluting stable layers.

For the current Phase 1 scaffold, the initial workspace members in `dolrus/Cargo.toml` are accepted as the boundary baseline:

- `common/*` crates for errors, crypto, determinism, filesystem, logging, and shared types.
- `emulation-session-types`.
- `emulation-common-*` crates for bus, determinism, device, disc, loader, scheduler, and serialization.
- `emulation-powerpc-*` crates for the shared PowerPC core and console-specific variants.
- `app-headless` as the minimal application entry point.

We will prefer adding crates only when they correspond to a real architectural seam already described by the architecture docs or active queue. We will not add placeholder crates solely to mirror the aspirational tree in `README.md`.

## Consequences

- Agents now have a concrete ADR to cite when deciding where new Phase 1 work belongs.
- Deterministic emulation code remains insulated from runtime, platform, and app concerns, which supports the project goals around embeddability, determinism, and robust save states.
- The current scaffold remains intentionally small, which matches the queue guidance to avoid speculative crate expansion.
- Future queue items that add `runtime/*`, `platform/*`, `dolrus-api/*`, or console-specific crates should do so only when the milestone work reaches those seams.

## Follow-up Work

- Use this ADR together with `docs/architecture/dependency-rules.md` when adding new Phase 1 crates or moving code between layers.
- Add follow-up ADRs only when a new architectural choice is not already implied by this decision and the dependency rules.
- Continue Phase 1 work from `docs/active-queue.md`, which should now move to the next unblocked item.
