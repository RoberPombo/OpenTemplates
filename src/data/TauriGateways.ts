/**
 * Adaptadores Tauri de los puertos del dominio. Delegan en el mapa de comandos
 * `tauriCommands.ts` (invoke) y normalizan los errores de transporte a Error planos.
 */
import { api } from "./tauriCommands";
import { errorText } from "../domain/shared/errors";
import type { ModelDetails } from "../domain/models/details";
import type { BootstrapGateway, SettingsGateway } from "../domain/repositories/SettingsGateway";
import type { LibraryGateway } from "../domain/repositories/LibraryGateway";
import type { SkillCatalogGateway } from "../domain/repositories/SkillCatalogGateway";
import type { McpCatalogGateway } from "../domain/repositories/McpCatalogGateway";
import type { PluginCatalogGateway } from "../domain/repositories/PluginCatalogGateway";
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
import type { ModelCatalogGateway } from "../domain/repositories/ModelCatalogGateway";
import type { RepoGateway } from "../domain/repositories/RepoGateway";
import type { GitGateway } from "../domain/repositories/GitGateway";
import type { PullRequestGateway } from "../domain/repositories/PullRequestGateway";
import type { IssueGateway, IssueSearchOptions } from "../domain/repositories/IssueGateway";
import type { PreviewGateway } from "../domain/repositories/PreviewGateway";
import type { PreviewProbe } from "../domain/preview/preview";
import type { PreviewProxySession } from "../domain/preview/element";
import type {
  GitCommit,
  GitCommitResult,
  GitMergeResult,
  GitPushResult,
  GitStatus,
} from "../domain/workspace/git";
import { buildGitStatus } from "../domain/workspace/git";
import type { GhStatus, PullRequestCheck, PullRequestInfo } from "../domain/workspace/pullRequest";
import type { ResourcesGateway } from "../domain/repositories/ResourcesGateway";
import type { ProfileGateway } from "../domain/repositories/ProfileGateway";
import type { WorkspaceGateway } from "../domain/repositories/WorkspaceGateway";
import type { ContextsGateway } from "../domain/repositories/ContextsGateway";
import type { FeatureGateway, FeatureAgentsScope } from "../domain/repositories/FeatureGateway";
import type { Feature } from "../domain/features/model";
import type { GitHubIssue } from "../domain/features/issue";
import type {
  FeatureArtifact,
  FeatureProfileStatus,
  FeatureRunnerInfo,
} from "../domain/features/coordinator";
import type { FeatureProvisionOutcome } from "../domain/features/provision";
import type { FeatureDeleteOutcome, FeatureDeletePreview } from "../domain/features/deletion";
import type {
  AppSettings,
  Bootstrap,
  BootstrapDetection,
  ConfigOutcome,
  ContextGcCandidate,
  ContextGcOutcome,
  ContextRuntimeInfo,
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

async function call<T>(promise: Promise<T>): Promise<T> {
  try {
    return await promise;
  } catch (error) {
    throw new Error(errorText(error), { cause: error });
  }
}

export class TauriBootstrapGateway implements BootstrapGateway {
  bootstrap(): Promise<Bootstrap> {
    return call(api.bootstrap());
  }
}

export class TauriWorkspaceGateway implements WorkspaceGateway {
  create(input: CreateWorkspaceInput): Promise<ConfigOutcome> {
    return call(api.createWorkspace(input));
  }

  update(input: {
    id: string;
    mcpNames: string[];
    skills: SkillRef[];
    model: string | null;
    experimentalTodo: boolean;
    experimentalFullCodemode: boolean;
    experimentalSessionAsset: boolean;
  }): Promise<ConfigOutcome> {
    return call(api.updateWorkspace(input));
  }

  setDisabled(input: {
    id: string;
    disabledMcps: string[];
    disabledSkills: string[];
  }): Promise<ConfigOutcome> {
    return call(api.setWorkspaceDisabled(input));
  }

  reapplyProfile(id: string): Promise<ConfigOutcome> {
    return call(api.reapplyProfile(id));
  }

  updateProfile(id: string): Promise<ConfigOutcome> {
    return call(api.updateWorkspaceProfile(id));
  }

  worktreeMd(id: string): Promise<string> {
    return call(api.worktreeMd(id));
  }

  saveWorktreeMd(id: string, content: string): Promise<ConfigOutcome> {
    return call(api.saveWorktreeMd(id, content));
  }

  delete(
    id: string,
    options?: { removeWorktree?: boolean; force?: boolean; deleteDb?: boolean },
  ): Promise<void> {
    return call(api.deleteWorkspace(id, options));
  }

  start(id: string): Promise<ServerInfo> {
    return call(api.startWorkspace(id));
  }

  startProfile(workspaceId: string, profileId: string): Promise<ServerInfo> {
    return call(api.startProfile(workspaceId, profileId));
  }

  stop(id: string): Promise<void> {
    return call(api.stopWorkspace(id));
  }

  status(): Promise<ServerInfo[]> {
    return call(api.workspaceStatus());
  }

  worktreeStatus(id: string): Promise<WorktreeStatus> {
    return call(api.worktreeStatus(id));
  }

  repair(id: string): Promise<ConfigOutcome> {
    return call(api.repairWorkspace(id));
  }

  log(id: string, lines = 200): Promise<string> {
    return call(api.workspaceLog(id, lines));
  }
}

export class TauriRepoGateway implements RepoGateway {
  list(): Promise<Repo[]> {
    return call(api.listRepos());
  }

  add(path: string): Promise<Repo> {
    return call(api.addRepo(path));
  }

  refresh(id: string): Promise<Repo> {
    return call(api.refreshRepo(id));
  }

  setProfile(id: string, profileId: string | null): Promise<Repo> {
    return call(api.updateRepoProfile(id, profileId));
  }

  remove(id: string): Promise<void> {
    return call(api.removeRepo(id));
  }
}

export class TauriGitGateway implements GitGateway {
  async status(projectPath: string): Promise<GitStatus> {
    return buildGitStatus(await call(api.gitStatus(projectPath)));
  }

  async stage(projectPath: string, paths: string[]): Promise<GitStatus> {
    return buildGitStatus(await call(api.gitStage(projectPath, paths)));
  }

  async unstage(projectPath: string, paths: string[]): Promise<GitStatus> {
    return buildGitStatus(await call(api.gitUnstage(projectPath, paths)));
  }

  stagedDiff(projectPath: string): Promise<string> {
    return call(api.gitDiff(projectPath, true));
  }

  commit(projectPath: string, message: string): Promise<GitCommitResult> {
    return call(api.gitCommit(projectPath, message));
  }

  push(
    projectPath: string,
    input: { branch: string; setUpstream: boolean; remote?: string },
  ): Promise<GitPushResult> {
    return call(api.gitPush(projectPath, input.branch, input.setUpstream));
  }

  commits(projectPath: string, base: string, limit?: number): Promise<GitCommit[]> {
    return call(api.gitCommits(projectPath, base, limit));
  }

  mergeWorktree(
    destination: string,
    source: string,
    base?: string | null,
  ): Promise<GitMergeResult> {
    return call(api.gitMergeWorktree(destination, source, base ?? null));
  }
}

export class TauriPullRequestGateway implements PullRequestGateway {
  status(): Promise<GhStatus> {
    return call(api.ghStatus());
  }

  view(projectPath: string): Promise<PullRequestInfo | null> {
    return call(api.ghPrView(projectPath));
  }

  checks(projectPath: string): Promise<PullRequestCheck[]> {
    return call(api.ghPrChecks(projectPath));
  }

  async create(
    projectPath: string,
    input: { base: string; head: string; title: string; body: string },
  ): Promise<{ url: string }> {
    return { url: await call(api.ghPrCreate({ projectPath, ...input })) };
  }
}

export class TauriIssueGateway implements IssueGateway {
  status(): Promise<GhStatus> {
    return call(api.ghStatus());
  }

  list(projectPath: string, options?: IssueSearchOptions): Promise<GitHubIssue[]> {
    return call(api.ghIssueList(projectPath, options?.search ?? null, options?.limit ?? null));
  }
}

export class TauriProfileGateway implements ProfileGateway {
  list(): Promise<ProfileManifest[]> {
    return call(api.listProfiles());
  }

  save(manifest: ProfileManifest): Promise<ProfileManifest> {
    return call(api.saveProfile(manifest));
  }

  duplicate(sourceId: string, manifest: ProfileManifest): Promise<ProfileManifest> {
    return call(api.duplicateProfile(sourceId, manifest));
  }

  delete(id: string): Promise<void> {
    return call(api.deleteProfile(id));
  }

  agentsMd(id: string): Promise<string> {
    return call(api.profileAgentsMd(id));
  }

  saveAgentsMd(id: string, content: string): Promise<string> {
    return call(api.saveProfileAgentsMd(id, content));
  }

  globalAgentsMd(id: string): Promise<string> {
    return call(api.profileGlobalAgentsMd(id));
  }

  saveGlobalAgentsMd(id: string, content: string): Promise<string> {
    return call(api.saveProfileGlobalAgentsMd(id, content));
  }

  machineAgentsMd(): Promise<string> {
    return call(api.machineAgentsMd());
  }

  saveMachineAgentsMd(content: string): Promise<void> {
    return call(api.saveMachineAgentsMd(content));
  }

  repoAgentsMd(repoId: string): Promise<string> {
    return call(api.repoAgentsMd(repoId));
  }

  saveRepoAgentsMd(repoId: string, content: string): Promise<void> {
    return call(api.saveRepoAgentsMd(repoId, content));
  }

  listSubprofiles(): Promise<Subprofile[]> {
    return call(api.listSubprofiles());
  }

  saveSubprofile(subprofile: Subprofile): Promise<Subprofile> {
    return call(api.saveSubprofile(subprofile));
  }

  deleteSubprofile(id: string): Promise<void> {
    return call(api.deleteSubprofile(id));
  }
}

export class TauriModelCatalogGateway implements ModelCatalogGateway {
  private cached: Promise<ModelDetails[]> | null = null;

  list(): Promise<ModelDetails[]> {
    if (!this.cached) {
      this.cached = call(api.listAvailableModels()).catch((error: unknown) => {
        this.cached = null;
        throw error;
      });
    }
    return this.cached;
  }

  providers(): Promise<string[]> {
    return call(api.listProviderIds());
  }
}

export class TauriContextsGateway implements ContextsGateway {
  candidates(): Promise<ContextGcCandidate[]> {
    return call(api.contextCandidates());
  }

  delete(hashes: string[]): Promise<ContextGcOutcome> {
    return call(api.deleteContexts(hashes));
  }

  runtime(): Promise<ContextRuntimeInfo[]> {
    return call(api.contextRuntimeStatus());
  }

  lease(input: {
    contextHash: string;
    leaseId: string;
    reason: string;
    active: boolean;
  }): Promise<void> {
    return call(api.contextLeaseSet(input));
  }
}

export class TauriSettingsGateway implements SettingsGateway {
  get(): Promise<AppSettings> {
    return call(api.getSettings());
  }

  save(settings: AppSettings): Promise<AppSettings> {
    return call(api.saveSettings(settings));
  }
}

export class TauriLibraryGateway implements LibraryGateway {
  library(): Promise<Library> {
    return call(api.listLibrary());
  }

  mcps(): Promise<McpInfo[]> {
    return call(api.listMcps());
  }

  skills(projectPath?: string | null): Promise<SkillInfo[]> {
    return call(api.listSkills(projectPath));
  }
}

export class TauriSkillCatalogGateway implements SkillCatalogGateway {
  sources(): Promise<SkillCatalogSource[]> {
    return call(api.skillCatalogSources());
  }

  save(sources: SkillCatalogSource[]): Promise<SkillCatalogSource[]> {
    return call(api.saveSkillCatalogSources(sources));
  }

  restoreDefaults(): Promise<SkillCatalogSource[]> {
    return call(api.restoreSkillCatalogSources());
  }

  scan(source: SkillCatalogSource): Promise<CatalogSkill[]> {
    return call(api.skillCatalogScan(source));
  }

  install(
    source: SkillCatalogSource,
    subpaths: string[],
    policy: CatalogInstallPolicy,
  ): Promise<CatalogInstallResult[]> {
    return call(api.skillCatalogInstall(source, subpaths, policy));
  }
}

export class TauriMcpCatalogGateway implements McpCatalogGateway {
  sources(): Promise<McpCatalogSource[]> {
    return call(api.mcpCatalogSources());
  }

  save(sources: McpCatalogSource[]): Promise<McpCatalogSource[]> {
    return call(api.saveMcpCatalogSources(sources));
  }

  restoreDefaults(): Promise<McpCatalogSource[]> {
    return call(api.restoreMcpCatalogSources());
  }

  scan(source: McpCatalogSource): Promise<McpCatalogEntry[]> {
    return call(api.mcpCatalogScan(source));
  }

  install(
    entries: McpCatalogEntry[],
    policy: McpInstallPolicy,
    tokens: Record<string, string>,
  ): Promise<McpCatalogInstallOutcome> {
    return call(api.mcpCatalogInstall(entries, policy, tokens));
  }
}

export class TauriPluginCatalogGateway implements PluginCatalogGateway {
  sources(): Promise<PluginCatalogSource[]> {
    return call(api.pluginCatalogSources());
  }

  save(sources: PluginCatalogSource[]): Promise<PluginCatalogSource[]> {
    return call(api.savePluginCatalogSources(sources));
  }

  restoreDefaults(): Promise<PluginCatalogSource[]> {
    return call(api.restorePluginCatalogSources());
  }

  scan(source: PluginCatalogSource): Promise<PluginCatalogEntry[]> {
    return call(api.pluginCatalogScan(source));
  }

  install(
    entries: PluginCatalogEntry[],
    policy: PluginInstallPolicy,
  ): Promise<PluginCatalogInstallOutcome> {
    return call(api.pluginCatalogInstall(entries, policy));
  }
}

export class TauriResourcesGateway implements ResourcesGateway {
  usage(pid?: number | null): Promise<ResourceUsage> {
    return call(api.resources(pid));
  }
}

/** El sondeo de red no se convierte en error: el resultado ya describe el fallo. */
export class TauriPreviewGateway implements PreviewGateway {
  probe(url: string): Promise<PreviewProbe> {
    return call(api.previewProbe(url));
  }

  openExternal(url: string): Promise<void> {
    return call(api.openExternal(url));
  }

  startElementPicker(url: string, appOrigin: string): Promise<PreviewProxySession> {
    return call(api.previewProxyStart(url, appOrigin));
  }

  stopElementPicker(token: string): Promise<void> {
    return call(api.previewProxyStop(token));
  }
}

export class TauriFeatureGateway implements FeatureGateway {
  list(): Promise<Feature[]> {
    return call(api.listFeatures());
  }

  bootstrapCandidates(repoId: string): Promise<BootstrapDetection> {
    return call(api.detectBootstrapCandidates(repoId));
  }

  save(feature: Feature): Promise<Feature> {
    return call(api.saveFeature(feature));
  }

  deletePreview(id: string): Promise<FeatureDeletePreview> {
    return call(api.featureDeletePreview(id));
  }

  delete(id: string, forceDirty: boolean): Promise<FeatureDeleteOutcome> {
    return call(api.deleteFeature(id, forceDirty));
  }

  provision(id: string): Promise<FeatureProvisionOutcome> {
    return call(api.provisionFeature(id));
  }

  artifacts(id: string): Promise<FeatureArtifact[]> {
    return call(api.featureArtifacts(id));
  }

  writeArtifact(id: string, name: string, content: string): Promise<FeatureArtifact> {
    return call(api.writeFeatureArtifact(id, name, content));
  }

  startRunner(id: string, profileId: string | null): Promise<FeatureRunnerInfo> {
    return call(api.startFeatureRunner(id, profileId));
  }

  startStepRunner(
    id: string,
    stepId: string,
    profileId: string | null,
  ): Promise<FeatureRunnerInfo> {
    return call(api.startFeatureStepRunner(id, stepId, profileId));
  }

  runnerStatus(id: string): Promise<FeatureRunnerInfo | null> {
    return call(api.featureRunnerStatus(id));
  }

  profileStatus(id: string): Promise<FeatureProfileStatus[]> {
    return call(api.featureProfileStatus(id));
  }

  updateTargetProfile(id: string, targetId: string | null): Promise<FeatureProfileStatus> {
    return call(api.updateFeatureTargetProfile(id, targetId));
  }

  stopRunner(id: string): Promise<void> {
    return call(api.stopFeatureRunner(id));
  }

  instructions(id: string): Promise<string> {
    return call(api.featureInstructions(id));
  }

  saveInstructions(id: string, content: string): Promise<Feature> {
    return call(api.saveFeatureInstructions(id, content));
  }

  saveAgentsLayer(
    id: string,
    scope: FeatureAgentsScope,
    targetId: string | null,
    content: string,
  ): Promise<Feature> {
    return call(api.saveFeatureAgentsLayer(id, scope, targetId, content));
  }
}
