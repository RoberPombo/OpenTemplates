/**
 * Uso de la ventana de contexto de una sesión (`experimental.session.contextUsage`)
 * y prompt crudo enviado al modelo (`experimental.session.contextRaw`).
 *
 * Los tipos son estructurales y no dependen del SDK; la normalización tolera
 * payloads incompletos o antiguos para que el inspector nunca se rompa.
 */

export type ContextModelRef = {
  providerID: string;
  id: string;
  variant?: string;
};

export type ContextWindow = {
  measured: number;
  limit: number;
  compactionTrigger?: number;
  reserve?: number;
  lastOutput: number;
  lastReasoning: number;
  model?: ContextModelRef;
};

export type ContextCacheTokens = {
  input: number;
  cacheRead: number;
  cacheWrite: number;
};

export type ContextCache = {
  last: ContextCacheTokens;
  session: ContextCacheTokens;
  misses: number;
};

export type ContextMediaDim = { width: number; height: number; mime: string };

export type ContextMedia = {
  count: number;
  bytes: number;
  dims?: ContextMediaDim[];
};

export type ContextPromptSource = "live" | "estimated";

export type ContextPromptPart = {
  label: string;
  source: string;
  chars: number;
  tokens: number;
  text?: string;
};

export type ContextPrompt = {
  source: ContextPromptSource;
  system: ContextPromptPart[];
  tools: ContextPromptPart[];
};

export type ContextItemRefKind =
  | "system"
  | "tools"
  | "instruction"
  | "message"
  | "part"
  | "compaction";

export type ContextItemRef = {
  kind: ContextItemRefKind;
  source?: string;
  messageID?: string;
  partID?: string;
  index?: number;
  name?: string;
  toolName?: string;
};

export type ContextBucketItem = {
  id: string;
  label: string;
  tokens: number;
  chars: number;
  ref?: ContextItemRef;
  inTok?: number;
  outTok?: number;
};

export type ContextBucket = {
  id: string;
  tokens: number;
  count: number;
  items: ContextBucketItem[];
  inTok?: number;
  outTok?: number;
};

export type ContextStep = {
  seq: number;
  messageID: string;
  prompt: number;
  input: number;
  output: number;
  reasoning: number;
  cacheRead: number;
  cacheWrite: number;
  delta: number;
  primary?: string;
  label: string;
};

export type SessionContextUsage = {
  sessionID: string;
  throughSeq: number;
  compacted: boolean;
  compactionCount: number;
  estimatedTotal: number;
  window: ContextWindow;
  cache: ContextCache;
  media: ContextMedia;
  prompt: ContextPrompt;
  buckets: ContextBucket[];
  steps: ContextStep[];
};

export type ContextRawSlot = "system" | "tools" | "messages";

export type ContextRawRole = "system" | "tools" | "user" | "assistant" | "tool";

export type ContextRawPart = {
  index: number;
  slot: ContextRawSlot;
  wire: string;
  role: ContextRawRole;
  category: string;
  title: string;
  chars: number;
  tokens: number;
  offsetTokens: number;
  meta?: string;
  ref?: ContextItemRef;
  text?: string;
};

export type SessionContextRaw = {
  sessionID: string;
  throughSeq: number;
  source: ContextPromptSource;
  model?: ContextModelRef;
  measuredPrompt: number;
  parts: ContextRawPart[];
};

/** Agrupación del prompt crudo por slot y rol, en el orden en que llega. */
export type ContextRawGroup = {
  slot: ContextRawSlot;
  role: ContextRawRole;
  tokens: number;
  parts: ContextRawPart[];
};

/** A partir de este porcentaje del trigger se avisa de compactación cercana. */
export const CONTEXT_NEAR_TRIGGER_RATIO = 0.9;

/** Tope de caracteres que pinta la vista de un texto crudo antes de recortarlo. */
export const CONTEXT_RAW_TEXT_PREVIEW_CHARS = 2_000;

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

function text(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function count(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function boolean(value: unknown): boolean | undefined {
  return typeof value === "boolean" ? value : undefined;
}

function toModelRef(value: unknown): ContextModelRef | undefined {
  const model = record(value);
  const providerID = text(model?.providerID);
  const id = text(model?.id);
  if (!providerID || !id) return undefined;
  const variant = text(model?.variant);
  return variant ? { providerID, id, variant } : { providerID, id };
}

function toCacheTokens(value: unknown): ContextCacheTokens {
  const tokens = record(value);
  return {
    input: count(tokens?.input) ?? 0,
    cacheRead: count(tokens?.cacheRead) ?? 0,
    cacheWrite: count(tokens?.cacheWrite) ?? 0,
  };
}

function toItemRef(value: unknown): ContextItemRef | undefined {
  const ref = record(value);
  const kind = text(ref?.kind);
  if (!kind) return undefined;
  return {
    kind: kind as ContextItemRefKind,
    source: text(ref?.source),
    messageID: text(ref?.messageID),
    partID: text(ref?.partID),
    index: count(ref?.index),
    name: text(ref?.name),
    toolName: text(ref?.toolName),
  };
}

function toBucketItem(value: unknown): ContextBucketItem | null {
  const item = record(value);
  if (!item) return null;
  const id = text(item.id);
  if (!id) return null;
  const ref = toItemRef(item.ref);
  return {
    id,
    label: text(item.label) ?? id,
    tokens: count(item.tokens) ?? 0,
    chars: count(item.chars) ?? 0,
    ...(ref ? { ref } : {}),
    inTok: count(item.inTok),
    outTok: count(item.outTok),
  };
}

function toBucket(value: unknown): ContextBucket | null {
  const bucket = record(value);
  if (!bucket) return null;
  const id = text(bucket.id);
  if (!id) return null;
  return {
    id,
    tokens: count(bucket.tokens) ?? 0,
    count: count(bucket.count) ?? 0,
    items: list(bucket.items).flatMap((item) => {
      const parsed = toBucketItem(item);
      return parsed ? [parsed] : [];
    }),
    inTok: count(bucket.inTok),
    outTok: count(bucket.outTok),
  };
}

function toPromptPart(value: unknown): ContextPromptPart | null {
  const part = record(value);
  if (!part) return null;
  const label = text(part.label);
  if (!label) return null;
  return {
    label,
    source: text(part.source) ?? "",
    chars: count(part.chars) ?? 0,
    tokens: count(part.tokens) ?? 0,
    text: text(part.text),
  };
}

function toStep(value: unknown): ContextStep | null {
  const step = record(value);
  if (!step) return null;
  const seq = count(step.seq);
  const messageID = text(step.messageID);
  if (seq === undefined || !messageID) return null;
  return {
    seq,
    messageID,
    prompt: count(step.prompt) ?? 0,
    input: count(step.input) ?? 0,
    output: count(step.output) ?? 0,
    reasoning: count(step.reasoning) ?? 0,
    cacheRead: count(step.cacheRead) ?? 0,
    cacheWrite: count(step.cacheWrite) ?? 0,
    delta: count(step.delta) ?? 0,
    primary: text(step.primary),
    label: text(step.label) ?? "",
  };
}

/**
 * Normaliza `SessionContextUsageInfo`. Devuelve `null` si el payload no es un
 * objeto con ventana; el resto de campos ausentes se completan con ceros.
 */
export function toSessionContextUsage(payload: unknown): SessionContextUsage | null {
  const value = record(payload);
  if (!value) return null;
  const window = record(value.window);
  if (!window) return null;
  const cache = record(value.cache);
  const media = record(value.media);
  const prompt = record(value.prompt);
  const model = toModelRef(window.model);
  const dims = list(media?.dims).flatMap((item) => {
    const dim = record(item);
    const width = count(dim?.width);
    const height = count(dim?.height);
    const mime = text(dim?.mime);
    return width !== undefined && height !== undefined && mime ? [{ width, height, mime }] : [];
  });
  return {
    sessionID: text(value.sessionID) ?? "",
    throughSeq: count(value.throughSeq) ?? 0,
    compacted: boolean(value.compacted) ?? false,
    compactionCount: count(value.compactionCount) ?? 0,
    estimatedTotal: count(value.estimatedTotal) ?? 0,
    window: {
      measured: count(window.measured) ?? 0,
      limit: count(window.limit) ?? 0,
      compactionTrigger: count(window.compactionTrigger),
      reserve: count(window.reserve),
      lastOutput: count(window.lastOutput) ?? 0,
      lastReasoning: count(window.lastReasoning) ?? 0,
      model,
    },
    cache: {
      last: toCacheTokens(cache?.last),
      session: toCacheTokens(cache?.session),
      misses: count(cache?.misses) ?? 0,
    },
    media: {
      count: count(media?.count) ?? 0,
      bytes: count(media?.bytes) ?? 0,
      ...(dims.length > 0 ? { dims } : {}),
    },
    prompt: {
      source: text(prompt?.source) === "estimated" ? "estimated" : "live",
      system: list(prompt?.system).flatMap((item) => {
        const parsed = toPromptPart(item);
        return parsed ? [parsed] : [];
      }),
      tools: list(prompt?.tools).flatMap((item) => {
        const parsed = toPromptPart(item);
        return parsed ? [parsed] : [];
      }),
    },
    buckets: list(value.buckets).flatMap((item) => {
      const parsed = toBucket(item);
      return parsed ? [parsed] : [];
    }),
    steps: list(value.steps).flatMap((item) => {
      const parsed = toStep(item);
      return parsed ? [parsed] : [];
    }),
  };
}

function toRawSlot(value: unknown): ContextRawSlot {
  return value === "system" || value === "tools" || value === "messages" ? value : "messages";
}

function toRawRole(value: unknown): ContextRawRole {
  return value === "system" ||
    value === "tools" ||
    value === "user" ||
    value === "assistant" ||
    value === "tool"
    ? value
    : "user";
}

function toRawPart(value: unknown): ContextRawPart | null {
  const part = record(value);
  if (!part) return null;
  const index = count(part.index);
  if (index === undefined) return null;
  const ref = toItemRef(part.ref);
  return {
    index,
    slot: toRawSlot(part.slot),
    wire: text(part.wire) ?? "",
    role: toRawRole(part.role),
    category: text(part.category) ?? "chat",
    title: text(part.title) ?? "",
    chars: count(part.chars) ?? 0,
    tokens: count(part.tokens) ?? 0,
    offsetTokens: count(part.offsetTokens) ?? 0,
    meta: text(part.meta),
    ...(ref ? { ref } : {}),
    text: text(part.text),
  };
}

/**
 * Normaliza `SessionContextUsageRawInfo`. Devuelve `null` si el payload no es
 * un objeto; las partes inválidas se descartan.
 */
export function toSessionContextRaw(payload: unknown): SessionContextRaw | null {
  const value = record(payload);
  if (!value) return null;
  const model = toModelRef(value.model);
  return {
    sessionID: text(value.sessionID) ?? "",
    throughSeq: count(value.throughSeq) ?? 0,
    source: text(value.source) === "estimated" ? "estimated" : "live",
    ...(model ? { model } : {}),
    measuredPrompt: count(value.measuredPrompt) ?? 0,
    parts: list(value.parts).flatMap((item) => {
      const parsed = toRawPart(item);
      return parsed ? [parsed] : [];
    }),
  };
}

const BUCKET_LABELS: Record<string, string> = {
  codemode: "Code Mode",
  files: "Ficheros",
  shell: "Shell",
  agents: "Agentes",
  media: "Media",
  compaction: "Compactación",
  notices: "Avisos",
  skills: "Skills",
  agents_global: "AGENTS.md global",
  agents_local: "AGENTS.md local",
  mcp: "MCP",
  cm_catalog: "Catálogo",
  baseline: "Base",
  reasoning: "Razonamiento",
  chat: "Chat",
};

/** Etiqueta legible de un bucket; si el servidor añade uno nuevo, se usa su id. */
export function contextBucketLabel(id: string): string {
  return BUCKET_LABELS[id] ?? id;
}

export function contextRawSlotLabel(slot: ContextRawSlot): string {
  if (slot === "system") return "Sistema";
  if (slot === "tools") return "Herramientas";
  return "Mensajes";
}

export function contextRawRoleLabel(role: ContextRawRole): string {
  switch (role) {
    case "system":
      return "Sistema";
    case "tools":
      return "Herramientas";
    case "user":
      return "Usuario";
    case "assistant":
      return "Asistente";
    case "tool":
      return "Tool";
  }
}

/** Proporción medido / límite de la ventana; `null` si no hay límite válido. */
export function contextWindowRatio(window: ContextWindow): number | null {
  if (!(window.limit > 0)) return null;
  return window.measured / window.limit;
}

/** Posición del trigger de compactación dentro de la ventana. */
export function contextTriggerRatio(window: ContextWindow): number | null {
  const trigger = window.compactionTrigger;
  if (!trigger || !(trigger > 0) || !(window.limit > 0)) return null;
  return trigger / window.limit;
}

/** Avisa cuando lo medido llega al umbral cercano al trigger de compactación. */
export function contextNearCompaction(
  window: ContextWindow,
  threshold: number = CONTEXT_NEAR_TRIGGER_RATIO,
): boolean {
  const trigger = window.compactionTrigger;
  if (!trigger || !(trigger > 0)) return false;
  return window.measured >= trigger * threshold;
}

/** Proporción de aciertos de caché de un contador de tokens. */
export function contextCacheRatio(tokens: ContextCacheTokens): number | null {
  const total = tokens.input + tokens.cacheRead;
  return total > 0 ? tokens.cacheRead / total : null;
}

/** Agrupa las partes del prompt crudo por slot y rol conservando el orden. */
export function groupContextRawParts(parts: ContextRawPart[]): ContextRawGroup[] {
  const groups: ContextRawGroup[] = [];
  for (const part of parts) {
    const existing = groups.find((group) => group.slot === part.slot && group.role === part.role);
    if (existing) {
      existing.parts.push(part);
      existing.tokens += part.tokens;
    } else {
      groups.push({ slot: part.slot, role: part.role, tokens: part.tokens, parts: [part] });
    }
  }
  return groups;
}

export type ClippedText = { text: string; truncated: boolean; totalChars: number };

/** Recorta un texto largo para pintarlo sin volcar el prompt completo de golpe. */
export function clipContextText(
  value: string,
  maxChars: number = CONTEXT_RAW_TEXT_PREVIEW_CHARS,
): ClippedText {
  if (value.length <= maxChars) {
    return { text: value, truncated: false, totalChars: value.length };
  }
  return {
    text: value.slice(0, Math.max(0, maxChars)),
    truncated: true,
    totalChars: value.length,
  };
}
