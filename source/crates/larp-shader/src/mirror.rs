//! What a smooth thing seen in a sharp reflection mirrors itself: a second reflection.
//!
//! The title traces one ray for a pixel that reflects sharply (glass, water, chrome) and has a
//! program of the hit's material light what it met (`CS_RaytracingResolve`). Is that a smooth
//! thing too, an office's window or a car's paint, it has nothing to mirror but the light
//! probes, a few blurred colours, where in the street it mirrors the towers and the sky. The
//! sun ray pass of the reflections (`shaders/replace/0873f80dd84a3c5c.compute.hlsl`,
//! `second_ray.hlsli`), which runs between the two for every sharp hit, sends a second ray in
//! the hit's own mirror direction and leaves its light in a buffer of ours, the answers. Here
//! the hit programs take it.
//!
//! All of them hold what comes in from around and mirror a part of it the same way:
//!
//! ```text
//! v_sub_f32  s, 1.0, alpha              (alpha: roughness squared)
//! ...        w = s * s * clamp((max(F0) - 0.08) * 1.087)
//! v_fmac_f32 A, w, R                    three times (R: probes' light in the mirror direction - A)
//! ```
//!
//! A is the light all around, and only metal takes the probes' picture for it; glass and paint
//! (F0 near 0.04) keep A. After the last of the three comes one instruction of ours ([`Take`]):
//!
//! ```text
//! A += clamp((end - alpha) * slope) * (1 - alpha)^2 * (answer - A)     where the pixel has one
//! ```
//!
//! A car's paint is two things on one another, metal and a clear coat. The coat mirrors sharply,
//! but only a few hundredths, and without a colour of its own; the metal under it is rougher.
//! The title's hit programs make one thing of the two, as smooth as the coat and coloured as the
//! metal. With the probes' blurred light that passes for paint; with a sharp street in it, it is
//! coloured chrome. The programs that do this ([`COATS`]) take the two apart again, for each
//! colour, where the coat has a weight:
//!
//! ```text
//! sharp(a) = clamp((end - a) * slope) * (1 - a)^2
//! coat     = weight * (x + 0.04 * (y - x))
//! under    = max(E - coat, 0) * mix(A, answer, sharp(alpha) * (1 - min(1, 2 * weight)))
//! A        = (under + coat * mix(A, answer, sharp(rough * rough))) / E
//! ```
//!
//! `x` and `y` are the title's own table at this angle, E is what the program multiplies A by
//! next, and `rough` is the coat's own roughness. `1 - min(1, 2 * weight)` is how often the
//! title's light pass gives the one ray of a pixel to what is under the coat.
//!
//! `answers` is a raw buffer at a fixed slot of every view heap ([`super::emit::mirror_slot`]):
//! four heads of 16 bytes, one for each kind of reflection and one that stays 0: width, height,
//! the tag of the pass' last run for that kind, and `end` and `slope` as two half floats; then
//! from [`HEAD`] 8 bytes a pixel, three pictures of width x height: red and green as half
//! floats, blue and the tag of the run that wrote it. While the host's switch is off the slot
//! is null, the tag reads 0, and A stays the value it was, bit for bit.
//!
//! The programs are listed ([`PROGRAMS`]) by the key of their code: which register is red is
//! not the same in all of them.

use crate::gfx10::{Encoding, Fields, Instruction, Operand};
use crate::ir::{Block, Inst, Program, Reg, Value};
use crate::names::{Names, Place};

/// `v_nop` and the mark after it: an instruction of ours, never decoded from code.
const VNOP: u32 = 0x7E00_0000;
const MARK: u32 = 0x4D49_5252;
const EXEC: u8 = 126;
/// The bytes before the first picture of the answers.
pub const HEAD: u32 = 64;
/// The user-data dword of the kind of reflection, 4 to 6.
const KIND: Reg = Reg::S(7);

/// Where a program has the three sums: (key of the code, the `v_sub` of 1 - alpha and its
/// alpha, an `image_load` at the picture's pixel (v0, v3), the three `v_fmac_f32` and the
/// register each adds to: red, green, blue).
pub(crate) type Row = (u64, (u32, u8), u32, [(u32, u8); 3]);

/// Where a program that makes one thing of paint and clear coat has the seven numbers of
/// [`Coat`], in its order: (key of the code, for each an instruction that reads it and the
/// register it reads it from).
type Coated = (u64, [(u32, u8); 7]);

/// The instruction of ours: takes the pixel's answer into the three registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Take {
    /// Red, green, blue: read and written.
    pub light: [u8; 3],
    pub alpha: u8,
    pub pixel: [u8; 2],
    pub coat: Option<Coat>,
    /// Where the kind of reflection is ([`crate::names::kind_reg`]).
    pub kind: u8,
}

/// The registers of a clear coat ([`COATS`]): its weight and roughness, the title's table
/// (`y`, `x`) and E for red, green and blue.
pub(crate) type Coat = [u8; 7];

impl Take {
    pub(crate) fn of(inst: &Instruction) -> Option<Take> {
        let &[VNOP, MARK, light, rest, ref coat @ ..] = inst.words.as_slice() else { return None };
        let ([r, g, b, kind], [alpha, x, y, _]) = (light.to_le_bytes(), rest.to_le_bytes());
        let coat = match *coat {
            [] => None,
            [first, last] => {
                let ([weight, rough, high, low], [r, g, b, _]) = (first.to_le_bytes(), last.to_le_bytes());
                Some([weight, rough, high, low, r, g, b])
            }
            _ => return None,
        };
        Some(Take { light: [r, g, b], alpha, pixel: [x, y], coat, kind })
    }

    fn machine(self, offset: usize) -> Instruction {
        let ([r, g, b], [x, y]) = (self.light, self.pixel);
        let mut words = vec![VNOP, MARK, u32::from_le_bytes([r, g, b, self.kind]), u32::from_le_bytes([self.alpha, x, y, 0])];
        if let Some([weight, rough, high, low, r, g, b]) = self.coat {
            words.extend([[weight, rough, high, low], [r, g, b, 0]].map(u32::from_le_bytes));
        }
        Instruction { offset, encoding: Encoding::Vop1, opcode: 0, words }
    }

    /// The registers it reads ([`crate::ir::operand_reads`]).
    pub(crate) fn operand_reads(self, lanes: u8) -> Vec<Reg> {
        let vector = self.light.into_iter().chain([self.alpha]).chain(self.pixel).chain(self.coat.into_iter().flatten());
        vector.map(Reg::V).chain([crate::names::kind_reg(self.kind)]).chain((0..lanes).map(|i| Reg::S(EXEC + i))).collect()
    }

    pub(crate) fn kind() -> Reg {
        KIND
    }
}

/// Whether the code with key `key` ([`crate::emit::by_hash::code_key`]) takes the answers.
pub fn takes(key: u64) -> bool {
    PROGRAMS.iter().any(|r| r.0 == key)
}

#[cfg(test)]
pub(crate) fn listed(key: u64) -> Option<&'static Row> {
    PROGRAMS.iter().find(|r| r.0 == key)
}

/// How many programs are listed.
pub fn count() -> usize {
    PROGRAMS.len()
}

/// Has the program with key `key` take the answers (see the module); whether it does.
pub fn take_answers(p: &mut Program, key: u64) -> bool {
    match PROGRAMS.iter().find(|r| r.0 == key) {
        Some(row) => put(p, row, COATS.iter().find(|c| c.0 == key)).is_some(),
        // (one that only takes what its shine asks for, `rough_lobe`)
        None => crate::rough_lobe::row(p).is_some_and(|row| put(p, &row, None).is_some()),
    }
}

/// The one instruction at `offset` with this name, as (block, place).
fn at(p: &Program, offset: u32, name: &str) -> Option<(usize, usize)> {
    let mut found = p.blocks.iter().enumerate().flat_map(|(b, block)| {
        block.insts.iter().enumerate().filter(|(_, i)| i.machine.offset == offset as usize && i.name() == name).map(move |(i, _)| (b, i))
    });
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

/// Whether every way from the entry to block `to` comes through block `by`.
pub(crate) fn always_through(p: &Program, by: usize, to: usize) -> bool {
    let (mut seen, mut next) = (vec![false; p.blocks.len()], vec![0]);
    while let Some(b) = next.pop() {
        if b == by || std::mem::replace(&mut seen[b], true) {
            continue;
        }
        if b == to {
            return false;
        }
        next.extend(p.blocks[b].exit.successors());
    }
    true
}

/// The value the one instruction at `offset` reads from `v[reg]`, if it is made on every way to
/// the place after instruction `last` of block `block`; and where that instruction is.
fn read_before(p: &Program, (offset, reg): (u32, u8), block: usize, last: usize) -> Option<(Value, Place)> {
    let mut found = p.blocks.iter().enumerate().flat_map(|(b, block)| block.insts.iter().enumerate().map(move |(i, inst)| ((b, i), inst)))
        .filter(|i| i.1.machine.offset == offset as usize);
    let (at, inst) = found.next()?;
    let v = inst.read(Reg::V(reg))?;
    if found.next().is_some() {
        return None;
    }
    let made = p.blocks.iter().enumerate().find_map(|(b, of)| {
        let at = of.insts.iter().position(|i| i.writes.iter().any(|w| w.1 == v));
        // (a join's value is there before the block's first instruction)
        at.map(|i| (b, Some(i))).or_else(|| of.phis.iter().any(|f| f.value == v).then_some((b, None)))
    });
    match made {
        Some((b, i)) if b == block => (i < Some(last)).then_some((v, at)),
        Some((b, _)) => always_through(p, b, block).then_some((v, at)),
        None => None,
    }
}

fn put(p: &mut Program, &(_, (sub, alpha), load, sums): &Row, coated: Option<&Coated>) -> Option<()> {
    let (sub_block, sub) = at(p, sub, "v_sub_f32")?;
    let alpha_value = p.blocks[sub_block].insts[sub].read(Reg::V(alpha))?;
    let (load_block, load) = at(p, load, "image_load")?;
    let pixel = [0, 3].map(|r| p.blocks[load_block].insts[load].read(Reg::V(r)));
    let pixel = [pixel[0]?, pixel[1]?];
    let mut places = Vec::new();
    for (offset, _) in sums {
        places.push(at(p, offset, "v_fmac_f32")?);
    }
    let block = places[0].0;
    let first = places.iter().map(|p| p.1).min()?;
    let last = places.iter().map(|p| p.1).max()?;
    if places.iter().any(|p| p.0 != block)
        || !(sub_block == block && sub < last || sub_block != block && always_through(p, sub_block, block))
        || !always_through(p, load_block, block)
        || load_block == block
    {
        return None;
    }
    let mut old = [Value(0); 3];
    for (k, &(_, i)) in places.iter().enumerate() {
        old[k] = p.blocks[block].insts[i].write(Reg::V(sums[k].1))?;
    }
    // (nothing may take a sum before all three are there)
    let insts = &p.blocks[block].insts;
    if insts[first..=last].iter().any(|i| i.reads.iter().any(|r| old.contains(&r.1))) {
        return None;
    }
    let mut names = Names::new(p, (block, last + 1));
    let mut coat = Vec::new();
    for &of in coated.iter().flat_map(|c| &c.1) {
        let (v, read) = read_before(p, of, block, last)?;
        coat.push(names.name(p, v, Reg::V(of.1), read).ok()?);
    }
    let kind = p.inputs.iter().find(|r| r.0 == KIND)?.1;
    let exec: Vec<_> = insts[last].reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();

    // Registers for the reads: the title's may hold other things by now.
    let light = sums.map(|s| s.1);
    let alpha = names.name(p, alpha_value, Reg::V(alpha), (sub_block, sub)).ok()?;
    let [x, y] = [names.name(p, pixel[0], Reg::V(0), (load_block, load)).ok()?, names.name(p, pixel[1], Reg::V(3), (load_block, load)).ok()?];
    let kind = names.name(p, kind, KIND, (0, 0)).ok()?;
    let vector = |r: (Reg, Value)| if let Reg::V(v) = r.0 { Some(v) } else { None };
    let named: Vec<u8> = coat.iter().copied().filter_map(vector).collect();
    let take = Take { light, alpha: vector(alpha)?, pixel: [vector(x)?, vector(y)?], coat: Coat::try_from(named).ok(), kind: crate::names::kind_byte(kind.0) };
    let made = old.map(|_| names.value());

    let renamed = |v: &mut Value| {
        if let Some(k) = old.iter().position(|o| o == v) {
            *v = made[k];
        }
    };
    let later = |b: usize, i: usize| b != block || i > last;
    for (b, Block { phis, insts, .. }) in p.blocks.iter_mut().enumerate() {
        phis.iter_mut().flat_map(|f| &mut f.args).for_each(renamed);
        for (_, inst) in insts.iter_mut().enumerate().filter(|&(i, _)| later(b, i)) {
            inst.reads.iter_mut().for_each(|r| renamed(&mut r.1));
        }
    }
    let machine = take.machine(p.blocks[block].insts[last].machine.offset);
    let reads = (light.into_iter().zip(old))
        .map(|(r, v)| (Reg::V(r), v))
        .chain([alpha, x, y])
        .chain(coat)
        .chain([kind])
        .chain(exec)
        .collect();
    let writes = light.into_iter().zip(made).map(|(r, v)| (Reg::V(r), v)).collect();
    let fields: Fields = machine.fields(p.wave64);
    names.finish(p, Inst { machine, fields, reads, writes });
    Some(())
}

/// The module table's entry of the probes' picture of the light around, by direction.
const PROBE_LIGHT: i32 = 0x1160;

/// Of value `v`: which component of the probes' samples it is made of (bit 0 red).
pub(crate) fn colours(p: &Program, v: Value) -> u8 {
    use std::collections::{HashMap, HashSet};
    let mut made: HashMap<Value, (usize, usize)> = HashMap::new();
    let mut joined: HashMap<Value, &[Value]> = HashMap::new();
    for (b, block) in p.blocks.iter().enumerate() {
        joined.extend(block.phis.iter().map(|f| (f.value, &f.args[..])));
        for (i, inst) in block.insts.iter().enumerate() {
            made.extend(inst.writes.iter().map(|w| (w.1, (b, i))));
        }
    }
    let probes = |v: Value| {
        let Some(&(b, i)) = made.get(&v) else { return false };
        matches!(&p.blocks[b].insts[i].fields, Fields::Smem { offset, .. } if *offset == PROBE_LIGHT)
    };
    let (mut seen, mut next, mut found) = (HashSet::new(), vec![v], 0);
    while let Some(v) = next.pop() {
        if !seen.insert(v) {
            continue;
        }
        if let Some(args) = joined.get(&v) {
            next.extend(args.iter());
        }
        let Some(&(b, i)) = made.get(&v) else { continue };
        let inst = &p.blocks[b].insts[i];
        if inst.name().starts_with("image_sample") && inst.reads.iter().any(|r| probes(r.1)) {
            if let Fields::Image { data: Operand::Vector { reg, .. }, .. } = inst.fields
                && let Some(Reg::V(to)) = inst.writes.iter().find(|w| w.1 == v).map(|w| w.0)
            {
                found |= 1 << (to - reg);
            }
            continue;
        }
        // (only what the number itself is made of: not where, nor whether)
        if inst.name().starts_with("image") || inst.name().starts_with("buffer") {
            continue;
        }
        // (nor what a register held before)
        let operands = crate::ir::operand_reads(p, inst);
        next.extend(inst.reads.iter().filter(|r| matches!(r.0, Reg::V(_)) && operands.contains(&r.0)).map(|r| r.1));
    }
    found
}

const COATS: &[Coated] = &[
    // 8b789540787ce9b8 standard_vehicle_2lyr_emissive_brakedisc_inst
    (0x3a26d15fd4284693, [(0x4de0, 60), (0x4e18, 73), (0xc228, 65), (0xc23c, 64), (0xc4c4, 55), (0xc4c8, 58), (0xc4cc, 59)]),
    // a97b0de6386eca68 standard_vehicle_2lyr_reflector
    (0x6552090f673d26eb, [(0x7260, 59), (0x72cc, 82), (0xe6e8, 65), (0xe6fc, 64), (0xe984, 57), (0xe98c, 58), (0xe988, 59)]),
    // 2bf91065944bcff4 standard_vehicle_2lyr
    (0x6ace57acce2ee761, [(0x761c, 55), (0x7688, 83), (0xeb4c, 78), (0xeb64, 77), (0x10250, 62), (0x10254, 72), (0x10260, 73)]),
    // 57a3fad03cac36af standard_vehicle_wheel_2lyr
    (0x6f199f9b9999a8d4, [(0x4768, 45), (0x47a0, 70), (0xbb98, 65), (0xbbac, 64), (0xbe34, 55), (0xbe38, 58), (0xbe3c, 59)]),
    // 7477b30d3a90be1a standard_vehicle_2lyr_reflector_prop
    (0x96e336324f993687, [(0x6c00, 59), (0x6c6c, 81), (0xe060, 65), (0xe074, 64), (0xe2fc, 57), (0xe304, 58), (0xe300, 59)]),
    // db40744873920422 standard_vehicle_2lyr_secmo
    (0x9e2ddf8e3739553c, [(0x761c, 55), (0x7688, 83), (0xeb54, 78), (0xeb6c, 77), (0x10258, 62), (0x1025c, 72), (0x10268, 73)]),
    // 3d7af3f375b862bd standard_vehicle_2lyr_wheel_inst
    (0xb5064402ef03007a, [(0x605c, 63), (0x60c8, 74), (0xd4f0, 65), (0xd504, 64), (0xd78c, 56), (0xd790, 58), (0xd794, 59)]),
    // 4eaca33ef0b5c5ac standard_vehicle_interior_2lyr
    (0xef234a501de2ce52, [(0x43c0, 46), (0x43e4, 72), (0xb7e0, 65), (0xb7f4, 64), (0xba7c, 55), (0xba80, 58), (0xba84, 59)]),
    // feb207119a4a496c standard_vehicle_2lyr_prop_secmo
    (0xf877cfc3b6429c8c, [(0x4308, 46), (0x432c, 68), (0xb740, 65), (0xb754, 64), (0xb9dc, 55), (0xb9e0, 58), (0xb9e4, 59)]),
    // f32e9279590aa073 standard_vehicle_2lyr_prop
    (0xfc61b537c41d7a10, [(0x4308, 46), (0x432c, 68), (0xb738, 65), (0xb74c, 64), (0xb9d4, 55), (0xb9d8, 58), (0xb9dc, 59)]),
];

const PROGRAMS: &[Row] = &[
    // d43289c11944a7a1 standard
    (0x0881f5f4597e036c, (0xb118, 47), 0x324, [(0xb2f4, 70), (0xb2e4, 71), (0xb2ec, 72)]),
    // 254d39dc062ccbd2 standard_emissive_animated_d
    (0x1174f6e3155f78a8, (0xa138, 45), 0x314, [(0xa314, 61), (0xa310, 62), (0xa30c, 63)]),
    // 56e546e08e2e0bf5 standard_retroreflection
    (0x127f727d200991ce, (0x9b78, 42), 0x31c, [(0x9d54, 58), (0x9d50, 59), (0x9d4c, 60)]),
    // 2964f72e06633f7c standard_emissive_animated_i
    (0x17af9204032f1235, (0xc0b8, 45), 0x318, [(0xc294, 61), (0xc290, 62), (0xc28c, 63)]),
    // 58a085bb8210cccc standard_emissive_layer
    (0x1be6763130a1b66e, (0xa090, 45), 0x320, [(0xa26c, 61), (0xa268, 62), (0xa264, 63)]),
    // 4c573a76d2eeba04 standard_secmo
    (0x1c5c5b72b47a86f9, (0xb128, 47), 0x324, [(0xb304, 70), (0xb2f4, 71), (0xb2fc, 72)]),
    // 5ececdeb8cd235c2 standard_2lyr_pxm
    (0x25309aa6bdce30c3, (0xbb40, 47), 0x2e8, [(0xbd10, 69), (0xbd08, 71), (0xbd04, 72)]),
    // 50fe6dbe276e004f standard_dirt_pxm
    (0x25886fd505e2d1d4, (0xb6a8, 47), 0x31c, [(0xb884, 70), (0xb874, 71), (0xb87c, 72)]),
    // 05ef21a2132db12d prop_2lyr_procedural_batch
    (0x32fecca9680be0b7, (0xbf18, 47), 0x2e0, [(0xc0e4, 69), (0xc0dc, 71), (0xc0e0, 72)]),
    // c1c7f6c2e8d5d2a5 standard_2lyr_cutout_hbb
    (0x381f40b31209cee0, (0xbb60, 47), 0x2e8, [(0xbd30, 69), (0xbd28, 71), (0xbd24, 72)]),
    // 8b789540787ce9b8 standard_vehicle_2lyr_emissi
    (0x3a26d15fd4284693, (0xc2b8, 42), 0x300, [(0xc49c, 54), (0xc498, 56), (0xc494, 57)]),
    // 476446edcac7d521 prop_batch_slod
    (0x3a566380b86c349e, (0x8c30, 42), 0x304, [(0x8e0c, 57), (0x8e08, 58), (0x8e04, 59)]),
    // 6a7fcb54bf246310 prop_batch_standard_2lyr_pxm
    (0x3b2243f695ef7523, (0xbcf0, 47), 0x2e0, [(0xbebc, 69), (0xbeb4, 71), (0xbeb8, 72)]),
    // cf4ce294accdd428 prop_batch_retroreflection_d
    (0x3ce52ffe4551a290, (0xa1a8, 42), 0x31c, [(0xa384, 58), (0xa380, 59), (0xa37c, 60)]),
    // b2ff2ef0d6c98dd7 standard_retroreflection_dir
    (0x3f9626e94979c7c3, (0xa034, 42), 0x320, [(0xa210, 58), (0xa20c, 59), (0xa208, 60)]),
    // 9aa61fc93f91d095 standard_2lyr_interior
    (0x40b21ca0a47437fb, (0xddd0, 64), 0x304, [(0xdf9c, 86), (0xdf94, 88), (0xdf98, 89)]),
    // 2582aab1c7e668e5 standard_vehicle_2lyr_tyre_i
    (0x4ba127fe35e01289, (0xdf04, 45), 0x304, [(0xe0e0, 69), (0xe0d4, 70), (0xe0dc, 71)]),
    // 08f914eec26d44e7 standard_2lyr_pxm_interior
    (0x5b0eb26df1f6dd60, (0xdda0, 64), 0x304, [(0xdf6c, 86), (0xdf64, 88), (0xdf68, 89)]),
    // e5742545a3591526 standard_emissive_layer_inst
    (0x5fe4c26430aca423, (0xc160, 45), 0x318, [(0xc33c, 61), (0xc338, 62), (0xc334, 63)]),
    // a97b0de6386eca68 standard_vehicle_2lyr_reflec
    (0x6552090f673d26eb, (0xe778, 48), 0x308, [(0xe964, 29), (0xe948, 30), (0xe960, 31)]),
    // 2bf91065944bcff4 standard_vehicle_2lyr
    (0x6ace57acce2ee761, (0x10040, 51), 0x308, [(0x10224, 69), (0x10214, 70), (0x10210, 71)]),
    // 57a3fad03cac36af standard_vehicle_wheel_2lyr
    (0x6f199f9b9999a8d4, (0xbc28, 41), 0x300, [(0xbe0c, 54), (0xbe08, 56), (0xbe04, 57)]),
    // df1c34cb6d9dbcfa prop_batch_retroreflection
    (0x76f41942d00caa2b, (0x9c10, 42), 0x31c, [(0x9dec, 58), (0x9de8, 59), (0x9de4, 60)]),
    // 39613a32023e4def standard_fabric_dirt_secmo
    (0x77df05882d4eb123, (0xb758, 47), 0x324, [(0xb934, 70), (0xb924, 71), (0xb92c, 72)]),
    // d6dba265fd10bc2b standard_dirt
    (0x7936722fa5ec24fd, (0xb5a8, 47), 0x31c, [(0xb784, 70), (0xb774, 71), (0xb77c, 72)]),
    // c3cb00c582d26394 prop_batch_slod_regiontint
    (0x80d040f003129279, (0x8ba0, 42), 0x328, [(0x8d7c, 58), (0x8d78, 59), (0x8d74, 60)]),
    // 02af016b81284952 standard_vehicle_2lyr_tyre_i
    (0x87cf0cec1e79ca41, (0xd14c, 45), 0x308, [(0xd324, 68), (0xd31c, 69), (0xd320, 70)]),
    // 7477b30d3a90be1a standard_vehicle_2lyr_reflec
    (0x96e336324f993687, (0xe0f0, 48), 0x308, [(0xe2dc, 29), (0xe2c0, 30), (0xe2d8, 31)]),
    // db40744873920422 standard_vehicle_2lyr_secmo
    (0x9e2ddf8e3739553c, (0x10048, 51), 0x308, [(0x1022c, 69), (0x1021c, 70), (0x10218, 71)]),
    // d5ef4f2bb16d9fa3 prop_batch_lod
    (0xa133b7f8fd941f6b, (0xb0c4, 47), 0x324, [(0xb2a0, 70), (0xb290, 71), (0xb298, 72)]),
    // 649850fad69f9228 trunk_wind
    (0xa24ef4563af24d0d, (0xb040, 47), 0x324, [(0xb21c, 70), (0xb20c, 71), (0xb214, 72)]),
    // c985aaf507dd3152 standard_anisotropy_dirt
    (0xa2bde12502ebd7e1, (0xa024, 42), 0x320, [(0xa200, 58), (0xa1fc, 59), (0xa1f8, 60)]),
    // 157d961dc763b8a4 standard_clearcoat
    (0xabdb15e16a79abd0, (0x9b88, 42), 0x31c, [(0x9d64, 58), (0x9d60, 59), (0x9d5c, 60)]),
    // 2cc6decf9a73aedd standard_inst
    (0xb13ef56bec8dbbaa, (0xb168, 47), 0x324, [(0xb344, 70), (0xb334, 71), (0xb33c, 72)]),
    // 5068b601735705a4 standard_lod_ground
    (0xb1a71f480e3c8110, (0xb340, 47), 0x324, [(0xb51c, 70), (0xb50c, 71), (0xb514, 72)]),
    // 3d7af3f375b862bd standard_vehicle_2lyr_wheel_
    (0xb5064402ef03007a, (0xd580, 42), 0x308, [(0xd764, 54), (0xd760, 55), (0xd75c, 57)]),
    // 0efa55e3d4952b26 standard_2lyr
    (0xb514abff95cde026, (0xbcc0, 47), 0x2e8, [(0xbe90, 69), (0xbe88, 71), (0xbe84, 72)]),
    // ffa23aec3187f880 standard_fabric
    (0xb52ae3ac8426b4d3, (0xb0e8, 47), 0x324, [(0xb2c4, 70), (0xb2b4, 71), (0xb2bc, 72)]),
    // c8a92fb86f31447f trees_standard_wind
    (0xbb74e129e71b9677, (0xa874, 39), 0x320, [(0xaa4c, 59), (0xaa48, 61), (0xaa40, 62)]),
    // 9baa27bb65889d34 standard_emissive_layer_dirt
    (0xc9425650a8f4c654, (0xa570, 45), 0x320, [(0xa74c, 61), (0xa748, 62), (0xa744, 63)]),
    // 0c0120fcb5aac198 standard_doublesided_dirt
    (0xd97388e94ca1308e, (0xb7c0, 47), 0x320, [(0xb99c, 70), (0xb98c, 71), (0xb994, 72)]),
    // 537522c620805a34 standard_pxm
    (0xdc333f40c958db7d, (0xb118, 47), 0x324, [(0xb2f4, 70), (0xb2e4, 71), (0xb2ec, 72)]),
    // 4eaca33ef0b5c5ac standard_vehicle_interior_2l
    (0xef234a501de2ce52, (0xb870, 41), 0x30c, [(0xba54, 54), (0xba50, 56), (0xba4c, 57)]),
    // 52b84c47ea411af2 standard_vehicle_emissive_an
    (0xf6958878de8d5e46, (0x9d98, 45), 0x314, [(0x9f74, 61), (0x9f70, 62), (0x9f6c, 63)]),
    // feb207119a4a496c standard_vehicle_2lyr_prop_s
    (0xf877cfc3b6429c8c, (0xb7d0, 41), 0x30c, [(0xb9b4, 54), (0xb9b0, 56), (0xb9ac, 57)]),
    // dbdf9f9df42b2c69 standard_uber_4lyr_spx_dm_hb
    (0xf9bf4cc701aa429f, (0xc4d4, 43), 0x2f4, [(0xc6a4, 66), (0xc69c, 68), (0xc698, 69)]),
    // f32e9279590aa073 standard_vehicle_2lyr_prop
    (0xfc61b537c41d7a10, (0xb7c8, 41), 0x30c, [(0xb9ac, 54), (0xb9a8, 56), (0xb9a4, 57)]),
    // 05b939a0705f27ed standard_anisotropy
    (0xfcff4dbf2d0bca17, (0x9b78, 42), 0x31c, [(0x9d54, 58), (0x9d50, 59), (0x9d4c, 60)]),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The programs' containers (out of the title's archive, not in the tree), by the title's hash.
    fn containers() -> Vec<(String, Vec<u8>)> {
        let Ok(dir) = std::env::var("LARP_MIRROR_PROGRAMS") else { return Vec::new() };
        let mut all: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|f| f.extension().is_some_and(|e| e == "dxbc"))
            .map(|f| (f.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read(&f).unwrap()))
            .collect();
        all.sort();
        all
    }

    /// A small program with the shape of the title's: `1 - alpha`, the pixel's load, a branch, the three sums and a use of them.
    fn small(early: bool) -> (Program, Row) {
        let sum = |to: u32, from: u32| 0x2B << 25 | to << 17 | from << 9 | (256 + 5);
        let mut code = vec![
            0x080A_08F2, // 0x00 v_sub_f32 v5, 1.0, v4
            0xF000_110A, 0x0003_1A00, 3, // 0x04 image_load v26, (v0, v3), s12
            0xBF06_8007, // 0x10 s_cmp_eq_u32 s7, 0
            0xBF85_0001, // 0x14 s_cbranch_scc1 0x1c
            0xBF80_0000, // 0x18 s_nop
            sum(10, 20), // 0x1c
            sum(11, 21), // 0x20
        ];
        code.push(if early { 0x0602_170A } else { 0xBF80_0000 }); // 0x24 v_add_f32 v1, v10, v11
        code.extend([
            sum(12, 22), // 0x28
            0x0602_170A, // 0x2c v_add_f32 v1, v10, v11
            0x0604_1901, // 0x30 v_add_f32 v2, v1, v12
            0xBF81_0000, // 0x34 s_endpgm
        ]);
        let code: Vec<u8> = code.iter().flat_map(|w: &u32| w.to_le_bytes()).collect();
        let p = crate::ir::build(&code, false, 32).unwrap();
        (p, (1, (0, 4), 4, [(0x1c, 10), (0x20, 11), (0x28, 12)]))
    }

    #[test]
    fn the_answer_goes_after_the_three_sums_and_what_follows_reads_it() {
        let (mut p, row) = small(false);
        assert_eq!(put(&mut p, &row, None), Some(()));
        let (b, i) = p.blocks.iter().enumerate()
            .find_map(|(b, block)| block.insts.iter().position(|i| Take::of(&i.machine).is_some()).map(|i| (b, i)))
            .unwrap();
        let insts = &p.blocks[b].insts;
        assert_eq!(insts[i - 1].machine.offset, 0x28);
        let take = Take::of(&insts[i].machine).unwrap();
        assert_eq!(take.light, [10, 11, 12]);
        // It reads the sums, 1 - alpha's alpha and the pixel the picture was loaded at.
        let sub = p.blocks[0].insts[0].read(Reg::V(4));
        assert!(sub.is_some() && insts[i].read(Reg::V(take.alpha)) == sub);
        let load = &p.blocks[0].insts[1];
        assert_eq!(take.pixel.map(|r| insts[i].read(Reg::V(r))), [load.read(Reg::V(0)), load.read(Reg::V(3))]);
        assert!(insts[i].read(KIND).is_some());
        for (reg, reader) in [(10, i + 1), (11, i + 1), (12, i + 2)] {
            let made = insts[i].write(Reg::V(reg));
            assert!(made.is_some() && made != insts[i].read(Reg::V(reg)));
            assert_eq!(insts[reader].read(Reg::V(reg)), made);
        }
    }

    #[test]
    fn a_coat_is_read_where_it_was_made_and_not_where_it_is_read() {
        // (v20 to v22 come in with the program; v5, v26 and v2 are made in it: before, before and after)
        let (mut p, row) = small(false);
        let from = |made: [(u32, u8); 7]| (1, made);
        let there = from([(0x28, 22), (0x1c, 20), (0x04, 0), (0x04, 3), (0x1c, 5), (0x28, 5), (0x20, 5)]);
        assert_eq!(put(&mut p, &row, Some(&there)), None, "what comes in with the program is in no block");
        let there = from([(0x1c, 5); 7]);
        assert_eq!(put(&mut p, &row, Some(&there)), Some(()));
        let take = p.blocks.iter().flat_map(|b| &b.insts).find(|i| Take::of(&i.machine).is_some()).unwrap();
        let coat = Take::of(&take.machine).unwrap().coat.unwrap();
        let five = p.blocks[0].insts[0].write(Reg::V(5));
        assert!(five.is_some() && coat.iter().all(|&r| take.read(Reg::V(r)) == five), "{coat:?}");

        let (mut p, row) = small(false);
        let late = from([(0x1c, 5), (0x1c, 5), (0x1c, 5), (0x1c, 5), (0x1c, 5), (0x1c, 5), (0x30, 1)]);
        assert_eq!(put(&mut p, &row, Some(&late)), None, "one is made after the sums");
    }

    #[test]
    fn every_coat_is_of_a_listed_program() {
        assert!(COATS.iter().all(|c| takes(c.0)));
        assert!(COATS.windows(2).all(|c| c[0].0 < c[1].0));
    }

    #[test]
    fn a_program_that_is_not_as_listed_stays_as_it_is() {
        let count = |p: &Program| p.blocks.iter().map(|b| b.insts.len()).sum::<usize>();
        let (mut p, row) = small(true);
        let (mut q, mut other) = small(false);
        let before = (count(&p), count(&q));
        assert_eq!(put(&mut p, &row, None), None, "a sum is used before the third is made");
        other.2 = 8;
        assert_eq!(put(&mut q, &other, None), None, "no load there");
        assert!(!take_answers(&mut q, 1), "not listed");
        assert_eq!((count(&p), count(&q)), before);
    }

    #[test]
    fn the_listed_registers_are_red_green_and_blue() {
        let mut wrong = 0;
        for (name, data) in containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let key = crate::emit::code_key(&native.code);
            let Some(row) = PROGRAMS.iter().find(|r| r.0 == key) else {
                println!("{name} not listed");
                continue;
            };
            let p = crate::ir::build(&native.code, native.wave64, native.vgprs).unwrap();
            let found = row.3.map(|(offset, reg)| {
                let (b, i) = at(&p, offset, "v_fmac_f32").unwrap();
                colours(&p, p.blocks[b].insts[i].write(Reg::V(reg)).unwrap())
            });
            println!("{name} {key:016x} colours {found:?}");
            wrong += u32::from(found != [1, 2, 4]);
        }
        assert_eq!(wrong, 0);
    }

    /// What a listed coat names as E is what the program multiplies the taken light by, colour by
    /// colour, and `y` and `x` are two numbers of one picture.
    #[test]
    fn the_listed_coats_are_what_the_light_is_multiplied_by() {
        let mut seen = 0;
        for (name, data) in containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let key = crate::emit::code_key(&native.code);
            let Some(coated) = COATS.iter().find(|r| r.0 == key) else { continue };
            let p = crate::spill::build(&native).unwrap();
            let insts = || p.blocks.iter().flat_map(|b| &b.insts);
            // (not what a register held before a part of its lanes was written)
            let takes_in = |i: &Inst, v: Value| {
                let operands = crate::ir::operand_reads(&p, i);
                i.reads.iter().any(|r| r.1 == v && operands.contains(&r.0))
            };
            let take = insts().find(|i| Take::of(&i.machine).is_some()).unwrap();
            let Take { light, coat, .. } = Take::of(&take.machine).unwrap();
            let coat = coat.unwrap();
            for (k, colour) in light.into_iter().enumerate() {
                let (made, e) = (take.write(Reg::V(colour)).unwrap(), take.read(Reg::V(coat[4 + k])).unwrap());
                let users: Vec<_> = insts().filter(|i| takes_in(i, made)).collect();
                assert_eq!(users.len(), 1, "{name}: colour {k}");
                assert_eq!(users[0].name(), "v_mul_legacy_f32", "{name}: colour {k}");
                assert!(takes_in(users[0], e), "{name}: colour {k} by another");
                assert_eq!(users[0].machine.offset, coated.1[4 + k].0 as usize);
            }
            let [high, low] = [2, 3].map(|k| take.read(Reg::V(coat[k])).unwrap());
            let table = insts().find(|i| i.writes.iter().any(|w| w.1 == high)).unwrap();
            assert!(table.name() == "image_sample_lz" && table.writes.iter().any(|w| w.1 == low), "{name}");
            seen += 1;
        }
        println!("{seen} coats");
    }

    /// Every listed program translates with the answers taken, and the validator takes it.
    #[test]
    fn the_listed_programs_translate_and_validate() {
        use crate::emit;
        let all = containers();
        if all.is_empty() {
            return;
        }
        emit::set_host_native_16bit(true);
        emit::set_host_nvidia_windows(true);
        emit::set_host_max_wave(32);
        emit::set_host_nvidia(true);
        emit::set_view_heap_limit(999_999);
        emit::set_view_title_limit(1_000_000 - (2 + (1 << 17) + (1 << 18)));
        let run = move || {
            let validator = emit::validator::Validator::load(emit::validator::Validator::default_path().as_deref());
            let mut validator = validator.expect("the validator");
            let mut taken = 0;
            for (name, data) in all {
                let native = emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
                let key = emit::code_key(&native.code);
                let p = crate::spill::build(&native).unwrap();
                let ours = p.blocks.iter().flat_map(|b| &b.insts).filter(|i| Take::of(&i.machine).is_some()).count();
                // (programs that only take what their shine asks for are not listed, [`crate::rough_lobe`])
                assert!(ours == 1 || !takes(key), "{name}");
                let told = p.blocks.iter().flat_map(|b| &b.insts).filter(|i| crate::rough_lobe::Tell::of(&i.machine).is_some()).count();
                println!("{name} {key:016x} tells {told}");
                taken += ours;
                let shader = emit::translate(&data).unwrap();
                let valid = validator.validate(&mut shader.dxil.clone());
                println!("{name} {key:016x} takes {ours} dxil {} valid {valid:?}", shader.dxil.len());
                assert!(valid.is_ok(), "{name}");
                if let Ok(to) = std::env::var("LARP_MIRROR_OUT") {
                    std::fs::write(format!("{to}/{name}.dxil"), &shader.dxil).unwrap();
                }
            }
            println!("{taken} programs");
        };
        std::thread::Builder::new().stack_size(256 << 20).spawn(run).unwrap().join().unwrap();
    }
}
