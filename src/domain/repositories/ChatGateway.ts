/**
 * Puerto del servidor opencode de un workspace: superficie estructural que
 * consumen Chat, Inspector y SettingsDialog. El adaptador en `data/` envuelve
 * el cliente HTTP real; aquí no hay tipos del SDK.
 *
 * `ChatGateway` modela el transporte crudo y deja los payloads en `unknown` a
 * propósito. `ChatServer` es la vista estrechada que produce el adaptador
 * opencode: los payloads que consume la presentación llegan ya mapeados a
 * tipos del dominio, sin casts en los componentes. Los datos opacos (eventos,
 * configuración MCP) siguen en `unknown`.
 */
import type { ChatCommand, ChatSkill } from "../chat/commands";
import type { SessionContextRaw, SessionContextUsage } from "../chat/context";
import type { AgentForm, FormAnswer } from "../chat/forms";
import type { GoalDecisionRequest, GoalDecisionResult } from "../chat/goals";
import type { InboxDelivery, QueuedMessage } from "../chat/inbox";
import type { SessionLogLine } from "../chat/logs";
import type { SessionAsset, SessionAssetListInput, SessionAssetPage } from "../chat/media";
import type { RawSessionMessage } from "../chat/messages";
import type { PermissionDecision, PermissionRequest } from "../chat/permissions";
import type { RevertInfo } from "../chat/revert";
import type { CatalogAgent, CatalogModel } from "../chat/selection";
import type { RawSessionSummary } from "../chat/sessions";
import type {
  SessionTransfer,
  SessionTransferInfo,
  SessionTransferMessage,
} from "../chat/transfer";
import type { UsageLimits, UsageStatsInput, WorkspaceStats } from "../chat/usage";
import type { McpServerStatus } from "../chat/mcp";
import type {
  FileChange,
  FileChangeSummary,
  FileContent,
  FileTreeEntry,
} from "../workspace/changes";

export type ServerLocation = { directory: string };

/** Petición de `generate.text`; el modelo es opcional y lo resuelve el servidor. */
export type GenerateTextRequest = {
  prompt: string;
  model?: { providerID: string; id: string; variant?: string } | null;
};

/** Proyecto de opencode: el canonical es el checkout principal del repo. */
export type ProjectRef = { id: string; canonical: string };

/** Datos de una sesión que necesita el seguimiento de carreras. */
export type SessionRunInfo = {
  projectID?: string;
  cost: number;
  tokens: { input: number; output: number };
  /** `succeeded`/`failed`/`interrupted` cuando el servidor ya cerró el turno. */
  outcome?: string | null;
  idle?: boolean;
  /** Agente con el que corre la sesión. */
  agent?: string | null;
  /** Anotaciones de la sesión; incluye `opentemplates.profile`. */
  metadata?: Record<string, unknown> | string | null;
  /** Corte de revert activo (`session.revert.staged`) o `null`. */
  revertMessageID?: string | null;
};

export type WorktreeCreateInput = {
  projectID: string;
  /** Referencia base que se comprueba en el worktree. */
  branch?: string;
  /** Carpeta padre; el servidor crea `directory/name`. */
  directory?: string;
  name?: string;
};

/** Evento SSE crudo del servidor. */
export type ChatGatewayEvent = { type: string; data?: unknown };

/**
 * Cursores de página de `message.list`. El de `next` apunta al último mensaje
 * entregado y pide los posteriores; el servidor lo genera con el orden usado.
 */
export type MessagePageCursor = {
  previous?: string | null;
  next?: string | null;
};

export type MessagePage = {
  data: unknown[];
  cursor?: MessagePageCursor;
};

export type SessionLogStreamInput = {
  sessionID: string;
  /** Secuencia durable desde la que continuar; la usa la reconexión. */
  after?: number;
  follow?: boolean;
  /** Cancela el stream (desmontaje, cambio de sesión o pausa). */
  signal?: AbortSignal;
};

/**
 * Evento ya estrechado por el adaptador para la presentación. Los eventos de
 * permisos y formularios traen su payload mapeado; el resto conserva `data`
 * opaco para el reducer de streaming.
 */
export type ChatServerEvent = ChatGatewayEvent & {
  permission?: PermissionRequest;
  permissionReply?: { sessionID: string; requestID: string };
  form?: AgentForm;
  formSettled?: { sessionID: string; formID: string };
  mcp?: { server: string };
  sessionAsset?: { action: "added" | "updated"; asset: SessionAsset };
  sessionAssetRemoved?: { sessionID: string; assetID: string };
  inboxEnqueued?: { sessionID: string; item: QueuedMessage };
  inboxRemoved?: { sessionID: string; id: string };
  inboxDelivery?: { sessionID: string; id: string; delivery: InboxDelivery };
  revertStaged?: { sessionID: string; messageID: string };
  revertCleared?: { sessionID: string };
  revertCommitted?: { sessionID: string; to?: string };
};

export interface ChatGateway {
  session: {
    list(input: {
      directory: string;
      limit?: number;
      search?: string;
      /** `true` lista solo archivadas; `false` (por defecto) excluye archivadas. */
      archived?: boolean;
    }): Promise<{ data: unknown[] }>;
    update(input: {
      sessionID: string;
      title?: string;
      /** Archivar (`true`) o restaurar (`false`); no cambia la sesión activa. */
      archived?: boolean;
    }): Promise<unknown>;
    remove(input: { sessionID: string }): Promise<unknown>;
    create(input: {
      location: ServerLocation;
      title?: string;
      agent?: string | null;
      model?: { id: string; providerID: string; variant?: string } | null;
      /** Sesión padre cuando la nueva sesión es hija de una delegación. */
      parentID?: string;
      /** Anotaciones duraderas de la sesión (perfil con el que se creó). */
      metadata?: Record<string, unknown>;
    }): Promise<{ id: string }>;
    get(input: { sessionID: string }): Promise<{
      cost?: number;
      projectID?: string;
      tokens?: { input?: number; output?: number };
      outcome?: string | null;
      agent?: string | null;
      metadata?: Record<string, unknown> | string | null;
      revertMessageID?: string | null;
    } | null>;
    diff(input: {
      sessionID: string;
      from?: string;
      to?: string;
      context?: number;
    }): Promise<{ data: unknown[] }>;
    stats(input?: UsageStatsInput): Promise<unknown>;
    export(input: { sessionID: string; sanitize?: boolean }): Promise<unknown>;
    import(input: {
      info: unknown;
      messages: unknown[];
      location: ServerLocation;
    }): Promise<unknown>;
    fork(input: { sessionID: string; before?: string }): Promise<{ id: string }>;
    revert: {
      /** Marca un corte de rebobinado; `files: false` no toca el checkout. */
      stage(input: { sessionID: string; messageID: string; files?: boolean }): Promise<unknown>;
      clear(input: { sessionID: string }): Promise<unknown>;
      commit(input: { sessionID: string }): Promise<unknown>;
    };
    prompt(input: {
      sessionID: string;
      text: string;
      skills?: { id: string }[];
      delivery?: InboxDelivery;
    }): Promise<unknown>;
    command(input: {
      sessionID: string;
      name: string;
      text: string;
      skills?: { id: string }[];
      delivery?: InboxDelivery;
    }): Promise<unknown>;
    interrupt(input: { sessionID: string }): Promise<unknown>;
    switchModel(input: {
      sessionID: string;
      model: { id: string; providerID: string; variant?: string };
    }): Promise<unknown>;
    switchAgent(input: { sessionID: string; agent: string }): Promise<unknown>;
    /** Desglose real de la ventana de contexto (requiere opencode 2.6+). */
    contextUsage(input: {
      sessionID: string;
      topItems?: number;
      includeText?: boolean;
    }): Promise<unknown>;
    /** Prompt real enviado al modelo; `includePrompt` añade los textos. */
    contextRaw(input: { sessionID: string; includePrompt?: boolean }): Promise<unknown>;
    log(input: SessionLogStreamInput): AsyncIterable<unknown>;
  };
  message: {
    list(input: {
      sessionID: string;
      limit?: number;
      order?: "asc" | "desc";
      /** No se combina con `order`; el cursor ya codifica el orden. */
      cursor?: string;
    }): Promise<MessagePage>;
  };
  project: {
    list(): Promise<{ data: unknown[] }>;
  };
  worktree: {
    list(input: { projectID: string }): Promise<{ data: unknown[] }>;
    create(input: WorktreeCreateInput): Promise<{ directory: string }>;
    remove(input: { projectID: string; directory: string; force: boolean }): Promise<void>;
  };
  model: {
    list(input: { location: ServerLocation; types?: string[] }): Promise<{ data: unknown[] }>;
    default(input: {
      location: ServerLocation;
    }): Promise<{ data: { providerID: string; id: string } | null }>;
  };
  agent: {
    list(input: { location: ServerLocation }): Promise<{ data: unknown[] }>;
  };
  command: {
    list(input: { location: ServerLocation }): Promise<{ data: unknown[] }>;
  };
  skill: {
    list(input: { location: ServerLocation }): Promise<{ data: unknown[] }>;
  };
  vcs: {
    get(input: {
      location: ServerLocation;
    }): Promise<{ data: { branch: { current?: string | null } } }>;
    status(input: { location: ServerLocation }): Promise<{ data: unknown[] }>;
    diff(input: {
      location: ServerLocation;
      mode: "working" | "branch" | "committed";
      base?: string;
      context?: number;
      untracked?: "files" | "folders";
    }): Promise<{ data: unknown[] }>;
  };
  file: {
    list(input: { location?: ServerLocation; path?: string }): Promise<{ data: unknown[] }>;
    find(input: {
      location?: ServerLocation;
      query: string;
      type?: "file" | "directory";
      limit?: number;
    }): Promise<{ data: unknown[] }>;
    read(input: { location?: ServerLocation; path: string }): Promise<{ data: unknown }>;
  };
  /** Assets de sesión (`experimental.session.asset`) y su contenido binario. */
  asset: {
    list(input: SessionAssetListInput): Promise<unknown>;
    content(input: { blobID: string }): Promise<Uint8Array>;
  };
  usage: {
    limits(): Promise<{ data: unknown }>;
  };
  permission: {
    list(input: { sessionID: string }): Promise<{ data: unknown[] }>;
    reply(input: {
      sessionID: string;
      requestID: string;
      decision: PermissionDecision;
      message?: string;
    }): Promise<unknown>;
  };
  /** Mensajes pendientes del agente (`session.inbox.*`, opencode 2.6+). */
  inbox: {
    list(input: { sessionID: string }): Promise<unknown>;
    cancel(input: { sessionID: string; inboxID: string }): Promise<unknown>;
    update(input: {
      sessionID: string;
      inboxID: string;
      delivery: InboxDelivery;
    }): Promise<unknown>;
  };
  form: {
    list(input: { sessionID: string }): Promise<{ data: unknown[] }>;
    reply(input: { sessionID: string; formID: string; answer: FormAnswer }): Promise<unknown>;
    cancel(input: { sessionID: string; formID: string; message?: string }): Promise<unknown>;
  };
  mcp: {
    list(input: { location: ServerLocation }): Promise<{ data: McpServerStatus[] }>;
    add(input: { server: string; config: unknown; location: ServerLocation }): Promise<unknown>;
    remove(input: { server: string; location: ServerLocation }): Promise<unknown>;
    /** Reconecta en caliente sin reescribir la config ni recargar la location. */
    connect(input: { server: string; location: ServerLocation }): Promise<unknown>;
    disconnect(input: { server: string; location: ServerLocation }): Promise<unknown>;
  };
  generate: {
    /** Evalúa el objetivo de sesión con el modelo de decisión del workspace. */
    decisions(input: GoalDecisionRequest): Promise<unknown>;
    /** Texto libre (mensaje de commit, resúmenes) con el modelo de decisión. */
    text(input: GenerateTextRequest): Promise<{ text: string }>;
  };
  location: {
    reload(): Promise<unknown>;
  };
  event: {
    subscribe(input?: { signal?: AbortSignal }): AsyncIterable<ChatGatewayEvent>;
  };
}

/** Payloads estrechados por el adaptador opencode para la presentación. */
export interface ChatServer extends ChatGateway {
  session: Omit<
    ChatGateway["session"],
    | "list"
    | "diff"
    | "stats"
    | "export"
    | "import"
    | "get"
    | "prompt"
    | "revert"
    | "contextUsage"
    | "contextRaw"
    | "log"
  > & {
    get(input: { sessionID: string }): Promise<SessionRunInfo | null>;
    log(input: SessionLogStreamInput): AsyncIterable<SessionLogLine>;
    /** Respuesta del servidor con el mensaje admitido en su inbox. */
    prompt(input: {
      sessionID: string;
      text: string;
      skills?: { id: string }[];
      delivery?: InboxDelivery;
    }): Promise<QueuedMessage | null>;
    revert: Omit<ChatGateway["session"]["revert"], "stage"> & {
      stage(input: {
        sessionID: string;
        messageID: string;
        files?: boolean;
      }): Promise<RevertInfo | null>;
    };
    list(input: {
      directory: string;
      limit?: number;
      search?: string;
      /** `true` lista solo archivadas; `false` (por defecto) excluye archivadas. */
      archived?: boolean;
    }): Promise<{ data: RawSessionSummary[] }>;
    diff(input: {
      sessionID: string;
      from?: string;
      to?: string;
      context?: number;
    }): Promise<{ data: FileChange[] }>;
    stats(input?: UsageStatsInput): Promise<{ data: WorkspaceStats | null }>;
    /** Transferencia ya saneada si se pide; siempre lista para reimportar. */
    export(input: { sessionID: string; sanitize?: boolean }): Promise<SessionTransfer>;
    import(input: {
      info: SessionTransferInfo;
      messages: SessionTransferMessage[];
      location: ServerLocation;
    }): Promise<{ id: string }>;
    contextUsage(input: {
      sessionID: string;
      topItems?: number;
      includeText?: boolean;
    }): Promise<SessionContextUsage | null>;
    contextRaw(input: {
      sessionID: string;
      includePrompt?: boolean;
    }): Promise<SessionContextRaw | null>;
  };
  message: {
    list(input: {
      sessionID: string;
      limit?: number;
      order?: "asc" | "desc";
      /** No se combina con `order`; el cursor ya codifica el orden. */
      cursor?: string;
    }): Promise<{ data: RawSessionMessage[]; cursor?: MessagePageCursor }>;
  };
  project: {
    list(): Promise<{ data: ProjectRef[] }>;
  };
  worktree: {
    list(input: { projectID: string }): Promise<{ data: Array<{ directory: string }> }>;
    create(input: WorktreeCreateInput): Promise<{ directory: string }>;
    remove(input: { projectID: string; directory: string; force: boolean }): Promise<void>;
  };
  model: {
    list(input: { location: ServerLocation; types?: string[] }): Promise<{ data: CatalogModel[] }>;
    default(input: {
      location: ServerLocation;
    }): Promise<{ data: { providerID: string; id: string } | null }>;
  };
  agent: {
    list(input: { location: ServerLocation }): Promise<{ data: CatalogAgent[] }>;
  };
  command: {
    list(input: { location: ServerLocation }): Promise<{ data: ChatCommand[] }>;
  };
  skill: {
    list(input: { location: ServerLocation }): Promise<{ data: ChatSkill[] }>;
  };
  vcs: Omit<ChatGateway["vcs"], "status" | "diff"> & {
    status(input: { location: ServerLocation }): Promise<{ data: FileChangeSummary[] }>;
    diff(input: {
      location: ServerLocation;
      mode: "working" | "branch" | "committed";
      base?: string;
      context?: number;
      untracked?: "files" | "folders";
    }): Promise<{ data: FileChange[] }>;
  };
  file: {
    list(input: { location?: ServerLocation; path?: string }): Promise<{ data: FileTreeEntry[] }>;
    find(input: {
      location?: ServerLocation;
      query: string;
      type?: "file" | "directory";
      limit?: number;
    }): Promise<{ data: FileTreeEntry[] }>;
    read(input: { location?: ServerLocation; path: string }): Promise<{ data: FileContent }>;
  };
  asset: {
    list(input: SessionAssetListInput): Promise<SessionAssetPage>;
    content(input: { blobID: string }): Promise<Uint8Array>;
  };
  usage: {
    limits(): Promise<{ data: UsageLimits | null }>;
  };
  permission: Omit<ChatGateway["permission"], "list"> & {
    list(input: { sessionID: string }): Promise<{ data: PermissionRequest[] }>;
  };
  inbox: Omit<ChatGateway["inbox"], "list"> & {
    list(input: { sessionID: string }): Promise<QueuedMessage[]>;
  };
  form: Omit<ChatGateway["form"], "list"> & {
    list(input: { sessionID: string }): Promise<{ data: AgentForm[] }>;
  };
  generate: {
    decisions(input: GoalDecisionRequest): Promise<{ data: GoalDecisionResult }>;
    text(input: GenerateTextRequest): Promise<{ text: string }>;
  };
  event: {
    subscribe(input?: { signal?: AbortSignal }): AsyncIterable<ChatServerEvent>;
  };
}
