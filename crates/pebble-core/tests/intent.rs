use std::collections::BTreeMap;

use pebble_core::command::{Command, Direction, MediaKey};
use pebble_core::intent::{Known, element_named, pick, understand};
use pebble_core::observe::Element;

fn apps() -> Vec<String> {
    ["Firefox", "kitty", "Notes", "odyn", "Finder"]
        .map(String::from)
        .to_vec()
}

fn firefox_menu() -> Vec<String> {
    [
        "New Tab",
        "New Window",
        "Close Tab",
        "Find in Page…",
        "Find Again",
        "Downloads",
        "Back",
    ]
    .into_iter()
    .chain([
        "Manage Bookmarks",
        "Bookmark Current Tab…",
        "Enter Full Screen",
        "Copy",
    ])
    .map(String::from)
    .collect()
}

fn get(request: &str) -> Result<Vec<Command>, String> {
    let (apps, menu) = (apps(), firefox_menu());
    understand(
        request,
        &Known {
            apps: &apps,
            menu: &menu,
            aliases: &BTreeMap::new(),
        },
    )
}

fn keys(k: &str) -> Command {
    Command::Press {
        keys: k.split('+').map(String::from).collect(),
    }
}

fn media(key: MediaKey) -> Command {
    Command::Media { key }
}

fn menu(item: &str) -> Command {
    Command::Menu { item: item.into() }
}

#[test]
fn apps_open_by_a_close_name_and_other_names_as_websites() {
    let app = |n: &str| Command::OpenApp { name: n.into() };
    let url = |u: &str| Command::OpenUrl { url: u.into() };
    assert_eq!(get("open kitty"), Ok(vec![app("kitty")]));
    assert_eq!(get("Switch to Oden."), Ok(vec![app("odyn")]));
    assert_eq!(get("please open the notes app"), Ok(vec![app("Notes")]));
    assert_eq!(
        get("open YouTube"),
        Ok(vec![url("https://www.youtube.com")])
    );
    assert_eq!(
        get("open youtube music"),
        Ok(vec![url("https://www.google.com/search?q=youtube+music")])
    );
    assert_eq!(get("open github.com"), Ok(vec![url("https://github.com")]));
    assert_eq!(get("open downloads"), Ok(vec![menu("Downloads")]));
}

#[test]
fn media_words_alone_press_the_media_keys() {
    assert_eq!(get("pause"), Ok(vec![media(MediaKey::PlayPause)]));
    assert_eq!(get("Play the music"), Ok(vec![media(MediaKey::PlayPause)]));
    assert_eq!(get("next song"), Ok(vec![media(MediaKey::Next)]));
    assert_eq!(get("previous track"), Ok(vec![media(MediaKey::Previous)]));
    assert_eq!(get("mute"), Ok(vec![media(MediaKey::Mute)]));
    let up = media(MediaKey::VolumeUp);
    assert_eq!(get("volume up"), Ok(vec![up.clone(), up]));
    assert!(get("play lofi").is_err());
}

#[test]
fn tabs_by_number_or_direction() {
    assert_eq!(get("switch to the first tab"), Ok(vec![keys("cmd+1")]));
    assert_eq!(get("go to tab 3"), Ok(vec![keys("cmd+3")]));
    assert_eq!(get("2nd tab"), Ok(vec![keys("cmd+2")]));
    assert_eq!(get("next tab"), Ok(vec![keys("ctrl+tab")]));
    assert_eq!(get("last tab"), Ok(vec![keys("cmd+9")]));
}

#[test]
fn menu_items_match_by_their_words() {
    assert_eq!(get("new tab"), Ok(vec![menu("New Tab")]));
    assert_eq!(get("close this tab"), Ok(vec![menu("Close Tab")]));
    assert_eq!(
        get("bookmark this page"),
        Ok(vec![menu("Bookmark Current Tab…")])
    );
    assert_eq!(get("find"), Ok(vec![menu("Find in Page…")]));
    assert_eq!(get("full screen"), Ok(vec![menu("Enter Full Screen")]));
}

#[test]
fn typing_keys_and_scrolling() {
    let typed = |t: &str| Command::Type { text: t.into() };
    assert_eq!(get("type “hello world”"), Ok(vec![typed("hello world")]));
    assert_eq!(get("write out Nyx is live"), Ok(vec![typed("Nyx is live")]));
    assert_eq!(get("press enter"), Ok(vec![keys("enter")]));
    assert_eq!(get("hit command t"), Ok(vec![keys("cmd+t")]));
    let scroll = |direction, amount| Ok(vec![Command::Scroll { direction, amount }]);
    assert_eq!(get("scroll down"), scroll(Direction::Down, 12));
    assert_eq!(get("scroll down 1"), scroll(Direction::Down, 4));
    assert_eq!(get("scroll up 10"), scroll(Direction::Up, 40));
    assert_eq!(get("scroll up five"), scroll(Direction::Up, 20));
    assert_eq!(get("scroll down ten"), scroll(Direction::Down, 40));
    assert_eq!(get("scroll down 30"), scroll(Direction::Down, 40));
    assert_eq!(get("scroll left 2"), scroll(Direction::Left, 8));
    assert_eq!(get("Scroll five."), scroll(Direction::Down, 20));
    assert_eq!(get("scroll 7"), scroll(Direction::Down, 28));
    assert_eq!(get("scroll"), scroll(Direction::Down, 12));
    assert_eq!(get("scroll sideways"), Err("scroll sideways".into()));
}

#[test]
fn requests_chain_with_then_and_and() {
    assert_eq!(
        get("open firefox, then new tab"),
        Ok(vec![
            Command::OpenApp {
                name: "Firefox".into()
            },
            menu("New Tab")
        ])
    );
    let (apps, menu_now) = (apps(), Vec::new());
    assert_eq!(
        understand(
            "open notes then new note",
            &Known {
                apps: &apps,
                menu: &menu_now,
                aliases: &BTreeMap::new(),
            }
        ),
        Ok(vec![
            Command::OpenApp {
                name: "Notes".into()
            },
            menu("new note")
        ])
    );
    assert_eq!(
        get("pause and mute"),
        Ok(vec![media(MediaKey::PlayPause), media(MediaKey::Mute)])
    );
}

#[test]
fn anything_else_is_not_understood() {
    assert_eq!(
        get("make the master project nicer"),
        Err("make the master project nicer".into())
    );
    assert_eq!(get("pause and frobnicate"), Err("frobnicate".into()));
    assert!(get("   ").is_err());
}

#[test]
fn a_menu_item_is_found_by_title_or_by_its_words() {
    use pebble_core::intent::menu_title;
    let items = firefox_menu();
    assert_eq!(
        menu_title("Find in Page", &items).as_deref(),
        Some("Find in Page…")
    );
    assert_eq!(
        menu_title("close tab", &items).as_deref(),
        Some("Close Tab")
    );
    assert_eq!(menu_title("print", &items), None);
}

#[test]
fn back_uses_the_menu_item_or_else_the_mac_keys() {
    assert_eq!(get("go back"), Ok(vec![menu("Back")]));
    let (apps, none) = (apps(), Vec::new());
    let known = Known {
        apps: &apps,
        menu: &none,
        aliases: &BTreeMap::new(),
    };
    assert_eq!(understand("back", &known), Ok(vec![keys("cmd+[")]));
    assert_eq!(understand("go forward", &known), Ok(vec![keys("cmd+]")]));
}

#[test]
fn define_searches_google_for_the_meaning() {
    let url = |u: &str| Ok(vec![Command::OpenUrl { url: u.into() }]);
    assert_eq!(
        get("define bitter"),
        url("https://www.google.com/search?q=define+bitter")
    );
    assert_eq!(
        get("define salt and pepper"),
        url("https://www.google.com/search?q=define+salt+and+pepper")
    );
    assert_eq!(
        get("define C++"),
        url("https://www.google.com/search?q=define+C%2B%2B")
    );
}

#[test]
fn next_and_previous_page_go_forward_and_back() {
    assert_eq!(get("previous page"), Ok(vec![menu("Back")]));
    assert_eq!(get("go to the previous page"), Ok(vec![menu("Back")]));
    let (apps, menu) = (apps(), vec![]);
    let known = Known {
        apps: &apps,
        menu: &menu,
        aliases: &BTreeMap::new(),
    };
    assert_eq!(understand("next page", &known), Ok(vec![keys("cmd+]")]));
    assert_eq!(understand("last page", &known), Ok(vec![keys("cmd+[")]));
    assert_eq!(understand("next", &known), Ok(vec![media(MediaKey::Next)]));
}

fn click(label: &str) -> Command {
    Command::ClickLabel {
        label: label.into(),
    }
}

#[test]
fn click_names_an_element_by_its_label() {
    assert_eq!(get("click search"), Ok(vec![click("search")]));
    assert_eq!(get("click on the search bar"), Ok(vec![click("search")]));
    assert_eq!(get("click Sign in button"), Ok(vec![click("Sign in")]));
    assert_eq!(get("click button"), Ok(vec![click("button")]));
    assert_eq!(
        get("click search and type lofi"),
        Ok(vec![
            click("search"),
            Command::Type {
                text: "lofi".into()
            }
        ])
    );
    assert_eq!(
        get("click terms and conditions"),
        Ok(vec![click("terms and conditions")])
    );
    assert_eq!(get("click"), Err("click".into()));
}

fn el(role: &str, label: &str) -> Element {
    Element {
        role: role.into(),
        label: label.into(),
        value: None,
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
        secure: false,
        selected: false,
        focused: false,
    }
}

#[test]
fn an_exact_label_wins_then_a_text_box_then_reading_order() {
    let youtube = [
        el("AXTextField", "Search with Google or enter address"),
        el("AXLink", "Home"),
        el("AXButton", "Search"),
        el("AXComboBox", "Search"),
        el("AXButton", "Sign in"),
        el("AXLink", "Sign in"),
    ];
    assert_eq!(element_named("search", &youtube), Some(3));
    assert_eq!(element_named("sign in", &youtube), Some(4));
    assert_eq!(element_named("address", &youtube), Some(0));
    assert_eq!(element_named("settings", &youtube), None);
    assert_eq!(element_named("sign on", &youtube), None);
    assert_eq!(element_named("sigh in", &youtube), Some(4));
    assert_eq!(element_named("serch", &youtube), Some(3));
    assert_eq!(element_named("", &youtube), None);
}

#[test]
fn a_misheard_label_still_matches_but_an_exact_one_wins() {
    let page = [
        el("AXLink", "Radiohead - Let Down (Official Video)"),
        el("AXLink", "Led Zeppelin - Kashmir"),
        el("AXButton", "Subscribe"),
    ];
    assert_eq!(element_named("let down", &page), Some(0));
    assert_eq!(element_named("led down", &page), Some(0));
    assert_eq!(element_named("led", &page), Some(1));
    assert_eq!(element_named("subscibe", &page), Some(2));
    assert_eq!(element_named("unsubscribe", &page), None);
}

#[test]
fn open_opens_a_new_tab_and_switch_or_go_to_look_for_an_open_one() {
    let open = |u: &str| Ok(vec![Command::OpenUrl { url: u.into() }]);
    let switch = |n: &str, u: &str| {
        Ok(vec![Command::SwitchTab {
            name: n.into(),
            url: u.into(),
        }])
    };
    assert_eq!(get("open youtube"), open("https://www.youtube.com"));
    assert_eq!(get("open youtube dot com"), open("https://youtube.com"));
    assert_eq!(
        get("switch to youtube"),
        switch("youtube", "https://www.youtube.com")
    );
    assert_eq!(
        get("go to github.com"),
        switch("github", "https://github.com")
    );
    // A History item named like the tab must not win: it would load over the current tab.
    assert_eq!(
        get("switch to YouTube Music"),
        switch(
            "youtube music",
            "https://www.google.com/search?q=youtube+music"
        )
    );
    assert_eq!(
        get("open youtube music"),
        open("https://www.google.com/search?q=youtube+music")
    );
    assert_eq!(
        get("switch to kitty"),
        Ok(vec![Command::OpenApp {
            name: "kitty".into()
        }])
    );
}

#[test]
fn tabs_are_found_by_the_words_of_their_title_and_address() {
    use pebble_core::intent::tabs_named;
    use pebble_core::observe::Tab;
    let tab = |title: &str, url: &str| Tab {
        title: title.into(),
        url: url.into(),
    };
    let tabs = [
        tab("YouTube Music", "https://music.youtube.com/"),
        tab(
            "Radiohead - Let Down - YouTube",
            "https://www.youtube.com/watch?v=x",
        ),
        tab(
            "Pull Request #3 · aristocrat71/pebble",
            "https://github.com/aristocrat71/pebble/pull/3",
        ),
        tab("GitHub Copilot docs", "https://docs.github.com/copilot"),
        tab("New Tab", ""),
    ];
    assert_eq!(tabs_named("github", &tabs), [2, 3]);
    assert_eq!(tabs_named("youtube", &tabs), [0, 1]);
    assert_eq!(tabs_named("youtube music", &tabs), [0]);
    assert_eq!(tabs_named("gihub", &tabs), [2, 3]);
    assert_eq!(tabs_named("pebble pull", &tabs), [2]);
    assert!(tabs_named("reddit", &tabs).is_empty());
}

#[test]
fn a_tab_is_shown_as_its_title_and_short_address() {
    use pebble_core::observe::Tab;
    let tab = |title: &str, url: &str| Tab {
        title: title.into(),
        url: url.into(),
    };
    assert_eq!(
        tab("Pebble", "https://github.com/aristocrat71/pebble/").shown(),
        "Pebble - github.com/aristocrat71/pebble"
    );
    assert_eq!(
        tab("Home", "https://www.youtube.com/").shown(),
        "Home - youtube.com"
    );
    assert_eq!(tab("New Tab", "").shown(), "New Tab");
    let long = "a".repeat(60);
    assert_eq!(
        tab(&long, "https://x.com").shown(),
        format!("{}… - x.com", "a".repeat(45))
    );
}

#[test]
fn a_shown_list_is_picked_from_by_number_or_by_title_words() {
    let titles: Vec<String> = [
        "YouTube Music",
        "Radiohead - Let Down - YouTube",
        "(3) YouTube",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(pick("2", &titles), Some(1));
    assert_eq!(pick("two", &titles), Some(1));
    assert_eq!(pick("the second one", &titles), Some(1));
    assert_eq!(pick("number 3", &titles), Some(2));
    assert_eq!(pick("one", &titles), Some(0));
    assert_eq!(pick("last", &titles), Some(2));
    assert_eq!(pick("music", &titles), Some(0));
    assert_eq!(pick("let down", &titles), Some(1));
    assert_eq!(pick("4", &titles), None);
    assert_eq!(pick("close tab", &titles), None);
}

#[test]
fn a_personal_alias_replaces_a_whole_name_after_open_or_switch() {
    let (apps, menu) = (["Music", "Firefox"].map(String::from).to_vec(), Vec::new());
    let aliases = BTreeMap::from([("music".to_string(), "youtube music".to_string())]);
    let known = Known {
        apps: &apps,
        menu: &menu,
        aliases: &aliases,
    };
    let search = "https://www.google.com/search?q=youtube+music";
    assert_eq!(
        understand("switch to music", &known),
        Ok(vec![Command::SwitchTab {
            name: "youtube music".into(),
            url: search.into()
        }])
    );
    assert_eq!(
        understand("open Music", &known),
        Ok(vec![Command::OpenUrl { url: search.into() }])
    );
    assert_eq!(
        understand("pause the music", &known),
        Ok(vec![media(MediaKey::PlayPause)])
    );
    assert_eq!(
        understand("switch to music videos", &known),
        Ok(vec![Command::SwitchTab {
            name: "music videos".into(),
            url: "https://www.google.com/search?q=music+videos".into()
        }])
    );
}
