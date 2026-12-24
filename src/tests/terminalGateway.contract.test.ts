// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ServerInfo } from "../types";
import type { TerminalHandlers } from "../domain/repositories/TerminalGateway";

const { makeMock, sdkRef } = vi.hoisted(() => ({
  makeMock: vi.fn(),
  sdkRef: { current: null as unknown },
}));

vi.mock("@opencode/client", () => ({
  OpenCode: {
    make: (...args: unknown[]) => {
      makeMock(...args);
      return sdkRef.current;
    },
  },
}));

import {
  createTerminalGateway,
  decodeTerminalFrame,
  terminalSocketUrl,
} from "../data/TerminalGateway";

const server: ServerInfo = {
  workspaceId: "w1",
  baseUrl: "http://127.0.0.1:4096",
  password: "secreto",
  port: 4096,
  pid: 42,
};

class FakeWebSocket {
  static OPEN = 1;
  static instances: FakeWebSocket[] = [];
  readyState = 0;
  binaryType = "";
  url: string;
  sent: Array<string | ArrayBuffer> = [];
  closed = false;
  private listeners = new Map<string, Array<(event: unknown) => void>>();

  constructor(url: string) {
    this.url = url;
    FakeWebSocket.instances.push(this);
  }

  addEventListener(type: string, listener: (event: unknown) => void) {
    const list = this.listeners.get(type) ?? [];
    list.push(listener);
    this.listeners.set(type, list);
  }

  send(data: string | ArrayBuffer) {
    this.sent.push(data);
  }

  close() {
    this.closed = true;
    this.readyState = 3;
  }

  emit(type: string, event: unknown = {}) {
    for (const listener of this.listeners.get(type) ?? []) listener(event);
  }

  open() {
    this.readyState = FakeWebSocket.OPEN;
    this.emit("open");
  }
}

function makeSdk() {
  return {
    pty: {
      connect: {
        token: vi.fn(async () => ({ data: { ticket: "ticket-1", expires_in: 60 } })),
      },
      list: vi.fn(async () => [
        { id: "pty_1", title: "Terminal 1", status: "running", cwd: "/tmp/demo", pid: 10 },
      ]),
      create: vi.fn(async () => ({
        id: "pty_2",
        title: "Nuevo",
        status: "running",
        cwd: "/tmp/demo",
        pid: 11,
      })),
      remove: vi.fn(async () => undefined),
      update: vi.fn(async () => undefined),
    },
  };
}

function makeHandlers() {
  return {
    onData: vi.fn(),
    onCursor: vi.fn(),
    onClose: vi.fn(),
  } satisfies TerminalHandlers;
}

let sdk = makeSdk();
let gateway = createTerminalGateway(server);

beforeEach(() => {
  sdk = makeSdk();
  sdkRef.current = sdk;
  FakeWebSocket.instances = [];
  makeMock.mockReset();
  vi.stubGlobal("WebSocket", FakeWebSocket);
  gateway = createTerminalGateway(server);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("createTerminalGateway — PTYs", () => {
  test("configura el SDK con baseUrl y auth básica", () => {
    const config = makeMock.mock.calls[0]?.[0] as {
      baseUrl: string;
      headers: { authorization: string };
    };
    expect(config.baseUrl).toBe(server.baseUrl);
    expect(config.headers.authorization).toBe(`Basic ${btoa("opencode:secreto")}`);
  });

  test("lista, crea, redimensiona y elimina PTYs con los argumentos del contrato", async () => {
    const location = { directory: "/tmp/demo" };
    await expect(gateway.list(location)).resolves.toEqual([
      { id: "pty_1", title: "Terminal 1", status: "running", cwd: "/tmp/demo", pid: 10 },
    ]);
    expect(sdk.pty.list).toHaveBeenCalledWith({ location });

    await expect(
      gateway.create(location, {
        cwd: "/tmp/demo",
        title: "Nuevo",
        command: "/bin/bash",
        args: ["-l"],
      }),
    ).resolves.toEqual({
      id: "pty_2",
      title: "Nuevo",
      status: "running",
      cwd: "/tmp/demo",
      pid: 11,
    });
    expect(sdk.pty.create).toHaveBeenCalledWith({
      location,
      cwd: "/tmp/demo",
      title: "Nuevo",
      command: "/bin/bash",
      args: ["-l"],
    });

    await gateway.remove(location, "pty_2");
    expect(sdk.pty.remove).toHaveBeenCalledWith({ location, ptyID: "pty_2" });
    await gateway.resize(location, "pty_2", { cols: 120, rows: 40 });
    expect(sdk.pty.update).toHaveBeenCalledWith({
      location,
      ptyID: "pty_2",
      size: { cols: 120, rows: 40 },
    });
  });

  test("create falla con error claro si el servidor no devuelve id", async () => {
    sdk.pty.create.mockResolvedValueOnce({} as never);
    await expect(gateway.create({ directory: "/tmp/demo" }, { cwd: "/tmp/demo" })).rejects.toThrow(
      "El servidor no devolvió el terminal creado",
    );
  });
});

describe("createTerminalGateway — connect", () => {
  test("pide ticket, abre el WebSocket con la URL correcta y resuelve el canal", async () => {
    const handlers = makeHandlers();
    const pending = gateway.connect({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      cursor: 7,
      handlers,
    });
    await Promise.resolve();
    await Promise.resolve();
    expect(sdk.pty.connect.token).toHaveBeenCalledWith({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      "x-opencode-ticket": "1",
    });

    await vi.waitFor(() => expect(FakeWebSocket.instances).toHaveLength(1));
    const socket = FakeWebSocket.instances[0] as FakeWebSocket;
    expect(socket.url).toContain("/api/pty/pty_1/connect");
    expect(socket.url).toContain("ticket=ticket-1");
    expect(socket.url).toContain("cursor=7");
    expect(socket.binaryType).toBe("arraybuffer");

    socket.open();
    const channel = await pending;
    channel.send("hola");
    channel.send(new Uint8Array([1, 2, 3]));
    expect(socket.sent[0]).toBe("hola");
    expect(socket.sent[1]).toBeInstanceOf(ArrayBuffer);
    expect([...new Uint8Array(socket.sent[1] as ArrayBuffer)]).toEqual([1, 2, 3]);

    channel.close();
    expect(socket.closed).toBe(true);

    socket.emit("message", { data: "salida" });
    await vi.waitFor(() =>
      expect(handlers.onData).toHaveBeenCalledWith({ text: "salida", bytes: 6 }),
    );

    const cursorFrame = new Uint8Array([0, ...new TextEncoder().encode('{"cursor":42}')]);
    socket.emit("message", { data: cursorFrame.buffer });
    await vi.waitFor(() => expect(handlers.onCursor).toHaveBeenCalledWith(42));

    socket.emit("close", { code: 1000, reason: "fin" });
    expect(handlers.onClose).toHaveBeenCalledWith({ code: 1000, reason: "fin" });
  });

  test("si el servidor no da ticket no abre el WebSocket", async () => {
    sdk.pty.connect.token.mockResolvedValueOnce({ data: {} } as never);
    await expect(
      gateway.connect({
        location: { directory: "/tmp/demo" },
        ptyID: "pty_1",
        handlers: makeHandlers(),
      }),
    ).rejects.toThrow("El servidor no devolvió un ticket para el terminal");
    expect(FakeWebSocket.instances).toHaveLength(0);
  });

  test("cierre antes de abrir rechaza con el motivo o el mensaje por defecto", async () => {
    const handlers = makeHandlers();
    const pending = gateway.connect({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      handlers,
    });
    await vi.waitFor(() => expect(FakeWebSocket.instances).toHaveLength(1));
    const socket = FakeWebSocket.instances[0] as FakeWebSocket;
    socket.emit("close", { code: 1006, reason: "rechazado" });
    await expect(pending).rejects.toThrow("rechazado");
    expect(handlers.onClose).toHaveBeenCalledWith({ code: 1006, reason: "rechazado" });

    const pendingDefault = gateway.connect({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      handlers: makeHandlers(),
    });
    await vi.waitFor(() => expect(FakeWebSocket.instances).toHaveLength(2));
    const second = FakeWebSocket.instances[1] as FakeWebSocket;
    second.emit("close", { code: 1006, reason: "" });
    await expect(pendingDefault).rejects.toThrow("No se pudo abrir el terminal");
  });

  test("error antes de abrir rechaza y cierra duplicado no notifica dos veces", async () => {
    const handlers = makeHandlers();
    const pending = gateway.connect({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      handlers,
    });
    await vi.waitFor(() => expect(FakeWebSocket.instances).toHaveLength(1));
    const socket = FakeWebSocket.instances[0] as FakeWebSocket;
    socket.emit("error");
    await expect(pending).rejects.toThrow("No se pudo abrir el terminal");

    const connected = gateway.connect({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      handlers,
    });
    await vi.waitFor(() => expect(FakeWebSocket.instances).toHaveLength(2));
    const second = FakeWebSocket.instances[1] as FakeWebSocket;
    second.open();
    await connected;
    second.emit("close", { code: 1000, reason: "fin" });
    second.emit("close", { code: 1000, reason: "fin" });
    expect(handlers.onClose).toHaveBeenCalledTimes(1);
  });

  test("timeout de apertura cierra el socket y rechaza", async () => {
    vi.useFakeTimers();
    const pending = gateway.connect({
      location: { directory: "/tmp/demo" },
      ptyID: "pty_1",
      handlers: makeHandlers(),
    });
    const assertion = expect(pending).rejects.toThrow("La conexión del terminal tardó demasiado");
    await vi.advanceTimersByTimeAsync(10_000);
    await assertion;
    expect(FakeWebSocket.instances[0]?.closed).toBe(true);
  });
});

describe("decodeTerminalFrame — casos límite", () => {
  test("acepta vistas de ArrayBuffer, Blob, frames vacíos y tipos no soportados", async () => {
    const bytes = new TextEncoder().encode("hola");
    const view = new Uint8Array(bytes.buffer, 1, 3);
    await expect(decodeTerminalFrame(view)).resolves.toEqual({
      kind: "data",
      text: "ola",
      bytes: 3,
    });
    await expect(decodeTerminalFrame(new Blob(["blob"]))).resolves.toEqual({
      kind: "data",
      text: "blob",
      bytes: 4,
    });
    await expect(decodeTerminalFrame(new Uint8Array(0))).resolves.toBeNull();
    await expect(decodeTerminalFrame(123)).resolves.toBeNull();
    await expect(decodeTerminalFrame(null)).resolves.toBeNull();
    await expect(decodeTerminalFrame({})).resolves.toBeNull();
  });

  test("descarta controles con cursor no numérico, no finito o payload corrupto", async () => {
    const cursor = (value: unknown) =>
      new Uint8Array([0, ...new TextEncoder().encode(JSON.stringify({ cursor: value }))]);
    await expect(decodeTerminalFrame(cursor("7").buffer)).resolves.toBeNull();
    await expect(decodeTerminalFrame(cursor(Infinity).buffer)).resolves.toBeNull();
    await expect(decodeTerminalFrame(cursor(null).buffer)).resolves.toBeNull();
    const corrupt = new Uint8Array([0, 0x7b]);
    await expect(decodeTerminalFrame(corrupt.buffer)).resolves.toBeNull();
  });

  test("terminalSocketUrl codifica id/directorio y conserva cursor 0", () => {
    const url = new URL(
      terminalSocketUrl("http://127.0.0.1:4096/", {
        ptyID: "pty 1",
        directory: "/tmp/a b",
        ticket: "t&1",
        cursor: 0,
      }),
    );
    expect(url.pathname).toBe("/api/pty/pty%201/connect");
    expect(url.searchParams.get("location[directory]")).toBe("/tmp/a b");
    expect(url.searchParams.get("ticket")).toBe("t&1");
    expect(url.searchParams.get("cursor")).toBe("0");
  });
});
