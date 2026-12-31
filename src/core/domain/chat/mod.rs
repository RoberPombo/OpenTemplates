//! Dominio de chat (estado y lógica pura), portado de `OpenConfApp/src/domain/chat`.
//!
//! Cubre mensajes, selección de modelos/agentes, inbox, todos, objetivos,
//! formularios y permisos. Sin React, HTTP ni streaming.

pub mod agent_todos;
pub mod forms;
pub mod goals;
pub mod inbox;
pub mod messages;
pub mod permissions;
pub mod selection;
pub mod todos;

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
    GoalDecisionResult, GoalLimitReason, GoalMessage, GoalQuestion, GoalRequestModel,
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
pub use todos::latest_todo_list;
