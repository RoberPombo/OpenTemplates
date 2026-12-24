/** Pestaña Modelos: selector, modelo por defecto y descubrimiento de proveedores. */
import { useMemo, type Dispatch, type SetStateAction } from "react";
import { parseModelRef } from "../../../../domain/chat/selection";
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
