// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  toCatalogAgents,
  toCatalogModels,
  toSessionContextRaw,
  toSessionContextUsage,
  toUsageLimits,
  toWorkspaceStats,
} from "../data/opencodePayloads";
import { toAgentOptions, toModelOptions } from "../domain/chat/selection";
// Caracterización del estrechado de payloads en la frontera con opencode.

describe("toCatalogModels", () => {
  test("mapea el catálogo y conserva modelo, variantes y límite de contexto", () => {
    const models = toCatalogModels([
      {
        providerID: "anthropic",
        id: "claude",
        modelID: "claude-sonnet",
        name: "Claude",
        enabled: true,
        type: "chat",
        variants: [{ id: "high" }, { id: "low" }],
        limit: { context: 200_000 },
      },
    ]);

    expect(models[0]).toMatchObject({
      providerID: "anthropic",
      id: "claude",
      modelID: "claude-sonnet",
      name: "Claude",
      enabled: true,
      type: "chat",
      variants: [{ id: "high" }, { id: "low" }],
      limit: { context: 200_000 },
      details: { key: "anthropic/claude", name: "Claude" },
    });
    expect(toModelOptions(models)[0]).toMatchObject({ key: "anthropic/claude", name: "Claude" });
  });

  test("construye la ficha con coste, modalidades, límites y fecha", () => {
    const [model] = toCatalogModels([
      {
        providerID: "openai",
        id: "gpt",
        name: "GPT",
        family: "gpt",
        status: "active",
        capabilities: {
          tools: true,
          input: ["text", "image"],
          output: ["text"],
          temperature: false,
        },
        cost: [{ input: 1.5, output: 6, cache: { read: 0.1, write: 0.2 } }],
        limit: { context: 128_000, input: 120_000, output: 8_000 },
        time: { released: 1_700_000_000_000 },
      },
    ]);

    expect(model?.details).toMatchObject({
      key: "openai/gpt",
      providerID: "openai",
      id: "gpt",
      name: "GPT",
      family: "gpt",
      status: "active",
      tools: true,
      temperature: false,
      inputModalities: ["text", "image"],
      outputModalities: ["text"],
      cost: { input: 1.5, output: 6, cacheRead: 0.1, cacheWrite: 0.2 },
      limit: { context: 128_000, input: 120_000, output: 8_000 },
      releaseDate: "2023-11-14",
    });
  });

  test("descarta entradas inválidas y usa el id como nombre de reserva", () => {
    const models = toCatalogModels([
      null,
      { id: "sin-proveedor" },
      { providerID: "openai", id: "gpt" },
      { providerID: "openai", id: "roto", variants: "no-es-lista" },
    ]);

    expect(models.map((model) => `${model.providerID}/${model.id}`)).toEqual([
      "openai/gpt",
      "openai/roto",
    ]);
    expect(models[0]?.name).toBe("gpt");
    expect(models[1]?.variants).toEqual([]);
    expect(toCatalogModels(undefined)).toEqual([]);
  });
});

describe("toCatalogAgents", () => {
  test("mapea agentes y normaliza campos opcionales", () => {
    expect(
      toCatalogAgents([
        { id: "build", name: "Build", mode: "primary", hidden: false },
        { id: "plan", name: "Plan", mode: "subagent" },
      ]),
    ).toEqual([
      { id: "build", name: "Build", mode: "primary", hidden: false },
      { id: "plan", name: "Plan", mode: "subagent", hidden: undefined },
    ]);
    expect(
      toAgentOptions(toCatalogAgents([{ id: "build", name: "Build", mode: "primary" }])),
    ).toEqual([{ id: "build", name: "Build" }]);
  });

  test("descarta agentes sin id o sin nombre", () => {
    expect(toCatalogAgents([null, { id: "x" }, { name: "Y" }, { id: "z", name: "Z" }])).toEqual([
      { id: "z", name: "Z", hidden: undefined, mode: undefined },
    ]);
  });
});

describe("toUsageLimits", () => {
  test("mapea ventanas go y presupuestos", () => {
    expect(
      toUsageLimits({
        go: {
          rolling: { percent: 12.5, resetsAt: 100 },
          weekly: { percent: 40, resetsAt: 200 },
          monthly: { percent: 80, resetsAt: 300 },
        },
        budgets: [{ id: "plan", limit: 1000, spent: 250, resetsAt: 400 }],
      }),
    ).toEqual({
      go: {
        rolling: { percent: 12.5, resetsAt: 100 },
        weekly: { percent: 40, resetsAt: 200 },
        monthly: { percent: 80, resetsAt: 300 },
      },
      budgets: [{ id: "plan", limit: 1000, spent: 250, resetsAt: 400 }],
    });
  });

  test("sin payload devuelve null y descarta medidores o presupuestos inválidos", () => {
    expect(toUsageLimits(null)).toBeNull();
    expect(toUsageLimits(undefined)).toBeNull();
    expect(
      toUsageLimits({ go: { rolling: { percent: 1 } }, budgets: [{ id: "sin-datos" }] }),
    ).toEqual({ go: { rolling: null, weekly: null, monthly: null }, budgets: [] });
  });
});

describe("toWorkspaceStats", () => {
  const payload = {
    range: { from: 100, to: 200 },
    sessions: 3,
    subagents: 1,
    prompts: 9,
    steps: 12,
    tokens: {
      input: 6710,
      output: 8,
      reasoning: 53,
      cache: { read: 4096, write: 10 },
    },
    cost: 0.42,
    tools: { mode: "none" },
    activeDays: 2,
    streak: 2,
    activity: [
      { date: "2026-11-22", steps: 4 },
      { date: "2026-11-23", steps: 8 },
      { date: "", steps: 1 },
      { date: "2026-11-24" },
    ],
    models: [
      {
        model: { id: "claude", providerID: "anthropic", variant: "high" },
        steps: 10,
        tokens: { input: 10, output: 2, reasoning: 0, cache: { read: 1, write: 0 } },
        cost: 0.4,
      },
      { model: { id: "sin-proveedor" }, cost: 1 },
      { model: { id: "gpt", providerID: "openai" }, steps: 2, cost: 0.02 },
    ],
  };

  test("mapea el consumo acumulado y descarta actividad y modelos inválidos", () => {
    expect(toWorkspaceStats(payload)).toEqual({
      range: { from: 100, to: 200 },
      sessions: 3,
      subagents: 1,
      prompts: 9,
      steps: 12,
      tokens: {
        input: 6710,
        output: 8,
        reasoning: 53,
        cache: { read: 4096, write: 10 },
      },
      cost: 0.42,
      activeDays: 2,
      streak: 2,
      activity: [
        { date: "2026-11-22", steps: 4 },
        { date: "2026-11-23", steps: 8 },
      ],
      models: [
        {
          model: { id: "claude", providerID: "anthropic", variant: "high" },
          steps: 10,
          tokens: { input: 10, output: 2, reasoning: 0, cache: { read: 1, write: 0 } },
          cost: 0.4,
        },
        {
          model: { id: "gpt", providerID: "openai" },
          steps: 2,
          tokens: { input: 0, output: 0, reasoning: 0, cache: { read: 0, write: 0 } },
          cost: 0.02,
        },
      ],
    });
  });

  test("normaliza contadores ausentes a cero", () => {
    expect(toWorkspaceStats({ range: { from: 1, to: 2 } })).toEqual({
      range: { from: 1, to: 2 },
      sessions: 0,
      subagents: 0,
      prompts: 0,
      steps: 0,
      tokens: { input: 0, output: 0, reasoning: 0, cache: { read: 0, write: 0 } },
      cost: 0,
      activeDays: 0,
      streak: 0,
      activity: [],
      models: [],
    });
  });

  test("sin rango válido devuelve null", () => {
    expect(toWorkspaceStats(undefined)).toBeNull();
    expect(toWorkspaceStats(null)).toBeNull();
    expect(toWorkspaceStats([])).toBeNull();
    expect(toWorkspaceStats({})).toBeNull();
    expect(toWorkspaceStats({ range: { from: 1 } })).toBeNull();
    expect(toWorkspaceStats({ range: { from: "1", to: 2 } })).toBeNull();
  });
});

describe("contexto de sesión", () => {
  test("estrecha `contextUsage` con ventana, buckets, caché y compactaciones", () => {
    const usage = toSessionContextUsage({
      sessionID: "s1",
      throughSeq: 9,
      compacted: false,
      compactionCount: 1,
      estimatedTotal: 12_000,
      window: {
        measured: 12_000,
        limit: 200_000,
        compactionTrigger: 160_000,
        lastOutput: 0,
        lastReasoning: 0,
      },
      cache: {
        last: { input: 1, cacheRead: 2, cacheWrite: 3 },
        session: { input: 4, cacheRead: 5, cacheWrite: 6 },
        misses: 0,
      },
      media: { count: 0, bytes: 0 },
      prompt: { source: "live", system: [], tools: [] },
      buckets: [{ id: "files", tokens: 12_000, count: 1, items: [] }],
      steps: [],
    });

    expect(usage?.window).toMatchObject({ measured: 12_000, limit: 200_000 });
    expect(usage?.buckets[0]).toMatchObject({ id: "files", tokens: 12_000 });
    expect(usage?.cache.session.cacheRead).toBe(5);
    expect(usage?.compactionCount).toBe(1);
  });

  test("estrecha `contextRaw` y degrada payloads inválidos a null", () => {
    const raw = toSessionContextRaw({
      sessionID: "s1",
      throughSeq: 9,
      source: "live",
      measuredPrompt: 12_000,
      parts: [
        {
          index: 0,
          slot: "messages",
          wire: "messages",
          role: "assistant",
          category: "chat",
          title: "Respuesta",
          chars: 5,
          tokens: 2,
          offsetTokens: 10,
          text: "Hola.",
        },
      ],
    });

    expect(raw?.parts[0]).toMatchObject({
      slot: "messages",
      role: "assistant",
      title: "Respuesta",
      text: "Hola.",
    });
    expect(toSessionContextUsage(null)).toBeNull();
    expect(toSessionContextRaw("nope")).toBeNull();
  });
});
