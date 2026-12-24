/** Barra lateral de la app: workspaces agrupados, features y pie de ajustes. */
import { Suspense } from "react";
import type { Workspace } from "../../types";
import type { useWorkspaces } from "../hooks/useWorkspaces";
import type { useFeatures } from "../hooks/useFeatures";
import type { AppShellState } from "../hooks/useAppShellState";
import { ARENA_SLOT_ID } from "./arenaSlot";
import { Button } from "./ui";
import { WorkspaceContextMenu } from "./WorkspaceContextMenu";
import { WorkspaceSessions } from "./AppLazy";

type Props = {
  ws: ReturnType<typeof useWorkspaces>;
  featuresState: ReturnType<typeof useFeatures>;
  shell: AppShellState;
};

export function AppSidebar({ ws, featuresState, shell }: Props) {
  const { boot, workspaces, profiles, runtimeFor, selectedId, startingId, unseen, groups } = ws;
  const {
    contextHashes,
    serverFor,
    openWorkspaceFromMenu,
    startWorkspaceFromMenu,
    stopWorkspaceFromMenu,
    repairWorkspaceFromMenu,
    deleteWorkspaceFromMenu,
    activateWorkspace,
    showWorkspaceCard,
    activeSessionFor,
    activeProfileFor,
    openWorkspaceSession,
    setHovered,
    setCreating,
    setCreatingFeature,
    setSettings,
  } = shell;

  function renderWorkspace(workspace: Workspace) {
    const server = serverFor(workspace.id);
    const isRunning = Boolean(server);
    const contextState = runtimeFor(
      workspace.id,
      contextHashes[workspace.id] ?? workspace.contextHash,
    )?.state;
    const dotClass = isRunning || contextState === "active" ? "live" : (contextState ?? "");
    const expanded = shell.expandedId === workspace.id;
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
            className={`workspace-item ${featuresState.selectedId === feature.id ? "active" : ""}`}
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
        {boot?.error ? (
          <span className="danger-text">{boot.error}</span>
        ) : (
          <span className="muted">opencode · {boot?.opencodeBin?.split("/").pop()}</span>
        )}
      </div>
    </aside>
  );
}
