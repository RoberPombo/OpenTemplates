/**
 * Tipos y parseo de los todos del agente (`todowrite`). Módulo neutral sin
 * dependencias de `messages` para que el grafo de chat no tenga ciclos.
 */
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
