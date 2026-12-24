//! From the bytes of a WebP to a picture in exactly the pixels it takes on the screen.

use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use gpui::{ImageFrame, RenderImage};
use image::imageops::{FilterType, resize};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};

use crate::Pixels;

/// No picture of ours is larger; a file that says so is not read.
const LARGEST: u32 = 4096;

/// The picture `size` large, or smaller where it has fewer pixels than that: it never grows here.
///
/// The graphics card keeps one size of a picture and skips pixels when it draws it smaller, so thin
/// lines would sparkle. `None`: this is no picture.
pub fn decode(webp: &[u8], size: Pixels) -> Option<Arc<RenderImage>> {
    let picture = read(webp)?;
    let (w, h) = (size.0.min(picture.width()), size.1.min(picture.height()));
    if w == 0 || h == 0 {
        return None;
    }
    let picture = if (w, h) == picture.dimensions() {
        picture
    } else {
        resize(&picture, w, h, FilterType::Lanczos3)
    };
    let mut pixels = picture.into_raw();
    // GPUI wants blue first
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let frame = ImageFrame::from_bgra(w, h, pixels, Duration::ZERO).ok()?;
    Some(Arc::new(RenderImage::from_frames([frame])))
}

fn read(webp: &[u8]) -> Option<RgbaImage> {
    let mut reader = ImageReader::with_format(Cursor::new(webp), ImageFormat::WebP);
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ExtendedColorType;
    use image::codecs::webp::WebPEncoder;

    /// Orange on the left half, blue on the right one.
    fn two_halves(w: u32, h: u32) -> Vec<u8> {
        let picture = RgbaImage::from_fn(w, h, |x, _| {
            image::Rgba(if x < w / 2 {
                [250, 120, 10, 255]
            } else {
                [20, 40, 200, 255]
            })
        });
        let mut webp = Vec::new();
        WebPEncoder::new_lossless(&mut webp)
            .encode(&picture, w, h, ExtendedColorType::Rgba8)
            .unwrap();
        webp
    }

    fn pixels(picture: &RenderImage) -> (i32, i32, &[u8]) {
        let size = picture.size(0);
        (size.width.0, size.height.0, picture.as_bytes(0).unwrap())
    }

    #[test]
    fn it_has_the_size_of_its_place_and_blue_comes_first() {
        let picture = decode(&two_halves(128, 72), (50, 28)).unwrap();
        let (w, h, bytes) = pixels(&picture);
        assert_eq!((w, h, bytes.len()), (50, 28, 50 * 28 * 4));
        assert_eq!(bytes[..4], [10, 120, 250, 255]);
        assert_eq!(bytes[49 * 4..50 * 4], [200, 40, 20, 255]);
    }

    #[test]
    fn it_never_grows() {
        let picture = decode(&two_halves(128, 72), (400, 60)).unwrap();
        assert_eq!((pixels(&picture).0, pixels(&picture).1), (128, 60));
    }

    #[test]
    fn what_is_no_picture_is_none() {
        assert!(decode(b"RIFF....WEBP and nothing more", (50, 28)).is_none());
        assert!(decode(&[], (50, 28)).is_none());
        let whole = two_halves(128, 72);
        assert!(decode(&whole[..whole.len() / 2], (50, 28)).is_none());
        // larger than anything we publish
        assert!(decode(&two_halves(LARGEST + 1, 2), (50, 28)).is_none());
    }
}
