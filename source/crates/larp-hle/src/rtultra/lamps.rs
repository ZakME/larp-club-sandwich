//! (local) What signals show in reflections. Read in build 1.0.2.1 (b99f876b).
//!
//! A signal has a light in the title's data, which is on or off, and lamps, which have a state of their own that the light
//! tells them when it changes. Lamps are made lit. So one that is made after its light went out stays lit until the next
//! change: the hand and the walking man at once, all three of a car signal. And a pole that is not on the screen, or within
//! 20 metres or none, has no list of its lights, so nothing is told to its lamps at all. On the street a signal is right by
//! the time it is in the picture; in reflections most are behind the camera.
//!
//! Now a lamp takes its light's state each time it is brought up to date ([`super::fixes::LAMPS`] does that up to 300
//! metres), and its pole has its list that far too.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::{read, write};

/// The end of the function that finds a lamp's light and asks whether it is broken: the jump to what answers.
const JUMP: (usize, [u8; 5]) = (0x050B_A943, [0xe9, 0xc8, 0x51, 0xfe, 0xff]);
/// The part of an object, by its number, that has a signal's lists; 0 for what is no signal.
const SIGNAL: usize = 0x0504_3510;
/// How near an object is brought up to date without being seen, as [`super::fixes::LAMPS`] has it for lamps.
const METRES: u16 = 300;

/// Of a light: its state, or with the bit in its flags the place that has it, one byte in.
const STATE: usize = 0xF0;
const FLAGS: usize = 0xF9;
const ELSEWHERE: u8 = 1;
const BROKEN: u8 = 1;
const LIT: u8 = 2;
/// Of a lamp: its own flags; and of its object: what it is on. Of that: its number, and [`METRES`].
const LAMP: usize = 0x44;
const LAMP_LIT: u8 = 2;
const LAMP_DARK: u8 = 4;
const ON: usize = 0x100;
const NUMBER: usize = 0x9C;
const NEAR: usize = 0xC6;

static BASE: AtomicUsize = AtomicUsize::new(0);

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    BASE.store(base, Relaxed);
    // SAFETY: a tail jump of the title's to a function of the light that says whether it is broken, compared before it is
    // written; what called the function that jumps keeps the lamp in rdi and its object in rbx over the call.
    if let Err(e) = unsafe { larp_loader::jmp_site(base + JUMP.0, &JUMP.1, broken as *const () as usize) } {
        tracing::warn!("reflections: signals can show two lights at once: title+{:#x}: {e}", JUMP.0);
    }
}

/// [`told`] with the lamp and its object.
#[unsafe(naked)]
unsafe extern "win64" fn broken(light: usize) -> u8 {
    std::arch::naked_asm!("mov rdx, rdi", "mov r8, rbx", "jmp {told}", told = sym told)
}

/// Gives a lamp its light's state, and what it is on a list of its lights; whether the light is broken, as the title asked.
///
/// # Safety
/// The title's light, lamp and object, in its own update of that lamp.
unsafe extern "win64" fn told(light: usize, lamp: usize, object: usize) -> u8 {
    // SAFETY: by contract.
    unsafe {
        let state = light_state(light);
        let was = read::<u8>(lamp, LAMP);
        let is = lamp_flags(was, state);
        if is != was {
            write(lamp, LAMP, is);
        }
        let on = read::<usize>(object, ON);
        if read::<u16>(on, NEAR) < METRES {
            let signal = std::mem::transmute::<usize, unsafe extern "win64" fn(u32) -> usize>(BASE.load(Relaxed) + SIGNAL);
            if signal(read(on, NUMBER)) != 0 {
                write(on, NEAR, METRES);
            }
        }
        state & BROKEN
    }
}

/// # Safety
/// `light` is one of the title's.
unsafe fn light_state(light: usize) -> u8 {
    // SAFETY: by contract.
    unsafe { if read::<u8>(light, FLAGS) & ELSEWHERE != 0 { read(read::<usize>(light, STATE), 1) } else { read(light, STATE) } }
}

/// A lamp's flags by its light's state. A broken light says nothing; and "lit" is only given to a lamp that was dark, as the
/// title takes it away by itself from ones that are not to shine by day.
fn lamp_flags(was: u8, state: u8) -> u8 {
    match (state & BROKEN != 0, state & LIT != 0, was & LAMP_DARK != 0) {
        (false, true, true) => was & !LAMP_DARK | LAMP_LIT,
        (false, false, false) => was & !LAMP_LIT | LAMP_DARK,
        _ => was,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamp_is_as_its_light() {
        for (was, state, is) in [
            // Out, but made lit; and the other way round.
            (2, 0, 4), (0x4A, 0, 0x4C), (4, 2, 2), (0x4C, 2, 0x4A),
            // Right already, or not to shine by day.
            (4, 0, 4), (2, 2, 2), (0, 2, 0),
            // Broken.
            (2, 1, 2), (4, 3, 4),
        ] {
            assert_eq!(lamp_flags(was, state), is, "{was:#x} {state}");
        }
    }

    #[test]
    fn the_jump_brings_the_lamp_and_its_object() {
        let elsewhere = [0u8, 3];
        let mut light = [0u64; 0x100 / 8];
        light[STATE / 8] = 1;
        let mut lamp = [0u8; 0x50];
        lamp[LAMP] = 2;
        // A pole that is up to date that far already, so that nothing of the title's is asked.
        let mut on = [0u8; 0x100];
        on[NEAR..NEAR + 2].copy_from_slice(&METRES.to_le_bytes());
        let mut object = [0usize; ON / 8 + 1];
        object[ON / 8] = on.as_ptr() as usize;
        let ask = |light: &[u64; 0x20], lamp: &mut [u8; 0x50]| {
            let answer: u64;
            // SAFETY: the function as the title enters it, with rbx and rdi of its caller.
            unsafe {
                std::arch::asm!("push rbx", "push rdi", "sub rsp, 40", "mov rbx, {o}", "mov rdi, {l}", "call {f}", "add rsp, 40", "pop rdi", "pop rbx",
                    o = in(reg) object.as_ptr(), l = in(reg) lamp.as_mut_ptr(), f = in(reg) broken as *const () as usize,
                    in("rcx") light.as_ptr(), lateout("rax") answer, clobber_abi("win64"))
            };
            answer as u8
        };
        assert_eq!((ask(&light, &mut lamp), lamp[LAMP]), (1, 2));
        light[STATE / 8] = 0;
        assert_eq!((ask(&light, &mut lamp), lamp[LAMP]), (0, 4));
        light[STATE / 8] = elsewhere.as_ptr() as u64;
        light[FLAGS / 8] |= u64::from(ELSEWHERE) << (8 * (FLAGS % 8));
        assert_eq!((ask(&light, &mut lamp), lamp[LAMP]), (1, 4));
    }
}
