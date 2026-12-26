//! (local) Which program shades what a ray hits, by material: the title's own table of it, and the hook on the call that makes
//! it. Used by [`super::grass`] and [`super::paint`]. Read in build 1.0.2.1 (b99f876b).
//!
//! A program has a number, which is the order in which the title came to it; so before a number is used it is looked up by
//! the name of a material that has it. A program is only run while its number is marked as in use. The title marks those of
//! the materials it means for rays anew every frame; the ones that are used here are marked with them.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use super::fixes::Fix;
use super::read;

/// The number of the program of `standard_albedo`, which is a texture and nothing else, and of `standard_batch`.
pub(super) const ALBEDO: u16 = 0x110;
pub(super) const BATCH: u16 = 0xDE;
/// Seven numbers that are free once their materials are given the number that has the same programs, or their program another
/// number ([`super::paint`]).
pub(super) const FREE: [u16; 7] = [0x157, 0x151, 0xD9, 0x15E, 0x149, 0x154, 0x156];
/// For a material without a program.
pub(super) const NO_PROGRAM: u32 = 0x3FF;

/// The one call of what makes the table.
const TABLE_CALL: (usize, [u8; 5]) = (0x00CC_57AF, [0xe8, 0x5c, 0x7f, 0x59, 0x02]);
/// How many rows it has (0x30 bytes each) and where it is; how many programs, and the list of them (16 bytes each).
pub(super) const ROWS: usize = 0x0842_0A44;
pub(super) const TABLE: usize = 0x0842_0A48;
const PROGRAMS: usize = 0x0842_0A54;
const LIST: usize = 0x0842_0A58;
/// The materials by the hash of their name, `(hash, offset)` each, in a block of memory; and where one has its row's number.
const NAMES: usize = 0x0842_0AA0;
const BLOCK: usize = 0x0AB8_3EC0;
pub(super) const PLACE: usize = 0xD14;
pub(super) const ROW: usize = 0x30;

/// The programs in use, set anew every frame. The title sets the one for what has none (eax) in two sets; now also the
/// nine above.
const IN_USE: Fix = Fix {
    name: "programs",
    without: "no grass and no road paint in reflections",
    patches: &[(0x00B4_7B10, &IN_USE_WAS, &IN_USE_NOW)],
};
/// `cmp rax, 0x3ff; je` past it, then `mov r8, [rdi]; mov ecx, 1; shlx edx, ecx, eax; shr eax, 5; or [r8+rax*4], edx`, and
/// the same for `[rsi]`.
const IN_USE_WAS: [u8; 48] = [
    0x48, 0x3d, 0xff, 0x03, 0, 0, 0x74, 0x28, 0x4c, 0x8b, 0x07, 0xb9, 0x01, 0, 0, 0, 0xc4, 0xe2, 0x79, 0xf7, 0xd1, 0xc1, 0xe8, 0x05, //
    0x41, 0x09, 0x14, 0x80, 0x8b, 0x05, 0xaa, 0x38, 0xf9, 0x05, 0x48, 0x8b, 0x16, 0xc4, 0xe2, 0x79, 0xf7, 0xc9, 0xc1, 0xe8, 0x05, 0x09, 0x0c, 0x82,
];
/// `cmp ah, 3; je` past it (there are fewer than 0x300 programs); `mov rcx, [rdi]; mov rdx, [rsi]; bts [rcx], eax; bts
/// [rdx], eax`; `or byte [rcx+n], bits; or byte [rdx+n], bits` for each byte with some of the first three, `or dword` for the
/// four bytes that have the other six; and a `nop`.
const IN_USE_NOW: [u8; 48] = {
    let ([a, a_bit], [b, b_bit], [c, c_bit]) = (bit(ALBEDO), bit(BATCH), bit(FREE[2]));
    assert!(b == c);
    let b_bits = b_bit | c_bit;
    let [d, _] = bit(FREE[4]);
    let mut four = [0u8; 4];
    let others = [FREE[0], FREE[1], FREE[3], FREE[4], FREE[5], FREE[6]];
    let mut i = 0;
    while i < others.len() {
        let [at, is] = bit(others[i]);
        four[(at - d) as usize] |= is;
        i += 1;
    }
    let [w, x, y, z] = four;
    [
        0x80, 0xfc, 0x03, 0x74, 0x2b, 0x48, 0x8b, 0x0f, 0x48, 0x8b, 0x16, 0x0f, 0xab, 0x01, 0x0f, 0xab, 0x02, //
        0x80, 0x49, a, a_bit, 0x80, 0x4a, a, a_bit, //
        0x80, 0x49, b, b_bits, 0x80, 0x4a, b, b_bits, //
        0x81, 0x49, d, w, x, y, z, 0x81, 0x4a, d, w, x, y, z, //
        0x90,
    ]
};
/// Its byte in the set, and its bit there.
const fn bit(program: u16) -> [u8; 2] {
    assert!(program < 0x400);
    [(program / 8) as u8, 1 << (program % 8)]
}

/// The table, as the title has made it.
pub(super) struct Materials {
    names: usize,
    count: usize,
    block: usize,
    table: usize,
    rows: usize,
    /// The list of the programs, and how many there are.
    pub list: usize,
    pub programs: u32,
}

impl Materials {
    /// # Safety
    /// `base` is the title's image.
    pub unsafe fn of(base: usize) -> Result<Self, String> {
        // SAFETY: the image's data, by contract.
        let (m, count, rows) = unsafe {
            let (count, rows) = (read::<u32>(base, NAMES) as usize, read::<u32>(base, ROWS) as usize);
            let (names, block, table) = (read(base, NAMES + 8), read(base, BLOCK), read(base, TABLE));
            (Self { names, count, block, table, rows, list: read(base, LIST), programs: read(base, PROGRAMS) }, count, rows)
        };
        if [m.names, m.block, m.table, m.list].contains(&0) || !(1..=1 << 16).contains(&count) || !(1..=1 << 16).contains(&rows) {
            return Err(format!("no table ({count} materials, {rows} rows)"));
        }
        Ok(m)
    }

    /// Where the material of that name has its row.
    pub fn row(&self, hash: u32) -> Option<usize> {
        // SAFETY: the title's own tables, by what `of` asks; each place is one of those there are.
        unsafe {
            let at = (0..self.count).map(|i| read::<[u32; 2]>(self.names, i * 8)).find(|[is, _]| *is == hash)?[1];
            let row = usize::from(read::<u16>(self.block + at as usize, PLACE));
            (row < self.rows).then(|| self.table + ROW * row)
        }
    }

    /// The number of the row of the material of that name.
    pub fn number(&self, hash: u32) -> Option<usize> {
        self.row(hash).map(|at| (at - self.table) / ROW)
    }

    /// Where the effect of that name is, which is what a material of it begins with.
    pub fn effect(&self, hash: u32) -> Option<usize> {
        // SAFETY: as in `row`.
        (0..self.count).map(|i| unsafe { read::<[u32; 2]>(self.names, i * 8) }).find(|[is, _]| *is == hash).map(|[_, at]| self.block + at as usize)
    }

    /// Where every row is.
    pub fn rows(&self) -> impl Iterator<Item = usize> + use<> {
        let table = self.table;
        (0..self.rows).map(move |i| table + ROW * i)
    }

    /// The number of the program of the material of that name.
    pub fn program(&self, hash: u32) -> Option<u32> {
        // SAFETY: a row of the table.
        self.row(hash).map(|at| unsafe { read(at, 4) })
    }

    /// Whether these materials have the programs with these numbers.
    pub fn check(&self, known: &[(u32, u16)]) -> Result<(), String> {
        match known.iter().find(|&&(hash, is)| self.program(hash) != Some(is.into()) || self.programs <= is.into()) {
            Some(&(hash, is)) => Err(format!("the program of {hash:#x} is {:x?}, not {is:#x}", self.program(hash))),
            None => Ok(()),
        }
    }
}

static GRASS: AtomicBool = AtomicBool::new(false);
static PAINT: AtomicBool = AtomicBool::new(false);

/// Before the title runs: `grass` and `paint` are asked for. Whether both can be had.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize, grass: bool, paint: bool) -> bool {
    // (Cables and lattices need the call too, whether these two are asked for or not.)
    // SAFETY: a call of the title's, compared before it is written.
    if let Err(e) = unsafe { larp_loader::call_after(base + TABLE_CALL.0, &TABLE_CALL.1, made, base) } {
        tracing::warn!("reflections: {}: title+{:#x}: {e}", IN_USE.without, TABLE_CALL.0);
        return false;
    }
    // SAFETY: as this function's.
    unsafe { super::cutouts::install(base) };
    // SAFETY: as this function's.
    let in_use = (grass || paint) && unsafe { IN_USE.install(base) };
    GRASS.store(grass && in_use, Relaxed);
    PAINT.store(paint && in_use, Relaxed);
    if paint && in_use {
        // SAFETY: as this function's.
        unsafe { super::paint::install(base) };
        // SAFETY: as this function's.
        unsafe { super::opacity::install(base) };
    }
    in_use
}

/// Whether road paint is to be there.
pub(super) fn paint() -> bool {
    PAINT.load(Relaxed)
}

/// Behind the title's call, on its thread.
fn made(_: usize, base: usize) {
    if GRASS.load(Relaxed) {
        // SAFETY: the title has just made the table.
        unsafe { super::grass::table_made(base) };
    }
    // SAFETY: as above.
    unsafe { super::cutouts::table_made(base) };
    // SAFETY: as above.
    unsafe { super::opacity::table_made(base) };
    // SAFETY: as above.
    unsafe { super::cables::table_made(base) };
    // SAFETY: as above.
    unsafe { super::paint::made(base) };
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Where the title's data that is there begins.
    const START: usize = ROWS & !0xF;

    /// The title's data in small, with one row for each material.
    pub struct Title {
        data: Vec<u64>,
        pub rows: Vec<[u32; 12]>,
        names: Vec<[u32; 2]>,
        block: Vec<u8>,
        pub list: Vec<[u64; 2]>,
    }

    impl Title {
        /// The materials by hash, each with its row's first four numbers.
        pub fn new(of: &[(u32, [u32; 4])], programs: usize) -> Self {
            let mut t = Title {
                data: vec![0; (BLOCK + 0x100 - START) / 8],
                rows: vec![[0; 12]; of.len()],
                names: Vec::new(),
                block: vec![0; of.len() * 0x1000],
                list: vec![[0; 2]; programs],
            };
            // The rows the other way round, so that no order is taken for granted.
            for (i, (hash, row)) in of.iter().enumerate() {
                let at = of.len() - 1 - i;
                t.names.push([*hash, i as u32 * 0x1000]);
                t.block[i * 0x1000 + PLACE] = at as u8;
                t.rows[at][..4].copy_from_slice(row);
            }
            t
        }

        pub fn base(&mut self) -> usize {
            let (rows, names, programs) = (self.rows.len() as u64, self.names.len() as u64, self.list.len() as u64);
            let at = [self.rows.as_ptr() as u64, self.list.as_ptr() as u64, self.names.as_ptr() as u64, self.block.as_ptr() as u64];
            for (rva, v, len) in [
                (ROWS, rows, 4), (TABLE, at[0], 8), (PROGRAMS, programs, 4), (LIST, at[1], 8), (NAMES, names, 4), (NAMES + 8, at[2], 8), (BLOCK, at[3], 8),
            ] {
                // SAFETY: a place in the data, of which it is as far from the start as in the title.
                unsafe { std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), self.data.as_mut_ptr().cast::<u8>().add(rva - START), len) };
            }
            (self.data.as_mut_ptr() as usize).wrapping_sub(START)
        }

        /// The row of the material `i` of those it was made of.
        pub fn row(&self, i: usize) -> [u32; 4] {
            let row = &self.rows[self.rows.len() - 1 - i];
            // SAFETY: a row, which the code under test writes by its address.
            std::array::from_fn(|k| unsafe { (&raw const row[k]).read_volatile() })
        }
    }

    #[test]
    fn a_material_has_its_row_by_name() {
        let mut t = Title::new(&[(7, [0, 5, 0, 0]), (9, [0, 6, 0, 0])], 6);
        // SAFETY: the data above has all of it.
        let m = unsafe { Materials::of(t.base()) }.unwrap();
        assert_eq!((m.program(7), m.program(9), m.program(8), m.rows().count()), (Some(5), Some(6), None, 2));
        assert_eq!(m.check(&[(7, 5)]), Ok(()));
        assert!(m.check(&[(7, 6)]).is_err());
        // A number past the last program.
        assert!(m.check(&[(7, 5), (9, 6)]).is_err());
        let mut none = Title::new(&[], 6);
        // SAFETY: as above.
        assert!(unsafe { Materials::of(none.base()) }.is_err());
    }

    #[test]
    fn the_programs_are_in_use_every_frame() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours, left to the process; the code and a `ret`.
        let f = unsafe {
            let f = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
            assert!(!f.is_null());
            std::ptr::copy_nonoverlapping(IN_USE_NOW.as_ptr(), f, IN_USE_NOW.len());
            f.add(IN_USE_NOW.len()).write(0xc3);
            f
        };
        let (mut a, mut b) = ([0u32; 16], [0u32; 16]);
        b[0] = 1;
        let (pa, pb) = (a.as_mut_ptr(), b.as_mut_ptr());
        // SAFETY: sets bits of the two arrays, by pointers in rdi and rsi to pointers to them.
        unsafe {
            std::arch::asm!("push rsi", "push rdi", "mov rsi, {b}", "mov rdi, {a}", "call {f}", "pop rdi", "pop rsi",
                a = in(reg) &raw const pa, b = in(reg) &raw const pb, f = in(reg) f, inout("rax") 0x6Bu64 => _, out("rcx") _, out("rdx") _);
        }
        let mut want = vec![0x6B, BATCH.into(), ALBEDO.into(), FREE[0].into(), FREE[1].into(), FREE[2].into(), FREE[3].into(), FREE[4].into(), FREE[5].into(), FREE[6].into()];
        want.sort_unstable();
        let on = |set: [u32; 16]| (0..512).filter(|i| set[i / 32] >> (i % 32) & 1 != 0).collect::<Vec<usize>>();
        assert_eq!(on(a), want);
        want.insert(0, 0);
        assert_eq!(on(b), want);
        assert_eq!(IN_USE.patches[0].1.len(), IN_USE.patches[0].2.len());
    }
}
