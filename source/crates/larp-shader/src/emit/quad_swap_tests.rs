//! Quad swaps behind a skipped branch ([`super::lower::fi_quad_branches`]; Fidelity 1.7.0's tests).

use super::lower::int_image_load_tests::dxil_names;
use super::lower;
use crate::native::{HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource};
use crate::{io, ir, resource, structure};

const S_ENDPGM: u32 = 0xBF81_0000;

const fn s_mov_b32(sdst: u8, src0: u8) -> u32 {
    0xBE80_0000 | (sdst as u32) << 16 | 0x03 << 8 | src0 as u32
}

const fn s_load_dwordx4(dst: u8, base: u8) -> [u32; 2] {
    [0x3D << 26 | 0x02 << 18 | (dst as u32) << 6 | (base as u32 >> 1), 125 << 25]
}

const fn s_load_dwordx8(dst: u8, base: u8) -> [u32; 2] {
    [0x3D << 26 | 0x03 << 18 | (dst as u32) << 6 | (base as u32 >> 1), 125 << 25]
}

const fn vop1(op: u16, vdst: u8, src0: u16) -> u32 {
    0x7E00_0000 | (vdst as u32) << 17 | (op as u32) << 9 | (src0 as u32 & 0x1FF)
}

const fn vop2(op: u8, vdst: u8, vsrc1: u8, src0: u16) -> u32 {
    (op as u32) << 25 | (vdst as u32) << 17 | (vsrc1 as u32) << 9 | (src0 as u32 & 0x1FF)
}

const fn vop3(op: u16, vdst: u8, src0: u16, src1: u16, src2: u16) -> [u32; 2] {
    [
        0x35 << 26 | (op as u32 & 0x3FF) << 16 | vdst as u32,
        (src2 as u32 & 0x1FF) << 18 | (src1 as u32 & 0x1FF) << 9 | (src0 as u32 & 0x1FF),
    ]
}

/// A pixel program (a console wave of 32) that samples a 2D texture behind a branch on
/// its lane's number: lanes 0 and 1 (the top row of the first quad) take it, lanes 2 and 3
/// do not. In the branch it makes the coordinates (x: half the lane's number, y: 0.5) and
/// samples with implicit derivatives into v8..v11, which it exports (zero where it did not
/// sample). Returns the program and its native form.
fn sample_behind_lane_branch_ps() -> (ir::Program, NativeProgram) {
    let vopc = |op: u32, vsrc1: u32, src0: u32| 0x7C00_0000 | op << 17 | vsrc1 << 9 | src0;
    let mut words = vec![s_mov_b32(1, 0x80), s_mov_b32(3, 0x80)];
    words.extend_from_slice(&s_load_dwordx8(16, 0));
    words.extend_from_slice(&s_load_dwordx4(24, 2));
    // v_mbcnt_lo_u32_b32 v4, -1, 0; v_cvt_f32_u32 v5, v4; v8..v11 = 0
    words.extend_from_slice(&vop3(0x365, 4, 193, 128, 128));
    words.push(vop1(0x006, 5, 256 + 4));
    for r in 8..12 {
        words.push(vop1(0x001, r, 128));
    }
    // v_cmp_gt_u32 vcc_lo, 2, v4; s_and_saveexec_b32 s28, vcc_lo; s_cbranch_execz +4
    words.push(vopc(0xC4, 4, 130));
    words.push(0xBE80_0000 | 28 << 16 | 0x3C << 8 | 106);
    words.push(0xBF88_0000 | 4);
    // v_mul_f32 v6, 0.5, v5; v_mov_b32 v7, 0.5
    words.push(vop2(0x08, 6, 5, 240));
    words.push(vop1(0x001, 7, 240));
    // image_sample v[8:11], v[6:7], s[16:23], s[24:27] dmask:0xf dim:2D
    words.extend_from_slice(&[0x3C << 26 | 0x20 << 18 | 0xF << 8 | 1 << 3, (24 >> 2) << 21 | (16 >> 2) << 16 | 8 << 8 | 6]);
    // s_or_b32 exec_lo, exec_lo, s28; exp mrt0 v8, v9, v10, v11 done vm; s_endpgm
    words.push(0x8000_0000 | 0x10 << 23 | 126 << 16 | 28 << 8 | 126);
    words.extend_from_slice(&[0xF800_180F, 0x0B0A_0908, S_ENDPGM]);
    let table = |user_data: u8, slot: u8| RootParam {
        root: RootType::Table,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot,
    };
    let used = |kind: ResourceType, dwords: u8, user_data: u8, slot: u8| UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords: 0,
        lower_bound: 0,
        stride: 0,
        dwords,
        user_data,
        slot,
    };
    let native = NativeProgram {
        stage: HwStage::Ps,
        wave64: false,
        vgprs: 16,
        layout: vec![table(0, 0), table(2, 1)],
        used: vec![used(ResourceType::Srv, 8, 0, 0), used(ResourceType::Sampler, 4, 2, 1)],
        io: StageIo::Ps {
            inputs: Vec::new(),
            input_addr: 0,
            db_shader_control: 0,
            cb_shader_mask: 0xf,
            patches: Vec::new(),
        },
        code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
    };
    let p = ir::build(&native.code, native.wave64, native.vgprs).expect("ir::build");
    (p, native)
}

/// [`sample_behind_lane_branch_ps`] lowered with the structure `st`.
fn lower_ps(p: &ir::Program, native: &NativeProgram, st: &structure::Structured) -> Vec<u8> {
    let res = resource::track(p, &native.layout, native.stage, Some(st)).expect("resource::track");
    let stage_io = io::raise(p, native).expect("io::raise");
    let target = super::container::SigElement {
        name: "SV_Target".into(),
        index: 0,
        kind: 16,
        comp: 9,
        interp: 0,
        row: Some(0),
        col: 0,
        cols: 4,
        usage: 15,
        half: false,
    };
    lower::lower(&lower::Parts {
        native,
        p,
        st,
        io: &stage_io,
        res: &res,
        inputs: Vec::new(),
        outputs: vec![target],
        prims: Vec::new(),
        mesh_stride: 0,
    })
    .expect("lower")
    .dxil
}

// A pixel shader where only lanes 0 and 1 enter the block. A swap across Y
// needs the old values of lanes 2 and 3. The other lanes must keep v8.
fn swap_behind_execz(wave64: bool, body: &[u32]) -> (ir::Program, NativeProgram) {
    let mut words = vop3(0x365, 4, 193, 128, 128).to_vec(); // lane number
    words.push(vop1(1, 8, 256 + 4));
    words.push(0x7C00_0000 | 0xC4 << 17 | 4 << 9 | 130); // 2 > v4
    let save = if wave64 { 0x24 } else { 0x3C };
    words.push(0xBE80_0000 | 28 << 16 | save << 8 | 106); // save EXEC and intersect VCC
    words.push(0xBF88_0000 | body.len() as u32);
    words.extend_from_slice(body);
    let restore = if wave64 { 0x11 } else { 0x10 };
    words.push(0x8000_0000 | restore << 23 | 126 << 16 | 28 << 8 | 126);
    words.extend_from_slice(&[0xF800_180F, 0x0808_0808, S_ENDPGM]);
    // Share the existing pixel fixture's stage metadata.
    let (_, mut native) = sample_behind_lane_branch_ps();
    native.wave64 = wave64;
    native.layout.clear();
    native.used.clear();
    native.code = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let p = ir::build(&native.code, wave64, native.vgprs).expect("ir::build");
    (p, native)
}

#[test]
fn fi_quad_swaps_keep_skipped_sources_and_guard_writes() {
    for wave64 in [false, true] {
        for ctrl in [0xB1, 0x4E, 0x1B] {
            let body = [vop1(1, 8, 0xFA), 0xFF0C_0008 | ctrl << 8];
            let (p, native) = swap_behind_execz(wave64, &body);
            let st = structure::structure(&p).unwrap();
            assert!(!lower::quad_blocks(&st).unwrap()[1]);
            assert!(super::quads_together(&p, &st).is_none());
            let together = lower::fi_quad_branches(&p, &st).expect("FI swap");
            assert_eq!(together.wide.len(), 1);
            assert!(lower::quad_blocks(&together).unwrap()[1]);
            assert!(together.guards[1][0].is_some(), "inactive lanes keep v8");
            assert!(lower::fi_quad_branches(&p, &together).is_none());
            lower::take_quad_wide();
            let names = dxil_names(&lower_ps(&p, &native, &together));
            assert_eq!(lower::take_quad_wide(), 1);
            assert!(names.iter().any(|n| n == "dx.op.quadReadLaneAt.i32"));
            assert!(names.iter().any(|n| n == "dx.op.quadOp.i32"));
        }
    }
}

#[test]
fn fi_quad_swaps_can_reuse_a_local_exec_save() {
    let swap = vop1(1, 8, 0xFA);
    let mut body = [
        s_mov_b32(20, 126),                      // save the incoming EXEC
        0x7C00_0000 | 0xD2 << 17 | 4 << 9 | 128, // v_cmpx_eq_u32 0, v4
        swap,
        0xFF0C_B108,
        0x8000_0000 | 0x14 << 23 | 126 << 16 | 126 << 8 | 20, // saved & !EXEC
        swap,
        0xFF0C_4E08,
    ];
    let (p, native) = swap_behind_execz(false, &body);
    let st = structure::structure(&p).unwrap();
    let together = lower::fi_quad_branches(&p, &st).expect("two masked swaps");
    assert!(together.guards[1][2].is_some() && together.guards[1][4].is_some());
    lower_ps(&p, &native, &together);
    body[4] += 8; // s28 was saved before the branch and could re-enable outside lanes
    let (p, _) = swap_behind_execz(false, &body);
    assert!(lower::fi_quad_branches(&p, &structure::structure(&p).unwrap()).is_none());
}

#[test]
fn fi_quad_swaps_leave_other_branches_alone() {
    let swap = vop1(1, 8, 0xFA);
    for body in [
        &[swap, 0xFF08_4E08][..],                       // FI clear
        &[swap, 0xEF0C_4E08],                           // partial rows
        &[swap, 0xFF0C_0008],                           // broadcast
        &[vop1(1, 8, 128), swap, 0xFF0C_4E08],          // local source only
        &[swap, 0xFF0C_4E08, 0xF800_000F, 0x0808_0808], // export
    ] {
        let (p, _) = swap_behind_execz(false, body);
        let st = structure::structure(&p).unwrap();
        assert!(lower::fi_quad_branches(&p, &st).is_none(), "{body:x?}");
    }
    let (p, _) = sample_behind_lane_branch_ps();
    let st = super::quads_together(&p, &structure::structure(&p).unwrap()).unwrap();
    assert!(lower::fi_quad_branches(&p, &st).is_none());
}

#[test]
fn fi_quad_swaps_preserve_sampler_branches_in_the_same_shader() {
    let (_, mut native) = sample_behind_lane_branch_ps();
    // Add a new branch before the export that swaps the sampled v8 across Y.
    let at = native.code.len() - 12;
    let extra = [
        0x7C00_0000 | 0xC4 << 17 | 4 << 9 | 130,
        0xBE80_0000 | 28 << 16 | 0x3C << 8 | 106,
        0xBF88_0002,
        vop1(1, 8, 0xFA),
        0xFF0C_4E08,
        0x8000_0000 | 0x10 << 23 | 126 << 16 | 28 << 8 | 126,
    ];
    native
        .code
        .splice(at..at, extra.iter().flat_map(|w| w.to_le_bytes()));
    let p = ir::build(&native.code, false, native.vgprs).unwrap();
    let st = structure::structure(&p).unwrap();
    let swaps = lower::fi_quad_branches(&p, &st).unwrap();
    let samples = super::quads_together(&p, &st).unwrap();
    let both = lower::fi_quad_branches(&p, &samples).unwrap();
    assert_eq!(swaps.wide.len(), 1);
    assert_eq!(samples.wide.len(), 1);
    assert!(swaps.wide.is_disjoint(&samples.wide));
    assert_eq!(both.wide, &samples.wide | &swaps.wide);
    let names = dxil_names(&lower_ps(&p, &native, &both));
    assert!(names.iter().any(|n| n == "dx.op.sample.f32"));
    assert!(names.iter().any(|n| n == "dx.op.quadOp.i32"));
}
