use arc_core::{
    DownloadStatus, NewTabBackground, SPACE_ACCENT_PRESETS, SPACE_ICON_PRESETS, SpaceAppearance,
    display_host,
};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, prelude::FluentBuilder, px, rgba,
};

use crate::brand::{SaraPalette, bindu_mark, kavacha_dot, sara_wordmark};
use crate::browser_view::{ActiveModal, CommandMode, CommandScope, SaraBrowserView, TextInputTarget};
use crate::icons::{Icon, icon_in_pack};
use crate::theme::with_alpha;
use crate::views::{chip, command_tab_subtitle, empty_state_card, toggle_pill};

impl SaraBrowserView {
    /// **Customizable Śūnya Canvas (`sara://newtab`)** — minimal by default, customizable on demand.
    pub(crate) fn render_sunya_new_tab(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let prefs = &self.settings.new_tab;
        let favorites: Vec<_> = self
            .workspace
            .favorites_for_active_context()
            .into_iter()
            .take(6)
            .cloned()
            .collect();

        let mut frequent: Vec<_> = self.history.clone();
        frequent.sort_by(|a, b| b.visit_count.cmp(&a.visit_count));
        frequent.truncate(5);

        let bg_color = match prefs.background {
            NewTabBackground::Paper => palette.paper,
            NewTabBackground::WarmSand => self.current_sidebar_bg(palette),
            NewTabBackground::SubtleGrid => palette.paper,
            NewTabBackground::AccentTint => crate::brand::blend_hex(
                palette.paper,
                palette.accent,
                if palette.is_dark { 0.14 } else { 0.06 },
            ),
        };

        let ctx_label = self
            .workspace
            .active_space()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Global".to_string());

        div()
            .flex_1()
            .h_full()
            .rounded(px(r.card()))
            .bg(rgba(bg_color))
            .border_1()
            .border_color(rgba(palette.line))
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(26.0))
            // Customize button floating top-right
            .child(
                div()
                    .absolute()
                    .top(px(16.0))
                    .right(px(18.0))
                    .id("nt-customize-toggle")
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(r.control()))
                    .bg(rgba(palette.surface_quiet))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .text_color(rgba(palette.ink_soft))
                    .hover(|s| s.bg(rgba(palette.surface_hover)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_newtab_customize = !this.show_newtab_customize;
                        cx.notify();
                    }))
                    .child(icon_in_pack(Icon::Sliders, 14.0, palette.ink_soft, &pack_id))
                    .child("Customize"),
            )
            // Optional inline New Tab Customize panel
            .when(self.show_newtab_customize, |root| {
                root.child(
                    div()
                        .absolute()
                        .top(px(54.0))
                        .right(px(18.0))
                        .w(px(260.0))
                        .p(px(14.0))
                        .rounded(px(r.card()))
                        .bg(rgba(palette.paper))
                        .border_1()
                        .border_color(rgba(palette.line))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgba(palette.ink))
                                .child("New tab layout"),
                        )
                        .child(nt_toggle_row("nt-c-search", "Search bar", prefs.show_search, palette, cx.listener(|this, _, _, cx| {
                            this.settings.new_tab.show_search = !this.settings.new_tab.show_search;
                            this.persist_state();
                            cx.notify();
                        })))
                        .child(nt_toggle_row("nt-c-short", "Shortcuts", prefs.show_shortcuts, palette, cx.listener(|this, _, _, cx| {
                            this.settings.new_tab.show_shortcuts = !this.settings.new_tab.show_shortcuts;
                            this.persist_state();
                            cx.notify();
                        })))
                        .child(nt_toggle_row("nt-c-freq", "Frequent sites", prefs.show_frequent, palette, cx.listener(|this, _, _, cx| {
                            this.settings.new_tab.show_frequent = !this.settings.new_tab.show_frequent;
                            this.persist_state();
                            cx.notify();
                        })))
                        .child(nt_toggle_row("nt-c-clock", "Clock", prefs.show_clock, palette, cx.listener(|this, _, _, cx| {
                            this.settings.new_tab.show_clock = !this.settings.new_tab.show_clock;
                            this.persist_state();
                            cx.notify();
                        })))
                        .child(
                            div()
                                .pt(px(6.0))
                                .border_t_1()
                                .border_color(rgba(palette.line))
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(div().text_size(px(11.5)).text_color(rgba(palette.ink_soft)).child("Background"))
                                .child(
                                    div().flex().flex_wrap().gap(px(5.0)).children(
                                        [
                                            NewTabBackground::Paper,
                                            NewTabBackground::WarmSand,
                                            NewTabBackground::AccentTint,
                                        ]
                                        .into_iter()
                                        .map(|bg| {
                                            let sel = self.settings.new_tab.background == bg;
                                            div()
                                                .id(("nt-bg", bg as usize))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.settings.new_tab.background = bg;
                                                    this.persist_state();
                                                    cx.notify();
                                                }))
                                                .child(chip(bg.label(), sel, palette, r))
                                        }),
                                    ),
                                ),
                        ),
                )
            })
            // Optional minimal clock
            .when(prefs.show_clock, |col| {
                col.child(
                    div()
                        .text_size(px(15.0))
                        .text_color(rgba(palette.ink_soft))
                        .child(format_clock_hm()),
                )
            })
            // Brand Lockup
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(bindu_mark(40.0, palette.ink, palette.accent))
                    .child(sara_wordmark(46.0, palette)),
            )
            // Search Pill
            .when(prefs.show_search, |col| {
                col.child(
                    div()
                        .id("sunya-search")
                        .w(px(520.0))
                        .h(px(50.0))
                        .px(px(20.0))
                        .rounded_full()
                        .bg(rgba(palette.surface_quiet))
                        .border_1()
                        .border_color(rgba(palette.line))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .cursor_text()
                        .hover(|s| s.border_color(rgba(palette.accent)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_command_bar("", CommandMode::ReplaceCurrent, window, cx);
                        }))
                        .child(icon_in_pack(Icon::Search, 18.0, palette.ink_soft, &pack_id))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .text_color(rgba(palette.ink_soft))
                                .child(format!(
                                    "Search {} or enter address…",
                                    this_engine_name(self)
                                )),
                        ),
                )
            })
            // Shortcuts (Favorites)
            .when(prefs.show_shortcuts && !favorites.is_empty(), |col| {
                col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(24.0))
                        .children(favorites.into_iter().map(|tab| {
                            let url = tab.current_url.clone();
                            let label = tab.title.clone();
                            let mono = tab.monogram();
                            let badge = tab.effective_badge_color();
                            div()
                                .id(("sunya-fav", tab.id.0.as_u128() as usize))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(7.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.navigate_active(&url, window, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(52.0))
                                        .h(px(52.0))
                                        .rounded_full()
                                        .bg(rgba(badge))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(16.0))
                                        .text_color(rgba(0xFBFAF7FF))
                                        .child(mono),
                                )
                                .child(
                                    div()
                                        .max_w(px(72.0))
                                        .truncate()
                                        .text_size(px(11.5))
                                        .text_color(rgba(palette.ink_soft))
                                        .child(label),
                                )
                        })),
                )
            })
            // Frequently Visited (from real browsing history!)
            .when(prefs.show_frequent && !frequent.is_empty(), |col| {
                col.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgba(palette.ink_soft))
                                .child("Frequently visited"),
                        )
                        .child(
                            div().flex().flex_wrap().justify_center().gap(px(10.0)).children(
                                frequent.into_iter().enumerate().map(|(i, h)| {
                                    let url = h.url.clone();
                                    div()
                                        .id(("freq-site", i))
                                        .px(px(12.0))
                                        .py(px(7.0))
                                        .rounded(px(r.control()))
                                        .bg(rgba(palette.surface_quiet))
                                        .border_1()
                                        .border_color(rgba(palette.line))
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(palette.surface_hover)))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.navigate_active(&url, window, cx);
                                        }))
                                        .child(icon_in_pack(Icon::Globe, 13.0, palette.ink_soft, &pack_id))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(rgba(palette.ink))
                                                .child(display_host(&h.url)),
                                        )
                                }),
                            ),
                        ),
                )
            })
            // Quiet status footer
            .when(prefs.show_kavacha_status, |col| {
                col.child(
                    div()
                        .mt(px(14.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .text_color(rgba(palette.ink_soft))
                        .child(kavacha_dot(7.0, palette, self.settings.kavacha_enabled))
                        .child(format!(
                            "Kavacha active · {ctx_label} · The Web, Distilled."
                        )),
                )
            })
    }

    pub(crate) fn render_bookmarks_page(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let items = self.bookmarks.clone();

        div()
            .id("bm-page")
            .flex_1()
            .h_full()
            .rounded(px(r.card()))
            .overflow_y_scroll()
            .bg(rgba(palette.paper))
            .border_1()
            .border_color(rgba(palette.line))
            .px(px(44.0))
            .py(px(34.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(720.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon_in_pack(Icon::Bookmark, 22.0, palette.ink, &pack_id))
                            .child(div().text_size(px(24.0)).text_color(rgba(palette.ink)).child("Bookmarks")),
                    )
                    .child(
                        div()
                            .id("bm-export-html")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_bookmarks_html(cx);
                            }))
                            .child(chip("Export HTML", false, palette, r)),
                    ),
            )
            .when(items.is_empty(), |d| {
                d.child(empty_state_card(
                    Icon::Bookmark,
                    &pack_id,
                    "No bookmarks yet",
                    "Click the bookmark icon in the address bar or press Ctrl+Shift+B to save a page.",
                    palette,
                ))
            })
            .children(items.into_iter().map(|bm| {
                let id = bm.id;
                let url = bm.url.clone();
                div()
                    .id(("bm-row", id.as_u128() as usize))
                    .w_full()
                    .max_w(px(720.0))
                    .px(px(14.0))
                    .py(px(11.0))
                    .rounded(px(r.control()))
                    .bg(rgba(palette.surface_quiet))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(palette.surface_hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_tab_with_url(&url, window, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon_in_pack(Icon::BookmarkFilled, 15.0, palette.accent, &pack_id))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).text_color(rgba(palette.ink)).child(bm.title))
                                    .child(div().text_size(px(11.5)).text_color(rgba(palette.ink_soft)).child(display_host(&bm.url))),
                            ),
                    )
                    .child(
                        div()
                            .id(("bm-del", id.as_u128() as usize))
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(rgba(palette.paper)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.bookmarks.retain(|b| b.id != id);
                                this.persist_state();
                                cx.notify();
                            }))
                            .child(icon_in_pack(Icon::Trash, 14.0, palette.danger_text, &pack_id)),
                    )
            }))
    }

    pub(crate) fn render_history_page(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let mut items = self.history.clone();
        items.sort_by(|a, b| b.last_visited_unix.cmp(&a.last_visited_unix));

        div()
            .id("hist-page")
            .flex_1()
            .h_full()
            .rounded(px(r.card()))
            .overflow_y_scroll()
            .bg(rgba(palette.paper))
            .border_1()
            .border_color(rgba(palette.line))
            .px(px(44.0))
            .py(px(34.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(720.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon_in_pack(Icon::History, 22.0, palette.ink, &pack_id))
                            .child(div().text_size(px(24.0)).text_color(rgba(palette.ink)).child("History")),
                    )
                    .when(!items.is_empty(), |h| {
                        h.child(
                            div()
                                .id("hist-clear-all")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.history.clear();
                                    this.persist_state();
                                    this.show_toast("History cleared", cx);
                                    cx.notify();
                                }))
                                .child(chip("Clear history", false, palette, r)),
                        )
                    }),
            )
            .when(items.is_empty(), |d| {
                d.child(empty_state_card(
                    Icon::History,
                    &pack_id,
                    "No browsing history",
                    "Visited sites will appear here automatically and stay strictly local on your PC.",
                    palette,
                ))
            })
            .children(items.into_iter().enumerate().map(|(idx, entry)| {
                let url = entry.url.clone();
                div()
                    .id(("hist-row", idx))
                    .w_full()
                    .max_w(px(720.0))
                    .px(px(14.0))
                    .py(px(11.0))
                    .rounded(px(r.control()))
                    .bg(rgba(palette.surface_quiet))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(palette.surface_hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_tab_with_url(&url, window, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon_in_pack(Icon::Globe, 15.0, palette.ink_soft, &pack_id))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.5)).text_color(rgba(palette.ink)).child(entry.title))
                                    .child(div().text_size(px(11.5)).text_color(rgba(palette.ink_soft)).child(display_host(&entry.url))),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgba(palette.ink_soft))
                            .child(format!("{} visits", entry.visit_count)),
                    )
            }))
    }

    pub(crate) fn render_downloads_page(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let items: Vec<_> = self.downloads.iter().rev().cloned().collect();

        div()
            .id("dl-page")
            .flex_1()
            .h_full()
            .rounded(px(r.card()))
            .overflow_y_scroll()
            .bg(rgba(palette.paper))
            .border_1()
            .border_color(rgba(palette.line))
            .px(px(44.0))
            .py(px(34.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(720.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon_in_pack(Icon::Download, 22.0, palette.ink, &pack_id))
                            .child(div().text_size(px(24.0)).text_color(rgba(palette.ink)).child("Downloads")),
                    )
                    .when(!items.is_empty(), |h| {
                        h.child(
                            div()
                                .id("dl-clear")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.downloads.clear();
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child(chip("Clear list", false, palette, r)),
                        )
                    }),
            )
            .when(items.is_empty(), |d| {
                d.child(empty_state_card(
                    Icon::Download,
                    &pack_id,
                    "No downloads yet",
                    "Files downloaded in Sara will appear here with real status tracking.",
                    palette,
                ))
            })
            .children(items.into_iter().map(|entry| {
                let status_label = match entry.status {
                    DownloadStatus::InProgress => "Downloading…",
                    DownloadStatus::Completed => "Completed",
                    DownloadStatus::Failed => "Failed",
                };
                div()
                    .w_full()
                    .max_w(px(720.0))
                    .px(px(14.0))
                    .py(px(11.0))
                    .rounded(px(r.control()))
                    .bg(rgba(palette.surface_quiet))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(13.5)).text_color(rgba(palette.ink)).child(entry.file_name))
                            .child(div().text_size(px(11.5)).text_color(rgba(palette.ink_soft)).child(entry.path)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(match entry.status {
                                DownloadStatus::Completed => rgba(palette.sage),
                                DownloadStatus::Failed => rgba(palette.danger_text),
                                DownloadStatus::InProgress => rgba(palette.accent),
                            })
                            .child(status_label),
                    )
            }))
    }

    pub(crate) fn render_archive_page(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let items: Vec<_> = self.archive.iter().rev().cloned().collect();

        div()
            .id("arch-page")
            .flex_1()
            .h_full()
            .rounded(px(r.card()))
            .overflow_y_scroll()
            .bg(rgba(palette.paper))
            .border_1()
            .border_color(rgba(palette.line))
            .px(px(44.0))
            .py(px(34.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(720.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon_in_pack(Icon::Archive, 22.0, palette.ink, &pack_id))
                            .child(div().text_size(px(24.0)).text_color(rgba(palette.ink)).child("Archive")),
                    )
                    .when(!items.is_empty(), |h| {
                        h.child(
                            div()
                                .id("arch-clear")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.archive.clear();
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child(chip("Clear archive", false, palette, r)),
                        )
                    }),
            )
            .when(items.is_empty(), |d| {
                d.child(empty_state_card(
                    Icon::Archive,
                    &pack_id,
                    "Archive is empty",
                    "Closed and auto-archived Today tabs rest here so nothing gets lost.",
                    palette,
                ))
            })
            .children(items.into_iter().map(|entry| {
                let url = entry.url.clone();
                div()
                    .id(("arch-row", entry.id.0.as_u128() as usize))
                    .w_full()
                    .max_w(px(720.0))
                    .px(px(14.0))
                    .py(px(11.0))
                    .rounded(px(r.control()))
                    .bg(rgba(palette.surface_quiet))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(palette.surface_hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_tab_with_url(&url, window, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(13.5)).text_color(rgba(palette.ink)).child(entry.title))
                            .child(div().text_size(px(11.5)).text_color(rgba(palette.ink_soft)).child(display_host(&entry.url))),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(palette.turmeric_text))
                            .child("Restore"),
                    )
            }))
    }

    /// Renders active modal dialogs (`Create/Edit Space`, `Delete Space Confirm`, `Reset Settings Confirm`).
    pub(crate) fn render_modal(
        &self,
        modal: &ActiveModal,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let sidebar_bg = self.current_sidebar_bg(palette);

        div()
            .id("modal-backdrop")
            .size_full()
            .bg(with_alpha(sidebar_bg, 0.78))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, window, cx| {
                this.close_modal(window, cx);
            }))
            .child(match modal {
                ActiveModal::SpaceEditor { editing_id } => {
                    let is_edit = editing_id.is_some();
                    div()
                        .id("space-editor-card")
                        .w(px(460.0))
                        .p(px(22.0))
                        .rounded(px(r.card()))
                        .bg(rgba(palette.paper))
                        .border_1()
                        .border_color(rgba(palette.line))
                        .flex()
                        .flex_col()
                        .gap(px(16.0))
                        .on_click(|_, _, _| {})
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .text_color(rgba(palette.ink))
                                        .child(if is_edit { "Edit Space" } else { "Create Space" }),
                                )
                                .child(
                                    div()
                                        .id("sp-modal-close")
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .rounded(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(palette.surface_hover)))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.close_modal(window, cx);
                                        }))
                                        .child(icon_in_pack(Icon::Close, 16.0, palette.ink_soft, &pack_id)),
                                ),
                        )
                        // Name input
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(div().text_size(px(12.0)).text_color(rgba(palette.ink_soft)).child("Name"))
                                .child(
                                    div()
                                        .id("sp-name-input")
                                        .w_full()
                                        .h(px(38.0))
                                        .px(px(12.0))
                                        .rounded(px(r.control()))
                                        .bg(rgba(palette.surface_quiet))
                                        .border_1()
                                        .border_color(if self.input_target == Some(TextInputTarget::SpaceName) {
                                            rgba(palette.accent)
                                        } else {
                                            rgba(palette.line)
                                        })
                                        .flex()
                                        .items_center()
                                        .cursor_text()
                                        .text_size(px(13.5))
                                        .text_color(if self.space_draft_name.is_empty() {
                                            rgba(palette.ink_soft)
                                        } else {
                                            rgba(palette.ink)
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.input_target = Some(TextInputTarget::SpaceName);
                                            window.focus(&this.focus_handle, cx);
                                            cx.notify();
                                        }))
                                        .child(if self.space_draft_name.is_empty() {
                                            "e.g. Work, Study, Reading…".to_string()
                                        } else {
                                            format!("{}|", self.space_draft_name)
                                        }),
                                ),
                        )
                        // Icon picker (uses active icon pack!)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(div().text_size(px(12.0)).text_color(rgba(palette.ink_soft)).child("Icon"))
                                .child(
                                    div().flex().flex_wrap().gap(px(6.0)).children(
                                        SPACE_ICON_PRESETS.iter().map(|&key| {
                                            let selected = self.space_draft_icon == key;
                                            div()
                                                .id(("sp-ic", key.len() + key.bytes().map(|b| b as usize).sum::<usize>()))
                                                .w(px(34.0))
                                                .h(px(34.0))
                                                .rounded(px(r.control()))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .bg(if selected {
                                                    rgba(self.space_draft_color)
                                                } else {
                                                    rgba(palette.surface_quiet)
                                                })
                                                .border_1()
                                                .border_color(if selected {
                                                    rgba(self.space_draft_color)
                                                } else {
                                                    rgba(palette.line)
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.space_draft_icon = key.to_string();
                                                    cx.notify();
                                                }))
                                                .child(icon_in_pack(
                                                    Icon::from_space_key(key),
                                                    16.0,
                                                    if selected { 0xFBFAF7FF } else { palette.ink },
                                                    &pack_id,
                                                ))
                                        }),
                                    ),
                                ),
                        )
                        // Color picker
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(div().text_size(px(12.0)).text_color(rgba(palette.ink_soft)).child("Color"))
                                .child(
                                    div().flex().gap(px(8.0)).children(
                                        SPACE_ACCENT_PRESETS.iter().map(|&(_name, hex)| {
                                            let selected = self.space_draft_color == hex;
                                            div()
                                                .id(("sp-col", hex as usize))
                                                .w(px(28.0))
                                                .h(px(28.0))
                                                .rounded_full()
                                                .bg(rgba(hex))
                                                .cursor_pointer()
                                                .border_2()
                                                .border_color(if selected {
                                                    rgba(palette.ink)
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.space_draft_color = hex;
                                                    cx.notify();
                                                }))
                                        }),
                                    ),
                                ),
                        )
                        // Appearance override
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(div().text_size(px(12.0)).text_color(rgba(palette.ink_soft)).child("Appearance"))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(6.0))
                                        .child(div().id("spa-follow").on_click(cx.listener(|this, _, _, cx| {
                                            this.space_draft_appearance = SpaceAppearance::FollowBrowser;
                                            cx.notify();
                                        })).child(chip("Follow browser", self.space_draft_appearance == SpaceAppearance::FollowBrowser, palette, r)))
                                        .child(div().id("spa-light").on_click(cx.listener(|this, _, _, cx| {
                                            this.space_draft_appearance = SpaceAppearance::Light;
                                            cx.notify();
                                        })).child(chip("Light", self.space_draft_appearance == SpaceAppearance::Light, palette, r)))
                                        .child(div().id("spa-dark").on_click(cx.listener(|this, _, _, cx| {
                                            this.space_draft_appearance = SpaceAppearance::Dark;
                                            cx.notify();
                                        })).child(chip("Dark", self.space_draft_appearance == SpaceAppearance::Dark, palette, r))),
                                ),
                        )
                        // Footer actions
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(8.0))
                                .pt(px(6.0))
                                .child(
                                    div()
                                        .id("sp-cancel")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.close_modal(window, cx);
                                        }))
                                        .child(chip("Cancel", false, palette, r)),
                                )
                                .child(
                                    div()
                                        .id("sp-save")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.commit_space_editor(window, cx);
                                        }))
                                        .child(chip(if is_edit { "Save Space" } else { "Create Space" }, true, palette, r)),
                                ),
                        )
                        .into_any_element()
                }
                ActiveModal::ConfirmDeleteSpace { space_id } => {
                    let sid = *space_id;
                    let name = self
                        .workspace
                        .spaces
                        .iter()
                        .find(|s| s.id == sid)
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| "this Space".into());
                    div()
                        .id("del-space-card")
                        .w(px(400.0))
                        .p(px(22.0))
                        .rounded(px(r.card()))
                        .bg(rgba(palette.paper))
                        .border_1()
                        .border_color(rgba(palette.line))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .on_click(|_, _, _| {})
                        .child(
                            div()
                                .text_size(px(16.0))
                                .text_color(rgba(palette.ink))
                                .child(format!("Delete “{name}”?")),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgba(palette.ink_soft))
                                .child("Tabs in this Space will be moved safely to Global view. Bookmarks, history, and settings are kept."),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("del-sp-cancel")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.close_modal(window, cx);
                                        }))
                                        .child(chip("Cancel", false, palette, r)),
                                )
                                .child(
                                    div()
                                        .id("del-sp-confirm")
                                        .px(px(12.0))
                                        .py(px(5.0))
                                        .rounded(px(r.control()))
                                        .bg(rgba(palette.close_red))
                                        .text_size(px(12.0))
                                        .text_color(rgba(0xFBFAF7FF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.confirm_delete_space(sid, window, cx);
                                        }))
                                        .child("Delete Space"),
                                ),
                        )
                        .into_any_element()
                }
                ActiveModal::ConfirmResetSettings => div()
                    .id("reset-settings-card")
                    .w(px(400.0))
                    .p(px(22.0))
                    .rounded(px(r.card()))
                    .bg(rgba(palette.paper))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_click(|_, _, _| {})
                    .child(
                        div()
                            .text_size(px(16.0))
                            .text_color(rgba(palette.ink))
                            .child("Reset all settings?"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgba(palette.ink_soft))
                            .child("Preferences return to defaults. Your Spaces, tabs, bookmarks, and history stay intact."),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("rst-cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.close_modal(window, cx);
                                    }))
                                    .child(chip("Cancel", false, palette, r)),
                            )
                            .child(
                                div()
                                    .id("rst-confirm")
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .rounded(px(r.control()))
                                    .bg(rgba(palette.close_red))
                                    .text_size(px(12.0))
                                    .text_color(rgba(0xFBFAF7FF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.settings = arc_core::BrowserSettings::default();
                                        this.workspace.default_search_template =
                                            this.settings.search_engine.url_template().to_string();
                                        this.sync_registered_shortcuts();
                                        this.persist_state();
                                        this.close_modal(window, cx);
                                        this.show_toast("Settings reset to defaults", cx);
                                    }))
                                    .child("Reset"),
                            ),
                    )
                    .into_any_element(),
                ActiveModal::TabContextMenu { tab_id } => {
                    let tid = *tab_id;
                    let tab_info = self.workspace.tabs.iter().find(|t| t.id == tid).cloned();
                    let is_pinned = tab_info
                        .as_ref()
                        .is_some_and(|t| t.kind == arc_core::TabKind::Pinned);
                    let is_fav = tab_info
                        .as_ref()
                        .is_some_and(|t| t.kind == arc_core::TabKind::Favorite);
                    let is_bookmarked = tab_info
                        .as_ref()
                        .is_some_and(|t| self.bookmarks.iter().any(|b| b.url == t.current_url));
                    let spaces = self.workspace.spaces.clone();

                    div()
                        .id("tab-ctx-menu")
                        .w(px(280.0))
                        .p(px(8.0))
                        .rounded(px(r.card()))
                        .bg(rgba(palette.paper))
                        .border_1()
                        .border_color(rgba(palette.line))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_click(|_, _, _| {})
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(rgba(palette.ink_soft))
                                .child(
                                    tab_info
                                        .map(|t| t.title)
                                        .unwrap_or_else(|| "Tab actions".into()),
                                ),
                        )
                        .child(ctx_item("ctx-split", Icon::Split, "Open in Split View", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.split_tab_id = Some(tid);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("ctx-glance", Icon::Compass, "Preview in Glance", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            if let Some(url) = this.workspace.tabs.iter().find(|t| t.id == tid).map(|t| t.current_url.clone()) {
                                this.open_glance_preview(url, window, cx);
                            } else {
                                this.close_modal(window, cx);
                            }
                        })))
                        .child(ctx_item("ctx-pin", Icon::Pin, if is_pinned { "Unpin tab" } else { "Pin tab" }, &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.workspace.toggle_pin(tid);
                            this.persist_state();
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("ctx-fav", Icon::Star, if is_fav { "Remove from Favorites" } else { "Add to Favorites" }, &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.workspace.toggle_favorite(tid);
                            this.persist_state();
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("ctx-bm", if is_bookmarked { Icon::BookmarkFilled } else { Icon::Bookmark }, if is_bookmarked { "Remove Bookmark" } else { "Bookmark Page" }, &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.toggle_bookmark_for_tab(tid, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("ctx-dup", Icon::Copy, "Duplicate tab", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.workspace.duplicate_tab(tid);
                            this.persist_state();
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("ctx-sleep", Icon::Sleep, "Sleep tab (free RAM)", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.sleep_tab(tid, cx);
                            this.close_modal(window, cx);
                        })))
                        .when(!spaces.is_empty(), |menu| {
                            menu.child(div().my(px(4.0)).h(px(1.0)).bg(rgba(palette.line)))
                                .child(ctx_item("ctx-mv-global", Icon::Globe, "Move to Global view", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                                    this.workspace.move_tab_to_space(tid, None);
                                    this.persist_state();
                                    this.close_modal(window, cx);
                                })))
                                .children(spaces.into_iter().map(|s| {
                                    let sid = s.id;
                                    let label = format!("Move to {}", s.name);
                                    let sicon = Icon::from_space_key(&s.icon);
                                    ctx_item_owned(
                                        ("ctx-mv", sid.0.as_u128() as usize),
                                        sicon,
                                        label,
                                        &pack_id,
                                        palette,
                                        cx.listener(move |this, _, window, cx| {
                                            this.workspace.move_tab_to_space(tid, Some(sid));
                                            this.persist_state();
                                            this.close_modal(window, cx);
                                        }),
                                    )
                                }))
                        })
                        .child(div().my(px(4.0)).h(px(1.0)).bg(rgba(palette.line)))
                        .child(ctx_item("ctx-close", Icon::Close, "Close", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.close_tab(tid, window, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("ctx-arch-below", Icon::Archive, "Archive Below", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                            this.close_modal(window, cx);
                            this.archive_tabs_below(tid, window, cx);
                        })))
                        .into_any_element()
                }
                ActiveModal::ContextPanelMenu => {
                    let active_space = self.workspace.active_space().cloned();
                    let tab_count = self
                        .workspace
                        .tabs
                        .iter()
                        .filter(|t| t.space_id == self.workspace.active_space_id)
                        .count();
                    let header = if let Some(s) = &active_space {
                        format!("{} · {} tab(s)", s.name, tab_count)
                    } else {
                        format!("Global view · {} tab(s)", tab_count)
                    };
                    let space_id_opt = active_space.map(|s| s.id);

                    div()
                        .id("ctx-panel-menu")
                        .w(px(280.0))
                        .p(px(8.0))
                        .rounded(px(r.card()))
                        .bg(rgba(palette.paper))
                        .border_1()
                        .border_color(rgba(palette.line))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_click(|_, _, _| {})
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(rgba(palette.ink_soft))
                                .child(header),
                        )
                        .child(ctx_item("cp-newtab", Icon::Plus, "New tab", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.close_modal(window, cx);
                            this.open_command_bar("", CommandMode::NewTab, window, cx);
                        })))
                        .child(ctx_item("cp-newspace", Icon::Layers, "Create Space", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.open_create_space_modal(window, cx);
                        })))
                        .when_some(space_id_opt, |m, sid| {
                            m.child(ctx_item("cp-editspace", Icon::Edit, "Edit Space", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                                this.open_edit_space_modal(sid, window, cx);
                            })))
                            .child(ctx_item("cp-delspace", Icon::Trash, "Delete Space", &pack_id, palette, cx.listener(move |this, _, window, cx| {
                                this.request_delete_space(sid, window, cx);
                            })))
                        })
                        .child(div().my(px(4.0)).h(px(1.0)).bg(rgba(palette.line)))
                        .child(ctx_item("cp-clear", Icon::Trash, "Clear inactive tabs", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.clear_today_tabs(cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("cp-split", Icon::Split, "Toggle Split View", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.toggle_split_view(window, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("cp-zap", Icon::Sparkles, "Element Zapper (Boost)", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.close_modal(window, cx);
                            this.launch_element_zapper(cx);
                        })))
                        .child(ctx_item("cp-cleancopy", Icon::Copy, "Copy Clean URL", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.copy_active_url(cx);
                            this.close_modal(window, cx);
                        })))
                        .child(div().my(px(4.0)).h(px(1.0)).bg(rgba(palette.line)))
                        .child(ctx_item("cp-bm", Icon::Bookmark, "Bookmarks", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.open_internal_singleton("sara://bookmarks", window, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("cp-hist", Icon::History, "History", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.open_internal_singleton("sara://history", window, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("cp-dl", Icon::Download, "Downloads", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.open_internal_singleton("sara://downloads", window, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(ctx_item("cp-arch", Icon::Archive, "Archive", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.open_internal_singleton("sara://archive", window, cx);
                            this.close_modal(window, cx);
                        })))
                        .child(div().my(px(4.0)).h(px(1.0)).bg(rgba(palette.line)))
                        .child(ctx_item("cp-settings", Icon::Settings, "Settings…", &pack_id, palette, cx.listener(|this, _, window, cx| {
                            this.settings_section = crate::views::SettingsSection::General;
                            this.open_internal_singleton("sara://settings", window, cx);
                            this.close_modal(window, cx);
                        })))
                        .into_any_element()
                }
                ActiveModal::ConfirmUninstall => div()
                    .id("uninstall-card")
                    .w(px(420.0))
                    .p(px(22.0))
                    .rounded(px(r.card()))
                    .bg(rgba(palette.paper))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_click(|_, _, _| {})
                    .child(
                        div()
                            .text_size(px(16.0))
                            .text_color(rgba(palette.ink))
                            .child("Uninstall Sara Browser?"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgba(palette.ink_soft))
                            .child("Removes Sara Browser, Start Menu & Desktop shortcuts, and its Windows Installed Apps entry. Your data in %LOCALAPPDATA%\\sara is preserved."),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("uninst-cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.close_modal(window, cx);
                                    }))
                                    .child(chip("Cancel", false, palette, r)),
                            )
                            .child(
                                div()
                                    .id("uninst-confirm")
                                    .px(px(12.0))
                                    .py(px(5.0))
                                    .rounded(px(r.control()))
                                    .bg(rgba(palette.close_red))
                                    .text_size(px(12.0))
                                    .text_color(rgba(0xFFFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let running_from_install =
                                            crate::installer::running_from_installed_location();
                                        match crate::installer::uninstall_current_user() {
                                            Ok(()) => {
                                                if running_from_install {
                                                    cx.quit();
                                                } else {
                                                    this.close_modal(window, cx);
                                                    this.show_toast("Sara Browser uninstalled", cx);
                                                }
                                            }
                                            Err(err) => {
                                                this.close_modal(window, cx);
                                                this.show_toast(
                                                    format!("Uninstall failed: {err}"),
                                                    cx,
                                                );
                                            }
                                        }
                                    }))
                                    .child("Uninstall"),
                            ),
                    )
                    .into_any_element(),
                ActiveModal::GlancePreview { url } => {
                    let expand_url = url.clone();
                    let host = display_host(&url);
                    div()
                        .id("glance-preview-card")
                        .w(px(620.0))
                        .p(px(20.0))
                        .rounded(px(r.card()))
                        .bg(rgba(palette.paper))
                        .border_1()
                        .border_color(rgba(palette.border_glass))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .on_click(|_, _, _| {})
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(icon_in_pack(Icon::Compass, 16.0, palette.accent, &pack_id))
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .text_color(rgba(palette.ink))
                                                .child(format!("Glance · {host}")),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .id("glance-expand")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.close_modal(window, cx);
                                                    this.open_tab_with_url(&expand_url, window, cx);
                                                }))
                                                .child(chip("Expand to Tab", true, palette, r)),
                                        )
                                        .child(
                                            div()
                                                .id("glance-close")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.close_modal(window, cx);
                                                }))
                                                .child(chip("Close", false, palette, r)),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(rgba(palette.ink_soft))
                                .child(url.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgba(palette.ink_soft))
                                .child("In-window preview · closes automatically on focus switch or Esc (distinct from Little Arc)."),
                        )
                        .into_any_element()
                }
            })
    }

    /// **Spotlight Command Palette (`Ctrl+T` / `Ctrl+L`)** with arrow-key selection across
    /// Open Tabs, Bookmarks, History, Recently Closed, Spaces, and Actions.
    pub(crate) fn render_command_bar(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let sidebar_bg = self.current_sidebar_bg(palette);
        let new_tab_mode = self.command_mode == CommandMode::NewTab;
        let q = self.command_query.trim().to_lowercase();
        let items = self.command_palette_items();
        let selected_idx = self.command_selected.min(items.len().saturating_sub(1));

        // Animated ease-out entrance (`cmd_anim`: 0.0 -> 1.0)
        let progress = self.cmd_anim.get();
        let top_pad = 72.0 + (1.0 - progress) * 18.0;

        div()
            .id("cmd-backdrop")
            .size_full()
            .bg(with_alpha(sidebar_bg, 0.72 * progress.max(0.2)))
            .flex()
            .items_start()
            .justify_center()
            .pt(px(top_pad))
            .on_click(cx.listener(|this, _, window, cx| {
                this.close_command_bar(window, cx);
            }))
            .child(
                div()
                    .id("cmd-card")
                    .w(px(640.0))
                    .rounded(px(r.card()))
                    .bg(rgba(palette.paper))
                    .border_1()
                    .border_color(rgba(palette.line))
                    .overflow_hidden()
                    .on_click(|_, _, _| {})
                    // Input bar
                    .child(
                        div()
                            .w_full()
                            .px(px(18.0))
                            .py(px(14.0))
                            .border_b_1()
                            .border_color(rgba(palette.line))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(icon_in_pack(Icon::Search, 19.0, palette.ink_soft, &pack_id))
                                    // WU-07: 73x23 round scope pill (YouTube #FF0000 / Space accent for Actions)
                                    .when_some(
                                        match &self.command_scope {
                                            CommandScope::Default => None,
                                            CommandScope::Actions => Some(("Actions", palette.accent)),
                                            CommandScope::SiteSearch { label, color, .. } => {
                                                Some((*label, *color))
                                            }
                                        },
                                        |row, (pill_label, pill_col)| {
                                            row.child(
                                                div()
                                                    .w(px(73.0))
                                                    .h(px(23.0))
                                                    .rounded_full()
                                                    .bg(rgba(pill_col))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(11.0))
                                                    .text_color(rgba(0xFFFFFFFF))
                                                    .flex_shrink_0()
                                                    .child(pill_label),
                                            )
                                        },
                                    )
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .text_color(if self.command_query.is_empty() {
                                                rgba(palette.ink_soft)
                                            } else {
                                                rgba(palette.ink)
                                            })
                                            .child(if self.command_query.is_empty() {
                                                if new_tab_mode {
                                                    "Open site or search in new tab…".to_string()
                                                } else {
                                                    "Go to URL or search in current tab…".to_string()
                                                }
                                            } else {
                                                format!("{}|", self.command_query)
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(with_alpha(palette.accent, 0.14))
                                            .text_size(px(10.5))
                                            .text_color(rgba(palette.accent))
                                            .child(if new_tab_mode { "NEW TAB" } else { "CURRENT TAB" }),
                                    )
                                    .child(
                                        div()
                                            .id("cmd-esc")
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(6.0))
                                            .bg(rgba(palette.surface_quiet))
                                            .border_1()
                                            .border_color(rgba(palette.line))
                                            .text_size(px(11.0))
                                            .text_color(rgba(palette.ink_soft))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.close_command_bar(window, cx);
                                            }))
                                            .child("Esc"),
                                    ),
                            ),
                    )
                    // Result list
                    .child(
                        div()
                            .id("cmd-results")
                            .max_h(px(420.0))
                            .overflow_y_scroll()
                            .px(px(10.0))
                            .py(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .children(items.into_iter().enumerate().map(|(idx, item)| {
                                let is_sel = idx == selected_idx;
                                let label = item.label.clone();
                                let sub = item.subtitle.clone();
                                let hint = item.hint.clone();
                                let k = item.icon;
                                div()
                                    .id(("cmd-item", idx))
                                    .w_full()
                                    .px(px(10.0))
                                    .py(px(8.0))
                                    .rounded(px(r.control()))
                                    .bg(if is_sel {
                                        rgba(palette.select_wash)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(palette.surface_quiet)))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.execute_command_index(idx, window, cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(11.0))
                                            .overflow_hidden()
                                            .child(icon_in_pack(
                                                k,
                                                16.0,
                                                if is_sel { palette.accent } else { palette.ink_soft },
                                                &pack_id,
                                            ))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .overflow_hidden()
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_size(px(13.5))
                                                            .text_color(rgba(palette.ink))
                                                            .child(label),
                                                    )
                                                    .when(!sub.is_empty(), |c| {
                                                        c.child(
                                                            div()
                                                                .truncate()
                                                                .text_size(px(11.0))
                                                                .text_color(rgba(palette.ink_soft))
                                                                .child(sub),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgba(palette.ink_soft))
                                            .child(hint),
                                    )
                            }))
                            .when(q.is_empty(), |c| c),
                    )
                    // Footer hints
                    .child(
                        div()
                            .w_full()
                            .px(px(18.0))
                            .py(px(9.0))
                            .border_t_1()
                            .border_color(rgba(palette.line))
                            .bg(rgba(sidebar_bg))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.0))
                            .text_color(rgba(palette.ink_soft))
                            .child(if new_tab_mode {
                                "↑↓ to navigate  ·  Enter opens new tab  ·  Alt+Enter replaces current"
                            } else {
                                "↑↓ to navigate  ·  Enter navigates  ·  Alt+Enter opens new tab"
                            })
                            .child("Esc to dismiss"),
                    ),
            )
    }
}

fn nt_toggle_row<F>(
    id: &'static str,
    label: &'static str,
    on: bool,
    palette: SaraPalette,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .on_click(on_click)
        .child(div().text_size(px(12.5)).text_color(rgba(palette.ink)).child(label))
        .child(toggle_pill(on, palette.accent, palette))
}

fn ctx_item<F>(
    id: &'static str,
    kind: Icon,
    label: &'static str,
    pack_id: &str,
    palette: SaraPalette,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .cursor_pointer()
        .text_size(px(13.0))
        .text_color(rgba(palette.ink))
        .hover(|s| s.bg(rgba(palette.surface_quiet)))
        .on_click(on_click)
        .child(icon_in_pack(kind, 15.0, palette.ink_soft, pack_id))
        .child(label)
}

fn ctx_item_owned<F>(
    id: (&'static str, usize),
    kind: Icon,
    label: String,
    pack_id: &str,
    palette: SaraPalette,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
{
    div()
        .id(id)
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .cursor_pointer()
        .text_size(px(13.0))
        .text_color(rgba(palette.ink))
        .hover(|s| s.bg(rgba(palette.surface_quiet)))
        .on_click(on_click)
        .child(icon_in_pack(kind, 15.0, palette.ink_soft, pack_id))
        .child(label)
}

fn this_engine_name(view: &SaraBrowserView) -> &'static str {
    view.settings.search_engine.label()
}

fn format_clock_hm() -> String {
    // Simple local UTC+offset display fallback without extra chrono dep.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // India/local offset fallback computed via std or straightforward HH:MM UTC
    let total_mins = (secs / 60) % (24 * 60);
    let h = total_mins / 60;
    let m = total_mins % 60;
    format!("{h:02}:{m:02} UTC")
}

#[allow(dead_code)]
fn _unused_helper_ref() {
    let _ = command_tab_subtitle("", "");
}
