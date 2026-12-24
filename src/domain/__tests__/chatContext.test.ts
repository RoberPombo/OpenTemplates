// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  clipContextText,
  contextBucketLabel,
  contextCacheRatio,
  contextNearCompaction,
  contextTriggerRatio,
  contextWindowRatio,
  groupContextRawParts,
  toSessionContextRaw,
  toSessionContextUsage,
  type ContextRawPart,
  type ContextWindow,
} from "../chat/context";

const window: ContextWindow = {
  measured: 150_000,
  limit: 200_000,
  compactionTrigger: 160_000,
  reserve: 8_000,
  lastOutput: 500,
  lastReasoning: 100,
};

describe("toSessionContextUsage", () => {
  test("normaliza ventana, buckets con items, caché, media, compactaciones y pasos", () => {
    const usage = toSessionContextUsage({
      sessionID: "s1",
      throughSeq: 12,
      compacted: true,
      compactionCount: 2,
      estimatedTotal: 42_000,
      window: {
        measured: 42_000,
        limit: 200_000,
        compactionTrigger: 160_000,
        reserve: 8_000,
        lastOutput: 500,
        lastReasoning: 100,
        model: { providerID: "anthropic", id: "claude", variant: "high" },
      },
      cache: {
        last: { input: 10_000, cacheRead: 30_000, cacheWrite: 2_000 },
        session: { input: 20_000, cacheRead: 60_000, cacheWrite: 4_000 },
        misses: 3,
      },
      media: {
        count: 2,
        bytes: 120_000,
        dims: [{ width: 640, height: 480, mime: "image/png" }],
      },
      prompt: {
        source: "estimated",
        system: [{ label: "Sistema", source: "agent", chars: 400, tokens: 300 }],
        tools: [{ label: "Tools", source: "mcp", chars: 800, tokens: 500, text: "tool" }],
      },
      buckets: [
        {
          id: "files",
          tokens: 12_000,
          count: 2,
          items: [
            {
              id: "files:0",
              label: "src/app.ts",
              tokens: 8_000,
              chars: 30_000,
              ref: { kind: "part", messageID: "m1", partID: "p1", index: 2 },
            },
          ],
        },
        { tokens: 10, count: 1 },
        null,
      ],
      steps: [
        {
          seq: 1,
          messageID: "a1",
          prompt: 40_000,
          input: 10_000,
          output: 500,
          reasoning: 100,
          cacheRead: 30_000,
          cacheWrite: 2_000,
          delta: 12_000,
          primary: "files",
          label: "Paso 1",
        },
        { seq: "malo" },
      ],
    });

    expect(usage).not.toBeNull();
    expect(usage?.window).toMatchObject({
      measured: 42_000,
      limit: 200_000,
      compactionTrigger: 160_000,
      model: { providerID: "anthropic", id: "claude", variant: "high" },
    });
    expect(usage?.cache.last.cacheRead).toBe(30_000);
    expect(usage?.media.dims?.[0]).toEqual({ width: 640, height: 480, mime: "image/png" });
    expect(usage?.prompt.source).toBe("estimated");
    expect(usage?.buckets).toHaveLength(1);
    expect(usage?.buckets[0]?.items[0]).toMatchObject({
      label: "src/app.ts",
      tokens: 8_000,
      ref: { kind: "part", messageID: "m1", partID: "p1", index: 2 },
    });
    expect(usage?.steps).toHaveLength(1);
    expect(usage?.compactionCount).toBe(2);
    expect(usage?.compacted).toBe(true);
  });

  test("tolera payloads inválidos o incompletos sin romper", () => {
    expect(toSessionContextUsage(null)).toBeNull();
    expect(toSessionContextUsage("x")).toBeNull();
    expect(toSessionContextUsage({})).toBeNull();
    const empty = toSessionContextUsage({ window: {} });
    expect(empty?.window.measured).toBe(0);
    expect(empty?.window.limit).toBe(0);
    expect(empty?.buckets).toEqual([]);
    expect(empty?.cache.last).toEqual({ input: 0, cacheRead: 0, cacheWrite: 0 });
  });
});

describe("toSessionContextRaw", () => {
  test("normaliza las partes del prompt y descarta inválidas", () => {
    const raw = toSessionContextRaw({
      sessionID: "s1",
      throughSeq: 12,
      source: "live",
      measuredPrompt: 42_000,
      model: { providerID: "anthropic", id: "claude" },
      parts: [
        {
          index: 0,
          slot: "system",
          wire: "system",
          role: "system",
          category: "baseline",
          title: "Sistema",
          chars: 20,
          tokens: 10,
          offsetTokens: 0,
          meta: "agente",
          text: "Eres un asistente.",
        },
        { index: 1, slot: "desconocido", role: "raro", title: "Sin campos" },
        { slot: "system" },
      ],
    });

    expect(raw).not.toBeNull();
    expect(raw?.source).toBe("live");
    expect(raw?.model).toEqual({ providerID: "anthropic", id: "claude" });
    expect(raw?.parts).toHaveLength(2);
    expect(raw?.parts[0]).toMatchObject({
      slot: "system",
      role: "system",
      title: "Sistema",
      tokens: 10,
      meta: "agente",
      text: "Eres un asistente.",
    });
    expect(raw?.parts[1]).toMatchObject({ slot: "messages", role: "user", category: "chat" });
    expect(toSessionContextRaw(undefined)).toBeNull();
  });
});

describe("contexto · derivados", () => {
  test("ratio de ventana, trigger y aviso cerca del trigger", () => {
    expect(contextWindowRatio(window)).toBeCloseTo(0.75);
    expect(contextTriggerRatio(window)).toBeCloseTo(0.8);
    expect(contextWindowRatio({ ...window, limit: 0 })).toBeNull();
    expect(contextTriggerRatio({ ...window, compactionTrigger: undefined })).toBeNull();

    // 150k >= 0.9 * 160k
    expect(contextNearCompaction(window)).toBe(true);
    expect(contextNearCompaction({ ...window, measured: 140_000 })).toBe(false);
    expect(contextNearCompaction({ ...window, compactionTrigger: undefined })).toBe(false);
  });

  test("ratio de caché y etiquetas de bucket", () => {
    expect(contextCacheRatio({ input: 10, cacheRead: 30, cacheWrite: 0 })).toBeCloseTo(0.75);
    expect(contextCacheRatio({ input: 0, cacheRead: 0, cacheWrite: 0 })).toBeNull();
    expect(contextBucketLabel("files")).toBe("Ficheros");
    expect(contextBucketLabel("nuevo_bucket")).toBe("nuevo_bucket");
  });

  test("agrupa el prompt crudo por slot/rol conservando orden y suma tokens", () => {
    const parts: ContextRawPart[] = [
      {
        index: 0,
        slot: "system",
        wire: "system",
        role: "system",
        category: "baseline",
        title: "A",
        chars: 10,
        tokens: 5,
        offsetTokens: 0,
      },
      {
        index: 1,
        slot: "messages",
        wire: "messages",
        role: "user",
        category: "chat",
        title: "B",
        chars: 10,
        tokens: 7,
        offsetTokens: 5,
      },
      {
        index: 2,
        slot: "messages",
        wire: "messages",
        role: "user",
        category: "chat",
        title: "C",
        chars: 10,
        tokens: 3,
        offsetTokens: 12,
      },
    ];
    const groups = groupContextRawParts(parts);
    expect(groups).toHaveLength(2);
    expect(groups[0]).toMatchObject({ slot: "system", role: "system", tokens: 5 });
    expect(groups[1]).toMatchObject({ slot: "messages", role: "user", tokens: 10 });
    expect(groups[1]?.parts.map((part) => part.title)).toEqual(["B", "C"]);
  });

  test("recorta textos enormes antes de pintarlos", () => {
    expect(clipContextText("corto", 10)).toEqual({
      text: "corto",
      truncated: false,
      totalChars: 5,
    });
    const clipped = clipContextText("x".repeat(3000), 2000);
    expect(clipped.truncated).toBe(true);
    expect(clipped.text).toHaveLength(2000);
    expect(clipped.totalChars).toBe(3000);
  });
});
