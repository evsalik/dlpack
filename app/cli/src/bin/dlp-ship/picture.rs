//! One setting picture: the PNG that was taken in, a plain WebP out. Only the pixels go through. A PNG can carry
//! texts, a colour profile or a mark that names the program it came from, and none of that may reach a player.
use png::{BitDepth, ColorType, Decoder, Transformations};
use std::io::Cursor;

pub type Size = (u32, u32);

const QUALITY: f32 = 75.0;
/// libwebp's slowest and smallest.
const METHOD: i32 = 6;

/// The picture as rows of red, green and blue.
fn pixels(png: &[u8], want: Size) -> Result<Vec<u8>, String> {
    let odd = |e: png::DecodingError| format!("cannot be read as a PNG: {e}");
    let mut decoder = Decoder::new(Cursor::new(png));
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    // palettes and small greys become 8 bit, a transparent colour becomes an alpha channel
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(odd)?;
    let size = reader.info().size();
    if size != want {
        return Err(format!(
            "is {}x{}, and it must be exactly {}x{}. Nothing is scaled here.",
            size.0, size.1, want.0, want.1
        ));
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("is too large.")?];
    let frame = reader.next_frame(&mut buffer).map_err(odd)?;
    buffer.truncate(frame.buffer_size());

    let samples: Vec<u8> = match frame.bit_depth {
        BitDepth::Sixteen => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| ((u32::from(b[0]) << 8 | u32::from(b[1])) * 255 + 32767) / 65535)
            .map(|v| v as u8)
            .collect(),
        _ => buffer,
    };
    let (step, alpha) = match frame.color_type {
        ColorType::Grayscale => (1, false),
        ColorType::GrayscaleAlpha => (2, true),
        ColorType::Rgb => (3, false),
        ColorType::Rgba => (4, true),
        ColorType::Indexed => return Err("cannot be read as a PNG: its palette is missing.".into()),
    };
    if alpha && samples.chunks_exact(step).any(|p| p[step - 1] != 255) {
        return Err("is see-through in places. Save it without transparency.".into());
    }
    Ok(samples
        .chunks_exact(step)
        .flat_map(|p| if step < 3 { [p[0]; 3] } else { [p[0], p[1], p[2]] })
        .collect())
}

/// The WebP for a PNG of exactly this size. An error reads on from the picture's name.
pub fn webp(png: &[u8], want: Size) -> Result<Vec<u8>, String> {
    let rgb = pixels(png, want)?;
    let mut config = webp::WebPConfig::new().map_err(|()| "cannot be made: libwebp did not start.")?;
    config.lossless = 0;
    config.quality = QUALITY;
    config.method = METHOD;
    let made = webp::Encoder::from_rgb(&rgb, want.0, want.1)
        .encode_advanced(&config)
        .map_err(|e| format!("cannot be made into a WebP: {e:?}"))?
        .to_vec();
    match plain(&made)? {
        size if size == want => Ok(made),
        (w, h) => Err(format!("came out as {w}x{h}.")),
    }
}

/// The size of a WebP that is nothing but one lossy picture: a RIFF file with a single `VP8 ` part that fills it to
/// the last byte. A VP8X, EXIF, XMP, ICCP, ALPH or unknown part is refused, and so is anything behind the end.
pub fn plain(webp: &[u8]) -> Result<Size, String> {
    let word = |at: usize| {
        webp.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    if webp.get(..4) != Some(b"RIFF") || webp.get(8..12) != Some(b"WEBP") {
        return Err("is not a WebP file.".into());
    }
    let part = webp.get(12..16).ok_or("is cut off.")?;
    if part != b"VP8 " {
        return Err(format!(
            "holds the part \"{}\". Only a plain lossy picture is allowed.",
            String::from_utf8_lossy(part)
        ));
    }
    let size = word(16).ok_or("is cut off.")?;
    let end = 20 + size + size % 2;
    if webp.len() < end {
        return Err("is cut off.".into());
    }
    let padding = webp.get(20 + size..end).unwrap_or_default();
    if webp.len() > end || word(4) != Some(end - 8) || padding.iter().any(|b| *b != 0) {
        return Err("holds something behind the picture.".into());
    }
    // a frame that stands for itself, the start code, then width and height in 14 bits each
    let head = webp.get(20..30).filter(|_| size >= 10).ok_or("is cut off.")?;
    if head[0] & 1 != 0 || head[3..6] != [0x9d, 0x01, 0x2a] {
        return Err("does not start with a whole picture.".into());
    }
    let side = |at: usize| (u32::from(head[at]) | u32::from(head[at + 1]) << 8) & 0x3fff;
    Ok((side(6), side(8)))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A picture with something in it, as a PNG of this kind.
    fn png_of(size: Size, color: ColorType, depth: BitDepth, alpha: u16) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, size.0, size.1);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == ColorType::Indexed {
            encoder.set_palette((0..=255u8).flat_map(|i| [i, i, i]).collect::<Vec<u8>>());
        }
        let mut data = Vec::new();
        for y in 0..size.1 {
            for x in 0..size.0 {
                let grey = ((x * 3 + y * 5) % 256) as u16 * 257;
                let wide: Vec<u16> = match color {
                    ColorType::Grayscale | ColorType::Indexed => vec![grey],
                    ColorType::GrayscaleAlpha => vec![grey, alpha],
                    ColorType::Rgb => vec![grey; 3],
                    ColorType::Rgba => vec![grey, grey, grey, alpha],
                };
                for v in wide {
                    match depth {
                        BitDepth::Sixteen => data.extend(v.to_be_bytes()),
                        _ => data.push((v >> 8) as u8),
                    }
                }
            }
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        out
    }

    pub fn png(size: Size) -> Vec<u8> {
        png_of(size, ColorType::Rgb, BitDepth::Eight, 0)
    }

    /// The same PNG with these parts behind its header, and bytes behind its end.
    pub fn with_extras(png: &[u8], parts: &[(&[u8; 4], &[u8])], behind: &[u8]) -> Vec<u8> {
        let header = 8 + 25;
        let mut out = png[..header].to_vec();
        for (name, data) in parts {
            let mut crc = flate2::Crc::new();
            crc.update(*name);
            crc.update(data);
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(*name);
            out.extend(*data);
            out.extend(crc.sum().to_be_bytes());
        }
        out.extend(&png[header..]);
        out.extend(behind);
        out
    }

    const SIZE: Size = (48, 32);

    #[test]
    fn nothing_but_the_pixels_comes_through() {
        let bare = png(SIZE);
        let parts: [(&[u8; 4], &[u8]); 5] = [
            (b"tEXt", b"Software\0Text of a made-up program"),
            (b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<xmp>made-up xmp</xmp>"),
            (b"eXIf", b"II*\0\x08\0\0\0made-up camera and owner"),
            (b"iCCP", b"made-up profile\0\0not even packed"),
            (b"caBX", b"jumb c2pa: a made-up origin mark"),
        ];
        let behind = b"and more behind the end";
        let marked = with_extras(&bare, &parts, behind);
        let made = webp(&marked, SIZE).unwrap();
        assert_eq!(made, webp(&bare, SIZE).unwrap());
        for (name, data) in parts
            .iter()
            .map(|p| (&p.0[..], p.1))
            .chain([(&b"IEND"[..], &behind[..])])
        {
            let found = |piece: &[u8]| made.windows(piece.len()).any(|w| w == piece);
            assert!(!found(name));
            assert!(!data.windows(4).any(found), "{}", String::from_utf8_lossy(name));
        }
        assert_eq!(plain(&made), Ok(SIZE));
        // and it is the picture: read back, it is close to what went in
        let (back, first) = (
            webp::Decoder::new(&made).decode().unwrap(),
            pixels(&bare, SIZE).unwrap(),
        );
        let off: u64 = back
            .iter()
            .zip(&first)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        assert!(
            back.len() == first.len() && off / (first.len() as u64) < 8,
            "{off}"
        );
        assert_eq!(
            made.len(),
            20 + u32::from_le_bytes(made[16..20].try_into().unwrap()).next_multiple_of(2) as usize
        );
    }

    #[test]
    fn every_kind_of_png_gives_the_same_picture() {
        use BitDepth::{Eight, Sixteen};
        use ColorType::{Grayscale, GrayscaleAlpha, Indexed, Rgb, Rgba};
        let want = pixels(&png(SIZE), SIZE).unwrap();
        assert_eq!(want.len(), (SIZE.0 * SIZE.1 * 3) as usize);
        assert_eq!(want[3..6], [3, 3, 3]);
        for (color, depth) in [
            (Rgb, Sixteen),
            (Rgba, Eight),
            (Rgba, Sixteen),
            (Grayscale, Eight),
            (Grayscale, Sixteen),
            (GrayscaleAlpha, Eight),
            (GrayscaleAlpha, Sixteen),
            (Indexed, Eight),
        ] {
            let png = png_of(SIZE, color, depth, u16::MAX);
            assert!(pixels(&png, SIZE).unwrap() == want, "{color:?} {depth:?}");
        }
    }

    #[test]
    fn what_is_no_whole_opaque_png_of_the_size_is_refused() {
        let good = png(SIZE);
        let says = |png: &[u8], why: &str| {
            let said = webp(png, SIZE).unwrap_err();
            assert!(said.contains(why), "{said}");
        };
        says(&png((48, 33)), "is 48x33, and it must be exactly 48x32");
        says(
            &png_of(SIZE, ColorType::Rgba, BitDepth::Eight, 0xfefe),
            "see-through",
        );
        // a transparent colour in the palette is transparency too
        let palette = png_of(SIZE, ColorType::Indexed, BitDepth::Eight, 0);
        let at = palette.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
        let clear = with_extras(&palette[at - 25 - 8..], &[(b"tRNS", &[0])], b"");
        says(&[&palette[..at], &clear[25 + 8..]].concat(), "see-through");
        says(&good[..good.len() / 2], "cannot be read");
        says(b"\xff\xd8\xff\xe0 a photo", "cannot be read");
    }

    #[test]
    fn only_a_plain_picture_passes() {
        let good = webp(&png(SIZE), SIZE).unwrap();
        let sized = |mut bytes: Vec<u8>| {
            let n = bytes.len() as u32 - 8;
            bytes[4..8].copy_from_slice(&n.to_le_bytes());
            bytes
        };
        let says = |bytes: &[u8], why: &str| {
            let said = plain(bytes).unwrap_err();
            assert!(said.contains(why), "{said}");
        };
        says(&[&good[..], b"x"].concat(), "behind the picture");
        // a further part, with the size of the file put right
        for name in [b"EXIF", b"XMP ", b"C2PA", b"huh?"] {
            let more = [&good[..], name, &4u32.to_le_bytes(), b"mark"].concat();
            says(&sized(more), "behind the picture");
        }
        for name in [b"VP8X", b"VP8L", b"ICCP", b"ANIM"] {
            let first = [&good[..12], name, &4u32.to_le_bytes(), b"mark", &good[12..]].concat();
            says(&sized(first), "holds the part");
        }
        says(&good[..good.len() - 2], "cut off");
        says(b"RIFF", "not a WebP");
        let mut short = good.clone();
        short[4] -= 2;
        says(&short, "behind the picture");
        // the picture's part one byte shorter than what stands there: the last byte is padding, which has to be 0
        let size = u32::from_le_bytes([good[16], good[17], good[18], good[19]]);
        let mut padded = good.clone();
        padded[16..20].copy_from_slice(&(size - 1 + size % 2).to_le_bytes());
        *padded.last_mut().unwrap() = 1;
        says(&padded, "behind the picture");
        let mut odd = good.clone();
        odd[23] = 0;
        says(&odd, "whole picture");
    }
}
