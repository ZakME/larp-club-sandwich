//! (local) Second reflections at night (`larp_gpu::mirror`, `mirror 1` in the live controls). Read in build 1.0.2.1
//! (b99f876b).
//!
//! What a smooth thing seen in a mirror mirrors itself is traced in the sun ray pass of the reflections, which we replace.
//! The title runs that pass while the sun is out only: a number of its light, 1 by day and -1 at night, has to be above 0
//! where the pass' things are made ready ([`GATES`], the first) and where it is dispatched. Both now read the larger of the
//! title's number and one of ours. Ours is below any the title has while second reflections are off, so both decide as
//! before then, and 1 while they are on. The pass is told whether the sun is out and leaves the sun alone if not.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::{read, write};

/// The title's number.
const SUN_OUT: usize = 0x0ab4_a470;
/// `vmovss xmm0, [rip + the number]`, before a compare with 0.
const GATES: [(usize, [u8; 8]); 2] = [
    (0x00a5_2e21, [0xc5, 0xfa, 0x10, 0x05, 0x47, 0x76, 0x0f, 0x0a]),
    (0x0359_9079, [0xc5, 0xfa, 0x10, 0x05, 0xef, 0x13, 0x5b, 0x07]),
];
const NEVER: f32 = f32::MIN;
/// Where the camera is in the world, three floats.
const CAMERA: usize = 0x0840_d8d0;

/// Our number's address; 0 while the title decides alone.
static OURS: AtomicUsize = AtomicUsize::new(0);

/// # Safety
/// `base` is the title's image, not running yet.
pub(super) unsafe fn install(base: usize) {
    if super::fixes::left_stock("mirror") {
        return;
    }
    // SAFETY: by contract.
    match unsafe { gates(base) } {
        Ok(at) => OURS.store(at, Relaxed),
        Err(e) => tracing::warn!("second reflections: none at night: {e}"),
    }
}

/// # Safety
/// As [`install`].
unsafe fn gates(base: usize) -> Result<usize, String> {
    for (rva, old) in GATES {
        // SAFETY: the title's code, by contract.
        if unsafe { read::<[u8; 8]>(base, rva) } != old {
            return Err(format!("title+{rva:#x} is another instruction"));
        }
    }
    let ours = larp_loader::near_data(base + GATES[0].0, 4).map_err(|e| e.to_string())?;
    // SAFETY: four bytes of ours; then one whole instruction each, whose register the stub loads and no other it changes.
    unsafe {
        (ours as *mut f32).write_volatile(NEVER);
        for (rva, old) in GATES {
            larp_loader::call_stub(base + rva, &old, &larger(base + SUN_OUT, ours)).map_err(|e| format!("title+{rva:#x}: {e}"))?;
        }
    }
    Ok(ours)
}

/// `xmm0` = the larger of the numbers at `title` and `ours`.
fn larger(title: usize, ours: usize) -> Vec<u8> {
    let mut c = vec![0x50]; // push rax
    c.extend([0x48, 0xb8]); // mov rax, title
    c.extend((title as u64).to_le_bytes());
    c.extend([0xc5, 0xfa, 0x10, 0x00]); // vmovss xmm0, [rax]
    c.extend([0x48, 0xb8]); // mov rax, ours
    c.extend((ours as u64).to_le_bytes());
    c.extend([0xc5, 0xfa, 0x5f, 0x00]); // vmaxss xmm0, xmm0, [rax]
    c.extend([0x58, 0xc3]); // pop rax; ret
    c
}

/// Once a frame.
///
/// # Safety
/// `base` is the title's image.
pub(super) unsafe fn frame(base: usize) {
    // SAFETY: by contract; three floats of the title's.
    larp_gpu::mirror::set_camera(unsafe { read::<[f32; 3]>(base, CAMERA) });
    let ours = OURS.load(Relaxed);
    if ours == 0 {
        return;
    }
    // SAFETY: by contract; our own number, which the title only reads.
    unsafe {
        larp_gpu::mirror::set_sun(read::<f32>(base, SUN_OUT) > 0.0);
        write(ours, 0, if larp_gpu::mirror::wanted() { 1.0 } else { NEVER });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_gates_read_the_one_number() {
        for (rva, code) in GATES {
            let to = i32::from_le_bytes(code[4..].try_into().unwrap());
            assert_eq!((rva + 8).wrapping_add_signed(to as isize), SUN_OUT);
        }
    }

    /// The stub run as code: the larger of the two, by day, at night, on and off.
    #[test]
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn the_stub_gives_the_larger_and_the_titles_own_while_off() {
        use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
        let (mut title, mut ours) = (0f32, 0f32);
        let code = larger(&raw mut title as usize, &raw mut ours as usize);
        let page = larp_loader::near_data(larger as *const () as usize, code.len()).unwrap();
        // SAFETY: our own bytes in a page made for code and data; the stub reads two live numbers.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
            let mut before = 0;
            assert_ne!(VirtualProtect(page as *const _, code.len(), PAGE_EXECUTE_READWRITE, &mut before), 0);
            let run: extern "win64" fn() -> f32 = std::mem::transmute(page);
            for (t, o, want) in [(1.0, NEVER, 1.0), (-1.0, NEVER, -1.0), (0.0, NEVER, 0.0), (-1.0, 1.0, 1.0), (1.0, 1.0, 1.0)] {
                (&raw mut title).write_volatile(t);
                (&raw mut ours).write_volatile(o);
                assert_eq!(run(), want);
            }
        }
    }
}
