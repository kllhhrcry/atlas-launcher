use launcher_domain::GamePalette;

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let mx = rf.max(gf).max(bf);
    let mn = rf.min(gf).min(bf);
    let d = mx - mn;

    let h = if d == 0.0 {
        0.0
    } else if (mx - rf).abs() < f32::EPSILON {
        ((gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }) / 6.0
    } else if (mx - gf).abs() < f32::EPSILON {
        ((bf - rf) / d + 2.0) / 6.0
    } else {
        ((rf - gf) / d + 4.0) / 6.0
    };

    let s = if mx > 0.0 { d / mx } else { 0.0 };
    (h.rem_euclid(1.0), s, mx)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let a = s * l.min(1.0 - l);
    let channel = |n: f32| -> u8 {
        let k = (n + h * 12.0) % 12.0;
        let v = l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [channel(0.0), channel(8.0), channel(4.0)]
}

fn relative_luminance([r, g, b]: [u8; 3]) -> f32 {
    let lin = |c: u8| {
        let x = c as f32 / 255.0;
        if x <= 0.03928 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

fn perceived_luma([r, g, b]: [u8; 3]) -> f32 {
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
}

fn rgb_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Computes WCAG 2.1 contrast ratio between two RGB colors.
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

/// Extracts an adaptive two-tone Glass Dusk accent palette from RGB pixel samples.
///
/// Algorithm (MIT inspired by Yareli0i/glass-dusk):
/// 1. Bucket chromatic pixels (`s >= 0.28`, `v >= 0.28`) into 18 hue bins weighted by `s^2 * v`.
/// 2. Hold winning hue's saturation in `[0.42, 0.68]` and lightness at `0.56` for dark smoky glass.
/// 3. Choose a neighboring second hue `26°..50°` around the wheel toward the secondary art hue
///    (default `+30°`), then binary-search its lightness so both gradient ends match brightness
///    and share the exact same high-contrast foreground ink (`#0c0e14` or `#ffffff`).
pub fn extract_two_tone_palette(pixels: &[[u8; 3]]) -> GamePalette {
    let mut buckets = [[0.0_f32; 4]; 18];

    for &[r, g, b] in pixels {
        let (h, s, v) = rgb_to_hsv(r, g, b);
        if s < 0.28 || v < 0.28 {
            continue;
        }
        let w = s * s * v;
        let idx = ((h * 18.0).floor() as usize) % 18;
        buckets[idx][0] += r as f32 * w;
        buckets[idx][1] += g as f32 * w;
        buckets[idx][2] += b as f32 * w;
        buckets[idx][3] += w;
    }

    let mut ranked: Vec<[f32; 4]> = buckets.into_iter().filter(|b| b[3] > 0.0).collect();
    ranked.sort_by(|a, b| b[3].total_cmp(&a[3]));

    let Some(best) = ranked.first().copied() else {
        return GamePalette::default();
    };

    let hsv_of = |b: [f32; 4]| {
        rgb_to_hsv(
            (b[0] / b[3]).round() as u8,
            (b[1] / b[3]).round() as u8,
            (b[2] / b[3]).round() as u8,
        )
    };

    let (h, s, _) = hsv_of(best);
    let sat = s.clamp(0.42, 0.68);
    let rgb1 = hsl_to_rgb(h, sat, 0.56);
    let target_luma = perceived_luma(rgb1);

    let turn = |hue: f32| ((hue - h + 1.5).rem_euclid(1.0)) - 0.5;
    let secondary = ranked
        .iter()
        .skip(1)
        .find(|b| b[3] > best[3] * 0.12 && turn(hsv_of(**b).0).abs() > 0.06)
        .copied();
    let way = secondary.map(|b| turn(hsv_of(b).0)).unwrap_or(1.0 / 12.0);
    let step = way.abs().clamp(0.072, 0.139);
    let h2 = (h + way.signum() * step).rem_euclid(1.0);

    let mut lo = 0.30_f32;
    let mut hi = 0.76_f32;
    let mut rgb2 = rgb1;
    for _ in 0..10 {
        let mid = (lo + hi) * 0.5;
        rgb2 = hsl_to_rgb(h2, sat, mid);
        if perceived_luma(rgb2) < target_luma {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let dark_ink = [12, 14, 20];
    let light_ink = [255, 255, 255];
    let ink_hex = if contrast_ratio(rgb1, dark_ink) >= contrast_ratio(rgb1, light_ink) {
        "#0c0e14"
    } else {
        "#ffffff"
    };

    GamePalette {
        accent: rgb_hex(rgb1),
        accent_secondary: rgb_hex(rgb2),
        accent_ink: ink_hex.into(),
        ambient_rgb: format!("{}, {}, {}", rgb1[0], rgb1[1], rgb1[2]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monochrome_falls_back_to_default_house_palette() {
        let gray = vec![[20, 20, 20], [120, 120, 120], [230, 230, 230]];
        let p = extract_two_tone_palette(&gray);
        assert_eq!(p, GamePalette::default());
    }

    #[test]
    fn vivid_cyberpunk_yellow_extracts_dark_ink_two_tone_palette() {
        let pixels = vec![[245, 230, 30]; 64];
        let p = extract_two_tone_palette(&pixels);
        assert_eq!(p.accent_ink, "#0c0e14");
        assert_ne!(p.accent, p.accent_secondary);
        assert!(p.accent.starts_with('#') && p.accent.len() == 7);
    }

    #[test]
    fn deep_crimson_and_amber_produces_neighboring_warm_pair() {
        let mut pixels = vec![[215, 55, 48]; 50];
        pixels.extend(vec![[235, 165, 40]; 20]);
        let p = extract_two_tone_palette(&pixels);
        assert_ne!(p.accent, p.accent_secondary);
        assert!(!p.ambient_rgb.is_empty());
    }
}
