use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use vrcx_0_core::json::JsonExt;

pub const PROFILE_BIO_SCAN_INTERVAL: Duration = Duration::from_secs(3);
pub const PROFILE_BIO_SCAN_PAUSE: Duration = Duration::from_secs(5 * 60);

/// Config key holding how old a friend's last bio check must be before the
/// scanner is allowed to look at that friend again (minutes).
pub const PROFILE_BIO_SCAN_MIN_AGE_CONFIG_KEY: &str = "profileBioScanMinAgeMinutes";
/// Default staleness threshold: twelve hours, unchanged from the compiled-in
/// value this setting replaced. Lower it in config if you want bio edits to
/// surface sooner.
pub const PROFILE_BIO_SCAN_MIN_AGE_MINUTES_DEFAULT: u64 = 12 * 60;
/// Lower bound, so an accidental `0` cannot turn the scanner into a hot loop
/// against VRChat's user endpoint.
pub const PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MIN: u64 = 5;
/// Upper bound keeps the setting inside one day.
pub const PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MAX: u64 = 24 * 60;

/// Fallback threshold for hosts that cannot read the desktop config store
/// (the offline recorder keeps the compiled-in default).
pub const PROFILE_BIO_SCAN_MIN_AGE: Duration =
    Duration::from_secs(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_DEFAULT * 60);

/// Parse the configured threshold, clamping into the documented range.
pub fn profile_bio_min_age_from_minutes(raw: Option<&str>) -> Duration {
    let minutes = raw
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_DEFAULT)
        .clamp(
            PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MIN,
            PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MAX,
        );
    Duration::from_secs(minutes * 60)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileBioRecord {
    pub bio: String,
    pub bio_links: Vec<String>,
    pub checked_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileBioObservation {
    pub user_id: String,
    pub display_name: String,
    pub bio: String,
    pub bio_links: Vec<String>,
}

impl ProfileBioObservation {
    pub fn from_profile(profile: &Value) -> Option<Self> {
        let user_id = profile.trimmed_text("id");
        if !user_id.starts_with("usr_") {
            return None;
        }
        Some(Self {
            user_id,
            display_name: profile.trimmed_text("displayName"),
            bio: profile.get("bio")?.as_str()?.trim().to_string(),
            bio_links: profile
                .get("bioLinks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|link| !link.is_empty())
                .map(str::to_string)
                .collect(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedProfileBio {
    pub observation: ProfileBioObservation,
    pub observed_at: String,
}

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProfileBioOutput {
    pub user_id: String,
    pub bio: String,
    pub bio_links: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_age_setting_falls_back_and_clamps() {
        assert_eq!(
            profile_bio_min_age_from_minutes(None),
            Duration::from_secs(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_DEFAULT * 60)
        );
        assert_eq!(
            profile_bio_min_age_from_minutes(Some("30")),
            Duration::from_secs(30 * 60)
        );
        assert_eq!(
            profile_bio_min_age_from_minutes(Some(" 0 ")),
            Duration::from_secs(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MIN * 60),
            "zero would hammer the endpoint; it is clamped up"
        );
        assert_eq!(
            profile_bio_min_age_from_minutes(Some("99999")),
            Duration::from_secs(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MAX * 60)
        );
        assert_eq!(
            profile_bio_min_age_from_minutes(Some("not-a-number")),
            Duration::from_secs(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_DEFAULT * 60)
        );
        assert_eq!(
            PROFILE_BIO_SCAN_MIN_AGE,
            Duration::from_secs(PROFILE_BIO_SCAN_MIN_AGE_MINUTES_DEFAULT * 60),
            "the recorder fallback must match the desktop default"
        );
    }
}
