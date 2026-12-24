/**
 * Estrechado de mensajes, assets, sesiones, inbox y revert de conversación
 * (`session.messages`, `session.asset.*`, `session.list`, `session.export`,
 * `session.inbox.*`, `session.revert.stage`).
 */
import { isInboxDelivery, type QueuedMessage } from "../../domain/chat/inbox";
import type { RawPart, RawSessionMessage } from "../../domain/chat/messages";
import {
  isSessionAssetType,
  emptyAssetCounts,
  type SessionAsset,
  type SessionAssetCounts,
  type SessionAssetPage,
  type SessionAssetSource,
} from "../../domain/chat/media";
import type { RevertInfo } from "../../domain/chat/revert";
import type { RawSessionSummary } from "../../domain/chat/sessions";
import type { SessionTransfer } from "../../domain/chat/transfer";
import { count, list, record, text } from "./shared";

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
