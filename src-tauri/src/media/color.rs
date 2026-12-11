use image::{imageops::FilterType, GenericImageView};

/// Extracts a vibrant, high-legibility `#RRGGBB` accent color from album art image bytes.
/// Downsamples to `24x24` for near-zero CPU cost and ensures luminance stays legible over games.
pub fn extract_accent_color_hex(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }

    let img = image::load_from_memory(bytes).ok()?;
    let small = img.resize_exact(24, 24, FilterType::Triangle);

    let mut best_score = -1.0f32;
    let mut best_hsl: Option<(f32, f32, f32)> = None;
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut count = 0u64;

    for (_, _, rgba) in small.pixels() {
        if rgba[3] < 128 {
            continue;
        }
        let r = rgba[0];
        let g = rgba[1];
        let b = rgba[2];
        sum_r += r as u64;
        sum_g += g as u64;
        sum_b += b as u64;
        count += 1;

        let (h, s, l) = rgb_to_hsl(r, g, b);
        if l < 0.10 || l > 0.94 {
            continue;
        }

        // Favor saturated, mid-luminance hues that represent the cover's dominant accent.
        let lum_weight = 1.0 - (l - 0.52).abs() * 1.4;
        let score = s * s * lum_weight.max(0.15);
        if score > best_score && s > 0.16 {
            best_score = score;
            best_hsl = Some((h, s, l));
        }
    }

    if count == 0 {
        return None;
    }

    let (h, s, l) = best_hsl.unwrap_or_else(|| {
        let avg_r = (sum_r / count) as u8;
        let avg_g = (sum_g / count) as u8;
        let avg_b = (sum_b / count) as u8;
        rgb_to_hsl(avg_r, avg_g, avg_b)
    });

    // Lift lightness into a readable bright range over dark shadows & varied game backgrounds.
    let final_s = if s < 0.12 { 0.0 } else { s.clamp(0.50, 0.88) };
    let final_l = if s < 0.12 {
        0.92
    } else {
        l.clamp(0.66, 0.80)
    };
    let (r, g, b) = hsl_to_rgb(h, final_s, final_l);
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;

    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;

    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }

    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };

    let h = if (max - rf).abs() < f32::EPSILON {
        ((gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }) / 6.0
    } else if (max - gf).abs() < f32::EPSILON {
        ((bf - rf) / d + 2.0) / 6.0
    } else {
        ((rf - gf) / d + 4.0) / 6.0
    };

    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    if s <= 0.0 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return (v, v, v);
    }

    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;

    let r = hue_to_rgb(p, q, h + 1.0 / 3.0);
    let g = hue_to_rgb(p, q, h);
    let b = hue_to_rgb(p, q, h - 1.0 / 3.0);

    (
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 1.0 / 2.0 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgb, RgbImage};
    use std::io::Cursor;

    fn encode_solid_png(r: u8, g: u8, b: u8) -> Vec<u8> {
        let mut img = RgbImage::new(8, 8);
        for px in img.pixels_mut() {
            *px = Rgb([r, g, b]);
        }
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    #[test]
    fn extracts_lifted_vibrant_hex_from_dark_blue_cover() {
        let png = encode_solid_png(15, 45, 120);
        let hex = extract_accent_color_hex(&png).expect("accent color");
        assert!(hex.starts_with('#') && hex.len() == 7);
        // Blue channel should dominate and be bright enough for overlay legibility.
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        assert!(b > r && b >= 180);
    }

    #[test]
    fn handles_monochrome_cover_with_high_contrast_light_gray() {
        let png = encode_solid_png(25, 25, 25);
        let hex = extract_accent_color_hex(&png).expect("mono fallback");
        assert_eq!(hex, "#ebebeb");
    }
}
