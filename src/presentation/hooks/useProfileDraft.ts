/**
 * Borrador del perfil editado: derivados de identidad y Code Mode, toggles de
 * selección/filtros por agente y guardado/borrado a través del CompositionRoot.
 */
import { useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import { errorText } from "../../domain/shared";
import { slugify } from "../../domain/shared/paths";
import { codeModeEnabled, withCodeMode } from "../../domain/profiles/codeMode";
import {
  cleanProviderDiscovery,
  isProviderDiscoveryFormat,
  withProviderDiscovery,
} from "../../domain/profiles/providerDiscovery";
import { normalizeModelPolicy } from "../../domain/models/policy";
import type { ProfileManifest, ProviderDiscoveryFormat } from "../../types";
import type { ProfileAgentsMdState } from "./useProfileAgentsMd";

export type ProfileField = "agents" | "skills" | "mcps" | "commands" | "plugins";

type Options = {
  composition: CompositionRoot;
  profile: ProfileManifest | null;
  profiles: ProfileManifest[];
  agents: ProfileAgentsMdState;
  onSaved: (profile: ProfileManifest) => void;
  onDeleted?: (id: string) => void;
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

export function useProfileDraft({
  composition,
  profile,
  profiles,
  agents,
  onSaved,
  onDeleted,
}: Options) {
  const [draft, setDraft] = useState<ProfileManifest>(() =>
    profile ? { ...profile } : emptyProfile(),
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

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
    if (!agents.profileMdLoaded) {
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
      const normalizedPolicy = normalizeModelPolicy(draft.modelPolicy);
      const allowedAgents = new Set(draft.agents);
      const modelPolicy = normalizeModelPolicy(
        normalizedPolicy
          ? {
              agents: Object.fromEntries(
                Object.entries(normalizedPolicy.agents ?? {}).filter(([agent]) =>
                  allowedAgents.has(agent),
                ),
              ),
              steps: normalizedPolicy.steps,
              escalation: normalizedPolicy.escalation ?? null,
            }
          : undefined,
      );
      const payload: ProfileManifest = {
        ...draft,
        id: derivedId,
        name,
        models,
        model,
        agentFilters,
        directMcps,
        pluginPackages,
        providerDiscovery: cleanProviderDiscovery(draft.providerDiscovery),
      };
      delete payload.modelPolicy;
      if (modelPolicy) payload.modelPolicy = modelPolicy;
      const saved = await composition.profiles.save(payload);
      await agents.persist(saved.id);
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

  return {
    draft,
    setDraft,
    derivedId,
    codeMode,
    busy,
    error,
    toggle,
    toggleMcp,
    toggleDirectMcp,
    toggleCodeMode,
    setAgentFilter,
    resetAgentFilter,
    removeModel,
    setProviderDiscovery,
    save,
    remove,
  };
}

export type ProfileDraftState = ReturnType<typeof useProfileDraft>;
