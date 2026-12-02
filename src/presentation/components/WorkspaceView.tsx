import { lazy, Profiler, Suspense, useEffect, useMemo, useState } from "react";
import type { ContextRuntimeInfo, ProfileManifest, ServerInfo, Workspace } from "../../types";
import { useAppContext } from "../context/AppContext";
import { prefKeys } from "../../domain/repositories/Preferences";
import { folderName } from "../../domain/shared";
import { sessionProfile } from "../../domain/chat/sessions";
import { workspaceModeLabel } from "../../domain/workspace/labels";
import type { ChatGateway } from "../../domain/repositories/ChatGateway";
import { useCommandAction } from "../context/CommandActions";
import { useContextLease } from "../hooks/useContextLease";
import { Chat } from "./Chat";
import { DockRail, dockLabel, isInspectorTab, type WorkspaceDockTab } from "./DockRail";
import { RaceControls } from "./RaceControls";
import { NewProfileDialog, type NewProfileInput } from "./NewProfileDialog";
import type { SettingsSectionId } from "./settings/navigation";
import { Button } from "./ui";

// Los docks pesados (xterm, inspector con sus paneles, preview) se cargan al
// abrirse: no forman parte del arranque del workspace.
const Inspector = lazy(() =>
  import("./Inspector").then((module) => ({ default: module.Inspector })),
);
const PreviewDock = lazy(() =>
  import("./PreviewDock").then((module) => ({ default: module.PreviewDock })),
);
const TerminalDock = lazy(() =>
  import("./TerminalDock").then((module) => ({ default: module.TerminalDock })),
);

type Props = {
  workspace: Workspace;
  profileName?: string | null;
  /** Nombres de otros workspaces que comparten el mismo contexto/servidor. */
  sharedWith?: string[];
  /** Contextos arrancados del workspace (uno por perfil). */
  contexts?: ServerInfo[];
  profiles?: ProfileManifest[];
  onStartProfile?: (workspaceId: string, profileId: string) => Promise<ServerInfo>;
  server?: ServerInfo;
  /** Estado runtime del contexto activo (puede estar suspendido). */
  runtime?: ContextRuntimeInfo;
  starting: boolean;
  onStart: () => void;
  onStop: () => void;
  onDelete: () => void;
  /** Reparar un workspace `worktree` en estado `missing`. */
  onRepair?: () => void;
  onUpdated: (workspace: Workspace, warnings: string[]) => void;
  /** Añade a la lista un perfil creado desde el selector. */
  onProfileCreated?: (profile: ProfileManifest) => void;
  /** Abre el diálogo de ajustes de la app con el cliente del contexto activo. */
  onOpenSettings?: (client: ChatGateway | null, section?: SettingsSectionId) => void;
  /** El workspace terminó un turno sin foco: se marca en el sidebar. */
  onWorkspaceActivity?: (workspaceId: string) => void;
  /** Sesión que la barra lateral pide abrir (o una carrera). */
  openSessionId?: string | null;
  onSessionOpened?: () => void;
  /** Notifica la sesión activa para resaltarla en la barra lateral. */
  onSessionChange?: (workspaceId: string, sessionId: string | null) => void;
  /** Notifica el contexto y el perfil activos para listar y etiquetar sesiones. */
  onContextChange?: (
    workspaceId: string,
    contextHash: string | undefined,
    profileId: string | null,
  ) => void;
  /** Despliega o pliega las sesiones en la barra lateral (paleta de comandos). */
  onToggleSessions?: () => void;
  worktreesRoot: string;
  repoPath: string | null;
};

function ProfiledChat(props: React.ComponentProps<typeof Chat>) {
  if (!import.meta.env.DEV) return <Chat {...props} />;

  return (
    <Profiler
      id="Chat"
      onRender={(id, phase, actualDuration, baseDuration, startTime, commitTime) =>
        import.meta.env.DEV &&
        document.documentElement.dataset.perfCapture === "on" &&
        window.dispatchEvent(
          new CustomEvent("opentemplates:perf-react-commit", {
            detail: { id, phase, actualDuration, baseDuration, startTime, commitTime },
          }),
        )
      }
    >
      <Chat {...props} />
    </Profiler>
  );
}

export function WorkspaceView({
  workspace,
  profileName,
  sharedWith = [],
  contexts = [],
  profiles = [],
  onStartProfile,
  server: defaultServer,
  runtime,
  starting,
  onStart,
  onStop,
  onDelete,
  onRepair,
  onUpdated,
  onProfileCreated,
  onOpenSettings,
  onWorkspaceActivity,
  openSessionId: requestedSessionId,
  onSessionOpened,
  onSessionChange,
  onContextChange,
  onToggleSessions,
  worktreesRoot,
  repoPath,
}: Props) {
  const root = useAppContext();
  const defaultProfileId = workspace.profileId ?? profiles[0]?.id ?? null;
  const [activeProfileIdState, setActiveProfileId] = useState<string | null>(defaultProfileId);
  const [activeHashState, setActiveHash] = useState<string | null>(null);
  const [startingProfile, setStartingProfile] = useState(false);
  const [profileError, setProfileError] = useState<string | null>(null);
  const [newProfileOpen, setNewProfileOpen] = useState(false);
  const [extraServers, setExtraServers] = useState<ServerInfo[]>([]);
  const servers = useMemo(() => {
    const byHash = new Map<string, ServerInfo>();
    for (const item of [defaultServer, ...contexts, ...extraServers]) {
      if (item) byHash.set(item.contextHash ?? `${item.workspaceId}:${item.port}`, item);
    }
    return [...byHash.values()];
  }, [defaultServer, contexts, extraServers]);
  // Un contexto que desaparece del sondeo no puede seguir seleccionado: se
  // ignora en render en vez de corregir el estado desde un efecto.
  const activeHashValid =
    activeHashState !== null && servers.some((item) => item.contextHash === activeHashState);
  const activeHash = activeHashValid ? activeHashState : null;
  const activeProfileId =
    activeHashState !== null && !activeHashValid ? defaultProfileId : activeProfileIdState;
  const activeServer = useMemo(() => {
    if (activeHash) {
      const found = servers.find((item) => item.contextHash === activeHash);
      if (found) return found;
    }
    return (
      servers.find((item) => item.contextHash === workspace.contextHash) ??
      defaultServer ??
      servers[0]
    );
  }, [activeHash, servers, workspace.contextHash, defaultServer]);
  // El resto del componente usa este `server` como el contexto activo.
  const server = activeServer;
  const activeContextHash = server?.contextHash;
  useEffect(() => {
    // La barra lateral lista las sesiones de este mismo contexto y etiqueta las
    // altas con el perfil activo; al cambiar de perfil debe apuntar al nuevo.
    onContextChange?.(workspace.id, activeContextHash, activeProfileId);
  }, [onContextChange, workspace.id, activeContextHash, activeProfileId]);
  const serverModel = server?.model;
  const serverModels = server?.models;
  const activeProfile = useMemo(
    () => profiles.find((item) => item.id === activeProfileId) ?? null,
    [profiles, activeProfileId],
  );
  const activeSessionProfile = useMemo(
    () => (activeProfile ? sessionProfile(activeProfile) : null),
    [activeProfile],
  );
  const modelOptions = useMemo(
    () => [
      ...profiles.flatMap((item) => [item.model ?? "", ...item.models]),
      ...(workspace.models ?? []),
      workspace.model ?? "",
      ...(serverModels ?? []),
    ],
    [profiles, workspace.models, workspace.model, serverModels],
  );
  const chatWorkspace = useMemo(
    () => ({
      ...workspace,
      model: serverModel ?? workspace.model,
      models: serverModels?.length ? serverModels : workspace.models,
    }),
    [workspace, serverModel, serverModels],
  );
  // Un único panel activo a la vez: el riel derecho decide cuál se ve y el
  // panel se abre a su izquierda, nunca debajo del chat.
  const [dock, setDock] = useState<WorkspaceDockTab | null>(() => {
    if (root.preferences.get(prefKeys.terminalOpen) === "1") return "terminal";
    if (root.preferences.get(prefKeys.previewOpen) === "1") return "vista";
    if (root.preferences.get(prefKeys.panelOpen) === "0") return null;
    const saved = root.preferences.get(prefKeys.panelTab(workspace.id));
    return saved === "cambios" || saved === "ficheros" ? saved : "resumen";
  });
  async function switchProfile(profileId: string) {
    if (!onStartProfile || startingProfile) return;
    setActiveProfileId(profileId);
    setProfileError(null);
    setStartingProfile(true);
    try {
      const started = await onStartProfile(workspace.id, profileId);
      setExtraServers((prev) => [
        ...prev.filter((item) => item.contextHash !== started.contextHash),
        started,
      ]);
      setActiveHash(started.contextHash ?? null);
    } catch (error) {
      setProfileError(error instanceof Error ? error.message : String(error));
    } finally {
      setStartingProfile(false);
    }
  }

  /** Crea o duplica el perfil y lo deja activo sin reiniciar la app. */
  async function createProfile(input: NewProfileInput) {
    const saved = input.duplicateFrom
      ? await root.profiles.duplicate(input.duplicateFrom, input.manifest)
      : await root.profiles.save(input.manifest);
    onProfileCreated?.(saved);
    setNewProfileOpen(false);
    if (onStartProfile) await switchProfile(saved.id);
    else setActiveProfileId(saved.id);
  }

  const [sessionId, setSessionId] = useState<string | null>(() =>
    root.preferences.get(prefKeys.session(workspace.id)),
  );
  /** Sesión que abrió una carrera; se suma a la petición de la barra lateral. */
  const [raceSessionId, setRaceSessionId] = useState<string | null>(null);
  const [liveRace, setLiveRace] = useState(false);
  useContextLease(
    activeContextHash,
    `view:${workspace.id}`,
    "view",
    Boolean(activeContextHash) && Boolean(server),
  );
  useContextLease(activeContextHash, `race:${workspace.id}`, "race", liveRace);
  useContextLease(activeContextHash, `profile:${workspace.id}`, "profile", startingProfile);
  const suspended = !server && runtime?.state === "suspended";
  const resuming = !server && (starting || runtime?.state === "starting");
  // Los memo se anclan a los valores que definen el cliente (URL y contraseña)
  // para no recrear gateways ni terminales: `server` cambia de identidad en cada
  // sondeo. Recrear el gateway reiniciaría los efectos de chat y terminal.
  // oxlint-disable react-hooks/exhaustive-deps -- gateway estable por URL/contraseña
  const client = useMemo(
    () => (server ? root.provideChatGateway(server) : null),
    [root, server?.baseUrl, server?.password],
  );
  const terminalGateway = useMemo(
    () => (server ? root.provideTerminalGateway(server) : null),
    [root, server?.baseUrl, server?.password],
  );
  // oxlint-enable react-hooks/exhaustive-deps
  const previewGateway = useMemo(() => root.providePreviewGateway(), [root]);
  /** Guarda qué panel está abierto para recordarlo al volver al workspace. */
  function persistDock(next: WorkspaceDockTab | null) {
    const inspector = next !== null && isInspectorTab(next);
    root.preferences.set(prefKeys.panelOpen, inspector ? "1" : "0");
    root.preferences.set(prefKeys.terminalOpen, next === "terminal" ? "1" : "0");
    root.preferences.set(prefKeys.previewOpen, next === "vista" ? "1" : "0");
    if (inspector) root.preferences.set(prefKeys.panelTab(workspace.id), next);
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
  /** Al parar el workspace se terminan sus PTYs antes que el proceso. */
  async function closeWorkspaceTerminals() {
    if (!terminalGateway) return;
    const location = { directory: workspace.projectPath };
    try {
      const infos = await terminalGateway.list(location);
      await Promise.all(
        infos.map((info) => terminalGateway.remove(location, info.id).catch(() => undefined)),
      );
    } catch {
      // El servidor puede haberse caído ya; la parada sigue adelante.
    }
  }
  async function stopWorkspace() {
    if (
      liveRace &&
      !(await root.confirm.confirm(
        "Hay una carrera en curso. Si paras el workspace, sus corridas se interrumpirán y quedarán como fallidas. ¿Parar igualmente?",
        { title: "Parar workspace", confirmLabel: "Parar", tone: "danger" },
      ))
    ) {
      return;
    }
    await closeWorkspaceTerminals();
    setActiveHash(null);
    setActiveProfileId(workspace.profileId ?? profiles[0]?.id ?? null);
    onStop();
  }
  async function requestDelete() {
    if (
      liveRace &&
      !(await root.confirm.confirm(
        "Hay una carrera en curso. Si eliminas el workspace, sus corridas se interrumpirán. Los worktrees de la carrera quedan en la raíz de worktrees para revisarlos o borrarlos a mano. ¿Continuar?",
        { title: "Eliminar workspace", confirmLabel: "Eliminar", tone: "danger" },
      ))
    ) {
      return;
    }
    onDelete();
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

  const folder = workspace.projectPath.split("/").filter(Boolean).pop();

  return (
    <section className="workspace">
      <header className="workspace-head">
        <div className="workspace-title">
          <div className="workspace-avatar">{workspace.name.slice(0, 1).toUpperCase()}</div>
          <div>
            <h1>
              {workspace.name}
              {workspace.mode === "worktree" && workspace.branch && (
                <span className="tool-chip branch-chip">⎇ {workspace.branch}</span>
              )}
            </h1>
            <p className="muted small-text" title={workspace.projectPath}>
              {folder} · {workspace.projectPath}
            </p>
            <p className="muted small-text">
              {workspaceModeLabel(workspace.mode)}
              <span className="profile-switch">
                {profiles.length > 0 && onStartProfile ? (
                  <>
                    {" · perfil "}
                    <select
                      aria-label="Perfil del workspace"
                      value={activeProfileId ?? ""}
                      disabled={startingProfile}
                      onChange={(event) => void switchProfile(event.target.value)}
                    >
                      {profiles.map((item) => (
                        <option key={item.id} value={item.id}>
                          {item.name}
                        </option>
                      ))}
                    </select>
                  </>
                ) : profileName ? (
                  ` · perfil ${profileName}`
                ) : (
                  " · sin perfil"
                )}
                {onProfileCreated && (
                  <Button
                    variant="icon"
                    size="small"
                    title="Nuevo perfil"
                    aria-label="Nuevo perfil"
                    onClick={() => setNewProfileOpen(true)}
                  >
                    +
                  </Button>
                )}
              </span>
              {sharedWith.length > 0 ? ` · comparte servidor con ${sharedWith.join(", ")}` : ""}
              {workspace.missing ? " · carpeta no encontrada" : ""}
            </p>
          </div>
          <span
            className={`status ${
              server ? "live" : suspended ? "suspended" : resuming ? "starting" : "off"
            }`}
          >
            {server ? "activo" : resuming ? "arrancando" : suspended ? "suspendido" : "parado"}
          </span>
        </div>
        <div className="row">
          {server ? (
            <>
              {client && (
                <RaceControls
                  client={client}
                  workspace={workspace}
                  worktreesRoot={worktreesRoot}
                  repoPath={repoPath}
                  sessionId={sessionId}
                  onOpenSession={(id) => setRaceSessionId(id)}
                  onOpenDiff={(id) => {
                    setRaceSessionId(id);
                    openChanges();
                  }}
                  onLiveChange={setLiveRace}
                />
              )}
              <Button onClick={() => onOpenSettings?.(client)}>Ajustes</Button>
              <Button className="danger-text" onClick={() => void stopWorkspace()}>
                Parar
              </Button>
            </>
          ) : (
            <Button variant="primary" onClick={onStart} disabled={resuming || workspace.missing}>
              {resuming ? "Reanudando…" : suspended ? "Reanudar contexto" : "Arrancar workspace"}
            </Button>
          )}
          <Button
            variant="icon"
            title="Eliminar workspace"
            aria-label="Eliminar workspace"
            onClick={requestDelete}
          >
            ×
          </Button>
        </div>
      </header>

      {profileError && (
        <div className="callout warning workspace-callout">
          No se pudo abrir el perfil: {profileError}
        </div>
      )}

      {workspace.missing && !server && (
        <div className="callout warning workspace-callout">
          La carpeta de este workspace ya no existe ({workspace.projectPath}).
          {workspace.mode === "worktree" && (
            <Button variant="primary" onClick={onRepair}>
              Reparar
            </Button>
          )}
        </div>
      )}

      {server && client ? (
        <>
          <div className="workspace-body">
            <ProfiledChat
              key={server.contextHash ?? "default"}
              client={client}
              workspace={chatWorkspace}
              projectName={repoPath ? folderName(repoPath) : undefined}
              scope={server.contextHash ?? "default"}
              contextHash={server.contextHash}
              profile={activeSessionProfile}
              onSessionChange={(id) => {
                setSessionId(id);
                onSessionChange?.(workspace.id, id);
              }}
              onWorkspaceActivity={onWorkspaceActivity}
              openSessionId={raceSessionId ?? requestedSessionId ?? null}
              onSessionOpened={() => {
                if (raceSessionId) setRaceSessionId(null);
                onSessionOpened?.();
              }}
            />
            <div className="workspace-dock">
              {dock && (
                <aside
                  className={`dock-panel dock-${dock}`}
                  aria-label={`Panel: ${dockLabel(dock)}`}
                >
                  {isInspectorTab(dock) ? (
                    <>
                      <header className="dock-head">
                        <strong>{dockLabel(dock)}</strong>
                        <Button
                          variant="icon"
                          aria-label="Cerrar panel"
                          title="Cerrar panel"
                          onClick={closeDock}
                        >
                          ×
                        </Button>
                      </header>
                      <Suspense fallback={null}>
                        <Inspector
                          workspace={workspace}
                          client={client}
                          server={server}
                          sessionId={sessionId}
                          tab={dock}
                          onUpdated={onUpdated}
                        />
                      </Suspense>
                    </>
                  ) : dock === "vista" ? (
                    <Suspense fallback={null}>
                      <PreviewDock
                        gateway={previewGateway}
                        preferences={root.preferences}
                        workspace={workspace}
                        client={client}
                        sessionId={sessionId}
                        contextHash={server.contextHash}
                        onClose={closeDock}
                      />
                    </Suspense>
                  ) : terminalGateway ? (
                    <Suspense fallback={null}>
                      <TerminalDock
                        gateway={terminalGateway}
                        directory={workspace.projectPath}
                        contextHash={server.contextHash}
                        onClose={closeDock}
                      />
                    </Suspense>
                  ) : null}
                </aside>
              )}
              <DockRail active={dock} onSelect={toggleDock} />
            </div>
          </div>
        </>
      ) : (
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
              <Button onClick={() => onOpenSettings?.(client)}>Configurar</Button>
            </div>
          </div>
        </div>
      )}
      {newProfileOpen && (
        <NewProfileDialog
          profiles={profiles}
          sourceProfile={activeProfile}
          modelOptions={modelOptions}
          onSave={createProfile}
          onOpenAdvanced={
            onOpenSettings
              ? () => {
                  setNewProfileOpen(false);
                  onOpenSettings(client, "profiles");
                }
              : undefined
          }
          onClose={() => setNewProfileOpen(false)}
        />
      )}
    </section>
  );
}
