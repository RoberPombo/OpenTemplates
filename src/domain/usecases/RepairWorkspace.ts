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

export function repairWorkspaceMessage(workspace: Workspace): string {
  const path = workspace.worktreePath ?? workspace.projectPath;
  const branch = workspace.branch ?? "(rama guardada)";
  return [
    `¿Reparar el workspace «${workspace.name}»?`,
    `Se recreará el worktree en «${path}».`,
    `Rama: «${branch}».`,
    "Si la rama local ya no existe, se recreará desde la base guardada o la rama principal del repo.",
    "No se borrará nada; si la ruta existe y tiene contenido, la reparación fallará sin tocarla.",
  ].join("\n");
}

export class RepairWorkspace {
  private readonly workspaces: WorkspaceGateway;
  private readonly confirm: ConfirmDialog;

  constructor(workspaces: WorkspaceGateway, confirm: ConfirmDialog) {
    this.workspaces = workspaces;
    this.confirm = confirm;
  }

  async execute(workspace: Workspace): Promise<RepairWorkspaceResult> {
    if (workspace.mode !== "worktree") {
      throw new Error(
        "Solo se pueden reparar workspaces de tipo worktree; los adhoc y principal no se tocan.",
      );
    }
    if (!this.confirm.confirm(repairWorkspaceMessage(workspace))) {
      return { repaired: false };
    }
    const outcome = await this.workspaces.repair(workspace.id);
    return { repaired: true, outcome };
  }
}
