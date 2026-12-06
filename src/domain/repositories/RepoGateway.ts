/** Puerto de repositorios git dados de alta en la app. */
import type { Repo } from "../../types";

export interface RepoGateway {
  list(): Promise<Repo[]>;
  add(path: string): Promise<Repo>;
  refresh(id: string): Promise<Repo>;
  /** El perfil del repo es la base de todos sus worktrees. */
  setProfile(id: string, profileId: string | null): Promise<Repo>;
  remove(id: string): Promise<void>;
}
