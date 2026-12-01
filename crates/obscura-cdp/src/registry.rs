use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// Metadata snapshot for a live page target, visible to every CDP connection
/// and to the HTTP control plane (`/json/list`).
///
/// The live `Page` objects stay owned by their creating connection's
/// `CdpContext`: thread-per-connection confines each page's V8 isolate to one
/// OS thread. This registry is a lightweight, server-wide mirror so
/// `Target.getTargets` on any connection and `/json/list` see every live page
/// with its current url and title.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetInfo {
    pub target_id: String,
    pub title: String,
    pub url: String,
    pub browser_context_id: String,
}

/// Lifecycle notification published after a target enters or leaves the
/// registry. Server connections use it to fan out target events to other
/// clients without sharing their `CdpContext`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NavigationKind {
    CrossDocument,
    SameDocument,
}

#[derive(Clone, Debug)]
pub(crate) enum TargetEvent {
    Created(TargetInfo),
    Changed {
        info: TargetInfo,
        /// Session that already received the real navigation event from the
        /// owner. The observer replays the frame on its other sessions only.
        forwarded_session: Option<String>,
        /// None when the change did not navigate (for example a title update).
        navigation: Option<NavigationKind>,
        /// Main-document loader for a cross-document navigation.
        loader_id: Option<String>,
    },
    Destroyed(String),
}

#[derive(Default)]
struct RegistryState {
    /// All live page targets, in creation order.
    targets: Vec<TargetInfo>,
    /// Targets closed through a connection that did not own their live Page.
    /// The owner honours these on its next sync and tears the Page down.
    closed: HashSet<String>,
    /// Globally unique page-id counter. Per-connection counters used to mint
    /// `page-1` on every connection, which collided as soon as targets became
    /// globally visible.
    next_page_id: u64,
}

/// Server-wide page target registry, cloned cheaply through one `Arc`.
#[derive(Clone, Default)]
pub struct TargetRegistry {
    inner: Arc<Mutex<RegistryState>>,
}

/// Upper bound on tombstones for owners that never sync. Normally the owner
/// drops a remotely closed page on its next sync and clears the tombstone;
/// this keeps an idle owner's tombstones from growing without limit.
const MAX_TOMBSTONES: usize = 1024;

impl TargetRegistry {
    /// Claim the next globally unique page id (`page-1`, `page-2`, ...).
    pub fn next_page_id(&self) -> u64 {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            state.next_page_id = state.next_page_id.saturating_add(1);
            let id = format!("page-{}", state.next_page_id);
            if !state.closed.contains(&id)
                && !state.targets.iter().any(|target| target.target_id == id)
            {
                return state.next_page_id;
            }
        }
    }

    /// Insert or refresh a target. Replacing by id keeps the original creation
    /// position while updating the url and title after navigation.
    pub fn upsert(&self, info: TargetInfo) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if state.closed.remove(&info.target_id) {
            // An explicit page with this id has come back to life.
        }
        if let Some(existing) = state.targets.iter_mut().find(|t| t.target_id == info.target_id) {
            *existing = info;
        } else {
            state.targets.push(info);
        }
    }

    /// Remove live entries and clear any tombstone (the owning Page is gone).
    pub fn remove_pages(&self, target_ids: &[String]) {
        if target_ids.is_empty() {
            return;
        }
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.targets.retain(|t| !target_ids.contains(&t.target_id));
        for id in target_ids {
            state.closed.remove(id);
        }
    }

    /// Mark targets closed before their owning Page is torn down. The owner
    /// sees the tombstone on its next sync and removes the Page for real.
    pub fn mark_closed(&self, target_ids: &[String]) {
        if target_ids.is_empty() {
            return;
        }
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.targets.retain(|t| !target_ids.contains(&t.target_id));
        for id in target_ids {
            if !state.closed.insert(id.clone()) {
                continue;
            }
            if state.closed.len() > MAX_TOMBSTONES {
                if let Some(victim) = state.closed.iter().find(|v| **v != *id).cloned() {
                    state.closed.remove(&victim);
                }
            }
        }
    }

    pub fn is_closed(&self, target_id: &str) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).closed.contains(target_id)
    }

    /// Snapshot of every live target, in creation order.
    pub fn all(&self) -> Vec<TargetInfo> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).targets.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, url: &str) -> TargetInfo {
        TargetInfo {
            target_id: id.into(),
            title: String::new(),
            url: url.into(),
            browser_context_id: "default".into(),
        }
    }

    #[test]
    fn ids_are_unique_and_skip_live_or_closed_ids() {
        let registry = TargetRegistry::default();
        assert_eq!(registry.next_page_id(), 1);
        registry.upsert(info("page-2", "about:blank"));
        assert_eq!(registry.next_page_id(), 3);
        registry.mark_closed(&["page-4".into()]);
        assert_eq!(registry.next_page_id(), 5);
    }

    #[test]
    fn upsert_refreshes_in_place_and_all_returns_a_snapshot() {
        let registry = TargetRegistry::default();
        registry.upsert(info("page-1", "about:blank"));
        registry.upsert(info("page-2", "about:blank"));
        registry.upsert(info("page-1", "https://example.com/"));

        let all = registry.all();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].target_id, "page-1");
        assert_eq!(all[0].url, "https://example.com/");
        assert_eq!(all[1].target_id, "page-2");

        registry.mark_closed(&["page-1".into()]);
        assert!(registry.is_closed("page-1"));
        assert_eq!(registry.all().len(), 1);
        registry.remove_pages(&["page-1".into()]);
        assert!(!registry.is_closed("page-1"));
    }

    #[test]
    fn tombstones_are_capped() {
        let registry = TargetRegistry::default();
        for index in 0..(MAX_TOMBSTONES * 2) {
            registry.mark_closed(&[format!("page-{index}")]);
        }
        let tombstones = registry.inner.lock().unwrap().closed.len();
        assert!(tombstones <= MAX_TOMBSTONES, "tombstones grew to {tombstones}");
    }
}