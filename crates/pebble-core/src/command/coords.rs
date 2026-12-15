/// Width of the screenshot the model sees. Step 7 downscales to this.
pub const SHOT_WIDTH: f64 = 1280.0;

/// Converts a pixel in the model's screenshot to screen points. The screenshot keeps
/// the screen's aspect ratio, so one scale factor serves both axes.
pub fn to_screen(x: u32, y: u32, screen_w: f64, screen_h: f64) -> Option<(f64, f64)> {
    let scale = screen_w / SHOT_WIDTH;
    let (sx, sy) = (x as f64 * scale, y as f64 * scale);
    (sx < screen_w && sy < screen_h).then_some((sx, sy))
}

#[cfg(test)]
mod tests {
    use super::to_screen;

    #[test]
    fn scales_to_the_screen_and_refuses_points_off_it() {
        assert_eq!(to_screen(640, 400, 2560.0, 1600.0), Some((1280.0, 800.0)));
        assert_eq!(to_screen(0, 0, 1512.0, 982.0), Some((0.0, 0.0)));
        assert_eq!(to_screen(1280, 10, 1512.0, 982.0), None);
        assert_eq!(to_screen(10, 900, 1512.0, 982.0), None);
    }
}
