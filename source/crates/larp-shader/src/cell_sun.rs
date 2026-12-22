//! The sun on a cell of the irradiance cache as a share, where the title's programs only ask
//! whether there is any.
//!
//! The irradiance cache is a grid around the camera. `CS_IrradianceCache_ShadowTrace` writes one
//! number a cell: 0.5 where the sun reaches it, 0 where it does not, 1 for a cell it did not
//! look at. Whatever a ray hits (reflections, bounced light) that has no sun shadow ray of its
//! own takes one of the cells around it and its number, and every program does that the same way:
//!
//! ```text
//! buffer_load_format_x vP, vI, ...      the cell's probe
//! buffer_load_format_x vR, vI, ...      its sun
//! v_lshrrev_b32 _, 29, vP               (or v_bfe_u32 _, vP, 29, 1: a flag of the probe's)
//! v_cmp_gt_f32 sA, 1.0, vR              was looked at
//! v_cmp_lt_f32 sB, 0, vR                has sun
//! v_cndmask_b32 vX, 0, 1.0, sB          the light it gets: none, or all of it
//! ```
//!
//! The layer's writer (`shaders/replace/cell_sun.hlsli`) looks at the sun from many points of a
//! cell and stores the part of them that sees it, from 0 to 0.5. Read as above, one leaf out of
//! the way of one of them would light the whole cell. So here the select becomes
//! `v_add_f32 vX, vR, vR clamp`: twice the number, 1 at most. For the title's own three numbers
//! that is what the select gives, so a program reads right with either writer.
//!
//! It is done on the SSA form: in the loops that look for a cell the compiler uses vR again
//! before the select, which then still reads the value the cell had.

use crate::gfx10::{Encoding, Fields, Instruction, Operand, Valu};
use crate::ir::{Inst, Program, Reg, Value};

const ZERO: Operand = Operand::Const(128);
const ONE: Operand = Operand::Const(242);
/// The inline constants 1 and 29.
const BIT_1: Operand = Operand::Const(129);
const BIT_29: Operand = Operand::Const(157);

/// A vector instruction's operands, if none of them is changed on the way in or out.
fn plain(inst: &Inst) -> Option<(&Valu, &[Operand])> {
    let Fields::Valu(v) = &inst.fields else { return None };
    let changed = v.abs != 0
        || v.neg != 0
        || v.opsel != 0
        || v.clamp
        || v.omod != 0
        || v.sdwa.is_some()
        || v.dpp.is_some();
    (!changed).then_some((v, v.src.as_slice()))
}

fn vector(inst: &Inst, op: &Operand) -> Option<(u8, Value)> {
    match *op {
        Operand::Vector { reg, dwords: 1 } => Some((reg, inst.read(Reg::V(reg))?)),
        _ => None,
    }
}

/// The values of a lane mask: one, or two with waves of 64.
fn mask_values(op: &Operand, regs: &[(Reg, Value)]) -> Option<Vec<Value>> {
    let Operand::Scalar { code, dwords } = *op else { return None };
    (0..dwords)
        .map(|i| regs.iter().find(|r| r.0 == Reg::S(code + i)).map(|r| r.1))
        .collect()
}

/// Has the programs' reads of a cell's sun take it as a share (see the module); returns how
/// many selects it replaced.
pub fn take_shares(p: &mut Program) -> usize {
    // (index, loaded), values with their bit 29 read, values compared with 1, and
    // (value compared with 0, its register, the mask)
    let mut loads = Vec::new();
    let mut flags = Vec::new();
    let mut looked_at = Vec::new();
    let mut lit = Vec::new();
    for inst in p.blocks.iter().flat_map(|b| &b.insts) {
        match inst.name() {
            "buffer_load_format_x" => {
                if let Fields::Buffer { data: Some(data), addr, idxen: true, .. } = &inst.fields
                    && let (Operand::Vector { reg: to, .. }, Operand::Vector { reg: at, .. }) = (*data, *addr)
                    && let (Some(index), Some(loaded)) = (inst.read(Reg::V(at)), inst.write(Reg::V(to)))
                {
                    loads.push((index, loaded));
                }
            }
            "v_lshrrev_b32" => {
                if let Some((_, [BIT_29, from])) = plain(inst)
                    && let Some((_, v)) = vector(inst, from)
                {
                    flags.push(v);
                }
            }
            "v_bfe_u32" => {
                if let Some((_, [from, BIT_29, BIT_1])) = plain(inst)
                    && let Some((_, v)) = vector(inst, from)
                {
                    flags.push(v);
                }
            }
            "v_cmp_gt_f32" => {
                if let Some((_, [ONE, from])) = plain(inst)
                    && let Some((_, v)) = vector(inst, from)
                {
                    looked_at.push(v);
                }
            }
            "v_cmp_lt_f32" => {
                if let Some((valu, [ZERO, from])) = plain(inst)
                    && let Some((reg, v)) = vector(inst, from)
                    && let Some(mask) = valu.dst.as_ref().and_then(|d| mask_values(d, &inst.writes))
                {
                    lit.push((v, reg, mask));
                }
            }
            _ => {}
        }
    }
    lit.retain(|(sun, ..)| {
        looked_at.contains(sun)
            && loads.iter().any(|&(index, loaded)| {
                loaded == *sun
                    && loads
                        .iter()
                        .any(|&(i, probe)| i == index && probe != *sun && flags.contains(&probe))
            })
    });
    if lit.is_empty() {
        return 0;
    }

    let mut replaced = 0;
    for inst in p.blocks.iter_mut().flat_map(|b| &mut b.insts) {
        if inst.name() != "v_cndmask_b32" {
            continue;
        }
        let Some((valu, [ZERO, ONE, by])) = plain(inst) else { continue };
        let (Some(Operand::Vector { reg: to, .. }), Some(mask)) = (valu.dst, mask_values(by, &inst.reads)) else {
            continue;
        };
        let Some(&(sun, reg, _)) = lit.iter().find(|l| l.2 == mask) else { continue };
        let by = |reg: Reg| matches!((reg, by), (Reg::S(s), Operand::Scalar { code, dwords }) if (*code..code + dwords).contains(&s));
        *inst = twice(inst, to, reg, sun, by);
        replaced += 1;
    }
    replaced
}

/// `v_add_f32 to, from, from clamp` in the place of `inst`, which writes `to`; `sun` is the
/// value to read, which `from` held once, and `by` tells the registers of the select's mask.
fn twice(inst: &Inst, to: u8, from: u8, sun: Value, by: impl Fn(Reg) -> bool) -> Inst {
    // Lanes out of EXEC keep what `to` holds, which every write of a VGPR reads.
    let kept = inst.read(Reg::V(to));
    // An instruction's reads go by register: `to` may be the register `sun` was in, and hold
    // another value by now. Any other name does for `sun` then.
    let from = if from == to && kept != Some(sun) { if to == 0 { 1 } else { to - 1 } } else { from };
    let machine = Instruction {
        offset: inst.machine.offset,
        encoding: Encoding::Vop3,
        opcode: 0x103,
        words: vec![
            0xd503_8000 | u32::from(to),
            (0x100 + u32::from(from)) | (0x100 + u32::from(from)) << 9,
        ],
    };
    let mut reads = vec![(Reg::V(from), sun)];
    reads.extend(inst.reads.iter().filter(|&&(reg, _)| !by(reg) && reg != Reg::V(from)));
    Inst { fields: machine.fields(false), machine, reads, writes: inst.writes.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: u32 = 0xbf81_0000;
    const PROBE: u8 = 1;
    const SUN: u8 = 2;

    fn load(to: u8, index: u8) -> [u32; 2] {
        [0xe000_2000, 0x8000_0000 | u32::from(to) << 8 | u32::from(index)]
    }
    fn shift(by: u32, from: u8) -> [u32; 1] {
        [0x16 << 25 | 5 << 17 | u32::from(from) << 9 | (128 + by)]
    }
    fn compare(op: u32, to: u32, with: u32, from: u8) -> [u32; 2] {
        [0xd400_0000 | op << 16 | to, with | (0x100 + u32::from(from)) << 9]
    }
    fn select(to: u8, by: u32) -> [u32; 2] {
        [0xd501_0000 | u32::from(to), 128 | 242 << 9 | by << 18]
    }
    fn double(to: u8, from: u8) -> [u32; 2] {
        let from = 0x100 + u32::from(from);
        [0xd503_8000 | u32::from(to), from | from << 9]
    }
    /// `v_mov_b32 to, 0`
    fn clear(to: u8) -> [u32; 1] {
        [0x7e00_0280 | u32::from(to) << 17]
    }

    fn build(parts: &[&[u32]], wave64: bool) -> Program {
        let code: Vec<u8> = parts
            .iter()
            .flat_map(|p| p.iter())
            .chain([&END])
            .flat_map(|w| w.to_le_bytes())
            .collect();
        crate::ir::build(&code, wave64, 16).expect("ir::build")
    }

    /// The read as the title's programs have it, with `last` after the compares.
    fn read(wave64: bool, by: u32, last: &[&[u32]]) -> Program {
        let mut parts: Vec<&[u32]> = Vec::new();
        let (a, b, c) = (load(PROBE, 0), load(SUN, 0), shift(by, PROBE));
        let (d, e) = (compare(4, 10, 242, SUN), compare(1, 12, 128, SUN));
        parts.extend([&a[..], &b, &c, &d, &e]);
        parts.extend(last);
        build(&parts, wave64)
    }

    #[test]
    fn the_select_becomes_twice_the_number() {
        for wave64 in [false, true] {
            for to in [4, SUN] {
                let mut p = read(wave64, 29, &[&select(to, 12)]);
                assert_eq!(take_shares(&mut p), 1);
                assert_eq!(p, read(wave64, 29, &[&double(to, SUN)]), "v{to}, wave64 {wave64}");
            }
        }
    }

    #[test]
    fn a_select_after_its_register_was_used_again_takes_the_old_number() {
        for (to, from) in [(4, SUN), (SUN, SUN - 1)] {
            let mut p = read(true, 29, &[&clear(SUN), &select(to, 12)]);
            let insts = &p.blocks[0].insts;
            let (sun, kept) = (insts[1].write(Reg::V(SUN)), insts.iter().rev().find_map(|i| i.write(Reg::V(SUN))));
            let wrote = insts.iter().find(|i| i.name() == "v_cndmask_b32").and_then(|i| i.write(Reg::V(to)));
            assert_eq!(take_shares(&mut p), 1);
            let add = p.blocks[0].insts.iter().find(|i| i.name() == "v_add_f32").unwrap();
            let of = |reg| Operand::Vector { reg, dwords: 1 };
            let Fields::Valu(v) = &add.fields else { panic!() };
            assert_eq!((v.dst, &v.src[..], v.clamp), (Some(of(to)), &[of(from), of(from)][..], true));
            assert_eq!((add.read(Reg::V(from)), add.write(Reg::V(to))), (sun, wrote));
            if to == SUN {
                // (the select itself is the last write: what it keeps is the 0 before it)
                assert_ne!(add.read(Reg::V(to)), sun);
                assert_ne!(add.read(Reg::V(to)), kept);
            }
        }
    }

    #[test]
    fn other_reads_are_left_alone() {
        // Another bit of the first number, another mask, a select of something else.
        for (by, last) in [(28, select(4, 12)), (29, select(4, 10)), (29, compare(4, 14, 242, 5))] {
            let mut p = read(false, by, &[&last]);
            let before = p.clone();
            assert_eq!(take_shares(&mut p), 0);
            assert_eq!(p, before);
        }
        // Two numbers at different places.
        let mut p = build(
            &[
                &load(PROBE, 0),
                &load(SUN, 3),
                &shift(29, PROBE),
                &compare(4, 10, 242, SUN),
                &compare(1, 12, 128, SUN),
                &select(4, 12),
            ],
            false,
        );
        assert_eq!(take_shares(&mut p), 0);
    }

    /// The select's result for the title's own numbers, and the add's.
    #[test]
    fn the_titles_own_numbers_give_the_same_light() {
        for sun in [0.0f32, 0.5, 1.0] {
            let select = if 0.0 < sun { 1.0 } else { 0.0 };
            assert_eq!((sun + sun).clamp(0.0, 1.0), select);
        }
    }
}
