/** Modales, diálogos perezosos, ficha flotante y confirmaciones de la app. */
import { Suspense } from "react";
import { errorText } from "../../domain/shared";
import { useAppContext } from "../context/AppContext";
import type { useWorkspaces } from "../hooks/useWorkspaces";
import type { useFeatures } from "../hooks/useFeatures";
import type { AppShellState } from "../hooks/useAppShellState";
import {
  CommandPalette,
  CreateWorkspace,
  DeleteFeatureDialog,
  FeatureDialog,
  PerformanceCapture,
  SettingsDialog,
  UpdateDialog,
  WorkspaceMetaCard,
} from "./AppLazy";
import { ConfirmHost } from "./ConfirmHost";

type Props = {
  ws: ReturnType<typeof useWorkspaces>;
  featuresState: ReturnType<typeof useFeatures>;
  shell: AppShellState;
};

export function AppOverlays({ ws, featuresState, shell }: Props) {
  const root = useAppContext();
  const {
    boot,
    workspaces,
    repos,
    profiles,
    subprofiles,
    library,
    worktreesRoot,
    running,
    selected,
    setRepos,
    setProfiles,
    setSubprofiles,
    setWorktreesRoot,
    created,
    profileCreated,
    refreshLibrary,
    updated,
    updateProfile,
  } = ws;
  const {
    creating,
    setCreating,
    creatingFeature,
    setCreatingFeature,
    settings,
    setSettings,
    paletteOpen,
    setPaletteOpen,
    paletteCommands,
    runPaletteAction,
    hovered,
    hoveredWorkspace,
    sharedWith,
    settingsClient,
    updater,
  } = shell;

  if (!boot) return null;

  return (
    <>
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
                ? () => shell.restartWorkspaceFromMenu(selected)
                : undefined
            }
            onReposChanged={setRepos}
            onProfilesChanged={setProfiles}
            onSubprofilesChanged={setSubprofiles}
            onUpdateWorkspaceProfile={updateProfile}
            onWorktreesRootChanged={setWorktreesRoot}
            shortcutOverrides={shell.shortcuts.overrides}
            onAssignShortcut={shell.shortcuts.assign}
            onResetShortcut={shell.shortcuts.reset}
            onResetAllShortcuts={shell.shortcuts.resetAll}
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
    </>
  );
}
