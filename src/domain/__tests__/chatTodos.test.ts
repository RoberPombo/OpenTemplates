// @vitest-environment node
import { describe, expect, test } from "vitest";
import type { ChatMessage, ToolActivity } from "../chat/messages";
import { latestTodoList, toAgentTodos, todoProgress, type AgentTodo } from "../chat/todos";

function todo(content: string): AgentTodo {
  return { content, status: "pending" };
}

function message(id: string, tools: ToolActivity[], role: "user" | "assistant" = "assistant") {
  return {
    id,
    role,
    text: "",
    reasoning: "",
    tools,
    created: Number(id.replace(/\D/g, "")) || 0,
  } satisfies ChatMessage;
}

function tool(overrides: Partial<ToolActivity> = {}): ToolActivity {
  return {
    id: "t1",
    name: "todowrite",
    status: "completed",
    detail: "",
    ...overrides,
  };
}

describe("toAgentTodos", () => {
  test("parsea contenido y estado válidos", () => {
    expect(
      toAgentTodos({
        todos: [
          { content: "Leer", status: "completed" },
          { content: "Escribir", status: "in_progress" },
          { content: "Probar", status: "pending" },
          { content: "Descartar", status: "cancelled" },
        ],
      }),
    ).toEqual([
      { content: "Leer", status: "completed" },
      { content: "Escribir", status: "in_progress" },
      { content: "Probar", status: "pending" },
      { content: "Descartar", status: "cancelled" },
    ]);
  });

  test("una lista vacía se conserva como lista vacía", () => {
    expect(toAgentTodos({ todos: [] })).toEqual([]);
  });

  test("sin todos o con una forma inválida devuelve null", () => {
    expect(toAgentTodos({})).toBeNull();
    expect(toAgentTodos({ todos: "x" })).toBeNull();
    expect(toAgentTodos(null)).toBeNull();
    expect(toAgentTodos([])).toBeNull();
  });

  test("descarta filas sin contenido y normaliza estados desconocidos", () => {
    expect(
      toAgentTodos({
        todos: [{ content: "  ", status: "completed" }, { content: "Válida", status: "otro" }, 42],
      }),
    ).toEqual([{ content: "Válida", status: "pending" }]);
  });
});

describe("latestTodoList", () => {
  test("toma la última llamada completada aunque haya otras herramientas después", () => {
    const messages = [
      message("m1", [tool({ id: "a", todos: [todo("viejo")] })]),
      message("m2", [
        tool({ id: "b", todos: [todo("nuevo")] }),
        tool({ id: "c", name: "bash", detail: "ls" }),
      ]),
    ];
    expect(latestTodoList(messages)).toEqual([todo("nuevo")]);
  });

  test("ignora herramientas que no son todowrite y llamadas no completadas", () => {
    const messages = [
      message("m1", [tool({ id: "a", name: "bash", todos: [todo("no")] })]),
      message("m2", [tool({ id: "b", status: "running", todos: [todo("tampoco")] })]),
    ];
    expect(latestTodoList(messages)).toBeNull();
  });

  test("una lista vacía limpia los todos anteriores", () => {
    const messages = [
      message("m1", [tool({ id: "a", todos: [todo("viejo")] })]),
      message("m2", [tool({ id: "b", todos: [] })]),
    ];
    expect(latestTodoList(messages)).toEqual([]);
  });

  test("una última entrada inválida no reutiliza la lista anterior", () => {
    const messages = [
      message("m1", [tool({ id: "a", todos: [todo("viejo")] })]),
      message("m2", [tool({ id: "b", todos: null })]),
    ];
    expect(latestTodoList(messages)).toBeNull();
  });

  test("solo mira mensajes de asistente", () => {
    const messages = [message("u1", [tool({ todos: [todo("usuario")] })], "user")];
    expect(latestTodoList(messages)).toBeNull();
  });
});

describe("todoProgress", () => {
  test("cuenta cada estado", () => {
    expect(
      todoProgress([
        { content: "a", status: "completed" },
        { content: "b", status: "completed" },
        { content: "c", status: "in_progress" },
        { content: "d", status: "pending" },
        { content: "e", status: "cancelled" },
      ]),
    ).toEqual({ total: 5, completed: 2, inProgress: 1, pending: 1, cancelled: 1 });
  });

  test("lista vacía", () => {
    expect(todoProgress([])).toEqual({
      total: 0,
      completed: 0,
      inProgress: 0,
      pending: 0,
      cancelled: 0,
    });
  });
});
