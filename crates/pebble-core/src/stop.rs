use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(1);

/// Detects the stop key: Esc pressed twice within one second.
#[derive(Debug, Default)]
pub struct StopKey {
    last: Option<Instant>,
}

impl StopKey {
    /// Records one Esc press. True when it is the second press within the window.
    pub fn press(&mut self, now: Instant) -> bool {
        let hit = self
            .last
            .is_some_and(|t| now.saturating_duration_since(t) <= WINDOW);
        self.last = if hit { None } else { Some(now) };
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_presses_within_a_second_stop() {
        let t = Instant::now();
        let mut key = StopKey::default();
        assert!(!key.press(t));
        assert!(key.press(t + Duration::from_millis(900)));
    }

    #[test]
    fn slow_presses_and_a_third_press_do_not_stop() {
        let t = Instant::now();
        let mut key = StopKey::default();
        assert!(!key.press(t));
        assert!(!key.press(t + Duration::from_millis(1500)));
        assert!(key.press(t + Duration::from_millis(1700)));
        assert!(!key.press(t + Duration::from_millis(1800)));
    }
}
