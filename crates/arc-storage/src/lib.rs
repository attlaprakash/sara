pub mod importer;

use std::path::{Path, PathBuf};

use anyhow::Context;
use arc_boosts::BoostStore;
use arc_core::{
    Bookmark, BrowserSettings, DownloadEntry, RecentlyClosedTab, SpaceId, TabId, WorkspaceState,
};
use arc_routing::AirTrafficControl;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visit_count: u32,
    pub last_visited_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivedTab {
    pub id: TabId,
    pub space_id: Option<SpaceId>,
    pub url: String,
    pub title: String,
    pub archived_at_unix: u64,
}

/// Sanitized custom icon pack manifest stored safely inside browser state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomIconPack {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    /// Visual stroke weight multiplier (0.7..=1.8).
    pub stroke_width: f32,
    /// Validated & sanitized icon key -> SVG path markup (`d="..."` or safe `<svg>` string).
    pub icons: std::collections::BTreeMap<String, String>,
}

/// Complete serializable snapshot of the browser state (atomic write-then-rename for crash safety).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedState {
    pub schema_version: u32,
    pub workspace: PersistedWorkspace,
    pub settings: BrowserSettings,
    pub history: Vec<HistoryEntry>,
    pub bookmarks: Vec<Bookmark>,
    pub downloads: Vec<DownloadEntry>,
    pub archive: Vec<ArchivedTab>,
    pub routing: AirTrafficControl,
    pub boosts: BoostStore,
    pub custom_icon_packs: Vec<CustomIconPack>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self::new(&WorkspaceState::new_starter())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedWorkspace {
    pub profiles: Vec<arc_core::Profile>,
    pub spaces: Vec<arc_core::Space>,
    pub tabs: Vec<arc_core::Tab>,
    pub recently_closed: Vec<RecentlyClosedTab>,
    /// `None` = Global browser view (zero auto-Spaces!).
    pub active_space_id: Option<SpaceId>,
    pub active_tab_id: Option<TabId>,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub default_search_template: String,
}

impl Default for PersistedWorkspace {
    fn default() -> Self {
        Self::from(&WorkspaceState::new_starter())
    }
}

impl From<&WorkspaceState> for PersistedWorkspace {
    fn from(w: &WorkspaceState) -> Self {
        Self {
            profiles: w.profiles.clone(),
            spaces: w.spaces.clone(),
            tabs: w.tabs.clone(),
            recently_closed: w.recently_closed.clone(),
            active_space_id: w.active_space_id,
            active_tab_id: w.active_tab_id,
            sidebar_open: w.sidebar_open,
            sidebar_width: w.sidebar_width,
            default_search_template: w.default_search_template.clone(),
        }
    }
}

impl PersistedWorkspace {
    pub fn into_runtime(self) -> WorkspaceState {
        // Ensure at least one Default profile exists even if migrating a malformed file.
        let profiles = if self.profiles.is_empty() {
            vec![arc_core::Profile {
                id: arc_core::ProfileId::new(),
                name: "Default".into(),
                data_dir_name: "profile_default".into(),
                is_incognito: false,
            }]
        } else {
            self.profiles
        };

        // Ensure active_space_id only points to an existing user-created Space.
        let active_space_id = self
            .active_space_id
            .filter(|id| self.spaces.iter().any(|s| s.id == *id));

        let active_id = self.active_tab_id;
        let tabs: Vec<_> = self
            .tabs
            .into_iter()
            .map(|mut t| {
                // Zero-RAM Lazy Boot: restore every tab asleep except the active tab.
                t.is_sleeping = Some(t.id) != active_id;
                t.nav = arc_core::NavState::default();
                t
            })
            .collect();

        let fallback_tab = if tabs.is_empty() {
            let mut t = arc_core::Tab::new(
                profiles[0].id,
                None,
                arc_core::TabKind::Today,
                "sara://newtab",
                "New tab",
            );
            t.is_sleeping = false;
            let id = t.id;
            return WorkspaceState {
                profiles,
                spaces: self.spaces,
                tabs: vec![t],
                recently_closed: self.recently_closed,
                active_space_id,
                active_tab_id: Some(id),
                sidebar_open: self.sidebar_open,
                sidebar_width: self.sidebar_width,
                default_search_template: self.default_search_template,
            };
        } else {
            active_id.or_else(|| tabs.first().map(|t| t.id))
        };

        WorkspaceState {
            profiles,
            spaces: self.spaces,
            tabs,
            recently_closed: self.recently_closed,
            active_space_id,
            active_tab_id: fallback_tab,
            sidebar_open: self.sidebar_open,
            sidebar_width: self.sidebar_width,
            default_search_template: self.default_search_template,
        }
    }
}

impl PersistedState {
    pub fn new(workspace: &WorkspaceState) -> Self {
        Self {
            schema_version: 2,
            workspace: workspace.into(),
            settings: BrowserSettings::default(),
            history: Vec::new(),
            bookmarks: Vec::new(),
            downloads: Vec::new(),
            archive: Vec::new(),
            routing: AirTrafficControl::new(),
            boosts: BoostStore::default(),
            custom_icon_packs: Vec::new(),
        }
    }
}

pub struct StateStore {
    path: PathBuf,
}

impl StateStore {
    pub fn new(data_root: &Path) -> Self {
        Self {
            path: data_root.join("state.json"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> anyhow::Result<Option<PersistedState>> {
        if !self.path.exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(&self.path)
            .with_context(|| format!("reading {}", self.path.display()))?;
        let mut state: PersistedState = serde_json::from_str(&raw)
            .with_context(|| format!("parsing {}", self.path.display()))?;
        // Ensure schema v2 forward migration preserves all user prefs safely.
        if state.schema_version < 2 {
            state.schema_version = 2;
        }
        if state.settings.shortcuts.is_empty() {
            state.settings.shortcuts = arc_core::default_shortcuts();
        }
        Ok(Some(state))
    }

    /// Crash-safe atomic save (`write temp -> rename`).
    pub fn save(&self, state: &PersistedState) -> anyhow::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp_path = self.path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(state)?;
        std::fs::write(&tmp_path, bytes)?;
        std::fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }

    /// Exports settings JSON to a portable file.
    pub fn export_settings(&self, settings: &BrowserSettings, dest: &Path) -> anyhow::Result<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(settings)?;
        std::fs::write(dest, bytes)?;
        Ok(())
    }

    /// Imports settings JSON safely.
    pub fn import_settings(&self, src: &Path) -> anyhow::Result<BrowserSettings> {
        let raw = std::fs::read_to_string(src)?;
        let parsed: BrowserSettings = serde_json::from_str(&raw)?;
        Ok(parsed)
    }

    /// Exports bookmarks to standard Netscape HTML format compatible with Chrome/Firefox/Arc.
    pub fn export_bookmarks_html(&self, bookmarks: &[Bookmark], dest: &Path) -> anyhow::Result<()> {
        let mut html = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Sara Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
        );
        for bm in bookmarks {
            let safe_title = bm
                .title
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let safe_url = bm.url.replace('"', "&quot;");
            html.push_str(&format!(
                "    <DT><A HREF=\"{safe_url}\">{safe_title}</A>\n"
            ));
        }
        html.push_str("</DL><p>\n");
        std::fs::write(dest, html)?;
        Ok(())
    }
}
