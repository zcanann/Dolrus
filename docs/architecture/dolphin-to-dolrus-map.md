# Dolphin to Dolrus Map

Status: reference map.

## Audit summary

The proposed GameCube and Wii tree in [README.md](/c:/Projects/Dolrus/README.md#L181) is broadly sane. Most Dolphin source areas already have a clear destination.

The recent README changes resolved the biggest shared-ownership problems:

- `emulation-common-disc` now provides the shared GC/Wii media/container layer.
- `common-filesystem` now provides the low-level filesystem/blob/VFS layer.
- `common-crypto` now provides shared digests and crypto primitives.
- `emulation-wii-cpu`, `emulation-wii-starlet`, and `emulation-wii-ipc` now make Wii ownership substantially clearer.

## Major mapping

| Dolphin area | Best Dolrus home | Notes |
| --- | --- | --- |
| `Source/Core/Core/Boot/*` | `emulation-gamecube-machine/boot`, `emulation-wii-machine/boot`, loader crates, OS crates | Boot orchestration should stay in machine layer, not loaders alone. |
| `Source/Core/Core/PowerPC/*` | `emulation-powerpc-core`, `emulation-powerpc-interpreter`, `emulation-powerpc-gekko`, `emulation-powerpc-broadway`, console CPU crates | Clean fit. |
| `Source/Core/Core/HW/DVD/*` | `emulation-gamecube-io/disc-interface`, `emulation-wii-loader`, `emulation-common-disc` | Hardware register behavior vs media parsing should stay separated. |
| `Source/Core/Core/HW/EXI/*` | `emulation-gamecube-io/external-interface`, peripheral crates, interconnect crates | Good fit, especially for memcards and GBA link devices. |
| `Source/Core/Core/HW/SI/*` | `emulation-gamecube-io/serial-interface`, `emulation-peripherals-gamepad`, GBA link crates | Good fit. |
| `Source/Core/Core/HW/GCMemcard/*` | `emulation-peripherals-memory-card` | Clean fit. |
| `Source/Core/Core/HW/DSP*/*` | `emulation-gamecube-dsp` | Good fit. |
| `Source/Core/Core/HW/WiimoteCommon/*` | `emulation-wii-io/bluetooth`, `emulation-wii-io/wiimote` | Good fit. |
| `Source/Core/Core/HW/WiimoteEmu/*` | `emulation-wii-io/wiimote` plus `platform-input` | Device model vs host input bridge should be split. |
| `Source/Core/Core/HW/WiimoteReal/*` | `platform-input`, `emulation-wii-io/bluetooth` | Host transport should stay out of emulation core. |
| `Source/Core/Core/HW/VideoInterface*`, `ProcessorInterface*`, `MemoryInterface*`, `AudioInterface*` | `emulation-gamecube-io/*` and Wii deltas in `emulation-wii-io/*` | Good fit. |
| `Source/Core/Core/IOS/*` | `emulation-wii-os-ios`, `emulation-wii-nand`, `emulation-wii-secrets`, `emulation-wii-loader`, `emulation-wii-ipc`, `emulation-wii-starlet` | The Wii split is now much clearer; transport, CPU ownership, and IOS service layers can be separated cleanly. |
| `Source/Core/DiscIO/*` | `emulation-common-disc` plus GC/Wii loader crates | The shared disc/media home now exists explicitly. |
| `Source/Core/VideoCommon/*` | `emulation-gamecube-gpu`, `emulation-wii-gpu`, `runtime-rendering` | Hardware emulation and host rendering are already separated well in principle. |
| `Source/Core/VideoBackends/*` | `platform-rendering` | Not core emulation. |
| `Source/Core/InputCommon/*` | `platform-input`, `runtime-input` | Good fit. |
| `Source/Core/AudioCommon/*` | `platform-audio` and console audio/interface crates | Good fit. |
| `Source/Core/Core/Debugger/*` | `runtime-debugger` | Good fit. |
| `Source/Core/Core/FifoPlayer/*` | `runtime-tracing`, tooling crates | Better as instrumentation than core hardware. |
| `Source/Core/Common/*` | `common-*` crates plus `common-filesystem` and `common-crypto` | Much cleaner now that those shared crates exist explicitly. |

## GC/Wii sanity check

### GameCube

The GameCube split is solid:

- board, machine, memory, CPU, GPU, IO, loader, IPL, and state all have clean boundaries
- EXI/SI/device-heavy work can be distributed without creating one giant `HW` crate
- Game Boy Advance link behavior has both a controller-side home and an interconnect-side home

### Wii

The Wii split is now in much better shape:

- `emulation-wii-cpu` owns Broadway integration
- `emulation-wii-starlet` owns Starlet execution concerns
- `emulation-wii-ipc` owns the lower-level hardware boundary between them
- `emulation-wii-os-ios` owns the IOS service layer above that transport

## Bottom line

If you pick up a Dolphin file today, most of the time you can already place it in the proposed Dolrus tree without much hesitation.

The recent tree changes make that statement much stronger for shared media/container code and Wii internals. At this point the remaining challenge is mostly disciplined implementation, not missing crate homes.
