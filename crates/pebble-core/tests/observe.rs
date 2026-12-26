use pebble_core::observe::{Element, TypeInto, type_into};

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
fn typing_goes_to_the_focused_box_or_else_the_first_box() {
    let button = el("AXButton", "Send", 0.0, 0.0);
    let mut pass = el("AXTextField", "Password", 0.0, 0.0);
    pass.secure = true;
    let mut field = el("AXTextField", "Search", 0.0, 0.0);
    assert_eq!(type_into(&[button.clone()]), TypeInto::App);
    assert_eq!(type_into(&[]), TypeInto::App);
    assert_eq!(
        type_into(&[button.clone(), pass.clone()]),
        TypeInto::Nowhere
    );
    let list = [button.clone(), pass.clone(), field.clone()];
    assert_eq!(type_into(&list), TypeInto::Box(2));
    field.focused = true;
    assert_eq!(type_into(&[button, pass, field]), TypeInto::Focused);
}
