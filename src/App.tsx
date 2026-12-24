import { Suspense } from "react";
import { useWorkspaces } from "./presentation/hooks/useWorkspaces";
import { useFeatures } from "./presentation/hooks/useFeatures";
import { useAppShellState } from "./presentation/hooks/useAppShellState";
import { AppSidebar } from "./presentation/components/AppSidebar";
import { AppOverlays } from "./presentation/components/AppOverlays";
import { FeatureView, WorkspaceView } from "./presentation/components/AppLazy";
import { Button } from "./presentation/components/ui";
import "./styles.css";

function App() {
  const ws = useWorkspaces();
  const featuresState = useFeatures(ws.boot?.settings.defaultProfileId ?? null);
  const shell = useAppShellState({ ws, clearFeatureSelection: featuresState.clearSelection });
  const {
    boot,
    profiles,
    subprofiles,
    contexts,
    runtimeFor,
    selected,
    startingId,
    notice,
    fatal,
    setNotice,
  } = ws;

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

  return (
    <div className="app">
      <AppSidebar ws={ws} featuresState={featuresState} shell={shell} />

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
              profileName={shell.profileName}
              sharedWith={shell.sharedWith}
              contexts={contexts.filter((context) => context.workspaceId === selected.id)}
              profiles={profiles}
              server={ws.running[selected.id]}
              runtime={runtimeFor(
                selected.id,
                shell.contextHashes[selected.id] ?? selected.contextHash,
              )}
              starting={startingId === selected.id}
              onStart={() => void ws.start(selected.id)}
              onUpdated={ws.updated}
              onUpdateProfile={ws.updateProfile}
              onRepair={() => void ws.repair(selected.id)}
              onOpenSettings={(client, section) =>
                shell.setSettings({ section: section ?? "model", client })
              }
              onWorkspaceActivity={ws.markUnseen}
              onSessionChange={shell.handleSessionChange}
              onContextChange={shell.handleContextChange}
              onLiveRaceChange={shell.handleLiveRaceChange}
              openSessionId={
                shell.openSessionRequest?.workspaceId === selected.id
                  ? shell.openSessionRequest.sessionId
                  : null
              }
              onSessionOpened={() => shell.setOpenSessionRequest(null)}
              onToggleSessions={() => shell.toggleExpanded(selected.id)}
              worktreesRoot={ws.worktreesRoot}
              repoPath={shell.selectedRepoPath}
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
              <Button variant="primary" onClick={() => shell.setCreating(true)}>
                Crear el primero
              </Button>
            </div>
          </div>
        )}
      </main>

      <AppOverlays ws={ws} featuresState={featuresState} shell={shell} />
    </div>
  );
}

export default App;
