use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProfileId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SpaceId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId(pub Uuid);

impl ProfileId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl SpaceId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl TabId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    pub data_dir_name: String,
    pub is_incognito: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SpaceAppearance {
    #[default]
    FollowBrowser,
    Light,
    Dark,
}

/// Visual theme for a user-created Space (never generated automatically).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpaceTheme {
    pub name: String,
    pub sidebar_bg: u32,
    pub sidebar_bg_alt: u32,
    pub accent: u32,
    pub surface: u32,
    pub text_primary: u32,
    pub text_muted: u32,
    pub border: u32,
    pub is_dark: bool,
}

impl SpaceTheme {
    pub fn from_accent(name: impl Into<String>, accent: u32) -> Self {
        Self {
            name: name.into(),
            sidebar_bg: 0xF1F3F6FF,
            sidebar_bg_alt: 0xE7EAEFFF,
            accent,
            surface: 0xFFFFFFFF,
            text_primary: 0x181B20FF,
            text_muted: 0x5F6773FF,
            border: 0xD4D9E2FF,
            is_dark: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Space {
    pub id: SpaceId,
    pub profile_id: ProfileId,
    pub name: String,
    /// Icon key resolved through the active icon pack (e.g. "folder", "briefcase", "book").
    pub icon: String,
    pub theme: SpaceTheme,
    #[serde(default)]
    pub appearance: SpaceAppearance,
    #[serde(default = "default_archive_secs")]
    pub auto_archive_secs: u64,
}

fn default_archive_secs() -> u64 {
    12 * 3600
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabKind {
    /// Global across the browser for this Profile (monogram/favicon tiles).
    Favorite,
    /// Persistent tab; remembers `pinned_url` separately from `current_url`.
    Pinned,
    /// Ephemeral Today tab eligible for Clear / Auto-Archive.
    Today,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NavState {
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: TabId,
    pub profile_id: ProfileId,
    /// `None` = Global browser view (works with zero Spaces created!).
    pub space_id: Option<SpaceId>,
    pub kind: TabKind,
    /// Anchor URL for Pinned/Favorite tabs so "Reset URL" snaps back.
    pub pinned_url: Option<String>,
    pub current_url: String,
    pub title: String,
    #[serde(default)]
    pub badge_color: u32,
    /// Cached website favicon (strictly separate from browser UI icon pack).
    #[serde(default)]
    pub favicon_data_url: Option<String>,
    /// True until first clicked or after Auto-Sleep discards its WebView2 renderer (0 MB RAM).
    pub is_sleeping: bool,
    pub is_muted: bool,
    #[serde(default)]
    pub distilled: bool,
    pub nav: NavState,
    pub blocked_requests: u64,
    #[serde(default)]
    pub last_accessed_unix: u64,
}

impl Tab {
    pub fn new(
        profile_id: ProfileId,
        space_id: Option<SpaceId>,
        kind: TabKind,
        url: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        let url_str = url.into();
        let title_str = title.into();
        let pinned_url = match kind {
            TabKind::Favorite | TabKind::Pinned => Some(url_str.clone()),
            TabKind::Today => None,
        };
        let badge_color = pick_badge_color(&title_str, &url_str);
        Self {
            id: TabId::new(),
            profile_id,
            space_id,
            kind,
            pinned_url,
            current_url: url_str,
            title: title_str,
            badge_color,
            favicon_data_url: None,
            is_sleeping: true,
            is_muted: false,
            distilled: false,
            nav: NavState::default(),
            blocked_requests: 0,
            last_accessed_unix: 0,
        }
    }

    pub fn is_away_from_pin(&self) -> bool {
        match &self.pinned_url {
            Some(pin) => pin != &self.current_url,
            None => false,
        }
    }

    pub fn monogram(&self) -> String {
        let src = if !self.title.trim().is_empty()
            && !self.title.starts_with("http")
            && !self.title.starts_with("sara://")
        {
            self.title.as_str()
        } else {
            self.current_url
                .strip_prefix("https://")
                .or_else(|| self.current_url.strip_prefix("http://"))
                .or_else(|| self.current_url.strip_prefix("sara://"))
                .unwrap_or(&self.current_url)
                .trim_start_matches("www.")
        };
        src.chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "S".to_string())
    }

    pub fn effective_badge_color(&self) -> u32 {
        if self.badge_color != 0 {
            self.badge_color
        } else {
            pick_badge_color(&self.title, &self.current_url)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: Uuid,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub created_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentlyClosedTab {
    pub url: String,
    pub title: String,
    pub space_id: Option<SpaceId>,
    pub kind: TabKind,
    pub closed_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub id: Uuid,
    pub url: String,
    pub file_name: String,
    pub path: String,
    pub status: DownloadStatus,
    pub started_unix: u64,
}

/// Curated real-world browser accent palette designed for comfortable reading & scrolling.
pub const SPACE_ACCENT_PRESETS: &[(&str, u32)] = &[
    ("Blue", 0x2563EBFF),
    ("Slate", 0x475569FF),
    ("Teal", 0x0D9488FF),
    ("Emerald", 0x16A34AFF),
    ("Indigo", 0x4F46E5FF),
    ("Rose", 0xE11D48FF),
    ("Amber", 0xD97706FF),
];

/// Curated icon keys available for user-created Spaces (rendered via active icon pack).
pub const SPACE_ICON_PRESETS: &[&str] = &[
    "folder", "briefcase", "book", "home", "code", "compass", "star", "globe", "layers",
    "terminal", "heart", "music",
];

pub fn pick_badge_color(title: &str, url: &str) -> u32 {
    const MUTED_BADGES: &[u32] = &[
        0x2563EBFF,
        0x0D9488FF,
        0x475569FF,
        0x4F46E5FF,
        0x16A34AFF,
        0xBE123CFF,
    ];
    let mut hash: usize = 0;
    for b in url.bytes().chain(title.bytes()) {
        hash = hash.wrapping_mul(31).wrapping_add(b as usize);
    }
    MUTED_BADGES[hash % MUTED_BADGES.len()]
}
