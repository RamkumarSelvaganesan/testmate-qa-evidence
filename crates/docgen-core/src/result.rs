//! Overall result rule (PRD M6, AC-M06.2).

use crate::model::{OverallResult, StepStatus};

/// Any Fail → Failed; else any Blocked → Blocked; else any Not run →
/// Incomplete; else no Pass (all Skipped, or 0 steps) → Incomplete; else Passed.
pub fn overall_result<I>(statuses: I) -> OverallResult
where
    I: IntoIterator<Item = StepStatus>,
{
    let (mut fail, mut blocked, mut not_run, mut pass) = (false, false, false, false);
    for s in statuses {
        match s {
            StepStatus::Fail => fail = true,
            StepStatus::Blocked => blocked = true,
            StepStatus::NotRun => not_run = true,
            StepStatus::Pass => pass = true,
            StepStatus::Skipped => {}
        }
    }
    if fail {
        OverallResult::Failed
    } else if blocked {
        OverallResult::Blocked
    } else if not_run || !pass {
        OverallResult::Incomplete
    } else {
        OverallResult::Passed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use StepStatus::*;

    fn reference(v: &[StepStatus]) -> OverallResult {
        if v.contains(&Fail) {
            OverallResult::Failed
        } else if v.contains(&Blocked) {
            OverallResult::Blocked
        } else if v.contains(&NotRun) || !v.contains(&Pass) {
            OverallResult::Incomplete
        } else {
            OverallResult::Passed
        }
    }

    #[test]
    fn all_5_pow_5_combinations() {
        let mut count = 0;
        for n in 0..5usize.pow(5) {
            let v: Vec<StepStatus> = (0..5).map(|i| StepStatus::ALL[(n / 5usize.pow(i)) % 5]).collect();
            assert_eq!(overall_result(v.iter().copied()), reference(&v), "{v:?}");
            count += 1;
        }
        assert_eq!(count, 3125);
    }

    #[test]
    fn empty_and_all_skipped_are_incomplete() {
        assert_eq!(overall_result([]), OverallResult::Incomplete);
        assert_eq!(overall_result([Skipped, Skipped]), OverallResult::Incomplete);
    }

    #[test]
    fn pass_with_skips_is_passed() {
        assert_eq!(overall_result([Pass, Skipped]), OverallResult::Passed);
    }
}
