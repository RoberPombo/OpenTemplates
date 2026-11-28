/**
 * Reparación de un workspace `worktree` en estado `missing`.
 * Política: solo `worktree` (nunca `adhoc` ni `principal`), confirmación
 * explícita por el puerto ConfirmDialog explicando qué se va a recrear, y
 * ningún borrado. La reparación real (recrear worktree, rama, contexto)
 * la hace el gateway / comando `repair_workspace`.
 */
import type { ConfirmDialog } from "../repositories/Dialogs";
import type { WorkspaceGateway } from "../repositories/WorkspaceGateway";
import type { ConfigOutcome, Workspace } from "../../types";

export type RepairWorkspaceResult =
  | { repaired: false }
  | { repaired: true; outcome: ConfigOutcome };

export class RepairWorkspace {
  private readonly workspaces: WorkspaceGateway;
  private readonly confirm: ConfirmDialog;

  constructor(workspaces: WorkspaceGateway, confirm: ConfirmDialog) {
    this.workspaces = workspaces;
    this.confirm = confirm;
  }

  async execute(workspace: Workspace): Promise<RepairWorkspaceResult> {
    if (workspace.mode !== "worktree") {
      throw new Error("Solo se reparan workspaces worktree; los adhoc y principal no se tocan.");
    }
    const path = workspace.worktreePath ?? workspace.projectPath;
    const branch = workspace.branch ?? "(rama guardada)";
    const message = `¿Reparar el workspace «${workspace.name}»?\nSe recreará el worktree en «${path}» (rama «${branch}»).\nSi la rama no existe se recrea desde la base guardada o la principal. No se borra nada.`;
    if (!this.confirm.confirm(message)) {
      return { repaired: false };
    }
    const outcome = await this.workspaces.repair(workspace.id);
    return { repaired: true, outcome };
  }
}
