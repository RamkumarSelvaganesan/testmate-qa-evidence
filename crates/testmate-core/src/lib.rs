//! Shared core of Testmate QA Evidence.
//!
//! Everything that is not OS-specific lives here, so the desktop app and the
//! later browser edition use the same code (PRD, Appendix E: "Browser-ready
//! from the first sprint"). The crate makes no direct OS calls: time, storage,
//! capture and secrets come in through the traits in [`host`].

pub mod api;
pub mod eventlog;
pub mod host;
pub mod import;
pub mod jira;
pub mod limits;
pub mod manifest;
pub mod mask;
pub mod mcp;
pub mod model;
pub mod naming;
pub mod precheck;
pub mod report;
pub mod result;
pub mod run;
pub mod sanitize;
pub mod timefmt;
pub mod verify;

pub use model::*;
pub use result::overall_result;
pub use run::{Run, RunError};
