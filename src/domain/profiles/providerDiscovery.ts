/**
 * Descubrimiento de modelos de proveedores propios.
 *
 * opencode 2.6 acepta `providers.<id>.discovery.format` (`openai`, `openrouter`
 * o `litellm`). El perfil guarda solo el formato por proveedor; Rust lo inyecta
 * sobre el proveedor que ya venga en la config global.
 */
import type { ProviderDiscoveryFormat } from "../../types";

export const PROVIDER_DISCOVERY_FORMATS = [
  "openai",
  "openrouter",
  "litellm",
] as const satisfies readonly ProviderDiscoveryFormat[];

export const PROVIDER_DISCOVERY_OPTIONS: readonly { value: string; label: string }[] = [
  { value: "", label: "Sin descubrimiento" },
  { value: "openai", label: "OpenAI" },
  { value: "openrouter", label: "OpenRouter" },
  { value: "litellm", label: "LiteLLM" },
];

export function isProviderDiscoveryFormat(value: string): value is ProviderDiscoveryFormat {
  return (PROVIDER_DISCOVERY_FORMATS as readonly string[]).includes(value);
}

/** Añade, cambia o quita el formato de un proveedor sin mutar el mapa original. */
export function withProviderDiscovery(
  current: Record<string, ProviderDiscoveryFormat> | undefined,
  providerId: string,
  format: ProviderDiscoveryFormat | "",
): Record<string, ProviderDiscoveryFormat> {
  const next = { ...(current ?? {}) };
  const id = providerId.trim();
  if (!id) return next;
  if (format) next[id] = format;
  else delete next[id];
  return next;
}

/** Normaliza el mapa antes de guardar: ids recortados, sin vacíos ni formatos inválidos. */
export function cleanProviderDiscovery(
  entries: Record<string, ProviderDiscoveryFormat> | undefined,
): Record<string, ProviderDiscoveryFormat> {
  const next: Record<string, ProviderDiscoveryFormat> = {};
  for (const [rawId, format] of Object.entries(entries ?? {})) {
    const id = rawId.trim();
    if (id && isProviderDiscoveryFormat(format)) next[id] = format;
  }
  return next;
}
