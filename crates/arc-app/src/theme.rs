use gpui_kit::{Hsla, rgba};

/// Returns `hex_rgba` with overridden alpha (`0.0..=1.0`).
pub fn with_alpha(hex_rgba: u32, alpha: f32) -> Hsla {
    let mut hsla: Hsla = rgba(hex_rgba).into();
    hsla.a = alpha.clamp(0.0, 1.0);
    hsla
}
