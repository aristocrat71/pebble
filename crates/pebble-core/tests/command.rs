use pebble_core::command::{Command, Direction, MAX_BATCH, parse, parse_line};

fn one(line: &str) -> Command {
    parse_line(line)
        .expect("command word")
        .expect("valid command")
}

fn bad(line: &str) -> String {
    parse_line(line)
        .expect("command word")
        .expect_err("should fail")
}

#[test]
fn every_command_parses() {
    assert_eq!(one("click 640 300"), Command::Click { x: 640, y: 300 });
    assert_eq!(
        one(r#"type "hi \"you\"\nbye""#),
        Command::Type {
            text: "hi \"you\"\nbye".into()
        }
    );
    assert_eq!(
        one("press cmd+shift+T"),
        Command::Press {
            keys: vec!["cmd".into(), "shift".into(), "t".into()]
        }
    );
    assert_eq!(
        one("press Return"),
        Command::Press {
            keys: vec!["enter".into()]
        }
    );
    assert_eq!(
        one("scroll down 5"),
        Command::Scroll {
            direction: Direction::Down,
            amount: 5
        }
    );
    assert_eq!(
        one("open app Safari"),
        Command::OpenApp {
            name: "Safari".into()
        }
    );
    assert_eq!(
        one(r#"open app "Visual Studio Code""#),
        Command::OpenApp {
            name: "Visual Studio Code".into()
        }
    );
    assert_eq!(
        one("open url https://www.youtube.com"),
        Command::OpenUrl {
            url: "https://www.youtube.com/".into()
        }
    );
    assert_eq!(
        one("open url youtube.com"),
        Command::OpenUrl {
            url: "https://youtube.com/".into()
        }
    );
    assert_eq!(one("wait 500"), Command::Wait { ms: 500 });
    assert_eq!(one("done"), Command::Done);
    assert_eq!(one("Done."), Command::Done);
}

#[test]
fn malformed_lines_are_reported() {
    for line in [
        "click 10",
        "click -5 10",
        "click 1.5 2",
        "click 1001 1",
        "type hello",
        r#"type """#,
        "press cmd+",
        "press cmd+shift",
        "press shift+cmd+shift+a",
        "press t+cmd",
        "press hyper+a",
        "scroll sideways 3",
        "scroll up 0",
        "scroll up 500",
        "open youtube",
        "open url file:///etc/passwd",
        "open url javascript:alert(1)",
        "open url ftp://example.com",
        "open app",
        "wait soon",
        "wait 60000",
        "done with the task",
    ] {
        bad(line);
    }
}

#[test]
fn prose_and_list_marks_around_commands_are_ignored() {
    let reply = "Sure! I will open YouTube for you.\n\n```\n- `open url youtube.com`\n2. wait 1000\n```\nThat should do it.\ndone";
    let parsed = parse(reply);
    let cmds: Vec<_> = parsed.commands.iter().map(|(_, c)| c.clone()).collect();
    assert_eq!(
        cmds,
        [
            Command::OpenUrl {
                url: "https://youtube.com/".into()
            },
            Command::Wait { ms: 1000 },
            Command::Done
        ]
    );
    assert!(parsed.errors.is_empty());
}

#[test]
fn a_bad_line_does_not_stop_the_good_ones() {
    let parsed = parse("click 10\nclick 10 20\n");
    assert_eq!(parsed.commands.len(), 1);
    assert_eq!(parsed.errors[0].0, "click 10");
}

#[test]
fn batch_stops_at_the_cap() {
    let reply = "wait 1\n".repeat(MAX_BATCH + 3);
    let parsed = parse(&reply);
    assert_eq!(parsed.commands.len(), MAX_BATCH);
    assert_eq!(parsed.dropped, 3);
}

#[test]
fn very_long_input_does_not_panic() {
    let long_line = format!("type \"{}\"", "a".repeat(100_000));
    assert_eq!(bad(&long_line), "line too long");
    let parsed = parse(&format!(
        "{}\n{long_line}\n{}",
        "x".repeat(1_000_000),
        "é".repeat(50_000)
    ));
    assert!(parsed.commands.is_empty());
    assert_eq!(parsed.errors.len(), 1);
    assert!(parsed.errors[0].0.chars().count() <= 200);
}

#[test]
fn type_text_has_a_length_limit() {
    let ok = format!("type \"{}\"", "a".repeat(2000));
    let long = format!("type \"{}\"", "a".repeat(2001));
    assert!(parse_line(&ok).unwrap().is_ok());
    assert!(parse_line(&long).unwrap().is_err());
}

#[test]
fn describe_says_each_command() {
    use pebble_core::command::describe;
    assert_eq!(
        describe(&one("open url youtube.com")),
        "open https://youtube.com/ in a new tab"
    );
    assert_eq!(
        describe(&one("switch url youtube.com")),
        "switch to an open tab of https://youtube.com/, or open it in a new tab"
    );
    assert_eq!(describe(&one("press cmd+t")), "press cmd+t");
    assert_eq!(describe(&one("scroll up 3")), "scroll up 3 lines");
}

#[test]
fn element_commands_parse() {
    assert_eq!(one("press #12"), Command::PressElement { n: 12 });
    assert_eq!(one("click #12"), Command::PressElement { n: 12 });
    assert_eq!(
        one(r#"type #3 "cats""#),
        Command::TypeElement {
            n: 3,
            text: "cats".into()
        }
    );
    for line in [
        "press #0",
        "press #x",
        "press #1000",
        "click #x",
        "type #3 cats",
        r#"type 3 "cats""#,
        "type #3",
    ] {
        bad(line);
    }
}

#[test]
fn app_names_match_despite_speech_errors() {
    use pebble_core::command::closest_app;
    let apps: Vec<String> = ["Odyn", "Firefox", "Finder", "Visual Studio Code", "Notes"]
        .map(String::from)
        .into();
    assert_eq!(closest_app("Oden", &apps), Some("Odyn"));
    assert_eq!(closest_app("firefox", &apps), Some("Firefox"));
    assert_eq!(
        closest_app("visual-studio code", &apps),
        Some("Visual Studio Code")
    );
    assert_eq!(closest_app("Notes", &apps), Some("Notes"));
    assert_eq!(closest_app("youtube", &apps), None);
    assert_eq!(closest_app("Fider", &apps), Some("Finder"));
    assert_eq!(closest_app("", &apps), None);
    let more = ["System Settings", "Settings Sync", "Visual Studio Code"].map(String::from);
    assert_eq!(closest_app("settings", &more), Some("System Settings"));
    assert_eq!(
        closest_app("system setings", &more),
        Some("System Settings")
    );
    assert_eq!(
        closest_app("studio code", &more),
        Some("Visual Studio Code")
    );
    assert_eq!(closest_app("youtube", &more), None);
}

#[test]
fn several_commands_on_one_line_are_refused() {
    bad("open app firefox click 486 93 press #2");
    assert_eq!(
        one("open app Photo Booth"),
        Command::OpenApp {
            name: "Photo Booth".into()
        }
    );
}

#[test]
fn tabs_match_their_site_by_title() {
    use pebble_core::command::tab_matches;
    let yt = "https://www.youtube.com/";
    assert!(tab_matches(
        "Big Hero 6 explained by an idiot - YouTube",
        yt
    ));
    assert!(tab_matches("(3) YouTube", yt));
    assert!(!tab_matches("Deploy to Snowflake", yt));
    assert!(!tab_matches("Music", "https://music.youtube.com/"));
    assert!(tab_matches("YouTube Music", "https://music.youtube.com/"));
    assert!(!tab_matches("Home - YouTube", "https://music.youtube.com/"));
    assert!(tab_matches(
        "aristocrat71/pebble · GitHub",
        "https://github.com/"
    ));
    assert!(!tab_matches("anything", "http://localhost:3000/"));
}

#[test]
fn type_also_takes_the_element_last() {
    let want = Command::TypeElement {
        n: 16,
        text: "is it lazy ?".into(),
    };
    assert_eq!(one(r#"type "is it lazy ?" #16"#), want);
    // A # inside the quotes is text, not an element.
    assert_eq!(
        one(r#"type "issue #16""#),
        Command::Type {
            text: "issue #16".into()
        }
    );
    bad(r#"type "x" #0"#);
}

#[test]
fn drag_parses_two_points() {
    assert_eq!(
        one("drag 100 200 300 210"),
        Command::Drag {
            x1: 100,
            y1: 200,
            x2: 300,
            y2: 210
        }
    );
    for line in ["drag 100 200 300", "drag 1 2 3 1001", "drag a b c d"] {
        bad(line);
    }
    let said = pebble_core::command::describe(&one("drag 1 2 3 4"));
    assert_eq!(said, "drag from (1, 2) to (3, 4)");
}

#[test]
fn menu_and_media_parse() {
    use pebble_core::command::MediaKey;
    assert_eq!(
        one("menu \"New Tab\""),
        Command::Menu {
            item: "New Tab".into()
        }
    );
    assert_eq!(
        one("media next"),
        Command::Media {
            key: MediaKey::Next
        }
    );
    assert!(bad("media louder").contains("playpause"));
    assert!(bad("menu New Tab").contains("quoted"));
    assert_eq!(
        one("click \"Search\""),
        Command::ClickLabel {
            label: "Search".into()
        }
    );
}

#[test]
fn a_site_s_tabs_are_those_that_end_with_its_name_first() {
    use pebble_core::command::tabs_for;
    let titles: Vec<String> = [
        "YouTube Music",
        "Radiohead - Let Down - YouTube",
        "aristocrat71/pebble · GitHub",
        "(3) YouTube",
        "Song - YouTube Music",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(tabs_for("https://www.youtube.com/", &titles), [1, 3]);
    assert_eq!(tabs_for("https://music.youtube.com/", &titles), [0, 4]);
    assert_eq!(tabs_for("https://github.com/", &titles), [2]);
    assert!(tabs_for("https://www.reddit.com/", &titles).is_empty());
    let only_music = vec!["YouTube Music".to_string()];
    assert_eq!(tabs_for("https://www.youtube.com/", &only_music), [0]);
}
