# Dolrus
Dolrus is a GameCube/Wii emulator written entirely in Rust for maximum performance, safety, and stability, with first-class support for GBAs, TASing, Wiimotes, robust save states etc.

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
|   |   |   |-- emulation-common-scheduler/                    # Event queues, clock domains, tick coordination, determinism hooks, timers, etc.
|   |   |   |-- emulation-common-serialization/                # Prost-facing helpers for core/device state, version tags, migration glue.
|   |   |   |-- emulation-common-loader/                       # Shared boot image / metadata abstractions, not console-specific parsing.
|   |   |   |-- emulation-common-peripherals/                  # Generic abstraction of peripherals for standardized use in higher layers.
|   |   |   |   |-- emulation-peripherals-common/              # Shared traits for device attachment, detachment, power states, and hot-swap events.
|   |   |   |   |-- emulation-peripherals-cartridge/           # GBA cartridge models, save data hooks.
|   |   |   |   |-- emulation-peripherals-memory-card/         # GC/Wii memcard models, save data hooks.
|   |   |   |   |-- emulation-peripherals-gamepad/             # Standard gamepad, input mapping abstractions.
|   |   |   |   `-- emulation-peripherals-link-cable/          # Gameboy advance link cable for multi-device cabling graphs.
|   |   |   `-- emulation-interconnects/                       # Generic abstraction of interconnects for standardized use in higher layers.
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
|   |   |-- gamecube/                                          # Gamecube console
|   |   |   |-- emulation-gamecube-machine/                    # Console lifecycle, scheduler, reset/boot orchestration, and clocking.
|   |       |   |-- emulation-gamecube-machine-clocking/       #
|   |       |   |-- emulation-gamecube-machine-boot/           #
|   |       |   |-- emulation-gamecube-machine-interrupts/     #
|   |       |   `-- emulation-gamecube-machine-model/          #
|   |   |   |-- emulation-gamecube-board/                      # Composition of chips/devices/buses that form the motherboard.
|   |   |   |-- emulation-gamecube-memory/                     # Bus, address map, MMIO routing, memory snapshots.
|   |   |   |   |-- emulation-gamecube-memory-aram/            # 
|   |   |   |   |-- emulation-gamecube-memory-bus/             # Central address map, RAM routing + MMIO dispatcher
|   |   |   |   |-- emulation-gamecube-memory-dram/            # 
|   |   |   |   `-- emulation-gamecube-memory-sram/            # 
|   |   |   |-- emulation-gamecube-cpu/                        # PPC decode/execute interpreter boundary.
|   |   |   |   `-- emulation-gamecube-cpu-interrupts/         # Exception routing from Flipper chips + PI IRQ controller. 
|   |   |   |-- emulation-gamecube-audio/                      # DSP core and ucode handling boundary, not to be confused with the audio interface.
|   |   |   |   `-- emulation-gamecube-audio-dsp/              # 
|   |   |   |-- emulation-gamecube-gpu/                        # Flipper graphics processing unit
|   |   |   |   |-- emulation-gamecube-gpu-fifo/               # 
|   |   |   |   |-- emulation-gamecube-gpu-command-processor/  # 
|   |   |   |   |-- emulation-gamecube-gpu-xf/                 # 
|   |   |   |   |-- emulation-gamecube-gpu-tev/                # 
|   |   |   |   |-- emulation-gamecube-gpu-efb/                # 
|   |   |   |   |-- emulation-gamecube-gpu-pe/                 # 
|   |   |   |   `-- emulation-gamecube-gpu-texture/            # 
|   |   |   |-- emulation-gamecube-io/                         #
|   |   |   |   |-- emulation-gamecube-io-audio-interface/     # Audio interface (ai) for audio output
|   |   |   |   |-- emulation-gamecube-io-disc-interface/      # Disc interface (di) to interface with the optical disc/DVD drive controller.
|   |   |   |   |-- emulation-gamecube-io-external-interface/  # External interface (exi) multi-channel bus for external peripherals (pads, memcards, gameboy advance link cable, etc.)
|   |   |   |   |-- emulation-gamecube-io-processor-interface/ # Processor interface (pi) for cpu/system control bridge.
|   |   |   |   |-- emulation-gamecube-io-memory-interface/    # Memory interface (mi) registers and logic.
|   |   |   |   |-- emulation-gamecube-io-serial-interface/    # Serial interface (si) for controller-port communication for the 4 controller ports.
|   |   |   |   `-- emulation-gamecube-io-video-interface/     # Video interface (vi) for video output.
|   |   |   |-- emulation-gamecube-loader/                     # Disc formats, filesystem view, apploader/boot metadata.
|   |   |   |-- emulation-gamecube-os/                         # Operating system
|   |   |   |   `-- emulation-gamecube-initial-program-loader  # Initial Program Loader (IPL) lightweight firmware/BIOS OS.
|   |   |   `-- emulation-gamecube-state/                      # Gamecube-specific savestate sections and migration glue.
|   |   |
|   |   |-- wii/                                               # Wii console, which can be considered an extension of the gamecube console, and may leverage gamecube internals.
|   |   |   |-- emulation-wii-machine/                         # Wii lifecycle as extension of GC machine shape.
|   |   |   |-- emulation-wii-board/                           # Hollywood-era motherboard assembly; composes/inherits GC-derived pieces.
|   |   |   |-- emulation-wii-gamecube-base/                   # Adapts/reuses GC baseline behaviors that Wii keeps.
|   |   |   |-- emulation-wii-cpu/                             # Broadway-facing integration over powerpc/*.
|   |   |   |   |-- emulation-wii-cpu-starlet/                 # Starlet processor.
|   |   |   |   `-- emulation-wii-cpu-ipc/                     # Inter-processor communication between Startlet and Broadway.
|   |   |   |-- emulation-wii-gpu/                             # Hollywood-specific graphics behavior and deltas from Flipper baseline.
|   |   |   |-- emulation-wii-storage/                         # 
|   |   |   |   |-- emulation-wii-io-nand/                     # Nand storage
|   |   |   |   `-- emulation-wii-io-otp/                      # One-time programmable memory
|   |   |   |   `-- emulation-wii-io-sd/                       # SD card memory
|   |   |   |-- emulation-wii-io/                              # 
|   |   |   |   |-- emulation-wii-io-core/                     # Wii-specific I/O composition.
|   |   |   |   |-- emulation-wii-io-bluetooth/                # Bluetooth transport, pairing, Wiimote link state.
|   |   |   |   |-- emulation-wii-io-wiimote/                  # Wiimote device model + extensions (Nunchuk, Classic, MotionPlus, etc.).
|   |   |   |   |-- emulation-wii-io-sd/                       # SD card and filesystem-facing hardware boundary.
|   |   |   |   `-- emulation-wii-io-usb/                      # USB host/device-facing boundary as needed later.
|   |   |   |-- emulation-wii-loader/                          # Disc/channel/title boot flows, title metadata, ticket/tmd parsing boundary.
|   |   |   |-- emulation-wii-memory/                          # Wii memory map extensions/replacements.
|   |   |   |-- emulation-wii-os/                              # Operating system
|   |   |   |   `-- emulation-wii-os-ios/                      # IOS operating system
|   |   |   |       |-- emulation-wii-os-ios-bluetooth/        # 
|   |   |   |       |-- emulation-wii-os-ios-core/             # 
|   |   |   |       |-- emulation-wii-os-ios-cryptography/     # Wii-specific cryptography formats.
|   |   |   |       |-- emulation-wii-os-ios-disc-interface/   # 
|   |   |   |       |-- emulation-wii-os-ios-embedded-system/  # Handles title metadata, tickets, title installation/launch permissions, signature checks, UID/ownership-style security decisions.
|   |   |   |       |-- emulation-wii-os-ios-filesystem/       # File system.
|   |   |   |       |-- emulation-wii-os-ios-ipc/              # Inter-processor communication between Startlet and Broadway.
|   |   |   |       |-- emulation-wii-os-ios-network/          # MIOS operating system for running Gamecube games
|   |   |   |       |-- emulation-wii-os-ios-mios/             # MIOS operating system for running Gamecube games
|   |   |   |       |-- emulation-wii-os-ios-sd-io/            # SD card i/o and related controller behavior.
|   |   |   |       |-- emulation-wii-os-ios-system-manager/   # Power/reset/front-panel style services and low-level console state transitions.
|   |   |   |       `-- emulation-wii-os-ios-usb/              # 
|   |   |   `-- emulation-wii-state/                           # Wii-specific savestate sections and migration glue.
|   |   |
|   |   `-- gba/                                               # Gameboy Advance console
|   |       |-- emulation-gba-audio/                           # PSG + Direct Sound + mixer + timer/DMA coupling boundary.
|   |       |   |-- emulation-gba-audio-psg/                   # Programmable Sound Generator: 4 tone channels (pulse, wave, noise).
|   |       |   |-- emulation-gba-audio-direct-sound/          # Direct Sound (DMA-based PCM channels A/B), FIFO management.
|   |       |   |-- emulation-gba-audio-mixer/            
|   |       |   `-- emulation-gba-audio-timing/                # Sample events / frame sequencer hooks.
|   |       |-- emulation-gba-board/                           # Composition of chips/devices/buses (e.g., ARM7TDMI + PPU + APU integration), motherboard topology, device attachment graph hooks.
|   |       |-- emulation-gba-bus/                             # Memory bus + MMIO routing + region decode.
|   |       |   |-- emulation-gba-bus-address-map/
|   |       |   |-- emulation-gba-bus-mmio/
|   |       |   `-- emulation-gba-bus-arbitration/             # Region access timing, ownership, stall rules.
|   |       |-- emulation-gba-cartridge/                       # Cartridge sub-device.
|   |       |   |-- emulation-gba-cartridge-bus/               # Game Pak electrical/protocol view.
|   |       |   |-- emulation-gba-cartridge-gpio/              # General Purpose I/O for cart sensors/actuators.
|   |       |   |   |-- emulation-gba-cartridge-gpio-real-time-clock/   # Real-Time Clock (ie as used by Pokemon Ruby/Sapphire).
|   |       |   |   |-- emulation-gba-cartridge-gpio-solar-sensor/      # Solar sensor (ie as used by Boktai series).
|   |       |   |   |-- emulation-gba-cartridge-gpio-tilt-sensor/       # Tilt sensor (ie as used by Yoshi's Universal Gravitation).
|   |       |   |   |-- emulation-gba-cartridge-gpio-gyro-sensor/       # Gyro sensor (ie as used by  WarioWare: Twisted!).
|   |       |   |   `-- emulation-gba-cartridge-gpio-rumble/            # Rumble motor (ie as used by Drill Dozer).
|   |       |   |-- emulation-gba-cartridge-memory/                # Cartridge physical memory.
|   |       |   |   `-- emulation-gba-cartridge-memory-rom/        # Cartridge ROM mapping (up to 32MB).
|   |       |   |-- emulation-gba-cartridge-storage/               # Cartridge storage.
|   |       |   |   |-- emulation-gba-cartridge--storage-eeprom/   # EEProm storage.
|   |       |   |   |-- emulation-gba-cartridge--storage-flash/    # Flash storage.
|   |       |   |   `-- emulation-gba-cartridge--storage-sram/     # SRam storage.
|   |       |   `-- emulation-gba-cartridge-detection/
|   |       |-- emulation-gba-cpu/                             # ARM7TDMI integration boundary (via arm-arm7tdmi/).
|   |       |-- emulation-gba-display/                         # Display Pixel Processing Unit - LCD controller, rendering pipeline, frame production (via common-scheduler/ for VBlank/HBlank timing).
|   |       |   `-- emulation-gba-display-registers/
|   |       |       |-- emulation-gba-display-backgrounds/     # 4 background layers, tile/affine/bitmap modes, scrolling/rotation/scaling.
|   |       |       |-- emulation-gba-display-objects/         # Sprite engine (up to 128 OBJs), OAM management, priority/blending.
|   |       |       |-- emulation-gba-display-blending/
|   |       |       |-- emulation-gba-display-framebuffer/
|   |       |       |-- emulation-gba-display-scanline/
|   |       |       |-- emulation-gba-display-timing/          # HBlank/VBlank/LY/STAT-like state machine.
|   |       |       `-- emulation-gba-display-windowing/
|   |       |-- emulation-gba-dma/
|   |       |   |-- emulation-gba-dma-controller/
|   |       |   |-- emulation-gba-dma-channel/
|   |       |   `-- emulation-gba-dma-triggers/                # HBlank/VBlank/audio FIFO/immediate/special.
|   |       |-- emulation-gba-firmware/                        # BIOS ROM behavior, SWI semantics, optional HLE BIOS surface.
|   |       |   `-- emulation-gba-firmware-bios-rom/
|   |       |-- emulation-gba-input/                           # Keypad state + key IRQ logic.
|   |       |-- emulation-gba-interrupts/                      # ARM7TDMI integration boundary (via arm-arm7tdmi/).
|   |       |-- emulation-gba-io/                              # Memory-mapped I/O registers, hardware control, abstracted via common-bus/MMIO traits.
|   |       |   |-- emulation-gba-io-keyinput/                 # Key input registers, interrupt-on-keypress.
|   |       |   |-- emulation-gba-io-serial/                   # Serial communication (SIO) modes (normal, multiplayer, UART, JOY BUS, general), link-cable hooks to interconnects-link-cable/.
|   |       |   |-- emulation-gba-io-gamepak/                  # Game Pak control (WAITCNT, prefetch buffer).
|   |       |   `-- emulation-gba-io-system/                   # System control (halt, stop, IRQ enable/wait, POSTFLG)
|   |       |-- emulation-gba-machine/                         # Top-level lifecycle, reset modes, boot sequencing, scheduler ownership.
|   |       |   |-- emulation-gba-machine-clocking/            # Master clock policy, frame/scanline cadence, CPU<->PPU<->APU stepping contracts.
|   |       |   |-- emulation-gba-machine-boot/                # BIOS boot, skip-bios path, post-boot register initialization.
|   |       |   `-- emulation-gba-machine-model/               # AGB/AGS/Game Boy Player-style model flags and feature toggles.
|   |       |-- emulation-gba-memory/                          # Bus composition (via common-bus/), address mapping, MMIO routing/dispatch, memory snapshots/introspection.
|   |       |   |-- emulation-gba-memory-bios/                 # 
|   |       |   |-- emulation-gba-memory-bus/                  # Central address map, RAM routing + MMIO dispatcher, waitstate control.
|   |       |   |-- emulation-gba-memory-ewram/                # External Work RAM (256KB).
|   |       |   |-- emulation-gba-memory-iwram/                # Internal Work RAM (32KB).
|   |       |   |-- emulation-gba-memory-vram/                 # Video RAM (96KB) for tiles, maps, bitmaps.
|   |       |   |-- emulation-gba-memory-palette/              # Palette RAM (1KB) for BG/OBJ colors.
|   |       |   `-- emulation-gba-memory-oam/                  # Object Attribute Memory (1KB) for sprite data..
|   |       |-- emulation-gba-serial/                          # SIO controller + mode implementations.
|   |       |   |-- emulation-gba-serial-controller/
|   |       |   |-- emulation-gba-serial-normal/
|   |       |   |-- emulation-gba-serial-multiplayer/
|   |       |   |-- emulation-gba-serial-uart/
|   |       |   |-- emulation-gba-serial-joybus/
|   |       |  `-- emulation-gba-serial-gpio/
|   |       |-- emulation-gba-state/                           # GBA-specific savestate sections (prost schemas via common-serialization/), migration adapters, includes cart/peripheral data for full-state capture.
|   |       |   `-- migrations/                                # Version-specific converters (e.g., v1-to-v2 state upgrades), cross-referenced with mGBA formats for validation.
|   |       |-- emulation-gba-timers/
|   |       |   |-- emulation-gba-timers-controller/
|   |       |   `-- emulation-gba-timers-cascade/
|   |       `-- emulation-gba-loader/ # Cartridge format parsing, metadata extraction (e.g., save type detection), boot vector handling, apploader stubs.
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
|   |   |-- testing-fixtures/                                  # ROMs, BIOS test inputs, controller scripts, synthetic traces.
|   |   |-- testing-determinism/                               # Replay, rollback, rewind, lockstep determinism checks.
|   |   |-- testing-compatibility/                             # 
|   |   |-- testing-hardware-timing/                           # Testing around hardware timing.
|   |   |-- testing-integration/                               # End-to-end console boot, save/load, TAS, GBA link scenarios.
|   |   |-- testing-fuzz/                                      # Fuzz testing for instability in interpreter, inputs, hardware emulation, whatever makes sense to test.
|   |   `-- testing-performance/
|   |
|   `-- experiments/                                           # AI/agent sandbox for prototypes, TAS experiments, Dolphin diff trials; migrate to main layers once validated.
|       |-- emulation/                                         # ..
|       |-- runtime/                                           # ..
|       `-- ...                                                # Expand as needed.
|
`-- docs/
    |-- architecture/
    |   |-- dependency-rules.md
    |   |-- dolphin-to-dolrus-map.md
    |   `-- ...
    `-- decisions/                                            # ADRs (one decision per file).
```

#### General Rules

The goal is not to be "Dolphin in Rust", nor "mgba in Rust". The goal is to transcend these.
- If it schedules work generically, it belongs in emulation-common-scheduler.
- If it defines how a specific console uses time, it belongs in that console’s machine layer.
- If it models a hardware block’s delays/cadence, it belongs in that hardware block.

### Milestone-oriented Rollout
Note: save-state migrations are banned until Phase 7 except for a trivial v0 -> v1 test harness. We stay on a single format until everything is stable.

**Phase 1: Foundations & CPU Core**  
1. Complete workspace + all `common/` and `emulation-common-*` crates (scheduler, bus, determinism contracts, serialization).  
2. PowerPC interpreter (Gekko + Broadway base) + memory bus + central MMIO dispatcher.  
3. GC machine skeleton (lifecycle, board, reset).  
**Testable success:** Headless binary boots to IPL splash; first 10 000 cycles produce identical logs to DolphinNoGUI (CI regression test).

**Phase 2: GameCube I/O & Boot**  
1. All Flipper MMIO blocks (SI/EXI/DI/PI/MI/VI/AI + memcard stub).  
2. Disc loader + apploader + basic peripherals (gamepad + memory card data model).  
3. Commercial GameCube games.  
**Testable success:** Real GC games (from `./games/`) reach title screen / main menu; basic inputs work; memcard read/write succeeds; logs still 100 % match Dolphin.

**Phase 3: Save States & Determinism**  
1. Prost-backed snapshot/restore for entire core + memory card data.  
2. Deterministic frame stepping + rewind harness.  
3. Runtime introspection (memory watches, register dumps).  
**Testable success:** Savestate round-trip (save → run N frames → load) produces bit-identical execution; TAS replay matches original frame-for-frame (CI determinism suite passes).

**Phase 4: GPU Pipeline & Video**  
1. Full graphics command path (FIFO → CP → XF → TEV → EFB/PE + texture decoder).  
2. Software renderer stub (or minimal platform-rendering backend).  
3. Frame production pipeline.  
**Testable success:** Games render visible output in headless mode; frame checksums / screenshot diffs match Dolphin for boot screens and first 60 seconds of play (pixel-accurate regression).

**Phase 5: TAS Framework**  
1. Input recording + playback.  
2. Branching TAS tree + rule-based state machine engine.  
3. Extreme TAS actions (hot-swap, power-cycle, unplug controller, etc.).  
**Testable success:** Record/play a TAS movie that reaches a known ending; branching works; rule nodes (e.g. “wait until memory X == Y”) execute correctly.

**Phase 6: Audio, GBA & Cross-Device Integration**  
1. DSP + audio interface + platform audio output.  
2. Full GBA core (CPU/memory/GPU/timers) + synchronized link-cable graph.  
3. Multi-device session orchestrator (GC+Wii+GBA in one process).  
**Testable success:** Sound plays cleanly; GBA games run linked to GC (e.g. Four Swords); combined save states capture both consoles; GBA appears in same window with zero lag.

**Phase 7: Wii Extensions & Production Readiness**  
1. Broadway/Starlet + IOS + NAND/OTP/SD + Wiimote/Bluetooth stack (reusing GC base).  
2. Public `dolrus-api` library + desktop/headless frontends.  
3. Cross-version migration harness + stability testing under rogue conditions.  
**Testable success:** Wii titles boot and play; embeddable in external tools; full TAS + save-state sharing works across version bumps; no crashes on invalid graphics/memory commands.
