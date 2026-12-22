use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::SpaceId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StartupMode {
    #[default]
    RestoreSession,
    NewTab,
    HomePage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NewTabBehavior {
    #[default]
    SaraNewTab,
    Blank,
    CustomUrl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum InterfaceDensity {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl InterfaceDensity {
    pub fn tab_height(self) -> f32 {
        match self {
            Self::Compact => 34.0,
            Self::Comfortable => 38.0,
            Self::Spacious => 44.0,
        }
    }

    pub fn fav_height(self) -> f32 {
        match self {
            Self::Compact => 46.0,
            Self::Comfortable => 52.0,
            Self::Spacious => 60.0,
        }
    }

    pub fn row_gap(self) -> f32 {
        match self {
            Self::Compact => 2.0,
            Self::Comfortable => 3.0,
            Self::Spacious => 5.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CornerRadius {
    Sharp,
    #[default]
    Balanced,
    Soft,
}

impl CornerRadius {
    pub fn card(self) -> f32 {
        match self {
            Self::Sharp => 6.0,
            Self::Balanced => 12.0,
            Self::Soft => 16.0,
        }
    }

    pub fn control(self) -> f32 {
        match self {
            Self::Sharp => 5.0,
            Self::Balanced => 9.0,
            Self::Soft => 12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    Google,
    Brave,
    Kagi,
    Bing,
}

impl SearchEngine {
    pub const ALL: &[Self] = &[
        Self::DuckDuckGo,
        Self::Google,
        Self::Brave,
        Self::Kagi,
        Self::Bing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Google => "Google",
            Self::Brave => "Brave Search",
            Self::Kagi => "Kagi",
            Self::Bing => "Bing",
        }
    }

    pub fn url_template(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/?q={query}",
            Self::Google => "https://www.google.com/search?q={query}",
            Self::Brave => "https://search.brave.com/search?q={query}",
            Self::Kagi => "https://kagi.com/search?q={query}",
            Self::Bing => "https://www.bing.com/search?q={query}",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NewTabBackground {
    #[default]
    Paper,
    WarmSand,
    SubtleGrid,
    AccentTint,
}

impl NewTabBackground {
    pub fn label(self) -> &'static str {
        match self {
            Self::Paper => "Warm Cotton",
            Self::WarmSand => "Sandalwood",
            Self::SubtleGrid => "Dot Grid",
            Self::AccentTint => "Accent Wash",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NewTabPrefs {
    pub show_search: bool,
    pub show_shortcuts: bool,
    pub show_frequent: bool,
    pub show_clock: bool,
    pub show_kavacha_status: bool,
    pub background: NewTabBackground,
}

impl Default for NewTabPrefs {
    fn default() -> Self {
        Self {
            show_search: true,
            show_shortcuts: true,
            show_frequent: true,
            show_clock: false,
            show_kavacha_status: true,
            background: NewTabBackground::Paper,
        }
    }
}

/// Complete, real, persistently-saved browser settings.
/// Every field uses `#[serde(default)]` so upgrades never destroy user preferences.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserSettings {
    // General
    pub startup_mode: StartupMode,
    pub home_page: String,
    pub new_tab_behavior: NewTabBehavior,
    pub new_tab_custom_url: String,
    pub language: String,

    // Appearance
    pub theme_mode: ThemeMode,
    pub accent_color: u32,
    pub density: InterfaceDensity,
    pub corner_radius: CornerRadius,
    pub sidebar_width: f32,
    pub text_scale: f32,
    pub space_tint_enabled: bool,
    pub animations_enabled: bool,

    // Tabs & Sidebar
    pub sidebar_open: bool,
    pub show_favorites: bool,
    pub show_sleep_button: bool,
    pub auto_archive_secs: u64,
    pub pin_reset_on_click: bool,
    pub auto_hide_topbar: bool,
    pub confirm_space_delete: bool,

    // Spaces
    pub default_space_id: Option<SpaceId>,

    // Icons
    pub active_icon_pack_id: String,

    // Search
    pub search_engine: SearchEngine,
    pub search_suggestions: bool,
    pub clean_copy_url: bool,

    // Privacy & Security
    pub kavacha_enabled: bool,
    pub block_third_party_trackers: bool,
    pub upgrade_https: bool,
    pub send_dnt: bool,

    // Downloads
    pub download_dir: String,
    pub ask_where_to_save: bool,
    pub download_notifications: bool,

    // Accessibility
    pub reduced_motion: bool,
    pub high_contrast: bool,
    pub focus_rings: bool,

    // New Tab
    pub new_tab: NewTabPrefs,

    // Advanced
    pub hardware_accel: bool,
    pub experimental_reader: bool,

    // Keybindings (command_id -> chord like "ctrl+t")
    pub shortcuts: BTreeMap<String, String>,
}

pub fn default_shortcuts() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    m.insert("command_bar".into(), "ctrl+t".into());
    m.insert("focus_url".into(), "ctrl+l".into());
    m.insert("close_tab".into(), "ctrl+w".into());
    m.insert("reload_page".into(), "ctrl+r".into());
    m.insert("toggle_sidebar".into(), "ctrl+s".into());
    m.insert("distill_mode".into(), "ctrl+d".into());
    m.insert("split_view".into(), "ctrl+alt+s".into());
    m.insert("toggle_theme".into(), "ctrl+shift+d".into());
    m.insert("reopen_closed".into(), "ctrl+shift+t".into());
    m.insert("bookmark_page".into(), "ctrl+shift+b".into());
    m.insert("open_settings".into(), "ctrl+,".into());
    m.insert("open_history".into(), "ctrl+h".into());
    m.insert("open_downloads".into(), "ctrl+j".into());
    m.insert("find_in_page".into(), "ctrl+f".into());
    m.insert("toggle_fullscreen".into(), "f11".into());
    m.insert("open_devtools".into(), "f12".into());
    m.insert("clean_copy".into(), "ctrl+shift+c".into());
    m
}

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            startup_mode: StartupMode::RestoreSession,
            home_page: "sara://newtab".into(),
            new_tab_behavior: NewTabBehavior::SaraNewTab,
            new_tab_custom_url: "https://duckduckgo.com".into(),
            language: "English".into(),

            theme_mode: ThemeMode::Light,
            accent_color: 0x2563EBFF, // Classic Browser Blue
            density: InterfaceDensity::Comfortable,
            corner_radius: CornerRadius::Balanced,
            sidebar_width: 264.0,
            text_scale: 1.0,
            space_tint_enabled: true,
            animations_enabled: true,

            sidebar_open: true,
            show_favorites: true,
            show_sleep_button: true,
            auto_archive_secs: 12 * 3600,
            pin_reset_on_click: true,
            auto_hide_topbar: true,
            confirm_space_delete: true,

            default_space_id: None,

            active_icon_pack_id: "lucide".into(),

            search_engine: SearchEngine::DuckDuckGo,
            search_suggestions: true,
            clean_copy_url: true,

            kavacha_enabled: true,
            block_third_party_trackers: true,
            upgrade_https: true,
            send_dnt: true,

            download_dir: String::new(),
            ask_where_to_save: false,
            download_notifications: true,

            reduced_motion: false,
            high_contrast: false,
            focus_rings: true,

            new_tab: NewTabPrefs::default(),

            hardware_accel: true,
            experimental_reader: true,

            shortcuts: default_shortcuts(),
        }
    }
}

impl BrowserSettings {
    pub fn shortcut(&self, cmd_id: &str) -> &str {
        self.shortcuts
            .get(cmd_id)
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn new_tab_target_url(&self) -> String {
        match self.new_tab_behavior {
            NewTabBehavior::SaraNewTab => "sara://newtab".to_string(),
            NewTabBehavior::Blank => "about:blank".to_string(),
            NewTabBehavior::CustomUrl => {
                if self.new_tab_custom_url.trim().is_empty() {
                    "sara://newtab".to_string()
                } else {
                    self.new_tab_custom_url.trim().to_string()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcuts_cover_core_browser_actions() {
        let s = default_shortcuts();
        assert_eq!(s.get("command_bar").map(String::as_str), Some("ctrl+t"));
        assert_eq!(s.get("focus_url").map(String::as_str), Some("ctrl+l"));
        assert_eq!(s.get("close_tab").map(String::as_str), Some("ctrl+w"));
        assert_eq!(s.get("reload_page").map(String::as_str), Some("ctrl+r"));
        assert_eq!(s.get("toggle_sidebar").map(String::as_str), Some("ctrl+s"));
        assert_eq!(BrowserSettings::default().accent_color, 0x2563EBFF);
    }
}
