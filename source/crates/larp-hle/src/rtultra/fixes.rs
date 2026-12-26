//! (local) What the title leaves out of ray-traced reflections to save time, or gets wrong there, put right where a few
//! bytes of its code do it. Read in build 1.0.2.1 (b99f876b). Each is all or nothing (a write that fails takes the ones
//! before it back), and `LARP_RT_STOCK` names the ones to leave as the title has them (`lamps`, `smalllamps`, `sun`, `people`, `wheels`,
//! `shells`, `cranes`, `trees`, `palms`, `bushes`, `grass`, `paint`, `signs`, `lines`, `lattices`, `twostruct`).

use std::sync::OnceLock;

/// `(where, the title's bytes, ours)`.
pub(super) type Patch = (usize, &'static [u8], &'static [u8]);

pub(super) struct Fix {
    /// In `LARP_RT_STOCK`, and in the log.
    pub name: &'static str,
    /// What reflections are like without it, for the log.
    pub without: &'static str,
    pub patches: &'static [Patch],
}

/// Lamps that glow. A lamp's glass has the colour of its light. Lights that are strong enough for other things to be lit by
/// have a place in a table for rays; the others have a record of their own for it, which the title never fills, as it
/// compares the word for "no place" (0x7fffxxxx) with 0xffff0000: every signal, neon tube and street lamp was black. And
/// what a signal shows is only brought up to date while the picture sees it or it is within a metre of the camera; in
/// reflections it is mostly behind the camera, and stood still or had all three on. Now that is 300 metres.
/// (The third part is the size from which a lamp is there at all, [`LAMP_ANGLE`]; the fourth, [`super::lamps`].)
pub(super) const LAMPS: Fix = Fix {
    name: "lamps",
    without: "most lamps and signals are black in reflections",
    patches: &[
        // `cmp edi, 0xffff0000`, and `mov edx, 1` where a lamp is made: a number of 16 bits, in metres.
        (0x002A_4BE9, &[0x81, 0xff, 0x00, 0x00, 0xff, 0xff], &[0x81, 0xff, 0x00, 0x00, 0xff, 0x7f]),
        (0x0203_4103, &[0xba, 0x01, 0x00, 0x00, 0x00], &[0xba, 0x2c, 0x01, 0x00, 0x00]),
        // `and byte [rsi+0x98], 0x7f` where a lamp is put in the world (title+0x263f93, 7 bytes): takes the lamp out of everything
        // rays may see unless its model has one attribute; 29 of 55 lamp models here lack it (car park tubes, the flood lamp over
        // a sign, tubes and halogen bulbs), so their light was in reflections and the lamp not. Left out: nothing takes it away.
        // (For lamps made from then on.)
        (0x0026_3F93, &[0x80, 0xa6, 0x98, 0x00, 0x00, 0x00, 0x7f], &[0x0f, 0x1f, 0x80, 0x00, 0x00, 0x00, 0x00]),
    ],
};
/// The smallest a lamp is seen at, in degrees, for the title's 1.0: from there on a signal's lens is gone past 19 m.
pub(super) const LAMP_ANGLE: f32 = 0.15;

/// Small lamps by signs and doors, which light what is round them on the street and did not in reflections. The title gives
/// rays the lamps that look biggest, at most 248 (the shaders' lists have no room for more), none that takes up less than
/// 5 degrees to one side (fading in to 6), however strongly it lights a wall. Now that is 2.5 and 3. Those two numbers are
/// tunables: the title loads them from its data once it runs, over anything written there before. So it is the code that
/// reads other numbers, constants of the title's own that nothing writes. And the lamps of cars that only glow (a
/// two-thousandth of their reach, 2.5 to 4 mm) were let in by their full reach and took up to 45 of the places: what
/// reaches less than a centimetre is left out, by the title's own test for a thousandth of a metre (its limit for how
/// strong a lamp must be goes with it).
pub(super) const SMALL_LAMPS: Fix = Fix {
    name: "smalllamps",
    without: "small lamps by signs and doors light nothing in reflections",
    patches: &[
        // `vmovss xmm10, [title+0x6b53234]` (5.0), now title+0x615d484 (2.5); `vmovss xmm11, [title+0x6b53238]` (6.0), now title+0x614f808 (3.0).
        (0x04FF_56F5, &[0xc5, 0x7a, 0x10, 0x15, 0x37, 0xdb, 0xb5, 0x01], &[0xc5, 0x7a, 0x10, 0x15, 0x87, 0x7d, 0x16, 0x01]),
        (0x04FF_56FD, &[0xc5, 0x7a, 0x10, 0x1d, 0x33, 0xdb, 0xb5, 0x01], &[0xc5, 0x7a, 0x10, 0x1d, 0x03, 0xa1, 0x15, 0x01]),
        // `vmovss xmm0, [title+0x6159ec4]` (0.001), now title+0x6159ef4 (0.01).
        (0x04FF_59A6, &[0xc5, 0xfa, 0x10, 0x05, 0x16, 0x45, 0x16, 0x01], &[0xc5, 0xfa, 0x10, 0x05, 0x46, 0x45, 0x16, 0x01]),
    ],
};

/// Shade on what reflections show. A hit off the screen sends a ray to the sun, but it only looked through the 64 nearest
/// people and vehicles and a crude model of the city: no tree, pole, sign, fence or real building near by ever threw a
/// shadow there, and crowns were lit all through. The structures are chosen by number; without the `cmovne ebx, ebp` that
/// takes the third, it is the first, which has all of it. What of it throws shadows, and where a leaf lets the sun
/// through, is in `shaders/replace/0873f80dd84a3c5c.compute.hlsl`.
/// The bytes behind it are in the quality tiers' rows: tier 1 without that ray, and no tier with it for water.
pub(super) const SUN: Fix = Fix {
    name: "sun",
    without: "trees, poles and buildings near by throw no shadows in reflections",
    patches: &[
        (0x0359_915E, &[0x0f, 0x45, 0xdd], &[0x0f, 0x1f, 0x00]),
        (super::ROWS + super::ROW + 0xC2, &[0], &[1]),
        (super::ROWS + super::ROW + 0xC1, &[0], &[1]),
        (super::ROWS + 2 * super::ROW + 0xC1, &[0], &[1]),
        (super::ROWS + 3 * super::ROW + 0xC1, &[0], &[1]),
    ],
};

/// People that only rays see. The title takes them for unseen: they got a new pose every fifth frame, which slid along the
/// street with still legs, and kept the crudest model they ever had, near ones with it. Now rays count as eyes where it
/// asks who looks; the model asked for is the one their distance wants; and once it is loaded it is handed on, which only
/// the list of what is brought up to date every frame does.
pub(super) const PEOPLE: Fix = Fix {
    name: "people",
    without: "people in reflections have crude models and walk in jerks",
    patches: &[
        // `test esi, 0xfb`, the bits of who sees a person: 4 is rays.
        (0x0014_11E0, &[0xf7, 0xc6, 0xfb, 0, 0, 0], &[0xf7, 0xc6, 0xff, 0, 0, 0]),
        // What is asked for (+0xa6) was what they hold (`mov cl, [rsi+8]`), now what is wanted (+0x9a): `sub rax, -0x80;
        // mov cl, [rax+0x1a]; mov [rax+0x26], cl; or byte [rax+0x62], 0x10`, rax being done with then.
        (
            0x0329_B580,
            &[0x8a, 0x4e, 0x08, 0x88, 0x88, 0xa6, 0, 0, 0, 0x80, 0x88, 0xe2, 0, 0, 0, 0x10],
            &[0x48, 0x83, 0xe8, 0x80, 0x8a, 0x48, 0x1a, 0x88, 0x48, 0x26, 0x80, 0x48, 0x62, 0x10, 0x90, 0x90],
        ),
        // For those with the crudest model too: `setne cl` and a `je`.
        (0x0329_B465, &[0x0f, 0x95, 0xc1], &[0xb1, 0x01, 0x90]),
        (0x0329_B47B, &[0x74, 0x4c], &[0x90, 0x90]),
        // What the camera or the sun's shadows see goes on the list; now rdi, what rays see, as well. The room for that
        // `or rax, rdi` is from the two instructions ahead, made shorter: r14 is 0 there.
        (
            0x04F2_AC43,
            &[
                0x41, 0xbb, 0x08, 0, 0, 0, 0xc4, 0x41, 0x28, 0x57, 0xd2, 0x4c, 0x89, 0x6c, 0x24, 0x50, 0x48, 0x89, 0x7c, 0x24, 0x30, 0x48, 0x89, 0x74, 0x24, 0x28,
                0x48, 0x89, 0x44, 0x24, 0x58, 0x4c, 0x09, 0xf8, 0x48, 0x89, 0x44, 0x24, 0x38,
            ],
            &[
                0x45, 0x8d, 0x5e, 0x08, 0xc5, 0x48, 0x57, 0xd6, 0x4c, 0x89, 0x6c, 0x24, 0x50, 0x48, 0x89, 0x7c, 0x24, 0x30, 0x48, 0x89, 0x74, 0x24, 0x28,
                0x48, 0x89, 0x44, 0x24, 0x58, 0x4c, 0x09, 0xf8, 0x48, 0x09, 0xf8, 0x48, 0x89, 0x44, 0x24, 0x38,
            ],
        ),
    ],
};

/// Wheels. A car behind the camera slid along with still wheels, for two reasons. The job that puts a wheel's turning,
/// steering and springing into the car's bones only ran for cars the picture sees. And a car the picture never saw has no
/// room for those bones yet: that is made at the first update of its animation, which waited for the picture too.
/// The first is only set up once, so it has to be there before the title makes its jobs.
pub(super) const WHEELS: Fix = Fix {
    name: "wheels",
    without: "the wheels of cars behind the camera do not turn in reflections",
    patches: &[
        // `mov [r15+0x98], ecx`, the count of the wheel job's conditions, left at 2.
        (0x03D8_5DC9, &[0x41, 0x89, 0x8f, 0x98, 0x00, 0x00, 0x00], &[0x0f, 0x1f, 0x80, 0x00, 0x00, 0x00, 0x00]),
        // `or al, r12b`, "or the picture sees it", now `mov al, 1`. Vehicles only.
        (0x03D1_5D59, &[0x44, 0x08, 0xe0], &[0xb0, 0x01, 0x90]),
    ],
};

/// The outside of houses one can enter. While the inside is loaded, its shell counts as the inside's room 0, and neither
/// the sun nor light from outdoors counts there: the house was black in reflections, on some visits and not on others. The street does not
/// go by it. Now a shell's record for rays is the same as while the inside is not loaded: room 0, outdoors.
pub(super) const SHELLS: Fix = Fix {
    name: "shells",
    without: "houses one can enter are black in reflections while their inside is loaded",
    patches: &[(
        0x0003_9D2B,
        &[
            0x0f, 0xb7, 0x87, 0x30, 0x01, 0x00, 0x00, 0x25, 0xff, 0x1f, 0x00, 0x00, 0x89, 0x46, 0x34, 0x48, 0xc7, 0x46, 0x38, 0xff, 0xff, 0xff, 0xff, 0xc7, 0x46,
            0x40, 0xff, 0xff, 0xff, 0xff, 0xc7, 0x46, 0x30, 0x00, 0x00, 0x00, 0x00, 0x48, 0xc7, 0x46, 0x0c, 0x00, 0x00, 0x00, 0x00, 0xb8, 0x03, 0x01, 0x00, 0x00,
            0x0f, 0xb7, 0x4b, 0x32, 0xc4, 0xe2, 0x78, 0xf7, 0x87, 0x24, 0x01, 0x00, 0x00, 0xc4, 0xe2, 0x68, 0xf7, 0xc9, 0x8d, 0x04, 0x48, 0x89, 0x46, 0x28,
        ],
        &[
            0x0f, 0xb7, 0x87, 0x30, 0x01, 0x00, 0x00, 0x31, 0xc9, 0xba, 0xff, 0x1f, 0x00, 0x00, 0x21, 0xd0, 0x66, 0x39, 0x8f, 0xe2, 0x00, 0x00, 0x00, 0x75, 0x08,
            0x39, 0xd0, 0x75, 0x04, 0x31, 0xc0, 0x89, 0x0e, 0x89, 0x46, 0x34, 0x48, 0x83, 0xca, 0xff, 0x48, 0x89, 0x56, 0x38, 0x89, 0x56, 0x40, 0x89, 0x4e, 0x30,
            0x48, 0x89, 0x4e, 0x0c, 0x0f, 0xba, 0x63, 0x30, 0x1e, 0x11, 0xc9, 0x0f, 0xba, 0xa7, 0x24, 0x01, 0x00, 0x00, 0x03, 0x11, 0xc9, 0x89, 0x4e, 0x28,
        ],
    )],
};

/// Cranes that only rays see. Tower and dock cranes stop when nobody looks: the title asks whether the picture or the sun's
/// shadows see them, and rays did not count. And a thing marked as one that never moves kept the shape its own ray structure
/// was first built with, though its bones went on turning.
/// (Its red lights stay dark: rays only get 248 lights, and none that only rays see past 75 m.)
pub(super) const CRANES: Fix = Fix {
    name: "cranes",
    without: "cranes stand still in reflections",
    patches: &[
        // "Is it seen", any of the ones asked for: `and edx, 1`, the picture's bit of who sees a thing; 4 is rays.
        (0x020E_82B0, &[0x83, 0xe2, 0x01], &[0x83, 0xe2, 0x05]),
        // "Does a prop keep still" (title+0x556f7a0, used only where things for rays are gathered): `mov eax, [rcx+0xb4];
        // shr eax, 31`, now with a jump to the rest below.
        (0x0556_F7B9, &[0x8b, 0x81, 0xb4, 0, 0, 0, 0xc1, 0xe8, 0x1f], &[0x8b, 0x81, 0xb4, 0, 0, 0, 0xeb, 0x5b, 0x90]),
        // Its other way asked `|a - b| <= 0`; `a == b` is shorter: `vucomiss xmm0, xmm1; sete al; jmp`. In the room: still only
        // if marked so and, for a thing with bones (kind 15), if it has no pose of the last frame. Nearly all with bones have
        // one, moving or not, so this is "with bones: never still", some 40 more structures updated a frame. The handler
        // (rcx+0x28) is there: the gathering reads it before it asks. `shr eax, 31; mov rdx, [rcx+0x28]; cmp byte [rdx+0x138], 15; jne; cmp dword [rdx+0x1cc], -1; je`.
        (
            0x0556_F813,
            &[
                0xc5, 0xfa, 0x5c, 0xc1, 0xc4, 0xe2, 0x79, 0x18, 0x0d, 0xf0, 0x76, 0xa5, 0x00, 0xc5, 0xf8, 0x57, 0xc9, 0xc5, 0xf2, 0x5f, 0xc0, 0xc5, 0xf0, 0x57,
                0xc9, 0xc5, 0xf8, 0x2e, 0xc1, 0x0f, 0x96, 0xc0, 0xeb, 0x8d,
            ],
            &[
                0xc5, 0xf8, 0x2e, 0xc1, 0x0f, 0x94, 0xc0, 0xeb, 0xa6, 0xc1, 0xe8, 0x1f, 0x48, 0x8b, 0x51, 0x28, 0x80, 0xba, 0x38, 0x01, 0, 0, 0x0f, 0x75,
                0x96, 0x83, 0xba, 0xcc, 0x01, 0, 0, 0xff, 0x74, 0x8d,
            ],
        ),
    ],
};

/// Power lines, cloth and things with bones, in metres for the title's 64: that is to the middle of a thing, and a power line
/// is up to 150 m long. On the street they hang to the end of the road.
pub(super) const LINES: f32 = 300.0;

// (Not taken: the class of far street lights, signs and fences, 13, in the main structure's mask at 0x006C_E010. The fill leaves
// out the test of how near such a stand-in may be, and the thing and its stand-in are there both.)

impl Fix {
    /// Puts it in place; whether it is.
    ///
    /// # Safety
    /// `base` is the mapped retail image; no title code runs yet.
    pub(super) unsafe fn install(&self, base: usize) -> bool {
        if left_stock(self.name) {
            return false;
        }
        // SAFETY: as this function's.
        let done = unsafe { self.put(base) };
        if let Err(e) = &done {
            tracing::warn!("reflections: {}: {e}", self.without);
        }
        done.is_ok()
    }

    /// The same whatever `LARP_RT_STOCK` says, or why not.
    ///
    /// # Safety
    /// As [`Self::install`].
    pub(super) unsafe fn put(&self, base: usize) -> Result<(), String> {
        // SAFETY: the image's code and data, by contract; read only.
        let differs = |(rva, old, _): &&Patch| unsafe { std::slice::from_raw_parts((base + rva) as *const u8, old.len()) } != *old;
        if let Some((rva, ..)) = self.patches.iter().find(differs) {
            return Err(format!("title+{rva:#x} is not what it should be"));
        }
        for (i, (rva, old, new)) in self.patches.iter().enumerate() {
            // SAFETY: whole instructions of the same length (or a byte of the title's data), compared before they are written;
            // on an error the ones before it get the title's bytes again.
            unsafe {
                larp_loader::patch(base + rva, old, new)
                    .map_err(|e| give_back(base, self.patches[..i].iter().map(|&(rva, old, _)| (rva, old)), format!("title+{rva:#x}: {e}")))?;
            }
        }
        Ok(())
    }
}

/// Puts the title's bytes back at `written`, the last first, as what goes with them could not be written; `why`, and what
/// could not be put back either.
///
/// # Safety
/// `base` is the mapped retail image and no title code runs yet; each place holds the bytes the title had there or whole
/// instructions of ours of that length.
pub(super) unsafe fn give_back<'a>(base: usize, written: impl DoubleEndedIterator<Item = (usize, &'a [u8])>, mut why: String) -> String {
    for (rva, old) in written.rev() {
        // SAFETY: as this function's.
        let done = unsafe {
            let now = std::slice::from_raw_parts((base + rva) as *const u8, old.len()).to_vec();
            larp_loader::patch(base + rva, &now, old)
        };
        if let Err(e) = done {
            why += &format!("; and title+{rva:#x} is still ours: {e}");
        }
    }
    why
}

/// Whether `LARP_RT_STOCK` names this fix.
pub(super) fn left_stock(name: &str) -> bool {
    static STOCK: OnceLock<String> = OnceLock::new();
    names(STOCK.get_or_init(|| std::env::var("LARP_RT_STOCK").unwrap_or_default()), name)
}

fn names(list: &str, name: &str) -> bool {
    list.split([',', ' ', ';']).any(|n| n.trim().eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_patch_is_as_long_as_what_it_replaces() {
        for fix in [LAMPS, SMALL_LAMPS, SUN, PEOPLE, WHEELS, SHELLS, CRANES, super::super::plants::MODELS, super::super::plants::SQUARES, super::super::grass::GRASS] {
            for (rva, old, new) in fix.patches {
                assert!(old.len() == new.len() && old != new, "{} {rva:#x}", fix.name);
            }
        }
    }

    #[test]
    fn a_fix_is_left_out_by_its_name() {
        for (list, is) in [("", false), ("sun", true), ("grass, Sun", true), ("lamps,sun ,trees", true), ("sunny", false), ("grass;trees", false)] {
            assert_eq!(names(list, "sun"), is, "{list:?}");
        }
    }

    /// Bytes that stand in for the image: one fix whose places are in them, with one of the title's or not.
    #[test]
    fn a_fix_is_all_or_nothing() {
        const FIX: Fix = Fix { name: "a test", without: "a test", patches: &[(0, &[1, 2], &[3, 4]), (8, &[5], &[6])] };
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) }.cast::<u8>();
        assert!(!at.is_null());
        // SAFETY: as above.
        unsafe {
            let page = std::slice::from_raw_parts_mut(at, 16);
            page[..2].copy_from_slice(&[1, 2]);
            page[8] = 9;
            assert!(!FIX.install(at as usize));
            assert_eq!((page[0], page[1], page[8]), (1, 2, 9));
            page[8] = 5;
            assert!(FIX.install(at as usize));
            assert_eq!((page[0], page[1], page[8]), (3, 4, 6));
        }
    }

    /// The last of three places cannot be written: a view that may only be read, which no change of protection opens.
    #[test]
    fn a_write_that_fails_takes_the_ones_before_it_back() {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MEM_COMMIT, MEM_RESERVE, MapViewOfFile, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc};
        // SAFETY: a page and a view of ours, both zeros and left to the process.
        unsafe {
            let ours = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            let section = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, 4096, std::ptr::null());
            let shut = MapViewOfFile(section, FILE_MAP_READ, 0, 0, 4096).Value as usize;
            assert!(ours != 0 && shut != 0);
            let page = || std::slice::from_raw_parts(ours as *const u8, 4).to_vec();
            let patches: &'static [Patch] = Box::leak(Box::new([(ours, &[0, 0][..], &[1, 2][..]), (ours + 2, &[0], &[3]), (shut, &[0], &[5])]));
            let e = Fix { name: "a test", without: "a test", patches }.put(0).unwrap_err();
            assert!(e.contains(&format!("{shut:#x}")) && !e.contains("still ours"), "{e}");
            assert_eq!(page(), [0; 4]);
            // The second lies over the first: only the last first gives both back.
            larp_loader::patch(ours, &[0, 0], &[1, 2]).unwrap();
            larp_loader::patch(ours + 1, &[2, 0], &[3, 4]).unwrap();
            assert_eq!(page(), [1, 3, 4, 0]);
            assert_eq!(give_back(0, [(ours, &[0, 0][..]), (ours + 1, &[2, 0])].into_iter(), "why".into()), "why");
            assert_eq!(page(), [0; 4]);
            // What cannot be put back is said.
            assert!(give_back(0, [(shut, &[7][..])].into_iter(), "why".into()).contains("still ours"));
        }
    }
}
