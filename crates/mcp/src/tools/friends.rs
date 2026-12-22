use compact_str::CompactString;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use vrcx_0_contracts::social_aggregates;
use vrcx_0_core::activity_buckets;
use vrcx_0_core::presence::PresenceView;

use crate::server::VrcxMcpServer;
use crate::{McpFriendMemo, McpLocalModeration};

use super::common::{
    enum_token, map_application_query_error, not_found_summary, require_current_user_id,
    resolve_optional_target_or_result, resolve_target_or_result, structured_result,
    TargetResolutionOutcome, TimeWindowParams, WithResolution,
};
use super::presence::presence_location_and_platform;
use vrcx_0_core::OwnerId;

const SHARED_WORLD_LIMIT: i64 = 5;

#[tool_router(router = friends_tool_router, vis = "pub(crate)")]
impl VrcxMcpServer {
    #[tool(
        description = "[L1·query] List observed friend relationship events (friend added/removed, friend requests, display-name and trust-level changes), optionally filtered to one user (usr_ id or name) and type, with cursor paging. Leaf event log. For one friend's overview prefer get_friend_profile, which folds this in.",
        annotations(read_only_hint = true)
    )]
    async fn get_friend_log(
        &self,
        Parameters(input): Parameters<FriendLogParams>,
    ) -> Result<CallToolResult, String> {
        let owner_user_id = require_current_user_id(&self.runtime)?;
        let (target_user_id, resolved_user) =
            match resolve_optional_target_or_result(&self.runtime, input.target.as_deref())? {
                Some(TargetResolutionOutcome::Resolved(target)) => {
                    (Some(target.user_id), target.echo)
                }
                Some(TargetResolutionOutcome::ToolResult(result)) => return Ok(result),
                None => (None, None),
            };
        let output = self.get_friend_log_output(
            owner_user_id.clone(),
            FriendLogParams {
                target: target_user_id,
                types: input.types,
                time_window: input.time_window,
                limit: input.limit,
                cursor: input.cursor,
            },
        )?;
        structured_result(WithResolution {
            inner: output,
            resolved_user,
        })
    }

    #[tool(
        description = "[L1·resolve] Resolve a VRChat display name (or fragment) to ranked candidate user id(s) for manual disambiguation or explicit lookup. User-targeting tools generally accept either a usr_ id or display name directly and return resolvedUser or needsDisambiguation; call find_user only when you need the candidate list. Never invent or guess a usr_ id. Returns userId, displayName, matchedName, isFriend, encounterCount, lastSeen.",
        annotations(read_only_hint = true)
    )]
    async fn find_user(
        &self,
        Parameters(input): Parameters<FindUserParams>,
    ) -> Result<CallToolResult, String> {
        let owner_user_id = require_current_user_id(&self.runtime)?;
        let name = input.name.trim().to_string();
        let output = self
            .runtime
            .social_history_queries
            .resolve_user(social_aggregates::ResolveUserInput {
                owner_user_id: owner_user_id.clone(),
                name_query: name.clone(),
                limit: input.limit,
                exclude_friends: false,
            })
            .map_err(map_application_query_error)?;
        let summary = output.rows.is_empty().then(|| not_found_summary(&name));
        structured_result(FindUserOutput {
            inner: output,
            summary,
        })
    }

    #[tool(
        description = "[L1·query] Read your private local friend notes; note text is returned to the AI. Leaf lookup over local memos; one user or a paged list.",
        annotations(read_only_hint = true)
    )]
    async fn get_friend_note(
        &self,
        Parameters(input): Parameters<FriendNoteParams>,
    ) -> Result<CallToolResult, String> {
        let (user, resolved_user) =
            match resolve_optional_target_or_result(&self.runtime, input.user.as_deref())? {
                Some(TargetResolutionOutcome::Resolved(target)) => {
                    (Some(target.user_id), target.echo)
                }
                Some(TargetResolutionOutcome::ToolResult(result)) => return Ok(result),
                None => (None, None),
            };
        let output = self.get_friend_note_output(FriendNoteParams {
            user,
            limit: input.limit,
            cursor: input.cursor,
        })?;
        structured_result(WithResolution {
            inner: output,
            resolved_user,
        })
    }

    #[tool(
        description = "[write·local] Save a private local friend note (usr_ id required). Local only, no VRChat change, no message to anyone; dry_run defaults to true.",
        annotations(read_only_hint = false)
    )]
    async fn set_friend_note(
        &self,
        Parameters(input): Parameters<SetFriendNoteParams>,
    ) -> Result<CallToolResult, String> {
        structured_result(self.set_friend_note_output(input)?)
    }
    #[tool(
        description = "[L3·bundle] One call composing everything local about ONE person, friend or not: current realtime state, relationship/trust history, your note, read-only moderation flags, your co-presence, when you first and last met with the worlds you shared, their activity pattern, recent changes, favorite groups. Use for \"tell me about X\" or \"how are X and I doing lately\". Supersedes calling get_friend_log, get_friend_note, or get_friend_changes separately for that person.",
        annotations(read_only_hint = true)
    )]
    async fn get_friend_profile(
        &self,
        Parameters(input): Parameters<FriendProfileParams>,
    ) -> Result<CallToolResult, String> {
        let owner_user_id = require_current_user_id(&self.runtime)?;
        let target = match resolve_target_or_result(&self.runtime, &input.user)? {
            TargetResolutionOutcome::Resolved(target) => target,
            TargetResolutionOutcome::ToolResult(result) => return Ok(result),
        };
        let output = self.get_friend_profile_output(
            owner_user_id.clone(),
            FriendProfileParams {
                user: target.user_id,
                time_window: input.time_window,
                utc_offset_minutes: input.utc_offset_minutes,
            },
        )?;
        structured_result(WithResolution {
            inner: output,
            resolved_user: target.echo,
        })
    }
    #[tool(
        description = "[L2·analyze] Per-friend counts of observed status, avatar, or bio changes over a window (who keeps changing status, who got a new avatar). Pick one kind per call.",
        annotations(read_only_hint = true)
    )]
    async fn get_friend_changes(
        &self,
        Parameters(input): Parameters<FriendChangesParams>,
    ) -> Result<CallToolResult, String> {
        let owner_user_id = require_current_user_id(&self.runtime)?;
        let (target_user_id, resolved_user) =
            match resolve_optional_target_or_result(&self.runtime, input.target.as_deref())? {
                Some(TargetResolutionOutcome::Resolved(target)) => {
                    (Some(target.user_id), target.echo)
                }
                Some(TargetResolutionOutcome::ToolResult(result)) => return Ok(result),
                None => (None, None),
            };
        let output = self
            .runtime
            .social_history_queries
            .friend_changes(social_aggregates::FriendChangesInput {
                owner_user_id: owner_user_id.clone(),
                target_user_id,
                time_window: input.time_window.into(),
                kind: input.kind.into(),
                limit: input.limit,
            })
            .map_err(map_application_query_error)?;
        structured_result(WithResolution {
            inner: output,
            resolved_user,
        })
    }
}

impl VrcxMcpServer {
    fn get_friend_log_output(
        &self,
        owner_user_id: OwnerId,
        input: FriendLogParams,
    ) -> Result<social_aggregates::FriendLogOutput, String> {
        if let Some(target) = input
            .target
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            if !target.starts_with("usr_") {
                return Err("get_friend_log targetUserId must be a VRChat user id (usr_...); resolve the display name to a user id first".into());
            }
        }
        let types = input
            .types
            .unwrap_or_default()
            .into_iter()
            .map(|kind| kind.as_str().to_string())
            .collect();
        self.runtime
            .activity_queries
            .friend_log(social_aggregates::FriendLogInput {
                owner_user_id,
                target_user_id: input.target,
                types,
                time_window: input.time_window.unwrap_or_default().into(),
                limit: input.limit,
                cursor: input.cursor,
            })
            .map_err(map_application_query_error)
    }

    fn get_friend_note_output(&self, input: FriendNoteParams) -> Result<FriendNoteOutput, String> {
        if let Some(user_id) = normalize_optional_text(input.user) {
            let mut rows = self
                .runtime
                .friend_local_data
                .memo_get_user(user_id)
                .map_err(map_application_query_error)?
                .into_iter()
                .map(FriendNoteRow::from)
                .collect::<Vec<_>>();
            self.enrich_note_display_names(&mut rows)?;
            return Ok(FriendNoteOutput {
                total_rows: rows.len(),
                returned_rows: rows.len(),
                rows,
                truncated: false,
                next_cursor: None,
                caveats: friend_note_caveats(),
            });
        }

        let limit = clamped_friend_note_limit(input.limit);
        let cursor = input
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(parse_friend_note_cursor)
            .transpose()?;
        let cursor_ref = cursor
            .as_ref()
            .map(|(edited_at, user_id)| (edited_at.as_str(), user_id.as_str()));
        let mut rows = self
            .runtime
            .friend_local_data
            .memo_list_users_page(i64::try_from(limit + 1).unwrap_or(101), cursor_ref)
            .map_err(map_application_query_error)?
            .into_iter()
            .map(FriendNoteRow::from)
            .collect::<Vec<_>>();
        let total_rows = self
            .runtime
            .friend_local_data
            .memo_count_users()
            .map_err(map_application_query_error)?;
        let truncated = rows.len() > limit;
        if truncated {
            rows.truncate(limit);
        }
        let next_cursor = truncated
            .then(|| rows.last().map(friend_note_cursor))
            .flatten();
        self.enrich_note_display_names(&mut rows)?;
        let returned_rows = rows.len();
        Ok(FriendNoteOutput {
            rows,
            total_rows,
            returned_rows,
            truncated,
            next_cursor,
            caveats: friend_note_caveats(),
        })
    }

    fn enrich_note_display_names(&self, rows: &mut [FriendNoteRow]) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        let owner_user_id = require_current_user_id(&self.runtime)?;
        let user_ids = rows
            .iter()
            .map(|row| row.user_id.clone())
            .collect::<Vec<_>>();
        let names = self
            .runtime
            .friend_local_data
            .friend_display_names(owner_user_id, &user_ids)
            .map_err(map_application_query_error)?;
        for row in rows.iter_mut() {
            if let Some(name) = names.get(&row.user_id) {
                row.display_name = name.clone();
            }
        }
        Ok(())
    }

    fn set_friend_note_output(
        &self,
        input: SetFriendNoteParams,
    ) -> Result<SetFriendNoteOutput, String> {
        let user_id = input.user_id.trim().to_string();
        if user_id.is_empty() {
            return Err("set_friend_note requires userId".into());
        }
        if !user_id.starts_with("usr_") {
            return Err("set_friend_note userId must be a VRChat user id (usr_...)".into());
        }
        let note = input.note;
        let dry_run = input.dry_run.unwrap_or(true);
        if dry_run {
            return Ok(SetFriendNoteOutput {
                user_id,
                memo: note,
                edited_at: String::new(),
                dry_run: true,
                caveats: friend_note_caveats(),
            });
        }
        let saved = self
            .runtime
            .friend_local_data
            .memo_save_user(user_id, note)
            .map_err(map_application_query_error)?;
        Ok(SetFriendNoteOutput {
            user_id: saved.entity_id,
            memo: saved.memo,
            edited_at: saved.edited_at,
            dry_run: false,
            caveats: friend_note_caveats(),
        })
    }
    fn get_friend_profile_output(
        &self,
        owner_user_id: OwnerId,
        input: FriendProfileParams,
    ) -> Result<FriendProfileOutput, String> {
        let user_id = input.user.trim().to_string();
        if user_id.is_empty() {
            return Err("get_friend_profile requires userId".into());
        }
        let time_window_params = input
            .time_window
            .unwrap_or_default()
            .in_utc_offset(input.utc_offset_minutes)?;
        let time_window: social_aggregates::TimeWindow = time_window_params.clone().into();
        let mut recent_changes =
            self.friend_profile_changes(&owner_user_id, &user_id, time_window.clone())?;
        let latest_bio = latest_bio_from_changes(&recent_changes);
        for change in &mut recent_changes {
            if change.kind == "bio" {
                change.recent_events.clear();
            }
        }
        let current = self
            .runtime
            .realtime_runtime
            .friend_snapshot()
            .and_then(|snapshot| {
                let friend = snapshot.friends_by_id.get(&user_id).cloned()?;
                let view = snapshot
                    .presence_by_id
                    .get(&user_id)
                    .map_or(PresenceView::Offline { since_ms: None }, |entry| {
                        entry.view.clone()
                    });
                Some((friend, view))
            })
            .map(|(friend, view)| {
                let (parsed, platform) = presence_location_and_platform(&view, &friend);
                let display_name = friend.display_name_or_id();
                FriendProfileCurrent {
                    user_id: friend.id,
                    display_name,
                    state: view.section().as_str().into(),
                    location: parsed.tag,
                    world_id: parsed.world_id,
                    status: friend.status,
                    status_description: friend.status_description,
                    bio: latest_bio.clone().unwrap_or_default(),
                    platform,
                }
            });
        let note = self
            .runtime
            .friend_local_data
            .memo_get_user(user_id.clone())
            .map_err(map_application_query_error)?
            .map(FriendNoteRow::from);
        let moderation = self
            .runtime
            .friend_local_data
            .local_moderation_get(owner_user_id.clone(), user_id.clone())
            .map_err(map_application_query_error)?
            .map(FriendModerationStatus::from);
        let relationship =
            self.friend_relationship_profile(&owner_user_id, &user_id, time_window_params.clone())?;
        let copresence = self
            .runtime
            .activity_queries
            .copresence_summary(social_aggregates::CopresenceSummaryInput {
                time_window: time_window.clone(),
                group_by: social_aggregates::CopresenceGroupBy::Friend,
                min_minutes: None,
                limit: Some(1),
                owner_user_id: Some(owner_user_id.clone()),
                audience: social_aggregates::CopresenceAudience::Everyone,
                order_by: social_aggregates::CopresenceOrderBy::default(),
                utc_offset_minutes: input.utc_offset_minutes,
                world_id: None,
                target_user_id: Some(user_id.clone()),
            })
            .map_err(map_application_query_error)?
            .rows
            .into_iter()
            .next();
        let activity_pattern = self
            .runtime
            .activity_queries
            .friend_activity_pattern(social_aggregates::FriendActivityPatternInput {
                owner_user_id: owner_user_id.clone(),
                user_id: Some(user_id.clone()),
                time_window: time_window.clone(),
                bucket: social_aggregates::ActivityBucket::HourOfDay,
                utc_offset_minutes: input.utc_offset_minutes,
            })
            .map_err(map_application_query_error)?
            .rows
            .into_iter()
            .next();
        let encounter = self
            .runtime
            .activity_queries
            .recall_encounter(social_aggregates::RecallEncounterInput {
                owner_user_id: owner_user_id.clone(),
                name_query: None,
                world_id: None,
                co_present_with_user_id: None,
                target_user_id: Some(user_id.clone()),
                time_window: social_aggregates::TimeWindow::all(),
                limit: Some(1),
            })
            .map_err(map_application_query_error)?
            .rows
            .into_iter()
            .next();
        let shared_worlds = self
            .runtime
            .activity_queries
            .copresence_summary(social_aggregates::CopresenceSummaryInput {
                time_window: time_window.clone(),
                group_by: social_aggregates::CopresenceGroupBy::FriendWorld,
                min_minutes: None,
                limit: Some(SHARED_WORLD_LIMIT),
                owner_user_id: Some(owner_user_id.clone()),
                audience: social_aggregates::CopresenceAudience::Everyone,
                order_by: social_aggregates::CopresenceOrderBy::default(),
                utc_offset_minutes: input.utc_offset_minutes,
                world_id: None,
                target_user_id: Some(user_id.clone()),
            })
            .map_err(map_application_query_error)?
            .rows
            .into_iter()
            .map(FriendProfileSharedWorld::from)
            .collect();
        let current = current
            .or_else(|| fallback_friend_profile_current(&user_id, &relationship, latest_bio));
        Ok(FriendProfileOutput {
            user_id: user_id.clone(),
            current,
            relationship,
            note,
            moderation,
            copresence,
            encounter,
            shared_worlds,
            activity_pattern,
            recent_changes,
            favorite_groups: self.friend_favorite_groups(&user_id)?,
            caveats: vec![
                "Friend profile combines local VRCX-0 observations and current realtime memory; missing fields mean unobserved or not loaded.".into(),
                "When realtime friend memory is unavailable, current uses the latest observed local profile fields where possible.".into(),
                "Moderation status is read-only here; MCP does not execute block or mute actions.".into(),
                "encounter covers all history (first/last time you saw them join an instance you were in); sharedWorlds and copresence follow timeWindow.".into(),
                format!(
                    "activityPattern hour buckets are in {}.",
                    activity_buckets::utc_offset_label(input.utc_offset_minutes.unwrap_or(0))
                ),
            ],
        })
    }
    fn friend_relationship_profile(
        &self,
        owner_user_id: &OwnerId,
        user_id: &str,
        time_window: TimeWindowParams,
    ) -> Result<FriendRelationshipProfile, String> {
        let current = self
            .runtime
            .friend_local_data
            .friend_current_list(owner_user_id.clone())
            .map_err(map_application_query_error)?
            .into_iter()
            .find(|row| row.user_id == user_id);
        let log = self.get_friend_log_output(
            owner_user_id.clone(),
            FriendLogParams {
                target: Some(user_id.to_string()),
                types: None,
                time_window: Some(time_window),
                limit: Some(100),
                cursor: None,
            },
        )?;
        let friended_at = self
            .runtime
            .social_history_queries
            .friend_log_first_created_at(owner_user_id, user_id, "Friend")
            .map_err(map_application_query_error)?;
        let display_name_changes = log
            .rows
            .iter()
            .filter(|row| row.kind == "DisplayName")
            .take(5)
            .cloned()
            .collect();
        let trust_changes = log
            .rows
            .iter()
            .filter(|row| row.kind == "TrustLevel")
            .take(5)
            .cloned()
            .collect();
        Ok(FriendRelationshipProfile {
            is_current_friend: current.is_some(),
            display_name: current
                .as_ref()
                .map(|row| row.display_name.clone())
                .unwrap_or_default(),
            trust_level: current
                .as_ref()
                .map(|row| row.trust_level.clone())
                .unwrap_or_default(),
            friend_number: current.as_ref().map(|row| row.friend_number),
            friended_at,
            recent_events: log.rows.into_iter().take(10).collect(),
            display_name_changes,
            trust_changes,
        })
    }

    fn friend_profile_changes(
        &self,
        owner_user_id: &OwnerId,
        user_id: &str,
        time_window: social_aggregates::TimeWindow,
    ) -> Result<Vec<FriendProfileChangeSummary>, String> {
        let mut rows = Vec::new();
        for kind in [
            social_aggregates::FriendChangeKind::Status,
            social_aggregates::FriendChangeKind::Avatar,
            social_aggregates::FriendChangeKind::Bio,
        ] {
            let output = self
                .runtime
                .social_history_queries
                .friend_changes(social_aggregates::FriendChangesInput {
                    owner_user_id: owner_user_id.clone(),
                    target_user_id: Some(user_id.to_string()),
                    time_window: time_window.clone(),
                    kind: kind.clone(),
                    limit: Some(200),
                })
                .map_err(map_application_query_error)?;
            if let Some(row) = output.rows.into_iter().find(|row| row.user_id == user_id) {
                rows.push(FriendProfileChangeSummary {
                    kind: friend_change_kind_name(&kind).into(),
                    change_count: row.change_count,
                    last_changed_at: row.last_changed_at,
                    recent_events: row.recent_events,
                });
            }
        }
        Ok(rows)
    }

    fn friend_favorite_groups(&self, user_id: &str) -> Result<Vec<String>, String> {
        let owner_user_id = require_current_user_id(&self.runtime)?;
        let mut groups = self
            .runtime
            .favorites_queries
            .favorite_list(
                &owner_user_id,
                vrcx_0_application_core::FavoriteEntityKind::Friend,
            )
            .map_err(map_application_query_error)?
            .into_iter()
            .filter(|row| row.user_id.as_deref() == Some(user_id))
            .map(|row| row.group_name)
            .filter(|group| !group.trim().is_empty())
            .collect::<Vec<_>>();
        groups.sort();
        groups.dedup();
        Ok(groups)
    }
}
#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum FriendChangeKindParam {
    #[default]
    Status,
    Avatar,
    Bio,
}

impl From<FriendChangeKindParam> for social_aggregates::FriendChangeKind {
    fn from(value: FriendChangeKindParam) -> Self {
        match value {
            FriendChangeKindParam::Status => Self::Status,
            FriendChangeKindParam::Avatar => Self::Avatar,
            FriendChangeKindParam::Bio => Self::Bio,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, schemars::JsonSchema)]
enum FriendLogTypeParam {
    Friend,
    Unfriend,
    FriendRequest,
    CancelFriendRequest,
    DisplayName,
    TrustLevel,
}

const FRIEND_LOG_TYPE_NAMES: &[&str] = &[
    "Friend",
    "Unfriend",
    "FriendRequest",
    "CancelFriendRequest",
    "DisplayName",
    "TrustLevel",
];

impl FriendLogTypeParam {
    fn from_token(token: &str) -> Option<Self> {
        match token {
            "friend" | "friends" | "friended" | "added" => Some(Self::Friend),
            "unfriend" | "unfriended" | "removed" => Some(Self::Unfriend),
            "friendrequest" | "friendrequests" | "request" | "requests" => {
                Some(Self::FriendRequest)
            }
            "cancelfriendrequest"
            | "cancelledfriendrequest"
            | "canceledfriendrequest"
            | "cancelrequest" => Some(Self::CancelFriendRequest),
            "displayname" | "displaynames" | "namechange" | "rename" => Some(Self::DisplayName),
            "trustlevel" | "trust" | "rank" => Some(Self::TrustLevel),
            _ => None,
        }
    }

    fn parse(raw: &str) -> Result<Self, String> {
        Self::from_token(&enum_token(raw)).ok_or_else(|| {
            format!(
                "unknown variant `{}`, expected one of {}",
                raw.trim(),
                FRIEND_LOG_TYPE_NAMES.join(", ")
            )
        })
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Friend => "Friend",
            Self::Unfriend => "Unfriend",
            Self::FriendRequest => "FriendRequest",
            Self::CancelFriendRequest => "CancelFriendRequest",
            Self::DisplayName => "DisplayName",
            Self::TrustLevel => "TrustLevel",
        }
    }
}

fn deserialize_friend_log_types<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<FriendLogTypeParam>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let names = match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Null => Vec::new(),
        serde_json::Value::String(value) => {
            value.split([',', ';', '|']).map(str::to_owned).collect()
        }
        serde_json::Value::Array(values) => values
            .into_iter()
            .map(|value| match value {
                serde_json::Value::String(value) => Ok(value),
                _ => Err(serde::de::Error::custom(
                    "types entries must be friend log type strings",
                )),
            })
            .collect::<Result<_, _>>()?,
        _ => {
            return Err(serde::de::Error::custom(
                "types must be an array of friend log type strings",
            ))
        }
    };
    let types = names
        .iter()
        .filter(|name| !name.trim().is_empty())
        .map(|name| FriendLogTypeParam::parse(name).map_err(serde::de::Error::custom))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((!types.is_empty()).then_some(types))
}

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FriendLogParams {
    /// VRChat user id (usr_...) or display name to filter to one friend.
    #[serde(alias = "targetUserId", alias = "target_user_id")]
    target: Option<String>,
    /// Relationship event types to include. Omit to include every type.
    #[serde(default, deserialize_with = "deserialize_friend_log_types")]
    types: Option<Vec<FriendLogTypeParam>>,
    time_window: Option<TimeWindowParams>,
    limit: Option<i64>,
    cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FindUserParams {
    /// Display name (or fragment) to resolve to a VRChat user id.
    name: String,
    /// Maximum ranked candidates to return.
    limit: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FriendNoteParams {
    #[serde(alias = "userId", alias = "user_id")]
    user: Option<String>,
    limit: Option<i64>,
    cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SetFriendNoteParams {
    user_id: String,
    note: String,
    dry_run: Option<bool>,
}
#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FriendProfileParams {
    #[serde(alias = "userId", alias = "user_id")]
    user: String,
    time_window: Option<TimeWindowParams>,
    /// The user's UTC offset in minutes (e.g. 540 for UTC+9, -300 for UTC-5).
    /// Pass it so the activity pattern's hour buckets come back in local time.
    utc_offset_minutes: Option<i64>,
}
#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FriendChangesParams {
    #[serde(alias = "targetUserId", alias = "target_user_id")]
    target: Option<String>,
    #[serde(default)]
    time_window: TimeWindowParams,
    #[serde(default)]
    kind: FriendChangeKindParam,
    limit: Option<i64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FindUserOutput {
    #[serde(flatten)]
    inner: social_aggregates::ResolveUserOutput,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendNoteOutput {
    rows: Vec<FriendNoteRow>,
    total_rows: usize,
    returned_rows: usize,
    truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<String>,
    caveats: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendNoteRow {
    user_id: String,
    display_name: String,
    memo: String,
    edited_at: String,
}

impl From<McpFriendMemo> for FriendNoteRow {
    fn from(value: McpFriendMemo) -> Self {
        Self {
            user_id: value.user_id,
            display_name: String::new(),
            memo: value.memo,
            edited_at: value.edited_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SetFriendNoteOutput {
    user_id: String,
    memo: String,
    edited_at: String,
    dry_run: bool,
    caveats: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendProfileOutput {
    user_id: String,
    current: Option<FriendProfileCurrent>,
    relationship: FriendRelationshipProfile,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<FriendNoteRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    moderation: Option<FriendModerationStatus>,
    copresence: Option<social_aggregates::CopresenceSummaryRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    encounter: Option<social_aggregates::RecallEncounterRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    shared_worlds: Vec<FriendProfileSharedWorld>,
    activity_pattern: Option<social_aggregates::FriendActivityPatternRow>,
    recent_changes: Vec<FriendProfileChangeSummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    favorite_groups: Vec<String>,
    caveats: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendProfileSharedWorld {
    world_id: String,
    world_name: String,
    total_minutes: i64,
    last_seen_together: String,
}

impl From<social_aggregates::CopresenceSummaryRow> for FriendProfileSharedWorld {
    fn from(row: social_aggregates::CopresenceSummaryRow) -> Self {
        Self {
            world_id: row.world_id.unwrap_or_default(),
            world_name: row.world_name.unwrap_or_default(),
            total_minutes: row.total_minutes,
            last_seen_together: row.last_seen_together,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendProfileCurrent {
    user_id: String,
    display_name: String,
    #[serde(skip_serializing_if = "CompactString::is_empty")]
    state: CompactString,
    #[serde(skip_serializing_if = "String::is_empty")]
    location: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    world_id: String,
    #[serde(skip_serializing_if = "CompactString::is_empty")]
    status: CompactString,
    #[serde(skip_serializing_if = "CompactString::is_empty")]
    status_description: CompactString,
    #[serde(skip_serializing_if = "String::is_empty")]
    bio: String,
    #[serde(skip_serializing_if = "CompactString::is_empty")]
    platform: CompactString,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendRelationshipProfile {
    is_current_friend: bool,
    display_name: String,
    trust_level: String,
    friend_number: Option<i64>,
    friended_at: Option<String>,
    recent_events: Vec<social_aggregates::FriendLogRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    display_name_changes: Vec<social_aggregates::FriendLogRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trust_changes: Vec<social_aggregates::FriendLogRow>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendModerationStatus {
    user_id: String,
    updated_at: String,
    display_name: String,
    block: bool,
    mute: bool,
}

impl From<McpLocalModeration> for FriendModerationStatus {
    fn from(value: McpLocalModeration) -> Self {
        Self {
            user_id: value.user_id,
            updated_at: value.updated_at,
            display_name: value.display_name,
            block: value.block,
            mute: value.mute,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FriendProfileChangeSummary {
    kind: String,
    change_count: i64,
    last_changed_at: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recent_events: Vec<social_aggregates::FriendChangeEvent>,
}
fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn friend_note_caveats() -> Vec<String> {
    vec!["Notes are your private local memos; reading them sends their text to the AI.".into()]
}

fn clamped_friend_note_limit(limit: Option<i64>) -> usize {
    limit
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(25)
        .clamp(1, 100)
}

fn friend_note_cursor(row: &FriendNoteRow) -> String {
    format!("{}|{}", row.edited_at, row.user_id)
}

fn parse_friend_note_cursor(value: &str) -> Result<(String, String), String> {
    let Some((edited_at, user_id)) = value.rsplit_once('|') else {
        return Err("invalid friend note cursor".into());
    };
    if edited_at.trim().is_empty() || user_id.trim().is_empty() {
        return Err("invalid friend note cursor".into());
    }
    Ok((edited_at.to_string(), user_id.to_string()))
}
fn friend_change_kind_name(kind: &social_aggregates::FriendChangeKind) -> &'static str {
    match kind {
        social_aggregates::FriendChangeKind::Status => "status",
        social_aggregates::FriendChangeKind::Avatar => "avatar",
        social_aggregates::FriendChangeKind::Bio => "bio",
    }
}

fn latest_bio_from_changes(rows: &[FriendProfileChangeSummary]) -> Option<String> {
    rows.iter()
        .find(|row| row.kind == "bio")
        .and_then(|row| row.recent_events.first())
        .map(|event| event.new_value.clone())
        .filter(|value| !value.trim().is_empty())
}

fn fallback_friend_profile_current(
    user_id: &str,
    relationship: &FriendRelationshipProfile,
    bio: Option<String>,
) -> Option<FriendProfileCurrent> {
    let bio = bio.unwrap_or_default();
    if relationship.display_name.trim().is_empty() && bio.trim().is_empty() {
        return None;
    }
    Some(FriendProfileCurrent {
        user_id: user_id.to_string(),
        display_name: relationship.display_name.clone(),
        state: CompactString::new(""),
        location: String::new(),
        world_id: String::new(),
        status: CompactString::new(""),
        status_description: CompactString::new(""),
        bio,
        platform: CompactString::new(""),
    })
}

#[cfg(test)]
mod friends_tests;
