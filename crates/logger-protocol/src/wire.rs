use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 2;
pub const MIN_CLIENT_PROTOCOL_VERSION: u32 = 1;
pub const CAPTURE_FORMAT_VERSION: u32 = 1;
pub const MAX_FRAMES_PAGE: u32 = 2000;
pub const PRESENCE_INTERVAL_SECS: u64 = 10;
pub const PRESENCE_TTL_SECS: u64 = 30;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerHello")
)]
#[serde(rename_all = "camelCase")]
pub struct HelloResponse {
    pub protocol_version: u32,
    pub min_client_protocol_version: u32,
    pub capture_format_version: u32,
    pub logger_version: String,
    pub server_time: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerSession")
)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum SessionState {
    #[default]
    NoCredentials,
    LoggingIn,
    Recording,
    Reconnecting,
    AwaitingTwoFactor {
        methods: Vec<String>,
    },
    LoginFailed {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerDeviceLogin")
)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DeviceLoginState {
    #[serde(rename_all = "camelCase")]
    Waiting {
        verification_url: String,
        expires_at: i64,
    },
    Expired,
    Failed {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerStatus")
)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
    pub logger_version: String,
    pub protocol_version: u32,
    pub started_at: i64,
    pub server_time: i64,
    pub session: SessionState,
    pub account_id: Option<String>,
    pub password_saved: bool,
    pub last_login_at: Option<i64>,
    pub last_error: Option<String>,
    pub storage_error: Option<String>,
    pub relogin_attempts: u32,
    pub connected_since: Option<i64>,
    pub last_snapshot_at: Option<i64>,
    pub unsynced_frames: u64,
    pub oldest_unsynced_at: Option<i64>,
    pub newest_unsynced_at: Option<i64>,
    pub last_pull_at: Option<i64>,
    pub desktop_present: bool,
    pub database_bytes: u64,
    pub available_bytes: Option<u64>,
    pub retention_bytes: Option<u64>,
    pub retention_days: Option<u32>,
    pub dropped_unsynced_frames: u64,
    pub dropped_after_password_change: u64,
    pub webhook_configured: bool,
    pub webhook_target: Option<String>,
    pub webhook_format: Option<WebhookFormat>,
    pub last_webhook_at: Option<i64>,
    pub last_webhook_ok: Option<bool>,
    #[serde(default)]
    pub device_login: Option<DeviceLoginState>,
    #[serde(default)]
    pub update_check: Option<UpdateCheck>,
    #[serde(default)]
    pub distribution: Option<Distribution>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerUpdateCheck")
)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub latest_version: String,
    pub update_available: bool,
    pub checked_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerDistribution")
)]
#[serde(rename_all = "camelCase")]
pub enum Distribution {
    Docker,
    Windows,
    #[serde(other)]
    Binary,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialsRequest {
    pub username: String,
    pub password: String,
    pub save_password: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLoginRequest {
    pub account_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TwoFactorRequest {
    pub method: String,
    pub code: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "specta",
    derive(specta::Type),
    serde(rename = "FeedLoggerWebhookFormat")
)]
#[serde(rename_all = "camelCase")]
pub enum WebhookFormat {
    Discord,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookRequest {
    pub url: Option<String>,
    pub format: WebhookFormat,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceRequest {
    pub account_id: String,
    #[serde(default)]
    pub leaving: bool,
    #[serde(default)]
    pub profile_scan: bool,
    #[serde(default)]
    pub profile_checks: Vec<ProfileCheck>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceResponse {
    pub server_time_ms: i64,
    pub resumed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCheck {
    pub user_id: String,
    pub checked_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FramesRequest {
    pub account_id: String,
    pub after: i64,
    pub limit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FrameKind {
    Message,
    Connect,
    Snapshot,
    Profile,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireFrame {
    pub seq: i64,
    pub kind: FrameKind,
    pub received_at: String,
    pub account_id: String,
    pub payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FramesResponse {
    pub frames: Vec<WireFrame>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AckRequest {
    pub account_id: String,
    pub up_to: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkResponse {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_seq: Option<i64>,
    #[serde(default)]
    pub current_user: serde_json::Value,
    #[serde(default)]
    pub online_friends: Vec<serde_json::Value>,
    #[serde(default)]
    pub offline_friends: Vec<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Distribution, SnapshotPayload, StatusResponse, UpdateCheck};

    fn status_json(extra: serde_json::Value) -> serde_json::Value {
        let mut status = json!({
            "loggerVersion": "2.36.0",
            "protocolVersion": 2,
            "startedAt": 0,
            "serverTime": 0,
            "session": { "state": "recording" },
            "accountId": null,
            "passwordSaved": false,
            "lastLoginAt": null,
            "lastError": null,
            "storageError": null,
            "reloginAttempts": 0,
            "connectedSince": null,
            "lastSnapshotAt": null,
            "unsyncedFrames": 0,
            "oldestUnsyncedAt": null,
            "newestUnsyncedAt": null,
            "lastPullAt": null,
            "desktopPresent": false,
            "databaseBytes": 0,
            "availableBytes": null,
            "retentionBytes": null,
            "retentionDays": null,
            "droppedUnsyncedFrames": 0,
            "droppedAfterPasswordChange": 0,
            "webhookConfigured": false,
            "webhookTarget": null,
            "webhookFormat": null,
            "lastWebhookAt": null,
            "lastWebhookOk": null,
        });
        if let (Some(status), Some(extra)) = (status.as_object_mut(), extra.as_object()) {
            status.extend(extra.clone());
        }
        status
    }

    #[test]
    fn a_status_from_a_recorder_that_predates_update_checks_has_no_distribution() {
        let status: StatusResponse = serde_json::from_value(status_json(json!({}))).unwrap();

        assert_eq!(status.distribution, None);
        assert_eq!(status.update_check, None);
    }

    #[test]
    fn an_unknown_distribution_from_a_newer_recorder_reads_as_a_binary() {
        let status: StatusResponse =
            serde_json::from_value(status_json(json!({ "distribution": "flatpak" }))).unwrap();

        assert_eq!(status.distribution, Some(Distribution::Binary));
    }

    #[test]
    fn the_update_check_and_distribution_travel_under_their_wire_keys() {
        let status: StatusResponse = serde_json::from_value(status_json(json!({
            "distribution": "docker",
            "updateCheck": { "latestVersion": "2.40.0", "updateAvailable": true, "checkedAt": 9 },
        })))
        .unwrap();

        assert_eq!(status.distribution, Some(Distribution::Docker));
        assert_eq!(
            status.update_check,
            Some(UpdateCheck {
                latest_version: "2.40.0".into(),
                update_available: true,
                checked_at: 9,
            })
        );
        let written = serde_json::to_value(&status).unwrap();
        assert_eq!(written["distribution"], "docker");
        assert_eq!(written["updateCheck"]["latestVersion"], "2.40.0");
    }

    #[test]
    fn a_snapshot_frame_carries_the_baseline_under_its_wire_keys() {
        let payload = SnapshotPayload {
            after_seq: Some(7),
            current_user: json!({ "id": "usr_self" }),
            online_friends: vec![json!({ "id": "usr_a" })],
            offline_friends: vec![json!({ "id": "usr_b" })],
        };

        assert_eq!(
            serde_json::to_value(&payload).unwrap(),
            json!({
                "afterSeq": 7,
                "currentUser": { "id": "usr_self" },
                "onlineFriends": [{ "id": "usr_a" }],
                "offlineFriends": [{ "id": "usr_b" }],
            })
        );
    }

    #[test]
    fn a_snapshot_recorded_before_its_sequence_was_known_still_reads() {
        let payload: SnapshotPayload =
            serde_json::from_value(json!({ "onlineFriends": [], "offlineFriends": [] })).unwrap();

        assert_eq!(payload.after_seq, None);
        assert!(payload.current_user.is_null());
    }
}
