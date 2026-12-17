use pebble_core::queue::{Step, StepKind, plan};

fn steps(request: &str) -> Vec<(StepKind, String)> {
    plan(request)
        .into_iter()
        .map(|Step { kind, text }| (kind, text))
        .collect()
}

use StepKind::{Act, Open};

#[test]
fn an_open_part_becomes_its_own_step() {
    assert_eq!(
        steps("open YouTube in Firefox and play lofi"),
        [
            (Open, "open YouTube in Firefox".into()),
            (Act, "play lofi".into())
        ]
    );
    assert_eq!(
        steps("Switch to kitty, then run make dev"),
        [
            (Open, "Switch to kitty".into()),
            (Act, "run make dev".into())
        ]
    );
}

#[test]
fn other_parts_stay_together() {
    assert_eq!(
        steps("copy and paste the file"),
        [(Act, "copy and paste the file".into())]
    );
    assert_eq!(steps("pause the music"), [(Act, "pause the music".into())]);
}

#[test]
fn a_short_part_after_an_open_is_opened_too() {
    assert_eq!(
        steps("Open YouTube and Firefox."),
        [(Open, "Open YouTube and Firefox.".into())]
    );
}

#[test]
fn several_steps_keep_their_order() {
    assert_eq!(
        steps("open Notes; write a shopping list and then open Safari"),
        [
            (Open, "open Notes".into()),
            (Act, "write a shopping list".into()),
            (Open, "open Safari".into())
        ]
    );
}

#[test]
fn an_empty_request_is_one_step() {
    assert_eq!(steps("  "), [(Act, String::new())]);
}
