//! Minimal Content-Security-Policy enforcement for image requests.
//!
//! Obscura does not execute a full CSP engine. This module implements the
//! `img-src` source-list subset needed to stop renderer and scripted image
//! loads that the document's policy forbids. `default-src` is used when
//! `img-src` is absent, and every policy in a comma-separated header must
//! allow the request.

use url::Url;

/// Parsed `img-src` (or `default-src`) source lists, one per policy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CspPolicy {
    image_sources: Vec<Vec<String>>,
}

impl CspPolicy {
    /// Parse one or more policies from a `Content-Security-Policy` header.
    pub fn parse(header: &str) -> Self {
        let mut image_sources = Vec::new();
        for policy in header.split(',') {
            let mut img_src = None;
            let mut default_src = None;
            for directive in policy.split(';') {
                let mut parts = directive.split_whitespace();
                let Some(name) = parts.next() else {
                    continue;
                };
                let sources = parts.map(|source| source.to_ascii_lowercase()).collect();
                match name.to_ascii_lowercase().as_str() {
                    "img-src" => img_src = Some(sources),
                    "default-src" => default_src = Some(sources),
                    _ => {}
                }
            }
            if let Some(sources) = img_src.or(default_src) {
                image_sources.push(sources);
            }
        }
        Self { image_sources }
    }

    /// Whether the policy constrains images at all.
    pub fn is_empty(&self) -> bool {
        self.image_sources.is_empty()
    }

    /// Whether every policy allows `url` for the given document URL.
    pub fn allows_image(&self, url: &Url, document: &Url) -> bool {
        self.image_sources
            .iter()
            .all(|sources| source_list_allows(sources, url, document))
    }
}

fn source_list_allows(sources: &[String], url: &Url, document: &Url) -> bool {
    sources
        .iter()
        .any(|source| source_allows(source, url, document))
}

fn source_allows(raw: &str, url: &Url, document: &Url) -> bool {
    let source = raw.trim();
    if source.is_empty() {
        return false;
    }
    match source {
        "'none'" => false,
        "'self'" => url.origin() == document.origin(),
        "*" => matches!(url.scheme(), "http" | "https"),
        "'unsafe-inline'" | "'unsafe-eval'" | "'strict-dynamic'" | "'unsafe-hashes'" => false,
        _ => {
            if let Some(scheme) = source.strip_suffix(':') {
                if !scheme.contains('/') && !scheme.contains('*') {
                    return scheme_matches(scheme, url.scheme());
                }
            }
            host_source_allows(source, url, document)
        }
    }
}

fn scheme_matches(source: &str, target: &str) -> bool {
    source.eq_ignore_ascii_case(target)
        || (source.eq_ignore_ascii_case("http") && target.eq_ignore_ascii_case("https"))
}

fn host_source_allows(source: &str, url: &Url, document: &Url) -> bool {
    let (source_scheme, rest) = match source.split_once("://") {
        Some((scheme, rest)) => (Some(scheme), rest),
        None => (None, source),
    };
    if let Some(scheme) = source_scheme {
        if !scheme_matches(scheme, url.scheme()) {
            return false;
        }
    } else if !scheme_matches(document.scheme(), url.scheme()) {
        // No scheme in the source: use the document's scheme, with the same
        // http-to-https upgrade CSP permits.
        return false;
    }

    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], Some(&rest[index..])),
        None => (rest, None),
    };
    if authority.is_empty() {
        return false;
    }

    let (host_pattern, port) = split_host_port(authority);
    if host_pattern.is_empty() {
        return false;
    }
    let host = url.host_str().unwrap_or_default();
    let host_matches = if host_pattern == "*" {
        true
    } else if let Some(suffix) = host_pattern.strip_prefix("*.") {
        host.ends_with(&format!(".{suffix}"))
    } else if let Some(suffix) = host_pattern.strip_prefix('.') {
        host == suffix || host.ends_with(&format!(".{suffix}"))
    } else {
        host.eq_ignore_ascii_case(host_pattern)
    };
    if !host_matches {
        return false;
    }

    if let Some(port) = port {
        if url.port_or_known_default() != Some(port) {
            return false;
        }
    }

    match path {
        Some(path) if !path.is_empty() && path != "/" => {
            if path.ends_with('/') {
                url.path().starts_with(path)
            } else {
                url.path() == path
            }
        }
        _ => true,
    }
}

fn split_host_port(authority: &str) -> (&str, Option<u16>) {
    if let Some(rest) = authority.strip_prefix('[') {
        if let Some((host, after)) = rest.split_once(']') {
            let port = after.strip_prefix(':').and_then(|port| port.parse().ok());
            return (host, port);
        }
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()) => {
            (host, port.parse().ok())
        }
        _ => (authority, None),
    }
}

#[cfg(test)]
mod tests {
    use super::CspPolicy;
    use url::Url;

    fn document() -> Url {
        Url::parse("https://app.example/page").unwrap()
    }

    fn allows(policy: &str, target: &str) -> bool {
        CspPolicy::parse(policy).allows_image(&Url::parse(target).unwrap(), &document())
    }

    #[test]
    fn self_and_explicit_hosts_are_allowed() {
        let policy = "img-src 'self' https://cdn.example";
        assert!(allows(policy, "https://app.example/a.png"));
        assert!(allows(policy, "https://cdn.example/a.png"));
        assert!(!allows(policy, "https://evil.example/a.png"));
    }

    #[test]
    fn default_src_is_the_fallback_and_none_denies_everything() {
        assert!(!allows("default-src 'self'", "https://cdn.example/a.png"));
        assert!(allows("default-src 'self'", "https://app.example/a.png"));
        assert!(!allows("img-src 'none'", "https://app.example/a.png"));
    }

    #[test]
    fn wildcard_subdomains_schemes_and_data_urls_match() {
        assert!(allows("img-src *.cdn.example", "https://a.cdn.example/a.png"));
        assert!(!allows("img-src *.cdn.example", "https://cdn.example/a.png"));
        assert!(allows("img-src *", "http://anywhere.example/a.png"));
        assert!(allows("img-src data:", "data:image/png;base64,AAAA"));
        assert!(!allows("img-src https:", "http://app.example/a.png"));
    }

    #[test]
    fn every_policy_in_a_header_must_allow_the_request() {
        let policy = "img-src 'self', img-src https:";
        assert!(allows(policy, "https://app.example/a.png"));
        assert!(!allows(policy, "https://cdn.example/a.png"));
    }

    #[test]
    fn paths_and_ports_are_enforced_when_present() {
        assert!(allows("img-src app.example:443/assets/", "https://app.example/assets/a.png"));
        assert!(!allows("img-src app.example:443/assets/", "https://app.example/other/a.png"));
        assert!(!allows("img-src app.example:8443", "https://app.example/a.png"));
    }
}
