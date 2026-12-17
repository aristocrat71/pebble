use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};

/// Width of every screenshot Pebble keeps or sends. Below 1280, Qwen3.5 4B misses
/// most clicks: 2 of 6 at 960 pixels, against 6 of 6 at 1280.
pub const SHOT_WIDTH: u32 = 1280;

/// A screenshot, already downscaled to `SHOT_WIDTH` pixels wide.
pub struct Shot {
    pub image: RgbImage,
}

impl Shot {
    pub fn from_image(full: DynamicImage) -> Shot {
        let height = (full.height() as u64 * SHOT_WIDTH as u64 / full.width().max(1) as u64) as u32;
        Shot {
            image: full
                .resize_exact(SHOT_WIDTH, height.max(1), FilterType::Triangle)
                .to_rgb8(),
        }
    }

    pub fn jpeg(&self, quality: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let encoded = JpegEncoder::new_with_quality(&mut out, quality).encode_image(&self.image);
        encoded.expect("JPEG encoding into memory");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscales_to_1280_and_keeps_the_aspect_ratio() {
        let shot = Shot::from_image(DynamicImage::new_rgb8(3024, 1964));
        assert_eq!((shot.image.width(), shot.image.height()), (1280, 831));
    }

    #[test]
    fn lower_quality_gives_fewer_bytes() {
        let mut img = RgbImage::new(1280, 800);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgb([
                (x * 7 % 256) as u8,
                (y * 13 % 256) as u8,
                ((x ^ y) % 256) as u8,
            ]);
        }
        let shot = Shot { image: img };
        assert!(shot.jpeg(20).len() < shot.jpeg(80).len());
    }
}
