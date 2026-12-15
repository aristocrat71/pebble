use objc2_core_graphics::CGEventFlags;

/// Virtual key code for a key name from the command language, on an ANSI keyboard.
#[rustfmt::skip]
pub fn keycode(name: &str) -> Option<u16> {
    let code = match name {
        "a" => 0, "s" => 1, "d" => 2, "f" => 3, "h" => 4, "g" => 5, "z" => 6, "x" => 7,
        "c" => 8, "v" => 9, "b" => 11, "q" => 12, "w" => 13, "e" => 14, "r" => 15, "y" => 16,
        "t" => 17, "1" => 18, "2" => 19, "3" => 20, "4" => 21, "6" => 22, "5" => 23, "=" => 24,
        "9" => 25, "7" => 26, "-" => 27, "8" => 28, "0" => 29, "]" => 30, "o" => 31, "u" => 32,
        "[" => 33, "i" => 34, "p" => 35, "enter" => 36, "l" => 37, "j" => 38, "'" => 39, "k" => 40,
        ";" => 41, "\\" => 42, "," => 43, "/" => 44, "n" => 45, "m" => 46, "." => 47, "tab" => 48,
        "space" => 49, "`" => 50, "delete" | "backspace" => 51, "escape" => 53,
        "volumeup" => 72, "volumedown" => 73, "home" => 115, "pageup" => 116, "end" => 119,
        "pagedown" => 121, "left" => 123, "right" => 124, "down" => 125, "up" => 126,
        "f1" => 122, "f2" => 120, "f3" => 99, "f4" => 118, "f5" => 96, "f6" => 97, "f7" => 98,
        "f8" => 100, "f9" => 101, "f10" => 109, "f11" => 103, "f12" => 111, "f13" => 105,
        "f14" => 107, "f15" => 113, "f16" => 106, "f17" => 64, "f18" => 79, "f19" => 80, "f20" => 90,
        _ => return None,
    };
    Some(code)
}

pub fn modifier(name: &str) -> Option<(CGEventFlags, u16)> {
    Some(match name {
        "cmd" => (CGEventFlags::MaskCommand, 55),
        "shift" => (CGEventFlags::MaskShift, 56),
        "option" => (CGEventFlags::MaskAlternate, 58),
        "ctrl" => (CGEventFlags::MaskControl, 59),
        "fn" => (CGEventFlags::MaskSecondaryFn, 63),
        _ => return None,
    })
}
