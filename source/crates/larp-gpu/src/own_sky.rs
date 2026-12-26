//! The reflections' own sky: the title's sky cube once more, finer, with a plain mean of the clouds' light.
//!
//! The title keeps the sky with its clouds as a cube (128 x 128 a face, a texel is 23 pixels of the street wide). `CS_SkyRadianceCache_Camera_Gather`
//! marches through the clouds for a quarter of its texels a frame, with a random step; `.._Reconstruct` takes them into a mean over time and
//! `.._BlurAndApply` smooths that and lays it over the far sky. The smoothing goes back into the mean every frame. In glass that is a soft smear
//! where the street has a cloud with its edges.
//!
//! The street does not show this cube, but it is lit by it: the rays of its screen probes that meet nothing read it, and the probes of the light
//! around and all that lights a ray's hit. So the title's cube stays the title's. Here all three programs run a second time behind the title's
//! own runs ([`Writer`]), into textures of ours, with five things other:
//! - 512 texels a face ([`SIZES`]). The march is by direction and takes its step from the clouds, not from the texel, so it is the same sky, sampled finer.
//! - Steps of 50 m. The program has them for the frame it looks at every texel; for a quarter of the texels it takes 150 to 300 m, and steps over
//!   the thin and bright parts: up to a sixth of the light near the sun is lost, and a ray hits a cloud or misses it, which is most of the grain.
//! - The random step has the sun's place in it too. The title's comes from a count that goes round every 16 frames: a texel sees a handful of
//!   steps over and over, and its mean never gets rid of their grain. With ever new ones it does.
//! - Plain means. The title's weigh a sample with 1/(1+light), which keeps single bright ones out and with them the light of thin clouds in the sun.
//! - No smoothing: there is no grain left to need it.
//!
//! Only the three programs that give a reflection the sky ([`READERS`]) read ours. What a reflection's ray hits is lit by the title's cube, as the
//! same thing is in the street.
//!
//! It starts from the first rays alone, and until [`SEED`] whole frames are done reflections read the title's cube. One run of the title's without
//! ours behind it and all begins again.
//!
//! `own_sky` in `live/switch.txt`: 0 the title's cube, 2 ours with 1024 texels a face, 3 ours with the title's smoothing (plain weights), else ours. With 0
//! nothing reads ours from the next program on, and a few frames later ([`STOP`]) nothing runs.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::descriptor::View;
use crate::descriptor::host::HostHeap;
use crate::object::This;
use crate::pipeline::rewrite::Rewrite;

/// What of ours a program is shown: which of [`PUTS`] from bit 24, and the view heap's slot of our first view. (A list's state holds one, and
/// has no room for more.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Views(NonZeroU32);

/// One of our views in place of the title's: the table, the entry, which view.
type Put = (u8, u16, u8);

impl Views {
    fn new(puts: &'static [Put], first: u32) -> Option<Self> {
        let which = PUTS.iter().position(|p| *p == puts)? as u32 + 1;
        NonZeroU32::new(which << 24 | first).filter(|_| first < 1 << 24).map(Self)
    }
}

/// What a program is shown in table `table`: entries and the view heap's slots for them.
pub(crate) fn puts(views: Option<Views>, table: u8) -> impl Iterator<Item = (usize, u32)> {
    let (puts, first) = views.map_or((&[][..], 0), |v| (PUTS[(v.0.get() >> 24) as usize - 1], v.0.get() & 0xff_ffff));
    puts.iter().filter(move |p| p.0 == table).map(move |p| (usize::from(p.1), first + u32::from(p.2)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Writer {
    Gather,
    Reconstruct,
    Blur,
}

/// The title's faces, and ours.
const TITLE: u32 = 128;
const SIZES: [u32; 2] = [512, 1024];
/// A frame looks at one texel of so many by so many (what the rays go into has no room for more), and a group does so many by so many.
const STRIDE: u32 = 2;
const GROUP: u32 = 8;

const GATHER_HASH: &str = "cf7a9d328289d2a8";
const RECONSTRUCT_HASH: &str = "bf59ac28a62312e6";
const BLUR_HASH: &str = "7ec32976ba4a1227";

/// CS_SkyRadianceCache_Camera_Gather for faces of another size, with a new random step every frame.
macro_rules! gather {
    ($size:expr) => {
        Rewrite {
            hash: GATHER_HASH,
            len: 9664,
            words: &[
                (0xb4, 0xD569_0002, 0x3404_0281), // v_lshlrev_b32 v2, 1, v1 (was v_mul_lo_u32 v2, s33, v1, with s33 the stride)
                (0xb8, 0x0002_0221, 0xB020_0000 | $size), // s_movk_i32 s32, the size
                (0x260, 0xBF07_8121, 0xBF07_8221), // s_cmp_lg_u32 s33, 2 (was 1): the steps of the whole look, which is 50 m
                (0x598, 0xBE82_03FF, 0xF420_02E6), // s_buffer_load_dword s11, s[76:79], 0x7d0: the sun's place, which moves every frame
                (0x59c, 0x00C0_83C5, 0xFA00_07D0), // (was s_mov_b32 s2, 0x00c083c5)
                (0x5bc, 0x93D6_FF02, 0xBED6_03FF), // s_mov_b32 s86, 0x00c083c5
                (0x5c0, 0x0018_0000, 0x00C0_83C5), // (was the low 24 bits of s2)
                (0x5d4, 0x938A_FF0A, 0x890A_0B0A), // s_xor_b32 s10, s10, s11
                (0x5d8, 0x0018_0000, 0xBF80_0000), // s_nop (was its low 24 bits; the product after it is used by those alone)
            ],
        }
    };
}
const GATHER: [Rewrite; 2] = [gather!(SIZES[0]), gather!(SIZES[1])];
/// CS_SkyRadianceCache_Camera_Reconstruct with a plain mean: three weights of 1/(1+light) are 1. It asks nowhere for the size.
const RECONSTRUCT: Rewrite = Rewrite {
    hash: RECONSTRUCT_HASH,
    len: 1152,
    words: &[
        (0x1b8, 0x7E24_5506, 0x7E24_02F2), // v_mov_b32 v18, 1.0 (was v_rcp_f32 v18, v6)
        (0x1c0, 0x7E26_5509, 0x7E26_02F2), // v_mov_b32 v19, 1.0 (was v_rcp_f32 v19, v9)
        (0x2c0, 0x7E16_5502, 0x7E16_02F2), // v_mov_b32 v11, 1.0 (was v_rcp_f32 v11, v2)
    ],
};
/// The same with nothing of the frames before, as the title has it when its history is of no use: each texel takes the ray next to it.
const FIRST: Rewrite = Rewrite {
    hash: RECONSTRUCT_HASH,
    len: 1152,
    words: &[
        (0x1b8, 0x7E24_5506, 0x7E24_02F2),
        (0x1c0, 0x7E26_5509, 0x7E26_02F2),
        (0x214, 0xF420_000E, 0xBE80_0380), // s_mov_b32 s0, 0 (was s_buffer_load_dword s0, s[28:31], 0xb3c: how much the history counts)
        (0x218, 0xFA00_0B3C, 0xBF80_0000), // s_nop
        (0x2c0, 0x7E16_5502, 0x7E16_02F2),
    ],
};
/// CS_SkyRadianceCache_Camera_BlurAndApply for faces of another size, where a texel looks at itself alone and not at the ones around it.
macro_rules! alone {
    ($size:expr) => {
        Rewrite {
            hash: BLUR_HASH,
            len: 1984,
            words: &[
                (0x60, 0xBEB8_03C1, 0xBEB8_0380),         // the first row is 0 (was -1)
                (0x88, 0xF420_0258, 0xB009_0000 | $size), // s_movk_i32 s9, the size (was s_buffer_load_dword s9, s[48:51], 0xaf0)
                (0x8c, 0xFA00_0AF0, 0xBF80_0000),         // s_nop
                (0xf8, 0xBF88_002D, 0xBF82_002D),         // the neighbours are jumped over always (was: with no lane left)
                (0x2a8, 0xBF88_002D, 0xBF82_002D),        // the same on the other side
                (0x368, 0xBF06_8238, 0xBF06_8138),        // the last row is 0 (was 1)
            ],
        }
    };
}
const ALONE: [Rewrite; 2] = [alone!(SIZES[0]), alone!(SIZES[1])];
/// The title's smoothing with a plain mean of the texels around: its three weights of 1/(1+light) are 1. How far it reaches (in texels) and how much
/// each place counts stay the title's.
const BLUR: Rewrite = Rewrite {
    hash: BLUR_HASH,
    len: 1984,
    words: &[
        (0x88, 0xF420_0258, 0xB009_0000 | SIZES[0]),
        (0x8c, 0xFA00_0AF0, 0xBF80_0000),
        (0x188, 0x7E2E_5515, 0x7E2E_02F2), // v_mov_b32 v23, 1.0 (was v_rcp_f32 v23, v21)
        (0x25c, 0x7E2E_5515, 0x7E2E_02F2), // the same for the neighbours after it
        (0x338, 0x7E28_5514, 0x7E28_02F2), // v_mov_b32 v20, 1.0 (was v_rcp_f32 v20, v20)
    ],
};
/// What runs, by [`Card`] and switch.
const PROGRAMS: [&Rewrite; 7] = [&GATHER[0], &GATHER[1], &FIRST, &RECONSTRUCT, &ALONE[0], &ALONE[1], &BLUR];

/// CS_RayMiss, CS_DeferredFallbacksAlpha_SkyProbe for glass whose pixel got no ray, and the pass of the second reflections, whose rays may
/// meet nothing as well (`second_ray.hlsli`, `second_nothing`): what they read the cube by.
const READERS: [&str; 3] = ["06bb6e728c7c99bf", "b7953a05b189dfc1", crate::mirror::PASS];
const READ: Put = (0, 126, CUBE);

/// Our views, in the order of their slots.
const NEW_CLEAR: u8 = 0;
const NEW_LIGHT: u8 = 1;
const NEW_CLEAR_W: u8 = 2;
const NEW_LIGHT_W: u8 = 3;
const OLD_CLEAR: u8 = 4;
const OLD_LIGHT: u8 = 5;
const OLD_CLEAR_W: u8 = 6;
const OLD_LIGHT_W: u8 = 7;
const CUBE: u8 = 8;
const CUBE_W: u8 = 9;
const RAYS_LIGHT: u8 = 10;
const RAYS_CLEAR: u8 = 11;
const RAYS_LIGHT_W: u8 = 12;
const RAYS_CLEAR_W: u8 = 13;
const VIEWS: u32 = 14;
/// The view heap's slots never handed out (`crate::descriptor::host`, past the light cache's): the views of each size.
pub(crate) const SLOTS: u32 = VIEWS * SIZES.len() as u32;

/// Gather writes the light by two names (3 for words, 4 for a form this build does not take) and the clearness.
const GATHERS: &[Put] = &[(1, 3, RAYS_LIGHT_W), (1, 4, RAYS_LIGHT_W), (1, 5, RAYS_CLEAR_W)];
/// Reconstruct reads the clouds' clearness and light of the frame before (entries 0 and 1), and the gather; it writes the light by two
/// names (4 and 5, as above) and the clearness.
const RECONSTRUCTS: &[Put] =
    &[(1, 0, OLD_CLEAR), (1, 1, OLD_LIGHT), (1, 2, RAYS_LIGHT), (1, 3, RAYS_CLEAR), (1, 4, NEW_LIGHT_W), (1, 5, NEW_LIGHT_W), (1, 6, NEW_CLEAR_W)];
/// BlurAndApply reads what Reconstruct wrote, and writes the next frame's history and the cube.
const BLURS: &[Put] = &[(1, 0, NEW_CLEAR), (1, 1, NEW_LIGHT), (1, 2, OLD_LIGHT_W), (1, 3, CUBE_W), (1, 4, OLD_LIGHT_W), (1, 5, OLD_CLEAR_W)];
const READS: &[Put] = &[READ];
const PUTS: [&[Put]; 4] = [GATHERS, RECONSTRUCTS, BLURS, READS];

/// So many whole frames of ours behind the title's before anything reads them: each texel is looked at once in four, and the first look alone is grain.
const SEED: u32 = 64;
/// Frames the writers go on for once nobody asks: the title may record a frame's readers ahead of its writers.
const STOP: u64 = 4;
/// The three follow each other in one frame of the title's; the count of frames may tick between them.
const TICK: u64 = 1;

/// Which of the title's textures play which part, by their addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chain {
    rays: [usize; 2],
    new: [usize; 2],
    old: [usize; 2],
}

/// How far ours is behind the title's.
struct Book {
    chain: Option<Chain>,
    /// The title's cube that ours stands for.
    cube: usize,
    /// Which of [`SIZES`], and whether it is smoothed.
    kind: (usize, bool),
    /// What of ours ran last in the frame it is at, and that frame.
    done: Option<(Writer, u64)>,
    /// Where the title's Gather wrote.
    rays: [usize; 2],
    /// Whole frames in a row, [`SEED`] at most.
    whole: u32,
    /// The last frame somebody asked for it.
    asked: u64,
}

impl Book {
    const fn new() -> Self {
        Self { chain: None, cube: 0, kind: (0, false), done: None, rays: [0; 2], whole: 0, asked: 0 }
    }

    fn lost(&mut self) {
        (self.chain, self.cube, self.done, self.whole) = (None, 0, None, 0);
    }

    /// Whether the writers run in `frame`.
    fn runs(&mut self, wanted: bool, frame: u64) -> bool {
        if wanted {
            self.asked = frame;
        }
        wanted || self.whole > 0 && frame <= self.asked + STOP
    }

    /// The title's Gather ran into `rays`: a frame of ours begins, of the kind that is asked for.
    fn gather(&mut self, rays: [usize; 2], kind: (usize, bool)) {
        if self.done.is_some() || self.kind != kind || self.rays != rays {
            self.lost();
        }
        (self.kind, self.rays) = (kind, rays);
    }

    fn follows(&self, last: Writer, frame: u64) -> bool {
        self.done.is_some_and(|(which, f)| which == last && frame.abs_diff(f) <= TICK)
    }

    /// The title's Reconstruct ran over `chain`: whether ours can, and if there is a history for it.
    fn reconstruct(&mut self, chain: Chain, frame: u64) -> Option<bool> {
        if !self.follows(Writer::Gather, frame) || chain.rays != self.rays || self.chain.is_some_and(|c| c != chain) {
            return None;
        }
        self.chain = Some(chain);
        Some(self.whole > 0)
    }

    /// The title's Blur ran from `new` to `old` and into `cube`: whether ours can.
    fn blur(&mut self, new: [usize; 2], old: [usize; 2], cube: usize, frame: u64) -> bool {
        let ours = self.follows(Writer::Reconstruct, frame) && self.chain.is_some_and(|c| (c.new, c.old) == (new, old));
        if !ours || self.whole > 0 && self.cube != cube {
            return false;
        }
        self.cube = cube;
        true
    }

    fn ran(&mut self, which: Writer, frame: u64) {
        self.done = (which != Writer::Blur).then_some((which, frame));
        if which == Writer::Blur {
            self.whole = (self.whole + 1).min(SEED);
        }
    }

    fn ready(&self) -> bool {
        self.whole >= SEED
    }
}

/// Ours of one size on the card, made once and kept.
struct Card {
    textures: [ID3D12Resource; 7],
    /// The view heaps that show it.
    heaps: Vec<u64>,
}

struct All {
    book: Book,
    cards: [Option<Card>; SIZES.len()],
    /// It could not be made, or the title's is of another kind: the title's cube for the run.
    failed: bool,
}

static ALL: Mutex<All> = Mutex::new(All { book: Book::new(), cards: [const { None }; SIZES.len()], failed: false });
/// Ours may be read.
static READY: AtomicBool = AtomicBool::new(false);

fn all() -> MutexGuard<'static, All> {
    ALL.lock().unwrap_or_else(|e| e.into_inner())
}

fn wanted() -> bool {
    crate::live::switch("own_sky").is_none_or(|n| n > 0)
}

/// Which of [`SIZES`], and whether it is smoothed.
fn kind() -> (usize, bool) {
    match crate::live::switch("own_sky") {
        Some(2) => (1, false),
        Some(3) => (0, true),
        _ => (0, false),
    }
}

pub(crate) fn writer(hash: &str) -> Option<Writer> {
    match hash {
        GATHER_HASH => Some(Writer::Gather),
        RECONSTRUCT_HASH => Some(Writer::Reconstruct),
        BLUR_HASH => Some(Writer::Blur),
        _ => None,
    }
}

/// The groups of a run of `which` over faces of `size`.
fn groups(which: Writer, size: u32) -> [u32; 3] {
    let n = if which == Writer::Gather { size / STRIDE / GROUP } else { size / GROUP };
    [n, n, 6]
}

/// The view heap's slot of our cube for [`crate::mirror::PASS`], or 0: what it shows by a mirror's ray that meets nothing is a reflection of the sky too.
static TOLD: AtomicU32 = AtomicU32::new(0);
pub(crate) fn told() -> u32 {
    if READY.load(Relaxed) && wanted() { TOLD.load(Relaxed) } else { 0 }
}

/// Whether a program's tables are other than the title's now: they are made at every bind then.
pub(crate) fn is_program(hash: &str) -> bool {
    READY.load(Relaxed) && READERS.contains(&hash)
}

/// The title's pipeline `of` with our words, once it is made.
fn program(at: usize, of: usize) -> Option<&'static crate::pipeline::host::HostPipeline> {
    static MADE: [OnceLock<Option<usize>>; PROGRAMS.len()] = [const { OnceLock::new() }; PROGRAMS.len()];
    let made = MADE[at].get_or_init(|| {
        // SAFETY: the pipeline of a dispatch being recorded.
        unsafe { crate::pipeline::rewrite::rewritten(of, PROGRAMS[at]) }
            .inspect_err(|e| tracing::warn!("no sky of their own for reflections: {e}"))
            .ok()
    });
    crate::pipeline::host_pipeline_if_made((*made)? as This)
}

/// The second run of one of the title's: what it is shown, the program, the groups.
pub(crate) type Run = (Views, &'static crate::pipeline::host::HostPipeline, [u32; 3]);

/// The second run of `which` behind the title's dispatch of pipeline `of`; none if it cannot run, and the title's cube
/// stands then.
pub(crate) fn write(which: Writer, of: usize, heap: &HostHeap, view: impl Fn(u8, u16) -> Option<View>) -> Option<Run> {
    let frame = crate::frame::current();
    let mut all = all();
    if all.failed || !all.book.runs(wanted(), frame) {
        return None;
    }
    let seen = |entry, format, written, size| texture(&view(1, entry)?, format, written).filter(|t| t.1 == size).map(|t| t.0);
    let (light, clear) = (DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R10G10B10A2_UNORM);
    let (at, puts) = match which {
        Writer::Gather => {
            let rays = TITLE / STRIDE;
            all.book.gather([seen(3, light, true, rays)?, seen(5, clear, true, rays)?], kind());
            (all.book.kind.0, GATHERS)
        }
        Writer::Reconstruct => {
            let chain = Chain {
                rays: [seen(2, light, false, TITLE / STRIDE)?, seen(3, clear, false, TITLE / STRIDE)?],
                new: [seen(6, clear, true, TITLE)?, seen(4, light, true, TITLE)?],
                old: [seen(0, clear, false, TITLE)?, seen(1, light, false, TITLE)?],
            };
            (2 + usize::from(all.book.reconstruct(chain, frame)?), RECONSTRUCTS)
        }
        Writer::Blur => {
            let (new, old) = ([seen(0, clear, false, TITLE)?, seen(1, light, false, TITLE)?], [seen(5, clear, true, TITLE)?, seen(2, light, true, TITLE)?]);
            let cube = seen(3, DXGI_FORMAT_R11G11B10_FLOAT, true, TITLE)?;
            all.book.blur(new, old, cube, frame).then_some(())?;
            (if all.book.kind.1 { 6 } else { 4 + all.book.kind.0 }, BLURS)
        }
    };
    let program = program(at, of)?;
    let kind = all.book.kind.0;
    if all.cards[kind].is_none() {
        all.cards[kind] = make(SIZES[kind]).inspect_err(|e| tracing::warn!("no sky of their own for reflections: {e}")).ok();
    }
    let Some(card) = all.cards[kind].as_mut() else {
        all.failed = true;
        return None;
    };
    Some((Views::new(puts, shown(kind, card, heap))?, program, groups(which, SIZES[kind])))
}

/// Our run of `which` is recorded.
pub(crate) fn wrote(which: Writer) {
    let mut all = all();
    all.book.ran(which, crate::frame::current());
    said(all.book.ready());
}

/// The title's ran and ours did not.
pub(crate) fn lost() {
    all().book.lost();
    said(false);
    // (The programs of ours are made off to the side, for some seconds at a start. Longer than that, and something does not fit.)
    static TIMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if wanted() && TIMES.fetch_add(1, Relaxed) == 5000 {
        tracing::warn!("reflections' own sky: 5000 of the title's runs had none of ours behind them; reflections may still read the title's cube");
    }
}

fn said(ready: bool) {
    if READY.swap(ready, Relaxed) != ready {
        tracing::info!(ready, "reflections read a finer sky of their own, with the clouds' plain mean");
    }
}

/// What a program that gives a reflection the sky is shown; nothing for any other. `view`: what a table's entry names.
pub(crate) fn read(hash: &str, heap: &HostHeap, view: impl Fn(u8, u16) -> Option<View>) -> Option<Views> {
    if !is_program(hash) || !wanted() {
        return None;
    }
    let seen = view(READ.0, READ.1)?;
    let seen = crate::descriptor::host::placed_texture(&seen).unwrap_or(seen);
    let mut all = all();
    let All { book, cards, .. } = &mut *all;
    let View::Shader(place, Some(desc)) = seen else { return None };
    (book.ready() && place == book.cube && desc[1] == D3D12_SRV_DIMENSION_TEXTURECUBE.0 as u32).then_some(())?;
    let kind = book.kind.0;
    let first = shown(kind, cards[kind].as_mut()?, heap);
    if hash == crate::mirror::PASS {
        // It lights things by the sky too, as the street does: its table keeps the title's cube, and it is told where ours is.
        TOLD.store(first + u32::from(CUBE), Relaxed);
        return None;
    }
    Views::new(READS, first)
}

/// Place and width of what a view shows, if it is a cube's six faces in `format`, one level each. (The views of ours are made for that.)
/// The title reads the light by views it placed at the textures' memory, in the format of light where the texture holds words: those are
/// views of the texture the programs write.
fn texture(view: &View, format: DXGI_FORMAT, written: bool) -> Option<(usize, u32)> {
    let placed = crate::descriptor::host::placed_texture(view);
    let view = placed.as_ref().unwrap_or(view);
    let place = match view {
        View::Shader(place, _) if !written => *place,
        View::Unordered(place, _, _) if written => *place,
        _ => return None,
    };
    // SAFETY: a plain query of a live texture.
    let d = unsafe { crate::rr_layers::texture_of(view)?.GetDesc() };
    let fits = d.Format == format && (d.Width, d.DepthOrArraySize, d.MipLevels, d.SampleDesc.Count) == (u64::from(d.Height), 6, 1, 1);
    fits.then_some((place, d.Height))
}

/// Ours, any program may read and write them with no change of their layout between (they are always in the common one): the waits
/// between the runs are all they need. The light is written as words and read as light, as the title's is.
fn make(size: u32) -> Result<Card, String> {
    let device = crate::formatviews::casting().ok_or("the card reads no words as light")?;
    let one = |size: u32, format: DXGI_FORMAT, casts: &[DXGI_FORMAT]| {
        let desc = D3D12_RESOURCE_DESC1 {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: size.into(),
            Height: size,
            DepthOrArraySize: 6,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
            ..Default::default()
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain creation into our own out value.
        unsafe {
            device.CreateCommittedResource3(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_BARRIER_LAYOUT_COMMON,
                None,
                None::<&ID3D12ProtectedResourceSession>,
                (!casts.is_empty()).then_some(casts),
                &mut made,
            )
        }
        .map_err(|e| format!("a cube of {size} in format {} could not be made ({e})", format.0))?;
        let made = made.ok_or("a cube could not be made")?;
        crate::hostmem::committed(crate::hostmem::Pool::RayTracing, &heap, &made);
        crate::host::name(&made, || "layer: the reflections' own sky".to_owned());
        Ok::<_, String>(made)
    };
    let clear = |size| one(size, DXGI_FORMAT_R10G10B10A2_UNORM, &[]);
    let light = |size| one(size, DXGI_FORMAT_R32_UINT, &[DXGI_FORMAT_R9G9B9E5_SHAREDEXP]);
    let rays = size / STRIDE;
    let textures = [clear(size)?, light(size)?, clear(size)?, light(size)?, one(size, DXGI_FORMAT_R11G11B10_FLOAT, &[])?, light(rays)?, clear(rays)?];
    Ok(Card { textures, heaps: Vec::new() })
}

/// Where `heap` shows ours of size `kind`: the first of its [`SLOTS`]. They are written once, before the first program that reads them, and stand for the run.
fn shown(kind: usize, card: &mut Card, heap: &HostHeap) -> u32 {
    let first = heap.first_single() + crate::descriptor::host::OWN_SKY + kind as u32 * VIEWS;
    if !card.heaps.contains(&heap.paging_id()) {
        let [new_clear, new_light, old_clear, old_light, cube, rays_light, rays_clear] = &card.textures;
        let faces = |format, view: u8, texture| heap.own_faces_at(first + u32::from(view), texture, format);
        faces(DXGI_FORMAT_R10G10B10A2_UNORM, NEW_CLEAR, new_clear);
        faces(DXGI_FORMAT_R9G9B9E5_SHAREDEXP, NEW_LIGHT, new_light);
        faces(DXGI_FORMAT_R10G10B10A2_UNORM, OLD_CLEAR, old_clear);
        faces(DXGI_FORMAT_R9G9B9E5_SHAREDEXP, OLD_LIGHT, old_light);
        faces(DXGI_FORMAT_R9G9B9E5_SHAREDEXP, RAYS_LIGHT, rays_light);
        faces(DXGI_FORMAT_R10G10B10A2_UNORM, RAYS_CLEAR, rays_clear);
        let written = [
            (NEW_CLEAR_W, new_clear),
            (NEW_LIGHT_W, new_light),
            (OLD_CLEAR_W, old_clear),
            (OLD_LIGHT_W, old_light),
            (CUBE_W, cube),
            (RAYS_LIGHT_W, rays_light),
            (RAYS_CLEAR_W, rays_clear),
        ];
        for (view, texture) in written {
            heap.own_faces_uav_at(first + u32::from(view), texture);
        }
        heap.own_cube_at(first + u32::from(CUBE), cube);
        card.heaps.push(heap.paging_id());
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Chain = Chain { rays: [5, 6], new: [1, 2], old: [3, 4] };
    const KIND: (usize, bool) = (0, false);

    /// One whole frame; whether it had a history.
    fn frame(b: &mut Book, n: u64) -> bool {
        b.gather(A.rays, KIND);
        b.ran(Writer::Gather, n);
        let history = b.reconstruct(A, n).unwrap();
        b.ran(Writer::Reconstruct, n);
        assert!(b.blur(A.new, A.old, 9, n));
        b.ran(Writer::Blur, n);
        history
    }

    #[test]
    fn it_starts_from_the_first_rays_and_is_read_when_it_is_even() {
        let mut b = Book::new();
        assert!(!frame(&mut b, 1));
        for n in 2..=u64::from(SEED) {
            assert!(!b.ready());
            assert!(frame(&mut b, n));
        }
        assert!(b.ready());
    }

    #[test]
    fn a_gap_or_other_textures_or_another_kind_begin_again() {
        for case in 0..4 {
            let mut b = Book::new();
            (1..=u64::from(SEED)).for_each(|n| _ = frame(&mut b, n));
            assert!(b.ready());
            match case {
                0 => b.lost(),
                // Gather twice, nothing between.
                1 => {
                    b.gather(A.rays, KIND);
                    b.ran(Writer::Gather, 99);
                    b.gather(A.rays, KIND);
                }
                2 => b.gather([5, 7], KIND),
                _ => b.gather(A.rays, (1, false)),
            }
            assert!(!b.ready(), "{case}");
            b.lost();
            assert!(!frame(&mut b, 100), "{case}");
        }
    }

    #[test]
    fn each_runs_only_behind_our_run_before_it() {
        let mut b = Book::new();
        assert_eq!(b.reconstruct(A, 1), None);
        b.gather(A.rays, KIND);
        b.ran(Writer::Gather, 1);
        assert!(!b.blur(A.new, A.old, 9, 1));
        assert_eq!(b.reconstruct(A, 3), None, "of an older frame");
        assert_eq!(b.reconstruct(Chain { rays: [5, 7], ..A }, 1), None);
        assert_eq!(b.reconstruct(A, 2), Some(false));
        b.ran(Writer::Reconstruct, 2);
        assert!(!b.blur(A.new, [3, 5], 9, 2));
        assert!(b.blur(A.new, A.old, 9, 2));
        b.ran(Writer::Blur, 2);
        // Another history of the title's, or another cube: ours does not run, and the caller calls it lost.
        b.gather(A.rays, KIND);
        b.ran(Writer::Gather, 3);
        assert_eq!(b.reconstruct(Chain { old: [3, 5], ..A }, 3), None);
        b.reconstruct(A, 3).unwrap();
        b.ran(Writer::Reconstruct, 3);
        assert!(!b.blur(A.new, A.old, 10, 3));
    }

    #[test]
    fn the_writers_go_on_for_the_frames_on_their_way() {
        let mut b = Book::new();
        assert!(!b.runs(false, 1));
        assert!(b.runs(true, 1));
        assert!(!b.runs(false, 2), "nothing of it is read yet");
        frame(&mut b, 2);
        assert!(b.runs(true, 10));
        assert_eq!([11, 14, 15].map(|n| b.runs(false, n)), [true, true, false]);
    }

    #[test]
    fn the_title_keeps_its_own_and_the_views_do_not_meet() {
        let written = |v: u8| [NEW_CLEAR_W, NEW_LIGHT_W, OLD_CLEAR_W, OLD_LIGHT_W, CUBE_W, RAYS_LIGHT_W, RAYS_CLEAR_W].contains(&v);
        let of = |v: u8| match v {
            CUBE | CUBE_W => CUBE,
            RAYS_LIGHT.. => RAYS_LIGHT + (v - RAYS_LIGHT) % 2,
            _ => v & !2,
        };
        // What a run reads and what it writes are never one texture.
        for puts in [GATHERS, RECONSTRUCTS, BLURS] {
            for w in puts.iter().filter(|p| written(p.2)) {
                assert!(puts.iter().all(|r| written(r.2) || of(r.2) != of(w.2)));
            }
        }
        // Every entry the title writes is ours, and every one of its own it reads back.
        let has = |puts: &[Put], entries: std::ops::RangeInclusive<u16>, w| entries.into_iter().all(|e| puts.iter().any(|p| p.1 == e && written(p.2) == w));
        assert!(has(GATHERS, 3..=5, true) && has(RECONSTRUCTS, 0..=3, false) && has(RECONSTRUCTS, 4..=6, true));
        assert!(has(BLURS, 0..=1, false) && has(BLURS, 2..=5, true));
        assert!(PUTS.iter().flat_map(|p| p.iter()).all(|p| u32::from(p.2) < VIEWS));
        assert_eq!(puts(Views::new(READS, 100), 0).collect::<Vec<_>>(), [(126, 108)]);
        assert_eq!((puts(Views::new(READS, 100), 1).count(), puts(None, 0).count()), (0, 0));
        assert_eq!(["cf7a9d328289d2a8", "bf59ac28a62312e6", "7ec32976ba4a1227", "06bb6e728c7c99bf"].map(writer), [
            Some(Writer::Gather),
            Some(Writer::Reconstruct),
            Some(Writer::Blur),
            None
        ]);
    }

    #[test]
    fn the_sizes_fit_the_groups_and_the_words() {
        assert_eq!([groups(Writer::Gather, 512), groups(Writer::Reconstruct, 512), groups(Writer::Blur, 1024)], [[32, 32, 6], [64, 64, 6], [128, 128, 6]]);
        // (A signed half word holds the size.)
        assert!(SIZES.iter().all(|s| *s < 1 << 15 && s % (STRIDE * GROUP) == 0));
        for r in PROGRAMS {
            assert!(r.words.windows(2).all(|w| w[0].0 < w[1].0) && r.words.iter().all(|w| w.0 % 4 == 0 && w.0 < r.len && w.1 != w.2), "{}", r.hash);
        }
    }
}
