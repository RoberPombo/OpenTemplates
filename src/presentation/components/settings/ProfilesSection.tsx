/**
 * Ajustes → Perfiles: solo el listado con un resumen de cada perfil.
 *
 * Crear y editar abren el mismo modal con pestañas (`ProfileEditorDialog`), de
 * modo que la lista no vuelve a mezclar formularios con catálogo.
 */
import { useMemo, useState } from "react";
import { useAppContext } from "../../context/AppContext";
import { errorText } from "../../../domain/shared";
import { codeModeEnabled } from "../../../domain/profiles/codeMode";
import type { Library, ProfileManifest, Repo, Workspace } from "../../../types";
import { ProfileEditorDialog } from "./ProfileEditorDialog";

type Props = {
  profiles: ProfileManifest[];
  library: Library;
  repos?: Repo[];
  workspaces?: Workspace[];
  onProfilesChanged: (profiles: ProfileManifest[]) => void;
  onUpdateWorkspaceProfile?: (id: string) => Promise<unknown>;
  onLibraryChanged?: () => void | Promise<void>;
};

function counts(profile: ProfileManifest) {
  return [
    `${profile.agents.length} agentes`,
    `${profile.skills.length} skills`,
    `${profile.mcps.length} MCPs`,
    `${profile.commands.length} comandos`,
    `${profile.plugins.length + (profile.pluginPackages?.length ?? 0)} plugins`,
  ];
}

export function ProfilesSection({
  profiles,
  library,
  repos = [],
  workspaces = [],
  onProfilesChanged,
  onUpdateWorkspaceProfile,
  onLibraryChanged,
}: Props) {
  const composition = useAppContext();
  const [dialog, setDialog] = useState<{ profile: ProfileManifest | null } | null>(null);
  const [savedId, setSavedId] = useState<string | null>(null);
  const [busyWorkspace, setBusyWorkspace] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const saved = useMemo(
    () => profiles.find((profile) => profile.id === savedId) ?? null,
    [profiles, savedId],
  );

  const affectedWorkspaces = useMemo(() => {
    if (!savedId) return [];
    const repoIds = new Set(
      repos.filter((repo) => repo.profileId === savedId).map((repo) => repo.id),
    );
    return workspaces.filter((workspace) => workspace.repoId && repoIds.has(workspace.repoId));
  }, [savedId, repos, workspaces]);

  async function reload() {
    try {
      onProfilesChanged(await composition.profiles.list());
    } catch (err) {
      setError(errorText(err));
    }
  }

  async function updateWorkspace(id: string) {
    if (!onUpdateWorkspaceProfile) return;
    try {
      setBusyWorkspace(id);
      setError(null);
      await onUpdateWorkspaceProfile(id);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusyWorkspace(null);
    }
  }

  return (
    <div className="settings-pane profile-list-pane">
      <div className="settings-section-head">
        <div className="section-head">
          <h3>Perfiles</h3>
          <span className="muted">{profiles.length}</span>
        </div>
        <div className="row">
          <p className="muted small-text">
            Agrupan agentes, skills, MCPs, plugins, modelos e instrucciones. Se congelan al crear un
            workspace.
          </p>
          <button className="ghost small" onClick={() => setDialog({ profile: null })}>
            + Nuevo perfil
          </button>
        </div>
      </div>

      {saved && (
        <div className="ok-box">
          Perfil guardado · revisión v{saved.version}.
          {affectedWorkspaces.length > 0 && (
            <>
              <p className="muted small-text">
                Actualiza los workspaces que quieras a esta revisión.
              </p>
              <div className="row">
                {affectedWorkspaces.map((workspace) => (
                  <button
                    key={workspace.id}
                    className="ghost small"
                    disabled={busyWorkspace !== null}
                    onClick={() => void updateWorkspace(workspace.id)}
                  >
                    {busyWorkspace === workspace.id ? "Actualizando…" : "Actualizar"}{" "}
                    {workspace.name}
                    {workspace.profilePending ? " (pendiente)" : ""}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      )}

      {error && <div className="inline-error">{error}</div>}

      {profiles.length === 0 ? (
        <p className="muted">Sin perfiles. Crea uno para agrupar agentes, skills y MCPs.</p>
      ) : (
        <div className="profile-cards">
          {profiles.map((profile) => {
            const codeMode = codeModeEnabled(profile.permissions ?? []);
            const discoveryCount = Object.keys(profile.providerDiscovery ?? {}).length;
            return (
              <article key={profile.id} className="profile-card">
                <div className="profile-card-head">
                  <div>
                    <h4>
                      {profile.name}
                      <span className="tool-chip">v{profile.version}</span>
                    </h4>
                  </div>
                  <button
                    className="ghost small"
                    aria-label={`Editar perfil ${profile.name}`}
                    onClick={() => setDialog({ profile })}
                  >
                    Editar
                  </button>
                </div>
                <p className="muted small-text">{profile.description || "Sin descripción."}</p>
                <div className="profile-card-meta">
                  {counts(profile).map((item) => (
                    <span key={item} className="tool-chip">
                      {item}
                    </span>
                  ))}
                  <span className="tool-chip">{codeMode ? "Code Mode" : "sin Code Mode"}</span>
                  <span className="tool-chip">
                    {profile.model ? `modelo: ${profile.model}` : "sin modelo por defecto"}
                  </span>
                  {discoveryCount > 0 && (
                    <span className="tool-chip">
                      {discoveryCount} proveedor{discoveryCount === 1 ? "" : "es"} con
                      descubrimiento
                    </span>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      )}

      {dialog && (
        <ProfileEditorDialog
          profile={dialog.profile}
          profiles={profiles}
          library={library}
          repos={repos}
          onLibraryChanged={onLibraryChanged}
          onSaved={(profile) => {
            setDialog(null);
            setSavedId(profile.id);
            void reload();
          }}
          onDeleted={() => {
            setDialog(null);
            setSavedId(null);
            void reload();
          }}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}
