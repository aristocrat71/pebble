#![cfg(target_os = "macos")]
use pebble_platform::macos::menu_keys;

#[test]
fn command_is_on_unless_the_no_command_bit_is_set() {
    assert_eq!(menu_keys(Some("T"), 0, None).as_deref(), Some("cmd+t"));
    assert_eq!(
        menu_keys(Some("T"), 1, None).as_deref(),
        Some("cmd+shift+t")
    );
    assert_eq!(menu_keys(Some("F"), 4 | 8, None).as_deref(), Some("ctrl+f"));
    assert_eq!(menu_keys(Some("F"), 16 | 8, None).as_deref(), Some("fn+f"));
    assert_eq!(menu_keys(Some("C"), 28, None).as_deref(), Some("fn+ctrl+c"));
    assert_eq!(
        menu_keys(Some("1"), 2, None).as_deref(),
        Some("cmd+option+1")
    );
}

#[test]
fn special_keys_come_from_the_char_or_the_glyph() {
    assert_eq!(
        menu_keys(Some("\u{F702}"), 2, None).as_deref(),
        Some("cmd+option+left")
    );
    assert_eq!(menu_keys(Some("\r"), 0, None).as_deref(), Some("cmd+enter"));
    assert_eq!(menu_keys(None, 8, Some(0x1B)).as_deref(), Some("escape"));
    assert_eq!(menu_keys(None, 0, Some(0x70)).as_deref(), Some("cmd+f2"));
}

#[test]
fn items_without_a_known_key_are_skipped() {
    assert_eq!(menu_keys(None, 0, None), None);
    assert_eq!(menu_keys(None, 0, Some(0x14)), None);
    assert_eq!(menu_keys(Some("é"), 0, None), None);
    assert_eq!(menu_keys(Some("+"), 0, None), None);
}
