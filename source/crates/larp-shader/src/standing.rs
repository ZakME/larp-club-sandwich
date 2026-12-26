//! Whether every instruction of ours reads what it is meant to in every form of a program.
//!
//! The passes of [`crate::spill::build`] put instructions into a program by its values. The program's other forms
//! ([`crate::ir::without_early_outs`], [`crate::ir::without_skips`], what [`crate::emit::sites`] rebuilds) take its registers and name all
//! values anew. So a value has to stand in the register an instruction of ours names, or that instruction reads something else there, with
//! no error anywhere: that is how the light around people was taken at a wrong pixel.
//!
//! [`wrong`] compares two forms of a program: for each read, the instructions its value comes from.

use crate::det::HashMap;
use std::collections::{BTreeMap, BTreeSet};

use crate::ir::{Inst, Program, Reg, Value};

/// What a value comes from: an instruction by its place in the code and the register it wrote, or a register at the program's start.
pub(crate) type From = (usize, u32, Reg);
const START: usize = usize::MAX;

/// The instruction by its place and words (ours stand at the title's places).
type Key = (usize, Vec<u32>);

struct Sources<'a> {
    made: HashMap<Value, From>,
    joins: HashMap<Value, &'a [Value]>,
    done: HashMap<Value, BTreeSet<From>>,
}

impl<'a> Sources<'a> {
    fn of(p: &'a Program) -> Self {
        let mut made: HashMap<Value, From> = p.inputs.iter().map(|&(r, v)| (v, (START, 0, r))).collect();
        let mut joins = HashMap::default();
        for b in &p.blocks {
            joins.extend(b.phis.iter().map(|f| (f.value, &f.args[..])));
            for i in &b.insts {
                made.extend(i.writes.iter().map(|w| (w.1, (i.machine.offset, i.machine.words[0], w.0))));
            }
        }
        Sources { made, joins, done: HashMap::default() }
    }

    fn get(&mut self, v: Value) -> BTreeSet<From> {
        if let Some(f) = self.made.get(&v) {
            return BTreeSet::from([*f]);
        }
        if let Some(d) = self.done.get(&v) {
            return d.clone();
        }
        let (mut seen, mut next, mut found) = (BTreeSet::new(), vec![v], BTreeSet::new());
        while let Some(v) = next.pop() {
            if !seen.insert(v) {
                continue;
            }
            match (self.made.get(&v), self.joins.get(&v)) {
                (Some(f), _) => _ = found.insert(*f),
                (None, Some(args)) => next.extend(args.iter()),
                (None, None) => _ = found.insert((START, 1, Reg::Scc)),
            }
        }
        self.done.insert(v, found.clone());
        found
    }
}

/// A read that is not what was meant: the instruction, the register, whether it is an operand (else what lanes that do not run keep), what
/// was meant and what it is.
#[derive(Debug, Clone)]
pub(crate) struct Wrong {
    pub key: Key,
    pub name: &'static str,
    pub reg: Reg,
    pub operand: bool,
    pub meant: BTreeSet<From>,
    pub is: BTreeSet<From>,
}

/// The reads of `form` that take something the same instruction in `p` does not. A form leaves branches out, so a value may come from
/// fewer places in it, never from others.
pub(crate) fn wrong(p: &Program, form: &Program) -> Vec<Wrong> {
    let mut meant: BTreeMap<(Key, Reg), BTreeSet<From>> = BTreeMap::new();
    let mut of = Sources::of(p);
    for i in p.blocks.iter().flat_map(|b| &b.insts) {
        for r in &i.reads {
            meant.entry((key(i), r.0)).or_default().extend(of.get(r.1));
        }
    }
    let (mut of, mut out) = (Sources::of(form), Vec::new());
    for i in form.blocks.iter().flat_map(|b| &b.insts) {
        let operands = crate::ir::operand_reads(form, i);
        for r in &i.reads {
            let is = of.get(r.1);
            let meant = meant.get(&(key(i), r.0)).cloned().unwrap_or_default();
            if !is.is_subset(&meant) {
                out.push(Wrong { key: key(i), name: name(i), reg: r.0, operand: operands.contains(&r.0), meant, is });
            }
        }
    }
    out
}

fn key(i: &Inst) -> Key {
    (i.machine.offset, i.machine.words.clone())
}

/// The name of an instruction, with ours by their pass.
pub(crate) fn name(i: &Inst) -> &'static str {
    if crate::mirror::Take::of(&i.machine).is_some() {
        "mirror"
    } else if crate::near_ray::NearRay::of(&i.machine).is_some() {
        "near_ray"
    } else if crate::air_lamps::AirLamps::of(&i.machine).is_some() {
        "air_lamps"
    } else if crate::rough_lobe::Tell::of(&i.machine).is_some() || crate::rough_lobe::Weigh::of(&i.machine).is_some() {
        "rough_lobe"
    } else if crate::cell_lamps::CellLamp::of(&i.machine).is_some() {
        "cell_lamps"
    } else {
        i.name()
    }
}

thread_local! {
    static TRIED: std::cell::RefCell<Vec<Program>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Called with every form that is emitted.
pub(crate) fn tried(p: &Program) {
    TRIED.with_borrow_mut(|t| t.push(p.clone()));
}

/// The programs in the folder `LARP_HIT_PROGRAMS` (the title's containers, not in the tree), by file name.
pub(crate) fn containers() -> Vec<(String, Vec<u8>)> {
    let Ok(dir) = std::env::var("LARP_HIT_PROGRAMS") else { return Vec::new() };
    let mut all: Vec<_> = dir.split(';').flat_map(|d| std::fs::read_dir(d).unwrap()).map(|f| f.unwrap().path())
        .filter(|f| f.extension().is_some_and(|e| e == "dxbc" || e == "bin"))
        .map(|f| (f.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read(&f).unwrap()))
        .collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::{self, by_hash};
    use crate::ir;

    /// Every form of every program there is reads the same as the one the passes were run on.
    #[test]
    fn every_form_reads_what_was_meant() {
        let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (name, data) in containers() {
            let c = crate::Container::parse(&data).unwrap();
            let native = emit::translated_program(&c).unwrap();
            let mut p = crate::spill::build(&native).unwrap();
            if let Some(b) = p.before.take() {
                p = *b;
            }
            for i in p.blocks.iter().flat_map(|b| &b.insts) {
                if matches!(super::name(i), "mirror" | "near_ray" | "air_lamps" | "cell_lamps" | "rough_lobe") {
                    *counts.entry(super::name(i).into()).or_default() += 1;
                }
            }
            let forms = ir::with_gone(by_hash::stripped_gone(&c), || [
                ("same", ir::rebuilt(&p, |_| Ok(())).ok()),
                ("no early outs", ir::without_early_outs(&p)),
                ("no skips", ir::without_skips(&p, false)),
                ("no skips, deep", ir::without_skips(&p, true)),
            ]);
            for (form, q) in forms {
                let Some(q) = q else { continue };
                *counts.entry(form.into()).or_default() += 1;
                for w in wrong(&p, &q) {
                    let l = all.entry(format!("{form}: {} {} {:?}", w.name, if w.operand { "reads" } else { "keeps" }, w.reg)).or_default();
                    if l.last() != Some(&name) {
                        l.push(name.clone());
                    }
                }
            }
        }
        tell(&counts, &all);
    }

    /// The same for the forms the translator really goes through, the levels of [`crate::true_level`] in them.
    #[test]
    fn every_form_tried_reads_what_was_meant() {
        emit::set_host_native_16bit(true);
        emit::set_host_nvidia_windows(true);
        emit::set_host_max_wave(32);
        emit::set_host_nvidia(true);
        emit::set_view_heap_limit(999_999);
        emit::set_view_title_limit(1_000_000 - (2 + (1 << 17) + (1 << 18)));
        let all = std::sync::Mutex::new(containers().into_iter());
        let found = std::sync::Mutex::new((BTreeMap::new(), BTreeMap::<String, Vec<String>>::new()));
        let run = || {
            loop {
                let Some((name, data)) = all.lock().unwrap().next() else { break };
                let native = emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
                let c = crate::Container::parse(&data).unwrap();
                let p = crate::spill::build(&native).unwrap();
                let p = emit::sites::substituted(&c, &native, &p).unwrap_or(p);
                TRIED.take();
                let shader = emit::translate(&data).unwrap();
                if let Ok(to) = std::env::var("LARP_HIT_OUT") {
                    std::fs::write(format!("{to}/{name}.dxil"), &shader.dxil).unwrap();
                    std::fs::write(format!("{to}/{name}.code"), native.patched_code()).unwrap();
                }
                let forms = TRIED.take();
                let mut lock = found.lock().unwrap();
                let (counts, wrongs) = &mut *lock;
                *counts.entry(format!("{} forms", forms.len())).or_default() += 1;
                for (n, q) in forms.iter().enumerate() {
                    let last = if n + 1 == forms.len() { "last" } else { "tried" };
                    for w in wrong(&p, q) {
                        let l = wrongs.entry(format!("{last}: {} {} {:?}", w.name, if w.operand { "reads" } else { "keeps" }, w.reg)).or_default();
                        if l.last() != Some(&name) {
                            l.push(name.clone());
                        }
                    }
                    let samples = |p: &Program| p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.name() == "image_sample_d").count();
                    if samples(q) != samples(&p) {
                        wrongs.entry(format!("{last}: other levels")).or_default().push(name.clone());
                    }
                }
            }
        };
        std::thread::scope(|s| {
            for _ in 0..3 {
                std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, run).unwrap();
            }
        });
        let (counts, all) = found.into_inner().unwrap();
        tell(&counts, &all);
    }

    /// The title's rules for words ([`crate::native::NativeProgram::patched_code`]) one by one, on every program: which of the title's own
    /// reads of a rule's result, and what the rules' instructions read that nothing has written.
    #[test]
    fn the_rules_for_words_change_only_what_they_mean_to() {
        type Rule = (&'static str, fn(&mut Vec<u8>, usize) -> bool);
        let rules: &[Rule] = &[
            ("replace_code", |c, _| { let old = c.clone(); by_hash::replace_code(c); *c != old }),
            ("dim", |c, _| crate::dim::patch(c)),
            ("hit_sun", |c, _| crate::hit_sun::patch(c)),
            ("coat", |c, n| crate::coat::patch(n, c)),
            ("grass_sun", |c, n| crate::grass_sun::patch(c, n)),
            ("grass_f0", |c, n| crate::grass_f0::patch(c, n)),
            ("grass_normal", |c, n| crate::grass_normal::patch(c, n)),
            ("around", |c, n| crate::around::patch(c, n)),
            ("look", |c, n| crate::look::patch(c, n)),
            ("rough", |c, n| crate::rough::patch(c, n)),
            ("detail", |c, n| crate::detail::patch(c, n)),
            ("uber_normal", |c, n| crate::uber_normal::patch(c, n)),
            ("wet_weight", |c, n| crate::wet_weight::patch(c, n)),
            ("lamp_share", |c, n| crate::lamp_share::patch(c, n)),
            ("person", |c, n| crate::person::patch(c, n)),
            ("seat", |c, n| crate::seat::patch(c, n)),
            ("haze_path", |c, n| crate::haze_path::patch(c, n)),
            ("air_sky", |c, n| crate::air_sky::patch(c, n)),
            ("low_sky", |c, n| crate::low_sky::patch(c, n)),
            ("even_light", |c, n| crate::even_light::patch(c, n)),
            ("cell_lamps", |c, n| crate::cell_lamps::patch(c, n)),
            ("own_sun", |c, _| crate::own_sun::patch(c)),
            ("cable_look", |c, n| crate::cable_look::patch(c, n)),
            ("paint_layers", |c, n| crate::paint_layers::patch(c, n)),
            ("paint_tint", |c, n| crate::paint_tint::patch(c, n)),
            ("paint_mix", |c, n| crate::paint_mix::patch(c, n)),
        ];
        let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut covered: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for (name, data) in containers() {
            let native = emit::translated_program(&crate::Container::parse(&data).unwrap()).unwrap();
            let (mut code, n) = (native.code.clone(), native.code.len());
            let build = |code: &[u8]| ir::build(code, native.wave64, native.vgprs).unwrap();
            let mut old = build(&code);
            let starts: BTreeSet<Reg> = old.inputs.iter().map(|r| r.0).collect();
            let mut haze = false;
            let mut whose: HashMap<Key, usize> = HashMap::default();
            for (number, (rule, patch)) in rules.iter().enumerate() {
                let was = code.clone();
                if *rule == "air_sky" && !haze {
                    continue;
                }
                haze = patch(&mut code, n);
                if code == was {
                    continue;
                }
                let new = build(&code);
                let named = |p: &Program| p.blocks.iter().flat_map(|b| &b.insts).map(|i| ((i.machine.offset, i.machine.words[0]), i.name())).collect::<HashMap<_, _>>();
                let (was_named, now_named) = (named(&old), named(&new));
                let had: BTreeSet<Key> = old.blocks.iter().flat_map(|b| &b.insts).map(key).collect();
                let mut note = |what: String| {
                    let l = seen.entry(format!("{rule}: {what}")).or_default();
                    if l.last() != Some(&name) {
                        l.push(name.clone());
                    }
                };
                note("programs".into());
                let list = |s: Vec<&From>, by: &HashMap<(usize, u32), &'static str>| s.iter().map(|f| if f.0 == START { format!("start {:?}", f.2) } else { by.get(&(f.0, f.1)).copied().unwrap_or("?").to_string() }).collect::<BTreeSet<_>>();
                for w in wrong(&old, &new).iter().filter(|w| w.operand && had.contains(&w.key)) {
                    // (an instruction that only moved is the same one, and a copy of a scalar what it copies)
                    let same = |p: &Program, from: &BTreeSet<From>| {
                        let copied: HashMap<(usize, u32), Value> = p.blocks.iter().flat_map(|b| &b.insts).filter(|i| i.name() == "s_mov_b32" && i.reads.len() == 1)
                            .map(|i| ((i.machine.offset, i.machine.words[0]), i.reads[0].1)).collect();
                        let (mut of, mut next, mut seen, mut out) = (Sources::of(p), from.iter().copied().collect::<Vec<_>>(), BTreeSet::new(), BTreeSet::new());
                        while let Some(f) = next.pop() {
                            if !seen.insert(f) {
                                continue;
                            }
                            match copied.get(&(f.0, f.1)) {
                                Some(v) => next.extend(of.get(*v)),
                                None => _ = out.insert((f.0 == START, f.1, if f.0 == START { f.2 } else { Reg::Scc })),
                            }
                        }
                        out
                    };
                    if same(&old, &w.meant) == same(&new, &w.is) {
                        continue;
                    }
                    let (gone, came) = (w.meant.difference(&w.is).collect::<Vec<_>>(), w.is.difference(&w.meant).collect::<Vec<_>>());
                    let mixed = if w.meant.is_disjoint(&w.is) { "instead of" } else { "beside" };
                    note(format!("{} reads {:?} {mixed} {:?}", w.name, list(came, &now_named), list(gone, &was_named)));
                }
                for i in new.blocks.iter().flat_map(|b| &b.insts).filter(|i| !had.contains(&key(i))) {
                    whose.insert(key(i), number + 1);
                }
                old = new;
            }
            let (found, walked) = one_lane(&old, &starts, &whose, std::env::var("LARP_HIT_WALKS").ok().and_then(|n| n.parse().ok()).unwrap_or(300));
            let mut note = |what: String| {
                let l = seen.entry(what).or_default();
                if l.last() != Some(&name) {
                    l.push(name.clone());
                }
            };
            for (reader, what, reg, writer) in found {
                let of = |n: usize| if n == 0 { "the title" } else { rules[n - 1].0 };
                match writer {
                    None => note(format!("one lane: {} {what} reads {reg:?} that it never wrote", of(reader))),
                    Some(w) => note(format!("one lane: {} reads {reg:?} of {}", of(reader), of(w))),
                }
            }
            for (rule, (on, all)) in walked {
                let c = covered.entry(rules[rule - 1].0).or_insert((0, 0));
                *c = (c.0 + on, c.1 + all);
            }
            let mut whole = native.patched_code();
            whole.truncate(code.len());
            assert_eq!(whole, code, "{name}: other rules than here");
        }
        for (what, who) in &seen {
            println!("RULE {what}: {} {:?}", who.len(), &who[..who.len().min(3)]);
        }
        println!("walked with the lane on, of each rule's instructions: {covered:?}");
    }

    /// What the program's instructions read, with a lane on, that the lane never wrote and that is no input of the title's (`starts`), over
    /// `runs` ways through it. One lane is run: masks, conditions and copies as they are, every other number made up of what it is made of
    /// (so the same sum is the same number wherever it stands).
    #[allow(clippy::type_complexity)]
    fn one_lane(p: &Program, starts: &BTreeSet<Reg>, whose: &HashMap<Key, usize>, runs: u32) -> (BTreeSet<(usize, &'static str, Reg, Option<usize>)>, BTreeMap<usize, (usize, usize)>) {
        use crate::gfx10::{Fields, NULL, Operand};
        const EXEC: Reg = Reg::S(126);
        const VCC: Reg = Reg::S(106);
        fn mix(h: u32, x: u32) -> u32 {
            let h = (h ^ x).wrapping_mul(0x9E37_79B1);
            (h ^ h >> 15).wrapping_mul(0x85EB_CA77) ^ h >> 13
        }
        // a number between -1 and 3, or a whole one
        let number = |h: u32, name: &str| if name.contains("f32") || name.starts_with("image") || name.starts_with("buffer_load_format") { ((h >> 8) as f32 / (1 << 22) as f32 - 1.0).to_bits() } else { h };
        let rule: Vec<Vec<usize>> = p.blocks.iter().map(|b| b.insts.iter().map(|i| whose.get(&key(i)).copied().unwrap_or(0)).collect()).collect();
        let reads: Vec<Vec<Vec<Reg>>> = p.blocks.iter().map(|b| b.insts.iter().map(|i| ir::operand_reads(p, i)).collect()).collect();
        let mut been: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut out = BTreeSet::new();
        // the walks that came somewhere new: how a comparison of made up numbers goes is turned round in them one at a time
        let mut kept: Vec<(u32, HashMap<u32, u32>, Vec<u32>)> = Vec::new();
        let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
        for turn in 0..runs {
            let (run, mut ways) = (turn % 3, HashMap::default());
            let dice = mix(turn, 0x5EED);
            if turn >= 12 && !kept.is_empty() {
                // (the later ones more often)
                let pick = kept.len() - 1 - (dice as usize % kept.len()).min(mix(dice, 1) as usize % kept.len());
                let (_, old, trace) = &kept[pick];
                ways.clone_from(old);
                if !trace.is_empty() {
                    let k = trace[mix(dice, 2) as usize % trace.len()];
                    ways.insert(k, mix(dice, 3) >> 5);
                }
            }
            let run = if turn >= 12 && !kept.is_empty() { kept[kept.len() - 1 - (dice as usize % kept.len()).min(mix(dice, 1) as usize % kept.len())].0 } else { turn.wrapping_mul(3) + run };
            let mut trace: Vec<u32> = Vec::new();
            let mut new = false;
            let mut has: HashMap<Reg, u32> = p.inputs.iter().map(|r| r.0).filter(|r| starts.contains(r)).map(|r| (r, mix(run, index_of(r)))).collect();
            has.extend([(EXEC, 1), (Reg::S(127), 0)]);
            // (the kinds the pass is run for)
            has.insert(Reg::S(7), 4 + run % 3);
            let mut wrote: HashMap<Reg, usize> = HashMap::default();
            // registers with a made up number
            let mut made: BTreeSet<Reg> = has.keys().copied().filter(|r| !matches!(r, Reg::S(7 | 126 | 127))).collect();
            let (mut b, mut steps) = (0, 0);
            'way: loop {
                for (n, i) in p.blocks[b].insts.iter().enumerate() {
                    steps += 1;
                    let mine = rule[b][n];
                    let name = i.name();
                    let on = has[&EXEC] & 1 != 0;
                    let vector = !matches!(i.fields, Fields::Sop { .. } | Fields::Sopp { .. } | Fields::Smem { .. });
                    let mut unknown = false;
                    if mine != 0 && (on || !vector) {
                        been.insert((b, n));
                    }
                    if on || !vector {
                        new |= seen.insert((b, n));
                    }
                    let up = reads[b][n].iter().any(|r| made.contains(r));
                    for &r in &reads[b][n] {
                        let by = wrote.get(&r).copied().unwrap_or(0);
                        if mine != 0 && by != 0 && by != mine && (on || !vector) && !matches!(r, Reg::S(106..) | Reg::Scc) {
                            out.insert((mine, "", r, Some(by)));
                        }
                        if !has.contains_key(&r) {
                            unknown = true;
                            if (on || !vector) && !matches!(name, "v_mov_b32" | "s_mov_b32") {
                                out.insert((mine, super::name(i), r, None));
                            }
                        }
                    }
                    let all = i.reads.iter().filter(|r| reads[b][n].contains(&r.0)).fold(mix(i.machine.words[i.machine.words.len() - 1], 7), |h, r| mix(h, has.get(&r.0).copied().unwrap_or(0)));
                    let all = mix(all, name.bytes().fold(run, |h, c| mix(h, u32::from(c))));
                    let get = |o: &Operand| match *o {
                        Operand::Scalar { code: NULL, .. } => 0,
                        Operand::Scalar { code, .. } => has.get(&Reg::S(code)).copied().unwrap_or(0),
                        Operand::Vector { reg, .. } => has.get(&Reg::V(reg)).copied().unwrap_or(0),
                        Operand::Const(253) => has.get(&Reg::Scc).copied().unwrap_or(0),
                        Operand::Const(c) => crate::resource::inline(c).unwrap_or(0),
                        Operand::Literal(v) => v,
                        _ => 0,
                    };
                    let mut set: Vec<(Reg, u32)> = Vec::new();
                    let mut makes = up;
                    // how two numbers stand to each other, one of them made up: the same for the same two in the whole walk
                    let mut stand = |a: u32, c: u32| {
                        let k = mix(mix(run, a.min(c)), a.max(c));
                        let w = ways.get(&k).copied().unwrap_or_else(|| mix(k, 11) >> 5) % 3;
                        trace.push(k);
                        match w { 0 => std::cmp::Ordering::Equal, w if (w == 1) == (a < c) => std::cmp::Ordering::Less, _ => std::cmp::Ordering::Greater }
                    };
                    match &i.fields {
                        Fields::Sop { src, imm: None, .. } if name.starts_with("s_") => {
                            let a = src.first().map_or(0, get);
                            let c = src.get(1).map_or(0, get);
                            let exec = has[&EXEC];
                            let d = i.writes.iter().find(|w| matches!(w.0, Reg::S(_)) && (w.0 != EXEC || !name.contains("saveexec"))).map(|w| w.0);
                            let cmp = name.starts_with("s_cmp_");
                            let (u, sg) = if cmp && up { let o = stand(a, c); (o, o) } else { (a.cmp(&c), (a as i32).cmp(&(c as i32))) };
                            let (v, scc) = match name {
                                "s_mov_b32" => (Some(a), None),
                                "s_and_b32" => (Some(a & c), Some(a & c != 0)),
                                "s_or_b32" => (Some(a | c), Some(a | c != 0)),
                                "s_xor_b32" => (Some(a ^ c), Some(a ^ c != 0)),
                                "s_andn2_b32" => (Some(a & !c), Some(a & !c != 0)),
                                "s_orn2_b32" => (Some(a | !c), Some(a | !c != 0)),
                                "s_nor_b32" => (Some(!(a | c)), Some(!(a | c) != 0)),
                                "s_nand_b32" => (Some(!(a & c)), Some(!(a & c) != 0)),
                                "s_not_b32" => (Some(!a), Some(!a != 0)),
                                "s_cselect_b32" => (Some(if has.get(&Reg::Scc).is_some_and(|s| *s != 0) { a } else { c }), None),
                                "s_cmp_eq_u32" | "s_cmp_eq_i32" => (None, Some(u.is_eq())),
                                "s_cmp_lg_u32" | "s_cmp_lg_i32" => (None, Some(u.is_ne())),
                                "s_cmp_gt_u32" => (None, Some(u.is_gt())),
                                "s_cmp_ge_u32" => (None, Some(u.is_ge())),
                                "s_cmp_lt_u32" => (None, Some(u.is_lt())),
                                "s_cmp_le_u32" => (None, Some(u.is_le())),
                                "s_cmp_gt_i32" => (None, Some(sg.is_gt())),
                                "s_cmp_ge_i32" => (None, Some(sg.is_ge())),
                                "s_cmp_lt_i32" => (None, Some(sg.is_lt())),
                                "s_cmp_le_i32" => (None, Some(sg.is_le())),
                                "s_bitcmp0_b32" | "s_bitcmp1_b32" if up => (None, Some(stand(a, c.wrapping_add(32)).is_lt() == name.ends_with("cmp1_b32"))),
                                "s_bitcmp0_b32" => (None, Some(a >> (c & 31) & 1 == 0)),
                                "s_bitcmp1_b32" => (None, Some(a >> (c & 31) & 1 != 0)),
                                "s_and_saveexec_b32" => { set.push((EXEC, a & exec)); (Some(exec), Some(a & exec != 0)) }
                                "s_or_saveexec_b32" => { set.push((EXEC, a | exec)); (Some(exec), Some(a | exec != 0)) }
                                "s_andn1_saveexec_b32" => { set.push((EXEC, !a & exec)); (Some(exec), Some(!a & exec != 0)) }
                                "s_andn2_saveexec_b32" => { set.push((EXEC, a & !exec)); (Some(exec), Some(a & !exec != 0)) }
                                "s_andn1_wrexec_b32" => { set.push((EXEC, !a & exec)); (Some(!a & exec), Some(!a & exec != 0)) }
                                "s_andn2_wrexec_b32" => { set.push((EXEC, a & !exec)); (Some(a & !exec), Some(a & !exec != 0)) }
                                "s_add_i32" | "s_add_u32" => (Some(a.wrapping_add(c)), Some(all & 1 != 0)),
                                "s_lshl_b32" => (Some(a << (c & 31)), Some(a << (c & 31) != 0)),
                                "s_lshr_b32" => (Some(a >> (c & 31)), Some(a >> (c & 31) != 0)),
                                _ => { assert!(!name.contains("saveexec") && !name.contains("wrexec"), "{name}"); makes = true; (Some(all), Some(all & 1 != 0)) }
                            };
                            if let (Some(d), Some(v)) = (d, v) {
                                set.push((d, v));
                                // (a pair or more: the rest is a mask's other half or made up)
                                set.extend(i.writes.iter().filter(|w| matches!(w.0, Reg::S(_)) && w.0 != d && w.0 != EXEC).map(|w| (w.0, mix(all, index_of(w.0)))));
                            }
                            if let (Some(s), true) = (scc, i.writes.iter().any(|w| w.0 == Reg::Scc)) {
                                set.push((Reg::Scc, u32::from(s)));
                            }
                        }
                        Fields::Valu(v) if name.starts_with("v_cmp") => {
                            let float = |k: usize| {
                                let mut x = f32::from_bits(v.src.get(k).map_or(0, get));
                                if v.abs >> k & 1 != 0 { x = x.abs(); }
                                if v.neg >> k & 1 != 0 { x = -x; }
                                x
                            };
                            let whole = |k: usize| v.src.get(k).map_or(0, get);
                            let op = name.trim_start_matches("v_cmpx_").trim_start_matches("v_cmp_");
                            let plain = v.sdwa.is_none() && v.opsel == 0;
                            let (of, kind) = op.split_once('_').unwrap_or((op, ""));
                            let order = match kind {
                                "f32" => float(0).partial_cmp(&float(1)),
                                "i32" => Some((whole(0) as i32).cmp(&(whole(1) as i32))),
                                "u32" => Some(whole(0).cmp(&whole(1))),
                                _ => None,
                            };
                            let order = if up && plain && matches!(kind, "f32" | "i32" | "u32") && v.src.len() > 1 { Some(stand(whole(0), whole(1))) } else { order };
                            let is = match (order.filter(|_| plain), of) {
                                (Some(o), "lt") => o.is_lt(), (Some(o), "le") => o.is_le(), (Some(o), "gt") => o.is_gt(), (Some(o), "ge") => o.is_ge(),
                                (Some(o), "eq") => o.is_eq(), (Some(o), "ne" | "neq" | "lg") => o.is_ne(), (Some(o), "nlt") => o.is_ge(), (Some(o), "nle") => o.is_gt(),
                                (Some(o), "ngt") => o.is_le(), (Some(o), "nge") => o.is_lt(),
                                _ => all & 1 != 0,
                            };
                            for w in &i.writes {
                                set.push((w.0, if matches!(w.0, Reg::S(107 | 127)) { 0 } else { u32::from(is && on) }));
                            }
                        }
                        Fields::Valu(v) if name == "v_mov_b32" && on && v.sdwa.is_none() && v.dpp.is_none() => {
                            if unknown {
                                for w in &i.writes { has.remove(&w.0); }
                                continue;
                            }
                            set.push((i.writes[0].0, get(&v.src[0])));
                        }
                        Fields::Valu(v) if name == "v_cndmask_b32" && on => {
                            let by = get(&v.src[2]) & 1 != 0;
                            set.push((i.writes[0].0, get(&v.src[usize::from(by)]) ^ if v.neg >> u8::from(by) & 1 != 0 { 1 << 31 } else { 0 }));
                        }
                        // (what is times nothing is nothing, and no more made up)
                        Fields::Valu(v) if on && v.sdwa.is_none() && v.opsel == 0 && (name.starts_with("v_mul_") && name.ends_with("f32") && v.src.iter().any(|s| get(s) & 0x7FFF_FFFF == 0)
                            || name == "v_and_b32" && v.src.iter().any(|s| get(s) == 0)) => {
                            makes = false;
                            set.push((i.writes[0].0, 0));
                        }
                        Fields::Valu(v) if matches!(name, "v_readfirstlane_b32") => set.push((i.writes[0].0, get(&v.src[0]))),
                        _ if !vector || on || i.writes.iter().all(|w| !matches!(w.0, Reg::V(_))) => {
                            makes = true;
                            set.extend(i.writes.iter().map(|w| (w.0, number(mix(all, index_of(w.0)), name))));
                        }
                        _ => {}
                    }
                    if name == "s_mov_b32" && unknown {
                        for w in &i.writes { has.remove(&w.0); }
                        continue;
                    }
                    wrote.extend(set.iter().map(|w| (w.0, mine)));
                    // (a mask's bits and a condition stand for what was decided)
                    let one = matches!(name.split_once('_'), Some(("v", n)) if n.starts_with("cmp")) || name.starts_with("s_cmp") || name.starts_with("s_bitcmp");
                    for w in &set {
                        if makes && !one && !matches!(w.0, Reg::S(126 | 127) | Reg::Scc) { made.insert(w.0); } else { made.remove(&w.0); }
                    }
                    has.extend(set);
                }
                if steps > 60_000 {
                    break 'way;
                }
                let bit = |r: Reg| has.get(&r).copied().unwrap_or(0);
                b = match p.blocks[b].exit {
                    ir::Exit::Jump(t) => t,
                    ir::Exit::Branch { taken, not_taken } => {
                        let go = match p.blocks[b].insts.last().map(|i| i.name()) {
                            Some("s_cbranch_scc0") => bit(Reg::Scc) == 0,
                            Some("s_cbranch_scc1") => bit(Reg::Scc) != 0,
                            Some("s_cbranch_vccz") => bit(VCC) == 0,
                            Some("s_cbranch_vccnz") => bit(VCC) != 0,
                            Some("s_cbranch_execz") => bit(EXEC) == 0,
                            Some("s_cbranch_execnz") => bit(EXEC) != 0,
                            other => panic!("{other:?}"),
                        };
                        if go { taken } else { not_taken }
                    }
                    _ => break 'way,
                };
            }
            if new {
                kept.push((run, ways, trace));
            }
        }
        let mut walked: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        for (b, block) in p.blocks.iter().enumerate().filter(|(b, _)| *b == 0 || !p.blocks[*b].preds.is_empty()) {
            for n in (0..block.insts.len()).filter(|n| rule[b][*n] != 0) {
                let w = walked.entry(rule[b][n]).or_default();
                *w = (w.0 + usize::from(been.contains(&(b, n))), w.1 + 1);
            }
        }
        (out, walked)
    }

    fn index_of(r: Reg) -> u32 {
        match r {
            Reg::S(s) => u32::from(s),
            Reg::V(v) => 256 + u32::from(v),
            Reg::Scc => 512,
        }
    }

    fn tell(counts: &BTreeMap<String, usize>, all: &BTreeMap<String, Vec<String>>) {
        println!("{counts:?}");
        for (what, who) in all {
            println!("WRONG {what}: {} {:?}", who.len(), &who[..who.len().min(if std::env::var("LARP_HIT_ALL").is_ok() { 999 } else { 4 })]);
        }
        assert!(all.is_empty());
    }
}
