use pebble_core::agent::{History, MAX_TURNS, Repeats, Turns, turn_prompt};
use pebble_core::command::{Command, Direction};
use pebble_core::trace::Event;

fn result(command: &str, error: Option<&str>) -> Event {
    Event::ExecutionResult {
        command: command.into(),
        ok: error.is_none(),
        error: error.map(Into::into),
    }
}

#[test]
fn history_keeps_results_and_parse_errors_only() {
    let mut h = History::default();
    assert_eq!(h.text(), "none yet");
    h.record(1, &result("press #3", None));
    h.record(
        1,
        &Event::LimitReached {
            limit: "steps".into(),
        },
    );
    h.record(2, &result("press #9", Some("there is no element #9")));
    h.record(
        2,
        &Event::ParseError {
            line: "tap 3".into(),
            reason: "unknown command".into(),
        },
    );
    h.record(2, &Event::BatchCut { dropped: 2 });
    assert_eq!(
        h.text(),
        "turn 1: press #3 -> ok\nturn 2: press #9 -> failed: there is no element #9\nturn 2: tap 3 -> not a command: unknown command\nturn 2: the screen changed, so the next 2 commands did not run"
    );
}

#[test]
fn long_history_lines_are_cut() {
    let mut h = History::default();
    h.record(1, &result(&format!("type \"{}\"", "é".repeat(300)), None));
    let line = h.text();
    assert!(line.len() <= 164 && line.ends_with('…'));
}

#[test]
fn turn_prompt_has_request_history_and_list() {
    let mut h = History::default();
    h.record(1, &result("open app Finder", None));
    let p = turn_prompt(
        "open Downloads",
        &h.text(),
        "Front app: Finder\n#1 Button \"Back\" at 10,10\n",
    );
    assert!(p.starts_with("Request: open Downloads\n\nSteps so far (ok means the command ran):\nturn 1: open app Finder -> ok\n\nFront app: Finder"));
}

#[test]
fn turns_stop_at_the_limit() {
    let mut t = Turns::default();
    let taken: Vec<u32> = std::iter::from_fn(|| t.next()).collect();
    assert_eq!(taken.len() as u32, MAX_TURNS);
    assert_eq!(taken.last(), Some(&MAX_TURNS));
}

#[test]
fn two_empty_turns_in_a_row_end_the_run() {
    let mut t = Turns::default();
    assert!(t.had_commands(false));
    assert!(t.had_commands(true));
    assert!(t.had_commands(false));
    assert!(!t.had_commands(false));
}

#[test]
fn history_names_the_element_a_command_used() {
    let pause = pebble_core::observe::Element {
        role: "AXButton".into(),
        label: "Pause".into(),
        value: None,
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
        secure: false,
        selected: false,
        focused: false,
    };
    let mut h = History::default();
    h.set_elements(vec![pause]);
    h.record(1, &result("press #1", None));
    h.record(1, &result("press #2", Some("there is no element #2")));
    h.record(1, &result("press enter", None));
    assert_eq!(
        h.text(),
        "turn 1: press #1 (Button \"Pause\") -> ok\n\
         turn 1: press #2 -> failed: there is no element #2\n\
         turn 1: press enter -> ok"
    );
}

#[test]
fn the_same_commands_twice_in_a_row_are_a_repeat() {
    let click = vec![Command::Click { x: 486, y: 179 }];
    let typed = vec![Command::Type { text: "hi".into() }];
    let mut r = Repeats::default();
    assert!(!r.again(&click));
    assert!(r.again(&click));
    assert!(!r.again(&typed));
    assert!(!r.again(&click));
    assert!(!r.again(&[]));
    assert!(!r.again(&[]));
}

#[test]
fn scrolling_and_waiting_may_repeat() {
    let scroll = vec![Command::Scroll {
        direction: Direction::Down,
        amount: 5,
    }];
    let mut r = Repeats::default();
    assert!(!r.again(&scroll));
    assert!(!r.again(&scroll));
    assert!(!r.again(&[Command::Wait { ms: 1000 }]));
    assert!(!r.again(&[Command::Wait { ms: 1000 }]));
}
