use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use spark_glass::GlassPreset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiStyle {
    #[default]
    Classic,
    Glass,
}

impl UiStyle {
    pub const ALL: [UiStyle; 2] = [Self::Classic, Self::Glass];
}

impl fmt::Display for UiStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Classic => f.write_str("Classic"),
            Self::Glass => f.write_str("Liquid Glass"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GlassAppearance {
    #[default]
    Dark,
    Light,
}

impl GlassAppearance {
    pub const ALL: [GlassAppearance; 2] = [Self::Dark, Self::Light];

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

impl fmt::Display for GlassAppearance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dark => f.write_str("Dark"),
            Self::Light => f.write_str("Light"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoosicGlassProfile {
    GoosicShell,
    GoosicClear,
    GoosicStacked,
    GoosicSidebar,
}

impl GoosicGlassProfile {
    pub const ALL: [GoosicGlassProfile; 4] = [
        Self::GoosicShell,
        Self::GoosicClear,
        Self::GoosicStacked,
        Self::GoosicSidebar,
    ];

    pub fn short_label(self) -> &'static str {
        match self {
            Self::GoosicShell => "Shell",
            Self::GoosicClear => "Clear",
            Self::GoosicStacked => "Stacked",
            Self::GoosicSidebar => "Sidebar",
        }
    }
}

impl fmt::Display for GoosicGlassProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GoosicShell => f.write_str("Goosic Shell"),
            Self::GoosicClear => f.write_str("Goosic Clear"),
            Self::GoosicStacked => f.write_str("Goosic Stacked"),
            Self::GoosicSidebar => f.write_str("Goosic Sidebar"),
        }
    }
}

/// Serde-friendly mirror of all 12 production `spark_glass::GlassPreset` variants
/// copied from GoosicReborn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GlassPresetChoice {
    #[default]
    Card,
    PlayerPill,
    PlayerStacked,
    SearchPill,
    SegmentedPill,
    Capsule,
    Circle,
    ClearCapsule,
    ClearCircle,
    Sidebar,
    SidebarOverlay,
    SidePanel,
}

impl GlassPresetChoice {
    pub const ALL: [GlassPresetChoice; 12] = [
        Self::Card,
        Self::PlayerPill,
        Self::PlayerStacked,
        Self::SearchPill,
        Self::SegmentedPill,
        Self::Capsule,
        Self::Circle,
        Self::ClearCapsule,
        Self::ClearCircle,
        Self::Sidebar,
        Self::SidebarOverlay,
        Self::SidePanel,
    ];

    pub fn to_spark_preset(self) -> GlassPreset {
        match self {
            Self::Card => GlassPreset::Card,
            Self::PlayerPill => GlassPreset::PlayerPill,
            Self::PlayerStacked => GlassPreset::PlayerStacked,
            Self::SearchPill => GlassPreset::SearchPill,
            Self::SegmentedPill => GlassPreset::SegmentedPill,
            Self::Capsule => GlassPreset::Capsule,
            Self::Circle => GlassPreset::Circle,
            Self::ClearCapsule => GlassPreset::ClearCapsule,
            Self::ClearCircle => GlassPreset::ClearCircle,
            Self::Sidebar => GlassPreset::Sidebar,
            Self::SidebarOverlay => GlassPreset::SidebarOverlay,
            Self::SidePanel => GlassPreset::SidePanel,
        }
    }

    pub fn from_spark_preset(preset: GlassPreset) -> Self {
        match preset {
            GlassPreset::Card => Self::Card,
            GlassPreset::PlayerPill => Self::PlayerPill,
            GlassPreset::PlayerStacked => Self::PlayerStacked,
            GlassPreset::SearchPill => Self::SearchPill,
            GlassPreset::SegmentedPill => Self::SegmentedPill,
            GlassPreset::Capsule => Self::Capsule,
            GlassPreset::Circle => Self::Circle,
            GlassPreset::ClearCapsule => Self::ClearCapsule,
            GlassPreset::ClearCircle => Self::ClearCircle,
            GlassPreset::Sidebar => Self::Sidebar,
            GlassPreset::SidebarOverlay => Self::SidebarOverlay,
            GlassPreset::SidePanel => Self::SidePanel,
        }
    }
}

impl fmt::Display for GlassPresetChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.to_spark_preset().label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GlassBackdropStyle {
    #[default]
    AuroraHills,
    MidnightMesh,
    KeyboardRgbAura,
    SlateMinimal,
}

impl GlassBackdropStyle {
    pub const ALL: [GlassBackdropStyle; 4] = [
        Self::AuroraHills,
        Self::MidnightMesh,
        Self::KeyboardRgbAura,
        Self::SlateMinimal,
    ];
}

impl fmt::Display for GlassBackdropStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuroraHills => f.write_str("Aurora Hills"),
            Self::MidnightMesh => f.write_str("Midnight Mesh"),
            Self::KeyboardRgbAura => f.write_str("Keyboard RGB Aura"),
            Self::SlateMinimal => f.write_str("Slate Minimal"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiSettings {
    pub ui_style: UiStyle,
    pub glass_appearance: GlassAppearance,
    pub glass_profile: Option<GoosicGlassProfile>,
    pub panel_preset: GlassPresetChoice,
    pub control_preset: GlassPresetChoice,
    pub glass_tint: f32,
    pub backdrop: GlassBackdropStyle,
    pub optical_refraction: bool,
    pub reduced_transparency: bool,
}

impl Default for GuiSettings {
    fn default() -> Self {
        Self {
            ui_style: UiStyle::Classic,
            glass_appearance: GlassAppearance::Dark,
            glass_profile: Some(GoosicGlassProfile::GoosicShell),
            panel_preset: GlassPresetChoice::Card,
            control_preset: GlassPresetChoice::Capsule,
            glass_tint: 1.0,
            backdrop: GlassBackdropStyle::AuroraHills,
            optical_refraction: true,
            reduced_transparency: false,
        }
    }
}

impl GuiSettings {
    pub fn apply_goosic_profile(&mut self, profile: GoosicGlassProfile) {
        self.glass_profile = Some(profile);
        self.glass_appearance = GlassAppearance::Dark;
        match profile {
            GoosicGlassProfile::GoosicShell => {
                self.panel_preset = GlassPresetChoice::Card;
                self.control_preset = GlassPresetChoice::Capsule;
                self.glass_tint = 1.0;
            }
            GoosicGlassProfile::GoosicClear => {
                self.panel_preset = GlassPresetChoice::ClearCapsule;
                self.control_preset = GlassPresetChoice::ClearCircle;
                self.glass_tint = 0.0;
            }
            GoosicGlassProfile::GoosicStacked => {
                self.panel_preset = GlassPresetChoice::PlayerStacked;
                self.control_preset = GlassPresetChoice::SegmentedPill;
                self.glass_tint = 0.80;
            }
            GoosicGlassProfile::GoosicSidebar => {
                self.panel_preset = GlassPresetChoice::SidebarOverlay;
                self.control_preset = GlassPresetChoice::SearchPill;
                self.glass_tint = 0.90;
            }
        }
    }

    pub fn sanitized(mut self) -> Self {
        self.glass_tint = if self.glass_tint.is_finite() {
            self.glass_tint.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    pub fn is_glass(&self) -> bool {
        self.ui_style == UiStyle::Glass
    }

    pub fn is_dark_glass(&self) -> bool {
        self.ui_style == UiStyle::Glass && self.glass_appearance.is_dark()
    }

    pub fn load() -> Self {
        config_path()
            .map(|path| Self::load_from(&path))
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&raw)
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = config_path() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "could not resolve XDG config directory",
            ));
        };
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let clean = self.clone().sanitized();
        let json = serde_json::to_string_pretty(&clean)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, format!("{json}\n"))?;
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

pub fn config_path() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir).join("tuf-controls/gui.json"));
    }
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".config/tuf-controls/gui.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_via_json_file() {
        let path = std::env::temp_dir().join("tuf_controls_test_gui_settings.json");
        let _ = fs::remove_file(&path);

        let mut settings = GuiSettings {
            ui_style: UiStyle::Glass,
            ..Default::default()
        };
        settings.apply_goosic_profile(GoosicGlassProfile::GoosicStacked);
        settings.backdrop = GlassBackdropStyle::MidnightMesh;
        settings.optical_refraction = false;
        settings.reduced_transparency = true;

        settings.save_to(&path).unwrap();
        let loaded = GuiSettings::load_from(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(loaded, settings);
    }

    #[test]
    fn missing_or_invalid_settings_fall_back_to_default() {
        let missing = std::env::temp_dir().join("tuf_controls_test_missing_gui.json");
        let _ = fs::remove_file(&missing);
        assert_eq!(GuiSettings::load_from(&missing), GuiSettings::default());

        let invalid = std::env::temp_dir().join("tuf_controls_test_invalid_gui.json");
        fs::write(&invalid, "{not json").unwrap();
        let loaded = GuiSettings::load_from(&invalid);
        let _ = fs::remove_file(&invalid);
        assert_eq!(loaded, GuiSettings::default());
    }

    #[test]
    fn tint_is_clamped_and_sanitized_from_nan_or_out_of_range() {
        let high = GuiSettings {
            glass_tint: 4.5,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(high.glass_tint, 1.0);

        let low = GuiSettings {
            glass_tint: -2.0,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(low.glass_tint, 0.0);

        let nan = GuiSettings {
            glass_tint: f32::NAN,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(nan.glass_tint, 1.0);
    }

    #[test]
    fn all_twelve_glass_presets_round_trip_with_spark_glass() {
        assert_eq!(GlassPresetChoice::ALL.len(), GlassPreset::ALL.len());
        for spark in GlassPreset::ALL {
            let choice = GlassPresetChoice::from_spark_preset(spark);
            assert_eq!(choice.to_spark_preset(), spark);
            assert_eq!(choice.to_string(), spark.label());
        }
    }

    #[test]
    fn goosic_profiles_apply_expected_presets_and_tint() {
        let mut s = GuiSettings::default();

        s.apply_goosic_profile(GoosicGlassProfile::GoosicShell);
        assert_eq!(s.panel_preset, GlassPresetChoice::Card);
        assert_eq!(s.control_preset, GlassPresetChoice::Capsule);
        assert_eq!(s.glass_tint, 1.0);

        s.apply_goosic_profile(GoosicGlassProfile::GoosicClear);
        assert_eq!(s.panel_preset, GlassPresetChoice::ClearCapsule);
        assert_eq!(s.control_preset, GlassPresetChoice::ClearCircle);
        assert_eq!(s.glass_tint, 0.0);

        s.apply_goosic_profile(GoosicGlassProfile::GoosicStacked);
        assert_eq!(s.panel_preset, GlassPresetChoice::PlayerStacked);
        assert_eq!(s.control_preset, GlassPresetChoice::SegmentedPill);
        assert_eq!(s.glass_tint, 0.80);

        s.apply_goosic_profile(GoosicGlassProfile::GoosicSidebar);
        assert_eq!(s.panel_preset, GlassPresetChoice::SidebarOverlay);
        assert_eq!(s.control_preset, GlassPresetChoice::SearchPill);
        assert_eq!(s.glass_tint, 0.90);
    }
}
