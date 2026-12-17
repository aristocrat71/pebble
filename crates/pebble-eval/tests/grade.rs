use pebble_core::command::parse;
use pebble_core::observe::Element;
use pebble_eval::{Case, Expect};

fn case(expect: Vec<Expect>) -> Case {
    let tab = Element {
        role: "AXRadioButton".into(),
        label: "YouTube".into(),
        value: None,
        x: 100.0,
        y: 50.0,
        w: 100.0,
        h: 50.0,
        secure: false,
        selected: false,
        focused: false,
    };
    Case {
        id: "t".into(),
        request: "open youtube".into(),
        history: "none yet".into(),
        app: "Firefox".into(),
        screen: (1000.0, 500.0),
        elements: vec![tab],
        expect,
        note: String::new(),
    }
}

fn passes(c: &Case, reply: &str) -> bool {
    c.passes(parse(reply).commands.first().map(|(_, cmd)| cmd))
}

#[test]
fn an_element_passes_by_number_or_by_a_click_in_its_box() {
    let c = case(vec![Expect::Element { n: 1 }]);
    assert!(passes(&c, "press #1"));
    assert!(passes(&c, "click 150 150"));
    assert!(!passes(&c, "click 150 300"));
    assert!(!passes(&c, "press #2"));
}

#[test]
fn an_area_passes_by_click_or_by_an_element_centered_in_it() {
    let c = case(vec![Expect::Area {
        x0: 100,
        y0: 100,
        x1: 200,
        y1: 200,
    }]);
    assert!(passes(&c, "click 120 180"));
    assert!(passes(&c, "press #1"));
    assert!(!passes(&c, "click 300 180"));
}

#[test]
fn only_the_first_command_counts_and_any_expectation_passes() {
    let c = case(vec![
        Expect::OpenUrl {
            host: "youtube.com".into(),
        },
        Expect::Element { n: 1 },
    ]);
    assert!(passes(&c, "Sure.\nopen url https://www.youtube.com\ndone"));
    assert!(passes(&c, "press #1"));
    assert!(!passes(
        &c,
        "open app YouTube\nopen url https://youtube.com"
    ));
    assert!(!passes(&c, "open url https://notyoutube.com"));
    assert!(!passes(&c, ""));
}

#[test]
fn keys_typing_apps_and_done() {
    let c = case(vec![
        Expect::Keys {
            keys: "cmd+w".into(),
        },
        Expect::Typed {
            contains: "lofi".into(),
        },
        Expect::OpenApp {
            name: "Notes".into(),
        },
        Expect::Done,
    ]);
    for good in [
        "press cmd+w",
        "type \"LoFi beats\"",
        "type #1 \"lofi\"",
        "open app notes",
        "done",
    ] {
        assert!(passes(&c, good), "{good}");
    }
    assert!(!passes(&c, "press cmd+t"));
}

#[test]
fn a_drag_passes_when_both_ends_are_in_the_area() {
    let area = Expect::Drag {
        x0: 100,
        y0: 100,
        x1: 500,
        y1: 400,
    };
    let c = case(vec![area]);
    assert!(passes(&c, "drag 120 110 480 390"));
    assert!(!passes(&c, "drag 120 110 600 390"));
    assert!(!passes(&c, "drag 120 110 120 110"));
    assert!(!passes(&c, "click 200 200"));
}

#[test]
fn the_check_runs_only_after_a_turn_where_something_ran() {
    use pebble_eval::last_turn_ran;
    assert!(!last_turn_ran("none yet"));
    assert!(last_turn_ran("turn 1: press #1 -> ok"));
    assert!(!last_turn_ran(
        "turn 1: open app Firefox -> ok\nturn 2: open app YouTube -> failed: no app"
    ));
    assert!(last_turn_ran(
        "turn 2: press #3 -> failed: gone\nturn 2: press enter -> ok"
    ));
}
