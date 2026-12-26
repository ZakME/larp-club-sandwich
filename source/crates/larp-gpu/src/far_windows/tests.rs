use super::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface as _;

/// Numbers in turn, the same every run.
struct Dice(u32);

impl Dice {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() >> 8) as f32 / 16_777_216.0
    }
}

fn window(at: [f32; 3], a: [f32; 3], b: [f32; 3], kind: u32, cell: u32) -> [u8; WINDOW_IN] {
    let mut out = [0; WINDOW_IN];
    for i in 0..3 {
        out[4 * i..4 * i + 4].copy_from_slice(&at[i].to_le_bytes());
        for (side, from) in [(a, 12), (b, 18)] {
            let h = to_half(side[i].abs()) | if side[i] < 0.0 { 0x8000 } else { 0 };
            out[from + 2 * i..from + 2 * i + 2].copy_from_slice(&h.to_le_bytes());
        }
    }
    out[24..].copy_from_slice(&(kind | cell << 16 | 0xff00_0000).to_le_bytes());
    out
}

/// Towers around the place (0, 0), 600 to 1500 m off, their windows towards it.
fn town(dice: &mut Dice, towers: u32) -> Raw {
    let (mut windows, mut types) = (Vec::new(), Vec::new());
    for tower in 0..towers {
        let (turn, far) = (dice.between(0.0, std::f32::consts::TAU), dice.between(600.0, 1500.0));
        let (out, foot) = ([-turn.cos(), -turn.sin()], [turn.cos() * far, turn.sin() * far]);
        let along = [-out[1], out[0]];
        let first = windows.len() as u32;
        for floor in 0..12 {
            for column in 0..6 {
                let (s, z) = (column as f32 * 5.0 - 15.0, 10.0 + floor as f32 * 4.0);
                windows.push(window([foot[0] + along[0] * s, foot[1] + along[1] * s, z], [along[0] * 4.5, along[1] * 4.5, 0.0], [0.0, 0.0, 3.5], tower, dice.next() & 255));
            }
        }
        let middle = [foot[0], foot[1], 30.0];
        types.push(Type {
            levels: (tower % 3 != 0).then(|| ([middle; 5], [[400, 800]; 6])),
            middle,
            first,
            states: (first..windows.len() as u32).map(|_| dice.next() & 0x3fff_ffff).collect(),
            light: tower % 5,
            push: tower % 6,
        });
    }
    let lights = (0..5).map(|i| [u32::from(to_half(1.0)) | u32::from(to_half(0.5)) << 16, 40 + i, 1000 + i * 100 | 200 << 16, 0, [0, 0x40_c0ff][(i & 1) as usize]]).collect();
    let key = Key { id: 1, windows: windows.len() as u32, types: towers, windows_at: 1, types_at: 1 };
    Raw { key, windows, types, lights }
}

fn numbers() -> Numbers {
    Numbers {
        time: 77_105,
        cells: 16,
        gamma: 1.3,
        strength: 5.0,
        fade: 100.0,
        pane: 0.02,
        pane_most: 2.0,
        level: 2,
        atlas: 15,
        seed: 7,
        start: 0,
        factors: [0.5; 7],
        offs: [1.0, 0.5, 0.2, 0.2, 0.2, 0.2],
        palette: std::array::from_fn(|i| 0x30_4050 + i as u32 * 0x02_0301),
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[test]
fn the_tree_has_every_window_once_and_its_boxes_hold_them() {
    let raw = town(&mut Dice(5), 37);
    let packed = pack(&raw);
    let float = |at| f32::from_bits(word(&packed.bytes, at));
    let mut seen = vec![0; raw.windows.len()];
    let mut open = vec![(0usize, 0usize)];
    let mut deepest = 0;
    while let Some((node, deep)) = open.pop() {
        deepest = deepest.max(deep);
        let (first, count) = (word(&packed.bytes, NODE * node + 24) as usize, word(&packed.bytes, NODE * node + 28) as usize);
        if count == 0 {
            open.extend([(first, deep + 1), (first + 1, deep + 1)]);
            for kid in [first, first + 1] {
                for i in 0..3 {
                    assert!(float(NODE * node + 4 * i) <= float(NODE * kid + 4 * i));
                    assert!(float(NODE * node + 12 + 4 * i) >= float(NODE * kid + 12 + 4 * i));
                }
            }
            continue;
        }
        assert!(count <= LEAF);
        for w in first..first + count {
            seen[w] += 1;
            for i in 0..3 {
                let v = float(packed.windows_at + WINDOW * w + 4 * i);
                assert!(float(NODE * node + 4 * i) <= v && v <= float(NODE * node + 12 + 4 * i));
            }
        }
    }
    assert!(seen.iter().all(|&n| n == 1), "every window in one leaf");
    // (The shader's stack holds 32.)
    assert!(deepest < 32, "{deepest}");
    // Every window's own bytes are among them, with its state.
    let mut states: Vec<u32> = (0..raw.windows.len()).map(|w| word(&packed.bytes, packed.windows_at + WINDOW * w + 28)).collect();
    let mut were: Vec<u32> = raw.types.iter().flat_map(|t| t.states.clone()).collect();
    states.sort_unstable();
    were.sort_unstable();
    assert_eq!(states, were);
}

#[test]
fn a_window_without_a_kind_or_a_state_is_left_out() {
    let mut raw = town(&mut Dice(9), 2);
    raw.windows[0][24] = 9;
    raw.types[1].states.truncate(10);
    let packed = pack(&raw);
    assert_eq!((packed.types_at - packed.windows_at) / WINDOW, 71 + 10);
    raw.types.clear();
    assert!(pack(&raw).bytes.is_empty());
}

#[test]
fn halves_go_there_and_back() {
    for v in [0.0, 1.0, 0.5, 3.0, 0.02, 1e-5, 65504.0, 0.333_251_95] {
        assert!((half(to_half(v)) - v).abs() <= v * 0.0005 + 3e-8, "{v}");
    }
    assert_eq!((to_half(-1.0), to_half(f32::NAN), to_half(1e9), half(0xc000)), (0, 0, 0x7bff, -2.0));
}

#[test]
fn room_let_go_is_given_out_again_after_the_frames_under_way() {
    let mut room = Room::new(1024, 1024 + 3 * 256);
    let (a, b, c) = (room.take(200).unwrap(), room.take(256).unwrap(), room.take(1).unwrap());
    assert_eq!((a, b, c, room.take(1)), (1024, 1280, 1536, None));
    room.leave(10, b, 256);
    room.leave(10, a, 200);
    room.leave(11, c, 1);
    room.frame(10 + REST);
    assert_eq!(room.take(1), None);
    room.frame(11 + REST);
    assert_eq!(room.take(512), Some(1024));
    room.frame(12 + REST);
    assert_eq!(room.free, vec![(1536, 256)]);
}

#[test]
fn a_head_lies_as_the_shader_has_it() {
    let source = include_str!("../../../../shaders/replace/fa2057e001100025.compute.hlsl");
    let at = |name: &str| -> usize {
        let after = source.split(&format!("{name} = ")).nth(1).unwrap_or_else(|| panic!("{name}"));
        after.split('u').next().unwrap().parse().unwrap()
    };
    assert_eq!([at("NODE"), at("WINDOW"), at("TYPE"), at("GROUP"), at("FILE"), at("N_LIST")], [NODE, WINDOW, TYPE, LIGHT, FILE, LIST]);
    let mut n = numbers();
    (n.time, n.atlas, n.seed, n.start) = (91, 92, 93, 94);
    let placed = Placed { at: 512, packed: pack(&town(&mut Dice(3), 2)) };
    let head = head(&n, &[&placed]);
    for (name, value) in [("N_FILES", 1), ("N_TIME", 91), ("N_CELLS", 16), ("N_LEVEL", 2), ("N_ATLAS", 92), ("N_SEED", 93), ("N_START", 94)] {
        assert_eq!(word(&head, at(name)), value, "{name}");
    }
    for (name, value) in [("N_GAMMA", 1.3f32), ("N_STRENGTH", 5.0), ("N_FADE", 100.0), ("N_PANE", 0.02), ("N_PANE_MOST", 2.0), ("N_PUSH", 1.0), ("N_FACTORS", 0.5), ("N_OFFS", 1.0)] {
        assert_eq!(word(&head, at(name)), value.to_bits(), "{name}");
    }
    assert_eq!((word(&head, at("N_PALETTE") + 4), head.len()), (n.palette[1], LIST + FILE));
    assert!(at("N_PALETTE") + 4 * 65 <= LIST && word(&head, LIST + 24) == 512);
}

// ---- the program itself, on the card ----

/// What the pass reads beside the store.
struct Scene {
    size: [u32; 2],
    kind: u32,
    hits: Vec<u32>,
    words: Vec<u32>,
    depth: Vec<f32>,
    view: Vec<u8>,
    frame: Vec<u8>,
    sizes: Vec<u8>,
    /// The rooms' picture, as wide as high.
    room: Vec<u32>,
    /// How much light a metre of air takes away, the same everywhere.
    air: f32,
    real: Option<Real>,
}

/// The air of a shot of the game.
struct Real {
    /// The exposure, the air, the fog, the place and the sky's shape, by their slots.
    buffers: [(usize, Vec<u8>); 5],
    /// The air's ramp, the ground's fog and the rain.
    pictures: [([u32; 2], DXGI_FORMAT, Vec<u32>); 3],
}

/// Rooms with another shine from left to right and from top to bottom, and another in every cell.
fn rooms() -> Vec<u32> {
    let side = 16 * 8;
    (0..side * side)
        .map(|i| {
            let (x, y) = (i % side, i / side);
            let cell = x / 8 + y / 8 * 16;
            0xff00_0000 | (60 + 24 * (x % 8)) | (60 + 24 * (y % 8)) << 8 | (80 + cell / 2) << 16
        })
        .collect()
}

/// What a sampler that wraps and blends takes from `room`.
fn room_at(room: &[u32], uv: [f64; 2]) -> [f64; 3] {
    let side = room.len().isqrt();
    let at = uv.map(|v| v * side as f64 - 0.5);
    let part = at.map(|v| v - v.floor());
    let first = at.map(|v| (v.floor() as i64).rem_euclid(side as i64) as usize);
    std::array::from_fn(|c| {
        (0..4)
            .map(|k| {
                let texel = room[(first[1] + k / 2) % side * side + (first[0] + k % 2) % side];
                let share = |i: usize, far: bool| if far { part[i] } else { 1.0 - part[i] };
                f64::from(texel >> (8 * c) & 255) / 255.0 * share(0, k % 2 == 1) * share(1, k / 2 == 1)
            })
            .sum()
    })
}

fn code() -> Option<Vec<u8>> {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-replace").join(format!("{OWN}.compute.dxil"));
    std::fs::read(file).ok()
}

/// Runs the pass over `scene` with the files `raw`; the picture's light, and how long the card took in ms.
fn shine(scene: &Scene, raw: &[Raw], numbers: &Numbers) -> Option<(Vec<[f32; 4]>, f64)> {
    let (Some(host), Some(code)) = (crate::host::host(), code()) else {
        eprintln!("skip: no device, or the program is not compiled (build apps/larp first)");
        return None;
    };
    let device = &host.device;
    let made = |heap, desc: &D3D12_RESOURCE_DESC, state| {
        let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
        let mut out: Option<ID3D12Resource> = None;
        // SAFETY: plain creation.
        unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut out) }.unwrap();
        out.unwrap()
    };
    let plain = |bytes: usize| D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes.max(4) as u64,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let upload = |bytes: &[u8]| {
        let r = made(D3D12_HEAP_TYPE_UPLOAD, &plain(bytes.len()), D3D12_RESOURCE_STATE_GENERIC_READ);
        let mut to = std::ptr::null_mut();
        // SAFETY: a mapping of at least as many bytes.
        unsafe {
            r.Map(0, None, Some(&mut to)).unwrap();
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast::<u8>(), bytes.len());
        }
        r
    };
    // Everything on the card, as in the game, for the time it takes.
    let list = host.new_list().unwrap();
    let l = &list.list;
    let mut kept = Vec::new();
    let mut on_card = |bytes: &[u8]| {
        let (from, to) = (upload(bytes), made(D3D12_HEAP_TYPE_DEFAULT, &plain(bytes.len()), D3D12_RESOURCE_STATE_COMMON));
        // SAFETY: an open list, live buffers.
        unsafe { l.CopyBufferRegion(&to, 0, &from, 0, bytes.len() as u64) };
        kept.push(from);
        to
    };
    let bytes_of = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let picture = |size: [u32; 2], format, flags, state| {
        made(
            D3D12_HEAP_TYPE_DEFAULT,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(size[0]),
                Height: size[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: flags,
                ..Default::default()
            },
            state,
        )
    };
    let place = |r: &ID3D12Resource, foot: Option<D3D12_PLACED_SUBRESOURCE_FOOTPRINT>| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer, not let go.
        pResource: unsafe { std::mem::transmute_copy(r) },
        Type: if foot.is_some() { D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT } else { D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX },
        Anonymous: match foot {
            Some(f) => D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: f },
            None => D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        },
    };
    let foot = |size: [u32; 2], format, step: u32| D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        Offset: 0,
        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: size[0], Height: size[1], Depth: 1, RowPitch: (size[0] * step).next_multiple_of(256) },
    };
    let mut froms = Vec::new();
    let mut filled = |size: [u32; 2], format, words: &[u32]| {
        let to = picture(size, format, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
        let foot = foot(size, format, 4);
        let mut rows = Vec::new();
        for row in words.chunks(size[0] as usize) {
            rows.extend(bytes_of(row));
            rows.resize(rows.len().next_multiple_of(256), 0);
        }
        let from = upload(&rows);
        // SAFETY: as above.
        unsafe {
            l.CopyTextureRegion(&place(&to, None), 0, 0, 0, &place(&from, Some(foot)), None);
            l.ResourceBarrier(&[crate::host::transition(&to, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
        }
        froms.push(from);
        to
    };
    // The files behind one head, as `frame` lays them.
    let mut store_bytes = vec![0u8; HEAD];
    let placed: Vec<Placed> = raw
        .iter()
        .map(|r| {
            let packed = pack(r);
            let at = store_bytes.len();
            store_bytes.extend(&packed.bytes);
            Placed { at, packed }
        })
        .collect();
    let first = head(numbers, &placed.iter().filter(|p| !p.packed.bytes.is_empty()).collect::<Vec<_>>());
    store_bytes[..first.len()].copy_from_slice(&first);

    let mut heap: Option<ID3D12DescriptorHeap> = None;
    let heap: ID3D12DescriptorHeap = {
        let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 16, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 };
        // SAFETY: plain creation.
        heap.insert(unsafe { device.CreateDescriptorHeap(&desc) }.unwrap()).clone()
    };
    // SAFETY: plain queries.
    let (start, step) = unsafe { (heap.GetCPUDescriptorHandleForHeapStart().ptr, device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize) };
    let slot = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + step * i };
    let raw_view = |i: usize, r: &ID3D12Resource, bytes: usize, format, flags| {
        let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D12_BUFFER_SRV { FirstElement: 0, NumElements: (bytes / 4) as u32, StructureByteStride: 0, Flags: flags } },
        };
        // SAFETY: a live resource and a slot of the heap.
        unsafe { device.CreateShaderResourceView(r, Some(&desc), slot(i)) };
    };
    let hits = on_card(&bytes_of(&scene.hits));
    raw_view(0, &hits, scene.hits.len() * 4, DXGI_FORMAT_R32_FLOAT, D3D12_BUFFER_SRV_FLAG_NONE);
    // The air: nothing but the light's end with the distance, which is 1 here.
    let mut fog = vec![0u8; 4096];
    for (at, v) in [(0xa14, 1.0), (0xb74, 1.0), (0xb7c, 1.0), (0x808, 1e5), (0x428, scene.air), (0x380, 1.0), (0x384, 1.0), (0x388, 1.0)] {
        fog[at..at + 4].copy_from_slice(&f32::to_le_bytes(v));
    }
    let nothing = vec![0u8; 8192];
    let mut exposure = nothing.clone();
    exposure[4..8].copy_from_slice(&1f32.to_le_bytes());
    let mut buffers = vec![hits];
    for (i, bytes) in [(1, &scene.view), (5, &scene.frame), (6, &scene.sizes), (7, &exposure), (8, &nothing), (9, &fog), (10, &nothing), (14, &nothing)] {
        let bytes = scene.real.iter().flat_map(|r| &r.buffers).find(|b| b.0 == i).map_or(bytes, |b| &b.1);
        let r = on_card(bytes);
        raw_view(i, &r, bytes.len(), DXGI_FORMAT_R32_TYPELESS, D3D12_BUFFER_SRV_FLAG_RAW);
        buffers.push(r);
    }
    let (store, shifts) = (on_card(&store_bytes), on_card(&nothing));
    let depth: Vec<u32> = scene.depth.iter().map(|d| d.to_bits()).collect();
    let none = ([1, 1], DXGI_FORMAT_R32_FLOAT, vec![0]);
    let [ramp, ground, rain] = scene.real.as_ref().map_or([&none; 3], |r| r.pictures.each_ref());
    let pictures = [
        (2, filled(scene.size, DXGI_FORMAT_R32_UINT, &scene.words)),
        (3, filled(scene.size, DXGI_FORMAT_R32_FLOAT, &depth)),
        (11, filled(ramp.0, ramp.1, &ramp.2)),
        (12, filled(ground.0, ground.1, &ground.2)),
        (13, filled(rain.0, rain.1, &rain.2)),
        (15, filled([scene.room.len().isqrt() as u32; 2], DXGI_FORMAT_R8G8B8A8_UNORM, &scene.room)),
    ];
    for (i, r) in &pictures {
        // SAFETY: as above.
        unsafe { device.CreateShaderResourceView(r, None, slot(*i)) };
    }
    let format = DXGI_FORMAT_R32G32B32A32_FLOAT;
    let light = picture(scene.size, format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    // SAFETY: as above.
    unsafe { device.CreateUnorderedAccessView(&light, None, None, slot(4)) };
    let back_foot = foot(scene.size, format, 16);
    let pitch = back_foot.Footprint.RowPitch as usize;
    let back = made(D3D12_HEAP_TYPE_READBACK, &plain(pitch * scene.size[1] as usize), D3D12_RESOURCE_STATE_COPY_DEST);
    let times = made(D3D12_HEAP_TYPE_READBACK, &plain(16), D3D12_RESOURCE_STATE_COPY_DEST);
    let mut out = Vec::new();
    // SAFETY: an open list with live resources, waited for before anything is let go.
    let took = unsafe {
        let mut stamps: Option<ID3D12QueryHeap> = None;
        device.CreateQueryHeap(&D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 }, &mut stamps).unwrap();
        let stamps = stamps.unwrap();
        let mut views = [0; VIEWS.len()];
        for (i, v) in views.iter_mut().enumerate() {
            *v = i as u32;
        }
        let run = Run { views, kind: scene.kind, head: 0, test: 0, shifts: shifts.GetGPUVirtualAddress(), store: store.GetGPUVirtualAddress(), groups: scene.size.map(|s| s.div_ceil(8)) };
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        crate::barriers::sync_on(l).unwrap();
        // (The picture begins as nothing: its memory is not promised to.)
        let gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: heap.GetGPUDescriptorHandleForHeapStart().ptr + 4 * step as u64 };
        let mut plain_heap: Option<ID3D12DescriptorHeap> = None;
        let own = plain_heap
            .insert(device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 1, ..Default::default() }).unwrap())
            .GetCPUDescriptorHandleForHeapStart();
        device.CreateUnorderedAccessView(&light, None, None, own);
        l.ClearUnorderedAccessViewFloat(gpu, own, &light, &[0.0; 4], &[]);
        crate::barriers::sync_on(l).unwrap();
        l.EndQuery(&stamps, D3D12_QUERY_TYPE_TIMESTAMP, 0);
        let pass = Pass::make(device, &code).unwrap();
        pass.record(l, &run);
        crate::barriers::sync_on(l).unwrap();
        l.EndQuery(&stamps, D3D12_QUERY_TYPE_TIMESTAMP, 1);
        l.ResolveQueryData(&stamps, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &times, 0);
        l.ResourceBarrier(&[crate::host::transition(&light, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        l.CopyTextureRegion(&place(&back, Some(back_foot)), 0, 0, 0, &place(&light, None), None);
        l.Close().unwrap();
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).unwrap();
        queue.ExecuteCommandLists(&[Some(l.cast().unwrap())]);
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        queue.Signal(&fence, 1).unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while fence.GetCompletedValue() < 1 {
            assert!(std::time::Instant::now() < until, "the pass never finished");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        device.GetDeviceRemovedReason().unwrap();
        let mut at = std::ptr::null_mut();
        back.Map(0, None, Some(&mut at)).unwrap();
        for y in 0..scene.size[1] as usize {
            out.extend_from_slice(std::slice::from_raw_parts(at.cast::<u8>().add(pitch * y).cast::<[f32; 4]>(), scene.size[0] as usize));
        }
        times.Map(0, None, Some(&mut at)).unwrap();
        let t = at.cast::<[u64; 2]>().read();
        (t[1] - t[0]) as f64 / queue.GetTimestampFrequency().unwrap() as f64 * 1e3
    };
    Some((out, took))
}

/// The rule once more, one window after the other, for a way from `from` along `dir`, `before` metres from the eye.
fn by_hand(raw: &[Raw], n: &Numbers, scene: &Scene, from: [f64; 3], dir: [f64; 3], before: f64, end: f64, squash: f64, size_at: f64) -> ([f64; 3], u32) {
    const PANES: [[f64; 3]; 8] =
        [[15., 12.5, 12.5], [30., 7.5, 10.], [50., 15., 7.5], [45., 40., 40.], [22.5, 12.5, 15.], [200., 125., 125.], [30., 40., 40.], [350., 200., 150.]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let far = |a: [f32; 3], b: [f64; 3]| (0..3).map(|i| (f64::from(a[i]) - b[i]).powi(2)).sum::<f64>().sqrt();
    // (All distances are from the eye behind the mirror.)
    let eye: [f64; 3] = std::array::from_fn(|i| from[i] - dir[i] * before);
    let (mut sum, mut met) = ([0.0; 3], 0);
    for file in raw {
        for (index, w) in file.windows.iter().enumerate() {
            let edge = |i: usize| f64::from(half(u16::from_le_bytes([w[12 + 2 * i], w[13 + 2 * i]])));
            let pos: [f64; 3] = std::array::from_fn(|i| f64::from(f32::from_bits(word(w, 4 * i))));
            let (a, b): ([f64; 3], [f64; 3]) = (std::array::from_fn(edge), std::array::from_fn(|i| edge(3 + i)));
            let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let long = dot(c, c).sqrt();
            let slant = dot(c, dir) / long;
            if !(long > 0.0) || slant.abs() < 1e-5 {
                continue;
            }
            let nrm = c.map(|c| c / long);
            let away: [f64; 3] = std::array::from_fn(|i| pos[i] - from[i]);
            let plain = dot(away, nrm) / slant;
            let s = ((before + plain) * squash / size_at).clamp(1.0, 4.0);
            let kind = (word(w, 24) & 0xffff) as usize;
            let Some(of) = file.types.get(kind) else { continue };
            let Some(&state) = (index as u32).checked_sub(of.first).and_then(|i| of.states.get(i as usize)) else { continue };
            let reach = |r: [u16; 2], level: usize| f64::from(r[1]) + (f64::from(r[0]) - f64::from(r[1])) * f64::from(n.factors[level]);
            let (hi, push) = match &of.levels {
                Some((m, r)) => (
                    reach(r[n.level as usize], n.level as usize),
                    (n.start as usize..5).find(|&i| far(m[i], eye) < reach(r[i], i)).unwrap_or(5),
                ),
                None => (f64::from(f32::from_bits(NO_LEVELS.load(Relaxed))), of.push as usize),
            };
            let (d, lo) = (far(of.middle, eye), (hi - f64::from(n.fade)).max(0.0));
            let fade = if hi > lo { ((d - lo) / (hi - lo)).clamp(0.0, 1.0) } else { f64::from(u8::from(d >= hi)) };
            let off = s * f64::from(n.offs[push]);
            let t = plain + off / slant;
            if fade <= 0.0 || t <= 0.0 || t > end {
                continue;
            }
            let x: [f64; 3] = std::array::from_fn(|i| from[i] + dir[i] * t - pos[i] - nrm[i] * off - 0.5 * (s - 1.0) * (a[i] + b[i]));
            let (aa, bb, ab) = (dot(a, a), dot(b, b), dot(a, b));
            let (xa, xb, den) = (-dot(x, a), -dot(x, b), (aa * bb - ab * ab) * s);
            let (u, v) = ((xa * bb - xb * ab) / den, (xb * aa - xa * ab) / den);
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let g = file.lights[of.light as usize];
            let mut h = (state >> 6 & 63).wrapping_add(g[1]).wrapping_add(n.seed);
            h ^= h >> 16;
            h = h.wrapping_mul(0x85eb_ca6b);
            h ^= h >> 13;
            h = h.wrapping_mul(0xc2b2_ae35);
            h ^= h >> 16;
            let span = (g[2] >> 16) * 60;
            let late = n.time >= (g[2] & 0xffff) * 60 + if span == 0 { 0 } else { h % span };
            let bright = if state >> 29 & 1 != 0 { 1.0 } else { half((if late { g[0] } else { g[0] >> 16 }) as u16) };
            let colour = match (if late { g[3] } else { g[4] }, state >> 28 & 1, state >> 31) {
                (0, 1, _) => 0,
                (0, _, 1) if g[3] & 0xff_ffff != 0 => g[3],
                (0, ..) => n.palette[(state & 63) as usize],
                (c, ..) => c,
            };
            let pane = (f64::from(n.pane) / slant.abs().max(1e-4)).min(f64::from(n.pane_most));
            // The corner itself is at the right of its room, the one an edge A away at the left; the top of both is at the top.
            let cell = word(w, 24) >> 16 & 255;
            let picture = room_at(&scene.room, [(f64::from(cell % n.cells) + 1.0 - u) / f64::from(n.cells), (f64::from(cell / n.cells) + v) / f64::from(n.cells)]);
            let first = (t / (t * 0.005).round_ties_even().max(1.0)).max(1e-6).min(t.max(0.01));
            let left = (-f64::from(scene.air) * (first + (t - 200.0).max(0.0))).exp();
            let mut any = false;
            for (i, sum) in sum.iter_mut().enumerate() {
                let c = f64::from(colour >> (8 * i) & 255) / 255.0 * f64::from(bright) * fade * (-pane * PANES[(state >> 12 & 7) as usize][i]).exp();
                let c = (c.min(1.0) * 255.0).round() / 255.0;
                any |= c > 0.0;
                *sum += left * c * picture[i].powf(f64::from(n.gamma)) * f64::from(n.strength);
            }
            met += u32::from(any);
        }
    }
    (sum, met)
}

/// Compares the card's picture with the rule by hand at every `each`th ray: how many ways met a window by both, by one only.
fn compare(scene: &Scene, raw: &[Raw], n: &Numbers, light: &[[f32; 4]], mut some: impl FnMut(usize) -> bool) -> (u32, u32, u32) {
    let f = |bytes: &[u8], at: usize| f64::from(f32::from_bits(word(bytes, at)));
    let (wide, high) = (f(&scene.view, 68), f(&scene.view, 72));
    let world: [f64; 3] = std::array::from_fn(|i| -f(&scene.frame, 192 + 4 * i));
    let across = f(&scene.sizes, 16 * scene.kind as usize) as usize;
    assert_eq!((across, f(&scene.sizes, 16 * (scene.kind as usize + 3)) as usize), (wide as usize, wide as usize), "a full grid");
    let (mut both, mut one, mut wrong) = (0, 0, 0);
    for (i, &w) in scene.words.iter().enumerate() {
        let (x, y) = (i % scene.size[0] as usize, i / scene.size[0] as usize);
        let at = 3 * (y * across + x);
        if x >= across || y >= high as usize || w == u32::MAX || w >> 31 == 0 || w >> 29 & 1 != 0 || scene.hits[at + 1] == 0 || !some(i) {
            continue;
        }
        let ndc = [2.0 * (x as f64 + 0.5) / wide - 1.0, 1.0 - 2.0 * (y as f64 + 0.5) / high, 1.0];
        let ray: [f64; 3] = std::array::from_fn(|r| (0..3).map(|c| f(&scene.view, 16 + 12 * r + 4 * c) * ndc[c]).sum());
        let along = ray.iter().map(|r| r * r).sum::<f64>().sqrt();
        let e = [f64::from(w & 0xfff), f64::from(w >> 12 & 0xfff)].map(|v| v * 2.0 / 4095.0 - 1.0);
        let z = 1.0 - e[0].abs() - e[1].abs();
        let fold = (-z).max(0.0);
        let m = [e[0] + if e[0] >= 0.0 { -fold } else { fold }, e[1] + if e[1] >= 0.0 { -fold } else { fold }, z];
        let l = m.iter().map(|m| m * m).sum::<f64>().sqrt();
        let m = m.map(|m| m / l);
        let turned = (0..3).map(|k| ray[k] / along * m[k]).sum::<f64>();
        let dir: [f64; 3] = std::array::from_fn(|k| ray[k] / along - 2.0 * turned * m[k]);
        let depth = f64::from(scene.depth[i]);
        let from: [f64; 3] = std::array::from_fn(|k| ray[k] * depth * 0.9995 + world[k]);
        let bits = (scene.hits[at] & 0x7fff).min(0x7bfe) as u16;
        let sky = scene.hits[at + 2] >> 31 == 0 || scene.hits[at + 1] & 0x3ff == 0x3ff;
        let end = if sky { 1e6 } else { f64::from(half(bits)) + 0.5 * f64::from(half(bits + 1) - half(bits)) };
        let (sum, met) = by_hand(raw, n, scene, from, dir, depth * along, end, 1.0 / along, high * f(&scene.frame, 84));
        let got = light[i];
        match (met > 0, got[0] + got[1] + got[2] > 0.0) {
            (true, true) => {
                both += 1;
                if (0..3).any(|k| (f64::from(got[k]) - sum[k]).abs() > 0.02 * sum[k] + 0.03) {
                    wrong += 1;
                }
            }
            (false, false) => {}
            _ => one += 1,
        }
    }
    (both, one, wrong)
}

#[test]
fn the_card_meets_the_windows_the_rule_by_hand_meets() {
    NO_LEVELS.store(700f32.to_bits(), Relaxed);
    let mut dice = Dice(77);
    let raw = [town(&mut dice, 200), town(&mut dice, 150)];
    let raw = raw.map(|mut r| {
        // (Colours that are never nothing.)
        r.types.iter_mut().flat_map(|t| &mut t.states).for_each(|s| *s &= !(1 << 28));
        r
    });
    // An eye at (5, 5, 20) that looks along x, 1 m before panes that lean every way.
    let size = [192u32, 128];
    let texels = (size[0] * size[1]) as usize;
    let mut view = vec![0u8; 288];
    let mut set = |at: usize, v: f32| view[at..at + 4].copy_from_slice(&v.to_le_bytes());
    for (i, v) in [0.0, 0.0, 1.0, -0.9, 0.0, 0.0, 0.0, 0.5, 0.0].into_iter().enumerate() {
        set(16 + 4 * i, v);
    }
    set(68, size[0] as f32);
    set(72, size[1] as f32);
    let mut frame = vec![0u8; 480];
    // (So that windows past 1 km grow.)
    frame[84..88].copy_from_slice(&(1000.0 / size[1] as f32).to_le_bytes());
    for (i, v) in [-5f32, -5.0, -20.0].into_iter().enumerate() {
        frame[192 + 4 * i..196 + 4 * i].copy_from_slice(&v.to_le_bytes());
    }
    let mut sizes = vec![0u8; 832];
    for at in [16, 64] {
        for (i, v) in [size[0] as f32, size[1] as f32, 1.0 / size[0] as f32, 1.0 / size[1] as f32].into_iter().enumerate() {
            sizes[at + 4 * i..at + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    let mut scene = Scene { size, kind: 1, hits: Vec::new(), words: Vec::new(), depth: vec![1.0; texels], view, frame, sizes, room: rooms(), air: 0.0, real: None };
    for i in 0..texels {
        // Every seventh has no ray; every fifth hits something at 900 m.
        let level = 1900 + dice.next() % 300;
        scene.words.push(if i % 7 == 0 { 0x0000_0123 } else { 1 << 31 | level << 12 | dice.next() & 0xfff });
        scene.hits.extend(if i % 5 == 0 { [u32::from(to_half(900.0)), 5, 1 << 31] } else { [0x7bff, 0x3ff, 0] });
    }
    let mut light = Vec::new();
    for air in [0.0, 0.0015] {
        scene.air = air;
        let Some((shone, took)) = shine(&scene, &raw, &numbers()) else { return };
        let (both, one, wrong) = compare(&scene, &raw, &numbers(), &shone, |_| true);
        eprintln!("air {air}: {both} ways met windows, {one} by one of the two only, {wrong} with another light; {took:.3} ms");
        assert!(both > 300 && one * 200 < both && wrong * 200 < both, "{both} {one} {wrong}");
        light = shone;
    }
    assert!((0..texels).step_by(7).all(|i| light[i] == [0.0; 4]), "no ray, no window");
}

/// A shot of the game: `LARP_FAR_WINDOWS_SHOT` names a folder with `files.bin` (the title's files), `numbers.bin` and the views of
/// the reflections' trace; the light the pass adds goes to `out.bin`, and through the shot's own air (if it is there) to `out-air.bin`.
#[test]
fn a_shot_of_the_game() {
    let Some(folder) = std::env::var_os("LARP_FAR_WINDOWS_SHOT").map(std::path::PathBuf::from) else { return };
    let bytes = |name: &str| std::fs::read(folder.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let words = |name: &str| bytes(name).chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<u32>>();
    let w = words("numbers.bin");
    let f = |i: usize| f32::from_bits(w[i]);
    let n = Numbers {
        time: w[0], cells: w[1], gamma: f(2), strength: f(3), fade: f(4), pane: f(5), pane_most: f(6), level: w[7], atlas: 15, seed: w[8], start: w[9],
        factors: std::array::from_fn(|i| f(10 + i)), offs: std::array::from_fn(|i| f(17 + i)), palette: std::array::from_fn(|i| w[23 + i]),
    };
    NO_LEVELS.store(w[88], Relaxed);
    let (size, kind) = ([w[89], w[90]], w[91]);
    let file = words("files.bin");
    let mut at = 0;
    let mut take = |count: usize| {
        at += count;
        file[at - count..at].to_vec()
    };
    let mut raw = Vec::new();
    for id in 0..take(1)[0] {
        let [windows, types, lights] = <[u32; 3]>::try_from(take(3)).unwrap();
        let of = (0..types)
            .map(|_| {
                let h = take(32);
                let states = take(h[31] as usize);
                let f = |i: usize| f32::from_bits(h[i]);
                Type {
                    levels: (h[3] != 0).then(|| (std::array::from_fn(|l| std::array::from_fn(|k| f(4 + 3 * l + k))), std::array::from_fn(|l| [h[19 + l] as u16, (h[19 + l] >> 16) as u16]))),
                    middle: [f(0), f(1), f(2)], first: h[28], light: h[29], push: h[30], states,
                }
            })
            .collect();
        let lights = (0..lights).map(|_| <Light>::try_from(take(5)).unwrap()).collect();
        let bytes: Vec<u8> = take(7 * windows as usize).iter().flat_map(|w| w.to_le_bytes()).collect();
        let windows_in = bytes.chunks_exact(WINDOW_IN).map(|c| c.try_into().unwrap()).collect();
        raw.push(Raw { key: Key { id, windows, types, windows_at: 1, types_at: 1 }, windows: windows_in, types: of, lights });
    }
    let begun = std::time::Instant::now();
    let packed: Vec<Packed> = raw.iter().map(pack).collect();
    eprintln!("{} files, {} bytes, sorted in {:?}", packed.len(), packed.iter().map(|p| p.bytes.len()).sum::<usize>(), begun.elapsed());
    let depth = words("depth.bin").into_iter().map(f32::from_bits).collect();
    let mut scene = Scene { size, kind, hits: words("hits.bin"), words: words("words.bin"), depth, view: bytes("view.bin"), frame: bytes("frame.bin"), sizes: bytes("sizes.bin"), room: vec![u32::MAX], air: 0.0, real: None };
    let Some((light, took)) = shine(&scene, &raw, &n) else { return };
    let lit: Vec<usize> = (0..light.len()).filter(|&i| light[i][..3].iter().any(|&c| c > 0.0)).collect();
    eprintln!("{} pixels gain light; {took:.3} ms", lit.len());
    std::fs::write(folder.join("out.bin"), light.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    // By hand: some of those, and some of all.
    let mut turn = 0;
    let (step, all) = ((lit.len() / 200).max(1), (light.len() / 200).max(1));
    let (both, one, wrong) = compare(&scene, &raw, &n, &light, |i| {
        turn += 1;
        let of = lit.binary_search(&i);
        of.is_ok_and(|k| k % step == 0) || turn % all == 0
    });
    eprintln!("by hand: {both} meet windows both ways, {one} one way only, {wrong} with another light");
    assert!(one * 50 <= both && wrong * 50 <= both, "{both} {one} {wrong}");
    // The most work there can be: nothing stops a ray.
    let hits = std::mem::replace(&mut scene.hits, [0x7bff, 0x3ff, 0].repeat(light.len()));
    if let Some((_, took)) = shine(&scene, &raw, &n) {
        eprintln!("every ray to the end of the world: {took:.3} ms");
    }
    scene.hits = hits;
    if !folder.join("fog.bin").exists() {
        return;
    }
    let format = |of: i32, size: [u32; 2], name: &str| (size, DXGI_FORMAT(of), words(name));
    scene.real = Some(Real {
        buffers: [(7, bytes("exposure.bin")), (8, bytes("air.bin")), (9, bytes("fog.bin")), (10, bytes("place.bin")), (14, bytes("shape.bin"))],
        pictures: [format(26, [32, 4], "ramp.bin"), format(26, [256, 256], "ground.bin"), format(41, [256, 256], "rain.bin")],
    });
    let Some((light, took)) = shine(&scene, &raw, &n) else { return };
    eprintln!("through the shot's air: {took:.3} ms");
    std::fs::write(folder.join("out-air.bin"), light.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
