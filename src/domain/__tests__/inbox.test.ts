// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  inboxDeliveryLabel,
  isInboxDelivery,
  removeQueuedMessage,
  setQueuedDelivery,
  upsertQueuedMessage,
  type QueuedMessage,
} from "../chat/inbox";

function message(overrides: Partial<QueuedMessage> = {}): QueuedMessage {
  return { id: "m1", text: "hola", delivery: "steer", ...overrides };
}

describe("inbox de mensajes pendientes", () => {
  test("reconoce solo las entregas válidas", () => {
    expect(isInboxDelivery("steer")).toBe(true);
    expect(isInboxDelivery("queue")).toBe(true);
    expect(isInboxDelivery("otra")).toBe(false);
    expect(inboxDeliveryLabel("steer")).toBe("Siguiente paso");
    expect(inboxDeliveryLabel("queue")).toBe("Tras la respuesta");
  });

  test("añade al final y reemplaza por id sin mutar", () => {
    const first = message();
    const second = message({ id: "m2", delivery: "queue" });
    const input = [first];

    expect(upsertQueuedMessage(input, second)).toEqual([first, second]);
    expect(upsertQueuedMessage(input, message({ text: "cambio" }))).toEqual([
      message({ text: "cambio" }),
    ]);
    expect(input).toEqual([first]);
  });

  test("quitar devuelve la misma referencia si no estaba", () => {
    const input = [message()];
    expect(removeQueuedMessage(input, "otro")).toBe(input);
    expect(removeQueuedMessage(input, "m1")).toEqual([]);
  });

  test("cambiar la entrega conserva el resto y devuelve la misma ref si no cambia", () => {
    const input = [message(), message({ id: "m2" })];
    expect(setQueuedDelivery(input, "m1", "steer")).toBe(input);
    expect(setQueuedDelivery(input, "otro", "queue")).toBe(input);
    expect(setQueuedDelivery(input, "m1", "queue")).toEqual([
      message({ delivery: "queue" }),
      message({ id: "m2" }),
    ]);
    expect(input[0]?.delivery).toBe("steer");
  });
});
