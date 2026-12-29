export type SkillRef = {
  id: string;
  path: string;
};

export type AssetRef = {
  id: string;
  path: string;
  source: string;
};

export type WorkspaceMode = "adhoc" | "principal" | "worktree";

export type IssueRef = {
  number: number;
  title: string;
  url?: string | null;
  /** Cuerpo saneado y recortado al elegir el issue; opcional en registros antiguos. */
  body?: string | null;
};

export type Workspace = {
  id: string;
  name: string;
  repoId?: string | null;
  projectPath: string;
  mode: WorkspaceMode;
  branch?: string | null;
  worktreePath?: string | null;
  profileId?: string | null;
  profileVersion?: number | null;
  issue?: IssueRef | null;
  mcpNames: string[];
  disabledMcps: string[];
  skills: SkillRef[];
  disabledSkills: string[];
  agents: AssetRef[];
  commands: AssetRef[];
  plugins: AssetRef[];
  model?: string | null;
  models: string[];
  /** Base guardada con la que se creó el worktree; para reparar `missing`. */
  baseBranch?: string | null;
  /** Activa la herramienta experimental `todowrite` en este workspace. */
  experimentalTodo?: boolean;
  /** Mete read/edit/shell/... en el catálogo de Code Mode (`full_codemode`). */
  experimentalFullCodemode?: boolean;
  /** Activa el índice experimental de assets de sesión (`session_asset`). */
  experimentalSessionAsset?: boolean;
  /** Huella del contexto materializado que sirve el workspace. */
  contextHash?: string | null;
  createdAt: number;
  updatedAt: number;
  missing?: boolean;
  /** El perfil del repo tiene una revisión más nueva que la base congelada. */
  profilePending?: boolean;
};

/** Contexto de opencode que ya no usa ningún workspace; candidato a GC manual. */
export type ContextGcCandidate = {
  hash: string;
  root: string | null;
  sizeBytes: number;
  updatedAt: number;
  staleWorkspaces: string[];
};

export type ContextGcSkip = {
  hash: string;
  reason: string;
};

export type ContextGcError = {
  hash: string;
  message: string;
};

export type ContextGcOutcome = {
  deleted: string[];
  skipped: ContextGcSkip[];
  errors: ContextGcError[];
  freedBytes: number;
};

export type Repo = {
  id: string;
  name: string;
  path: string;
  remote?: string | null;
  provider: string;
  mainBranch: string;
  /** Perfil del repo: catálogo, capa AGENTS.md y agentes disponibles. */
  profileId?: string | null;
  /** Ficheros/dirs ignorados que hay que traer al worktree de una feature. */
  bootstrap?: BootstrapEntry[];
  createdAt: number;
  updatedAt: number;
};

export type BootstrapMode = "auto" | "copy" | "link" | "clone";

export type BootstrapEntry = {
  /** Ruta relativa al repo; nunca `.`, `.git` ni con `..`. */
  path: string;
  mode: BootstrapMode;
  /** Si falta y es obligatorio, la feature queda `blocked`. */
  required?: boolean;
};

/** Tipo de configuración local detectada; solo nombre y ruta, nunca contenido. */
export type BootstrapCandidateKind = "env" | "local" | "npm" | "tool" | "override";

export type BootstrapCandidate = {
  path: string;
  kind: BootstrapCandidateKind;
};

export type BootstrapDetection = {
  candidates: BootstrapCandidate[];
  /** `true` si había más de los que se devuelven. */
  truncated: boolean;
};

/** Recorte por agente de skills y MCPs; `null`/ausente hereda toda la base. */
export type AgentFilter = {
  skills?: string[] | null;
  mcps?: string[] | null;
};

export type ProviderDiscoveryFormat = "openai" | "openrouter" | "litellm";

/** Política de modelos por agente y por fase; no entra en la huella del contexto. */
export type ModelPolicy = {
  /** id de agente -> clave de modelo "provider/model" */
  agents?: Record<string, string>;
  /** tipo de step (coordinate, recon, plan, implement, verify, integrate) -> clave de modelo */
  steps?: Record<string, string>;
  /** modelo al que escalar cuando el barato falla o se pide */
  escalation?: string | null;
};

export type ProfileManifest = {
  id: string;
  name: string;
  description: string;
  version: number;
  agents: string[];
  skills: string[];
  mcps: string[];
  /** MCPs cuyas tools se listan directamente en vez de pasar por Code Mode. */
  directMcps?: string[];
  commands: string[];
  plugins: string[];
  /** Package specs del catálogo de plugins que se cargan con el perfil. */
  pluginPackages?: string[];
  models: string[];
  model?: string | null;
  /** Política de modelos por agente y fase; política de la app, fuera de la huella. */
  modelPolicy?: ModelPolicy;
  /** Descubrimiento de modelos por proveedor propio (`providers.<id>.discovery`). */
  providerDiscovery?: Record<string, ProviderDiscoveryFormat>;
  tools?: unknown;
  permissions: unknown[];
  agentFilters?: Record<string, AgentFilter>;
  createdAt: number;
  updatedAt: number;
};

/** Subperfil de un target: solo añade una capa de instrucciones AGENTS.md. */
export type Subprofile = {
  id: string;
  repoId?: string | null;
  name: string;
  instructions: string;
  version: number;
  createdAt: number;
  updatedAt: number;
};

export type McpInfo = {
  name: string;
  config: Record<string, unknown>;
  source: string;
};
export type SkillInfo = {
  id: string;
  name: string;
  description: string;
  path: string;
  source: string;
};

export type AssetInfo = {
  id: string;
  name: string;
  description: string;
  path: string;
  source: string;
};

export type Library = {
  agents: AssetInfo[];
  commands: AssetInfo[];
  plugins: AssetInfo[];
  skills: SkillInfo[];
  mcps: McpInfo[];
};

export type AppSettings = {
  version: number;
  worktreesRoot?: string | null;
  defaultProfileId?: string | null;
  suspendInactiveContexts?: boolean;
  contextIdleMinutes?: number;
};

export type ContextRuntimeState = "active" | "starting" | "suspended";

export type ContextRuntimeInfo = {
  contextHash: string;
  state: ContextRuntimeState;
  workspaces: string[];
  features: string[];
  baseUrl?: string | null;
  lastActivityAt: number;
  suspendedAt?: number | null;
  lastResumeMs?: number | null;
  lastFreedBytes?: number | null;
};

export type ServerInfo = {
  workspaceId: string;
  /** Huella del contexto que sirve el proceso (puede compartirse entre workspaces). */
  contextHash?: string;
  baseUrl: string;
  password: string;
  port: number;
  pid: number;
  /** Modelo por defecto del contexto. */
  model?: string | null;
  /** Modelos que ofrece el perfil del contexto. */
  models?: string[];
};

export type WorktreeStatus = {
  exists: boolean;
  dirty: boolean;
  branch?: string | null;
  path: string;
};

export type ProcessUsage = {
  pid: number;
  memoryBytes: number;
  cpuPercent: number;
};

export type SystemUsage = {
  cores: number;
  cpuPercent: number;
  memoryTotalBytes: number;
  memoryUsedBytes: number;
};

export type ResourceUsage = {
  app: ProcessUsage | null;
  workspace: ProcessUsage | null;
  system: SystemUsage;
};

export type Bootstrap = {
  workspaces: Workspace[];
  repos: Repo[];
  profiles: ProfileManifest[];
  subprofiles?: Subprofile[];
  settings: AppSettings;
  worktreesRoot: string;
  running: ServerInfo[];
  dataDir: string;
  opencodeBin: string | null;
  error: string | null;
  notices: string[];
};

export type ConfigOutcome = {
  workspace: Workspace;
  configPath: string;
  agentsPath: string;
  warnings: string[];
};

export type CreateWorkspaceInput = {
  name: string;
  repoId?: string | null;
  projectPath?: string | null;
  profileId?: string | null;
  mode?: WorkspaceMode;
  branch?: string | null;
  base?: string | null;
  worktreePath?: string | null;
  useExistingBranch?: boolean;
  fetch?: boolean;
  issue?: IssueRef | null;
  mcpNames?: string[];
  skills?: SkillRef[];
  model?: string | null;
};
