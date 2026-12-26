//! (local) Paint on roads and walls in ray-traced reflections: crosswalks, lane lines, arrows, spray paint, dirt. Read in
//! build 1.0.2.1 (b99f876b).
//!
//! It is all in the title's ray-tracing structure, with a mask bit that reflections ask for, and rays hit it. But no such
//! material has a program that shades a hit; they get the one for what has none, which is a dark patch. And for the ones
//! with two layers the table names the texture of the upper one, wear, for where a ray goes through: the inside of each line.
//!
//! So these materials get a program: the one of `standard_tnt` (a texture, tinted by a palette) or, for two layers, of
//! `standard_tnt_pxm`, with the places of their own textures in it. The title's own two stay as they are; ours are made from
//! them when all of the title's are there ([`finish`]), and need five numbers in its list. Those come from materials that
//! have the very same programs under two numbers each.
//!
//! The third is for symbols on signs that are cut out of a colour ([`STENCILS`]): the walker on a crossing's sign, the
//! words of a ramp's. Their shape is the red of a texture of its own, by the second place on the texture, and the ray has to
//! ask that one too, which the reflection programs do for this number (`larp-shader/src/emit/by_hash/code.rs`). A model
//! that many share has one structure for all, without anything that lies on it, so there the walker was not even in it
//! ([`install`]).
//!
//! Stains and earth that lie on the ground are the same case with other places.
//!
//! Paint is blended in the street. A ray can only meet it or go through, so it meets it by chance, as often as its alpha says
//! ([`CHANCE`]); symbols that are cut out stay there or not, by half of their alpha.
//!
//! And the frosted glass of old street lanterns ([`PANE`]). It is see-through, which the title keeps out of its structure, so in
//! reflections the lantern was a bare bulb. In the street its light is the lamp's inside, that goes through the glass to all
//! sides. Only this glass goes in, by its colour and density ([`pane_stub`]): shop windows are of the same effect.
//!
//! Left as it is: some kinds with more layers are still dark.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use larp_gpu::pipeline::rewrite::{Rewrite, rewritten};

use super::materials::{FREE, Materials, NO_PROGRAM, PLACE, ROWS};
use super::read;

/// The build's number of programs, and the materials whose programs' numbers are used.
const PROGRAMS: u32 = 0x169;
const STANDARD_TNT: (u32, u16) = (0x1399_0FD3, 0x77);
const STANDARD_TNT_PXM: (u32, u16) = (0xF2AD_A943, 0x100);

/// A number that has the same programs as another: `(the one that stays, the one that is free then)`.
const SAME: [(u16, u16); 5] = [(0xA9, FREE[0]), (0xD2, FREE[1]), (0xF, FREE[2]), (0x86, FREE[3]), (0xEF, FREE[4])];

/// Two more: `(stays, free)` as above, and the number whose program goes to the free one, as only that one is among the four
/// bytes of [`super::materials`]' patch.
const MOVED: [(u16, u16, u16); 2] = [(0x1, 0x3A, FREE[5]), (0x1, 0x15, FREE[6])];

/// A program for paint: the material whose it is made from, the number it gets, and what is other in it for what the camera
/// sees well and for the rest. (A third, for the light of rooms, never meets paint.)
struct Program {
    from: (u32, u16),
    number: u16,
    words: [Rewrite; 2],
}

const PROGRAM: [Program; 7] = [
    // One layer. Its textures: gloss 1, colour 2, normal 3, tint mask 4, palette 5.
    Program {
        from: STANDARD_TNT,
        number: FREE[0],
        words: [
            Rewrite {
                hash: "3ad0a1c1e5f591d2",
                len: 89280,
                words: &[
                    (0x1db4, 0x3C00_0000, 0x3C00_0008), (0x1ddc, 0x8109_9008, 0x8109_9C08), (0x1de4, 0x0000_005C, 0x0000_006C),
                    (0x1dec, 0x0000_006C, 0x0000_0098), (0x1df0, 0x8108_901E, 0x8108_841E), (0x1e10, 0x8F09_851A, 0x8F09_851B),
                    (0x1e28, 0x8F28_8519, 0x8F28_851A), (0x1e2c, 0x8F29_851B, 0x8F29_8508), (0x1e30, 0x8F2F_8508, 0x8F2F_8519),
                    (0x1cac, 0x0235_150D, 0x0239_150D),
                ]
            },
            Rewrite {
                hash: "94ca5843379047d8",
                len: 91840,
                words: &[
                    (0x194c, 0xF428_0508, 0xF42C_0508), (0x1950, 0x1C00_0000, 0x1C00_0004), (0x1978, 0x810F_900E, 0x810F_9C0E),
                    (0x1984, 0xB78E_006C, 0xB78E_0098), (0x1994, 0x8F01_8516, 0x8F01_8518), (0x19b0, 0x8F2F_8514, 0x8F2F_8515),
                    (0x19b4, 0x8F20_8515, 0x8F20_8517), (0x19b8, 0x8F21_8517, 0x8F21_8514), (0x1844, 0x0235_1505, 0x0239_1505),
                ]
            },
        ],
    },
    // The lower of two layers: colour 2, tint mask 3, palette 8, normal 10; and the upper one's gloss, 9.
    Program {
        from: STANDARD_TNT_PXM,
        number: FREE[1],
        words: [
            Rewrite {
                hash: "b3d19bbfbe971a8b",
                len: 88512,
                words: &[
                    (0x1db0, 0xF428_060A, 0xD760_0008), (0x1db4, 0x3C00_0000, 0x0000_410D), (0x1db8, 0xD760_0008, 0xF420_0006),
                    (0x1dbc, 0x0000_410D, 0x0600_0000), (0x1dc0, 0xF420_0006, 0xBF8C_3F75), (0x1dc4, 0x0600_0000, 0x7E1A_2719),
                    (0x1dc8, 0xBF8C_3F75, 0x7E44_0280), (0x1dcc, 0x7E1A_2719, 0xF420_008A), (0x1dd0, 0x7E44_0280, 0x1000_0000),
                    (0x1dd4, 0xF420_008A, 0x8109_9808), (0x1dd8, 0x1000_0000, 0x810C_FF08), (0x1ddc, 0x8109_9408, 0x0000_0040),
                    (0x1de0, 0x810C_FF08, 0x8103_FF08), (0x1de4, 0x0000_005C, 0x0000_0098), (0x1de8, 0x8103_FF08, 0x8108_A81E),
                    (0x1dec, 0x0000_0074, 0xF42C_060A), (0x1df0, 0x8108_901E, 0x3C00_0008), (0x1e10, 0x8F09_851A, 0x8F09_851E),
                    (0x1e2c, 0x8F29_851B, 0x8F29_851F), (0x1cac, 0x0235_150D, 0x0239_150D),
                ]
            },
            Rewrite {
                hash: "fc311dcf2edb1fe9",
                len: 92352,
                words: &[
                    (0x194c, 0xF428_0508, 0xF42C_0508), (0x1950, 0x1C00_0000, 0x1C00_0008), (0x1978, 0x810F_940E, 0x810F_980E),
                    (0x1984, 0xB78E_0074, 0xB78E_0098), (0x1994, 0x8F01_8516, 0x8F01_851A), (0x19b8, 0x8F21_8517, 0x8F21_851B),
                    (0x1844, 0x0235_1505, 0x0239_1505),
                ],
            },
        ],
    },
    // A symbol cut out of a colour. Its textures: normal 1, colour 2, the one laid over the normal 3, the stencil 4 (only the
    // ray asks it), gloss 5, palette 6. The material has no light of its own, so that is 0.
    Program {
        from: STANDARD_TNT,
        number: FREE[2],
        words: [
            Rewrite {
                hash: "3ad0a1c1e5f591d2",
                len: 89280,
                words: &[
                    (0x1cac, 0x0235_150D, 0x0239_150D), (0x1db4, 0x3C00_0000, 0x3C00_0008), (0x1ddc, 0x8109_9008, 0xBEAE_0480),
                    (0x1de4, 0x0000_005C, 0x0000_00D0), (0x1dec, 0x0000_006C, 0x0000_0038), (0x1df0, 0x8108_901E, 0x8108_801E),
                    (0x1df4, 0xF428_0B0A, 0xBEAC_0480), (0x1df8, 0x1200_0000, 0xBF80_0000), (0x1e04, 0xF420_020A, 0xF424_020A),
                    (0x1e10, 0x8F09_851A, 0x8F27_8509), (0x1e14, 0xF420_00CA, 0x8F09_851B), (0x1e18, 0x0600_0000, 0xF420_00CA),
                    (0x1e1c, 0xF40C_0305, 0x0600_0000), (0x1e20, 0x1200_0000, 0xF40C_0305), (0x1e24, 0x8F27_8518, 0x1200_0000),
                    (0x1e28, 0x8F28_8519, 0x8F28_851A), (0x1e2c, 0x8F29_851B, 0x8F29_8508), (0x1e30, 0x8F2F_8508, 0x8F2F_8518),
                ],
            },
            Rewrite {
                hash: "94ca5843379047d8",
                len: 91840,
                words: &[
                    (0x1844, 0x0235_1505, 0x0239_1505), (0x194c, 0xF428_0508, 0xF42C_0508), (0x1978, 0x810F_900E, 0xBEAE_0480),
                    (0x1984, 0xB78E_006C, 0xB78E_0038), (0x1988, 0xF428_0B08, 0xBEAC_0480), (0x198c, 0x1E00_0000, 0xBF80_0000),
                    (0x1994, 0x8F01_8516, 0x8F01_8519), (0x19b0, 0x8F2F_8514, 0x8F2F_8515), (0x19b4, 0x8F20_8515, 0x8F20_8518),
                    (0x19b8, 0x8F21_8517, 0x8F21_8514),
                ],
            },
        ],
    },
    // A stain on the ground, one colour that no palette tints. Its textures: gloss 1, colour 2, normal 3. (Five of the sixteen
    // are tinted a little on the street.)
    Program {
        from: STANDARD_TNT,
        number: FREE[3],
        words: [
            Rewrite {
                hash: "3ad0a1c1e5f591d2",
                len: 89280,
                words: &[
                    (0x1cac, 0x0235_150D, 0x0239_150D), (0x1db4, 0x3C00_0000, 0x3C00_0008), (0x1ddc, 0x8109_9008, 0x8109_9C08),
                    (0x1de4, 0x0000_005C, 0x0000_006C), (0x1dec, 0x0000_006C, 0x0000_0098), (0x1df0, 0x8108_901E, 0x8108_841E),
                    (0x1e28, 0x8F28_8519, 0x8F28_8508), (0x1e2c, 0x8F29_851B, 0x8F29_8508), (0x1e30, 0x8F2F_8508, 0x8F2F_8519),
                    (0x24e0, 0xD54B_0029, 0x7E52_0280), (0x24e4, 0x23C8_0726, 0xBF80_0000),
                ],
            },
            Rewrite {
                hash: "94ca5843379047d8",
                len: 91840,
                words: &[
                    (0x1844, 0x0235_1505, 0x0239_1505), (0x194c, 0xF428_0508, 0xF42C_0508), (0x1950, 0x1C00_0000, 0x1C00_0004),
                    (0x1978, 0x810F_900E, 0x810F_9C0E), (0x1984, 0xB78E_006C, 0xB78E_0098), (0x1994, 0x8F01_8516, 0x8F01_8517),
                    (0x19b0, 0x8F2F_8514, 0x8F2F_8515), (0x19b4, 0x8F20_8515, 0x8F20_8514), (0x19b8, 0x8F21_8517, 0x8F21_8514),
                    (0x1fb0, 0xD54B_002F, 0x7E5E_0280), (0x1fb4, 0x23C8_1318, 0xBF80_0000),
                ],
            },
        ],
    },
    // Earth and mulch laid over the ground: gloss 2, colour 3, normal 4, tint mask 5, palette 6.
    Program {
        from: STANDARD_TNT,
        number: FREE[4],
        words: [
            Rewrite {
                hash: "3ad0a1c1e5f591d2",
                len: 89280,
                words: &[
                    (0x1cac, 0x0235_150D, 0x0239_150D), (0x1db4, 0x3C00_0000, 0x3C00_000C), (0x1ddc, 0x8109_9008, 0x8109_9408),
                    (0x1de4, 0x0000_005C, 0x0000_006C), (0x1dec, 0x0000_006C, 0x0000_00BC), (0x1df0, 0x8108_901E, 0x8108_881E),
                    (0x1e10, 0x8F09_851A, 0x8F09_851B), (0x1e28, 0x8F28_8519, 0x8F28_851A), (0x1e2c, 0x8F29_851B, 0x8F29_8508),
                    (0x1e30, 0x8F2F_8508, 0x8F2F_8519),
                ],
            },
            Rewrite {
                hash: "94ca5843379047d8",
                len: 91840,
                words: &[
                    (0x1844, 0x0235_1505, 0x0239_1505), (0x194c, 0xF428_0508, 0xF42C_0508), (0x1950, 0x1C00_0000, 0x1C00_0008),
                    (0x1978, 0x810F_900E, 0x810F_940E), (0x1984, 0xB78E_006C, 0xB78E_00BC), (0x1994, 0x8F01_8516, 0x8F01_8518),
                    (0x19b0, 0x8F2F_8514, 0x8F2F_8515), (0x19b4, 0x8F20_8515, 0x8F20_8517), (0x19b8, 0x8F21_8517, 0x8F21_8514),
                ],
            },
        ],
    },
    // Frosted glass of a lantern. Its textures: tint mask 1, palette 2, colour 4, gloss 5, normal 7. It is met as often as alpha a
    // says. v0 = clamp((a - 0.3) / 0.7) is the share of the front; the rest of the light goes through and comes out to all sides,
    // (1 - v0) / 4 pi of it. Colour times v0 / a (plain: v0, as nothing is by chance there). No light of its own.
    Program {
        from: STANDARD_TNT,
        number: FREE[5],
        words: [
            Rewrite {
                hash: "3ad0a1c1e5f591d2",
                len: 89280,
                words: &[
                    (0x1cac, 0x0235_150D, 0x0239_150D), (0x1d8c, 0xD760_001E, 0xD760_0022), (0x1db0, 0xF428_060A, 0xF42C_060A),
                    (0x1db4, 0x3C00_0000, 0x4400_0000), (0x1ddc, 0x8109_9008, 0xBEAE_0480), (0x1df4, 0xF428_0B0A, 0xBEAC_0480),
                    (0x1df8, 0x1200_0000, 0xBF80_0000), (0x1de4, 0x0000_005C, 0x0000_0080), (0x1dec, 0x0000_006C, 0x0000_0094),
                    (0x1df0, 0x8108_901E, 0x8108_9C22), (0x1e2c, 0x8F29_851B, 0x8F29_851D), (0x2854, 0xBE82_3C03, 0xBE82_037E),
                    (0x2858, 0xBF88_0021, 0xBE83_037E), (0x285c, 0xD510_803C, 0x065E_1EFF), (0x2860, 0x0002_5F2F, 0xBE99_999A),
                    (0x2864, 0x7E48_0280, 0xD507_802F), (0x2868, 0xBE86_037E, 0x0002_5EFF), (0x286c, 0x0E4C_78FF, 0x3FB6_DB6E),
                    (0x2870, 0x3E4C_CCCD, 0x0848_5EF2), (0x2874, 0xD503_8025, 0x0E48_48FF), (0x2878, 0x0002_793C, 0x3DAA_AAAB),
                    (0x287c, 0x7C22_4C80, 0x7E4A_032F), (0x2880, 0x2048_4CFF, 0x7E4C_0280), (0x2884, 0x38D1_B717, 0x2060_1EFF),
                    (0x2888, 0x0E4C_4B25, 0x38D1_B717), (0x288c, 0xBE88_03FF, 0x7E60_5530), (0x2890, 0x3DBB_208E, 0x0E5E_612F),
                    (0x2894, 0x7E48_5524, 0x0E26_5F13), (0x2898, 0xD54B_0026, 0x0E28_5F14), (0x289c, 0x03FC_1126, 0x0E2A_5F15),
                    (0x28a0, 0xBDC4_F9D9, 0xBF82_000F), (0x28a4, 0x0E48_4D24, 0xBF80_0000), (0x28a8, 0x7E48_4B24, 0xBF80_0000),
                    (0x28ac, 0x0E4C_48FF, 0xBF80_0000), (0x28b0, 0x3E80_0000, 0xBF80_0000), (0x28b4, 0x5A48_4924, 0xBF80_0000),
                    (0x28b8, 0x4040_0000, 0xBF80_0000), (0x28bc, 0x0E48_4926, 0xBF80_0000), (0x28c0, 0xBEFE_0306, 0xBF80_0000),
                    (0x28c4, 0xD503_8026, 0xBF80_0000), (0x28c8, 0x0801_E33C, 0xBF80_0000), (0x28cc, 0xD54B_0025, 0xBF80_0000),
                    (0x28d0, 0x03CA_4AFF, 0xBF80_0000), (0x28d4, 0xBF19_999A, 0xBF80_0000), (0x28d8, 0x0E4C_4CFF, 0xBF80_0000),
                    (0x28dc, 0x3F66_6666, 0xBF80_0000),
                ],
            },
            Rewrite {
                hash: "94ca5843379047d8",
                len: 91840,
                words: &[
                    (0x1844, 0x0235_1505, 0x0239_1505), (0x194c, 0xF428_0508, 0xF42C_0508), (0x1978, 0x810F_900E, 0xBEAE_0480),
                    (0x1988, 0xF428_0B08, 0xBEAC_0480), (0x198c, 0x1E00_0000, 0xBF80_0000), (0x1984, 0xB78E_006C, 0xB78E_0094),
                    (0x19b8, 0x8F21_8517, 0x8F21_8519), (0x239c, 0xBE80_3C01, 0xBE80_037E), (0x23a0, 0xBF88_0021, 0xBE81_037E),
                    (0x23a4, 0xD510_8029, 0x0652_1EFF), (0x23a8, 0x0002_6934, 0xBE99_999A), (0x23ac, 0x7E44_0280, 0xD507_8029),
                    (0x23b0, 0xBE82_037E, 0x0002_52FF), (0x23b4, 0x0E48_52FF, 0x3FB6_DB6E), (0x23b8, 0x3E4C_CCCD, 0x0844_52F2),
                    (0x23bc, 0xD503_8023, 0x0E44_44FF), (0x23c0, 0x0002_5329, 0x3DAA_AAAB), (0x23c4, 0x7C22_4880, 0x7E46_0329),
                    (0x23c8, 0x2044_48FF, 0x7E48_0280), (0x23cc, 0x38D1_B717, 0x0E26_5313), (0x23d0, 0x0E48_4723, 0x0E28_5314),
                    (0x23d4, 0xBE86_03FF, 0x0E2A_5315), (0x23d8, 0x3DBB_208E, 0x7E52_0280), (0x23dc, 0x7E44_5522, 0xBF82_0012),
                    (0x23e0, 0xD54B_0024, 0xBF80_0000), (0x23e4, 0x03FC_0D24, 0xBF80_0000), (0x23e8, 0xBDC4_F9D9, 0xBF80_0000),
                    (0x23ec, 0x0E44_4922, 0xBF80_0000), (0x23f0, 0x7E44_4B22, 0xBF80_0000), (0x23f4, 0x0E48_44FF, 0xBF80_0000),
                    (0x23f8, 0x3E80_0000, 0xBF80_0000), (0x23fc, 0x5A44_4522, 0xBF80_0000), (0x2400, 0x4040_0000, 0xBF80_0000),
                    (0x2404, 0x0E44_4524, 0xBF80_0000), (0x2408, 0xBEFE_0302, 0xBF80_0000), (0x240c, 0xD503_8024, 0xBF80_0000),
                    (0x2410, 0x0801_E329, 0xBF80_0000), (0x2414, 0xD54B_0023, 0xBF80_0000), (0x2418, 0x03CA_46FF, 0xBF80_0000),
                    (0x241c, 0xBF19_999A, 0xBF80_0000), (0x2420, 0x0E48_48FF, 0xBF80_0000), (0x2424, 0x3F66_6666, 0xBF80_0000),
                ],
            },
        ],
    },
    // The other bark laid over the seam of a plant's trunk: the textures of one layer. Its numbers are those of the trunk's own
    // material: +0x54 to +0x5c, and +0x74 for the normal.
    Program {
        from: STANDARD_TNT,
        number: FREE[6],
        words: [
            Rewrite {
                hash: "3ad0a1c1e5f591d2",
                len: 89280,
                words: &[
                    (0x1cac, 0x0235_150D, 0x0239_150D), (0x1db4, 0x3C00_0000, 0x3C00_0008), (0x1ddc, 0x8109_9008, 0x8109_9C08),
                    (0x1de4, 0x0000_005C, 0x0000_0074), (0x1dec, 0x0000_006C, 0x0000_0098), (0x1df0, 0x8108_901E, 0x8108_841E),
                    (0x1df8, 0x1200_0000, 0x1200_0038), (0x1e10, 0x8F09_851A, 0x8F09_851B), (0x1e28, 0x8F28_8519, 0x8F28_851A),
                    (0x1e2c, 0x8F29_851B, 0x8F29_8508), (0x1e30, 0x8F2F_8508, 0x8F2F_8519),
                ],
            },
            Rewrite {
                hash: "94ca5843379047d8",
                len: 91840,
                words: &[
                    (0x1844, 0x0235_1505, 0x0239_1505), (0x194c, 0xF428_0508, 0xF42C_0508), (0x1950, 0x1C00_0000, 0x1C00_0004),
                    (0x1978, 0x810F_900E, 0x810F_9C0E), (0x1984, 0xB78E_006C, 0xB78E_0098), (0x198c, 0x1E00_0000, 0x1E00_0038),
                    (0x1994, 0x8F01_8516, 0x8F01_8518), (0x19b0, 0x8F2F_8514, 0x8F2F_8515), (0x19b4, 0x8F20_8515, 0x8F20_8517),
                    (0x19b8, 0x8F21_8517, 0x8F21_8514),
                ],
            },
        ],
    },
];

/// The rows of paint, which have no program, by the places of their textures (from +8): with one layer, whatever its fourth
/// place says, and with two. The word at +8 of the latter names the upper layer's colour; and with the lower one's in it.
const ONE_LAYER: [u32; 2] = [0x0002_0403, 0x0005_0000];
const FOURTH: u32 = 0xFF00_0000;
const TWO_LAYERS: [u32; 2] = [0x000A_0508, 0x0006_0000];
const LOWER: u32 = 0x0001_0B03;
/// The rows of stains, and of earth.
const STAIN: [u32; 2] = [0x0002_0403, 0];
const EARTH: [u32; 2] = [0x0003_0504, 0x0006_0000];

/// The effect of frosted glass, and of much other see-through glass; and its places.
const PANE: u32 = 0x710B_2E3F;
const PANE_PLACES: [u32; 2] = [0x0108_0604, 0x0000_0200];

/// The two materials of cut-out symbols, by name, as one more of that kind has its textures in another order (0x3E93_3ACD,
/// which no model on the map was seen with) and others have these places and no stencil. Their places; and with the stencil's
/// in place of the first, which is what the ray asks.
const STENCILS: [u32; 2] = [0x9EED_D8DB, 0x6161_FC0C];
const STENCIL: [u32; 2] = [0x0001_0302, 0x0005_0000];
const CUT_OUT: u32 = 0x0001_0304;

/// The three materials of the other bark that is laid over the seam of a trunk that bends in the wind; the places are those of one
/// layer. (Four more are for trunks that do not. Theirs has its numbers 0x10 further on, and nothing gives them this program.)
const TRUNKS: [u32; 3] = [0x4949_4AE0, 0x3459_2F73, 0x6002_C3E1];

/// In a row's first word: a ray goes through where alpha is under a half; or by chance, which the rays' programs do for the
/// limit that this kind stands for (`larp-shader/src/emit/by_hash/code.rs`).
const THROUGH: u32 = 7 << 2;
const HALF: u32 = 1 << 2;
const CHANCE: u32 = 2 << 2;

/// A material's program in the title's list: its effect and which of its techniques.
type Entry = [u64; 2];
/// In an effect: its programs' objects; by technique, the number of its first pass in bits 15 to 23; and by pass, 0x18 bytes
/// each, the object's place at +5. Its size.
const OBJECTS: usize = 0xC60;
const TECHNIQUES: usize = 0xC68;
const PASSES: usize = 0xC70;
const EFFECT: usize = 0xD18;
/// A program's object: its pipeline, and its size.
const PIPELINE: usize = 0x120;
const OBJECT: usize = 0x160;

/// Whether the table is made, and the pipelines: the title's image once it is. Paint is given its programs after both.
static TABLE: AtomicUsize = AtomicUsize::new(0);
static PIPELINES: AtomicUsize = AtomicUsize::new(0);
static DONE: Mutex<bool> = Mutex::new(false);

/// Where the structure of a model that many share is made, of each of its parts: `cmp byte [rsp + 0x76], 0`, "it lies on
/// something", and a `jne` past it. rax and rcx are free there; the material is in rbp, and its first word is its effect.
const SHARED: (usize, [u8; 5]) = (0x0536_DEFC, [0x80, 0x7c, 0x24, 0x76, 0x00]);

/// The same where the structure of one plant that bends is made: `cmp byte [rsp + 0x6e], 0` and a `jne`. rax and rcx are free; the
/// material is in rsi.
const PLANT: (usize, [u8; 5]) = (0x0326_A25F, [0x80, 0x7c, 0x24, 0x6e, 0x00]);

/// There too, before the part is asked whether it goes in: `mov [rsp + 0x20], r8`. The material's draw bucket is in edx, r10 and
/// r11 are free.
const SHARED_BUCKET: (usize, [u8; 5]) = (0x0536_DED2, [0x4c, 0x89, 0x44, 0x24, 0x20]);
/// The title's [`PANE`] once its program is there; until then no glass goes in.
static PANE_EFFECT: AtomicUsize = AtomicUsize::new(0);

/// Before the title runs: cut-out symbols and lantern glass go into the structures of models that many share, and the bark over
/// the seam of a trunk into those and into a bending plant's own.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: a whole instruction that nothing jumps into; the stub leaves what the `jne` behind it asks, and two registers
    // that the call before it has left free.
    if let Err(e) = unsafe { larp_loader::call_stub(base + SHARED.0, &SHARED.1, &shared_stub(base + ROWS)) } {
        tracing::warn!("reflections: some signs have no symbol there: title+{:#x}: {e}", SHARED.0);
    }
    // SAFETY: as the first.
    if let Err(e) = unsafe { larp_loader::call_stub(base + PLANT.0, &PLANT.1, &plant_stub(base + ROWS)) } {
        tracing::warn!("reflections: some trunks have a hard seam there: title+{:#x}: {e}", PLANT.0);
    }
    // SAFETY: as above; the stub does what was there, with the return address in between.
    if let Err(e) = unsafe { larp_loader::call_stub(base + SHARED_BUCKET.0, &SHARED_BUCKET.1, &pane_stub(PANE_EFFECT.as_ptr() as usize)) } {
        tracing::warn!("reflections: old street lanterns have no glass there: title+{:#x}: {e}", SHARED_BUCKET.0);
    }
}

/// [`SHARED_BUCKET`]'s store; and edx says "cut out" (8) in place of "see-through" (2) for a material of the effect at `effect` with
/// the density (0.2, 0.15, 0.05) and (20, 40, 90) of a lantern's glass, of which it asks two numbers. For this one question only: the street
/// draws it as it did.
fn pane_stub(effect: usize) -> Vec<u8> {
    let mut c = vec![0x4c, 0x89, 0x44, 0x24, 0x28]; // mov [rsp + 0x28], r8
    c.extend([0x80, 0xfa, 0x02, 0x75, 0x40]); // cmp dl, 2; jne to the ret, as all below
    c.extend([0x49, 0xba]); // mov r10, effect
    c.extend((effect as u64).to_le_bytes());
    c.extend([0x4c, 0x8b, 0x5d, 0x00, 0x4d, 0x3b, 0x1a, 0x75, 0x2d]); // mov r11, [rbp]; cmp r11, [r10]; jne
    c.extend([0x4c, 0x8b, 0x55, 0x30, 0x4d, 0x85, 0xd2, 0x74, 0x24]); // mov r10, [rbp + 0x30]; test r10, r10; je
    c.extend([0x4d, 0x8b, 0x12, 0x4d, 0x85, 0xd2, 0x74, 0x1c]); // mov r10, [r10], its numbers; test r10, r10; je
    for (at, is, over) in [(0xD4u32, 40f32, 0x0F), (0xC4, 0.15, 0x02)] {
        c.extend([0x41, 0x81, 0xba]); // cmp dword [r10 + at], is; jne
        c.extend(at.to_le_bytes());
        c.extend(is.to_le_bytes());
        c.extend([0x75, over]);
    }
    c.extend([0xb2, 0x08, 0xc3]); // mov dl, 8; ret
    c
}

/// The question at [`SHARED`] and [`PLANT`], a `cmp` with a byte of the title's stack that says "it lies on something", which is
/// "no" for what has one of the programs `numbers` too. `rows` is how many rows there are, and behind it where they are;
/// `byte` is the byte's place on the title's stack, `material` loads the material's first word, its effect, into rcx.
fn lying_stub(rows: usize, byte: u8, material: &[u8], numbers: &[u16]) -> Vec<u8> {
    let mut c = vec![0x80, 0x7c, 0x24, byte + 8, 0x00]; // cmp byte [rsp + 8 + byte], 0
    let mut to_ret = vec![c.len() + 1];
    c.extend([0x74, 0]); // je to the ret
    c.extend(material); // mov rcx, [the material]
    c.extend([0x0f, 0xb7, 0x89]); // movzx ecx, word [rcx + the row's number]
    c.extend((PLACE as u32).to_le_bytes());
    c.extend([0x48, 0xb8]); // mov rax, rows
    c.extend((rows as u64).to_le_bytes());
    c.extend([0x3b, 0x08]); // cmp ecx, [rax]
    to_ret.push(c.len() + 1);
    c.extend([0x73, 0]); // jae to the ret, with "no" (0xffff is "no row"; none has the number of rows itself)
    c.extend([0x6b, 0xc9, 0x30]); // imul ecx, ecx, a row's size
    c.extend([0x48, 0x03, 0x48, 0x04]); // add rcx, [rax + 4]
    for (i, number) in numbers.iter().enumerate() {
        c.extend([0x81, 0x79, 0x04]); // cmp dword [rcx + 4], the number
        c.extend(u32::from(*number).to_le_bytes());
        if i + 1 < numbers.len() {
            to_ret.push(c.len() + 1);
            c.extend([0x74, 0]); // je to the ret
        }
    }
    for at in to_ret {
        c[at] = (c.len() - at - 1) as u8;
    }
    c.push(0xc3); // ret
    c
}

fn shared_stub(rows: usize) -> Vec<u8> {
    lying_stub(rows, 0x76, &[0x48, 0x8b, 0x4d, 0x00], &[FREE[2], FREE[6]]) // mov rcx, [rbp]
}

fn plant_stub(rows: usize) -> Vec<u8> {
    lying_stub(rows, 0x6e, &[0x48, 0x8b, 0x0e], &[FREE[6]]) // mov rcx, [rsi]
}

/// The title has made its table of materials.
///
/// # Safety
/// `base` is the title's image.
pub(super) unsafe fn made(base: usize) {
    TABLE.store(base, Relaxed);
    // SAFETY: as this function's.
    unsafe { finish() };
}

/// The title has made its pipelines, and waited for them.
pub(super) fn pipelines_made() {
    PIPELINES.store(1, Relaxed);
    // SAFETY: the image is known only when the table is there.
    unsafe { finish() };
}

/// # Safety
/// [`TABLE`] is the title's image, or 0.
unsafe fn finish() {
    let base = TABLE.load(Relaxed);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if *done || base == 0 || PIPELINES.load(Relaxed) == 0 || !super::materials::paint() {
        return;
    }
    *done = true;
    // SAFETY: the title's image, with its table and its pipelines made.
    match unsafe { give(base, |of, words| rewritten(of, words)) } {
        Ok(n) => tracing::info!("reflections: paint: {n} materials have a program for rays now"),
        Err(e) => tracing::warn!("reflections: paint on roads is dark there: {e}"),
    }
}

/// Makes the programs and gives them to the materials; how many there were. Changes nothing unless all of it can be done.
///
/// # Safety
/// `base` is the title's image, with its table and its pipelines made; `make` gives a pipeline for one of its own.
unsafe fn give(base: usize, make: impl Fn(usize, &Rewrite) -> Result<usize, String>) -> Result<usize, String> {
    // SAFETY: the title's own tables, by contract.
    let m = unsafe { Materials::of(base) }?;
    if m.programs != PROGRAMS {
        return Err(format!("{:#x} programs", m.programs));
    }
    m.check(&PROGRAM.map(|p| p.from))?;
    let entry = |number: u16| m.list + 16 * usize::from(number);
    // SAFETY: entries of the list, which has more than the largest of these numbers.
    unsafe {
        for (stays, free) in SAME {
            if objects(read(entry(stays), 0))?.1 != objects(read(entry(free), 0))?.1 {
                return Err(format!("the programs {stays:#x} and {free:#x} are not the same"));
            }
        }
        for (stays, free, _) in MOVED {
            if objects(read(entry(stays), 0))?.1 != objects(read(entry(free), 0))?.1 {
                return Err(format!("the programs {stays:#x} and {free:#x} are not the same"));
            }
        }
        let mut ours = Vec::new();
        for p in &PROGRAM {
            ours.push(copy(read(entry(p.from.1), 0), &p.words, &make)?);
        }

        for at in m.rows() {
            if let Some((stays, _)) = SAME.iter().find(|s| read::<u32>(at, 4) == u32::from(s.1)) {
                super::write(at, 4, u32::from(*stays));
            }
        }
        for (stays, free, moved) in MOVED {
            super::write(entry(free), 0, read::<Entry>(entry(moved), 0));
            for at in m.rows() {
                match read::<u32>(at, 4) {
                    is if is == u32::from(free) => super::write(at, 4, u32::from(stays)),
                    is if is == u32::from(moved) => super::write(at, 4, u32::from(free)),
                    _ => {}
                }
            }
        }
        for (p, new) in PROGRAM.iter().zip(ours) {
            super::write(entry(p.number), 0, new);
        }
        let stencils = STENCILS.map(|hash| m.row(hash));
        let pane = m.row(PANE);
        let trunks = TRUNKS.map(|hash| m.row(hash));
        let mut n = 0;
        for at in m.rows().filter(|&at| read::<u32>(at, 4) == NO_PROGRAM) {
            let program = match read::<[u32; 2]>(at, 8) {
                [places, more] if [places & !FOURTH, more] == ONE_LAYER && trunks.contains(&Some(at)) => &PROGRAM[6],
                [places, more] if [places & !FOURTH, more] == ONE_LAYER => &PROGRAM[0],
                [places, more] if [places & !FOURTH, more] == STAIN => &PROGRAM[3],
                [places, more] if [places & !FOURTH, more] == EARTH => &PROGRAM[4],
                TWO_LAYERS => {
                    super::write(at, 8, LOWER);
                    &PROGRAM[1]
                }
                STENCIL if stencils.contains(&Some(at)) => {
                    super::write(at, 8, CUT_OUT);
                    &PROGRAM[2]
                }
                PANE_PLACES if pane == Some(at) => {
                    PANE_EFFECT.store(m.effect(PANE).unwrap_or(0), Relaxed);
                    &PROGRAM[5]
                }
                _ => continue,
            };
            let limit = if program.number == PROGRAM[2].number { HALF } else { CHANCE };
            super::write(at, 0, read::<u32>(at, 0) & !THROUGH | limit);
            super::write(at, 4, u32::from(program.number));
            n += 1;
        }
        Ok(n)
    }
}

/// The places in an effect's list of the objects of a program, for what is seen well, the rest and the light of rooms; and
/// the objects.
///
/// # Safety
/// `entry` is one of the title's.
unsafe fn objects([effect, technique]: Entry) -> Result<([usize; 3], [usize; 3]), String> {
    let effect = effect as usize;
    if effect == 0 {
        return Err("a program without an effect".into());
    }
    // SAFETY: by contract.
    unsafe {
        let [list, techniques, passes] = [OBJECTS, TECHNIQUES, PASSES].map(|at| read::<usize>(effect, at));
        if [list, techniques, passes].contains(&0) {
            return Err("an effect without programs".into());
        }
        // (Its other bytes are not cleared by the title.)
        let of = read::<u32>(techniques, 4 * (technique as usize & 0xFF));
        if of >> 24 < 3 {
            return Err(format!("a program with {} passes", of >> 24));
        }
        let places = std::array::from_fn(|i| usize::from(read::<u8>(passes, 0x18 * ((of >> 15 & 0x1FF) as usize + i) + 5)));
        Ok((places, places.map(|i| read::<usize>(list, 8 * i))))
    }
}

/// `entry` with an effect of ours: the title's, but for the first two of its program's objects, which have other pipelines.
/// What it points to is left to the process, as the title never lets go of such an effect either.
///
/// # Safety
/// As [`objects`].
unsafe fn copy(entry: Entry, words: &[Rewrite; 2], make: impl Fn(usize, &Rewrite) -> Result<usize, String>) -> Result<Entry, String> {
    // SAFETY: by contract; sizes as the title has them, and all of ours are 16-byte aligned.
    unsafe {
        let (places, objects) = objects(entry)?;
        if objects.contains(&0) || places[0] == places[1] || places[1] == places[2] || places[0] == places[2] {
            return Err("a program without its objects".into());
        }
        let pipelines = [make(read(objects[0], PIPELINE), &words[0])?, make(read(objects[1], PIPELINE), &words[1])?];
        let list = again(read(entry[0] as usize, OBJECTS), 8 * (1 + places.into_iter().max().unwrap_or(0)));
        for i in 0..2 {
            let object = again(objects[i], OBJECT);
            ((object + PIPELINE) as *mut usize).write(pipelines[i]);
            ((list + 8 * places[i]) as *mut usize).write(object);
        }
        let effect = again(entry[0] as usize, EFFECT);
        ((effect + OBJECTS) as *mut usize).write(list);
        Ok([effect as u64, entry[1]])
    }
}

/// # Safety
/// `len` bytes at `at` can be read.
unsafe fn again(at: usize, len: usize) -> usize {
    let mut to = vec![0u128; len.div_ceil(16)].into_boxed_slice();
    // SAFETY: by contract, and as much room.
    unsafe { std::ptr::copy_nonoverlapping(at as *const u8, to.as_mut_ptr().cast(), len) };
    Box::leak(to).as_ptr() as usize
}

#[cfg(test)]
mod tests {
    use super::super::materials::tests::Title;
    use super::*;

    /// An effect of the title's with one technique, number 2, whose passes are the objects 1, 2 and 3 of its list.
    fn effect(objects: [usize; 3]) -> u64 {
        let list = Box::leak(Box::new([0, objects[0], objects[1], objects[2], 0xBAD]));
        let techniques = Box::leak(Box::new([0u32, 0, 3 << 24 | 1 << 15, 0]));
        let passes = Box::leak(Box::new([[0u8; 0x18]; 4]));
        for (i, p) in passes.iter_mut().enumerate() {
            p[5] = i as u8;
        }
        let effect = Box::leak(vec![0u64; EFFECT / 8].into_boxed_slice());
        effect[OBJECTS / 8] = list.as_ptr() as u64;
        effect[TECHNIQUES / 8] = techniques.as_ptr() as u64;
        effect[PASSES / 8] = passes.as_ptr() as u64;
        effect.as_ptr() as u64
    }

    fn object(pipeline: u64) -> usize {
        let object = Box::leak(Box::new([7u64; OBJECT / 8]));
        object[PIPELINE / 8] = pipeline;
        object.as_ptr() as usize
    }

    const OTHER: u32 = 0x1234;
    /// The materials of the test: the two programs' own; the four with the same ones; paint of one layer, of two, and three
    /// that are left alone; two more with the same programs; the cut-out symbols, and one that only has the same places.
    fn title() -> Title {
        let row = |program: u32| [0, program, 0, 0];
        let mut t = Title::new(
            &[
                (STANDARD_TNT.0, row(0x77)),
                (STANDARD_TNT_PXM.0, row(0x100)),
                (1, row(0xA9)),
                (2, row(0x157)),
                (3, row(0xD2)),
                (4, row(0x151)),
                (5, [0x8000_0001 | 3 << 2, NO_PROGRAM, ONE_LAYER[0], ONE_LAYER[1]]),
                (6, [0x201, NO_PROGRAM, TWO_LAYERS[0], TWO_LAYERS[1]]),
                (7, [0, NO_PROGRAM, ONE_LAYER[0] | 0x0700_0000, ONE_LAYER[1]]),
                (8, [1, OTHER, ONE_LAYER[0], ONE_LAYER[1]]),
                (9, [1, NO_PROGRAM, ONE_LAYER[0], 0x0006_0000]),
                (10, row(0xF)),
                (11, row(0xD9)),
                (STENCILS[0], [0x200, NO_PROGRAM, STENCIL[0], STENCIL[1]]),
                (STENCILS[1], [0x200, NO_PROGRAM, STENCIL[0], STENCIL[1]]),
                (12, [0x200, NO_PROGRAM, STENCIL[0], STENCIL[1]]),
                (13, [0x208, NO_PROGRAM, STAIN[0] | 0x0100_0000, STAIN[1]]),
                (14, [0x200, NO_PROGRAM, EARTH[0], EARTH[1]]),
                (15, row(0x15E)),
                (16, row(0x149)),
                (17, row(0x1)),
                (18, row(0x3A)),
                (19, row(0x154)),
                (PANE, [0x200, NO_PROGRAM, PANE_PLACES[0], PANE_PLACES[1]]),
                (20, [0x200, NO_PROGRAM, PANE_PLACES[0], PANE_PLACES[1]]),
                (21, row(0x15)),
                (22, row(0x156)),
                (TRUNKS[0], [0x4200, NO_PROGRAM, ONE_LAYER[0], ONE_LAYER[1]]),
                (TRUNKS[1], [0x4200, NO_PROGRAM, STAIN[0], STAIN[1]]),
            ],
            PROGRAMS as usize,
        );
        let same: [[usize; 3]; SAME.len()] = std::array::from_fn(|_| std::array::from_fn(|_| object(1)));
        for (i, (a, b)) in SAME.into_iter().enumerate() {
            t.list[usize::from(a)] = [effect(same[i]), 2];
            t.list[usize::from(b)] = [effect(same[i]), 2];
        }
        let one = [object(1), object(1), object(1)];
        t.list[0x1] = [effect(one), 2];
        t.list[0x3A] = [effect(one), 2];
        t.list[0x15] = [effect(one), 2];
        t.list[0x156] = [effect([object(40), object(41), object(42)]), 2];
        t.list[0x154] = [effect([object(30), object(31), object(32)]), 2];
        t.list[0x77] = [effect([object(10), object(11), object(12)]), 0xFF02];
        t.list[0x100] = [effect([object(20), object(21), object(22)]), 2];
        t
    }

    #[test]
    fn paint_gets_programs_of_its_own() {
        let mut t = title();
        // SAFETY: the data above has all that is read.
        let given = unsafe { give(t.base(), |of, _| Ok(of + 1000)) };
        assert_eq!(given, Ok(10));
        assert_eq!([2, 3, 4, 5].map(|i| t.row(i)[1]), [0xA9, 0xA9, 0xD2, 0xD2]);
        assert_eq!(t.row(6), [0x8000_0001 | CHANCE, 0x157, ONE_LAYER[0], ONE_LAYER[1]]);
        assert_eq!(t.row(7), [0x201 | CHANCE, 0x151, LOWER, TWO_LAYERS[1]]);
        assert_eq!(t.row(8), [CHANCE, 0x157, ONE_LAYER[0] | 0x0700_0000, ONE_LAYER[1]]);
        assert_eq!([t.row(9)[1], t.row(10)[1]], [OTHER, NO_PROGRAM]);
        assert_eq!([11, 12].map(|i| t.row(i)[1]), [0xF, 0xF]);
        assert_eq!([13, 14].map(|i| t.row(i)), [[0x200 | HALF, 0xD9, CUT_OUT, STENCIL[1]]; 2]);
        assert_eq!(t.row(15), [0x200, NO_PROGRAM, STENCIL[0], STENCIL[1]]);
        assert_eq!(t.row(16), [0x200 | CHANCE, 0x15E, STAIN[0] | 0x0100_0000, STAIN[1]]);
        assert_eq!(t.row(17), [0x200 | CHANCE, 0x149, EARTH[0], EARTH[1]]);
        assert_eq!([18, 19].map(|i| t.row(i)[1]), [0x86, 0xEF]);
        assert_eq!([20, 21, 22].map(|i| t.row(i)[1]), [0x1, 0x1, 0x3A]);
        assert_eq!(t.row(23), [0x200 | CHANCE, 0x154, PANE_PLACES[0], PANE_PLACES[1]]);
        assert_eq!(t.row(24), [0x200, NO_PROGRAM, PANE_PLACES[0], PANE_PLACES[1]]);
        assert_ne!(PANE_EFFECT.load(Relaxed), 0);
        // The bark over a seam has its own; one of that name with other places has what those get.
        assert_eq!([25, 26].map(|i| t.row(i)[1]), [0x1, 0x15]);
        assert_eq!(t.row(27), [0x4200 | CHANCE, 0x156, ONE_LAYER[0], ONE_LAYER[1]]);
        assert_eq!(t.row(28), [0x4200 | CHANCE, 0x15E, STAIN[0], STAIN[1]]);
        // The title's own are as they were, and ours are theirs but for two pipelines.
        let pipelines = |entry: Entry| {
            // SAFETY: made above.
            unsafe { objects(entry).unwrap().1.map(|o| (read::<u64>(o, PIPELINE), read::<u64>(o, 0))) }
        };
        let list = |i: usize| t.list[i];
        assert_eq!(pipelines(list(0x77)), [(10, 7), (11, 7), (12, 7)]);
        assert_eq!(pipelines(list(0x157)), [(1010, 7), (1011, 7), (12, 7)]);
        assert_eq!(pipelines(list(0xD9)), [(1010, 7), (1011, 7), (12, 7)]);
        assert_eq!(pipelines(list(0x100)), [(20, 7), (21, 7), (22, 7)]);
        assert_eq!(pipelines(list(0x151)), [(1020, 7), (1021, 7), (22, 7)]);
        assert_eq!(pipelines(list(0x3A)), [(30, 7), (31, 7), (32, 7)]);
        assert_eq!(pipelines(list(0x154)), [(1010, 7), (1011, 7), (12, 7)]);
        assert_eq!(pipelines(list(0x15)), [(40, 7), (41, 7), (42, 7)]);
        assert_eq!(pipelines(list(0x156)), [(1010, 7), (1011, 7), (12, 7)]);
    }

    #[test]
    fn nothing_changes_unless_all_of_it_can() {
        let mut other = title();
        other.list[0x157] = [effect([object(1), object(1), object(1)]), 2];
        let mut fewer = title();
        fewer.list.pop();
        for (mut t, fails) in [(title(), 21), (other, 0), (fewer, 0)] {
            let before = (t.rows.clone(), t.list.clone());
            // SAFETY: as above.
            let given = unsafe { give(t.base(), |of, _| if of == fails { Err("no".into()) } else { Ok(of) }) };
            assert!(given.is_err());
            assert_eq!((t.rows, t.list), before);
        }
    }

    #[test]
    fn structures_have_cut_out_symbols_and_the_bark_over_a_seam() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        let mut t = Title::new(&[(1, [0, 0xD9, 0, 0]), (2, [0, 0xDA, 0, 0]), (3, [0, 0x156, 0, 0]), (4, [0, 0x157, 0, 0])], 6);
        // Whether a part goes in, by its effect's row and whether it lies on something. (The rows are the other way round.)
        let mut ask = |code: Vec<u8>| {
            assert!(code.len() <= 0x50, "more than `call_stub` has room for");
            // SAFETY: a page of ours, left to the process.
            let f = unsafe {
                let f = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
                assert!(!f.is_null());
                std::ptr::copy_nonoverlapping(code.as_ptr(), f, code.len());
                f
            };
            [0u8, 1].map(|lies| {
                [5u16, 3, 2, 1, 0, 0xFFFF].map(|row| {
                    let mut effect = vec![0u16; 0x1000];
                    effect[PLACE / 2] = row;
                    let material = [effect.as_ptr()];
                    let is: u8;
                    // SAFETY: the stubs read the byte at rsp + 0x76 or 0x6e of their caller, the effect and the table above.
                    unsafe {
                        std::arch::asm!("push rbp", "push rsi", "sub rsp, 0x80", "mov byte ptr [rsp + 0x76], r8b", "mov byte ptr [rsp + 0x6e], r8b",
                            "mov rbp, r9", "mov rsi, r9", "call r10", "sete r11b", "add rsp, 0x80", "pop rsi", "pop rbp", in("r8b") lies,
                            in("r9") material.as_ptr(), in("r10") f, out("r11b") is, out("rax") _, out("rcx") _);
                    }
                    is != 0
                })
            })
        };
        let rows = t.base() + ROWS;
        // What does not lie on anything, whatever it is; of the rest only ours; and no row that is not there.
        assert_eq!(ask(shared_stub(rows)), [[true; 6], [false, true, false, true, false, false]]);
        assert_eq!(ask(plant_stub(rows)), [[true; 6], [false, false, false, true, false, false]]);
    }

    #[test]
    fn only_lantern_glass_goes_in_as_a_cut_out() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        let ours = Box::leak(Box::new(0usize));
        let code = pane_stub(ours as *const usize as usize);
        // SAFETY: a page of ours, left to the process.
        let f = unsafe {
            let f = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
            assert!(!f.is_null());
            std::ptr::copy_nonoverlapping(code.as_ptr(), f, code.len());
            f
        };
        let bucket = |effect: usize, numbers: Option<&[f32; 0x44]>, with: bool, is: u32| {
            let to = numbers.map_or(0, |n| n.as_ptr() as usize);
            let mut material = [0usize; 8];
            material[0] = effect;
            material[6] = if with { &raw const to as usize } else { 0 };
            let (mut edx, stored): (u32, usize);
            edx = is;
            // SAFETY: the stub reads the material and what it leads to, and writes the caller's [rsp + 0x20].
            unsafe {
                std::arch::asm!("push rbp", "sub rsp, 0x40", "mov rbp, r9", "call rax", "mov r9, [rsp + 0x20]", "add rsp, 0x40", "pop rbp",
                    inout("edx") edx, in("r8") 0x1234_5678_9ABCusize, inout("r9") material.as_ptr() as usize => stored, in("rax") f,
                    out("r10") _, out("r11") _);
            }
            assert_eq!(stored, 0x1234_5678_9ABC);
            edx
        };
        let mut glass = [0f32; 0x44];
        glass[0x30..0x37].copy_from_slice(&[0.2, 0.15, 0.05, 0.0, 20.0, 40.0, 90.0]);
        let mut other = glass;
        other[0x35] = 100.0;
        let mut third = glass;
        third[0x31] = 0.2;
        // Before the program is there, nothing.
        assert_eq!(bucket(0x5000, Some(&glass), true, 0x7f02), 0x7f02);
        // SAFETY: ours, and nothing else has it.
        unsafe { (ours as *mut usize).write_volatile(0x5000) };
        assert_eq!(bucket(0x5000, Some(&glass), true, 0x7f02), 0x7f08);
        assert_eq!([0x7f01, 0x7f04, 0x7f08].map(|b| bucket(0x5000, Some(&glass), true, b)), [0x7f01, 0x7f04, 0x7f08]);
        assert_eq!(bucket(0x5001, Some(&glass), true, 0x7f02), 0x7f02);
        assert_eq!([&other, &third].map(|n| bucket(0x5000, Some(n), true, 0x7f02)), [0x7f02; 2]);
        assert_eq!([bucket(0x5000, None, true, 0x7f02), bucket(0x5000, None, false, 0x7f02)], [0x7f02; 2]);
    }

    #[test]
    fn every_word_is_in_its_program() {
        for r in PROGRAM.iter().flat_map(|p| &p.words) {
            assert!(r.words.iter().all(|&(at, old, new)| at % 4 == 0 && at + 4 <= r.len && old != new), "{}", r.hash);
        }
    }
}
