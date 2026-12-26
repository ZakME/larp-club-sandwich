//! The roughness of leaves in a reflection, widened by the turn of the normal to the next pixels of ONE leaf, as the street's is.
//!
//! The street's pixel programs of the trees widen the roughness by how far the normal turns to the pixel right and the pixel below
//! (the rule is in `rough.rs`): nine `ds_swizzle_b32` give each lane the normals of the lanes 0, 1 and 2 of its quad. A quad there is one
//! triangle, whatever the picture shows beside it. The programs for hits have the same words, but their lanes are the points of a list:
//! 51 to 83 % of the neighbours are on another leaf, and the roughness came out .11 too high.
//!
//! Here the normal is made twice more on the hit's own triangle, a pixel further along each of the two axes the module above works out,
//! with the leaf's picture read there too. The nine words then take the hit's own normal and those two, and the title's own
//! words do the rest. (The axes are the longer and the shorter one of what a pixel covers, not right and down: they are a pixel long and
//! at right angles on the screen, so the sum of the two squares is the same.)

use super::*;

/// The lanes the three normals come from: `swizzle(QUAD_PERM, n, n, n, n)`.
const LANES: [u16; 3] = [0x8000, 0x8055, 0x80AA];

/// The nine words, by the normal's three numbers: (the number, where the words for the lanes 0, 1 and 2 are).
pub(super) fn nine(p: &Program) -> Option<Vec<(Value, [(usize, usize); 3])>> {
    let mut found: Vec<(Value, [Option<(usize, usize)>; 3])> = Vec::new();
    for (b, block) in p.blocks.iter().enumerate() {
        for (i, inst) in block.insts.iter().enumerate().filter(|(_, i)| i.name() == "ds_swizzle_b32") {
            let Fields::Ds { addr: Some(Operand::Vector { reg, .. }), offset0, offset1, .. } = inst.fields else { return None };
            let lane = LANES.iter().position(|l| *l == u16::from_le_bytes([offset0, offset1]))?;
            let n = inst.read(Reg::V(reg))?;
            let at = found.iter().position(|f| f.0 == n).unwrap_or_else(|| {
                found.push((n, [None; 3]));
                found.len() - 1
            });
            if found[at].1[lane].replace((b, i)).is_some() {
                return None;
            }
        }
    }
    let all: Vec<_> = found.into_iter().filter_map(|(n, [a, b, c])| Some((n, [a?, b?, c?]))).collect();
    (all.len() == 3).then_some(all)
}

/// The numbers of its lane that make `inst`'s another one a pixel further: as [`follows`], and the samples with slopes of ours. What lanes
/// that are off keep is left out: between the barycentrics and the normal the trees' programs turn lanes off only where the corners' numbers
/// are unpacked, some kinds lane by lane. Those are the triangle's own, but such a register can have held anything before, and following
/// that made each run four times as long.
fn moves(p: &Program, inst: &Inst) -> Vec<Value> {
    if !follows(inst) && inst.name() != "image_sample_d" {
        return Vec::new();
    }
    let takes = ir::operand_reads(p, inst);
    inst.reads.iter().filter(|r| matches!(r.0, Reg::V(_)) && takes.contains(&r.0)).map(|r| r.1).collect()
}

/// Has the nine words take the normals of the hit's own triangle. `at` is where the axes are made, `p` has the samples with slopes in
/// place but nothing of `new` yet. Gives the number of the samples it takes, or nothing done.
pub(super) fn turn(p: &mut Program, k: &Known, bary: [Value; 2], at: Place, axes: &Axes, m: &mut Maker, new: &mut Vec<((usize, usize), Vec<Inst>)>) -> Option<usize> {
    let nine = nine(p)?;
    // The barycentrics as they are at the axes: themselves, or where they join what lanes without a hit hold.
    let root = |v: Value| k.there(v, at).then(|| bary.iter().position(|b| k.is(p, v, &[*b]))).flatten();
    let mut roots: HashMap<Value, usize> = HashMap::new();
    // What the normal is made of, back to the barycentrics, and of that what changes with them.
    let (mut back, mut next) = (HashSet::new(), nine.iter().map(|n| n.0).collect::<Vec<_>>());
    while let Some(v) = next.pop() {
        if let Some(n) = root(v) {
            roots.insert(v, n);
            continue;
        }
        if bary.contains(&v) {
            return None;
        }
        if !back.insert(v) {
            continue;
        }
        if let Some(f) = k.phi(p, v) {
            next.extend(&f.args);
        } else if let Some(inst) = k.inst(p, v) {
            next.extend(moves(p, inst));
        }
    }
    let mut change: HashSet<Value> = HashSet::new();
    loop {
        let before = change.len();
        for &v in &back {
            let other = |v: &Value| roots.contains_key(v) || change.contains(v);
            let does = match (k.phi(p, v), k.inst(p, v)) {
                (Some(f), _) => f.args.iter().any(other),
                (None, Some(i)) => moves(p, i).iter().any(other),
                _ => false,
            };
            if does {
                change.insert(v);
            }
        }
        if change.len() == before {
            break;
        }
    }
    if !nine.iter().all(|n| change.contains(&n.0)) {
        return None;
    }
    // Where each is made, once an instruction, in the program's order; what is made before the axes is made again right behind them.
    let mut order: Vec<Place> = change.iter().map(|v| k.made[v]).collect();
    order.sort_unstable_by_key(|a| (k.depth[a.0], a.0, a.1));
    order.dedup();
    if order.iter().any(|a| !k.before(at, *a) && (a.1.is_none() || !k.before(*a, at))) {
        return None;
    }
    let behind = (at.0, at.1.map_or(0, |i| i + 1));
    let lanes = exec(p, at.0, at.1.unwrap_or(0));
    let mut further: Vec<HashMap<Value, Value>> = Vec::new();
    for axis in 0..2 {
        let mut run = HashMap::new();
        m.exec.clone_from(&lanes);
        let mut from: Vec<(Value, usize)> = roots.iter().map(|r| (*r.0, *r.1)).collect();
        from.sort_unstable();
        for (b, n) in from {
            let Op::V(v) = m.fma(Op::V(axes.steps[2 * axis + n]), Op::C(STEP), Op::V(b)) else { unreachable!() };
            run.insert(b, v);
        }
        new.push((behind, std::mem::take(&mut m.out)));
        // (a sample makes more than what is asked of it)
        for a in &order {
            match a.1 {
                Some(i) => run.extend(p.blocks[a.0].insts[i].writes.iter().map(|w| (w.1, m.value()))),
                None => run.extend(p.blocks[a.0].phis.iter().filter(|f| change.contains(&f.value)).map(|f| (f.value, m.value()))),
            }
        }
        let of = |v: Value| run.get(&v).copied().unwrap_or(v);
        for &(b, i) in &order {
            let Some(i) = i else {
                let copies: Vec<Phi> = p.blocks[b].phis.iter().filter(|f| change.contains(&f.value)).map(|f| Phi { reg: f.reg, value: of(f.value), args: f.args.iter().map(|a| of(*a)).collect() }).collect();
                p.blocks[b].phis.extend(copies);
                continue;
            };
            let mut inst = p.blocks[b].insts[i].clone();
            inst.machine.offset = m.at;
            m.at += 4;
            inst.reads.iter_mut().chain(&mut inst.writes).for_each(|r| r.1 = of(r.1));
            new.push((if k.before(at, (b, Some(i))) && (b, Some(i)) != at { (b, i + 1) } else { behind }, vec![inst]));
        }
        further.push(run);
    }
    // The nine words: moves of the own normal, of the one along the long axis and of the one along the short.
    for (n, places) in &nine {
        for (lane, &(b, i)) in places.iter().enumerate() {
            let old = &p.blocks[b].insts[i];
            let (Reg::V(to), v) = old.writes[0] else { return None };
            let from = if lane == 0 { *n } else { further[lane - 1][n] };
            let mut machine = one(&[0x7E00_0200 | u32::from(to) << 17 | 0x101]);
            machine.offset = old.machine.offset;
            let mut inst = ir::inst_of(machine, m.wave64, m.vgprs).ok().flatten()?;
            let exec = old.read(Reg::S(EXEC));
            for r in &mut inst.reads {
                r.1 = match r.0 {
                    Reg::V(1) => from,
                    Reg::S(EXEC) => exec?,
                    // (what lanes that are off keep)
                    _ => old.read(r.0).unwrap_or(from),
                };
            }
            inst.writes = vec![(Reg::V(to), v)];
            p.blocks[b].insts[i] = inst;
        }
    }
    Some(order.iter().filter(|a| a.1.is_some_and(|i| p.blocks[a.0].insts[i].name() == "image_sample_d")).count())
}
