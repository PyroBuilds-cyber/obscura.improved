use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Origins whose robots.txt rules are kept per context; past this the oldest is
/// evicted and refetched if visited again.
const MAX_ROBOTS_ENTRIES: usize = 4096;
/// Bytes of a robots.txt body that are parsed (Google's documented limit).
const MAX_ROBOTS_BODY_BYTES: usize = 500 * 1024;
/// A shared entry older than this is a miss, so the body is refetched.
const ROBOTS_CACHE_TTL_SECS: u64 = 24 * 60 * 60;
const ROBOTS_CACHE_FILE: &str = "robots-cache.json";
const ROBOTS_CACHE_VERSION: u8 = 1;

pub struct RobotsCache {
    cache: RwLock<RobotsEntries>,
    /// Shared JSON file, when a cache directory was configured.
    store: Option<PathBuf>,
    ttl: Duration,
}

#[derive(Default)]
struct RobotsEntries {
    rules: HashMap<String, RobotsRules>,
    /// Origins in insertion order, oldest first, for eviction.
    order: VecDeque<String>,
    /// The shared file is read once; later writes merge through `flush`.
    loaded: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct RobotsRules {
    disallowed: Vec<String>,
    allowed: Vec<String>,
    /// Unix seconds when this origin's robots.txt was fetched.
    fetched_at: u64,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct RobotsCacheFile {
    #[serde(default)]
    version: u8,
    #[serde(default)]
    entries: HashMap<String, RobotsRules>,
}

impl RobotsCache {
    /// A per-process cache, backed by `OBSCURA_ROBOTS_CACHE_DIR` when set so
    /// serve/scrape workers and separate CLI invocations share one file.
    pub fn new() -> Self {
        let store = std::env::var_os("OBSCURA_ROBOTS_CACHE_DIR")
            .map(PathBuf::from)
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(|dir| dir.join(ROBOTS_CACHE_FILE));
        Self::with_store(store, Duration::from_secs(ROBOTS_CACHE_TTL_SECS))
    }

    /// Use `path` as the shared cache file.
    pub fn with_cache_file(path: impl Into<PathBuf>) -> Self {
        Self::with_store(
            Some(path.into()),
            Duration::from_secs(ROBOTS_CACHE_TTL_SECS),
        )
    }

    fn with_store(store: Option<PathBuf>, ttl: Duration) -> Self {
        RobotsCache {
            cache: RwLock::new(RobotsEntries::default()),
            store,
            ttl,
        }
    }

    pub fn parse_and_store(&self, domain: &str, body: &str, our_agent: &str) {
        let rules = parse_robots_txt(truncate_body(body), our_agent);
        let mut cache = self.cache.write().unwrap();
        self.ensure_loaded(&mut cache);
        if cache.rules.insert(domain.to_string(), rules).is_none() {
            cache.order.push_back(domain.to_string());
        }
        while cache.rules.len() > MAX_ROBOTS_ENTRIES {
            let Some(oldest) = cache.order.pop_front() else {
                break;
            };
            cache.rules.remove(&oldest);
        }
        self.flush(&mut cache);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.cache.read().unwrap().rules.len()
    }

    pub fn contains(&self, origin: &str) -> bool {
        // A stale entry is a miss, so the caller fetches robots.txt again.
        let mut cache = self.cache.write().unwrap();
        self.ensure_loaded(&mut cache);
        cache
            .rules
            .get(origin)
            .is_some_and(|rules| self.is_fresh(rules))
    }

    pub fn is_allowed(&self, domain: &str, path: &str) -> bool {
        let mut cache = self.cache.write().unwrap();
        self.ensure_loaded(&mut cache);
        let rules = match cache.rules.get(domain).filter(|rules| self.is_fresh(rules)) {
            Some(r) => r,
            None => return true,
        };

        // RFC 9309 2.2.2: the most specific (longest) match wins; Allow only
        // wins when both rules have the same length.
        let mut best: Option<(usize, bool)> = None;
        for pattern in &rules.allowed {
            if path_matches(path, pattern)
                && best.is_none_or(|(length, _)| pattern.len() >= length)
            {
                best = Some((pattern.len(), true));
            }
        }
        for pattern in &rules.disallowed {
            if path_matches(path, pattern)
                && best.is_none_or(|(length, allow)| pattern.len() > length || (pattern.len() == length && !allow))
            {
                best = Some((pattern.len(), false));
            }
        }
        best.is_none_or(|(_, allow)| allow)
    }

    fn is_fresh(&self, rules: &RobotsRules) -> bool {
        now_secs().saturating_sub(rules.fetched_at) < self.ttl.as_secs()
    }

    fn ensure_loaded(&self, cache: &mut RobotsEntries) {
        if cache.loaded {
            return;
        }
        cache.loaded = true;
        let Some(path) = self.store.as_deref() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(file) = serde_json::from_str::<RobotsCacheFile>(&text) else {
            return;
        };
        for (origin, rules) in file.entries {
            if !self.is_fresh(&rules) {
                continue;
            }
            if cache.rules.insert(origin.clone(), rules).is_none() {
                cache.order.push_back(origin);
            }
        }
    }

    /// Merge this process's entries into the shared file with an atomic
    /// rename, keeping entries another process fetched in the meantime.
    fn flush(&self, cache: &mut RobotsEntries) {
        let Some(path) = self.store.as_deref() else {
            return;
        };
        let mut file = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<RobotsCacheFile>(&text).ok())
            .unwrap_or_default();
        for (origin, rules) in file.entries {
            if !self.is_fresh(&rules) || cache.rules.contains_key(&origin) {
                continue;
            }
            if cache.rules.insert(origin.clone(), rules).is_none() {
                cache.order.push_back(origin);
            }
        }
        let mut entries: Vec<(String, RobotsRules)> = cache
            .rules
            .iter()
            .filter(|(_, rules)| self.is_fresh(rules))
            .map(|(origin, rules)| (origin.clone(), rules.clone()))
            .collect();
        // Newest first, so truncation drops the least recently fetched origins.
        entries.sort_by(|a, b| {
            b.1.fetched_at
                .cmp(&a.1.fetched_at)
                .then_with(|| a.0.cmp(&b.0))
        });
        entries.truncate(MAX_ROBOTS_ENTRIES);
        file.version = ROBOTS_CACHE_VERSION;
        file.entries = entries.into_iter().collect();
        let Ok(json) = serde_json::to_string(&file) else {
            return;
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let temp = path.with_extension(format!("json.tmp.{}", std::process::id()));
        if std::fs::write(&temp, json).is_ok() && std::fs::rename(&temp, path).is_err() {
            let _ = std::fs::remove_file(&temp);
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Default for RobotsCache {
    fn default() -> Self {
        Self::new()
    }
}

/// The first `MAX_ROBOTS_BODY_BYTES` of `body`, cut back to the last complete
/// line so no rule is parsed from a truncated line.
fn truncate_body(body: &str) -> &str {
    if body.len() <= MAX_ROBOTS_BODY_BYTES {
        return body;
    }
    let mut end = MAX_ROBOTS_BODY_BYTES;
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    let head = &body[..end];
    head.rfind('\n').map_or(head, |newline| &head[..newline])
}

fn parse_robots_txt(body: &str, our_agent: &str) -> RobotsRules {
    // RFC 9309 2.2.1: a group applies when any of its user-agent lines names
    // us, or when it names "*". Consecutive user-agent lines belong to the
    // same group; the first rule ends the agent list, and a later user-agent
    // line starts a new group.
    let our_tokens: Vec<String> = our_agent
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '(' | ')' | ';' | ','))
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
        .collect();

    struct Group {
        agents: Vec<String>,
        disallowed: Vec<String>,
        allowed: Vec<String>,
        rules_started: bool,
    }

    let mut groups: Vec<Group> = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_lowercase();
        let value = value.trim();
        match key.as_str() {
            "user-agent" => {
                if groups.last().is_none_or(|group| group.rules_started) {
                    groups.push(Group {
                        agents: Vec::new(),
                        disallowed: Vec::new(),
                        allowed: Vec::new(),
                        rules_started: false,
                    });
                }
                if let Some(group) = groups.last_mut() {
                    group.agents.push(value.to_lowercase());
                }
            }
            "allow" | "disallow" => {
                let Some(group) = groups.last_mut() else {
                    continue;
                };
                group.rules_started = true;
                if value.is_empty() {
                    continue;
                }
                if key == "allow" {
                    group.allowed.push(value.to_string());
                } else {
                    group.disallowed.push(value.to_string());
                }
            }
            _ => {}
        }
    }

    let matches = |group: &Group| {
        group
            .agents
            .iter()
            .any(|agent| agent != "*" && our_tokens.iter().any(|token| token == agent))
    };
    let specific = groups
        .iter()
        .any(&matches);
    let mut disallowed = Vec::new();
    let mut allowed = Vec::new();
    for group in groups.iter().filter(|group| {
        if specific { matches(group) } else { group.agents.iter().any(|agent| agent == "*") }
    }) {
        disallowed.extend(group.disallowed.iter().cloned());
        allowed.extend(group.allowed.iter().cloned());
    }

    RobotsRules {
        disallowed,
        allowed,
        fetched_at: now_secs(),
    }
}

fn path_matches(path: &str, pattern: &str) -> bool {
    // RFC 9309 2.2.3: '*' matches any sequence of characters anywhere in the
    // pattern, and a trailing '$' anchors it to the end of the path.
    let (pattern, anchored) = match pattern.strip_suffix('$') {
        Some(rest) => (rest, true),
        None => (pattern, false),
    };
    let mut parts = pattern.split('*').peekable();
    let Some(mut rest) = path.strip_prefix(parts.next().unwrap_or("")) else {
        return false;
    };
    while let Some(part) = parts.next() {
        // The last literal of an anchored pattern must sit at the very end.
        if anchored && parts.peek().is_none() {
            return rest.ends_with(part);
        }
        // Earliest match leaves the most room for the remaining literals, so
        // no backtracking is needed.
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    !anchored || rest.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic_robots() {
        let body = "User-agent: *\nDisallow: /private/\nDisallow: /admin\nAllow: /admin/public\n";
        let cache = RobotsCache::new();
        cache.parse_and_store("example.com", body, "Obscura");
        assert!(cache.is_allowed("example.com", "/"));
        assert!(cache.is_allowed("example.com", "/page"));
        assert!(!cache.is_allowed("example.com", "/private/secret"));
        assert!(!cache.is_allowed("example.com", "/admin"));
        assert!(cache.is_allowed("example.com", "/admin/public"));
    }

    #[test]
    fn agent_groups_match_product_tokens_not_substrings() {
        // RFC 9309 2.2.1: a group applies when its product token equals one of
        // ours. Substring matching in either direction let "User-agent: Moz"
        // govern a Mozilla/5.0 UA and "User-agent: ObscuraBot" govern "Obscura".
        let chrome = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36";
        let cache = RobotsCache::new();
        cache.parse_and_store("a.test", "User-agent: Moz\nDisallow: /\n", chrome);
        assert!(cache.is_allowed("a.test", "/page"), "a token prefix is not a match");
        cache.parse_and_store("b.test", "User-agent: chrome\nDisallow: /\n", chrome);
        assert!(!cache.is_allowed("b.test", "/page"), "an exact token still matches, case-insensitively");
        cache.parse_and_store("c.test", "User-agent: ObscuraBot\nDisallow: /\n", "Obscura");
        assert!(cache.is_allowed("c.test", "/page"), "our token being a substring of theirs is not a match");
        cache.parse_and_store("d.test", "User-agent: Obscura\nDisallow: /\n", "Obscura/1.0 (+https://example.test)");
        assert!(!cache.is_allowed("d.test", "/page"), "a product token followed by a version matches");
    }

    #[test]
    fn consecutive_user_agent_lines_share_one_group() {
        // RFC 9309 2.1: a group's user-agent lines are consecutive, and the
        // first rule ends that list. Google's robots.txt relies on this.
        let body = "User-agent: *\nUser-agent: Yandex\nDisallow: /search\nAllow: /search/about\n";
        let cache = RobotsCache::new();
        cache.parse_and_store("google.test", body, "Obscura");
        assert!(!cache.is_allowed("google.test", "/search?q=test"));
        assert!(cache.is_allowed("google.test", "/search/about"));
    }

    #[test]
    fn longest_matching_rule_wins_and_allow_wins_a_tie() {
        // RFC 9309 2.2.2: the most specific match decides. Allow only wins
        // when both patterns are the same length.
        let body = "User-agent: *\nAllow: /p\nDisallow: /p/private\nDisallow: /tie\nAllow: /tie\n";
        let cache = RobotsCache::new();
        cache.parse_and_store("paths.test", body, "Obscura");
        assert!(cache.is_allowed("paths.test", "/p"));
        assert!(!cache.is_allowed("paths.test", "/p/private/x"));
        assert!(cache.is_allowed("paths.test", "/tie"));
    }

    #[test]
    fn wildcards_match_anywhere_in_the_pattern() {
        // RFC 9309 2.2.3: '*' matches any sequence of characters, not only at
        // the end, and a trailing '$' anchors the pattern to the end of the path.
        let body = "User-agent: *\nDisallow: /*/pulse\nDisallow: /*.pdf$\nDisallow: /fish*\nDisallow: /$\nAllow: /*/pulse/ok\n";
        let cache = RobotsCache::new();
        cache.parse_and_store("glob.test", body, "Obscura");
        assert!(!cache.is_allowed("glob.test", "/owner/repo/pulse"));
        assert!(!cache.is_allowed("glob.test", "/docs/report.pdf"));
        assert!(cache.is_allowed("glob.test", "/docs/report.pdf.html"));
        assert!(!cache.is_allowed("glob.test", "/fish/salmon"));
        assert!(!cache.is_allowed("glob.test", "/"));
        assert!(cache.is_allowed("glob.test", "/owner/repo"));
        assert!(cache.is_allowed("glob.test", "/owner/repo/pulse/ok"));
    }

    #[test]
    fn path_matches_handles_every_wildcard_position() {
        assert!(path_matches("/o/r/pulse", "/*/pulse"));
        assert!(!path_matches("/o/r/pull", "/*/pulse"));
        assert!(path_matches("/a/b.pdf", "/*.pdf$"));
        assert!(!path_matches("/a/b.pdf.bak", "/*.pdf$"));
        assert!(path_matches("/a/b/c", "/a/*/c"));
        assert!(path_matches("/a/x/y/c/d", "/a/*/c"));
        assert!(path_matches("/fish", "/fish*"));
        assert!(path_matches("/fishing", "/fish"));
        assert!(path_matches("/fish", "/fish$"));
        assert!(!path_matches("/fishing", "/fish$"));
        assert!(path_matches("/", "/$"));
        assert!(!path_matches("/a", "/$"));
        assert!(path_matches("/anything", "*"));
        assert!(path_matches("/fish.php", "/*$"));
        assert!(path_matches("/x.php", "/*.php*"));
        assert!(!path_matches("/a", "/a*b$"));
        assert!(path_matches("/abab", "/a*b$"));
    }

    #[test]
    fn a_matching_specific_group_overrides_the_star_group() {
        let body = "User-agent: *\nDisallow: /\n\nUser-agent: Obscura\nDisallow: /only\n";
        let cache = RobotsCache::new();
        cache.parse_and_store("specific.test", body, "Obscura");
        assert!(cache.is_allowed("specific.test", "/elsewhere"));
        assert!(!cache.is_allowed("specific.test", "/only"));
    }

    #[test]
    fn unrelated_agents_in_wildcard_groups_do_not_select_specific_rules() {
        let cache = RobotsCache::new();
        let mixed = "User-agent: *\nUser-agent: OtherBot\nDisallow: /mixed\n\n";
        cache.parse_and_store("wildcard.test", &format!("{mixed}User-agent: *\nDisallow: /fallback\n"), "Obscura");
        assert!(!cache.is_allowed("wildcard.test", "/mixed"));
        assert!(!cache.is_allowed("wildcard.test", "/fallback"));
        cache.parse_and_store("specific.test", &format!("{mixed}User-agent: Obscura\nDisallow: /own\n"), "Obscura");
        assert!(cache.is_allowed("specific.test", "/mixed"));
        assert!(!cache.is_allowed("specific.test", "/own"));
    }

    #[test]
    fn test_no_rules_means_allowed() {
        let cache = RobotsCache::new();
        assert!(cache.is_allowed("unknown.com", "/anything"));
        assert!(!cache.contains("unknown.com"));

        cache.parse_and_store("unknown.com", "", "Obscura");
        assert!(cache.contains("unknown.com"));
        assert!(cache.is_allowed("unknown.com", "/anything"));
    }

    #[test]
    fn test_disallow_all() {
        let body = "User-agent: *\nDisallow: /\n";
        let cache = RobotsCache::new();
        cache.parse_and_store("blocked.com", body, "Obscura");
        assert!(!cache.is_allowed("blocked.com", "/"));
        assert!(!cache.is_allowed("blocked.com", "/page"));
    }

    // One entry per navigated origin must not grow the cache without bound in
    // a long-lived context; the oldest origin is evicted and simply refetched.
    #[test]
    fn cache_evicts_oldest_origin_past_the_entry_cap() {
        let cache = RobotsCache::new();
        for i in 0..MAX_ROBOTS_ENTRIES + 10 {
            cache.parse_and_store(&format!("https://site{i}.test"), "", "Obscura");
        }
        assert_eq!(cache.len(), MAX_ROBOTS_ENTRIES);
        assert!(!cache.contains("https://site0.test"));
        assert!(cache.contains(&format!("https://site{}.test", MAX_ROBOTS_ENTRIES + 9)));

        // Re-storing a cached origin does not duplicate its eviction slot.
        let last = format!("https://site{}.test", MAX_ROBOTS_ENTRIES + 9);
        cache.parse_and_store(&last, "", "Obscura");
        assert_eq!(cache.len(), MAX_ROBOTS_ENTRIES);
    }

    // Like Google, only the first 500 KiB of a robots.txt body is parsed, so one
    // oversized file cannot inflate its cache entry.
    #[test]
    fn rules_past_the_body_cap_are_ignored() {
        let mut body = String::from("User-agent: *\nDisallow: /early\n");
        while body.len() <= MAX_ROBOTS_BODY_BYTES {
            body.push_str("# padding padding padding padding padding\n");
        }
        body.push_str("Disallow: /late\n");
        let cache = RobotsCache::new();
        cache.parse_and_store("big.test", &body, "Obscura");
        assert!(!cache.is_allowed("big.test", "/early"));
        assert!(cache.is_allowed("big.test", "/late"));
    }

    // #1333: a second process pointed at the same directory must reuse the
    // first process's fetch instead of requesting robots.txt again.
    #[test]
    fn cache_file_is_shared_by_instances_and_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("robots-cache.json");
        let first = RobotsCache::with_cache_file(&path);
        first.parse_and_store(
            "https://shared.test",
            "User-agent: *\nDisallow: /private\n",
            "Obscura",
        );

        let second = RobotsCache::with_cache_file(&path);
        assert!(second.contains("https://shared.test"));
        assert!(!second.is_allowed("https://shared.test", "/private/page"));
        assert!(second.is_allowed("https://shared.test", "/public/page"));
    }

    // Two live processes flushing the same file must merge, not clobber each
    // other's origin.
    #[test]
    fn concurrent_instances_merge_instead_of_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("robots-cache.json");
        RobotsCache::with_cache_file(&path).parse_and_store("https://a.test", "", "Obscura");
        RobotsCache::with_cache_file(&path).parse_and_store("https://b.test", "", "Obscura");

        let reader = RobotsCache::with_cache_file(&path);
        assert!(reader.contains("https://a.test"));
        assert!(reader.contains("https://b.test"));
    }

    #[test]
    fn entries_older_than_the_ttl_are_a_miss_until_refetched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("robots-cache.json");
        let stale = RobotsCacheFile {
            version: 1,
            entries: HashMap::from([(
                "https://stale.test".to_string(),
                RobotsRules {
                    disallowed: vec!["/".to_string()],
                    allowed: Vec::new(),
                    fetched_at: now_secs().saturating_sub(25 * 60 * 60),
                },
            )]),
        };
        std::fs::write(&path, serde_json::to_string(&stale).unwrap()).unwrap();

        let cache = RobotsCache::with_cache_file(&path);
        assert!(!cache.contains("https://stale.test"));
        assert!(cache.is_allowed("https://stale.test", "/private"));

        cache.parse_and_store(
            "https://stale.test",
            "User-agent: *\nDisallow: /private\n",
            "Obscura",
        );
        assert!(cache.contains("https://stale.test"));
        assert!(!cache.is_allowed("https://stale.test", "/private"));
    }

    #[test]
    fn a_corrupt_cache_file_is_empty_and_gets_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("robots-cache.json");
        std::fs::write(&path, "{not json").unwrap();

        let cache = RobotsCache::with_cache_file(&path);
        assert!(!cache.contains("https://a.test"));
        cache.parse_and_store("https://a.test", "", "Obscura");
        assert!(RobotsCache::with_cache_file(&path).contains("https://a.test"));
    }
}
