use serde::Serialize;

/// The one value the core publishes. The frontend only draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Idle,
    Listening,
    Working,
    Asking,
    Done,
}

impl State {
    /// The state after a `\` press. Pressing it while Pebble works changes nothing:
    /// the stop key, not `\`, ends a run.
    pub fn on_listen_key(self) -> State {
        match self {
            State::Idle | State::Done => State::Listening,
            // The second press ends the recording, and the transcript starts a run.
            State::Listening => State::Working,
            busy => busy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::State::*;

    #[test]
    fn listen_key_starts_and_ends_listening() {
        assert_eq!(Idle.on_listen_key(), Listening);
        assert_eq!(Listening.on_listen_key(), Working);
        assert_eq!(Done.on_listen_key(), Listening);
    }

    #[test]
    fn listen_key_does_not_interrupt_a_run() {
        assert_eq!(Working.on_listen_key(), Working);
        assert_eq!(Asking.on_listen_key(), Asking);
    }
}
