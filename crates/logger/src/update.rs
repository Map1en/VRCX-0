use std::collections::hash_map::RandomState;
use std::future::Future;
use std::hash::BuildHasher;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use semver::Version;
use serde::Deserialize;
use vrcx_0_logger_protocol::wire::UpdateCheck;

use crate::app::{now_unix, LOGGER_VERSION};
use crate::runtime::lock;

const MANIFEST_URL: &str =
    "https://github.com/Map1en/VRCX-0/releases/latest/download/vrcx-0-logger.json";
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_JITTER_SECS: u64 = 5 * 60;
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Deserialize)]
struct Manifest {
    version: String,
}

#[derive(Default)]
struct CheckState {
    latest: Option<UpdateCheck>,
    announced: Option<Version>,
}

pub struct UpdateChecker {
    current: Version,
    state: Mutex<CheckState>,
}

impl UpdateChecker {
    pub fn new(current: &str) -> Self {
        Self {
            current: Version::parse(current).unwrap_or_else(|_| Version::new(0, 0, 0)),
            state: Mutex::default(),
        }
    }

    pub fn latest(&self) -> Option<UpdateCheck> {
        lock(&self.state).latest.clone()
    }

    fn apply(&self, fetched: Result<String, String>, now: i64) -> Option<Version> {
        let remote = match fetched.and_then(|body| parse_manifest(&body)) {
            Ok(remote) => remote,
            Err(error) => {
                tracing::debug!(error = %error, "recorder update check failed");
                return None;
            }
        };
        let mut state = lock(&self.state);
        state.latest = Some(UpdateCheck {
            latest_version: remote.to_string(),
            update_available: remote > self.current,
            checked_at: now,
        });
        if remote > *state.announced.as_ref().unwrap_or(&self.current) {
            state.announced = Some(remote.clone());
            Some(remote)
        } else {
            None
        }
    }

    pub fn spawn<F, Fut, N>(self: &Arc<Self>, fetch: F, on_new_version: N)
    where
        F: Fn() -> Fut + Send + 'static,
        Fut: Future<Output = Result<String, String>> + Send,
        N: Fn(&str) + Send + 'static,
    {
        let checker = self.clone();
        tokio::spawn(async move {
            loop {
                if let Some(version) = checker.apply(fetch().await, now_unix()) {
                    let version = version.to_string();
                    tracing::info!(
                        version = %version,
                        current = LOGGER_VERSION,
                        "a newer recorder version is available"
                    );
                    on_new_version(&version);
                }
                tokio::time::sleep(CHECK_INTERVAL + jitter()).await;
            }
        });
    }
}

fn parse_manifest(body: &str) -> Result<Version, String> {
    let manifest: Manifest =
        serde_json::from_str(body).map_err(|error| format!("manifest: {error}"))?;
    Version::parse(manifest.version.trim()).map_err(|error| format!("manifest version: {error}"))
}

fn jitter() -> Duration {
    Duration::from_secs(RandomState::new().hash_one(now_unix()) % MAX_JITTER_SECS)
}

pub fn manifest_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .user_agent(format!("vrcx-0-logger/{LOGGER_VERSION}"))
        .build()
        .map_err(|error| format!("update check client: {error}"))
}

pub async fn fetch_manifest(client: reqwest::Client) -> Result<String, String> {
    client
        .get(MANIFEST_URL)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.to_string())?
        .text()
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use vrcx_0_logger_protocol::wire::WebhookFormat;

    use super::*;
    use crate::test_support::{fresh_app, webhook_receiver, Desktop};

    fn manifest(version: &str) -> Result<String, String> {
        Ok(format!(
            r#"{{ "version": "{version}", "fingerprint": "sha256:00", "releaseTag": "v{version}" }}"#
        ))
    }

    fn available(checker: &UpdateChecker) -> Option<(String, bool)> {
        checker
            .latest()
            .map(|check| (check.latest_version, check.update_available))
    }

    #[test]
    fn only_a_strictly_newer_release_counts_as_an_update() {
        let checker = UpdateChecker::new("2.36.0");

        checker.apply(manifest("2.40.0"), 1);
        assert_eq!(available(&checker), Some(("2.40.0".into(), true)));

        checker.apply(manifest("2.36.0"), 2);
        assert_eq!(available(&checker), Some(("2.36.0".into(), false)));

        checker.apply(manifest("2.35.1"), 3);
        assert_eq!(available(&checker), Some(("2.35.1".into(), false)));
    }

    #[test]
    fn a_local_beta_build_is_older_than_the_release_of_the_same_version() {
        let checker = UpdateChecker::new("2.37.0-beta.2");

        checker.apply(manifest("2.37.0"), 1);

        assert_eq!(available(&checker), Some(("2.37.0".into(), true)));
    }

    #[test]
    fn a_failed_check_keeps_the_last_successful_result() {
        let checker = UpdateChecker::new("2.36.0");
        assert_eq!(checker.latest(), None);
        checker.apply(manifest("2.40.0"), 10);

        checker.apply(Err("connection refused".into()), 20);
        checker.apply(Ok("<html>rate limited</html>".into()), 30);
        checker.apply(manifest("not a version"), 40);

        assert_eq!(
            checker.latest(),
            Some(UpdateCheck {
                latest_version: "2.40.0".into(),
                update_available: true,
                checked_at: 10,
            })
        );
    }

    #[test]
    fn each_newer_version_is_announced_once() {
        let checker = UpdateChecker::new("2.36.0");

        assert_eq!(checker.apply(manifest("2.36.0"), 1), None);
        assert_eq!(
            checker.apply(manifest("2.40.0"), 2),
            Some(Version::new(2, 40, 0))
        );
        assert_eq!(checker.apply(manifest("2.40.0"), 3), None);
        assert_eq!(
            checker.apply(manifest("2.41.0"), 4),
            Some(Version::new(2, 41, 0))
        );
        assert_eq!(checker.apply(manifest("2.40.0"), 5), None);
    }

    #[tokio::test]
    async fn a_disabled_check_never_asks_for_the_manifest() {
        let app = fresh_app();
        let requests = Arc::new(AtomicUsize::new(0));
        let counted = requests.clone();

        app.spawn_update_check(false, move || {
            counted.fetch_add(1, Ordering::SeqCst);
            async { manifest("9.0.0") }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;

        assert_eq!(requests.load(Ordering::SeqCst), 0);
        assert_eq!(Desktop::new(&app).status().await.update_check, None);
    }

    #[tokio::test]
    async fn a_newer_release_shows_in_the_status_and_sends_one_webhook() {
        let (base, mut inbox) = webhook_receiver().await;
        let app = fresh_app();
        let desktop = Desktop::new(&app);
        desktop
            .save_webhook(&format!("{base}/hook"), WebhookFormat::Text)
            .await;

        app.spawn_update_check(true, || async { manifest("9.0.0") });

        let message = tokio::time::timeout(Duration::from_secs(5), inbox.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(message.starts_with("VRCX-0 logger [update]"));
        assert!(message.contains("9.0.0"));
        let check = desktop.status().await.update_check.unwrap();
        assert_eq!(check.latest_version, "9.0.0");
        assert!(check.update_available);
    }
}
