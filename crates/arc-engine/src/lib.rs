pub mod profiles;
#[cfg(target_os = "windows")]
pub mod windows_webview2;

use std::collections::HashSet;
use std::sync::Arc;

use arc_adblock::ArcAdblocker;
use arc_core::TabId;
use parking_lot::RwLock;

/// Events emitted asynchronously from an engine tab back to the GPUI/core layer.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    UrlChanged { tab_id: TabId, url: String },
    TitleChanged { tab_id: TabId, title: String },
    FaviconChanged { tab_id: TabId, data_url: String },
    LoadStarted { tab_id: TabId, url: String },
    LoadFinished { tab_id: TabId, url: String },
    RequestBlocked { tab_id: TabId },
    OpenInNewTab { url: String },
    ScrollChanged { tab_id: TabId, scroll_y: f32, delta_y: f32 },
    ShortcutPressed { chord: String },
    DownloadStarted { url: String, file_name: String, path: String },
    DownloadFinished { url: String, success: bool },
}

/// Lightweight `requestAnimationFrame`-throttled scroll detector + safe website favicon extractor.
/// Keeps real site favicons strictly separate from browser UI icon packs.
pub const SCROLL_MONITOR_JS: &str = r#"
(() => {
  if (window.__saraScrollHooked) return;
  window.__saraScrollHooked = true;
  let lastY = window.scrollY || 0;
  let ticking = false;
  const post = (obj) => {
    try {
      if (window.ipc && window.ipc.postMessage) {
        window.ipc.postMessage(JSON.stringify(obj));
      }
    } catch (_) {}
  };
  window.addEventListener('scroll', () => {
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(() => {
      const y = window.scrollY || document.documentElement.scrollTop || 0;
      const dy = y - lastY;
      if (Math.abs(dy) > 4 || y <= 24) {
        lastY = y;
        post({ type: 'scroll', y, dy });
      }
      ticking = false;
    });
  }, { passive: true });

  const emitFavicon = () => {
    const link = document.querySelector('link[rel*="icon"]') || document.querySelector('link[rel="apple-touch-icon"]');
    const href = (link && link.href) || (location.origin + '/favicon.ico');
    if (!href || !href.startsWith('http')) return;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      try {
        const c = document.createElement('canvas');
        c.width = 32;
        c.height = 32;
        const ctx = c.getContext('2d');
        ctx.drawImage(img, 0, 0, 32, 32);
        const dataUrl = c.toDataURL('image/png');
        if (dataUrl && dataUrl.length < 24000) {
          post({ type: 'favicon', data_url: dataUrl });
        }
      } catch (_) {}
    };
    img.src = href;
  };
  if (document.readyState === 'complete') setTimeout(emitFavicon, 250);
  else window.addEventListener('load', () => setTimeout(emitFavicon, 250), { once: true });
})();
"#;

/// Shared navigation state attached to each live WebView instance.
#[derive(Clone)]
pub struct LiveTabContext {
    pub tab_id: TabId,
    pub current_url: Arc<RwLock<String>>,
}

impl LiveTabContext {
    pub fn new(tab_id: TabId, initial_url: String) -> Self {
        Self {
            tab_id,
            current_url: Arc::new(RwLock::new(initial_url)),
        }
    }
}

/// Attaches native adblock network interception & cosmetic filtering to a newly built `wry::WebView`.
pub fn attach_adblock_hooks(
    webview: &wry::WebView,
    adblocker: ArcAdblocker,
    tab_ctx: LiveTabContext,
    on_blocked: Arc<dyn Fn(TabId) + Send + Sync>,
) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    {
        windows_webview2::attach_webview2_adblocker(webview, adblocker, tab_ctx, on_blocked)?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (webview, adblocker, tab_ctx, on_blocked);
    }
    Ok(())
}

/// Attaches native accelerator-key forwarding so browser shortcuts work even when
/// focus is inside a live webpage (WebView2 child HWND).
pub fn attach_shortcut_hooks(
    webview: &wry::WebView,
    registered_chords: Arc<RwLock<HashSet<String>>>,
    on_shortcut: Arc<dyn Fn(String) + Send + Sync>,
) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    {
        windows_webview2::attach_webview2_shortcuts(webview, registered_chords, on_shortcut)?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (webview, registered_chords, on_shortcut);
    }
    Ok(())
}

/// Injects cosmetic CSS hiding & scriptlets into the current document after URL changes.
pub fn inject_cosmetics_for_url(
    webview: &wry::WebView,
    adblocker: &ArcAdblocker,
    url: &str,
) {
    if let Some(js) = adblocker.cosmetic_bootstrap_js(url) {
        let _ = webview.evaluate_script(&js);
    }
}
