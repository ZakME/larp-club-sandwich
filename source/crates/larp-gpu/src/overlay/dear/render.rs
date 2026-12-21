//! (local) Dear ImGui's draw lists over the back buffer: one indexed pass with the font atlas, the
//! picture encoded for the back buffer's format as the painted panels are (`super::super::blend`).

use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::host::{Host, transition};

const SOURCE: &str = r#"
#define RS "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), RootConstants(num32BitConstants=8, b0), DescriptorTable(SRV(t0), visibility=SHADER_VISIBILITY_PIXEL), StaticSampler(s0, filter=FILTER_MIN_MAG_MIP_LINEAR, addressU=TEXTURE_ADDRESS_CLAMP, addressV=TEXTURE_ADDRESS_CLAMP, addressW=TEXTURE_ADDRESS_CLAMP, visibility=SHADER_VISIBILITY_PIXEL)"
cbuffer Set : register(b0) { float2 scale; float2 shift; uint linear_light; uint pq; float paper_white; uint spare; };
Texture2D atlas : register(t0);
SamplerState smooth : register(s0);
static const float PQ_M1 = 0.1593017578125, PQ_M2 = 78.84375;
static const float PQ_C1 = 0.8359375, PQ_C2 = 18.8515625, PQ_C3 = 18.6875;
static const float3x3 BT709_TO_BT2020 = {
    0.6274039, 0.3292830, 0.0433131,
    0.0690973, 0.9195404, 0.0113623,
    0.0163914, 0.0880133, 0.8955953,
};
struct In { float2 pos : POSITION; float2 uv : TEXCOORD0; float4 col : COLOR0; };
struct Out { float4 pos : SV_Position; float4 col : COLOR0; float2 uv : TEXCOORD0; };
[RootSignature(RS)]
Out corner(In i) {
    Out o;
    o.pos = float4(i.pos * scale + shift, 0.0, 1.0);
    o.col = i.col;
    o.uv = i.uv;
    return o;
}
[RootSignature(RS)]
float4 shade(Out i) : SV_Target {
    float4 c = i.col * atlas.Sample(smooth, i.uv);
    if (linear_light != 0) {
        float3 lo = c.rgb / 12.92;
        float3 hi = pow((c.rgb + 0.055) / 1.055, 2.4);
        c.rgb = lerp(hi, lo, step(c.rgb, 0.04045));
        if (linear_light == 2) {
            c.rgb *= paper_white / 80.0;
        }
    }
    if (pq != 0) {
        c.rgb = mul(BT709_TO_BT2020, pow(c.rgb, 2.2)) * (paper_white / 10000.0);
        float3 q = pow(saturate(c.rgb), PQ_M1);
        c.rgb = pow((PQ_C1 + PQ_C2 * q) / (1 + PQ_C3 * q), PQ_M2);
    }
    return c;
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    vs: Vec<u8>,
    ps: Vec<u8>,
    made: Mutex<Vec<(i32, Option<ID3D12PipelineState>)>>,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(host: &Host) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = || -> windows::core::Result<Pass> {
            let vs = crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1"))?;
            let ps = crate::host::compile(SOURCE, s!("shade"), s!("ps_5_1"))?;
            // SAFETY: the root signature is inside the pixel shader.
            let root: ID3D12RootSignature = unsafe { host.device.CreateRootSignature(0, &ps[..])? };
            Ok(Pass { root, vs, ps, made: Mutex::default() })
        };
        made().inspect_err(|e| tracing::warn!(error = %e, "imgui: no pass, nothing of it is drawn")).ok()
    })
    .as_ref()
}

fn pipeline(host: &Host, pass: &Pass, format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
    let mut made = pass.made.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, p)) = made.iter().find(|m| m.0 == format.0) {
        return p.clone();
    }
    let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() };
    let mut blend = D3D12_BLEND_DESC::default();
    blend.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D12_BLEND_SRC_ALPHA,
        DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D12_BLEND_OP_ADD,
        SrcBlendAlpha: D3D12_BLEND_ZERO,
        DestBlendAlpha: D3D12_BLEND_ONE,
        BlendOpAlpha: D3D12_BLEND_OP_ADD,
        RenderTargetWriteMask: 0x7,
        ..Default::default()
    };
    let element = |name: windows::core::PCSTR, format: DXGI_FORMAT, offset: u32| D3D12_INPUT_ELEMENT_DESC {
        SemanticName: name,
        SemanticIndex: 0,
        Format: format,
        InputSlot: 0,
        AlignedByteOffset: offset,
        InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
        InstanceDataStepRate: 0,
    };
    // A vertex as Dear ImGui lays it: position, texture coordinate, colour bytes.
    let layout = [
        element(s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT, 0),
        element(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 8),
        element(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 16),
    ];
    let mut formats = [DXGI_FORMAT(0); 8];
    formats[0] = format;
    // SAFETY: the description points at live data and never releases its pointer.
    let p = unsafe {
        let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&pass.root),
            VS: code(&pass.vs[..]),
            PS: code(&pass.ps[..]),
            BlendState: blend,
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            },
            InputLayout: D3D12_INPUT_LAYOUT_DESC { pInputElementDescs: layout.as_ptr(), NumElements: layout.len() as u32 },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            RTVFormats: formats,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        host.device.CreateGraphicsPipelineState::<ID3D12PipelineState>(&desc)
    }
    .inspect_err(|e| tracing::warn!(error = %e, format = format.0, "imgui: no pipeline for this back buffer format"))
    .ok();
    made.push((format.0, p.clone()));
    p
}

pub(super) fn takes(format: DXGI_FORMAT) -> bool {
    [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT].contains(&format)
}

/// The font atlas on the card, with the heap its view is in.
pub(super) struct Atlas {
    texture: ID3D12Resource,
    heap: ID3D12DescriptorHeap,
    /// The atlas' pixels, kept until a list has copied them in.
    pending: Option<(u32, u32, Vec<u8>)>,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Atlas {}

impl Atlas {
    /// A texture for `rgba` (`width` x `height`), filled by the first [`draw`].
    pub(super) fn new(host: &Host, width: u32, height: u32, rgba: Vec<u8>) -> Option<Atlas> {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(width),
            Height: height,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        let heap_is = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut texture: Option<ID3D12Resource> = None;
        // SAFETY: plain descriptions; the out pointer is ours.
        let made = unsafe {
            host.device.CreateCommittedResource(&heap_is, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut texture)
        };
        let texture = made.ok().and(texture).or_else(|| {
            tracing::warn!(width, height, "imgui: no texture for the font atlas");
            None
        })?;
        let heap_desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 1,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        };
        // SAFETY: a plain description.
        let heap: ID3D12DescriptorHeap = unsafe { host.device.CreateDescriptorHeap(&heap_desc) }
            .inspect_err(|e| tracing::warn!(error = %e, "imgui: no descriptor heap for the font atlas"))
            .ok()?;
        // SAFETY: a live texture and the heap's one descriptor.
        unsafe { host.device.CreateShaderResourceView(&texture, None, heap.GetCPUDescriptorHandleForHeapStart()) };
        Some(Atlas { texture, heap, pending: Some((width, height, rgba)) })
    }

    /// Records the copy of the pixels in, if it is still due; the upload buffer goes to `kept`.
    fn fill(&mut self, host: &Host, list: &ID3D12GraphicsCommandList, kept: &mut Vec<ID3D12Resource>) -> bool {
        let Some((width, height, rgba)) = self.pending.take() else { return true };
        let pitch = (u64::from(width) * 4).next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
        let Some((buffer, data)) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(height)) else {
            self.pending = Some((width, height, rgba));
            return false;
        };
        for row in 0..height as usize {
            let from = &rgba[row * width as usize * 4..(row + 1) * width as usize * 4];
            // SAFETY: the mapped buffer holds `height` rows `pitch` apart.
            unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), data.add(row * pitch as usize), from.len()) };
        }
        // SAFETY: an open list; live resources; the copies do not release their pointers.
        unsafe {
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&self.texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&buffer),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R8G8B8A8_UNORM, Width: width, Height: height, Depth: 1, RowPitch: pitch as u32 },
                    },
                },
            };
            list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            list.ResourceBarrier(&[transition(&self.texture, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);
        }
        kept.push(buffer);
        true
    }
}

/// Records `data` over `back` (a copy destination, left so). Returns what the list reads, which the
/// caller keeps until the list has run; empty when nothing was recorded.
pub(super) fn draw(
    host: &Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    format: DXGI_FORMAT,
    (width, height): (u32, u32),
    atlas: &mut Atlas,
    data: &imgui::DrawData,
) -> Vec<ID3D12Resource> {
    let mut kept = Vec::new();
    let (vertices, indices) = (data.total_vtx_count as usize, data.total_idx_count as usize);
    if !takes(format) || vertices == 0 || indices == 0 {
        return kept;
    }
    let Some(pass) = pass(host) else { return kept };
    let Some(pipeline) = pipeline(host, pass, format) else { return kept };
    const VERTEX: usize = std::mem::size_of::<imgui::DrawVert>();
    const INDEX: usize = std::mem::size_of::<imgui::DrawIdx>();
    let Some((vertex_buffer, vertex_data)) = host.upload_buffer(crate::hostmem::Pool::Upload, (vertices * VERTEX) as u64) else { return kept };
    let Some((index_buffer, index_data)) = host.upload_buffer(crate::hostmem::Pool::Upload, (indices * INDEX) as u64) else { return kept };
    let (mut v, mut i) = (0, 0);
    for draw_list in data.draw_lists() {
        let (vb, ib) = (draw_list.vtx_buffer(), draw_list.idx_buffer());
        // SAFETY: the mapped buffers hold the totals Dear ImGui gives; its lists add up to them.
        unsafe {
            std::ptr::copy_nonoverlapping(vb.as_ptr().cast::<u8>(), vertex_data.add(v * VERTEX), vb.len() * VERTEX);
            std::ptr::copy_nonoverlapping(ib.as_ptr().cast::<u8>(), index_data.add(i * INDEX), ib.len() * INDEX);
        }
        v += vb.len();
        i += ib.len();
    }
    if !atlas.fill(host, list, &mut kept) {
        return Vec::new();
    }
    let rtv = host.rtv(0, Some(back), None);
    let (linear, pq) = crate::overlay::dear_hdr_modes(format);
    let (left, top) = (data.display_pos[0], data.display_pos[1]);
    let (wide, high) = (data.display_size[0].max(1.0), data.display_size[1].max(1.0));
    let words: [u32; 8] = [
        (2.0 / wide).to_bits(),
        (-2.0 / high).to_bits(),
        (-1.0 - left * 2.0 / wide).to_bits(),
        (1.0 + top * 2.0 / high).to_bits(),
        linear,
        pq,
        crate::hdr::paper_white().to_bits(),
        0,
    ];
    // SAFETY: an open list; live resources; the pass lives as long as the process.
    unsafe {
        list.ResourceBarrier(&[transition(back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        list.SetDescriptorHeaps(&[Some(atlas.heap.clone())]);
        list.SetGraphicsRootSignature(&pass.root);
        list.SetPipelineState(&pipeline);
        list.SetGraphicsRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, atlas.heap.GetGPUDescriptorHandleForHeapStart());
        list.OMSetRenderTargets(1, Some(&rtv), false, None);
        list.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: width as f32, Height: height as f32, MinDepth: 0.0, MaxDepth: 1.0 }]);
        list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list.IASetVertexBuffers(
            0,
            Some(&[D3D12_VERTEX_BUFFER_VIEW {
                BufferLocation: vertex_buffer.GetGPUVirtualAddress(),
                SizeInBytes: (vertices * VERTEX) as u32,
                StrideInBytes: VERTEX as u32,
            }]),
        );
        list.IASetIndexBuffer(Some(&D3D12_INDEX_BUFFER_VIEW {
            BufferLocation: index_buffer.GetGPUVirtualAddress(),
            SizeInBytes: (indices * INDEX) as u32,
            Format: if INDEX == 2 { DXGI_FORMAT_R16_UINT } else { DXGI_FORMAT_R32_UINT },
        }));
        let (mut v, mut i) = (0usize, 0usize);
        for draw_list in data.draw_lists() {
            for command in draw_list.commands() {
                if let imgui::DrawCmd::Elements { count, cmd_params } = command {
                    let clip = cmd_params.clip_rect;
                    let rect = RECT {
                        left: ((clip[0] - left).max(0.0)) as i32,
                        top: ((clip[1] - top).max(0.0)) as i32,
                        right: ((clip[2] - left).min(width as f32)) as i32,
                        bottom: ((clip[3] - top).min(height as f32)) as i32,
                    };
                    if rect.right <= rect.left || rect.bottom <= rect.top {
                        continue;
                    }
                    list.RSSetScissorRects(&[rect]);
                    list.DrawIndexedInstanced(count as u32, 1, (i + cmd_params.idx_offset) as u32, (v + cmd_params.vtx_offset) as i32, 0);
                }
            }
            v += draw_list.vtx_buffer().len();
            i += draw_list.idx_buffer().len();
        }
        list.ResourceBarrier(&[transition(back, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST)]);
    }
    kept.push(vertex_buffer);
    kept.push(index_buffer);
    kept.push(atlas.texture.clone());
    kept
}
