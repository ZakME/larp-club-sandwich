//! The far corners of the area in which the title draws nearby things at
//! full detail, worked out again in double precision
//! ([`hooks::CullArea`](crate::hooks::CullArea), `apps/larp`
//! `hooks/cull_area.rs`).
//!
//! The title finds each far corner by multiplying the view slot's camera,
//! projection and viewport (row-vector 4x4 matrices of f32) and inverting
//! the product in f32, with reciprocal estimates. The far plane is some
//! 10,000 units out and the near plane at 0.05, so the product is
//! ill-conditioned: at depth 1 a point's `w` is about 1e-4 before the
//! divide, and its rounding moves each far corner by a median of 200 units
//! (up to 850) from one frame to the next with the camera still. The
//! title's test of which nearby objects take their most detailed level
//! reads that area, so objects at its edge, flowers beside the player,
//! drop out for single frames. Here the far point is worked out from the
//! same three matrices in f64.
//!
//! Ported from PengVIn (`crates/pengvin-game/src/cull_area.rs`, unstable
//! `ca1766e`, GPL-3.0-or-later), which found it.

type Matrix = [[f64; 4]; 4];

fn widened(m: &[f32; 16]) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| f64::from(m[r * 4 + c])))
}

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}

/// Gauss-Jordan with partial pivoting; `None` for a matrix with no inverse.
fn inverse(m: &Matrix) -> Option<Matrix> {
    let mut a = *m;
    let mut inv: Matrix = std::array::from_fn(|r| std::array::from_fn(|c| if r == c { 1.0 } else { 0.0 }));
    for col in 0..4 {
        let pivot = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        a.swap(pivot, col);
        inv.swap(pivot, col);
        let d = a[col][col];
        if d == 0.0 || !d.is_finite() {
            return None;
        }
        for c in 0..4 {
            a[col][c] /= d;
            inv[col][c] /= d;
        }
        for r in (0..4).filter(|&r| r != col) {
            let k = a[r][col];
            for c in 0..4 {
                a[r][c] -= k * a[col][c];
                inv[r][c] -= k * inv[col][c];
            }
        }
    }
    Some(inv)
}

/// The world point that `camera`, `projection` and `viewport` put at
/// `(x, y)` in the viewport at depth 1, as the title's function gives it
/// (`w` 1), worked out in f64. `None` when the three have no inverse or
/// the point is at infinity: the title's own point then stands.
pub fn far_point(camera: &[f32; 16], projection: &[f32; 16], viewport: &[f32; 16], x: f32, y: f32) -> Option<[f32; 4]> {
    let to_viewport = product(&product(&widened(camera), &widened(projection)), &widened(viewport));
    let from_viewport = inverse(&to_viewport)?;
    let at = [f64::from(x), f64::from(y), 1.0, 1.0];
    let h: [f64; 4] = std::array::from_fn(|c| (0..4).map(|k| at[k] * from_viewport[k][c]).sum());
    if h[3] == 0.0 || !h.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some([(h[0] / h[3]) as f32, (h[1] / h[3]) as f32, (h[2] / h[3]) as f32, 1.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera at `c` turned a quarter turn about z (world x is its y,
    /// world y its -x), with the title's projection (no jitter) and its
    /// 416x240 cull viewport.
    fn title_like(c: [f32; 3]) -> ([f32; 16], [f32; 16], [f32; 16]) {
        let camera = [
            0.0, 1.0, 0.0, 0.0, //
            -1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            c[1], -c[0], -c[2], 1.0,
        ];
        let projection = [
            1.218_750_1, 0.0, 0.0, 0.0, //
            0.0, 2.166_667, 0.0, 0.0, //
            0.0, 0.0, -1.000_005, -1.0, //
            0.0, 0.0, -0.050_000_25, 0.0,
        ];
        let viewport = [
            208.0, 0.0, 0.0, 0.0, //
            0.0, -120.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            208.0, 120.0, 0.0, 1.0,
        ];
        (camera, projection, viewport)
    }

    #[test]
    fn far_corners_lie_on_the_far_plane_through_the_viewport_corners() {
        let c = [-3805.496_f32, -6096.4756, 2592.5566];
        let (camera, projection, viewport) = title_like(c);
        let p = |i: usize| f64::from(projection[i]);
        // Depth 1: (z p10 + p14) / (z p11) = 1, so the far plane is at z = p14 / (p11 - p10).
        let z = p(14) / (p(11) - p(10));
        let cases = [
            ("top left", 0.0, 0.0, -1.0, 1.0),
            ("top right", 416.0, 0.0, 1.0, 1.0),
            ("bottom right", 416.0, 240.0, 1.0, -1.0),
            ("bottom left", 0.0, 240.0, -1.0, -1.0),
        ];
        for (name, x, y, ndc_x, ndc_y) in cases {
            let seen = [ndc_x * -z / p(0), ndc_y * -z / p(5), z];
            let want = [f64::from(c[0]) + seen[1], f64::from(c[1]) - seen[0], f64::from(c[2]) + seen[2]];
            let got = far_point(&camera, &projection, &viewport, x, y).expect("an invertible view");
            for k in 0..3 {
                assert!((f64::from(got[k]) - want[k]).abs() < 0.01, "case {name}: {got:?} against {want:?}");
            }
            assert_eq!(got[3], 1.0, "case {name}");
        }
    }

    /// With the camera still, the projection still changes every frame by
    /// the upscaler's jitter (under a pixel). The far corners then move by
    /// what that jitter moves them at the far plane, a few units, not the
    /// hundreds the title's f32 inverse gives them.
    #[test]
    fn a_still_camera_s_far_corners_move_by_its_jitter_alone() {
        let (camera, projection, viewport) = title_like([-3805.496, -6096.4756, 2592.5566]);
        // Half a pixel of a 3440x1440 render either way, as clip-space offsets.
        let jitters = [(0.5, 0.5), (-0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)];
        for (x, y) in [(0.0, 0.0), (416.0, 0.0), (416.0, 240.0), (0.0, 240.0)] {
            let at = |(jx, jy): (f32, f32)| {
                let mut p = projection;
                p[8] = 2.0 * jx / 3440.0;
                p[9] = 2.0 * jy / 1440.0;
                far_point(&camera, &p, &viewport, x, y).expect("an invertible view")
            };
            let points = jitters.map(at);
            for a in &points {
                for b in &points {
                    let moved = (0..3).map(|k| (f64::from(a[k]) - f64::from(b[k])).powi(2)).sum::<f64>().sqrt();
                    assert!(moved < 40.0, "corner ({x}, {y}) moved {moved} units with the camera still");
                }
            }
        }
    }

    #[test]
    fn a_view_with_no_inverse_leaves_the_title_its_point() {
        let (camera, mut projection, viewport) = title_like([0.0, 0.0, 0.0]);
        projection[0] = 0.0;
        assert_eq!(far_point(&camera, &projection, &viewport, 0.0, 0.0), None);
    }
}
