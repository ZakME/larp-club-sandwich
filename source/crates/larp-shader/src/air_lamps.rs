//! The lamps' glow in the air between a mirror and what it shows.
//!
//! In the street a march of the title's own (`CS_GatherRaymarchedLocalLights`) lays the light that lamps leave in the air over
//! the picture. The programs that light what a reflection shows have the haze of sky and sun and none of it. The third program
//! of the reflections' sun ray pass (`shaders/replace/air_lamps.hlsli`) works it out for the way from the mirror on, for hits and
//! misses, and leaves it in pictures behind the answers ([`crate::mirror`]), in the unit these programs store.
//!
//! Every hit program with the haze ([`crate::haze_path`]) ends with one store of its light times the exposure, and so does
//! `CS_RayMiss`. Right behind those products comes one instruction of ours: `light += glow`, where the pixel has one. The answers' fourth head,
//! which is nobody's, has in its first word where the pictures begin, or 0. While the host's switch is off that is 0 and what is
//! stored stays, bit for bit.

use crate::gfx10::{Encoding, Fields, Instruction, Operand};
use crate::ir::{Inst, Program, Reg, Value};
use crate::names::Names;

const VNOP: u32 = 0x7E00_0000;
const MARK: u32 = 0x4149_524C;
const EXEC: u8 = 126;
/// `CS_RayMiss` (06bb6e728c7c99bf), by the key of its code. Its kind of reflection comes in s6, 0 to 2; the hit programs' in s7, 4 to 6.
const MISS: u64 = 0x4567_2417_1404_4eb8;
/// The byte of the answers with the pictures' place.
pub(crate) const PLACE: u32 = 48;

/// The instruction of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AirLamps {
    /// Red, green, blue: read and written.
    pub light: [u8; 3],
    pub pixel: [u8; 2],
    /// The vector register with the kind of reflection, kept from the program's start ([`crate::names`]).
    pub kind: u8,
    pub miss: bool,
}

impl AirLamps {
    pub(crate) fn of(inst: &Instruction) -> Option<AirLamps> {
        let &[VNOP, MARK, light, pixel] = inst.words.as_slice() else { return None };
        let ([r, g, b, _], [x, y, miss, kind]) = (light.to_le_bytes(), pixel.to_le_bytes());
        Some(AirLamps { light: [r, g, b], pixel: [x, y], kind, miss: miss != 0 })
    }

    fn machine(self, offset: usize) -> Instruction {
        let ([r, g, b], [x, y]) = (self.light, self.pixel);
        let words = vec![VNOP, MARK, u32::from_le_bytes([r, g, b, 0]), u32::from_le_bytes([x, y, u8::from(self.miss), self.kind])];
        Instruction { offset, encoding: Encoding::Vop1, opcode: 0, words }
    }

    /// Where the kind of reflection is, and the number of the first.
    pub(crate) fn kind(self) -> (Reg, u32) {
        (Reg::V(self.kind), if self.miss { 0 } else { 4 })
    }

    /// The registers it reads ([`crate::ir::operand_reads`]).
    pub(crate) fn operand_reads(self, lanes: u8) -> Vec<Reg> {
        let vector = self.light.into_iter().chain(self.pixel).map(Reg::V);
        vector.chain([self.kind().0]).chain((0..lanes).map(|i| Reg::S(EXEC + i))).collect()
    }
}

/// Where the light is ready to be stored.
pub(crate) struct End {
    /// The block with its three products, and the place right after the last.
    pub made: (usize, usize),
    /// The block with the store, the store in it, and its data's first register.
    pub store: (usize, usize, u8),
}

/// The store of the light: its data's three colours are products. In about half of the programs those stand in the store's own block, and
/// another store has the black of a reflection the program does not light. In the rest both ways meet ahead of one store; the products are then
/// on one of them, and nothing is added on the other.
pub(crate) fn end(p: &Program) -> Result<End, &'static str> {
    let mut found = Vec::new();
    for (b, block) in p.blocks.iter().enumerate() {
        for (i, inst) in block.insts.iter().enumerate() {
            let Fields::Image { data: Operand::Vector { reg, .. }, dmask: 15, .. } = inst.fields else { continue };
            if inst.name() != "image_store" || inst.read(Reg::V(0)).is_none() || inst.read(Reg::V(3)).is_none() {
                continue;
            }
            let Ok(reg @ 0..=252) = u8::try_from(reg) else { continue };
            for of in std::iter::once(b).chain(block.preds.iter().copied().filter(|of| *of != b)) {
                let until = if of == b { i } else { p.blocks[of].insts.len() };
                let product = |c: u8| {
                    let v = arriving(p, of, b, inst.read(Reg::V(reg + c))?);
                    let at = p.blocks[of].insts[..until].iter().position(|m| m.writes.contains(&(Reg::V(reg + c), v)))?;
                    p.blocks[of].insts[at].name().starts_with("v_mul").then_some(at)
                };
                if let (Some(x), Some(y), Some(z)) = (product(0), product(1), product(2)) {
                    found.push(End { made: (of, x.max(y).max(z) + 1), store: (b, i, reg) });
                }
            }
        }
    }
    if found.len() > 1 {
        return Err("two stores of the light");
    }
    found.pop().ok_or("no store of the light")
}

/// What `v`, as block `to` has it, is at the end of block `from`: the same, or what a join there takes from that way.
pub(crate) fn arriving(p: &Program, from: usize, to: usize, v: Value) -> Value {
    let to = &p.blocks[to];
    let join = to.phis.iter().find(|f| f.value == v);
    join.and_then(|f| to.preds.iter().position(|b| *b == from).and_then(|n| f.args.get(n))).copied().unwrap_or(v)
}

/// Puts the instruction behind the light's products in program `p`, if it is one of those; `code`: its code, as the title's rules leave it,
/// `key` the key of the title's. The word says why not.
pub fn take(p: &mut Program, code: &[u8], key: u64) -> Result<(), &'static str> {
    let miss = key == MISS;
    if !miss && !crate::haze_path::knows(code) {
        return Err("no haze of ours");
    }
    let End { made, store: (to, store, reg) } = end(p)?;
    let block = made.0;
    let (own, store) = (block == to, &p.blocks[to].insts[store]);
    let light = [reg, reg + 1, reg + 2];
    if reg <= 3 {
        return Err("the light where the pixel is");
    }
    let value = |r: u8| store.read(Reg::V(r)).map(|v| if own { v } else { arriving(p, block, to, v) }).ok_or("a store that reads nothing");
    let was = [value(light[0])?, value(light[1])?, value(light[2])?];
    let pixel = [value(0)?, value(3)?];
    // At its end the title's code has long put other things where the kind of reflection was.
    let mut names = Names::new(p, made);
    let from = if miss { Reg::S(6) } else { crate::mirror::Take::kind() };
    let was_kind = p.inputs.iter().find(|r| r.0 == from).ok_or("no kind")?.1;
    let kept = names.copy(p, was_kind, from, (0, 0))?;
    let (x, y) = (names.name(p, pixel[0], Reg::V(0), made)?, names.name(p, pixel[1], Reg::V(3), made)?);
    let new = [names.value(), names.value(), names.value()];
    let [Reg::V(at_x), Reg::V(at_y), Reg::V(kind)] = [x.0, y.0, kept.0] else { return Err("no pixel") };
    let ours = AirLamps { light, pixel: [at_x, at_y], kind, miss };
    let i = made.1;
    let last = &p.blocks[block].insts[i - 1];
    let exec: Vec<_> = last.reads.iter().filter(|r| matches!(r.0, Reg::S(EXEC | 127))).copied().collect();
    if exec.is_empty() {
        return Err("no lanes");
    }
    let machine = ours.machine(last.machine.offset);
    let reads = light.into_iter().zip(was).map(|(r, v)| (Reg::V(r), v)).chain([x, y, kept]).chain(exec).collect();
    let writes = light.into_iter().zip(new).map(|(r, v)| (Reg::V(r), v)).collect();
    let fields = machine.fields(p.wave64);
    // From here on the light is the new one.
    let renamed = |v: &mut Value| {
        if let Some(c) = was.iter().position(|w| w == v) {
            *v = new[c];
        }
    };
    for (b, of) in p.blocks.iter_mut().enumerate() {
        of.phis.iter_mut().flat_map(|f| &mut f.args).for_each(renamed);
        for (_, inst) in of.insts.iter_mut().enumerate().filter(|&(n, _)| b != block || n >= i) {
            inst.reads.iter_mut().for_each(|r| renamed(&mut r.1));
        }
    }
    names.finish(p, Inst { machine, fields, reads, writes });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instruction_reads_back_as_it_was_made() {
        for miss in [false, true] {
            let ours = AirLamps { light: [4, 5, 6], pixel: [0, 3], kind: 239, miss };
            assert_eq!(AirLamps::of(&ours.machine(0x5948)), Some(ours));
            assert_eq!(ours.kind(), (Reg::V(239), if miss { 0 } else { 4 }));
            assert_eq!(ours.operand_reads(2).len(), 8);
        }
        let other = Instruction { offset: 0, encoding: Encoding::Vop1, opcode: 0, words: vec![VNOP, 0x4152_4E44, 0, 0] };
        assert_eq!(AirLamps::of(&other), None);
    }
}
