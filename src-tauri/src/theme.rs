use crate::models::ThemePalette;
use image::GenericImageView;
use std::path::Path;

/// Extract a Mochy Ext-style translucent wallpaper-matched palette from a local image file.
pub fn extract_palette_from_file(path: &str) -> Result<ThemePalette, String> {
    let img = image::open(Path::new(path)).map_err(|e| format!("Failed to open image: {e}"))?;
    let small = img.thumbnail(64, 64);

    let mut r_sum: u64 = 0;
    let mut g_sum: u64 = 0;
    let mut b_sum: u64 = 0;
    let mut count: u64 = 0;

    // Track most vibrant pixel for accent color
    let mut best_accent = (203u8, 166u8, 247u8);
    let mut best_score: f32 = 0.0;

    for (_, _, px) in small.pixels() {
        let [r, g, b, a] = px.0;
        if a < 128 {
            continue;
        }
        r_sum += r as u64;
        g_sum += g as u64;
        b_sum += b as u64;
        count += 1;

        let max_c = r.max(g).max(b) as f32 / 255.0;
        let min_c = r.min(g).min(b) as f32 / 255.0;
        let sat = if max_c > 0.0 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        let lum = 0.2126 * (r as f32) + 0.7152 * (g as f32) + 0.0722 * (b as f32);
        // Prefer saturated colors that are neither too dark nor washed-out white
        let lum_weight = if lum > 70.0 && lum < 225.0 { 1.0 } else { 0.35 };
        let score = sat * lum_weight * (0.5 + max_c * 0.5);
        if score > best_score {
            best_score = score;
            best_accent = (r, g, b);
        }
    }

    if count == 0 {
        return Ok(ThemePalette::default());
    }

    let avg_r = (r_sum / count) as u8;
    let avg_g = (g_sum / count) as u8;
    let avg_b = (b_sum / count) as u8;

    // Darken average color for deep translucent glass surfaces
    let bg_r = ((avg_r as f32) * 0.16).clamp(10.0, 36.0) as u8;
    let bg_g = ((avg_g as f32) * 0.16).clamp(11.0, 38.0) as u8;
    let bg_b = ((avg_b as f32) * 0.18).clamp(15.0, 46.0) as u8;

    let surf_r = ((avg_r as f32) * 0.28).clamp(18.0, 62.0) as u8;
    let surf_g = ((avg_g as f32) * 0.28).clamp(20.0, 64.0) as u8;
    let surf_b = ((avg_b as f32) * 0.30).clamp(26.0, 74.0) as u8;

    let alt_r = surf_r.saturating_add(14);
    let alt_g = surf_g.saturating_add(14);
    let alt_b = surf_b.saturating_add(18);

    // Brighten accent slightly so text/icons remain legible on dark translucent cards
    let acc_r = best_accent.0.max(120);
    let acc_g = best_accent.1.max(110);
    let acc_b = best_accent.2.max(130);

    Ok(ThemePalette {
        bg_primary: format!("#{:02x}{:02x}{:02x}", bg_r, bg_g, bg_b),
        surface: format!("rgba({}, {}, {}, 0.70)", surf_r, surf_g, surf_b),
        surface_alt: format!("rgba({}, {}, {}, 0.62)", alt_r, alt_g, alt_b),
        accent: format!("#{:02x}{:02x}{:02x}", acc_r, acc_g, acc_b),
        accent_soft: format!("rgba({}, {}, {}, 0.24)", acc_r, acc_g, acc_b),
        border: format!("rgba({}, {}, {}, 0.22)", acc_r, acc_g, acc_b),
        text_primary: "#f4f6fb".into(),
        text_secondary: "#b7bfd1".into(),
    })
}
