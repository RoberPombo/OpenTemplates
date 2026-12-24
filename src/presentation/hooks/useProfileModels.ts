/**
 * Catálogo de modelos y proveedores propios para el editor de perfiles.
 * Mantiene estados de carga separados para que la UI muestre el placeholder
 * adecuado sin bloquear los selectores.
 */
import { useEffect, useMemo, useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ModelDetails } from "../../domain/models/details";

export function useProfileModels(composition: CompositionRoot) {
  const [catalogModels, setCatalogModels] = useState<ModelDetails[]>([]);
  const [catalogStatus, setCatalogStatus] = useState<"loading" | "ready" | "error">("loading");
  const [providerIds, setProviderIds] = useState<string[]>([]);
  const [providerStatus, setProviderStatus] = useState<"loading" | "ready" | "error">("loading");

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

  return { catalogModels, catalogStatus, providerIds, providerStatus, catalogIndex };
}

export type ProfileModelsState = ReturnType<typeof useProfileModels>;
