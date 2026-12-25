//! Made-up pictures for the gallery: a street drawn by a few lines of arithmetic, so that no picture
//! of the game has to be in the repository to show the frame it is shown in.

use std::sync::Arc;
use std::time::Duration;

use dlpack_kit::gpui::{ImageFrame, RenderImage};

type Colour = [f32; 3];

/// What a setting changes in the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// Dark, as the game comes.
    Night,
    Bright,
    Warm,
    /// Bright, without the small things on the walls.
    Plain,
    Snow,
    Falling,
}

/// Half the height the camera sees, one step ahead of it.
const TALL: f32 = 0.42;
const WALL: f32 = 4.0;
const EYES: f32 = 1.7;

fn mixed(a: Colour, b: Colour, t: f32) -> Colour {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

/// A number from 0 to 1 that looks picked by chance and is always the same.
fn chance(a: i32, b: i32) -> f32 {
    let n = (a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263)) as u32;
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// How far `v` is into its cell of `size`, 0 to 1.
fn within(v: f32, size: f32) -> f32 {
    (v / size).rem_euclid(1.0)
}

/// What is seen in the direction `x`, `y` (up), one step ahead.
fn seen(look: Look, x: f32, y: f32) -> Colour {
    let snow = matches!(look, Look::Snow | Look::Falling);
    let dark = look == Look::Night;
    let sky = if look == Look::Warm {
        mixed([0.86, 0.52, 0.30], [0.30, 0.30, 0.46], y * 2.2)
    } else if dark {
        mixed([0.10, 0.12, 0.17], [0.03, 0.04, 0.08], y * 2.2)
    } else {
        mixed([0.46, 0.51, 0.57], [0.23, 0.28, 0.37], y * 2.2)
    };
    let far = 1.0 / 46.0;
    let ground = if y < 0.0 { EYES / -y } else { f32::MAX };
    let wall = if x == 0.0 { f32::MAX } else { WALL / x.abs() };

    let (depth, mut colour) = if ground < wall {
        let (gx, gz) = (x * ground, ground);
        let kerb = gx.abs() > 2.6;
        let mut c = if kerb {
            [0.36, 0.35, 0.33]
        } else {
            [0.20, 0.20, 0.21]
        };
        if look != Look::Plain && kerb && (within(gz, 1.2) < 0.05 || within(gx, 0.7) < 0.06) {
            c = [0.24, 0.23, 0.22];
        }
        if gx.abs() < 0.09 && within(gz, 3.0) < 0.5 {
            c = [0.72, 0.58, 0.22];
        }
        if snow {
            let trodden = gx.abs() > 0.9 && gx.abs() < 1.4;
            c = if trodden {
                [0.55, 0.57, 0.61]
            } else {
                [0.83, 0.86, 0.91]
            };
        }
        (gz, c)
    } else {
        let height = y * wall + EYES;
        let side = if x < 0.0 { 1 } else { 2 };
        let house = (wall / 5.0).floor() as i32;
        let top = 5.0 + 6.0 * chance(house, side);
        if height > top {
            (f32::MAX, sky)
        } else {
            let hue = chance(house, side + 7);
            let mut c = mixed([0.44, 0.27, 0.20], [0.38, 0.36, 0.33], hue);
            let (row, column) = ((height / 1.6).floor() as i32, (wall / 1.25).floor() as i32);
            let (in_row, in_column) = (within(height, 1.6), within(wall, 1.25));
            let window = height > 1.6 && (0.24..0.80).contains(&in_row) && (0.24..0.76).contains(&in_column);
            if window {
                let lit = chance(row * 7 + side, column) > 0.62;
                c = if lit {
                    [0.98, 0.76, 0.38]
                } else {
                    [0.11, 0.13, 0.17]
                };
            } else if look != Look::Plain && (within(height, 0.2) < 0.13 || within(wall, 0.42) < 0.05) {
                c = mixed(c, [0.10, 0.09, 0.09], 0.42);
            }
            if top - height < 0.22 {
                c = if snow {
                    [0.88, 0.91, 0.95]
                } else {
                    [0.20, 0.17, 0.15]
                };
            }
            if within(wall, 5.0) < 0.04 {
                c = [0.12, 0.11, 0.11];
            }
            (wall, c)
        }
    };
    if depth < f32::MAX {
        let light = match look {
            Look::Night => 0.42,
            Look::Warm => 1.12,
            _ => 1.0,
        };
        let tint = match look {
            Look::Warm => [1.12, 0.96, 0.78],
            Look::Night => [0.86, 0.94, 1.14],
            _ => [1.0; 3],
        };
        colour = std::array::from_fn(|i| colour[i] * light * tint[i]);
        colour = mixed(colour, sky, 1.0 - (-depth * far * 1.6).exp());
    }
    colour
}

/// For the kit, which takes pictures as the graphics card has them.
#[allow(dead_code, reason = "another example takes the pixels")]
pub fn picture(look: Look, w: u32, h: u32) -> Arc<RenderImage> {
    let mut pixels = pixels(look, w, h);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let frame = ImageFrame::from_bgra(w, h, pixels, Duration::ZERO).expect("four bytes a pixel");
    Arc::new(RenderImage::from_frames([frame]))
}

/// A picture `w` x `h` pixels large, four bytes each: red, green, blue, 255. Its height always
/// shows the same, a wider one shows more at its sides.
pub fn pixels(look: Look, w: u32, h: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h {
        for column in 0..w {
            let mut sum = [0.0; 3];
            // four looks into every pixel, for smooth edges
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let x = (column as f32 + dx - w as f32 / 2.0) * 2.0 * TALL / h as f32;
                let y = (h as f32 / 2.0 - row as f32 - dy) * 2.0 * TALL / h as f32;
                let mut c = seen(look, x, y + 0.05);
                if look == Look::Falling {
                    let (cx, cy) = ((x * 46.0).floor() as i32, (y * 46.0).floor() as i32);
                    let (fx, fy) = (within(x, 1.0 / 46.0) - 0.5, within(y, 1.0 / 46.0) - 0.5);
                    if chance(cx, cy) > 0.86 && fx * fx + fy * fy < 0.05 {
                        c = [0.95, 0.96, 0.98];
                    }
                }
                sum = std::array::from_fn(|i| sum[i] + c[i] / 4.0);
            }
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels.extend([byte(sum[0]), byte(sum[1]), byte(sum[2]), 255]);
        }
    }
    pixels
}
