//! (local) A compute pipeline of the title's made a second time with some words of its program changed, for a program of our
//! own that differs little from one the title has (`larp-hle`'s `rtultra/paint.rs`). The first stays as it is.
//!
//! The console's code lies packed in the shader's container (`larp_shader::native`: "XBCH", a zlib stream). It is unpacked,
//! changed and packed again into the same place, so all else of the container is as it was, and from there it goes the way of
//! any shader the title brings: translated, kept in the shader cache, listed for the next start.

use std::sync::Arc;

use super::{FUNCTIONS, PIPELINE_IIDS, Pipeline, created, hand_out, pipeline, shader};
use crate::object::{S_OK, This};

/// One program and what is other in it.
pub struct Rewrite {
    /// The first 8 bytes of its container's BLAKE3, as logged.
    pub hash: &'static str,
    /// How long its code is.
    pub len: usize,
    /// `(offset in the code, the title's word, ours)`.
    pub words: &'static [(usize, u32, u32)],
}

/// The blob of a container that has the console's code: its header's size, and where in it the packed and the unpacked size are.
const MAGIC: &[u8; 8] = b"XBCH\x03\0\0\0";
const HEADER: usize = 0x18;
const PACKED: usize = 8;
const UNPACKED: usize = 0x10;

/// The title's compute pipeline `of` again, with `rewrite` in its program. Never released by us.
///
/// # Safety
/// `of` is null or an object that the title got from [`super::create_compute`] and has not released.
pub unsafe fn rewritten(of: usize, rewrite: &Rewrite) -> Result<usize, String> {
    let of = of as This;
    // SAFETY: an object of the runtime's, by contract; which kind it is, is looked at first.
    if of.is_null() || !std::ptr::eq(unsafe { &*of }.table(), FUNCTIONS.0.as_ptr()) {
        return Err(format!("{} has no pipeline", rewrite.hash));
    }
    let p: &Pipeline = pipeline(of);
    let [s] = &p.shaders[..] else { return Err(format!("{} is not a compute program", rewrite.hash)) };
    if s.stage != "compute" || s.hash != rewrite.hash {
        return Err(format!("{} {} is there in place of {}", s.stage, s.hash, rewrite.hash));
    }
    let changed = container(&s.container, rewrite).map_err(|e| format!("{}: {e}", rewrite.hash))?;
    let ours: Arc<super::Shader> = shader("compute", &changed);
    tracing::debug!(of = rewrite.hash, hash = %ours.hash, "pipeline: a program with {} words changed", rewrite.words.len());
    let mut out: This = std::ptr::null();
    match hand_out(vec![ours], None, created::Record::new(false), &PIPELINE_IIDS[0], &mut out) {
        S_OK if !out.is_null() => Ok(out as usize),
        e => Err(format!("{}: not made: {e:#x}", rewrite.hash)),
    }
}

/// `stock` with the words of `rewrite` changed.
fn container(stock: &[u8], rewrite: &Rewrite) -> Result<Vec<u8>, String> {
    use larp_shader::{Container, FourCC};
    let parsed = Container::parse(stock).map_err(|e| e.to_string())?;
    let part = parsed.part(FourCC::DXIL).ok_or("no code")?;
    let programs = larp_shader::native_programs(part.data).map_err(|e| e.to_string())?;
    let code = &programs.iter().find(|p| p.code.len() == rewrite.len).ok_or("its code has another length")?.code;

    in_blob(stock, code, rewrite)
}

/// Where the packed blob of a container begins, and what is in it.
fn blob(stock: &[u8]) -> Result<(usize, Vec<u8>), String> {
    let mut blobs = stock.windows(MAGIC.len()).enumerate().filter(|(_, w)| w == MAGIC).map(|(at, _)| at);
    let (Some(blob), None) = (blobs.next(), blobs.next()) else { return Err("not one packed blob".into()) };
    let size = |at: usize| stock.get(at..at + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize);
    let (Some(packed), Some(unpacked)) = (size(blob + PACKED), size(blob + UNPACKED)) else { return Err("its blob is cut".into()) };
    let stream = stock.get(blob + HEADER..).and_then(|b| b.get(..packed)).ok_or("its blob is cut")?;
    if unpacked > 1 << 24 {
        return Err("its blob is too large".into());
    }
    let mut data = vec![0; unpacked];
    let (got, rc) = zlib_rs::decompress_slice(&mut data, stream, zlib_rs::InflateConfig::default());
    if (rc, got.len()) != (zlib_rs::ReturnCode::Ok, unpacked) {
        return Err(format!("its blob does not unpack: {rc:?}"));
    }
    Ok((blob, data))
}

fn in_blob(stock: &[u8], code: &[u8], rewrite: &Rewrite) -> Result<Vec<u8>, String> {
    let (blob, mut data) = blob(stock)?;
    let mut found = (0..=data.len().saturating_sub(code.len())).step_by(4).filter(|&at| data[at..].starts_with(code));
    let (Some(at), None) = (found.next(), found.next()) else { return Err("its code is not in the blob once".into()) };
    for &(offset, old, new) in rewrite.words {
        let word = data[at..at + code.len()].get_mut(offset..offset + 4).ok_or("a word past the end")?;
        if *word != old.to_le_bytes() {
            return Err(format!("the word at {offset:#x} is another"));
        }
        word.copy_from_slice(&new.to_le_bytes());
    }

    let mut again = vec![0; zlib_rs::compress_bound(data.len())];
    let (again, rc) = zlib_rs::compress_slice(&mut again, &data, zlib_rs::DeflateConfig::best_compression());
    let packed = u64::from_le_bytes(stock[blob + PACKED..][..8].try_into().unwrap()) as usize;
    if rc != zlib_rs::ReturnCode::Ok || again.len() > packed {
        return Err(format!("it does not fit: {} bytes for {packed} ({rc:?})", again.len()));
    }
    let mut changed = stock.to_vec();
    changed[blob + PACKED..][..8].copy_from_slice(&(again.len() as u64).to_le_bytes());
    let place = &mut changed[blob + HEADER..][..packed];
    // (What is left over of the old one would not be looked at.)
    place.fill(0);
    place[..again.len()].copy_from_slice(again);
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: [u8; 256] = {
        let mut code = [0; 256];
        let mut i = 0;
        while i < 256 {
            code[i] = i as u8;
            i += 1;
        }
        code
    };
    const REWRITE: Rewrite = Rewrite { hash: "a test", len: CODE.len(), words: &[(4, 0x0706_0504, 0xDDCC_BBAA), (252, 0xFFFE_FDFC, 0)] };

    /// Something in front, the blob with the code behind a header of its own, something behind.
    fn stock(level: i32) -> Vec<u8> {
        let mut data = vec![3u8; 0x150];
        data.extend(CODE);
        data.extend([5; 64]);
        let mut packed = vec![0; zlib_rs::compress_bound(data.len())];
        let (packed, _) = zlib_rs::compress_slice(&mut packed, &data, zlib_rs::DeflateConfig::new(level));
        let mut stock = b"front".to_vec();
        stock.extend(MAGIC);
        stock.extend((packed.len() as u64).to_le_bytes());
        stock.extend((data.len() as u64).to_le_bytes());
        stock.extend(&*packed);
        stock.extend(b"behind");
        stock
    }

    #[test]
    fn words_change_and_nothing_else_does() {
        let stock = stock(1);
        let changed = in_blob(&stock, &CODE, &REWRITE).unwrap();
        assert_eq!(changed.len(), stock.len());
        assert!(changed.starts_with(b"front") && changed.ends_with(b"behind"));
        let (_, data) = blob(&changed).unwrap();
        let mut code = CODE;
        code[4..8].copy_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        code[252..].fill(0);
        assert_eq!((&data[..0x150], &data[0x150..0x250], &data[0x250..]), (&[3u8; 0x150][..], &code[..], &[5u8; 64][..]));
    }

    #[test]
    fn another_program_is_left_alone() {
        let other = Rewrite { words: &[(4, 0x0706_0505, 0)], ..REWRITE };
        let past = Rewrite { words: &[(256, 0, 1)], ..REWRITE };
        for r in [other, past] {
            assert!(in_blob(&stock(1), &CODE, &r).is_err());
        }
        assert!(in_blob(&stock(1), &CODE[1..], &REWRITE).is_err());
        assert!(in_blob(b"no blob", &CODE, &REWRITE).is_err());
        let stock = stock(1);
        assert!(in_blob(&stock[..stock.len() - 20], &CODE, &REWRITE).is_err());
    }
}
