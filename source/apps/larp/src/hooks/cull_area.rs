//! The far corners of the area in which nearby things are drawn at full
//! detail, worked out again in double precision
//! (`larp_game::hooks::CullArea`, `larp_game::cull_area`): each of the
//! cull view build's calls of the title's corner function calls
//! [`corner`], which lets the title work out both points as it does, then
//! puts the far one it works out from the same slot in f64 over the
//! title's. Without it the far corners move by hundreds of units from one
//! frame to the next with the camera still, and objects at the area's
//! edge, flowers beside the player, drop out for single frames.
//!
//! Ported from PengVIn (`crates/pengvin-game/src/cull_area.rs`, unstable
//! `ca1766e`, GPL-3.0-or-later).

use std::sync::OnceLock;

use larp_game::hooks::CullArea;

/// The title's `view_corner(slot, x, y, near, far)`.
type Corner = unsafe extern "system" fn(*const u8, f32, f32, *mut [f32; 4], *mut [f32; 4]);

/// The image's base and its table entry, set before the first call is
/// changed.
static AT: OnceLock<(usize, CullArea)> = OnceLock::new();

/// In place of the title's `view_corner` at the cull view build's calls:
/// its own points, then the far one again in f64 where the slot's three
/// matrices have an inverse.
///
/// # Safety
/// Called only from the calls [`cull_area`] changed, with the title
/// function's arguments: `slot` a view slot, `near` and `far` its points.
unsafe extern "system" fn corner(slot: *const u8, x: f32, y: f32, near: *mut [f32; 4], far: *mut [f32; 4]) {
    let Some(&(base, c)) = AT.get() else {
        return;
    };
    // SAFETY: the corner function of this image (checked before any call
    // was changed), with the arguments it was called with.
    unsafe {
        let title = std::mem::transmute::<usize, Corner>(base + c.corner);
        title(slot, x, y, near, far);
    }
    // SAFETY: the slot the title just read its matrices from.
    let matrix = |at: usize| unsafe { std::ptr::read_unaligned(slot.add(at).cast::<[f32; 16]>()) };
    let (camera, projection, viewport) = (matrix(c.camera), matrix(c.projection), matrix(c.viewport));
    if let Some(point) = larp_game::cull_area::far_point(&camera, &projection, &viewport, x, y) {
        // SAFETY: the title's far point, which it just wrote.
        unsafe { std::ptr::write_unaligned(far, point) };
    }
}

/// Points the cull view build's calls of the title's corner function at
/// [`corner`] in the image at `base`, if it is a build we have them for
/// and the corner function and all eight calls are the code the table
/// names. Call before the title runs.
pub fn cull_area(blake3_hex: &str, base: usize) {
    let Some(c) = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.cull_area) else {
        tracing::warn!("hook: none for this build (cull area): nearby detail keeps the title's far corners");
        return;
    };
    // SAFETY: the image is mapped at `base`; each stretch's bytes are read.
    let read = |at: usize, len: usize| unsafe { std::slice::from_raw_parts((base + at) as *const u8, len) };
    if read(c.corner, c.corner_code.len()) != c.corner_code {
        tracing::warn!(
            "hook: the corner function at title+{:#x} is not the code the table names (cull area): nearby detail \
             keeps the title's far corners",
            c.corner
        );
        return;
    }
    if let Some((at, _)) = c.calls.iter().find(|(at, call)| read(*at, call.len()) != call) {
        tracing::warn!(
            "hook: the call at title+{at:#x} is not the code the table names (cull area): nearby detail keeps the \
             title's far corners"
        );
        return;
    }
    let _ = AT.set((base, c));
    for (at, call) in c.calls {
        // SAFETY: a direct call of the corner function in this exact image,
        // compared above; the hook has its signature; no title code runs yet.
        if let Err(e) = unsafe { larp_loader::call_site(base + at, &call, corner as *const () as usize) } {
            tracing::warn!(
                "hook: the call at title+{at:#x} not changed: {e} (cull area): it and the calls after it keep the \
                 title's far corners"
            );
            return;
        }
    }
    tracing::info!("hook: nearby detail's far corners in double precision (title+{:#x})", c.corner);
}
