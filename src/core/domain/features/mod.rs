//! Dominio de features, portado de `OpenConfApp/src/domain/features`.
//!
//! Incluye modelo, flujo, pasos, bootstrap, issue, provisión, descomposición,
//! coordinador, borrado y los casos de uso de D4/D5.

pub mod bootstrap;
pub mod coordinator;
pub mod decomposition;
pub mod deletion;
pub mod flow;
pub mod issue;
pub mod model;
pub mod provision;
pub mod steps;
pub mod usecases;

#[cfg(test)]
pub(crate) mod test_support;

pub use bootstrap::{
    BootstrapProposal, accepted_bootstrap, bootstrap_key, decisions_to_bootstrap,
    is_proposal_accepted, propose_bootstrap,
};
pub use coordinator::{
    BRIEF_FILE, CoordinatorProfile, DECOMPOSITION_FILE, NOTES_FILE, coordinator_profile_id,
    coordinator_prompt, coordinator_scope, coordinator_workspace_id, decomposition_template,
};
pub use decomposition::{
    DECOMPOSITION_BLOCK, DecompositionOutcome, DecompositionProposal, DecompositionStepRequest,
    DecompositionTargetRequest, apply_decomposition, decomposition_block, parse_decomposition,
};
pub use deletion::{
    branch_status_label, can_confirm_deletion, deletion_error, deletion_notice, dirty_worktrees,
    needs_dirty_confirmation,
};
pub use flow::{
    FAST_STEPS, STANDARD_STEPS, expand_steps, ready_steps, start_feature, step_id, step_label,
};
pub use issue::{DEFAULT_ISSUE_TEXT_LIMIT, same_issue, short_issue_text, to_issue_ref};
pub use model::{
    CreateFeatureInput, DEFAULT_BASE_BRANCH, FEATURE_KINDS, FeatureProgress, FeatureRootInput,
    FeatureTargetInput, STEP_TYPES, SUBMODULES_DIR, branch_name, branch_prefix,
    can_transition_step, confirm_feature, create_feature_draft, feature_progress, flow_for_kind,
    is_feature_closed, join_path, root_directory, scope_id, target_directory, transition_step,
};
pub use provision::{FeatureProvisionOutcome, ProvisionedWorktree};
pub use steps::{
    StepLaunchContext, StepProfileRef, StepRole, advance_step, can_launch_step,
    resolve_step_agent, resolve_step_profile, step_artifact_name, step_directory, step_prompt,
    step_role, step_scope_key, step_scope_path, step_session_title, step_target,
    step_workspace_id,
};
