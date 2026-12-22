use arc_core::{CornerRadius, display_host};
use gpui_kit::{
    IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px, rgba,
};

use crate::brand::{SaraPalette, bindu_mark, kavacha_dot, sara_wordmark};
use crate::icons::{Icon, icon_in_pack};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Appearance,
    TabsAndSidebar,
    Spaces,
    Routing,
    Boosts,
    Search,
    Privacy,
    Downloads,
    Shortcuts,
    Accessibility,
    Advanced,
    About,
}

impl SettingsSection {
    pub const ALL: &[Self] = &[
        Self::General,
        Self::Appearance,
        Self::TabsAndSidebar,
        Self::Spaces,
        Self::Routing,
        Self::Boosts,
        Self::Search,
        Self::Privacy,
        Self::Downloads,
        Self::Shortcuts,
        Self::Accessibility,
        Self::Advanced,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::TabsAndSidebar => "Tabs & Sidebar",
            Self::Spaces => "Spaces",
            Self::Routing => "Link Routing",
            Self::Boosts => "Site Boosts",
            Self::Search => "Search",
            Self::Privacy => "Privacy & Security",
            Self::Downloads => "Downloads",
            Self::Shortcuts => "Keyboard Shortcuts",
            Self::Accessibility => "Accessibility",
            Self::Advanced => "Advanced",
            Self::About => "About Sara",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Startup behavior, home page, new tab, and language.",
            Self::Appearance => "Theme polarity, accent colors, density, corners, and motion.",
            Self::TabsAndSidebar => "Pinned tabs, favorites, archiving, and sidebar behavior.",
            Self::Spaces => "Create, customize, reorder, or remove your Spaces.",
            Self::Routing => "Air Traffic Control: route matching domains into Spaces automatically.",
            Self::Boosts => "Per-site dark invert, zapped elements, and custom CSS styling.",
            Self::Search => "Default search engine, suggestions, and clean URL copying.",
            Self::Privacy => "Kavacha tracking shield, HTTPS upgrades, and browsing data.",
            Self::Downloads => "Download location, prompts, notifications, and history.",
            Self::Shortcuts => "View and customize keyboard shortcuts across Sara.",
            Self::Accessibility => "Reduced motion, high contrast, focus rings, and text scaling.",
            Self::Advanced => "Install/uninstall, developer tools, backup, Arc import, and reset.",
            Self::About => "The pure essence of the web.",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Settings,
            Self::Appearance => Icon::Palette,
            Self::TabsAndSidebar => Icon::Sidebar,
            Self::Spaces => Icon::Layers,
            Self::Routing => Icon::Route,
            Self::Boosts => Icon::Sparkles,
            Self::Search => Icon::Search,
            Self::Privacy => Icon::Shield,
            Self::Downloads => Icon::Download,
            Self::Shortcuts => Icon::Keyboard,
            Self::Accessibility => Icon::Accessibility,
            Self::Advanced => Icon::Sliders,
            Self::About => Icon::Star,
        }
    }

    pub fn keywords(self) -> &'static str {
        match self {
            Self::General => "startup home page new tab language restore session",
            Self::Appearance => "light dark system theme accent color density corners font sidebar tint animation",
            Self::TabsAndSidebar => "tabs pinned favorites archive sleep sidebar width topbar auto hide",
            Self::Spaces => "spaces create delete rename color icon reorder global",
            Self::Routing => "air traffic control routing links domain rules space automatic",
            Self::Boosts => "boosts css invert dark mode zapper element hide customize site",
            Self::Search => "search engine duckduckgo google brave kagi bing suggestions clean copy utm",
            Self::Privacy => "privacy security kavacha adblock tracker cookies clear data https dnt",
            Self::Downloads => "downloads folder save ask notification history",
            Self::Shortcuts => "keyboard shortcuts hotkeys keybindings rebind reset",
            Self::Accessibility => "accessibility reduced motion contrast focus ring text scale zoom",
            Self::Advanced => "advanced install uninstall devtools hardware acceleration export import reset arc",
            Self::About => "about sara version sanskrit telugu brand",
        }
    }
}

pub fn settings_card(radius: CornerRadius, palette: SaraPalette) -> gpui_kit::Div {
    div()
        .w_full()
        .max_w(px(740.0))
        .rounded(px(radius.card()))
        .border_1()
        .border_color(rgba(palette.line))
        .bg(rgba(palette.paper))
        .overflow_hidden()
        .flex()
        .flex_col()
}

pub fn settings_row<T: IntoElement>(
    title: &str,
    description: &str,
    palette: SaraPalette,
    right: T,
) -> impl IntoElement + use<T> {
    div()
        .w_full()
        .px(px(18.0))
        .py(px(13.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .border_b_1()
        .border_color(rgba(palette.line))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgba(palette.ink))
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(rgba(palette.ink_soft))
                        .child(description.to_string()),
                ),
        )
        .child(right)
}

pub fn toggle_pill(on: bool, accent_hex: u32, palette: SaraPalette) -> impl IntoElement {
    div()
        .w(px(40.0))
        .h(px(22.0))
        .rounded_full()
        .p(px(3.0))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end().bg(rgba(accent_hex)))
        .when(!on, |d| {
            d.justify_start()
                .bg(rgba(palette.surface_quiet))
                .border_1()
                .border_color(rgba(palette.line))
        })
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded_full()
                .bg(if on {
                    rgba(0xFBFAF7FF)
                } else {
                    rgba(palette.ink_soft)
                }),
        )
}

pub fn chip(label: &str, selected: bool, palette: SaraPalette, radius: CornerRadius) -> impl IntoElement {
    div()
        .px(px(11.0))
        .py(px(5.0))
        .rounded(px(radius.control()))
        .text_size(px(12.0))
        .cursor_pointer()
        .bg(if selected {
            rgba(palette.accent)
        } else {
            rgba(palette.surface_quiet)
        })
        .text_color(if selected {
            rgba(0xFBFAF7FF)
        } else {
            rgba(palette.ink)
        })
        .border_1()
        .border_color(if selected {
            rgba(palette.accent)
        } else {
            rgba(palette.line)
        })
        .child(label.to_string())
}

pub fn color_swatch(
    label: &str,
    hex_label: &str,
    swatch_hex: u32,
    palette: SaraPalette,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .w(px(102.0))
        .child(
            div()
                .w(px(102.0))
                .h(px(46.0))
                .rounded(px(8.0))
                .bg(rgba(swatch_hex))
                .border_1()
                .border_color(rgba(palette.line)),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(rgba(palette.ink))
                .child(label.to_string()),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(rgba(palette.ink_soft))
                .child(hex_label.to_string()),
        )
}

pub fn about_sara_card(palette: SaraPalette) -> impl IntoElement {
    div()
        .w_full()
        .max_w(px(740.0))
        .flex()
        .flex_col()
        .gap(px(18.0))
        .p(px(24.0))
        .rounded(px(12.0))
        .bg(rgba(palette.paper))
        .border_1()
        .border_color(rgba(palette.line))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .child(bindu_mark(48.0, palette.ink, palette.accent))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(sara_wordmark(32.0, palette))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgba(palette.ink_soft))
                                .child("The Web, Distilled."),
                        ),
                ),
        )
        .child(div().w_full().h(px(1.0)).bg(rgba(palette.line)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .text_color(rgba(palette.ink))
                        .child("Sāra  ·  సార  ·  सार"),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgba(palette.ink_soft))
                        .child("noun · Sanskrit — Essence, core, marrow, pure distillation."),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgba(palette.ink_soft))
                        .child("Zero-bloat Rust browser built on GPUI + WebView2 with Kavacha ad blocking, Air Traffic Control routing, and Site Boosts."),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .text_color(rgba(palette.sage))
                .child(kavacha_dot(7.0, palette, true))
                .child("No accounts. No clutter. Just the web. · v0.3.0"),
        )
}

pub fn empty_state_card(
    kind: Icon,
    pack_id: &str,
    title: &str,
    subtitle: &str,
    palette: SaraPalette,
) -> impl IntoElement {
    div()
        .w_full()
        .max_w(px(520.0))
        .p(px(28.0))
        .rounded(px(12.0))
        .bg(rgba(palette.surface_quiet))
        .border_1()
        .border_color(rgba(palette.line))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .child(icon_in_pack(kind, 28.0, palette.ink_soft, pack_id))
        .child(
            div()
                .text_size(px(14.5))
                .text_color(rgba(palette.ink))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(rgba(palette.ink_soft))
                .child(subtitle.to_string()),
        )
}

pub fn command_tab_subtitle(url: &str, space_name: &str) -> String {
    format!("{} · {}", display_host(url), space_name)
}
