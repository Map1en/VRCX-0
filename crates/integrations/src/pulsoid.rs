use std::future::Future;
use std::time::Duration;

use futures_util::StreamExt;
use serde::Deserialize;
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::{Error as TungsteniteError, Message};
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

pub const PULSOID_CLIENT_ID: &str = "fcf6ad30-9b45-418d-9b8b-30c3e64c7331";
const PULSOID_DEVICE_AUTHORIZATION_ENDPOINT: &str =
    "https://pulsoid.net/oauth2/device_authorization";
const PULSOID_TOKEN_ENDPOINT: &str = "https://pulsoid.net/oauth2/token";
const PULSOID_DEVICE_CODE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const PULSOID_REALTIME_ENDPOINT: &str = "wss://dev.pulsoid.net/api/v1/data/real_time";
const PULSOID_SCOPE: &str = "data:heart_rate:read";
const PULSOID_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const PULSOID_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const PULSOID_MIN_POLL_INTERVAL: Duration = Duration::from_secs(1);
const PULSOID_SLOW_DOWN_STEP: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum PulsoidError {
    #[error("pulsoid rejected the access token")]
    Unauthorized,
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PulsoidDeviceAuthorization {
    pub device_code: String,
    pub verification_url: String,
    pub expires_in: Duration,
    pub interval: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PulsoidTokenPoll {
    Pending,
    SlowDown,
    Granted(String),
    Denied,
    Expired,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PulsoidSignIn {
    Granted(String),
    Denied,
    Expired,
    Failed(String),
    Superseded,
}

pub async fn wait_for_pulsoid_token<Poll, PollFuture>(
    mut interval: Duration,
    deadline: Instant,
    wake: &Notify,
    is_current: impl Fn() -> bool,
    mut poll: Poll,
) -> PulsoidSignIn
where
    Poll: FnMut() -> PollFuture,
    PollFuture: Future<Output = Result<PulsoidTokenPoll, String>>,
{
    loop {
        let now = Instant::now();
        if now >= deadline {
            return PulsoidSignIn::Expired;
        }
        let woken = wake.notified();
        if !is_current() {
            return PulsoidSignIn::Superseded;
        }
        tokio::select! {
            () = tokio::time::sleep(interval.min(deadline - now)) => {}
            () = woken => {}
        }
        if !is_current() {
            return PulsoidSignIn::Superseded;
        }
        if Instant::now() >= deadline {
            return PulsoidSignIn::Expired;
        }
        let result = poll().await;
        if !is_current() {
            return PulsoidSignIn::Superseded;
        }
        match result {
            Ok(PulsoidTokenPoll::Pending) => {}
            Ok(PulsoidTokenPoll::SlowDown) => interval += PULSOID_SLOW_DOWN_STEP,
            Ok(PulsoidTokenPoll::Granted(token)) => return PulsoidSignIn::Granted(token),
            Ok(PulsoidTokenPoll::Denied) => return PulsoidSignIn::Denied,
            Ok(PulsoidTokenPoll::Expired) => return PulsoidSignIn::Expired,
            Ok(PulsoidTokenPoll::Failed(reason)) => return PulsoidSignIn::Failed(reason),
            Err(reason) => tracing::warn!(reason, "pulsoid sign-in poll failed; retrying"),
        }
    }
}

pub struct PulsoidAuthClient {
    http: reqwest::Client,
}

impl PulsoidAuthClient {
    pub fn new() -> Result<Self, String> {
        reqwest::Client::builder()
            .timeout(PULSOID_REQUEST_TIMEOUT)
            .build()
            .map(|http| Self { http })
            .map_err(|error| format!("pulsoid client failed: {error}"))
    }

    pub async fn request_device_authorization(&self) -> Result<PulsoidDeviceAuthorization, String> {
        let (status, body) = self
            .post_form(
                PULSOID_DEVICE_AUTHORIZATION_ENDPOINT,
                &[("client_id", PULSOID_CLIENT_ID), ("scope", PULSOID_SCOPE)],
            )
            .await?;
        interpret_device_authorization(status, &body)
    }

    pub async fn poll_device_token(&self, device_code: &str) -> Result<PulsoidTokenPoll, String> {
        let (status, body) = self
            .post_form(
                PULSOID_TOKEN_ENDPOINT,
                &[
                    ("grant_type", PULSOID_DEVICE_CODE_GRANT),
                    ("device_code", device_code),
                    ("client_id", PULSOID_CLIENT_ID),
                ],
            )
            .await?;
        if status >= 500 {
            return Err(format!("pulsoid token returned HTTP {status}"));
        }
        Ok(interpret_token_poll(status, &body))
    }

    async fn post_form(
        &self,
        endpoint: &str,
        fields: &[(&str, &str)],
    ) -> Result<(u16, String), String> {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(fields)
            .finish();
        let response = self
            .http
            .post(endpoint)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .send()
            .await
            .map_err(|error| format!("pulsoid request failed: {error}"))?;
        let status = response.status().as_u16();
        let body = response
            .text()
            .await
            .map_err(|error| format!("pulsoid response unreadable: {error}"))?;
        Ok((status, body))
    }
}

#[derive(Deserialize)]
struct DeviceAuthorizationResponse {
    device_code: String,
    verification_uri_complete: String,
    expires_in: u64,
    interval: Option<u64>,
}

fn interpret_device_authorization(
    status: u16,
    body: &str,
) -> Result<PulsoidDeviceAuthorization, String> {
    if !(200..300).contains(&status) {
        return Err(format!(
            "pulsoid device authorization returned HTTP {status}: {}",
            body.trim()
        ));
    }
    let response: DeviceAuthorizationResponse = serde_json::from_str(body)
        .map_err(|error| format!("pulsoid device authorization is invalid: {error}"))?;
    Ok(PulsoidDeviceAuthorization {
        device_code: response.device_code,
        verification_url: response.verification_uri_complete,
        expires_in: Duration::from_secs(response.expires_in),
        interval: Duration::from_secs(response.interval.unwrap_or(0))
            .max(PULSOID_MIN_POLL_INTERVAL),
    })
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

fn interpret_token_poll(status: u16, body: &str) -> PulsoidTokenPoll {
    let Ok(response) = serde_json::from_str::<TokenResponse>(body) else {
        return PulsoidTokenPoll::Failed(format!("pulsoid token returned HTTP {status}"));
    };
    if (200..300).contains(&status) {
        return match response
            .access_token
            .filter(|token| !token.trim().is_empty())
        {
            Some(token) => PulsoidTokenPoll::Granted(token),
            None => PulsoidTokenPoll::Failed("pulsoid token response has no token".into()),
        };
    }
    match response.error.as_deref() {
        Some("authorization_pending") => PulsoidTokenPoll::Pending,
        Some("slow_down") => PulsoidTokenPoll::SlowDown,
        Some("expired_token") => PulsoidTokenPoll::Expired,
        Some("access_denied") => PulsoidTokenPoll::Denied,
        Some("invalid_grant")
            if response
                .error_description
                .as_deref()
                .is_some_and(|description| description.contains("didn't grant")) =>
        {
            PulsoidTokenPoll::Denied
        }
        Some(error) => PulsoidTokenPoll::Failed(match response.error_description {
            Some(description) => format!("{error}: {description}"),
            None => error.to_string(),
        }),
        None => PulsoidTokenPoll::Failed(format!("pulsoid token returned HTTP {status}")),
    }
}

pub struct PulsoidLink {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl PulsoidLink {
    pub async fn connect(token: &str) -> Result<Self, PulsoidError> {
        let mut request = PULSOID_REALTIME_ENDPOINT
            .into_client_request()
            .map_err(|error| PulsoidError::Failed(error.to_string()))?;
        let authorization = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| PulsoidError::Unauthorized)?;
        request.headers_mut().insert(AUTHORIZATION, authorization);
        let connected = tokio::time::timeout(PULSOID_CONNECT_TIMEOUT, connect_async(request))
            .await
            .map_err(|_| PulsoidError::Failed("pulsoid connection timed out".into()))?;
        match connected {
            Ok((stream, _)) => Ok(Self { stream }),
            Err(TungsteniteError::Http(response))
                if matches!(
                    response.status(),
                    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
                ) =>
            {
                Err(PulsoidError::Unauthorized)
            }
            Err(error) => Err(PulsoidError::Failed(error.to_string())),
        }
    }

    pub async fn next_bpm(&mut self) -> Option<u16> {
        loop {
            match self.stream.next().await? {
                Ok(Message::Text(text)) => {
                    if let Some(bpm) = parse_pulsoid_message(&text) {
                        return Some(bpm);
                    }
                }
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    pub async fn close(mut self) {
        let _ = self.stream.close(None).await;
    }
}

#[derive(Deserialize)]
struct PulsoidMessage {
    data: PulsoidData,
}

#[derive(Deserialize)]
struct PulsoidData {
    heart_rate: u16,
}

fn parse_pulsoid_message(text: &str) -> Option<u16> {
    serde_json::from_str::<PulsoidMessage>(text)
        .ok()
        .map(|message| message.data.heart_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_heart_rate_from_a_realtime_message() {
        assert_eq!(
            parse_pulsoid_message(r#"{"measured_at":1625310655000,"data":{"heart_rate":67}}"#),
            Some(67)
        );
    }

    #[test]
    fn ignores_messages_without_a_heart_rate() {
        assert_eq!(parse_pulsoid_message(r#"{"data":{}}"#), None);
        assert_eq!(parse_pulsoid_message("not json"), None);
    }

    #[test]
    fn device_authorization_opens_the_prefilled_consent_page() {
        let authorization = interpret_device_authorization(
            200,
            r#"{"device_code":"dc","user_code":"uc","verification_uri":"https://pulsoid.net/oauth2/device_authorization_consent","verification_uri_complete":"https://pulsoid.net/oauth2/device_authorization_consent?user_code=uc","expires_in":900,"interval":3}"#,
        )
        .unwrap();

        assert_eq!(
            authorization,
            PulsoidDeviceAuthorization {
                device_code: "dc".into(),
                verification_url:
                    "https://pulsoid.net/oauth2/device_authorization_consent?user_code=uc".into(),
                expires_in: Duration::from_secs(900),
                interval: Duration::from_secs(3),
            }
        );
    }

    type PollResult = Result<PulsoidTokenPoll, String>;
    type PollLog = std::sync::Arc<std::sync::Mutex<Vec<Instant>>>;

    fn scripted(
        responses: Vec<PollResult>,
    ) -> (PollLog, impl FnMut() -> std::future::Ready<PollResult>) {
        let polled_at = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut responses = std::collections::VecDeque::from(responses);
        let record = std::sync::Arc::clone(&polled_at);
        let poll = move || {
            record.lock().unwrap().push(Instant::now());
            std::future::ready(
                responses
                    .pop_front()
                    .unwrap_or_else(|| Err("no more responses".into())),
            )
        };
        (polled_at, poll)
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_keeps_polling_through_pending_errors_and_slow_down_until_granted() {
        let started = Instant::now();
        let (polled_at, poll) = scripted(vec![
            Ok(PulsoidTokenPoll::Pending),
            Err("network".into()),
            Ok(PulsoidTokenPoll::SlowDown),
            Ok(PulsoidTokenPoll::Granted("tok".into())),
        ]);

        let outcome = wait_for_pulsoid_token(
            Duration::from_secs(3),
            started + Duration::from_secs(900),
            &Notify::new(),
            || true,
            poll,
        )
        .await;

        assert_eq!(outcome, PulsoidSignIn::Granted("tok".into()));
        let offsets: Vec<u64> = polled_at
            .lock()
            .unwrap()
            .iter()
            .map(|at| (*at - started).as_secs())
            .collect();
        assert_eq!(offsets, vec![3, 6, 9, 17]);
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_stops_at_the_deadline() {
        let started = Instant::now();
        let (polled_at, poll) = scripted(vec![
            Ok(PulsoidTokenPoll::Pending),
            Ok(PulsoidTokenPoll::Pending),
            Ok(PulsoidTokenPoll::Pending),
        ]);

        let outcome = wait_for_pulsoid_token(
            Duration::from_secs(3),
            started + Duration::from_secs(7),
            &Notify::new(),
            || true,
            poll,
        )
        .await;

        assert_eq!(outcome, PulsoidSignIn::Expired);
        assert_eq!(polled_at.lock().unwrap().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn cancelling_sign_in_returns_without_polling() {
        let started = Instant::now();
        let (polled_at, poll) = scripted(vec![Ok(PulsoidTokenPoll::Pending)]);
        let wake = std::sync::Arc::new(Notify::new());
        let current = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let task = {
            let wake = std::sync::Arc::clone(&wake);
            let current = std::sync::Arc::clone(&current);
            tokio::spawn(async move {
                wait_for_pulsoid_token(
                    Duration::from_secs(60),
                    started + Duration::from_secs(900),
                    &wake,
                    || current.load(std::sync::atomic::Ordering::SeqCst),
                    poll,
                )
                .await
            })
        };
        tokio::time::sleep(Duration::from_secs(1)).await;
        current.store(false, std::sync::atomic::Ordering::SeqCst);
        wake.notify_waiters();

        assert_eq!(task.await.unwrap(), PulsoidSignIn::Superseded);
        assert!(polled_at.lock().unwrap().is_empty());
    }

    #[test]
    fn device_authorization_rejection_is_an_error() {
        assert!(interpret_device_authorization(400, r#"{"error":"invalid_client"}"#).is_err());
    }

    #[test]
    fn token_poll_reads_every_documented_outcome() {
        assert_eq!(
            interpret_token_poll(
                200,
                r#"{"access_token":"tok","expires_in":315360000,"token_type":"bearer"}"#
            ),
            PulsoidTokenPoll::Granted("tok".into())
        );
        assert_eq!(
            interpret_token_poll(
                400,
                r#"{"error":"authorization_pending","error_description":null}"#
            ),
            PulsoidTokenPoll::Pending
        );
        assert_eq!(
            interpret_token_poll(400, r#"{"error":"slow_down"}"#),
            PulsoidTokenPoll::SlowDown
        );
        assert_eq!(
            interpret_token_poll(400, r#"{"error":"expired_token"}"#),
            PulsoidTokenPoll::Expired
        );
        assert_eq!(
            interpret_token_poll(
                400,
                r#"{"error":"invalid_grant","error_description":"user didn't grant access"}"#
            ),
            PulsoidTokenPoll::Denied
        );
        assert_eq!(
            interpret_token_poll(
                400,
                r#"{"error":"invalid_grant","error_description":"access token already issued"}"#
            ),
            PulsoidTokenPoll::Failed("invalid_grant: access token already issued".into())
        );
        assert!(matches!(
            interpret_token_poll(400, "<html>bad request</html>"),
            PulsoidTokenPoll::Failed(_)
        ));
    }
}
