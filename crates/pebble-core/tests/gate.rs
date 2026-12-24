use pebble_core::command::parse_line;
use pebble_core::gate::{Context, Verdict, check};

fn verdict(line: &str, ctx: &Context) -> Verdict {
    check(&parse_line(line).unwrap().unwrap(), ctx)
}

fn app(name: &str) -> Context {
    Context {
        app: name.into(),
        ..Context::default()
    }
}

fn label(text: &str) -> Context {
    Context {
        app: "Firefox".into(),
        label: Some(text.into()),
        ..Context::default()
    }
}

fn confirms(v: Verdict) -> bool {
    matches!(v, Verdict::Confirm(_))
}

fn blocks(v: Verdict) -> bool {
    matches!(v, Verdict::Block(_))
}

#[test]
fn clicks_on_risky_labels_need_a_yes() {
    for text in [
        "Send",
        "Delete file",
        "Buy now",
        "Place order",
        "Post",
        "Pay £20",
        "Submit form",
    ] {
        assert!(confirms(verdict("click 10 10", &label(text))), "{text}");
    }
}

#[test]
fn ordinary_clicks_pass() {
    for text in [
        "Play",
        "Next",
        "Settings",
        "Sender name",
        "Paypal help",
        "Ordered list",
    ] {
        assert_eq!(
            verdict("click 10 10", &label(text)),
            Verdict::Allow,
            "{text}"
        );
    }
    assert_eq!(verdict("click 10 10", &app("Firefox")), Verdict::Allow);
}

#[test]
fn enter_in_chat_mail_and_terminal_apps_needs_a_yes() {
    for name in ["Messages", "Mail", "Slack", "Terminal", "Odyn"] {
        assert!(confirms(verdict("press enter", &app(name))), "{name}");
        assert!(confirms(verdict("press cmd+enter", &app(name))), "{name}");
    }
    assert_eq!(verdict("press enter", &app("Firefox")), Verdict::Allow);
}

#[test]
fn delete_combos_need_a_yes_and_plain_delete_passes() {
    assert!(confirms(verdict("press cmd+delete", &app("Finder"))));
    assert!(confirms(verdict("press cmd+backspace", &app("Finder"))));
    assert_eq!(verdict("press delete", &app("TextEdit")), Verdict::Allow);
}

#[test]
fn payment_urls_need_a_yes() {
    assert!(confirms(verdict(
        "open url https://shop.example.com/checkout",
        &app("Firefox")
    )));
    assert_eq!(
        verdict("open url youtube.com", &app("Firefox")),
        Verdict::Allow
    );
}

#[test]
fn emptying_the_trash_is_refused() {
    assert!(blocks(verdict("press shift+cmd+delete", &app("Finder"))));
    assert!(blocks(verdict(
        "press cmd+option+shift+backspace",
        &app("Finder")
    )));
}

#[test]
fn typing_into_a_password_field_is_refused() {
    let ctx = Context {
        app: "Firefox".into(),
        secure_field: true,
        ..Context::default()
    };
    assert!(blocks(verdict(r#"type "hunter2""#, &ctx)));
    assert_eq!(verdict("press tab", &ctx), Verdict::Allow);
}

#[test]
fn privacy_settings_are_refused() {
    let ctx = Context {
        app: "System Settings".into(),
        window: "Privacy & Security".into(),
        ..Context::default()
    };
    assert!(blocks(verdict("click 10 10", &ctx)));
    assert!(blocks(verdict("press space", &ctx)));
    let other = Context {
        app: "System Settings".into(),
        window: "Displays".into(),
        ..Context::default()
    };
    assert_eq!(verdict("click 10 10", &other), Verdict::Allow);
}

#[test]
fn blocks_win_over_confirms() {
    let ctx = Context {
        app: "System Settings".into(),
        window: "Privacy & Security".into(),
        label: Some("Delete".into()),
        ..Context::default()
    };
    assert!(blocks(verdict("click 10 10", &ctx)));
}

#[test]
fn element_commands_follow_the_same_rules() {
    assert!(confirms(verdict("press #4", &label("Send"))));
    assert_eq!(verdict("press #4", &label("Play")), Verdict::Allow);
    let secure = Context {
        app: "Firefox".into(),
        secure_field: true,
        ..Context::default()
    };
    assert!(blocks(verdict(r#"type #2 "hunter2""#, &secure)));
}

#[test]
fn risky_menu_items_need_a_yes_and_empty_trash_is_blocked() {
    let finder = app("Finder");
    assert!(confirms(verdict("menu \"Move to Trash\"", &finder)));
    assert!(confirms(verdict("menu \"Delete Note\"", &app("Notes"))));
    assert!(blocks(verdict("menu \"Empty Trash…\"", &finder)));
    assert_eq!(verdict("menu \"New Tab\"", &app("Firefox")), Verdict::Allow);
    assert_eq!(verdict("media playpause", &finder), Verdict::Allow);
}

#[test]
fn clicks_by_label_need_a_yes_when_either_label_is_risky() {
    assert!(confirms(verdict("click \"delete\"", &app("Finder"))));
    assert!(confirms(verdict(
        "click \"account\"",
        &label("Delete Account")
    )));
    assert_eq!(
        verdict("click \"Search\"", &label("Search")),
        Verdict::Allow
    );
}
