import { vi } from "vitest";
import type { Workspace } from "../types";
import type { SessionContextRaw, SessionContextUsage } from "../domain/chat/context";
import type { AgentForm } from "../domain/chat/forms";
import type { GoalDecisionRequest, GoalDecisionResult } from "../domain/chat/goals";
import type { InboxDelivery, QueuedMessage } from "../domain/chat/inbox";
import type { SessionLogLine } from "../domain/chat/logs";
import type { McpServerStatus } from "../domain/chat/mcp";
import type { SessionAsset, SessionAssetListInput, SessionAssetPage } from "../domain/chat/media";
import type { PermissionRequest } from "../domain/chat/permissions";
import type { SessionLogStreamInput } from "../domain/repositories/ChatGateway";
import type { SessionTransfer } from "../domain/chat/transfer";
import type { UsageLimits, WorkspaceStats } from "../domain/chat/usage";
import type { TerminalInfo } from "../domain/terminal/terminals";
import type {
  TerminalChannel,
  TerminalConnectInput,
  TerminalGateway,
  TerminalHandlers,
} from "../domain/repositories/TerminalGateway";
import type {
  NotificationGateway,
  NotificationInput,
  NotificationPermission,
} from "../domain/repositories/NotificationGateway";
import type { SaveSessionFileResult, SessionFiles } from "../domain/repositories/SessionFiles";
import type { GitGateway } from "../domain/repositories/GitGateway";
import type { PullRequestGateway } from "../domain/repositories/PullRequestGateway";
import type { IssueGateway } from "../domain/repositories/IssueGateway";
import type { GitHubIssue } from "../domain/features/issue";
import type { PreviewGateway } from "../domain/repositories/PreviewGateway";
import type { PreviewProbe } from "../domain/preview/preview";
import type { PreviewProxySession } from "../domain/preview/element";
import type { Preferences } from "../domain/repositories/Preferences";
import type { GitCommit, GitFileEntry, GitMergeResult, GitStatus } from "../domain/workspace/git";
import type { GhStatus, PullRequestCheck, PullRequestInfo } from "../domain/workspace/pullRequest";
import { toServerEvent } from "../data/opencodePayloads";

/** Workspace mínimo para tests. */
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

export type FakeEvent = { type: string; data?: Record<string, unknown> };

async function* narrowEvents(events: AsyncIterable<FakeEvent>) {
  for await (const event of events) yield toServerEvent(event);
}

/** Hub de eventos SSE: cada suscripción tiene su cola; el test empuja a las activas. */
export function makeEventHub() {
  type Subscriber = { push: (event: FakeEvent) => void; finish: () => void };
  const subscribers = new Set<Subscriber>();

  return {
    subscribe(options?: { signal?: AbortSignal }) {
      const queue: FakeEvent[] = [];
      let notify: (() => void) | null = null;
      let done = false;
      const subscriber: Subscriber = {
        push(event) {
          if (done) return;
          queue.push(event);
          notify?.();
        },
        finish() {
          done = true;
          notify?.();
        },
      };
      subscribers.add(subscriber);
      options?.signal?.addEventListener("abort", () => {
        subscriber.finish();
        subscribers.delete(subscriber);
      });
      return {
        async *[Symbol.asyncIterator]() {
          for (;;) {
            if (done) return;
            if (queue.length > 0) {
              yield queue.shift() as FakeEvent;
              continue;
            }
            await new Promise<void>((resolve) => {
              notify = resolve;
            });
            notify = null;
          }
        },
      };
    },
    push(event: FakeEvent) {
      for (const subscriber of subscribers) subscriber.push(event);
    },
    get active() {
      return subscribers.size;
    },
  };
}

export type FakeClientOptions = {
  messages?: unknown[];
  /** Mensajes por sesión; tiene prioridad sobre `messages`. */
  messagesBySession?: Record<string, unknown[]>;
  /** Cursor que devuelve `message.list`; permite probar la carga incremental. */
  messageCursor?: { previous?: string | null; next?: string | null };
  models?: unknown[];
  agents?: unknown[];
  commands?: unknown[];
  skillsCatalog?: unknown[];
  defaultModel?: { providerID: string; id: string } | null;
  branch?: string | null;
  sessions?: unknown[];
  stats?: WorkspaceStats | null;
  permissions?: PermissionRequest[];
  forms?: AgentForm[];
  /** Pendientes de `session.inbox.list` al abrir el fake. */
  inbox?: QueuedMessage[];
  inboxListError?: unknown;
  inboxUpdateError?: unknown;
  inboxCancelError?: unknown;
  /** Resultado explícito de `session.prompt`; por defecto solo con `delivery`. */
  promptResult?: QueuedMessage | null;
  sessionDiff?: unknown[];
  /** Diff por sesión; tiene prioridad sobre `sessionDiff`. */
  sessionDiffs?: Record<string, unknown[]>;
  vcsStatus?: unknown[];
  vcsDiff?: unknown[];
  fileEntries?: Record<string, unknown[]>;
  fileResults?: unknown[];
  fileFindError?: unknown;
  fileContents?: Record<string, unknown>;
  /** Assets de sesión que devuelve `asset.list` por defecto. */
  assets?: SessionAsset[];
  /** Página personalizada de assets (permite probar cursor, filtros y errores). */
  assetPage?: (input: SessionAssetListInput) => SessionAssetPage | Promise<SessionAssetPage>;
  assetListError?: unknown;
  /** Contenido binario por `blobID` para `asset.content`. */
  assetContents?: Record<string, Uint8Array>;
  assetContentError?: unknown;
  exportTransfer?: SessionTransfer;
  exportError?: unknown;
  importError?: unknown;
  forkError?: unknown;
  /** Corte de revert ya marcado al abrir la sesión (lo devuelve `session.get`). */
  revertMessageID?: string | null;
  revertStageError?: unknown;
  revertClearError?: unknown;
  revertCommitError?: unknown;
  mcpServers?: McpServerStatus[];
  /** Límites del proveedor que devuelve `usage.limits`. */
  usageLimits?: UsageLimits | null;
  /** Modelos con capacidad de decisión para el objetivo de sesión. */
  decisionModels?: unknown[];
  /** Resultados de `generate.decisions`; se consumen en orden. */
  decisionResults?: GoalDecisionResult[];
  decisionError?: unknown;
  /** Texto que devuelve `generate.text`. */
  generatedText?: string;
  generatedTextError?: unknown;
  /** Coste acumulado que devuelve `session.get`. */
  sessionCost?: number;
  /** Proyectos de opencode que devuelve `project.list`. */
  projects?: Array<{ id: string; canonical: string }>;
  /** Datos extra de `session.get` por sesión (coste, tokens, outcome, proyecto). */
  runInfo?: Record<
    string,
    {
      projectID?: string;
      cost?: number;
      tokens?: { input: number; output: number };
      outcome?: string;
    }
  >;
  /** Falla la creación del worktree cuyo nombre coincida. */
  worktreeError?: { name?: string; error: unknown };
  /** Uso de contexto que devuelve `session.contextUsage`; si falta, uno válido. */
  contextUsage?: SessionContextUsage | null;
  /** Fuerza el error del endpoint de uso de contexto (servidor antiguo). */
  contextUsageError?: unknown;
  /** Prompt crudo que devuelve `session.contextRaw`; si falta, uno válido. */
  contextRaw?: SessionContextRaw | null;
  /** Fuerza el error del endpoint de prompt crudo. */
  contextRawError?: unknown;
  /** Líneas ya estrechadas que devuelve `session.log` por sesión. */
  sessionLogs?: Record<string, SessionLogLine[]>;
  /** Stream de logs a medida; tiene prioridad sobre `sessionLogs`. */
  sessionLogStream?: (input: SessionLogStreamInput) => AsyncIterable<SessionLogLine>;
};

/**
 * Cliente opencode fake con la superficie que usa Chat.
 * `hub` permite empujar eventos de streaming; `calls` registra las invocaciones.
 */
export function makeFakeClient(options: FakeClientOptions = {}) {
  const hub = makeEventHub();
  let sessionCounter = 0;
  const messages = options.messages ?? [];
  const models = options.models ?? [
    {
      providerID: "anthropic",
      id: "claude",
      name: "Claude",
      enabled: true,
      type: "chat",
      variants: [{ id: "high" }],
    },
    { providerID: "openai", id: "gpt", name: "GPT", enabled: true, type: "chat", variants: [] },
  ];
  const agents = options.agents ?? [
    { id: "build", name: "Build", hidden: false, mode: "primary" },
    { id: "plan", name: "Plan", hidden: false, mode: "primary" },
  ];
  const decisionModels = options.decisionModels ?? [
    {
      providerID: "opencode",
      id: "jev-1.13-free",
      name: "Jev",
      enabled: true,
      type: "decision",
      variants: [],
    },
  ];
  const decisions = [...(options.decisionResults ?? [])];
  const defaultDecision: GoalDecisionResult = {
    verdict: "continue",
    confidence: 0.8,
    cost: 0.001,
    tokens: { input: 10, output: 4 },
    error: null,
  };
  // Lista de sesiones viva: renombrar y eliminar se reflejan en el siguiente list.
  let sessionList = (options.sessions ?? []).map((item) => ({
    ...(item as Record<string, unknown>),
  }));
  const isArchivedSession = (session: unknown): boolean => {
    if (!session || typeof session !== "object") return false;
    const record = session as Record<string, unknown>;
    if (record.archived === true) return true;
    const time = record.time;
    if (!time || typeof time !== "object") return false;
    return (time as Record<string, unknown>).archived !== undefined;
  };
  // Sesiones creadas por el cliente, con el input original para inspecciones.
  const createdSessions: Array<{ id: string; input?: unknown }> = [];
  let inboxCounter = 1;
  let stagedRevert = options.revertMessageID ?? null;
  let worktrees: Array<{ directory: string }> = [];
  const projects = options.projects ?? [{ id: "p1", canonical: "/tmp/demo" }];

  const client = {
    session: {
      list: vi.fn(async (input?: { archived?: boolean }) => {
        // El servidor real filtra por `archived`; el fake refleja ese contrato.
        const archived = input?.archived ?? false;
        const data = sessionList.filter((session) => isArchivedSession(session) === archived);
        return { data };
      }),
      update: vi.fn(async (input: { sessionID: string; title?: string; archived?: boolean }) => {
        sessionList = sessionList.map((session) => {
          if (session.id !== input.sessionID) return session;
          const time = { ...((session.time as object | undefined) ?? {}) } as Record<
            string,
            unknown
          >;
          if (input.archived === true) time.archived = 2;
          if (input.archived === false) delete time.archived;
          return {
            ...session,
            ...(input.title !== undefined ? { title: input.title } : {}),
            time: { ...time, updated: 2 },
          };
        });
      }),
      remove: vi.fn(async (input: { sessionID: string }) => {
        sessionList = sessionList.filter((session) => session.id !== input.sessionID);
      }),
      create: vi.fn(
        async (input?: {
          location?: { directory: string };
          title?: string;
          agent?: string | null;
          model?: unknown;
          metadata?: Record<string, unknown>;
        }) => {
          const id = `s${++sessionCounter}`;
          createdSessions.push({ id, input });
          return { id };
        },
      ),
      export: vi.fn(async (input: { sessionID: string; sanitize?: boolean }) => {
        if (options.exportError) throw options.exportError;
        if (options.exportTransfer) return options.exportTransfer;
        const source = sessionList.find((session) => session.id === input.sessionID);
        return {
          info: {
            id: input.sessionID,
            title: (source?.title as string | undefined) ?? "Sesión",
            location: { directory: "/tmp/demo" },
          },
          messages: [],
        };
      }),
      import: vi.fn(async (input: { info: { id: string; title?: string } }) => {
        if (options.importError) throw options.importError;
        sessionList = [
          ...sessionList,
          {
            id: input.info.id,
            title: input.info.title,
            cost: 0,
            time: { created: 5, updated: 5 },
          },
        ];
        return { id: input.info.id };
      }),
      fork: vi.fn(async (input: { sessionID: string; before?: string }) => {
        if (options.forkError) throw options.forkError;
        const id = `fork${++sessionCounter}`;
        const source = sessionList.find((session) => session.id === input.sessionID);
        sessionList = [
          ...sessionList,
          {
            id,
            title: `${(source?.title as string | undefined) ?? "Sesión"} (fork)`,
            cost: 0,
            time: { created: 6, updated: 6 },
          },
        ];
        return { id };
      }),
      revert: {
        stage: vi.fn(async (input: { sessionID: string; messageID: string; files?: boolean }) => {
          if (options.revertStageError !== undefined) throw options.revertStageError;
          stagedRevert = input.messageID;
          return { messageID: input.messageID };
        }),
        clear: vi.fn(async (_input: { sessionID: string }) => {
          if (options.revertClearError !== undefined) throw options.revertClearError;
          stagedRevert = null;
        }),
        commit: vi.fn(async (_input: { sessionID: string }) => {
          if (options.revertCommitError !== undefined) throw options.revertCommitError;
          stagedRevert = null;
        }),
      },
      prompt: vi.fn(
        async (input: {
          sessionID: string;
          text: string;
          skills?: { id: string }[];
          delivery?: InboxDelivery;
        }) => {
          if (options.promptResult !== undefined) return options.promptResult;
          if (input.delivery) {
            return {
              id: `msg_inbox_${inboxCounter++}`,
              text: input.text,
              delivery: input.delivery,
            } satisfies QueuedMessage;
          }
          return null;
        },
      ),
      command: vi.fn(async () => undefined),
      interrupt: vi.fn(async () => undefined),
      switchModel: vi.fn(async () => undefined),
      switchAgent: vi.fn(async () => undefined),
      get: vi.fn(async (input?: { sessionID?: string }) => {
        const info = input?.sessionID ? options.runInfo?.[input.sessionID] : undefined;
        if (!info && options.sessionCost === undefined && !stagedRevert) return null;
        return {
          projectID: info?.projectID ?? projects[0]?.id,
          cost: info?.cost ?? options.sessionCost ?? 0,
          tokens: info?.tokens ?? { input: 0, output: 0 },
          outcome: info?.outcome ?? null,
          revertMessageID: stagedRevert,
        };
      }),
      diff: vi.fn(async (input?: { sessionID?: string }) => ({
        data:
          (input?.sessionID ? options.sessionDiffs?.[input.sessionID] : undefined) ??
          options.sessionDiff ??
          [],
      })),
      stats: vi.fn(async () => ({ data: options.stats ?? null })),
      contextUsage: vi.fn(async () => {
        if (options.contextUsageError !== undefined) throw options.contextUsageError;
        return options.contextUsage === undefined ? makeContextUsage() : options.contextUsage;
      }),
      contextRaw: vi.fn(async () => {
        if (options.contextRawError !== undefined) throw options.contextRawError;
        return options.contextRaw === undefined ? makeContextRaw() : options.contextRaw;
      }),
      log: vi.fn((input: SessionLogStreamInput) => {
        if (options.sessionLogStream) return options.sessionLogStream(input);
        const lines = options.sessionLogs?.[input.sessionID] ?? [];
        return (async function* () {
          for (const line of lines) {
            if (input.signal?.aborted) return;
            yield line;
          }
        })();
      }),
    },
    message: {
      list: vi.fn(async (input?: { sessionID?: string }) => ({
        data:
          (input?.sessionID ? options.messagesBySession?.[input.sessionID] : undefined) ?? messages,
        ...(options.messageCursor ? { cursor: options.messageCursor } : {}),
      })),
    },
    project: {
      list: vi.fn(async () => ({ data: projects })),
    },
    worktree: {
      list: vi.fn(async () => ({ data: worktrees })),
      create: vi.fn(async (input: { projectID: string; directory?: string; name?: string }) => {
        if (options.worktreeError && options.worktreeError.name === input.name) {
          throw options.worktreeError.error;
        }
        const directory = input.directory
          ? `${input.directory.replace(/\/$/, "")}/${input.name ?? `wt${worktrees.length + 1}`}`
          : `/tmp/opencode-wt/${input.name ?? `wt${worktrees.length + 1}`}`;
        worktrees = [...worktrees, { directory }];
        return { directory };
      }),
      remove: vi.fn(async (input: { directory: string }) => {
        worktrees = worktrees.filter((item) => item.directory !== input.directory);
      }),
    },
    model: {
      list: vi.fn(async () => ({ data: [...models, ...decisionModels] })),
      default: vi.fn(async () =>
        options.defaultModel === null
          ? null
          : { data: options.defaultModel ?? { providerID: "anthropic", id: "claude" } },
      ),
    },
    agent: {
      list: vi.fn(async () => ({ data: agents })),
    },
    command: {
      list: vi.fn(async () => ({ data: options.commands ?? [] })),
    },
    skill: {
      list: vi.fn(async () => ({ data: options.skillsCatalog ?? [] })),
    },
    vcs: {
      get: vi.fn(async () => ({ data: { branch: { current: options.branch ?? null } } })),
      status: vi.fn(async () => ({ data: options.vcsStatus ?? [] })),
      diff: vi.fn(async () => ({ data: options.vcsDiff ?? [] })),
    },
    file: {
      list: vi.fn(async (input?: { path?: string }) => ({
        data: options.fileEntries?.[input?.path ?? ""] ?? [],
      })),
      find: vi.fn(async (_input: { query: string; type?: string; limit?: number }) => {
        if (options.fileFindError !== undefined) throw options.fileFindError;
        return { data: options.fileResults ?? [] };
      }),
      read: vi.fn(async (input: { path: string }) => ({
        data: options.fileContents?.[input.path] ?? "",
      })),
    },
    asset: {
      list: vi.fn(async (input: SessionAssetListInput): Promise<SessionAssetPage> => {
        if (options.assetListError) throw options.assetListError;
        if (options.assetPage) return options.assetPage(input);
        return { data: options.assets ?? [], nextCursor: null, counts: null };
      }),
      content: vi.fn(async (input: { blobID: string }): Promise<Uint8Array> => {
        if (options.assetContentError) throw options.assetContentError;
        return options.assetContents?.[input.blobID] ?? new Uint8Array();
      }),
    },
    event: {
      subscribe: vi.fn((opts?: { signal?: AbortSignal }) => narrowEvents(hub.subscribe(opts))),
    },
    location: { reload: vi.fn(async () => undefined) },
    mcp: {
      list: vi.fn(async () => ({ data: options.mcpServers ?? [] })),
      add: vi.fn(async () => undefined),
      remove: vi.fn(async () => undefined),
      connect: vi.fn(async () => undefined),
      disconnect: vi.fn(async () => undefined),
    },
    usage: { limits: vi.fn(async () => ({ data: options.usageLimits ?? null })) },
    permission: {
      list: vi.fn(async () => ({ data: options.permissions ?? [] })),
      reply: vi.fn(async () => undefined),
    },
    inbox: {
      list: vi.fn(async () => {
        if (options.inboxListError !== undefined) throw options.inboxListError;
        return [...(options.inbox ?? [])];
      }),
      cancel: vi.fn(async (_input: { sessionID: string; inboxID: string }) => {
        if (options.inboxCancelError !== undefined) throw options.inboxCancelError;
      }),
      update: vi.fn(
        async (_input: { sessionID: string; inboxID: string; delivery: InboxDelivery }) => {
          if (options.inboxUpdateError !== undefined) throw options.inboxUpdateError;
        },
      ),
    },
    form: {
      list: vi.fn(async () => ({ data: options.forms ?? [] })),
      reply: vi.fn(async () => undefined),
      cancel: vi.fn(async () => undefined),
    },
    generate: {
      decisions: vi.fn(async (_input: GoalDecisionRequest) => {
        if (options.decisionError) throw options.decisionError;
        const next = decisions.shift() ?? defaultDecision;
        return { data: next };
      }),
      text: vi.fn(async (_input: { prompt: string }) => {
        if (options.generatedTextError) throw options.generatedTextError;
        return { text: options.generatedText ?? "feat: mensaje sugerido" };
      }),
    },
  };

  return {
    client,
    hub,
    createdSessions,
    get worktrees() {
      return worktrees;
    },
  };
}

/** Gateway de notificaciones fake: registra avisos y permite fijar el permiso. */ export function makeNotificationGateway(
  permission: NotificationPermission = "granted",
) {
  return {
    requestPermission: vi.fn(async (): Promise<NotificationPermission> => permission),
    notify: vi.fn(async (_input: NotificationInput) => undefined),
  } satisfies NotificationGateway;
}

/**
 * Ficheros de sesión fake: el diálogo devuelve lo que fije el test y las
 * escrituras quedan registradas para inspeccionar el JSON.
 */
export function makeSessionFiles(
  options: {
    file?: { path: string; contents: string } | null;
    saved?: SaveSessionFileResult["status"];
  } = {},
): SessionFiles & {
  saved: string[];
  saves: Array<{
    suggestedName: string;
    contents: string;
    format?: string;
    overwrite?: boolean;
  }>;
  setResult: (status: SaveSessionFileResult["status"]) => void;
  save: ReturnType<typeof vi.fn>;
  open: ReturnType<typeof vi.fn>;
} {
  let result = options.saved ?? "saved";
  const saved: string[] = [];
  const saves: Array<{
    suggestedName: string;
    contents: string;
    format?: string;
    overwrite?: boolean;
  }> = [];
  return {
    saved,
    saves,
    setResult(status) {
      result = status;
    },
    save: vi.fn(
      async (input: {
        suggestedName: string;
        contents: string;
        format?: string;
        overwrite?: boolean;
      }) => {
        saves.push(input);
        if (result === "cancelled") return { status: "cancelled" } as SaveSessionFileResult;
        if (result === "exists" && !input.overwrite) {
          return { status: "exists", path: "/tmp/sesion.json" } as SaveSessionFileResult;
        }
        saved.push(input.contents);
        return { status: "saved", path: "/tmp/sesion.json" } as SaveSessionFileResult;
      },
    ),
    open: vi.fn(async () => options.file ?? null),
  };
}

/** Info de PTY para tests, con valores razonables. */
export function makeTerminalInfo(overrides: Partial<TerminalInfo> = {}): TerminalInfo {
  return {
    id: "pty_1",
    title: "Terminal 1",
    status: "running",
    cwd: "/tmp/demo",
    pid: 1001,
    ...overrides,
  };
}

/**
 * Gateway de terminal fake y en memoria: sin WebSocket. Permite empujar salida,
 * confirmar cursores y simular caídas para probar la reconexión del dock.
 */
export function makeTerminalGateway(initial: TerminalInfo[] = []) {
  const infos = new Map(initial.map((info) => [info.id, { ...info }] as const));
  const connections = new Map<string, { handlers: TerminalHandlers; closed: boolean }>();
  const sent: Array<{ ptyID: string; data: string | Uint8Array }> = [];
  const cursors: Array<number | null | undefined> = [];
  let sequence = initial.length;
  let connectError: unknown = null;

  const list = vi.fn(async () => [...infos.values()].map((info) => ({ ...info })));
  const create = vi.fn(
    async (
      _location: { directory: string },
      input: { cwd: string; title?: string; command?: string; args?: string[] },
    ): Promise<TerminalInfo> => {
      sequence += 1;
      const info: TerminalInfo = {
        id: `pty_${sequence}`,
        title: input.title ?? `Terminal ${sequence}`,
        status: "running",
        cwd: input.cwd,
        pid: 1000 + sequence,
      };
      infos.set(info.id, info);
      return { ...info };
    },
  );
  const remove = vi.fn(async (_location: { directory: string }, ptyID: string) => {
    infos.delete(ptyID);
    connections.delete(ptyID);
  });
  const resize = vi.fn(async () => undefined);
  const connect = vi.fn(async (input: TerminalConnectInput): Promise<TerminalChannel> => {
    if (connectError) {
      const error = connectError;
      connectError = null;
      throw error;
    }
    if (!infos.has(input.ptyID)) throw new Error("PTY no encontrado");
    const record = { handlers: input.handlers, closed: false };
    connections.set(input.ptyID, record);
    cursors.push(input.cursor);
    return {
      send(data) {
        sent.push({ ptyID: input.ptyID, data });
      },
      close() {
        record.closed = true;
        connections.delete(input.ptyID);
      },
    };
  });

  const gateway: TerminalGateway = { list, create, remove, resize, connect };

  return {
    gateway,
    infos,
    connections,
    sent,
    cursors,
    list,
    create,
    remove,
    resize,
    connect,
    emit(ptyID: string, text: string, bytes = text.length) {
      connections.get(ptyID)?.handlers.onData({ text, bytes });
    },
    acknowledge(ptyID: string, cursor: number) {
      connections.get(ptyID)?.handlers.onCursor(cursor);
    },
    drop(ptyID: string, close = { code: 1006, reason: "conexión perdida" }) {
      const record = connections.get(ptyID);
      if (!record) return;
      record.closed = true;
      connections.delete(ptyID);
      record.handlers.onClose(close);
    },
    failNextConnect(error: unknown) {
      connectError = error;
    },
  };
}

/** Estado git razonable para tests; se sobrescribe lo que necesite cada caso. */
export function makeGitStatus(overrides: Partial<GitStatus> = {}): GitStatus {
  return {
    branch: "feat/git-y-pr",
    upstream: "origin/feat/git-y-pr",
    ahead: 0,
    behind: 0,
    remote: "git@github.com:acme/app.git",
    mainBranch: "main",
    files: [],
    ...overrides,
  };
}

export function makeGitFile(overrides: Partial<GitFileEntry> = {}): GitFileEntry {
  return {
    path: "src/a.ts",
    oldPath: null,
    status: "modified",
    index: "M",
    worktree: null,
    staged: true,
    additions: 2,
    deletions: 1,
    binary: false,
    ...overrides,
  };
}

/**
 * Gateway git fake y en memoria: el stage modifica el estado que devuelve y el
 * commit elimina lo preparado. Permite inyectar errores de hook o de push.
 */
export function makeGitGateway(
  options: {
    status?: GitStatus;
    stagedDiff?: string;
    commits?: GitCommit[];
    stageError?: unknown;
    commitError?: unknown;
    pushError?: unknown;
    diffError?: unknown;
    mergeResult?: GitMergeResult;
    mergeError?: unknown;
  } = {},
) {
  let current = options.status ?? makeGitStatus();
  const apply = (paths: string[], staged: boolean) => {
    current = {
      ...current,
      files: current.files.map((file) =>
        paths.includes(file.path)
          ? {
              ...file,
              staged,
              index: staged ? (file.index ?? "M") : null,
              status: staged && file.status === "untracked" ? "added" : file.status,
            }
          : file,
      ),
    };
    return current;
  };

  const status = vi.fn(async () => current);
  const stage = vi.fn(async (_projectPath: string, paths: string[]) => {
    if (options.stageError) throw options.stageError;
    return apply(paths, true);
  });
  const unstage = vi.fn(async (_projectPath: string, paths: string[]) => {
    if (options.stageError) throw options.stageError;
    return apply(paths, false);
  });
  const stagedDiff = vi.fn(async () => {
    if (options.diffError) throw options.diffError;
    return options.stagedDiff ?? "diff --git a/src/a.ts b/src/a.ts\n+linea\n";
  });
  const commit = vi.fn(async (_projectPath: string, _message: string) => {
    if (options.commitError) throw options.commitError;
    current = {
      ...current,
      files: current.files.filter((file) => !file.staged),
      ahead: current.ahead + 1,
    };
    return { oid: "abc1234567890" };
  });
  const push = vi.fn(
    async (
      _projectPath: string,
      input: { branch: string; setUpstream: boolean; remote?: string },
    ) => {
      if (options.pushError) throw options.pushError;
      const upstream = input.setUpstream
        ? `${input.remote ?? "origin"}/${input.branch}`
        : (current.upstream ?? `${input.remote ?? "origin"}/${input.branch}`);
      current = { ...current, upstream, ahead: 0, behind: 0 };
      return {
        branch: input.branch,
        remote: input.remote ?? "origin",
        upstream,
      };
    },
  );
  const commits = vi.fn(async () => options.commits ?? []);
  const mergeWorktree = vi.fn(async () => {
    if (options.mergeError) throw options.mergeError;
    return (
      options.mergeResult ?? {
        status: "merged" as const,
        files: 1,
        additions: 1,
        deletions: 0,
        conflicts: [],
        message: null,
      }
    );
  });

  const gateway: GitGateway = {
    status,
    stage,
    unstage,
    stagedDiff,
    commit,
    push,
    commits,
    mergeWorktree,
  };
  return {
    gateway,
    status,
    stage,
    unstage,
    stagedDiff,
    commit,
    push,
    commits,
    mergeWorktree,
    get current() {
      return current;
    },
    setStatus(next: GitStatus) {
      current = next;
    },
  };
}

/** Gateway de pull requests fake con estado de gh, PR y checks configurables. */
export function makePullRequestGateway(
  options: {
    ghStatus?: GhStatus;
    pr?: PullRequestInfo | null;
    checks?: PullRequestCheck[];
    viewError?: unknown;
    checksError?: unknown;
    createError?: unknown;
    createdUrl?: string;
  } = {},
) {
  const ghStatus: GhStatus = options.ghStatus ?? {
    installed: true,
    authenticated: true,
    version: "gh version 2.60.0",
    message: null,
    docsUrl: "https://cli.github.com/manual/gh_auth_login",
  };
  const status = vi.fn(async () => ghStatus);
  const view = vi.fn(async () => {
    if (options.viewError) throw options.viewError;
    return options.pr ?? null;
  });
  const checks = vi.fn(async () => {
    if (options.checksError) throw options.checksError;
    return options.checks ?? [];
  });
  const create = vi.fn(
    async (
      _projectPath: string,
      _input: { base: string; head: string; title: string; body: string },
    ) => {
      if (options.createError) throw options.createError;
      return { url: options.createdUrl ?? "https://github.com/acme/app/pull/12" };
    },
  );
  const gateway: PullRequestGateway = { status, view, checks, create };
  return { gateway, status, view, checks, create };
}

/** Gateway de issues fake: estado de gh y listas por búsqueda configurables. */
export function makeIssueGateway(
  options: {
    ghStatus?: GhStatus;
    issues?: GitHubIssue[];
    listError?: unknown;
  } = {},
) {
  const ghStatus: GhStatus = options.ghStatus ?? {
    installed: true,
    authenticated: true,
    version: "gh version 2.60.0",
    message: null,
    docsUrl: "https://cli.github.com/manual/gh_auth_login",
  };
  const status = vi.fn(async () => ghStatus);
  const list = vi.fn(
    async (_projectPath: string, _options?: { search?: string; limit?: number }) => {
      if (options.listError) throw options.listError;
      return options.issues ?? [];
    },
  );
  const gateway: IssueGateway = { status, list };
  return { gateway, status, list };
}

/** Preferencias en memoria para componentes que las reciben por props. */ export function makePreferences(
  initial: Record<string, string> = {},
) {
  const store = new Map(Object.entries(initial));
  const preferences: Preferences = {
    get: (key) => store.get(key) ?? null,
    set: (key, value) => {
      store.set(key, value);
    },
    remove: (key) => {
      store.delete(key);
    },
  };
  return { preferences, store };
}

/** Gateway de preview fake: devuelve sondeos en orden o el que fije el test. */
export function makePreviewGateway(
  options: {
    probes?: PreviewProbe[];
    probe?: (url: string) => PreviewProbe | Promise<PreviewProbe>;
    probeError?: unknown;
    openError?: unknown;
    startElementPicker?: (url: string, appOrigin: string) => Promise<PreviewProxySession>;
    stopElementPicker?: (token: string) => Promise<void>;
  } = {},
) {
  const queue = [...(options.probes ?? [])];
  const fallback: PreviewProbe = {
    ok: true,
    status: 200,
    title: "Demo",
    error: null,
    frameBlocked: false,
    verified: true,
  };
  const probe = vi.fn(async (url: string) => {
    if (options.probeError) throw options.probeError;
    if (options.probe) return options.probe(url);
    return queue.length > 0 ? (queue.shift() as PreviewProbe) : fallback;
  });
  const openExternal = vi.fn(async () => {
    if (options.openError) throw options.openError;
  });
  const startElementPicker = vi.fn(async (url: string, appOrigin: string) => {
    if (options.startElementPicker) return options.startElementPicker(url, appOrigin);
    return {
      baseUrl: "http://127.0.0.1:1/__ot__/enter?token=tok&to=/",
      token: "tok",
      proxyOrigin: "http://127.0.0.1:1",
      nonce: "nonce",
    } satisfies PreviewProxySession;
  });
  const stopElementPicker = vi.fn(async (token: string) => {
    if (options.stopElementPicker) return options.stopElementPicker(token);
  });
  const gateway: PreviewGateway = { probe, openExternal, startElementPicker, stopElementPicker };
  return { gateway, probe, openExternal, startElementPicker, stopElementPicker };
}

/** Confirmación fake que registra el mensaje y responde lo que fije el test. */
export function makeConfirmDialog(accepted = true) {
  const confirm = vi.fn(async (_message: string) => accepted);
  return { confirm };
}
