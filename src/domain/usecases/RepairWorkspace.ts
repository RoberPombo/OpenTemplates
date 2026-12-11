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

const REPAIR_OPTIONS = {
  title: "Reparar workspace",
  confirmLabel: "Reparar",
} as const;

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
    const message =
      `¿Reparar el workspace «${workspace.name}»?\n` +
      `Se recreará el worktree en «${path}» sobre la rama «${branch}».\n` +
      "Si la rama ya no existe, se recrea desde la base guardada o la rama principal del repo.\n" +
      "No se borra nada; si la ruta existe y tiene contenido, la reparación fallará sin tocarla.";
    if (!(await this.confirm.confirm(message, REPAIR_OPTIONS))) {
      return { repaired: false };
    }
    const outcome = await this.workspaces.repair(workspace.id);
    return { repaired: true, outcome };
  }
}
