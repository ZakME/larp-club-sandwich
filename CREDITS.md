# Credits and Build Lineage

## Upstream Foundation

- **[`larp-frontier`](https://git.gtahub.st/cuddlyblanket/larp-frontier)** by **CuddlyBlanket** (`GPL-3.0-or-later`): Original Xbox Series (GDK) translation layer, HLE runtime, D3D12 translator, and native shader compiler.
- **[`larp-more-better`](https://github.com/larp-more-better/larp-more-better)** (`v0.6.0` – `v0.7.0-experimental`, base commit `e6c0b959`): Core runtime upgrades including native SSE4a `insertq` SSE2 thunks, proactive background VRAM trimmer (`LARP_VRAM_TRIM`), `E_OUTOFMEMORY` emergency reclaim & retry (`LARP_COMMIT_GIVE_BACK`), shared buffer slabs & placed render targets (`ownedslab` / `placedrt`), DLSS reactive/transparency mask combiner, native DLSS 5 Neural Rendering (`LARP_DLSS_NR`), pause-menu Settings & Exit, offline achievements, per-shader tuning table (`bin/shader_tune_table.json`), and AVX2+FMA convolution DSP.

---

## Community Forks & Patches Integrated into LarpSandwich

| Source / Author | Area | Integrated Contributions |
|---|---|---|
| **Larp More Better (`v0.7.0-experimental`)** | Core Base (`e6c0b959`) | Native `insertq` SSE2 thunks, background VRAM trimmer (`LARP_VRAM_TRIM`), `E_OUTOFMEMORY` reclaim/retry, `ownedslab`/`placedrt`, DLSS mask combiner, native DLSS 5 NR, pause-menu settings & exit, offline achievements, `shader_tune_table.json` |
| **LarpCeption** | DLSS 5, HUD & Input | Live in-game DLSS 5 Neural Rendering F10 controls, Vice City performance HUD and menu base, TrueKeys keyboard handling, WPF launcher foundation |
| **VODKA (`v0.7.6` – `v0.8.0`)** | VRAM, Pacing & Fixes | Recycled GPU timestamp query pools (`query.rs`), live VRAM cleanup, freeing fallback upscaler allocations during RR, per-pool heap locking & shared CB pool foundations; DLSS 5 on the finished picture (openNR design); streetlamp / point-light shadow fix (`cube_arrays.rs`, by PandaChanMan); sunlight black-square fix (`SUN_TILE_PACK`, adapted from frizzynero's Whiskey); draw-record crash guard (`record_room.rs`); opt-in parachute guard; fast-bcpack texture decode tables (Sergey Aksenov's fast-bcpack, via VODKA); rain fix integration (based on KetcappDev's rain fix) |
| **Kelvaroq (`0.3.1`)** | Shaders & Submission | 14 hand-optimized HLSL shaders (volumetrics, clouds, lighting, final composite), mesh early-outputs pruning (`early_outputs.rs`), background GPU memory cleanup |
| **Darner** | Presentation & RAM | Keeps large GPU shader writes on-device (`wcnoback.rs`) instead of copying back to RAM, auto-pauses Frame Generation during full-screen Bink cutscenes (`LARP_MOVIE_GATE`) |
| **Delusion (`2.0.0-rc.1`)** | RT Cache | 32-shard ray-tracing acceleration-structure prebuild memo (`rt::opt`) reducing multi-threaded lock contention |
| **bandaid (`0.0.1`)** | Audio & CPU | Native `libopus` (`LARP_OPUS` / `LARP_NATIVE_OPUS`, with automatic pure-Rust `opus-pure` fallback when built without `clang-cl`), Windows high QoS (`LARP_QOS`), physical-core-first scheduling |
| **VIctory Suspect (`v1.0`)** | Streaming | Adaptive DirectStorage staging floor (`dstorage.rs`: 128 MiB on 20+ GiB RAM, 64 MiB on 14+ GiB) |
| **DarlingLucia (`v2.4.20`)** | Camera, Population & Audio | Dry DSP reverb mode (`LARP_DSP_CONVOLVE=dry`), custom 1P/3P on-foot & vehicle FOV sliders (`fov.rs`), live crowd/traffic density scaling (`population.rs`), mouse-wheel sniper scope zoom fix (`scopezoom.rs`) |
| **Fidelity (808squigg)** | RT Shadows, RR & Clarity | Raw Reflections bypass for DLSS Ray Reconstruction (`rr_raw.rs`), pixel-shader branch mip fix (`LARP_QUAD_BRANCHES`), 25 RT sun & local-light shadow shaders (HLSL source in `source/shaders/replace/`, compiled to `bin/shader-replace/`); Tree Quality v10 (`tree_quality.rs`); RR guides only from the main camera's G-buffer pass and 32+ jitter positions; multi-threaded thin command lists (with VODKA / ReVictory); RT local-light shadow tile rules; the port of Foxhound's RR work below |
| **Beer (Foxhound, `0.13`, via Fidelity)** | Ray Reconstruction & Water | Skin SSS guide (with Beer's VRAM fix), water and glass layer guides, water ray-number fix, moving-object reflection motion, specular motion vectors, raw sun shadow for RR, full-grid RR reflections (`rr_skin.rs`, `rr_layers.rs`, `rr_rays.rs`, `rr_objects.rs`, `rr_sun.rs`, `rrdecode.rs`); 8 water volumetric / underwater-mask shaders (`source/shaders/replace/`) |
| **Amelo32 (`larp` fork)** | Fixes | Brought over the RT local-light shadow tile rules (black squares, from Fidelity), the volumetric fog flicker fix (LarpCity #6436) and the RR guide depth-plane fix |
| **KetcappDev** | Weather | Larp Universal Rain Fix, built in as "Dynamic Weather / Rain Fix" (`rain.rs`) |
| **LarpCity (`larpcity/larp`)** | Audio & Shaders | Spatial audio fallback to stereo (#3179, #3794, `spatial_fallback.rs`), volumetric fog table-word fix (#6436), list-deferral A/B findings (#2837) |
| **LarpSandwich** | HUD, Fixes & Packaging | F9 performance overlay (`AVG fps` / `1% low` / `MAX fps`), F10 settings menu with live DLSS 5 controls and launcher sync, Ray Reconstruction guide-buffer stability fix, full-resolution RR reflections at every GI level, RR-only full-rate sun shadow shaders, `F6` First-Person hotkey (leaving `F7` free for Menyoo), head-turn mouse smoothing (`LARP_MOUSE_SMOOTH=auto`), universal hardware auto-detection, the Potato–Cinematic preset lineup with VRAM guidance, and portable `x86-64-v3` packaging |

---

## Third-Party Libraries

See [`LICENSE.txt`](LICENSE.txt) and [`source/packaging/frontier-launcher/THIRD-PARTY.txt`](source/packaging/frontier-launcher/THIRD-PARTY.txt) for license texts and notices (`libdeflate 1.27`, `opus 1.5.2`, `mimalloc`, `iced-x86`, `windows-rs`, `fontdue`, `opus-pure`).

---

## Reproducing the Build from Source

### Prerequisites (Windows x64)
- **Rust toolchain**: `1.98.1` (`x86_64-pc-windows-msvc`, pinned in [`source/rust-toolchain.toml`](source/rust-toolchain.toml))
- **Visual Studio 2022 Build Tools** (Desktop development with C++ / Windows SDK)
- **Windows SDK `dxc.exe`** (e.g. `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`)
- **LLVM (`clang-cl`) / CMake / Ninja** (optional for native C `libopus`; builds without `clang-cl` automatically use `opus-pure` and compile `third-party/libdeflate-1.27`)

### Standard Portable Release (`x86-64-v3`)

```powershell
Set-Location .\source
$env:DXC = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo build --release -p larp
Copy-Item -Force .\target\release\larp.exe ..\bin\larp.exe
Copy-Item -Force .\packaging\shader_tune_table.json ..\bin\shader_tune_table.json
```

> **Note:** For public GitHub Releases shared across different PCs, compile with `-C target-cpu=x86-64-v3` rather than `-C target-cpu=native` so the binary runs cleanly on both Intel and AMD CPUs.

### Launcher Stub (`LarpSandwich.exe`)

```powershell
Set-Location .\launcher\stub
cargo build --release
Copy-Item -Force .\target\release\LarpSandwich.exe ..\..\LarpSandwich.exe
```
