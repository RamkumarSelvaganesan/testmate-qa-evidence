//! Screen capture (PRD M5). [`ScreenCapturer`] takes the main display with
//! `xcap`; [`FakeCapturer`] makes a generated PNG for tests and `--selftest`.
//! Hiding the Testmate window around a capture is done by the caller
//! (`commands.rs`), so Testmate never appears in evidence (AC-M05.2).

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use testmate_core::host::{CaptureRequest, CapturedImage, Capturer, Clock, RegionRef};
use testmate_core::model::CaptureMode;

use crate::settings::ScreenChoice;
use testmate_core::model::Rect;

/// Why a capture failed. The message is shown to the tester as is.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CaptureError {
    #[error("No screen was found to capture.")]
    NoMonitor,
    #[error("Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on.")]
    PermissionMissing,
    #[error("The screen could not be captured: {0}. Try again, or open the pre-check.")]
    Backend(String),
    #[error("The image could not be encoded: {0}")]
    Encode(String),
    #[error("The selected area is empty. Drag a larger box.")]
    EmptyRegion,
    #[error("Capture cancelled.")]
    Cancelled,
    /// The region overlay waited 2 minutes for a box (review F08-10).
    #[error("The region selection timed out after 2 minutes. Nothing was captured.")]
    RegionTimeout,
}

/// Encode RGBA pixels as PNG. A fully opaque image (every screenshot) is
/// written as RGB: the same pixels, a smaller file that encodes faster, and
/// one the PDF report can embed without decoding it again.
pub(crate) fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, CaptureError> {
    let mut out = Cursor::new(Vec::new());
    let written = if img.as_raw().as_chunks::<4>().0.iter().all(|p| p[3] == u8::MAX) {
        image::buffer::ConvertBuffer::<image::RgbImage>::convert(img).write_to(&mut out, ImageFormat::Png)
    } else {
        img.write_to(&mut out, ImageFormat::Png)
    };
    written.map_err(|e| CaptureError::Encode(e.to_string()))?;
    Ok(out.into_inner())
}

/// The black-image text shown with [Remove] and [Keep] (AC-M05.N1).
pub(crate) const MOSTLY_BLACK_MESSAGE: &str =
    "This screenshot is almost all black. Protected video (Netflix, Prime Video) and some apps block screenshots.";

/// True when over 99% of pixels have luminance ≤ 5 (AC-M05.N1). Samples
/// about 200,000 pixels on a grid, so a 5K screen costs a few milliseconds.
pub(crate) fn mostly_black(img: &RgbaImage) -> bool {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return false;
    }
    let total = u64::from(w) * u64::from(h);
    let step = ((total / 200_000) as f64).sqrt().floor().max(1.0) as u32;
    let (mut dark, mut seen) = (0u64, 0u64);
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let p = img.get_pixel(x, y).0;
            // Rec. 709 luma in 0..=255, integer maths.
            let luma = (2126 * u32::from(p[0]) + 7152 * u32::from(p[1]) + 722 * u32::from(p[2])) / 10_000;
            seen += 1;
            if luma <= 5 {
                dark += 1;
            }
        }
    }
    dark * 100 > seen * 99
}

/// Refuse before touching the capture API when permission is off: on macOS
/// calling it would make the system prompt appear in the middle of a test.
pub(crate) fn permission_gate(granted: bool) -> Result<(), CaptureError> {
    if granted {
        Ok(())
    } else {
        Err(CaptureError::PermissionMissing)
    }
}

/// Turn a raw capture-backend error into a message a tester can act on.
pub(crate) fn friendly_error(raw: &str) -> CaptureError {
    let l = raw.to_lowercase();
    if ["permission", "denied", "not authorized", "not permitted", "tcc"]
        .iter()
        .any(|k| l.contains(k))
    {
        CaptureError::PermissionMissing
    } else if l.contains("not found monitor") || l.contains("no monitor") || l.contains("no display") {
        CaptureError::NoMonitor
    } else if l.contains("not supported") {
        CaptureError::Backend("screen capture is not supported on this system".into())
    } else {
        CaptureError::Backend(raw.trim().to_string())
    }
}

/// Captures one display at native resolution: the one under the mouse
/// pointer (where the app under test is), else the primary display.
pub(crate) struct ScreenCapturer<'a> {
    clock: &'a dyn Clock,
    granted: fn() -> bool,
    /// Pointer position in the capture library's coordinates (macOS: global
    /// points; Windows: physical pixels).
    cursor: Option<(i32, i32)>,
    /// Centre of the bar window, same coordinates.
    bar: Option<(i32, i32)>,
    screen: ScreenChoice,
}

/// A display in the capture library's coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Display {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub primary: bool,
}

impl Display {
    fn contains(&self, (px, py): (i32, i32)) -> bool {
        let (x, y) = (i64::from(px), i64::from(py));
        x >= i64::from(self.x)
            && y >= i64::from(self.y)
            && x < i64::from(self.x) + i64::from(self.w)
            && y < i64::from(self.y) + i64::from(self.h)
    }
}

/// Which displays a full-screen capture takes (Settings → Which screen).
///
/// `AppScreen`: a screen the bar is not on (the one under the pointer if
/// it is such a screen, else the main one, else the first); with one screen,
/// or when the bar's place is unknown, the screen under the pointer, else
/// the main one. `Main`: the main screen. `All`: every screen.
pub(crate) fn choose_displays(
    list: &[Display],
    choice: ScreenChoice,
    bar: Option<(i32, i32)>,
    pointer: Option<(i32, i32)>,
) -> Vec<usize> {
    if list.is_empty() {
        return Vec::new();
    }
    let main = list.iter().position(|d| d.primary).unwrap_or(0);
    match choice {
        ScreenChoice::All => (0..list.len()).collect(),
        ScreenChoice::Main => vec![main],
        ScreenChoice::AppScreen => {
            let under = |p: Option<(i32, i32)>| p.and_then(|p| list.iter().position(|d| d.contains(p)));
            let at_pointer = under(pointer);
            let pick = match under(bar) {
                Some(b) if list.len() > 1 => at_pointer
                    .filter(|&i| i != b)
                    .or_else(|| (main != b).then_some(main))
                    .or_else(|| (0..list.len()).find(|&i| i != b)),
                _ => at_pointer,
            };
            vec![pick.unwrap_or(main)]
        }
    }
}

/// A box drawn on the region overlay, in CSS pixels of that window, turned
/// into image pixels of its display and kept inside the image. `None` when
/// nothing is left (AC-M05.4).
pub(crate) fn css_rect_to_pixels(css: (f64, f64, f64, f64), scale: f64, img_w: u32, img_h: u32) -> Option<Rect> {
    let (x, y, w, h) = css;
    if ![x, y, w, h, scale].iter().all(|v| v.is_finite()) || scale <= 0.0 {
        return None;
    }
    let x0 = (x * scale).round().clamp(0.0, f64::from(img_w));
    let y0 = (y * scale).round().clamp(0.0, f64::from(img_h));
    let x1 = ((x + w) * scale).round().clamp(0.0, f64::from(img_w));
    let y1 = ((y + h) * scale).round().clamp(0.0, f64::from(img_h));
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    (w >= 2 && h >= 2).then_some(Rect {
        x: x0 as i32,
        y: y0 as i32,
        w,
        h,
    })
}

/// Enter may reuse the last box only when it was drawn on the same display,
/// at the same scale, and still fits inside it (AC-M05.4).
pub(crate) fn region_reusable(last: &RegionRef, display_id: &str, scale: f32, img_w: u32, img_h: u32) -> bool {
    let r = last.rect;
    last.display_id == display_id
        && (last.scale - scale).abs() < 0.01
        && r.x >= 0
        && r.y >= 0
        && r.w > 0
        && r.h > 0
        && u64::from(r.x.unsigned_abs()) + u64::from(r.w) <= u64::from(img_w)
        && u64::from(r.y.unsigned_abs()) + u64::from(r.h) <= u64::from(img_h)
}

/// Cut `rect` (image pixels) out of a frozen display image.
pub(crate) fn crop(img: &RgbaImage, rect: Rect) -> Result<RgbaImage, CaptureError> {
    let (iw, ih) = img.dimensions();
    let x = rect.x.max(0).unsigned_abs().min(iw);
    let y = rect.y.max(0).unsigned_abs().min(ih);
    let w = rect.w.min(iw - x);
    let h = rect.h.min(ih - y);
    if w == 0 || h == 0 {
        return Err(CaptureError::EmptyRegion);
    }
    Ok(image::imageops::crop_imm(img, x, y, w, h).to_image())
}

/// One frozen display image, taken before the region overlay opens.
pub(crate) struct Frozen {
    pub display: Display,
    pub image: RgbaImage,
    pub scale: f32,
    pub shutter: testmate_core::model::Stamp,
}

/// A captured region of a frozen display image.
pub(crate) fn region_image(f: &Frozen, rect: Rect) -> Result<CapturedImage, CaptureError> {
    let img = crop(&f.image, rect)?;
    Ok(CapturedImage {
        png: encode_png(&img)?,
        mostly_black: mostly_black(&img),
        shutter: f.shutter,
        display_id: f.display.id.clone(),
        rect,
        scale: f.scale,
    })
}

/// A capturer that hands over images taken earlier (region capture).
pub(crate) struct Prepared(pub Vec<CapturedImage>);

impl Capturer for Prepared {
    type Error = CaptureError;

    fn capture(&mut self, _req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        if self.0.is_empty() {
            return Err(CaptureError::NoMonitor);
        }
        Ok(std::mem::take(&mut self.0))
    }
}

impl<'a> ScreenCapturer<'a> {
    /// A capturer that stamps shutter time from `clock`.
    pub(crate) fn new(clock: &'a dyn Clock) -> Self {
        ScreenCapturer {
            clock,
            granted: crate::probes::screen_recording_granted,
            cursor: None,
            bar: None,
            screen: ScreenChoice::AppScreen,
        }
    }

    /// Settings → Which screen, and where the bar is.
    pub(crate) fn with_screen(mut self, screen: ScreenChoice, bar: Option<(i32, i32)>) -> Self {
        self.screen = screen;
        self.bar = bar;
        self
    }

    /// Every display, frozen now (region capture: before the overlay opens).
    pub(crate) fn freeze_all(&self) -> Result<Vec<Frozen>, CaptureError> {
        self.ready()?;
        let monitors = xcap::Monitor::all().map_err(|e| friendly_error(&e.to_string()))?;
        let mut out = Vec::with_capacity(monitors.len());
        for m in monitors {
            let image = m.capture_image().map_err(|e| friendly_error(&e.to_string()))?;
            out.push(Frozen {
                display: display_of(&m),
                scale: m.scale_factor().unwrap_or(1.0),
                shutter: self.clock.now(),
                image,
            });
        }
        if out.is_empty() {
            return Err(CaptureError::NoMonitor);
        }
        Ok(out)
    }

    /// Capture the display under this point.
    pub(crate) fn with_cursor(mut self, cursor: Option<(i32, i32)>) -> Self {
        self.cursor = cursor;
        self
    }

    /// Replace the permission probe (tests).
    #[cfg(test)]
    pub(crate) fn with_permission(mut self, granted: fn() -> bool) -> Self {
        self.granted = granted;
        self
    }

    /// Ok when a capture may run now; checked before the window hides.
    pub(crate) fn ready(&self) -> Result<(), CaptureError> {
        permission_gate((self.granted)())
    }
}

fn display_of(m: &xcap::Monitor) -> Display {
    Display {
        id: m.id().map(|id| id.to_string()).unwrap_or_default(),
        x: m.x().unwrap_or(0),
        y: m.y().unwrap_or(0),
        w: m.width().unwrap_or(0),
        h: m.height().unwrap_or(0),
        primary: m.is_primary().unwrap_or(false),
    }
}

impl Capturer for ScreenCapturer<'_> {
    type Error = CaptureError;

    fn capture(&mut self, req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        self.ready()?;
        let monitors = xcap::Monitor::all().map_err(|e| friendly_error(&e.to_string()))?;
        let displays: Vec<Display> = monitors.iter().map(display_of).collect();
        let choice = if req.mode == CaptureMode::AllScreens {
            ScreenChoice::All
        } else {
            self.screen
        };
        let picked = choose_displays(&displays, choice, self.bar, self.cursor);
        if picked.is_empty() {
            return Err(CaptureError::NoMonitor);
        }
        let mut out = Vec::with_capacity(picked.len());
        for i in picked {
            let (m, d) = (&monitors[i], &displays[i]);
            let img = m.capture_image().map_err(|e| friendly_error(&e.to_string()))?;
            out.push(CapturedImage {
                png: encode_png(&img)?,
                mostly_black: mostly_black(&img),
                shutter: self.clock.now(),
                display_id: d.id.clone(),
                rect: Rect {
                    x: d.x,
                    y: d.y,
                    w: img.width(),
                    h: img.height(),
                },
                scale: m.scale_factor().unwrap_or(1.0),
            });
        }
        Ok(out)
    }
}

/// A generated image instead of the screen: a gradient with a band whose
/// position changes per shot, so every image (and hash) differs.
pub(crate) struct FakeCapturer<'a> {
    clock: &'a dyn Clock,
    /// Displays it pretends to have (`AllScreens` returns one image each).
    screens: u32,
    count: u32,
    width: u32,
    height: u32,
}

impl<'a> FakeCapturer<'a> {
    /// A fake 1280 × 800 display.
    pub(crate) fn new(clock: &'a dyn Clock) -> Self {
        FakeCapturer {
            clock,
            screens: 1,
            count: 0,
            width: 1280,
            height: 800,
        }
    }

    /// Pretend to have `n` displays.
    #[cfg(test)]
    pub(crate) fn with_screens(mut self, n: u32) -> Self {
        self.screens = n.max(1);
        self
    }

    /// Pretend the displays are `width` × `height`.
    #[cfg(test)]
    pub(crate) fn with_size(mut self, width: u32, height: u32) -> Self {
        (self.width, self.height) = (width.max(1), height.max(1));
        self
    }

    /// Shots taken so far.
    pub(crate) fn count(&self) -> u32 {
        self.count
    }
}

/// Make the fake image for shot `n`.
pub(crate) fn fake_image(width: u32, height: u32, n: u32) -> RgbaImage {
    let band = (n * 97) % height.max(1);
    RgbaImage::from_fn(width, height, |x, y| {
        if y >= band && y < band + 40 {
            Rgba([200, 50, 40, 255])
        } else {
            let r = (x * 255 / width.max(1)) as u8;
            let g = (y * 255 / height.max(1)) as u8;
            Rgba([r, g, (n * 40 % 256) as u8, 255])
        }
    })
}

impl Capturer for FakeCapturer<'_> {
    type Error = CaptureError;

    fn capture(&mut self, req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        let n = if req.mode == CaptureMode::AllScreens {
            self.screens
        } else {
            1
        };
        let mut out = Vec::new();
        for screen in 1..=n {
            self.count += 1;
            let img = fake_image(self.width, self.height, self.count);
            out.push(CapturedImage {
                png: encode_png(&img)?,
                mostly_black: mostly_black(&img),
                shutter: self.clock.now(),
                display_id: format!("fake-{screen}"),
                rect: Rect {
                    x: 0,
                    y: 0,
                    w: self.width,
                    h: self.height,
                },
                scale: 2.0,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(id: &str, x: i32, primary: bool) -> Display {
        Display {
            id: id.into(),
            x,
            y: 0,
            w: 1000,
            h: 800,
            primary,
        }
    }

    #[test]
    fn the_screen_without_the_bar_is_the_app_screen_h1() {
        let two = [d("main", 0, true), d("side", 1000, false)];
        let app = ScreenChoice::AppScreen;
        // Bar on the main screen: the other one, even with the pointer on the bar.
        assert_eq!(choose_displays(&two, app, Some((50, 50)), Some((60, 60))), vec![1]);
        // Bar on the side screen: the main one.
        assert_eq!(choose_displays(&two, app, Some((1500, 50)), None), vec![0]);
        // Bar place unknown: the pointer's screen, else main.
        assert_eq!(choose_displays(&two, app, None, Some((1500, 10))), vec![1]);
        assert_eq!(choose_displays(&two, app, None, None), vec![0]);
        // One screen: that one.
        assert_eq!(choose_displays(&two[..1], app, Some((50, 50)), None), vec![0]);
        // Three screens, bar on main, pointer on the third: the third.
        let three = [d("main", 0, true), d("b", 1000, false), d("c", -1000, false)];
        assert_eq!(choose_displays(&three, app, Some((5, 5)), Some((-500, 5))), vec![2]);
        assert_eq!(
            choose_displays(&three, ScreenChoice::Main, None, Some((-500, 5))),
            vec![0]
        );
        assert_eq!(choose_displays(&three, ScreenChoice::All, None, None), vec![0, 1, 2]);
        assert!(choose_displays(&[], app, None, None).is_empty());
    }

    #[test]
    fn region_boxes_crop_and_reuse_ac_m05_4() {
        // CSS pixels × scale, kept inside the image.
        let r = css_rect_to_pixels((10.0, 20.0, 100.0, 50.0), 2.0, 2000, 1600).unwrap();
        assert_eq!(
            r,
            Rect {
                x: 20,
                y: 40,
                w: 200,
                h: 100
            }
        );
        let r = css_rect_to_pixels((900.0, 700.0, 500.0, 500.0), 2.0, 2000, 1600).unwrap();
        assert_eq!((r.w, r.h), (200, 200));
        assert!(css_rect_to_pixels((0.0, 0.0, 0.4, 0.4), 2.0, 2000, 1600).is_none());
        assert!(css_rect_to_pixels((0.0, 0.0, f64::NAN, 5.0), 2.0, 2000, 1600).is_none());
        let img = fake_image(400, 300, 1);
        let out = crop(
            &img,
            Rect {
                x: 10,
                y: 10,
                w: 50,
                h: 40,
            },
        )
        .unwrap();
        assert_eq!(out.dimensions(), (50, 40));
        assert_eq!(out.get_pixel(0, 0), img.get_pixel(10, 10));
        assert_eq!(
            crop(
                &img,
                Rect {
                    x: 390,
                    y: 0,
                    w: 50,
                    h: 40
                }
            )
            .unwrap()
            .width(),
            10
        );
        assert!(matches!(
            crop(
                &img,
                Rect {
                    x: 500,
                    y: 0,
                    w: 5,
                    h: 5
                }
            ),
            Err(CaptureError::EmptyRegion)
        ));
        let last = RegionRef {
            display_id: "1".into(),
            rect: Rect {
                x: 20,
                y: 40,
                w: 200,
                h: 100,
            },
            scale: 2.0,
        };
        assert!(region_reusable(&last, "1", 2.0, 2000, 1600));
        assert!(!region_reusable(&last, "2", 2.0, 2000, 1600), "other display");
        assert!(!region_reusable(&last, "1", 1.0, 2000, 1600), "other scale");
        assert!(!region_reusable(&last, "1", 2.0, 150, 1600), "no longer fits");
    }

    #[test]
    fn capture_is_refused_before_the_capture_api_when_permission_is_off() {
        assert!(permission_gate(true).is_ok());
        let clock = crate::clock::SystemClock::new();
        let mut cap = ScreenCapturer::new(&clock).with_permission(|| false);
        let req = CaptureRequest {
            mode: CaptureMode::FullScreen,
            delay_ms: 0,
            region: None,
        };
        let err = cap.capture(&req).unwrap_err();
        assert!(matches!(err, CaptureError::PermissionMissing));
        assert_eq!(
            err.to_string(),
            "Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on."
        );
    }

    #[test]
    fn black_images_are_flagged_ac_m05_n1() {
        let black = RgbaImage::from_pixel(1000, 600, Rgba([3, 3, 3, 255]));
        assert!(mostly_black(&black));
        let mut almost = black.clone();
        // 2% bright pixels: still over 99%? No: 98% dark is not flagged.
        for y in 0..12 {
            for x in 0..1000 {
                almost.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        assert!(!mostly_black(&almost), "98% dark is a real screen");
        assert!(!mostly_black(&fake_image(1280, 800, 1)));
    }

    #[test]
    fn backend_errors_become_tester_messages() {
        assert!(matches!(
            friendly_error("CGDisplayCreateImage failed: not authorized"),
            CaptureError::PermissionMissing
        ));
        assert!(matches!(
            friendly_error("Access is denied. (0x80070005)"),
            CaptureError::PermissionMissing
        ));
        assert!(matches!(friendly_error("Not found monitor"), CaptureError::NoMonitor));
        let e = friendly_error("Not supported");
        assert_eq!(
            e.to_string(),
            "The screen could not be captured: screen capture is not supported on this system. Try again, or open the pre-check."
        );
        assert!(matches!(friendly_error(" BitBlt failed "), CaptureError::Backend(ref s) if s == "BitBlt failed"));
    }
    use crate::clock::SystemClock;
    use testmate_core::model::CaptureMode;

    #[test]
    fn fake_capturer_makes_distinct_valid_pngs() {
        let clock = SystemClock::new();
        let mut c = FakeCapturer::new(&clock);
        let req = CaptureRequest {
            mode: CaptureMode::FullScreen,
            delay_ms: 0,
            region: None,
        };
        let a = c.capture(&req).unwrap().remove(0);
        let b = c.capture(&req).unwrap().remove(0);
        assert!(a.png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert_ne!(a.png, b.png);
        let img = image::load_from_memory(&a.png).unwrap();
        assert_eq!((img.width(), img.height()), (1280, 800));
        assert_eq!(c.count(), 2);
    }
}
