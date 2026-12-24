/** Puerto de ciclo de vida de workspaces (proceso opencode + config aislada). */
import type {
  ConfigOutcome,
  CreateWorkspaceInput,
  ServerInfo,
  SkillRef,
  WorktreeStatus,
} from "../../types";

export interface WorkspaceGateway {
  create(input: CreateWorkspaceInput): Promise<ConfigOutcome>;
  update(input: {
    id: string;
    mcpNames: string[];
    skills: SkillRef[];
    model: string | null;
    /** Activa la herramienta experimental `todowrite` en el workspace. */
    experimentalTodo: boolean;
    /** Mete read/edit/shell/... en el catálogo de Code Mode. */
    experimentalFullCodemode: boolean;
    /** Activa el índice experimental de assets de sesión (`session_asset`). */
    experimentalSessionAsset: boolean;
  }): Promise<ConfigOutcome>;
  setDisabled(input: {
    id: string;
    disabledMcps: string[];
    disabledSkills: string[];
  }): Promise<ConfigOutcome>;
  reapplyProfile(id: string): Promise<ConfigOutcome>;
  /** Actualiza la base congelada a la revisión actual del perfil del repo. */
  updateProfile(id: string): Promise<ConfigOutcome>;
  /** Instrucciones propias del worktree, en su capa del AGENTS.md combinado. */
  worktreeMd(id: string): Promise<string>;
  saveWorktreeMd(id: string, content: string): Promise<ConfigOutcome>;
  delete(
    id: string,
    options?: { removeWorktree?: boolean; force?: boolean; deleteDb?: boolean },
  ): Promise<void>;
  start(id: string): Promise<ServerInfo>;
  startProfile(workspaceId: string, profileId: string): Promise<ServerInfo>;
  stop(id: string): Promise<void>;
  status(): Promise<ServerInfo[]>;
  worktreeStatus(id: string): Promise<WorktreeStatus>;
  /**
   * Repara un workspace `worktree` en estado `missing`: recrea su worktree
   * desde el estado guardado. Confirmación en el caso de uso `RepairWorkspace`.
   */
  repair(id: string): Promise<ConfigOutcome>;
  log(id: string, lines?: number): Promise<string>;
}
