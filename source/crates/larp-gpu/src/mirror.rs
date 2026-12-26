//! Second reflections: what an office's window or a car's paint mirrors when it is itself seen in
//! a mirror (glass, water, chrome). On for windows and cars unless the menu's row says otherwise ([`ask`]).
//!
//! The title's reflections end at the first thing they meet: smooth or not, it shows the light
//! probes' few blurred colours where in the street it mirrors the towers and the sky. The sun ray
//! pass of the reflections, which we replace ([`PASS`]), runs between their trace and the programs
//! that light the hits, once for every sharp hit. With this on it sends one more ray from
//! there, in the hit's own mirror direction, and leaves what comes back in a buffer of ours
//! (`shaders/replace/second_ray.hlsli`); the programs that light smooth things take it from there
//! (`larp_shader::mirror`, which has the buffer's layout too).
//!
//! The two meet at fixed slots of every view heap: the answers at `larp_shader::emit::mirror_slot`,
//! null until this is first on, and what we tell the pass at `mirror_words_slot` ([`words`]). Which
//! programs light smooth things the pass learns as they run: a hit's record names its program by
//! number, and so does the title when it dispatches the program.
//!
//! The card may still run lists of earlier frames, so neither slot is written again to switch this off ([`settle`]):
//! the pass then writes empty heads once ([`Told::second`]) and the hit programs find no answer.
//!
//! Some lists the pass reads are not in its own tables, and it is told their slots by number, or leaves the slots of
//! its own for its next runs ([`LEFT`]). Nothing else keeps those views until then, so we hold them ([`Told`]).
//!
//! The same pass has another thing of ours, on without a setting: how much of the light around cars and people
//! take from the ground under and beside them (`shaders/replace/car_shade.hlsli`, `larp_shader::dim`). It goes to
//! the hit programs in the hit's own words and needs of all this only what the pass is told.
//!
//! And a third: the lamps' glow in the air between a mirror and what it shows (`shaders/replace/air_lamps.hlsli`,
//! `larp_shader::air_lamps`). The pass' third program makes it while second reflections are on, whose heads and tags it uses. Its pictures lie
//! behind the answers. On by default, `air_lamps 0` in `switch.txt` switches it off.
//!
//! And a fourth, in the same third program: by night a shadow ray to the lamps that want a shadow map and have none
//! (`shaders/replace/lamp_walls.hlsli`). What they lose goes to the hits' own words, as the shade of cars does. On by default,
//! `lamp_walls 0` in `switch.txt` switches it off.
//!
//! And in that program too, by night: the city's own light in the air of the reflected way (`shaders/replace/air_city.hlsli`), which
//! neither the hits' haze nor the sky of a miss has. It goes into the same pictures. On by default with second reflections,
//! `city_glow 0` in `switch.txt` switches it off.
//!
//! In the live controls' `switch.txt`, over the menu's row: `mirror 0` second reflections off, `mirror 1` for windows
//! and cars (the default), `mirror 2` for everything smooth; `car_shade 0` the shade of cars and people off;
//! `mirror_rough <n>` the roughness squared, in hundredths, from which nothing is mirrored (35). For tests: `mirror_red 1`
//! paints the answers red.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::{Relaxed, SeqCst}};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

use crate::descriptor::host::HostHeap;
use crate::descriptor::stage::Hold;
use crate::hostmem::Pool;

/// `CS_RaytraceShadows_Mixed` of the reflections, whose replacement makes the answers.
pub(crate) const PASS: &str = "0873f80dd84a3c5c";
/// The user-data dword we speak to the pass by: the title's own is a byte there, and 0.
const PASS_DWORD: usize = 7;
/// The user-data dword of a hit program that holds its number.
const NUMBER_DWORD: usize = 6;
/// The user-data dword of the pass that holds its kind of reflection, 0 to 2: whose head it writes.
const KIND_DWORD: usize = 6;

/// The programs that take the answers (`larp_shader::mirror`), by the title's hash, and whether
/// each is a window's or a car's.
const PROGRAMS: [(&str, bool); 48] = [
    ("02af016b81284952", true), // standard_vehicle_2lyr_tyre_i
    ("05b939a0705f27ed", false), // standard_anisotropy
    ("05ef21a2132db12d", false), // prop_2lyr_procedural_batch
    ("08f914eec26d44e7", true), // standard_2lyr_pxm_interior
    ("0c0120fcb5aac198", false), // standard_doublesided_dirt
    ("0efa55e3d4952b26", false), // standard_2lyr
    ("157d961dc763b8a4", true), // standard_clearcoat
    ("254d39dc062ccbd2", false), // standard_emissive_animated_d
    ("2582aab1c7e668e5", true), // standard_vehicle_2lyr_tyre_i
    ("2964f72e06633f7c", false), // standard_emissive_animated_i
    ("2bf91065944bcff4", true), // standard_vehicle_2lyr
    ("2cc6decf9a73aedd", false), // standard_inst
    ("39613a32023e4def", false), // standard_fabric_dirt_secmo
    ("3d7af3f375b862bd", true), // standard_vehicle_2lyr_wheel_
    ("476446edcac7d521", false), // prop_batch_slod
    ("4c573a76d2eeba04", false), // standard_secmo
    ("4eaca33ef0b5c5ac", true), // standard_vehicle_interior_2l
    ("5068b601735705a4", false), // standard_lod_ground
    ("50fe6dbe276e004f", false), // standard_dirt_pxm
    ("52b84c47ea411af2", true), // standard_vehicle_emissive_an
    ("537522c620805a34", false), // standard_pxm
    ("56e546e08e2e0bf5", false), // standard_retroreflection
    ("57a3fad03cac36af", true), // standard_vehicle_wheel_2lyr
    ("58a085bb8210cccc", false), // standard_emissive_layer
    ("5ececdeb8cd235c2", false), // standard_2lyr_pxm
    ("649850fad69f9228", false), // trunk_wind
    ("6a7fcb54bf246310", false), // prop_batch_standard_2lyr_pxm
    ("7477b30d3a90be1a", true), // standard_vehicle_2lyr_reflec
    ("8b789540787ce9b8", true), // standard_vehicle_2lyr_emissi
    ("9aa61fc93f91d095", true), // standard_2lyr_interior
    ("9baa27bb65889d34", false), // standard_emissive_layer_dirt
    ("a97b0de6386eca68", true), // standard_vehicle_2lyr_reflec
    ("b2ff2ef0d6c98dd7", false), // standard_retroreflection_dir
    ("c1c7f6c2e8d5d2a5", false), // standard_2lyr_cutout_hbb
    ("c3cb00c582d26394", false), // prop_batch_slod_regiontint
    ("c8a92fb86f31447f", false), // trees_standard_wind
    ("c985aaf507dd3152", false), // standard_anisotropy_dirt
    ("cf4ce294accdd428", false), // prop_batch_retroreflection_d
    ("d43289c11944a7a1", false), // standard
    ("d5ef4f2bb16d9fa3", false), // prop_batch_lod
    ("d6dba265fd10bc2b", false), // standard_dirt
    ("db40744873920422", true), // standard_vehicle_2lyr_secmo
    ("dbdf9f9df42b2c69", false), // standard_uber_4lyr_spx_dm_hb
    ("df1c34cb6d9dbcfa", false), // prop_batch_retroreflection
    ("e5742545a3591526", false), // standard_emissive_layer_inst
    ("f32e9279590aa073", true), // standard_vehicle_2lyr_prop
    ("feb207119a4a496c", true), // standard_vehicle_2lyr_prop_s
    ("ffa23aec3187f880", false), // standard_fabric
];

/// `roughness squared` at which an answer is no longer taken whole, as a part of the end's.
const WHOLE: f32 = 0.43;
const END: i64 = 35;
/// The buffer's head and a pixel's bytes; the pictures in it, one by kind of reflection.
const HEAD: u64 = larp_shader::mirror::HEAD as u64;
const PIXEL: u64 = 8;
const PICTURES: u64 = 3;
/// What each run leaves behind them for the next frame's (`second_keep` in the shader), and how many runs' it is.
const KEPT: u64 = 640 * words::RUNS as u64;
/// Behind those: the rows of the far plants' cards towards the sun, whose own memory is another pass' by the time glass asks (`cards_keep`).
const CARDS: u64 = 32 + 32 * 8192;

/// Where the pictures of the lamps' glow begin, behind all of those, for answers with `room`.
fn air_place(room: u64) -> u64 {
    (HEAD + room * PIXEL * PICTURES + KEPT + CARDS).next_multiple_of(16)
}

/// Where the picture of the far lamps' light on the hits begins, behind those: one for all kinds of reflection, whose runs and hit
/// programs come one kind after the other (and a run's tag is in every pixel).
fn lit_place(room: u64) -> u64 {
    air_place(room) + room * PIXEL * PICTURES
}

/// Behind that picture: the lamps' short list, 16 bytes for each of the title's 248 (`lamp_reach.hlsli`, `lamp_list`).
const LIST: u64 = 16 * 256;

/// Behind that: what the split programs of the pass leave each other within one dispatch (`split.hlsli` has the layout), one for all kinds of
/// reflection. 64 bytes of counts, and by pixel the hit's place and normal (32), an entry of the rays' list (24; the last sixth of it is the
/// picture of depth the cones look at, `cone_squares.hlsli`), one of the cones' list
/// (4) and a share (4).
const SCRATCH_HEAD: u64 = 64;
const SCRATCH_PIXEL: u64 = 16 + 16 + 24 + 4 + 4;

fn answers_bytes(room: u64) -> u64 {
    lobe_place(room).map_or(back_place(room) + room * PIXEL, |place| place + room * LOBE_PIXEL * PICTURES)
}

/// Behind that: by kind and pixel how rough the hit was and how much of its light was shine, from the hit programs for the next frame's run
/// (`rough_lobe.hlsli`, `larp_shader`'s `rough_lobe.rs`).
const LOBE_PIXEL: u64 = 4;

/// Where they begin; none in a picture so large (8K) that they would end past what a view of a buffer reaches.
fn lobe_place(room: u64) -> Option<u64> {
    let place = back_place(room) + room * PIXEL;
    (place + room * LOBE_PIXEL * PICTURES < 1 << 32).then_some(place)
}

/// Behind that: the picture of the far lamps' light on the other side of leaves, cloths and lenses (`lamp_back.hlsli`).
fn back_place(room: u64) -> u64 {
    lit_place(room) + room * PIXEL + LIST + SCRATCH_HEAD + room * SCRATCH_PIXEL
}

/// What the pass reads at `mirror_words_slot`, in dwords.
mod words {
    /// A bit by program number: takes the answers.
    pub(super) const TAKES: usize = 0;
    pub(super) const NUMBERS: usize = 1024;
    /// The roughness squared from which nothing is mirrored, and 1 over the way there: two halves.
    pub(super) const FADE: usize = 32;
    /// The pixels a picture has room for; 0 and the pass makes no answers and writes empty heads.
    pub(super) const ROOM: usize = 33;
    /// The byte at which the pictures of the lamps' glow begin ([`super::air_place`]), or 0: none is made and none is taken.
    pub(super) const AIR: usize = 34;
    /// The view-heap slot of the reflections' own sky ([`crate::own_sky::told`]), or 0.
    pub(super) const SKY: usize = 35;
    /// The byte of these words at which the street's far lamps begin ([`crate::far_lamps`]), or 0; and the byte of the answers at which
    /// the picture of their light does ([`super::lit_place`]).
    pub(super) const LAMPS: usize = 36;
    pub(super) const LIT: usize = 37;
    /// The byte of the answers at which the picture of what those lamps throw on the other side of things begins ([`super::back_place`]), or 0.
    pub(super) const BACK: usize = 38;
    /// The byte of the answers at which the words about the hits' shine begin ([`super::lobe_place`]), or 0: no ray is sent for it.
    pub(super) const LOBE: usize = 39;
    /// What is a run's own, by the last bits of its tag, for the card is some frames behind: the
    /// view-heap slots of the near and the far world's list of instances (the title has two of
    /// each and turns them with its frames), the frame's number, the slot of the title's list of
    /// portals or 0, and where the camera is in the world, three floats.
    pub(super) const RUN: usize = 40;
    pub(super) const RUN_WORDS: usize = 8;
    pub(super) const RUNS: usize = 16;
    /// By run too, for the colours of things and those with a light of their own: the view-heap slots of [`super::CONSTANTS`], [`super::OBJECT_GLOWS`] and [`super::TINT_ROWS`], or 0.
    pub(super) const GLOW: usize = RUN + RUN_WORDS * RUNS;
    pub(super) const GLOW_WORDS: usize = 4;
    /// A byte by program number: where the program's glow begins in its constants ([`super::GLOWS`]), in dwords, or 0.
    pub(super) const PLACES: usize = GLOW + GLOW_WORDS * RUNS;
    /// The same for its tint ([`super::TINTS`]).
    pub(super) const TINTS: usize = PLACES + NUMBERS / 4;
    /// By run, for the paint of cars: the view-heap slots of [`super::PAINTS`] and [`super::PAINT_LAYERS`], or 0.
    pub(super) const PAINT: usize = TINTS + NUMBERS / 4;
    /// By run, for the light in the air: the view-heap slots of [`super::CITY_MAP`], [`super::CLOUD_COVER`] and [`super::CLOUD_NOISE`], or 0,
    /// and what the programs after the pass are to make, a bit each: 1 the lamps' glow, 2 the city's, 4 the far plants' cards ([`super::far_cards`]).
    pub(super) const CITY: usize = PAINT + GLOW_WORDS * RUNS;
    pub(super) const COUNT: usize = CITY + GLOW_WORDS * RUNS;
}

/// The reflections' trace has its lists of instances in this root table, at these entries. They
/// are 64 bytes an instance, matrix first, and not the matrices of the ray tracing structures: a
/// model whose structure is built along its own box has the box' turn in those, and not in these.
pub(crate) const TRACE_TABLE: usize = 1;
pub(crate) const NEAR_LIST: usize = 5;
pub(crate) const FAR_LIST: usize = 0;

/// The title's plainest hit program, which runs in every frame, has the list of portals in this root table at this entry: where a
/// room opens into another, and which. The pass' own tables do not have it.
pub(crate) const HIT: &str = "d43289c11944a7a1";
pub(crate) const HIT_TABLE: usize = 0;
pub(crate) const PORTAL_LIST: usize = 0x8c0 / 32;

/// The pass leaves the slots of these entries of its own first table behind for its next runs (`second_keep`): the cells of the
/// irradiance cache, its probes and how far they see. A run takes them from one of the three before it, of two frames ago at most
/// (`second_kept`).
pub(crate) const LEFT_TABLE: usize = 0;
pub(crate) const LEFT: [usize; 3] = [0x360 / 32, 0x160 / 32, 0xbe0 / 32];
const LEFT_RUNS: usize = 3;
const LEFT_LAST: u32 = 2;
/// The frames after which told lists are not taken any more: the instances' are of the frame that is recorded, and the portals' is
/// told after the pass ran.
const LISTS_LAST: u32 = 2;
const PORTALS_LAST: u32 = 4;

/// The hit programs' constants, which a geometry record's second to last words point into. [`HIT`] has them at this entry.
pub(crate) const CONSTANTS: usize = 0xa20 / 32;
/// The objects' own brightness, colour and pictures, 24 bytes each. Only programs with a light of their own have it, at this entry.
pub(crate) const OBJECT_GLOWS: usize = 0x580 / 32;
/// Which row of its palette a thing takes, a float each, by its instance data. [`HIT`] has them at this entry.
pub(crate) const TINT_ROWS: usize = 0x880 / 32;
/// Their number for [`set_material`].
const ROWS: usize = 2;
/// The cars' paints, 100 bytes each, and their layers, three by paint and 76 bytes each (`second_paint`). [`CAR`] has them at these entries.
pub(crate) const PAINTS: usize = 0xa00 / 32;
pub(crate) const PAINT_LAYERS: usize = 0x560 / 32;
/// The stickers on cars, 64 bytes each (`second_stickers`). [`CAR`] has them at this entry.
pub(crate) const STICKERS: usize = 0x5a0 / 32;
/// The title's table of what a surface makes of even light, by angle and roughness, a picture. [`HIT`] has it at this entry.
pub(crate) const EVEN_LIGHT: usize = 0x1240 / 32;
/// The city's light in the air, a map of the world. [`HIT`] has it at this entry.
pub(crate) const CITY_MAP: usize = 0x1180 / 32;
/// How much cloud there is, and its grain, both volumes. [`SKY_CUBE`] has them at these entries of its first table.
pub(crate) const CLOUD_COVER: usize = 0x340 / 32;
pub(crate) const CLOUD_NOISE: usize = 0x300 / 32;
/// The program that makes the camera's sky cube, which glass shows where a ray meets nothing.
pub(crate) const SKY_CUBE: &str = "cf7a9d328289d2a8";
/// The hit program of cars' bodies, standard_vehicle_2lyr.
pub(crate) const CAR: &str = "2bf91065944bcff4";

/// The hit programs whose light of their own is worked out in the same way, by the title's hash, and where in the constants of
/// their material its block begins, in dwords. Only those that read the same places from there on.
const GLOWS: [(&str, u8); 8] = [
    ("254d39dc062ccbd2", 5),  // standard_emissive_animated_distortion
    ("58a085bb8210cccc", 5),  // standard_emissive_layer
    ("595f2141e585c320", 5),  // standard_emissive_layer_secmo
    ("664a24a19f9df45a", 38), // standard_emissive_layer_wind
    ("a9da8d8c21873245", 46), // standard_emissive_layer_wind_batch
    ("d8dde91b9e50a4cc", 50), // standard_emissive_layer_batch_underwater
    ("e1a6549a4718256b", 6),  // standard_emissive_layer_pxm
    ("f639f0fc07d7a39b", 5),  // standard_vehicle_emissive_layer
];

/// The hit programs that take a colour from a palette in the same way, and where the two numbers of its mask are in their constants,
/// in dwords; [`BATCH`] for those of things drawn many at a time, which have the palette's row in a list of the geometry's.
#[rustfmt::skip]
const TINTS: [(&str, u8); 111] = [
    ("009411de14bdaf7c", 45), // standard_clearcoat_specw
    ("02f7c70b1180ad08", 37), // standard_damagemodel
    ("05b939a0705f27ed", 42), // standard_anisotropy
    ("06989306fb3b54c2", BATCH | 61), // prop_batch_dirt
    ("0c0120fcb5aac198", 58), // standard_doublesided_dirt
    ("0f0996fee0545c14", 39), // standard_pxm_secmo
    ("0f1ea383d368b3c9", 39), // standard_pxm_ground
    ("1351f0efaa452416", 58), // standard_doublesided_dirt_secmo
    ("1472200ca409949b", 53), // standard_clearcoat_iridescence_flakes
    ("157d961dc763b8a4", 45), // standard_clearcoat
    ("1c2888d0f2ee3578", 44), // standard_anisotropy_pxm
    ("1f8e2bb1d26f9a53", 66), // standard_fabric_dirt
    ("1ff05fa9d6793947", 71), // standard_fabric_anisotropy_dirt
    ("2133abe5e36f8449", 64), // standard_dirt_plus_normal
    ("21925d87ec794b3c", 61), // standard_emissive_studio
    ("2208774ed8919ab6", 45), // standard_with_fur_ground
    ("22e10ac0ddb8bb73", BATCH | 69), // prop_batch_standard_fabric_dirt
    ("254d39dc062ccbd2", 53), // standard_emissive_animated_distortion
    ("29cc57bb8d704fdc", 45), // standard_with_fur
    ("2a4d50f2e99ccc76", 50), // standard_clearcoat_anisotropy
    ("2cc6decf9a73aedd", 45), // standard_inst
    ("310a75ecf7e2c0e6", 66), // standard_clearcoat_dirt
    ("345cd62173c375c7", BATCH | 56), // prop_batch_doublesided_um_wind
    ("38a52b258e5d26bb", 53), // standard_emissive_animated
    ("39613a32023e4def", 66), // standard_fabric_dirt_secmo
    ("3cf8a8fc81e6458d", 51), // standard_fabric_pxm
    ("41217059b1eb768a", 38), // weapon_standard
    ("439716b7afba87b0", 37), // standard_specw
    ("4c573a76d2eeba04", 38), // standard_secmo
    ("4f895b74b86ac34f", 50), // standard_fabric_anisotropy
    ("5068b601735705a4", 37), // standard_lod_ground
    ("50fe6dbe276e004f", 60), // standard_dirt_pxm
    ("515371262d6da9f5", 55), // standard_dirt_cutout_secmo
    ("51b4b1881981e654", 45), // standard_fur
    ("52b84c47ea411af2", 53), // standard_vehicle_emissive_animated_bones
    ("537522c620805a34", 39), // standard_pxm
    ("56e546e08e2e0bf5", 37), // standard_retroreflection
    ("58a085bb8210cccc", 53), // standard_emissive_layer
    ("5904bb0bd887a152", 41), // standard_diffraction
    ("595f2141e585c320", 53), // standard_emissive_layer_secmo
    ("5b07cf102c5fb661", 45), // standard_inst_ground
    ("5e92d32fd0c115f1", 49), // standard_clearcoat_diffraction
    ("64291515aee9dee9", 36), // standard_dpm
    ("664a24a19f9df45a", 85), // standard_emissive_layer_wind
    ("6ce22dd14d876fc0", 38), // standard_cutout_hbb_secmo
    ("747cbfa17dd7b24d", BATCH | 67), // prop_batch_dirt_plus_normal
    ("7c8010dfa98a4a9e", BATCH | 48), // prop_batch_standard_fabric
    ("7e39630e36c59e15", 45), // standard_inst_dynamictint
    ("7f4ef84f10ee483b", BATCH | 67), // prop_batch_dirt_pxm
    ("811ec8279c97c1f6", 37), // standard_lod
    ("848707be5ef2843c", 50), // standard_fabric_anisotropy_secmo
    ("84d6f253344db38e", BATCH | 66), // prop_batch_anisotropy_dirt
    ("88d648c905124388", 38), // standard_cutout_hbb_ground
    ("88f6e5d9344943be", 41), // standard_doublesided
    ("891bd7a5134bf22d", 49), // standard_clearcoat_flakes
    ("90b02e69b90016a6", 41), // standard_window
    ("9118e859d349ab3f", 72), // standard_fabric_pxm_dirt
    ("92646708c3651a59", 53), // standard_interior
    ("92bf545af3758416", 54), // weapon_standard_dirt
    ("9506d52d41abfd92", 53), // standard_emissive_animated_bones
    ("9baa27bb65889d34", 74), // standard_emissive_layer_dirt
    ("9cfd9c092e1d5a97", 54), // standard_dirt_secmo
    ("9e644939640669fc", 37), // standard_blur_transmission
    ("a1bbb095cb9ba1c2", 45), // standard_batch_ground
    ("a356d933075c6552", BATCH | 46), // prop_batch_pxm
    ("a664ce85c7ed8514", 38), // standard_wrinkle
    ("a7d9b706b3465142", 45), // standard_fabric_secmo
    ("a9da8d8c21873245", BATCH | 92), // standard_emissive_layer_wind_batch
    ("aa221f469520e809", 41), // standard_doublesided_cutout_secmo
    ("ab19eae07e101c34", 37), // standard_dynamictint
    ("ad1cf51b8a6c7096", BATCH | 62), // prop_batch_dirt_cutout
    ("b1b90a2b3a76dbaa", 42), // standard_anisotropy_secmo
    ("b2a79b56df1b85a1", 43), // standard_bumpoffset
    ("b2ff2ef0d6c98dd7", 58), // standard_retroreflection_dirt
    ("b5075976aab8a28f", BATCH | 60), // standard_emissive_layer_batch
    ("b7c35ddedb2c5cc3", 58), // standard_iridescence_dirt
    ("b967e77f0832eab9", 57), // standard_emissive_animated_3lyr
    ("ba1d9b18a9a571c1", 41), // standard_iridescence_secmo
    ("bd232dec3bec4319", BATCH | 69), // prop_batch_dirt_um_wind
    ("bd48d109e0b65217", BATCH | 45), // prop_batch_cutout_hbb
    ("be254519c3e15f64", 43), // standard_plus_normal
    ("c898bcae5656e417", 45), // standard_batch
    ("c985aaf507dd3152", 63), // standard_anisotropy_dirt
    ("ce4aa8c4600d85c5", 38), // standard_cutout_hbb
    ("cea6cddd5326f6f0", 58), // standard_glints_dirt
    ("cf4ce294accdd428", BATCH | 61), // prop_batch_retroreflection_dirt
    ("d43289c11944a7a1", 38), // standard
    ("d5ef4f2bb16d9fa3", BATCH | 40), // prop_batch_lod
    ("d69f75770edf6e01", 59), // standard_pxm_interior
    ("d6dba265fd10bc2b", 58), // standard_dirt
    ("d8dde91b9e50a4cc", BATCH | 96), // standard_emissive_layer_batch_underwater
    ("dd002690745ec22d", 42), // weapon_standard_anisotropy
    ("de4e3af66d68d980", BATCH | 52), // prop_batch_um_wind
    ("df1c34cb6d9dbcfa", BATCH | 40), // prop_batch_retroreflection
    ("dfa0cc44b45911d6", 71), // standard_fabric_anisotropy_dirt_secmo
    ("dffafa6052629c85", BATCH | 44), // prop_batch
    ("e1a6549a4718256b", 59), // standard_emissive_layer_pxm
    ("e1b73b0e1f8d3c72", 72), // standard_anisotropy_dirt_plus_normal
    ("e2bbb611de6511d4", 59), // standard_dirt_cutout
    ("e5fca2b95c853817", 45), // standard_clearcoat_glints
    ("ea2754446fe2e1d0", 45), // standard_fur_ground
    ("ec8544c3b04dde27", 37), // standard_glints
    ("ed9df95f1d43fd4f", 49), // standard_clearcoat_flakes_specw
    ("edd6b83325de97ca", 37), // standard_flakes
    ("f0afa89ecfb6944e", BATCH | 49), // prop_batch_anisotropy
    ("f447e1cda168409b", 37), // standard_cloth_secmo
    ("f6a0d66f51a08d1f", 45), // standard_um_wind
    ("f96d5cb8d72d9461", 37), // standard_haze
    ("fc40d61585d7a20a", 41), // standard_iridescence
    ("fcf879f8a407a4a9", 37), // standard_translucency
    ("ffa23aec3187f880", 45), // standard_fabric
];
const BATCH: u8 = 0x80;

/// Where program `hash` has its tint, if it is one of [`TINTS`].
fn tint(hash: &str) -> Option<u8> {
    TINTS.binary_search_by_key(&hash, |t| t.0).ok().map(|at| TINTS[at].1)
}

/// Where program `hash` has its glow, if it is one of [`GLOWS`].
pub(crate) fn glow(hash: &str) -> Option<u8> {
    GLOWS.binary_search_by_key(&hash, |g| g.0).ok().map(|at| GLOWS[at].1)
}

/// What an entry of a table's list names, for a program of a later list. `H` holds a view ([`Hold`]).
pub(crate) enum Seen<H> {
    /// A view, by its word in the list, held.
    Held(u32, H),
    /// The null slot, which stays.
    Null(u32),
    /// Bytes of the fed heap, by their word (`larp_shader::emit::BYTES_IN_HEAP`): no slot, and nothing to hold. The place stands for the run.
    Bytes(u32),
    /// A slot no one can hold: another view may be there when the later list runs.
    Loose,
}

/// What the pass is told by slot, and who holds the views meanwhile. A view is let go by dropping its [`Hold`], which waits for the
/// lists that are live then: so a slot is only read from here with the lock held and by a list that is live.
struct Told<H> {
    /// The frame, and the near and the far world's lists.
    lists: Option<(u32, [(u32, Option<H>); 2])>,
    portals: Option<(u32, u32, H)>,
    /// What the materials take: the hit programs' constants ([`CONSTANTS`]), the objects' own brightness ([`OBJECT_GLOWS`]) and the
    /// rows of their palettes ([`TINT_ROWS`]).
    materials: [Option<(u32, u32, Option<H>)>; 10],
    /// The last runs' own views ([`LEFT`]), by the frame, the newest last.
    left: VecDeque<(u32, [Option<H>; 3])>,
    /// The runs of the pass so far.
    runs: u64,
    /// Second reflections were on at the last run.
    on: bool,
    /// The kinds of reflection, a bit each, whose head may name a run that made answers.
    heads: u32,
}

static TOLD: Mutex<Told<Hold>> = Mutex::new(Told::new());

/// What one run of the pass is told of the above.
#[derive(Debug, PartialEq, Eq)]
struct Run {
    run: u64,
    /// The frame's number for `second_kept`.
    frame: u32,
    lists: [u32; 2],
    portals: u32,
}

impl<H> Told<H> {
    const fn new() -> Self {
        Told { lists: None, portals: None, materials: [const { None }; 10], left: VecDeque::new(), runs: 0, on: false, heads: 0 }
    }

    /// Both or none: the pass asks only one of them whether it is there.
    fn set_lists(&mut self, frame: u32, near: Seen<H>, far: Seen<H>) {
        let one = |seen| match seen {
            Seen::Held(word, hold) => Some((word, Some(hold))),
            Seen::Null(word) => Some((word, None)),
            Seen::Bytes(_) | Seen::Loose => None,
        };
        self.lists = one(near).zip(one(far)).map(|(near, far)| (frame, [near, far]));
    }

    fn set_portals(&mut self, frame: u32, list: Seen<H>) {
        self.portals = match list {
            Seen::Held(word, hold) => Some((frame, word, hold)),
            _ => None,
        };
    }

    /// `which`: 0 the constants, 1 the objects' brightness, 2 the palettes' rows, 3 the paints, 4 their layers.
    fn set_material(&mut self, frame: u32, which: usize, list: Seen<H>) {
        self.materials[which] = match list {
            Seen::Held(word, hold) => Some((frame, word, Some(hold))),
            // The rows lie in the title's graphics heap, where they get no view of their own: the pass reads them there by their place, as
            // it reads its own tables' entries (`same_of` in the shader). Untold, every colour from a palette's row was the bare picture's.
            Seen::Bytes(word) if which == ROWS => Some((frame, word, None)),
            _ => None,
        };
    }

    /// Their slots for the run that was just made ([`Told::run`] lets go the old ones), or 0.
    fn material_slots(&self, staged: bool) -> [u32; 10] {
        self.materials.each_ref().map(|g| g.as_ref().filter(|_| staged).map_or(0, |g| g.1))
    }

    /// Lets go what no run takes any more at `frame`.
    fn forget(&mut self, frame: u32) {
        let old = |told: u32, last: u32| frame.wrapping_sub(told) > last;
        if self.lists.as_ref().is_some_and(|l| old(l.0, LISTS_LAST)) {
            self.lists = None;
        }
        if self.portals.as_ref().is_some_and(|p| old(p.0, PORTALS_LAST)) {
            self.portals = None;
        }
        for one in &mut self.materials {
            // (told after the pass ran, as the portals are)
            if one.as_ref().is_some_and(|g| old(g.0, PORTALS_LAST)) {
                *one = None;
            }
        }
        while self.left.front().is_some_and(|l| old(l.0, LEFT_LAST)) {
            self.left.pop_front();
        }
    }

    /// A run of the pass at `frame`. `staged`: its view heap is the one the slots are of. `left`: its own views it leaves behind.
    fn run(&mut self, frame: u32, staged: bool, left: Option<[Seen<H>; 3]>) -> Run {
        self.forget(frame);
        let run = self.runs;
        self.runs += 1;
        let left = left.unwrap_or([Seen::Loose, Seen::Loose, Seen::Loose]);
        let safe = staged && !left.iter().any(|seen| matches!(seen, Seen::Loose));
        let held = left.map(|seen| if let Seen::Held(_, hold) = seen { Some(hold) } else { None });
        self.left.push_back((frame, held));
        while self.left.len() > LEFT_RUNS + 1 {
            self.left.pop_front();
        }
        let lists = self.lists.as_ref().filter(|_| staged).map_or([0; 2], |l| [l.1[0].0, l.1[1].0]);
        let portals = self.portals.as_ref().filter(|_| staged).map_or(0, |p| p.1);
        // (The later runs take nothing of a frame this far off: `told.frame - head.y > 2`. Nor do two such runs of each other, of
        // the few that are looked back over.)
        let far = 1 << 31 | (run as u32 & 3) << 28;
        Run { run, frame: if safe { frame } else { frame.wrapping_add(far) }, lists, portals }
    }

    /// Whether the run that is recorded, of `kind`, goes through its second reflections, and whether they have room for answers.
    /// Switched off, one more run of each kind goes through them without: it leaves a head that names no run, where the hit
    /// programs would else find the last answers for ever.
    fn second(&mut self, on: bool, kind: u32) -> (bool, bool) {
        let bit = 1 << kind.min(3);
        if on {
            // (Just switched on, a run on its way without room may have found it again: any head may name a run.)
            self.heads |= if self.on { bit } else { 7 };
        }
        self.on = on;
        let second = on || self.heads & bit != 0;
        if !on {
            self.heads &= !bit;
        }
        HEADS.store(self.heads != 0, Relaxed);
        (second, on)
    }
}

/// Whether [`Told::heads`] has any.
static HEADS: AtomicBool = AtomicBool::new(false);

fn told() -> std::sync::MutexGuard<'static, Told<Hold>> {
    TOLD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Says once for each list told and each way what kind of view it was.
pub(crate) fn note<H>(what: usize, seen: &Seen<H>) {
    static SAID: AtomicU32 = AtomicU32::new(0);
    let (way, text) = match seen {
        Seen::Held(..) => (0, "a kept view, held"),
        Seen::Null(_) => (1, "the null slot"),
        Seen::Bytes(_) => (2, "bytes of the fed heap (told for the palettes' rows alone)"),
        Seen::Loose => (3, "a slot that cannot be held, not told"),
    };
    let bit = 1u32 << (what * 4 + way);
    if SAID.load(Relaxed) & bit == 0 && SAID.fetch_or(bit, Relaxed) & bit == 0 {
        let name = ["near instances", "far instances", "portals", "cards towards the sun", "cells", "probes", "distances", "what materials take"][what];
        tracing::info!(list = name, "reflections' sun ray pass: told {text}");
    }
}

struct Made {
    words: ID3D12Resource,
    data: usize,
    _heap: Option<windows::Win32::Graphics::Direct3D12::ID3D12Heap>,
}

// SAFETY: D3D12 objects are free-threaded; `data` is a persistent mapping.
unsafe impl Send for Made {}
// SAFETY: as above.
unsafe impl Sync for Made {}

/// The answers' buffer, its length and the pixels a picture of it has room for: some 500 MiB at 1440p and 1.1 GiB at 4K, so only made once second reflections are on (the shade of cars and
/// people needs the words alone).
struct Answers(ID3D12Resource, u64, u32);

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Answers {}
// SAFETY: as above.
unsafe impl Sync for Answers {}

static MADE: OnceLock<Option<Made>> = OnceLock::new();
static ANSWERS: OnceLock<Option<Answers>> = OnceLock::new();
/// Whether the replacement that makes the answers is there.
static READY: OnceLock<bool> = OnceLock::new();
/// Whether each view heap (by its number) shows the answers. One not there has shown its null slot to no list yet.
static SHOWN: Mutex<Option<HashMap<u64, bool>>> = Mutex::new(None);
/// Whether hit programs may have been bound with no [`settle`] before them.
static UNSEEN: AtomicBool = AtomicBool::new(false);
/// Whether the title has no sun out (its pass does not run then, but for us).
static NO_SUN: AtomicBool = AtomicBool::new(false);
/// Where the camera is in the world, as the bits of three floats.
static CAMERA: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
/// The title's frames, as [`set_camera`] counts them.
static FRAME: AtomicU32 = AtomicU32::new(0);

/// What takes answers: [`OFF`], [`FEW`] or [`ALL`].
static LEVEL: AtomicU32 = AtomicU32::new(FEW);
const OFF: u32 = 0;
/// Panes and vehicles, which are near-mirrors, and what nearly all of the difference is.
const FEW: u32 = 1;
const ALL: u32 = 2;

/// The menu's row; `None` is what this build does without one.
pub fn ask(level: Option<u32>) {
    LEVEL.store(level.unwrap_or(FEW).min(ALL), Relaxed);
}

/// Whether they can be made: the pass that makes them is a replacement of ours.
pub fn ready() -> bool {
    // (kept only once the folder of replacements was read)
    READY.get().copied().unwrap_or_else(|| {
        crate::shader_replace::has(PASS, "compute").is_some_and(|has| *READY.get_or_init(|| has))
    })
}

fn level() -> u32 {
    crate::live::switch("mirror").map_or_else(|| LEVEL.load(Relaxed), |n| n.clamp(0, 2) as u32)
}

/// Whether the pass is to tell what cars and people take from the light around.
fn shade() -> bool {
    crate::live::switch("car_shade").is_none_or(|n| n > 0)
}

/// Whether the third program of the pass is to make the lamps' glow in the air of the reflected way. It needs the heads of the answers.
fn air_lamps() -> bool {
    crate::live::switch("air_lamps").is_none_or(|n| n > 0) && on()
}

/// Whether the third program of the pass is to send the shadow rays to lamps with no shadow map: by night, while the hit programs are
/// told of losses at all ([`shade`]).
fn lamp_walls() -> bool {
    NO_SUN.load(Relaxed) && crate::live::switch("lamp_walls").is_none_or(|n| n > 0) && shade()
}

/// Whether the third program of the pass is to make the city's glow there: by night. By day the sky is some 100,000 times as bright as it.
fn city_glow() -> bool {
    NO_SUN.load(Relaxed) && crate::live::switch("city_glow").is_none_or(|n| n > 0) && on()
}

/// Whether the fifth program of the pass is to take the sun of the far plants' cards once more, with the depth their picture tells
/// (`card_relief.hlsli`): by day. It needs the lists of the instances ([`Told::second`]), and knows the day by [`pass_word`]'s bit 9.
pub(crate) fn far_cards() -> bool {
    !NO_SUN.load(Relaxed) && crate::live::switch("far_cards").is_none_or(|n| n > 0) && on()
}

/// Whether the third program of the pass has anything to do. What it does it is told apart ([`words::AIR`], [`pass_word`]).
pub(crate) fn third() -> bool {
    air_lamps() || lamp_walls() || city_glow()
}

/// Whether the fourth program is to run: the shadow of lamps with no map on what the hits' own second and near rays met, in the answers.
/// The third runs then too ([`lamp_walls`] is a part of [`third`]).
pub(crate) fn fourth() -> bool {
    lamp_walls() && on() && crate::live::switch("lamp_seconds").is_none_or(|n| n > 0)
}

thread_local! {
    /// Whether the run this thread sent the words for last goes in smaller programs, and then whether those words say night ([`split`]).
    static SPLIT: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Whether the pass' first two programs give way to the smaller ones (`shader_replace::split_variants`) in the run whose words this thread
/// has just sent. Those keep all they know of a pixel in the answers' buffer, so they need it, and light what a ray met by the title's
/// list of instances, so they need that. Without either the two run as before, and it is `None`. Else whether it is a run by night: by its
/// words, not by what [`night`] says a moment later, as the programs of one time of day do nothing under the words of the other.
pub(crate) fn split() -> Option<bool> {
    SPLIT.get()
}

/// A program is bound while nothing here is asked for ([`awake`]): what this thread's last run was told no longer holds.
pub(crate) fn told_nothing() {
    SPLIT.set(None);
}

/// Whether second reflections are asked for.
pub(crate) fn on() -> bool {
    level() != OFF
}

/// Whether anything of ours is asked for and can be made, or is just switched off and has heads to empty ([`Told::second`]).
pub fn wanted() -> bool {
    (on() || shade() || HEADS.load(Relaxed)) && ready()
}

/// Whether the sun is not out ([`set_sun`]).
pub(crate) fn night() -> bool {
    NO_SUN.load(Relaxed)
}

/// Tells whether the sun is out: at night the title does not run the pass, and our part of the
/// title's code (`larp-hle`, `rtultra::mirror`) has it run for the second rays alone.
pub fn set_sun(out: bool) {
    NO_SUN.store(!out, Relaxed);
}

/// Tells where the camera is in the world, once a frame. The pass' own tables have no view with it, and all else in them goes from the
/// camera; a frame's difference is of no account for what it is used for (heights in the air, the ground's map).
pub fn set_camera(at: [f32; 3]) {
    for (to, v) in CAMERA.iter().zip(at) {
        to.store(v.to_bits(), Relaxed);
    }
    FRAME.fetch_add(1, Relaxed);
    // (The frame is read with the lock held, here and by the runs: a run that takes a slot is before the end of its hold.)
    let mut told = told();
    told.forget(FRAME.load(Relaxed));
}

/// Tells the title's lists of instances, near and far, of the frame that is recorded.
pub(crate) fn set_lists(near: Seen<Hold>, far: Seen<Hold>) {
    note(0, &near);
    note(1, &far);
    let mut told = told();
    told.set_lists(FRAME.load(Relaxed), near, far);
}

/// Tells the hit programs' constants (`which` 0, [`CONSTANTS`]), the objects' own brightness (1, [`OBJECT_GLOWS`]), the rows of their palettes (2, [`TINT_ROWS`]),
/// the cars' paints (3, [`PAINTS`]), the paints' layers (4, [`PAINT_LAYERS`]), the stickers (5, [`STICKERS`]), [`EVEN_LIGHT`] (6), or for the
/// light in the air [`CITY_MAP`] (7), [`CLOUD_COVER`] (8) and [`CLOUD_NOISE`] (9).
pub(crate) fn set_material(which: usize, list: Seen<Hold>) {
    note(7, &list);
    told().set_material(FRAME.load(Relaxed), which, list);
}

/// Tells the title's list of portals ([`PORTAL_LIST`]).
pub(crate) fn set_portals(list: Seen<Hold>) {
    note(2, &list);
    let mut told = told();
    told.set_portals(FRAME.load(Relaxed), list);
}

/// Whether a bind has to look at all.
pub(crate) fn awake() -> bool {
    let awake = wanted();
    if !awake && !UNSEEN.load(Relaxed) && ready() {
        UNSEEN.store(true, Relaxed);
    }
    awake
}

fn takes(hash: &str) -> Option<bool> {
    PROGRAMS.binary_search_by_key(&hash, |p| p.0).ok().map(|at| PROGRAMS[at].1)
}

pub(crate) fn is_program(hash: &str) -> bool {
    hash == PASS || takes(hash).is_some()
}

fn room(size: Option<[u32; 2]>) -> u64 {
    let [w, h] = size.unwrap_or([3840, 2160]).map(|n| u64::from(n.clamp(64, 16384)));
    // (rounded up: the title rounds its sizes to its tiles)
    w.next_multiple_of(64) * h.next_multiple_of(64)
}

/// The words, and behind them the far lamps ([`crate::far_lamps`]).
const WORDS_SIZE: u64 = (crate::far_lamps::AT + crate::far_lamps::SPACE) as u64;
const _: () = assert!(words::COUNT * 4 <= crate::far_lamps::AT);

/// Where the CPU writes the far lamps.
pub(crate) fn space() -> Option<usize> {
    made().map(|m| m.data + crate::far_lamps::AT)
}

fn made() -> Option<&'static Made> {
    MADE.get_or_init(|| {
        let host = crate::host::host()?;
        // On the card, where it lets the CPU write there: the pass reads them for every pixel, and from system memory that
        // made it four times as slow in most starts of the game, and not in others.
        let size = WORDS_SIZE;
        let (words, data, heap) = match host.uav_buffer_in_gpu_upload_heap(Pool::RayTracing, size, 0) {
            Some((words, heap, data)) => (words, data, Some(heap)),
            None => host.shared_buffer(Pool::RayTracing, size).map(|(words, data)| (words, data, None))?,
        };
        let on_card = heap.is_some();
        crate::host::name(&words, || "second reflections: words".into());
        let made = Made { words, data: data as usize, _heap: heap };
        tracing::info!(on_card, "second reflections: the words for the pass");
        Some(made)
    })
    .as_ref()
}

/// The buffer of the answers, if second reflections are on. Once made it stays: lists of earlier frames may still use it.
fn answers() -> Option<&'static Answers> {
    if !on() {
        return None;
    }
    ANSWERS
        .get_or_init(|| {
            let room = room(crate::pager::configured_output_size());
            let bytes = answers_bytes(room);
            let host = crate::host::host()?;
            // Some 500 MiB at 1440p and 1.1 GiB at 4K: more than a tenth of the card is too much. Without the buffer the pass does
            // the rest of its work. (A smaller room is no way out: the small programs do nothing for a picture larger than it.)
            let card = host.adapter_memory();
            if card != 0 && bytes > card / 10 {
                tracing::warn!(mib = bytes >> 20, "second reflections: off, too large for this card at this output size");
                return None;
            }
            let buffer = host.uav_buffer(Pool::RayTracing, bytes)?;
            crate::host::name(&buffer, || "second reflections".into());
            tracing::info!(mib = bytes >> 20, "second reflections: the buffer of what smooth things mirror");
            Some(Answers(buffer, bytes, room as u32))
        })
        .as_ref()
}

impl Made {
    fn word(&self, at: usize) -> &std::sync::atomic::AtomicU32 {
        assert!(at < words::COUNT);
        // SAFETY: a dword of the mapping, which lives as long as the program; the card only reads it.
        unsafe { &*(self.data as *const std::sync::atomic::AtomicU32).add(at) }
    }

    fn put(&self, at: usize, word: u32) {
        self.word(at).store(word, Relaxed);
    }
}

/// A new view heap: no answers, so that a hit program reads none there, and the words, for good.
pub(crate) fn begin(heap: &HostHeap) {
    let first = heap.first_single();
    if first != larp_shader::emit::heap_view_slot() {
        return;
    }
    heap.null_raw_uav_at(larp_shader::emit::mirror_slot());
    match made() {
        Some(made) => heap.raw_at(larp_shader::emit::mirror_words_slot(), &made.words, 0, WORDS_SIZE),
        None => heap.null_raw_uav_at(larp_shader::emit::mirror_words_slot()),
    }
}

/// Before one of the programs ([`is_program`]) is bound with `heap`: has the heap show the answers once second reflections
/// are on, and from then on for good. Lists the card still runs may read the slot, and D3D12 forbids writing it under them.
/// Mostly there is none: with the switch on from the start this comes before the first program that reads it. Switched on
/// later, the card is waited for once ([`card_done`]).
pub(crate) fn settle(heap: &HostHeap) {
    if heap.first_single() != larp_shader::emit::heap_view_slot() {
        return;
    }
    let answers = answers();
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let shown = shown.get_or_insert_default();
    let was = shown.get(&heap.paging_id()).copied();
    let Some(Answers(buffer, bytes, _)) = answers else {
        shown.entry(heap.paging_id()).or_insert(false);
        return;
    };
    if was == Some(true) {
        return;
    }
    let read = was.is_some() || UNSEEN.load(Relaxed);
    let idle = !read || card_done(crate::host::started, crate::host::finished, std::time::Duration::from_millis(250));
    heap.raw_uav_at(larp_shader::emit::mirror_slot(), buffer, 0, *bytes);
    shown.insert(heap.paging_id(), true);
    tracing::info!(waited = read, idle, "second reflections: the view heap shows the answers");
}

/// Waits until the card has run all that was sent to it, at most `most`: whether it has. Who records waits here, so little more
/// is sent meanwhile, and a submission counts as started well before its lists go to the card.
fn card_done(started: impl Fn() -> u64, finished: impl Fn() -> u64, most: std::time::Duration) -> bool {
    let since = std::time::Instant::now();
    // (The finished first: it never passes the started.)
    while {
        let done = finished();
        done < started()
    } {
        if since.elapsed() >= most {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    true
}

/// Whether a run can go in smaller programs: with second rays, room for its answers and both lists of instances.
fn splits(second: bool, room: u32, lists: [u32; 2]) -> bool {
    second && room != 0 && lists.iter().all(|&list| list != 0)
}

/// The user data `values` of program `hash`, before it is sent. Of the pass alone: `staged`, whether it is bound with the view
/// heap that has the staged views, and its own views it leaves behind ([`LEFT`]).
pub(crate) fn words_of(hash: &str, values: &mut [u32], staged: bool, left: Option<[Seen<Hold>; 3]>) {
    if hash == PASS {
        SPLIT.set(None);
    }
    if !wanted() {
        return;
    }
    let Some(made) = made() else { return };
    if hash == PASS {
        let end = crate::live::switch("mirror_rough").unwrap_or(END).clamp(1, 100) as f32 / 100.0;
        made.put(words::FADE, fade(end));
        made.put(words::SKY, crate::own_sky::told());
        for (k, seen) in left.iter().flatten().enumerate() {
            note(4 + k, seen);
        }
        let answers = answers();
        let kind = values.get(KIND_DWORD).copied().unwrap_or(0);
        let (run, second, materials) = {
            let mut told = told();
            let run = told.run(FRAME.load(Relaxed), staged, left);
            let (second, answers_too) = told.second(answers.is_some(), kind);
            made.put(words::ROOM, answers.filter(|_| answers_too).map_or(0, |a| a.2));
            made.put(words::AIR, answers.filter(|_| answers_too && (air_lamps() || city_glow())).map_or(0, |a| air_place(u64::from(a.2)) as u32));
            let lamps = answers.filter(|_| answers_too).map_or((0, 0), |a| (crate::far_lamps::place(), lit_place(u64::from(a.2)) as u32));
            made.put(words::LIT, lamps.1);
            made.put(words::BACK, answers.filter(|_| lamps.1 != 0).map_or(0, |a| back_place(u64::from(a.2)) as u32));
            made.put(words::LAMPS, lamps.0);
            // By night: under the sun its few rays leave lawns and pavement lighter than the street has them.
            let shine = crate::live::switch("rough_lobe").map_or_else(night, |n| n > 0);
            made.put(words::LOBE, answers.filter(|_| answers_too && shine).and_then(|a| lobe_place(u64::from(a.2))).map_or(0, |place| place as u32));
            let materials = told.material_slots(staged);
            (run, second, materials)
        };
        // (the switch is read once here: a dispatch asks several times)
        let small = crate::live::switch("pass_split").is_none_or(|n| n > 0);
        let dark = night();
        SPLIT.set((small && splits(second, made.word(words::ROOM).load(Relaxed), run.lists)).then_some(dark));
        let at = words::RUN + words::RUN_WORDS * (tag(run.run) as usize % words::RUNS);
        let [x, y, z] = CAMERA.each_ref().map(|v| v.load(Relaxed));
        let own = [run.lists[0], run.lists[1], run.frame, run.portals, x, y, z];
        for (k, word) in own.into_iter().enumerate() {
            made.put(at + k, word);
        }
        let at = words::GLOW_WORDS * (tag(run.run) as usize % words::RUNS);
        for (k, slot) in materials.into_iter().enumerate() {
            let place = match k {
                0..3 => words::GLOW + k,
                3..7 => words::PAINT + k - 3,
                _ => words::CITY + k - 7,
            };
            made.put(at + place, slot);
        }
        made.put(at + words::CITY + 3, u32::from(air_lamps()) | u32::from(city_glow()) << 1 | u32::from(far_cards()) << 2);
        if let Some(word) = values.get_mut(PASS_DWORD) {
            let red = crate::live::switch("mirror_red").is_some_and(|n| n > 0);
            *word = pass_word(*word, [second, dark, red, shade(), lamp_walls()], run.run);
        }
        return;
    }
    let Some(number) = values.get(NUMBER_DWORD).map(|&n| n as usize).filter(|&n| n < words::NUMBERS) else {
        return;
    };
    // (a program's places never change: written once)
    for (place, placed, first) in [(glow(hash), &PLACED, words::PLACES), (tint(hash), &TINTED, words::TINTS)] {
        let Some(place) = place else { continue };
        let at = number / 4;
        if mark(&placed[at], u32::from(place) << (number % 4 * 8), true) {
            pass_on(&placed[at], made.word(first + at));
        }
    }
    if let Some(near) = takes(hash) {
        let at = number / 32;
        if mark(&TAKEN[at], 1 << (number % 32), near || level() == ALL) {
            pass_on(&TAKEN[at], made.word(words::TAKES + at));
        }
    }
}

/// The bits of [`words::TAKES`] as they should be. The words themselves are in the card's memory, where the CPU's reads
/// take long, and this is asked at every bind of a hit program.
static TAKEN: [AtomicU32; words::NUMBERS / 32] = [const { AtomicU32::new(0) }; words::NUMBERS / 32];

/// The bytes of [`words::PLACES`], in the same way.
static PLACED: [AtomicU32; words::NUMBERS / 4] = [const { AtomicU32::new(0) }; words::NUMBERS / 4];

/// The bytes of [`words::TINTS`].
static TINTED: [AtomicU32; words::NUMBERS / 4] = [const { AtomicU32::new(0) }; words::NUMBERS / 4];

/// Sets or clears `bit`; whether that changed it.
fn mark(word: &AtomicU32, bit: u32, on: bool) -> bool {
    if (word.load(Relaxed) & bit != 0) == on {
        return false;
    }
    let was = if on { word.fetch_or(bit, SeqCst) } else { word.fetch_and(!bit, SeqCst) };
    (was & bit != 0) != on
}

/// Writes `from` to the card's `to`, again if another thread changed it meanwhile: the last one to write has the last word.
fn pass_on(from: &AtomicU32, to: &AtomicU32) {
    loop {
        let word = from.load(SeqCst);
        to.store(word, SeqCst);
        if from.load(SeqCst) == word {
            return;
        }
    }
}

/// The pass' dword: the title's byte, bit 8 second reflections, bit 9 no sun, bit 10 red, bit 11 the shade of cars
/// and people, bit 12 the rays to lamps with no shadow map, and from bit 16 the run's tag, 15 bits and never 0, which an answer must have to be taken. By run and not by frame: the title records its
/// kinds of reflection on their own, and its frame's number turns while it does.
fn pass_word(title: u32, bits: [bool; 5], run: u64) -> u32 {
    let bits = bits.iter().enumerate().fold(0, |all, (k, on)| all | u32::from(*on) << (8 + k));
    title & 0xff | bits | tag(run) << 16
}

fn tag(run: u64) -> u32 {
    (run % 0x7fff) as u32 + 1
}

fn fade(end: f32) -> u32 {
    let half = |v: f32| {
        // (0.01 to 200: a half float's ordinary numbers)
        let bits = v.to_bits();
        ((bits >> 23) - 112) << 10 | bits >> 13 & 0x3ff
    };
    half(end) | half(1.0 / (end * (1.0 - WHOLE))) << 16
}

/// Whether program `hash` is the pass and makes answers: the title knows nothing of what it writes
/// then, so the hit programs of the picture before have to be done with it, and those of its own
/// have to wait for it.
pub(crate) fn waits(hash: &str) -> bool {
    hash == PASS && wanted()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_are_in_order_and_are_those_that_take_answers() {
        assert!(PROGRAMS.is_sorted_by_key(|p| p.0));
        assert_eq!(PROGRAMS.len(), larp_shader::mirror::count());
        assert!(is_program(PASS) && is_program("9aa61fc93f91d095") && !is_program("819b5549368af520"));
        assert!(GLOWS.is_sorted_by_key(|g| g.0));
        assert_eq!((glow("58a085bb8210cccc"), glow("664a24a19f9df45a"), glow(HIT)), (Some(5), Some(38), None));
        assert!(TINTS.is_sorted_by_key(|t| t.0) && TINTS.iter().all(|t| t.1 & !BATCH != 0));
        assert_eq!((tint(HIT), tint("d5ef4f2bb16d9fa3"), tint(PASS)), (Some(38), Some(BATCH | 40), None));
        assert_eq!((takes("9aa61fc93f91d095"), takes("2bf91065944bcff4"), takes("d43289c11944a7a1")), (Some(true), Some(true), Some(false)));
    }

    #[test]
    fn the_word_keeps_the_titles_byte_and_a_tag_that_is_never_nothing() {
        assert_eq!(pass_word(1, [true, true, false, false, false], 0), 0x0001_0301);
        assert_eq!(pass_word(0, [true, false, true, false, false], 0x7ffe), 0x7fff_0500);
        assert_eq!(pass_word(0, [false, false, false, true, false], 0x7ffe), 0x7fff_0800);
        // (lamp_walls.hlsli asks for the bits 9, 11 and 12)
        assert_eq!(pass_word(0, [false, true, false, true, true], 0x7ffe), 0x7fff_1a00);
        assert_eq!(pass_word(0, [false; 5], 0x7fff) >> 16, 1);
    }

    #[test]
    fn what_takes_answers_is_written_only_when_it_changes() {
        let word = AtomicU32::new(0);
        assert!(mark(&word, 4, true) && !mark(&word, 4, true));
        assert!(mark(&word, 1, true) && mark(&word, 4, false) && !mark(&word, 4, false));
        assert_eq!(word.load(Relaxed), 1);
    }

    #[test]
    fn the_card_ends_with_the_last_of_many_threads_words() {
        for _ in 0..200 {
            let (ours, card) = (AtomicU32::new(0xffff_0000), AtomicU32::new(0xffff_0000));
            std::thread::scope(|s| {
                for t in 0..8u32 {
                    let (ours, card) = (&ours, &card);
                    s.spawn(move || {
                        for (bit, on) in [(1 << t, true), (1 << (t + 16), false), (1 << (t + 8), true), (1 << (t + 8), false)] {
                            if mark(ours, bit, on) {
                                pass_on(ours, card);
                            }
                        }
                    });
                }
            });
            assert_eq!((ours.load(Relaxed), card.load(Relaxed)), (0xff00_00ff, 0xff00_00ff));
        }
    }

    /// A hold that counts how many like it there are.
    use std::sync::Arc;
    fn held(word: u32, view: &Arc<()>) -> Seen<Arc<()>> {
        Seen::Held(word, view.clone())
    }

    #[test]
    fn a_told_slot_is_held_as_long_as_it_is_handed_out() {
        let (view, mut told) = (Arc::new(()), Told::new());
        // (The count of frames goes round.)
        told.set_portals(u32::MAX, held(7, &view));
        told.set_lists(u32::MAX, held(8, &view), held(9, &view));
        let run = told.run(1, true, None);
        assert_eq!((run.lists, run.portals, Arc::strong_count(&view)), ([8, 9], 7, 4));
        let run = told.run(2, true, None);
        assert_eq!((run.lists, run.portals, Arc::strong_count(&view)), ([0, 0], 7, 2));
        told.forget(4);
        assert_eq!((told.run(4, true, None).portals, Arc::strong_count(&view)), (0, 1));
    }

    #[test]
    fn what_materials_take_is_told_as_long_as_it_is_held() {
        let (view, mut told) = (Arc::new(()), Told::new());
        told.set_material(1, 0, held(7, &view));
        told.set_material(3, 1, held(8, &view));
        told.run(3, true, None);
        assert_eq!((told.material_slots(true), told.material_slots(false)), ([7, 8, 0, 0, 0, 0, 0, 0, 0, 0], [0; 10]));
        told.run(6, true, None);
        assert_eq!((told.material_slots(true), Arc::strong_count(&view)), ([0, 8, 0, 0, 0, 0, 0, 0, 0, 0], 2));
        told.set_material(6, 1, Seen::Loose);
        assert_eq!((told.material_slots(true), Arc::strong_count(&view)), ([0; 10], 1));
        // The rows are told by their place in the fed heap too, and no other list.
        let place = 1 << 31 | 0xa2_8008;
        for which in 0..10 {
            told.set_material(6, which, Seen::Bytes(place));
        }
        assert_eq!(told.material_slots(true), [0, 0, place, 0, 0, 0, 0, 0, 0, 0]);
        told.run(11, true, None);
        assert_eq!(told.material_slots(true), [0; 10]);
        assert_eq!((words::GLOW * 4, words::PLACES * 4, words::TINTS * 4, words::PAINT * 4), (672, 928, 1952, 2976));
        // (air_city.hlsli, CITY_PLACES)
        assert_eq!((words::CITY * 4, words::COUNT * 4), (3232, 3488));
    }

    #[test]
    fn a_slot_that_cannot_be_held_is_not_told() {
        let (view, mut told) = (Arc::new(()), Told::new());
        for seen in [Seen::Loose, Seen::Bytes(1 << 31 | 5), Seen::Null(5)] {
            told.set_portals(1, held(7, &view));
            told.set_portals(1, seen);
            assert_eq!((told.run(1, true, None).portals, Arc::strong_count(&view)), (0, 1));
        }
        // The instances' lists come together or not at all; the null slot is a list of nothing.
        told.set_lists(1, held(8, &view), Seen::Loose);
        assert_eq!((told.run(1, true, None).lists, Arc::strong_count(&view)), ([0, 0], 1));
        told.set_lists(1, held(8, &view), Seen::Null(5));
        assert_eq!(told.run(1, true, None).lists, [8, 5]);
        // Slots of the heap with the staged views say nothing in another one.
        told.set_portals(1, held(7, &view));
        let run = told.run(1, false, None);
        assert_eq!((run.lists, run.portals), ([0, 0], 0));
    }

    #[test]
    fn what_a_run_leaves_is_held_for_the_runs_that_may_take_it() {
        let (view, mut told) = (Arc::new(()), Told::new());
        let left = |view: &Arc<()>| Some([held(1, view), held(2, view), Seen::Null(3)]);
        assert_eq!(told.run(10, true, left(&view)).frame, 10);
        let other = Arc::new(());
        for _ in 0..3 {
            told.run(10, true, left(&other));
            assert_eq!(Arc::strong_count(&view), 3);
        }
        told.run(10, true, left(&other));
        assert_eq!(Arc::strong_count(&view), 1);
        // With no runs any more they go by the frame.
        told.forget(12);
        assert_eq!(Arc::strong_count(&other), 9);
        told.forget(13);
        assert_eq!(Arc::strong_count(&other), 1);
    }

    #[test]
    fn no_run_takes_what_another_could_not_hold() {
        let (view, mut told) = (Arc::new(()), Told::new());
        // (`second_kept`: not of a frame that is more than two off, the count as it is without a sign.)
        let taken = |now: u32, then: u32| now.wrapping_sub(then) <= 2;
        for frame in [0, 5, u32::MAX, 1 << 31] {
            let loose = told.run(frame, true, Some([held(1, &view), Seen::Loose, held(3, &view)])).frame;
            let (none, elsewhere) = (told.run(frame, true, None).frame, told.run(frame, false, Some([held(1, &view), held(2, &view), held(3, &view)])).frame);
            for later in 0..3 {
                let now = told.run(frame.wrapping_add(later), true, Some([held(1, &view), Seen::Bytes(1 << 31), held(3, &view)])).frame;
                assert!(!taken(now, loose) && !taken(now, none) && !taken(now, elsewhere), "{frame} {later}");
                assert_eq!(now, frame.wrapping_add(later));
            }
            // Nor one that could not hold its own either, of the three runs before it.
            let loose: Vec<u32> = [0, 0, 0, 1, 1, 2, 2, 2].map(|later| told.run(frame.wrapping_add(later), true, None).frame).to_vec();
            for (i, now) in loose.iter().enumerate() {
                assert!(loose[i.saturating_sub(3)..i].iter().all(|then| !taken(*now, *then)), "{frame} {i}");
            }
        }
    }

    #[test]
    fn switched_off_each_kind_empties_its_head_once() {
        let mut told = Told::<()>::new();
        // Off from the start: nothing to empty.
        assert_eq!((told.second(false, 0), told.heads), ((false, false), 0));
        assert_eq!((told.second(true, 0), told.second(true, 1)), ((true, true), (true, true)));
        assert_eq!((told.second(false, 0), told.second(false, 0)), ((true, false), (false, false)));
        assert_eq!((told.second(false, 1), told.second(false, 2), told.heads), ((true, false), (true, false), 0));
        // On again and off with no run of the other kinds between: their heads are emptied again.
        told.second(true, 0);
        assert_eq!((told.second(false, 2), told.second(false, 2)), ((true, false), (false, false)));
    }

    #[test]
    fn the_card_is_waited_for_and_not_for_ever() {
        let ms = std::time::Duration::from_millis;
        assert!(card_done(|| 3, || 3, ms(0)));
        assert!(!card_done(|| 3, || 2, ms(3)));
        let done = std::cell::Cell::new(0);
        let finished = || {
            done.set(done.get() + 1);
            done.get()
        };
        assert!(card_done(|| 4, finished, ms(5000)));
        assert_eq!(done.get(), 4);
    }

    /// The words stand where `second_ray.hlsli` reads them (`second_told`).
    #[test]
    fn the_words_are_where_the_pass_reads_them() {
        assert_eq!([words::FADE, words::ROOM, words::AIR, words::SKY, words::RUN].map(|w| w * 4), [128, 132, 136, 140, 160]);
        assert_eq!((words::RUN_WORDS * 4, words::RUNS), (32, 16));
    }

    #[test]
    fn the_fade_ends_where_it_is_asked_to() {
        let float = |h: u32| f32::from_bits((h >> 10) + 112 << 23 | (h & 0x3ff) << 13);
        let word = fade(0.35);
        let (end, slope) = (float(word & 0xffff), float(word >> 16));
        assert!((end - 0.35).abs() < 1e-3);
        assert!(((end - 0.35 * WHOLE) * slope - 1.0).abs() < 1e-2);
        for n in 1..=100 {
            assert!(float(fade(n as f32 / 100.0) >> 16) > 0.0);
        }
    }

    #[test]
    fn a_run_goes_in_smaller_programs_only_with_its_answers_and_lists() {
        assert!(splits(true, 2560 * 1472, [5, 6]));
        assert!(!splits(false, 2560 * 1472, [5, 6]));
        assert!(!splits(true, 0, [5, 6]));
        assert!(!splits(true, 2560 * 1472, [0, 6]) && !splits(true, 2560 * 1472, [5, 0]));
    }

    #[test]
    fn a_run_nothing_was_told_for_goes_in_no_smaller_programs() {
        SPLIT.set(Some(true));
        assert_eq!(split(), Some(true));
        told_nothing();
        assert_eq!(split(), None);
    }

    #[test]
    fn what_the_smaller_programs_leave_each_other_lies_behind_the_lamps_list() {
        let room = 2560 * 1472;
        assert_eq!(SCRATCH_PIXEL, 64);
        assert_eq!(answers_bytes(room), lit_place(room) + 8 * room + 4096 + 64 + 64 * room + 8 * room + 12 * room);
        assert_eq!((words::LOBE * 4, lobe_place(room)), (156, Some(back_place(room) + 8 * room)));
        assert_eq!(lobe_place(7680 * 4352), None);
        // A view of a buffer has at most 2^27 elements by D3D12's rules, which is 512 MB of dwords.
        assert!(answers_bytes(room) <= 4 << 27);
        // (4K, and what is taken without a size: the shader's byte addresses are 32 bits, and a raw view has at most 2^32 bytes)
        assert!(answers_bytes(3840 * 2176) < 1 << 32);
    }

    #[test]
    fn there_is_room_for_the_picture_as_the_title_rounds_it() {
        assert_eq!(room(Some([2560, 1440])), 2560 * 1472);
        assert_eq!(room(None), 3840 * 2176);
        // The lamps' glow lies behind everything else, and its place fits the word for it.
        for room in [2560 * 1472, 3840 * 2176, 7680 * 4352] {
            assert!(air_place(room) >= HEAD + room * PIXEL * PICTURES + KEPT + CARDS && air_place(room) % 8 == 0);
            assert!(air_place(room) + room * PIXEL * PICTURES < 1 << 32);
            // The light on the other side is behind the lamps' list, and touches nothing.
            assert!(back_place(room) >= lit_place(room) + room * PIXEL + LIST && back_place(room) % 8 == 0 && back_place(room) + room * PIXEL < 1 << 32);
        }
    }
}
