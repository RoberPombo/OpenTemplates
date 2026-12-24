import { invoke } from "@tauri-apps/api/core";
import type { ModelDetails } from "../domain/models/details";
import type { Feature } from "../domain/features/model";
import type {
  FeatureArtifact,
  FeatureProfileStatus,
  FeatureRunnerInfo,
} from "../domain/features/coordinator";
import type { FeatureProvisionOutcome } from "../domain/features/provision";
import type { FeatureDeleteOutcome, FeatureDeletePreview } from "../domain/features/deletion";
import type { FeatureAgentsScope } from "../domain/repositories/FeatureGateway";
import type { ContextGcCandidate, ContextGcOutcome, ContextRuntimeInfo } from "../types";
import type {
  GitCommit,
  GitCommitResult,
  GitMergeResult,
  GitPushResult,
  GitStatusRaw,
} from "../domain/workspace/git";
import type { GhStatus, PullRequestCheck, PullRequestInfo } from "../domain/workspace/pullRequest";
import type { GitHubIssue } from "../domain/features/issue";
import type { PreviewProbe } from "../domain/preview/preview";
import type { PreviewProxySession } from "../domain/preview/element";
import type {
  CatalogInstallPolicy,
  CatalogInstallResult,
  CatalogSkill,
  SkillCatalogSource,
} from "../domain/catalog/skillCatalog";
import type {
  McpCatalogEntry,
  McpCatalogInstallOutcome,
  McpCatalogSource,
  McpInstallPolicy,
} from "../domain/catalog/mcpCatalog";
import type {
  PluginCatalogEntry,
  PluginCatalogInstallOutcome,
  PluginCatalogSource,
  PluginInstallPolicy,
} from "../domain/catalog/pluginCatalog";
import type {
  AppSettings,
  Bootstrap,
  BootstrapDetection,
  ConfigOutcome,
  CreateWorkspaceInput,
  Library,
  McpInfo,
  Repo,
  ResourceUsage,
  ServerInfo,
  SkillInfo,
  SkillRef,
  ProfileManifest,
  Subprofile,
  WorktreeStatus,
} from "../types";

/** Ruta canónica elegida en el diálogo nativo y token de un solo uso. */
export type SessionFileTicket = { path: string; token: string };

export const api = {
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  listLibrary: () => invoke<Library>("list_library"),
  listMcps: () => invoke<McpInfo[]>("list_mcps"),
  listSkills: (projectPath?: string | null) =>
    invoke<SkillInfo[]>("list_skills", { projectPath: projectPath ?? null }),

  skillCatalogSources: () => invoke<SkillCatalogSource[]>("skill_catalog_sources"),
  saveSkillCatalogSources: (sources: SkillCatalogSource[]) =>
    invoke<SkillCatalogSource[]>("save_skill_catalog_sources", { sources }),
  restoreSkillCatalogSources: () => invoke<SkillCatalogSource[]>("restore_skill_catalog_sources"),
  skillCatalogScan: (source: SkillCatalogSource) =>
    invoke<CatalogSkill[]>("skill_catalog_scan", { source }),
  skillCatalogInstall: (
    source: SkillCatalogSource,
    subpaths: string[],
    policy: CatalogInstallPolicy,
  ) => invoke<CatalogInstallResult[]>("skill_catalog_install", { source, subpaths, policy }),

  mcpCatalogSources: () => invoke<McpCatalogSource[]>("mcp_catalog_sources"),
  saveMcpCatalogSources: (sources: McpCatalogSource[]) =>
    invoke<McpCatalogSource[]>("save_mcp_catalog_sources", { sources }),
  restoreMcpCatalogSources: () => invoke<McpCatalogSource[]>("restore_mcp_catalog_sources"),
  mcpCatalogScan: (source: McpCatalogSource) =>
    invoke<McpCatalogEntry[]>("mcp_catalog_scan", { source }),
  mcpCatalogInstall: (
    entries: McpCatalogEntry[],
    policy: McpInstallPolicy,
    tokens: Record<string, string>,
  ) => invoke<McpCatalogInstallOutcome>("mcp_catalog_install", { entries, policy, tokens }),

  pluginCatalogSources: () => invoke<PluginCatalogSource[]>("plugin_catalog_sources"),
  savePluginCatalogSources: (sources: PluginCatalogSource[]) =>
    invoke<PluginCatalogSource[]>("save_plugin_catalog_sources", { sources }),
  restorePluginCatalogSources: () =>
    invoke<PluginCatalogSource[]>("restore_plugin_catalog_sources"),
  pluginCatalogScan: (source: PluginCatalogSource) =>
    invoke<PluginCatalogEntry[]>("plugin_catalog_scan", { source }),
  pluginCatalogInstall: (entries: PluginCatalogEntry[], policy: PluginInstallPolicy) =>
    invoke<PluginCatalogInstallOutcome>("plugin_catalog_install", { entries, policy }),

  listRepos: () => invoke<Repo[]>("list_repos"),
  addRepo: (path: string) => invoke<Repo>("add_repo", { path }),
  detectBootstrapCandidates: (repoId: string) =>
    invoke<BootstrapDetection>("detect_bootstrap_candidates", { repoId }),
  refreshRepo: (id: string) => invoke<Repo>("refresh_repo", { id }),
  updateRepoProfile: (id: string, profileId: string | null) =>
    invoke<Repo>("update_repo_profile", { id, profileId }),
  removeRepo: (id: string) => invoke<void>("remove_repo", { id }),

  listFeatures: () => invoke<Feature[]>("list_features"),
  saveFeature: (feature: Feature) => invoke<Feature>("save_feature", { feature }),
  deleteFeature: (id: string, forceDirty: boolean) =>
    invoke<FeatureDeleteOutcome>("delete_feature", { id, forceDirty }),
  featureDeletePreview: (id: string) =>
    invoke<FeatureDeletePreview>("feature_delete_preview", { id }),
  provisionFeature: (id: string) => invoke<FeatureProvisionOutcome>("provision_feature", { id }),
  featureArtifacts: (id: string) => invoke<FeatureArtifact[]>("feature_artifacts", { id }),
  writeFeatureArtifact: (id: string, name: string, content: string) =>
    invoke<FeatureArtifact>("write_feature_artifact", { id, name, content }),
  startFeatureRunner: (id: string, profileId: string | null) =>
    invoke<FeatureRunnerInfo>("start_feature_runner", { featureId: id, profileId }),
  startFeatureStepRunner: (id: string, stepId: string, profileId: string | null) =>
    invoke<FeatureRunnerInfo>("start_feature_step_runner", { featureId: id, stepId, profileId }),
  featureInstructions: (id: string) => invoke<string>("feature_instructions", { featureId: id }),
  saveFeatureInstructions: (id: string, content: string) =>
    invoke<Feature>("save_feature_instructions", { featureId: id, content }),
  saveFeatureAgentsLayer: (
    id: string,
    scope: FeatureAgentsScope,
    targetId: string | null,
    content: string,
  ) =>
    invoke<Feature>("save_feature_agents_layer", {
      featureId: id,
      scope,
      targetId,
      content,
    }),
  featureRunnerStatus: (id: string) =>
    invoke<FeatureRunnerInfo | null>("feature_runner_status", { featureId: id }),
  featureProfileStatus: (id: string) =>
    invoke<FeatureProfileStatus[]>("feature_profile_status", { featureId: id }),
  updateFeatureTargetProfile: (id: string, targetId: string | null) =>
    invoke<FeatureProfileStatus>("update_feature_target_profile", { featureId: id, targetId }),
  stopFeatureRunner: (id: string) => invoke<void>("stop_feature_runner", { featureId: id }),

  listAvailableModels: () => invoke<ModelDetails[]>("list_available_models"),
  listProviderIds: () => invoke<string[]>("list_provider_ids"),
  listProfiles: () => invoke<ProfileManifest[]>("list_profiles"),
  saveProfile: (manifest: ProfileManifest) => invoke<ProfileManifest>("save_profile", { manifest }),
  duplicateProfile: (sourceId: string, manifest: ProfileManifest) =>
    invoke<ProfileManifest>("duplicate_profile", { sourceId, manifest }),
  deleteProfile: (id: string) => invoke<void>("delete_profile", { id }),
  profileAgentsMd: (id: string) => invoke<string>("profile_agents_md", { id }),
  saveProfileAgentsMd: (id: string, content: string) =>
    invoke<string>("save_profile_agents_md", { id, content }),
  profileGlobalAgentsMd: (id: string) => invoke<string>("profile_global_agents_md", { id }),
  saveProfileGlobalAgentsMd: (id: string, content: string) =>
    invoke<string>("save_profile_global_agents_md", { id, content }),
  machineAgentsMd: () => invoke<string>("machine_agents_md"),
  saveMachineAgentsMd: (content: string) => invoke<void>("save_machine_agents_md", { content }),
  repoAgentsMd: (repoId: string) => invoke<string>("repo_agents_md", { repoId }),
  saveRepoAgentsMd: (repoId: string, content: string) =>
    invoke<void>("save_repo_agents_md", { repoId, content }),
  listSubprofiles: () => invoke<Subprofile[]>("list_subprofiles"),
  saveSubprofile: (subprofile: Subprofile) => invoke<Subprofile>("save_subprofile", { subprofile }),
  deleteSubprofile: (id: string) => invoke<void>("delete_subprofile", { id }),

  createWorkspace: (input: CreateWorkspaceInput) =>
    invoke<ConfigOutcome>("create_workspace", { input }),
  updateWorkspace: (input: {
    id: string;
    mcpNames: string[];
    skills: SkillRef[];
    model: string | null;
    experimentalTodo: boolean;
    experimentalFullCodemode: boolean;
    experimentalSessionAsset: boolean;
  }) => invoke<ConfigOutcome>("update_workspace", input),
  setWorkspaceDisabled: (input: { id: string; disabledMcps: string[]; disabledSkills: string[] }) =>
    invoke<ConfigOutcome>("set_workspace_disabled", input),
  reapplyProfile: (id: string) => invoke<ConfigOutcome>("reapply_profile", { id }),
  updateWorkspaceProfile: (id: string) => invoke<ConfigOutcome>("update_workspace_profile", { id }),
  worktreeMd: (id: string) => invoke<string>("worktree_md", { id }),
  saveWorktreeMd: (id: string, content: string) =>
    invoke<ConfigOutcome>("save_worktree_md", { id, content }),
  deleteWorkspace: (
    id: string,
    options?: { removeWorktree?: boolean; force?: boolean; deleteDb?: boolean },
  ) =>
    invoke<void>("delete_workspace", {
      id,
      removeWorktree: options?.removeWorktree,
      force: options?.force,
      deleteDb: options?.deleteDb,
    }),
  startWorkspace: (id: string) => invoke<ServerInfo>("start_workspace", { id }),
  startProfile: (workspaceId: string, profileId: string) =>
    invoke<ServerInfo>("start_profile", { workspaceId, profileId }),
  stopWorkspace: (id: string) => invoke<void>("stop_workspace", { id }),
  workspaceStatus: () => invoke<ServerInfo[]>("workspace_status"),
  contextRuntimeStatus: () => invoke<ContextRuntimeInfo[]>("context_runtime_status"),
  contextLeaseSet: (input: {
    contextHash: string;
    leaseId: string;
    reason: string;
    active: boolean;
  }) => invoke<void>("context_lease_set", input),
  contextCandidates: () => invoke<ContextGcCandidate[]>("context_candidates"),
  deleteContexts: (hashes: string[]) => invoke<ContextGcOutcome>("delete_contexts", { hashes }),
  worktreeStatus: (id: string) => invoke<WorktreeStatus>("worktree_status", { id }),
  repairWorkspace: (id: string) => invoke<ConfigOutcome>("repair_workspace", { id }),
  workspaceLog: (id: string, lines = 200) => invoke<string>("workspace_log", { id, lines }),
  resources: (pid?: number | null) => invoke<ResourceUsage>("resources", { pid: pid ?? null }),

  gitStatus: (projectPath: string) => invoke<GitStatusRaw>("git_status", { projectPath }),
  gitStage: (projectPath: string, paths: string[]) =>
    invoke<GitStatusRaw>("git_stage", { projectPath, paths }),
  gitUnstage: (projectPath: string, paths: string[]) =>
    invoke<GitStatusRaw>("git_unstage", { projectPath, paths }),
  gitDiff: (projectPath: string, staged: boolean) =>
    invoke<string>("git_diff", { projectPath, staged }),
  gitMergeWorktree: (destination: string, source: string, base: string | null) =>
    invoke<GitMergeResult>("git_merge_worktree", { destination, source, base }),
  gitCommit: (projectPath: string, message: string) =>
    invoke<GitCommitResult>("git_commit", { projectPath, message }),
  gitPush: (projectPath: string, branch: string, setUpstream: boolean) =>
    invoke<GitPushResult>("git_push", { projectPath, branch, setUpstream }),
  gitCommits: (projectPath: string, base: string, limit?: number) =>
    invoke<GitCommit[]>("git_commits", { projectPath, base, limit: limit ?? null }),

  ghStatus: () => invoke<GhStatus>("gh_status"),
  ghPrView: (projectPath: string) => invoke<PullRequestInfo | null>("gh_pr_view", { projectPath }),
  ghPrChecks: (projectPath: string) => invoke<PullRequestCheck[]>("gh_pr_checks", { projectPath }),
  ghPrCreate: (input: {
    projectPath: string;
    base: string;
    head: string;
    title: string;
    body: string;
  }) => invoke<string>("gh_pr_create", { input }),
  ghIssueList: (projectPath: string, search: string | null, limit: number | null) =>
    invoke<GitHubIssue[]>("gh_issue_list", { projectPath, search, limit }),

  /** Sondea la URL del preview desde Rust (sin CORS) y devuelve su estado. */
  previewProbe: (url: string) => invoke<PreviewProbe>("preview_probe", { url }),
  /** Abre una URL http(s) en el navegador externo del sistema. */
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  /** Arranca el proxy propio loopback para el selector de elemento. */
  previewProxyStart: (url: string, appOrigin: string) =>
    invoke<PreviewProxySession>("preview_proxy_start", { url, appOrigin }),
  /** Para el proxy de preview. Idempotente. */
  previewProxyStop: (token: string) => invoke<void>("preview_proxy_stop", { token }),

  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => invoke<AppSettings>("save_settings", { settings }),

  /**
   * Abre el diálogo nativo desde Rust y devuelve la ruta elegida junto a un
   * token de un solo uso; `null` si el usuario cancela.
   */
  beginSessionFile: (
    mode: "read" | "write",
    suggestedName?: string,
    format?: "json" | "markdown",
  ) => invoke<SessionFileTicket | null>("begin_session_file", { mode, suggestedName, format }),
  /** Escribe en la ruta del ticket; `false` si ya existía y no se pidió pisar. */
  writeTextFile: (path: string, contents: string, overwrite: boolean, token: string) =>
    invoke<boolean>("write_text_file", { path, contents, overwrite, token }),
  readTextFile: (path: string, token: string) => invoke<string>("read_text_file", { path, token }),
};
