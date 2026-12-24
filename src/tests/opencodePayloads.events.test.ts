// @vitest-environment node
import { describe, expect, test } from "vitest";
import { toGoalDecisionResult, toSessionLogLine } from "../data/opencodePayloads";
// Caracterización del estrechado de payloads en la frontera con opencode.

describe("decisiones del objetivo de sesión", () => {
  test("estrecha la elección, el coste y los tokens del evaluador", () => {
    expect(
      toGoalDecisionResult({
        answers: [{ type: "choice", name: "goal_state", choice: "done", confidence: 0.98 }],
        cost: 0.002,
        tokens: { input: 414, output: 39 },
      }),
    ).toEqual({
      verdict: "done",
      confidence: 0.98,
      cost: 0.002,
      tokens: { input: 414, output: 39 },
      error: null,
    });
  });
  test("propaga el error del evaluador y rechaza una elección inválida", () => {
    expect(
      toGoalDecisionResult({
        answers: [{ type: "error", name: "goal_state", reason: "modelo caído" }],
        cost: 0,
        tokens: {},
      }),
    ).toMatchObject({ verdict: null, error: "modelo caído" });
    expect(
      toGoalDecisionResult({
        answers: [{ type: "choice", name: "goal_state", choice: false }],
        tokens: {},
      }),
    ).toMatchObject({ verdict: null });
    expect(toGoalDecisionResult({})).toMatchObject({
      verdict: null,
      cost: 0,
      tokens: { input: 0, output: 0 },
    });
    expect(toGoalDecisionResult({}).error).toContain("ninguna decisión");
  });
});

describe("toSessionLogLine", () => {
  test("estrecha un evento durable con id, tiempo, secuencia y mensaje legible", () => {
    const line = toSessionLogLine({
      id: "evt_1",
      created: 1_700_000_000_000,
      type: "session.tool.failed",
      durable: { aggregateID: "ses_1", seq: 12, version: 2 },
      data: {
        sessionID: "ses_1",
        id: "call_1",
        error: { type: "tool", message: "archivo no encontrado" },
      },
    });

    expect(line).toEqual({
      id: "evt_1",
      type: "session.tool.failed",
      level: "error",
      message: "Herramienta fallida (call_1): archivo no encontrado (tool)",
      at: 1_700_000_000_000,
      seq: 12,
    });
  });

  test("estrecha log.synced sin tiempo usando aggregateID y seq como id", () => {
    expect(toSessionLogLine({ type: "log.synced", aggregateID: "ses_1", seq: 7 })).toEqual({
      id: "ses_1:7",
      type: "log.synced",
      level: "debug",
      message: "Log sincronizado hasta seq 7",
      at: null,
      seq: 7,
    });
  });

  test("clasifica reintentos como aviso y recorta textos largos", () => {
    const retry = toSessionLogLine({
      id: "evt_2",
      created: 1000,
      type: "session.retry.scheduled",
      durable: { aggregateID: "ses_1", seq: 2 },
      data: { attempt: 3, error: { message: "límite" } },
    });
    expect(retry?.level).toBe("warn");
    expect(retry?.message).toBe("Reintento 3 programado: límite");

    const text = toSessionLogLine({
      id: "evt_3",
      created: 1000,
      type: "session.text.ended",
      durable: { aggregateID: "ses_1", seq: 3 },
      data: { text: "x".repeat(300) },
    });
    expect(text?.message.length).toBeLessThanOrEqual(140);
    expect(text?.message.endsWith("…")).toBe(true);
  });

  test("degrada elementos desconocidos y descarta payloads sin tipo", () => {
    expect(toSessionLogLine(null)).toBeNull();
    expect(toSessionLogLine("texto")).toBeNull();
    expect(toSessionLogLine({ foo: "bar" })).toBeNull();
    expect(toSessionLogLine({ type: "experimental.nuevo", created: 50, data: {} })).toEqual({
      id: "experimental.nuevo:50",
      type: "experimental.nuevo",
      level: "info",
      message: "experimental.nuevo",
      at: 50,
      seq: null,
    });
    expect(
      toSessionLogLine({
        type: "experimental.nuevo",
        data: { message: "algo pasó" },
      })?.message,
    ).toBe("experimental.nuevo: algo pasó");
  });
});
