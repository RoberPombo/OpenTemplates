import { vi } from "vitest";
import type { TerminalInfo } from "../../domain/terminal/terminals";
import type {
  TerminalChannel,
  TerminalConnectInput,
  TerminalGateway,
  TerminalHandlers,
} from "../../domain/repositories/TerminalGateway";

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
