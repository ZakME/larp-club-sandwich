//! (local) What the title's authors kept out of ray tracing as a whole, and reflections miss: grass ([`super::grass`]), and
//! things that are nothing but a decal on something else: graffiti on hoardings, the lettering of the big road signs, whose
//! green boards were blank. Read in build 1.0.2.1 (b99f876b).
//!
//! A thing gets a bit for it when it is put in the world, and title+0x4f40295 takes it off again when no part of its model has
//! the mark for rays. Also so marked are helpers no one is to see (light maps of rooms, dummies of effects) and copies of pots
//! and barrels whose single ones are there already, so it goes by what a model is made of: only decals ([`DECAL`]), each with a
//! program that shades a hit ([`super::paint`]), as without one it is a grey patch on the sign.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use super::fixes::{Fix, left_stock};
use super::materials::{NO_PROGRAM, PLACE, ROW, ROWS, TABLE};
use super::{read, write};

/// `movzx ecx, word [rsi+0x98]; and ecx, 0xff7f; mov [rsi+0x98], cx`, with the entity in rsi and its archetype in rdi. The
/// call behind it (title+0x4f402af) hands cx on to the lists the title looks through, as it does with ours: `mov rcx, rsi;
/// mov rdx, rdi; call; mov ecx, eax`. The call is to where that one goes until it is [`bits`]'s.
const SITE: Fix = Fix {
    name: "signs",
    without: "no grass, graffiti and lettering of road signs in reflections",
    patches: &[(
        AT,
        &[0x0f, 0xb7, 0x8e, 0x98, 0, 0, 0, 0x81, 0xe1, 0x7f, 0xff, 0, 0, 0x66, 0x89, 0x8e, 0x98, 0, 0, 0],
        &[0x48, 0x89, 0xf1, 0x48, 0x89, 0xfa, 0xe8, 0x10, 0x58, 0x17, 0xfb, 0x89, 0xc1, 0x0f, 0x1f, 0x80, 0, 0, 0, 0],
    )],
};
const AT: usize = 0x04F4_0295;
const CALL: (usize, [u8; 5]) = (AT + 6, [0xe8, 0x10, 0x58, 0x17, 0xfb]);
/// The title's own way from an archetype to its drawable, which it has just asked when it gave the archetype its bit.
const DRAWABLE: usize = 0x04E9_1330;
const DRAWABLE_IS: [u8; 12] = [0x56, 0x48, 0x83, 0xec, 0x20, 0x0f, 0xb6, 0x81, 0x84, 0, 0, 0];

/// The bit, in the word at +0x98 of an entity; its kind is at +0x30.
const RAYS: u16 = 0x80;
const WORD: usize = 0x98;
const KIND: usize = 0x30;
const BUILDING: u8 = 1;
const GRASS_BATCH: u8 = 13;
/// What a material is drawn as, at +0x3c.
const DECAL: u8 = 4;

static BASE: AtomicUsize = AtomicUsize::new(0);
static GRASS: AtomicBool = AtomicBool::new(false);
static SIGNS: AtomicBool = AtomicBool::new(false);

/// Before the title runs; whether it is in place. Grass is only kept from [`grass`] on.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) -> bool {
    // SAFETY: the image's code, by contract; read only.
    let known = unsafe { std::slice::from_raw_parts((base + DRAWABLE) as *const u8, DRAWABLE_IS.len()) } == DRAWABLE_IS;
    BASE.store(base, Relaxed);
    SIGNS.store(known && super::materials::paint() && !left_stock(SITE.name), Relaxed);
    // SAFETY: as this function's; the name is only about signs here, and grass needs the bytes too.
    let done = unsafe { SITE.put(base) }.and_then(|()| {
        // SAFETY: the call just written; ours takes the same two and gives a number back.
        unsafe { larp_loader::call_site(base + CALL.0, &CALL.1, bits as *const () as usize) }.map_err(|e| {
            let (rva, old, new) = SITE.patches[0];
            // SAFETY: what was just written, given back.
            let _ = unsafe { larp_loader::patch(base + rva, new, old) };
            e.to_string()
        })
    });
    if let Err(e) = &done {
        tracing::warn!("reflections: {}: {e}", SITE.without);
    }
    done.is_ok()
}

/// Grass is to keep its bit: all else it needs is in place.
pub(super) fn grass() {
    GRASS.store(true, Relaxed);
}

/// In place of the three instructions: the word without the bit, or as it was.
extern "system" fn bits(entity: usize, archetype: usize) -> u32 {
    let base = BASE.load(Relaxed);
    // SAFETY: the title's entity and archetype, on the thread that makes the one from the other.
    unsafe {
        let keep = match read::<u8>(entity, KIND) {
            GRASS_BATCH => GRASS.load(Relaxed),
            BUILDING => SIGNS.load(Relaxed) && {
                let drawable: extern "system" fn(usize) -> usize = std::mem::transmute(base + DRAWABLE);
                only_decals(base, drawable(archetype))
            },
            _ => false,
        };
        let mut word = read::<u16>(entity, WORD);
        if !keep {
            word &= !RAYS;
            write(entity, WORD, word);
        }
        word.into()
    }
}

/// Whether all a drawable has is decals, and those of the version rays get, its first, have a program for them.
///
/// # Safety
/// `drawable` is 0 or one of the title's, loaded, and the table of materials is made.
unsafe fn only_decals(base: usize, drawable: usize) -> bool {
    let mut parts = 0;
    // SAFETY: the title's own data, by contract; every pointer in it is there or 0.
    unsafe {
        if drawable == 0 {
            return false;
        }
        let shaders = read::<usize>(drawable, 0x10);
        let (table, rows) = (read::<usize>(base, TABLE), read::<u32>(base, ROWS));
        if shaders == 0 || table == 0 {
            return false;
        }
        let materials = read::<usize>(shaders, 0x10);
        for version in 0..4 {
            let models = read::<usize>(drawable, 0x50 + 8 * version);
            if models == 0 {
                continue;
            }
            for i in 0..usize::from(read::<u16>(models, 8)) {
                let model = read::<usize>(read::<usize>(models, 0), 8 * i);
                if model == 0 {
                    continue;
                }
                for k in 0..usize::from(read::<u16>(model, 0x36)) {
                    let place = read::<u16>(read::<usize>(model, 0x20), 2 * k);
                    let material = read::<usize>(materials, 8 * usize::from(place));
                    if material == 0 || read::<u8>(material, 0x3C) != DECAL {
                        return false;
                    }
                    if version == 0 {
                        let effect = read::<usize>(material, 0);
                        let row = if effect == 0 { u16::MAX } else { read::<u16>(effect, PLACE) };
                        if u32::from(row) >= rows || read::<u32>(table, ROW * usize::from(row) + 4) == NO_PROGRAM {
                            return false;
                        }
                        parts += 1;
                    }
                }
            }
        }
    }
    parts != 0
}

#[cfg(test)]
mod tests {
    use super::super::materials::tests::Title;
    use super::*;

    #[test]
    fn the_call_is_the_one_behind_it() {
        // title+0x4f402af calls title+0xb5ab0.
        let to = CALL.0 as i64 + 5 + i64::from(i32::from_le_bytes(CALL.1[1..].try_into().unwrap()));
        assert_eq!(to, 0xB_5AB0);
        let (rva, old, new) = SITE.patches[0];
        assert_eq!((old.len(), new.len(), rva + 20), (20, 20, 0x04F4_02A9));
        assert_eq!(new[6..11], CALL.1);
    }

    /// The instructions of ours, run: they hand on the entity and the archetype, and what comes back is in ecx.
    #[test]
    fn the_word_is_where_the_title_wants_it() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        extern "system" fn both(entity: usize, archetype: usize) -> u32 {
            (entity * 16 + archetype) as u32
        }
        // SAFETY: a page of ours, left to the process: room for the call's own space, the code, a `ret`, and a jump to `both`.
        let f = unsafe {
            let f = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
            assert!(!f.is_null());
            let mut code = vec![0x48, 0x83, 0xec, 0x28]; // sub rsp, 0x28
            code.extend(SITE.patches[0].2);
            code[11..15].copy_from_slice(&(64i32 - 15).to_le_bytes());
            code.extend([0x48, 0x83, 0xc4, 0x28, 0xc3]);
            code.resize(64, 0xcc);
            code.extend([0x48, 0xb8]);
            code.extend((both as *const () as u64).to_le_bytes());
            code.extend([0xff, 0xe0]);
            std::ptr::copy_nonoverlapping(code.as_ptr(), f, code.len());
            f
        };
        let mut word = 0u64;
        // SAFETY: as the title's: volatile registers may change.
        unsafe {
            std::arch::asm!("push rsi", "push rdi", "mov rsi, 5", "mov rdi, 3", "call r12", "pop rdi", "pop rsi",
                in("r12") f, inout("rcx") word, clobber_abi("system"));
        }
        assert_eq!(word as u32, 83);
    }

    /// A drawable of ours: for each version its models, for each the materials' places.
    struct Model(Vec<Vec<u64>>);

    impl Model {
        fn new(versions: &[&[&[u16]]], materials: &[u64]) -> (Self, usize) {
            let mut m = Model(vec![materials.to_vec()]);
            let list = m.at();
            m.0.push(vec![0, 0, list]);
            let shaders = m.at();
            let mut drawable = vec![0u64; 0x80 / 8];
            drawable[2] = shaders;
            for (v, models) in versions.iter().enumerate() {
                let mut all = Vec::new();
                for places in *models {
                    let mut p = vec![0u64; 4];
                    for (k, place) in places.iter().enumerate() {
                        p[k / 4] |= u64::from(*place) << (16 * (k % 4));
                    }
                    m.0.push(p);
                    let p = m.at();
                    let mut model = vec![0u64; 8];
                    model[4] = p;
                    model[6] = (places.len() as u64) << 48;
                    m.0.push(model);
                    all.push(m.at());
                }
                let n = all.len() as u64;
                m.0.push(all);
                let all = m.at();
                m.0.push(vec![all, n]);
                drawable[10 + v] = m.at();
            }
            m.0.push(drawable);
            let at = m.at() as usize;
            (m, at)
        }

        fn at(&self) -> u64 {
            self.0.last().unwrap().as_ptr() as u64
        }
    }

    #[test]
    fn only_what_is_all_decals_with_a_program_is_kept() {
        let mut t = Title::new(&[(1, [0, 0xD9, 0, 0]), (2, [0, NO_PROGRAM, 0, 0])], 0x200);
        let base = t.base();
        // Rows are the other way round: the first material's is 1.
        let effect = |row: u16| {
            let mut e = vec![0u64; PLACE / 8 + 1];
            e[PLACE / 8] = u64::from(row) << (8 * (PLACE % 8));
            e
        };
        let (lit, dark, wrong) = (effect(1), effect(0), effect(9));
        let material = |e: &Vec<u64>, kind: u64| {
            let mut m = vec![0u64; 8];
            m[0] = e.as_ptr() as u64;
            m[7] = kind << 32;
            m
        };
        // A decal, one without a program, a wall with one, a decal whose row is none.
        let made = [material(&lit, 4), material(&dark, 4), material(&lit, 1), material(&wrong, 4)];
        let of: Vec<u64> = made.iter().map(|m| m.as_ptr() as u64).collect();
        let kept = |versions: &[&[&[u16]]]| {
            let (_model, at) = Model::new(versions, &of);
            // SAFETY: the data above has all that is read.
            unsafe { only_decals(base, at) }
        };
        assert!(kept(&[&[&[0]]]));
        // The version far away has no program, as the lettering's; rays do not get it.
        assert!(kept(&[&[&[0, 0], &[0]], &[&[1]]]));
        assert!(!kept(&[&[&[1]]]) && !kept(&[&[&[0, 1]]]) && !kept(&[&[&[3]]]));
        assert!(!kept(&[&[&[0, 2]]]) && !kept(&[&[&[0]], &[&[2]]]));
        assert!(!kept(&[]) && !kept(&[&[]]) && !kept(&[&[&[]]]));
        // SAFETY: none there.
        assert!(!unsafe { only_decals(base, 0) });
    }

    #[test]
    fn the_bit_goes_from_all_else() {
        let mut entity = vec![0u64; 0x100 / 8];
        let at = entity.as_mut_ptr() as usize;
        for (kind, grass, is) in [(4u8, true, 0x57F), (12, true, 0x57F), (13, true, 0x5FF), (13, false, 0x57F), (1, true, 0x57F)] {
            GRASS.store(grass, Relaxed);
            // SAFETY: a word and a byte of the block.
            unsafe {
                ((at + KIND) as *mut u8).write_volatile(kind);
                ((at + WORD) as *mut u32).write_volatile(0xABCD_05FF);
                assert_eq!(bits(at, 0), is, "{kind}");
                assert_eq!(((at + WORD) as *const u32).read_volatile(), 0xABCD_0000 | is);
            }
        }
        GRASS.store(false, Relaxed);
    }
}
