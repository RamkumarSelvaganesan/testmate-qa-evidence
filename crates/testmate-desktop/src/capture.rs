//! Screen capture (PRD M5). [`ScreenCapturer`] takes the main display with
//! `xcap`; [`FakeCapturer`] makes a generated PNG for tests and `--selftest`.
//! Hiding the Testmate window around a capture is done by the caller
//! (`commands.rs`), so Testmate never appears in evidence (AC-M05.2).

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use testmate_core::host::{CaptureRequest, CapturedImage, Capturer, Clock};
use testmate_core::model::Rect;

/// Why a capture failed. The message is shown to the tester as is.
#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("No screen was found to capture.")]
    NoMonitor,
    #[error("Screen Recording is off for Testmate QA Evidence. Open the pre-check to turn it on.")]
    PermissionMissing,
    #[error("The screen could not be captured: {0}. If this keeps happening, run the pre-check from Home.")]
    Backend(String),
    #[error("The image could not be encoded: {0}")]
    Encode(String),
}

/// Encode RGBA pixels as PNG.
pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, CaptureError> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| CaptureError::Encode(e.to_string()))?;
    Ok(out.into_inner())
}

/// Refuse before touching the capture API when permission is off: on macOS
/// calling it would make the system prompt appear in the middle of a test.
pub fn permission_gate(granted: bool) -> Result<(), CaptureError> {
    if granted {
        Ok(())
    } else {
        Err(CaptureError::PermissionMissing)
    }
}

/// Turn a raw capture-backend error into a message a tester can act on.
pub fn friendly_error(raw: &str) -> CaptureError {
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
pub struct ScreenCapturer<'a> {
    clock: &'a dyn Clock,
    granted: fn() -> bool,
    /// Pointer position in the capture library's coordinates (macOS: global
    /// points; Windows: physical pixels).
    cursor: Option<(i32, i32)>,
}

impl<'a> ScreenCapturer<'a> {
    /// A capturer that stamps shutter time from `clock`.
    pub fn new(clock: &'a dyn Clock) -> Self {
        ScreenCapturer {
            clock,
            granted: crate::probes::screen_recording_granted,
            cursor: None,
        }
    }

    /// Capture the display under this point.
    pub fn with_cursor(mut self, cursor: Option<(i32, i32)>) -> Self {
        self.cursor = cursor;
        self
    }

    /// Replace the permission probe (tests).
    #[cfg(test)]
    pub fn with_permission(mut self, granted: fn() -> bool) -> Self {
        self.granted = granted;
        self
    }

    /// Ok when a capture may run now; checked before the window hides.
    pub fn ready(&self) -> Result<(), CaptureError> {
        permission_gate((self.granted)())
    }

    fn monitor(&self) -> Result<xcap::Monitor, CaptureError> {
        if let Some((x, y)) = self.cursor {
            if let Ok(m) = xcap::Monitor::from_point(x, y) {
                return Ok(m);
            }
        }
        // No pointer position: the primary display (noted in the spec, section C).
        let monitors = xcap::Monitor::all().map_err(|e| friendly_error(&e.to_string()))?;
        let mut main = None;
        for m in monitors {
            if m.is_primary().unwrap_or(false) {
                return Ok(m);
            }
            if main.is_none() {
                main = Some(m);
            }
        }
        main.ok_or(CaptureError::NoMonitor)
    }
}

impl Capturer for ScreenCapturer<'_> {
    type Error = CaptureError;

    fn capture(&mut self, _req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        self.ready()?;
        let m = self.monitor()?;
        let img = m.capture_image().map_err(|e| friendly_error(&e.to_string()))?;
        let shutter = self.clock.now();
        let rect = Rect {
            x: m.x().unwrap_or(0),
            y: m.y().unwrap_or(0),
            w: img.width(),
            h: img.height(),
        };
        Ok(vec![CapturedImage {
            png: encode_png(&img)?,
            shutter,
            display_id: m.id().map(|id| id.to_string()).unwrap_or_default(),
            rect,
            scale: m.scale_factor().unwrap_or(1.0),
        }])
    }
}

/// A generated image instead of the screen: a gradient with a band whose
/// position changes per shot, so every image (and hash) differs.
pub struct FakeCapturer<'a> {
    clock: &'a dyn Clock,
    count: u32,
    width: u32,
    height: u32,
}

impl<'a> FakeCapturer<'a> {
    /// A fake 1280 × 800 display.
    pub fn new(clock: &'a dyn Clock) -> Self {
        FakeCapturer {
            clock,
            count: 0,
            width: 1280,
            height: 800,
        }
    }

    /// Shots taken so far.
    pub fn count(&self) -> u32 {
        self.count
    }
}

/// Make the fake image for shot `n`.
pub fn fake_image(width: u32, height: u32, n: u32) -> RgbaImage {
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

    fn capture(&mut self, _req: &CaptureRequest) -> Result<Vec<CapturedImage>, CaptureError> {
        self.count += 1;
        let img = fake_image(self.width, self.height, self.count);
        Ok(vec![CapturedImage {
            png: encode_png(&img)?,
            shutter: self.clock.now(),
            display_id: "fake-1".into(),
            rect: Rect {
                x: 0,
                y: 0,
                w: self.width,
                h: self.height,
            },
            scale: 2.0,
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "The screen could not be captured: screen capture is not supported on this system. If this keeps happening, run the pre-check from Home."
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
