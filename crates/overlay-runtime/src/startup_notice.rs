use std::time::{Duration, Instant};

const STARTUP_NOTICE_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub(crate) struct StartupNotice {
    pub(crate) shown: bool,
    ready_since: Option<Instant>,
}

impl StartupNotice {
    pub(crate) fn is_due(&mut self, headset_ready: bool, now: Instant) -> bool {
        if headset_ready {
            self.ready_since.get_or_insert(now);
        }
        self.ready_since
            .is_some_and(|since| now.saturating_duration_since(since) >= STARTUP_NOTICE_DELAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_due_five_seconds_after_the_headset_is_first_worn() {
        let mut notice = StartupNotice::default();
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);

        assert!(!notice.is_due(false, at(0)));
        assert!(!notice.is_due(true, at(60)));
        assert!(!notice.is_due(false, at(64)));
        assert!(notice.is_due(false, at(65)));
    }
}
