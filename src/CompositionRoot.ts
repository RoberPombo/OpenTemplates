/**
 * Composition Root: único punto de cableado de dependencias.
 * Los puertos se sobrescriben por constructor (tests) o se instancian con los
 * adaptadores reales. El singleton solo se usa en el alta del grafo (main/AppProvider).
 */
import {
  TauriBootstrapGateway,
  TauriContextsGateway,
  TauriFeatureGateway,
  TauriLibraryGateway,
  TauriGitGateway,
  TauriModelCatalogGateway,
  TauriPullRequestGateway,
  TauriIssueGateway,
  TauriPreviewGateway,
  TauriRepoGateway,
  TauriResourcesGateway,
  TauriSettingsGateway,
  TauriProfileGateway,
  TauriSkillCatalogGateway,
  TauriMcpCatalogGateway,
  TauriPluginCatalogGateway,
  TauriWorkspaceGateway,
} from "./data/TauriGateways";
import { LocalStoragePreferences } from "./data/LocalStoragePreferences";
import { AppConfirmDialog } from "./data/AppConfirmDialog";
import { TauriFolderPicker } from "./data/TauriFolderPicker";
import { TauriUpdateGateway } from "./data/TauriUpdateGateway";
import { TauriNotificationGateway } from "./data/TauriNotificationGateway";
import { TauriSessionFiles } from "./data/TauriSessionFiles";
import { createChatGateway } from "./data/OpencodeChatGateway";
import { createTerminalGateway } from "./data/TerminalGateway";
import { DeleteWorkspace } from "./domain/usecases/DeleteWorkspace";
import { RepairWorkspace } from "./domain/usecases/RepairWorkspace";
import { CreateWorkspace } from "./domain/usecases/CreateWorkspace";
import { ApplyWorkspaceSettings } from "./domain/usecases/ApplyWorkspaceSettings";
import { StartFeature } from "./domain/usecases/StartFeature";
import { DeleteFeature } from "./domain/usecases/DeleteFeature";
import { ApproveDecomposition } from "./domain/usecases/ApproveDecomposition";
import { LaunchCoordinator } from "./domain/usecases/LaunchCoordinator";
import { LaunchStep } from "./domain/usecases/LaunchStep";
import { AdvanceStep } from "./domain/usecases/AdvanceStep";
import { CleanupContexts } from "./domain/usecases/CleanupContexts";
import { AddSkillCatalogSource } from "./domain/usecases/AddSkillCatalogSource";
import { RemoveSkillCatalogSource } from "./domain/usecases/RemoveSkillCatalogSource";
import { RestoreDefaultSkillCatalogSources } from "./domain/usecases/RestoreDefaultSkillCatalogSources";
import { ScanSkillCatalogSource } from "./domain/usecases/ScanSkillCatalogSource";
import { InstallCatalogSkills } from "./domain/usecases/InstallCatalogSkills";
import { AddMcpCatalogSource } from "./domain/usecases/AddMcpCatalogSource";
import { RemoveMcpCatalogSource } from "./domain/usecases/RemoveMcpCatalogSource";
import { RestoreDefaultMcpCatalogSources } from "./domain/usecases/RestoreDefaultMcpCatalogSources";
import { ScanMcpCatalogSource } from "./domain/usecases/ScanMcpCatalogSource";
import { InstallCatalogMcps } from "./domain/usecases/InstallCatalogMcps";
import { AddPluginCatalogSource } from "./domain/usecases/AddPluginCatalogSource";
import { RemovePluginCatalogSource } from "./domain/usecases/RemovePluginCatalogSource";
import { RestoreDefaultPluginCatalogSources } from "./domain/usecases/RestoreDefaultPluginCatalogSources";
import { ScanPluginCatalogSource } from "./domain/usecases/ScanPluginCatalogSource";
import { InstallCatalogPlugins } from "./domain/usecases/InstallCatalogPlugins";
import type { BootstrapGateway, SettingsGateway } from "./domain/repositories/SettingsGateway";
import type { ChatGateway, ChatServer } from "./domain/repositories/ChatGateway";
import type { ConfirmDialog, FolderPicker } from "./domain/repositories/Dialogs";
import type { LibraryGateway } from "./domain/repositories/LibraryGateway";
import type { SkillCatalogGateway } from "./domain/repositories/SkillCatalogGateway";
import type { McpCatalogGateway } from "./domain/repositories/McpCatalogGateway";
import type { PluginCatalogGateway } from "./domain/repositories/PluginCatalogGateway";
import type { ModelCatalogGateway } from "./domain/repositories/ModelCatalogGateway";
import type { NotificationGateway } from "./domain/repositories/NotificationGateway";
import type { Preferences } from "./domain/repositories/Preferences";
import type { RepoGateway } from "./domain/repositories/RepoGateway";
import type { GitGateway } from "./domain/repositories/GitGateway";
import type { PullRequestGateway } from "./domain/repositories/PullRequestGateway";
import type { IssueGateway } from "./domain/repositories/IssueGateway";
import type { PreviewGateway } from "./domain/repositories/PreviewGateway";
import type { ResourcesGateway } from "./domain/repositories/ResourcesGateway";
import type { SessionFiles } from "./domain/repositories/SessionFiles";
import type { ProfileGateway } from "./domain/repositories/ProfileGateway";
import type { TerminalGateway } from "./domain/repositories/TerminalGateway";
import type { UpdateGateway } from "./domain/repositories/UpdateGateway";
import type { WorkspaceGateway } from "./domain/repositories/WorkspaceGateway";
import type { ContextsGateway } from "./domain/repositories/ContextsGateway";
import type { FeatureGateway } from "./domain/repositories/FeatureGateway";
import type { ServerInfo } from "./types";

export type Ports = {
  bootstrap: BootstrapGateway;
  workspaces: WorkspaceGateway;
  contexts: ContextsGateway;
  repos: RepoGateway;
  features: FeatureGateway;
  git: GitGateway;
  pullRequests: PullRequestGateway;
  issues: IssueGateway;
  preview: PreviewGateway;
  profiles: ProfileGateway;
  settings: SettingsGateway;
  library: LibraryGateway;
  skillCatalog: SkillCatalogGateway;
  mcpCatalog: McpCatalogGateway;
  pluginCatalog: PluginCatalogGateway;
  modelCatalog: ModelCatalogGateway;
  resources: ResourcesGateway;
  preferences: Preferences;
  confirm: ConfirmDialog;
  folderPicker: FolderPicker;
  updates: UpdateGateway;
  notifications: NotificationGateway;
  sessionFiles: SessionFiles;
  /** Fábrica del cliente del servidor opencode; los tests inyectan un fake. */
  createChatServer: (server: ServerInfo) => ChatServer;
};

export class CompositionRoot {
  private static instance: CompositionRoot | null = null;

  readonly bootstrap: BootstrapGateway;
  readonly workspaces: WorkspaceGateway;
  readonly contexts: ContextsGateway;
  readonly repos: RepoGateway;
  readonly features: FeatureGateway;
  readonly git: GitGateway;
  readonly pullRequests: PullRequestGateway;
  readonly issues: IssueGateway;
  readonly preview: PreviewGateway;
  readonly profiles: ProfileGateway;
  readonly settings: SettingsGateway;
  readonly library: LibraryGateway;
  readonly skillCatalog: SkillCatalogGateway;
  readonly mcpCatalog: McpCatalogGateway;
  readonly pluginCatalog: PluginCatalogGateway;
  readonly modelCatalog: ModelCatalogGateway;
  readonly resources: ResourcesGateway;
  readonly preferences: Preferences;
  readonly confirm: ConfirmDialog;
  readonly folderPicker: FolderPicker;
  readonly updates: UpdateGateway;
  readonly notifications: NotificationGateway;
  readonly sessionFiles: SessionFiles;
  private readonly createChatServer: (server: ServerInfo) => ChatServer;

  constructor(overrides: Partial<Ports> = {}) {
    this.bootstrap = overrides.bootstrap ?? new TauriBootstrapGateway();
    this.workspaces = overrides.workspaces ?? new TauriWorkspaceGateway();
    this.contexts = overrides.contexts ?? new TauriContextsGateway();
    this.repos = overrides.repos ?? new TauriRepoGateway();
    this.features = overrides.features ?? new TauriFeatureGateway();
    this.git = overrides.git ?? new TauriGitGateway();
    this.pullRequests = overrides.pullRequests ?? new TauriPullRequestGateway();
    this.issues = overrides.issues ?? new TauriIssueGateway();
    this.preview = overrides.preview ?? new TauriPreviewGateway();
    this.profiles = overrides.profiles ?? new TauriProfileGateway();
    this.settings = overrides.settings ?? new TauriSettingsGateway();
    this.library = overrides.library ?? new TauriLibraryGateway();
    this.skillCatalog = overrides.skillCatalog ?? new TauriSkillCatalogGateway();
    this.mcpCatalog = overrides.mcpCatalog ?? new TauriMcpCatalogGateway();
    this.pluginCatalog = overrides.pluginCatalog ?? new TauriPluginCatalogGateway();
    this.modelCatalog = overrides.modelCatalog ?? new TauriModelCatalogGateway();
    this.resources = overrides.resources ?? new TauriResourcesGateway();
    this.preferences = overrides.preferences ?? new LocalStoragePreferences();
    this.confirm = overrides.confirm ?? new AppConfirmDialog();
    this.folderPicker = overrides.folderPicker ?? new TauriFolderPicker();
    this.updates = overrides.updates ?? new TauriUpdateGateway();
    this.notifications = overrides.notifications ?? new TauriNotificationGateway();
    this.sessionFiles = overrides.sessionFiles ?? new TauriSessionFiles();
    this.createChatServer = overrides.createChatServer ?? createChatGateway;
  }

  static getInstance(): CompositionRoot {
    if (!CompositionRoot.instance) {
      CompositionRoot.instance = new CompositionRoot();
    }
    return CompositionRoot.instance;
  }

  provideDeleteWorkspace(): DeleteWorkspace {
    return new DeleteWorkspace(this.workspaces, this.confirm);
  }

  provideRepairWorkspace(): RepairWorkspace {
    return new RepairWorkspace(this.workspaces, this.confirm);
  }

  provideCleanupContexts(): CleanupContexts {
    return new CleanupContexts(this.contexts, this.confirm);
  }

  provideCreateWorkspace(): CreateWorkspace {
    return new CreateWorkspace(this.workspaces);
  }

  provideStartFeature(): StartFeature {
    return new StartFeature(this.features);
  }

  provideDeleteFeature(): DeleteFeature {
    return new DeleteFeature(this.features);
  }

  provideLaunchCoordinator(): LaunchCoordinator {
    return new LaunchCoordinator(this.features, this.profiles, (server) =>
      this.provideChatGateway(server),
    );
  }

  provideApproveDecomposition(): ApproveDecomposition {
    return new ApproveDecomposition(this.features);
  }

  provideLaunchStep(): LaunchStep {
    return new LaunchStep(this.features, this.profiles, (server) =>
      this.provideChatGateway(server),
    );
  }

  provideAdvanceStep(): AdvanceStep {
    return new AdvanceStep(this.features);
  }

  provideApplyWorkspaceSettings(server: ChatGateway | null): ApplyWorkspaceSettings {
    return new ApplyWorkspaceSettings(this.workspaces, server);
  }

  provideAddSkillCatalogSource(): AddSkillCatalogSource {
    return new AddSkillCatalogSource(this.skillCatalog);
  }

  provideRemoveSkillCatalogSource(): RemoveSkillCatalogSource {
    return new RemoveSkillCatalogSource(this.skillCatalog);
  }

  provideRestoreDefaultSkillCatalogSources(): RestoreDefaultSkillCatalogSources {
    return new RestoreDefaultSkillCatalogSources(this.skillCatalog);
  }

  provideScanSkillCatalogSource(): ScanSkillCatalogSource {
    return new ScanSkillCatalogSource(this.skillCatalog);
  }

  provideInstallCatalogSkills(): InstallCatalogSkills {
    return new InstallCatalogSkills(this.skillCatalog);
  }

  provideAddMcpCatalogSource(): AddMcpCatalogSource {
    return new AddMcpCatalogSource(this.mcpCatalog);
  }

  provideRemoveMcpCatalogSource(): RemoveMcpCatalogSource {
    return new RemoveMcpCatalogSource(this.mcpCatalog);
  }

  provideRestoreDefaultMcpCatalogSources(): RestoreDefaultMcpCatalogSources {
    return new RestoreDefaultMcpCatalogSources(this.mcpCatalog);
  }

  provideScanMcpCatalogSource(): ScanMcpCatalogSource {
    return new ScanMcpCatalogSource(this.mcpCatalog);
  }

  provideInstallCatalogMcps(): InstallCatalogMcps {
    return new InstallCatalogMcps(this.mcpCatalog);
  }

  provideAddPluginCatalogSource(): AddPluginCatalogSource {
    return new AddPluginCatalogSource(this.pluginCatalog);
  }

  provideRemovePluginCatalogSource(): RemovePluginCatalogSource {
    return new RemovePluginCatalogSource(this.pluginCatalog);
  }

  provideRestoreDefaultPluginCatalogSources(): RestoreDefaultPluginCatalogSources {
    return new RestoreDefaultPluginCatalogSources(this.pluginCatalog);
  }

  provideScanPluginCatalogSource(): ScanPluginCatalogSource {
    return new ScanPluginCatalogSource(this.pluginCatalog);
  }

  provideInstallCatalogPlugins(): InstallCatalogPlugins {
    return new InstallCatalogPlugins(this.pluginCatalog);
  }

  provideChatGateway(server: ServerInfo): ChatServer {
    return this.createChatServer(server);
  }
  provideTerminalGateway(server: ServerInfo): TerminalGateway {
    return createTerminalGateway(server);
  }

  providePreviewGateway(): PreviewGateway {
    return this.preview;
  }
}
