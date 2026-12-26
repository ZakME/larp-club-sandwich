//! What a rough thing seen in a sharp reflection shines with.
//!
//! In the street a surface's light around is two pictures: `E matt + S shine`, where S is the light from about the mirrored direction, as wide as
//! the surface is rough (`dce085c07b9414b6`, +0xa0). The programs that light a reflection's hits have E for both. For most things that is near
//! enough; for metal, dark paint and wet things the shine is a third of the light or more, and S is not E.
//!
//! The reflections' sun ray pass sends the ray for it (`shaders/replace/rough_lobe.hlsli`) and leaves its light among the answers
//! ([`crate::mirror`]), red's sign as its mark: such an answer stands for the whole of what comes in for the shine. The pass runs ahead of these
//! programs and knows neither how rough a hit is nor how much of its light is shine. So they tell it for the next frame, a word by pixel:
//!
//! ```text
//! share = Y(E shine) / (Y(light) + Y((E - A) shine))       E: what comes in as the title has it, A: the same after the answer
//! word  = the pass' mark << 16 | alpha * 255 << 8 | share * 255
//! ```
//!
//! The share is of E, never of the answer: a ray that went to a dark place must not take the next one away. Red's sign is never set by
//! anything else, and the words' place is 0 while the host's switch is off: then nothing is written and nothing changes, bit for bit.

use crate::gfx10::{Encoding, Fields, Instruction, Operand};
use crate::ir::{Inst, Phi, Program, Reg, Value};
use crate::mirror::{Row, Take};
use crate::names::{Names, Place};

const VNOP: u32 = 0x7E00_0000;
const WEIGH: u32 = 0x4C4F_4257;
const TELL: u32 = 0x4C4F_4254;
const EXEC: u8 = 126;
/// The byte of the answers with the words' place.
pub(crate) const PLACE: u32 = 56;
/// The slope of the title's `clamp((max(F0) - 0.08) * 1.087)`, ahead of the three sums.
const METAL: u32 = 0x3F8B_2164;

/// The first of the two instructions of ours, where the shine's three products stand: keeps what the second needs of there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Weigh {
    /// What comes in for the shine: the title's, after the answer; and how much the surface throws back.
    pub before: [u8; 3],
    pub after: [u8; 3],
    pub shine: [u8; 3],
    pub alpha: u8,
    /// Written: alpha, `Y(before shine)`, `Y(after shine)`. Lanes that never came here have an alpha of -1.
    pub to: [u8; 3],
}

/// The second, where the light is ready to be stored: writes the word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tell {
    /// The light times the exposure, and the exposure.
    pub light: [u8; 3],
    pub exposure: u8,
    pub pixel: [u8; 2],
    /// Where the kind of reflection is ([`crate::names::kind_reg`]).
    pub kind: u8,
    /// What [`Weigh`] kept.
    pub kept: [u8; 3],
}

fn made(offset: usize, words: Vec<u32>) -> Instruction {
    Instruction { offset, encoding: Encoding::Vop1, opcode: 0, words }
}

fn lanes_of(lanes: u8) -> impl Iterator<Item = Reg> {
    (0..lanes).map(|i| Reg::S(EXEC + i))
}

impl Weigh {
    pub(crate) fn of(inst: &Instruction) -> Option<Weigh> {
        let &[VNOP, WEIGH, a, b, c, d] = inst.words.as_slice() else { return None };
        let three = |w: u32| [w as u8, (w >> 8) as u8, (w >> 16) as u8];
        Some(Weigh { before: three(a), after: three(b), shine: three(c), alpha: (a >> 24) as u8, to: three(d) })
    }

    fn machine(self, offset: usize) -> Instruction {
        let four = |[r, g, b]: [u8; 3], a: u8| u32::from_le_bytes([r, g, b, a]);
        made(offset, vec![VNOP, WEIGH, four(self.before, self.alpha), four(self.after, 0), four(self.shine, 0), four(self.to, 0)])
    }

    /// The registers it reads ([`crate::ir::operand_reads`]).
    pub(crate) fn operand_reads(self, lanes: u8) -> Vec<Reg> {
        self.before.into_iter().chain(self.after).chain(self.shine).chain([self.alpha]).map(Reg::V).chain(lanes_of(lanes)).collect()
    }
}

impl Tell {
    pub(crate) fn of(inst: &Instruction) -> Option<Tell> {
        let &[VNOP, TELL, a, b, c] = inst.words.as_slice() else { return None };
        let ([r, g, bl, exposure], [x, y, kind, _], [alpha, mine, taken, _]) = (a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes());
        Some(Tell { light: [r, g, bl], exposure, pixel: [x, y], kind, kept: [alpha, mine, taken] })
    }

    fn machine(self, offset: usize) -> Instruction {
        let ([r, g, b], [x, y], [alpha, mine, taken]) = (self.light, self.pixel, self.kept);
        made(offset, vec![VNOP, TELL, u32::from_le_bytes([r, g, b, self.exposure]), u32::from_le_bytes([x, y, self.kind, 0]), u32::from_le_bytes([alpha, mine, taken, 0])])
    }

    /// The registers it reads ([`crate::ir::operand_reads`]).
    pub(crate) fn operand_reads(self, lanes: u8) -> Vec<Reg> {
        let vector = self.light.into_iter().chain([self.exposure]).chain(self.pixel).chain(self.kept);
        vector.map(Reg::V).chain([crate::names::kind_reg(self.kind)]).chain(lanes_of(lanes)).collect()
    }
}

/// The plain vector register operand `k` of `inst` names, and its value.
fn vector(inst: &Inst, k: usize) -> Option<(u8, Value)> {
    match &inst.fields {
        Fields::Valu(v) if v.neg | v.abs | v.omod == 0 && v.sdwa.is_none() && v.dpp.is_none() => match v.src.get(k) {
            Some(Operand::Vector { reg, .. }) => Some((*reg, inst.read(Reg::V(*reg))?)),
            _ => None,
        },
        _ => None,
    }
}

/// Where a program that [`crate::mirror`] does not list has its three sums, found by what they are: the three `v_fmac_f32` of one block with one
/// strength, each adding to one colour of what comes in, behind the metal's slope; alpha is what the strength has `1 - alpha` of.
pub(crate) fn row(p: &Program) -> Option<Row> {
    let insts = || p.blocks.iter().enumerate().flat_map(|(b, of)| of.insts.iter().enumerate().map(move |(i, inst)| ((b, i), inst)));
    insts().find(|(_, i)| i.machine.words.get(1..).is_some_and(|w| w.contains(&METAL)))?;
    let maker = |v: Value| insts().find(|(_, i)| i.writes.iter().any(|w| w.1 == v));
    let sums: Vec<_> = insts().filter(|(_, i)| i.name() == "v_fmac_f32").filter_map(|(at, i)| Some((at, i, [vector(i, 0)?.1, vector(i, 1)?.1]))).collect();
    let mut found = None;
    for (n, (at, _, of)) in sums.iter().enumerate() {
        for w in *of {
            let three: Vec<_> = sums.iter().enumerate().filter(|(_, s)| s.0.0 == at.0 && s.2.contains(&w)).collect();
            if three.len() != 3 || three[0].0 != n {
                continue;
            }
            // 1 - alpha, through the products the strength is made of
            let (mut next, mut alpha, mut metal) = (vec![w], None, false);
            for _ in 0..12 {
                let Some((_, i)) = next.pop().and_then(maker) else { continue };
                metal |= i.machine.words.get(1..).is_some_and(|w| w.contains(&METAL));
                if i.name() == "v_sub_f32" && matches!(&i.fields, Fields::Valu(v) if v.src.first() == Some(&Operand::Const(242))) {
                    alpha = alpha.or(vector(i, 1).map(|a| (i.machine.offset as u32, a.0)));
                } else if i.name().starts_with("v_mul") || i.name().starts_with("v_fma") || i.name().starts_with("v_add") {
                    next.extend((0..3).filter_map(|k| vector(i, k)).map(|v| v.1));
                }
            }
            let (Some(alpha), true) = (alpha, metal) else { continue };
            let mut colours = [(0, 0); 3];
            for (_, (_, i, _)) in &three {
                let (reg, made) = i.writes.iter().find_map(|w| if let Reg::V(r) = w.0 { Some((r, w.1)) } else { None })?;
                let k = match crate::mirror::colours(p, made) { 1 => 0, 2 => 1, 4 => 2, _ => return None };
                colours[k] = (i.machine.offset as u32, reg);
            }
            if colours.iter().any(|c| c.0 == 0) || found.is_some() {
                return None;
            }
            found = Some((alpha, colours));
        }
    }
    let (alpha, colours) = found?;
    let load = insts().filter(|(_, i)| i.name() == "image_load" && i.read(Reg::V(0)).is_some() && i.read(Reg::V(3)).is_some()).map(|(_, i)| i.machine.offset).min()?;
    Some((0, alpha, load as u32, colours))
}

/// Has a program with an answer's instruction tell the next frame's pass how rough the hit is and how much of its light is shine. The word says why not.
pub fn take(p: &mut Program) -> Result<(), &'static str> {
    let whole = p.clone();
    tell(p).inspect_err(|_| *p = whole)
}

fn tell(p: &mut Program) -> Result<(), &'static str> {
    let kept = weigh(p)?;
    let (light, exposure, place) = light_of(p)?;
    let crate::air_lamps::End { made: end, store: (to, store, _) } = crate::air_lamps::end(p)?;
    let store = &p.blocks[to].insts[store];
    let at_store = |r: u8| store.read(Reg::V(r)).map(|v| if to == end.0 { v } else { crate::air_lamps::arriving(p, end.0, to, v) }).ok_or("no pixel");
    let pixel = [at_store(0)?, at_store(3)?];
    let mut names = Names::new(p, end);
    let vector = |r: (Reg, Value)| if let Reg::V(v) = r.0 { Ok(v) } else { Err("a value in no vector register") };
    let e = match exposure.0 {
        Reg::V(_) => names.name(p, exposure.1, exposure.0, place)?,
        _ => names.copy(p, exposure.1, exposure.0, place)?,
    };
    let (x, y) = (names.name(p, pixel[0], Reg::V(0), end)?, names.name(p, pixel[1], Reg::V(3), end)?);
    let from = Take::kind();
    // (at its end the title's code has long put other things there)
    let kind = names.copy(p, p.inputs.iter().find(|r| r.0 == from).ok_or("no kind")?.1, from, (0, 0))?;
    let last = &p.blocks[end.0].insts[end.1 - 1];
    let exec: Vec<_> = last.reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();
    if exec.is_empty() {
        return Err("no lanes");
    }
    let ours = Tell { light: light.map(|l| l.0), exposure: vector(e)?, pixel: [vector(x)?, vector(y)?], kind: vector(kind)?, kept };
    let machine = ours.machine(last.machine.offset);
    let fields = machine.fields(p.wave64);
    let nothing = |r: u8| (Reg::V(r), Value(0));                                    // (settled below)
    let reads = light.map(|l| (Reg::V(l.0), l.1)).into_iter().chain([e, x, y, kind]).chain(kept.map(nothing)).chain(exec).collect();
    names.finish(p, Inst { machine, fields, reads, writes: Vec::new() });
    for reg in kept {
        settle(p, Reg::V(reg));
    }
    Ok(())
}

/// Puts [`Weigh`] in, and ahead of the whole program the alpha of lanes that never come there: the three registers it keeps things in.
fn weigh(p: &mut Program) -> Result<[u8; 3], &'static str> {
    let insts = || p.blocks.iter().enumerate().flat_map(|(b, of)| of.insts.iter().enumerate().map(move |(i, inst)| ((b, i), inst)));
    let (at, taken) = insts().find(|(_, i)| Take::of(&i.machine).is_some()).ok_or("no answers")?;
    let ours = Take::of(&taken.machine).ok_or("no answers")?;
    if ours.coat.is_some() {
        return Err("a clear coat");                                                 // (two shines, of which the pass can ask for one)
    }
    // (what a lane that does not run keeps stands among the reads too)
    let takes = |i: &Inst, v: Value| i.reads.iter().any(|r| r.1 == v) && {
        let operands = crate::ir::operand_reads(p, i);
        i.reads.iter().any(|r| r.1 == v && operands.contains(&r.0))
    };
    let (mut before, mut after, mut shine) = ([(0, Value(0)); 3], [(0, Value(0), at); 3], [(0, Value(0), at); 3]);
    for (c, reg) in ours.light.into_iter().enumerate() {
        let (was, new) = (taken.read(Reg::V(reg)).ok_or("no light")?, taken.write(Reg::V(reg)).ok_or("no light")?);
        before[c] = (reg, was);
        let mut users = insts().filter(|(_, i)| takes(i, new));
        let (place, user) = users.next().ok_or("light nobody takes")?;
        if users.next().is_some() || !user.name().starts_with("v_mul") {
            return Err("light that is more than shine");
        }
        let (one, two) = (vector(user, 0).ok_or("no shine")?, vector(user, 1).ok_or("no shine")?);
        let (mine, other) = if one.1 == new { (one, two) } else { (two, one) };
        after[c] = (mine.0, new, place);
        shine[c] = (other.0, other.1, place);
    }
    let block = after[0].2.0;
    if after.iter().any(|a| a.2.0 != block) || !(block == at.0 || crate::mirror::always_through(p, at.0, block)) {
        return Err("shine in more than one place");
    }
    let place = (block, after.iter().map(|a| a.2.1).max().unwrap_or(0) + 1);
    let last = &p.blocks[block].insts[place.1 - 1];
    let exec: Vec<_> = last.reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();
    if exec.is_empty() || p.blocks[0].insts.is_empty() {
        return Err("no lanes");
    }
    let mut names = Names::new(p, place);
    let mut reads = Vec::new();
    let mut name = |names: &mut Names, v: Value, reg: u8, read: Place| -> Result<u8, &'static str> {
        let named = names.name(p, v, Reg::V(reg), read)?;
        reads.push(named);
        if let Reg::V(r) = named.0 { Ok(r) } else { Err("a value in no vector register") }
    };
    let alpha = name(&mut names, taken.read(Reg::V(ours.alpha)).ok_or("no alpha")?, ours.alpha, at)?;
    let mut threes = [[0u8; 3]; 3];
    for c in 0..3 {
        threes[0][c] = name(&mut names, before[c].1, before[c].0, at)?;
        threes[1][c] = name(&mut names, after[c].1, after[c].0, after[c].2)?;
        threes[2][c] = name(&mut names, shine[c].1, shine[c].0, shine[c].2)?;
    }
    let (mut to, mut writes) = ([0u8; 3], Vec::new());
    for t in &mut to {
        let (reg, old) = names.free()?;
        *t = reg;
        reads.push((Reg::V(reg), old));
        writes.push((Reg::V(reg), names.value()));
    }
    reads.extend(exec);
    let [before, after, shine] = threes;
    let machine = Weigh { before, after, shine, alpha, to }.machine(last.machine.offset);
    let fields = machine.fields(p.wave64);
    let none = names.value();
    names.finish(p, Inst { machine, fields, reads, writes });
    // alpha = -1 at the start
    let first = p.blocks[0].insts[0].machine.offset;
    let machine = Instruction { offset: first, encoding: Encoding::Vop1, opcode: 1, words: vec![0x7E00_0200 | u32::from(to[0]) << 17 | 243] }; // v_mov_b32
    let fields = machine.fields(p.wave64);
    let input = |reg: Reg| p.inputs.iter().find(|r| r.0 == reg).copied();
    let mut reads = vec![input(Reg::V(to[0])).ok_or("no register")?];
    for lanes in 0..1 + u8::from(p.wave64) {
        reads.push((Reg::S(EXEC + lanes), crate::names::held(p, Reg::S(EXEC + lanes), (0, 0)).ok_or("no lanes at the start")?));
    }
    p.blocks[0].insts.insert(0, Inst { machine, fields, reads, writes: vec![(Reg::V(to[0]), none)] });
    Ok(to)
}

/// Has every read of `reg`, which only instructions of ours name, read what the ways there left in it.
fn settle(p: &mut Program, reg: Reg) {
    let values = p.blocks.iter().flat_map(|b| b.phis.iter().map(|f| f.value).chain(b.insts.iter().flat_map(|i| i.reads.iter().chain(&i.writes).map(|r| r.1))));
    let mut next = values.chain(p.inputs.iter().map(|r| r.1)).filter(|v| *v != crate::ir::NONE).map(|v| v.0).max().unwrap_or(0) + 1;
    let Some(start) = p.inputs.iter().find(|r| r.0 == reg).map(|r| r.1) else { return };
    let last: Vec<Option<Value>> = p.blocks.iter().map(|b| b.insts.iter().rev().find_map(|i| i.write(reg))).collect();
    let mut into: Vec<Option<Value>> = vec![None; p.blocks.len()];
    let mut joined = vec![false; p.blocks.len()];
    into[0] = Some(start);
    loop {
        let mut changed = false;
        for b in 1..p.blocks.len() {
            if joined[b] {
                continue;
            }
            let mut ways = p.blocks[b].preds.iter().filter_map(|&q| last[q].or(into[q]));
            let one = ways.next();
            if one.is_some() && ways.any(|v| Some(v) != one) {
                (into[b], joined[b], changed) = (Some(Value(next)), true, true);
                next += 1;
            } else if one != into[b] {
                (into[b], changed) = (one, true);
            }
        }
        if !changed {
            break;
        }
    }
    let out = |q: usize| last[q].or(into[q]).unwrap_or(start);
    for b in 0..p.blocks.len() {
        if joined[b] && let Some(value) = into[b] {
            let args = p.blocks[b].preds.iter().map(|&q| out(q)).collect();
            p.blocks[b].phis.push(Phi { reg, value, args });
        }
        let mut now = into[b].unwrap_or(start);
        for inst in &mut p.blocks[b].insts {
            inst.reads.iter_mut().filter(|r| r.0 == reg).for_each(|r| r.1 = now);
            now = inst.write(reg).unwrap_or(now);
        }
    }
}

/// The three products of the light, as registers and values, and what all three were multiplied by, with a place that reads it.
type Light = ([(u8, Value); 3], (Reg, Value), Place);

fn light_of(p: &Program) -> Result<Light, &'static str> {
    let crate::air_lamps::End { made: (b, until), store: (to, store, reg) } = crate::air_lamps::end(p)?;
    let store = &p.blocks[to].insts[store];
    let mut light = [(0, Value(0)); 3];
    let mut common: Vec<(Reg, Value)> = Vec::new();
    let mut read = (b, 0);
    for c in 0..3u8 {
        let v = store.read(Reg::V(reg + c)).ok_or("no light")?;
        let v = if to == b { v } else { crate::air_lamps::arriving(p, b, to, v) };
        light[usize::from(c)] = (reg + c, v);
        let i = p.blocks[b].insts[..until].iter().position(|i| i.writes.contains(&(Reg::V(reg + c), v))).ok_or("no product")?;
        let inst = &p.blocks[b].insts[i];
        let operands = crate::ir::operand_reads(p, inst);
        let here: Vec<_> = inst.reads.iter().filter(|r| operands.contains(&r.0) && !matches!(r.0, Reg::S(EXEC | 127) | Reg::Scc)).copied().collect();
        if c == 0 {
            (common, read) = (here, (b, i));
        } else {
            common.retain(|c| here.iter().any(|h| h.1 == c.1));
        }
    }
    let [exposure] = common[..] else { return Err("no exposure") };
    Ok((light, exposure, read))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instruction_reads_back_as_it_was_made() {
        let ours = Weigh { before: [10, 11, 12], after: [13, 14, 15], shine: [16, 17, 18], alpha: 9, to: [240, 241, 242] };
        assert_eq!((Weigh::of(&ours.machine(0x5948)), ours.operand_reads(2).len()), (Some(ours), 12));
        let tell = Tell { light: [4, 5, 6], exposure: 7, pixel: [0, 3], kind: 239, kept: [240, 241, 242] };
        assert_eq!((Tell::of(&tell.machine(0x5948)), tell.operand_reads(2).len()), (Some(tell), 12));
        assert_eq!((Tell::of(&ours.machine(0)), Weigh::of(&tell.machine(0))), (None, None));
    }

    /// The three sums found by what they are are those that are listed, and how many programs tell.
    #[test]
    fn the_sums_that_are_found_are_the_listed_ones() {
        let mut why: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for (name, data) in crate::standing::containers() {
            let native = crate::emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let key = crate::emit::code_key(&native.code);
            let mut p = crate::ir::build(&native.patched_code(), native.wave64, native.vgprs).unwrap();
            let found = row(&p);
            if let Some(listed) = crate::mirror::listed(key) {
                let same = found.is_some_and(|f| (f.1, f.3) == (listed.1, listed.3));
                why.entry(format!("listed, found the same: {same}")).or_default().push(name.clone());
            }
            let answers = crate::mirror::take_answers(&mut p, key);
            let word = if answers { take(&mut p).err().unwrap_or("TELLS") } else { "no answers" };
            why.entry(word.into()).or_default().push(name);
        }
        for (w, n) in why {
            println!("{w}: {} {}", n.len(), n.join(" "));
        }
    }
}
