//! (local) The width of grass in ray-traced reflections. The street makes a blade of most kinds shorter and leaves its width (its mesh program
//! df4b2c7798c14c90; the switch is in the record of its batch: list t10, 0x390 bytes each, +0x7c). The title's own code for rays (0x3268480)
//! scales all three axes, so tufts were half as wide in reflections and the ground showed between them. Read in build 1.0.2.1 (b99f876b).
//!
//! The record is a copy of what the batch's draw handler holds from when it was made (0xabfeb0: bit 0 of the kind's definition, +0xd0): one object
//! for each of the handler's parts, that for grass of type 0x10, with the record from its +0x20 on. Read there at the time a blade is put in.
//! What has no such object (ground cover of `standard_batch`) is scaled evenly, as on the street.
//!
//! The normal of such a blade needs the hit program's help: `grass_normal.rs` in `larp-shader`.

/// `vbroadcastss xmm0, xmm10`: a blade's scale, for all three axes of its matrix.
const SCALE: (usize, [u8; 5]) = (0x0326_8B0B, [0xc4, 0xc2, 0x79, 0x18, 0xc2]);
/// `vmulss xmm6, xmm10, xmm1; vsqrtss xmm1, xmm0, xmm0`: its size for the title's test (radius times scale), and its distance.
const SIZE: (usize, [u8; 8]) = (0x0326_8826, [0xc5, 0xaa, 0x59, 0xf1, 0xc5, 0xfa, 0x51, 0xc8]);

/// Whether [`SIZE`] is taken too. It lets nearly twice as many blades in, small ones, for a hundredth more of the lawn's hits (measured at
/// one lawn, 2026-12-24), and they take room in the lists from other things.
const SMALL_ONES: bool = false;

unsafe extern "C" {
    fn larp_grass_scale();
    fn larp_grass_size();
}

// rbx: the batch's draw handler: +0x18 how many objects, +0x20 their list. An object: +0x10 its type, +0x9c the switch, +0xa0 and +0xa4 the
// model's lowest and highest point. rax and rcx are free at both places.
//
// larp_grass_scale: xmm3 is the matrix's up axis, not scaled yet; the title multiplies all three axes with the xmm0 it gets.
// larp_grass_size: xmm1 the model's radius, xmm0 the distance squared, xmm9 0; the call behind it leaves nothing of xmm0 to xmm5.
// The radius of the blade as it is put in: r^2 - h^2 + (s h)^2, h half the model's height. A blade of no height stays out as before.
std::arch::global_asm!(
    "
    .p2align 4
larp_grass_find:
    mov eax, dword ptr [rbx + 0x18]
    cmp eax, 8
    ja 3f
    cmp qword ptr [rbx + 0x20], 0
    je 3f
2:
    dec eax
    js 3f
    mov rcx, qword ptr [rbx + 0x20]
    mov rcx, qword ptr [rcx + rax*8]
    test rcx, rcx
    je 2b
    cmp dword ptr [rcx + 0x10], 0x10
    jne 2b
    cmp dword ptr [rcx + 0x9c], 0
    je 3f
    ret
3:
    xor ecx, ecx
    ret

    .globl larp_grass_scale
    .p2align 4
larp_grass_scale:
    vbroadcastss xmm0, xmm10
    call larp_grass_find
    test rcx, rcx
    je 2f
    vmulps xmm3, xmm3, xmm0
    vbroadcastss xmm0, dword ptr [rip + 4f]
2:
    ret

    .globl larp_grass_size
    .p2align 4
larp_grass_size:
    vmulss xmm6, xmm10, xmm1
    vucomiss xmm10, xmm9
    jbe 2f
    call larp_grass_find
    test rcx, rcx
    je 2f
    vmovss xmm2, dword ptr [rcx + 0xa4]
    vsubss xmm2, xmm2, dword ptr [rcx + 0xa0]
    vmulss xmm2, xmm2, dword ptr [rip + 5f]
    vmulss xmm3, xmm2, xmm2
    vmulss xmm2, xmm2, xmm10
    vmulss xmm2, xmm2, xmm2
    vfmadd231ss xmm2, xmm1, xmm1
    vsubss xmm2, xmm2, xmm3
    vmaxss xmm2, xmm2, xmm9
    vsqrtss xmm6, xmm2, xmm2
2:
    vsqrtss xmm1, xmm0, xmm0
    ret
    .p2align 2
4:
    .long 0x3f800000
5:
    .long 0x3f000000
    "
);

/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    let places: [(usize, &[u8], unsafe extern "C" fn(), &str); 2] = [(SCALE.0, &SCALE.1, larp_grass_scale, "too narrow"), (SIZE.0, &SIZE.1, larp_grass_size, "missing where it is small")];
    for (rva, old, to, without) in places.into_iter().take(if SMALL_ONES { 2 } else { 1 }) {
        // `mov rax, ..; jmp rax` (a stub has 48 bytes at most)
        let mut stub = [0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
        stub[2..10].copy_from_slice(&(to as usize as u64).to_le_bytes());
        // SAFETY: whole instructions entered at their first only; the routine leaves all that the code behind it reads.
        if let Err(e) = unsafe { larp_loader::call_stub(base + rva, old, &stub) } {
            tracing::warn!("reflections: grass is {without} there: title+{rva:#x}: {e}");
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An object of a handler: type, switch, lowest, highest.
    fn object(kind: u32, on: u32, low: f32, high: f32) -> Box<[u32; 0xfc]> {
        let mut o = Box::new([0u32; 0xfc]);
        (o[4], o[0x27], o[0x28], o[0x29]) = (kind, on, low.to_bits(), high.to_bits());
        o
    }

    /// The title's registers around a routine: xmm0, xmm1, xmm3, xmm6 after it, of xmm0, xmm1, xmm3 and xmm10 before.
    fn call(f: unsafe extern "C" fn(), objects: &[*const u32], listed: bool, before: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
        let mut handler = [0u64; 8];
        handler[3] = objects.len() as u64 | 0xdead_0000_0000_0000;
        handler[4] = if listed { objects.as_ptr() as u64 } else { 0 };
        let mut io = [before[0], before[1], before[2], before[3]];
        let (mut rdx, mut r8) = (0x1111u64, 0x2222u64);
        // SAFETY: the routines read the handler and its objects and touch rax, rcx, xmm0 to xmm3 and xmm6.
        unsafe {
            std::arch::asm!(
                "push rbx", "mov rbx, rsi",
                "vmovups xmm0, [rdi]", "vmovups xmm1, [rdi + 16]", "vmovups xmm3, [rdi + 32]", "vmovups xmm10, [rdi + 48]", "vxorps xmm9, xmm9, xmm9", "vxorps xmm6, xmm6, xmm6",
                "call r9",
                "vmovups [rdi], xmm0", "vmovups [rdi + 16], xmm1", "vmovups [rdi + 32], xmm3", "vmovups [rdi + 48], xmm6",
                "pop rbx",
                in("rsi") handler.as_ptr(), in("rdi") io.as_mut_ptr(), in("r9") f, inout("rdx") rdx, inout("r8") r8, out("rax") _, out("rcx") _,
                out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _, out("xmm6") _, out("xmm9") _, out("xmm10") _,
            );
        }
        assert_eq!((rdx, r8), (0x1111, 0x2222));
        io
    }

    /// What handlers there are, and whether the height alone is scaled.
    fn handlers() -> Vec<(Vec<Option<Box<[u32; 0xfc]>>>, bool, bool)> {
        let grass = |on| Some(object(0x10, on, -0.1, 0.7));
        let other = || Some(object(7, u32::MAX, -0.1, 0.7));
        vec![
            (vec![], true, false),
            (vec![], false, false),
            (vec![other(), grass(u32::MAX)], true, true),
            (vec![other(), grass(0)], true, false),
            (vec![grass(u32::MAX), other()], true, true),
            (vec![grass(1)], true, true),
            (vec![other()], true, false),
            (vec![other(), other()], true, false),
            (vec![None, None], true, false),
            (vec![None, grass(u32::MAX)], true, true),
            (vec![grass(u32::MAX), None], true, true),
            (vec![other(), grass(u32::MAX)], false, false),
            ((0..9).map(|_| grass(u32::MAX)).collect(), true, false),
        ]
    }

    #[test]
    fn only_the_height_is_scaled_where_the_record_says_so() {
        for (i, (objects, listed, on)) in handlers().into_iter().enumerate() {
            let list: Vec<*const u32> = objects.iter().map(|o| o.as_ref().map_or(std::ptr::null(), |o| o.as_ptr())).collect();
            let up = [0.1f32, -0.2, 0.95, 0.0];
            let [wide, _, high, _] = call(larp_grass_scale, &list, listed, [[7.0; 4], [2.0; 4], up, [0.3, 9.0, 9.0, 9.0]]);
            // As the title goes on: the two axes times xmm0, the up axis times it.
            assert_eq!(wide, [if on { 1.0 } else { 0.3 }; 4], "{i}");
            for k in 0..4 {
                assert_eq!(high[k] * wide[k], up[k] * 0.3, "{i}");
            }
        }
    }

    #[test]
    fn the_size_is_that_of_what_is_put_in() {
        // half of 0.6 by 0.5 by 0.8
        let r = (0.3f32 * 0.3 + 0.25 * 0.25 + 0.4 * 0.4).sqrt();
        for (i, (objects, listed, on)) in handlers().into_iter().enumerate() {
            let list: Vec<*const u32> = objects.iter().map(|o| o.as_ref().map_or(std::ptr::null(), |o| o.as_ptr())).collect();
            for s in [0.0f32, 0.12, 0.3, 1.0, 1.4] {
                let [_, distance, _, size] = call(larp_grass_size, &list, listed, [[144.0, 0.0, 0.0, 0.0], [r; 4], [5.0; 4], [s, 0.0, 0.0, 0.0]]);
                let want = if on && s > 0.0 { (0.3f32 * 0.3 + 0.25 * 0.25 + 0.16 * s * s).sqrt() } else { r * s };
                assert!((size[0] - want).abs() < 1e-6 && distance[0] == 12.0, "{i} {s}: {} {want}", size[0]);
            }
        }
    }
}
