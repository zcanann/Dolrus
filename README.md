# Dolrus
Dolrus is a GameCube/Wii emulator written entirely in Rust for maximum performance, safety, and stability, with first-class support for GBAs, TASing, Wiimotes, robust save states etc.

## Aims and Ambitions

### Robust Save States
Save states that are fairly compatible  between versions to allow easy sharing with friends who may have a different version of Dolrus. Backed with prost binary serialization to support migrations.

### First-Class TAS Support
From the start, Dolrus is designed with TAS recording and playback in mind, with support for branching TAS trees to allow exploring many ideas simultaneously.

Additionally, TASes are state machine driven. This means instead of just "input on a specific frame" we support rules based TASing. For example, state nodes that query memory for positions, and navigate to specific targets. Essentially, scriptable TASes that are more robust (minus the overhead of a scripting language by using native state machines and allowed functions).

And finally, Dolrus supports EXTREME scenarios in TASing (removing the memory card, powering off the console and restarting it, physically unplugging the controller or swapping GBA cables without having turned the devices off -- literally anything somebody could do physically to interact with the console in a controlled manner).

### Highly Integrated GBA Support
GBAs that run in the same window, rather than brittle window spawning that can cause serious lag.

### Library APIs
Dolrus is exposed as a library, such that developers can easily extend it for arbitrary use cases.

This could include custom front ends, or exposing Dolrus to an AI agent to automate parts (or all of!) of the TASing process.

### Stable in Unstable Conditions
Dolrus aims to be stable even in unexpected situations. Rogue game code, graphics commands, etc. that often crash Dolphin are expected to be handled gracefully and safely. Rust can be both fast and safe, and we aim to prove it, even while emulating a console.

Interpreter-only instead of JIT may be viable today simply due to PCs being faster, and Rust having zero-cost abstractions. Given that CPUs are at least 40x faster today on most devices, an interpreter may suffice in all cases, avoiding the pitfalls of JITing brittle assembly that can crash the entire emulator.

If we profile our interpreter once it is mature and discover that it cannot overcome throughput obstacles, then we can start thinking about doing JIT. Even then, we would prefer something like Cranelift to avoid JIT to native ASM that is brittle and can bring down the entire emulator, especially if memory glitches are used in the game to create instability. We should be able to gracefully emulate instability.

However, avoiding this altogether would substantially cut down on code complexity, cache coherence, a major source of emulation bugs, etc.

## Building

### Building Dolrus
Build dolrus with:

(WIP)

### Building local Dolphin (gitignored)
Dolphin should already be built. But, if a rebuild is needed, this can be done with:

cmake -S . -B Build\vs2022-x64-rel -G "Visual Studio 17 2022" -A x64 -DMZ_FETCH_LIBS=OFF -DMZ_BZIP2=OFF -DMZ_LZMA=OFF -DMZ_ZSTD=OFF
cmake --build Build\vs2022-x64-rel --config Release -- /m

Testing should be done on Binary\x64\Release\DolphinNoGUI.exe

### Building local mgba (gitignored)
mgba should already be built. If a rebuild is needed, this can be done with:

(WIP)

## [READONLY] Coding Conventions
- Variable names must be coherent and specific. `i`, `idx`, and generic `index` are forbidden. Use names like `entity_index`, `range_index`, `scan_result_index`, etc. You are a systems programmer, not an academic.
- No unhandled `unwrap()`, panics, etc. On failure: return a `Result` or log via `log!` macros.
- Comments end with a period.
- Format with default Rust formatter (repo includes `.rustfmt.toml` which should be copied into any new crates).
- Prefer rustdoc/intellisense-friendly function comments where practical.
- Remove unused imports.
- Prefer single-responsibility principal. Do not inline structs that do not belong in the file. Make separate files for separate concerns. NEVER put implementations inside of mod.rs, lib.rs, etc. File names should indicate what the file does.
- NO POWERSHELL ALLOWED. Cross-platform code only. Favor Rust native where it makes sense, python if absolutely necessary for a scripting task. Even then, ideally just Rust.

## [READONLY] Architecture

Design goal: preserve Dolphin's proven subsystem boundaries where they make sense, but make Rust ownership and dependency flow obvious at a glance.

Key differences from Dolphin:
- We optimize for embeddability (`dolrus` as a library) and automation-first flows (TAS/agents/headless), not only desktop UX.
- We separate "deterministic emulation core" from "host/runtime adapters" more strictly than Dolphin's current C++ layout.
- We treat save-state compatibility and introspection as first-class APIs, not side features.
- We treat TASing as a first-class citizen, not something bolted on at the end.

### Workspace shape (feature-first, strong layering).

Note that the crate names are intentionally verbose to make understanding the repository incredibly easy at a glance.

Additionally, mid/low level abstractions are deliberately omitted here. Many of these systems are incredibly complex, ie io can span a massive range of devices. However, it is expected that these will be created and properly segregated into distinct folders as development continues.

```
dolrus/
|-- Cargo.toml
|-- source/
|   | [UNIVERSAL LAYER]
|   |-- common/                                                # Cross-layer foundations, imported by all other layers.
|   |   |-- common-types/                                      # Universal structs/enums (e.g., timestamps, IDs, vectors) not tied to a specific domain.
|   |   |-- common-errors/                                     # Centralized error enums and handling traits to enforce no-unwrap policies uniformly.
|   |   |-- common-logging/                                    # Log macro wrappers and filters, ensuring consistent output for Dolphin cross-referencing.
|   |   `-- common-determinism/                                # Moved/expanded from emulation-common-determinism/ for broader use (e.g., in runtime-snapshot/ or testing/).
|   |
|   | [EMULATION LAYER]
|   |-- emulation/
|   |   |-- emulation-session/
|   |   |   |-- emulation-session-types/                       # Session, ConsoleHandle, LinkCableGraph, device topology, session ids.
|   |   |   |-- emulation-session-orchestrator/                # Starts/stops consoles, wires runtime/platform adapters, owns top-level lifecycle.
|   |   |   |-- emulation-session-registry/                    # Multi-device session membership, lookup, hot-attach/detach bookkeeping.
|   |   |   `-- emulation-session-topology/                    # Relationships between GC/Wii/GBA instances, ports, cables, attachment graph.
|   |   |
|   |   |-- emulation-common/
|   |   |   |-- emulation-common-bus/                          # Generic address maps, MMIO traits, bus composition.
|   |   |   |-- emulation-common-determinism/                  # Snapshot, restore, introspection, deterministic stepping contracts.
|   |   |   |-- emulation-common-device/                       # Hot-plug, hot-swap, power-cycle, device presence/state contracts.
|   |   |   |-- emulation-common-scheduler/                    # Event queues, clock domains, tick coordination, determinism hooks.
|   |   |   |-- emulation-common-serialization/                # Prost-facing helpers for core/device state, version tags, migration glue.
|   |   |   |-- emulation-common-loader/                       # Shared boot image / metadata abstractions, not console-specific parsing.
|   |   |   |-- emulation-common-peripherals/
|   |   |   |   |-- emulation-peripherals-common/              # Shared traits for device attachment, detachment, power states, and hot-swap events.
|   |   |   |   |-- emulation-peripherals-memory-card/         # GC/Wii memcard models, save data hooks.
|   |   |   |   |-- emulation-peripherals-gamepad/             # Standard gamepad, input mapping abstractions.
|   |   |   |   `-- emulation-peripherals-link/                # Expanded from gba-link-cable/ for multi-device cabling graphs.
|   |   |   `-- emulation-interconnects/
|   |   |       |-- emulation-interconnects-common/            # Shared traits for graphs, attachment events.
|   |   |       |-- emulation-interconnects-link-cable/        # Gameboy advance link cable.
|   |   |       |-- emulation-interconnects-bluetooth/         # Wii-specific bluetooth connection.
|   |   |       `-- emulation-interconnects-usb/               # Placeholder for expansions.
|   |   |
|   |   |-- emulation-powerpc/
|   |   |   |-- emulation-powerpc-core/                        # PPC ISA surface, registers, exceptions, special-purpose regs, decoder interfaces.
|   |   |   |-- emulation-powerpc-interpreter/                 # Shared interpreter engine for Gekko/Broadway.
|   |   |   |-- emulation-powerpc-gekko/                       # GameCube CPU-specific behavior.
|   |   |   `-- emulation-powerpc-broadway/                    # Wii CPU-specific behavior.
|   |   |
|   |   |-- emulation-arm/
|   |   |   |-- emulation-arm-core/                            # ARM/Thumb ISA, registers, exceptions, decoder interfaces.
|   |   |   |-- emulation-arm-interpreter/                     # Shared interpreter engine for ARM7/9 variants.
|   |   |   |-- emulation-arm-arm7tdmi/                        # GBA-specific behavior (e.g., pipeline quirks, coprocessors).
|   |   |   `-- emulation-arm-arm926ejs/                       # Wii Starlet-specific.
|   |   |
|   |   |-- gamecube/
|   |   |   |-- emulation-gamecube-machine/                    # Console lifecycle, scheduler, reset/boot orchestration.
|   |   |   |-- emulation-gamecube-board/                      # Composition of chips/devices/buses that form the motherboard.
|   |   |   |-- emulation-gamecube-memory/                     # Bus, address map, MMIO routing, memory snapshots.
|   |   |   |-- emulation-gamecube-cpu/                        # PPC decode/execute interpreter boundary.
|   |   |   |-- emulation-gamecube-audio/                      # DSP core and ucode handling boundary, not to be confused with the audio interface.
|   |   |   |-- emulation-gamecube-gpu/                        # Flipper model: GP FIFO, CP, XF, TEV command semantics.
|   |   |   |-- emulation-gamecube-io/
|   |   |   |   |-- emulation-gamecube-io-serial-interface/    # Serial interface (si) for controller-port communication for the 4 controller ports.
|   |   |   |   |-- emulation-gamecube-io-external-interface/  # External interface (exi) multi-channel bus for external peripherals (pads, memcards, gameboy advance link cable, etc.)
|   |   |   |   |-- emulation-gamecube-io-disc-interface/      # Disc interface (di) to interface with the optical disc/DVD drive controller.
|   |   |   |   |-- emulation-gamecube-io-processor-interface/ # Processor interface (pi) for cpu/system control bridge.
|   |   |   |   |-- emulation-gamecube-io-video-interface/     # Video interface (vi) for video output.
|   |   |   |   `-- emulation-gamecube-io-audio-interface/     # Audio interface (ai) for audio output
|   |   |   |-- emulation-gamecube-loader/                     # Disc formats, filesystem view, apploader/boot metadata.
|   |   |   `-- emulation-gamecube-state/                      # Gamecube-specific savestate sections and migration glue.
|   |   |
|   |   |-- wii/                                               # Wii console, which can be considered an extension of the gamecube console, and may leverage gamecube internals.
|   |   |   |-- emulation-wii-machine/                         # Wii lifecycle as extension of GC machine shape.
|   |   |   |-- emulation-wii-board/                           # Hollywood-era motherboard assembly; composes/inherits GC-derived pieces.
|   |   |   |-- emulation-wii-base/                            # Adapts/reuses GC baseline behaviors that Wii keeps.
|   |   |   |-- emulation-wii-memory/                          # Wii memory map extensions/replacements.
|   |   |   |-- emulation-wii-cpu/                             # Broadway-facing integration over powerpc/*.
|   |   |   |   |-- emulation-wii-cpu-starlet/                 # Starlet processor.
|   |   |   |-- emulation-wii-gpu/                             # Hollywood-specific graphics behavior and deltas from Flipper baseline.
|   |   |   |-- emulation-wii-storage/                         # Nand storage
|   |   |   |-- emulation-wii-ios/                             # IOS/HLE-or-LLE boundary, IPC surface, service orchestration.
|   |   |   |-- emulation-wii-io/
|   |   |   |   |-- emulation-wii-io-core/                     # Wii-specific I/O composition.
|   |   |   |   |-- emulation-wii-io-bluetooth/                # Bluetooth transport, pairing, Wiimote link state.
|   |   |   |   |-- emulation-wii-io-wiimote/                  # Wiimote device model.
|   |   |   |   |-- emulation-wii-io-wiimote-extension/        # Nunchuk, Classic, MotionPlus, etc.
|   |   |   |   |-- emulation-wii-io-sd/                       # SD card and filesystem-facing hardware boundary.
|   |   |   |   `-- emulation-wii-io-usb/                      # USB host/device-facing boundary as needed later.
|   |   |   |-- emulation-wii-loader/                          # Disc/channel/title boot flows, title metadata, ticket/tmd parsing boundary.
|   |   |   `-- emulation-wii-state/                           # Wii-specific savestate sections and migration glue.
|   |   |
|   |   `-- gba/
|   |       |-- emulation-gba-machine/                         # Handheld lifecycle, scheduler, reset/boot orchestration.
|   |       |-- emulation-gba-board/                           # Composition of chips/devices/buses that form the motherboard.
|   |       |-- emulation-gba-memory/                          # Bus, address map...
|   |       |-- emulation-gba-cpu/                             # arm7tdmi decode/execute interpreter boundary.
|   |       |-- emulation-gba-audio/                           # 
|   |       |-- emulation-gba-gpu/                             # 
|   |       |-- emulation-gba-timers/                          # 
|   |       |-- emulation-gba-io/                              # 
|   |       |-- emulation-gba-state/                           # Gba-specific savestate sections and migration glue.
|   |       `-- emulation-gba-loader/                          # Catridge format, app-loader, booting.
|   |
|   | [RUNTIME LAYER]
|   |-- runtime/
|   |   |-- runtime-events/                                    # Unified event bus (memory watches, TAS rule triggers, debugger hooks, AI introspection)
|   |   |-- runtime-control/                                   # Pause, frame-advance, reset, TAS branching orchestration
|   |   |-- runtime-debugger/                                  # Breakpoints/watchpoints, tracing, event log, symbol loading, memory/register inspection, etc.
|   |   |-- runtime-input/                                     # Abstract bridge (platform-input + TAS rules + Wiimote)
|   |   |-- runtime-media/                                     # Media management for TAS movies.
|   |   |-- runtime-profiler/                                  # Profiler hooks and utilities.
|   |   |-- runtime-rendering/                                 # Emulator-side frame production.
|   |   |-- runtime-serialization/                             # Prost schemas + migration adapters (runtime-snapshot/ now depends on this)
|   |   |   `-- migrations/                                    # Version-specific adapters (e.g., v1-to-v2 state converters).
|   |   |-- runtime-snapshot/                                  # Save/load format, rewind chunks, migration/version adapters.
|   |   |   `-- migrations/                                    # Snapshot-specific migration glue, cross-referenced with Dolphin save formats for inspiration.
|   |   |-- runtime-symbols/                                   # Symbol store.
|   |   `-- runtime-tas/                                       # Movie input log, TAS tree, rule/state-machine execution.
|   |
|   | [PLATFORM LAYER]
|   |-- platform/
|   |   |-- platform-rendering/                                # Graphics presenter implementation to supported formats (software, etc.).
|   |   |-- platform-audio/                                    # Audio output implementation (ie cpal).
|   |   `-- platform-input/                                    # Input adapters (winit for standard, bluetooth/wiimote support, etc.).
|   |
|   | [API LAYER]
|   |-- dolrus-api/                                            # Public stable facade for embedding Dolrus in apps/tools that gives acccess to the platform/runtime.
|   |   |-- dolrus-api-core/                                   # API without rendering.
|   |   `-- dolrus-api-full/                                   # API including rendering.
|   |
|   | [APP LAYER]
|   |-- app/
|   |   |-- app-configuration/                                 # Config for input devices, memory cards, etc. Storage layer for app configurations, which TAS does not use.
|   |   |-- app-desktop/                                       # GUI frontend. Egui based, very lightweight, should interact with configs. No heavy logic.
|   |   `-- app-headless/                                      # CLI runner, CI harness, TAS batch/agent workflows.
|   |
|   |-- tools/
|   |   |-- dolphin-comparison/                                # Tooling for comparing with output from headless Dolphin builds.
|   |   |   |-- log-differ/                                    # Utilities to parse/compare headless logs from Dolrus vs. DolphinNoGUI.
|   |   |   |   |-- behavior-validator/                        # Differs for state machines, memory snapshots, or extreme TAS scenarios.
|   |   |   |   `-- trace-analyzer/                            # Tools to extract insights from Dolphin traces for next-gen improvements.
|   |   |-- disasm/                                            # Disassembly tools.
|   |   |-- state-inspector/                                   # Hooks for prost migrations.
|   |   `-- regression/                                        # Integrated with dolphin-comparison/ for compatibility checks.
|   |
|   |-- testing/
|   |   |-- testing-fixtures/                                      # ROMs, BIOS test inputs, controller scripts, synthetic traces.
|   |   |-- testing-determinism/                                   # Replay, rollback, rewind, lockstep determinism checks.
|   |   |-- testing-compatibility/                                 # 
|   |   |-- testing-fuzz/                                          # Fuzz testing for instability in interpreter, inputs, hardware emulation, whatever makes sense to test.
|   |   |-- testing-hardware-timing/                               # Testing around hardware timing.
|   |   |-- testing-integration/                                   # End-to-end console boot, save/load, TAS, GBA link scenarios.
|   |   `-- testing-performance/
|   |
|   `-- experiments/                                               # AI/agent sandbox for prototypes, TAS experiments, Dolphin diff trials; migrate to main layers once validated.
|       |-- emulation/                                             # ..
|       |-- runtime/                                               # ..
|       `-- ...                                                    # Expand as needed.
|
`-- docs/
    |-- architecture/
    |   |-- dependency-rules.md
    |   |-- dolphin-to-dolrus-map.md
    |   `-- ...
    `-- decisions/                                            # ADRs (one decision per file).
```

### Milestone-oriented Rollout
(Note: absolutely no migrations are necessary until well beyond VII other than perhaps a test v1 to v2, as this project is nowhere near release).

#### Phase I: GC/Wii
1. Skeleton workspace + dependency linting in CI.
2. Boot to IPL/apploader with interpreter-only CPU and minimal MMIO.
3. Deterministic frame stepping + savestate v0 + headless runner.

This phase is expected to take the bulk of our time. Success can be measured by whether we can boot actual GameCube/Wii games (in gitignored ./games/ folder), and have them display healthy boot logs compared to what a headless Dolphin client displays. Even better if we send some inputs into these games and prove they react (ie spamming A to boot into a game).

While annoying to target GC/Wii simultaneously, this ensures we minimize redundency and create the correct traits/abstractions.

#### Phase II: GBA
1. Skeleton workspace + dependency linting in CI.
2. Boot to IPL/apploader with interpreter-only CPU and minimal MMIO.
3. Deterministic frame stepping + savestate v0 + headless runner.

Same as before, but getting the GBA up and running.

#### Phase III
1. TAS recording/playback + branching tree + memory API.

#### Phase IV
1. Audio output
2. TAS movie output

#### Phase V
1. GPU command path + basic presentation backend.

#### Phase VI
1. GBA synchronized integration + cross-version state migration harness.

#### Phase VII
1. TAS movie output (video + audio stitching) for GC/Wii/GBA. Separate video files for each device to allow compositing in video editing software).
