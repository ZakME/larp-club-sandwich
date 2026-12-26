//! (local) Trees and bushes in ray-traced reflections as they are on the street. Read in build 1.0.2.1 (b99f876b).
//!
//! The title places plants in batches, one kind of plant and up to a few hundred places each. A kind has up to four
//! versions, a model each, and past a distance a stand-in: two crossed cards. What reflections got of that was poorer in
//! four ways:
//!
//! - The models. A version has another model for rays, with a quarter of the triangles and big leaves; the structure's
//!   settings say which one is taken ([`MODELS`]).
//! - The version. It was the first one with a model for rays when the batch was loaded, near or far. Now it is the one the
//!   picture has at that distance ([`version`]), farther out by the row "Trees in reflections".
//! - The number. Of all plants in five by five metres only the biggest was kept, so a bush by a tree was gone. That is a
//!   number of the structure's settings, 0 for all of them ([`CELLS`]).
//! - The stand-ins. Plants become cards at their kind's distance, on the street times a number for the lens, in reflections
//!   without it. Now with it as far as there is room ([`lod::zoom`]), and with the row's. But the title loads a batch of real plants only near its own distance and
//!   has the batch of stand-ins for the same places at any, and one that is past that distance by our number but not
//!   loaded would leave a hole: a batch of stand-ins makes room only while its real one is there ([`Batches`]).
//!
//! And the glowing part of a lamp, a thing of its own with up to four versions too: reflections had the first at any
//! distance, the picture has the one of its distance (`title+0x5579e20`, with the lens and no other factor). Most look the
//! same; a street lantern's tube is a third bigger from afar, for a light that is a few pixels wide.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use larp_game::settings::RtKind;

use super::fixes::{Fix, give_back, left_stock};
use super::{lod, read, two_struct, write};

/// Which of a model's bits the main structure asks for, where it is made: `mov ecx, 0x2001` (0x20, rays) with the
/// picture's 0x01. (The sun's structure has its own.)
pub(super) const MODELS: Fix = Fix {
    name: "trees",
    without: "trees have the simple models in reflections",
    patches: &[(0x00CB_F9BD, &[0xb9, 0x01, 0x20, 0x00, 0x00], &[0xb9, 0x01, 0x01, 0x00, 0x00])],
};
/// Far plants are squares with a picture of the plant. They were put in as solid, and where the picture is empty the hit
/// program had only a guess at the light behind: pale tiles in place of palms. The last argument of the call that puts one
/// in is its flags, 0x04 for solid; with 0x02 a ray asks for the picture, which the reflection programs then do
/// (`larp-shader/src/emit/by_hash/code.rs`; without that they would be gone). The rays to lamps and the sun take them whole, by
/// `shaders/replace`, so without those files the cards stay solid. (One kind of ray for particles asks for the picture where there
/// is none, caf96a3229145fa6: a hit or none, far off.)
pub(super) const SQUARES: Fix = Fix {
    name: "palms",
    without: "far plants have pale squares round them in reflections",
    // `mov byte [rsp + 0x28], 4`
    patches: &[(0x0326_58E3, &[0xc6, 0x44, 0x24, 0x28, 0x04], &[0xc6, 0x44, 0x24, 0x28, 0x06])],
};
/// How far plants bend in the wind, in metres. The title has 48 for reflections, but 128 for what is in the sun's
/// structure too, so of two trees side by side one moved and one stood still.
pub(super) const WIND: f32 = 128.0;
/// The side, in metres, of the squares that keep one plant.
pub(super) const CELLS: f32 = 0.0;
/// The name of the rest in `LARP_RT_STOCK`.
const BUSHES: &str = "bushes";

/// The call that fills a structure, with the structure in rcx: the list of what is in it is complete.
pub(super) const FILL_CALL: usize = 0x016E_FAB6;
pub(super) const FILL: usize = 0x0326_1FD0;
/// The factor on a kind's distance, 1.0 for the title: `vmovss xmm2, [rip + ..]`, once for each plant, with the batch in rdx
/// and the structure in rsi. rax and the flags are free there.
const CARDS: (usize, [u8; 8]) = (0x0326_49B9, [0xc5, 0xfa, 0x10, 0x15, 0x17, 0x25, 0xd6, 0x02]);

/// The camera's place, and the number for its lens that the picture's distances are times: 1 without a zoom.
pub(super) const CAMERA: usize = 0x0840_D8D0;
const LENS: usize = 0x0A15_E128;
/// The structure's two lists, `(how many, where)`: 24 bytes each, the batch and a word with the version in bits 3 to 5.
pub(super) const LISTS: [(usize, usize); 2] = [(0x9C, 0xA0), (0xAC, 0xB0)];
pub(super) const ENTRY: usize = 24;
const VERSION_SHIFT: u32 = 3;
/// The number of the frame being made, which a draw handler has once it is up to date.
pub(super) const FRAME: usize = 0x077A_E494;
/// More than a list holds.
pub(super) const TOO_MANY: u32 = 1 << 15;

/// Of a draw handler: what it draws, the last version's number, the bits with "a plant" in one of them, its record, its
/// kind (a batch), its box (three floats at each), "stand-ins" in a word of flags, and what is known of its stand-ins.
pub(super) mod handler {
    pub const DRAWABLE: usize = 0x08;
    /// The frame it was brought up to date for, and its place among those drawn, -1 for none. The fill leaves out what is
    /// not of this frame or has no place.
    pub const FRAME: usize = 0x10;
    pub const PLACE: usize = 0xC0;
    pub const PLANT: (usize, u8) = (0x125, 0x80);
    pub const LAST: usize = 0x127;
    pub const RECORD: usize = 0x12E;
    pub const KIND: (usize, u8) = (0x138, 6);
    /// The kind of a lamp's glowing part. It has its middle where a batch has its box (`title+0x509a140`), nothing behind it.
    pub const LAMP: u8 = 9;
    pub const BOX: usize = 0x140;
    pub const STAND_INS: (usize, u8) = (0x2D0, 8);
    pub const CARD: usize = 0x320;
}
/// Of what it draws: a model for each version, and the distance each goes to.
const MODEL: usize = 0x50;
const DISTANCE: usize = 0x70;

/// A factor for every number a record can have. 0xffff is "no record".
const RECORDS: usize = 1 << 16;
/// Fills from when a batch of real plants came in, or their distance grew, until stand-ins make room: a model's structure is
/// built when it is first wanted, and what has none yet is left out.
const HANDOVER: usize = 8;

static BASE: AtomicUsize = AtomicUsize::new(0);
static BATCHES: Mutex<Option<Batches>> = Mutex::new(None);

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: as this function's.
    let models = unsafe {
        if super::records::files() == Some(true) {
            SQUARES.install(base);
        }
        MODELS.install(base)
    };
    two_struct::models(models);
    if left_stock(BUSHES) {
        return;
    }
    lod::own(0x4C, CELLS);
    lod::own(lod::WIND, WIND);
    BASE.store(base, Relaxed);
    // SAFETY: as this function's.
    match unsafe { hooks(base, models) } {
        // SAFETY: the same.
        Ok(()) => unsafe { two_struct::install(base) },
        Err(e) => tracing::warn!("reflections: trees and bushes become cards where the title has it: {e}"),
    }
}

/// Both or none.
///
/// # Safety
/// As [`install`].
unsafe fn hooks(base: usize, models: bool) -> Result<(), String> {
    let factors: &'static mut [f32] = Box::leak(vec![1.0; RECORDS].into_boxed_slice());
    let stub = cards_stub(base + lod::MAIN, factors.as_ptr() as usize);
    *BATCHES.lock().unwrap_or_else(|e| e.into_inner()) = Some(Batches::new(factors, models));
    // SAFETY: the image's code, by contract; read only.
    let call = unsafe { std::slice::from_raw_parts((base + FILL_CALL) as *const u8, 5) }.to_vec();
    // SAFETY: a call of the title's, compared before it is written; the hook reads what the fill reads right after.
    unsafe { larp_loader::callhook::redirect_call(base + FILL_CALL, base + FILL, before_fill) }.map_err(|e| format!("title+{FILL_CALL:#x}: {e}"))?;
    // SAFETY: a whole instruction entered at its first byte only; the stub loads the same register. On an error the call just
    // written gets its own bytes again.
    unsafe { larp_loader::call_stub(base + CARDS.0, &CARDS.1, &stub).map_err(|e| give_back(base, [(FILL_CALL, &call[..])].into_iter(), format!("title+{:#x}: {e}", CARDS.0))) }
}

/// [`CARDS`] with the factor of the batch, for the main structure; 1.0 for the sun's, which the same code fills.
fn cards_stub(main: usize, factors: usize) -> Vec<u8> {
    let mut c = vec![0x51, 0x48, 0xb8]; // push rcx; mov rax, the main structure's pointer
    c.extend((main as u64).to_le_bytes());
    c.extend([0x48, 0x3b, 0x30]); // cmp rsi, [rax]
    c.extend([0xb8, 0xff, 0xff, 0x00, 0x00]); // mov eax, 0xffff
    c.extend([0x75, 0x07]); // jne +7
    c.extend([0x0f, 0xb7, 0x82]); // movzx eax, word [rdx + the record]
    c.extend((handler::RECORD as u32).to_le_bytes());
    c.extend([0x48, 0xb9]); // mov rcx, the factors
    c.extend((factors as u64).to_le_bytes());
    c.extend([0xc5, 0xfa, 0x10, 0x14, 0x81]); // vmovss xmm2, [rcx + rax*4]
    c.extend([0x59, 0xc3]); // pop rcx; ret
    c
}

/// Ahead of [`FILL`].
///
/// # Safety
/// The title's code runs into it through a thunk of [`larp_loader::callhook`], with the structure in rcx.
unsafe extern "C" fn before_fill(regs: *mut larp_loader::callhook::Regs) {
    let base = BASE.load(Relaxed);
    // SAFETY: by contract; the title's own pointer and numbers.
    unsafe {
        let main = read::<usize>(base, lod::MAIN);
        if main == 0 || (*regs).rcx as usize != main {
            return;
        }
        let lens = Some(read::<f32>(base, LENS)).filter(|k| (0.05..=100.0).contains(k)).unwrap_or(1.0);
        let frame = read(base, FRAME);
        // (as the title gathered them: [`Batches::fill`] changes their versions)
        let titles = two_struct::plants(main, frame);
        if let Some(batches) = BATCHES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            batches.fill(main, frame, read(base, CAMERA), lod::zoom(lens), lod::row(RtKind::Trees));
            if let Some(titles) = titles
                && let Some(back) = two_struct::before(base, main, titles, batches.factors)
            {
                (*regs).ret = back as u64;
            }
        }
    }
}

/// The version the picture has of a plant `near` metres off whose versions go to these distances, times `k`.
fn version(distances: &[f32], k: f32, near: f32) -> usize {
    distances.iter().position(|d| d * k > near).unwrap_or(distances.len())
}

/// From a place to the nearest point of a box.
pub(super) fn nearest(at: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> f32 {
    (0..3).map(|i| (lo[i] - at[i]).max(at[i] - hi[i]).max(0.0).powi(2)).sum::<f32>().sqrt()
}

/// The batches of plants in the main structure, and up to which times their kind's distance each has real ones.
struct Batches {
    /// By record; 1 where none is written.
    factors: &'static mut [f32],
    written: Vec<u16>,
    /// Those with real plants, in the order of their stand-ins' record, and the fill each came in.
    real: Vec<(Places, u32)>,
    fills: u32,
    /// The factor in the last fills.
    before: [f32; HANDOVER],
    /// Whether the picture's models are there for every version.
    models: bool,
}

impl Batches {
    fn new(factors: &'static mut [f32], models: bool) -> Batches {
        Batches { factors, written: Vec::new(), real: Vec::new(), fills: 0, before: [1.0; HANDOVER], models }
    }

    /// Before a fill: each plant's version, and each batch's factor.
    ///
    /// # Safety
    /// `main` is the main structure, with its lists complete.
    unsafe fn fill(&mut self, main: usize, frame: u32, camera: [f32; 3], lens: f32, row: f32) {
        for record in self.written.drain(..) {
            self.factors[usize::from(record)] = 1.0;
        }
        self.fills = self.fills.wrapping_add(1);
        let factor = (lens.max(1.0) * row).max(1.0);
        let (mut real, mut cards) = (Vec::with_capacity(self.real.len() + 64), Vec::new());
        for (count, list) in LISTS {
            // SAFETY: the structure's list, by contract.
            let (count, list) = unsafe { (read::<u32>(main, count), read::<usize>(main, list)) };
            if list == 0 || count > TOO_MANY {
                continue;
            }
            for entry in (0..count as usize).map(|i| list + i * ENTRY) {
                // SAFETY: an entry of the list, whose draw handler the title reads right after this.
                unsafe {
                    let h = read::<usize>(entry, 0);
                    let has = |(at, bits): (usize, u8)| read::<u8>(h, at) & bits != 0;
                    if h == 0 || read::<u32>(h, handler::FRAME) != frame || read::<i32>(h, handler::PLACE) == -1 {
                        continue;
                    }
                    let kind = read::<u8>(h, handler::KIND.0);
                    // All versions of a lamp are for rays too, whatever [`MODELS`] is.
                    if kind == handler::LAMP {
                        let middle = read(h, handler::BOX);
                        choose(entry, h, nearest(camera, middle, middle), lens);
                    }
                    if kind != handler::KIND.1 || !has(handler::PLANT) {
                        continue;
                    }
                    let stand_ins = has(handler::STAND_INS);
                    if self.models && !stand_ins {
                        choose(entry, h, nearest(camera, read(h, handler::BOX), read(h, handler::BOX + 16)), lens * row);
                    }
                    let record = read::<u16>(h, handler::RECORD);
                    if record != u16::MAX && read::<usize>(h, handler::CARD) != 0 {
                        if stand_ins { &mut cards } else { &mut real }.push((Places::of(h), record));
                    }
                }
            }
        }
        real.sort_unstable_by_key(|(places, _)| places.card);
        for &(_, record) in &real {
            self.factors[usize::from(record)] = factor;
            self.written.push(record);
        }
        // Those of the last fill keep their time.
        let now = self.fills;
        let came: Vec<(Places, u32)> = real.iter().map(|&(places, _)| (places, places.find(&self.real).unwrap_or(now))).collect();
        let steady = self.before.iter().fold(factor, |least, k| least.min(*k));
        for (places, record) in cards {
            if places.find(&came).is_some_and(|came| now.wrapping_sub(came) >= HANDOVER as u32) {
                self.factors[usize::from(record)] = steady;
                self.written.push(record);
            }
        }
        self.real = came;
        self.before[now as usize % HANDOVER] = factor;
    }
}

/// Puts the version for something `near` metres off into an entry of the list.
///
/// # Safety
/// `entry` is one, and `h` its draw handler.
unsafe fn choose(entry: usize, h: usize, near: f32, k: f32) {
    // SAFETY: by contract; what it draws has four versions at most.
    unsafe {
        let (drawable, last) = (read::<usize>(h, handler::DRAWABLE), usize::from(read::<u8>(h, handler::LAST) & 3));
        if drawable == 0 || last == 0 {
            return;
        }
        let v = version(&read::<[f32; 3]>(drawable, DISTANCE)[..last], k, near);
        if read::<usize>(drawable, MODEL + 8 * v) != 0 {
            let word = read::<u64>(entry, 8);
            write(entry, 8, word & !(7 << VERSION_SHIFT) | (v as u64) << VERSION_SHIFT);
        }
    }
}

/// Where a batch's plants are: what is known of their stand-ins, and the box around them. The title's own link from real
/// plants to their stand-ins is in the map's things and not here. Checked against it at four places in the game: a batch and
/// its stand-ins have the same box to half a millimetre, and no other two with the same stand-ins are within 16 metres.
#[derive(Clone, Copy)]
struct Places {
    card: u64,
    corners: [[f32; 3]; 2],
}

impl Places {
    /// How far off a corner may be, in metres.
    const NEAR: f32 = 1.0;

    /// # Safety
    /// `h` is a batch's draw handler.
    unsafe fn of(h: usize) -> Places {
        // SAFETY: by contract. (The fourth number of a corner is anything.)
        unsafe { Places { card: read(h, handler::CARD), corners: [read(h, handler::BOX), read(h, handler::BOX + 16)] } }
    }

    fn same(&self, other: &Places) -> bool {
        self.card == other.card && self.corners.iter().flatten().zip(other.corners.iter().flatten()).all(|(a, b)| (a - b).abs() < Places::NEAR)
    }

    /// What `list`, in the order of `card`, has for these.
    fn find<T: Copy>(&self, list: &[(Places, T)]) -> Option<T> {
        let from = list.partition_point(|(p, _)| p.card < self.card);
        list[from..].iter().take_while(|(p, _)| p.card == self.card).find(|(p, _)| p.same(self)).map(|&(_, is)| is)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plant_has_the_version_of_its_distance() {
        let tree = [20.0, 30.0, 40.0];
        for (k, near, is) in [(1.0, 0.0, 0), (1.0, 19.9, 0), (1.0, 20.0, 1), (1.0, 35.0, 2), (1.0, 40.0, 3), (2.0, 39.0, 0), (8.0, 319.0, 2), (0.5, 15.0, 2)] {
            assert_eq!(version(&tree, k, near), is, "{k} {near}");
        }
        assert_eq!((version(&tree[..1], 1.0, 25.0), version(&[], 1.0, 25.0)), (1, 0));
        assert_eq!(nearest([1.0, 5.0, 0.0], [0.0; 3], [2.0; 3]), 3.0);
        assert_eq!(nearest([1.0, 1.0, 1.0], [0.0; 3], [2.0; 3]), 0.0);
        assert_eq!(nearest([-3.0, 6.0, 1.0], [0.0; 3], [2.0; 3]), 5.0);
    }

    const FRAME_NOW: u32 = 1234;

    /// Draw handlers and a structure with a list of them.
    struct Place {
        handlers: Vec<Box<[u64; 0x340 / 8]>>,
        list: Vec<[u64; 3]>,
        main: Box<[u64; 0x100 / 8]>,
        drawable: Box<[u64; 0x100 / 8]>,
        batches: Batches,
    }

    impl Place {
        fn new() -> Place {
            let mut drawable = Box::new([0u64; 0x100 / 8]);
            let d = (&raw mut *drawable).cast::<u8>();
            // SAFETY: within the array.
            unsafe {
                for (i, m) in [20.0f32, 30.0, 40.0].into_iter().enumerate() {
                    d.add(DISTANCE + 4 * i).cast::<f32>().write(m);
                }
                for v in [0, 1, 3] {
                    d.add(MODEL + 8 * v).cast::<u64>().write(1);
                }
            }
            Place { handlers: Vec::new(), list: Vec::new(), main: Box::new([0; 0x100 / 8]), drawable, batches: Batches::new(Box::leak(vec![1.0; RECORDS].into_boxed_slice()), true) }
        }

        /// A batch `metres` off along x with that record; returns its place in the list.
        fn add(&mut self, metres: f32, record: u16, stand_ins: bool) -> usize {
            let mut h = Box::new([0u64; 0x340 / 8]);
            let (at, junk) = ((&raw mut *h).cast::<u8>(), f32::from(record));
            // SAFETY: within the array.
            unsafe {
                at.add(handler::DRAWABLE).cast::<u64>().write(&raw const *self.drawable as u64);
                at.add(handler::FRAME).cast::<u32>().write(FRAME_NOW);
                at.add(handler::PLANT.0).write(0x80);
                at.add(handler::LAST).write(if stand_ins { 0 } else { 3 });
                at.add(handler::RECORD).cast::<u16>().write(record);
                at.add(handler::KIND.0).write(6);
                at.add(handler::BOX).cast::<[f32; 8]>().write([metres + junk * 1e-4, -1.0, -1.0, junk, metres + 5.0, 1.0, 1.0, -junk]);
                at.add(handler::STAND_INS.0).write(if stand_ins { 0x6e } else { 0x62 });
                at.add(handler::CARD).cast::<u64>().write(77);
            }
            self.list.push([at as u64, 0x28009, 5]);
            self.handlers.push(h);
            self.list.len() - 1
        }

        fn fill(&mut self, lens: f32, row: f32) {
            let m = (&raw mut *self.main).cast::<u8>();
            // SAFETY: the lists and arrays above.
            unsafe {
                m.add(0x9C).cast::<u32>().write(self.list.len() as u32);
                m.add(0xA0).cast::<u64>().write(self.list.as_mut_ptr() as u64);
                self.batches.fill(m as usize, FRAME_NOW, [0.0; 3], lens, row);
            }
        }

        fn version(&self, i: usize) -> u64 {
            // SAFETY: the entry, as the fill wrote it.
            unsafe { (&raw const self.list[i][1]).read_volatile() }
        }
    }

    #[test]
    fn each_batch_gets_its_version_and_nothing_else_of_its_word_changes() {
        let mut p = Place::new();
        let (near, mid, far, card) = (p.add(10.0, 1, false), p.add(25.0, 2, false), p.add(90.0, 3, false), p.add(90.0, 4, true));
        p.fill(1.0, 1.0);
        assert_eq!([near, mid, far, card].map(|i| p.version(i)), [0x28001, 0x28009, 0x28019, 0x28009]);
        // Farther by the row and by the lens; version 2 has no model here, so what was there stays.
        p.fill(1.0, 2.0);
        assert_eq!(p.version(mid), 0x28001);
        p.fill(3.0, 1.0);
        assert_eq!((p.version(mid), p.version(far)), (0x28001, 0x28019));
        p.batches.models = false;
        p.fill(100.0, 1.0);
        assert_eq!(p.version(far), 0x28019);
    }

    #[test]
    fn a_lamp_gets_the_version_of_its_middle_and_no_row() {
        let mut p = Place::new();
        let (near, far) = (p.add(10.0, 1, false), p.add(24.0, 2, false));
        for h in &mut p.handlers {
            let at = (&raw mut **h).cast::<u8>();
            // SAFETY: within the array. No plant, and behind its middle there is no box.
            unsafe {
                at.add(handler::PLANT.0).write(0);
                at.add(handler::KIND.0).write(handler::LAMP);
                at.add(handler::BOX + 16).cast::<[f32; 4]>().write([f32::NAN; 4]);
            }
        }
        p.batches.models = false;
        p.fill(1.0, 8.0);
        assert_eq!([near, far].map(|i| p.version(i)), [0x28001, 0x28009]);
        // Farther with the lens; it has no factor for cards.
        p.fill(1.3, 1.0);
        assert_eq!(p.version(far), 0x28001);
        assert_eq!((p.batches.factors[1], p.batches.factors[2]), (1.0, 1.0));
    }

    #[test]
    fn cards_make_room_only_for_real_plants_that_are_there() {
        let mut p = Place::new();
        p.add(50.0, 1, false);
        p.add(50.0, 2, true);
        p.add(300.0, 3, true);
        p.add(120.0, 0xffff, false);
        let of = |p: &Place| [1usize, 2, 3, 0xffff].map(|r| p.batches.factors[r]);
        // At the title's own nothing is other than its 1.0.
        p.fill(0.9, 1.0);
        assert_eq!(of(&p), [1.0; 4]);
        // The real ones at once, their stand-ins a few fills later; those without real ones never.
        p.fill(1.0, 4.0);
        assert_eq!(of(&p), [4.0, 1.0, 1.0, 1.0]);
        (0..HANDOVER).for_each(|_| p.fill(1.0, 4.0));
        assert_eq!(of(&p), [4.0, 4.0, 1.0, 1.0]);
        // A zoom.
        p.fill(2.0, 4.0);
        assert_eq!(of(&p), [8.0, 4.0, 1.0, 1.0]);
        // Less far: both at once.
        p.fill(1.0, 1.5);
        assert_eq!(of(&p), [1.5, 1.5, 1.0, 1.0]);
        // The real ones are gone: the stand-ins are back at once, and wait again when they come back.
        let gone = p.list.remove(0);
        p.fill(1.0, 4.0);
        assert_eq!(of(&p), [1.0; 4]);
        p.list.push(gone);
        (0..HANDOVER).for_each(|_| p.fill(1.0, 4.0));
        assert_eq!(of(&p), [4.0, 1.0, 1.0, 1.0]);
        p.fill(1.0, 4.0);
        assert_eq!(of(&p), [4.0, 4.0, 1.0, 1.0]);
    }

    #[test]
    fn other_things_and_a_broken_list_are_left_alone() {
        let mut p = Place::new();
        let i = p.add(10.0, 1, false);
        // Not of this frame.
        p.handlers[0][handler::FRAME / 8] -= 1;
        p.fill(4.0, 4.0);
        assert_eq!((p.version(i), p.batches.factors[1]), (0x28009, 1.0));
        p.handlers[0][handler::FRAME / 8] += 1;
        // A prop.
        p.handlers[0][handler::PLANT.0 / 8] &= !(0xff << (handler::PLANT.0 % 8 * 8));
        p.fill(4.0, 4.0);
        assert_eq!((p.version(i), p.batches.factors[1]), (0x28009, 1.0));
        p.main[0xA0 / 8] = 0;
        // SAFETY: the structure above.
        unsafe { p.batches.fill(&raw const *p.main as usize, FRAME_NOW, [0.0; 3], 1.0, 1.0) };
    }

    /// The stub, run: `rsi` the structure, `rdx` the batch.
    #[test]
    fn the_title_reads_the_factor_of_the_batch() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        let main = 0x1234_5678usize;
        let mut factors = vec![1.0f32; RECORDS];
        factors[300] = 4.0;
        let mut batch = [0u16; 0x140 / 2];
        batch[handler::RECORD / 2] = 300;
        let stub = cards_stub(&raw const main as usize, factors.as_ptr() as usize);
        // The jump past the load of the record.
        assert_eq!((stub[19], stub[21 + 7], stub[21 + 8]), (0x75, 0x48, 0xb9));
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        // SAFETY: as above.
        unsafe { std::ptr::copy_nonoverlapping(stub.as_ptr(), at as *mut u8, stub.len()) };
        for (rsi, is) in [(main, 4.0f32), (main + 1, 1.0)] {
            let (mut x, mut c) = (0.0f32, 0x77usize);
            // SAFETY: the stub changes rax, xmm2 and the flags.
            unsafe {
                std::arch::asm!("push rsi", "mov rsi, r10", "call r11", "pop rsi", "vmovaps xmm0, xmm2",
                    in("r10") rsi, in("r11") at, out("rax") _, inout("rcx") c, in("rdx") batch.as_ptr(), inout("xmm0") x, out("xmm2") _);
            }
            assert_eq!((x, c), (is, 0x77));
        }
    }
}
