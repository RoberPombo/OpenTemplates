/**
 * Mapeo de mensajes del servidor opencode al modelo de chat de la UI.
 * Contrato estructural en la frontera: el payload crudo se tipa aquí, sin `any`.
 */
import { toAgentTodos, type AgentTodo } from "./agentTodos";

export type ToolStatus = "running" | "completed" | "error";

/** Llamada que hizo un script de Code Mode (`execute`). */
export type ToolCallActivity = {
  id: string;
  name: string;
  status: ToolStatus;
  detail: string;
};

export type ToolActivity = {
  id: string;
  name: string;
  status: ToolStatus;
  detail: string;
  /** Solo en `todowrite` completado: lista parseada o `null` si es inválida. */
  todos?: AgentTodo[] | null;
  /** Solo en `execute`: JavaScript que escribió el modelo. */
  code?: string;
  /** Solo en `execute`: retorno que leyó el modelo. */
  result?: string;
  /** Solo en `execute`: llamadas que hizo el script, en orden. */
  calls?: ToolCallActivity[];
  /** Solo en `execute`: el motor recortó el resultado. */
  truncated?: boolean;
};

export type ChatMessage = {
  id: string;
  role: "user" | "assistant";
  text: string;
  reasoning: string;
  tools: ToolActivity[];
  model?: { providerID: string; id: string };
  agent?: string;
  created: number;
  completed?: number;
};

export type RawToolContent = {
  type?: string;
  text?: string;
};

export type RawToolCall = {
  tool?: string;
  status?: string;
  input?: Record<string, unknown>;
};

export type RawToolMetadata = {
  toolCalls?: RawToolCall[];
  truncated?: boolean;
};

export type RawToolState = {
  status?: string;
  input?: Record<string, unknown>;
  content?: RawToolContent[];
  metadata?: RawToolMetadata;
};

export type RawPart = {
  type?: string;
  id?: string;
  name?: string;
  text?: string;
  state?: RawToolState;
};

export type RawMessage = {
  type?: string;
  id: string;
  text?: string;
  content?: RawPart[];
  model?: { providerID: string; id: string };
  agent?: unknown;
  time?: { created?: number; completed?: number };
};

/**
 * Mensaje crudo del servidor con los campos de consumo que lee el inspector.
 * El adaptador entrega esta forma ya estrechada; el mapeo de chat solo usa
 * el subconjunto de `RawMessage`.
 */
export type RawSessionMessage = RawMessage & {
  cost?: number;
  tokens?: {
    input: number;
    output: number;
    cache: { read: number; write: number };
  };
};

export function toolDetail(state: RawToolState | undefined): string {
  const input = state?.input ?? {};
  const candidate =
    input.command ??
    input.description ??
    input.filePath ??
    input.path ??
    input.pattern ??
    input.query ??
    input.url ??
    "";
  if (typeof candidate !== "string") return "";
  return candidate.split("\n")[0]?.slice(0, 160) ?? "";
}

export function toolStatus(status: string | undefined): ToolStatus {
  if (status === "error") return "error";
  if (status === "running" || status === "streaming") return "running";
  return "completed";
}

function executeResult(state: RawToolState): string {
  const content = Array.isArray(state.content) ? state.content : [];
  return content
    .filter((part) => part.type === "text" && typeof part.text === "string")
    .map((part) => part.text ?? "")
    .join("\n")
    .trim();
}

function executeCalls(state: RawToolState): ToolCallActivity[] | undefined {
  const calls = state.metadata?.toolCalls;
  if (!Array.isArray(calls)) return undefined;
  return calls.map((call, index) => ({
    id: `${call.tool ?? "tool"}-${index}`,
    name: call.tool ?? "tool",
    status: toolStatus(call.status),
    detail: toolDetail({ input: call.input }),
  }));
}

export function toToolActivity(part: RawPart, index: number): ToolActivity {
  const state = part.state ?? {};
  const status = toolStatus(state.status);
  const name = part.name ?? "tool";
  const activity: ToolActivity = {
    id: part.id ?? `${name}-${index}`,
    name,
    status,
    detail: toolDetail(state),
    ...(name === "todowrite" && status === "completed" ? { todos: toAgentTodos(state.input) } : {}),
  };
  if (name !== "execute") return activity;

  const code = typeof state.input?.code === "string" ? state.input.code : undefined;
  const result = executeResult(state);
  const calls = executeCalls(state);
  return {
    ...activity,
    ...(code ? { code } : {}),
    ...(result ? { result } : {}),
    ...(calls && calls.length > 0 ? { calls } : {}),
    ...(state.metadata?.truncated ? { truncated: true } : {}),
  };
}

function byCreated(a: ChatMessage, b: ChatMessage): number {
  return a.created - b.created;
}

/**
 * Sustituye el id local de un mensaje recién enviado por el id que devolvió el
 * servidor, para que la recarga incremental lo reconcilie sin duplicarlo.
 */
export function replaceChatMessageId(
  messages: ChatMessage[],
  fromId: string,
  toId: string,
): ChatMessage[] {
  if (fromId === toId) return messages;
  const index = messages.findIndex((message) => message.id === fromId);
  if (index === -1) return messages;
  const next = messages.slice();
  const current = next[index];
  if (!current) return messages;
  next[index] = { ...current, id: toId };
  return next;
}

/**
 * Fusiona una página incremental con el historial visible. Sustituye por id
 * (el servidor puede reenviar un mensaje actualizado) y conserva las
 * referencias de los mensajes ya presentes para que las filas memoizadas no se
 * vuelvan a renderizar.
 */
export function mergeChatMessages(current: ChatMessage[], incoming: ChatMessage[]): ChatMessage[] {
  if (incoming.length === 0) return current;
  const byId = new Map(current.map((message) => [message.id, message]));
  for (const message of incoming) byId.set(message.id, message);
  return [...byId.values()].sort(byCreated);
}

export function toChatMessages(raw: RawMessage[]): ChatMessage[] {
  const messages: ChatMessage[] = [];
  for (const item of raw) {
    if (item.type === "user") {
      messages.push({
        id: item.id,
        role: "user",
        text: item.text ?? "",
        reasoning: "",
        tools: [],
        created: item.time?.created ?? 0,
      });
      continue;
    }
    if (item.type !== "assistant") continue;

    const content = item.content ?? [];
    const text = content
      .filter((part) => part.type === "text")
      .map((part) => part.text)
      .join("\n\n")
      .trim();
    const reasoning = content
      .filter((part) => part.type === "reasoning")
      .map((part) => part.text)
      .join("\n\n")
      .trim();
    const tools = content
      .filter((part) => part.type === "tool")
      .map((part, index) => toToolActivity(part, index));

    if (!text && !reasoning && tools.length === 0) continue;

    messages.push({
      id: item.id,
      role: "assistant",
      text,
      reasoning,
      tools,
      model: item.model ? { providerID: item.model.providerID, id: item.model.id } : undefined,
      agent: typeof item.agent === "string" ? item.agent : undefined,
      created: item.time?.created ?? 0,
      completed: item.time?.completed,
    });
  }
  return messages.sort(byCreated);
}
