import { useEffect, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { errorText } from "../../domain/shared";
import { slugify } from "../../domain/workspace/wizard";
import type { AppSettings, ProfileManifest, Repo, Subprofile, Workspace } from "../../types";

function nowMs(): number {
  return Date.now();
}

export function ReposSection({
  repos,
  workspaces,
  profiles,
  subprofiles,
  onReposChanged,
  onSubprofilesChanged,
}: {
  repos: Repo[];
  workspaces: Workspace[];
  profiles: ProfileManifest[];
  subprofiles: Subprofile[];
  onReposChanged: (repos: Repo[]) => void;
  onSubprofilesChanged: (subprofiles: Subprofile[]) => void;
}) {
  const composition = useAppContext();
  const [selectedId, setSelectedId] = useState<string | null>(repos[0]?.id ?? null);
  const [selectedSubprofileId, setSelectedSubprofileId] = useState<string | null>(null);
  const [subDraft, setSubDraft] = useState<{ name: string; instructions: string }>({
    name: "",
    instructions: "",
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const current = repos.find((repo) => repo.id === selectedId) ?? repos[0] ?? null;
  const repoSubprofiles = current ? subprofiles.filter((item) => item.repoId === current.id) : [];
  const currentSubprofile =
    repoSubprofiles.find((item) => item.id === selectedSubprofileId) ?? repoSubprofiles[0] ?? null;

  async function reloadRepos() {
    onReposChanged(await composition.repos.list());
  }

  async function reloadSubprofiles() {
    onSubprofilesChanged(await composition.profiles.listSubprofiles());
  }

  async function addRepo() {
    try {
      const picked = await composition.folderPicker.pickDirectory("Elegir repositorio git");
      if (!picked) return;
      setBusy(true);
      setError(null);
      await composition.repos.add(picked);
      await reloadRepos();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function refreshRepo(repo: Repo) {
    try {
      setBusy(true);
      setError(null);
      await composition.repos.refresh(repo.id);
      await reloadRepos();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function setRepoProfile(repo: Repo, profileId: string) {
    try {
      setBusy(true);
      setError(null);
      await composition.repos.setProfile(repo.id, profileId || null);
      await reloadRepos();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function saveSubprofile() {
    if (!current) return;
    const name = subDraft.name.trim() || currentSubprofile?.name || "";
    if (!name) {
      setError("El subperfil necesita un nombre.");
      return;
    }
    try {
      setBusy(true);
      setError(null);
      const saved = await composition.profiles.saveSubprofile({
        id: currentSubprofile?.id ?? `sub-${slugify(current.name) || "repo"}-${nowMs()}`,
        repoId: current.id,
        name,
        instructions: subDraft.instructions,
        version: currentSubprofile?.version ?? 1,
        createdAt: currentSubprofile?.createdAt ?? nowMs(),
        updatedAt: nowMs(),
      });
      await reloadSubprofiles();
      setSelectedSubprofileId(saved.id);
      setSubDraft({ name: saved.name, instructions: saved.instructions });
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function deleteSubprofile() {
    if (!currentSubprofile) return;
    if (
      !(await composition.confirm.confirm(
        `¿Borrar el subperfil «${currentSubprofile.name}»? Los targets que lo usen se quedarán sin esa capa.`,
        { title: "Borrar subperfil", confirmLabel: "Borrar", tone: "danger" },
      ))
    )
      return;
    try {
      setBusy(true);
      setError(null);
      await composition.profiles.deleteSubprofile(currentSubprofile.id);
      await reloadSubprofiles();
      setSelectedSubprofileId(null);
      setSubDraft({ name: "", instructions: "" });
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function removeRepo(repo: Repo) {
    if (
      !(await composition.confirm.confirm(`¿Quitar el repositorio «${repo.name}» de la app?`, {
        title: "Quitar repositorio",
        confirmLabel: "Quitar",
        tone: "danger",
      }))
    )
      return;
    try {
      setBusy(true);
      setError(null);
      await composition.repos.remove(repo.id);
      await reloadRepos();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  function chooseSubprofile(subprofile: Subprofile | null) {
    setSelectedSubprofileId(subprofile?.id ?? null);
    setSubDraft({
      name: subprofile?.name ?? "",
      instructions: subprofile?.instructions ?? "",
    });
    setError(null);
  }

  return (
    <div className="settings-split">
      <aside className="settings-list">
        <div className="settings-list-head">
          <div className="section-head">
            <h3>Repositorios</h3>
            <span className="muted">{repos.length}</span>
          </div>
          <button className="ghost small" onClick={() => void addRepo()} disabled={busy}>
            Añadir repo…
          </button>
        </div>
        <div className="settings-list-scroll">
          {repos.length === 0 && (
            <p className="muted small-text settings-list-empty">
              Añade la carpeta de un repo git. Su perfil es la base de todos sus worktrees.
            </p>
          )}
          {repos.map((repo) => (
            <button
              key={repo.id}
              type="button"
              className={`settings-list-item ${current?.id === repo.id ? "selected" : ""}`}
              aria-label={`${repo.name} · ${repo.path}`}
              onClick={() => {
                setSelectedId(repo.id);
                setSelectedSubprofileId(null);
                setSubDraft({ name: "", instructions: "" });
                setError(null);
              }}
            >
              <span className="settings-list-main">
                <span className="settings-list-title">{repo.name}</span>
                <span className="settings-list-sub">{repo.path}</span>
              </span>
            </button>
          ))}
        </div>
      </aside>
      <div className="settings-detail">
        {current ? (
          <>
            <div className="settings-detail-head">
              <div>
                <h3>{current.name}</h3>
                <p className="muted small-text">{current.path}</p>
              </div>
              <span className="tool-chip">{current.provider}</span>
            </div>
            <div className="settings-meta-grid">
              <span>Remoto</span>
              <strong>{current.remote ?? "sin remoto"}</strong>
              <span>Rama principal</span>
              <strong>{current.mainBranch}</strong>
              <span>Workspaces</span>
              <strong>
                {workspaces.filter((workspace) => workspace.repoId === current.id).length}
              </strong>
            </div>

            <label className="field" htmlFor="repo-profile">
              <span>Perfil del repo</span>
              <select
                id="repo-profile"
                className="text-input"
                value={current.profileId ?? ""}
                disabled={busy}
                onChange={(event) => void setRepoProfile(current, event.target.value)}
              >
                <option value="">Sin perfil</option>
                {profiles.map((profile) => (
                  <option key={profile.id} value={profile.id}>
                    {profile.name} · v{profile.version}
                  </option>
                ))}
              </select>
              <span className="field-hint">
                Catálogo de MCPs, skills y plugins, AGENTS.md del repo y agentes disponibles. Es la
                base de todos sus worktrees; guardar el perfil incrementa su revisión.
              </span>
            </label>

            <section className="profile-agent-filters">
              <div className="section-head">
                <h3>Subperfiles de target</h3>
                <button
                  className="ghost small"
                  onClick={() => chooseSubprofile(null)}
                  disabled={busy}
                >
                  + Nuevo subperfil
                </button>
              </div>
              <p className="muted small-text">
                Solo añaden su capa de AGENTS.md al target. No tocan el catálogo del repo.
              </p>
              <div className="row">
                {repoSubprofiles.map((subprofile) => (
                  <button
                    key={subprofile.id}
                    type="button"
                    className={`tool-chip ${
                      currentSubprofile?.id === subprofile.id ? "selected" : ""
                    }`}
                    onClick={() => chooseSubprofile(subprofile)}
                  >
                    {subprofile.name} · v{subprofile.version}
                  </button>
                ))}
                {repoSubprofiles.length === 0 && (
                  <span className="muted small-text">Sin subperfiles en este repo.</span>
                )}
              </div>
              <label className="field" htmlFor="subprofile-name">
                <span>Nombre del subperfil</span>
                <input
                  id="subprofile-name"
                  className="text-input"
                  value={subDraft.name}
                  placeholder="Front · Next"
                  onChange={(event) =>
                    setSubDraft((prev) => ({ ...prev, name: event.target.value }))
                  }
                />
              </label>
              <label className="field" htmlFor="subprofile-agents-md">
                <span>AGENTS.md del subperfil</span>
                <textarea
                  id="subprofile-agents-md"
                  className="text-area"
                  rows={7}
                  value={subDraft.instructions}
                  placeholder="Instrucciones propias de este target; se añaden al AGENTS.md combinado…"
                  onChange={(event) =>
                    setSubDraft((prev) => ({ ...prev, instructions: event.target.value }))
                  }
                />
              </label>
              <div className="row">
                {currentSubprofile && (
                  <button
                    className="ghost danger-text"
                    onClick={() => void deleteSubprofile()}
                    disabled={busy}
                  >
                    Borrar subperfil
                  </button>
                )}
                <button className="primary" onClick={() => void saveSubprofile()} disabled={busy}>
                  {busy ? "Guardando…" : "Guardar subperfil"}
                </button>
              </div>
            </section>

            <div className="row">
              <button className="ghost" onClick={() => void refreshRepo(current)} disabled={busy}>
                Refrescar
              </button>
              <button
                className="ghost danger-text"
                onClick={() => void removeRepo(current)}
                disabled={busy}
              >
                Quitar
              </button>
            </div>
            {error && <div className="inline-error">{error}</div>}
          </>
        ) : (
          <p className="muted">Selecciona un repositorio para ver su detalle.</p>
        )}
      </div>
    </div>
  );
}

export function SystemSection({
  worktreesRoot,
  defaultProfileId,
  onWorktreesRootChanged,
}: {
  worktreesRoot: string;
  defaultProfileId?: string | null;
  onWorktreesRootChanged: (root: string) => void;
}) {
  const composition = useAppContext();
  const [worktreesDraft, setWorktreesDraft] = useState(worktreesRoot);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [suspendEnabled, setSuspendEnabled] = useState(true);
  const [idleMinutes, setIdleMinutes] = useState(30);
  const [settingsSaved, setSettingsSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void composition.settings
      .get()
      .then((loaded) => {
        if (!alive) return undefined;
        setSettings(loaded);
        setSuspendEnabled(loaded.suspendInactiveContexts ?? true);
        setIdleMinutes(loaded.contextIdleMinutes ?? 30);
        return undefined;
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [composition]);

  async function saveSettings() {
    try {
      setBusy(true);
      setError(null);
      const saved = await composition.settings.save({
        ...(settings ?? {}),
        version: 2,
        worktreesRoot: worktreesDraft.trim() || null,
        defaultProfileId: defaultProfileId ?? null,
        suspendInactiveContexts: suspendEnabled,
        contextIdleMinutes: idleMinutes,
      });
      const root = saved.worktreesRoot ?? worktreesRoot;
      setWorktreesDraft(root);
      setSettings(saved);
      setSuspendEnabled(saved.suspendInactiveContexts ?? true);
      setIdleMinutes(saved.contextIdleMinutes ?? 30);
      onWorktreesRootChanged(root);
      setSettingsSaved(true);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="settings-pane">
      <div className="settings-section-head">
        <div className="section-head">
          <h3>Rutas y worktrees</h3>
        </div>
        <p className="muted small-text">
          Raíz donde se crean las carpetas de worktree. Por defecto, <code>{worktreesRoot}</code>.
        </p>
      </div>
      <div className="field">
        <label htmlFor="system-worktrees-root">Raíz de worktrees</label>
        <div className="row">
          <input
            id="system-worktrees-root"
            className="text-input"
            value={worktreesDraft}
            placeholder={worktreesRoot}
            onChange={(event) => {
              setWorktreesDraft(event.target.value);
              setSettingsSaved(false);
            }}
          />
        </div>
        <span className="field-hint">Ruta absoluta. Vacío = valor por defecto en app data.</span>
      </div>

      <div className="settings-section-head">
        <div className="section-head">
          <h3>Contextos inactivos</h3>
        </div>
        <p className="muted small-text">
          Al suspenderse, el proceso de opencode se para pero la configuración, la DB y las sesiones
          del contexto se conservan. Se reanuda al abrirlo.
        </p>
      </div>
      <label className={`check ${suspendEnabled ? "on" : ""}`}>
        <input
          type="checkbox"
          checked={suspendEnabled}
          aria-label="Suspender contextos inactivos"
          onChange={(event) => {
            setSuspendEnabled(event.target.checked);
            setSettingsSaved(false);
          }}
        />
        <span className="check-main">
          <span className="check-title">Suspender contextos inactivos</span>
          <span className="check-sub">
            No se suspende un contexto con sesiones en marcha, permisos, formularios, terminal
            abierto ni el workspace que estás viendo.
          </span>
        </span>
      </label>
      <div className="field">
        <label htmlFor="system-idle-minutes">Minutos sin actividad</label>
        <input
          id="system-idle-minutes"
          className="text-input"
          type="number"
          min={1}
          max={1440}
          value={idleMinutes}
          disabled={!suspendEnabled}
          onChange={(event) => {
            setIdleMinutes(Number(event.target.value));
            setSettingsSaved(false);
          }}
        />
        <span className="field-hint">Entre 1 y 1440 minutos.</span>
      </div>

      {defaultProfileId && (
        <p className="muted small-text">
          Perfil por defecto de los workspaces nuevos: <code>{defaultProfileId}</code>.
        </p>
      )}
      {settingsSaved && <div className="ok-box">Ajustes guardados.</div>}
      {error && <div className="inline-error">{error}</div>}
      <div className="row">
        <button className="primary" onClick={() => void saveSettings()} disabled={busy}>
          {busy ? "Guardando…" : "Guardar ajustes"}
        </button>
      </div>
    </div>
  );
}
