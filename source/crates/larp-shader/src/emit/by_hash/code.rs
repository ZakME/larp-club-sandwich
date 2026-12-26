// The entries of `by_hash::CODE`: data only, read by the code there (which says what
// an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
{
// PS_PedTexturedCutOutTint_Zero's entry into its ordered section with no earlier wave to
// wait for: the stretch of the entries of its ten builds below, from the first read of
// s18 (+0x00) to the last read of the exiting wave's id (+0x88). The words are those of
// the title's code but the nine marked.
const POPS_NOTHING_TO_WAIT_FOR: &[u32] = &[
    0xBE81_0380, // +0x00 s_mov_b32 s1, 0 (s_bfe_u32 s1, s18, 28, 2 in the title's code: the packer)
    0xBF80_0000, // +0x04 s_nop 0 (the literal of the s_bfe_u32)
    0x7E18_0F0C, // +0x08 v_cvt_u32_f32 v12, v12
    0x7E1C_0F0E, // +0x0c v_cvt_u32_f32 v14, v14
    0xBE82_0381, // +0x10 s_mov_b32 s2, 1 (s_bfe_u32 s2, s18, 0, 10: the wave's own id)
    0xBF80_0000, // +0x14 s_nop 0
    0x7E16_0F0B, // +0x18 v_cvt_u32_f32 v11, v11
    0x8F01_8101, // +0x1c s_lshl_b32 s1, s1, 1
    0x3418_1886, // +0x20 v_lshlrev_b32 v12, 6, v12
    0x341C_1C8B, // +0x24 v_lshlrev_b32 v14, 11, v14
    0xBE85_0380, // +0x28 s_mov_b32 s5, 0 (s_bfe_u32 s5, s18, 16, 10: the newest overlapped wave's id)
    0xBF80_0000, // +0x2c s_nop 0
    0xBE84_0702, // +0x30 s_not_b32 s4, s2
    0xBE80_0380, // +0x34 s_mov_b32 s0, 0 (s_lshr_b32 s0, s18, 31: whether an earlier wave overlaps)
    0x8801_8101, // +0x38 s_or_b32 s1, s1, 1
    0x8105_0405, // +0x3c s_add_i32 s5, s5, s4
    0xD772_000B, // +0x40 v_or3_b32 v11, v12, v11, v14
    0x043A_170C, // +0x44
    0x7E08_0F04, // +0x48 v_cvt_u32_f32 v4, v4
    0xBF06_8000, // +0x4c s_cmp_eq_u32 s0, 0
    0xB981_1019, // +0x50 s_setreg_b32 hwreg(HW_REG_POPS_PACKER, 0, 3), s1
    0x8580_807E, // +0x54 s_cselect_b64 s[0:1], exec, 0
    0x8102_0481, // +0x58 s_add_i32 s2, 1, s4 (src_pops_exiting_wave_id for the 1)
    0x3418_1690, // +0x5c v_lshlrev_b32 v12, 16, v11
    0x3616_08FF, // +0x60 v_and_b32 v11, lit(0x0000ffff), v4
    0x0000_FFFF, // +0x64
    0xBF08_0502, // +0x68 s_cmp_gt_u32 s2, s5
    0x8582_807E, // +0x6c s_cselect_b64 s[2:3], exec, 0
    0xD76F_0004, // +0x70 v_lshl_or_b32 v4, v11, 4, 15
    0x023D_090B, // +0x74
    0x8880_0200, // +0x78 s_or_b64 s[0:1], s[0:1], s[2:3]
    0x87EA_007E, // +0x7c s_and_b64 vcc, exec, s[0:1]
    0xBF87_0004, // +0x80 s_cbranch_vccnz to +0x94 (past the wait)
    0xBF8E_FFFF, // +0x84 s_sleep 0xffff
    0x8100_0481, // +0x88 s_add_i32 s0, 1, s4 (src_pops_exiting_wave_id for the 1)
];
// An instance's record (what the shaders read of a thing: 68 bytes of transform, tint and so on) is a number in its
// ID. It was 13 bits, 10 to 22, so 8,191 things in all; `larp-hle`'s `rtultra/records.rs`
// makes it 14 and moves the flag that was bit 23 to bit 23 of the instance's other 24 bits,
// its contribution, which the title leaves 0. Here is every instruction that takes one of
// them apart: the record's `v_bfe_u32` (two are `s_bfe_u32`) with 14 for 13, and where a
// contribution went on with all its 24 bits (`v_and_b32 .., 0xffffff`), its own 14. The
// programs that test the flag read the contribution for the ID there (`sites/table`, "the
// flag"). Found in all 26,503 programs of the title: no other takes 13 bits from 10 up.
const RECORD_BITS: &[(usize, u64, &[(usize, u32)])] = include!("record_bits.rs");
const ROWS: &[Code] = &[
    // CS_RayMiss (06bb6e728c7c99bf and the small b7953a05b189dfc1), the sky where a reflection meets nothing, multiplies the camera's
    // sky by the constants' +0x71c: 1 by day, 4.8 at 22:30. The street's sky has no such factor. Glass takes 1 (0x684: only where the
    // rays are the reflections', s6 = 1; the light probes keep the title's number). What the sky lacked besides is the city's own
    // light in the air, which the reflections' sun ray pass adds (`shaders/replace/air_city.hlsli`).
    Code {
        len: 23104,
        fnv: 0x4567_2417_1404_4eb8,
        from: 0x684,
        to: 0x6b8,
        every_host: true,
        words: &[
            0xBF07_8206, // s_cmp_lg_u32 s6, 2
            0xBF85_0005, // s_cbranch_scc1 +0x6a0
            0xF408_0302, 0xFA00_1020, // s_load_dwordx4 s[12:15], s[4:5], 0x1020
            0xF420_0086, 0xFA00_030C, // s_buffer_load_dword s2, s[12:15], 0x30c (the s_waitcnt ahead of it is gone: nothing here waits)
            0xBF82_0006, // s_branch +0x6b8
            0xF408_0302, 0xFA00_0320, // s_load_dwordx4 s[12:15], s[4:5], 0x320
            0xF420_0086, 0xFA00_071C, // s_buffer_load_dword s2, s[12:15], 0x71c
            0xBF06_8106, // s_cmp_eq_u32 s6, 1
            0x8502_02F2, // s_cselect_b32 s2, 1.0, s2
        ],
    },
    // CS_DeferredFallbacksAlpha_SkyProbe (b7953a05b189dfc1): the same number for glass whose pixel got no ray.
    Code { len: 16064, fnv: 0x1ab7_edd3_93fe_aa76, from: 0xf38, to: 0xf40, words: &[0xBEDC_03F2, 0xBF80_0000], every_host: true }, // s_mov_b32 s92, 1.0 (was s_buffer_load_dword s92, +0x71c)
    // CSComputeCrossCardTree (ced45910ad577dcb) makes the two crossed squares that stand in for one kind of plant in the
    // ray-tracing structures, 12 by 12 tiles each. It drew every triangle together towards one corner, by how solid the
    // plant's picture is at its three corners: right for rays that take what they hit as solid, but for those that look at the picture
    // it left holes and bent the rest (palms torn along straight lines). Now a tile is whole or, where the picture's
    // level 4 has nothing near it, not there.
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x3c4, to: 0x3c8, words: &[0x7E2E_02F6], every_host: true }, // v_mov_b32 v23, 4.0
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x3d0, to: 0x3d4, words: &[0xF090_0208], every_host: true }, // image_sample_l in place of _lz: level 4, about a tile
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x434, to: 0x438, words: &[0x7E26_02F6], every_host: true }, // v_mov_b32 v19, 4.0
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x440, to: 0x444, words: &[0xF090_0208], every_host: true }, // the same
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x4ac, to: 0x4b0, words: &[0x7E20_02F6], every_host: true }, // v_mov_b32 v16, 4.0
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x4b8, to: 0x4bc, words: &[0xF090_0208], every_host: true }, // the same
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x4d0, to: 0x4d4, words: &[0x2018_1913], every_host: true }, // v_max_f32 v12, v19, v12 (was: which corner)
    Code { len: 1600, fnv: 0x0ae1_5cdb_2c49_596f, from: 0x4dc, to: 0x4e0, words: &[0x7E18_450C], every_host: true }, // v_ceil_f32 v12, v12
    // CS_TemporalResolve2_Water (9a33a94e28209a2f). Nerr f73e22b, via aqu1nex
    // (#533). Full resolution dispatches four groups per tile. Half resolution
    // still doubles coordinates.
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x88,
        to: 0xe0,
        every_host: true,
        words: &[
            0x9007_814B, // s7 = s75 >> 1 (half: 0, full: 1)
            0x8F08_8107, // s8 = s7 << 1
            0x9006_080A, // s6 = group >> s8
            0x8111_C110, // s17 = s75 * s75 - 1
            0x8711_110A, // s17 = group & s17
            0x81E0_0781, // s96 = 1 - s7
        ],
    },
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x1d0,
        to: 0x1d8,
        every_host: true,
        words: &[
            0x3402_1660, // v1 = v11 << s96
            0x3400_1460, // v0 = v10 << s96
        ],
    },
    // Adapted from upstream community shader-translator contributors
    // (GPL-3.0-or-later). The nine history candidates are in-bounds integer
    // pixels (0x11e5c..0x11e88). The original multiplies both axes by 0.5 even
    // when equal widths (s[6:7], 0x1b8) skip reconstruction of the previous
    // frame's pixel at 0x11ea8..0x11f48. Convert first and halve only on that
    // reconstruction path. For nonnegative pixels uint(p) >> 1 equals
    // uint(p * 0.5). The last word is s_nop padding.
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x11e8c,
        to: 0x11ea8,
        every_host: true,
        words: &[
            0x87EA_067E, // s_and_b64 vcc, exec, s[6:7]
            0x7E1C_0F0E, // v_cvt_u32_f32 v14, v14
            0x7E1E_0F0F, // v_cvt_u32_f32 v15, v15
            0xBF87_002B, // s_cbranch_vccnz 0x11f48
            0x2C1C_1C81, // v_lshrrev_b32 v14, 1, v14
            0x2C1E_1E81, // v_lshrrev_b32 v15, 1, v15
        ],
    },
    // Both output formats join at the first store (0x12f9c, left untouched). The
    // three following stores at (+1,0), (0,+1), (+1,+1) belong only to a
    // half-resolution ray; at full resolution they race adjacent lanes across
    // tile boundaries. s96 still holds the shift above. Replace the two
    // waitcnt no-op slots (0x12f98 before the first store and 0x13048 where both
    // format arms rejoin before the second store; neither arm writes SCC or
    // stores) to test s96 == 0 and branch directly to s_endpgm (0x131d4), leaving
    // VCC for 0x12fa4 and the title store instruction at 0x12f9c untouched.
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x12f98,
        to: 0x12f9c,
        every_host: true,
        words: &[0xBF06_8060], // s_cmp_eq_u32 s96, 0
    },
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x13048,
        to: 0x1304c,
        every_host: true,
        words: &[0xBF85_0062], // s_cbranch_scc1 0x131d4 (s_endpgm)
    },
    // The reflections' temporal resolves, CS_TemporalResolve2_Opaque_FrameStatistics
    // (71883e40620a567a) and TemporalResolve1_Alpha (34992f2b65a789a5): the cache of reflection
    // texels a thread group keeps in LDS, made to hold what a group reads when the reflections
    // are traced at the screen's resolution (`global_illumination_quality` ultra). The console
    // runs both with the reflections at half resolution only, and its builds of them have the
    // cache that fits that.
    //
    // 71883e40620a567a. A group is 8 x 8 pixels, a quarter of a tile. `s46` is
    // `round(screen width / reflection width)` (0x168-0x198): 2 on the console, 1 at ultra. The
    // cache starts at texel `v8, v9 = (pixel & -8) / s46 - 2` (0x16c-0x25c): the group's texels
    // and two more on each side, for the neighbourhood a pixel filters. The fill (0x2a0-0x48c,
    // `for (i = thread; i < 64; i += 64)`: one pass) takes the texel at (x, y) = (i & 7, i >> 3)
    // from there and stores it as entry `x * 8 + y`: the colour's three dwords at
    // 260 + 12 * entry, the sample's position at 4 + 4 * entry. A pixel then reads the entry of
    // its own texel, `x, y = v12, v11 = texel - v8, v9` (0x624, 0x630; the read at 0x668-0x684,
    // made by every pixel when `s52 == s40`, 0x58c), and those of the texels up to two away
    // (0x6c4-0xc1c: `s12` = -2..2 on x, five reads on y), each as `(x << 3) + y`.
    //
    // At half resolution a group lies on 4 x 4 texels: x and y are 2..5, with the neighbours
    // 0..7, the 64 entries. At full resolution it lies on 8 x 8: x and y are 2..9, with the
    // neighbours 0..11. A pixel in the group's columns 6 and 7 then reads entries 66 and up,
    // which nothing wrote, as its own texel, and one in rows 6 and 7 reads
    // `(x + 1) * 8 + (y - 8)`, the texel a column on and eight rows up; a position read at
    // 4 + 4 * entry from entry 64 on is a colour's dword. On the screen: dark vertical lines and
    // fainter horizontal ones every 8 pixels of the render resolution, on every surface with
    // reflections (issue #1474).
    //
    // The layer's cache has 16 entries a column: entry `x * 16 + y`, with (x, y) =
    // (i & 15, i >> 4) for i below 192 (three passes: x 0..15, y 0..11), which holds the texels
    // either resolution reads, each at the (x, y) the console's code has it at. The colours stay
    // at 260 + 12 * entry (entries to 255: up to byte 3332) and the positions go behind them, at
    // 3332 + 4 * entry (up to 4356); `LDS_BYTES` gives both programs the 4,608 bytes that takes
    // (their headers allocate 1,536). The words changed are the fill's two that make (x, y), its
    // test, every `<< 3` that makes an entry of an x (not the `<< 3` of `entry * 12`, which
    // follows a `v_lshlrev_b32 .., 2, entry` each time), and the offset of every access to a
    // position; the stores and reads of colours, and LDS[0], are as they were.
    //
    // The fill's test, `v_cmpx_gt_u32 exec, 0xffffffc0, v7` (0x480), puts in EXEC the threads
    // that leave the loop (those whose index plus 64 does not wrap: all, after the first pass);
    // `v_cmpx_le_u32 exec, 128, v7` puts them there in the pass of index 128 + thread, so every
    // thread makes three passes. `v7` then holds that index, and is next written at 0x4a4 with
    // nothing reading it before. A group fills 192 entries where it filled 64, at half
    // resolution too, where it reads 64 of them.
    //
    // 34992f2b65a789a5: the same cache and layout, filled at 0x2c8-0x484 ((x, y) at 0x2d0 and
    // 0x2d4, the entry at 0x39c, the test at 0x478; `v6`, the index, is next written at 0x490).
    // Its texels are the reflection's (`s10`, 0x150-0x194, is the screen's width over the
    // reflection's), or every second one of them when LDS[0], a bit for each 2 x 2 block of the
    // group's pixels (0x110-0x138), has fewer than five bits set (`s30` = 2, 0x164-0x198). The
    // cache starts at `v1, v10 = (pixel & -8) / (s10 * s30) - 2` (0x19c-0x270), and a pixel's own
    // entry is at `x, y = v7, v8 = (texel >> (s30 - 1)) - v1, v10` (0x770-0x79c): 2..9 when
    // `s10 * s30` is 1. The reads: the pixel's own (0x8c8); three a pass of `s10` = -1..1 (0xa48,
    // 0xb6c, 0xc98: x and y up to two away); and those of the passes of `s14` and `s10` = -1..1
    // at 0xdc0-0x1340 (one or two away: `v26` and `v25` are a pass's two `x << 3`, 0xdd8 and
    // 0xddc, and the position's entry is made at 0x1008 and 0x12b8).
    //
    // 71883e40620a567a: the fill's (x, y).
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x2a8,
        to: 0x2b0,
        every_host: true,
        words: &[
            0x3616_0E8F, // 2a8 v_and_b32 v11, 15, v7 (7): x
            0x2C18_0E84, // 2ac v_lshrrev_b32 v12, 4, v7 (3): y
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x3a8,
        to: 0x3b0,
        every_host: true,
        words: &[
            0xD746_000B, // 3a8 v_lshl_add_u32 v11, v11, 4, v12 (3): the entry written
            0x0431_090B,
        ],
    },
    // The position's store, and the fill's test: three passes.
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x478,
        to: 0x488,
        every_host: true,
        words: &[
            0xD834_0D04, // 478 ds_write_b32 v19, v12 offset:3332 (offset:4): the position
            0x0000_0C13,
            0x7DA6_0EFF, // 480 v_cmpx_le_u32 exec, 128, v7 (v_cmpx_gt_u32 exec, 0xffffffc0, v7)
            0x0000_0080,
        ],
    },
    // The reads.
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x668,
        to: 0x670,
        every_host: true,
        words: &[
            0xD746_0006, // 668 v_lshl_add_u32 v6, v12, 4, v11 (3): the pixel's own entry
            0x042D_090C,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x7e8,
        to: 0x7f0,
        every_host: true,
        words: &[
            0xD747_0027, // 7e8 v_add_lshl_u32 v39, s12, v12, 4 (3): the entries of column x + s12
            0x0212_180C,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x868,
        to: 0x870,
        every_host: true,
        words: &[
            0xD8D8_0D04, // 868 ds_read_b32 v43, v43 offset:3332 (offset:4)
            0x2B00_002B,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x938,
        to: 0x940,
        every_host: true,
        words: &[
            0xD8D8_0D04, // 938 ds_read_b32 v43, v43 offset:3332 (offset:4)
            0x2B00_002B,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0xa08,
        to: 0xa10,
        every_host: true,
        words: &[
            0xD8D8_0D04, // a08 ds_read_b32 v43, v43 offset:3332 (offset:4)
            0x2B00_002B,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0xad8,
        to: 0xae0,
        every_host: true,
        words: &[
            0xD8D8_0D04, // ad8 ds_read_b32 v43, v43 offset:3332 (offset:4)
            0x2B00_002B,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0xba4,
        to: 0xbac,
        every_host: true,
        words: &[
            0xD8D8_0D04, // ba4 ds_read_b32 v42, v42 offset:3332 (offset:4)
            0x2A00_002A,
        ],
    },
    // 34992f2b65a789a5: the fill's (x, y).
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x2d0,
        to: 0x2d8,
        every_host: true,
        words: &[
            0x361C_0C8F, // 2d0 v_and_b32 v14, 15, v6 (7): x
            0x2C1E_0C84, // 2d4 v_lshrrev_b32 v15, 4, v6 (3): y
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x39c,
        to: 0x3a4,
        every_host: true,
        words: &[
            0xD746_000E, // 39c v_lshl_add_u32 v14, v14, 4, v15 (3): the entry written
            0x043D_090E,
        ],
    },
    // The position's store, and the fill's test: three passes.
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x470,
        to: 0x480,
        every_host: true,
        words: &[
            0xD834_0D04, // 470 ds_write_b32 v21, v15 offset:3332 (offset:4): the position
            0x0000_0F15,
            0x7DA6_0CFF, // 478 v_cmpx_le_u32 exec, 128, v6 (v_cmpx_gt_u32 exec, 0xffffffc0, v6)
            0x0000_0080,
        ],
    },
    // The reads.
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x8c8,
        to: 0x8d0,
        every_host: true,
        words: &[
            0xD746_0009, // 8c8 v_lshl_add_u32 v9, v7, 4, v8 (3): the pixel's own entry
            0x0421_0907,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xa48,
        to: 0xa50,
        every_host: true,
        words: &[
            0xD747_001B, // a48 v_add_lshl_u32 v27, v27, v7, 4 (3)
            0x0212_0F1B,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xab0,
        to: 0xab8,
        every_host: true,
        words: &[
            0xD8D8_0D04, // ab0 ds_read_b32 v30, v30 offset:3332 (offset:4)
            0x1E00_001E,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xb6c,
        to: 0xb74,
        every_host: true,
        words: &[
            0xD746_001E, // b6c v_lshl_add_u32 v30, v27, 4, v8 (3)
            0x0421_091B,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xbd0,
        to: 0xbd8,
        every_host: true,
        words: &[
            0xD8D8_0D04, // bd0 ds_read_b32 v30, v30 offset:3332 (offset:4)
            0x1E00_001E,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xc98,
        to: 0xca0,
        every_host: true,
        words: &[
            0xD747_001C, // c98 v_add_lshl_u32 v28, v28, v7, 4 (3)
            0x0212_0F1C,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xd00,
        to: 0xd08,
        every_host: true,
        words: &[
            0xD8D8_0D04, // d00 ds_read_b32 v30, v30 offset:3332 (offset:4)
            0x1E00_001E,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0xdd8,
        to: 0xde0,
        every_host: true,
        words: &[
            0x3434_2E84, // dd8 v_lshlrev_b32 v26, 4, v23 (3): column x + s14
            0x3432_3084, // ddc v_lshlrev_b32 v25, 4, v24 (3): column x + 2 * s14
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x1008,
        to: 0x100c,
        every_host: true,
        words: &[
            0x343E_3E84, // 1008 v_lshlrev_b32 v31, 4, v31 (3): the column of the position read
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x1020,
        to: 0x1028,
        every_host: true,
        words: &[
            0xD8D8_0D04, // 1020 ds_read_b32 v27, v27 offset:3332 (offset:4)
            0x1B00_001B,
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x12b8,
        to: 0x12bc,
        every_host: true,
        words: &[
            0x343E_3E84, // 12b8 v_lshlrev_b32 v31, 4, v31 (3): the same in the pass's second half
        ],
    },
    Code {
        len: 9728,
        fnv: 0x4a91_3b36_d8c4_f41d,
        from: 0x12d0,
        to: 0x12d8,
        every_host: true,
        words: &[
            0xD8D8_0D04, // 12d0 ds_read_b32 v27, v27 offset:3332 (offset:4)
            0x1B00_001B,
        ],
    },
    // The reflections' spatial filters, SpatialFilter_Std (63381c3250b287fa) and SpatialFilter
    // (ff6fdf23ce0b9048): where they store a texel's filtered colour when the reflections are
    // traced at the screen's resolution (`global_illumination_quality` ultra), which the console
    // does not do. The two builds have the same head and the same end; the offsets are
    // SpatialFilter_Std's, with SpatialFilter's in brackets.
    //
    // A thread is one reflection texel, `v0, v1` (0x118, 0x124), of a group of 8 x 8: one group
    // for a 16 x 16 tile of the screen at half resolution and, as these builds read the group's
    // number, four at full (`s6` = 1 or 2, 0x50-0x60, from the reflection's width against the
    // screen's; the number is taken apart with it, 0x64-0x124. The tiles the title runs them
    // for at full resolution are another rule's, below). The filter stores two things:
    // - at the texel, `v0, v1`, its hit distance and hit vector (0x14d4 [0x3764]);
    // - at the screen's pixels, its colour (0x13a4-0x14b4 [0x3634-0x3744]): it gathers a word
    //   of each of four pixels at `(v0 + 0.5, v1 + 0.5) / reflection size` (0x23c-0x264), at
    //   half resolution the texel's 2 x 2 pixels, and stores the colour at each of them whose
    //   word is set without its bit 2: at `(2 * v0 + i, 2 * v1 + j)`.
    // CS_TemporalResolve2_Opaque_FrameStatistics (71883e40620a567a, above) loads both: the hit
    // distance and vector at a pixel's texel, `pixel / s46` (its 0x55c), and a texel's colour
    // at `texel * s46 + the texel's sample offset` (its 0x2dc-0x390), which at half resolution
    // is the pixel of the texel's four that was traced. (That the resolve's two are the
    // filter's two is read from what the chain's programs store and load, not from the title's
    // tables of views, which no shader holds: before the resolve, the filters alone store a
    // colour by the screen's pixels; every other store of the opaque reflections' programs is
    // by texels.)
    //
    // At full resolution `s46` is 1, a texel is a pixel, and the resolve loads texel (x, y)'s
    // colour at (x, y), while these builds still store it at `(2 * x + i, 2 * y + j)`. The
    // resolve then takes, for pixel (x, y), the colour filtered for texel (x / 2, y / 2), or,
    // where nothing stored one this frame, what an earlier frame left there. The hit distance
    // and vector it takes are the pixel's own.
    //
    // The rule: `s90`, which neither build writes or reads, is `2 - s6`, 1 at half resolution
    // and 0 at full. It is made where a `s_waitcnt` was (0xcc: after `s6` is read from its
    // lane, 0x60, and before 1 is taken from it, 0xfc; SCC, which `s_sub_i32` sets, is next
    // written at 0xd4 with nothing reading it before; the first branch is at 0x144). The eight
    // shifts and ors of the four stores' coordinates take `s90` where they took 1:
    // `(v << s90) | s90` and `v << s90`. At half resolution that is the title's code. At full
    // resolution each of the four stores is at `(v0, v1)`: the texel's colour is stored at the
    // texel if any of the four gathered words is set without its bit 2. (The four are then the
    // texel's own pixel and three beside it; which three, those after it or those before it,
    // is the sampler's rounding of a coordinate on the pixel's centre, so no one of the four
    // can be taken for the texel's own.)
    //
    // 63381c3250b287fa: `s90`.
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0xcc,
        to: 0xd0,
        every_host: true,
        words: &[
            0x81DA_0682, // cc s_sub_i32 s90, 2, s6 (s_waitcnt vmcnt(0))
        ],
    },
    // The four stores' coordinates, in the title's order: (0, 1), (1, 1), (1, 0), (0, 0).
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x13dc,
        to: 0x13e8,
        every_host: true,
        words: &[
            0xD76F_0008, // 13dc v_lshl_or_b32 v8, v1, s90, s90 (1, 1)
            0x0168_B501,
            0x340E_005A, // 13e4 v_lshlrev_b32 v7, s90, v0 (1)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x1410,
        to: 0x1420,
        every_host: true,
        words: &[
            0xD76F_0003, // 1410 v_lshl_or_b32 v3, v1, s90, s90 (1, 1)
            0x0168_B501,
            0xD76F_0002, // 1418 v_lshl_or_b32 v2, v0, s90, s90 (1, 1)
            0x0168_B500,
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x145c,
        to: 0x1468,
        every_host: true,
        words: &[
            0x3406_025A, // 145c v_lshlrev_b32 v3, s90, v1 (1)
            0xD76F_0002, // 1460 v_lshl_or_b32 v2, v0, s90, s90 (1, 1)
            0x0168_B500,
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x14a4,
        to: 0x14ac,
        every_host: true,
        words: &[
            0x3406_025A, // 14a4 v_lshlrev_b32 v3, s90, v1 (1)
            0x3404_005A, // 14a8 v_lshlrev_b32 v2, s90, v0 (1)
        ],
    },
    // ff6fdf23ce0b9048: the same.
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0xcc,
        to: 0xd0,
        every_host: true,
        words: &[
            0x81DA_0682, // cc s_sub_i32 s90, 2, s6 (s_waitcnt vmcnt(0))
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x366c,
        to: 0x3678,
        every_host: true,
        words: &[
            0xD76F_000C, // 366c v_lshl_or_b32 v12, v1, s90, s90 (1, 1)
            0x0168_B501,
            0x3416_005A, // 3674 v_lshlrev_b32 v11, s90, v0 (1)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x36a0,
        to: 0x36b0,
        every_host: true,
        words: &[
            0xD76F_0003, // 36a0 v_lshl_or_b32 v3, v1, s90, s90 (1, 1)
            0x0168_B501,
            0xD76F_0002, // 36a8 v_lshl_or_b32 v2, v0, s90, s90 (1, 1)
            0x0168_B500,
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x36ec,
        to: 0x36f8,
        every_host: true,
        words: &[
            0x3406_025A, // 36ec v_lshlrev_b32 v3, s90, v1 (1)
            0xD76F_0002, // 36f0 v_lshl_or_b32 v2, v0, s90, s90 (1, 1)
            0x0168_B500,
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x3734,
        to: 0x373c,
        every_host: true,
        words: &[
            0x3406_025A, // 3734 v_lshlrev_b32 v3, s90, v1 (1)
            0x3404_005A, // 3738 v_lshlrev_b32 v2, s90, v0 (1)
        ],
    },
    // The same two filters: the tiles they are run for when the reflections are traced at the
    // screen's resolution. (Offsets as above: SpatialFilter_Std's, SpatialFilter's in brackets.)
    //
    // CS_Tiling_Generate_Opaque (2cc4c197ee29e291) lists the 16 x 16 tiles of the screen that
    // hold a pixel with reflections, in two forms: a tile's corner in pixels over two, counted
    // once a tile, and its corner in pixels, counted four times a tile. It makes them for the
    // passes that take every tile (its table +0x100 and +0x160, counted at +0x80 +64 and +0:
    // 0x4fc-0x6d0, the first only at half resolution, 0x520-0x52c) and, at either resolution,
    // for each of the tiles' two kinds (LDS[0], 0x474-0x488; 0x73c-0x858: the lists at +0x120
    // and +0x60, counted at +0x140 +0 and +32, and those at +0xa0 and +0xe0, counted at +64 and
    // +96). A pass that goes by tiles takes a tile's corner from its list as its texels' and
    // its group's number as `tile * s6 * s6 + the group in the tile` (here 0x64-0x124): the
    // first form fits it at half resolution, the second at full.
    //
    // The list and the count are the title's to give. At full resolution it gives every other
    // such pass of the reflections the second form, and these two the first, as at half. (A
    // diagnostics capture of a frame at `global_illumination_quality` high and of one at ultra,
    // 2656 x 1104, names each pass's views and the address of its dispatch's arguments. At
    // ultra the prepass, the budget, the ray bins and the resolve have the tiling's +0x160 list
    // and the count at +0x80 +0, the shader bins the count at +32, the alpha chain's passes
    // their tiling's likewise; SpatialFilter_Std and SpatialFilter have the lists at +0x120 and
    // +0x60 and the counts at +0x140 +0 and +32, at ultra as at high. No pass has the lists at
    // +0xa0 and +0xe0.) At full resolution a filter then runs a quarter of the groups its
    // tiles take, for the first quarter of its list, and a group filters 8 x 8 texels of the
    // 16 x 16 at half of its tile's place. A texel with reflections has its colour stored in
    // a frame that lists, in that quarter, a tile at twice the texel's place, and keeps an
    // earlier frame's in every other: no other program stores the colour of a pixel with
    // reflections (34fb51b8a0312e82, before the filters, stores that of a pixel without, its
    // 0x11ec-0x1750: by bit 2 of the word the filters gather). The texels of the screen's
    // right and lower halves are never filtered. On the screen: a reflection stays as it was
    // until something with reflections is at twice its place.
    //
    // The rule: a group is one tile at either resolution, as the title lists and counts them,
    // and at full resolution a thread filters four texels, one of each 8 x 8 of the tile, in
    // four passes of the program. Registers neither build names hold what a pass needs of the
    // one before: `s91` the pass; `s92` the group's number (`s10`, which the title's head
    // also uses as scratch, 0x9c, and the body loads over, 0x148); `s93` the passes,
    // `s6 * s6`; `s[94:95]` EXEC as the program is entered; `s96` the title's `s4` (`s5` is 0
    // from the head on, and the body loads over both).
    // - 0x0-0x18: the head's three moves (the title's 0x1c-0x24), then those registers. (The 28
    //   bytes before 0x1c were two `v_nop` of three words and an `s_inst_prefetch`.)
    // - 0x28-0x60, the title's, starts a pass: the constants, and `s6`.
    // - 0x64-0x6c: `s93`; the tile, `s9`, is the group's number. (The title's division of the
    //   number by `s6 * s6`, 0x64-0xbc, is gone; at half resolution its quotient was the number.)
    // - 0x70-0x94, jumped over on the way in and reached from the program's two ends (0x29c
    //   [0x2a8], where no pixel of the group's texels has reflections, and 0x14dc [0x376c]:
    //   each an `s_endpgm` in the title's code): the next pass, or the end. For a pass EXEC is
    //   the entry's again, `v0, v1` are the thread's place in its group again (`& 7`, with
    //   EXEC restored first: they hold the texel from 0x118 and 0x124, nothing else writes
    //   them, and a group's first texel is a multiple of 8 on both axes) and `s4, s5` are
    //   the head's.
    // - 0xf0-0xfc: the group in the tile, `s0`, is the pass, where the title had the
    //   division's remainder, and the tile's corner, `s3, s2`, is shifted left by `s6 - 1`
    //   (the title's `s6 - 1`, moved up from 0xfc): by 1 at full resolution, to texels.
    // At half resolution `s93` is 1 and the shift 0: one pass, the title's code. A pass reads
    // nothing an earlier one wrote but the registers above and the table's address, `s[64:65]`
    // [`s[76:77]`], which only the head writes: the title's code, one pass, reads no register
    // it has not written but its inputs (`s4`, `s5`, `s10`, `v0`, `v1`), and the two reads of
    // a lane's value for the wave (0x60, 0xd0) are of values every lane and every pass has
    // alike. With the list in the second form and its count the rule would be wrong: the
    // title gives these two programs that at neither setting.
    //
    // 63381c3250b287fa.
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x0,
        to: 0x28,
        every_host: true,
        words: &[
            0xBEC0_0305, // 0 s_mov_b32 s64, s5 (the title's 0x1c)
            0xBE85_0380, // 4 s_mov_b32 s5, 0 (0x20)
            0xBEC1_0380, // 8 s_mov_b32 s65, 0 (0x24)
            0xBEE0_0304, // c s_mov_b32 s96, s4
            0xBEDE_047E, // 10 s_mov_b64 s[94:95], exec
            0xBEDC_030A, // 14 s_mov_b32 s92, s10: the group
            0xBEDB_0380, // 18 s_mov_b32 s91, 0: the pass
        ],
    },
    // The tile and the passes; then, jumped over, what follows a pass.
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x64,
        to: 0xc0,
        every_host: true,
        words: &[
            0x935D_0606, // 64 s_mul_i32 s93, s6, s6: the passes, 1 or 4
            0xBE89_035C, // 68 s_mov_b32 s9, s92: the tile is the group
            0xBF82_0014, // 6c s_branch 0xc0
            0x815B_815B, // 70 s_add_i32 s91, s91, 1
            0xBF0A_5D5B, // 74 s_cmp_lt_u32 s91, s93
            0xBF84_0006, // 78 s_cbranch_scc0 0x94
            0xBEFE_045E, // 7c s_mov_b64 exec, s[94:95]
            0x3600_0087, // 80 v_and_b32 v0, 7, v0: the thread in its group again
            0x3602_0287, // 84 v_and_b32 v1, 7, v1
            0xBE84_0360, // 88 s_mov_b32 s4, s96
            0xBE85_0380, // 8c s_mov_b32 s5, 0
            0xBF82_FFE5, // 90 s_branch 0x28
            0xBF81_0000, // 94 s_endpgm
        ],
    },
    // The group in the tile is the pass, and the tile's corner is in texels.
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0xf0,
        to: 0x100,
        every_host: true,
        words: &[
            0xBE80_035B, // f0 s_mov_b32 s0, s91
            0x8106_C106, // f4 s_add_i32 s6, s6, -1 (the title's 0xfc)
            0x8F03_0603, // f8 s_lshl_b32 s3, s3, s6: x
            0x8F02_0602, // fc s_lshl_b32 s2, s2, s6: y
        ],
    },
    // The program's two ends.
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x29c,
        to: 0x2a0,
        every_host: true,
        words: &[
            0xBF82_FF74, // 29c s_branch 0x70 (s_endpgm)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x14dc,
        to: 0x14e0,
        every_host: true,
        words: &[
            0xBF82_FAE4, // 14dc s_branch 0x70 (s_endpgm)
        ],
    },
    // ff6fdf23ce0b9048: the same, its table's address in `s[76:77]`.
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x0,
        to: 0x28,
        every_host: true,
        words: &[
            0xBECC_0305, // 0 s_mov_b32 s76, s5 (the title's 0x1c)
            0xBE85_0380, // 4 s_mov_b32 s5, 0 (0x20)
            0xBECD_0380, // 8 s_mov_b32 s77, 0 (0x24)
            0xBEE0_0304, // c s_mov_b32 s96, s4
            0xBEDE_047E, // 10 s_mov_b64 s[94:95], exec
            0xBEDC_030A, // 14 s_mov_b32 s92, s10: the group
            0xBEDB_0380, // 18 s_mov_b32 s91, 0: the pass
        ],
    },
    // The tile and the passes; then, jumped over, what follows a pass.
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x64,
        to: 0xc0,
        every_host: true,
        words: &[
            0x935D_0606, // 64 s_mul_i32 s93, s6, s6: the passes, 1 or 4
            0xBE89_035C, // 68 s_mov_b32 s9, s92: the tile is the group
            0xBF82_0014, // 6c s_branch 0xc0
            0x815B_815B, // 70 s_add_i32 s91, s91, 1
            0xBF0A_5D5B, // 74 s_cmp_lt_u32 s91, s93
            0xBF84_0006, // 78 s_cbranch_scc0 0x94
            0xBEFE_045E, // 7c s_mov_b64 exec, s[94:95]
            0x3600_0087, // 80 v_and_b32 v0, 7, v0: the thread in its group again
            0x3602_0287, // 84 v_and_b32 v1, 7, v1
            0xBE84_0360, // 88 s_mov_b32 s4, s96
            0xBE85_0380, // 8c s_mov_b32 s5, 0
            0xBF82_FFE5, // 90 s_branch 0x28
            0xBF81_0000, // 94 s_endpgm
        ],
    },
    // The group in the tile is the pass, and the tile's corner is in texels.
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0xf0,
        to: 0x100,
        every_host: true,
        words: &[
            0xBE80_035B, // f0 s_mov_b32 s0, s91
            0x8106_C106, // f4 s_add_i32 s6, s6, -1 (the title's 0xfc)
            0x8F03_0603, // f8 s_lshl_b32 s3, s3, s6: x
            0x8F02_0602, // fc s_lshl_b32 s2, s2, s6: y
        ],
    },
    // The program's two ends.
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x2a8,
        to: 0x2ac,
        every_host: true,
        words: &[
            0xBF82_FF71, // 2a8 s_branch 0x70 (s_endpgm)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x376c,
        to: 0x3770,
        every_host: true,
        words: &[
            0xBF82_F240, // 376c s_branch 0x70 (s_endpgm)
        ],
    },
    // Raw reflections: SpatialFilter_Std (63381c3250b287fa), SpatialFilter (ff6fdf23ce0b9048),
    // and CS_TemporalResolve2_Opaque_FrameStatistics (71883e40620a567a) while DLSS-RR takes the frames.
    // Must stay after the tiles rules above because they overlap the tiles' head s_nop padding.
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x1c,
        to: 0x20,
        every_host: true,
        words: &[
            0xBEE1_0306, // 1c s_mov_b32 s97, s6: the word (s_nop, the tiles' rule's)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x728,
        to: 0x738,
        every_host: true,
        words: &[
            0x2C40_4061, // 728 v_lshrrev_b32 v32, s97, v32: no neighbour's sample
            0xBE98_047E, // 72c s_mov_b64 s[24:25], exec (the title's 0x728)
            0x7DA4_4080, // 730 v_cmpx_eq_u32 exec, 0, v32 (0x72c)
            0xBF88_0009, // 734 s_cbranch_execz 0x75c (0x730; s_waitcnt lgkmcnt(0))
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x1c,
        to: 0x20,
        every_host: true,
        words: &[
            0xBEE1_0306, // 1c s_mov_b32 s97, s6: the word (s_nop, the tiles' rule's)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x2864,
        to: 0x2874,
        every_host: true,
        words: &[
            0x2C22_2261, // 2864 v_lshrrev_b32 v17, s97, v17: no neighbour's sample
            0xBEAA_047E, // 2868 s_mov_b64 s[42:43], exec (the title's 0x2864)
            0x7DA4_2280, // 286c v_cmpx_eq_u32 exec, 0, v17 (0x2868)
            0xBF88_0009, // 2870 s_cbranch_execz 0x2898 (0x286c; s_waitcnt lgkmcnt(0))
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x20,
        to: 0x28,
        every_host: true,
        words: &[
            0xBF06_8006, // 20 s_cmp_eq_u32 s6, 0: the word (s_nop, the tiles' rule's)
            0x85E4_80C1, // 24 s_cselect_b64 s[100:101], -1, 0 (s_nop)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x694,
        to: 0x698,
        every_host: true,
        words: &[
            0x7E70_0264, // 694 v_mov_b32 v56, s100: the mark (v_nop)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x738,
        to: 0x73c,
        every_host: true,
        words: &[
            0x7E70_02C1, // 738 v_mov_b32 v56, -1: a ray of its own (s_nop)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x10fc,
        to: 0x1100,
        every_host: true,
        words: &[
            0x7E0E_0338, // 10fc v_mov_b32 v7, v56 (v_mov_b32 v7, 1)
        ],
    },
    Code {
        len: 5504,
        fnv: 0x5760_82ff_a6c8_171c,
        from: 0x1294,
        to: 0x1298,
        every_host: true,
        words: &[
            0x360E_0E64, // 1294 v_and_b32 v7, s100, v7: a neighbour's distance (s_nop)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x20,
        to: 0x28,
        every_host: true,
        words: &[
            0xBF06_8006, // 20 s_cmp_eq_u32 s6, 0: the word (s_nop, the tiles' rule's)
            0x85E4_80C1, // 24 s_cselect_b64 s[100:101], -1, 0 (s_nop)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x2810,
        to: 0x2814,
        every_host: true,
        words: &[
            0x7E84_0264, // 2810 v_mov_b32 v66, s100: the mark (v_nop)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x2874,
        to: 0x2878,
        every_host: true,
        words: &[
            0x7E84_02C1, // 2874 v_mov_b32 v66, -1: a ray of its own (s_nop)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x338c,
        to: 0x3390,
        every_host: true,
        words: &[
            0x7E14_0342, // 338c v_mov_b32 v10, v66 (v_mov_b32 v10, 1)
        ],
    },
    Code {
        len: 14336,
        fnv: 0x0af3_8db4_05c5_9ec3,
        from: 0x3524,
        to: 0x3528,
        every_host: true,
        words: &[
            0x3614_1464, // 3524 v_and_b32 v10, s100, v10: a neighbour's distance (s_nop)
        ],
    },
    // Raw reflections at GI Ultra. Resolved directly (`apps/larp`'s `ultra_reflections`), the
    // reflections traced at the screen's resolution go through neither the two filters above nor
    // the resolve below (71883e40620a567a): the title runs
    // CS_TemporalResolveOpaque_FrameStatistics (4031c6c05fa7ec48) in its place, then
    // BilateralBlur (dce085c07b9414b6), the log of a run of December 19 at tier 3 shows, the
    // resolve first. Each has a rule here that reads the same word as the three above, kept in
    // `s97` (which neither program names) as it is entered.
    //
    // 4031c6c05fa7ec48, the resolve. A group is 8 x 8 pixels, and a pixel reads a signed number,
    // `v10`, at its own position (0x328: table 1's dword 40, t397). At 0 the pixel has no
    // reflection (0x334). Otherwise `|v10|` is a view depth: the history is looked up where the
    // point at that depth on the pixel's view ray falls in the last frame (0x10e4-0x1110), the
    // reflected point's mirror image. Below 0 it marks a pixel with a ray this frame (0x364,
    // `s[20:21]`). The pixel stores `current + (history - current) * w` for each of its colour's
    // three numbers (0x1ea0-0x1eb4), where `w`, `v13` (0x1e98), is `1 - 1 / n` for `n` frames
    // kept (0x1e7c-0x1e94, `v11`) at a pixel with a ray this frame, and 1.0 or 0.9 at one without
    // (0x1e48-0x1e70: the history alone, or nearly).
    //
    // The rule: `1 - 1 / n` is shifted right by `s97` where it is made (0x1e94). It is a positive
    // float, so by 31 it is 0.0 and a pixel with a ray this frame stores that ray's colour. The
    // 0.9 becomes `s98` (which neither program names) in place of the literal, so the seven
    // instructions after it move up a word and the shift takes the last. A pixel without a ray
    // this frame keeps the history, as the title has it: it has nothing else. The word is at
    // dword 7, `s7` as the program is entered: this program reads dword 6 (`s6` at 0x1080, the
    // title's argument), and writes `s7` at 0x38 before anything reads it. The two moves stand in
    // the first of the two `v_nop` of three words the program starts with.
    //
    // dce085c07b9414b6, the blur. A pixel whose packed word (table 1's dword 24, `.y`) is not 0
    // (0x100) reads a colour (0x11c: t389, the register the resolve reads its colour from) and
    // stores it, or a weighted mean of it and its neighbours' (0x24c-0x724), to u31 or u36, the
    // registers the resolve stores to (0x848, 0x864). It takes the mean where bit 2 of the word
    // is clear (0x110-0x124), a 7-bit value read at table 1's dword 8 is above the title's
    // threshold (0x144-0x164) and the fourth number read at dword 32 is above about 0.03
    // (0x17c-0x194); otherwise it branches to the store (0x788) with the colour as it read it.
    //
    // The rule: the bit is `or`ed with `s97` where it is tested (0x110), so by 31 no pixel takes
    // the mean and each stores the colour it read; by 0 the test is the title's. The
    // `s_waitcnt` at 0x118, a no-op in translation, makes room: the `s_mov_b64` before it moves
    // down a word. The word is at dword 6, as for the three above: the program writes `s6` at
    // 0x1c before anything reads it. `s97` is made in the first of the program's two `v_nop` of
    // three words.
    //
    // 4031c6c05fa7ec48.
    Code {
        len: 8768,
        fnv: 0xe827_beb1_db4e_c962,
        from: 0x0,
        to: 0xc,
        every_host: true,
        words: &[
            0xBEE1_0307, // 0 s_mov_b32 s97, s7: the word (v_nop, three words)
            0xBEE2_03FF, // 4 s_mov_b32 s98, 0.9
            0x3F66_6666,
        ],
    },
    Code {
        len: 8768,
        fnv: 0xe827_beb1_db4e_c962,
        from: 0x1e70,
        to: 0x1e98,
        every_host: true,
        words: &[
            0xD501_0004, // 1e70 v_cndmask_b32 v4, 1.0, s98, s[4:5] (lit(0x3f666666))
            0x0010_C4F2,
            0x0E12_1909, // 1e78 v_mul_legacy_f32 v9, v9, v12 (0x1e7c)
            0x0818_0F10, // 1e7c v_sub_f32 v12, v16, v7 (0x1e80)
            0x2012_12F2, // 1e80 v_max_f32 v9, 1.0, v9 (0x1e84)
            0x7E12_1109, // 1e84 v_cvt_i32_f32 v9, v9 (0x1e88)
            0x7E16_0B09, // 1e88 v_cvt_f32_i32 v11, v9 (0x1e8c)
            0x7E16_570B, // 1e8c v_rcp_iflag_f32 v11, v11 (0x1e90)
            0x0816_16F2, // 1e90 v_sub_f32 v11, 1.0, v11 (0x1e94)
            0x2C16_1661, // 1e94 v_lshrrev_b32 v11, s97, v11: no earlier frame mixed in
        ],
    },
    // dce085c07b9414b6.
    Code {
        len: 2304,
        fnv: 0x6721_298c_9635_0f88,
        from: 0x0,
        to: 0xc,
        every_host: true,
        words: &[
            0xBEE1_0306, // 0 s_mov_b32 s97, s6: the word (v_nop, three words)
            0xBF80_0000, // 4 s_nop 0
            0xBF80_0000, // 8 s_nop 0
        ],
    },
    Code {
        len: 2304,
        fnv: 0x6721_298c_9635_0f88,
        from: 0x110,
        to: 0x11c,
        every_host: true,
        words: &[
            0xD771_0002, // 110 v_and_or_b32 v2, v2, 4, s97 (v_and_b32 v2, 4, v2): no mean taken
            0x0185_0902,
            0xBEB4_047E, // 118 s_mov_b64 s[52:53], exec (0x114; s_waitcnt lgkmcnt(0))
        ],
    },
    // Raw reflections at GI Ultra, from the rays on: six programs before and beside the resolve,
    // where Foxhound's beer 0.13.0 changes them for its raw reflections (`beer-shader`'s
    // `emit::raw_program`), here as rules of the title's code. On the full grid with
    // RR active, dword 7 carries a frame seed for the pre-passes and 31 for the
    // cull, mask and two resolves. The latter four keep s7 in s97 at entry.
    // Otherwise the word is zero and the original decisions stand.
    //
    // 03e3e26783a5799b, CS_RayBudgeting_Cull_RayBinning (once a layer, opaque, glass and water:
    // the layer in `s6`, beer's notes). A pixel with a reflection to trace (`v21`, set at
    // 0xa08) stays in EXEC at 0xa3c, and is given a ray this frame where `v20` is not 0
    // (0xa4c): the title's pick, by the pixel's class in `v12`, of all four pixels of each 2x2
    // block, three, two or one, turning with the frame (0x990-0xa00). The others are filled
    // from their neighbours' rays. Nothing else reads `v20`.
    //
    // The rule: `v20` is `or`ed with `s97` in the `s_waitcnt` before the two tests (0xa38, a
    // no-op in translation). By 31 every such pixel is given a ray, as beer's host mask 0x444
    // has it for the three layers; by 0 the pick is the title's.
    //
    // 03e3e26783a5799b.
    Code {
        len: 3456,
        fnv: 0xeb2a_d04b_8505_73f6,
        from: 0x0,
        to: 0xc,
        every_host: true,
        words: &[
            0xBEE1_0307, // 0 s_mov_b32 s97, s7: the word (v_nop, three words)
        ],
    },
    Code {
        len: 3456,
        fnv: 0xeb2a_d04b_8505_73f6,
        from: 0xa38,
        to: 0xa3c,
        every_host: true,
        words: &[
            0x3828_2861, // a38 v_or_b32 v20, s97, v20: a ray for every pixel (s_waitcnt lgkmcnt(0))
        ],
    },
    // f0c91b4d2578f5bf, the material mask (beer's name). In each of its eight material branches
    // it marks a pixel to be given no ray (beer: stencil bit 2, and the opaque pre-pass traces
    // none there) where a term of its roughness and view angle is above an interleaved gradient
    // noise, `v_cmp_gt_f32 vcc, term, noise` at 0x334c, 0x3408, 0x34b8, 0x3730, 0x37dc, 0x3a68,
    // 0x3b14 and 0x3bc4. The noise is `fract(52.98 * fract(0.0671 x + 0.00584 y))` of the
    // pixel's position moved by 5.588 a frame (0x3448-0x34b0, for the third), so the marked
    // pixels change every frame: a dither the title's denoising averages over. Raw, each is a
    // pixel with no ray of its own, which the resolve fills with the earlier frames' colour:
    // grain on rough floors seen at a low angle (beer's notes).
    //
    // The rule: each test's `52.98 *` (`v_mul_legacy_f32 v, lit(52.98), v`, two words, on a
    // `fract`, which is finite) becomes `v_fma_f32 v, s99, v, s98`. By the word 0, `s99` is
    // 52.98 and `s98` 0: the same noise. By 31, `s99` is 0 and `s98` -2^-24: the noise is
    // `fract(-2^-24)`, 1 - 2^-24, the greatest float below 1, and a pixel is marked only where
    // its term is 1 or more, which is beer's test. `s98` and `s99`, which the program does not
    // name, are made from `s7` in its two `v_nop`. (The noise at 0x2948, `v34`, is no such test
    // and stays.)
    //
    // f0c91b4d2578f5bf.
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x0,
        to: 0x18,
        every_host: true,
        words: &[
            0xBEE1_0307, // 0 s_mov_b32 s97, s7: the word (v_nop, three words)
            0xBF07_8007, // 4 s_cmp_lg_u32 s7, 0
            0x8563_FF80, // 8 s_cselect_b32 s99, 0, 52.98
            0x4253_EE82,
            0x8562_80FF, // 10 s_cselect_b32 s98, -2^-24, 0 (from 0xc: v_nop, three words)
            0xB380_0000,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x3330,
        to: 0x3338,
        every_host: true,
        words: &[
            0xD54B_0006, // 3330 v_fma_f32 v6, s99, v6, s98: the noise (v_mul_legacy_f32 v6, lit(52.98), v6)
            0x018A_0C63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x33ec,
        to: 0x33f4,
        every_host: true,
        words: &[
            0xD54B_0006, // 33ec v_fma_f32 v6, s99, v6, s98 (v_mul_legacy_f32 v6, lit(52.98), v6)
            0x018A_0C63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x34a0,
        to: 0x34a8,
        every_host: true,
        words: &[
            0xD54B_0005, // 34a0 v_fma_f32 v5, s99, v5, s98 (v_mul_legacy_f32 v5, lit(52.98), v5)
            0x018A_0A63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x3714,
        to: 0x371c,
        every_host: true,
        words: &[
            0xD54B_0006, // 3714 v_fma_f32 v6, s99, v6, s98 (v_mul_legacy_f32 v6, lit(52.98), v6)
            0x018A_0C63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x37c4,
        to: 0x37cc,
        every_host: true,
        words: &[
            0xD54B_0005, // 37c4 v_fma_f32 v5, s99, v5, s98 (v_mul_legacy_f32 v5, lit(52.98), v5)
            0x018A_0A63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x3a4c,
        to: 0x3a54,
        every_host: true,
        words: &[
            0xD54B_0006, // 3a4c v_fma_f32 v6, s99, v6, s98 (v_mul_legacy_f32 v6, lit(52.98), v6)
            0x018A_0C63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x3afc,
        to: 0x3b04,
        every_host: true,
        words: &[
            0xD54B_0005, // 3afc v_fma_f32 v5, s99, v5, s98 (v_mul_legacy_f32 v5, lit(52.98), v5)
            0x018A_0A63,
        ],
    },
    Code {
        len: 16512,
        fnv: 0xdba2_8495_e5b3_36c0,
        from: 0x3ba8,
        to: 0x3bb0,
        every_host: true,
        words: &[
            0xD54B_0005, // 3ba8 v_fma_f32 v5, s99, v5, s98 (v_mul_legacy_f32 v5, lit(52.98), v5)
            0x018A_0A63,
        ],
    },
    // Both opaque and water ray pre-passes. Keep the full render X (up to 16383)
    // until the noise lookup. The existing shift of Y by seven stays in place.
    // BFI packs exactly the original low seven bits per axis for the stock path.
    // At these four sites only, Lower::reflection_texel uses the unwrapped inputs
    // and the seed at root dword 7 for RR. No changes to slice selection, the
    // sampling distribution stored in the table, ray count or resolve.
    // 7168dd781ca7efb9
    Code {
        len: 12544,
        fnv: 0xaae9_fff3_0468_3566,
        from: 0x195c,
        to: 0x1964,
        every_host: true,
        words: &[
            0x3632_32FF, 0x0000_3FFF, // v_and_b32 v25, 0x3fff, v25
        ],
    },
    Code {
        len: 12544,
        fnv: 0xaae9_fff3_0468_3566,
        from: 0x1980,
        to: 0x198c,
        every_host: true,
        words: &[
            0xD54A_001A, // 1980 v_bfi_b32 v26, lit(0x3f80), v26, v25 (v_and_or_b32 v26, v26, lit(0x3f80), v25)
            0x0466_34FF,
            0x0000_3F80,
        ],
    },
    // fd8393c7f4e0e3da
    Code {
        len: 9472,
        fnv: 0xa722_cd79_7e15_a6b9,
        from: 0x1914,
        to: 0x191c,
        every_host: true,
        words: &[
            0x3622_22FF, 0x0000_3FFF, // v_and_b32 v17, 0x3fff, v17
        ],
    },
    Code {
        len: 9472,
        fnv: 0xa722_cd79_7e15_a6b9,
        from: 0x1930,
        to: 0x193c,
        every_host: true,
        words: &[
            0xD54A_0012, // 1930 v_bfi_b32 v18, lit(0x3f80), v18, v17 (v_and_or_b32 v18, v18, lit(0x3f80), v17)
            0x0446_24FF,
            0x0000_3F80,
        ],
    },
    // 049459e0c78e0d50
    Code {
        len: 3968,
        fnv: 0xd28b_9c54_f7b3_33fa,
        from: 0x5f4,
        to: 0x5fc,
        every_host: true,
        words: &[
            0x3634_34FF, 0x0000_3FFF, // v_and_b32 v26, 0x3fff, v26
        ],
    },
    Code {
        len: 3968,
        fnv: 0xd28b_9c54_f7b3_33fa,
        from: 0x67c,
        to: 0x688,
        every_host: true,
        words: &[
            0xD54A_001F, // 67c v_bfi_b32 v31, lit(0x3f80), v27, v26 (v_and_or_b32 v31, v27, lit(0x3f80), v26)
            0x046A_36FF,
            0x0000_3F80,
        ],
    },
    // 11276d0c8bbe180a
    Code {
        len: 6592,
        fnv: 0xdc7f_bbab_bafa_d7e6,
        from: 0x728,
        to: 0x730,
        every_host: true,
        words: &[
            0x3626_26FF, 0x0000_3FFF, // v_and_b32 v19, 0x3fff, v19
        ],
    },
    Code {
        len: 6592,
        fnv: 0xdc7f_bbab_bafa_d7e6,
        from: 0x734,
        to: 0x740,
        every_host: true,
        words: &[
            0xD54A_0027, // 734 v_bfi_b32 v39, lit(0x3f80), v20, v19 (v_and_or_b32 v39, v20, lit(0x3f80), v19)
            0x044E_28FF,
            0x0000_3F80,
        ],
    },
    // 441c0b3940ddfa2d, CS_TemporalResolveWater, and 1069ceb574bc92ca, CS_TemporalResolveAlpha:
    // the water's and the glass's resolve at GI Ultra, one program. Offsets 441c0b3940ddfa2d's,
    // 1069ceb574bc92ca's in brackets.
    //
    // A group of 8 x 8 pixels first gathers the 10 x 10 texels around it (0x1c8-0x4e4
    // [0x1d0-0x4ec]). A texel takes the ray of its 2x2 block where the block's word (bits 24
    // and 25) names it as the pixel that traced (0x2d4-0x2f8 [0x2dc-0x300]); otherwise, and
    // where the word is -1 or has bit 29 (no ray), a ray at a random texel near it. Each is
    // kept with its sign, + for the texel's own ray. A pixel has a ray of its own where the
    // centre's sign is + (`vcc`, made at 0x730 [0x870]; nothing writes it again before the
    // stores). The pixel then stores (0x1138 [0x1608]), where it has history (`v21` [`v20`] not
    // 0), `current + (history - current) * s58` (0x10fc [0x15cc]) with its own ray as
    // `current`, or the history alone (clipped to the window where the title asks) where it has
    // none; and where it has no history the window's mean. It has none where its point falls
    // outside the last frame (0xd60 [0xea0]), where the title's flag at the constants' 0x274 is
    // 0 (0xd78 [0xeb8]), and where the history's taps have no weight (0x1060 [0x119c]).
    //
    // The rules. By 0 each computes what the title's code does.
    // - Whose ray a texel takes: the test drops its "another pixel of the block traced" term
    //   (`s_andn2_b64 s[2:3], s[2:3], s[98:99]`; `s[98:99]` is all ones by 31 and 0 by 0, made
    //   as the program is entered). With the cull's rule above every pixel traced, and each
    //   texel takes its own ray; one with no ray still takes a neighbour's. The four
    //   instructions after it move down a word, over an `s_nop`, and the branch is a word
    //   shorter.
    // - `s58` is cleared after its load (`s_andn2_b32 s58, s58, s98`, in the `s_waitcnt` at
    //   0xf0 [0x100]; nothing else writes `s58`, and SCC is written again before anything
    //   reads it): a pixel with its own ray stores that ray, one without the history as before.
    // - A pixel with its own ray counts as having history: `v42` [`v52`], which the program
    //   does not name, holds the word from its entry on, and is kept only where the pixel has
    //   its own ray (0xca8 [0xdf0], in place of `v_mov_b32 v21, 0` [of an `s_waitcnt`]).
    //   Where the title sets `v21` [`v20`] to 0 (0xcb4, in an `s_waitcnt`, [0xe88]; 0x111c
    //   [0x15ec]) or to whether the history's taps have weight (0x1068 [0x11a4]: 1 where they
    //   have, else 0), it is set to `v42` [`v52`] in place of the 0. Such a pixel stores its
    //   own ray where the title stores the window's mean: where the view uncovers a surface,
    //   at the first frame.
    //
    // 441c0b3940ddfa2d.
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0x0,
        to: 0x18,
        every_host: true,
        words: &[
            0xBEE1_0307, // 0 s_mov_b32 s97, s7: the word (v_nop, three words)
            0xBF07_8007, // 4 s_cmp_lg_u32 s7, 0
            0x85E2_80C1, // 8 s_cselect_b64 s[98:99], -1, 0
            0x7E54_0261, // c v_mov_b32 v42, s97 (v_nop, three words)
        ],
    },
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0xf0,
        to: 0xf4,
        every_host: true,
        words: &[
            0x8A3A_623A, // f0 s_andn2_b32 s58, s58, s98: no earlier frame mixed in (s_waitcnt lgkmcnt(0))
        ],
    },
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0x2ec,
        to: 0x300,
        every_host: true,
        words: &[
            0x8A82_6202, // 2ec s_andn2_b64 s[2:3], s[2:3], s[98:99]: each texel its own ray
            0x8882_0206, // 2f0 s_or_b64 s[2:3], s[6:7], s[2:3] (the title's 0x2ec)
            0x8880_0200, // 2f4 s_or_b64 s[0:1], s[0:1], s[2:3] (0x2f0)
            0xBE82_2400, // 2f8 s_and_saveexec_b64 s[2:3], s[0:1] (0x2f4)
            0xBF88_0040, // 2fc s_cbranch_execz 0x400 (0x2f8; s_nop)
        ],
    },
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0xca8,
        to: 0xcac,
        every_host: true,
        words: &[
            0x0254_5480, // ca8 v_cndmask_b32 v42, 0, v42, vcc: a ray of its own (v_mov_b32 v21, 0)
        ],
    },
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0xcb4,
        to: 0xcb8,
        every_host: true,
        words: &[
            0x7E2A_032A, // cb4 v_mov_b32 v21, v42 (s_waitcnt lgkmcnt(0))
        ],
    },
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0x1068,
        to: 0x1070,
        every_host: true,
        words: &[
            0xD501_0015, // 1068 v_cndmask_b32 v21, v42, 1, s[0:1] (v_cndmask_b32 v21, 0, 1, s[0:1])
            0x0001_032A,
        ],
    },
    Code {
        len: 4800,
        fnv: 0x804f_9c3b_337e_69ad,
        from: 0x111c,
        to: 0x1120,
        every_host: true,
        words: &[
            0x7E2A_032A, // 111c v_mov_b32 v21, v42 (v_mov_b32 v21, 0)
        ],
    },
    // 1069ceb574bc92ca: the same.
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0x0,
        to: 0x18,
        every_host: true,
        words: &[
            0xBEE1_0307, // 0 s_mov_b32 s97, s7: the word (v_nop, three words)
            0xBF07_8007, // 4 s_cmp_lg_u32 s7, 0
            0x85E2_80C1, // 8 s_cselect_b64 s[98:99], -1, 0
            0x7E68_0261, // c v_mov_b32 v52, s97 (v_nop, three words)
        ],
    },
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0x100,
        to: 0x104,
        every_host: true,
        words: &[
            0x8A3A_623A, // 100 s_andn2_b32 s58, s58, s98: no earlier frame mixed in (s_waitcnt lgkmcnt(0))
        ],
    },
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0x2f4,
        to: 0x308,
        every_host: true,
        words: &[
            0x8A82_6202, // 2f4 s_andn2_b64 s[2:3], s[2:3], s[98:99]: each texel its own ray
            0x8882_0206, // 2f8 s_or_b64 s[2:3], s[6:7], s[2:3] (the title's 0x2f4)
            0x8880_0200, // 2fc s_or_b64 s[0:1], s[0:1], s[2:3] (0x2f8)
            0xBE82_2400, // 300 s_and_saveexec_b64 s[2:3], s[0:1] (0x2fc)
            0xBF88_0040, // 304 s_cbranch_execz 0x408 (0x300; s_nop)
        ],
    },
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0xdf0,
        to: 0xdf4,
        every_host: true,
        words: &[
            0x0268_6880, // df0 v_cndmask_b32 v52, 0, v52, vcc: a ray of its own (s_waitcnt lgkmcnt(0))
        ],
    },
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0xe88,
        to: 0xe8c,
        every_host: true,
        words: &[
            0x7E28_0334, // e88 v_mov_b32 v20, v52 (v_mov_b32 v20, 0)
        ],
    },
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0x11a4,
        to: 0x11ac,
        every_host: true,
        words: &[
            0xD501_0014, // 11a4 v_cndmask_b32 v20, v52, 1, s[0:1] (v_cndmask_b32 v20, 0, 1, s[0:1])
            0x0001_0334,
        ],
    },
    Code {
        len: 6016,
        fnv: 0x5457_de77_af45_e6a7,
        from: 0x15ec,
        to: 0x15f0,
        every_host: true,
        words: &[
            0x7E28_0334, // 15ec v_mov_b32 v20, v52 (v_mov_b32 v20, 0)
        ],
    },
    // The resolve, 71883e40620a567a (the raw rules for it are the two entries below).
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x0,
        to: 0xc,
        every_host: true,
        words: &[
            0xBEE1_0306, // 0 s_mov_b32 s97, s6: the word (v_nop, three words)
            0xBEE2_03FF, // 4 s_mov_b32 s98, 0.25
            0x3E80_0000,
        ],
    },
    Code {
        len: 8512,
        fnv: 0x425f_4f8e_ab8c_7578,
        from: 0x1c84,
        to: 0x1c8c,
        every_host: true,
        words: &[
            0x200E_2A62, // 1c84 v_max_f32 v7, s98, v21 (v_max_f32 v7, lit(0x3e800000), v21)
            0x2C0E_0E61, // 1c88 v_lshrrev_b32 v7, s97, v7: no earlier frame mixed in
        ],
    },
    // The sun's shadow at the full rate: every tile the title traces is traced in every pixel each
    // frame, with Ray Reconstruction or without it. The title sorts the screen's 16 x 16 tiles into
    // classes for the programs after it: one pass counts each group's tiles of each class
    // (67353810417f6c19), the next makes each class's dispatch size from the counts
    // (1b665832ef2a0ca6), and a third writes each tile into the lists of its classes
    // (4e9b58cc637d9272). Each tiled RTShadowTrace32 program then traces the tiles of one class's
    // list, which the CPU picks in its dispatch's constants (`& 31u` in the replacements).
    //
    // A tile to trace (bit 0 of its word) gets the class `22 + level` (0x1e8-0x248 in the first
    // pass, 0x1e4-0x244 in the third, where `s8` and `s12` hold the first dword of the pass's
    // constants): the level is that dword's bits 22 and 23, one less where the tile's bit 6 and the
    // dword's bit 18 are set, and where the dword's bit 7 is set the tile's bits 4 and 5 are added
    // and the sum is held to 2. The pass between multiplies the counts of classes 22, 23 and 24 by
    // three numbers of its own constants: the groups a tile takes in the program the class goes to.
    // A full-rate program takes a tile in 8 groups of 32 pixels (`list[base + (group >> 3)]`), a
    // half-rate one in 4, a quarter-rate one in 2, an eighth-rate one in 1. In a run of December 14
    // the half- and quarter-rate tiled programs took the sun's time, the eighth-rate one in one
    // period of the log, and the full-rate one in none.
    //
    // The rule: the class is 22, level 0, for every tile to trace. The add that makes it becomes a
    // move; what makes the level still runs, and nothing reads it. The two passes take the same
    // rule: the third writes a tile into the list the first counted it in, at a place the counts
    // make. The tiles not to trace, and each tile's other class, are as the title has them.
    //
    // Which program a class goes to is the CPU's choice, not in these programs. Level 0 is the full
    // rate where the title gives its three levels to the full, half and quarter rates; where it
    // gives them to the half, quarter and eighth rates, level 0 is the half rate. A full-rate
    // program then traces no tile, and the card's time by program shows it. A run of December 15
    // (DLSS Ultra Quality) showed the second: the tiled half-rate program took the sun's time and
    // no full-rate program ran. So the two tiled half-rate programs run the code of their
    // full-rate siblings (shaders/replace/ffd9788ba9fec033.compute.hlsl), and a tile of level 0 is
    // traced in every pixel either way.
    //
    // 67353810417f6c19.
    Code {
        len: 4800,
        fnv: 0xf674_d57a_15df_1e2c,
        from: 0x248,
        to: 0x24c,
        every_host: true,
        words: &[
            0x7E06_0296, // 248 v_mov_b32 v3, 22: level 0 (v_add_nc_u32 v3, 22, v3)
        ],
    },
    // 4e9b58cc637d9272: the same.
    Code {
        len: 4544,
        fnv: 0x4fdb_e2f0_c8d3_ea21,
        from: 0x244,
        to: 0x248,
        every_host: true,
        words: &[
            0x7E0A_0296, // 244 v_mov_b32 v5, 22: level 0 (v_add_nc_u32 v5, 22, v5)
        ],
    },
    // CS_DefragHeap_ComputeRelocations: thread groups of 128, two console waves, LDS.
    //
    // What the program does, between its `s_barrier`s (LDS offsets in bytes):
    //   0x000-0x0b0  thread 0 zeroes LDS[0], [4], [8] and copies six constants to [12]..[32].
    //   0x0b4-0x5e4  the scan. Threads 0..63 (`v_cmpx_gt_u32 64, v0` at 0xcc: console wave 0)
    //                walk the heap's blocks up from the first (LDS[20]) and list the free ones
    //                of two units or more: tag word to LDS[0x2024 + 4n], footer offset to
    //                LDS[0x3024 + 4n], count in LDS[4]. Threads 64..127 (the other lanes, 0x34c:
    //                wave 1) walk down from the last block's footer (LDS[16]) and list the used
    //                ones: tag word to LDS[0x24 + 4n], header offset to LDS[0x1024 + 4n], count
    //                in LDS[0].
    //   0x5e8-0x618  thread 0 clamps both counts to the lists' capacity (LDS[12]).
    //   0x61c-0x8f4  every thread t takes the used blocks t, t + 128, ... and looks for room in
    //                the free blocks in list order, claiming it with `ds_cmpst_rtn_b32` on the
    //                free block's word (retried until it holds or the room is gone); a block
    //                that found room takes a slot of the output with `ds_add_rtn_u32` on LDS[8].
    //   0x8f8-0xa68  per thread: the lists' tags written back to the heap.
    //   0xa6c-       thread 0 writes (LDS[8], 1, 1), the number of moves, to a buffer of its
    //                own (by its shape the arguments of a later dispatch).
    //
    // What the two console waves of a group share through LDS. In the scan: nothing but the
    // constants thread 0 wrote before the first barrier. Wave 0 reads and writes LDS[4] and the
    // lists at 0x2024 and 0x3024 only; wave 1 LDS[0] and the lists at 0x24 and 0x1024 only.
    // After the barrier at 0x5e4 they share everything, and the code is written for that: the
    // counts and the lists are only read (0x624-0x6cc, 0x8cc, 0x900-0xa28) except the free
    // blocks' words, which change by compare-and-store alone (0x7a4), and LDS[8], by atomic
    // add alone (0x898). No lane relies on what another lane of its wave did an instruction
    // earlier, so from 0x5e4 on the program is right a lane at a time, as every multi-wave
    // program with LDS is translated; the order in which threads win a free block or an output
    // slot is as open on the console (its two waves race) as on the host.
    //
    // The scan is the part that needs a wave of 64, and no exchange between host waves can
    // give it one: the two console waves run different loops for different numbers of rounds,
    // so a group barrier inside either would wait for threads that never come. But the scan is
    // a serial walk that the console only spreads over a wave. Each round takes the next 64
    // blocks: lane i walks i blocks on from the round's first (0x15c-0x1d0, the loop that ends
    // for a lane when `s21 >= v0`) and holds block i, or -1 once the walk passes the heap's
    // end (0x154, 0x1c8); the lanes whose block qualifies (0x214-0x234) take the list slots
    // LDS[4] + `v_mbcnt` (0x24c-0x26c) and store while the slot is below the capacity
    // (0x274-0x288); lane 63 adds `s_bcnt1_i32_b64` of them to LDS[4] (0x2b4-0x2c4) and, if
    // it held a block, the list is not full and the heap not at its end, steps to block 64
    // (0x2d8-0x31c), which `v_readlane_b32 ..., 63` hands the next round as its first
    // (0x32c-0x348). So block n of the walk is lane n % 64 of round n / 64, its list slot is
    // the number of qualifying blocks before it, and the walk goes on, round by round, to the
    // heap's end or to the first round's end at which the count has reached the capacity
    // (blocks that qualify past the capacity are counted and not stored; the clamp at 0x5e8
    // takes the count back). Wave 1's scan (0x34c-0x5d8) is the same downwards with `v0 - 64`
    // for the lane, a signed compare against the first block (0x3f4, 0x468, 0x578) and "used"
    // (0x4b8) for the test.
    //
    // The replacement is that walk, done once by one lane for each console wave (thread 0
    // for wave 0, thread 64 for wave 1; all other threads skip it): the same blocks' tags
    // loaded (each once, where the console's lanes load it up to 64 times over) and no
    // other dword of the heap, the same words to the same LDS dwords, the same final counts.
    // It keeps the console's rounds (an inner loop of 64, an outer one), so no loop runs
    // more often than the console's, which matters where the translation cuts loops short
    // (`lower::LOOP_LIMIT`). It has no cross-lane instruction, and it is itself valid console
    // code with the same result. Registers: it writes v5..v12 and s2, s3, which the code after
    // 0x5dc sets before reading (the console's scan leaves v2, v5..v11, v14, v15 and
    // s2..s7, s14, s18..s25 behind as scratch too); it reads v0, v4, v24, v25 and the heap's
    // descriptor (s8..s11) and touches no other register.
    //
    // Checked outside the translator by interpreting both codes, the console's in waves of 64
    // and the replacement a lane at a time, on well-formed and on arbitrary heaps: LDS after
    // the scan and the heap dwords read are identical, and so are the program's final outputs
    // wherever the order of the atomics is fixed.
    // The program 02384a60fda6f2d0 (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 2880,
        fnv: 0xbb0a_7864_d480_5479,
        from: 0xcc,
        to: 0x5dc,
        every_host: false,
        words: DEFRAG_SCAN,
    },
    // The same program in another build, 22338086ea4c5364: 2880 bytes too, and outside
    // 0xcc..0x5dc its instruction words are those of 02384a60fda6f2d0 but for the payloads of the
    // two `v_nop`s at 0x0 and 0xc. Inside, the compiler ordered independent instructions
    // otherwise: the moves at 0x130/0x138, 0x208/0x20c and 0x3d4/0x3d8 swapped, the operands of
    // `s_and_b64` at 0x230 commuted. So what the replacement reads (v0, v4, v24, v25, s8..s11,
    // set before 0xcc) and what the code after 0x5dc reads of it are the same.
    Code {
        len: 2880,
        fnv: 0xd18d_1f34_9527_02ae,
        from: 0xcc,
        to: 0x5dc,
        every_host: false,
        words: DEFRAG_SCAN,
    },
    // CalcChunkOffsets (the tessellation's compute pass): the mesh dispatch record it writes.
    //
    // A mesh dispatch of the console has one dimension. Its indirect signature is a single
    // mesh argument of 12 bytes (the title's descriptor at 0x1424794E8), its direct call is
    // always (x, 1, 1) (`gctx_dispatch_mesh` 0x14555E640), and the console's mesh programs
    // read the group's x alone: a record means x groups whatever its second and third
    // dwords hold. On the host the same 12 bytes are the three counts of `DispatchMesh`, and
    // the dispatch runs x * y * z groups. The host reads the record itself, so the rule
    // "x groups" can be kept only where a record is written. Every writer of mesh records
    // stores (x, 1, 1) (the batch cull's InitArgs; the frame heap's defaults, the title's
    // constant at 0x14615D5E0) but this program: at 0x24c it stores v[4:7] = (the groups of
    // the three chunk sizes summed at 0x224, 0, 0, 0), the record
    // `pass_meshlet_tess_draw_groups_q` 0x14325B330 executes, which on the host is a dispatch
    // of x * 0 * 0 groups: every tessellated draw empty.
    //
    // The replacement stores (x, 1, 1, 0): the two moves of 0 into v5 and v6 at 0x1c4 and
    // 0x1c8 become moves of 1. Nothing reads v5 or v6 between them and the store at 0x24c
    // (the stores at 0x230-0x240 take v[14:17], v[0:3] and v[10:13]), and v7, the record's
    // fourth dword, stays 0. On the console the code is as valid and draws the same.
    // The program 792af18f4ca4c474 (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 768,
        fnv: 0x89a2_528d_b866_59d0,
        from: 0x1c4,
        to: 0x1cc,
        every_host: true,
        words: &[
            0x7E0A_0281, // 1c4 v_mov_b32 v5, 1
            0x7E0C_0281, // 1c8 v_mov_b32 v6, 1
        ],
    },
    // PS_PedTexturedCutOutTint_Zero, ten builds: the console's lowering of rasterizer-ordered
    // views (primitive-ordered pixel shading). Their stage word SPI_SHADER_PGM_RSRC2_PS (stage
    // data +0x128) has LOAD_COLLISION_WAVEID (bit 25) set, the only ten of the title's pixel
    // programs with it, so the hardware loads the collision wave id into s18, the register
    // after the user registers. The stretch (`POPS_NOTHING_TO_WAIT_FOR`, at 0x2d3c in the
    // builds of 12,544 bytes of code and at 0x2f94 in those of 13,120; the same words in all
    // ten) decodes it: bits 28-29 the packer, written to HW_REG_POPS_PACKER (+0x50); bits 0-9
    // the wave's own id; bits 16-25 the newest earlier wave that covers a pixel of this one;
    // bit 31 whether there is one. With bit 31 clear, s[0:1] = EXEC (+0x54) and the branch at
    // +0x80 skips the wait; else, unless the newest overlapped wave has already gone, the wave
    // sleeps at +0x84 and reads src_pops_exiting_wave_id (operand 239) until it has. Behind
    // the stretch the program reads and writes three UAVs at the pixel (the images of the
    // table at 0x1de0, 0x1e00, 0x1e60: loads with glc dlc, stores with glc) and sends
    // MSG_ORDERED_PS_DONE.
    //
    // The host has neither value, and the translator refuses both. The replacement decodes
    // the collision wave id 1 (wave 1, packer 0, nothing overlapping: bit 31 clear) and reads
    // 1 for the exiting wave. For a wave that has nothing to wait for, that is the title's own
    // path: s[0:1] = EXEC, the branch skips the wait. What differs is only in values nothing
    // reads behind the stretch: s1, s2, s4, s5, SCC and the packer's field (s[0:1], s[4:5] and
    // VCC are written right after it, s[2:3] before any read on either way on, the fall-through
    // and the branch to the end of the section). The exiting id is 1 and not 0 so that the
    // loop, if it were entered, would leave after one round (1 + !1 = 0xffffffff is above
    // s5 = 0 + !1); with 0 it would never leave.
    //
    // Every wave so runs the section at once, with no wait of its own: the ordering the
    // console's wait gives comes from the three UAVs declared rasterizer ordered
    // (`by_hash::ORDERED_VIEWS`), under which the host orders the accesses of overlapping
    // fragments at one pixel in primitive order.
    // The program 8c5ae9ea0f2158eb (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 12544,
        fnv: 0xc0b5_fee4_8189_eac6,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, a76619e2dcb45652.
    Code {
        len: 12544,
        fnv: 0x0d3d_a701_c314_2bfc,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, aafcf40b30b9df18.
    Code {
        len: 12544,
        fnv: 0x9dae_2159_b3ba_f2da,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, c1dacd75698a5db8.
    Code {
        len: 12544,
        fnv: 0x360c_f888_fda3_ba53,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, c94ff21793ffd81e.
    Code {
        len: 12544,
        fnv: 0xb9e3_5213_7512_6957,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, f0296ce9fbe481cb.
    Code {
        len: 12544,
        fnv: 0x6e52_c079_642e_05b6,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, 09cee52e3ebbdf51.
    Code {
        len: 13120,
        fnv: 0xafe8_a8de_c021_bf16,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, 1b1bee1ab00a82b5.
    Code {
        len: 13120,
        fnv: 0x666d_e27d_4f9d_bbb1,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, 5ac9e7769a54e90c.
    Code {
        len: 13120,
        fnv: 0x05f9_7ee1_33cf_94b3,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, bb3f113d13bd2788.
    Code {
        len: 13120,
        fnv: 0x3865_f318_9dcb_baa7,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // PS_VoxelizeVisiblity: v56 is a park for scalars, lanes 0-4 (`v_writelane_b32` /
    // `v_readlane_b32`, and no other instruction names v56). The lane mask s[34:35] is parked
    // in lanes 3 and 4 at 0xa18/0xa38 and taken back at 0xe44/0xe4c; later, in the block
    // 0x2dac-0x31f0, which only the fall-through enters and leaves (no branch from outside
    // lands in 0x2dfc-0x3188 and none inside leaves it), s59 alone is parked in lane 3
    // (0x2df8) and taken back (0x3184). Where the two ways meet behind that block (0x3378),
    // the translator holds lane 3 as a mask on one edge and an opaque scalar on the other, and
    // refuses the program at 0x1020 ("an opaque lane mask"), though nothing reads lane 3 after
    // 0x3184 (the only later read of v56 is lane 0, at 0x3c6c, and no branch goes back to
    // 0xe44).
    //
    // The replacement parks s59 in lane 5, which no instruction of the program writes or
    // reads: the lane operand of the `v_writelane_b32` at 0x2df8 (its second word, 0x2dfc) and
    // of the `v_readlane_b32` at 0x3184 (0x3188). The write dominates the read and nothing
    // between writes lane 5, so s59 comes back the same, and lane 3 keeps the mask's low word,
    // which nothing reads either. On the console the code is as valid and does the same. The
    // stretch is every word from 0x2df8 to 0x3188 (whole instructions, from the
    // `v_writelane_b32` to the `v_readlane_b32`), the title's but those two.
    // The program 405bfb31f54125ae (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 17024,
        fnv: 0xa936_ffd2_ae90_59be,
        from: 0x2df8,
        to: 0x318c,
        every_host: true,
        words: &[
                0xD761_0038, // 2df8 v_writelane_b32 v56, s59 (the lane in the next word)
                0x0001_0A3B, // 2dfc the lane of v_writelane_b32 v56, s59 at 0x2df8: 5 (3 in the title's code)
                0xF408_1504, // 2e00 s_load_dwordx4 s[84:87], s[8:9], 0x000060
                0xFA00_0060, // 2e04
                0x812E_FF68, // 2e08 s_add_i32 s46, s104, lit(0x00000850)
                0x0000_0850, // 2e0c
                0xBE80_045E, // 2e10 s_mov_b64 s[0:1], s[94:95]
                0xBF8C_C07F, // 2e14 s_waitcnt lgkmcnt(0)
                0xF430_052A, // 2e18 s_buffer_load_dwordx16 s[20:35], s[84:87], s31
                0x3E00_0000, // 2e1c
                0xF430_0C2A, // 2e20 s_buffer_load_dwordx16 s[48:63], s[84:87], s92
                0xB800_0000, // 2e24
                0xBF8C_C07F, // 2e28 s_waitcnt lgkmcnt(0)
                0x7E10_0218, // 2e2c v_mov_b32 v8, s24
                0x0210_1014, // 2e30 v_cndmask_b32 v8, s20, v8, vcc
                0xD501_0008, // 2e34 v_cndmask_b32 v8, v8, s28, s[2:3]
                0x0008_3908, // 2e38
                0xD501_0008, // 2e3c v_cndmask_b32 v8, v8, s32, s[4:5]
                0x0010_4108, // 2e40
                0xD501_0008, // 2e44 v_cndmask_b32 v8, v8, s48, s[6:7]
                0x0018_6108, // 2e48
                0xF430_092A, // 2e4c s_buffer_load_dwordx16 s[36:51], s[84:87], s46
                0x5C00_0000, // 2e50
                0xD501_0008, // 2e54 v_cndmask_b32 v8, v8, s52, s[18:19]
                0x0048_6908, // 2e58
                0xD501_0008, // 2e5c v_cndmask_b32 v8, v8, s56, s[12:13]
                0x0030_7108, // 2e60
                0xD501_0008, // 2e64 v_cndmask_b32 v8, v8, s60, s[16:17]
                0x0040_7908, // 2e68
                0xF430_0D2A, // 2e6c s_buffer_load_dwordx16 s[52:67], s[84:87], s88
                0xB000_0000, // 2e70
                0xBF8C_C07F, // 2e74 s_waitcnt lgkmcnt(0)
                0xBEC2_047E, // 2e78 s_mov_b64 s[66:67], exec
                0x3412_1084, // 2e7c v_lshlrev_b32 v9, 4, v8
                0x7E10_0238, // 2e80 v_mov_b32 v8, s56
                0x0210_1034, // 2e84 v_cndmask_b32 v8, s52, v8, vcc
                0xD501_0008, // 2e88 v_cndmask_b32 v8, v8, s60, s[2:3]
                0x0008_7908, // 2e8c
                0xD501_0008, // 2e90 v_cndmask_b32 v8, v8, s64, s[4:5]
                0x0010_8108, // 2e94
                0xBEC0_047E, // 2e98 s_mov_b64 s[64:65], exec
                0xD501_0008, // 2e9c v_cndmask_b32 v8, v8, s36, s[6:7]
                0x0018_4908, // 2ea0
                0xD501_0008, // 2ea4 v_cndmask_b32 v8, v8, s40, s[18:19]
                0x0048_5108, // 2ea8
                0xD501_0008, // 2eac v_cndmask_b32 v8, v8, s44, s[12:13]
                0x0030_5908, // 2eb0
                0xD501_0008, // 2eb4 v_cndmask_b32 v8, v8, s48, s[16:17]
                0x0040_6108, // 2eb8
                0x341C_1085, // 2ebc v_lshlrev_b32 v14, 5, v8
                0x7E28_0509, // 2ec0 v_readfirstlane_b32 s20, v9
                0x7DA4_1214, // 2ec4 v_cmpx_eq_u32 exec, s20, v9
                0xBEC4_047E, // 2ec8 s_mov_b64 s[68:69], exec
                0xBEC6_047E, // 2ecc s_mov_b64 s[70:71], exec
                0x7E30_050E, // 2ed0 v_readfirstlane_b32 s24, v14
                0x7DA4_1C18, // 2ed4 v_cmpx_eq_u32 exec, s24, v14
                0xF408_0F07, // 2ed8 s_load_dwordx4 s[60:63], s[14:15], s20
                0x2800_0000, // 2edc
                0xF40C_0D31, // 2ee0 s_load_dwordx8 s[52:59], s[98:99], s24
                0x3000_0000, // 2ee4
                0xBF8C_C07F, // 2ee8 s_waitcnt lgkmcnt(0)
                0xBF80_0000, // 2eec s_nop 0x0000
                0xBF80_0000, // 2ef0 s_nop 0x0000
                0xF080_010A, // 2ef4 image_sample v8, [v28,v29], s[52:59], s[60:63] dim:SQ_RSRC_IMG_2D
                0x01ED_081C, // 2ef8
                0x0000_001D, // 2efc
                0xBEC6_3A46, // 2f00 s_andn2_wrexec_b64 s[70:71], s[70:71]
                0xBF89_FFF2, // 2f04 s_cbranch_execnz label_2ED0
                0xBEFE_0444, // 2f08 s_mov_b64 exec, s[68:69]
                0xBEC2_3A42, // 2f0c s_andn2_wrexec_b64 s[66:67], s[66:67]
                0xBF89_FFEB, // 2f10 s_cbranch_execnz label_2EC0
                0xBEFE_0440, // 2f14 s_mov_b64 exec, s[64:65]
                0xF430_112A, // 2f18 s_buffer_load_dwordx16 s[68:83], s[84:87], s88
                0xB000_0000, // 2f1c
                0x7E12_0219, // 2f20 v_mov_b32 v9, s25
                0xF430_0D2A, // 2f24 s_buffer_load_dwordx16 s[52:67], s[84:87], s92
                0xB800_0000, // 2f28
                0xBE98_047E, // 2f2c s_mov_b64 s[24:25], exec
                0x0212_1215, // 2f30 v_cndmask_b32 v9, s21, v9, vcc
                0xBE94_047E, // 2f34 s_mov_b64 s[20:21], exec
                0xD501_0009, // 2f38 v_cndmask_b32 v9, v9, s29, s[2:3]
                0x0008_3B09, // 2f3c
                0xD501_0009, // 2f40 v_cndmask_b32 v9, v9, s33, s[4:5]
                0x0010_4309, // 2f44
                0xBF8C_C07F, // 2f48 s_waitcnt lgkmcnt(0)
                0x7E1C_0249, // 2f4c v_mov_b32 v14, s73
                0xD501_0009, // 2f50 v_cndmask_b32 v9, v9, s53, s[6:7]
                0x0018_6B09, // 2f54
                0x021C_1C45, // 2f58 v_cndmask_b32 v14, s69, v14, vcc
                0xD501_0009, // 2f5c v_cndmask_b32 v9, v9, s57, s[18:19]
                0x0048_7309, // 2f60
                0xD501_000E, // 2f64 v_cndmask_b32 v14, v14, s77, s[2:3]
                0x0008_9B0E, // 2f68
                0xD501_0009, // 2f6c v_cndmask_b32 v9, v9, s61, s[12:13]
                0x0030_7B09, // 2f70
                0xD501_000E, // 2f74 v_cndmask_b32 v14, v14, s81, s[4:5]
                0x0010_A30E, // 2f78
                0xD501_0009, // 2f7c v_cndmask_b32 v9, v9, s65, s[16:17]
                0x0040_8309, // 2f80
                0xD501_000E, // 2f84 v_cndmask_b32 v14, v14, s37, s[6:7]
                0x0018_4B0E, // 2f88
                0xD501_000E, // 2f8c v_cndmask_b32 v14, v14, s41, s[18:19]
                0x0048_530E, // 2f90
                0xD501_000E, // 2f94 v_cndmask_b32 v14, v14, s45, s[12:13]
                0x0030_5B0E, // 2f98
                0xD501_000F, // 2f9c v_cndmask_b32 v15, v14, s49, s[16:17]
                0x0040_630E, // 2fa0
                0x341C_1284, // 2fa4 v_lshlrev_b32 v14, 4, v9
                0x341E_1E85, // 2fa8 v_lshlrev_b32 v15, 5, v15
                0xBF80_0000, // 2fac s_nop 0x0000
                0x7E38_050E, // 2fb0 v_readfirstlane_b32 s28, v14
                0x7DA4_1C1C, // 2fb4 v_cmpx_eq_u32 exec, s28, v14
                0xF408_0F07, // 2fb8 s_load_dwordx4 s[60:63], s[14:15], s28
                0x3800_0000, // 2fbc
                0xBE9C_047E, // 2fc0 s_mov_b64 s[28:29], exec
                0xBEA0_047E, // 2fc4 s_mov_b64 s[32:33], exec
                0x7E48_050F, // 2fc8 v_readfirstlane_b32 s36, v15
                0x7DA4_1E24, // 2fcc v_cmpx_eq_u32 exec, s36, v15
                0xF40C_0D31, // 2fd0 s_load_dwordx8 s[52:59], s[98:99], s36
                0x4800_0000, // 2fd4
                0xBF8C_C07F, // 2fd8 s_waitcnt lgkmcnt(0)
                0xBF80_0000, // 2fdc s_nop 0x0000
                0xBF80_0000, // 2fe0 s_nop 0x0000
                0xBF80_0000, // 2fe4 s_nop 0x0000
                0xF080_010A, // 2fe8 image_sample v9, [v26,v27], s[52:59], s[60:63] dim:SQ_RSRC_IMG_2D
                0x01ED_091A, // 2fec
                0x0000_001B, // 2ff0
                0xBEA0_3A20, // 2ff4 s_andn2_wrexec_b64 s[32:33], s[32:33]
                0xBF89_FFF3, // 2ff8 s_cbranch_execnz label_2FC8
                0xBF80_0000, // 2ffc s_nop 0x0000
                0xBEFE_041C, // 3000 s_mov_b64 exec, s[28:29]
                0xBE98_3A18, // 3004 s_andn2_wrexec_b64 s[24:25], s[24:25]
                0xBF89_FFE9, // 3008 s_cbranch_execnz label_2FB0
                0xBEFE_0414, // 300c s_mov_b64 exec, s[20:21]
                0xF430_112A, // 3010 s_buffer_load_dwordx16 s[68:83], s[84:87], s88
                0xB000_0000, // 3014
                0x7E1C_021A, // 3018 v_mov_b32 v14, s26
                0xF430_0D2A, // 301c s_buffer_load_dwordx16 s[52:67], s[84:87], s92
                0xB800_0000, // 3020
                0xBE94_047E, // 3024 s_mov_b64 s[20:21], exec
                0xBE98_047E, // 3028 s_mov_b64 s[24:25], exec
                0x021C_1C16, // 302c v_cndmask_b32 v14, s22, v14, vcc
                0xD501_000E, // 3030 v_cndmask_b32 v14, v14, s30, s[2:3]
                0x0008_3D0E, // 3034
                0xD501_000E, // 3038 v_cndmask_b32 v14, v14, s34, s[4:5]
                0x0010_450E, // 303c
                0xBF8C_C07F, // 3040 s_waitcnt lgkmcnt(0)
                0x7E1E_024A, // 3044 v_mov_b32 v15, s74
                0xD501_000E, // 3048 v_cndmask_b32 v14, v14, s54, s[6:7]
                0x0018_6D0E, // 304c
                0x021E_1E46, // 3050 v_cndmask_b32 v15, s70, v15, vcc
                0xD501_000E, // 3054 v_cndmask_b32 v14, v14, s58, s[18:19]
                0x0048_750E, // 3058
                0xD501_000F, // 305c v_cndmask_b32 v15, v15, s78, s[2:3]
                0x0008_9D0F, // 3060
                0xD501_000E, // 3064 v_cndmask_b32 v14, v14, s62, s[12:13]
                0x0030_7D0E, // 3068
                0xD501_000F, // 306c v_cndmask_b32 v15, v15, s82, s[4:5]
                0x0010_A50F, // 3070
                0xD501_000E, // 3074 v_cndmask_b32 v14, v14, s66, s[16:17]
                0x0040_850E, // 3078
                0xD501_000F, // 307c v_cndmask_b32 v15, v15, s38, s[6:7]
                0x0018_4D0F, // 3080
                0xD501_000F, // 3084 v_cndmask_b32 v15, v15, s42, s[18:19]
                0x0048_550F, // 3088
                0xD501_000F, // 308c v_cndmask_b32 v15, v15, s46, s[12:13]
                0x0030_5D0F, // 3090
                0xD501_0010, // 3094 v_cndmask_b32 v16, v15, s50, s[16:17]
                0x0040_650F, // 3098
                0x341E_1C84, // 309c v_lshlrev_b32 v15, 4, v14
                0x3420_2085, // 30a0 v_lshlrev_b32 v16, 5, v16
                0xBF80_0000, // 30a4 s_nop 0x0000
                0x7E2C_050F, // 30a8 v_readfirstlane_b32 s22, v15
                0x7DA4_1E16, // 30ac v_cmpx_eq_u32 exec, s22, v15
                0xF408_1707, // 30b0 s_load_dwordx4 s[92:95], s[14:15], s22
                0x2C00_0000, // 30b4
                0xBE9C_047E, // 30b8 s_mov_b64 s[28:29], exec
                0xBEA0_047E, // 30bc s_mov_b64 s[32:33], exec
                0x7E2C_0510, // 30c0 v_readfirstlane_b32 s22, v16
                0x7DA4_2016, // 30c4 v_cmpx_eq_u32 exec, s22, v16
                0xF40C_1531, // 30c8 s_load_dwordx8 s[84:91], s[98:99], s22
                0x2C00_0000, // 30cc
                0xBF8C_C07F, // 30d0 s_waitcnt lgkmcnt(0)
                0xBF80_0000, // 30d4 s_nop 0x0000
                0xBF80_0000, // 30d8 s_nop 0x0000
                0xBF80_0000, // 30dc s_nop 0x0000
                0xF080_0108, // 30e0 image_sample v14, v[12:13], s[84:91], s[92:95] dim:SQ_RSRC_IMG_2D
                0x02F5_0E0C, // 30e4
                0xBEA0_3A20, // 30e8 s_andn2_wrexec_b64 s[32:33], s[32:33]
                0xBF89_FFF4, // 30ec s_cbranch_execnz label_30C0
                0xBEFE_041C, // 30f0 s_mov_b64 exec, s[28:29]
                0xBE98_3A18, // 30f4 s_andn2_wrexec_b64 s[24:25], s[24:25]
                0xBF89_FFEB, // 30f8 s_cbranch_execnz label_30A8
                0xBEFE_0414, // 30fc s_mov_b64 exec, s[20:21]
                0x7E18_021B, // 3100 v_mov_b32 v12, s27
                0x7E1A_024B, // 3104 v_mov_b32 v13, s75
                0xBEDE_0400, // 3108 s_mov_b64 s[94:95], s[0:1]
                0x0218_1817, // 310c v_cndmask_b32 v12, s23, v12, vcc
                0x021A_1A47, // 3110 v_cndmask_b32 v13, s71, v13, vcc
                0xD501_000C, // 3114 v_cndmask_b32 v12, v12, s31, s[2:3]
                0x0008_3F0C, // 3118
                0xD501_000D, // 311c v_cndmask_b32 v13, v13, s79, s[2:3]
                0x0008_9F0D, // 3120
                0xBE82_047E, // 3124 s_mov_b64 s[2:3], exec
                0xD501_000C, // 3128 v_cndmask_b32 v12, v12, s35, s[4:5]
                0x0010_470C, // 312c
                0xD501_000D, // 3130 v_cndmask_b32 v13, v13, s83, s[4:5]
                0x0010_A70D, // 3134
                0xD501_000C, // 3138 v_cndmask_b32 v12, v12, s55, s[6:7]
                0x0018_6F0C, // 313c
                0xD501_000D, // 3140 v_cndmask_b32 v13, v13, s39, s[6:7]
                0x0018_4F0D, // 3144
                0xD501_000C, // 3148 v_cndmask_b32 v12, v12, s59, s[18:19]
                0x0048_770C, // 314c
                0xD501_000D, // 3150 v_cndmask_b32 v13, v13, s43, s[18:19]
                0x0048_570D, // 3154
                0xD501_000C, // 3158 v_cndmask_b32 v12, v12, s63, s[12:13]
                0x0030_7F0C, // 315c
                0xD501_000D, // 3160 v_cndmask_b32 v13, v13, s47, s[12:13]
                0x0030_5F0D, // 3164
                0xBE8C_047E, // 3168 s_mov_b64 s[12:13], exec
                0xD501_000C, // 316c v_cndmask_b32 v12, v12, s67, s[16:17]
                0x0040_870C, // 3170
                0xD501_000F, // 3174 v_cndmask_b32 v15, v13, s51, s[16:17]
                0x0040_670D, // 3178
                0x341A_1884, // 317c v_lshlrev_b32 v13, 4, v12
                0x341E_1E85, // 3180 v_lshlrev_b32 v15, 5, v15
                0xD760_003B, // 3184 v_readlane_b32 s59, v56, 5 (3 in the title's code)
                0x0001_0B38, // 3188
        ],
    },
    // CS_TV_Tiled (transmission volumetrics for water): thread groups of 8x8, one console
    // wave; v0, v1 the thread's x and y in the tile. The lanes taken out of EXEC on the way in
    // (outside the image at 0x94; the dry pixels at 0x128, by the test of the two gathers at
    // 0x118 with s6, which store nothing; and at 0x1f0 the lanes whose four texels picked at
    // 0x130-0x148 are all zero, which have stored their defaults at 0x1d4-0x1e4) are never put
    // back but for the wave sums of 0x570-0x6f0, which touch no LDS; each of those
    // `s_cbranch_execz` goes to the `s_endpgm` at 0x3834. So
    // from 0x1f0 (`s_andn2_b64 exec`) EXEC holds the tile's water lanes, or a part of them, at
    // every LDS access below. The tile's shared words: at 0x21c-0x238 thread 0 alone
    // (`v_or_b32 v19, v1, v0`, `v_cmpx_eq_u32 exec, 0, v19` at 0x224, EXEC put back from
    // s[10:11] at 0x238) writes LDS[0] = 0 and LDS[4] = -1 (`ds_write2_b32` at 0x230): the
    // identities of the `ds_max_u32` into LDS[0] at 0x440 and the `ds_min_u32` into LDS[4] at
    // 0x408, whose values are the f16 of a depth over the lane's y and x bytes (0x39c,
    // 0x3ec-0x3fc, 0x434-0x43c). The `ds_read2_b32` at 0x4c4 reads both words back, and
    // 0x4fc-0x530 pick the max lane and the min lane by those coordinate bytes. Nothing else
    // in the program touches LDS.
    //
    // When thread 0 of a tile is a dry pixel and other lanes are water, nothing writes the two
    // words: the min, the max and the two lanes picked from them come from whatever the memory
    // held, which on the host is undefined (a group's shared memory starts with no value). The
    // replacement is the `v_cmpx` at 0x224, so that every water lane writes the same two
    // constants to the same two dwords: the title's initial values in every tile that goes on
    // to use them, since EXEC at 0x408, 0x440 and 0x4c4 is a part of EXEC at 0x230. Nothing
    // between 0x224 and 0x238 reads EXEC but the store, v19 and v20 are written again at 0x24c
    // and 0x254 before any read, and the `v_cmpx` writes no other register. Where thread 0 is
    // water the words get the values they got before. On the console the code is as valid and
    // gives the same words.
    // The program 5dc3b25986622949 (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 14528,
        fnv: 0xdd96_a4a9_16a1_62b7,
        from: 0x224,
        to: 0x228,
        every_host: true,
        words: &[
            0xBF80_0000, // 224 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    // TV_Tiled_LocalLights 6f225b641c5b0708: the same tile and the same words as
    // CS_TV_Tiled 5dc3b25986622949 above. EXEC holds the water lanes from 0x200
    // (`s_andn2_b64 exec`; the lanes taken out on the way in are put back only for the wave
    // sums of 0x580-0x700, which touch no LDS, and their `s_cbranch_execz` go to the
    // `s_endpgm` at 0x5794); thread 0 alone (`v_cmpx_eq_u32 exec, 0, v19` at 0x238, EXEC put
    // back at 0x24c) writes LDS[0] = 0 and LDS[4] = -1 (0x244); `ds_min_u32` at 0x41c,
    // `ds_max_u32` at 0x454, `ds_read2_b32` at 0x4e4, the lanes picked by the coordinate bytes
    // from 0x520. The replacement is the `v_cmpx` at 0x238, for the same reason; v19 and v20
    // are written again at 0x260 and 0x268.
    Code {
        len: 22592,
        fnv: 0x8ea4_3934_218a_8a8f,
        from: 0x238,
        to: 0x23c,
        every_host: true,
        words: &[
            0xBF80_0000, // 238 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    // TV_Tiled_LocalLights 6f225b641c5b0708 again (a second stretch of the same code): the loop
    // over the light bits of one word, 0x3038-0x48bc, inside the loop over the words
    // 0x2f50-0x48c4 ([`WHOLE`]). On entry s0 is the word's bits in range (0x301c: the
    // exchanged first-lane read at 0x3018 ANDed with the wave OR at 0x2fe4), and the compiler
    // carries the bits still to visit through a VGPR: `v_mov_b32 v105, s0` (0x3030) or
    // `v_mov_b32 v105, s6` (0x3038, s6 = s89 ^ s88 from 0x48b4) and back with
    // `v_readfirstlane_b32 s88, v105` (0x3040). The loop ends when one bit is left
    // (`s_cmp_eq_u32 s88, s89`, 0x48b8; s89 = 1 << ff1(s88), 0x3048-0x3050), after at most 32
    // rounds. EXEC at 0x3030 and 0x3038 is the lanes of the region at 0x2ea4 (none taken out
    // until 0x3058; 0x48b0 puts back EXEC of 0x3044), never empty there, so the console's s88
    // is s0, then s6: scalars of the wave. On a host of 32-lane waves the read at 0x3040 stands
    // where not every lane runs and is the host wave's own first lane; a host wave with no lane
    // of the region (the other one has them, or the region's lanes skip at 0x3028 when s0 is 0
    // while the others go round) reads a thread whose v105 the v_movs never wrote. Its s88
    // then never changes, and unless that stale number has one bit set the loop goes to the
    // iteration limit and the wave leaves the program before its stores at 0x5774-0x578c.
    // The replacement moves the scalar itself: s_mov_b32 s88, s0 and s88, s6 in place of the
    // two v_movs, and no read at 0x3040. v105 is written again at 0x3054 under the same EXEC
    // before any other read (0x3058; 0x4880 on), so no lane's v105 changes for anything that
    // reads it. On the console the code gives the same s88.
    Code {
        len: 22592,
        fnv: 0x8ea4_3934_218a_8a8f,
        from: 0x3030,
        to: 0x3044,
        every_host: false,
        words: &[
            0xBED8_0300, // 3030 s_mov_b32 s88, s0 (v_mov_b32 v105, s0 in the title's code)
            0xBF82_0002, // 3034 s_branch 2 (to 0x3040, as in the title's code)
            0xBED8_0306, // 3038 s_mov_b32 s88, s6 (v_mov_b32 v105, s6)
            // 303c s_nop 0; 3040 s_nop 0 (v_readfirstlane_b32 s88, v105)
        ],
    },
    // CS_TransmissionVolumetrics 6871d6e4b3ac9a10, the transmission volumetrics for water
    // run over the whole half-size image (8x8 groups, one console wave, group ids x and y
    // from s7 and s8), where CS_TV_Tiled 5dc3b25986622949 runs over a tile list: the title
    // dispatches it directly at ceil(W/8) x ceil(H/8) of the half-size image (140x79 at a
    // render size of 2227x1252). Each lane gathers two depths at 0xc0
    // and 0xc8: table +0x160 (the water depth) and +0x100 (a 1x1 fallback texture in the
    // runs looked at). At 0x100 the lanes whose first gather is all zero branch to 0x108; of them those
    // whose second is all zero too store their defaults at 0x178-0x180 and leave, the rest
    // run the first copy of the body (0x194 to 0x587c); the other lanes, those with water,
    // run the second copy (from 0x5880, EXEC from `s_andn2_b64 exec, s[80:81]`). The two
    // copies are the same code. Each begins as CS_TV_Tiled's tile does: thread 0 alone
    // (`v_or_b32 v20, v1, v0`, `v_cmpx_eq_u32 exec, 0, v20`, EXEC put back from s[14:15]
    // after the store) writes LDS[0] = 0 and LDS[4] = -1 (`ds_write2_b32`, 0x1cc and
    // 0x58c4), the identities of the `ds_min_u32` into LDS[4] (0x3c0, 0x5ac0) and the
    // `ds_max_u32` into LDS[0] (0x414, 0x5b18), and the `ds_read2_b32` (0x4b4, 0x5ba8)
    // reads both back to pick the group's min and max lanes. Nothing else touches LDS.
    //
    // A group whose thread 0 is a dry pixel and whose other lanes are water runs the second
    // copy with nothing having written the two words: the min, the max and the lanes picked
    // come from undefined memory, and the group's texels of the transmission data are
    // wrong (CS_Transmission cad2edef5ecea3ba then finds no weight at its taps and writes
    // black 16x16 blocks of render pixels along the waterline). The replacement is each
    // `v_cmpx`, as for CS_TV_Tiled: every lane of the copy writes the same two constants
    // to the same two dwords before its `ds_min`/`ds_max`, since EXEC at those is a part of
    // EXEC at the store. The first copy has no lanes where the second gather reads a zero
    // texture, so no group runs both copies and inherits words from the other; where thread
    // 0 runs the copy the words are those it wrote before. v19 and v20 are written again
    // before any read (0x1d8 and 0x1e0; 0x5934 and 0x5a88), the `v_cmpx` writes no other
    // register, and nothing between it and the EXEC restore reads EXEC but the store.
    Code {
        len: 44800,
        fnv: 0x19f9_5310_bb6c_3a94,
        from: 0x1c0,
        to: 0x1c4,
        every_host: true,
        words: &[
            0xBF80_0000, // 1c0 s_nop 0 (v_cmpx_eq_u32 exec, 0, v20 in the title's code)
        ],
    },
    // CS_TransmissionVolumetrics 6871d6e4b3ac9a10 again: the second copy's thread 0 store.
    Code {
        len: 44800,
        fnv: 0x19f9_5310_bb6c_3a94,
        from: 0x58b8,
        to: 0x58bc,
        every_host: true,
        words: &[
            0xBF80_0000, // 58b8 s_nop 0 (v_cmpx_eq_u32 exec, 0, v20 in the title's code)
        ],
    },
    // CS_TransmissionVolumetrics_VolumePortalsOnly a10179ab7eda0dc3: the same program with
    // the same two copies and the same words (first copy `v_cmpx_eq_u32 exec, 0, v19` at
    // 0x1c0 before the `ds_write2_b32` at 0x1cc, v19 and v20 written again at 0x1e0 and
    // 0x1e8; second copy from 0x5714, the `v_cmpx` at 0x5728 before the store at 0x5734, v19
    // and v20 written again at 0x5748 and 0x57b8). The replacement is each `v_cmpx`, for the
    // same reason.
    Code {
        len: 44032,
        fnv: 0x3167_8bb5_96b1_579e,
        from: 0x1c0,
        to: 0x1c4,
        every_host: true,
        words: &[
            0xBF80_0000, // 1c0 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    Code {
        len: 44032,
        fnv: 0x3167_8bb5_96b1_579e,
        from: 0x5728,
        to: 0x572c,
        every_host: true,
        words: &[
            0xBF80_0000, // 5728 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    // VS_WaterResolveTiled_Variant 24abbd85477b8da6, the vertex program of the four water surface
    // draws (PS_ResolveDeferred_0..3): six vertices for each 128x128 block of the screen, the
    // block the vertex number / 6, two triangles that cover it. The corner comes from bits 1
    // and 0 of the vertex number, after `v_cndmask_b32 v0, v0, v7, vcc` at 0x1d8 adds 2 to it
    // (v7 = v0 + 2 at 0x1a4) for the vertices whose place in the block, v3 = v0 - 6 * block at
    // 0x1c8, is above 2 (`v_cmp_lt_u32 vcc, 2, v3` at 0x1cc): places 0..5 take the corners of
    // vertex numbers 0, 1, 2, 5, 6, 7 of the block's start, and the two triangles cover the
    // block. The translation rebuilds vcc at 0x1cc from the mask tests whose results vcc held
    // before (a chain of i1 selects over the block masks' bits and the user data flags, which
    // reduces to the compare wherever a lane reaches it), and the host runs it as if the compare
    // were false: in PIX's vertex outputs of a capture (frame at 2304x1296, the first of the four
    // draws, 1188 vertices) places 3..5 take the corners of numbers 3, 4, 5, the second triangle
    // of each block crosses the first, and half-blocks along a diagonal are never covered: the
    // water's stencil and colour have diamond and rectangle holes there.
    //
    // The replacement computes the same number without vcc: v3 = ((place + 1) >> 1) & 2 (2 for
    // places 3, 4, 5, 0 for 0, 1, 2) added to v0, with 6 * block as one `v_mul_u32_u24` (the
    // block is below 2^24) in place of the shift and `v_lshl_add_u32`, so that the stretch keeps
    // its length. The other instructions are the title's, in its order but the block product
    // before the second `v_rcp_f32` that reuses v4. vcc and v7 are read nowhere after 0x1d8, and
    // v3 and v4 are written again before any other read (0x1dc and 0x1d0).
    Code {
        len: 704,
        fnv: 0x38bf_6bf8_a176_2414,
        from: 0x1a4,
        to: 0x1dc,
        every_host: true,
        words: &[
            0x7E0A_540F, // 1a4 v_rcp_f32 v5, s15 (the title's at 0x1a8)
            0x7E02_0D01, // 1a8 v_cvt_f32_u32 v1, v1 (0x1ac)
            0x7E04_0D02, // 1ac v_cvt_f32_u32 v2, v2 (0x1b0)
            0x2C06_0682, // 1b0 v_lshrrev_b32 v3, 2, v3 (0x1b4): the block
            0x1608_0686, // 1b4 v_mul_u32_u24 v4, 6, v3 (0x1b8 and 0x1bc: 6 * block)
            0x4C06_0900, // 1b8 v_sub_nc_u32 v3, v0, v4 (0x1c8: the place in the block)
            0x7E08_540E, // 1bc v_rcp_f32 v4, s14 (0x1c4)
            0x4A06_0681, // 1c0 v_add_nc_u32 v3, 1, v3
            0x2C06_0681, // 1c4 v_lshrrev_b32 v3, 1, v3
            0x3606_0682, // 1c8 v_and_b32 v3, 2, v3
            0x4A00_0700, // 1cc v_add_nc_u32 v0, v0, v3 (0x1d8, without vcc and v7)
            0x0E08_08FF, // 1d0 v_mul_legacy_f32 v4, lit(0x43800000), v4 (0x1d0)
            0x4380_0000, // 1d4
            // 1d8 s_nop 0
        ],
    },
    // Water tile-list allocation pass (0x1aa247ed3653b616): replace lane-elected ballot
    // allocation with per-lane atomic allocation of 1 slot so split Wave32 halves never collide
    // on reserved slot ranges. Each hunk writes only synthetic nop/mov words, leaving the
    // surrounding atomic, branch, wait, and load instructions untouched in place.
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x6c8,
        to: 0x6cc,
        every_host: false,
        words: &[0xBF80_0000], // s_nop 0 (drop single-lane election)
    },
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x6d0,
        to: 0x6d4,
        every_host: false,
        words: &[0xBE82_0381], // s_mov_b32 s2, 1 (per-lane add of 1)
    },
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x6e8,
        to: 0x6f0,
        every_host: false,
        words: &[0x7E0C_0280, 0xBF80_0000], // v_mov_b32 v6, 0; s_nop 0
    },
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x6f4,
        to: 0x700,
        every_host: false,
        words: &[0xBE82_0380, 0x7E0A_0305, 0xBF80_0000], // s_mov_b32 s2, 0; v_mov_b32 v5, v5; s_nop 0
    },
    // Second tile-list allocation in 0x1aa247ed3653b616 (same synthetic per-lane transform).
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x72c,
        to: 0x730,
        every_host: false,
        words: &[0xBF80_0000], // s_nop 0
    },
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x734,
        to: 0x738,
        every_host: false,
        words: &[0xBE82_0381], // s_mov_b32 s2, 1
    },
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x754,
        to: 0x75c,
        every_host: false,
        words: &[0x7E0C_0280, 0xBF80_0000], // v_mov_b32 v6, 0; s_nop 0
    },
    Code {
        len: 2112,
        fnv: 0x377a_8d97_4fb8_631f,
        from: 0x760,
        to: 0x76c,
        every_host: false,
        words: &[0xBE83_0380, 0x7E0A_0305, 0xBF80_0000], // s_mov_b32 s3, 0; v_mov_b32 v5, v5; s_nop 0
    },
    // The shadow-mask atlas of the ray-traced local shadows' constant-cost path (issue #2806):
    // 8x8 tiles of bytes that the tiled lighting (TL_PS_*, e.g. 1cd9bc634417a981) reads as a
    // plain visibility, byte / 255 (or two 4-bit ones), and that the passes of that path write
    // as `min(class, 3) << 6 | round(63 sqrt(v))` and read back the same way. A fully shadowed
    // pixel (class 3, value 0: 0xC0) is then lit at 192/255, so in tiles with an atlas block the
    // shadow is lost and only the tiles whose table entry is 0 stay dark: the 16x16 screen-pixel
    // blocks around local lights at `rt_local_shadows` medium and above. The layer's layout is
    // `round(63 sqrt(v)) << 2 | min(class, 3)`, which the lighting reads to within 3/255 of
    // sqrt(v), and every writer and reader of the atlas takes it: the seven replacements of the
    // path (shaders/replace: 96ccb14ef981fd85, 0e64f14fae060d04, 002e93a6cc2aa355,
    // 07c93bfb77fecebb, dbdbf36298727135, b1eb5db361c10621, c07823591d4c66c0) and the two
    // translated programs below. Found by the instructions the layout is made of, in every
    // compute program the title built in a run at that setting: the store
    // `v_fma_f32 x, 63.0, sqrt, 0.5` / `v_min_u32 c, 3, k` / `v_lshl_or_b32 d, c, 6, x` (those
    // eight programs and no other) and the read `v_and_b32 v, 63, b` / `v_bfe_u32 b, b, 6, 2`
    // (the seven replaced ones). Two translated programs also store `round(63 sqrt(v))` alone,
    // class 0 (below): e6ac855a4cddb16d beside its encoded store, and eb9a057a81d18c42 only.
    // Every `v_fma_f32 x, 63.0, y, 0.5` of a `v_sqrt_f32` result among those programs is in one
    // of these nine.
    //
    // eb9a057a81d18c42, CS_TraceShadowRays_ScreenSpaceOnlyFullRes: it binds the atlas at table 1
    // +0x160 and its twin at +0x140 (`s_load_dwordx8` at 0x63f0 and 0x6344) and stores into both,
    // at 0x6404 and 0x6410, `v[5:8]`: v5 = `v_cvt_u32_f32` of `v_fma_f32 v5, 63.0, sqrt, 0.5`
    // (0x60d0-0x60ec), copied to v6..v8 (0x63b8-0x63d0) and not written in between. That is
    // `round(63 sqrt(v))` with class 0, the console's layout with no class bits; in the layer's it
    // is that value << 2. The stretch 0x60d8..0x60f0 makes room for the shift: of its two
    // `s_mov_b64 .., exec` (0x60d8 into s[36:37], 0x60dc into s[6:7]), which save the same exec,
    // the second goes, and its one read, `s_mov_b64 exec, s[6:7]` at 0x6318, reads s[36:37],
    // which nothing writes after 0x60d8 (its one other read is `s_bcnt1_i32_b64` at 0x61dc).
    // Every path to the stores runs 0x60d8..0x60f0, and nothing branches into it.
    Code {
        len: 29632,
        fnv: 0x40c3_10aa_bce1_82f4,
        from: 0x60d8,
        to: 0x60f0,
        every_host: true,
        words: &[
            0xBEA4_047E, // 60d8 s_mov_b64 s[36:37], exec (the title's)
            0xD54B_0005, // 60dc v_fma_f32 v5, 63.0, v5, 0.5 (the title's at 0x60e0)
            0x03C2_0AFF,
            0x427C_0000,
            0x7E0A_0F05, // 60e8 v_cvt_u32_f32 v5, v5 (0x60ec)
            0x340A_0A82, // 60ec v_lshlrev_b32 v5, 2, v5: the layer's layout, class 0
        ],
    },
    Code {
        len: 29632,
        fnv: 0x40c3_10aa_bce1_82f4,
        from: 0x6318,
        to: 0x631c,
        every_host: true,
        words: &[
            0xBEFE_0424, // 6318 s_mov_b64 exec, s[36:37] (s[6:7] in the title's code)
        ],
    },
    // e6ac855a4cddb16d, CS_TraceShadowRays_ScreenSpaceOnlyCheckerboard (it reads the atlas
    // nowhere). It stores two values into the atlas and its twin (table 1 +0x160 and +0x140, at
    // 0x70a8-0x70c4), one for each pixel of a checkerboard pair, chosen by `v_cndmask_b32` at
    // 0x7078 and 0x7084: the lane's own, v5 = `v_cvt_u32_f32` of `v_fma_f32 v9, 63.0, sqrt, 0.5`
    // (0x6ccc-0x6cec), class 0; and the other pixel's, v6 at 0x704c, either a neighbour's v5
    // (`quad_perm` copies at 0x6f5c, 0x6f64, 0x6f9c) or `min(class, 3) << 6 | value` made at
    // 0x6f94. The layer's layout takes both: v5 is shifted where it is made, so its copies are
    // too, and the store at 0x6f94 puts the value above the class. Room for the shift: the
    // title's three words there are `s_and_b32 s0, s80, exec_lo` (0x6cd4, 0x87007E50),
    // `s_mov_b32 s36, exec_lo` (0x6cd8, 0xBEA4037E) and `s_and_b32 s39, exec_lo, s0` (0x6cdc,
    // 0x8727007E). s0's reaching definition at 0x6cdc is the first of them (nothing between
    // writes s0, s80 or exec_lo), so s39 = exec_lo & (s80 & exec_lo) = s80 & exec_lo, and SCC,
    // which `s_and_b32` sets to s39 != 0 and `s_mov_b32` leaves, is the same. s0 is read nowhere
    // else before it is written again (0x6d4c on the path through 0x6cf8, 0x6f40 on the path
    // that branches to 0x6f1c; nothing branches into 0x6cd4..0x6cf0), so the two `s_and_b32`
    // become one, `s_and_b32 s39, s80, exec_lo`.
    Code {
        len: 32896,
        fnv: 0x342a_9848_c7dc_1377,
        from: 0x6cd4,
        to: 0x6cf0,
        every_host: true,
        words: &[
            0x8727_7E50, // 6cd4 s_and_b32 s39, s80, exec_lo (0x6cd4 and 0x6cdc)
            0xBEA4_037E, // 6cd8 s_mov_b32 s36, exec_lo (the title's)
            0xD54B_0009, // 6cdc v_fma_f32 v9, 63.0, v9, 0.5 (the title's at 0x6ce0)
            0x03C2_12FF,
            0x427C_0000,
            0x7E0A_0F09, // 6ce8 v_cvt_u32_f32 v5, v9 (0x6cec)
            0x340A_0A82, // 6cec v_lshlrev_b32 v5, 2, v5: the layer's layout, class 0
        ],
    },
    Code {
        len: 32896,
        fnv: 0x342a_9848_c7dc_1377,
        from: 0x6f94,
        to: 0x6f9c,
        every_host: true,
        words: &[
            0xD76F_0006, // 6f94 v_lshl_or_b32 v6, v6, 2, v7 (v6, v7, 6, v6)
            0x041D_0506,
        ],
    },
    // CS_GenerateRayCoords (022eb4531da1421b) emits a 2x2 block of fog
    // reconstruction tiles per group. The final group can extend one tile
    // past the visible grid on either axis. Padding must never take a slot
    // from either compacted list. Use the same dimensions as the list stride.
    // A 16384x16384 D3D12 fog image has at most 2048x2048 8x8 tiles,
    // so even two lists of width*height entries fit signed 32-bit indices.
    // Keep the last instruction at its original offset: the code is followed
    // by a PC-relative lookup table read during the preceding texture work.
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x708, to: 0x718,
        words: &[
            0xBF88_002A,              // s_cbranch_execz 0x7b4 (same exit, after the last barrier)
            0xF424_0318, 0xFA00_0B90, // s_buffer_load_dwordx2 s[12:13], s[48:51], 0xb90
            0xBF8C_C07F,              // s_waitcnt lgkmcnt(0)
        ],
    },
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x750, to: 0x75c,
        words: include!("fog_tile_bounds.rs"),
    },
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x76c, to: 0x780,
        words: &[
            0xD501_0002, 0x0011_0081, // v_cndmask_b32 v2, 1, 0, s4 (fold the list-select XOR)
            0xD76F_0000, 0x0415_2100, // v_lshl_or_b32 v0, v0, 16, v5 (pack x:y)
            0x7E02_0280,              // v_mov_b32 v1, 0 (unused output channel)
        ],
    },
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x798, to: 0x79c,
        words: &[0x9304_0D0C] }, // s_mul_i32 s4, s12, s13 (the list stride)
    Code { len: 4864, fnv: 0x42c4_d6d2_d42c_eca5, every_host: true, from: 0x138, to: 0x13c,
        words: &[
            0xBF80_0000,
        ],
    },
    Code { len: 4864, fnv: 0x42c4_d6d2_d42c_eca5, every_host: true, from: 0x278, to: 0x2b0,
        words: &[
            0xD76F_0002, 0x0406_0681, 0xD501_0001, 0x0002_0501,
            0xBE80_25C1, 0x7D84_0080, 0xBEFE_046A, 0xBF88_0326,
            0x7E04_02FF, 0x0000_0400, 0x4A06_0502, 0x4A08_0702,
            0x7E0A_0280,
        ],
    },
    Code { len: 4864, fnv: 0x42c4_d6d2_d42c_eca5, every_host: true, from: 0xf44, to: 0xf48,
        words: &[
            0x7E08_02C0,
        ],
    },
    Code { len: 4864, fnv: 0x42c4_d6d2_d42c_eca5, every_host: true, from: 0xf74, to: 0xf98,
        words: &[
            0x8F04_8505, 0xBE80_1000, 0xD747_0002, 0x0208_0900,
            0x7E06_0200, 0xD834_0000, 0x0000_0302, 0xD834_0C00,
            0x0000_0404,
        ],
    },
    Code { len: 4864, fnv: 0x42c4_d6d2_d42c_eca5, every_host: true, from: 0xfb0, to: 0xfbc,
        words: &[
            0xBE80_047E, 0xBEFE_046A, 0xBF88_00A1,
        ],
    },
    Code { len: 4864, fnv: 0x42c4_d6d2_d42c_eca5, every_host: true, from: 0x102c, to: 0x1044,
        words: &[
            0xD8D8_0BE0, 0x0000_0001, 0xBF8C_C07F, 0x7DAA_0080,
            0xBF88_0080, 0xB004_0C80,
        ],
    },
    Code { len: 4800, fnv: 0xf674_d57a_15df_1e2c, every_host: true, from: 0x138, to: 0x13c,
        words: &[
            0xBF80_0000,
        ],
    },
    Code { len: 4800, fnv: 0xf674_d57a_15df_1e2c, every_host: true, from: 0x268, to: 0x2a0,
        words: &[
            0xD76F_0002, 0x0406_0681, 0xD501_0001, 0x0002_0501,
            0xBE80_25C1, 0x7D84_0080, 0xBEFE_046A, 0xBF88_0326,
            0x7E04_02FF, 0x0000_0400, 0x4A06_0502, 0x4A08_0702,
            0x7E0A_0280,
        ],
    },
    Code { len: 4800, fnv: 0xf674_d57a_15df_1e2c, every_host: true, from: 0xf34, to: 0xf38,
        words: &[
            0x7E08_02C0,
        ],
    },
    Code { len: 4800, fnv: 0xf674_d57a_15df_1e2c, every_host: true, from: 0xf64, to: 0xf88,
        words: &[
            0x8F04_8505, 0xBE80_1000, 0xD747_0002, 0x0208_0900,
            0x7E06_0200, 0xD834_0000, 0x0000_0302, 0xD834_0C00,
            0x0000_0404,
        ],
    },
    Code { len: 4800, fnv: 0xf674_d57a_15df_1e2c, every_host: true, from: 0xfa0, to: 0xfac,
        words: &[
            0xBE80_047E, 0xBEFE_046A, 0xBF88_00A1,
        ],
    },
    Code { len: 4800, fnv: 0xf674_d57a_15df_1e2c, every_host: true, from: 0x101c, to: 0x1034,
        words: &[
            0xD8D8_0BE0, 0x0000_0001, 0xBF8C_C07F, 0x7DAA_0080,
            0xBF88_0080, 0xB004_0C80,
        ],
    },
    Code { len: 4544, fnv: 0xd906_e19b_df67_973c, every_host: true, from: 0x134, to: 0x138,
        words: &[
            0xBF80_0000,
        ],
    },
    Code { len: 4544, fnv: 0xd906_e19b_df67_973c, every_host: true, from: 0x274, to: 0x2ac,
        words: &[
            0xD76F_0006, 0x0412_0A81, 0xD501_0004, 0x0002_0D04,
            0xBE80_25C1, 0x7D84_0080, 0xBEFE_046A, 0xBF88_0326,
            0x7E0A_02FF, 0x0000_0400, 0x4A0C_0B05, 0x4A0E_0D05,
            0x7E10_0280,
        ],
    },
    Code { len: 4544, fnv: 0xd906_e19b_df67_973c, every_host: true, from: 0xfc0, to: 0xfd8,
        words: &[
            0xBE84_047E, 0xBEFE_046A, 0xBF88_0022, 0xF408_0008,
            0xFA00_0040, 0xBE89_0380,
        ],
    },
    Code { len: 4544, fnv: 0x4fdb_e2f0_c8d3_ea21, every_host: true, from: 0x134, to: 0x138,
        words: &[
            0xBF80_0000,
        ],
    },
    Code { len: 4544, fnv: 0x4fdb_e2f0_c8d3_ea21, every_host: true, from: 0x264, to: 0x29c,
        words: &[
            0xD76F_0006, 0x0412_0A81, 0xD501_0004, 0x0002_0D04,
            0xBE80_25C1, 0x7D84_0080, 0xBEFE_046A, 0xBF88_0326,
            0x7E0A_02FF, 0x0000_0400, 0x4A0C_0B05, 0x4A0E_0D05,
            0x7E10_0280,
        ],
    },
    Code { len: 4544, fnv: 0x4fdb_e2f0_c8d3_ea21, every_host: true, from: 0xfb0, to: 0xfc8,
        words: &[
            0xBE84_047E, 0xBEFE_046A, 0xBF88_0022, 0xF408_0008,
            0xFA00_0040, 0xBE8D_0380,
        ],
    },
    // Grass in reflections (`larp-hle`'s `rtultra/grass.rs`): its instances have a mask bit of their own, 0x02, that no other
    // thing has and no ray that takes what it hits as solid asks for. Here the masks of the rays of the six CS_RaytraceVBuffer
    // programs with it: 0xc7 for 0xc5 (water; the literal of a v_mov_b32) and 0xd7 for 0xd5 (the literal of a v_cndmask_b32).
    // RayBinning_Mixed_WithFar (6d7fe7745ab9c6d8)
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x394, to: 0x398, words: &[0x000000C7] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x438, to: 0x43c, words: &[0x000000D7] },
    // RayBinning_Mixed (41d9434155880e8a)
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x394, to: 0x398, words: &[0x000000C7] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x438, to: 0x43c, words: &[0x000000D7] },
    // RayBinning_Shared (08e50a381bf0a55d)
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x394, to: 0x398, words: &[0x000000C7] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x438, to: 0x43c, words: &[0x000000D7] },
    // RayBinning_Shared_WithFar (8e5d070d8d4793ea)
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x394, to: 0x398, words: &[0x000000C7] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x438, to: 0x43c, words: &[0x000000D7] },
    // ShaderBinning_WithFar (381ef16494cc782d)
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x470, to: 0x474, words: &[0x000000C7] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x510, to: 0x514, words: &[0x000000D7] },
    // ShaderBinning (0fa0a1fcb90a8d21)
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x470, to: 0x474, words: &[0x000000C7] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x510, to: 0x514, words: &[0x000000D7] },
    // The leaves of trees in the water's reflections (the water's copy of the leaf test in the six
    // CS_RaytraceVBuffer programs; the glass's and the opaque one has neither). It read their
    // holes from level 3 of the texture whatever the distance, and one texel without a leaf took
    // all of a ray's tests, so the second card of a crown was solid: a tree in the water was a
    // few big blobs. Now the level is the one the lines above work out for everything else, and a
    // texel costs one test. The two rows of each copy, as in the first:
    // v_mov_b32 v63, v67 (v_cndmask_b32 v63, v67, 3.0, vcc: vcc is "a tree") and
    // v_mov_b32 v63, 1 (v_cndmask_b32 v63, 1, v19, vcc: v19 is how many a ray may).
    // CS_RaytraceVBuffer_RayBinning_Mixed_WithFar (6d7fe7745ab9c6d8)
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1a00, to: 0x1a0c, words: &[0x7E7E_0343] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1a4c, to: 0x1a50, words: &[0x7E7E_0281] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x34d4, to: 0x34e0, words: &[0x7E88_0348] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x351c, to: 0x3520, words: &[0x7E88_0281] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7124, to: 0x7130, words: &[0x7E84_0346] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x716c, to: 0x7170, words: &[0x7E84_0281] },
    // RayBinning_Mixed (41d9434155880e8a)
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1b14, to: 0x1b20, words: &[0x7E86_0347] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1b5c, to: 0x1b60, words: &[0x7E86_0281] },
    // RayBinning_Shared (08e50a381bf0a55d)
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1c88, to: 0x1c94, words: &[0x7E80_0344] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1cd4, to: 0x1cd8, words: &[0x7E80_0281] },
    // RayBinning_Shared_WithFar (8e5d070d8d4793ea)
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1b50, to: 0x1b5c, words: &[0x7E78_0340] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1b9c, to: 0x1ba0, words: &[0x7E78_0281] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5150, to: 0x515c, words: &[0x7E7E_0343] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x519c, to: 0x51a0, words: &[0x7E7E_0281] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x67a8, to: 0x67b4, words: &[0x7E7E_0343] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x67f4, to: 0x67f8, words: &[0x7E7E_0281] },
    // ShaderBinning_WithFar (381ef16494cc782d)
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1c38, to: 0x1c44, words: &[0x7E78_0340] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1c84, to: 0x1c88, words: &[0x7E78_0281] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5248, to: 0x5254, words: &[0x7E7E_0343] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5294, to: 0x5298, words: &[0x7E7E_0281] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x68a0, to: 0x68ac, words: &[0x7E7E_0343] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x68ec, to: 0x68f0, words: &[0x7E7E_0281] },
    // ShaderBinning (0fa0a1fcb90a8d21)
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1d60, to: 0x1d6c, words: &[0x7E80_0344] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1dac, to: 0x1db0, words: &[0x7E80_0281] },
    // How far what a reflection ray hit moved since the last frame (its triangle's corners' own velocities, or its part's) is worked
    // out for the opaque surfaces' rays only: glass and water jump over it. Without the jump every kind has it, for Ray Reconstruction
    // (`larp-gpu`'s `rr_objects`, which gives the glass's and the water's trace a picture to put it in: theirs is one texel big, and
    // takes no harm). Nothing read behind it is written in it (looked at along every path from 0xb37c).
    // CS_RaytraceVBuffer_RayBinning_Mixed_WithFar (6d7fe7745ab9c6d8): s_nop 0 (s_cbranch_vccnz 0xb37c)
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0xab60, to: 0xab64, words: &[0xBF80_0000] },
    // A picture with holes (a lattice, a fence, a vent): on the street a pixel is there when its alpha is over a number that is another
    // one for every pixel and frame, so a hole of alpha 0.5 is half see-through; here every alpha over 0.1 was solid, and a shutter's
    // lattice a flat plate. A part with a limit just under 0.1 (0x3DCC_4120: `larp-hle`'s `rtultra/cutouts.rs`) gets such a number,
    // out of the place on the triangle, which is another one every frame as the picture is shifted. Paint, whose limit the walk has
    // divided by the corners' alpha, gets the number over that alpha: so it is met as often as its alpha says. (The factors:
    // with bigger ones a float has so few steps left that one ray in sixty gets a 0, and hits what is not there. In the walks for water
    // the limit is 0.1 for all, so there these words do nothing yet.)
    // The random number is taken by the lower half of the part's own limit, which is the upper half of the float 10 / opacity
    // (`larp-hle`'s `rtultra/opacity.rs`); limits without a chance have 0 or less there. All other rays only compare with it: 0.1.
    // (The branch to it is the word after `v_cmp_ne_u32 vcc_lo, 0, v95` in the rows above, 0x7D8A_BE80.)
    // 6d7fe7745ab9c6d8
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1b00, to: 0x1b34, words: &[0x02C4_C55E, 0x58C0_7B3C, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_FC66] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x35d0, to: 0x3604, words: &[0x02C4_C55E, 0x58C0_8541, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_FC1E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4684, to: 0x4688, words: &[0xBF82_003E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4688, to: 0x46bc, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_FCA7] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6044, to: 0x6048, words: &[0xBF82_003E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6048, to: 0x607c, words: &[0x02C4_C544, 0x58C0_8340, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_8890, 0x10C0_C163, 0x7D12_8880, 0xBF80_0000, 0x0288_C162, 0xBF82_FC65] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7220, to: 0x7254, words: &[0x02C4_C55E, 0x58C0_813F, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_FC68] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8854, to: 0x8858, words: &[0xBF82_003E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8858, to: 0x888c, words: &[0x02C4_C541, 0x58C0_7F3E, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_8290, 0x10C0_C163, 0x7D12_8280, 0xBF80_0000, 0x0282_C162, 0xBF82_FCA5] },
    // 41d9434155880e8a
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1c14, to: 0x1c48, words: &[0x02C4_C55E, 0x58C0_8340, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_FC0B] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x32ac, to: 0x32b0, words: &[0xBF82_003E] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x32b0, to: 0x32e4, words: &[0x02C4_C541, 0x58C0_7F3E, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_8290, 0x10C0_C163, 0x7D12_8280, 0xBF80_0000, 0x0282_C162, 0xBF82_FC53] },
    // 08e50a381bf0a55d
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x10c8, to: 0x10fc, words: &[0x02C4_C55E, 0x58C0_7D3D, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_0347] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2938, to: 0x296c, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_0302] },
    // 8e5d070d8d4793ea
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x10e0, to: 0x1114, words: &[0x02C4_C55E, 0x58C0_7539, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_02F3] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x282c, to: 0x2860, words: &[0x02C4_C53C, 0x58C0_7539, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7890, 0x10C0_C163, 0x7D12_7880, 0xBF80_0000, 0x0278_C162, 0xBF82_02B9] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x45b8, to: 0x45ec, words: &[0x02C4_C55E, 0x58C0_7B3C, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_033D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5d48, to: 0x5d74, words: &[0x02BC_C55E, 0x10C0_78FF, 0x42C3_75C3, 0x06C0_7B60, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C15E, 0xBF82_02F1] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7b70, to: 0x7ba4, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_02FC] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x91dc, to: 0x9210, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_02B9] },
    // 381ef16494cc782d
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x11c8, to: 0x11fc, words: &[0x02C4_C55E, 0x58C0_7539, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_02F3] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2924, to: 0x2958, words: &[0x02C4_C53C, 0x58C0_7539, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7890, 0x10C0_C163, 0x7D12_7880, 0xBF80_0000, 0x0278_C162, 0xBF82_02B9] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x46b0, to: 0x46e4, words: &[0x02C4_C55E, 0x58C0_7B3C, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_033D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5e40, to: 0x5e6c, words: &[0x02BC_C55E, 0x10C0_78FF, 0x42C3_75C3, 0x06C0_7B60, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C15E, 0xBF82_02F1] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7c68, to: 0x7c9c, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_02FC] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x92d4, to: 0x9308, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_02B9] },
    // 0fa0a1fcb90a8d21
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x11a0, to: 0x11d4, words: &[0x02C4_C55E, 0x58C0_7D3D, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x10C0_C0FF, 0x4120_0000, 0x7C04_BCFF, 0x3DCC_CCCE, 0x02BC_C162, 0xBF82_0347] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2a10, to: 0x2a44, words: &[0x02C4_C53E, 0x58C0_793B, 0x42C3_75C3, 0x10C0_C0FF, 0x4419_4666, 0x7EC0_4160, 0x10C0_C560, 0x34C6_7C90, 0x10C0_C163, 0x7D12_7C80, 0xBF80_0000, 0x027C_C162, 0xBF82_0302] },
    // Far plants' stand-ins, soft edges. The street draws them with a pattern against their alpha (`PS_Octa`), so a texel half covered
    // is half see-through; here every alpha over 0.4 was solid, and a palm's leaves thick, with a wavy outline. So the limit is
    // 0.16 to 0.96, another number for every ray, made as the holes' above. (The traces in packets have no words left for it.)
    // 6d7fe7745ab9c6d8
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1b34, to: 0x1b60, words: &[0x10C6_78FF, 0x42C3_75C3, 0x06C6_7B63, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FC2A] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3604, to: 0x3630, words: &[0x10C6_82FF, 0x42C3_75C3, 0x06C6_8563, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FBE2] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x46bc, to: 0x46e8, words: &[0x10C6_76FF, 0x42C3_75C3, 0x06C6_7963, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FC6B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x607c, to: 0x60a8, words: &[0x10C6_80FF, 0x42C3_75C3, 0x06C6_8363, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FC29] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7254, to: 0x7280, words: &[0x10C6_7EFF, 0x42C3_75C3, 0x06C6_8163, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FC2C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x888c, to: 0x88b8, words: &[0x10C6_7CFF, 0x42C3_75C3, 0x06C6_7F63, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FC69] },
    // 41d9434155880e8a
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1c48, to: 0x1c74, words: &[0x10C6_80FF, 0x42C3_75C3, 0x06C6_8363, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FBCF] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x32e4, to: 0x3310, words: &[0x10C6_7CFF, 0x42C3_75C3, 0x06C6_7F63, 0x10C6_C6FF, 0x4419_4666, 0x7EC6_4163, 0xD54B_0063, 0x03E1_FF63, 0x3F4C_CCCD, 0x7C0C_C76B, 0xBF82_FC17] },
    // Pictures and paint in the reflection traces. Far plants are squares with a picture (part dword1 bit 0x10), put in as
    // solid by the title; `larp-hle`'s `rtultra/plants.rs` (`SQUARES`) lets them be asked, and here the picture says where
    // the plant is, at its finest level. And paint on the road (part dword0 bit 0x400, `rtultra/paint.rs`) is there where its
    // texture's alpha times its corners' is over the limit, not the texture's alone. Every walk of the six programs but the
    // last, which is not for reflections. In dead code where the console's walk was.
    // A stencil decal is drawn by its other texture's red (`standard_tnt`'s copy, `paint.rs`), so its alpha and red are asked together:
    // a part of program 0xD9 takes its second UV set and weighs alpha + red, one of any other program its alpha as before.
    // 6d7fe7745ab9c6d8, sites 0, 1, 2, 3, 4, 5
    // water: decals without the test flag are tested too by the rows at 0x13cc, 0x2e8c, 0x6adc; leave those out and they stay solid there
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0xb98, to: 0xb9c, words: &[0xBF82_0069] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0xb9c, to: 0xd40, words: &[0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB054_01B6, 0xBED5_03FF, 0x00C0_0000, 0xBED6_03FF, 0x1450_0000, 0xBED7_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E98_0564, 0xD4D2_007E, 0x0202_C84C, 0xF40C_1305, 0x9800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02B3_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_03CB, 0xD501_0040, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0311, 0x7D84_38C1, 0xD4C2_0003, 0x0002_80C1, 0x8703_036A, 0x8A03_6703, 0xBF82_01D5, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34D, 0xD543_0063, 0x0582_C349, 0xD543_0064, 0x0582_C34A, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C545, 0x56C4_C73C, 0x56C4_C93D, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_038D, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_02B8, 0x7EBE_0340, 0x7EC0_0341, 0x7EC2_0345, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034B, 0x7ECA_034C, 0x7ECC_034D, 0xBEE9_036A, 0x3880_8AB0, 0x7E82_0349, 0xBF82_017A, 0xBF8C_3F70, 0xBF82_01DA, 0xBF8C_3F70, 0x7EB6_034C, 0x7E80_035F, 0x7E82_0360, 0x7E8A_0361, 0x7E90_0362, 0x7E92_0363, 0x7E96_0364, 0x7E98_0365, 0x7E9A_0366, 0xBF82_036A] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0xf58, to: 0xf5c, words: &[0xBF82_0061] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0xf5c, to: 0x10e0, words: &[0xBEFE_0311, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0x7D84_80C1, 0x876A_676A, 0x877E_6A7E, 0xBF88_FF1A, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8015_645F, 0xE030_2038, 0x8015_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0565, 0xD4D2_007E, 0x0202_CA54, 0xF408_1505, 0xA800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8015_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33C, 0x06D0_7B68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_78F2, 0x08D4_7B6A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7967, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0xBF82_FEAF] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x11ec, to: 0x11f0, words: &[0xBF82_FEBB] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1264, to: 0x1268, words: &[0xBF82_0223] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x12e8, to: 0x12f0, words: &[0x7E84_0334, 0xBF82_0004] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x12f4, to: 0x1300, words: &[0xDC30_8000, 0x5A7D_0040, 0xBF82_FE83] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1300, to: 0x1308, words: &[0x3682_B4FF, 0x0000_03FF] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1370, to: 0x1374, words: &[0xBF82_FEFA] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x13cc, to: 0x13d0, words: &[0x7DAA_835C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1448, to: 0x144c, words: &[0x7E98_035B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1474, to: 0x1478, words: &[0xBF82_001B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x14e0, to: 0x14e4, words: &[0xBF82_FE0C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1794, to: 0x179c, words: &[0xE030_100C, 0x8004_476C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x17b8, to: 0x17bc, words: &[0xBF82_FD1D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1a30, to: 0x1a3c, words: &[0xF090_090A, 0x02C4_6E40, 0x0000_3F41] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1a44, to: 0x1a48, words: &[0xBF8C_3F70] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1a50, to: 0x1a54, words: &[0x56DE_DD6D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1a54, to: 0x1a5c, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1ae4, to: 0x1ae8, words: &[0xBF82_003E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x1ae8, to: 0x1b00, words: &[0xBEEA_0369, 0x3890_8AB4, 0xBF82_FDBF, 0x4A80_8141, 0x7EBA_0340, 0xBF82_FDDA] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2548, to: 0x254c, words: &[0xBF82_0069] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x254c, to: 0x26f0, words: &[0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB054_01B6, 0xBED5_03FF, 0x00C0_0000, 0xBED6_03FF, 0x1450_0000, 0xBED7_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E98_0564, 0xD4D2_007E, 0x0202_C84C, 0xF40C_1305, 0x9800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02B3_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_0413, 0xD501_0046, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0311, 0x7D84_8CC1, 0x8903_C16A, 0x8803_0337, 0x8903_C103, 0x8A03_6703, 0xBF82_0219, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C351, 0xD543_0063, 0x0582_C34C, 0xD543_0064, 0x0582_C34F, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C54A, 0x56C4_C741, 0x56C4_C942, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_03D5, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_A482, 0xBF82_02FC, 0x7EBE_0345, 0x7EC0_0346, 0x7EC2_034A, 0x7EC4_034B, 0x7EC6_034C, 0x7EC8_0350, 0x7ECA_0351, 0x7ECC_0352, 0xBEE9_036A, 0x388A_94B0, 0x7E8C_034C, 0xBF82_0172, 0xBF8C_3F70, 0xBF82_021E, 0xBF8C_3F70, 0x7EB6_0351, 0x7E8A_035F, 0x7E8C_0360, 0x7E94_0361, 0x7E96_0362, 0x7E98_0363, 0x7EA0_0364, 0x7EA2_0365, 0x7EA4_0366, 0xBF82_03B2] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x28f0, to: 0x28f4, words: &[0xBF82_0061] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x28f4, to: 0x2a78, words: &[0xBEFE_0311, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0x7D84_8CC1, 0x876A_676A, 0x877E_6A7E, 0xBF88_FF20, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8015_645F, 0xE030_2038, 0x8015_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0565, 0xD4D2_007E, 0x0202_CA54, 0xF408_1505, 0xA800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8015_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D341, 0x06D0_8568, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_82F2, 0x08D4_856A, 0xD54B_0067, 0x059E_D36A, 0x06CE_8367, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0xBF82_FEB5] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2b84, to: 0x2b88, words: &[0xBF82_FEC1] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2bfc, to: 0x2c00, words: &[0xBF82_0271] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2c78, to: 0x2c80, words: &[0x7E92_0339, 0xBF82_0004] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2c84, to: 0x2c90, words: &[0xDC30_8000, 0x5A7D_0045, 0xBF82_FE8B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2c90, to: 0x2c98, words: &[0x3690_B4FF, 0x0000_03FF] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2e30, to: 0x2e34, words: &[0xBF82_FEB0] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2e8c, to: 0x2e90, words: &[0x7DAA_8F5C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2f08, to: 0x2f0c, words: &[0x7EA2_035B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2f34, to: 0x2f38, words: &[0xBF82_001B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x2fa0, to: 0x2fa4, words: &[0xBF82_FDC8] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3254, to: 0x325c, words: &[0xE030_100C, 0x8004_4B6C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3278, to: 0x327c, words: &[0xBF82_FCD9] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3500, to: 0x350c, words: &[0xF090_090A, 0x00E4_6E45, 0x0000_4446] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3514, to: 0x3518, words: &[0xBF8C_3F70] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3520, to: 0x3524, words: &[0x56DE_DD6D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3524, to: 0x352c, words: &[0x7C06_DF5E, 0x7E90_036F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x35b4, to: 0x35b8, words: &[0xBF82_003E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x35b8, to: 0x35d0, words: &[0xBEEA_0369, 0x3896_94B4, 0xBF82_FD71, 0x4A8C_8B46, 0x7EBA_0346, 0xBF82_FD8C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3828, to: 0x382c, words: &[0xBF82_0069] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x382c, to: 0x39bc, words: &[0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB054_01B6, 0xBED5_03FF, 0x00C0_0000, 0xBED6_03FF, 0x1450_0000, 0xBED7_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E98_0564, 0xD4D2_007E, 0x0202_C84C, 0xF40C_1305, 0x9800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02B3_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_038A, 0xD501_0040, 0x01A9_8280, 0x7E7C_0322, 0xBF82_0000, 0x8A7E_6747, 0x7D8C_2722, 0x7E80_02C1, 0x7E7C_0322, 0x8811_0F6A, 0x8911_C111, 0x877E_117E, 0xBF88_032B, 0xBF82_01A7, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34C, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C349, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_034C, 0x067C_DB3E, 0x7D84_8C82, 0xBF82_025E, 0x7EBE_0344, 0x7EC0_0347, 0x7EC2_0348, 0x7EC4_034A, 0x7EC6_034B, 0x7EC8_034C, 0xBEE9_036A, 0x388E_88B0, 0xBF82_0321, 0xBF8C_3F70, 0xBF82_0183, 0xBF8C_3F70, 0x7EB6_034B, 0x7E88_035F, 0x7E8E_0360, 0x7E90_0361, 0x7E94_0362, 0x7E96_0363, 0x7E98_0364, 0xBEEA_0369, 0x388E_88B4, 0xBF82_0131] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3be8, to: 0x3bec, words: &[0xBF82_0061] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3bec, to: 0x3d6c, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0xBEC7_037E, 0x877E_6A7E, 0xBF88_FF1C, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1502, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8015_645F, 0xE030_2038, 0x8015_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0565, 0xD4D2_007E, 0x0202_CA54, 0xF408_1505, 0xA800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8015_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7767, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0xBF82_FEB0] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3e7c, to: 0x3e80, words: &[0xBF82_FEB9] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3f44, to: 0x3f48, words: &[0xBF82_FF29] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3f90, to: 0x3f94, words: &[0x7E96_035B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x3f94, to: 0x3f98, words: &[0xBF82_001B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4000, to: 0x4004, words: &[0xBF82_FE63] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x42b4, to: 0x42bc, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x42d8, to: 0x42dc, words: &[0xBF82_FD7B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4538, to: 0x4544, words: &[0xF090_090A, 0x02C4_6E3F, 0x0000_4240] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x454c, to: 0x4550, words: &[0xBF8C_3F70] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4554, to: 0x4558, words: &[0x56DE_DD6D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4558, to: 0x455c, words: &[0x7C0C_7D6F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x4564, to: 0x4568, words: &[0x7C12_7D6F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x45fc, to: 0x460c, words: &[0x7E36_0333, 0x364C_B4FF, 0x0000_03FF, 0xBF82_0005] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x460c, to: 0x4618, words: &[0xDC30_8000, 0x5A7D_0047, 0xBF82_FCDC] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x50e0, to: 0x50e4, words: &[0xBF82_0069] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x50e4, to: 0x527c, words: &[0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB054_01B6, 0xBED5_03FF, 0x00C0_0000, 0xBED6_03FF, 0x1450_0000, 0xBED7_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E98_0564, 0xD4D2_007E, 0x0202_C84C, 0xF40C_1305, 0x9800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02B3_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_03CC, 0xD501_0047, 0x01A9_8280, 0x7E92_0322, 0xBF82_0000, 0x8A7E_6746, 0x7D8C_2722, 0x7E8E_02C1, 0x7E92_0322, 0x8810_376A, 0x8910_C110, 0x877E_107E, 0xBF88_032D, 0xBF82_01A1, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C352, 0xD543_0063, 0x0582_C34F, 0xD543_0064, 0x0582_C34E, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C54B, 0x56C4_C740, 0x56C4_C941, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C544, 0x7D8A_BE80, 0xBF82_038E, 0x0688_DB44, 0x7D84_9A82, 0xBF82_025A, 0x7EBE_0344, 0x7EC0_034E, 0x7EC2_034F, 0x7EC4_0350, 0x7EC6_0351, 0x7EC8_0352, 0x7ECA_0353, 0xBEE9_036A, 0x3888_86B0, 0xBF82_0362, 0xBF8C_3F70, 0xBF82_017C, 0xBF8C_3F70, 0x7EB6_0351, 0x7E88_035F, 0x7E9C_0360, 0x7E9E_0361, 0x7EA0_0362, 0x7EA2_0363, 0x7EA4_0364, 0x7EA6_0365, 0xBEEA_0369, 0x3888_86B4, 0xBF82_0129] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5488, to: 0x548c, words: &[0xBF82_0061] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x548c, to: 0x560c, words: &[0xE034_2000, 0x800A_5F46, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0xBEC6_037E, 0x877E_6A7E, 0xBF88_FF22, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1502, 0xFA00_0020, 0xE030_200C, 0x800A_6246, 0xE030_2054, 0x800A_6346, 0xBF8C_C07F, 0xE030_2030, 0x8015_645F, 0xE030_2038, 0x8015_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0565, 0xD4D2_007E, 0x0202_CA54, 0xF408_1505, 0xA800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8015_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D340, 0x06D0_8368, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_80F2, 0x08D4_836A, 0xD54B_0067, 0x059E_D36A, 0x06CE_8167, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0xBF82_FEB6] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x571c, to: 0x5720, words: &[0xBF82_FEBF] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x57e4, to: 0x57e8, words: &[0xBF82_FF29] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5830, to: 0x5834, words: &[0x7EA2_035B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5834, to: 0x5838, words: &[0xBF82_001D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x58a4, to: 0x58a8, words: &[0xBF82_FE69] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5b5c, to: 0x5b64, words: &[0xE030_100C, 0x8004_4D6C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5b80, to: 0x5b84, words: &[0xBF82_FD7F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5df8, to: 0x5e04, words: &[0xF090_090A, 0x00E4_6E46, 0x0000_4947] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5e0c, to: 0x5e10, words: &[0xBF8C_3F70] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5e14, to: 0x5e18, words: &[0x56DE_DD6D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5e18, to: 0x5e1c, words: &[0x7C0C_896F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5e24, to: 0x5e28, words: &[0x7C12_896F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5fbc, to: 0x5fcc, words: &[0x7E4E_0338, 0x3656_B4FF, 0x0000_03FF, 0xBF82_0005] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x5fcc, to: 0x5fd8, words: &[0xDC30_8000, 0x5A7D_0044, 0xBF82_FC9B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x62c0, to: 0x62c4, words: &[0xBF82_0069] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x62c4, to: 0x6468, words: &[0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB054_01B6, 0xBED5_03FF, 0x00C0_0000, 0xBED6_03FF, 0x1450_0000, 0xBED7_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E98_0564, 0xD4D2_007E, 0x0202_C84C, 0xF40C_1305, 0x9800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02B3_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_03C9, 0xD501_0043, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0303, 0x7D84_86C1, 0x8903_C16A, 0x8803_0337, 0x8903_C103, 0x8A03_6703, 0xBF82_01CF, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C350, 0xD543_0063, 0x0582_C34C, 0xD543_0064, 0x0582_C34D, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C548, 0x56C4_C73F, 0x56C4_C940, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_038B, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_9482, 0xBF82_02B2, 0x7EBE_031E, 0x7EC0_031F, 0x7EC2_0348, 0x7EC4_034B, 0x7EC6_034C, 0x7EC8_034E, 0x7ECA_034F, 0x7ECC_0350, 0xBEE9_036A, 0x383C_90B0, 0x7E3E_034C, 0xBF82_0182, 0xBF8C_3F70, 0xBF82_01D4, 0xBF8C_3F70, 0x7EB6_034F, 0x7E3C_035F, 0x7E3E_0360, 0x7E90_0361, 0x7E96_0362, 0x7E98_0363, 0x7E9C_0364, 0x7E9E_0365, 0x7EA0_0366, 0xBF82_0368] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6668, to: 0x666c, words: &[0xBF82_0061] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x666c, to: 0x67f0, words: &[0xBEFE_0303, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0x7D84_86C1, 0x876A_676A, 0x877E_6A7E, 0xBF88_FF20, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8015_645F, 0xE030_2038, 0x8015_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0565, 0xD4D2_007E, 0x0202_CA54, 0xF408_1505, 0xA800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8015_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33F, 0x06D0_8168, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_7EF2, 0x08D4_816A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7F67, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0xBF82_FEB5] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x68fc, to: 0x6900, words: &[0xBF82_FEC1] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6974, to: 0x6978, words: &[0xBF82_0227] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6a2c, to: 0x6a3c, words: &[0x363C_B4FF, 0x0000_03FF, 0x4A3E_3C81, 0xBF82_0003] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6a3c, to: 0x6a48, words: &[0xDC30_8000, 0x5A7D_001E, 0xBF82_FE7B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6a48, to: 0x6a50, words: &[0x7E3C_0337, 0xBF82_0002] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6a80, to: 0x6a84, words: &[0xBF82_FEFA] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6adc, to: 0x6ae0, words: &[0x7DAA_895C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6b58, to: 0x6b5c, words: &[0x7E9E_035B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6b84, to: 0x6b88, words: &[0xBF82_001B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6bf0, to: 0x6bf4, words: &[0xBF82_FE12] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6ea4, to: 0x6eac, words: &[0xE030_100C, 0x8004_4A6C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x6ec8, to: 0x6ecc, words: &[0xBF82_FD23] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7150, to: 0x715c, words: &[0xF090_090A, 0x00C4_6E43, 0x0000_4244] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7164, to: 0x7168, words: &[0xBF8C_3F70] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7170, to: 0x7174, words: &[0x56DE_DD6D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7174, to: 0x717c, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7204, to: 0x7208, words: &[0xBF82_003E] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7208, to: 0x7220, words: &[0xBEEA_0369, 0x3896_90B4, 0xBF82_FDBB, 0x4A86_8744, 0x7EBA_0343, 0xBF82_FDD6] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x79f0, to: 0x79f4, words: &[0xBF82_0069] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x79f4, to: 0x7b84, words: &[0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB054_01B6, 0xBED5_03FF, 0x00C0_0000, 0xBED6_03FF, 0x1450_0000, 0xBED7_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E98_0564, 0xD4D2_007E, 0x0202_C84C, 0xF40C_1305, 0x9800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02B3_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_038C, 0xD501_0043, 0x01A9_8280, 0x7E82_0322, 0xBF82_0000, 0x8A7E_6744, 0x7D8C_2722, 0x7E86_02C1, 0x7E82_0322, 0x8811_376A, 0x8911_C111, 0x877E_117E, 0xBF88_032B, 0xBF82_01A1, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34F, 0xD543_0063, 0x0582_C34B, 0xD543_0064, 0x0582_C34C, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C547, 0x56C4_C73E, 0x56C4_C93F, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C541, 0x7D8A_BE80, 0xBF82_034E, 0x0682_DB41, 0x7D84_9282, 0xBF82_0258, 0x7EBE_0347, 0x7EC0_034A, 0x7EC2_034B, 0x7EC4_034D, 0x7EC6_034E, 0x7EC8_034F, 0xBEE9_036A, 0x3894_8EB0, 0xBF82_0317, 0xBF8C_3F70, 0xBF82_017D, 0xBF8C_3F70, 0x7EB6_034E, 0x7E8E_035F, 0x7E94_0360, 0x7E96_0361, 0x7E9A_0362, 0x7E9C_0363, 0x7E9E_0364, 0xBEEA_0369, 0x3894_8EB4, 0xBF82_012B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7d98, to: 0x7d9c, words: &[0xBF82_0061] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x7d9c, to: 0x7f1c, words: &[0xE034_2000, 0x800A_5F42, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0xBEC4_037E, 0x877E_6A7E, 0xBF88_FF22, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1502, 0xFA00_0020, 0xE030_200C, 0x800A_6242, 0xE030_2054, 0x800A_6342, 0xBF8C_C07F, 0xE030_2030, 0x8015_645F, 0xE030_2038, 0x8015_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0565, 0xD4D2_007E, 0x0202_CA54, 0xF408_1505, 0xA800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8015_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33E, 0x06D0_7F68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_7CF2, 0x08D4_7F6A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7D67, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0xBF82_FEB6] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x802c, to: 0x8030, words: &[0xBF82_FEBF] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x80f4, to: 0x80f8, words: &[0xBF82_FF29] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8140, to: 0x8144, words: &[0x7E9C_035B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8144, to: 0x8148, words: &[0xBF82_001B] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x81b0, to: 0x81b4, words: &[0xBF82_FE69] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8464, to: 0x846c, words: &[0xE030_100C, 0x8004_496C] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8488, to: 0x848c, words: &[0xBF82_FD81] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8700, to: 0x870c, words: &[0xF090_090A, 0x00C4_6E42, 0x0000_4543] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8714, to: 0x8718, words: &[0xBF8C_3F70] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x871c, to: 0x8720, words: &[0x56DE_DD6D] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x8720, to: 0x8724, words: &[0x7C0C_836F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x872c, to: 0x8730, words: &[0x7C12_836F] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x879c, to: 0x87ac, words: &[0x7E3E_0336, 0x363C_B4FF, 0x0000_03FF, 0xBF82_0003] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x87ac, to: 0x87b8, words: &[0xDC30_8000, 0x5A7D_004A, 0xBF82_FCE6] },
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0x87b8, to: 0x87c0, words: &[0x4A3C_3C81, 0xBF82_0002] },
    // 41d9434155880e8a, sites 0, 1
    // water: decals without the test flag are tested too by the rows at 0x149c; leave those out and they stay solid there
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0xb40, to: 0xb44, words: &[0xBF82_0069] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0xb44, to: 0xce8, words: &[0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB050_01B6, 0xBED1_03FF, 0x00C0_0000, 0xBED2_03FF, 0x1450_0000, 0xBED3_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E88_0564, 0xD4D2_007E, 0x0202_C844, 0xF40C_1105, 0x8800_0000, 0xBF8C_C07F, 0xF090_0208, 0x0291_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_0426, 0xD501_0045, 0x01A9_8280, 0xBF82_0000, 0xBEFE_030D, 0x7D84_52C1, 0xD4C2_0003, 0x0002_8AC1, 0x8703_036A, 0x8A03_6703, 0xBF82_021F, 0xE030_0004, 0x8003_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C301, 0xD543_0063, 0x0582_C34B, 0xD543_0064, 0x0582_C34A, 0xE030_1000, 0x8003_6262, 0xE030_1000, 0x8003_6363, 0xE030_1000, 0x8003_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C549, 0x56C4_C740, 0x56C4_C941, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_03E8, 0x58BC_BD6D, 0x3FB3_3333, 0xD4C2_006A, 0x0001_0410, 0xBF82_030D, 0x7EBE_0301, 0x7EC0_0344, 0x7EC2_0345, 0x7EC4_0349, 0x7EC6_034A, 0x7EC8_034B, 0x7ECA_034F, 0x7ECC_0350, 0xBEE9_036A, 0x3888_92B0, 0x7E8A_034B, 0xBF82_0177, 0xBF8C_3F70, 0xBF82_0223, 0xBF8C_3F70, 0x7EB6_0350, 0x7E02_035F, 0x7E88_0360, 0x7E8A_0361, 0x7E92_0362, 0x7E94_0363, 0x7E96_0364, 0x7E9E_0365, 0xBF82_03C4] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0xf00, to: 0xf04, words: &[0xBF82_0061] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0xf04, to: 0x1088, words: &[0xBEFE_030D, 0xE034_2000, 0x8009_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0x7D84_8AC1, 0x876A_676A, 0x877E_6A7E, 0xBF88_FF1A, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1402, 0xFA00_0020, 0xE030_200C, 0x8009_625D, 0xE030_2054, 0x8009_635D, 0xBF8C_C07F, 0xE030_2030, 0x8014_645F, 0xE030_2038, 0x8014_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA0_0565, 0xD4D2_007E, 0x0202_CA50, 0xF408_1405, 0xA000_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8014_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D340, 0x06D0_8368, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_80F2, 0x08D4_836A, 0xD54B_0067, 0x059E_D36A, 0x06CE_8167, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0xBF82_FEAF] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1194, to: 0x1198, words: &[0xBF82_FEBC] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x120c, to: 0x1210, words: &[0xBF82_027E] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1288, to: 0x1290, words: &[0x7E90_0338, 0xBF82_0004] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1294, to: 0x12a0, words: &[0xDC30_8000, 0x5A7D_0044, 0xBF82_FE86] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x12a0, to: 0x12a8, words: &[0x368E_B4FF, 0x0000_03FF] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1440, to: 0x1444, words: &[0xBF82_FEB0] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x149c, to: 0x14a0, words: &[0x7DAA_8D5C] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1518, to: 0x151c, words: &[0x7EA0_035B] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1544, to: 0x1548, words: &[0xBF82_001B] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x15b0, to: 0x15b4, words: &[0xBF82_FDC3] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1854, to: 0x185c, words: &[0xE030_100C, 0x8003_4A6C] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x18b4, to: 0x18bc, words: &[0xBF82_FCC8, 0xBF80_0000] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1b40, to: 0x1b4c, words: &[0xF090_090A, 0x00A3_6E44, 0x0000_4345] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1b54, to: 0x1b58, words: &[0xBF8C_3F70] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1b60, to: 0x1b64, words: &[0x56DE_DD6D] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1b64, to: 0x1b6c, words: &[0x7C06_DF5E, 0x7E8E_036F] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1bf4, to: 0x1bf8, words: &[0xBF82_003E] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x1bf8, to: 0x1c14, words: &[0x7EA0_0366, 0xBEEA_0369, 0x3894_92B4, 0xBF82_FD64, 0x4A8A_8945, 0x7EBA_0345, 0xBF82_FD7F] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2300, to: 0x2304, words: &[0xBF82_0069] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2304, to: 0x249c, words: &[0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB050_01B6, 0xBED1_03FF, 0x00C0_0000, 0xBED2_03FF, 0x1450_0000, 0xBED3_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7E88_0564, 0xD4D2_007E, 0x0202_C844, 0xF40C_1105, 0x8800_0000, 0xBF8C_C07F, 0xF090_0208, 0x0291_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0xBF82_03DE, 0xD501_0045, 0x01A9_8280, 0x7E8E_031E, 0xBF82_0000, 0x8A7E_6735, 0x7D8C_2D1E, 0x7E8A_02C1, 0x7E8E_031E, 0x880C_4E6A, 0x890C_C10C, 0x877E_0C7E, 0xBF88_033F, 0xBF82_01A7, 0xE030_0004, 0x8003_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C301, 0xD543_0063, 0x0582_C34D, 0xD543_0064, 0x0582_C34C, 0xE030_1000, 0x8003_6262, 0xE030_1000, 0x8003_6363, 0xE030_1000, 0x8003_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C549, 0x56C4_C73E, 0x56C4_C93F, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C541, 0x7D8A_BE80, 0xBF82_03A0, 0x0682_DB41, 0x7D84_9482, 0xBF82_026C, 0x7EBE_0301, 0x7EC0_0302, 0x7EC2_0341, 0x7EC4_034C, 0x7EC6_034D, 0x7EC8_034E, 0x7ECA_034F, 0xBEE9_036A, 0x3882_86B0, 0xBF82_0374, 0xBF8C_3F70, 0xBF82_0182, 0xBF8C_3F70, 0x7EB6_034F, 0x7E02_035F, 0x7E04_0360, 0x7E82_0361, 0x7E98_0362, 0x7E9A_0363, 0x7E9C_0364, 0x7E9E_0365, 0xBEEA_0369, 0x3882_86B4, 0xBF82_012F] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x26c0, to: 0x26c4, words: &[0xBF82_0061] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x26c4, to: 0x2844, words: &[0xE034_2000, 0x8009_5F44, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0xBEB5_037E, 0x877E_6A7E, 0xBF88_FF1C, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1402, 0xFA00_0020, 0xE030_200C, 0x8009_6244, 0xE030_2054, 0x8009_6344, 0xBF8C_C07F, 0xE030_2030, 0x8014_645F, 0xE030_2038, 0x8014_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EA0_0565, 0xD4D2_007E, 0x0202_CA50, 0xF408_1405, 0xA000_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8014_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33E, 0x06D0_7F68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_7CF2, 0x08D4_7F6A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7D67, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0xBF82_FEB0] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2954, to: 0x2958, words: &[0xBF82_FEB9] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2a1c, to: 0x2a20, words: &[0xBF82_FF29] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2a68, to: 0x2a6c, words: &[0x7E9E_035B] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2a6c, to: 0x2a70, words: &[0xBF82_001D] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2adc, to: 0x2ae0, words: &[0xBF82_FE63] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2d8c, to: 0x2d94, words: &[0xE030_100C, 0x8003_4B6C] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x2de8, to: 0x2dec, words: &[0xBF82_FD6D] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x3060, to: 0x306c, words: &[0xF090_090A, 0x00A3_6E44, 0x0000_4745] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x3074, to: 0x3078, words: &[0xBF8C_3F70] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x307c, to: 0x3080, words: &[0x56DE_DD6D] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x3080, to: 0x3084, words: &[0x7C0C_836F] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x308c, to: 0x3090, words: &[0x7C12_836F] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x3224, to: 0x3234, words: &[0x7E38_0336, 0x3648_B4FF, 0x0000_03FF, 0xBF82_0005] },
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x3234, to: 0x3240, words: &[0xDC30_8000, 0x5A7D_0041, 0xBF82_FC89] },
    // 08e50a381bf0a55d, sites 0, 1
    // water: decals without the test flag are tested too by the rows at 0x161c, 0x1cf4; leave those out and they stay solid there
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x9c0, to: 0x9c4, words: &[0xBF82_004F] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x9c4, to: 0xafc, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0x7D84_84C1, 0x876A_676A, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1702, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8017_645F, 0xE030_2038, 0x8017_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EB8_0565, 0xD4D2_007E, 0x0202_CA5C, 0xF408_1705, 0xB800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8017_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33D, 0x06D0_7D68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_7AF2, 0x08D4_7D6A, 0xBF82_0184] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1064, to: 0x1068, words: &[0xBF82_0026] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1068, to: 0x10c8, words: &[0x7ECC_034E, 0xBEE9_0310, 0x8816_B010, 0x7E84_0211, 0x7E82_0216, 0xBF82_00E4, 0xBF8C_3F70, 0xBF82_0193, 0xBF8C_3F70, 0x7EB6_034C, 0x7E82_035F, 0x7E84_0360, 0x7E92_0361, 0x7E94_0362, 0x7E96_0363, 0x7E98_0364, 0x7E9A_0365, 0x7E9C_0366, 0xBE90_0369, 0x7E82_0211, 0xBF82_008E, 0x4A84_8342, 0x7EBA_0342, 0xBF82_00B0] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1108, to: 0x110c, words: &[0xBF82_003F] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x110c, to: 0x1204, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7B67, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB05C_01B6, 0xBEDD_03FF, 0x00C0_0000, 0xBEDE_03FF, 0x1450_0000, 0xBEDF_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0564, 0xD4D2_007E, 0x0202_C854, 0xF40C_1505, 0xA800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02F5_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0042, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_52C1, 0xD4C2_0003, 0x0002_84C1, 0x8703_036A, 0x8A03_6703, 0xBF82_00FA, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_02E3] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x12f0, to: 0x12f4, words: &[0xBF82_02CD] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1384, to: 0x1388, words: &[0xBF82_FF4D] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1400, to: 0x1410, words: &[0x7E8A_033C, 0x3688_B4FF, 0x0000_03FF, 0xBF82_0006] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1410, to: 0x141c, words: &[0xDC30_8000, 0x5A7D_0041, 0xBF82_FF19] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x15c0, to: 0x15c4, words: &[0xBF82_FD00] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x161c, to: 0x1628, words: &[0xBEE9_037E, 0x7DAA_855C, 0xBF88_01B3] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x16a0, to: 0x16a4, words: &[0x7E98_035B] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x16cc, to: 0x16d0, words: &[0xBF82_001D] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1740, to: 0x1744, words: &[0xBF82_FE51] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x19dc, to: 0x19e4, words: &[0xE030_100C, 0x8004_486C] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1a28, to: 0x1a2c, words: &[0xBF82_FDF0] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1cb8, to: 0x1cc4, words: &[0xF090_090A, 0x0164_6E41, 0x0000_4042] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1ccc, to: 0x1cd0, words: &[0xBF8C_3F70] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1cd8, to: 0x1cdc, words: &[0x56DE_DD6D] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1cdc, to: 0x1ce4, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1cf4, to: 0x1cf8, words: &[0xBEFE_0369] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1d8c, to: 0x1d90, words: &[0xBF82_002E] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x1d90, to: 0x1e48, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34D, 0xD543_0063, 0x0582_C34A, 0xD543_0064, 0x0582_C349, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C546, 0x56C4_C73D, 0x56C4_C93E, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FCAC, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_FF01, 0x7EBE_0341, 0x7EC0_0342, 0x7EC2_0349, 0x7EC4_034A, 0x7EC6_034B, 0x7EC8_034C, 0x7ECA_034D, 0xBF82_FC88] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2258, to: 0x225c, words: &[0xBF82_004F] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x225c, to: 0x2398, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0xBEC9_037E, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1702, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8017_645F, 0xE030_2038, 0x8017_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EB8_0565, 0xD4D2_007E, 0x0202_CA5C, 0xF408_1705, 0xB800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8017_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7767, 0xBF82_0183] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x28fc, to: 0x2900, words: &[0xBF82_0026] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2900, to: 0x2938, words: &[0xBF8C_3F70, 0xBF82_00EF, 0xBF8C_3F70, 0x7EB6_034A, 0x7E7C_035F, 0x7E7E_0360, 0x7E8E_0361, 0x7E90_0362, 0x7E92_0363, 0x7E94_0364, 0x7E96_0365, 0x7E98_0366, 0x7E82_023B, 0xBF82_0095] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x29a0, to: 0x29a4, words: &[0xBF82_003F] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x29a4, to: 0x2a9c, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB05C_01B6, 0xBEDD_03FF, 0x00C0_0000, 0xBEDE_03FF, 0x1450_0000, 0xBEDF_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EA8_0564, 0xD4D2_007E, 0x0202_C854, 0xF40C_1505, 0xA800_0000, 0xBF8C_C07F, 0xF090_0208, 0x02F5_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0x7E84_032C, 0xBF82_0000, 0x8A7E_6749, 0x7D8C_2D2C, 0x7E80_02C1, 0x7E84_032C, 0x8810_0F6A, 0x8910_C110, 0x877E_107E, 0xBF88_020E, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0297] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2b88, to: 0x2b8c, words: &[0xBF82_027D] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2c6c, to: 0x2c70, words: &[0xBF82_FD7B] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2cb8, to: 0x2cbc, words: &[0x7E94_035B] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2cbc, to: 0x2cc0, words: &[0xBF82_001D] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2d30, to: 0x2d34, words: &[0xBF82_FEF5] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2fe4, to: 0x2fec, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x2ffc, to: 0x3000, words: &[0xBF82_FEA1] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x3280, to: 0x328c, words: &[0xF090_090A, 0x0164_6E3F, 0x0000_4240] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x3294, to: 0x3298, words: &[0xBF8C_3F70] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x329c, to: 0x32a0, words: &[0x56DE_DD6D] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x32a0, to: 0x32a4, words: &[0x7C0C_7D6F] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x32ac, to: 0x32b0, words: &[0x7C12_7D6F] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x3444, to: 0x3454, words: &[0x7E48_033A, 0x363C_B4FF, 0x0000_03FF, 0xBF82_0007] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x3458, to: 0x3464, words: &[0xDC30_8000, 0x5A7D_003E, 0xBF82_FD27] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x34f4, to: 0x34f8, words: &[0xBF82_002E] },
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x34f8, to: 0x35b0, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34B, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_FCF1, 0x067C_DB3E, 0x7D84_8A82, 0xBF82_FEA0, 0x7EBE_033E, 0x7EC0_033F, 0x7EC2_0347, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034A, 0x7ECA_034B, 0x7ECC_034C, 0x8811_B044, 0x7E7E_023B, 0x7E7C_0211, 0xBF82_FFAA] },
    // 8e5d070d8d4793ea, sites 0, 1, 2, 3, 4, 5
    // water: decals without the test flag are tested too by the rows at 0x150c, 0x1bbc, 0x4b0c, 0x51bc, 0x6164, 0x6814; leave those out and they stay solid there
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9e8, to: 0x9ec, words: &[0xBF82_004F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9ec, to: 0xb24, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0x7D84_7AC1, 0x876A_5B6A, 0x877E_6A7E, 0xBF88_01EB, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D339, 0x06D0_7568, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_72F2, 0x08D4_756A, 0xBF82_0180] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x107c, to: 0x1080, words: &[0xBF82_0026] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1080, to: 0x10e0, words: &[0x7ECC_034A, 0xBEE9_0310, 0x8816_B010, 0x7E7C_0211, 0x7E7A_0216, 0xBF82_00E5, 0xBF8C_3F70, 0xBF82_0149, 0xBF8C_3F70, 0x7EB6_0348, 0x7E7A_035F, 0x7E7C_0360, 0x7E8A_0361, 0x7E8C_0362, 0x7E8E_0363, 0x7E90_0364, 0x7E92_0365, 0x7E94_0366, 0xBE90_0369, 0x7E7A_0211, 0xBF82_008E, 0x4A7A_7B3E, 0x7EBA_033D, 0xBF82_00B0] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1120, to: 0x1124, words: &[0xBF82_003F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1124, to: 0x121c, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7367, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_003D, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_34C1, 0xD4C2_0003, 0x0002_7AC1, 0x8703_036A, 0x8A03_5B03, 0xBF82_00B0, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_028F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1308, to: 0x130c, words: &[0xBF82_0279] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x139c, to: 0x13a0, words: &[0xBF82_FF4D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1420, to: 0x1428, words: &[0x7E7C_0338, 0xBF82_0004] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x142c, to: 0x1438, words: &[0xDC30_8000, 0x5A7D_003D, 0xBF82_FF18] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1438, to: 0x1444, words: &[0x367E_B4FF, 0x0000_03FF, 0xBF82_0001] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x14b0, to: 0x14b4, words: &[0xBF82_FD4E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x150c, to: 0x1518, words: &[0xBEE9_037E, 0x7DAA_7D5C, 0xBF88_01A9] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1590, to: 0x1594, words: &[0x7E90_035B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x15bc, to: 0x15c0, words: &[0xBF82_001D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1630, to: 0x1634, words: &[0xBF82_FE9B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x18e4, to: 0x18ec, words: &[0xE030_100C, 0x8004_446C] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1908, to: 0x190c, words: &[0xBF82_FE3E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1b80, to: 0x1b8c, words: &[0xF090_090A, 0x02E4_6E3D, 0x0000_3C3E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1b94, to: 0x1b98, words: &[0xBF8C_3F70] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1ba0, to: 0x1ba4, words: &[0x56DE_DD6D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1ba4, to: 0x1bac, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1bbc, to: 0x1bc0, words: &[0xBEFE_0369] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1c54, to: 0x1c58, words: &[0xBF82_002E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x1c58, to: 0x1d10, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C349, 0xD543_0063, 0x0582_C346, 0xD543_0064, 0x0582_C345, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C542, 0x56C4_C739, 0x56C4_C93A, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FD00, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8882, 0xBF82_FF07, 0x7EBE_033D, 0x7EC0_033E, 0x7EC2_0345, 0x7EC4_0346, 0x7EC6_0347, 0x7EC8_0348, 0x7ECA_0349, 0xBF82_FCDC] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2158, to: 0x215c, words: &[0xBF82_004F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x215c, to: 0x2298, words: &[0xE034_2000, 0x800A_5F3D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0xBED3_037E, 0x877E_6A7E, 0xBF88_01E9, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_623D, 0xE030_2054, 0x800A_633D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D339, 0x06D0_7568, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_72F2, 0x08D4_756A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7367, 0xBF82_017D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x27e4, to: 0x27e8, words: &[0xBF82_0026] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x27e8, to: 0x282c, words: &[0x7E78_0211, 0xBF82_028E, 0xBF8C_3F70, 0xBF82_00ED, 0xBF8C_3F70, 0x7EB6_0349, 0x7E78_035F, 0x7E7A_0360, 0x7E8A_0361, 0x7E8C_0362, 0x7E8E_0363, 0x7E90_0364, 0x7E92_0365, 0x7E94_0366, 0xBE91_0369, 0x7E7E_024E, 0xBF82_0092] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2888, to: 0x288c, words: &[0xBF82_003F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x288c, to: 0x2984, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_003E, 0x01A9_8280, 0x7E78_0328, 0xBF82_0000, 0x8A7E_5B53, 0x7D8C_2728, 0x7E7C_02C1, 0x7E78_0328, 0x8811_0C6A, 0x8911_C111, 0x877E_117E, 0xBF88_0208, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0251] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2a70, to: 0x2a74, words: &[0xBF82_0237] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2b54, to: 0x2b58, words: &[0xBF82_FD81] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2ba0, to: 0x2ba4, words: &[0x7E92_035B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2ba4, to: 0x2ba8, words: &[0xBF82_001D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2c18, to: 0x2c1c, words: &[0xBF82_FEF7] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2ecc, to: 0x2ed4, words: &[0xE030_100C, 0x8004_446C] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x2ef0, to: 0x2ef4, words: &[0xBF82_FE9E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3150, to: 0x315c, words: &[0xF090_090A, 0x02E4_6E3D, 0x0000_403E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3164, to: 0x3168, words: &[0xBF8C_3F70] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x316c, to: 0x3170, words: &[0x56DE_DD6D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3170, to: 0x3174, words: &[0x7C0C_796F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x317c, to: 0x3180, words: &[0x7C12_796F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3214, to: 0x3224, words: &[0x7E4E_0338, 0x3648_B4FF, 0x0000_03FF, 0xBF82_0007] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3228, to: 0x3234, words: &[0xDC30_8000, 0x5A7D_003C, 0xBF82_FD6F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x32c4, to: 0x32c8, words: &[0xBF82_002E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x32c8, to: 0x3380, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34A, 0xD543_0063, 0x0582_C346, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C542, 0x56C4_C739, 0x56C4_C93A, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53C, 0x7D8A_BE80, 0xBF82_FD3A, 0x0678_DB3C, 0x7D84_8882, 0xBF82_FEE9, 0x7EBE_033C, 0x7EC0_033D, 0x7EC2_0345, 0x7EC4_0346, 0x7EC6_0347, 0x7EC8_0348, 0x7ECA_0349, 0x7ECC_034A, 0xBEE9_0311, 0x8811_B04F, 0x7E7A_024E, 0xBF82_FD1A] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3eb0, to: 0x3eb4, words: &[0xBF82_004F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x3eb4, to: 0x3fec, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0x7D84_82C1, 0x876A_5B6A, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33C, 0x06D0_7B68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_78F2, 0x08D4_7B6A, 0xBF82_0184] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4554, to: 0x4558, words: &[0xBF82_0026] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4558, to: 0x45b8, words: &[0x7ECC_034D, 0xBEE9_0310, 0x8816_B010, 0x7E82_0211, 0x7E80_0216, 0xBF82_00E4, 0xBF8C_3F70, 0xBF82_0193, 0xBF8C_3F70, 0x7EB6_034B, 0x7E80_035F, 0x7E82_0360, 0x7E90_0361, 0x7E92_0362, 0x7E94_0363, 0x7E96_0364, 0x7E98_0365, 0x7E9A_0366, 0xBE90_0369, 0x7E80_0211, 0xBF82_008E, 0x4A82_8141, 0x7EBA_0341, 0xBF82_00B0] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x45f8, to: 0x45fc, words: &[0xBF82_003F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x45fc, to: 0x46f4, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7967, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0041, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_82C1, 0x8903_C16A, 0x8803_034A, 0x8903_C103, 0x8A03_5B03, 0xBF82_00FA, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_02D9] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x47e0, to: 0x47e4, words: &[0xBF82_02C3] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4874, to: 0x4878, words: &[0xBF82_FF4D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x48f0, to: 0x4900, words: &[0x7E88_033B, 0x3686_B4FF, 0x0000_03FF, 0xBF82_0006] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4900, to: 0x490c, words: &[0xDC30_8000, 0x5A7D_0040, 0xBF82_FF19] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4ab0, to: 0x4ab4, words: &[0xBF82_FD00] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4b0c, to: 0x4b18, words: &[0xBEE9_037E, 0x7DAA_835C, 0xBF88_01A9] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4b90, to: 0x4b94, words: &[0x7E96_035B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4bbc, to: 0x4bc0, words: &[0xBF82_001D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4c30, to: 0x4c34, words: &[0xBF82_FE51] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4edc, to: 0x4ee4, words: &[0xE030_100C, 0x8004_476C] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x4f08, to: 0x4f0c, words: &[0xBF82_FDF4] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5180, to: 0x518c, words: &[0xF090_090A, 0x02E4_6E40, 0x0000_3F41] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5194, to: 0x5198, words: &[0xBF8C_3F70] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x51a0, to: 0x51a4, words: &[0x56DE_DD6D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x51a4, to: 0x51ac, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x51bc, to: 0x51c0, words: &[0xBEFE_0369] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5254, to: 0x5258, words: &[0xBF82_002E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5258, to: 0x5310, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34C, 0xD543_0063, 0x0582_C349, 0xD543_0064, 0x0582_C348, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C545, 0x56C4_C73C, 0x56C4_C93D, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FCB6, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_FF07, 0x7EBE_0340, 0x7EC0_0341, 0x7EC2_0348, 0x7EC4_0349, 0x7EC6_034A, 0x7EC8_034B, 0x7ECA_034C, 0xBF82_FC92] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5648, to: 0x564c, words: &[0xBF82_004F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x564c, to: 0x5784, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDF_036A, 0x7D84_80C1, 0x876A_5F6A, 0x877E_6A7E, 0xBF88_01EB, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33C, 0x06D0_7B68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_78F2, 0x08D4_7B6A, 0xBF82_0180] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5cdc, to: 0x5ce0, words: &[0xBF82_0026] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5ce0, to: 0x5d48, words: &[0x7ECC_034D, 0xBEE9_0310, 0xBEE7_036A, 0x8816_B010, 0x7E82_0211, 0x7E80_0216, 0xBF82_00F2, 0xBF8C_3F70, 0xBF82_0146, 0xBF8C_3F70, 0x7EB6_034B, 0x7E80_035F, 0x7E82_0360, 0x7E90_0361, 0x7E92_0362, 0x7E94_0363, 0x7E96_0364, 0x7E98_0365, 0x7E9A_0366, 0xBE90_0369, 0xBEEA_0367, 0x7E80_0211, 0xBF82_008D, 0x4A80_8141, 0x7EBA_0340, 0xBF82_00AE] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5d80, to: 0x5d84, words: &[0xBF82_003F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5d84, to: 0x5e7c, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7967, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_80C1, 0x8913_C16A, 0x8813_134A, 0x8913_C113, 0x8A13_5F13, 0xBF82_00AE, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_028D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5f6c, to: 0x5f70, words: &[0xBF82_0276] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x5ffc, to: 0x6000, words: &[0xBF82_FF4F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x60b4, to: 0x60c4, words: &[0x3636_B4FF, 0x0000_03FF, 0x4A3A_3681, 0xBF82_0003] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x60c4, to: 0x60d0, words: &[0xDC30_8000, 0x5A7D_0040, 0xBF82_FF0B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x60d0, to: 0x60d8, words: &[0x7E36_033B, 0xBF82_0002] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6108, to: 0x610c, words: &[0xBF82_FD50] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6164, to: 0x6170, words: &[0xBEE9_037E, 0x7DAA_835C, 0xBF88_01A9] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x61e8, to: 0x61ec, words: &[0x7E96_035B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6214, to: 0x6218, words: &[0xBF82_001D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6288, to: 0x628c, words: &[0xBF82_FE9E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6534, to: 0x653c, words: &[0xE030_100C, 0x8004_476C] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6560, to: 0x6564, words: &[0xBF82_FE40] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x67d8, to: 0x67e4, words: &[0xF090_090A, 0x02C4_6E40, 0x0000_3F41] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x67ec, to: 0x67f0, words: &[0xBF8C_3F70] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x67f8, to: 0x67fc, words: &[0x56DE_DD6D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x67fc, to: 0x6804, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x6814, to: 0x6818, words: &[0xBEFE_0369] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x68ac, to: 0x68b0, words: &[0xBF82_002E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x68b0, to: 0x6968, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34C, 0xD543_0063, 0x0582_C349, 0xD543_0064, 0x0582_C348, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C545, 0x56C4_C73C, 0x56C4_C93D, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FD04, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_FF07, 0x7EBE_0340, 0x7EC0_0341, 0x7EC2_0348, 0x7EC4_0349, 0x7EC6_034A, 0x7EC8_034B, 0x7ECA_034C, 0xBF82_FCDE] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7490, to: 0x7494, words: &[0xBF82_004F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7494, to: 0x75d0, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDA_036A, 0xBED2_037E, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0402, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8004_645F, 0xE030_2038, 0x8004_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEDB_037E, 0x7E20_0565, 0xD4D2_007E, 0x0202_CA10, 0xF408_0405, 0x2000_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8004_6660, 0xBEDB_475B, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7767, 0xBF82_0183] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7b34, to: 0x7b38, words: &[0xBF82_0026] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7b38, to: 0x7b70, words: &[0xBF8C_3F70, 0xBF82_00EF, 0xBF8C_3F70, 0x7EB6_034A, 0x7E7C_035F, 0x7E7E_0360, 0x7E8E_0361, 0x7E90_0362, 0x7E92_0363, 0x7E94_0364, 0x7E96_0365, 0x7E98_0366, 0x7E82_024C, 0xBF82_0095] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7bd8, to: 0x7bdc, words: &[0xBF82_003F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7bdc, to: 0x7cd4, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_005B, 0x0202_C480, 0x896A_5B6A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB010_01B6, 0xBE91_03FF, 0x00C0_0000, 0xBE92_03FF, 0x1450_0000, 0xBE93_0380, 0xBEE9_037E, 0xBEDB_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x0098_6B68, 0xBEDB_475B, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0x7E84_0323, 0xBF82_0000, 0x8A7E_5A52, 0x7D8C_2723, 0x7E80_02C1, 0x7E84_0323, 0x8810_686A, 0x8910_C110, 0x877E_107E, 0xBF88_0208, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0291] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7dc0, to: 0x7dc4, words: &[0xBF82_0277] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7ea4, to: 0x7ea8, words: &[0xBF82_FD7B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7ef0, to: 0x7ef4, words: &[0x7E94_035B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7ef4, to: 0x7ef8, words: &[0xBF82_001D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x7f68, to: 0x7f6c, words: &[0xBF82_FEF5] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x821c, to: 0x8224, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8234, to: 0x8238, words: &[0xBF82_FEA1] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x84a0, to: 0x84ac, words: &[0xF090_090A, 0x02E4_6E3F, 0x0000_4240] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x84b4, to: 0x84b8, words: &[0xBF8C_3F70] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x84bc, to: 0x84c0, words: &[0x56DE_DD6D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x84c0, to: 0x84c4, words: &[0x7C0C_7D6F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x84cc, to: 0x84d0, words: &[0x7C12_7D6F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8664, to: 0x8674, words: &[0x7E56_033A, 0x362A_B4FF, 0x0000_03FF, 0xBF82_0007] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8678, to: 0x8684, words: &[0xDC30_8000, 0x5A7D_003E, 0xBF82_FD2D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8714, to: 0x8718, words: &[0xBF82_002E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8718, to: 0x87d0, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34B, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_FCF7, 0x067C_DB3E, 0x7D84_8A82, 0xBF82_FEA6, 0x7EBE_033E, 0x7EC0_033F, 0x7EC2_0347, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034A, 0x7ECA_034B, 0x7ECC_034C, 0x8811_B04D, 0x7E7E_024C, 0x7E7C_0211, 0xBF82_FFAA] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8b00, to: 0x8b04, words: &[0xBF82_004F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x8b04, to: 0x8c40, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDE_036A, 0xBED0_037E, 0x877E_6A7E, 0xBF88_01EB, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEDF_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEDF_475F, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD00, 0x56CC_CF07, 0x56CC_D109, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7767, 0xBF82_017F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9194, to: 0x9198, words: &[0xBF82_0026] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9198, to: 0x91dc, words: &[0x7E7C_0211, 0xBF82_0284, 0xBF8C_3F70, 0xBF82_00ED, 0xBF8C_3F70, 0x7EB6_034A, 0x7E7C_035F, 0x7E7E_0360, 0x7E8E_0361, 0x7E90_0362, 0x7E92_0363, 0x7E94_0364, 0x7E96_0365, 0x7E98_0366, 0xBE91_0369, 0x7E82_024D, 0xBF82_0092] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9238, to: 0x923c, words: &[0xBF82_003F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x923c, to: 0x9334, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_005F, 0x0202_C480, 0x896A_5F6A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEDF_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEDF_475F, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0x7E7C_0323, 0xBF82_0000, 0x8A7E_5E50, 0x7D8C_2723, 0x7E80_02C1, 0x7E7C_0323, 0x8811_686A, 0x8911_C111, 0x877E_117E, 0xBF88_0208, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0251] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9420, to: 0x9424, words: &[0xBF82_0237] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9504, to: 0x9508, words: &[0xBF82_FD7F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9550, to: 0x9554, words: &[0x7E94_035B] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9554, to: 0x9558, words: &[0xBF82_001D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x95c8, to: 0x95cc, words: &[0xBF82_FEF7] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x987c, to: 0x9884, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9894, to: 0x9898, words: &[0xBF82_FEA1] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9b00, to: 0x9b0c, words: &[0xF090_090A, 0x02C4_6E3F, 0x0000_4240] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9b14, to: 0x9b18, words: &[0xBF8C_3F70] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9b1c, to: 0x9b20, words: &[0x56DE_DD6D] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9b20, to: 0x9b24, words: &[0x7C0C_7D6F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9b2c, to: 0x9b30, words: &[0x7C12_7D6F] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9b9c, to: 0x9bb0, words: &[0x7E38_033A, 0x3634_B4FF, 0x0000_03FF, 0x4A34_3481, 0xBF82_0006] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9bb0, to: 0x9bbc, words: &[0xDC30_8000, 0x5A7D_003E, 0xBF82_FD79] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9c74, to: 0x9c78, words: &[0xBF82_002E] },
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0x9c78, to: 0x9d30, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34B, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_FD3A, 0x067C_DB3E, 0x7D84_8A82, 0xBF82_FEE6, 0x7EBE_033E, 0x7EC0_033F, 0x7EC2_0347, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034A, 0x7ECA_034B, 0x7ECC_034C, 0xBEE9_0311, 0x8811_B04C, 0x7E7E_024D, 0xBF82_FD1A] },
    // 381ef16494cc782d, sites 0, 1, 2, 3, 4, 5
    // water: decals without the test flag are tested too by the rows at 0x15f4, 0x1ca4, 0x4c04, 0x52b4, 0x625c, 0x690c; leave those out and they stay solid there
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0xac0, to: 0xac4, words: &[0xBF82_004F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0xac4, to: 0xbfc, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0x7D84_7AC1, 0x876A_5B6A, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD08, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D339, 0x06D0_7568, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_72F2, 0x08D4_756A, 0xBF82_0184] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1164, to: 0x1168, words: &[0xBF82_0026] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1168, to: 0x11c8, words: &[0x7ECC_034A, 0xBEE9_0310, 0x8816_B010, 0x7E7C_0211, 0x7E7A_0216, 0xBF82_00E5, 0xBF8C_3F70, 0xBF82_0149, 0xBF8C_3F70, 0x7EB6_0348, 0x7E7A_035F, 0x7E7C_0360, 0x7E8A_0361, 0x7E8C_0362, 0x7E8E_0363, 0x7E90_0364, 0x7E92_0365, 0x7E94_0366, 0xBE90_0369, 0x7E7A_0211, 0xBF82_008E, 0x4A7A_7B3E, 0x7EBA_033D, 0xBF82_00B0] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1208, to: 0x120c, words: &[0xBF82_003F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x120c, to: 0x1304, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7367, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_003D, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_34C1, 0xD4C2_0003, 0x0002_7AC1, 0x8703_036A, 0x8A03_5B03, 0xBF82_00B0, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_028F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x13f0, to: 0x13f4, words: &[0xBF82_0279] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1484, to: 0x1488, words: &[0xBF82_FF4D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1508, to: 0x1510, words: &[0x7E7C_0338, 0xBF82_0004] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1514, to: 0x1520, words: &[0xDC30_8000, 0x5A7D_003D, 0xBF82_FF18] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1520, to: 0x152c, words: &[0x367E_B4FF, 0x0000_03FF, 0xBF82_0001] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1598, to: 0x159c, words: &[0xBF82_FD4A] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x15f4, to: 0x1600, words: &[0xBEE9_037E, 0x7DAA_7D5C, 0xBF88_01A9] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1678, to: 0x167c, words: &[0x7E90_035B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x16a4, to: 0x16a8, words: &[0xBF82_001D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1718, to: 0x171c, words: &[0xBF82_FE9B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x19cc, to: 0x19d4, words: &[0xE030_100C, 0x8004_446C] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x19f0, to: 0x19f4, words: &[0xBF82_FE3E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1c68, to: 0x1c74, words: &[0xF090_090A, 0x02E4_6E3D, 0x0000_3C3E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1c7c, to: 0x1c80, words: &[0xBF8C_3F70] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1c88, to: 0x1c8c, words: &[0x56DE_DD6D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1c8c, to: 0x1c94, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1ca4, to: 0x1ca8, words: &[0xBEFE_0369] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1d3c, to: 0x1d40, words: &[0xBF82_002E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x1d40, to: 0x1df8, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C349, 0xD543_0063, 0x0582_C346, 0xD543_0064, 0x0582_C345, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C542, 0x56C4_C739, 0x56C4_C93A, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FD00, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8882, 0xBF82_FF07, 0x7EBE_033D, 0x7EC0_033E, 0x7EC2_0345, 0x7EC4_0346, 0x7EC6_0347, 0x7EC8_0348, 0x7ECA_0349, 0xBF82_FCDC] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2240, to: 0x2244, words: &[0xBF82_004F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2244, to: 0x2380, words: &[0xE034_2000, 0x800A_5F3D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0xBED2_037E, 0x877E_6A7E, 0xBF88_01ED, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_623D, 0xE030_2054, 0x800A_633D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD08, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D339, 0x06D0_7568, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_72F2, 0x08D4_756A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7367, 0xBF82_0181] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x28dc, to: 0x28e0, words: &[0xBF82_0026] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x28e0, to: 0x2924, words: &[0x7E78_0211, 0xBF82_028E, 0xBF8C_3F70, 0xBF82_00ED, 0xBF8C_3F70, 0x7EB6_0349, 0x7E78_035F, 0x7E7A_0360, 0x7E8A_0361, 0x7E8C_0362, 0x7E8E_0363, 0x7E90_0364, 0x7E92_0365, 0x7E94_0366, 0xBE91_0369, 0x7E7E_024D, 0xBF82_0092] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2980, to: 0x2984, words: &[0xBF82_003F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2984, to: 0x2a7c, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_003E, 0x01A9_8280, 0x7E78_0328, 0xBF82_0000, 0x8A7E_5B52, 0x7D8C_2728, 0x7E7C_02C1, 0x7E78_0328, 0x8811_0C6A, 0x8911_C111, 0x877E_117E, 0xBF88_0208, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0251] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2b68, to: 0x2b6c, words: &[0xBF82_0237] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2c4c, to: 0x2c50, words: &[0xBF82_FD7D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2c98, to: 0x2c9c, words: &[0x7E92_035B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2c9c, to: 0x2ca0, words: &[0xBF82_001D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2d10, to: 0x2d14, words: &[0xBF82_FEF7] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2fc4, to: 0x2fcc, words: &[0xE030_100C, 0x8004_446C] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x2fe8, to: 0x2fec, words: &[0xBF82_FE9E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3248, to: 0x3254, words: &[0xF090_090A, 0x02E4_6E3D, 0x0000_403E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x325c, to: 0x3260, words: &[0xBF8C_3F70] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3264, to: 0x3268, words: &[0x56DE_DD6D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3268, to: 0x326c, words: &[0x7C0C_796F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3274, to: 0x3278, words: &[0x7C12_796F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x330c, to: 0x331c, words: &[0x7E4E_0338, 0x3648_B4FF, 0x0000_03FF, 0xBF82_0007] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3320, to: 0x332c, words: &[0xDC30_8000, 0x5A7D_003C, 0xBF82_FD6F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x33bc, to: 0x33c0, words: &[0xBF82_002E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x33c0, to: 0x3478, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34A, 0xD543_0063, 0x0582_C346, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C542, 0x56C4_C739, 0x56C4_C93A, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53C, 0x7D8A_BE80, 0xBF82_FD3A, 0x0678_DB3C, 0x7D84_8882, 0xBF82_FEE9, 0x7EBE_033C, 0x7EC0_033D, 0x7EC2_0345, 0x7EC4_0346, 0x7EC6_0347, 0x7EC8_0348, 0x7ECA_0349, 0x7ECC_034A, 0xBEE9_0311, 0x8811_B04E, 0x7E7A_024D, 0xBF82_FD1A] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3fa8, to: 0x3fac, words: &[0xBF82_004F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x3fac, to: 0x40e4, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0x7D84_82C1, 0x876A_5B6A, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD08, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33C, 0x06D0_7B68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_78F2, 0x08D4_7B6A, 0xBF82_0184] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x464c, to: 0x4650, words: &[0xBF82_0026] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4650, to: 0x46b0, words: &[0x7ECC_034D, 0xBEE9_0310, 0x8816_B010, 0x7E82_0211, 0x7E80_0216, 0xBF82_00E4, 0xBF8C_3F70, 0xBF82_0193, 0xBF8C_3F70, 0x7EB6_034B, 0x7E80_035F, 0x7E82_0360, 0x7E90_0361, 0x7E92_0362, 0x7E94_0363, 0x7E96_0364, 0x7E98_0365, 0x7E9A_0366, 0xBE90_0369, 0x7E80_0211, 0xBF82_008E, 0x4A82_8141, 0x7EBA_0341, 0xBF82_00B0] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x46f0, to: 0x46f4, words: &[0xBF82_003F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x46f4, to: 0x47ec, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7967, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0041, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_82C1, 0x8903_C16A, 0x8803_0349, 0x8903_C103, 0x8A03_5B03, 0xBF82_00FA, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_02D9] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x48d8, to: 0x48dc, words: &[0xBF82_02C3] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x496c, to: 0x4970, words: &[0xBF82_FF4D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x49e8, to: 0x49f8, words: &[0x7E88_033B, 0x3686_B4FF, 0x0000_03FF, 0xBF82_0006] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x49f8, to: 0x4a04, words: &[0xDC30_8000, 0x5A7D_0040, 0xBF82_FF19] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4ba8, to: 0x4bac, words: &[0xBF82_FD00] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4c04, to: 0x4c10, words: &[0xBEE9_037E, 0x7DAA_835C, 0xBF88_01A9] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4c88, to: 0x4c8c, words: &[0x7E96_035B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4cb4, to: 0x4cb8, words: &[0xBF82_001D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4d28, to: 0x4d2c, words: &[0xBF82_FE51] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x4fd4, to: 0x4fdc, words: &[0xE030_100C, 0x8004_476C] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5000, to: 0x5004, words: &[0xBF82_FDF4] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5278, to: 0x5284, words: &[0xF090_090A, 0x02E4_6E40, 0x0000_3F41] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x528c, to: 0x5290, words: &[0xBF8C_3F70] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5298, to: 0x529c, words: &[0x56DE_DD6D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x529c, to: 0x52a4, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x52b4, to: 0x52b8, words: &[0xBEFE_0369] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x534c, to: 0x5350, words: &[0xBF82_002E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5350, to: 0x5408, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34C, 0xD543_0063, 0x0582_C349, 0xD543_0064, 0x0582_C348, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C545, 0x56C4_C73C, 0x56C4_C93D, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FCB6, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_FF07, 0x7EBE_0340, 0x7EC0_0341, 0x7EC2_0348, 0x7EC4_0349, 0x7EC6_034A, 0x7EC8_034B, 0x7ECA_034C, 0xBF82_FC92] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5740, to: 0x5744, words: &[0xBF82_004F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5744, to: 0x587c, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDF_036A, 0x7D84_80C1, 0x876A_5F6A, 0x877E_6A7E, 0xBF88_01EB, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD08, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33C, 0x06D0_7B68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_78F2, 0x08D4_7B6A, 0xBF82_0180] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5dd4, to: 0x5dd8, words: &[0xBF82_0026] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5dd8, to: 0x5e40, words: &[0x7ECC_034D, 0xBEE9_0310, 0xBEE8_036A, 0x8816_B010, 0x7E82_0211, 0x7E80_0216, 0xBF82_00F3, 0xBF8C_3F70, 0xBF82_0146, 0xBF8C_3F70, 0x7EB6_034B, 0x7E80_035F, 0x7E82_0360, 0x7E90_0361, 0x7E92_0362, 0x7E94_0363, 0x7E96_0364, 0x7E98_0365, 0x7E9A_0366, 0xBE90_0369, 0xBEEA_0368, 0x7E80_0211, 0xBF82_008D, 0x4A80_8141, 0x7EBA_0340, 0xBF82_00AE] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5e78, to: 0x5e7c, words: &[0xBF82_003F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x5e7c, to: 0x5f74, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7967, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_80C1, 0x8913_C16A, 0x8813_1349, 0x8913_C113, 0x8A13_5F13, 0xBF82_00AE, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_028D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x6064, to: 0x6068, words: &[0xBF82_0276] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x60f4, to: 0x60f8, words: &[0xBF82_FF4F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x61ac, to: 0x61c0, words: &[0x7E38_033B, 0x3634_B4FF, 0x0000_03FF, 0x4A34_3481, 0xBF82_0006] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x61c0, to: 0x61cc, words: &[0xDC30_8000, 0x5A7D_0040, 0xBF82_FF0A] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x6200, to: 0x6204, words: &[0xBF82_FD50] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x625c, to: 0x6268, words: &[0xBEE9_037E, 0x7DAA_835C, 0xBF88_01A9] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x62e0, to: 0x62e4, words: &[0x7E96_035B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x630c, to: 0x6310, words: &[0xBF82_001D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x6380, to: 0x6384, words: &[0xBF82_FE9E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x662c, to: 0x6634, words: &[0xE030_100C, 0x8004_476C] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x6658, to: 0x665c, words: &[0xBF82_FE40] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x68d0, to: 0x68dc, words: &[0xF090_090A, 0x02C4_6E40, 0x0000_3F41] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x68e4, to: 0x68e8, words: &[0xBF8C_3F70] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x68f0, to: 0x68f4, words: &[0x56DE_DD6D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x68f4, to: 0x68fc, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x690c, to: 0x6910, words: &[0xBEFE_0369] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x69a4, to: 0x69a8, words: &[0xBF82_002E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x69a8, to: 0x6a60, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34C, 0xD543_0063, 0x0582_C349, 0xD543_0064, 0x0582_C348, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C545, 0x56C4_C73C, 0x56C4_C93D, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FD04, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_FF07, 0x7EBE_0340, 0x7EC0_0341, 0x7EC2_0348, 0x7EC4_0349, 0x7EC6_034A, 0x7EC8_034B, 0x7ECA_034C, 0xBF82_FCDE] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7584, to: 0x7588, words: &[0xBF82_004E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7588, to: 0x76c0, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDB_036A, 0xBED1_037E, 0x877E_6A7E, 0xBF88_01F1, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0402, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8004_645F, 0xE030_2038, 0x8004_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E20_0565, 0xD4D2_007E, 0x0202_CA10, 0xF408_0405, 0x2000_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8004_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD08, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0xBF82_0185] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7c2c, to: 0x7c30, words: &[0xBF82_0026] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7c30, to: 0x7c68, words: &[0xBF8C_3F70, 0xBF82_00EF, 0xBF8C_3F70, 0x7EB6_034A, 0x7E7C_035F, 0x7E7E_0360, 0x7E8E_0361, 0x7E90_0362, 0x7E92_0363, 0x7E94_0364, 0x7E96_0365, 0x7E98_0366, 0x7E82_024B, 0xBF82_0095] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7cd0, to: 0x7cd4, words: &[0xBF82_003F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7cd4, to: 0x7dd0, words: &[0x06CE_7767, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB010_01B6, 0xBE91_03FF, 0x00C0_0000, 0xBE92_03FF, 0x1450_0000, 0xBE93_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x0098_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0x7E84_0322, 0xBF82_0000, 0x8A7E_5B51, 0x7D8C_2722, 0x7E80_02C1, 0x7E84_0322, 0x8810_496A, 0x8910_C110, 0x877E_107E, 0xBF88_0207, 0xBF82_0081, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0290] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7eb8, to: 0x7ebc, words: &[0xBF82_0277] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7f9c, to: 0x7fa0, words: &[0xBF82_FD7A] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7fe8, to: 0x7fec, words: &[0x7E94_035B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x7fec, to: 0x7ff0, words: &[0xBF82_001D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8060, to: 0x8064, words: &[0xBF82_FEF5] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8314, to: 0x831c, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x832c, to: 0x8330, words: &[0xBF82_FEA2] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8598, to: 0x85a4, words: &[0xF090_090A, 0x02E4_6E3F, 0x0000_4240] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x85ac, to: 0x85b0, words: &[0xBF8C_3F70] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x85b4, to: 0x85b8, words: &[0x56DE_DD6D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x85b8, to: 0x85bc, words: &[0x7C0C_7D6F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x85c4, to: 0x85c8, words: &[0x7C12_7D6F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x875c, to: 0x876c, words: &[0x7E56_033A, 0x364E_B4FF, 0x0000_03FF, 0xBF82_0007] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8770, to: 0x877c, words: &[0xDC30_8000, 0x5A7D_003E, 0xBF82_FD2D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x880c, to: 0x8810, words: &[0xBF82_002E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8810, to: 0x88c8, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34B, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_FCF7, 0x067C_DB3E, 0x7D84_8A82, 0xBF82_FEA6, 0x7EBE_033E, 0x7EC0_033F, 0x7EC2_0347, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034A, 0x7ECA_034B, 0x7ECC_034C, 0x8811_B04C, 0x7E7E_024B, 0x7E7C_0211, 0xBF82_FFAA] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8bf8, to: 0x8bfc, words: &[0xBF82_004F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x8bfc, to: 0x8d38, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEDF_036A, 0xBECF_037E, 0x877E_6A7E, 0xBF88_01EB, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_0502, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8005_645F, 0xE030_2038, 0x8005_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7E28_0565, 0xD4D2_007E, 0x0202_CA14, 0xF408_0505, 0x2800_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8005_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD08, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7767, 0xBF82_017F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x928c, to: 0x9290, words: &[0xBF82_0026] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9290, to: 0x92d4, words: &[0x7E34_0211, 0xBF82_0283, 0xBF8C_3F70, 0xBF82_00ED, 0xBF8C_3F70, 0x7EB6_034A, 0x7E34_035F, 0x7E36_0360, 0x7E8E_0361, 0x7E90_0362, 0x7E92_0363, 0x7E94_0364, 0x7E96_0365, 0x7E98_0366, 0xBE91_0369, 0x7E82_024C, 0xBF82_0092] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9330, to: 0x9334, words: &[0xBF82_003F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9334, to: 0x942c, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB014_01B6, 0xBE95_03FF, 0x00C0_0000, 0xBE96_03FF, 0x1450_0000, 0xBE97_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EC0_0564, 0xD4D2_007E, 0x0202_C860, 0xF40C_1805, 0xC000_0000, 0xBF8C_C07F, 0xF090_0208, 0x00B8_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0x7E7C_0322, 0xBF82_0000, 0x8A7E_5F4F, 0x7D8C_2722, 0x7E80_02C1, 0x7E7C_0322, 0x8811_496A, 0x8911_C111, 0x877E_117E, 0xBF88_0208, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0251] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9518, to: 0x951c, words: &[0xBF82_0237] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x95fc, to: 0x9600, words: &[0xBF82_FD7F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9648, to: 0x964c, words: &[0x7E94_035B] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x964c, to: 0x9650, words: &[0xBF82_001D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x96c0, to: 0x96c4, words: &[0xBF82_FEF7] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9974, to: 0x997c, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x998c, to: 0x9990, words: &[0xBF82_FEA1] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9bf8, to: 0x9c04, words: &[0xF090_090A, 0x02C4_6E3F, 0x0000_4240] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9c0c, to: 0x9c10, words: &[0xBF8C_3F70] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9c14, to: 0x9c18, words: &[0x56DE_DD6D] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9c18, to: 0x9c1c, words: &[0x7C0C_7D6F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9c24, to: 0x9c28, words: &[0x7C12_7D6F] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9c94, to: 0x9ca4, words: &[0x3634_B4FF, 0x0000_03FF, 0x4A36_3481, 0xBF82_0003] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9ca4, to: 0x9cb0, words: &[0xDC30_8000, 0x5A7D_001A, 0xBF82_FD7A] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9cb0, to: 0x9cb8, words: &[0x7E34_033A, 0xBF82_0002] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9d6c, to: 0x9d70, words: &[0xBF82_002E] },
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0x9d70, to: 0x9e28, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34B, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_FD3A, 0x067C_DB3E, 0x7D84_8A82, 0xBF82_FEE6, 0x7EBE_031A, 0x7EC0_031B, 0x7EC2_0347, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034A, 0x7ECA_034B, 0x7ECC_034C, 0xBEE9_0311, 0x8811_B04B, 0x7E36_024C, 0xBF82_FD1A] },
    // 0fa0a1fcb90a8d21, sites 0, 1
    // water: decals without the test flag are tested too by the rows at 0x16f4, 0x1dcc; leave those out and they stay solid there
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0xa98, to: 0xa9c, words: &[0xBF82_004F] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0xa9c, to: 0xbd4, words: &[0xBEFE_0313, 0xE034_2000, 0x800A_5F5D, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0x7D84_84C1, 0x876A_676A, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1602, 0xFA00_0020, 0xE030_200C, 0x800A_625D, 0xE030_2054, 0x800A_635D, 0xBF8C_C07F, 0xE030_2030, 0x8016_645F, 0xE030_2038, 0x8016_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EB0_0565, 0xD4D2_007E, 0x0202_CA58, 0xF408_1605, 0xB000_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8016_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD09, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33D, 0x06D0_7D68, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_7AF2, 0x08D4_7D6A, 0xBF82_0184] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x113c, to: 0x1140, words: &[0xBF82_0026] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1140, to: 0x11a0, words: &[0x7ECC_034E, 0xBEE9_0310, 0x8816_B010, 0x7E84_0211, 0x7E82_0216, 0xBF82_00E4, 0xBF8C_3F70, 0xBF82_0193, 0xBF8C_3F70, 0x7EB6_034C, 0x7E82_035F, 0x7E84_0360, 0x7E92_0361, 0x7E94_0362, 0x7E96_0363, 0x7E98_0364, 0x7E9A_0365, 0x7E9C_0366, 0xBE90_0369, 0x7E82_0211, 0xBF82_008E, 0x4A84_8342, 0x7EBA_0342, 0xBF82_00B0] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x11e0, to: 0x11e4, words: &[0xBF82_003F] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x11e4, to: 0x12dc, words: &[0xD54B_0067, 0x059E_D36A, 0x06CE_7B67, 0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB058_01B6, 0xBED9_03FF, 0x00C0_0000, 0xBEDA_03FF, 0x1450_0000, 0xBEDB_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EA0_0564, 0xD4D2_007E, 0x0202_C850, 0xF40C_1405, 0xA000_0000, 0xBF8C_C07F, 0xF090_0208, 0x02D4_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0042, 0x01A9_8280, 0xBF82_0000, 0xBEFE_0313, 0x7D84_52C1, 0xD4C2_0003, 0x0002_84C1, 0x8703_036A, 0x8A03_6703, 0xBF82_00FA, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_02E3] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x13c8, to: 0x13cc, words: &[0xBF82_02CD] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x145c, to: 0x1460, words: &[0xBF82_FF4D] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x14d8, to: 0x14e8, words: &[0x7E8A_033C, 0x3688_B4FF, 0x0000_03FF, 0xBF82_0006] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x14e8, to: 0x14f4, words: &[0xDC30_8000, 0x5A7D_0041, 0xBF82_FF19] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1698, to: 0x169c, words: &[0xBF82_FD00] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x16f4, to: 0x1700, words: &[0xBEE9_037E, 0x7DAA_855C, 0xBF88_01B3] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1778, to: 0x177c, words: &[0x7E98_035B] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x17a4, to: 0x17a8, words: &[0xBF82_001D] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1818, to: 0x181c, words: &[0xBF82_FE51] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1ab4, to: 0x1abc, words: &[0xE030_100C, 0x8004_486C] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1b00, to: 0x1b04, words: &[0xBF82_FDF0] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1d90, to: 0x1d9c, words: &[0xF090_090A, 0x0164_6E41, 0x0000_4042] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1da4, to: 0x1da8, words: &[0xBF8C_3F70] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1db0, to: 0x1db4, words: &[0x56DE_DD6D] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1db4, to: 0x1dbc, words: &[0x7C06_DF5E, 0xBF80_0000] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1dcc, to: 0x1dd0, words: &[0xBEFE_0369] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1e64, to: 0x1e68, words: &[0xBF82_002E] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x1e68, to: 0x1f20, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34D, 0xD543_0063, 0x0582_C34A, 0xD543_0064, 0x0582_C349, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C546, 0x56C4_C73D, 0x56C4_C93E, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C4FF, 0x3DCC_CCCD, 0x7EBC_02FF, 0x3DCC_CCCD, 0x7D8A_BE80, 0xBF82_FCAC, 0x58BC_BD6D, 0x3FB3_3333, 0x7D84_8E82, 0xBF82_FF01, 0x7EBE_0341, 0x7EC0_0342, 0x7EC2_0349, 0x7EC4_034A, 0x7EC6_034B, 0x7EC8_034C, 0x7ECA_034D, 0xBF82_FC88] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2330, to: 0x2334, words: &[0xBF82_004F] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2334, to: 0x2470, words: &[0xE034_2000, 0x800A_5F3F, 0xBF8C_3F70, 0xD549_005C, 0x0205_155F, 0x2CD8_BE96, 0x7D84_D8FF, 0x0000_00D9, 0xD501_006C, 0x01A9_8280, 0x36DA_D8F2, 0x36D8_D8AC, 0x36C0_C090, 0x7D8A_C080, 0xBEE7_036A, 0xBEC8_037E, 0x877E_6A7E, 0xBF88_01EF, 0xD548_005F, 0x0239_155A, 0x36C0_B4FF, 0x0000_03FF, 0xF408_1602, 0xFA00_0020, 0xE030_200C, 0x800A_623F, 0xE030_2054, 0x800A_633F, 0xBF8C_C07F, 0xE030_2030, 0x8016_645F, 0xE030_2038, 0x8016_655F, 0xBF8C_3F70, 0x34C8_C885, 0x34CA_CA85, 0x7D84_C480, 0xD501_0061, 0x01A9_2080, 0xBEE9_037E, 0xBEE8_037E, 0x7EB0_0565, 0xD4D2_007E, 0x0202_CA58, 0xF408_1605, 0xB000_0000, 0xBF8C_C07F, 0xE03C_3000, 0x8016_6660, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x10CC_CD09, 0x56CC_CF06, 0x56CC_D107, 0x2CCE_B681, 0xD56A_0068, 0x0202_CEFF, 0xAAAA_AAAB, 0x2CD0_D083, 0x16D2_D08C, 0x4CCE_D367, 0x36D2_B681, 0x7ECE_0D67, 0x7ED0_0D68, 0x7ED2_0D69, 0xD54B_0068, 0x05A2_D33B, 0x06D0_7968, 0xD508_8068, 0x0202_D0FF, 0x3DAA_AAAB, 0x08D4_76F2, 0x08D4_796A, 0xD54B_0067, 0x059E_D36A, 0x06CE_7767, 0xBF82_0183] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x29d4, to: 0x29d8, words: &[0xBF82_0026] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x29d8, to: 0x2a10, words: &[0xBF8C_3F70, 0xBF82_00EF, 0xBF8C_3F70, 0x7EB6_034A, 0x7E7C_035F, 0x7E7E_0360, 0x7E8E_0361, 0x7E90_0362, 0x7E92_0363, 0x7E94_0364, 0x7E96_0365, 0x7E98_0366, 0x7E82_023B, 0xBF82_0095] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2a78, to: 0x2a7c, words: &[0xBF82_003F] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2a7c, to: 0x2b74, words: &[0xD54B_8067, 0x23C9_FF67, 0x3DAA_AAAB, 0x08D2_D0F2, 0x7C08_CC80, 0xD501_006A, 0x01A9_FE80, 0x40E0_0000, 0xD4C5_0068, 0x0202_C480, 0x896A_686A, 0xD501_006B, 0x01A9_FE80, 0x40E0_0000, 0x02D0_D368, 0x06D0_D568, 0x06D2_D767, 0x10D0_D0FF, 0x3E00_0000, 0x10D2_D2FF, 0x3E00_0000, 0x7ED4_0280, 0xB058_01B6, 0xBED9_03FF, 0x00C0_0000, 0xBEDA_03FF, 0x1450_0000, 0xBEDB_0380, 0xBEE9_037E, 0xBEE8_037E, 0x7EA0_0564, 0xD4D2_007E, 0x0202_C850, 0xF40C_1405, 0xA000_0000, 0xBF8C_C07F, 0xF090_0208, 0x02D4_6B68, 0xBEE8_4768, 0xBF89_FFF6, 0xBEFE_0369, 0xBF8C_3F70, 0x7C0C_C76B, 0xD501_0040, 0x01A9_8280, 0x7E84_032A, 0xBF82_0000, 0x8A7E_6748, 0x7D8C_2D2A, 0x7E80_02C1, 0x7E84_032A, 0x8810_0F6A, 0x8910_C110, 0x877E_107E, 0xBF88_020E, 0xBF82_0082, 0xE030_0004, 0x8004_5F00, 0xBF8C_3F70, 0x36BE_BF5C, 0x2CC0_BE87, 0xBF82_0297] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2c60, to: 0x2c64, words: &[0xBF82_027D] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2d44, to: 0x2d48, words: &[0xBF82_FD7B] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2d90, to: 0x2d94, words: &[0x7E94_035B] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2d94, to: 0x2d98, words: &[0xBF82_001D] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x2e08, to: 0x2e0c, words: &[0xBF82_FEF5] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x30bc, to: 0x30c4, words: &[0xE030_100C, 0x8004_466C] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x30d4, to: 0x30d8, words: &[0xBF82_FEA1] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x3358, to: 0x3364, words: &[0xF090_090A, 0x0164_6E3F, 0x0000_4240] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x336c, to: 0x3370, words: &[0xBF8C_3F70] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x3374, to: 0x3378, words: &[0x56DE_DD6D] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x3378, to: 0x337c, words: &[0x7C0C_7D6F] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x3384, to: 0x3388, words: &[0x7C12_7D6F] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x351c, to: 0x352c, words: &[0x7E48_033A, 0x3634_B4FF, 0x0000_03FF, 0xBF82_0007] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x3530, to: 0x353c, words: &[0xDC30_8000, 0x5A7D_003E, 0xBF82_FD27] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x35cc, to: 0x35d0, words: &[0xBF82_002E] },
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x35d0, to: 0x3688, words: &[0x36C0_C0FF, 0x01FF_FFFC, 0x2CC2_BE83, 0x36C2_C2BC, 0xD543_0062, 0x0582_C34B, 0xD543_0063, 0x0582_C348, 0xD543_0064, 0x0582_C347, 0xE030_1000, 0x8004_6262, 0xE030_1000, 0x8004_6363, 0xE030_1000, 0x8004_6464, 0xBF8C_3F70, 0x7EC4_2962, 0x7EC6_2963, 0x7EC8_2964, 0x10C4_C544, 0x56C4_C73B, 0x56C4_C93C, 0x10C4_C4FF, 0x3B80_8081, 0x20C4_C4FF, 0x3A83_126F, 0x7EC4_5562, 0x10C4_C53E, 0x7D8A_BE80, 0xBF82_FCF1, 0x067C_DB3E, 0x7D84_8A82, 0xBF82_FEA0, 0x7EBE_033E, 0x7EC0_033F, 0x7EC2_0347, 0x7EC4_0348, 0x7EC6_0349, 0x7EC8_034A, 0x7ECA_034B, 0x7ECC_034C, 0x8811_B043, 0x7E7E_023B, 0x7E7C_0211, 0xBF82_FFAA] },
    // The programs that shade a hit on such a square: its picture at the finest level too (v_mov_b32 .., 1.0 as it was).
    // 46539424133f9b74
    // 7f05ddab771799a9
    Code { len: 85504, fnv: 0xf45c_13ba_780b_8d00, every_host: true, from: 0xe08, to: 0xe0c, words: &[0x7E2A_0280] },
    // Grass in reflections, shaded by standard_albedo: that has one roughness for all it shades, and blades mirrored the sky.
    // What has grass's mask (0x02) takes its roughness from its second texture, and the ground's colour as
    // `grass_batch`'s pixel shader does; the colour is in the lowest bytes of its matrix (`rtultra/grass.rs`).
    // standard_albedo, what the camera sees well (f429d6151c64ce9e)
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xa68, to: 0xb04, words: &[0xBF82_FFD2, 0x0E40_3920, 0x7EEA_0280, 0x2CE8_1E98, 0xBE88_037E, 0x7DA4_E882, 0xBF88_005A, 0xBF8C_C07F, 0xF420_0086, 0xFA00_0030, 0x7EEA_02F2, 0xBF8C_C07F, 0xBF07_8002, 0xBF84_003E, 0x9003_8302, 0x8703_BC03, 0x9006_8702, 0x8706_FF06, 0x01FF_FFFC, 0xD543_0075, 0x001A_3603, 0xD543_0076, 0x001A_3403, 0xD543_0071, 0x001A_3203, 0xE030_1000, 0x8003_7575, 0xE030_1000, 0x8003_7676, 0xE030_1000, 0x8003_7171, 0xBF8C_3F70, 0x7EEA_2375, 0x7EEC_2376, 0x7EE2_2371, 0x0EEA_3975, 0x56EA_1D76, 0x56EA_1B71, 0xBF82_0023], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xb88, to: 0xc0c, words: &[0xBE83_037E, 0xBF82_FF8D, 0x10EA_EAFF, 0x3B80_8081, 0x7EE2_2316, 0x10E2_E2FF, 0x3B80_8081, 0xD54B_0071, 0x03CE_E371, 0xD54B_0071, 0x03CA_E375, 0x7EE4_2313, 0x10E4_E4FF, 0x3B80_8081, 0xD54B_0072, 0x03CE_E572, 0xD54B_0072, 0x03CA_E575, 0x7EE6_2310, 0x10E6_E6FF, 0x3B80_8081, 0xD54B_0073, 0x03CE_E773, 0xD54B_0073, 0x03CA_E775, 0xBEFE_0308, 0xBF82_019A, 0x7E1A_5D0D, 0xBEAE_037E, 0x7DA4_E882, 0xBF88_0175, 0x7E04_0517, 0xBF82_0124], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1098, to: 0x1138, words: &[0xBF82_FFD2, 0x8103_FF2C, 0x0000_0060, 0xF408_0302, 0xFA00_0A20, 0xF420_00D0, 0x0600_0000, 0xBF8C_C07F, 0x8102_8402, 0x8103_FF03, 0x0000_00BC, 0xF420_0086, 0x0400_0000, 0xF420_00C6, 0x0600_0000, 0xBF8C_C07F, 0x8F02_8502, 0xF40C_0305, 0x0400_0000, 0xBF8C_C07F, 0xF090_0708, 0x0143_7413, 0xBF8C_3F70, 0x5EEA_E975, 0xBF07_8003, 0xBF84_0036, 0x10E8_68FF, 0x3E59_B3D0, 0x56E8_6AFF, 0x3F37_1759, 0x56E8_6CFF, 0x3D93_DD98, 0x0EE8_E803, 0xD507_8074, 0x0002_E8FF, 0x4180_0000, 0xD54B_0071, 0x84D2_E374, 0x5668_E376, 0xBF82_0022], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x11b8, to: 0x11f8, words: &[0xBE82_037E, 0xBF82_FF8D, 0xD54B_0072, 0x84D6_E574, 0x566A_E576, 0xD54B_0073, 0x84DA_E774, 0x566C_E776, 0xBEFE_032E, 0xBF82_00DD, 0x5648_4A0E, 0x7EE8_16F9, 0x0004_0675, 0x7D8A_EA80, 0x0248_E924, 0xBF82_0190], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1258, to: 0x125c, words: &[0xBF82_FE04], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1550, to: 0x1554, words: &[0xBF82_FDA8], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1834, to: 0x1838, words: &[0xBF82_FE6A], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1858, to: 0x185c, words: &[0x7EE2_0325], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1860, to: 0x1864, words: &[0x0002_E371], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1868, to: 0x1874, words: &[0x23CA_E371, 0x7EE4_0325, 0x7EE6_032A], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x1888, to: 0x188c, words: &[0x05CA_E731], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x86a0, to: 0x86a4, words: &[0x0001_E571], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x9814, to: 0x9818, words: &[0x0E72_8371], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x9824, to: 0x9828, words: &[0x05CA_E73A], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x984c, to: 0x9850, words: &[0x0E74_7771], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0x98dc, to: 0x98e0, words: &[0x0002_E2FF], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xb084, to: 0xb088, words: &[0x0486_E551], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xb08c, to: 0xb090, words: &[0x048A_E552], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xb094, to: 0xb098, words: &[0x0482_E549], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xc32c, to: 0xc330, words: &[0x0E92_B571], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xc34c, to: 0xc350, words: &[0x05CA_E74A], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xc35c, to: 0xc360, words: &[0x0E98_9972], every_host: true },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, from: 0xc388, to: 0xc38c, words: &[0x0E94_9771], every_host: true },
    // standard_albedo, the rest (79547b8d831bbcb0)
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, every_host: true, from: 0x12f0, to: 0x12f4, words: &[0xBF82_44B9] },
    Code { len: 75392, fnv: 0x25b7_35ff_0198_41ea, every_host: true, from: 0x125d8, to: 0x12664, words: &[0x812E_FF2C, 0x0000_0060, 0xF408_0402, 0xFA00_0A20, 0xF420_0B90, 0x5C00_0000, 0xBF8C_C07F, 0x812E_FF2E, 0x0000_00B0, 0xF420_0688, 0x5C00_0000, 0x1028_270B, 0x5628_2D0A, 0x5628_3F33, 0x7C02_2880, 0xD501_0014, 0x01A9_E6F2, 0x2C22_1E98, 0x7D84_2282, 0xBF8C_C07F, 0x7E46_021A, 0x0246_4680, 0xD501_0014, 0x01AA_28F2, 0x0822_46F2, 0x1022_2911, 0x1026_2313, 0x102C_2316, 0x103E_231F, 0x5626_4715, 0x562C_4718, 0x563E_4712, 0x0E28_2713, 0xBF07_8208, 0xBF82_BB24] },
    Code { len: 85504, fnv: 0xf45c_13ba_780b_8d00, every_host: true, from: 0xb150, to: 0xb154, words: &[0xBF82_270B] },
    Code { len: 85504, fnv: 0xf45c_13ba_780b_8d00, every_host: true, from: 0x14d80, to: 0x14e00, words: &[0x7C0C_AE80, 0x08B0_A8F2, 0x08B2_48F2, 0x10B4_B158, 0x108C_B359, 0x10B4_B55A, 0x108C_8D46, 0x10B4_B15A, 0x108C_B346, 0xD54B_0047, 0x03CD_E12B, 0x028E_8EF1, 0xD54B_0058, 0x03CA_B547, 0xD54B_0059, 0x03CA_8D47, 0x10B0_B358, 0x10AE_B157, 0x10B2_AB55, 0x06B2_B359, 0x10B2_5759, 0x068E_B2F3, 0x108A_8D5A, 0x06B4_8D5A, 0x56B4_8F45, 0x56B0_B559, 0x10AC_B156, 0x10B2_5756, 0x58AC_AD59, 0xBEAC_ED5A, 0x7E8A_0280, 0xBF82_D8D5] },
    // Glass: the rays of a pane are "near mirror" rays (class 3, bits 30 and 31 of the ray's word) as those of a smooth opaque surface.
    // The title gives all glass class 2, for which a hit gets no highlight of the sun or a lamp: what is metal (the Tidemark's
    // shutters) has no other direct light and was dark. `v_mov_b32 v12, 3`, and the count of rays `v_cmpx_eq_u32 3, v12`.
    // CS_RayPrePass_Alpha (d2b169b82f67ec5b), CS_RayPrePass_Alpha_SSR (edb8e66237fc38e6)
    Code { len: 4608, fnv: 0x9c6d_733c_2894_9004, every_host: true, from: 0xc94, to: 0xc98, words: &[0x7E18_0283] },
    Code { len: 4608, fnv: 0x9c6d_733c_2894_9004, every_host: true, from: 0xdd4, to: 0xdd8, words: &[0x7DA4_1883] },
    Code { len: 6528, fnv: 0x8a1b_3b67_bd5b_1757, every_host: true, from: 0x13d8, to: 0x13dc, words: &[0x7E18_0283] },
    Code { len: 6528, fnv: 0x8a1b_3b67_bd5b_1757, every_host: true, from: 0x1524, to: 0x1528, words: &[0x7DA4_1883] },
    // Street name signs (material `signs`): the plate was shaded as a hole, as the program held the letters' texture, which is
    // 0 off the letters, against the material's limit. The street's shader has no such test. Here it never fails.
    // (`s_mov_b32 s7, 0` and `s_mov_b32 vcc_lo, 0` for the two v_cmp; the first is 8e8696b916e3b141.)
    Code { len: 72448, fnv: 0x52ad_cb6b_deb1_66cb, every_host: true, from: 0x1f8c, to: 0x1f94, words: &[0xBE87_0380, 0xBF80_0000] },
    // A hit's second word: its bits 10 to 16 are ours now, how much of the light around the place does not let in (`crate::dim`). The traces
    // put the number of a window's colour there, `v_and_b32 v27, 0x1fc00, ..`, which nothing reads any more (the rows after these).
    // sr_tracing:CS_RaytraceVBuffer_RayBinning_ShaderBinning_Shared
    Code { len: 34048, fnv: 0x1e77_5929_6a0c_3ea4, every_host: true, from: 0x6c7c, to: 0x6c80, words: &[0] },
    // .._Shared_WithFar
    Code { len: 65216, fnv: 0x4c04_45ee_d773_4714, every_host: true, from: 0xd400, to: 0xd404, words: &[0] },
    // CS_RaytraceVBuffer_ShaderBinning_WithFar
    Code { len: 65472, fnv: 0xb1ff_1c27_7dc8_54c6, every_host: true, from: 0xd4f8, to: 0xd4fc, words: &[0] },
    // CS_RaytraceVBuffer_ShaderBinning
    Code { len: 34240, fnv: 0xb45b_79d0_6f09_7bca, every_host: true, from: 0x6d5c, to: 0x6d60, words: &[0] },
    // .._Mixed_WithFar
    Code { len: 57152, fnv: 0x819b_5549_368a_f520, every_host: true, from: 0xb48c, to: 0xb490, words: &[0] },
    // .._Mixed
    Code { len: 30464, fnv: 0xc46a_e4d2_728f_03c6, every_host: true, from: 0x5e94, to: 0x5e98, words: &[0] },
    // And the street's own light probes on the screen, whose hits the same programs light: nothing is taken off there.
    // CS_ScreenProbes_TraceRays_BVH_Mixed_ShaderBinning
    // CS_ScreenProbes_TraceRays_BVH_Mixed_ShaderBinning_WithFar
    // CS_ScreenProbes_TraceRays_BVH_Shared_ShaderBinning
    // CS_ScreenProbes_TraceRays_BVH_Shared_ShaderBinning_WithFar
    // CS_ScreenProbes_TraceRays_RayBinning_BVH_Mixed_ShaderBinning
    // CS_ScreenProbes_TraceRays_RayBinning_BVH_Mixed_ShaderBinning_WithFar
    // CS_ScreenProbes_TraceRays_RayBinning_BVH_Shared_ShaderBinning_WithFar
    // CS_ScreenProbes_TraceRays_RayBinning_BVH_Shared_ShaderBinning

    // The windows' rooms (`*_interior`): a hit multiplies the light of the room by the colour of the window's lit box, from a table of
    // 64, by the number the trace keeps from the box it went through (bits 10 to 16 of the hit's second word); without a box the
    // room is black. The direct view's programs (PS_DeferredTextured_4dbafe93 and its kind) have the same product without that
    // colour: rooms were orange or brown and dim in reflections, or not lit at all, and white on the street. The colour is 1.0 here.
    // Good and plain programs only: the light probes' (f21e9178) keep it. Checked at 22:30, 13:00, 19:40 and 08:32.
    // standard_2lyr_curved_interior:18a17e12: v17, v16, v15 = 1.0 (v_mov_b32), then s_nop to the end of the block
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x2854, to: 0x28c4, words: &[0x7E22_02F2, 0x7E20_02F2, 0x7E1E_02F2, 0x0FD8_1508, 0x0FDA_9D08, 0x0FDC_1708], every_host: true },
    // standard_2lyr_curved_interior:c5cb017e: v17, v18, v19 = 1.0 (v_mov_b32), then s_nop to the end of the block
    // standard_2lyr_interior:18a17e12: v17, v16, v15 = 1.0 (v_mov_b32), then s_nop to the end of the block
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x2bc8, to: 0x2c34, words: &[0x7E22_02F2, 0x7E20_02F2, 0x7E1E_02F2, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000], every_host: true },
    // standard_2lyr_interior:c5cb017e: v19, v18, v17 = 1.0 (v_mov_b32), then s_nop to the end of the block
    // standard_2lyr_pxm_interior:18a17e12: v17, v16, v15 = 1.0 (v_mov_b32), then s_nop to the end of the block
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x2ba8, to: 0x2c14, words: &[0x7E22_02F2, 0x7E20_02F2, 0x7E1E_02F2, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000, 0xBF80_0000], every_host: true },
    // standard_2lyr_pxm_interior:c5cb017e: v19, v18, v17 = 1.0 (v_mov_b32), then s_nop to the end of the block
    // standard_interior:ae7b7f3c: v40, v42, v39 = 1.0 (v_mov_b32), then s_nop to the end of the block
    // standard_interior:b1139868: v41, v43, v40 = 1.0 (v_mov_b32), then s_nop to the end of the block
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x27d0, to: 0x2838, words: &[0x7E52_02F2, 0x7E56_02F2, 0x7E50_02F2, 0x0FD8_8508, 0x0FDA_1508, 0x0FDC_1708], every_host: true },
    // standard_pxm_interior:ae7b7f3c: v40, v42, v39 = 1.0 (v_mov_b32), then s_nop to the end of the block
    // standard_pxm_interior:b1139868: v41, v43, v40 = 1.0 (v_mov_b32), then s_nop to the end of the block
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x27d8, to: 0x2840, words: &[0x7E52_02F2, 0x7E56_02F2, 0x7E50_02F2, 0x0FD8_8508, 0x0FDA_1508, 0x0FDC_1708], every_host: true },
    // Rooms behind windows. The title sets the eye behind the pane by the line from the camera to the hit, which in the picture is the look; a
    // ray that comes by way of a mirror looks another way, and the room stood beside its place. Now by the ray itself: t * d, in v236-v238
    // (made in the rows of colour 1.0 above where there is no room of its own).
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x2c38, to: 0x2c3c, words: &[0x0880_33EC], every_host: true }, // was 0x0880_3305
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x2c44, to: 0x2c48, words: &[0x0882_2BEE], every_host: true }, // was 0x0882_2B07
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x2c90, to: 0x2c94, words: &[0x0826_27ED], every_host: true }, // was 0x0826_2706
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x30b4, to: 0x30b8, words: &[0x7E3E_030A], every_host: true }, // was 0x0E3E_5105
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x30d4, to: 0x30d8, words: &[0x7E44_030B], every_host: true }, // was 0x0E44_5107
    Code { len: 101248, fnv: 0x2dd7_54c0_8715_4a8d, from: 0x30d8, to: 0x30dc, words: &[0x7E50_034E], every_host: true }, // was 0x0E50_5106
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x3008, to: 0x300c, words: &[0x0FDC_1708], every_host: true }, // was 0x0E5E_0F07
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x3024, to: 0x3028, words: &[0x0FD8_1508], every_host: true }, // was 0x565E_0B05
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x3040, to: 0x3044, words: &[0x0FDA_9D08], every_host: true }, // was 0x565E_0D06
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x3080, to: 0x3084, words: &[0x7E3C_030A], every_host: true }, // was 0x0E3C_5F05
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x30ac, to: 0x30b0, words: &[0x7E3E_030B], every_host: true }, // was 0x0E3E_5F07
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x30dc, to: 0x30e0, words: &[0x7E42_034E], every_host: true }, // was 0x0E42_5F06
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x33dc, to: 0x33e0, words: &[0x7EAE_03ED], every_host: true }, // was 0x7EAE_0306
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x3420, to: 0x3424, words: &[0x7E9E_03EE], every_host: true }, // was 0x7E9E_0307
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x342c, to: 0x3430, words: &[0x7E5A_03EC], every_host: true }, // was 0x7E5A_0305
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x351c, to: 0x3520, words: &[0x069F_DDEE], every_host: true }, // was 0x069E_0F07
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x352c, to: 0x3530, words: &[0x065B_D9EC], every_host: true }, // was 0x065A_0B05
    Code { len: 102464, fnv: 0x40b2_1ca0_a474_37fb, from: 0x353c, to: 0x3540, words: &[0x06AF_DBED], every_host: true }, // was 0x06AE_0D06
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x2ff8, to: 0x2ffc, words: &[0x0FDC_1708], every_host: true }, // was 0x0E3C_0F07
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x3010, to: 0x3014, words: &[0x0FD8_1508], every_host: true }, // was 0x563C_0B05
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x3028, to: 0x302c, words: &[0x0FDA_9D08], every_host: true }, // was 0x563C_0D06
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x308c, to: 0x3090, words: &[0x7E3C_030A], every_host: true }, // was 0x0E3C_7505
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x30c8, to: 0x30cc, words: &[0x7E3E_030B], every_host: true }, // was 0x0E3E_7507
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x3118, to: 0x311c, words: &[0x7E42_034E], every_host: true }, // was 0x0E42_7506
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x33ac, to: 0x33b0, words: &[0x7EAE_03ED], every_host: true }, // was 0x7EAE_0306
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x33f0, to: 0x33f4, words: &[0x7E9E_03EE], every_host: true }, // was 0x7E9E_0307
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x33fc, to: 0x3400, words: &[0x7E5A_03EC], every_host: true }, // was 0x7E5A_0305
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x34ec, to: 0x34f0, words: &[0x069F_DDEE], every_host: true }, // was 0x069E_0F07
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x34fc, to: 0x3500, words: &[0x065B_D9EC], every_host: true }, // was 0x065A_0B05
    Code { len: 102400, fnv: 0x5b0e_b26d_f1f6_dd60, from: 0x350c, to: 0x3510, words: &[0x06AF_DBED], every_host: true }, // was 0x06AE_0D06
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x30d8, to: 0x30dc, words: &[0x7EBA_030B], every_host: true }, // was 0x0EBA_C107
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x30e4, to: 0x30e8, words: &[0x7EBC_030A], every_host: true }, // was 0x0EBC_C106
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x30e8, to: 0x30ec, words: &[0x7EBE_0342], every_host: true }, // was 0x0EBE_C105
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x31dc, to: 0x31e0, words: &[0x0AD3_DA44], every_host: true }, // was 0x7ED2_0317
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x31f0, to: 0x31f4, words: &[0x0AD5_DC45], every_host: true }, // was 0x7ED4_0318
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x31f4, to: 0x31f8, words: &[0x0ADF_D846], every_host: true }, // was 0x7EDE_0316
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x32b8, to: 0x32c0, words: &[0xD54B_0069, 0x8111_E9ED], every_host: true }, // was 0xD54B_0069, 0x8111_E906
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x32c0, to: 0x32c8, words: &[0xD54B_006A, 0x8115_E9EE], every_host: true }, // was 0xD54B_006A, 0x8115_E907
    Code { len: 98304, fnv: 0xf16a_f187_30c0_ca72, from: 0x32c8, to: 0x32d0, words: &[0xD54B_006F, 0x8119_E9EC], every_host: true }, // was 0xD54B_006F, 0x8119_E905
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x30d0, to: 0x30d4, words: &[0x7EBA_030B], every_host: true }, // was 0x0EBA_BF07
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x30dc, to: 0x30e0, words: &[0x7EBC_030A], every_host: true }, // was 0x0EBC_BF06
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x30e0, to: 0x30e4, words: &[0x7EBE_0342], every_host: true }, // was 0x0EBE_BF05
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x31d0, to: 0x31d4, words: &[0x0AD3_DA44], every_host: true }, // was 0x7ED2_0317
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x31e4, to: 0x31e8, words: &[0x0AD5_DC45], every_host: true }, // was 0x7ED4_0318
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x31e8, to: 0x31ec, words: &[0x0ADF_D846], every_host: true }, // was 0x7EDE_0316
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x32a8, to: 0x32b0, words: &[0xD54B_0069, 0x8111_E9ED], every_host: true }, // was 0xD54B_0069, 0x8111_E906
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x32b0, to: 0x32b8, words: &[0xD54B_006A, 0x8115_E9EE], every_host: true }, // was 0xD54B_006A, 0x8115_E907
    Code { len: 99072, fnv: 0xc019_0c64_5248_7d3a, from: 0x32b8, to: 0x32c0, words: &[0xD54B_006F, 0x8119_E9EC], every_host: true }, // was 0xD54B_006F, 0x8119_E905
    // Leaves mirror .017 straight on, not .04: what CS_2GBufFixupAndClearTemp (root constant 0x3C8B4396) gives every plant on the street, F90 49.5 times that.
    // trees_standard_wind and trees_standard_vehicle_clip_wind, the good programs only: the plain ones shade the street's own screen probes (`grass_f0.rs` has the grass)
    Code { len: 85440, fnv: 0xbb74_e129_e71b_9677, every_host: true, from: 0x2474, to: 0x2478, words: &[0x3C8B_4396] },
    Code { len: 85440, fnv: 0xbb74_e129_e71b_9677, every_host: true, from: 0x2480, to: 0x2484, words: &[0x3F57_6C8B] },
    Code { len: 86144, fnv: 0xac93_e246_7bf8_b3df, every_host: true, from: 0x2474, to: 0x2478, words: &[0x3C8B_4396] },
    Code { len: 86144, fnv: 0xac93_e246_7bf8_b3df, every_host: true, from: 0x2480, to: 0x2484, words: &[0x3F57_6C8B] },
    // Signs with light of their own read their pictures at the level of the title's rule (its own angle, at the block's +0x30: rtultra/sharp.rs) and without its cap
    // of (levels - 5), which left small pictures at the finest: neon tubes were 1.3 to 1.5 times too bright. standard_emissive_layer and _dirt, the good programs only.
    Code { len: 83840, fnv: 0x1be6_7631_30a1_b66e, every_host: true, from: 0x1fd8, to: 0x1fdc, words: &[0xFA00_0030] }, // was 0xFA00_0010
    Code { len: 83840, fnv: 0x1be6_7631_30a1_b66e, every_host: true, from: 0x2010, to: 0x2014, words: &[0x7E36_031B] }, // was v_min_f32 v27, v27, v40
    Code { len: 85056, fnv: 0xc942_5650_a8f4_c654, every_host: true, from: 0x20c0, to: 0x20c4, words: &[0xFA00_0030] }, // was 0xFA00_0010
    Code { len: 85056, fnv: 0xc942_5650_a8f4_c654, every_host: true, from: 0x20f8, to: 0x20fc, words: &[0x7E36_031B] }, // was v_min_f32 v27, v27, v36
];
const RECORD_ROWS: usize = {
    let (mut n, mut i) = (0, 0);
    while i < RECORD_BITS.len() {
        n += RECORD_BITS[i].2.len();
        i += 1;
    }
    n
};
// (By another name: `tests/sun_rate.rs` reads the rows above from this text.)
type Row = Code;
const NONE: Row = Row { len: 0, fnv: 0, from: 0, to: 0, words: &[], every_host: true };
const ALL: [Code; ROWS.len() + RECORD_ROWS] = {
    let mut all = [NONE; ROWS.len() + RECORD_ROWS];
    let mut n = 0;
    while n < ROWS.len() {
        let Row { len, fnv, from, to, words, every_host } = ROWS[n];
        all[n] = Row { len, fnv, from, to, words, every_host };
        n += 1;
    }
    let mut i = 0;
    while i < RECORD_BITS.len() {
        let (len, fnv, at) = RECORD_BITS[i];
        let mut k = 0;
        while k < at.len() {
            all[n] = Row { len, fnv, from: at[k].0, to: at[k].0 + 4, words: std::slice::from_ref(&at[k].1), every_host: true };
            (n, k) = (n + 1, k + 1);
        }
        i += 1;
    }
    all
};
&ALL
}
