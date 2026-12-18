//! Host interfaces (PRD, Appendix E). Each host (desktop on macOS, desktop on
//! Windows, browser edition) gives one implementation; the core only sees
//! these traits.

use crate::model::{CaptureMode, Rect, Stamp};

/// Clock. The core never reads the system clock itself.
pub trait Clock {
    fn now(&self) -> Stamp;
}

/// Storage for one run's live folder. Implementations must make `append_line`
/// durable before returning (F_FULLFSYNC on macOS, FlushFileBuffers on
/// Windows, OPFS flush in the browser).
pub trait Storage {
    type Error: std::error::Error + Send + Sync + 'static;

    fn append_line(&mut self, rel_path: &str, line: &str) -> Result<(), Self::Error>;
    fn read_to_string(&self, rel_path: &str) -> Result<Option<String>, Self::Error>;
    /// Write the bytes to a temp file, flush, then rename into place.
    fn write_atomic(&mut self, rel_path: &str, bytes: &[u8]) -> Result<(), Self::Error>;
    /// Create a folder only if it does not exist yet; returns false if it did.
    fn create_dir_new(&mut self, rel_path: &str) -> Result<bool, Self::Error>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureRequest {
    pub mode: CaptureMode,
    pub delay_ms: u32,
    /// For Region: the box to reuse, with the display it was drawn on.
    pub region: Option<RegionRef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegionRef {
    pub display_id: String,
    pub rect: Rect,
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapturedImage {
    pub png: Vec<u8>,
    pub shutter: Stamp,
    pub display_id: String,
    pub rect: Rect,
    pub scale: f32,
    /// Over 99% of pixels are black (AC-M05.N1), measured on the raw pixels.
    pub mostly_black: bool,
}

pub trait Capturer {
    type Error: std::error::Error + Send + Sync + 'static;
    /// Returns one image per monitor for `AllScreens`, otherwise one.
    fn capture(&mut self, req: &CaptureRequest) -> Result<Vec<CapturedImage>, Self::Error>;
}

pub trait Secrets {
    type Error: std::error::Error + Send + Sync + 'static;
    fn get(&self, key: &str) -> Result<Option<String>, Self::Error>;
    fn set(&mut self, key: &str, value: &str) -> Result<(), Self::Error>;
    fn delete(&mut self, key: &str) -> Result<(), Self::Error>;
}

pub trait Notifications {
    fn notify(&self, title: &str, body: &str);
}
