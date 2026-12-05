//! Selectable colour themes, built on Material Design 3 baseline tonal roles
//! (primary / surface / on-surface / error) mapped onto iced's palette.

use iced::theme::Palette;
use iced::{Color, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    MaterialDark,
    MaterialLight,
    OceanDark,
    OceanLight,
}

impl AppTheme {
    pub const ALL: [AppTheme; 4] = [
        AppTheme::MaterialDark,
        AppTheme::MaterialLight,
        AppTheme::OceanDark,
        AppTheme::OceanLight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AppTheme::MaterialDark => "Material Dark",
            AppTheme::MaterialLight => "Material Light",
            AppTheme::OceanDark => "Ocean Dark",
            AppTheme::OceanLight => "Ocean Light",
        }
    }

    pub fn to_iced(self) -> Theme {
        // (background, on-surface, primary, success, warning, error)
        let (bg, text, primary, success, warning, danger) = match self {
            AppTheme::MaterialDark => (0x141218, 0xE6E0E9, 0xD0BCFF, 0x8FD58B, 0xFFB95C, 0xF2B8B5),
            AppTheme::MaterialLight => (0xFEF7FF, 0x1D1B20, 0x6750A4, 0x2E7D32, 0xB26A00, 0xB3261E),
            AppTheme::OceanDark => (0x0E1514, 0xDDE4E3, 0x4DDADA, 0x8FD58B, 0xFFB95C, 0xFFB4AB),
            AppTheme::OceanLight => (0xF4FBFA, 0x161D1D, 0x006A6A, 0x2E7D32, 0xB26A00, 0xBA1A1A),
        };
        Theme::custom(
            self.label().to_string(),
            Palette {
                background: hex(bg),
                text: hex(text),
                primary: hex(primary),
                success: hex(success),
                warning: hex(warning),
                danger: hex(danger),
            },
        )
    }
}

impl std::fmt::Display for AppTheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

fn hex(rgb: u32) -> Color {
    Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_builds_and_has_a_unique_label() {
        let mut labels: Vec<_> = AppTheme::ALL.iter().map(|t| t.label()).collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), AppTheme::ALL.len());
        for t in AppTheme::ALL {
            let _ = t.to_iced();
        }
    }

    #[test]
    fn serializes_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&AppTheme::OceanLight).unwrap(),
            "\"ocean_light\""
        );
        assert_eq!(
            serde_json::from_str::<AppTheme>("\"material_dark\"").unwrap(),
            AppTheme::MaterialDark
        );
    }
}
