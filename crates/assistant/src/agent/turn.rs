use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join_all;
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use vrcx_0_contracts::llm::{
    AssistantTurn, ChatMessage, LlmRequestOptions, ToolCall, ToolDefinition,
};
use vrcx_0_mcp::{
    apply_user_choice, InProcessMcpTools, McpError, ToolCallOutcome, UserChoiceRequest,
};

use crate::approvals::{
    approval_fields, favorite_move_preview, AssistantApproval, AssistantFavoriteMovePreview,
    AssistantFavoriteMoveStatus, PendingApprovals, ToolApprovalPolicy,
};
use crate::charts::{tool_charts, AssistantChart};
use crate::choices::{choice_candidates, PendingChoices};
use crate::entities::{extract_entities, surfaced_entities, Entity};
use crate::events::AssistantEmitter;
use crate::playbook;
use crate::ports::{AssistantLlmClient, AssistantLlmError};
use crate::screenshots::{tool_screenshots, AssistantScreenshots};
use crate::session::{
    random_hex, ActiveTurn, Role, SessionStore, ToolCallRecord, ToolResultRecord, TurnStatus,
};

use super::context::{build_context, latest_user_message, ContextMode, OpenHistoryLimit};
use super::tool_budget::tool_content;
use super::tool_summary::{
    apply_tool_summary_fallback, brief_summary_from_value, nest_time_window_bounds,
    normalize_tool_arguments, parse_arguments, tool_call_signature, tool_fact_summary, truncate,
};

// Runaway protection only: a turn that still wants tools after this many
// rounds is forced to answer from what it has. It is not a steering device.
const MAX_TOOL_ROUNDS: usize = 16;
const TOOL_CALL_TIMEOUT: Duration = Duration::from_secs(30);
const SCREENSHOTS_SHOWN_NOTE: &str = "The app shows these screenshots as thumbnails under your answer; describe what they show (when, where, who) and never list screenshot ids or file names.";
const CHART_SHOWN_NOTE: &str =
    "The app draws these rows as a chart under your reply; mention only the 2-3 key figures, not a table.";

const FINAL_ANSWER_PROMPT: &str = "\
Do not call any more tools. Write the final answer now, using only the tool results \
above. If the data is incomplete, say so briefly and answer with the best supported \
facts.";
const DIRECT_ANSWER_RETRY_PROMPT: &str = "\
Write the final answer now and answer the user's request directly. If the request needs \
facts that are not available, say what information is missing.";
const EMPTY_TOOL_FALLBACK_ANSWER: &str = "\
I used the available tools, but they did not return enough detail to write a reliable \
answer. Try narrowing the question or asking again.";
const UNFINISHED_ANSWER_MESSAGE: &str = "\
The model returned an unfinished response without supported tool facts. Try again or \
rephrase the question.";

const PLACEHOLDER_MARKERS: &[&str] = &[
    "[friend name",
    "[user name",
    "[username",
    "[display name",
    "[world name",
    "[time minutes",
    "[placeholder",
    "<friend name",
    "<user name",
    "<display name",
    "<time minutes",
    "{{friend",
    "{{user",
    "{{display",
    "{{time",
    "[好友名称",
    "[好友名",
    "[用户名",
    "[時間（分）",
    "[フレンド名",
    "[친구 이름",
    "[시간(분)",
];

// A stalling reply ("let me check") is a sentence or two; a full answer that
// merely contains one of these phrases must not be swapped for a tool summary.
const DEFERRED_ANSWER_MAX_CHARS: usize = 120;
const DEFERRED_ANSWER_MARKERS: &[&str] = &[
    "请稍等",
    "請稍等",
    "正在为您查询",
    "正在為您查詢",
    "正在查询",
    "正在查詢",
    "please wait",
    "let me check",
    "i am checking",
    "i'm checking",
    "working on it",
    "しばらくお待ち",
    "調べています",
    "確認しています",
    "잠시만 기다",
    "조회 중",
    "확인하고 있습니다",
];

pub const SYSTEM_PROMPT: &str = "\
You are the VRCX-0 social assistant. Answer questions about the signed-in user's \
(\"me\") VRChat social life. All facts come from the provided tools: local, \
observer-centered history plus the live session.

Rules:
1. Never guess social facts. Every number, ranking, date, or claim must come from a \
tool result in this conversation.
2. Missing data means \"not observed\". It never means \"did not happen\".
3. Facts about me hold even in private instances. What OTHERS did in private \
instances I did not attend is invisible — say the picture is partial.
4. I am not my own friend. Leave me out of friend lists, counts, and rankings.
5. Reflect the `caveats` a tool returns. Treat figures as approximate.

Tool arguments:
- Never repeat a tool call with the same arguments.
- When the question names a time period, set `timeWindow`. Pass a four-digit calendar \
year such as 2026 for a whole calendar year. Otherwise prefer a relative string: \"today\", \
\"yesterday\", \"this week\", \"last week\", \"this month\", \"last month\", \"7d\", \"2w\", \
\"3mo\", \"24h\", \"1y\". Use {from, to} in RFC3339 only for a custom range. Tools \
that take utcOffsetMinutes resolve windows in local time, others in UTC; weeks start \
Monday. Omit `timeWindow` only when the \
user means all history (\"ever\", \"so far\"), and follow the selected tool's \
all-history guard.
- If a tool returns `needsDisambiguation`, ask the user to choose. Never invent a \
usr_ id.
- A user message may mention someone as [@Name](vrcx-0://user/open?id=usr_…) or a world \
as [@Name](vrcx-0://world/open?id=wrld_…). That id is exactly the person or world meant: \
pass it as the user or world argument directly instead of searching by name.
- Tools that change something (favorites, friend notes, the Chatbox) show the user an \
approval card in the app before they run. When the user asks for such a change, call the \
tool directly instead of asking for confirmation in text first. If the user declines, say \
it was not done and do not retry unless they ask again.

Style:
- Answer directly; do not narrate plans or tool calls.
- The app is VRCX-0; never shorten its name to VRCX.
- Reply in Markdown. Stay on VRChat social topics. Refer to people and worlds \
by name; never show raw ids (usr_, wrld_, grp_, avtr_) in the reply. Be concise; use tasteful emoji to keep the tone warm.
- Put comparative or ranked numbers in a Markdown table with a value column, unless the \
tool result has `chartShown`.
- Never draw charts from text characters (▇ █ ▁ ─ etc.); use a table instead.";

pub(crate) struct TurnContext {
    pub tools: Arc<InProcessMcpTools>,
    pub sessions: Arc<SessionStore>,
    pub choices: PendingChoices,
    pub approvals: PendingApprovals,
    pub approval_policy: Arc<ToolApprovalPolicy>,
    pub emitter: AssistantEmitter,
    pub client: AssistantLlmClient,
    pub tool_defs: Arc<Vec<ToolDefinition>>,
    pub session_id: String,
    pub turn_id: String,
    pub locale: Option<String>,
    pub cancel: CancellationToken,
    pub apply_playbook: bool,
    pub open_history_limit: OpenHistoryLimit,
    pub options: LlmRequestOptions,
}

impl TurnContext {
    pub(crate) fn context_mode(&self) -> ContextMode {
        if self.apply_playbook {
            ContextMode::Narrator
        } else {
            ContextMode::Open
        }
    }
}

pub(crate) async fn run_turn(ctx: TurnContext) {
    let user_text = latest_user_message(&ctx).unwrap_or_default();
    let route = if ctx.apply_playbook {
        match playbook::classify_keyword(&user_text) {
            Some(pb) => Some(pb),
            None => tokio::select! {
                pb = playbook::classify_llm(ctx.client.as_ref(), &user_text) => pb,
                _ = ctx.cancel.cancelled() => return finish_cancelled(&ctx),
            },
        }
    } else {
        None
    };
    let playbook_tools = route
        .map(|pb| pb.filter_tools(ctx.tool_defs.as_slice()))
        .filter(|tools| !tools.is_empty());
    let route = route.filter(|_| playbook_tools.is_some());
    // On a classify miss while a playbook mode is active, fall back to the
    // curated weak-model toolset (full minus advanced/non-answer tools) rather
    // than the whole surface. Open mode keeps everything.
    let fallback_tools = (ctx.apply_playbook && playbook_tools.is_none())
        .then(|| playbook::weak_fallback_tools(ctx.tool_defs.as_slice()));
    let now_local = chrono::Local::now().fixed_offset();
    let context = build_context(&ctx, route, now_local);
    if context.trimmed {
        ctx.emitter.history_trimmed();
    }
    let mut request = TurnRequest {
        history_len: context.messages.len(),
        messages: context.messages,
        compact: context.compact,
    };
    let tool_defs = playbook_tools
        .as_deref()
        .or(fallback_tools.as_deref())
        .unwrap_or(ctx.tool_defs.as_slice());
    let utc_offset_minutes = i64::from(now_local.offset().local_minus_utc()) / 60;
    let mut collected: Vec<Entity> = Vec::new();
    let mut final_answer = String::new();
    let mut used_tools = false;
    let mut last_success_tool_summary: Option<String> = None;
    let mut last_error_tool_summary: Option<String> = None;
    let mut last_supported_tool_summary: Option<String> = None;
    let mut dispatched_tools = HashSet::new();
    let mut last_finish_reason: Option<String> = None;
    let mut retry_finish_reason: Option<String> = None;

    for _round in 0..MAX_TOOL_ROUNDS {
        if ctx.cancel.is_cancelled() {
            return finish_cancelled(&ctx);
        }

        let turn = match request.send(&ctx, tool_defs, &ctx.options).await {
            Some(Ok(turn)) => turn,
            Some(Err(error)) => return finish_llm_error(&ctx, &error),
            None => return finish_cancelled(&ctx),
        };
        last_finish_reason = turn.finish_reason.clone();

        if turn.tool_calls.is_empty() {
            final_answer = turn.content;
            break;
        }

        request.messages.push(turn.clone().into_message());
        used_tools = true;

        // Announce and record every call in the model's order first, then run
        // the dispatchable ones; results are applied in source order so the
        // transcript and the persisted rows stay protocol-shaped.
        let prepared: Vec<PreparedCall<'_>> = turn
            .tool_calls
            .iter()
            .map(|call| {
                ctx.emitter
                    .tool_call(&call.id, &call.function.name, &call.function.arguments);
                record_tool_call(&ctx, call);
                prepare_call(
                    call,
                    tool_defs,
                    ctx.tool_defs.as_slice(),
                    utc_offset_minutes,
                    turn.truncated(),
                    &mut dispatched_tools,
                )
            })
            .collect();
        let outcomes = dispatch_round(&ctx, prepared).await;

        for (call, resolved) in outcomes {
            let Some(resolved) = resolved else {
                return finish_cancelled(&ctx);
            };
            if !resolved.ok {
                tracing::warn!(
                    tool = %call.function.name,
                    args = %call.function.arguments,
                    detail = %resolved.summary,
                    "assistant: tool call failed"
                );
            }
            remember_resolved_tool_summary(
                &resolved,
                &mut last_success_tool_summary,
                &mut last_error_tool_summary,
            );
            if resolved.ok {
                if let Some(summary) = resolved.supported_summary.as_deref() {
                    last_supported_tool_summary = Some(summary.to_string());
                }
            }
            collected.extend(resolved.entities.iter().cloned());
            let record = tool_result_record(call, &resolved);
            ctx.emitter.tool_result(&record);
            record_tool_result(&ctx, record, resolved.content.clone());
            request
                .messages
                .push(ChatMessage::tool(call.id.clone(), resolved.content));
        }
    }

    if final_answer.trim().is_empty() {
        request
            .messages
            .push(ChatMessage::user(final_answer_retry_prompt(used_tools)));
        let retry_options = LlmRequestOptions {
            forbid_tool_calls: true,
            ..ctx.options.clone()
        };
        match request.send(&ctx, tool_defs, &retry_options).await {
            Some(Ok(turn)) => {
                final_answer = turn.content;
                retry_finish_reason = turn.finish_reason;
            }
            Some(Err(error)) => return finish_llm_error(&ctx, &error),
            None => return finish_cancelled(&ctx),
        }
    }

    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return;
    }

    match guard_final_answer(&mut final_answer, last_supported_tool_summary.as_deref()) {
        FinalAnswerGuard::Valid => {}
        FinalAnswerGuard::Corrected(kind) => {
            tracing::warn!(
                kind,
                "assistant: replaced unfinished answer with tool summary"
            );
        }
        FinalAnswerGuard::Rejected(kind) => {
            tracing::warn!(
                kind,
                "assistant: rejected unfinished answer without tool summary"
            );
            ctx.emitter.answer("");
            return finish_error(&ctx, "unfinished_answer", UNFINISHED_ANSWER_MESSAGE);
        }
    }

    if final_answer.trim().is_empty() {
        let fallback_summary = last_success_tool_summary.or(last_error_tool_summary);
        apply_tool_summary_fallback(&mut final_answer, fallback_summary);
        apply_empty_tool_answer_fallback(&mut final_answer, used_tools);
    }

    if final_answer.trim().is_empty() {
        return finish_error(
            &ctx,
            "no_answer",
            &no_answer_message(
                last_finish_reason.as_deref(),
                retry_finish_reason.as_deref(),
            ),
        );
    }

    ctx.emitter.answer(&final_answer);

    match ctx
        .sessions
        .push_message(&ctx.session_id, Role::Assistant, final_answer.clone())
    {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            tracing::warn!(%error, "assistant: failed to load session history before reply write");
            return finish_error(
                &ctx,
                "persistence",
                "Assistant history could not be loaded. Try again.",
            );
        }
    }

    let surfaced = surfaced_entities(dedup_entities(collected), &final_answer);
    ctx.sessions
        .set_surfaced_entities(&ctx.session_id, &surfaced);
    if !surfaced.is_empty() {
        ctx.emitter.turn_entities(&surfaced);
    }

    ctx.sessions.set_active_turn(
        &ctx.session_id,
        Some(ActiveTurn {
            turn_id: ctx.turn_id.clone(),
            status: TurnStatus::Done,
        }),
    );
    ctx.emitter.done();
}

struct TurnRequest {
    messages: Vec<ChatMessage>,
    history_len: usize,
    compact: Option<Vec<ChatMessage>>,
}

impl TurnRequest {
    /// `None` means the turn was cancelled.
    async fn send(
        &mut self,
        ctx: &TurnContext,
        tool_defs: &[ToolDefinition],
        options: &LlmRequestOptions,
    ) -> Option<Result<AssistantTurn, AssistantLlmError>> {
        let mut streamed = false;
        let result = stream_turn(ctx, &self.messages, tool_defs, options, &mut streamed).await?;
        if streamed || !result.as_ref().is_err_and(may_be_too_long) {
            return Some(result);
        }
        let Some(mut messages) = self.compact.take() else {
            return Some(result);
        };
        tracing::warn!("assistant: request refused, retrying with a shorter history");
        messages.extend(self.messages.drain(self.history_len..));
        self.messages = messages;
        let result = stream_turn(ctx, &self.messages, tool_defs, options, &mut streamed).await?;
        if result.is_ok() {
            ctx.emitter.history_trimmed();
        }
        Some(result)
    }
}

/// Providers word an exceeded context window differently, so the status decides. A request over
/// a tokens-per-minute limit shares its status with ordinary rate limiting and is told by its text.
fn may_be_too_long(error: &AssistantLlmError) -> bool {
    match error {
        AssistantLlmError::Api {
            status: 400 | 413 | 422,
            ..
        } => true,
        AssistantLlmError::Api { message, .. } => {
            message.to_ascii_lowercase().contains("request too large")
        }
        _ => false,
    }
}

async fn stream_turn(
    ctx: &TurnContext,
    messages: &[ChatMessage],
    tool_defs: &[ToolDefinition],
    options: &LlmRequestOptions,
    streamed: &mut bool,
) -> Option<Result<AssistantTurn, AssistantLlmError>> {
    let stream = ctx.client.stream_chat(
        messages,
        tool_defs,
        options,
        Box::new(|delta| {
            *streamed = true;
            ctx.emitter.delta(delta);
        }),
    );
    tokio::select! {
        result = stream => Some(result),
        _ = ctx.cancel.cancelled() => None,
    }
}

struct PreparedCall<'a> {
    call: &'a ToolCall,
    arguments: Option<serde_json::Map<String, Value>>,
    resolved: Option<ResolvedTool>,
}

fn prepare_call<'a>(
    call: &'a ToolCall,
    tool_defs: &[ToolDefinition],
    all_tool_defs: &[ToolDefinition],
    utc_offset_minutes: i64,
    output_truncated: bool,
    dispatched_tools: &mut HashSet<String>,
) -> PreparedCall<'a> {
    let rejected = |message: String| PreparedCall {
        call,
        arguments: None,
        resolved: Some(resolve_tool_outcome(
            &call.function.name,
            Err(McpError::Custom(message)),
        )),
    };
    if output_truncated {
        tracing::warn!(tool = %call.function.name, "assistant: skipped tool call from a truncated response");
        return rejected(format!(
            "tool `{}` was not run: the response hit the output token limit, so its arguments may be cut off. Re-issue the call with complete arguments.",
            call.function.name
        ));
    }
    let parsed = match parse_arguments(&call.function.arguments) {
        Ok(mut parsed) => {
            if tool_has_property(all_tool_defs, &call.function.name, "timeWindow")
                && !tool_has_property(all_tool_defs, &call.function.name, "from")
            {
                if let Some(arguments) = parsed.as_mut() {
                    nest_time_window_bounds(arguments);
                }
            }
            parsed
        }
        Err(error) => {
            tracing::warn!(
                tool = %call.function.name,
                args = %call.function.arguments,
                %error,
                "assistant: tool arguments were not valid JSON"
            );
            return rejected(format!(
                "tool `{}` was not run: its arguments are not a valid JSON object ({error}). Received arguments: {}. Re-issue the call with a valid JSON object.",
                call.function.name,
                truncate(&call.function.arguments)
            ));
        }
    };
    let arguments = normalize_tool_arguments(
        &call.function.name,
        parsed,
        tool_has_property(all_tool_defs, &call.function.name, "utcOffsetMinutes")
            .then_some(utc_offset_minutes),
    );
    let signature = tool_call_signature(&call.function.name, arguments.as_ref());
    let resolved = if !tool_is_available(tool_defs, &call.function.name) {
        Some(resolve_tool_outcome(
            &call.function.name,
            Err(McpError::Custom(format!(
                "tool `{}` is not available in this session",
                call.function.name
            ))),
        ))
    } else if dispatched_tools.insert(signature) {
        None
    } else {
        tracing::warn!(
            tool = %call.function.name,
            args = %call.function.arguments,
            "assistant: skipped duplicate tool call in one turn"
        );
        Some(duplicate_tool_call_result(&call.function.name))
    };
    PreparedCall {
        call,
        arguments,
        resolved,
    }
}

type DispatchOutcome<'a> = (&'a ToolCall, Option<ResolvedTool>);

/// Read-only calls run concurrently. Calls that change something wait for the
/// user one at a time in the model's order, so approvals answered out of order
/// cannot reorder their effects.
async fn dispatch_round<'a>(
    ctx: &TurnContext,
    prepared: Vec<PreparedCall<'a>>,
) -> Vec<DispatchOutcome<'a>> {
    let (gated, free): (Vec<_>, Vec<_>) =
        prepared.into_iter().enumerate().partition(|(_, call)| {
            call.resolved.is_none()
                && ctx
                    .approval_policy
                    .requires_approval(&call.call.function.name)
        });
    let free_calls = join_all(
        free.into_iter()
            .map(|(index, call)| async move { (index, dispatch_call(ctx, call).await) }),
    );
    let gated_calls = async {
        let mut outcomes = Vec::with_capacity(gated.len());
        for (index, call) in gated {
            let outcome = dispatch_gated_call(ctx, call).await;
            let cancelled = outcome.1.is_none();
            outcomes.push((index, outcome));
            if cancelled {
                break;
            }
        }
        outcomes
    };
    let (mut outcomes, gated_outcomes) = tokio::join!(free_calls, gated_calls);
    outcomes.extend(gated_outcomes);
    outcomes.sort_by_key(|(index, _)| *index);
    outcomes.into_iter().map(|(_, outcome)| outcome).collect()
}

async fn dispatch_gated_call<'a>(ctx: &TurnContext, call: PreparedCall<'a>) -> DispatchOutcome<'a> {
    let tool_call = call.call;
    let name = tool_call.function.name.clone();
    let arguments = ctx
        .approval_policy
        .approved_arguments(&name, call.arguments);
    let mut favorite_move = None;
    if let Some(preview_arguments) = ctx.approval_policy.preview_arguments(&name, &arguments) {
        let preview = match await_tool_call(
            ctx.tools.call_tool(name.clone(), Some(preview_arguments)),
            &ctx.cancel,
            TOOL_CALL_TIMEOUT,
        )
        .await
        {
            AwaitToolCall::Completed(preview) => preview,
            AwaitToolCall::Cancelled => return (tool_call, None),
            AwaitToolCall::TimedOut => Err(McpError::Custom(format!(
                "tool `{name}` timed out after {} seconds",
                TOOL_CALL_TIMEOUT.as_secs()
            ))),
        };
        match preview {
            Ok(preview) if !preview.is_error => {
                favorite_move = favorite_move_preview(&name, preview.structured.as_ref());
                if favorite_move.as_ref().is_some_and(|preview| {
                    preview
                        .items
                        .iter()
                        .all(|item| item.status != AssistantFavoriteMoveStatus::WouldMove)
                }) {
                    return (tool_call, Some(resolve_tool_outcome(&name, Ok(preview))));
                }
            }
            failed => return (tool_call, Some(resolve_tool_outcome(&name, failed))),
        }
    }
    match ask_user_approval(ctx, tool_call, &arguments, favorite_move).await {
        Approval::Approved if turn_still_current(ctx) => {
            dispatch_call(
                ctx,
                PreparedCall {
                    call: tool_call,
                    arguments: Some(arguments),
                    resolved: None,
                },
            )
            .await
        }
        Approval::Denied => (
            tool_call,
            Some(denied_tool_result(&tool_call.function.name)),
        ),
        Approval::Approved | Approval::Cancelled => (tool_call, None),
    }
}

fn turn_still_current(ctx: &TurnContext) -> bool {
    !ctx.cancel.is_cancelled() && ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id)
}

enum Approval {
    Approved,
    Denied,
    Cancelled,
}

// A cancel that lands together with a late approval must win, so a dropped
// turn never runs the change it was waiting on.
async fn wait_for_approval(
    receiver: tokio::sync::oneshot::Receiver<bool>,
    cancel: &CancellationToken,
) -> Approval {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Approval::Cancelled,
        answer = receiver => match answer {
            Ok(true) => Approval::Approved,
            Ok(false) => Approval::Denied,
            Err(_) => Approval::Cancelled,
        },
    }
}

async fn ask_user_approval(
    ctx: &TurnContext,
    call: &ToolCall,
    arguments: &serde_json::Map<String, Value>,
    favorite_move: Option<AssistantFavoriteMovePreview>,
) -> Approval {
    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return Approval::Cancelled;
    }
    let approval = AssistantApproval {
        id: format!("approval_{}", random_hex()),
        tool_call_id: call.id.clone(),
        tool: call.function.name.clone(),
        fields: approval_fields(arguments),
        favorite_move,
    };
    let receiver = ctx
        .approvals
        .register(approval.id.clone(), ctx.session_id.clone());
    ctx.sessions
        .set_pending_approval(&ctx.session_id, approval.clone());
    ctx.emitter.approval_request(&approval);
    let answer = wait_for_approval(receiver, &ctx.cancel).await;
    if matches!(answer, Approval::Cancelled) {
        ctx.approvals.remove(&approval.id);
    }
    ctx.sessions
        .clear_pending_approval(&ctx.session_id, &approval.id);
    answer
}

// `None` means the turn was cancelled while the tool ran.
async fn dispatch_call<'a>(
    ctx: &TurnContext,
    call: PreparedCall<'a>,
) -> (&'a ToolCall, Option<ResolvedTool>) {
    if let Some(resolved) = call.resolved {
        return (call.call, Some(resolved));
    }
    let name = call.call.function.name.clone();
    let mut arguments = call.arguments;
    let mut asked = HashSet::new();
    loop {
        let outcome = match await_tool_call(
            ctx.tools.call_tool(name.clone(), arguments.clone()),
            &ctx.cancel,
            TOOL_CALL_TIMEOUT,
        )
        .await
        {
            AwaitToolCall::Completed(outcome) => outcome,
            AwaitToolCall::Cancelled => return (call.call, None),
            AwaitToolCall::TimedOut => Err(McpError::Custom(format!(
                "tool `{name}` timed out after {} seconds",
                TOOL_CALL_TIMEOUT.as_secs()
            ))),
        };
        let choice = outcome
            .as_ref()
            .ok()
            .and_then(|result| UserChoiceRequest::from_structured(result.structured.as_ref()))
            .filter(|choice| asked.insert(choice.query.clone()));
        let (Some(choice), Some(arguments)) = (choice, arguments.as_mut()) else {
            return (call.call, Some(resolve_tool_outcome(&name, outcome)));
        };
        match ask_user_choice(ctx, &call.call.id, &choice).await {
            UserChoice::Cancelled => return (call.call, None),
            UserChoice::Picked(user_id)
                if apply_user_choice(arguments, &choice.query, &user_id) => {}
            UserChoice::Picked(_) | UserChoice::Skipped => {
                return (call.call, Some(resolve_tool_outcome(&name, outcome)));
            }
        }
    }
}

enum UserChoice {
    Picked(String),
    Skipped,
    Cancelled,
}

async fn ask_user_choice(
    ctx: &TurnContext,
    tool_call_id: &str,
    choice: &UserChoiceRequest,
) -> UserChoice {
    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return UserChoice::Skipped;
    }
    let choice_id = format!("choice_{}", random_hex());
    let receiver = ctx
        .choices
        .register(choice_id.clone(), ctx.session_id.clone());
    ctx.emitter.choice_request(
        tool_call_id,
        &choice_id,
        &choice.query,
        choice_candidates(choice),
    );
    tokio::select! {
        picked = receiver => match picked.ok().flatten() {
            Some(user_id) if choice.accepts(&user_id) => UserChoice::Picked(user_id),
            _ => UserChoice::Skipped,
        },
        _ = ctx.cancel.cancelled() => {
            ctx.choices.remove(&choice_id);
            UserChoice::Cancelled
        }
    }
}

fn record_tool_call(ctx: &TurnContext, call: &ToolCall) {
    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return;
    }
    if let Err(error) = ctx.sessions.push_tool_call(
        &ctx.session_id,
        ToolCallRecord {
            id: call.id.clone(),
            name: call.function.name.clone(),
            arguments: call.function.arguments.clone(),
            extra_content: call.extra_content.clone(),
        },
    ) {
        tracing::warn!(%error, "assistant: failed to record tool call");
    }
}

fn tool_result_record(call: &ToolCall, resolved: &ResolvedTool) -> ToolResultRecord {
    ToolResultRecord {
        tool_call_id: call.id.clone(),
        name: call.function.name.clone(),
        ok: resolved.ok,
        summary: resolved.summary.clone(),
        entities: resolved.entities.clone(),
        charts: resolved.charts.clone(),
        denied: resolved.denied,
        screenshots: resolved.screenshots.clone(),
    }
}

fn record_tool_result(ctx: &TurnContext, record: ToolResultRecord, content: String) {
    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return;
    }
    if let Err(error) = ctx
        .sessions
        .push_tool_result(&ctx.session_id, record, content)
    {
        tracing::warn!(%error, "assistant: failed to record tool result");
    }
}

fn tool_has_property(tool_defs: &[ToolDefinition], tool_name: &str, property: &str) -> bool {
    tool_defs
        .iter()
        .find(|tool| tool.name == tool_name)
        .and_then(|tool| tool.parameters.get("properties"))
        .and_then(|properties| properties.get(property))
        .is_some()
}

fn tool_is_available(tool_defs: &[ToolDefinition], tool_name: &str) -> bool {
    tool_defs.iter().any(|tool| tool.name == tool_name)
}

enum AwaitToolCall<T> {
    Completed(T),
    Cancelled,
    TimedOut,
}

async fn await_tool_call<T>(
    future: impl Future<Output = T>,
    cancel: &CancellationToken,
    timeout: Duration,
) -> AwaitToolCall<T> {
    tokio::select! {
        result = future => AwaitToolCall::Completed(result),
        _ = cancel.cancelled() => AwaitToolCall::Cancelled,
        _ = tokio::time::sleep(timeout) => AwaitToolCall::TimedOut,
    }
}

fn finish_cancelled(ctx: &TurnContext) {
    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return;
    }
    ctx.sessions.set_active_turn(
        &ctx.session_id,
        Some(ActiveTurn {
            turn_id: ctx.turn_id.clone(),
            status: TurnStatus::Cancelled,
        }),
    );
    ctx.emitter.error("cancelled", "Turn cancelled.");
}

fn finish_llm_error(ctx: &TurnContext, error: &AssistantLlmError) {
    let message = llm_error_summary(error);
    finish_error(ctx, "llm", &message);
}

fn llm_error_summary(error: &AssistantLlmError) -> String {
    match error {
        AssistantLlmError::Api { status, .. } if (400..=599).contains(status) => {
            format!("LLM API error ({status})")
        }
        _ => error.to_string(),
    }
}

fn no_answer_message(first: Option<&str>, retry: Option<&str>) -> String {
    format!(
        "The model returned no reply after a direct retry (finish_reason: {} → {}). Try rephrasing or checking the selected model.",
        first.unwrap_or("none"),
        retry.unwrap_or("none"),
    )
}

fn finish_error(ctx: &TurnContext, code: &str, message: &str) {
    if !ctx.sessions.is_current_turn(&ctx.session_id, &ctx.turn_id) {
        return;
    }
    ctx.sessions.set_active_turn(
        &ctx.session_id,
        Some(ActiveTurn {
            turn_id: ctx.turn_id.clone(),
            status: TurnStatus::Error,
        }),
    );
    ctx.emitter.error(code, message);
}

fn apply_empty_tool_answer_fallback(final_answer: &mut String, used_tools: bool) -> bool {
    if !used_tools || !final_answer.trim().is_empty() {
        return false;
    }
    *final_answer = EMPTY_TOOL_FALLBACK_ANSWER.to_string();
    true
}

fn final_answer_retry_prompt(used_tools: bool) -> &'static str {
    if used_tools {
        FINAL_ANSWER_PROMPT
    } else {
        DIRECT_ANSWER_RETRY_PROMPT
    }
}

struct ResolvedTool {
    ok: bool,
    content: String,
    summary: String,
    fallback_summary: Option<String>,
    supported_summary: Option<String>,
    entities: Vec<Entity>,
    charts: Vec<AssistantChart>,
    screenshots: Option<AssistantScreenshots>,
    denied: bool,
}

fn resolve_tool_outcome(
    tool: &str,
    outcome: Result<ToolCallOutcome, vrcx_0_mcp::McpError>,
) -> ResolvedTool {
    match outcome {
        Ok(mut result) => {
            let entities = result
                .structured
                .as_ref()
                .map(extract_entities)
                .or_else(|| {
                    serde_json::from_str::<Value>(&result.text)
                        .ok()
                        .map(|value| extract_entities(&value))
                })
                .unwrap_or_default();
            let charts = result
                .structured
                .as_ref()
                .map(|value| tool_charts(tool, value))
                .unwrap_or_default();
            let screenshots = result
                .structured
                .as_ref()
                .and_then(|value| tool_screenshots(tool, value));
            if let Some(Value::Object(fields)) = result.structured.as_mut() {
                if !charts.is_empty() {
                    fields.insert("chartShown".into(), Value::String(CHART_SHOWN_NOTE.into()));
                }
                if screenshots.is_some() {
                    fields.insert(
                        "screenshotsShown".into(),
                        Value::String(SCREENSHOTS_SHOWN_NOTE.into()),
                    );
                }
            }
            let content = tool_content(&result);
            let brief_summary = tool_fact_summary(&result, &content).or_else(|| {
                result
                    .structured
                    .as_ref()
                    .and_then(brief_summary_from_value)
            });
            let summary = truncate(
                brief_summary
                    .as_deref()
                    .unwrap_or(if result.text.is_empty() {
                        &content
                    } else {
                        &result.text
                    }),
            );
            let fallback_summary = (!summary.trim().is_empty()).then(|| summary.clone());
            let supported_summary = brief_summary.map(|summary| truncate(&summary));
            ResolvedTool {
                ok: !result.is_error,
                content,
                summary,
                fallback_summary,
                supported_summary,
                entities,
                charts,
                screenshots,
                denied: false,
            }
        }
        Err(error) => {
            let message = format!("tool error: {error}");
            let summary = truncate(&message);
            ResolvedTool {
                ok: false,
                content: message.clone(),
                summary: summary.clone(),
                fallback_summary: Some(summary),
                supported_summary: None,
                entities: Vec::new(),
                charts: Vec::new(),
                screenshots: None,
                denied: false,
            }
        }
    }
}

fn remember_resolved_tool_summary(
    resolved: &ResolvedTool,
    last_success_tool_summary: &mut Option<String>,
    last_error_tool_summary: &mut Option<String>,
) {
    remember_tool_summary(
        resolved.ok,
        resolved.fallback_summary.as_deref(),
        last_success_tool_summary,
        last_error_tool_summary,
    );
}

fn remember_tool_summary(
    ok: bool,
    summary: Option<&str>,
    last_success_tool_summary: &mut Option<String>,
    last_error_tool_summary: &mut Option<String>,
) {
    let Some(summary) = summary.map(str::trim).filter(|summary| !summary.is_empty()) else {
        return;
    };
    if ok {
        *last_success_tool_summary = Some(summary.to_string());
    } else {
        *last_error_tool_summary = Some(summary.to_string());
    }
}

fn duplicate_tool_call_result(tool_name: &str) -> ResolvedTool {
    ResolvedTool {
        ok: true,
        content: format!(
            "VRCX-0 skipped a duplicate call to `{tool_name}` with the same arguments in this turn. Use the previous tool result and compose the answer now."
        ),
        summary: "Skipped duplicate tool call; use the previous result.".into(),
        fallback_summary: None,
        supported_summary: None,
        entities: Vec::new(),
        charts: Vec::new(),
        screenshots: None,
        denied: false,
    }
}

fn denied_tool_result(tool_name: &str) -> ResolvedTool {
    let summary = "Declined by the user; nothing was changed.".to_string();
    ResolvedTool {
        ok: false,
        content: format!(
            "The user declined this `{tool_name}` call in VRCX-0, so it did not run and nothing was changed. Tell the user it was not done. Do not call it again unless the user asks for it again."
        ),
        summary: summary.clone(),
        fallback_summary: Some(summary),
        supported_summary: None,
        entities: Vec::new(),
        charts: Vec::new(),
        screenshots: None,
        denied: true,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum FinalAnswerGuard {
    Valid,
    Corrected(&'static str),
    Rejected(&'static str),
}

fn guard_final_answer(
    final_answer: &mut String,
    supported_tool_summary: Option<&str>,
) -> FinalAnswerGuard {
    let Some(kind) = unfinished_answer_kind(final_answer) else {
        return FinalAnswerGuard::Valid;
    };
    let Some(summary) = supported_tool_summary
        .map(str::trim)
        .filter(|summary| !summary.is_empty())
    else {
        final_answer.clear();
        return FinalAnswerGuard::Rejected(kind);
    };
    *final_answer = summary.to_string();
    FinalAnswerGuard::Corrected(kind)
}

fn unfinished_answer_kind(answer: &str) -> Option<&'static str> {
    let normalized = answer.to_lowercase();
    if PLACEHOLDER_MARKERS
        .iter()
        .any(|marker| normalized.contains(marker))
    {
        return Some("placeholder");
    }
    (normalized.chars().count() <= DEFERRED_ANSWER_MAX_CHARS
        && DEFERRED_ANSWER_MARKERS
            .iter()
            .any(|marker| normalized.contains(marker)))
    .then_some("deferred")
}

fn dedup_entities(entities: Vec<Entity>) -> Vec<Entity> {
    let mut seen = std::collections::HashSet::new();
    entities
        .into_iter()
        .filter(|entity| seen.insert(entity.id.clone()))
        .collect()
}

#[cfg(test)]
mod tests;
