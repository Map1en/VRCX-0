use vrcx_0_contracts::telemetry::TelemetryErrorDetail;

use super::privacy::build_error_detail;

const DEFAULT_PROVIDER_HOST: &str = "api.avtrdb.com";

pub(super) fn avatar_search_failure_detail(
    provider_url: &str,
    status: i32,
    app_version: &str,
) -> Option<TelemetryErrorDetail> {
    if provider_host(provider_url) != DEFAULT_PROVIDER_HOST
        || !(400..500).contains(&status)
        || matches!(status, 403 | 429)
    {
        return None;
    }
    let code = format!("http_{status}");
    let summary = format!("status={status}");
    Some(build_error_detail(
        "rust_error",
        Some("avatar_search"),
        Some(&code),
        None,
        Some(&summary),
        Some(app_version),
    ))
}

fn provider_host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host_port.strip_prefix('[') {
        Some(ipv6) => ipv6.split(']').next().unwrap_or_default(),
        None => host_port.split(':').next().unwrap_or_default(),
    };
    host.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_URL: &str = "https://api.avtrdb.com/v3/avatar/search/vrcx?search=miku&n=5000";

    #[test]
    fn default_provider_client_error_is_reported() {
        let detail = avatar_search_failure_detail(DEFAULT_URL, 404, "2.40.0").unwrap();
        assert_eq!(detail.kind, "rust_error");
        assert_eq!(detail.source.as_deref(), Some("avatar_search"));
        assert_eq!(detail.code.as_deref(), Some("http_404"));
        assert_eq!(detail.name, None);
        assert_eq!(detail.summary.as_deref(), Some("status=404"));
        assert_eq!(detail.app_version.as_deref(), Some("2.40.0"));
    }

    #[test]
    fn default_provider_blocks_rate_limits_and_outages_are_not_reported() {
        for status in [403, 429, 500, 502, 521] {
            assert!(avatar_search_failure_detail(DEFAULT_URL, status, "2.40.0").is_none());
        }
    }

    #[test]
    fn custom_provider_failures_are_not_reported() {
        assert!(avatar_search_failure_detail(
            "https://user:secret@Avatars.Example.org:8443/vrcx_search.php?search=miku",
            404,
            "2.40.0",
        )
        .is_none());
    }
}
