//! S1 limits (spec-mcp.md L-P2 S1, FD-3): per app name and `childId`.
//!
//! - At most [`CALLS_PER_SEC`] calls in any 1 s from one `(name, childId)`.
//! - At most [`CHILDREN_PER_MIN`] `childId`s of one name active in any
//!   60 s window; the next new one is refused until one goes quiet.
//!
//! The clock is passed in, so tests drive it. A refused call is not
//! counted. `testmate_status` is not limited (it never fails, FD-5).

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Calls a second per `(name, childId)`.
pub(crate) const CALLS_PER_SEC: usize = 20;
/// `childId`s per name in [`CHILD_WINDOW`].
pub(crate) const CHILDREN_PER_MIN: usize = 4;
const CALL_WINDOW: Duration = Duration::from_secs(1);
pub(crate) const CHILD_WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub(crate) struct Limits {
    /// Call times in the last second, per `(name, childId)`.
    calls: HashMap<(String, String), VecDeque<Instant>>,
    /// Each `childId`'s last call, per name.
    children: HashMap<String, Vec<(String, Instant)>>,
    /// When a `limit` refusal of each name was last written to the run log.
    limit_logged: HashMap<String, Instant>,
}

impl Limits {
    /// Count one call, or refuse it with the milliseconds until a retry can
    /// pass.
    pub(crate) fn check(&mut self, name: &str, child: &str, now: Instant) -> Result<(), u64> {
        let kids = self.children.entry(name.to_string()).or_default();
        kids.retain(|(_, at)| now.saturating_duration_since(*at) < CHILD_WINDOW);
        let known = kids.iter().position(|(c, _)| c == child);
        if known.is_none() && kids.len() >= CHILDREN_PER_MIN {
            let oldest = kids.iter().map(|(_, at)| *at).min().unwrap_or(now);
            return Err(ms_left(CHILD_WINDOW, now.saturating_duration_since(oldest)));
        }
        let q = self.calls.entry((name.to_string(), child.to_string())).or_default();
        while q
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= CALL_WINDOW)
        {
            q.pop_front();
        }
        if q.len() >= CALLS_PER_SEC {
            let first = q.front().copied().unwrap_or(now);
            return Err(ms_left(CALL_WINDOW, now.saturating_duration_since(first)));
        }
        q.push_back(now);
        match known {
            Some(i) => kids[i].1 = now,
            None => kids.push((child.to_string(), now)),
        }
        self.prune(now);
        Ok(())
    }

    /// Whether this `limit` refusal of `name` goes into the run log: the
    /// first in each [`CHILD_WINDOW`] only. An app that keeps calling over
    /// the limit would otherwise write and sync one event per call, holding
    /// the engine and the tester's own marks back (final review 2).
    pub(crate) fn log_limit_now(&mut self, name: &str, now: Instant) -> bool {
        match self.limit_logged.get(name) {
            Some(at) if now.saturating_duration_since(*at) < CHILD_WINDOW => false,
            _ => {
                self.limit_logged.insert(name.to_string(), now);
                if self.limit_logged.len() > 64 {
                    self.limit_logged
                        .retain(|_, at| now.saturating_duration_since(*at) < CHILD_WINDOW);
                }
                true
            }
        }
    }

    /// Drop entries nobody used for a minute, so memory stays bounded.
    fn prune(&mut self, now: Instant) {
        if self.calls.len() < 64 {
            return;
        }
        self.calls.retain(|_, q| {
            q.back()
                .is_some_and(|t| now.saturating_duration_since(*t) < CHILD_WINDOW)
        });
        self.children.retain(|_, k| !k.is_empty());
    }
}

fn ms_left(window: Duration, used: Duration) -> u64 {
    u64::try_from(window.saturating_sub(used).as_millis())
        .unwrap_or(u64::MAX)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn child(n: u8) -> String {
        format!("{n:032x}")
    }

    /// ★ S1, FD-3: a fifth `childId` of one name inside 60 s is refused.
    /// The positive half matters as much: the first four pass, a known
    /// child keeps working, another name is not affected, and after the
    /// window the fifth passes. (Guard: the `childId` window; without it
    /// the fifth passes at once.)
    #[test]
    fn fifth_child_in_60s_refused() {
        let t0 = Instant::now();
        let mut l = Limits::default();
        for n in 0..4 {
            assert_eq!(
                l.check("Helper", &child(n), t0 + Duration::from_secs(u64::from(n))),
                Ok(())
            );
        }
        let fifth = l.check("Helper", &child(9), t0 + Duration::from_secs(10));
        let retry = fifth.expect_err("fifth child refused");
        assert!(
            (49_000..=50_000).contains(&retry),
            "retry after the oldest ages out: {retry}"
        );
        assert_eq!(
            l.check("Helper", &child(2), t0 + Duration::from_secs(11)),
            Ok(()),
            "known child"
        );
        assert_eq!(
            l.check("Other app", &child(9), t0 + Duration::from_secs(11)),
            Ok(()),
            "per name"
        );
        // Child 0 last called at t0: at 61 s it is out of the window.
        assert_eq!(l.check("Helper", &child(9), t0 + Duration::from_secs(61)), Ok(()));
    }

    /// FD-3: the same name with two `childId`s is two connections, each
    /// with its own 20-a-second budget.
    #[test]
    fn same_name_two_child_ids_two_connections() {
        let t0 = Instant::now();
        let mut l = Limits::default();
        for _ in 0..CALLS_PER_SEC {
            assert_eq!(l.check("Helper", &child(1), t0), Ok(()));
        }
        assert!(l.check("Helper", &child(1), t0).is_err());
        assert_eq!(
            l.check("Helper", &child(2), t0),
            Ok(()),
            "second child has its own budget"
        );
    }

    /// S1: the 21st call within 1 s is refused with a retry under a
    /// second; a call 1 s after the first passes again.
    #[test]
    fn twenty_first_call_in_a_second_refused() {
        let t0 = Instant::now();
        let mut l = Limits::default();
        for i in 0..CALLS_PER_SEC {
            assert_eq!(
                l.check("H", &child(1), t0 + Duration::from_millis(i as u64 * 10)),
                Ok(())
            );
        }
        let r = l
            .check("H", &child(1), t0 + Duration::from_millis(500))
            .expect_err("21st");
        assert!((1..=500).contains(&r), "{r}");
        assert_eq!(l.check("H", &child(1), t0 + Duration::from_millis(1000)), Ok(()));
    }
}
