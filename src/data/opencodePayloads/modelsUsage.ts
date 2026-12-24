/**
 * Estrechado de modelos, agentes y consumo del workspace (`model.list`,
 * `agent.list`, `usage.*`, `session.stats`).
 */
import type { CatalogAgent, CatalogModel } from "../../domain/chat/selection";
import type { ModelCost, ModelDetails } from "../../domain/models/details";
import type {
  UsageBudget,
  UsageLimits,
  UsageMeter,
  UsageModelBreakdown,
  UsageModelRef,
  UsageTokens,
  WorkspaceStats,
} from "../../domain/chat/usage";
import { count, list, record, text, texts } from "./shared";

function toModelCost(value: unknown): ModelCost | undefined {
  const costs = list(value).flatMap((item) => {
    const entry = record(item);
    return entry ? [entry] : [];
  });
  const base = costs.find((entry) => !record(entry.tier)) ?? costs[0];
  if (!base) return undefined;
  const cache = record(base.cache);
  const input = count(base.input);
  const output = count(base.output);
  const cacheRead = count(cache?.read);
  const cacheWrite = count(cache?.write);
  if (
    input === undefined &&
    output === undefined &&
    cacheRead === undefined &&
    cacheWrite === undefined
  ) {
    return undefined;
  }
  return { input, output, cacheRead, cacheWrite };
}

/** Ficha del modelo con lo que expone el servidor (coste, límites, modalidades). */
function toModelDetails(
  model: Record<string, unknown>,
  providerID: string,
  id: string,
): ModelDetails {
  const capabilities = record(model.capabilities);
  const limit = record(model.limit);
  const released = count(record(model.time)?.released);
  const context = count(limit?.context);
  const inputLimit = count(limit?.input);
  const outputLimit = count(limit?.output);
  return {
    key: `${providerID}/${id}`,
    providerID,
    id,
    name: text(model.name) ?? id,
    family: text(model.family),
    status: text(model.status),
    tools: typeof capabilities?.tools === "boolean" ? capabilities.tools : undefined,
    temperature:
      typeof capabilities?.temperature === "boolean" ? capabilities.temperature : undefined,
    inputModalities: texts(capabilities?.input),
    outputModalities: texts(capabilities?.output),
    cost: toModelCost(model.cost),
    limit:
      context !== undefined || inputLimit !== undefined || outputLimit !== undefined
        ? { context, input: inputLimit, output: outputLimit }
        : undefined,
    releaseDate: released ? new Date(released).toISOString().slice(0, 10) : undefined,
  };
}

/** Modelos del catálogo del workspace (incluye límite de contexto para el inspector). */
export function toCatalogModels(payload: unknown): CatalogModel[] {
  return list(payload).flatMap((item) => {
    const model = record(item);
    if (!model) return [];
    const providerID = text(model.providerID);
    const id = text(model.id);
    if (!providerID || !id) return [];
    const limit = record(model.limit);
    return [
      {
        providerID,
        id,
        modelID: text(model.modelID),
        name: text(model.name) ?? id,
        enabled: typeof model.enabled === "boolean" ? model.enabled : undefined,
        type: text(model.type),
        variants: list(model.variants).flatMap((variant) => {
          const variantId = text(record(variant)?.id);
          return variantId ? [{ id: variantId }] : [];
        }),
        limit: limit ? { context: count(limit.context) } : null,
        details: toModelDetails(model, providerID, id),
      },
    ];
  });
}

/** Agentes del workspace, con los campos que filtra la selección. */
export function toCatalogAgents(payload: unknown): CatalogAgent[] {
  return list(payload).flatMap((item) => {
    const agent = record(item);
    if (!agent) return [];
    const id = text(agent.id);
    const name = text(agent.name);
    if (!id || !name) return [];
    return [
      {
        id,
        name,
        hidden: typeof agent.hidden === "boolean" ? agent.hidden : undefined,
        mode: text(agent.mode),
      },
    ];
  });
}

function toMeter(value: unknown): UsageMeter | null {
  const meter = record(value);
  if (!meter) return null;
  const percent = count(meter.percent);
  const resetsAt = count(meter.resetsAt);
  if (percent === undefined || resetsAt === undefined) return null;
  return { percent, resetsAt };
}

function toBudget(value: unknown): UsageBudget | null {
  const budget = record(value);
  if (!budget) return null;
  const id = text(budget.id);
  const limit = count(budget.limit);
  const spent = count(budget.spent);
  const resetsAt = count(budget.resetsAt);
  if (!id || limit === undefined || spent === undefined || resetsAt === undefined) return null;
  return { id, limit, spent, resetsAt };
}

/** Límites de uso del proveedor; `null` si el servidor no devuelve nada. */
export function toUsageLimits(payload: unknown): UsageLimits | null {
  const limits = record(payload);
  if (!limits) return null;
  const go = record(limits.go);
  return {
    go: go
      ? {
          rolling: toMeter(go.rolling),
          weekly: toMeter(go.weekly),
          monthly: toMeter(go.monthly),
        }
      : null,
    budgets: list(limits.budgets).flatMap((item) => {
      const budget = toBudget(item);
      return budget ? [budget] : [];
    }),
  };
}

function toUsageTokens(value: unknown): UsageTokens {
  const tokens = record(value);
  const cache = record(tokens?.cache);
  return {
    input: count(tokens?.input) ?? 0,
    output: count(tokens?.output) ?? 0,
    reasoning: count(tokens?.reasoning) ?? 0,
    cache: {
      read: count(cache?.read) ?? 0,
      write: count(cache?.write) ?? 0,
    },
  };
}

function toUsageModelRef(value: unknown): UsageModelRef | null {
  const model = record(value);
  const providerID = text(model?.providerID);
  const id = text(model?.id);
  if (!providerID || !id) return null;
  const variant = text(model?.variant);
  return variant ? { providerID, id, variant } : { providerID, id };
}

function toModelBreakdown(value: unknown): UsageModelBreakdown | null {
  const usage = record(value);
  const model = toUsageModelRef(usage?.model);
  const cost = count(usage?.cost);
  if (!model || cost === undefined) return null;
  return {
    model,
    steps: count(usage?.steps) ?? 0,
    tokens: toUsageTokens(usage?.tokens),
    cost,
  };
}

/**
 * Consumo acumulado del workspace (`session.stats`). `null` solo cuando el
 * payload no es un objeto o no trae un rango válido; los contadores ausentes se
 * normalizan a cero y las entradas de actividad/modelo inválidas se descartan.
 */
export function toWorkspaceStats(payload: unknown): WorkspaceStats | null {
  const stats = record(payload);
  if (!stats) return null;
  const range = record(stats.range);
  const from = count(range?.from);
  const to = count(range?.to);
  if (from === undefined || to === undefined) return null;
  return {
    range: { from, to },
    sessions: count(stats.sessions) ?? 0,
    subagents: count(stats.subagents) ?? 0,
    prompts: count(stats.prompts) ?? 0,
    steps: count(stats.steps) ?? 0,
    tokens: toUsageTokens(stats.tokens),
    cost: count(stats.cost) ?? 0,
    activeDays: count(stats.activeDays) ?? 0,
    streak: count(stats.streak) ?? 0,
    activity: list(stats.activity).flatMap((item) => {
      const day = record(item);
      const date = text(day?.date);
      const steps = count(day?.steps);
      return date && steps !== undefined ? [{ date, steps }] : [];
    }),
    models: list(stats.models).flatMap((item) => {
      const usage = toModelBreakdown(item);
      return usage ? [usage] : [];
    }),
  };
}
