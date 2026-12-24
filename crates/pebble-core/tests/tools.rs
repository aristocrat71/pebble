use pebble_core::command::{Command, parse_tools, tool_list};

fn reply(calls: &[&str]) -> String {
    calls
        .iter()
        .map(|c| format!("<tool_call>\n{c}\n</tool_call>\n"))
        .collect()
}

#[test]
fn each_tool_call_becomes_a_command() {
    let p = parse_tools(&reply(&[
        r#"{"name":"click","arguments":{"element":"Next","x":122,"y":949}}"#,
        r#"{"name":"press_element","arguments":{"n":7}}"#,
        r#"{"name":"type_text","arguments":{"text":"hi","element":3}}"#,
        r#"{"name":"press_keys","arguments":{"keys":"cmd + t"}}"#,
        r#"{"name":"open_url","arguments":{"url":"https://www.youtube.com"}}"#,
        r#"{"name":"done","arguments":{}}"#,
    ]));
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let lines: Vec<&str> = p.commands.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(
        lines,
        [
            "click 122 949",
            "press #7",
            "type #3 \"hi\"",
            "press cmd+t",
            "open url https://www.youtube.com",
            "done"
        ]
    );
    assert_eq!(p.commands[5].1, Command::Done);
}

#[test]
fn bad_calls_are_reported() {
    let p = parse_tools(&reply(&[
        r#"{"name":"click","arguments":{"x":5}}"#,
        r#"{"name":"bash","arguments":{"command":"ls"}}"#,
        r#"{"name":"click","arguments":{"x":5,"y":5000}}"#,
    ]));
    assert!(p.commands.is_empty());
    assert_eq!(p.errors.len(), 3);
}

#[test]
fn every_declared_tool_is_understood() {
    for t in tool_list().as_array().unwrap() {
        let name = t["function"]["name"].as_str().unwrap();
        let args = r#"{"x":1,"y":1,"n":1,"text":"a","keys":"a","direction":"up","lines":1,
            "x1":1,"y1":1,"x2":2,"y2":2,"name":"Notes","url":"https://a.com","ms":1}"#;
        let p = parse_tools(&reply(&[&format!(
            r#"{{"name":"{name}","arguments":{args}}}"#
        )]));
        assert!(p.errors.is_empty(), "{name}: {:?}", p.errors);
    }
}
