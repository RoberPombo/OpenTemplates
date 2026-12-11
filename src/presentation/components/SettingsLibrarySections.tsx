import { useEffect, useMemo, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { errorText } from "../../domain/shared";
import { parseModelRef } from "../../domain/chat/selection";
import { codeModeEnabled, withCodeMode } from "../../domain/profiles/codeMode";
import { slugify } from "../../domain/workspace/wizard";
import type {
  AppSettings,
  AssetInfo,
  Library,
  ProfileManifest,
  Repo,
  Subprofile,
  Workspace,
} from "../../types";
import type { ModelDetails } from "../../domain/models/details";
import { ModelInfoCard } from "./ModelInfoCard";
import { AsyncMultiSearchableSelect, Select } from "./ui";
import type { SelectEntry, SelectOption } from "./ui";

type ProfileField = "agents" | "skills" | "mcps" | "commands" | "plugins";

function nowMs(): number {
  return Date.now();
}

function splitModel(model: string): { provider: string; id: string } {
  const ref = parseModelRef(model);
  return ref ? { provider: ref.providerID, id: ref.id } : { provider: "otros", id: model };
}

function modelLabel(model: string): string {
  const { provider, id } = splitModel(model);
  return model.includes("/") ? `${id} (${provider})` : model;
}

function emptyProfile(): ProfileManifest {
  const now = Date.now();
  return {
    id: "",
    name: "",
    description: "",
    version: 1,
    agents: [],
    skills: [],
    mcps: [],
    directMcps: [],
    commands: [],
    plugins: [],
    models: [],
    model: null,
    permissions: [],
    agentFilters: {},
    createdAt: now,
    updatedAt: now,
  };
}

/** Recorte de una lista (skills o MCPs) para un agente; `undefined` = toda. */
function AgentFilterList({
  label,
  base,
  selected,
  onChange,
}: {
  label: string;
  base: string[];
  selected: string[] | null | undefined;
  onChange: (next: string[] | undefined) => void;
}) {
  const allowed = selected ?? base;
  const toggle = (id: string) => {
    const next = allowed.includes(id) ? allowed.filter((item) => item !== id) : [...allowed, id];
    onChange(next.length === base.length ? undefined : next);
  };
  return (
    <div className="check-list compact">
      {base.map((id) => (
        <label key={id} className={`check ${allowed.includes(id) ? "on" : ""}`}>
          <input
            type="checkbox"
            checked={allowed.includes(id)}
            aria-label={`${label} ${id}`}
            onChange={() => toggle(id)}
          />
          <span className="check-title">{id}</span>
        </label>
      ))}
    </div>
  );
}

function mcpSummary(config: Record<string, unknown>) {
  if (typeof config.url === "string") return config.url;
  if (Array.isArray(config.command)) return config.command.join(" ");
  return "";
}

function AssetChecks({
  items,
  selected,
  onToggle,
}: {
  items: AssetInfo[];
  selected: string[];
  onToggle: (id: string) => void;
}) {
  if (items.length === 0) {
    return <p className="muted small-text">Nada en la biblioteca global.</p>;
  }
  return (
    <div className="check-list compact">
      {items.map((item) => {
        const checked = selected.includes(item.id);
        return (
          <label key={item.id} className={`check ${checked ? "on" : ""}`}>
            <input
              type="checkbox"
              checked={checked}
              aria-label={item.name}
              onChange={() => onToggle(item.id)}
            />
            <span className="check-main">
              <span className="check-title">
                {item.name}
                <span className="tool-chip">{item.source}</span>
              </span>
              <span className="check-sub">{item.description}</span>
            </span>
          </label>
        );
      })}
    </div>
  );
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

export function ProfilesSection({
  profiles,
  library,
  repos = [],
  workspaces = [],
  onProfilesChanged,
  onUpdateWorkspaceProfile,
}: {
  profiles: ProfileManifest[];
  library: Library;
  repos?: Repo[];
  workspaces?: Workspace[];
  onProfilesChanged: (profiles: ProfileManifest[]) => void;
  onUpdateWorkspaceProfile?: (id: string) => Promise<unknown>;
}) {
  const composition = useAppContext();
  const [selectedProfileId, setSelectedProfileId] = useState<string | null>(
    profiles[0]?.id ?? null,
  );
  const [draft, setDraft] = useState<ProfileManifest>(() => profiles[0] ?? emptyProfile());
  const [agentsMdState, setAgentsMdState] = useState<{ id: string | null; text: string }>({
    id: null,
    text: "",
  });
  // El texto pertenece al perfil del que se cargó: al cambiar de perfil se
  // ignora en render hasta que llega el AGENTS.md del nuevo.
  const agentsMd = agentsMdState.id === selectedProfileId ? agentsMdState.text : "";
  function setAgentsMd(text: string) {
    setAgentsMdState({ id: selectedProfileId, text });
  }
  const [globalAgentsMdState, setGlobalAgentsMdState] = useState<{
    id: string | null;
    text: string;
  }>({ id: null, text: "" });
  const globalAgentsMd =
    globalAgentsMdState.id === selectedProfileId ? globalAgentsMdState.text : "";
  function setGlobalAgentsMd(text: string) {
    setGlobalAgentsMdState({ id: selectedProfileId, text });
  }
  const [profileSaved, setProfileSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [catalogModels, setCatalogModels] = useState<ModelDetails[]>([]);
  const [catalogStatus, setCatalogStatus] = useState<"loading" | "ready" | "error">("loading");
  const [subscriptionFilter, setSubscriptionFilter] = useState("");

  useEffect(() => {
    let alive = true;
    composition.modelCatalog
      .list()
      .then((models) => {
        if (alive) {
          setCatalogModels(models);
          setCatalogStatus("ready");
        }
        return undefined;
      })
      .catch(() => {
        if (alive) setCatalogStatus("error");
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition]);

  const catalogIndex = useMemo(
    () => new Map(catalogModels.map((model) => [model.key, model])),
    [catalogModels],
  );

  const subscriptionOptions = useMemo<SelectEntry[]>(() => {
    const providers = new Set<string>();
    for (const key of [...catalogModels.map((model) => model.key), ...draft.models]) {
      const trimmed = key.trim();
      if (trimmed) providers.add(splitModel(trimmed).provider);
    }
    return [
      { value: "", label: "Todas" },
      ...[...providers]
        .sort((left, right) => left.localeCompare(right))
        .map((provider) => ({ value: provider, label: provider })),
    ];
  }, [catalogModels, draft.models]);

  const affectedWorkspaces = useMemo(() => {
    if (!draft.id) return [];
    const repoIds = new Set(
      repos.filter((repo) => repo.profileId === draft.id).map((repo) => repo.id),
    );
    return workspaces.filter((workspace) => workspace.repoId && repoIds.has(workspace.repoId));
  }, [draft.id, repos, workspaces]);

  const codeMode = codeModeEnabled(draft.permissions ?? []);

  const modelOptions = useMemo<SelectEntry[]>(() => {
    const selected = draft.models.map((model) => model.trim()).filter(Boolean);
    const available = catalogModels.filter(
      (model) => !subscriptionFilter || model.providerID === subscriptionFilter,
    );
    const keys = new Set([...available.map((model) => model.key), ...selected]);
    const groups = new Map<string, SelectOption[]>();
    for (const key of keys) {
      const { provider } = splitModel(key);
      const details = catalogIndex.get(key);
      const group = groups.get(provider) ?? [];
      group.push({
        value: key,
        label: modelLabel(key),
        searchText: key,
        tooltip: details ? <ModelInfoCard details={details} /> : undefined,
      });
      groups.set(provider, group);
    }
    return [...groups.entries()]
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([label, options]) => ({
        label,
        options: options.sort((left, right) => left.label.localeCompare(right.label)),
      }));
  }, [catalogIndex, catalogModels, draft.models, subscriptionFilter]);

  useEffect(() => {
    if (!selectedProfileId) return;
    let alive = true;
    composition.profiles
      .agentsMd(selectedProfileId)
      .then((text) => {
        if (alive) setAgentsMdState({ id: selectedProfileId, text });
        return undefined;
      })
      .catch(() => {
        if (alive) setAgentsMdState({ id: selectedProfileId, text: "" });
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [selectedProfileId, composition]);

  useEffect(() => {
    if (!selectedProfileId) return;
    let alive = true;
    composition.profiles
      .globalAgentsMd(selectedProfileId)
      .then((text) => {
        if (alive) setGlobalAgentsMdState({ id: selectedProfileId, text });
        return undefined;
      })
      .catch(() => {
        if (alive) setGlobalAgentsMdState({ id: selectedProfileId, text: "" });
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [selectedProfileId, composition]);

  function chooseProfile(profile: ProfileManifest) {
    setSelectedProfileId(profile.id);
    setDraft({ ...profile });
    setProfileSaved(false);
    setError(null);
  }

  function newProfile() {
    setSelectedProfileId(null);
    setDraft(emptyProfile());
    setAgentsMd("");
    setGlobalAgentsMd("");
    setProfileSaved(false);
    setError(null);
  }

  function toggle(field: ProfileField, id: string) {
    setDraft((prev) => {
      const current = new Set(prev[field]);
      if (current.has(id)) current.delete(id);
      else current.add(id);
      return { ...prev, [field]: [...current] };
    });
    setProfileSaved(false);
  }

  function toggleMcp(name: string) {
    setDraft((prev) => {
      const current = new Set(prev.mcps);
      if (current.has(name)) current.delete(name);
      else current.add(name);
      return {
        ...prev,
        mcps: [...current],
        directMcps: (prev.directMcps ?? []).filter((item) => current.has(item)),
      };
    });
    setProfileSaved(false);
  }

  function toggleDirectMcp(name: string) {
    setDraft((prev) => {
      const current = new Set(prev.directMcps ?? []);
      if (current.has(name)) current.delete(name);
      else current.add(name);
      return { ...prev, directMcps: [...current] };
    });
    setProfileSaved(false);
  }

  function toggleCodeMode(enabled: boolean) {
    setDraft((prev) => ({
      ...prev,
      permissions: withCodeMode(prev.permissions ?? [], enabled),
    }));
    setProfileSaved(false);
  }

  function setAgentFilter(agent: string, field: "skills" | "mcps", next: string[] | undefined) {
    setDraft((prev) => {
      const filters = { ...(prev.agentFilters ?? {}) };
      const current = { ...(filters[agent] ?? {}) };
      if (next === undefined) delete current[field];
      else current[field] = next;
      if (current.skills === undefined && current.mcps === undefined) delete filters[agent];
      else filters[agent] = current;
      return { ...prev, agentFilters: filters };
    });
    setProfileSaved(false);
  }

  function resetAgentFilter(agent: string) {
    setDraft((prev) => {
      const filters = { ...(prev.agentFilters ?? {}) };
      delete filters[agent];
      return { ...prev, agentFilters: filters };
    });
    setProfileSaved(false);
  }

  function removeModel(model: string) {
    setDraft((prev) => ({
      ...prev,
      models: prev.models.filter((item) => item !== model),
      model: prev.model === model ? null : prev.model,
    }));
    setProfileSaved(false);
  }

  async function saveProfile() {
    const name = draft.name.trim();
    if (!name) {
      setError("El perfil necesita un nombre.");
      return;
    }
    const id = draft.id || slugify(name);
    if (!id) {
      setError("El nombre no genera un identificador válido.");
      return;
    }
    try {
      setBusy(true);
      setError(null);
      const models = [...new Set(draft.models.map((model) => model.trim()))].filter(Boolean);
      const model = draft.model && models.includes(draft.model) ? draft.model : null;
      const agentFilters = Object.fromEntries(
        Object.entries(draft.agentFilters ?? {}).filter(
          ([agent, filter]) =>
            draft.agents.includes(agent) &&
            (filter.skills !== undefined || filter.mcps !== undefined),
        ),
      );
      const directMcps = [...new Set(draft.directMcps ?? [])].filter((mcp) =>
        draft.mcps.includes(mcp),
      );
      const saved = await composition.profiles.save({
        ...draft,
        id,
        name,
        models,
        model,
        agentFilters,
        directMcps,
      });
      await composition.profiles.saveAgentsMd(saved.id, agentsMd);
      await composition.profiles.saveGlobalAgentsMd(saved.id, globalAgentsMd);
      onProfilesChanged(await composition.profiles.list());
      setSelectedProfileId(saved.id);
      setDraft({ ...saved });
      setProfileSaved(true);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function deleteProfile() {
    if (!draft.id) return;
    if (
      !(await composition.confirm.confirm(
        `¿Borrar el perfil «${draft.name}»? Los workspaces existentes conservan su selección congelada.`,
        { title: "Borrar perfil", confirmLabel: "Borrar", tone: "danger" },
      ))
    ) {
      return;
    }
    try {
      setBusy(true);
      setError(null);
      await composition.profiles.delete(draft.id);
      const next = await composition.profiles.list();
      onProfilesChanged(next);
      setSelectedProfileId(next[0]?.id ?? null);
      setDraft(next[0] ?? emptyProfile());
      setProfileSaved(false);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function updateAffectedWorkspace(id: string) {
    if (!onUpdateWorkspaceProfile) return;
    try {
      setBusy(true);
      setError(null);
      await onUpdateWorkspaceProfile(id);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="settings-split">
      <aside className="settings-list">
        <div className="settings-list-head">
          <div className="section-head">
            <h3>Perfiles</h3>
            <span className="muted">{profiles.length}</span>
          </div>
          <button className="ghost small" onClick={newProfile}>
            + Nuevo perfil
          </button>
        </div>
        <div className="settings-list-scroll">
          {profiles.map((profile) => (
            <button
              key={profile.id}
              type="button"
              className={`settings-list-item ${selectedProfileId === profile.id ? "selected" : ""}`}
              aria-label={`${profile.name} · ${profile.id}`}
              onClick={() => chooseProfile(profile)}
            >
              <span className="settings-list-main">
                <span className="settings-list-title">{profile.name}</span>
                <span className="settings-list-sub">
                  {profile.id} · v{profile.version}
                </span>
              </span>
            </button>
          ))}
          {profiles.length === 0 && (
            <p className="muted small-text settings-list-empty">
              Sin perfiles. Crea uno para agrupar agentes, skills y MCPs.
            </p>
          )}
        </div>
      </aside>

      <div className="settings-detail profile-editor">
        <div className="form-grid two">
          <label className="field" htmlFor="profile-name">
            <span>Nombre</span>
            <input
              id="profile-name"
              className="text-input"
              value={draft.name}
              onChange={(event) => setDraft((prev) => ({ ...prev, name: event.target.value }))}
            />
          </label>
          <label className="field" htmlFor="profile-id">
            <span>Id</span>
            <input
              id="profile-id"
              className="text-input"
              value={draft.id}
              placeholder="se deriva del nombre"
              disabled={selectedProfileId !== null}
              onChange={(event) => setDraft((prev) => ({ ...prev, id: event.target.value }))}
            />
          </label>
          <label className="field" htmlFor="profile-description">
            <span>Descripción</span>
            <input
              id="profile-description"
              className="text-input"
              value={draft.description}
              onChange={(event) =>
                setDraft((prev) => ({
                  ...prev,
                  description: event.target.value,
                }))
              }
            />
          </label>
          <label className="field" htmlFor="profile-version">
            <span>Revisión</span>
            <input
              id="profile-version"
              className="text-input"
              type="number"
              min={1}
              value={draft.version}
              readOnly
              title="Se incrementa al guardar el perfil"
            />
          </label>
        </div>

        <div className="field">
          <span>Modelos del selector</span>
          <div className="model-picker">
            <Select
              aria-label="Suscripción"
              value={subscriptionFilter}
              placeholder="Todas"
              options={subscriptionOptions}
              variant="field"
              className="model-picker-subscription"
              onValueChange={setSubscriptionFilter}
            />
            <AsyncMultiSearchableSelect
              aria-label="Modelos del perfil"
              value={draft.models}
              options={modelOptions}
              placeholder={catalogStatus === "loading" ? "Cargando modelos…" : "Buscar modelo…"}
              disabled={catalogStatus === "loading"}
              variant="field"
              className="model-picker-models"
              emptyText={
                catalogStatus === "error"
                  ? "No se pudo cargar el catálogo de modelos"
                  : "No hay modelos que coincidan"
              }
              onValueChange={(models) => {
                setDraft((prev) => ({
                  ...prev,
                  models,
                  model: prev.model && models.includes(prev.model) ? prev.model : null,
                }));
                setProfileSaved(false);
              }}
            />
          </div>
          {draft.models.length > 0 ? (
            <div className="model-chips">
              {draft.models.map((model) => (
                <span key={model} className="model-chip">
                  {modelLabel(model)}
                  <button
                    type="button"
                    aria-label={`Quitar ${model}`}
                    onClick={() => removeModel(model)}
                  >
                    ×
                  </button>
                </span>
              ))}
            </div>
          ) : (
            <p className="muted small-text">
              Sin selección, el selector ofrece todos los modelos disponibles.
            </p>
          )}
          {catalogStatus === "error" && (
            <p className="muted small-text">
              No se pudo leer el catálogo de opencode; se conservan los modelos ya asignados.
            </p>
          )}
        </div>

        <div className="field">
          <span>Modelo por defecto</span>
          <Select
            aria-label="Modelo por defecto"
            value={draft.model ?? ""}
            placeholder="Sin modelo por defecto"
            options={[...new Set(draft.models.map((model) => model.trim()))]
              .filter(Boolean)
              .map((model) => {
                const details = catalogIndex.get(model);
                return {
                  value: model,
                  label: modelLabel(model),
                  tooltip: details ? <ModelInfoCard details={details} /> : undefined,
                };
              })}
            variant="field"
            onValueChange={(model) => {
              setDraft((prev) => ({
                ...prev,
                model: model || null,
              }));
              setProfileSaved(false);
            }}
          />
        </div>
        <p className="muted small-text">
          El modelo por defecto se aplica a los agentes que no traen uno asignado.
        </p>

        <section className="profile-code-mode">
          <div className="section-head">
            <h3>Code Mode</h3>
            <span className="muted">{codeMode ? "activo" : "desactivado"}</span>
          </div>
          <label className={`check ${codeMode ? "on" : ""}`}>
            <input
              type="checkbox"
              checked={codeMode}
              aria-label="Code Mode (execute)"
              onChange={(event) => toggleCodeMode(event.target.checked)}
            />
            <span className="check-main">
              <span className="check-title">Permitir la herramienta execute</span>
              <span className="check-sub">
                Un paso del modelo encadena y filtra llamadas en JavaScript. Al apagarlo, las tools
                de los MCPs se listan directamente y cada request gasta más tokens.
              </span>
            </span>
          </label>
          <p className="muted small-text">
            Se aplica al actualizar la base del worktree: forma parte de la configuración del
            contexto.
          </p>
        </section>

        <div className="profile-assets">
          <section>
            <div className="section-head">
              <h3>Agentes</h3>
              <span className="muted">{draft.agents.length}</span>
            </div>
            <AssetChecks
              items={library.agents}
              selected={draft.agents}
              onToggle={(id) => toggle("agents", id)}
            />
          </section>
          <section>
            <div className="section-head">
              <h3>Skills</h3>
              <span className="muted">{draft.skills.length}</span>
            </div>
            <div className="check-list compact">
              {library.skills.map((skill) => {
                const checked = draft.skills.includes(skill.id);
                return (
                  <label key={skill.id} className={`check ${checked ? "on" : ""}`}>
                    <input
                      type="checkbox"
                      checked={checked}
                      aria-label={skill.name}
                      onChange={() => toggle("skills", skill.id)}
                    />
                    <span className="check-main">
                      <span className="check-title">{skill.name}</span>
                      <span className="check-sub">{skill.description}</span>
                    </span>
                  </label>
                );
              })}
            </div>
          </section>
          <section>
            <div className="section-head">
              <h3>MCPs</h3>
              <span className="muted">{draft.mcps.length}</span>
            </div>
            <div className="check-list compact">
              {library.mcps.map((mcp) => {
                const checked = draft.mcps.includes(mcp.name);
                const direct = checked && (draft.directMcps ?? []).includes(mcp.name);
                return (
                  <div key={mcp.name} className={`check mcp-check ${checked ? "on" : ""}`}>
                    <input
                      id={`profile-mcp-${mcp.name}`}
                      type="checkbox"
                      checked={checked}
                      aria-label={mcp.name}
                      onChange={() => toggleMcp(mcp.name)}
                    />
                    <label className="check-main" htmlFor={`profile-mcp-${mcp.name}`}>
                      <span className="check-title">{mcp.name}</span>
                      <span className="check-sub">{mcpSummary(mcp.config)}</span>
                    </label>
                    {checked && (
                      <button
                        type="button"
                        className={`tool-chip mcp-codemode ${direct ? "on" : ""}`}
                        aria-label={`Code Mode de ${mcp.name}`}
                        aria-pressed={!direct}
                        title={
                          direct
                            ? "Sus tools se listan directamente"
                            : "Sus tools se usan desde execute"
                        }
                        onClick={() => toggleDirectMcp(mcp.name)}
                      >
                        {direct ? "directo" : "execute"}
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
            <p className="muted small-text">
              Por defecto sus tools se usan desde <code>execute</code>; «directo» las lista en cada
              request. Se aplica al actualizar la base del worktree.
            </p>
          </section>
          <section>
            <div className="section-head">
              <h3>Comandos</h3>
              <span className="muted">{draft.commands.length}</span>
            </div>
            <AssetChecks
              items={library.commands}
              selected={draft.commands}
              onToggle={(id) => toggle("commands", id)}
            />
          </section>
          <section>
            <div className="section-head">
              <h3>Plugins</h3>
              <span className="muted">{draft.plugins.length}</span>
            </div>
            <AssetChecks
              items={library.plugins}
              selected={draft.plugins}
              onToggle={(id) => toggle("plugins", id)}
            />
          </section>
        </div>

        <section className="profile-agent-filters">
          <div className="section-head">
            <h3>Qué ve cada agente</h3>
            <span className="muted">sin tocar = toda la base</span>
          </div>
          {draft.agents.length === 0 ? (
            <p className="muted small-text">Elige agentes para recortar sus skills o MCPs.</p>
          ) : (
            draft.agents.map((agent) => {
              const filter = draft.agentFilters?.[agent];
              return (
                <div key={agent} className="profile-agent-filter">
                  <div className="section-head">
                    <h4>{agent}</h4>
                    <button
                      type="button"
                      className="ghost small"
                      onClick={() => resetAgentFilter(agent)}
                    >
                      Toda la base
                    </button>
                  </div>
                  <div className="profile-agent-lists">
                    <div>
                      <span className="muted small-text">Skills</span>
                      <AgentFilterList
                        label="skills"
                        base={draft.skills}
                        selected={filter?.skills}
                        onChange={(next) => setAgentFilter(agent, "skills", next)}
                      />
                    </div>
                    <div>
                      <span className="muted small-text">MCPs</span>
                      <AgentFilterList
                        label="mcps"
                        base={draft.mcps}
                        selected={filter?.mcps}
                        onChange={(next) => setAgentFilter(agent, "mcps", next)}
                      />
                    </div>
                  </div>
                </div>
              );
            })
          )}
          <p className="muted small-text">
            Solo cambia lo que ve el modelo. La base del worktree sigue cargando todas las skills y
            MCPs en el mismo servidor.
          </p>
        </section>

        <label className="field" htmlFor="profile-global-agents-md">
          <span>AGENTS.md global de la plantilla</span>
          <textarea
            id="profile-global-agents-md"
            className="text-area"
            rows={6}
            value={globalAgentsMd}
            placeholder="Reglas globales para los worktrees que usen este perfil; se suman tras el AGENTS.md global de la máquina…"
            onChange={(event) => {
              setGlobalAgentsMd(event.target.value);
              setProfileSaved(false);
            }}
          />
        </label>
        <p className="muted small-text">
          Es una capa propia del perfil: no modifica el AGENTS.md global del usuario ni los del
          repo, así que el resto del equipo no la ve.
        </p>

        <label className="field" htmlFor="profile-agents-md">
          <span>AGENTS.md del perfil de repo</span>
          <textarea
            id="profile-agents-md"
            className="text-area"
            rows={6}
            value={agentsMd}
            placeholder="Instrucciones de la base del repo; se combinan con las del subperfil y del worktree…"
            onChange={(event) => {
              setAgentsMd(event.target.value);
              setProfileSaved(false);
            }}
          />
        </label>
        <p className="muted small-text">
          Guardar el perfil incrementa su revisión. Los worktrees existentes conservan la revisión
          congelada hasta que los actualices uno a uno. Asigna el perfil a un repo en Ajustes →
          Repositorios.
        </p>
        {profileSaved && (
          <div className="ok-box">
            Perfil guardado · revisión v{draft.version}. Los worktrees conservan su base congelada
            hasta que los actualices.
            {affectedWorkspaces.length > 0 && (
              <div className="row">
                {affectedWorkspaces.map((workspace) => (
                  <button
                    key={workspace.id}
                    className="ghost small"
                    disabled={busy}
                    onClick={() => void updateAffectedWorkspace(workspace.id)}
                  >
                    Actualizar {workspace.name}
                    {workspace.profilePending ? " (pendiente)" : ""}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}
        {error && <div className="inline-error">{error}</div>}
        <div className="row">
          {draft.id && (
            <button
              className="ghost danger-text"
              onClick={() => void deleteProfile()}
              disabled={busy}
            >
              Borrar perfil
            </button>
          )}
          <button className="primary" onClick={() => void saveProfile()} disabled={busy}>
            {busy ? "Guardando…" : "Guardar perfil"}
          </button>
        </div>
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
