//! The picture at the top of the launcher: a sunset over the bay and its reflection, in the colours of
//! the menu's theme.

use imgui::{DrawListMut, StyleColor};

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

fn a(c: Rgb, alpha: f32) -> [f32; 4] {
    [c[0], c[1], c[2], alpha]
}

/// The scene's colours, from the look.
struct Paint {
    night: Rgb,
    sky: Rgb,
    glow: Rgb,
    sun: Rgb,
    dark: Rgb,
}

/// The same number every time for the same `n`, 0 to 1.
fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 12)) as f32 / u32::MAX as f32
}

pub fn draw(list: &DrawListMut<'_>, colors: &[[f32; 4]], min: [f32; 2], max: [f32; 2], time: f32) {
    let color = |c: StyleColor| colors.get(c as usize).map_or([0.5; 3], |c| [c[0], c[1], c[2]]);
    let (bg, accent, mark) = (color(StyleColor::WindowBg), color(StyleColor::ButtonActive), color(StyleColor::CheckMark));
    let paint = Paint { night: mix(bg, [0.0; 3], 0.35), sky: mix(bg, accent, 0.30), glow: mix(accent, [1.0, 0.62, 0.30], 0.45), sun: mix(accent, [1.0, 0.92, 0.62], 0.75), dark: mix(bg, [0.0; 3], 0.6) };
    list.with_clip_rect_intersect(min, max, || scene(list, &paint, mark, min, max, time));
}

fn scene(list: &DrawListMut<'_>, paint: &Paint, mark: Rgb, min: [f32; 2], max: [f32; 2], time: f32) {
    let (width, height) = (max[0] - min[0], max[1] - min[1]);
    let horizon = min[1] + (height * 0.66).round();
    let deep = max[1] - horizon;
    let band = |top: f32, bottom: f32, from: [f32; 4], to: [f32; 4]| {
        list.add_rect_filled_multicolor([min[0], top], [max[0], bottom], from, from, to, to);
    };
    // The sky, and the water with it upside down.
    let waist = min[1] + (horizon - min[1]) * 0.55;
    band(min[1], waist, a(paint.night, 1.0), a(paint.sky, 1.0));
    band(waist, horizon, a(paint.sky, 1.0), a(mix(paint.sky, paint.glow, 0.75), 1.0));
    let sea = |c: Rgb| mix(c, paint.night, 0.35);
    band(horizon, horizon + deep * 0.5, a(sea(mix(paint.sky, paint.glow, 0.75)), 1.0), a(sea(paint.sky), 1.0));
    band(horizon + deep * 0.5, max[1], a(sea(paint.sky), 1.0), a(paint.night, 1.0));
    for i in 0..46 {
        let (x, y) = (chance(i * 3 + 1), chance(i * 3 + 2));
        let blink = 0.35 + 0.35 * (time * (0.6 + chance(i * 3)) + i as f32).sin();
        let at = [min[0] + x * width, min[1] + y * (horizon - min[1]) * 0.5];
        let size = (height / 200.0).max(1.0);
        list.add_rect(at, [at[0] + size, at[1] + size], a([1.0; 3], blink * (1.0 - y))).filled(true).build();
    }
    // The sun in slices, wider gaps between them towards the water; each slice again below it.
    let (middle, radius) = ([min[0] + width * 0.5, horizon - height * 0.155], height * 0.285);
    let slice = (height / 150.0).max(1.0);
    let mut y = -radius;
    while y < radius {
        let (top, down) = (middle[1] + y, (y + radius) / (2.0 * radius));
        let gap = ((down - 0.45) * 8.0).max(0.0);
        let period = height / 17.0;
        let open = (y + radius).rem_euclid(period) < gap * period * 0.13;
        if !open && top < horizon {
            let half = (radius * radius - y * y).max(0.0).sqrt();
            let tint = mix(paint.sun, paint.glow, down * 1.1);
            list.add_rect([middle[0] - half, top], [middle[0] + half, (top + slice).min(horizon)], a(tint, 1.0)).filled(true).build();
            let below = horizon + (horizon - top) * 0.62;
            let sway = (time * 1.7 + (below - horizon) * 0.21).sin() * (1.0 + (below - horizon) * 0.10) + (time * 2.9 + (below - horizon) * 0.47).sin() * height * 0.006;
            let fade = 0.75 * (1.0 - (below - horizon) / deep).clamp(0.0, 1.0);
            list.add_rect([middle[0] - half * 0.94 + sway, below], [middle[0] + half * 0.94 + sway, below + slice * 0.7], a(tint, fade)).filled(true).build();
        }
        y += slice;
    }
    towers(list, paint, mark, min, (width, height), horizon, time);
    // Light on the waves.
    for i in 0..34u32 {
        let depth = chance(i * 5 + 101).powf(1.4);
        let y = horizon + 2.0 + depth * deep;
        let long = width * (0.02 + 0.07 * chance(i * 5 + 102)) * (0.4 + depth);
        let x = min[0] + (chance(i * 5 + 103) + time * 0.006 * (0.5 + depth)).rem_euclid(1.1) * width - long;
        let light = (0.10 + 0.16 * (time * 1.3 + i as f32 * 1.7).sin().max(0.0)) * (0.4 + depth);
        list.add_line([x, y], [x + long, y], a(mix(paint.glow, mark, 0.35), light)).thickness((height / 220.0).max(1.0)).build();
    }
    let ground = min[1] + height * 1.04;
    palm(list, paint, [min[0] + width * 0.075, ground], height * 0.80, 0.16, time);
    palm(list, paint, [min[0] + width * 0.150, ground], height * 0.55, 0.30, time + 2.0);
    palm(list, paint, [min[0] + width * 0.930, ground], height * 0.88, -0.14, time + 4.0);
}

/// The hotels along the beach, dark against the sky, with some windows lit; and in the water.
fn towers(list: &DrawListMut<'_>, paint: &Paint, mark: Rgb, min: [f32; 2], (width, height): (f32, f32), horizon: f32, time: f32) {
    let mut x = -0.01;
    let mut n = 500;
    while x < 1.0 {
        let wide = 0.018 + 0.030 * chance(n);
        // Low in the middle, where the sun is.
        let side = ((x + wide * 0.5 - 0.5).abs() * 2.0).powf(1.3);
        let tall = height * (0.035 + side * (0.05 + 0.24 * chance(n + 1)));
        let (left, right) = (min[0] + x * width, min[0] + (x + wide) * width);
        let shade = mix(paint.dark, paint.sky, 0.10 + 0.25 * chance(n + 2));
        list.add_rect([left, horizon - tall], [right, horizon], a(shade, 1.0)).filled(true).build();
        let steps = 7;
        for s in 0..steps {
            let (from, to) = (s as f32 / steps as f32, (s + 1) as f32 / steps as f32);
            let sway = (time * 1.6 + s as f32 * 1.1).sin() * height * 0.004 * (1.0 + s as f32 * 0.5);
            let fade = 0.55 * (1.0 - from);
            list.add_rect([left + sway, horizon + tall * 0.62 * from], [right + sway, horizon + tall * 0.62 * to], a(shade, fade)).filled(true).build();
        }
        let size = (height / 130.0).max(1.0);
        let (across, up) = (((right - left) / (size * 3.0)) as u32, (tall / (size * 3.6)) as u32);
        for row in 0..up {
            for column in 0..across {
                let pick = chance(n * 977 + row * 53 + column);
                if pick > 0.62 {
                    let at = [left + size * (1.0 + column as f32 * 3.0), horizon - tall + size * (1.2 + row as f32 * 3.6)];
                    let light = if pick > 0.93 { a(mark, 0.85) } else { a(mix(paint.sun, paint.glow, chance(n + column)), 0.30 + 0.35 * pick) };
                    list.add_rect(at, [at[0] + size, at[1] + size * 1.3], light).filled(true).build();
                }
            }
        }
        x += wide + 0.004 * chance(n + 3);
        n += 7;
    }
}

/// A palm from `foot`, leaning by `lean` of its height, its leaves moving a little.
fn palm(list: &DrawListMut<'_>, paint: &Paint, foot: [f32; 2], tall: f32, lean: f32, time: f32) {
    let ink = a(mix(paint.dark, [0.0; 3], 0.4), 1.0);
    let wind = (time * 0.7).sin() * 0.012;
    let top = [foot[0] + tall * (lean + wind), foot[1] - tall];
    let bend = [foot[0] + tall * lean * 0.15, foot[1] - tall * 0.55];
    let point = |t: f32| [0, 1].map(|i| foot[i] * (1.0 - t) * (1.0 - t) + bend[i] * 2.0 * t * (1.0 - t) + top[i] * t * t);
    const PARTS: u32 = 16;
    for i in 0..PARTS {
        let (from, to) = (i as f32 / PARTS as f32, (i + 1) as f32 / PARTS as f32);
        list.add_line(point(from), point(to), ink).thickness(tall * (0.045 - 0.022 * from)).build();
    }
    const LEAVES: u32 = 11;
    for leaf in 0..LEAVES {
        let turn = leaf as f32 / (LEAVES - 1) as f32;
        // From hanging on the left over the top to hanging on the right.
        let angle = std::f32::consts::PI * (1.12 - 1.24 * turn) + wind * 5.0 * (leaf as f32 * 1.3 + time).sin();
        let long = tall * (0.30 + 0.09 * chance(leaf * 31 + tall as u32));
        let (dx, dy) = (angle.cos(), -angle.sin());
        let drop = |t: f32| long * 0.62 * t * t;
        let along = |t: f32| [top[0] + dx * long * t, top[1] + dy * long * 0.72 * t + drop(t)];
        const RIBS: u32 = 13;
        for r in 0..RIBS {
            let (from, to) = (r as f32 / RIBS as f32, (r + 1) as f32 / RIBS as f32);
            let (p, q) = (along(from), along(to));
            list.add_line(p, q, ink).thickness((tall * 0.012 * (1.0 - from * 0.6)).max(1.0)).build();
            // The leaf's fingers, longest in its middle, hanging back from its tip.
            let finger = long * 0.24 * (1.0 - (2.0 * to - 0.85).powi(2) * 0.75).max(0.1);
            for side in [-1.0, 1.0] {
                let (nx, ny) = (-(q[1] - p[1]) * side, (q[0] - p[0]) * side);
                let size = (nx * nx + ny * ny).sqrt().max(1e-3);
                let tip = [q[0] + (nx / size * 0.62 + dx * 0.45) * finger, q[1] + (ny / size * 0.62 + 0.55) * finger];
                list.add_triangle(p, q, tip, ink).filled(true).build();
            }
        }
    }
}
