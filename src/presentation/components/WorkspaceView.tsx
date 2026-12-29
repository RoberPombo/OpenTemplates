import { Profiler, useEffect, useState } from "react";
import type { ContextRuntimeInfo, ProfileManifest, ServerInfo, Workspace } from "../../types";
import { useAppContext } from "../context/AppContext";
import { prefKeys } from "../../domain/repositories/Preferences";
import { folderName } from "../../domain/shared";
import { workspaceModeLabel } from "../../domain/workspace/labels";
import type { ChatGateway } from "../../domain/repositories/ChatGateway";
import { useContextLease } from "../hooks/useContextLease";
import { useActiveContext } from "../hooks/useActiveContext";
import { useWorkspaceDocks } from "../hooks/useWorkspaceDocks";
import { useWorkspaceGateways } from "../hooks/useWorkspaceGateways";
import { Chat } from "./Chat";
import { DockRail } from "./DockRail";
import { RaceControls } from "./RaceControls";
import type { SettingsSectionId } from "./settings/navigation";
import { Button } from "./ui";
import { WorkspaceDockPanel } from "./WorkspaceDockPanel";
import { WorkspaceStartPane } from "./WorkspaceStartPane";

type Props = {
  workspace: Workspace;
  profileName?: string | null;
  /** Nombres de otros workspaces que comparten el mismo contexto/servidor. */
  sharedWith?: string[];
  /** Contextos arrancados del workspace (uno por perfil). */
  contexts?: ServerInfo[];
  profiles?: ProfileManifest[];
  server?: ServerInfo;
  /** Estado runtime del contexto activo (puede estar suspendido). */
  runtime?: ContextRuntimeInfo;
  starting: boolean;
  onStart: () => void;
  /** Reparar un workspace `worktree` en estado `missing`. */
  onRepair?: () => void;
  onUpdated: (workspace: Workspace, warnings: string[]) => void;
  /** Actualiza la base congelada a la revisión actual del perfil del repo. */
  onUpdateProfile?: (workspaceId: string) => Promise<unknown>;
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
  /** Avisa si hay una carrera viva para que el menú del sidebar pueda advertir. */
  onLiveRaceChange?: (workspaceId: string, live: boolean) => void;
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
  server: defaultServer,
  runtime,
  starting,
  onStart,
  onRepair,
  onUpdated,
  onUpdateProfile,
  onOpenSettings,
  onWorkspaceActivity,
  openSessionId: requestedSessionId,
  onSessionOpened,
  onSessionChange,
  onContextChange,
  onLiveRaceChange,
  onToggleSessions,
  worktreesRoot,
  repoPath,
}: Props) {
  const root = useAppContext();
  const [agentForce, setAgentForce] = useState<{ id: string; nonce: number } | null>(null);
  const [updatingProfile, setUpdatingProfile] = useState(false);
  const [profileError, setProfileError] = useState<string | null>(null);
  const {
    server,
    activeContextHash,
    activeProfile,
    activeSessionProfile,
    chatWorkspace,
    suspended,
    resuming,
  } = useActiveContext({
    workspace,
    defaultServer,
    contexts,
    profiles,
    runtime,
    starting,
    onContextChange,
  });
  const { client, terminalGateway, previewGateway } = useWorkspaceGateways(root, server);
  const { dock, toggleDock, openChanges, closeDock } = useWorkspaceDocks({
    root,
    workspaceId: workspace.id,
    server,
    client,
    terminalGateway,
    onOpenSettings,
    onToggleSessions,
  });

  async function updateWorktreeProfile() {
    if (!onUpdateProfile || updatingProfile) return;
    setUpdatingProfile(true);
    setProfileError(null);
    try {
      await onUpdateProfile(workspace.id);
    } catch (error) {
      setProfileError(error instanceof Error ? error.message : String(error));
    } finally {
      setUpdatingProfile(false);
    }
  }

  const [sessionId, setSessionId] = useState<string | null>(() =>
    root.preferences.get(prefKeys.session(workspace.id)),
  );
  /** Sesión que abrió una carrera; se suma a la petición de la barra lateral. */
  const [raceSessionId, setRaceSessionId] = useState<string | null>(null);
  const [liveRace, setLiveRace] = useState(false);
  useEffect(() => {
    onLiveRaceChange?.(workspace.id, liveRace);
    return () => {
      if (liveRace) onLiveRaceChange?.(workspace.id, false);
    };
  }, [onLiveRaceChange, workspace.id, liveRace]);
  useContextLease(activeContextHash, `race:${workspace.id}`, "race", liveRace);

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
                {workspace.agents.length > 0 ? (
                  <>
                    {" · agente "}
                    <select
                      aria-label="Agente del workspace"
                      value={agentForce?.id ?? ""}
                      onChange={(event) => {
                        const id = event.target.value;
                        setAgentForce(id ? { id, nonce: Date.now() } : null);
                      }}
                    >
                      <option value="">Automático</option>
                      {workspace.agents.map((item) => (
                        <option key={item.id} value={item.id}>
                          {item.id}
                        </option>
                      ))}
                    </select>
                  </>
                ) : profileName ? (
                  ` · perfil ${profileName}`
                ) : (
                  " · sin perfil"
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
            </>
          ) : (
            <Button variant="primary" onClick={onStart} disabled={resuming || workspace.missing}>
              {resuming ? "Reanudando…" : suspended ? "Reanudar contexto" : "Arrancar workspace"}
            </Button>
          )}
        </div>
      </header>

      {profileError && (
        <div className="callout warning workspace-callout">
          No se pudo abrir el perfil: {profileError}
        </div>
      )}

      {workspace.profilePending && onUpdateProfile && (
        <div className="callout warning workspace-callout">
          El perfil del repo tiene una revisión más nueva que la base de este worktree.
          <Button
            variant="primary"
            onClick={() => void updateWorktreeProfile()}
            disabled={updatingProfile}
          >
            {updatingProfile ? "Actualizando…" : "Actualizar ahora"}
          </Button>
          <span className="muted small-text">
            Se crea un contexto nuevo, se copia la DB y se reinicia solo este servidor.
          </span>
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
        <div className="workspace-body">
          <ProfiledChat
            key={server.contextHash ?? "default"}
            client={client}
            workspace={chatWorkspace}
            projectName={repoPath ? folderName(repoPath) : undefined}
            scope={server.contextHash ?? "default"}
            contextHash={server.contextHash}
            profile={activeSessionProfile}
            modelPolicy={activeProfile?.modelPolicy ?? null}
            agentForce={agentForce}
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
              <WorkspaceDockPanel
                dock={dock}
                workspace={workspace}
                server={server}
                client={client}
                sessionId={sessionId}
                onUpdated={onUpdated}
                onClose={closeDock}
                previewGateway={previewGateway}
                terminalGateway={terminalGateway}
                preferences={root.preferences}
              />
            )}
            <DockRail active={dock} onSelect={toggleDock} />
          </div>
        </div>
      ) : (
        <WorkspaceStartPane
          workspace={workspace}
          runtime={runtime}
          suspended={suspended}
          resuming={resuming}
          onStart={onStart}
          onOpenSettings={() => onOpenSettings?.(client)}
        />
      )}
    </section>
  );
}
