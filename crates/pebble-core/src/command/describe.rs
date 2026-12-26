use super::{Command, Direction};

/// What a command does, in words, for the debug trail and the trace.
pub fn describe(cmd: &Command) -> String {
    match cmd {
        Command::Click { x, y } => format!("click at screenshot pixel ({x}, {y})"),
        Command::Drag { x1, y1, x2, y2 } => format!("drag from ({x1}, {y1}) to ({x2}, {y2})"),
        Command::Type { text } => format!("type {} characters: {text:?}", text.chars().count()),
        Command::Press { keys } => format!("press {}", keys.join("+")),
        Command::PressElement { n } => format!("press element #{n}"),
        Command::TypeElement { n, text } => format!(
            "type {} characters into element #{n}: {text:?}",
            text.chars().count()
        ),
        Command::Scroll { direction, amount } => {
            let dir = match direction {
                Direction::Up => "up",
                Direction::Down => "down",
                Direction::Left => "left",
                Direction::Right => "right",
            };
            format!("scroll {dir} {amount} lines")
        }
        Command::OpenApp { name } => format!("open or switch to the app {name:?}"),
        Command::OpenUrl { url } => format!("open {url} in a new tab"),
        Command::SwitchTab { name, url } => {
            format!("switch to the open tab named {name:?}, or open {url}")
        }
        Command::Wait { ms } => format!("wait {ms} ms"),
        Command::ClickLabel { label } => format!("click the element labelled {label:?}"),
        Command::Menu { item } => format!("choose the menu item {item:?}"),
        Command::Media { key } => format!("press the media key {}", key.name()),
        Command::Done => "finish the run".into(),
    }
}
