use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use futures_util::{stream, StreamExt};
use serde_json::Value;
use vrcx_0_contracts::{AvatarCacheOutput, CacheEntityInput};

use crate::Result;

const RESOLVE_SUMMARIES_CONCURRENCY: usize = 3;

#[async_trait]
pub trait AvatarCachePort: Send + Sync {
    fn invalidate(&self, user_id: &str, endpoint: &str, avatar_id: &str);
    fn get_summary(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar_id: &str,
    ) -> Result<Option<AvatarCacheOutput>>;
    fn find_by_image_url(
        &self,
        user_id: &str,
        endpoint: &str,
        image_url: &str,
    ) -> Result<Option<Arc<Value>>>;
    fn hydrate_from_payload(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar: Value,
    ) -> Option<Arc<Value>>;
    fn existing_summary_ids(&self, avatar_ids: &[String]) -> Result<Vec<String>>;
    fn store_summaries(
        &self,
        user_id: &str,
        endpoint: &str,
        entries: Vec<CacheEntityInput>,
    ) -> Result<u32>;
    async fn resolve(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar_id: &str,
        full: bool,
        fresh: bool,
    ) -> Result<Option<Arc<Value>>>;
}

pub struct AvatarCache {
    inner: Arc<dyn AvatarCachePort>,
}

impl AvatarCache {
    pub fn new(inner: impl AvatarCachePort + 'static) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    pub fn invalidate(&self, user_id: &str, endpoint: &str, avatar_id: &str) {
        self.inner.invalidate(user_id, endpoint, avatar_id);
    }

    pub fn get_summary(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar_id: &str,
    ) -> Result<Option<AvatarCacheOutput>> {
        self.inner.get_summary(user_id, endpoint, avatar_id)
    }

    pub fn find_by_image_url(
        &self,
        user_id: &str,
        endpoint: &str,
        image_url: &str,
    ) -> Result<Option<Arc<Value>>> {
        self.inner.find_by_image_url(user_id, endpoint, image_url)
    }

    pub fn hydrate_from_payload(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar: Value,
    ) -> Option<Arc<Value>> {
        self.inner.hydrate_from_payload(user_id, endpoint, avatar)
    }

    pub fn existing_summary_ids(&self, avatar_ids: &[String]) -> Result<Vec<String>> {
        self.inner.existing_summary_ids(avatar_ids)
    }

    pub fn store_summaries(
        &self,
        user_id: &str,
        endpoint: &str,
        entries: Vec<CacheEntityInput>,
    ) -> Result<u32> {
        self.inner.store_summaries(user_id, endpoint, entries)
    }

    pub async fn resolve(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar_id: &str,
        full: bool,
        fresh: bool,
    ) -> Result<Option<Arc<Value>>> {
        self.inner
            .resolve(user_id, endpoint, avatar_id, full, fresh)
            .await
    }

    pub async fn resolve_summaries(
        &self,
        user_id: &str,
        endpoint: &str,
        avatar_ids: &[String],
    ) -> HashMap<String, Arc<Value>> {
        let mut seen = HashSet::new();
        let ids = avatar_ids
            .iter()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty() && seen.insert(id.clone()))
            .collect::<Vec<_>>();
        stream::iter(ids.into_iter().map(|id| async move {
            let resolved = self.resolve(user_id, endpoint, &id, false, false).await;
            (id, resolved)
        }))
        .buffer_unordered(RESOLVE_SUMMARIES_CONCURRENCY)
        .filter_map(|(id, resolved)| async move {
            match resolved {
                Ok(Some(avatar)) => Some((id, avatar)),
                Ok(None) => None,
                Err(error) => {
                    tracing::debug!("avatar summary resolve failed for {id}: {error}");
                    None
                }
            }
        })
        .collect()
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    use serde_json::json;

    use super::*;

    #[derive(Default)]
    struct RecordingPort {
        resolved: Mutex<Vec<(String, bool, bool)>>,
        in_flight: AtomicUsize,
        max_in_flight: AtomicUsize,
    }

    #[async_trait]
    impl AvatarCachePort for Arc<RecordingPort> {
        fn invalidate(&self, _user_id: &str, _endpoint: &str, _avatar_id: &str) {}
        fn get_summary(
            &self,
            _user_id: &str,
            _endpoint: &str,
            _avatar_id: &str,
        ) -> Result<Option<AvatarCacheOutput>> {
            Ok(None)
        }
        fn find_by_image_url(
            &self,
            _user_id: &str,
            _endpoint: &str,
            _image_url: &str,
        ) -> Result<Option<Arc<Value>>> {
            Ok(None)
        }
        fn hydrate_from_payload(
            &self,
            _user_id: &str,
            _endpoint: &str,
            avatar: Value,
        ) -> Option<Arc<Value>> {
            Some(Arc::new(avatar))
        }
        fn existing_summary_ids(&self, _avatar_ids: &[String]) -> Result<Vec<String>> {
            Ok(Vec::new())
        }
        fn store_summaries(
            &self,
            _user_id: &str,
            _endpoint: &str,
            _entries: Vec<CacheEntityInput>,
        ) -> Result<u32> {
            Ok(0)
        }
        async fn resolve(
            &self,
            _user_id: &str,
            _endpoint: &str,
            avatar_id: &str,
            full: bool,
            fresh: bool,
        ) -> Result<Option<Arc<Value>>> {
            let current = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_in_flight.fetch_max(current, Ordering::SeqCst);
            tokio::task::yield_now().await;
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
            self.resolved
                .lock()
                .unwrap()
                .push((avatar_id.to_string(), full, fresh));
            match avatar_id {
                "avtr_failed" => Err(crate::Error::Custom("offline".into())),
                "avtr_missing" => Ok(None),
                id => Ok(Some(Arc::new(json!({ "id": id, "name": id })))),
            }
        }
    }

    #[tokio::test]
    async fn resolve_summaries_dedupes_ids_and_keeps_only_resolved_avatars() {
        let port = Arc::new(RecordingPort::default());
        let cache = AvatarCache::new(Arc::clone(&port));
        let ids = [
            " avtr_a ",
            "avtr_a",
            "",
            "avtr_failed",
            "avtr_missing",
            "avtr_b",
        ]
        .map(String::from);

        let resolved = cache.resolve_summaries("usr_me", "endpoint", &ids).await;

        let mut resolved_ids = resolved.keys().cloned().collect::<Vec<_>>();
        resolved_ids.sort();
        assert_eq!(resolved_ids, ["avtr_a", "avtr_b"]);
        assert_eq!(resolved["avtr_a"]["name"], "avtr_a");
        let mut calls = port.resolved.lock().unwrap().clone();
        calls.sort();
        assert_eq!(
            calls,
            [
                ("avtr_a".to_string(), false, false),
                ("avtr_b".to_string(), false, false),
                ("avtr_failed".to_string(), false, false),
                ("avtr_missing".to_string(), false, false),
            ]
        );
    }

    #[tokio::test]
    async fn resolve_summaries_bounds_concurrent_resolves() {
        let port = Arc::new(RecordingPort::default());
        let cache = AvatarCache::new(Arc::clone(&port));
        let ids = (0..20)
            .map(|index| format!("avtr_{index}"))
            .collect::<Vec<_>>();

        let resolved = cache.resolve_summaries("usr_me", "endpoint", &ids).await;

        assert_eq!(resolved.len(), 20);
        assert!(port.max_in_flight.load(Ordering::SeqCst) <= RESOLVE_SUMMARIES_CONCURRENCY);
    }
}
