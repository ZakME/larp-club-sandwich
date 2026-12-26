//! Registers for what an instruction of ours reads.
//!
//! The passes that put instructions into a program ([`crate::mirror`], [`crate::near_ray`], [`crate::air_lamps`]) know what those read as
//! values. The program's other forms ([`crate::ir::without_early_outs`] and the like) take the registers and name all values anew. So a
//! value has to stand in the register the instruction names, there where it runs: either the title's own still has it, or a copy goes
//! into a register no instruction names, made where the title reads the value itself.

use crate::gfx10::{Encoding, Instruction};
use crate::ir::{Inst, Program, Reg, Value};

const EXEC: u8 = 126;

/// A block and an instruction in it: the place right ahead of that.
pub(crate) type Place = (usize, usize);

/// What `reg` holds at `at`, if that is one value whichever way led there.
pub(crate) fn held(p: &Program, reg: Reg, at: Place) -> Option<Value> {
    let (mut seen, mut next, mut found) = (vec![false; p.blocks.len()], vec![at], None);
    while let Some((b, i)) = next.pop() {
        let block = &p.blocks[b];
        let made = block.insts[..i].iter().rev().find_map(|i| i.write(reg)).or_else(|| block.phis.iter().find(|f| f.reg == reg).map(|f| f.value));
        let start = || p.inputs.iter().find(|r| r.0 == reg).map(|r| r.1);
        let here = match made {
            Some(v) => Some(v),
            None => {
                for &q in &block.preds {
                    if !std::mem::replace(&mut seen[q], true) {
                        next.push((q, p.blocks[q].insts.len()));
                    }
                }
                if b != 0 {
                    continue;
                }
                start()
            }
        };
        if here.is_none() || found.is_some_and(|f| Some(f) != here) {
            return None;
        }
        found = here;
    }
    found
}

/// The registers of one instruction of ours, and the copies it needs.
pub(crate) struct Names {
    /// Where the instruction goes.
    at: Place,
    named: [bool; 256],
    next: u32,
    copies: Vec<(Place, Inst)>,
    inputs: Vec<(Reg, Value)>,
}

impl Names {
    pub(crate) fn new(p: &Program, at: Place) -> Names {
        let mut named = [false; 256];
        let mut next = 0;
        let mut see = |reg: Reg, v: Value| {
            if let Reg::V(r) = reg {
                named[usize::from(r)] = true;
            }
            if v != crate::ir::NONE {
                next = next.max(v.0 + 1);
            }
        };
        p.inputs.iter().for_each(|r| see(r.0, r.1));
        for b in &p.blocks {
            b.phis.iter().for_each(|f| see(f.reg, f.value));
            b.insts.iter().flat_map(|i| i.reads.iter().chain(&i.writes)).for_each(|r| see(r.0, r.1));
        }
        Names { at, named, next, copies: Vec::new(), inputs: Vec::new() }
    }

    /// A value nothing else is.
    pub(crate) fn value(&mut self) -> Value {
        self.next += 1;
        Value(self.next - 1)
    }

    /// Where value `v` stands for the instruction, and what to read there. `from` is a register that holds it at `read`, the place of
    /// an instruction that reads it from there or the program's start: if it does not at the instruction's own place, it is copied at `read`.
    pub(crate) fn name(&mut self, p: &Program, v: Value, from: Reg, read: Place) -> Result<(Reg, Value), &'static str> {
        if held(p, from, self.at) == Some(v) {
            return Ok((from, v));
        }
        self.copy(p, v, from, read)
    }

    /// The same, always by a copy.
    pub(crate) fn copy(&mut self, p: &Program, v: Value, from: Reg, read: Place) -> Result<(Reg, Value), &'static str> {
        if held(p, from, read) != Some(v) {
            return Err("a value that is not where it is read");
        }
        let to = (0..=255u8).rev().find(|v| !self.named[usize::from(*v)]).ok_or("no free register")?;
        self.named[usize::from(to)] = true;
        let first = p.blocks[read.0].insts.get(read.1).ok_or("no instruction to copy at")?;
        let mut reads = vec![(from, v)];
        for lanes in 0..1 + u8::from(p.wave64) {
            let exec = Reg::S(EXEC + lanes);
            reads.push((exec, held(p, exec, read).ok_or("no lanes at a copy")?));
        }
        let (old, made) = (self.value(), self.value());
        reads.push((Reg::V(to), old));                                              // (what lanes that do not run keep: nothing)
        self.inputs.push((Reg::V(to), old));
        let of = match from {
            Reg::S(s) => u32::from(s),
            Reg::V(v) => 256 + u32::from(v),
            Reg::Scc => return Err("a copy of a condition"),
        };
        let machine = Instruction { offset: first.machine.offset, encoding: Encoding::Vop1, opcode: 1, words: vec![0x7E00_0200 | u32::from(to) << 17 | of] }; // v_mov_b32
        let fields = machine.fields(p.wave64);
        self.copies.push((read, Inst { machine, fields, reads, writes: vec![(Reg::V(to), made)] }));
        Ok((Reg::V(to), made))
    }

    /// A register no instruction names, for something ours writes, and what it holds till then: nothing.
    pub(crate) fn free(&mut self) -> Result<(u8, Value), &'static str> {
        let to = (0..=255u8).rev().find(|v| !self.named[usize::from(*v)]).ok_or("no free register")?;
        self.named[usize::from(to)] = true;
        let old = self.value();
        self.inputs.push((Reg::V(to), old));
        Ok((to, old))
    }

    /// Puts `inst`, the instruction the names are for, and the copies in.
    pub(crate) fn finish(mut self, p: &mut Program, inst: Inst) {
        self.copies.push((self.at, inst));
        // (in from the back, so that places stay what they are; at one place in the order made)
        self.copies.sort_by_key(|c| c.0);
        for ((b, i), inst) in self.copies.into_iter().rev() {
            p.blocks[b].insts.insert(i, inst);
        }
        p.inputs.extend(self.inputs);
    }
}

/// What the instructions of ours have in the byte for the kind of reflection: 0 for the title's own register of it, else a vector register.
pub(crate) fn kind_byte(reg: Reg) -> u8 {
    if let Reg::V(v) = reg { v } else { 0 }
}

/// The register that byte says.
pub(crate) fn kind_reg(byte: u8) -> Reg {
    if byte == 0 { crate::mirror::Take::kind() } else { Reg::V(byte) }
}
