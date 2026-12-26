# larp-club-sandwich

[LarpSandwich](https://git.gtahub.st/MochaMishu/LarpSandwich) with a few more layers on it. Same base, new launcher and menu, plus the stuff from my old fork and reflections that go way past what the console version does.

also features an extensive toolkit for LLM-assisted automated testing of graphical issues.

Only tested on one PC (RTX 5070 Ti, 1440p, DLSS with Ray Reconstruction). No release build yet, you build it yourself.

## What's different

**Menu**
- F10 is a plain Dear ImGui window now. Same settings, tabs and a filter box, works with mouse, keyboard or pad.
- F9 is a small FPS read-out, press again for the frame-time graph.
- Style tab: six themes (Vice is the default) plus imgui's own three, and you can change every colour, the rounding, opacity and font. Save keeps it in `imgui_style.ini`.
- Want the old menu back? `LARP_UI = legacy` in `env.ini`.

![the F10 menu](pictures/f10-menu.jpg)

**Reflections**
- Uses the hidden Ultra+ ray-tracing detail by default, so people in glass have faces and fingers and cars have shadows under them.
- Rough surfaces no longer go glossy/chrome with full-grid reflections.
- Glass reflections don't flicker in blocks anymore, and glass and water stay crisp.
- Things in reflections don't flash another colour for a frame (containers going rusty) or go dark for a moment every few seconds.
- Leaves in reflections don't flicker between sun and shade anymore.
- A lot more shows up in reflections: real trees and bushes instead of cards, grass, power lines, road paint, street clutter, and signals that show the right light.
- Trees, poles and buildings throw shadows in there too, with the gaps between the leaves.
- Sharper textures in reflections, and bumps and grooves on every surface.
- Light and shade in reflections match the street a lot closer: shadows under cars and people, darker corners, real clouds in the glass.
- Windows and cars you see in a reflection have reflections of their own.
- At night the reflections get the far street lamps, lit tower windows and the glow around lights.
- Settings in F10 for how much of each thing reflections show and how far out: people, cars, objects, trees, bushes, grass, buildings, and the overall range. 0.5x to 8x, changes right away.
- This part is still an alpha. It's close to what you see when you turn around, but not everywhere. See [Heads up](#heads-up).
- A specular filter from [Fidelity](https://git.gtahub.st/808squigg/Fidelity) that calms shimmer on small shiny things.

None of the big stuff above is really fixing a mistake. The console has to hold its frame rate, so the game takes shortcuts in reflections: flat cutouts for trees, no grass, hardly any shadows, simpler lighting. You barely notice from the couch and it saves a ton of frames. A good PC card has some room to spare, so this build swaps the shortcuts for the real thing and spends the frames on it.

Same spot, same settings, "before" is with the shortcuts:

Across the street in a glass door. The lawn is real grass now and the mural is sharp (cars and people differ, the game keeps running):

![a lawn and a mural reflected in a door, before and now](pictures/lawn-in-glass.jpg)

Trees and power lines in a shop window. The traffic light works now too:

![reflected trees, before and now](pictures/trees-in-glass.jpg)

Palms, with shadows on the building behind them:

![reflected palms, before and now](pictures/palms-in-glass.jpg)

These last ones were actual glitches, and they are gone. A mural across the street, reflected in a shop window (it's a gif, watch the little black dashes on the left):

![reflected mural, flickering before and still now](pictures/mural-flicker.gif)

Three shots from an older build, a split second apart. The blue container goes rusty and straight back:

![a reflected container turning rusty for a moment](pictures/container-flash.jpg)

Bare wood around a door. The white blotches are reflections that shouldn't be there:

![glossy blotches on wood before, plain wood now](pictures/glossy-wood.jpg)

**Sun shadows**
- With Ray Reconstruction off, ray-traced sun shadows keep a longer history so they don't sparkle.

**Brought over from other forks**
- Newer fixes from [Larp More Better](https://github.com/larp-more-better/larp-more-better) (up to 0.8.1), [Fidelity](https://git.gtahub.st/808squigg/Fidelity) (up to 1.7.2) and [Vodka](https://github.com/skuza-oss/vodka) (up to 0.9.0-rc.4). [CREDITS.md](CREDITS.md) says who made what.
- Picture fixes: the HUD smearing with frame generation, Ray Reconstruction dropping out for a frame at a hitch, ripples in headlight shadows, distant windows flickering at night, dark speckles on the road in headlights, the brightness jump when you take out the phone, small things next to you blinking out.
- Other fixes: DualSense triggers staying stiff, texture streaming when VRAM is tight, a driver crash on a shader's first use.
- All on by default. `env.example.ini` has switches to turn off the bigger ones.

**From my old fork**
- Lighting fix for flickering wet sand and similar.
- Minimap route and zoom fix.
- DualSense speed limiter on the triggers.
- Test-spot toolkit: save a spot (position, camera, time, weather) and jump back to it with `tele.cmd`. More under [Testing tools](#testing-tools).

**Launcher**

![the launcher](pictures/launcher.png)

- New one, `LarpClubSandwich.exe`. Pick a resolution, hit play. That's the whole thing.
- No presets or pages of settings. The game starts with the settings I play with, turned down a bit if your card isn't RTX or is short on VRAM.
- Want something different? Change it in F10 while playing and it sticks. The launcher tells you how many you changed and can put them all back.
- First start keeps your old settings as `settings.before-launcher.ini`.
- Matches the F10 theme you picked.
- Still reads `env.ini` next to it for your own switches. Copy `env.example.ini` to get started.

## Next to LMB 0.9.1

Same spots in [Larp More Better](https://github.com/larp-more-better/larp-more-better) 0.9.1, on its high end PC preset with DLSS at native, same as mine. It runs a lot faster than this build does, that's the trade. Cars and people differ, the game keeps running. I built its runtime from source to get my test spots in, so a release install could look a bit different.

Palms, trees and signals:

![reflected trees and palms, LMB 0.9.1 and this build](pictures/lmb-0.9.1/trees.jpg)

The lawn and the mural in the glass door:

![lawn and mural in a door, LMB 0.9.1 and this build](pictures/lmb-0.9.1/door.jpg)

The building across the street in a shop window:

![building across the street in a window, LMB 0.9.1 and this build](pictures/lmb-0.9.1/window.jpg)

Balconies and palms (a bus drove through mine):

![balconies in a window, LMB 0.9.1 and this build](pictures/lmb-0.9.1/balconies.jpg)

## Building

Needs Rust, the Windows SDK and MSVC build tools. From `source`:

```
set RUSTFLAGS=-C target-cpu=x86-64-v3
cargo build --release -p larp -p larp-launcher
```

Copy `target\release\larp.exe` and the folder `target\shader-replace` into `bin` (replace the old folder, the two belong together) and `target\release\LarpClubSandwich.exe` next to `bin` (or run `build-stable.ps1`, it does all of that), add the runtime DLLs from a LarpSandwich release, then start `LarpClubSandwich.exe`. It asks for your game folder the first time.

## Heads up

- The new reflections cost a lot of frames, about a third at native 1440p on my card (29 fps down to 20 in one spot, before frame generation). Turning down the rows under Detail in reflections in F10 gets a little back, a lower DLSS mode gets you a lot more.
- Known leftovers: far water shimmers, see-through ads on bus windows look off in reflections, and grass with the sun behind it comes out too dark.
- Reflections inside reflections need about 500 MB of VRAM at 1440p and 1.1 GB at 4K. They turn themselves off if that's too much for your card.
- AMD cards should get everything too, but I can't test that.
- Your character's body can go missing in glass when the camera is right behind his head.
- The imgui menu is new. If something in it acts up, switch back with `LARP_UI = legacy`.

## Testing tools

For people who change shaders or chase picture bugs. You don't need any of it to play. The switches go in `env.ini` like the others.

### Live controls

Set `LARP_LIVE_DIR = D:/some/folder`. The game then reads a few text files in that folder about three times a second, so you can change things while it runs.

| File | What it does |
|---|---|
| `dump` | Make this file (any content) and the game writes `drawn.txt`: every pipeline it ran in the next half second, with its stages, shader hashes and how often. This is where you get a shader's hash from. |
| `skip.txt` | Shader hashes (16 hex digits each). Any draw or dispatch that uses one is dropped. Empty the file and they are back. |
| `variant.txt` | The live shader swapper, see below. |
| `switch.txt` | `name number` lines for test switches in the code. So far: `rr_sun 0` / `rr_sun 1` (the raw sun shadow under Ray Reconstruction), `sun_dbg <n>` (test bits of the sun shadow alpha test, explained in `source/shaders/replace/sun_leaf_alpha.hlsli`), `rt_paint_end 0` (the flashing colours in reflections are back), `probe_budget <n>` (how many light probes get refreshed a frame, 640 without it, `0` for the game's own 256), `cell_sun <n>` (sun rays per light grid cell, what lights leaves in reflections, 16 without it, `1` for the game's own single ray and its flickering leaves), `smv_curve 0` (Ray Reconstruction takes every reflecting surface as flat again) `record 1` / `record 0` (starts and stops the pass recorder below), and one switch per part of the new reflections, all on without the file: `mirror` (reflections in reflections), `own_sky` (clouds), `own_light`, `two_struct` (plants near and far), `rough_lobe` (soft shine, by night), `air_lamps`, `city_glow`, `far_lamps`, `far_windows`, `lamp_walls`, `lamp_seconds`, `far_cards` and `car_shade`. `0` turns one off. |
| `set.txt` | `key choice` lines with the names from `settings.ini`, like `rt_dynamic_shadows off` or `bvh_quality ultra` (`default` for the game's own). Applied like a pick in F10, for this run only, nothing is saved. Only a change to the file counts, so what is in it at the start is not applied. |

What the game took is written back: `skip.applied`, `variant.applied`, `switch.applied`, and one line per result in `set.log` and `variant.log`.

### Live shader swapper

For rewriting how a shader is translated and comparing it with the original on the same scene, without restarting.

1. In the translator (`source/crates/larp-shader`), put your change behind `larp_shader::emit::live_variant()`. It is 0 for the normal translation and the number from `variant.txt` while a variant is made, so you can treat it as bits and keep a few versions side by side.
2. Build, and start the game with `LARP_LIVE_DIR` set.
3. Write `<shader hash> <number>` into `variant.txt` (no number means 1). Every pipeline with that shader switches to a second translation made with that number.
4. Empty the file and the original is back at once.

`variant.log` says for each variant whether it translated and how big it came out. A variant is made once and kept until the game closes, and it never touches the shader cache.

What it can't do yet:
- Nothing in this tree reads the number so far. Until you add your own check, the variant is the same shader as the original.
- It swaps translations only. The hand-written `.dxil` files in `bin\shader-replace\` are loaded once at the start and can't be flipped live. Compare those with `LARP_SHADER_REPLACE` and a restart (see below).
- Pixel shaders drawn through their quad mask variant are not swapped.

### Test spots

`LARP_DBG_TELE = 1` turns on saved spots: the player's place, the camera, the time of day and the weather, the same every time, for before and after shots. Game build 1.0.2.1 only.

From a command prompt, with the game in the world:

| Command | What it does |
|---|---|
| `tele save <spot>` | Saves where you are now (replaces a spot of that name). |
| `tele go <spot>` | Player, camera, time and weather of the spot. The camera is held there. |
| `tele goaim <spot>` | The same, but the game's own camera is turned to the view instead of held. Use this when you measure something that builds up over frames. |
| `tele cam off` / `cam on` | Gives the camera back / holds it where it is. |
| `tele time 23:00` / `time off` | Holds the time of day / lets it run. |
| `tele weather <id>` / `weather off` | Locks the weather / unlocks it. |
| `tele freeze on` / `off` | Stops the world (the picture is still drawn). |
| `tele freecam on` / `off` | Free camera. |
| `tele hide on` / `off` | The player is not drawn. |
| `tele wp` / `wp on` / `wp off` | Go to the map marker once / every time one is put down. |
| `tele idle on` / `off` | Lets the game's idle camera start again (it is kept away while the toolkit is on). |
| `tele list` | Shows the saved spots. |

Keys: F11 saves `spot-<n>`, F3 free camera, F4 waypoint travel, F5 hides the player, F6 stops the world, `[` and `]` step the time an hour (ten minutes with Shift). F6 is also the first-person key, so give the freeze its own, for example `LARP_DBG_TELE_FREEZE_KEY = 0x71` (F2). In the free camera: W A S D, Q / E down and up, the arrows look, Shift fast, Ctrl slow, `-` / `=` field of view, T brings the player to the camera.

`LARP_DBG_TELE_ON_LOAD = <spot>` goes to a spot as soon as the world runs (`LARP_DBG_TELE_ON_LOAD_AIM = 1` does it the `goaim` way). The spots are in `dbg-tele.txt` next to `tele.cmd`, one line each, and `LARP_DBG_TELE_FILE` names another file. The last answer is in `dbg-tele.status`. The rest of the switches are listed at the top of `source/crates/larp-hle/src/dbgtele.rs`.

### Switches read at the start

Each change of these is a restart.

| Switch | Use |
|---|---|
| `LARP_SHADER_REPLACE = <folder>` | Another folder of `.dxil` replacements instead of `bin\shader-replace\`, to compare two sets. `0` (or `off`, `none`) runs without replacements. |
| `LARP_SKIP_PIPELINES = <hash>,<hash>` | Drops every draw or dispatch that uses one of these shaders. The fixed form of `skip.txt`. |
| `LARP_SHADER_OPT = 0`, `LARP_SHADER_D2 = 0` | Turn off the translator's optimisation passes, to see whether one of them makes a difference. |
| `LARP_AUTO_START = 1` | Presses A on the pad until the world runs, for a boot nobody sits at. |
| `LARP_CARD_TIMES = 1` | Adds to the log's frame line where the graphics card's time went, summed by kind of work. |

### Frame capture and pass recorder

These need a diagnostics build: `cargo build --release -p larp --features diagnostics`. Only that build has the debug log lines too, for example `LARP_LOG = info,larp_gpu::rt=debug` (a plain build stops at info).

- `LARP_CAPTURE = <folder>`: press F7, or make a file named `now` in the folder, and the next frame is saved whole: the picture, `frame-<n>-ops.txt` with every draw, dispatch and copy, and every target the frame wrote. That is a few thousand files and the game stands still meanwhile. `LARP_CAPTURE_FRAMES = <n>` takes n frames in a row. `local-tools\measure\capdiff.py` then shows which targets change from frame to frame.
- `LARP_RECORD = <hash>,<hash>:c`: records everything the named shaders read and write (8 or 16 hex digits each, `:c` for the constants only, `:b` for constants and buffers, no textures). F8 starts and stops it (or `record 1` and `record 0` in `switch.txt`), it stops by itself after 40 GB (`LARP_RECORD_TOGGLE_GB`), and the records go to `record-toggle-<frame>\` in the capture folder (the data folder if there is none). `LARP_RECORD_CROP = x,y,w,h` (fractions of a texture) keeps a part of each texture only, and `LARP_RECORD_FIRST = <n>` is how many runs of a shader are recorded in full each frame (4 without it). Buffers are left out unless you set `LARP_RECORD_BUFFERS_KB = <n>`, the most to keep of each. `local-tools\measure\recdash.py` reads a record of the glass reflection resolve, `recbuf.py` lists the buffers in any record and hands you their numbers. This build runs at about 8 fps, so it's for looking at single frames, not for speed.

### Scripts in `local-tools`

My own scripts, as I use them. Each says how to call it in its first lines. The `.sh` ones other than `boot.sh` and `spot-boot.sh` have my folders written into them (`D:\larp-sw` for this build, `D:\larp-mb\test` for the measuring scripts and the results), so change those first. They want Git Bash, and Python 3 with `numpy` and `Pillow`.

| Script | What it does |
|---|---|
| `boot.sh` | Starts the game the way the launcher does, without the window. You can give it a file with extra switches and settings for that start only (`bvh_quality=high`), `DRY=1` only prints what it would start. It uses `tooldata\` with a copy of your settings and not your real saves, unless you say `DATA=user`. |
| `tele-boot.sh` | Unattended boot straight to a test spot. Waits until the spot is ready and leaves the game running. |
| `spot-boot.sh` | The same with the game's own camera, so things that build up over frames look like they do in play. Won't start while a game is open. `EXE=larp-test.exe` boots another build from `bin`. |
| `spotshots.sh` | One boot, then a screenshot and a flicker map at each spot you name. |
| `f9run.sh` | One boot to my reflection test spot and three flicker measurements of it. |
| `keys.ps1` | Brings the game's window to the front and plays key presses, clicks and wheel turns to it, for checking the menus. |
| `*.env` | Small sets of switches to hand to the boot scripts, one per thing I compared. |
| `measure\` | `winburst.py` records the game's window, `winstrip.py` lays the frames side by side and `winflick.py` measures their flicker with passing cars left out. `winflips.py` finds the rare ones in a long recording: something that changes for a moment and goes back. `flickmap.py`, `calmflick.py`, `outliers.py`, `grainwatch.py` and `speckle.py` measure flicker and grain on the screen. `skipsheet.py`, `setsheet.py` and `swsheet.py` step through `skip.txt`, `set.txt` or `switch.txt` and make a labelled sheet of the results. `wingrab.py` grabs the game's window even with something on top of it, `shot.ps1` the whole screen. `capdiff.py`, `recdash.py` and `recbuf.py` read a frame capture or a pass record. |
| `lodres\` | Read-only helpers for looking through the game's executable (how the reflection detail range was found). Needs `capstone`. The executable's path is at the top of `pe.py`, and the scripts name their own folder as `D:\larp-sw\local-tools\lodres`. |
| `rays\` | `rtlist.py` takes the ray tracing shaders out of the game's shader listing, `firstlane.py` checks them for the mistake that made glass reflections flicker. |

### Chasing a flicker

The short version of how the glass reflection flicker got found. In Git Bash, from this folder:

1. Save a spot where you see it with `tele save <spot>`, so every try looks at the same thing.
2. Boot to it: `local-tools/spot-boot.sh test <spot>`
3. Record a box around it for 8 seconds: `py -3 local-tools/measure/winburst.py a.npz 8 0 180 480 560`. The box is left, top, right, bottom in the picture `wingrab.py` takes.
4. Look at the frames first: `py -3 local-tools/measure/winstrip.py a.npz a.png 100 200 370 330` (a smaller box inside the recording). Single dots are noise. Whole blocks changing at once, about 8x4 pixels before upscaling, mean that pixels which run together on the card share something they shouldn't.
5. Get a number: `py -3 local-tools/measure/winflick.py a.npz -`. Do the same with another build and compare. The glass at my spot went from 56 pixels in 1000 over 4 levels to 0.
6. If it's something ray traced, make the shader listing (the first lines of `rays/rtlist.py` say how) and run `py -3 local-tools/rays/firstlane.py <folder>`. `NOT LISTED` is the mistake from the glass. New shaders after a game update need the same check.

If it only happens now and then, the steps above miss it, because step 5 averages over time. Record a small box for a minute or more and run `py -3 local-tools/measure/winflips.py a.npz a.png`: it lists every place that left its usual colour for a moment, with the time, and draws the biggest ones before, during and after. Cars driving by get listed too, so keep the road out of the box if you can. A steady rhythm is a good hint. The dark flashes came every 3.5 seconds, which is how long the game took to get round all its light probes.

To be sure of a cause, put it behind a switch (`live::switch` in the code) and flip it in `switch.txt` while the game runs. Same boot, same light, a minute each way, two or three rounds.

Everything below is LarpSandwich's own readme. Its launcher, presets and mods tab aren't in this build anymore (mods still load from the `mods` folders), the rest still counts.

---

# LarpSandwich

> **Early Beta:** Only tested on one Windows x64 NVIDIA RTX machine so far. Bug reports and feedback from other hardware setups are very welcome!

Windows x64 compatibility and translation runtime for Xbox Series (GDK) titles, built on [Larp More Better (`0.7.0-experimental`)](https://github.com/larp-more-better/larp-more-better/releases) with integrated community ray-tracing, shader, memory, audio, camera, and launcher/HUD improvements.

[Download for Windows x64](https://github.com/MishuMocha/LarpSandwich/releases/latest) | [Release notes](https://github.com/MishuMocha/LarpSandwich/releases) | [GPL-3.0 Source](https://github.com/MishuMocha/LarpSandwich) | [Credits and build lineage](https://github.com/MishuMocha/LarpSandwich/blob/main/CREDITS.md)

> **No proprietary title files or copyrighted game assets are included.** You must supply your own legally owned Xbox Series (GDK) title directory. All required runtime libraries (`SDL3`, D3D12 Agility SDK, VC++ runtime, NVIDIA DLSS / Streamline, AMD FSR, and Intel XeSS / XeSS FG) are already bundled in the release zip; only `nvngx_dlssnr.dll` (optional, if you want to try experimental DLSS 5) is separate.

---

## Who This Build Is For & Current Limitations

- **Who this is for:** Windows x64 players (primarily **NVIDIA RTX** GPUs from 6 GB to 16 GB+) looking for an [`LMB 0.7.0-experimental`](https://github.com/larp-more-better/larp-more-better/releases) (`e6c0b959`) build with community performance/visual patches, an in-game F9 overlay & F10 settings menu, native DLSS 5 controls, and 12 curated presets out of the box.
- **Testing caveat:** This build has **only been tested on a single Windows x64 NVIDIA RTX PC** so far. The binary uses a portable `x86-64-v3` target and the launcher auto-detects your monitor resolution, VRAM budget, and CPU thread count, but other hardware configurations have not been tested yet.
- **What it lacks / known limitations:**
  - **No AMD or Intel GPU testing:** FSR, Intel XeSS (SR + FG), and built-in MVFG are present in the launcher and runtime, but have **not** been tested on AMD or Intel hardware.
  - **Windows x64 only (`x86-64-v3` CPU required):** No Linux or Proton build is provided.
  - **Single portable binary:** No separate Zen 5 binary or built-in auto-updater.
  - **No game files or DLSS 5 (`nvngx_dlssnr.dll`) included:** You must provide your own legally owned Xbox Series (GDK) title folder (and `nvngx_dlssnr.dll` in `bin\dlss\` only if you enable experimental DLSS 5 Neural Rendering).
  - **Experimental features are off by default:** DLSS 5 Neural Rendering, Reflex 2 Frame Warp, and Experimental RT are opt-in and may cause visual artifacts or instability depending on drivers and hardware.

---

## First install

What you need:
- Your own legally owned Xbox Series (GDK) title directory
- Up-to-date GPU drivers ([NVIDIA](https://www.nvidia.com/drivers), [AMD](https://www.amd.com/en/support), or [Intel](https://www.intel.com/content/www/us/en/download-center/home.html))
- *(Optional)* `nvngx_dlssnr.dll` placed in `bin\dlss\` only if you want to test experimental DLSS 5 Neural Rendering

Steps:
1. Download and extract the release zip into a fresh folder — `SDL3`, D3D12 Agility SDK, VC++ runtime, NVIDIA DLSS / Streamline, AMD FSR, and Intel XeSS (SR + FG 2x–4x) are already bundled inside `bin\`. *(If you build from source via `git clone` per [CREDITS.md](CREDITS.md), obtain those redistributable runtime DLLs from their upstream SDKs listed in [`THIRD-PARTY.txt`](source/packaging/frontier-launcher/THIRD-PARTY.txt).)*
2. Open `LarpSandwich.exe` and go to **PERFORMANCE → Game Installation Folder → BROWSE** to select your legally owned Xbox Series (GDK) title directory (containing `MicrosoftGame.config` or `game_scarlett_master.exe`).
3. Pick a graphics preset on the **GRAPHICS** tab (for example **Optimized**, **Smooth 30+**, **8GB Quality**, or **6GB Survival** depending on your GPU) and click **PLAY**.

### In-game controls

- **F9**: Cycle the performance overlay (Compact → Detailed → Off) showing FPS, 1% lows, frame times, draw calls, and VRAM usage.
- **F10**: Open the in-game settings menu (including live DLSS 5 controls).
- **F6**: Toggle First-Person view (leaves **F7** free for Menyoo).
- **Ctrl+F12**: Save a local privacy-scrubbed bug report bundle (screenshot, location, latest save, configs, and logs).

---

## Upgrading from an older install or LMB v0.6.x / v0.7.0

- Extract into a fresh folder and copy over your `data\` saves and `game-dir.txt`.
- First launch compiles shaders into the `cache` folder automatically. If you had the old launcher, the shaders it built are used from where they are.
- Replacement `.dxil` shaders live in `bin\shader-replace\` (`shader_replace = auto`); all other shaders are translated natively.

---

## Features

### Launcher, HUD & Controls
- **Desktop Launcher (`LarpSandwich.exe`)**: Auto-detects monitor resolution, recommended VRAM card budget, and CPU thread count; syncs with `settings.ini`; includes offline shader precompilation and 12 graphics presets.
- **In-Game F9 & F10 Menus**: Performance overlay with FPS / 1% low / MAX FPS / VRAM pool breakdown on **F9**, plus live quick settings on **F10**.
- **Camera & Gameplay QoL**: Mouse-wheel sniper scope zoom without accidentally opening the phone, separate 1P/3P on-foot and vehicle FOV sliders, head-turn mouse smoothing (`LARP_MOUSE_SMOOTH=auto`), TrueKeys keyboard improvements, and live crowd/traffic scaling.

### Ray Tracing, Shaders & Upscaling
- **Ray Tracing & Shader Clarity**: Sharper DLSS Ray Reconstruction reflections, pixel-shader branch mip preservation (`LARP_QUAD_BRANCHES`), alpha-tested RT sun shadows with 4-ray supersampling above Low, cleaner night-time RT local shadows (`bin\shader-replace\`), and 14 optimized HLSL shader translations.
- **Native DLSS 5 Neural Rendering**: Experimental native NGX integration (`Off` or `Native`, working resolution, model preset, intensity, surface detail, local contrast, and skin detail) configurable in the launcher and live in **F10**.

### Memory, CPU & Frame Pacing
- **Runtime & VRAM Management**: Built on LMB `0.7.0-experimental` (`e6c0b959`) with native `insertq` SSE2 thunks, background VRAM trimming (`LARP_VRAM_TRIM`), OOM emergency reclaim & retry (`LARP_COMMIT_GIVE_BACK`), `ownedslab` / `placedrt` memory sharing, per-pool heap locking, adaptive DirectStorage staging headroom, recycled GPU timestamp queries, 32-shard RT prebuild caching, GPU-side UAV writes, automatic cutscene Frame Generation gating (`LARP_MOVIE_GATE`), and `libopus` / pure-Rust audio decoding.

---

## Graphics Presets

| Preset | Profile & Res | Upscaling & RR | Key Settings & Target |
|---|---|---|---|
| **Optimized** | Series X · Native Res | DLSS (L) Quality · RR On · DLSS 5 Off | Default GI/Lighting, High Refl/BVH/POM/SSS/Decals/WaterWaves/GrassShadows, Medium DirShadows/Volumetrics, Low Local/SoftShadows, Ultra Textures/Imposters, TreeTess Off, DoF/Vignette/MB Off |
| **Smooth 30+** | Series X · Native Res | DLSS (L) Balanced · RR On · DLSS 5 Off | Same tuned balance as **Optimized** with **Balanced** upscaling for higher baseline FPS |
| **PS5 Pro** | Series X · Native Res | DLSS Quality · RR On | Ultra BVH, High GI/Refl/Lighting/Volumetrics/Tess/Water/Particles/Mirrors/POM/SSS/Grass & Soft Shadows, Low Dir/Local/RTDir Shadows, Medium TexStreaming, TreeTess & PartShadows On, DoF/Vignette/MB Off |
| **8GB Quality** | Series S · 1920×1080 | DLSS (L) Quality · RR On · FG Off | Real 8 GB GPU target (`6800` MB card budget, `3584` MB stream budget, 75% crowds/traffic); High GI/Refl/Lighting/BVH/POM/SSS/Water/Mirrors, Medium DirShadows/Volumetrics/TexStreaming |
| **6GB Survival** | Series S · 1920×1080 | DLSS (L) Performance · RR On · FG Off | Sub-6 GB VRAM target (`5200` MB card budget, `2560` MB stream budget, 25% crowds/traffic, dry DSP reverb); Medium GI/Lighting/TexStreaming, Low RT/Shadows/Volumetrics, 0.25× Object/Grass LOD |
| **Potato** | Series S · Native Res | DLSS (L) Performance · RR Off · DLSS 5 Off | Max FPS & minimal footprint; Medium GI/Lighting, Low RT/Shadows/TexStreaming/POM/SSS/Volumetrics, 0.25× Object/Grass LOD, 50% crowds/traffic, dry DSP reverb |
| **Low** | Series S · Native Res | DLSS (L) Performance · RR On · DLSS 5 Off | Medium GI/Lighting/DirShadows/LocalShadows/TexStreaming, Low Refl/BVH/Volumetrics, POM/SSS Off, 0.5× Object/Grass LOD, dry DSP reverb |
| **Medium** | Series S · Native Res | DLSS (L) Balanced · RR On · DLSS 5 Off | Balanced Series S baseline; Medium across GI/Refl/Lighting/BVH/Shadows/Volumetrics/POM/SSS, High TexStreaming, TreeTess Off |
| **High** | Series X · Native Res | DLSS (L) Quality · RR On · DLSS 5 Off | Series X stock-plus; Default GI/Lighting/Shadows/Volumetrics, High Refl/BVH/POM/SSS/Decals/WaterWaves, Ultra Textures/Imposters, TreeTess Off |
| **Ultra** | Series X · Native Res | DLSS (L) Ultra Quality · RR On · DLSS 5 Off | High GI/Refl/Lighting/BVH/Dir & Local Shadows/POM/SSS/Tess/Particles/Mirrors, Ultra Textures/Imposters, 1.5× Object LOD, `LARP_TREES_ABOVE_RETAIL=1`, TreeTess Off |
| **Cinematic** | Series X · Native Res | DLSS (L) Ultra Quality · RR On · DLSS 5 Off | Max native fidelity; Ultra BVH/DirShadows/Textures/POM/SSS/Decals/Imposters/Tess/Particles/Grass & Soft Shadows, High GI/Refl/Lighting/LocalShadows/Mirrors, 1.5× Object/Grass LOD, `LARP_TREES_ABOVE_RETAIL=1` |
| **Custom** | User-defined | User-defined | Automatically selected whenever you tweak individual options on the **GRAPHICS** tab |

---

## Graphics and launcher notes

- **NVIDIA drivers**: Use a current driver; older drivers can cause crashes or DLSS / Frame Generation artifacts.
- **Frame Generation & Reflex 2 Frame Warp**: On the **UPSCALING & RR** tab, choose between **DLSS** (2x–6x, NVIDIA RTX with `streamline` or `larp` pacing), **Intel XeSS FG** (2x–4x with `bin\xess\libxess_fg.dll` + `libxell.dll`), **AMD FSR FG** (2x with `bin\fsr\`), or **MVFG** (built-in motion-vector FG up to 6x). Reflex 2 Frame Warp is experimental and off by default.
- **DLSS 5 Neural Rendering**: Experimental native NGX implementation (`Off` or `Native`), controlled in the **DLSS 5** launcher tab and live in **F10** (`nvngx_dlssnr.dll` required when enabled). Off by default.
- **Experimental RT**: Opt-in and off by default (`LARP_RT_EXPERIMENTAL`, `LARP_RT_GI_ULTRA`), because forcing unfinished title Ultra tiers can over-brighten interiors or cause artifacts.
- **Replacement shaders (`bin\shader-replace\`)**: `shader_replace = auto` loads `.dxil` replacements from `bin\shader-replace\` when present and translates all other shaders natively. Their HLSL source and build flags are in [`source/shaders/replace/`](source/shaders/replace/).

---

## Optional ReShade Presets (RealCam & Vice City Evolved)

Both custom shaders (`RealCam_Bodycam.fx` and `ViceCityEvolved.fx`) and their presets (`RealCam.ini` and `ViceCityEvolved.ini`) are available in [`reshade-presets/`](reshade-presets/) (and as `LarpSandwich-ReShade-Presets.zip` on the Releases page). Both shaders are 100% self-contained and only require standard `ReShade.fxh`.

1. Download and run the official **ReShade** installer from https://reshade.me, choose **DirectX 12**, and point it at `bin\larp.exe`.
2. Copy `reshade-presets\Shaders\*.fx` into `bin\reshade-shaders\Shaders\` and copy `RealCam.ini` / `ViceCityEvolved.ini` into `bin\`.
3. Launch via `LarpClubSandwich.exe`, press **Home** in-game to open ReShade, and select either **`RealCam.ini`** or **`ViceCityEvolved.ini`**.

---

## Mods

`larp.exe` loads native `.dll` / `.asi` mods at startup from `LarpSandwich\mods\`, `bin\mods\`, and `%LOCALAPPDATA%\larp\mods\`.

- Open the launcher's **MODS** tab and press **OPEN** to open (or create) the `mods` folder, drop your mod files in, then press **REFRESH**.
- Each installed mod has an **ENABLED / DISABLED** button. Disabling renames the file to `<name>.disabled`, so nothing is deleted. Close the game before toggling.
- **Load Mods → Off** starts the game with no mods (handy for checking whether a mod causes a crash).
- A `winmm.dll` proxy beside `bin\larp.exe` (for example MFG Unlocker) loads separately and is shown under **Proxy DLLs**.

---

## License and credits

LarpSandwich is licensed under **GPL-3.0-or-later**. Third-party runtime libraries retain their upstream notices (see [`THIRD-PARTY.txt`](source/packaging/frontier-launcher/THIRD-PARTY.txt)). Each binary release is published alongside equivalent access to the complete corresponding source for that build—including engine sources ([`source/`](source/)), shader replacements, and launcher sources ([`source/apps/launcher/`](source/apps/launcher/)). See [`LICENSE.txt`](LICENSE.txt) and [GPLv3 section 6](https://www.gnu.org/licenses/gpl-3.0.html#section6).

- **larp-frontier**, by CuddlyBlanket and contributors (`GPL-3.0-or-later`), provides the original Xbox Series (GDK) translation runtime, HLE layer, D3D12 translator, and native shader compiler. [`larp-frontier`](https://git.gtahub.st/cuddlyblanket/larp-frontier).
- **Larp More Better (LMB `0.7.0-experimental`, commit `e6c0b959`)** provides the direct source base for this build, including native `insertq` SSE2 thunks, background VRAM trimming (`LARP_VRAM_TRIM`), `E_OUTOFMEMORY` emergency reclaim and retry (`LARP_COMMIT_GIVE_BACK`), `ownedslab` / `placedrt` memory sharing, the DLSS reactive/transparency mask combiner, native DLSS 5 Neural Rendering (`LARP_DLSS_NR`), pause-menu settings & exit, achievements, AVX2+FMA convolution DSP, and `shader_tune_table.json`. [`larp-more-better`](https://github.com/larp-more-better/larp-more-better).
- **VODKA (`v0.7.6` – `v0.8.0`)**, by skuza-oss and contributors, provided recycled GPU timestamp query pools, live VRAM cleanup, fallback upscaler cleanup while Ray Reconstruction is active, per-pool heap locking / shared CB pool foundations, DLSS 5 on the finished picture (openNR design), the streetlamp / point-light shadow fix (by PandaChanMan), the sunlight black-square fix (adapted from frizzynero's Whiskey), the draw-record crash guard, fast-bcpack texture decode tables (Sergey Aksenov's fast-bcpack) and the rain fix integration.
- **LarpCeption** contributed live in-game DLSS 5 Neural Rendering menu controls, TrueKeys keyboard handling, and the WPF launcher & HUD foundation.
- **Kelvaroq (`0.3.1`)** provided 14 optimized HLSL shader passes (volumetrics, clouds, lighting, final composite), mesh early-output pruning, and background GPU memory cleanup.
- **Darner** provided GPU-side UAV write retention (`wcnoback`) and automatic Frame Generation gating during full-screen Bink video cutscenes (`LARP_MOVIE_GATE`).
- **Delusion (`2.0.0-rc.1`)** provided the 32-shard ray-tracing acceleration-structure prebuild cache (`rt::opt`) reducing multi-threaded lock contention.
- **bandaid (`0.0.1`)** provided native `libopus` audio decoding (`LARP_OPUS`, with pure-Rust `opus-pure` fallback), high Windows process QoS (`LARP_QOS`), and physical-core-first thread scheduling.
- **VIctory Suspect (`v1.0`)** provided adaptive DirectStorage staging buffer headroom (`128` MiB on 20+ GiB RAM systems, `64` MiB on 14+ GiB).
- **DarlingLucia (`v2.4.20`)** provided dry DSP audio reverb mode (`LARP_DSP_CONVOLVE=dry`), separate 1P/3P on-foot and vehicle FOV sliders, live crowd/traffic scaling, and the mouse-wheel sniper scope zoom fix.
- **Fidelity (808squigg)** provided the Raw Reflections bypass for sharper DLSS Ray Reconstruction, pixel-shader branch mip preservation (`LARP_QUAD_BRANCHES`), 25 RT sun & local-light shadow shaders (HLSL source in [`source/shaders/replace/`](source/shaders/replace/), compiled to `bin/shader-replace/`), Tree Quality v10, Ray Reconstruction guides from the main camera only with 32+ jitter positions, multi-threaded thin command lists (with VODKA / ReVictory), the RT local-light shadow tile rules, and the port of Foxhound's Ray Reconstruction work. [`Fidelity`](https://git.gtahub.st/808squigg/Fidelity).
- **Beer (Foxhound, `0.13`, `GPL-3.0-or-later`)**, by way of Fidelity, provided the Ray Reconstruction skin guide (with Beer's VRAM fix), water and glass layer guides, the water ray-number fix, moving-object reflection motion, specular motion vectors, the raw sun shadow for RR, full-grid RR reflections, and 8 water volumetric / underwater-mask shaders.
- **Amelo32 (`larp` fork, `GPL-3.0`)** brought over the RT local-light shadow tile rules (from Fidelity), the volumetric fog flicker fix (from LarpCity) and the RR guide depth-plane fix. [`Amelo32/larp`](https://github.com/Amelo32/larp).
- **KetcappDev** made the Larp Universal Rain Fix, built in as "Dynamic Weather / Rain Fix".
- **LarpCity (`larpcity/larp`)** provided the spatial audio fallback to stereo (#3179, #3794) and the volumetric fog table-word fix (#6436).

See [`CREDITS.md`](CREDITS.md) for third-party library notices and step-by-step instructions to build `larp.exe` and `LarpClubSandwich.exe` from source.
