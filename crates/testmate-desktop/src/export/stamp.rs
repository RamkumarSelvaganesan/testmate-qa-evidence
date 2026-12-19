//! The date and time stamp on report images (Settings → Capture). Drawn on
//! the rendition only, never on the original (AC-M13.R8).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};

use crate::settings::StampPosition;

const FONT: &[u8] = include_bytes!("../../fonts/NotoSans-Regular.ttf");
const INK: [u8; 3] = [255, 255, 255];
const BACKDROP: Rgba<u8> = Rgba([20, 22, 28, 255]);

/// Draw `text` on `img`: in a strip under the image (`Below`) or in a dark
/// box in a corner. The text height follows the image width so it stays
/// readable when the page scales the image down.
pub(crate) fn draw(img: RgbaImage, text: &str, pos: StampPosition) -> RgbaImage {
    let Ok(font) = FontRef::try_from_slice(FONT) else {
        return img;
    };
    let (w, h) = img.dimensions();
    let px = (w as f32 / 70.0).clamp(14.0, 48.0);
    let scale = PxScale::from(px);
    let sf = font.as_scaled(scale);
    let text_w: f32 = text.chars().map(|c| sf.h_advance(font.glyph_id(c))).sum::<f32>().ceil();
    let pad = (px * 0.5).round();
    let box_w = (text_w + 2.0 * pad) as u32;
    let box_h = (sf.height() + 2.0 * pad).ceil() as u32;

    let (mut out, bx, by) = match pos {
        StampPosition::Below => {
            let mut out = RgbaImage::from_pixel(w, h + box_h, BACKDROP);
            image::imageops::replace(&mut out, &img, 0, 0);
            (out, 0, h)
        }
        corner => {
            let mut out = img;
            let x = match corner {
                StampPosition::TopRight | StampPosition::BottomRight => w.saturating_sub(box_w),
                _ => 0,
            };
            let y = match corner {
                StampPosition::BottomLeft | StampPosition::BottomRight => h.saturating_sub(box_h),
                _ => 0,
            };
            for yy in y..(y + box_h).min(h) {
                for xx in x..(x + box_w).min(w) {
                    out.put_pixel(xx, yy, BACKDROP);
                }
            }
            (out, x, y)
        }
    };
    let (ow, oh) = out.dimensions();
    let mut caret = bx as f32 + pad;
    let baseline = by as f32 + pad + sf.ascent();
    for c in text.chars() {
        let id = font.glyph_id(c);
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(caret, baseline));
        caret += sf.h_advance(id);
        let Some(outlined) = font.outline_glyph(glyph) else {
            continue;
        };
        let b = outlined.px_bounds();
        outlined.draw(|gx, gy, cov| {
            let x = b.min.x as i64 + i64::from(gx);
            let y = b.min.y as i64 + i64::from(gy);
            if x < 0 || y < 0 || x >= i64::from(ow) || y >= i64::from(oh) {
                return;
            }
            let p = out.get_pixel_mut(x as u32, y as u32);
            for (ch, ink) in p.0.iter_mut().take(3).zip(INK) {
                *ch = (f32::from(*ch) * (1.0 - cov) + f32::from(ink) * cov).round() as u8;
            }
        });
    }
    out
}
