/**
 * Estado y acciones del shell de la app: selección/contexto/carreras,
 * acordeón y sesiones activas de la barra lateral, paleta de comandos,
 * atajos globales y acciones del menú contextual de workspace.
 */
import { useCallback, useEffect, useMemo, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { prefKeys } from "../../domain/repositories/Preferences";
import { folderName } from "../../domain/shared";
import { buildPaletteCommands } from "../../domain/palette/catalog";
import { resolvePaletteAction } from "../../domain/palette/actions";
import { resolveShortcut } from "../../domain/palette/keybindings";
import { sessionProfile, type SessionProfile } from "../../domain/chat/sessions";
import type { ChatGateway } from "../../domain/repositories/ChatGateway";
import type { Workspace } from "../../types";
import { useCommandActions, useCommandAction } from "../context/CommandActions";
import { useShortcuts } from "./useShortcuts";
import { useUpdater } from "./useUpdater";
import type { useWorkspaces } from "./useWorkspaces";
import type { SettingsSectionId } from "../components/SettingsDialog";

type ShellInput = {
  ws: ReturnType<typeof useWorkspaces>;
  clearFeatureSelection: () => void;
};

export function useAppShellState({ ws, clearFeatureSelection }: ShellInput) {
  const root = useAppContext();
  const {
    boot,
    workspaces,
    repos,
    profiles,
    running,
    contexts,
    selectedId,
    selected,
    recentWorkspaceIds,
    select,
    start,
    stop,
    remove,
    repair,
  } = ws;
  const shortcuts = useShortcuts();
  const { entries, run: runRegisteredAction } = useCommandActions();
  const updater = useUpdater();

  const [creating, setCreating] = useState(false);
  const [creatingFeature, setCreatingFeature] = useState(false);
  const [settings, setSettings] = useState<{
    section: SettingsSectionId;
    client?: ChatGateway | null;
  } | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  /** Workspace desplegado en la barra lateral (acordeón: uno a la vez). */
  const [expandedId, setExpandedId] = useState<string | null>(null);
  /** Sesión que el chat debe abrir tras elegirla en la barra lateral. */
  const [openSessionRequest, setOpenSessionRequest] = useState<{
    workspaceId: string;
    sessionId: string;
  } | null>(null);
  /** Ficha flotante al pasar el ratón por el nombre de un workspace. */
  const [hovered, setHovered] = useState<{ id: string; top: number; left: number } | null>(null);
  /** Sesión activa que el chat va notificando por workspace. */
  const [activeSessions, setActiveSessions] = useState<Record<string, string | null>>({});
  /** Carreras vivas por workspace, para avisar al parar/eliminar desde el menú. */
  const [liveRaces, setLiveRaces] = useState<Record<string, boolean>>({});
  /** Contexto (perfil) activo de cada workspace, para leer sus sesiones. */
  const [contextHashes, setContextHashes] = useState<Record<string, string | undefined>>({});
  /** Perfil activo de cada workspace, para etiquetar las sesiones nuevas. */
  const [activeProfileIds, setActiveProfileIds] = useState<Record<string, string | null>>({});

  const settingsServer = selected ? running[selected.id] : undefined;
  // El gateway se recrea solo cuando cambian los datos de conexión del servidor,
  // igual que en WorkspaceView: `settingsServer` cambia de identidad en cada
  // sondeo y recrearlo reiniciaría efectos del diálogo.
  // oxlint-disable react/memo-dependencies, react-hooks/exhaustive-deps -- gateway estable por URL/contraseña
  const settingsClient = useMemo(
    () => (settingsServer ? root.provideChatGateway(settingsServer) : null),
    [root, settingsServer?.baseUrl, settingsServer?.password],
  );
  // oxlint-enable react/memo-dependencies, react-hooks/exhaustive-deps

  const paletteCommands = useMemo(
    () =>
      buildPaletteCommands({
        workspace: selected
          ? {
              id: selected.id,
              name: selected.name,
              detail:
                selected.mode === "worktree"
                  ? (selected.branch ?? folderName(selected.projectPath))
                  : selected.projectPath,
            }
          : null,
        workspaces: workspaces.map((workspace) => ({
          id: workspace.id,
          name: workspace.name,
          detail:
            workspace.mode === "worktree"
              ? (workspace.branch ?? folderName(workspace.projectPath))
              : workspace.projectPath,
        })),
        recentWorkspaceIds,
        hasServer: Boolean(selected && running[selected.id]),
        handlers: entries,
        shortcuts: shortcuts.overrides,
      }),
    [selected, workspaces, recentWorkspaceIds, running, entries, shortcuts.overrides],
  );

  const runPaletteAction = useCallback(
    (id: string) => {
      const action = resolvePaletteAction(id, { workspaces, selectedId, handlers: entries });
      switch (action.kind) {
        case "create":
          setCreating(true);
          return true;
        case "select":
          select(action.workspaceId);
          return true;
        case "cycle":
          if (!action.workspaceId) return false;
          select(action.workspaceId);
          return true;
        case "openPalette":
          setPaletteOpen(true);
          return true;
        case "delegate":
          return runRegisteredAction(action.id);
        case "unknown":
          return false;
      }
    },
    [workspaces, selectedId, select, runRegisteredAction, entries],
  );

  useEffect(() => {
    // La lista desplegada pertenece al workspace seleccionado: si la selección
    // cambia por otra vía (paleta, alta, borrado), el acordeón se pliega.
    // oxlint-disable-next-line react/set-state-in-effect -- reset intencional al cambiar de selección
    if (expandedId && expandedId !== selectedId) setExpandedId(null);
  }, [expandedId, selectedId]);

  const handleContextChange = useCallback(
    (workspaceId: string, contextHash: string | undefined, profileId: string | null) => {
      setContextHashes((prev) =>
        prev[workspaceId] === contextHash ? prev : { ...prev, [workspaceId]: contextHash },
      );
      setActiveProfileIds((prev) =>
        prev[workspaceId] === profileId ? prev : { ...prev, [workspaceId]: profileId },
      );
    },
    [],
  );

  const handleLiveRaceChange = useCallback((workspaceId: string, live: boolean) => {
    setLiveRaces((prev) => (prev[workspaceId] === live ? prev : { ...prev, [workspaceId]: live }));
  }, []);

  /** Servidor del contexto activo (perfil) del workspace, o el de por defecto. */
  function serverFor(workspaceId: string) {
    const hash = contextHashes[workspaceId];
    if (hash) {
      const found = contexts.find(
        (context) => context.workspaceId === workspaceId && context.contextHash === hash,
      );
      if (found) return found;
    }
    return running[workspaceId];
  }

  /** Perfil activo del workspace; si aún no se abrió, el suyo por defecto. */
  function activeProfileFor(workspace: Workspace): SessionProfile | null {
    const id = activeProfileIds[workspace.id] ?? workspace.profileId ?? profiles[0]?.id ?? null;
    const profile = profiles.find((item) => item.id === id);
    return profile ? sessionProfile(profile) : null;
  }

  /** Abre una sesión del workspace y deja la selección lista para el chat. */
  function openWorkspaceSession(workspaceId: string, sessionId: string) {
    const server = serverFor(workspaceId);
    if (server) {
      root.preferences.set(
        prefKeys.session(workspaceId, server.contextHash ?? "default"),
        sessionId,
      );
    }
    if (selectedId !== workspaceId) select(workspaceId);
    setExpandedId(workspaceId);
    setActiveSessions((prev) =>
      prev[workspaceId] === sessionId ? prev : { ...prev, [workspaceId]: sessionId },
    );
    setOpenSessionRequest({ workspaceId, sessionId });
  }

  function handleSessionChange(workspaceId: string, sessionId: string | null) {
    setActiveSessions((prev) =>
      prev[workspaceId] === sessionId ? prev : { ...prev, [workspaceId]: sessionId },
    );
  }

  /** Sesión abierta del workspace; si aún no se visitó, la guardada en preferencias. */
  function activeSessionFor(workspace: Workspace): string | null {
    if (Object.prototype.hasOwnProperty.call(activeSessions, workspace.id)) {
      return activeSessions[workspace.id] ?? null;
    }
    const server = serverFor(workspace.id);
    if (!server) return null;
    return root.preferences.get(prefKeys.session(workspace.id, server.contextHash ?? "default"));
  }

  function showWorkspaceCard(workspace: Workspace, target: HTMLElement) {
    const rect = target.getBoundingClientRect();
    const sidebar = target.closest(".sidebar");
    const left = (sidebar?.getBoundingClientRect().right ?? rect.right) + 10;
    setHovered({
      id: workspace.id,
      top: Math.max(8, rect.top - 6),
      left: Math.max(8, Math.min(left, window.innerWidth - 340)),
    });
  }

  function openWorkspaceFromMenu(workspace: Workspace) {
    clearFeatureSelection();
    select(workspace.id);
    setExpandedId(workspace.id);
    setHovered(null);
  }

  function startWorkspaceFromMenu(workspace: Workspace) {
    void start(workspace.id);
  }

  async function stopWorkspaceFromMenu(workspace: Workspace) {
    if (liveRaces[workspace.id]) {
      const accepted = await root.confirm.confirm(
        "Hay una arena en curso. Si paras el workspace, sus corridas se interrumpirán y quedarán como fallidas. ¿Parar igualmente?",
        { title: "Parar workspace", confirmLabel: "Parar", tone: "danger" },
      );
      if (!accepted) return false;
    }
    const server = serverFor(workspace.id);
    if (server) {
      // Cierra los PTY antes que el proceso, igual que hace la cabecera del workspace.
      const gateway = root.provideTerminalGateway(server);
      const location = { directory: workspace.projectPath };
      try {
        const infos = await gateway.list(location);
        await Promise.all(
          infos.map((info) => gateway.remove(location, info.id).catch(() => undefined)),
        );
      } catch {
        // El servidor puede haberse caído ya; la parada sigue adelante.
      }
    }
    await stop(workspace.id);
    return true;
  }

  /** Para y arranca el workspace para que cargue la config global actualizada. */
  async function restartWorkspaceFromMenu(workspace: Workspace) {
    if (!(await stopWorkspaceFromMenu(workspace))) return;
    await start(workspace.id);
  }

  function repairWorkspaceFromMenu(workspace: Workspace) {
    void repair(workspace.id);
  }

  async function deleteWorkspaceFromMenu(workspace: Workspace) {
    if (liveRaces[workspace.id]) {
      const accepted = await root.confirm.confirm(
        "Hay una arena en curso. Si eliminas el workspace, sus corridas se interrumpirán. Los worktrees de la arena quedan en la raíz de worktrees para revisarlos o borrarlos a mano. ¿Continuar?",
        { title: "Eliminar workspace", confirmLabel: "Eliminar", tone: "danger" },
      );
      if (!accepted) return;
    }
    if (expandedId === workspace.id) setExpandedId(null);
    await remove(workspace.id);
  }

  useCommandAction(
    "workspace.stop",
    () => {
      if (selected) void stopWorkspaceFromMenu(selected);
    },
    Boolean(selected && serverFor(selected.id)),
    "El workspace ya está parado.",
  );
  useCommandAction(
    "workspace.delete",
    () => {
      if (selected) void deleteWorkspaceFromMenu(selected);
    },
    Boolean(selected),
    "Selecciona un workspace.",
  );

  useEffect(() => {
    function onKeyDown(event: globalThis.KeyboardEvent) {
      if (paletteOpen) return;
      // Los modales existentes gestionan su propia interacción; no actuamos detrás.
      if (document.querySelector(".modal-backdrop")) return;
      const target = event.target instanceof HTMLElement ? event.target : null;
      const tag = target?.tagName.toLowerCase();
      const inComposer = tag === "textarea";
      const inEditable =
        inComposer || tag === "input" || tag === "select" || Boolean(target?.isContentEditable);
      const action = resolveShortcut(
        {
          key: event.key,
          code: event.code,
          ctrlKey: event.ctrlKey,
          metaKey: event.metaKey,
          shiftKey: event.shiftKey,
          altKey: event.altKey,
          defaultPrevented: event.defaultPrevented,
        },
        { paletteOpen, inComposer, inEditable },
        shortcuts.bindings,
      );
      if (!action) return;
      if (runPaletteAction(action)) event.preventDefault();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [paletteOpen, runPaletteAction, shortcuts.bindings]);

  const sharedWith = useMemo(() => {
    if (!selected) return [];
    const hash = running[selected.id]?.contextHash;
    if (!hash) return [];
    return Object.values(running)
      .filter((server) => server.contextHash === hash && server.workspaceId !== selected.id)
      .map(
        (server) =>
          workspaces.find((item) => item.id === server.workspaceId)?.name ?? server.workspaceId,
      );
  }, [running, selected, workspaces]);

  const selectedProfileId = selected?.profileId;
  const selectedProfileVersion = selected?.profileVersion;
  const profileName = useMemo(() => {
    if (!selectedProfileId) return null;
    const profile = profiles.find((item) => item.id === selectedProfileId);
    return profile
      ? `${profile.name} · v${selectedProfileVersion ?? profile.version}`
      : selectedProfileId;
  }, [selectedProfileId, selectedProfileVersion, profiles]);

  const selectedRepoId = selected?.repoId;
  const selectedRepoPath = useMemo(() => {
    if (!selectedRepoId) return null;
    return repos.find((repo) => repo.id === selectedRepoId)?.path ?? null;
  }, [selectedRepoId, repos]);

  function toggleExpanded(id: string) {
    setExpandedId((prev) => (prev === id ? null : id));
  }

  function activateWorkspace(id: string) {
    clearFeatureSelection();
    select(id);
    toggleExpanded(id);
    setHovered(null);
  }

  const hoveredWorkspace = hovered
    ? (workspaces.find((workspace) => workspace.id === hovered.id) ?? null)
    : null;

  return {
    root,
    boot,
    shortcuts,
    updater,
    creating,
    setCreating,
    creatingFeature,
    setCreatingFeature,
    settings,
    setSettings,
    paletteOpen,
    setPaletteOpen,
    expandedId,
    openSessionRequest,
    setOpenSessionRequest,
    hovered,
    setHovered,
    activeSessions,
    liveRaces,
    contextHashes,
    settingsClient,
    paletteCommands,
    runPaletteAction,
    sharedWith,
    profileName,
    selectedRepoPath,
    serverFor,
    openWorkspaceSession,
    handleSessionChange,
    showWorkspaceCard,
    activeSessionFor,
    activeProfileFor,
    openWorkspaceFromMenu,
    startWorkspaceFromMenu,
    stopWorkspaceFromMenu,
    restartWorkspaceFromMenu,
    repairWorkspaceFromMenu,
    deleteWorkspaceFromMenu,
    toggleExpanded,
    activateWorkspace,
    hoveredWorkspace,
    handleContextChange,
    handleLiveRaceChange,
  };
}

export type AppShellState = ReturnType<typeof useAppShellState>;
