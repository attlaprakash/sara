use url::Url;

/// Resolves user omnibox input into a full URL, `sara://` page, or search engine query.
pub fn normalize_or_search_url(raw: &str, search_template: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "sara://newtab".to_string();
    }

    if trimmed.starts_with("sara://") {
        return trimmed.to_string();
    }

    if let Ok(parsed) = Url::parse(trimmed) {
        if matches!(parsed.scheme(), "http" | "https" | "about" | "file" | "sara") {
            return parsed.to_string();
        }
    }

    let looks_like_localhost = trimmed == "localhost"
        || trimmed.starts_with("localhost:")
        || trimmed.starts_with("localhost/")
        || trimmed.starts_with("127.0.0.1");

    if looks_like_localhost {
        return format!("http://{trimmed}");
    }

    if !trimmed.contains(' ') && trimmed.contains('.') {
        let candidate = format!("https://{trimmed}");
        if Url::parse(&candidate).is_ok() {
            return candidate;
        }
    }

    let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
    search_template.replace("{query}", &encoded)
}

/// Extracts a concise host display label for Sara's quiet URL pill.
pub fn display_host(raw_url: &str) -> String {
    if raw_url.starts_with("sara://") {
        return raw_url.to_string();
    }
    match Url::parse(raw_url) {
        Ok(u) => {
            if let Some(host) = u.host_str() {
                host.strip_prefix("www.").unwrap_or(host).to_string()
            } else {
                raw_url.to_string()
            }
        }
        Err(_) => raw_url.to_string(),
    }
}

/// Strips common tracking query parameters (`utm_*`, `fbclid`, `gclid`, etc.) for Clean Copy URL.
pub fn strip_tracking_params(raw_url: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw_url) else {
        return raw_url.to_string();
    };
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let kl = k.to_ascii_lowercase();
            !kl.starts_with("utm_")
                && !matches!(
                    kl.as_str(),
                    "fbclid" | "gclid" | "dclid" | "msclkid" | "mc_cid" | "mc_eid" | "igsh"
                        | "ref_src" | "si"
                )
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        parsed.query_pairs_mut().clear().extend_pairs(kept);
    }
    parsed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOGLE: &str = "https://www.google.com/search?q={query}";

    #[test]
    fn preserves_explicit_https_url() {
        assert_eq!(
            normalize_or_search_url("https://github.com/zed-industries/zed", GOOGLE),
            "https://github.com/zed-industries/zed"
        );
    }

    #[test]
    fn preserves_sara_internal_url() {
        assert_eq!(
            normalize_or_search_url("sara://settings", GOOGLE),
            "sara://settings"
        );
    }

    #[test]
    fn upgrades_bare_domain_to_https() {
        assert_eq!(
            normalize_or_search_url("youtube.com", GOOGLE),
            "https://youtube.com"
        );
    }

    #[test]
    fn keeps_localhost_on_http() {
        assert_eq!(
            normalize_or_search_url("localhost:3000/app", GOOGLE),
            "http://localhost:3000/app"
        );
    }

    #[test]
    fn converts_phrases_to_search_query() {
        assert_eq!(
            normalize_or_search_url("rust gpui webview2", GOOGLE),
            "https://www.google.com/search?q=rust+gpui+webview2"
        );
    }

    #[test]
    fn strips_www_for_compact_pill() {
        assert_eq!(
            display_host("https://www.youtube.com/watch?v=1"),
            "youtube.com"
        );
    }

    #[test]
    fn strips_tracking_query_params() {
        let dirty = "https://example.com/post?id=42&utm_source=x&utm_medium=social&fbclid=abc";
        assert_eq!(strip_tracking_params(dirty), "https://example.com/post?id=42");
    }
}
