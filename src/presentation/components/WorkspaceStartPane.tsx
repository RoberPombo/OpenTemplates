/** Estado de un workspace parado, suspendido o reanudando. */
import type { ContextRuntimeInfo, Workspace } from "../../types";
import { Button } from "./ui";

type Props = {
  workspace: Workspace;
  runtime?: ContextRuntimeInfo;
  suspended: boolean;
  resuming: boolean;
  onStart: () => void;
  /** Abre el diálogo de ajustes de la app con el cliente del contexto activo. */
  onOpenSettings?: () => void;
};

export function WorkspaceStartPane({
  workspace,
  runtime,
  suspended,
  resuming,
  onStart,
  onOpenSettings,
}: Props) {
  return (
    <div className="start-pane">
      <div className="start-card">
        <h2>
          {resuming
            ? "Reanudando contexto"
            : suspended
              ? "Contexto suspendido"
              : "Workspace parado"}
        </h2>
        <p className="muted">
          {suspended
            ? "El proceso se paró por inactividad para liberar recursos. La configuración, la DB y las sesiones siguen intactas; se reanuda al abrirlo o al pulsar Reanudar."
            : resuming
              ? "Se está levantando el proceso de opencode de este contexto."
              : "Al arrancarlo se lanza un proceso de opencode con su propia configuración. Nada de lo que hagas aquí afecta a los demás workspaces."}
        </p>
        {suspended && (runtime?.lastFreedBytes || runtime?.lastResumeMs) && (
          <p className="muted small-text">
            {runtime.lastFreedBytes
              ? `Última suspensión: ${Math.round(runtime.lastFreedBytes / 1024 / 1024)} MB liberados.`
              : ""}
            {runtime.lastFreedBytes && runtime.lastResumeMs ? " " : ""}
            {runtime.lastResumeMs ? `Última reanudación: ${runtime.lastResumeMs} ms.` : ""}
          </p>
        )}
        <div className="start-stats">
          <div>
            <strong>{workspace.mcpNames.length}</strong>
            <span>MCPs</span>
          </div>
          <div>
            <strong>{workspace.skills.length}</strong>
            <span>skills</span>
          </div>
          <div>
            <strong>{workspace.agents.length}</strong>
            <span>agentes</span>
          </div>
          <div>
            <strong>{workspace.plugins.length}</strong>
            <span>plugins</span>
          </div>
          <div>
            <strong>{workspace.model ?? "global"}</strong>
            <span>modelo</span>
          </div>
        </div>
        <div className="row">
          <Button variant="primary" onClick={onStart} disabled={resuming || workspace.missing}>
            {resuming ? "Reanudando…" : suspended ? "Reanudar contexto" : "Arrancar workspace"}
          </Button>
          <Button onClick={onOpenSettings}>Configurar</Button>
        </div>
      </div>
    </div>
  );
}
