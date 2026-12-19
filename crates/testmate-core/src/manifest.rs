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

/// The manifest itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub manifest_version: u32,
    pub schema_version: u32,
    pub run_id: Uuid,
    pub report_version: u32,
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
            files: BTreeMap::new(),
            removed: Vec::new(),
        }
    }

    /// Pretty JSON with a trailing newline.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self).map(|s| s + "\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
