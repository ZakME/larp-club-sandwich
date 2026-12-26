# Replacement Shaders

Every `.dxil` shipped in `bin\shader-replace\` is built from the HLSL in this folder.

## What is here

25 RT sun- and local-light-shadow compute shaders from the **Fidelity** build (GPL-3.0-or-later),
plus the four headers they include:

| File | Purpose |
| --- | --- |
| `<hash>.compute.hlsl` | Replacement for the title program with that 16-hex-digit hash |
| `<hash>.compute.views` / `.interface` | Binding declarations shipped beside the matching `.dxil` |
| `view_heap_layout.hlsli` | Descriptor heap layout (null slot, view limit, shared slot) |
| `sun_leaf_alpha.hlsli` | Alpha-tested foliage for RT sun shadows |
| `sun_supersample.hlsli` | Sun shadow supersampling above Low: off in LarpSandwich (`LARP_SUN_SS_EXTRA` = 0; Fidelity used 3 extra rays, which left shadows faint and blurred in play) |
| `trace_shadow_rays.hlsli` | Shared shadow-ray tracing for local lights |

Ours, not Fidelity's: `f607780aa8e502d0` and `5f13c9550dc4ab39` (`CS_IrradianceCache_ShadowTrace`, with and without the
far structure) and their `cell_sun.hlsli`. 16 sun rays per light grid cell for the game's one, so leaves in reflections
stop flickering. They store a share of the light, which only programs translated with `larp-shader`'s `cell_sun.rs` read
right, so don't use these two with an older `larp.exe`.

Also ours: `0873f80dd84a3c5c` (`CS_RaytraceShadows_Mixed`), the sun ray of what reflections show. It looks through the
world near by (with the fix `sun` in `larp-hle`'s `rtultra/fixes.rs`; the game's own only saw people, vehicles and the far
city) and tests leaves, fences and nets by their alpha.

It also has `second_ray.hlsli`: what an office window or a car mirrors when it is itself seen in a mirror. On for windows
and cars; the F10 menu or `mirror 0`, `1` (windows and cars) or `2` (everything smooth) in the live folder's `switch.txt`
changes it. `crates/larp-gpu/src/mirror.rs` has the rest.

That pass runs as nine small programs (`.compute.split1` to `.split9`) and then its later parts (`.compute.after...`); the
plain `.compute.hlsl` and `.compute.after.hlsl` are the same work in two big ones. They ship as one set: together, and only with
the `larp.exe` built from the same source.

One rule for changes here: never pick a descriptor heap slot inside `&&`, `||`, `?:` or an `if` that depends on what a ray hit.
Use `select()` with real slots. The compiler makes a jump of the others, and the card can hang on it.

## Building

`apps/larp/build.rs` compiles every `<hash>.<stage>.hlsl` here into `target/shader-replace/`
(and the 2,097,152-slot descriptor heap variant into `target/shader-replace/heap-2097152/`)
with `dxc` from the newest installed Windows Kit, or the compiler named in `DXC`.

The exact flags for each compute shader are:

```
dxc -nologo -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug -Gis \
    -DLARP_DISABLE_RT_POSITION_TELEMETRY -DLARP_VIEW_HEAP_SIZE=<1000000u | 2097152u> \
    <hash>.compute.hlsl
```

(`-Gis` is dropped for shaders that use `min16` types; `-enable-16bit-types` is added when the first
line is `// larp-build: -enable-16bit-types`.)

With `LARP_SUN_SS_EXTRA` at 0 the 20 sun programs differ from Fidelity's binaries; add `-DLARP_SUN_SS_EXTRA=3u` to rebuild those.

**Verified (Fidelity's original, before that change):** with Windows Kit `10.0.26100.0` `dxc.exe` and the flags above, all 50 shipped files
(25 base + 25 `heap-2097152`) rebuild byte-for-byte identical to the binaries in `bin\shader-replace\`.

## Runtime

`shader_replace = auto` (the default) loads replacements from `bin\shader-replace\` when present;
`LARP_SHADER_REPLACE=<path>` names another folder. Every other title shader is translated natively
by `larp-shader` (`crates/larp-gpu/src/shader_replace.rs`).

To add your own override, drop `<16-hex-hash>.<compute|pixel|vertex|mesh>.hlsl` (plus optional
`.views` / `.interface`) here and rebuild, or point `LARP_SHADERS_DIR` at another directory.
