//! The light around of a sharp reflection's hit whose own short ray met something near it.
//!
//! What a reflection shows takes its light around from the irradiance cache, which has one probe for a cell of 1 to 4 m
//! and knows nothing of what stands within a cell of the point. The sun ray pass of the reflections
//! (`shaders/replace/cell_ray.hlsli`) sends one ray as long as the cell from every such hit, spread by the cosine about its
//! normal. Where it meets something, the light of that thing is what comes from there, and stands in the answers
//! ([`crate::mirror`]) of another kind of reflection than the hit's: glass has ordinary surfaces' (their programs have run
//! by then), ordinary surfaces have water's and water has glass'. The tag tells whose it is, so no one takes a wrong one.
//!
//! Here the hit programs take it. All of them end the light around with three products with 1/pi ([`crate::dim`]); after the
//! last of them comes one instruction of ours: `product = answer`, where the pixel has one. The pass has already taken off it
//! what cars and people stop. Without an answer the products stay, bit for bit.
//!
//! The same instruction then adds the light of the street's far lamps on the hit (`shaders/replace/far_lamps.hlsli`), which is over pi
//! too and stands in a picture behind the answers whose place is in the answers' fourth head ([`LIT`]), or 0.
//!
//! Between that place and the end the title changes the light around: a tint by the ground below that takes up to five sixths of it
//! past 144 m of the camera (constants +0x798 to +0x7c4), a byte of the object, a fade over the ray's first half metre. The street's
//! lamps have none of that. So the instruction also leaves which part of the sum is lamps, by colour, and the title's factor `f` for
//! the light around becomes `f (1 - part) + part` ([`factors`]): the light around times `f`, and the lamps whole.
//!
//! The title itself lights a hit by one far lamp: the strongest of the map files' that its cell names, in a grid of 30 by 30 by 15 cells
//! of 16 m about the camera, without a shadow. The far lamps have that one too, so its even light stood there twice. Where the pixel has an
//! answer of the far lamps, lit or not, the title's one keeps its shine alone ([`lone`]).
//!
//! A leaf, a cloth or a lamp's own lens lets light through ([`through`]: how much, `T`, is known to the hit program alone). By the title's rule
//! (PSSpotLight 2e1e02b1a49c1a86, 0x108c-0x1104 and 0x1954-0x19cc; this program's own lamps have the same) its front throws back less, and it
//! shines with the light on its other side. That light the pass leaves in a second picture ([`BACK`]), with how it stands to the view.

use crate::gfx10::{Encoding, Fields, Instruction, Operand};
use crate::ir::{Inst, Program, Reg, Value};
use crate::names::Names;

const VNOP: u32 = 0x7E00_0000;
const MARK: u32 = 0x4152_4E44;
const EXEC: u8 = 126;
/// The byte of the answers with the place of the far lamps' picture.
pub(crate) const LIT: u32 = 52;
/// The byte of the answers with the place of the picture of what falls on the other side, or 0.
pub(crate) const BACK: u32 = 60;
/// That picture's halves hold the light over this.
pub(crate) const BACK_SCALE: f32 = 16.0;

/// The instruction of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NearRay {
    /// Red, green, blue: read and written.
    pub light: [u8; 3],
    pub pixel: [u8; 2],
    /// Where the kind of reflection is ([`crate::names::kind_reg`]).
    pub kind: u8,
    /// Written: which part of red, green, blue is far lamps. Without these no lamps are added.
    pub lamps: Option<[u8; 3]>,
    /// Written: 1 where the far lamps have an answer for the pixel, else 0. For the title's one far lamp.
    pub told: Option<u8>,
    /// Read: how much light the surface lets through ([`through`]). Only with `lamps`.
    pub through: Option<u8>,
}

impl NearRay {
    pub(crate) fn of(inst: &Instruction) -> Option<NearRay> {
        let (light, pixel, lamps, through) = match *inst.words.as_slice() {
            [VNOP, MARK, light, pixel, lamps] => (light, pixel, lamps, None),
            [VNOP, MARK, light, pixel, lamps, through] => (light, pixel, lamps, Some(through as u8)),
            _ => return None,
        };
        let ([r, g, b, told], [x, y, kind, tells], [red, green, blue, has]) = (light.to_le_bytes(), pixel.to_le_bytes(), lamps.to_le_bytes());
        Some(NearRay { light: [r, g, b], pixel: [x, y], kind, lamps: (has != 0).then_some([red, green, blue]), told: (tells != 0).then_some(told), through })
    }

    fn machine(self, offset: usize) -> Instruction {
        let ([r, g, b], [x, y]) = (self.light, self.pixel);
        let mut words = vec![VNOP, MARK, u32::from_le_bytes([r, g, b, self.told.unwrap_or(0)]), u32::from_le_bytes([x, y, self.kind, u8::from(self.told.is_some())]), self.lamps.map_or(0, |[r, g, b]| u32::from_le_bytes([r, g, b, 1]))];
        words.extend(self.through.map(u32::from));
        Instruction { offset, encoding: Encoding::Vop1, opcode: 0, words }
    }

    /// The registers it reads ([`crate::ir::operand_reads`]).
    pub(crate) fn operand_reads(self, lanes: u8) -> Vec<Reg> {
        let vector = self.light.into_iter().chain(self.pixel).chain(self.through).map(Reg::V);
        vector.chain([crate::names::kind_reg(self.kind)]).chain((0..lanes).map(|i| Reg::S(EXEC + i))).collect()
    }
}

/// Whether every way from the entry to block `to` comes through block `by`.
fn always_through(p: &Program, by: usize, to: usize) -> bool {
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

/// The pixel's two coordinates, in v0 and v3 where the place says: what the program's first picture is loaded at that is loaded on every way to block `to`.
fn pixel(p: &Program, to: usize) -> Option<([Value; 2], (usize, usize))> {
    let mut loads: Vec<(usize, usize, usize)> = p.blocks.iter().enumerate().flat_map(|(b, block)| {
        block.insts.iter().enumerate().filter(|(_, i)| i.name() == "image_load").map(move |(k, i)| (i.machine.offset, b, k))
    }).collect();
    loads.sort_unstable();
    let &(_, b, k) = loads.iter().find(|l| l.1 != to && always_through(p, l.1, to))?;
    let inst = &p.blocks[b].insts[k];
    Some(([inst.read(Reg::V(0))?, inst.read(Reg::V(3))?], (b, k)))
}

/// Which of the colours value `v` is made of (bit 0 red), by the components of the pictures with the light
/// around, which are the ones sampled shortly before `end`, where the products stand.
fn colours(p: &Program, v: Value, end: usize) -> u8 {
    use std::collections::{HashMap, HashSet};
    let mut made: HashMap<Value, (usize, usize)> = HashMap::new();
    let mut joined: HashMap<Value, &[Value]> = HashMap::new();
    for (b, block) in p.blocks.iter().enumerate() {
        joined.extend(block.phis.iter().map(|f| (f.value, &f.args[..])));
        for (i, inst) in block.insts.iter().enumerate() {
            made.extend(inst.writes.iter().map(|w| (w.1, (b, i))));
        }
    }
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
        if inst.name().starts_with("image_sample") {
            // (the sky's rows have their fourth number from all three colours)
            if let Fields::Image { data: Operand::Vector { reg, .. }, dmask, .. } = inst.fields
                && let Some(Reg::V(to)) = inst.writes.iter().find(|w| w.1 == v).map(|w| w.0)
                && dmask & 7 == 7 && to - reg < 3 && (end.saturating_sub(0xC00)..end).contains(&inst.machine.offset)
            {
                found |= 1 << (to - reg);
            }
            continue;
        }
        if inst.name().starts_with("image") || inst.name().starts_with("buffer") || inst.name().starts_with("s_") {
            continue;
        }
        let operands = crate::ir::operand_reads(p, inst);
        next.extend(inst.reads.iter().filter(|r| matches!(r.0, Reg::V(_)) && operands.contains(&r.0)).map(|r| r.1));
    }
    found
}

/// The title's factor of one colour of the light around.
struct Factor {
    /// The product that makes it, as (block, place).
    at: (usize, usize),
    reg: u8,
    value: Value,
    /// The products with the light that take it. (What else takes it is not light around and keeps it as it is.)
    uses: Vec<(usize, usize)>,
}

/// The factors that stand after `end` on the light around, whose colours `made` are: `t = a w + 1` with one strength `w` for the three,
/// then `f = m t` with one `m`, and each `f` goes on things made of one colour of the light. None unless there are just three.
fn factors(p: &Program, made: [Value; 3], block: usize, end: usize) -> Option<[Factor; 3]> {
    use std::collections::{HashMap, HashSet};
    let insts = || p.blocks.iter().enumerate().flat_map(|(b, of)| of.insts.iter().enumerate().map(move |(i, inst)| ((b, i), inst)));
    let vector = |inst: &Inst, k: usize| match &inst.fields {
        Fields::Valu(v) if v.neg | v.abs | v.omod == 0 && v.sdwa.is_none() && v.dpp.is_none() => match v.src.get(k) {
            Some(Operand::Vector { reg, .. }) => inst.read(Reg::V(*reg)),
            _ => None,
        },
        _ => None,
    };
    let whole = |inst: &Inst| matches!(&inst.fields, Fields::Valu(v) if v.src.get(2) == Some(&Operand::Const(242)) && !v.clamp);
    let written = |inst: &Inst| inst.writes.iter().find_map(|w| if let Reg::V(r) = w.0 { Some((r, w.1)) } else { None });
    // (what a lane that does not run keeps stands among the reads too, and is not one)
    let takes = |i: &Inst, of: &HashSet<Value>| {
        i.reads.iter().any(|r| matches!(r.0, Reg::V(_)) && of.contains(&r.1)) && {
            let operands = crate::ir::operand_reads(p, i);
            i.reads.iter().any(|r| matches!(r.0, Reg::V(_)) && of.contains(&r.1) && operands.contains(&r.0))
        }
    };
    let mut tints: HashMap<Value, Vec<Value>> = HashMap::new();
    for (_, inst) in insts().filter(|(_, i)| i.name() == "v_fma_f32" && whole(i)) {
        if let (Some(a), Some(b), Some(to)) = (vector(inst, 0), vector(inst, 1), written(inst)) {
            [a, b].into_iter().for_each(|w| tints.entry(w).or_default().push(to.1));
        }
    }
    let mut found = Vec::new();
    for t in tints.into_values().filter(|t| t.len() == 3) {
        let products: Vec<_> = insts().filter_map(|(at, i)| {
            let (a, b) = (vector(i, 0)?, vector(i, 1)?);
            let m = if t.contains(&a) { b } else if t.contains(&b) { a } else { return None };
            let clean = matches!(&i.fields, Fields::Valu(v) if !v.clamp);
            (i.name() == "v_mul_legacy_f32" && clean).then_some((at, written(i)?, m))
        }).collect();
        let [a, b, c] = products[..] else { continue };
        if a.2 != b.2 || a.2 != c.2 {
            continue;
        }
        let there = a.0.0;
        // What is made of each colour of the light around, by values: only what every way to the factors runs. (Between them stands the search for
        // the reflection on the hit, by a branch, which takes the light's three colours together for a strength.)
        let run: Vec<bool> = (0..p.blocks.len()).map(|b| b == block || b == there || always_through(p, b, there)).collect();
        let of = made.map(|v| {
            let mut all = HashSet::from([v]);
            loop {
                let before = all.len();
                for (b, _) in p.blocks.iter().zip(&run).filter(|b| *b.1) {
                    all.extend(b.phis.iter().filter(|f| f.args.iter().any(|a| all.contains(a))).map(|f| f.value).collect::<Vec<_>>());
                    for i in b.insts.iter().filter(|i| matches!(i.fields, Fields::Valu(_))) {
                        // (the answers of [`crate::mirror`] go on each colour in its own register)
                        if i.machine.words.len() > 1 && i.machine.words[0] == VNOP {
                            all.extend(i.writes.iter().filter(|w| i.read(w.0).is_some_and(|v| all.contains(&v))).map(|w| w.1).collect::<Vec<_>>());
                        } else if takes(i, &all) {
                            all.extend(i.writes.iter().filter(|w| matches!(w.0, Reg::V(_))).map(|w| w.1));
                        }
                    }
                }
                if all.len() == before {
                    break all;
                }
            }
        });
        let mut by_colour = [None, None, None];
        // (some programs have such factors on another light too, ahead of this one or past it)
        if [a, b, c].iter().any(|(at, ..)| at.0 != block && !always_through(p, block, at.0) || at.0 == block && at.1 <= end) {
            continue;
        }
        for (at, (reg, f), _) in [a, b, c] {
            let (mut colour, mut uses) = (None, Vec::new());
            for (place, i) in insts().filter(|(_, i)| takes(i, &HashSet::from([f]))) {
                let other = |v: Option<Value>| v.filter(|v| *v != f);
                let Some(other) = other(vector(i, 0)).or(other(vector(i, 1))) else { continue };
                let mine: Vec<_> = (0..3).filter(|&c| of[c].contains(&other)).collect();
                match mine[..] {
                    [] => continue,
                    [c] if i.name() == "v_mul_legacy_f32" && colour.is_none_or(|o| o == c) => colour = Some(c),
                    _ => return None,
                }
                uses.push(place);
            }
            if by_colour[colour?].replace(Factor { at, reg, value: f, uses }).is_some() {
                return None;
            }
        }
        if let [Some(red), Some(green), Some(blue)] = by_colour {
            found.push([red, green, blue]);
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

/// The two instructions behind a factor `f` that leave `f (1 - part) + part` where `part` was, in register `lamps`.
fn whole(p: &Program, names: &mut Names, f: &Factor, (lamps, part): (u8, Value)) -> Option<([Inst; 2], Value)> {
    let of = &p.blocks[f.at.0].insts[f.at.1];
    let exec: Vec<_> = of.reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();
    let (r, l, offset) = (u32::from(f.reg), u32::from(lamps), of.machine.offset);
    let less = Instruction { offset, encoding: Encoding::Vop3, opcode: 0x14B, words: vec![0xD54B_0000 | l, (256 + l) | (256 + r) << 9 | (256 + l) << 18 | 1 << 29] }; // v_fma_f32 l, -l, r, l
    let more = Instruction { offset, encoding: Encoding::Vop2, opcode: 3, words: vec![0x0600_0000 | l << 17 | l << 9 | (256 + r)] };                                 // v_add_f32 l, r, l
    let (one, two) = (names.value(), names.value());
    let make = |machine: Instruction, old: Value, new: Value| {
        let fields = machine.fields(p.wave64);
        let reads = [(Reg::V(lamps), old), (Reg::V(f.reg), f.value)].into_iter().chain(exec.iter().copied()).collect();
        Inst { machine, fields, reads, writes: vec![(Reg::V(lamps), new)] }
    };
    (!exec.is_empty()).then(|| ([make(less, part, one), make(more, one, two)], two))
}

/// Where the title takes how much of its one far lamp a surface throws back: the first picture sampled after its cell is worked out (two
/// numbers over -16 m), whose first number is the even part's front and the second what comes from behind (only programs with [`through`] take
/// that; the shine takes the first by another way). As (block, place), and registers and values of the one or two.
fn lone(p: &Program) -> Option<((usize, usize), Vec<(u8, Value)>)> {
    const CELL: u32 = 0xBD80_0000;                                                  // -1 / 16
    const LOOKUP: u32 = 0x3C25_7EB5;                                                // of the picture's coordinate, for a round lamp
    let mut all: Vec<_> = p.blocks.iter().enumerate().flat_map(|(b, of)| of.insts.iter().enumerate().map(move |(i, inst)| (inst.machine.offset, b, i))).collect();
    all.sort_unstable();
    let inst = |&(_, b, i): &(usize, usize, usize)| &p.blocks[b].insts[i];
    let has = |at: &(usize, usize, usize), word: u32| inst(at).machine.words.get(1..).is_some_and(|w| w.contains(&word));
    let cells: Vec<usize> = (0..all.len()).filter(|&k| has(&all[k], CELL)).collect();
    let [first, second] = cells[..] else { return None };
    if second - first > 16 {
        return None;
    }
    let k = (second..all.len()).find(|&k| inst(&all[k]).name().starts_with("image_sample"))?;
    if !all[second..k].iter().any(|at| has(at, LOOKUP)) || inst(&all[k]).name() != "image_sample_lz" {
        return None;
    }
    let Fields::Image { data: Operand::Vector { reg, .. }, dmask: dmask @ (1 | 3), .. } = inst(&all[k]).fields else { return None };
    let both = (reg..=reg + (dmask >> 1) as u8).map(|r| Some((r, inst(&all[k]).write(Reg::V(r))?))).collect::<Option<_>>()?;
    Some(((all[k].1, all[k].2), both))
}

/// The instruction behind that picture that takes one of its numbers away where `told` is 1: `v = -told v + v`.
fn without(p: &Program, names: &mut Names, (at, reg, value): ((usize, usize), u8, Value), told: (u8, Value)) -> Option<(Inst, Value)> {
    let of = &p.blocks[at.0].insts[at.1];
    let exec: Vec<_> = of.reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();
    let (r, l) = (u32::from(reg), u32::from(told.0));
    let machine = Instruction { offset: of.machine.offset, encoding: Encoding::Vop3, opcode: 0x14B, words: vec![0xD54B_0000 | r, (256 + l) | (256 + r) << 9 | (256 + r) << 18 | 1 << 29] }; // v_fma_f32 r, -l, r, r
    let (fields, made) = (machine.fields(p.wave64), names.value());
    let reads = [(Reg::V(told.0), told.1), (Reg::V(reg), value)].into_iter().chain(exec.iter().copied()).collect();
    (!exec.is_empty()).then(|| (Inst { machine, fields, reads, writes: vec![(Reg::V(reg), made)] }, made))
}

/// How much light the surface lets through, 0 to 1 and 0 for one that lets none: the title makes of it (by `2^((c^2 .0914 - .0962) / max(1e-4, .2 T))`,
/// whose first number stands once in the programs that have it) how bright the light from behind is. The value, a register that holds it, and
/// the place where the ways with and without have met again, ahead of block `to`.
fn through(p: &Program, to: usize) -> Result<(Value, Reg, (usize, usize)), &'static str> {
    const CURVE: u32 = 0x3DBB_208E;
    const FIFTH: u32 = 0x3E4C_CCCD;                                                 // .2
    let has = |i: &Inst, word: u32| i.machine.words.get(1..).is_some_and(|w| w.contains(&word));
    let insts = || p.blocks.iter().enumerate().flat_map(|(b, of)| of.insts.iter().map(move |i| (b, i)));
    let mut curves = insts().filter(|(_, i)| has(i, CURVE));
    let (Some((from, curve)), None) = (curves.next(), curves.next()) else { return Err("no curve") };
    let end = curve.machine.offset;
    let mut fifths = insts().filter(|(_, i)| i.name().starts_with("v_mul") && has(i, FIFTH) && (end.saturating_sub(0x60)..end).contains(&i.machine.offset));
    let (Some((_, fifth)), None) = (fifths.next(), fifths.next()) else { return Err("no fifth") };
    let Fields::Valu(v) = &fifth.fields else { return Err("no product") };
    let mut of = v.src.iter().filter_map(|s| if let Operand::Vector { reg, .. } = s { Some(*reg) } else { None });
    let (Some(reg), None) = (of.next(), of.next()) else { return Err("not of one register") };
    if v.neg | v.abs | v.omod != 0 || v.clamp || v.sdwa.is_some() || v.dpp.is_some() {
        return Err("not plain");
    }
    // Where all ways to `to` come through behind it and all lanes run again: in the same block, or in the first where the ways meet.
    let again = |b: usize, from: usize, most: usize| p.blocks[b].insts.iter().skip(from).take(most).position(|i| i.write(Reg::S(EXEC)).is_some()).map(|k| (b, from + k + 1));
    let place = if from == to || always_through(p, from, to) {
        let curve = p.blocks[from].insts.iter().position(|i| i.machine.offset == end).ok_or("no place")?;
        again(from, curve, usize::MAX)
    } else {
        let (mut seen, mut next) = (vec![false; p.blocks.len()], vec![from]);
        while let Some(b) = next.pop() {
            if !std::mem::replace(&mut seen[b], true) {
                next.extend(p.blocks[b].exit.successors());
            }
        }
        let first = |b: usize| p.blocks[b].insts.first().map_or(usize::MAX, |i| i.machine.offset);
        let meet = (0..p.blocks.len()).filter(|&b| seen[b] && first(b) > end && first(b) != usize::MAX && (b == to || always_through(p, b, to))).min_by_key(|&b| first(b)).ok_or("no block")?;
        // (or where no lane was sent to sleep on the way: the whole wave goes one way or the other)
        let lanes = |at: (usize, usize)| crate::names::held(p, Reg::S(EXEC), at);
        again(meet, 0, 2).or_else(|| (lanes((meet, 0)).is_some() && lanes((meet, 0)) == lanes((from, 0))).then_some((meet, 0)))
    }.ok_or("no lanes again")?;
    Ok((crate::names::held(p, Reg::V(reg), place).ok_or("not held")?, Reg::V(reg), place))
}

/// Has product `inst` take `to` where it took `from`.
fn turn(inst: &mut Inst, wave64: bool, from: (u8, Value), to: (u8, Value)) -> Option<()> {
    let (old, new) = (256 + u32::from(from.0), 256 + u32::from(to.0));
    let words = &mut inst.machine.words;
    match inst.machine.encoding {
        Encoding::Vop2 if words[0] & 0x1FF == old => words[0] = words[0] & !0x1FF | new,
        Encoding::Vop2 if words[0] >> 9 & 0xFF == old - 256 => words[0] = words[0] & !(0xFF << 9) | (new - 256) << 9,
        Encoding::Vop3 if words[1] & 0x1FF == old => words[1] = words[1] & !0x1FF | new,
        Encoding::Vop3 if words[1] >> 9 & 0x1FF == old => words[1] = words[1] & !(0x1FF << 9) | new << 9,
        _ => return None,
    }
    inst.fields = inst.machine.fields(wave64);
    // (the product may go into the factor's own register, whose lanes that do not run keep what they had)
    let kept = inst.writes.iter().any(|w| w.0 == Reg::V(from.0));
    inst.reads.retain(|r| *r != (Reg::V(from.0), from.1) || kept);
    inst.reads.push((Reg::V(to.0), to.1));
    Some(())
}

/// Puts the instruction behind the last of the three products; `code`: the program's, as the title's rules leave it before
/// [`crate::dim::patch`]. The word says why not.
pub fn take(p: &mut Program, code: &[u8]) -> Result<(), &'static str> {
    let sums = crate::dim::products(code).ok_or("no row")?;
    let mut places = Vec::new();
    for at in sums {
        let mut found = p.blocks.iter().enumerate().flat_map(|(b, block)| {
            block.insts.iter().enumerate().filter(|(_, i)| i.machine.offset == at as usize && i.name().starts_with("v_mul")).map(move |(i, _)| (b, i))
        });
        places.push(found.next().ok_or("a product is not there")?);
    }
    let one = |&(b, i): &(usize, usize)| {
        let w = p.blocks[b].insts[i].writes.iter().find(|w| matches!(w.0, Reg::V(_))).copied();
        w.ok_or("a product that writes nothing")
    };
    let old: Vec<(Reg, Value)> = places.iter().map(one).collect::<Result<_, _>>()?;
    let last = places[2];
    let (block, end) = last;
    if places.iter().any(|q| q.0 != block && !always_through(p, q.0, block)) {
        return Err("a product is passed by");
    }
    // Nothing takes a product before all three are there.
    for (k, q) in places.iter().enumerate() {
        for (b, of) in p.blocks.iter().enumerate() {
            for (i, inst) in of.insts.iter().enumerate() {
                let before = b == block && i <= end || b == q.0 && b != block && i > q.1;
                if before && (b, i) != *q && inst.reads.iter().any(|r| r.1 == old[k].1) {
                    return Err("a product is taken early");
                }
            }
        }
    }
    let mut order = [usize::MAX; 3];
    for (k, o) in old.iter().enumerate() {
        match colours(p, o.1, sums[1] as usize) {
            1 => order[0] = k,
            2 => order[1] = k,
            4 => order[2] = k,
            _ => return Err("a product of more than one colour"),
        }
    }
    if order.contains(&usize::MAX) {
        return Err("a colour twice");
    }
    let (pixel, load) = pixel(p, block).ok_or("no pixel")?;
    let kind = p.inputs.iter().find(|r| r.0 == crate::mirror::Take::kind()).ok_or("no kind")?.1;
    let light = order.map(|k| if let Reg::V(r) = old[k].0 { r } else { 0 });
    let was = order.map(|k| old[k].1);
    let mut names = Names::new(p, (block, end + 1));
    let (x, y) = (names.name(p, pixel[0], Reg::V(0), load)?, names.name(p, pixel[1], Reg::V(3), load)?);
    let kind = names.name(p, kind, crate::mirror::Take::kind(), (0, 0))?;
    let exec: Vec<_> = p.blocks[block].insts[end].reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();
    let made = was.map(|_| names.value());
    let renamed = |v: &mut Value| {
        if let Some(k) = was.iter().position(|o| o == v) {
            *v = made[k];
        }
    };
    for (b, of) in p.blocks.iter_mut().enumerate() {
        of.phis.iter_mut().flat_map(|f| &mut f.args).for_each(renamed);
        for (_, inst) in of.insts.iter_mut().enumerate().filter(|&(i, _)| b != block || i > end) {
            inst.reads.iter_mut().for_each(|r| renamed(&mut r.1));
        }
    }
    let [Reg::V(at_x), Reg::V(at_y)] = [x.0, y.0] else { return Err("no pixel") };
    // How much the surface lets through. (Without it the lamps light the front alone, as a surface that lets none through.)
    let through = through(p, block).and_then(|(v, from, at)| names.name(p, v, from, at)).ok();
    // The lamps' part, and what it does to the title's factors, from the back so that places stay what they are.
    let (mut parts, mut told) = (Vec::new(), None);
    if let Some(mut to) = factors(p, made, block, end).map(|f| f.into_iter().enumerate().collect::<Vec<_>>()) {
        for _ in 0..3 {
            let (reg, old) = names.free()?;
            parts.push((reg, old, names.value()));
        }
        to.sort_unstable_by_key(|f| std::cmp::Reverse(f.1.at));
        let mut put: Vec<((usize, usize), Vec<Inst>)> = Vec::new();
        for (c, f) in &to {
            let (ours, new) = whole(p, &mut names, f, (parts[*c].0, parts[*c].2)).ok_or("no lanes")?;
            for &(b, i) in &f.uses {
                turn(&mut p.blocks[b].insts[i], p.wave64, (f.reg, f.value), (parts[*c].0, new)).ok_or("a product that takes no other register")?;
            }
            put.push((f.at, ours.into()));
        }
        // The title's one far lamp, where every way to it comes through here.
        if let Some(one) = lone(p).filter(|l| l.0.0 == block && l.0.1 > end || l.0.0 != block && always_through(p, block, l.0.0)) {
            let (reg, old) = names.free()?;
            let new = names.value();
            let mut all = Vec::new();
            for (at, was) in one.1.into_iter().take(1 + usize::from(through.is_some())) {
                let (ours, left) = without(p, &mut names, (one.0, at, was), (reg, new)).ok_or("no lanes")?;
                for of in &mut p.blocks {
                    of.phis.iter_mut().flat_map(|f| &mut f.args).chain(of.insts.iter_mut().flat_map(|i| i.reads.iter_mut().map(|r| &mut r.1))).for_each(|v| {
                        if *v == was {
                            *v = left;
                        }
                    });
                }
                all.push(ours);
            }
            put.push((one.0, all));
            told = Some((reg, old, new));
        }
        put.sort_by_key(|q| std::cmp::Reverse(q.0));
        for ((b, i), ours) in put {
            p.blocks[b].insts.splice(i + 1..i + 1, ours);
        }
    }
    let through = through.filter(|_| !parts.is_empty());
    let clear = through.and_then(|t| if let Reg::V(r) = t.0 { Some(r) } else { None });
    let lamps = <[u8; 3]>::try_from(parts.iter().map(|p| p.0).collect::<Vec<_>>()).ok();
    let machine = NearRay { light, pixel: [at_x, at_y], kind: crate::names::kind_byte(kind.0), lamps, told: told.map(|t| t.0), through: clear }.machine(p.blocks[block].insts[end].machine.offset);
    let reads = light.into_iter().zip(was).map(|(r, v)| (Reg::V(r), v)).chain([x, y, kind]).chain(through).chain(parts.iter().chain(&told).map(|p| (Reg::V(p.0), p.1))).chain(exec).collect();
    let writes = light.into_iter().zip(made).map(|(r, v)| (Reg::V(r), v)).chain(parts.iter().chain(&told).map(|p| (Reg::V(p.0), p.2))).collect();
    let fields = machine.fields(p.wave64);
    names.finish(p, Inst { machine, fields, reads, writes });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instruction_reads_back_as_it_was_made() {
        let all = Some([240, 241, 242]);
        for (lamps, told, through) in [(None, None, None), (all, None, None), (all, Some(239), None), (all, Some(0), None), (all, Some(239), Some(0)), (all, None, Some(238))] {
            let ours = NearRay { light: [70, 71, 72], pixel: [0, 250], kind: 249, lamps, told, through };
            assert_eq!(NearRay::of(&ours.machine(0x9be0)), Some(ours));
        }
    }

    /// Of the title's programs in `LARP_HIT_PROGRAMS`: how many leave the lamps' part, and that it goes on three factors by two instructions each.
    #[test]
    fn lamps_go_past_the_titles_factors() {
        let mut uses = std::collections::BTreeMap::new();
        let (mut with, mut without, mut none) = (0, Vec::new(), Vec::new());
        let (mut lone, mut both) = (0, Vec::new());
        let (mut clear, mut miss, mut twice) = (Vec::new(), Vec::new(), 0);
        for (name, data) in crate::standing::containers() {
            let c = crate::Container::parse(&data).unwrap();
            let Ok(native) = crate::emit::translated_program(&c) else { continue };
            let p = crate::spill::build(&native).unwrap();
            let insts: Vec<_> = p.blocks.iter().flat_map(|b| &b.insts).collect();
            let Some((ours, of)) = insts.iter().find_map(|i| Some((NearRay::of(&i.machine)?, *i))) else {
                none.push(name);
                continue;
            };
            let Some(regs) = ours.lamps else {
                without.push(name);
                continue;
            };
            with += 1;
            // What it lets through: the value the title's own curve is made of, in every program with the curve.
            let curve = insts.iter().any(|i| i.machine.words.get(1..).is_some_and(|w| w.contains(&0x3DBB_208E)));
            if ours.through.is_some() != curve {
                let block = p.blocks.iter().position(|b| b.insts.iter().any(|i| NearRay::of(&i.machine).is_some())).unwrap();
                miss.push(format!("{name} {:?}", super::through(&p, block)));
            }
            if let Some(t) = ours.through {
                assert!(of.read(Reg::V(t)).is_some(), "{name}");
                clear.push(name.clone());
            }
            // The title's one far lamp: one instruction reads the word, writes the even part, and the title's next product takes what it leaves.
            if let Some(told) = ours.told {
                lone += 1;
                let word = of.write(Reg::V(told)).unwrap();
                let read: Vec<_> = insts.iter().filter(|i| i.read(Reg::V(told)) == Some(word)).collect();
                assert!(read.len() == 1 || read.len() == 2 && ours.through.is_some(), "{name}");
                twice += usize::from(read.len() == 2);
                for read in read {
                    let left = read.writes[0];
                    assert!(read.name() == "v_fma_f32" && read.read(left.0).is_some(), "{name}");
                    let takes: Vec<_> = insts.iter().filter(|i| i.reads.iter().any(|r| *r == left) && crate::ir::operand_reads(&p, i).contains(&left.0)).map(|i| i.name()).collect();
                    assert!(!takes.is_empty() && takes.iter().all(|n| *n == "v_mul_legacy_f32"), "{name} {takes:?}");
                }
            } else {
                both.push(name.clone());
            }
            for r in regs {
                let part = of.write(Reg::V(r)).unwrap();
                let read: Vec<_> = insts.iter().filter(|i| i.read(Reg::V(r)) == Some(part)).map(|i| i.name()).collect();
                assert_eq!(read, ["v_fma_f32"], "{name}");
                let last = insts.iter().filter_map(|i| (i.name() == "v_add_f32").then(|| i.write(Reg::V(r))).flatten()).last().unwrap();
                let read: Vec<_> = insts.iter().filter(|i| i.read(Reg::V(r)) == Some(last)).map(|i| i.name()).collect();
                assert!(!read.is_empty() && read.iter().all(|n| *n == "v_mul_legacy_f32"), "{name} {read:?}");
                *uses.entry(read.len()).or_insert(0) += 1;
            }
        }
        println!("the title's one far lamp gives way from behind too in {twice}");
        println!("not known {} {miss:#?}", miss.len());
        println!("lets light through {} {}", clear.len(), clear.join(" "));
        println!("the title's one far lamp gives way in {lone}, not in {both:?}");
        println!("lamps {with}, a near ray and no lamps {without:?}, no near ray {}, products a colour {uses:?}", none.len());
    }
}
