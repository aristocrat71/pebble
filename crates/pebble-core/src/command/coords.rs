/// Qwen vision models give positions on a 0 to 1000 scale on each axis, whatever the
/// image size. Pebble uses the same scale for clicks and for the element list.
pub const SCALE: f64 = 1000.0;

/// Converts a position on the model's scale to screen points.
pub fn to_screen(x: u32, y: u32, screen_w: f64, screen_h: f64) -> Option<(f64, f64)> {
    let (x, y) = (x as f64, y as f64);
    (x <= SCALE && y <= SCALE).then(|| (x / SCALE * screen_w, y / SCALE * screen_h))
}

/// Converts screen points to the model's scale, for the element list.
pub fn from_screen(x: f64, y: f64, screen_w: f64, screen_h: f64) -> (u32, u32) {
    let scaled = |v: f64, size: f64| (v / size * SCALE).round().clamp(0.0, SCALE) as u32;
    (scaled(x, screen_w), scaled(y, screen_h))
}

#[cfg(test)]
mod tests {
    use super::{from_screen, to_screen};

    #[test]
    fn converts_both_ways_and_refuses_points_off_the_scale() {
        assert_eq!(to_screen(500, 250, 1512.0, 982.0), Some((756.0, 245.5)));
        assert_eq!(to_screen(0, 1000, 1512.0, 982.0), Some((0.0, 982.0)));
        assert_eq!(to_screen(1001, 10, 1512.0, 982.0), None);
        assert_eq!(from_screen(756.0, 245.5, 1512.0, 982.0), (500, 250));
        assert_eq!(from_screen(-5.0, 2000.0, 1512.0, 982.0), (0, 1000));
    }
}
