use crate::policy::{Direction, QuotaAction, QuotaRule};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuotaDecision {
    WithinQuota,
    WarningThreshold,
    ApplyAction(QuotaAction),
}

#[derive(Clone, Debug, Default)]
pub struct QuotaTracker {
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
}

impl QuotaTracker {
    pub fn record(&mut self, direction: Direction, bytes: u64) {
        match direction {
            Direction::Download => {
                self.downloaded_bytes = self.downloaded_bytes.saturating_add(bytes)
            }
            Direction::Upload => self.uploaded_bytes = self.uploaded_bytes.saturating_add(bytes),
        }
    }

    pub fn counted_bytes(&self, rule: &QuotaRule) -> u64 {
        let mut total = 0_u64;
        if rule.count_download {
            total = total.saturating_add(self.downloaded_bytes);
        }
        if rule.count_upload {
            total = total.saturating_add(self.uploaded_bytes);
        }
        total
    }

    pub fn decision(&self, rule: &QuotaRule) -> QuotaDecision {
        let used = self.counted_bytes(rule);
        if used >= rule.limit_bytes {
            QuotaDecision::ApplyAction(rule.action)
        } else if used >= rule.limit_bytes.saturating_mul(4) / 5 {
            QuotaDecision::WarningThreshold
        } else {
            QuotaDecision::WithinQuota
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::QuotaPeriod;

    fn rule() -> QuotaRule {
        QuotaRule {
            limit_bytes: 1_000,
            period: QuotaPeriod::Day,
            count_download: true,
            count_upload: false,
            action: QuotaAction::Block,
        }
    }

    #[test]
    fn quota_counts_only_selected_directions() {
        let mut tracker = QuotaTracker::default();
        tracker.record(Direction::Download, 700);
        tracker.record(Direction::Upload, 900);
        assert_eq!(tracker.decision(&rule()), QuotaDecision::WithinQuota);
        tracker.record(Direction::Download, 100);
        assert_eq!(tracker.decision(&rule()), QuotaDecision::WarningThreshold);
        tracker.record(Direction::Download, 200);
        assert_eq!(
            tracker.decision(&rule()),
            QuotaDecision::ApplyAction(QuotaAction::Block)
        );
    }
}
