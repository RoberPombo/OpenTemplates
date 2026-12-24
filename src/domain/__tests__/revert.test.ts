// @vitest-environment node
import { describe, expect, test } from "vitest";
import type { ChatMessage } from "../chat/messages";
import { splitRevertedMessages } from "../chat/revert";

function message(id: string, role: ChatMessage["role"], text = id): ChatMessage {
  return { id, role, text, reasoning: "", tools: [], created: 1 };
}

describe("splitRevertedMessages", () => {
  const messages = [
    message("u1", "user", "hola"),
    message("a1", "assistant", "respuesta"),
    message("u2", "user", "otra"),
    message("a2", "assistant", "otra respuesta"),
  ];

  test("sin marcador devuelve la misma lista y nada rebobinado", () => {
    const result = splitRevertedMessages(messages, null);
    expect(result.visible).toBe(messages);
    expect(result.reverted).toEqual([]);
  });

  test("separa desde el mensaje marcado inclusive", () => {
    const result = splitRevertedMessages(messages, "u2");
    expect(result.visible.map((item) => item.id)).toEqual(["u1", "a1"]);
    expect(result.reverted.map((item) => item.id)).toEqual(["u2", "a2"]);
  });

  test("si el mensaje marcado no está, no oculta nada", () => {
    const result = splitRevertedMessages(messages, "desconocido");
    expect(result.visible).toBe(messages);
    expect(result.reverted).toEqual([]);
  });
});
