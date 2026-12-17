const MODIFIERS: [&str; 5] = ["cmd", "shift", "option", "ctrl", "fn"];

const NAMED: [&str; 16] = [
    "enter",
    "tab",
    "space",
    "escape",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "volumeup",
    "volumedown",
];

const PUNCTUATION: &str = ",./;'[]\\-=`";

/// Parses `cmd+shift+t` into `["cmd", "shift", "t"]`: modifiers, then exactly one main key.
pub fn parse_keys(rest: &str) -> Result<Vec<String>, String> {
    if rest.is_empty() || rest.contains(char::is_whitespace) {
        return Err("press needs one key, such as enter or cmd+t".into());
    }
    let keys: Vec<String> = rest.split('+').map(normalize).collect::<Result<_, _>>()?;
    let (main, mods) = keys.split_last().expect("split gives at least one part");
    if MODIFIERS.contains(&main.as_str()) {
        return Err("press needs a main key after the modifiers".into());
    }
    if let Some(bad) = mods.iter().find(|k| !MODIFIERS.contains(&k.as_str())) {
        return Err(format!("{bad} is not a modifier"));
    }
    let mut seen = mods.to_vec();
    seen.sort();
    seen.dedup();
    if seen.len() != mods.len() {
        return Err("a modifier is repeated".into());
    }
    Ok(keys)
}

fn normalize(key: &str) -> Result<String, String> {
    let k = key.to_ascii_lowercase();
    let k = match k.as_str() {
        "command" | "meta" | "super" => "cmd",
        "alt" | "opt" => "option",
        "control" => "ctrl",
        "return" => "enter",
        "esc" => "escape",
        "page_up" => "pageup",
        "page_down" => "pagedown",
        "arrowup" => "up",
        "arrowdown" => "down",
        "arrowleft" => "left",
        "arrowright" => "right",
        other => other,
    };
    let single =
        k.len() == 1 && (k.chars().all(|c| c.is_ascii_alphanumeric()) || PUNCTUATION.contains(k));
    let function = k
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=20).contains(&n));
    if single || function || MODIFIERS.contains(&k) || NAMED.contains(&k) {
        Ok(k.to_string())
    } else {
        Err(format!("unknown key {key:?}"))
    }
}
