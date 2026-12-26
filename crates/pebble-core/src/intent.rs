//! Turns a request into commands by its words alone, with no model and no screenshot.
//! Apps and menu items come from the Mac at the time of the request, not from a list here.

use std::collections::BTreeMap;

use crate::command::{Command, Direction, MediaKey, closest_app, distance, parse_keys, site_name};
use crate::observe::{Element, Tab, is_text_box};

/// What the Mac offers right now: installed apps and the front app's menu item titles,
/// and the user's own names, such as "music" for "youtube music".
pub struct Known<'a> {
    pub apps: &'a [String],
    pub menu: &'a [String],
    pub aliases: &'a BTreeMap<String, String>,
}

const LEAD: [&str; 7] = ["please", "pebble", "hey", "can", "could", "you", "just"];
/// Words that add nothing to which menu item or media key is meant.
const FILLER: [&str; 9] = [
    "the", "this", "a", "an", "my", "it", "current", "page", "go",
];
/// Also ignored after a media word, as in "pause the music". Menu titles keep them:
/// "YouTube Music" must not shrink to "YouTube".
const MEDIA_WORDS: [&str; 4] = ["music", "song", "track", "video"];
const OPEN: [&str; 5] = ["open", "launch", "start", "switch to", "go to"];
const ORDINALS: [&str; 9] = [
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
];
/// Said after "click" to name the kind of element, not its label: "click the search bar".
const ROLE_WORDS: [&str; 6] = ["button", "link", "box", "bar", "field", "icon"];
/// "scroll down" alone is this level of 1 to 10.
const SCROLL_LEVEL: u32 = 3;
const LINES_PER_LEVEL: u32 = 4;
/// A menu item may have this many words that the request did not say.
const MAX_EXTRA_WORDS: usize = 2;

/// The commands for `request` in order, or the first part that matched nothing.
pub fn understand(request: &str, known: &Known) -> Result<Vec<Command>, String> {
    let mut out: Vec<Command> = Vec::new();
    let joined = request
        .replace(", then ", " then ")
        .replace(" and then ", " then ");
    for part in joined.split([';', '\n']).flat_map(|p| p.split(" then ")) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(cmds) = one(part, known) {
            out.extend(cmds);
            continue;
        }
        // After "open firefox", the menus are Firefox's, which can only be read once it is open.
        let opened = |c: &Command| {
            matches!(
                c,
                Command::OpenApp { .. } | Command::OpenUrl { .. } | Command::SwitchTab { .. }
            )
        };
        if out.iter().any(opened) {
            out.push(Command::Menu {
                item: part.to_string(),
            });
            continue;
        }
        // "pause and mute": split at "and" only when the whole part matched nothing.
        let pieces: Vec<&str> = part.split(" and ").map(str::trim).collect();
        if pieces.len() < 2 {
            return Err(part.to_string());
        }
        for piece in pieces {
            out.extend(one(piece, known).ok_or_else(|| piece.to_string())?);
        }
    }
    match out.is_empty() {
        true => Err(request.trim().to_string()),
        false => Ok(out),
    }
}

fn one(part: &str, known: &Known) -> Option<Vec<Command>> {
    let mut text = part.trim().trim_end_matches(['.', '!', '?', ',']).trim();
    while let Some((first, rest)) = text.split_once(' ') {
        let first = first.to_lowercase();
        if !LEAD.contains(&first.trim_end_matches(',')) {
            break;
        }
        text = rest.trim();
    }
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let (&first, rest) = words.split_first()?;
    if let Some(t) = typed(text, first) {
        return Some(vec![t]);
    }
    if first == "click" && !rest.is_empty() {
        return click(text.split_once(' ')?.1, known);
    }
    if first == "define" && !rest.is_empty() {
        let query: Vec<String> = text.split_whitespace().map(encode).collect();
        let url = format!("https://www.google.com/search?q={}", query.join("+"));
        return Some(vec![Command::OpenUrl { url }]);
    }
    if let Some(way) = page_turn(&words) {
        let item = menu(&[way], known.menu).map(|item| vec![Command::Menu { item }]);
        return item.or_else(|| back_forward(&[way]));
    }
    if matches!(first, "press" | "hit") {
        let keys = parse_keys(&rest.join("+")).ok()?;
        return Some(vec![Command::Press { keys }]);
    }
    tab(&words)
        .or_else(|| media(&words))
        .or_else(|| scroll(first, rest))
        .or_else(|| open(text, &lower, known))
        .or_else(|| menu(&words, known.menu).map(|item| vec![Command::Menu { item }]))
        .or_else(|| back_forward(&words))
}

/// The label runs to the end, so "click search and type lofi" is split here: at an
/// "and" whose second half is a command of its own.
fn click(said: &str, known: &Known) -> Option<Vec<Command>> {
    if let Some((label, after)) = said.split_once(" and ")
        && let Some(more) = one(after, known)
    {
        let mut out = click(label, known)?;
        out.extend(more);
        return Some(out);
    }
    let words: Vec<&str> = said
        .split_whitespace()
        .filter(|w| !matches!(w.to_lowercase().as_str(), "on" | "the"))
        .collect();
    let label = match words.split_last() {
        Some((last, rest))
            if !rest.is_empty() && ROLE_WORDS.contains(&last.to_lowercase().as_str()) =>
        {
            rest.join(" ")
        }
        _ => words.join(" "),
    };
    (!label.is_empty()).then(|| vec![Command::ClickLabel { label }])
}

/// The element `label` names, as an index into `elements`: an exact label first, then
/// the label with every word said, allowing misheard letters, the fewest wrong letters
/// and then the fewest other words. A text box wins a tie with a button, as
/// "click search" means the search field; then the first in reading order.
pub fn element_named(label: &str, elements: &[Element]) -> Option<usize> {
    elements
        .iter()
        .enumerate()
        .filter_map(|(i, e)| fit(label, &e.label).map(|f| (f, !is_text_box(e), i)))
        .min()
        .map(|(.., i)| i)
}

/// How well `label` names `title`, lower is better: not exact, then wrong letters,
/// then words the title has that were not said. None if a said word is missing.
fn fit(label: &str, title: &str) -> Option<(bool, usize, usize)> {
    let bare = |t: &str| t.trim_end_matches(['…', '.']).trim().to_lowercase();
    let lower = label.to_lowercase();
    let said = content(lower.split_whitespace());
    if said.is_empty() {
        return None;
    }
    let lower = title.to_lowercase();
    let has = content(lower.split(|c: char| !c.is_alphanumeric()));
    let extra = has.len().saturating_sub(said.len());
    if bare(title) == bare(label) {
        return Some((false, 0, extra));
    }
    let wrong: Option<usize> = said
        .iter()
        .map(|w| {
            has.iter()
                .map(|h| distance(w, h))
                .min()
                .filter(|d| *d <= typos(w))
        })
        .sum();
    wrong.map(|wrong| (true, wrong, extra))
}

/// The open tabs whose title and address together have every word of `name`, allowing
/// a misheard letter, as indexes into `tabs` in tab strip order. Many pages leave the
/// site's name out of the title, so "github" must find github.com in the address.
pub fn tabs_named(name: &str, tabs: &[Tab]) -> Vec<usize> {
    (0..tabs.len())
        .filter(|&i| fit(name, &format!("{} {}", tabs[i].title, tabs[i].url)).is_some())
        .collect()
}

const NUMBERS: [&str; 9] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];

/// Which of a shown list the user picked, as an index into `titles`: a number such as
/// "2", "two", "second" or "the last one", or else words of one title, such as "music".
pub fn pick(said: &str, titles: &[String]) -> Option<usize> {
    let lower = said.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let n = titles.len();
    // "the second one": an ordinal or a digit wins over the "one" after it.
    let number = words
        .iter()
        .find_map(|w| match ORDINALS.iter().position(|o| o == w) {
            Some(i) => Some(i + 1),
            None if *w == "last" => Some(n),
            None => w.trim_end_matches(char::is_alphabetic).parse().ok(),
        })
        .or_else(|| {
            words
                .iter()
                .find_map(|w| NUMBERS.iter().position(|o| o == w))
                .map(|i| i + 1)
        });
    if let Some(k) = number {
        return (1..=n).contains(&k).then(|| k - 1);
    }
    let name: Vec<&str> = words
        .into_iter()
        .filter(|w| !matches!(*w, "tab" | "number" | "option" | "pick" | "choose"))
        .collect();
    let name = name.join(" ");
    (0..n)
        .filter_map(|i| fit(&name, &titles[i]).map(|f| (f, i)))
        .min()
        .map(|(_, i)| i)
}

/// Wrong letters a said word may have and still match: none for short words such as
/// "on", and one for the rest, since two turn "unsubscribe" into "subscribe".
fn typos(word: &str) -> usize {
    usize::from(word.chars().count() > 2)
}

/// "next page" is forward and "previous page" is back, as in a browser.
fn page_turn(words: &[&str]) -> Option<&'static str> {
    let said: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !matches!(*w, "go" | "to" | "the"))
        .collect();
    match said.as_slice() {
        ["next", "page"] => Some("forward"),
        ["previous" | "prev" | "last", "page"] => Some("back"),
        _ => None,
    }
}

/// Letters and digits stay, anything else is percent-encoded for a URL query.
fn encode(word: &str) -> String {
    word.bytes()
        .map(|b| match b.is_ascii_alphanumeric() {
            true => (b as char).to_string(),
            false => format!("%{b:02X}"),
        })
        .collect()
}

/// Back and forward without a menu item: the standard Mac keys.
fn back_forward(words: &[&str]) -> Option<Vec<Command>> {
    match content(words.iter().copied()).as_slice() {
        [w] if w == "back" => Some(vec![press("cmd+[")]),
        [w] if w == "forward" => Some(vec![press("cmd+]")]),
        _ => None,
    }
}

fn typed(text: &str, first: &str) -> Option<Command> {
    if !matches!(first, "type" | "write" | "dictate") {
        return None;
    }
    let rest = text.split_once(' ')?.1.trim();
    let rest = rest.strip_prefix("out ").unwrap_or(rest);
    let quotes = ['"', '\'', '“', '”', '‘', '’'];
    let content = rest.trim_matches(quotes).trim();
    (!content.is_empty()).then(|| Command::Type {
        text: content.to_string(),
    })
}

fn press(keys: &str) -> Command {
    Command::Press {
        keys: keys.split('+').map(String::from).collect(),
    }
}

fn tab(words: &[&str]) -> Option<Vec<Command>> {
    if !words.contains(&"tab") {
        return None;
    }
    if words.contains(&"next") {
        return Some(vec![press("ctrl+tab")]);
    }
    if words.contains(&"previous") {
        return Some(vec![press("ctrl+shift+tab")]);
    }
    // "1st", "3rd": the number without its ending.
    let number = |w: &str| {
        let digits = w.trim_end_matches(char::is_alphabetic);
        digits.parse::<usize>().ok().filter(|n| (1..=9).contains(n))
    };
    let n = words
        .iter()
        .find_map(|w| match ORDINALS.iter().position(|o| o == w) {
            Some(i) => Some(i + 1),
            None if *w == "last" => Some(9),
            None => number(w),
        })?;
    Some(vec![press(&format!("cmd+{n}"))])
}

fn media(words: &[&str]) -> Option<Vec<Command>> {
    let (first, rest) = words.split_first()?;
    let bare = rest
        .iter()
        .all(|w| *w != "page" && (FILLER.contains(w) || MEDIA_WORDS.contains(w)));
    let key = match (*first, rest) {
        ("pause" | "play" | "resume" | "unpause" | "stop", _) if bare => MediaKey::PlayPause,
        ("next" | "skip", _) if bare => MediaKey::Next,
        ("previous" | "prev", _) if bare => MediaKey::Previous,
        ("mute" | "unmute", _) if bare => MediaKey::Mute,
        ("volume" | "turn", ["up"] | ["it", "up"]) | ("louder", []) => MediaKey::VolumeUp,
        ("volume" | "turn", ["down"] | ["it", "down"]) | ("quieter" | "softer", []) => {
            MediaKey::VolumeDown
        }
        _ => return None,
    };
    let times = match key {
        MediaKey::VolumeUp | MediaKey::VolumeDown => 2,
        _ => 1,
    };
    Some(vec![Command::Media { key }; times])
}

fn scroll(first: &str, rest: &[&str]) -> Option<Vec<Command>> {
    if first != "scroll" {
        return None;
    }
    let (direction, rest) = match rest.split_first() {
        Some((&"up", rest)) => (Direction::Up, rest),
        Some((&"down", rest)) => (Direction::Down, rest),
        Some((&"left", rest)) => (Direction::Left, rest),
        Some((&"right", rest)) => (Direction::Right, rest),
        // "scroll five": no direction is down.
        _ => (Direction::Down, rest),
    };
    if rest.len() > 1 {
        return None;
    }
    // A level from 1, a light scroll, to 10; speech may write "five" for 5.
    let level = match rest.first() {
        None => SCROLL_LEVEL,
        Some(n) => level_of(n)?,
    };
    Some(vec![Command::Scroll {
        direction,
        amount: level.clamp(1, 10) * LINES_PER_LEVEL,
    }])
}

fn level_of(n: &str) -> Option<u32> {
    n.parse::<u32>()
        .ok()
        .or_else(|| NUMBERS.iter().position(|w| *w == n).map(|i| i as u32 + 1))
        .or_else(|| (n == "ten").then_some(10))
}

/// An installed app first, then a menu item, then a website: "open youtube" is youtube.com.
/// "open" always opens a new tab; "switch to" and "go to" look for an open one first.
fn open(text: &str, lower: &str, known: &Known) -> Option<Vec<Command>> {
    let verb = OPEN.iter().find(|v| lower.starts_with(&format!("{v} ")))?;
    let target = text.get(verb.len()..)?.trim();
    let target = target.strip_prefix("the ").unwrap_or(target);
    let target = target.strip_suffix(" app").unwrap_or(target).trim();
    // Only a whole name is swapped, so "pause the music" keeps its "music".
    let target = known
        .aliases
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(target))
        .map_or(target, |(_, means)| means.as_str());
    // Speech writes "youtube.com" as "youtube dot com".
    let target = &target.replace(" dot ", ".");
    let switching = matches!(*verb, "switch to" | "go to");
    if let Some(app) = closest_app(target, known.apps) {
        let name = app.to_string();
        return Some(vec![Command::OpenApp { name }]);
    }
    let words: Vec<String> = target
        .to_lowercase()
        .split_whitespace()
        .map(String::from)
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // Exact only: menus also list history and window titles, such as "YouTube Music".
    // A switch skips menus: choosing a History item loads it over the current tab.
    if !switching && let Some(item) = closest_item(&words, known.menu, 0) {
        return Some(vec![Command::Menu { item }]);
    }
    let site = target.to_lowercase();
    let address = site.contains('.') && !site.contains(' ');
    let url = match () {
        _ if address => format!("https://{site}"),
        _ if !site.is_empty() && site.chars().all(char::is_alphanumeric) => {
            format!("https://www.{site}.com")
        }
        // "youtube music" names tabs well but has no address, so it is searched.
        _ if !site.trim().is_empty() => {
            let query: Vec<String> = site.split_whitespace().map(encode).collect();
            format!("https://www.google.com/search?q={}", query.join("+"))
        }
        _ => return None,
    };
    let name = match address {
        true => site_name(&url),
        false => site.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    match switching {
        true => Some(vec![Command::SwitchTab { name, url }]),
        false => Some(vec![Command::OpenUrl { url }]),
    }
}

/// The menu item that `item` names: its exact title, or the closest by `menu`.
pub fn menu_title(item: &str, titles: &[String]) -> Option<String> {
    let bare = |t: &str| t.trim_end_matches(['…', '.']).trim().to_lowercase();
    if let Some(t) = titles.iter().find(|t| bare(t) == bare(item)) {
        return Some(t.clone());
    }
    let lower = item.to_lowercase();
    menu(&lower.split_whitespace().collect::<Vec<_>>(), titles)
}

/// The menu item that has every word of the request and the fewest others.
pub fn menu(words: &[&str], items: &[String]) -> Option<String> {
    closest_item(words, items, MAX_EXTRA_WORDS)
}

fn closest_item(words: &[&str], items: &[String], max_extra: usize) -> Option<String> {
    let said = content(words.iter().copied());
    if said.is_empty() {
        return None;
    }
    items
        .iter()
        .filter_map(|item| {
            let lower = item.to_lowercase();
            let has = content(lower.split(|c: char| !c.is_alphanumeric()));
            let all = said.iter().all(|w| has.contains(w));
            let extra = has.len().saturating_sub(said.len());
            let same_start = has.first() == said.first();
            (all && extra <= max_extra).then_some((extra, !same_start, item))
        })
        .min_by_key(|(extra, other_start, _)| (*extra, *other_start))
        .map(|(_, _, item)| item.clone())
}

/// Lowercase words without filler, with a plural "s" dropped so "bookmarks" finds "bookmark".
fn content<'a>(words: impl Iterator<Item = &'a str>) -> Vec<String> {
    words
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        .map(
            |w| match w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
                true => w[..w.len() - 1].to_string(),
                false => w.to_string(),
            },
        )
        .collect()
}
