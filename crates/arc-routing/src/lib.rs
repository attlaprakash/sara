use arc_core::SpaceId;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchType {
    /// Matches exact host or any subdomain (e.g. `github.com` matches `docs.github.com`).
    Domain,
    /// Matches wildcard glob patterns against the full URL (e.g. `https://*.atlassian.net/*`).
    Glob,
    /// Matches case-insensitive substring anywhere in the URL.
    Contains,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteTarget {
    Space(SpaceId),
    LittleArc,
    Incognito,
    Peek,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingRule {
    pub id: Uuid,
    pub name: String,
    pub priority: i32,
    pub enabled: bool,
    pub match_type: MatchType,
    pub pattern: String,
    /// Optional filter matching external app name (e.g. `slack`, `discord`, `code`).
    pub source_app: Option<String>,
    pub target: RouteTarget,
}

impl RoutingRule {
    pub fn domain(name: impl Into<String>, pattern: impl Into<String>, target: RouteTarget, priority: i32) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            priority,
            enabled: true,
            match_type: MatchType::Domain,
            pattern: pattern.into(),
            source_app: None,
            target,
        }
    }

    pub fn glob(name: impl Into<String>, pattern: impl Into<String>, target: RouteTarget, priority: i32) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            priority,
            enabled: true,
            match_type: MatchType::Glob,
            pattern: pattern.into(),
            source_app: None,
            target,
        }
    }

    pub fn matches(&self, raw_url: &str, source_app: Option<&str>) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(expected_app) = &self.source_app {
            let actual = source_app.unwrap_or("").to_ascii_lowercase();
            if !actual.contains(&expected_app.to_ascii_lowercase()) {
                return false;
            }
        }
        match self.match_type {
            MatchType::Domain => match_domain(&self.pattern, raw_url),
            MatchType::Glob => match_glob(&self.pattern.to_ascii_lowercase(), &raw_url.to_ascii_lowercase()),
            MatchType::Contains => raw_url
                .to_ascii_lowercase()
                .contains(&self.pattern.to_ascii_lowercase()),
        }
    }
}

/// Air Traffic Control engine shared by Windows Little Arc & Android default-browser intents.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AirTrafficControl {
    pub rules: Vec<RoutingRule>,
    pub default_external_target: Option<RouteTarget>,
}

impl AirTrafficControl {
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            default_external_target: Some(RouteTarget::LittleArc),
        }
    }

    pub fn add_rule(&mut self, rule: RoutingRule) {
        self.rules.push(rule);
        self.rules.sort_by_key(|r| r.priority);
    }

    pub fn remove_rule(&mut self, rule_id: Uuid) {
        self.rules.retain(|r| r.id != rule_id);
    }

    pub fn route(&self, raw_url: &str, source_app: Option<&str>, is_external: bool) -> Option<RouteTarget> {
        for rule in &self.rules {
            if rule.matches(raw_url, source_app) {
                return Some(rule.target.clone());
            }
        }
        if is_external {
            return self.default_external_target.clone();
        }
        None
    }
}

fn match_domain(pattern: &str, raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_lc = host.trim_start_matches("www.").to_ascii_lowercase();
    let pat_lc = pattern
        .trim()
        .trim_start_matches("www.")
        .trim_start_matches("*.")
        .to_ascii_lowercase();
    host_lc == pat_lc || host_lc.ends_with(&format!(".{pat_lc}"))
}

/// Simple O(n*m) wildcard glob matcher supporting `*` and `?`.
fn match_glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_ti = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_ti = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_ti += 1;
            ti = match_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_domain_and_subdomains() {
        let work_id = SpaceId::new();
        let mut atc = AirTrafficControl::new();
        atc.add_rule(RoutingRule::domain(
            "GitHub Work",
            "github.com",
            RouteTarget::Space(work_id),
            10,
        ));
        assert_eq!(
            atc.route("https://docs.github.com/en/actions", None, true),
            Some(RouteTarget::Space(work_id))
        );
        assert_eq!(
            atc.route("https://evilgithub.com/", None, true),
            Some(RouteTarget::LittleArc)
        );
    }

    #[test]
    fn respects_priority_and_glob() {
        let work = SpaceId::new();
        let personal = SpaceId::new();
        let mut atc = AirTrafficControl::new();
        atc.add_rule(RoutingRule::domain("Fallback", "atlassian.net", RouteTarget::Space(personal), 50));
        atc.add_rule(RoutingRule::glob("Company Jira", "https://acme.atlassian.net/*", RouteTarget::Space(work), 10));
        assert_eq!(
            atc.route("https://acme.atlassian.net/browse/ARC-1", None, true),
            Some(RouteTarget::Space(work))
        );
    }
}
