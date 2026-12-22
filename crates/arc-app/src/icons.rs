use gpui_kit::{IntoElement, ParentElement, Styled, div, px, rgba};

/// Unified browser UI icons rendered via Windows 11's native **`Segoe Fluent Icons`**
/// vector font (crisp, balanced real-life icons matching Microsoft Edge & Windows 11).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Reload,
    Sidebar,
    Search,
    Plus,
    Close,
    More,
    Lock,
    Shield,
    Reader,
    Share,
    Archive,
    Download,
    Split,
    Settings,
    Sleep,
    Sun,
    ResetPin,
    Profile,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    WinMin,
    WinMax,
    WinClose,
    // Features & tabs
    Bookmark,
    BookmarkFilled,
    History,
    Clock,
    Pin,
    Copy,
    Trash,
    Edit,
    Check,
    Fullscreen,
    Palette,
    Keyboard,
    Accessibility,
    Sliders,
    Sparkles,
    Route,
    Install,
    // Space icons
    Folder,
    Briefcase,
    Book,
    Home,
    Code,
    Compass,
    Star,
    Globe,
    Layers,
    Terminal,
    Heart,
    Music,
}

impl Icon {
    pub fn from_space_key(key: &str) -> Self {
        match key {
            "briefcase" => Self::Briefcase,
            "book" => Self::Book,
            "home" => Self::Home,
            "code" => Self::Code,
            "compass" => Self::Compass,
            "star" => Self::Star,
            "globe" => Self::Globe,
            "layers" => Self::Layers,
            "terminal" => Self::Terminal,
            "heart" => Self::Heart,
            "music" => Self::Music,
            _ => Self::Folder,
        }
    }

    /// Official Windows 11 `Segoe Fluent Icons` (compatible with `Segoe MDL2 Assets`) codepoint.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Back => "\u{E72B}",
            Self::Forward => "\u{E72A}",
            Self::Reload => "\u{E72C}",
            Self::Sidebar => "\u{E90C}",       // DockLeft
            Self::Search => "\u{E721}",        // Search
            Self::Plus => "\u{E710}",          // Add
            Self::Close => "\u{E711}",         // Cancel
            Self::More => "\u{E712}",          // More (•••)
            Self::Lock => "\u{E72E}",          // Lock
            Self::Shield => "\u{EA18}",        // DefenderApp / Shield
            Self::Reader => "\u{E736}",        // ReadingMode
            Self::Share => "\u{E72D}",         // Share
            Self::Archive => "\u{E7B8}",       // Package / Archive
            Self::Download => "\u{E896}",      // Download
            Self::Split => "\u{E90D}",         // DockRight / Split view
            Self::Settings => "\u{E713}",      // Settings
            Self::Sleep => "\u{E708}",         // QuietHours / Moon
            Self::Sun => "\u{E706}",           // Brightness / Sun
            Self::ResetPin => "\u{E777}",      // Rotate / Reset
            Self::Profile => "\u{E77B}",       // Contact
            Self::ChevronRight => "\u{E76C}",  // ChevronRight
            Self::ChevronUp => "\u{E70E}",     // ChevronUp
            Self::ChevronDown => "\u{E70D}",   // ChevronDown
            Self::WinMin => "\u{E921}",        // ChromeMinimize
            Self::WinMax => "\u{E922}",        // ChromeMaximize
            Self::WinClose => "\u{E8BB}",      // ChromeClose
            Self::Bookmark => "\u{E734}",      // FavoriteStar
            Self::BookmarkFilled => "\u{E735}",// FavoriteStarFill
            Self::History | Self::Clock => "\u{E81C}", // History
            Self::Pin => "\u{E718}",           // Pin
            Self::Copy => "\u{E8C8}",          // Copy
            Self::Trash => "\u{E74D}",         // Delete
            Self::Edit => "\u{E70F}",          // Edit
            Self::Check => "\u{E73E}",         // CheckMark
            Self::Fullscreen => "\u{E740}",    // FullScreen
            Self::Palette => "\u{E790}",       // Color
            Self::Keyboard => "\u{E765}",      // KeyboardClassic
            Self::Accessibility => "\u{E776}", // EaseOfAccess
            Self::Sliders => "\u{E9E9}",       // Equalizer / Sliders
            Self::Sparkles => "\u{E945}",      // LightningBolt / Boost
            Self::Route => "\u{E71B}",         // Link / Routing
            Self::Install => "\u{E896}",       // Download / Install
            Self::Folder => "\u{E8B7}",        // Folder
            Self::Briefcase => "\u{E821}",     // Work
            Self::Book => "\u{E82D}",          // Book
            Self::Home => "\u{E80F}",          // Home
            Self::Code => "\u{E943}",          // Code
            Self::Compass => "\u{E81D}",       // ExploreContent
            Self::Star => "\u{E734}",          // Star
            Self::Globe => "\u{E774}",         // Globe
            Self::Layers => "\u{E81E}",        // MapLayers
            Self::Terminal => "\u{E756}",      // CommandPrompt
            Self::Heart => "\u{EB51}",         // Heart
            Self::Music => "\u{EC4F}",         // MusicInfo
        }
    }
}

/// Renders a crisp, native Windows 11 `Segoe Fluent Icons` glyph centered cleanly in a square box.
pub fn icon_in_pack(
    kind: Icon,
    size_px: f32,
    color_hex: u32,
    _pack_id: &str,
) -> impl IntoElement {
    let box_sz = px(size_px);
    let glyph_sz = match kind {
        Icon::WinMin | Icon::WinMax | Icon::WinClose => size_px * 0.85,
        _ => size_px * 0.92,
    };

    div()
        .w(box_sz)
        .h(box_sz)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .font_family("Segoe Fluent Icons")
        .text_size(px(glyph_sz))
        .line_height(px(size_px))
        .text_color(rgba(color_hex))
        .child(kind.glyph())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_map_to_private_use_fluent_glyphs() {
        let sample = [
            Icon::Back,
            Icon::Forward,
            Icon::Reload,
            Icon::Sidebar,
            Icon::Search,
            Icon::Plus,
            Icon::Close,
            Icon::More,
            Icon::Shield,
            Icon::Settings,
            Icon::WinMin,
            Icon::WinMax,
            Icon::WinClose,
            Icon::Route,
            Icon::Sparkles,
            Icon::Install,
        ];
        for ic in sample {
            let ch = ic.glyph().chars().next().expect("non-empty glyph");
            assert!(
                ('\u{E000}'..='\u{F8FF}').contains(&ch),
                "{ic:?} glyph {ch:?} is not in PUA"
            );
        }
    }
}
