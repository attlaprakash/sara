use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use adblock::engine::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use arc_core::TabId;
use parking_lot::RwLock;
use url::Url;

/// Built-in starter uBlock-Origin-compatible ruleset (network + cosmetic + scriptlets).
/// Users can also load full EasyList / EasyPrivacy / uBO filter lists from disk.
const DEFAULT_UBO_FILTERS: &str = r#"
! === Arc-RS Built-in uBlock-Compatible Starter Filters ===
! Major ad networks & tracking SDKs
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||googletagmanager.com^
||google-analytics.com^
||analytics.google.com^
||adservice.google.com^
||pagead2.googlesyndication.com^
||connect.facebook.net/en_US/fbevents.js$script
||pixel.facebook.com^
||ads-twitter.com^
||analytics.twitter.com^
||static.ads-twitter.com^
||ads.linkedin.com^
||snap.licdn.com^
||bat.bing.com^
||adnxs.com^
||criteo.com^
||criteo.net^
||outbrain.com^
||taboola.com^
||pubmatic.com^
||rubiconproject.com^
||openx.net^
||casalemedia.com^
||scorecardresearch.com^
||quantserve.com^
||hotjar.com^
||mixpanel.com^
||segment.io^
||segment.com^
||amplitude.com^
||sentry-cdn.com^
||bugsnag.com^
||newrelic.com^
||nr-data.net^
||amazon-adsystem.com^
||media.net^
||moatads.com^
||chartbeat.com^
||optimizely.com^
||tiktok.com/i18n/pixel^
||youtube.com/api/stats/ads^
||youtube.com/pagead/^
||youtube.com/ptracking^
||googlevideo.com/initplayback?*oad^
! Generic ad/tracker path patterns
/adserver/*$script,subdocument,xmlhttprequest
/pagead/*$script,subdocument,image
*/ads/banner*$image,subdocument
! Common cosmetic ad & annoyance hiding rules
##.adsbygoogle
##ins.adsbygoogle
##[id^="google_ads_iframe_"]
##[id^="div-gpt-ad"]
##.ad-banner
##.ad-container
##.sponsored-post
##[data-ad-slot]
##[aria-label="Advertisement"]
youtube.com###player-ads
youtube.com##ytd-ad-slot-renderer
youtube.com##ytd-banner-promo-renderer
youtube.com###masthead-ad
"#;

#[derive(Debug, Clone)]
pub struct BlockedEvent {
    pub url: String,
    pub host: String,
    pub resource_type: String,
    pub rule: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BlockDecision {
    pub blocked: bool,
    pub matched_rule: Option<String>,
    pub redirect_mime: Option<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct CosmeticInjection {
    pub hide_selectors: Vec<String>,
    pub injected_script: String,
    pub generichide: bool,
}

struct AdblockInner {
    engine: Engine,
    global_enabled: bool,
    disabled_hosts: HashSet<String>,
    total_blocked: u64,
    per_tab_blocked: HashMap<TabId, u64>,
    recent_blocked: VecDeque<BlockedEvent>,
    active_rule_count: usize,
}

/// Thread-safe uBlock-compatible ad & tracker blocker shared across WebView2 hooks and GPUI UI.
#[derive(Clone)]
pub struct ArcAdblocker {
    inner: Arc<RwLock<AdblockInner>>,
}

impl Default for ArcAdblocker {
    fn default() -> Self {
        Self::new()
    }
}

impl ArcAdblocker {
    pub fn new() -> Self {
        let mut filter_set = FilterSet::new(true);
        filter_set.add_filter_list(DEFAULT_UBO_FILTERS.to_string(), ParseOptions::default());
        let rule_count = DEFAULT_UBO_FILTERS
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('!') && !t.starts_with('[')
            })
            .count();

        let engine = Engine::new_with_filter_set(filter_set);
        Self {
            inner: Arc::new(RwLock::new(AdblockInner {
                engine,
                global_enabled: true,
                disabled_hosts: HashSet::new(),
                total_blocked: 0,
                per_tab_blocked: HashMap::new(),
                recent_blocked: VecDeque::with_capacity(200),
                active_rule_count: rule_count,
            })),
        }
    }

    /// Loads additional uBlock Origin / EasyList filter lists into the engine at runtime.
    pub fn reload_with_lists(&self, lists: &[&str]) {
        let mut filter_set = FilterSet::new(true);
        filter_set.add_filter_list(DEFAULT_UBO_FILTERS.to_string(), ParseOptions::default());
        let mut count = DEFAULT_UBO_FILTERS
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('!') && !t.starts_with('[')
            })
            .count();

        for list in lists {
            filter_set.add_filter_list((*list).to_string(), ParseOptions::default());
            count += list
                .lines()
                .filter(|l| {
                    let t = l.trim();
                    !t.is_empty() && !t.starts_with('!') && !t.starts_with('[')
                })
                .count();
        }

        let engine = Engine::new_with_filter_set(filter_set);
        let mut guard = self.inner.write();
        guard.engine = engine;
        guard.active_rule_count = count;
    }

    pub fn is_shield_enabled_for_url(&self, page_url: &str) -> bool {
        let guard = self.inner.read();
        if !guard.global_enabled {
            return false;
        }
        if let Some(host) = extract_host(page_url) {
            !guard.disabled_hosts.contains(&host)
        } else {
            true
        }
    }

    pub fn toggle_site_shield(&self, page_url: &str) -> bool {
        let Some(host) = extract_host(page_url) else {
            return true;
        };
        let mut guard = self.inner.write();
        if guard.disabled_hosts.contains(&host) {
            guard.disabled_hosts.remove(&host);
            true
        } else {
            guard.disabled_hosts.insert(host);
            false
        }
    }

    pub fn toggle_global(&self) -> bool {
        let mut guard = self.inner.write();
        guard.global_enabled = !guard.global_enabled;
        guard.global_enabled
    }

    pub fn is_global_enabled(&self) -> bool {
        self.inner.read().global_enabled
    }

    pub fn total_blocked(&self) -> u64 {
        self.inner.read().total_blocked
    }

    pub fn tab_blocked(&self, tab_id: TabId) -> u64 {
        self.inner
            .read()
            .per_tab_blocked
            .get(&tab_id)
            .copied()
            .unwrap_or(0)
    }

    pub fn active_rule_count(&self) -> usize {
        self.inner.read().active_rule_count
    }

    pub fn recent_blocked(&self, limit: usize) -> Vec<BlockedEvent> {
        self.inner
            .read()
            .recent_blocked
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }

    /// Evaluates a network request against uBO/EasyList rules and records telemetry if blocked.
    pub fn check_request(
        &self,
        url: &str,
        source_url: &str,
        resource_type: &str,
        tab_id: Option<TabId>,
    ) -> BlockDecision {
        // Never block top-level document navigation outright in Phase 0 unless explicitly desired,
        // and never block internal/data schemes.
        if resource_type == "document"
            || url.starts_with("data:")
            || url.starts_with("blob:")
            || url.starts_with("about:")
        {
            return BlockDecision {
                blocked: false,
                matched_rule: None,
                redirect_mime: None,
            };
        }

        let effective_source = if source_url.is_empty() { url } else { source_url };
        if !self.is_shield_enabled_for_url(effective_source) {
            return BlockDecision {
                blocked: false,
                matched_rule: None,
                redirect_mime: None,
            };
        }

        let Ok(req) = Request::new(url, effective_source, resource_type, "GET") else {
            return BlockDecision {
                blocked: false,
                matched_rule: None,
                redirect_mime: None,
            };
        };

        let mut guard = self.inner.write();
        let result = guard.engine.check_network_request(&req);
        if result.should_block() {
            guard.total_blocked += 1;
            if let Some(id) = tab_id {
                *guard.per_tab_blocked.entry(id).or_insert(0) += 1;
            }
            if guard.recent_blocked.len() >= 200 {
                guard.recent_blocked.pop_front();
            }
            let host = extract_host(url).unwrap_or_else(|| url.to_string());
            let matched_rule = result.filter.as_ref().and_then(|f| f.raw_line.clone());
            guard.recent_blocked.push_back(BlockedEvent {
                url: url.to_string(),
                host,
                resource_type: resource_type.to_string(),
                rule: matched_rule.clone(),
            });

            let mime = match resource_type {
                "script" => Some("application/javascript"),
                "stylesheet" => Some("text/css"),
                "image" => Some("image/gif"),
                "sub_frame" => Some("text/html"),
                _ => Some("text/plain"),
            };

            return BlockDecision {
                blocked: true,
                matched_rule,
                redirect_mime: mime,
            };
        }

        BlockDecision {
            blocked: false,
            matched_rule: None,
            redirect_mime: None,
        }
    }

    /// Computes initial cosmetic CSS selectors and scriptlets for a page URL.
    pub fn cosmetic_for_url(&self, page_url: &str) -> CosmeticInjection {
        if !self.is_shield_enabled_for_url(page_url) {
            return CosmeticInjection::default();
        }
        let guard = self.inner.read();
        let res = guard.engine.url_cosmetic_resources(page_url);
        CosmeticInjection {
            hide_selectors: res.hide_selectors.into_iter().collect(),
            injected_script: res.injected_script,
            generichide: res.generichide,
        }
    }

    /// Builds a self-contained JS snippet that injects cosmetic CSS hiding rules at document start.
    pub fn cosmetic_bootstrap_js(&self, page_url: &str) -> Option<String> {
        let cosmetics = self.cosmetic_for_url(page_url);
        if cosmetics.hide_selectors.is_empty() && cosmetics.injected_script.is_empty() {
            return None;
        }

        let mut js = String::new();
        if !cosmetics.hide_selectors.is_empty() {
            let css_rule = format!(
                "{} {{ display: none !important; visibility: hidden !important; }}",
                cosmetics.hide_selectors.join(", ")
            );
            let escaped = serde_json::to_string(&css_rule).unwrap_or_else(|_| "\"\"".into());
            js.push_str(&format!(
                r#"
(() => {{
  const css = {escaped};
  const apply = () => {{
    if (document.getElementById('arc-adblock-cosmetic')) return;
    const style = document.createElement('style');
    style.id = 'arc-adblock-cosmetic';
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }};
  if (document.documentElement) apply();
  else document.addEventListener('DOMContentLoaded', apply, {{ once: true }});
}})();
"#
            ));
        }

        if !cosmetics.injected_script.is_empty() {
            js.push('\n');
            js.push_str(&cosmetics.injected_script);
        }

        Some(js)
    }
}

fn extract_host(raw_url: &str) -> Option<String> {
    Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_known_ad_script_and_tracks_count() {
        let blocker = ArcAdblocker::new();
        let tab = TabId::new();
        let decision = blocker.check_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/article",
            "script",
            Some(tab),
        );
        assert!(decision.blocked);
        assert_eq!(blocker.total_blocked(), 1);
        assert_eq!(blocker.tab_blocked(tab), 1);
    }

    #[test]
    fn site_shield_toggle_allows_requests_when_disabled() {
        let blocker = ArcAdblocker::new();
        let page = "https://example.com/news";
        assert!(!blocker.toggle_site_shield(page));
        let decision = blocker.check_request(
            "https://www.google-analytics.com/analytics.js",
            page,
            "script",
            None,
        );
        assert!(!decision.blocked);

        assert!(blocker.toggle_site_shield(page));
        let decision2 = blocker.check_request(
            "https://www.google-analytics.com/analytics.js",
            page,
            "script",
            None,
        );
        assert!(decision2.blocked);
    }

    #[test]
    fn extracts_cosmetic_selectors_for_youtube() {
        let blocker = ArcAdblocker::new();
        let cosmetics = blocker.cosmetic_for_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ");
        assert!(
            cosmetics
                .hide_selectors
                .iter()
                .any(|s| s.contains("ytd-ad-slot-renderer") || s.contains("player-ads"))
        );
    }
}
