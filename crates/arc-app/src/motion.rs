use std::time::{Duration, Instant};

/// Smooth, lightweight, zero-bounce "paper, not springs" cubic ease-out motion primitive.
/// Honors reduced-motion accessibility preferences automatically (snaps to target when enabled).
#[derive(Debug, Clone)]
pub struct AnimValue {
    current: f32,
    start: f32,
    target: f32,
    started_at: Instant,
    duration: Duration,
}

impl AnimValue {
    pub fn new(initial: f32) -> Self {
        Self {
            current: initial,
            start: initial,
            target: initial,
            started_at: Instant::now(),
            duration: Duration::from_millis(0),
        }
    }

    pub fn set_target(&mut self, target: f32, duration_ms: u64, reduced_motion: bool) {
        if (self.target - target).abs() < 0.001 {
            return;
        }
        self.start = self.current;
        self.target = target;
        if reduced_motion || duration_ms == 0 {
            self.current = target;
            self.duration = Duration::ZERO;
        } else {
            self.started_at = Instant::now();
            self.duration = Duration::from_millis(duration_ms);
        }
    }

    /// Advances animation state and returns `true` if still animating (frame needed).
    pub fn tick(&mut self) -> bool {
        if self.duration.is_zero() {
            self.current = self.target;
            return false;
        }
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let total = self.duration.as_secs_f32().max(0.001);
        let t = (elapsed / total).clamp(0.0, 1.0);
        // Smooth cubic ease-out: arrives crisply and rests (zero bounce).
        let eased = 1.0 - (1.0 - t).powi(3);
        self.current = self.start + (self.target - self.start) * eased;
        if t >= 1.0 {
            self.current = self.target;
            self.duration = Duration::ZERO;
            false
        } else {
            true
        }
    }

    pub fn get(&self) -> f32 {
        self.current
    }

    #[allow(dead_code)]
    pub fn is_animating(&self) -> bool {
        !self.duration.is_zero()
    }
}

/// Checks Windows OS client-area animation preference (`SPI_GETCLIENTAREAANIMATION`).
#[cfg(target_os = "windows")]
pub fn os_prefers_reduced_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && enabled == 0
}

#[cfg(not(target_os = "windows"))]
pub fn os_prefers_reduced_motion() -> bool {
    false
}

/// Reads Windows Light/Dark app theme preference (`AppsUseLightTheme`).
#[cfg(target_os = "windows")]
pub fn os_prefers_dark_mode() -> bool {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
    };
    use windows::core::w;
    let mut value: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY(HKEY_CURRENT_USER.0),
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && value == 0
}

#[cfg(not(target_os = "windows"))]
pub fn os_prefers_dark_mode() -> bool {
    false
}

/// Non-linear rubber-band resistance curve for Space swipe edges (DESIGN.md EC-15).
/// Returns damped displacement strictly smaller than linear `offset` once past `limit`.
#[allow(dead_code)]
pub fn rubber_band(offset: f32, limit: f32) -> f32 {
    let lim = limit.max(1.0);
    let sign = offset.signum();
    let abs = offset.abs();
    if abs <= lim {
        return offset;
    }
    let excess = abs - lim;
    let c = 0.55_f32;
    let damped = (excess * c * lim) / (excess * c + lim);
    sign * (lim + damped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rubber_band_is_nonlinear_past_limit() {
        assert!((rubber_band(20.0, 40.0) - 20.0).abs() < 0.001);
        let d1 = rubber_band(80.0, 40.0);
        let d2 = rubber_band(160.0, 40.0);
        assert!(d1 > 40.0 && d1 < 80.0);
        assert!(d2 > d1 && d2 < 80.0);
        assert!((rubber_band(-80.0, 40.0) + d1).abs() < 0.001);
    }

    #[test]
    fn reduced_motion_snaps_without_dropping_state_change() {
        let mut anim = AnimValue::new(0.0);
        anim.set_target(1.0, 200, true);
        assert!((anim.get() - 1.0).abs() < 0.001);
        assert!(!anim.is_animating());
    }
}
