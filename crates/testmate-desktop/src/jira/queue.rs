//! The "Not uploaded" queue in `<app data>/jira-queue.json` (spec J2,
//! J-R1 items 4 and 7, J-R2 item 4). It survives restarts. Each item keeps
//! the file set confirmed in the privacy check; the background retry sends
//! exactly that, and only for items in the `queued` state.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use testmate_core::jira::{Failure, QueueState};
use uuid::Uuid;

use crate::storage::{write_file_atomic, StorageError};

/// The queue file name in the app data folder.
pub(crate) const QUEUE_FILE: &str = "jira-queue.json";

/// What a queue item sends (contract Section K: `kind`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ItemKind {
    /// A run's report upload.
    #[default]
    Run,
    /// A bug to create (Log bug while offline, K4).
    Bug,
}

/// One run (or one bug) waiting to be uploaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueItem {
    #[serde(default)]
    pub kind: ItemKind,
    pub run_id: String,
    /// The failed step of a Bug item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_id: Option<Uuid>,
    /// The bug draft (idempotency label) of a Bug item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bug_uuid: Option<Uuid>,
    pub title: String,
    pub issue_key: String,
    pub reason: String,
    pub reason_code: Failure,
    pub state: QueueState,
    /// When it was first queued (UTC ms).
    pub since_ms: i64,
    /// The report version the file set was confirmed for.
    pub report_version: u32,
    /// File IDs confirmed in the privacy check.
    pub files: Vec<String>,
    /// Images left out in the privacy check.
    pub leave_out: Vec<Uuid>,
    /// F17 P2-1: the Jira site and account the set was checked for. The
    /// item is sent only there; empty in files from before this field.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub site: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub email: String,
    /// F19 P2-1: the key of a Bug item's bug when it exists already (its
    /// files or link are what is left to send).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// F18 P2-1 / F19 P2-2: written before an upload or a bug create starts
    /// and cleared when it ends. Still set at the next start = the app
    /// closed mid-send.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_flight: bool,
}

impl QueueItem {
    /// The item's ID in the queue: the run ID, or `bug:<uuid>` for a bug.
    pub(crate) fn id(&self) -> String {
        match (self.kind, self.bug_uuid) {
            (ItemKind::Bug, Some(u)) => bug_id(u),
            _ => self.run_id.clone(),
        }
    }
}

/// The queue ID of a bug item.
pub(crate) fn bug_id(bug_uuid: Uuid) -> String {
    format!("bug:{bug_uuid}")
}

/// The queue file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Queue {
    path: PathBuf,
    pub items: Vec<QueueItem>,
    /// Items that could not be read at load (E5): the file was kept as a
    /// timestamped `.bak` and this many uploads need doing again.
    pub lost: usize,
    /// Where the damaged file was kept.
    pub bak: Option<PathBuf>,
}

/// A free `<file>.<UTC stamp>[-n].bak` next to `path` (K-R2 item 10: every
/// `.bak` is timestamped and never overwritten).
pub(crate) fn bak_path(path: &Path) -> PathBuf {
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 0;
    loop {
        let suffix = if n == 0 { String::new() } else { format!("-{n}") };
        let p = path.with_file_name(format!("{name}.{stamp}{suffix}.bak"));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

impl Queue {
    /// Read the queue. A missing file is an empty queue. A damaged file
    /// (E5) is renamed to a timestamped `.bak` first; the items that can
    /// still be read are kept and the rest are counted in `lost`.
    pub(crate) fn load(path: &Path) -> Queue {
        let mut q = Queue {
            path: path.to_path_buf(),
            ..Queue::default()
        };
        let Ok(bytes) = std::fs::read(path) else {
            return q;
        };
        if let Ok(items) = serde_json::from_slice::<Vec<QueueItem>>(&bytes) {
            q.items = items;
            return q;
        }
        match serde_json::from_slice::<Vec<serde_json::Value>>(&bytes) {
            Ok(raw) => {
                for v in raw {
                    match serde_json::from_value::<QueueItem>(v) {
                        Ok(i) => q.items.push(i),
                        Err(_) => q.lost += 1,
                    }
                }
            }
            Err(_) => {
                let text = String::from_utf8_lossy(&bytes);
                q.lost = text.matches("\"runId\"").count().max(1);
            }
        }
        let bak = bak_path(path);
        match std::fs::rename(path, &bak) {
            Ok(()) => q.bak = Some(bak),
            Err(e) => eprintln!("warning: the damaged Jira queue could not be kept as .bak: {e}"),
        }
        q
    }

    pub(crate) fn save(&self) -> Result<(), StorageError> {
        let body = serde_json::to_vec_pretty(&self.items).unwrap_or_default();
        write_file_atomic(&self.path, &body, true)
    }

    /// An item by its ID (a run ID, or `bug:<uuid>`).
    pub(crate) fn get(&self, id: &str) -> Option<&QueueItem> {
        self.items.iter().find(|i| i.id() == id)
    }

    pub(crate) fn get_mut(&mut self, id: &str) -> Option<&mut QueueItem> {
        self.items.iter_mut().find(|i| i.id() == id)
    }

    /// Add or replace an item; the first `since` is kept.
    pub(crate) fn upsert(&mut self, mut item: QueueItem) {
        match self.get_mut(&item.id()) {
            Some(old) => {
                item.since_ms = old.since_ms;
                *old = item;
            }
            None => self.items.push(item),
        }
    }

    /// Remove an item by ID; `true` if there was one.
    pub(crate) fn remove(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id() != id);
        before != self.items.len()
    }

    /// Remove every item of a run (the run was deleted).
    pub(crate) fn remove_run(&mut self, run_id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.run_id != run_id);
        before != self.items.len()
    }

    /// Items the background retry may send now (never one being sent).
    pub(crate) fn due(&self) -> Vec<QueueItem> {
        self.items
            .iter()
            .filter(|i| i.state.auto_retry() && !i.in_flight)
            .cloned()
            .collect()
    }

    /// F18 P2-1 / F19 P2-2: at start, an item still marked in flight was cut
    /// off by a quit or crash. A run upload becomes `stopped` (some files
    /// may be on the issue, no comment); a bug is checked again by the
    /// background retry (label search, never a second create). `true` when
    /// anything changed.
    pub(crate) fn recover_in_flight(&mut self) -> bool {
        let mut changed = false;
        for i in self.items.iter_mut().filter(|i| i.in_flight) {
            i.in_flight = false;
            changed = true;
            match i.kind {
                ItemKind::Run => {
                    i.state = QueueState::Stopped;
                    i.reason_code = Failure::Cancelled;
                    i.reason = format!(
                        "The app closed during the upload. Some files may be on {}, but no comment was added. Retry now sends the rest.",
                        i.issue_key
                    );
                }
                ItemKind::Bug => {
                    i.state = QueueState::Queued;
                    i.reason =
                        "The app closed while the bug was being sent. Testmate checks Jira and finishes it by itself."
                            .into();
                }
            }
        }
        changed
    }
}

/// The file of each run's last privacy-check choice, next to the queue.
pub(crate) const LEFT_OUT_FILE: &str = "jira-left-out.json";

/// What the tester left out at a run's last confirmed privacy check
/// (F17-1): the next check of the run (Retry now, a new upload from Done or
/// Review, after a plain re-export too) starts with these unticked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct LeftOut {
    /// File row IDs left out (`pdf`, `zip`, API and console paths).
    pub files: Vec<String>,
    /// Images left out (evidence IDs).
    pub images: Vec<Uuid>,
}

/// Every run's last choice, in `<app data>/jira-left-out.json`. A missing
/// or unreadable file is empty: the queue item and the manifest still
/// hold the choice of an unsent or re-exported upload.
#[derive(Debug, Default)]
pub(crate) struct LeftOutStore {
    path: PathBuf,
    runs: std::collections::BTreeMap<String, LeftOut>,
}

impl LeftOutStore {
    pub(crate) fn load(path: &Path) -> LeftOutStore {
        let runs = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        LeftOutStore {
            path: path.to_path_buf(),
            runs,
        }
    }

    pub(crate) fn get(&self, run_id: &str) -> Option<&LeftOut> {
        self.runs.get(run_id)
    }

    /// Record a run's confirmed choice and save. An empty choice removes the run.
    pub(crate) fn set(&mut self, run_id: &str, left: LeftOut) {
        if left == LeftOut::default() {
            if self.runs.remove(run_id).is_none() {
                return;
            }
        } else {
            self.runs.insert(run_id.to_string(), left);
        }
        self.save();
    }

    /// Forget a deleted run and save.
    pub(crate) fn forget(&mut self, run_id: &str) {
        if self.runs.remove(run_id).is_some() {
            self.save();
        }
    }

    fn save(&self) {
        let body = serde_json::to_vec_pretty(&self.runs).unwrap_or_default();
        if let Err(e) = write_file_atomic(&self.path, &body, true) {
            eprintln!("warning: the Jira left-out choices could not be saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(run: &str, state: QueueState) -> QueueItem {
        QueueItem {
            kind: ItemKind::Run,
            step_id: None,
            bug_uuid: None,
            run_id: run.into(),
            title: "Checkout".into(),
            issue_key: "QA-1".into(),
            reason: "Can't reach the site".into(),
            reason_code: Failure::Network,
            state,
            since_ms: 1,
            report_version: 2,
            files: vec!["pdf".into()],
            leave_out: vec![Uuid::nil()],
            site: String::new(),
            email: String::new(),
            key: None,
            in_flight: false,
        }
    }

    /// F18 P2-1 ★: an item left in flight by a quit is `stopped` after a
    /// restart (never auto-sent); an in-flight item is never due.
    #[test]
    fn an_upload_cut_off_by_a_quit_is_stopped_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(QUEUE_FILE);
        let mut q = Queue::load(&path);
        q.upsert(QueueItem {
            in_flight: true,
            ..item("a", QueueState::Queued)
        });
        assert!(q.due().is_empty(), "never sent by the background while in flight");
        q.save().unwrap();
        let mut q = Queue::load(&path);
        assert!(q.recover_in_flight());
        let a = q.get("a").unwrap();
        assert_eq!(a.state, QueueState::Stopped);
        assert!(!a.in_flight && a.reason.contains("Retry now sends the rest"));
        assert!(q.due().is_empty());
        assert!(!q.recover_in_flight());
    }

    #[test]
    fn queue_survives_a_restart_and_keeps_the_confirmed_set() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(QUEUE_FILE);
        let mut q = Queue::load(&path);
        assert!(q.items.is_empty());
        q.upsert(item("a", QueueState::Queued));
        q.upsert(item("b", QueueState::NeedsAction));
        let mut again = item("a", QueueState::Reconnect);
        again.since_ms = 99;
        q.upsert(again);
        q.save().unwrap();
        let q = Queue::load(&path);
        assert_eq!(q.items.len(), 2);
        let a = q.get("a").unwrap();
        assert_eq!(a.since_ms, 1, "first queued time kept");
        assert_eq!(a.state, QueueState::Reconnect);
        assert_eq!(a.files, ["pdf"]);
        assert_eq!(a.leave_out, [Uuid::nil()]);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"state\": \"reconnect\"") && text.contains("\"reasonCode\": \"network\""));
    }

    /// F17-1: the left-out choice survives a restart; an empty choice and
    /// a deleted run are dropped from the file.
    #[test]
    fn left_out_choices_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LEFT_OUT_FILE);
        let mut s = LeftOutStore::load(&path);
        assert!(s.get("a").is_none());
        let left = LeftOut {
            files: vec!["pdf".into()],
            images: vec![Uuid::nil()],
        };
        s.set("a", left.clone());
        s.set("b", LeftOut::default());
        let mut s = LeftOutStore::load(&path);
        assert_eq!(s.get("a"), Some(&left));
        assert!(s.get("b").is_none());
        s.set("a", LeftOut::default());
        assert!(LeftOutStore::load(&path).get("a").is_none());
        s.set("c", left);
        s.forget("c");
        assert!(LeftOutStore::load(&path).get("c").is_none());
        std::fs::write(&path, "{nope").unwrap();
        assert!(
            LeftOutStore::load(&path).get("a").is_none(),
            "damaged file reads as empty"
        );
    }

    #[test]
    fn only_queued_items_retry_by_themselves() {
        let dir = tempfile::tempdir().unwrap();
        let mut q = Queue::load(&dir.path().join(QUEUE_FILE));
        q.upsert(item("a", QueueState::Queued));
        q.upsert(item("b", QueueState::NeedsAction));
        q.upsert(item("c", QueueState::NeedsCheck));
        q.upsert(item("d", QueueState::Reconnect));
        let due: Vec<String> = q.due().into_iter().map(|i| i.run_id).collect();
        assert_eq!(due, ["a"]);
        assert!(q.remove("a") && !q.remove("a"));
    }

    /// E5-1 ★: a damaged queue is kept as a timestamped `.bak`, counted,
    /// and never saved over (2de3510 read it as empty and overwrote it).
    #[test]
    fn e5_1_a_damaged_file_is_kept_as_bak_and_counted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(QUEUE_FILE);
        let damaged = r#"[{"runId":"a","title":"x"}, {"runId":"b"#;
        std::fs::write(&path, damaged).unwrap();
        let q = Queue::load(&path);
        assert!(q.items.is_empty());
        assert_eq!(q.lost, 2, "both items counted");
        let bak = q.bak.clone().unwrap();
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), damaged, "kept as it was");
        assert!(bak.to_string_lossy().ends_with(".bak") && !path.exists());
        q.save().unwrap();
        // A second damaged file never overwrites the first .bak.
        std::fs::write(&path, "{nope").unwrap();
        let q2 = Queue::load(&path);
        assert_eq!(q2.lost, 1);
        assert_ne!(q2.bak.unwrap(), bak);
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), damaged);
        // One unreadable item among good ones: the good one stays.
        let mut good = serde_json::to_value(item("g", QueueState::Queued)).unwrap();
        good["kind"] = serde_json::json!("run");
        std::fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!([good, {"runId": 3}])).unwrap(),
        )
        .unwrap();
        let q3 = Queue::load(&path);
        assert_eq!((q3.items.len(), q3.lost), (1, 1));
    }

    #[test]
    fn bug_items_are_keyed_by_uuid_and_old_files_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(QUEUE_FILE);
        // A J-era file has no `kind`.
        let mut old = serde_json::to_value(item("a", QueueState::Queued)).unwrap();
        old.as_object_mut().unwrap().remove("kind");
        std::fs::write(&path, serde_json::to_vec(&vec![old]).unwrap()).unwrap();
        let mut q = Queue::load(&path);
        assert_eq!(q.items[0].kind, ItemKind::Run);
        let u = Uuid::new_v4();
        q.upsert(QueueItem {
            kind: ItemKind::Bug,
            step_id: Some(Uuid::nil()),
            bug_uuid: Some(u),
            ..item("a", QueueState::Queued)
        });
        assert_eq!(q.items.len(), 2, "a bug item does not replace the run item");
        assert_eq!(q.get(&bug_id(u)).unwrap().kind, ItemKind::Bug);
        assert_eq!(q.get("a").unwrap().kind, ItemKind::Run);
        assert!(q.remove("a"));
        assert_eq!(q.items.len(), 1);
        assert!(q.remove_run("a"));
        assert!(q.items.is_empty());
        let text = serde_json::to_string(&QueueItem {
            kind: ItemKind::Bug,
            bug_uuid: Some(u),
            ..item("a", QueueState::Queued)
        })
        .unwrap();
        assert!(text.contains("\"kind\":\"bug\"") && text.contains("bugUuid"));
    }
}
