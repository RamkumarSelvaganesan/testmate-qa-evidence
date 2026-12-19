//! `manifest.json` in the output folder: a checksum for every file written
//! (PRD Appendix E, Data model and output folder; S3 checksums).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// File name of the manifest in the run's output folder.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Version of the manifest layout.
pub const MANIFEST_VERSION: u32 = 1;

/// One file in the output folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub sha256: String,
    pub bytes: u64,
    /// Left out at the pre-upload privacy check (spec J3): kept locally,
    /// never sent to Jira, and not shown in this report version.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub excluded_from_upload: bool,
}

/// An image removed in Review: not copied, but its original checksum is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedEntry {
    pub file: String,
    pub sha256: String,
}

/// The manifest itself. Fields added after version 1 shipped are optional,
/// so manifests written by older builds still read (AC-S03.1, F15-4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub manifest_version: u32,
    pub schema_version: u32,
    pub run_id: Uuid,
    pub report_version: u32,
    /// The Testmate version that wrote this export, e.g. `0.1.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    /// When the export was written, UTC, `2026-12-18T09:11:08Z`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported_at: Option<String>,
    /// When the run started and ended, UTC, same format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_ended_at: Option<String>,
    /// `/`-separated path relative to the output folder → entry. Sorted, so
    /// the file is stable for the same content.
    pub files: BTreeMap<String, FileEntry>,
    #[serde(default)]
    pub removed: Vec<RemovedEntry>,
}

impl Manifest {
    /// An empty manifest for a run.
    pub fn new(run_id: Uuid, report_version: u32) -> Self {
        Manifest {
            manifest_version: MANIFEST_VERSION,
            schema_version: crate::model::SCHEMA_VERSION,
            run_id,
            report_version,
            app_version: None,
            exported_at: None,
            run_started_at: None,
            run_ended_at: None,
            files: BTreeMap::new(),
            removed: Vec::new(),
        }
    }

    /// Pretty JSON with a trailing newline.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self).map(|s| s + "\n")
    }
}

/// A UTC time as written in the manifest: `2026-12-18T09:11:08Z`.
pub fn utc_iso(utc_ms: i64) -> String {
    let c = crate::timefmt::local(&crate::model::Stamp {
        utc_ms,
        utc_offset_min: 0,
        monotonic_ms: 0,
    });
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ★ F15-4 (AC-S03.1): app version and UTC times are written, and a
    /// manifest from an older build (without them) still reads.
    #[test]
    fn app_version_and_utc_times_round_trip_and_old_manifests_read() {
        let mut m = Manifest::new(Uuid::nil(), 1);
        m.app_version = Some("0.1.0".into());
        m.exported_at = Some(utc_iso(1_797_585_068_000));
        m.run_started_at = Some(utc_iso(0));
        let json = m.to_json().unwrap();
        assert!(json.contains("\"appVersion\": \"0.1.0\""), "{json}");
        assert!(json.contains("\"exportedAt\": \"2026-12-18T09:11:08Z\""), "{json}");
        assert!(json.contains("\"runStartedAt\": \"1970-01-01T00:00:00Z\""), "{json}");
        assert!(!json.contains("runEndedAt"), "absent when unknown");
        assert_eq!(serde_json::from_str::<Manifest>(&json).unwrap(), m);
        let old = r#"{"manifestVersion":1,"schemaVersion":1,"runId":"00000000-0000-0000-0000-000000000000","reportVersion":2,"files":{}}"#;
        let o: Manifest = serde_json::from_str(old).unwrap();
        assert_eq!((o.app_version, o.exported_at, o.report_version), (None, None, 2));
    }

    #[test]
    fn round_trips_and_sorts_files() {
        let mut m = Manifest::new(Uuid::nil(), 2);
        for f in ["z.pdf", "images/step-a_1.png", "a.docx"] {
            m.files.insert(
                f.into(),
                FileEntry {
                    sha256: "00".repeat(32),
                    bytes: 1,
                    excluded_from_upload: f.ends_with(".png"),
                },
            );
        }
        let json = m.to_json().unwrap();
        let a = json.find("a.docx").unwrap();
        let z = json.find("z.pdf").unwrap();
        assert!(a < z);
        assert!(json.contains("\"runId\""));
        assert_eq!(json.matches("excludedFromUpload").count(), 1, "only when true");
        assert_eq!(serde_json::from_str::<Manifest>(&json).unwrap(), m);
    }
}
