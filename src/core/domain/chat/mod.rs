//! Dominio de chat (estado y lógica pura), portado de `OpenConfApp/src/domain/chat`.
//!
//! Cubre mensajes, selección de modelos/agentes, inbox, todos, objetivos,
//! formularios, permisos, streaming, exportación, media, rebobinado y
//! sesiones. Sin React ni HTTP.

pub mod agent_todos;
pub mod forms;
pub mod goals;
pub mod inbox;
pub mod logs;
pub mod markdown;
pub mod markdown_export;
pub mod mcp;
pub mod media;
pub mod messages;
pub mod notifications;
pub mod permissions;
pub mod reasoning_variant;
pub mod response_style;
pub mod revert;
pub mod selection;
pub mod sessions;
pub mod stream;
pub mod summary;
pub mod todos;
pub mod transfer;
pub mod usage;

pub use agent_todos::{
    AgentTodo, TodoProgress, TodoStatus, to_agent_todos, todo_progress,
};
pub use forms::{
    AgentForm, FormAnswer, FormConditionValue, FormField, FormFieldKind, FormOption, FormValue,
    FormWhen, FormWhenOp, default_form_answer, form_field_label, is_form_answer_complete,
    is_form_field_visible, remove_agent_form, upsert_agent_form, visible_form_fields,
};
pub use goals::{
    DEFAULT_GOAL_TURNS, GOAL_DECISION_NAME, GOAL_VERDICTS, Goal, GoalAction, GoalAdvanceInput,
    GoalAdvanceOutcome, GoalChoice, GoalCreateInput, GoalDecisionInput, GoalDecisionRequest,
    GoalDecisionResult, GoalLimitReason, GoalMessage, GoalQuestion, GoalRequestModel, EditGoalInput,
    GoalStatus, GoalStopNotice, GoalStopReason, GoalTokens, GoalVerdict, GoalWaitReason,
    MAX_GOAL_TURNS, DecisionModelCandidate, advance_goal, clamp_turns, conversation_fingerprint,
    create_goal, describe_goal_stop, edit_goal, goal_continuation, goal_decision_request,
    goal_limit_reason, is_goal_active, parse_goal, pause_goal, pick_decision_model,
    resume_goal, serialize_goal,
};
pub use inbox::{
    InboxDelivery, QueuedMessage, inbox_delivery_label, is_inbox_delivery, remove_queued_message,
    set_queued_delivery, upsert_queued_message,
};
pub use logs::{
    SESSION_LOG_LIMIT, SessionLogLevel, SessionLogLine, append_session_log,
    format_session_log_time, last_session_log_seq, session_log_level,
};
pub use mcp::{
    McpAction, McpServerStatus, McpState, mcp_action, mcp_state_label, mcp_state_tone,
    readable_mcp_error,
};
pub use notifications::{
    NOTIFICATIONS_ON, NOTIFICATION_THROTTLE_MS, NotificationContext, NotificationEvent,
    NotificationKind, NotificationPayload, NotificationRequestRef, NotificationState,
    NotificationWorkspace, decide_notification, describe_notification, event_session_id,
    is_throttled_kind, notifications_enabled,
};
pub use messages::{
    ChatMessage, ChatRole, MessageModel, RawMessage, RawModel, RawPart, RawSessionCacheTokens,
    RawSessionMessage, RawSessionTokens, RawTime, RawToolCall, RawToolContent, RawToolMetadata,
    RawToolState, ToolActivity, ToolCallActivity, ToolStatus, merge_chat_messages,
    replace_chat_message_id, to_chat_messages, to_tool_activity, tool_detail, tool_status,
};
pub use permissions::{
    PermissionDecision, PermissionRequest, PermissionSource, permission_message,
    permission_reply_note, permission_resources, permission_title, remove_permission_request,
    upsert_permission_request,
};
pub use selection::{
    AgentChoiceInput, AgentOption, CatalogAgent, CatalogLimit, CatalogModel, CatalogVariant,
    ModelChoiceInput, ModelOption, ModelRef, agent_label, effective_variant, group_models_by_provider,
    model_key, model_label, parse_model_ref, resolve_agent_choice, resolve_model_choice,
    select_workspace_models, to_agent_options, to_model_options,
};
pub use markdown::{
    InlineSpan, MarkdownBlock, parse_inline, parse_markdown, plain_text,
};
pub use markdown_export::session_to_markdown;
pub use media::{
    SESSION_ASSET_TYPES, SessionAsset, SessionAssetCounts, SessionAssetFilter,
    SessionAssetGroup, SessionAssetListInput, SessionAssetPage, SessionAssetSource,
    SessionAssetType, asset_display_name, asset_matches_filter, asset_meta,
    asset_text_snippet, asset_type_label, empty_asset_counts, event_touches_session_assets,
    group_session_assets, is_session_asset_type, resolve_asset_counts, sort_assets_by_recent,
    summarize_asset_counts, total_asset_counts,
};
pub use revert::{RevertInfo, RevertedMessages, split_reverted_messages};
pub use sessions::{
    RawSessionSummary, RawSessionTime, RawSessionTokenUsage, SESSION_PROFILE_METADATA_KEY,
    SessionProfile, SessionSummary, SessionTokens, UNTITLED_SESSION,
    event_touches_session_list, filter_sessions, profile_metadata, read_session_profile,
    session_profile, sort_sessions_by_recent, to_session_summaries,
};
pub use stream::{
    ChatEvent, ChatEventResult, ChatStreamAction, ChatStreamInit, ChatStreamState, StreamPart,
    apply_chat_event, chat_stream_reducer, event_requests_reload, initial_chat_stream_state,
};
pub use summary::{
    DEFAULT_SUMMARY_MAX_LENGTH, run_summary_from_messages,
};
pub use todos::latest_todo_list;
pub use transfer::{
    DirectoryLocation, IMPORTED_TITLE, ImportPayload, REDACTED_PATH, REDACTED_SECRET,
    SESSION_FILE_FORMAT, SESSION_FILE_VERSION, SessionExportFormat, SessionFile,
    create_session_file, import_error_message, parse_session_file, prepare_import,
    resolve_import_title, sanitize_transfer, serialize_session_file,
    suggested_session_file_name,
};
pub use usage::{
    BUDGET_ALERT_THRESHOLDS, BUDGET_WARNING_RATIO, BudgetAlertInput, BudgetAlertMessage,
    BudgetLevel, SessionUsage, UsageActivityBar, UsageActivityDay, UsageBudget, UsageGoLimits,
    UsageLimits, UsageMeter, UsageModelBreakdown, UsageModelRef, UsageRange, UsageStatsInput,
    UsageStatsRange, UsageTokens, UsageTools, WorkspaceStats, activity_bars, budget_alert_message,
    budget_day, budget_level, budget_ratio, cache_ratio, context_ratio,
    crossed_budget_thresholds, format_activity_day, format_cost, format_count, format_tokens,
    parse_budget_usd, sort_model_usage, to_session_usage, total_tokens, usage_model_key,
    usage_stats_input,
};
