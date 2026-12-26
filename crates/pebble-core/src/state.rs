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
    /// The state after `\` turns listening on or off. A run that is working or asking
    /// keeps its state: listening goes on or off underneath it.
    pub fn on_listen_toggle(self, listening: bool) -> State {
        match (self, listening) {
            (State::Idle | State::Done, true) => State::Listening,
            (State::Listening, false) => State::Idle,
            (state, _) => state,
        }
    }

    /// The state a run ends in: back to listening while listening is on.
    pub fn after_run(listening: bool) -> State {
        match listening {
            true => State::Listening,
            false => State::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::State::{self, *};

    #[test]
    fn the_listen_key_turns_listening_on_and_off() {
        assert_eq!(Idle.on_listen_toggle(true), Listening);
        assert_eq!(Done.on_listen_toggle(true), Listening);
        assert_eq!(Listening.on_listen_toggle(false), Idle);
    }

    #[test]
    fn the_listen_key_does_not_change_a_run() {
        for listening in [true, false] {
            assert_eq!(Working.on_listen_toggle(listening), Working);
            assert_eq!(Asking.on_listen_toggle(listening), Asking);
        }
    }

    #[test]
    fn a_run_ends_in_listening_while_listening_is_on() {
        assert_eq!(State::after_run(true), Listening);
        assert_eq!(State::after_run(false), Done);
    }
}
