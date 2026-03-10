# Dolrus
Dolrus is a GameCube emulator written entirely in safe Rust for maximum performance.

Additionally, Dolrus was designed with automation and TASing in mind, for a cleaner integration

## Building Dolrus

Build dolphin with:

cmake -S . -B Build\vs2022-x64-rel -G "Visual Studio 17 2022" -A x64 -DMZ_FETCH_LIBS=OFF -DMZ_BZIP2=OFF -DMZ_LZMA=OFF -DMZ_ZSTD=OFF
cmake --build Build\vs2022-x64-rel --config Release -- /m

Testing should be done on Binary\x64\Release\DolphinNoGUI.exe

Build dolrus with:
WIP


## [WRITABLE] Architecture

dolphin-rs/
├── README.md                   # Overall architecture, Dolphin reference map, build instructions
├── common/                 # Shared: logging, config, disc handling (DiscIO equivalent), errors
│   ├── Cargo.toml
│   └── src/
├── hardware-emulation/                   # THE HEART: pure emulation logic (lib crate). No UI, no OS deps.
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs          # Re-exports everything
│       ├── system.rs       # Main GameCube/Wii struct + run loop + scheduler/timing
│       ├── bus.rs          # Memory bus + MMIO dispatch (routes to HW components)
│       ├── timing.rs       # Event queue, cycles, interrupts
│       └── hardware/       # ← Literal Hardware/ folder! Mirrors Dolphin's HW/ exactly in spirit
│           ├── mod.rs
│           ├── cpu/        # PowerPC (interpreter + JIT; Cranelift or custom)
│           ├── mod.rs
│           ├── interpreter.rs
│           ├── jit.rs
│           │   └── registers.rs
│           ├── gpu/        # Flipper/ Hollywood: command processor, FIFO, textures, etc. (VideoCommon equivalent)
│           ├── dsp/        # Audio DSP (HLE + LLE options)
│           ├── peripherals/ # Or flat files if small: exi.rs, si.rs, dvd.rs, ai.rs, vi.rs, pi.rs, etc.
│           └── memory.rs   # SRAM, ARAM, etc.
└── frontend/               # Binary crate(s) — UI, input, config, windowing (winit + egui or iced)
    ├── Cargo.toml
    ├── src/main.rs
    └── renderer/           # software/Wgpu/Vulkan/OpenGL abstractions (Not prioritized yet)
        └── Cargo.toml

## [READONLY] Coding Conventions
- Variable names must be coherent and specific. `i`, `idx`, and generic `index` are forbidden. Use names like `entity_index`, `range_index`, `scan_result_index`, etc. You are a systems programmer, not an academic.
- No unhandled `unwrap()`, panics, etc. On failure: return a `Result` or log via `log!` macros.
- Comments end with a period.
- Format with default Rust formatter (repo includes `.rustfmt.toml` which should be copied into any new crates).
- Prefer rustdoc/intellisense-friendly function comments where practical.
- Remove unused imports.
- Prefer single-responsibility principal. Do not inline structs that do not belong in the file. Make separate files for separate concerns. NEVER put implementations inside of mod.rs, lib.rs, etc. File names should indicate what the file does.
- NO POWERSHELL ALLOWED. Cross-platform solutions only. Favor Rust native where it makes sense, python otherwise. Even then, ideally just Rust.
