/**
 * Docks del workspace: un único panel activo, persistencia de la pestaña en
 * preferencias y acciones de los comandos (panel.toggle, terminal, diff…).
 */
import { useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ChatGateway, ChatServer } from "../../domain/repositories/ChatGateway";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { ServerInfo } from "../../types";
import { useCommandAction } from "../context/CommandActions";
import { isInspectorTab, type WorkspaceDockTab } from "../components/DockRail";
import type { SettingsSectionId } from "../components/settings/navigation";

type Input = {
  root: CompositionRoot;
  workspaceId: string;
  server?: ServerInfo;
  client: ChatServer | null;
  terminalGateway: ReturnType<CompositionRoot["provideTerminalGateway"]> | null;
  onOpenSettings?: (client: ChatGateway | null, section?: SettingsSectionId) => void;
  onToggleSessions?: () => void;
};

export function useWorkspaceDocks({
  root,
  workspaceId,
  server,
  client,
  terminalGateway,
  onOpenSettings,
  onToggleSessions,
}: Input) {
  // Un único panel activo a la vez: el riel derecho decide cuál se ve y el
  // panel se abre a su izquierda, nunca debajo del chat.
  const [dock, setDock] = useState<WorkspaceDockTab | null>(() => {
    if (root.preferences.get(prefKeys.terminalOpen) === "1") return "terminal";
    if (root.preferences.get(prefKeys.previewOpen) === "1") return "vista";
    if (root.preferences.get(prefKeys.panelOpen) === "0") return null;
    const saved = root.preferences.get(prefKeys.panelTab(workspaceId));
    return saved === "contexto" ||
      saved === "cambios" ||
      saved === "ficheros" ||
      saved === "logs" ||
      saved === "media"
      ? saved
      : "resumen";
  });

  /** Guarda qué panel está abierto para recordarlo al volver al workspace. */
  function persistDock(next: WorkspaceDockTab | null) {
    const inspector = next !== null && isInspectorTab(next);
    root.preferences.set(prefKeys.panelOpen, inspector ? "1" : "0");
    root.preferences.set(prefKeys.terminalOpen, next === "terminal" ? "1" : "0");
    root.preferences.set(prefKeys.previewOpen, next === "vista" ? "1" : "0");
    if (inspector) root.preferences.set(prefKeys.panelTab(workspaceId), next);
  }

  function toggleDock(tab: WorkspaceDockTab) {
    const next = dock === tab ? null : tab;
    setDock(next);
    persistDock(next);
  }

  function openDock(tab: WorkspaceDockTab) {
    setDock(tab);
    persistDock(tab);
  }

  function closeDock() {
    setDock(null);
    persistDock(null);
  }

  function togglePanel() {
    const openInspector = dock !== null && isInspectorTab(dock);
    if (openInspector) toggleDock(dock);
    else openDock("resumen");
  }

  function toggleTerminal() {
    toggleDock("terminal");
  }

  function togglePreview() {
    toggleDock("vista");
  }

  function openChanges() {
    openDock("cambios");
  }

  function toggleChanges() {
    if (dock === "cambios") closeDock();
    else openChanges();
  }

  function closeActivePanel() {
    closeDock();
  }

  useCommandAction("workspace.settings", () => onOpenSettings?.(client));
  useCommandAction(
    "panel.toggle",
    togglePanel,
    Boolean(server),
    "Arranca el workspace para abrir el panel.",
  );
  useCommandAction(
    "panel.sessions",
    () => onToggleSessions?.(),
    Boolean(server && onToggleSessions),
    "Arranca el workspace para ver sus sesiones.",
  );
  useCommandAction(
    "panel.terminal",
    toggleTerminal,
    Boolean(server && terminalGateway),
    "Arranca el workspace para abrir el terminal.",
  );
  useCommandAction(
    "panel.diff",
    toggleChanges,
    Boolean(server),
    "Arranca el workspace para revisar cambios.",
  );
  useCommandAction(
    "panel.preview",
    togglePreview,
    Boolean(server),
    "Arranca el workspace para ver la app en marcha.",
  );
  useCommandAction(
    "panel.close",
    closeActivePanel,
    Boolean(server && dock),
    "No hay ningún panel abierto.",
  );

  return {
    dock,
    toggleDock,
    openDock,
    closeDock,
    togglePanel,
    toggleTerminal,
    togglePreview,
    openChanges,
    toggleChanges,
    closeActivePanel,
  };
}
