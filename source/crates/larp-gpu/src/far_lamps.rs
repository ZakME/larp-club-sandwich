//! The street's far lamps on what sharp reflections show. On by default, `far_lamps 0` in `live/switch.txt` switches it off.
//!
//! The programs that light a reflection's hits know the 248 lamps of the title's ray tracing list, all within some 100 m of the
//! camera. Past that the street has more: every lamp of its real ones that is loaded, and where none is, the "LOD lights" of its map
//! files, which stand at the same places with the same light. A wall lit by its own lamps at 150 m was black in glass.
//!
//! - `larp-hle`'s `rtultra/far_lamps.rs` reads the title's loaded LOD lights and which of them the hits' list has;
//! - here they are packed into cells by place ([`build`]) and written where the card reads them, behind the words of the second
//!   reflections (`crate::mirror`, [`AT`]): two rooms by turns, so none is written that the card still reads;
//! - the sun ray pass' third program (`shaders/replace/far_lamps.hlsli`) sums them at each hit, and the hit programs add it to
//!   their light around (`larp_shader::near_ray`).
//!
//! With the switch off the place told is 0 and every program does what it did.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

/// The most lamps, their references and the cells' table; what is over is left out, the farthest first ([`build`]).
pub const LAMPS: usize = 3 << 15;
const REFERENCES: usize = 5 << 17;
const TABLE: usize = 1 << 18;
/// Cells in use at most, so that a search ends soon; and how far a search of the shader's goes.
const CELLS: usize = TABLE / 2;
const TRIES: usize = 64;
const EMPTY: u32 = u32::MAX;
/// Cells of 4 m to 512 m: a lamp is in those of the smallest edge that is twice its reach or more.
const LEVELS: u32 = 8;

const HEAD: usize = 64;
const TABLE_AT: usize = HEAD;
const REFERENCES_AT: usize = TABLE_AT + 16 * TABLE;
const LAMPS_AT: usize = REFERENCES_AT + 4 * REFERENCES;
const SHARES_AT: usize = LAMPS_AT + 64 * LAMPS;
/// Which thing carries a lamp of the hits' list ([`owners_table`]): rows of 32 bytes by the lamp's cell of 1 m.
const OWNER_ROWS: usize = 2048;
const OWNERS_AT: usize = SHARES_AT + LAMPS;
const ROOM: usize = OWNERS_AT + 32 * OWNER_ROWS;
/// The bytes behind the words of `crate::mirror`, from [`AT`] on.
pub(crate) const SPACE: usize = 2 * ROOM;
pub(crate) const AT: usize = 1 << 16;
/// So many frames after another room was told, no list on the card reads the old one.
const REST: u64 = 8;

/// A lamp as the title's files have it, angles and sizes worked out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: [f32; 3],
    pub reach: f32,
    pub axis: [f32; 3],
    pub kind: Kind,
    pub colour: [u8; 3],
    pub strength: f32,
    /// From the lamp: a point `d` before it has `clamp(w + xyz . d)`, squared. All 0: none.
    pub plane: [f32; 4],
    /// Which of the three distances it ends at.
    pub level: u8,
    /// The size of the real lamp at its place ([`disc`]), or 0: none is loaded there, or the hits' own list has it.
    pub disc: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ball,
    /// The outer angle's cosine, and 1 over how much more the inner's is.
    Spot(f32, f32),
    /// A pipe along the axis.
    Pipe(f32),
    /// A pane that shines along the axis: the way of its first side, and both sides.
    Pane([f32; 3], [f32; 2]),
}

/// A real lamp's size as the shader has it (`lamp_disc.hlsli`): the radius, a half, and how far a spot's disc is pushed out along its axis, in 255ths of
/// a metre as the title rounds it (title+0x2e83c5). 0 for one without a size: the title takes 1 mm for the least (title+0x2e7e1e).
pub fn disc(radius: u16, push: f32) -> u32 {
    const LEAST: u16 = 0x1419;                                                      // .001
    let push = if push > 0.0 { (push.min(1.0) * 255.0 + 0.5) as u32 } else { 0 };
    let radius = if (LEAST..0x7c00).contains(&radius) { radius } else { LEAST };
    if radius == LEAST && push == 0 { 0 } else { u32::from(radius) | push << 16 }
}

/// How far the title draws the three levels of lamps, and over how much of the way they fade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ends {
    pub ends: [f32; 3],
    pub widths: [f32; 3],
}

/// Two numbers of 16 bits: a direction folded onto a square.
fn octahedral(v: [f32; 3]) -> u32 {
    let sum = v.iter().map(|x| x.abs()).sum::<f32>();
    if !(sum > 0.0) {
        return 0x8000 | 0x8000 << 16;
    }
    let [x, y, z] = v.map(|c| c / sum);
    let away = |c: f32| if c >= 0.0 { 1.0 } else { -1.0 };
    let (x, y) = if z < 0.0 { ((1.0 - y.abs()) * away(x), (1.0 - x.abs()) * away(y)) } else { (x, y) };
    let word = |c: f32| ((c * 0.5 + 0.5).clamp(0.0, 1.0) * 65535.0).round() as u32;
    word(x) | word(y) << 16
}

fn record(l: &Lamp) -> [u32; 16] {
    let f = f32::to_bits;
    let (kind, side, sizes) = match l.kind {
        Kind::Ball => (1, 0, [0.0; 2]),
        Kind::Spot(cosine, per) => (2, 0, [cosine, per]),
        Kind::Pane(side, sizes) => (3, octahedral(side), sizes),
        Kind::Pipe(long) => (4, 0, [long, 0.0]),
    };
    let [r, g, b] = l.colour.map(u32::from);
    let word = r | g << 8 | b << 16 | kind << 24 | u32::from(l.level.min(2)) << 27;
    let [x, y, z] = l.at.map(f);
    let [px, py, pz, pw] = l.plane.map(f);
    [x, y, z, f(l.reach), octahedral(l.axis), 0, word, f(l.strength), px, py, pz, pw, side, f(sizes[0]), f(sizes[1]), l.disc]
}

fn slot(key: [u32; 2]) -> usize {
    let mut h = key[0].wrapping_mul(0x9e37_79b1) ^ key[1].wrapping_mul(0x85eb_ca77);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    (h ^ h >> 13) as usize & (TABLE - 1)
}

/// The cells lamp `l` reaches into.
fn cells(l: &Lamp, mut to: impl FnMut([u32; 2])) {
    let half = if let Kind::Pipe(long) = l.kind { 0.5 * long.abs() } else { 0.0 };
    let r = l.reach + half;
    let level = (0..LEVELS - 1).find(|&k| (4u32 << k) as f32 >= 2.0 * r).unwrap_or(LEVELS - 1);
    let edge = (4u32 << level) as f32;
    let (low, high) = (l.at.map(|c| ((c - r) / edge).floor() as i32), l.at.map(|c| ((c + r) / edge).floor() as i32));
    for x in low[0]..=high[0] {
        for y in low[1]..=high[1] {
            for z in low[2]..=high[2] {
                let off: f32 = [x, y, z].iter().zip(l.at).map(|(&c, p)| {
                    let near = p.clamp(c as f32 * edge, (c + 1) as f32 * edge);
                    (p - near) * (p - near)
                }).sum();
                if off <= r * r {
                    to([x as u32 & 0xffff | (y as u32) << 16, z as u32 & 0xffff | level << 16]);
                }
            }
        }
    }
}

/// What the shader reads.
struct Packed {
    table: Vec<[u32; 4]>,
    references: Vec<u32>,
    lamps: Vec<[u32; 16]>,
    /// Cells there was no place for near enough to where a search begins.
    lost: usize,
}

/// Packs `lamps`, the nearest first: as many as there is room for.
fn build(lamps: &[Lamp]) -> Packed {
    let mut found: Vec<(u64, u32)> = Vec::with_capacity(REFERENCES);
    let mut seen = std::collections::HashSet::new();
    let mut kept = 0;
    for (i, l) in lamps.iter().take(LAMPS).enumerate() {
        let before = found.len();
        cells(l, |[a, b]| found.push((u64::from(b) << 32 | u64::from(a), i as u32)));
        if found.len() > REFERENCES {
            found.truncate(before);
            break;
        }
        seen.extend(found[before..].iter().map(|f| f.0));
        if seen.len() > CELLS {
            found.truncate(before);
            break;
        }
        kept = i + 1;
    }
    found.sort_unstable();
    let mut packed = Packed { table: vec![[0, EMPTY, 0, 0]; TABLE], references: Vec::with_capacity(found.len()), lamps: lamps[..kept].iter().map(record).collect(), lost: 0 };
    for cell in found.chunk_by(|a, b| a.0 == b.0) {
        let key = [cell[0].0 as u32, (cell[0].0 >> 32) as u32];
        let first = slot(key);
        let Some(at) = (0..TRIES).map(|t| (first + t) & (TABLE - 1)).find(|&at| packed.table[at][1] == EMPTY) else {
            packed.lost += 1;
            continue;
        };
        packed.table[at] = [key[0], key[1], packed.references.len() as u32, cell.len() as u32];
        packed.references.extend(cell.iter().map(|c| c.1));
    }
    packed
}

fn head(e: &Ends) -> [u32; 16] {
    let f = f32::to_bits;
    let ([a, b, c], [u, v, w]) = (e.ends.map(f), e.widths.map(|w| f(w.max(1e-3))));
    let places = [TABLE_AT, TABLE - 1, REFERENCES_AT, LAMPS_AT, SHARES_AT, OWNERS_AT].map(|n| n as u32);
    [places[0], places[1], places[2], places[3], places[4], places[5], 0, 0, a, b, c, 0, u, v, w, 0]
}

/// A lamp's place and that of the thing that carries it.
pub type Owner = ([f32; 3], [f32; 3]);

/// The rows the shader looks lamps up in (`shaders/replace/lamp_post.hlsli`): the lamp's place, 1, the thing's place, 0. A lamp stands in every cell it is
/// within 3 cm of, as the shader has its place from other numbers.
fn owners_table(owners: &[Owner]) -> Vec<[u32; 8]> {
    let mut rows = vec![[0; 8]; OWNER_ROWS];
    let mut used = 0;
    for (lamp, thing) in owners {
        let (low, high) = (lamp.map(|c| (c - 0.03).floor() as i32), lamp.map(|c| (c + 0.03).floor() as i32));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    if used == OWNER_ROWS / 2 {
                        return rows;
                    }
                    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ (z as u32).wrapping_mul(0xc2b2_ae3d);
                    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
                    let first = (h ^ h >> 13) as usize;
                    if let Some(at) = (0..TRIES).map(|t| (first + t) % OWNER_ROWS).find(|&at| rows[at][3] == 0) {
                        let ([a, b, c], [u, v, w]) = (lamp.map(f32::to_bits), thing.map(f32::to_bits));
                        rows[at] = [a, b, c, 1, u, v, w, 0];
                        used += 1;
                    }
                }
            }
        }
    }
    rows
}

struct State {
    /// The room told, and since which frame it is.
    now: Option<(usize, u64)>,
    /// What the room told has as shares.
    shares: Vec<u8>,
    /// And as its lamps' sizes.
    discs: Vec<u32>,
    /// And as owners.
    owners: Vec<[u32; 8]>,
}

static STATE: Mutex<State> = Mutex::new(State { now: None, shares: Vec::new(), discs: Vec::new(), owners: Vec::new() });
/// The byte of the words at which the room told begins; 0: none.
static PLACE: AtomicU32 = AtomicU32::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
/// Runs of the third program still to come once there are no lamps ([`runs`]).
static MORE: AtomicU32 = AtomicU32::new(0);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether they are asked for.
pub fn wanted() -> bool {
    crate::live::switch("far_lamps").is_none_or(|n| n > 0) && crate::mirror::on()
}

/// Where they are for a run that is recorded now, or 0.
pub(crate) fn place() -> u32 {
    if wanted() { PLACE.load(Relaxed) } else { 0 }
}

/// Whether the third program of a run that is recorded now has something to do for the lamps. After the last one some more times, so
/// that it takes back what the answers say of their picture: the hit programs would go on asking there, and a tag comes again after a while.
pub(crate) fn runs() -> bool {
    if place() != 0 {
        MORE.store(16, Relaxed);
        return true;
    }
    MORE.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1)).is_ok()
}

/// A new frame of the title's.
pub fn frame() {
    FRAMES.fetch_add(1, Relaxed);
}

/// No lamp is on, or none is known.
pub fn rest() {
    PLACE.store(0, Relaxed);
}

fn bytes<T: Copy>(of: &[T]) -> &[u8] {
    // SAFETY: only arrays of u32 come here: no padding.
    unsafe { std::slice::from_raw_parts(of.as_ptr().cast(), size_of_val(of)) }
}

/// Lamps, the nearest to the camera first, and each one's share (255: whole). How many were taken; none while the card may still read
/// the other room.
pub fn give(lamps: &[Lamp], ends: &Ends, shares: &[u8]) -> Option<usize> {
    let mut state = state();
    let frame = FRAMES.load(Relaxed);
    let room = match state.now {
        Some((_, since)) if frame.wrapping_sub(since) < REST => return None,
        Some((room, _)) => 1 - room,
        None => 0,
    };
    let data = crate::mirror::space()?;
    let packed = build(lamps);
    let kept = packed.lamps.len().min(shares.len());
    let base = room * ROOM;
    let put = |at: usize, of: &[u8]| {
        assert!(at + of.len() <= ROOM);
        // SAFETY: within the mapped bytes behind the words ([`SPACE`]); no list reads this room ([`REST`]).
        unsafe { std::ptr::copy_nonoverlapping(of.as_ptr(), (data + base + at) as *mut u8, of.len()) };
    };
    put(0, bytes(&head(ends)));
    put(TABLE_AT, bytes(&packed.table));
    put(REFERENCES_AT, bytes(&packed.references));
    put(LAMPS_AT, bytes(&packed.lamps));
    let mut own = vec![0; LAMPS];
    own[..kept].copy_from_slice(&shares[..kept]);
    put(SHARES_AT, &own);
    if state.owners.is_empty() {
        state.owners = owners_table(&[]);
    }
    put(OWNERS_AT, bytes(&state.owners));
    if packed.lost > 0 || kept < lamps.len() {
        tracing::debug!(lost = packed.lost, kept, of = lamps.len(), "far lamps in reflections: not all have room");
    }
    state.shares = own;
    state.discs = lamps[..kept].iter().map(|l| l.disc).collect();
    state.now = Some((room, frame));
    std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
    PLACE.store((AT + base) as u32, Relaxed);
    Some(kept)
}

/// The shares alone, of the lamps last given: the card may read them meanwhile, each word is the old or the new one.
pub fn set_shares(shares: &[u8]) {
    let mut state = state();
    let (Some((room, _)), Some(data)) = (state.now, crate::mirror::space()) else { return };
    let to = data + room * ROOM + SHARES_AT;
    let mut new = state.shares.clone();
    let kept = shares.len().min(new.len());
    new[..kept].copy_from_slice(&shares[..kept]);
    for (i, (old, new)) in state.shares.chunks_exact(4).zip(new.chunks_exact(4)).enumerate() {
        if old != new {
            let word = u32::from_le_bytes([new[0], new[1], new[2], new[3]]);
            // SAFETY: a dword of the shares in the mapping, which lives as long as the program.
            unsafe { &*((to + 4 * i) as *const AtomicU32) }.store(word, Relaxed);
        }
    }
    state.shares = new;
}

/// The lamps' sizes alone ([`disc`]), of the lamps last given: as the shares.
pub fn set_discs(discs: &[u32]) {
    let mut state = state();
    let (Some((room, _)), Some(data)) = (state.now, crate::mirror::space()) else { return };
    let to = data + room * ROOM + LAMPS_AT;
    for (i, (old, &new)) in state.discs.iter_mut().zip(discs).enumerate() {
        if *old != new {
            *old = new;
            // SAFETY: the last dword of a lamp's row in the mapping, which lives as long as the program.
            unsafe { &*((to + 64 * i + 60) as *const AtomicU32) }.store(new, Relaxed);
        }
    }
}

/// Which things carry the hits' lamps now. As the shares: a row that is half new matches no lamp, for a frame.
pub fn set_owners(owners: &[Owner]) {
    let mut state = state();
    let (Some((room, _)), Some(data)) = (state.now, crate::mirror::space()) else { return };
    let (to, new) = (data + room * ROOM + OWNERS_AT, owners_table(owners));
    for (i, (old, new)) in state.owners.as_flattened().iter().zip(new.as_flattened()).enumerate() {
        if old != new {
            // SAFETY: a dword of the owners in the mapping, which lives as long as the program.
            unsafe { &*((to + 4 * i) as *const AtomicU32) }.store(*new, Relaxed);
        }
    }
    state.owners = new;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(at: [f32; 3], reach: f32) -> Lamp {
        Lamp { at, reach, axis: [0.0, 0.0, -1.0], kind: Kind::Ball, colour: [255, 128, 0], strength: 5.0, plane: [0.0; 4], level: 1, disc: 0 }
    }

    /// As the shader looks: every lamp whose ball holds the point, over all levels.
    fn found(p: &Packed, at: [f32; 3]) -> Vec<u32> {
        let mut all = Vec::new();
        for level in 0..LEVELS {
            let [x, y, z] = at.map(|c| (c / (4u32 << level) as f32).floor() as i32 as u32);
            let key = [x & 0xffff | y << 16, z & 0xffff | level << 16];
            let mut s = slot(key);
            for _ in 0..TRIES {
                let row = p.table[s];
                if row[1] == EMPTY {
                    break;
                }
                if row[..2] == key {
                    all.extend(&p.references[row[2] as usize..][..row[3] as usize]);
                    break;
                }
                s = (s + 1) & (TABLE - 1);
            }
        }
        all
    }

    fn draw(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(0x19660d).wrapping_add(0x3c6e_f35f);
        (*seed >> 8) as f32 / 16_777_216.0
    }

    #[test]
    fn every_lamp_is_found_wherever_it_reaches() {
        let mut seed = 7;
        let lamps: Vec<Lamp> = (0..20_000)
            .map(|_| {
                let at = [draw(&mut seed) * 6000.0 - 3000.0, draw(&mut seed) * 6000.0 - 3000.0, draw(&mut seed) * 200.0 - 20.0];
                let mut l = lamp(at, 0.2 + 250.0 * draw(&mut seed).powi(6));
                if draw(&mut seed) < 0.2 {
                    l.kind = Kind::Pipe(3.0);
                }
                l
            })
            .collect();
        let packed = build(&lamps);
        assert_eq!((packed.lamps.len(), packed.lost), (20_000, 0));
        for (i, l) in lamps.iter().enumerate().step_by(7) {
            for _ in 0..4 {
                let way: [f32; 3] = std::array::from_fn(|_| draw(&mut seed) * 2.0 - 1.0);
                let long = way.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-3);
                let p = std::array::from_fn(|k| l.at[k] + way[k] / long * l.reach * 0.99 * draw(&mut seed));
                let all = found(&packed, p);
                assert!(all.contains(&(i as u32)), "{l:?} at {p:?}");
                assert_eq!(all.len(), all.iter().collect::<std::collections::HashSet<_>>().len());
            }
        }
    }

    #[test]
    fn a_lamps_size_is_as_the_title_rounds_it() {
        // the six LEDs of a flood light mast: r .1, push .12 (the street's row has 0x1f in its top byte), and its large lamp: r 1.4, no push
        assert_eq!((disc(0x2e66, 0.12), disc(0x3d9a, 0.0), disc(0x3d9a, 7.0)), (0x1f_2e66, 0x3d9a, 0xff_3d9a));
        assert_eq!((disc(0, 0.0), disc(0x1419, 0.0), disc(0, 0.05), disc(0xfc00, f32::NAN)), (0, 0, 13 << 16 | 0x1419, 0));
        assert_eq!(record(&Lamp { disc: 7, ..lamp([0.0; 3], 1.0) })[15], 7);
    }

    #[test]
    fn what_has_no_room_is_the_farthest() {
        let lamps: Vec<Lamp> = (0..LAMPS + 100).map(|i| lamp([(i % 400) as f32 * 3.0, (i / 400) as f32 * 3.0, 0.0], 1.0)).collect();
        let packed = build(&lamps);
        assert!(packed.lamps.len() <= LAMPS && packed.references.len() <= REFERENCES);
        assert_eq!(f32::from_bits(packed.lamps[5][0]), 15.0);
        assert!(packed.table.iter().filter(|r| r[1] != EMPTY).count() <= CELLS);
    }

    #[test]
    fn a_lamps_thing_is_found_from_the_other_side_of_a_cell_too() {
        let owners: Vec<Owner> = (0..248).map(|i| ([(i % 16) as f32 * 7.0 - 50.0, (i / 16) as f32 * 9.0 + 0.999, 12.61], [i as f32, 2.0, 3.0])).collect();
        let rows = owners_table(&owners);
        for (lamp, thing) in &owners {
            for off in [-0.02, 0.0, 0.02] {
                let at = lamp.map(|c| c + off);
                let [x, y, z] = at.map(|c| c.floor() as i32 as u32);
                let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77) ^ z.wrapping_mul(0xc2b2_ae3d);
                h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
                let first = (h ^ h >> 13) as usize;
                let found = (0..TRIES).map(|t| rows[(first + t) % OWNER_ROWS]).take_while(|r| r[3] != 0).any(|r| r[..3] == lamp.map(f32::to_bits) && r[4..7] == thing.map(f32::to_bits));
                assert!(found, "{lamp:?} {off}");
            }
        }
        let text = include_str!("../../../shaders/replace/lamp_post.hlsli");
        assert!(text.contains(&format!("POST_ROWS = {OWNER_ROWS}u;")) && text.contains(&format!("k < {TRIES}u;")) && text.contains("0xc2b2ae3du"));
    }

    #[test]
    fn a_direction_comes_back() {
        for v in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.6, -0.8, 0.0], [-0.48, 0.6, -0.64]] {
            let w = octahedral(v);
            let (x, y) = ((w & 0xffff) as f32 / 32767.5 - 1.0, (w >> 16) as f32 / 32767.5 - 1.0);
            let z = 1.0 - x.abs() - y.abs();
            let fold = (-z).max(0.0);
            let n = [x - fold.copysign(x), y - fold.copysign(y), z];
            let long = n.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!(n.iter().zip(v).all(|(a, b)| (a / long - b).abs() < 2e-4), "{v:?} {n:?}");
        }
    }

    #[test]
    fn the_shader_has_the_same_numbers() {
        let text = include_str!("../../../shaders/replace/far_lamps.hlsli");
        assert!(text.contains(&format!("FAR_LEVELS = {LEVELS}u;")) && text.contains(&format!("tries < {TRIES}u;")));
        for word in ["0x9e3779b1u", "0x85ebca77u", "0x2c1b3c6du"] {
            assert!(text.contains(word));
        }
        assert_eq!(AT % 16 + ROOM % 16, 0);
        assert!(SPACE < 32 << 20);
    }
}
