//! (local) How far and how fine each kind of thing shows in ray-traced reflections, changed while
//! the title runs (the menu's "Detail in reflections" rows, `LARP_RT_LOD_*`).
//!
//! What reflections show is the title's main ray-tracing structure (the one at `title+0x8527dc8`).
//! Its settings, 0x170 bytes at +0x140, are written by the level function `title+0x5c137b0` from
//! `bvh_quality`; what fills the structure reads a copy made at the start of every update
//! (`title+0x325f6c0`), what gathers for it reads them there. Read in build 1.0.2.1 (b99f876b), an object is in it when it passes three tests, each
//! with a number per kind of thing:
//!
//! - its distance;
//! - its apparent size: the angle of its bounding radius, in degrees (`title+0x55ab4f0`). It is what
//!   takes small things out: at the best level's 1.0 degree a thing of radius r is gone past 57 r,
//!   half a metre past 29 m, whatever its distance allows;
//! - for people and vehicles also a number of them with a model of their own; past it people are
//!   low stand-ins.
//!
//! People, vehicles and what people carry then get a level of detail by distance, from a table each.
//! Everything else keeps the one that was chosen when it was loaded (`title+0x52ecf70`), the best at
//! level 4 but for what its makers named another for; without that exception reflections look the same. (Plants:
//! [`super::plants`].)
//!
//! So a kind's row is one number k, the title's own at 1: distances and the tables times k, the angle
//! by k, the counts times k. The level function is reached by one jump, which goes through
//! [`level_written`]: it takes the title's numbers as they were just written, and ours go in their
//! place, again when a row changes (each a whole number the title reads whole; a change in the middle
//! of an update mixes the two for that one). `range` is what several kinds share: how far the detailed
//! structure goes, past which reflections see the one of stand-ins.
//!
//! What does not fit the title's own lists is left out in the order it comes, near things too ([`List`]): 16,384 objects and
//! 16,383 instance records a fill (the title's own 8,192, see [`super::records`]), 16,384 parts, 32,768 instances (now those a
//! hit can name, see [`super::list_room`]), and of what
//! moves 2,048 structures built. That order changes from fill to fill, so what is left out flickers (seen 2026-12-22 with
//! every row at 8 downtown: 11,000 records where there were 8,191, and the windows of a tower on and off). So a row above 1 starts at the title's own and goes up while the lists it fills
//! have room, and back down when one is nearly full ([`next`]). (Grass, which the title has none of, down to next to none.) Down is what is smallest and farthest, nothing near.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use larp_game::settings::RtKind;
use larp_gpu::console::Console;

use super::{read, write};

/// The main ray-tracing structure's pointer.
pub(super) const MAIN: usize = 0x0852_7DC8;
/// Its settings as the level function writes them, and in them the level.
const SETTINGS: usize = 0x140;
const LEVEL: usize = 0x128;
/// The level function, and the one jump to it.
const LEVEL_FN: usize = 0x05C1_37B0;
const LEVEL_JUMP: usize = 0x05C1_364D;
const LEVEL_JUMP_BYTES: [u8; 5] = [0xe9, 0x5e, 0x01, 0x00, 0x00];
/// The structure's outer distance, which the level function also puts here.
const OUTER: usize = 0x06AD_E5B0;
const OUTER_SETTING: usize = 0xF4;
/// Instructions that read or write the settings where this module does, as this build has them.
const KNOWN: [(usize, &[u8]); 3] = [
    // The level function: the near structure's distance, a second time.
    (0x05C1_392E, &[0xc5, 0xfa, 0x11, 0x87, 0x10, 0x01, 0x00, 0x00]),
    // The radius up to which rays walk the near structure.
    (0x0525_CDCD, &[0xc5, 0xfa, 0x10, 0x80, 0xe4, 0x00, 0x00, 0x00]),
    // The list of gathered objects against its limit.
    (0x0022_C3F0, &[0x8b, 0x81, 0x9c, 0x00, 0x00, 0x00, 0x3b, 0x81, 0x04, 0x01, 0x00, 0x00]),
];
/// How far a person behind the camera is kept in an interior: a load of the 15.0 that others share.
const BEHIND_INSIDE: (usize, [u8; 8]) = (0x04F2_B662, [0xc5, 0xfa, 0x10, 0x05, 0x16, 0x03, 0x23, 0x01]);
const BEHIND_INSIDE_METRES: f32 = 15.0;
/// One thing of a batch that is not a tree against the near structure's distance, squared, which is in xmm7 (rsi is the
/// structure): `test dil, 1; jne +4; vmovaps xmm0, xmm7`.
const BATCHED: (usize, [u8; 10]) = (0x0326_4F3F, [0x40, 0xf6, 0xc7, 0x01, 0x75, 0x04, 0xc5, 0xf8, 0x28, 0xc7]);

pub const SCALE_MIN: f32 = 0.25;
pub const SCALE_MAX: f32 = 8.0;

/// What a number is, and so what a row's k does to it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rule {
    /// The smallest angle seen, degrees.
    Angle,
    /// The same for things on walls and tables, by [`fine`].
    Fine,
    /// Metres, up to this many.
    Far(f32),
    /// The same for blades: below 1 they come in by the square, so that where the lists are full it is far ones that go and
    /// the small ones nearby stay.
    Blades(f32),
    /// Metres up to which a level of detail is kept. 512 and more is "always".
    Step,
    /// How many, up to this.
    Count(u32),
    /// The title's number, or ours in its place ([`own`]).
    Kept,
    /// Levels a person out of the picture is made coarser by.
    Coarser,
}

impl Rule {
    /// The title's number `was` for a row's `k`, both as their bits.
    fn at(self, was: u32, k: f32) -> u32 {
        let v = f32::from_bits(was);
        match self {
            Rule::Angle => (v / k).clamp(0.02, 8.0).to_bits(),
            Rule::Fine => (v / fine(k)).clamp(0.02, 8.0).to_bits(),
            Rule::Far(most) => (v * k).min(most.max(v)).to_bits(),
            Rule::Blades(most) => (v * k * k.min(1.0)).min(most.max(v)).to_bits(),
            Rule::Step if v < 512.0 => (v * k).min(511.0).to_bits(),
            Rule::Step => was,
            Rule::Count(most) => ((was as f32 * k).round() as u32).clamp(1, most.max(was)),
            Rule::Kept => was,
            Rule::Coarser => if k > 1.0 { 0 } else { was },
        }
    }

    /// Whether the title could have put `was` there.
    fn sane(self, was: u32) -> bool {
        let v = f32::from_bits(was);
        match self {
            Rule::Angle | Rule::Fine => (0.05..=8.0).contains(&v),
            Rule::Far(_) | Rule::Blades(_) => (0.0..=10_000.0).contains(&v),
            Rule::Step => (0.0..=1_024.0).contains(&v),
            Rule::Count(_) => was <= 1_024,
            Rule::Kept => (0.0..=64.0).contains(&v),
            Rule::Coarser => was <= 4,
        }
    }
}

/// How many times smaller a thing of [`RtKind::Objects`] may be for the row's `k`. The title takes 1 degree, 57 lines of a picture of 1440;
/// the street draws them down to 5. With half of it 166 of the 639 things within 60 m of a block of flats were missing in the glass, and
/// size was the only reason: lamps on walls and ceilings, cameras, boxes, signs (14 to 27 lines). At 2 it is a fifth, 11 lines; 1 is the title's.
fn fine(k: f32) -> f32 {
    if k > 1.0 { 1.0 + 4.0 * (k - 1.0) } else { k }
}

use RtKind::{Buildings, Grass, Objects, People, Plants, Range, Trees, Vehicles};

/// Each row's numbers, by where they are in the structure's settings.
const FIELDS: [(RtKind, usize, Rule); 39] = [
    (People, 0x04, Rule::Angle),
    // Behind the camera too: the title copies it for them (`title+0x3d83340`).
    (People, 0x6C, Rule::Far(512.0)),
    // Also how many fills hair is only bent before it is built again.
    (People, 0x70, Rule::Count(64)),
    (People, 0xD0, Rule::Coarser),
    (People, 0xC0, Rule::Step),
    (People, 0xC4, Rule::Step),
    (People, 0xC8, Rule::Step),
    (People, 0xCC, Rule::Step),
    // What they carry.
    (People, 0xB0, Rule::Step),
    (People, 0xB4, Rule::Step),
    // Their distance is 500 m, and the title takes no more than 512.
    (Vehicles, 0x10, Rule::Angle),
    (Vehicles, 0x80, Rule::Count(64)),
    (Vehicles, 0x90, Rule::Step),
    (Vehicles, 0x94, Rule::Step),
    (Vehicles, 0x98, Rule::Step),
    // Things that move or break, and the map's small ones.
    (Objects, 0x08, Rule::Fine),
    (Objects, 0x0C, Rule::Fine),
    // Batches of simple models that stand in for them.
    (Objects, 0x30, Rule::Fine),
    // Lamps, all of them and nothing else.
    (Objects, 0x20, Rule::Fine),
    // Cloth, and things with bones.
    (Objects, 0x5C, Rule::Far(300.0)),
    (Objects, 0x68, Rule::Far(300.0)),
    (Trees, 0x24, Rule::Angle),
    (Trees, 0x3C, Rule::Angle),
    // The side of the squares that keep only the biggest plant; 0 keeps them all.
    (Trees, 0x4C, Rule::Kept),
    // Moving in the wind: each is a structure built every frame.
    (Trees, WIND, Rule::Far(256.0)),
    // What is placed in batches, and each copy of an object that is drawn with others of its model; how far is `BATCHED`.
    (Plants, COPIES, Rule::Angle),
    (Grass, 0x54, Rule::Blades(256.0)),
    (Grass, 0x2C, Rule::Angle),
    (Buildings, 0x14, Rule::Angle),
    (Buildings, 0x18, Rule::Angle),
    (Buildings, 0x1C, Rule::Angle),
    (Buildings, 0x34, Rule::Angle),
    // The detailed structure's distance, twice; objects, plants and stand-ins; the detailed map;
    // the stand-ins kept past it; everything.
    (Range, 0xE4, Rule::Far(2_000.0)),
    (Range, 0x110, Rule::Far(2_000.0)),
    (Range, 0x40, Rule::Far(4_000.0)),
    (Range, 0x78, Rule::Far(4_000.0)),
    (Range, 0x11C, Rule::Far(4_000.0)),
    (Range, OUTER_SETTING, Rule::Far(9_000.0)),
    (Range, 0x74, Rule::Far(2_000.0)),
];

const KINDS: usize = 8;
/// In the order of [`RtKind`]'s numbers.
const KIND: [RtKind; KINDS] = [People, Vehicles, Objects, Trees, Plants, Buildings, Range, Grass];

/// Each row's k as its bits; 0 for [`RtKind::usual`].
static ASKED: [AtomicU32; KINDS] = [const { AtomicU32::new(0) }; KINDS];
/// What each row was last given, the same way.
static GIVEN: [AtomicU32; KINDS] = [const { AtomicU32::new(0) }; KINDS];
/// Numbers of ours that rows go from in place of the title's: where, and as bits.
static OWN: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new());
/// The title is the build these numbers were read in, and its level function comes by here.
static KNOWN_BUILD: AtomicBool = AtomicBool::new(false);
static BASE: AtomicUsize = AtomicUsize::new(0);
/// Floats of ours that the title's code reads ([`Ours`]); 0 without them.
static OURS: AtomicUsize = AtomicUsize::new(0);

/// What code of the title reads in place of its own constants.
#[repr(C)]
struct Ours {
    /// In place of the 15.0 of [`BEHIND_INSIDE`].
    behind_inside: f32,
    /// Times the squared distance of [`BATCHED`].
    batched: f32,
}

/// A row's number: how many times the title's own; `None` is [`RtKind::usual`].
pub fn ask(kind: RtKind, k: Option<f32>) {
    let bits = match k {
        // As good as 0, which is "none asked for" here.
        Some(0.0) if kind == Grass => f32::MIN_POSITIVE.to_bits(),
        Some(k) if k.is_finite() && k > 0.0 => k.clamp(SCALE_MIN, SCALE_MAX).to_bits(),
        _ => 0,
    };
    ASKED[kind as usize].store(bits, Relaxed);
}

/// Every row's k, 1 the title's own.
fn asked() -> [f32; KINDS] {
    std::array::from_fn(|i| k_of(&ASKED[i], KIND[i].usual()))
}

fn k_of(row: &AtomicU32, unset: f32) -> f32 {
    match row.load(Relaxed) {
        0 => unset,
        bits => f32::from_bits(bits),
    }
}

/// The number of [`COPIES`] is objects' as much as plants': the farther of the two.
const COPIES: usize = 0x28;

/// The k of the number at `at`, a field of `kind`'s, with these rows.
fn k_at(kind: RtKind, at: usize, rows: &[f32; KINDS]) -> f32 {
    let of = |kind: RtKind| rows[kind as usize];
    if at == COPIES { of(kind).max(fine(of(Objects))) } else { of(kind) }
}

/// What a row has now, as far as the lists have room.
pub(super) fn row(kind: RtKind) -> f32 {
    k_of(&GIVEN[kind as usize], 1.0)
}

/// What the picture's lens has distances of plants times, and up to which times there is room for that: 7.9 through a scope,
/// which with all plants real that far out is more than the list of parts holds.
static LENS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static ZOOM: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

/// The part of the lens's number `lens` that there is room for, never less than 1 for more than that.
pub(super) fn zoom(lens: f32) -> f32 {
    LENS.store(lens.to_bits(), Relaxed);
    lens.min(f32::from_bits(ZOOM.load(Relaxed)))
}

/// All of a structure's settings, in numbers of 32 bits.
pub(super) type Settings = [u32; 0x170 / 4];
/// The settings as the level function wrote them last, before anything of ours went in, and their structure.
static STOCK: Mutex<Option<(usize, Settings)>> = Mutex::new(None);

/// These settings of the main structure `main` with the title's numbers in all places of ours, if they are known
/// ([`super::two_struct`]).
pub(super) fn stock(main: usize, now: Settings) -> Option<Settings> {
    STOCK.lock().unwrap_or_else(|e| e.into_inner()).filter(|(of, _)| *of == main).map(|(_, stock)| with_stock(now, &stock))
}

fn with_stock(mut now: Settings, stock: &Settings) -> Settings {
    for (_, at, _) in FIELDS {
        now[at / 4] = stock[at / 4];
    }
    now
}

/// How far plants bend in the wind.
pub(super) const WIND: usize = 0x48;

/// Has a row go from this number at `at` of the settings, whatever the title has there.
pub(super) fn own(at: usize, number: f32) {
    OWN.lock().unwrap_or_else(|e| e.into_inner()).push((at, number.to_bits()));
}

/// The title's lists that leave out what does not fit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum List {
    /// Things gathered.
    Objects,
    /// Instances in the main structure.
    Instances,
    /// Instances with data for the shaders, of all structures of a fill: counted on past the end.
    Records,
    /// Parts of models, of all structures of a fill.
    Parts,
    /// Things seen by the picture, the shadows or rays: the title does not check the end of this one.
    Seen,
    /// Structures built or moved, and the corners of the ones that bend: a thing without one yet is left out.
    Builds,
    Corners,
}

impl List {
    const ALL: [List; 7] = [List::Objects, List::Instances, List::Records, List::Parts, List::Seen, List::Builds, List::Corners];

    /// Whether a row makes this list much fuller. Counted downtown (all of a list, and what a row at 8 added): of 4,600 records
    /// buildings 5,200, objects 1,600, bushes 1,200, vehicles and people 200 each, trees 70; of 8,200 instances bushes 13,100,
    /// objects 1,400; of 10,000 parts objects 2,100, vehicles 1,900, people 600. The range at 2: 600, 1,300 and 1,600, and
    /// it multiplies what the others add.
    fn filled_by(self, kind: RtKind) -> bool {
        match self {
            List::Objects | List::Records => matches!(kind, Objects | Plants | Buildings | Range),
            List::Instances => matches!(kind, Objects | Trees | Plants | Grass | Range),
            List::Parts => matches!(kind, People | Vehicles | Objects | Trees | Range),
            List::Builds | List::Corners => matches!(kind, People | Vehicles | Objects | Trees),
            List::Seen => true,
        }
    }

    /// Whether plants that stay real farther out in a zoomed picture fill it ([`zoom`]).
    fn filled_by_zoom(self) -> bool {
        matches!(self, List::Instances | List::Parts | List::Builds | List::Corners)
    }
}

/// How full the title's lists were, the most of some fills.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Load {
    /// Each list's, with how many go in.
    lists: [(u32, u32); List::ALL.len()],
    /// People and vehicles with a model of their own.
    people: u32,
    vehicles: u32,
    /// Bytes of the structures' memory.
    memory: u64,
}

/// The list of things seen (32 bytes each), its end pointer and how many it has room for.
const SEEN: usize = 0x0940_BFF0;
const SEEN_END: usize = 0x0957_F170;
const SEEN_ROOM: u32 = 47_500;

/// The call that sets a fill's counters of records and parts back, and what it calls. Seen from [`frame`] those two can be 0
/// every time (by the pool, 2026-12-22), so the lists are read ahead of it too.
const SET_BACK_CALL: usize = 0x0030_719E;
const SET_BACK: usize = 0x0030_71D0;

/// Ahead of [`SET_BACK`].
///
/// # Safety
/// The title's code runs into it through a thunk of [`larp_loader::callhook`].
unsafe extern "C" fn filled(_: *mut larp_loader::callhook::Regs) {
    let base = BASE.load(Relaxed);
    // The level function is running: next fill.
    let Ok(mut held) = HELD.try_lock() else { return };
    // SAFETY: the title's own pointer, and the counters of the structure taken.
    unsafe {
        if held.main != 0 && held.main == read::<usize>(base, MAIN) {
            held.load = held.load.most(Load::now(base, held.main));
            held.fill_done();
        }
    }
}

impl Load {
    /// # Safety
    /// `base` is the title's image and `main` its main structure.
    unsafe fn now(base: usize, main: usize) -> Load {
        // SAFETY: the title's own counters, by contract; read only.
        unsafe {
            Load {
                lists: List::ALL.map(|list| match list {
                    List::Objects => (read(main, 0x9C), read(main, 0x104)),
                    List::Instances => super::list_room::load(main),
                    List::Records => (u32::from(read::<u16>(base, 0x0840_6478)), super::records::room(base)),
                    // A few go in without a look at the end. (Half of it on the smaller console.)
                    List::Parts => (u32::from(read::<u16>(base, 0x0840_D918)), if larp_gpu::console::current() == Console::SeriesS { 8_188 } else { 16_380 }),
                    List::Seen => ((read::<usize>(base, SEEN_END).saturating_sub(base + SEEN) / 32).min(1 << 20) as u32, SEEN_ROOM),
                    List::Builds => (read(base, 0x0840_D8EC), if read::<u8>(base, 0x0842_07D8) == 0 { 384 } else { super::ultra_plus::work_limit() }),
                    List::Corners => (read(base, 0x0840_D90C), read(base, 0x0842_07DC)),
                }),
                people: read(main, 0x90),
                vehicles: read(main, 0x110),
                memory: read(base, 0x0840_DB10),
            }
        }
    }

    fn most(self, o: Load) -> Load {
        Load {
            lists: std::array::from_fn(|i| (self.lists[i].0.max(o.lists[i].0), o.lists[i].1)),
            people: self.people.max(o.people),
            vehicles: self.vehicles.max(o.vehicles),
            memory: self.memory.max(o.memory),
        }
    }

    /// How full a list is, in percent; over 100 is what did not fit.
    fn percent(&self, list: List) -> u32 {
        match self.lists[list as usize] {
            (_, 0) => 0,
            (n, of) => (u64::from(n) * 100 / u64::from(of)).min(1_000) as u32,
        }
    }

    /// The fullest of these lists.
    fn fullest(&self, lists: impl Fn(List) -> bool) -> u32 {
        List::ALL.into_iter().filter(|list| lists(*list)).map(|list| self.percent(list)).max().unwrap_or(0)
    }
}

/// Fills whose lists are judged together. As many go by first when a row was changed: it shows two or three fills later.
const LOOK: u32 = 4;
/// Percent from which a list is nearly full, and up to which it has room.
const NEARLY_FULL: u32 = 95;
const HAS_ROOM: u32 = 85;
/// Percent from which a list counts for the rows that add only a little to it, once the others are at the title's own.
const FOR_ALL: u32 = 92;
/// By how much a list is fuller for `range`: what is far away gets the room that nothing nearer asks for. And for the rows
/// that make room for a zoom.
const FAR_LAST: u32 = 15;

/// The least a row is held back to: the title's own, or ours in its place ([`own`]). It has no grass, so of that next to none.
fn least(kind: RtKind) -> f32 {
    if kind == Grass { 0.1 } else { 1.0 }
}

/// What a row that asks for `asked` gets after `has`, with the fullest of its lists at `full` percent: never less than `least`
/// for a full list, and up in steps that a list which has room can take.
fn next(has: f32, asked: f32, full: u32, least: f32) -> f32 {
    let most = asked.max(least);
    let has = has.clamp(least, most);
    // The last bit at once, else it would never end.
    let less = |by: f32| Some(least + (has - least) * by).filter(|k| *k > least * 1.02).unwrap_or(least);
    match full {
        100.. => less(80.0 / full as f32),
        NEARLY_FULL.. => less(0.93),
        HAS_ROOM.. => has,
        60.. => (has * 1.06).min(most),
        _ => (has * 1.25).min(most),
    }
}

const EMPTY: Load = Load { lists: [(0, 0); List::ALL.len()], people: 0, vehicles: 0, memory: 0 };

struct Held {
    /// The structure the numbers are of; 0 before the level function wrote them.
    main: usize,
    /// The title's own numbers, as bits, with ours in the place of some ([`own`]).
    title: [u32; FIELDS.len()],
    /// The k of each row they were last written with.
    wrote: [f32; KINDS],
    /// What each row may get, [`least`] and up.
    room: [f32; KINDS],
    /// What the lens may get for plants ([`zoom`]).
    zoom: f32,
    /// Fills since the lists were judged, and whether a row was changed then.
    fills: u32,
    moved: bool,
    /// The lists in those fills, and in the ones judged last.
    load: Load,
    shown: Load,
    /// For the log: when it was last written, and the fills since, with those that left something out.
    said: Option<Instant>,
    since: [u32; 2],
}

impl Held {
    const NEW: Held = Held { main: 0, title: [0; FIELDS.len()], wrote: [1.0; KINDS], room: [1.0; KINDS], zoom: 1.0, fills: 0, moved: false, load: EMPTY, shown: EMPTY, said: None, since: [0; 2] };
}

static HELD: Mutex<Held> = Mutex::new(Held::NEW);

/// Before the title runs.
///
/// # Safety
/// `base` is the mapped retail image; no title code runs yet.
pub(super) unsafe fn install(base: usize) {
    for (rva, bytes) in KNOWN {
        // SAFETY: the image's code, by contract; read only.
        let is = unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) };
        if is != bytes {
            tracing::warn!("reflections' detail: not adjustable: title+{rva:#x} is {is:02x?}, expected {bytes:02x?}");
            return;
        }
    }
    if std::env::var_os("LARP_RT_LOD_RANGE").is_some_and(|v| !v.is_empty()) {
        tracing::warn!("LARP_RT_LOD_RANGE is not used any more: LARP_RT_LOD_PEOPLE and LARP_RT_LOD_VEHICLES do that and more, as the F10 menu does");
    }
    BASE.store(base, Relaxed);
    // SAFETY: a call of the title's, compared before it is written.
    if let Err(e) = unsafe { larp_loader::callhook::redirect_call(base + SET_BACK_CALL, base + SET_BACK, filled) } {
        tracing::warn!("reflections' detail: not adjustable: title+{SET_BACK_CALL:#x}: {e}");
        return;
    }
    // SAFETY: a tail jump of the title's to a function of one number, compared before it is written.
    if let Err(e) = unsafe { larp_loader::jmp_site(base + LEVEL_JUMP, &LEVEL_JUMP_BYTES, level_written as *const () as usize) } {
        tracing::warn!("reflections' detail: not adjustable: title+{LEVEL_JUMP:#x}: {e}");
        return;
    }
    KNOWN_BUILD.store(true, Relaxed);
    // SAFETY: as this function's.
    if let Err(e) = unsafe { ours(base) } {
        tracing::warn!("reflections' detail: some distances stay the title's: {e}");
    }
}

/// Points two places of the title's code at floats of ours, which start as the title's.
///
/// # Safety
/// As [`install`].
unsafe fn ours(base: usize) -> Result<(), String> {
    let at = larp_loader::near_data(base + BATCHED.0, size_of::<Ours>()).map_err(|e| e.to_string())?;
    // SAFETY: a block of ours of that size.
    unsafe { (at as *mut Ours).write(Ours { behind_inside: BEHIND_INSIDE_METRES, batched: 1.0 }) };
    let mut errors = Vec::new();
    let (rva, old) = BEHIND_INSIDE;
    let mut new = old;
    match i32::try_from((at + std::mem::offset_of!(Ours, behind_inside)) as i64 - (base + rva + old.len()) as i64) {
        Ok(disp) => {
            new[4..].copy_from_slice(&disp.to_le_bytes());
            // SAFETY: a whole instruction of the same length, compared before it is written.
            if let Err(e) = unsafe { larp_loader::patch(base + rva, &old, &new) } {
                errors.push(format!("title+{rva:#x}: {e}"));
            }
        }
        Err(_) => errors.push(format!("title+{rva:#x}: too far")),
    }
    let stub = batched_stub(base + MAIN, at + std::mem::offset_of!(Ours, batched));
    // SAFETY: whole instructions entered at their first only; the stub does the same to the same registers.
    if let Err(e) = unsafe { larp_loader::call_stub(base + BATCHED.0, &BATCHED.1, &stub) } {
        errors.push(format!("title+{:#x}: {e}", BATCHED.0));
    }
    OURS.store(at, Relaxed);
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

/// [`BATCHED`], times our float when the structure is the main one (the sun's is filled by the same code).
fn batched_stub(main: usize, ours: usize) -> Vec<u8> {
    let mut c = vec![0x40, 0xf6, 0xc7, 0x01]; // test dil, 1
    c.extend([0x75, 0x23]); // jne to the ret
    c.extend([0xc5, 0xf8, 0x28, 0xc7]); // vmovaps xmm0, xmm7
    c.push(0x50); // push rax
    c.extend([0x48, 0xb8]); // mov rax, the main structure's pointer
    c.extend((main as u64).to_le_bytes());
    c.extend([0x48, 0x3b, 0x30]); // cmp rsi, [rax]
    c.extend([0x75, 0x0e]); // jne to the pop
    c.extend([0x48, 0xb8]); // mov rax, our float
    c.extend((ours as u64).to_le_bytes());
    c.extend([0xc5, 0xfa, 0x59, 0x00]); // vmulss xmm0, xmm0, [rax]
    c.push(0x58); // pop rax
    c.push(0xc3); // ret
    c
}

/// In place of the level function, at the one jump to it: runs it, then takes its numbers and puts ours in their place.
///
/// # Safety
/// The title calls it as it would the level function.
unsafe extern "C" fn level_written(level: u32) {
    let base = BASE.load(Relaxed);
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the function the jump went to, with its argument; then its structure, if there is one yet.
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(u32)>(base + LEVEL_FN)(level);
        let main = read::<usize>(base, MAIN);
        if main != 0 {
            *STOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some((main, read(main, SETTINGS)));
            held.take(main);
            held.write(base);
        }
    }
}

/// Once a frame, on the thread that asks for the settings.
///
/// # Safety
/// `base` is the title's image.
pub(super) unsafe fn frame(base: usize) {
    if !KNOWN_BUILD.load(Relaxed) {
        return;
    }
    // The level function is running: next frame.
    let Ok(mut held) = HELD.try_lock() else { return };
    // SAFETY: the title's own pointer.
    let main = unsafe { read::<usize>(base, MAIN) };
    if main == 0 || held.main != main {
        return;
    }
    // SAFETY: by contract; `main` is the structure's.
    unsafe {
        // The lists as they are here, which [`filled`] may not see full.
        held.load = held.load.most(Load::now(base, main));
        if held.given() != held.wrote {
            held.write(base);
        }
        held.log();
    }
}

impl Held {
    /// Each row's k as far as the lists have room.
    fn given(&self) -> [f32; KINDS] {
        let asked = asked();
        std::array::from_fn(|i| asked[i].min(self.room[i]))
    }

    /// The numbers the level function has just written.
    ///
    /// # Safety
    /// `main` is the main structure.
    unsafe fn take(&mut self, main: usize) {
        // SAFETY: by contract; the settings are 0x170 bytes, and every field is an aligned number of them.
        let (level, title) = unsafe { (read::<u32>(main + SETTINGS, LEVEL), FIELDS.map(|(_, at, _)| read::<u32>(main + SETTINGS, at))) };
        if level > 4 || FIELDS.iter().zip(title).any(|((.., rule), was)| !rule.sane(was)) {
            tracing::warn!(level, "reflections' detail: the structure's settings are not what they should be; nothing is changed");
            self.main = 0;
            return;
        }
        (self.main, self.title) = (main, title);
        for (at, number) in OWN.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            // Without the bigger pool a fill builds 1,024 structures, and what is over that is left out or stands still.
            if *at == WIND && !super::ultra_plus::doubled(level) {
                continue;
            }
            if let Some(i) = FIELDS.iter().position(|f| f.1 == *at) {
                self.title[i] = *number;
            }
        }
    }

    /// # Safety
    /// `base` is the title's image, and the structure taken is still its main one.
    unsafe fn write(&mut self, base: usize) {
        if self.main == 0 {
            return;
        }
        let k = self.given();
        let of = |kind: RtKind| k[kind as usize];
        for ((kind, at, rule), was) in FIELDS.into_iter().zip(self.title) {
            // At 1 it is the title's number to the bit.
            let k = k_at(kind, at, &k);
            let v = if k == 1.0 { was } else { rule.at(was, k) };
            // SAFETY: as in `take`: an aligned number, which the title reads whole.
            unsafe { write(self.main + SETTINGS, at, v) };
            if at == OUTER_SETTING {
                // SAFETY: a float of the title's.
                unsafe { write(base, OUTER, v) };
            }
        }
        let ours = OURS.load(Relaxed);
        if ours != 0 {
            // SAFETY: our own floats, which the title only loads.
            unsafe {
                write(ours, std::mem::offset_of!(Ours, behind_inside), BEHIND_INSIDE_METRES * of(People));
                write(ours, std::mem::offset_of!(Ours, batched), of(Plants) * of(Plants));
            }
        }
        for (given, k) in GIVEN.iter().zip(k) {
            given.store(k.to_bits(), Relaxed);
        }
        self.wrote = k;
    }

    /// A fill is done and in `load`.
    fn fill_done(&mut self) {
        self.since[0] += 1;
        self.since[1] += u32::from(self.load.fullest(|_| true) >= 100);
        self.fills += 1;
        if self.fills == LOOK && self.moved {
            self.load = EMPTY;
        } else if self.fills >= 2 * LOOK {
            self.shown = std::mem::replace(&mut self.load, EMPTY);
            self.fills = 0;
            let was = (self.given(), self.zoom);
            self.look();
            self.moved = (self.given(), self.zoom) != was;
        }
    }

    /// Gives each row more or less by how full its lists are.
    fn look(&mut self) {
        let (asked, given) = (asked(), self.given());
        // The rows that fill a list first; with those down to the title's own, every row.
        let for_all = List::ALL.map(|list| self.shown.percent(list) >= FOR_ALL && KIND.into_iter().all(|kind| !list.filled_by(kind) || given[kind as usize] < 1.05));
        // Plants that stay real farther out with the lens are what the street shows, a row above the title's own is more than that:
        // while the zoom is short of the lens those rows make room, and it only gives way once they have.
        let lens = f32::from_bits(LENS.load(Relaxed));
        let makes_room = |kind: RtKind, list: List| list.filled_by_zoom() && (list.filled_by(kind) || kind == Buildings && list == List::Parts);
        let more = KIND.into_iter().any(|kind| given[kind as usize] > 1.05 && List::ALL.into_iter().any(|list| makes_room(kind, list) && self.shown.percent(list) >= HAS_ROOM));
        let short = self.zoom < lens - 0.05;
        let zoomed = self.zoom > 1.05;
        let full = self.shown.fullest(List::filled_by_zoom);
        self.zoom = next(self.zoom, lens, if more { full.min(NEARLY_FULL - 1) } else { full }, 1.0);
        ZOOM.store(self.zoom.to_bits(), Relaxed);
        for ((kind, room), k) in KIND.into_iter().zip(&mut self.room).zip(asked) {
            // (Not grass for parts: 6,187 pieces of it had 83 among them, and a scope's picture fills that list with buildings alone.)
            let fills = |list: List| list.filled_by(kind) || for_all[list as usize] && !(kind == Grass && list == List::Parts);
            let full = if short && kind != Grass {
                self.shown.fullest(fills).max(self.shown.fullest(|list| makes_room(kind, list)) + FAR_LAST)
            } else if zoomed && kind == Grass {
                let shared = self.shown.fullest(|list| fills(list) && list.filled_by_zoom()).min(NEARLY_FULL - 1);
                shared.max(self.shown.fullest(|list| fills(list) && !list.filled_by_zoom()))
            } else {
                self.shown.fullest(fills)
            };
            *room = next(*room, k, if kind == Range { full + FAR_LAST } else { full }, least(kind));
        }
    }

    /// Says when rows are held back, once a minute at most; with [`logs`] everything, every ten seconds.
    fn log(&mut self) {
        let (now, given) = (Instant::now(), self.given());
        let short: Vec<RtKind> = KIND.into_iter().filter(|kind| self.held_back(*kind).is_some()).collect();
        let every = if logs() { 10 } else { 60 };
        if self.said.is_some_and(|t| now - t < Duration::from_secs(every)) || short.is_empty() && !logs() {
            return;
        }
        self.said = Some(now);
        let [fills, over] = std::mem::take(&mut self.since);
        let l = self.shown;
        let n = |list: List| l.lists[list as usize].0;
        let rows: Vec<String> = KIND.iter().filter(|kind| given[**kind as usize] != 1.0).map(|kind| format!("{kind:?} {:.1}", given[*kind as usize])).collect();
        tracing::info!(
            objects = n(List::Objects),
            instances = n(List::Instances),
            records = n(List::Records),
            parts = n(List::Parts),
            people = l.people,
            vehicles = l.vehicles,
            memory_mb = l.memory >> 20,
            builds = n(List::Builds),
            corners = n(List::Corners),
            seen = n(List::Seen),
            zoom = format_args!("{:.1} of {:.1}", self.zoom, f32::from_bits(LENS.load(Relaxed)).max(1.0)),
            fills,
            over,
            "reflections' detail: {} [{}]",
            if short.is_empty() { "all rows as asked" } else { "a list of the title's is nearly full, so these rows get less than they ask for" },
            rows.join(", ")
        );
    }

    /// What a row gets when that is less than it asks for because a list has no room.
    fn held_back(&self, kind: RtKind) -> Option<f32> {
        let (asks, gets) = (asked()[kind as usize], self.given()[kind as usize]);
        (gets < asks - 0.05 && self.shown.fullest(|_| true) >= HAS_ROOM - if kind == Range { FAR_LAST } else { 0 }).then_some(gets)
    }
}

/// `LARP_RT_LOD_LOG=1`: the lists' fills in the log every ten seconds.
fn logs() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_RT_LOD_LOG").is_ok_and(|v| v.trim() == "1"))
}

/// What a row comes to and how full the title's lists are, for the menu.
pub fn status(kind: RtKind) -> String {
    if !KNOWN_BUILD.load(Relaxed) {
        return "Not adjustable in this build of the game.".to_owned();
    }
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if held.shown == EMPTY {
        return String::new();
    }
    if let Some(gets) = held.held_back(kind) {
        return format!("Held at {gets:.1}x here: the game has no room for more in reflections.");
    }
    format!("The game's room for these in reflections is {}% used here.", held.shown.fullest(|list| list.filled_by(kind)).min(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_titles_settings_are_the_ones_now_but_for_what_is_ours() {
        let s = with_stock([1; 0x170 / 4], &[2; 0x170 / 4]);
        assert_eq!((s[COPIES / 4], s[WIND / 4], s[0x4C / 4]), (2, 2, 2));
        assert_eq!((s[LEVEL / 4], s.iter().filter(|n| **n == 2).count()), (1, FIELDS.len()));
    }

    /// A structure with the settings of the best level as the title writes them.
    fn title() -> Vec<u32> {
        let mut m = vec![0u32; 0x400 / 4];
        let mut f = |at: usize, v: f32| m[(SETTINGS + at) / 4] = v.to_bits();
        for at in (0x00..0x3C).step_by(4) {
            f(at, 1.0);
        }
        for (at, v) in [(0x3C, 0.75), (0x40, 600.0), (0x48, 48.0), (0x4C, 5.0), (0x54, 32.0), (0x5C, 64.0), (0x68, 64.0), (0x6C, 64.0), (0x74, 256.0), (0x78, 500.0)] {
            f(at, v);
        }
        for (at, v) in [(0x90, [16.0, 32.0, 64.0, 512.0]), (0xB0, [12.0, 24.0, 512.0, 12.0]), (0xC0, [12.0, 24.0, 36.0, 48.0])] {
            for (i, v) in v.into_iter().enumerate() {
                f(at + i * 4, v);
            }
        }
        for (at, v) in [(0xE4, 300.0), (0x110, 300.0), (0xF4, 3000.0), (0x11C, 600.0)] {
            f(at, v);
        }
        for (at, n) in [(0x70, 16), (0x80, 16), (LEVEL, 4)] {
            m[(SETTINGS + at) / 4] = n;
        }
        m
    }

    /// The rows are shared, so the tests that ask take turns.
    static TURN: Mutex<()> = Mutex::new(());

    /// Every row at the title's own, or at what it has at `default`.
    fn all(k: Option<f32>) {
        KIND.iter().for_each(|kind| ask(*kind, k));
    }

    /// A base from which the outer distance in the title's data is this number.
    fn data() -> (Box<u32>, usize) {
        let mut d = Box::new(3000.0f32.to_bits());
        let base = (&raw mut *d as usize).wrapping_sub(OUTER);
        (d, base)
    }

    #[test]
    fn the_kinds_are_in_the_order_of_their_numbers() {
        assert!(KIND.iter().enumerate().all(|(i, k)| *k as usize == i));
    }

    #[test]
    fn each_row_changes_its_own_numbers_and_gives_the_titles_back() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (d, base) = data();
        let mut m = title();
        let stock = m.clone();
        let main = m.as_mut_ptr() as usize;
        let mut h = Held { room: [SCALE_MAX; KINDS], ..Held::NEW };
        all(Some(1.0));
        let f = |m: &[u32], at: usize| f32::from_bits(m[(SETTINGS + at) / 4]);
        // SAFETY: the arrays above have every number that is touched.
        unsafe {
            h.take(main);
            h.write(base);
        }
        assert_eq!((h.main, &m), (main, &stock));
        for kind in KIND {
            ask(kind, Some(2.0));
            unsafe { h.write(base) };
            let theirs: Vec<usize> = FIELDS.iter().filter(|f| f.0 == kind || kind == Objects && f.1 == COPIES).map(|f| (SETTINGS + f.1) / 4).collect();
            for (i, (a, b)) in m.iter().zip(&stock).enumerate() {
                assert!(a == b || theirs.contains(&i), "{kind:?} changed +{:#x}", i * 4 - SETTINGS);
            }
            assert_ne!(m, stock, "{kind:?}");
            ask(kind, Some(1.0));
            unsafe { h.write(base) };
            assert_eq!(m, stock, "{kind:?}");
        }
        // The farther of the two rows.
        ask(Objects, Some(2.0));
        ask(Plants, Some(4.0));
        unsafe { h.write(base) };
        assert_eq!((f(&m, 0x08), f(&m, COPIES)), (0.2, 0.2));
        ask(Plants, Some(8.0));
        unsafe { h.write(base) };
        assert_eq!(f(&m, COPIES), 0.125);
        ask(Plants, Some(0.5));
        unsafe { h.write(base) };
        assert_eq!(f(&m, COPIES), 0.2);
        // What the rows have at `default`: a road barrier 43 m off, 0.91 degrees, is there.
        all(None);
        unsafe { h.write(base) };
        assert_eq!([0x04, 0x08, 0x10, COPIES, 0x30, 0x24, 0xE4].map(|at| f(&m, at)), [0.5, 0.2, 0.5, 0.2, 0.2, 1.0, 300.0]);
        all(Some(1.0));
        assert_eq!(f32::from_bits(*d), 3000.0);
        ask(People, Some(4.0));
        ask(Range, Some(2.0));
        unsafe { h.write(base) };
        assert_eq!((f(&m, 0x04), f(&m, 0x6C), f(&m, 0xC0), f(&m, 0xCC), m[(SETTINGS + 0x70) / 4]), (0.25, 256.0, 48.0, 192.0, 64));
        assert_eq!((f(&m, 0xE4), f(&m, 0x110), f(&m, 0xF4), f(&m, 0x4C)), (600.0, 600.0, 6000.0, 5.0));
        assert_eq!((row(People), row(Range), row(Trees)), (4.0, 2.0, 1.0));
        assert_eq!(f32::from_bits(*d), 6000.0);
        // The title wrote its numbers again, of another level, where one is what ours was.
        m.copy_from_slice(&stock);
        m[(SETTINGS + 0x6C) / 4] = 256.0f32.to_bits();
        unsafe {
            h.take(main);
            h.write(base);
        }
        assert_eq!((f(&m, 0x6C), f(&m, 0x04)), (512.0, 0.25));
        all(Some(1.0));
        unsafe { h.write(base) };
        assert_eq!((f(&m, 0x6C), f(&m, 0x04)), (256.0, 1.0));
        all(None);
    }

    #[test]
    fn a_structure_with_other_settings_is_left_alone() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (_d, base) = data();
        let mut m = vec![0u32; 0x400 / 4];
        ask(People, Some(2.0));
        let mut h = Held::NEW;
        // SAFETY: as above.
        unsafe {
            h.take(m.as_mut_ptr() as usize);
            h.write(base);
        }
        assert!(h.main == 0 && m.iter().all(|v| *v == 0));
        ask(People, None);
    }

    #[test]
    fn numbers_stay_in_order_and_in_bounds_at_every_step() {
        for k in [SCALE_MIN, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, SCALE_MAX] {
            for table in [[16.0f32, 32.0, 64.0, 512.0], [0.0, 8.0, 24.0, 512.0], [12.0, 24.0, 36.0, 48.0], [0.0, 4.0, 8.0, 12.0]] {
                let t = table.map(|v| f32::from_bits(Rule::Step.at(v.to_bits(), k)));
                assert!(t.windows(2).all(|w| w[0] < w[1] || w == [0.0, 0.0]), "{k}: {t:?}");
            }
            let angle = f32::from_bits(Rule::Angle.at(1.5f32.to_bits(), k));
            assert!((0.02..=8.0).contains(&angle));
            assert!((1..=64).contains(&Rule::Count(64).at(4, k)));
        }
        assert_eq!(Rule::Count(64).at(80, 2.0), 80);
        assert_eq!((Rule::Coarser.at(2, 1.0), Rule::Coarser.at(2, 1.5)), (2, 0));
    }

    #[test]
    fn a_row_takes_numbers_within_its_ends_only() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        for (k, is) in [(None, 2.0), (Some(f32::NAN), 2.0), (Some(0.0), 2.0), (Some(-1.0), 2.0), (Some(1.0), 1.0), (Some(0.1), SCALE_MIN), (Some(3.0), 3.0), (Some(99.0), SCALE_MAX)] {
            ask(Vehicles, k);
            assert_eq!(asked()[Vehicles as usize], is, "{k:?}");
        }
        ask(Vehicles, None);
    }

    #[test]
    fn a_row_goes_from_our_number_where_there_is_one() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (_d, base) = data();
        let mut m = title();
        let mut h = Held { room: [SCALE_MAX; KINDS], ..Held::NEW };
        own(0x4C, 0.0);
        own(0x54, 64.0);
        own(0x2C, 0.5);
        let get = |m: &[u32]| [0x4C, 0x54, 0x2C].map(|at| f32::from_bits(m[(SETTINGS + at) / 4]));
        for (k, is) in [(None, [0.0, 64.0, 0.5]), (Some(2.0), [0.0, 128.0, 0.25]), (Some(0.0), [0.0, 0.0, 8.0]), (Some(0.5), [0.0, 16.0, 1.0])] {
            ask(Grass, k);
            ask(Trees, k.map(|k| k * 2.0));
            // SAFETY: the arrays above have every number that is touched.
            unsafe {
                h.take(m.as_mut_ptr() as usize);
                h.write(base);
            }
            assert_eq!(get(&m).map(|v| (v * 1e6).round() / 1e6), is, "{k:?}");
            // As the level function leaves it.
            m = title();
        }
        ask(Grass, None);
        ask(Trees, None);
        OWN.lock().unwrap().clear();
    }

    #[test]
    fn a_row_goes_up_while_there_is_room_and_down_when_there_is_not() {
        for (has, asked, full, gets) in [
            (1.0, 8.0, 30, 1.25),
            (1.0, 8.0, 70, 1.06),
            (4.0, 8.0, 90, 4.0),
            (6.0, 8.0, 96, 5.65),
            (6.0, 8.0, 100, 5.0),
            // The farther over, the more at once.
            (6.0, 8.0, 160, 3.5),
            // No more than asked for, and less at once.
            (7.9, 8.0, 30, 8.0),
            (6.0, 2.0, 90, 2.0),
            // A row below the title's own takes nothing.
            (1.0, 0.5, 30, 1.0),
            (3.0, 1.0, 200, 1.0),
        ] {
            assert!((next(has, asked, full, 1.0) - gets).abs() < 1e-5, "{has} {asked} {full}: {}", next(has, asked, full, 1.0));
        }
        assert!((0..200).fold(8.0, |k, _| next(k, 8.0, 100, 1.0)) < 1.01);
        // Grass.
        let g = least(Grass);
        assert!((0..200).fold(1.0, |k, _| next(k, 1.0, 100, g)) == g && next(g, 1.0, 30, g) > g && (0..60).fold(g, |k, _| next(k, 1.0, 30, g)) == 1.0);
        assert_eq!((next(1.0, 0.0, 30, g), next(1.0, 0.5, 30, g)), (g, 0.5));
    }

    /// Fills of a place: a list's percent by what the rows were given two fills before. The most any was full from fill
    /// `from` on, and how often a row changed since.
    fn fills(h: &mut Held, n: u32, from: u32, place: impl Fn([f32; KINDS]) -> [f32; List::ALL.len()]) -> (u32, u32) {
        let mut late = [h.given(); 3];
        let (mut most, mut changes) = (0, 0);
        for i in 0..n {
            late.rotate_left(1);
            late[2] = h.given();
            h.load.lists = std::array::from_fn(|l| (h.load.lists[l].0.max((place(late[0])[l] * 10.0) as u32), 1_000));
            let now = place(late[0]).into_iter().fold(0.0, f32::max) as u32;
            h.fill_done();
            if i >= from {
                most = most.max(now);
                changes += u32::from(h.given() != late[2]);
            }
        }
        (most, changes)
    }

    #[test]
    fn no_list_runs_over_on_the_way_up_and_the_rows_come_to_rest() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        all(Some(8.0));
        // Downtown, as counted (`List::filled_by`): what each row adds, and what the range multiplies.
        let downtown = |k: [f32; KINDS]| {
            let more = |kind: RtKind, at_8: f32| (k[kind as usize] - 1.0) / 7.0 * at_8;
            let far = 1.0 + (k[Range as usize] - 1.0) * 0.4;
            let records = 26.0 + 2.0 * far + (more(Objects, 9.5) + more(Plants, 7.2) + more(Buildings, 31.6) + more(Vehicles, 1.2) + more(People, 1.1)) * far;
            let instances = 23.0 + 2.0 * far + (more(Plants, 40.0) + more(Objects, 4.4)) * far;
            let parts = 51.0 + 10.0 * far + (more(Vehicles, 11.5) + more(Objects, 12.8) + more(People, 3.8) + more(Buildings, 1.8)) * far;
            [records, instances, records, parts, 15.0, 25.0 + more(Vehicles, 14.0) + more(People, 10.0), 17.0]
        };
        let mut h = Held::NEW;
        let (most, _) = fills(&mut h, 600, 0, downtown);
        assert!((HAS_ROOM..100).contains(&most), "{most}");
        // What is near gets most of what it asks for, what is far away next to nothing.
        let k = h.given();
        assert_eq!(k[Buildings as usize], 8.0, "{k:?}");
        assert!([People, Vehicles, Objects, Trees, Plants].iter().all(|kind| k[*kind as usize] > 4.0) && k[Range as usize] < 1.5, "{k:?}");
        assert_eq!(fills(&mut h, 400, 0, downtown).1, 0, "the rows keep changing");
        // From a quiet place into town at once: right again within 80 fills, and at rest at the same in the end.
        let mut h = Held::NEW;
        fills(&mut h, 200, 0, |_| [20.0; List::ALL.len()]);
        assert_eq!(h.given(), [8.0; KINDS]);
        let (most, _) = fills(&mut h, 600, 80, downtown);
        assert!(most < 100, "{most}");
        assert!([People, Vehicles, Objects, Plants].iter().all(|kind| h.given()[*kind as usize] > 4.0) && h.given()[Range as usize] < 1.5, "{:?}", h.given());
        assert_eq!(fills(&mut h, 400, 0, downtown).1, 0, "the rows keep changing");
        all(Some(1.0));
        assert_eq!(h.given(), [1.0; KINDS]);
        all(None);
    }

    #[test]
    fn only_the_rows_that_fill_the_full_list_are_held_back() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        all(Some(8.0));
        ask(Buildings, None);
        let at_most = |h: &Held| KIND.into_iter().filter(|k| h.given()[*k as usize] == 8.0).collect::<Vec<_>>();
        // The woods: instances.
        let mut h = Held::NEW;
        fills(&mut h, 200, 0, |_| [30.0, 88.0, 30.0, 30.0, 5.0, 40.0, 20.0]);
        assert_eq!(at_most(&h), [People, Vehicles]);
        assert_eq!((h.held_back(Trees), h.held_back(People), h.held_back(Buildings)), (Some(1.0), None, None));
        // Records full with the rows that fill them at the title's own: people and vehicles too, who add a few.
        let mut h = Held::NEW;
        fills(&mut h, 200, 0, |_| [50.0, 30.0, 100.0, 30.0, 5.0, 40.0, 20.0]);
        // (Of the woods' full list only rows that fill it; grass goes with that one, not with records.)
        assert_eq!(h.given().map(|k| k <= 1.0), [true; KINDS]);
        all(None);
    }

    #[test]
    fn a_zoom_comes_before_rows_above_the_titles_own() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        all(Some(2.0));
        // Spot 9: 62 percent of the parts at the normal lens with four rows at 2, and 17 more for each time of the zoom.
        const FOUR: [RtKind; 4] = [People, Vehicles, Objects, Buildings];
        let parts = |h: &Held, lens: f32| 42.0 + 17.0 * (zoom(lens).max(1.0) - 1.0) + 5.0 * FOUR.map(|k| h.given()[k as usize] - 1.0).iter().sum::<f32>();
        let run = |h: &mut Held, lens: f32, times: u32, from: u32| {
            let (mut most, mut changes) = (0.0f32, 0);
            for i in 0..times {
                let (full, was) = (parts(h, lens), (h.given(), h.zoom));
                h.load = EMPTY;
                h.load.lists = List::ALL.map(|list| if list == List::Parts { (full as u32, 100) } else { (30, 100) });
                h.fill_done();
                if i >= from {
                    most = most.max(full);
                    changes += u32::from(was != (h.given(), h.zoom));
                }
            }
            (most, changes)
        };
        let mut h = Held::NEW;
        run(&mut h, 0.9, 200, 0);
        assert_eq!((h.given(), zoom(0.9), h.zoom), ([2.0; KINDS], 0.9, 1.0));
        // Room enough for all of a small zoom.
        let (most, changes) = run(&mut h, 2.0, 600, 400);
        assert!(most < 100.0 && changes == 0 && h.zoom == 2.0, "{most} {changes} {}", h.zoom);
        // The rows go down for a bigger one, and it gets all it asks for; the lists do not run over for long.
        let (most, changes) = run(&mut h, 3.5, 800, 400);
        assert!(most < 100.0 && changes == 0 && h.zoom > 3.3, "{most} {changes} {}", h.zoom);
        // More than there is: the rows at the title's own, and as much zoom as fits.
        let (most, changes) = run(&mut h, 7.9, 1200, 600);
        assert!(most < NEARLY_FULL as f32 && changes == 0 && h.zoom > 3.3 && h.zoom < 4.3, "{most} {changes} {}", h.zoom);
        assert_eq!(FOUR.map(|k| h.given()[k as usize]), [1.0; 4]);
        // A list that stays full of what no row has: all at the title's own, and grass, which has no part in it, as asked.
        let mut full = Held::NEW;
        fills(&mut full, 400, 0, |_| [30.0, 30.0, 30.0, 100.0, 5.0, 30.0, 30.0]);
        assert_eq!([People, Objects, Grass].map(|k| full.given()[k as usize]), [1.0, 1.0, 2.0]);
        // And away again at once with the lens, and the rows back.
        assert_eq!(zoom(1.0), 1.0);
        run(&mut h, 1.0, 400, 0);
        assert_eq!((h.zoom, zoom(7.9), h.given()), (1.0, 1.0, [2.0; KINDS]));
        all(None);
        LENS.store(1.0f32.to_bits(), Relaxed);
    }

    #[test]
    fn a_load_is_the_most_of_what_was_seen() {
        let mut l = EMPTY;
        l.lists = [(4_000, 8_192), (100, 32_768), (11_000, 8_191), (9_000, 16_380), (0, 0), (2_048, 2_048), (0, 0)];
        assert_eq!((l.percent(List::Records), l.percent(List::Parts), l.percent(List::Seen)), (134, 54, 0));
        let of = |kind| l.fullest(|list: List| list.filled_by(kind));
        assert_eq!((of(Buildings), of(Vehicles), of(Plants)), (134, 100, 134));
        let mut other = EMPTY;
        other.lists[0] = (5_000, 8_192);
        assert_eq!((l.most(other).lists[0], l.most(other).lists[2].0), ((5_000, 8_192), 11_000));
        assert!(List::ALL.iter().enumerate().all(|(i, list)| *list as usize == i));
    }

    /// The stub, run: `rsi`, `dil` and `xmm7` as the title has them.
    #[test]
    fn a_thing_of_a_batch_goes_farther_in_the_main_structure_only() {
        let main = 0x1234_5678usize;
        let ours = 4.0f32;
        let stub = batched_stub(&raw const main as usize, &raw const ours as usize);
        assert_eq!((stub.len(), stub[6 + 0x23], stub[26 + 0x0e]), (42, 0xc3, 0x58));
        let run = run_stub(&stub);
        // (the structure, dil, xmm0 before, xmm7) and xmm0 after.
        for (rsi, dil, before, near, after) in [(main, 0, 9.0f32, 100.0f32, 400.0f32), (main, 1, 9.0, 100.0, 9.0), (main + 8, 0, 9.0, 100.0, 100.0), (main + 8, 1, 9.0, 100.0, 9.0)] {
            assert_eq!(run(rsi, dil, before, near), after, "{rsi:#x} {dil}");
        }
    }

    /// `stub` in memory that runs, behind a call that sets the registers it reads and checks that `rax` is kept.
    fn run_stub(stub: &[u8]) -> impl Fn(usize, u32, f32, f32) -> f32 {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours, left to the process.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        // SAFETY: as above.
        unsafe { std::ptr::copy_nonoverlapping(stub.as_ptr(), at as *mut u8, stub.len()) };
        move |rsi, dil, before, near| {
            let (mut x0, mut a) = (before, 0x55usize);
            // SAFETY: the stub changes xmm0 and the flags. All registers by name, so that where it is can be in none it reads.
            unsafe {
                std::arch::asm!(
                    "call r11",
                    in("r11") at,
                    in("rsi") rsi,
                    inout("rax") a,
                    in("rdi") u64::from(dil),
                    inout("xmm0") x0,
                    in("xmm7") near,
                );
            }
            assert_eq!(a, 0x55);
            x0
        }
    }
}
