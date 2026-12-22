use arc_core::{
    CornerRadius, InterfaceDensity, NewTabBehavior, SPACE_ACCENT_PRESETS, SearchEngine,
    StartupMode, ThemeMode,
};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, prelude::FluentBuilder, px, rgba,
};

use crate::brand::SaraPalette;
use crate::browser_view::{SaraBrowserView, TextInputTarget};
use crate::icons::{Icon, icon_in_pack};
use crate::views::{
    SettingsSection, about_sara_card, chip, color_swatch, empty_state_card, settings_card,
    settings_row, toggle_pill,
};

impl SaraBrowserView {
    pub(crate) fn render_settings_page(
        &self,
        palette: SaraPalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let radius = self.settings.corner_radius;
        let query = self.settings_search.trim().to_lowercase();
        let active = self.settings_section;
        let sidebar_bg = self.current_sidebar_bg(palette);

        let visible_sections: Vec<SettingsSection> = SettingsSection::ALL
            .iter()
            .copied()
            .filter(|s| {
                query.is_empty()
                    || s.label().to_lowercase().contains(&query)
                    || s.subtitle().to_lowercase().contains(&query)
                    || s.keywords().contains(&query)
            })
            .collect();

        div()
            .flex_1()
            .h_full()
            .rounded(px(radius.card()))
            .overflow_hidden()
            .bg(rgba(palette.paper))
            .border_1()
            .border_color(rgba(palette.line))
            .flex()
            .flex_row()
            // Left category rail
            .child(
                div()
                    .w(px(242.0))
                    .h_full()
                    .bg(rgba(sidebar_bg))
                    .border_r_1()
                    .border_color(rgba(palette.line))
                    .px(px(12.0))
                    .py(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(icon_in_pack(Icon::Settings, 19.0, palette.ink, &pack_id))
                            .child(
                                div()
                                    .text_size(px(17.0))
                                    .text_color(rgba(palette.ink))
                                    .child("Settings"),
                            ),
                    )
                    // Live Settings Search Box
                    .child(
                        div()
                            .id("settings-search-box")
                            .w_full()
                            .h(px(34.0))
                            .px(px(10.0))
                            .rounded(px(radius.control()))
                            .bg(rgba(palette.paper))
                            .border_1()
                            .border_color(if self.input_target == Some(TextInputTarget::SettingsSearch) {
                                rgba(palette.accent)
                            } else {
                                rgba(palette.line)
                            })
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_text()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.input_target = Some(TextInputTarget::SettingsSearch);
                                window.focus(&this.focus_handle, cx);
                                cx.notify();
                            }))
                            .child(icon_in_pack(Icon::Search, 14.0, palette.ink_soft, &pack_id))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(if self.settings_search.is_empty() {
                                        rgba(palette.ink_soft)
                                    } else {
                                        rgba(palette.ink)
                                    })
                                    .child(if self.settings_search.is_empty() {
                                        "Search settings…".to_string()
                                    } else if self.input_target == Some(TextInputTarget::SettingsSearch) {
                                        format!("{}|", self.settings_search)
                                    } else {
                                        self.settings_search.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-nav-list")
                            .flex_1()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .children(visible_sections.into_iter().map(|section| {
                                let selected = section == active;
                                div()
                                    .id(("set-nav", section as usize))
                                    .w_full()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(radius.control()))
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .cursor_pointer()
                                    .bg(if selected {
                                        rgba(palette.select_wash)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .text_color(if selected {
                                        rgba(palette.ink)
                                    } else {
                                        rgba(palette.ink_soft)
                                    })
                                    .hover(|s| {
                                        if selected { s } else { s.bg(rgba(palette.surface_hover)) }
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.settings_section = section;
                                        cx.notify();
                                    }))
                                    .child(icon_in_pack(
                                        section.icon(),
                                        15.0,
                                        if selected { palette.accent } else { palette.ink_soft },
                                        &pack_id,
                                    ))
                                    .child(div().text_size(px(13.0)).child(section.label()))
                            })),
                    ),
            )
            // Right content area (scrollable)
            .child(
                div()
                    .id("settings-content-scroll")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .px(px(40.0))
                    .py(px(30.0))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(24.0))
                                    .text_color(rgba(palette.ink))
                                    .child(active.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgba(palette.ink_soft))
                                    .child(active.subtitle()),
                            ),
                    )
                    .child(match active {
                        SettingsSection::General => self.render_settings_general(palette, cx),
                        SettingsSection::Appearance => self.render_settings_appearance(palette, cx),
                        SettingsSection::TabsAndSidebar => self.render_settings_tabs(palette, cx),
                        SettingsSection::Spaces => self.render_settings_spaces(palette, cx),
                        SettingsSection::Routing => self.render_settings_routing(palette, cx),
                        SettingsSection::Boosts => self.render_settings_boosts(palette, cx),
                        SettingsSection::Search => self.render_settings_search(palette, cx),
                        SettingsSection::Privacy => self.render_settings_privacy(palette, cx),
                        SettingsSection::Downloads => self.render_settings_downloads(palette, cx),
                        SettingsSection::Shortcuts => self.render_settings_shortcuts(palette, cx),
                        SettingsSection::Accessibility => self.render_settings_accessibility(palette, cx),
                        SettingsSection::Advanced => self.render_settings_advanced(palette, cx),
                        SettingsSection::About => about_sara_card(palette).into_any_element(),
                    }),
            )
    }

    fn render_settings_general(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        settings_card(r, palette)
            .child(settings_row(
                "Startup behavior",
                "Choose what opens when you launch Sara.",
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        div().id("st-restore").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.startup_mode = StartupMode::RestoreSession;
                            this.persist_state();
                            cx.notify();
                        })).child(chip("Restore", self.settings.startup_mode == StartupMode::RestoreSession, palette, r)),
                    )
                    .child(
                        div().id("st-newtab").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.startup_mode = StartupMode::NewTab;
                            this.persist_state();
                            cx.notify();
                        })).child(chip("New tab", self.settings.startup_mode == StartupMode::NewTab, palette, r)),
                    )
                    .child(
                        div().id("st-home").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.startup_mode = StartupMode::HomePage;
                            this.persist_state();
                            cx.notify();
                        })).child(chip("Home", self.settings.startup_mode == StartupMode::HomePage, palette, r)),
                    ),
            ))
            .child(settings_row(
                "New tab behavior",
                "Controls what appears when opening a new tab.",
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        div().id("nt-sara").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.new_tab_behavior = NewTabBehavior::SaraNewTab;
                            this.persist_state();
                            cx.notify();
                        })).child(chip("Śūnya", self.settings.new_tab_behavior == NewTabBehavior::SaraNewTab, palette, r)),
                    )
                    .child(
                        div().id("nt-blank").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.new_tab_behavior = NewTabBehavior::Blank;
                            this.persist_state();
                            cx.notify();
                        })).child(chip("Blank", self.settings.new_tab_behavior == NewTabBehavior::Blank, palette, r)),
                    )
                    .child(
                        div().id("nt-custom").on_click(cx.listener(|this, _, _, cx| {
                            this.settings.new_tab_behavior = NewTabBehavior::CustomUrl;
                            this.persist_state();
                            cx.notify();
                        })).child(chip("Custom URL", self.settings.new_tab_behavior == NewTabBehavior::CustomUrl, palette, r)),
                    ),
            ))
            .child(settings_row(
                "Home page",
                &format!("Current: {}", self.settings.home_page),
                palette,
                div()
                    .id("set-home-current")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.home_page = "sara://newtab".into();
                        this.persist_state();
                        this.show_toast("Home page set to Śūnya canvas", cx);
                        cx.notify();
                    }))
                    .child(chip("Use Śūnya", self.settings.home_page == "sara://newtab", palette, r)),
            ))
            .child(settings_row(
                "Language",
                "Browser interface display language.",
                palette,
                div()
                    .text_size(px(12.5))
                    .text_color(rgba(palette.ink_soft))
                    .child(self.settings.language.clone()),
            ))
            .into_any_element()
    }

    fn render_settings_appearance(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                settings_card(r, palette)
                    .child(settings_row(
                        "Theme mode",
                        "Choose Light (Prakāśa), Dark (Rātri), or follow Windows.",
                        palette,
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(div().id("tm-light").on_click(cx.listener(|this, _, _, cx| {
                                this.set_theme_mode(ThemeMode::Light, cx);
                            })).child(chip("Light", self.settings.theme_mode == ThemeMode::Light, palette, r)))
                            .child(div().id("tm-dark").on_click(cx.listener(|this, _, _, cx| {
                                this.set_theme_mode(ThemeMode::Dark, cx);
                            })).child(chip("Dark", self.settings.theme_mode == ThemeMode::Dark, palette, r)))
                            .child(div().id("tm-sys").on_click(cx.listener(|this, _, _, cx| {
                                this.set_theme_mode(ThemeMode::System, cx);
                            })).child(chip("System", self.settings.theme_mode == ThemeMode::System, palette, r))),
                    ))
                    .child(settings_row(
                        "Accent color",
                        "Used for active highlights, rings, and primary controls.",
                        palette,
                        div().flex().gap(px(7.0)).children(
                            SPACE_ACCENT_PRESETS.iter().map(|&(name, hex)| {
                                let selected = self.settings.accent_color == hex;
                                div()
                                    .id(("acc-col", hex as usize))
                                    .w(px(22.0))
                                    .h(px(22.0))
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
                                        this.settings.accent_color = hex;
                                        this.persist_state();
                                        this.show_toast(format!("Accent: {name}"), cx);
                                        cx.notify();
                                    }))
                            }),
                        ),
                    ))
                    .child(settings_row(
                        "Interface density",
                        "Adjust tab row height and favorite tile spacing.",
                        palette,
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(div().id("den-cmp").on_click(cx.listener(|this, _, _, cx| {
                                this.settings.density = InterfaceDensity::Compact;
                                this.persist_state();
                                cx.notify();
                            })).child(chip("Compact", self.settings.density == InterfaceDensity::Compact, palette, r)))
                            .child(div().id("den-com").on_click(cx.listener(|this, _, _, cx| {
                                this.settings.density = InterfaceDensity::Comfortable;
                                this.persist_state();
                                cx.notify();
                            })).child(chip("Comfortable", self.settings.density == InterfaceDensity::Comfortable, palette, r)))
                            .child(div().id("den-spa").on_click(cx.listener(|this, _, _, cx| {
                                this.settings.density = InterfaceDensity::Spacious;
                                this.persist_state();
                                cx.notify();
                            })).child(chip("Spacious", self.settings.density == InterfaceDensity::Spacious, palette, r))),
                    ))
                    .child(settings_row(
                        "Corner radius",
                        "Control roundness of page cards, controls, and dialogs.",
                        palette,
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(div().id("rad-sh").on_click(cx.listener(|this, _, _, cx| {
                                this.settings.corner_radius = CornerRadius::Sharp;
                                this.persist_state();
                                cx.notify();
                            })).child(chip("Sharp", self.settings.corner_radius == CornerRadius::Sharp, palette, r)))
                            .child(div().id("rad-bal").on_click(cx.listener(|this, _, _, cx| {
                                this.settings.corner_radius = CornerRadius::Balanced;
                                this.persist_state();
                                cx.notify();
                            })).child(chip("Balanced", self.settings.corner_radius == CornerRadius::Balanced, palette, r)))
                            .child(div().id("rad-soft").on_click(cx.listener(|this, _, _, cx| {
                                this.settings.corner_radius = CornerRadius::Soft;
                                this.persist_state();
                                cx.notify();
                            })).child(chip("Soft", self.settings.corner_radius == CornerRadius::Soft, palette, r))),
                    ))
                    .child(
                        div().id("tog-space-tint").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            this.settings.space_tint_enabled = !this.settings.space_tint_enabled;
                            this.persist_state();
                            cx.notify();
                        })).child(settings_row(
                            "Subtle Space tinting",
                            "Blend active Space color gently into the sidebar surface.",
                            palette,
                            toggle_pill(self.settings.space_tint_enabled, palette.accent, palette),
                        )),
                    )
                    .child(
                        div().id("tog-anims").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            this.settings.animations_enabled = !this.settings.animations_enabled;
                            this.persist_state();
                            cx.notify();
                        })).child(settings_row(
                            "Fluid UI animations",
                            "Zero-bounce paper easing for sidebar, top bar, menus, and dialogs.",
                            palette,
                            toggle_pill(self.settings.animations_enabled, palette.accent, palette),
                        )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.0))
                    .child(color_swatch("Rail", if palette.is_dark { "#141518" } else { "#F1F3F6" }, palette.window_bg, palette))
                    .child(color_swatch("Surface", if palette.is_dark { "#1A1C21" } else { "#FFFFFF" }, palette.paper, palette))
                    .child(color_swatch("Text", if palette.is_dark { "#EBEEF2" } else { "#181B20" }, palette.ink, palette))
                    .child(color_swatch("Accent", &format!("#{:06X}", palette.accent >> 8), palette.accent, palette))
                    .child(color_swatch("Shield", if palette.is_dark { "#22C55E" } else { "#16A34A" }, palette.sage, palette)),
            )
            .into_any_element()
    }

    fn render_settings_tabs(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        settings_card(r, palette)
            .child(settings_row(
                "Sidebar width",
                "Select preferred sidebar width (persisted across restarts).",
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(div().id("sw-236").on_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(236.0, cx);
                    })).child(chip("236px", (self.settings.sidebar_width - 236.0).abs() < 2.0, palette, r)))
                    .child(div().id("sw-264").on_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(264.0, cx);
                    })).child(chip("264px", (self.settings.sidebar_width - 264.0).abs() < 2.0, palette, r)))
                    .child(div().id("sw-304").on_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(304.0, cx);
                    })).child(chip("304px", (self.settings.sidebar_width - 304.0).abs() < 2.0, palette, r))),
            ))
            .child(
                div().id("ts-favs").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.show_favorites = !this.settings.show_favorites;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Show Favorites grid",
                    "Keep pinned quick-access tiles at the top of the sidebar.",
                    palette,
                    toggle_pill(self.settings.show_favorites, palette.accent, palette),
                )),
            )
            .child(
                div().id("ts-sleep").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.show_sleep_button = !this.settings.show_sleep_button;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Show Sleep button on background tabs",
                    "Discard idle WebView2 renderers manually to free RAM immediately.",
                    palette,
                    toggle_pill(self.settings.show_sleep_button, palette.accent, palette),
                )),
            )
            .child(
                div().id("ts-autohide").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.auto_hide_topbar = !this.settings.auto_hide_topbar;
                    if !this.settings.auto_hide_topbar {
                        this.set_topbar_hidden(false, cx);
                    }
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Auto-hide top bar while scrolling",
                    "Collapse the minimal window top strip when scrolling down webpages.",
                    palette,
                    toggle_pill(self.settings.auto_hide_topbar, palette.accent, palette),
                )),
            )
            .child(settings_row(
                "Auto-archive idle tabs",
                "Move inactive Today tabs to Archive after idle duration.",
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(div().id("aa-never").on_click(cx.listener(|this, _, _, cx| {
                        this.settings.auto_archive_secs = 0;
                        this.persist_state();
                        cx.notify();
                    })).child(chip("Never", self.settings.auto_archive_secs == 0, palette, r)))
                    .child(div().id("aa-12h").on_click(cx.listener(|this, _, _, cx| {
                        this.settings.auto_archive_secs = 12 * 3600;
                        this.persist_state();
                        cx.notify();
                    })).child(chip("12h", self.settings.auto_archive_secs == 12 * 3600, palette, r)))
                    .child(div().id("aa-24h").on_click(cx.listener(|this, _, _, cx| {
                        this.settings.auto_archive_secs = 24 * 3600;
                        this.persist_state();
                        cx.notify();
                    })).child(chip("24h", self.settings.auto_archive_secs == 24 * 3600, palette, r)))
                    .child(div().id("aa-7d").on_click(cx.listener(|this, _, _, cx| {
                        this.settings.auto_archive_secs = 7 * 24 * 3600;
                        this.persist_state();
                        cx.notify();
                    })).child(chip("7d", self.settings.auto_archive_secs == 7 * 24 * 3600, palette, r))),
            ))
            .child(
                div().id("ts-confirm-del").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.confirm_space_delete = !this.settings.confirm_space_delete;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Confirm before deleting a Space",
                    "Prevent accidental Space removal. Tabs are always kept safely in Global view.",
                    palette,
                    toggle_pill(self.settings.confirm_space_delete, palette.accent, palette),
                )),
            )
            .into_any_element()
    }

    fn render_settings_spaces(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let pack_id = self.settings.active_icon_pack_id.clone();
        let r = self.settings.corner_radius;
        let has_spaces = !self.workspace.spaces.is_empty();

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(740.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgba(palette.ink_soft))
                            .child("Spaces are never created automatically. Global view always works without any Spaces."),
                    )
                    .child(
                        div()
                            .id("settings-create-space-btn")
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(r.control()))
                            .bg(rgba(palette.accent))
                            .text_color(rgba(0xFBFAF7FF))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_create_space_modal(window, cx);
                            }))
                            .child(icon_in_pack(Icon::Plus, 15.0, 0xFBFAF7FF, &pack_id))
                            .child("Create Space"),
                    ),
            )
            .when(!has_spaces, |d| {
                d.child(empty_state_card(
                    Icon::Layers,
                    &pack_id,
                    "No Spaces created yet",
                    "Browse freely in Global view, or click Create Space when you want a dedicated workspace.",
                    palette,
                ))
            })
            .when(has_spaces, |d| {
                d.child(
                    settings_card(r, palette).children(
                        self.workspace.spaces.iter().enumerate().map(|(idx, s)| {
                            let sid = s.id;
                            let count = self
                                .workspace
                                .tabs
                                .iter()
                                .filter(|t| t.space_id == Some(sid))
                                .count();
                            let space_icon = Icon::from_space_key(&s.icon);
                            let total = self.workspace.spaces.len();
                            div()
                                .w_full()
                                .px(px(18.0))
                                .py(px(12.0))
                                .border_b_1()
                                .border_color(rgba(palette.line))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .w(px(32.0))
                                                .h(px(32.0))
                                                .rounded(px(8.0))
                                                .bg(rgba(s.theme.accent))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(icon_in_pack(space_icon, 16.0, 0xFBFAF7FF, &pack_id)),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_size(px(13.5))
                                                        .text_color(rgba(palette.ink))
                                                        .child(s.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(rgba(palette.ink_soft))
                                                        .child(format!("{count} tabs · {:?}", s.appearance)),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .when(idx > 0, |row| {
                                            row.child(
                                                div()
                                                    .id(("sp-up", sid.0.as_u128() as usize))
                                                    .w(px(28.0))
                                                    .h(px(28.0))
                                                    .rounded(px(6.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|st| st.bg(rgba(palette.surface_hover)))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.workspace.reorder_space(sid, -1);
                                                        this.persist_state();
                                                        cx.notify();
                                                    }))
                                                    .child(icon_in_pack(Icon::ChevronUp, 15.0, palette.ink_soft, &pack_id)),
                                            )
                                        })
                                        .when(idx + 1 < total, |row| {
                                            row.child(
                                                div()
                                                    .id(("sp-dn", sid.0.as_u128() as usize))
                                                    .w(px(28.0))
                                                    .h(px(28.0))
                                                    .rounded(px(6.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|st| st.bg(rgba(palette.surface_hover)))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.workspace.reorder_space(sid, 1);
                                                        this.persist_state();
                                                        cx.notify();
                                                    }))
                                                    .child(icon_in_pack(Icon::ChevronDown, 15.0, palette.ink_soft, &pack_id)),
                                            )
                                        })
                                        .child(
                                            div()
                                                .id(("sp-edit", sid.0.as_u128() as usize))
                                                .w(px(28.0))
                                                .h(px(28.0))
                                                .rounded(px(6.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|st| st.bg(rgba(palette.surface_hover)))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.open_edit_space_modal(sid, window, cx);
                                                }))
                                                .child(icon_in_pack(Icon::Edit, 15.0, palette.ink_soft, &pack_id)),
                                        )
                                        .child(
                                            div()
                                                .id(("sp-del", sid.0.as_u128() as usize))
                                                .w(px(28.0))
                                                .h(px(28.0))
                                                .rounded(px(6.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|st| st.bg(rgba(palette.surface_hover)))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.request_delete_space(sid, window, cx);
                                                }))
                                                .child(icon_in_pack(Icon::Trash, 15.0, palette.danger_text, &pack_id)),
                                        ),
                                )
                        }),
                    ),
                )
            })
            .into_any_element()
    }

    fn render_settings_routing(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        let pack_id = self.settings.active_icon_pack_id.clone();
        let rules = self.routing.rules.clone();
        let spaces = self.workspace.spaces.clone();
        let active_host = self
            .workspace
            .active_tab()
            .map(|t| arc_core::display_host(&t.current_url))
            .filter(|h| !h.is_empty() && !h.contains("newtab") && !h.contains("settings"))
            .unwrap_or_default();

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                settings_card(r, palette).child(settings_row(
                    "Route current site into a Space",
                    if active_host.is_empty() {
                        "Open a website and create a Space to add automatic domain routing rules."
                    } else {
                        "Clicking a matching domain opens it directly in the selected Space."
                    },
                    palette,
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(spaces.iter().map(|s| {
                            let sid = s.id;
                            let sname = s.name.clone();
                            let host = active_host.clone();
                            div()
                                .id(("add-route", sid.0.as_u128() as usize))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if host.is_empty() {
                                        this.show_toast("Open a website first to add a routing rule", cx);
                                        return;
                                    }
                                    this.routing.add_rule(arc_routing::RoutingRule::domain(
                                        format!("{host} → {sname}"),
                                        host.clone(),
                                        arc_routing::RouteTarget::Space(sid),
                                        10,
                                    ));
                                    this.persist_state();
                                    this.show_toast(format!("Routing {host} → {sname}"), cx);
                                    cx.notify();
                                }))
                                .child(chip(&format!("→ {}", s.name), false, palette, r))
                        })),
                )),
            )
            .when(rules.is_empty(), |col| {
                col.child(empty_state_card(
                    Icon::Route,
                    &pack_id,
                    "No routing rules yet",
                    "Create a Space and add a rule above to route websites like github.com or docs automatically.",
                    palette,
                ))
            })
            .when(!rules.is_empty(), |col| {
                col.child(settings_card(r, palette).children(rules.into_iter().map(|rule| {
                    let rid = rule.id;
                    let enabled = rule.enabled;
                    let subtitle = format!("Pattern: {}", rule.pattern);
                    settings_row(
                        &rule.name,
                        &subtitle,
                        palette,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id(("rt-tog", rid.as_u128() as usize))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(rr) = this.routing.rules.iter_mut().find(|x| x.id == rid) {
                                            rr.enabled = !rr.enabled;
                                        }
                                        this.persist_state();
                                        cx.notify();
                                    }))
                                    .child(toggle_pill(enabled, palette.accent, palette)),
                            )
                            .child(
                                div()
                                    .id(("rt-del", rid.as_u128() as usize))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.routing.remove_rule(rid);
                                        this.persist_state();
                                        cx.notify();
                                    }))
                                    .child(chip("Remove", false, palette, r)),
                            ),
                    )
                })))
            })
            .into_any_element()
    }

    fn render_settings_boosts(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        let pack_id = self.settings.active_icon_pack_id.clone();
        let boosts = self.boosts.boosts.clone();
        let active_host = self
            .workspace
            .active_tab()
            .map(|t| arc_core::display_host(&t.current_url))
            .filter(|h| !h.is_empty() && !h.contains("newtab") && !h.contains("settings"))
            .unwrap_or_default();

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                settings_card(r, palette)
                    .child(settings_row(
                        "Quick-boost active website",
                        "Toggle smart dark-invert or launch the point-and-click Element Zapper to hide distracting page elements.",
                        palette,
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("boost-invert-add")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if active_host.is_empty() {
                                            this.show_toast("Open a website first to boost it", cx);
                                            return;
                                        }
                                        let mut b = arc_boosts::Boost::new(
                                            format!("{active_host} Dark Invert"),
                                            active_host.clone(),
                                        );
                                        b.theme.invert = true;
                                        this.boosts.boosts.push(b);
                                        this.persist_state();
                                        this.show_toast(format!("Boost added for {active_host}"), cx);
                                        cx.notify();
                                    }))
                                    .child(chip("Add Dark Invert", false, palette, r)),
                            )
                            .child(
                                div()
                                    .id("boost-zap-btn")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.launch_element_zapper(cx);
                                    }))
                                    .child(chip("Element Zapper", true, palette, r)),
                            ),
                    )),
            )
            .when(boosts.is_empty(), |col| {
                col.child(empty_state_card(
                    Icon::Sparkles,
                    &pack_id,
                    "No Site Boosts yet",
                    "Use Dark Invert or Element Zapper on any website to save custom styling permanently.",
                    palette,
                ))
            })
            .when(!boosts.is_empty(), |col| {
                col.child(settings_card(r, palette).children(boosts.into_iter().map(|b| {
                    let bid = b.id;
                    let enabled = b.enabled;
                    let desc = format!(
                        "{} · {} zapped element(s){}",
                        b.origin_pattern,
                        b.zapped_selectors.len(),
                        if b.theme.invert { " · dark invert" } else { "" }
                    );
                    settings_row(
                        &b.name,
                        &desc,
                        palette,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id(("bt-tog", bid.as_u128() as usize))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(item) = this.boosts.boosts.iter_mut().find(|x| x.id == bid) {
                                            item.enabled = !item.enabled;
                                        }
                                        this.persist_state();
                                        cx.notify();
                                    }))
                                    .child(toggle_pill(enabled, palette.accent, palette)),
                            )
                            .child(
                                div()
                                    .id(("bt-del", bid.as_u128() as usize))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.boosts.boosts.retain(|x| x.id != bid);
                                        this.persist_state();
                                        cx.notify();
                                    }))
                                    .child(chip("Remove", false, palette, r)),
                            ),
                    )
                })))
            })
            .into_any_element()
    }

    fn render_settings_search(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        settings_card(r, palette)
            .child(settings_row(
                "Default search engine",
                "Used in the Command Palette and Śūnya search bar.",
                palette,
                div().flex().flex_wrap().gap(px(6.0)).children(
                    SearchEngine::ALL.iter().copied().map(|engine| {
                        let sel = self.settings.search_engine == engine;
                        div()
                            .id(("se-pick", engine as usize))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.search_engine = engine;
                                this.workspace.default_search_template =
                                    engine.url_template().to_string();
                                this.persist_state();
                                cx.notify();
                            }))
                            .child(chip(engine.label(), sel, palette, r))
                    }),
                ),
            ))
            .child(
                div().id("sr-sug").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.search_suggestions = !this.settings.search_suggestions;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Show history & bookmark suggestions",
                    "Display matching tabs, bookmarks, and history in the Command Palette.",
                    palette,
                    toggle_pill(self.settings.search_suggestions, palette.accent, palette),
                )),
            )
            .child(
                div().id("sr-clean").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.clean_copy_url = !this.settings.clean_copy_url;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Clean URLs when copying",
                    "Strip tracking parameters (utm_*, fbclid, gclid, si) automatically.",
                    palette,
                    toggle_pill(self.settings.clean_copy_url, palette.accent, palette),
                )),
            )
            .into_any_element()
    }

    fn render_settings_privacy(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        let rules_count = self.adblocker.active_rule_count();
        let total_blocked = self.adblocker.total_blocked();
        let recent = self.adblocker.recent_blocked(6);

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                settings_card(r, palette)
                    .child(
                        div().id("pr-kav").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            let on = this.adblocker.toggle_global();
                            this.settings.kavacha_enabled = on;
                            this.persist_state();
                            cx.notify();
                        })).child(settings_row(
                            "Kavacha ad & tracker shield",
                            &format!("uBlock-compatible Rust engine ({rules_count} rules · {total_blocked} blocked this session)."),
                            palette,
                            toggle_pill(self.settings.kavacha_enabled, palette.sage, palette),
                        )),
                    )
                    .child(
                        div().id("pr-3p").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            this.settings.block_third_party_trackers = !this.settings.block_third_party_trackers;
                            this.persist_state();
                            cx.notify();
                        })).child(settings_row(
                            "Block third-party trackers",
                            "Drop known analytics & ad pixels before download.",
                            palette,
                            toggle_pill(self.settings.block_third_party_trackers, palette.sage, palette),
                        )),
                    )
                    .child(
                        div().id("pr-https").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            this.settings.upgrade_https = !this.settings.upgrade_https;
                            this.persist_state();
                            cx.notify();
                        })).child(settings_row(
                            "Prefer HTTPS navigation",
                            "Upgrade bare domains to encrypted HTTPS automatically.",
                            palette,
                            toggle_pill(self.settings.upgrade_https, palette.sage, palette),
                        )),
                    )
                    .child(settings_row(
                        "Clear browsing data",
                        &format!("{} history entries · {} archived tabs", self.history.len(), self.archive.len()),
                        palette,
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(div().id("clr-hist").on_click(cx.listener(|this, _, _, cx| {
                                this.history.clear();
                                this.persist_state();
                                this.show_toast("History cleared", cx);
                                cx.notify();
                            })).child(chip("Clear history", false, palette, r)))
                            .child(div().id("clr-arch").on_click(cx.listener(|this, _, _, cx| {
                                this.archive.clear();
                                this.persist_state();
                                this.show_toast("Archive cleared", cx);
                                cx.notify();
                            })).child(chip("Clear archive", false, palette, r))),
                    )),
            )
            .when(!recent.is_empty(), |col| {
                col.child(
                    settings_card(r, palette)
                        .p(px(14.0))
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgba(palette.ink_soft))
                                .child("Recent blocked requests"),
                        )
                        .children(recent.into_iter().map(|evt| {
                            div()
                                .text_size(px(12.0))
                                .text_color(rgba(palette.ink_soft))
                                .child(format!("[{}] {}", evt.resource_type, evt.host))
                        })),
                )
            })
            .into_any_element()
    }

    fn render_settings_downloads(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        let dir_label = if self.settings.download_dir.is_empty() {
            default_downloads_dir().display().to_string()
        } else {
            self.settings.download_dir.clone()
        };

        settings_card(r, palette)
            .child(settings_row(
                "Download folder",
                &dir_label,
                palette,
                div()
                    .id("dl-open-page")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_internal_singleton("sara://downloads", window, cx);
                    }))
                    .child(chip("Open list", false, palette, r)),
            ))
            .child(
                div().id("dl-ask").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.ask_where_to_save = !this.settings.ask_where_to_save;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Ask before saving files",
                    "Confirm downloads before writing to disk.",
                    palette,
                    toggle_pill(self.settings.ask_where_to_save, palette.accent, palette),
                )),
            )
            .child(
                div().id("dl-notif").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.download_notifications = !this.settings.download_notifications;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Download notifications",
                    "Show subtle completion notice in the sidebar.",
                    palette,
                    toggle_pill(self.settings.download_notifications, palette.accent, palette),
                )),
            )
            .into_any_element()
    }

    fn render_settings_shortcuts(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        let labels = [
            ("command_bar", "Open Command Palette / New Tab"),
            ("focus_url", "Edit Current Address"),
            ("close_tab", "Close Active Tab"),
            ("reload_page", "Reload Current Page"),
            ("toggle_sidebar", "Expand / Collapse Sidebar"),
            ("distill_mode", "Toggle Distill Mode (Reader)"),
            ("split_view", "Toggle Split View"),
            ("toggle_theme", "Switch Light / Dark Mode"),
            ("reopen_closed", "Reopen Last Closed Tab"),
            ("bookmark_page", "Bookmark Current Page"),
            ("find_in_page", "Find in Page"),
            ("open_history", "Open History"),
            ("open_downloads", "Open Downloads"),
            ("open_settings", "Open Settings"),
            ("toggle_fullscreen", "Full-Screen Mode"),
            ("open_devtools", "Developer Tools"),
            ("clean_copy", "Copy Clean URL (strip trackers)"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(740.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(palette.ink_soft))
                            .child("Click any shortcut pill and press a key combination to rebind."),
                    )
                    .child(
                        div()
                            .id("reset-shortcuts")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.shortcuts = arc_core::default_shortcuts();
                                this.capturing_shortcut = None;
                                this.sync_registered_shortcuts();
                                this.persist_state();
                                this.show_toast("Shortcuts restored", cx);
                                cx.notify();
                            }))
                            .child(chip("Restore defaults", false, palette, r)),
                    ),
            )
            .child(settings_card(r, palette).children(labels.iter().map(|&(id, desc)| {
                let is_capturing = self.capturing_shortcut.as_deref() == Some(id);
                let chord = self.settings.shortcut(id).to_uppercase();
                let id_owned = id.to_string();
                settings_row(
                    desc,
                    id,
                    palette,
                    div()
                        .id(("kb-btn", id.len() + id.bytes().map(|b| b as usize).sum::<usize>()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.capturing_shortcut = Some(id_owned.clone());
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }))
                        .child(chip(
                            if is_capturing { "Press keys…" } else { &chord },
                            is_capturing,
                            palette,
                            r,
                        )),
                )
            })))
            .into_any_element()
    }

    fn render_settings_accessibility(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        settings_card(r, palette)
            .child(
                div().id("ac-rm").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.reduced_motion = !this.settings.reduced_motion;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Reduced motion",
                    "Disable slide and fade transitions (also honors Windows animation preference).",
                    palette,
                    toggle_pill(self.settings.reduced_motion, palette.accent, palette),
                )),
            )
            .child(
                div().id("ac-hc").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.high_contrast = !this.settings.high_contrast;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "High-contrast borders & text",
                    "Strengthen dividers and secondary text readability.",
                    palette,
                    toggle_pill(self.settings.high_contrast, palette.accent, palette),
                )),
            )
            .child(
                div().id("ac-fr").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.focus_rings = !this.settings.focus_rings;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Visible focus rings",
                    "Highlight focused controls clearly for keyboard navigation.",
                    palette,
                    toggle_pill(self.settings.focus_rings, palette.accent, palette),
                )),
            )
            .child(settings_row(
                "Text scaling",
                "Scale interface typography comfortably across the browser shell.",
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .children([0.9_f32, 1.0, 1.1, 1.2].iter().map(|&scale| {
                        let label = format!("{}%", (scale * 100.0).round() as i32);
                        let sel = (self.settings.text_scale - scale).abs() < 0.02;
                        div()
                            .id(("ts-scale", (scale * 100.0) as usize))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.text_scale = scale;
                                this.persist_state();
                                cx.notify();
                            }))
                            .child(chip(&label, sel, palette, r))
                    })),
            ))
            .into_any_element()
    }

    fn render_settings_advanced(&self, palette: SaraPalette, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let r = self.settings.corner_radius;
        let installed = crate::installer::is_installed();
        let install_desc = if installed {
            format!("Installed at {}", crate::installer::install_dir().display())
        } else {
            "Running in portable mode. Install to add Start Menu, Desktop shortcut, and Windows Apps entry (no admin required).".to_string()
        };
        settings_card(r, palette)
            .child(settings_row(
                "Application installation",
                &install_desc,
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("adv-install-btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                match crate::installer::install_current_user() {
                                    Ok(path) => this.show_toast(
                                        format!("Installed to {}", path.display()),
                                        cx,
                                    ),
                                    Err(err) => this.show_toast(format!("Install failed: {err}"), cx),
                                }
                                cx.notify();
                            }))
                            .child(chip(
                                if installed { "Reinstall / Update" } else { "Install Sara" },
                                !installed,
                                palette,
                                r,
                            )),
                    )
                    .when(installed, |row| {
                        row.child(
                            div()
                                .id("adv-uninstall-btn")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_uninstall_confirm(window, cx);
                                }))
                                .child(chip("Uninstall", false, palette, r)),
                        )
                    }),
            ))
            .child(settings_row(
                "Developer tools",
                "Inspect the active webpage DOM, console, and network via WebView2 DevTools (F12).",
                palette,
                div()
                    .id("adv-devtools")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_devtools(cx);
                    }))
                    .child(chip("Open DevTools", false, palette, r)),
            ))
            .child(
                div().id("adv-hw").cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.settings.hardware_accel = !this.settings.hardware_accel;
                    this.persist_state();
                    cx.notify();
                })).child(settings_row(
                    "Hardware acceleration",
                    "GPU-accelerated Direct3D 11 rendering active (takes effect on next restart).",
                    palette,
                    toggle_pill(self.settings.hardware_accel, palette.accent, palette),
                )),
            )
            .child(settings_row(
                "Backup & restore settings",
                "Exports or imports %LOCALAPPDATA%\\sara\\settings_backup.json.",
                palette,
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(div().id("adv-exp").on_click(cx.listener(|this, _, _, cx| {
                        this.export_settings_backup(cx);
                    })).child(chip("Export JSON", false, palette, r)))
                    .child(div().id("adv-imp").on_click(cx.listener(|this, _, _, cx| {
                        this.import_settings_backup(cx);
                    })).child(chip("Import JSON", false, palette, r))),
            ))
            .child(settings_row(
                "Import Arc sidebar",
                "Imports spaces & pinned tabs from %LOCALAPPDATA%\\sara\\StorableSidebar.json.",
                palette,
                div()
                    .id("adv-arc-imp")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.import_arc_sidebar_from_disk(cx);
                    }))
                    .child(chip("Import Arc", false, palette, r)),
            ))
            .child(settings_row(
                "Reset all settings",
                "Restores default preferences without deleting your tabs, bookmarks, or Spaces.",
                palette,
                div()
                    .id("adv-reset")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_reset_settings_confirm(window, cx);
                    }))
                    .child(chip("Reset settings", false, palette, r)),
            ))
            .into_any_element()
    }
}

pub fn default_downloads_dir() -> std::path::PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        std::path::PathBuf::from(profile).join("Downloads")
    } else {
        std::env::temp_dir()
    }
}
