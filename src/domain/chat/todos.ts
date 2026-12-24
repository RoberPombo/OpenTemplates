/**
 * Todos del agente: lectura de la última lista publicada en el historial.
 *
 * El servidor guarda la herramienta como una parte de mensaje
 * (`name: "todowrite"`, `state.input.todos`) solo si el flag experimental
 * `todo` está activo. Sin ese flag no hay partes y este módulo devuelve `null`.
 * Los tipos y el parseo viven en `agentTodos.ts` (neutral) y se reexportan
 * aquí para no romper los imports existentes.
 */
import type { ChatMessage } from "./messages";
import type { AgentTodo } from "./agentTodos";

export type { AgentTodo, TodoProgress, TodoStatus } from "./agentTodos";
export { toAgentTodos, todoProgress } from "./agentTodos";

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
