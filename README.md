# Dolrus
Dolrus is a Rust emulator project targeting GameCube, Wii, and tightly integrated GBA support, with automation-first goals around TASing, save states, and embeddable library APIs.

Current status: the repository is still in early scaffold and architecture bring-up, but the immediate push is no longer abstract bring-up for its own sake. The near-term priority is end-to-end GBA from app entry to visible pixels in a real client surface, while keeping the app split honest: `app-desktop` for normal browse/open use, `app-tas-studio` for TAS authoring/playback, and `app-headless` for non-GUI execution.

## Aims and Ambitions

### Robust Save States
Save states that are fairly compatible  between versions to allow easy sharing with friends who may have a different version of Dolrus. Backed with prost binary serialization to support migrations.

Additionally, save states include memory card data for the current game. This means save states actually accurately model the true state, rather than allowing memory cards to drift independently.

### First-Class TAS Support
From the start, Dolrus is designed with TAS recording and playback in mind, with support for branching TAS trees to allow exploring many ideas simultaneously.

Additionally, TASes are state machine driven. This means instead of just "input on a specific frame" we support rules based TASing. For example, state nodes that query memory for positions, and navigate to specific targets. Essentially, scriptable TASes that are more robust (minus the overhead of a scripting language by using native state machines and allowed functions).

#### Extreme TAS Event Support
Dolrus aims to support EXTREME scenarios in TASing, such as removing the memory card, powering off the console and restarting it, physically unplugging the controller or swapping GBA cables without having turned the devices off, or opening the disc tray while the console is running -- literally anything somebody could do physically to interact with the console in a controlled manner.

Another example could be running a 5th GBA, fully controlled by the TAS, playing an unrelated game at boot, and being swapped in via Link Cable in the middle of the gamecube TAS at a synchronized moment. This goes beyond what is even imagined in modern TAS tools, as they expect very clean environments.

Some of these events are fully legal in many speedrun categories (ie removing or swapping controllers and memory cards), and others are generally forbidden, which gives the TAS the opportunity to create realistic runs that other emulators do not currently support.

This is also quite helpful for exploring unexplained glitches that may happen on a console by simulating disc read latency or disc damage.

### Highly Integrated GBA Support
GBAs that run in the same window, rather than brittle window spawning that can cause serious lag.

### Emulation in a Lab
Dolrus is not aiming for a single-console toy frontend. The target model is a lab where many devices can coexist under one session graph and be observed, scripted, and perturbed deliberately.

Examples that should be treated as first-class use cases:
- Multiple GameCubes running side by side in the same client.
- One or more GBAs linked into that same client view without separate unmanaged windows.
- Memory cards moving between multiple GameCubes as explicit timed events instead of magical out-of-band state edits.
- Unplugging a memory card from one console at time A and plugging it into another console at time B.
- Swapping controllers, link cables, and other peripherals on a live timeline while preserving determinism and auditability.

The important architectural point is that these are not edge-case hacks. They are the shape of the product.

### Library APIs
Dolrus is exposed as a library, such that developers can easily extend it for arbitrary use cases.

This could include custom front ends, or exposing Dolrus to an AI agent to automate parts (or all of!) of the TASing process.

### Stable in Unstable Conditions
Dolrus aims to be stable even in unexpected situations. Rogue game code, graphics commands, etc. that often crash Dolphin are expected to be handled gracefully and safely. Rust can be both fast and safe, and we aim to prove it, even while emulating a console.

The CPU performance target is not interpreter-only execution. Instruction-by-instruction emulation is the correctness fallback for unsupported, eventful, self-modifying, or not-yet-prepared code. The fast path should preprocess analyzed guest code into prepared execution images that retire much larger ARM/Thumb or PowerPC ranges per foreground decision.

For GBA, the near-term proving path is conservative prepared ARM7TDMI execution: immutable ROM code images, instruction facts, flow graphs, behavior regions, execution contracts, execution plans, published plan sets, runtime-window leases, and prepared execution blocks that run while guards hold. SIMD host acceleration and parallel spans are backend slots for later, not early obligations.

Host-side codegen/JIT may still become a backend later, preferably through a safer framework such as Cranelift if needed. It is not the architecture bet by itself. The architecture bet is doing less foreground work per guest instruction while keeping instability contained and recoverable.

## Building

At the current milestone, the Rust workspace is still in bring-up. The documented Rust verification target confirms workspace health and core validation progress, not a fully playable emulator yet.

### Application Entry Points
The app split is intentional:

- `app-desktop` is the end-user frontend. It should let a normal user browse for a game, launch it, and see output without having to think about TAS workflows.
- `app-tas-studio` is the desktop workspace for TAS and lab-style workflows. It is where TAS sessions are authored, inspected, and played back interactively.
- `app-headless` is the non-GUI execution surface. It should continue to support fully headless TAS playback by accepting TAS/session inputs and running them without a desktop UI.

`app-desktop` startup note:

- On Windows, `app-desktop` currently defaults to the experimental native shell so iteration happens on the real migration path.
- The previous egui shell is still available as a fallback with `--desktop-shell egui`.
- Fresh desktop settings launch a four-GBA live linked session by default so normal profiling reflects the production multi-viewport path. Use `--gba-count 1` for single-GBA runtime isolation.
- The native shell now owns a real docked workspace slice: toolbar controls, dock tabs, game library browsing/opening, output, settings summary, and live viewport presentation.
- It is still not a feature-complete replacement for the egui workspace, but it is now meant to be iterated as a practical daily-launch path rather than a throwaway viewport host.

The output of `app-tas-studio` should be a TAS/session file format that `app-headless` can execute directly, in addition to `app-tas-studio` supporting integrated playback itself.

### Current End-to-End GBA Headless Path
Today the fastest fully working real-client bridge is still a standalone HTML viewer generated from actual captured GBA frame publications.

Example:

```text
cd dolrus
cargo run -p app-headless -- gba-linked-run --bios-file 0=C:\roms\gba_bios.bin --cartridge-rom-file 0=C:\roms\game.gba --render-html-file ..\captures\gba-session.html
```

Open the generated HTML file in a browser to inspect the latest published frame for every configured console. Add `--gba-count N` plus more media flags to render an N-device session in one responsive client surface.

### Verifying the Rust workspace
Validate the current Rust workspace with:

```text
cd dolrus
cargo test --workspace
```

This is the canonical verification command for agent work until the project grows a more specific target.

### Rebuilding local Dolphin for reference work (gitignored)
Use this only for local reference comparisons against Dolphin. It does not build Dolrus itself.

cmake -S . -B Build\vs2022-x64-rel -G "Visual Studio 17 2022" -A x64 -DMZ_FETCH_LIBS=OFF -DMZ_BZIP2=OFF -DMZ_LZMA=OFF -DMZ_ZSTD=OFF
cmake --build Build\vs2022-x64-rel --config Release -- /m

Reference testing should use `Binary\x64\Release\DolphinNoGUI.exe`.

### Rebuilding local mGBA for reference work (gitignored)
Use this only for local reference comparisons against mGBA. It does not build Dolrus itself.

Prerequisite: install Visual Studio 2022 Build Tools (or Visual Studio 2022) with the C++ toolchain.

If you only need the library used for integration/reference work, build `libmgba` with:

```text
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" && cmake -S mgba -B mgba\build-libonly-vsgen -G \"Visual Studio 17 2022\" -A x64 -DLIBMGBA_ONLY=ON -DUSE_LZMA=ON"
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" && cmake --build mgba\build-libonly-vsgen --config Release --target mgba -- /m"
```

The resulting library will be at:

```text
mgba\build-libonly-vsgen\Release\mgba.lib
```

If you want a runnable SDL frontend for local testing, first build a local SDL3 and then build `mgba-sdl` against it:

```text
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" && cmake -S dolphin\Externals\SDL\SDL -B dolphin\Externals\SDL\build-mgba -G \"Visual Studio 17 2022\" -A x64 -DCMAKE_INSTALL_PREFIX=C:/Projects/Dolrus/dolphin/Externals/SDL/install-mgba -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TEST_LIBRARY=OFF -DSDL_TESTS=OFF"
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" && cmake --build dolphin\Externals\SDL\build-mgba --config Release --target SDL3-shared -- /m"
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" && cmake -S mgba -B mgba\build-sdl-min-vsgen -G \"Visual Studio 17 2022\" -A x64 -DCMAKE_PREFIX_PATH=C:/Projects/Dolrus/dolphin/Externals/SDL/build-mgba -DBUILD_SDL=ON -DBUILD_QT=OFF -DBUILD_GL=OFF -DBUILD_GLES2=OFF -DBUILD_GLES3=OFF -DUSE_EPOXY=OFF -DUSE_FFMPEG=OFF -DUSE_ZLIB=OFF -DUSE_MINIZIP=OFF -DUSE_PNG=OFF -DUSE_LIBZIP=OFF -DUSE_SQLITE3=OFF -DUSE_DISCORD_RPC=OFF -DUSE_LUA=OFF -DUSE_JSON_C=OFF -DUSE_FREETYPE=OFF -DUSE_ELF=OFF"
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" && cmake --build mgba\build-sdl-min-vsgen --config Release --target mgba-sdl -- /m"
```

The resulting executable will be at:

```text
mgba\build-sdl-min-vsgen\Release\mgba-sdl.exe
```

Runtime note: `mgba-sdl.exe` needs `dolphin\Externals\SDL\build-mgba\Release\SDL3.dll` on `PATH`, or copied next to the exe.

Notes:
- This uses the Visual Studio generator on purpose. `Ninja` hung during compiler detection in this environment, while the VS 2022 generator built successfully.
- The current upstream mGBA source emits MSVC warnings, but the `Release` library still builds successfully.
- The SDL frontend build above is intentionally a minimal local-test build: SDL only, no Qt, no OpenGL frontend, and no optional FFmpeg/PNG/ZIP/SQLite/Discord/Lua extras.

## Game Library
Games are kept in game_library/, and this folder is gitignored deliberately. If a specific game is required for an experiment or test, please leave a REQUESTS FROM REPO OWNER in Agents.md.

## GUI Reference
A reference project `squalr_workspace` (gitignored) is included in the repo and should be treated as the default frontend reference, not a loose suggestion.

Frontend rules:
- `app-desktop` should follow the `squalr_workspace` shell structure and visual language by default.
- `app-tas-studio` should also follow the `squalr_workspace` shell structure and visual language by default.
- Reuse the reference app's docking model, theming direction, panel organization, and general interaction patterns wherever they fit.
- Do not build ad-hoc one-off desktop UI shells when the same behavior can live inside the reference-style docked workspace.
- If a frontend task intentionally deviates from the reference app, the session log must explain why the deviation is necessary.
- Frontend work should still keep app logic thin and reusable, but the visible shell should feel like it belongs to the same family as the reference workspace.
- Keep the responsibilities separate: `app-desktop` is the user-facing launcher, while `app-tas-studio` is the advanced TAS/lab workspace.

## [READONLY] Coding Conventions
- Variable names must be coherent and specific. `i`, `idx`, and generic `index` are forbidden. Use names like `entity_index`, `range_index`, `scan_result_index`, etc. You are a systems programmer, not an academic.
- No unhandled `unwrap()`, panics, etc. On failure: return a `Result` or log via `log!` macros.
- No raw pointer accesses. Prefer slices if DMA-like access is required.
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

Operational note:
- `docs/architecture/dependency-rules.md` defines layer boundaries and placement rules.
- `docs/architecture/README.md` distinguishes durable architecture/reference docs from task plans.
- `docs/architecture/plans/gba-porting-order.md` defines the default GBA bring-up sequence.
- `docs/decisions/` stores ADRs when architecture decisions need to be locked in.
- `session_logs/` is the default handoff surface between autonomous sessions; lane-scoped worktrees may instead use `session_logs/<lane>/` so concurrent agents do not trample each other's handoff logs.

Prepared execution architecture note:
- The prepared execution model should be described in emulator terms rather than compiler terms. Dolrus prepares immutable guest code into adjacent, explicit representations until it reaches a console-owned prepared execution image.
- `effect graph` is not the umbrella concept. It is the graph-shaped middle representation inside the broader prepared execution pipeline.
- Each prepared-execution pipeline stage should depend on only two representation families: the previous representation it consumes and the next representation it produces. Cross-phase shortcuts should be treated as architecture debt unless they are exposed through a published representation artifact.
- Shared representation data belongs in the target crate `emulation-common-prepared-execution-representations`: code images, instruction facts, flow graphs, behavior regions, execution contracts, execution plans, and published plan sets. The current `emulation-common-effect-graph-representations` crate is the transitional home until the rename is worth the churn.
- Adjacent representation transforms belong in the target crate `emulation-common-prepared-execution-pipeline`. The current `emulation-common-effect-graph-pipeline` crate is the transitional home until the rename is worth the churn. A pipeline transform should consume one representation family and produce the next, not reach across the whole chain.
- As representation families become large enough for their own crates, split them along the same value-chain boundaries. A stage-specific pipeline crate should depend on at most the input representation crate, the output representation crate, and shared foundation crates.
- Parallelizable common transforms should expose pipeline partitioning and stage metadata. The metadata must say whether a transform is an adjacent transition or a temporary shortcut, so scheduling work can become parallel without hiding architecture debt.
- Preprocessing should happen before foreground execution when possible: analyze immutable executable regions, publish shared plan sets, and let the machine consume prepared artifacts by `{pc, mode, generation}`.
- Console-specific plan import, guard evaluation, runtime-window leases, hardware timing, prepared execution image construction, and prepared artifact execution belong in that console's machine crate.
- Runtime crates may orchestrate analysis publication and imports, but should not become the permanent home for common representations, pipeline transforms, execution contracts, execution-plan vocabulary, or backend semantics.
- GBA is currently the proving path: static analysis/publication starts in `runtime-gba-session`, common prepared-execution vocabulary currently lives in the historical `emulation-common-effect-graph-representations` crate, adjacent transforms currently live in the historical `emulation-common-effect-graph-pipeline` crate, and the GBA prepared execution image lives in `emulation-gba-machine`.
- The first durable GBA target is `ExecutionBlock`: entry PC, entry mode, instruction count, cycle range or exact cycle count, register read/write masks, memory footprint summary, first ordering barrier, exit kind, and fallback condition.
- Prepared backend families should be treated as slots, not obligations. Build them in boring order: register-only/basic ALU blocks, direct safe RAM/ROM load/store blocks, dense memory copy/fill blocks, legal BIOS/SWI fast-path equivalents, hot loop trace blocks, SIMD host acceleration, and finally parallel spans.
- Parallel execution, when proven profitable and deterministic, should be described by compact handle spans such as `ParallelBlockSpan { first_handle, count }` over contiguous execution-block arena entries. Contiguity is only a descriptor/cache win; footprint and barrier contracts decide whether the span is parallel-safe.
- Active-tail/direct-safe execution is transitional fallback. It should shrink as prepared-owned blocks replace it.
- `ExecutionContracts` are the durable safety boundary. They state what a prepared executor may rely on: valid entry modes, exit targets, fallback conditions, register effects, memory footprint, timing envelope, ordering barriers, invalidation rules, and parallel-safety facts.
- `ExecutionPlans` should choose strategies from contracts. They should not re-prove safety by peeking backward into instruction facts, flow graphs, or behavior regions.
- Runtime-window leases are the emulator-native unit of prepared execution safety: a prepared block is valid for a specific executable generation, with specific memory/device guards, until a scheduler deadline or ordering barrier is reached, unless a fallback condition fires.
- The intended common-side representation flow is:

```text
CodeImage
  -> InstructionFacts
  -> FlowGraph
  -> BehaviorRegions
  -> ExecutionContracts
  -> ExecutionPlans
  -> PublishedPlanSet
```

The intended console-side representation flow is:

```text
PublishedPlanSet
  -> ConsolePreparedExecutionImage
  -> RuntimeDispatch
  -> PreparedBackend, ExecutionBlockSpan, or Fallback
  -> committed registers, memory, cycles, and guest PC
```

The current GBA work is the proving path for this structure, but the common stages should stay reusable by future GC/Wii effect execution work instead of becoming GBA-only vocabulary.

Legend:
- `[CRATE]` = should be a standalone Cargo crate/workspace package.
- Unprefixed folders = grouping directories or internal module boundaries inside a crate.

```
dolrus/
|-- Cargo.toml
|-- source/
|   | [UNIVERSAL LAYER]
|   |-- common/                                                        # Cross-layer foundations, imported by all other layers.
|   |   |-- [CRATE] common-types/                                      # Universal structs/enums (e.g., timestamps, IDs, vectors) not tied to a specific domain.
|   |   |-- [CRATE] common-errors/                                     # Centralized error enums and handling traits to enforce no-unwrap policies uniformly.
|   |   |-- [CRATE] common-logging/                                    # Log macro wrappers and filters, ensuring consistent output for Dolphin cross-referencing.
|   |   |-- [CRATE] common-filesystem/                                 # Shared path roots, VFS traits/adapters, blob/file readers, archive-backed inputs for loaders and tooling.
|   |   |-- [CRATE] common-crypto/                                     # Shared hashing/digest and crypto helpers used across emulation, loaders, and tooling.
|   |   `-- [CRATE] common-determinism/                                # Moved/expanded from emulation-common-determinism/ for broader use (e.g., in runtime-snapshot/ or testing/).
|   |
|   | [EMULATION LAYER]
|   |-- emulation/
|   |   |-- emulation-session/
|   |   |   |-- [CRATE] emulation-session-types/                       # Session, ConsoleHandle, LinkCableGraph, device topology, session ids.
|   |   |   |-- [CRATE] emulation-session-orchestrator/                # Starts/stops consoles, wires runtime/platform adapters, owns top-level lifecycle.
|   |   |   |-- [CRATE] emulation-session-registry/                    # Multi-device session membership, lookup, hot-attach/detach bookkeeping.
|   |   |   `-- [CRATE] emulation-session-topology/                    # Relationships between GC/Wii/GBA instances, ports, cables, attachment graph.
|   |   |
|   |   |-- emulation-common/
|   |   |   |-- [CRATE] emulation-common-bus/                          # Generic address maps, MMIO traits, bus composition.
|   |   |   |-- [CRATE] emulation-common-determinism/                  # Snapshot, restore, introspection, deterministic stepping contracts.
|   |   |   |-- [CRATE] emulation-common-device/                       # Hot-plug, hot-swap, power-cycle, device presence/state contracts.
|   |   |   |-- [CRATE] emulation-common-scheduler/                    # Event queues, clock domains, tick coordination, determinism hooks, timers, etc.
|   |   |   |-- [CRATE] emulation-common-serialization/                # Prost-facing helpers for core/device state, version tags, migration glue.
|   |   |   |-- [CRATE] emulation-common-loader/                       # Shared boot image / metadata abstractions, not console-specific parsing.
|   |   |   |-- [CRATE] emulation-common-disc/                         # Shared disc optical media containers, blob formats, partition/block readers, and common filesystem views.
|   |   |   |-- [CRATE] emulation-common-prepared-execution-representations/ # Prepared execution representations: CodeImage, InstructionFacts, FlowGraph, BehaviorRegions, ExecutionContracts, ExecutionPlans, and PublishedPlanSet.
|   |   |   |-- [CRATE] emulation-common-prepared-execution-pipeline/        # Adjacent prepared execution transforms: code image -> facts -> flow -> behavior -> contracts -> plans -> published plan set.
|   |   |   |-- emulation-common-peripherals/                          # Generic abstraction of peripherals for standardized use in higher layers.
|   |   |   |   |-- [CRATE] emulation-peripherals-traits/              # Shared traits for device attachment, detachment, power states, and hot-swap events.
|   |   |   |   |-- [CRATE] emulation-peripherals-cartridge/           # GBA cartridge models, save data hooks.
|   |   |   |   |-- [CRATE] emulation-peripherals-memory-card/         # GC/Wii memcard models, save data hooks.
|   |   |   |   |-- [CRATE] emulation-peripherals-gamepad/             # Standard gamepad, input mapping abstractions.
|   |   |   |   `-- [CRATE] emulation-peripherals-link-cable/          # Gameboy advance link cable for multi-device cabling graphs.
|   |   |   `-- emulation-interconnects/                               # Generic abstraction of interconnects for standardized use in higher layers.
|   |   |       |-- [CRATE] emulation-interconnects-traits/            # Shared traits for graphs, attachment events.
|   |   |       |-- [CRATE] emulation-interconnects-gba-link-cable/    # Gameboy + Gameboy advance link cable.
|   |   |       |-- [CRATE] emulation-interconnects-gc-gba-link-cable/ # Gamecube + Gameboy advance link cable.
|   |   |       `-- [CRATE] emulation-interconnects-usb/               # Placeholder for expansions.
|   |   |
|   |   |-- emulation-powerpc/
|   |   |   |-- [CRATE] emulation-powerpc-core/                        # PPC ISA surface, registers, exceptions, special-purpose regs, decoder interfaces.
|   |   |   |-- [CRATE] emulation-powerpc-interpreter/                 # Shared interpreter engine for Gekko/Broadway.
|   |   |   |-- [CRATE] emulation-powerpc-gekko/                       # GameCube CPU-specific behavior.
|   |   |   `-- [CRATE] emulation-powerpc-broadway/                    # Wii CPU-specific behavior.
|   |   |
|   |   |-- emulation-arm/
|   |   |   |-- [CRATE] emulation-arm-core/                            # ARM/Thumb ISA, registers, exceptions, decoder interfaces.
|   |   |   |-- [CRATE] emulation-arm-interpreter/                     # Shared interpreter engine for ARM7/9 variants.
|   |   |   |-- [CRATE] emulation-arm-arm7tdmi/                        # GBA-specific behavior (e.g., pipeline quirks, coprocessors).
|   |   |   `-- [CRATE] emulation-arm-arm926ejs/                       # Wii Starlet-specific.
|   |   |
|   |   |-- gamecube/                                                  # Gamecube console
|   |   |   |-- [CRATE] emulation-gamecube-board/                      # Composition of chips/devices/buses that form the motherboard.
|   |   |   |-- [CRATE] emulation-gamecube-dsp/                        # DSP audio core and ucode handling boundary, not to be confused with the audio interface.
|   |   |   |-- [CRATE] emulation-gamecube-machine/                    # Console lifecycle, scheduler, reset/boot orchestration, and clocking.
|   |       |   |-- clocking/                                          #
|   |       |   |-- boot/                                              #
|   |       |   |-- interrupts/                                        #
|   |       |   `-- model/                                             #
|   |   |   |-- [CRATE] emulation-gamecube-memory/                     # Bus, address map, MMIO routing, memory snapshots.
|   |   |   |   |-- aram/                                              # 
|   |   |   |   |-- bus/                                               # Central address map, RAM routing + MMIO dispatcher
|   |   |   |   |-- dram/                                              # 
|   |   |   |   `-- sram/                                              # 
|   |   |   |-- [CRATE] emulation-gamecube-cpu/                        # PPC decode/execute interpreter boundary.
|   |   |   |   `-- interrupts/                                        # Exception routing from Flipper chips + PI IRQ controller.
|   |   |   |-- [CRATE] emulation-gamecube-gpu/                        # Flipper graphics processing unit
|   |   |   |   |-- fifo/                                              # 
|   |   |   |   |-- command-processor/                                 # 
|   |   |   |   |-- xf/                                                # 
|   |   |   |   |-- tev/                                               # 
|   |   |   |   |-- efb/                                               # 
|   |   |   |   |-- pe/                                                # 
|   |   |   |   `-- texture/                                           # 
|   |   |   |-- [CRATE] emulation-gamecube-io/                         #
|   |   |   |   |-- audio-interface/                                   # Audio interface (ai) for audio output
|   |   |   |   |-- disc-interface/                                    # Disc interface (di) to interface with the optical disc/DVD drive controller.
|   |   |   |   |-- external-interface/                                # External interface (exi) multi-channel bus for external peripherals (pads, memcards, gc <-> gba link cable, etc.)
|   |   |   |   |-- processor-interface/                               # Processor interface (pi) for cpu/system control bridge.
|   |   |   |   |-- memory-interface/                                  # Memory interface (mi) registers and logic.
|   |   |   |   |-- serial-interface/                                  # Serial interface (si) for controller-port communication for the 4 controller ports.
|   |   |   |   `-- video-interface/                                   # Video interface (vi) for video output.
|   |   |   |-- [CRATE] emulation-gamecube-loader/                     # GameCube-specific disc boot flow, apploader, boot metadata; composes emulation-common-disc.
|   |   |   |-- [CRATE] emulation-gamecube-os-ipl/                     # Operating system (Initial Program Loader) lightweight firmware/BIOS OS.
|   |   |   `-- [CRATE] emulation-gamecube-state/                      # Gamecube-specific savestate sections and migration glue.
|   |   |
|   |   |-- wii/                                                       # Wii console, which can be considered an extension of the gamecube console, and may leverage gamecube internals.
|   |   |   |-- [CRATE] emulation-wii-board/                           # Hollywood-era motherboard assembly; composes/inherits GC-derived pieces.
|   |   |   |-- [CRATE] emulation-wii-machine/                         # Wii lifecycle as extension of GC machine shape.
|   |   |   |-- [CRATE] emulation-wii-cpu/                             # Broadway-facing integration over powerpc/*.
|   |   |   |-- [CRATE] emulation-wii-starlet/                         # Starlet ARM926 integration over emulation-arm/*, including CPU-local interrupts and execution state.
|   |   |   |-- [CRATE] emulation-wii-ipc/                             # Hardware mailbox/shared-memory/interrupt boundary between Broadway and Starlet/IOS.
|   |   |   |-- [CRATE] emulation-wii-gpu/                             # Hollywood-specific graphics behavior and deltas from Flipper baseline.
|   |   |   |-- [CRATE] emulation-wii-io/                              # 
|   |   |   |   |-- core/                                              # Wii-specific I/O composition.
|   |   |   |   |-- bluetooth/                                         # Sole owner of Bluetooth transport, pairing, host-controller state, and Wiimote link state.
|   |   |   |   |-- wiimote/                                           # Wiimote device model + extensions (Nunchuk, Classic, MotionPlus, etc.).
|   |   |   |   |-- sd/                                                # SD host controller and card-facing hardware boundary.
|   |   |   |   `-- usb/                                               # USB host/device-facing boundary as needed later.
|   |   |   |-- [CRATE] emulation-wii-nand/                            # NAND chip model, title storage layout, bad block behavior, persistence hooks.
|   |   |   |-- [CRATE] emulation-wii-secrets/                         # OTP/keys/console-unique material and related secure boot data.
|   |   |   |-- [CRATE] emulation-wii-loader/                          # Wii disc/channel/title boot flows, title metadata, ticket/tmd parsing boundary; composes emulation-common-disc.
|   |   |   |-- [CRATE] emulation-wii-memory/                          # Wii memory map extensions/replacements.
|   |   |   |-- [CRATE] emulation-wii-os-ios/                          # IOS Operating system
|   |   |   |   |-- bluetooth/                                         # IOS Bluetooth services/protocol handling layered over emulation-wii-io/bluetooth transport.
|   |   |   |   |-- core/                                              # 
|   |   |   |   |-- cryptography/                                      # Wii-specific title/content/secure-boot formats layered over common-crypto primitives.
|   |   |   |   |-- disc-interface/                                    # 
|   |   |   |   |-- embedded-system/                                   # Handles title metadata, tickets, title installation/launch permissions, signature checks, UID/ownership-style security decisions.
|   |   |   |   |-- filesystem/                                        # IOS filesystem services layered over common-filesystem and Wii storage devices.
|   |   |   |   |-- ipc/                                               # IOS-facing side of Broadway <-> Starlet IPC, layered over emulation-wii-ipc.
|   |   |   |   |-- network/                                           # MIOS operating system for running Gamecube games
|   |   |   |   |-- mios/                                              # MIOS operating system for running Gamecube games
|   |   |   |   |-- sd-io/                                             # IOS-facing SD protocol/services layered over emulation-wii-io/sd hardware.
|   |   |   |   |-- system-manager/                                    # Power/reset/front-panel style services and low-level console state transitions.
|   |   |   |   `-- usb/                                               # 
|   |   |   `-- [CRATE] emulation-wii-state/                           # Wii-specific savestate sections and migration glue.
|   |   |
|   |   `-- gba/                                                       # Gameboy Advance console
|   |       |-- [CRATE] emulation-gba-model/                           # GBA hardware model/configuration (AGB/AGS/GBP traits, boot policy, feature flags).
|   |       |-- [CRATE] emulation-gba-audio/                           # PSG + Direct Sound + mixer + timer/DMA coupling boundary.
|   |       |   |-- emulation-gba-audio-psg/                           # Programmable Sound Generator: 4 tone channels (pulse, wave, noise).
|   |       |   |-- emulation-gba-audio-direct-sound/                  # Direct Sound (DMA-based PCM channels A/B), FIFO management.
|   |       |   |-- emulation-gba-audio-mixer/            
|   |       |   `-- emulation-gba-audio-timing/                        # Sample events / frame sequencer hooks.
|   |       |-- [CRATE] emulation-gba-board/                           # Composition of chips/devices/buses (e.g., ARM7TDMI + PPU + APU integration), motherboard topology, device attachment graph hooks.
|   |       |-- [CRATE] emulation-gba-bus/                             # Memory bus + MMIO routing + region decode.
|   |       |   |-- address-map/                                       #
|   |       |   |-- mmio/                                              #
|   |       |   `-- arbitration/                                       # Region access timing, ownership, stall rules.
|   |       |-- [CRATE] emulation-gba-cartridge/                       # Cartridge sub-device.
|   |       |   |-- emulation-gba-cartridge-bus/                       # Game Pak electrical/protocol view.
|   |       |   |-- emulation-gba-cartridge-gpio/                      # Game Pak GPIO register interface and signal plumbing.
|   |       |   |-- emulation-gba-cartridge-memory/                    # Cartridge physical memory.
|   |       |   |   `-- rom/                                           # Cartridge ROM mapping (up to 32MB).
|   |       |   |-- emulation-gba-cartridge-storage/                   # Cartridge storage.
|   |       |   |   |-- eeprom/                                        # EEProm storage.
|   |       |   |   |-- flash/                                         # Flash storage.
|   |       |   |   `-- sram/                                          # SRam storage.
|   |       |   |-- emulation-gba-cartridge-peripherals/               # Cartridge-backed sensors/actuators layered above GPIO/storage.
|   |       |   |   |-- real-time-clock/                               # Real-Time Clock (ie as used by Pokemon Ruby/Sapphire).
|   |       |   |   |-- solar-sensor/                                  # Solar sensor (ie as used by Boktai series).
|   |       |   |   |-- tilt-sensor/                                   # Tilt sensor (ie as used by Yoshi's Universal Gravitation).
|   |       |   |   |-- gyro-sensor/                                   # Gyro sensor (ie as used by WarioWare: Twisted!).
|   |       |   |   `-- rumble/                                        # Rumble motor (ie as used by Drill Dozer).
|   |       |   `-- emulation-gba-cartridge-detection/
|   |       |-- [CRATE] emulation-gba-cpu/                             # ARM7TDMI integration boundary (via arm-arm7tdmi/).
|   |       |-- [CRATE] emulation-gba-ppu/                             # Display Pixel Processing Unit - LCD controller, rendering pipeline, frame production (via common-scheduler/ for VBlank/HBlank timing).
|   |       |   `-- registers/
|   |       |       |-- backgrounds/                                   # 4 background layers, tile/affine/bitmap modes, scrolling/rotation/scaling.
|   |       |       |-- objects/                                       # Sprite engine (up to 128 OBJs), OAM management, priority/blending.
|   |       |       |-- blending/
|   |       |       |-- framebuffer/
|   |       |       |-- scanline/
|   |       |       |-- timing/                                        # HBlank/VBlank/LY/STAT-like state machine.
|   |       |       `-- windowing/
|   |       |-- [CRATE] emulation-gba-dma/                             #
|   |       |   |-- controller/                                        #
|   |       |   |-- channel/                                           #
|   |       |   `-- triggers/                                          # HBlank/VBlank/audio FIFO/immediate/special.
|   |       |-- [CRATE] emulation-gba-firmware/                        # BIOS ROM behavior, SWI semantics, optional HLE BIOS surface.
|   |       |   `-- bios-rom/
|   |       |-- [CRATE] emulation-gba-input/                           # Keypad state + key IRQ logic.
|   |       |-- [CRATE] emulation-gba-interrupts/                      # ARM7TDMI integration boundary (via arm-arm7tdmi/).
|   |       |-- [CRATE] emulation-gba-io/                              # Memory-mapped I/O registers, hardware control, abstracted via common-bus/MMIO traits.
|   |       |   |-- registers/                                         # Register definitions, masks, and typed field helpers.
|   |       |   |-- dispatch/                                          # Central MMIO read/write dispatch and side-effect routing.
|   |       |   |-- keyinput/                                          # Key input registers, interrupt-on-keypress.
|   |       |   |-- gamepak/                                           # Game Pak control (WAITCNT, prefetch buffer).
|   |       |   `-- system/                                            # System control (halt, stop, IRQ enable/wait, POSTFLG)
|   |       |-- [CRATE] emulation-gba-machine/                         # Top-level lifecycle, reset modes, boot sequencing, scheduler ownership.
|   |       |   |-- clocking/                                          # Master clock policy, frame/scanline cadence, CPU<->PPU<->APU stepping contracts.
|   |       |   |-- boot/                                              # BIOS boot, skip-bios path, post-boot register initialization.
|   |       |   |-- prepared-execution/                              # Published plan import, prepared execution image construction, runtime guards, runtime-window leases, and backend dispatch.
|   |       |   |   |-- prepared-execution-image/                     # PC/mode/generation lookup tables, ExecutionBlock arena, span descriptors, payload arenas, and runtime feedback.
|   |       |   |   |-- execution-blocks/                             # Entry PC/mode, instruction count, cycle envelope, register masks, footprint summary, exit kind, and fallback condition records.
|   |       |   |   |-- runtime-window-leases/                        # Scheduler-deadline leases for prepared execution while executable generation and guards hold.
|   |       |   |   |-- contracts/                                    # Console-owned imports of common execution contracts.
|   |       |   |   |-- guards/                                       # Runtime memory/device/executable-generation guard checks.
|   |       |   |   |-- barriers/                                     # Ordering barriers and hardware-observable effect boundaries.
|   |       |   |   |-- prepared-backends/                            # Register-only, direct-memory, dense-memory, BIOS/SWI fast-path, trace, SIMD, and eventual parallel executors.
|   |       |   |   `-- fallback/                                     # Active-tail and single-instruction fallback execution when guards, leases, or barriers require it.
|   |       |   `-- model/                                             # AGB/AGS/Game Boy Player-style model flags and feature toggles.
|   |       |-- [CRATE] emulation-gba-memory/                          # Bus composition (via common-bus/), address mapping, MMIO routing/dispatch, memory snapshots/introspection.
|   |       |   |-- bios/                                              # 
|   |       |   |-- bus/                                               # Central address map, RAM routing + MMIO dispatcher, waitstate control.
|   |       |   |-- ewram/                                             # External Work RAM (256KB).
|   |       |   |-- iwram/                                             # Internal Work RAM (32KB).
|   |       |   |-- vram/                                              # Video RAM (96KB) for tiles, maps, bitmaps.
|   |       |   |-- palette/                                           # Palette RAM (1KB) for BG/OBJ colors.
|   |       |   `-- oam/                                               # Object Attribute Memory (1KB) for sprite data..
|   |       |-- [CRATE] emulation-gba-serial/                          # SIO controller + mode implementations at the single-console hardware boundary.
|   |       |   |-- controller/                                        #
|   |       |   |-- normal/                                            #
|   |       |   |-- multiplayer/                                       #
|   |       |   |-- uart/                                              #
|   |       |   |-- joybus/                                            #
|   |       |  `-- gpio/                                               #
|   |       |-- [CRATE] emulation-gba-link/                            # GBA-side link behaviors/protocol adapters that plug into session/interconnect layers.
|   |       |   `-- gameboy-player/                                    # Game Boy Player interactions and protocol-specific glue.
|   |       |-- [CRATE] emulation-gba-state/                           # GBA-specific savestate sections schemas, migration adapters, includes cart/peripheral data for full-state capture.
|   |       |   `-- migrations/                                        # Version-specific converters (e.g., v1-to-v2 state upgrades), cross-referenced with mGBA formats for validation.
|   |       |-- [CRATE] emulation-gba-timers/
|   |       |   |-- emulation-gba-timers-controller/
|   |       |   `-- emulation-gba-timers-cascade/
|   |       `-- [CRATE] emulation-gba-loader/                          # Cartridge format parsing, metadata extraction (e.g., save type detection), boot vector handling, apploader stubs.
|   |
|   | [RUNTIME LAYER]
|   |-- runtime/                                                       # Crates to decouple state and device augmentation from the underlying device emulation layer.
|   |   |-- [CRATE] runtime-events/                                    # Unified event bus (memory watches, TAS rule triggers, debugger hooks, AI introspection)
|   |   |-- [CRATE] runtime-control/                                   # Pause, frame-advance, reset, TAS branching orchestration
|   |   |-- [CRATE] runtime-debugger/                                  # Breakpoints/watchpoints, tracing, event log, symbol loading, memory/register inspection, memory patches (cheats) etc.
|   |   |-- [CRATE] runtime-input/                                     # Abstract bridge (platform-input + TAS rules + Wiimote)
|   |   |-- [CRATE] runtime-media/                                     # Media management for TAS movies.
|   |   |-- [CRATE] runtime-profiler/                                  # Profiler hooks and utilities.
|   |   |-- [CRATE] runtime-rendering/                                 # Emulator-side frame production.
|   |   |-- [CRATE] runtime-tracing/                                   # Execution traces, event streams, and reference diff capture for emulator bring-up.
|   |   |-- [CRATE] runtime-serialization/                             # Prost schemas + migration adapters (runtime-snapshot/ now depends on this)
|   |   |   `-- migrations/                                            # Version-specific adapters (e.g., v1-to-v2 state converters).
|   |   |-- [CRATE] runtime-snapshot/                                  # Save/load format, rewind chunks, migration/version adapters.
|   |   |   `-- migrations/                                            # Snapshot-specific migration glue, cross-referenced with Dolphin save formats for inspiration.
|   |   |-- [CRATE] runtime-symbols/                                   # Symbol store.
|   |   `-- [CRATE] runtime-tas/                                       # Movie input log, TAS tree, rule/state-machine execution.
|   |
|   | [PLATFORM LAYER]
|   |-- platform/                                                      # Platform machine adapter crates.
|   |   |-- [CRATE] platform-rendering/                                # Graphics presenter implementation to supported formats (software, etc.).
|   |   |-- [CRATE] platform-audio/                                    # Audio output implementation (ie cpal).
|   |   `-- [CRATE] platform-input/                                    # Input adapters (winit for standard, bluetooth/wiimote support, etc.).
|   |
|   | [API LAYER]
|   |-- dolrus-api/                                                    # Public stable facade for embedding Dolrus in apps/tools that gives acccess to the platform/runtime.
|   |   |-- [CRATE] dolrus-api-core/                                   # API without rendering.
|   |   `-- [CRATE] dolrus-api-full/                                   # API including rendering.
|   |
|   | [APP LAYER]
|   |-- app/                                                           # End-user application related crates.
|   |   |-- [CRATE] app-cheats/                                        # Specific cheat formats that can be adapted into generic memory patches. Again, TAS nor emulators should not really rely on proprietary formats, but rather raw memory patches, so this is lifted to a higher level.
|   |   |-- [CRATE] app-configuration/                                 # Config for input devices, memory cards, etc. Storage layer for app configurations that persist to ini files, which TAS does not use.
|   |   |-- [CRATE] app-desktop/                                       # End-user GUI frontend. Keep browse/open and launch flow practical.
|   |   |-- [CRATE] app-tas-studio/                                    # TAS/lab-oriented desktop workspace. Authors TAS/session files and supports integrated playback.
|   |   `-- [CRATE] app-headless/                                      # CLI runner and non-GUI execution surface, including headless TAS/session playback.
|   |
|   |-- tools/
|   |   |-- reference-comparison/                                      # Shared tooling for validating Dolrus behavior against external emulator references.
|   |   |   |-- [CRATE] reference-comparison-dolphin/                  # Tooling for comparing with output from headless Dolphin builds.
|   |   |   |   |-- log-differ/                                        # Utilities to parse/compare headless logs from Dolrus vs. DolphinNoGUI.
|   |   |   |   |   |-- behavior-validator/                            # Differs for state machines, memory snapshots, or extreme TAS scenarios.
|   |   |   |   |   `-- trace-analyzer/                                # Tools to extract insights from Dolphin traces for next-gen improvements.
|   |   |   `-- [CRATE] reference-comparison-mgba/                     # Tooling for comparing GBA execution, memory, and device behavior against mGBA.
|   |   |-- [CRATE] disasm/                                            # Disassembly tools.
|   |   |-- [CRATE] state-inspector/                                   # Hooks for prost migrations.
|   |   `-- [CRATE] regression/                                        # Integrated with reference-comparison/ for compatibility checks.
|   |
|   |-- testing/
|   |   |-- [CRATE] testing-fixtures/                                  # ROMs, BIOS test inputs, controller scripts, synthetic traces.
|   |   |-- [CRATE] testing-determinism/                               # Replay, rollback, rewind, lockstep determinism checks.
|   |   |-- [CRATE] testing-compatibility/                             # 
|   |   |-- [CRATE] testing-hardware-timing/                           # Testing around hardware timing.
|   |   |-- [CRATE] testing-integration/                               # End-to-end console boot, save/load, TAS, GBA link scenarios.
|   |   |-- [CRATE] testing-fuzz/                                      # Fuzz testing for instability in interpreter, inputs, hardware emulation, whatever makes sense to test.
|   |   `-- [CRATE] testing-performance/
|   |
|   `-- experiments/                                                   # AI/agent sandbox for prototypes, TAS experiments, Dolphin diff trials; migrate to main layers once validated.
|       |-- emulation/                                                 # ..
|       |   |-- gba-cpu-lab/                                           # Temporary GBA CPU bring-up experiments.
|       |   |-- gba-memory-lab/                                        # Temporary GBA memory/MMIO bring-up experiments.
|       |   `-- gba-ppu-lab/                                           # Temporary GBA video timing/rendering experiments.
|       |-- runtime/                                                   # ..
|       `-- ...                                                        # Expand as needed.
|
`-- docs/
    |-- architecture/
    |   |-- README.md
    |   |-- dependency-rules.md
    |   |-- dolphin-to-dolrus-map.md
    |   |-- mgba-to-dolrus-map.md
    |   |-- gba-effect-execution-architecture.md
    |   |-- plans/
    |   |   |-- README.md
    |   |   |-- gba-porting-order.md
    |   |   |-- gba-performance-next-architecture-wins.md
    |   |   `-- ...
    |   `-- ...
    `-- decisions/                                                    # ADRs (one decision per file).
```

### Deliberate Omissions
Dolrus does not currently support:
- Scripting. The state machine system is expected to handle scripted actions, and these can be considered offloaded to anything pulling this in as a library.
- A full featured memory scanner/editor. This will be left to external tools. App layers can still have this, but its just converted into a patching system.
- Too-extreme scenarios (cartridge tilt, disc scratch). Although this could change, so some care in our abstractions is still nice.

#### General Rules

The goal is not to be "Dolphin in Rust", nor "mgba in Rust". The goal is to transcend these.
- If it schedules work generically, it belongs in emulation-common-scheduler.
- If it defines how a specific console uses time, it belongs in that console's machine layer.
- If it models a hardware block's delays/cadence, it belongs in that hardware block.

### Delivery Priorities (pixel-first, GBA-first)
Note: save-state migrations are still banned until the stabilization phase except for a trivial v0 -> v1 harness. We stay on a single format until runtime behavior is stable enough to justify migrations.

This project should not be treated as a strict gate ladder. The priorities below are guidance for choosing the highest-leverage next task, not permission to stop work because one area is imperfect.

Primary owner-facing objective:
1. Keep at least one app path that lets the repo owner browse for a game, launch it, and see output.
2. In the near term, it is acceptable if GBA is the first platform that works well through that path, but the owner-facing goal is browse/open usability rather than a GBA-only launcher.
3. Keep TAS tooling on its own path: `app-tas-studio` for authoring/playback and `app-headless` for non-GUI execution of those TAS/session files.

Working priorities:
1. Keep the workspace healthy: `cargo test --workspace` should stay green and layering should stay sane.
2. Preserve and improve a usable launch path from app entry to visible pixels.
3. Prefer emulator-core work that increases real bootability, frame production, input handling, timing accuracy, or hardware coverage over shallow UI polish.
4. Implement and validate shared behavior in the GBA path first unless console-specific constraints force otherwise.
5. Expand to GC/Wii once the next GBA/core step is no longer the highest-leverage move.
6. Save-state migration, TAS depth, and public API stabilization come after the runtime is solid enough to deserve them.

Meaningful progress usually falls into one of these tracks:

**Track 1: Usable Launch Path**
1. Keep `app-desktop` capable of launching media from a real end-user app entry point.
2. Make the owner-visible browse/open, launch, and debug loop practical, reproducible, and easy to inspect.
3. UI work is justified when it removes real launch friction, improves debug visibility, or exposes a capability that already exists underneath.
4. For `app-desktop`, prefer extending the docked `squalr_workspace`-style shell over inventing isolated windows or throwaway UI flows.

**Track 1B: TAS Authoring And Headless Playback**
1. Keep `app-tas-studio` as the desktop authoring and integrated-playback surface for TAS/session files.
2. Keep `app-headless` able to execute those TAS/session files without any GUI.
3. Do not force end-user launcher concerns and TAS tooling concerns back into one desktop app unless there is a very strong reason.

**Track 2: GBA Core Bring-up**
1. Improve CPU, memory, MMIO, timers, interrupts, input, rendering, and related hardware behavior that materially pushes bootability forward.
2. Favor work that turns invisible scaffolding into visible behavior.
3. Keep deterministic checks and regression hooks where they meaningfully protect bring-up.

**Track 3: Multi-Device and Link Behavior**
1. Improve linked-session correctness once there is already enough visible behavior to justify the work.
2. Keep multi-console launch/view support scaling with console count, because the long-term target is an emulator lab rather than a single-console toy.

**Track 4: GC/Wii Expansion**
1. Bring up GC earliest pixels and boot paths once the best next GBA/core step is no longer obviously higher leverage.
2. Reuse proven boundaries and patterns where helpful, but do not force a 1:1 port shape.

**Track 5: Stabilization**
1. Add save states, TAS depth, public API hardening, audio refinement, and broader robustness work when the runtime is stable enough that these systems will not churn immediately underneath them.

Anti-stall rules for agents:
1. Treat these priorities as ranking signals, not hard blockers.
2. "Blocked" means there is a real missing seam, failing verification, or an architecture choice risky enough that guessing would likely cause churn. "There are still more polish tasks here" is not blocked.
3. If the current area only offers minor polish, switch to the next highest-leverage task in another track instead of continuing to sand the same surface.
4. Do not spend more than two consecutive sessions on the same narrow UX area unless the work is clearly unlocking a new owner-visible capability.
5. Every session log should say what larger capability the chosen task advances: usable launch path, GBA bootability, link behavior, GC bring-up, or stabilization.
6. Every early bring-up capability should still be exercisable from an app entry point, but app usability is a goal, not a pretext to avoid emulator work.
