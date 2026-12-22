use crate::model::{
    Profile, ProfileId, RecentlyClosedTab, Space, SpaceAppearance, SpaceId, SpaceTheme, Tab,
    TabId, TabKind,
};
use crate::url_util::normalize_or_search_url;

/// Central Sara workspace state.
/// Strict requirement: **ZERO Spaces are ever automatically created.**
/// `active_space_id == None` represents the Global browser view, which works completely
/// independently of user-created Spaces.
#[derive(Debug, Clone)]
pub struct WorkspaceState {
    pub profiles: Vec<Profile>,
    pub spaces: Vec<Space>,
    pub tabs: Vec<Tab>,
    pub recently_closed: Vec<RecentlyClosedTab>,
    /// `None` = Global browser view (default on fresh install, zero Spaces).
    pub active_space_id: Option<SpaceId>,
    pub active_tab_id: Option<TabId>,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub default_search_template: String,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self::new_starter()
    }
}

impl WorkspaceState {
    /// Fresh installation state:
    /// - Single Default profile
    /// - **ZERO auto-generated Spaces**
    /// - One clean `sara://newtab` tab in the Global browser view
    pub fn new_starter() -> Self {
        let default_profile = Profile {
            id: ProfileId::new(),
            name: "Default".into(),
            data_dir_name: "profile_default".into(),
            is_incognito: false,
        };

        let mut start_tab = Tab::new(
            default_profile.id,
            None,
            TabKind::Today,
            "sara://newtab",
            "New tab",
        );
        start_tab.is_sleeping = false;
        let initial_tab_id = start_tab.id;

        Self {
            profiles: vec![default_profile],
            spaces: Vec::new(),
            tabs: vec![start_tab],
            recently_closed: Vec::new(),
            active_space_id: None,
            active_tab_id: Some(initial_tab_id),
            sidebar_open: true,
            sidebar_width: 264.0,
            default_search_template: "https://duckduckgo.com/?q={query}".into(),
        }
    }

    pub fn active_space(&self) -> Option<&Space> {
        let sid = self.active_space_id?;
        self.spaces.iter().find(|s| s.id == sid)
    }

    pub fn active_profile(&self) -> &Profile {
        let profile_id = self
            .active_space()
            .map(|s| s.profile_id)
            .unwrap_or(self.profiles[0].id);
        self.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .unwrap_or(&self.profiles[0])
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.active_tab_id
            .and_then(|id| self.tabs.iter().find(|t| t.id == id))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_tab_id?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// Global Favorites scoped to active Profile (visible in Global view and all Spaces).
    pub fn favorites_for_active_context(&self) -> Vec<&Tab> {
        let profile_id = self.active_profile().id;
        self.tabs
            .iter()
            .filter(|t| t.kind == TabKind::Favorite && t.profile_id == profile_id)
            .collect()
    }

    /// Pinned tabs in the current view (`None` = Global, `Some(sid)` = that Space).
    pub fn pinned_for_active_context(&self) -> Vec<&Tab> {
        let target_space = self.active_space_id;
        self.tabs
            .iter()
            .filter(|t| t.kind == TabKind::Pinned && t.space_id == target_space)
            .collect()
    }

    /// Today tabs in the current view (`None` = Global, `Some(sid)` = that Space).
    pub fn today_for_active_context(&self) -> Vec<&Tab> {
        let target_space = self.active_space_id;
        self.tabs
            .iter()
            .filter(|t| t.kind == TabKind::Today && t.space_id == target_space)
            .collect()
    }

    /// Explicitly creates a Space when the user chooses **Create Space**.
    pub fn create_space(
        &mut self,
        name: impl Into<String>,
        icon: impl Into<String>,
        accent: u32,
        appearance: SpaceAppearance,
    ) -> SpaceId {
        let clean_name = name.into().trim().to_string();
        let final_name = if clean_name.is_empty() {
            "Untitled".to_string()
        } else {
            clean_name
        };
        let profile_id = self.profiles[0].id;
        let id = SpaceId::new();
        self.spaces.push(Space {
            id,
            profile_id,
            name: final_name.clone(),
            icon: icon.into(),
            theme: SpaceTheme::from_accent(final_name, accent),
            appearance,
            auto_archive_secs: 12 * 3600,
        });
        id
    }

    /// Updates an existing Space's name, icon, accent color, and appearance preference.
    pub fn update_space(
        &mut self,
        space_id: SpaceId,
        name: impl Into<String>,
        icon: impl Into<String>,
        accent: u32,
        appearance: SpaceAppearance,
    ) -> bool {
        let Some(space) = self.spaces.iter_mut().find(|s| s.id == space_id) else {
            return false;
        };
        let trimmed = name.into().trim().to_string();
        if !trimmed.is_empty() {
            space.name = trimmed.clone();
            space.theme.name = trimmed;
        }
        space.icon = icon.into();
        space.theme.accent = accent;
        space.appearance = appearance;
        true
    }

    /// Moves a Space left/right (`delta = -1` or `+1`) in the user's ordered list.
    pub fn reorder_space(&mut self, space_id: SpaceId, delta: isize) -> bool {
        let Some(idx) = self.spaces.iter().position(|s| s.id == space_id) else {
            return false;
        };
        let target = idx as isize + delta;
        if target < 0 || target >= self.spaces.len() as isize {
            return false;
        }
        self.spaces.swap(idx, target as usize);
        true
    }

    /// Deletes a Space WITHOUT deleting any tabs, bookmarks, or history.
    /// Any tabs belonging to that Space are safely moved to the Global browser view (`space_id = None`).
    pub fn delete_space(&mut self, space_id: SpaceId) -> bool {
        let Some(pos) = self.spaces.iter().position(|s| s.id == space_id) else {
            return false;
        };
        self.spaces.remove(pos);
        for tab in &mut self.tabs {
            if tab.space_id == Some(space_id) {
                tab.space_id = None;
            }
        }
        if self.active_space_id == Some(space_id) {
            self.active_space_id = None;
        }
        true
    }

    /// Switches to a Space (`Some(id)`) or back to the Global view (`None`).
    pub fn switch_space(&mut self, target: Option<SpaceId>) {
        if let Some(id) = target {
            if !self.spaces.iter().any(|s| s.id == id) {
                return;
            }
        }
        self.active_space_id = target;
        let keep_current = self
            .active_tab()
            .is_some_and(|t| t.space_id == target || t.kind == TabKind::Favorite);
        if !keep_current {
            self.active_tab_id = self
                .tabs
                .iter()
                .find(|t| t.space_id == target && t.kind != TabKind::Favorite)
                .or_else(|| self.tabs.iter().find(|t| t.space_id == target))
                .map(|t| t.id);
            if let Some(id) = self.active_tab_id {
                self.activate_tab(id);
            }
        }
    }

    pub fn move_tab_to_space(&mut self, tab_id: TabId, target_space: Option<SpaceId>) -> bool {
        if let Some(sid) = target_space {
            if !self.spaces.iter().any(|s| s.id == sid) {
                return false;
            }
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.space_id = target_space;
            if tab.kind == TabKind::Favorite && target_space.is_some() {
                tab.kind = TabKind::Pinned;
                tab.pinned_url = Some(tab.current_url.clone());
            }
            return true;
        }
        false
    }

    /// Drag-and-drop tab reorder: moves `dragged_id` to the position of `target_id`.
    pub fn reorder_tab(&mut self, dragged_id: TabId, target_id: TabId) -> bool {
        if dragged_id == target_id {
            return false;
        }
        let Some(from_idx) = self.tabs.iter().position(|t| t.id == dragged_id) else {
            return false;
        };
        let Some(to_idx) = self.tabs.iter().position(|t| t.id == target_id) else {
            return false;
        };
        let target_kind = self.tabs[to_idx].kind;
        let target_space = self.tabs[to_idx].space_id;
        let mut item = self.tabs.remove(from_idx);
        item.kind = target_kind;
        item.space_id = target_space;
        if matches!(target_kind, TabKind::Pinned | TabKind::Favorite) && item.pinned_url.is_none() {
            item.pinned_url = Some(item.current_url.clone());
        }
        let insert_idx = to_idx.min(self.tabs.len());
        self.tabs.insert(insert_idx, item);
        true
    }

    pub fn activate_tab(&mut self, tab_id: TabId) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.is_sleeping = false;
            self.active_tab_id = Some(tab_id);
        }
    }

    pub fn open_tab(&mut self, input: &str, kind: TabKind) -> TabId {
        let url = normalize_or_search_url(input, &self.default_search_template);
        let title = friendly_title(&url);
        let space_id = match kind {
            TabKind::Favorite => None,
            TabKind::Pinned | TabKind::Today => self.active_space_id,
        };
        let profile_id = self.active_profile().id;
        let mut tab = Tab::new(profile_id, space_id, kind, url, title);
        tab.is_sleeping = false;
        let id = tab.id;
        self.tabs.push(tab);
        self.active_tab_id = Some(id);
        id
    }

    pub fn duplicate_tab(&mut self, tab_id: TabId) -> Option<TabId> {
        let src = self.tabs.iter().find(|t| t.id == tab_id)?.clone();
        let mut dup = Tab::new(
            src.profile_id,
            src.space_id,
            TabKind::Today,
            src.current_url,
            src.title,
        );
        dup.favicon_data_url = src.favicon_data_url;
        dup.is_sleeping = false;
        let id = dup.id;
        self.tabs.push(dup);
        self.active_tab_id = Some(id);
        Some(id)
    }

    pub fn close_tab(&mut self, tab_id: TabId, closed_unix: u64) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let removed = self.tabs.remove(pos);
        if !removed.current_url.starts_with("sara://") {
            self.recently_closed.insert(
                0,
                RecentlyClosedTab {
                    url: removed.current_url,
                    title: removed.title,
                    space_id: removed.space_id,
                    kind: removed.kind,
                    closed_unix,
                },
            );
            self.recently_closed.truncate(30);
        }
        if self.active_tab_id == Some(tab_id) {
            let space_id = self.active_space_id;
            self.active_tab_id = self
                .tabs
                .iter()
                .find(|t| t.space_id == space_id)
                .or_else(|| self.tabs.first())
                .map(|t| t.id);
            if let Some(next_id) = self.active_tab_id {
                self.activate_tab(next_id);
            }
        }
    }

    pub fn reopen_last_closed(&mut self) -> Option<TabId> {
        let entry = if self.recently_closed.is_empty() {
            return None;
        } else {
            self.recently_closed.remove(0)
        };
        let target_space = entry
            .space_id
            .filter(|sid| self.spaces.iter().any(|s| s.id == *sid));
        let mut tab = Tab::new(
            self.active_profile().id,
            target_space,
            TabKind::Today,
            entry.url,
            entry.title,
        );
        tab.is_sleeping = false;
        let id = tab.id;
        self.tabs.push(tab);
        self.active_tab_id = Some(id);
        Some(id)
    }

    /// EC-01: Restores every Pinned tab's `current_url` back to its home `pinned_url` on session restore.
    pub fn restore_pinned_home_urls(&mut self) -> usize {
        let mut count = 0usize;
        for tab in &mut self.tabs {
            if tab.kind == TabKind::Pinned {
                if let Some(home) = &tab.pinned_url {
                    if tab.current_url != *home {
                        tab.current_url = home.clone();
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// EC-03: Archives idle Today tabs whose `last_accessed_unix` is older than `ttl_secs`.
    /// Never archives Pinned, Favorite, or the currently active tab.
    pub fn auto_archive_expired(&mut self, now_unix: u64, ttl_secs: u64) -> Vec<Tab> {
        if ttl_secs == 0 {
            return Vec::new();
        }
        let active_id = self.active_tab_id;
        let mut expired = Vec::new();
        let mut keep = Vec::with_capacity(self.tabs.len());
        for tab in self.tabs.drain(..) {
            let idle = tab.last_accessed_unix > 0
                && now_unix.saturating_sub(tab.last_accessed_unix) >= ttl_secs;
            if tab.kind == TabKind::Today && Some(tab.id) != active_id && idle {
                expired.push(tab);
            } else {
                keep.push(tab);
            }
        }
        self.tabs = keep;
        expired
    }

    pub fn clear_today_tabs(&mut self) -> Vec<TabId> {
        let space_id = self.active_space_id;
        let active_id = self.active_tab_id;
        let removed: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|t| {
                t.kind == TabKind::Today
                    && t.space_id == space_id
                    && Some(t.id) != active_id
            })
            .map(|t| t.id)
            .collect();
        self.tabs.retain(|t| !removed.contains(&t.id));
        removed
    }

    pub fn reset_pinned_url(&mut self, tab_id: TabId) -> Option<String> {
        let tab = self.tabs.iter_mut().find(|t| t.id == tab_id)?;
        let pin = tab.pinned_url.clone()?;
        tab.current_url = pin.clone();
        Some(pin)
    }

    pub fn toggle_pin(&mut self, tab_id: TabId) {
        let space_id = self.active_space_id;
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            match tab.kind {
                TabKind::Today => {
                    tab.kind = TabKind::Pinned;
                    tab.space_id = space_id;
                    tab.pinned_url = Some(tab.current_url.clone());
                }
                TabKind::Pinned => {
                    tab.kind = TabKind::Today;
                    tab.pinned_url = None;
                }
                TabKind::Favorite => {
                    tab.kind = TabKind::Today;
                    tab.space_id = space_id;
                    tab.pinned_url = None;
                }
            }
        }
    }

    pub fn toggle_favorite(&mut self, tab_id: TabId) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            match tab.kind {
                TabKind::Favorite => {
                    tab.kind = TabKind::Today;
                    tab.space_id = self.active_space_id;
                    tab.pinned_url = None;
                }
                TabKind::Pinned | TabKind::Today => {
                    tab.kind = TabKind::Favorite;
                    tab.space_id = None;
                    tab.pinned_url = Some(tab.current_url.clone());
                }
            }
        }
    }

    pub fn sleep_tab(&mut self, tab_id: TabId) -> bool {
        if self.active_tab_id == Some(tab_id) {
            return false;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.is_sleeping = true;
            return true;
        }
        false
    }
}

fn friendly_title(url: &str) -> String {
    match url {
        "sara://newtab" => "New tab".into(),
        "sara://settings" => "Settings".into(),
        "sara://archive" => "Archive".into(),
        "sara://history" => "History".into(),
        "sara://bookmarks" => "Bookmarks".into(),
        "sara://downloads" => "Downloads".into(),
        "about:blank" => "Blank page".into(),
        _ => crate::url_util::display_host(url),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_install_creates_zero_spaces() {
        let state = WorkspaceState::new_starter();
        assert!(state.spaces.is_empty());
        assert!(state.active_space_id.is_none());
        assert_eq!(state.tabs.len(), 1);
        assert!(!state.tabs[0].is_sleeping);
    }

    #[test]
    fn opening_tabs_never_creates_spaces() {
        let mut state = WorkspaceState::new_starter();
        state.open_tab("https://example.org", TabKind::Today);
        state.open_tab("https://rust-lang.org", TabKind::Today);
        assert!(state.spaces.is_empty());
        assert!(state.active_space_id.is_none());
    }

    #[test]
    fn deleting_space_preserves_tabs_by_moving_to_global() {
        let mut state = WorkspaceState::new_starter();
        let sid = state.create_space("Work", "briefcase", 0x0E6A6AFF, SpaceAppearance::FollowBrowser);
        state.switch_space(Some(sid));
        let tab_id = state.open_tab("https://github.com", TabKind::Today);
        assert_eq!(state.tabs.iter().find(|t| t.id == tab_id).unwrap().space_id, Some(sid));

        assert!(state.delete_space(sid));
        assert!(state.spaces.is_empty());
        assert!(state.active_space_id.is_none());
        // Tab was NOT deleted — moved safely to global view!
        assert_eq!(state.tabs.iter().find(|t| t.id == tab_id).unwrap().space_id, None);
    }

    #[test]
    fn reorder_and_reopen_closed_tabs() {
        let mut state = WorkspaceState::new_starter();
        let a = state.open_tab("https://example.com", TabKind::Today);
        let b = state.open_tab("https://example.org", TabKind::Today);
        assert!(state.reorder_tab(b, a));
        let pos_b = state.tabs.iter().position(|t| t.id == b).unwrap();
        let pos_a = state.tabs.iter().position(|t| t.id == a).unwrap();
        assert!(pos_b < pos_a);

        state.close_tab(b, 100);
        let reopened = state.reopen_last_closed().unwrap();
        assert_eq!(
            state.tabs.iter().find(|t| t.id == reopened).unwrap().current_url,
            "https://example.org/"
        );
    }

    #[test]
    fn clear_today_preserves_pinned_favorites_and_active_tab() {
        let mut state = WorkspaceState::new_starter();
        let first_today = state.active_tab_id.unwrap();
        let second_today = state.open_tab("https://example.org", TabKind::Today);
        let pin = state.open_tab("https://rust-lang.org", TabKind::Pinned);
        state.activate_tab(first_today);

        let cleared = state.clear_today_tabs();
        assert_eq!(cleared, vec![second_today]);
        assert!(state.tabs.iter().any(|t| t.id == first_today));
        assert!(state.tabs.iter().any(|t| t.id == pin));
    }

    #[test]
    fn reset_pinned_url_restores_anchor() {
        let mut state = WorkspaceState::new_starter();
        let pin_id = state.open_tab("https://news.ycombinator.com", TabKind::Pinned);
        let anchor = state
            .tabs
            .iter()
            .find(|t| t.id == pin_id)
            .unwrap()
            .pinned_url
            .clone()
            .unwrap();

        state
            .tabs
            .iter_mut()
            .find(|t| t.id == pin_id)
            .unwrap()
            .current_url = "https://news.ycombinator.com/item?id=123".into();

        assert!(state.tabs.iter().find(|t| t.id == pin_id).unwrap().is_away_from_pin());
        let restored = state.reset_pinned_url(pin_id).unwrap();
        assert_eq!(restored, anchor);
    }

    #[test]
    fn restore_pinned_home_urls_snaps_back_on_restart() {
        let mut state = WorkspaceState::new_starter();
        let pin_id = state.open_tab("https://github.com", TabKind::Pinned);
        let today_id = state.open_tab("https://example.org", TabKind::Today);
        let home = state
            .tabs
            .iter()
            .find(|t| t.id == pin_id)
            .unwrap()
            .pinned_url
            .clone()
            .unwrap();
        state
            .tabs
            .iter_mut()
            .find(|t| t.id == pin_id)
            .unwrap()
            .current_url = "https://github.com/explore".into();

        assert_eq!(state.restore_pinned_home_urls(), 1);
        assert_eq!(
            state
                .tabs
                .iter()
                .find(|t| t.id == pin_id)
                .unwrap()
                .current_url,
            home
        );
        assert_eq!(
            state
                .tabs
                .iter()
                .find(|t| t.id == today_id)
                .unwrap()
                .current_url,
            "https://example.org/"
        );
    }

    #[test]
    fn auto_archive_expired_respects_ttl_and_active_tab() {
        let mut state = WorkspaceState::new_starter();
        let old_today = state.open_tab("https://old.example", TabKind::Today);
        let fresh_today = state.open_tab("https://fresh.example", TabKind::Today);
        let pin = state.open_tab("https://pin.example", TabKind::Pinned);
        state.activate_tab(fresh_today);

        let now = 100_000u64;
        for t in &mut state.tabs {
            if t.id == old_today || t.id == pin {
                t.last_accessed_unix = now - (13 * 3600);
            } else {
                t.last_accessed_unix = now - 60;
            }
        }

        let archived = state.auto_archive_expired(now, 12 * 3600);
        assert_eq!(archived.len(), 1);
        assert_eq!(archived[0].id, old_today);
        assert!(state.tabs.iter().any(|t| t.id == fresh_today));
        assert!(state.tabs.iter().any(|t| t.id == pin));
    }

    #[test]
    fn favorites_are_scoped_per_profile() {
        let mut state = WorkspaceState::new_starter();
        let fav_a = state.open_tab("https://mail.example", TabKind::Favorite);
        let other_profile = Profile {
            id: ProfileId::new(),
            name: "Work".into(),
            data_dir_name: "work".into(),
            is_incognito: false,
        };
        let other_id = other_profile.id;
        state.profiles.push(other_profile);
        let fav_b = Tab::new(
            other_id,
            None,
            TabKind::Favorite,
            "https://slack.example",
            "Slack",
        );
        let fav_b_id = fav_b.id;
        state.tabs.push(fav_b);

        let work_space_id = SpaceId::new();
        state.spaces.push(Space {
            id: work_space_id,
            profile_id: other_id,
            name: "Work".into(),
            icon: "briefcase".into(),
            theme: SpaceTheme::from_accent("Work", 0x6B7AFFFF),
            appearance: SpaceAppearance::FollowBrowser,
            auto_archive_secs: 12 * 3600,
        });

        assert_eq!(state.favorites_for_active_context().len(), 1);
        assert_eq!(state.favorites_for_active_context()[0].id, fav_a);
        state.switch_space(Some(work_space_id));
        assert_eq!(state.favorites_for_active_context().len(), 1);
        assert_eq!(state.favorites_for_active_context()[0].id, fav_b_id);
    }
}
