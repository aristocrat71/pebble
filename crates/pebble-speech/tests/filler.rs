use pebble_speech::is_filler;

#[test]
fn filler_alone_is_dropped() {
    for text in [
        "Okay.",
        "Yeah.",
        "Just",
        "Yeah, yeah.",
        "Thank you.",
        "Um, okay",
        "",
        "...",
    ] {
        assert!(is_filler(text), "{text:?}");
    }
}

#[test]
fn a_command_with_a_filler_word_is_kept() {
    for text in [
        "Close tab.",
        "Okay, close tab.",
        "Next.",
        "Stop.",
        "Scroll five.",
        "Two.",
    ] {
        assert!(!is_filler(text), "{text:?}");
    }
}
