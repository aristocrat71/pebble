use pebble_core::observe::{
    Element, MAX_LISTING, MAX_SHORTCUTS, Shortcut, TypeInto, drop_repeats, listing, listing_with,
    shortcut_line, type_into,
};

fn el(role: &str, label: &str, x: f64, y: f64) -> Element {
    Element {
        role: role.into(),
        label: label.into(),
        value: None,
        x,
        y,
        w: 20.0,
        h: 10.0,
        secure: false,
        selected: false,
        focused: false,
    }
}

#[test]
fn list_gives_centers_on_the_model_scale_and_marks() {
    let mut tab = el("AXRadioButton", "YouTube", 90.0, 45.0);
    tab.selected = true;
    let mut field = el("AXTextField", "Search", 490.0, 245.0);
    field.focused = true;
    field.value = Some("lofi".into());
    let mut pass = el("AXTextField", "Password", 0.0, 0.0);
    pass.secure = true;
    let mut elements = vec![tab, field, pass];
    let text = listing("Firefox", &mut elements, (1000.0, 500.0));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "Front app: Firefox");
    assert_eq!(lines[2], "#1 RadioButton \"YouTube\" at 100,100 (selected)");
    assert_eq!(
        lines[3],
        "#2 TextField \"Search\" at 500,500 value \"lofi\" (focused)"
    );
    assert_eq!(lines[4], "#3 TextField \"Password\" at 10,10 (password)");
}

#[test]
fn long_lists_are_cut_and_unlisted_elements_dropped() {
    let mut elements: Vec<Element> = (0..500)
        .map(|i| el("AXLink", &format!("link {i}"), 1.0, 1.0))
        .collect();
    let text = listing("Firefox", &mut elements, (1000.0, 500.0));
    assert!(text.len() < MAX_LISTING + 200);
    assert!(text.ends_with("more elements not listed)\n"));
    assert_eq!(
        text.lines().filter(|l| l.starts_with('#')).count(),
        elements.len()
    );
}

#[test]
fn repeats_are_kept_twice() {
    let mut elements = vec![
        el("AXButton", "Close tab", 0.0, 0.0),
        el("AXButton", "Close tab", 0.0, 10.0),
        el("AXButton", "Close tab", 0.0, 20.0),
        el("AXLink", "Close tab", 0.0, 30.0),
    ];
    drop_repeats(&mut elements);
    assert_eq!(elements.len(), 3);
    assert_eq!(elements[2].role, "AXLink");
}

fn sc(item: &str, keys: &str) -> Shortcut {
    Shortcut {
        item: item.into(),
        keys: keys.into(),
    }
}

#[test]
fn shortcuts_come_before_the_elements_on_one_line() {
    let mut elements = vec![el("AXButton", "Back", 0.0, 0.0)];
    let shortcuts = [sc("New Tab", "cmd+t"), sc("Close Tab", "cmd+w")];
    let text = listing_with("Firefox", &mut elements, (1000.0, 500.0), &shortcuts);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[1],
        "Menu shortcuts (item keys): New Tab cmd+t; Close Tab cmd+w"
    );
    assert_eq!(lines[3], "#1 Button \"Back\" at 10,10");
    assert_eq!(shortcut_line(&[]), "");
}

#[test]
fn shortcuts_are_cut_and_take_room_from_the_elements() {
    let many: Vec<Shortcut> = (0..300)
        .map(|i| sc(&format!("Item {i}"), "cmd+k"))
        .collect();
    assert!(shortcut_line(&many).len() <= MAX_SHORTCUTS + 40);
    let mut elements: Vec<Element> = (0..500)
        .map(|i| el("AXLink", &format!("link {i}"), 1.0, 1.0))
        .collect();
    let text = listing_with("Firefox", &mut elements, (1000.0, 500.0), &many);
    assert!(text.len() < MAX_LISTING + 200);
}

#[test]
fn typing_goes_to_the_focused_box_or_else_the_first_box() {
    let button = el("AXButton", "Send", 0.0, 0.0);
    let mut pass = el("AXTextField", "Password", 0.0, 0.0);
    pass.secure = true;
    let mut field = el("AXTextField", "Search", 0.0, 0.0);
    assert_eq!(type_into(&[button.clone()]), TypeInto::Nowhere);
    assert_eq!(type_into(&[]), TypeInto::Nowhere);
    assert_eq!(
        type_into(&[button.clone(), pass.clone()]),
        TypeInto::Nowhere
    );
    let list = [button.clone(), pass.clone(), field.clone()];
    assert_eq!(type_into(&list), TypeInto::Box(2));
    field.focused = true;
    assert_eq!(type_into(&[button, pass, field]), TypeInto::Focused);
}
