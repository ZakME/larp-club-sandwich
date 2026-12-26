//! Walls for the lamps that light what the rays of the light around meet.
//!
//! The light around (irradiance cache) sends rays from its cells, and `CS_IrradianceCache_Shade` lights what they meet, lamp by lamp, each with
//! its shadow map. `CS_IrradianceCache_ShadeVerify` does it again for some that are stored, to see whether the light has changed. The title draws those maps for the lamps of the street's own picture alone; the rays' lamps only look up
//! what is there. A lamp that wants a map (it has a shadow's strength) and has none shone through every wall. Measured by a villa at 22:30: before
//! the street camera had looked at the place, nine tenths of the light in its cells came from such lamps, 2.4 times what stood there after a look.
//!
//! Here one ray goes from the hit to such a lamp, in the near world the cells' own rays were sent in (`larp-gpu`'s `cell_lamps.rs` binds it), by the
//! title's rule for these cells' sun: things of mask 0x40, every triangle whole. It ends 0.35 m before the lamp (its housing), and what it meets
//! first does not stop it if that stands within 2 m of the lamp and is met there, as for the reflections' own hits (`shaders/replace/lamp_walls.hlsli`).
//!
//! The title's code goes past the map at once where there is none. That way now runs over a block behind the program's end, which loads the strength
//! the map's way loads, has the instruction of ours in place of `v78 = 1`, and goes on where the map's way has its answer: so the strength counts as
//! often as for a map (twice). With 1 for an answer that gives 1, bit for bit what the title has; so it is with no world bound.
//!
//! Light that comes from behind a sheet (leaves, cloth) begins on the lamp's side of it, as in `lamp_walls.hlsli`: the title's maps let it through by
//! 0.075 m (0x7cf0), and a ray from the front would end on the sheet itself.

use crate::gfx10::{Encoding, Instruction};
use crate::ir::{Program, Reg};

const VNOP: u32 = 0x7E00_0000;
const MARK: u32 = 0x4C41_4D50;
const EXEC: u8 = 126;

/// One of the two programs that light what the cells' rays meet, by its length: where its code goes past the map, the block that way runs over
/// now, and the registers it has there.
struct Lit {
    len: usize,
    /// The way past the map, and where it goes now: the block at the end.
    past: usize,
    old: [u32; 4],
    /// Where the map's answer is ready.
    #[cfg_attr(not(test), allow(dead_code))]
    answer: usize,
    block: [u32; 8],
    /// v78 or v77: what of the lamp's light comes through.
    out: u8,
    /// The hit, from the camera; the way it looks; from it to the lamp; the way of the cell's ray, how far that went; the shadow's strength.
    reads: [u8; 14],
}

const NOP: u32 = 0xBF80_0000;
/// The block's instruction that ours replaces.
const OURS: usize = 24;

const LIT: [Lit; 2] = [
    // CS_IrradianceCache_Shade (the title's container a53a7977fe762268, FNV-1a 064741da2ef17966)
    Lit {
        len: 85824,
        past: 0x7CB0,
        old: [0xB012_0060, 0x7E9C_02F2, 0x8113_1250, 0xBF82_00C2],
        answer: 0x7F88,
        block: [
            0xB012_0060,                                                            // s18 = 0x60
            0x8113_1250,                                                            // s19 = s80 + s18: the lamp's word with the strength
            0xF420_048A, 0x2600_0000,                                               // s18 = it (s[20:23], the lamps' table, is loaded)
            0xBF8C_C07F,
            0x7E9E_2812,                                                            // v79 = its top byte
            0x7E9C_02F2,                                                            // v78 = 1: ours stands here
            0xBF82_CC0A,
        ],
        out: 78,
        reads: [33, 35, 34, 38, 37, 36, 70, 71, 69, 8, 9, 7, 15, 79],
    },
    // CS_IrradianceCache_ShadeVerify (5a51983c7d66607b, 5b95f6bb7c3faea3): lights stored hits once more and holds that against what Shade stored.
    // What differs goes back to be shaded anew. Without the same walls every hit with a lamp behind one would differ for ever.
    Lit {
        len: 84608,
        past: 0x7BC0,
        old: [0xB00C_0060, 0x7E9A_02F2, 0x8110_0C68, 0xBF82_00C2],
        answer: 0x7E98,
        block: [
            0xB00C_0060,                                                            // s12 = 0x60
            0x8110_0C68,                                                            // s16 = s104 + s12
            0xF420_030E, 0x2000_0000,                                               // s12 = the word (s[28:31], the lamps' table, is loaded)
            0xBF8C_C07F,
            0x7E9C_280C,                                                            // v78 = its top byte
            0x7E9A_02F2,                                                            // v77 = 1: ours
            0xBF82_CCFE,
        ],
        out: 77,
        reads: [35, 37, 36, 39, 40, 38, 72, 73, 71, 11, 10, 9, 17, 78],
    },
];

fn word(code: &[u8], at: usize) -> Option<u32> {
    code.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// `len`: of the code as stored; the block's jump is for a place right behind it.
pub(crate) fn patch(code: &mut Vec<u8>, len: usize) -> bool {
    let Some(lit) = LIT.iter().find(|l| l.len == len) else { return false };
    if code.len() != len || lit.old.iter().enumerate().any(|(i, &w)| word(code, lit.past + 4 * i) != Some(w)) {
        return false;
    }
    let there = 0xBF82_0000 | ((len - lit.past - 4) / 4) as u32;
    for (i, w) in [there, NOP, NOP, NOP].iter().enumerate() {
        code[lit.past + 4 * i..lit.past + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
    }
    code.extend(lit.block.iter().flat_map(|w| w.to_le_bytes()));
    true
}

/// The instruction of ours: writes [`CellLamp::out`], what of the lamp's light comes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CellLamp(usize);

impl CellLamp {
    pub(crate) fn out(self) -> Reg {
        Reg::V(LIT[self.0].out)
    }

    /// In the order of [`Lit::reads`].
    pub(crate) fn registers(self) -> impl Iterator<Item = Reg> {
        LIT[self.0].reads.into_iter().map(Reg::V)
    }

    pub(crate) fn of(inst: &Instruction) -> Option<CellLamp> {
        match inst.words.as_slice() {
            &[VNOP, MARK, which] if (which as usize) < LIT.len() => Some(CellLamp(which as usize)),
            _ => None,
        }
    }

    fn machine(self, offset: usize) -> Instruction {
        Instruction { offset, encoding: Encoding::Vop1, opcode: 0, words: vec![VNOP, MARK, self.0 as u32] }
    }

    /// The registers it reads ([`crate::ir::operand_reads`]).
    pub(crate) fn operand_reads(self, lanes: u8) -> Vec<Reg> {
        self.registers().chain((0..lanes).map(|i| Reg::S(EXEC + i))).collect()
    }
}

/// Puts the instruction in place of the block's `v78 = 1`. `len`: of the program's code as stored. The word says why not; then it stays 1.
pub(crate) fn take(p: &mut Program, len: usize) -> Result<(), &'static str> {
    let ours = CellLamp(LIT.iter().position(|l| l.len == len).ok_or("another program")?);
    let at = |b: &crate::ir::Block| b.insts.iter().position(|i| i.machine.offset == len + OURS && i.name() == "v_mov_b32");
    let (b, i) = p.blocks.iter().enumerate().find_map(|(b, of)| Some((b, at(of)?))).ok_or("no block of ours")?;
    let mut reads = Vec::new();
    for reg in ours.registers() {
        reads.push((reg, crate::names::held(p, reg, (b, i)).ok_or("a register that holds something else")?));
    }
    let wave64 = p.wave64;
    let inst = &mut p.blocks[b].insts[i];
    if inst.write(ours.out()).is_none() {
        return Err("no place for the answer");
    }
    inst.machine = ours.machine(len + OURS);
    inst.fields = inst.machine.fields(wave64);
    inst.reads.extend(reads);                                                       // (it keeps what it read: the lanes, and the answer for those that do not run)
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(w: u32, at: usize) -> usize {
        assert_eq!(w >> 16, 0xBF82);
        (at as i64 + 4 + 4 * i64::from(w as u16 as i16)) as usize
    }

    #[test]
    fn the_way_past_the_map_runs_over_the_block() {
        for l in &LIT {
            let mut code = vec![0; l.len];
            for (i, w) in l.old.iter().enumerate() {
                code[l.past + 4 * i..l.past + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
            }
            let mut other = code.clone();
            other[l.past] ^= 1;
            assert!(!patch(&mut other, l.len));
            assert!(patch(&mut code, l.len));
            assert_eq!(target(word(&code, l.past).unwrap(), l.past), l.len);
            assert_eq!(target(l.block[7], l.len + 28), l.answer);
            assert_eq!(word(&code, l.len + OURS), Some(l.old[1]));
            assert!(!patch(&mut code, l.len), "once");
        }
    }

    /// The title's programs, where `LARP_HIT_PROGRAMS` has them: ours is in them, in every form.
    #[test]
    fn the_programs_take_it() {
        for (name, data) in crate::standing::containers() {
            let c = crate::Container::parse(&data).unwrap();
            let Ok(native) = crate::emit::translated_program(&c) else { continue };
            let len = native.code.len();
            let Some(l) = LIT.iter().find(|l| l.len == len) else { continue };
            let mut p = crate::ir::build(&native.patched_code(), native.wave64, native.vgprs).unwrap();
            assert_eq!(take(&mut p, len), Ok(()), "{name}");
            let there = |p: &Program| p.blocks.iter().flat_map(|b| &b.insts).filter(|i| CellLamp::of(&i.machine).is_some()).count();
            assert_eq!(there(&crate::spill::build(&native).unwrap()), 1);
            println!("{name}: taken, answer in v{}", l.out);
        }
    }
}
