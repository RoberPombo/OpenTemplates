/**
 * Estrechado de payloads del servidor opencode en la frontera.
 *
 * El puerto deja los datos en `unknown` a propósito; estas funciones son el
 * único lugar que conoce la forma del servidor y la convierten a los tipos
 * estructurales del dominio. Ante un payload inválido devuelven una entrada
 * vacía en vez de romper la UI.
 */
import type { ChatCommand, ChatSkill } from "../domain/chat/commands";
import type { AgentForm, FormField, FormOption, FormWhen } from "../domain/chat/forms";
import {
  GOAL_DECISION_NAME,
  GOAL_VERDICTS,
  type GoalDecisionResult,
  type GoalVerdict,
} from "../domain/chat/goals";
import { isInboxDelivery, type QueuedMessage } from "../domain/chat/inbox";
import type { RawPart, RawSessionMessage } from "../domain/chat/messages";
import {
  isSessionAssetType,
  emptyAssetCounts,
  type SessionAsset,
  type SessionAssetCounts,
  type SessionAssetPage,
  type SessionAssetSource,
} from "../domain/chat/media";
import type { PermissionRequest, PermissionSource } from "../domain/chat/permissions";
import type { RevertInfo } from "../domain/chat/revert";
import type { CatalogAgent, CatalogModel } from "../domain/chat/selection";
import type { McpServerStatus, McpState } from "../domain/chat/mcp";
import { sessionLogLevel, type SessionLogLine, type SessionLogLevel } from "../domain/chat/logs";
import type { ModelCost, ModelDetails } from "../domain/models/details";
import type { RawSessionSummary } from "../domain/chat/sessions";
import type { SessionTransfer } from "../domain/chat/transfer";
import type {
  UsageBudget,
  UsageLimits,
  UsageMeter,
  UsageModelBreakdown,
  UsageModelRef,
  UsageTokens,
  WorkspaceStats,
} from "../domain/chat/usage";
import type {
  FileChange,
  FileChangeStatus,
  FileChangeSummary,
  FileContent,
  FileEntryType,
  FileTreeEntry,
} from "../domain/workspace/changes";
import { decodeFileContent } from "../domain/workspace/changes";
import type { TerminalInfo } from "../domain/terminal/terminals";
import type { ChatServerEvent } from "../domain/repositories/ChatGateway";

// El uso de contexto se normaliza en dominio, sin depender del SDK; se
// reexporta aquí para que el adaptador consuma todo el estrechado por el
// mismo módulo de frontera.
export { toSessionContextRaw, toSessionContextUsage } from "../domain/chat/context";

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function text(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function count(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

function texts(value: unknown): string[] {
  return list(value).flatMap((item) => (typeof item === "string" ? [item] : []));
}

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

function toRawPart(part: unknown): RawPart[] {
  const value = record(part);
  if (!value) return [];
  const state = record(value.state);
  return [
    {
      type: text(value.type),
      id: text(value.id),
      name: text(value.name),
      text: text(value.text),
      state: state
        ? { status: text(state.status), input: record(state.input) ?? undefined }
        : undefined,
    },
  ];
}

/** Mensajes de una sesión con la forma que consumen chat e inspector. */
export function toSessionMessages(payload: unknown): RawSessionMessage[] {
  return list(payload).flatMap((item) => {
    const message = record(item);
    if (!message) return [];
    const id = text(message.id);
    if (!id) return [];
    const time = record(message.time);
    const model = record(message.model);
    const providerID = text(model?.providerID);
    const modelID = text(model?.id);
    const tokens = record(message.tokens);
    const cache = record(tokens?.cache);
    const input = count(tokens?.input);
    const output = count(tokens?.output);
    const cacheRead = count(cache?.read);
    const cacheWrite = count(cache?.write);
    return [
      {
        type: text(message.type),
        id,
        text: text(message.text),
        content: list(message.content).flatMap(toRawPart),
        model: providerID && modelID ? { providerID, id: modelID } : undefined,
        agent: message.agent,
        time: time ? { created: count(time.created), completed: count(time.completed) } : undefined,
        cost: count(message.cost),
        tokens:
          input !== undefined &&
          output !== undefined &&
          cacheRead !== undefined &&
          cacheWrite !== undefined
            ? { input, output, cache: { read: cacheRead, write: cacheWrite } }
            : undefined,
      },
    ];
  });
}

const ASSET_SOURCES: ReadonlySet<string> = new Set([
  "user",
  "tool",
  "generated",
  "reply",
  "written",
]);

function toAssetSource(value: unknown): SessionAssetSource | undefined {
  return typeof value === "string" && ASSET_SOURCES.has(value)
    ? (value as SessionAssetSource)
    : undefined;
}

function toAssetCounts(payload: unknown): SessionAssetCounts | null {
  const root = record(payload);
  if (!root) return null;
  const counts = emptyAssetCounts();
  counts.image = count(root.image) ?? 0;
  counts.video = count(root.video) ?? 0;
  counts.audio = count(root.audio) ?? 0;
  counts.document = count(root.document) ?? 0;
  return counts;
}

/** Una entrada de `SessionAssetInfo`; descarta lo que no tiene id, sesión o tipo. */
export function toSessionAsset(payload: unknown): SessionAsset | null {
  const asset = record(payload);
  if (!asset) return null;
  const id = text(asset.id);
  const sessionID = text(asset.sessionID);
  const type = asset.type;
  if (!id || !sessionID || !isSessionAssetType(type)) return null;
  const time = record(asset.time);
  const size = record(asset.size);
  return {
    id,
    sessionID,
    messageID: text(asset.messageID) ?? "",
    source: toAssetSource(asset.source) ?? "tool",
    type,
    mime: text(asset.mime) ?? "application/octet-stream",
    name: text(asset.name) ?? null,
    key: text(asset.key) ?? id,
    blobID: text(asset.blobID) ?? null,
    path: text(asset.path) ?? null,
    bytes: count(asset.bytes) ?? null,
    width: count(size?.width) ?? null,
    height: count(size?.height) ?? null,
    durationMs: count(asset.durationMs) ?? null,
    text: text(asset.text) ?? null,
    created: count(time?.created) ?? 0,
    updated: count(time?.updated) ?? null,
  };
}

/**
 * Respuesta de `experimental.session.asset`: `{data, cursor: {next}, counts}`.
 * Un payload inválido devuelve una página vacía sin romper la UI.
 */
export function toSessionAssetList(payload: unknown): SessionAssetPage {
  const root = record(payload);
  const data = list(root?.data ?? payload).flatMap((item) => {
    const asset = toSessionAsset(item);
    return asset ? [asset] : [];
  });
  const cursor = record(root?.cursor);
  const next = text(cursor?.next)?.trim();
  return {
    data,
    nextCursor: next || null,
    counts: toAssetCounts(root?.counts),
  };
}

/** Sesiones del workspace: solo los campos que pinta el panel de historial. */
export function toRawSessionSummaries(payload: unknown): RawSessionSummary[] {
  return list(payload).flatMap((item) => {
    const session = record(item);
    if (!session) return [];
    const id = text(session.id);
    if (!id) return [];
    const time = record(session.time);
    const tokens = record(session.tokens);
    const input = count(tokens?.input);
    const output = count(tokens?.output);
    const archived = session.archived === true || count(time?.archived) !== undefined;
    return [
      {
        id,
        title: text(session.title),
        cost: count(session.cost),
        tokens: input !== undefined || output !== undefined ? { input, output } : undefined,
        time: time
          ? {
              created: count(time.created),
              updated: count(time.updated),
              archived: count(time.archived),
            }
          : undefined,
        archived,
        metadata: record(session.metadata) ?? undefined,
      },
    ];
  });
}

function toChangeStatus(value: unknown): FileChangeStatus | undefined {
  return value === "added" || value === "deleted" || value === "modified" ? value : undefined;
}

/**
 * Transferencia de sesión (`session.export`): `{info, messages}` con el
 * identificador garantizado. Los mensajes sin id o tipo se descartan aquí; el
 * export del servidor siempre los trae.
 */
export function toSessionTransfer(payload: unknown): SessionTransfer {
  const root = record(payload);
  const info = record(root?.info);
  const location = record(info?.location);
  return {
    info: {
      ...(info ?? {}),
      id: text(info?.id) ?? "",
      title: text(info?.title),
      location: location ? { directory: text(location.directory) } : undefined,
    },
    messages: list(root?.messages).flatMap((item) => {
      const message = record(item);
      const id = text(message?.id);
      const type = text(message?.type);
      return message && id && type ? [{ ...message, id, type }] : [];
    }),
  };
}

/**
 * Ficheros de `session.diff`/`vcs.diff` con su parche. La forma es la misma en
 * ambos endpoints (`FileDiff.Info`): el parche puede venir vacío si el servidor
 * solo lista el estado.
 */
export function toFileChanges(payload: unknown): FileChange[] {
  return list(payload).flatMap((item) => {
    const change = record(item);
    const file = text(change?.file);
    const status = toChangeStatus(change?.status);
    if (!change || !file || !status) return [];
    const summary: FileChangeSummary = {
      file,
      additions: count(change.additions) ?? 0,
      deletions: count(change.deletions) ?? 0,
      status,
    };
    return [
      {
        ...summary,
        patch: text(change.patch) ?? "",
        ...(change.more === true ? { more: true } : {}),
      },
    ];
  });
}

/** Ficheros de `vcs.status`: mismo estado y contadores, sin parche. */
export function toFileChangeSummaries(payload: unknown): FileChangeSummary[] {
  return toFileChanges(payload).map(({ file, additions, deletions, status }) => ({
    file,
    additions,
    deletions,
    status,
  }));
}

function toEntryType(value: unknown): FileEntryType | undefined {
  return value === "file" || value === "directory" ? value : undefined;
}

/** Hijos de una carpeta (`file.list`), con la ruta relativa que devuelve el servidor. */
export function toFileTreeEntries(payload: unknown): FileTreeEntry[] {
  return list(payload).flatMap((item) => {
    const entry = record(item);
    const path = text(entry?.path);
    const type = toEntryType(entry?.type);
    return path && type ? [{ path, type }] : [];
  });
}

/** Contenido de `file.read`: el SDK entrega bytes; aquí se decide texto o binario. */
export function toFileContent(payload: unknown): FileContent {
  return decodeFileContent(payload);
}

function toPermissionSource(value: unknown): PermissionSource | undefined {
  const source = record(value);
  const type = text(source?.type);
  const messageID = text(source?.messageID);
  const id = text(source?.id);
  if (!type || !messageID || !id) return undefined;
  return { type, messageID, id };
}

/** Una petición de permiso del servidor, o `null` si le falta lo esencial. */
export function toPermissionRequest(payload: unknown): PermissionRequest | null {
  const permission = record(payload);
  if (!permission) return null;
  const id = text(permission.id);
  const sessionID = text(permission.sessionID);
  const action = text(permission.action);
  if (!id || !sessionID || !action) return null;
  return {
    id,
    sessionID,
    action,
    resources: texts(permission.resources),
    save: texts(permission.save),
    message: text(permission.message),
    metadata: record(permission.metadata) ?? undefined,
    source: toPermissionSource(permission.source),
  };
}

/** Permisos pendientes de una sesión (`permission.list`). */
export function toPermissionRequests(payload: unknown): PermissionRequest[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const request = toPermissionRequest(item);
    return request ? [request] : [];
  });
}

/** Un elemento pendiente del inbox (`session.inbox.*`), o `null` si no es un usuario válido. */
export function toQueuedMessage(
  payload: unknown,
  override: { id?: string } = {},
): QueuedMessage | null {
  const item = record(payload);
  if (!item || text(item.type) !== "user") return null;
  const id = text(item.id) ?? override.id;
  const value = text(record(item.payload)?.text);
  const delivery = item.delivery;
  if (!id || value === undefined || !value.trim() || !isInboxDelivery(delivery)) return null;
  return { id, text: value, delivery };
}

/** Lista de pendientes de una sesión (`session.inbox.list`). */
export function toQueuedMessages(payload: unknown): QueuedMessage[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const message = toQueuedMessage(item);
    return message ? [message] : [];
  });
}

/** Datos de `session.revert.stage`: solo el corte (`messageID`) que importa a la UI. */
export function toSessionRevert(payload: unknown): RevertInfo | null {
  const root = record(payload);
  if (!root) return null;
  const revert = record(root.revert);
  const data = record(root.data);
  const messageID =
    text(root.messageID) ?? text(revert?.messageID) ?? text(data?.messageID) ?? text(data?.revert);
  if (!messageID) return null;
  return { messageID };
}

/** Datos de `permission.replied`: qué petición quedó resuelta. */
export function toPermissionReply(
  payload: unknown,
): { sessionID: string; requestID: string } | null {
  const data = record(payload);
  const sessionID = text(data?.sessionID);
  const requestID = text(data?.requestID);
  if (!sessionID || !requestID) return null;
  return { sessionID, requestID };
}

function toFormOptions(value: unknown): FormOption[] {
  return list(value).flatMap((item) => {
    const option = record(item);
    const optionValue = text(option?.value);
    const label = text(option?.label);
    if (!optionValue || !label) return [];
    return [{ value: optionValue, label, description: text(option?.description) }];
  });
}

function toFormWhen(value: unknown): FormWhen[] {
  return list(value).flatMap((item) => {
    const condition = record(item);
    const key = text(condition?.key);
    const op = text(condition?.op);
    const conditionValue = condition?.value;
    if (
      !key ||
      (op !== "eq" && op !== "neq") ||
      (typeof conditionValue !== "string" &&
        typeof conditionValue !== "number" &&
        typeof conditionValue !== "boolean")
    ) {
      return [];
    }
    return [{ key, op, value: conditionValue }];
  });
}

function toFormFormat(value: unknown): "email" | "uri" | "date" | "date-time" | undefined {
  return value === "email" || value === "uri" || value === "date" || value === "date-time"
    ? value
    : undefined;
}

function toFormField(payload: unknown): FormField | null {
  const field = record(payload);
  if (!field) return null;
  const key = text(field.key);
  const type = text(field.type);
  if (!key || !type) return null;
  const base = {
    key,
    title: text(field.title),
    description: text(field.description),
    required: typeof field.required === "boolean" ? field.required : undefined,
    hidden: typeof field.hidden === "boolean" ? field.hidden : undefined,
    when: toFormWhen(field.when),
  };
  switch (type) {
    case "string":
      return {
        ...base,
        type,
        format: toFormFormat(field.format),
        minLength: count(field.minLength),
        maxLength: count(field.maxLength),
        pattern: text(field.pattern),
        placeholder: text(field.placeholder),
        options: toFormOptions(field.options),
        default: text(field.default),
        custom: typeof field.custom === "boolean" ? field.custom : undefined,
      };
    case "number":
    case "integer":
      return {
        ...base,
        type,
        minimum: count(field.minimum),
        maximum: count(field.maximum),
        default: count(field.default),
      };
    case "boolean":
      return {
        ...base,
        type,
        default: typeof field.default === "boolean" ? field.default : undefined,
      };
    case "multiselect":
      return {
        ...base,
        type,
        options: toFormOptions(field.options),
        minItems: count(field.minItems),
        maxItems: count(field.maxItems),
        default: texts(field.default),
        custom: typeof field.custom === "boolean" ? field.custom : undefined,
      };
    case "external": {
      const url = text(field.url);
      return url ? { ...base, type, url } : null;
    }
    default:
      return null;
  }
}

/** Un formulario (pregunta del agente), o `null` si le falta lo esencial. */
export function toAgentForm(payload: unknown): AgentForm | null {
  const form = record(payload);
  if (!form) return null;
  const id = text(form.id);
  const sessionID = text(form.sessionID);
  if (!id || !sessionID) return null;
  return {
    id,
    sessionID,
    title: text(form.title) ?? "Pregunta del agente",
    metadata: record(form.metadata) ?? undefined,
    fields: list(form.fields).flatMap((item) => {
      const field = toFormField(item);
      return field ? [field] : [];
    }),
  };
}

/** Formularios pendientes de una sesión (`session.form.list`). */
export function toAgentForms(payload: unknown): AgentForm[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const form = toAgentForm(item);
    return form ? [form] : [];
  });
}

/** Datos de `form.replied`/`form.cancelled`: qué formulario quedó resuelto. */
export function toFormSettled(payload: unknown): { sessionID: string; formID: string } | null {
  const data = record(payload);
  const sessionID = text(data?.sessionID);
  const formID = text(data?.id);
  if (!sessionID || !formID) return null;
  return { sessionID, formID };
}

/**
 * Comandos de `command.list`. Descarta entradas sin nombre y conserva la
 * descripción solo cuando el servidor la trae.
 */
export function toChatCommands(value: unknown): ChatCommand[] {
  const seen = new Set<string>();
  return list(value).flatMap((item) => {
    const entry = record(item);
    const name = text(entry?.name)?.trim();
    if (!name || seen.has(name)) return [];
    seen.add(name);
    const description = text(entry?.description)?.trim();
    return [description ? { name, description } : { name }];
  });
}

/**
 * Skills de `skill.list`. El catálogo descubre más skills de las que el
 * workspace permite; el filtro por selección se hace en dominio. Se deduplica
 * por id porque opencode puede listar la misma skill desde varias raíces.
 */
export function toChatSkills(value: unknown): ChatSkill[] {
  const seen = new Set<string>();
  return list(value).flatMap((item) => {
    const entry = record(item);
    const id = text(entry?.id)?.trim();
    if (!id || seen.has(id)) return [];
    seen.add(id);
    const name = text(entry?.name)?.trim() || id;
    const description = text(entry?.description)?.trim();
    return [description ? { id, name, description } : { id, name }];
  });
}

/**
 * PTY de `pty.create`/`pty.get`. El SDK envuelve la respuesta en
 * `{location,data}`; se acepta también el objeto suelto.
 */
export function toTerminalInfo(payload: unknown): TerminalInfo | null {
  const wrapper = record(payload);
  const info = record(wrapper && "data" in wrapper ? wrapper.data : payload);
  if (!info) return null;
  const id = text(info.id);
  if (!id) return null;
  const status = info.status === "exited" ? "exited" : "running";
  return {
    id,
    title: text(info.title) ?? "Terminal",
    status,
    cwd: text(info.cwd) ?? "",
    pid: count(info.pid) ?? 0,
    exitCode: count(info.exitCode),
  };
}

/** Lista de PTYs de `pty.list`, incluidos los terminados sin borrar. */
export function toTerminalInfos(payload: unknown): TerminalInfo[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const info = toTerminalInfo(item);
    return info ? [info] : [];
  });
}

/** Ticket efímero de `pty.connect.token`; el servidor lo gasta al conectar. */
export function toTerminalTicket(payload: unknown): { ticket: string; expiresIn: number } | null {
  const wrapper = record(payload);
  const data = record(wrapper && "data" in wrapper ? wrapper.data : payload);
  const ticket = text(data?.ticket);
  if (!ticket) return null;
  return { ticket, expiresIn: count(data?.expires_in) ?? 0 };
}

function toMcpState(value: unknown): McpState {
  switch (value) {
    case "connected":
    case "pending":
    case "disabled":
    case "failed":
    case "unknown":
      return value;
    case "needs_auth":
    case "needsAuth":
      return "needs_auth";
    default:
      return "unknown";
  }
}

/**
 * Servidores de `mcp.list`. El estado llega como unión etiquetada
 * (`{status, error?}`); se aplana a un tipo estable para la UI.
 */
export function toMcpServerStatuses(payload: unknown): McpServerStatus[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const server = record(item);
    const name = text(server?.name);
    if (!name) return [];
    const status = server?.status;
    const detail = record(status);
    const state = toMcpState(typeof status === "string" ? status : detail?.status);
    return [
      {
        name,
        state,
        error: text(detail?.error) ?? undefined,
        title: text(server?.title),
      },
    ];
  });
}

/**
 * Estrecha los eventos que la presentación consume tipados. El resto se deja
 * intacto: el reducer de streaming sigue leyendo `data` como `unknown`.
 */
export function toServerEvent(event: { type: string; data?: unknown }): ChatServerEvent {
  switch (event.type) {
    case "permission.asked": {
      const permission = toPermissionRequest(event.data);
      return permission ? { ...event, permission } : event;
    }
    case "permission.replied": {
      const permissionReply = toPermissionReply(event.data);
      return permissionReply ? { ...event, permissionReply } : event;
    }
    case "form.created": {
      const form = toAgentForm(record(event.data)?.form ?? event.data);
      return form ? { ...event, form } : event;
    }
    case "form.replied":
    case "form.cancelled": {
      const formSettled = toFormSettled(event.data);
      return formSettled ? { ...event, formSettled } : event;
    }
    case "mcp.status.changed": {
      const server = text(record(event.data)?.server);
      return server ? { ...event, mcp: { server } } : event;
    }
    case "session.asset.added":
    case "session.asset.updated": {
      const asset = toSessionAsset(record(event.data)?.asset);
      if (!asset) return event;
      return {
        ...event,
        sessionAsset: {
          action: event.type === "session.asset.added" ? "added" : "updated",
          asset,
        },
      };
    }
    case "session.asset.removed": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const assetID = text(data?.assetID);
      if (!sessionID || !assetID) return event;
      return { ...event, sessionAssetRemoved: { sessionID, assetID } };
    }
    case "session.inbox.enqueued": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const inboxID = text(data?.inboxID);
      const item = toQueuedMessage(data?.item, { id: inboxID });
      if (!sessionID || !inboxID || !item) return event;
      return { ...event, inboxEnqueued: { sessionID, item } };
    }
    case "session.inbox.delivered":
    case "session.inbox.cancelled": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const inboxID = text(data?.inboxID);
      if (!sessionID || !inboxID) return event;
      return { ...event, inboxRemoved: { sessionID, id: inboxID } };
    }
    case "session.inbox.delivery.changed": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const inboxID = text(data?.inboxID);
      const delivery = data?.delivery;
      if (!sessionID || !inboxID || !isInboxDelivery(delivery)) return event;
      return { ...event, inboxDelivery: { sessionID, id: inboxID, delivery } };
    }
    case "session.revert.staged": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const messageID = text(record(data?.revert)?.messageID);
      if (!sessionID || !messageID) return event;
      return { ...event, revertStaged: { sessionID, messageID } };
    }
    case "session.revert.cleared": {
      const sessionID = text(record(event.data)?.sessionID);
      return sessionID ? { ...event, revertCleared: { sessionID } } : event;
    }
    case "session.revert.committed": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      if (!sessionID) return event;
      const to = text(data?.to);
      return { ...event, revertCommitted: { sessionID, ...(to ? { to } : {}) } };
    }
    default:
      return event;
  }
}

/**
 * Resultado de `generate.decisions` para el objetivo de sesión. El servidor
 * responde `{ data: { answers, cost, tokens } }`; el adaptador ya entrega el
 * `data`, así que aquí se lee la primera elección válida y se ignora el resto.
 */
function compactLogText(value: string, max = 120): string {
  const normalized = value.replace(/\s+/g, " ").trim();
  if (normalized.length <= max) return normalized;
  return `${normalized.slice(0, max - 1)}…`;
}

function structuredLogError(value: unknown): string | undefined {
  const error = record(value);
  if (!error) return text(value);
  const message = text(error.message);
  const kind = text(error.type);
  if (message && kind) return `${message} (${kind})`;
  return message ?? kind;
}

function logModelRef(value: unknown): string | undefined {
  const model = record(value);
  const providerID = text(model?.providerID);
  const id = text(model?.id);
  if (!providerID || !id) return undefined;
  return `${providerID}/${id}`;
}

function describeSessionLogEvent(
  type: string,
  data: Record<string, unknown> | null,
  error: string | undefined,
): string {
  const fail = error ? `: ${error}` : "";
  const message = text(data?.message);
  switch (type) {
    case "session.created": {
      const title = text(data?.title);
      return title ? `Sesión creada: ${compactLogText(title)}` : "Sesión creada";
    }
    case "session.renamed": {
      const title = text(data?.title);
      return title ? `Sesión renombrada: ${compactLogText(title)}` : "Sesión renombrada";
    }
    case "session.agent.selected": {
      const agent = text(data?.agent);
      return agent ? `Agente de sesión: ${agent}` : "Agente de sesión cambiado";
    }
    case "session.model.selected": {
      const model = logModelRef(data?.model);
      return model ? `Modelo de sesión: ${model}` : "Modelo de sesión cambiado";
    }
    case "session.moved":
      return "Sesión movida";
    case "session.archived":
      return "Sesión archivada";
    case "session.unarchived":
      return "Sesión desarchivada";
    case "session.viewed":
      return "Sesión vista";
    case "session.deleted":
      return "Sesión borrada";
    case "session.forked":
      return "Sesión bifurcada";
    case "session.metadata.updated":
      return "Metadatos de la sesión actualizados";
    case "session.permissions":
      return "Permisos de la sesión actualizados";
    case "session.instructions.updated":
      return "Instrucciones de la sesión actualizadas";
    case "session.execution.started":
      return "Ejecución iniciada";
    case "session.execution.succeeded":
      return "Ejecución completada";
    case "session.execution.failed":
      return `Ejecución fallida${fail}`;
    case "session.execution.interrupted":
      return "Ejecución interrumpida";
    case "session.synthetic": {
      const detail = text(data?.description) ?? text(data?.text);
      return detail ? `Mensaje sintético: ${compactLogText(detail)}` : "Mensaje sintético";
    }
    case "session.skill.activated": {
      const name = text(data?.name) ?? text(data?.id);
      return name ? `Skill activada: ${name}` : "Skill activada";
    }
    case "session.shell.started":
      return "Shell iniciada";
    case "session.shell.ended":
      return "Shell terminada";
    case "session.step.started": {
      const agent = text(data?.agent);
      return agent ? `Paso iniciado (${agent})` : "Paso iniciado";
    }
    case "session.step.first-token":
      return "Primer token del paso";
    case "session.step.streamed":
      return "Paso en streaming";
    case "session.step.ended": {
      const finish = text(data?.finish);
      return finish ? `Paso terminado (${finish})` : "Paso terminado";
    }
    case "session.step.failed":
      return `Paso fallido${fail}`;
    case "session.text.started":
      return "Texto iniciado";
    case "session.text.ended": {
      const content = text(data?.text);
      return content ? `Texto: ${compactLogText(content)}` : "Texto terminado";
    }
    case "session.reasoning.started":
      return "Razonamiento iniciado";
    case "session.reasoning.ended": {
      const content = text(data?.text);
      return content ? `Razonamiento: ${compactLogText(content)}` : "Razonamiento terminado";
    }
    case "session.tool.input.started": {
      const name = text(data?.name);
      return name ? `Herramienta preparada: ${name}` : "Herramienta preparada";
    }
    case "session.tool.input.ended":
      return "Entrada de herramienta terminada";
    case "session.tool.called":
      return "Llamada a herramienta";
    case "session.tool.durable":
      return "Estado de herramienta persistido";
    case "session.tool.success": {
      const id = text(data?.id);
      return id ? `Herramienta completada (${id})` : "Herramienta completada";
    }
    case "session.tool.failed": {
      const id = text(data?.id);
      return `Herramienta fallida${id ? ` (${id})` : ""}${fail}`;
    }
    case "session.retry.scheduled": {
      const attempt = count(data?.attempt);
      return `Reintento${attempt !== undefined ? ` ${attempt}` : ""} programado${fail}`;
    }
    case "session.compaction.started": {
      const reason = text(data?.reason);
      return reason ? `Compactación iniciada (${reason})` : "Compactación iniciada";
    }
    case "session.compaction.ended": {
      const reason = text(data?.reason);
      return reason ? `Compactación terminada (${reason})` : "Compactación terminada";
    }
    case "session.compaction.failed": {
      const reason = text(data?.reason);
      return `Compactación fallida${reason ? ` (${reason})` : ""}${fail}`;
    }
    case "session.revert.staged":
      return "Revert preparado";
    case "session.revert.cleared":
      return "Revert descartado";
    case "session.revert.committed":
      return "Revert aplicado";
    case "session.usage.recorded": {
      const source = text(data?.source);
      return source ? `Uso registrado (${source})` : "Uso registrado";
    }
    case "session.message.content.updated":
      return "Contenido del mensaje actualizado";
    default:
      if (error) return `${type}${fail}`;
      return message ? `${type}: ${compactLogText(message)}` : type;
  }
}

/**
 * Estrecha un `SessionLogItem` del stream `experimental.session.log` a una
 * línea legible. Los elementos desconocidos se muestran por su tipo en vez de
 * romper el stream; los que ni siquiera traen `type` se descartan.
 */
export function toSessionLogLine(payload: unknown): SessionLogLine | null {
  const item = record(payload);
  if (!item) return null;
  const type = text(item.type);
  if (!type) return null;
  const data = record(item.data);
  const durable = record(item.durable);
  const seq = count(durable?.seq) ?? count(item.seq) ?? null;
  const at = count(item.created) ?? null;
  const aggregateID = text(durable?.aggregateID) ?? text(item.aggregateID);
  const id =
    text(item.id) ??
    (aggregateID ? `${aggregateID}:${seq ?? "synced"}` : `${type}:${seq ?? at ?? "event"}`);
  const error = structuredLogError(data?.error);
  const hasError = data?.error !== undefined && data?.error !== null;
  const level: SessionLogLevel = sessionLogLevel(type, hasError);
  const message =
    type === "log.synced"
      ? `Log sincronizado${seq !== null ? ` hasta seq ${seq}` : ""}`
      : describeSessionLogEvent(type, data, error);
  return { id, type, level, message, at, seq };
}

export function toGoalDecisionResult(payload: unknown): GoalDecisionResult {
  const root = record(payload) ?? {};
  const answers = list(root.answers).flatMap((item) => {
    const answer = record(item);
    return answer ? [answer] : [];
  });
  const answer = answers.find((item) => item.name === GOAL_DECISION_NAME) ?? answers[0] ?? null;
  const choice = answer?.choice;
  const verdict =
    typeof choice === "string" && (GOAL_VERDICTS as readonly string[]).includes(choice)
      ? (choice as GoalVerdict)
      : null;
  const tokens = record(root.tokens) ?? {};
  const failure =
    answer?.type === "error"
      ? (text(answer.message) ?? text(answer.reason) ?? "El evaluador falló")
      : answer === null
        ? "El evaluador no devolvió ninguna decisión"
        : null;
  return {
    verdict,
    confidence: count(answer?.confidence) ?? null,
    cost: count(root.cost) ?? 0,
    tokens: {
      input: count(tokens.input) ?? 0,
      output: count(tokens.output) ?? 0,
    },
    error: verdict ? null : (failure ?? "El evaluador no eligió una opción válida"),
  };
}
