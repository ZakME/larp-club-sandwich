//! The level of a hit's pictures as the street has it: from how the pictures lie on the triangle.
//!
//! In the street a pixel takes a picture's level from its neighbours: how far apart their places in
//! the picture are. A ray has none, so the title guesses (`CS_RaytracingResolve`, every material's
//! program for hits): `log2(2 * angle * t) + 7 - log2(|n.d|)`, which is right for a picture of 256
//! texels a metre, leaves out the way from the eye to the glass, and looks along the longer side of
//! what the pixel covers, where the street's sampler takes up to 16 samples along it and the level of the
//! shorter one. With the guess far walls went grey, and at level 0 signs and rooms were sharper than
//! the street's. All it takes for the real thing is there, though: the corners of the triangle.
//!
//! What the pixel covers. At the hit it is `w = angle * (|surface from the eye| + t) * cos(off)^1.5` wide (a flat mirror
//! only turns the way; `off` is how far the pixel is from the middle of the picture, whose pixels are all of one size on a flat screen and
//! so narrower to the sides: .7 of a level in the corners; the title's own formula leaves it out and has twice the angle), and on the
//! triangle an ellipse: `w` across, `w / cos` along the look. With the triangle's edges `e1`, `e2` in the world, `n = e1 x e2`, the ray `d`,
//! `a = (d.e1, d.e2)` and `G` the edges' products:
//!
//! ```text
//! c = G^-1 a                    the look's part along the triangle, as barycentrics; |T|^2 = a.c, det G = n.n
//! long  = c * w / |T| * sqrt(n.n) / |d.n|      (not 1 - |T|^2: at a grazing look that is the difference of two ones)
//! short = (-a2, a1) * w / (sqrt(n.n) * |T|)
//! ```
//!
//! What a picture's place does over it. The places come from the barycentrics in many ways (four sets, layers with their own
//! scale, a palette's row, a wall's dirt by its place in the world), so nothing is known by heart here:
//! the instructions that make a place are run twice more (`runs`), once with each barycentric [`STEP`]
//! further, and the place's difference is its slope. Conditions and what comes out of other
//! pictures stay the pixel's own. Each `image_sample_l` with the title's level then becomes an
//! `image_sample_d` with the two axes, and the host's sampler does what it does in the street, 16 samples and the
//! upscaler's bias with it.
//!
//! `angle` is the title's own constant (entry 0x320 of the module's table, +0x10), which `larp-hle`'s `rtultra::sharp` scales: 0 is
//! "finest", all axes 0 and so level 0. The title's formula itself gets 0 from here on, so that a
//! sample this cannot follow keeps the level it had with "finest".
//!
//! Only programs in [`PROGRAMS`]: the ones reflections shade with. The street's own screen probes have others.

mod leaf_quad;

use std::collections::{HashMap, HashSet};

use crate::gfx10::{self, Fields, Instruction, Operand, Valu};
use crate::ir::{self, Block, Inst, Phi, Program, Reg, Value};

const EXEC: u8 = 126;
/// The barycentrics' unit in a hit's words, 1 / 2047, and the title's 7.0.
const BARY: u32 = 0x3A00_1002;
const SEVEN: u32 = 0x40E0_0000;
/// How far the barycentrics are moved, 1/64. (Most is straight in them, a shift by the look is not quite; a much smaller
/// step would lose the difference in the place's last bits.)
const STEP: u32 = 0x3C80_0000;
/// Where the angle is in its buffer.
const ANGLE: i32 = 0x10;
/// Where `rtultra::sharp` leaves the title's own, whatever the row says; programs of signs may be patched to it.
const KEPT: i32 = 0x30;
/// The rows of the view that make a pixel's way: x, y, z.
const AXES: [i32; 3] = [0x10, 0x1c, 0x28];
/// Where a geometry's head has the order its packed axes lie in, with their scale right behind it.
const ORDER: i32 = 0x6c;
/// Places of instructions of ours: past any program's end.
const OURS: usize = 0x0100_0000;

/// What was done to a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Done {
    /// Samples with the street's level, and those that keep level 0.
    pub sites: usize,
    pub left: usize,
    /// Instructions added.
    pub added: usize,
    /// Of trees: the samples read again for the turn of the normal on a leaf (`leaf_quad`).
    pub leaf: Option<usize>,
}

/// Whether the code with key `key` ([`crate::emit::by_hash::code_key`]) is one of ours.
pub fn takes(key: u64) -> bool {
    PROGRAMS.binary_search(&key).is_ok()
}

/// Has the program with key `key` take the street's levels (see the module).
pub fn take_levels(p: &mut Program, key: u64) -> Option<Done> {
    if !takes(key) || p.wave64 {
        return None;
    }
    let clean = Box::new(p.clone());
    let done = put(p).ok();
    p.before = Some(clean);
    done
}

/// The same on another form of such a program, made of what it was before ([`Program::before`]).
pub(crate) fn again(mut p: Program) -> Program {
    let clean = Box::new(p.clone());
    // (as the first time, what cannot be followed keeps level 0)
    let _ = put(&mut p);
    p.before = Some(clean);
    p
}

/// Where a value is made: a block and its instruction, or a join at its start.
type Place = (usize, Option<usize>);

#[cfg_attr(test, derive(Clone))]
struct Known {
    made: HashMap<Value, Place>,
    idom: Vec<usize>,
    depth: Vec<usize>,
}

impl Known {
    fn of(p: &Program) -> Known {
        let mut made = HashMap::new();
        for (b, block) in p.blocks.iter().enumerate() {
            made.extend(block.phis.iter().map(|f| (f.value, (b, None))));
            for (i, inst) in block.insts.iter().enumerate() {
                made.extend(inst.writes.iter().map(|w| (w.1, (b, Some(i)))));
            }
        }
        let order = ir::reverse_postorder(&p.blocks);
        let mut index = vec![usize::MAX; p.blocks.len()];
        order.iter().enumerate().for_each(|(i, &b)| index[b] = i);
        let idom = ir::idoms(&p.blocks, &order, &index);
        let mut depth = vec![usize::MAX; p.blocks.len()];
        for &b in &order {
            depth[b] = if b == order[0] { 0 } else { depth[idom[b]] + 1 };
        }
        Known { made, idom, depth }
    }

    fn inst<'a>(&self, p: &'a Program, v: Value) -> Option<&'a Inst> {
        let &(b, i) = self.made.get(&v)?;
        p.blocks[b].insts.get(i?)
    }

    fn phi<'a>(&self, p: &'a Program, v: Value) -> Option<&'a Phi> {
        let &(b, i) = self.made.get(&v)?;
        if i.is_some() { None } else { p.blocks[b].phis.iter().find(|f| f.value == v) }
    }

    /// Whether what is made at `a` is there after instruction `at` on every way.
    fn before(&self, a: Place, at: Place) -> bool {
        if a.0 == at.0 {
            return a.1 <= at.1;
        }
        let mut b = at.0;
        if self.depth[b] == usize::MAX || self.depth[a.0] == usize::MAX {
            return false;
        }
        while self.depth[b] > self.depth[a.0] {
            b = self.idom[b];
        }
        b == a.0
    }

    /// (a value read on entry is there everywhere)
    fn there(&self, v: Value, at: Place) -> bool {
        self.made.get(&v).is_none_or(|&a| self.before(a, at))
    }

    /// Whether one of `ends` is made with `of`.
    fn comes_from(&self, p: &Program, ends: &[Value], of: Value) -> bool {
        let (mut seen, mut next) = (HashSet::new(), ends.to_vec());
        while let Some(v) = next.pop() {
            if v == of {
                return true;
            }
            if !seen.insert(v) {
                continue;
            }
            if let Some(f) = self.phi(p, v) {
                next.extend(&f.args);
            } else if let Some(inst) = self.inst(p, v).filter(|i| follows(i)) {
                next.extend(inst.reads.iter().filter(|r| matches!(r.0, Reg::V(_))).map(|r| r.1));
            }
        }
        false
    }

    /// Whether `v` is one of `of`, or a join of one with something else (what lanes without a hit hold).
    fn is(&self, p: &Program, v: Value, of: &[Value]) -> bool {
        let (mut seen, mut next) = (HashSet::new(), vec![v]);
        while let Some(v) = next.pop() {
            if of.contains(&v) {
                return true;
            }
            if seen.insert(v) && let Some(f) = self.phi(p, v) {
                next.extend(&f.args);
            }
        }
        false
    }
}

fn valu(inst: &Inst) -> Option<&Valu> {
    match &inst.fields {
        Fields::Valu(v) => Some(v),
        _ => None,
    }
}

/// Without changes of its operands or its result.
fn plain(v: &Valu) -> bool {
    v.abs == 0 && v.neg == 0 && v.opsel == 0 && !v.clamp && v.omod == 0 && v.sdwa.is_none() && v.dpp.is_none()
}

fn vgpr(inst: &Inst, op: &Operand) -> Option<Value> {
    match *op {
        Operand::Vector { reg, dwords: 1 } => inst.read(Reg::V(reg)),
        _ => None,
    }
}

fn written(inst: &Inst) -> Option<Value> {
    match inst.writes.as_slice() {
        &[(Reg::V(_), v)] => Some(v),
        _ => None,
    }
}

/// `a * b + c` of a plain instruction.
fn product_sum(inst: &Inst) -> Option<[Value; 3]> {
    let v = valu(inst).filter(|v| plain(v))?;
    match (inst.name(), v.src.as_slice()) {
        ("v_fmac_f32" | "v_mac_f32" | "v_fmac_legacy_f32" | "v_mac_legacy_f32", [a, b, ..]) => {
            let Some(Operand::Vector { reg, .. }) = v.dst else { return None };
            Some([vgpr(inst, a)?, vgpr(inst, b)?, inst.read(Reg::V(reg))?])
        }
        ("v_fma_f32" | "v_mad_f32" | "v_fma_legacy_f32" | "v_mad_legacy_f32", [a, b, c]) => Some([vgpr(inst, a)?, vgpr(inst, b)?, vgpr(inst, c)?]),
        _ => None,
    }
}

/// What the program has of the hit.
#[cfg_attr(test, derive(Clone))]
struct Hit {
    /// The barycentrics of the second and third corner, where they are unpacked.
    bary: [Value; 2],
    t: Value,
    ray: [Value; 3],
    /// The surface from the eye.
    from: [Value; 3],
    /// The view's buffer: the third of each of its three rows ([`AXES`]) is where the camera looks.
    view: [Value; 4],
    /// The hit's place in the world: every sum that makes one, with its axis.
    places: Vec<(Value, usize)>,
    /// The instance's rows.
    rows: [[Value; 3]; 3],
    /// The three corners' vertices, and the geometry's buffer.
    corner: [Value; 3],
    geometry: [Value; 4],
    /// The pointer to the module's table, and which of its entries has the angle (0x320 or 0x340).
    table: [Value; 2],
    sizes: i32,
    #[cfg(test)]
    vertices: Vec<(Value, usize)>,
}

fn literal(v: &Valu, bits: u32) -> bool {
    v.src.contains(&Operand::Literal(bits))
}

fn const_of(op: &Operand) -> Option<u32> {
    match *op {
        Operand::Literal(v) => Some(v),
        Operand::Const(c @ 128..=192) => Some(u32::from(c) - 128),
        _ => None,
    }
}

/// The title's angle: what its level (`sum`) is made with, 16 bytes into its buffer (alone, or with what is beside it).
fn angle(p: &Program, k: &Known, sum: Value) -> Option<Value> {
    let (mut seen, mut next) = (HashSet::new(), vec![sum]);
    while let Some(v) = next.pop() {
        if !seen.insert(v) || seen.len() > 40 {
            continue;
        }
        let Some(inst) = k.inst(p, v) else { continue };
        // (alone or in the middle of four: walls of two layers load from +8 on)
        if let Fields::Smem { offset, .. } = inst.fields
            && inst.name().starts_with("s_buffer_load_dword")
            && let Some(n) = inst.writes.iter().position(|w| w.1 == v)
        {
            return matches!(offset + 4 * n as i32, ANGLE | KEPT).then_some(v);
        }
        // (its factors only: the way's own making is long and has other sizes in it)
        if let Some(f) = valu(inst) {
            next.extend(f.src.iter().filter_map(|s| match *s {
                Operand::Vector { reg, dwords: 1 } => inst.read(Reg::V(reg)),
                Operand::Scalar { code, .. } => inst.read(Reg::S(code)),
                _ => None,
            }));
        }
    }
    None
}

fn hit(p: &Program, k: &Known, sum: Value) -> Result<Hit, &'static str> {
    let insts = || p.blocks.iter().flat_map(|b| &b.insts);
    // The unpacking: `BARY * float(word & 0x7ff)` and `BARY * float(word' >> 16 & 0x7ff)`; `word' & 0x7fff` is the way.
    let mut bary = [None; 2];
    let mut first = None;
    for inst in insts().filter(|i| i.name().starts_with("v_mul") && valu(i).is_some_and(|v| literal(v, BARY))) {
        let v = valu(inst).ok_or("a barycentric")?;
        let from = v.src.iter().find_map(|s| vgpr(inst, s)).and_then(|v| k.inst(p, v)).filter(|i| i.name() == "v_cvt_f32_u32");
        let cut = from.and_then(|c| vgpr(c, valu(c)?.src.first()?)).and_then(|v| k.inst(p, v)).ok_or("a barycentric's bits")?;
        let of = valu(cut).ok_or("a barycentric's bits")?;
        let word = of.src.iter().find_map(|s| vgpr(cut, s));
        let numbers: Vec<u32> = of.src.iter().filter_map(const_of).collect();
        let at = match (cut.name(), numbers.as_slice()) {
            ("v_and_b32", [0x7ff]) => 0,
            ("v_bfe_u32", [16, 11]) => {
                first = word;
                1
            }
            _ => return Err("other bits of a barycentric"),
        };
        if bary[at].replace(written(inst).ok_or("a barycentric's register")?).is_some() {
            return Err("a third barycentric");
        }
    }
    let [Some(b1), Some(b2)] = bary else { return Err("no barycentrics") };
    let word = first.ok_or("no hit word")?;
    let way = insts().filter(|i| i.name() == "v_cvt_f32_f16").find(|i| {
        let cut = valu(i).and_then(|v| vgpr(i, v.src.first()?)).and_then(|v| k.inst(p, v));
        cut.is_some_and(|c| {
            c.name() == "v_and_b32" && valu(c).is_some_and(|v| literal(v, 0x7fff) && v.src.iter().any(|s| vgpr(c, s) == Some(word)))
        })
    });
    let way = [way.and_then(written).ok_or("no way")?];

    // The hit's place: `surface + t * ray`, three sums. Which axis: the row of the view its first part is made with.
    let axis = |v: Value| -> Option<usize> {
        let (mut seen, mut next, mut found) = (HashSet::new(), vec![v], [false; 3]);
        while let Some(v) = next.pop() {
            if !seen.insert(v) || seen.len() > 200 {
                continue;
            }
            if let Some(f) = k.phi(p, v) {
                next.extend(&f.args);
            }
            let Some(inst) = k.inst(p, v) else { continue };
            match &inst.fields {
                Fields::Smem { offset, .. } => {
                    if let Some(a) = AXES.iter().position(|a| a == offset).filter(|_| inst.name() == "s_buffer_load_dwordx4") {
                        found[a] = true;
                    }
                }
                Fields::Buffer { offset, idxen: false, .. } if inst.name() == "buffer_load_dwordx3" => {
                    if let Some(a) = AXES.iter().position(|a| *a == i32::from(*offset)) {
                        found[a] = true;
                    }
                }
                Fields::Valu(_) => {
                    let takes = ir::operand_reads(p, inst);
                    next.extend(inst.reads.iter().filter(|r| r.0 != Reg::S(EXEC) && takes.contains(&r.0)).map(|r| r.1));
                }
                _ => {}
            }
        }
        match found {
            [true, false, false] => Some(0),
            [false, true, false] => Some(1),
            [false, false, true] => Some(2),
            _ => None,
        }
    };
    let (mut t, mut ray, mut from, mut places) = (None, [None; 3], [None; 3], Vec::new());
    for inst in insts() {
        let Some([a, b, c]) = product_sum(inst) else { continue };
        let (is, d) = if k.is(p, a, &way) { (a, b) } else if k.is(p, b, &way) { (b, a) } else { continue };
        let Some(at) = axis(c) else { continue };
        if ray[at].is_some_and(|r| r != d) {
            continue;
        }
        (t, ray[at], from[at]) = (Some(is), Some(d), from[at].or(Some(c)));
        places.push((written(inst).ok_or("a place's register")?, at));
    }
    let ([Some(x), Some(y), Some(z)], [Some(u), Some(v), Some(w)], Some(t)) = (ray, from, t) else { return Err("no place of the hit") };

    // The view's buffer: where the pixel's way to the surface has its first row from.
    let view = {
        let (mut seen, mut next, mut found) = (HashSet::new(), vec![u], None);
        while let Some(v) = next.pop() {
            if !seen.insert(v) || seen.len() > 200 {
                continue;
            }
            if let Some(f) = k.phi(p, v) {
                next.extend(&f.args);
            }
            let Some(inst) = k.inst(p, v) else { continue };
            let base = match &inst.fields {
                Fields::Smem { base: Operand::Scalar { code, .. }, offset, .. } if *offset == AXES[0] && inst.name() == "s_buffer_load_dwordx4" => *code,
                Fields::Buffer { rsrc: Operand::Scalar { code, .. }, offset, idxen: false, .. } if i32::from(*offset) == AXES[0] && inst.name() == "buffer_load_dwordx3" => *code,
                Fields::Valu(_) => {
                    let takes = ir::operand_reads(p, inst);
                    next.extend(inst.reads.iter().filter(|r| r.0 != Reg::S(EXEC) && takes.contains(&r.0)).map(|r| r.1));
                    continue;
                }
                _ => continue,
            };
            let all: Vec<Value> = (0..4).filter_map(|i| inst.read(Reg::S(base + i))).collect();
            let one: [Value; 4] = all.try_into().map_err(|_| "the view's buffer")?;
            if *found.get_or_insert(one) != one {
                return Err("two views");
            }
        }
        found.ok_or("no view")?
    };

    // The instance: three loads of three numbers (people's: four), 16 bytes apart, from one of two buffers.
    let mut rows = [[Value(0); 3]; 3];
    let mut index = None;
    for (row, offset) in rows.iter_mut().zip([0u16, 16, 32]) {
        let load = |i: &&Inst| {
            matches!(i.name(), "buffer_load_dwordx3" | "buffer_load_dwordx4") && matches!(&i.fields, Fields::Buffer { offset: o, idxen: true, offen: false, .. } if *o == offset)
        };
        let all: Vec<&Inst> = insts().filter(load).collect();
        let one = all.first().ok_or("no rows of the instance")?;
        let Fields::Buffer { addr: Operand::Vector { reg, .. }, .. } = one.fields else { return Err("a row's place") };
        let which = one.read(Reg::V(reg));
        if *index.get_or_insert(which) != which {
            return Err("rows of two instances");
        }
        for (c, slot) in row.iter_mut().enumerate() {
            // The last to hold it: a load for the other lanes, then a join.
            let mut v = one.writes.get(c).ok_or("a row's register")?.1;
            let mut seen = HashSet::new();
            while seen.insert(v) {
                let over = all.iter().filter(|i| i.reads.iter().any(|r| r.1 == v)).find_map(|i| i.writes.get(c));
                let join = p.blocks.iter().flat_map(|b| &b.phis).find(|f| f.args.contains(&v) && !seen.contains(&f.value));
                // (only joins right behind: a register used again later is another thing)
                let near = |f: &&Phi| f.args.iter().all(|a| *a == v || seen.contains(a) || all.iter().any(|i| i.reads.iter().chain(&i.writes).any(|r| r.1 == *a)));
                v = over.map(|w| w.1).filter(|w| !seen.contains(w)).or_else(|| join.filter(near).map(|f| f.value)).unwrap_or(v);
            }
            *slot = v;
        }
    }

    // The corners: a stream's `stride * vertex + first` three times, and which barycentric what is there is weighed with.
    let mut users: HashMap<Value, Vec<Value>> = HashMap::new();
    for block in &p.blocks {
        for f in &block.phis {
            f.args.iter().for_each(|a| users.entry(*a).or_default().push(f.value));
        }
        for inst in &block.insts {
            let takes = ir::operand_reads(p, inst);
            for r in inst.reads.iter().filter(|r| matches!(r.0, Reg::V(_)) && takes.contains(&r.0)) {
                users.entry(r.1).or_default().extend(inst.writes.iter().map(|w| w.1));
            }
        }
    }
    let weight = |v: Value| -> Option<usize> {
        if k.is(p, v, &[b1]) {
            return Some(1);
        }
        if k.is(p, v, &[b2]) {
            return Some(2);
        }
        // 1 - b1 - b2, in either order
        let less = |v: Value| k.inst(p, v).filter(|i| i.name().starts_with("v_sub") || i.name() == "v_add_f32");
        let outer = less(v)?;
        let of: Vec<Value> = valu(outer)?.src.iter().filter_map(|s| vgpr(outer, s)).collect();
        let inner = of.iter().find_map(|v| less(*v))?;
        let all: Vec<Value> = of.into_iter().chain(valu(inner)?.src.iter().filter_map(|s| vgpr(inner, s))).collect();
        [b1, b2].iter().all(|b| all.iter().any(|v| k.is(p, *v, &[*b]))).then_some(0)
    };
    let corner_of = |at: Value| -> Option<usize> {
        let (mut seen, mut next) = (HashSet::new(), std::collections::VecDeque::from([(at, 0)]));
        while let Some((v, far)) = next.pop_front() {
            if !seen.insert(v) || far > 5 || seen.len() > 60 {
                continue;
            }
            for &u in users.get(&v).into_iter().flatten() {
                if let Some(i) = k.inst(p, u)
                    && (i.name().starts_with("v_mul") || product_sum(i).is_some())
                    && let Some(w) = valu(i).and_then(|f| f.src.iter().filter_map(|s| vgpr(i, s)).filter(|x| *x != v).find_map(weight))
                {
                    return Some(w);
                }
                next.push_back((u, far + 1));
            }
        }
        None
    };
    let mut streams: Vec<([Value; 2], [Value; 4], Vec<(Value, Value)>)> = Vec::new();
    for inst in insts().filter(|i| i.name() == "v_mad_u32_u24") {
        let Some(v) = valu(inst).filter(|v| plain(v)) else { continue };
        let &[Operand::Scalar { code: s, .. }, ref vertex, Operand::Scalar { code: f, .. }] = v.src.as_slice() else { continue };
        let (Some(s), Some(f), Some(vertex), Some(at)) = (inst.read(Reg::S(s)), inst.read(Reg::S(f)), vgpr(inst, vertex), written(inst)) else { continue };
        // The stream's word is out of the geometry's head: `(word >> 3) & 60`.
        let Some(cut) = k.inst(p, s).filter(|i| i.name() == "s_and_b32") else { continue };
        let head = cut.reads.iter().find_map(|r| k.inst(p, r.1).filter(|i| i.name() == "s_lshr_b32"));
        let head = head.and_then(|i| i.reads.iter().find_map(|r| k.inst(p, r.1).filter(|i| i.name().starts_with("s_buffer_load_dword"))));
        let Some((head, Fields::Smem { base: Operand::Scalar { code, .. }, .. })) = head.map(|h| (h, &h.fields)) else { continue };
        let mut buffer = [Value(0); 4];
        if !(0..4).all(|i| head.read(Reg::S(code + i)).map(|v| buffer[usize::from(i)] = v).is_some()) {
            continue;
        }
        match streams.iter_mut().find(|x| x.0 == [s, f] && x.1 == buffer) {
            Some(x) => x.2.push((vertex, at)),
            None => streams.push(([s, f], buffer, vec![(vertex, at)])),
        }
    }
    let mut corners = None;
    for (_, buffer, three) in &streams {
        let mut corner = [None; 3];
        for &(vertex, at) in three {
            if let Some(c) = corner_of(at) {
                corner[c] = Some(vertex);
            }
        }
        if let [Some(a), Some(b), Some(c)] = corner && a != b && b != c && a != c {
            corners = Some(([a, b, c], *buffer));
            break;
        }
    }
    let (corner, geometry) = corners.ok_or(if streams.is_empty() { "no vertex streams" } else { "no corners" })?;

    // (every stream's own names of the corners)
    #[cfg(test)]
    let vertices = streams.iter().flat_map(|s| &s.2).filter_map(|&(vertex, at)| Some((vertex, corner_of(at)?))).collect();

    let table = angle(p, k, sum).and_then(|v| k.inst(p, v)).and_then(|i| {
        let Fields::Smem { base: Operand::Scalar { code, .. }, .. } = i.fields else { return None };
        let sizes = k.inst(p, i.read(Reg::S(code))?).filter(|i| i.name() == "s_load_dwordx4")?;
        let Fields::Smem { base: Operand::Scalar { code, .. }, offset, .. } = sizes.fields else { return None };
        Some(([sizes.read(Reg::S(code))?, sizes.read(Reg::S(code + 1))?], offset))
    });
    let (table, sizes) = table.ok_or("no angle's table")?;
    Ok(Hit { bary: [b1, b2], t, ray: [x, y, z], from: [u, v, w], view, places, rows, corner, geometry, table, sizes, #[cfg(test)] vertices })
}

/// Makes instructions; the registers they name are only names, the values count.
struct Maker {
    exec: Vec<(Reg, Value)>,
    next: u32,
    at: usize,
    wave64: bool,
    vgprs: u16,
    out: Vec<Inst>,
}

/// An operand: a value in a vector or a scalar register, or a constant.
#[derive(Clone, Copy)]
enum Op {
    V(Value),
    S(Value),
    C(u32),
}

mod op {
    pub const ADD: u16 = 0x103;
    pub const SUB: u16 = 0x104;
    pub const MUL: u16 = 0x108;
    pub const MAX: u16 = 0x110;
    pub const LSHR: u16 = 0x116;
    pub const AND: u16 = 0x11b;
    pub const BFE_I: u16 = 0x149;
    pub const BFI: u16 = 0x14a;
    pub const FMA: u16 = 0x14b;
    pub const MAD_U24: u16 = 0x143;
    pub const LSHL_OR: u16 = 0x36f;
    pub const FLOAT: u16 = 0x186;
    pub const RSQ: u16 = 0x1ae;
    pub const SQRT: u16 = 0x1b3;
    pub const RCP: u16 = 0x1aa;
}

impl Maker {
    fn value(&mut self) -> Value {
        self.next += 1;
        Value(self.next)
    }

    /// The instruction of `words`, its reads by `named` (what is not in there is EXEC), its writes new values.
    fn put(&mut self, words: Vec<u32>, named: &[(Reg, Value)]) -> Vec<Value> {
        let mut machine = one(&words);
        machine.offset = self.at;
        self.at += 4;
        let mut inst = ir::inst_of(machine, self.wave64, self.vgprs).ok().flatten().expect("an instruction of ours");
        // (lanes that are off keep what is there: anything does)
        let any = named.iter().find(|r| matches!(r.0, Reg::V(_))).or(named.first()).map(|r| r.1);
        for r in &mut inst.reads {
            let known = named.iter().chain(&self.exec).find(|n| n.0 == r.0).map(|n| n.1);
            r.1 = known.or(any).expect("a value");
        }
        let made: Vec<Value> = inst.writes.iter().map(|_| self.value()).collect();
        inst.writes.iter_mut().zip(&made).for_each(|(w, v)| w.1 = *v);
        self.out.push(inst);
        made
    }

    /// A VOP3 instruction with up to three operands, `neg` a bit for each.
    fn vop(&mut self, op: u16, src: &[Op], neg: u32) -> Value {
        self.vop3(op, 0, src, neg)
    }

    fn vop3(&mut self, op: u16, dst: u32, src: &[Op], neg: u32) -> Value {
        let (mut named, mut literal, mut fields) = (Vec::new(), None, 0);
        for (i, s) in src.iter().enumerate() {
            let code = match *s {
                Op::V(v) => {
                    named.push((Reg::V(1 + i as u8), v));
                    0x101 + i as u32
                }
                Op::S(v) => {
                    named.push((Reg::S(2 + i as u8), v));
                    2 + i as u32
                }
                Op::C(c) => constant(c).unwrap_or_else(|| {
                    literal = Some(c);
                    255
                }),
            };
            fields |= code << (9 * i);
        }
        let words = [0xD400_0000 | u32::from(op) << 16 | dst, fields | neg << 29].into_iter().chain(literal).collect();
        self.put(words, &named)[0]
    }

    fn mul(&mut self, a: Op, b: Op) -> Op {
        Op::V(self.vop(op::MUL, &[a, b], 0))
    }

    fn fma(&mut self, a: Op, b: Op, c: Op) -> Op {
        Op::V(self.vop(op::FMA, &[a, b, c], 0))
    }

    fn dot<const N: usize>(&mut self, a: [Op; N], b: [Op; N]) -> Op {
        let first = self.mul(a[0], b[0]);
        (1..N).fold(first, |sum, i| self.fma(a[i], b[i], sum))
    }

    /// Scalars out of the buffer (or, `pointer`, the memory) at `base`, `op` as SMEM has it.
    fn scalars(&mut self, op: u32, base: &[Value], offset: i32) -> Vec<Value> {
        let named: Vec<_> = base.iter().enumerate().map(|(i, v)| (Reg::S(8 + i as u8), *v)).collect();
        self.put(vec![0xF400_0000 | op << 18 | 16 << 6 | 8 >> 1, 0xFA00_0000 | offset as u32], &named)
    }
}

fn constant(c: u32) -> Option<u32> {
    Some(match c {
        0..=64 => 128 + c,
        0x3F00_0000 => 240,
        0x3F80_0000 => 242,
        0x4000_0000 => 244,
        _ => return None,
    })
}

/// The pixel's two axes on the triangle, as steps of the two barycentrics over [`STEP`]: (long 1, long 2, short 1, short 2),
/// and the triangle's edges in the world.
struct Axes {
    steps: [Value; 4],
    edges: [[Op; 3]; 2],
}

fn axes(m: &mut Maker, h: &Hit) -> Axes {
    let float = f32::to_bits;
    // The position stream: its word is the head's first; the order of the axes and the scale are there if the numbers are packed.
    let word = Op::S(m.scalars(0x8, &h.geometry, 0)[0]);
    let packing = m.scalars(0xA, &h.geometry, ORDER);
    let (order, scale) = (Op::S(packing[0]), [1, 2, 3].map(|i| Op::S(packing[i])));
    let stride = m.vop(op::LSHR, &[Op::C(3), word], 0);
    let stride = Op::V(m.vop(op::AND, &[Op::C(60), Op::V(stride)], 0));
    let first = m.vop(op::LSHR, &[Op::C(7), word], 0);
    let first = Op::V(m.vop(op::AND, &[Op::C(0x01FF_FFFC), Op::V(first)], 0));
    // Type 3 is three floats, 2 packed: all bits or none by the lowest one. (Not a comparison: a mask of lanes this early is too
    // much for the translator's own reckoning of masks in the biggest programs.)
    let whole = Op::V(m.vop(op::BFE_I, &[word, Op::C(0), Op::C(1)], 0));
    // Packed numbers are 24, 24 and 16 bits, and the 16 go to the axis the model is thinnest along, which is what the order says:
    // 2 is x, y, z as they lie, 1 is z, x, y and 0 is z, y, x. (The street's vertex programs have it as two comparisons.)
    let [is_1, is_2] = [0, 1].map(|bit| Op::V(m.vop(op::BFE_I, &[order, Op::C(bit), Op::C(1)], 0)));
    let corners = h.corner.map(|vertex| {
        let at = m.vop(op::MAD_U24, &[stride, Op::V(vertex), first], 0);
        // buffer_load_dwordx3 v[2:4], v1, s[8:11], 0 offen
        let mut named = vec![(Reg::V(1), at)];
        named.extend(h.geometry.iter().enumerate().map(|(i, v)| (Reg::S(8 + i as u8), *v)));
        let raw = m.put(vec![0xE03C_1000, 0x8000_0000 | 2 << 16 | 2 << 8 | 1], &named);
        let [a, b, c] = [raw[0], raw[1], raw[2]].map(Op::V);
        // Packed: a's upper 24 bits, b's low half with a's low byte under it, b's high half.
        let one = Op::V(m.vop(op::LSHR, &[Op::C(8), a], 0));
        let low = Op::V(m.vop(op::AND, &[Op::C(0xFFFF), b], 0));
        let under = Op::V(m.vop(op::AND, &[Op::C(255), a], 0));
        let two = Op::V(m.vop(op::LSHL_OR, &[low, Op::C(8), under], 0));
        let three = Op::V(m.vop(op::LSHR, &[Op::C(16), b], 0));
        ([one, two, three].map(|v| Op::V(m.vop(op::FLOAT, &[v], 0))), [a, b, c])
    });
    // The edges from the first corner, in the instance's own space, then in the world.
    let edges = [1, 2].map(|c| {
        let [one, two, three]: [Op; 3] = std::array::from_fn(|i| {
            let packed = Op::V(m.vop(op::SUB, &[corners[c].0[i], corners[0].0[i]], 0));
            m.mul(packed, scale[i])
        });
        let mut pick = |mask: Op, a: Op, b: Op| Op::V(m.vop(op::BFI, &[mask, a, b], 0));
        let x = pick(is_1, two, three);
        let packed = [pick(is_2, one, x), pick(is_1, three, two), pick(is_2, three, one)];
        let own: [Op; 3] = std::array::from_fn(|i| {
            let plain = Op::V(m.vop(op::SUB, &[corners[c].1[i], corners[0].1[i]], 0));
            Op::V(m.vop(op::BFI, &[whole, plain, packed[i]], 0))
        });
        h.rows.map(|row| m.dot(row.map(Op::V), own))
    });
    let ray = h.ray.map(Op::V);
    // The pixel's width at the hit.
    let sizes = m.scalars(0x2, &h.table, h.sizes);
    let angle = Op::S(m.scalars(0x8, &sizes, ANGLE)[0]);
    let from = h.from.map(Op::V);
    let square = m.dot(from, from);
    let way = Op::V(m.vop(op::SQRT, &[square], 0));
    // How far off the middle: a step on the flat screen is cos^1.5 of one at the middle, seen from the eye.
    let ahead = m.scalars(0xA, &h.view, AXES[0] + 8);
    let ahead = [ahead[0], ahead[3], m.scalars(0x8, &h.view, AXES[2] + 8)[0]].map(Op::S);
    let deep = m.dot(from, ahead);
    let over = Op::V(m.vop(op::MAX, &[square, Op::C(float(1e-30))], 0));
    let over = Op::V(m.vop(op::RSQ, &[over], 0));
    let deep = m.mul(deep, over);
    let deep = Op::V(m.vop(op::MAX, &[deep, deep], 2));
    let half = Op::V(m.vop(op::SQRT, &[deep], 0));
    let deep = m.mul(deep, half);
    let way = Op::V(m.vop(op::ADD, &[way, Op::V(h.t)], 0));
    let wide = m.mul(way, angle);
    let wide = m.mul(wide, deep);
    let wide = m.mul(wide, Op::C(float(1.0 / f32::from_bits(STEP))));

    let [e1, e2] = edges;
    let (g11, g12, g22) = (m.dot(e1, e1), m.dot(e1, e2), m.dot(e2, e2));
    // (looked at straight on there is no longer side, and any will do: a millionth of an edge keeps 0 / 0 out. More of it is a wrong
    // side at a grazing look: a thousandth made the long one 20 times too long there.)
    let (a1, a2) = (m.dot(ray, e1), m.dot(ray, e2));
    let length = Op::V(m.vop(op::SQRT, &[g11], 0));
    let a1 = m.fma(length, Op::C(float(1e-6)), a1);
    let least = Op::C(float(1e-30));
    let up: [Op; 3] = std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let less = m.mul(e1[k], e2[j]);
        Op::V(m.vop(op::FMA, &[e1[j], e2[k], less], 4))
    });
    let det = m.dot(up, up);
    let det = Op::V(m.vop(op::MAX, &[det, least], 0));
    let one = Op::V(m.vop(op::RCP, &[det], 0));
    let c1 = m.mul(g22, a1);
    let c1 = Op::V(m.vop(op::FMA, &[g12, a2, c1], 1));
    let c1 = m.mul(c1, one);
    let c2 = m.mul(g11, a2);
    let c2 = Op::V(m.vop(op::FMA, &[g12, a1, c2], 1));
    let c2 = m.mul(c2, one);
    let along = m.dot([a1, a2], [c1, c2]);
    let along = Op::V(m.vop(op::MAX, &[along, least], 0));
    let root = Op::V(m.vop(op::RSQ, &[det], 0));
    let slant = m.dot(ray, up);
    let slant = m.mul(slant, root);
    let slant = Op::V(m.vop(op::MAX, &[slant, slant], 2));
    let slant = Op::V(m.vop(op::MAX, &[slant, Op::C(float(1e-3))], 0));
    let slant = Op::V(m.vop(op::RCP, &[slant], 0));
    let along = Op::V(m.vop(op::RSQ, &[along], 0));
    let short = m.mul(wide, along);
    let long = m.mul(short, slant);
    let short = m.mul(short, root);
    let steps = [(op::MUL, [c1, long], 0), (op::MUL, [c2, long], 0), (op::MUL, [a2, short], 1), (op::MUL, [a1, short], 0)].map(|(op, s, neg)| m.vop(op, &s, neg));
    Axes { steps, edges }
}

/// One sample to change.
struct Site {
    at: (usize, usize),
    /// The place in the picture, and the slice of an array.
    place: Vec<Value>,
    /// The program's own levels on top.
    more: Option<u32>,
}

/// Whether `v` is the title's level (made from the instruction that writes `sum`), and the constant on top of it.
fn level(p: &Program, k: &Known, v: Value, sum: Value) -> Option<Option<u32>> {
    let chain = |v: Value| -> Option<bool> {
        let (mut seen, mut next, mut found) = (HashSet::new(), vec![v], false);
        while let Some(v) = next.pop() {
            if v == sum {
                found = true;
                continue;
            }
            if !seen.insert(v) {
                continue;
            }
            if let Some(f) = k.phi(p, v) {
                next.extend(&f.args);
                continue;
            }
            let Some(inst) = k.inst(p, v) else { continue };
            let Some(f) = valu(inst) else { continue };
            let of = f.src.iter().filter_map(|s| vgpr(inst, s));
            match inst.name() {
                "v_max_f32" if f.src.iter().filter(|s| const_of(s).is_none()).count() > 1 => return None,
                // The first operand is the level; the others are the slant and the picture's own number of levels.
                "v_min_f32" | "v_max_f32" | "v_sub_f32" | "v_subrev_f32" | "v_mov_b32" | "v_add_f32" | "v_cndmask_b32" => next.extend(of),
                _ => {}
            }
        }
        Some(found)
    };
    if let Some(inst) = k.inst(p, v)
        && inst.name() == "v_add_f32"
        && let Some(f) = valu(inst).filter(|f| plain(f))
        && let Some(more) = f.src.iter().find_map(|s| match *s {
            Operand::Literal(c) => Some(c),
            Operand::Const(c @ 240..=247) => Some([0.5f32, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0][usize::from(c - 240)].to_bits()),
            _ => None,
        })
        && let Some(rest) = f.src.iter().find_map(|s| vgpr(inst, s))
    {
        return chain(rest)?.then_some(Some(more));
    }
    chain(v)?.then_some(None)
}

/// Whether the difference of two runs says something: an instruction that makes one number of each lane's own numbers,
/// and no whole one.
fn follows(inst: &Inst) -> bool {
    let n = inst.name();
    valu(inst).is_some()
        && written(inst).is_some()
        && !["v_readlane", "v_readfirstlane", "v_writelane", "v_permlane", "v_mov", "v_movrel", "v_floor", "v_ceil", "v_trunc", "v_rndne", "v_cvt_u32", "v_cvt_i32", "v_cvt_flr", "v_cvt_rpi", "v_mbcnt"]
            .iter()
            .any(|s| n.starts_with(s) && n != "v_mov_b32")
        && valu(inst).is_some_and(|v| v.dpp.is_none())
}

/// The values that change with the places in `roots` and make one of `ends`.
fn between(p: &Program, k: &Known, roots: &HashSet<Value>, ends: impl Iterator<Item = Value>) -> HashSet<Value> {
    let (mut back, mut next) = (HashSet::new(), ends.collect::<Vec<_>>());
    while let Some(v) = next.pop() {
        if roots.contains(&v) || !back.insert(v) {
            continue;
        }
        if let Some(f) = k.phi(p, v) {
            next.extend(&f.args);
        } else if let Some(inst) = k.inst(p, v).filter(|i| follows(i)) {
            // (what the lanes that are off keep is a part of it)
            next.extend(inst.reads.iter().filter(|r| matches!(r.0, Reg::V(_))).map(|r| r.1));
        }
    }
    let mut change = HashSet::new();
    loop {
        let before = change.len();
        for &v in &back {
            if change.contains(&v) {
                continue;
            }
            let moves = |v: &Value| roots.contains(v) || change.contains(v);
            let does = match (k.phi(p, v), k.inst(p, v)) {
                (Some(f), _) => f.args.iter().any(moves),
                (None, Some(i)) => follows(i) && i.reads.iter().any(|r| matches!(r.0, Reg::V(_)) && moves(&r.1)),
                _ => false,
            };
            if does {
                change.insert(v);
            }
        }
        if change.len() == before {
            return change;
        }
    }
}

fn put(p: &mut Program) -> Result<Done, &'static str> {
    let k = Known::of(p);
    let mut sums = p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.name() == "v_add_f32" && valu(i).is_some_and(|v| literal(v, SEVEN)));
    let sum = sums.next().and_then(written).ok_or("no level")?;
    if sums.next().is_some() {
        return Err("two levels");
    }
    drop(sums);
    let old = angle(p, &k, sum).ok_or("no angle")?;
    let done = change(p, k, sum);
    // The title's own angle is 0 from here on, whatever else could be done.
    let next = Value(highest(p) + 1);
    p.blocks.iter_mut().for_each(|b| {
        b.phis.iter_mut().flat_map(|f| &mut f.args).filter(|a| **a == old).for_each(|a| *a = next);
        b.insts.iter_mut().flat_map(|i| &mut i.reads).filter(|r| r.1 == old).for_each(|r| r.1 = next);
    });
    let (block, i, reg) = p.blocks.iter().enumerate().find_map(|(b, block)| {
        block.insts.iter().enumerate().find_map(|(i, inst)| inst.writes.iter().find(|w| w.1 == old).map(|w| (b, i, w.0)))
    }).ok_or("no angle")?;
    let Reg::S(to) = reg else { return Err("no angle") };
    let machine = Instruction { offset: OURS - 4, ..one(&[0xBE80_0380 | u32::from(to) << 16]) };
    p.blocks[block].insts.insert(i + 1, Inst { fields: machine.fields(p.wave64), machine, reads: Vec::new(), writes: vec![(reg, next)] });
    done
}

fn change(p: &mut Program, k: Known, sum: Value) -> Result<Done, &'static str> {
    let mut sites = Vec::new();
    let mut all = 0;
    for (b, block) in p.blocks.iter().enumerate() {
        for (i, inst) in block.insts.iter().enumerate().filter(|(_, i)| i.name() == "image_sample_l") {
            let Fields::Image { addr, a16: false, dim, .. } = &inst.fields else { continue };
            let regs: Vec<u8> = addr.iter().flat_map(|a| if let Operand::Vector { reg, dwords } = *a { reg..reg + dwords } else { 0..0 }).collect();
            let Some(mut values) = regs.iter().map(|r| inst.read(Reg::V(*r))).collect::<Option<Vec<Value>>>() else { continue };
            let last = values.pop().ok_or("an address")?;
            // 2D, and 2D of an array
            let Some(more) = level(p, &k, last, sum) else { continue };
            all += 1;
            if matches!((dim, values.len()), (1, 2) | (5, 3)) {
                sites.push(Site { at: (b, i), place: values, more });
            }
        }
    }
    let h = hit(p, &k, sum)?;

    // Where the triangle is measured: right after the last thing it takes.
    let mut takes: Vec<Value> = [h.t].into_iter().chain(h.ray).chain(h.from).chain(h.corner).chain(h.geometry).chain(h.table).chain(h.view).collect();
    takes.extend(h.rows.iter().flatten());
    let places: Vec<Place> = takes.iter().filter_map(|v| k.made.get(v).copied()).collect();
    let at = *places.iter().find(|a| places.iter().all(|b| k.before(*b, **a))).ok_or("what it takes is never all there")?;
    let mut m = Maker { exec: exec(p, at.0, at.1.unwrap_or(0)), next: highest(p), at: OURS, wave64: p.wave64, vgprs: p.vgprs, out: Vec::new() };
    if m.exec.is_empty() {
        return Err("no lanes at the triangle");
    }
    let mut new: Vec<((usize, usize), Vec<Inst>)> = Vec::new();
    let axes = axes(&mut m, &h);
    new.push(((at.0, at.1.map_or(0, |i| i + 1)), std::mem::take(&mut m.out)));

    sites.retain(|s| k.before(at, (s.at.0, Some(s.at.1))));
    // The hit's place moves with the edges, so only from there on; one made earlier will do if it is not read before.
    let ends = |sites: &[Site]| sites.iter().flat_map(|s| s.place[..2].to_vec()).collect::<Vec<_>>();
    let mut moved: Vec<(Value, usize)> = Vec::new();
    for &(v, axis) in &h.places {
        let alone = HashSet::from([v]);
        let late = |v: &Value| k.made.get(v).is_some_and(|b| *b != at && k.before(at, *b));
        if between(p, &k, &alone, ends(&sites).into_iter()).iter().all(late) {
            moved.push((v, axis));
        } else {
            // (what it goes into cannot be followed)
            sites.retain(|s| !k.comes_from(p, &s.place[..2], v));
        }
    }
    let mut roots: HashSet<Value> = h.bary.into_iter().collect();
    roots.extend(moved.iter().map(|q| q.0));
    let changing = between(p, &k, &roots, ends(&sites).into_iter());
    // (a place that does not change with where on the triangle it is has no level to be found)
    sites.retain(|s| s.place[..2].iter().any(|v| changing.contains(v) || roots.contains(v)));
    if sites.is_empty() {
        return Err("no sample");
    }

    // The second and third run: with either barycentric further.
    let mut runs: [HashMap<Value, Value>; 2] = Default::default();
    for (n, run) in runs.iter_mut().enumerate() {
        let (b, i) = k.made[&h.bary[n]];
        let i = i.ok_or("a barycentric that is a join")?;
        m.exec = exec(p, b, i);
        let Op::V(v) = Op::V(m.vop(op::ADD, &[Op::V(h.bary[n]), Op::C(STEP)], 0)) else { unreachable!() };
        run.insert(h.bary[n], v);
        new.push(((b, i + 1), std::mem::take(&mut m.out)));
        for &(place, axis) in &moved {
            let made = k.made[&place];
            let (b, i) = if k.before(at, made) { made } else { at };
            m.exec = exec(p, b, i.unwrap_or(0));
            let Op::V(v) = m.fma(axes.edges[n][axis], Op::C(STEP), Op::V(place)) else { unreachable!() };
            run.insert(place, v);
            new.push(((b, i.map_or(0, |i| i + 1)), std::mem::take(&mut m.out)));
        }
        let mut order: Vec<Value> = changing.iter().copied().collect();
        order.sort_unstable();
        for &v in &order {
            let made = m.value();
            run.insert(v, made);
        }
        let of = |v: Value| run.get(&v).copied().unwrap_or(v);
        for &v in &order {
            let (b, i) = k.made[&v];
            match i {
                None => {
                    let f = k.phi(p, v).ok_or("a join")?;
                    let copy = Phi { reg: f.reg, value: of(v), args: f.args.iter().map(|a| of(*a)).collect() };
                    p.blocks[b].phis.push(copy);
                }
                Some(i) => {
                    let mut inst = p.blocks[b].insts[i].clone();
                    // A place in a tile (`v_fract`) moves as what it is cut from does: run again it would jump by a whole tile where two meet,
                    // and be of the coarsest level in a band there.
                    if inst.name() == "v_fract_f32"
                        && let Some(x) = valu(&inst).filter(|f| plain(f)).and_then(|f| vgpr(&inst, f.src.first()?))
                    {
                        m.exec = inst.read(Reg::S(EXEC)).map(|v| (Reg::S(EXEC), v)).into_iter().collect();
                        let step = m.vop(op::SUB, &[Op::V(of(x)), Op::V(x)], 0);
                        m.vop(op::ADD, &[Op::V(v), Op::V(step)], 0);
                        let mut both = std::mem::take(&mut m.out);
                        both[1].writes[0].1 = of(v);
                        new.push(((b, i + 1), both));
                        continue;
                    }
                    inst.machine.offset = m.at;
                    m.at += 4;
                    inst.reads.iter_mut().chain(&mut inst.writes).for_each(|r| r.1 = of(r.1));
                    new.push(((b, i + 1), vec![inst]));
                }
            }
        }
    }

    // The samples.
    for site in &sites {
        let (b, i) = site.at;
        let known: Vec<Place> = site.place[..2].iter().filter_map(|v| k.made.get(v).copied()).chain([at]).collect();
        let (front, exec) = in_front(p, &k, site.at, &known).unwrap_or_else(|| (site.at, exec(p, b, i)));
        m.exec = exec;
        let more = site.more.map(|l| Op::C(f32::from_bits(l).exp2().to_bits()));
        let mut long = Vec::new();
        let mut short = Vec::new();
        for &v in &site.place[..2] {
            let step = [0, 1].map(|n| {
                let there = *runs[n].get(&v).unwrap_or(&v);
                let d = m.vop(op::SUB, &[Op::V(there), Op::V(v)], 0);
                match more {
                    Some(c) => m.mul(Op::V(d), c),
                    None => Op::V(d),
                }
            });
            let steps = axes.steps.map(Op::V);
            for (to, along) in [(&mut long, [steps[0], steps[1]]), (&mut short, [steps[2], steps[3]])] {
                let Op::V(d) = m.dot(step, along) else { unreachable!() };
                to.push(d);
            }
        }
        new.push((front, std::mem::take(&mut m.out)));
        let inst = &mut p.blocks[b].insts[i];
        let words = &inst.machine.words;
        let Fields::Image { data: Operand::Vector { reg, dwords }, .. } = inst.fields else { return Err("a sample's result") };
        // `image_sample_d` with its addresses in a row, by names clear of the result's.
        let base: u8 = if reg > 100 { 16 } else { 200 };
        debug_assert!(base > reg + dwords || base + 8 < reg);
        let words = [words[0] & !(0x7f << 18 | 3 << 1) | 0x22 << 18, words[1] & !0xff | u32::from(base)];
        let mut machine = one(&words);
        machine.offset = inst.machine.offset;
        let mut made = ir::inst_of(machine, m.wave64, m.vgprs).ok().flatten().ok_or("a sample with slopes")?;
        let place: Vec<Value> = long.into_iter().chain(short).chain(site.place.iter().copied()).collect();
        for r in &mut made.reads {
            r.1 = match r.0 {
                Reg::V(v) if (base..base + place.len() as u8).contains(&v) => place[usize::from(v - base)],
                reg => inst.read(reg).ok_or("what a sample reads")?,
            };
        }
        made.writes = inst.writes.clone();
        *inst = made;
    }

    let leaf = leaf_quad::turn(p, &k, h.bary, at, &axes, &mut m, &mut new);

    // In from the back, so that places stay what they are; what goes to one place stays in order.
    let added = new.iter().map(|n| n.1.len()).sum();
    let mut order: Vec<usize> = (0..new.len()).collect();
    order.sort_by_key(|&n| (std::cmp::Reverse(new[n].0), n));
    let mut by_place: Vec<((usize, usize), Vec<Inst>)> = Vec::new();
    for n in order {
        let (place, insts) = (new[n].0, std::mem::take(&mut new[n].1));
        match by_place.last_mut() {
            Some(last) if last.0 == place => last.1.extend(insts),
            _ => by_place.push((place, insts)),
        }
    }
    for ((b, i), insts) in by_place {
        p.blocks[b].insts.splice(i..i, insts);
    }
    Ok(Done { sites: sites.len(), left: all - sites.len(), added, leaf })
}

/// Where to work out a sample's slopes if it stands in a loop that what they come from (`known`) is made before: the end of the block in front
/// of that loop, and the lanes on there. Such a loop goes through the lanes' pictures one by one (`v_readfirstlane`, sample, on); the translator
/// takes it out if there is nothing else in it.
fn in_front(p: &Program, k: &Known, at: (usize, usize), known: &[Place]) -> Option<((usize, usize), Vec<(Reg, Value)>)> {
    let mut found = None;
    let mut b = at.0;
    loop {
        // The innermost loop `b` is in: its first block is over `b`, and something `b` leads to goes back there.
        let mut head = b;
        let head = loop {
            let back = p.blocks[head].preds.iter().any(|&q| {
                if !k.before((head, None), (q, None)) {
                    return false;
                }
                let (mut seen, mut next) = (HashSet::from([head]), vec![q]);
                while let Some(x) = next.pop() {
                    if seen.insert(x) {
                        next.extend(&p.blocks[x].preds);
                    }
                }
                seen.contains(&b)
            });
            if back {
                break head;
            }
            if k.depth[head] == 0 || k.depth[head] == usize::MAX {
                return found;
            }
            head = k.idom[head];
        };
        if k.depth[head] == 0 {
            return found;
        }
        b = k.idom[head];
        let insts = &p.blocks[b].insts;
        let end = insts.len() - usize::from(insts.last().is_some_and(|i| i.name().starts_with("s_cbranch") || i.name() == "s_branch"));
        if !known.iter().all(|a| k.before(*a, (b, end.checked_sub(1)))) {
            return found;
        }
        let of = |list: &[(Reg, Value)]| list.iter().find(|r| r.0 == Reg::S(EXEC)).map(|r| r.1);
        let lanes = insts[..end].iter().rev().find_map(|i| of(&i.writes).or_else(|| of(&i.reads)));
        let lanes = lanes.or_else(|| p.blocks[b].phis.iter().find(|f| f.reg == Reg::S(EXEC)).map(|f| f.value));
        let Some(lanes) = lanes else { return found };
        found = Some(((b, end), vec![(Reg::S(EXEC), lanes)]));
    }
}

/// The lanes that are on at instruction `i` of a block, by the next one that reads them.
fn exec(p: &Program, b: usize, i: usize) -> Vec<(Reg, Value)> {
    let near = p.blocks[b].insts[i..].iter().find_map(|i| i.read(Reg::S(EXEC)).filter(|_| matches!(i.fields, Fields::Valu(_) | Fields::Buffer { .. } | Fields::Image { .. })));
    near.map(|v| (Reg::S(EXEC), v)).into_iter().collect()
}

fn one(words: &[u32]) -> Instruction {
    let code: Vec<u8> = words.iter().chain(&[0xBF81_0000]).flat_map(|w| w.to_le_bytes()).collect();
    gfx10::decode(&code).expect("a word of ours").swap_remove(0)
}

fn highest(p: &Program) -> u32 {
    let all = p.blocks.iter().flat_map(|b: &Block| {
        let phis = b.phis.iter().flat_map(|f| f.args.iter().chain([&f.value]));
        phis.chain(b.insts.iter().flat_map(|i| i.reads.iter().chain(&i.writes).map(|r| &r.1)))
    });
    all.chain(p.inputs.iter().map(|r| &r.1)).filter(|v| **v != ir::NONE).map(|v| v.0).max().unwrap_or(0)
}

/// The key of each program that reflections shade with (after it the title's own number of it and the material), and of our own
/// copies of some: they have other words, so other keys, and new ones when `rtultra/paint.rs` changes them. A good program that is
/// missing here has the title's coarse guess with the row at "as the street".
const PROGRAMS: &[u64] = &[
    0x009ee37de9ff8034, // 2133abe5e36f8449 standard_dirt_plus_normal
    0x0152f2a357237521, // 310a75ecf7e2c0e6 standard_clearcoat_dirt
    0x01bef082159b472e, // 70e78ff3961d953a trees_camera_aligned
    0x02c0fc1d934469b1, // 380028daa2706e89 standard_vehicle_adverts
    0x048df8612668f45b, // ba1d9b18a9a571c1 standard_iridescence_secmo
    0x048e5ab92db500c0, // f96d5cb8d72d9461 standard_haze
    0x05011c1fe30e3aea, // 6ea325014572ed8d weapon_muv_emissive
    0x056e79b0382b0592, // ea2754446fe2e1d0 standard_fur_ground
    0x067de4c30d242381, // 27ce027e7188bed3 ped_standard_lod_muv_emissive
    0x071d70881be37031, // f6a0d66f51a08d1f standard_um_wind
    0x07d993782d4b4476, // b849f3f75c47a541 ped_standard_blendshape_cutout
    0x080914b0152fc8d2, // ec8544c3b04dde27 standard_glints
    0x0881f5f4597e036c, // d43289c11944a7a1 standard
    0x08b070c94980a528, // 9494f1b99c92c281 normal_spec_detail_tnt_inst
    0x09ca5ebd28cb2895, // ee4c89fea116872c trunk_underwater
    0x0c90d2fea06f8d3e, // 4831be51e2ddbb5b standard_flipbook
    0x0d4b31ca667648dc, // 22e10ac0ddb8bb73 prop_batch_standard_fabric_dirt
    0x0dcd93f35cb12785, // 1bea280ac0b0105d trees_normal
    0x0e3761a79c0b4505, // ad1cf51b8a6c7096 prop_batch_dirt_cutout
    0x0e59fabd3e22cb72, // 9a13e9c13c57411f weapon_muv_cutout
    0x0f72a344a634d503, // 595f2141e585c320 standard_emissive_layer_secmo
    0x0f7f8e9d9aac39c6, // 70b1e13de6df8585 ped_standard_garment_2lyr
    0x0f9180bc40b9af89, // f60ea2c9d69cac35 standard_2lyr_ground
    0x100faa18b9c89077, // 12e375a4a2ddb4eb trees_camera_aligned_wind
    0x1174f6e3155f78a8, // 254d39dc062ccbd2 standard_emissive_animated_distortion
    0x1221ad1a3d8f938b, // c4023b5da8f2ce0d standard_3lyr_pxm
    0x1276fbc536ddd1e1, // c59bba942079b5d6 standard_emissive_layer_pxm_inst
    0x127f727d200991ce, // 56e546e08e2e0bf5 standard_retroreflection
    0x12ca19866eae7be4, // 86ec5195c2fa82af standard_uber_4lyr_hbo_dm_hbb
    0x142dd2cb7dd266d1, // f0fad1ae48adb805 standard_2lyr_anisotropy
    0x14317f3c773c9179, // c47848abe71e05bb standard_uber_4lyr_pxm_hbb_uv3
    0x1434affc5dbaf949, // 2c8ee60bfd04125f standard_2lyr_fabric_secmo
    0x1561e961b1622c3f, // 16622000e3a30bf0 prop_batch_2lyr_roadsign
    0x1569d34f290bc2c9, // aa221f469520e809 standard_doublesided_cutout_secmo
    0x15f44499217e2ac8, // 1c02f8131c508c75 ped_standard_lod_muv
    0x178723494268e715, // bb9c70158c1e22f8 standard_2lyr_fabric
    0x17af9204032f1235, // 2964f72e06633f7c standard_emissive_animated_inst
    0x18085cbac360e990, // a7bbeaedc8e63360 ped_slod_vertex_color
    0x188698824eed1d32, // 7fb216a0c6dee3a9 ped_standard_muv_cutout
    0x18db4886068fb9ec, // a356d933075c6552 prop_batch_pxm
    0x1a2edc4643c4a8ac, // 1b20028fc5fae124 ped_standard_muv_cutout_secmo
    0x1a774793c81a6d64, // b55f324fb9f9fd51 cutout_fence_normal
    0x1b06f6ff369df834, // bc7613a38819a1f2 standard_2lyr_fabric_anisotropy
    0x1bd3c6afb418fa84, // 9b18e7f333c1d4f9 trunk_2lyr
    0x1be6763130a1b66e, // 58a085bb8210cccc standard_emissive_layer
    0x1bfe0ec0eceec567, // 439716b7afba87b0 standard_specw
    0x1c5c5b72b47a86f9, // 4c573a76d2eeba04 standard_secmo
    0x1c9087fd5f2643f8, // cf0000f4537adc5e trees_camera_facing
    0x1d038977db810991, // 9506d52d41abfd92 standard_emissive_animated_bones
    0x1d108244db6f8ab8, // 664a24a19f9df45a standard_emissive_layer_wind
    0x1da38ab84a499286, // bd48d109e0b65217 prop_batch_cutout_hbb
    0x1dc0af8b0cf59880, // ca3962cb8c674650 standard_uber_4lyr_dpm_dm_hbb
    0x205016cb8ac414d4, // e1b73b0e1f8d3c72 standard_anisotropy_dirt_plus_normal
    0x20c97dbf751717b6, // 84d6f253344db38e prop_batch_anisotropy_dirt
    0x20ec971c0cea9432, // 90b02e69b90016a6 standard_window
    0x21cc6c951e8d3f25, // f639f0fc07d7a39b standard_vehicle_emissive_layer
    0x21de4e974c02875c, // 0a12de46c4d5db08 ped_standard_lod_cutout
    0x2251553a20fb797c, // b3642a96ba443130 normal_spec_detail
    0x244279238acc7a0a, // 2a4d50f2e99ccc76 standard_clearcoat_anisotropy
    0x247624f761f38611, // 1ff05fa9d6793947 standard_fabric_anisotropy_dirt
    0x24e6e6a10187886e, // d8dde91b9e50a4cc standard_emissive_layer_batch_underwater
    0x25265994aa9616b1, // 4f895b74b86ac34f standard_fabric_anisotropy
    0x25309aa6bdce30c3, // 5ececdeb8cd235c2 standard_2lyr_pxm
    0x254d085a9e613dc7, // 1472200ca409949b standard_clearcoat_iridescence_flakes
    0x25886fd505e2d1d4, // 50fe6dbe276e004f standard_dirt_pxm
    0x25b735ff019841ea, // f429d6151c64ce9e standard_albedo
    0x26ca62a228c56b4e, // 4a94c9adf5b2a83d normal_spec_reflect_inst
    0x273e37e9185d7799, // 9118e859d349ab3f standard_fabric_pxm_dirt
    0x27d114bf8bd48b94, // 0f0996fee0545c14 standard_pxm_secmo
    0x29f592b30560f1e9, // 21925d87ec794b3c standard_emissive_studio
    0x2a739594e1ac52e7, // c5a3550ade4c767e standard_uber_vto_dpm
    0x2b4ec340ebb23b10, // 3d10c5ac254b9a3d ped_standard_animal
    0x2b92b9f5fe04f2c6, // f4215fc6f4a11aa9 trees_normal_spec
    0x2d2217278f1e609a, // a1bbb095cb9ba1c2 standard_batch_ground
    0x2dd754c087154a8d, // 5dc7c4abc75d1545 standard_2lyr_curved_interior
    0x2f9f5ac57a09ce57, // 72ee7db2a361ed65 ped_standard_muv_emissive_secmo
    0x309132c6bebf078a, // 0f1ea383d368b3c9 standard_pxm_ground
    0x32213e8179907330, // 98b28a028bb1ab2a default_spec_inst
    0x32fecca9680be0b7, // 05ef21a2132db12d prop_2lyr_procedural_batch
    0x331c836d5efd8769, // 19c48e8df2525284 standard_2lyr_pxm_ground
    0x3321dbf8b482aafe, // de4e3af66d68d980 prop_batch_um_wind
    0x33953edcc867708a, // e932a28baa58153e ped_standard_muv_retroreflection_secmo
    0x3443c847838ac943, // 9588ffb2478b45fc standard_uber_4lyr_dpm_dfm_dm_hbb_uv3
    0x3486b0c9f58aef33, // a7d9b706b3465142 standard_fabric_secmo
    0x34dd26d01ebb3118, // a7063551ab31b18b spec_reflect
    0x35865ca014791fac, // 009411de14bdaf7c standard_clearcoat_specw
    0x35e44efb994e5f98, // d4f67ba4e4e695fa standard_vehicle_2lyr_decal_secmo
    0x36b9a5bfd46a089f, // c629ea495ad5be01 standard_uber_4lyr_dfm_dm_hbb_uv3
    0x37fc76617eaafabf, // f0afa89ecfb6944e prop_batch_anisotropy
    0x381f40b31209cee0, // c1c7f6c2e8d5d2a5 standard_2lyr_cutout_hbb
    0x389367143235c330, // 3934246fb674f317 standard_dirt_cutout_ground
    0x38dacd5e0fd12658, // 5f970e9e47594541 trunk
    0x38dacd5e0fd12658, // d9960eda3ab4c793 trunk_vehicle_clip
    0x3a26d15fd4284693, // 8b789540787ce9b8 standard_vehicle_2lyr_emissive_brakedisc_inst
    0x3a403c49bf65eeab, // 8592f1d4f8035dc0 prop_batch_3lyr
    0x3a566380b86c349e, // 476446edcac7d521 prop_batch_slod
    0x3af221df04986c90, // df28ea82c24dc056 standard_3lyr
    0x3b2243f695ef7523, // 6a7fcb54bf246310 prop_batch_standard_2lyr_pxm
    0x3b81bdff7d2d3cad, // d3c2bcd69864ab66 standard_2lyr_fabric_pxm
    0x3c0cae38cb41be9f, // 41217059b1eb768a weapon_standard
    0x3c19beef9e1aa2d9, // 04d46e7934e1fe24 ped_slod_tint
    0x3ce52ffe4551a290, // cf4ce294accdd428 prop_batch_retroreflection_dirt
    0x3df1eb3e0ac693e6, // b7c35ddedb2c5cc3 standard_iridescence_dirt
    0x3f78c858d07160dd, // 74930ddd74e36464 trunk_um_wind
    0x3f9626e94979c7c3, // b2ff2ef0d6c98dd7 standard_retroreflection_dirt
    0x3fc09459a0ede3f2, // 1c2888d0f2ee3578 standard_anisotropy_pxm
    0x40b21ca0a47437fb, // 9aa61fc93f91d095 standard_2lyr_interior
    0x40f4d1921c8fc783, // ours, standard_tnt with other words (rtultra/paint.rs)
    0x41087a7f71271e7a, // bddfcc3248f51318 trees_tnt
    0x42a8c2441fb09db4, // 44ab1bd3cd6459a6 standard_vehicle_2lyr_decal_prop
    0x43fc169c71769e1a, // 858cb9984a20a09d standard_vehicle_inst
    0x45498ce0f028c851, // a9da8d8c21873245 standard_emissive_layer_wind_batch
    0x45acfccecbba2f2a, // 3b168eb06ebd1f89 standard_2lyr_iridescence
    0x465987f6b0c55b77, // e211ec7b25919742 standard_vehicle_2lyr_licenseplate
    0x49943b17839227c4, // 3b7b226a0af45f46 structure_lod_wetness
    0x499fc3c36c30ef5f, // edd6b83325de97ca standard_flakes
    0x4addb5a1a1982e67, // e596f88f20c3ec8f standard_vehicle
    0x4b26805d7c517c1d, // 26d721e2d277c03b cutout_hard_inst
    0x4ba127fe35e01289, // 2582aab1c7e668e5 standard_vehicle_2lyr_tyre_inst
    0x4c53d5c7fbc717ef, // 7722237b2d9f9568 normal_detail_inst
    0x4f610a1d330bd266, // 210b038b2c2a6589 weapon_muv_clearcoat
    0x505ccb9280822435, // ccc6eb3a3ef3e935 standard_emissive_layer_wind_inst
    0x5074d78aaefbf5d7, // b3d19bbfbe971a8b standard_tnt_pxm
    0x527215f02141fcc9, // e14ff49747e43acb standard_pv
    0x52933e981a3394f1, // 51529682c38a2bc1 normal_tnt
    0x52adcb6bdeb166cb, // 8e8696b916e3b141 signs
    0x53d7a6b67e0b0db3, // 5e92d32fd0c115f1 standard_clearcoat_diffraction
    0x54b5b48870af59c7, // 0ab92d33b2800cac ped_standard_cutout_secmo
    0x56545d9960d17e61, // 52ab310c43b9f99c ped_standard_lod_skin
    0x56c90ab923b6493d, // db0b0fd02ddc8a93 standard_2lyr_cutout_hbb_secmo
    0x57811801f98cbf38, // 690ea04f96a14884 normal_spec_detail_inst
    0x58f01dfba4cd3f39, // 2007e47e566d5ca3 emissive
    0x5915897e707284a5, // 9cfd9c092e1d5a97 standard_dirt_secmo
    0x597680512d31f1b7, // 185fca8fe0f3c45b standard_vehicle_tyre_2lyr
    0x5a7aa3b59a07a547, // e2bbb611de6511d4 standard_dirt_cutout
    0x5b0eb26df1f6dd60, // 08f914eec26d44e7 standard_2lyr_pxm_interior
    0x5b19079c50f58e21, // c9158941815aee62 emissive_tnt
    0x5b4de199801cfa39, // 5ddd2ca380fd74d8 ped_standard_muv_retroreflection
    0x5cbdd40ce72adacc, // 92bf545af3758416 weapon_standard_dirt
    0x5d00c70dea2d8b87, // ours, standard_tnt with other words (rtultra/paint.rs)
    0x5d9964466d0eae6d, // f1914c6c99d9577d trees_camera_facing_wind
    0x5e9f73684f75fe12, // 66404798a567d7db standard_uber_vto_dpm_dfm
    0x5fad3350631c1a41, // 05ba183058112919 cutout_fence
    0x5fd7ef7e88467530, // 88f6e5d9344943be standard_doublesided
    0x5fe4c26430aca423, // e5742545a3591526 standard_emissive_layer_inst
    0x624453200e202ae0, // 0e8ba5f65adaded2 ped_standard_sheen_iridescence
    0x626a4c98095ae004, // 1c6050da9b536890 normal_tnt_inst
    0x6296beb1cb3adba8, // 002f8eb4802deb36 trees_standard_underwater
    0x62bb5cf7f2c542f2, // 9dd28e16445d6477 normal_spec_tnt_inst
    0x6552090f673d26eb, // a97b0de6386eca68 standard_vehicle_2lyr_reflector
    0x68672584c1cf22c0, // 514b2105ad3d15de standard_rdp_base
    0x686a0900d31309b4, // e79b0196ae5e27d5 normal_spec_reflect
    0x6963ce3bcb6247a1, // 27a41d4c85829617 normal_spec_tnt
    0x6a11cde137fc2831, // 747cbfa17dd7b24d prop_batch_dirt_plus_normal
    0x6ace57acce2ee761, // 2bf91065944bcff4 standard_vehicle_2lyr
    0x6e5a243e7f47332c, // 5bb4f587ecce90c4 standard_2lyr_cutout_hbb_ground
    0x6f199f9b9999a8d4, // 57a3fad03cac36af standard_vehicle_wheel_2lyr
    0x6f5a56d714176520, // b5075976aab8a28f standard_emissive_layer_batch
    0x712f5b613808f8e9, // be254519c3e15f64 standard_plus_normal
    0x7287f3cef1077c66, // 072f5fe96efd27e1 ped_standard_muv_anisotropy_sheen
    0x73b3d7da69a76a5f, // dfa0cc44b45911d6 standard_fabric_anisotropy_dirt_secmo
    0x74bb5724825ce0fd, // 592680ab38031b20 terrain_lod_2lyr_grass_wetness
    0x75cd0199bef016bf, // fcf879f8a407a4a9 standard_translucency
    0x76f41942d00caa2b, // df1c34cb6d9dbcfa prop_batch_retroreflection
    0x770ec5c72b7aa7e3, // a39ae7824fe671cc standard_2lyr_fabric_anisotropy_secmo
    0x770fffdafb659a07, // ours, standard_tnt with other words (rtultra/paint.rs)
    0x777fc5db82b41d12, // 9e644939640669fc standard_blur_transmission
    0x77df05882d4eb123, // 39613a32023e4def standard_fabric_dirt_secmo
    0x785165073e93d094, // 0801d2ce0fa5e5e0 normal
    0x78dc0316b9eb3471, // a4df980a1c65fdbe ped_standard_muv
    0x7936722fa5ec24fd, // d6dba265fd10bc2b standard_dirt
    0x7ba78d564d9df2d0, // ours, standard_tnt with other words (rtultra/paint.rs)
    0x7d12bc419e4a9731, // dd002690745ec22d weapon_standard_anisotropy
    0x7d5c3f3139ae7550, // 32eae53ef2498b71 ped_slod_constant_tint
    0x7da52192dfe561b9, // eb62e8e10b72f527 standard_2lyr_doublesided_secmo
    0x7ff7648b0c2e9e35, // 3be66cd8abe8095d standard_2lyr_doublesided
    0x800804f3a383c8b1, // 1d85ce5cf0645144 standard_foliage
    0x80d040f003129279, // c3cb00c582d26394 prop_batch_slod_regiontint
    0x80f58a5551567bd5, // 1351f0efaa452416 standard_doublesided_dirt_secmo
    0x8149bb5719046465, // 44a9625f01769f33 shader_binning_utils:CS_DummyResolve_21a3730e
    0x8507964ef33026a6, // d2c52fcd936985b4 ped_standard_muv_secmo
    0x857dfe49b330d8df, // 51b4b1881981e654 standard_fur
    0x86985abaf3c10e1c, // e79dd4bd900b4200 terrain_lod_grass_wetness
    0x876cc73313b315e8, // 5b07cf102c5fb661 standard_inst_ground
    0x87cf0cec1e79ca41, // 02af016b81284952 standard_vehicle_2lyr_tyre_inst_lod
    0x8903d19822abc11b, // 203f78efece5bbdf ped_standard_lod_head
    0x894eef2ac1b6d952, // 50949ebfee9eb51d ped_standard_muv_diffraction_secmo
    0x8b49d496b929572c, // fc40d61585d7a20a standard_iridescence
    0x8b8998ebeea7b1e5, // 26fbf87d883e1381 ped_standard_muv_diffraction
    0x8b95422329c6cf58, // a1266cc7391ae0d6 ped_standard_head
    0x8b9a686394b19637, // b967e77f0832eab9 standard_emissive_animated_3lyr
    0x8bf8bd1157032ef8, // 88d648c905124388 standard_cutout_hbb_ground
    0x8df65ce8b8722b52, // c0b9134fa622f802 standard_hair_accessory
    0x8ead7f816d4f3a85, // 291be4e50b1272f1 trees_standard
    0x8ef717a2bb27df39, // 7e23fb9a6be471fa normal_spec_um_inst
    0x8f10232fc24a2128, // 29b2a8ec6424f269 standard_pv_v2
    0x8f6f8ddef17cb4cd, // 1c13258774db7662 standard_uber_vto_dfm
    0x909e61d001f9991d, // 154b14f2e16015a1 signs_emissive_inst
    0x9167f33306fdeb0d, // 5904bb0bd887a152 standard_diffraction
    0x9421c2edc53339a1, // b42133da5f18f92a normal_spec_detail_tnt
    0x94558289cbee2a4e, // 29cc57bb8d704fdc standard_with_fur
    0x94941152b6460270, // bff3758517ad9142 hair_bvh_resolve
    0x955ca684c4010536, // 788d85601b22821f standard_vehicle_2lyr_clearcoat
    0x9572ef21a1709853, // 7514cdc54e3c9502 standard_uber_4lyr_spx_dm_hbb
    0x9583887e3d63839e, // 9e88ce6227492d86 standard_uber_4lyr_pxm_uv3
    0x95ab97d77ae76de6, // de314b30ec34ee35 ped_standard_cutout
    0x95adf823c4a99926, // 8a13d3da7f64b8d1 ped_standard_muv_emissive
    0x95c9925f0be7f272, // 517535025e084ebd standard_uber_4lyr_dpm_dm_hbb_uv3
    0x96e336324f993687, // 7477b30d3a90be1a standard_vehicle_2lyr_reflector_prop
    0x96f227cb3b8fc5fe, // e30d21f0d7cc0880 standard_uber_4lyr_dpm_dfm_dm_hbb
    0x983370a51bf8bd3d, // f170f74128b85209 signs_emissive
    0x98f1402a6c74a1bf, // b24ff5260e7c73cd standard_4lyr_pxm
    0x994c182a53e9c24b, // 9211a9c1bb57341b weapon_muv_iridescence
    0x99c85dbf46e24e93, // c896e7b54e00286a ped_standard_blendshape
    0x9abebf035b6600f2, // dfeef669b85178f5 spec_tnt
    0x9b1b39d61878b037, // c11581d638466192 standard_3lyr_ground
    0x9b59ceb6d7d05575, // cf9bc2ab0b87e572 standard_3lyr_secmo
    0x9c845635c69874d1, // 811ec8279c97c1f6 standard_lod
    0x9ddcdf9a20405341, // 515371262d6da9f5 standard_dirt_cutout_secmo
    0x9de9ad09419bb29d, // 4f0d3d0c96a754f7 standard_dirt_tntvar
    0x9e107f7c4be22509, // a62731e90739f195 ped_standard_muv_blendshape
    0x9e2ddf8e3739553c, // db40744873920422 standard_vehicle_2lyr_secmo
    0x9e7c9227e5b5499d, // ce4aa8c4600d85c5 standard_cutout_hbb
    0x9f011fd6f43137f4, // c8d82097d68afeae standard_2lyr_secmo
    0x9fd0a98e3a7e84b6, // f0ded3c8f537287b standard_emissive_animated_3lyr_inst
    0xa005589523d3e55e, // 891bd7a5134bf22d standard_clearcoat_flakes
    0xa133b7f8fd941f6b, // d5ef4f2bb16d9fa3 prop_batch_lod
    0xa2008d789d4550af, // 7c8010dfa98a4a9e prop_batch_standard_fabric
    0xa24ef4563af24d0d, // 649850fad69f9228 trunk_wind
    0xa2bde12502ebd7e1, // c985aaf507dd3152 standard_anisotropy_dirt
    0xa440f428a955df94, // f606667fe7c6b893 emissivenight
    0xa56792bf256dfa24, // 9b1235ce3bb3d161 reflect_inst
    0xa582000deae61a48, // a2d880ad5dea1f45 ped_standard_muv_anisotropy_sheen_secmo
    0xa6206a519b2a960f, // 3ad0a1c1e5f591d2 standard_tnt
    0xa64cbf4a60433653, // 1c268875ec1ae9b3 standard_4lyr
    0xa6a13ac967f2a886, // b1b90a2b3a76dbaa standard_anisotropy_secmo
    0xa6a76776e58d5a65, // 4e0e2e2be4aec51c ped_standard_lod_cloth
    0xa78cab13195fd309, // 909600eff697581d normal_reflect_inst
    0xa83c40da058ded6e, // d5784d991f3164ab ped_standard_muv_iridescence_secmo
    0xa93e95809e7b0161, // 7e39630e36c59e15 standard_inst_dynamictint
    0xaadfa7c7f496f45a, // 64291515aee9dee9 standard_dpm
    0xabdb15e16a79abd0, // 157d961dc763b8a4 standard_clearcoat
    0xac93e2467bf8b3df, // 5d061e6aed59c57d trees_standard_vehicle_clip_wind
    0xaf6f27c29d124cce, // c898bcae5656e417 standard_batch
    0xafb0e10e0410a2e2, // 40769e6c239f937d standard_4lyr_ground
    0xb0067985b3dac252, // 687a6c8dbd8d7389 trees
    0xb11f75dcdb45b393, // ours, standard_tnt with other words (rtultra/paint.rs)
    0xb13ef56bec8dbbaa, // 2cc6decf9a73aedd standard_inst
    0xb1a71f480e3c8110, // 5068b601735705a4 standard_lod_ground
    0xb28bf80ac9fd685b, // ours, standard_tnt_pxm with other words (rtultra/paint.rs)
    0xb3392e32eab4c328, // 7658f1433b3ee4b8 prop_batch_2lyr_cutout_hbb
    0xb3915fc56e4bd9ec, // 41819a1d0f885f45 ped_standard_face_mask
    0xb434ae51d9cebe45, // 0bcea570530f53d9 emissive_speclum
    0xb4a114ef80b29c46, // 249d03a504be80d3 standard_4lyr_secmo
    0xb5064402ef03007a, // 3d7af3f375b862bd standard_vehicle_2lyr_wheel_inst
    0xb514abff95cde026, // 0efa55e3d4952b26 standard_2lyr
    0xb52ae3ac8426b4d3, // ffa23aec3187f880 standard_fabric
    0xb59109a75a4821d9, // 5d4ad8bda6371f79 standard_dirt_pxm_ground
    0xb6283d7db5754e6c, // afca4e7816c70b95 standard_uber_4lyr_pxm
    0xb809263beb22e0a4, // 326652d23fe73e99 standard_4lyr_pxm_ground
    0xb85f1593d0313f30, // 091c5b9715bf60ca standard_tntvar
    0xb8cab324a85efda2, // 3cf8a8fc81e6458d standard_fabric_pxm
    0xbafa9c52d6708340, // 869415c2d19e36f6 standard_vehicle_2lyr_decal
    0xbb74e129e71b9677, // c8a92fb86f31447f trees_standard_wind
    0xbbb402a4d39d81c5, // aae143ad4554b35b standard_uber_2lyr_pxm_hbb
    0xbc566e5caa8a1c9f, // 7dcd3a412a157e2c terrain_slod
    0xbd7aa58c78199c53, // 72ffc690df101ebb dirt_normal_tnt
    0xbd95c58993393f38, // 3b741eb770b99f1f ped_standard
    0xbdae66bee4fad7af, // f655d7219b8023ec spec
    0xbf4f59b0e4895f0b, // 64ccfcf6dbda1152 standard_uber_4lyr_mud_dm_hbb
    0xbffdcac42263d905, // 5f8cf29b763648eb standard_2lyr_roadsign
    0xc0190c6452487d3a, // d69f75770edf6e01 standard_pxm_interior
    0xc1039fd530317bc4, // 501f0865fdf45dfd ped_standard_lod_muv_cutout
    0xc2051b17b5032908, // 2208774ed8919ab6 standard_with_fur_ground
    0xc2dca9e56af10b6f, // c60f282e136b76c7 ped_standard_emissive_layer
    0xc2e50dc0cc73cbba, // 1f8e2bb1d26f9a53 standard_fabric_dirt
    0xc4b5f9e41fd17600, // ours, standard_tnt with other words (rtultra/paint.rs)
    0xc4dbc529978f7fad, // f447e1cda168409b standard_cloth_secmo
    0xc5fa1a89985dd0d7, // 7f4ef84f10ee483b prop_batch_dirt_pxm
    0xc63c348aee308b17, // 0aed4662a44cdf61 cloth_normal_spec
    0xc728a07000ded454, // a60f2ec7c2ff300b standard_uber_4lyr_mud_dm_hbb_uv3
    0xc79c63c07f0d6dd2, // 6ce22dd14d876fc0 standard_cutout_hbb_secmo
    0xc88be9ea87315c5f, // b2a79b56df1b85a1 standard_bumpoffset
    0xc912612fac6ce3df, // 51340b4703f0e042 standard_vehicle_2lyr_signs
    0xc9425650a8f4c654, // 9baa27bb65889d34 standard_emissive_layer_dirt
    0xc951e97738e10498, // a438ee47aaa88b91 weapon_garment_2lyr
    0xca0a758122ee309c, // 345cd62173c375c7 prop_batch_doublesided_um_wind
    0xca4c0b61b465a440, // dd18ab2b9c21b361 ped_standard_lod
    0xcb457eb8de5af8d1, // 11bb63dffff08dcc standard_3lyr_pxm_ground
    0xccbb4d336bf4ba06, // 38a52b258e5d26bb standard_emissive_animated
    0xd0c804f263779973, // 0f1395e5942ca3b2 ped_standard_muv_blendshape_cutout
    0xd0dab12c5e1fb4f9, // 55858df1827ed9d0 weapon_muv_anisotropy_sheen
    0xd0f45881ab60125f, // 848707be5ef2843c standard_fabric_anisotropy_secmo
    0xd119b1ea9d949686, // e5fca2b95c853817 standard_clearcoat_glints
    0xd18f3b2d74050e85, // dffafa6052629c85 prop_batch
    0xd203aa37399fdc85, // bd232dec3bec4319 prop_batch_dirt_um_wind
    0xd50d333ac9dfbe73, // 6a19b6c520023886 weapon
    0xd58a07975351c334, // 09a142d26deecbba standard_uber_4lyr_pxm_hbb_fixuv1
    0xd5ba791533bf1c97, // 97c8165dc4f77bea standard_uber_4lyr_pxm_hbb
    0xd6cc1660cad4580d, // 721c6b98cc129aa5 horse_standard_hair
    0xd859212fdbb5664f, // fc0dcb1f5312423f ped_standard_muv_iridescence
    0xd97388e94ca1308e, // 0c0120fcb5aac198 standard_doublesided_dirt
    0xdafdbdf8e2dd0800, // 27f379458a4387e7 standard_dirt_tntvar_ground
    0xdb03a41698ce4eb6, // 65080b29d91a422f ped_standard_eye_emissive
    0xdc333f40c958db7d, // 537522c620805a34 standard_pxm
    0xdd1b07c54736540a, // 6ecb5deb3af40c9c ped_standard_emissive_layer_secmo
    0xdd8c14410d92d8de, // 02f7c70b1180ad08 standard_damagemodel
    0xddb8ba3a925ad43e, // ed9df95f1d43fd4f standard_clearcoat_flakes_specw
    0xe35aa4f65e6e620f, // 79e8f0811d07f017 weapon_slod_tint
    0xe3f2d5a0372f1278, // d6e3a104264dd4c6 ped_standard_eye
    0xe43d2a7a735246f5, // d9c73fe683ef7785 standard_window_ground
    0xe4ce453a30b676ce, // 5f534ee8ed14f12f default_detail_inst
    0xe4ed78229d1a322e, // 389d2a50fc6e6018 normal_um_inst
    0xe621a59d4089f7bb, // 71961bdd346c45f8 cpv_only
    0xe7c4e62a5fd65cb0, // 8dfdf0d1c35ecea8 trees_lod
    0xea91968e8be8763f, // 49c9aea86d416b02 standard_rdp
    0xeba0b6052918f0ab, // 1cc4a387e7ab270f standard_uber_vto
    0xec0172e63d7f548e, // 1e05feba773151c1 standard_uber_4lyr
    0xec9d7049d5b921b0, // 48654f1a6ce7f688 ped_standard_eye_cap_decal
    0xed4ca34ace7d24fa, // 2ab2457ed7617293 normal_detail
    0xed8c2ad68e2feb4d, // a664ce85c7ed8514 standard_wrinkle
    0xee3c44ea2e22647f, // 7364921ed673344b ped_standard_secmo
    0xee99213ecd4df950, // cea6cddd5326f6f0 standard_glints_dirt
    0xef234a501de2ce52, // 4eaca33ef0b5c5ac standard_vehicle_interior_2lyr
    0xf0a47d910d0ec4a6, // 9898a993d4896967 standard_uber_4lyr_uv3
    0xf16af18730c0ca72, // 92646708c3651a59 standard_interior
    0xf2ecef4b839b820f, // 65e3b4b0759b4d0a ped_standard_cloth
    0xf38f67c55361dfde, // cfb21609d5f6a845 ped_standard_iridescence
    0xf3f434adcc04ce19, // 6debf18bceee5f8d standard_dirt_ground
    0xf4264c7afbe6316d, // 44a63aac0ea89a86 standard_particle
    0xf45c13ba780b8d00, // 7f05ddab771799a9 billboard_nobump
    0xf48749f9a9bd8ab9, // e1a6549a4718256b standard_emissive_layer_pxm
    0xf4df4005bcfdab21, // 3fa1fda35402c93f ped_standard_skin
    0xf549ca90d12573eb, // a57b5ad32276f8c0 standard_4lyr_iridescence
    0xf5743add56c33380, // 07c6ecf2f7ff4e69 standard_uber_4lyr_dfm_dm_hbb
    0xf61c4e7133ac868c, // 36bcbae3c6ee20b3 ped_standard_skin_tattoo_bake
    0xf6958878de8d5e46, // 52b84c47ea411af2 standard_vehicle_emissive_animated_bones
    0xf70d4af19465dad5, // 0b3d156291158496 prop_batch_slod_regiontint_cpv
    0xf877cfc3b6429c8c, // feb207119a4a496c standard_vehicle_2lyr_prop_secmo
    0xf9bf4cc701aa429f, // dbdf9f9df42b2c69 standard_uber_4lyr_spx_dm_hbb_uv3
    0xf9d51fb15474e5e1, // ad66a7c4bb2a77d9 standard_vehicle_interior_2lyr_decal
    0xfb0f6fc49c0dd81f, // 12277d3fe5b09f57 cutout_fence_inst
    0xfc61b537c41d7a10, // f32e9279590aa073 standard_vehicle_2lyr_prop
    0xfcff4dbf2d0bca17, // 05b939a0705f27ed standard_anisotropy
    0xfe268d18590fd3b4, // ab19eae07e101c34 standard_dynamictint
    0xffd04237493b3387, // 06989306fb3b54c2 prop_batch_dirt
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_are_in_order() {
        assert!(PROGRAMS.is_sorted());
    }

    /// The programs' containers are not in the tree: `LARP_LEVEL_PROGRAMS` is a folder of them. Every one of ours gets
    /// the street's levels, translates, and the validator takes it.
    #[test]
    fn the_programs_translate_and_validate() {
        use crate::emit;
        let Ok(dir) = std::env::var("LARP_LEVEL_PROGRAMS") else { return };
        let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "dxbc") && std::env::var("LARP_LEVEL_ONLY").ok().is_none_or(|n| f.to_string_lossy().contains(n.as_str()))).collect();
        all.sort();
        let part: usize = std::env::var("LARP_LEVEL_PART").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        emit::set_host_native_16bit(true);
        emit::set_host_nvidia_windows(true);
        emit::set_host_max_wave(32);
        emit::set_host_nvidia(true);
        emit::set_view_heap_limit(999_999);
        emit::set_view_title_limit(1_000_000 - (2 + (1 << 17) + (1 << 18)));
        let run = move || {
            let mut validator = emit::validator::Validator::load(emit::validator::Validator::default_path().as_deref()).expect("the validator");
            let (mut bad, mut n) = (0, 0);
            for file in all {
                let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                if std::env::var("LARP_LEVEL_ONLY").is_ok_and(|n| !name.contains(n.as_str())) {
                    continue;
                }
                let data = std::fs::read(&file).unwrap();
                let native = emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
                let key = emit::code_key(&native.code);
                if !takes(key) {
                    continue;
                }
                n += 1;
                let mut p = ir::build(&native.patched_code(), native.wave64, native.vgprs).unwrap();
                let size: usize = p.blocks.iter().map(|b| b.insts.len()).sum();
                let done = put(&mut p);
                println!("{name} {key:016x} of {size}: {done:?}");
                if n % part == 0 && done.is_ok() {
                    let shader = emit::translate(&data).map_err(|e| format!("{e:?}"));
                    match shader {
                        Ok(s) => {
                            let valid = validator.validate(&mut s.dxil.clone());
                            println!("  dxil {} valid {valid:?}", s.dxil.len());
                            bad += usize::from(valid.is_err());
                            if let Ok(to) = std::env::var("LARP_LEVEL_OUT") {
                                std::fs::write(format!("{to}/{key:016x}.dxil"), &s.dxil).unwrap();
                            }
                        }
                        Err(e) => {
                            println!("  !! {}", &e[..e.len().min(300)]);
                            bad += 1;
                        }
                    }
                }
            }
            println!("{n} programs, {bad} bad");
            assert_eq!(bad, 0);
        };
        // (our own copies of a program: their words as those of a live variant, `LARP_LIVE_DIR/words.txt`)
        let v = std::env::var("LARP_LEVEL_VARIANT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        std::thread::Builder::new().stack_size(256 << 20).spawn(move || emit::with_live_variant(v, run)).unwrap().join().unwrap();
    }

    /// One lane's numbers, from the values a sample reads back to the hit's: a triangle, a ray and pictures' places of our own.
    struct Lane<'a> {
        p: &'a Program,
        k: Known,
        h: Hit,
        set: HashMap<Value, u32>,
        packed: bool,
        /// Whether samples give a made-up smooth picture, else nothing.
        pictures: bool,
        /// The order the packed axes lie in, as the geometry's head has it.
        order: u32,
        corner: [[f32; 3]; 3],
        uv: [[f32; 2]; 3],
        got: std::cell::RefCell<HashMap<Value, Option<u32>>>,
        at: std::cell::RefCell<HashSet<Value>>,
    }

    impl Lane<'_> {
        /// The axes in the order they are packed in: the inverse of what the street's vertex programs do
        /// (`VS_Transform` at 0x7e8: order 0 leaves z, y, x; 1 is x = second, y = third, z = first; else x, y, z).
        fn stored(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
            match self.order {
                0 => [z, y, x],
                1 => [z, x, y],
                _ => [x, y, z],
            }
        }

        fn f(&self, v: Value) -> Option<f32> {
            self.get(v).map(f32::from_bits)
        }

        fn get(&self, v: Value) -> Option<u32> {
            if let Some(x) = self.set.get(&v) {
                return Some(*x);
            }
            if let Some(x) = self.got.borrow().get(&v) {
                return *x;
            }
            if !self.at.borrow_mut().insert(v) {
                return None;
            }
            let x = match (self.k.phi(self.p, v), self.k.inst(self.p, v)) {
                // (the way through all of it: a lane that hit nothing brings zeros or half a sum)
                (Some(f), _) => {
                    let mut all: Vec<Value> = f.args.clone();
                    // (by place: our copies stand beside what they are copies of)
                    all.sort_by_key(|v| self.k.made.get(v).copied());
                    let of = |v: &Value| self.get(*v);
                    all.iter().rev().filter_map(of).find(|x| *x != 0).or_else(|| all.iter().find_map(of))
                }
                (None, Some(i)) => self.run(i, v),
                // (what the program starts with)
                _ => Some(0),
            };
            self.at.borrow_mut().remove(&v);
            self.got.borrow_mut().insert(v, x);
            x
        }

        fn by_register(&self, v: Value) -> bool {
            let (mut seen, mut next) = (HashSet::new(), vec![v]);
            while let Some(v) = next.pop().filter(|v| seen.insert(*v)) {
                if let Some(f) = self.k.phi(self.p, v) {
                    next.extend(&f.args);
                } else if let Some(i) = self.k.inst(self.p, v)
                    && let Fields::Smem { soffset: Operand::Scalar { code, .. }, .. } = i.fields
                {
                    return i.name() == "s_load_dwordx4" && code < 106;
                }
            }
            false
        }

        fn run(&self, i: &Inst, v: Value) -> Option<u32> {
            let which = i.writes.iter().position(|w| w.1 == v)?;
            // (the geometry's buffer may be loaded a second time: the only ones out of a table by a register)
            let ours = |code: u8| {
                (0..4).all(|n| i.read(Reg::S(code + n)) == Some(self.h.geometry[usize::from(n)])) || i.read(Reg::S(code)).is_some_and(|v| self.by_register(v))
            };
            match &i.fields {
                Fields::Smem { base: Operand::Scalar { code, .. }, offset, soffset, .. } if i.name().starts_with("s_buffer") => {
                    let more = match *soffset {
                        Operand::Scalar { code, .. } => i.read(Reg::S(code)).and_then(|v| self.get(v)).unwrap_or(0),
                        _ => 0,
                    };
                    let offset = &offset.wrapping_add(more.cast_signed());
                    let size = self.stored([2.0f32, 3.0, 5.0]);
                    let scale = [size[0] / 65536.0 / 256.0, size[1] / 65536.0 / 256.0, size[2] / 65536.0];
                    if !ours(*code) {
                        return Some((0.75 + 0.01 * (*offset % 64) as f32 + 0.1 * which as f32).to_bits());
                    }
                    Some(match offset + 4 * which as i32 {
                        // three floats every 12 bytes from 0x1000 on; or packed, every 8; the places two floats every 8 from 0x9000 on
                        0 => if self.packed { 2 | 8 << 3 | 0x1000 << 7 } else { 3 | 12 << 3 | 0x1000 << 7 },
                        0xc | 0x10 | 0x14 => 2 | 8 << 3 | 0x9000 << 7,
                        ORDER => self.order,
                        o @ 0x70..=0x78 => scale[(o as usize - 0x70) / 4].to_bits(),
                        _ => 0,
                    })
                }
                Fields::Buffer { rsrc: Operand::Scalar { code, .. }, addr: Operand::Vector { reg, .. }, offen: true, .. } if ours(*code) => {
                    let at = self.get(i.read(Reg::V(*reg))?)?;
                    if at >= 0x9000 {
                        return Some(self.uv.get((at as usize - 0x9000) / 8)?.get(which)?.to_bits());
                    }
                    let at = at.checked_sub(0x1000)?;
                    if !self.packed {
                        return Some(self.corner.get(at as usize / 12)?.get(which)?.to_bits());
                    }
                    let c = self.corner.get(at as usize / 8)?;
                    let [one, two, three] = self.stored([c[0] / 2.0, c[1] / 3.0, c[2] / 5.0]);
                    let (one, two, three) = ((one * 16777216.0) as u32, (two * 16777216.0) as u32, (three * 65536.0) as u32);
                    Some([(two & 255) | one << 8, (two >> 8) | three << 16, 0].get(which).copied()?)
                }
                Fields::Sop { src, .. } => {
                    let of = |n: usize| match *src.get(n)? {
                        Operand::Scalar { code, .. } => self.get(i.read(Reg::S(code))?),
                        ref c => const_of(c),
                    };
                    Some(match i.name() {
                        "s_and_b32" => of(0)? & of(1)?,
                        "s_lshr_b32" => of(0)? >> (of(1)? & 31),
                        "s_lshl_b32" => of(0)? << (of(1)? & 31),
                        "s_mov_b32" => of(0)?,
                        "s_add_i32" | "s_add_u32" => of(0)?.wrapping_add(of(1)?),
                        _ => return None,
                    })
                }
                Fields::Valu(f) => {
                    let raw = |n: usize| match *f.src.get(n)? {
                        Operand::Scalar { code, .. } => self.get(i.read(Reg::S(code))?),
                        Operand::Vector { reg, .. } => self.get(i.read(Reg::V(reg))?),
                        Operand::Const(c @ 240..=247) => Some([0.5f32, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0][usize::from(c - 240)].to_bits()),
                        ref c => const_of(c),
                    };
                    let float = |n: usize| {
                        let x = f32::from_bits(raw(n)?);
                        let x = if f.abs >> n & 1 != 0 { x.abs() } else { x };
                        Some(if f.neg >> n & 1 != 0 { -x } else { x })
                    };
                    let old = || self.f(i.read(i.writes[0].0)?);
                    let n = i.name().trim_end_matches("_f32").trim_end_matches("_legacy");
                    let x = match n {
                        "v_add" => float(0)? + float(1)?,
                        "v_sub" => float(0)? - float(1)?,
                        "v_subrev" => float(1)? - float(0)?,
                        "v_mul" => float(0)? * float(1)?,
                        "v_min" => float(0)?.min(float(1)?),
                        "v_max" => float(0)?.max(float(1)?),
                        "v_fma" | "v_mad" => float(0)?.mul_add(float(1)?, float(2)?),
                        "v_fmac" | "v_mac" => float(0)?.mul_add(float(1)?, old()?),
                        "v_rcp" => 1.0 / float(0)?,
                        "v_rsq" => 1.0 / float(0)?.sqrt(),
                        "v_sqrt" => float(0)?.sqrt(),
                        "v_cndmask_b32" => {
                            let on = match *f.src.get(2)? {
                                Operand::Scalar { code, .. } => i.read(Reg::S(code)).and_then(|v| self.get(v)),
                                _ => None,
                            };
                            return if on == Some(1) { raw(1) } else { raw(0).or_else(|| raw(1)) };
                        }
                        "v_cmp_eq_u32" => return Some(u32::from(raw(0)? == raw(1)?)),
                        "v_mov_b32" | "v_readlane_b32" | "v_readfirstlane_b32" => return raw(0),
                        "v_sin" => (float(0)? * std::f32::consts::TAU).sin(),
                        "v_cos" => (float(0)? * std::f32::consts::TAU).cos(),
                        "v_fract" => float(0)?.rem_euclid(1.0),
                        "v_and_b32" => return Some(raw(0)? & raw(1)?),
                        "v_lshrrev_b32" => return Some(raw(1)? >> (raw(0)? & 31)),
                        "v_bfe_u32" => return Some(raw(0)? >> raw(1)? & ((1 << raw(2)?) - 1)),
                        "v_bfe_i32" => return Some(((raw(0)? >> raw(1)?) << (32 - raw(2)?)).cast_signed().wrapping_shr(32 - raw(2)?).cast_unsigned()),
                        "v_bfi_b32" => return Some(raw(0)? & raw(1)? | !raw(0)? & raw(2)?),
                        "v_lshl_or_b32" => return Some(raw(0)? << raw(1)? | raw(2)?),
                        "v_mad_u32_u24" => return Some(raw(0)? * raw(1)? + raw(2)?),
                        "v_cvt_f32_u32" => raw(0)? as f32,
                        "v_cvt_u32_f32" => return Some(float(0)? as u32),
                        "v_trunc" => float(0)?.trunc(),
                        "v_rndne" => float(0)?.round_ties_even(),
                        _ => return None,
                    };
                    let x = x * [1.0, 2.0, 4.0, 0.5][usize::from(f.omod & 3)];
                    Some(if f.clamp { x.clamp(0.0, 1.0) } else { x }.to_bits())
                }
                // (a picture of our own: smooth waves of the place)
                Fields::Image { addr, .. } if self.pictures && i.name().starts_with("image_sample") => {
                    let regs: Vec<u8> = addr.iter().flat_map(|a| if let Operand::Vector { reg, dwords } = *a { reg..reg + dwords } else { 0..0 }).collect();
                    let first = if i.name() == "image_sample_d" { 4 } else { 0 };
                    let [u, v] = [0, 1].map(|n| regs.get(first + n).and_then(|r| self.f(i.read(Reg::V(*r))?)));
                    let (u, v, n) = (u?, v?, which as f32);
                    Some((0.5 + 0.3 * (1.3 * u + 0.7 * v + n).sin() + 0.1 * (2.1 * v - u * n).cos()).to_bits())
                }
                _ => None,
            }
        }
    }

    /// Where the way `from + s * d` meets the triangle's plane, as the two barycentrics.
    fn meets(o: [f64; 3], e1: [f64; 3], e2: [f64; 3], from: [f64; 3], d: [f64; 3]) -> [f64; 2] {
        let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let s: [f64; 3] = std::array::from_fn(|i| from[i] - o[i]);
        let h = cross(d, e2);
        let a = dot(e1, h);
        let q = cross(s, e1);
        [dot(s, h) / a, dot(d, q) / a]
    }

    /// The axes against real neighbours: rays a pixel apart at the triangle, and how far apart they are in the picture.
    #[test]
    fn the_axes_are_what_neighbours_would_say() {
        use crate::emit;
        let Ok(dir) = std::env::var("LARP_LEVEL_PROGRAMS") else { return };
        let run = move || {
            let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "dxbc") && std::env::var("LARP_LEVEL_ONLY").ok().is_none_or(|n| f.to_string_lossy().contains(n.as_str()))).collect();
            files.sort();
            let (mut tried, mut worst, mut silent, mut compared) = (0, 0.0f64, 0, 0);
            let only = std::env::var("LARP_LEVEL_ONLY").ok();
            for file in files {
                let native = emit::translated_program(&crate::Container::parse(&std::fs::read(&file).unwrap()).unwrap()).unwrap();
                if !takes(emit::code_key(&native.code)) {
                    continue;
                }
                let mut p = ir::build(&native.patched_code(), native.wave64, native.vgprs).unwrap();
                let known = Known::of(&p);
                let Some(sum) = p.blocks.iter().flat_map(|b| &b.insts).find(|i| i.name() == "v_add_f32" && valu(i).is_some_and(|v| literal(v, SEVEN))).and_then(written) else { continue };
                let Ok(of) = hit(&p, &known, sum) else { continue };
                // The title's own constants on top of a sample's level (3 on some of people's): the slopes are to be 2^that wider.
                let mut wider = HashMap::new();
                for i in p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.name() == "image_sample_l") {
                    let Fields::Image { addr, .. } = &i.fields else { continue };
                    let Some(Operand::Vector { reg, dwords }) = addr.last().copied() else { continue };
                    if let Some(Some(Some(more))) = i.read(Reg::V(reg + dwords - 1)).map(|v| level(&p, &known, v, sum)) {
                        wider.insert(i.machine.offset, f64::from(f32::from_bits(more).exp2()));
                    }
                }
                if put(&mut p).is_err() {
                    continue;
                }
                let after = Known::of(&p);
                let mut said = 0;
                for n in 0..8u32 {
                    // A triangle, a camera at 0, a mirror at `from`, the ray on to a point of the triangle.
                    let r = |i: u32| f64::from((n * 97 + i * 57 + 13) % 101) / 101.0;
                    let corner = [[r(1) as f32 * 1.9, r(2) as f32 * 2.9, r(3) as f32 * 4.9], [r(4) as f32 * 1.9, r(5) as f32 * 2.9, r(6) as f32 * 4.9], [r(7) as f32 * 1.9, r(8) as f32 * 2.9, r(9) as f32 * 4.9]];
                    let uv = [[r(10) as f32, r(11) as f32], [r(12) as f32 + 1.0, r(13) as f32], [r(14) as f32, r(15) as f32 + 2.0]];
                    let rows = [[0.0f64, -1.5, 0.0], [1.2, 0.0, 0.0], [0.0, 0.0, 1.0]];
                    let world = |c: [f32; 3]| -> [f64; 3] { std::array::from_fn(|i| (0..3).map(|j| rows[i][j] * f64::from(c[j])).sum()) };
                    let w = corner.map(world);
                    let less = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| a[i] - b[i]) };
                    let (e1, e2) = (less(w[1], w[0]), less(w[2], w[0]));
                    let bary = [0.3f64, 0.4];
                    let q: [f64; 3] = std::array::from_fn(|i| w[0][i] + e1[i] * bary[0] + e2[i] * bary[1]);
                    // (all at the triangle's place: the ray comes from any side)
                    let mut d = [r(16) - 0.5, r(17) - 0.5, r(18) - 0.5];
                    let len = d.iter().map(|x| x * x).sum::<f64>().sqrt();
                    d.iter_mut().for_each(|x| *x /= len);
                    if n >= 4 {
                        // Grazing: the same way, bent to the triangle's plane but for a tenth to a fiftieth.
                        let up = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
                        let one = |a: [f64; 3]| -> [f64; 3] { let l = a.iter().map(|x| x * x).sum::<f64>().sqrt(); a.map(|x| x / l) };
                        let up = one(up);
                        let off: f64 = (0..3).map(|i| up[i] * d[i]).sum();
                        let flat = one(std::array::from_fn(|i| d[i] - off * up[i]));
                        let slant = [0.1, 0.05, 0.03, 0.02][n as usize - 4];
                        d = std::array::from_fn(|i| flat[i] * (1.0f64 - slant * slant).sqrt() + up[i] * slant);
                    }
                    let (t, from, angle) = (20.0f64, [3.0f64, 4.0, 12.0], 0.0004f64);
                    // The camera looks along z: the pixel is 12 / 13 off its middle.
                    let wide = angle * (13.0 + t) * (12.0f64 / 13.0).powf(1.5);

                    let h = of.clone();
                    let mut set = HashMap::new();
                    let bits = |x: f64| (x as f32).to_bits();
                    set.insert(h.bary[0], bits(bary[0]));
                    set.insert(h.bary[1], bits(bary[1]));
                    set.insert(h.t, bits(t));
                    for i in 0..3 {
                        set.insert(h.ray[i], bits(d[i]));
                        set.insert(h.from[i], bits(from[i]));
                        set.insert(h.corner[i], i as u32);
                        for j in 0..3 {
                            set.insert(h.rows[i][j], bits(rows[i][j]));
                        }
                    }
                    set.extend(h.vertices.iter().map(|&(v, c)| (v, c as u32)));
                    for &(v, axis) in &h.places {
                        set.insert(v, bits(from[axis] + t * d[axis]));
                    }
                    // Our angle: the one load of ours at 0x10.
                    for i in p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.machine.offset >= OURS && i.name() == "s_buffer_load_dword") {
                        if matches!(i.fields, Fields::Smem { offset: ANGLE, .. }) {
                            set.insert(i.writes[0].1, bits(angle));
                        }
                    }
                    // Where the camera looks: the third of each row, out of our loads at 0x18 (first and last of four) and 0x30.
                    for i in p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.machine.offset >= OURS && i.name().starts_with("s_buffer_load_dword")) {
                        match i.fields {
                            Fields::Smem { offset: 0x18, .. } => i.writes.iter().for_each(|w| { set.insert(w.1, 0); }),
                            Fields::Smem { offset: 0x30, .. } => { set.insert(i.writes[0].1, 1.0f32.to_bits()); }
                            _ => {}
                        }
                    }
                    // Every order of the packed axes, and three floats (what lies at the order's place is then something else).
                    let (packed, order) = (n % 4 != 3, if n % 4 == 3 { 0x3F9D_70A5 } else { n % 4 });
                    let lane = Lane { p: &p, k: after.clone(), h, set, packed, pictures: false, order, corner, uv, got: Default::default(), at: Default::default() };
                    // Real neighbours: the way's own two sides, a pixel's width off, on the triangle's plane.
                    let side = if d[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                    let s1 = cross(d, side);
                    let l = s1.iter().map(|x| x * x).sum::<f64>().sqrt();
                    let s1 = s1.map(|x| x / l);
                    let s2 = cross(d, s1);
                    let near = [s1, s2].map(|s| {
                        let start: [f64; 3] = std::array::from_fn(|i| q[i] + s[i] * wide - d[i]);
                        let b = meets(w[0], e1, e2, start, d);
                        [b[0] - bary[0], b[1] - bary[1]]
                    });
                    for i in p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.name() == "image_sample_d") {
                        let Fields::Image { addr, .. } = &i.fields else { continue };
                        let Some(Operand::Vector { reg, .. }) = addr.first().copied() else { continue };
                        let v: Vec<Value> = (0..6).filter_map(|n| i.read(Reg::V(reg + n))).collect();
                        let Some(g) = v[..4].iter().map(|v| lane.f(*v).map(f64::from)).collect::<Option<Vec<f64>>>() else { continue };
                        let more = wider.get(&i.machine.offset).copied().unwrap_or(1.0);
                        let g: Vec<f64> = g.iter().map(|x| x / more).collect();
                        // (which programs say nothing, with LARP_LEVEL_ONLY)
                        if only.is_some() && n == 0 {
                            println!("{} {:#x} {:?}", file.file_stem().unwrap().to_string_lossy(), i.machine.offset, v.iter().map(|v| lane.f(*v)).collect::<Vec<_>>());
                        }
                        // The place's own slopes by both barycentrics, from the program's first run with them moved.
                        // (either way along each, the one nearest to ours: a tile's place jumps where the tiles meet, others bend)
                        let toward = |n: usize, h: f64| -> Option<[f64; 2]> {
                            let mut lane = Lane { p: &p, k: after.clone(), h: of.clone(), set: lane.set.clone(), packed, pictures: false, order, corner, uv, got: Default::default(), at: Default::default() };
                            let old = [lane.f(v[4])?, lane.f(v[5])?];
                            lane.got.borrow_mut().clear();
                            lane.set.insert(lane.h.bary[n], bits(bary[n] + h));
                            let e = [e1, e2][n];
                            for (place, axis) in lane.h.places.clone() {
                                lane.set.insert(place, bits(from[axis] + t * d[axis] + h * e[axis]));
                            }
                            let new = [lane.f(v[4])?, lane.f(v[5])?];
                            Some([f64::from(new[0] - old[0]) / h, f64::from(new[1] - old[1]) / h])
                        };
                        let ways = |n: usize| [0.015625, -0.015625].map(|h| toward(n, h));
                        let ([Some(a0), Some(a1)], [Some(b0), Some(b1)]) = (ways(0), ways(1)) else { continue };
                        if a0.iter().chain(&b0).all(|x| x.abs() < 1e-3) {
                            continue;
                        }
                        // The same ellipse: J J^T of ours and of the neighbours'.
                        let shape = |x: [f64; 2], y: [f64; 2]| [x[0] * x[0] + y[0] * y[0], x[0] * x[1] + y[0] * y[1], x[1] * x[1] + y[1] * y[1]];
                        let ours = shape([g[0], g[1]], [g[2], g[3]]);
                        let (off, theirs) = [(a0, b0), (a0, b1), (a1, b0), (a1, b1)]
                            .map(|(a, b)| {
                                let to = |s: [f64; 2]| [s[0] * a[0] + s[1] * b[0], s[0] * a[1] + s[1] * b[1]];
                                let theirs = shape(to(near[0]), to(near[1]));
                                (ours.iter().zip(&theirs).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / (theirs[0] + theirs[2]), theirs)
                            })
                            .into_iter()
                            .min_by(|a, b| a.0.total_cmp(&b.0))
                            .unwrap();
                        said += 1;
                        if off > 0.03 {
                            println!("{} {n} at {:#x}: {off:.4} ours {ours:?} theirs {theirs:?}", file.file_stem().unwrap().to_string_lossy(), i.machine.offset);
                        }
                        worst = worst.max(off);
                        compared += 1;
                    }
                }
                tried += 1;
                silent += usize::from(said == 0);
            }
            println!("{tried} programs, {silent} without a sample that could be followed, {compared} samples compared, worst {worst:.4}");
            assert!(only.is_some() || compared > 100);
            assert!(worst < 0.05);
        };
        std::thread::Builder::new().stack_size(256 << 20).spawn(run).unwrap().join().unwrap();
    }

    /// The turn of the normal on a leaf (`leaf_quad`) against real neighbours: the sum of the squares over two pixels at right angles.
    #[test]
    fn a_leaf_turns_as_neighbours_would_say() {
        use crate::emit;
        let Ok(dir) = std::env::var("LARP_LEVEL_PROGRAMS") else { return };
        let run = move || {
            let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.to_string_lossy().contains("trees")).collect();
            files.sort();
            let (mut tried, mut compared, mut worst) = (0, 0, 0.0f64);
            for file in files {
                let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                let native = emit::translated_program(&crate::Container::parse(&std::fs::read(&file).unwrap()).unwrap()).unwrap();
                let mut p = ir::build(&native.patched_code(), native.wave64, native.vgprs).unwrap();
                let known = Known::of(&p);
                let sum = p.blocks.iter().flat_map(|b| &b.insts).find(|i| i.name() == "v_add_f32" && valu(i).is_some_and(|v| literal(v, SEVEN))).and_then(written);
                let (Some(sum), Some(nine)) = (sum, leaf_quad::nine(&p)) else { println!("{name}: no nine words"); continue };
                let h = hit(&p, &known, sum).unwrap();
                let words: Vec<(Value, [usize; 3])> = nine.iter().map(|(n, at)| (*n, at.map(|(b, i)| p.blocks[b].insts[i].machine.offset))).collect();
                let done = put(&mut p);
                println!("{name}: {done:?}");
                if done.unwrap().leaf.is_none() {
                    continue;
                }
                tried += 1;
                let after = Known::of(&p);
                let word = |at: usize| p.blocks.iter().flat_map(|b| &b.insts).find(|i| i.machine.offset == at).filter(|i| i.name() == "v_mov_b32").and_then(|i| i.read(Reg::V(1))).unwrap();
                for n in 0..12u32 {
                    let r = |i: u32| f64::from((n * 97 + i * 57 + 13) % 101) / 101.0;
                    let corner: [[f32; 3]; 3] = std::array::from_fn(|c| std::array::from_fn(|j| (r(1 + 3 * c as u32 + j as u32) * [1.9, 2.9, 4.9][j]) as f32));
                    let uv = [[r(10) as f32, r(11) as f32], [r(12) as f32 + 1.0, r(13) as f32], [r(14) as f32, r(15) as f32 + 2.0]];
                    let less = |a: [f32; 3], b: [f32; 3]| -> [f64; 3] { std::array::from_fn(|i| f64::from(a[i]) - f64::from(b[i])) };
                    let (e1, e2) = (less(corner[1], corner[0]), less(corner[2], corner[0]));
                    let bary = [0.3f64, 0.4];
                    let q: [f64; 3] = std::array::from_fn(|i| f64::from(corner[0][i]) + e1[i] * bary[0] + e2[i] * bary[1]);
                    let mut d = [r(16) - 0.5, r(17) - 0.5, r(18) - 0.5];
                    let len = d.iter().map(|x| x * x).sum::<f64>().sqrt();
                    d.iter_mut().for_each(|x| *x /= len);
                    let (t, from, angle) = (20.0f64, [3.0f64, 4.0, 12.0], 0.0004f64);
                    let wide = angle * (13.0 + t) * (12.0f64 / 13.0).powf(1.5);
                    let bits = |x: f64| (x as f32).to_bits();
                    let mut set = HashMap::from([(h.bary[0], bits(bary[0])), (h.bary[1], bits(bary[1])), (h.t, bits(t))]);
                    for i in 0..3 {
                        set.insert(h.ray[i], bits(d[i]));
                        set.insert(h.from[i], bits(from[i]));
                        set.insert(h.corner[i], i as u32);
                        (0..3).for_each(|j| { set.insert(h.rows[i][j], bits(f64::from(u32::from(i == j)))); });
                    }
                    set.extend(h.vertices.iter().map(|&(v, c)| (v, c as u32)));
                    for i in p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.machine.offset >= OURS && i.name().starts_with("s_buffer_load_dword")) {
                        match i.fields {
                            Fields::Smem { offset: ANGLE, .. } if i.name() == "s_buffer_load_dword" => { set.insert(i.writes[0].1, bits(angle)); }
                            Fields::Smem { offset: 0x18, .. } => i.writes.iter().for_each(|w| { set.insert(w.1, 0); }),
                            Fields::Smem { offset: 0x30, .. } => { set.insert(i.writes[0].1, 1.0f32.to_bits()); }
                            _ => {}
                        }
                    }
                    let lane = |b: [f64; 2]| {
                        let mut set = set.clone();
                        set.insert(h.bary[0], bits(b[0]));
                        set.insert(h.bary[1], bits(b[1]));
                        Lane { p: &p, k: after.clone(), h: h.clone(), set, packed: false, pictures: true, order: 2, corner, uv, got: Default::default(), at: Default::default() }
                    };
                    let here = lane(bary);
                    let of = |l: &Lane, v: Value| l.f(v).map(f64::from);
                    let ours = words.iter().try_fold(0.0, |s, (_, at)| {
                        let [a, b, c] = at.map(|at| of(&here, word(at)));
                        Some(s + (b? - a?).powi(2) + (c? - a?).powi(2))
                    });
                    let side = if d[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                    let s1 = cross(d, side);
                    let l = s1.iter().map(|x| x * x).sum::<f64>().sqrt();
                    let s1 = s1.map(|x| x / l);
                    let mut theirs = Some(0.0);
                    for s in [s1, cross(d, s1)] {
                        let start: [f64; 3] = std::array::from_fn(|i| q[i] + s[i] * wide - d[i]);
                        let there = lane(meets(corner[0].map(f64::from), e1, e2, start, d));
                        theirs = words.iter().try_fold(theirs.unwrap_or(f64::NAN), |s, (n, _)| Some(s + (of(&there, *n)? - of(&here, *n)?).powi(2)));
                    }
                    match (ours, theirs) {
                        (Some(a), Some(b)) if b > 1e-9 => {
                            compared += 1;
                            worst = worst.max((a / b - 1.0).abs());
                            println!("  {n}: ours {a:.3e} neighbours {b:.3e} {:.3}", a / b);
                        }
                        other => println!("  {n}: {other:?}"),
                    }
                }
            }
            println!("{tried} programs, {compared} compared, worst {worst:.3}");
            assert!(tried == 0 || compared > 0 && worst < 0.15);
        };
        std::thread::Builder::new().stack_size(256 << 20).spawn(run).unwrap().join().unwrap();
    }

    /// What [`hit`] picks, against what the title itself makes of the same values. The corners: where the title weighs a place in the
    /// pictures out of the three, each corner's is weighed by the barycentric it is said to go with. The hit's place: the title's sum is the
    /// one said, on its axis. The rows: the title turns one and the same vector (the normal) with all three of them.
    #[test]
    fn the_hit_is_what_the_title_has() {
        use crate::emit;
        let Ok(dir) = std::env::var("LARP_LEVEL_PROGRAMS") else { return };
        let run = move || {
            let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "dxbc") && std::env::var("LARP_LEVEL_ONLY").ok().is_none_or(|n| f.to_string_lossy().contains(n.as_str()))).collect();
            files.sort();
            let (mut tried, mut bare, mut wrong) = (0, 0, Vec::new());
            for file in files {
                let native = emit::translated_program(&crate::Container::parse(&std::fs::read(&file).unwrap()).unwrap()).unwrap();
                if !takes(emit::code_key(&native.code)) {
                    continue;
                }
                let p = ir::build(&native.patched_code(), native.wave64, native.vgprs).unwrap();
                let k = Known::of(&p);
                let Some(sum) = p.blocks.iter().flat_map(|b| &b.insts).find(|i| i.name() == "v_add_f32" && valu(i).is_some_and(|v| literal(v, SEVEN))).and_then(written) else { continue };
                let Ok(h) = hit(&p, &k, sum) else { continue };
                tried += 1;
                let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                let (bary, t) = ([0.171f32, 0.507], 20.0f32);
                let (ray, from) = ([0.36f32, 0.48, 0.8], [3.0f32, 5.0, 11.0]);
                let uv = [[0.137f32, 0.911], [1.733, 0.271], [0.419, 2.617]];
                let mut set = HashMap::from([(h.bary[0], bary[0].to_bits()), (h.bary[1], bary[1].to_bits()), (h.t, t.to_bits())]);
                for i in 0..3 {
                    set.insert(h.ray[i], ray[i].to_bits());
                    set.insert(h.from[i], from[i].to_bits());
                    set.insert(h.corner[i], i as u32);
                    (0..3).for_each(|j| { set.insert(h.rows[i][j], u32::from(i == j) * 1.0f32.to_bits()); });
                }
                set.extend(h.vertices.iter().map(|&(v, c)| (v, c as u32)));
                let lane = Lane { p: &p, k: k.clone(), h: h.clone(), set, packed: true, pictures: false, order: 2, corner: [[0.5; 3]; 3], uv, got: Default::default(), at: Default::default() };
                let near = |v: Value, x: f32| lane.f(v).is_some_and(|y| (x - y).abs() < 2e-5 * x.abs().max(1.0));
                // The last sum of a weighing is a multiply and add (or a plain sum).
                let sums: Vec<Value> = p.blocks.iter().flat_map(|b| &b.insts).filter(|i| ["v_fma_f32", "v_fmac_f32", "v_mad_f32", "v_mac_f32", "v_add_f32"].contains(&i.name())).filter_map(written).collect();
                // (one of far models has colours only: no corner's place in a picture is ever read)
                sums.iter().for_each(|v| { lane.get(*v); });
                let read = |x: f32| lane.got.borrow().values().any(|v| *v == Some(x.to_bits()));
                let pictures = uv.iter().flatten().any(|x| read(*x));
                bare += usize::from(!pictures);
                for n in (0..2).filter(|_| pictures) {
                    let want = uv[0][n] * (1.0 - bary[0] - bary[1]) + uv[1][n] * bary[0] + uv[2][n] * bary[1];
                    if !sums.iter().any(|v| near(*v, want)) {
                        wrong.push(format!("{name}: corners, {n}"));
                    }
                }
                for &(v, axis) in &h.places {
                    if !near(v, from[axis] + t * ray[axis]) {
                        wrong.push(format!("{name}: place {axis} {:?}", lane.f(v)));
                    }
                }
                // What each number of each row is multiplied with, anywhere.
                let mut with: HashMap<Value, HashSet<Value>> = HashMap::new();
                for i in p.blocks.iter().flat_map(|b| &b.insts) {
                    let pair = product_sum(i).map(|[a, b, _]| [a, b]).or_else(|| {
                        let v = valu(i).filter(|_| i.name().starts_with("v_mul"))?;
                        Some([vgpr(i, v.src.first()?)?, vgpr(i, v.src.get(1)?)?])
                    });
                    if let Some([a, b]) = pair {
                        with.entry(a).or_default().insert(b);
                        with.entry(b).or_default().insert(a);
                    }
                }
                let turned = (0..3).all(|j| {
                    let of = |i: usize| with.get(&h.rows[i][j]).cloned().unwrap_or_default();
                    of(0).iter().any(|v| of(1).contains(v) && of(2).contains(v))
                });
                if !turned {
                    wrong.push(format!("{name}: rows"));
                }
            }
            println!("{tried} programs, {bare} without places in pictures, {} wrong", wrong.len());
            wrong.iter().for_each(|w| println!("  {w}"));
            assert!(wrong.is_empty());
        };
        std::thread::Builder::new().stack_size(256 << 20).spawn(run).unwrap().join().unwrap();
    }
}
