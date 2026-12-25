use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use vrcx_0_contracts::resolve_config_key;

use std::time::Duration;

use crate::{
    ConfigStore, Error, ImageCachePort, Result, RuntimeTask, RuntimeTaskExecutor,
    RuntimeTaskHandle, WebClientPort, WorldCachePort,
};

pub struct CallRecorder<T> {
    calls: Mutex<Vec<T>>,
}

impl<T> Default for CallRecorder<T> {
    fn default() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl<T> CallRecorder<T> {
    pub fn record(&self, call: T) {
        self.calls.lock().expect("call recorder lock").push(call);
    }

    pub fn len(&self) -> usize {
        self.calls.lock().expect("call recorder lock").len()
    }

    pub fn is_empty(&self) -> bool {
        self.calls.lock().expect("call recorder lock").is_empty()
    }
}

impl<T: Clone> CallRecorder<T> {
    pub fn snapshot(&self) -> Vec<T> {
        self.calls.lock().expect("call recorder lock").clone()
    }
}

pub struct ScriptedResults<T> {
    results: Mutex<VecDeque<T>>,
}

impl<T> ScriptedResults<T> {
    pub fn new(results: impl IntoIterator<Item = T>) -> Self {
        Self {
            results: Mutex::new(results.into_iter().collect()),
        }
    }

    pub fn next(&self) -> T {
        self.results
            .lock()
            .expect("scripted result lock")
            .pop_front()
            .expect("scripted result exhausted")
    }
}

pub fn assert_json_contract<T: Serialize>(actual: &T, expected: serde_json::Value) {
    assert_eq!(
        serde_json::to_value(actual).expect("serialize contract value"),
        expected
    );
}

#[derive(Default)]
pub struct NoopWebClientPort;

#[async_trait::async_trait]
impl WebClientPort for NoopWebClientPort {
    fn save_cookies(&self) {}
    fn proxy_url(&self) -> Option<String> {
        None
    }
    async fn fetch_image(&self, _url: &str) -> Result<Vec<u8>> {
        Err(Error::Custom("noop web client".into()))
    }
    fn realtime_connection_options(&self) -> vrcx_0_contracts::RealtimeConnectionOptions {
        vrcx_0_contracts::RealtimeConnectionOptions {
            origin: String::new(),
            proxy_url: None,
        }
    }
    fn clear_cookies(&self) {}
    fn clear_cookies_everywhere(&self) {}
    fn clear_auth_cookies(&self) {}
    fn cookie_diagnostics(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
    fn auth_cookie_value(&self) -> Option<String> {
        None
    }
    fn get_cookies(&self) -> String {
        String::new()
    }
    fn set_cookies(&self, _b64: &str) -> Result<()> {
        Ok(())
    }
    async fn execute(
        &self,
        _request: vrcx_0_contracts::WebExecuteRequest,
    ) -> Result<(i32, String)> {
        Err(Error::Custom("noop web client".into()))
    }
    async fn execute_external(
        &self,
        _request: vrcx_0_contracts::external_api::ExternalWebExecuteRequest,
    ) -> Result<(i32, String)> {
        Err(Error::Custom("noop web client".into()))
    }
    async fn execute_api(
        &self,
        _input: vrcx_0_contracts::VrchatRequest,
        _scope: vrcx_0_contracts::VrchatScope,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        Err(Error::Custom("noop web client".into()))
    }
    fn vrchat_config_snapshot(&self, _endpoint: &str) -> Option<vrcx_0_contracts::VrchatResponse> {
        None
    }
    fn clear_vrchat_config_snapshot(&self) {}
    async fn fetch_realtime_auth_token(
        &self,
        _endpoint: &str,
    ) -> Result<vrcx_0_contracts::RealtimeAuthTokenFetch> {
        Err(Error::Custom("noop web client".into()))
    }
    async fn execute_external_api(
        &self,
        _input: vrcx_0_contracts::external_api::ExternalHttpRequestInput,
        _scope: vrcx_0_contracts::external_api::ExternalApiScope,
    ) -> Result<vrcx_0_contracts::external_api::ExternalApiExecuteResponse> {
        Err(Error::Custom("noop web client".into()))
    }
    async fn execute_external_api_limited(
        &self,
        _input: vrcx_0_contracts::external_api::ExternalHttpRequestInput,
        _scope: vrcx_0_contracts::external_api::ExternalApiScope,
        _max_response_bytes: usize,
    ) -> Result<vrcx_0_contracts::external_api::ExternalApiExecuteResponse> {
        Err(Error::Custom("noop web client".into()))
    }
}

pub struct RespondingWebClientPort<F>(pub F);

#[async_trait::async_trait]
impl<F> WebClientPort for RespondingWebClientPort<F>
where
    F: Fn(vrcx_0_contracts::VrchatRequest) -> Result<vrcx_0_contracts::VrchatResponse>
        + Send
        + Sync,
{
    fn save_cookies(&self) {}
    fn proxy_url(&self) -> Option<String> {
        None
    }
    async fn fetch_image(&self, url: &str) -> Result<Vec<u8>> {
        NoopWebClientPort.fetch_image(url).await
    }
    fn realtime_connection_options(&self) -> vrcx_0_contracts::RealtimeConnectionOptions {
        NoopWebClientPort.realtime_connection_options()
    }
    fn clear_cookies(&self) {}
    fn clear_cookies_everywhere(&self) {}
    fn clear_auth_cookies(&self) {}
    fn cookie_diagnostics(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
    fn auth_cookie_value(&self) -> Option<String> {
        None
    }
    fn get_cookies(&self) -> String {
        String::new()
    }
    fn set_cookies(&self, b64: &str) -> Result<()> {
        NoopWebClientPort.set_cookies(b64)
    }
    async fn execute(&self, request: vrcx_0_contracts::WebExecuteRequest) -> Result<(i32, String)> {
        NoopWebClientPort.execute(request).await
    }
    async fn execute_external(
        &self,
        request: vrcx_0_contracts::external_api::ExternalWebExecuteRequest,
    ) -> Result<(i32, String)> {
        NoopWebClientPort.execute_external(request).await
    }
    async fn execute_api(
        &self,
        input: vrcx_0_contracts::VrchatRequest,
        _scope: vrcx_0_contracts::VrchatScope,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        (self.0)(input)
    }
    fn vrchat_config_snapshot(&self, _endpoint: &str) -> Option<vrcx_0_contracts::VrchatResponse> {
        None
    }
    fn clear_vrchat_config_snapshot(&self) {}
    async fn fetch_realtime_auth_token(
        &self,
        endpoint: &str,
    ) -> Result<vrcx_0_contracts::RealtimeAuthTokenFetch> {
        NoopWebClientPort.fetch_realtime_auth_token(endpoint).await
    }
    async fn execute_external_api(
        &self,
        input: vrcx_0_contracts::external_api::ExternalHttpRequestInput,
        scope: vrcx_0_contracts::external_api::ExternalApiScope,
    ) -> Result<vrcx_0_contracts::external_api::ExternalApiExecuteResponse> {
        NoopWebClientPort.execute_external_api(input, scope).await
    }
    async fn execute_external_api_limited(
        &self,
        input: vrcx_0_contracts::external_api::ExternalHttpRequestInput,
        scope: vrcx_0_contracts::external_api::ExternalApiScope,
        max_response_bytes: usize,
    ) -> Result<vrcx_0_contracts::external_api::ExternalApiExecuteResponse> {
        NoopWebClientPort
            .execute_external_api_limited(input, scope, max_response_bytes)
            .await
    }
}

#[derive(Default)]
pub struct MemoryCookieWebClientPort {
    cookies: Mutex<String>,
}

#[async_trait::async_trait]
impl WebClientPort for MemoryCookieWebClientPort {
    fn save_cookies(&self) {}
    fn proxy_url(&self) -> Option<String> {
        None
    }
    async fn fetch_image(&self, _url: &str) -> Result<Vec<u8>> {
        Err(Error::Custom("memory cookie web client".into()))
    }
    fn realtime_connection_options(&self) -> vrcx_0_contracts::RealtimeConnectionOptions {
        vrcx_0_contracts::RealtimeConnectionOptions {
            origin: String::new(),
            proxy_url: None,
        }
    }
    fn clear_cookies(&self) {
        self.cookies.lock().expect("memory cookie lock").clear();
    }
    fn clear_cookies_everywhere(&self) {
        self.clear_cookies();
    }
    fn clear_auth_cookies(&self) {
        self.clear_cookies();
    }
    fn cookie_diagnostics(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
    fn auth_cookie_value(&self) -> Option<String> {
        None
    }
    fn get_cookies(&self) -> String {
        self.cookies.lock().expect("memory cookie lock").clone()
    }
    fn set_cookies(&self, b64: &str) -> Result<()> {
        *self.cookies.lock().expect("memory cookie lock") = b64.to_string();
        Ok(())
    }
    async fn execute(
        &self,
        _request: vrcx_0_contracts::WebExecuteRequest,
    ) -> Result<(i32, String)> {
        Err(Error::Custom("memory cookie web client".into()))
    }
    async fn execute_external(
        &self,
        _request: vrcx_0_contracts::external_api::ExternalWebExecuteRequest,
    ) -> Result<(i32, String)> {
        Err(Error::Custom("memory cookie web client".into()))
    }
    async fn execute_api(
        &self,
        _input: vrcx_0_contracts::VrchatRequest,
        _scope: vrcx_0_contracts::VrchatScope,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        Err(Error::Custom("memory cookie web client".into()))
    }
    fn vrchat_config_snapshot(&self, _endpoint: &str) -> Option<vrcx_0_contracts::VrchatResponse> {
        None
    }
    fn clear_vrchat_config_snapshot(&self) {}
    async fn fetch_realtime_auth_token(
        &self,
        _endpoint: &str,
    ) -> Result<vrcx_0_contracts::RealtimeAuthTokenFetch> {
        Err(Error::Custom("memory cookie web client".into()))
    }
    async fn execute_external_api(
        &self,
        _input: vrcx_0_contracts::external_api::ExternalHttpRequestInput,
        _scope: vrcx_0_contracts::external_api::ExternalApiScope,
    ) -> Result<vrcx_0_contracts::external_api::ExternalApiExecuteResponse> {
        Err(Error::Custom("memory cookie web client".into()))
    }
    async fn execute_external_api_limited(
        &self,
        _input: vrcx_0_contracts::external_api::ExternalHttpRequestInput,
        _scope: vrcx_0_contracts::external_api::ExternalApiScope,
        _max_response_bytes: usize,
    ) -> Result<vrcx_0_contracts::external_api::ExternalApiExecuteResponse> {
        Err(Error::Custom("memory cookie web client".into()))
    }
}

#[derive(Default)]
pub struct NoopImageCachePort;

#[async_trait::async_trait]
impl ImageCachePort for NoopImageCachePort {
    async fn get_image(&self, _url: &str, _file_id: &str, _version: &str) -> Result<String> {
        Err(Error::Custom("noop image cache".into()))
    }
    async fn save_image_to_file(&self, _url: &str, _path: &str) -> Result<()> {
        Err(Error::Custom("noop image cache".into()))
    }
    async fn save_ugc_image_to_file(
        &self,
        _url: &str,
        _ugc_folder_path: &str,
        _category: vrcx_0_contracts::UgcCategory,
        _month_folder: &str,
        _file_name: &str,
    ) -> Result<String> {
        Err(Error::Custom("noop image cache".into()))
    }
}

#[derive(Clone, Default)]
pub struct MemoryFileCachePort {
    files: Arc<Mutex<HashMap<String, vrcx_0_contracts::FileMetadataOutput>>>,
    resolve_calls: Arc<CallRecorder<String>>,
}

impl MemoryFileCachePort {
    pub fn insert(&self, file: vrcx_0_contracts::FileMetadataOutput) {
        self.files
            .lock()
            .expect("memory file cache lock")
            .insert(file.id.clone(), file);
    }

    pub fn resolve_calls(&self) -> Vec<String> {
        self.resolve_calls.snapshot()
    }
}

#[async_trait::async_trait]
impl crate::FileCachePort for MemoryFileCachePort {
    async fn resolve(
        &self,
        _endpoint: &str,
        file_id: &str,
    ) -> Option<vrcx_0_contracts::FileMetadataOutput> {
        self.resolve_calls.record(file_id.to_string());
        self.files
            .lock()
            .expect("memory file cache lock")
            .get(file_id)
            .cloned()
    }
}

#[derive(Default)]
pub struct NoopWorldCachePort;

#[async_trait::async_trait]
impl WorldCachePort for NoopWorldCachePort {
    fn clear_working(&self) {}
    fn get_name(&self, _world_id: &str) -> Option<String> {
        None
    }
    fn get_summary(&self, _world_id: &str) -> Result<Option<vrcx_0_contracts::WorldSummaryOutput>> {
        Ok(None)
    }
    fn get_cached_card_payload(&self, _world_id: &str) -> Option<serde_json::Value> {
        None
    }
    fn search_summaries(
        &self,
        _query: &str,
        _limit: i64,
    ) -> Result<Vec<vrcx_0_contracts::WorldSummaryOutput>> {
        Ok(Vec::new())
    }
    fn hydrate_from_payload(&self, _world_value: &serde_json::Value) -> Option<String> {
        None
    }
    fn hydrate_summary_from_payload(
        &self,
        _world_value: &serde_json::Value,
    ) -> Option<vrcx_0_contracts::WorldSummaryOutput> {
        None
    }
    fn store_from_payload(&self, _world_value: &serde_json::Value) -> Result<Option<String>> {
        Ok(None)
    }
    fn hydrate_favorite_payloads(
        &self,
        world_values: &[serde_json::Value],
    ) -> Vec<Option<serde_json::Value>> {
        vec![None; world_values.len()]
    }
    async fn resolve_name(&self, _endpoint: &str, _world_id: &str) -> Option<String> {
        None
    }
    async fn resolve_summary(
        &self,
        _endpoint: &str,
        _world_id: &str,
    ) -> Option<vrcx_0_contracts::WorldSummaryOutput> {
        None
    }
    async fn resolve_image_url(&self, _endpoint: &str, _world_id: &str) -> Option<String> {
        None
    }
    async fn get(
        &self,
        _endpoint: &str,
        _world_id: &str,
        _force: bool,
        _full: bool,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        Err(Error::Custom("noop world cache".into()))
    }
    fn hydrate_response(&self, _response: &vrcx_0_contracts::VrchatResponse) {}
}

#[derive(Clone, Default)]
pub struct MemoryWorldCachePort {
    worlds: Arc<Mutex<HashMap<String, serde_json::Value>>>,
}

impl MemoryWorldCachePort {
    pub fn insert(&self, world: serde_json::Value) {
        let Some(id) = world.get("id").and_then(serde_json::Value::as_str) else {
            return;
        };
        self.worlds
            .lock()
            .expect("memory world cache lock")
            .insert(id.to_string(), world);
    }

    fn world(&self, world_id: &str) -> Option<serde_json::Value> {
        self.worlds
            .lock()
            .expect("memory world cache lock")
            .get(world_id)
            .cloned()
    }

    fn summary(&self, world_id: &str) -> Option<vrcx_0_contracts::WorldSummaryOutput> {
        let world = self.world(world_id)?;
        let string = |key: &str| {
            world
                .get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Some(vrcx_0_contracts::WorldSummaryOutput {
            id: string("id"),
            author_id: string("authorId"),
            author_name: string("authorName"),
            created_at: string("createdAt").into(),
            description: string("description"),
            image_url: string("imageUrl"),
            name: string("name"),
            release_status: string("releaseStatus").into(),
            thumbnail_image_url: string("thumbnailImageUrl"),
            updated_at: string("updatedAt").into(),
            version: world
                .get("version")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or_default(),
        })
    }
}

#[async_trait::async_trait]
impl WorldCachePort for MemoryWorldCachePort {
    fn clear_working(&self) {}
    fn get_name(&self, world_id: &str) -> Option<String> {
        self.world(world_id)?
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned)
    }
    fn get_summary(&self, world_id: &str) -> Result<Option<vrcx_0_contracts::WorldSummaryOutput>> {
        Ok(self.summary(world_id))
    }
    fn get_cached_card_payload(&self, world_id: &str) -> Option<serde_json::Value> {
        self.world(world_id)
    }
    fn search_summaries(
        &self,
        _query: &str,
        _limit: i64,
    ) -> Result<Vec<vrcx_0_contracts::WorldSummaryOutput>> {
        Ok(Vec::new())
    }
    fn hydrate_from_payload(&self, world_value: &serde_json::Value) -> Option<String> {
        self.insert(world_value.clone());
        world_value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned)
    }
    fn store_from_payload(&self, world_value: &serde_json::Value) -> Result<Option<String>> {
        Ok(WorldCachePort::hydrate_from_payload(self, world_value))
    }
    fn hydrate_summary_from_payload(
        &self,
        world_value: &serde_json::Value,
    ) -> Option<vrcx_0_contracts::WorldSummaryOutput> {
        self.insert(world_value.clone());
        let world_id = world_value.get("id").and_then(serde_json::Value::as_str)?;
        self.summary(world_id)
    }
    fn hydrate_favorite_payloads(
        &self,
        world_values: &[serde_json::Value],
    ) -> Vec<Option<serde_json::Value>> {
        world_values
            .iter()
            .map(|world| {
                let mut card = world.clone();
                if let Some(card) = card.as_object_mut() {
                    card.remove("unityPackages");
                    card.remove("instances");
                }
                self.insert(card.clone());
                Some(card)
            })
            .collect()
    }
    async fn resolve_name(&self, _endpoint: &str, world_id: &str) -> Option<String> {
        self.get_name(world_id)
    }
    async fn resolve_summary(
        &self,
        _endpoint: &str,
        world_id: &str,
    ) -> Option<vrcx_0_contracts::WorldSummaryOutput> {
        self.summary(world_id)
    }
    async fn resolve_image_url(&self, _endpoint: &str, world_id: &str) -> Option<String> {
        self.world(world_id)?
            .get("imageUrl")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned)
    }
    async fn get(
        &self,
        _endpoint: &str,
        world_id: &str,
        _force: bool,
        _full: bool,
    ) -> Result<vrcx_0_contracts::VrchatResponse> {
        let world = self
            .world(world_id)
            .ok_or_else(|| Error::Custom("memory world cache miss".into()))?;
        Ok(vrcx_0_contracts::VrchatResponse {
            status: 200,
            data: world.to_string(),
        })
    }
    fn hydrate_response(&self, response: &vrcx_0_contracts::VrchatResponse) {
        if let Ok(world) = serde_json::from_str(&response.data) {
            self.insert(world);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct NoopAvatarCachePort;

#[async_trait::async_trait]
impl crate::AvatarCachePort for NoopAvatarCachePort {
    fn invalidate(&self, _user_id: &str, _endpoint: &str, _avatar_id: &str) {}
    fn get_summary(
        &self,
        _user_id: &str,
        _endpoint: &str,
        _avatar_id: &str,
    ) -> Result<Option<vrcx_0_contracts::AvatarCacheOutput>> {
        Ok(None)
    }
    fn find_by_image_url(
        &self,
        _user_id: &str,
        _endpoint: &str,
        _image_url: &str,
    ) -> Result<Option<Arc<serde_json::Value>>> {
        Ok(None)
    }
    fn hydrate_from_payload(
        &self,
        _user_id: &str,
        _endpoint: &str,
        avatar: serde_json::Value,
    ) -> Option<Arc<serde_json::Value>> {
        Some(Arc::new(avatar))
    }
    fn existing_summary_ids(&self, _avatar_ids: &[String]) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
    fn store_summaries(
        &self,
        _user_id: &str,
        _endpoint: &str,
        entries: Vec<vrcx_0_contracts::CacheEntityInput>,
    ) -> Result<u32> {
        Ok(u32::try_from(entries.len()).unwrap_or(u32::MAX))
    }
    async fn resolve(
        &self,
        _user_id: &str,
        _endpoint: &str,
        _avatar_id: &str,
        _full: bool,
        _fresh: bool,
    ) -> Result<Option<Arc<serde_json::Value>>> {
        Ok(None)
    }
}

#[derive(Clone, Default)]
pub struct MemoryConfigStore {
    values: Arc<Mutex<HashMap<String, String>>>,
    fail_reads: Arc<AtomicBool>,
    fail_writes: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
}

impl MemoryConfigStore {
    pub fn entries(&self) -> Vec<(String, String)> {
        self.values
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }

    pub fn set_fail_reads(&self, fail: bool) {
        self.fail_reads.store(fail, Ordering::Relaxed);
    }

    pub fn set_fail_writes(&self, fail: bool) {
        self.fail_writes.store(fail, Ordering::Relaxed);
    }

    fn check_read(&self) -> Result<()> {
        if self.fail_reads.load(Ordering::Relaxed) {
            return Err(Error::Custom("memory config read failure".into()));
        }
        Ok(())
    }

    fn write_raw(&self, key: &str, value: String) -> Result<()> {
        if self.fail_writes.load(Ordering::Relaxed) {
            return Err(Error::Custom("memory config write failure".into()));
        }
        self.values
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(resolve_config_key(key), value);
        self.generation.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }
}

fn parse_memory_config_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        other => serde_json::from_str::<bool>(other).ok().or_else(|| {
            serde_json::from_str::<String>(value)
                .ok()
                .and_then(|inner| parse_memory_config_bool(&inner))
        }),
    }
}

impl ConfigStore for MemoryConfigStore {
    fn get_raw(&self, key: &str) -> Result<Option<String>> {
        self.check_read()?;
        Ok(self
            .values
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&resolve_config_key(key))
            .cloned())
    }

    fn get_bool(&self, key: &str, default: bool) -> Result<bool> {
        Ok(self.get_raw(key)?.map_or(default, |value| {
            parse_memory_config_bool(&value).unwrap_or(default)
        }))
    }

    fn get_string(&self, key: &str, default: &str) -> Result<String> {
        Ok(self.get_raw(key)?.unwrap_or_else(|| default.to_string()))
    }

    fn get_json(&self, key: &str, default: Value) -> Result<Value> {
        let Some(value) = self.get_raw(key)? else {
            return Ok(default);
        };
        Ok(serde_json::from_str(&value).unwrap_or(default))
    }

    fn set_bool(&self, key: &str, value: bool) -> Result<()> {
        self.write_raw(key, if value { "true" } else { "false" }.to_string())
    }

    fn set_string(&self, key: &str, value: &str) -> Result<()> {
        self.write_raw(key, value.to_string())
    }

    fn set_json(&self, key: &str, value: &Value) -> Result<()> {
        self.write_raw(key, value.to_string())
    }

    fn remove(&self, key: &str) -> Result<()> {
        if self.fail_writes.load(Ordering::Relaxed) {
            return Err(Error::Custom("memory config write failure".into()));
        }
        self.values
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&resolve_config_key(key));
        self.generation.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    fn write_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DiscardTaskExecutor;

struct FinishedTaskHandle;

impl RuntimeTaskExecutor for DiscardTaskExecutor {
    fn spawn(&self, _task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        Box::new(FinishedTaskHandle)
    }
}

impl RuntimeTaskHandle for FinishedTaskHandle {
    fn abort(&self) {}

    fn is_finished(&self) -> bool {
        true
    }

    fn join_or_abort(&mut self, _timeout: Duration) {}
}

#[derive(Clone, Debug, Default)]
pub struct CountingTaskExecutor {
    spawned: Arc<AtomicUsize>,
}

impl CountingTaskExecutor {
    pub fn spawned(&self) -> usize {
        self.spawned.load(Ordering::Acquire)
    }
}

struct PendingTaskHandle {
    finished: bool,
}

impl RuntimeTaskExecutor for CountingTaskExecutor {
    fn spawn(&self, _task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        self.spawned.fetch_add(1, Ordering::AcqRel);
        Box::new(PendingTaskHandle { finished: false })
    }
}

impl RuntimeTaskHandle for PendingTaskHandle {
    fn abort(&self) {}

    fn is_finished(&self) -> bool {
        self.finished
    }

    fn join_or_abort(&mut self, _timeout: Duration) {
        self.finished = true;
    }
}
