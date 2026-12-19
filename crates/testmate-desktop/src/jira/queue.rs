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

/// One run waiting to be uploaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueItem {
    pub run_id: String,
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
}

/// The queue file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Queue {
    path: PathBuf,
    pub items: Vec<QueueItem>,
}

impl Queue {
    /// Read the queue; a missing or damaged file is an empty queue.
    pub(crate) fn load(path: &Path) -> Queue {
        let items = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Queue {
            path: path.to_path_buf(),
            items,
        }
    }

    pub(crate) fn save(&self) -> Result<(), StorageError> {
        let body = serde_json::to_vec_pretty(&self.items).unwrap_or_default();
        write_file_atomic(&self.path, &body, true)
    }

    pub(crate) fn get(&self, run_id: &str) -> Option<&QueueItem> {
        self.items.iter().find(|i| i.run_id == run_id)
    }

    pub(crate) fn get_mut(&mut self, run_id: &str) -> Option<&mut QueueItem> {
        self.items.iter_mut().find(|i| i.run_id == run_id)
    }

    /// Add or replace the item of a run; the first `since` is kept.
    pub(crate) fn upsert(&mut self, mut item: QueueItem) {
        match self.get_mut(&item.run_id) {
            Some(old) => {
                item.since_ms = old.since_ms;
                *old = item;
            }
            None => self.items.push(item),
        }
    }

    /// Remove a run's item; `true` if there was one.
    pub(crate) fn remove(&mut self, run_id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.run_id != run_id);
        before != self.items.len()
    }

    /// Items the background retry may send now.
    pub(crate) fn due(&self) -> Vec<QueueItem> {
        self.items.iter().filter(|i| i.state.auto_retry()).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(run: &str, state: QueueState) -> QueueItem {
        QueueItem {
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
        }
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

    #[test]
    fn a_damaged_file_is_an_empty_queue() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(QUEUE_FILE);
        std::fs::write(&path, "{nope").unwrap();
        assert!(Queue::load(&path).items.is_empty());
    }
}
