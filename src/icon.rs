use tray_icon::Icon;

const SIZE: u32 = 32;

fn build_icon(bg: [u8; 3], fg: [u8; 3]) -> Icon {
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = (SIZE as f32 - 1.0) * 0.5;
    let outer_r = 14.5_f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = x as f32;
            let fy = y as f32;
            let dx = fx - center;
            let dy = fy - center;
            let dist = (dx * dx + dy * dy).sqrt();

            // Anti-aliased circular badge
            let bg_alpha = (outer_r + 0.7 - dist).clamp(0.0, 1.0);
            if bg_alpha <= 0.0 {
                continue;
            }

            // Speaker body on the left half + two concentric sound wave arcs on the right
            let in_speaker_box = (8.0..=12.5).contains(&fx) && (12.0..=19.0).contains(&fy);
            let in_speaker_cone = (12.5..=17.0).contains(&fx) && {
                let spread = (fx - 12.5) * 0.78 + 3.5;
                (fy - center).abs() <= spread
            };

            let wave_dx = fx - 16.5;
            let wave_dy = fy - center;
            let wave_r = (wave_dx * wave_dx + wave_dy * wave_dy).sqrt();
            let on_right_cone = wave_dx > 1.2 && wave_dy.abs() <= wave_dx * 1.15;
            let arc1 = on_right_cone && (wave_r - 4.8).abs() <= 1.05;
            let arc2 = on_right_cone && (wave_r - 8.2).abs() <= 1.05;

            let is_fg = in_speaker_box || in_speaker_cone || arc1 || arc2;
            let color = if is_fg { fg } else { bg };

            let idx = ((y * SIZE + x) * 4) as usize;
            rgba[idx] = color[0];
            rgba[idx + 1] = color[1];
            rgba[idx + 2] = color[2];
            rgba[idx + 3] = (bg_alpha * 255.0).round() as u8;
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE).expect("valid 32x32 RGBA icon")
}

pub fn active_icon() -> Icon {
    // Deep teal badge with crisp off-white glyph
    build_icon([16, 148, 136], [244, 251, 250])
}

pub fn paused_icon() -> Icon {
    // Muted slate badge with dim glyph
    build_icon([95, 102, 112], [210, 214, 220])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_active_and_paused_icons() {
        let _ = active_icon();
        let _ = paused_icon();
    }
}
