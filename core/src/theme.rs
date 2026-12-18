//! Theme palettes and contrast checks.
//! The UI uses these colors for the dark, light, and high-contrast themes.
//! WCAG contrast ratio target: 4.5:1 or more for text.

pub const THEMES: [&str; 3] = ["dark", "light", "high-contrast"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub accent: [u8; 3],
    pub border: [u8; 3],
    pub button: [u8; 3],
    pub button_hover: [u8; 3],
    pub active: [u8; 3],
    pub input_bg: [u8; 3],
}

/// Return the palette for a theme name. Unknown names use the dark theme.
pub fn palette(theme: &str) -> Palette {
    match theme {
        "light" => Palette {
            bg: [245, 247, 250],
            text: [22, 27, 38],
            muted: [92, 102, 120],
            accent: [37, 99, 235],
            border: [216, 222, 232],
            button: [233, 237, 244],
            button_hover: [220, 227, 238],
            active: [208, 221, 246],
            input_bg: [255, 255, 255],
        },
        "high-contrast" => Palette {
            bg: [0, 0, 0],
            text: [255, 255, 255],
            muted: [225, 225, 225],
            accent: [255, 220, 0],
            border: [255, 255, 255],
            button: [20, 20, 20],
            button_hover: [60, 60, 60],
            active: [90, 80, 0],
            input_bg: [10, 10, 10],
        },
        _ => Palette {
            bg: [14, 17, 23],
            text: [235, 239, 246],
            muted: [152, 163, 184],
            accent: [122, 166, 255],
            border: [45, 54, 72],
            button: [31, 38, 51],
            button_hover: [42, 51, 68],
            active: [38, 56, 94],
            input_bg: [11, 14, 20],
        },
    }
}

fn channel_luminance(value: u8) -> f64 {
    let c = value as f64 / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative luminance of an sRGB color (0.0 to 1.0).
pub fn relative_luminance(rgb: [u8; 3]) -> f64 {
    0.2126 * channel_luminance(rgb[0])
        + 0.7152 * channel_luminance(rgb[1])
        + 0.0722 * channel_luminance(rgb[2])
}

/// WCAG contrast ratio between two colors (1.0 to 21.0).
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (light, dark) = if la >= lb { (la, lb) } else { (lb, la) };
    (light + 0.05) / (dark + 0.05)
}

/// Text/background pairs that must meet the 4.5:1 contrast target.
pub fn contrast_pairs(theme: &str) -> Vec<(&'static str, [u8; 3], [u8; 3])> {
    let p = palette(theme);
    vec![
        ("text on background", p.text, p.bg),
        ("muted text on background", p.muted, p.bg),
        ("accent text on background", p.accent, p.bg),
        ("text on button", p.text, p.button),
        ("text on hovered button", p.text, p.button_hover),
        ("text on active button", p.text, p.active),
        ("text on input", p.text, p.input_bg),
        ("muted text on input", p.muted, p.input_bg),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_meet_contrast_target() {
        for theme in THEMES {
            for (name, fg, bg) in contrast_pairs(theme) {
                let ratio = contrast_ratio(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{theme}: {name} contrast {ratio:.2} is below 4.5"
                );
            }
        }
    }

    #[test]
    fn contrast_ratio_known_values() {
        assert!((contrast_ratio([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
        assert!((contrast_ratio([10, 10, 10], [10, 10, 10]) - 1.0).abs() < 0.001);
    }

    #[test]
    fn unknown_theme_uses_dark_palette() {
        assert_eq!(palette("neon"), palette("dark"));
        assert_eq!(palette("light").bg, [245, 247, 250]);
        assert_eq!(palette("high-contrast").bg, [0, 0, 0]);
    }
}
