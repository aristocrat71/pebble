use pebble_core::command::{Command, Direction, MAGE_SYSTEM_PROMPT, parse_mage};

fn calls(actions: &[&str]) -> String {
    let mut reply = "<think>\nThe screen shows a player.\n</think>\n\nAction: Do it.\n".to_string();
    for a in actions {
        reply += &format!(
            "\n<tool_call>\n{{\"name\": \"computer_use\", \"arguments\": {a}}}\n</tool_call>\n"
        );
    }
    reply
}

#[test]
fn tool_calls_become_pebble_commands() {
    let p = parse_mage(&calls(&[
        r#"{"action": "click", "coordinate": [512, 340]}"#,
        r#"{"action": "type", "text": "lofi \"beats\""}"#,
        r#"{"action": "keypress", "keys": ["cmd", "t"]}"#,
        r#"{"action": "scroll", "scroll_y": -999}"#,
        r#"{"action": "drag", "start": [10, 20], "end": [300, 20]}"#,
        r#"{"action": "wait", "time": 2}"#,
        r#"{"action": "terminate", "status": "success"}"#,
    ]));
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let cmds: Vec<Command> = p.commands.into_iter().map(|(_, c)| c).collect();
    assert_eq!(cmds[0], Command::Click { x: 512, y: 340 });
    assert_eq!(
        cmds[1],
        Command::Type {
            text: "lofi \"beats\"".into()
        }
    );
    assert_eq!(
        cmds[2],
        Command::Press {
            keys: vec!["cmd".into(), "t".into()]
        }
    );
    assert_eq!(
        cmds[3],
        Command::Scroll {
            direction: Direction::Down,
            amount: 25
        }
    );
    assert_eq!(
        cmds[4],
        Command::Drag {
            x1: 10,
            y1: 20,
            x2: 300,
            y2: 20
        }
    );
    assert_eq!(cmds[5], Command::Wait { ms: 2000 });
    assert_eq!(cmds[6], Command::Done);
}

#[test]
fn what_pebble_cannot_do_is_reported_not_run() {
    let mut reply = calls(&[
        r#"{"action": "click", "coordinate": [5, 5], "button": "right"}"#,
        r#"{"action": "double_click", "coordinate": [5, 5]}"#,
        r#"{"action": "click", "coordinate": [1200, 5]}"#,
        r#"{"action": "keypress", "keys": ["hyper"]}"#,
    ]);
    reply += "<tool_call>\n{\"name\": \"bash\", \"arguments\": {\"command\": \"rm -rf ~\"}}\n</tool_call>\n";
    reply += "<tool_call>\nnot json\n</tool_call>\n";
    let p = parse_mage(&reply);
    assert!(p.commands.is_empty());
    assert_eq!(p.errors.len(), 6);
    assert!(p.errors[4].1.contains("shell"));
}

#[test]
fn a_reply_without_tool_calls_has_no_commands() {
    let p = parse_mage("Action: Look around.");
    assert!(p.commands.is_empty() && p.errors.is_empty());
}

#[test]
fn the_prompt_offers_no_shell() {
    assert!(MAGE_SYSTEM_PROMPT.contains("computer_use"));
    assert!(!MAGE_SYSTEM_PROMPT.contains("bash"));
}
