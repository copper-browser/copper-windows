//! A site's mark that would vanish on the chrome it sits on (Mac
//! `Fork/IconInk.swift`).
//!
//! Some sites hand over a one-colour glyph meant for the other appearance:
//! ChatGPT's is white while Windows is dark, whatever the column is. A
//! one-colour glyph on a clear ground has no colours of its own to keep, so
//! it is redrawn in the ink of the appearance on screen. Anything with
//! colour, or with a ground of its own, is left exactly as it came.

/// What a mark is drawn on: the column has a ground of its own, which a
/// space's colour can make dark in a light window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Column,
    Window,
}

/// Whether premultiplied BGRA `pixels` are a one-colour glyph on a clear
/// ground, and if so whether that colour is light. `None` for anything else.
pub fn pale(pixels: &[u8]) -> Option<bool> {
    let (mut all, mut clear, mut solid, mut light, mut deep) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for p in pixels.as_chunks::<4>().0 {
        all += 1;
        let a = f32::from(p[3]);
        if a < 26.0 {
            clear += 1;
            continue;
        }
        if a <= 200.0 {
            continue;
        }
        solid += 1;
        let [b, g, r] = [p[0], p[1], p[2]].map(|c| f32::from(c) / a);
        let spread = r.max(g).max(b) - r.min(g).min(b);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if spread < 0.12 && luma > 0.86 {
            light += 1;
        }
        if spread < 0.12 && luma < 0.14 {
            deep += 1;
        }
    }
    // Enough of it to judge, and at least a quarter of the square clear.
    if solid * 50 <= all || clear * 4 < all {
        return None;
    }
    if light * 100 >= solid * 95 {
        Some(true)
    } else if deep * 100 >= solid * 95 {
        Some(false)
    } else {
        None
    }
}

/// The glyph's shape filled with one grey, `level` of 255.
pub fn inked(pixels: &[u8], level: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len());
    for p in pixels.as_chunks::<4>().0 {
        let c = ((u16::from(level) * u16::from(p[3]) + 127) / 255) as u8;
        out.extend_from_slice(&[c, c, c, p[3]]);
    }
    out
}

/// `pixels` as they should be on a dark (or light) ground, when they can't
/// be left as they are.
pub fn legible(pixels: &[u8], dark: bool) -> Option<Vec<u8>> {
    match (pale(pixels)?, dark) {
        (true, false) => Some(inked(pixels, 26)),
        (false, true) => Some(inked(pixels, 255)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half the square clear, half one premultiplied colour.
    fn half(px: [u8; 4]) -> Vec<u8> {
        (0..64)
            .flat_map(|i| if i % 8 < 4 { px } else { [0; 4] })
            .collect()
    }

    #[test]
    fn a_glyph_for_the_other_look_is_inked() {
        let white = half([255, 255, 255, 255]);
        let black = half([0, 0, 0, 255]);
        assert_eq!(legible(&white, true), None);
        assert_eq!(legible(&black, false), None);
        assert_eq!(legible(&white, false), Some(half([26, 26, 26, 255])));
        assert_eq!(legible(&black, true), Some(white));
    }

    #[test]
    fn colour_and_a_ground_of_its_own_are_left_alone() {
        assert_eq!(pale(&half([40, 40, 220, 255])), None);
        // A black mark on a white square.
        let tile: Vec<u8> = (0..64)
            .flat_map(|i| if i % 8 < 4 { [255; 4] } else { [0, 0, 0, 255] })
            .collect();
        assert_eq!(pale(&tile), None);
        assert_eq!(pale(&[]), None);
    }
}
