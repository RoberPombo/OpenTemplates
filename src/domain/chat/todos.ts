/**
 * Todos del agente: parseo de la entrada de la herramienta experimental
 * `todowrite` y lectura de la última lista publicada en el historial.
 *
 * El servidor guarda la herramienta como una parte de mensaje
 * (`name: "todowrite"`, `state.input.todos`) solo si el flag experimental
 * `todo` está activo. Sin ese flag no hay partes y este módulo devuelve `null`.
 */
import type { ChatMessage } from "./messages";

export type TodoStatus = "pending" | "in_progress" | "completed" | "cancelled";

export type AgentTodo = {
  content: string;
  status: TodoStatus;
};

export type TodoProgress = {
  total: number;
  completed: number;
  pending: number;
  inProgress: number;
  cancelled: number;
};

const STATUSES: ReadonlySet<string> = new Set(["pending", "in_progress", "completed", "cancelled"]);

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

/**
 * Convierte la entrada de `todowrite` en una lista tipada. Devuelve `null` si
 * no hay `todos` o no es un array; las filas sin contenido se descartan y un
 * estado desconocido se trata como `pending`, igual que el cliente oficial.
 */
export function toAgentTodos(input: unknown): AgentTodo[] | null {
  const todos = record(input)?.todos;
  if (!Array.isArray(todos)) return null;
  return todos.flatMap((item) => {
    const todo = record(item);
    const content = typeof todo?.content === "string" ? todo.content.trim() : "";
    if (!todo || !content) return [];
    const status =
      typeof todo.status === "string" && STATUSES.has(todo.status)
        ? (todo.status as TodoStatus)
        : "pending";
    return [{ content, status }];
  });
}

/** Última lista publicada por `todowrite` en el historial visible. */
export function latestTodoList(messages: ChatMessage[]): AgentTodo[] | null {
  for (let messageIndex = messages.length - 1; messageIndex >= 0; messageIndex--) {
    const message = messages[messageIndex];
    if (message.role !== "assistant") continue;
    for (let toolIndex = message.tools.length - 1; toolIndex >= 0; toolIndex--) {
      const tool = message.tools[toolIndex];
      if (tool.name !== "todowrite" || tool.status !== "completed") continue;
      // La última llamada completada manda: si su entrada no es válida no se
      // reutiliza una lista anterior, porque el servidor ya la reemplazó.
      return tool.todos ?? null;
    }
  }
  return null;
}

export function todoProgress(todos: AgentTodo[]): TodoProgress {
  let completed = 0;
  let pending = 0;
  let inProgress = 0;
  let cancelled = 0;
  for (const todo of todos) {
    if (todo.status === "completed") completed++;
    else if (todo.status === "in_progress") inProgress++;
    else if (todo.status === "cancelled") cancelled++;
    else pending++;
  }
  return { total: todos.length, completed, pending, inProgress, cancelled };
}
