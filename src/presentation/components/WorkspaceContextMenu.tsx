/**
 * Menú contextual de un workspace en la barra lateral: abrir, arrancar/parar,
 * reparar y eliminar sin llenar la cabecera de botones.
 */
import { ContextMenu } from "@base-ui/react/context-menu";
import type { ReactNode } from "react";
import type { Workspace } from "../../types";

type Props = {
  workspace: Workspace;
  running: boolean;
  starting: boolean;
  suspended: boolean;
  canRepair: boolean;
  onOpen: () => void;
  onStart: () => void;
  onStop: () => void;
  onRepair: () => void;
  onDelete: () => void;
  children: ReactNode;
};

export function WorkspaceContextMenu({
  workspace,
  running,
  starting,
  suspended,
  canRepair,
  onOpen,
  onStart,
  onStop,
  onRepair,
  onDelete,
  children,
}: Props) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger className="workspace-context-trigger">{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Positioner className="context-menu-positioner" sideOffset={6}>
          <ContextMenu.Popup className="context-menu">
            <div className="context-menu-label">{workspace.name}</div>
            <ContextMenu.Item className="context-menu-item" onClick={onOpen}>
              Abrir workspace
            </ContextMenu.Item>
            {running ? (
              <ContextMenu.Item className="context-menu-item" onClick={onStop}>
                Parar workspace
              </ContextMenu.Item>
            ) : (
              <ContextMenu.Item
                className="context-menu-item"
                onClick={onStart}
                disabled={starting || workspace.missing}
              >
                {starting ? "Arrancando…" : suspended ? "Reanudar contexto" : "Arrancar workspace"}
              </ContextMenu.Item>
            )}
            {canRepair && (
              <ContextMenu.Item className="context-menu-item" onClick={onRepair}>
                Reparar worktree
              </ContextMenu.Item>
            )}
            <ContextMenu.Separator className="context-menu-separator" />
            <ContextMenu.Item className="context-menu-item danger" onClick={onDelete}>
              Eliminar workspace…
            </ContextMenu.Item>
          </ContextMenu.Popup>
        </ContextMenu.Positioner>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
