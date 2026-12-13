use serde_json::Value;

use vrcx_0_application_core::Result;
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use super::service::{GroupApiDeps, GroupRemoteRequest};
use super::throttled_lookup::execute_throttled_lookup;
use super::types::{VrchatGroupIdInput, VrchatGroupJoinRequestsInput};

const JOIN_REQUEST_COUNT_COMMAND: &str = "app__vrchat_group_join_request_count_get";
const JOIN_REQUEST_COUNT_PAGE_SIZE: i32 = 100;

pub async fn get_join_request_count(
    deps: GroupApiDeps,
    input: VrchatGroupIdInput,
) -> Result<Option<u32>> {
    let detail = format!("Counting join requests of group {}.", input.group_id);
    let request = GroupRemoteRequest::GetJoinRequests(VrchatGroupJoinRequestsInput {
        group_id: input.group_id,
        n: JOIN_REQUEST_COUNT_PAGE_SIZE,
        offset: 0,
        blocked: false,
    })
    .build()?
    .request;
    let response = execute_throttled_lookup(
        &deps,
        JOIN_REQUEST_COUNT_COMMAND,
        &detail,
        &request,
        "Group join request lookup is rate limited.",
    )
    .await?;
    Ok(join_request_count(&response))
}

fn join_request_count(response: &VrchatResponse) -> Option<u32> {
    if !(200..300).contains(&response.status) {
        return None;
    }
    let requests: Value = serde_json::from_str(&response.data).ok()?;
    let count = requests.as_array()?.len();
    u32::try_from(count).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(status: i32, data: &str) -> VrchatResponse {
        VrchatResponse {
            status,
            data: data.to_string(),
        }
    }

    #[test]
    fn counts_the_returned_join_requests() {
        assert_eq!(
            join_request_count(&response(200, r#"[{"userId":"usr_1"},{"userId":"usr_2"}]"#)),
            Some(2)
        );
        assert_eq!(join_request_count(&response(200, "[]")), Some(0));
    }

    #[test]
    fn has_no_count_without_a_request_list() {
        assert_eq!(join_request_count(&response(403, "[]")), None);
        assert_eq!(join_request_count(&response(200, r#"{"error":"x"}"#)), None);
        assert_eq!(join_request_count(&response(200, "not json")), None);
    }
}
