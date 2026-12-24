/**
 * Estrechado de ficheros, terminal y estado de MCP (`session.diff`,
 * `vcs.status`, `file.*`, `pty.*`, `mcp.list`).
 */
import type {
  FileChange,
  FileChangeStatus,
  FileChangeSummary,
  FileContent,
  FileEntryType,
  FileTreeEntry,
} from "../../domain/workspace/changes";
import { decodeFileContent } from "../../domain/workspace/changes";
import type { TerminalInfo } from "../../domain/terminal/terminals";
import type { McpServerStatus, McpState } from "../../domain/chat/mcp";
import { count, list, record, text } from "./shared";

function toChangeStatus(value: unknown): FileChangeStatus | undefined {
  return value === "added" || value === "deleted" || value === "modified" ? value : undefined;
}

/**
 * Ficheros de `session.diff`/`vcs.diff` con su parche. La forma es la misma en
 * ambos endpoints (`FileDiff.Info`): el parche puede venir vacío si el servidor
 * solo lista el estado.
 */
export function toFileChanges(payload: unknown): FileChange[] {
  return list(payload).flatMap((item) => {
    const change = record(item);
    const file = text(change?.file);
    const status = toChangeStatus(change?.status);
    if (!change || !file || !status) return [];
    const summary: FileChangeSummary = {
      file,
      additions: count(change.additions) ?? 0,
      deletions: count(change.deletions) ?? 0,
      status,
    };
    return [
      {
        ...summary,
        patch: text(change.patch) ?? "",
        ...(change.more === true ? { more: true } : {}),
      },
    ];
  });
}

/** Ficheros de `vcs.status`: mismo estado y contadores, sin parche. */
export function toFileChangeSummaries(payload: unknown): FileChangeSummary[] {
  return toFileChanges(payload).map(({ file, additions, deletions, status }) => ({
    file,
    additions,
    deletions,
    status,
  }));
}

function toEntryType(value: unknown): FileEntryType | undefined {
  return value === "file" || value === "directory" ? value : undefined;
}

/** Hijos de una carpeta (`file.list`), con la ruta relativa que devuelve el servidor. */
export function toFileTreeEntries(payload: unknown): FileTreeEntry[] {
  return list(payload).flatMap((item) => {
    const entry = record(item);
    const path = text(entry?.path);
    const type = toEntryType(entry?.type);
    return path && type ? [{ path, type }] : [];
  });
}

/** Contenido de `file.read`: el SDK entrega bytes; aquí se decide texto o binario. */
export function toFileContent(payload: unknown): FileContent {
  return decodeFileContent(payload);
}

/**
 * PTY de `pty.create`/`pty.get`. El SDK envuelve la respuesta en
 * `{location,data}`; se acepta también el objeto suelto.
 */
export function toTerminalInfo(payload: unknown): TerminalInfo | null {
  const wrapper = record(payload);
  const info = record(wrapper && "data" in wrapper ? wrapper.data : payload);
  if (!info) return null;
  const id = text(info.id);
  if (!id) return null;
  const status = info.status === "exited" ? "exited" : "running";
  return {
    id,
    title: text(info.title) ?? "Terminal",
    status,
    cwd: text(info.cwd) ?? "",
    pid: count(info.pid) ?? 0,
    exitCode: count(info.exitCode),
  };
}

/** Lista de PTYs de `pty.list`, incluidos los terminados sin borrar. */
export function toTerminalInfos(payload: unknown): TerminalInfo[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const info = toTerminalInfo(item);
    return info ? [info] : [];
  });
}

/** Ticket efímero de `pty.connect.token`; el servidor lo gasta al conectar. */
export function toTerminalTicket(payload: unknown): { ticket: string; expiresIn: number } | null {
  const wrapper = record(payload);
  const data = record(wrapper && "data" in wrapper ? wrapper.data : payload);
  const ticket = text(data?.ticket);
  if (!ticket) return null;
  return { ticket, expiresIn: count(data?.expires_in) ?? 0 };
}

function toMcpState(value: unknown): McpState {
  switch (value) {
    case "connected":
    case "pending":
    case "disabled":
    case "failed":
    case "unknown":
      return value;
    case "needs_auth":
    case "needsAuth":
      return "needs_auth";
    default:
      return "unknown";
  }
}

/**
 * Servidores de `mcp.list`. El estado llega como unión etiquetada
 * (`{status, error?}`); se aplana a un tipo estable para la UI.
 */
export function toMcpServerStatuses(payload: unknown): McpServerStatus[] {
  const entries = Array.isArray(payload) ? payload : list(record(payload)?.data);
  return entries.flatMap((item) => {
    const server = record(item);
    const name = text(server?.name);
    if (!name) return [];
    const status = server?.status;
    const detail = record(status);
    const state = toMcpState(typeof status === "string" ? status : detail?.status);
    return [
      {
        name,
        state,
        error: text(detail?.error) ?? undefined,
        title: text(server?.title),
      },
    ];
  });
}
