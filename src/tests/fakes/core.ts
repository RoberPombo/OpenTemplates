import type { Workspace } from "../../types";
import type { SessionContextRaw, SessionContextUsage } from "../../domain/chat/context";

export function makeWorkspace(overrides: Partial<Workspace> = {}): Workspace {
  return {
    id: "w1",
    name: "Demo",
    repoId: null,
    projectPath: "/tmp/demo",
    mode: "adhoc",
    branch: null,
    worktreePath: null,
    profileId: null,
    profileVersion: null,
    issue: null,
    mcpNames: [],
    disabledMcps: [],
    skills: [],
    disabledSkills: [],
    agents: [],
    commands: [],
    plugins: [],
    model: null,
    models: [],
    baseBranch: null,
    experimentalTodo: false,
    experimentalFullCodemode: false,
    experimentalSessionAsset: false,
    createdAt: 0,
    updatedAt: 0,
    missing: false,
    ...overrides,
  };
}

/** Uso de contexto válido por defecto para el fake del servidor. */
export function makeContextUsage(
  overrides: Partial<SessionContextUsage> = {},
): SessionContextUsage {
  return {
    sessionID: "s1",
    throughSeq: 12,
    compacted: false,
    compactionCount: 0,
    estimatedTotal: 42_000,
    window: {
      measured: 42_000,
      limit: 200_000,
      compactionTrigger: 160_000,
      reserve: 8_000,
      lastOutput: 500,
      lastReasoning: 100,
      model: { providerID: "anthropic", id: "claude" },
    },
    cache: {
      last: { input: 10_000, cacheRead: 30_000, cacheWrite: 2_000 },
      session: { input: 10_000, cacheRead: 30_000, cacheWrite: 2_000 },
      misses: 1,
    },
    media: { count: 2, bytes: 120_000 },
    prompt: {
      source: "live",
      system: [{ label: "Sistema", source: "agent", chars: 400, tokens: 300 }],
      tools: [{ label: "Tools", source: "mcp", chars: 800, tokens: 500 }],
    },
    buckets: [
      {
        id: "files",
        tokens: 12_000,
        count: 2,
        items: [
          { id: "files:0", label: "src/app.ts", tokens: 8_000, chars: 30_000 },
          { id: "files:1", label: "README.md", tokens: 4_000, chars: 15_000 },
        ],
      },
      {
        id: "chat",
        tokens: 30_000,
        count: 1,
        items: [{ id: "chat:0", label: "Conversación", tokens: 30_000, chars: 90_000 }],
      },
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
    ],
    ...overrides,
  };
}

/** Prompt crudo válido por defecto para el fake del servidor. */
export function makeContextRaw(overrides: Partial<SessionContextRaw> = {}): SessionContextRaw {
  return {
    sessionID: "s1",
    throughSeq: 12,
    source: "live",
    model: { providerID: "anthropic", id: "claude" },
    measuredPrompt: 42_000,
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
        text: "Eres un asistente de código.",
      },
      {
        index: 1,
        slot: "messages",
        wire: "messages",
        role: "user",
        category: "chat",
        title: "Petición del usuario",
        chars: 15,
        tokens: 8,
        offsetTokens: 10,
        text: "Revisa el inspector.",
      },
    ],
    ...overrides,
  };
}
