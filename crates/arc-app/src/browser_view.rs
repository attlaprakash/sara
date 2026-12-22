use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use arc_adblock::ArcAdblocker;
use arc_boosts::BoostStore;
use arc_core::{
    Bookmark, BrowserSettings, DownloadEntry, DownloadStatus, SPACE_ACCENT_PRESETS,
    SpaceAppearance, SpaceId, Tab, TabId, TabKind, ThemeMode, WorkspaceState, display_host,
    strip_tracking_params,
};
use arc_engine::profiles::ProfileContextStore;
use arc_engine::{
    EngineEvent, LiveTabContext, SCROLL_MONITOR_JS, attach_adblock_hooks, attach_shortcut_hooks,
    inject_cosmetics_for_url,
};
use arc_routing::AirTrafficControl;
use arc_storage::{ArchivedTab, CustomIconPack, HistoryEntry, PersistedState, StateStore};
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, WeakEntity, Window, WindowBounds, WindowControlArea,
    WindowKind, WindowOptions, div, point, prelude::FluentBuilder, px, rgba, size,
};
use gpui_webview::WebView;
use parking_lot::RwLock;
use raw_window_handle::{HasWindowHandle, RawWindowHandle, WindowHandle as RawHandle};
use uuid::Uuid;
use wry::{PageLoadEvent, WebViewBuilder};

use crate::brand::{SaraPalette, bindu_mark, kavacha_dot};
use crate::distill::distill_toggle_js;
use crate::icons::{Icon, icon_in_pack};
use crate::motion::{AnimValue, os_prefers_dark_mode, os_prefers_reduced_motion};
use crate::settings_ui::default_downloads_dir;
use crate::theme::with_alpha;
use crate::views::{SettingsSection, command_tab_subtitle, toggle_pill};

struct RawParentWindow(RawWindowHandle);

impl HasWindowHandle for RawParentWindow {
    fn window_handle(&self) -> Result<RawHandle<'_>, raw_window_handle::HandleError> {
        Ok(unsafe { RawHandle::borrow_raw(self.0) })
    }
}

#[cfg(target_os = "windows")]
fn apply_window_icon(raw_hwnd: RawWindowHandle) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW,
        WM_SETICON,
    };
    use windows::core::PCWSTR;

    let RawWindowHandle::Win32(h) = raw_hwnd else {
        return;
    };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    unsafe {
        if let Ok(hinstance) = GetModuleHandleW(None) {
            let res_id = PCWSTR(1usize as *const u16);
            if let Ok(big_icon) = LoadImageW(
                Some(hinstance.into()),
                res_id,
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            ) {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(big_icon.0 as isize)),
                );
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(big_icon.0 as isize)),
                );
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn client_screen_bounds(
    raw_hwnd: RawWindowHandle,
    width_logical: f32,
) -> Option<(Bounds<Pixels>, (i32, i32, i32, i32))> {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

    let RawWindowHandle::Win32(h) = raw_hwnd else {
        return None;
    };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    unsafe {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect).ok()?;
        let mut origin = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let h_phys = (rect.bottom - rect.top).max(200);
        let w_phys = (width_logical * scale).round() as i32;
        let bounds = Bounds::new(
            point(px(origin.x as f32 / scale), px(origin.y as f32 / scale)),
            size(px(width_logical), px(h_phys as f32 / scale)),
        );
        Some((bounds, (origin.x, origin.y, w_phys, h_phys)))
    }
}

#[cfg(target_os = "windows")]
fn configure_owned_overlay_hwnd(
    popup_raw: RawWindowHandle,
    owner_raw: RawWindowHandle,
    phys: (i32, i32, i32, i32),
) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWLP_HWNDPARENT, GetWindowLongPtrW, HWND_NOTOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    let (RawWindowHandle::Win32(p), RawWindowHandle::Win32(o)) = (popup_raw, owner_raw) else {
        return;
    };
    let popup_hwnd = HWND(p.hwnd.get() as *mut _);
    let owner_hwnd = HWND(o.hwnd.get() as *mut _);
    let (x, y, w, h) = phys;
    unsafe {
        // Owned by main window so Windows DWM strictly composites it ABOVE main_hwnd
        // and every native WebView2 child HWND, while letting Alt+Tab cover both together.
        SetWindowLongPtrW(popup_hwnd, GWLP_HWNDPARENT, owner_hwnd.0 as isize);
        let ex = GetWindowLongPtrW(popup_hwnd, GWL_EXSTYLE);
        let next_ex = (ex | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize)
            & !(WS_EX_TOPMOST.0 as isize);
        SetWindowLongPtrW(popup_hwnd, GWL_EXSTYLE, next_ex);
        let _ = SetWindowPos(
            popup_hwnd,
            Some(HWND_NOTOPMOST),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(target_os = "windows")]
fn reposition_overlay_hwnd(popup_raw: RawWindowHandle, phys: (i32, i32, i32, i32)) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    };

    let RawWindowHandle::Win32(p) = popup_raw else {
        return;
    };
    let hwnd = HWND(p.hwnd.get() as *mut _);
    let (x, y, w, h) = phys;
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
    }
}

#[cfg(target_os = "windows")]
fn should_keep_peek_alive(owner_raw: RawWindowHandle, popup_raw: Option<RawWindowHandle>) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic};

    let RawWindowHandle::Win32(o) = owner_raw else {
        return false;
    };
    let owner_hwnd = HWND(o.hwnd.get() as *mut _);
    let popup_hwnd = popup_raw.and_then(|r| {
        if let RawWindowHandle::Win32(p) = r {
            Some(HWND(p.hwnd.get() as *mut _))
        } else {
            None
        }
    });
    unsafe {
        if IsIconic(owner_hwnd).as_bool() {
            return false;
        }
        let fg = GetForegroundWindow();
        fg == owner_hwnd || popup_hwnd == Some(fg)
    }
}

#[cfg(target_os = "windows")]
fn cursor_in_left_edge_zone(
    owner_raw: RawWindowHandle,
    edge_logical_px: f32,
) -> bool {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos, GetForegroundWindow, IsIconic};

    let RawWindowHandle::Win32(o) = owner_raw else {
        return false;
    };
    let hwnd = HWND(o.hwnd.get() as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() || GetForegroundWindow() != hwnd {
            return false;
        }
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_err() {
            return false;
        }
        let mut origin = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return false;
        }
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let edge_w = (edge_logical_px * scale).round() as i32;
        let h_phys = rect.bottom - rect.top;
        pt.x >= origin.x
            && pt.x <= origin.x + edge_w
            && pt.y >= origin.y
            && pt.y <= origin.y + h_phys
    }
}

#[cfg(target_os = "windows")]
fn cursor_within_peek_grace(
    owner_raw: RawWindowHandle,
    phys: (i32, i32, i32, i32),
    grace_logical_px: f32,
) -> bool {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let RawWindowHandle::Win32(o) = owner_raw else {
        return false;
    };
    let hwnd = HWND(o.hwnd.get() as *mut _);
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let grace = (grace_logical_px * scale).round() as i32;
        let (x, y, w, h) = phys;
        pt.x >= x - 4 && pt.x <= x + w + grace && pt.y >= y - 4 && pt.y <= y + h + 4
    }
}

/// WU-11: Independent minimal-chrome Little Arc window (EC-16: persists on focus change,
/// distinct from Glance which is an in-window modal preview).
struct LittleArcWindowView {
    url: String,
    palette: SaraPalette,
    pack_id: String,
}

impl Render for LittleArcWindowView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let host = display_host(&self.url);
        let url_display = self.url.clone();
        let palette = self.palette;
        let pack_id = self.pack_id.clone();

        div()
            .size_full()
            .bg(rgba(palette.sidebar_bg))
            .text_color(rgba(palette.ink))
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .h(px(40.0))
                    .px(px(12.0))
                    .border_b_1()
                    .border_color(rgba(palette.sidebar_border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon_in_pack(Icon::Globe, 14.0, palette.accent, &pack_id))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgba(palette.ink))
                                    .child(if host.is_empty() { "Little Arc".to_string() } else { host }),
                            ),
                    )
                    .child(
                        div()
                            .id("little-arc-close")
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(palette.close_red)))
                            .on_click(|_, window, _| window.remove_window())
                            .child(icon_in_pack(Icon::WinClose, 11.5, palette.ink, &pack_id)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(rgba(palette.ink))
                            .child("Little Arc"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(palette.ink_soft))
                            .child(url_display),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgba(palette.ink_soft))
                            .child("Independent minimal window · persists when focus changes (EC-16)."),
                    ),
            )
    }
}

/// Owned borderless GPUI window used when peeking/opening the collapsed sidebar
/// directly on top of every native WebView2 website (DESIGN.md WU-02 / EC-04).
struct SidebarOverlayView {
    host: Entity<SaraBrowserView>,
    main_win: AnyWindowHandle,
}

impl Render for SidebarOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main_win = self.main_win;
        let host = self.host.clone();
        host.update(cx, |view, cx| {
            let palette = view.palette();
            let sidebar_bg = view.current_sidebar_bg(palette);
            let w = view.settings.sidebar_width.clamp(220.0, 420.0);
            div()
                .id("sidebar-peek-overlay")
                .w(px(w))
                .h_full()
                .rounded_r(px(12.0)) // --radius-card
                .overflow_hidden()
                .bg(rgba(sidebar_bg))
                .text_color(rgba(palette.ink))
                .border_r_1()
                .border_color(rgba(palette.sidebar_border))
                .shadow(vec![gpui_kit::BoxShadow {
                    color: rgba(0x00000014).into(), // --shadow-overlay rgba(0,0,0,0.08)
                    offset: point(px(0.0), px(8.0)),
                    blur_radius: px(32.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
                .child(view.render_sidebar_content(true, main_win, w, palette, cx))
        })
    }
}

fn on_main_click<F>(
    is_overlay: bool,
    main_win: AnyWindowHandle,
    weak: WeakEntity<SaraBrowserView>,
    f: F,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static
where
    F: Fn(&mut SaraBrowserView, &mut Window, &mut Context<SaraBrowserView>) + 'static,
{
    let f = Rc::new(f);
    move |_, window, cx| {
        cx.stop_propagation();
        let f = f.clone();
        let weak = weak.clone();
        if is_overlay {
            let main_win = main_win;
            cx.spawn(async move |cx| {
                let _ = main_win.update(cx, |_, main_window, cx| {
                    let _ = weak.update(cx, |view, cx| f(view, main_window, cx));
                });
            })
            .detach();
        } else {
            let _ = weak.update(cx, |view, cx| f(view, window, cx));
        }
    }
}

fn collect_shortcut_set(settings: &BrowserSettings) -> HashSet<String> {
    settings
        .shortcuts
        .values()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInputTarget {
    CommandBar,
    SettingsSearch,
    SpaceName,
    FindInPage,
}

#[derive(Debug, Clone)]
pub enum ActiveModal {
    SpaceEditor { editing_id: Option<SpaceId> },
    ConfirmDeleteSpace { space_id: SpaceId },
    ConfirmResetSettings,
    ConfirmUninstall,
    TabContextMenu { tab_id: TabId },
    ContextPanelMenu,
    /// WU-10: In-window Glance preview (distinct from Little Arc; closes on focus switch, EC-16).
    GlancePreview { url: String },
}

/// WU-09: Split View drop edge resolved from 4 corner-to-corner triangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDropEdge {
    Left,
    Right,
    Top,
    Bottom,
}

/// WU-09: Resolves which pane edge receives a dragged tab (`norm_x`, `norm_y` in `0.0..=1.0`).
/// EC-09: Returns `None` when the split is already full (4 panes).
pub fn resolve_split_drop_zone(pane_count: usize, norm_x: f32, norm_y: f32) -> Option<SplitDropEdge> {
    if pane_count >= 4 {
        return None;
    }
    let x = norm_x.clamp(0.0, 1.0);
    let y = norm_y.clamp(0.0, 1.0);
    let d_left = x;
    let d_right = 1.0 - x;
    let d_top = y;
    let d_bottom = 1.0 - y;
    let min_d = d_left.min(d_right).min(d_top).min(d_bottom);
    if min_d == d_left {
        Some(SplitDropEdge::Left)
    } else if min_d == d_right {
        Some(SplitDropEdge::Right)
    } else if min_d == d_top {
        Some(SplitDropEdge::Top)
    } else {
        Some(SplitDropEdge::Bottom)
    }
}

/// WU-09: Sidebar row drop target — middle half splits, top/bottom quarters reorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarDropAction {
    ReorderAbove,
    Split,
    ReorderBelow,
}

pub fn resolve_sidebar_drop(norm_y: f32) -> SidebarDropAction {
    let y = norm_y.clamp(0.0, 1.0);
    if y < 0.25 {
        SidebarDropAction::ReorderAbove
    } else if y > 0.75 {
        SidebarDropAction::ReorderBelow
    } else {
        SidebarDropAction::Split
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandMode {
    NewTab,
    ReplaceCurrent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandScope {
    Default,
    Actions,
    SiteSearch {
        label: &'static str,
        color: u32,
        url_template: &'static str,
    },
}

fn match_site_search(query: &str) -> Option<CommandScope> {
    let key = query.trim().to_ascii_lowercase();
    match key.as_str() {
        "youtube" | "yt" => Some(CommandScope::SiteSearch {
            label: "YouTube",
            color: 0xFF0000FF, // DESIGN.md §6.6: URL-derived YouTube red even for `yt`
            url_template: "https://www.youtube.com/results?search_query={query}",
        }),
        "github" | "gh" => Some(CommandScope::SiteSearch {
            label: "GitHub",
            color: 0x24292EFF,
            url_template: "https://github.com/search?q={query}",
        }),
        "google" | "g" => Some(CommandScope::SiteSearch {
            label: "Google",
            color: 0x4285F4FF,
            url_template: "https://www.google.com/search?q={query}",
        }),
        "duckduckgo" | "ddg" => Some(CommandScope::SiteSearch {
            label: "DuckDuckGo",
            color: 0xDE5833FF,
            url_template: "https://duckduckgo.com/?q={query}",
        }),
        "wikipedia" | "wiki" => Some(CommandScope::SiteSearch {
            label: "Wikipedia",
            color: 0x3366CCFF,
            url_template: "https://en.wikipedia.org/wiki/Special:Search?search={query}",
        }),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub enum CommandAction {
    SwitchTab(TabId),
    Navigate(String),
    OpenNewTab(String),
    SwitchSpace(Option<SpaceId>),
    OpenSettings(SettingsSection),
    ToggleSplit,
    ToggleDistill,
    ToggleTheme,
    ToggleBookmark,
    ReopenClosed,
    CreateSpace,
    ToggleFullscreen,
    OpenDevTools,
}

#[derive(Debug, Clone)]
pub struct CommandItem {
    pub icon: Icon,
    pub label: String,
    pub subtitle: String,
    pub hint: String,
    pub action: CommandAction,
}

pub struct SaraBrowserView {
    pub(crate) workspace: WorkspaceState,
    pub(crate) settings: BrowserSettings,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) bookmarks: Vec<Bookmark>,
    pub(crate) downloads: Vec<DownloadEntry>,
    pub(crate) archive: Vec<ArchivedTab>,
    pub(crate) adblocker: ArcAdblocker,
    pub(crate) boosts: BoostStore,
    pub(crate) routing: AirTrafficControl,
    pub(crate) custom_icon_packs: Vec<CustomIconPack>,
    store: StateStore,
    profile_contexts: Rc<RefCell<ProfileContextStore>>,
    main_win_handle: AnyWindowHandle,
    parent_hwnd: Option<RawWindowHandle>,
    sidebar_peek_win: Option<AnyWindowHandle>,
    sidebar_peek_hwnd: Option<RawWindowHandle>,
    sidebar_peek_opening: bool,
    pub(crate) sidebar_peek_hovered: bool,
    pub(crate) sidebar_peek_edge_hovered: bool,
    pub(crate) sidebar_peek_reveal_gen: u64,
    pub(crate) sidebar_peek_hide_gen: u64,
    sidebar_peek_edge_since: Option<std::time::Instant>,
    sidebar_peek_leave_since: Option<std::time::Instant>,
    sidebar_peek_anim: AnimValue,
    sidebar_peek_closing: bool,
    sidebar_peek_last_phys: Option<(i32, i32, i32, i32)>,
    sidebar_peek_last_applied_w: i32,
    live_views: HashMap<TabId, Entity<WebView>>,
    live_contexts: HashMap<TabId, LiveTabContext>,
    pending_webviews: HashSet<TabId>,
    registered_shortcuts: Arc<RwLock<HashSet<String>>>,
    pending_shortcuts: Vec<String>,
    pending_sync_webviews: bool,
    event_tx: Sender<EngineEvent>,
    event_rx: Receiver<EngineEvent>,
    pub(crate) focus_handle: FocusHandle,

    // Interactive UI state
    pub(crate) split_tab_id: Option<TabId>,
    pub(crate) split_focused_tab_id: Option<TabId>,
    pub(crate) command_open: bool,
    pub(crate) command_mode: CommandMode,
    pub(crate) command_scope: CommandScope,
    command_prior_query: String,
    command_open_query: String,
    command_escaped_once: bool,
    pub(crate) command_query: String,
    pub(crate) command_selected: usize,
    pub(crate) show_kavacha_panel: bool,
    pub(crate) show_newtab_customize: bool,
    pub(crate) find_open: bool,
    pub(crate) find_query: String,
    pub(crate) settings_section: SettingsSection,
    pub(crate) settings_search: String,
    pub(crate) capturing_shortcut: Option<String>,
    pub(crate) input_target: Option<TextInputTarget>,
    pub(crate) active_modal: Option<ActiveModal>,
    pub(crate) space_draft_name: String,
    pub(crate) space_draft_icon: String,
    pub(crate) space_draft_color: u32,
    pub(crate) space_draft_appearance: SpaceAppearance,
    pub(crate) dragging_tab_id: Option<TabId>,
    pub(crate) hovered_tab_id: Option<TabId>,
    pub(crate) hovered_close_tab_id: Option<TabId>,
    pub(crate) keyboard_focused_tab_id: Option<TabId>,
    pub(crate) header_hovered: bool,
    pub(crate) close_btn_hovered: bool,
    pub(crate) topbar_hidden: bool,
    pub(crate) is_fullscreen: bool,
    pub(crate) toast: Option<String>,

    // Fluid motion state (cubic ease-out, honors reduced motion)
    pub(crate) topbar_anim: AnimValue,
    pub(crate) cmd_anim: AnimValue,
    pub(crate) anim_loop_active: bool,
}

impl Focusable for SaraBrowserView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn is_internal_url(url: &str) -> bool {
    url.starts_with("sara://") || url.starts_with("about:") || url.trim().is_empty()
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn chord_from_key_event(event: &KeyDownEvent) -> String {
    let mods = &event.keystroke.modifiers;
    let mut parts = Vec::new();
    if mods.control {
        parts.push("ctrl");
    }
    if mods.alt {
        parts.push("alt");
    }
    if mods.shift {
        parts.push("shift");
    }
    let key = event.keystroke.key.to_lowercase();
    parts.push(&key);
    parts.join("+")
}

impl SaraBrowserView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let data_root = default_data_root();
        let store = StateStore::new(&data_root);

        let (
            workspace,
            mut settings,
            history,
            bookmarks,
            downloads,
            archive,
            boosts,
            routing,
            custom_icon_packs,
        ) = match store.load() {
            Ok(Some(saved)) => {
                log::info!("Restored Sara v{} state from {}", saved.schema_version, store.path().display());
                (
                    saved.workspace.into_runtime(),
                    saved.settings,
                    saved.history,
                    saved.bookmarks,
                    saved.downloads,
                    saved.archive,
                    saved.boosts,
                    saved.routing,
                    saved.custom_icon_packs,
                )
            }
            Ok(None) => (
                WorkspaceState::new_starter(),
                BrowserSettings::default(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                BoostStore::default(),
                AirTrafficControl::new(),
                Vec::new(),
            ),
            Err(err) => {
                log::warn!("Failed loading saved state, starting fresh: {err}");
                (
                    WorkspaceState::new_starter(),
                    BrowserSettings::default(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    BoostStore::default(),
                    AirTrafficControl::new(),
                    Vec::new(),
                )
            }
        };

        // Sync runtime search engine & sidebar settings from persisted prefs.
        let mut ws = workspace;
        ws.default_search_template = settings.search_engine.url_template().to_string();
        ws.sidebar_open = settings.sidebar_open;
        ws.sidebar_width = settings.sidebar_width.clamp(220.0, 420.0);

        // EC-01: Pinned tabs always snap back to their home pinned_url on restart.
        ws.restore_pinned_home_urls();

        // EC-03: Auto-archive idle Today tabs past configured TTL (default 12h).
        let mut archive = archive;
        let now = now_unix();
        for expired in ws.auto_archive_expired(now, settings.auto_archive_secs) {
            if !is_internal_url(&expired.current_url) {
                archive.push(ArchivedTab {
                    id: expired.id,
                    space_id: expired.space_id,
                    url: expired.current_url,
                    title: expired.title,
                    archived_at_unix: now,
                });
            }
        }

        // Apply startup behavior if not RestoreSession.
        match settings.startup_mode {
            arc_core::StartupMode::NewTab => {
                let target = settings.new_tab_target_url();
                ws.open_tab(&target, TabKind::Today);
            }
            arc_core::StartupMode::HomePage => {
                let hp = settings.home_page.clone();
                ws.open_tab(&hp, TabKind::Today);
            }
            arc_core::StartupMode::RestoreSession => {}
        }

        if settings.reduced_motion {
            settings.animations_enabled = false;
        }

        let main_win_handle = Window::window_handle(window);
        let parent_hwnd = HasWindowHandle::window_handle(&*window)
            .ok()
            .map(|h| h.as_raw());
        #[cfg(target_os = "windows")]
        if let Some(raw) = parent_hwnd {
            apply_window_icon(raw);
        }

        let adblocker = ArcAdblocker::new();
        if !settings.kavacha_enabled {
            adblocker.toggle_global();
        }

        let registered_shortcuts = Arc::new(RwLock::new(collect_shortcut_set(&settings)));
        let profile_contexts = Rc::new(RefCell::new(ProfileContextStore::new(data_root)));
        let (event_tx, event_rx) = mpsc::channel();
        let focus_handle = cx.focus_handle();

        let mut this = Self {
            workspace: ws,
            settings,
            history,
            bookmarks,
            downloads,
            archive,
            adblocker,
            boosts,
            routing,
            custom_icon_packs,
            store,
            profile_contexts,
            main_win_handle,
            parent_hwnd,
            sidebar_peek_win: None,
            sidebar_peek_hwnd: None,
            sidebar_peek_opening: false,
            sidebar_peek_hovered: false,
            sidebar_peek_edge_hovered: false,
            sidebar_peek_reveal_gen: 0,
            sidebar_peek_hide_gen: 0,
            sidebar_peek_edge_since: None,
            sidebar_peek_leave_since: None,
            sidebar_peek_anim: AnimValue::new(0.0),
            sidebar_peek_closing: false,
            sidebar_peek_last_phys: None,
            sidebar_peek_last_applied_w: 0,
            live_views: HashMap::new(),
            live_contexts: HashMap::new(),
            pending_webviews: HashSet::new(),
            registered_shortcuts,
            pending_shortcuts: Vec::new(),
            pending_sync_webviews: false,
            event_tx,
            event_rx,
            focus_handle,
            split_tab_id: None,
            split_focused_tab_id: None,
            command_open: false,
            command_mode: CommandMode::NewTab,
            command_scope: CommandScope::Default,
            command_prior_query: String::new(),
            command_open_query: String::new(),
            command_escaped_once: false,
            command_query: String::new(),
            command_selected: 0,
            show_kavacha_panel: false,
            show_newtab_customize: false,
            find_open: false,
            find_query: String::new(),
            settings_section: SettingsSection::General,
            settings_search: String::new(),
            capturing_shortcut: None,
            input_target: None,
            active_modal: None,
            space_draft_name: String::new(),
            space_draft_icon: "folder".into(),
            space_draft_color: SPACE_ACCENT_PRESETS[0].1,
            space_draft_appearance: SpaceAppearance::FollowBrowser,
            dragging_tab_id: None,
            hovered_tab_id: None,
            hovered_close_tab_id: None,
            keyboard_focused_tab_id: None,
            header_hovered: false,
            close_btn_hovered: false,
            topbar_hidden: false,
            is_fullscreen: false,
            toast: None,
            topbar_anim: AnimValue::new(28.0),
            cmd_anim: AnimValue::new(0.0),
            anim_loop_active: false,
        };

        this.sync_visible_webviews(window, cx);
        this.persist_state();
        // Focus root immediately so keyboard shortcuts work right from launch.
        window.focus(&this.focus_handle, cx);

        // Fast event pump for WebView2 callbacks, global shortcuts, and floating sidebar sync.
        let win_handle = main_win_handle;
        cx.spawn(async move |this, cx| {
            let mut next_delay_ms = 25u64;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(next_delay_ms))
                    .await;
                let mut shortcuts_to_run: Vec<String> = Vec::new();
                let mut need_sync_webviews = false;
                let mut pending_reposition: Option<(RawWindowHandle, (i32, i32, i32, i32))> = None;
                let mut peek_animating = false;
                let keep_going = this
                    .update(cx, |view, cx| {
                        let changed = view.drain_engine_events();
                        if !view.pending_shortcuts.is_empty() {
                            shortcuts_to_run.append(&mut view.pending_shortcuts);
                        }
                        if view.pending_sync_webviews {
                            view.pending_sync_webviews = false;
                            need_sync_webviews = true;
                        }
                        if !view.workspace.sidebar_open {
                            pending_reposition = view.tick_sidebar_peek_sync(cx);
                            peek_animating = view.sidebar_peek_anim.is_animating()
                                || view.sidebar_peek_edge_since.is_some()
                                || view.sidebar_peek_leave_since.is_some();
                        }
                        if changed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
                next_delay_ms = if peek_animating { 12 } else { 25 };
                #[cfg(target_os = "windows")]
                if let Some((popup_raw, phys)) = pending_reposition {
                    reposition_overlay_hwnd(popup_raw, phys);
                }
                if need_sync_webviews || !shortcuts_to_run.is_empty() {
                    let _ = win_handle.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |view, cx| {
                            if need_sync_webviews {
                                view.sync_visible_webviews(window, cx);
                                cx.notify();
                            }
                            for chord in shortcuts_to_run {
                                view.dispatch_shortcut(&chord, window, cx);
                            }
                        });
                    });
                }
            }
        })
        .detach();

        this
    }

    pub(crate) fn sync_registered_shortcuts(&self) {
        *self.registered_shortcuts.write() = collect_shortcut_set(&self.settings);
    }

    pub(crate) fn open_sidebar_peek(&mut self, cx: &mut Context<Self>) {
        if self.workspace.sidebar_open || self.command_open || self.active_modal.is_some() {
            return;
        }
        self.sidebar_peek_hide_gen = self.sidebar_peek_hide_gen.wrapping_add(1);
        if self.sidebar_peek_win.is_some() || self.sidebar_peek_opening {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            let Some(owner_raw) = self.parent_hwnd else {
                return;
            };
            let w = self.settings.sidebar_width.clamp(220.0, 420.0);
            let Some((bounds, phys)) = client_screen_bounds(owner_raw, w) else {
                return;
            };
            self.sidebar_peek_opening = true;
            let host = cx.entity();
            let main_win = self.main_win_handle;
            let task = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    focus: false,
                    // Shown by configure_owned_overlay_hwnd at start_w so there is no full-width flash.
                    show: false,
                    kind: WindowKind::PopUp,
                    is_movable: false,
                    is_resizable: false,
                    is_minimizable: false,
                    ..Default::default()
                },
                cx,
                move |popup_win, cx| {
                    let popup_raw = HasWindowHandle::window_handle(&*popup_win)
                        .ok()
                        .map(|h| h.as_raw());
                    if let Some(raw) = popup_raw {
                        host.update(cx, |v, _| {
                            v.sidebar_peek_hwnd = Some(raw);
                            v.sidebar_peek_last_phys = Some(phys);
                        });
                    }
                    cx.new(|_| SidebarOverlayView { host, main_win })
                },
            );
            cx.spawn(async move |this, cx| {
                let res = task.await;
                let mut hwnd_to_configure = None;
                let _ = this.update(cx, |view, cx| {
                    view.sidebar_peek_opening = false;
                    match res {
                        Ok((handle, _)) => {
                            if view.workspace.sidebar_open
                                || view.command_open
                                || view.active_modal.is_some()
                            {
                                cx.spawn(async move |_, cx| {
                                    let _ = handle.update(cx, |_, win, _| win.remove_window());
                                })
                                .detach();
                            } else {
                                view.sidebar_peek_win = Some(handle);
                                hwnd_to_configure = view.sidebar_peek_hwnd;
                            }
                        }
                        Err(err) => {
                            log::warn!("Failed opening sidebar overlay window: {err}");
                        }
                    }
                });
                // Apply Win32 owner + WS_EX_NOACTIVATE + SetWindowPos OUTSIDE any GPUI App borrow
                // so synchronous WM_MOVE/WM_SIZE callbacks never hit RefCell already borrowed.
                if let Some(raw) = hwnd_to_configure {
                    let start_w = (phys.2 as f32 * 0.12).max(16.0).round() as i32;
                    configure_owned_overlay_hwnd(raw, owner_raw, (phys.0, phys.1, start_w, phys.3));
                    let _ = this.update(cx, |view, _| {
                        view.sidebar_peek_closing = false;
                        view.sidebar_peek_leave_since = None;
                        view.sidebar_peek_last_applied_w = start_w;
                        view.sidebar_peek_anim = AnimValue::new(start_w as f32);
                        // Smooth 190ms zero-bounce ease-out slide-in (never jumps abruptly).
                        view.sidebar_peek_anim.set_target(
                            phys.2 as f32,
                            190,
                            view.reduced_motion(),
                        );
                    });
                }
            })
            .detach();
        }
    }

    /// EC-04: pointer must dwell >85ms on the left edge before revealing the floating overlay.
    pub(crate) fn schedule_open_sidebar_peek(&mut self, cx: &mut Context<Self>) {
        self.sidebar_peek_edge_hovered = true;
        if self.sidebar_peek_win.is_some() || self.sidebar_peek_opening {
            self.sidebar_peek_hide_gen = self.sidebar_peek_hide_gen.wrapping_add(1);
            return;
        }
        self.sidebar_peek_reveal_gen = self.sidebar_peek_reveal_gen.wrapping_add(1);
        let reveal_gen = self.sidebar_peek_reveal_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(90))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.sidebar_peek_reveal_gen == reveal_gen
                    && view.sidebar_peek_edge_hovered
                    && !view.workspace.sidebar_open
                {
                    view.open_sidebar_peek(cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn cancel_sidebar_peek_reveal(&mut self) {
        self.sidebar_peek_edge_hovered = false;
        self.sidebar_peek_reveal_gen = self.sidebar_peek_reveal_gen.wrapping_add(1);
    }

    pub(crate) fn schedule_close_sidebar_peek(&mut self, cx: &mut Context<Self>) {
        self.sidebar_peek_hide_gen = self.sidebar_peek_hide_gen.wrapping_add(1);
        let hide_gen = self.sidebar_peek_hide_gen;
        cx.spawn(async move |this, cx| {
            // DESIGN.md EC-04: 300ms hide delay after leaving overlay.
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.sidebar_peek_hide_gen != hide_gen || view.sidebar_peek_hovered {
                    return;
                }
                #[cfg(target_os = "windows")]
                if let (Some(owner_raw), Some(phys)) = (view.parent_hwnd, view.sidebar_peek_last_phys)
                {
                    if cursor_within_peek_grace(owner_raw, phys, 32.0) {
                        // EC-04: pointer is still within 32px peek grace area; keep checking.
                        view.schedule_close_sidebar_peek(cx);
                        return;
                    }
                }
                view.close_sidebar_peek(cx);
            });
        })
        .detach();
    }

    pub(crate) fn close_sidebar_peek(&mut self, cx: &mut Context<Self>) {
        self.sidebar_peek_hovered = false;
        self.sidebar_peek_edge_hovered = false;
        self.sidebar_peek_edge_since = None;
        self.sidebar_peek_leave_since = None;
        self.sidebar_peek_closing = false;
        self.sidebar_peek_hwnd = None;
        self.sidebar_peek_last_phys = None;
        self.sidebar_peek_last_applied_w = 0;
        if let Some(handle) = self.sidebar_peek_win.take() {
            cx.spawn(async move |_, cx| {
                let _ = handle.update(cx, |_, win, _| win.remove_window());
            })
            .detach();
        }
    }

    /// Deterministic cursor-driven state machine for the collapsed sidebar overlay:
    /// - 110ms left-edge dwell before opening (prevents accidental fast sweeps)
    /// - 190ms cubic ease-out slide-in (zero jump)
    /// - 32px logical grace band past the overlay right edge
    /// - 300ms hide delay after leaving grace band
    /// - 150ms cubic ease-out slide-out
    fn tick_sidebar_peek_sync(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<(RawWindowHandle, (i32, i32, i32, i32))> {
        #[cfg(target_os = "windows")]
        {
            let owner_raw = self.parent_hwnd?;
            if self.command_open || self.active_modal.is_some() {
                if self.sidebar_peek_win.is_some() {
                    self.close_sidebar_peek(cx);
                }
                return None;
            }

            // State 1: overlay is closed -> watch left edge zone accurately via GetCursorPos.
            if self.sidebar_peek_win.is_none() {
                if self.sidebar_peek_opening {
                    return None;
                }
                if cursor_in_left_edge_zone(owner_raw, 14.0) {
                    let since = self
                        .sidebar_peek_edge_since
                        .get_or_insert_with(std::time::Instant::now);
                    if since.elapsed() >= Duration::from_millis(110) {
                        self.sidebar_peek_edge_since = None;
                        self.open_sidebar_peek(cx);
                    }
                } else {
                    self.sidebar_peek_edge_since = None;
                }
                return None;
            }

            // State 2: overlay is open -> keep alive only while main window is foreground.
            if !should_keep_peek_alive(owner_raw, self.sidebar_peek_hwnd) {
                self.close_sidebar_peek(cx);
                return None;
            }
            let popup_raw = self.sidebar_peek_hwnd?;
            let w = self.settings.sidebar_width.clamp(220.0, 420.0);
            let (_bounds, full_phys) = client_screen_bounds(owner_raw, w)?;
            let moved_or_resized = self.sidebar_peek_last_phys != Some(full_phys);
            self.sidebar_peek_last_phys = Some(full_phys);

            let inside_grace = cursor_within_peek_grace(owner_raw, full_phys, 32.0);
            if inside_grace {
                self.sidebar_peek_leave_since = None;
                if self.sidebar_peek_closing {
                    self.sidebar_peek_closing = false;
                    self.sidebar_peek_anim.set_target(
                        full_phys.2 as f32,
                        160,
                        self.reduced_motion(),
                    );
                }
            } else if !self.sidebar_peek_closing {
                let leave = self
                    .sidebar_peek_leave_since
                    .get_or_insert_with(std::time::Instant::now);
                if leave.elapsed() >= Duration::from_millis(300) {
                    self.sidebar_peek_closing = true;
                    self.sidebar_peek_anim
                        .set_target(0.0, 150, self.reduced_motion());
                }
            }

            let animating = self.sidebar_peek_anim.tick();
            let cur_w = self.sidebar_peek_anim.get().round() as i32;
            if self.sidebar_peek_closing && cur_w <= 6 && !animating {
                self.close_sidebar_peek(cx);
                return None;
            }
            let clamped_w = cur_w.clamp(1, full_phys.2);
            if moved_or_resized || clamped_w != self.sidebar_peek_last_applied_w {
                self.sidebar_peek_last_applied_w = clamped_w;
                return Some((popup_raw, (full_phys.0, full_phys.1, clamped_w, full_phys.3)));
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = cx;
        None
    }

    fn notify_peek_win(&self, cx: &mut Context<Self>) {
        if let Some(handle) = self.sidebar_peek_win {
            cx.spawn(async move |_, cx| {
                let _ = handle.update(cx, |_, win, _| win.refresh());
            })
            .detach();
        }
    }

    pub(crate) fn reduced_motion(&self) -> bool {
        self.settings.reduced_motion || !self.settings.animations_enabled || os_prefers_reduced_motion()
    }

    pub(crate) fn ensure_anim_loop(&mut self, cx: &mut Context<Self>) {
        if self.anim_loop_active {
            return;
        }
        self.anim_loop_active = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let mut still_running = false;
                let alive = this
                    .update(cx, |view, cx| {
                        let b = view.topbar_anim.tick();
                        let c = view.cmd_anim.tick();
                        still_running = b || c;
                        if !still_running {
                            view.anim_loop_active = false;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || !still_running {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn effective_dark_mode(&self) -> bool {
        if let Some(space) = self.workspace.active_space() {
            match space.appearance {
                SpaceAppearance::Light => return false,
                SpaceAppearance::Dark => return true,
                SpaceAppearance::FollowBrowser => {}
            }
        }
        match self.settings.theme_mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => os_prefers_dark_mode(),
        }
    }

    pub(crate) fn palette(&self) -> SaraPalette {
        let accent = self
            .workspace
            .active_space()
            .map(|s| s.theme.accent)
            .unwrap_or(self.settings.accent_color);
        SaraPalette::build(self.effective_dark_mode(), accent, self.settings.high_contrast)
    }

    pub(crate) fn current_sidebar_bg(&self, palette: SaraPalette) -> u32 {
        if let Some(space) = self.workspace.active_space() {
            palette.sidebar_with_tint(space.theme.accent, self.settings.space_tint_enabled)
        } else {
            palette.window_bg
        }
    }

    pub(crate) fn persist_state(&self) {
        let mut state = PersistedState::new(&self.workspace);
        state.settings = self.settings.clone();
        state.history = self.history.clone();
        state.bookmarks = self.bookmarks.clone();
        state.downloads = self.downloads.clone();
        state.archive = self.archive.clone();
        state.boosts = self.boosts.clone();
        state.routing = self.routing.clone();
        state.custom_icon_packs = self.custom_icon_packs.clone();
        if let Err(err) = self.store.save(&state) {
            log::warn!("Failed saving Sara state: {err}");
        }
    }

    pub(crate) fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        let text = msg.into();
        self.toast = Some(text.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(2))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.toast.as_deref() == Some(text.as_str()) {
                    view.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.settings.theme_mode = mode;
        self.persist_state();
        cx.notify();
    }

    pub(crate) fn set_sidebar_width(&mut self, width: f32, cx: &mut Context<Self>) {
        let w = width.clamp(220.0, 340.0);
        self.settings.sidebar_width = w;
        self.workspace.sidebar_width = w;
        self.persist_state();
        self.notify_peek_win(cx);
        cx.notify();
    }

    pub(crate) fn set_topbar_hidden(&mut self, hidden: bool, cx: &mut Context<Self>) {
        if self.topbar_hidden == hidden {
            return;
        }
        self.topbar_hidden = hidden;
        let target_h = if hidden { 6.0 } else { 28.0 };
        self.topbar_anim.set_target(target_h, 160, self.reduced_motion());
        self.ensure_anim_loop(cx);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.workspace.sidebar_open = !self.workspace.sidebar_open;
        self.settings.sidebar_open = self.workspace.sidebar_open;
        if self.workspace.sidebar_open {
            // Pinning open closes any floating hover-peek popup cleanly.
            self.close_sidebar_peek(cx);
        }
        self.persist_state();
        cx.notify();
    }

    fn record_history(&mut self, url: &str, title: &str) {
        if is_internal_url(url) {
            return;
        }
        let ts = now_unix();
        if let Some(entry) = self.history.iter_mut().find(|h| h.url == url) {
            entry.visit_count = entry.visit_count.saturating_add(1);
            entry.last_visited_unix = ts;
            if !title.trim().is_empty() && !title.starts_with("http") {
                entry.title = title.to_string();
            }
        } else {
            self.history.push(HistoryEntry {
                url: url.to_string(),
                title: if title.trim().is_empty() {
                    display_host(url)
                } else {
                    title.to_string()
                },
                visit_count: 1,
                last_visited_unix: ts,
            });
            if self.history.len() > 500 {
                self.history.remove(0);
            }
        }
    }

    fn drain_engine_events(&mut self) -> bool {
        let mut ui_changed = false;
        let mut save_needed = false;
        while let Ok(evt) = self.event_rx.try_recv() {
            match evt {
                EngineEvent::UrlChanged { tab_id, url } => {
                    if let Some(ctx) = self.live_contexts.get(&tab_id) {
                        *ctx.current_url.write() = url.clone();
                    }
                    if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.current_url = url.clone();
                    }
                    self.record_history(&url, "");
                    ui_changed = true;
                    save_needed = true;
                }
                EngineEvent::TitleChanged { tab_id, title } => {
                    if let Some(payload) = title.strip_prefix("__SARA_ZAP__:") {
                        if let Some((url, sel)) = payload.split_once('|') {
                            let host = display_host(url);
                            if !host.is_empty() && !sel.is_empty() {
                                self.boosts.add_zapped_selector(&host, sel.to_string());
                                self.toast = Some(format!("Hid element on {host}"));
                                ui_changed = true;
                                save_needed = true;
                            }
                        }
                        continue;
                    }
                    let mut url_for_hist = String::new();
                    if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if !title.trim().is_empty() {
                            tab.title = title.clone();
                            url_for_hist = tab.current_url.clone();
                            ui_changed = true;
                            save_needed = true;
                        }
                    }
                    if !url_for_hist.is_empty() {
                        self.record_history(&url_for_hist, &title);
                    }
                }
                EngineEvent::FaviconChanged { tab_id, data_url } => {
                    if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.favicon_data_url = Some(data_url);
                        ui_changed = true;
                    }
                }
                EngineEvent::LoadStarted { tab_id, url } => {
                    if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.nav.is_loading = true;
                        tab.current_url = url;
                    }
                    if self.workspace.active_tab_id == Some(tab_id) && self.topbar_hidden {
                        self.topbar_hidden = false;
                        self.topbar_anim.set_target(28.0, 150, self.reduced_motion());
                    }
                    ui_changed = true;
                }
                EngineEvent::LoadFinished { tab_id, url } => {
                    let mut title_snapshot = String::new();
                    if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.nav.is_loading = false;
                        tab.current_url = url.clone();
                        title_snapshot = tab.title.clone();
                    }
                    if let Some(ctx) = self.live_contexts.get(&tab_id) {
                        *ctx.current_url.write() = url.clone();
                    }
                    self.record_history(&url, &title_snapshot);
                    ui_changed = true;
                    save_needed = true;
                }
                EngineEvent::RequestBlocked { tab_id } => {
                    if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.blocked_requests = self.adblocker.tab_blocked(tab_id);
                    }
                }
                EngineEvent::OpenInNewTab { url } => {
                    self.workspace.open_tab(&url, TabKind::Today);
                    self.pending_sync_webviews = true;
                    ui_changed = true;
                    save_needed = true;
                }
                EngineEvent::ScrollChanged {
                    tab_id,
                    scroll_y,
                    delta_y,
                } => {
                    if self.settings.auto_hide_topbar && self.workspace.active_tab_id == Some(tab_id) {
                        if delta_y > 6.0 && scroll_y > 48.0 && !self.topbar_hidden {
                            self.topbar_hidden = true;
                            self.topbar_anim.set_target(6.0, 160, self.reduced_motion());
                            ui_changed = true;
                        } else if (delta_y < -6.0 || scroll_y <= 28.0) && self.topbar_hidden {
                            self.topbar_hidden = false;
                            self.topbar_anim.set_target(28.0, 160, self.reduced_motion());
                            ui_changed = true;
                        }
                    }
                }
                EngineEvent::ShortcutPressed { chord } => {
                    self.pending_shortcuts.push(chord);
                }
                EngineEvent::DownloadStarted {
                    url,
                    file_name,
                    path,
                } => {
                    self.downloads.push(DownloadEntry {
                        id: Uuid::new_v4(),
                        url,
                        file_name: file_name.clone(),
                        path,
                        status: DownloadStatus::InProgress,
                        started_unix: now_unix(),
                    });
                    if self.settings.download_notifications {
                        self.toast = Some(format!("Downloading {file_name}…"));
                    }
                    ui_changed = true;
                    save_needed = true;
                }
                EngineEvent::DownloadFinished { url, success } => {
                    if let Some(entry) = self.downloads.iter_mut().rev().find(|d| d.url == url) {
                        entry.status = if success {
                            DownloadStatus::Completed
                        } else {
                            DownloadStatus::Failed
                        };
                        if self.settings.download_notifications {
                            self.toast = Some(if success {
                                format!("Downloaded {}", entry.file_name)
                            } else {
                                format!("Download failed: {}", entry.file_name)
                            });
                        }
                    }
                    ui_changed = true;
                    save_needed = true;
                }
            }
        }
        if save_needed {
            self.persist_state();
        }
        ui_changed
    }

    fn visible_tab_ids(&self) -> Vec<TabId> {
        // Hide native child WebView2 HWNDs while Command Bar, modal dialog, or context menu is open.
        if self.command_open || self.active_modal.is_some() {
            return Vec::new();
        }
        let mut ids = Vec::new();
        if let Some(primary) = self.workspace.active_tab_id {
            if let Some(tab) = self.workspace.tabs.iter().find(|t| t.id == primary) {
                if !is_internal_url(&tab.current_url) {
                    ids.push(primary);
                }
            }
        }
        if let Some(split) = self.split_tab_id {
            if Some(split) != self.workspace.active_tab_id {
                if let Some(tab) = self.workspace.tabs.iter().find(|t| t.id == split) {
                    if !is_internal_url(&tab.current_url) {
                        ids.push(split);
                    }
                }
            }
        }
        ids
    }

    fn sync_visible_webviews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.visible_tab_ids();
        for (&id, view) in &self.live_views {
            let show = visible.contains(&id);
            view.update(cx, |wv, _| {
                if show {
                    wv.show();
                } else {
                    wv.hide();
                }
            });
        }
        for id in visible {
            if !self.live_views.contains_key(&id) && !self.pending_webviews.contains(&id) {
                self.spawn_webview_for_tab(id, window, cx);
            }
        }
    }

    fn spawn_webview_for_tab(
        &mut self,
        tab_id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(raw_hwnd) = self.parent_hwnd else {
            return;
        };
        let Some(tab) = self.workspace.tabs.iter().find(|t| t.id == tab_id).cloned() else {
            return;
        };
        if is_internal_url(&tab.current_url) {
            return;
        }
        let profile = self
            .workspace
            .profiles
            .iter()
            .find(|p| p.id == tab.profile_id)
            .cloned()
            .unwrap_or_else(|| self.workspace.active_profile().clone());

        self.pending_webviews.insert(tab_id);
        let tab_ctx = LiveTabContext::new(tab_id, tab.current_url.clone());
        self.live_contexts.insert(tab_id, tab_ctx.clone());

        let profile_contexts = self.profile_contexts.clone();
        let adblocker = self.adblocker.clone();
        let boosts = self.boosts.clone();
        let registered_shortcuts = self.registered_shortcuts.clone();
        let tx_shortcut = self.event_tx.clone();
        let tx_title = self.event_tx.clone();
        let tx_load = self.event_tx.clone();
        let tx_new_win = self.event_tx.clone();
        let tx_blocked = self.event_tx.clone();
        let tx_ipc = self.event_tx.clone();
        let tx_dl_start = self.event_tx.clone();
        let tx_dl_done = self.event_tx.clone();
        let dl_dir = if self.settings.download_dir.is_empty() {
            default_downloads_dir()
        } else {
            PathBuf::from(&self.settings.download_dir)
        };
        let is_dark = self.effective_dark_mode();
        let win_handle = Window::window_handle(window);

        cx.spawn(async move |this, cx| {
            let cosmetic_init = adblocker
                .cosmetic_bootstrap_js(&tab.current_url)
                .unwrap_or_default();
            let parent = RawParentWindow(raw_hwnd);

            let build_result = {
                let mut contexts = profile_contexts.borrow_mut();
                let web_ctx = contexts.get_or_create(&profile);
                let bg = if is_dark { (26, 28, 33, 255) } else { (255, 255, 255, 255) };
                let mut builder = WebViewBuilder::new_with_web_context(web_ctx)
                    .with_url(&tab.current_url)
                    .with_background_color(bg)
                    .with_initialization_script(SCROLL_MONITOR_JS)
                    .with_ipc_handler(move |req| {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(req.body()) {
                            match val.get("type").and_then(|v| v.as_str()) {
                                Some("scroll") => {
                                    let y = val.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                    let dy = val.get("dy").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                    let _ = tx_ipc.send(EngineEvent::ScrollChanged {
                                        tab_id,
                                        scroll_y: y,
                                        delta_y: dy,
                                    });
                                }
                                Some("favicon") => {
                                    if let Some(data_url) = val.get("data_url").and_then(|v| v.as_str()) {
                                        let _ = tx_ipc.send(EngineEvent::FaviconChanged {
                                            tab_id,
                                            data_url: data_url.to_string(),
                                        });
                                    }
                                }
                                Some("zap_selector") => {
                                    if let (Some(sel), Some(url)) = (
                                        val.get("selector").and_then(|v| v.as_str()),
                                        val.get("url").and_then(|v| v.as_str()),
                                    ) {
                                        let _ = tx_ipc.send(EngineEvent::TitleChanged {
                                            tab_id,
                                            title: format!("__SARA_ZAP__:{url}|{sel}"),
                                        });
                                    }
                                }
                                _ => {}
                            }
                        }
                    })
                    .with_download_started_handler(move |url, path| {
                        let fname = path
                            .file_name()
                            .map(|f| f.to_string_lossy().to_string())
                            .unwrap_or_else(|| "download".into());
                        let dest = dl_dir.join(&fname);
                        *path = dest.clone();
                        let _ = tx_dl_start.send(EngineEvent::DownloadStarted {
                            url,
                            file_name: fname,
                            path: dest.display().to_string(),
                        });
                        true
                    })
                    .with_download_completed_handler(move |url, _path, success| {
                        let _ = tx_dl_done.send(EngineEvent::DownloadFinished { url, success });
                    })
                    .with_document_title_changed_handler(move |title| {
                        let _ = tx_title.send(EngineEvent::TitleChanged { tab_id, title });
                    })
                    .with_on_page_load_handler(move |event, url| {
                        let msg = match event {
                            PageLoadEvent::Started => EngineEvent::LoadStarted { tab_id, url },
                            PageLoadEvent::Finished => EngineEvent::LoadFinished { tab_id, url },
                        };
                        let _ = tx_load.send(msg);
                    })
                    .with_new_window_req_handler(move |url, _features| {
                        let _ = tx_new_win.send(EngineEvent::OpenInNewTab { url });
                        wry::NewWindowResponse::Deny
                    });

                if !cosmetic_init.is_empty() {
                    builder = builder.with_initialization_script(&cosmetic_init);
                }
                for boost in boosts.matching(&tab.current_url) {
                    builder = builder.with_initialization_script(&boost.compile_injection_js());
                }

                builder.build_as_child(&parent)
            };

            match build_result {
                Ok(raw_wv) => {
                    let on_blocked: Arc<dyn Fn(TabId) + Send + Sync> = Arc::new(move |id| {
                        let _ = tx_blocked.send(EngineEvent::RequestBlocked { tab_id: id });
                    });
                    if let Err(err) = attach_adblock_hooks(&raw_wv, adblocker, tab_ctx, on_blocked)
                    {
                        log::warn!("Failed attaching Kavacha hooks: {err}");
                    }
                    let on_shortcut: Arc<dyn Fn(String) + Send + Sync> =
                        Arc::new(move |chord| {
                            let _ = tx_shortcut.send(EngineEvent::ShortcutPressed { chord });
                        });
                    if let Err(err) =
                        attach_shortcut_hooks(&raw_wv, registered_shortcuts, on_shortcut)
                    {
                        log::warn!("Failed attaching shortcut hooks: {err}");
                    }

                    let _ = win_handle.update(cx, |_, window, cx| {
                        let mut wv = WebView::new(raw_wv, window, cx);
                        let _ = this.update(cx, |view, cx| {
                            view.pending_webviews.remove(&tab_id);
                            let visible = view.visible_tab_ids();
                            if !view.workspace.tabs.iter().any(|t| t.id == tab_id) {
                                wv.hide();
                                return;
                            }
                            if visible.contains(&tab_id) {
                                wv.show();
                            } else {
                                wv.hide();
                            }
                            let entity = cx.new(|_| wv);
                            view.live_views.insert(tab_id, entity);
                            cx.notify();
                        });
                    });
                }
                Err(err) => {
                    log::error!("Failed creating WebView2 tab: {err}");
                    let _ = this.update(cx, |view, _| {
                        view.pending_webviews.remove(&tab_id);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn activate_tab(&mut self, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.activate_tab(tab_id);
        // EC-03: Reset auto-archive idle timer on tab interaction.
        if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.last_accessed_unix = now_unix();
        }
        if self.split_tab_id == Some(tab_id) {
            self.split_tab_id = None;
        }
        self.command_open = false;
        self.input_target = None;
        self.set_topbar_hidden(false, cx);
        self.sync_visible_webviews(window, cx);
        self.persist_state();
        self.notify_peek_win(cx);
        cx.notify();
    }

    pub(crate) fn reload_active_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.workspace.active_tab_id {
            if let Some(v) = self.live_views.get(&id).cloned() {
                let url = self
                    .workspace
                    .active_tab()
                    .map(|t| t.current_url.clone())
                    .unwrap_or_default();
                let ab = self.adblocker.clone();
                v.update(cx, |wv, _| {
                    let _ = wv.evaluate_script("location.reload()");
                    inject_cosmetics_for_url(wv.raw(), &ab, &url);
                });
            }
        }
    }

    pub(crate) fn go_back_active(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.workspace.active_tab_id {
            if let Some(v) = self.live_views.get(&id).cloned() {
                v.update(cx, |wv, _| {
                    let _ = wv.back();
                });
            }
        }
    }

    pub(crate) fn go_forward_active(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.workspace.active_tab_id {
            if let Some(v) = self.live_views.get(&id).cloned() {
                v.update(cx, |wv, _| {
                    let _ = wv.evaluate_script("history.forward()");
                });
            }
        }
    }

    pub(crate) fn cycle_tab(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctx_space = self.workspace.active_space_id;
        let ids: Vec<TabId> = self
            .workspace
            .tabs
            .iter()
            .filter(|t| t.space_id == ctx_space)
            .map(|t| t.id)
            .collect();
        if ids.len() < 2 {
            return;
        }
        let cur = self
            .workspace
            .active_tab_id
            .and_then(|aid| ids.iter().position(|&id| id == aid))
            .unwrap_or(0);
        let next = if forward {
            (cur + 1) % ids.len()
        } else {
            (cur + ids.len() - 1) % ids.len()
        };
        self.activate_tab(ids[next], window, cx);
    }

    pub(crate) fn switch_space(
        &mut self,
        target: Option<SpaceId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace.switch_space(target);
        self.split_tab_id = None;
        self.command_open = false;
        self.set_topbar_hidden(false, cx);
        self.sync_visible_webviews(window, cx);
        self.persist_state();
        self.notify_peek_win(cx);
        cx.notify();
    }

    pub(crate) fn open_tab_with_url(
        &mut self,
        input: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let resolved =
            arc_core::normalize_or_search_url(input, &self.workspace.default_search_template);
        // Apply Air Traffic Control domain routing rules to automatically jump to target Space.
        if let Some(arc_routing::RouteTarget::Space(target_space)) =
            self.routing.route(&resolved, None, false)
        {
            if self.workspace.spaces.iter().any(|s| s.id == target_space) {
                self.workspace.switch_space(Some(target_space));
            }
        }
        let _id = self.workspace.open_tab(&resolved, TabKind::Today);
        self.command_open = false;
        self.command_query.clear();
        self.input_target = None;
        self.set_topbar_hidden(false, cx);
        self.sync_visible_webviews(window, cx);
        self.persist_state();
        self.notify_peek_win(cx);
        cx.notify();
    }

    pub(crate) fn open_internal_singleton(
        &mut self,
        internal_url: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(existing) = self
            .workspace
            .tabs
            .iter()
            .find(|t| t.current_url == internal_url)
            .map(|t| t.id)
        {
            self.activate_tab(existing, window, cx);
            return;
        }
        self.open_tab_with_url(internal_url, window, cx);
    }

    pub(crate) fn navigate_active(
        &mut self,
        input: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let resolved =
            arc_core::normalize_or_search_url(input, &self.workspace.default_search_template);
        self.command_open = false;
        self.command_query.clear();
        self.input_target = None;
        self.set_topbar_hidden(false, cx);

        if let Some(active_id) = self.workspace.active_tab_id {
            if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == active_id) {
                tab.current_url = resolved.clone();
                tab.favicon_data_url = None;
                tab.title = match resolved.as_str() {
                    "sara://newtab" => "New tab".into(),
                    "sara://settings" => "Settings".into(),
                    "sara://archive" => "Archive".into(),
                    "sara://bookmarks" => "Bookmarks".into(),
                    "sara://history" => "History".into(),
                    "sara://downloads" => "Downloads".into(),
                    "about:blank" => "Blank page".into(),
                    _ => display_host(&resolved),
                };
            }
            if is_internal_url(&resolved) {
                self.live_views.remove(&active_id);
                self.live_contexts.remove(&active_id);
            } else if let Some(view) = self.live_views.get(&active_id).cloned() {
                if let Some(ctx) = self.live_contexts.get(&active_id) {
                    *ctx.current_url.write() = resolved.clone();
                }
                let adblocker = self.adblocker.clone();
                let boosts = self.boosts.clone();
                view.update(cx, |wv, _| {
                    wv.load_url(&resolved);
                    inject_cosmetics_for_url(wv.raw(), &adblocker, &resolved);
                    for boost in boosts.matching(&resolved) {
                        let _ = wv.raw().evaluate_script(&boost.compile_injection_js());
                    }
                });
            }
            self.sync_visible_webviews(window, cx);
            self.persist_state();
        } else {
            self.open_tab_with_url(&resolved, window, cx);
        }
        cx.notify();
    }

    pub(crate) fn close_tab(&mut self, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let mut archived_pinned = false;
        if let Some(tab) = self.workspace.tabs.iter().find(|t| t.id == tab_id) {
            // EC-02: Closing a Pinned or Today tab moves it into Archive (never permanently deletes pinned).
            let archivable = matches!(tab.kind, TabKind::Today | TabKind::Pinned);
            if archivable && !is_internal_url(&tab.current_url) {
                archived_pinned = tab.kind == TabKind::Pinned;
                let url = if tab.kind == TabKind::Pinned {
                    tab.pinned_url
                        .clone()
                        .unwrap_or_else(|| tab.current_url.clone())
                } else {
                    tab.current_url.clone()
                };
                self.archive.push(ArchivedTab {
                    id: tab.id,
                    space_id: tab.space_id,
                    url,
                    title: tab.title.clone(),
                    archived_at_unix: now_unix(),
                });
            }
        }
        self.live_views.remove(&tab_id);
        self.live_contexts.remove(&tab_id);
        self.pending_webviews.remove(&tab_id);
        if self.split_tab_id == Some(tab_id) {
            self.split_tab_id = None;
        }
        self.workspace.close_tab(tab_id, now_unix());
        if archived_pinned {
            self.show_toast("Pinned tab moved to Archive", cx);
        }
        self.sync_visible_webviews(window, cx);
        self.persist_state();
        self.notify_peek_win(cx);
        cx.notify();
    }

    pub(crate) fn sleep_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        if self.workspace.sleep_tab(tab_id) {
            self.live_views.remove(&tab_id);
            self.live_contexts.remove(&tab_id);
            self.pending_webviews.remove(&tab_id);
            if self.split_tab_id == Some(tab_id) {
                self.split_tab_id = None;
            }
            self.persist_state();
            cx.notify();
        }
    }

    pub(crate) fn reopen_closed_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.workspace.reopen_last_closed() {
            self.activate_tab(id, window, cx);
            self.show_toast("Reopened closed tab", cx);
        } else {
            self.show_toast("No recently closed tabs", cx);
        }
    }

    pub(crate) fn toggle_bookmark_for_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let Some(tab) = self.workspace.tabs.iter().find(|t| t.id == tab_id).cloned() else {
            return;
        };
        if is_internal_url(&tab.current_url) {
            self.show_toast("Open a website to bookmark it", cx);
            return;
        }
        if let Some(pos) = self.bookmarks.iter().position(|b| b.url == tab.current_url) {
            self.bookmarks.remove(pos);
            self.show_toast("Bookmark removed", cx);
        } else {
            self.bookmarks.push(Bookmark {
                id: Uuid::new_v4(),
                url: tab.current_url,
                title: tab.title,
                folder: String::new(),
                created_unix: now_unix(),
            });
            self.show_toast("Bookmarked", cx);
        }
        self.persist_state();
        cx.notify();
    }

    pub(crate) fn toggle_split_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.split_tab_id.is_some() {
            self.split_tab_id = None;
        } else {
            let active = self.workspace.active_tab_id;
            let ctx_space = self.workspace.active_space_id;
            let candidate = self
                .workspace
                .tabs
                .iter()
                .find(|t| Some(t.id) != active && t.space_id == ctx_space && !is_internal_url(&t.current_url))
                .or_else(|| {
                    self.workspace
                        .tabs
                        .iter()
                        .find(|t| Some(t.id) != active && t.space_id == ctx_space)
                })
                .map(|t| t.id);
            self.split_tab_id = candidate;
            if candidate.is_none() {
                self.show_toast("Open a second tab to split", cx);
            }
        }
        self.command_open = false;
        self.sync_visible_webviews(window, cx);
        cx.notify();
    }

    pub(crate) fn toggle_distill_mode(&mut self, cx: &mut Context<Self>) {
        let Some(active_id) = self.workspace.active_tab_id else {
            return;
        };
        let Some(view) = self.live_views.get(&active_id).cloned() else {
            self.show_toast("Open a webpage to use Distill Mode", cx);
            return;
        };
        let js = distill_toggle_js(self.effective_dark_mode());
        view.update(cx, |wv, _| {
            let _ = wv.evaluate_script(&js);
        });
        if let Some(tab) = self.workspace.tabs.iter_mut().find(|t| t.id == active_id) {
            tab.distilled = !tab.distilled;
        }
        self.command_open = false;
        cx.notify();
    }

    pub(crate) fn open_devtools(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.workspace.active_tab_id {
            if let Some(view) = self.live_views.get(&id).cloned() {
                view.update(cx, |wv, _| {
                    wv.raw().open_devtools();
                });
                return;
            }
        }
        self.show_toast("Open a website to launch DevTools", cx);
    }

    pub(crate) fn clear_today_tabs(&mut self, cx: &mut Context<Self>) {
        let removed = self.workspace.clear_today_tabs();
        if removed.is_empty() {
            self.show_toast("No inactive tabs to clear", cx);
            return;
        }
        let now = now_unix();
        for tid in &removed {
            if let Some(ctx) = self.live_contexts.remove(tid) {
                let url = ctx.current_url.read().clone();
                if !is_internal_url(&url) {
                    self.archive.push(ArchivedTab {
                        id: *tid,
                        space_id: self.workspace.active_space_id,
                        title: display_host(&url),
                        url,
                        archived_at_unix: now,
                    });
                }
            }
            self.live_views.remove(tid);
            self.pending_webviews.remove(tid);
            if self.split_tab_id == Some(*tid) {
                self.split_tab_id = None;
            }
        }
        self.persist_state();
        self.notify_peek_win(cx);
        self.show_toast(format!("Cleared {} tabs", removed.len()), cx);
        cx.notify();
    }

    pub(crate) fn open_command_bar(
        &mut self,
        prefill: &str,
        mode: CommandMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = None;
        self.command_open = true;
        self.command_mode = mode;
        self.command_scope = CommandScope::Default;
        self.command_prior_query.clear();
        self.command_open_query = prefill.to_string();
        self.command_escaped_once = false;
        self.command_query = prefill.to_string();
        self.command_selected = 0;
        self.input_target = Some(TextInputTarget::CommandBar);
        self.show_kavacha_panel = false;
        // DESIGN.md §7: Command Bar appear/disappear is single-frame (no multi-frame open animation).
        self.cmd_anim = AnimValue::new(1.0);
        self.set_topbar_hidden(false, cx);
        self.close_sidebar_peek(cx);
        self.sync_visible_webviews(window, cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn close_command_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_open = false;
        self.command_scope = CommandScope::Default;
        self.command_prior_query.clear();
        self.command_escaped_once = false;
        self.command_query.clear();
        self.input_target = None;
        self.sync_visible_webviews(window, cx);
        cx.notify();
    }

    pub(crate) fn open_create_space_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_open = false;
        self.space_draft_name.clear();
        self.space_draft_icon = "folder".into();
        self.space_draft_color = self.settings.accent_color;
        self.space_draft_appearance = SpaceAppearance::FollowBrowser;
        self.active_modal = Some(ActiveModal::SpaceEditor { editing_id: None });
        self.input_target = Some(TextInputTarget::SpaceName);
        self.close_sidebar_peek(cx);
        self.sync_visible_webviews(window, cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(crate) fn open_edit_space_modal(
        &mut self,
        sid: SpaceId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(space) = self.workspace.spaces.iter().find(|s| s.id == sid) {
            self.space_draft_name = space.name.clone();
            self.space_draft_icon = space.icon.clone();
            self.space_draft_color = space.theme.accent;
            self.space_draft_appearance = space.appearance;
            self.active_modal = Some(ActiveModal::SpaceEditor {
                editing_id: Some(sid),
            });
            self.input_target = Some(TextInputTarget::SpaceName);
            self.close_sidebar_peek(cx);
            self.sync_visible_webviews(window, cx);
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    pub(crate) fn commit_space_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.space_draft_name.clone();
        let icon = self.space_draft_icon.clone();
        let color = self.space_draft_color;
        let appearance = self.space_draft_appearance;

        if let Some(ActiveModal::SpaceEditor { editing_id }) = self.active_modal.clone() {
            if let Some(sid) = editing_id {
                self.workspace
                    .update_space(sid, name, icon, color, appearance);
                self.show_toast("Space updated", cx);
            } else {
                let new_id = self
                    .workspace
                    .create_space(name, icon, color, appearance);
                self.workspace.switch_space(Some(new_id));
                self.show_toast("Space created", cx);
            }
            self.persist_state();
        }
        self.close_modal(window, cx);
    }

    pub(crate) fn request_delete_space(
        &mut self,
        sid: SpaceId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.confirm_space_delete {
            self.active_modal = Some(ActiveModal::ConfirmDeleteSpace { space_id: sid });
            self.sync_visible_webviews(window, cx);
            cx.notify();
        } else {
            self.confirm_delete_space(sid, window, cx);
        }
    }

    pub(crate) fn confirm_delete_space(
        &mut self,
        sid: SpaceId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace.delete_space(sid);
        self.persist_state();
        self.close_modal(window, cx);
        self.show_toast("Space deleted (tabs kept in Global)", cx);
    }

    pub(crate) fn open_reset_settings_confirm(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = Some(ActiveModal::ConfirmResetSettings);
        self.sync_visible_webviews(window, cx);
        cx.notify();
    }

    pub(crate) fn open_glance_preview(
        &mut self,
        url: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = Some(ActiveModal::GlancePreview { url: url.into() });
        self.close_sidebar_peek(cx);
        self.sync_visible_webviews(window, cx);
        cx.notify();
    }

    /// WU-12: Moves keyboard focus strictly through Favorites -> Pinned -> Today (EC-05 focus rim).
    pub(crate) fn move_sidebar_focus(&mut self, forward: bool, cx: &mut Context<Self>) {
        let mut ordered: Vec<TabId> = Vec::new();
        for t in self.workspace.favorites_for_active_context() {
            ordered.push(t.id);
        }
        for t in self.workspace.pinned_for_active_context() {
            ordered.push(t.id);
        }
        for t in self.workspace.today_for_active_context() {
            ordered.push(t.id);
        }
        if ordered.is_empty() {
            return;
        }
        let cur_idx = self
            .keyboard_focused_tab_id
            .or(self.workspace.active_tab_id)
            .and_then(|id| ordered.iter().position(|&x| x == id))
            .unwrap_or(0);
        let next_idx = if forward {
            (cur_idx + 1) % ordered.len()
        } else {
            (cur_idx + ordered.len() - 1) % ordered.len()
        };
        self.keyboard_focused_tab_id = Some(ordered[next_idx]);
        self.notify_peek_win(cx);
        cx.notify();
    }

    /// WU-12: Archives every tab below `tab_id` in the current Today list.
    pub(crate) fn archive_tabs_below(
        &mut self,
        tab_id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids: Vec<TabId> = self
            .workspace
            .today_for_active_context()
            .into_iter()
            .map(|t| t.id)
            .collect();
        let Some(pos) = ids.iter().position(|&id| id == tab_id) else {
            self.show_toast("Archive Below applies to Today tabs", cx);
            return;
        };
        let to_archive = &ids[pos + 1..];
        if to_archive.is_empty() {
            self.show_toast("No tabs below to archive", cx);
            return;
        }
        let count = to_archive.len();
        for &tid in to_archive {
            self.close_tab(tid, window, cx);
        }
        self.show_toast(format!("Archived {count} tab(s) below"), cx);
    }

    pub(crate) fn open_little_arc_window(&mut self, url: String, cx: &mut Context<Self>) {
        let palette = self.palette();
        let pack_id = self.settings.active_icon_pack_id.clone();
        let bounds = gpui_kit::Bounds::centered(None, size(px(920.0), px(660.0)), cx);
        let _ = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui_kit::TitlebarOptions {
                    title: Some("Little Arc".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                kind: WindowKind::Normal,
                ..Default::default()
            },
            cx,
            move |_win, cx| {
                cx.new(|_| LittleArcWindowView {
                    url,
                    palette,
                    pack_id,
                })
            },
        );
    }

    pub(crate) fn open_uninstall_confirm(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = Some(ActiveModal::ConfirmUninstall);
        self.close_sidebar_peek(cx);
        self.sync_visible_webviews(window, cx);
        cx.notify();
    }

    pub(crate) fn launch_element_zapper(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.workspace.active_tab_id {
            if let Some(view) = self.live_views.get(&id).cloned() {
                view.update(cx, |wv, _| {
                    let _ = wv.evaluate_script(arc_boosts::ELEMENT_ZAPPER_JS);
                });
                self.show_toast("Click any page element to hide it (Esc cancels)", cx);
                return;
            }
        }
        self.show_toast("Open a website to use Element Zapper", cx);
    }

    pub(crate) fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_modal = None;
        if self.input_target == Some(TextInputTarget::SpaceName) {
            self.input_target = None;
        }
        self.sync_visible_webviews(window, cx);
        cx.notify();
    }

    pub(crate) fn copy_active_url(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.workspace.active_tab() {
            let url = if self.settings.clean_copy_url {
                strip_tracking_params(&tab.current_url)
            } else {
                tab.current_url.clone()
            };
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url));
            self.show_toast("Clean link copied", cx);
        }
    }

    pub(crate) fn export_settings_backup(&mut self, cx: &mut Context<Self>) {
        let dest = default_data_root().join("settings_backup.json");
        match self.store.export_settings(&self.settings, &dest) {
            Ok(()) => self.show_toast("Exported settings_backup.json", cx),
            Err(e) => self.show_toast(format!("Export failed: {e}"), cx),
        }
    }

    pub(crate) fn import_settings_backup(&mut self, cx: &mut Context<Self>) {
        let src = default_data_root().join("settings_backup.json");
        match self.store.import_settings(&src) {
            Ok(imported) => {
                self.settings = imported;
                self.workspace.default_search_template =
                    self.settings.search_engine.url_template().to_string();
                self.sync_registered_shortcuts();
                self.persist_state();
                self.show_toast("Imported settings_backup.json", cx);
                cx.notify();
            }
            Err(_) => self.show_toast("No settings_backup.json found", cx),
        }
    }

    pub(crate) fn export_bookmarks_html(&mut self, cx: &mut Context<Self>) {
        let dest = default_data_root().join("sara_bookmarks.html");
        match self.store.export_bookmarks_html(&self.bookmarks, &dest) {
            Ok(()) => self.show_toast("Exported sara_bookmarks.html", cx),
            Err(e) => self.show_toast(format!("Export failed: {e}"), cx),
        }
    }

    pub(crate) fn import_arc_sidebar_from_disk(&mut self, cx: &mut Context<Self>) {
        let src = default_data_root().join("StorableSidebar.json");
        let Ok(raw) = std::fs::read_to_string(&src) else {
            self.show_toast("Place StorableSidebar.json in %LOCALAPPDATA%\\sara", cx);
            return;
        };
        let profile = self.workspace.profiles[0].clone();
        match arc_storage::importer::import_storable_sidebar(&raw, &profile) {
            Ok(res) => {
                for s in res.spaces {
                    self.workspace.spaces.push(s);
                }
                for t in res.tabs {
                    self.workspace.tabs.push(t);
                }
                self.persist_state();
                self.show_toast(format!("Imported {} Arc tabs", res.imported_count), cx);
                cx.notify();
            }
            Err(e) => self.show_toast(format!("Import error: {e}"), cx),
        }
    }

    pub(crate) fn command_palette_items(&self) -> Vec<CommandItem> {
        let q = self.command_query.trim().to_lowercase();
        let new_tab_mode = self.command_mode == CommandMode::NewTab;
        let mut items = Vec::new();

        // Scoped SiteSearch (`Tab` after keyword)
        if let CommandScope::SiteSearch {
            label,
            url_template,
            ..
        } = &self.command_scope
        {
            let encoded = self.command_query.trim().replace(' ', "+");
            let url = url_template.replace("{query}", &encoded);
            items.push(CommandItem {
                icon: Icon::Search,
                label: if self.command_query.trim().is_empty() {
                    format!("Search {label}…")
                } else {
                    format!("Search {label} for “{}”", self.command_query.trim())
                },
                subtitle: (*label).to_string(),
                hint: "Enter".into(),
                action: if new_tab_mode {
                    CommandAction::OpenNewTab(url)
                } else {
                    CommandAction::Navigate(url)
                },
            });
            return items;
        }

        let actions_only = self.command_scope == CommandScope::Actions;

        // 1. Primary action: New tab (`Ctrl+T` / `+ New tab`) vs Replace current tab (`Ctrl+L` / URL pill)
        if !actions_only {
        if !q.is_empty() {
            items.push(CommandItem {
                icon: if new_tab_mode { Icon::Plus } else { Icon::Search },
                label: if new_tab_mode {
                    format!("Open “{}” in new tab", self.command_query.trim())
                } else {
                    format!("Go to or search “{}”", self.command_query.trim())
                },
                subtitle: if new_tab_mode {
                    format!("New tab · {}", self.settings.search_engine.label())
                } else {
                    format!("Current tab · {}", self.settings.search_engine.label())
                },
                hint: "Enter".into(),
                action: if new_tab_mode {
                    CommandAction::OpenNewTab(self.command_query.clone())
                } else {
                    CommandAction::Navigate(self.command_query.clone())
                },
            });
        } else if new_tab_mode {
            let target = self.settings.new_tab_target_url();
            items.push(CommandItem {
                icon: Icon::Plus,
                label: "New tab page".into(),
                subtitle: "Open a fresh Sara tab".into(),
                hint: "Enter".into(),
                action: CommandAction::OpenNewTab(target),
            });
        }

        // 2. Open Tabs
        for tab in self.workspace.tabs.iter().filter(|t| !is_internal_url(&t.current_url)) {
            if q.is_empty()
                || tab.title.to_lowercase().contains(&q)
                || tab.current_url.to_lowercase().contains(&q)
            {
                let space_name = tab
                    .space_id
                    .and_then(|sid| self.workspace.spaces.iter().find(|s| s.id == sid))
                    .map(|s| s.name.as_str())
                    .unwrap_or("Global");
                items.push(CommandItem {
                    icon: Icon::Globe,
                    label: tab.title.clone(),
                    subtitle: command_tab_subtitle(&tab.current_url, space_name),
                    hint: "Switch".into(),
                    action: CommandAction::SwitchTab(tab.id),
                });
            }
        }

        // 3. Bookmarks & History suggestions (when enabled)
        if self.settings.search_suggestions {
            for bm in self.bookmarks.iter().take(4) {
                if q.is_empty()
                    || bm.title.to_lowercase().contains(&q)
                    || bm.url.to_lowercase().contains(&q)
                {
                    items.push(CommandItem {
                        icon: Icon::BookmarkFilled,
                        label: bm.title.clone(),
                        subtitle: display_host(&bm.url),
                        hint: "Bookmark".into(),
                        action: if new_tab_mode {
                            CommandAction::OpenNewTab(bm.url.clone())
                        } else {
                            CommandAction::Navigate(bm.url.clone())
                        },
                    });
                }
            }
            if !q.is_empty() {
                for h in self.history.iter().rev().take(20) {
                    if h.title.to_lowercase().contains(&q) || h.url.to_lowercase().contains(&q) {
                        items.push(CommandItem {
                            icon: Icon::History,
                            label: h.title.clone(),
                            subtitle: display_host(&h.url),
                            hint: "History".into(),
                            action: if new_tab_mode {
                                CommandAction::OpenNewTab(h.url.clone())
                            } else {
                                CommandAction::Navigate(h.url.clone())
                            },
                        });
                    }
                }
            }
        }

        // 4. User-created Spaces
        for s in &self.workspace.spaces {
            if q.is_empty() || s.name.to_lowercase().contains(&q) {
                items.push(CommandItem {
                    icon: Icon::from_space_key(&s.icon),
                    label: format!("Switch to {}", s.name),
                    subtitle: "Space".into(),
                    hint: "Switch".into(),
                    action: CommandAction::SwitchSpace(Some(s.id)),
                });
            }
        }
        } // end if !actions_only

        // 5. Actions
        let actions = vec![
            (Icon::Split, "Toggle Split View", "ctrl+alt+s", CommandAction::ToggleSplit),
            (Icon::Reader, "Toggle Distill Mode (Reader)", "ctrl+d", CommandAction::ToggleDistill),
            (Icon::Bookmark, "Bookmark Current Page", "ctrl+shift+b", CommandAction::ToggleBookmark),
            (Icon::History, "Reopen Closed Tab", "ctrl+shift+t", CommandAction::ReopenClosed),
            (Icon::Plus, "Create Space", "", CommandAction::CreateSpace),
            (Icon::Sun, "Toggle Light / Dark Mode", "ctrl+shift+d", CommandAction::ToggleTheme),
            (Icon::Fullscreen, "Toggle Full-Screen", "f11", CommandAction::ToggleFullscreen),
            (Icon::Code, "Open Developer Tools", "f12", CommandAction::OpenDevTools),
            (Icon::Settings, "Open Settings", "ctrl+,", CommandAction::OpenSettings(SettingsSection::General)),
            (Icon::Route, "Link Routing Rules", "", CommandAction::OpenSettings(SettingsSection::Routing)),
            (Icon::Sparkles, "Site Boosts & Zapper", "", CommandAction::OpenSettings(SettingsSection::Boosts)),
        ];
        for (icon_k, label, hint, act) in actions {
            if q.is_empty() || label.to_lowercase().contains(&q) {
                items.push(CommandItem {
                    icon: icon_k,
                    label: label.to_string(),
                    subtitle: String::new(),
                    hint: hint.to_uppercase(),
                    action: act,
                });
            }
        }

        items.truncate(14);
        items
    }

    pub(crate) fn execute_command_index(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.command_palette_items();
        let Some(item) = items.get(idx).cloned() else {
            self.close_command_bar(window, cx);
            return;
        };
        match item.action {
            CommandAction::SwitchTab(tid) => self.activate_tab(tid, window, cx),
            CommandAction::Navigate(url) => self.navigate_active(&url, window, cx),
            CommandAction::OpenNewTab(url) => self.open_tab_with_url(&url, window, cx),
            CommandAction::SwitchSpace(sid) => self.switch_space(sid, window, cx),
            CommandAction::OpenSettings(sec) => {
                self.settings_section = sec;
                self.open_internal_singleton("sara://settings", window, cx);
            }
            CommandAction::ToggleSplit => self.toggle_split_view(window, cx),
            CommandAction::ToggleDistill => {
                self.close_command_bar(window, cx);
                self.toggle_distill_mode(cx);
            }
            CommandAction::ToggleTheme => {
                let next = if self.effective_dark_mode() {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                };
                self.set_theme_mode(next, cx);
                self.close_command_bar(window, cx);
            }
            CommandAction::ToggleBookmark => {
                if let Some(tid) = self.workspace.active_tab_id {
                    self.toggle_bookmark_for_tab(tid, cx);
                }
                self.close_command_bar(window, cx);
            }
            CommandAction::ReopenClosed => {
                self.close_command_bar(window, cx);
                self.reopen_closed_tab(window, cx);
            }
            CommandAction::CreateSpace => self.open_create_space_modal(window, cx),
            CommandAction::ToggleFullscreen => {
                self.is_fullscreen = !self.is_fullscreen;
                window.toggle_fullscreen();
                self.close_command_bar(window, cx);
            }
            CommandAction::OpenDevTools => {
                self.close_command_bar(window, cx);
                self.open_devtools(cx);
            }
        }
    }

    pub(crate) fn dispatch_shortcut(
        &mut self,
        chord: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let norm = chord.trim().to_lowercase();
        if norm == self.settings.shortcut("command_bar") {
            self.open_command_bar("", CommandMode::NewTab, window, cx);
            return true;
        }
        if norm == self.settings.shortcut("focus_url") {
            let cur = self
                .workspace
                .active_tab()
                .map(|t| t.current_url.clone())
                .filter(|u| !is_internal_url(u))
                .unwrap_or_default();
            self.open_command_bar(&cur, CommandMode::ReplaceCurrent, window, cx);
            return true;
        }
        if norm == self.settings.shortcut("close_tab") {
            if let Some(tid) = self.workspace.active_tab_id {
                self.close_tab(tid, window, cx);
            }
            return true;
        }
        if norm == self.settings.shortcut("reload_page") || norm == "f5" {
            self.reload_active_tab(cx);
            return true;
        }
        if norm == "alt+left" {
            self.go_back_active(cx);
            return true;
        }
        if norm == "alt+right" {
            self.go_forward_active(cx);
            return true;
        }
        if norm == "ctrl+tab" {
            self.cycle_tab(true, window, cx);
            return true;
        }
        if norm == "ctrl+shift+tab" {
            self.cycle_tab(false, window, cx);
            return true;
        }
        if norm == self.settings.shortcut("toggle_sidebar") {
            self.toggle_sidebar(cx);
            return true;
        }
        if norm == self.settings.shortcut("split_view") {
            self.toggle_split_view(window, cx);
            return true;
        }
        if norm == self.settings.shortcut("distill_mode") {
            self.toggle_distill_mode(cx);
            return true;
        }
        if norm == self.settings.shortcut("toggle_theme") {
            let next = if self.effective_dark_mode() {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            self.set_theme_mode(next, cx);
            return true;
        }
        if norm == self.settings.shortcut("reopen_closed") {
            self.reopen_closed_tab(window, cx);
            return true;
        }
        if norm == self.settings.shortcut("bookmark_page") {
            if let Some(tid) = self.workspace.active_tab_id {
                self.toggle_bookmark_for_tab(tid, cx);
            }
            return true;
        }
        if norm == self.settings.shortcut("open_settings") {
            self.open_internal_singleton("sara://settings", window, cx);
            return true;
        }
        if norm == self.settings.shortcut("open_history") {
            self.open_internal_singleton("sara://history", window, cx);
            return true;
        }
        if norm == self.settings.shortcut("open_downloads") {
            self.open_internal_singleton("sara://downloads", window, cx);
            return true;
        }
        if norm == self.settings.shortcut("find_in_page") {
            self.find_open = !self.find_open;
            if self.find_open && !self.workspace.sidebar_open {
                self.toggle_sidebar(cx);
            }
            self.input_target = if self.find_open {
                Some(TextInputTarget::FindInPage)
            } else {
                None
            };
            if self.find_open {
                window.focus(&self.focus_handle, cx);
            }
            cx.notify();
            return true;
        }
        if norm == self.settings.shortcut("toggle_fullscreen") {
            self.is_fullscreen = !self.is_fullscreen;
            window.toggle_fullscreen();
            cx.notify();
            return true;
        }
        if norm == self.settings.shortcut("open_devtools") {
            self.open_devtools(cx);
            return true;
        }
        if norm == "ctrl+alt+up" {
            self.move_sidebar_focus(false, cx);
            return true;
        }
        if norm == "ctrl+alt+down" {
            self.move_sidebar_focus(true, cx);
            return true;
        }
        if norm == "ctrl+alt+n" {
            let url = self
                .workspace
                .active_tab()
                .map(|t| t.current_url.clone())
                .unwrap_or_else(|| "sara://newtab".into());
            self.open_little_arc_window(url, cx);
            return true;
        }
        if norm == self.settings.shortcut("clean_copy") {
            self.copy_active_url(cx);
            return true;
        }
        false
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chord = chord_from_key_event(event);
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        // Interactive shortcut rebinding mode
        if let Some(cmd_id) = self.capturing_shortcut.clone() {
            if key == "escape" {
                self.capturing_shortcut = None;
                cx.notify();
                return;
            }
            if !matches!(key, "control" | "shift" | "alt" | "meta") {
                self.settings.shortcuts.insert(cmd_id, chord);
                self.capturing_shortcut = None;
                self.sync_registered_shortcuts();
                self.persist_state();
                self.show_toast("Shortcut updated", cx);
                cx.notify();
            }
            return;
        }

        // Shared dynamic shortcut dispatch (identical to WebView2 AcceleratorKeyPressed)
        if self.dispatch_shortcut(&chord, window, cx) {
            return;
        }

        // Escape dismisses active overlays (EC-10: cancels active tab drag with zero mutation)
        if key == "escape" {
            if self.dragging_tab_id.take().is_some() {
                cx.notify();
                return;
            }
            if self.active_modal.is_some() {
                self.close_modal(window, cx);
                return;
            }
            if self.command_open {
                // EC-06: First Escape returns to opening state; second Escape closes.
                let dirty = self.command_scope != CommandScope::Default
                    || self.command_query != self.command_open_query;
                if dirty && !self.command_escaped_once {
                    self.command_scope = CommandScope::Default;
                    self.command_query = self.command_open_query.clone();
                    self.command_prior_query.clear();
                    self.command_selected = 0;
                    self.command_escaped_once = true;
                    cx.notify();
                    return;
                }
                self.close_command_bar(window, cx);
                return;
            }
            if self.find_open {
                self.find_open = false;
                self.input_target = None;
                cx.notify();
                return;
            }
            if self.show_kavacha_panel {
                self.show_kavacha_panel = false;
                cx.notify();
                return;
            }
        }

        // Scope + Arrow navigation inside Command Palette
        if self.command_open {
            if key == "tab" && self.command_scope == CommandScope::Default {
                if self.command_query.trim().is_empty() {
                    self.command_prior_query.clear();
                    self.command_scope = CommandScope::Actions;
                    self.command_selected = 0;
                    self.command_escaped_once = false;
                    cx.notify();
                    return;
                } else if let Some(scope) = match_site_search(&self.command_query) {
                    self.command_prior_query = self.command_query.clone();
                    self.command_query.clear();
                    self.command_scope = scope;
                    self.command_selected = 0;
                    self.command_escaped_once = false;
                    cx.notify();
                    return;
                }
            }
            if key == "down" {
                let len = self.command_palette_items().len();
                if len > 0 {
                    self.command_selected = (self.command_selected + 1) % len;
                    cx.notify();
                }
                return;
            }
            if key == "up" {
                let len = self.command_palette_items().len();
                if len > 0 {
                    self.command_selected = (self.command_selected + len - 1) % len;
                    cx.notify();
                }
                return;
            }
            if key == "enter" {
                if mods.alt && !self.command_query.trim().is_empty() {
                    let q = self.command_query.clone();
                    if self.command_mode == CommandMode::NewTab {
                        self.navigate_active(&q, window, cx);
                    } else {
                        self.open_tab_with_url(&q, window, cx);
                    }
                } else {
                    self.execute_command_index(self.command_selected, window, cx);
                }
                return;
            }
        }

        // Enter inside Space Editor modal saves
        if matches!(self.active_modal, Some(ActiveModal::SpaceEditor { .. })) && key == "enter" {
            self.commit_space_editor(window, cx);
            return;
        }

        // Enter inside Find in Page runs window.find()
        if self.input_target == Some(TextInputTarget::FindInPage) && key == "enter" {
            let needle = serde_json::to_string(&self.find_query).unwrap_or_else(|_| "\"\"".into());
            if let Some(id) = self.workspace.active_tab_id {
                if let Some(view) = self.live_views.get(&id).cloned() {
                    view.update(cx, |wv, _| {
                        let _ = wv.evaluate_script(&format!("window.find({needle})"));
                    });
                }
            }
            return;
        }

        // Active text buffer typing
        let Some(target) = self.input_target else {
            return;
        };
        if key == "backspace" && target == TextInputTarget::CommandBar && self.command_query.is_empty() {
            // EC-06: Backspace on empty scoped field leaves scope & restores prior query;
            // second Backspace on empty unscoped field is a no-op.
            if self.command_scope != CommandScope::Default {
                self.command_scope = CommandScope::Default;
                self.command_query = std::mem::take(&mut self.command_prior_query);
                self.command_selected = 0;
                cx.notify();
            }
            return;
        }
        let buf = match target {
            TextInputTarget::CommandBar => &mut self.command_query,
            TextInputTarget::SettingsSearch => &mut self.settings_search,
            TextInputTarget::SpaceName => &mut self.space_draft_name,
            TextInputTarget::FindInPage => &mut self.find_query,
        };
        if key == "backspace" {
            buf.pop();
            if target == TextInputTarget::CommandBar {
                self.command_selected = 0;
                self.command_escaped_once = false;
            }
            cx.notify();
        } else if mods.control && key.eq_ignore_ascii_case("v") {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    buf.push_str(text.trim());
                    cx.notify();
                }
            }
        } else if !mods.control && !mods.alt {
            if let Some(ch) = &event.keystroke.key_char {
                buf.push_str(ch);
                if target == TextInputTarget::CommandBar {
                    self.command_selected = 0;
                }
                cx.notify();
            } else if key.len() == 1 {
                buf.push_str(key);
                if target == TextInputTarget::CommandBar {
                    self.command_selected = 0;
                }
                cx.notify();
            }
        }
    }

    fn render_pane(
        &self,
        tab: Option<&Tab>,
        palette: SaraPalette,
        is_split_primary: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let r = self.settings.corner_radius;
        let pack_id = self.settings.active_icon_pack_id.clone();

        let Some(tab) = tab else {
            return self.render_sunya_new_tab(palette, cx).into_any_element();
        };
        match tab.current_url.as_str() {
            "sara://newtab" => return self.render_sunya_new_tab(palette, cx).into_any_element(),
            "sara://settings" => return self.render_settings_page(palette, cx).into_any_element(),
            "sara://bookmarks" => return self.render_bookmarks_page(palette, cx).into_any_element(),
            "sara://history" => return self.render_history_page(palette, cx).into_any_element(),
            "sara://downloads" => return self.render_downloads_page(palette, cx).into_any_element(),
            "sara://archive" => return self.render_archive_page(palette, cx).into_any_element(),
            _ => {}
        }

        let is_in_split = self.split_tab_id.is_some();
        let pane_focused = is_in_split
            && (self.split_focused_tab_id == Some(tab.id)
                || (self.split_focused_tab_id.is_none() && is_split_primary));
        let webview = self.live_views.get(&tab.id).cloned();
        let is_loading = tab.nav.is_loading;
        let tid = tab.id;
        let host = display_host(&tab.current_url);
        let border_col: gpui_kit::Hsla = if pane_focused {
            with_alpha(palette.accent, 0.9)
        } else if is_in_split {
            rgba(palette.border_glass).into() // DESIGN.md §5 --border-glass: rgba(255,255,255,0.4)
        } else {
            with_alpha(palette.accent, 0.25)
        };

        div()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .h_full()
            .rounded(px(r.card()))
            .overflow_hidden()
            .bg(rgba(palette.paper))
            .border_1()
            .border_color(border_col)
            .flex()
            .flex_col()
            // EC-07: Split panes ALWAYS display their own full pane bar even if topbar auto-hides.
            .when(is_in_split, |card| {
                card.child(
                    div()
                        .w_full()
                        .h(px(32.0))
                        .flex_shrink_0()
                        .px(px(8.0))
                        .border_b_1()
                        .border_color(rgba(palette.line))
                        .bg(rgba(palette.sidebar_bg))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .child(small_btn_keyed(
                                    ("sp-back", tid.0.as_u128() as usize),
                                    Icon::Back,
                                    &pack_id,
                                    palette.ink_soft,
                                    palette,
                                    cx.listener(move |this, _, _, cx| {
                                        this.split_focused_tab_id = Some(tid);
                                        if let Some(v) = this.live_views.get(&tid).cloned() {
                                            v.update(cx, |wv, _| { let _ = wv.back(); });
                                        }
                                        cx.notify();
                                    }),
                                ))
                                .child(small_btn_keyed(
                                    ("sp-fwd", tid.0.as_u128() as usize),
                                    Icon::Forward,
                                    &pack_id,
                                    palette.ink_soft,
                                    palette,
                                    cx.listener(move |this, _, _, cx| {
                                        this.split_focused_tab_id = Some(tid);
                                        if let Some(v) = this.live_views.get(&tid).cloned() {
                                            v.update(cx, |wv, _| { let _ = wv.evaluate_script("history.forward()"); });
                                        }
                                        cx.notify();
                                    }),
                                ))
                                // EC-08: Reload transfers focus ring to this pane; unfocused pane drops to essentials.
                                .when(pane_focused, |bar| {
                                    bar.child(small_btn_keyed(
                                        ("sp-rel", tid.0.as_u128() as usize),
                                        Icon::Reload,
                                        &pack_id,
                                        palette.ink,
                                        palette,
                                        cx.listener(move |this, _, _, cx| {
                                            this.split_focused_tab_id = Some(tid);
                                            if let Some(v) = this.live_views.get(&tid).cloned() {
                                                v.update(cx, |wv, _| { let _ = wv.evaluate_script("location.reload()"); });
                                            }
                                            cx.notify();
                                        }),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .id(("sp-host", tid.0.as_u128() as usize))
                                .flex_1()
                                .truncate()
                                .text_size(px(12.0))
                                .text_color(rgba(palette.ink_soft))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.split_focused_tab_id = Some(tid);
                                    cx.notify();
                                }))
                                .child(host),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .when(pane_focused, |bar| {
                                    bar.child(small_btn_keyed(
                                        ("sp-exp", tid.0.as_u128() as usize),
                                        Icon::Split,
                                        &pack_id,
                                        palette.accent,
                                        palette,
                                        cx.listener(move |this, _, window, cx| {
                                            // Expand focused pane into standalone tab (without closing the other tab).
                                            this.split_tab_id = None;
                                            this.split_focused_tab_id = None;
                                            this.activate_tab(tid, window, cx);
                                        }),
                                    ))
                                })
                                .child(small_btn_keyed(
                                    ("sp-cls", tid.0.as_u128() as usize),
                                    Icon::Close,
                                    &pack_id,
                                    palette.ink_soft,
                                    palette,
                                    cx.listener(move |this, _, window, cx| {
                                        this.close_tab(tid, window, cx);
                                    }),
                                )),
                        ),
                )
            })
            .when(is_loading, |card| {
                card.child(div().w_full().h(px(2.5)).bg(rgba(palette.accent)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_hidden()
                    .when_some(webview, |body, wv| body.child(wv))
                    .when(!self.live_views.contains_key(&tab.id), |body| {
                        body.flex().items_center().justify_center().child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .text_size(px(13.5))
                                .text_color(rgba(palette.ink_soft))
                                .child(icon_in_pack(Icon::Globe, 18.0, palette.accent, &pack_id))
                                .child("Opening page…"),
                        )
                    }),
            )
            .into_any_element()
    }
}

impl Render for SaraBrowserView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.drain_engine_events() {
            cx.notify();
        }

        let is_window_focused = window.is_window_active();
        // EC-16: Glance is an in-window modal preview and disappears when window loses focus.
        if !is_window_focused && matches!(self.active_modal, Some(ActiveModal::GlancePreview { .. })) {
            self.active_modal = None;
            self.sync_visible_webviews(window, cx);
        }
        let palette = self.palette();
        let sidebar_bg = self.current_sidebar_bg(palette);
        let pack_id = self.settings.active_icon_pack_id.clone();
        let active_tab = self.workspace.active_tab().cloned();
        let split_tab = self
            .split_tab_id
            .and_then(|id| self.workspace.tabs.iter().find(|t| t.id == id))
            .cloned();
        let active_url = active_tab
            .as_ref()
            .map(|t| t.current_url.clone())
            .unwrap_or_default();
        let on_internal = is_internal_url(&active_url);

        let cur_sidebar_w = self.settings.sidebar_width.clamp(220.0, 420.0);
        let cur_topbar_h = if on_internal || self.command_open || self.active_modal.is_some() {
            28.0
        } else {
            self.topbar_anim.get().max(6.0)
        };
        let topbar_collapsed = cur_topbar_h < 16.0;
        let close_hov = self.close_btn_hovered;
        let main_win = self.main_win_handle;

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .flex()
            .flex_row()
            .bg(rgba(palette.window_bg))
            .text_color(rgba(palette.ink))
            // === WU-01: Docked Left Sidebar (no box-shadow, 1px right hairline, unfocused dim 0.9) ===
            .when(self.workspace.sidebar_open, |root| {
                root.child(
                    div()
                        .w(px(cur_sidebar_w))
                        .h_full()
                        .flex_shrink_0()
                        .overflow_hidden()
                        .bg(rgba(sidebar_bg))
                        .border_r_1()
                        .border_color(rgba(palette.sidebar_border))
                        .when(!is_window_focused, |s| s.opacity(0.9))
                        .child(self.render_sidebar_content(false, main_win, cur_sidebar_w, palette, cx)),
                )
            })
            // === WU-02: Collapsed left edge trigger (driven cleanly by GetCursorPos state machine) ===
            .when(!self.workspace.sidebar_open, |root| {
                root.child(
                    div()
                        .id("expand-sidebar")
                        .w(px(10.0))
                        .h_full()
                        .flex_shrink_0()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(palette.surface_hover)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sidebar(cx);
                        })),
                )
            })
            // === Right Main Area (min_w 0 / min_h 0 prevents WebView2 overflow) ===
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    .h_full()
                    .flex()
                    .flex_col()
                    .pr(if topbar_collapsed { px(2.0) } else { px(8.0) })
                    .pb(if topbar_collapsed { px(2.0) } else { px(8.0) })
                    // Animated Auto-Hiding Top Bar + Native Windows 11 Caption Controls (Min / Max / Close)
                    .child(
                        div()
                            .id("topbar-strip")
                            .w_full()
                            .h(px(cur_topbar_h))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_between()
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                if *hovered && this.topbar_hidden {
                                    this.set_topbar_hidden(false, cx);
                                }
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .h_full()
                                    .window_control_area(WindowControlArea::Drag),
                            )
                            .when(!topbar_collapsed, |bar| {
                                bar.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(1.0))
                                        .child(
                                            div()
                                                .id("win-min")
                                                .w(px(44.0))
                                                .h(px(28.0))
                                                .rounded(px(5.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(palette.surface_hover)))
                                                .on_click(|_, window, _| {
                                                    window.minimize_window();
                                                })
                                                .child(icon_in_pack(
                                                    Icon::WinMin,
                                                    11.5,
                                                    palette.ink,
                                                    &pack_id,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .id("win-max")
                                                .w(px(44.0))
                                                .h(px(28.0))
                                                .rounded(px(5.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(palette.surface_hover)))
                                                .on_click(|_, window, _| {
                                                    window.zoom_window();
                                                })
                                                .child(icon_in_pack(
                                                    Icon::WinMax,
                                                    11.0,
                                                    palette.ink,
                                                    &pack_id,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .id("win-close")
                                                .w(px(46.0))
                                                .h(px(28.0))
                                                .rounded(px(5.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .bg(if close_hov {
                                                    rgba(palette.close_red)
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                                    if this.close_btn_hovered != *hovered {
                                                        this.close_btn_hovered = *hovered;
                                                        cx.notify();
                                                    }
                                                }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.persist_state();
                                                    this.close_sidebar_peek(cx);
                                                    cx.quit();
                                                }))
                                                .child(icon_in_pack(
                                                    Icon::WinClose,
                                                    12.0,
                                                    if close_hov { 0xFFFFFFFF } else { palette.ink },
                                                    &pack_id,
                                                )),
                                        ),
                                )
                            }),
                    )
                    // Main View Area: Modal | Command Palette | Split View | Single Page Card
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(0.0))
                            .w_full()
                            .overflow_hidden()
                            .when_some(self.active_modal.clone(), |area, modal| {
                                area.child(self.render_modal(&modal, palette, cx))
                            })
                            .when(self.active_modal.is_none() && self.command_open, |area| {
                                area.child(self.render_command_bar(palette, cx))
                            })
                            .when(self.active_modal.is_none() && !self.command_open, |area| {
                                let has_split = split_tab.is_some();
                                area.flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(self.render_pane(
                                        active_tab.as_ref(),
                                        palette,
                                        has_split,
                                        cx,
                                    ))
                                    .when_some(split_tab, |row, second| {
                                        row.child(self.render_pane(
                                            Some(&second),
                                            palette,
                                            false,
                                            cx,
                                        ))
                                    })
                            }),
                    ),
            )
    }
}

impl SaraBrowserView {
    #[allow(clippy::too_many_arguments)]
    fn render_sidebar_content(
        &self,
        is_overlay: bool,
        main_win: AnyWindowHandle,
        sidebar_w: f32,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let density = self.settings.density;
        let tab_h = density.tab_height();
        let fav_h = density.fav_height();
        let row_gap = density.row_gap();
        let text_scale = self.settings.text_scale;
        let tab_font = (13.0 * text_scale).round();

        let active_space = self.workspace.active_space().cloned();
        let active_tab_id = self.workspace.active_tab_id;
        let active_tab = self.workspace.active_tab().cloned();
        let active_url = active_tab
            .as_ref()
            .map(|t| t.current_url.clone())
            .unwrap_or_default();
        let active_is_loading = active_tab.as_ref().is_some_and(|t| t.nav.is_loading);
        let show_url_accessories =
            self.header_hovered || self.show_kavacha_panel || self.keyboard_focused_tab_id.is_some();
        let on_internal = is_internal_url(&active_url);
        let kavacha_on = self.adblocker.is_shield_enabled_for_url(&active_url);
        let is_bookmarked = !on_internal && self.bookmarks.iter().any(|b| b.url == active_url);

        let favorites: Vec<_> = self
            .workspace
            .favorites_for_active_context()
            .into_iter()
            .cloned()
            .collect();
        let pinned: Vec<_> = self
            .workspace
            .pinned_for_active_context()
            .into_iter()
            .cloned()
            .collect();
        let today: Vec<_> = self
            .workspace
            .today_for_active_context()
            .into_iter()
            .cloned()
            .collect();

        let context_title = active_space
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Global".to_string());
        let context_icon = active_space
            .as_ref()
            .map(|s| Icon::from_space_key(&s.icon))
            .unwrap_or(Icon::Globe);
        let weak = cx.entity().downgrade();
        let cmd_hint = self.settings.shortcut("command_bar").to_uppercase();
        let show_favorites = self.settings.show_favorites;
        let show_kavacha = self.show_kavacha_panel;
        let total_blocked = self.adblocker.total_blocked();
        let find_open = self.find_open;
        let find_query = self.find_query.clone();
        let has_split = self.split_tab_id.is_some();
        let toast = self.toast.clone();
        let active_space_id = self.workspace.active_space_id;
        let spaces = self.workspace.spaces.clone();
        let spaces_empty = spaces.is_empty();
        let has_active_space = active_space.is_some();

        let mut pinned_els = Vec::with_capacity(pinned.len());
        for tab in pinned {
            pinned_els.push(self.render_tab_row(
                tab,
                true,
                active_tab_id,
                tab_h,
                tab_font,
                &pack_id,
                palette,
                is_overlay,
                main_win,
                cx,
            ));
        }
        let today_count = today.len();
        let mut today_els = Vec::with_capacity(today_count);
        for tab in today {
            today_els.push(self.render_tab_row(
                tab,
                false,
                active_tab_id,
                tab_h,
                tab_font,
                &pack_id,
                palette,
                is_overlay,
                main_win,
                cx,
            ));
        }

        let fav_els: Vec<_> = favorites
            .into_iter()
            .map(|tab| {
                let tid = tab.id;
                let is_active = Some(tid) == active_tab_id;
                let badge = tab.effective_badge_color();
                let mono = tab.monogram();
                let weak_r = weak.clone();
                div()
                    .id(("fav", tid.0.as_u128() as usize))
                    .w(px(74.0))
                    .h(px(fav_h))
                    .rounded(px(r.control()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if is_active {
                        rgba(palette.paper)
                    } else {
                        rgba(palette.surface_quiet)
                    })
                    .border_1()
                    .border_color(if is_active {
                        rgba(palette.accent)
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(|s| s.bg(rgba(palette.surface_hover)))
                    .on_click(on_main_click(is_overlay, main_win, weak.clone(), move |this, window, cx| {
                        this.activate_tab(tid, window, cx);
                    }))
                    .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                        cx.stop_propagation();
                        let weak_r = weak_r.clone();
                        if is_overlay {
                            let _ = main_win.update(cx, |_, mw, cx| {
                                let _ = weak_r.update(cx, |this, cx| {
                                    this.close_sidebar_peek(cx);
                                    this.active_modal = Some(ActiveModal::TabContextMenu { tab_id: tid });
                                    this.sync_visible_webviews(mw, cx);
                                    cx.notify();
                                });
                            });
                        } else {
                            let _ = weak_r.update(cx, |this, cx| {
                                this.active_modal = Some(ActiveModal::TabContextMenu { tab_id: tid });
                                this.sync_visible_webviews(window, cx);
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        div()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(7.0))
                            .bg(rgba(badge))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .text_color(rgba(0xFBFAF7FF))
                            .child(mono),
                    )
            })
            .collect();

        let space_dot_els: Vec<_> = spaces
            .into_iter()
            .map(|s| {
                let sid = s.id;
                let is_act = active_space_id == Some(sid);
                let s_accent = s.theme.accent;
                let s_icon = Icon::from_space_key(&s.icon);
                let weak_r = weak.clone();
                div()
                    .id(("sp-dot", sid.0.as_u128() as usize))
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if is_act {
                        rgba(s_accent)
                    } else {
                        rgba(palette.surface_quiet)
                    })
                    .hover(|st| st.bg(rgba(if is_act { s_accent } else { palette.surface_hover })))
                    .on_click(on_main_click(is_overlay, main_win, weak.clone(), move |this, window, cx| {
                        this.switch_space(Some(sid), window, cx);
                    }))
                    .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                        cx.stop_propagation();
                        let weak_r = weak_r.clone();
                        if is_overlay {
                            let _ = main_win.update(cx, |_, mw, cx| {
                                let _ = weak_r.update(cx, |this, cx| {
                                    this.close_sidebar_peek(cx);
                                    this.open_edit_space_modal(sid, mw, cx);
                                });
                            });
                        } else {
                            let _ = weak_r.update(cx, |this, cx| {
                                this.open_edit_space_modal(sid, window, cx);
                            });
                        }
                    })
                    .child(icon_in_pack(
                        s_icon,
                        14.0,
                        if is_act { 0xFFFFFFFF } else { s_accent },
                        &pack_id,
                    ))
            })
            .collect();
        let has_active_download = self
            .downloads
            .iter()
            .any(|d| d.status == DownloadStatus::InProgress);

        div()
            .w(px(sidebar_w))
            .h_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_between()
            .px(px(12.0))
            .pt(px(10.0))
            .pb(px(10.0))
            .gap(px(10.0))
            // Top scrollable section
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .overflow_hidden()
                    // WU-06: Sidebar Header + On-demand URL Pill (EC-13 hover-only accessories, EC-14 state-driven reload/stop)
                    .child(
                        div()
                            .id("sidebar-header-zone")
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                if this.header_hovered != *hovered {
                                    this.header_hovered = *hovered;
                                    this.notify_peek_win(cx);
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(34.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(3.0))
                                            .child(
                                                div()
                                                    .id("brand-home")
                                                    .pr(px(6.0))
                                                    .cursor_pointer()
                                                    .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                                        this.navigate_active("sara://newtab", window, cx);
                                                    }))
                                                    .child(bindu_mark(24.0, palette.ink, palette.accent)),
                                            )
                                            .child(nav_btn("nav-back", Icon::Back, &pack_id, palette, r.control(), on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                                this.go_back_active(cx);
                                            })))
                                            .child(nav_btn("nav-fwd", Icon::Forward, &pack_id, palette, r.control(), on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                                this.go_forward_active(cx);
                                            })))
                                            // EC-14: state-driven Reload <-> Stop swap (no rotation).
                                            .child(nav_btn(
                                                "nav-reload",
                                                if active_is_loading { Icon::Close } else { Icon::Reload },
                                                &pack_id,
                                                palette,
                                                r.control(),
                                                on_main_click(is_overlay, main_win, weak.clone(), move |this, _, cx| {
                                                    if active_is_loading {
                                                        if let Some(id) = this.workspace.active_tab_id {
                                                            if let Some(v) = this.live_views.get(&id).cloned() {
                                                                v.update(cx, |wv, _| { let _ = wv.evaluate_script("window.stop()"); });
                                                            }
                                                        }
                                                    } else {
                                                        this.reload_active_tab(cx);
                                                    }
                                                }),
                                            )),
                                    )
                                    .child(nav_btn("toggle-sidebar", Icon::Sidebar, &pack_id, palette, r.control(), on_main_click(is_overlay, main_win, weak.clone(), move |this, _, cx| {
                                        this.toggle_sidebar(cx);
                                    }))),
                            )
                            // URL Pill: 36px tall, 10px radius, host-only 13px at rest, no lock/globe, accessories mounted only while hovered
                            .child(
                                div()
                                    .w_full()
                                    .h(px(36.0))
                                    .px(px(10.0))
                                    .rounded(px(10.0))
                                    .bg(if palette.is_dark {
                                        rgba(palette.surface_quiet) // rgba(255,255,255,0.10)
                                    } else {
                                        rgba(0x0000000D) // ~5% black over light theme
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .id("url-pill")
                                            .flex_1()
                                            .truncate()
                                            .text_size(px(13.0))
                                            .text_color(if palette.is_dark {
                                                rgba(palette.ink)
                                            } else {
                                                rgba(0x1A1A1FDD) // ~87% ink on light theme
                                            })
                                            .cursor_text()
                                            .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                                let cur = this.workspace.active_tab().map(|t| t.current_url.clone()).filter(|u| !is_internal_url(u)).unwrap_or_default();
                                                this.open_command_bar(&cur, CommandMode::ReplaceCurrent, window, cx);
                                            }))
                                            .child(display_host(&active_url)),
                                    )
                                    // EC-13: accessories absent from tree when header is not hovered.
                                    .when(show_url_accessories, |pill| {
                                        pill.child(
                                            div()
                                                .id("kavacha-btn")
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .rounded_full()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(palette.surface_hover)))
                                                .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                                    this.show_kavacha_panel = !this.show_kavacha_panel;
                                                    this.notify_peek_win(cx);
                                                    cx.notify();
                                                }))
                                                .child(kavacha_dot(8.5, palette, kavacha_on)),
                                        )
                                        .child(small_btn("bm-btn", if is_bookmarked { Icon::BookmarkFilled } else { Icon::Bookmark }, &pack_id, if is_bookmarked { palette.accent } else { palette.ink_soft }, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                            if let Some(tid) = this.workspace.active_tab_id {
                                                this.toggle_bookmark_for_tab(tid, cx);
                                                this.notify_peek_win(cx);
                                            }
                                        })))
                                        .child(small_btn("reader-btn", Icon::Reader, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                            this.toggle_distill_mode(cx);
                                        })))
                                        .child(small_btn("copy-btn", Icon::Share, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                            this.copy_active_url(cx);
                                            this.notify_peek_win(cx);
                                        })))
                                    }),
                            ),
                    )
                    // Kavacha shield popover
                    .when(show_kavacha, |col| {
                        let host = display_host(&active_url);
                        col.child(
                            div()
                                .w_full()
                                .p(px(11.0))
                                .rounded(px(r.control()))
                                .bg(rgba(palette.paper))
                                .border_1()
                                .border_color(rgba(palette.line))
                                .flex()
                                .flex_col()
                                .gap(px(7.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .text_size(px(12.5))
                                                .child(kavacha_dot(7.5, palette, kavacha_on))
                                                .child(if kavacha_on { "Page is clean" } else { "Shield paused" }),
                                        )
                                        .child(
                                            div()
                                                .id("kav-tog")
                                                .cursor_pointer()
                                                .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                                    let url = this.workspace.active_tab().map(|t| t.current_url.clone()).unwrap_or_default();
                                                    this.adblocker.toggle_site_shield(&url);
                                                    this.notify_peek_win(cx);
                                                    cx.notify();
                                                }))
                                                .child(toggle_pill(kavacha_on, palette.sage, palette)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(rgba(palette.ink_soft))
                                        .child(format!("{host} · {total_blocked} blocked")),
                                ),
                        )
                    })
                    // Optional Find-in-Page inline strip
                    .when(find_open, |col| {
                        col.child(
                            div()
                                .w_full()
                                .h(px(34.0))
                                .px(px(10.0))
                                .rounded(px(r.control()))
                                .bg(rgba(palette.paper))
                                .border_1()
                                .border_color(rgba(palette.accent))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(icon_in_pack(Icon::Search, 14.0, palette.ink_soft, &pack_id))
                                .child(
                                    div()
                                        .flex_1()
                                        .truncate()
                                        .text_size(px(12.0))
                                        .child(if find_query.is_empty() {
                                            "Find in page…".to_string()
                                        } else {
                                            format!("{find_query}|")
                                        }),
                                )
                                .child(small_btn("find-close", Icon::Close, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, _, cx| {
                                    this.find_open = false;
                                    this.input_target = None;
                                    this.notify_peek_win(cx);
                                    cx.notify();
                                }))),
                        )
                    })
                    // Favorites Grid
                    .when(show_favorites && !fav_els.is_empty(), |col| {
                        col.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(fav_els),
                        )
                    })
                    // Context Header (Global OR User-Created Space)
                    .child(
                        div()
                            .w_full()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(rgba(palette.line))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon_in_pack(
                                        context_icon,
                                        15.0,
                                        if has_active_space { palette.accent } else { palette.ink_soft },
                                        &pack_id,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(rgba(palette.ink))
                                            .child(context_title),
                                    ),
                            )
                            .child(small_btn("ctx-settings", Icon::More, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.close_sidebar_peek(cx);
                                this.active_modal = Some(ActiveModal::ContextPanelMenu);
                                this.sync_visible_webviews(window, cx);
                                cx.notify();
                            }))),
                    )
                    // "+ New tab   Ctrl+T"
                    .child(
                        div()
                            .id("new-tab-btn")
                            .w_full()
                            .h(px(tab_h))
                            .px(px(8.0))
                            .rounded(px(r.control()))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(palette.surface_hover)))
                            .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.open_command_bar("", CommandMode::NewTab, window, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_size(px(tab_font))
                                    .text_color(rgba(palette.ink_soft))
                                    .child(icon_in_pack(Icon::Plus, 16.0, palette.ink_soft, &pack_id))
                                    .child("New tab"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(palette.ink_soft))
                                    .child(cmd_hint),
                            ),
                    )
                    // Split View Banner
                    .when(has_split, |col| {
                        col.child(
                            div()
                                .w_full()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(r.control()))
                                .bg(rgba(palette.select_wash))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .text_size(px(12.0))
                                        .child(icon_in_pack(Icon::Split, 14.0, palette.accent, &pack_id))
                                        .child("Split view · 2"),
                                )
                                .child(
                                    div()
                                        .id("exit-split")
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(6.0))
                                        .bg(rgba(palette.accent))
                                        .text_size(px(11.0))
                                        .text_color(rgba(0xFBFAF7FF))
                                        .cursor_pointer()
                                        .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                            this.split_tab_id = None;
                                            this.sync_visible_webviews(window, cx);
                                            this.notify_peek_win(cx);
                                            cx.notify();
                                        }))
                                        .child("Exit"),
                                ),
                        )
                    })
                    // Scrollable Pinned + Today tab list
                    .child(
                        div()
                            .id("sidebar-tabs-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(row_gap))
                            .children(pinned_els)
                            .child(
                                div()
                                    .w_full()
                                    .px(px(8.0))
                                    .pt(px(6.0))
                                    .pb(px(2.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgba(palette.ink_soft))
                                            .child("Tabs"),
                                    )
                                    .when(today_count > 1, |hdr| {
                                        hdr.child(
                                            div()
                                                .id("clear-today-btn")
                                                .px(px(6.0))
                                                .py(px(1.5))
                                                .rounded(px(5.0))
                                                .text_size(px(11.0))
                                                .text_color(rgba(palette.ink_soft))
                                                .cursor_pointer()
                                                .hover(|s| {
                                                    s.bg(rgba(palette.surface_hover))
                                                        .text_color(rgba(palette.ink))
                                                })
                                                .on_click(on_main_click(
                                                    is_overlay,
                                                    main_win,
                                                    weak.clone(),
                                                    |this, _, cx| {
                                                        this.clear_today_tabs(cx);
                                                    },
                                                ))
                                                .child("Clear"),
                                        )
                                    }),
                            )
                            .children(today_els),
                    ),
            )
            // Bottom utility links + User-Controlled Space Bar (ZERO auto-Spaces!)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when_some(toast, |col, msg| {
                        col.child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(r.control()))
                                .bg(rgba(palette.paper))
                                .border_1()
                                .border_color(rgba(palette.line))
                                .text_size(px(11.5))
                                .text_color(rgba(palette.ink))
                                .child(msg),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(small_btn("ql-bm", Icon::Bookmark, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.close_sidebar_peek(cx);
                                this.open_internal_singleton("sara://bookmarks", window, cx);
                            })))
                            .child(small_btn("ql-hist", Icon::History, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.close_sidebar_peek(cx);
                                this.open_internal_singleton("sara://history", window, cx);
                            })))
                            .child(small_btn("ql-arch", Icon::Archive, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.close_sidebar_peek(cx);
                                this.open_internal_singleton("sara://archive", window, cx);
                            })))
                            .child(small_btn("ql-dl", Icon::Download, &pack_id, if has_active_download { palette.accent } else { palette.ink_soft }, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.close_sidebar_peek(cx);
                                this.open_internal_singleton("sara://downloads", window, cx);
                            })))
                            .child(small_btn("ql-split", Icon::Split, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.toggle_split_view(window, cx);
                                this.notify_peek_win(cx);
                            })))
                            .child(small_btn("ql-set", Icon::Settings, &pack_id, palette.ink_soft, palette, on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                this.close_sidebar_peek(cx);
                                this.open_internal_singleton("sara://settings", window, cx);
                            }))),
                    )
                    // Space Switcher Strip (DESIGN.md WU-05): Library | Space icons (right-click edits) | + Space
                    .child(
                        div()
                            .w_full()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(rgba(palette.line))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(small_btn(
                                "space-lib-btn",
                                if has_active_download { Icon::Download } else { Icon::Archive },
                                &pack_id,
                                if has_active_download { palette.accent } else { palette.ink_soft },
                                palette,
                                on_main_click(is_overlay, main_win, weak.clone(), move |this, window, cx| {
                                    this.close_sidebar_peek(cx);
                                    let target = if has_active_download {
                                        "sara://downloads"
                                    } else {
                                        "sara://archive"
                                    };
                                    this.open_internal_singleton(target, window, cx);
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .id("space-global-pill")
                                            .w(px(28.0))
                                            .h(px(28.0))
                                            .rounded_full()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .bg(if active_space_id.is_none() {
                                                rgba(palette.tab_active)
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .on_click(on_main_click(is_overlay, main_win, weak.clone(), |this, window, cx| {
                                                this.switch_space(None, window, cx);
                                            }))
                                            .child(icon_in_pack(
                                                Icon::Globe,
                                                14.0,
                                                if active_space_id.is_none() {
                                                    palette.ink
                                                } else {
                                                    palette.ink_soft
                                                },
                                                &pack_id,
                                            )),
                                    )
                                    .children(space_dot_els),
                            )
                            .child(
                                div()
                                    .id("create-space-footer-btn")
                                    .px(px(8.0))
                                    .h(px(28.0))
                                    .rounded_full()
                                    .bg(rgba(palette.surface_quiet))
                                    .border_1()
                                    .border_color(rgba(palette.line))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(palette.surface_hover)))
                                    .on_click(on_main_click(is_overlay, main_win, weak, |this, window, cx| {
                                        this.open_create_space_modal(window, cx);
                                    }))
                                    .child(icon_in_pack(Icon::Plus, 13.0, palette.ink, &pack_id))
                                    .when(spaces_empty, |btn| {
                                        btn.child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(rgba(palette.ink))
                                                .child("Space"),
                                        )
                                    }),
                            ),
                    ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tab_row(
        &self,
        tab: Tab,
        is_pinned: bool,
        active_tab_id: Option<TabId>,
        tab_h: f32,
        tab_font: f32,
        pack_id: &str,
        palette: SaraPalette,
        is_overlay: bool,
        main_win: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tid = tab.id;
        let is_active = Some(tid) == active_tab_id;
        let is_split = Some(tid) == self.split_tab_id;
        let is_dragging = self.dragging_tab_id == Some(tid);
        let is_hovered = self.hovered_tab_id == Some(tid);
        let is_close_hov = self.hovered_close_tab_id == Some(tid);
        let is_kb_focused = self.keyboard_focused_tab_id == Some(tid);
        let away = is_pinned && tab.is_away_from_pin();
        let badge = tab.effective_badge_color();
        let mono = tab.monogram();
        let sleeping = tab.is_sleeping;
        let show_domain = !is_internal_url(&tab.current_url);
        let domain_label = if show_domain {
            display_host(&tab.current_url)
        } else {
            String::new()
        };
        let weak = cx.entity().downgrade();
        let weak_up = weak.clone();
        let weak_r = weak.clone();
        let weak_close = weak.clone();
        let weak_reset = weak.clone();

        div()
            .id((if is_pinned { "pin" } else { "tab" }, tid.0.as_u128() as usize))
            .w_full()
            .h(px(tab_h))
            .px(px(8.0))
            .rounded(px(8.0)) // DESIGN.md --radius-tab: 8px
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .cursor_pointer()
            .bg(if is_active {
                rgba(palette.tab_active) // dark: rgba(255,255,255,0.14), light: Glass Heavy
            } else if is_split {
                rgba(palette.select_wash)
            } else if is_hovered {
                rgba(palette.surface_hover) // dark: rgba(255,255,255,0.08), light: Glass Medium
            } else {
                rgba(0x00000000)
            })
            // EC-05: 2pt black ~17% inner rim is keyboard-focus ONLY (never on mouse click).
            // Dark mode active tab uses background wash ONLY (no outline); light mode may use --border-active.
            .when(is_kb_focused, |row| {
                row.border_2().border_color(rgba(0x0000002B))
            })
            .when(!is_kb_focused && is_dragging, |row| {
                row.border_1().border_color(rgba(palette.accent))
            })
            .when(!is_kb_focused && !is_dragging && is_active && !palette.is_dark, |row| {
                row.border_1().border_color(rgba(palette.border_active))
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let changed = if *hovered {
                    let prev = this.hovered_tab_id;
                    this.hovered_tab_id = Some(tid);
                    prev != Some(tid)
                } else if this.hovered_tab_id == Some(tid) {
                    this.hovered_tab_id = None;
                    true
                } else {
                    false
                };
                if changed {
                    this.notify_peek_win(cx);
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| {
                // EC-05: Mouse clicks NEVER show keyboard focus rim.
                this.keyboard_focused_tab_id = None;
                this.dragging_tab_id = Some(tid);
            }))
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                let weak_up = weak_up.clone();
                if is_overlay {
                    let _ = main_win.update(cx, |_, mw, cx| {
                        let _ = weak_up.update(cx, |this, cx| {
                            let Some(dragged) = this.dragging_tab_id.take() else {
                                return;
                            };
                            if dragged != tid {
                                this.workspace.reorder_tab(dragged, tid);
                                this.persist_state();
                                this.notify_peek_win(cx);
                                cx.notify();
                                return;
                            }
                            this.activate_tab(tid, mw, cx);
                        });
                    });
                } else {
                    let _ = weak_up.update(cx, |this, cx| {
                        let Some(dragged) = this.dragging_tab_id.take() else {
                            return;
                        };
                        if dragged != tid {
                            this.workspace.reorder_tab(dragged, tid);
                            this.persist_state();
                            cx.notify();
                            return;
                        }
                        this.activate_tab(tid, window, cx);
                    });
                }
            })
            .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                cx.stop_propagation();
                let weak_r = weak_r.clone();
                if is_overlay {
                    let _ = main_win.update(cx, |_, mw, cx| {
                        let _ = weak_r.update(cx, |this, cx| {
                            this.close_sidebar_peek(cx);
                            this.active_modal = Some(ActiveModal::TabContextMenu { tab_id: tid });
                            this.sync_visible_webviews(mw, cx);
                            cx.notify();
                        });
                    });
                } else {
                    let _ = weak_r.update(cx, |this, cx| {
                        this.active_modal = Some(ActiveModal::TabContextMenu { tab_id: tid });
                        this.sync_visible_webviews(window, cx);
                        cx.notify();
                    });
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .overflow_hidden()
                    .child(tab_badge(&mono, badge))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .overflow_hidden()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(tab_font))
                                    .line_height(px(tab_font * 1.25))
                                    .text_color(if sleeping && !is_active {
                                        rgba(palette.ink_soft)
                                    } else {
                                        rgba(palette.ink)
                                    })
                                    .child(tab.title),
                            )
                            .when(show_domain && !domain_label.is_empty(), |col| {
                                col.child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.0))
                                        .line_height(px(13.0))
                                        .text_color(rgba(palette.ink_soft))
                                        .child(domain_label),
                                )
                            }),
                    ),
            )
            .when(away, |row| {
                row.child(
                    div()
                        .id(("reset-pin", tid.0.as_u128() as usize))
                        .w(px(24.0))
                        .h(px(24.0))
                        .rounded(px(6.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(palette.surface_hover)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(on_main_click(is_overlay, main_win, weak_reset, move |this, window, cx| {
                            this.dragging_tab_id = None;
                            if let Some(url) = this.workspace.reset_pinned_url(tid) {
                                this.activate_tab(tid, window, cx);
                                this.navigate_active(&url, window, cx);
                            }
                        }))
                        .child(icon_in_pack(Icon::ResetPin, 14.0, palette.turmeric_text, pack_id)),
                )
            })
            // Close (`×`) on EVERY tab row — stops propagation so clicking `×` closes THAT tab directly
            // without switching to it first.
            .child(
                div()
                    .id(("close-tab", tid.0.as_u128() as usize))
                    .w(px(24.0))
                    .h(px(24.0))
                    .rounded(px(6.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if is_close_hov {
                        rgba(palette.close_red)
                    } else {
                        rgba(0x00000000)
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        let changed = if *hovered {
                            let prev = this.hovered_close_tab_id;
                            this.hovered_close_tab_id = Some(tid);
                            prev != Some(tid)
                        } else if this.hovered_close_tab_id == Some(tid) {
                            this.hovered_close_tab_id = None;
                            true
                        } else {
                            false
                        };
                        if changed {
                            this.notify_peek_win(cx);
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_mouse_up(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(on_main_click(is_overlay, main_win, weak_close, move |this, window, cx| {
                        this.dragging_tab_id = None;
                        this.hovered_close_tab_id = None;
                        this.close_tab(tid, window, cx);
                    }))
                    .child(icon_in_pack(
                        Icon::Close,
                        13.5,
                        if is_close_hov {
                            0xFBFAF7FF
                        } else if is_active || is_hovered {
                            palette.ink
                        } else {
                            palette.ink_soft
                        },
                        pack_id,
                    )),
            )
    }
}

fn tab_badge(monogram: &str, color_hex: u32) -> impl IntoElement {
    div()
        .w(px(20.0))
        .h(px(20.0))
        .rounded(px(5.0))
        .bg(rgba(color_hex))
        .border_1()
        .border_color(rgba(0xFFFFFF26)) // DESIGN.md --color-favicon-border: rgba(255,255,255,0.15)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .text_color(rgba(0xFAFAFAFF))
        .flex_shrink_0()
        .child(monogram.to_string())
}

fn nav_btn<F>(
    id: &'static str,
    kind: Icon,
    pack_id: &str,
    palette: SaraPalette,
    radius_px: f32,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .w(px(32.0))
        .h(px(32.0))
        .rounded(px(radius_px))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(palette.surface_hover)))
        .on_click(on_click)
        .child(icon_in_pack(kind, 18.0, palette.ink, pack_id))
}

fn small_btn<F>(
    id: &'static str,
    kind: Icon,
    pack_id: &str,
    col_hex: u32,
    palette: SaraPalette,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .w(px(26.0))
        .h(px(26.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(palette.surface_hover)))
        .on_click(on_click)
        .child(icon_in_pack(kind, 15.0, col_hex, pack_id))
}

fn small_btn_keyed<F>(
    id: (&'static str, usize),
    kind: Icon,
    pack_id: &str,
    col_hex: u32,
    palette: SaraPalette,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .w(px(24.0))
        .h(px(24.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(palette.surface_hover)))
        .on_click(on_click)
        .child(icon_in_pack(kind, 13.5, col_hex, pack_id))
}

fn default_data_root() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local_app_data).join("sara")
    } else {
        std::env::temp_dir().join("sara")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_search_color_follows_engine_url_not_keyword() {
        let yt = match_site_search("yt").expect("yt matches youtube");
        let youtube = match_site_search("youtube").expect("youtube matches");
        assert_eq!(yt, youtube);
        assert!(matches!(
            yt,
            CommandScope::SiteSearch {
                label: "YouTube",
                color: 0xFF0000FF,
                ..
            }
        ));
        assert!(match_site_search("random").is_none());
    }

    #[test]
    fn split_drop_zone_handles_triangles_and_full_4_pane_split() {
        // EC-09: 4-pane split shows no zone.
        assert_eq!(resolve_split_drop_zone(4, 0.1, 0.5), None);
        assert_eq!(resolve_split_drop_zone(5, 0.5, 0.5), None);
        // 4 corner-to-corner triangles resolve to nearest edge.
        assert_eq!(resolve_split_drop_zone(1, 0.1, 0.5), Some(SplitDropEdge::Left));
        assert_eq!(resolve_split_drop_zone(2, 0.9, 0.5), Some(SplitDropEdge::Right));
        assert_eq!(resolve_split_drop_zone(2, 0.5, 0.1), Some(SplitDropEdge::Top));
        assert_eq!(resolve_split_drop_zone(3, 0.5, 0.9), Some(SplitDropEdge::Bottom));
        // Sidebar row: middle half splits, top/bottom quarters reorder.
        assert_eq!(resolve_sidebar_drop(0.1), SidebarDropAction::ReorderAbove);
        assert_eq!(resolve_sidebar_drop(0.5), SidebarDropAction::Split);
        assert_eq!(resolve_sidebar_drop(0.9), SidebarDropAction::ReorderBelow);
    }
}
