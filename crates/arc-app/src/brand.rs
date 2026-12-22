use gpui_kit::{
    Bounds, IntoElement, ParentElement, PathBuilder, Pixels, Styled, canvas, div, point, px, rgb,
    rgba,
};

/// DESIGN.md §2.4 Space gradient presets rendered behind frosted sidebar & panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceGradient {
    pub name: &'static str,
    pub start: u32,
    pub end: u32,
}

pub const SPACE_GRADIENTS: &[SpaceGradient] = &[
    SpaceGradient {
        name: "Sunset",
        start: 0xFF7E5FFF,
        end: 0xFEB47BFF,
    },
    SpaceGradient {
        name: "Twilight",
        start: 0x7F5AF0FF,
        end: 0xE84393FF,
    },
    SpaceGradient {
        name: "Aurora",
        start: 0x16F2B3FF,
        end: 0x0DB4F7FF,
    },
];

/// Shared design tokens from `DESIGN.md` §2.0 (Arc Dark & Frosted-Glass Light).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct SaraPalette {
    pub is_dark: bool,
    pub window_bg: u32,
    pub sidebar_bg: u32,
    pub sidebar_border: u32,
    pub surface_quiet: u32,
    pub surface_hover: u32,
    pub tab_active: u32,
    pub paper: u32,
    pub line: u32,
    pub border_glass: u32,
    pub border_active: u32,
    pub ink: u32,
    pub ink_soft: u32,
    pub ink_muted: u32,
    pub accent: u32,
    pub turmeric: u32,
    pub turmeric_text: u32,
    pub sage: u32,
    pub select_wash: u32,
    pub close_red: u32,
    pub danger_text: u32,
}

impl SaraPalette {
    pub fn build(is_dark: bool, accent: u32, high_contrast: bool) -> Self {
        let effective_accent = if accent == 0xB87A00FF {
            0x6B7AFFFF // DESIGN.md §2.0 --color-primary
        } else {
            accent
        };

        if is_dark {
            // DESIGN.md §2.1 Arc Dark Theme
            let sidebar_border = if high_contrast { 0xFFFFFF33 } else { 0xFFFFFF14 };
            let ink_soft = if high_contrast { 0xFFFFFFD9 } else { 0xFFFFFFA6 };
            Self {
                is_dark: true,
                window_bg: 0x1A1A3EFF,       // --color-space-2
                sidebar_bg: 0x141428D9,      // rgba(20,20,40,0.85)
                sidebar_border,              // rgba(255,255,255,0.08)
                surface_quiet: 0xFFFFFF1A,   // rgba(255,255,255,0.10) --color-url-bar
                surface_hover: 0xFFFFFF14,   // rgba(255,255,255,0.08) --color-tab-hover
                tab_active: 0xFFFFFF24,      // rgba(255,255,255,0.14) --color-tab-active
                paper: 0x0F172AFF,           // --zen-night
                line: sidebar_border,
                border_glass: 0xFFFFFF66,    // rgba(255,255,255,0.40)
                border_active: 0xFFFFFF24,
                ink: 0xFFFFFFFF,             // --color-text-primary
                ink_soft,                    // rgba(255,255,255,0.65)
                ink_muted: 0xFFFFFF59,       // rgba(255,255,255,0.35)
                accent: effective_accent,
                turmeric: effective_accent,
                turmeric_text: blend_hex(effective_accent, 0xFFFFFFFF, 0.25),
                sage: 0x22C55EFF,
                select_wash: 0xFFFFFF24,     // --color-tab-active
                close_red: 0xC42B1CFF,
                danger_text: 0xF87171FF,
            }
        } else {
            // DESIGN.md §2.2 Arc Light / Frosted-Glass Theme
            let hairline = if high_contrast { 0x00000024 } else { 0x0000000F };
            let ink_soft = if high_contrast { 0x1A1A1FFF } else { 0x54545AFF };
            Self {
                is_dark: false,
                window_bg: 0xF8FAFCFF,       // --surface-page
                sidebar_bg: 0xFFFFFFB3,      // rgba(255,255,255,0.70) Glass Light
                sidebar_border: hairline,    // rgba(0,0,0,0.06) Border Hairline
                surface_quiet: 0xFFFFFF80,   // rgba(255,255,255,0.50) Glass Medium
                surface_hover: 0xFFFFFF80,   // rgba(255,255,255,0.50)
                tab_active: 0xFFFFFFD9,      // rgba(255,255,255,0.85) Glass Heavy
                paper: 0xFFFFFFFF,           // --surface-card
                line: hairline,              // rgba(0,0,0,0.06)
                border_glass: 0xFFFFFF66,    // rgba(255,255,255,0.40)
                border_active: 0x0000002E,   // rgba(0,0,0,0.18)
                ink: 0x1A1A1FFF,             // Ink Primary
                ink_soft,                    // Ink Secondary
                ink_muted: 0x8C8C93FF,       // Ink Muted
                accent: effective_accent,
                turmeric: effective_accent,
                turmeric_text: blend_hex(effective_accent, 0x000000FF, 0.16),
                sage: 0x16A34AFF,
                select_wash: blend_hex(0xFFFFFFFF, effective_accent, 0.10),
                close_red: 0xC42B1CFF,
                danger_text: 0xB91C1CFF,
            }
        }
    }

    pub fn sidebar_with_tint(self, tint_hex: u32, enabled: bool) -> u32 {
        if !enabled {
            return self.sidebar_bg;
        }
        let alpha = self.sidebar_bg & 0xFF;
        let blended = if self.is_dark {
            blend_hex(self.window_bg, tint_hex, 0.22)
        } else {
            blend_hex(0xFFFFFF00 | 0xFF, tint_hex, 0.08)
        };
        (blended & 0xFFFFFF00) | alpha
    }
}

/// Linearly blends two `0xRRGGBBAA` colors (amount `0.0..=1.0`).
pub fn blend_hex(base: u32, tint: u32, amount: f32) -> u32 {
    let t = amount.clamp(0.0, 1.0);
    let mix = |shift: u32| -> u32 {
        let a = ((base >> shift) & 0xFF) as f32;
        let b = ((tint >> shift) & 0xFF) as f32;
        (a + (b - a) * t).round().clamp(0.0, 255.0) as u32
    };
    (mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | 0xFF
}

/// Renders the **exact same Sāra app logo** used in `sara.ico`, taskbar, and shortcuts:
/// `#181B20` rounded squircle + crisp white ring + two parallel 45° accent bars.
pub fn bindu_mark(size_px: f32, _ring_hex: u32, stroke_hex: u32) -> impl IntoElement {
    let sz = px(size_px);
    let bg_r = (size_px * 0.22).max(4.0);
    div()
        .w(sz)
        .h(sz)
        .rounded(px(bg_r))
        .bg(rgba(0x181B20FF))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                |_bounds, _window, _cx| (),
                move |bounds: Bounds<Pixels>, _, window, _cx| {
                    let ox = f32::from(bounds.origin.x);
                    let oy = f32::from(bounds.origin.y);
                    let s = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
                    let cx = ox + s * 0.5;
                    let cy = oy + s * 0.5;

                    let heavier = s <= 32.0;
                    let ring_r = s * 0.29;
                    let ring_stroke = s * if heavier { 0.105 } else { 0.088 };
                    let segs = 40usize;
                    let mut ring_path = PathBuilder::stroke(px(ring_stroke));
                    for i in 0..=segs {
                        let angle = (i as f32) * std::f32::consts::TAU / (segs as f32);
                        let p = point(
                            px(cx + ring_r * angle.cos()),
                            px(cy + ring_r * angle.sin()),
                        );
                        if i == 0 {
                            ring_path.move_to(p);
                        } else {
                            ring_path.line_to(p);
                        }
                    }
                    ring_path.close();
                    if let Ok(path) = ring_path.build() {
                        window.paint_path(path, rgba(0xFFFFFFFF));
                    }

                    let bar_w = s * if heavier { 0.095 } else { 0.082 };
                    let bar_len = s * 0.29;
                    let half_gap = bar_w * 1.02;

                    let inv_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
                    let dx = inv_sqrt2;
                    let dy = -inv_sqrt2;
                    let nx = inv_sqrt2;
                    let ny = inv_sqrt2;

                    for side in [-1.0_f32, 1.0_f32] {
                        let sx = cx + nx * (half_gap * side);
                        let sy = cy + ny * (half_gap * side);
                        let hw = bar_w * 0.5;
                        let hl = bar_len * 0.5;
                        let mut fill = PathBuilder::fill();
                        fill.move_to(point(px(sx - dx * hl - nx * hw), px(sy - dy * hl - ny * hw)));
                        fill.line_to(point(px(sx + dx * hl - nx * hw), px(sy + dy * hl - ny * hw)));
                        fill.line_to(point(px(sx + dx * hl + nx * hw), px(sy + dy * hl + ny * hw)));
                        fill.line_to(point(px(sx - dx * hl + nx * hw), px(sy - dy * hl + ny * hw)));
                        fill.close();
                        if let Ok(path) = fill.build() {
                            window.paint_path(path, rgba(stroke_hex));
                        }
                    }
                },
            )
            .w(sz)
            .h(sz),
        )
}

/// Renders the lowercase `sara.` wordmark with flat Turmeric Gold square dot.
pub fn sara_wordmark(font_size_px: f32, palette: SaraPalette) -> impl IntoElement {
    let dot_sz = (font_size_px * 0.17).max(4.0);
    div()
        .flex()
        .items_end()
        .gap(px(font_size_px * 0.04))
        .child(
            div()
                .text_size(px(font_size_px))
                .line_height(px(font_size_px * 0.92))
                .text_color(rgba(palette.ink))
                .child("sara"),
        )
        .child(
            div()
                .w(px(dot_sz))
                .h(px(dot_sz))
                .mb(px(font_size_px * 0.07))
                .bg(rgba(palette.accent)),
        )
}

/// Quiet emerald signal dot for Kavacha ad & tracker blocking.
pub fn kavacha_dot(size_px: f32, palette: SaraPalette, enabled: bool) -> impl IntoElement {
    div()
        .w(px(size_px))
        .h(px(size_px))
        .rounded_full()
        .bg(if enabled {
            rgba(palette.sage)
        } else {
            rgb(0x8C95A4)
        })
        .flex_shrink_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel_luminance(hex: u32) -> f32 {
        let r = ((hex >> 24) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let b = ((hex >> 8) & 0xFF) as f32 / 255.0;
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    #[test]
    fn light_and_dark_palettes_have_calm_readable_contrast() {
        let light = SaraPalette::build(false, 0x2563EBFF, false);
        let dark = SaraPalette::build(true, 0x2563EBFF, false);

        assert!(rel_luminance(light.paper) > rel_luminance(light.window_bg));
        assert!(rel_luminance(light.ink) < 0.2);
        assert!(rel_luminance(dark.paper) < 0.2);
        assert!(rel_luminance(dark.ink) > 0.85);
        assert_eq!(dark.sidebar_bg, 0x141428D9);
        assert_eq!(dark.sidebar_border, 0xFFFFFF14);
        assert_eq!(light.sidebar_bg, 0xFFFFFFB3);
        assert_eq!(light.sidebar_border, 0x0000000F);
        assert_eq!(light.accent, 0x2563EBFF);
    }

    #[test]
    fn legacy_gold_default_upgrades_to_design_md_primary() {
        let light = SaraPalette::build(false, 0xB87A00FF, false);
        let dark = SaraPalette::build(true, 0xB87A00FF, false);
        assert_eq!(light.accent, 0x6B7AFFFF);
        assert_eq!(dark.accent, 0x6B7AFFFF);
    }

    #[test]
    fn ec17_accent_override_updates_dependent_tokens() {
        let default_p = SaraPalette::build(true, 0x6B7AFFFF, false);
        let custom_p = SaraPalette::build(true, 0x0D9488FF, false);
        assert_eq!(custom_p.accent, 0x0D9488FF);
        assert_ne!(custom_p.accent, default_p.accent);
        assert_ne!(custom_p.turmeric_text, default_p.turmeric_text);
        assert_eq!(SPACE_GRADIENTS[0].name, "Sunset");
        assert_eq!(SPACE_GRADIENTS[1].start, 0x7F5AF0FF);
        assert_eq!(SPACE_GRADIENTS[2].start, 0x16F2B3FF);
    }
}
