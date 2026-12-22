use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ThemeOverride {
    /// CSS filter adjustments.
    pub brightness: Option<f32>,
    pub contrast: Option<f32>,
    pub saturate: Option<f32>,
    pub hue_rotate_deg: Option<f32>,
    pub invert: bool,
    /// Optional page background tint (`#RRGGBB`).
    pub bg_tint: Option<String>,
    /// Optional foreground text tint (`#RRGGBB`).
    pub fg_tint: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FontOverride {
    pub family: Option<String>,
    pub scale: Option<f32>,
}

/// An Arc Boost: per-origin visual theme, font, zapped DOM selectors, and custom CSS/JS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Boost {
    pub id: Uuid,
    pub name: String,
    /// Origin hostname pattern (e.g. `youtube.com`, `news.ycombinator.com`).
    pub origin_pattern: String,
    pub enabled: bool,
    pub theme: ThemeOverride,
    pub font: FontOverride,
    pub zapped_selectors: Vec<String>,
    pub custom_css: String,
    pub custom_js: String,
}

impl Boost {
    pub fn new(name: impl Into<String>, origin_pattern: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            origin_pattern: origin_pattern.into(),
            enabled: true,
            theme: ThemeOverride::default(),
            font: FontOverride::default(),
            zapped_selectors: Vec::new(),
            custom_css: String::new(),
            custom_js: String::new(),
        }
    }

    pub fn matches_url(&self, raw_url: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let Ok(url) = Url::parse(raw_url) else {
            return false;
        };
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.trim_start_matches("www.").to_ascii_lowercase();
        let pat = self.origin_pattern.trim_start_matches("www.").to_ascii_lowercase();
        host == pat || host.ends_with(&format!(".{pat}"))
    }

    /// Generates combined CSS covering color transforms, fonts, zapped elements, and custom CSS.
    pub fn compile_css(&self) -> String {
        let mut css = String::new();

        let mut filters = Vec::new();
        if let Some(b) = self.theme.brightness {
            filters.push(format!("brightness({b:.2})"));
        }
        if let Some(c) = self.theme.contrast {
            filters.push(format!("contrast({c:.2})"));
        }
        if let Some(s) = self.theme.saturate {
            filters.push(format!("saturate({s:.2})"));
        }
        if let Some(h) = self.theme.hue_rotate_deg {
            filters.push(format!("hue-rotate({h:.0}deg)"));
        }
        if self.theme.invert {
            filters.push("invert(1) hue-rotate(180deg)".to_string());
        }
        if !filters.is_empty() {
            css.push_str(&format!("html {{ filter: {} !important; }}\n", filters.join(" ")));
            if self.theme.invert {
                css.push_str("img, video, picture, canvas { filter: invert(1) hue-rotate(180deg) !important; }\n");
            }
        }

        if let Some(bg) = &self.theme.bg_tint {
            css.push_str(&format!("html, body {{ background-color: {bg} !important; }}\n"));
        }
        if let Some(fg) = &self.theme.fg_tint {
            css.push_str(&format!("body {{ color: {fg} !important; }}\n"));
        }

        if let Some(family) = &self.font.family {
            if !family.trim().is_empty() {
                css.push_str(&format!(
                    "body, p, span, a, li, div, h1, h2, h3, h4 {{ font-family: {family}, sans-serif !important; }}\n"
                ));
            }
        }
        if let Some(scale) = self.font.scale {
            if (scale - 1.0).abs() > 0.01 {
                css.push_str(&format!("html {{ font-size: {:.1}% !important; }}\n", scale * 100.0));
            }
        }

        if !self.zapped_selectors.is_empty() {
            css.push_str(&format!(
                "{} {{ display: none !important; visibility: hidden !important; }}\n",
                self.zapped_selectors.join(", ")
            ));
        }

        if !self.custom_css.trim().is_empty() {
            css.push_str(&self.custom_css);
            css.push('\n');
        }

        css
    }

    /// Generates an idempotent host-injected JS snippet applying CSS + custom JS.
    pub fn compile_injection_js(&self) -> String {
        let css = self.compile_css();
        let style_id = format!("arc-boost-{}", self.id);
        let css_lit = serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".into());
        let id_lit = serde_json::to_string(&style_id).unwrap_or_else(|_| "\"arc-boost\"".into());

        let mut js = format!(
            r#"(() => {{
  const id = {id_lit};
  const css = {css_lit};
  if (!css) return;
  const apply = () => {{
    let el = document.getElementById(id);
    if (!el) {{
      el = document.createElement('style');
      el.id = id;
      (document.head || document.documentElement).appendChild(el);
    }}
    el.textContent = css;
  }};
  if (document.documentElement) apply();
  else document.addEventListener('DOMContentLoaded', apply, {{ once: true }});
}})();"#
        );

        if !self.custom_js.trim().is_empty() {
            js.push_str("\ntry {\n");
            js.push_str(&self.custom_js);
            js.push_str("\n} catch (e) { console.warn('[arc-boost]', e); }\n");
        }
        js
    }
}

/// Interactive DOM element zapper script injected when the user toggles "Zap" mode.
pub const ELEMENT_ZAPPER_JS: &str = r#"
(() => {
  if (window.__arcZapperActive) return;
  window.__arcZapperActive = true;
  const overlay = document.createElement('div');
  overlay.style.cssText = 'position:fixed;pointer-events:none;z-index:2147483647;border:2px solid #2563EB;background:rgba(37,99,235,0.16);border-radius:4px;transition:all 60ms ease;';
  document.documentElement.appendChild(overlay);
  let current = null;
  const selectorFor = (el) => {
    if (el.id) return '#' + CSS.escape(el.id);
    if (el.classList && el.classList.length > 0) {
      return el.tagName.toLowerCase() + '.' + Array.from(el.classList).slice(0, 2).map(c => CSS.escape(c)).join('.');
    }
    return el.tagName.toLowerCase();
  };
  const onMove = (e) => {
    const el = document.elementFromPoint(e.clientX, e.clientY);
    if (!el || el === overlay || el === document.body || el === document.documentElement) return;
    current = el;
    const r = el.getBoundingClientRect();
    overlay.style.left = r.left + 'px';
    overlay.style.top = r.top + 'px';
    overlay.style.width = r.width + 'px';
    overlay.style.height = r.height + 'px';
  };
  const cleanup = () => {
    window.__arcZapperActive = false;
    overlay.remove();
    window.removeEventListener('mousemove', onMove, true);
    window.removeEventListener('click', onClick, true);
    window.removeEventListener('keydown', onKey, true);
  };
  const onClick = (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (current) {
      const sel = selectorFor(current);
      current.style.setProperty('display', 'none', 'important');
      if (window.ipc && window.ipc.postMessage) {
        window.ipc.postMessage(JSON.stringify({ type: 'zap_selector', selector: sel, url: location.href }));
      }
    }
    cleanup();
  };
  const onKey = (e) => { if (e.key === 'Escape') cleanup(); };
  window.addEventListener('mousemove', onMove, true);
  window.addEventListener('click', onClick, true);
  window.addEventListener('keydown', onKey, true);
})();
"#;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BoostStore {
    pub boosts: Vec<Boost>,
}

impl BoostStore {
    pub fn matching(&self, url: &str) -> Vec<&Boost> {
        self.boosts.iter().filter(|b| b.matches_url(url)).collect()
    }

    pub fn add_zapped_selector(&mut self, origin_host: &str, selector: String) {
        if let Some(boost) = self.boosts.iter_mut().find(|b| b.origin_pattern == origin_host) {
            if !boost.zapped_selectors.contains(&selector) {
                boost.zapped_selectors.push(selector);
            }
        } else {
            let mut b = Boost::new(format!("{origin_host} Boost"), origin_host);
            b.zapped_selectors.push(selector);
            self.boosts.push(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_invert_and_zapped_css() {
        let mut boost = Boost::new("Night HN", "news.ycombinator.com");
        boost.theme.invert = true;
        boost.zapped_selectors.push(".pagetop".into());
        let css = boost.compile_css();
        assert!(css.contains("invert(1)"));
        assert!(css.contains(".pagetop"));
        assert!(boost.matches_url("https://news.ycombinator.com/newest"));
    }
}
