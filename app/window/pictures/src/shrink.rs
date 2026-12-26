//! A picture made smaller, row by row, straight into the pixels GPUI takes.
//!
//! The same sum as `image::imageops::resize` with its Lanczos filter, which holds the whole picture four times
//! over on the way. Here only the rows that the next one is made of are held.

/// How far the filter reaches, in pixels of the smaller picture.
const REACH: f32 = 3.0;

/// The pixels one pixel is made of: the first of them, and how much each counts.
struct Parts {
    from: usize,
    shares: Vec<f32>,
}

fn lanczos(x: f32) -> f32 {
    let sinc = |x: f32| {
        let x = x * std::f32::consts::PI;
        if x == 0.0 { 1.0 } else { x.sin() / x }
    };
    if x.abs() < REACH {
        sinc(x) * sinc(x / REACH)
    } else {
        0.0
    }
}

/// What each of `to` pixels is made of when `from` of them become so many.
fn parts(from: usize, to: usize) -> Vec<Parts> {
    let ratio = from as f32 / to as f32;
    let wide = ratio.max(1.0);
    let part = |n: usize| {
        let middle = (n as f32 + 0.5) * ratio;
        let first = ((middle - REACH * wide).floor().max(0.0) as usize).min(from - 1);
        let end = ((middle + REACH * wide).ceil() as usize).clamp(first + 1, from);
        let mut shares: Vec<f32> = (first..end)
            .map(|i| lanczos((i as f32 - (middle - 0.5)) / wide))
            .collect();
        let sum: f32 = shares.iter().sum();
        shares.iter_mut().for_each(|share| *share /= sum);
        Parts { from: first, shares }
    };
    (0..to).map(part).collect()
}

/// One row of `N` values a pixel, made as wide as there are `parts`.
fn narrow<const N: usize>(row: &[u8], parts: &[Parts], into: &mut [f32]) {
    let (row, into) = (row.as_chunks::<N>().0, into.as_chunks_mut::<N>().0);
    for (pixel, part) in into.iter_mut().zip(parts) {
        let mut sum = [0.0; N];
        for (from, share) in row[part.from..].iter().zip(&part.shares) {
            for (sum, value) in sum.iter_mut().zip(from) {
                *sum += f32::from(*value) * share;
            }
        }
        *pixel = sum;
    }
}

/// `picture`, `size` large with `N` values a pixel (red, green, blue and perhaps alpha), made `to` large: blue
/// first, and always with alpha.
pub fn shrink<const N: usize>(picture: &[u8], size: (usize, usize), to: (usize, usize)) -> Vec<u8> {
    let (across, down) = (parts(size.0, to.0), parts(size.1, to.1));
    let long = to.0 * N;
    // row n of the picture, already narrowed, lies in place n % held
    let held = down.iter().map(|part| part.shares.len()).max().unwrap_or(1);
    let mut rows = vec![0.0f32; long * held];
    let mut ready = 0;
    let mut sums = vec![0.0f32; long];
    let mut pixels = Vec::with_capacity(to.0 * to.1 * 4);
    for part in &down {
        for n in ready.max(part.from)..part.from + part.shares.len() {
            let row = &picture[n * size.0 * N..][..size.0 * N];
            narrow::<N>(row, &across, &mut rows[n % held * long..][..long]);
            ready = n + 1;
        }
        sums.fill(0.0);
        for (n, share) in (part.from..).zip(&part.shares) {
            for (sum, value) in sums.iter_mut().zip(&rows[n % held * long..][..long]) {
                *sum += value * share;
            }
        }
        for pixel in sums.as_chunks::<N>().0 {
            // a number too small or too large becomes the nearest one there is
            let value = |n: usize| (pixel[n] + 0.5) as u8;
            let alpha = if N > 3 { value(3) } else { 255 };
            pixels.extend_from_slice(&[value(2), value(1), value(0), alpha]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;
    use image::imageops::{FilterType, resize};

    /// Slopes, thin lines and specks: what a filter can get wrong.
    fn scene(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let line = if (x + y) % 17 == 0 { 255 } else { 30 };
            let speck = if x * 31 % 97 == y * 57 % 89 { 250 } else { 90 };
            image::Rgba([(x * 255 / w) as u8, line, speck, (y * 255 / h) as u8])
        })
    }

    fn farthest(ours: &[u8], theirs: &RgbaImage, values: usize) -> u8 {
        let pairs = ours.as_chunks::<4>().0.iter().zip(theirs.pixels());
        pairs
            .flat_map(|(ours, theirs)| {
                let theirs = theirs.0;
                let same = [theirs[2], theirs[1], theirs[0], theirs[3]];
                (0..values).map(move |n| ours[n].abs_diff(same[n]))
            })
            .max()
            .unwrap()
    }

    #[test]
    fn it_is_the_picture_the_image_crate_makes() {
        let (w, h) = (320, 180);
        let scene = scene(w, h);
        let plain: Vec<u8> = scene.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        for to in [(126, 71), (189, 106), (252, 180), (320, 100), (320, 180), (1, 1)] {
            let theirs = resize(&scene, to.0, to.1, FilterType::Lanczos3);
            let to = (to.0 as usize, to.1 as usize);
            let from = (w as usize, h as usize);
            let ours = shrink::<4>(scene.as_raw(), from, to);
            assert_eq!(ours.len(), to.0 * to.1 * 4);
            // the last bit of a sum of many
            assert!(farthest(&ours, &theirs, 4) <= 1, "{to:?}");
            let ours = shrink::<3>(&plain, from, to);
            assert!(farthest(&ours, &theirs, 3) <= 1, "{to:?}");
            assert!(ours.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
        }
    }
}
