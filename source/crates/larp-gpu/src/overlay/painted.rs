//! The F9 performance panels, painted asynchronously: Small (one frosted line) and Medium
//! (Vice City rounded dark-plum card with sunset bar, FPS graph, AVG/1% low/MAX, and VRAM pools).

mod canvas;
mod medium;
mod paint;
mod small;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::hostmem::{Place, Pool};
use paint::{MediumSnapshot, PaintJob, Snapshot};

/// How often the panel is painted anew.
const EVERY: Duration = Duration::from_millis(500);
/// What the 1% low, AVG, and MAX stats are rolled over.
const MINUTE_MS: f64 = 60_000.0;
/// After the panel opens, frames are not counted for this long.
const WARM_MS: f64 = 2000.0;
/// Shortest window for rate calculation.
const MIN_RATE_MS: f64 = 100.0;
/// Recent frames kept for the medium bar histogram.
const HIST_SAMPLES: usize = 96;
/// Pool threshold below which allocations roll into "the smaller ones".
const ROW_LEAST: u64 = 64 << 20;

/// The output's size the panel was last asked for, as `width << 32 | height`.
static OUTPUT: AtomicU64 = AtomicU64::new(0);

/// The frames recorded while either Small or Medium panel shows.
struct Recorder {
    start: Instant,
    /// The last minute's counted frames: `(ms_since_start, frame_ms)`.
    minute: VecDeque<(f64, f32)>,
    /// Recent frame times (ms) for the Medium bar histogram.
    times: VecDeque<f32>,
    /// The presents' count and time at the last paint, and title frames since.
    counts: (u64, f64, u32),
    last_paint: f64,
    last_frame: Option<Instant>,
    to_paint: Sender<PaintJob>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// One of the title's frames reached the host's present while F9 shows.
pub(super) fn frame(presents: u64) {
    // (local) The plain Dear ImGui interface draws the read-out itself (`super::dear`).
    if super::dear::selected() {
        super::dear::title_frame();
        return;
    }
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    let size = super::perf::size();
    if size == super::perf::Size::Off {
        return;
    }
    let r = held.get_or_insert_with(|| Recorder {
        start: Instant::now(),
        minute: VecDeque::new(),
        times: VecDeque::with_capacity(HIST_SAMPLES + 1),
        counts: (presents, 0.0, 0),
        last_paint: -1e9,
        last_frame: None,
        to_paint: painter(),
    });
    let at = Instant::now();
    let now = at.duration_since(r.start).as_secs_f64() * 1000.0;
    let ms = r
        .last_frame
        .replace(at)
        .map_or(0.0, |last| at.duration_since(last).as_secs_f32() * 1000.0);
    r.counts.2 += 1;
    if ms > 0.0 {
        r.times.push_back(ms);
        while r.times.len() > HIST_SAMPLES {
            r.times.pop_front();
        }
        if now >= WARM_MS {
            r.minute.push_back((now, ms));
            while r.minute.front().is_some_and(|f| now - f.0 > MINUTE_MS) {
                r.minute.pop_front();
            }
        }
    }
    if now - r.last_paint < EVERY.as_secs_f64() * 1000.0 || now - r.counts.1 < MIN_RATE_MS {
        return;
    }
    r.last_paint = now;
    let job = match size {
        super::perf::Size::Small => PaintJob::Small(r.snapshot(now, presents)),
        super::perf::Size::Medium => PaintJob::Medium(r.medium_snapshot(now, presents)),
        super::perf::Size::Off => return,
    };
    let _ = r.to_paint.send(job);
}

/// F9 or the menu changed the panel's size: resets recorder only when hidden.
pub(super) fn sized(size: super::perf::Size) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if size == super::perf::Size::Off {
        *held = None;
        super::hide_corner();
    } else if let Some(r) = held.as_mut() {
        // Trigger an immediate paint of the newly selected panel size.
        r.last_paint = -1e9;
    }
}

fn pool_color(pool: Pool) -> ([u8; 3], bool) {
    match pool {
        Pool::Streamed => ([66, 212, 255], true),
        Pool::Textures => ([255, 134, 88], true),
        Pool::Geometry => ([180, 128, 255], true),
        Pool::AliasPool => ([245, 206, 98], true),
        Pool::RayTracing => ([66, 224, 178], true),
        Pool::FedHeap => ([255, 108, 172], true),
        Pool::Copies => ([96, 206, 142], true),
        Pool::Bind => ([80, 214, 214], true),
        Pool::FrameGen => ([244, 124, 206], true),
        Pool::Sharpen => ([140, 232, 176], true),
        Pool::Upload => ([168, 196, 92], false),
        Pool::ReadBack => ([204, 164, 126], false),
        Pool::Diagnostics => ([164, 164, 196], false),
    }
}

fn upscaler_label(fg: (u32, &'static str, bool, bool)) -> String {
    let base = match crate::dlss::effective_upscaler() {
        crate::dlss::DLSS_RR => "DLSS RR",
        crate::dlss::DLSS => "DLSS",
        crate::dlss::FSR => "FSR",
        crate::dlss::XESS => "XeSS",
        _ => "",
    };
    if fg.0 > 1 {
        let fg_tag = format!("FG {}x", fg.0);
        if base.is_empty() { fg_tag } else { format!("{base} / {fg_tag}") }
    } else {
        base.to_owned()
    }
}

fn fast1_and_avg_ms(times: impl ExactSizeIterator<Item = f32> + Clone) -> (Option<f32>, Option<f32>) {
    let count = times.len();
    if count < 100 {
        return (None, None);
    }
    let mut samples: Vec<f32> = times.filter(|&ms| ms > 0.0).collect();
    if samples.len() < 100 {
        return (None, None);
    }
    let avg = samples.iter().sum::<f32>() / samples.len() as f32;
    let fastest_k = samples.len().div_ceil(100);
    samples.select_nth_unstable_by(fastest_k - 1, f32::total_cmp);
    let fast_avg = samples[..fastest_k].iter().sum::<f32>() / fastest_k as f32;
    (Some(avg), Some(fast_avg))
}

impl Recorder {
    fn snapshot(&mut self, now: f64, presents: u64) -> Snapshot {
        let (presents0, at0, frames) = self.counts;
        let secs = ((now - at0) / 1000.0).max(0.001);
        let title = f64::from(frames) / secs;
        let screen = (presents - presents0) as f64 / secs;
        self.counts = (presents, now, 0);
        let lows = super::perf::frame_lows(self.minute.iter().map(|f| f.1));
        let (times, _, amd, streamline) = super::perf::generation();
        let (_, height) = output();
        Snapshot {
            fps: title,
            frame_ms: if title > 0.0 { 1000.0 / title } else { 0.0 },
            low1_fps: lows.map_or(0.0, |[ms, _, _]| 1000.0 / f64::from(ms)),
            generation: (times, amd),
            screen_fps: if times > 1 && streamline {
                title * f64::from(times)
            } else if times > 1 {
                screen
            } else {
                title
            },
            counted: lows.is_some(),
            height,
        }
    }

    fn medium_snapshot(&mut self, now: f64, presents: u64) -> MediumSnapshot {
        let (presents0, at0, frames) = self.counts;
        let secs = ((now - at0) / 1000.0).max(0.001);
        let title = f64::from(frames) / secs;
        let screen = (presents - presents0) as f64 / secs;
        self.counts = (presents, now, 0);

        let lows = super::perf::frame_lows(self.minute.iter().map(|f| f.1));
        let (avg_ms, max_ms) = fast1_and_avg_ms(self.minute.iter().map(|f| f.1));
        let low1_ms = lows.map(|[ms, _, _]| ms);

        let fg = super::perf::generation();
        let (width, height) = output();
        let (gpu_busy, gpu_copied_mb) = super::perf::busy_and_copied();
        let [made, loaded, making, waiting] = crate::pipeline::host_counts();
        let compiling = (waiting > 0).then(|| (making, waiting.saturating_sub(making)));

        let groups = crate::host::host().and_then(|h| h.video_memory_groups());
        let (vram_budget, vram_used, shared_budget, shared_used) = groups
            .map_or((0, 0, 0, 0), |[own, shared]| (own[0], own[1], shared[0], shared[1]));
        let vram_target = crate::cardmem::figures().map_or(vram_budget, |f| f.target());

        let alloc = crate::hostmem::now();
        let mut pools: Vec<(String, u64, [u8; 3], bool)> = alloc
            .largest(Place::Card)
            .into_iter()
            .map(|(p, bytes)| {
                let (col, bright) = pool_color(p);
                (p.name().to_owned(), bytes, col, bright)
            })
            .collect();
        if alloc.free[Place::Card as usize] > 0 {
            pools.push((
                larp_core::i18n::text("perf.heaps_free").to_owned(),
                alloc.free[Place::Card as usize],
                [142, 138, 156],
                false,
            ));
        }
        pools.sort_by_key(|p| std::cmp::Reverse(p.1));
        let named = alloc.total(Place::Card);
        let unnamed = vram_used.saturating_sub(named);

        let mut bar_segments: Vec<(u64, [u8; 3])> = pools.iter().map(|p| (p.1, p.2)).collect();
        if unnamed > 0 {
            bar_segments.push((unnamed, [104, 100, 122]));
            let at = pools.iter().position(|p| p.1 < unnamed).unwrap_or(pools.len());
            pools.insert(
                at,
                (larp_core::i18n::text("perf.unnamed_vram").to_owned(), unnamed, [138, 134, 152], false),
            );
        }
        const MAX_POOL_ROWS: usize = 6;
        let mut small: u64 = pools.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        pools.retain(|p| p.1 >= ROW_LEAST);
        if pools.len() > MAX_POOL_ROWS {
            small += pools.drain(MAX_POOL_ROWS..).map(|p| p.1).sum::<u64>();
        }
        if small > 0 {
            pools.push((
                larp_core::i18n::text("perf.smaller_pools").to_owned(),
                small,
                [162, 158, 174],
                false,
            ));
        }

        MediumSnapshot {
            gpu_name: super::perf::gpu_name(),
            width,
            height,
            upscaler_line: upscaler_label(fg),
            fps: title,
            screen_fps: if fg.0 > 1 && fg.3 {
                title * f64::from(fg.0)
            } else if fg.0 > 1 {
                screen
            } else {
                title
            },
            frame_ms: if title > 0.0 { 1000.0 / title } else { 0.0 },
            generation: (fg.0, fg.2),
            times: self.times.iter().copied().collect(),
            avg_ms,
            low1_ms,
            max_ms,
            gpu_busy,
            gpu_copied_mb,
            cpu_ms: {
                let c = larp_core::flight::last_cpu_ms();
                (c.is_finite() && c > 0.0).then_some(c)
            },
            draws_per_frame: super::perf::draws_per_frame(),
            commit_bytes: crate::host::private_bytes(),
            vram_used,
            vram_target,
            vram_budget,
            bar_segments,
            pool_rows: pools,
            shared_used,
            shared_budget,
            pipelines: made + loaded,
            compiling,
        }
    }
}

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => (1920, 1080),
        v => ((v >> 32) as u32, v as u32),
    }
}

/// A painted picture: its size and straight-alpha pixels.
type Strip = Arc<(u32, u32, Vec<[u8; 4]>)>;

/// Paints the pipeline/cache progress bar at the top in the Vice City card style.
pub(crate) fn progress_painter(made: u64, of: u64, loading_cache: bool) -> super::Painter {
    let key = if loading_cache { "overlay.loading_pipelines" } else { "overlay.compiling_pipelines" };
    let title = larp_core::i18n::text(key).to_owned();
    Arc::new(move |w, h| {
        if w < 64 || h < 36 {
            return None;
        }
        let canvas = medium::paint_progress(&title, made, of, loading_cache, h);
        (canvas.w > 0 && canvas.h > 0).then(|| (canvas.w, canvas.h, straight(&canvas.px)))
    })
}

fn painter() -> Sender<PaintJob> {
    let (to, from) = std::sync::mpsc::channel::<PaintJob>();
    let _ = std::thread::Builder::new()
        .name("larp-perf-panel".into())
        .spawn(move || paint_loop(from));
    to
}

fn paint_loop(from: Receiver<PaintJob>) {
    while let Ok(mut job) = from.recv() {
        while let Ok(newer) = from.try_recv() {
            job = newer;
        }
        if RECORDER.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            continue;
        }
        let wanted = match &job {
            PaintJob::Small(_) => super::perf::Size::Small,
            PaintJob::Medium(_) => super::perf::Size::Medium,
        };
        let canvas = match job {
            PaintJob::Small(s) => {
                let mut c = small::paint(&s, s.height);
                shade(&mut c.px, c.w, |_| 0.9 * super::panels::opacity());
                c
            }
            PaintJob::Medium(m) => medium::paint(&m),
        };
        let strip = Arc::new((canvas.w, canvas.h, straight(&canvas.px)));
        let held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
        if held.is_some() && super::perf::size() == wanted {
            super::show_painted_in_corner(shows(strip));
        }
    }
}

/// The background's colour gradient under a premultiplied picture `w` wide, `strength(row)` (0 to 1) at each row.
fn shade(px: &mut [u8], w: u32, strength: impl Fn(usize) -> f32) {
    let colour = super::panels::background();
    let rows = px.len() / (w as usize * 4).max(1);
    for (y, row) in px.chunks_exact_mut((w * 4) as usize).enumerate() {
        let s = strength(y).clamp(0.0, 1.0);
        if s <= 0.0 {
            continue;
        }
        let fy = y as f32 / rows.max(2).saturating_sub(1) as f32;
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let fx = x as f32 / w.max(2).saturating_sub(1) as f32;
            let a = f32::from(p[3]) / 255.0;
            let under = s * (1.0 - a);
            for i in 0..3 {
                let top = colour[0][i] + (colour[1][i] - colour[0][i]) * fx;
                let bottom = colour[2][i] + (colour[3][i] - colour[2][i]) * fx;
                let at = top + (bottom - top) * fy;
                p[i] = (f32::from(p[i]) + under * at).round().min(255.0) as u8;
            }
            p[3] = ((a + under) * 255.0).round() as u8;
        }
    }
}

/// Premultiplied RGBA bytes as straight-alpha pixels.
fn straight(px: &[u8]) -> Vec<[u8; 4]> {
    px.chunks_exact(4)
        .map(|p| {
            let a = p[3];
            if a == 0 {
                [0, 0, 0, 0]
            } else {
                let un =
                    |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                [un(p[0]), un(p[1]), un(p[2]), a]
            }
        })
        .collect()
}

/// A painter for the overlay giving `strip`, if it was painted for that output.
fn shows(strip: Strip) -> super::Painter {
    let painted_for = output();
    Arc::new(move |w, h| {
        OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
        ((w, h) == painted_for && strip.1 > 0).then(|| (strip.0, strip.1, strip.2.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorder_with(frames: usize) -> Recorder {
        let (to_paint, _) = std::sync::mpsc::channel();
        Recorder {
            start: Instant::now(),
            minute: (0..frames).map(|i| (i as f64, 10.0)).collect(),
            times: VecDeque::new(),
            counts: (0, 0.0, 0),
            last_paint: -1e9,
            last_frame: None,
            to_paint,
        }
    }

    #[test]
    fn low_needs_enough_frames() {
        assert!(!recorder_with(0).snapshot(1000.0, 0).counted);
        assert!(!recorder_with(1).snapshot(1000.0, 0).counted);
        assert!(!recorder_with(99).snapshot(1000.0, 0).counted);
        assert!(recorder_with(100).snapshot(1000.0, 0).counted);
        let mut r = recorder_with(200);
        r.minute[0].1 = 90.0;
        assert_eq!(r.snapshot(2000.0, 0).low1_fps, 20.0);
    }

    #[test]
    fn avg_and_fast1_compute_cleanly() {
        assert_eq!(fast1_and_avg_ms(std::iter::repeat_n(20.0, 99)), (None, None));
        let (avg, max_ms) = fast1_and_avg_ms((0..200).map(|i| if i < 2 { 10.0 } else { 20.0 }));
        assert_eq!(max_ms, Some(10.0));
        assert!(avg.unwrap() > 19.8 && avg.unwrap() < 20.0);
    }
}
