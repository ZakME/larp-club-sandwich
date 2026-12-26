//! (local) What the reflections have to know of a sheet of paint besides its scale ([`super::opacity`]). Read in build 1.0.2.1 (b99f876b).
//!
//! With two layers: the upper colour's picture, the mask's and how sharp the edge between both is. With one: that its material
//! has a tint. The shaders' side, and what the street does, is in `larp-shader`'s `paint_layers.rs` and `paint_tint.rs`.
//!
//! The words go into a part's record at +0x3c and +0x5c. The title writes the first with 0 for paint (a colour of the thing itself, which
//! it has not) before the place of [`super::opacity`], and the second for people only, behind it.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

use super::materials::{Materials, PLACE};

/// Words of a record.
const UPPER: usize = 0x3C / 4;
const MASK: usize = 0x5C / 4;
/// In a material's list of pictures: the upper colour and the mask. (The lower colour, 2, the record has at +0x34.)
const PICTURES: [usize; 2] = [7, 11];

/// `larp-shader`'s `paint_layers.rs`: the upper one by the first place on the texture, or the lower one by the second and the upper
/// by the first; the words are there.
const FIRST: u32 = 1 << 20;
const LOWER_IS_SECOND: u32 = 1 << 21;
const THERE: u32 = 1 << 31;
/// `larp-shader`'s `paint_tint.rs`.
const TINT: u32 = 0x544E_4954;

/// The materials with two layers, by name, and where among their numbers are: the upper colour's place on the texture (1 or 2), the
/// lower one's, the mask's; whether the mask is turned round; what each of its channels counts; how sharp; the thing's own share, the
/// most, what is added; not 0: not times the lower one's alpha; not 0: the other way to mix.
const LAYERS: [(u32, [u16; 11]); 9] = [
    (0x0B3C_A885, [0x14, 0x48, 0x74, 0x78, 0x80, 0x90, 0x94, 0x98, 0x9C, 0x120, 0x124]), // standard_2lyr_retroreflection_decal_blend
    (0x274D_56CE, [0x14, 0x44, 0x68, 0x6C, 0x70, 0x80, 0x84, 0x88, 0x8C, 0xF4, 0xF8]),   // standard_2lyr_decal
    (0xB637_D50D, [0x14, 0x44, 0x68, 0x6C, 0x70, 0x80, 0x84, 0x88, 0x8C, 0xF4, 0xF8]),   // _ground
    (0x4431_C5C3, [0x14, 0x44, 0x68, 0x6C, 0x70, 0x80, 0x84, 0x88, 0x8C, 0x114, 0x118]), // standard_2lyr_decal_blend
    (0x42C6_4B5E, [0x14, 0x44, 0x68, 0x6C, 0x70, 0x80, 0x84, 0x88, 0x8C, 0x114, 0x118]), // _ground
    (0x3A6B_37E3, [0x14, 0x4C, 0x78, 0x7C, 0x80, 0x90, 0x94, 0x98, 0x9C, 0x128, 0x12C]), // standard_2lyr_pxm_decal
    (0x4F0B_809B, [0x14, 0x4C, 0x78, 0x7C, 0x80, 0x90, 0x94, 0x98, 0x9C, 0x128, 0x12C]), // _ground
    (0x1FE8_5521, [0x14, 0x50, 0x80, 0x84, 0x90, 0xA0, 0xA4, 0xA8, 0xAC, 0x134, 0x138]), // standard_2lyr_retroreflection_pxm_decal
    (0x990E_2A3C, [0x30, 0x60, 0x84, 0x88, 0x90, 0xA0, 0xA4, 0xA8, 0xAC, 0xFC, 0x100]),  // prop_batch_standard_2lyr_decal
];
/// With one layer and the tint's numbers at 0x90 (`PS_DeferredTextured_c5fd36bb` of each was read, but of the last).
const TINTED: [u32; 8] = [
    0xE0B4_C573, // standard_decal
    0x5EE4_53CC, // _ground
    0xF21C_BE87, // _grass
    0xD41D_DCC3, // standard_decal_blend
    0xEC8E_6107, // _ground
    0xACCA_CEC6, // _no_ss_write
    0xCB0A_D158, // _secmo
    0xF999_79E3, // standard_decal_secmo
];

/// By row of the title's table of materials: which of [`LAYERS`], from 1; [`IS_TINTED`]; 0 for the rest.
const ROWS: usize = 2048;
const IS_TINTED: u8 = 0xFF;
static KINDS: [AtomicU8; ROWS] = [const { AtomicU8::new(0) }; ROWS];

/// Behind the title's making of the table of materials; before any part is made.
pub(super) fn table_made(m: &Materials) {
    let layers = LAYERS.iter().zip(1..).map(|(l, kind)| (l.0, kind));
    let kinds = layers.chain(TINTED.map(|hash| (hash, IS_TINTED)));
    let n = kinds.filter(|&(hash, kind)| m.number(hash).and_then(|row| KINDS.get(row)).map(|at| at.store(kind, Relaxed)).is_some()).count();
    tracing::info!("reflections: {n} kinds of paint have both layers or their tint");
}

/// The words for a material of `kind` (from 1) with these numbers and pictures; none where the shaders cannot do as the street does.
fn layers(kind: u8, number: impl Fn(u16) -> f32, picture: impl Fn(usize) -> u32) -> Option<[u32; 2]> {
    let [upper, lower, mask, turned, weights, sharp, own, most, added, not_times, other] = LAYERS.get(usize::from(kind) - 1)?.1;
    let is = |at: u16, what: f32| number(at) == what;
    // the mask is the third channel, by the first place on the texture, nothing is added, and it is mixed the usual way
    let plain = is(mask, 1.0) && is(turned, 0.0) && [0.0, 0.0, 1.0, 0.0].iter().zip(0..).all(|(&w, k)| is(weights + 4 * k, w));
    let whole = !is(own, 1.0) && is(most, 1.0) && is(added, 0.0) && is(not_times, 0.0) && is(other, 0.0);
    let second = !is(lower, 1.0);
    let sharp = number(sharp);
    let [a, m] = PICTURES.map(picture);
    if !(plain && whole && (is(upper, 1.0) || !second) && (0.0..=1.0).contains(&sharp) && a >> 20 == 0 && m >> 20 == 0) {
        return None;
    }
    let place = match (second, is(upper, 1.0)) {
        (true, _) => LOWER_IS_SECOND,
        (false, true) => FIRST,
        (false, false) => 0,
    };
    Some([a | place | THERE, m | ((sharp * 4095.0 + 0.5) as u32) << 20])
}

/// Writes both words into `record`, for the material there.
///
/// # Safety
/// The title's own: a record it is filling, and the material of its part.
unsafe extern "C" fn write(record: *mut u32, material: *const [usize; 7]) {
    // SAFETY: by contract; the title reads the same places of both right after.
    unsafe {
        let [effect, .., blocks] = *material;
        if effect == 0 {
            return;
        }
        let row = usize::from(((effect + PLACE) as *const u16).read());
        let kind = KINDS.get(row).map_or(0, |k| k.load(Relaxed));
        if kind == 0 || kind == IS_TINTED || blocks == 0 {
            // (a place in the table is used again, so the word goes away where it does not belong; people's comes behind this)
            record.add(MASK).write(if kind == IS_TINTED { TINT } else { 0 });
            return;
        }
        let [numbers, _, pictures] = *(blocks as *const [usize; 3]);
        if numbers == 0 || pictures == 0 {
            return;
        }
        let words = layers(kind, |at| ((numbers + usize::from(at)) as *const f32).read(), |k| (pictures as *const u32).add(k).read());
        if let Some([upper, mask]) = words {
            record.add(MASK).write(mask);
            record.add(UPPER).write(upper);
        }
    }
}

/// What the title jumps to in place of [`super::opacity::limit`]: that, and [`write`] with the record in rsi and the material in r13. All
/// registers but xmm0 stay as they are, the upper halves too.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn limit() {
    core::arch::naked_asm!(
        "call {limit}",
        "push rbp",
        "mov rbp, rsp",
        "push rax",
        "push rcx",
        "push rdx",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "sub rsp, 0x100",
        "and rsp, -32",
        "vmovaps [rsp + 0x20], ymm0",
        "vmovaps [rsp + 0x40], ymm1",
        "vmovaps [rsp + 0x60], ymm2",
        "vmovaps [rsp + 0x80], ymm3",
        "vmovaps [rsp + 0xA0], ymm4",
        "vmovaps [rsp + 0xC0], ymm5",
        "mov rcx, rsi",
        "mov rdx, r13",
        "cld",
        "call {write}",
        "vmovaps ymm0, [rsp + 0x20]",
        "vmovaps ymm1, [rsp + 0x40]",
        "vmovaps ymm2, [rsp + 0x60]",
        "vmovaps ymm3, [rsp + 0x80]",
        "vmovaps ymm4, [rsp + 0xA0]",
        "vmovaps ymm5, [rsp + 0xC0]",
        "lea rsp, [rbp - 0x38]",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "pop rbp",
        "ret",
        limit = sym super::opacity::limit,
        write = sym write,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a record of 29 words has after [`limit`], for a material of `row` with these numbers.
    fn of(row: u16, numbers: &[f32; 128]) -> [u32; 29] {
        let mut effect = vec![0u8; 0xD18];
        effect[PLACE..PLACE + 2].copy_from_slice(&row.to_le_bytes());
        let pictures: [u32; 14] = std::array::from_fn(|k| 0x1_0000 + k as u32);
        let blocks = [numbers.as_ptr() as usize, 0, pictures.as_ptr() as usize];
        let material = [effect.as_ptr() as usize, 0, 0, 0, 0, 0, blocks.as_ptr() as usize];
        let mut record = [7u32; 29];
        record[UPPER] = 0;
        let marks: [u64; 6] = std::array::from_fn(|k| 0x1111 * (k as u64 + 1));
        let mut kept = [0u64; 6];
        // SAFETY: the material and the record have all that is touched; rsi, r13 and the stack are given back.
        unsafe {
            core::arch::asm!(
                "push rsi", "push r13", "mov rsi, {r}", "mov r13, {m}", "mov rax, [{i}]", "mov rcx, [{i} + 8]", "mov r8, [{i} + 16]", "mov r11, [{i} + 24]",
                "vbroadcastsd ymm1, [{i} + 32]", "vbroadcastsd ymm5, [{i} + 40]", "call {f}", "mov [{o}], rax", "mov [{o} + 8], rcx", "mov [{o} + 16], r8",
                "mov [{o} + 24], r11", "vextractf128 xmm1, ymm1, 1", "vmovq [{o} + 32], xmm1", "vextractf128 xmm5, ymm5, 1", "vmovq [{o} + 40], xmm5", "pop r13", "pop rsi",
                r = in(reg) record.as_mut_ptr(), m = in(reg) material.as_ptr(), i = in(reg) marks.as_ptr(), o = in(reg) kept.as_mut_ptr(), f = sym limit,
                out("rax") _, out("rcx") _, out("rdx") _, out("r8") _, out("r9") _, out("r10") _, out("r11") _, out("xmm0") _, out("xmm1") _, out("xmm2") _,
                out("xmm3") _, out("xmm4") _, out("xmm5") _);
        }
        assert_eq!(kept, marks);
        assert!((0..29).filter(|k| ![UPPER, MASK].contains(k)).all(|k| record[k] == 7));
        record
    }

    #[test]
    fn both_words() {
        // (rows that no other test has)
        KINDS[1005].store(1, Relaxed);
        KINDS[1006].store(IS_TINTED, Relaxed);
        let mut n = [0f32; 128];
        for (at, x) in [(0x14, 2.0), (0x48, 1.0), (0x74, 1.0), (0x88, 1.0), (0x90, 0.36), (0x98, 1.0)] {
            n[at / 4] = x;
        }
        let words = |n: &[f32; 128]| of(1005, n);
        let r = words(&n);
        assert_eq!((r[UPPER], r[MASK]), (THERE | 0x1_0007, 1474 << 20 | 0x1_000B));
        n[0x14 / 4] = 1.0;
        assert_eq!(words(&n)[UPPER], THERE | FIRST | 0x1_0007);
        n[0x48 / 4] = 2.0;
        assert_eq!(words(&n)[UPPER], THERE | LOWER_IS_SECOND | 0x1_0007);
        // Both by the second place, another channel, a share of its own, mixed another way: as before.
        for (at, x) in [(0x14, 2.0), (0x80, 1.0), (0x98, 0.5), (0x74, 2.0), (0x120, 1.0), (0x124, 1.0)] {
            let mut n = n;
            n[at / 4] = x;
            let r = words(&n);
            assert_eq!((r[UPPER], r[MASK]), (0, 7));
        }
        assert_eq!(of(1006, &n)[MASK], TINT);
        assert_eq!((of(1007, &n)[MASK], of(0xFFFF, &n)[MASK]), (0, 0));
    }
}
