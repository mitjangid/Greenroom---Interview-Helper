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
            text: [24, 28, 36],
            muted: [90, 98, 112],
            accent: [37, 99, 235],
            border: [205, 212, 222],
            button: [228, 232, 238],
            button_hover: [212, 219, 229],
            active: [190, 205, 230],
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
            bg: [24, 28, 36],
            text: [230, 233, 239],
            muted: [150, 158, 172],
            accent: [79, 140, 255],
            border: [58, 66, 82],
            button: [38, 45, 58],
            button_hover: [52, 62, 80],
            active: [60, 84, 130],
            input_bg: [18, 21, 28],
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
