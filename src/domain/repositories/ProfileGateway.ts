/** Puerto de perfiles globales. */
import type { ProfileManifest, Subprofile } from "../../types";

export interface ProfileGateway {
  list(): Promise<ProfileManifest[]>;
  save(manifest: ProfileManifest): Promise<ProfileManifest>;
  /** Copia assets y AGENTS.md del origen y guarda el manifiesto nuevo. */
  duplicate(sourceId: string, manifest: ProfileManifest): Promise<ProfileManifest>;
  delete(id: string): Promise<void>;
  agentsMd(id: string): Promise<string>;
  saveAgentsMd(id: string, content: string): Promise<string>;
  /** Capa global de la plantilla: se pinta tras el AGENTS.md global real. */
  globalAgentsMd(id: string): Promise<string>;
  saveGlobalAgentsMd(id: string, content: string): Promise<string>;
  /** AGENTS.md real de la máquina (~/.config/opencode/AGENTS.md). */
  machineAgentsMd(): Promise<string>;
  saveMachineAgentsMd(content: string): Promise<void>;
  /** AGENTS.md real del repo asignado al perfil. */
  repoAgentsMd(repoId: string): Promise<string>;
  saveRepoAgentsMd(repoId: string, content: string): Promise<void>;
  /** Subperfiles de target: solo capa AGENTS.md. */
  listSubprofiles(): Promise<Subprofile[]>;
  saveSubprofile(subprofile: Subprofile): Promise<Subprofile>;
  deleteSubprofile(id: string): Promise<void>;
}
