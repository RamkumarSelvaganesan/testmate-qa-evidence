//! Shared core of Testmate DocGen.
//!
//! Everything that is not OS-specific lives here, so the desktop app and the
//! later browser edition use the same code (PRD, Appendix E: "Browser-ready
//! from the first sprint"). The crate makes no direct OS calls: time, storage,
//! capture and secrets come in through the traits in [`host`].

pub mod eventlog;
pub mod host;
pub mod import;
pub mod mask;
pub mod model;
pub mod naming;
pub mod precheck;
pub mod result;
pub mod run;

pub use model::*;
pub use result::overall_result;
pub use run::{Run, RunError};
