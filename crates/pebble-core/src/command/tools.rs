//! Pebble's commands as declared tools, for models trained on function calling
//! (such as Holo3.1). Each tool call becomes one Pebble command line.

use serde_json::{Value, json};

use super::{MAX_BATCH, Parsed, parse_line};

/// The command list moves into the tool declarations; the rules stay here.
pub const TOOLS_SYSTEM_PROMPT: &str =
    "You are Pebble. You control the user's Mac to do what they ask.
Look at the screenshot and the element list, then call tools for the next steps, at most 10.
Positions run from 0 to 1000 across the screenshot, from the top-left corner.
If a menu shortcut does what the request asks, call press_keys with its keys.
Otherwise prefer press_element and the element parameter of type_text when the element is in the list.
Before type_text without an element, click the text box.
Websites such as YouTube or Gmail are not apps: open them with open_url.
If a step failed, do not repeat it: try a different tool.
After the tools run, you get a new screenshot and the steps so far.
When the screen shows the request is complete, call done alone.";

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({"type": "function", "function": {"name": name, "description": description,
        "parameters": {"type": "object", "properties": props, "required": required}}})
}

/// The `tools` field of the request.
pub fn tool_list() -> Value {
    let int = |d: &str| json!({"type": "integer", "description": d});
    let text = |d: &str| json!({"type": "string", "description": d});
    json!([
        tool(
            "click",
            "Click at a position on the screenshot.",
            json!({
            "element": text("What is clicked, in a few words"),
            "x": int("0 to 1000 from the left"), "y": int("0 to 1000 from the top")}),
            &["x", "y"]
        ),
        tool(
            "press_element",
            "Press element N of the element list.",
            json!({"n": int("The element number")}),
            &["n"]
        ),
        tool(
            "type_text",
            "Type text, into element N if given, else where the cursor is.",
            json!({"text": text("The text"), "element": int("Optional element number")}),
            &["text"]
        ),
        tool(
            "press_keys",
            "Press a key or combination, such as enter or cmd+t.",
            json!({"keys": text("Keys joined with +")}),
            &["keys"]
        ),
        tool(
            "scroll",
            "Scroll by N lines.",
            json!({
            "direction": {"type": "string", "enum": ["up", "down", "left", "right"]},
            "lines": int("1 to 50")}),
            &["direction", "lines"]
        ),
        tool(
            "drag",
            "Press at x1, y1, move to x2, y2 and let go, to select text.",
            json!({
            "x1": int("start, 0 to 1000"), "y1": int("start, 0 to 1000"),
            "x2": int("end, 0 to 1000"), "y2": int("end, 0 to 1000")}),
            &["x1", "y1", "x2", "y2"]
        ),
        tool(
            "open_app",
            "Open a Mac app or bring it to the front.",
            json!({"name": text("The app name")}),
            &["name"]
        ),
        tool(
            "open_url",
            "Open a website in the browser, or switch to its open tab.",
            json!({"url": text("The address")}),
            &["url"]
        ),
        tool(
            "wait",
            "Wait, at most 10000 ms.",
            json!({"ms": int("Milliseconds")}),
            &["ms"]
        ),
        tool("done", "The request is complete.", json!({}), &[]),
    ])
}

/// Reads the `<tool_call>` blocks that the model client writes for each tool call.
pub fn parse_tools(reply: &str) -> Parsed {
    each_call(reply, to_line)
}

fn to_line(call: &Value) -> Result<String, String> {
    let a = &call["arguments"];
    let n = |k: &str| {
        a[k].as_f64()
            .map(|v| v.round() as i64)
            .ok_or(format!("{k} needs a number"))
    };
    let s = |k: &str| a[k].as_str().ok_or(format!("{k} needs text"));
    Ok(match call["name"].as_str().unwrap_or_default() {
        "click" => format!("click {} {}", n("x")?, n("y")?),
        "press_element" => format!("press #{}", n("n")?),
        "type_text" => match n("element") {
            Ok(el) => format!("type #{el} {}", a["text"]),
            Err(_) => format!("type {}", a["text"]),
        },
        "press_keys" => format!("press {}", s("keys")?.replace(' ', "")),
        "scroll" => format!("scroll {} {}", s("direction")?, n("lines")?),
        "drag" => format!("drag {} {} {} {}", n("x1")?, n("y1")?, n("x2")?, n("y2")?),
        "open_app" => format!("open app {}", s("name")?),
        "open_url" => format!("open url {}", s("url")?),
        "wait" => format!("wait {}", n("ms")?),
        "done" => "done".into(),
        other => return Err(format!("unknown tool {other:?}")),
    })
}

/// Reads every `<tool_call>` JSON block in the reply. `to_line` turns one into a Pebble line.
fn each_call(reply: &str, to_line: fn(&Value) -> Result<String, String>) -> Parsed {
    let mut out = Parsed::default();
    for call in reply.split("<tool_call>").skip(1) {
        let json = call.split("</tool_call>").next().unwrap_or_default().trim();
        let line = match serde_json::from_str::<Value>(json) {
            Ok(v) => to_line(&v),
            Err(_) => Err("the tool call is not valid JSON".into()),
        };
        let result = line.and_then(|l| match parse_line(&l) {
            Some(Ok(cmd)) => Ok((l, cmd)),
            Some(Err(e)) => Err(e),
            None => Err("not a command".into()),
        });
        match result {
            Ok(_) if out.commands.len() >= MAX_BATCH => out.dropped += 1,
            Ok(pair) => out.commands.push(pair),
            Err(reason) => out.errors.push((json.chars().take(200).collect(), reason)),
        }
    }
    out
}
