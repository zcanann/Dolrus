# Dolrus
Dolrus is a GameCube emulator written entirely in safe Rust for maximum performance.

Additionally, Dolrus was designed with automation and TASing in mind, for a cleaner integration

## Aims and Ambitions
Dolrus aims to be a highly stable, lightning fast emulator with first-class support for GBAs, TASing, Wiimotes, robust save states etc. This means:
- GBAs that run in the same window, rather than brittle window spawning that can cause serious lag.
- Save states that are fairly compatable between versions (possibly prost backed serialization stable between most releases).
- TAS recording and playback with support for TAS trees to support branching from a specific point to explore ideas.
- State machine driven TAS that supports not just "input on a specific frame", but also rules based TASing. For example, state nodes that query memory for positions, and navigate to specific targets. Essentially, scriptable TASes that are more robust (minus the overhead of a scripting language by using native state machines and allowed functions).
- Exposure to Dolrus as a library, such that apps can build over functionality. Not just for front ends, but for exposure to TAS systems to allow LLM agents to TAS the game. These agents should be able to build state machines and explore TAS trees to find optimal routes, find glitches, or just trial and error ideas in general. For example, navigate from the spawn to the end of the level. The agent can set up TAS trees and use positional data and loading flags as objective functions to explore trees and find the best route.

## Building Dolrus

Build dolphin with:

cmake -S . -B Build\vs2022-x64-rel -G "Visual Studio 17 2022" -A x64 -DMZ_FETCH_LIBS=OFF -DMZ_BZIP2=OFF -DMZ_LZMA=OFF -DMZ_ZSTD=OFF
cmake --build Build\vs2022-x64-rel --config Release -- /m

Testing should be done on Binary\x64\Release\DolphinNoGUI.exe

Build dolrus with:
WIP

## [READONLY] Coding Conventions
- Variable names must be coherent and specific. `i`, `idx`, and generic `index` are forbidden. Use names like `entity_index`, `range_index`, `scan_result_index`, etc. You are a systems programmer, not an academic.
- No unhandled `unwrap()`, panics, etc. On failure: return a `Result` or log via `log!` macros.
- Comments end with a period.
- Format with default Rust formatter (repo includes `.rustfmt.toml` which should be copied into any new crates).
- Prefer rustdoc/intellisense-friendly function comments where practical.
- Remove unused imports.
- Prefer single-responsibility principal. Do not inline structs that do not belong in the file. Make separate files for separate concerns. NEVER put implementations inside of mod.rs, lib.rs, etc. File names should indicate what the file does.
- NO POWERSHELL ALLOWED. Cross-platform solutions only. Favor Rust native where it makes sense, python otherwise. Even then, ideally just Rust.

## [READONLY] Architecture

Design goal: preserve Dolphin's proven subsystem boundaries where they make sense, but make Rust ownership and dependency flow obvious at a glance.

Key differences from Dolphin:
- We optimize for embeddability (`dolrus` as a library) and automation-first flows (TAS/agents/headless), not only desktop UX.
- We separate "deterministic emulation core" from "host/runtime adapters" more strictly than Dolphin's current C++ layout.
- We treat save-state compatibility and introspection as first-class APIs, not side features.

### 1) Workspace shape (feature-first, strict layering).

```
dolrus/
|-- Cargo.toml
|-- crates/
|   |-- dolrus-api/                 # Public stable facade for embedding Dolrus in apps/tools.
|   |
|   |-- emulation-foundation/       # Error types, clocks, fixed-point timing, IDs, result traits.
|   |-- emulation-machine/          # Console lifecycle, scheduler, reset/boot orchestration.
|   |-- emulation-memory/           # Bus, address map, MMIO routing, memory snapshots.
|   |-- emulation-cpu/              # PPC decode/execute/JIT boundary (interpreter first).
|   |-- emulation-audio-dsp/        # DSP core and ucode handling boundary.
|   |-- emulation-gpu/              # Flipper model: GP FIFO, CP, XF, TEV command semantics.
|   |-- emulation-io/               # SI/EXI/DI/PI/VI/AI + device models (pads, memcards, etc.).
|   |-- emulation-disc/             # Disc formats, filesystem view, apploader/boot metadata.
|   |-- emulation-performance/      # Deterministic profiling counters + trace event schema.
|   |
|   |-- emulation-state/            # Save/load format, rewind chunks, migration/version adapters.
|   |-- emulation-tas/              # Movie input log, TAS tree, rule/state-machine execution.
|   |
|   |-- host-traits/                # Narrow contracts: video, audio sink, input source, clock, fs, net.
|   |-- host-render-wgpu/           # Graphics presenter implementation.
|   |-- host-audio-cpal/            # Audio output implementation.
|   |-- host-input-winit/           # Desktop input adapter.
|   |-- host-gba-mgba/              # GBA integration adapter boundary (in-proc, synchronized).
|   |
|   |-- app-desktop/                # GUI frontend and debugging panes.
|   |-- app-headless/               # CLI runner, CI harness, TAS batch/agent workflows.
|   `-- tools-dev/                  # Disasm, trace diff, state inspector, regression utilities.
|-- docs/
|   |-- architecture/
|   |   |-- dependency-rules.md
|   |   |-- threading-model.md
|   |   |-- state-format.md
|   |   `-- dolphin-to-dolrus-map.md
|   `-- decisions/                  # ADRs (one decision per file).
`-- tests/
    |-- determinism/
    |-- compatibility/
    `-- perf/
```

### 2) Dependency policy (hard CI gate).

- `app-*` may depend on `dolrus-api`, `host-*`, and pure tooling crates only.
- `dolrus-api` may depend on `emulation-*` and `host-traits`, never on concrete `host-*`.
- `host-*` may depend on `host-traits` + external libraries, never on `emulation-*`.
- `emulation-*` may depend on `emulation-foundation`, other `emulation-*`, and `host-traits` only.
- `emulation-state`, and `emulation-tas` are core features, not optional sidecars.
- No crate may depend on UI crates except `app-*`.

### 3) Runtime model (explicit and deterministic).

- One emulation timeline thread owns deterministic machine state.
- Host services are async/edge-triggered via bounded channels with explicit frame/sample handoff.
- Rendering is presentation-only on host side; emulation GPU behavior remains in `emulation-gpu-flipper`.
- Audio mix generation is deterministic in emulation space; host sink only consumes produced buffers.
- Input sampling happens at deterministic boundaries (`vi_tick`, `input_latch`), not on arbitrary host events.

### 4) Save-state and compatibility strategy.

- State format is versioned and schema-driven (candidate: `prost`/`bincode` with explicit evolution adapters).
- Keep separate layers:
  - `core snapshot`: exact machine image for same-version restore.
  - `compat snapshot`: normalized schema intended for cross-version migration.
- Every state field must have ownership documented by crate (prevents hidden global state).
- `emulation-state` includes migration tests: N-2 release states must load in current version.

### 5) TAS and agent-first architecture.

- `emulation-tas` owns:
  - frame-accurate input movie.
  - branchable TAS tree with structural sharing.
  - rule/state-machine execution over memory state queries.
- `emulation-memory` exposes a stable query API with read-only guarantees.
- `app-headless` supports batch exploration jobs for ML/agent tooling without GUI/runtime baggage.

### 6) GBA integration direction.

- GBA support is integrated through `host-gba-mgba` as an in-process synchronized adapter.
- Emulation timeline controls synchronization points to avoid ad-hoc window/process coupling.
- Link-cable/transfer protocols live in `emulation-io`; external emulator integration details stay in host adapter.

### 7) Dolphin source audit -> Dolrus module mapping.

Use Dolphin as a reference, but split responsibilities more aggressively:
- `Source/Core/Core/*` -> `emulation-machine`, `emulation-cpu-ppc`, `emulation-dsp`, `emulation-io`, `emulation-memory`.
- `Source/Core/DiscIO` -> `emulation-disc`.
- `Source/Core/VideoCommon` -> `emulation-gpu-flipper`.
- `Source/Core/VideoBackends` -> `host-render-wgpu` (and future backends).
- `Source/Core/AudioCommon` -> deterministic generation in `emulation-dsp` + sink adapters in `host-audio-*`.
- `Source/Core/InputCommon` -> polling/translation at host layer + deterministic latching in `emulation-io`.
- `Source/Core/DolphinNoGUI` -> `app-headless`.
- `Source/Core/DolphinQt` + `UICommon` -> `app-desktop`.

### 8) Non-goals / anti-drift rules.

- Do not port Dolphin file-for-file.
- Do not put host API calls inside `emulation-*`.
- Do not hide cross-crate coupling via global singletons.
- Do not add "just for desktop" behavior to `dolrus-api`.
- Do not break deterministic mode for performance shortcuts without a feature gate and benchmark evidence.

### 9) Milestone-oriented rollout (recommended).

1. Skeleton workspace + dependency linting in CI.
2. Boot to IPL/apploader with interpreter-only CPU and minimal MMIO.
3. Deterministic frame stepping + savestate v0 + headless runner.
4. GPU command path + basic presentation backend.
5. TAS movie + branching tree + memory API.
6. GBA synchronized integration + cross-version state migration harness.

