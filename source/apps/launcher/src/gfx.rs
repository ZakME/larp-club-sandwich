//! Dear ImGui's draw lists on Direct3D 11, into the launcher's window.

use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D11_SRV_DIMENSION_TEXTURE2D, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{PCSTR, Result, s};

const SOURCE: &str = "
cbuffer Set : register(b0) { float2 scale; float2 shift; };
Texture2D atlas : register(t0);
SamplerState smooth : register(s0);
struct In { float2 pos : POSITION; float2 uv : TEXCOORD0; float4 col : COLOR0; };
struct Out { float4 pos : SV_Position; float4 col : COLOR0; float2 uv : TEXCOORD0; };
Out corner(In i) { Out o; o.pos = float4(i.pos * scale + shift, 0, 1); o.col = i.col; o.uv = i.uv; return o; }
float4 shade(Out i) : SV_Target { return i.col * atlas.Sample(smooth, i.uv); }
";

fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
    let mut code = None;
    // SAFETY: the source and names live through the call; the out pointer is ours.
    unsafe { D3DCompile(SOURCE.as_ptr().cast(), SOURCE.len(), None, None, None, entry, target, 0, 0, &mut code, None)? };
    code.ok_or_else(windows::core::Error::empty)
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: the blob's own memory, which lives as long as the blob.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

/// A buffer the processor writes anew each frame, grown when it has to be.
#[derive(Default)]
struct Stream {
    buffer: Option<ID3D11Buffer>,
    size: usize,
}

pub struct Gfx {
    device: ID3D11Device,
    list: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    target: Option<ID3D11RenderTargetView>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    set: ID3D11Buffer,
    atlas: Option<ID3D11ShaderResourceView>,
    vertices: Stream,
    indices: Stream,
}

/// What a create call left in `made`, after it said it worked.
fn made<T>(made: Option<T>) -> Result<T> {
    made.ok_or_else(windows::core::Error::empty)
}

impl Gfx {
    pub fn new(window: HWND) -> Result<Gfx> {
        let (mut device, mut list) = (None, None);
        // SAFETY: plain descriptions and out pointers of ours throughout.
        unsafe {
            let mut create = |kind| D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut list));
            create(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create(D3D_DRIVER_TYPE_WARP))?;
            let (device, list) = (made(device)?, made(list)?);
            let factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let swap = factory.CreateSwapChainForHwnd(
                &device,
                window,
                &DXGI_SWAP_CHAIN_DESC1 {
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    ..Default::default()
                },
                None,
                None,
            )?;
            factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER)?;
            let (vs_code, ps_code) = (compile(s!("corner"), s!("vs_5_0"))?, compile(s!("shade"), s!("ps_5_0"))?);
            let (mut vs, mut ps, mut layout, mut blend, mut raster, mut sampler, mut set) = (None, None, None, None, None, None, None);
            device.CreateVertexShader(bytes(&vs_code), None, Some(&mut vs))?;
            device.CreatePixelShader(bytes(&ps_code), None, Some(&mut ps))?;
            let element = |name, format, offset| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                SemanticIndex: 0,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: offset,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            };
            device.CreateInputLayout(
                &[element(s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT, 0), element(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 8), element(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 16)],
                bytes(&vs_code),
                Some(&mut layout),
            )?;
            let mut mix = D3D11_BLEND_DESC::default();
            mix.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_SRC_ALPHA,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&mix, Some(&mut blend))?;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), DepthClipEnable: true.into(), ..Default::default() },
                Some(&mut raster),
            )?;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_ALWAYS,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut set))?;
            Ok(Gfx {
                vs: made(vs)?,
                ps: made(ps)?,
                layout: made(layout)?,
                blend: made(blend)?,
                raster: made(raster)?,
                sampler: made(sampler)?,
                set: made(set)?,
                device,
                list,
                swap,
                target: None,
                atlas: None,
                vertices: Stream::default(),
                indices: Stream::default(),
            })
        }
    }

    /// The window has another size.
    pub fn resized(&mut self) -> Result<()> {
        self.target = None;
        // SAFETY: nothing holds the old buffers once the view is gone and the list let go of it.
        unsafe {
            self.list.ClearState();
            self.swap.ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))
        }
    }

    /// The font atlas.
    pub fn set_atlas(&mut self, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
        assert_eq!(rgba.len(), width as usize * height as usize * 4);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let pixels = D3D11_SUBRESOURCE_DATA { pSysMem: rgba.as_ptr().cast(), SysMemPitch: width * 4, SysMemSlicePitch: 0 };
        let (mut texture, mut view) = (None, None);
        let how = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } },
        };
        // SAFETY: the pixels are `height` rows of `width * 4` bytes, checked above.
        unsafe {
            self.device.CreateTexture2D(&desc, Some(&pixels), Some(&mut texture))?;
            self.device.CreateShaderResourceView(&made(texture)?, Some(&how), Some(&mut view))?;
        }
        self.atlas = Some(made(view)?);
        Ok(())
    }

    /// Writes `parts` one after another into `stream`'s buffer.
    fn fill<'a>(&self, stream: &mut Stream, bind: D3D11_BIND_FLAG, size: usize, parts: impl Iterator<Item = &'a [u8]>) -> Result<ID3D11Buffer> {
        if stream.size < size || stream.buffer.is_none() {
            let room = size.next_power_of_two().max(1 << 16);
            let desc = D3D11_BUFFER_DESC { ByteWidth: room as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: bind.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() };
            let mut buffer = None;
            // SAFETY: a plain description and an out pointer of ours.
            unsafe { self.device.CreateBuffer(&desc, None, Some(&mut buffer))? };
            *stream = Stream { buffer, size: room };
        }
        let buffer = made(stream.buffer.clone())?;
        let mut to = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: the mapped buffer holds at least `size` bytes; the parts are checked against it.
        unsafe {
            self.list.Map(&buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut to))?;
            let mut at = 0;
            for part in parts {
                assert!(at + part.len() <= size);
                std::ptr::copy_nonoverlapping(part.as_ptr(), to.pData.cast::<u8>().add(at), part.len());
                at += part.len();
            }
            self.list.Unmap(&buffer, 0);
        }
        Ok(buffer)
    }

    /// Draws and shows a frame, held to the monitor's refresh.
    pub fn draw(&mut self, data: &imgui::DrawData, (width, height): (u32, u32)) -> Result<()> {
        const VERTEX: usize = size_of::<imgui::DrawVert>();
        const INDEX: usize = size_of::<imgui::DrawIdx>();
        fn plain<T>(list: &[T]) -> &[u8] {
            // SAFETY: Dear ImGui's vertices and indices are plain numbers without gaps.
            unsafe { std::slice::from_raw_parts(list.as_ptr().cast(), size_of_val(list)) }
        }
        // SAFETY: live objects of ours; every slice below lives through its call.
        unsafe {
            let target = match &self.target {
                Some(target) => target.clone(),
                None => {
                    let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
                    let mut view = None;
                    self.device.CreateRenderTargetView(&back, None, Some(&mut view))?;
                    let view = made(view)?;
                    self.target = Some(view.clone());
                    view
                }
            };
            let (mut vertices, mut indices) = (std::mem::take(&mut self.vertices), std::mem::take(&mut self.indices));
            let vertex = self.fill(&mut vertices, D3D11_BIND_VERTEX_BUFFER, data.total_vtx_count as usize * VERTEX, data.draw_lists().map(|l| plain(l.vtx_buffer())));
            let index = self.fill(&mut indices, D3D11_BIND_INDEX_BUFFER, data.total_idx_count as usize * INDEX, data.draw_lists().map(|l| plain(l.idx_buffer())));
            (self.vertices, self.indices) = (vertices, indices);
            let list = &self.list;
            let set = [2.0 / width as f32, -2.0 / height as f32, -1.0, 1.0];
            list.UpdateSubresource(&self.set, 0, None, set.as_ptr().cast(), 0, 0);
            list.ClearRenderTargetView(&target, &[0.0, 0.0, 0.0, 1.0]);
            list.OMSetRenderTargets(Some(&[Some(target)]), None);
            list.OMSetBlendState(&self.blend, None, u32::MAX);
            list.RSSetState(&self.raster);
            list.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: width as f32, Height: height as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            list.IASetInputLayout(&self.layout);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.IASetVertexBuffers(0, 1, Some(&Some(vertex?)), Some(&(VERTEX as u32)), Some(&0));
            list.IASetIndexBuffer(&index?, if INDEX == 2 { DXGI_FORMAT_R16_UINT } else { DXGI_FORMAT_R32_UINT }, 0);
            list.VSSetShader(&self.vs, None);
            list.VSSetConstantBuffers(0, Some(&[Some(self.set.clone())]));
            list.PSSetShader(&self.ps, None);
            list.PSSetShaderResources(0, Some(std::slice::from_ref(&self.atlas)));
            list.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            let (mut v, mut i) = (0, 0);
            for lists in data.draw_lists() {
                for command in lists.commands() {
                    if let imgui::DrawCmd::Elements { count, cmd_params } = command {
                        let [left, top, right, bottom] = cmd_params.clip_rect.map(|c| c.max(0.0) as i32);
                        if right > left && bottom > top {
                            list.RSSetScissorRects(Some(&[RECT { left, top, right, bottom }]));
                            list.DrawIndexed(count as u32, (i + cmd_params.idx_offset) as u32, (v + cmd_params.vtx_offset) as i32);
                        }
                    }
                }
                v += lists.vtx_buffer().len();
                i += lists.idx_buffer().len();
            }
            self.swap.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}
