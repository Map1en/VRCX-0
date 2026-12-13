use std::time::Duration;

use tokio::sync::Semaphore;

use vrcx_0_application_core::{Error, RateLimitBackoff, Result};
use vrcx_0_contracts::vrchat_api::{VrchatRequest, VrchatResponse};

use super::service::{execute_group_api, GroupApiDeps};

const LOOKUP_CONCURRENCY: usize = 3;
const LOOKUP_BACKOFF: RateLimitBackoff = RateLimitBackoff::new(Duration::from_secs(1), 3);
const RATE_LIMITED_STATUS: i32 = 429;

static LOOKUP_SLOTS: Semaphore = Semaphore::const_new(LOOKUP_CONCURRENCY);

#[cfg(test)]
pub(super) static LOOKUP_SLOTS_TEST_LOCK: tokio::sync::Mutex<()> =
    tokio::sync::Mutex::const_new(());

pub(super) async fn execute_throttled_lookup(
    deps: &GroupApiDeps,
    command: &str,
    detail: &str,
    request: &VrchatRequest,
    rate_limited_message: &str,
) -> Result<VrchatResponse> {
    let response = LOOKUP_BACKOFF
        .retry(
            || async move {
                let _slot = LOOKUP_SLOTS
                    .acquire()
                    .await
                    .map_err(|error| Error::Custom(error.to_string()))?;
                execute_group_api(deps, command, detail.to_string(), request.clone()).await
            },
            |result| matches!(result, Ok(response) if response.status == RATE_LIMITED_STATUS),
        )
        .await?;
    if response.status == RATE_LIMITED_STATUS {
        return Err(Error::VrchatApi {
            status_code: RATE_LIMITED_STATUS,
            message: rate_limited_message.into(),
        });
    }
    Ok(response)
}
