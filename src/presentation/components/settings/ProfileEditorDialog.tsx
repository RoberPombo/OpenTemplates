/**
 * Editor de un perfil en modal con pestañas.
 *
 * La lista de Ajustes → Perfiles solo resume los perfiles; crear o editar abre
 * este diálogo. Base concentra identidad y checks, AGENTS.md muestra el texto
 * real global y el del repo asignado (más las capas propias del perfil), Modelos
 * el selector del chat, y Skills / Plugins / MCPs / Agentes lo que ve el perfil.
 */
import { useEffect, useMemo, useState } from "react";
import { Tabs } from "@base-ui/react/tabs";
import { useAppContext } from "../../context/AppContext";
import { errorText } from "../../../domain/shared";
import { slugify } from "../../../domain/shared/paths";
import { parseModelRef } from "../../../domain/chat/selection";
import { codeModeEnabled, withCodeMode } from "../../../domain/profiles/codeMode";
import {
  PROVIDER_DISCOVERY_OPTIONS,
  cleanProviderDiscovery,
  isProviderDiscoveryFormat,
  withProviderDiscovery,
} from "../../../domain/profiles/providerDiscovery";
import type {
  AssetInfo,
  Library,
  ProfileManifest,
  ProviderDiscoveryFormat,
  Repo,
} from "../../../types";
import type { ModelDetails } from "../../../domain/models/details";
import { ModelInfoCard } from "../ModelInfoCard";
import { AsyncMultiSearchableSelect, Button, Select } from "../ui";
import type { SelectEntry, SelectOption } from "../ui";
import { Modal } from "../ui/Modal";
import { McpCatalogPicker, PluginCatalogPicker, SkillCatalogPicker } from "./ProfileCatalogPickers";

type ProfileField = "agents" | "skills" | "mcps" | "commands" | "plugins";

type Props = {
  /** `null` crea un perfil nuevo; un manifiesto edita ese perfil. */
  profile: ProfileManifest | null;
  /** Perfiles existentes, para que el id derivado no choque. */
  profiles: ProfileManifest[];
  library: Library;
  /** Repos asignados a este perfil; de ahí sale el AGENTS.md del proyecto. */
  repos?: Repo[];
  onSaved: (profile: ProfileManifest) => void;
  onDeleted?: (id: string) => void;
  onLibraryChanged?: () => void | Promise<void>;
  onClose: () => void;
};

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
    pluginPackages: [],
    models: [],
    model: null,
    providerDiscovery: {},
    permissions: [],
    agentFilters: {},
    createdAt: now,
    updatedAt: now,
  };
}

function uniqueProfileId(name: string, existing: Iterable<string>): string {
  const base = slugify(name) || "perfil";
  const used = new Set(existing);
  let candidate = base;
  let suffix = 2;
  while (used.has(candidate)) {
    candidate = `${base}-${suffix}`;
    suffix += 1;
  }
  return candidate;
}

function splitModel(model: string): { provider: string; id: string } {
  const ref = parseModelRef(model);
  return ref ? { provider: ref.providerID, id: ref.id } : { provider: "otros", id: model };
}

function modelLabel(model: string): string {
  const { provider, id } = splitModel(model);
  return model.includes("/") ? `${id} (${provider})` : model;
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

export function ProfileEditorDialog({
  profile,
  profiles,
  library,
  repos = [],
  onSaved,
  onDeleted,
  onLibraryChanged,
  onClose,
}: Props) {
  const composition = useAppContext();
  const [draft, setDraft] = useState<ProfileManifest>(() =>
    profile ? { ...profile } : emptyProfile(),
  );
  const [profileRepoMd, setProfileRepoMd] = useState("");
  const [profileGlobalMd, setProfileGlobalMd] = useState("");
  const [profileMdLoaded, setProfileMdLoaded] = useState(profile === null);
  const [machineMd, setMachineMd] = useState("");
  const [machineLoaded, setMachineLoaded] = useState(false);
  const [machineDirty, setMachineDirty] = useState(false);
  const [repoMd, setRepoMd] = useState("");
  const [repoLoaded, setRepoLoaded] = useState(true);
  const [repoDirty, setRepoDirty] = useState(false);
  const [repoChoice, setRepoChoice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [catalogModels, setCatalogModels] = useState<ModelDetails[]>([]);
  const [catalogStatus, setCatalogStatus] = useState<"loading" | "ready" | "error">("loading");
  const [providerIds, setProviderIds] = useState<string[]>([]);
  const [providerStatus, setProviderStatus] = useState<"loading" | "ready" | "error">("loading");
  const [subscriptionFilter, setSubscriptionFilter] = useState("");
  const [tab, setTab] = useState("base");

  const profileId = profile?.id ?? null;
  const derivedId =
    profileId ??
    (draft.name.trim()
      ? uniqueProfileId(
          draft.name,
          profiles.map((item) => item.id),
        )
      : "");
  const codeMode = codeModeEnabled(draft.permissions ?? []);
  const assignedRepos = useMemo(
    () => (profileId ? repos.filter((repo) => repo.profileId === profileId) : []),
    [profileId, repos],
  );
  const selectedRepoId = assignedRepos.some((repo) => repo.id === repoChoice)
    ? repoChoice
    : (assignedRepos[0]?.id ?? null);
  const filesLoaded = machineLoaded && (!selectedRepoId || repoLoaded);

  useEffect(() => {
    // Un perfil nuevo ya arranca con AGENTS.md vacío y profileMdLoaded=true.
    if (!profileId) return;
    let alive = true;
    // oxlint-disable-next-line react/set-state-in-effect -- marca la carga del AGENTS.md del perfil
    setProfileMdLoaded(false);
    Promise.all([
      composition.profiles.agentsMd(profileId),
      composition.profiles.globalAgentsMd(profileId),
    ])
      .then(([repoText, globalText]) => {
        if (!alive) return undefined;
        setProfileRepoMd(repoText);
        setProfileGlobalMd(globalText);
        setProfileMdLoaded(true);
        return undefined;
      })
      .catch(() => {
        if (!alive) return undefined;
        setProfileRepoMd("");
        setProfileGlobalMd("");
        setProfileMdLoaded(true);
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition, profileId]);

  useEffect(() => {
    let alive = true;
    composition.profiles
      .machineAgentsMd()
      .then((text) => {
        if (!alive) return undefined;
        setMachineMd(text);
        setMachineLoaded(true);
        return undefined;
      })
      .catch(() => {
        if (!alive) return undefined;
        setMachineMd("");
        setMachineLoaded(true);
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition]);

  useEffect(() => {
    if (!selectedRepoId) {
      /* oxlint-disable-next-line react/set-state-in-effect -- sin repo asignado no hay fichero que cargar */
      setRepoLoaded(true);
      return;
    }
    let alive = true;
    /* oxlint-disable-next-line react/set-state-in-effect -- marca la carga del AGENTS.md del repo */
    setRepoLoaded(false);
    setRepoDirty(false);
    composition.profiles
      .repoAgentsMd(selectedRepoId)
      .then((text) => {
        if (!alive) return undefined;
        setRepoMd(text);
        setRepoLoaded(true);
        return undefined;
      })
      .catch(() => {
        if (!alive) return undefined;
        setRepoMd("");
        setRepoLoaded(true);
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition, selectedRepoId]);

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

  useEffect(() => {
    let alive = true;
    composition.modelCatalog
      .providers()
      .then((ids) => {
        if (alive) {
          setProviderIds(ids);
          setProviderStatus("ready");
        }
        return undefined;
      })
      .catch(() => {
        if (alive) setProviderStatus("error");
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

  const discoveryProviders = useMemo(
    () =>
      [...new Set([...providerIds, ...Object.keys(draft.providerDiscovery ?? {})])].sort((a, b) =>
        a.localeCompare(b),
      ),
    [providerIds, draft.providerDiscovery],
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

  function toggle(field: ProfileField, id: string) {
    setDraft((prev) => {
      const current = new Set(prev[field]);
      if (current.has(id)) current.delete(id);
      else current.add(id);
      return { ...prev, [field]: [...current] };
    });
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
  }

  function toggleDirectMcp(name: string) {
    setDraft((prev) => {
      const current = new Set(prev.directMcps ?? []);
      if (current.has(name)) current.delete(name);
      else current.add(name);
      return { ...prev, directMcps: [...current] };
    });
  }

  function toggleCodeMode(enabled: boolean) {
    setDraft((prev) => ({
      ...prev,
      permissions: withCodeMode(prev.permissions ?? [], enabled),
    }));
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
  }

  function resetAgentFilter(agent: string) {
    setDraft((prev) => {
      const filters = { ...(prev.agentFilters ?? {}) };
      delete filters[agent];
      return { ...prev, agentFilters: filters };
    });
  }

  function removeModel(model: string) {
    setDraft((prev) => ({
      ...prev,
      models: prev.models.filter((item) => item !== model),
      model: prev.model === model ? null : prev.model,
    }));
  }

  function setProviderDiscovery(providerId: string, rawFormat: string) {
    const format: ProviderDiscoveryFormat | "" = isProviderDiscoveryFormat(rawFormat)
      ? rawFormat
      : "";
    setDraft((prev) => ({
      ...prev,
      providerDiscovery: withProviderDiscovery(prev.providerDiscovery, providerId, format),
    }));
  }

  async function save() {
    const name = draft.name.trim();
    if (!name) {
      setError("El perfil necesita un nombre.");
      return;
    }
    if (!profileMdLoaded) {
      setError("Espera a que se cargue el AGENTS.md del perfil.");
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
      const pluginPackages = [...new Set(draft.pluginPackages ?? [])].filter(Boolean);
      const saved = await composition.profiles.save({
        ...draft,
        id: derivedId,
        name,
        models,
        model,
        agentFilters,
        directMcps,
        pluginPackages,
        providerDiscovery: cleanProviderDiscovery(draft.providerDiscovery),
      });
      await composition.profiles.saveAgentsMd(saved.id, profileRepoMd);
      await composition.profiles.saveGlobalAgentsMd(saved.id, profileGlobalMd);
      if (machineDirty) await composition.profiles.saveMachineAgentsMd(machineMd);
      if (selectedRepoId && repoDirty) {
        await composition.profiles.saveRepoAgentsMd(selectedRepoId, repoMd);
      }
      onSaved(saved);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    if (!profileId) return;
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
      await composition.profiles.delete(profileId);
      onDeleted?.(profileId);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title={profileId ? `Editar «${profile?.name}»` : "Nuevo perfil"}
      description="Los cambios se congelan por workspace; guardar incrementa la revisión del perfil."
      titleId="profile-editor-title"
      className="profile-editor-dialog"
      onClose={onClose}
      dismissible={!busy}
      closeDisabled={busy}
      footer={
        <>
          {profileId && (
            <Button className="danger-text" disabled={busy} onClick={() => void remove()}>
              Borrar perfil
            </Button>
          )}
          <span className="row">
            <Button onClick={onClose} disabled={busy}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              disabled={busy || !profileMdLoaded}
              onClick={() => void save()}
            >
              {busy ? "Guardando…" : "Guardar perfil"}
            </Button>
          </span>
        </>
      }
    >
      <Tabs.Root value={tab} onValueChange={(value) => setTab(String(value))}>
        <Tabs.List className="profile-tabs" aria-label="Secciones del perfil">
          <Tabs.Tab value="base">Base</Tabs.Tab>
          <Tabs.Tab value="agents-md">AGENTS.md</Tabs.Tab>
          <Tabs.Tab value="models">Modelos</Tabs.Tab>
          <Tabs.Tab value="skills">Skills</Tabs.Tab>
          <Tabs.Tab value="plugins">Plugins</Tabs.Tab>
          <Tabs.Tab value="mcps">MCPs</Tabs.Tab>
          <Tabs.Tab value="agents">Agentes</Tabs.Tab>
        </Tabs.List>

        <Tabs.Panel value="base" className="profile-tab-panel">
          <div className="form-grid two">
            <label className="field" htmlFor="profile-name">
              <span>Nombre</span>
              <input
                id="profile-name"
                className="text-input"
                autoFocus
                value={draft.name}
                onChange={(event) => setDraft((prev) => ({ ...prev, name: event.target.value }))}
              />
            </label>
            <label className="field" htmlFor="profile-description">
              <span>Descripción</span>
              <input
                id="profile-description"
                className="text-input"
                value={draft.description}
                onChange={(event) =>
                  setDraft((prev) => ({ ...prev, description: event.target.value }))
                }
              />
            </label>
          </div>

          <div className="profile-revision-line">
            <span className="muted">Revisión</span>
            <output className="profile-revision" aria-label="Revisión">
              v{draft.version}
            </output>
            <span className="muted small-text">
              Se calcula al guardar: cada creación o edición ajusta la revisión.
            </span>
          </div>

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
                  Un paso del modelo encadena y filtra llamadas en JavaScript. Al apagarlo, las
                  tools de los MCPs se listan directamente y cada request gasta más tokens.
                </span>
              </span>
            </label>
          </section>
        </Tabs.Panel>

        <Tabs.Panel value="agents-md" className="profile-tab-panel">
          <p className="muted small-text">
            Se muestran los ficheros AGENTS.md reales, no solo las capas del perfil. Puedes
            reescribirlos o vaciarlos por completo.
          </p>

          <label className="field" htmlFor="machine-agents-md">
            <span>AGENTS.md global de la máquina</span>
            <textarea
              id="machine-agents-md"
              className="text-area"
              rows={12}
              value={machineMd}
              disabled={!machineLoaded}
              placeholder="Reglas globales de opencode para todos los perfiles y workspaces…"
              onChange={(event) => {
                setMachineMd(event.target.value);
                setMachineDirty(true);
              }}
            />
          </label>
          <p className="muted small-text">
            Es el mismo para todos los perfiles; al guardar aquí cambia el AGENTS.md global de la
            máquina. Los workspaces existentes lo aplican al actualizar su base.
          </p>

          <section>
            <div className="section-head">
              <h3>AGENTS.md del proyecto</h3>
            </div>
            {assignedRepos.length === 0 ? (
              <p className="muted small-text">
                Este perfil no está asignado a ningún repo. Asígnalo en Ajustes → Repositorios para
                ver y editar aquí su AGENTS.md.
              </p>
            ) : (
              <>
                {assignedRepos.length > 1 && (
                  <label className="field" htmlFor="profile-agents-md-repo">
                    <span>Proyecto</span>
                    <select
                      id="profile-agents-md-repo"
                      className="text-input"
                      value={selectedRepoId ?? ""}
                      onChange={(event) => setRepoChoice(event.target.value)}
                    >
                      {assignedRepos.map((repo) => (
                        <option key={repo.id} value={repo.id}>
                          {repo.name}
                        </option>
                      ))}
                    </select>
                  </label>
                )}
                <p className="muted small-text">
                  {assignedRepos.find((repo) => repo.id === selectedRepoId)?.path}
                </p>
                <label className="field" htmlFor="repo-agents-md">
                  <span>AGENTS.md del repo</span>
                  <textarea
                    id="repo-agents-md"
                    className="text-area"
                    rows={12}
                    value={repoMd}
                    disabled={!repoLoaded}
                    placeholder="Instrucciones del repo asignado a este perfil…"
                    onChange={(event) => {
                      setRepoMd(event.target.value);
                      setRepoDirty(true);
                    }}
                  />
                </label>
                <p className="muted small-text">
                  Los workspaces existentes aplican el cambio al actualizar su base.
                </p>
              </>
            )}
          </section>

          <details className="profile-layer-editors">
            <summary>Capas propias del perfil</summary>
            <p className="muted small-text">
              Se suman a los AGENTS.md reales solo en los workspaces que usen este perfil. No
              modifican los ficheros del repo ni el global de la máquina.
            </p>
            <label className="field" htmlFor="profile-global-agents-md">
              <span>Capa global del perfil</span>
              <textarea
                id="profile-global-agents-md"
                className="text-area"
                rows={8}
                value={profileGlobalMd}
                disabled={!profileMdLoaded}
                placeholder="Reglas extra para los workspaces que usen este perfil…"
                onChange={(event) => setProfileGlobalMd(event.target.value)}
              />
            </label>
            <label className="field" htmlFor="profile-agents-md">
              <span>Capa del repo del perfil</span>
              <textarea
                id="profile-agents-md"
                className="text-area"
                rows={8}
                value={profileRepoMd}
                disabled={!profileMdLoaded}
                placeholder="Instrucciones propias de la base de este perfil…"
                onChange={(event) => setProfileRepoMd(event.target.value)}
              />
            </label>
          </details>
        </Tabs.Panel>

        <Tabs.Panel value="models" className="profile-tab-panel">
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
                variant="field"
                className="model-picker-models"
                emptyText={
                  catalogStatus === "loading"
                    ? "Cargando modelos…"
                    : catalogStatus === "error"
                      ? "No se pudo cargar el catálogo de modelos"
                      : "No hay modelos que coincidan"
                }
                onValueChange={(models) => {
                  setDraft((prev) => ({
                    ...prev,
                    models,
                    model: prev.model && models.includes(prev.model) ? prev.model : null,
                  }));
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
                setDraft((prev) => ({ ...prev, model: model || null }));
              }}
            />
          </div>
          <p className="muted small-text">
            El modelo por defecto se aplica a los agentes que no traen uno asignado.
          </p>

          <section className="profile-provider-discovery">
            <div className="section-head">
              <h3>Descubrimiento de modelos</h3>
              <span className="muted">
                {Object.keys(draft.providerDiscovery ?? {}).length} activos
              </span>
            </div>
            <p className="muted small-text">
              Lista los modelos de un proveedor propio declarado en <code>providers</code> de la
              configuración global de opencode sin escribirlos a mano. Cambiarlo modifica la config
              del contexto: los workspaces existentes deben actualizar su base para estrenarlo.
            </p>
            {providerStatus === "loading" && discoveryProviders.length === 0 ? (
              <p className="muted small-text">Cargando proveedores…</p>
            ) : providerStatus === "error" && discoveryProviders.length === 0 ? (
              <p className="muted small-text">
                No se pudo leer la configuración global de opencode.
              </p>
            ) : discoveryProviders.length === 0 ? (
              <p className="muted small-text">
                No hay proveedores propios en <code>providers</code> de la configuración global.
              </p>
            ) : (
              <div className="profile-provider-discovery-list">
                {discoveryProviders.map((providerId) => (
                  <div key={providerId} className="profile-provider-discovery-row">
                    <span className="profile-provider-discovery-name">{providerId}</span>
                    <Select
                      aria-label={`Descubrimiento de ${providerId}`}
                      value={draft.providerDiscovery?.[providerId] ?? ""}
                      placeholder="Sin descubrimiento"
                      options={PROVIDER_DISCOVERY_OPTIONS}
                      variant="field"
                      className="profile-provider-discovery-format"
                      onValueChange={(value) => setProviderDiscovery(providerId, value)}
                    />
                  </div>
                ))}
              </div>
            )}
          </section>
        </Tabs.Panel>

        <Tabs.Panel value="skills" className="profile-tab-panel">
          <section>
            <div className="section-head">
              <h3>Skills de la biblioteca</h3>
              <span className="muted">{draft.skills.length}</span>
            </div>
            <AssetChecks
              items={library.skills}
              selected={draft.skills}
              onToggle={(id) => toggle("skills", id)}
            />
          </section>
          <SkillCatalogPicker
            selected={draft.skills}
            onChange={(skills) => setDraft((prev) => ({ ...prev, skills }))}
            onInstalled={async () => {
              await onLibraryChanged?.();
            }}
          />
        </Tabs.Panel>

        <Tabs.Panel value="plugins" className="profile-tab-panel">
          <section>
            <div className="section-head">
              <h3>Plugins de la biblioteca</h3>
              <span className="muted">{draft.plugins.length}</span>
            </div>
            <AssetChecks
              items={library.plugins}
              selected={draft.plugins}
              onToggle={(id) => toggle("plugins", id)}
            />
          </section>
          <PluginCatalogPicker
            selected={draft.pluginPackages ?? []}
            onChange={(pluginPackages) => setDraft((prev) => ({ ...prev, pluginPackages }))}
          />
        </Tabs.Panel>

        <Tabs.Panel value="mcps" className="profile-tab-panel">
          <section>
            <div className="section-head">
              <h3>MCPs de la biblioteca</h3>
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
              {library.mcps.length === 0 && (
                <p className="muted small-text">Nada en la biblioteca global.</p>
              )}
            </div>
            <p className="muted small-text">
              Por defecto sus tools se usan desde <code>execute</code>; «directo» las lista en cada
              request.
            </p>
          </section>
          <McpCatalogPicker
            selected={draft.mcps}
            onChange={(mcps) =>
              setDraft((prev) => ({
                ...prev,
                mcps,
                directMcps: (prev.directMcps ?? []).filter((item) => mcps.includes(item)),
              }))
            }
            onInstalled={async () => {
              await onLibraryChanged?.();
            }}
          />
        </Tabs.Panel>

        <Tabs.Panel value="agents" className="profile-tab-panel">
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
          </section>
        </Tabs.Panel>
      </Tabs.Root>

      {(!profileMdLoaded || !filesLoaded) && (
        <p className="muted small-text">Cargando AGENTS.md…</p>
      )}
      {error && (
        <p className="inline-error" role="alert">
          {error}
        </p>
      )}
    </Modal>
  );
}
