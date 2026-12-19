//! The date and time stamp on report images (Settings → Capture). Drawn on
//! the rendition only, never on the original (AC-M13.R8).
//!
//! The stamp is drawn in place on the decoded pixels (RGB for every opaque
//! capture, RGBA otherwise), so a worker holds one full-size buffer, not
//! four (F14 P2-2).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

use crate::settings::StampPosition;

const FONT: &[u8] = include_bytes!("../../fonts/NotoSans-Regular.ttf");
const INK: [u8; 3] = [255, 255, 255];
const BACKDROP: [u8; 3] = [20, 22, 28];

/// The stamp box for an image `w` pixels wide: text size, padding, box size.
struct Metrics {
    scale: PxScale,
    pad: f32,
    box_w: u32,
    box_h: u32,
}

fn font() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(FONT).ok()
}

/// The text height follows the image width so it stays readable when the
/// page scales the image down.
fn metrics(font: &FontRef<'_>, w: u32, text: &str) -> Metrics {
    let px = (w as f32 / 70.0).clamp(14.0, 48.0);
    let scale = PxScale::from(px);
    let sf = font.as_scaled(scale);
    let text_w: f32 = text.chars().map(|c| sf.h_advance(font.glyph_id(c))).sum::<f32>().ceil();
    let pad = (px * 0.5).round();
    Metrics {
        scale,
        pad,
        box_w: (text_w + 2.0 * pad) as u32,
        box_h: (sf.height() + 2.0 * pad).ceil() as u32,
    }
}

/// Height of the strip `Below` adds under an image `w` pixels wide.
pub(crate) fn strip_height(w: u32, text: &str) -> u32 {
    font().map_or(0, |f| metrics(&f, w, text).box_h)
}

/// Draw the stamp on `buf`, `w` pixels wide with `ch` (3 or 4) bytes per
/// pixel. `content_h` is the image's own height: for `Below` the buffer has
/// [`strip_height`] more rows under it, which this fills.
pub(crate) fn draw_in_place(buf: &mut [u8], w: u32, ch: usize, content_h: u32, text: &str, pos: StampPosition) {
    let Some(font) = font() else {
        return;
    };
    let m = metrics(&font, w, text);
    let total_h = u32::try_from(buf.len() / (w as usize * ch).max(1)).unwrap_or(0);
    let (bx, by, bw, bh) = match pos {
        StampPosition::Below => (0, content_h, w, total_h.saturating_sub(content_h)),
        corner => {
            let x = match corner {
                StampPosition::TopRight | StampPosition::BottomRight => w.saturating_sub(m.box_w),
                _ => 0,
            };
            let y = match corner {
                StampPosition::BottomLeft | StampPosition::BottomRight => content_h.saturating_sub(m.box_h),
                _ => 0,
            };
            (x, y, m.box_w.min(w), m.box_h)
        }
    };
    let at = |x: u32, y: u32| (y as usize * w as usize + x as usize) * ch;
    for y in by..(by + bh).min(total_h) {
        for x in bx..(bx + bw).min(w) {
            let i = at(x, y);
            buf[i..i + 3].copy_from_slice(&BACKDROP);
            if ch == 4 {
                buf[i + 3] = u8::MAX;
            }
        }
    }
    let sf = font.as_scaled(m.scale);
    let mut caret = bx as f32 + m.pad;
    let baseline = by as f32 + m.pad + sf.ascent();
    for c in text.chars() {
        let id = font.glyph_id(c);
        let glyph = id.with_scale_and_position(m.scale, ab_glyph::point(caret, baseline));
        caret += sf.h_advance(id);
        let Some(outlined) = font.outline_glyph(glyph) else {
            continue;
        };
        let b = outlined.px_bounds();
        outlined.draw(|gx, gy, cov| {
            let x = b.min.x as i64 + i64::from(gx);
            let y = b.min.y as i64 + i64::from(gy);
            if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(total_h) {
                return;
            }
            let i = at(x as u32, y as u32);
            for (c, ink) in buf[i..i + 3].iter_mut().zip(INK) {
                *c = (f32::from(*c) * (1.0 - cov) + f32::from(ink) * cov).round() as u8;
            }
        });
    }
}
