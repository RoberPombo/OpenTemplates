import { lazy, Suspense, useCallback, useEffect, useMemo, useState } from "react";
import { errorText, folderName } from "./domain/shared";
import { prefKeys } from "./domain/repositories/Preferences";
import { useWorkspaces } from "./presentation/hooks/useWorkspaces";
import { useFeatures } from "./presentation/hooks/useFeatures";
import type { SettingsSectionId } from "./presentation/components/SettingsDialog";
import { ConfirmHost } from "./presentation/components/ConfirmHost";
import { WorkspaceContextMenu } from "./presentation/components/WorkspaceContextMenu";
import { useCommandActions, useCommandAction } from "./presentation/context/CommandActions";
import { buildPaletteCommands } from "./domain/palette/catalog";
import { resolvePaletteAction } from "./domain/palette/actions";
import { resolveShortcut } from "./domain/palette/keybindings";
import { useShortcuts } from "./presentation/hooks/useShortcuts";
import { Button } from "./presentation/components/ui";
import { ARENA_SLOT_ID } from "./presentation/components/arenaSlot";
import { useUpdater } from "./presentation/hooks/useUpdater";
import { useAppContext } from "./presentation/context/AppContext";
import type { ServerInfo, Workspace } from "./types";
import type { ChatGateway } from "./domain/repositories/ChatGateway";
import { sessionProfile, type SessionProfile } from "./domain/chat/sessions";
import "./styles.css";

/** La vista del workspace solo se carga al abrir uno (incluido el del arranque). */
const WorkspaceView = lazy(() =>
  import("./presentation/components/WorkspaceView").then((module) => ({
    default: module.WorkspaceView,
  })),
);
const SettingsDialog = lazy(() =>
  import("./presentation/components/SettingsDialog").then((module) => ({
    default: module.SettingsDialog,
  })),
);
/** La vista de feature solo se carga al abrir una. */
const FeatureView = lazy(() =>
  import("./presentation/components/FeatureView").then((module) => ({
    default: module.FeatureView,
  })),
);
/** El alta de una feature solo se monta al abrir su diálogo. */
const FeatureDialog = lazy(() =>
  import("./presentation/components/FeatureDialog").then((module) => ({
    default: module.FeatureDialog,
  })),
);
/** La confirmación de borrado solo se monta al pedirla. */
const DeleteFeatureDialog = lazy(() =>
  import("./presentation/components/DeleteFeatureDialog").then((module) => ({
    default: module.DeleteFeatureDialog,
  })),
);
/** El aviso de actualización solo se monta cuando el updater encuentra una. */
const UpdateDialog = lazy(() =>
  import("./presentation/components/UpdateDialog").then((module) => ({
    default: module.UpdateDialog,
  })),
);
/** El alta de un workspace solo se monta al abrir su wizard. */
const CreateWorkspace = lazy(() =>
  import("./presentation/components/CreateWorkspace").then((module) => ({
    default: module.CreateWorkspace,
  })),
);
/** La lista de sesiones solo se monta al desplegar un workspace en marcha. */
const WorkspaceSessions = lazy(() =>
  import("./presentation/components/WorkspaceSessions").then((module) => ({
    default: module.WorkspaceSessions,
  })),
);
/** La ficha solo se pide al pasar el ratón por un workspace. */
const WorkspaceMetaCard = lazy(() =>
  import("./presentation/components/WorkspaceMetaCard").then((module) => ({
    default: module.WorkspaceMetaCard,
  })),
);
/** La paleta solo se monta al abrirla. */
const CommandPalette = lazy(() =>
  import("./presentation/components/CommandPalette").then((module) => ({
    default: module.CommandPalette,
  })),
);
const PerformanceCapture = import.meta.env.DEV
  ? lazy(() => import("./presentation/components/PerformanceCapture"))
  : null;

function App() {
  const {
    boot,
    workspaces,
    repos,
    profiles,
    subprofiles,
    library,
    worktreesRoot,
    running,
    contexts,
    runtimeFor,
    selectedId,
    selected,
    recentWorkspaceIds,
    groups,
    startingId,
    notice,
    unseen,
    fatal,
    select,
    start,
    stop,
    remove,
    repair,
    updated,
    updateProfile,
    profileCreated,
    created,
    refreshLibrary,
    markUnseen,
    setNotice,
    setRepos,
    setProfiles,
    setSubprofiles,
    setWorktreesRoot,
  } = useWorkspaces();
  const featuresState = useFeatures(boot?.settings.defaultProfileId ?? null);
  const root = useAppContext();
  const shortcuts = useShortcuts();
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
  const { entries, run: runRegisteredAction } = useCommandActions();
  const updater = useUpdater();

  const settingsServer = selected ? running[selected.id] : undefined;
  // El gateway se recrea solo cuando cambian los datos de conexión del servidor,
  // igual que en WorkspaceView: `settingsServer` cambia de identidad en cada
  // sondeo y recrearlo reiniciaría efectos del diálogo.
  // oxlint-disable react-hooks/exhaustive-deps -- gateway estable por URL/contraseña
  const settingsClient = useMemo(
    () => (settingsServer ? root.provideChatGateway(settingsServer) : null),
    [root, settingsServer?.baseUrl, settingsServer?.password],
  );
  // oxlint-enable react-hooks/exhaustive-deps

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
    if (expandedId && expandedId !== selectedId) setExpandedId(null);
  }, [expandedId, selectedId]);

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

  /** Abre un workspace desde el menú contextual sin plegar el que ya estaba abierto. */
  function openWorkspaceFromMenu(workspace: Workspace) {
    featuresState.clearSelection();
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

  if (fatal) {
    return (
      <main className="fatal">
        <h1>OpenTemplates no pudo arrancar</h1>
        <p>{fatal}</p>
        <Button variant="primary" onClick={() => window.location.reload()}>
          Reintentar
        </Button>
      </main>
    );
  }

  if (!boot) {
    return <main className="fatal muted">Cargando…</main>;
  }

  function toggleExpanded(id: string) {
    setExpandedId((prev) => (prev === id ? null : id));
  }

  function activateWorkspace(id: string) {
    featuresState.clearSelection();
    select(id);
    toggleExpanded(id);
    setHovered(null);
  }

  /** Servidor del contexto activo (perfil) del workspace, o el de por defecto. */
  function serverFor(workspaceId: string): ServerInfo | undefined {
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

  const hoveredWorkspace = hovered
    ? (workspaces.find((workspace) => workspace.id === hovered.id) ?? null)
    : null;

  function renderWorkspace(workspace: Workspace) {
    const server = serverFor(workspace.id);
    const isRunning = Boolean(server);
    const contextState = runtimeFor(
      workspace.id,
      contextHashes[workspace.id] ?? workspace.contextHash,
    )?.state;
    const dotClass = isRunning || contextState === "active" ? "live" : (contextState ?? "");
    const expanded = expandedId === workspace.id;
    return (
      <div key={workspace.id} className={`workspace-node ${expanded ? "expanded" : ""}`}>
        <WorkspaceContextMenu
          workspace={workspace}
          running={isRunning}
          starting={startingId === workspace.id}
          suspended={contextState === "suspended"}
          canRepair={Boolean(workspace.missing && workspace.mode === "worktree")}
          onOpen={() => openWorkspaceFromMenu(workspace)}
          onStart={() => startWorkspaceFromMenu(workspace)}
          onStop={() => void stopWorkspaceFromMenu(workspace)}
          onRepair={() => repairWorkspaceFromMenu(workspace)}
          onDelete={() => void deleteWorkspaceFromMenu(workspace)}
        >
          <button
            className={`workspace-item ${
              featuresState.selected ? "" : selectedId === workspace.id ? "active" : ""
            } ${workspace.missing ? "missing" : ""}`}
            aria-expanded={expanded}
            onClick={() => activateWorkspace(workspace.id)}
          >
            <span
              className={`dot ${dotClass}`}
              title={
                isRunning
                  ? "Contexto activo"
                  : contextState === "suspended"
                    ? "Contexto suspendido"
                    : contextState === "starting"
                      ? "Contexto arrancando"
                      : undefined
              }
            />
            <span
              className="workspace-name"
              onMouseEnter={(event) => showWorkspaceCard(workspace, event.currentTarget)}
              onMouseLeave={() => setHovered(null)}
            >
              {workspace.name}
            </span>
            {workspace.missing && (
              <span className="workspace-missing" title="Carpeta no encontrada">
                !
              </span>
            )}
            {unseen[workspace.id] > 0 && (
              <span
                className="unseen-badge"
                title={`${unseen[workspace.id]} aviso${unseen[workspace.id] === 1 ? "" : "s"} sin ver`}
              >
                {unseen[workspace.id]}
              </span>
            )}
            <span className={`workspace-chevron ${expanded ? "open" : ""}`} aria-hidden="true">
              ›
            </span>
          </button>
        </WorkspaceContextMenu>
        {expanded &&
          (server ? (
            <Suspense
              fallback={
                <p className="workspace-sessions-empty muted small-text">Cargando sesiones…</p>
              }
            >
              <WorkspaceSessions
                workspace={workspace}
                server={server}
                activeSessionId={activeSessionFor(workspace)}
                profile={activeProfileFor(workspace)}
                profiles={profiles}
                onOpenSession={openWorkspaceSession}
              />
            </Suspense>
          ) : (
            <p className="workspace-sessions-empty muted small-text">
              {contextState === "suspended"
                ? "Contexto suspendido. Se reanuda al abrir el workspace."
                : contextState === "starting"
                  ? "Arrancando el contexto…"
                  : "Arranca el workspace para ver y crear sesiones."}
            </p>
          ))}
      </div>
    );
  }

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">◒</span>
          <div>
            <strong>OpenTemplates</strong>
            <span className="muted">workspaces</span>
          </div>
        </div>

        <button className="new-workspace" onClick={() => setCreating(true)}>
          <span>+</span> Nuevo workspace
        </button>

        <nav className="workspace-list" onScroll={() => setHovered(null)}>
          {groups.map((group) => (
            <div key={group.key || "loose"} className="workspace-group">
              <div className="group-head" title={group.subtitle}>
                <span>{group.title}</span>
                <span className="group-count">{group.items.length}</span>
              </div>
              {group.items.map(renderWorkspace)}
            </div>
          ))}
          {workspaces.length === 0 && (
            <p className="muted sidebar-empty">Sin workspaces. Crea uno para empezar.</p>
          )}
        </nav>

        <section className="feature-side">
          <div className="group-head">
            <span>Features</span>
            <span className="group-count">{featuresState.features.length}</span>
          </div>
          <button className="new-feature" onClick={() => setCreatingFeature(true)}>
            <span>+</span> Nueva feature
          </button>
          {featuresState.features.map((feature) => (
            <button
              key={feature.id}
              className={`workspace-item ${
                featuresState.selectedId === feature.id ? "active" : ""
              }`}
              aria-label={feature.name}
              onClick={() => featuresState.select(feature.id)}
            >
              <span className={`dot status-${feature.status}`} />
              <span className="workspace-meta">
                <span className="workspace-name">{feature.name}</span>
                <span className="workspace-project">
                  {feature.kind} ·{" "}
                  {feature.targets.length === 1 ? "1 repo" : `${feature.targets.length} repos`}
                  {feature.status === "blocked" ? " · bloqueada" : ""}
                </span>
              </span>
            </button>
          ))}
          {featuresState.features.length === 0 && (
            <p className="muted sidebar-empty">Sin features. Crea una para empezar.</p>
          )}
        </section>

        <div className="sidebar-foot">
          <div id={ARENA_SLOT_ID} className="sidebar-arena-slot" />
          <Button
            variant="ghost"
            className="sidebar-link"
            onClick={() => setSettings({ section: "appearance" })}
          >
            Ajustes
          </Button>
          {boot.error ? (
            <span className="danger-text">{boot.error}</span>
          ) : (
            <span className="muted">opencode · {boot.opencodeBin?.split("/").pop()}</span>
          )}
        </div>
      </aside>

      <main className="main">
        {notice && (
          <output className="notice">
            <span>{notice}</span>
            <button
              type="button"
              className="notice-close"
              aria-label="Cerrar aviso"
              onClick={() => setNotice(null)}
            >
              ×
            </button>
          </output>
        )}

        {featuresState.error && !featuresState.selected && (
          <div className="notice" role="alert">
            <span className="danger-text">{featuresState.error}</span>
            <button
              type="button"
              className="notice-close"
              aria-label="Cerrar error"
              onClick={() => featuresState.setError(null)}
            >
              ×
            </button>
          </div>
        )}

        {featuresState.selected ? (
          <Suspense fallback={<p className="muted">Cargando feature…</p>}>
            <FeatureView
              key={featuresState.selected.id}
              feature={featuresState.selected}
              artifacts={featuresState.artifacts}
              profiles={profiles}
              subprofiles={subprofiles}
              profileStatus={featuresState.profileStatus}
              defaultProfileId={boot.settings.defaultProfileId}
              runner={featuresState.coordinator}
              coordinatorBusy={featuresState.coordinatorBusy}
              busy={featuresState.busyId === featuresState.selected.id}
              notice={featuresState.notice}
              error={featuresState.error}
              stepRunner={featuresState.stepSession?.open ? featuresState.stepSession.runner : null}
              openStepId={featuresState.stepSession?.open ? featuresState.stepSession.stepId : null}
              stepBusyId={featuresState.stepBusyId}
              onProvision={() =>
                void featuresState.provision(featuresState.selected!.id).catch(() => undefined)
              }
              onSaveArtifact={featuresState.saveArtifact}
              onLoadInstructions={featuresState.readInstructions}
              onSaveInstructions={featuresState.saveInstructions}
              onSaveAgentsLayer={featuresState.saveAgentsLayer}
              onUpdateTargetProfile={featuresState.updateTargetProfile}
              onReloadArtifacts={featuresState.reloadArtifacts}
              onLaunchCoordinator={(profileId) =>
                featuresState.launchCoordinator(featuresState.selected!.id, profileId)
              }
              onStopCoordinator={() => featuresState.stopCoordinator(featuresState.selected!.id)}
              onApproveDecomposition={(content) =>
                featuresState.approveDecomposition(featuresState.selected!.id, content)
              }
              onLaunchStep={(stepId, profileId) =>
                featuresState.launchStep(featuresState.selected!.id, stepId, profileId)
              }
              onFinishStep={(stepId) =>
                featuresState.finishStep(featuresState.selected!.id, stepId)
              }
              onApproveStep={(stepId) =>
                featuresState.approveStep(featuresState.selected!.id, stepId)
              }
              onCloseStepChat={featuresState.closeStepChat}
              onDelete={() => void featuresState.requestDelete(featuresState.selected!.id)}
              onBack={() => featuresState.clearSelection()}
            />
          </Suspense>
        ) : selected ? (
          <Suspense fallback={<p className="muted">Cargando workspace…</p>}>
            <WorkspaceView
              key={selected.id}
              workspace={selected}
              profileName={profileName}
              sharedWith={sharedWith}
              contexts={contexts.filter((context) => context.workspaceId === selected.id)}
              profiles={profiles}
              server={running[selected.id]}
              runtime={runtimeFor(selected.id, contextHashes[selected.id] ?? selected.contextHash)}
              starting={startingId === selected.id}
              onStart={() => void start(selected.id)}
              onUpdated={updated}
              onUpdateProfile={updateProfile}
              onRepair={() => void repair(selected.id)}
              onOpenSettings={(client, section) =>
                setSettings({ section: section ?? "model", client })
              }
              onWorkspaceActivity={markUnseen}
              onSessionChange={handleSessionChange}
              onContextChange={handleContextChange}
              onLiveRaceChange={handleLiveRaceChange}
              openSessionId={
                openSessionRequest?.workspaceId === selected.id
                  ? openSessionRequest.sessionId
                  : null
              }
              onSessionOpened={() => setOpenSessionRequest(null)}
              onToggleSessions={() => toggleExpanded(selected.id)}
              worktreesRoot={worktreesRoot}
              repoPath={selectedRepoPath}
            />
          </Suspense>
        ) : (
          <div className="start-pane">
            <div className="start-card">
              <h2>Workspaces aislados sobre opencode</h2>
              <p className="muted">
                Cada workspace arranca su propio servidor con la configuración, el perfil, los MCPs,
                las skills y las sesiones que le asignes. Los demás no se enteran.
              </p>
              <Button variant="primary" onClick={() => setCreating(true)}>
                Crear el primero
              </Button>
            </div>
          </div>
        )}
      </main>

      {creating && (
        <Suspense fallback={null}>
          <CreateWorkspace
            repos={repos}
            profiles={profiles}
            library={library}
            workspaces={workspaces}
            worktreesRoot={worktreesRoot}
            onClose={() => setCreating(false)}
            onRepoAdded={(repo) => setRepos((prev) => [...prev, repo])}
            onProfileSaved={profileCreated}
            onCreated={(workspace, warnings, startNow) => {
              created(workspace, warnings, startNow);
              setCreating(false);
            }}
          />
        </Suspense>
      )}

      {creatingFeature && (
        <Suspense fallback={null}>
          <FeatureDialog
            repos={repos}
            dataDir={boot.dataDir}
            issues={root.issues}
            detectBootstrap={(repoId) => root.features.bootstrapCandidates(repoId)}
            onClose={() => setCreatingFeature(false)}
            onCreated={(draft) => {
              setCreatingFeature(false);
              void featuresState
                .start(draft)
                .catch((err) => featuresState.setError(errorText(err)));
            }}
          />
        </Suspense>
      )}

      {featuresState.deletion && (
        <Suspense fallback={null}>
          <DeleteFeatureDialog
            preview={featuresState.deletion.preview}
            busy={featuresState.deletion.busy}
            error={featuresState.deletion.error}
            onCancel={featuresState.cancelDelete}
            onConfirm={(forceDirty) => void featuresState.confirmDelete(forceDirty)}
          />
        </Suspense>
      )}

      {settings && (
        <Suspense fallback={null}>
          <SettingsDialog
            workspace={selected}
            client={settings.client !== undefined ? settings.client : settingsClient}
            onWorkspaceUpdated={updated}
            repos={repos}
            profiles={profiles}
            subprofiles={subprofiles}
            library={library}
            workspaces={workspaces}
            worktreesRoot={worktreesRoot}
            defaultProfileId={boot.settings.defaultProfileId}
            onLibraryChanged={refreshLibrary}
            onRestartWorkspace={
              selected && running[selected.id]
                ? () => restartWorkspaceFromMenu(selected)
                : undefined
            }
            onReposChanged={setRepos}
            onProfilesChanged={setProfiles}
            onSubprofilesChanged={setSubprofiles}
            onUpdateWorkspaceProfile={updateProfile}
            onWorktreesRootChanged={setWorktreesRoot}
            shortcutOverrides={shortcuts.overrides}
            onAssignShortcut={shortcuts.assign}
            onResetShortcut={shortcuts.reset}
            onResetAllShortcuts={shortcuts.resetAll}
            onOpenPalette={() => {
              setSettings(null);
              setPaletteOpen(true);
            }}
            initialSection={settings.section}
            onClose={() => setSettings(null)}
          />
        </Suspense>
      )}
      {updater.update && (
        <Suspense fallback={null}>
          <UpdateDialog
            update={updater.update}
            installing={updater.installing}
            installed={updater.installed}
            error={updater.error}
            onInstall={() => void updater.install()}
            onRestart={updater.restart}
            onDismiss={updater.dismiss}
          />
        </Suspense>
      )}
      {paletteOpen && (
        <Suspense fallback={null}>
          <CommandPalette
            commands={paletteCommands}
            onRun={runPaletteAction}
            onClose={() => setPaletteOpen(false)}
          />
        </Suspense>
      )}
      {hovered && hoveredWorkspace && (
        <div className="workspace-hover-anchor" style={{ top: hovered.top, left: hovered.left }}>
          <Suspense fallback={null}>
            <WorkspaceMetaCard
              workspace={hoveredWorkspace}
              repo={repos.find((repo) => repo.id === hoveredWorkspace.repoId) ?? null}
              profile={
                profiles.find((profile) => profile.id === hoveredWorkspace.profileId) ?? null
              }
              running={Boolean(running[hoveredWorkspace.id])}
              sharedWith={hoveredWorkspace.id === selected?.id ? sharedWith : []}
            />
          </Suspense>
        </div>
      )}
      {PerformanceCapture && (
        <Suspense fallback={null}>
          <PerformanceCapture />
        </Suspense>
      )}
      <ConfirmHost dialog={root.confirm} />
    </div>
  );
}

export default App;
