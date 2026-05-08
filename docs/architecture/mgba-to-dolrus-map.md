# mGBA to Dolrus Map

Status: reference map.

## Audit summary

The current GBA section in [README.md](/c:/Projects/Dolrus/README.md#L248) is a strong starting skeleton for porting mGBA into Dolrus architecture rather than transliterating it. Most mGBA subsystems already have an obvious home in the proposed crate tree.

The recent README changes resolved most of the shared-ownership gaps that were making the original mapping fuzzy:

- `common-filesystem` now gives VFS/path/blob-backed IO a proper shared home.
- `common-crypto` now gives generic hashing and crypto helpers a proper shared home.
- `emulation-common-disc` now gives GC/Wii shared media/container code a proper home without distorting console-specific loaders.
- The Wii split is now clearer, which helps multi-device/session reasoning around GameCube, Wii, and GBA interactions.

The remaining important discipline is conceptual rather than structural: Dolrus should treat mGBA scripting as reference material, not as a target architecture. Dolrus wants state machines, orchestration, and runtime control surfaces rather than an embedded script-engine crate.

## mGBA subsystem mapping

| mGBA area | Best Dolrus home | Notes |
| --- | --- | --- |
| `src/arm/*` | `emulation-arm-core`, `emulation-arm-interpreter`, `emulation-arm-arm7tdmi`, `emulation-gba-cpu` | Clean fit. ISA/core stays shared, GBA quirks stay console-local. |
| `src/gba/gba.c`, `src/gba/core.c` | `emulation-gba-machine`, `emulation-gba-board` | Top-level lifecycle and board composition split naturally here. |
| `src/gba/bios.c`, `src/gba/hle-bios.*` | `emulation-gba-firmware` | Good dedicated home already exists. |
| `src/gba/dma.c` | `emulation-gba-dma` | Clean fit. |
| `src/gba/input.c` | `emulation-gba-input` | Clean fit. |
| `src/gba/io.c` | `emulation-gba-io` | Register definitions and dispatch already have explicit homes. |
| `src/gba/memory.c` | `emulation-gba-memory`, `emulation-gba-bus` | Memory map and timing/arbitration split is aligned with mGBA needs. |
| `src/gba/timer.c` | `emulation-gba-timers` | Clean fit. |
| `src/gba/audio.c` | `emulation-gba-audio` | The current README split is better than mGBA's monolith here. |
| `src/gba/video.c`, `src/gba/renderers/*` | `emulation-gba-ppu` and `runtime-rendering` | Hardware timing and register behavior stay in `emulation-gba-ppu`; presentation helpers stay above emulation. |
| `src/gba/sio.c`, `src/gba/sio/*` | `emulation-gba-serial`, `emulation-gba-link`, `emulation-interconnects-*` | Good separation between single-console controller state and cross-console link behavior. |
| `src/gba/cart/*` | `emulation-gba-cartridge-*` crates | One of the strongest parts of the proposed tree. |
| `src/gba/savedata.c` | `emulation-gba-cartridge-storage`, `emulation-gba-state` | Persistent media model vs snapshot format is a healthy split. |
| `src/gba/overrides.c` | `emulation-gba-loader` plus a future compatibility metadata crate | Save type and hardware overrides fit the loader, but large title databases should not stay buried in core emulation. |
| `src/gba/serialize.c` | `emulation-gba-state` | Clean fit. |
| `src/gba/cheats.c`, `src/gba/sharkport.c` | `runtime-debugger`, `app-cheats` | Correctly not part of base emulation. |
| `src/debugger/*`, `src/gba/debugger/*`, `src/arm/debugger/*` | `runtime-debugger` | Good fit. |
| `src/core/rewind.c`, `src/core/serialize.c` | `runtime-snapshot`, `runtime-serialization` | Good fit. |
| `src/core/lockstep.c`, `src/core/sync.c`, `src/core/thread.c` | `emulation-session-*`, `runtime-control` | Dolrus should lift multi-instance coordination above per-console core code. |
| `src/core/input.c` | `runtime-input`, `platform-input` | Good fit. |
| `src/core/config.c`, `src/core/directories.c` | `app-configuration` plus `common-filesystem` | Config schema stays app-level; path roots, VFS, and backing IO belong in shared filesystem support. |
| `src/core/interface.c`, `src/core/library.c` | `dolrus-api-*` plus a future library/catalog crate | API is covered; ROM library/catalog is not. |
| `src/core/log.c` | `common-logging` | Clean fit. |
| `src/core/cheats.c` | `runtime-debugger`, `app-cheats` | Good fit. |
| `src/core/scripting.c`, `src/script/*` | `runtime-tas`, `runtime-control`, `runtime-events` | Treat as reference material only. Port useful automation surfaces into Dolrus state-machine and orchestration concepts rather than introducing a script-engine crate. |
| `src/util/vfs.c` | `common-filesystem` | Clean fit with the updated README. |
| `src/util/configuration.c` | `app-configuration` plus `common-filesystem` | Split config schema from file backend. |
| `src/util/patch*.c` | `common-filesystem` or app-level media patching crate | File/container access belongs in shared filesystem support; user-facing patch policy can stay above emulation. |
| `src/util/{crc32,md5,sha1}.c` | `common-crypto` | Clean fit with the updated README. |
| `src/util/image.c`, `src/util/gui.c` | `platform-rendering`, `app-desktop`, tooling crates | Not core emulation. |
| `src/platform/*` | `platform-*`, `app-*`, tooling | Dolrus already intends this separation. |

## What is already strong

- The GBA hardware model is split along boundaries that match real porting work rather than source-file names.
- The cartridge/storage/peripheral decomposition is especially good for Dolrus goals such as Game Boy Player and strange accessory behavior.
- The session/interconnect layer is the right place to lift link behavior that mGBA historically keeps closer to core internals.
- Keeping debugger, TAS, rewind, and cheats above emulation is aligned with Dolrus ambitions.

## Recommended interpretation before porting starts

### 1. Keep automation in state-machine/runtime crates, not a scripting crate

Why:

- mGBA has a real scripting subsystem in `src/script/*` and `src/core/scripting.c`, but Dolrus does not need to inherit that product shape.
- Dolrus ambitions include TAS, automation, orchestration, and unusual multi-device workflows, which map more naturally to state machines, event routing, and orchestration surfaces.
- Pulling a script engine into the architecture would blur the line between reference behavior and target design.

Suggested responsibility:

- `runtime-tas` owns declarative rule/state-machine execution.
- `runtime-events` exposes observable hooks and trigger surfaces.
- `runtime-control` owns imperative control entry points used by TAS/state-machine systems.

### 2. Keep `common-filesystem`

Why it was the right addition:

- `mgba/src/util/vfs.c` and `src/core/directories.c` need a stable home.
- Dolphin mapping also needs blob readers, path policies, and file-backed virtual sources.
- This keeps file IO out of emulator crates that should only consume traits and handles.

Suggested responsibility:

- Virtual files.
- Path roots.
- Blob readers.
- Archive/file abstraction glue used by loaders and tooling.

### 3. Keep `common-crypto`

Why it was the right addition:

- mGBA utility hashes are generic.
- Dolphin `DiscIO` and Wii title work also need shared digests.
- These helpers should not live under Wii-only IOS crypto.

### 4. Keep `emulation-common-disc`

Why it was the right addition:

- Dolphin `DiscIO` contains a lot of GC/Wii shared container logic.
- The current tree now has a proper home for shared WIA/WBFS/CISO/blob/filesystem primitives.
- This avoids forcing shared media/container logic into either GameCube or Wii crates.

### 5. Keep Wii Broadway and Starlet ownership split explicitly

The README now correctly expresses the intended ownership:

- `emulation-wii-cpu` keeps Broadway integration.
- `emulation-wii-starlet` owns Starlet hardware execution state.
- `emulation-wii-ipc` owns the hardware mailbox/shared-memory/interrupt boundary.
- `emulation-wii-os-ios/ipc` remains the IOS-facing service layer above the lower-level IPC transport.

This makes Dolphin `Core/IOS/*` and Starlet-facing code much easier to place.

## Bottom line

Yes, the current skeleton is good enough to start mGBA porting in Dolrus style, especially for the GBA hardware path.

With the recent README changes, nearly every mGBA file already has an easy destination. The main remaining discipline is to resist porting mGBA scripting as architecture and instead map the useful pieces into Dolrus state-machine and orchestration systems.
