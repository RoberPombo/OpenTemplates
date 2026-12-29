/** Pestaña Modelos: selector, modelo por defecto y descubrimiento de proveedores. */
import { useMemo, type Dispatch, type SetStateAction } from "react";
import { parseModelRef } from "../../../../domain/chat/selection";
import { STEP_TYPES, type StepType } from "../../../../domain/features/model";
import { PROVIDER_DISCOVERY_OPTIONS } from "../../../../domain/profiles/providerDiscovery";
import type { ProfileModelsState } from "../../../hooks/useProfileModels";
import type { ProfileManifest } from "../../../../types";
import { ModelInfoCard } from "../../ModelInfoCard";
import { AsyncMultiSearchableSelect, Select } from "../../ui";
import type { SelectEntry, SelectOption } from "../../ui";

function splitModel(model: string): { provider: string; id: string } {
  const ref = parseModelRef(model);
  return ref ? { provider: ref.providerID, id: ref.id } : { provider: "otros", id: model };
}

function modelLabel(model: string): string {
  const { provider, id } = splitModel(model);
  return model.includes("/") ? `${id} (${provider})` : model;
}

const STEP_POLICY_LABELS: Record<StepType, string> = {
  coordinate: "Coordinación",
  recon: "Investigación",
  plan: "Plan",
  implement: "Implementación",
  verify: "Verificación",
  integrate: "Integración",
};

export function ProfileModelsTab({
  draft,
  setDraft,
  models,
  subscriptionFilter,
  setSubscriptionFilter,
  onRemoveModel,
  onProviderDiscoveryChange,
}: {
  draft: ProfileManifest;
  setDraft: Dispatch<SetStateAction<ProfileManifest>>;
  models: ProfileModelsState;
  subscriptionFilter: string;
  setSubscriptionFilter: (value: string) => void;
  onRemoveModel: (model: string) => void;
  onProviderDiscoveryChange: (providerId: string, rawFormat: string) => void;
}) {
  const { catalogModels, catalogIndex, catalogStatus, providerIds, providerStatus } = models;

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

  function policyModelOptions(
    current: string | undefined,
    emptyLabel = "Sin regla",
  ): SelectEntry[] {
    const keys = [
      ...new Set([...draft.models.map((model) => model.trim()), current?.trim() ?? ""]),
    ].filter(Boolean);
    return [
      { value: "", label: emptyLabel },
      ...keys.map((model) => {
        const details = catalogIndex.get(model);
        return {
          value: model,
          label: modelLabel(model),
          tooltip: details ? <ModelInfoCard details={details} /> : undefined,
        };
      }),
    ];
  }

  function setStepPolicy(type: StepType, model: string) {
    setDraft((prev) => {
      const policy = prev.modelPolicy ?? {};
      const steps = { ...(policy.steps ?? {}) };
      if (model) steps[type] = model;
      else delete steps[type];
      return { ...prev, modelPolicy: { ...policy, steps } };
    });
  }

  function setAgentPolicy(agentId: string, model: string) {
    setDraft((prev) => {
      const policy = prev.modelPolicy ?? {};
      const agents = { ...(policy.agents ?? {}) };
      if (model) agents[agentId] = model;
      else delete agents[agentId];
      return { ...prev, modelPolicy: { ...policy, agents } };
    });
  }

  function setEscalation(model: string) {
    setDraft((prev) => {
      const policy = prev.modelPolicy ?? {};
      return { ...prev, modelPolicy: { ...policy, escalation: model || null } };
    });
  }

  return (
    <>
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
            onValueChange={(nextModels) => {
              setDraft((prev) => ({
                ...prev,
                models: nextModels,
                model: prev.model && nextModels.includes(prev.model) ? prev.model : null,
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
                  onClick={() => onRemoveModel(model)}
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

      <section className="profile-model-policy">
        <div className="section-head">
          <h3>Política de modelos</h3>
          <span className="muted">por fase y agente</span>
        </div>
        <p className="muted small-text">
          Al lanzar un paso manda la fase sobre el agente y el modelo por defecto; al cambiar de
          agente en el chat se aplica su modelo si está en el catálogo. No cambia la config del
          contexto ni su huella.
        </p>
        <div className="profile-model-policy-list">
          {STEP_TYPES.map((type) => {
            const label = STEP_POLICY_LABELS[type];
            const current = draft.modelPolicy?.steps?.[type];
            return (
              <div key={type} className="profile-model-policy-row">
                <span className="profile-model-policy-name">{label}</span>
                <Select
                  aria-label={`Modelo para ${label}`}
                  value={current ?? ""}
                  placeholder="Sin regla"
                  options={policyModelOptions(current)}
                  variant="field"
                  onValueChange={(value) => setStepPolicy(type, value)}
                />
              </div>
            );
          })}
          {draft.agents.length === 0 ? (
            <p className="muted small-text">
              Añade agentes en la pestaña Agentes para asignarles un modelo.
            </p>
          ) : (
            draft.agents.map((agentId) => {
              const current = draft.modelPolicy?.agents?.[agentId];
              return (
                <div key={`agent-${agentId}`} className="profile-model-policy-row">
                  <span className="profile-model-policy-name">Agente {agentId}</span>
                  <Select
                    aria-label={`Modelo para agente ${agentId}`}
                    value={current ?? ""}
                    placeholder="Sin regla"
                    options={policyModelOptions(current)}
                    variant="field"
                    onValueChange={(value) => setAgentPolicy(agentId, value)}
                  />
                </div>
              );
            })
          )}
          <div className="profile-model-policy-row">
            <span className="profile-model-policy-name">Escalada</span>
            <Select
              aria-label="Modelo de escalada"
              value={draft.modelPolicy?.escalation ?? ""}
              placeholder="Sin escalada"
              options={policyModelOptions(
                draft.modelPolicy?.escalation ?? undefined,
                "Sin escalada",
              )}
              variant="field"
              onValueChange={setEscalation}
            />
          </div>
        </div>
      </section>

      <section className="profile-provider-discovery">
        <div className="section-head">
          <h3>Descubrimiento de modelos</h3>
          <span className="muted">{Object.keys(draft.providerDiscovery ?? {}).length} activos</span>
        </div>
        <p className="muted small-text">
          Lista los modelos de un proveedor propio declarado en <code>providers</code> de la
          configuración global de opencode sin escribirlos a mano. Cambiarlo modifica la config del
          contexto: los workspaces existentes deben actualizar su base para estrenarlo.
        </p>
        {providerStatus === "loading" && discoveryProviders.length === 0 ? (
          <p className="muted small-text">Cargando proveedores…</p>
        ) : providerStatus === "error" && discoveryProviders.length === 0 ? (
          <p className="muted small-text">No se pudo leer la configuración global de opencode.</p>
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
                  onValueChange={(value) => onProviderDiscoveryChange(providerId, value)}
                />
              </div>
            ))}
          </div>
        )}
      </section>
    </>
  );
}
