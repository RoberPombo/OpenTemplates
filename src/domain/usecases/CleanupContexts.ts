/**
 * Borrado manual de contextos de opencode sin uso.
 * Política: nunca borra por iniciativa propia; pide confirmación explícita con
 * recuento y espacio liberado. El comando Rust revalida referencias y servidores.
 */
import { formatBytes, totalBytes } from "../contexts/gc";
import type { ConfirmDialog, ConfirmOptions } from "../repositories/Dialogs";
import type { ContextsGateway } from "../repositories/ContextsGateway";
import type { ContextGcCandidate, ContextGcOutcome } from "../../types";

const CLEANUP_OPTIONS: ConfirmOptions = {
  title: "Borrar contextos",
  confirmLabel: "Borrar",
  tone: "danger",
};

export class CleanupContexts {
  private readonly contexts: ContextsGateway;
  private readonly confirm: ConfirmDialog;

  constructor(contexts: ContextsGateway, confirm: ConfirmDialog) {
    this.contexts = contexts;
    this.confirm = confirm;
  }

  async execute(candidates: ContextGcCandidate[]): Promise<ContextGcOutcome | null> {
    if (candidates.length === 0) return null;
    const count = candidates.length;
    const what = count === 1 ? "1 contexto" : `${count} contextos`;
    const message =
      `¿Borrar ${what} de opencode?\n` +
      `Se liberarán ${formatBytes(totalBytes(candidates))} y se perderán sus sesiones y su configuración materializada.\n` +
      "No se puede deshacer. No se tocará ningún contexto asociado a un workspace ni ninguno con servidor activo.";
    if (!(await this.confirm.confirm(message, CLEANUP_OPTIONS))) return null;
    return this.contexts.delete(candidates.map((candidate) => candidate.hash));
  }
}
